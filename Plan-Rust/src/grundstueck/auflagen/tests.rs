//! LAND-04 · Abnahme nach `Test/LAND-04/Handrechnung.md`. Die Ortsregel ist
//! erfunden, ihre Zahlen gelten nirgends.
use super::pruefung::{pruefen, Pruefung};
use super::*;
use crate::agent::fachauftraege::probe;
use crate::app::Plan;
use crate::grundstueck::beispiel::{self, LAGE_A, LAGE_B, UEBERFAHRT};
use crate::rechnung::Akteur;
use crate::regelwerk::Vorgang as Regel;
use crate::wegsuche::grenzwert::Urteil;
use eframe::egui::Context;
use serde_json::json;

fn near(a: f64, b: f64, tol: f64) {
    assert!((a - b).abs() <= tol, "{a} ≠ {b} (±{tol})");
}
fn plan() -> Box<Plan> {
    let mut p = Box::new(Plan::new(&Context::default()));
    p.entry.open = false;
    p.konto.ohne_ki();
    p.doc = Default::default();
    p.book = Default::default();
    p.grundstueck_beispiel().unwrap();
    p
}
fn gerechnet(p: &Plan, lage: &str) -> Pruefung {
    pruefen(&p.book, &haus::finden(&p.doc, &p.book, lage).unwrap()).unwrap()
}
fn sperren(p: &Plan, lage: &str) -> Vec<String> {
    freigabe::sperren(&p.book, &gerechnet(p, lage))
}
fn tu(p: &mut Plan, v: Vorgang) -> R<Vec<String>> {
    p.grundstueck_anwenden(None, vec![Schritt::Auflagen(v)])
}
fn stand(p: &Plan) -> Option<Grundstueck> {
    p.book.site.grundstueck.as_deref().cloned()
}
fn ausnahme(auflage: &str, lage: &str, wert: Option<f64>, beleg: &str) -> Vorgang {
    Vorgang::Ausnahme(Ausnahme {
        auflage: auflage.into(),
        hauslage: lage.into(),
        unten: false,
        wert,
        angaben: regelwerk::Ausnahme { gegenstand: "Erfundener Testfall".into(), begruendung: "Erfundene Begründung".into(), beleg: beleg.into() },
        flurstuecke: vec![],
        entscheidung: entschieden(beleg),
    })
}
/// EUR-08: Zu einem Beleg gehört auch, wer wann entschieden hat.
pub(super) fn entschieden(beleg: &str) -> Option<Entscheidung> {
    (!beleg.is_empty()).then(|| Entscheidung { ergebnis: Ergebnis::Erteilt, durch: "Erfundene Behörde".into(), datum: "2026-11-20".into(), bescheid: None })
}
fn urteile(p: &Pruefung, rang: u8) -> Vec<&str> {
    p.befunde.iter().filter(|b| b.urteil.rang() == rang).map(|b| b.auflage.as_str()).collect()
}

/// Abnahme: zwei Hauslagen gegen das erfundene Profil.
#[test]
fn zwei_hauslagen_nach_handrechnung() {
    let p = plan();
    let (a, b) = (gerechnet(&p, LAGE_A), gerechnet(&p, LAGE_B));
    for (auflage, soll_a, soll_b, tol) in [
        ("Baulinie Süd", 0., 0., 1e-6),
        ("Baugrenze", 0., 30., 1e-3),
        ("Grenzabstand", 6., 2., 1e-6),
        ("Abstandsfläche", 0., 15.2, 1e-3),
        ("Gebäudehöhe", 5.95, 6.15, 1e-6),
        ("Wegerecht", 5., 5., 1e-6),
        ("Schutzstreifen Leitung", 3., 7., 1e-6),
        ("Grundflächenzahl", 100. / 1596., 100. / 1596., 1e-7),
        ("Geschossflächenzahl", 200. / 1596., 200. / 1596., 1e-7),
    ] {
        near(a.finden(auflage).unwrap().mass.unwrap(), soll_a, tol);
        near(b.finden(auflage).unwrap().mass.unwrap(), soll_b, tol);
    }
    assert_eq!(a.zahlen(), (0, 1), "{:?}", a.befunde);
    assert_eq!(b.zahlen(), (3, 1), "{:?}", b.befunde);
    assert_eq!(urteile(&b, 2), ["Baugrenze", "Grenzabstand", "Abstandsfläche"]);
    assert_eq!(urteile(&a, 1), [UEBERFAHRT]);
    assert_eq!(b.finden("Grenzabstand").unwrap().urteil, Urteil::Abweichung("es fehlen 1,25 m".into()));
    // Westwand mit Höhe und Tiefe der Abstandsfläche.
    let west = |q: &Pruefung| q.waende.iter().max_by(|x, y| x.tiefe.total_cmp(&y.tiefe)).unwrap().clone();
    let (wa, wb) = (west(&a), west(&b));
    near(wa.hoehe, 6.2, 1e-6);
    near(wa.tiefe, 3.41, 1e-6);
    near(wb.hoehe, 6.4, 1e-6);
    near(wb.tiefe, 3.52, 1e-6);
}

/// Abnahme: der Grenzkonflikt von Lage B im Schnitt.
#[test]
fn grenzkonflikt_im_schnitt() {
    let p = plan();
    let h = haus::finden(&p.doc, &p.book, LAGE_B).unwrap();
    let s = schnitt::schneiden(&p.book, &h, &gerechnet(&p, LAGE_B)).unwrap();
    near(s.ort[0], beispiel::xy(0., 13.)[0], 1e-4);
    near(s.ort[1], beispiel::xy(0., 13.)[1], 1e-4);
    near(s.richtung[0], -1., 1e-6);
    assert_eq!(s.haus.len(), 2);
    for t in &s.haus {
        near(t.von, -12., 1e-4);
        near(t.bis, -2., 1e-4);
    }
    near(s.haus[1].oben, 106.5, 1e-6);
    near(s.abstand.unwrap(), -3.25, 1e-9);
    let f = s.abstandsflaeche.unwrap();
    near(f[0], -2., 1e-4);
    near(f[1], 1.52, 1e-4);
    near(s.gelaende_bei(-2.).unwrap(), 100.1, 1e-4);
    assert_eq!(s.nachbarn.len(), 1);
    let n = &s.nachbarn[0];
    assert_eq!((n.name.as_str(), n.hoehensystem.as_str()), ("Nachbarhaus 200", "Musterhöhe"));
    near(n.von, 4., 1e-4);
    near(n.bis, 12., 1e-4);
    assert_eq!((n.hoehen.gelaende, n.hoehen.traufe, n.hoehen.oben), (Some(100.4), Some(106.4), Some(109.)));
    assert_eq!(s.drueben.as_deref(), Some("200"));
}

#[test]
fn unsichere_angaben_bleiben_offen() {
    let mut p = plan();
    let g = stand(&p).unwrap();
    let offen = |p: &Plan, n: &str| match &gerechnet(p, LAGE_A).finden(n).unwrap().urteil {
        Urteil::Offen(t) => t.clone(),
        u => panic!("{n}: {u:?}"),
    };
    let alt = |n: &str| g.auflagen.finden(n).unwrap().clone();
    for (name, aendern, text) in [
        ("Grenzabstand", (|a| a.wert = None) as fn(&mut Auflage), "fehlt"),
        ("Grenzabstand", |a| a.unsicher = "Fassung unklar".into(), "Fassung unklar"),
        ("Baugrenze", |a| a.herkunft = None, "Dokument"),
        ("Schutzstreifen Leitung", |a| a.verlauf.clear(), "Verlauf"),
        ("Gebäudehöhe", |a| a.bezug = None, "Höhenbezug"),
    ] {
        let mut a = alt(name);
        aendern(&mut a);
        tu(&mut p, Vorgang::Auflage(a)).unwrap();
        let t = offen(&p, name);
        assert!(t.contains(text), "{name}: {t}");
        assert!(sperren(&p, LAGE_A).iter().any(|s| s.contains(name) && s.contains("offen")));
        tu(&mut p, Vorgang::Auflage(alt(name))).unwrap();
    }
    // Ein geändertes Regelprofil entwertet alle seine Werte.
    p.book.regelwerk.profile[0].titel = "Anderer Titel".into();
    assert!(offen(&p, "Grenzabstand").contains("geändert"));
}

/// Abnahme: Eine unbelegte Ausnahme schließt die Freigabe aus.
#[test]
fn unbelegte_ausnahme_wirkt_nicht_und_sperrt() {
    let mut p = plan();
    tu(&mut p, Vorgang::Entfernen { name: UEBERFAHRT.into() }).unwrap();
    // Lage A hält alles ein. Ein Beispielprofil gibt trotzdem nichts frei.
    assert_eq!(gerechnet(&p, LAGE_A).zahlen(), (0, 0));
    assert!(!sperren(&p, LAGE_A).is_empty());
    assert!(p.auflagen_freigeben(LAGE_A, "Erika Muster", "Fachplanung", "2026-12-28").is_err());

    for n in ["Baugrenze", "Grenzabstand", "Abstandsfläche"] {
        let t = tu(&mut p, ausnahme(n, LAGE_B, Some(1.), "")).unwrap().join(" ");
        assert!(t.contains("ohne Beleg"), "{t}");
    }
    let b = gerechnet(&p, LAGE_B);
    assert_eq!(b.zahlen(), (3, 0));
    assert_eq!(b.finden("Grenzabstand").unwrap().ausnahme, Some(false));
    assert_eq!(sperren(&p, LAGE_B).iter().filter(|t| t.starts_with("Unbelegte Ausnahme")).count(), 3);
    // Ohne zugelassenen Wert genügt auch ein Beleg nicht.
    tu(&mut p, ausnahme("Grenzabstand", LAGE_B, None, "Erfundener Bescheid")).unwrap();
    assert!(sperren(&p, LAGE_B).iter().any(|t| t.contains("zugelassener Wert")));
    // Auch eine unnötige Ausnahme sperrt.
    tu(&mut p, ausnahme("Baulinie Süd", LAGE_A, Some(1.), "")).unwrap();
    assert_eq!(gerechnet(&p, LAGE_A).zahlen(), (0, 0));
    assert!(sperren(&p, LAGE_A).iter().any(|t| t.starts_with("Unbelegte Ausnahme von Baulinie Süd")));
}

/// Kopie des erfundenen Profils ohne Beispielkennzeichen, eingefroren und
/// freigegeben. Nur für diesen Test.
fn mit_freigegebenem_profil() -> Box<Plan> {
    let mut p = plan();
    let mut r = beispiel::regelwerk();
    // EUR-08: Zur Freigabe gehört auch eine Grundlage der Grenzen.
    r.profile.push(beispiel::kataster_grundlage());
    r.auswahl.insert("muster-kataster".into(), "2026".into());
    for profil in &mut r.profile {
        profil.beispiel = false;
        let inhalt = profil.inhalt();
        if let Some(v) = profil.pruefung.as_mut() {
            v.inhalt = inhalt;
        }
    }
    let mut g = beispiel::grundstueck().unwrap();
    for a in beispiel::auflagen(&r).unwrap().into_iter().filter(|a| a.name != UEBERFAHRT) {
        g.anwenden(Schritt::Auflagen(Vorgang::Auflage(a))).unwrap();
    }
    let grenzen = grundlagen::grenzen_binden(&r, "muster-kataster").unwrap();
    g.anwenden(Schritt::Auflagen(Vorgang::Grenzen(Some(grenzen)))).unwrap();
    p.book.regelwerk = r;
    p.book.site.grundstueck = Some(Box::new(g));
    let einfrieren = Regel::Einfrieren { bezeichnung: "Testfall".into(), datum: "2026-12-02".into(), durch: Akteur::Person { name: "Erika Muster".into() } };
    p.regelwerk_ausfuehren(&[einfrieren]).unwrap();
    p
}
fn regelstand_freigeben(p: &mut Plan) {
    let v = Regel::Freigeben { stand: 1, person: "Max Beispiel".into(), rolle: "Fachplanung".into(), datum: "2026-12-03".into(), vermerk: String::new() };
    p.regelwerk_ausfuehren(&[v]).unwrap();
}

/// PLN-12: Grundstück mit freigegebener Hauslage A, alles erfunden.
pub(crate) fn freigegebene_lage() -> Box<Plan> {
    let mut p = mit_freigegebenem_profil();
    regelstand_freigeben(&mut p);
    p.auflagen_freigeben(LAGE_A, "Erika Muster", "Fachplanung", "2026-12-28").unwrap();
    p
}

#[test]
fn belegte_ausnahme_freigabe_und_ihr_verfall() {
    let mut p = mit_freigegebenem_profil();
    for (n, w) in [("Baugrenze", 30.), ("Grenzabstand", 2.), ("Abstandsfläche", 16.)] {
        tu(&mut p, ausnahme(n, LAGE_B, Some(w), "Erfundener Bescheid vom 2026-11-20")).unwrap();
    }
    assert_eq!(gerechnet(&p, LAGE_B).zahlen(), (0, 0));
    // Ohne freigegebenen Regelstand bleibt die Lage gesperrt.
    assert!(sperren(&p, LAGE_B).iter().any(|t| t.contains("Regelstand")));
    regelstand_freigeben(&mut p);
    assert_eq!(sperren(&p, LAGE_B), Vec::<String>::new());
    assert!(p.auflagen_freigeben(LAGE_B, "", "Fachplanung", "2026-12-28").is_err());
    let schritte = p.back.len();
    p.auflagen_freigeben(LAGE_B, "Erika Muster", "Fachplanung", "2026-12-28").unwrap();
    assert_eq!(p.back.len(), schritte + 1);
    let gilt = |p: &Plan| {
        let h = haus::finden(&p.doc, &p.book, LAGE_B).unwrap();
        freigabe::gilt(&p.book, &h, &pruefen(&p.book, &h).unwrap()).is_some()
    };
    assert!(gilt(&p));

    // Speichern und Laden erhalten die Freigabe.
    let text = serde_json::to_string(&p.book).unwrap();
    let frei = p.book.clone();
    p.book = serde_json::from_str(&text).unwrap();
    assert!(p.book == frei && gilt(&p));

    // Haus um 10 cm verschoben: Die Freigabe gilt nicht mehr.
    let g = p.book.site.grundstueck.clone();
    p.book.site = beispiel::standort(2.1).unwrap();
    p.book.site.grundstueck = g;
    assert!(!gilt(&p));
    p.book = frei;
    assert!(gilt(&p));
    // Auch eine geänderte Auflage hebt sie auf.
    let mut a = stand(&p).unwrap().auflagen.finden("Gebäudehöhe").unwrap().clone();
    a.wert.as_mut().unwrap().wert = 9.;
    tu(&mut p, Vorgang::Auflage(a)).unwrap();
    assert!(!gilt(&p));
    p.history(false);
    assert!(gilt(&p));
    p.history(false);
    assert!(!gilt(&p));
}

#[test]
fn baugrundstueck_aus_entwurf_wird_nicht_freigegeben() {
    let mut p = mit_freigegebenem_profil();
    regelstand_freigeben(&mut p);
    assert_eq!(sperren(&p, LAGE_A), Vec::<String>::new());
    p.grundstueck_anwenden(None, vec![beispiel::verbinden()]).unwrap();
    // Gleiche Fläche, gleiches Ergebnis, aber kein amtlicher Bestand.
    assert_eq!(gerechnet(&p, LAGE_A).zahlen(), (0, 0));
    assert!(sperren(&p, LAGE_A).iter().any(|t| t.contains("Entwurf: V1")));
}

#[test]
fn eingaben_werden_geprueft_und_zurueckgenommen() {
    let mut p = plan();
    let vorher = stand(&p);
    let schritte = p.back.len();
    let g = vorher.clone().unwrap();
    let mut a = g.auflagen.finden("Baugrenze").unwrap().clone();
    a.geschlossen = false;
    assert!(tu(&mut p, Vorgang::Auflage(a)).is_err());
    let mut a = g.auflagen.finden("Grenzabstand").unwrap().clone();
    a.verlauf = vec![beispiel::xy(0., 0.), beispiel::xy(1., 0.)];
    assert!(tu(&mut p, Vorgang::Auflage(a)).is_err());
    assert!(tu(&mut p, Vorgang::Entfernen { name: "Fehlt".into() }).is_err());
    assert!(tu(&mut p, Vorgang::Baugrundstueck(vec!["999".into()])).is_err());
    assert!(tu(&mut p, ausnahme("Fehlt", LAGE_A, None, "")).is_err());
    assert_eq!((stand(&p), p.back.len()), (vorher.clone(), schritte));

    // Eine Auflage samt Ausnahme zu entfernen ist ein Schritt.
    tu(&mut p, ausnahme("Baugrenze", LAGE_B, None, "")).unwrap();
    let mit = stand(&p);
    tu(&mut p, Vorgang::Entfernen { name: "Baugrenze".into() }).unwrap();
    assert!(stand(&p).unwrap().auflagen.ausnahmen.is_empty());
    p.history(false);
    assert_eq!(stand(&p), mit);
    p.history(false);
    assert_eq!(stand(&p), vorher);
}

#[test]
fn agent_traegt_auflagen_ein_und_belegt_keine_ausnahme() {
    let fach = &crate::grundstueck::fachauftrag::AUFLAGEN;
    let mut p = plan();
    let gut = json!({
        "vorgang": "auflage_setzen", "name": "Grenzabstand", "art": "grenzabstand", "wert": 1.5,
        "fundstelle": "Erfundene Ortsregel, Abschnitt 9", "stand": "2026", "profil": "muster-ortsregel",
    });
    let mut unbekannt = gut.clone();
    unbekannt["profil"] = json!("fehlt");
    let v = probe::ablauf(&mut p, &probe::Fall { fach, gut: gut.clone(), unbekannt, stand });
    // Die Vorschau nennt die Wirkung auf die Hauslage.
    assert!(v.aenderungen.iter().any(|z| z.titel == LAGE_B && z.nachher.as_deref() == Some("2 Abweichungen, 1 offen")), "{v:?}");
    let mut ohne = gut;
    ohne.as_object_mut().unwrap().remove("fundstelle");
    let vormerken = json!({"vorgang": "ausnahme_vormerken", "auflage": "Baugrenze", "hauslage": LAGE_B, "gegenstand": "Überstand", "begruendung": "Zufahrt"});
    probe::operation(&mut p, fach, &vormerken, Some((ohne, "Fundstelle")), stand);

    // Der Agent kann eine Ausnahme nur vormerken.
    (fach.ausfuehren)(&mut p, &vormerken.to_string()).unwrap();
    assert!(!stand(&p).unwrap().auflagen.ausnahmen[0].belegt());
    let mut mit_beleg = vormerken;
    mit_beleg["beleg"] = json!("Bescheid");
    assert!((fach.ausfuehren)(&mut p, &mit_beleg.to_string()).is_err());
    assert!((fach.ausfuehren)(&mut p, &json!({"vorgang": "freigeben", "hauslage": LAGE_A}).to_string()).is_err());

    let frage = json!({"vorgang": "pruefen", "hauslage": LAGE_B}).to_string();
    let v = (fach.vorschau)(&p, &frage).unwrap();
    assert!(v.auskunft && v.aenderungen.iter().any(|z| z.titel == "Freigabe" && z.nachher.as_deref().is_some_and(|t| t.contains("gesperrt"))), "{v:?}");
    assert!((fach.ausfuehren)(&mut p, &frage).is_err());
}
