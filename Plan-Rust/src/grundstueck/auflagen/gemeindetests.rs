//! EUR-08 · Abnahme nach `Test/EUR-08/Handrechnung.md`. Alle Grundlagen und
//! Zahlen sind erfunden und gelten nirgends.
use super::gemeinde::{self, HAUS_OST, HAUS_WEST, OST, WEST};
use super::grundlagen::{kurzfassung, uebersicht, Zustand};
use super::pruefung::{pruefen, Pruefung};
use super::*;
use crate::agent::fachauftraege::probe;
use crate::app::Plan;
use crate::grundstueck::beispiel::{xy, GEOJSON};
use crate::rechnung::Akteur;
use crate::regelwerk::grundlage::{Bindungsstand, Grundlage, Grundlagenart};
use crate::regelwerk::Vorgang as Regel;
use crate::wegsuche::grenzwert::Urteil;
use eframe::egui::Context;
use serde_json::json;

const VIER: [&str; 4] = ["Grenzabstand", "Abstandsfläche", "Gebäudehöhe", "Grundflächenzahl"];

fn near(a: f64, b: f64, tol: f64) {
    assert!((a - b).abs() <= tol, "{a} ≠ {b} (±{tol})");
}
fn plan(beispiel: bool) -> Box<Plan> {
    let mut p = Box::new(Plan::new(&Context::default()));
    p.entry.open = false;
    p.konto.ohne_ki();
    p.doc = Default::default();
    p.book = Default::default();
    p.gemeinde_beispiel(beispiel).unwrap();
    p
}
fn land(p: &Plan) -> &Grundstueck {
    p.book.site.grundstueck.as_deref().unwrap()
}
fn tu(p: &mut Plan, v: Vorgang) -> R<Vec<String>> {
    p.grundstueck_anwenden(None, vec![Schritt::Auflagen(v)])
}
fn auf(p: &mut Plan, namen: &[&str]) {
    tu(p, Vorgang::Baugrundstueck(namen.iter().map(|n| n.to_string()).collect())).unwrap();
}
fn gerechnet(p: &Plan, haus: &str) -> Pruefung {
    pruefen(&p.book, &haus::finden(&p.doc, &p.book, haus).unwrap()).unwrap()
}
fn raenge(q: &Pruefung) -> [u8; 4] {
    VIER.map(|n| q.finden(n).unwrap().urteil.rang())
}
fn offen(q: &Pruefung, n: &str) -> String {
    match &q.finden(n).unwrap().urteil {
        Urteil::Offen(t) => t.clone(),
        u => panic!("{n}: {u:?}"),
    }
}
fn schluessel(p: &Plan, art: Grundlagenart) -> String {
    gemeinde::kennung(&p.book.regelwerk, art).unwrap()
}
fn ohne_ausnahmen(p: &mut Plan) {
    for x in land(p).auflagen.ausnahmen.clone() {
        tu(p, Vorgang::AusnahmeEntfernen { auflage: x.auflage, hauslage: x.hauslage, unten: x.unten, flurstuecke: x.flurstuecke }).unwrap();
    }
}
/// Musterbauordnung 2027 aus der Handrechnung.
fn ausgabe_2027(p: &Plan) -> Grundlage {
    let r = &p.book.regelwerk;
    let k = schluessel(p, Grundlagenart::Bauordnung);
    let alt = r.auswahl_profile().into_iter().find(|q| q.kennung == k).unwrap();
    Grundlage { ausgabe: "2027".into(), gueltig_ab: "2027-01-01".into(), ..Grundlage::aus(&alt) }
}
fn stichtag(p: &mut Plan, tag: &str) {
    let mut bezug = p.book.regelwerk.bezug.clone();
    bezug.stichtag = tag.into();
    p.regelwerk_ausfuehren(&[Regel::Bezug { bezug }]).unwrap();
}

/// Abnahme: Mit Grundlage stimmt das Ergebnis mit der Handrechnung überein.
#[test]
fn zwei_flurstuecke_nach_handrechnung() {
    let mut p = plan(true);
    ohne_ausnahmen(&mut p);
    for (flur, haus, soll, wandhoehe, tiefe) in [(WEST, HAUS_WEST, [2., 9.6, 6.25, 48. / 672.], 6.4, 3.2), (OST, HAUS_OST, [2., 8., 5.05, 48. / 924.], 5.2, 3.)] {
        auf(&mut p, &[flur]);
        let q = gerechnet(&p, haus);
        for (n, s) in VIER.into_iter().zip(soll) {
            near(q.finden(n).unwrap().mass.unwrap(), s, if n == "Abstandsfläche" { 1e-3 } else { 1e-6 });
        }
        assert_eq!(raenge(&q), [2, 2, 0, 0], "{haus}: {:?}", q.befunde);
        assert_eq!(q.finden("Grenzabstand").unwrap().urteil, Urteil::Abweichung("es fehlen 1,25 m".into()));
        assert!(q.befunde.iter().all(|b| b.veraltet.is_empty() && b.ausnahme.is_none()));
        // Die Westwand ist an der Höhe aus der Handrechnung zu erkennen.
        assert!(q.waende.iter().any(|w| (w.hoehe - wandhoehe).abs() < 1e-6 && (w.tiefe - tiefe).abs() < 1e-6), "{haus}");
    }
}

/// Abnahme: Die Ausnahme wirkt nur auf ihrem Flurstück.
#[test]
fn ausnahme_wirkt_nur_auf_ihrem_flurstueck() {
    let mut p = plan(true);
    let q = gerechnet(&p, HAUS_WEST);
    assert_eq!(raenge(&q), [0; 4], "{:?}", q.befunde);
    assert_eq!(q.finden("Grenzabstand").unwrap().ausnahme, Some(true));

    // Dieselbe Entscheidung für Haus Ost, sie nennt weiter nur 201/1.
    let r = p.book.regelwerk.clone();
    for (n, w) in [("Grenzabstand", 2.), ("Abstandsfläche", 10.)] {
        tu(&mut p, Vorgang::Ausnahme(gemeinde::ausnahme(&r, n, w, HAUS_OST, WEST).unwrap())).unwrap();
    }
    auf(&mut p, &[OST]);
    let q = gerechnet(&p, HAUS_OST);
    assert_eq!(raenge(&q), [2, 2, 0, 0]);
    let b = q.finden("Grenzabstand").unwrap();
    assert_eq!(b.ausnahme, None);
    assert!(b.ausnahme_grund.contains(&format!("gilt nur für {WEST}, nicht für {OST}")), "{}", b.ausnahme_grund);

    // Der Bescheid gilt selbst nur für 201/1, auch wenn jemand 201/2 einträgt.
    tu(&mut p, Vorgang::Ausnahme(gemeinde::ausnahme(&r, "Grenzabstand", 2., HAUS_OST, OST).unwrap())).unwrap();
    let q = gerechnet(&p, HAUS_OST);
    let b = q.finden("Grenzabstand").unwrap();
    assert_eq!((b.urteil.rang(), b.ausnahme), (2, Some(false)));
    assert!(b.ausnahme_grund.contains("Bescheid M-17"), "{}", b.ausnahme_grund);
    assert!(freigabe::sperren(&p.book, &q).iter().any(|t| t.starts_with("Ausnahme von Grenzabstand")));

    // Ein größeres Baugrundstück ist nicht vollständig umfasst.
    auf(&mut p, &[WEST, OST]);
    let q = gerechnet(&p, HAUS_WEST);
    let b = q.finden("Grenzabstand").unwrap();
    assert_eq!((b.urteil.rang(), b.ausnahme), (2, None));
}

#[test]
fn abgelehnt_oder_ohne_entscheidung_wirkt_nicht() {
    let mut p = plan(true);
    let r = p.book.regelwerk.clone();
    let mut x = gemeinde::ausnahme(&r, "Grenzabstand", 2., HAUS_WEST, WEST).unwrap();
    x.entscheidung.as_mut().unwrap().ergebnis = Ergebnis::Abgelehnt;
    tu(&mut p, Vorgang::Ausnahme(x.clone())).unwrap();
    let q = gerechnet(&p, HAUS_WEST);
    let b = q.finden("Grenzabstand").unwrap();
    assert_eq!(b.urteil.rang(), 2);
    assert!(b.ausnahme_grund.contains("Abgelehnt am 2026-11-20 durch Gemeinde Musterdorf"), "{}", b.ausnahme_grund);

    x.entscheidung = None;
    tu(&mut p, Vorgang::Ausnahme(x.clone())).unwrap();
    let q = gerechnet(&p, HAUS_WEST);
    assert_eq!(q.finden("Grenzabstand").unwrap().urteil.rang(), 2);
    assert!(freigabe::sperren(&p.book, &q).iter().any(|t| t.starts_with("Unbelegte Ausnahme von Grenzabstand") && t.contains("Entscheidung")));
    // Ein Eintrag je Auflage, Haus und Flurstück.
    assert_eq!(land(&p).auflagen.ausnahmen.len(), 2);
    // Ein unbekanntes Flurstück wird abgewiesen.
    x.flurstuecke = vec!["999".into()];
    assert!(tu(&mut p, Vorgang::Ausnahme(x)).is_err());
}

/// Abnahme: Ohne belegte Grundlage bleibt die Prüfung offen.
#[test]
fn ohne_grundlage_bleibt_die_pruefung_offen() {
    let mut p = plan(true);
    ohne_ausnahmen(&mut p);
    let mit = p.book.clone();
    let k = schluessel(&p, Grundlagenart::Bauordnung);
    p.regelwerk_ausfuehren(&[Regel::Abwaehlen { kennung: k.clone() }]).unwrap();
    let q = gerechnet(&p, HAUS_WEST);
    assert_eq!(raenge(&q), [1, 1, 0, 0], "{:?}", q.befunde);
    // Gemessen wird trotzdem, beurteilt nicht.
    near(q.finden("Grenzabstand").unwrap().mass.unwrap(), 2., 1e-6);
    p.history(false);
    assert_eq!(raenge(&gerechnet(&p, HAUS_WEST)), [2, 2, 0, 0]);

    // Lücken der Quelle, neu gebunden und damit nicht veraltet.
    for (aendern, text) in [((|q| q.quelle.fundstelle.clear()) as fn(&mut crate::regelwerk::RuleProfile), "Fundstelle"), (|q| q.gebiet.land = "XB".into(), "XB")] {
        p.book = mit.clone();
        let q = p.book.regelwerk.profile.iter_mut().find(|q| q.kennung == k).unwrap();
        aendern(q);
        let a = land(&p).auflagen.finden("Grenzabstand").unwrap().nachgefuehrt(&p.book.regelwerk).unwrap();
        tu(&mut p, Vorgang::Auflage(a)).unwrap();
        let t = offen(&gerechnet(&p, HAUS_WEST), "Grenzabstand");
        assert!(t.contains(text), "{t}");
    }

    for leeren in [(|b| b.gebiet = Default::default()) as fn(&mut regelwerk::Projektbezug), |b| b.stichtag.clear()] {
        p.book = mit.clone();
        leeren(&mut p.book.regelwerk.bezug);
        assert_eq!(raenge(&gerechnet(&p, HAUS_WEST)), [1; 4]);
    }
}

#[test]
fn verlauf_braucht_eine_grundlage() {
    let mut p = plan(true);
    let r = p.book.regelwerk.clone();
    let mut a = Auflage {
        verlauf: vec![xy(1., 1.), xy(23., 1.), xy(23., 25.), xy(1., 25.)],
        geschlossen: true,
        herkunft: Some(Herkunft { dokument: "Erfundener Bebauungsplan, Blatt 1".into(), stand: "2026-03-01".into() }),
        ..Auflage::neu("Baugrenze", Art::Baugrenze)
    };
    tu(&mut p, Vorgang::Auflage(a.clone())).unwrap();
    assert!(offen(&gerechnet(&p, HAUS_WEST), "Baugrenze").contains("keiner Grundlage"));
    a.grundlage = Some(Bindung::an(&r, &schluessel(&p, Grundlagenart::Bebauungsplan)).unwrap());
    tu(&mut p, Vorgang::Auflage(a)).unwrap();
    assert_eq!(gerechnet(&p, HAUS_WEST).finden("Baugrenze").unwrap().urteil, Urteil::Eingehalten);
}

/// Eine geänderte Ausgabe macht abhängige Prüfungen sichtbar veraltet.
#[test]
fn neue_ausgabe_macht_pruefungen_veraltet() {
    let mut p = plan(true);
    ohne_ausnahmen(&mut p);
    let vorher = p.book.clone();
    let schritte = p.back.len();
    let neu = ausgabe_2027(&p);
    p.grundlage_eintragen(&neu).unwrap();
    assert_eq!(p.back.len(), schritte + 1, "Eintragen und Wählen sind ein Schritt");
    let q = gerechnet(&p, HAUS_WEST);
    assert_eq!(raenge(&q), [1, 1, 0, 0]);
    assert_eq!(VIER.map(|n| !q.finden(n).unwrap().veraltet.is_empty()), [true, true, false, false]);
    let z = uebersicht(&p.book.regelwerk, land(&p));
    let ordnung = z.iter().find(|z| z.art == Some(Grundlagenart::Bauordnung)).unwrap();
    assert_eq!(ordnung.zustand, Zustand::Veraltet);
    assert!(ordnung.offen[0].contains("Grenzabstand, Abstandsfläche"), "{:?}", ordnung.offen);

    // Werte verglichen: nicht mehr veraltet, am Stichtag aber noch nicht gültig.
    for n in ["Grenzabstand", "Abstandsfläche"] {
        let a = land(&p).auflagen.finden(n).unwrap().nachgefuehrt(&p.book.regelwerk).unwrap();
        assert_eq!(a.wert.as_ref().unwrap().stand, "2027");
        tu(&mut p, Vorgang::Auflage(a)).unwrap();
    }
    stichtag(&mut p, "2026-12-31");
    let q = gerechnet(&p, HAUS_WEST);
    assert!(q.finden("Grenzabstand").unwrap().veraltet.is_empty());
    assert!(offen(&q, "Grenzabstand").contains("erst ab 2027-01-01"));
    stichtag(&mut p, "2027-01-01");
    let q = gerechnet(&p, HAUS_WEST);
    near(q.finden("Grenzabstand").unwrap().mass.unwrap(), 2., 1e-6);
    assert_eq!(q.finden("Grenzabstand").unwrap().urteil, Urteil::Abweichung("es fehlen 1,25 m".into()));

    // Fünf Rücknahmen bis zur Ausgabe 2026.
    for _ in 0..5 {
        p.history(false);
    }
    assert!(p.book.regelwerk == vorher.regelwerk && p.book.site.grundstueck == vorher.site.grundstueck);
}

#[test]
fn neues_kataster_macht_grenzbezogene_pruefungen_veraltet() {
    let mut p = plan(true);
    // Gleicher Inhalt, andere Datei: Die Grundlage gehört zum früheren Stand.
    let k = kataster_lesen("Flurstuecke.geojson", format!("{GEOJSON}\n").as_bytes(), None, None).unwrap();
    p.grundstueck_anwenden(None, vec![Schritt::Kataster(k)]).unwrap();
    let q = gerechnet(&p, HAUS_WEST);
    assert_eq!(VIER.map(|n| !q.finden(n).unwrap().veraltet.is_empty()), [true, true, false, true]);
    assert_eq!(raenge(&q), [1, 1, 0, 1]);
    // Neu verbinden macht sie wieder aktuell.
    let r = p.book.regelwerk.clone();
    let b = grundlagen::grenzen_binden(&r, &schluessel(&p, Grundlagenart::Grenzen)).unwrap();
    tu(&mut p, Vorgang::Grenzen(Some(b))).unwrap();
    assert_eq!(raenge(&gerechnet(&p, HAUS_WEST)), [0; 4]);
    assert!(grundlagen::grenzen_binden(&r, &schluessel(&p, Grundlagenart::Bauordnung)).is_err());
}

#[test]
fn freigabe_verfaellt_mit_der_neuen_ausgabe() {
    let mut p = plan(false);
    let person = Akteur::Person { name: "Erika Muster".into() };
    p.regelwerk_ausfuehren(&[
        Regel::Einfrieren { bezeichnung: "Testfall".into(), datum: "2026-12-02".into(), durch: person },
        Regel::Freigeben { stand: 1, person: "Max Beispiel".into(), rolle: "Fachplanung".into(), datum: "2026-12-03".into(), vermerk: String::new() },
    ])
    .unwrap();
    assert_eq!(freigabe::sperren(&p.book, &gerechnet(&p, HAUS_WEST)), Vec::<String>::new());
    p.auflagen_freigeben(HAUS_WEST, "Erika Muster", "Fachplanung", "2026-12-28").unwrap();
    let stand = |p: &Plan| {
        let (h, q) = (haus::finden(&p.doc, &p.book, HAUS_WEST).unwrap(), gerechnet(p, HAUS_WEST));
        (freigabe::gilt(&p.book, &h, &q).is_some(), freigabe::veraltet(&p.book, &h, &q).is_some())
    };
    assert_eq!(stand(&p), (true, false));
    // Speichern und Laden erhalten Grundlagen, Entscheidung und Freigabe.
    let text = serde_json::to_string(&p.book).unwrap();
    let frei = p.book.clone();
    p.book = serde_json::from_str(&text).unwrap();
    assert!(p.book.regelwerk == frei.regelwerk && p.book.site == frei.site);
    assert_eq!(stand(&p), (true, false));

    let neu = ausgabe_2027(&p);
    p.grundlage_eintragen(&neu).unwrap();
    assert_eq!(stand(&p), (false, true));
    p.history(false);
    assert_eq!(stand(&p), (true, false));

    // Ohne Grundlage der Grenzen gibt es keine Freigabe.
    tu(&mut p, Vorgang::Grenzen(None)).unwrap();
    let q = gerechnet(&p, HAUS_WEST);
    assert_eq!(raenge(&q), [0; 4]);
    assert!(freigabe::sperren(&p.book, &q).iter().any(|t| t.contains("Grundstücksgrenzen")));
}

#[test]
fn uebersicht_nennt_was_gilt_und_was_fehlt() {
    let mut p = plan(true);
    let zustand = |p: &Plan, art: Grundlagenart| uebersicht(&p.book.regelwerk, land(p)).into_iter().filter(|z| z.art == Some(art)).map(|z| z.zustand).collect::<Vec<_>>();
    use Grundlagenart as A;
    for art in [A::Bauordnung, A::Bebauungsplan, A::Grenzen, A::Bescheid] {
        assert_eq!(zustand(&p, art), [Zustand::Belegt], "{art:?}");
    }
    assert_eq!(zustand(&p, A::Auflage), [Zustand::Fehlt, Zustand::Woanders]);
    let z = uebersicht(&p.book.regelwerk, land(&p));
    assert_eq!(kurzfassung(&z), "4 belegt");
    assert!(z[0].vorgaben.iter().any(|t| t.starts_with("Grenzabstand: ") && t.contains("3,25")), "{:?}", z[0]);
    assert!(z[0].herkunft.iter().any(|t| t.contains("Mustergesetzblatt")));

    // Auf 201/2 gilt das Leitungsrecht, der Bescheid nicht.
    auf(&mut p, &[OST]);
    assert_eq!(zustand(&p, A::Auflage), [Zustand::Offen], "Noch keine Vorgabe daraus");
    assert_eq!(zustand(&p, A::Bescheid), [Zustand::Fehlt, Zustand::Woanders]);

    // Ohne Grundlagen steht jede Art als fehlend da, mit nächstem Schritt.
    p.book.regelwerk = Default::default();
    p.book.site.grundstueck.as_mut().unwrap().auflagen = Default::default();
    let z = uebersicht(&p.book.regelwerk, land(&p));
    assert!(z.len() == 5 && z.iter().all(|z| z.zustand == Zustand::Fehlt && !z.offen[0].is_empty()));
    assert_eq!(kurzfassung(&z), "0 belegt, 3 fehlen");
}

#[test]
fn eingabe_einer_grundlage_wird_geprueft() {
    let mut p = plan(true);
    let k = schluessel(&p, Grundlagenart::Bescheid);
    let r = &p.book.regelwerk;
    let alt = Grundlage::aus(&r.auswahl_profile().into_iter().find(|q| q.kennung == k).unwrap());
    // Ein Bescheid geht nicht auf ein anderes Flurstück über.
    assert!(p.grundlage_eintragen(&Grundlage { flurstueck: OST.into(), ausgabe: "2027".into(), ..alt.clone() }).is_err());
    assert!(p.grundlage_eintragen(&Grundlage { flurstueck: "999".into(), kennung: String::new(), ..alt.clone() }).is_err());
    assert!(p.grundlage_eintragen(&Grundlage { ausgabe: " ".into(), ..alt.clone() }).is_err());
    assert!(p.grundlage_eintragen(&Grundlage { kennung: String::new(), ..alt }).is_err(), "Den Namen gibt es schon");
    let b = Bindung::an(&p.book.regelwerk, &k).unwrap();
    assert_eq!(b.stand(&p.book.regelwerk), Bindungsstand::Aktuell);
    p.regelwerk_ausfuehren(&[Regel::Abwaehlen { kennung: k }]).unwrap();
    assert!(matches!(b.stand(&p.book.regelwerk), Bindungsstand::Fehlt(_)));
}

/// Auflagen und Ausnahmen aus älteren Projekten bleiben lesbar, unverändert
/// gespeichert und zählen als unvollständig.
#[test]
fn aeltere_projekte_bleiben_erhalten() {
    let alt = json!({
        "liste": [{"name": "Baulinie", "art": "baulinie", "verlauf": [[1., 1.], [2., 1.]], "herkunft": {"dokument": "Plan", "stand": "2026-01-01"}}],
        "ausnahmen": [{"auflage": "Baulinie", "hauslage": "Haus", "wert": 1., "angaben": {"gegenstand": "", "begruendung": "Grund", "beleg": "Bescheid"}}],
    });
    let a: Auflagen = serde_json::from_value(alt).unwrap();
    assert!(a.grenzen.is_none() && a.liste[0].grundlage.is_none());
    assert_eq!(a.ausnahmen[0].fehlt(), ["Flurstück", "Entscheidung"]);
    assert!(a.ausnahmen[0].wirkung(&Default::default(), &[WEST.into()]).is_err());
    let text = serde_json::to_string(&a).unwrap();
    for feld in ["grundlage", "flurstuecke", "entscheidung", "grenzen"] {
        assert!(!text.contains(feld), "{feld}: {text}");
    }
    assert!(serde_json::from_str::<Auflagen>(&text).unwrap() == a);
    // Ein Regelprofil ohne Art behält seine Prüfsumme.
    let q = crate::regelwerk::RuleProfile::default();
    assert!(!serde_json::to_string(&q).unwrap().contains("\"art\""));
}

#[test]
fn agent_traegt_grundlagen_ein_und_entscheidet_nichts() {
    let fach = &crate::grundstueck::fachauftrag::GRUNDLAGEN;
    let mut p = plan(true);
    let stand = |p: &Plan| (p.book.regelwerk.clone(), p.book.site.grundstueck.clone());
    let gut = json!({
        "vorgang": "grundlage_eintragen", "art": "bauordnung", "kennung": schluessel(&p, Grundlagenart::Bauordnung), "titel": "Musterbauordnung",
        "stelle": "Musterland", "fundstelle": "Mustergesetzblatt, Nummer 1", "ausgabe": "2027", "gueltig_ab": "2027-01-01", "geltung": "region",
    });
    let mut unbekannt = gut.clone();
    unbekannt["kennung"] = json!("fehlt");
    let v = probe::ablauf(&mut p, &probe::Fall { fach, gut: gut.clone(), unbekannt, stand });
    assert!(v.aenderungen.iter().any(|z| z.titel == "Veraltet" && z.nachher.as_deref() == Some("Grenzabstand, Abstandsfläche")), "{v:?}");

    let mut person = gut;
    person["verantwortlich"] = json!({"name": "Erika Muster", "rolle": "Fachplanung"});
    assert!((fach.ausfuehren)(&mut p, &person.to_string()).unwrap_err().contains("Person"));
    tu(&mut p, Vorgang::Grenzen(None)).unwrap();
    let verknuepfen = json!({"vorgang": "grenzen_verknuepfen", "kennung": schluessel(&p, Grundlagenart::Grenzen)});
    probe::operation(&mut p, fach, &verknuepfen, None, stand);

    let v = (fach.vorschau)(&p, &json!({"vorgang": "pruefen"}).to_string()).unwrap();
    assert!(v.auskunft && v.aenderungen.iter().any(|z| z.nachher.as_deref().is_some_and(|t| t.contains("Belegt"))), "{v:?}");
    // Der Auszug nennt keine Personen.
    assert!(!(fach.auszug)(&p).unwrap().to_string().contains("Beispielperson"));
    // Entscheiden kann der Agent auch über den Auftrag zu Auflagen nicht.
    let auflagen = &crate::grundstueck::fachauftrag::AUFLAGEN;
    let vormerken = json!({"vorgang": "ausnahme_vormerken", "auflage": "Gebäudehöhe", "hauslage": HAUS_WEST, "gegenstand": "Höhe", "begruendung": "Aufzug"});
    (auflagen.ausfuehren)(&mut p, &vormerken.to_string()).unwrap();
    let x = land(&p).auflagen.ausnahmen.last().unwrap();
    assert!(x.entscheidung.is_none() && x.flurstuecke == [WEST]);
}
