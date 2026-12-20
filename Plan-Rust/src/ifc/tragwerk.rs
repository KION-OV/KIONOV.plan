//! IFC4 · Stützen und Träger (CAD-13) als IfcColumn und IfcBeam mit
//! trianguliertem Körper, Querschnitt, Baustoff und Mengen.
use super::*;
use crate::stuetze::{ansicht, stoff, Hoehen};

impl File {
    pub(super) fn tragwerk(&mut self, level: Location, book: &Book, i: usize, contained: &mut Vec<Id>) {
        let h = Hoehen::aus(book);
        let z = h.z(i);
        let t = &book.tragwerk;
        let rgb = |k: &str| {
            let [r, g, b] = ansicht::rgb(k);
            (r as u32) << 16 | (g as u32) << 8 | b as u32
        };
        for s in t.stuetzen.values().filter(|s| s.ebene == i) {
            let mut faces = Vec::new();
            let color = ansicht::rgb(&s.stoff);
            ansicht::stuetze_dreiecke(s, &h, -z, |d| faces.push(crate::baukoerper::Face { points: d, color }));
            let shape = self.triangulated(&faces, rgb(&s.stoff));
            let at = self.place(level.place, 0., 0., 0., None);
            let key = format!("column/{}", s.id);
            let obj = self.root(
                "COLUMN",
                &key,
                &format!("Stütze {}", s.kennung()),
                &format!("{},#{at},#{shape},{},.COLUMN.", label(&s.typ), label(&s.kennung())),
            );
            let (u, o) = s.z(&h);
            self.properties(obj, &key, &s.kennung(), &[
                ("Profile", identifier(&s.querschnitt.text())),
                ("Material", identifier(&stoff(&s.stoff).map_or(s.stoff.clone(), |m| m.name))),
                ("Length", length(o - u)),
                ("CrossSectionArea", area(s.querschnitt.flaeche())),
                ("NetVolume", volume(s.volumen(&h))),
                ("Rotation", format!("IFCPLANEANGLEMEASURE({})", real(s.drehung))),
            ]);
            contained.push(obj);
        }
        for r in t.traeger.values().filter(|r| r.ebene == i) {
            let mut faces = Vec::new();
            let color = ansicht::rgb(&r.stoff);
            ansicht::traeger_dreiecke(r, &h, -z, |d| faces.push(crate::baukoerper::Face { points: d, color }));
            let shape = self.triangulated(&faces, rgb(&r.stoff));
            let at = self.place(level.place, 0., 0., 0., None);
            let key = format!("beam/{}", r.id);
            let obj = self.root(
                "BEAM",
                &key,
                &format!("Träger {}", r.kennung()),
                &format!("{},#{at},#{shape},{},.BEAM.", label(&r.typ), label(&r.kennung())),
            );
            self.properties(obj, &key, &r.kennung(), &[
                ("Profile", identifier(&r.querschnitt.text())),
                ("Material", identifier(&stoff(&r.stoff).map_or(r.stoff.clone(), |m| m.name))),
                ("Length", length(r.laenge())),
                ("CrossSectionArea", area(r.querschnitt.flaeche())),
                ("NetVolume", volume(r.volumen())),
            ]);
            contained.push(obj);
        }
    }
}
