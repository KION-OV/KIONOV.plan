//! LAND-02 · Geländenetz im echten Fenster, mit dem synthetischen Prüffall
//! „Böschung mit Hof und ausgesparter Baugrube“.
use super::technikbild;
use crate::app::Plan;

pub(super) const NAMEN: [&str; 14] = [
    "Gelaendenetz-Lageplan",
    "Gelaendenetz-Raum",
    "Gelaendenetz-Abfrage",
    "Gelaendenetz-Pruefen",
    "Gelaendenetz-Diagonale",
    "Gelaendenetz-Gross",
    // LAND-05
    "Hanganschluesse-Raum",
    "Hangvarianten-Vergleich",
    "Hangvarianten-Pruefen",
    // LAND-08
    "Wege-Laengsprofil",
    "Wege-Schleppkurve",
    "Wege-Pruefen",
    // LAND-11
    "Wasser-Fliesswege",
    "Wasser-Pruefen",
];

pub(super) fn screen(p: &mut Plan, ix: usize) {
    technikbild::schliessen(p);
    p.land_tools = None;
    match ix {
        0..=5 => p.gelaendenetz_zeigen(ix),
        6..=8 => p.hang_zeigen(ix - 6),
        9..=11 => p.wege_zeigen(ix - 9),
        _ => p.wasser_zeigen(ix - 12),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Context;

    #[test]
    fn jedes_gelaendebild_laesst_sich_herstellen() {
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
