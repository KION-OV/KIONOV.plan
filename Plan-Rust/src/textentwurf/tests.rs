//! KI-08 · Abnahme. Sollwerte und Rechenweg stehen in
//! `Test/KI-08/Handrechnung.md` und wurden vor dem ersten Vergleich
//! festgelegt. Es läuft kein Sprachmodell, alle Antworten sind erfunden.
use super::{
    bauen::{varianten, variante, Fertig},
    bilanz::Himmel,
    grundriss::{entwerfen, Typ},
    uebernahme::Umfang,
    *,
};
use crate::{
    agent::fachauftraege::probe::{ablauf, antwort, letzte_karte, Fall},
    baukoerper::dach::daecher,
    detail::{decode, encode},
    kern::Kind,
    mitrechnung::{
        entscheidung::{
            lauf,
            vergleich::{Lage, FAECHER},
        },
        rechner, Abbruch, Modellstand,
    },
    phasen::varianten as register,
    rahmen::agent::Rolle,
    referenzgebaeude::{leer, zeichnen},
};
use eframe::egui::Context;
use serde_json::json;

const TEXT: &str = "Mehrfamilienhaus mit sechs Wohnungen, zwei davon barrierefrei, Hanglage, Holzbau";

fn lesen(text: &str) -> Verstaendnis {
    Verstaendnis::neu(text, &Angaben::default(), &Angaben::default()).unwrap_or_else(|e| panic!("{text}: {e}"))
}
fn nah(ist: f64, soll: f64, was: &str) {
    assert!((ist - soll).abs() < 0.02, "{was}: ist {ist:.3}, soll {soll:.3}");
}
/// Alles, was eine Rücknahme wiederherstellen muss. Der Gesprächsverlauf mit
/// dem KI-Agenten gehört nicht dazu.
fn stand(p: &Plan) -> String {
    let mut v: serde_json::Value = serde_json::from_str(&encode(&p.doc, &p.book)).unwrap();
    v["cad_ng"].as_object_mut().unwrap().remove("agent");
    v.to_string()
}

// ---- Verstehen und Annehmen ----

#[test]
fn verstanden_und_angenommen_sind_getrennt() {
    let v = lesen(TEXT);
    let w = &v.werte;
    assert_eq!((w.wohnungen, w.barrierefrei, w.zimmer, w.wohnflaeche), (6, 2, 3, 75.));
    assert_eq!((w.gelaende, w.bauweise), (Gelaende::Hang, Bauweise::Holz));
    assert_eq!((w.geschosse, w.dach, w.keller, w.aufzug, w.balkone), (None, None, true, false, true));
    let genannt: Vec<Feld> = v.herkunft.iter().filter(|(_, h)| !h.angenommen()).map(|(f, _)| *f).collect();
    assert_eq!(genannt, [Feld::Wohnungen, Feld::Barrierefrei, Feld::Gelaende, Feld::Bauweise]);
    assert_eq!(v.annahmen().count(), 7);
    assert_eq!(v.herkunft.len(), Feld::ALLE.len(), "Jede Angabe hat eine Herkunft");
    assert_eq!(v.herkunft[&Feld::Wohnungen].text(), "Aus dem Text: „sechs Wohnungen“");
    assert!(v.herkunft[&Feld::Zimmer].text().starts_with("Annahme: "));
}

#[test]
fn person_geht_vor_agent_und_agent_vor_dem_lesen() {
    let person = Angaben { zimmer: Some(4), ..Default::default() };
    let agent = Angaben { wohnungen: Some(6), zimmer: Some(2), aufzug: Some(true), ..Default::default() };
    let v = Verstaendnis::neu(TEXT, &person, &agent).unwrap();
    assert_eq!((v.werte.wohnungen, v.werte.zimmer, v.werte.aufzug), (6, 4, true));
    // Die Annahme zur Fläche folgt der geänderten Zimmerzahl.
    assert_eq!(v.werte.wohnflaeche, 95.);
    assert_eq!(v.herkunft[&Feld::Wohnungen], Herkunft::Text("sechs Wohnungen".into()));
    assert_eq!(v.herkunft[&Feld::Zimmer], Herkunft::Geaendert);
    // Was der Agent nennt und der Text nicht hergibt, bleibt eine Annahme.
    assert_eq!(v.herkunft[&Feld::Aufzug], Herkunft::Agent);
    assert!(v.herkunft[&Feld::Aufzug].angenommen());
}

#[test]
fn unmoegliches_wird_vor_dem_entwurf_gemeldet() {
    let f = |text: &str| Verstaendnis::neu(text, &Angaben::default(), &Angaben::default()).unwrap_err();
    assert!(f(" ").contains("beschreiben"));
    assert!(f("Hotel mit 40 Betten").contains("kein Mehrfamilienhaus"));
    assert!(f("Mehrfamilienhaus mit 60 Wohnungen").contains("2 bis 24"));
    assert!(f("Mehrfamilienhaus mit 4 Wohnungen, 6 Geschosse").contains("füllen keine"));
    assert!(f("Mehrfamilienhaus mit 4 Wohnungen, 5 davon barrierefrei").contains("nicht 5"));
    assert!(f(&"Wohnung ".repeat(300)).contains("kürzen"));
    let v = lesen("Mehrfamilienhaus mit 20 Wohnungen auf einem Geschoss");
    let v = Verstaendnis { werte: Werte { geschosse: Some(1), ..v.werte }, ..v };
    assert!(entwerfen(Typ::Spaenner, &v).unwrap_err().contains("Mehr Geschosse"));
    assert!(entwerfen(Typ::Riegel, &v).unwrap_err().contains("Mehr Geschosse"));
}

// ---- Zwei Gebäude aus demselben Text ----

/// Vollständigkeit: jeder geplante Raum ist geschlossen und benannt.
fn vollstaendig(f: &Fertig) {
    let (e, b) = (&f.entwurf, &f.book);
    let h = b.house.as_ref().expect("Haus");
    assert_eq!(h.levels.len(), e.geschosse.len(), "{}", e.name);
    h.check(&f.doc).unwrap();
    let r = crate::einheiten::rechnen(&f.doc, b);
    for (ix, g) in e.geschosse.iter().enumerate() {
        let d = h.doc(&f.doc, ix);
        let wo = format!("{} · {}", e.name, e.geschossname(ix));
        assert_eq!(d.items.iter().filter(|i| i.kind.is_opening()).count(), g.loecher.len(), "{wo}");
        let mut soll: Vec<&str> = g.raeume.iter().map(|q| q.nummer.as_str()).collect();
        let mut ist: Vec<&str> = r.raeume.iter().filter(|q| q.ebene == ix).map(|q| q.nummer.as_str()).collect();
        soll.sort();
        ist.sort();
        assert_eq!(ist, soll, "{wo}");
    }
    assert_eq!(e.wohnungen.len(), e.werte.wohnungen);
    assert_eq!(b.einheiten.liste.len(), e.werte.wohnungen);
    assert_eq!(e.wohnungen.iter().filter(|w| w.barrierefrei).count(), e.werte.barrierefrei);
    assert_eq!(b.barrierefrei.liste.len(), 3 * e.werte.barrierefrei);
    assert_eq!(daecher(b).len(), 1);
    assert_eq!(h.stairs.len(), (h.levels.len() - 1) * e.treppen.len());
    assert_eq!(b.erschliessung.is_empty(), e.aufzuege.is_empty() || h.levels.len() < 2);
    for w in &f.bilanz.wohnungen {
        assert_eq!(w.zimmer, w.zimmer_soll, "{} · Wohnung {}", e.name, w.nummer);
    }
    for l in &f.bilanz.licht {
        assert!(l.genug(), "{} · {} {}: {:.3}", e.name, l.nummer, l.name, l.anteil());
    }
    // Gleiche Datei nach dem Speichern und Öffnen.
    let (d, c) = decode(encode(&f.doc, b).as_bytes()).unwrap();
    assert!(d == f.doc && c.house == b.house && c.einheiten == b.einheiten);
}

#[test]
fn derselbe_text_ergibt_zwei_verschiedene_haeuser() {
    let alle = varianten(&lesen(TEXT)).unwrap();
    assert_eq!(alle.len(), 2);
    alle.iter().for_each(vollstaendig);
    let [a, b] = &alle[..] else { unreachable!() };

    // Test/KI-08/Handrechnung.md, Abschnitt 2 und 3.
    assert_eq!((a.entwurf.anzahl_geschosse(), a.entwurf.eingang), (4, 1));
    nah(a.entwurf.breite, 18.1, "Breite A");
    nah(a.entwurf.tiefe, 11.2, "Tiefe A");
    assert_eq!((b.entwurf.anzahl_geschosse(), b.entwurf.eingang), (2, 1));
    nah(b.entwurf.breite, 39.4, "Breite B");
    nah(b.entwurf.tiefe, 9.4, "Tiefe B");
    let raum = |f: &Fertig, nummer: &str| {
        let l = crate::einheiten::rechnen(&f.doc, &f.book);
        l.raeume.iter().find(|r| r.nummer == nummer).unwrap_or_else(|| panic!("{nummer} fehlt")).flaeche
    };
    for (nummer, soll) in
        [("1.1.01", 7.669), ("1.1.02", 28.802), ("1.1.03", 15.091), ("1.1.04", 13.508), ("1.1.05", 7.939), ("1.1.06", 2.058)]
    {
        nah(raum(a, nummer), soll, nummer);
    }
    for (nummer, soll) in
        [("0.2.01", 15.205), ("0.2.02", 21.157), ("0.2.03", 13.581), ("0.2.04", 16.441), ("0.2.05", 5.348), ("0.2.06", 3.359)]
    {
        nah(raum(b, nummer), soll, nummer);
    }
    for w in &a.bilanz.wohnungen {
        nah(w.ist, 75.067, &w.nummer);
    }
    for w in &b.bilanz.wohnungen {
        // Die östliche Wohnung grenzt an die dickere Außenwand.
        nah(w.ist, if w.nummer.ends_with(".3") { 74.536 } else { 75.091 }, &w.nummer);
    }
    // Bruttofläche über die Außenkanten, je Geschoss gleich.
    nah(a.bilanz.brutto.unwrap(), 4. * 18.5 * 11.6, "Bruttofläche A");
    nah(b.bilanz.brutto.unwrap(), 2. * 39.8 * 9.8, "Bruttofläche B");

    // Wohnen in A: Hebeschiebetür 2,51 × 2,26 auf 28,802 m².
    let licht = |f: &Fertig, n: &str| f.bilanz.licht.iter().find(|l| l.nummer == n).unwrap().clone();
    let l = licht(a, "1.1.02");
    nah(l.fenster, 5.673, "Fenster Wohnen A");
    assert_eq!(l.himmel, [Himmel::Sued]);
    assert_eq!(licht(a, "1.1.03").himmel, [Himmel::Nord]);
    // In B liegen alle Aufenthaltsräume im Süden.
    assert!(b.bilanz.licht.iter().all(|l| l.himmel == [Himmel::Sued]));

    // Der Entwurf nennt den angenommenen Deckenbaustoff und was am Dach fehlt.
    assert!(alle.iter().all(|f| f.entwurf.hinweise.iter().any(|h| h.contains("Decken aus Stahlbeton"))));
    assert!(a.entwurf.hinweise.iter().any(|h| h.contains("5,6 m") && h.contains("Pfette")), "{:?}", a.entwurf.hinweise);
    assert!(!b.entwurf.hinweise.iter().any(|h| h.contains("Pfette")));

    // Holzwände über dem Gelände, Decken aus Stahlbeton, Hang um ein Geschoss.
    for f in &alle {
        let h = f.book.house.as_ref().unwrap();
        for ix in 0..h.levels.len() {
            assert!(h.levels[ix].plate.holz.is_none(), "{} {ix}", f.entwurf.name);
        }
        let aussen = |ix: usize| {
            let id = h.doc(&f.doc, ix).items.iter().find(|i| i.kind == Kind::Wall).unwrap().id;
            f.book.walls[&id].clone()
        };
        assert!(!aussen(0).wood && aussen(1).wood);
        // Vor der Nordseite liegt das Gelände 15 cm unter dem Eingang, vor
        // der Südseite 15 cm unter dem Geschoss darunter.
        let ort = |y: f64| crate::kern::Pt::new(f.entwurf.breite / 2., y);
        let hoehen = f.book.site.stock_heights(&[ort(-1.), ort(f.entwurf.tiefe + 1.)]).unwrap();
        nah(hoehen[0], h.z(1) - 0.15, "Gelände im Norden");
        nah(hoehen[1], h.z(0) - 0.15, "Gelände im Süden");
    }
}

#[test]
fn barrierefreie_wohnungen_liegen_am_eingang() {
    for t in Typ::ALLE {
        let e = entwerfen(t, &lesen(TEXT)).unwrap();
        assert!(e.wohnungen.iter().filter(|w| w.barrierefrei).all(|w| w.geschoss == e.eingang), "{}", e.name);
    }
    // Fünf passen dort nicht. Dann gehört ein Aufzug zu den Annahmen.
    let v = lesen("Haus mit sechs Wohnungen, fünf davon barrierefrei");
    assert!(v.werte.aufzug && v.herkunft[&Feld::Aufzug].angenommen());
    let v = lesen("Haus mit sechs Wohnungen, fünf davon barrierefrei, ohne Aufzug");
    let e = entwerfen(Typ::Spaenner, &v).unwrap();
    assert!(e.hinweise.iter().any(|h| h.contains("nur über die Treppe")), "{:?}", e.hinweise);
    let v = lesen("Haus mit sechs Wohnungen am Hang, ohne Keller");
    let e = entwerfen(Typ::Spaenner, &v).unwrap();
    assert!(e.eingang == 0 && e.hinweise.iter().any(|h| h.contains("über dem Gelände")), "{:?}", e.hinweise);
}

/// Unterschiedliche Beschreibungen, jede in beiden Gebäudearten.
fn bauen_und_pruefen(texte: &[&str]) {
    for text in texte {
        let v = lesen(text);
        for t in Typ::ALLE {
            vollstaendig(&variante(t, &v).unwrap_or_else(|e| panic!("{text}: {e}")));
        }
    }
}
#[test]
fn kleine_haeuser() {
    bauen_und_pruefen(&[
        "Zweifamilienhaus mit 2 Zimmern je Wohnung, Ziegel, Walmdach, ebenes Grundstück",
        "Wohnhaus mit drei Wohnungen, je 95 m², vier Zimmer, Stahlbeton, Pultdach, mit Keller",
    ]);
}
#[test]
fn haus_mit_aufzug_und_keller() {
    bauen_und_pruefen(&["Haus mit 8 Wohnungen, alle barrierefrei, mit Lift und Keller, Mauerwerk, Satteldach"]);
}
#[test]
fn grosse_wohnungen_am_hang() {
    bauen_und_pruefen(&["Mehrfamilienhaus mit vier 5-Zimmer-Wohnungen am Hang, Holzbau, Flachdach, ohne Balkone"]);
}
#[test]
fn langes_haus_mit_zwei_treppen() {
    bauen_und_pruefen(&["Wohnanlage mit 11 Wohnungen auf drei Etagen, Massivbau"]);
}

// ---- Ablegen, vergleichen, übernehmen, zurücknehmen ----

#[test]
fn ablegen_ganz_uebernehmen_und_zurueck() {
    let mut p = leer("KI-08");
    let anfang = stand(&p);
    let fertig = varianten(&lesen(TEXT)).unwrap();
    let schritte = p.back.len();
    let abgelegt = p.textentwurf_ablegen(&fertig).unwrap();
    assert_eq!(p.back.len(), schritte + 1, "Beide Varianten sind ein Schritt");
    assert!(p.doc.items.is_empty() && p.book.house.is_none(), "Der Entwurf ist unverändert");
    assert_eq!(register::liste(&p.book).len(), 2);
    let mit_varianten = stand(&p);

    for (i, (nummer, _)) in abgelegt.iter().enumerate() {
        p.variante_uebernehmen(*nummer).unwrap();
        assert_eq!(p.back.len(), schritte + 2);
        let f = &fertig[i];
        assert!(p.doc == f.doc && p.book.house == f.book.house);
        assert!(p.book.einheiten == f.book.einheiten && p.book.barrierefrei == f.book.barrierefrei);
        assert!(p.book.balkone == f.book.balkone && p.book.volumes == f.book.volumes);
        // Danach geht es von Hand weiter.
        let id = p.doc.items.iter().find(|i| i.kind == Kind::Window).unwrap().id;
        crate::oeffnung::Auftrag::Entfernen { id }.ausfuehren(&mut p).unwrap();
        p.history(false);
        p.history(false);
        assert_eq!(stand(&p), mit_varianten, "Ein Schritt nimmt die Übernahme zurück");
    }
    p.history(false);
    assert_eq!(stand(&p), anfang);
}

#[test]
fn vergleich_rechnet_kosten_statik_und_energie() {
    let mut p = leer("KI-08");
    let abgelegt = p.textentwurf_ablegen(&varianten(&lesen(TEXT)).unwrap()).unwrap();
    for (nummer, name) in abgelegt {
        let (doc, book) = register::modell(&p.book, nummer).unwrap();
        let m = Modellstand { doc, book, revision: [1, nummer as u64] };
        let g = lauf::rechnen(&m, &rechner(), &Abbruch::default()).unwrap();
        for fach in FAECHER {
            assert!(matches!(g.lage(fach), Lage::Da(_) | Lage::Offen(_)), "{name}: {fach:?}");
        }
    }
}

#[test]
fn teile_in_ein_leeres_projekt() {
    let v = lesen(TEXT);
    let e = entwerfen(Typ::Spaenner, &v).unwrap();
    let mut p = leer("KI-08");
    p.book.meta.project = "Bleibt erhalten".into();
    let vorher = stand(&p);
    let schritte = p.back.len();
    let u = Umfang { ausbau: false, erschliessung: false, dach: false, ..Default::default() };
    p.textentwurf_teile(&e, &u).unwrap();
    assert_eq!(p.back.len(), schritte + 1);
    assert_eq!(p.book.meta.project, "Bleibt erhalten");
    let h = p.book.house.as_ref().unwrap();
    assert_eq!((h.levels.len(), h.stairs.len(), daecher(&p.book).len()), (4, 0, 0));
    assert!(p.book.einheiten.liste.is_empty() && !p.book.balkone.liste.is_empty());
    p.history(false);
    assert_eq!(stand(&p), vorher);

    // Einzelne Geschosse gibt es erst in einem vorhandenen Haus.
    let u = Umfang { geschosse: vec![1], ..Default::default() };
    assert!(p.textentwurf_teile(&e, &u).unwrap_err().contains("noch leer"));
    assert_eq!(stand(&p), vorher);
}

#[test]
fn teile_in_ein_vorhandenes_haus() {
    // Vier Zimmer in denselben Außenwänden wie die Vorgabe mit drei Zimmern
    // gibt es nicht. Deshalb wechseln hier nur Dachform und Innenleben.
    let v = lesen(TEXT);
    let e = entwerfen(Typ::Spaenner, &v).unwrap();
    let mut p = leer("KI-08");
    p.textentwurf_teile(&e, &Umfang { ausbau: false, ..Default::default() }).unwrap();
    let vorher = stand(&p);
    let aktiv = p.book.index();
    let schritte = p.back.len();
    assert!(p.book.einheiten.liste.is_empty());

    let u = Umfang { dach: false, geschosse: vec![2], ..Default::default() };
    p.textentwurf_teile(&e, &u).unwrap();
    assert_eq!((p.back.len(), p.book.index()), (schritte + 1, aktiv));
    assert_eq!(p.book.einheiten.liste.len(), 2, "Zwei Wohnungen im 1. Obergeschoss");
    let r = crate::einheiten::rechnen(&p.doc, &p.book);
    nah(r.einheiten[0].nrf, 75.067, "Wohnung 1.1");
    p.history(false);
    assert_eq!(stand(&p), vorher);

    // Nur das Dach, mit einer anderen Form.
    let flach = Verstaendnis::neu(TEXT, &Angaben { dach: Some(Dachform::Walm), ..Default::default() }, &Angaben::default());
    let w = entwerfen(Typ::Spaenner, &flach.unwrap()).unwrap();
    p.textentwurf_teile(&w, &Umfang::default()).unwrap();
    assert_eq!(daecher(&p.book).len(), 1);
    assert!(daecher(&p.book)[0].form == Dachform::Walm.form());
    p.history(false);
    assert_eq!(stand(&p), vorher);

    // Eine Variante mit anderen Außenwänden passt nicht. Es bleibt alles stehen.
    let b = entwerfen(Typ::Riegel, &v).unwrap();
    for u in [Umfang::default(), Umfang { dach: false, geschosse: vec![1], ..Default::default() }] {
        assert!(p.textentwurf_teile(&b, &u).unwrap_err().contains("Außenwände"));
        assert_eq!(stand(&p), vorher);
    }
    let nichts = Umfang { dach: false, ..Default::default() };
    assert!(p.textentwurf_teile(&e, &nichts).unwrap_err().contains("Mindestens"));
}

// ---- KI-Agent ----

#[test]
fn agent_entwirft_im_gemeinsamen_ablauf() {
    let mut p = leer("KI-08");
    let gut = json!({"vorgang": "erzeugen", "beschreibung": TEXT, "angaben": {"wohnungen": 6, "zimmer": 3}});
    let mut unbekannt = gut.clone();
    unbekannt["angaben"] = json!({"wohnungen": 60});
    let v = ablauf(&mut p, &Fall { fach: &FACHAUFTRAG, gut, unbekannt, stand: |p| register::liste(&p.book) });
    // Die Karte nennt Wortlaut, Annahmen und beide Gebäude vor dem Entwurf.
    let zeile = |t: &str| v.aenderungen.iter().find(|z| z.titel == t).and_then(|z| z.nachher.clone()).unwrap();
    assert_eq!(zeile("Wohnungen"), "6 · Aus dem Text: „sechs Wohnungen“");
    assert!(zeile("Zimmer je Wohnung").contains("Vom KI-Agenten genannt"));
    assert!(v.unsicher.iter().any(|u| u.starts_with("Dach: je Variante")));
    assert_eq!(v.aenderungen.len(), Feld::ALLE.len() + 2);
}

#[test]
fn ohne_verbindung_und_bei_fehlern_bleibt_das_projekt() {
    let mut p = leer("KI-08");
    p.konto.ohne_ki();
    zeichnen(&mut p, 2.73, &[((crate::kern::Pt::new(0., 0.), crate::kern::Pt::new(5., 0.)), 0.24)]).unwrap();
    let (vorher, schritte) = (stand(&p), p.back.len());
    let c = Context::default();
    p.fach_waehlen(Some(&FACHAUFTRAG));
    let senden = |p: &mut Plan, text: String| {
        p.prompt = text;
        p.agent_senden(&c);
        let e = p.rahmen.agent.verlauf.last().unwrap();
        assert_eq!(e.rolle, Rolle::Fehler, "{}", e.text);
        assert!(letzte_karte(p).is_none());
        assert_eq!((stand(p), p.back.len()), (vorher.clone(), schritte));
        e.text.clone()
    };
    // Ohne Verbindung wird nichts gesendet, und die Meldung nennt den Weg.
    let ohne = senden(&mut p, TEXT.into());
    assert!(!ohne.trim().is_empty());
    let kaputt = |auftrag| antwort(&FACHAUFTRAG, &auftrag);
    for (auftrag, soll) in [
        (json!({"vorgang": "erzeugen", "beschreibung": TEXT, "angaben": {"stockwerke": 3}}), "unlesbar"),
        (json!({"vorgang": "erzeugen", "beschreibung": "", "angaben": {}}), "beschreiben"),
        (json!({"vorgang": "erzeugen", "beschreibung": TEXT, "angaben": {"geschosse": 5}}), "Geschosse"),
        (json!({"vorgang": "erzeugen", "beschreibung": TEXT, "angaben": {"wohnflaeche": 900}}), "40 bis 160"),
    ] {
        let m = senden(&mut p, kaputt(auftrag));
        assert!(m.contains(soll), "{soll}: {m}");
    }
    // Der eigene Leser braucht keine Verbindung.
    p.textentwurf_schreiben(TEXT);
    p.textentwurf_starten(&c).unwrap();
    assert_eq!(p.textentwurf_warten().len(), 2);
    assert_eq!(p.back.len(), schritte + 1);
}

// ---- Bereich ----

#[test]
fn bereich_zeigt_annahmen_und_uebernimmt() {
    let c = Context::default();
    let mut p = Box::new(Plan::new(&c));
    p.entry.open = false;
    p.textentwurf_oeffnen();
    let bild = |p: &mut Plan, groesse: [f32; 2]| {
        let mut texte = String::new();
        for _ in 0..3 {
            let eingabe = eframe::egui::RawInput {
                screen_rect: Some(eframe::egui::Rect::from_min_size(Default::default(), groesse.into())),
                ..Default::default()
            };
            let aus = c.run(eingabe, |c| p.ui(c));
            texte = aus
                .shapes
                .iter()
                .filter_map(|s| match &s.shape {
                    eframe::egui::Shape::Text(t) => Some(t.galley.text().to_owned()),
                    _ => None,
                })
                .collect::<Vec<_>>()
                .join("\n");
        }
        texte
    };
    p.textentwurf_schreiben(TEXT);
    let t = bild(&mut p, [1440., 900.]);
    for soll in ["Verstanden und angenommen", "Aus dem Text: „sechs Wohnungen“", "Annahme: "] {
        assert!(t.contains(soll), "{soll} fehlt:\n{t}");
    }
    p.textentwurf_starten(&c).unwrap();
    assert!(p.textentwurf.pending());
    assert_eq!(p.textentwurf_warten().len(), 2);
    for groesse in [[1440., 900.], [1280., 720.], [720., 900.]] {
        let t = bild(&mut p, groesse);
        assert!(t.contains("Entwurf aus Text"), "{groesse:?}");
        if groesse[0] > 1000. {
            assert!(t.contains("Ganz übernehmen") || t.contains("Flächen"), "{groesse:?}:\n{t}");
        }
    }
    p.textentwurf_ganz_uebernehmen(1).unwrap();
    assert_eq!(p.book.house.as_ref().unwrap().levels.len(), 2);
    p.history(false);
    p.history(false);
    // Ohne abgelegte Variante gibt es nichts zu übernehmen.
    assert!(p.textentwurf_ganz_uebernehmen(1).unwrap_err().contains("neu entwerfen"));
}

/// Kein Vorschlag mit überlasteten Decken. Zu schwache Sparren sind am Entwurf
/// genannt, weil die Pfette noch fehlt.
#[test]
fn decken_halten_den_ueberschlag() {
    for text in [
        TEXT,
        "Mehrfamilienhaus mit sechs Wohnungen, Mauerwerk, Flachdach",
        "Mehrfamilienhaus mit acht 2-Zimmer-Wohnungen, Stahlbeton, Flachdach",
        "Mehrfamilienhaus mit vier 5-Zimmer-Wohnungen am Hang, Holzbau, Flachdach, ohne Balkone",
    ] {
        for f in varianten(&lesen(text)).unwrap() {
            let m = Modellstand { doc: f.doc.clone(), book: f.book.clone(), revision: [1, 1] };
            let g = lauf::rechnen(&m, &rechner(), &Abbruch::default()).unwrap();
            let (Lage::Da(s) | Lage::Offen(s)) = g.lage(crate::mitrechnung::Fach::Tragwerk) else { panic!("{text}") };
            let decken: Vec<_> = s.werte.iter().filter(|k| k.name.contains("ecke") && k.name.ends_with("Auslastung")).collect();
            assert_eq!(decken.len(), f.book.house.as_ref().unwrap().levels.len(), "{text}: {:?}", s.werte);
            for k in decken {
                assert!(k.wert <= 100., "{text}, {}: {} {} %", f.entwurf.name, k.name, k.wert);
            }
            let sparren = s.werte.iter().any(|k| k.name.contains("Sparren") && k.einheit == "%" && k.wert > 100.);
            assert!(!sparren || f.entwurf.hinweise.iter().any(|h| h.contains("Sparren als zu schwach")), "{text}");
        }
    }
}
