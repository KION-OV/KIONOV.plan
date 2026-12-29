//! BIM-38 · Vordach, Wintergarten und Lichtband im echten Fenster. Alles
//! entsteht über dieselben Fachoperationen wie von Hand. Haus und Maße sind
//! frei erfunden.
use super::dachbild;
use crate::{
    app::Plan,
    baukoerper::dach::{daecher, vorgabe, Form},
    dacheinbau::{self, Bezug, Einbau},
    kern::{Doc, Item, Pt},
    oeffnung::Wandseite,
    referenzgebaeude::{oeffnen, wand, zeichnen, Achse},
    vorbau::{
        glas::{Sonnenschutz, Verglasung},
        Eindeckung, Ende, Entwaesserung, Traufart, Tragart, Vordach, Vorgang, Wintergartenangabe,
    },
};

pub(super) const NAMEN: [&str; 7] = [
    "Vorbau-Wintergarten-3D",
    "Vorbau-Vordach-3D",
    "Vorbau-Grundriss",
    "Vorbau-Bereich",
    "Vorbau-Formular-Vordach",
    "Vorbau-Formular-Wintergarten",
    "Vorbau-Schnitt",
];
const NORD: Achse = (Pt { x: 0.2, y: 0.2 }, Pt { x: 9.8, y: 0.2 });
const SUED: Achse = (Pt { x: 0.2, y: 7.8 }, Pt { x: 9.8, y: 7.8 });

fn glas(felder: usize, reihen: usize, sprosse: f64, rand: f64) -> Verglasung {
    Verglasung { felder, reihen, sprosse, rand, lueftung: vec![], sonnenschutz: None }
}
/// Wand mit ihrer Außenseite und dem Weg bis zur Hausmitte bei x = 5.
fn stelle(p: &Plan, achse: Achse) -> (u32, Wandseite, f64) {
    let id = wand(p, achse).expect("Wand");
    let w: &Item = p.doc.items.iter().find(|w| w.id == id).expect("Wand");
    let (u, m) = (w.b - w.a, Pt::new(5., 4.) - w.a);
    let seite = if u.x * m.y - u.y * m.x < 0. { Wandseite::Plus } else { Wandseite::Minus };
    (id, seite, (w.a.x - 5.).abs())
}

fn haus(p: &mut Plan) {
    p.vorbau = Default::default();
    p.entry.open = false;
    p.replace(Doc::default(), "Vorbauten");
    p.leer_typen();
    let (west, ost) = ((Pt::new(0.2, 0.2), Pt::new(0.2, 7.8)), (Pt::new(9.8, 0.2), Pt::new(9.8, 7.8)));
    zeichnen(p, 2.8, &[(NORD, 0.4), (ost, 0.4), (SUED, 0.4), (west, 0.4)]).expect("Wände");
    oeffnen(p, NORD, Pt::new(5., 0.2), "tuer_haus").expect("Eingang");
    p.create_building(None).expect("Gebäude");
    let mut v = vorgabe(p, Form::Flach);
    v.ueberstand = 0.;
    p.dach_aus_gebaeude(Pt::new(5., 4.), &v).expect("Flachdach");
}

fn beispiel(p: &mut Plan) {
    haus(p);
    let (w, seite, mitte) = stelle(p, NORD);
    let vordach = Vordach {
        id: "vordach-1".into(),
        name: "Vordach Eingang".into(),
        wand: w,
        seite,
        mitte,
        breite: 2.4,
        ausladung: 1.2,
        anschluss: 2.4,
        neigung: 5.,
        dicke: 0.08,
        eindeckung: Eindeckung::Glas,
        verglasung: Some(glas(3, 1, 0.05, 0.05)),
        tragart: Tragart::Abgehaengt { stangen: 2, hoehe: 2.75 },
        entwaesserung: Some(Entwaesserung { art: Traufart::Rinne, fallrohr: Some(Ende::Ende) }),
        eigenlast: None,
    };
    let (w, seite, mitte) = stelle(p, SUED);
    let mut dach = glas(4, 2, 0.06, 0.08);
    dach.lueftung = vec![[2, 1], [3, 1]];
    dach.sonnenschutz = Some(Sonnenschutz::Aussen);
    let wintergarten = Wintergartenangabe {
        id: "garten-1".into(),
        name: "Wintergarten Süd".into(),
        wand: w,
        seite,
        mitte,
        breite: 4.,
        tiefe: 3.,
        traufe: 2.2,
        anschluss: 2.65,
        wanddicke: 0.1,
        plattendicke: 0.2,
        dicke: 0.1,
        dach,
        giebelrand: 0.05,
        beheizt: Some(false),
        entwaesserung: Some(Entwaesserung { art: Traufart::Rinne, fallrohr: Some(Ende::Anfang) }),
        produkt: None,
        eigenlast: None,
    };
    p.vorbau_setzen(&[Vorgang::VordachSetzen { vordach }, Vorgang::WintergartenSetzen { wintergarten }])
        .expect("Vorbauten");
    let einbau = Einbau {
        id: "lichtband-1".into(),
        name: "Lichtband 1".into(),
        art: dacheinbau::Art::Lichtband,
        dach: daecher(&p.book)[0].id.clone(),
        flaeche: Bezug::default(),
        ort: Pt::new(5., 4.),
        breite: 1.2,
        laenge: 4.8,
        rund: false,
        hoehe: 0.3,
        oeffnung: None,
        abstand: None,
        produkt: None,
        verglasung: Some(glas(1, 4, 0.06, 0.06)),
    };
    p.dacheinbau_setzen(&[dacheinbau::Vorgang::Setzen { einbau }]).expect("Lichtband");
    p.bau.gap = 0.;
    p.bau.cap = true;
}

pub(super) fn screen(p: &mut Plan, ix: usize) {
    beispiel(p);
    match ix {
        0 | 1 => {
            p.perspective = true;
            p.view.pitch = 0.5;
            // Von Südwesten auf den Wintergarten, von Nordosten aufs Vordach.
            p.view.yaw = if ix == 0 { 0.6 } else { 0.6 + std::f32::consts::PI };
        }
        2 => {
            p.perspective = false;
            p.fit = true;
        }
        3 => p.vorbau_oeffnen(None),
        4 => p.vorbau_bearbeiten("vordach-1"),
        5 => p.vorbau_bearbeiten("garten-1"),
        _ => dachbild::schnitt(p, Pt::new(5.3, -2.5), Pt::new(5.3, 12.)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Context;

    #[test]
    fn jedes_vorbaubild_laesst_sich_herstellen() {
        let c = Context::default();
        let mut p = Box::new(Plan::new(&c));
        p.entry.open = false;
        p.konto.ohne_ki();
        for ix in (0..NAMEN.len()).chain((0..NAMEN.len()).rev()) {
            screen(&mut p, ix);
            for _ in 0..3 {
                let _ = c.run(Default::default(), |c| p.ui(c));
            }
            assert_eq!(p.vorbau.open, (3..=5).contains(&ix), "{}", NAMEN[ix]);
            assert_eq!(p.section.open, ix == 6, "{}", NAMEN[ix]);
            assert!(p.vorbau_stand().iter().all(|s| s.gueltig()), "{}", NAMEN[ix]);
        }
    }
}
