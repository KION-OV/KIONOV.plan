//! KOD-04 bis KOD-06 · Modellstände, Kollisionen, Wartungsräume und
//! Durchbrüche im echten Fenster, mit den synthetischen Prüffällen aus den Handrechnungen.
use super::technikbild;
use crate::app::Plan;

pub(super) const NAMEN: [&str; 13] = [
    "Staende-Alle-Befunde",
    "Staende-Ersetzt",
    "Staende-Geaendert",
    "Kollisionen-Befunde",
    "Kollisionen-Grundriss",
    "Kollisionen-Ausnahme",
    "Kollisionen-Ausnahme-verfallen",
    "Kollisionen-Wartungsbereich",
    "Durchbruch-Anfrage",
    "Durchbruch-Tragwerk",
    "Durchbruch-Hergestellt",
    "Durchbruch-Neue-Pruefung",
    "Durchbruch-Grundriss",
];
/// Bilder zu KOD-04.
const STAENDE: usize = 3;
/// Erstes Bild zu KOD-06.
const DURCHBRUCH: usize = 8;

pub(super) fn screen(p: &mut Plan, ix: usize) {
    technikbild::schliessen(p);
    p.land_tools = None;
    p.staende = Default::default();
    p.kollision = Default::default();
    if ix < STAENDE {
        p.staende_zeigen(ix);
    } else if ix >= DURCHBRUCH {
        p.durchbruch_zeigen(ix - DURCHBRUCH);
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
            // Bild 4 und 12 zeigen den Grundriss ohne geöffneten Bereich.
            assert_eq!(p.staende.open, ix < STAENDE, "{}", NAMEN[ix]);
            assert_eq!(p.kollision.open, ix >= STAENDE && ix != 4 && ix != 12, "{}", NAMEN[ix]);
        }
    }
}
