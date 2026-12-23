//! Stützen, Unterzüge und Leitungen aus dem Scan mit gesetzten Maßen.
use super::*;
use crate::{
    bestandspruefung::{bauteilscan, befehl::Ablehnung},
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
fn am_scan(kandidat: u32, m: Merkmal, mm: f64, sigma: f64) -> Kontrollmessung {
    Kontrollmessung {
        kandidat: Some(kandidat),
        ..messung(0, m, mm, sigma)
    }
}
/// Unabhängig vom Programm in ganzen Mikrometern gerechnet.
fn passt_zusammen(soll: f64, spiel: f64, mm: f64, sigma: f64) -> bool {
    let um = |v: f64| (v * 1000.).round() as i64;
    (um(soll) - um(mm)).abs() <= um(spiel) + um(sigma)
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

/// Referenz von Hand: Ohne Bauteil zählen beide Unsicherheiten, 300 ± 3 gegen
/// 305 ± 2 mm passt gerade noch. Das Maß im Modell ist genau festgelegt, dort
/// endet der Bereich bei 302 mm.
#[test]
fn grenzfall_am_scankandidaten_mit_gegenrechnung() {
    for im_modell in [false, true] {
        let spiel = if im_modell { 0. } else { 3. };
        for mm in [294.9, 295., 297.9, 298., 300., 302., 302.1, 305., 305.1] {
            let mut p = mit_kandidaten();
            if im_modell {
                bauteil_anlegen(&mut p, STUETZE, 1, rechteck(0.3, 0.24));
            }
            messen(&mut p, am_scan(STUETZE, Merkmal::Breite, mm, 2.));
            let v = am(&p, STUETZE, Merkmal::Breite);
            let soll = if passt_zusammen(300., spiel, mm, 2.) {
                Stand::Belegt
            } else {
                Stand::Widerspruch
            };
            assert_eq!(v.stand, soll, "{mm} im Modell {im_modell}");
        }
    }
    assert!(passt_zusammen(300., 3., 305., 2.) && !passt_zusammen(300., 0., 302.1, 2.));
}

/// Die Messung an der Tiefe ändert nur die Tiefe. Erst Korrektur und neue
/// Kontrolle führen zu „Belegt“.
#[test]
fn kontrollmessung_am_kandidaten_aendert_nur_dieses_mass() {
    let mut p = mit_kandidaten();
    bauteil_anlegen(&mut p, STUETZE, 1, rechteck(0.3, 0.24));
    let stand = (p.doc.clone(), p.book.clone());
    let vorher = pruefen(&p.doc, &p.book, &[]).unwrap();
    let tiefe = Stelle::am_kandidaten(STUETZE, Merkmal::Tiefe);
    let v = messen(&mut p, am_scan(STUETZE, Merkmal::Tiefe, 260., 2.));
    let nachher = pruefen(&p.doc, &p.book, &[]).unwrap();
    assert_eq!(stellen(&v.aenderungen), vec![tiefe.clone()]);
    assert_eq!(stellen(&vergleichen(&vorher, &nachher)), vec![tiefe]);
    let t = am(&p, STUETZE, Merkmal::Tiefe);
    assert_eq!(
        (t.stand, t.plan_mm, t.ziel_mm),
        (Stand::Widerspruch, Some(240.), Some(260.))
    );
    assert_eq!(p.book.tragwerk, stand.1.tragwerk);

    let s = p.book.tragwerk.stuetzen.get_mut(&1).unwrap();
    s.querschnitt = rechteck(0.3, 0.26);
    assert_eq!(am(&p, STUETZE, Merkmal::Tiefe).stand, Stand::Gestuetzt);
    messen(&mut p, am_scan(STUETZE, Merkmal::Tiefe, 261., 2.));
    assert_eq!(am(&p, STUETZE, Merkmal::Tiefe).stand, Stand::Belegt);

    let mut q = mit_kandidaten();
    q.book = stand.1.clone();
    messen(&mut q, am_scan(STUETZE, Merkmal::Tiefe, 260., 2.));
    q.history(false);
    assert_eq!((&q.doc, &q.book), (&stand.0, &stand.1));
}

/// Abnahme: Weder Bestätigung noch Messung am sichtbaren Teil belegen den
/// verdeckten Verlauf.
#[test]
fn ueberdeckte_leitung_bleibt_in_der_pruefung_annahme() {
    let mut p = mit_kandidaten();
    p.book.kandidaten.eintraege.get_mut(&LEITUNG).unwrap().stand =
        Scanstand::Bestaetigt { teil: None };
    let vorher = am(&p, LEITUNG, Merkmal::Verlauf);
    assert_eq!(vorher.stand, Stand::Angenommen);
    assert!(vorher.grund.contains("ändert daran nichts"));
    assert_eq!(am(&p, LEITUNG, Merkmal::Einordnung).stand, Stand::Gestuetzt);

    messen(&mut p, am_scan(LEITUNG, Merkmal::Durchmesser, 28., 0.5));
    assert_eq!(am(&p, LEITUNG, Merkmal::Durchmesser).stand, Stand::Belegt);
    assert_eq!(am(&p, LEITUNG, Merkmal::Verlauf), vorher);
    for m in [Merkmal::Verlauf, Merkmal::Einordnung, Merkmal::Tiefe] {
        let k = am_scan(LEITUNG, m, 1100., 2.);
        assert!(p.kontrollmessung_vorschau(&k).is_err(), "{m:?}");
    }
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
        (json!("treppe"), "treppe"),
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

/// Verwerfen über JSON, Speicherform und unzulässige Aufträge.
#[test]
fn messung_verwerfen_json_und_speicherform() {
    let mut p = mit_kandidaten();
    let mut v = serde_json::to_value(Befehl::Kontrollmessung(am_scan(
        STUETZE,
        Merkmal::Breite,
        320.,
        2.,
    )))
    .unwrap();
    let lauf = |p: &mut Plan, v: &Value| -> Value {
        serde_json::from_str(&p.bestandspruefung_json(&v.to_string()).unwrap()).unwrap()
    };
    v["marke"] = lauf(&mut p, &v)["marke"].clone();
    assert!(p.book.kontrollen.is_empty());
    lauf(&mut p, &v);
    assert_eq!(am(&p, STUETZE, Merkmal::Breite).stand, Stand::Widerspruch);

    let mut weg = json!({"befehl": "messung_verwerfen", "messung": 1, "grund": "Putz mitgemessen"});
    weg["marke"] = lauf(&mut p, &weg)["marke"].clone();
    assert_eq!(p.book.kontrollen.eintraege[0].verworfen, None);
    lauf(&mut p, &weg);
    assert_eq!(am(&p, STUETZE, Merkmal::Breite).stand, Stand::Gestuetzt);
    assert_eq!(p.book.kontrollen.eintraege.len(), 1);

    let text = serde_json::to_string(&p.book).unwrap();
    let gelesen: Book = serde_json::from_str(&text).unwrap();
    assert_eq!(gelesen.kontrollen, p.book.kontrollen);
    gelesen.kontrollen.pruefe().unwrap();
    // Alte Projekte haben das Feld nicht.
    let alt = serde_json::to_string(&Book::default()).unwrap();
    assert!(!alt.contains("kontrollen"));

    let stand = p.book.clone();
    let beide = Kontrollmessung {
        bauteil: WAND,
        ..am_scan(STUETZE, Merkmal::Breite, 300., 2.)
    };
    for k in [
        beide,
        am_scan(99, Merkmal::Breite, 300., 2.),
        am_scan(STUETZE, Merkmal::Breite, 300., 0.),
        am_scan(STUETZE, Merkmal::Breite, f64::NAN, 2.),
        am_scan(STUETZE, Merkmal::Durchmesser, 300., 2.),
    ] {
        assert!(p.kontrollmessung_vorschau(&k).is_err(), "{k:?}");
    }
    for (nummer, grund) in [(1, "noch einmal"), (7, "fehlt"), (1, " ")] {
        let a = Ablehnung {
            messung: nummer,
            grund: grund.into(),
            marke: None,
        };
        assert!(p.messung_verwerfen_vorschau(&a).is_err());
    }
    assert_eq!(p.book, stand);
}
