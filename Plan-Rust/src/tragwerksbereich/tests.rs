//! STR-12 · Bedienung über echte Klicks und Tasten. Nur synthetische Werte.
//! Bericht: Plan-Rust/Test/STR-12/Arbeitsbereich.md
use super::*;
use crate::kern::Op;
use crate::tragangaben;
use crate::tragwerkslauf::tests::referenzhaus; // STR-13
use serde_json::Value;

const GROSS: Vec2 = vec2(1440., 900.);

struct Tisch {
    c: Context,
    p: Box<Plan>,
    zeit: f64,
    groesse: Vec2,
}
impl Tisch {
    fn neu(groesse: Vec2) -> Self {
        let c = Context::default();
        let mut p = Box::new(Plan::new(&c));
        let (doc, book) = referenzhaus();
        p.load_project(doc, book, "STR-12 Referenzhaus");
        let mut t = Self {
            c,
            p,
            zeit: 0.,
            groesse,
        };
        t.ruhe();
        t
    }
    fn bild(&mut self, events: Vec<Event>, modifiers: Modifiers) -> FullOutput {
        self.zeit += 0.1;
        let eingabe = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.groesse)),
            time: Some(self.zeit),
            events,
            modifiers,
            focused: true,
            ..Default::default()
        };
        self.c.run(eingabe, |c| self.p.ui(c))
    }
    fn ruhe(&mut self) {
        for _ in 0..4 {
            self.bild(vec![], Modifiers::NONE);
        }
    }
    fn texte(&mut self) -> Vec<(String, Pos2)> {
        self.ruhe();
        let out = self.bild(vec![], Modifiers::NONE);
        let sichtbar = out.shapes.iter().filter_map(|s| {
            let Shape::Text(t) = &s.shape else {
                return None;
            };
            // Der Textanker kann auch die rechte Kante der Beschriftung sein.
            let r = t.galley.rect.translate(t.pos.to_vec2());
            s.clip_rect
                .expand(1.)
                .contains_rect(r)
                .then(|| (t.galley.text().to_owned(), r.center()))
        });
        sichtbar.collect()
    }
    fn sieht(&mut self, teil: &str) -> bool {
        self.texte().iter().any(|(t, _)| t.contains(teil))
    }
    fn druecken(&mut self, pos: Pos2) {
        self.bild(vec![Event::PointerMoved(pos)], Modifiers::NONE);
        for pressed in [true, false] {
            let e = Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            };
            self.bild(vec![e], Modifiers::NONE);
        }
        self.bild(vec![], Modifiers::NONE);
    }
    fn klick(&mut self, text: &str) {
        let pos = self
            .texte()
            .into_iter()
            .find(|(t, _)| t == text)
            .unwrap_or_else(|| panic!("Nicht sichtbar · {text}"))
            .1;
        self.druecken(pos);
    }
    /// Klick in der linken Leiste, auch wenn sie nur Symbole zeigt.
    fn leiste(&mut self, titel: &'static str) {
        self.ruhe();
        let id = Id::new(("Ziel", titel));
        let r = self.c.data(|d| d.get_temp::<Rect>(id)).expect(titel);
        assert!(r.is_positive(), "{titel} liegt außerhalb der Leiste");
        self.druecken(r.center());
    }
    fn taste(&mut self, key: Key, modifiers: Modifiers) {
        for pressed in [true, false] {
            let e = Event::Key {
                key,
                physical_key: Some(key),
                pressed,
                repeat: false,
                modifiers,
            };
            self.bild(vec![e], modifiers);
        }
    }
    fn befehl(&mut self, text: &str) {
        self.taste(Key::K, STRG);
        self.bild(vec![Event::Text(text.into())], Modifiers::NONE);
        self.ruhe();
        self.taste(Key::Enter, Modifiers::NONE);
        self.ruhe();
    }
    /// Wartet auf das gelesene Modell und zeichnet die Fläche.
    fn gelesen(&mut self) {
        self.bild(vec![], Modifiers::NONE);
        self.p.tragwerk_abwarten().unwrap();
        self.ruhe();
        assert!(self.p.tragwerk.platz.is_some());
    }
    fn planwahl(&self) -> Option<String> {
        let platz = self.p.tragwerk.platz.as_ref()?;
        platz.planwahl().map(str::to_owned)
    }
    fn teil(&self, kind: Kind) -> u32 {
        let i = self.p.doc.items.iter().find(|i| i.kind == kind);
        i.expect("Bauteil im Geschoss").id
    }
}
const STRG: Modifiers = Modifiers {
    ctrl: true,
    command: true,
    ..Modifiers::NONE
};

/// Der ganze Weg: öffnen, Fachbereich wechseln, Bauteil hin und zurück,
/// verlassen. Der Stil von PLAN bleibt dabei unverändert.
#[test]
fn bedienung_vom_oeffnen_bis_zum_verlassen() {
    let mut t = Tisch::neu(GROSS);
    let stil = t.c.style();
    t.leiste("Tragwerk");
    assert!(t.p.tragwerk.open);
    assert_eq!(t.p.active_zone(), "tragwerk");
    t.gelesen();
    assert!(*t.c.style() == *stil);
    assert!(t.sieht("Im Plan zeigen") && !t.sieht("Modell geändert"));

    for (reiter, menue) in [
        ("Geotechnik", "Geotechnik  ⌄"),
        ("Bewehrung", "Bewehrung  ⌄"),
        ("Holzbau", "Holzbau  ⌄"),
    ] {
        t.klick(reiter);
        assert!(t.sieht(menue), "{reiter}");
        assert!(*t.c.style() == *stil, "{reiter}");
    }

    t.leiste("Architektur");
    assert!(!t.p.tragwerk.open);
    assert!(*t.c.style() == *stil);

    let id = t.teil(Kind::Wall);
    let key = tragangaben::wand(&t.p.book, id);
    t.p.select(Some(id));
    t.befehl("Im Tragwerk zeigen");
    assert!(t.p.tragwerk.open);
    assert_eq!(t.planwahl(), Some(key));

    t.p.select(None);
    t.klick("Im Plan zeigen");
    assert!(!t.p.tragwerk.open);
    assert_eq!(t.p.sel, Some(id));
    assert_eq!(t.p.active_zone(), "entwurf");
    t.ruhe();
    assert!(*t.c.style() == *stil);
}

/// Der Knopf steht bei der Wand in den Eigenschaften.
#[test]
fn knopf_in_den_eigenschaften() {
    let mut t = Tisch::neu(vec2(1440., 1500.));
    let id = t.teil(Kind::Wall);
    t.p.select(Some(id));
    t.klick("Im Tragwerk zeigen");
    assert!(t.p.tragwerk.open);
    t.gelesen();
    assert_eq!(t.planwahl(), Some(tragangaben::wand(&t.p.book, id)));
}

/// Türen und Fenster haben im Plan einen anderen Sprung als Wände.
#[test]
fn oeffnung_im_anderen_geschoss() {
    let mut t = Tisch::neu(GROSS);
    let haus = t.p.book.house.as_ref().expect("Haus");
    let aktiv = t.p.book.index();
    let (ebene, id) = (0..haus.levels.len())
        .filter(|ix| *ix != aktiv)
        .find_map(|ix| {
            let doc = haus.doc(&t.p.doc, ix);
            let i = doc.items.iter().find(|i| i.kind.is_opening())?;
            Some((ix, i.id))
        })
        .expect("Öffnung in einem anderen Geschoss");
    let key = t.p.book.identity.key(&format!("item/{id}"));
    assert!(t.p.tragwerk_oeffnen());
    t.gelesen();
    t.p.tragwerk.ziel = Some(key.clone());
    t.ruhe();
    assert_eq!(t.planwahl(), Some(key));
    t.klick("Im Plan zeigen");
    assert!(!t.p.tragwerk.open);
    assert_eq!((t.p.book.index(), t.p.sel), (ebene, Some(id)));
}

/// Regel 3: Nach einer Änderung im Plan gilt der eingelesene Stand als
/// veraltet, bis er neu gelesen ist.
#[test]
fn modell_geaendert_und_neu_eingelesen() {
    let mut t = Tisch::neu(GROSS);
    t.leiste("Tragwerk");
    t.gelesen();
    let vorher = t.p.tragwerk.stand.clone().unwrap();
    t.klick("Geotechnik");

    let tuer = t.teil(Kind::Door);
    assert!(t.p.execute(&[Op::Delete { id: tuer }]));
    t.p.tragwerk.open = true;
    assert!(t.sieht("Modell geändert"));
    t.klick("Neu einlesen");
    t.gelesen();
    let nachher = t.p.tragwerk.stand.clone().unwrap();
    assert_ne!(vorher.digest, nachher.digest);
    assert!(!t.sieht("Modell geändert"));
    assert!(t.sieht("Geotechnik  ⌄"));

    // Nach der Rücknahme im Plan passt wieder der erste Stand.
    t.p.tragwerk.open = false;
    t.p.history(false);
    t.p.tragwerk.open = true;
    assert!(t.sieht("Modell geändert"));
    t.klick("Neu einlesen");
    t.gelesen();
    assert_eq!(t.p.tragwerk.stand.as_ref().unwrap().digest, vorher.digest);
}

fn stand(t: &Tisch) -> Value {
    let daten = t.p.tragwerk.platz.as_ref().unwrap().stand().unwrap();
    serde_json::from_slice(&daten).unwrap()
}
fn entwurf(t: &Tisch) -> Value {
    stand(t)["entwurf"].take()
}

mod gesamtmodell;
/// Teile im Tragwerk, die es im Plan nicht gibt.
fn eigene_teile(t: &Tisch) -> usize {
    let v = stand(t);
    let plan = v["grundlage"]["teile"].as_array().unwrap();
    let im_plan = |id: &Value| plan.iter().any(|p| p["token"] == *id);
    let teile = v["entwurf"]["system"]["teile"].as_array().unwrap();
    teile.iter().filter(|k| !im_plan(&k["id"])).count()
}
/// Öffnet das Tragwerk und legt dort einen eigenen Stab an.
fn mit_eingabe() -> Tisch {
    let mut t = Tisch::neu(GROSS);
    t.leiste("Tragwerk");
    t.gelesen();
    assert_eq!(eigene_teile(&t), 0);
    // „System“ verlässt die große 3D-Ansicht. S legt dort einen Stab an.
    t.klick("System");
    t.taste(Key::S, Modifiers::NONE);
    assert!(t.p.tragwerk.eingaben());
    assert_eq!(eigene_teile(&t), 1);
    t
}
fn tuer_entfernen(t: &mut Tisch) {
    let tuer = t.teil(Kind::Door);
    assert!(t.p.execute(&[Op::Delete { id: tuer }]));
    t.p.tragwerk.open = true;
}
/// Liest den Stand aus dem Projekt neu ein, wenn der Bereich wieder aufgeht.
fn wieder_oeffnen(t: &mut Tisch) {
    t.p.tragwerk.open = true;
    t.bild(vec![], Modifiers::NONE);
    t.gelesen();
}

/// STR-13: Eigene Eingaben gehen mit dem geänderten Modell weiter.
#[test]
fn eingaben_gehen_beim_einlesen_nicht_verloren() {
    let mut t = mit_eingabe();
    assert!(t.sieht("Nicht gesichert"));
    tuer_entfernen(&mut t);
    assert!(t.sieht("Modell geändert"));
    t.klick("Neu einlesen");
    t.gelesen();
    assert!(!t.sieht("Modell geändert"));
    assert!(t.p.tragwerk.eingaben());
    assert_eq!(eigene_teile(&t), 1);
}

/// Strg+Z gilt dem Tragwerk, nicht dem Plan dahinter.
#[test]
fn ruecknahme_im_tragwerk_laesst_den_plan_stehen() {
    let mut t = mit_eingabe();
    let revision = t.p.revision.current();
    t.taste(Key::Z, STRG);
    assert_eq!(t.p.revision.current(), revision);
    assert!(!t.p.tragwerk.eingaben());
    assert_eq!(eigene_teile(&t), 0);
}

struct Ordner(std::path::PathBuf);
impl Drop for Ordner {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// STR-13: Speichern nimmt die Eingaben mit, Öffnen bringt sie zurück.
#[test]
fn eingaben_stehen_in_der_projektdatei() {
    let name = format!("STR-13-Bereich-{}", crate::ausgabe::uid());
    let ordner = Ordner(std::env::temp_dir().join(name));
    std::fs::create_dir_all(&ordner.0).unwrap();
    let datei = ordner.0.join("Tragwerk.kplan");
    let mut t = mit_eingabe();
    t.p.save_to(&datei, "kplan").unwrap();
    let schritte = t.p.back.len();
    assert!(t.p.save("kplan"));
    assert_eq!(t.p.back.len(), schritte + 1);
    assert!(!t.p.tragwerk.eingaben());
    assert!(!t.sieht("Nicht gesichert") && !t.sieht("Modell geändert"));
    let nummer = |p: &Plan| p.book.tragwerksstand.stand.as_ref().map(|s| s.nummer);
    assert_eq!(nummer(&t.p), Some(1));
    // Ohne neue Eingabe entsteht keine weitere Fassung.
    assert!(t.p.save("kplan"));
    assert_eq!((nummer(&t.p), t.p.back.len()), (Some(1), schritte + 1));

    let (doc, book, _) = crate::modellkern::load(&datei).unwrap();
    let mut t = Tisch::neu(GROSS);
    t.p.load_project(doc, book, "STR-13 Wieder geöffnet");
    assert!(t.p.tragwerk_oeffnen());
    t.gelesen();
    assert_eq!(eigene_teile(&t), 1);
    assert!(!t.p.tragwerk.eingaben() && !t.sieht("Modell geändert"));
}

/// Eine Rücknahme im Plan bringt auch im Tragwerk den vorigen Stand.
#[test]
fn ruecknahme_im_plan_erreicht_das_tragwerk() {
    let mut t = mit_eingabe();
    t.p.tragwerk_sichern().unwrap();
    t.p.tragwerk.open = false;
    t.p.history(false);
    assert!(t.p.book.tragwerksstand.stand.is_none());
    wieder_oeffnen(&mut t);
    assert_eq!(eigene_teile(&t), 0);
    t.p.tragwerk.open = false;
    t.p.history(true);
    wieder_oeffnen(&mut t);
    assert_eq!(eigene_teile(&t), 1);
    assert!(!t.p.tragwerk.eingaben());
}

/// Regel 3 und zurück: Passt das Modell wieder, gilt der gesicherte Stand
/// unverändert, solange im Tragwerk niemand etwas eingegeben hat.
#[test]
fn modell_geaendert_und_zurueck_behaelt_den_gesicherten_stand() {
    let mut t = mit_eingabe();
    t.p.tragwerk_sichern().unwrap();
    let vorher = entwurf(&t);
    tuer_entfernen(&mut t);
    t.klick("Neu einlesen");
    t.gelesen();
    assert!(
        t.p.tragwerk.eingaben(),
        "Der Abgleich ist noch nicht gesichert"
    );
    assert_eq!(eigene_teile(&t), 1);
    t.p.tragwerk.open = false;
    t.p.history(false);
    t.p.tragwerk.open = true;
    t.klick("Neu einlesen");
    t.gelesen();
    assert!(!t.p.tragwerk.eingaben());
    assert!(entwurf(&t) == vorher);
}

/// Zwei Stände: Die Person entscheidet, nichts verschwindet still.
#[test]
fn anderer_stand_im_projekt_fragt_nach() {
    let mut leer = Tisch::neu(GROSS);
    assert!(leer.p.tragwerk_oeffnen());
    leer.gelesen();
    let daten = leer.p.tragwerk.platz.as_ref().unwrap().stand().unwrap();
    for (wahl, teile) in [
        ("Eigene Eingaben behalten", 1),
        ("Stand aus dem Projekt laden", 0),
    ] {
        let mut t = mit_eingabe();
        assert!(t.p.tragwerksstand_sichern(daten.clone()).unwrap());
        assert!(t.sieht("Im Projekt liegt ein anderer Stand"));
        assert!(t.p.tragwerk_sichern().is_err());
        assert_eq!(eigene_teile(&t), 1);
        t.klick(wahl);
        t.gelesen();
        assert_eq!(eigene_teile(&t), teile, "{wahl}");
        assert!(!t.sieht("Im Projekt liegt ein anderer Stand"));
        t.p.tragwerk_sichern().unwrap();
        assert!(!t.p.tragwerk.eingaben());
    }
}

/// Ein Stand aus einer neueren Fassung wird weder geöffnet noch ersetzt.
#[test]
fn unlesbarer_stand_bleibt_im_projekt() {
    let mut t = mit_eingabe();
    t.p.tragwerk_sichern().unwrap();
    let mut v = serde_json::to_value(&t.p.book).unwrap();
    v["tragwerksstand"]["stand"]["daten"] = r#"{"format":"kionov.plan-tragwerk/9"}"#.into();
    let book: Book = serde_json::from_value(v).unwrap();
    let doc = t.p.doc.clone();
    t.p.load_project(doc, book.clone(), "STR-13 Neuere Fassung");
    assert!(t.p.tragwerk_oeffnen());
    t.bild(vec![], Modifiers::NONE);
    t.p.tragwerk_abwarten().unwrap();
    assert!(t.sieht("lässt sich nicht öffnen"));
    assert!(t.p.tragwerk.platz.is_none());
    t.p.tragwerk_sichern().unwrap();
    assert!(t.p.book.tragwerksstand == book.tragwerksstand);
}

/// Freigaben und Import sind vom Tragwerk aus erreichbar.
#[test]
fn freigaben_und_import_oeffnen() {
    let mut t = mit_eingabe();
    t.klick("Geotechnik");
    t.klick("Projekt  ⌄");
    t.klick("Freigaben und Import");
    assert!(t.sieht("Im Projekt liegt noch kein Tragwerksstand."));
    assert!(!t.p.tragwerk.tasten, "Tasten gehören dem Dialog");
    t.klick("Ins Projekt übernehmen");
    assert!(t.sieht("Fassung 1") && !t.p.tragwerk.eingaben());
    t.klick("Schließen");
    assert!(!t.p.tragwerk.projektstand);
}

#[test]
fn einlesen_laesst_sich_abbrechen() {
    let (doc, book) = referenzhaus();
    assert!(lesen(&doc, &book, 1, 0, &AtomicBool::new(true)).is_err());

    let mut t = Tisch::neu(GROSS);
    assert!(t.p.tragwerk_oeffnen());
    // Ein Lauf, der von selbst nie fertig wird.
    let (_tx, post) = channel();
    let stop = Arc::new(AtomicBool::new(false));
    t.p.tragwerk.lauf = Some(Lauf {
        post,
        stop: stop.clone(),
    });
    assert!(t.sieht("Das Modell wird eingelesen"));
    t.klick("Abbrechen");
    assert!(stop.load(Ordering::Relaxed));
    assert!(t.sieht("Das Einlesen ist abgebrochen"));
    assert!(t.p.tragwerk.lauf.is_none());
    t.klick("Modell einlesen");
    t.gelesen();
    assert!(t.sieht("Im Plan zeigen"));
}

/// PLAN behält Suche und Hilfe, die Zeichentasten ruhen.
#[test]
fn kuerzel_ohne_konflikt() {
    let mut t = Tisch::neu(GROSS);
    t.leiste("Tragwerk");
    t.gelesen();
    let werkzeug = t.p.tool;
    for k in [Key::W, Key::T, Key::P, Key::R] {
        t.taste(k, Modifiers::NONE);
        assert!(t.p.tragwerk.open && t.p.tool == werkzeug, "{k:?}");
    }
    t.taste(Key::K, STRG);
    assert!(t.p.entry.open && !t.p.entry.startseite());
    t.bild(vec![], Modifiers::NONE);
    assert!(!t.p.tragwerk.tasten);
    t.p.entry = Default::default();
    // Erst nach einem Bild ohne die Suche gehören die Tasten wieder PLAN.
    t.bild(vec![], Modifiers::NONE);
    t.taste(Key::F1, Modifiers::NONE);
    assert!(t.p.help_open);
}

/// Neues Projekt, neuer Bereich. Kein Stand wandert mit.
#[test]
fn projektwechsel_leert_den_bereich() {
    let mut t = Tisch::neu(GROSS);
    t.leiste("Tragwerk");
    t.gelesen();
    let (doc, book) = referenzhaus();
    t.p.load_project(doc, book, "STR-12 Zweites Projekt");
    assert!(!t.p.tragwerk.open && t.p.tragwerk.platz.is_none());
}

#[test]
fn vier_fensterbreiten() {
    for breite in [1440., 1280., 1024., 720.] {
        let mut t = Tisch::neu(vec2(breite, 720.));
        assert!(t.p.tragwerk_oeffnen());
        t.gelesen();
        for text in ["Im Plan zeigen", "Suchen"] {
            assert!(t.sieht(text), "{text} bei {breite}");
        }
        let door = t.teil(Kind::Door);
        assert!(t.p.execute(&[Op::Delete { id: door }]));
        t.p.tragwerk.open = true;
        for text in ["Modell geändert", "Neu einlesen", "Im Plan zeigen"] {
            assert!(t.sieht(text), "{text} bei {breite}");
        }
    }
}

/// Offener Auftrag mit einem Maß und einem Fundament.
fn auftrag_im_projekt(t: &mut Tisch) {
    assert!(t.p.tragwerk_oeffnen());
    t.gelesen();
    // Innenwand im Keller, ein anderes Geschoss als das aktive.
    let wand = tragangaben::wand(&t.p.book, 84);
    let mut v = stand(t);
    v["entwurf"]["bemessung"] = serde_json::json!({"auftrag": {
        "schema": "kionov.tragwerk-aenderung/1", "projekt": "", "revision": "", "digest": "",
        "lauf": "", "person": "Softwaretest", "kennung": "Test", "freigabe": false,
        "aenderungen": [{
            "bauteil": wand, "angabe": "Wanddicke", "vorher": "120", "nachher": "150",
            "einheit": "mm", "nachweis": "Synthetisch"
        }],
        "fundamente": [{
            "bauteil": wand, "kennung": format!("{wand} · Fundament"), "art": "Einzelfundament",
            "masse_m": [1.2, 1.2, 0.5], "sohlenmitte_m": [4., 5.5, -3.71], "winkel_grad": 0.,
            "nachweis": "Synthetisch", "offen": []
        }]
    }});
    let daten = serde_json::to_vec(&v).unwrap();
    assert!(t.p.tragwerksstand_sichern(daten).unwrap());
    t.gelesen();
}

/// STR-18: Der Auftrag aus der Bemessung geht nach einem Klick in den Plan und
/// ist nach der Rücknahme wieder offen.
#[test]
fn aenderungsauftrag_ausfuehren_und_zuruecknehmen() {
    let mut t = Tisch::neu(GROSS);
    auftrag_im_projekt(&mut t);
    let dicke = |t: &Tisch| {
        let h = t.p.book.house.as_ref().unwrap();
        let teil = h.doc(&t.p.doc, 0).items.iter().find(|i| i.id == 84);
        teil.unwrap().thick
    };
    assert!(t.sieht("1 Maß und 1 Fundament im Modell offen"));
    t.klick("Prüfen und ausführen");
    assert!(t.sieht("Das ist keine Freigabe"));
    assert_eq!(dicke(&t), 0.12, "Die Vorschau ändert nichts");
    t.klick("Im Modell ändern");
    t.gelesen();
    assert_eq!(dicke(&t), 0.15);
    assert!(!t.sieht("Modell geändert"));
    assert!(t.sieht("1 Fundament im Modell offen"));

    let fundamente = |t: &Tisch| t.p.book.volumes.footings.items.len();
    t.klick("Prüfen und ausführen");
    t.klick("Höhenbezug wählen");
    let platte = "Rohplatte · Oberkante 0,00 m darunter";
    let (zeile, _) = t
        .texte()
        .into_iter()
        .find(|(x, _)| x.contains(platte))
        .expect("Unterste Platte als Bezug");
    t.klick(&zeile);
    t.klick("Im Modell ändern");
    t.gelesen();
    assert_eq!(fundamente(&t), 1);
    assert!(!t.sieht("Änderungen aus der Bemessung"));

    t.p.tragwerk.open = false;
    t.p.history(false);
    t.p.tragwerk.open = true;
    assert_eq!((fundamente(&t), dicke(&t)), (0, 0.15));
    t.klick("Neu einlesen");
    t.gelesen();
    assert!(t.sieht("1 Fundament im Modell offen"));
}

/// STR-18: Der Dialog bleibt auch bei 720 Punkten ganz im Fenster, mit und ohne
/// gewählten Höhenbezug.
#[test]
fn aenderungsauftrag_passt_in_das_schmale_fenster() {
    let mut t = Tisch::neu(vec2(720., 640.));
    auftrag_im_projekt(&mut t);
    t.klick("Prüfen und ausführen");
    let passt = |t: &mut Tisch, wann: &str| {
        for text in ["Im Modell ändern", "Abbrechen"] {
            assert!(t.sieht(text), "{text} {wann}");
        }
        let id = Id::new("tragwerk-auftrag-fenster");
        let r = t.c.memory(|m| m.area_rect(id)).expect("Dialog");
        let fenster = Rect::from_min_size(Pos2::ZERO, t.groesse);
        assert!(fenster.contains_rect(r), "{r:?} {wann}");
    };
    passt(&mut t, "ohne Bezug");
    t.klick("Höhenbezug wählen");
    let bezug = t
        .texte()
        .into_iter()
        .find(|(x, _)| x.contains("Rohplatte · Oberkante"))
        .expect("Platte als Bezug")
        .0;
    t.klick(&bezug);
    assert!(t.sieht(&bezug), "Der gewählte Bezug steht im Dialog");
    passt(&mut t, "mit Bezug");
}

/// STR-17: Eine in PLAN übernommene Annahme steht nach dem Einlesen beim
/// KI-Agenten des Tragwerks und ändert erst nach der Vorschau etwas.
#[test]
fn annahme_aus_plan_erreicht_das_tragwerk() {
    use crate::agent::tragwerk::tests::annehmen;
    let mut t = Tisch::neu(vec2(1440., 2400.));
    let key = tragangaben::wand(&t.p.book, t.teil(Kind::Wall));
    let frage = "Trägt diese Wand die Treppe?";
    annehmen(&mut t.p, &key, "offene_frage", frage.into());
    assert!(t.p.tragwerk_oeffnen());
    t.p.tragwerk.ziel = Some(key.clone());
    t.gelesen();
    assert_eq!(t.planwahl().as_deref(), Some(key.as_str()));
    let offen = |t: &Tisch| {
        let v = stand(t);
        let teile = v["entwurf"]["system"]["teile"].as_array().unwrap();
        let k = teile.iter().find(|k| k["id"] == key.as_str()).unwrap();
        k["offen"].as_str().unwrap().contains(frage)
    };
    assert!(!offen(&t) && !t.p.tragwerk.eingaben());
    t.taste(Key::J, STRG);
    assert!(t.sieht("Angaben aus PLAN"));
    t.klick("Alle auswählen");
    t.klick("In der Vorschau prüfen");
    assert!(!offen(&t) && !t.p.tragwerk.eingaben());
    t.klick("Vorschlag übernehmen");
    assert!(offen(&t) && t.p.tragwerk.eingaben());
    t.p.tragwerk_sichern().unwrap();
    // Rücknahme im Plan: Die Eingabe im Tragwerk geht mit zurück.
    t.p.tragwerk.open = false;
    t.p.history(false);
    wieder_oeffnen(&mut t);
    assert!(!offen(&t));
}

#[test]
fn cae_w42_vom_netz_zur_wand_und_zurueck() {
    let mut t = Tisch::neu(vec2(2560., 1440.));
    let g = &crate::referenzumbau::GEBAEUDE;
    t.p.show_reference(g, crate::referenzgebaeude::bauen(g).unwrap());
    t.p.entry.open = false;
    t.p.perspective = false;
    assert!(t.p.switch_floor(0));
    let start = t.teil(Kind::Wall);
    t.p.select(Some(start));
    t.p.rahmen.cae.daten = Some(true);
    t.p.fit = true;
    t.ruhe();
    let ort = (t.p.center,t.p.scale);
    let key = tragangaben::wand(&t.p.book,42);
    assert!(t.p.tragwerk_oeffnen());
    t.gelesen();
    t.taste(Key::N, Modifiers::NONE);
    t.klick("z. B. W42");
    t.bild(vec![Event::Text("W42".into())], Modifiers::NONE);
    t.klick("W42 im Plan");
    assert_eq!((t.p.book.index(), t.p.sel), (2,Some(42)));
    assert!(t.sieht("Netzprüfung offen"));
    assert_eq!(t.p.section.panes.fitted, Some((t.p.center,t.p.scale)));
    t.klick("Alle ungeklärten Treffer wählen");
    assert!(t.sieht("Tragangaben übernehmen"));
    assert!(t.p.rahmen.cae.tragliste.markiert(&key, t.p.modellrevision()));
    t.klick("Geschoss");
    assert!(!t.p.rahmen.cae.tragliste.markiert(&key,t.p.modellrevision()));
    assert!(t.sieht("Filter geändert"));
    let schritte = t.p.back.len();
    t.klick("tragend");
    t.klick("Quelle, z. B. Tragwerksplan");
    t.bild(vec![Event::Text("Referenzprobe".into())], Modifiers::NONE);
    t.taste(Key::Enter, Modifiers::NONE);
    assert!(t.p.book.tragangaben.zu(&key).is_none());
    t.klick("Stand, z. B. Index B oder Datum");
    t.bild(vec![Event::Text("Index C".into())], Modifiers::NONE);
    t.taste(Key::Enter, Modifiers::NONE);
    let angabe = t.p.book.tragangaben.zu(&key).unwrap();
    assert!(angabe.tragend && angabe.quelle=="Referenzprobe" && angabe.stand=="Index C");
    assert_eq!(t.p.back.len(),schritte+1);
    t.taste(Key::Z, STRG);
    assert!(t.p.book.tragangaben.zu(&key).is_none());
    t.taste(Key::Y, STRG);
    assert!(t.p.book.tragangaben.zu(&key).is_some());
    t.klick("Auch geklärte Bauteile zeigen");
    t.klick("Wand 42 einblenden · Filter lösen");
    assert!(t.sieht("Im Plan"));
    let wandort = (t.p.center, t.p.scale);
    t.klick("Material im Tragwerk");
    t.klick("Neu einlesen");
    t.gelesen();
    t.ruhe();
    assert_eq!(t.planwahl(),Some(key.clone()));
    assert!(t.sieht("Material"));
    t.klick("Im Plan zeigen");
    t.ruhe();
    assert_eq!((t.p.center, t.p.scale), wandort);
    t.klick("Zurück zum Modellort");
    assert_eq!((t.p.book.index(), t.p.sel), (0,Some(start)));
    assert_eq!((t.p.center,t.p.scale),ort);
}
