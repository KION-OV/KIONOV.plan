//! KI-10 · Prüfungen am gemeinsamen Verzeichnis. Den Weg jedes einzelnen
//! Fachauftrags prüfen die Module selbst mit [`super::probe::ablauf`].
use super::{
    anfrage::liste,
    lauf::{Einstellung, Lauf, Weg},
    probe::{antwort, letzte_karte, weiterzeichnen},
    *,
};
use crate::{
    detail::Book,
    kern::{Doc, Item, Kind, Pt},
    rahmen::agent::{Rolle, Zustand},
};
use eframe::egui::Context;

static FACH: &Fachauftrag = &crate::bestandspruefung::FACHAUFTRAG;

fn plan() -> Box<Plan> {
    let wand = Item {
        id: 101,
        kind: Kind::Wall,
        a: Pt::new(0., 0.),
        b: Pt::new(6., 0.),
        thick: 0.24,
        height: 2.8,
        ..Item::default()
    };
    let mut p = Box::new(Plan::new(&Context::default()));
    p.load_project(Doc { items: vec![wand] }, Book::default(), "KI-10");
    p
}
fn messung() -> Value {
    json!({"befehl": "kontrollmessung", "bauteil": 101, "merkmal": "wandstaerke",
        "mm": 300, "unsicherheit_mm": 2, "geraet": "laser", "beleg": "Blatt 4"})
}
fn einfuegen(p: &mut Plan, text: &str) {
    p.fach_waehlen(Some(FACH));
    p.prompt = text.to_owned();
    p.agent_senden(&Context::default());
}

#[test]
fn verzeichnis_ist_vollstaendig_und_eindeutig() {
    assert_eq!(VERZEICHNIS.len(), 81);
    for f in VERZEICHNIS.iter().copied() {
        assert_eq!(finde(f.name).unwrap().titel, f.titel);
        assert_eq!(VERZEICHNIS.iter().filter(|g| g.name == f.name).count(), 1);
        assert!(!f.beschreibung.is_empty() && !f.anleitung.is_empty());
        // Jeder Vorgang ist ein geschlossenes Objekt.
        let schema = (f.schema)();
        let arten = schema["anyOf"].as_array().unwrap();
        assert!(!arten.is_empty());
        for a in arten {
            assert_eq!(a["additionalProperties"], false, "{}", f.name);
            for pflicht in a["required"].as_array().unwrap() {
                assert!(a["properties"].get(pflicht.as_str().unwrap()).is_some());
            }
        }
    }
    assert!(finde("schichtaufbau").is_none());
}

#[test]
fn ohne_ki_wird_nichts_gesendet_und_nicht_ausgewichen() {
    let aus = Einstellung {
        ohne_ki: true,
        gewaehlt: true,
        ..Default::default()
    };
    // Das Sprachmodell wird dabei nicht einmal gesucht.
    let e = aus.weg(|| panic!("Kein Modell suchen")).unwrap_err();
    assert!(e.contains("nichts gesendet"));
    let server = Einstellung {
        gewaehlt: true,
        ..Default::default()
    };
    assert!(server.weg(|| true).unwrap_err().contains("Modellserver"));
    assert!(Einstellung::default().weg(|| false).is_err());
    assert_eq!(Einstellung::default().weg(|| true), Ok(Weg::Lokal));
    let chatgpt = Einstellung {
        gewaehlt: true,
        chatgpt: true,
        ..Default::default()
    };
    assert_eq!(chatgpt.weg(|| false), Ok(Weg::Freigabe));
}

/// Ohne angemeldetes Konto entsteht keine Freigabe und keine Übertragung.
#[test]
fn extern_ohne_konto_bleibt_auf_dem_rechner() {
    let mut p = plan();
    p.konto.remote = true;
    einfuegen(&mut p, "Miss die Wand nach");
    let e = p.rahmen.agent.verlauf.last().unwrap();
    assert_eq!(e.rolle, Rolle::Fehler, "{}", e.text);
    assert_eq!(p.prompt, "Miss die Wand nach", "Der Auftrag bleibt stehen");
    assert!(letzte_karte(&p).is_none());
}

#[test]
fn antwort_braucht_name_anlass_und_unsicherheiten() {
    let p = plan();
    let pruefe = |v: Value| pruefen(&p, FACH, &v.to_string());
    let gut = json!({"fachauftrag": FACH.name, "anlass": "Beleg", "unsicherheiten": [],
        "auftrag": messung()});
    assert!(matches!(pruefe(gut.clone()), Ok(Antwort::Vorschlag(_))));
    for feld in ["anlass", "unsicherheiten", "auftrag"] {
        let mut v = gut.clone();
        v.as_object_mut().unwrap().remove(feld);
        assert!(pruefe(v).is_err(), "{feld} fehlt");
    }
    let mut v = gut.clone();
    v["fachauftrag"] = json!("trinkwasser");
    assert!(pruefe(v).unwrap_err().contains("Trinkwasser"));
    let mut v = gut.clone();
    v["zusatz"] = json!(true);
    assert!(pruefe(v).is_err());
    let mut v = gut.clone();
    v["frage"] = json!("Welche Wand?");
    assert!(pruefe(v).is_err(), "Frage und Auftrag zugleich");
    let frage = json!({"fachauftrag": FACH.name, "frage": "Welche Wand?"});
    assert_eq!(pruefe(frage), Ok(Antwort::Frage("Welche Wand?".into())));
    let lang = format!("{}{}", " ".repeat(9000), gut);
    assert!(pruefen(&p, FACH, &lang).unwrap_err().contains("zu lang"));
}

#[test]
fn rueckfrage_ergaenzt_den_auftrag_nur_im_selben_kontext() {
    let mut p = plan();
    let (lauf, tx) = Lauf::probe(Anfrage::neu(&p, FACH, "Miss nach").unwrap());
    p.fach_lauf_probe(lauf);
    p.agent_beobachten();
    // Solange der Lauf rechnet, geht kein zweiter Auftrag hinaus.
    einfuegen(&mut p, &antwort(FACH, &messung()));
    assert!(letzte_karte(&p).is_none());
    p.prompt.clear();
    let frage = json!({"fachauftrag": FACH.name, "frage": "Welche Wand?"});
    tx.send(Ok((None, frage.to_string()))).unwrap();
    p.agent_beobachten();
    let e = p.rahmen.agent.verlauf.last().unwrap();
    assert_eq!((e.rolle, e.text.as_str()), (Rolle::Agent, "Welche Wand?"));
    assert!(p.prompt.is_empty());
    let antwort = "Wand 101";
    let folge = p.fach_folge(FACH, antwort).unwrap();
    assert!(folge.starts_with("Miss nach") && folge.ends_with(antwort));
    p.sel = Some(101);
    assert!(p.fach_folge(FACH, antwort).is_err());
    assert!(letzte_karte(&p).is_none());
}

#[test]
fn veralteter_vorschlag_wird_nur_ausdruecklich_neu_geprueft() {
    let mut p = plan();
    einfuegen(&mut p, &antwort(FACH, &messung()));
    assert!(p.fach_aktuell());
    weiterzeichnen(&mut p);
    p.agent_beobachten();
    // Von selbst wird nichts aktualisiert.
    assert!(!p.fach_aktuell());
    p.fach_erneut().unwrap();
    assert!(p.fach_aktuell());
    let karten = p.rahmen.agent.verlauf.iter();
    let karten: Vec<_> = karten.filter_map(|e| e.karte.as_ref()).collect();
    let zustand: Vec<_> = karten.iter().map(|k| k.zustand).collect();
    assert_eq!(zustand, [Zustand::Abgelehnt, Zustand::Offen]);
    // Ablehnen lässt alles stehen.
    let stand = p.revision.current();
    p.fach_verwerfen();
    assert_eq!(letzte_karte(&p).unwrap().zustand, Zustand::Abgelehnt);
    assert!(p.fach_uebernehmen().is_err());
    assert_eq!(p.revision.current(), stand);
}

#[test]
fn neues_projekt_beendet_offene_vorschlaege() {
    let mut p = plan();
    einfuegen(&mut p, &antwort(FACH, &messung()));
    assert!(p.fach_aktuell());
    let (d, b) = (p.doc.clone(), Book::default());
    p.load_project(d, b, "Anderes Projekt");
    p.agent_beobachten();
    assert!(!p.fach_aktuell());
    assert!(p.fach_uebernehmen().is_err());
}

/// Die Fachkarte wird mit dem Gespräch gespeichert, alte Karten laden weiter.
#[test]
fn karte_uebersteht_speichern_und_alte_karten_bleiben_lesbar() {
    let mut p = plan();
    einfuegen(&mut p, &antwort(FACH, &messung()));
    let k = letzte_karte(&p).unwrap().clone();
    let text = serde_json::to_string(&k).unwrap();
    let zurueck: crate::rahmen::agent::Karte = serde_json::from_str(&text).unwrap();
    assert_eq!(zurueck, k);
    let alt = r#"{"auftrag":"a","zeilen":[],"zustand":"Offen"}"#;
    let alt: crate::rahmen::agent::Karte = serde_json::from_str(alt).unwrap();
    assert!(alt.fach.is_none());
}

#[test]
fn gekuerzte_listen_nennen_was_fehlt() {
    let zahlen = || (0..100).map(|n| json!({"nummer": n}));
    assert_eq!(liste(zahlen(), 100_000).as_array().unwrap().len(), 100);
    let kurz = liste(zahlen(), 60);
    let drin = kurz["eintraege"].as_array().unwrap().len();
    assert!(drin > 0 && drin < 100);
    assert_eq!(kurz["weitere_nicht_gezeigt"], 100 - drin);
}
