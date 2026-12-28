//! LAND-09 · Freianlagen im echten Fenster, mit dem synthetischen Garten auf
//! dem Hanggrundstück aus LAND-05.
use super::technikbild;
use crate::app::Plan;

pub(super) const NAMEN: [&str; 4] = [
    "Freianlagen-3D",
    "Freianlagen-Lageplan",
    "Freianlagen-Konflikt",
    "Freianlagen-Pruefen",
];

pub(super) fn screen(p: &mut Plan, ix: usize) {
    technikbild::schliessen(p);
    p.land_tools = None;
    p.garten_zeigen(ix);
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Context;

    #[test]
    fn jedes_gartenbild_laesst_sich_herstellen() {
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
