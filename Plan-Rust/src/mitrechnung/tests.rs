//! LIVE-01 · Prüffälle. Die Sollwerte stehen von Hand gerechnet unter
//! `Test/LIVE-01/Pruefblatt.csv`. Die Prüffächer rechnen mit künstlichen
//! Preisen: 100 € je Meter Wand, 500 € je Quadratmeter Fenster.
use super::{
    anzeige::{self, *},
    dienst::{Dienst, Lage, ABSTURZ},
    leiste::Feld,
    prueffach::{Art, Prueffach, Zaehler},
    *,
};
use crate::{
    app::Plan,
    kern::{Kind, Pt},
    oeffnung,
    referenzgebaeude::{leer, wand, zeichnen, Achse},
};
use eframe::egui::*;
use std::time::{Duration, Instant};

const SOFORT: Duration = Duration::ZERO;
/// Länger als jede Prüfung wartet. Endet nur durch einen Abbruch.
const EWIG: Duration = Duration::from_secs(600);
const GEDULD: Duration = Duration::from_secs(30);
const WAND: Achse = (Pt { x: 0., y: 0. }, Pt { x: 5., y: 0. });

fn dienst(faecher: &[&Prueffach]) -> Dienst {
    let mut d = Dienst::mit(faecher.iter().map(|f| Arc::new((*f).clone()) as Arc<dyn Rechner>).collect());
    d.ruhe = SOFORT;
    d
}
fn plan(faecher: &[&Prueffach]) -> Box<Plan> {
    plan_in(&Context::default(), faecher)
}
fn plan_in(c: &Context, faecher: &[&Prueffach]) -> Box<Plan> {
    let mut p = Box::new(Plan::new(c));
    p.entry.open = false;
    p.replace(Doc::default(), "LIVE-01");
    p.leer_typen();
    p.konto.ohne_ki();
    p.mitrechnung.dienst = dienst(faecher);
    p
}
fn takt(p: &mut Plan) {
    let revision = p.modellrevision();
    p.mitrechnung.dienst.takt(revision, &p.doc, &p.book, None);
}
fn warten(p: &mut Plan, bis: impl Fn(&Plan) -> bool) {
    let beginn = Instant::now();
    loop {
        takt(p);
        if bis(p) {
            return;
        }
        assert!(beginn.elapsed() < GEDULD, "Der Rechendienst antwortet nicht.");
        std::thread::sleep(Duration::from_millis(1));
    }
}
fn fertig(p: &mut Plan) {
    warten(p, |p| p.mitrechnung.dienst.fertig(p.modellrevision()));
}
fn wandzug(p: &mut Plan, achse: Achse) {
    zeichnen(p, 2.8, &[(achse, 0.3)]).unwrap();
}
fn fenster(p: &mut Plan) -> u32 {
    oeffnung::Auftrag::Setzen {
        wand: wand(p, WAND).unwrap(),
        mitte: 2.5,
        bauart: "fenster_dk".into(),
        breite: Some(1.),
        hoehe: Some(1.2),
        bruestung: Some(0.9),
        band: None,
        richtung: None,
        verschattung: None,
    }
    .ausfuehren(p)
    .unwrap();
    p.doc.items.iter().find(|i| i.kind == Kind::Window).unwrap().id
}
fn verbreitern(p: &mut Plan, id: u32, breite: f64) {
    oeffnung::Auftrag::Masse { id, bezug: Default::default(), breite: Some(breite), hoehe: None, bruestung: None }
        .ausfuehren(p)
        .unwrap();
}
fn kosten(p: &Plan) -> Feldtext {
    feldtext(&p.mitrechnung.dienst, Fach::Kosten, p.modellrevision(), false)
}
#[track_caller]
fn soll(p: &Plan, wert: &str, aenderung: Option<&str>) {
    let t = kosten(p);
    assert_eq!((t.lage, t.wert.as_str(), t.aenderung.as_deref()), (Lage::Aktuell, wert, aenderung));
}
fn stand(guete: Guete, wert: f64, einheit: &str, offen: usize) -> Stand {
    Stand {
        guete,
        werte: vec![Kennwert { name: "Wert".into(), wert, einheit: einheit.into() }],
        offen: (0..offen).map(|i| format!("Angabe {i}")).collect(),
        ..Default::default()
    }
}

#[test]
fn zahlen_und_teilsummen_sind_eindeutig() {
    assert_eq!(zahl(1_234_567., 0), "1.234.567");
    assert_eq!(zahl(999., 0), "999");
    assert_eq!(zahl(-1234.5, 1), "−1.234,5");
    assert_eq!(zahl(-0.04, 1), "0,0", "Null trägt kein Vorzeichen");
    let text = |f, g, w, e, o| hauptwert(f, &stand(g, w, e, o));
    use Guete::*;
    assert_eq!(text(Fach::Kosten, Gerechnet, 412_345., "EUR", 0).unwrap(), "412.345 €");
    assert_eq!(text(Fach::Kosten, Ueberschlag, 412_345., "EUR", 0).unwrap(), "ca. 412.300 €");
    // Fehlt ein Preis, steht nie ein nackter Betrag in der Leiste.
    for g in [Gerechnet, Ueberschlag] {
        assert!(text(Fach::Kosten, g, 412_345., "EUR", 2).unwrap().starts_with("bisher "));
        assert!(einordnung(Fach::Kosten, &stand(g, 412_345., "EUR", 2)).contains("noch nicht der Gesamtpreis: 2 Angaben fehlen"));
    }
    assert_eq!(text(Fach::Energie, Ueberschlag, 6.2, "kW", 1).unwrap(), "ca. 6,2 kW");
    // Ein offenes Fach zeigt keinen Wert, auch wenn eine Zahl mitkommt.
    assert_eq!(text(Fach::Kosten, Offen, 0., "EUR", 1), None);
}

/// Abnahmefall: Wand, Fenster, vergrößern, zurück, wiederholen, anderes Projekt.
#[test]
fn leiste_nennt_nur_werte_des_eigenen_fachs() {
    // Der Wärmeverlust gehört zur Energie, die Raumluft bleibt ohne Luftmenge offen.
    let verlust = stand(Guete::Ueberschlag, 88., "W/K", 1);
    assert_eq!(hauptwert(Fach::Energie, &verlust).as_deref(), Some("ca. 88,0 W/K"));
    assert_eq!(hauptwert(Fach::Raumluft, &verlust), None);
    let luft = stand(Guete::Ueberschlag, 540., "m³/h", 1);
    assert_eq!(hauptwert(Fach::Raumluft, &luft).as_deref(), Some("ca. 540 m³/h"));
    // Ab der Grenze des Überschlags steht keine Zahl mehr.
    let decke = |v| hauptwert(Fach::Tragwerk, &stand(Guete::Ueberschlag, v, "%", 0));
    assert_eq!(decke(268.).as_deref(), Some("ca. 268 %"));
    assert_eq!(decke(999.).as_deref(), Some("Trägt nicht"));
}
#[test]
fn leiste_folgt_jedem_schritt_auch_zurueck_und_beim_projektwechsel() {
    let mut p = plan(&[&Prueffach::neu(Fach::Kosten, Art::Zaehlen, SOFORT)]);
    fertig(&mut p);
    soll(&p, "ca. 0 €", None);
    wandzug(&mut p, WAND);
    assert_eq!(kosten(&p).lage, Lage::Veraltet, "Noch vor dem nächsten Takt gilt der alte Wert nicht mehr");
    fertig(&mut p);
    soll(&p, "ca. 500 €", Some("+500 €"));
    let id = fenster(&mut p);
    fertig(&mut p);
    soll(&p, "ca. 1.100 €", Some("+600 €"));
    verbreitern(&mut p, id, 2.);
    fertig(&mut p);
    soll(&p, "ca. 1.700 €", Some("+600 €"));
    p.projektschritt(false);
    assert_eq!(kosten(&p).lage, Lage::Veraltet);
    assert_eq!(kosten(&p).aenderung, None);
    fertig(&mut p);
    soll(&p, "ca. 1.100 €", Some("−600 €"));
    p.projektschritt(true);
    fertig(&mut p);
    soll(&p, "ca. 1.700 €", Some("+600 €"));

    // Das andere Projekt beginnt ohne alten Wert und ohne Bezug darauf.
    let mut q = leer("LIVE-01 B");
    wandzug(&mut q, (Pt::new(0., 0.), Pt::new(3., 0.)));
    p.load_project(q.doc.clone(), q.book.clone(), "LIVE-01 B");
    let t = kosten(&p);
    assert_eq!((t.lage, t.wert.as_str()), (Lage::Wartet, "Wird berechnet"));
    fertig(&mut p);
    soll(&p, "ca. 300 €", None);
}

/// Zwei frisch geladene Projekte haben dieselbe Uhrzeit [0, 0].
#[test]
fn ergebnis_des_vorigen_projekts_taucht_nicht_mehr_auf() {
    let langsam = Prueffach::neu(Fach::Kosten, Art::Zaehlen, EWIG);
    let mut p = plan(&[&langsam]);
    let q = leer("LIVE-01 B");
    warten(&mut p, |_| Zaehler::lesen(&langsam.zaehler.begonnen) == 1);
    let vorher = p.modellrevision();
    p.load_project(q.doc.clone(), q.book.clone(), "LIVE-01 B");
    assert_eq!(p.modellrevision(), vorher);
    warten(&mut p, |_| Zaehler::lesen(&langsam.zaehler.begonnen) == 2);
    assert_eq!(Zaehler::lesen(&langsam.zaehler.abgebrochen), 1);
    assert_eq!(kosten(&p).lage, Lage::Wartet);
}

#[test]
fn schnelle_schritte_ergeben_einen_lauf() {
    let f = Prueffach::neu(Fach::Kosten, Art::Zaehlen, SOFORT);
    let mut p = plan(&[&f]);
    fertig(&mut p);
    p.mitrechnung.dienst.ruhe = EWIG;
    wandzug(&mut p, WAND);
    takt(&mut p);
    let id = fenster(&mut p);
    takt(&mut p);
    verbreitern(&mut p, id, 2.);
    takt(&mut p);
    assert_eq!(Zaehler::lesen(&f.zaehler.begonnen), 1, "In der Ruhezeit beginnt nichts");
    p.mitrechnung.dienst.ruhe = SOFORT;
    fertig(&mut p);
    assert_eq!(Zaehler::lesen(&f.zaehler.begonnen), 2);
    soll(&p, "ca. 1.700 €", Some("+1.700 €"));
    let v = p.mitrechnung.dienst.vorher(Fach::Kosten).unwrap();
    assert!(v.schritte >= 3 && bezug(v).contains("letzten"), "{v:?}");
}

/// Das langsame Fach hält weder das schnelle noch die Oberfläche auf. Ein
/// neuer Schritt bricht den alten Lauf ab, und es läuft nie mehr als einer.
#[test]
fn langsames_fach_laesst_die_oberflaeche_frei_und_bricht_ab() {
    let schnell = Prueffach::neu(Fach::Kosten, Art::Zaehlen, SOFORT);
    let langsam = Prueffach::neu(Fach::Tragwerk, Art::Zaehlen, EWIG);
    let mut t = Tisch::neu(&[&schnell, &langsam], vec2(1440., 900.));
    let beginn = Instant::now();
    for n in 1..=4 {
        wandzug(&mut t.p, (Pt::new(0., n as f64), Pt::new(5., n as f64)));
        t.bis(|p| kosten(p).lage == Lage::Aktuell && Zaehler::lesen(&langsam.zaehler.begonnen) == n);
        soll(&t.p, &format!("ca. {} €", zahl(500. * n as f64, 0)), (n > 1).then_some("+500 €"));
        assert_eq!(Zaehler::lesen(&langsam.zaehler.abgebrochen), n - 1);
        // Das Fenster zeichnet weiter, während das Fach rechnet.
        for _ in 0..10 {
            t.bild(vec![]);
        }
        assert_eq!(t.p.mitrechnung.dienst.laeufe(), 1);
    }
    assert!(beginn.elapsed() < EWIG / 4, "Die Oberfläche hat auf das langsame Fach gewartet");
    assert_eq!(Zaehler::lesen(&langsam.zaehler.hoechstens), 1);
    // Mit dem Fenster endet auch der letzte Lauf.
    drop(t);
    let ende = Instant::now();
    while Zaehler::lesen(&langsam.zaehler.abgebrochen) < 4 {
        assert!(ende.elapsed() < GEDULD);
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// Die erste Rückmeldung gilt für den heutigen Stand, ersetzt aber weder das
/// Ergebnis noch den Bezug der Änderung.
#[test]
fn erste_rueckmeldung_kommt_vor_dem_ergebnis() {
    let mut f = Prueffach::neu(Fach::Kosten, Art::Zweistufig, SOFORT);
    let mut p = plan(&[&f]);
    wandzug(&mut p, WAND);
    fertig(&mut p);
    soll(&p, "ca. 500 €", None);
    assert!(p.mitrechnung.dienst.zwischen(Fach::Kosten, p.modellrevision()).is_none());
    // Gleiches Fach, nun mit langer Rechnung.
    f.dauer = EWIG;
    p.mitrechnung.dienst = dienst(&[&f]);
    wandzug(&mut p, (Pt::new(0., 4.), Pt::new(5., 4.)));
    warten(&mut p, |p| p.mitrechnung.dienst.zwischen(Fach::Kosten, p.modellrevision()).is_some());
    let r = p.modellrevision();
    let d = &p.mitrechnung.dienst;
    let m = meldungen(d, r);
    assert_eq!((m.len(), m[0].1, m[0].2.text.as_str()), (1, false, "Wände: 2"));
    assert!(!d.fertig(r) && d.ergebnis(Fach::Kosten).is_none() && d.vorher(Fach::Kosten).is_none());
    assert_eq!(kosten(&p).wert, "Wird berechnet");
    // Nach dem nächsten Schritt gilt sie nicht mehr.
    p.projektschritt(false);
    let r = p.modellrevision();
    assert!(meldungen(&p.mitrechnung.dienst, r).is_empty());
}

#[test]
fn ein_gescheitertes_fach_betrifft_nur_sich_selbst() {
    for (art, grund) in [
        (Art::Absturz, ABSTURZ),
        (Art::Fehler, "Künstlicher Fehler im Prüffach."),
        (Art::KeineZahl, "Die Rechnung lieferte keinen gültigen Zahlenwert."),
    ] {
        let defekt = Prueffach::neu(Fach::Energie, art, SOFORT);
        let mut p = plan(&[&defekt, &Prueffach::neu(Fach::Kosten, Art::Zaehlen, SOFORT)]);
        wandzug(&mut p, WAND);
        fertig(&mut p);
        soll(&p, "ca. 500 €", None);
        let r = p.modellrevision();
        let d = &p.mitrechnung.dienst;
        assert_eq!((d.lage(Fach::Energie, r), d.fehler(Fach::Energie)), (Lage::Fehler, Some(grund)), "{art:?}");
        assert_eq!(feldtext(d, Fach::Energie, r, false).wert, "Nicht berechnet");
        assert_eq!(hinweisfeld(d, r).wert, "Wird geprüft", "Tragwerk und Raumluft fehlen in dieser Prüfung");
        // Kein erneuter Versuch am selben Stand, aber einer nach dem nächsten Schritt.
        for _ in 0..5 {
            takt(&mut p);
        }
        assert_eq!(Zaehler::lesen(&defekt.zaehler.begonnen), 1);
        wandzug(&mut p, (Pt::new(0., 4.), Pt::new(5., 4.)));
        fertig(&mut p);
        assert_eq!(Zaehler::lesen(&defekt.zaehler.begonnen), 2);
        soll(&p, "ca. 1.000 €", Some("+500 €"));
    }
}

#[test]
fn ausgeblendet_ruht_der_dienst_und_die_wahl_bleibt_erhalten() {
    let f = Prueffach::neu(Fach::Kosten, Art::Zaehlen, SOFORT);
    let mut t = Tisch::neu(&[&f], vec2(1440., 900.));
    let ordner = std::env::temp_dir().join(format!("kionov-live-01-{}", std::process::id()));
    t.p.mitrechnung.wiederherstellen(ordner.clone());
    t.fertig();
    t.p.run_entry_action(crate::einstieg::Action::Kennzahlen);
    wandzug(&mut t.p, WAND);
    for _ in 0..4 {
        t.bild(vec![]);
    }
    assert!(t.p.mitrechnung.kanten.is_empty());
    assert_eq!(Zaehler::lesen(&f.zaehler.begonnen), 1);
    let mut neu = Mitrechnung::default();
    neu.wiederherstellen(ordner.clone());
    assert!(!neu.sichtbar);
    // Der Knopf in der Statuszeile holt die Leiste mit dem heutigen Stand zurück.
    t.klick_auf("Kennzahlen");
    assert!(t.p.mitrechnung.sichtbar);
    t.fertig();
    soll(&t.p, "ca. 500 €", Some("+500 €"));
    std::fs::remove_file(ordner.join("Kennzahlen.json")).unwrap();
    std::fs::remove_dir(ordner).unwrap();
}

struct Tisch {
    c: Context,
    p: Box<Plan>,
    groesse: Vec2,
    zeit: f64,
}
impl Tisch {
    fn neu(faecher: &[&Prueffach], groesse: Vec2) -> Self {
        let c = Context::default();
        let p = plan_in(&c, faecher);
        Self { c, p, groesse, zeit: 0. }
    }
    fn bild(&mut self, events: Vec<Event>) -> FullOutput {
        self.zeit += 0.05;
        let eingabe = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.groesse)),
            time: Some(self.zeit),
            events,
            focused: true,
            ..Default::default()
        };
        self.c.run(eingabe, |c| self.p.ui(c))
    }
    fn bis(&mut self, ziel: impl Fn(&Plan) -> bool) {
        let beginn = Instant::now();
        while !ziel(&self.p) {
            assert!(beginn.elapsed() < GEDULD, "Die Oberfläche erreicht den Zustand nicht.");
            self.bild(vec![]);
        }
    }
    fn fertig(&mut self) {
        self.bis(|p| p.mitrechnung.dienst.fertig(p.modellrevision()));
        for _ in 0..3 {
            self.bild(vec![]);
        }
    }
    /// Vollständig sichtbare Texte mit ihrer Lage, ohne solche mit „…“.
    fn texte(&mut self) -> Vec<(String, Rect)> {
        self.bild(vec![])
            .shapes
            .iter()
            .filter_map(|s| {
                let Shape::Text(t) = &s.shape else { return None };
                if t.galley.elided {
                    return None;
                }
                let r = Rect::from_min_size(t.pos, t.galley.size());
                s.clip_rect.expand(1.).contains_rect(r).then(|| (t.galley.text().to_owned(), r))
            })
            .collect()
    }
    fn klick(&mut self, pos: Pos2) {
        self.bild(vec![Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            let modifiers = Modifiers::NONE;
            self.bild(vec![Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers }]);
        }
        for _ in 0..3 {
            self.bild(vec![]);
        }
    }
    #[track_caller]
    fn klick_auf(&mut self, text: &str) {
        let r = self.texte().into_iter().find(|(t, _)| t == text);
        self.klick(r.unwrap_or_else(|| panic!("Nicht sichtbar: {text}")).1.center());
    }
    fn feld(&self, feld: Feld) -> Rect {
        self.p.mitrechnung.kanten.iter().find(|(f, _)| *f == feld).expect("Feld fehlt").1
    }
}

#[test]
fn leiste_passt_in_alle_fenster_und_fuehrt_zum_bauteil() {
    for groesse in [vec2(1440., 900.), vec2(1280., 720.), vec2(1024., 620.), vec2(720., 640.)] {
        let mut t = Tisch::neu(&[&Prueffach::neu(Fach::Kosten, Art::Teilsumme, SOFORT)], groesse);
        wandzug(&mut t.p, WAND);
        let id = fenster(&mut t.p);
        t.p.select(None);
        t.fertig();
        let kanten = t.p.mitrechnung.kanten.clone();
        assert_eq!(kanten.len(), 5, "{groesse}");
        let fenster = Rect::from_min_size(Pos2::ZERO, groesse);
        for (i, (feld, r)) in kanten.iter().enumerate() {
            assert!(fenster.contains_rect(*r), "{groesse} {feld:?} {r:?}");
            assert!(kanten[..i].iter().all(|(_, q)| q.right() <= r.left() + 0.5));
        }
        // Die Teilsumme bleibt auch im kleinsten Fenster als solche lesbar.
        let kasten = t.feld(Feld::Fach(Fach::Kosten));
        let texte: Vec<_> = t.texte().into_iter().filter(|(_, r)| kasten.contains(r.center())).collect();
        assert!(texte.iter().any(|(s, _)| s.contains("bisher 1.100 €")), "{groesse} {texte:?}");
        assert!(texte.iter().any(|(s, _)| s.contains("2 offen")), "{groesse} {texte:?}");

        t.klick(kasten.center());
        assert_eq!(t.p.mitrechnung.offen, Some(Feld::Fach(Fach::Kosten)));
        let sichtbar = |t: &mut Tisch, s: &str| t.texte().iter().any(|(x, _)| x.contains(s));
        assert!(sichtbar(&mut t, "noch nicht der Gesamtpreis"), "{groesse}");
        t.klick(t.feld(Feld::Hinweise).center());
        assert!(sichtbar(&mut t, "nur zur Prüfung markiert"), "{groesse}");
        t.klick_auf("Bauteil zeigen");
        assert_eq!(t.p.sel, Some(id), "{groesse}");
        // Esc schließt das Fenster, ein zweiter Klick auf das Feld ebenso.
        for pressed in [true, false] {
            let key = Key::Escape;
            t.bild(vec![Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE }]);
        }
        assert_eq!(t.p.mitrechnung.offen, None, "{groesse}");
        t.klick(t.feld(Feld::Hinweise).center());
        t.klick(t.feld(Feld::Hinweise).center());
        assert_eq!(t.p.mitrechnung.offen, None, "{groesse}");
    }
}

/// Die Zeilen liegen nur unter der Zeichnung. Spalten und Fenster behalten
/// ihre Höhe, und jede Kennzahl bleibt erreichbar.
#[test]
fn seitenspalte_und_fenster_behalten_ihre_hoehe() {
    for groesse in [vec2(720., 640.), vec2(1024., 720.), vec2(1440., 900.)] {
        let mut t = Tisch::neu(&[&Prueffach::neu(Fach::Kosten, Art::Zaehlen, SOFORT)], groesse);
        wandzug(&mut t.p, WAND);
        t.p.workspace.inspector = Some(true);
        t.fertig();
        let lage = |t: &Tisch| {
            let spalte = containers::panel::PanelState::load(&t.c, Id::new("detail")).expect("Spalte").rect;
            (spalte, crate::bereich::feld(&t.c))
        };
        let mit = lage(&t);
        let kanten = t.p.mitrechnung.kanten.clone();
        assert_eq!(kanten.len(), 5, "{groesse}");
        assert!(kanten.iter().all(|(_, r)| r.right() <= mit.0.left() + 0.5), "{groesse} {kanten:?}");
        let betrag = t.texte().iter().any(|(s, _)| s.contains("ca. 500 €"));
        assert!(betrag, "{groesse}: Der Betrag steht nicht vollständig in der Leiste.");
        if groesse.x < 1000. {
            t.klick_auf("+2");
            t.klick_auf("Raumluft");
            assert_eq!(t.p.mitrechnung.offen, Some(Feld::Fach(Fach::Raumluft)));
        }
        t.p.kennzahlen_umschalten();
        for _ in 0..3 {
            t.bild(vec![]);
        }
        assert!(t.p.mitrechnung.kanten.is_empty());
        assert_eq!(lage(&t), mit, "{groesse}");
    }
}

/// Im niedrigen Fenster weicht die Leiste der Sprachbegleitung. Über die
/// Statuszeile kommt sie zurück, die gespeicherte Wahl bleibt gleich.
#[test]
fn leiste_weicht_der_sprachbegleitung_im_niedrigen_fenster() {
    let mut t = Tisch::neu(&[&Prueffach::neu(Fach::Kosten, Art::Zaehlen, SOFORT)], vec2(1280., 720.));
    wandzug(&mut t.p, WAND);
    t.fertig();
    let kanten = |t: &mut Tisch| {
        for _ in 0..3 {
            t.bild(vec![]);
        }
        t.p.mitrechnung.kanten.len()
    };
    assert_eq!(kanten(&mut t), 5);
    for _ in 0..2 {
        t.p.live.open = true;
        assert_eq!(kanten(&mut t), 0);
        assert!(t.p.mitrechnung.sichtbar);
        t.klick_auf("Kennzahlen");
        assert_eq!(kanten(&mut t), 5);
        t.p.live.open = false;
        assert_eq!(kanten(&mut t), 5);
    }
}

#[test]
fn sprung_wartet_auf_eine_offene_bearbeitung_und_meldet_fehlende_bauteile() {
    let mut p = plan(&[]);
    wandzug(&mut p, WAND);
    let id = wand(&p, WAND).unwrap();
    p.meldung_zeigen(0, id);
    assert_eq!(p.sel, Some(id));
    p.select(None);
    p.meldung_zeigen(0, 9999);
    assert_eq!(p.sel, None);
    assert!(p.notice.as_ref().is_some_and(|n| n.1), "Ein fehlendes Bauteil wird gemeldet");
}

/// Die echten Fächer am Referenzwohnhaus. Zeitziele gelten nur optimiert.
#[test]
fn referenzwohnhaus_rechnet_in_der_vorgegebenen_zeit() {
    let v = messlauf::messen(3).unwrap();
    println!("{}", serde_json::to_string_pretty(&v).unwrap());
    assert_eq!(v["faecher"].as_object().unwrap().len(), anzeige::FAECHER.len());
    if !cfg!(debug_assertions) {
        assert!(messlauf::verfehlt(&v).is_empty(), "{v}");
    }
}
