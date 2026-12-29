//! IFC4 · Stützen und Träger (CAD-13) als IfcColumn und IfcBeam mit
//! trianguliertem Körper, Querschnitt, Baustoff und Mengen.
use super::*;
use crate::ifc_fach::Lage;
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
            let key = format!("column/{}", s.id);
            // IFC-10: Übernommene Stäbe behalten ihr Profil als Extrusion.
            let (sin, cos) = s.drehung.to_radians().sin_cos();
            let l = Lage { o: [s.fuss.x, -s.fuss.y, s.z(&h).0 - z], x: [cos, -sin, 0.], z: [0., 0., 1.] };
            let fremd = self.fremder_stab(&key, &s.querschnitt, &l, s.laenge(&h), level.place, rgb(&s.stoff));
            let (at, shape) = fremd.unwrap_or_else(|| {
                let mut faces = Vec::new();
                let color = ansicht::rgb(&s.stoff);
                ansicht::stuetze_dreiecke(s, &h, -z, |d| faces.push(crate::baukoerper::Face { points: d, color }));
                let shape = self.triangulated(&faces, rgb(&s.stoff));
                (self.place(level.place, 0., 0., 0., None), shape)
            });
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
            self.fremde_angaben(&key, obj); // IFC-10
            contained.push(obj);
        }
        for r in t.traeger.values().filter(|r| r.ebene == i) {
            let key = format!("beam/{}", r.id);
            // IFC-10: Profil quer zur Achse, seine Höhe zeigt nach oben.
            let len = r.laenge();
            let u = [(r.b.x - r.a.x) / len, (r.a.y - r.b.y) / len];
            let mitte = r.z(&h).1 - r.querschnitt.tiefe() / 2. - z;
            let l = Lage { o: [r.a.x, -r.a.y, mitte], x: [-u[1], u[0], 0.], z: [u[0], u[1], 0.] };
            let fremd = self.fremder_stab(&key, &r.querschnitt, &l, len, level.place, rgb(&r.stoff));
            let (at, shape) = fremd.unwrap_or_else(|| {
                let mut faces = Vec::new();
                let color = ansicht::rgb(&r.stoff);
                ansicht::traeger_dreiecke(r, &h, -z, |d| faces.push(crate::baukoerper::Face { points: d, color }));
                let shape = self.triangulated(&faces, rgb(&r.stoff));
                (self.place(level.place, 0., 0., 0., None), shape)
            });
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
            self.fremde_angaben(&key, obj); // IFC-10
            contained.push(obj);
        }
    }
}
