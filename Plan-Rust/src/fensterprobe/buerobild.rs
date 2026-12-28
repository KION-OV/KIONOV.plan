//! BIM-29 · Referenzbüro im echten Fenster: Auswahl, Ansichten von außen,
//! alle verschiedenen Grundrisse, zwei Schnitte und die Planausgabe.
use super::technikbild;
use crate::{
    app::Plan,
    einstieg::Action,
    kern::Pt,
    querschnitt::Axis,
    referenzbuero::{GEBAEUDE, NAME},
    referenzgebaeude::bauen,
};

pub(super) const NAMEN: [&str; 9] = [
    "Buero-Auswahl",
    "Buero-Eingang-3D",
    "Buero-Dach-3D",
    "Buero-EG",
    "Buero-OG1",
    "Buero-Dachaufsicht",
    "Buero-Schnitt-Treppe",
    "Buero-Schnitt-Laengs",
    "Buero-Planausgabe",
];

pub(super) fn screen(p: &mut Plan, ix: usize) {
    p.section.open = false;
    p.out.open = false;
    if ix == 0 {
        technikbild::schliessen(p);
        p.run_entry_action(Action::Referenzgebaeude);
        return;
    }
    p.entry.open = false;
    if p.title != NAME {
        let q = bauen(&GEBAEUDE).expect(NAME);
        p.show_reference(&GEBAEUDE, q);
    }
    p.perspective = ix <= 2;
    p.fit = true;
    match ix {
        // Von Süden auf den Haupteingang.
        1 => (p.view.yaw, p.view.pitch) = (0.65, 0.35),
        // Steil auf Solarfeld, Lüfter und Dachausstieg.
        2 => (p.view.yaw, p.view.pitch) = (0.65, 0.95),
        3 => assert!(p.switch_floor(0)),
        4 => assert!(p.switch_floor(1)),
        5 => assert!(p.switch_floor(3)),
        // Quer durch Treppenhaus 1, dann längs durch Kern und Treppenhaus 2.
        6 => schnitt(p, Pt::new(6.85, -1.5), Pt::new(6.85, 19.5)),
        7 => schnitt(p, Pt::new(-1.5, 9.3), Pt::new(37.5, 9.3)),
        _ => {
            assert!(p.switch_floor(0));
            p.open_output(0);
        }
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
    fn jedes_bild_des_referenzbueros_laesst_sich_herstellen() {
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
            assert_eq!(p.section.open, ix == 6 || ix == 7, "{}", NAMEN[ix]);
            assert_eq!(p.out.open, ix == 8, "{}", NAMEN[ix]);
        }
    }
}
