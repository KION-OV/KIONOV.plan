//! LAND-03, LAND-04 · Flurstücke, Umgebung und Baufenster im echten Fenster,
//! auf dem erfundenen Prüffall mit der erfundenen Ortsregel. LAND-14 zeigt
//! Dach und Keller am eigenen Prüfhaus.
use super::technikbild;
use crate::{app::Plan, grundstueck::dialog::Ansicht};

pub(super) const NAMEN: [&str; 8] = [
    "Flurstuecke-Kataster",
    "Flurstuecke-Verbunden",
    "Flurstuecke-Geteilt",
    "Umgebung-Ebenen",
    "Auflagen-Lageplan",
    "Auflagen-Schnitt",
    "Abstandsflaechen-Lageplan", // LAND-14
    "Abstandsflaechen-Schnitt", // LAND-14
];

pub(super) fn screen(p: &mut Plan, ix: usize) {
    technikbild::schliessen(p);
    p.entry.open = false;
    p.land_tools = None;
    p.section.open = false;
    *p.site = Default::default();
    // Das Gebäude der vorigen Bilder gehört nicht zu diesem Grundstück.
    p.doc = Default::default();
    p.book = Default::default();
    if ix < 6 {
        p.grundstueck_beispiel().expect("Prüffall Grundstück");
    } else {
        p.abstandsflaechen_beispiel(crate::baukoerper::dach::Form::Sattel, 45.).expect("Prüffall Abstandsflächen");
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
            assert!(p.site.open, "{}", NAMEN[ix]);
        }
    }
}
