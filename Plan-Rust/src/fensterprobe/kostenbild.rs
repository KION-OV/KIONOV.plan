//! KOS-03 · Laufende Baukosten mit Keller und Schornstein sowie mit Baugrube
//! und Garten im echten Fenster. Prüfhaus, Grundstück und Preise sind
//! erfunden.
use super::{kellerbild, schornsteinbild};
use crate::{
    app::Plan,
    gelaende::{erdarbeit::hanghaus::formen::garten::kosten as gartenkosten, Site},
    richtpreise::probe,
};

pub(super) const NAMEN: [&str; 2] = ["Baukosten-Keller", "Baukosten-Aussenanlagen"];

pub(super) fn screen(p: &mut Plan, ix: usize) {
    probe::geladen();
    p.keller = Default::default();
    p.schornstein = Default::default();
    kellerbild::haus(p, "Baukosten");
    if ix == 0 {
        schornsteinbild::dach(p);
        schornsteinbild::tu(p, &schornsteinbild::zug());
        schornsteinbild::tu(p, &schornsteinbild::ofen());
    } else {
        // Baugrube und Garten auf dem Prüfgrundstück aus LAND-07.
        p.book.keller = Default::default();
        p.book.site = Site::grubenbeispiel().and_then(|s| gartenkosten::anlegen(s, false)).expect("Prüfgrundstück");
    }
    p.open_costs();
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Context;

    #[test]
    fn jedes_kostenbild_laesst_sich_herstellen() {
        let c = Context::default();
        let mut p = Box::new(Plan::new(&c));
        p.entry.open = false;
        p.konto.ohne_ki();
        for ix in (0..NAMEN.len()).chain((0..NAMEN.len()).rev()) {
            screen(&mut p, ix);
            for _ in 0..3 {
                let _ = c.run(Default::default(), |c| p.ui(c));
            }
            assert!(p.costs.open, "{}", NAMEN[ix]);
        }
    }
}
