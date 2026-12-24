//! STR-17 · Eingebauter Betrieb mit künstlichem Anbieter. Kein Netz, keine
//! Anmeldung, kein Prozess.
use super::*;
use serde_json::json;
use std::sync::{atomic::AtomicUsize, Mutex};

struct Kunst {
    lage: Mutex<Lage>,
    auftraege: Mutex<Vec<Value>>,
    eingerichtet: AtomicUsize,
    /// Während der Anfrage wechselt der Stand im Tragwerk.
    wechselt: bool,
}
impl Kunst {
    fn neu(wechselt: bool) -> Arc<Self> {
        Arc::new(Self {
            lage: Mutex::new(Lage {
                titel: "Künstlich".into(),
                modell: "probe".into(),
                format: Format::Lokal,
                text_bytes: 5000,
                sperre: None,
                wartet: false,
            }),
            auftraege: Default::default(),
            eingerichtet: Default::default(),
            wechselt,
        })
    }
    fn gesendet(&self) -> usize {
        self.auftraege.lock().unwrap().len()
    }
}
impl Anbieter for Kunst {
    fn lage(&self) -> Lage {
        self.lage.lock().unwrap().clone()
    }
    fn senden(&self, _: &Context, auftrag: Value, aktiv: &Arc<AtomicBool>) -> R<Value> {
        self.auftraege.lock().unwrap().push(auftrag);
        if self.wechselt {
            aktiv.store(false, Ordering::Release);
        }
        Ok(json!({"choices": [{"message": {"content": "{}"}}]}))
    }
    fn einrichten(&self) {
        self.eingerichtet.fetch_add(1, Ordering::Relaxed);
    }
}
fn frage() -> Value {
    json!({"messages": [{"role": "user", "content": "Synthetische Auswahl"}],
        "chat_template_kwargs": {"enable_thinking": false}})
}
fn anmelden(k: &Arc<Kunst>) -> (Context, Einrichtung) {
    let c = Context::default();
    let mut e = Einrichtung::im_betrieb(None, false);
    anbieten(&c, k.clone());
    e.vorbereiten(&c);
    (c, e)
}

/// Selbst mit vorhandener eigener Einstellung entsteht kein eigener Weg.
#[test]
fn eigene_einstellung_bleibt_unbeachtet() {
    let pfad = std::env::temp_dir().join(format!("tragwerk-eingebaut-{}.json", std::process::id()));
    let profil = Profil {
        anbieter: Wahl::Server,
        server: Adresse {
            basis: "https://modell.invalid/v1".into(),
            modell: "Test".into(),
        },
        ..Default::default()
    };
    std::fs::write(&pfad, serde_json::to_vec(&profil).unwrap()).unwrap();
    let c = Context::default();
    let mut e = Einrichtung::im_betrieb(Some(pfad.clone()), false);
    e.vorbereiten(&c);
    assert!(!e.offen());
    assert_eq!(e.titel(), "Ohne KI");
    let fehler = Client::fuer(&c).err().unwrap();
    assert!(fehler.contains("nicht angeschlossen"), "{fehler}");
    // Das Prüfwerkzeug liest dieselbe Datei.
    let e = Einrichtung::im_betrieb(Some(pfad.clone()), true);
    assert_eq!(e.titel(), "Modellserver · Test");
    std::fs::remove_file(pfad).unwrap();
}

/// Ohne den Schalter des Prüfwerkzeugs ist jede Einrichtung eingebaut.
#[test]
fn eingebaut_ist_die_vorgabe() {
    assert!(!EIGENSTAENDIG.load(Ordering::Acquire));
    let pfad = std::env::temp_dir().join("tragwerk-gibt-es-nicht.json");
    // Eigenständig würde sich hier der erste Start öffnen.
    assert!(!Einrichtung::laden(Some(pfad)).offen());
}

#[test]
fn jede_anfrage_laeuft_ueber_den_anbieter() {
    let k = Kunst::neu(false);
    let (c, mut e) = anmelden(&k);
    assert_eq!(e.titel(), "Künstlich");
    let client = Client::fuer(&c).unwrap();
    assert!(client.grat() && !client.chatgpt());
    assert_eq!((client.modell(), client.text_bytes()), ("probe", 5000));
    client.senden(&c, frage()).unwrap();
    assert_eq!(k.gesendet(), 1);
    assert_eq!(k.auftraege.lock().unwrap()[0]["model"], "probe");
    e.oeffnen();
    assert_eq!(k.eingerichtet.load(Ordering::Relaxed), 1);
    assert!(!e.offen(), "Die Einrichtung gehört PLAN");
}

#[test]
fn sperre_und_wechsel_verhindern_das_senden() {
    let k = Kunst::neu(false);
    let (c, mut e) = anmelden(&k);
    let client = Client::fuer(&c).unwrap();
    // Anderes Modell zwischen Vorbereiten und Senden.
    k.lage.lock().unwrap().modell = "anderes".into();
    assert!(client.senden(&c, frage()).is_err());
    k.lage.lock().unwrap().modell = "probe".into();
    k.lage.lock().unwrap().sperre = Some("KI ist ausgeschaltet.".into());
    assert_eq!(
        client.senden(&c, frage()).unwrap_err(),
        "KI ist ausgeschaltet."
    );
    assert!(Client::fuer(&c).is_err());
    k.lage.lock().unwrap().sperre = None;
    // Neuer Stand im Tragwerk: Der alte Client gilt nicht mehr.
    e.wechsel();
    assert_eq!(client.senden(&c, frage()).unwrap_err(), ABBRUCH);
    assert_eq!(k.gesendet(), 0);
}

#[test]
fn geaenderter_stand_verwirft_die_antwort() {
    let k = Kunst::neu(true);
    let (c, _e) = anmelden(&k);
    let client = Client::fuer(&c).unwrap();
    assert_eq!(client.senden(&c, frage()).unwrap_err(), ABBRUCH);
    assert_eq!(k.gesendet(), 1);
}
