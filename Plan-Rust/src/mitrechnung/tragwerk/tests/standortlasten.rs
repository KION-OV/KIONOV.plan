//! LIVE-06 · Schnee und Wind am Standort. Nur erfundene Orte und Quellen.
//! Sollwerte: Plan-Rust/Test/LIVE-06/Handrechnung.md, vor dem ersten Lauf
//! festgelegt.
use super::{
    standort::{aufloesen, zusatz, Auftrag, Eigen, Klima},
    *,
};
use crate::{
    grundstueck::{Bezug, Grundstueck, Lage},
    mitrechnung::Fach,
    vermessung::{Placement, System},
};
use std::time::{Duration, Instant};
use tragwerk::ueberschlag::standort::Windansatz;

const TAL: [f64; 3] = [600_000., 5_300_000., 300.];
const BERG: [f64; 3] = [690_000., 5_180_000., 1200.];

fn vermessen(p: &mut Plan, grid: [f64; 3]) {
    let mut b = p.book.clone();
    b.coordinates = Some(System {
        crs: "EPSG:25832".into(),
        height: "Testhöhe".into(),
        evidence: "Erfundene Messung".into(),
        placement: Placement { grid, ..Default::default() },
        ..Default::default()
    });
    p.try_commit_all(p.doc.clone(), b, false).unwrap();
}
fn zone(land: &str, schnee: &str, wind: &str) -> Auftrag {
    Auftrag::Festlegen {
        land: land.into(),
        schneezone: schnee.into(),
        windzone: wind.into(),
        gelaende: String::new(),
        schnee: None,
        wind: None,
    }
}
fn eigen(schnee: f64, quelle: &str) -> Auftrag {
    Auftrag::Festlegen {
        land: "AT".into(),
        schneezone: String::new(),
        windzone: String::new(),
        gelaende: String::new(),
        schnee: Some(Eigen { wert: schnee, quelle: quelle.into() }),
        wind: None,
    }
}
fn klima(p: &Plan) -> Klima {
    aufloesen(&p.doc, &p.book, &Projektlasten::default())
}
fn umbau() -> Box<Plan> {
    crate::referenzgebaeude::bauen(&crate::referenzumbau::GEBAEUDE).unwrap()
}
/// Durchbiegung der Sparren und Schnee am Boden im Referenzumbau.
fn sparren(p: &Plan) -> (f64, f64) {
    let r = ergebnis(&modell(p), &Speicher::default());
    let dach = r.daecher.iter().find(|d| d.regel.is_some()).unwrap();
    (dach.regel.as_ref().unwrap().durchbiegung, klima(p).boden.unwrap())
}

/// Dasselbe Dach an zwei Orten. Beide Male gibt es nur Schnee, weil keine
/// Windzone gewählt ist.
#[test]
fn gleiches_dach_an_zwei_orten_gegen_handrechnung() {
    let mut p = umbau();
    vermessen(&mut p, TAL);
    p.standortlasten_aendern(&zone("DE", "2", "")).unwrap();
    let (eta, s) = sparren(&p);
    nah(s, 0.890, 1e-3);
    nah(eta, 2.56, 0.08);
    assert!(klima(&p).belegt && !klima(&p).hoch);

    vermessen(&mut p, BERG);
    p.standortlasten_aendern(&zone("IT", "I-A", "")).unwrap();
    let (eta, s) = sparren(&p);
    nah(s, 5.167, 1e-3);
    nah(eta, 3.57, 0.11);
    assert!(klima(&p).belegt && klima(&p).hoch);
    let s = rechnen(&p);
    nah(wert(&s, "Schneelast am Boden, belegt"), 5.167, 1e-3);
    assert_eq!(zusatz(&s), Some("Schnee belegt"));
    assert_eq!(s.werte[0].name, "Auslastung");
    assert!(s.annahmen.iter().any(|a| a.contains("Alpin") && a.contains("aus der Vermessung")), "{:?}", s.annahmen);
    assert!(s.offen.iter().any(|o| o.contains("Italien")), "{:?}", s.offen);
    // Mit der Zone kennt auch die flache Dachdecke ihren Schnee.
    nah(klima(&p).flachdach.unwrap().0, 0.8 * 5.1667, 1e-3);
}

/// Der ganze Weg vom Schritt bis zur Anzeige in der Leiste.
#[test]
fn versetztes_grundstueck_aendert_die_anzeige() {
    let mut p = umbau();
    vermessen(&mut p, TAL);
    p.standortlasten_aendern(&zone("DE", "2", "2")).unwrap();
    p.kennzahlen_abwarten(Duration::from_secs(120));
    let stand = |p: &Plan| p.mitrechnung.dienst.ergebnis(Fach::Tragwerk).unwrap().stand.clone();
    let vorher = stand(&p);
    nah(wert(&vorher, "Schneelast am Boden, belegt"), 0.890, 1e-3);

    let beginn = Instant::now();
    vermessen(&mut p, [TAL[0] + 5000., TAL[1], 700.]);
    p.kennzahlen_abwarten(Duration::from_secs(120));
    let dauer = beginn.elapsed();
    let nachher = stand(&p);
    // 0,25 + 1,91 · ((700 + 140) / 760)²
    nah(wert(&nachher, "Schneelast am Boden, angenommen"), 2.583, 1e-3);
    assert_eq!(zusatz(&nachher), Some("Schnee angenommen"));
    assert!(nachher.offen.iter().any(|o| o.contains("anderen Ort")), "{:?}", nachher.offen);
    // Die Vorgabe gilt für das ausgelieferte Programm.
    if !cfg!(debug_assertions) {
        assert!(dauer < Duration::from_secs(2), "{dauer:?}");
    }

    // Dieselbe Wahl noch einmal bestätigt sie für den neuen Ort.
    p.standortlasten_aendern(&zone("DE", "2", "2")).unwrap();
    assert!(klima(&p).belegt && klima(&p).offen.is_empty(), "{:?}", klima(&p));
}

#[test]
fn lage_des_grundstuecks_zaehlt_ohne_vermessung() {
    let mut p = haus(false);
    let setzen = |p: &mut Plan, x: f64| {
        let mut g = Grundstueck::neu(Bezug::Utm32).unwrap();
        g.lage = Some(Lage { ursprung: [x, 5_180_000.], drehung: 0. });
        p.book.site.grundstueck = Some(Box::new(g));
    };
    setzen(&mut p, 680_000.);
    p.standortlasten_aendern(&zone("IT", "I-A", "")).unwrap();
    // Ohne Meereshöhe bleibt die Last angenommen und die Höhe offen.
    let k = klima(&p);
    assert!(!k.belegt && k.offen.iter().any(|o| o.contains("Meereshöhe fehlt")), "{k:?}");
    setzen(&mut p, 680_500.);
    assert!(klima(&p).offen.iter().all(|o| !o.contains("anderen Ort")));
    setzen(&mut p, 682_000.);
    assert!(klima(&p).offen.iter().any(|o| o.contains("anderen Ort")));
}

#[test]
fn belegter_wert_geht_vor() {
    let mut p = haus(false);
    // Ohne jede Angabe bleibt es beim bisherigen Startwert.
    let k = klima(&p);
    assert_eq!((k.boden, k.belegt, k.flachdach.is_none(), k.wind.is_none()), (Some(0.85), false, true, true));
    assert!(!k.offen_dach.is_empty());

    p.standortlasten_aendern(&eigen(2.4, "Auskunft der Gemeinde")).unwrap();
    let k = klima(&p);
    assert_eq!((k.boden, k.belegt), (Some(2.4), true));
    nah(k.dach, 1.92, 1e-9);
    assert!(k.schneetext.contains("Auskunft der Gemeinde") && k.offen_dach.is_empty());

    let stand = Projektlasten {
        schnee: Some((1.1, "Prüfbeleg".into())),
        wind: Some((Windansatz::Wert(0.9), "Windbeleg".into())),
        ..Default::default()
    };
    let k = aufloesen(&p.doc, &p.book, &stand);
    assert_eq!((k.boden, k.dach, k.belegt), (None, 1.1, true));
    assert_eq!((k.wind, k.wind_belegt), (Some(Windansatz::Wert(0.9)), true));
    assert!(k.schneetext.contains("Prüfbeleg"));
}

#[test]
fn provinz_nennt_die_zone_und_nie_die_koordinate() {
    let mut p = haus(false);
    vermessen(&mut p, BERG);
    // Die Lage allein ergibt keine Zone.
    let k = klima(&p);
    assert!(!k.belegt && k.flachdach.is_none() && k.wind.is_none());
    let g = &mut p.book.regelwerk.bezug.gebiet;
    (g.land, g.region) = ("Italien".into(), "Südtirol".into());
    let k = klima(&p);
    nah(k.boden.unwrap(), 5.167, 1e-3);
    assert!(k.belegt && k.schneetext.contains("Provinz"), "{k:?}");
    // Die Umgebung fehlt noch, deshalb gilt der Wind als angenommen.
    nah(k.wind.unwrap().druck(5.).unwrap(), 0.7446, 1e-3);
    assert!(!k.wind_belegt && k.windtext.unwrap().contains("offenes Feld"));
    // In Italien ohne Provinz gilt die ungünstigste Zone, nicht Zone 2.
    p.book.regelwerk.bezug.gebiet.region.clear();
    let k = klima(&p);
    assert!(!k.belegt && k.boden.unwrap() > 6.);
}

#[test]
fn widersprueche_bleiben_sichtbar() {
    let mut p = haus(false);
    vermessen(&mut p, TAL);
    p.standortlasten_aendern(&zone("DE", "2", "2")).unwrap();
    p.book.regelwerk.bezug.gebiet.land = "Italien".into();
    let k = klima(&p);
    assert!(!k.belegt && !k.wind_belegt);
    assert!(k.offen.iter().any(|o| o.contains("Deutschland") && o.contains("Italien")), "{:?}", k.offen);
    // Über den Grenzen der Zonen bleibt der Wert angenommen.
    p.book.regelwerk.bezug.gebiet.land.clear();
    vermessen(&mut p, [TAL[0], TAL[1], 1700.]);
    let k = klima(&p);
    assert!(!k.belegt && k.wind.is_none());
    assert_eq!(k.offen.iter().filter(|o| o.contains("1500") || o.contains("1100")).count(), 2, "{:?}", k.offen);
}

#[test]
fn wind_hebt_die_sparren_und_steht_beim_ergebnis() {
    let mut p = umbau();
    vermessen(&mut p, TAL);
    let ohne = rechnen(&p);
    assert!(ohne.offen.iter().any(|o| o.contains("fehlt die Windzone")), "{:?}", ohne.offen);
    p.standortlasten_aendern(&zone("DE", "2", "2")).unwrap();
    let r = ergebnis(&modell(&p), &Speicher::default());
    let s = rechnen(&p);
    let dach = r.daecher.iter().find(|d| d.regel.is_some()).unwrap();
    match (&dach.wind, &dach.wind_offen) {
        (Some(w), None) => {
            nah(w.druck, if w.hoehe <= 10. { 0.65 } else { 0.80 }, 1e-9);
            assert!(s.werte.iter().any(|k| k.name.ends_with("Winddruck")));
            assert!(s.offen.iter().any(|o| o.contains("nur auf die Sparren")));
        }
        (None, Some(grund)) => assert!(s.offen.iter().any(|o| o.contains(grund.as_str()))),
        x => panic!("{x:?}"),
    }
}

#[test]
fn ein_schritt_im_verlauf_und_alte_dateien() {
    let mut p = haus(false);
    let vorher = serde_json::to_value(&p.book).unwrap();
    // Ohne Wahl steht nichts in der Datei, ältere Dateien bleiben lesbar.
    assert!(vorher.get("standortlasten").is_none());
    let alt: Book = serde_json::from_value(vorher).unwrap();
    assert!(alt.standortlasten.is_empty());

    p.standortlasten_aendern(&zone("DE", "3", "1")).unwrap();
    let gewaehlt = p.book.standortlasten.clone();
    let datei: Book = serde_json::from_value(serde_json::to_value(&p.book).unwrap()).unwrap();
    assert_eq!(datei.standortlasten, gewaehlt);
    assert!(p.standortlasten_aendern(&zone("DE", "3", "1")).is_err());
    p.history(false);
    assert!(p.book.standortlasten.is_empty());
    p.history(true);
    assert_eq!(p.book.standortlasten, gewaehlt);
    p.standortlasten_aendern(&Auftrag::Loeschen).unwrap();
    assert!(p.book.standortlasten.is_empty());
}

#[test]
fn ungueltige_angaben_aendern_nichts() {
    let mut p = haus(false);
    for a in [
        zone("", "2", ""),
        zone("DE", "", ""),
        zone("DE", "I-A", ""),
        zone("AT", "2", ""),
        zone("Deutschland", "2", ""),
        eigen(0., "Quelle"),
        eigen(-1., "Quelle"),
        eigen(f64::NAN, "Quelle"),
        eigen(1., "  "),
    ] {
        assert!(p.standortlasten_aendern(&a).is_err(), "{a:?}");
        assert!(p.book.standortlasten.is_empty());
    }
}

#[test]
fn agent_schlaegt_vor_und_der_mensch_uebernimmt() {
    use crate::agent::fachauftraege::probe::{ablauf, Fall};
    use serde_json::json;
    let mut p = haus(false);
    vermessen(&mut p, TAL);
    let auftrag = |z: &str| json!({"vorgang": "festlegen", "land": "DE", "schneezone": z, "windzone": "2"});
    let fall = Fall {
        fach: &standort::fachauftrag::FACHAUFTRAG,
        gut: auftrag("2"),
        unbekannt: auftrag("9"),
        stand: |p| p.book.standortlasten.clone(),
    };
    let v = ablauf(&mut p, &fall);
    let boden = v.aenderungen.iter().find(|z| z.titel == "Schnee am Boden").unwrap();
    assert_eq!(boden.nachher.as_deref(), Some("0,89 kN/m², belegt"));
}

#[test]
fn dialog_laesst_sich_zeichnen() {
    let c = Context::default();
    let mut p = Box::new(Plan::new(&c));
    let h = haus(false);
    p.load_project(h.doc.clone(), h.book.clone(), "LIVE-06 Prüfhaus");
    p.entry.open = false;
    for land in ["DE", "IT", "AT"] {
        p.book.regelwerk.bezug.gebiet.land = land.into();
        p.standortlasten_oeffnen();
        for _ in 0..3 {
            let _ = c.run(Default::default(), |c| p.ui(c));
        }
        assert!(p.mitrechnung.standort.is_some(), "{land}");
    }
}
