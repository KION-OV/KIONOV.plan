//! BIM-34 · Nutzungseinheiten als IfcZone über ihren IfcSpace. Geschrieben
//! werden nur Einheiten mit mindestens einem ausgegebenen Raum.
use super::*;

impl File {
    pub(super) fn nutzungseinheiten(&mut self, doc: &Doc, book: &Book) {
        if book.einheiten.liste.is_empty() {
            return;
        }
        let s = crate::einheiten::rechnen(doc, book);
        for (id, e) in &book.einheiten.liste {
            let raeume: Vec<Id> = e.raeume.keys().filter_map(|k| self.raeume.get(k).copied()).collect();
            let Some(w) = s.einheit(*id).filter(|_| !raeume.is_empty()) else { continue };
            let key = format!("unit/{id}");
            let name = if e.nummer.is_empty() { e.kennung() } else { e.nummer.clone() };
            let lang = if e.name.is_empty() { "$".to_owned() } else { label(&e.name) };
            let zone = self.root("ZONE", &key, &name, &format!("{},{lang}", label(e.nutzung.titel())));
            self.root("RELASSIGNSTOGROUP", &key, "", &format!("({}),$,#{zone}", refs(&raeume)));
            let mut werte = vec![
                ("NetFloorArea", area(w.nrf)),
                ("OutdoorArea", area(w.frei)),
                ("Location", format!("IFCTEXT({})", text(&w.lage))),
            ];
            if let Some(v) = w.ergebnis {
                werte.push(("CreditedArea", area(v)));
                werte.push(("CreditedAreaType", format!("IFCTEXT({})", text(&s.mass))));
                werte.push(("CreditedAreaRule", format!("IFCTEXT({})", text(&s.wohnquelle))));
                werte.push(("AreaWithoutRule", area(w.wohn.offen)));
            }
            self.properties(zone, &key, &e.kennung(), &werte);
        }
    }
}
