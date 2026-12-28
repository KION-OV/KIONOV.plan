//! BIM-20 · Referenzwohnhaus im echten Fenster. Alle Bilder zeigen dasselbe
//! Modell, das der Einstieg über die Fachoperationen aufbaut.
use super::technikbild;
use crate::{
    app::Plan,
    einstieg::Action,
    kern::Pt,
    querschnitt::Axis,
    referenzgebaeude::bauen,
    referenzwohnhaus::{GEBAEUDE, NAME},
};

pub(super) const NAMEN: [&str; 10] = [
    "Referenz-Einstieg",
    "Referenz-3D",
    "Referenz-3D-Anbau",
    "Referenz-Keller",
    "Referenz-EG",
    "Referenz-OG",
    "Referenz-Schnitt",
    "Referenz-Umbau-EG",
    "Referenz-Umbau-OG",
    "Referenz-Auswahl", // BIM-27
];

pub(super) fn screen(p: &mut Plan, ix: usize) {
    if ix == 0 {
        technikbild::schliessen(p);
        p.section.open = false;
        p.open_entry();
        return;
    }
    if ix == 9 {
        technikbild::schliessen(p);
        p.section.open = false;
        p.phases.open = false;
        p.run_entry_action(Action::Referenzgebaeude);
        return;
    }
    p.entry.open = false;
    if ix == 1 || p.title != NAME {
        let q = bauen(&GEBAEUDE).expect(NAME);
        p.show_reference(&GEBAEUDE, q);
    }
    p.phases.open = false;
    p.section.open = false;
    p.perspective = ix <= 2;
    p.fit = true;
    match ix {
        1 => {}
        2 => {
            p.view.yaw = -0.65;
            p.view.pitch = 0.5;
        }
        3..=5 => {
            assert!(p.switch_floor(ix - 3));
        }
        // Quer durch Treppenlauf, Satteldach und Anbau.
        6 => {
            assert!(p.switch_floor(1));
            p.book.section = Some(Axis { a: Pt::new(-1.5, 4.6), b: Pt::new(15.5, 4.6) });
            p.open_section();
        }
        _ => {
            assert!(p.switch_floor(ix - 6));
            p.run_entry_action(Action::Phases);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Context;

    #[test]
    fn jedes_bild_des_referenzwohnhauses_laesst_sich_herstellen() {
        let c = Context::default();
        let mut p = Box::new(Plan::new(&c));
        p.entry.open = false;
        p.konto.ohne_ki();
        for ix in (0..NAMEN.len()).chain([1, 0]) {
            screen(&mut p, ix);
            for _ in 0..3 {
                let _ = c.run(Default::default(), |c| p.ui(c));
            }
            assert_eq!(p.entry.open, ix == 0 || ix == 9, "{}", NAMEN[ix]);
            assert_eq!(p.section.open, ix == 6, "{}", NAMEN[ix]);
            assert_eq!(p.phases.open, ix == 7 || ix == 8, "{}", NAMEN[ix]);
        }
    }
}
