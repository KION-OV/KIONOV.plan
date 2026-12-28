//! LAND-10 · Leitungen im Außenbereich als IfcPipeSegment oder
//! IfcCableSegment, Schächte als IfcDistributionChamberElement. Geschrieben
//! wird nur, was Durchmesser und Höhen hat. Alles andere bleibt im Plan.
use super::*;
use crate::aussenleitungen::{laeufe, rohrkoerper, schachtkoerper, Kote, Sparte, Teil, Zustand};
use crate::baukoerper::Face;

fn status(z: Zustand) -> &'static str {
    match z {
        Zustand::Bestand => "EXISTING",
        Zustand::Geplant => "NEW",
        Zustand::Stillgelegt => "NOTKNOWN",
    }
}

impl File {
    /// `z` ist die Höhe des untersten Geschosses über Projekt-Null.
    pub(super) fn aussenleitungen(&mut self, level: Location, d: &Doc, b: &Book, z: f64, contained: &mut Vec<Id>) {
        let e = &b.aussenleitungen;
        if e.leer() {
            return;
        }
        let null = b.site.projektnull() + z;
        for l in laeufe(d, b) {
            let leitung = &e.leitungen[&l.id];
            let Some(da) = leitung.aussen else { continue };
            let mut faces = Vec::new();
            rohrkoerper(&l, da, null, |points| faces.push(Face { points, color: [0; 3] }));
            if faces.is_empty() {
                continue;
            }
            let (kind, art) = match leitung.sparte {
                Sparte::Strom | Sparte::Telekom => ("CABLESEGMENT", "CABLESEGMENT"),
                _ => ("PIPESEGMENT", "RIGIDSEGMENT"),
            };
            let tag = Teil::Leitung(l.id).kennung();
            let (lang, ganz) = l.rohrlaenge();
            let mut werte = vec![
                ("Status", identifier(status(leitung.zustand))),
                ("System", identifier(leitung.sparte.titel())),
                ("OuterDiameter", length(da)),
                (if ganz { "Length3D" } else { "PlanLength" }, length(lang)),
                ("PositionSource", identifier(leitung.lage.herkunft.titel())),
            ];
            if let Some(g) = leitung.lage.genauigkeit {
                werte.push(("PositionAccuracy", length(g)));
            }
            if !leitung.baustoff.is_empty() {
                werte.push(("Material", identifier(&leitung.baustoff)));
            }
            if !leitung.betreiber.is_empty() {
                werte.push(("Operator", identifier(&leitung.betreiber)));
            }
            let obj = self.aussenteil(level, kind, art, &tag, leitung.name(), &faces, leitung.sparte, &werte);
            contained.push(obj);
        }
        for (&i, s) in &e.schaechte {
            let mut faces = Vec::new();
            schachtkoerper(s, null, |points| faces.push(Face { points, color: [0; 3] }));
            if faces.is_empty() {
                continue;
            }
            let tag = Teil::Schacht(i).kennung();
            let hoehe = |k: &Option<Kote>| k.as_ref().map(|k| length(k.z));
            let mut werte = vec![
                ("Status", identifier(status(s.zustand))),
                ("System", identifier(s.sparte.titel())),
                ("PositionSource", identifier(s.lage.herkunft.titel())),
            ];
            for (name, wert) in [
                ("OuterDiameter", s.durchmesser.map(length)),
                ("CoverLevel", hoehe(&s.deckel)),
                ("InvertLevel", hoehe(&s.sohle)),
                ("Depth", s.tiefe().map(length)),
            ] {
                werte.extend(wert.map(|w| (name, w)));
            }
            let art = "INSPECTIONCHAMBER";
            let obj = self.aussenteil(level, "DISTRIBUTIONCHAMBERELEMENT", art, &tag, s.name(), &faces, s.sparte, &werte);
            contained.push(obj);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn aussenteil(
        &mut self,
        level: Location,
        kind: &str,
        art: &str,
        tag: &str,
        name: &str,
        faces: &[Face],
        sparte: Sparte,
        werte: &[(&str, String)],
    ) -> Id {
        let shape = self.triangulated(faces, sparte.farbe());
        let at = self.place(level.place, 0., 0., 0., None);
        let key = format!("utility/{tag}");
        let obj = self.root(kind, &key, name, &format!("$,#{at},#{shape},{},.{art}.", label(tag)));
        self.properties(obj, &key, tag, werte);
        self.systems.entry(format!("Außenbereich · {}", sparte.titel())).or_default().push(obj);
        obj
    }
}
