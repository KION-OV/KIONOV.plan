//! LAND-06, LAND-07 · Baugrund und Baugrube im echten Fenster, mit den
//! synthetischen Prüffällen beider Pakete.
use super::technikbild;
use crate::app::Plan;

pub(super) const NAMEN: [&str; 8] = [
    "Baugrund-Abweichend",
    "Baugrund-Abgeleitet",
    "Baugrund-Abfrage",
    "Baugrube-Phase-1",
    "Baugrube-Phase-2",
    "Baugrube-Phase-3",
    "Baugrube-Phase-4",
    "Baugrube-Pruefen",
];

pub(super) fn screen(p: &mut Plan, ix: usize) {
    technikbild::schliessen(p);
    p.land_tools = None;
    p.erdbau_zeigen(ix);
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Context;

    #[test]
    fn jedes_erdbaubild_laesst_sich_herstellen() {
        let c = Context::default();
        let mut p = Box::new(Plan::new(&c));
        p.entry.open = false;
        p.konto.ohne_ki();
        for ix in (0..NAMEN.len()).chain((0..NAMEN.len()).rev()) {
            screen(&mut p, ix);
            for _ in 0..3 {
                let _ = c.run(Default::default(), |c| p.ui(c));
            }
            assert!(
                p.land_tools.as_ref().is_some_and(|e| e.pending()),
                "{}",
                NAMEN[ix]
            );
        }
    }
}
