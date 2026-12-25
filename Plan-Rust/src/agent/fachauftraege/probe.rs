//! KI-10 · Gemeinsamer Prüfablauf für jeden Fachauftrag: von der Antwort des
//! Agenten über die Karte im Panel bis zur Rücknahme. Es läuft kein
//! Sprachmodell, die Antworten liefert der Test.
use super::{lauf::Lauf, Anfrage, Fachauftrag, Ruecknahme, Vorschau};
use crate::{
    app::Plan,
    kern::{Item, Kind, Pt},
    rahmen::agent::{Karte, Rolle, Zustand},
};
use eframe::egui::Context;
use serde_json::{json, Value};

const ANLASS: &str = "Geprüfter Beispielfall";
const UNSICHER: &str = "Der Agent nimmt etwas an";

pub(crate) struct Fall<T> {
    pub fach: &'static Fachauftrag,
    /// Fachteil, der etwas ändert.
    pub gut: Value,
    /// Gleicher Fachteil mit einer Kennung, die es nicht gibt.
    pub unbekannt: Value,
    /// Was der Auftrag ändert. Muss nach der Rücknahme wieder gleich sein.
    pub stand: fn(&Plan) -> T,
}

/// Vollständige Antwort des Agenten zu einem Fachteil.
pub(crate) fn antwort(f: &Fachauftrag, auftrag: &Value) -> String {
    json!({
        "fachauftrag": f.name,
        "anlass": ANLASS,
        "unsicherheiten": [UNSICHER],
        "auftrag": auftrag,
    })
    .to_string()
}

pub(crate) fn letzte_karte(p: &Plan) -> Option<&Karte> {
    let verlauf = &p.rahmen.agent.verlauf;
    verlauf.iter().rev().find_map(|e| e.karte.as_ref())
}

fn karten(p: &Plan) -> usize {
    let verlauf = &p.rahmen.agent.verlauf;
    verlauf.iter().filter(|e| e.karte.is_some()).count()
}

/// Text des letzten Eintrags. Er muss ein Fehler sein.
fn fehler(p: &Plan) -> &str {
    let e = p.rahmen.agent.verlauf.last().expect("Eintrag im Verlauf");
    assert_eq!(e.rolle, Rolle::Fehler, "{}", e.text);
    &e.text
}

/// Ein Mensch zeichnet zwischendurch weiter.
pub(crate) fn weiterzeichnen(p: &mut Plan) {
    let mut d = p.doc.clone();
    d.items.push(Item {
        id: d.items.iter().map(|i| i.id).max().unwrap_or(0) + 1,
        kind: Kind::Wall,
        a: Pt::new(60., 60.),
        b: Pt::new(64., 60.),
        thick: 0.24,
        height: 2.5,
        ..Item::default()
    });
    let b = p.book.clone();
    p.try_commit_all(d, b, false).unwrap();
}

/// Führt alle Schritte der Abnahme aus und gibt die Vorschau zurück.
pub(crate) fn ablauf<T: PartialEq>(p: &mut Plan, fall: &Fall<T>) -> Vorschau {
    let c = Context::default();
    let f = fall.fach;
    let gut = antwort(f, &fall.gut);
    let vorher = (fall.stand)(p);
    let unveraendert = |p: &Plan| (fall.stand)(p) == vorher;
    let (revision, zeichnung) = (p.revision.current(), p.doc.clone());
    let einfuegen = |p: &mut Plan, text: &str| {
        p.prompt = text.to_owned();
        p.agent_senden(&c);
    };
    p.fach_waehlen(Some(f));

    // Ungültiges JSON, ein fremder Fachteil und ein unbekanntes Bauteil
    // ergeben eine Meldung und keine Karte.
    let abgebrochen = gut[..gut.len() - 1].to_owned();
    let fremd = antwort(f, &json!({"unsinn": 1}));
    let unbekannt = antwort(f, &fall.unbekannt);
    for text in [&abgebrochen, &fremd, &unbekannt] {
        einfuegen(p, text);
        assert!(!fehler(p).is_empty());
        assert!(letzte_karte(p).is_none(), "{text}");
        assert!(unveraendert(p) && p.revision.current() == revision);
    }

    // Die Anfrage bleibt in den Grenzen der Einzelfreigabe. Der Modellstand
    // verlässt den Rechner nicht.
    let anfrage = Anfrage::neu(p, f, "Prüfauftrag").unwrap();
    anfrage.paket().unwrap();
    assert!(!anfrage.inhalt().contains(&p.book.meta.uid));

    // Trifft die Antwort erst nach einer Änderung ein, entsteht keine Karte.
    let (lauf, tx) = Lauf::probe(anfrage);
    p.fach_lauf_probe(lauf);
    weiterzeichnen(p);
    tx.send(Ok((None, gut.clone()))).unwrap();
    p.agent_beobachten();
    assert!(fehler(p).contains("geändert"), "{}", fehler(p));
    assert!(letzte_karte(p).is_none() && unveraendert(p));
    p.history(false);
    assert_eq!(p.revision.current(), revision);

    // Auf dem aktuellen Stand steht der Vorschlag als Karte da. Geändert ist
    // noch nichts.
    let anfrage = Anfrage::neu(p, f, "Prüfauftrag").unwrap();
    let (lauf, tx) = Lauf::probe(anfrage);
    p.fach_lauf_probe(lauf);
    tx.send(Ok((None, gut.clone()))).unwrap();
    p.agent_beobachten();
    let vorschau = (f.vorschau)(p, &fall.gut.to_string()).unwrap();
    let k = letzte_karte(p).expect("Karte im Verlauf");
    assert_eq!(
        (k.zustand, k.auftrag.as_str()),
        (Zustand::Offen, "Prüfauftrag")
    );
    assert_eq!(k.zeilen, vorschau.aenderungen);
    let fk = k.fach.as_ref().expect("Fachkarte");
    assert_eq!((fk.name.as_str(), fk.anlass.as_str()), (f.name, ANLASS));
    assert_eq!(fk.betroffen, vorschau.betroffen);
    assert_eq!(fk.unsicher[0], UNSICHER);
    assert!(vorschau.unsicher.iter().all(|t| fk.unsicher.contains(t)));
    assert!(!vorschau.betroffen.is_empty() && !vorschau.aenderungen.is_empty());
    assert!(p.fach_aktuell() && unveraendert(p));
    assert!(p.doc == zeichnung && p.revision.current() == revision);

    // Ändert sich das Modell, ist der Vorschlag weder aktuell noch
    // übernehmbar.
    weiterzeichnen(p);
    assert!(!p.fach_aktuell());
    assert!(p.fach_uebernehmen().unwrap_err().contains("veraltet"));
    assert!(unveraendert(p));
    assert_eq!(letzte_karte(p).unwrap().zustand, Zustand::Offen);
    p.history(false);
    assert!(p.fach_aktuell(), "Gleicher Stand, gleiche Vorschau");

    // Übernehmen führt die Fachoperation aus.
    let schritte = p.back.len();
    p.fach_uebernehmen().unwrap();
    assert!(!unveraendert(p), "Die Übernahme ändert den Stand");
    assert_eq!(letzte_karte(p).unwrap().zustand, Zustand::Angenommen);
    if matches!(f.ruecknahme, Ruecknahme::Verlauf) {
        assert_eq!(p.back.len(), schritte + 1);
        let schritt = p.back.last().unwrap();
        assert_eq!(schritt.agent.as_deref(), Some("Prüfauftrag"));
        assert_eq!(letzte_karte(p).unwrap().stand, Some(schritt.revisions));
    }
    // Zweimal geht nicht.
    assert!(p.fach_uebernehmen().is_err());

    // Zurücknehmen stellt den vorigen Stand vollständig her.
    p.fach_zuruecknehmen().unwrap();
    assert!(unveraendert(p), "Die Rücknahme stellt den Stand wieder her");
    assert!(p.doc == zeichnung && p.revision.current() == revision);
    assert!(letzte_karte(p).unwrap().fach.as_ref().unwrap().zurueck);
    assert!(p.fach_zuruecknehmen().is_err());
    assert_eq!(karten(p), 1);
    vorschau
}

/// Spielt eine Operation auf jedem Weg durch: unvollständig, abgelehnt,
/// veraltet und angenommen mit Rücknahme. `luecke` ist derselbe Auftrag ohne
/// eine nötige Angabe und der Text, der sie nennt. Danach ist alles wie zuvor.
pub(crate) fn operation<T: PartialEq>(
    p: &mut Plan,
    f: &'static Fachauftrag,
    gut: &Value,
    luecke: Option<(Value, &str)>,
    stand: fn(&Plan) -> T,
) -> Vorschau {
    let c = Context::default();
    let vorher = stand(p);
    let revision = p.revision.current();
    let unveraendert = |p: &Plan| stand(p) == vorher && p.revision.current() == revision;
    let vorlegen = |p: &mut Plan, auftrag: &Value| {
        p.prompt = antwort(f, auftrag);
        p.agent_senden(&c);
    };
    let offen = |p: &Plan| {
        let text = &p.rahmen.agent.verlauf.last().expect("Eintrag").text;
        let zustand = letzte_karte(p).map(|k| k.zustand);
        assert_eq!(zustand, Some(Zustand::Offen), "{gut}: {text}");
    };
    p.fach_waehlen(Some(f));

    // Die fehlende Angabe wird benannt. Es entsteht kein Vorschlag.
    if let Some((auftrag, fehlt)) = luecke {
        vorlegen(p, &auftrag);
        assert!(fehler(p).contains(fehlt), "{fehlt}: {}", fehler(p));
        assert!(p.fach_uebernehmen().is_err());
        assert!(unveraendert(p));
    }

    // Abgelehnt: Das Projekt bleibt, eine spätere Übernahme geht nicht.
    vorlegen(p, gut);
    offen(p);
    assert!(unveraendert(p), "Ein Vorschlag ändert nichts");
    p.fach_verwerfen();
    assert_eq!(letzte_karte(p).unwrap().zustand, Zustand::Abgelehnt);
    assert!(p.fach_uebernehmen().is_err());
    assert!(unveraendert(p));

    // Veraltet: Jemand hat nach der Vorschau weitergezeichnet.
    vorlegen(p, gut);
    offen(p);
    weiterzeichnen(p);
    assert!(p.fach_uebernehmen().unwrap_err().contains("veraltet"));
    assert!(stand(p) == vorher);
    p.fach_verwerfen();
    p.history(false);
    assert!(unveraendert(p));

    // Angenommen: genau ein Schritt, der sich zurücknehmen lässt.
    vorlegen(p, gut);
    offen(p);
    let vorschau = (f.vorschau)(p, &gut.to_string()).unwrap();
    let schritte = p.back.len();
    p.fach_uebernehmen().unwrap();
    assert!(stand(p) != vorher, "{gut}");
    assert_eq!(p.back.len(), schritte + 1);
    assert_eq!(letzte_karte(p).unwrap().zustand, Zustand::Angenommen);
    p.fach_zuruecknehmen().unwrap();
    assert!(unveraendert(p), "Die Rücknahme stellt den Stand wieder her");
    vorschau
}
