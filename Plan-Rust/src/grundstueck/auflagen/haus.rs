//! Hauslagen für die Prüfung: der Bestand im Projekt und jede Variante der
//! Standortstudie, beide als Geschosskörper mit absoluten Höhen.
//!
//! LAND-14: Beim gezeichneten Gebäude zählt die Außenwandflucht. Dach und
//! Untergeschosse stehen getrennt daneben, weil Auflagen sie anders behandeln
//! als die Wände über dem Gelände.
use super::super::pruefung::{inhalt, op};
use super::*;
use crate::baukoerper::{dach, Kind};
use crate::detail::Book;
use crate::kern::{Doc, Kind as Bauteil};
use crate::vorbau::{Art as Vorbauart, Stand, Wintergarten};
use i_overlay::core::overlay_rule::OverlayRule;

/// Name der Lage, die aus dem gezeichneten Gebäude entsteht.
pub(crate) const BESTAND: &str = "Gezeichnetes Gebäude";

/// Ein Geschoss oder eine Platte über dem Gelände.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct Koerper {
    pub ring: Vec<Pt>,
    pub unten: f64,
    pub oben: f64,
    /// Zählt als Geschossfläche und bildet Wände.
    pub geschoss: bool,
}
/// Untergeschoss in seiner Außenflucht.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct Unterbau {
    pub name: String,
    pub ring: Vec<Pt>,
    pub unten: f64,
    pub oben: f64,
}
/// Ebenes Stück der Dachhaut mit Überstand.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct Dachteil {
    pub dach: String,
    pub ring: Vec<Pt>,
    /// Absolute Höhe z = e\[0\]·x + e\[1\]·y + e\[2\].
    pub ebene: [f64; 3],
    /// Oberkante und Breite einer Attika.
    pub attika: Option<[f64; 2]>,
    /// Ebener Streifen eines gewölbten Dachs. Der Bogen liegt etwas darüber.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub gewoelbt: bool,
}
/// Balkon, Vordach oder Wintergarten vor der Außenflucht. Ob er zählt, sagt
/// keine Auflage. Er wird deshalb getrennt vom Haus gemessen.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct Vorbau {
    pub name: String,
    pub ring: Vec<Pt>,
    /// Umschließt einen Raum.
    pub raum: bool,
}
impl Dachteil {
    pub(super) fn hoehe(&self, p: Pt) -> f64 {
        self.ebene[0] * p.x + self.ebene[1] * p.y + self.ebene[2]
    }
    /// Neigung in Grad.
    pub(super) fn neigung(&self) -> f64 {
        self.ebene[0].hypot(self.ebene[1]).atan().to_degrees()
    }
    fn oben(&self) -> f64 {
        self.ring.iter().map(|&p| self.hoehe(p)).chain(self.attika.map(|a| a[0])).fold(f64::NEG_INFINITY, f64::max)
    }
}
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub(crate) struct Hauslage {
    pub name: String,
    pub koerper: Vec<Koerper>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub untergeschosse: Vec<Unterbau>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub dach: Vec<Dachteil>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub vorbauten: Vec<Vorbau>,
    /// Weitere Häuser im Projekt. Sie sind hier nicht enthalten.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub weitere: Vec<String>,
    /// Warum die Wandhöhe nicht vollständig feststeht.
    pub wand_offen: String,
    /// Warum die Geschossfläche nicht vollständig feststeht.
    pub flaeche_offen: String,
    pub hinweise: Vec<String>,
}

pub(crate) fn hauslagen(doc: &Doc, book: &Book) -> Vec<Hauslage> {
    let mut out = Vec::new();
    out.extend(bestand(doc, book));
    for s in book.site.studien() {
        let koerper = (0..s.geschosse)
            .map(|i| Koerper {
                ring: s.ring.to_vec(),
                unten: s.fuss + i as f64 * s.geschosshoehe,
                oben: s.fuss + (i + 1) as f64 * s.geschosshoehe,
                geschoss: true,
            })
            .collect();
        out.push(Hauslage { name: s.name, koerper, ..Default::default() });
    }
    out
}
pub(crate) fn finden(doc: &Doc, book: &Book, name: &str) -> R<Hauslage> {
    hauslagen(doc, book).into_iter().find(|h| h.name == name).ok_or_else(|| format!("Hauslage {name} ist nicht vorhanden."))
}

/// Hängt einen Grund an, ohne ihn zu wiederholen.
fn grund(ziel: &mut String, t: String) {
    if ziel.is_empty() {
        *ziel = t;
    } else if !ziel.contains(&t) {
        *ziel = format!("{ziel}. {t}");
    }
}
/// Fläche der Platte, die nicht über dem Geschoss liegt.
fn ueber(platte: &[Pt], wand: &[Pt]) -> f64 {
    let ring = |r: &[Pt]| r.iter().map(|p| [p.x, p.y]).collect::<Vec<_>>();
    inhalt(&op(&vec![vec![ring(platte)]], &vec![ring(wand)], OverlayRule::Difference))
}

/// Balkone, Vordächer und Wintergärten außerhalb der Außenflucht ihres
/// Geschosses. Eine Loggia liegt innerhalb und gehört zum Haus.
fn vorbauten_sammeln(l: &mut Hauslage, book: &Book, staende: &[Stand], fluchten: &[Vec<Pt>]) {
    let mut alle: Vec<(Option<usize>, Vorbau)> = Vec::new();
    for s in staende {
        if s.umriss.is_empty() {
            grund(&mut l.wand_offen, format!("Die Lage von „{}“ ist nicht bestimmbar. Der Vorbau ist nicht berücksichtigt", s.name));
            continue;
        }
        alle.push((s.ebene, Vorbau { name: s.name.clone(), ring: s.umriss.clone(), raum: s.art == Vorbauart::Wintergarten }));
    }
    for b in book.balkone.liste.values() {
        alle.push((Some(b.angabe.ebene), Vorbau { name: b.titel(), ring: b.angabe.umriss.clone(), raum: false }));
    }
    for (ebene, v) in alle {
        if ebene.and_then(|i| fluchten.get(i)).is_some_and(|r| ueber(&v.ring, r) <= 0.01) {
            continue;
        }
        grund(&mut l.wand_offen, format!("„{}“ ist in der Abstandsfläche nicht berücksichtigt", v.name));
        l.vorbauten.push(v);
    }
}

fn bestand(doc: &Doc, book: &Book) -> Option<Hauslage> {
    let null = book.site.projektnull();
    let mut l = Hauslage { name: BESTAND.into(), ..Default::default() };
    l.weitere = book.hausgruppe.haeuser.iter().filter(|h| h.inhalt.is_some()).map(|h| h.name.clone()).collect();
    // Ein Wintergarten steht mit eigenen Wänden im Geschoss. Sie gehören nicht
    // zur Außenflucht des Hauses.
    let staende = crate::vorbau::auswerten(doc, book);
    let gaerten: Vec<(usize, &Wintergarten)> = book
        .vorbauten
        .wintergaerten
        .iter()
        .filter_map(|w| Some((staende.iter().find(|s| s.id == w.id && !s.umriss.is_empty())?.ebene?, w)))
        .collect();
    let flucht = |d: &Doc, i: usize| {
        let eigene = |id: u32| !gaerten.iter().any(|(ebene, w)| *ebene == i && w.waende.contains(&id));
        dach::aussenflucht(&Doc { items: d.items.iter().filter(|x| eigene(x.id)).cloned().collect() })
    };
    let mut fluchten: Vec<Vec<Pt>> = Vec::new();
    if let Some(h) = &book.house {
        for (i, f) in h.levels.iter().enumerate() {
            let name = h.name(i);
            let (unten, oben) = (null + h.z(i), null + if i + 1 < h.levels.len() { h.z(i + 1) } else { h.top() });
            let ring = flucht(h.doc(doc, i), i).unwrap_or_else(|_| {
                l.hinweise.push(format!("{name}: Die Außenwände sind nicht geschlossen. Es zählt der Rand der Platte."));
                f.plate.outline.clone()
            });
            fluchten.push(ring.clone());
            if i < h.datum.ground {
                l.untergeschosse.push(Unterbau { name, ring, unten: unten - f.plate.depth(), oben });
                continue;
            }
            // Eine Platte über die Wände hinaus ist etwa ein Balkon.
            let mut platten = vec![(&f.plate.outline, unten - f.plate.depth(), unten)];
            if i + 1 == h.levels.len() {
                platten.push((&h.roof.outline, oben - h.roof.depth(), oben));
            }
            for (p, u, o) in platten {
                if ueber(p, &ring) > 0.01 {
                    l.koerper.push(Koerper { ring: p.clone(), unten: u, oben: o, geschoss: false });
                    grund(&mut l.wand_offen, format!("{name}: Eine Platte ragt über die Außenwände hinaus. Ihr Anteil an der Abstandsfläche ist nicht berücksichtigt"));
                }
            }
            l.koerper.push(Koerper { ring, unten, oben, geschoss: true });
        }
    } else if let Ok(ring) = flucht(doc, 0) {
        fluchten.push(ring.clone());
        // Ein Geschoss ohne eigenes Gebäudemodell steht auf Projekt-Null.
        let oben = null + doc.items.iter().filter(|w| w.kind == Bauteil::Wall).map(|w| w.height).fold(0., f64::max);
        l.koerper.push(Koerper { ring, unten: null, oben, geschoss: true });
    }
    for b in &book.volumes.bodies {
        let z = null + b.z(book);
        match b.kind {
            Kind::Basement => l.untergeschosse.push(Unterbau { name: b.label.clone(), ring: b.ring.clone(), unten: z - b.depth, oben: z + b.clear }),
            // Die Bodenplatte gehört zum Wintergarten.
            Kind::Slab if gaerten.iter().any(|(_, w)| w.platte == b.id) => {}
            Kind::Slab => {
                l.koerper.push(Koerper { ring: b.ring.clone(), unten: z - b.depth, oben: z, geschoss: false });
                grund(&mut l.wand_offen, format!("Über der freien Platte „{}“ ist keine Wandhöhe bekannt", b.label));
                grund(&mut l.flaeche_offen, format!("Die freie Platte „{}“ ist keinem Geschoss zugeordnet", b.label));
            }
            Kind::Roof => {
                let d = dach::daecher(book).iter().find(|d| d.flaechen.contains(&b.id));
                let attika = d.and_then(|d| {
                    let ebene = dach::wand::ebene_von(book, d)?;
                    Some([null + dach::wand::hoehe_von(book, ebene) + d.attika_oben()?, d.attika?.breite])
                });
                let name = d.map_or(&b.label, |d| &d.name);
                let gewoelbt = d.is_some_and(|d| d.teile.iter().any(|t| t.gebogen()));
                l.dach.extend(b.dachebenen().into_iter().map(|(ring, e)| Dachteil { dach: name.clone(), ring, ebene: [e[0], e[1], e[2] + z], attika, gewoelbt }));
            }
        }
    }
    vorbauten_sammeln(&mut l, book, &staende, &fluchten);
    for d in dach::daecher(book).iter().filter(|d| !d.gauben.is_empty()) {
        grund(&mut l.wand_offen, format!("Die Gauben auf „{}“ sind in der Wandhöhe nicht berücksichtigt", d.name));
    }
    if !l.dach.is_empty() && !l.koerper.iter().any(|k| k.geschoss) {
        grund(&mut l.wand_offen, "Unter dem Dach sind keine Außenwände bekannt".into());
    }
    (!l.koerper.is_empty() || !l.dach.is_empty() || !l.untergeschosse.is_empty()).then_some(l)
}
impl Hauslage {
    pub(crate) fn oben(&self) -> f64 {
        self.koerper.iter().map(|k| k.oben).chain(self.dach.iter().map(Dachteil::oben)).fold(f64::NEG_INFINITY, f64::max)
    }
}
