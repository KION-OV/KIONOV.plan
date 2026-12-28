//! BIM-24 · Dachfenster und Einbauten im echten Fenster. Alle Einbauten
//! entstehen über dieselbe Fachoperation wie von Hand. Alle Werte und Quellen
//! sind frei erfunden.
use super::dachbild;
use crate::{
    app::Plan,
    baukoerper::dach::{daecher, Aenderung, Gaube, Gaubenart},
    dacheinbau::{Art, Beleg, Bezug, Einbau, Mindestabstand, Oeffnung, Produkt, Vorgang},
    kern::Pt,
};

pub(super) const NAMEN: [&str; 7] = [
    "Dacheinbau-Satteldach-3D",
    "Dacheinbau-Flachdach-3D",
    "Dacheinbau-Bereich",
    "Dacheinbau-Formular",
    "Dacheinbau-Dachaenderung",
    "Dacheinbau-Schnitt",
    "Dacheinbau-Dachplatte-Schnitt",
];

fn beleg(quelle: &str) -> Beleg {
    Beleg { quelle: quelle.into(), stand: "Prüfstand 2026-12".into() }
}
fn einbau(id: &str, name: &str, art: Art, dach: &str, (x, y): (f64, f64), [breite, laenge, hoehe]: [f64; 3]) -> Einbau {
    Einbau {
        id: id.into(),
        name: name.into(),
        art,
        dach: dach.into(),
        flaeche: Bezug::default(),
        ort: Pt::new(x, y),
        breite,
        laenge,
        rund: false,
        hoehe,
        oeffnung: None,
        abstand: None,
        produkt: None,
        verglasung: None,
    }
}
fn einsetzen(p: &mut Plan, liste: Vec<Einbau>) {
    let liste: Vec<_> = liste.into_iter().map(|einbau| Vorgang::Setzen { einbau }).collect();
    p.dacheinbau_setzen(&liste).expect("Dacheinbauten");
}
/// Dachfenster, Lüfter und Kamin auf der Westseite des Haupthauses.
fn satteldach(p: &mut Plan) -> String {
    p.dacheinbau = Default::default();
    dachbild::screen(p, 0);
    let d = daecher(&p.book)[0].id.clone();
    let fenster = |id: &str, name: &str, ort| Einbau {
        oeffnung: Some(Oeffnung::KlappSchwing),
        abstand: Some(Mindestabstand { meter: 0.3, beleg: beleg("Synthetische Festlegung") }),
        produkt: Some(Produkt {
            hersteller: "Probehersteller".into(),
            bezeichnung: "Muster 78/140".into(),
            u_wert: Some(1.1),
            g_wert: Some(0.5),
            schall: None,
            beleg: beleg("Synthetisches Datenblatt"),
        }),
        ..einbau(id, name, Art::Dachfenster, &d, ort, [0.78, 1.4, 0.1])
    };
    let liste = STELLEN
        .iter()
        .enumerate()
        .map(|(i, ort)| match i {
            0 | 1 => fenster(&format!("fenster-{i}"), &format!("Dachfenster {}", i + 1), *ort),
            2 => Einbau { rund: true, ..einbau("luefter", "Lüfter 1", Art::Luefter, &d, *ort, [0.2, 0.2, 0.5]) },
            _ => einbau("kamin", "Kamin 1", Art::Kamin, &d, *ort, [0.5, 0.5, 1.4]),
        })
        .collect();
    einsetzen(p, liste);
    d
}
/// Mitten von zwei Dachfenstern, Lüfter und Kamin.
const STELLEN: [(f64, f64); 4] = [(1.7, 6.3), (1.7, 4.2), (2.8, 3.), (3.2, 1.4)];

fn flachdach(p: &mut Plan) {
    p.dacheinbau = Default::default();
    dachbild::screen(p, 4);
    let d = daecher(&p.book)[0].id.clone();
    let kuppel = |id: &str, name: &str, ort, rund| Einbau {
        rund,
        oeffnung: Some(Oeffnung::Aufstellbar),
        ..einbau(id, name, Art::Lichtkuppel, &d, ort, [1.2, 1.2, 0.3])
    };
    let liste = vec![
        kuppel("kuppel-a", "Lichtkuppel 1", (2.5, 3.), false),
        kuppel("kuppel-b", "Lichtkuppel 2", (5., 3.), true),
        einbau("ausstieg", "Dachausstieg 1", Art::Dachausstieg, &d, (2.5, 6.), [0.8, 1.4, 0.35]),
        Einbau { rund: true, ..einbau("luefter", "Lüfter 1", Art::Luefter, &d, (5., 6.), [0.16, 0.16, 0.6]) },
    ];
    einsetzen(p, liste);
}

pub(super) fn screen(p: &mut Plan, ix: usize) {
    match ix {
        0 => {
            satteldach(p);
            p.perspective = true;
            p.view.pitch = 0.62;
            p.view.yaw = -0.5;
        }
        1 => {
            flachdach(p);
            p.perspective = true;
            p.view.pitch = 0.62;
            p.view.yaw = -0.5;
        }
        2 => {
            satteldach(p);
            p.dacheinbau_oeffnen(None);
        }
        3 => {
            satteldach(p);
            p.dacheinbau_bearbeiten("fenster-0");
        }
        4 => {
            // Eine neue Gaube steht genau auf dem ersten Dachfenster.
            let d = satteldach(p);
            let gaube = Gaube {
                id: "gaube".into(),
                art: Gaubenart::Schlepp,
                teil: 0,
                kante: GAUBE.0,
                mitte: GAUBE.1,
                abstand: 0.7,
                breite: 1.8,
                hoehe: 0.8,
                neigung: 12.,
            };
            p.dach_setzen(Aenderung::Gaube { dach: d, gaube }).expect("Gaube");
            p.dacheinbau_oeffnen(None);
        }
        6 => {
            // Beide Lichtkuppeln öffnen Aufbau und Dachplatte.
            flachdach(p);
            dachbild::schnitt(p, Pt::new(-1.5, 3.), Pt::new(13.5, 3.));
        }
        _ => {
            satteldach(p);
            let (_, y) = STELLEN[0];
            dachbild::schnitt(p, Pt::new(-1.5, y), Pt::new(13.5, y));
        }
    }
}
/// Westtraufe und Mitte der Gaube darauf, ab der Gebäudeecke bei y = 8,18.
const GAUBE: (usize, f64) = (3, 1.88);

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Context;

    #[test]
    fn jedes_dacheinbaubild_laesst_sich_herstellen() {
        let c = Context::default();
        let mut p = Box::new(Plan::new(&c));
        p.entry.open = false;
        p.konto.ohne_ki();
        for ix in (0..NAMEN.len()).chain((0..NAMEN.len()).rev()) {
            screen(&mut p, ix);
            for _ in 0..3 {
                let _ = c.run(Default::default(), |c| p.ui(c));
            }
            assert_eq!(p.dacheinbau.open, (2..=4).contains(&ix), "{}", NAMEN[ix]);
            assert_eq!(p.section.open, ix >= 5, "{}", NAMEN[ix]);
            let ungueltig = p.dacheinbau_stand().iter().filter(|s| !s.gueltig()).count();
            assert_eq!(ungueltig, usize::from(ix == 4), "{}", NAMEN[ix]);
        }
    }
}
