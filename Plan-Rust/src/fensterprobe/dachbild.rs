//! BIM-13 · Dachanschluss im echten Fenster. Jedes Bild zeichnet das Dach mit
//! derselben Fachoperation wie Werkzeug und Rechtsklickmenü.
use super::{fachbild, technikbild};
use crate::{
    app::{Plan, Tool},
    baukoerper::dach::{daecher, vorgabe, Form},
    gebaeude::House,
    kern::Pt,
    querschnitt::Axis,
};

pub(super) const NAMEN: [&str; 11] = [
    "Dachgiebel",
    "Dachkehle",
    "Giebelschnitt",
    "Traufschnitt",
    "Attika-3D",
    "Dachwerkzeug",
    // Fenster im Giebel und Innenwände unter dem First.
    "Giebelfenster-3D",
    "Giebelfenster-Schnitt",
    "Giebelfenster-Ansicht",
    "Giebelfenster-Angaben",
    "Innenwand-First-Schnitt",
];

/// Haus am Hof mit Dachplatte, ohne die Fenster der vorigen Bilder.
pub(super) fn haus(p: &mut Plan) {
    p.rahmen.dach.giebel = None;
    technikbild::schliessen(p);
    fachbild::wohnhaus(p);
    p.section.open = false;
    p.replace(crate::beispiel::haus(), "Haus am Hof");
    p.book.house = Some(House::new(&p.doc).expect("Geschoss"));
    p.ng.agenda = false;
    p.bau.gap = 0.;
    p.bau.cap = true;
    p.select(None);
    p.fit = true;
}
pub(super) fn dach(p: &mut Plan, form: Form) -> String {
    let v = vorgabe(p, form);
    p.dach_aus_gebaeude(Pt::new(4., 4.), &v).expect("Dach");
    daecher(&p.book)[0].id.clone()
}
pub(super) fn schnitt(p: &mut Plan, a: Pt, b: Pt) {
    p.book.section = Some(Axis { a, b });
    p.perspective = false;
    p.open_section();
}

/// Satteldach mit einem Fenster unter dem First des Südgiebels.
fn giebel(p: &mut Plan) {
    dach(p, Form::Sattel);
    p.giebel_einsetzen(5, Pt::new(4., 8.));
    assert!(p.rahmen.dach.giebel.is_some(), "{:?}", p.notice);
}

pub(super) fn screen(p: &mut Plan, ix: usize) {
    haus(p);
    match ix {
        0 | 1 => {
            dach(p, if ix == 0 { Form::Sattel } else { Form::Kombiniert });
            p.perspective = true;
            p.view.pitch = 0.3;
            p.view.yaw = if ix == 0 { -0.65 } else { 0.75 };
        }
        // Längs durch den Ostgiebel, quer durch beide Traufen.
        2 => {
            dach(p, Form::Sattel);
            schnitt(p, Pt::new(-1.5, 3.2), Pt::new(13.5, 3.2));
        }
        3 => {
            dach(p, Form::Sattel);
            schnitt(p, Pt::new(10.2, 0.), Pt::new(10.2, 10.));
        }
        4 => {
            let id = dach(p, Form::Flach);
            p.dach_attika(&id, Some(0.25)).expect("Attika");
            p.perspective = true;
            p.view.pitch = 0.5;
            p.view.yaw = -0.65;
        }
        6 => {
            giebel(p);
            p.rahmen.dach.giebel = None;
            p.perspective = true;
            p.view.pitch = 0.2;
            p.view.yaw = -0.4;
        }
        7 => {
            giebel(p);
            p.rahmen.dach.giebel = None;
            schnitt(p, Pt::new(3.9, -1.5), Pt::new(3.9, 9.5));
        }
        8 => {
            giebel(p);
            p.rahmen.dach.giebel = None;
            p.perspective = false;
            p.book.sheets = crate::planbuch::Sheets::suedansicht(&p.book);
            p.open_sheets();
        }
        9 => {
            giebel(p);
            p.perspective = false;
            p.tool(Tool::Select);
        }
        10 => {
            // Die Flurwand 7 läuft quer unter dem First des Haupthauses und
            // unter der Kehle zum Anbau durch. Der Schnitt liegt in der Wand.
            let id = dach(p, Form::Sattel);
            p.dach_waende_fuehren(&id).expect("Innenwände");
            schnitt(p, Pt::new(-1.5, 3.25), Pt::new(13.5, 3.25));
        }
        _ => {
            p.perspective = false;
            p.tool(Tool::Select);
            p.dach_starten();
            p.dach_aus_gebaeude(Pt::new(4., 4.), &p.rahmen.dach.vorgabe.clone()).expect("Dach");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Context;

    #[test]
    fn jedes_dachbild_laesst_sich_herstellen() {
        let c = Context::default();
        let mut p = Box::new(Plan::new(&c));
        p.entry.open = false;
        p.konto.ohne_ki();
        for ix in (0..NAMEN.len()).chain((0..NAMEN.len()).rev()) {
            screen(&mut p, ix);
            for _ in 0..3 {
                let _ = c.run(Default::default(), |c| p.ui(c));
            }
            assert_eq!(daecher(&p.book).len(), 1, "{}", NAMEN[ix]);
            assert_eq!(p.section.open, matches!(ix, 2 | 3 | 7 | 10), "{}", NAMEN[ix]);
            assert!(!crate::baukoerper::dach::wand::koepfe(&p.doc, &p.book).is_empty(), "{}", NAMEN[ix]);
        }
    }
}
