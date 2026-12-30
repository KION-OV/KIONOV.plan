//! Stützen, Unterzüge und Leitungen aus dem Scan mit gesetzten Maßen.
use super::*;
use crate::{
    bestandspruefung::bauteilscan,
    laserscan::{
        kandidaten::{Eintrag, Stand as Scanstand},
        Frame,
    },
    stuetze::{Kante, Querschnitt as Bauquerschnitt, Stuetze, Teil, Traeger},
};
use aufmasskern::kandidaten::{
    Abschnitt, Herkunft as Punktlage, Kandidat, Klasse, Mass as Scanmass, Querschnitt,
};

const STUETZE: u32 = 1;
const LEITUNG: u32 = 2;

fn mass(wert: f64, unsicherheit: f64, gemessen: bool) -> Scanmass {
    Scanmass {
        wert,
        unsicherheit,
        herkunft: if gemessen {
            Punktlage::Gemessen
        } else {
            Punktlage::Abgeleitet
        },
    }
}
fn eintrag(
    id: u32,
    klasse: Klasse,
    querschnitt: Querschnitt,
    abschnitte: &[(f64, bool)],
) -> Eintrag {
    let mut x = 0.;
    let abschnitte = abschnitte
        .iter()
        .map(|&(laenge, sichtbar)| {
            let von = [x, 1., 0.5];
            x += laenge;
            Abschnitt {
                von,
                bis: [x, 1., 0.5],
                herkunft: if sichtbar {
                    Punktlage::Gemessen
                } else {
                    Punktlage::Angenommen
                },
                punkte: usize::from(sichtbar) * 10,
            }
        })
        .collect();
    Eintrag {
        ziel: None,
        id,
        scan: "abcdef0123456789".into(),
        bezug: Frame::Local {
            at: [1., 2., 0.],
            angle: 0.,
        },
        toleranz: 0.008,
        kandidat: Kandidat {
            klasse,
            alternativen: vec![],
            querschnitt,
            richtung: [1., 0., 0.],
            abschnitte,
            boden: Some(0.),
            decke: Some(2.6),
            rms: 0.002,
            punkte: (1..=40).collect(),
            hinweise: vec![],
        },
        stand: Scanstand::Offen,
    }
}
/// Stütze 300 ± 3 mm gemessen, 240 ± 10 mm nur abgeleitet. Leitung Ø 28 ± 1 mm
/// mit 1,10 m verdecktem Verlauf bei 4,38 m Länge.
pub(super) fn mit_kandidaten() -> Box<Plan> {
    let mut p = plan();
    let stuetze = Querschnitt::Rechteck {
        breite: mass(0.300, 0.003, true),
        tiefe: mass(0.240, 0.010, false),
    };
    let rohr = Querschnitt::Rund {
        durchmesser: mass(0.028, 0.001, true),
    };
    let e = &mut p.book.kandidaten.eintraege;
    e.insert(
        STUETZE,
        eintrag(STUETZE, Klasse::Stuetze, stuetze, &[(2.6, true)]),
    );
    let verlauf = [(1.6, true), (1.1, false), (1.68, true)];
    e.insert(LEITUNG, eintrag(LEITUNG, Klasse::Leitung, rohr, &verlauf));
    p
}
fn bauteil_anlegen(p: &mut Plan, kandidat: u32, id: u32, querschnitt: Bauquerschnitt) {
    let s = Stuetze {
        id,
        ebene: 0,
        fuss: Pt::new(2., 1.),
        querschnitt,
        drehung: 0.,
        unten: Kante::GESCHOSS,
        oben: Kante::DECKE,
        stoff: "stahlbeton".into(),
        typ: crate::stuetze::STANDARD_STUETZE.into(),
    };
    p.book.tragwerk.stuetzen.insert(id, s);
    p.book
        .kandidaten
        .eintraege
        .get_mut(&kandidat)
        .unwrap()
        .stand = Scanstand::Bestaetigt {
        teil: Some(Teil::Stuetze(id)),
    };
}
fn rechteck(breite: f64, tiefe: f64) -> Bauquerschnitt {
    Bauquerschnitt::Rechteck { breite, tiefe }
}
fn am(p: &Plan, kandidat: u32, m: Merkmal) -> Vorschlag {
    let b = pruefen(&p.doc, &p.book, &[]).unwrap();
    vorschlag_an(&b, &Stelle::am_kandidaten(kandidat, m)).clone()
}
/// Unabhängig vom Programm in ganzen Mikrometern gerechnet.
fn passt_zusammen(plan: f64, scan: f64, sigma: f64) -> bool {
    let um = |v: f64| (v * 1000.).round() as i64;
    (um(plan) - um(scan)).abs() <= um(sigma)
}

#[test]
fn scankandidaten_zeigen_was_gemessen_abgeleitet_und_verdeckt_ist() {
    let p = mit_kandidaten();
    for (id, m, stand) in [
        (STUETZE, Merkmal::Einordnung, Stand::Unklar),
        (STUETZE, Merkmal::Breite, Stand::Gestuetzt),
        (STUETZE, Merkmal::Tiefe, Stand::Angenommen),
        (LEITUNG, Merkmal::Einordnung, Stand::Unklar),
        (LEITUNG, Merkmal::Durchmesser, Stand::Gestuetzt),
        (LEITUNG, Merkmal::Verlauf, Stand::Angenommen),
    ] {
        assert_eq!(am(&p, id, m).stand, stand, "{id} {m:?}");
    }
    let b = pruefen(&p.doc, &p.book, &[]).unwrap();
    assert_eq!((b.vorschlaege.len(), b.luecken.len()), (6, 4));
    let v = am(&p, LEITUNG, Merkmal::Verlauf);
    assert!(v.grund.contains("1,10 m von 4,38 m"), "{}", v.grund);
    assert_eq!(v.bauteil, "Leitung K-02");
    // Ohne Kandidaten bleibt das Projekt ohne Befund, verworfene zählen nicht.
    let mut p = p;
    for e in p.book.kandidaten.eintraege.values_mut() {
        e.stand = Scanstand::Verworfen {
            grund: "Regal".into(),
        };
    }
    assert!(pruefen(&p.doc, &p.book, &[])
        .unwrap()
        .vorschlaege
        .is_empty());
}

/// Referenz von Hand: Der Scan ergibt 300 ± 3 mm. 303 mm im Modell passen
/// gerade noch, 303,1 mm sind ein Widerspruch.
#[test]
fn grenzfall_modell_gegen_scan_mit_gegenrechnung() {
    for mm in [296.9, 297., 300., 303., 303.1, 360.] {
        let mut p = mit_kandidaten();
        bauteil_anlegen(&mut p, STUETZE, 1, rechteck(mm / 1000., 0.24));
        let v = am(&p, STUETZE, Merkmal::Breite);
        let soll = if passt_zusammen(mm, 300., 3.) {
            (Stand::Gestuetzt, Some(mm))
        } else {
            (Stand::Widerspruch, Some(300.))
        };
        assert_eq!((v.stand, v.ziel_mm), soll, "{mm}");
        // Die verdeckte Tiefe bleibt offen, auch wenn sie im Modell gleich ist.
        assert_eq!(am(&p, STUETZE, Merkmal::Tiefe).stand, Stand::Angenommen);
    }
    assert!(passt_zusammen(303., 300., 3.) && !passt_zusammen(303.1, 300., 3.));
}

/// Eine Änderung am Modell ändert nur dieses Maß im Bericht.
#[test]
fn geaenderter_querschnitt_aendert_nur_dieses_mass() {
    let mut p = mit_kandidaten();
    bauteil_anlegen(&mut p, STUETZE, 1, rechteck(0.3, 0.24));
    let vorher = pruefen(&p.doc, &p.book, &[]).unwrap();
    p.book.tragwerk.stuetzen.get_mut(&1).unwrap().querschnitt = rechteck(0.32, 0.24);
    let nachher = pruefen(&p.doc, &p.book, &[]).unwrap();
    let breite = Stelle::am_kandidaten(STUETZE, Merkmal::Breite);
    assert_eq!(stellen(&vergleichen(&vorher, &nachher)), vec![breite]);
    let v = am(&p, STUETZE, Merkmal::Breite);
    assert_eq!(
        (v.stand, v.plan_mm, v.ziel_mm),
        (Stand::Widerspruch, Some(320.), Some(300.))
    );
}

/// Abnahme: Weder die Bestätigung noch der gemessene Durchmesser belegen den
/// verdeckten Verlauf.
#[test]
fn ueberdeckte_leitung_bleibt_in_der_pruefung_annahme() {
    let mut p = mit_kandidaten();
    p.book.kandidaten.eintraege.get_mut(&LEITUNG).unwrap().stand =
        Scanstand::Bestaetigt { teil: None };
    let v = am(&p, LEITUNG, Merkmal::Verlauf);
    assert_eq!(v.stand, Stand::Angenommen);
    assert!(v.grund.contains("ändert daran nichts"));
    assert_eq!(am(&p, LEITUNG, Merkmal::Einordnung).stand, Stand::Gestuetzt);
    assert_eq!(
        am(&p, LEITUNG, Merkmal::Durchmesser).stand,
        Stand::Gestuetzt
    );
}

/// AUF-15 kann neue Klassen, Formen und Zustände liefern. Hier entsteht dafür
/// genau eine offene Stelle, nie ein geprüftes Maß.
#[test]
fn unbekannte_klasse_bleibt_nicht_eingeordnet() {
    let lauf = |klasse: Value, stand: Value| {
        let form = json!({"form": "stufen", "breite": {"wert": 0.9, "unsicherheit": 0.01, "herkunft": "gemessen"}});
        let k = bauteilscan::aus_werten(&klasse, &json!(["dach"]), &form, &stand);
        let mut out = Vec::new();
        bauteilscan::am_kandidaten(&Book::default(), &k, &mut out).unwrap();
        out
    };
    for (klasse, text) in [
        (json!("wendeltreppe"), "wendeltreppe"),
        (json!({"heizkoerper": 11}), "ohne lesbare Angabe"),
        (json!(null), "ohne lesbare Angabe"),
    ] {
        for stand in [json!({"stand": "offen"}), json!({"stand": "bestaetigt"})] {
            let v = lauf(klasse.clone(), stand);
            assert_eq!(v.len(), 1, "{klasse}");
            assert_eq!(v[0].stelle.merkmal, Merkmal::Einordnung);
            assert_eq!(v[0].stand, Stand::Unklar);
            assert!(v[0].grund.contains(text), "{}", v[0].grund);
        }
    }
    let v = lauf(json!("treppe"), json!({"stand": "offen"}));
    assert_eq!(v[0].stand, Stand::Unklar);
    assert!(v[0].grund.contains("Treppe") && v[0].grund.contains("Dach"));
    // Bekannte Klasse mit unbekanntem Bearbeitungsstand.
    let v = lauf(json!("unterzug"), json!({"stand": "zurueckgestellt"}));
    assert_eq!(v[0].stand, Stand::Unklar);
}

#[test]
fn andere_form_und_geloeschtes_bauteil_bleiben_offen() {
    let mut p = mit_kandidaten();
    bauteil_anlegen(
        &mut p,
        STUETZE,
        1,
        Bauquerschnitt::Rund { durchmesser: 0.3 },
    );
    let v = am(&p, STUETZE, Merkmal::Breite);
    assert_eq!((v.stand, v.ziel_mm), (Stand::Widerspruch, None));
    assert!(v.schritt.contains("Querschnittsform"));
    p.book.tragwerk.stuetzen.clear();
    let v = am(&p, STUETZE, Merkmal::Einordnung);
    assert_eq!(v.stand, Stand::Unklar);
    assert!(v.grund.contains("kein zugehöriges Bauteil"));
}

/// Die Stütze unter einem Träger geht der gleichen Stütze ohne Last vor.
#[test]
fn auflager_bestimmt_die_reihenfolge_der_stuetzen() {
    let mut p = mit_kandidaten();
    let mut zweite = p.book.kandidaten.eintraege[&STUETZE].clone();
    zweite.id = 3;
    p.book.kandidaten.eintraege.insert(3, zweite);
    bauteil_anlegen(&mut p, STUETZE, 1, rechteck(0.3, 0.24));
    bauteil_anlegen(&mut p, 3, 2, rechteck(0.3, 0.24));
    let traeger = Traeger {
        id: 1,
        ebene: 0,
        a: Pt::new(2., 1.),
        b: Pt::new(6., 1.),
        querschnitt: rechteck(0.24, 0.35),
        unter_decke: 0.,
        stoff: "stahlbeton".into(),
        typ: crate::stuetze::STANDARD_TRAEGER.into(),
        von: None,
        bis: Some(2),
    };
    p.book.tragwerk.traeger.insert(1, traeger);
    let b = pruefen(&p.doc, &p.book, &[]).unwrap();
    let rang = |id: u32| {
        let s = Stelle::am_kandidaten(id, Merkmal::Tiefe);
        b.luecken.iter().find(|l| l.stelle == s).unwrap()
    };
    assert_eq!(rang(3).rang, 1);
    assert!(rang(3).kritisch && !rang(STUETZE).kritisch);
    assert_eq!(rang(3).entscheidungen[0].text, "Auflager von T-01 auf S-02");
}

/// Der Agent liest Scankandidaten mit. Messen kann auch er dort nicht.
#[test]
fn json_liest_kandidaten_und_nimmt_dort_keine_messung_an() {
    let mut p = mit_kandidaten();
    let stand = (p.doc.clone(), p.book.clone());
    let text = p.bestandspruefung_json(r#"{"befehl":"pruefen"}"#).unwrap();
    let b: Value = serde_json::from_str(&text).unwrap();
    let kandidaten = b["luecken"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|l| l["stelle"]["kandidat"].is_u64())
        .count();
    assert_eq!(kandidaten, 4);
    let mut k = serde_json::to_value(Befehl::Kontrollmessung(messung(
        WAND,
        Merkmal::Wandstaerke,
        300.,
        2.,
    )))
    .unwrap();
    k["kandidat"] = json!(STUETZE);
    assert!(p.bestandspruefung_json(&k.to_string()).is_err());
    for m in [Merkmal::Tiefe, Merkmal::Durchmesser, Merkmal::Verlauf] {
        let k = messung(WAND, m, 300., 2.);
        assert!(p.kontrollmessung_vorschau(&k).is_err(), "{m:?}");
    }
    assert_eq!((&p.doc, &p.book), (&stand.0, &stand.1));
}
