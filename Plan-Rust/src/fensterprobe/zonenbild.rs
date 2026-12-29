//! ENE-01, KUE-01 · Thermische Zonen im echten Fenster. Die Bilder zeigen die
//! Abnahmefälle aus `Test/ENE-01`.
use super::technikbild;
use crate::{
    app::Plan,
    zonen::{pruefhaus, Auftrag},
};
use std::time::Duration;

pub(super) const NAMEN: [&str; 7] = [
    "Zonen-Vorschlag",
    "Zonen-Plan-EG",
    "Zonen-Keller",
    "Zonen-Grenzflaechen",
    "Zonen-3D",
    "Zonen-Lasten-Luft",
    "Zonen-Offene-Punkte",
];

pub(super) fn screen(p: &mut Plan, ix: usize) {
    technikbild::schliessen(p);
    p.zonen = Default::default();
    p.entry.open = false;
    p.section.open = false;
    let (haus, name) = match ix {
        0 => (pruefhaus::wohnhaus(), pruefhaus::WOHNHAUS),
        5 => (pruefhaus::zwei_zonen(), pruefhaus::ZWEI),
        _ => (pruefhaus::wohnhaus_mit_keller(), pruefhaus::WOHNHAUS),
    };
    let mut q = haus.expect(name);
    p.load_project(std::mem::take(&mut q.doc), std::mem::take(&mut q.book), name);
    p.perspective = ix == 4;
    p.ng.stamps = true;
    p.ng.agenda = false;
    p.fit = true;
    if ix != 5 {
        assert!(p.switch_floor(usize::from(ix != 2)));
    }
    match ix {
        3 => p.zonen.zeigen(1, Some(1)),
        4 => {
            // Farben ohne Fenster.
            Auftrag::Anzeigen { sichtbar: true }.ausfuehren(p).expect("Farben");
            p.bau.gap = 3.;
        }
        5 => p.zonen.zeigen(2, None),
        6 => p.zonen.zeigen(3, None),
        2 => p.zonen.zeigen(0, Some(2)),
        1 => p.zonen.zeigen(0, Some(1)),
        _ => p.zonen.zeigen(0, None),
    }
    p.zonen_abwarten(Duration::from_secs(60));
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Context;

    #[test]
    fn jedes_bild_der_zonen_laesst_sich_herstellen() {
        let c = Context::default();
        let mut p = Box::new(Plan::new(&c));
        p.entry.open = false;
        p.konto.ohne_ki();
        for ix in 0..NAMEN.len() {
            screen(&mut p, ix);
            for _ in 0..3 {
                let _ = c.run(Default::default(), |c| p.ui(c));
            }
            assert_eq!(p.zonen.fenster, ix != 4, "{}", NAMEN[ix]);
            assert!(p.zonen_sichtbar() && p.zonen.stand().is_some(), "{}", NAMEN[ix]);
        }
    }
}
