//! REG-02 · Rückhaltung. Regenreihe, Drosselabfluss und Zuschlag sind frei
//! gewählte Prüfwerte ohne Ortsbezug. Bericht: Test/REG-02/Rueckhaltung.md
use super::*;
use crate::regenwasser::speicher::{auswerten, dateien, grundlage, verfahren, Anlage, Bilanz};
use crate::trinkwasser::block::{Block, Posten, Stufe};
use crate::trinkwasser::{Angabe, Quelle};

const RUECK: Anlage = Anlage::Rueckhaltung;

fn quelle() -> Quelle {
    Quelle {
        titel: "Synthetischer Prüfwert".into(),
        stand: "REG-02".into(),
        fundstelle: String::new(),
    }
}
pub(super) fn angabe(wert: f64) -> Angabe {
    Angabe {
        wert,
        quelle: quelle(),
    }
}
/// Block mit Kennwerten, Regenreihe und zugeordneten Fallrohren.
pub(super) fn block(werte: &[(&str, f64)], reihe: &[(f64, f64)], rohre: &[&str]) -> Block {
    let mut b = Block::default();
    for (k, v) in werte {
        b.angaben.insert(k.to_string(), angabe(*v));
    }
    for (dauer, spende) in reihe {
        b.posten.push(Posten {
            name: format!("D {dauer}"),
            werte: BTreeMap::from([
                ("dauer".to_string(), *dauer),
                ("spende".to_string(), *spende),
            ]),
            quelle: quelle(),
        });
    }
    for r in rohre {
        b.bezug.insert(r.to_string());
    }
    b.wahl.insert("ort".into(), "Musterort".into());
    b.wahl.insert("haeufigkeit".into(), "Prüfreihe".into());
    b
}
pub(super) const REIHE: [(f64, f64); 6] = [
    (5., 300.),
    (10., 210.),
    (15., 165.),
    (30., 105.),
    (60., 65.),
    (120., 38.),
];
pub(super) const ROHRE: [&str; 4] = ["rohr-sw", "rohr-so", "rohr-nw", "rohr-no"];
/// L-Haus mit 98,1 m² abflusswirksamer Dachfläche an einem Speicher.
pub(super) fn rueck() -> Block {
    block(&[("drossel", 1.), ("zuschlag", 1.2)], &REIHE, &ROHRE)
}
fn haus(angaben: Block) -> Book {
    let mut b = l_haus();
    b.regenwasser.rueckhaltung = angaben;
    b.regenwasser.pruefe().unwrap();
    b
}
/// Ein Hektar ohne Dach: 100 l/(s·ha) ergeben 100 l/s.
fn hektar(werte: &[(&str, f64)], reihe: &[(f64, f64)]) -> Book {
    let mut alle = vec![("zusatz", 10_000.)];
    alle.extend_from_slice(werte);
    let mut b = buch(vec![]);
    b.regenwasser.rueckhaltung = block(&alle, reihe, &[]);
    b.regenwasser.pruefe().unwrap();
    b
}
pub(super) fn wert(x: &Bilanz, bezug: &str) -> f64 {
    match x.wert(bezug) {
        Some(v) => v,
        None => panic!("{bezug} fehlt: {:?}", x.meldungen),
    }
}
pub(super) fn meldet(x: &Bilanz, stufe: Stufe, text: &str) -> bool {
    x.meldungen
        .iter()
        .any(|m| m.stufe == stufe && m.text.contains(text))
}

/// 60 l/s Überschuss über 600 s sind 36 m³, mit Zuschlag 43,2 m³.
#[test]
fn volumen_und_entleerung_von_hand() {
    let b = hektar(
        &[("drossel", 40.), ("zuschlag", 1.2), ("entleerung", 0.25)],
        &[(10., 100.), (20., 50.)],
    );
    let x = auswerten(&b, RUECK).unwrap();
    near(wert(&x, "rueck-dauer-000.erforderlich"), 43.2, 1e-9);
    near(wert(&x, "rueck-dauer-001.erforderlich"), 14.4, 1e-9);
    near(wert(&x, "rueck-volumen.volumen"), 43.2, 1e-9);
    near(wert(&x, "rueck-entleerung.dauer"), 0.3, 1e-9);
    assert!(meldet(&x, Stufe::Warnung, "Entleerung dauert 0,3 h"));
}

/// Die kürzeste Dauer hat die größte Spende, maßgebend sind aber 10 min.
/// Gegenrechnung außerhalb des Programms, siehe Bericht.
#[test]
fn massgebende_dauer_aus_der_regenreihe() {
    let x = auswerten(&haus(rueck()), RUECK).unwrap();
    near(wert(&x, "rueck-flaeche.wirksam"), 98.1, 1e-9);
    for (i, soll) in [0.69948, 0.763272, 0.668142, 0.064908, 0., 0.]
        .into_iter()
        .enumerate()
    {
        near(
            wert(&x, &format!("rueck-dauer-{i:03}.erforderlich")),
            soll,
            1e-9,
        );
    }
    near(wert(&x, "rueck-volumen.volumen"), 0.763272, 1e-9);
    near(wert(&x, "rueck-entleerung.dauer"), 0.21202, 1e-9);
    assert!(x.meldungen.is_empty(), "{:?}", x.meldungen);
    // Die Reihenfolge der Zeilen ist gleichgültig.
    let mut um = rueck();
    um.posten.reverse();
    let y = auswerten(&haus(um), RUECK).unwrap();
    near(wert(&y, "rueck-volumen.volumen"), 0.763272, 1e-9);
}

#[test]
fn bilanz_ueber_speicher_und_ueberlauf_geht_auf() {
    let mut a = rueck();
    a.angaben.insert("speicher".into(), angabe(0.5));
    let x = auswerten(&haus(a), RUECK).unwrap();
    for i in 0..REIHE.len() {
        let v = |k: &str| wert(&x, &format!("rueck-bilanz-{i:03}.{k}"));
        let summe = v("ablauf") + v("speicher") + v("ueberlauf");
        near(v("zulauf"), summe, 1e-9);
        assert!(v("speicher") <= 0.5 && v("ueberlauf") >= 0.);
    }
    let v = |k: &str| wert(&x, &format!("rueck-bilanz-001.{k}"));
    near(v("zulauf"), 1.23606, 1e-9);
    near(v("ablauf"), 0.6, 1e-9);
    near(v("speicher"), 0.5, 1e-9);
    near(v("ueberlauf"), 0.13606, 1e-9);
    // Ab 60 min reicht der Drosselabfluss allein.
    near(wert(&x, "rueck-bilanz-004.speicher"), 0., 1e-12);
    assert!(meldet(
        &x,
        Stufe::Warnung,
        "Speicher mit 0,50 m³ ist zu klein"
    ));
}

#[test]
fn drosselabfluss_gleich_zulauf_braucht_keinen_speicher() {
    let werte = [("drossel", 100.), ("zuschlag", 1.), ("speicher", 0.)];
    let x = auswerten(&hektar(&werte, &[(10., 100.)]), RUECK).unwrap();
    near(wert(&x, "rueck-volumen.volumen"), 0., 1e-12);
    near(wert(&x, "rueck-bilanz-000.ueberlauf"), 0., 1e-12);
    assert!(x.meldungen.is_empty(), "{:?}", x.meldungen);
    // Ein Speicher genau so groß wie nötig läuft nicht über.
    let werte = [("drossel", 40.), ("zuschlag", 1.), ("speicher", 36.)];
    let x = auswerten(&hektar(&werte, &[(10., 100.), (20., 50.)]), RUECK).unwrap();
    near(wert(&x, "rueck-bilanz-000.speicher"), 36., 1e-9);
    near(wert(&x, "rueck-bilanz-000.ueberlauf"), 0., 1e-9);
    assert!(!meldet(&x, Stufe::Warnung, "zu klein"));
}

#[test]
fn regenreihe_wird_auf_luecken_geprueft() {
    let werte = [("drossel", 10.), ("zuschlag", 1.)];
    let x = auswerten(&hektar(&werte, &[(10., 100.), (60., 80.)]), RUECK).unwrap();
    assert!(meldet(
        &x,
        Stufe::Warnung,
        "längsten eingetragenen Regendauer von 60 min"
    ));
    let x = auswerten(&hektar(&werte, &[(10., 50.), (60., 80.)]), RUECK).unwrap();
    assert!(meldet(
        &x,
        Stufe::Warnung,
        "für 60 min ist größer als für 10 min"
    ));
    let x = auswerten(&hektar(&werte, &[(10., 50.), (10., 80.)]), RUECK).unwrap();
    assert!(meldet(&x, Stufe::Offen, "10 min steht mehrfach"));
    assert_eq!(x.wert("rueck-volumen.volumen"), None);
}

#[test]
fn fehlende_angaben_bleiben_offen() {
    for (key, text) in [
        ("drossel", "Drosselabfluss fehlt"),
        ("zuschlag", "Zuschlagsfaktor fehlt"),
    ] {
        let mut a = rueck();
        a.angaben.remove(key);
        let x = auswerten(&haus(a), RUECK).unwrap();
        assert!(meldet(&x, Stufe::Offen, text), "{:?}", x.meldungen);
        assert_eq!(x.wert("rueck-volumen.volumen"), None);
    }
    let mut a = rueck();
    a.posten.clear();
    a.wahl.clear();
    let x = auswerten(&haus(a), RUECK).unwrap();
    assert!(meldet(&x, Stufe::Offen, "Regenreihe fehlt"));
    assert!(meldet(&x, Stufe::Offen, "Ort der Regenreihe ist nicht"));
    let mut a = rueck();
    a.bezug.clear();
    let x = auswerten(&haus(a), RUECK).unwrap();
    assert!(meldet(&x, Stufe::Offen, "Keine Fläche angeschlossen"));
    // Ohne Drosselabfluss gibt es ein Volumen, aber keine Entleerung.
    let mut a = rueck();
    a.angaben.insert("drossel".into(), angabe(0.));
    let x = auswerten(&haus(a), RUECK).unwrap();
    assert!(x.wert("rueck-volumen.volumen").is_some());
    assert!(meldet(&x, Stufe::Offen, "entleert sich der Speicher nicht"));
    // Der fehlende Beiwert steht mit dem Fallrohr da.
    let mut b = haus(rueck());
    b.regenwasser.beiwerte.clear();
    let x = auswerten(&b, RUECK).unwrap();
    assert!(meldet(
        &x,
        Stufe::Offen,
        "Fallrohr rohr-sw · Der Abflussbeiwert"
    ));
}

#[test]
fn unklare_zuordnung_rechnet_nicht_mit_zu_kleiner_flaeche() {
    let mut b = haus(rueck());
    b.regenwasser.fallrohre.retain(|f| f.id != "rohr-no");
    let x = auswerten(&b, RUECK).unwrap();
    assert!(meldet(&x, Stufe::Offen, "Fallrohr fehlt inzwischen"));
    assert_eq!(x.wert("rueck-flaeche.wirksam"), None);
    // Wasser auf ein tieferes Dach zählt erst am letzten Rohr.
    let mut b = haus(rueck());
    b.regenwasser.fallrohre[0].ziel = Some(Ziel::Dach {
        dach: "dach-l".into(),
        ort: pt(4., 0.5),
    });
    let x = auswerten(&b, RUECK).unwrap();
    assert!(meldet(&x, Stufe::Offen, "sonst zählt die Fläche doppelt"));
    assert_eq!(x.wert("rueck-volumen.volumen"), None);
}

#[test]
fn geaenderter_beiwert_macht_das_volumen_veraltet() {
    let b = haus(rueck());
    let mut s = Rechenstand::default();
    s.uebernehme(grundlage(&b, RUECK).unwrap().0).unwrap();
    s.rechne(&verfahren()).unwrap();
    let alt = s.wert("rueck-volumen.volumen").unwrap();
    let mut neu = b.clone();
    neu.regenwasser.beiwerte.get_mut("dach-l").unwrap().wert = 1.;
    let betroffen = s.uebernehme(grundlage(&neu, RUECK).unwrap().0).unwrap();
    for k in ["rueck-flaeche", "rueck-dauer-000", "rueck-volumen"] {
        assert!(betroffen.contains(k), "{k}");
    }
    assert_eq!(s.wert("rueck-volumen.volumen"), None);
    s.rechne(&verfahren()).unwrap();
    assert!(s.wert("rueck-volumen.volumen").unwrap() > alt);
}

#[test]
fn alte_projekte_und_vorgang() {
    let alt: Entwaesserung = serde_json::from_str(r#"{"revision":3}"#).unwrap();
    assert!(alt.rueckhaltung.is_empty());
    let text = serde_json::to_string(&alt).unwrap();
    assert!(!text.contains("rueckhaltung"));
    assert!(dateien(&l_haus()).is_empty());

    let v = Vorgang::Rueckhaltung { angabe: rueck() };
    let json = serde_json::to_string(&v).unwrap();
    assert_eq!(Vorgang::aus_json(&json).unwrap(), v);
    let b = l_haus();
    let (neu, meldung) = v.anwenden(&b).unwrap();
    assert_eq!(meldung, "Angaben zur Rückhaltung eingetragen");
    assert_eq!(neu.regenwasser.revision, b.regenwasser.revision + 1);
    assert!(v.anwenden(&neu).is_err(), "Unverändert ist kein Schritt");
    let (_, bericht) = &dateien(&neu)[0];
    let bericht = String::from_utf8(bericht.clone()).unwrap();
    assert!(bericht.contains("Musterort") && bericht.contains("Synthetischer Prüfwert"));
    let leer = Vorgang::Rueckhaltung {
        angabe: Block::default(),
    };
    let (weg, _) = leer.anwenden(&neu).unwrap();
    assert!(weg.regenwasser.rueckhaltung.is_empty());
    // Ein Wert ohne Quelle kommt nicht ins Projekt.
    let mut ohne = rueck();
    ohne.angaben
        .get_mut("drossel")
        .unwrap()
        .quelle
        .titel
        .clear();
    assert!(Vorgang::Rueckhaltung { angabe: ohne }.anwenden(&b).is_err());
}
