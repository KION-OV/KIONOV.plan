//! REG-03 · Versickerung. Boden, Anlage und Regenreihe sind frei gewählte
//! Prüfwerte. Bericht: Test/REG-03/Versickerung.md
use super::speicher::{angabe, block, meldet, rueck, wert, REIHE, ROHRE};
use super::*;
use crate::regenwasser::speicher::{auswerten, dateien, grundlage, verfahren, Anlage};
use crate::trinkwasser::block::{Block, Stufe};

const SICKER: Anlage = Anlage::Versickerung;
/// Boden und Grundwasser, für beide Bauarten gleich.
const BODEN: [(&str, f64); 8] = [
    ("kf", 5e-5),
    ("faktor", 0.5),
    ("kfmin", 1e-6),
    ("kfmax", 1e-3),
    ("sohle", -1.2),
    ("grundwasser", -2.5),
    ("abstand", 1.),
    ("zuschlag", 1.2),
];

fn anlage(art: &str, werte: &[(&str, f64)]) -> Block {
    let mut alle = BODEN.to_vec();
    alle.extend_from_slice(werte);
    let mut b = block(&alle, &REIHE, &ROHRE);
    b.wahl.insert("art".into(), art.into());
    b
}
pub(super) fn mulde() -> Block {
    anlage("mulde", &[("flaeche", 10.), ("einstau", 0.3)])
}
fn rigole() -> Block {
    let werte = [
        ("breite", 0.8),
        ("hoehe", 1.),
        ("koeffizient", 0.35),
        ("wand", 0.25),
    ];
    anlage("rigole", &werte)
}
fn haus(angaben: Block) -> Book {
    let mut b = l_haus();
    b.regenwasser.versickerung = angaben;
    b.regenwasser.pruefe().unwrap();
    b
}

/// Ein Hektar und 1000 m² Mulde bei 100 l/(s·ha): 110 l/s Regen, 50 l/s
/// versickern, 60 l/s bleiben über 600 s. Das sind 36 m³ oder 3,6 cm.
#[test]
fn mulde_von_hand() {
    let mut a = block(
        &[
            ("zusatz", 10_000.),
            ("kf", 1e-4),
            ("faktor", 0.5),
            ("zuschlag", 1.),
            ("flaeche", 1000.),
            ("entleerung", 0.1),
        ],
        &[(10., 100.), (20., 50.)],
        &[],
    );
    a.wahl.insert("art".into(), "mulde".into());
    let mut b = buch(vec![]);
    b.regenwasser.versickerung = a;
    let x = auswerten(&b, SICKER).unwrap();
    near(wert(&x, "sicker-boden.rate"), 5e-5, 1e-15);
    near(wert(&x, "sicker-dauer-000.volumen"), 36., 1e-9);
    near(wert(&x, "sicker-volumen.einstau"), 0.036, 1e-12);
    near(wert(&x, "sicker-entleerung.dauer"), 0.2, 1e-9);
    assert!(meldet(&x, Stufe::Warnung, "Entleerung dauert 0,2 h"));
}

/// Maßgebend ist hier eine längere Dauer als bei der Rückhaltung.
#[test]
fn mulde_mit_regenreihe() {
    let x = auswerten(&haus(mulde()), SICKER).unwrap();
    let soll = [1.07748, 1.454472, 1.656342, 1.911708, 1.955448, 1.3891392];
    for (i, v) in soll.into_iter().enumerate() {
        near(wert(&x, &format!("sicker-dauer-{i:03}.volumen")), v, 1e-9);
    }
    near(wert(&x, "sicker-volumen.volumen"), 1.955448, 1e-9);
    near(wert(&x, "sicker-volumen.einstau"), 0.1955448, 1e-9);
    near(wert(&x, "sicker-entleerung.dauer"), 2.17272, 1e-9);
    near(wert(&x, "sicker-grundwasser.abstand"), 1.3, 1e-9);
    assert!(x.meldungen.is_empty(), "{:?}", x.meldungen);

    let mut a = mulde();
    a.angaben.insert("einstau".into(), angabe(0.15));
    let x = auswerten(&haus(a), SICKER).unwrap();
    assert!(meldet(&x, Stufe::Warnung, "Einstauhöhe 0,20 m ist größer"));
}

#[test]
fn rigole_mit_regenreihe() {
    let x = auswerten(&haus(rigole()), SICKER).unwrap();
    let soll = [
        3.632087761,
        4.888833223,
        5.547895906,
        6.353249572,
        6.55244529,
        5.743258203,
    ];
    for (i, v) in soll.into_iter().enumerate() {
        near(wert(&x, &format!("sicker-dauer-{i:03}.laenge")), v, 1e-8);
    }
    near(wert(&x, "sicker-laenge.laenge"), 6.55244529, 1e-8);
    near(wert(&x, "sicker-laenge.volumen"), 1.834684681, 1e-8);
    near(wert(&x, "sicker-entleerung.dauer"), 2.393162393, 1e-8);
    assert!(x.meldungen.is_empty(), "{:?}", x.meldungen);

    let mut a = rigole();
    a.angaben.insert("laenge".into(), angabe(6.));
    let x = auswerten(&haus(a), SICKER).unwrap();
    assert!(meldet(&x, Stufe::Warnung, "Rigole mit 6,00 m ist zu kurz"));
}

/// Erster Fall der Abnahme: Der Boden ist bekannt, aber ungeeignet.
#[test]
fn ungeeignete_durchlaessigkeit_wird_gerechnet_und_gemeldet() {
    let mut a = mulde();
    a.angaben.insert("kf".into(), angabe(1e-7));
    let x = auswerten(&haus(a), SICKER).unwrap();
    assert!(meldet(
        &x,
        Stufe::Warnung,
        "zu wenig durchlässig. kf 1,0e-7"
    ));
    assert!(x.wert("sicker-volumen.volumen").is_some());
    let mut a = mulde();
    a.angaben.insert("kf".into(), angabe(5e-3));
    let x = auswerten(&haus(a), SICKER).unwrap();
    assert!(meldet(&x, Stufe::Warnung, "zu stark durchlässig"));
    // Genau auf der Grenze ist zulässig.
    let mut a = mulde();
    a.angaben.insert("kf".into(), angabe(1e-6));
    let x = auswerten(&haus(a), SICKER).unwrap();
    assert!(!meldet(&x, Stufe::Warnung, "durchlässig"));
}

/// Zweiter Fall der Abnahme: Kennwerte des Bodens fehlen.
#[test]
fn fehlende_bodenkennwerte_bleiben_offen() {
    let mut a = mulde();
    for k in ["kf", "faktor", "grundwasser"] {
        a.angaben.remove(k);
    }
    let x = auswerten(&haus(a), SICKER).unwrap();
    assert!(meldet(
        &x,
        Stufe::Offen,
        "Nicht eingetragen: Durchlässigkeitsbeiwert kf, Bemessungsfaktor für kf."
    ));
    assert!(meldet(
        &x,
        Stufe::Offen,
        "Nicht eingetragen: Höchster Grundwasserstand."
    ));
    for k in [
        "sicker-boden.rate",
        "sicker-volumen.volumen",
        "sicker-entleerung.dauer",
        "sicker-grundwasser.abstand",
    ] {
        assert_eq!(x.wert(k), None, "{k}");
    }
    // Die Fläche hängt nicht am Boden.
    near(wert(&x, "sicker-flaeche.wirksam"), 98.1, 1e-9);
}

#[test]
fn ohne_bauart_keine_bemessung() {
    let mut a = mulde();
    a.wahl.remove("art");
    let x = auswerten(&haus(a), SICKER).unwrap();
    assert!(meldet(&x, Stufe::Offen, "Art der Anlage ist nicht"));
    assert_eq!(x.wert("sicker-volumen.volumen"), None);
    assert!(x.wert("sicker-boden.rate").is_some());
    let mut falsch = l_haus().regenwasser;
    falsch.versickerung = anlage("schacht", &[]);
    assert!(falsch.pruefe().is_err());
}

#[test]
fn grundwasser_und_doppelte_zuordnung() {
    let mut b = haus(mulde());
    let a = &mut b.regenwasser.versickerung.angaben;
    a.insert("grundwasser".into(), angabe(-2.2));
    // Genau der Mindestabstand reicht.
    let x = auswerten(&b, SICKER).unwrap();
    assert!(!meldet(&x, Stufe::Warnung, "Abstand zum Grundwasser"));
    let a = &mut b.regenwasser.versickerung.angaben;
    a.insert("grundwasser".into(), angabe(-2.));
    let x = auswerten(&b, SICKER).unwrap();
    assert!(meldet(&x, Stufe::Warnung, "Abstand zum Grundwasser 0,80 m"));
    assert!(!meldet(&x, Stufe::Hinweis, "zugeordnet"));
    b.regenwasser.rueckhaltung = rueck();
    let x = auswerten(&b, SICKER).unwrap();
    assert!(meldet(
        &x,
        Stufe::Hinweis,
        "auch bei Rückhaltung zugeordnet"
    ));
}

/// Mulde ohne eigene Regenreihe. Sie nutzt die der Rückhaltung.
pub(super) fn geteilt() -> Block {
    let mut a = mulde();
    a.posten.clear();
    a.wahl.remove("ort");
    a.wahl.remove("haeufigkeit");
    a.wahl.insert("reihe".into(), "rueckhaltung".into());
    a
}
#[test]
fn regenreihe_der_rueckhaltung_gilt_fuer_beide() {
    let mut b = haus(geteilt());
    b.regenwasser.rueckhaltung = rueck();
    let x = auswerten(&b, SICKER).unwrap();
    // Dieselben Werte wie mit eigener Reihe, siehe `mulde_mit_regenreihe`.
    near(wert(&x, "sicker-volumen.volumen"), 1.955448, 1e-9);
    assert!(!meldet(&x, Stufe::Offen, ""), "{:?}", x.meldungen);
    assert!(!meldet(&x, Stufe::Hinweis, "ungenutzt"));

    // Eine Änderung bei der Rückhaltung trifft auch die Versickerung.
    let mut s = Rechenstand::default();
    s.uebernehme(grundlage(&b, SICKER).unwrap().0).unwrap();
    s.rechne(&verfahren()).unwrap();
    let mut neu = b.clone();
    let zeile = &mut neu.regenwasser.rueckhaltung.posten[4];
    zeile.werte.insert("spende".into(), 70.);
    let betroffen = s.uebernehme(grundlage(&neu, SICKER).unwrap().0).unwrap();
    assert!(betroffen.contains("sicker-dauer-004"));
    assert!(!betroffen.contains("sicker-dauer-000"));
    assert_eq!(s.wert("sicker-volumen.volumen"), None);

    let text = String::from_utf8(dateien(&b)[0].1.clone()).unwrap();
    assert!(text.contains("Regenreihe: wie bei der Rückhaltung"));
    assert_eq!(text.matches("Ort der Regenreihe: Musterort").count(), 2);

    // Eigene Zeilen bleiben erhalten, zählen aber nicht.
    b.regenwasser.versickerung.posten = block(&[], &[(10., 900.)], &[]).posten;
    let x = auswerten(&b, SICKER).unwrap();
    near(wert(&x, "sicker-volumen.volumen"), 1.955448, 1e-9);
    assert!(meldet(&x, Stufe::Hinweis, "bleiben ungenutzt"));
    // Ohne Rückhaltung fehlt die Reihe, es wird nichts angenommen.
    b.regenwasser.rueckhaltung = Block::default();
    let x = auswerten(&b, SICKER).unwrap();
    assert!(meldet(&x, Stufe::Offen, "Regenreihe fehlt"));
    assert_eq!(x.wert("sicker-volumen.volumen"), None);
    let wahl = &mut b.regenwasser.versickerung.wahl;
    wahl.insert("reihe".into(), "nachbar".into());
    assert!(b.regenwasser.pruefe().is_err());
}

/// Der Bericht gehört zum Projekt, nicht zu einem Leitungsnetz.
#[test]
fn bericht_auch_ohne_leitungsnetz() {
    let b = haus(mulde());
    let d = crate::kern::Doc::default();
    let files = b.network.delivery(&d, &b).unwrap();
    let namen: Vec<&str> = files.iter().map(|f| f.0.as_str()).collect();
    assert_eq!(namen, ["Regenwasser.txt"]);
    let leer = l_haus();
    assert!(leer.network.delivery(&d, &leer).unwrap().is_empty());
}

#[test]
fn neuer_kf_wert_macht_die_bemessung_veraltet() {
    let b = haus(mulde());
    let mut s = Rechenstand::default();
    s.uebernehme(grundlage(&b, SICKER).unwrap().0).unwrap();
    s.rechne(&verfahren()).unwrap();
    let mut neu = b.clone();
    let a = &mut neu.regenwasser.versickerung.angaben;
    a.insert("kf".into(), angabe(1e-4));
    let betroffen = s.uebernehme(grundlage(&neu, SICKER).unwrap().0).unwrap();
    for k in ["sicker-boden", "sicker-dauer-004", "sicker-entleerung"] {
        assert!(betroffen.contains(k), "{k}");
    }
    assert!(!betroffen.contains("sicker-flaeche"));
    assert!(!betroffen.contains("sicker-grundwasser"));
    assert_eq!(s.wert("sicker-volumen.volumen"), None);
}

#[test]
fn alte_projekte_vorgang_und_bericht() {
    let alt: Entwaesserung = serde_json::from_str(r#"{"revision":3}"#).unwrap();
    assert!(!serde_json::to_string(&alt)
        .unwrap()
        .contains("versickerung"));
    let v = Vorgang::Versickerung { angabe: rigole() };
    let json = serde_json::to_string(&v).unwrap();
    assert_eq!(Vorgang::aus_json(&json).unwrap(), v);
    let (neu, text) = v.anwenden(&l_haus()).unwrap();
    assert_eq!(text, "Angaben zur Versickerung eingetragen");
    let bericht = String::from_utf8(dateien(&neu)[0].1.clone()).unwrap();
    assert!(bericht.contains("Versickerung") && !bericht.contains("Rückhaltung\n"));
}
