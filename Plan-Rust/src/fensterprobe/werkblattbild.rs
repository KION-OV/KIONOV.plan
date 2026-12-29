//! PLN-16 · Werkblätter 1:20 im echten Fenster. Die Blätter entstehen über
//! denselben Auftrag wie im Planbuch und beim KI-Agenten.
use super::technikbild;
use crate::{
    app::Plan,
    ausfuehrung::werkblatt::{beispiel, Auswahl},
    planbuch::Auftrag,
    referenzgebaeude::bauen,
    referenzhotel, referenzwohnhaus,
};

pub(super) const NAMEN: [&str; 5] = [
    "Werkblatt-Fenster",
    "Werkblatt-Tuer",
    "Werkblatt-Treppe",
    "Werkblatt-Treppe-Podest",
    "Werkblatt-Bad",
];

pub(super) fn screen(p: &mut Plan, ix: usize) {
    technikbild::schliessen(p);
    p.entry.open = false;
    p.entscheidungen.open = false;
    p.phases.open = false;
    p.section.open = false;
    p.sheets = Default::default();
    let g = if ix < 3 { &referenzwohnhaus::GEBAEUDE } else { &referenzhotel::GEBAEUDE };
    p.show_reference(g, bauen(g).expect(g.name));
    p.perspective = false;
    if ix == 4 {
        beispiel::einrichten(p).expect("Bad");
    }
    let (auswahl, blatt) = [
        (Auswahl::Fenster, "FE-01"),
        (Auswahl::Tueren, "TU-01"),
        (Auswahl::Treppen, "TR-01"),
        (Auswahl::Treppen, "TR-01"),
        (Auswahl::Baeder, "BA-01"),
    ][ix];
    let gegenstand = (ix == 4).then(|| beispiel::raum(p).expect("Bad"));
    Auftrag::Werkblaetter { auswahl, gegenstand }.ausfuehren(p).expect(NAMEN[ix]);
    p.blatt_oeffnen(blatt).expect(NAMEN[ix]);
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Context;

    #[test]
    fn jedes_werkblatt_laesst_sich_zeigen() {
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
