//! BIM-28 · Referenzhotel im echten Fenster. Alle Bilder zeigen dasselbe
//! Modell, das der Einstieg über die Fachoperationen aufbaut.
use super::technikbild;
use crate::{
    app::Plan,
    einstieg::Action,
    kern::Pt,
    querschnitt::Axis,
    referenzgebaeude::bauen,
    referenzhotel::{GEBAEUDE, NAME},
};

pub(super) const NAMEN: [&str; 9] = [
    "Hotel-Auswahl",
    "Hotel-3D",
    "Hotel-3D-Dach",
    "Hotel-EG",
    "Hotel-OG1",
    "Hotel-OG2",
    "Hotel-OG3",
    "Hotel-Schnitt-quer",
    "Hotel-Schnitt-laengs",
];

pub(super) fn screen(p: &mut Plan, ix: usize) {
    if ix == 0 {
        technikbild::schliessen(p);
        p.section.open = false;
        p.run_entry_action(Action::Referenzgebaeude);
        return;
    }
    p.entry.open = false;
    if ix == 1 || p.title != NAME {
        let q = bauen(&GEBAEUDE).expect(NAME);
        p.show_reference(&GEBAEUDE, q);
    }
    p.section.open = false;
    p.perspective = ix <= 2;
    p.fit = true;
    match ix {
        1 => {}
        // Steiler Blick auf Gefälledämmung, Gründach und Seilsystem.
        2 => {
            assert!(p.switch_floor(3));
            p.view.yaw = 0.5;
            p.view.pitch = 1.1;
        }
        3..=6 => assert!(p.switch_floor(ix - 3)),
        // Durch die ersten Läufe im westlichen Treppenhaus.
        7 => schnitt(p, Pt::new(0.875, -1.5), Pt::new(0.875, 15.5)),
        // Durch Küche, Aufzug und beide Treppenhäuser.
        _ => schnitt(p, Pt::new(-1.5, 4.9), Pt::new(37.5, 4.9)),
    }
}
fn schnitt(p: &mut Plan, a: Pt, b: Pt) {
    assert!(p.switch_floor(0));
    p.book.section = Some(Axis { a, b });
    p.open_section();
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Context;

    #[test]
    fn jedes_bild_des_referenzhotels_laesst_sich_herstellen() {
        let c = Context::default();
        let mut p = Box::new(Plan::new(&c));
        p.entry.open = false;
        p.konto.ohne_ki();
        for ix in (0..NAMEN.len()).chain([1, 0]) {
            screen(&mut p, ix);
            for _ in 0..3 {
                let _ = c.run(Default::default(), |c| p.ui(c));
            }
            assert_eq!(p.entry.open, ix == 0, "{}", NAMEN[ix]);
            assert_eq!(p.section.open, ix >= 7, "{}", NAMEN[ix]);
        }
    }
}
