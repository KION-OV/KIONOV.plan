//! BIM-31 · Referenzumbau im echten Fenster. Drei Bilder zeigen das Haus im
//! Bestand, mit Anbau und mit ausgebautem Dach, die übrigen den Endstand.
use super::technikbild;
use crate::{
    app::Plan,
    einstieg::Action,
    kern::Pt,
    querschnitt::Axis,
    referenzgebaeude::{ausfuehren, geschoss, leer, R},
    referenzumbau::{BESTAND, GEBAEUDE, NAME, UMBAU},
};

pub(super) const NAMEN: [&str; 11] = [
    "Umbau-Einstieg",
    "Umbau-R1-3D",
    "Umbau-R3-3D",
    "Umbau-R4-3D",
    "Umbau-EG",
    "Umbau-OG",
    "Umbau-DG",
    "Umbau-Schnitt",
    "Umbau-Plan-EG",
    "Umbau-Plan-OG",
    "Umbau-Plan-DG",
];

/// Das Haus nach den ersten `abschnitte` Umbauabschnitten.
fn aufbauen(abschnitte: usize) -> R<Box<Plan>> {
    let mut q = leer(NAME);
    ausfuehren(&mut q, &BESTAND)?;
    ausfuehren(&mut q, &UMBAU[..abschnitte])?;
    geschoss(&mut q, GEBAEUDE.start)?;
    Ok(q)
}

pub(super) fn screen(p: &mut Plan, ix: usize) {
    if ix == 0 {
        technikbild::schliessen(p);
        p.section.open = false;
        p.run_entry_action(Action::Referenzgebaeude);
        return;
    }
    p.entry.open = false;
    let abschnitte = match ix {
        1 => Some(0),
        2 => Some(4),
        3 => Some(UMBAU.len()),
        _ => (p.title != NAME).then_some(UMBAU.len()),
    };
    if let Some(n) = abschnitte {
        let q = aufbauen(n).expect(NAME);
        p.show_reference(&GEBAEUDE, q);
    }
    p.phases.open = false;
    p.section.open = false;
    p.perspective = ix <= 3;
    p.fit = true;
    match ix {
        1 | 3 => {}
        // Von Norden auf den Anbau.
        2 => {
            p.view.yaw = 2.6;
            p.view.pitch = 0.5;
        }
        4..=6 => assert!(p.switch_floor(ix - 4)),
        // Quer durch Anbau, Treppe, Dachzimmer und First.
        7 => {
            assert!(p.switch_floor(0));
            p.book.section = Some(Axis { a: Pt::new(4.5, -5.5), b: Pt::new(4.5, 11.5) });
            p.open_section();
        }
        _ => {
            assert!(p.switch_floor(ix - 8));
            p.run_entry_action(Action::Phases);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Context;

    #[test]
    fn jedes_bild_des_referenzumbaus_laesst_sich_herstellen() {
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
            assert_eq!(p.section.open, ix == 7, "{}", NAMEN[ix]);
            assert_eq!(p.phases.open, ix >= 8, "{}", NAMEN[ix]);
        }
    }
}
