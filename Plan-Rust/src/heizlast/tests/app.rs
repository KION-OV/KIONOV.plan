//! Vorschau, Übernahme, Agent, Eingabefelder und Fenster.
use super::*;
use crate::app::Plan;
use crate::detail::{decode, encode};
use crate::heizlast::eingabe::{wert_lesen, Felder};

fn plan() -> Box<Plan> {
    let mut p = Box::new(Plan::new(&eframe::egui::Context::default()));
    p.sample_house();
    p.sample_rooms();
    p
}
/// Eingaben für alle Räume und alle Bauteile ohne hinterlegten Aufbau.
fn alles(m: &Raumhuelle) -> Vec<Auftrag> {
    let raeume: Vec<_> = m.zonen.iter().map(|z| z.key.clone()).collect();
    let ohne = |t: &&crate::analyse::raumhuelle::Teil| {
        !matches!(
            t.aufbau,
            Some(Waermeschutz::U { .. } | Waermeschutz::Schichten { .. })
        )
    };
    let teile = m.zonen.iter().flat_map(|z| &z.teile).filter(ohne);
    let bauteile: BTreeSet<_> = teile.map(|t| t.key.clone()).collect();
    vec![
        projekt(Groesse::Aussentemperatur, -10.),
        projekt(Groesse::Erdreichtemperatur, 9.),
        projekt(Groesse::Luftwaerme, 0.35),
        projekt(Groesse::Uebergang, 0.125),
        Auftrag::Raumtemperatur {
            raeume: raeume.clone(),
            wert: 21.,
            quelle: quelle(),
        },
        Auftrag::Luftwechsel {
            raeume,
            wert: 0.4,
            quelle: quelle(),
        },
        Auftrag::UWert {
            bauteile: bauteile.into_iter().collect(),
            wert: 0.3,
            quelle: quelle(),
        },
    ]
}

#[test]
fn vorschau_uebernahme_ruecknahme_und_speichern() {
    let mut p = plan();
    let leer = encode(&p.doc, &p.book);
    assert!(
        !leer.contains("\"heizung\":"),
        "leeres Feld fehlt in der Datei"
    );
    assert!(decode(leer.as_bytes()).unwrap().1.heizung.is_empty());

    let m = Raumhuelle::lesen(&p.doc, &p.book);
    p.heizlast_vormerken(alles(&m)).unwrap();
    assert!(p.book.heizung.is_empty() && p.heizlast.pending());
    p.heizlast.aktualisiere(&p.doc, &p.book, [0, 0]);
    let bild = p.heizlast.bild.clone().unwrap();
    assert_eq!(bild.texte.len(), 7);
    assert!(bild.bisher.is_some());
    for z in &bild.bilanz.raeume {
        assert!(z.summe.is_some(), "{} · {:?}", z.name, z.offen);
    }

    p.heizlast_uebernehmen().unwrap();
    assert!(!p.heizlast.pending());
    assert_eq!(p.book.heizung.eingabe, 1, "ein Schritt, eine Revision");
    let mut stand = Rechenstand::default();
    let b = Bilanz::neu(&m, &p.book.lueftung, &p.book.heizung, &mut stand).unwrap();
    assert_eq!(b, bild.bilanz, "Vorschau und Stand stimmen überein");

    let gesetzt = p.book.heizung.clone();
    p.history(false);
    assert!(p.book.heizung.is_empty());
    p.history(true);
    assert_eq!(p.book.heizung, gesetzt);
    let (_, geladen) = decode(encode(&p.doc, &p.book).as_bytes()).unwrap();
    assert_eq!(geladen.heizung, gesetzt);
}

#[test]
fn agent_und_fenster_nutzen_denselben_entwurf() {
    let mut p = plan();
    let raum = Raumhuelle::lesen(&p.doc, &p.book).zonen[0].key.clone();
    let json = serde_json::json!({
        "auftrag": "raumtemperatur",
        "raeume": [raum],
        "wert": 21.5,
        "quelle": { "titel": "Beispielvorgabe", "stand": "Index A" },
    });
    p.heizlast_json(&json.to_string()).unwrap();
    assert!(p.heizlast.offen && p.heizlast.pending());
    assert!(
        p.book.heizung.is_empty(),
        "der Agent übernimmt nichts selbst"
    );
    p.heizlast_uebernehmen().unwrap();
    let t = p.book.heizung.raeume[&raum].temperatur.as_ref();
    assert_eq!(t.unwrap().wert, 21.5);
    assert!(p.heizlast_json(r#"{"auftrag":"freigeben"}"#).is_err());
}

#[test]
fn felder_behalten_angefangene_eingaben() {
    assert_eq!(wert_lesen("0,24").unwrap(), Some(0.24));
    assert_eq!(wert_lesen("−12,5").unwrap(), Some(-12.5));
    assert_eq!(wert_lesen("  ").unwrap(), None);
    for t in ["1.200", "viel", "inf"] {
        assert!(wert_lesen(t).is_err(), "{t}");
    }
    let (d, mut book) = (zeichnung(3.), Book::default());
    let mut f = Fenster::default();
    f.aktualisiere(&d, &book, [0, 0]);
    let bild = f.bild.clone().unwrap();
    let key = bild.modell.zonen[0].key.clone();
    let mut felder = Felder::default();
    felder.laden(Some(&key), &book.heizung);
    felder.temperatur.text = "20,5".into();
    felder.luftwechsel.text = "0,5".into();
    assert!(
        felder.temperatur_auftrag(&bild, &key).is_err(),
        "ohne Quelle"
    );
    felder.titel = "Beispielvorgabe".into();
    felder.stand = "Index A".into();
    felder.alle = true;
    let a = felder.temperatur_auftrag(&bild, &key).unwrap();
    let Auftrag::Raumtemperatur { raeume, wert, .. } = &a else {
        panic!("Raumtemperatur erwartet");
    };
    assert_eq!((raeume.len(), *wert), (2, 20.5));

    // Nach dem Vormerken der Temperatur steht der Luftwechsel noch im Feld.
    book.heizung = anwenden(&[a], &bild.modell, &book.heizung).unwrap().0;
    felder.neu_laden();
    felder.laden(Some(&key), &book.heizung);
    assert_eq!(felder.temperatur.text, "20,5");
    assert_eq!(felder.luftwechsel.text, "0,5");
    let andere = bild.modell.zonen[1].key.clone();
    felder.laden(Some(&andere), &book.heizung);
    assert_eq!(felder.luftwechsel.text, "");

    // Ein U-Wert für alle offenen Außenwände auf einmal.
    felder.u.text = "0,25".into();
    felder.gleiche = true;
    let Auftrag::UWert { bauteile, .. } = felder.u_auftrag(&bild, "W-1").unwrap() else {
        panic!("U-Wert erwartet");
    };
    assert_eq!(bauteile, ["W-1", "W-2", "W-3", "W-4"]);
}

/// Das Fenster bleibt bei allen geforderten Breiten ganz im Bild, mit
/// gewähltem Raum, Vorschau und gefüllter Tabelle.
#[test]
fn fenster_passt_in_alle_breiten() {
    use eframe::egui::{vec2, Context, Id, Pos2, RawInput, Rect};
    for breite in [1440., 1280., 1024., 720.] {
        let ctx = Context::default();
        let mut p = Box::new(Plan::new(&ctx));
        p.sample_house();
        p.sample_rooms();
        let m = Raumhuelle::lesen(&p.doc, &p.book);
        p.heizlast_vormerken(alles(&m)).unwrap();
        p.heizlast.raum = Some(m.zonen[0].key.clone());
        let schirm = Rect::from_min_size(Pos2::ZERO, vec2(breite, 700.));
        for _ in 0..5 {
            let ein = RawInput {
                screen_rect: Some(schirm),
                focused: true,
                ..Default::default()
            };
            let _ = ctx.run(ein, |c| p.heizlast_fenster(c));
        }
        let r = ctx.memory(|m| m.area_rect(Id::new("heizlast"))).unwrap();
        assert!(schirm.expand(1.).contains_rect(r), "{r:?} bei {breite}");
        assert!(p.heizlast.raum.is_some() && p.heizlast.pending());
    }
}

#[test]
fn zahlen_sind_lesbar() {
    assert_eq!(zahl(1234.56, 1), "1234,6");
    assert_eq!(zahl(-0.04, 1), "0,0");
    assert_eq!(watt(-72.), "−72,0");
    assert_eq!(knapp(0.25), "0,25");
    assert_eq!(knapp(-12.), "−12");
}
