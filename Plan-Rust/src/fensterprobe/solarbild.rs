//! BIM-22 · Solaranlage im echten Fenster. Satteldach mit Gaube und Flachdach
//! mit Attika entstehen über dieselben Fachoperationen wie von Hand. Alle
//! Werte und Quellen sind frei erfunden.
use super::dachbild;
use crate::{
    app::{Plan, Tool},
    baukoerper::dach::{daecher, Aenderung, Gaube, Gaubenart, Kante},
    solar::{
        Abstand, Angabe, Art, Aufstellung, Beleg, Brandschutz, Dachkante, Format, Modul, Strang, Strom, Temperatur,
        Vorgang, Wechselrichter, Wert,
    },
};

pub(super) const NAMEN: [&str; 13] = [
    "Solar-Satteldach",
    "Solar-Gaube-verschoben",
    "Solar-Flachdach",
    "Solar-Formular",
    "Solar-Erster-Schritt",
    "Solar-Dachaufsicht",
    "Solar-Satteldach-3D",
    "Solar-Flachdach-3D",
    "Solar-Ost-West",
    "Solar-Ost-West-3D",
    "Solar-Schatten",
    "Solar-Straenge",
    "Solar-Strangformular",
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
            apertur: (art == Art::Solarthermie).then_some(2.),
            strom: (art == Art::Photovoltaik).then_some(Strom {
                uoc: 37.,
                umpp: 31.,
                isc: 13.9,
                impp: 12.9,
                tk_uoc: -0.28,
                tk_umpp: Some(-0.35),
            }),
            beleg: beleg("Synthetisches Datenblatt"),
        },
    };
    [
        modul("pv", "Probemodul 400", Art::Photovoltaik, 1000., 1700., 35., Some(400.), 22.),
        modul("st", "Probekollektor", Art::Solarthermie, 1100., 2000., 80., None, 40.),
    ]
}
fn feld(id: &str, name: &str, dach: &str, (teil, kante): (usize, usize), modul: &str, aufstellung: Aufstellung) -> Vorgang {
    let flach = !matches!(aufstellung, Aufstellung::Dachparallel {});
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
    // Über der Traufflucht des Anbaus, die Westfläche geht dort durch.
    gaube(p, &d, 6.);
    let parallel = Aufstellung::Dachparallel {};
    p.solar_setzen(&[feld("west", "Feld West", &d, WEST, "pv", parallel)]).expect("PV");
    p.solar_setzen(&[feld("anbau", "Kollektoren", &d, ANBAU, "st", parallel)]).expect("ST");
    d
}
fn flachdach(p: &mut Plan) -> String {
    flachdach_mit(p, Aufstellung::Aufgestaendert { neigung: 15., ausrichtung: 180., sonnenhoehe: 20. })
}
fn ost_west(p: &mut Plan) {
    flachdach_mit(p, Aufstellung::OstWest { neigung: 10., ausrichtung: 90., spalt: 40., gasse: 0.6 });
}
/// Belegter Standort, damit Himmelsrichtung und Schatten berechnet werden.
fn standort(p: &mut Plan) {
    let mut v = serde_json::to_value(&p.book.analysis).expect("Analyse");
    let w = |n: &str, e: &str, w: f64| serde_json::json!({"name": n, "unit": e, "number": w});
    v["groups"][3] = serde_json::json!({"source": "Synthetischer Lageplan", "version": "1", "values": [
        w("Breite N", "°", 46.5), w("Länge E", "°", 11.3),
        w("Nord ab Planoben rechtsherum", "°", 0.), w("Ortzeit inkl. Sommerzeit", "h", 14.),
        w("Minute", "min", 0.), w("Versatz zu UTC", "h", 2.), w("Höhe Vergleichsstab", "m", 3.)]});
    let mut b = p.book.clone();
    b.analysis = serde_json::from_value(v).expect("Standort");
    p.try_commit_all(p.doc.clone(), b, false).expect("Standort übernehmen");
}
/// Zwei Stränge, der zweite ist für den MPP-Bereich zu kurz.
fn straenge(p: &mut Plan, feld: &str) {
    let strang = |id: &str, name: &str, module, eingang| Vorgang::Strang {
        strang: Strang {
            id: id.into(),
            name: name.into(),
            feld: feld.into(),
            seite: 0,
            module,
            parallel: 1,
            wechselrichter: "wr".into(),
            eingang,
        },
    };
    p.solar_setzen(&[
        Vorgang::Wechselrichter {
            wechselrichter: Wechselrichter {
                id: "wr".into(),
                name: "Probewechselrichter".into(),
                umax: 1000.,
                mpp: [140., 800.],
                imax: 26.,
                iscmax: 40.,
                eingaenge: 2,
                beleg: beleg("Synthetisches Datenblatt"),
            },
        },
        Vorgang::Temperatur {
            temperatur: Temperatur { min: -10., max: 70., beleg: beleg("Synthetische Festlegung") },
        },
        strang("s1", "Strang 1", 6, 1),
        strang("s2", "Strang 2", 4, 2),
    ])
    .expect("Stränge");
}
fn flachdach_mit(p: &mut Plan, auf: Aufstellung) -> String {
    let d = haus(p, true);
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
        8 => {
            ost_west(p);
            standort(p);
            p.solar_oeffnen(None);
        }
        10 => {
            satteldach(p);
            standort(p);
            p.solar_oeffnen(None);
            p.solar_schatten_zeigen();
        }
        11 => {
            satteldach(p);
            straenge(p, "west");
            p.solar_oeffnen(None);
            p.solar_blaettern("Stränge und Wechselrichter");
        }
        12 => {
            satteldach(p);
            straenge(p, "west");
            p.solar_oeffnen(None);
            p.solar_strang_bearbeiten("s2");
        }
        n => {
            if n == 9 {
                ost_west(p);
            } else {
                flachdach(p);
            }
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

    /// Texte mit ihrem Rechteck in der Reihenfolge des Zeichnens.
    fn texte(c: &Context, p: &mut Plan) -> Vec<(String, eframe::egui::Rect)> {
        use eframe::egui::{Pos2, RawInput, Rect, Shape};
        let schirm = Some(Rect::from_min_size(Pos2::ZERO, eframe::egui::vec2(1440., 900.)));
        let mut out = Vec::new();
        for _ in 0..4 {
            let bild = c.run(RawInput { screen_rect: schirm, ..Default::default() }, |c| {
                p.ui(c);
            });
            out = bild
                .shapes
                .iter()
                .filter_map(|s| match &s.shape {
                    Shape::Text(t) => Some((t.galley.text().to_string(), Rect::from_min_size(t.pos, t.galley.size()))),
                    _ => None,
                })
                .collect();
        }
        out
    }

    /// Im Grundriss weichen die Raumschilder den Beschriftungen der Felder aus.
    #[test]
    fn raumschilder_verdecken_keine_modulfelder() {
        let c = Context::default();
        let mut p = Box::new(Plan::new(&c));
        p.entry.open = false;
        p.konto.ohne_ki();
        screen(&mut p, 5);
        let t = texte(&c, &mut p);
        for name in ["Feld West", "Kollektoren"] {
            let feld = t.iter().find(|x| x.0.starts_with(name)).expect(name).1;
            for (text, r) in t.iter().filter(|x| x.0.starts_with("R 0") || x.0.ends_with(" m²")) {
                assert!(!r.intersects(feld), "{text} verdeckt {name}: {r:?} {feld:?}");
            }
        }
        assert_eq!(t.iter().filter(|x| x.0.starts_with("R 0")).count(), 5);
    }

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
            assert_eq!(p.solar.open, ix <= 4 || matches!(ix, 8 | 10..=12), "{}", NAMEN[ix]);
            assert_eq!(p.book.solar.felder.is_empty(), ix == 4, "{}", NAMEN[ix]);
            assert_eq!(p.solar_stand().ungueltig() > 0, ix == 1, "{}", NAMEN[ix]);
        }
    }
}
