//! BIM-13 · Fußpfette und Traufbrett als IfcMember, je gerader Traufe ein
//! eigener Körper im Bezugsgeschoss des Dachs.
use super::*;
use crate::baukoerper::dach::{daecher, rand::traufe::{hoelzer, Holzart}};
use crate::baukoerper::Face;

impl File {
    pub(super) fn traufhoelzer(&mut self, level: Location, book: &Book, i: usize, contained: &mut Vec<Id>) {
        for d in daecher(book) {
            for h in hoelzer(book, d).into_iter().filter(|h| h.ix == i) {
                let (Some(b), Some(hoch)) = h.quer else { continue };
                let (kurz, art, quer) = match h.art {
                    Holzart::Pfette => ("FP", "PURLIN", "Width"),
                    Holzart::Brett => ("TB", "USERDEFINED", "Thickness"),
                };
                for (n, s) in h.stuecke.iter().enumerate() {
                    let k = s.koerper(0.);
                    let netz: Vec<Face> = k.dreiecke.iter().map(|&points| Face { points, color: k.farbe }).collect();
                    let [r, g, blau] = k.farbe.map(u32::from);
                    let shape = self.triangulated(&netz, r << 16 | g << 8 | blau);
                    let at = self.place(level.place, 0., 0., 0., None);
                    let key = format!("roof/{}/{kurz}/{}", d.id, n + 1);
                    let tag = format!("{kurz}-{:02}", n + 1);
                    let titel = h.art.titel(0);
                    let tail = format!("{},#{at},#{shape},{},.{art}.", label(titel), label(&tag));
                    let id = self.root("MEMBER", &key, &format!("{titel} {}", n + 1), &tail);
                    self.properties(id, &key, &tag, &[
                        ("Roof", identifier(&d.id)),
                        (quer, length(b / 1000.)),
                        ("Height", length(hoch / 1000.)),
                        ("Length", length(s.laenge)),
                        ("BottomElevation", length(s.unten)),
                        ("NetVolume", volume(s.volumen)),
                    ]);
                    contained.push(id);
                }
            }
        }
    }
}
