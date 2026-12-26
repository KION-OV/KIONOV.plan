//! KI-10 · Der Fachauftrag nutzt dieselbe Fachoperation wie das Fenster.
//! Es läuft kein Sprachmodell, die Antworten stehen im Test.
use super::{
    tests::{angabe, freigeben, gelesen, plan, setzen, stand, vollstaendig, Q},
    *,
};
use crate::{
    agent::fachauftraege::{
        probe::{ablauf, operation, Fall},
        Vorschau,
    },
    app::Plan,
};
use serde_json::{json, Value};

const BLATT: &str = "Synthetisches Blatt 7";

fn fuehre_aus(p: &mut Plan, auftrag: &Value) -> R<String> {
    (FACHAUFTRAG.ausfuehren)(p, &auftrag.to_string())
}
fn vorschau(p: &Plan, auftrag: &Value) -> R<Vorschau> {
    (FACHAUFTRAG.vorschau)(p, &auftrag.to_string())
}
fn band() -> Value {
    json!({"vorgang": "abdichtung", "teil": 10, "angabe": {"innen": {"laibung": {
        "bezeichnung": "Probeband", "breite": 100, "auf_rahmen": 30, "auf_bauteil": 50, "quelle": BLATT}}}})
}
fn mittel() -> Value {
    json!({"vorgang": "befestigung", "teil": 10, "angabe": {
        "mittel": {"laibung": {"bezeichnung": "Rahmendübel", "achse": 50, "quelle": BLATT}},
        "sonnenschutz": {"wartung": "aussen", "quelle": BLATT}}})
}

#[test]
fn fachauftrag_durchlaeuft_vorschau_uebernahme_und_ruecknahme() {
    let mut unbekannt = band();
    unbekannt["teil"] = json!(999);
    let fall = Fall { fach: &FACHAUFTRAG, gut: band(), unbekannt, stand: |p| p.book.anschlussdetails.clone() };
    let v = ablauf(&mut plan(), &fall);
    assert_eq!(v.betroffen, ["Fenster F-10", "Dämmung und Abdichtung"]);
    assert!(v.unsicher.iter().any(|t| t.contains(BLATT)), "{:?}", v.unsicher);
}

#[test]
fn beide_pakete_brauchen_eine_quelle_und_lassen_sich_zuruecknehmen() {
    let mut p = plan();
    // Das vollständige Band klärt einen Punkt. Die Befestigung ersetzt „nicht
    // festgelegt“ durch „Angaben fehlen“: Die Zahl bleibt, der neue Punkt steht
    // im Wortlaut in der Vorschau.
    let neu = "Danach zu klären: Offen: Angaben fehlen: Eckabstand, größter Abstand, Randabstand, Verankerungstiefe.";
    for (gut, feld, zahl, punkt) in [
        (band(), ["innen", "laibung"], Some(-1), None),
        (mittel(), ["mittel", "laibung"], None, Some(neu)),
    ] {
        let mut ohne = gut.clone();
        ohne["angabe"][feld[0]][feld[1]].as_object_mut().unwrap().remove("quelle");
        let v = operation(&mut p, &FACHAUFTRAG, &gut, Some((ohne, "Die Quelle fehlt")), |p| {
            p.book.anschlussdetails.clone()
        });
        let anzahl = |t: &Option<String>| t.as_ref().unwrap().parse::<i32>().unwrap();
        let zeilen: Vec<_> = v.aenderungen.iter().filter(|z| z.titel.starts_with("Offene Punkte")).collect();
        let differenz: Vec<_> = zeilen.iter().map(|z| anzahl(&z.nachher) - anzahl(&z.vorher)).collect();
        assert_eq!(differenz, Vec::from_iter(zahl), "{:#?}", v.aenderungen);
        let klaeren: Vec<_> = v.unsicher.iter().filter(|t| t.starts_with("Danach zu klären")).collect();
        assert_eq!(klaeren, Vec::from_iter(punkt), "{:#?}", v.unsicher);
    }
}

#[test]
fn hand_und_agent_haben_dieselbe_wirkung() {
    let (mut hand, mut agent) = (plan(), plan());
    let b = Band {
        bezeichnung: "Probeband".into(),
        breite: Some(100.),
        auf_rahmen: Some(30.),
        auf_bauteil: Some(50.),
        quelle: BLATT.into(),
    };
    let a = Abdichtung { innen: BTreeMap::from([(Anschluss::Laibung, b)]), ..Abdichtung::default() };
    let von_hand = hand.anschlussdetail(&setzen(&hand, a)).unwrap();
    assert_eq!(fuehre_aus(&mut agent, &band()).unwrap(), von_hand);
    assert_eq!(agent.book.anschlussdetails, hand.book.anschlussdetails);

    let m = Mittel {
        bezeichnung: "Rahmendübel".into(),
        achse: Some(50.),
        quelle: BLATT.into(),
        ..Mittel::default()
    };
    let befestigung = Befestigung {
        mittel: BTreeMap::from([(Anschluss::Laibung, m)]),
        sonnenschutz: Sonnenschutz {
            wartung: Some(Wartungsseite::Aussen),
            quelle: BLATT.into(),
            ..Sonnenschutz::default()
        },
        ..Befestigung::default()
    };
    let befehl = Befehl::Befestigung { teil: 10, stand: gelesen(&hand).0.stand(), befestigung };
    hand.anschlussdetail(&befehl).unwrap();
    fuehre_aus(&mut agent, &mittel()).unwrap();
    assert_eq!(agent.book.anschlussdetails, hand.book.anschlussdetails);

    let weg = json!({"vorgang": "entfernen", "teil": 10, "paket": "abdichtung"});
    fuehre_aus(&mut agent, &weg).unwrap();
    hand.anschlussdetail(&Befehl::Zuruecksetzen { teil: 10, paket: Paket::Abdichtung }).unwrap();
    assert_eq!(agent.book.anschlussdetails, hand.book.anschlussdetails);
    assert!(gelesen(&agent).1.abdichtung.leer() && !gelesen(&agent).1.befestigung.leer());
}

#[test]
fn teilangaben_lassen_den_uebrigen_bestand_stehen() {
    let mut p = plan();
    p.anschlussdetail(&setzen(&p, vollstaendig())).unwrap();
    let auftrag = json!({"vorgang": "abdichtung", "teil": 10,
        "angabe": {"innen": {"laibung": {"breite": 120, "quelle": BLATT}}, "schwelle": null},
        "loeschen": ["fugendaemmung", "aussen.sturz"]});
    let v = vorschau(&p, &auftrag).unwrap();
    assert_eq!(gelesen(&p).1.abdichtung, vollstaendig(), "Die Vorschau ändert nichts");
    let zeile = |titel: &str| v.aenderungen.iter().find(|z| z.titel == titel).unwrap_or_else(|| panic!("{titel}"));
    let breite = zeile("Innere Abdichtung · Laibung · Breite");
    assert_eq!((breite.vorher.as_deref(), breite.nachher.as_deref()), (Some("100 mm"), Some("120 mm")));
    assert_eq!(zeile("Dämmung der Fuge · Festlegung").nachher, None);

    fuehre_aus(&mut p, &auftrag).unwrap();
    let mut soll = vollstaendig();
    let b = soll.innen.get_mut(&Anschluss::Laibung).unwrap();
    (b.breite, b.quelle) = (Some(120.), BLATT.into());
    soll.fugendaemmung = Angabe::default();
    soll.aussen.remove(&Anschluss::Sturz);
    assert_eq!(gelesen(&p).1.abdichtung, soll);
    // Ein zweites Mal ändert sich nichts, und Fehlendes lässt sich nicht löschen.
    let nochmal = json!({"vorgang": "abdichtung", "teil": 10, "angabe": auftrag["angabe"]});
    assert!(vorschau(&p, &nochmal).unwrap_err().contains("Keine Änderung"));
    let e = vorschau(&p, &auftrag).unwrap_err();
    assert!(e.contains("„fugendaemmung“ ist nicht eingetragen"), "{e}");
}

#[test]
fn leere_quelle_bleibt_ein_offener_punkt() {
    let mut p = plan();
    let mut auftrag = band();
    auftrag["angabe"]["innen"]["laibung"]["quelle"] = json!("");
    let v = vorschau(&p, &auftrag).unwrap();
    assert!(v.unsicher.iter().any(|t| t.starts_with("Innere Abdichtung · Laibung: ohne Quelle")), "{:?}", v.unsicher);
    assert!(!v.unsicher.iter().any(|t| t.contains("stammt aus dem Auftrag")));
    fuehre_aus(&mut p, &auftrag).unwrap();
    let (g, d) = gelesen(&p);
    let sperren = verlauf::ableiten(&g, &d.abdichtung, Anschluss::Laibung).sperren(&d.abdichtung);
    assert!(sperren.iter().any(|t| t.ends_with("Angaben fehlen: Quelle.")), "{sperren:?}");
}

#[test]
fn unvollstaendige_und_ungueltige_auftraege_werden_abgewiesen() {
    let p = plan();
    let abdichtung = |angabe: Value| json!({"vorgang": "abdichtung", "teil": 10, "angabe": angabe});
    let faelle = [
        (json!({"vorgang": "abdichtung", "teil": 10}), "nennt keine Angabe"),
        (json!({"vorgang": "abdichtung", "angabe": {}}), "teil"),
        (json!({"vorgang": "entfernen", "teil": 10, "paket": "befestigung"}), "nichts eingegeben"),
        (abdichtung(json!({"dampfsperre": {"text": "Folie", "quelle": Q}})), "dampfsperre"),
        (abdichtung(json!({"innen": {"sockel": {"breite": 100, "quelle": Q}}})), "Sockel"),
        (abdichtung(json!({"innen": {"laibung": {"breite": "breit", "quelle": Q}}})), "nicht lesbar"),
        (abdichtung(json!({"innen": {"laibung": {"breite": 5000, "quelle": Q}}})), "Breite"),
        (abdichtung(json!({"schwelle": {"text": "Konsole"}})), "Unterer Anschluss: Die Quelle fehlt"),
        // Freigeben ist kein Vorgang des Fachauftrags.
        (json!({"vorgang": "freigeben", "teil": 10, "paket": "abdichtung", "name": "Probe Person"}), "freigeben"),
    ];
    for (auftrag, soll) in faelle {
        let e = vorschau(&p, &auftrag).unwrap_err();
        assert!(e.contains(soll), "{auftrag}: {e}");
    }
    assert!(p.book.anschlussdetails.is_empty());
}

#[test]
fn geaenderte_angaben_machen_die_freigabe_veraltet() {
    let mut p = plan();
    p.anschlussdetail(&setzen(&p, vollstaendig())).unwrap();
    for a in [Anschluss::Laibung, Anschluss::Fensterbank] {
        let (g, d) = gelesen(&p);
        let neuer = verlauf::ableiten(&g, &d.abdichtung, a).stand;
        p.anschlussdetail(&freigeben(neuer, a)).unwrap();
    }
    let auftrag = json!({"vorgang": "abdichtung", "teil": 10,
        "angabe": {"innen": {"laibung": {"breite": 120, "quelle": BLATT}}}});
    let v = vorschau(&p, &auftrag).unwrap();
    let frei: Vec<_> = v.aenderungen.iter().filter(|z| z.titel.starts_with("Freigabe")).collect();
    assert_eq!(frei.len(), 1, "{frei:?}");
    assert_eq!(frei[0].titel, "Freigabe · Dämmung und Abdichtung · Laibung");
    assert_eq!((frei[0].vorher.as_deref(), frei[0].nachher.as_deref()), (Some("gültig"), Some("veraltet")));
    assert!(!format!("{v:?}").contains("Probe Person"), "Namen bleiben im Projekt");

    fuehre_aus(&mut p, &auftrag).unwrap();
    assert_eq!(stand(&p, Anschluss::Laibung), Freigabestand::Veraltet("Probe Person".into()));
    assert_eq!(stand(&p, Anschluss::Fensterbank), Freigabestand::Gueltig("Probe Person".into()));
    p.history(false);
    assert_eq!(stand(&p, Anschluss::Laibung), Freigabestand::Gueltig("Probe Person".into()));
}

#[test]
fn auszug_nennt_masse_und_offene_punkte_ohne_belege_und_namen() {
    let mut p = plan();
    let a = Abdichtung { schwelle: angabe("Winkel"), ..vollstaendig() };
    p.anschlussdetail(&setzen(&p, a)).unwrap();
    let (g, d) = gelesen(&p);
    let neuer = verlauf::ableiten(&g, &d.abdichtung, Anschluss::Laibung).stand;
    p.anschlussdetail(&freigeben(neuer, Anschluss::Laibung)).unwrap();
    let daten = (FACHAUFTRAG.auszug)(&p).unwrap();
    let text = daten.to_string();
    for fehlt in [Q, "Beleg 1", "Probe Person", p.book.meta.uid.as_str()] {
        assert!(fehlt.is_empty() || !text.contains(fehlt), "{fehlt}: {text}");
    }
    let o = &daten["oeffnungen"][0];
    assert_eq!((&o["teil"], &o["name"]), (&json!(10), &json!("F-10")));
    assert_eq!(o["abdichtung"]["innen"]["laibung"]["breite"], 100.);
    assert!(text.contains("Die Befestigung des Rahmens ist nicht festgelegt."), "{text}");

    // Ohne Öffnung in einer Außenwand gibt es nichts zu bearbeiten.
    let mut doc = p.doc.clone();
    doc.items.retain(|i| !i.kind.is_opening());
    p.load_project(doc, Book::default(), "Ohne Öffnung");
    assert!((FACHAUFTRAG.auszug)(&p).unwrap_err().contains("Außenwand"));
}
