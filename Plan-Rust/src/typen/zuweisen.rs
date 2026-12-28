//! BIM-20 · Wandtyp mit Schichtaufbau anlegen und Wänden zuordnen. Nutzt
//! denselben Entwurf und dieselbe Prüfung wie der Typdialog. Ein Aufruf ist
//! ein Schritt im Verlauf.
use super::*;
use crate::detail::Spec;

impl Plan {
    /// Ordnet den Wänden den Wandtyp `name` zu. Fehlt er im Projekt, entsteht
    /// er mit dem Aufbau `spec`. Ein vorhandener Typ behält seinen Aufbau.
    pub(crate) fn wandtyp_zuweisen(&mut self, name: &str, spec: &Spec, waende: &[u32]) -> Result<(), String> {
        let erste = *waende.first().ok_or("Keine Wand für den Wandtyp gewählt.")?;
        let vorhanden = self
            .book
            .types
            .definitions
            .iter()
            .find(|(_, d)| d.kind == Kind::Wall && d.name == name)
            .map(|(id, _)| *id);
        let mut e = Edit::start(&self.doc, &self.book, Kind::Wall, vorhanden, Some(erste));
        if vorhanden.is_none() {
            e.def.name = name.into();
            e.bind_assembly(spec);
            e.rows.iter_mut().for_each(|r| r.selected = false);
        }
        let hoehe = e.def.mm[1];
        let mut offen: BTreeSet<u32> = waende.iter().copied().collect();
        for r in &mut e.rows {
            if !offen.remove(&r.item.id) {
                continue;
            }
            r.selected = true;
            // Die Dicke folgt dem Typ, eine andere Wandhöhe bleibt lokal.
            r.local = if (r.own[1] - hoehe).abs() > EPS { 2 } else { 0 };
        }
        if let Some(id) = offen.first() {
            return Err(format!("Wand {id} fehlt im Projekt."));
        }
        let v = e.trial(&self.doc, &self.book)?;
        self.try_commit_all(v.doc, v.book, false)
    }
}
