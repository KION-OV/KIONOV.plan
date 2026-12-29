//! ENT-04 · Papierplan vom schrägen Foto bis zum Bestand im echten Fenster, mit
//! den erfundenen Vorlagen aus der Handrechnung.
use super::technikbild;
use crate::app::Plan;

pub(super) const NAMEN: [&str; 9] = [
    "Papierplan-Blattecken",
    "Papierplan-Massstab",
    "Papierplan-Vorschlag",
    "Papierplan-Offene-Stellen",
    "Papierplan-Korrektur",
    "Papierplan-Masse",
    "Papierplan-Scan-und-Foto",
    "Papierplan-Bestand",
    "Papierplan-Ausrichten",
];

pub(super) fn screen(p: &mut Plan, ix: usize) {
    technikbild::schliessen(p);
    p.land_tools = None;
    if let Err(e) = p.papierplan_zeigen(ix) {
        p.note(e, true);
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
        for ix in 0..NAMEN.len() {
            technikbild::schliessen(&mut p);
            p.papierplan_zeigen(ix).unwrap_or_else(|e| panic!("{}: {e}", NAMEN[ix]));
            for _ in 0..3 {
                let _ = c.run(Default::default(), |c| p.ui(c));
            }
            // Bild 8 zeigt den Bestand im Grundriss ohne geöffneten Bereich.
            assert_eq!(p.papierplan.open, ix != 7, "{}", NAMEN[ix]);
        }
    }
}
