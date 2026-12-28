//! BIM-13 · Dachanschluss im echten Fenster. Jedes Bild zeichnet das Dach mit
//! derselben Fachoperation wie Werkzeug und Rechtsklickmenü.
use super::{fachbild, technikbild};
use crate::{
    app::{Plan, Tool},
    baukoerper::dach::{
        daecher, rand, randfenster::Wahl, vorgabe, Abdeckung, Abdeckungsart, Ablauf, Aenderung, Attika, Dach, Form,
        Fusspfette, Traufbrett,
    },
    gebaeude::House,
    kern::Pt,
    querschnitt::Axis,
    regenwasser::{Bauform, Rinnenmass, Rohrmass},
};

pub(super) const NAMEN: [&str; 19] = [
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
    // Rinne, Fallrohr und Attikaabdeckung.
    "Traufe-3D",
    "Traufe-Aufsicht",
    "Traufe-Schnitt",
    "Traufe-Angaben",
    "Attikaabdeckung-3D",
    "Attikaabdeckung-Schnitt",
    // Fußpfette und Traufbrett.
    "Traufholz-Schnitt",
    "Traufholz-Angaben",
];

/// Haus am Hof mit Dachplatte, ohne die Fenster der vorigen Bilder.
pub(super) fn haus(p: &mut Plan) {
    p.rahmen.dach.giebel = None;
    *p.dachrand = Default::default();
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
/// Rinne und Fallrohr an jeder Traufe. Alle Maße sind frei gewählte Prüfwerte.
fn traufe(p: &mut Plan) -> String {
    let id = dach(p, Form::Kombiniert);
    let f = daecher(&p.book)[0].flaechen().expect("Flächen");
    let ab = rand::abschnitte(&f);
    let masse = Rinnenmass {
        bauform: Some(Bauform::Halbrund),
        zuschnitt: Some(333.),
        breite: Some(150.),
        gefaelle: Some(5.),
        absenkung: Some(30.),
        ..Default::default()
    };
    for a in &ab {
        p.dach_setzen(Aenderung::Rinne { dach: id.clone(), teil: a.teil, kante: a.kante, masse }).expect("Rinne");
    }
    for a in &ab {
        // Am Anbau in der Ebene des Schnitts, 10 cm vor der Wandflucht.
        let ort = a.punkt(a.lage(Pt::new(10.2, a.a.y)).clamp(0.6, a.laenge() - 0.6));
        let ablauf = Ablauf { id: String::new(), name: String::new(), ort, durchmesser: None };
        let wand = ort + a.normale() * -0.4;
        let masse = Rohrmass { durchmesser: Some(100.), ort: Some(wand), unten: Some(0.) };
        p.dach_setzen(Aenderung::Fallrohr { dach: id.clone(), ablauf, masse }).expect("Fallrohr");
    }
    id
}
/// Rinne, Fußpfette und Traufbrett. Die Traufe liegt so hoch, dass die Pfette
/// 5 cm über dem Auflager beginnt. Alle Maße sind frei gewählte Prüfwerte.
fn holz(p: &mut Plan) -> String {
    let id = traufe(p);
    let pfette = Fusspfette { breite: Some(140.), hoehe: Some(100.), kerve: Some(30.), abstand: Some(60.), auskragung: Some(400.) };
    p.dach_setzen(Aenderung::Fusspfette { dach: id.clone(), pfette: Some(pfette) }).expect("Fußpfette");
    let brett = Traufbrett { dicke: Some(24.), hoehe: Some(180.) };
    p.dach_setzen(Aenderung::Traufbrett { dach: id.clone(), brett: Some(brett) }).expect("Traufbrett");
    let d = daecher(&p.book)[0].clone();
    let unten = rand::traufe::pfettenstuecke(&p.book, &d)[0].unten;
    let auflager = d.traufe - Dach::aufbauhoehe(d.dachtyp(), d.neigung());
    let hoehe = d.traufe + auflager + 0.05 - unten;
    p.dach_setzen(Aenderung::Traufe { dach: id.clone(), hoehe }).expect("Traufhöhe");
    id
}
fn krone(p: &mut Plan) {
    let id = dach(p, Form::Flach);
    p.dach_attika(&id, Some(0.25)).expect("Attika");
    let attika = daecher(&p.book)[0].attika.map(|a| Attika {
        abdeckung: Some(Abdeckung {
            dicke: Some(40.),
            innen: Some(40.),
            aussen: Some(40.),
            tropfkante: Some(15.),
            gefaelle: Some(5.),
            ..Abdeckung::neu(Abdeckungsart::Platte)
        }),
        ..a
    });
    p.dach_setzen(Aenderung::Attika { dach: id, attika }).expect("Abdeckung");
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
        11 => {
            traufe(p);
            p.perspective = true;
            p.view.pitch = 0.3;
            p.view.yaw = 0.75;
        }
        12 => {
            traufe(p);
            p.perspective = false;
            p.tool(Tool::Select);
        }
        13 => {
            traufe(p);
            schnitt(p, Pt::new(10.2, 0.), Pt::new(10.2, 10.));
        }
        14 => {
            let id = traufe(p);
            p.perspective = false;
            let (teil, kante) = daecher(&p.book)[0].flaechen().map(|f| (f[0].teil, f[0].kante)).expect("Fläche");
            p.dachrand_oeffnen(Some(&id), Wahl::Rinne(teil, kante));
        }
        15 => {
            krone(p);
            p.perspective = true;
            p.view.pitch = 0.5;
            p.view.yaw = -0.65;
        }
        16 => {
            krone(p);
            schnitt(p, Pt::new(10.2, 0.), Pt::new(10.2, 10.));
        }
        17 => {
            holz(p);
            schnitt(p, Pt::new(10.2, 0.8), Pt::new(10.2, 4.2));
        }
        18 => {
            let id = holz(p);
            p.perspective = false;
            p.dachrand_oeffnen(Some(&id), Wahl::Pfette);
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
            assert_eq!(p.section.open, matches!(ix, 2 | 3 | 7 | 10 | 13 | 16 | 17), "{}", NAMEN[ix]);
            assert!(!crate::baukoerper::dach::wand::koepfe(&p.doc, &p.book).is_empty(), "{}", NAMEN[ix]);
        }
    }
}
