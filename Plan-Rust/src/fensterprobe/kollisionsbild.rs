//! KOD-04, KOD-05 · Modellstände, Kollisionen und Wartungsräume im echten
//! Fenster, mit den synthetischen Prüffällen aus den Handrechnungen.
use super::technikbild;
use crate::app::Plan;

pub(super) const NAMEN: [&str; 8] = [
    "Staende-Alle-Befunde",
    "Staende-Ersetzt",
    "Staende-Geaendert",
    "Kollisionen-Befunde",
    "Kollisionen-Grundriss",
    "Kollisionen-Ausnahme",
    "Kollisionen-Ausnahme-verfallen",
    "Kollisionen-Wartungsbereich",
];
/// Bilder zu KOD-04.
const STAENDE: usize = 3;

pub(super) fn screen(p: &mut Plan, ix: usize) {
    technikbild::schliessen(p);
    p.land_tools = None;
    p.staende = Default::default();
    p.kollision = Default::default();
    if ix < STAENDE {
        p.staende_zeigen(ix);
    } else {
        p.kollision_zeigen(ix - STAENDE);
    }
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
            // Bild 4 zeigt den Grundriss ohne geöffneten Bereich.
            assert_eq!(p.staende.open, ix < STAENDE, "{}", NAMEN[ix]);
            assert_eq!(p.kollision.open, ix >= STAENDE && ix != 4, "{}", NAMEN[ix]);
        }
    }
}
