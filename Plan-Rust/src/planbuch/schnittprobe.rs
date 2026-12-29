//! PLN-14 · Ein Ausführungsblatt für die Prüfbilder im Planbuch zeigen, ohne
//! den Plansatz abzuleiten. Der Blattentwurf bleibt ungespeichert.
use super::*;

impl Plan {
    pub(crate) fn ausfuehrungsblatt_zeigen(&mut self, art: &str, objekt: &str) -> Result<(), String> {
        let quelle = Source::Fach(art.into(), objekt.into());
        self.open_sheets();
        let view = View::new(quelle, &self.book, 12., 12., 50);
        let nr = "P-01";
        let blatt = Sheet {
            nr: nr.into(),
            name: view.source.label(&self.book.meta, &self.book),
            index: String::new(),
            format: 2,
            views: vec![view],
            ..Default::default()
        };
        let e = &mut self.sheets;
        e.draft.pages.retain(|p| p.nr != nr);
        e.draft.pages.push(blatt);
        e.page = e.draft.pages.len() - 1;
        e.active = 0;
        Ok(())
    }
}
