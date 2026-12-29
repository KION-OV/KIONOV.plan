//! PLN-13 · Ausführungsgrundriss im echten Fenster. Alle Gebäude sind
//! erfunden. Das erste Bild entsteht zusätzlich als PDF.
use super::technikbild;
use crate::{
    app::Plan,
    referenzgebaeude::{bauen, LISTE},
};
use eframe::egui::vec2;

pub(super) const NAMEN: [&str; 6] = [
    "Ausfuehrungsgrundriss-Wohnhaus",
    "Ausfuehrungsgrundriss-Ausschnitt-Raum",
    "Ausfuehrungsgrundriss-Ausschnitt-Treppe",
    "Ausfuehrungsgrundriss-Millimeter",
    "Ausfuehrungsgrundriss-Umbau",
    "Ausfuehrungsgrundriss-Hotel",
];

pub(super) fn screen(p: &mut Plan, ix: usize) {
    technikbild::schliessen(p);
    p.entry.open = false;
    p.entscheidungen.open = false;
    p.phases.open = false;
    p.section.open = false;
    p.sheets = Default::default();
    let (haus, ebene) = match ix {
        4 => (&LISTE[1], 0),
        5 => (&LISTE[2], 1),
        _ => (&LISTE[0], 1),
    };
    p.show_reference(haus, bauen(haus).expect(haus.name));
    p.perspective = false;
    if ix == 3 {
        let auftrag = crate::ausfuehrung::auftrag::Auftrag::aus_json(r#"{"auftrag":"vorgaben","schreibweise":"millimeter"}"#);
        auftrag.and_then(|a| a.ausfuehren(p)).expect("Schreibweise");
    }
    p.ausfuehrungsgrundriss_muster(ebene).expect(NAMEN[ix]);
    match ix {
        // Der Raum oben links samt den Ketten davor.
        1 => p.blatt_vergroessern("18,43 m²", vec2(210., 140.)),
        2 => p.blatt_vergroessern("17 Stg", vec2(150., 100.)),
        _ => Ok(()),
    }
    .expect(NAMEN[ix]);
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Context;

    #[test]
    fn jedes_bild_des_ausfuehrungsgrundrisses_laesst_sich_herstellen() {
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
        assert!(crate::planbuch::pdf(&p.doc, &p.book).is_ok());
    }
}
