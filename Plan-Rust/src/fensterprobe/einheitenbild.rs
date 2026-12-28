//! BIM-34 · Nutzungseinheiten und Flächen im echten Fenster. Alle Bilder
//! zeigen den Abnahmefall aus `Test/BIM-34`.
use super::technikbild;
use crate::{
    app::Plan,
    einheiten::{pruefhaus, Auftrag},
};

pub(super) const NAMEN: [&str; 8] = [
    "Einheiten-Plan-EG",
    "Einheiten-Plan-DG",
    "Einheiten-Differenz",
    "Einheiten-Raumauswahl",
    "Einheiten-Geschosse",
    "Einheiten-Rechenregeln",
    "Einheiten-Wahl-im-Plan",
    "Einheiten-Planblatt",
];

pub(super) fn screen(p: &mut Plan, ix: usize) {
    technikbild::schliessen(p);
    p.entry.open = false;
    p.section.open = false;
    let mut q = pruefhaus::haus().expect(pruefhaus::NAME);
    p.load_project(std::mem::take(&mut q.doc), std::mem::take(&mut q.book), pruefhaus::NAME);
    p.perspective = false;
    p.ng.stamps = true;
    p.ng.agenda = false;
    p.fit = true;
    assert!(p.switch_floor(usize::from(ix == 1)));
    if ix == 2 {
        // Erst der Ausgangsstand, dann die versetzte Wand.
        p.einheiten_stand();
        pruefhaus::trennwand_versetzen(p).expect("Trennwand");
    }
    let (bereich, einheit) = match ix {
        1 | 3 => (0, Some(3)),
        6 => (0, Some(2)),
        4 => (1, None),
        5 => (2, None),
        _ => (0, None),
    };
    p.einheiten.zeigen(bereich, einheit);
    if ix == 6 {
        p.einheiten_wahl_beginnen();
    }
    if ix == 7 {
        Auftrag::Drucken { sichtbar: true }.ausfuehren(p).expect("Farbiger Plan für Blätter");
        p.book.meta.scale = 100;
        p.einheiten.fenster = false;
        p.open_output(0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Context;

    #[test]
    fn jedes_bild_der_nutzungseinheiten_laesst_sich_herstellen() {
        let c = Context::default();
        let mut p = Box::new(Plan::new(&c));
        p.entry.open = false;
        p.konto.ohne_ki();
        for ix in 0..NAMEN.len() {
            screen(&mut p, ix);
            for _ in 0..3 {
                let _ = c.run(Default::default(), |c| p.ui(c));
            }
            assert!(p.einheiten.fenster != p.out.open, "{}", NAMEN[ix]);
            assert_eq!(p.einheiten_stand().einheiten.len(), 4, "{}", NAMEN[ix]);
            assert!(p.einheiten_stand().hinweise.is_empty(), "{:?}", p.einheiten_stand().hinweise);
        }
    }
}
