//! BIM-35 · Raum- und Geschosstypen als IfcGroup. Jeder Typ ist eine Gruppe
//! seiner Vorkommen, jedes Vorkommen eine Gruppe seiner eigenen Bauteile. Die
//! Bauteile selbst stehen unverändert einzeln im Geschoss.
use super::*;

/// Gehört diese Klasse zu den Bauteilen, die ein Vorkommen führt?
pub(super) fn merken(kind: &str, key: &str) -> bool {
    const TEILE: [&str; 8] = ["item/", "furniture/", "ausbau/", "column/", "beam/", "shaft/", "lift/", "stair/"];
    let bauteil = !kind.starts_with("REL") && !kind.ends_with("TYPE") && kind != "PROPERTYSET" && kind != "OPENINGELEMENT";
    bauteil && TEILE.iter().any(|t| key.starts_with(t))
}

impl File {
    pub(super) fn raumtypen(&mut self, book: &Book) {
        let mut raeume: BTreeMap<u32, Id> = BTreeMap::new();
        for t in crate::raumtypen::gruppen::gruppen(book) {
            let mut alle = Vec::with_capacity(t.vorkommen.len());
            for v in &t.vorkommen {
                let mut ids: Vec<Id> = Vec::new();
                for k in &v.bauteile {
                    if k.ends_with('/') {
                        ids.extend(self.elemente.range(k.clone()..).take_while(|(e, _)| e.starts_with(k)).map(|(_, id)| *id));
                    } else {
                        ids.extend(self.elemente.get(k));
                    }
                }
                ids.extend(v.raeume.iter().filter_map(|r| raeume.get(r)));
                let key = format!("raumtyp/{}/{}", t.nr, v.id);
                let id = self.root("GROUP", &key, &v.name, &label(t.art));
                if !ids.is_empty() {
                    self.root("RELASSIGNSTOGROUP", &key, "", &format!("({}),$,#{id}", refs(&ids)));
                }
                let bool = |v: bool| format!("IFCBOOLEAN({})", if v { ".T." } else { ".F." });
                let mut werte = vec![
                    ("RoomType", identifier(&t.name)),
                    ("Mirrored", bool(v.lage.gespiegelt)),
                    ("RotationDegree", format!("IFCREAL({})", real(v.lage.winkel.rem_euclid(360.)))),
                    ("DeviationCount", format!("IFCINTEGER({})", v.abweichungen.len())),
                ];
                if !v.abweichungen.is_empty() {
                    werte.push(("Deviations", format!("IFCTEXT({})", label(&v.abweichungen.join("; ")))));
                }
                self.properties(id, &key, &format!("RT-{:02}.{:03}", t.nr, v.id), &werte);
                raeume.insert(v.id, id);
                alle.push(id);
            }
            let key = format!("raumtyp/{}", t.nr);
            let id = self.root("GROUP", &key, &t.name, &label(t.art));
            if !alle.is_empty() {
                self.root("RELASSIGNSTOGROUP", &key, "", &format!("({}),$,#{id}", refs(&alle)));
            }
            let anzahl = [("InstanceCount", format!("IFCINTEGER({})", alle.len()))];
            self.properties(id, &key, &format!("RT-{:02}", t.nr), &anzahl);
        }
    }
}
