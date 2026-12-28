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

fn bestand(doc: &Doc, book: &Book) -> Option<Hauslage> {
    let null = book.site.projektnull();
    let mut l = Hauslage { name: BESTAND.into(), ..Default::default() };
    if let Some(h) = &book.house {
        for (i, f) in h.levels.iter().enumerate() {
            let name = h.name(i);
            let (unten, oben) = (null + h.z(i), null + if i + 1 < h.levels.len() { h.z(i + 1) } else { h.top() });
            let ring = dach::aussenflucht(h.doc(doc, i)).unwrap_or_else(|_| {
                l.hinweise.push(format!("{name}: Die Außenwände sind nicht geschlossen. Es zählt der Rand der Platte."));
                f.plate.outline.clone()
            });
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
    } else if let Ok(ring) = dach::aussenflucht(doc) {
        // Ein Geschoss ohne eigenes Gebäudemodell steht auf Projekt-Null.
        let oben = null + doc.items.iter().filter(|w| w.kind == Bauteil::Wall).map(|w| w.height).fold(0., f64::max);
        l.koerper.push(Koerper { ring, unten: null, oben, geschoss: true });
    }
    for b in &book.volumes.bodies {
        let z = null + b.z(book);
        match b.kind {
            Kind::Basement => l.untergeschosse.push(Unterbau { name: b.label.clone(), ring: b.ring.clone(), unten: z - b.depth, oben: z + b.clear }),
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
                l.dach.extend(b.dachebenen().into_iter().map(|(ring, e)| Dachteil { dach: name.clone(), ring, ebene: [e[0], e[1], e[2] + z], attika }));
            }
        }
    }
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
