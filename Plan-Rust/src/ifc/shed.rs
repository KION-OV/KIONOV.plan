//! BIM-36 · Glasflächen des Sheddachs als IfcWindow. Sie stehen zwischen zwei
//! Dachkörpern und füllen keine Öffnung. Der Körper ist derselbe wie in 3D und
//! im Schnitt.
use super::*;
use crate::baukoerper::dach::{
    daecher,
    wand::{dreiecke, ebene_von},
};

impl File {
    pub(super) fn shedglas(&mut self, book: &Book, m: &Meta, ix: usize, level: Location, contained: &mut Vec<Id>) {
        for d in daecher(book).iter().filter(|d| ebene_von(book, d) == Some(ix)) {
            for g in d.glasbaender() {
                let shape = self.triangulated(&dreiecke(std::slice::from_ref(&g.kopf), 0., [0; 3]), GLASS);
                let at = self.place(level.place, 0., 0., 0., None);
                let key = format!("shedglas/{}", g.id);
                let art = tr(m, ["Shedverglasung", "Vetrata dello shed", "Sawtooth glazing", "Vitrage de shed"]);
                let nummer = g.id.rsplit_once("-g").map_or("", |x| x.1);
                let obj = self.root(
                    "WINDOW",
                    &key,
                    &format!("{} · {art} {nummer}", d.name),
                    &format!("$,#{at},#{shape},{},{},{},.WINDOW.,.NOTDEFINED.,$", label(&g.id), real(g.hoehe), real(g.laenge)),
                );
                let daten = [
                    ("Roof", identifier(&d.id)),
                    ("Width", length(g.laenge)),
                    ("Height", length(g.hoehe)),
                    ("Area", area(g.flaeche)),
                ];
                self.properties(obj, &key, &g.id, &daten);
                contained.push(obj);
            }
        }
    }
}
