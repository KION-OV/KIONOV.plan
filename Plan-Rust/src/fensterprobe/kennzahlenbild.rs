//! LIVE-01 · Kennzahlenleiste im echten Fenster. Die ersten Bilder zeigen die
//! Fächer der Anwendung am Referenzwohnhaus, das letzte ein künstlich
//! langsames Prüffach mit dem Hinweis auf den alten Stand.
use super::technikbild;
use crate::{
    app::Plan,
    mitrechnung::{
        dienst::Dienst,
        leiste::Feld,
        prueffach::{Art, Prueffach},
        Fach,
    },
    referenzgebaeude::bauen,
    referenzwohnhaus::{GEBAEUDE, NAME},
};
use std::{sync::Arc, time::Duration};

pub(super) const NAMEN: [&str; 6] = [
    "Kennzahlen-Leiste",
    "Kennzahlen-Baukosten",
    "Kennzahlen-Hinweise",
    "Kennzahlen-Alter-Stand",
    "Kennzahlen-Energie",  // LIVE-03
    "Kennzahlen-Raumluft", // LIVE-03
];

pub(super) fn screen(p: &mut Plan, ix: usize) {
    technikbild::schliessen(p);
    p.entry.open = false;
    p.section.open = false;
    if ix == 0 || p.title != NAME {
        let q = bauen(&GEBAEUDE).expect(NAME);
        p.show_reference(&GEBAEUDE, q);
    }
    p.perspective = false;
    p.fit = true;
    p.mitrechnung.sichtbar = true;
    p.mitrechnung.offen = match ix {
        1 => Some(Feld::Fach(Fach::Kosten)),
        2 => Some(Feld::Hinweise),
        4 => Some(Feld::Fach(Fach::Energie)),
        5 => Some(Feld::Fach(Fach::Raumluft)),
        _ => None,
    };
    if ix == 3 {
        // Erst ein schnelles Ergebnis, dann ein Schritt mit langsamer Rechnung.
        let fach = |dauer| Arc::new(Prueffach::neu(Fach::Kosten, Art::Teilsumme, dauer));
        p.mitrechnung.dienst = Dienst::mit(vec![fach(Duration::from_millis(1500))]);
        p.kennzahlen_abwarten(Duration::from_secs(20));
        p.projektschritt(false);
    } else {
        if ix > 3 {
            p.mitrechnung.dienst = Dienst::default();
        }
        p.kennzahlen_abwarten(Duration::from_secs(60));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Context;

    #[test]
    fn jedes_bild_der_kennzahlen_laesst_sich_herstellen() {
        let c = Context::default();
        let mut p = Box::new(Plan::new(&c));
        p.konto.ohne_ki();
        for ix in 0..NAMEN.len() {
            screen(&mut p, ix);
            for _ in 0..3 {
                let _ = c.run(Default::default(), |c| p.ui(c));
            }
            assert_eq!(p.mitrechnung.offen.is_some(), ![0, 3].contains(&ix), "{}", NAMEN[ix]);
        }
    }
}
