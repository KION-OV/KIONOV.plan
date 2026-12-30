//! HEI-03 · Verteilerschränke und Rohre im Feld. Die gemeinsame Trasse
//! von Vor- und Rücklauf liefert eine Länge, keine zwei gemessenen Achsen.
use super::*;
use crate::{baukoerper::Face, fussbodenheizung as heizung};

impl File {
    pub(super) fn heizkreise(
        &mut self,
        doc: &Doc,
        b: &Book,
        level: Location,
        i: usize,
        z: f64,
        enthalten: &mut Vec<Id>,
    ) {
        if b.fussbodenheizung.is_empty() {
            return;
        }
        let v = heizung::verlegung(doc, b);
        let system = "Fußbodenheizung";
        for x in v.verteiler.iter().filter(|x| x.ebene == i) {
            let schrank = &b.fussbodenheizung.verteiler[&x.id];
            let h = crate::ausbau::geometrie::hoehen(doc, b, i).ffb - z;
            let at = self.place(level.place, 0., 0., h, None);
            let profil = self.profile(&x.umriss, &[]);
            let form = self.prism(profil, schrank.hoehe, 0xe4ddd6);
            let key = format!("fussbodenheizung/verteiler/{}", x.id);
            let tag = heizung::verteilerkennung(x.id);
            let obj = self.root(
                "BUILDINGELEMENTPROXY",
                &key,
                &x.titel,
                &format!("$,#{at},#{form},{},.NOTDEFINED.", label(&tag)),
            );
            self.properties(
                obj,
                &key,
                &tag,
                &[
                    ("System", identifier(system)),
                    ("Circuits", format!("IFCINTEGER({})", x.kreise)),
                ],
            );
            self.systems.entry(system.into()).or_default().push(obj);
            enthalten.push(obj);
        }
        for r in v.raeume.iter().filter(|r| r.ebene == i) {
            let (Some(a), Some(rohr)) = (&r.aufbau, &r.rohr) else {
                continue;
            };
            let Some(mm) = rohr.radius_mm else { continue };
            for k in r.kreise.iter().filter(|k| !k.veraltet && !k.bogenfehler) {
                let Some(weg) = &k.feldweg else { continue };
                let mut flaechen = Vec::new();
                heizung::feldkoerper(weg, rohr.aussen, a.unten - z, |points| {
                    let f = Face {
                        points,
                        color: [0; 3],
                    };
                    if keller::echt(&f) {
                        flaechen.push(f);
                    }
                });
                if flaechen.is_empty() {
                    continue;
                }
                let form = self.triangulated(&flaechen, 0xc45c30);
                let at = self.place(level.place, 0., 0., 0., None);
                let key = format!("fussbodenheizung/{}", k.kennung);
                let name = format!("{} · {} · Feldrohr", k.kennung, r.name);
                let obj = self.root(
                    "PIPESEGMENT",
                    &key,
                    &name,
                    &format!("$,#{at},#{form},{},.FLEXIBLESEGMENT.", label(&k.kennung)),
                );
                let mut werte = vec![
                    ("System", identifier(system)),
                    ("Pipe", identifier(&rohr.bezeichnung)),
                    ("OuterDiameter", length(rohr.aussen)),
                    ("WallThickness", length(rohr.wand)),
                    ("MinimumBendRadius", length(mm / 1000.)),
                    ("FieldLength", length(k.feldlaenge)),
                    ("Spacing", length(k.abstand)),
                ];
                if let Some(l) = k.gesamtlaenge {
                    werte.push(("ConnectionLengthEstimate", length(l - k.feldlaenge)));
                }
                if let Some(nr) = &k.nummer {
                    werte.push(("CircuitNumber", identifier(nr)));
                }
                self.properties(obj, &key, &k.kennung, &werte);
                self.systems.entry(system.into()).or_default().push(obj);
                enthalten.push(obj);
            }
        }
    }
}
