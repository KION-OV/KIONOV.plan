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
        tragwerk::standort::Auftrag,
        Fach,
    },
    referenzgebaeude::bauen,
    referenzwohnhaus::{GEBAEUDE, NAME},
    vermessung::{Placement, System},
};
use std::{sync::Arc, time::Duration};

pub(super) const NAMEN: [&str; 8] = [
    "Kennzahlen-Leiste",
    "Kennzahlen-Baukosten",
    "Kennzahlen-Hinweise",
    "Kennzahlen-Alter-Stand",
    "Kennzahlen-Energie",  // LIVE-03
    "Kennzahlen-Raumluft", // LIVE-03
    "Kennzahlen-Standort",        // LIVE-06
    "Kennzahlen-Standort-Dialog", // LIVE-06
];

pub(super) fn screen(p: &mut Plan, ix: usize) {
    technikbild::schliessen(p);
    p.entry.open = false;
    p.section.open = false;
    p.mitrechnung.zuruecksetzen(); // LIVE-06: kein Dialog aus dem vorigen Bild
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
        6 | 7 => Some(Feld::Fach(Fach::Tragwerk)),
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
        if ix > 5 {
            standort(p);
        }
        p.kennzahlen_abwarten(Duration::from_secs(60));
        if ix == 7 {
            p.standortlasten_oeffnen();
        }
    }
}
/// LIVE-06 · Erfundener Ort auf 1200 m Höhe in Zone I Alpin.
fn standort(p: &mut Plan) {
    let mut book = p.book.clone();
    book.coordinates = Some(System {
        crs: "EPSG:25832".into(),
        height: "Testhöhe".into(),
        evidence: "Erfundene Messung".into(),
        placement: Placement { grid: [690_000., 5_180_000., 1200.], ..Default::default() },
        ..Default::default()
    });
    book.standortlasten = Default::default();
    p.try_commit_all(p.doc.clone(), book, false).expect("Prüfort");
    let wahl = Auftrag::Festlegen {
        land: "IT".into(),
        schneezone: "I-A".into(),
        windzone: "1".into(),
        gelaende: "C".into(),
        schnee: None,
        wind: None,
    };
    p.standortlasten_aendern(&wahl).expect("Prüfstandort");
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
