use super::*;
use crate::oeffnung::{Auftrag, Bezug};
use std::path::{Path, PathBuf};

fn ziel(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("target")
        .join(format!("RECH-01-{}-{name}", crate::ausgabe::uid()))
}

fn oeffnen(path: &Path) -> Box<Plan> {
    mit_kontext(path, &Context::default())
}
fn mit_kontext(path: &Path, ctx: &Context) -> Box<Plan> {
    let mut p = Box::new(Plan::new(ctx));
    p.request_path(path.to_path_buf());
    if path.extension().unwrap() == "kplan" {
        assert_eq!(p.files.project_path(), Some(path), "{:?}", p.notice);
    }
    p
}

fn stand(p: &Plan) -> Rechenstand {
    Rechenstand::aus_projekt(&p.book, rechenstand::FACH).unwrap()
}

fn rechnen(p: &mut Plan) {
    p.open_analysis();
    let mut e = std::mem::take(&mut p.analysis);
    if e.draft.is_empty() {
        e.draft = Settings::example();
    }
    e.calculate().unwrap();
    assert!(
        e.berechnet,
        "{:?} · {:?}",
        e.run.as_ref().unwrap().rechenstand.as_ref().err(),
        e.model
            .gaps
            .iter()
            .map(|g| (&g.reason, g.wall))
            .collect::<Vec<_>>()
    );
    for (key, result) in &e.stand.ergebnisse {
        if result.gueltig().is_some() {
            continue;
        }
        // Im Referenzhaus liegen einzelne Wege im Übergangsbereich. Nur
        // dieser Ausschluss und seine tatsächlichen Folgefehler sind zulässig.
        assert!(key.starts_with("druck/"), "{key} · {:?}", result.zustand);
        assert!(result.lauf.is_none() && !result.freigegeben());
        let Zustand::Fehler { meldung } = &result.zustand else {
            panic!("{key} · {:?}", result.zustand);
        };
        let vorstufe = e.stand.modell.schritte[key]
            .eingaben
            .iter()
            .find_map(|k| k.strip_suffix(".weg"));
        if let Some(vor) =
            vorstufe.filter(|k| matches!(e.stand.zustand(k), Some(Zustand::Fehler { .. })))
        {
            assert_eq!(meldung, &format!("Vorstufe {vor} ohne gültiges Ergebnis."));
        } else {
            assert_eq!(meldung, "Übergangsströmung. Keine eindeutige Reibungszahl.");
        }
    }
    e.apply(p).unwrap();
}

#[test]
fn rech01_fenster_im_referenzhaus() {
    let datei = ziel("Fenster.kplan");
    let (doc, book) = crate::tragwerkslauf::tests::referenzhaus();
    let mut p = Box::new(Plan::new(&Context::default()));
    p.load_project(doc, book, "Lokale Prüffassung");
    // Zwei Fachbereiche teilen sich dieselbe Datei und denselben Verlauf.
    // Der Tragwerkslauf bleibt auch nach der Fensteränderung als Beleg erhalten.
    p.tragwerksarchiv_probe().unwrap();
    p.tragwerkslauf.offen = false;
    let tragwerk = |p: &Plan| Rechenstand::aus_projekt(&p.book, "tragwerk").unwrap();
    let beleg = tragwerk(&p);
    assert_eq!(beleg.archiv.len(), 1);
    assert!(beleg.archiv[0].freigabe.is_none());
    assert_eq!(beleg.archiv[0].werte["G/reaktion/Fz"].1, "kN");
    rechnen(&mut p);
    let vorher = stand(&p);
    assert!(vorher
        .ergebnisse
        .iter()
        .any(|(k, v)| k.starts_with("druck/") && v.gueltig().is_some()));
    let offener_weg = vorher
        .ergebnisse
        .iter()
        .find(|(k, v)| k.starts_with("druck/") && matches!(v.zustand, Zustand::Fehler { .. }))
        .expect("Übergangsströmung im Referenzhaus")
        .0;
    let k = "energie_a";
    let alt = vorher.ergebnisse[k].gueltig().unwrap();
    let token = p.book.identity.key("item/21");
    let mut e = Editor::start(&p.doc, &p.book);
    e.protokoll.person = "Ada Prüfbeispiel (fiktiv)".into();
    e.protokoll.datum = "2026-12-31".into();
    assert!(e.freigeben(&mut p, k, &alt.id).is_err());
    e.protokoll.grund = "Nur Softwareprobe am synthetischen Fenster, kein Fachnachweis".into();
    assert!(e.freigeben(&mut p, offener_weg, &alt.id).is_err());
    e.freigeben(&mut p, k, &alt.id).unwrap();
    p.history(false);
    assert!(stand(&p).ergebnisse.is_empty());
    assert!(tragwerk(&p) == beleg);
    assert!(stand(&p)
        .archiv
        .iter()
        .any(|l| l.id == alt.id && l.freigabe.is_some()));
    p.history(true);
    assert!(stand(&p).ergebnisse[k].freigegeben());
    p.save_to(&datei, "kplan").unwrap();
    drop(p);
    let ctx = Context::default();
    let mut p = mit_kontext(&datei, &ctx);
    let start = stand(&p);
    assert!(tragwerk(&p) == beleg);
    let freigabe = start.ergebnisse[k]
        .gueltig()
        .unwrap()
        .freigabe
        .clone()
        .unwrap();
    assert_eq!(freigabe.person, "Ada Prüfbeispiel (fiktiv)");
    assert_eq!(freigabe.datum, "2026-12-31");
    assert!(!freigabe.vermerk.is_empty());
    // Nur ein neuer Planindex darf keine Fachwerte entwerten.
    let mut b = p.book.clone();
    b.meta.revision = "B".into();
    p.try_commit_all(p.doc.clone(), b, false).unwrap();
    assert_eq!(stand(&p).ergebnisse, start.ergebnisse);
    Auftrag::Masse {
        id: 21,
        bezug: Bezug::Rohbau,
        breite: Some(2.2),
        hoehe: None,
        bruestung: None,
    }
    .ausfuehren(&mut p)
    .unwrap();
    let geaendert = stand(&p);
    for (schritt, e) in &geaendert.ergebnisse {
        if matches!(
            schritt.as_str(),
            "gradstunden" | "anschluesse_1" | "anschluesse_2" | "sonnenstand" | "stabschatten"
        ) || schritt.starts_with("druck/")
        {
            assert_eq!(e, &start.ergebnisse[schritt], "{schritt}");
        } else {
            assert!(
                matches!(e.zustand, Zustand::Veraltet { .. }),
                "{schritt} {:?}",
                e.zustand
            );
            assert!(!e.freigegeben());
        }
    }
    assert!(matches!(
        geaendert.zustand("besonnung"),
        Some(Zustand::Veraltet { .. })
    ));
    for schritt in ["transmission", "anschluesse_3"] {
        let Some(Zustand::Veraltet { ursachen }) = geaendert.zustand(schritt) else {
            panic!()
        };
        assert!(ursachen
            .iter()
            .any(|key| geaendert
                .modell
                .eingaben
                .get(key)
                .is_some_and(|i| i.herkunft.objekt == token
                    && i.einheit == "m"
                    && (i.wert - 2.2).abs() < 1e-8)));
    }
    p.save_to(&datei, "kplan").unwrap();
    assert_eq!(stand(&oeffnen(&datei)), geaendert);
    p.history(false);
    assert_eq!(stand(&p).ergebnisse, start.ergebnisse);
    p.history(true);
    assert_eq!(stand(&p), geaendert);
    fenster_zeigen(&mut p, &ctx);
    rechnen(&mut p);
    let neu = stand(&p);
    assert!(!neu.ergebnisse[k].freigegeben());
    assert_ne!(neu.ergebnisse[k].gueltig().unwrap().id, alt.id);
    for (key, delta) in [
        ("transmission.fenster", 0.316),
        ("transmission.wand", -0.316),
        ("anschluesse.laenge", 0.4),
    ] {
        assert!(
            (neu.wert(key).unwrap() - start.wert(key).unwrap() - delta).abs() < 1e-8,
            "{key}"
        );
    }
    p.history(false);
    assert_eq!(stand(&p).ergebnisse, geaendert.ergebnisse);
    assert_eq!(stand(&p).archiv, neu.archiv);
    p.history(true);
    p.save_to(&datei, "kplan").unwrap();
    drop(p);
    let p = oeffnen(&datei);
    let s = stand(&p);
    assert_eq!(s, neu);
    assert!(tragwerk(&p) == beleg);
    assert!(p
        .book
        .tragannahmen
        .as_ref()
        .is_some_and(|a| a.ergebnis.is_some()));
    for key in ["sonnenstand", "stabschatten", "besonnung"] {
        let l = s.ergebnisse[key].gueltig().unwrap();
        assert!(crate::rechnung::reproduziere(l, rechenstand::VERFAHREN)
            .unwrap()
            .is_empty());
    }
    let pruefwert = s.archiv.iter().find(|l| l.id == alt.id).unwrap();
    assert_eq!(pruefwert.freigabe.as_ref(), Some(&freigabe));
    assert!(
        crate::rechnung::reproduziere(pruefwert, rechenstand::VERFAHREN)
            .unwrap()
            .is_empty()
    );
    drop(p);
    std::fs::remove_file(datei).unwrap();
}

// Echter Analyse-Einstieg und Sprung über den sichtbaren Link der Ursache.
fn fenster_zeigen(p: &mut Plan, ctx: &Context) {
    p.open_analysis();
    p.analysis.tab = PROTOKOLL;
    let mut ziel = None;
    for size in [vec2(720., 720.), vec2(1280., 720.), vec2(1440., 900.)] {
        let screen = Rect::from_min_size(Pos2::ZERO, size);
        for _ in 0..4 {
            let frame = ctx.run(
                RawInput {
                    screen_rect: Some(screen),
                    focused: true,
                    ..Default::default()
                },
                |ctx| p.analysis_ui(ctx),
            );
            ziel = frame.shapes.iter().find_map(|s| {
                let Shape::Text(t) = &s.shape else {
                    return None;
                };
                let r = Rect::from_min_size(t.pos, t.galley.size());
                (t.galley.text() == "Fenster 21 im Plan zeigen"
                    && s.clip_rect.contains(r.center())
                    && screen.contains(r.center()))
                .then_some(r.center())
            });
        }
        assert!(ziel.is_some(), "Ursache nicht erreichbar bei {size:?}");
    }
    let pos = ziel.unwrap();
    for pressed in [true, false] {
        let events = vec![
            Event::PointerMoved(pos),
            Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Default::default(),
            },
        ];
        let _ = ctx.run(
            RawInput {
                focused: true,
                events,
                ..Default::default()
            },
            |ctx| p.analysis_ui(ctx),
        );
    }
    assert_eq!(p.sel, Some(21));
    assert!(!p.analysis.open);
}

#[test]
fn rech01_altprojekt_und_unbekannte_fassung() {
    // Optional eine ältere native Prüffassung ohne Rechenstand mitführen.
    // In CI übernimmt denselben Weg ein synthetisches Bestandsprojekt.
    let bestand = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("target")
        .join("RECH-01-Altbestand.kplan");
    let erzeugt = !bestand.try_exists().unwrap();
    let bestand = if erzeugt {
        let path = ziel("Ohne-Rechenstand.kplan");
        let mut p = Box::new(Plan::new(&Context::default()));
        p.sample_house();
        p.save_to(&path, "kplan").unwrap();
        path
    } else {
        bestand
    };
    let original = std::fs::read(&bestand).unwrap();
    let mut altplan = oeffnen(&bestand);
    assert!(altplan.book.rechenstaende.leer() && altplan.book.rechenarchiv.leer());
    let neu = ziel("Unter-neuem-Namen.kplan");
    let (doc, book) = (altplan.doc.clone(), altplan.book.clone());
    altplan.save_to(&neu, "kplan").unwrap();
    drop(altplan);
    let erneut = oeffnen(&neu);
    assert_eq!(doc, erneut.doc);
    assert_eq!(book, erneut.book);
    assert!(stand(&erneut).archiv.is_empty());
    assert_eq!(std::fs::read(&bestand).unwrap(), original);
    drop(erneut);
    if erzeugt {
        std::fs::remove_file(bestand).unwrap();
    }
    std::fs::remove_file(neu).unwrap();

    let quelle = ziel("Alt.json");
    let kopie = ziel("Kopie.kplan");
    let mut p = Box::new(Plan::new(&Context::default()));
    p.sample_house();
    p.sample_analysis();
    let alt = crate::detail::encode(&p.doc, &p.book);
    std::fs::write(&quelle, &alt).unwrap();
    let mut q = oeffnen(&quelle);
    assert_eq!(q.book.analysis, p.book.analysis);
    q.save_to(&kopie, "kplan").unwrap();
    assert_eq!(std::fs::read_to_string(&quelle).unwrap(), alt);
    drop(q);
    let mut q = oeffnen(&kopie);
    assert!(stand(&q).archiv.is_empty());
    rechnen(&mut q);
    assert!(stand(&q).archiv.iter().all(|l| l.freigabe.is_none()));
    let mut v = serde_json::to_value(&q.book.rechenstaende).unwrap();
    v["analyse"]["version"] = serde_json::json!(99);
    v["analyse"]["neu"] = serde_json::json!({"beleg":"erhalten"});
    q.book.rechenstaende = serde_json::from_value(v.clone()).unwrap();
    q.save_to(&kopie, "kplan").unwrap();
    drop(q);
    let mut q = oeffnen(&kopie);
    q.open_analysis();
    assert!(q.analysis.calculate().is_err());
    assert!(q.analysis.stand.ergebnisse.is_empty());
    assert_eq!(serde_json::to_value(&q.book.rechenstaende).unwrap(), v);
    drop(q);
    std::fs::remove_file(quelle).unwrap();
    std::fs::remove_file(kopie).unwrap();
}

#[test]
fn rech01_sonnendatum_und_einzelner_flussweg() {
    let mut p = Box::new(Plan::new(&Context::default()));
    p.sample_house();
    p.sample_analysis();
    rechnen(&mut p);
    let vor = stand(&p);
    let zweige = crate::netze::analyse::segments(&p.doc, &p.book);
    let luft = zweige["Zuluft 01"].as_ref().unwrap();
    let ende = luft
        .iter()
        .find(|l| !luft.iter().any(|a| a.parent == l.child))
        .unwrap();
    let key = format!("druck/{}/a", ende.id);
    let a = vor.ergebnisse[&key].gueltig().unwrap();
    assert!(a.eingaben.keys().any(|k| k.ends_with(".weg")));
    let mut e = Editor::start(&p.doc, &p.book);
    e.draft.date = "2026-06-21".into();
    e.calculate().unwrap();
    e.apply(&mut p).unwrap();
    let sommer = stand(&p);
    for (k, v) in &vor.ergebnisse {
        assert_eq!(
            v != &sommer.ergebnisse[k],
            matches!(k.as_str(), "sonnenstand" | "besonnung" | "stabschatten"),
            "{k}"
        );
    }
    let mut b = p.book.clone();
    b.network.fremd_querschnitt(ende.id, [200., 150.]);
    p.try_commit_all(p.doc.clone(), b, false).unwrap();
    let neu = stand(&p);
    for (k, v) in &neu.ergebnisse {
        if k.starts_with(&format!("druck/{}/", ende.id)) {
            assert!(matches!(v.zustand, Zustand::Veraltet { .. }));
        } else {
            assert_eq!(v, &sommer.ergebnisse[k], "{k}");
        }
    }
    rechnen(&mut p);
    let datei = ziel("Netz.kplan");
    p.save_to(&datei, "kplan").unwrap();
    drop(p);
    let p = oeffnen(&datei);
    let neu = stand(&p);
    assert_ne!(
        neu.wert(&format!("{key}.weg")),
        vor.wert(&format!("{key}.weg"))
    );
    for lauf in neu
        .archiv
        .iter()
        .filter(|l| l.schritt.starts_with("druck/") || l.schritt == "besonnung")
    {
        assert!(crate::rechnung::reproduziere(lauf, rechenstand::VERFAHREN)
            .unwrap()
            .is_empty());
        assert!(lauf.freigabe.is_none());
    }
    let mut b = p.book.clone();
    b.network.strecke_entfernen(ende.id);
    let mut e = Editor::start(&p.doc, &b);
    e.calculate().unwrap();
    let run = e.current().unwrap();
    let flows = run.flow.as_ref().unwrap();
    assert!(flows["Zuluft 01"].is_err() && flows["Trinkwasser 01"].is_ok());
    assert!(run.sun.is_ok() && run.heat.is_ok());
    assert!(!e.stand.ergebnisse.contains_key(&key));
    drop(p);
    std::fs::remove_file(datei).unwrap();
}
