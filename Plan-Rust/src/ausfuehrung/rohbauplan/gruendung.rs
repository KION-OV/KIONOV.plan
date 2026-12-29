//! Fundamente, Bodenplatten und Grundleitungen für den Fundamentplan. Höhen
//! gelten über ±0,00. Was das Modell nicht kennt, etwa eine Erdung, steht als
//! offener Punkt auf dem Blatt.
use super::decke::{ausschnitt, ohne};
use super::{
    plattenkante,
    rohwand::{waende, Rohwand},
};
use crate::{
    ausbau::geometrie::Flaeche,
    baukoerper::{
        gruendung::{Base, Footing, Form},
        Kind as Koerper,
    },
    detail::Book,
    kern::{Doc, Pt},
    netze::gesamt,
    platte,
};

/// Abschnitt eines Streifenfundaments mit gleicher Sohle.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Stufe {
    pub ring: Vec<Pt>,
    /// Stationen entlang der Achse.
    pub von: f64,
    pub bis: f64,
    pub unterkante: f64,
}
#[derive(Clone, Debug)]
pub(crate) struct Fundament {
    pub name: String,
    pub form: Form,
    pub achse: [Pt; 2],
    pub ring: Vec<Pt>,
    pub breite: f64,
    pub laenge: f64,
    pub oberkante: f64,
    pub stufen: Vec<Stufe>,
    pub beton: f64,
}
impl Fundament {
    fn neu(f: &Footing, book: &Book) -> Result<Self, String> {
        let oberkante = f.top(book)?;
        let stufen = f.parts().into_iter().map(|p| Stufe {
            ring: p.footprint.to_vec(),
            von: p.start,
            bis: p.end,
            unterkante: oberkante - p.depth,
        });
        Ok(Self {
            name: f.label.clone(),
            form: f.form,
            achse: [f.a, f.b],
            ring: f.footprint().to_vec(),
            breite: f.width,
            laenge: f.length(),
            oberkante,
            stufen: stufen.collect(),
            beton: f.volume(),
        })
    }
    /// Tiefste Sohle.
    pub fn unterkante(&self) -> f64 {
        self.stufen.iter().map(|s| s.unterkante).fold(f64::MAX, f64::min)
    }
}
#[derive(Clone, Debug)]
pub(crate) struct Bodenplatte {
    pub name: String,
    pub umriss: Vec<Pt>,
    pub netto: Flaeche,
    pub z: [f64; 2],
    pub flaeche: f64,
    pub beton: f64,
}
impl Bodenplatte {
    pub fn dicke(&self) -> f64 {
        self.z[1] - self.z[0]
    }
}
/// Leitung unter dem Fußboden des untersten Geschosses.
#[derive(Clone, Debug)]
pub(crate) struct Grundleitung {
    pub name: String,
    pub punkte: [Pt; 2],
    /// Rohrsohle an beiden Enden über ±0,00.
    pub sohle: [f64; 2],
    /// Außenmaß in Metern.
    pub durchmesser: f64,
}
#[derive(Clone, Debug, Default)]
pub(crate) struct Gruendung {
    pub fundamente: Vec<Fundament>,
    pub platten: Vec<Bodenplatte>,
    pub leitungen: Vec<Grundleitung>,
    /// Ringdrainage mit Rohrsohle.
    pub drainage: Vec<(Pt, f64)>,
    /// Rohbauwände über der Bodenplatte.
    pub waende: Vec<Rohwand>,
    /// Höhe von ±0,00 im Bezugssystem des Projekts, sofern eingetragen.
    pub projektnull: Option<f64>,
    pub offen: Vec<String>,
}
impl Gruendung {
    pub fn beton_fundamente(&self) -> f64 {
        self.fundamente.iter().map(|f| f.beton).sum()
    }
    pub fn beton_platten(&self) -> f64 {
        self.platten.iter().map(|p| p.beton).sum()
    }
}

/// Das Modell hat eine Bodenplatte oder Fundamente.
pub(crate) fn vorhanden(book: &Book) -> bool {
    book.house.is_some() || !book.volumes.footings.items.is_empty()
}

/// Rohbau der untersten Platten. Wie in der Mengenliste liegt die Platte des
/// untersten Geschosses ohne andere Angabe auf dem Boden.
fn platten(doc: &Doc, book: &Book) -> Vec<Bodenplatte> {
    let g = &book.volumes.footings;
    let mut out = Vec::new();
    if let Some(h) = &book.house {
        let ohne_angabe = g.bases.is_empty() && book.volumes.bodies.iter().all(|v| v.kind == Koerper::Roof);
        for (ix, f) in h.levels.iter().enumerate() {
            if !(g.is_base(&Base::floor(book, ix)) || (ix == 0 && ohne_angabe)) || f.plate.holz.is_some() {
                continue;
            }
            let treppen = h.loecher(ix).into_iter().filter(|(a, b)| platte::loch_ok(&f.plate.outline, *a, *b).is_ok());
            let rechteck = |(a, b): (Pt, Pt)| vec![a, Pt::new(b.x, a.y), b, Pt::new(a.x, b.y)];
            let loecher = treppen.map(rechteck).chain(crate::teilgeschoss::platte::loecher(book, ix));
            let umriss = plattenkante::umriss(doc, book, ix).unwrap_or_else(|| f.plate.outline.clone());
            let flaeche = (platte::flaeche(&umriss) - crate::mengen::plattenabzug(h, book, ix)).max(0.);
            out.push(Bodenplatte {
                name: if ix == 0 { "Bodenplatte".into() } else { format!("Bodenplatte {}", book.level_name(ix)) },
                netto: ohne(&umriss, loecher),
                umriss,
                z: [h.z(ix) - f.plate.depth(), h.z(ix) - f.plate.finish],
                flaeche,
                beton: flaeche * f.plate.slab,
            });
        }
    }
    for v in &book.volumes.bodies {
        let keller = v.kind == Koerper::Basement;
        if !keller && !(v.kind == Koerper::Slab && g.is_base(&Base::body(&v.id))) {
            continue;
        }
        let oben = v.z(book);
        out.push(Bodenplatte {
            name: v.label.clone(),
            umriss: v.ring.clone(),
            netto: ohne(&v.ring, v.cuts.iter().map(ausschnitt)),
            z: [oben - v.depth, oben],
            flaeche: v.net(),
            beton: v.net() * v.depth,
        });
    }
    out
}

pub(crate) fn gruendung(doc: &Doc, book: &Book) -> Gruendung {
    let mut offen = Vec::new();
    let mut fundamente = Vec::new();
    for f in &book.volumes.footings.items {
        match Fundament::neu(f, book) {
            Ok(x) => fundamente.push(x),
            Err(e) => offen.push(format!("{}: {e}", f.label)),
        }
    }
    let platten = platten(doc, book);
    let boden = platten.iter().map(|p| p.z[1]).fold(f64::MIN, f64::max);
    let boden = if boden > f64::MIN { boden } else { 0. };

    let mut leitungen = Vec::new();
    for s in gesamt::strecken(book).0.iter().filter(|s| s.netz == "drain" && s.ix == 0) {
        let r = s.rohr();
        // Fallleitungen beginnen am Boden und führen nach oben.
        if r.z[0].max(r.z[1]) > boden + 1e-6 || r.a.dist(r.b) < 1e-3 {
            continue;
        }
        leitungen.push(Grundleitung {
            name: s.titel.clone(),
            punkte: [r.a, r.b],
            sohle: r.z.map(|z| z - r.halb[1]),
            durchmesser: 2. * r.halb[1],
        });
    }
    let mut drainage = Vec::new();
    if book.keller.drainage.is_some() {
        match crate::keller::stand::auswerten(doc, book) {
            Ok(k) => drainage = k.ring.map(|r| r.punkte).unwrap_or_default(),
            Err(e) => offen.push(format!("Drainage: {e}")),
        }
    }

    if fundamente.is_empty() {
        offen.push("Keine Fundamente im Modell. Gründung mit dem Tragwerk festlegen.".into());
    }
    if platten.is_empty() {
        offen.push("Keine Bodenplatte im Modell.".into());
    }
    if !fundamente.iter().any(|f| f.name.to_lowercase().contains("frost")) {
        offen.push("Frostschürze: keine Angabe im Modell.".into());
    }
    if leitungen.is_empty() && drainage.is_empty() {
        offen.push("Grundleitungen: keine Abwasserleitung unter der Bodenplatte im Modell.".into());
    }
    offen.push("Erdung: Fundamenterder und Anschlussfahnen sind im Modell nicht eingetragen.".into());
    offen.push("Beton, Sauberkeitsschicht und Bodenpressung der Gründung: nicht belegt.".into());
    let waende = book.house.as_ref().map_or_else(Vec::new, |h| waende(h.doc(doc, 0), book, 0.05));
    let null = book.site.projektnull();
    let projektnull = (null.abs() > 1e-9).then_some(null);
    if projektnull.is_none() {
        offen.push("Absolute Höhe von ±0,00 nicht eingetragen.".into());
    }
    Gruendung { fundamente, platten, leitungen, drainage, waende, projektnull, offen }
}
