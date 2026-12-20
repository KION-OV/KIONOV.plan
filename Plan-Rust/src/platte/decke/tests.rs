//! Abnahmefall BIM-12: trapezförmiger Deckenausschnitt mit geneigtem Estrich,
//! Schacht durch alle Schichten, Randanschlüsse je Schicht. Synthetische Daten.
use super::geometrie::{koerper, mengen, schicht, schnitt, umriss};
use super::*;

fn p(x: f64, y: f64) -> Pt {
    Pt::new(x, y)
}
fn near(a: f64, b: f64, tol: f64) {
    assert!((a - b).abs() <= tol, "{a} != {b} (±{tol})");
}
fn trapez() -> Vec<Pt> {
    vec![p(0., 0.), p(8., 0.), p(6., 5.), p(2., 5.)]
}
fn schacht() -> Vec<Pt> {
    vec![p(3., 2.), p(4., 2.), p(4., 2.8), p(3., 2.8)]
}
const ESTRICH: usize = 3;

fn lauf(stand: &Decken, auftraege: &[Auftrag]) -> Decken {
    auftraege.iter().fold(stand.clone(), |s, a| {
        a.anwenden(&s).unwrap_or_else(|e| panic!("{a:?}: {e}")).0
    })
}

/// GD01 von unten: Innenputz, Stahlbeton, Trittschall, Estrich, Parkett.
fn abnahme_ohne_raender() -> Decken {
    lauf(
        &Decken::default(),
        &[
            Auftrag::Anlegen {
                ebene: 1,
                typ: "GD01@1".into(),
                kontur: trapez(),
                unterkante: 0.,
            },
            Auftrag::Gefaelle {
                decke: 1,
                schicht: ESTRICH,
                gefaelle: Some(Gefaelle {
                    schicht: ESTRICH,
                    tiefpunkt: p(4., 0.),
                    richtung: p(0., 2.),
                    neigung: 0.015,
                }),
            },
            Auftrag::Oeffnung {
                decke: 1,
                oeffnung: Oeffnung {
                    id: 0,
                    name: "Schacht".into(),
                    kontur: schacht(),
                    schichten: None,
                },
            },
        ],
    )
}

#[test]
fn deckentypen_aus_der_bibliothek_mit_schichtfolge() {
    let typen = deckentypen();
    let gd01 = deckentyp("GD01@1").expect("GD01 in der Bibliothek");
    assert!(typen.len() >= 2);
    let rollen = gd01.schichten.iter().map(|s| s.rolle).collect::<Vec<_>>();
    assert_eq!(
        rollen,
        [
            Rolle::Unterdecke,
            Rolle::Tragschicht,
            Rolle::Trittschall,
            Rolle::Estrich,
            Rolle::Belag
        ]
    );
    let stoffe = gd01.schichten.iter().map(|s| s.stoff.as_str()).collect::<Vec<_>>();
    assert_eq!(stoffe, ["I", "B", "L", "S", "F"]);
    near(gd01.dicke(), 0.34, 1e-12);
    assert_eq!(baustoff("S").unwrap().role, "SCREED");
    // Holzdecke: Beplankung über dem Brettsperrholz bleibt Tragschicht.
    let gd02 = deckentyp("GD02@1").unwrap();
    assert_eq!(gd02.schichten[3].stoff, "O");
    assert_eq!(gd02.schichten[3].rolle, Rolle::Tragschicht);
    assert_eq!(gd02.finde(Rolle::Estrich, 0), Some(5));
    for t in typen {
        t.pruefe().unwrap();
        assert!(t.aufbau().starts_with("Belag"));
    }
}

#[test]
fn abnahme_schacht_bleibt_in_allen_schichten_frei() {
    let s = abnahme_ohne_raender();
    let d = s.get(1).unwrap();
    assert_eq!(d.oeffnungen[0].id, 1);
    let mitte = p(3.5, 2.4);
    for i in 0..d.schichten() {
        let f = schicht(d, i).unwrap();
        // Trapez 30 m² minus Schacht 0,8 m².
        near(f.flaeche(), 29.2, 1e-6);
        assert!(!f.enthaelt(mitte), "Schicht {i} deckt den Schacht");
        assert!(f.enthaelt(p(2., 2.4)));
    }
    // Schnitt quer durch den Schacht: jede Schicht ist an derselben Stelle offen.
    let teile = schnitt(d, p(-1., 2.4), p(9., 2.4)).unwrap();
    for i in 0..d.schichten() {
        let eigene = teile.iter().filter(|t| t.schicht == i).collect::<Vec<_>>();
        assert_eq!(eigene.len(), 2, "Schicht {i}");
        near(eigene[0].von, 1. + 0.96, 1e-6);
        near(eigene[0].bis, 4., 1e-6);
        near(eigene[1].von, 5., 1e-6);
        near(eigene[1].bis, 1. + 8. - 0.96, 1e-6);
    }
    // Körper: an jeder Schicht vier Schachtwände.
    for k in koerper(d).unwrap() {
        let wand = k
            .seiten
            .iter()
            .filter(|q| q.iter().all(|v| (2.9..=4.1).contains(&v[0]) && (1.9..=2.9).contains(&v[1])))
            .count();
        assert_eq!(wand, 4, "{:?}", k.rolle);
    }
}

#[test]
fn abnahme_geneigter_estrich_hoehen_und_mengen() {
    let s = abnahme_ohne_raender();
    let d = s.get(1).unwrap();
    // Estrich am Tiefpunkt 60 mm, je Meter bergauf 15 mm mehr.
    near(d.dicke(ESTRICH, p(1., 0.)), 0.06, 1e-12);
    near(d.dicke(ESTRICH, p(2., 5.)), 0.135, 1e-12);
    near(d.z_unten(ESTRICH, p(2., 2.4)), 0.015 + 0.22 + 0.03, 1e-12);
    near(d.z_oben(4, p(2., 5.)), 0.34 + 0.075, 1e-12);
    let teil = schnitt(d, p(-1., 2.4), p(9., 2.4))
        .unwrap()
        .into_iter()
        .find(|t| t.schicht == ESTRICH)
        .unwrap();
    near(teil.oben[0] - teil.unten[0], 0.096, 1e-9);
    near(teil.oben[1] - teil.unten[1], 0.096, 1e-9);
    // Schräger Schnitt bergauf: Oberkante steigt linear.
    let schraeg = schnitt(d, p(1.5, 0.), p(1.5, 5.)).unwrap();
    let e = schraeg.iter().find(|t| t.schicht == ESTRICH).unwrap();
    near(e.oben[1] - e.oben[0], 0.015 * (e.bis - e.von), 1e-9);

    let m = mengen(d).unwrap();
    // ∫(8 − 0,8y)(0,06 + 0,015y) dy über 0..5 = 2,8 m³, Schacht 0,8 m² · 96 mm.
    near(m[ESTRICH].volumen, 2.8 - 0.0768, 1e-6);
    near(m[ESTRICH].dicke_min, 0.06, 1e-9);
    near(m[ESTRICH].dicke_max, 0.135, 1e-9);
    near(m[ESTRICH].masse, m[ESTRICH].volumen * 1950., 1e-6);
    near(m[1].volumen, 29.2 * 0.22, 1e-6);
    let k = koerper(d).unwrap();
    for (k, m) in k.iter().zip(&m) {
        near(k.volumen, m.volumen, 1e-12);
    }
    // Die Oberseite des Belags folgt dem Estrich.
    let hoch = k[4]
        .oben
        .iter()
        .flatten()
        .map(|v| v[2])
        .fold(f64::MIN, f64::max);
    near(hoch, 0.34 + 0.075, 1e-9);
}

#[test]
fn randanschluesse_je_schicht_an_waenden() {
    let s = lauf(
        &abnahme_ohne_raender(),
        &[
            // Estrich mit 10 mm Randdämmstreifen an allen vier Kanten.
            Auftrag::Rand {
                decke: 1,
                rand: Rand { kante: 0, schicht: ESTRICH, art: Randart::Randstreifen { dicke: 0.01 }, wand: Some(11) },
            },
            Auftrag::Rand {
                decke: 1,
                rand: Rand { kante: 1, schicht: ESTRICH, art: Randart::Randstreifen { dicke: 0.01 }, wand: Some(12) },
            },
            Auftrag::Rand {
                decke: 1,
                rand: Rand { kante: 2, schicht: ESTRICH, art: Randart::Randstreifen { dicke: 0.01 }, wand: Some(13) },
            },
            Auftrag::Rand {
                decke: 1,
                rand: Rand { kante: 3, schicht: ESTRICH, art: Randart::Randstreifen { dicke: 0.01 }, wand: Some(14) },
            },
            // Unterdecke endet 50 mm vor der Wand an Kante 3.
            Auftrag::Rand {
                decke: 1,
                rand: Rand { kante: 2, schicht: 0, art: Randart::Ruecksprung { abstand: 0.05 }, wand: None },
            },
            // Tragschicht liegt an Kante 1 um 100 mm auf.
            Auftrag::Rand {
                decke: 1,
                rand: Rand { kante: 0, schicht: 1, art: Randart::Ueberstand { mass: 0.1 }, wand: None },
            },
        ],
    );
    let d = s.get(1).unwrap();
    // Unterdecke: obere Kante y = 5 rückt auf y = 4,95.
    let u = umriss(d, 0).unwrap();
    assert!(u.punkte.iter().all(|q| q.y <= 4.95 + 1e-9));
    near(schicht(d, 0).unwrap().flaeche(), 29.2 - (4. + 4.04) / 2. * 0.05, 1e-6);
    // Tragschicht steht unten 100 mm vor.
    assert!(umriss(d, 1).unwrap().punkte.iter().any(|q| (q.y + 0.1).abs() < 1e-9));
    // Estrich ist allseitig 10 mm kleiner, Randstreifen = Umfang der Estrichkontur.
    let e = umriss(d, ESTRICH).unwrap();
    let umfang = e.kanten.iter().map(|(a, b)| a.dist(*b)).sum::<f64>();
    let m = mengen(d).unwrap();
    near(m[ESTRICH].randstreifen, umfang, 1e-9);
    assert!(umfang < 8. + 4. + 2. * 29_f64.sqrt());
    near(
        m[ESTRICH].flaeche,
        crate::platte::flaeche(&e.punkte) - 0.8,
        1e-6,
    );
    // Trittschall und Belag bleiben bündig.
    near(m[2].flaeche, 29.2, 1e-6);
    // Bündig entfernt den Anschluss wieder.
    let zurueck = lauf(
        &s,
        &[Auftrag::Rand {
            decke: 1,
            rand: Rand { kante: 2, schicht: 0, art: Randart::Buendig, wand: None },
        }],
    );
    assert_eq!(zurueck.get(1).unwrap().raender.len(), d.raender.len() - 1);
}

#[test]
fn oeffnung_nur_in_gewaehlten_schichten() {
    let s = lauf(
        &abnahme_ohne_raender(),
        &[Auftrag::Oeffnung {
            decke: 1,
            oeffnung: Oeffnung {
                id: 0,
                name: "Leuchte".into(),
                kontur: vec![p(5., 1.), p(5.4, 1.), p(5.2, 1.4)],
                schichten: Some(vec![0]),
            },
        }],
    );
    let d = s.get(1).unwrap();
    assert_eq!(d.oeffnungen[1].id, 2);
    let mitte = p(5.2, 1.15);
    assert!(!schicht(d, 0).unwrap().enthaelt(mitte));
    for i in 1..d.schichten() {
        assert!(schicht(d, i).unwrap().enthaelt(mitte));
    }
    near(schicht(d, 0).unwrap().flaeche(), 29.2 - 0.08, 1e-6);
}

#[test]
fn ungueltige_auftraege_aendern_nichts() {
    let s = abnahme_ohne_raender();
    let falsch = [
        // 5 % auf 5 m ergeben 310 mm Estrich.
        Auftrag::Gefaelle {
            decke: 1,
            schicht: ESTRICH,
            gefaelle: Some(Gefaelle { schicht: 0, tiefpunkt: p(4., 0.), richtung: p(0., 1.), neigung: 0.05 }),
        },
        // Gefälle fällt unter die Mindestdicke.
        Auftrag::Gefaelle {
            decke: 1,
            schicht: ESTRICH,
            gefaelle: Some(Gefaelle { schicht: 0, tiefpunkt: p(4., 5.), richtung: p(0., 1.), neigung: 0.01 }),
        },
        Auftrag::Oeffnung {
            decke: 1,
            oeffnung: Oeffnung { id: 0, name: "draußen".into(), kontur: vec![p(20., 20.), p(21., 20.), p(21., 21.)], schichten: None },
        },
        Auftrag::Oeffnung {
            decke: 1,
            oeffnung: Oeffnung { id: 0, name: "alles".into(), kontur: vec![p(-1., -1.), p(9., -1.), p(9., 6.), p(-1., 6.)], schichten: None },
        },
        Auftrag::Oeffnung {
            decke: 1,
            oeffnung: Oeffnung { id: 0, name: "Schicht".into(), kontur: schacht(), schichten: Some(vec![9]) },
        },
        Auftrag::Rand {
            decke: 1,
            rand: Rand { kante: 0, schicht: 1, art: Randart::Ruecksprung { abstand: 0.6 }, wand: None },
        },
        Auftrag::Typ { decke: 1, typ: "XX@9".into() },
        Auftrag::Entfernen { decke: 7 },
        Auftrag::Anlegen { ebene: 0, typ: "GD01@1".into(), kontur: vec![p(0., 0.), p(1., 1.), p(0., 1.), p(1., 0.)], unterkante: 0. },
    ];
    for a in falsch {
        assert!(a.anwenden(&s).is_err(), "{a:?} wurde angenommen");
    }
    assert_eq!(s, abnahme_ohne_raender());
}

#[test]
fn typwechsel_uebertraegt_gefaelle_und_oeffnungen() {
    let s = lauf(&abnahme_ohne_raender(), &[Auftrag::Typ { decke: 1, typ: "GD02@1".into() }]);
    let d = s.get(1).unwrap();
    assert_eq!(d.typ.id, "GD02@1");
    assert_eq!(d.gefaelle[0].schicht, d.typ.finde(Rolle::Estrich, 0).unwrap());
    // GD02 hat 50 mm Estrich, am Hochpunkt also 125 mm.
    let e = d.typ.finde(Rolle::Estrich, 0).unwrap();
    near(mengen(d).unwrap()[e].dicke_max, 0.125, 1e-9);
    for i in 0..d.schichten() {
        assert!(!schicht(d, i).unwrap().enthaelt(p(3.5, 2.4)));
    }
    let weg = lauf(&s, &[Auftrag::Entfernen { decke: 1 }]);
    assert!(weg.is_empty());
}

#[test]
fn agentenauftrag_als_json_nimmt_denselben_weg() {
    let a = Auftrag::Oeffnung {
        decke: 1,
        oeffnung: Oeffnung { id: 0, name: "Schacht".into(), kontur: schacht(), schichten: None },
    };
    let text = serde_json::to_string(&a).unwrap();
    assert!(text.contains("\"auftrag\":\"oeffnung\""));
    assert_eq!(Auftrag::aus_json(&text).unwrap(), a);
    assert!(Auftrag::aus_json("{\"auftrag\":\"sprengen\"}").is_err());
    let s = abnahme_ohne_raender();
    let json = serde_json::to_string(&s).unwrap();
    assert_eq!(serde_json::from_str::<Decken>(&json).unwrap(), s);
}

#[test]
fn fachoperation_ist_mit_strg_z_ruecknehmbar() {
    let mut plan = crate::app::Plan::new(&eframe::egui::Context::default());
    let anlegen = Auftrag::Anlegen { ebene: 0, typ: "GD01@1".into(), kontur: trapez(), unterkante: 0. };
    anlegen.ausfuehren(&mut plan).unwrap();
    let schacht = Auftrag::Oeffnung {
        decke: 1,
        oeffnung: Oeffnung { id: 0, name: "Schacht".into(), kontur: schacht(), schichten: None },
    };
    schacht.ausfuehren(&mut plan).unwrap();
    assert_eq!(plan.book.decken.get(1).unwrap().oeffnungen.len(), 1);
    assert!(plan.apply_step(false).unwrap());
    assert!(plan.book.decken.get(1).unwrap().oeffnungen.is_empty());
    assert!(plan.apply_step(false).unwrap());
    assert!(plan.book.decken.is_empty());
    assert!(plan.apply_step(true).unwrap());
    assert!(plan.apply_step(true).unwrap());
    assert_eq!(plan.book.decken.get(1).unwrap().oeffnungen.len(), 1);
    // Ein abgelehnter Auftrag hinterlässt keinen Verlaufsschritt.
    let schritte = plan.back.len();
    assert!(Auftrag::Entfernen { decke: 9 }.ausfuehren(&mut plan).is_err());
    assert_eq!(plan.back.len(), schritte);
}
