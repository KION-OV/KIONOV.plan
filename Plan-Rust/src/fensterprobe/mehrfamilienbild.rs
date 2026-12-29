//! BIM-30 · Referenzmehrfamilienhaus im echten Fenster. Alle Bilder zeigen
//! dasselbe Modell, das der Einstieg über die Fachoperationen aufbaut.
use super::technikbild;
use crate::{
    app::Plan,
    kern::Pt,
    querschnitt::Axis,
    referenzgebaeude::bauen,
    referenzmehrfamilienhaus::{GEBAEUDE, NAME},
};

pub(super) const NAMEN: [&str; 8] = [
    "MFH-3D-Suedseite",
    "MFH-3D-Nordseite",
    "MFH-Keller",
    "MFH-EG",
    "MFH-1-OG",
    "MFH-2-OG",
    "MFH-Schnitt-Aufzug",
    "MFH-Schnitt-Flur",
];

pub(super) fn screen(p: &mut Plan, ix: usize) {
    technikbild::schliessen(p);
    p.entry.open = false;
    if ix == 0 || p.title != NAME {
        let q = bauen(&GEBAEUDE).expect(NAME);
        p.show_reference(&GEBAEUDE, q);
    }
    p.section.open = false;
    p.perspective = ix <= 1;
    p.fit = true;
    match ix {
        // Balkone, Terrassen und Solaranlage.
        0 => (p.view.yaw, p.view.pitch) = (0.65, 0.42),
        // Hauseingang und Dachfenster.
        1 => (p.view.yaw, p.view.pitch) = (0.65 + std::f32::consts::PI, 0.42),
        2..=5 => assert!(p.switch_floor(ix - 2)),
        // Längs durch Treppenlauf, Aufzugsschacht und beide Dachflächen, dann
        // quer durch die Flure aller Wohnungen im Westen und Osten.
        _ => {
            assert!(p.switch_floor(1));
            let (a, b) = if ix == 6 {
                (Pt::new(9.3, -1.5), Pt::new(9.3, 16.))
            } else {
                (Pt::new(-1.5, 5.1), Pt::new(22.5, 5.1))
            };
            p.book.section = Some(Axis { a, b });
            p.open_section();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Context;

    #[test]
    fn jedes_bild_des_referenzmehrfamilienhauses_laesst_sich_herstellen() {
        let c = Context::default();
        let mut p = Box::new(Plan::new(&c));
        p.entry.open = false;
        p.konto.ohne_ki();
        for ix in 0..NAMEN.len() {
            screen(&mut p, ix);
            for _ in 0..3 {
                let _ = c.run(Default::default(), |c| p.ui(c));
            }
            assert!(!p.entry.open, "{}", NAMEN[ix]);
            assert_eq!(p.section.open, ix >= 6, "{}", NAMEN[ix]);
        }
    }
}
