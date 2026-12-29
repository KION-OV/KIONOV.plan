//! LIVE-05 · Überschlag für Holzbalken, Sparren, Stützen und Durchstanzen im
//! echten Fenster. Umbau und Büro sind erfundene Referenzgebäude.
use super::technikbild;
use crate::{
    app::Plan,
    mitrechnung::{dienst::Dienst, leiste::Feld, Fach},
    referenzbuero,
    referenzgebaeude::bauen,
    referenzumbau,
};
use std::time::Duration;

pub(super) const NAMEN: [&str; 4] = [
    "Tragwerk-Umbau-Werte",
    "Tragwerk-Umbau-Hinweise",
    "Tragwerk-Buero-Werte",
    "Tragwerk-Buero-Hinweise",
];

pub(super) fn screen(p: &mut Plan, ix: usize) {
    technikbild::schliessen(p);
    p.entry.open = false;
    p.section.open = false;
    let g = if ix < 2 { &referenzumbau::GEBAEUDE } else { &referenzbuero::GEBAEUDE };
    if p.title != g.name {
        let q = bauen(g).expect(g.name);
        p.show_reference(g, q);
        p.mitrechnung.dienst = Dienst::default();
    }
    p.perspective = false;
    p.fit = true;
    p.mitrechnung.sichtbar = true;
    p.mitrechnung.offen = Some(if ix % 2 == 0 { Feld::Fach(Fach::Tragwerk) } else { Feld::Hinweise });
    p.kennzahlen_abwarten(Duration::from_secs(60));
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Context;

    #[test]
    fn jedes_bild_zum_tragwerk_laesst_sich_herstellen() {
        let c = Context::default();
        let mut p = Box::new(Plan::new(&c));
        p.konto.ohne_ki();
        for (ix, name) in NAMEN.iter().enumerate() {
            screen(&mut p, ix);
            for _ in 0..3 {
                let _ = c.run(Default::default(), |c| p.ui(c));
            }
            assert!(p.mitrechnung.offen.is_some(), "{name}");
        }
    }
}
