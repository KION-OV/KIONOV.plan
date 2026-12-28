//! LIVE-04 · Entscheidungen im echten Fenster: eine Südfassade in drei
//! Fassungen. Alle Preise und Kennwerte sind erfunden.
use super::technikbild;
use crate::{
    app::Plan,
    detail::{Basis, Draft},
    kern::{Kind, Pt},
    mitrechnung::entscheidung::vorgang::Vorgang,
    oeffnung::Auftrag,
    referenzgebaeude::{leer, wand, zeichnen, Achse},
};
use std::time::Duration;

pub(super) const NAMEN: [&str; 5] = [
    "Entscheidungen-Wirkung",
    "Entscheidungen-Varianten",
    "Entscheidungen-Fachlich",
    "Entscheidungen-Vorschau",
    "Entscheidungen-Was-hilft",
];
const TITEL: &str = "Südfassade in drei Fassungen";
const GEDULD: Duration = Duration::from_secs(30);
const SUED: Achse = (Pt { x: 0., y: 0. }, Pt { x: 6., y: 0. });
const HAUS: [Achse; 4] = [
    SUED,
    (Pt { x: 6., y: 0. }, Pt { x: 6., y: 4. }),
    (Pt { x: 6., y: 4. }, Pt { x: 0., y: 4. }),
    (Pt { x: 0., y: 4. }, Pt { x: 0., y: 0. }),
];

fn breite(p: &mut Plan, breite: f64) {
    let id = p.doc.items.iter().find(|i| i.kind == Kind::Window).expect("Fenster").id;
    p.entscheidung_ausfuehren(&Vorgang::Fensterbreite { geschoss: 0, fenster: id, breite }).expect("Breite");
    p.entscheidungen_abwarten(GEDULD);
}
fn merken(p: &mut Plan, name: &str) {
    p.entscheidung_ausfuehren(&Vorgang::Merken { name: name.into() }).expect("Variante");
    p.entscheidungen_abwarten(GEDULD);
}
/// Haus mit kleinem Südfenster, auf Wunsch mit drei gemerkten Fassungen.
fn haus(p: &mut Plan, varianten: bool) {
    let mut q = leer(TITEL);
    zeichnen(&mut q, 3., &HAUS.map(|w| (w, 0.36))).expect("Wände");
    let id = wand(&q, SUED).expect("Südwand");
    Auftrag::Setzen {
        wand: id,
        mitte: 3.,
        bauart: "fenster_dk".into(),
        breite: Some(1.5),
        hoehe: Some(1.5),
        bruestung: Some(0.9),
        band: None,
        richtung: None,
        verschattung: None,
    }
    .ausfuehren(&mut q)
    .expect("Fenster");
    p.load_project(std::mem::take(&mut q.doc), std::mem::take(&mut q.book), TITEL);
    p.entscheidungen_mit_pruefwerten();
    p.entscheidungen_abwarten(GEDULD);
    if !varianten {
        return;
    }
    merken(p, "Kleines Fenster");
    breite(p, 2.);
    merken(p, "Großes Fenster");
    breite(p, 1.5);
    let mut d = Draft::new(&p.book, Basis::read(&p.doc, id).expect("Südwand"));
    (d.spec.insulation, d.spec.wood) = (240., true);
    let (doc, book) = d.checked(&p.doc, &p.book).expect("Holzfaser");
    p.try_commit_all(doc, book, false).expect("Holzfaser");
    merken(p, "Dicke Holzfaser");
    p.entscheidung_ausfuehren(&Vorgang::Uebernehmen { variante: 1 }).expect("Übernahme");
    p.entscheidungen_abwarten(GEDULD);
}

pub(super) fn screen(p: &mut Plan, ix: usize) {
    technikbild::schliessen(p);
    p.entry.open = false;
    p.section.open = false;
    p.perspective = false;
    p.fit = true;
    p.mitrechnung.sichtbar = true;
    haus(p, matches!(ix, 1..=3));
    match ix {
        0 => breite(p, 2.),
        4 => breite(p, 2.75),
        _ => {}
    }
    if ix > 0 {
        p.entscheidungen_oeffnen();
        p.entscheidungen.fachlich = ix == 2;
        p.entscheidungen_abwarten(GEDULD);
    }
    if ix == 3 {
        p.entscheidungen_vorschau(Vorgang::Uebernehmen { variante: 2 });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Context;

    #[test]
    fn jedes_bild_der_entscheidungen_laesst_sich_herstellen() {
        let c = Context::default();
        let mut p = Box::new(Plan::new(&c));
        p.konto.ohne_ki();
        for ix in 0..NAMEN.len() {
            screen(&mut p, ix);
            for _ in 0..3 {
                let _ = c.run(Default::default(), |c| p.ui(c));
            }
            assert_eq!(p.entscheidungen.open, ix > 0, "{}", NAMEN[ix]);
        }
    }
}
