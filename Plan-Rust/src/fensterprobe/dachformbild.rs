//! BIM-36 · Dachformen im echten Fenster, jede über demselben Haus mit
//! 10 × 8 m Außenmaß. Alle Bilder entstehen über die Fachoperation, die auch
//! Werkzeug und Rechtsklickmenü verwenden. Die Maße sind frei gewählt.
use super::dachbild::{haus, schnitt};
use crate::{
    app::{Plan, Tool},
    baukoerper::dach::{daecher, shedglas, vorgabe, Aenderung, Form, Formmasse, Gaube, Gaubenart},
    dacheinbau::{Art, Bezug, Einbau, Vorgang},
    kern::{Doc, Item, Kind as ItemKind, Pt},
};

pub(super) const NAMEN: [&str; 10] = [
    "Dachform-Zeltdach",
    "Dachform-Krueppelwalmdach",
    "Dachform-Mansarddach-Gaube",
    "Dachform-Sheddach",
    "Dachform-Tonnendach-Fenster",
    "Dachform-Mansarddach-Schnitt",
    "Dachform-Sheddach-Schnitt",
    "Dachform-Tonnendach-Schnitt",
    "Dachform-Werkzeug-Sparrenlage",
    "Dachform-Sheddach-Heizlast",
];

/// Vier Außenwände mit 36 cm, außen 10 × 8 m.
fn rechteck() -> Doc {
    let e = [Pt::new(0.18, 0.18), Pt::new(9.82, 0.18), Pt::new(9.82, 7.82), Pt::new(0.18, 7.82)];
    let mut d = Doc::default();
    for i in 0..4 {
        d.items.push(Item {
            id: i as u32 + 1,
            kind: ItemKind::Wall,
            a: e[i],
            b: e[(i + 1) % 4],
            thick: 0.36,
            ..Item::default()
        });
    }
    d
}
fn dach(p: &mut Plan, form: Form, masse: Formmasse) -> String {
    haus(p);
    p.replace(rechteck(), "Dachform");
    let mut v = vorgabe(p, form);
    v.masse = masse;
    p.dach_aus_gebaeude(Pt::new(5., 4.), &v).expect("Dach");
    daecher(&p.book)[0].id.clone()
}
fn mansard(p: &mut Plan) -> String {
    let d = dach(p, Form::Mansard, Formmasse::default());
    let gaube = Gaube {
        id: String::new(),
        art: Gaubenart::Schlepp,
        teil: 0,
        kante: 0,
        mitte: 5.,
        abstand: 0.15,
        breite: 1.8,
        hoehe: 1.2,
        neigung: 5.,
    };
    p.dach_setzen(Aenderung::Gaube { dach: d.clone(), gaube }).expect("Gaube");
    d
}
fn shed(p: &mut Plan) {
    dach(p, Form::Shed, Formmasse { sheds: Some(3), ..Default::default() });
}
fn tonne(p: &mut Plan) {
    let d = dach(p, Form::Tonne, Formmasse::default());
    let einbau = Einbau {
        id: "fenster-a".into(),
        name: "Dachfenster 1".into(),
        art: Art::Dachfenster,
        dach: d,
        flaeche: Bezug::default(),
        ort: Pt::new(5., 2.),
        breite: 0.78,
        laenge: 1.4,
        rund: false,
        hoehe: 0.1,
        oeffnung: None,
        abstand: None,
        produkt: None,
        verglasung: None,
    };
    p.dacheinbau_setzen(&[Vorgang::Setzen { einbau }]).expect("Dachfenster");
}

pub(super) fn screen(p: &mut Plan, ix: usize) {
    p.dacheinbau = Default::default();
    p.heizlast.offen = false;
    match ix {
        0 => drop(dach(p, Form::Zelt, Formmasse::default())),
        1 => drop(dach(p, Form::Krueppelwalm, Formmasse::default())),
        2 | 5 => drop(mansard(p)),
        3 | 6 => shed(p),
        4 | 7 => tonne(p),
        9 => {
            // Glasflächen als Bauteile des Raums, Kennwerte frei gewählt.
            shed(p);
            let angaben = shedglas::Angaben {
                aufbau: Some("Prüfverglasung".into()),
                u_wert: Some(1.3),
                g_wert: Some(0.5),
                beleg: shedglas::Beleg { quelle: "Frei gewählter Prüfwert".into(), stand: "Index A".into() },
            };
            let dach = daecher(&p.book)[0].id.clone();
            p.dach_setzen(Aenderung::Shedglas { dach, angaben: Some(angaben) }).expect("Shedverglasung");
            p.perspective = false;
            p.heizlast_oeffnen(Some(Pt::new(5., 4.)));
        }
        _ => {
            // Infoleiste mit den Maßen der Form, im Plan die Sparrenlage mit den
            // Wechseln an der Gaube.
            let d = mansard(p);
            p.dach_setzen(Aenderung::Sparren { dach: d, abstand: Some(0.8) }).expect("Sparrenlage");
            p.perspective = false;
            p.tool(Tool::Select);
            p.dach_starten();
            p.rahmen.dach.vorgabe = vorgabe(p, Form::Mansard);
        }
    }
    match ix {
        0..=4 => {
            p.perspective = true;
            p.view.pitch = 0.42;
            // Vom Glas der Sheds sieht man nur von links etwas.
            p.view.yaw = if ix == 3 { 0.75 } else { -0.65 };
        }
        5 | 7 => schnitt(p, Pt::new(5., -1.5), Pt::new(5., 9.5)),
        6 => schnitt(p, Pt::new(-1.5, 4.), Pt::new(11.5, 4.)),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Context;

    #[test]
    fn jedes_bild_der_dachformen_laesst_sich_herstellen() {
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
            assert_eq!(p.section.open, (5..=7).contains(&ix), "{}", NAMEN[ix]);
            assert_eq!(p.perspective, ix <= 4, "{}", NAMEN[ix]);
            assert!(p.dacheinbau_stand().iter().all(|s| s.gueltig()), "{}", NAMEN[ix]);
        }
    }
}
