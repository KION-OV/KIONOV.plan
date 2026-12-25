//! STR-17 · Der Zugang ohne Dienst. Antworten liefert der Test selbst, das
//! Testkonto ist erfunden und kennt keine Zugangsdaten.
use super::*;
use serde_json::json;

fn koerper() -> Value {
    json!({
        "messages": [
            {"role": "system", "content": "Schlage Eingaben vor."},
            {"role": "user", "content": "Synthetische Auswahl: Wand 1"}],
        "response_format": {"type": "json_schema", "json_schema": {"name": "Tragwerk",
            "schema": {"type": "object", "additionalProperties": false,
                "properties": {"wert": {"type": "string"}}}}},
    })
}
fn frage(koerper: Value) -> (Frage, mpsc::Receiver<R<Value>>, Arc<AtomicBool>) {
    let (tx, rx) = mpsc::channel();
    let aktiv = Arc::new(AtomicBool::new(true));
    let f = Frage {
        koerper,
        aktiv: aktiv.clone(),
        antwort: tx,
    };
    (f, rx, aktiv)
}
/// Legt eine Anfrage in den Eingang, wie es die Bibliothek tut.
fn einreichen(p: &mut Plan, c: &Context) -> (mpsc::Receiver<R<Value>>, Arc<AtomicBool>) {
    bild(p, c);
    let (f, rx, aktiv) = frage(koerper());
    let (b, _) = p.tragwerksagent.zugang.bruecke.as_ref().unwrap();
    b.eingang.lock().unwrap().send(f).unwrap();
    bild(p, c);
    (rx, aktiv)
}
fn bild(p: &mut Plan, c: &Context) {
    let _ = c.run(Default::default(), |c| p.tragwerksagent_ui(c));
}
fn weiterzeichnen(p: &mut Plan) {
    crate::agent::fachauftraege::probe::weiterzeichnen(p);
}

#[test]
fn lage_folgt_ki_und_konto() {
    let ohne = Einstellung {
        ohne_ki: true,
        gewaehlt: true,
        ..Default::default()
    };
    let l = lage(ohne, Ok("probe".into()), true, false);
    assert_eq!(l.titel, "Ohne KI");
    assert!(l.sperre.unwrap().contains("nichts gesendet"));
    // Lokal braucht kein Konto.
    let l = lage(
        Einstellung::default(),
        Err("Kein Konto".into()),
        true,
        false,
    );
    assert_eq!((l.format, l.sperre), (Format::Lokal, None));
    let l = lage(Einstellung::default(), Ok("probe".into()), false, false);
    assert!(l.sperre.is_some(), "Es wird nicht auf ChatGPT ausgewichen");
    let chatgpt = Einstellung {
        gewaehlt: true,
        chatgpt: true,
        ..Default::default()
    };
    let l = lage(chatgpt, Ok("probe".into()), true, true);
    assert_eq!((l.format, l.text_bytes), (Format::Freigabe, EXTERN_BYTES));
    assert_eq!((l.titel.as_str(), l.sperre), ("ChatGPT · probe", None));
    let l = lage(chatgpt, Err("Nicht angemeldet".into()), true, false);
    assert_eq!(l.format, Format::Freigabe);
    assert_eq!(l.sperre.as_deref(), Some("Nicht angemeldet"));
}

/// Extern steht erst der vollständige Text da. Ohne Klick geht nichts hinaus.
#[test]
fn extern_wartet_auf_die_freigabe() {
    let (mut p, c) = crate::konto::tests::plan();
    let (rx, aktiv) = einreichen(&mut p, &c);
    for _ in 0..5 {
        bild(&mut p, &c);
    }
    assert!(p.tragwerksagent.zugang.wartet());
    assert!(rx.try_recv().is_err(), "Ohne Freigabe keine Antwort");
    let (b, _) = p.tragwerksagent.zugang.bruecke.as_ref().unwrap();
    assert!(b.lage().wartet);
    // Verwirft das Tragwerk die Anfrage, schließt auch die Freigabe.
    aktiv.store(false, Ordering::Release);
    bild(&mut p, &c);
    assert!(p.tragwerksagent.zugang.laufend.is_none());
    assert_eq!(rx.try_recv().unwrap().unwrap_err(), ABBRUCH);
}

#[test]
fn geaendertes_projekt_beendet_die_freigabe() {
    let (mut p, c) = crate::konto::tests::plan();
    let (rx, _aktiv) = einreichen(&mut p, &c);
    assert!(p.tragwerksagent.zugang.wartet());
    weiterzeichnen(&mut p);
    bild(&mut p, &c);
    assert!(p.tragwerksagent.zugang.laufend.is_none());
    assert!(rx.try_recv().unwrap().unwrap_err().contains("geändert"));
}

/// ChatGPT ist gewählt, aber nicht angemeldet. Es wird auch nicht auf das
/// lokale Sprachmodell ausgewichen.
#[test]
fn abgemeldetes_konto_sendet_nichts() {
    let c = Context::default();
    let mut p = Plan::new(&c);
    p.konto.remote = true;
    let (rx, _aktiv) = einreichen(&mut p, &c);
    assert!(p.tragwerksagent.zugang.laufend.is_none());
    assert!(rx.try_recv().unwrap().is_err());
    let (b, _) = p.tragwerksagent.zugang.bruecke.as_ref().unwrap();
    assert!(b.lage().sperre.is_some());
}

/// Die lokale Antwort gilt nur für den Stand der Anfrage.
#[test]
fn lokale_antwort_zu_altem_stand_wird_verworfen() {
    for geaendert in [false, true] {
        let (mut p, _) = crate::konto::tests::plan();
        let c = Context::default();
        let (f, antwort, _aktiv) = frage(koerper());
        let (tx, rx) = mpsc::channel();
        let halt = Arc::new(AtomicBool::new(false));
        p.tragwerksagent.zugang.laufend = Some(Laufend {
            frage: f,
            bindung: p.tragwerksagent_bindung(),
            art: Art::Lokal(rx, Halt(halt.clone())),
        });
        p.tragwerksagent_abholen(&c);
        assert!(antwort.try_recv().is_err(), "Rechnet noch");
        if geaendert {
            weiterzeichnen(&mut p);
        }
        tx.send(Ok((Backend::probe(), json!({"choices": []}))))
            .unwrap();
        p.tragwerksagent_abholen(&c);
        let r = antwort.try_recv().unwrap();
        if geaendert {
            assert_eq!(r.unwrap_err(), GEAENDERT);
        } else {
            assert_eq!(r.unwrap(), json!({"choices": []}));
        }
        assert!(p.tragwerksagent.zugang.laufend.is_none());
        assert!(halt.load(Ordering::Acquire), "Der Lauf ist beendet");
    }
}

#[test]
fn zu_grosser_ausschnitt_wird_nicht_gekuerzt() {
    let mut k = koerper();
    umfang(&k, EXTERN_BYTES).unwrap();
    k["messages"][1]["content"] = json!("x".repeat(EXTERN_BYTES + 1));
    assert!(umfang(&k, EXTERN_BYTES)
        .unwrap_err()
        .contains("nichts gesendet"));
    umfang(&k, LOKAL_BYTES).unwrap();
}

/// Ein anderes Projekt beendet wartende Anfragen aus dem Tragwerk.
#[test]
fn projektwechsel_beendet_die_anfrage() {
    let (mut p, c) = crate::konto::tests::plan();
    let (rx, _aktiv) = einreichen(&mut p, &c);
    p.load_project(
        crate::beispiel::haus(),
        crate::detail::Book::default(),
        "Anderes Projekt",
    );
    assert_eq!(rx.try_recv(), Err(mpsc::TryRecvError::Disconnected));
}

/// Der ganze Weg vom Fachthread der Bibliothek bis zum Abbruch.
#[test]
fn bibliothek_wartet_bis_zur_entscheidung() {
    let (mut p, c) = crate::konto::tests::plan();
    bild(&mut p, &c);
    let b = p.tragwerksagent.zugang.bruecke.as_ref().unwrap().0.clone();
    let aktiv = Arc::new(AtomicBool::new(true));
    let (ctx, a) = (c.clone(), aktiv.clone());
    let lauf = std::thread::spawn(move || b.senden(&ctx, koerper(), &a));
    let frist = Instant::now() + Duration::from_secs(10);
    while !p.tragwerksagent.zugang.wartet() {
        assert!(Instant::now() < frist, "Die Anfrage kam nicht an");
        bild(&mut p, &c);
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(!lauf.is_finished());
    p.tragwerksagent_beenden(Err("Nicht freigegeben".into()));
    assert_eq!(lauf.join().unwrap().unwrap_err(), "Nicht freigegeben");
}
