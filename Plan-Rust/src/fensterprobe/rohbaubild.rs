//! PLN-15 · Rohbaupläne im echten Fenster. Alle Bilder zeigen das Prüfhaus aus
//! `Test/PLN-15/Handrechnung.md`. Die Blätter entstehen über denselben Auftrag
//! wie im Planbuch und beim KI-Agenten.
use super::technikbild;
use crate::{app::Plan, ausfuehrung::rohbauplan::beispiel, planbuch::Auftrag};

pub(super) const NAMEN: [&str; 5] = [
    "Rohbau-Fundamentplan",
    "Rohbau-Schalplan",
    "Rohbau-Schalplan-Dachplatte",
    "Rohbau-Aussparungsplan",
    "Rohbau-Aussparungsplan-angefragt",
];

pub(super) fn screen(p: &mut Plan, ix: usize) {
    technikbild::schliessen(p);
    p.section.open = false;
    p.sheets = Default::default();
    beispiel::laden(p, ix != 4);
    p.perspective = false;
    p.fit = true;
    Auftrag::Ausfuehrungssatz.ausfuehren(p).expect("Ausführungssatz");
    p.blatt_oeffnen(["FU-01", "SP-01", "SP-02", "AP-01", "AP-01"][ix]).expect(NAMEN[ix]);
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Context;

    #[test]
    fn jedes_bild_der_rohbauplaene_laesst_sich_herstellen() {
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

    /// Von Hand und durch den KI-Agenten läuft derselbe Auftrag. Ein Schritt
    /// zurück entfernt alle Blätter wieder.
    #[test]
    fn der_ausfuehrungssatz_ist_ein_schritt_im_verlauf() {
        let mut p = Box::new(Plan::new(&Context::default()));
        p.konto.ohne_ki();
        beispiel::laden(&mut p, true);
        let schritte = p.back.len();
        Auftrag::Ausfuehrungssatz.ausfuehren(&mut p).unwrap();
        assert_eq!(p.back.len(), schritte + 1);
        for nr in ["FU-01", "SP-01", "SP-02", "AP-01"] {
            p.blatt_oeffnen(nr).unwrap();
        }
    }
}
