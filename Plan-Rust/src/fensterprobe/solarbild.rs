//! BIM-22 · Solaranlage im echten Fenster. Satteldach mit Gaube und Flachdach
//! mit Attika entstehen über dieselben Fachoperationen wie von Hand. Alle
//! Werte und Quellen sind frei erfunden.
use super::dachbild;
use crate::{
    app::{Plan, Tool},
    baukoerper::dach::{daecher, Aenderung, Gaube, Gaubenart, Kante},
    solar::{
        Abstand, Angabe, Art, Aufstellung, Beleg, Brandschutz, Dachkante, Format, Modul, Vorgang, Wert,
    },
};

pub(super) const NAMEN: [&str; 8] = [
    "Solar-Satteldach",
    "Solar-Gaube-verschoben",
    "Solar-Flachdach",
    "Solar-Formular",
    "Solar-Erster-Schritt",
    "Solar-Dachaufsicht",
    "Solar-Satteldach-3D",
    "Solar-Flachdach-3D",
];

fn beleg(quelle: &str) -> Beleg {
    Beleg { quelle: quelle.into(), stand: "Prüfstand 2026-12".into() }
}
fn module() -> [Vorgang; 2] {
    let modul = |id: &str, name: &str, art, breite, laenge, dicke, leistung, masse| Vorgang::Modul {
        modul: Modul {
            id: id.into(),
            name: name.into(),
            art,
            breite,
            laenge,
            dicke: Some(dicke),
            leistung,
            masse: Some(masse),
            beleg: beleg("Synthetisches Datenblatt"),
        },
    };
    [
        modul("pv", "Probemodul 400", Art::Photovoltaik, 1000., 1700., 35., Some(400.), 22.),
        modul("st", "Probekollektor", Art::Solarthermie, 1100., 2000., 80., None, 40.),
    ]
}
fn feld(id: &str, name: &str, dach: &str, (teil, kante): (usize, usize), modul: &str, aufstellung: Aufstellung) -> Vorgang {
    let flach = matches!(aufstellung, Aufstellung::Aufgestaendert { .. });
    Vorgang::Feld {
        id: id.into(),
        name: name.into(),
        angabe: Angabe {
            dach: dach.into(),
            teil,
            kante,
            modul: modul.into(),
            format: if flach { Format::Quer } else { Format::Hoch },
            fuge: 20.,
            aufstellung,
            abstand: Abstand { rand: 0.3, hindernis: 0.2, beleg: beleg("Synthetische Festlegung") },
            brandschutz: None,
            unterbau: Some(Wert { wert: if flach { 30. } else { 4. }, beleg: beleg("Synthetisches Datenblatt") }),
        },
    }
}
/// Westseite des Haupthauses und Südseite des Anbaus im Dachmodell.
const WEST: (usize, usize) = (0, 3);
const ANBAU: (usize, usize) = (1, 2);

/// Haus mit Dach aus dem Bild zum Dachanschluss.
fn haus(p: &mut Plan, flach: bool) -> String {
    p.solar = Default::default();
    dachbild::screen(p, if flach { 4 } else { 0 });
    p.solar_setzen(&module()).expect("Module");
    daecher(&p.book)[0].id.clone()
}
fn gaube(p: &mut Plan, dach: &str, mitte: f64) {
    let id = daecher(&p.book)[0].gauben.first().map_or(String::new(), |g| g.id.clone());
    let gaube = Gaube {
        id,
        art: Gaubenart::Schlepp,
        teil: WEST.0,
        kante: WEST.1,
        mitte,
        abstand: 0.7,
        breite: 1.8,
        hoehe: 0.8,
        neigung: 12.,
    };
    p.dach_setzen(Aenderung::Gaube { dach: dach.into(), gaube }).expect("Gaube");
}
fn satteldach(p: &mut Plan) -> String {
    let d = haus(p, false);
    // Neben der Traufflucht des Anbaus, dort ist die Westfläche geteilt.
    gaube(p, &d, 5.5);
    let parallel = Aufstellung::Dachparallel {};
    p.solar_setzen(&[feld("west", "Feld West", &d, WEST, "pv", parallel)]).expect("PV");
    p.solar_setzen(&[feld("anbau", "Kollektoren", &d, ANBAU, "st", parallel)]).expect("ST");
    d
}
fn flachdach(p: &mut Plan) -> String {
    let d = haus(p, true);
    let auf = Aufstellung::Aufgestaendert { neigung: 15., ausrichtung: 180., sonnenhoehe: 20. };
    let t = &daecher(&p.book)[0].teile[0];
    let (n, k) = (t.ring.len(), t.kanten.iter().position(|k| *k == Kante::Traufe).expect("Traufe"));
    let mut v = feld("flach", "Feld Dach", &d, (0, k), "pv", auf);
    if let Vorgang::Feld { angabe, .. } = &mut v {
        // Seitliche Dachkante, als stünde dort eine Brandwand.
        let kante = (k + 1) % n;
        angabe.brandschutz = Some(Brandschutz {
            abstand: 1.25,
            kanten: vec![Dachkante { teil: 0, kante }],
            beleg: beleg("Synthetische Vorgabe"),
        });
    }
    p.solar_setzen(&[v]).expect("Flachdach");
    d
}

pub(super) fn screen(p: &mut Plan, ix: usize) {
    match ix {
        0 => {
            satteldach(p);
            p.solar_oeffnen(None);
        }
        1 => {
            let d = satteldach(p);
            gaube(p, &d, 3.4);
            p.solar_oeffnen(None);
        }
        2 => {
            flachdach(p);
            p.solar_oeffnen(None);
        }
        3 => {
            flachdach(p);
            p.solar_oeffnen(None);
            p.solar_bearbeiten("flach");
        }
        4 => {
            dachbild::screen(p, 0);
            p.solar_oeffnen(None);
        }
        5 => {
            satteldach(p);
            p.perspective = false;
            p.tool(Tool::Select);
        }
        6 => {
            satteldach(p);
            p.perspective = true;
            p.view.pitch = 0.62;
            p.view.yaw = -0.5;
        }
        _ => {
            flachdach(p);
            p.perspective = true;
            p.view.pitch = 0.62;
            p.view.yaw = -0.5;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Context;

    #[test]
    fn jedes_solarbild_laesst_sich_herstellen() {
        let c = Context::default();
        let mut p = Box::new(Plan::new(&c));
        p.entry.open = false;
        p.konto.ohne_ki();
        for ix in (0..NAMEN.len()).chain((0..NAMEN.len()).rev()) {
            screen(&mut p, ix);
            for _ in 0..3 {
                let _ = c.run(Default::default(), |c| p.ui(c));
            }
            assert_eq!(p.solar.open, ix <= 4, "{}", NAMEN[ix]);
            assert_eq!(p.book.solar.felder.is_empty(), ix == 4, "{}", NAMEN[ix]);
            assert_eq!(p.solar_stand().ungueltig() > 0, ix == 1, "{}", NAMEN[ix]);
        }
    }
}
