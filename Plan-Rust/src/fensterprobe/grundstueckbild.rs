//! LAND-03, LAND-04, LAND-13, LAND-15 · Flurstücke, Umgebung und Baufenster im echten Fenster,
//! auf dem erfundenen Prüffall mit der erfundenen Ortsregel. LAND-14 zeigt
//! Dach und Keller am eigenen Prüfhaus.
use super::technikbild;
use crate::{app::Plan, grundstueck::dialog::Ansicht};

pub(super) const NAMEN: [&str; 19] = [
    "Flurstuecke-Kataster",
    "Flurstuecke-Verbunden",
    "Flurstuecke-Geteilt",
    "Umgebung-Ebenen",
    "Auflagen-Lageplan",
    "Auflagen-Schnitt",
    "Flurstuecke-Weitergeben",
    "Umgebung-3D", // LAND-13
    "Umgebung-Luftbild",
    "Abstandsflaechen-Lageplan", // LAND-14
    "Abstandsflaechen-Schnitt", // LAND-14
    "Lageplan-Aussenanlagen", // LAND-12
    "Lageplan-Absteckung", // LAND-12
    "Lageplan-Schnitt", // LAND-12
    "Lageplan-Veraltet", // LAND-12
    "Grundlagen-Uebersicht", // EUR-08
    "Grundlagen-Ausnahme", // EUR-08
    "Aufnahmen-Vergleich", // LAND-01
    "Aufnahmen-Fehler", // LAND-01
];

/// LAND-13 · Umgebung in der 3D-Ansicht, ohne Arbeitsbereich.
const DREI_D: usize = 7;
/// LAND-14 · Ab hier steht das Prüfhaus mit Dach und Keller auf dem Grundstück.
const ABSTAND: usize = 9;
/// LAND-12 · Ab hier steht das synthetische Hanghaus mit Zufahrt und Leitungen.
const LAGEPLAN: usize = 11;
/// EUR-08 · Ab hier stehen zwei Häuser auf zwei Flurstücken.
const GEMEINDE: usize = 15;
/// LAND-01 · Zwei Aufnahmen, zuerst passend, dann mit vertauschten Achsen und
/// Höhenversatz.
const AUFNAHMEN: usize = 17;

pub(super) fn screen(p: &mut Plan, ix: usize) {
    technikbild::schliessen(p);
    p.entry.open = false;
    p.land_tools = None;
    p.section.open = false;
    *p.site = Default::default();
    // Das Gebäude der vorigen Bilder gehört nicht zu diesem Grundstück.
    p.doc = Default::default();
    p.book = Default::default();
    if ix < ABSTAND {
        p.grundstueck_beispiel().expect("Prüffall Grundstück");
    } else if ix >= AUFNAHMEN {
        p.aufnahmen_beispiel(ix > AUFNAHMEN).expect("Prüffall Aufnahmen");
    } else if ix >= GEMEINDE {
        p.gemeinde_beispiel(true).expect("Prüffall Gemeinde");
    } else if ix >= LAGEPLAN {
        p.lageplan_beispiel(ix - LAGEPLAN == 3).expect("Prüffall Lageplan");
    } else {
        p.abstandsflaechen_beispiel(crate::baukoerper::dach::Form::Sattel, 45.).expect("Prüffall Abstandsflächen");
    }
    p.perspective = ix == DREI_D;
    if ix == DREI_D {
        // Ein Baum und ein Gebäude ohne Höhe neben den belegten.
        p.grundstueck_anwenden(None, crate::grundstueck::beispiel::ohne_hoehe()).expect("Umgebung");
        p.view.home();
        return;
    }
    let a = Ansicht::probe(p, ix);
    p.grundstueck_zeigen(a);
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Context;

    #[test]
    fn jedes_grundstuecksbild_laesst_sich_herstellen() {
        let c = Context::default();
        let mut p = Box::new(Plan::new(&c));
        p.entry.open = false;
        p.konto.ohne_ki();
        for ix in (0..NAMEN.len()).chain((0..NAMEN.len()).rev()) {
            screen(&mut p, ix);
            assert_eq!(Ansicht::probe(&p, ix).meldung(), "", "{}", NAMEN[ix]);
            for _ in 0..3 {
                let _ = c.run(Default::default(), |c| p.ui(c));
            }
            assert_eq!((p.site.open, p.perspective), (ix != DREI_D, ix == DREI_D), "{}", NAMEN[ix]);
        }
    }
}
