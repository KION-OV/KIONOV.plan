//! BIM-36 · Das Tonnendach als ein `IfcRoof` mit `BARREL_ROOF`.
//!
//! Über rechteckigem Dachrand ist der Körper ein Querschnitt, der entlang des
//! Scheitels gezogen wird. Seine Oberseite besteht aus zwei echten Kreisbögen
//! (`IfcArcIndex`), der Überstand aus Geraden. Die Unterseite ist kein Kreis,
//! weil die Dicke lotrecht mit der Neigung wächst. Sie steht als feiner
//! Linienzug in der Datei. Über jedem anderen Dachrand ist das ganze Dach ein
//! fein aufgelöstes Dreiecksnetz.
use super::*;
use crate::baukoerper::dach::tonne::{dachflaechen, netz, querschnitt, Querschnitt};
use crate::baukoerper::{dach::Dach, Body};
use crate::dacheinbau::auswerten;

const FARBE: u32 = 0x7898a2;

impl File {
    /// `v` ist der erste Dachkörper. Seine Kennung trägt das ganze Dach.
    pub(super) fn tonnendach(&mut self, book: &Book, m: &Meta, d: &Dach, v: &Body, level: Location, contained: &mut Vec<Id>) {
        let rep = match querschnitt(d) {
            Some(q) => {
                let solid = self.bogenkoerper(&q);
                self.body(&[solid])
            }
            None => self.triangulated(&netz(d, &[], 0.), FARBE),
        };
        let at = self.place(level.place, 0., 0., 0., None);
        let key = format!("free/{}", v.id);
        let dach = self.root("ROOF", &key, &d.name, &format!("$,#{at},#{rep},{},.BARREL_ROOF.", label(&v.id)));
        let einbauten: Vec<_> = auswerten(book).into_iter().filter(|s| s.gueltig() && s.einbau.dach == d.id).collect();
        let flaechen = dachflaechen(book, d);
        let brutto: f64 = flaechen.iter().map(|f| f.brutto).sum();
        let netto = brutto - flaechen.iter().map(|f| f.abzug).sum::<f64>();
        let mut daten = vec![
            ("GrossArea", area(brutto)),
            ("NetArea", area(netto)),
            ("Thickness", length(v.depth)),
            ("Volume", volume(netto * v.depth)),
            ("VoidCount", format!("IFCINTEGER({})", einbauten.len())),
        ];
        if let Some(f) = flaechen.first() {
            let stich = f.radius * (1. - f.neigung.to_radians().cos());
            daten.push(("PitchDegrees", format!("IFCREAL({})", real(f.neigung))));
            daten.push(("RidgeHeight", length(d.traufe + stich - f.unten)));
            daten.push(("Radius", length(f.radius)));
            daten.push(("Rise", length(stich)));
        }
        self.properties(dach, &key, &v.id, &daten);
        contained.push(dach);
        for s in &einbauten {
            self.dacheinbau(m, s, v, dach, level, contained);
        }
    }

    fn bogenkoerper(&mut self, q: &Querschnitt) -> Id {
        // Gegen den Uhrzeigersinn: Unterseite, dann die Dachhaut zurück.
        let [rand0, traufe0, viertel0, scheitel, viertel1, traufe1, rand1] = q.haut;
        let mut punkte = q.unten.clone();
        let mut linie: Vec<usize> = (1..=punkte.len()).collect();
        let mut dazu = |p: (f64, f64)| {
            punkte.push(p);
            punkte.len()
        };
        if rand1.0 - traufe1.0 > 1e-7 {
            linie.push(dazu(rand1));
        }
        let b = [traufe1, viertel1, scheitel, viertel0, traufe0].map(&mut dazu);
        linie.push(b[0]);
        let mut ende = vec![b[4]];
        if traufe0.0 - rand0.0 > 1e-7 {
            ende.push(dazu(rand0));
        }
        ende.push(1);
        let liste = |i: &[usize]| i.iter().map(|i| i.to_string()).collect::<Vec<_>>().join(",");
        let teile = format!(
            "IFCLINEINDEX(({})),IFCARCINDEX(({})),IFCARCINDEX(({})),IFCLINEINDEX(({}))",
            liste(&linie),
            liste(&b[..3]),
            liste(&b[2..]),
            liste(&ende)
        );
        let koordinaten: Vec<String> = punkte.iter().map(|(x, z)| format!("({},{})", real(*x), real(*z))).collect();
        // Wie bei der räumlichen Liste ergänzt IFC4.3 das Attribut TagList.
        let tags = if self.schema == Schema::Ifc4x3 { ",$" } else { "" };
        let koordinaten = self.entity(format!("IFCCARTESIANPOINTLIST2D(({}){tags})", koordinaten.join(",")));
        let rand = self.entity(format!("IFCINDEXEDPOLYCURVE(#{koordinaten},({teile}),.F.)"));
        let profil = self.entity(format!("IFCARBITRARYCLOSEDPROFILEDEF(.AREA.,$,#{rand})"));
        // Querschnitt mit x quer über das Dach und y nach oben. Gezogen wird
        // entlang des Scheitels. IFC spiegelt die y-Achse des Plans.
        let ort = self.entity(format!("IFCCARTESIANPOINT(({},{},0.))", real(q.ecke.x), real(-q.ecke.y)));
        let achse = self.entity(format!("IFCDIRECTION(({},{},0.))", real(-q.quer.y), real(-q.quer.x)));
        let quer = self.entity(format!("IFCDIRECTION(({},{},0.))", real(q.quer.x), real(-q.quer.y)));
        let lage = self.entity(format!("IFCAXIS2PLACEMENT3D(#{ort},#{achse},#{quer})"));
        self.extrude(profil, lage, q.laenge, FARBE)
    }
}
