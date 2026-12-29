//! IFC-10 · Bauteile aus einer IFC-Datei im echten Fenster, mit der
//! synthetischen Prüfdatei aus Test/IFC-10.
use super::technikbild;
use crate::app::Plan;

pub(super) const NAMEN: [&str; 4] = [
    "Fachbauteile-Auswahl",
    "Fachbauteile-Offen",
    "Fachbauteile-Uebersicht",
    "Fachbauteile-Grundriss",
];

pub(super) fn screen(p: &mut Plan, ix: usize) {
    technikbild::schliessen(p);
    p.land_tools = None;
    p.perspective = false;
    p.fachbauteile_zeigen(ix);
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Context;

    #[test]
    fn jedes_bild_laesst_sich_herstellen() {
        let c = Context::default();
        let mut p = Box::new(Plan::new(&c));
        p.entry.open = false;
        p.konto.ohne_ki();
        for ix in (0..NAMEN.len()).chain((0..NAMEN.len()).rev()) {
            screen(&mut p, ix);
            for _ in 0..3 {
                let _ = c.run(Default::default(), |c| p.ui(c));
            }
            assert_eq!(p.references.open, ix < 3, "{}", NAMEN[ix]);
            assert_eq!(p.book.fachbauteile.offen.len(), if ix == 0 { 0 } else { 3 });
        }
    }
}
