//! PLN-11 · Revision am Blatt im echten Fenster. Alle Bilder zeigen das
//! synthetische Musterhaus mit den Sollwerten aus `Test/PLN-11/Handrechnung.md`.
use super::technikbild;
use crate::app::Plan;

pub(super) const NAMEN: [&str; 6] = [
    "Revision-Laibung",
    "Revision-Grundriss",
    "Revision-Abgleich",
    "Revision-Freigabe",
    "Revision-Plankopf",
    "Revision-Fassung",
];

pub(super) fn screen(p: &mut Plan, ix: usize) {
    technikbild::schliessen(p);
    p.entry.open = false;
    p.entscheidungen.open = false;
    p.phases.open = false;
    p.section.open = false;
    p.sheets = Default::default();
    p.revision_muster(if ix >= 4 { 2 } else { 1 }).expect("Beispielausgabe");
    match ix {
        0 => p.blatt_oeffnen("A-02"),
        1 => p.blatt_oeffnen("A-01"),
        2 => p.revision_abgleich_zeigen(),
        3 => p.revision_pruefung_zeigen(),
        4 => p.blatt_oeffnen("A-02"),
        _ => p.revision_fassung_zeigen(1, 1),
    }
    .expect(NAMEN[ix]);
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Context;

    #[test]
    fn jedes_bild_der_revision_laesst_sich_herstellen() {
        let c = Context::default();
        let mut p = Box::new(Plan::new(&c));
        p.entry.open = false;
        p.konto.ohne_ki();
        for (ix, name) in NAMEN.iter().enumerate() {
            screen(&mut p, ix);
            for _ in 0..3 {
                let _ = c.run(Default::default(), |c| p.ui(c));
            }
            assert!(p.sheets.open, "{name}");
        }
    }
}
