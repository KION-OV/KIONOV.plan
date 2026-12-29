//! Öffnungen des Zugs in Geschossplatten, mehrschichtigen Decken und Dach.
//! Sie folgen immer aus dem Zug und werden nicht gespeichert, nur in
//! mehrschichtige Decken tragen wir sie als benannte Öffnung ein.
use super::*;
use crate::baukoerper::dach::{innen, wand, Ebene};
use crate::brandschutz::formen::{self, Formen};
use crate::platte::decke::{geometrie, Decken, Oeffnung};

/// Name der Öffnung in einer mehrschichtigen Decke.
const NAME: &str = "Schornstein ZU-";

pub(crate) fn deckenname(id: u32) -> String {
    format!("{NAME}{id:02}")
}

impl Zug {
    /// Zugabe zum Außenmaß bei Beton oder Holz.
    pub(super) fn luft(&self, holz: bool) -> f64 {
        if holz {
            self.abstand.as_ref().map_or(0., |a| a.meter)
        } else {
            self.fuge
        }
    }
    pub(super) fn oeffnung(&self, holz: bool) -> Vec<Pt> {
        self.umriss(self.wandung() + self.luft(holz))
    }
}

/// Durchdringt der Zug die Platte unter `ebene`? Gleich der Geschosszahl
/// steht für die Dachplatte.
fn durch(z: &Zug, ebene: usize) -> bool {
    z.von < ebene
}
fn holz(book: &Book, ebene: usize) -> bool {
    book.house.as_ref().is_some_and(|h| h.levels.get(ebene).map_or(&h.roof, |l| &l.plate).holz.is_some())
}

/// Umrisse der Öffnungen in der Geschossplatte `ebene`, je Zug.
pub(crate) fn je_zug(book: &Book, ebene: usize) -> impl Iterator<Item = (u32, Vec<Pt>)> + '_ {
    let holz = holz(book, ebene);
    let zuege = book.schornsteine.zuege.iter().filter(move |(_, z)| durch(z, ebene));
    zuege.map(move |(id, z)| (*id, z.oeffnung(holz)))
}
/// Umrisse der Öffnungen in der Geschossplatte `ebene`.
pub(crate) fn oeffnungen(book: &Book, ebene: usize) -> Vec<Vec<Pt>> {
    je_zug(book, ebene).map(|x| x.1).collect()
}

/// Ab dieser Höhe im Raum nimmt ein Zug Grundfläche weg, wie nach
/// § 3 Abs. 3 Nr. 1 WoFlV.
const RAUMHOEHE: f64 = 1.5;

/// BIM-47: Außenumrisse der Züge, die im Geschoss `ebene` im Raum stehen. Ein
/// Zug reicht vom Fuß bis über das Dach, also auch durch alle Geschosse
/// darüber.
pub(crate) fn im_geschoss(book: &Book, ebene: usize) -> Vec<Vec<Pt>> {
    let Some(l) = book.house.as_ref().and_then(|h| h.levels.get(ebene)) else { return Vec::new() };
    let steht = |z: &&Zug| z.von < ebene || (z.von == ebene && l.clear - z.fuss > RAUMHOEHE);
    book.schornsteine.zuege.values().filter(steht).map(|z| z.umriss(z.wandung())).collect()
}
/// BIM-47: Grundfläche der Züge in einem Raum. Über Treppenöffnungen,
/// Lufträumen und Schächten ist die Fläche schon abgezogen.
pub(crate) fn raumabzug(book: &Book, ebene: usize, raum: &[Pt]) -> f64 {
    let zuege = im_geschoss(book, ebene);
    if zuege.is_empty() {
        return 0.;
    }
    let alle = zuege.iter().fold(Formen::new(), |f, k| formen::vereint(&f, &formen::aus(k)));
    let mut im_raum = formen::schnitt(&formen::aus(raum), &alle);
    for l in book.house.iter().flat_map(|h| h.loecher(ebene)) {
        im_raum = formen::ohne(&im_raum, &formen::rechteck(l));
    }
    for b in book.teilebenen.bereiche.values().filter(|b| b.offen_auf(ebene)) {
        im_raum = formen::ohne(&im_raum, &formen::aus(&b.kontur));
    }
    formen::flaeche(&im_raum)
}

/// Trägt die Öffnungen in mehrschichtige Decken ein. Eine Decke, die den
/// Ausschnitt nicht aufnimmt, bleibt unverändert und erscheint als Befund.
pub(crate) fn decken_oeffnen(book: &Book, decken: &mut Decken) {
    for d in decken.liste.values_mut() {
        let mut soll: Vec<(String, Vec<Pt>)> =
            je_zug(book, d.ebene).map(|(id, k)| (deckenname(id), k)).collect();
        soll.retain(|(_, k)| geometrie::treffer(d, k) > 1e-6);
        let mut neu = d.clone();
        neu.oeffnungen.retain(|o| !o.name.starts_with(NAME) || soll.iter().any(|s| s.0 == o.name));
        for (name, kontur) in soll {
            match neu.oeffnungen.iter_mut().find(|o| o.name == name) {
                Some(o) => (o.kontur, o.schichten) = (kontur, None),
                None => {
                    let id = neu.oeffnungen.iter().map(|o| o.id).max().unwrap_or(0) + 1;
                    neu.oeffnungen.push(Oeffnung { id, name, kontur, schichten: None });
                }
            }
        }
        if neu != *d && neu.pruefe().is_ok() {
            *d = neu;
        }
    }
}
/// Mehrschichtige Decken, denen die Öffnung des Zugs fehlt.
pub(super) fn geschlossene_decken(book: &Book) -> Vec<(u32, u32)> {
    let mut out = Vec::new();
    for d in book.decken.liste.values() {
        for (id, k) in je_zug(book, d.ebene) {
            let name = deckenname(id);
            let da = d.oeffnungen.iter().any(|o| o.name == name && gleich(&o.kontur, &k));
            if !da && geometrie::treffer(d, &k) > 1e-6 {
                out.push((id, d.id));
            }
        }
    }
    out
}
fn gleich(a: &[Pt], b: &[Pt]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(p, q)| p.dist(*q) < 1e-6)
}

/// Dachfläche an einer Stelle des Grundrisses.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Dachstelle {
    pub dach: String,
    pub name: String,
    /// Bezugsgeschoss des Dachs.
    pub geschoss: usize,
    pub ebene: Ebene,
    /// Dachfläche über Projekt-Null.
    pub z: f64,
    pub first: f64,
}
/// Alle Dachflächen über dem Zug, die höchste zuerst.
pub(crate) fn dachstellen(b: &Book, z: &Zug) -> Vec<Dachstelle> {
    let mut out: Vec<Dachstelle> = daecher(b)
        .iter()
        .filter_map(|d| {
            let geschoss = wand::ebene_von(b, d).filter(|i| *i >= z.von)?;
            let f = d.flaechen().ok()?;
            let hier = f.iter().filter(|x| innen(&x.ring, z.ort));
            let x = hier.max_by(|a, c| a.ebene.at(z.ort).total_cmp(&c.ebene.at(z.ort)))?;
            let null = wand::hoehe_von(b, geschoss);
            let first = f.iter().flat_map(|x| x.ring.iter().map(|p| x.ebene.at(*p))).fold(f64::MIN, f64::max);
            Some(Dachstelle {
                dach: d.id.clone(),
                name: d.name.clone(),
                geschoss,
                ebene: x.ebene,
                z: null + x.ebene.at(z.ort),
                first: null + first,
            })
        })
        .collect();
    out.sort_by(|a, c| c.z.total_cmp(&a.z));
    out
}

/// Kennung der Dachdurchführung eines Zugs.
pub(crate) fn durchfuehrungskennung(id: u32, z: &Zug, dach: usize) -> String {
    match (&z.kamin, dach) {
        (Some(k), 0) => k.id.clone(),
        (_, 0) => format!("zug-{id}"),
        (_, n) => format!("zug-{id}-{n}"),
    }
}

/// Dachdurchführungen aller Züge als Einbauten. Lage und Größe folgen dem Zug
/// und der Dachfläche an seiner Stelle.
pub(crate) fn durchfuehrungen(b: &Book) -> Vec<Einbau> {
    let mut out = Vec::new();
    for (id, z) in &b.schornsteine.zuege {
        let stellen = dachstellen(b, z);
        let Some(oben) = stellen.first().map(|s| s.z + z.ueber_dach) else { continue };
        for (n, s) in stellen.iter().enumerate() {
            let (breite, laenge) = ausdehnung(z, s.ebene);
            out.push(Einbau {
                id: durchfuehrungskennung(*id, z, n),
                name: z.titel(*id),
                art: Einbauart::Kamin,
                dach: s.dach.clone(),
                flaeche: Default::default(),
                ort: z.ort,
                breite,
                laenge,
                rund: z.rund,
                hoehe: oben - s.z,
                oeffnung: None,
                // Der verlangte Abstand eines übernommenen Kamins gilt weiter.
                abstand: z.kamin.as_ref().and_then(|k| k.abstand.clone()),
                produkt: z.kamin.as_ref().and_then(|k| k.produkt.clone()),
                verglasung: None,
            });
        }
    }
    out
}
/// Maße der Dachöffnung entlang der Traufe und bergauf, waagerecht gemessen.
fn ausdehnung(z: &Zug, e: Ebene) -> (f64, f64) {
    if z.rund {
        let d = z.aussen().0 + 2. * z.luft(true);
        return (d, d);
    }
    let g = e.steigung();
    let s = g.dist(Pt::default());
    let m = if s > 1e-9 { g * (1. / s) } else { Pt::new(0., 1.) };
    let u = Pt::new(m.y, -m.x);
    let kontur = z.oeffnung(true);
    let mass = |r: Pt| {
        let halb = kontur.iter().map(|p| *p - z.ort).map(|d| (d.x * r.x + d.y * r.y).abs());
        2. * halb.fold(0., f64::max)
    };
    (mass(u), mass(m))
}

/// Freie Dachdurchdringung „Kamin“ über dem Zug, die er übernehmen kann.
pub(crate) fn freier_kamin(b: &Book, z: &Zug) -> Option<Einbau> {
    let stellen = dachstellen(b, z);
    let passt = |e: &&Einbau| {
        let radius = 0.5 * e.breite.max(e.laenge);
        e.art == Einbauart::Kamin && stellen.iter().any(|s| s.dach == e.dach) && e.ort.dist(z.ort) < radius
    };
    b.dacheinbauten.liste.iter().find(passt).cloned()
}
