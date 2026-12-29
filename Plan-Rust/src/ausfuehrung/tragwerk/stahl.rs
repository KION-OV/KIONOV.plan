//! Stäbe eines Bauteils nach Positionen. Stückzahl, Länge und Masse stehen so
//! in der Stahlliste des Tragwerks und werden hier nicht neu gerechnet.
use crate::{detail::Book, planbuch::blattarten::zahl};
use ::tragwerk::bewehrung::{
    bild::Lage,
    schnittstelle::{Position, Stab},
    Bereich, Bewehrung,
};
use std::collections::BTreeMap;

pub(crate) struct Zeile<'a> {
    pub position: Position,
    pub staebe: Vec<&'a Stab>,
}
impl Zeile<'_> {
    pub fn lage(&self) -> Option<Lage> {
        self.staebe.first().map(|s| s.lage)
    }
    /// Kleinster und größter Achsabstand gleichlaufender Stäbe in Millimetern,
    /// aus der Zeichnung gemessen. `None`, wenn sie nicht in einer Reihe liegen.
    pub fn gemessener_abstand(&self) -> Option<(f64, f64)> {
        if self.staebe.len() < 3 {
            return None;
        }
        let mitten: Option<Vec<_>> = self.staebe.iter().map(|s| mitte(s)).collect();
        let mitten = mitten?;
        let weg = |a: [f64; 3], b: [f64; 3]| -> [f64; 3] { std::array::from_fn(|i| b[i] - a[i]) };
        let lang = |v: [f64; 3]| v.iter().map(|x| x * x).sum::<f64>().sqrt();
        let null = mitten[0];
        let fern = mitten.iter().copied().max_by(|a, b| lang(weg(null, *a)).total_cmp(&lang(weg(null, *b))))?;
        let r = weg(null, fern);
        let l = lang(r);
        if l < 1e-6 {
            return None;
        }
        let r = r.map(|x| x / l);
        let mut orte = Vec::new();
        for m in &mitten {
            let v = weg(null, *m);
            let t: f64 = (0..3).map(|i| v[i] * r[i]).sum();
            if lang(std::array::from_fn(|i| v[i] - t * r[i])) > 0.001 {
                return None;
            }
            orte.push(t);
        }
        orte.sort_by(f64::total_cmp);
        let teile = || orte.windows(2).map(|w| (w[1] - w[0]) * 1000.);
        Some((teile().fold(f64::INFINITY, f64::min), teile().fold(0., f64::max)))
    }
}
/// Mitte des umschließenden Quaders eines Stabs im Modell.
fn mitte(s: &Stab) -> Option<[f64; 3]> {
    let mut grenzen = [[f64::INFINITY; 3], [f64::NEG_INFINITY; 3]];
    for p in s.achsen_m.iter().flatten() {
        for i in 0..3 {
            grenzen[0][i] = grenzen[0][i].min(p[i]);
            grenzen[1][i] = grenzen[1][i].max(p[i]);
        }
    }
    grenzen[0][0].is_finite().then(|| std::array::from_fn(|i| (grenzen[0][i] + grenzen[1][i]) * 0.5))
}

/// Zeilen der Stahlliste eines Bauteils mit ihren Stäben.
pub(crate) fn zeilen<'a>(b: &'a Bewehrung, bauteil: &str) -> Vec<Zeile<'a>> {
    let mut out: Vec<Zeile> = b
        .stahlliste(Some(bauteil))
        .into_iter()
        .map(|position| Zeile { position, staebe: Vec::new() })
        .collect();
    let rund = |l: Option<f64>| l.map(|l| (l * 100.).round() as i64);
    for s in b.staebe.iter().filter(|s| s.bauteil == bauteil) {
        let gehoert = |z: &&mut Zeile| {
            let p = &z.position;
            p.bereich == s.bereich
                && p.teil == s.teil
                && p.position == s.position
                && p.form == s.form
                && p.stahl == s.stahl
                && p.d_mm == s.d_mm
                && rund(p.laenge_mm) == rund(s.laenge_mm)
        };
        if let Some(z) = out.iter_mut().find(gehoert) {
            z.staebe.push(s);
        }
    }
    out
}

/// Positionsnummer auf Plan und Liste. Führt ein Bauteil mehrere Teile im
/// Tragwerk, steht deren Kennung davor. Sonst gäbe es die Nummer doppelt.
pub(crate) fn nummer(p: &Position, alle: &[Zeile<'_>]) -> String {
    let nr = if p.position.trim().is_empty() { "ohne" } else { p.position.trim() };
    if alle.iter().any(|z| z.position.teil != p.teil) {
        format!("{}/{nr}", p.teil)
    } else {
        nr.to_owned()
    }
}

pub(crate) fn lagentitel(lage: Lage, wand: bool) -> &'static str {
    match (lage, wand) {
        (Lage::Laengs, _) => "längs",
        (Lage::Buegel, _) => "Bügel",
        (Lage::MinusX, false) => "unten, längs x",
        (Lage::MinusY, false) => "unten, längs y",
        (Lage::PlusX, false) => "oben, längs x",
        (Lage::PlusY, false) => "oben, längs y",
        (Lage::MinusX, true) => "Seite −Z, längs x",
        (Lage::MinusY, true) => "Seite −Z, längs y",
        (Lage::PlusX, true) => "Seite +Z, längs x",
        (Lage::PlusY, true) => "Seite +Z, längs y",
        (Lage::Rand, _) => "Rand",
        (Lage::Spannstahl, _) => "Spannglied",
    }
}

/// Länge und Masse eines Durchmessers. Eine offene Position lässt den Wert
/// offen, sonst sähe eine Teilsumme wie die ganze Menge aus.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Menge {
    pub d_mm: f64,
    pub stueck: usize,
    pub laenge_m: Option<f64>,
    pub masse_kg: Option<f64>,
}
/// Stahlmenge je Durchmesser, der kleinste zuerst. Spannglieder zählen nicht
/// mit, ihr Durchmesser ist der des Hüllrohrs.
pub(crate) fn je_durchmesser<'a>(liste: impl IntoIterator<Item = &'a Position>) -> Vec<Menge> {
    let mut out: BTreeMap<i64, Menge> = BTreeMap::new();
    for p in liste.into_iter().filter(|p| p.bereich != Bereich::Spannstahl) {
        let m = out.entry((p.d_mm * 100.).round() as i64).or_insert(Menge {
            d_mm: p.d_mm,
            stueck: 0,
            laenge_m: Some(0.),
            masse_kg: Some(0.),
        });
        m.stueck += p.anzahl;
        m.laenge_m = m.laenge_m.zip(p.laenge_mm).map(|(a, l)| a + l * p.anzahl as f64 / 1000.);
        m.masse_kg = m.masse_kg.zip(p.masse_kg).map(|(a, b)| a + b);
    }
    out.into_values().collect()
}

pub(crate) const OFFEN: &str = "offen";
pub(crate) fn kg(m: Option<f64>, zahlen: usize) -> String {
    m.map_or_else(|| OFFEN.into(), |m| zahl(m, 1, zahlen))
}
pub(crate) fn durchmesser(d: f64, zahlen: usize) -> String {
    format!("Ø {}", zahl(d, usize::from(d.fract().abs() > 1e-6), zahlen))
}

/// Lesbarer Name eines Bauteils aus dem Projektbuch.
pub(crate) fn bauteilname(book: &Book, key: &str) -> String {
    if let Some(h) = &book.house {
        for i in 0..h.levels.len() {
            if book.identity.key(&format!("slab/{i}")) == key {
                return match i {
                    0 => "Unterste Platte".into(),
                    _ => format!("Decke über {}", book.level_name(i - 1)),
                };
            }
        }
        if book.identity.key("roof-slab") == key {
            return "Dachplatte".into();
        }
    }
    let nummer = |rolle: &str| key.strip_prefix(rolle).and_then(|n| n.parse::<u32>().ok());
    if let Some(d) = nummer("decke/") {
        return format!("Decke D-{d:02}");
    }
    if let Some(s) = nummer("stuetze/") {
        return format!("Stütze S-{s:02}");
    }
    if let Some(t) = nummer("traeger/") {
        return format!("Träger T-{t:02}");
    }
    let wand = book.identity.slots().iter().find(|(_, t)| *t == key).and_then(|(raw, _)| raw.strip_prefix("item/"));
    if let Some(w) = wand.or_else(|| key.strip_prefix("item/")) {
        return format!("Wand {w}");
    }
    key.to_owned()
}
