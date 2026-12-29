//! REG-04 · Seite „Grundstück“ der Dachentwässerung im echten Fenster, mit dem
//! synthetischen Abnahmefall aus der Handrechnung.
use super::technikbild;
use crate::app::Plan;

pub(super) const NAMEN: [&str; 4] = [
    "Entwaesserung-Senke-Ueberlauf",
    "Entwaesserung-Strecke-Rechenweg",
    "Entwaesserung-ohne-Ziel",
    "Entwaesserung-Ziel-eintragen",
];

pub(super) fn screen(p: &mut Plan, ix: usize) {
    technikbild::schliessen(p);
    p.land_tools = None;
    p.entwaesserung_zeigen(ix);
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Context;

    #[test]
    fn jedes_entwaesserungsbild_laesst_sich_herstellen() {
        let c = Context::default();
        let mut p = Box::new(Plan::new(&c));
        p.entry.open = false;
        p.konto.ohne_ki();
        for ix in (0..NAMEN.len()).chain((0..NAMEN.len()).rev()) {
            screen(&mut p, ix);
            for _ in 0..3 {
                let _ = c.run(Default::default(), |c| p.ui(c));
            }
            assert!(p.entwaesserung.open, "{}", NAMEN[ix]);
        }
    }
}
