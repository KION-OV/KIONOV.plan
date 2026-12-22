//! QA-05 · Großmodelle und Dauerbetrieb.
//!
//! `--qa05` startet das echte Anwendungsfenster mit 1920 × 1200 Pixeln und
//! wechselt rundenweise zwischen Wohnhaus, Büropark (107.904 Objekte),
//! Komplex (500.000 Objekte) und einer Punktwolke mit 100 Millionen Punkten.
//! Parallel laufen die lokale KI und eine Bildrekonstruktion.
//!
//! Gemessen wird ausschließlich in der Anwendung:
//! - Bildzeit: Abstand zwischen zwei Bildbeginnen. Ein Bild beginnt nach der
//!   Übergabe des vorherigen an die Grafikschnittstelle.
//! - Eingabe: Ein eigener Faden erzeugt Mausbewegungen mit 125 Hz und
//!   Zeitstempel. Gemessen wird bis zum Beginn des Bildes nach demjenigen,
//!   das die Bewegung verarbeitet und die Kamera verändert hat.
//! - Ansichtenwechsel: vom Befehl bis zum ersten bzw. vollständigen Bild.
//! Nicht enthalten sind Bildschirmabtastung, Monitorlatenz und Maushardware.
//!
//! Optionen: `--qa05-minuten=N` Gesamtdauer, `--qa05-sekunden=S` Navigation je
//! Abschnitt, `--qa05-ablage=ORDNER` für Rohdaten und Punktdatei,
//! `--qa05-ohne-ki`, `--qa05-ohne-rekonstruktion`, `--qa05-szenarien=Komplex,...`.
use crate::app::Plan;
use crate::laserscan::wolken::dauer::Wolke;
use eframe::egui::{
    vec2, Context, Event, Key, Modifiers, PointerButton, Pos2, RawInput, Vec2, ViewportCommand,
};
use serde_json::{json, Value};
use std::{
    collections::VecDeque,
    fmt::Write as _,
    fs,
    io::Write as _,
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc, Mutex, OnceLock,
    },
    thread,
    time::{Duration, Instant, SystemTime},
};

type Result<T> = std::result::Result<T, String>;

fn option(name: &str) -> Option<String> {
    std::env::args().skip(1).find_map(|a| {
        a.strip_prefix(name)
            .and_then(|r| r.strip_prefix('='))
            .map(str::to_owned)
    })
}
fn schalter(name: &str) -> bool {
    std::env::args().skip(1).any(|a| a == name)
}
fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.
}

// Verteilung in 0,05-ms-Schritten bis 1 s, darüber ein Überlauf.
const STUFE: f64 = 0.05;
const STUFEN: usize = 20_000;
#[derive(Clone)]
struct Verteilung {
    zahl: Vec<u32>,
    ueber: Vec<f64>,
    n: u64,
    summe: f64,
}
impl Default for Verteilung {
    fn default() -> Self {
        Self {
            zahl: vec![0; STUFEN],
            ueber: Vec::new(),
            n: 0,
            summe: 0.,
        }
    }
}
impl Verteilung {
    fn add(&mut self, v: f64) {
        self.n += 1;
        self.summe += v;
        let k = (v / STUFE) as usize;
        if k < STUFEN {
            self.zahl[k] += 1
        } else {
            self.ueber.push(v)
        }
    }
    /// Rang nach dem Nächster-Rang-Verfahren, Obergrenze der Stufe.
    fn quantil(&self, p: f64) -> Option<f64> {
        if self.n == 0 {
            return None;
        }
        let rang = ((p * self.n as f64).ceil() as u64).max(1);
        let mut bis = 0u64;
        for (k, z) in self.zahl.iter().enumerate() {
            bis += u64::from(*z);
            if bis >= rang {
                return Some((k + 1) as f64 * STUFE);
            }
        }
        let mut rest = self.ueber.clone();
        rest.sort_by(f64::total_cmp);
        rest.get((rang - bis - 1) as usize).copied()
    }
    fn json(&self) -> Value {
        json!({"anzahl":self.n,"mittel_ms":(self.n>0).then(|| self.summe/self.n as f64),
            "p50_ms":self.quantil(0.5),"p95_ms":self.quantil(0.95),"p99_ms":self.quantil(0.99),
            "max_ms":self.quantil(1.)})
    }
}
fn quantil(v: &[f64], p: f64) -> Option<f64> {
    let mut s = v.to_vec();
    s.sort_by(f64::total_cmp);
    let at = ((p * s.len() as f64).ceil() as usize).max(1);
    s.get(at - 1).copied()
}
fn zahl(v: Option<f64>) -> String {
    v.map_or(String::new(), |x| format!("{x:.3}"))
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Szenario {
    Wohnhaus,
    Bueropark,
    Komplex,
    Punktwolke,
}
const SZENARIEN: [Szenario; 4] = [
    Szenario::Wohnhaus,
    Szenario::Bueropark,
    Szenario::Komplex,
    Szenario::Punktwolke,
];
impl Szenario {
    fn name(self) -> &'static str {
        match self {
            Self::Wohnhaus => "Wohnhaus",
            Self::Bueropark => "Büropark",
            Self::Komplex => "Komplex",
            Self::Punktwolke => "Punktwolke",
        }
    }
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Wechsel {
    Grundriss,
    Geschoss,
    Raum,
    Startansicht,
    Fassade,
    Uebersicht,
}
impl Wechsel {
    fn name(self) -> &'static str {
        match self {
            Self::Grundriss => "3D zu Grundriss",
            Self::Geschoss => "Geschoss im Grundriss",
            Self::Raum => "Grundriss zu 3D",
            Self::Startansicht => "Startansicht 3D (Pos1)",
            Self::Fassade => "Punktwolke Fassade nah",
            Self::Uebersicht => "Punktwolke Übersicht",
        }
    }
}
const MODELLWECHSEL: [Wechsel; 8] = [
    Wechsel::Grundriss,
    Wechsel::Geschoss,
    Wechsel::Geschoss,
    Wechsel::Raum,
    Wechsel::Startansicht,
    Wechsel::Grundriss,
    Wechsel::Raum,
    Wechsel::Startansicht,
];
const WOLKENWECHSEL: [Wechsel; 4] = [
    Wechsel::Fassade,
    Wechsel::Uebersicht,
    Wechsel::Fassade,
    Wechsel::Uebersicht,
];

// Hintergrundlast: lokale KI und Bildrekonstruktion.
#[derive(Default)]
struct Last {
    stop: AtomicBool,
    ki_antworten: AtomicU64,
    ki_fehler: AtomicU64,
    ki_ms: AtomicU64,
    ki_stand: Mutex<String>,
    rek_laeufe: AtomicU64,
    rek_fehler: AtomicU64,
    rek_ms: AtomicU64,
    rek_stand: Mutex<String>,
}
const KI_AUFTRAG: &str = "Prüfe das Erdgeschoss. Schlage eine zusätzliche Innenwand vor, \
die ein Arbeitszimmer von etwa zwölf Quadratmetern abtrennt, und nenne die Wandart.";
fn ki(last: Arc<Last>) {
    let stand = |s: String| *last.ki_stand.lock().unwrap() = s;
    if !crate::lokal::available() {
        return stand("Lokale KI nicht installiert".into());
    }
    let l = last.clone();
    let backend = match crate::lokal::Backend::launch_while(move || !l.stop.load(Ordering::Acquire))
    {
        Ok(b) => b,
        Err(e) => return stand(format!("Start fehlgeschlagen: {e}")),
    };
    let doc = match crate::wohnhaus::project() {
        Ok((d, _)) => d,
        Err(e) => return stand(e),
    };
    stand("Lokale KI aktiv".into());
    while !last.stop.load(Ordering::Acquire) {
        let t = Instant::now();
        match backend.ask(&doc, None, KI_AUFTRAG) {
            Ok(_) => {
                last.ki_antworten.fetch_add(1, Ordering::Relaxed);
                last.ki_ms
                    .fetch_add(ms(t.elapsed()) as u64, Ordering::Relaxed);
            }
            Err(e) => {
                last.ki_fehler.fetch_add(1, Ordering::Relaxed);
                stand(format!("Letzter Fehler: {e}"));
                thread::sleep(Duration::from_secs(5));
            }
        }
        thread::sleep(Duration::from_millis(500));
    }
}
fn rekonstruktion(last: Arc<Last>) {
    *last.rek_stand.lock().unwrap() = "Rekonstruktion aktiv".into();
    while !last.stop.load(Ordering::Acquire) {
        let t = Instant::now();
        match crate::bildserie::messprobe::rekonstruktion(&last.stop) {
            Ok(0) => {}
            Ok(_) => {
                last.rek_laeufe.fetch_add(1, Ordering::Relaxed);
                last.rek_ms
                    .fetch_add(ms(t.elapsed()) as u64, Ordering::Relaxed);
            }
            Err(e) => {
                last.rek_fehler.fetch_add(1, Ordering::Relaxed);
                *last.rek_stand.lock().unwrap() = format!("Letzter Fehler: {e}");
                thread::sleep(Duration::from_secs(5));
            }
        }
        thread::sleep(Duration::from_millis(300));
    }
}

// Mausbewegungen mit eigenem Zeitstempel, unabhängig vom Bildtakt.
#[derive(Default)]
struct Maus {
    aktiv: AtomicBool,
    ende: AtomicBool,
    folge: Mutex<VecDeque<(Instant, Vec2)>>,
}
fn mausfaden(m: Arc<Maus>, c: Context) {
    let start = Instant::now();
    let mut next = Instant::now();
    while !m.ende.load(Ordering::Acquire) {
        next += Duration::from_millis(8);
        let now = Instant::now();
        if next > now {
            thread::sleep(next - now);
        } else {
            next = now;
        }
        if !m.aktiv.load(Ordering::Acquire) {
            continue;
        }
        let t = start.elapsed().as_secs_f32();
        let d = vec2(
            4. * (std::f32::consts::TAU * t / 6.).cos(),
            0.5 * (std::f32::consts::TAU * t / 9.).cos(),
        );
        m.folge.lock().unwrap().push_back((Instant::now(), d));
        c.request_repaint();
    }
}

enum Schritt {
    Groesse { bilder: u32, seit: Instant },
    Laden,
    Warten { seit: Instant },
    Ruhe { bis: Instant },
    Navigation { seit: Instant, gemessen: bool },
    Wechseln { k: usize, faellig: Instant, gestartet: Option<(Instant, u64)>, erst: Option<f64> },
    Ende,
}

struct Lauf {
    dir: PathBuf,
    ablage: PathBuf,
    adapter: Value,
    start: Instant,
    minuten: f64,
    sekunden: f64,
    runde: usize,
    szene: usize,
    auswahl: Vec<Szenario>,
    schritt: Schritt,
    bild: u64,
    letzter_beginn: Option<Instant>,
    drehung: f32,
    maus: Arc<Maus>,
    zeiger: Pos2,
    einspeisen: Vec<Event>,
    offen: Vec<Instant>,
    // aktueller Abschnitt
    bilder: Vec<f64>,
    eingaben: Vec<f64>,
    ohne_wirkung: u64,
    wechselbilder: Vec<f64>,
    laden_erst: Option<f64>,
    laden_voll: Option<f64>,
    laden_seit: Instant,
    objekte: usize,
    nah: bool,
    wolke: Option<Wolke>,
    // gesamt
    verteilung: std::collections::BTreeMap<String, Verteilung>,
    wechselzeiten: std::collections::BTreeMap<String, Vec<f64>>,
    abschnitte: u64,
    last: Arc<Last>,
    _faeden: Vec<thread::JoinHandle<()>>,
}
static LAUF: OnceLock<Mutex<Lauf>> = OnceLock::new();

fn fehler(dir: &std::path::Path, e: &str) -> ! {
    let _ = fs::create_dir_all(dir);
    let _ = fs::write(dir.join("Fehler.txt"), e);
    eprintln!("QA-05 · {e}");
    std::process::exit(2)
}

pub(crate) fn setup(_p: &mut Plan, cc: &eframe::CreationContext<'_>) {
    let ablage = option("--qa05-ablage")
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::temp_dir().join("KIONOV-QA05"));
    let unix = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let dir = ablage.join(format!("{}-{unix}", env!("CARGO_PKG_VERSION")));
    if let Err(e) = fs::create_dir_all(&dir) {
        fehler(&dir, &e.to_string())
    }
    let Some(wgpu) = &cc.wgpu_render_state else {
        fehler(&dir, "QA-05 erfordert ein WGPU-Fenster.")
    };
    let a = wgpu.adapter.get_info();
    let adapter = json!({"name":a.name,"treiber":a.driver,"treiberinfo":a.driver_info,
        "backend":format!("{:?}",a.backend),"typ":format!("{:?}",a.device_type),
        "format":format!("{:?}",wgpu.target_format)});
    let scale = cc.egui_ctx.native_pixels_per_point().unwrap_or(1.);
    cc.egui_ctx
        .send_viewport_cmd(ViewportCommand::InnerSize(vec2(1920., 1200.) / scale));
    let last = Arc::new(Last::default());
    let maus = Arc::new(Maus::default());
    let mut faeden = vec![];
    let starten = |name: &str, f: Box<dyn FnOnce() + Send>| {
        thread::Builder::new()
            .name(name.into())
            .spawn(f)
            .unwrap_or_else(|e| fehler(&dir, &e.to_string()))
    };
    {
        let (m, c) = (maus.clone(), cc.egui_ctx.clone());
        faeden.push(starten("QA-05 Maus", Box::new(move || mausfaden(m, c))));
    }
    if !schalter("--qa05-ohne-ki") {
        let l = last.clone();
        faeden.push(starten("QA-05 KI", Box::new(move || ki(l))));
    } else {
        *last.ki_stand.lock().unwrap() = "abgeschaltet".into();
    }
    if !schalter("--qa05-ohne-rekonstruktion") {
        let l = last.clone();
        faeden.push(starten("QA-05 Rekonstruktion", Box::new(move || rekonstruktion(l))));
    } else {
        *last.rek_stand.lock().unwrap() = "abgeschaltet".into();
    }
    let kopf = "runde;szenario;ansicht;beginn_s;dauer_s;bilder;bilder_pro_s;bild_p50_ms;bild_p95_ms;bild_p99_ms;bild_max_ms;eingaben;eingabe_p50_ms;eingabe_p95_ms;eingabe_max_ms;ohne_wirkung;wechsel_bild_p95_ms;laden_erstbild_ms;laden_voll_ms;objekte;ki_antworten;ki_fehler;rekonstruktionen;rek_fehler\n";
    if let Err(e) = fs::write(dir.join("Abschnitte.csv"), kopf).and_then(|_| {
        fs::write(
            dir.join("Wechsel.csv"),
            "runde;szenario;art;erstbild_ms;vollstaendig_ms\n",
        )
    }) {
        fehler(&dir, &e.to_string())
    }
    // `--qa05-szenarien=Komplex,Punktwolke` für gezielte Wiederholungen.
    let auswahl: Vec<Szenario> = match option("--qa05-szenarien") {
        Some(liste) => SZENARIEN
            .into_iter()
            .filter(|s| liste.split(',').any(|n| n.trim() == s.name()))
            .collect(),
        None => SZENARIEN.to_vec(),
    };
    if auswahl.is_empty() {
        fehler(&dir, "Keine bekannte Szene in --qa05-szenarien.")
    }
    let lauf = Lauf {
        dir,
        ablage,
        adapter,
        start: Instant::now(),
        minuten: option("--qa05-minuten")
            .and_then(|s| s.parse().ok())
            .unwrap_or(10.),
        sekunden: option("--qa05-sekunden")
            .and_then(|s| s.parse().ok())
            .unwrap_or(60.),
        runde: 1,
        szene: 0,
        auswahl,
        schritt: Schritt::Groesse {
            bilder: 0,
            seit: Instant::now(),
        },
        bild: 0,
        letzter_beginn: None,
        drehung: 0.,
        maus,
        zeiger: Pos2::ZERO,
        einspeisen: vec![],
        offen: vec![],
        bilder: vec![],
        eingaben: vec![],
        ohne_wirkung: 0,
        wechselbilder: vec![],
        laden_erst: None,
        laden_voll: None,
        laden_seit: Instant::now(),
        objekte: 0,
        nah: false,
        wolke: None,
        verteilung: Default::default(),
        wechselzeiten: Default::default(),
        abschnitte: 0,
        last,
        _faeden: faeden,
    };
    let _ = LAUF.set(Mutex::new(lauf));
}

fn lauf() -> std::sync::MutexGuard<'static, Lauf> {
    LAUF.get().expect("QA-05 nicht eingerichtet").lock().unwrap()
}

/// Am Anfang jedes Bildes: Bildbeginn erfassen, Eingaben auswerten und
/// einspeisen.
pub(crate) fn eingabe(p: &mut Plan, _c: &Context, raw: &mut RawInput) {
    let mut l = lauf();
    let jetzt = Instant::now();
    l.bild += 1;
    let messen = matches!(l.schritt, Schritt::Navigation { gemessen: true, .. });
    let wechseln = matches!(l.schritt, Schritt::Wechseln { .. });
    if let Some(vorher) = l.letzter_beginn {
        let d = ms(jetzt - vorher);
        if messen {
            l.bilder.push(d)
        } else if wechseln {
            l.wechselbilder.push(d)
        }
    }
    l.letzter_beginn = Some(jetzt);
    if wechseln {
        // Teilzeiten der Oberfläche, nur für Wechselbilder.
        super::MESSUNG.with_borrow_mut(|m| m.seit = Some(jetzt));
    }
    let drehung = match &l.wolke {
        Some(w) => w.drehung() as f32,
        None => p.view.yaw + p.view.pitch * 1000.,
    };
    let gewirkt = drehung != l.drehung;
    l.drehung = drehung;
    let offen = std::mem::take(&mut l.offen);
    if messen {
        for t in offen {
            if gewirkt {
                l.eingaben.push(ms(jetzt - t))
            } else {
                l.ohne_wirkung += 1
            }
        }
    }
    raw.events.append(&mut l.einspeisen);
    let neu: Vec<_> = l.maus.folge.lock().unwrap().drain(..).collect();
    for (t, d) in neu {
        l.zeiger += d;
        raw.events.push(Event::PointerMoved(l.zeiger));
        if matches!(l.schritt, Schritt::Navigation { gemessen: true, .. }) {
            l.offen.push(t)
        }
    }
}

/// Zustandsfolge vor der Oberfläche. `true`, wenn das Bild bereits gezeichnet
/// wurde (Punktwolke).
pub(crate) fn bild(p: &mut Plan, c: &Context) -> bool {
    let mut l = lauf();
    c.request_repaint();
    if let Err(e) = l.schritt(p, c) {
        let dir = l.dir.clone();
        l.ende("Fehler", Some(&e));
        fehler(&dir, &e)
    }
    if let Some(w) = l.wolke.as_mut() {
        w.zeigen(c, p);
        return true;
    }
    false
}

impl Lauf {
    fn szenario(&self) -> Szenario {
        self.auswahl[self.szene]
    }
    fn liste(&self) -> &'static [Wechsel] {
        if self.szenario() == Szenario::Punktwolke {
            &WOLKENWECHSEL
        } else {
            &MODELLWECHSEL
        }
    }
    fn laden(&mut self, p: &mut Plan, c: &Context) -> Result<()> {
        self.laden_seit = Instant::now();
        self.laden_erst = None;
        self.laden_voll = None;
        self.bilder.clear();
        self.eingaben.clear();
        self.wechselbilder.clear();
        self.ohne_wirkung = 0;
        self.nah = self.runde % 2 == 0;
        self.wolke = None;
        let s = self.szenario();
        if s == Szenario::Punktwolke {
            let datei = self.ablage.join("Wohnblock-100M.kpc");
            self.wolke = Some(Wolke::oeffnen(c, datei));
            self.objekte = 0;
            return Ok(());
        }
        match s {
            Szenario::Wohnhaus => {
                let (d, b) = crate::wohnhaus::project()?;
                p.show_residence(d, b);
            }
            Szenario::Bueropark => {
                let (d, b) = crate::messung::campus::example_xxl()?;
                p.load_project(d, b, "Büropark XXL");
                p.bau.gap = 0.;
                p.bau.cap = true;
            }
            _ => {
                let (d, b) = crate::messung::campus::complex()?;
                p.load_project(d, b, "Komplexmodell");
                p.bau.gap = 0.;
                p.bau.cap = true;
            }
        }
        let house = p.book.house.as_ref().ok_or("Kein Gebäude geladen")?;
        let n: usize = (0..house.levels.len())
            .map(|i| house.doc(&p.doc, i).items.len())
            .sum();
        let soll = match s {
            Szenario::Bueropark => Some(107_904),
            Szenario::Komplex => Some(500_000),
            _ => None,
        };
        if n == 0 || soll.is_some_and(|k| k != n) {
            return Err(format!("{} · unerwartete Objektzahl {n}", s.name()));
        }
        self.objekte = n;
        p.perspective = true;
        p.ng.open = false;
        p.notice = None;
        p.view.renderer.set_cpu(false);
        p.view.yaw = super::BASE;
        p.view.target = None;
        let (zoom, pan, pitch) = match (s, self.nah) {
            (_, false) => (1., [0., 0.], 0.56),
            (Szenario::Wohnhaus, true) => (2.25, [0.04, -0.22], 0.59),
            (_, true) => (3., [0.10, -0.47], 0.40),
        };
        p.view.zoom = zoom;
        p.view.pan = pan;
        p.view.pitch = pitch;
        Ok(())
    }
    fn mitte(&self, p: &Plan) -> Pos2 {
        match &self.wolke {
            Some(w) => w.flaeche().map_or(Pos2::new(960., 600.), |r| r.center()),
            None => p.area.center(),
        }
    }
    fn schritt(&mut self, p: &mut Plan, c: &Context) -> Result<()> {
        let jetzt = Instant::now();
        match self.schritt {
            Schritt::Groesse { bilder, seit } => {
                let size = c.screen_rect().size() * c.pixels_per_point();
                if size.x.round() != 1920. || size.y.round() != 1200. {
                    if seit.elapsed() > Duration::from_secs(30) {
                        return Err(format!("Fenster {:.0} × {:.0} statt 1920 × 1200", size.x, size.y));
                    }
                    c.send_viewport_cmd(ViewportCommand::InnerSize(
                        vec2(1920., 1200.) / c.pixels_per_point(),
                    ));
                    self.schritt = Schritt::Groesse { bilder: 0, seit };
                } else if bilder >= 5 {
                    self.schritt = Schritt::Laden;
                } else {
                    self.schritt = Schritt::Groesse { bilder: bilder + 1, seit };
                }
            }
            Schritt::Laden => {
                self.laden(p, c)?;
                self.schritt = Schritt::Warten { seit: jetzt };
            }
            Schritt::Warten { seit } => {
                let grenze = if self.szenario() == Szenario::Punktwolke && self.runde == 1 {
                    900
                } else {
                    600
                };
                if seit.elapsed() > Duration::from_secs(grenze) {
                    // Ohne vollständige Ansicht weiter navigieren. Das leere
                    // Feld laden_voll_ms dokumentiert den Abbruch.
                    if self.wolke.as_ref().is_some_and(|w| !w.bereit()) {
                        return Err(format!("{} · Zeitlimit beim Laden", self.szenario().name()));
                    }
                    if self.wolke.is_none() {
                        let v = &p.view.renderer;
                        let zeile = format!(
                            "{};{};erst={};gpu={};bilder={};uploads={}\n",
                            self.runde,
                            self.szenario().name(),
                            v.initial_visible(),
                            v.gpu_active(),
                            v.gpu_frames(),
                            v.gpu_uploads()
                        );
                        anhaengen_neu(&self.dir.join("Laden-ohne-Abschluss.txt"), &zeile)?;
                    }
                    self.schritt = Schritt::Ruhe {
                        bis: jetzt + Duration::from_millis(800),
                    };
                    return Ok(());
                }
                let (erst, voll) = match self.wolke.as_mut() {
                    Some(w) => {
                        if let Some(e) = w.fehler() {
                            return Err(e);
                        }
                        let bereit = w.bereit();
                        (bereit, bereit && w.vollstaendig())
                    }
                    None => {
                        let v = &p.view.renderer;
                        if v.failed() {
                            return Err("3D-Aufbau fehlgeschlagen".into());
                        }
                        let fertig = v.settled() && v.gpu_active();
                        (v.initial_visible() || fertig, fertig)
                    }
                };
                if erst && self.laden_erst.is_none() {
                    self.laden_erst = Some(ms(self.laden_seit.elapsed()));
                }
                if voll {
                    self.laden_voll = Some(ms(self.laden_seit.elapsed()));
                    self.schritt = Schritt::Ruhe {
                        bis: jetzt + Duration::from_millis(800),
                    };
                }
            }
            Schritt::Ruhe { bis } => {
                if jetzt >= bis {
                    // Zeiger auf die Ansichtsmitte, Taste drücken, dann ziehen.
                    self.zeiger = self.mitte(p);
                    self.einspeisen.push(Event::PointerMoved(self.zeiger));
                    self.einspeisen.push(Event::PointerButton {
                        pos: self.zeiger,
                        button: PointerButton::Primary,
                        pressed: true,
                        modifiers: Modifiers::NONE,
                    });
                    self.maus.aktiv.store(true, Ordering::Release);
                    self.schritt = Schritt::Navigation {
                        seit: jetzt,
                        gemessen: false,
                    };
                }
            }
            Schritt::Navigation { seit, gemessen } => {
                let t = seit.elapsed().as_secs_f64();
                if !gemessen && t >= 0.5 {
                    // Ziehschwelle überschritten, Kamera folgt der Maus.
                    self.bilder.clear();
                    self.eingaben.clear();
                    self.ohne_wirkung = 0;
                    self.schritt = Schritt::Navigation {
                        seit,
                        gemessen: true,
                    };
                } else if t >= 0.5 + self.sekunden {
                    self.maus.aktiv.store(false, Ordering::Release);
                    self.maus.folge.lock().unwrap().clear();
                    self.offen.clear();
                    self.einspeisen.push(Event::PointerButton {
                        pos: self.zeiger,
                        button: PointerButton::Primary,
                        pressed: false,
                        modifiers: Modifiers::NONE,
                    });
                    self.schritt = Schritt::Wechseln {
                        k: 0,
                        faellig: jetzt + Duration::from_millis(400),
                        gestartet: None,
                        erst: None,
                    };
                }
            }
            Schritt::Wechseln {
                k,
                faellig,
                gestartet,
                erst,
            } => {
                let liste = self.liste();
                if k == liste.len() {
                    self.abschnitt_ende()?;
                    self.weiter();
                    return Ok(());
                }
                let art = liste[k];
                match gestartet {
                    None if jetzt >= faellig => {
                        // Der Befehl zählt ab seinem Fälligkeitszeitpunkt, auch
                        // wenn das Bild erst danach beginnt.
                        self.ausfuehren(p, art)?;
                        self.schritt = Schritt::Wechseln {
                            k,
                            faellig,
                            gestartet: Some((faellig, self.bild)),
                            erst: None,
                        };
                    }
                    None => {}
                    Some((t0, bild0)) => {
                        // Die Taste erreicht die Oberfläche erst im folgenden Bild.
                        let fertig_bild = self.bild
                            > bild0 + u64::from(art == Wechsel::Startansicht);
                        let (sichtbar, voll) = if !fertig_bild {
                            (false, false)
                        } else {
                            match (&self.wolke, art) {
                                (Some(w), _) => (true, w.vollstaendig()),
                                (None, Wechsel::Grundriss | Wechsel::Geschoss) => {
                                    (!p.perspective, !p.perspective)
                                }
                                (None, _) => {
                                    let v = &p.view.renderer;
                                    let fertig = p.perspective && v.settled() && v.gpu_active();
                                    (
                                        p.perspective && (v.initial_visible() || fertig),
                                        fertig,
                                    )
                                }
                            }
                        };
                        let erst = erst.or(sichtbar.then(|| ms(jetzt - t0)));
                        if voll || jetzt - t0 > Duration::from_secs(20) {
                            let dauer = voll.then(|| ms(jetzt - t0));
                            self.wechsel_ende(art, erst, dauer)?;
                            self.schritt = Schritt::Wechseln {
                                k: k + 1,
                                faellig: jetzt
                                    + Duration::from_millis(450 + (self.bild % 7) * 9),
                                gestartet: None,
                                erst: None,
                            };
                        } else {
                            self.schritt = Schritt::Wechseln {
                                k,
                                faellig,
                                gestartet,
                                erst,
                            };
                        }
                    }
                }
            }
            Schritt::Ende => {}
        }
        Ok(())
    }
    fn ausfuehren(&mut self, p: &mut Plan, art: Wechsel) -> Result<()> {
        match art {
            Wechsel::Grundriss => p.perspective = false,
            Wechsel::Raum => p.perspective = true,
            Wechsel::Geschoss => {
                let h = p.book.house.as_ref().ok_or("Kein Gebäude")?;
                if h.levels.len() < 2 {
                    return Ok(());
                }
                let ziel = if h.active + 1 < h.levels.len() {
                    h.levels.len() - 1
                } else {
                    0
                };
                if !p.switch_floor(ziel) {
                    return Err("Geschosswechsel abgelehnt".into());
                }
            }
            Wechsel::Startansicht => {
                // Echte Taste über die Eingabe der Anwendung.
                for pressed in [true, false] {
                    self.einspeisen.push(Event::Key {
                        key: Key::Home,
                        physical_key: None,
                        pressed,
                        repeat: false,
                        modifiers: Modifiers::NONE,
                    });
                }
            }
            Wechsel::Fassade | Wechsel::Uebersicht => {
                let w = self.wolke.as_mut().ok_or("Keine Punktwolke")?;
                w.ansicht(art == Wechsel::Fassade);
            }
        }
        Ok(())
    }
    fn wechsel_ende(&mut self, art: Wechsel, erst: Option<f64>, voll: Option<f64>) -> Result<()> {
        let zeile = format!(
            "{};{};{};{};{}\n",
            self.runde,
            self.szenario().name(),
            art.name(),
            zahl(erst),
            zahl(voll)
        );
        anhaengen(&self.dir.join("Wechsel.csv"), &zeile)?;
        let teile = json!({"runde":self.runde,"szenario":self.szenario().name(),"art":art.name(),
            "abschnitte_ms":super::finish()});
        anhaengen_neu(&self.dir.join("Wechsel-Teile.jsonl"), &format!("{teile}\n"))?;
        let key = format!("{} · {}", self.szenario().name(), art.name());
        self.wechselzeiten
            .entry(key)
            .or_default()
            .push(voll.unwrap_or(f64::INFINITY));
        Ok(())
    }
    fn abschnitt_ende(&mut self) -> Result<()> {
        let s = self.szenario().name();
        let ansicht = if self.nah { "nah" } else { "Übersicht" };
        let dauer: f64 = self.bilder.iter().sum::<f64>() / 1000.;
        let l = &self.last;
        let mut zeile = String::new();
        let _ = writeln!(
            zeile,
            "{};{s};{ansicht};{:.1};{:.2};{};{};{};{};{};{};{};{};{};{};{};{};{};{};{};{};{};{};{}",
            self.runde,
            self.start.elapsed().as_secs_f64(),
            dauer,
            self.bilder.len(),
            if dauer > 0. {
                format!("{:.2}", self.bilder.len() as f64 / dauer)
            } else {
                String::new()
            },
            zahl(quantil(&self.bilder, 0.5)),
            zahl(quantil(&self.bilder, 0.95)),
            zahl(quantil(&self.bilder, 0.99)),
            zahl(quantil(&self.bilder, 1.)),
            self.eingaben.len(),
            zahl(quantil(&self.eingaben, 0.5)),
            zahl(quantil(&self.eingaben, 0.95)),
            zahl(quantil(&self.eingaben, 1.)),
            self.ohne_wirkung,
            zahl(quantil(&self.wechselbilder, 0.95)),
            zahl(self.laden_erst),
            zahl(self.laden_voll),
            self.objekte,
            l.ki_antworten.load(Ordering::Relaxed),
            l.ki_fehler.load(Ordering::Relaxed),
            l.rek_laeufe.load(Ordering::Relaxed),
            l.rek_fehler.load(Ordering::Relaxed),
        );
        anhaengen(&self.dir.join("Abschnitte.csv"), &zeile)?;
        for (art, werte) in [
            ("Bildzeit", &self.bilder),
            ("Eingabe", &self.eingaben),
            ("Bildzeit beim Wechsel", &self.wechselbilder),
        ] {
            for key in [format!("{s} · {art}"), format!("Gesamt · {art}")] {
                let v = self.verteilung.entry(key).or_default();
                for x in werte.iter() {
                    v.add(*x)
                }
            }
        }
        self.abschnitte += 1;
        self.speichern("läuft", None)
    }
    fn weiter(&mut self) {
        self.szene += 1;
        if self.szene == self.auswahl.len() {
            self.szene = 0;
            self.runde += 1;
            if self.start.elapsed().as_secs_f64() >= self.minuten * 60. {
                self.ende("abgeschlossen", None);
                return;
            }
        }
        self.schritt = Schritt::Laden;
    }
    fn speichern(&self, stand: &str, fehler: Option<&str>) -> Result<()> {
        let l = &self.last;
        let verteilung: serde_json::Map<String, Value> = self
            .verteilung
            .iter()
            .map(|(k, v)| (k.clone(), v.json()))
            .collect();
        let wechsel: serde_json::Map<String, Value> = self
            .wechselzeiten
            .iter()
            .map(|(k, v)| {
                let ok: Vec<f64> = v.iter().copied().filter(|x| x.is_finite()).collect();
                (
                    k.clone(),
                    json!({"anzahl":v.len(),"ohne_abschluss":v.len()-ok.len(),
                    "p50_ms":quantil(&ok,0.5),"p95_ms":quantil(&ok,0.95),"max_ms":quantil(&ok,1.)}),
                )
            })
            .collect();
        let data = json!({
            "paket":"QA-05","version":env!("CARGO_PKG_VERSION"),"stand":stand,"fehler":fehler,
            "adapter":self.adapter,"fenster_px":[1920,1200],
            "laufzeit_s":self.start.elapsed().as_secs_f64(),"runden_abgeschlossen":self.runde-1,
            "abschnitte":self.abschnitte,"navigation_s_je_abschnitt":self.sekunden,"geplant_min":self.minuten,
            "ki":{"stand":l.ki_stand.lock().unwrap().clone(),"antworten":l.ki_antworten.load(Ordering::Relaxed),
                "fehler":l.ki_fehler.load(Ordering::Relaxed),"summe_ms":l.ki_ms.load(Ordering::Relaxed)},
            "rekonstruktion":{"stand":l.rek_stand.lock().unwrap().clone(),"laeufe":l.rek_laeufe.load(Ordering::Relaxed),
                "fehler":l.rek_fehler.load(Ordering::Relaxed),"summe_ms":l.rek_ms.load(Ordering::Relaxed)},
            "verteilung":verteilung,"wechsel":wechsel,
            "hinweise":[
                "Bildzeit: Abstand zweier Bildbeginne in der Anwendung während der Navigation.",
                "Eingabe: Zeitstempel der Mausbewegung bis zum Beginn des Bildes nach dem Bild, das die Kamera verändert hat.",
                "Ansichtenwechsel: vom fälligen Befehl bis zum vollständigen Bild. 3D: alle Details gezeichnet. Punktwolke: alle Kacheln der neuen Ansicht geladen.",
                "Monitorlatenz, Abtastung und Maushardware sind nicht enthalten."
            ]
        });
        let bytes = serde_json::to_vec_pretty(&data).map_err(|e| e.to_string())?;
        let tmp = self.dir.join("Stand.json.neu");
        fs::write(&tmp, bytes).map_err(|e| e.to_string())?;
        fs::rename(&tmp, self.dir.join("Stand.json")).map_err(|e| e.to_string())
    }
    fn ende(&mut self, stand: &str, fehler: Option<&str>) {
        self.maus.ende.store(true, Ordering::Release);
        self.last.stop.store(true, Ordering::Release);
        let _ = self.speichern(stand, fehler);
        self.schritt = Schritt::Ende;
        self.wolke = None;
        if fehler.is_none() {
            // Der lokale Modelldienst hängt an einem Job-Objekt und endet mit
            // dem Prozess. Laufende Hintergrundaufgaben werden nicht abgewartet.
            let _ = fs::write(self.dir.join("Fertig.txt"), stand);
            std::process::exit(0)
        }
    }
}
fn anhaengen_neu(path: &std::path::Path, text: &str) -> Result<()> {
    fs::OpenOptions::new()
        .append(true)
        .create(true)
        .open(path)
        .and_then(|mut f| f.write_all(text.as_bytes()))
        .map_err(|e| e.to_string())
}
fn anhaengen(path: &std::path::Path, text: &str) -> Result<()> {
    fs::OpenOptions::new()
        .append(true)
        .open(path)
        .and_then(|mut f| f.write_all(text.as_bytes()))
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn verteilung_liefert_naechsten_rang_auf_stufen() {
        let mut v = Verteilung::default();
        for k in 1..=100 {
            v.add(k as f64 / 10.)
        }
        v.add(2500.);
        assert_eq!(v.n, 101);
        let p50 = v.quantil(0.5).unwrap();
        assert!((p50 - 5.1).abs() < 0.051, "{p50}");
        assert_eq!(v.quantil(1.), Some(2500.));
        assert!(Verteilung::default().quantil(0.95).is_none());
        assert_eq!(quantil(&[3., 1., 2.], 0.95), Some(3.));
    }
    /// Der 3D-Aufbau verwirft seinen Stand, sobald Dokument oder Buch nicht
    /// mehr gleich sind. Ein Wert ungleich sich selbst (NaN) verhindert so
    /// jede vollständige Ansicht.
    #[test]
    fn grossmodelle_sind_mit_sich_selbst_gleich() {
        for (name, (d, b)) in [
            ("Büropark", crate::messung::campus::example_xxl().unwrap()),
            ("Komplex", crate::messung::campus::complex().unwrap()),
        ] {
            let c = b.clone();
            assert!(d == d.clone(), "{name} · Dokument");
            let h = b.house.as_ref().unwrap();
            for i in 0..h.levels.len() {
                assert!(h.doc(&d, i) == h.doc(&d, i), "{name} · Geschoss {i}");
            }
            assert!(b.house == c.house, "{name} · Gebäude");
            assert!(b.feet == c.feet, "{name} · Fundamente");
            assert!(b.walls == c.walls, "{name} · Wände");
            assert!(b.windows == c.windows, "{name} · Fenster");
            assert!(b.types == c.types, "{name} · Typen");
            assert!(b.volumes == c.volumes, "{name} · Volumen");
            assert!(b.network == c.network, "{name} · Netze");
            assert!(b.solids == c.solids, "{name} · Körper");
            assert!(b.cuts == c.cuts, "{name} · Schnitte");
            assert!(b.sketches == c.sketches, "{name} · Skizzen");
            assert!(b.site == c.site, "{name} · Gelände");
            assert!(b.decken == c.decken, "{name} · Decken");
        }
    }
}
