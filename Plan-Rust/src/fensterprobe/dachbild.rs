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

pub(super) const NAMEN: [&str; 6] =
    ["Dachgiebel", "Dachkehle", "Giebelschnitt", "Traufschnitt", "Attika-3D", "Dachwerkzeug"];

/// Haus am Hof mit Dachplatte, ohne die Fenster der vorigen Bilder.
pub(super) fn haus(p: &mut Plan) {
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

pub(super) fn screen(p: &mut Plan, ix: usize) {
    haus(p);
    match ix {
        0 | 1 => {
            dach(p, if ix == 0 { Form::Sattel } else { Form::Kombiniert });
            p.perspective = true;
            p.view.pitch = 0.3;
            p.view.yaw = if ix == 0 { -0.65 } else { 0.75 };
        }
        // Längs durch den Westgiebel, quer durch beide Traufen.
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
            assert_eq!(p.section.open, (2..=3).contains(&ix), "{}", NAMEN[ix]);
            assert!(!crate::baukoerper::dach::wand::koepfe(&p.doc, &p.book).is_empty(), "{}", NAMEN[ix]);
        }
    }
}
