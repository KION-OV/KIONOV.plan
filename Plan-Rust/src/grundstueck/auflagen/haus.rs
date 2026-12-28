//! Hauslagen für die Prüfung: der Bestand im Projekt und jede Variante der
//! Standortstudie, beide als Geschosskörper mit absoluten Höhen.
use super::*;
use crate::baukoerper::Kind;
use crate::detail::Book;

/// Name der Lage, die aus dem gezeichneten Gebäude entsteht.
pub(crate) const BESTAND: &str = "Gezeichnetes Gebäude";

/// Ein Geschoss oder ein Dach über dem Gelände.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct Koerper {
    pub ring: Vec<Pt>,
    pub unten: f64,
    pub oben: f64,
    /// Zählt als Geschossfläche und bildet Wände.
    pub geschoss: bool,
}
#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct Hauslage {
    pub name: String,
    pub koerper: Vec<Koerper>,
    /// Warum die Wandhöhe nicht vollständig feststeht.
    pub wand_offen: String,
    /// Warum die Geschossfläche nicht vollständig feststeht.
    pub flaeche_offen: String,
    pub hinweise: Vec<String>,
}

pub(crate) fn hauslagen(book: &Book) -> Vec<Hauslage> {
    let mut out = Vec::new();
    out.extend(bestand(book));
    for s in book.site.studien() {
        let koerper = (0..s.geschosse)
            .map(|i| Koerper {
                ring: s.ring.to_vec(),
                unten: s.fuss + i as f64 * s.geschosshoehe,
                oben: s.fuss + (i + 1) as f64 * s.geschosshoehe,
                geschoss: true,
            })
            .collect();
        out.push(Hauslage { name: s.name, koerper, wand_offen: String::new(), flaeche_offen: String::new(), hinweise: vec![] });
    }
    out
}
pub(crate) fn finden(book: &Book, name: &str) -> R<Hauslage> {
    hauslagen(book).into_iter().find(|h| h.name == name).ok_or_else(|| format!("Hauslage {name} ist nicht vorhanden."))
}

fn bestand(book: &Book) -> Option<Hauslage> {
    let null = book.site.projektnull();
    let mut l = Hauslage { name: BESTAND.into(), koerper: vec![], wand_offen: String::new(), flaeche_offen: String::new(), hinweise: vec![] };
    let mut unter = false;
    if let Some(h) = &book.house {
        for (i, f) in h.levels.iter().enumerate() {
            if i < h.datum.ground {
                unter = true;
                continue;
            }
            let oben = if i + 1 < h.levels.len() { h.z(i + 1) } else { h.top() };
            l.koerper.push(Koerper { ring: f.plate.outline.clone(), unten: null + h.z(i), oben: null + oben, geschoss: true });
        }
    }
    for b in &book.volumes.bodies {
        let z = null + b.z(book);
        match b.kind {
            Kind::Basement => unter = true,
            Kind::Slab => {
                l.koerper.push(Koerper { ring: b.ring.clone(), unten: z - b.depth, oben: z, geschoss: false });
                l.wand_offen = format!("Über der freien Platte „{}“ ist keine Wandhöhe bekannt", b.label);
                l.flaeche_offen = format!("Die freie Platte „{}“ ist keinem Geschoss zugeordnet", b.label);
            }
            Kind::Roof => {
                l.koerper.push(Koerper { ring: b.ring.clone(), unten: z, oben: z + b.summit(), geschoss: false });
                l.wand_offen = format!("Der Anteil des Dachs „{}“ an der Wandhöhe ist nicht festgelegt", b.label);
            }
        }
    }
    if unter {
        l.hinweise.push("Untergeschosse sind nicht geprüft. Auflagen unter Gelände gesondert klären.".into());
    }
    (!l.koerper.is_empty()).then_some(l)
}
impl Hauslage {
    pub(crate) fn oben(&self) -> f64 {
        self.koerper.iter().map(|k| k.oben).fold(f64::NEG_INFINITY, f64::max)
    }
}
