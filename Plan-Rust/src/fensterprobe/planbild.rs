//! PLN-05 · Abgeleitete Pläne im echten Fenster. Alle Bilder zeigen das
//! Referenzwohnhaus, die Blätter entstehen über denselben Auftrag wie im
//! Planbuch und beim Agenten.
use super::technikbild;
use crate::{
    app::Plan,
    baukoerper::dach::{daecher, Aenderung},
    kern::Pt,
    planbuch::Auftrag,
    querschnitt::Axis,
    referenzgebaeude::bauen,
    referenzwohnhaus::{GEBAEUDE, NAME},
};

pub(super) const NAMEN: [&str; 7] = [
    "Plansatz-Lageplan",
    "Plansatz-Grundriss",
    "Plansatz-Schnitt",
    "Plansatz-Ansichten",
    "Plansatz-Abwicklung",
    "Plansatz-veraltet",
    "Plansatz-nachgefuehrt",
];

pub(super) fn screen(p: &mut Plan, ix: usize) {
    technikbild::schliessen(p);
    p.entry.open = false;
    p.entscheidungen.open = false;
    p.phases.open = false;
    p.section.open = false;
    p.sheets = Default::default();
    p.show_reference(&GEBAEUDE, bauen(&GEBAEUDE).expect(NAME));
    p.perspective = false;
    p.book.section = Some(Axis { a: Pt::new(3., -1.), b: Pt::new(3., 10.) });
    let raum = p.raum_im_plansatz(1, Pt::new(2., 7.4)).expect("Raum Südwest");
    Auftrag::Ableiten { raum: Some(raum) }.ausfuehren(p).expect("Plansatz");
    if ix >= 5 {
        let d = &daecher(&p.book)[0];
        let traufe = Aenderung::Traufe { dach: d.id.clone(), hoehe: d.traufe + 0.2 };
        p.dach_setzen(traufe).expect("Traufe");
    }
    if ix == 6 {
        Auftrag::Nachfuehren { blaetter: Vec::new() }.ausfuehren(p).expect("Nachführen");
    }
    p.blatt_oeffnen(["L-01", "A-02", "A-04", "A-05", "W-01", "A-05", "A-05"][ix]).expect(NAMEN[ix]);
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Context;

    #[test]
    fn jedes_bild_des_plansatzes_laesst_sich_herstellen() {
        let c = Context::default();
        let mut p = Box::new(Plan::new(&c));
        p.entry.open = false;
        p.konto.ohne_ki();
        for (ix, name) in NAMEN.iter().enumerate() {
            screen(&mut p, ix);
            for _ in 0..3 {
                let _ = c.run(Default::default(), |c| p.ui(c));
            }
            assert!(p.sheets.open, "{name}");
        }
    }
}
