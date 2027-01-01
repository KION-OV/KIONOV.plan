//! Lokaler Fensterlauf ohne Benutzerprofil, bestehende Projekte oder externe Dienste.
//! Die Bilder stammen aus demselben Renderpass wie die normale Anwendung.
pub(crate) mod bedienbild;
mod dachbild;
mod gruendachbild; // BIM-23
mod flachdachbild; // BIM-25
mod solarbild; // BIM-22
mod dacheinbaubild; // BIM-24
mod dachsicherheitbild; // BIM-26
mod lastabtragsbild; // STR-09
mod tuerbild; // BIM-39
mod ausbaubild; // BIM-41
mod hausgruppebild; // BIM-40
pub(crate) mod cae;
mod referenzbild; // BIM-20
mod umbaubild; // BIM-31
mod hotelbild; // BIM-28
mod buerobild; // BIM-29
mod mehrfamilienbild; // BIM-30
pub(crate) mod raumtypbild; // BIM-35
mod einheitenbild; // BIM-34
mod dachformbild; // BIM-36
mod vorbaubild; // BIM-38
pub(crate) mod hallenbild; // BIM-42
mod richtpreisbild; // KOS-01
mod kostenbild; // KOS-03
mod kennzahlenbild; // LIVE-01
mod beschriftungsbild; // PLN-07
mod entscheidungsbild; // LIVE-04
mod installationsbild; // PLN-19
mod planbild; // PLN-05
mod ausfuehrungsschnittbild; // PLN-14
mod listenbild; // PLN-08
mod ausgabebild; // IFC-13
mod stabmodellbild; // STR-02, STR-05
mod entwaesserungsbild; // REG-04
mod tragwerksbild; // LIVE-05
mod fachbild;
mod serienbild; // DET-06
mod technikbild;
mod gelaendebild; // LAND-02
mod grundstueckbild; // LAND-03, LAND-04
mod erdbaubild; // LAND-06, LAND-07
mod gartenbild; // LAND-09
mod kollisionsbild; // KOD-04, KOD-05
mod leitungsbild; // LAND-10
pub(crate) mod erschliessungsbild; // BIM-16
pub(crate) mod achsenbild; // BIM-33
pub(crate) mod balkonbild; // BIM-32
pub(crate) mod kellerbild; // BIM-37
pub(crate) mod schornsteinbild; // BIM-37
pub(crate) mod fussbodenbild; // HEI-03
pub(crate) mod wandformbild; // BIM-46
mod ausfuehrungsblattbild; // PLN-18
mod ausfuehrungsgrundrissbild; // PLN-13
mod tragwerksplanbild; // PLN-06
mod revisionsbild; // PLN-11
mod rohbaubild; // PLN-15
pub(crate) mod werkblattbild; // PLN-16
pub(crate) mod flaechenbild; // PLN-17
mod leistungsbild; // PLN-09
pub(crate) mod kostenstandbild; // PLN-10
mod zonenbild; // ENE-01, KUE-01
mod huellenbild; // ENE-02, ENE-03
mod papierplanbild; // ENT-04
mod fachbauteilbild; // IFC-10
use crate::app::Plan;
use eframe::egui::{self, Context, Event, ViewportCommand};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Clone, Copy)]
struct Window {
    width: u32,
    height: u32,
    scale: Option<u32>,
}
impl Window {
    fn settings() -> Option<Self> {
        static PROBE: std::sync::OnceLock<Option<Window>> = std::sync::OnceLock::new();
        *PROBE.get_or_init(|| {
            std::env::args_os().skip(1).find_map(|s| {
                let arg = s.to_str()?.strip_prefix("--fensterprobe=")?;
                let (width, scale) = if let Some((w, p)) = arg.split_once('-') {
                    (
                        w,
                        Some(match p {
                            "100" => 100,
                            "125" => 125,
                            "150" => 150,
                            "200" => 200,
                            _ => return None,
                        }),
                    )
                } else {
                    (arg, None)
                };
                let (width, height) = match width {
                    "3840" => (3840, 2160),
                    "3440" => (3440, 1440),
                    "3072" => (3072, 1728),
                    "2560" => (2560, 1440),
                    "1920" => (1920, 1080),
                    "1440" => (1440, 900),
                    "1280" => (1280, 720),
                    "1024" => (1024, 620),
                    "720" => (720, 640),
                    _ => return None,
                };
                Some(Self {
                    width,
                    height,
                    scale,
                })
            })
        })
    }
    fn check(&self, c: &Context) -> bool {
        if let Some(scale) = self.scale {
            let target = scale as f32 * 0.01;
            if (target - c.pixels_per_point()).abs() > 0.001 {
                c.set_pixels_per_point(target);
                return false;
            }
            let now = c.screen_rect().size();
            let desired = egui::vec2(self.width as f32, self.height as f32);
            if (now - desired).length() > 0.8 {
                c.send_viewport_cmd(ViewportCommand::InnerSize(desired));
                return false;
            }
        }
        true
    }
}
pub(crate) fn size() -> Option<[f32; 2]> {
    Window::settings().map(|w| [w.width as f32, w.height as f32])
}
pub(crate) fn scaled() -> bool {
    Window::settings().is_some_and(|s| s.scale.is_some())
}
fn id() -> egui::Id {
    egui::Id::new("fenster-testlauf")
}
struct Run {
    werkplan: bool,
    cae: bool,
    aufzug: bool,
    skizze: bool,
    zonen: bool,
    dir: PathBuf,
    index: usize,
    start: Instant,
    frames: usize,
    awaiting: bool,
}
type State = Arc<Mutex<Run>>;
/// KI-07: Der Dialog beim ersten Start, wenn noch keine KI-Wahl gespeichert ist.
const ERSTSTART: &str = "Erststart";
/// Erstes Bild der Haustechnik.
const TECHNIKBILD: usize = FACHBILD + fachbild::NAMEN.len();
/// BIM-13: Erstes Bild zum Dachanschluss.
const DACHBILD: usize = TECHNIKBILD + technikbild::NAMEN.len();
/// BIM-23: Erstes Bild zum Gründach.
const GRUENDACHBILD: usize = DACHBILD + dachbild::NAMEN.len();
/// LAND-02: Erstes Bild zum Gelände.
const GELAENDEBILD: usize = GRUENDACHBILD + gruendachbild::NAMEN.len();
/// BIM-22: Erstes Bild der Solaranlage.
const SOLARBILD: usize = GELAENDEBILD + gelaendebild::NAMEN.len();
/// BIM-24: Erstes Bild der Dacheinbauten.
const DACHEINBAUBILD: usize = SOLARBILD + solarbild::NAMEN.len();
/// BIM-26: Erstes Bild zur Dachsicherheit.
const DACHSICHERHEITBILD: usize = DACHEINBAUBILD + dacheinbaubild::NAMEN.len();
/// BIM-25: Erstes Bild zum Flachdachgefälle.
const FLACHDACHBILD: usize = DACHSICHERHEITBILD + dachsicherheitbild::NAMEN.len();
/// BIM-16: Erstes Bild der Erschließung.
const ERSCHLIESSUNGSBILD: usize = FLACHDACHBILD + flachdachbild::NAMEN.len();
/// BIM-37: Erstes Bild zum Keller, danach das erste zum Schornstein.
const KELLERBILD: usize = ERSCHLIESSUNGSBILD + erschliessungsbild::NAMEN.len();
const SCHORNSTEINBILD: usize = KELLERBILD + kellerbild::NAMEN.len();
/// HEI-03: Erstes Bild der Fußbodenheizung.
const FUSSBODENBILD: usize = SCHORNSTEINBILD + schornsteinbild::NAMEN.len();
/// BIM-20: Erstes Bild des Referenzwohnhauses.
const REFERENZBILD: usize = FUSSBODENBILD + fussbodenbild::NAMEN.len();
/// BIM-31: Erstes Bild des Referenzumbaus.
const UMBAUBILD: usize = REFERENZBILD + referenzbild::NAMEN.len();
/// BIM-28: Erstes Bild des Referenzhotels.
const HOTELBILD: usize = UMBAUBILD + umbaubild::NAMEN.len();
/// BIM-29: Erstes Bild des Referenzbüros.
const BUEROBILD: usize = HOTELBILD + hotelbild::NAMEN.len();
/// BIM-30: Erstes Bild des Referenzmehrfamilienhauses.
const MEHRFAMILIENBILD: usize = BUEROBILD + buerobild::NAMEN.len();
/// LAND-03, LAND-04: Erstes Bild zu Flurstücken und Auflagen.
const GRUNDSTUECKBILD: usize = MEHRFAMILIENBILD + mehrfamilienbild::NAMEN.len();
/// LAND-06, LAND-07: Erstes Bild zu Baugrund und Baugrube.
const ERDBAUBILD: usize = GRUNDSTUECKBILD + grundstueckbild::NAMEN.len();
/// BIM-33: Erstes Bild zum Achsraster.
const ACHSENBILD: usize = ERDBAUBILD + erdbaubild::NAMEN.len();
/// BIM-35: Erstes Bild der Raum- und Geschosstypen.
const RAUMTYPBILD: usize = ACHSENBILD + achsenbild::NAMEN.len();
/// BIM-34: Erstes Bild der Nutzungseinheiten.
const EINHEITENBILD: usize = RAUMTYPBILD + raumtypbild::NAMEN.len();
/// BIM-36: Erstes Bild der Dachformen.
const DACHFORMBILD: usize = EINHEITENBILD + einheitenbild::NAMEN.len();
/// BIM-38: Erstes Bild der Vordächer und Wintergärten.
const VORBAUBILD: usize = DACHFORMBILD + dachformbild::NAMEN.len();
/// BIM-39: Erstes Bild zu Türen und Trennwänden.
const TUERBILD: usize = VORBAUBILD + vorbaubild::NAMEN.len();
/// BIM-41: Erstes Bild zum Ausbau.
const AUSBAUBILD: usize = TUERBILD + tuerbild::NAMEN.len();
/// BIM-40: Erstes Bild der Reihe aus drei Häusern.
const HAUSGRUPPENBILD: usize = AUSBAUBILD + ausbaubild::NAMEN.len();
const HALLENBILD: usize = HAUSGRUPPENBILD + hausgruppebild::NAMEN.len();
/// BIM-32: Erstes Bild der Balkone.
const BALKONBILD: usize = HALLENBILD + hallenbild::NAMEN.len();
/// LAND-09: Erstes Bild zu den Freianlagen.
const GARTENBILD: usize = BALKONBILD + balkonbild::NAMEN.len();
/// LAND-10: Erstes Bild zu den Außenleitungen.
const LEITUNGSBILD: usize = GARTENBILD + gartenbild::NAMEN.len();
/// KOS-01: Erstes Bild der Richtpreise.
const RICHTPREISBILD: usize = LEITUNGSBILD + leitungsbild::NAMEN.len();
/// LIVE-01: Erstes Bild der Kennzahlenleiste.
const KENNZAHLENBILD: usize = RICHTPREISBILD + richtpreisbild::NAMEN.len();
/// LIVE-04: Erstes Bild der Entscheidungen.
const ENTSCHEIDUNGSBILD: usize = KENNZAHLENBILD + kennzahlenbild::NAMEN.len();
/// PLN-07: Erstes Bild zu den Beschriftungen.
const BESCHRIFTUNGSBILD: usize = ENTSCHEIDUNGSBILD + entscheidungsbild::NAMEN.len();
/// PLN-05: Erstes Bild der abgeleiteten Pläne.
const PLANBILD: usize = BESCHRIFTUNGSBILD + beschriftungsbild::NAMEN.len();
/// PLN-08: Erstes Bild der Listen.
const LISTENBILD: usize = PLANBILD + planbild::NAMEN.len();
/// REG-04: Erstes Bild zur Grundstücksentwässerung.
const ENTWAESSERUNGSBILD: usize = LISTENBILD + listenbild::NAMEN.len();
/// KOD-04, KOD-05: Erstes Bild zu Modellständen und Kollisionen.
const KOLLISIONSBILD: usize = ENTWAESSERUNGSBILD + entwaesserungsbild::NAMEN.len();
/// KOS-03: Erstes Bild der Baukosten mit Keller und Außenanlagen.
const KOSTENBILD: usize = KOLLISIONSBILD + kollisionsbild::NAMEN.len();
/// LIVE-05: Erstes Bild zum Überschlag von Stäben und Dächern.
const TRAGWERKSBILD: usize = KOSTENBILD + kostenbild::NAMEN.len();
/// BIM-46: Erstes Bild der Wandformen.
const WANDFORMBILD: usize = TRAGWERKSBILD + tragwerksbild::NAMEN.len();
/// PLN-11: Erstes Bild zur Revision am Blatt.
const REVISIONSBILD: usize = WANDFORMBILD + wandformbild::NAMEN.len();
/// PLN-18: Erstes Bild zum Blattaufbau der Ausführungspläne.
const AUSFUEHRUNGSBLATTBILD: usize = REVISIONSBILD + revisionsbild::NAMEN.len();
/// PLN-13: Erstes Bild zum Ausführungsgrundriss.
const AUSFUEHRUNGSGRUNDRISSBILD: usize = AUSFUEHRUNGSBLATTBILD + ausfuehrungsblattbild::NAMEN.len();
/// PLN-15: Erstes Bild der Rohbaupläne.
const ROHBAUBILD: usize = AUSFUEHRUNGSGRUNDRISSBILD + ausfuehrungsgrundrissbild::NAMEN.len();
/// PLN-14: Erstes Bild der Ausführungsschnitte und Ansichten.
const AUSFUEHRUNGSSCHNITTBILD: usize = ROHBAUBILD + rohbaubild::NAMEN.len();
/// PLN-16: Erstes Bild der Werkblätter.
const WERKBLATTBILD: usize = AUSFUEHRUNGSSCHNITTBILD + ausfuehrungsschnittbild::NAMEN.len();
/// PLN-17: Erstes Bild der Boden-, Decken- und Dachpläne.
const FLAECHENBILD: usize = WERKBLATTBILD + werkblattbild::NAMEN.len();
/// PLN-19: Erstes Bild der Installationspläne.
const INSTALLATIONSBILD: usize = FLAECHENBILD + flaechenbild::NAMEN.len();
/// PLN-06: Erstes Bild der Bewehrungs- und Montagepläne.
const TRAGWERKSPLANBILD: usize = INSTALLATIONSBILD + installationsbild::NAMEN.len();
/// DET-06: Erstes Bild zur Teilfreigabe von Detailserien.
const SERIENBILD: usize = TRAGWERKSPLANBILD + tragwerksplanbild::NAMEN.len();
/// PLN-09: Erstes Bild des Leistungsverzeichnisses.
const LEISTUNGSBILD: usize = SERIENBILD + serienbild::NAMEN.len();
/// PLN-10: Erstes Bild der Kostenfortschreibung.
const KOSTENSTANDBILD: usize = LEISTUNGSBILD + leistungsbild::NAMEN.len();
/// STR-09: Erstes Bild zum Lastabtrag im Umbau.
const LASTABTRAGSBILD: usize = KOSTENSTANDBILD + kostenstandbild::NAMEN.len();
/// ENE-01, KUE-01: Erstes Bild der thermischen Zonen.
const ZONENBILD: usize = LASTABTRAGSBILD + lastabtragsbild::NAMEN.len();
/// ENE-02, ENE-03: Erstes Bild der Hüllflächen und Wärmebrücken.
const HUELLENBILD: usize = ZONENBILD + zonenbild::NAMEN.len();
/// ENT-04: Erstes Bild zum Papierplan.
const PAPIERPLANBILD: usize = HUELLENBILD + huellenbild::NAMEN.len();
/// IFC-10: Erstes Bild der Bauteile aus IFC.
const FACHBAUTEILBILD: usize = PAPIERPLANBILD + papierplanbild::NAMEN.len();
/// IFC-13: Erstes Bild zum Fenster „Ausgeben“.
const AUSGABEBILD: usize = FACHBAUTEILBILD + fachbauteilbild::NAMEN.len();
/// STR-02, STR-05: Erstes Bild zum Stabmodell.
const STABMODELLBILD: usize = AUSGABEBILD + ausgabebild::NAMEN.len();
/// Erstes Fachbild.
const FACHBILD: usize =
    bedienbild::START + bedienbild::NAMEN.len() + crate::detailauftrag::probe::NAMEN.len();
/// Beispielprojekt und Einstieg wie beim Start der App, immer ohne KI.
fn startzustand(p: &mut Plan) {
    p.konto.starten(true);
    p.sample_workshop();
    // UX-05: wie der Startzustand der App.
    p.beispiel_typen();
    p.open_entry();
    p.notice = None;
}
/// „KI und Konto“ liegt über dem ganzen Fenster. Außer in den beiden eigenen
/// Ansichten wäre das Bild als Beleg unbrauchbar.
fn verdeckt(name: &str, p: &Plan) -> bool {
    p.konto.showing() && !matches!(name, "Konto" | ERSTSTART)
}
pub(crate) fn setup(p: &mut Plan, c: &Context, width: u32) {
    if std::env::args_os().any(|a|a=="--bauphysikprobe"){
        startzustand(p);
        crate::analyse::bauphysik::probe::anlegen(c);
        return;
    }
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("Test/Fenster")
        .join(env!("CARGO_PKG_VERSION"))
        .join(
            Window::settings()
                .and_then(|w| w.scale)
                .map_or_else(|| width.to_string(), |s| format!("{width}-{s}")),
        );
    let cae = std::env::args_os().any(|a| a == "--cae-probe");
    let werkplan = std::env::args_os().any(|a| a == "--werkplanprobe");
    let aufzug = cae && std::env::args_os().any(|a| a == "--cae-kollision");
    let skizze = cae && !aufzug && std::env::args_os().any(|a| a == "--cae-skizze");
    let zonen = cae && !aufzug && !skizze && std::env::args_os().any(|a| a == "--cae-zonen");
    let dir = if cae {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/CAE")
            .join(env!("CARGO_PKG_VERSION")).join(dir.file_name().unwrap())
    } else { dir };
    let dir = if aufzug { dir.join("Aufzug") } else if skizze { dir.join("Skizze") } else if zonen { dir.join("Zonen") } else { dir };
    std::fs::create_dir_all(&dir).expect("Bildbeleg");
    startzustand(p);
    let index = if cae && !aufzug && !skizze && !zonen { cae::einzelbild().unwrap_or(0) } else { 0 };
    if werkplan {
        if !std::env::args_os().any(|a|a=="--sprachfolgeprobe") {
            crate::agentenlauf::fenster::probe(p,c,0);
        }
    } else if aufzug {
        kollisionsbild::hotel(p, 0, width, &dir);
    } else if skizze {
        p.skizzenprobe(0).expect("Bildvorlage und leerer Entwurf");
    } else if zonen {
        zonenbild::einzeln(p, 0);
    } else if cae {
        // Diese drei Einzelaufnahmen setzen die jeweils vorige Auswahl voraus.
        if matches!(index, 1 | 9 | 11 | 16) { cae::screen(p, index - 1, width); }
        cae::vorbereiten(p, c, index, width);
        if index == 12 { cae::fachort_laden(p, c); }
    }
    c.data_mut(|d| {
        d.insert_temp(
            id(),
            Arc::new(Mutex::new(Run {
                werkplan,
                cae: cae && !aufzug && !skizze && !zonen,
                aufzug,
                skizze,
                zonen,
                dir,
                index,
                start: Instant::now(),
                frames: 0,
                awaiting: false,
            })),
        )
    });
}
impl Plan {
    pub(crate) fn screen_probe(&mut self, c: &Context) -> bool {
        if let Some(spec)=Window::settings(){
            if !spec.check(c){c.request_repaint();return true;}
            if crate::analyse::bauphysik::probe::bild(self,c){return true;}
        }
        let Some(run) = c.data(|d| d.get_temp::<State>(id())) else {
            return false;
        };
        let mut r = run.lock().unwrap();
        let mut names = vec![
            "Einstieg",
            "Konto",
            "Grundriss",
            "Modell",
            "Suche",
            "Wohnhaus",
            "Anbau",
            "Schnitt",
            "Struktur",
            "Aufmass",
            "Mobil",
            "Beleg",
            "Zuordnung",
            "Geschosse",
            "Hoehenfolge",
            "Fensterfokus",
            "Geschossansicht",
            "Kamera",
            "Kalibrierung",
            "Kamerawerte",
            "Kamerastart",
            "Vermessung",
            "Kontrollpunkte",
            "Bezug",
            "Scans",
            "Einpassung",
            "Passpunkte",
            "Scanstand",
            "Bildstart",
            "Bildpaar",
            "Bildauswahl",
            "Bildpruefung",
            "Punktwolke",
            "Messflaechen",
            "Raumtiefe",
            "Raumpruefung",
            "Ausgleich",
            "Massbelege",
            "Wandtyp",
            "Aufbau",
            "Karte",
            "Kontrollbild",
            "Uebergaenge",
            "Unterbrechung",
            "Quellen",
            "Materialannahme",
            "Quellenverlauf",
            "Messung",
            "Folgen",
            "Wandmengen",
            "Planbezuege",
            "Neuberechnung",
            "Masskontrolle",
            "Fertigung",
            "Messfreigabe",
            "Massnachweis",
            "Bestandsraum",
            "Wandmessung",
            "Luecke",
            "Scanlage",
            "Bestandsvorschau",
            "Scanvergleich",
            "Vergleichswerte",
            "Verlauf",
            "Wiederholen",
            "Bildrahmen",
            "Ausschnitt",
            "Kantenbeleg",
            "Bildkorrektur",
            "Versatz",
            "Versatzpruefung",
            "Profil",
            "Profilwerte",
            "Profilpruefung",
            "Profilfehler",
            "Profilauftrag",
            "ProfilImPlan",
            "Erdarbeiten",
            "Hoehenlinien",
            "Teilflaeche",
            "Gelaendeauftrag",
            "Gelaendepruefung",
            "GelaendeImHaus",
            "Profilplatte",
            "Profilring",
            "Profilweg",
            "Profilquerschnitt",
            "Profilbauauftrag",
            "Profilbaufreigabe",
            "Profilbaufolge",
            "Profilbau3D",
            "LaengeWinkel",
            "Bezugsachse",
            "Lageauftrag",
            "Lagepruefung",
            "Schnittbox",
            "TuerOffen",
            "Schnittkante",
            "Teilpunkt",
            "Trennung",
            "Kollision",
            "Spiegelachse",
            "Spiegelpruefung",
            "Streckrahmen",
            "Mehrlaenge",
            "Wandauswahl",
            "Eckradius",
            "Bogenpruefung",
            "SplineMass",
            "Schacht",
            "Hochschnitt",
            "Deckenloch",
            "Werkzeug",
            "Schachtauftrag",
            "Schachtpruefung",
            "Schachtkante",
            "Schachtlage",
            "Schachtfehler",
            "Griff",
            "Fensteransicht",
            "Bruestung",
            "Fensterachse",
            "Sturzauftrag",
            "Sturzpruefung",
            "Masszahl",
            "Tuergriff",
            "Hoehenfehler",
            "Fensterseite",
            "SchachtImHaus",
            "SchachtImEG",
            "Putz",
            "PutzGeteilt",
            "PutzFenster",
            "PutzFensterGeteilt",
            "Schraeg",
            "SchraegGeteilt",
            "Versprung",
            "Garten",
            "Hof",
            "Sued",
            "Westecke",
            "Giebelpruefung",
            "GiebelGarten",
            "GiebelHof",
            "GiebelSued",
            "GiebelWest",
            "GiebelFehler",
            "Rendern",
            "KameraLicht",
            "Oberflaechen",
            "Bildauftrag",
            "Bildvergleich",
            "Renderpruefung",
            "Renderkorrektur",
            "Bildausgabe",
            "Renderbild",
            "Dachblick",
            "Standort",
            "Grundrissblick",
            "Wohnung",
            "Fensterfamilien",
            "Fensterteilung",
            "Glaslichte",
            "Typmasse",
            "Fensterwahl",
            "Familienauftrag",
            "Teilungsvorschlag",
            "Familienpruefung",
            "Familienvergleich",
            "Buerovorlagen",
            "Fensterfehler",
            "Familienfenster",
            "Gruendung",
            "Gruendungsplan",
            "Sohlenmasse",
            "Fundamentquerschnitt",
            "Fundamentstufen",
            "Einzelplatte",
            "Fundamentauftrag",
            "Fundamentvorschlag",
            "Gruendungspruefung",
            "Gruendungsblatt",
            "Fundamentkollision",
            "Fundamente",
            "Wandwaehlen",
            "Putzkontur",
            "Massflaeche",
            "Wandmasse",
            "AnstrichMaterial",
            "Anbauholz",
            "Anstrichauftrag",
            "Materialvergleich",
            "Anstrichpruefung",
            "Fassadenkorrektur",
            "Wandkorrektur",
            "Fassadenfreigabe",
            "Holzfassade",
        ];
        names.extend(bedienbild::NAMEN);
        names.extend(crate::detailauftrag::probe::NAMEN); // DET-01
        names.extend(fachbild::NAMEN);
        names.extend(technikbild::NAMEN);
        names.extend(dachbild::NAMEN); // BIM-13
        names.extend(gruendachbild::NAMEN); // BIM-23
        names.extend(gelaendebild::NAMEN); // LAND-02
        names.extend(solarbild::NAMEN); // BIM-22
        names.extend(dacheinbaubild::NAMEN); // BIM-24
        names.extend(dachsicherheitbild::NAMEN); // BIM-26
        names.extend(flachdachbild::NAMEN); // BIM-25
        names.extend(erschliessungsbild::NAMEN); // BIM-16
        names.extend(kellerbild::NAMEN); // BIM-37
        names.extend(schornsteinbild::NAMEN); // BIM-37
        names.extend(fussbodenbild::NAMEN); // HEI-03
        names.extend(referenzbild::NAMEN); // BIM-20
        names.extend(umbaubild::NAMEN); // BIM-31
        names.extend(hotelbild::NAMEN); // BIM-28
        names.extend(buerobild::NAMEN); // BIM-29
        names.extend(mehrfamilienbild::NAMEN); // BIM-30
        names.extend(grundstueckbild::NAMEN); // LAND-03, LAND-04
        names.extend(erdbaubild::NAMEN); // LAND-06, LAND-07
        names.extend(achsenbild::NAMEN); // BIM-33
        names.extend(raumtypbild::NAMEN); // BIM-35
        names.extend(einheitenbild::NAMEN); // BIM-34
        names.extend(dachformbild::NAMEN); // BIM-36
        names.extend(vorbaubild::NAMEN); // BIM-38
        names.extend(tuerbild::NAMEN); // BIM-39
        names.extend(ausbaubild::NAMEN); // BIM-41
        names.extend(hausgruppebild::NAMEN); // BIM-40
        names.extend(hallenbild::NAMEN); // BIM-42
        names.extend(balkonbild::NAMEN); // BIM-32
        names.extend(gartenbild::NAMEN); // LAND-09
        names.extend(leitungsbild::NAMEN); // LAND-10
        names.extend(richtpreisbild::NAMEN); // KOS-01
        names.extend(kennzahlenbild::NAMEN); // LIVE-01
        names.extend(entscheidungsbild::NAMEN); // LIVE-04
        names.extend(beschriftungsbild::NAMEN); // PLN-07
        names.extend(planbild::NAMEN); // PLN-05
        names.extend(listenbild::NAMEN); // PLN-08
        names.extend(entwaesserungsbild::NAMEN); // REG-04
        names.extend(kollisionsbild::NAMEN); // KOD-04, KOD-05
        names.extend(kostenbild::NAMEN); // KOS-03
        names.extend(tragwerksbild::NAMEN); // LIVE-05
        names.extend(wandformbild::NAMEN); // BIM-46
        names.extend(revisionsbild::NAMEN); // PLN-11
        names.extend(ausfuehrungsblattbild::NAMEN); // PLN-18
        names.extend(ausfuehrungsgrundrissbild::NAMEN); // PLN-13
        names.extend(rohbaubild::NAMEN); // PLN-15
        names.extend(ausfuehrungsschnittbild::NAMEN); // PLN-14
        names.extend(werkblattbild::NAMEN); // PLN-16
        names.extend(flaechenbild::NAMEN); // PLN-17
        names.extend(installationsbild::NAMEN); // PLN-19
        names.extend(tragwerksplanbild::NAMEN); // PLN-06
        names.extend(serienbild::NAMEN); // DET-06
        names.extend(leistungsbild::NAMEN); // PLN-09
        names.extend(kostenstandbild::NAMEN); // PLN-10
        names.extend(lastabtragsbild::NAMEN); // STR-09
        names.extend(zonenbild::NAMEN); // ENE-01, KUE-01
        names.extend(huellenbild::NAMEN); // ENE-02, ENE-03
        names.extend(papierplanbild::NAMEN); // ENT-04
        names.extend(fachbauteilbild::NAMEN); // IFC-10
        names.extend(ausgabebild::NAMEN); // IFC-13
        names.extend(stabmodellbild::NAMEN); // STR-02, STR-05
        // KI-07: immer zuletzt, damit die Nummern der übrigen Ansichten gelten.
        names.push(ERSTSTART);
        let sprache=r.werkplan && std::env::args_os().any(|a|a=="--sprachfolgeprobe");
        if sprache {
            names=vec!["Sprache-Rueckfrage","Sprache-Buero","Sprache-Folgen","Sprache-Heizung","Sprache-Neupruefung","Sprache-Heizflaeche"];
        } else if r.werkplan {
            names=vec!["Werkplan-Agent","Werkplan-Mappe","Garten-Auswahl","Garten-Grundriss","Garten-Schnitt","Garten-3D","Garten-Planfolge","Raum-Planfolge"];
        } else if r.aufzug {
            names = kollisionsbild::AUFZUG.to_vec();
        } else if r.skizze {
            names = Plan::skizzenbilder().to_vec();
        } else if r.zonen {
            names = zonenbild::NAMEN.to_vec();
            names.extend(zonenbild::VERGLEICH);
        } else if r.cae {
            names = cae::NAMEN.to_vec();
            if let Some(ix)=cae::einzelbild(){
                names.truncate(ix+1);
            }else if std::env::args_os().any(|a| a == "--cae-kurz") {
                names.truncate(2);
            }
        }
        if r.index==0 && names.iter().copied().collect::<std::collections::BTreeSet<_>>().len()!=names.len(){
            let _=std::fs::write(r.dir.join("Fehler.txt"),"Die Fensterprobe enthält doppelte Ausgabenamen.");
            return true;
        }
        if r.index >= names.len() {
            self.allow_exit = true;
            c.send_viewport_cmd(ViewportCommand::Close);
            return true;
        }
        let name = names[r.index];
        if verdeckt(name, self) {
            let text = format!("„KI und Konto“ verdeckt {name}.");
            let _ = std::fs::write(r.dir.join("Fehler.txt"), &text);
            eprintln!("{text}");
            std::process::exit(2)
        }
        if r.start.elapsed().as_secs() > if sprache {380}else{160} {
            let _ = std::fs::write(r.dir.join("Fehler.txt"), format!("Zeitlimit in {name}"));
            std::process::exit(2)
        }
        c.request_repaint_after(Duration::from_millis(32));
        let spec = Window::settings().expect("Messfenster");
        if !spec.check(c) {
            r.frames = 0;
            r.awaiting = false;
            return true;
        }
        // main setzt nach setup jede Fensterprobe auf den kontofreien
        // Startzustand. Die lokale Sprachprobe beginnt erst im ersten Bild.
        if sprache && r.index == 0 && self.konto.manual() {
            self.sprachfolge_probe(c, 0).expect("Sprachprobe");
            return true;
        }
        if sprache && !self.sprachfolge_bereit(r.index) {return true;}
        if r.werkplan && !sprache && !crate::agentenlauf::fenster::bereit(self,r.index) {
            return true;
        }
        if !r.awaiting {
            r.frames += 1;
            if r.cae && matches!(r.index,3|5) && r.frames==4{
                self.fenster_zurueck();
            }
            if r.cae && r.index==0 && std::env::args_os().any(|a|a=="--cae-fenster"){
                if cae::fenster(self,c,r.frames,&r.dir){return true}
            }
            if r.skizze && matches!(name, "Start-Zimmer" | "Start-Gebaeude") && !self.startbild_bereit() {
                r.frames = 0;
                return true;
            }
            if r.frames > if r.index >= bedienbild::START || r.skizze || r.zonen { 24 } else { 5 }
                && (!matches!(r.index,147..=159|184..=196) || self.studio.settled())
                && (!matches!(
                    name,
                    "Modell"
                        | "Wohnhaus-F13"
                        | "Wohnhaus"
                        | "Fensterfokus"
                        | "Geschossansicht"
                        | "GelaendeImHaus"
                        | "Profilbau3D"
                        | "Schnittbox"
                        | "TuerOffen"
                        | "Schnittkante"
                        | "SchachtImHaus"
                        | "SchachtImEG"
                        | "Putz"
                        | "PutzGeteilt"
                        | "PutzFenster"
                        | "PutzFensterGeteilt"
                        | "Schraeg"
                        | "SchraegGeteilt"
                        | "Versprung"
                        | "Garten"
                        | "Hof"
                        | "Sued"
                        | "Westecke"
                        | "GiebelGarten"
                        | "GiebelHof"
                        | "GiebelSued"
                        | "GiebelWest"
                        | "Dachgiebel"
                        | "Dachkehle"
                        | "Attika-3D"
                        | "Giebelfenster-3D"
                        | "Traufe-3D"
                        | "Attikaabdeckung-3D"
                        | "Gruendach-3D"
                        | "Solar-Satteldach-3D"
                        | "Erschliessung-3D"
                        | "Achsraster-3D" // BIM-33
                        | "Halle-3D"
                        | "Solar-Flachdach-3D"
                        | "Dacheinbau-Satteldach-3D"
                        | "Dacheinbau-Flachdach-3D"
                        | "Dachsicherheit-3D"
                        | "Flachdachgefaelle-3D"
                        | "Referenz-3D" // BIM-20
                        | "Referenz-3D-Anbau"
                        | "Umbau-R1-3D"
                        | "Umbau-R3-3D"
                        | "Umbau-R4-3D"
                        | "Hotel-3D" // BIM-28
                        | "Hotel-3D-Dach"
                        | "Buero-Eingang-3D"
                        | "Buero-Dach-3D"
                        | "Haeuser-3D" // BIM-40
                        | "MFH-3D-Suedseite" // BIM-30
                        | "MFH-3D-Nordseite"
                        | "Umgebung-3D" // LAND-13
                ) || (r.cae && !self.section.panes.model_visible()) || self.view.renderer.settled())
            {
                r.awaiting = true;
                c.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
            }
            return true;
        }
        let img = c.input(|i| {
            i.events.iter().find_map(|e| {
                if let Event::Screenshot { image, .. } = e {
                    Some(image.clone())
                } else {
                    None
                }
            })
        });
        if let Some(img) = img {
            if let Some(f) = spec.scale {
                if img.size
                    != [
                        (spec.width * f / 100) as usize,
                        (spec.height * f / 100) as usize,
                    ]
                {
                    r.awaiting = false;
                    r.frames = 0;
                    return true;
                }
            }
            if matches!(r.index,147..=159|184..=196) {
                crate::atelier::record(self, r.index, &r.dir).expect("Bildbeleg");
            }
            if r.cae && r.index<=1{
                cae::masse(self,&r.dir,r.index);
            }
            if r.cae {
                cae::fachbezug(self, c, r.index);
            }
            let file = std::fs::File::create(r.dir.join(format!("{name}.png"))).unwrap();
            let mut out = png::Encoder::new(
                std::io::BufWriter::new(file),
                img.width() as u32,
                img.height() as u32,
            );
            out.set_color(png::ColorType::Rgba);
            out.set_depth(png::BitDepth::Eight);
            out.set_compression(png::Compression::Fast);
            let mut w = out.write_header().unwrap();
            let pixels: Vec<u8> = img.pixels.iter().flat_map(|x| x.to_array()).collect();
            w.write_image_data(&pixels).unwrap();
            w.finish().unwrap();
            // PLN-13: Das ganze Blatt zusätzlich als PDF in voller Schärfe.
            if name == ausfuehrungsgrundrissbild::NAMEN[0] {
                let pdf = crate::planbuch::pdf(&self.doc, &self.book).expect("Blatt als PDF");
                std::fs::write(r.dir.join(format!("{name}.pdf")), pdf).unwrap();
            }
            r.frames = 0;
            r.index += 1;
            if r.index>=names.len() {
                if sprache {self.sprachfolge_probe(c,r.index).expect("Sprachprobe");}
                else if r.werkplan {crate::agentenlauf::fenster::probe(self,c,r.index);}
                self.allow_exit=true;
                c.send_viewport_cmd(ViewportCommand::Close);
                return true;
            }
            if r.werkplan {
                r.awaiting=false;
                if sprache {self.sprachfolge_probe(c,r.index).expect("Sprachprobe");}
                else {crate::agentenlauf::fenster::probe(self,c,r.index);}
                r.start=Instant::now();
                return true;
            }
            if r.zonen {
                r.awaiting = false;
                zonenbild::einzeln(self, r.index);
                r.start = Instant::now();
                return true;
            }
            if r.aufzug {
                r.awaiting = false;
                kollisionsbild::hotel(self, r.index, spec.width, &r.dir);
                r.start = Instant::now();
                return true;
            }
            if r.skizze {
                r.awaiting = false;
                if let Err(grund)=self.skizzenprobe(r.index) {
                    let _=std::fs::write(r.dir.join("Fehler.txt"),&grund);
                    eprintln!("{grund}");
                    std::process::exit(2)
                }
                r.start=Instant::now();
                return true;
            }
            if r.cae {
                r.awaiting=false;
                cae::vorbereiten(self, c, r.index, spec.width);
                if r.index == 12 { cae::fachort_laden(self, c); }
                r.start=Instant::now();
                return true;
            }
            if r.index == 1 {
                if let Some(first) = std::env::args_os()
                    .skip(1)
                    .find_map(|s| {
                        s.to_str()?
                            .strip_prefix("--pruefab=")?
                            .parse::<usize>()
                            .ok()
                    })
                    .filter(|n| {
                        matches!(*n, 109 | 118 | 128 | 130 | 141 | 147 | 160 | 172 | 184 | bedienbild::START)
                            || *n == bedienbild::START + bedienbild::NAMEN.len() // DET-01
                            || *n == FACHBILD
                            || *n == TECHNIKBILD
                            || *n == DACHBILD
                            || *n == GRUENDACHBILD
                            || *n == GELAENDEBILD // LAND-02
                            || *n == SOLARBILD // BIM-22
                            || *n == DACHEINBAUBILD // BIM-24
                            || *n == DACHSICHERHEITBILD // BIM-26
                            || *n == FLACHDACHBILD // BIM-25
                            || *n == ERSCHLIESSUNGSBILD // BIM-16
                            || *n == KELLERBILD // BIM-37
                            || *n == SCHORNSTEINBILD // BIM-37
                            || *n == FUSSBODENBILD // HEI-03
                            || *n == REFERENZBILD // BIM-20
                            || *n == UMBAUBILD // BIM-31
                            || *n == HOTELBILD // BIM-28
                            || *n == BUEROBILD // BIM-29
                            || *n == MEHRFAMILIENBILD // BIM-30
                            || *n == GRUNDSTUECKBILD // LAND-03, LAND-04
                            || *n == ERDBAUBILD // LAND-06, LAND-07
                            || *n == ACHSENBILD // BIM-33
                            || *n == RAUMTYPBILD // BIM-35
                            || *n == EINHEITENBILD // BIM-34
                            || *n == DACHFORMBILD // BIM-36
                            || *n == VORBAUBILD // BIM-38
                            || *n == TUERBILD // BIM-39
                            || *n == AUSBAUBILD // BIM-41
                            || *n == HAUSGRUPPENBILD // BIM-40
                            || *n == HALLENBILD // BIM-42
                            || *n == BALKONBILD // BIM-32
                            || *n == GARTENBILD // LAND-09
                            || *n == LEITUNGSBILD // LAND-10
                            || *n == KENNZAHLENBILD // LIVE-01
                            || *n == ENTSCHEIDUNGSBILD // LIVE-04
                            || *n == BESCHRIFTUNGSBILD // PLN-07
                            || *n == PLANBILD // PLN-05
                            || *n == LISTENBILD // PLN-08
                            || *n == ENTWAESSERUNGSBILD // REG-04
                            || *n == KOLLISIONSBILD // KOD-04, KOD-05
                            || *n == TRAGWERKSBILD // LIVE-05
                            || *n == WANDFORMBILD // BIM-46
                            || *n == REVISIONSBILD // PLN-11
                            || *n == AUSFUEHRUNGSBLATTBILD // PLN-18
                            || *n == AUSFUEHRUNGSGRUNDRISSBILD // PLN-13
                            || *n == ROHBAUBILD // PLN-15
                            || *n == AUSFUEHRUNGSSCHNITTBILD // PLN-14
                            || *n == WERKBLATTBILD // PLN-16
                            || *n == FLAECHENBILD // PLN-17
                            || *n == INSTALLATIONSBILD // PLN-19
                            || *n == TRAGWERKSPLANBILD // PLN-06
                            || *n == SERIENBILD // DET-06
                            || *n == LEISTUNGSBILD // PLN-09
                            || *n == KOSTENSTANDBILD // PLN-10
                            || *n == LASTABTRAGSBILD // STR-09
                            || *n == ZONENBILD // ENE-01, KUE-01
                            || *n == HUELLENBILD // ENE-02, ENE-03
                            || *n == PAPIERPLANBILD // ENT-04
                            || *n == FACHBAUTEILBILD // IFC-10
                            || *n == AUSGABEBILD // IFC-13
                            || *n == STABMODELLBILD // STR-02, STR-05
                    })
                {
                    r.index = first;
                    self.entry.open = false;
                }
            }
            r.awaiting = false;
            match r.index {
                1 => {
                    self.entry.open = false;
                    self.konto.offline_screen();
                }
                2 => {
                    self.konto.ohne_ki();
                    self.replace(crate::beispiel::haus(), "Haus am Hof");
                    self.select(Some(21));
                    self.prompt =
                        "Verschiebe das ausgewählte Fenster um 125 mm nach rechts.".into();
                    self.perspective = false;
                    self.ng.open = false;
                }
                3 => {
                    self.perspective = true;
                }
                4 => {
                    self.open_commands();
                }
                5 => {
                    self.entry.open = false;
                    let (d, b) = crate::wohnhaus::project().expect("Wohnhaus");
                    self.show_residence(d, b);
                }
                6 => {
                    self.perspective = false;
                    self.select(Some(125));
                    self.fit = true;
                }
                7 => {
                    self.open_section();
                }
                8 => {
                    self.tool(crate::app::Tool::Select);
                    self.select(Some(125));
                    self.open_structure();
                }
                9 => {
                    self.structure = Default::default();
                    self.open_survey();
                }
                10..=12 => crate::aufnahme::dialog::probe::screen(self, c, r.index)
                    .expect("Aufnahmeprüfung"),
                13..=14 => crate::stapel::dialog::screen(self, r.index).expect("Geschossprüfung"),
                17..=20 => crate::kamera::dialog::screen(self, r.index).expect("Kameraprüfung"),
                21..=23 => crate::vermessung::dialog::screen(self, r.index),
                24..=27 => crate::laserscan::dialog::screen(self, r.index).expect("Laserscan"),
                28..=31 => crate::bildserie::dialog::screen(self, r.index).expect("Bildfolge"),
                32 => crate::laserscan::dialog::screen(self, r.index).expect("Punktwolke"),
                33 => crate::laserscan::dialog::screen(self, r.index).expect("Messflächen"),
                34..=37 => crate::bildserie::dialog::screen(self, r.index).expect("Raumtiefe"),
                38..=39 => crate::typen::probe::screen(self, r.index).expect("Wandaufbau"),
                40..=41 => crate::bildserie::dialog::screen(self, r.index).expect("Tiefenkarte"),
                42..=43 => crate::uebergaenge::dialog::screen(self, r.index).expect("Anschluss"),
                48..=51 => crate::folgen::dialog::screen(self, r.index).expect("Änderungsfolgen"),
                52..=55 => crate::aufmass::kontrollstand::dialog::screen(self, r.index)
                    .expect("Maßkontrolle"),
                56..=62 | 65..=68 => {
                    crate::laserscan::dialog::screen(self, r.index).expect("Bestandsraum")
                }
                63..=64 | 69..=70 => crate::journal::screen(self, r.index).expect("Verlauf"),
                71..=76 => crate::profil::screen(self, r.index).expect("Profil"),
                83..=90 => crate::profilbau::screen(self, r.index).expect("Profilkörper"),
                91..=94 => crate::profil::praxis::screen(self, r.index).expect("Punktmaß"),
                106..=108 => crate::profil::ausformprobe::screen(self, r.index).expect("Rundung"),
                109..=117 => crate::profilbau::schnitt::screen(self, r.index).expect("Schacht"),
                128..=129 => crate::profilbau::schnitt::house_view(self, r.index == 129)
                    .expect("Durchbruch im Haus"),
                118..=127 => crate::greifen::screen(self, r.index).expect("Griff"),
                130..=140 => crate::raum::fassade::screen(self, r.index).expect("Fassadenprobe"),
                141..=146 => crate::baukoerper::giebelprobe::screen(self, r.index).expect("Giebel"),
                147..=159 | 184..=196 => {
                    crate::atelier::screen(self, c, r.index).expect("Bildprobe")
                }
                160..=171 => crate::typen::familie::screen(self, r.index).expect("Familie"),
                172..=183 => crate::baukoerper::gruendung::screen(self, r.index).expect("Gründung"),
                98..=105 => crate::umformen::screen(self, r.index).expect("Umformen"),
                95..=97 => {
                    crate::raum::messfenster::sichtprobe::screen(self, r.index).expect("Schnittbox")
                }
                77..=82 => {
                    crate::gelaende::erdarbeit::probe::screen(self, r.index).expect("Gelände")
                }
                44..=47 => {
                    crate::aufmass::belege::dialog::screen(self, r.index).expect("Bauteilquellen")
                }
                15 => {
                    self.bau.order = Default::default();
                    self.select(Some(124));
                    self.perspective = true;
                    self.aim_selection();
                }
                16 => {
                    self.view.overview();
                    self.view.single = true;
                    self.view.yaw = -0.65;
                    self.view.pitch = 0.92;
                }
                n if names.get(n) == Some(&ERSTSTART) => {
                    // Frische Oberfläche, wie nach dem Programmstart.
                    *self = Plan::new(c);
                    startzustand(self);
                    self.konto.erststart_ansicht();
                }
                n if n >= STABMODELLBILD => stabmodellbild::screen(self, n - STABMODELLBILD), // STR-02, STR-05
                n if n >= AUSGABEBILD => ausgabebild::screen(self, n - AUSGABEBILD), // IFC-13
                n if n >= FACHBAUTEILBILD => fachbauteilbild::screen(self, n - FACHBAUTEILBILD), // IFC-10
                n if n >= PAPIERPLANBILD => papierplanbild::screen(self, n - PAPIERPLANBILD), // ENT-04
                n if n >= HUELLENBILD => huellenbild::screen(self, n - HUELLENBILD), // ENE-02, ENE-03
                n if n >= ZONENBILD => zonenbild::screen(self, n - ZONENBILD), // ENE-01, KUE-01
                n if n >= LASTABTRAGSBILD => lastabtragsbild::screen(self, n - LASTABTRAGSBILD), // STR-09
                n if n >= KOSTENSTANDBILD => kostenstandbild::screen(self, n - KOSTENSTANDBILD), // PLN-10
                n if n >= LEISTUNGSBILD => leistungsbild::screen(self, n - LEISTUNGSBILD), // PLN-09
                n if n >= SERIENBILD => serienbild::screen(self, n - SERIENBILD), // DET-06
                n if n >= TRAGWERKSPLANBILD => tragwerksplanbild::screen(self, n - TRAGWERKSPLANBILD), // PLN-06
                n if n >= INSTALLATIONSBILD => installationsbild::screen(self, n - INSTALLATIONSBILD), // PLN-19
                n if n >= FLAECHENBILD => flaechenbild::screen(self, n - FLAECHENBILD), // PLN-17
                n if n >= WERKBLATTBILD => werkblattbild::screen(self, n - WERKBLATTBILD), // PLN-16
                n if n >= AUSFUEHRUNGSSCHNITTBILD => ausfuehrungsschnittbild::screen(self, n - AUSFUEHRUNGSSCHNITTBILD), // PLN-14
                n if n >= ROHBAUBILD => rohbaubild::screen(self, n - ROHBAUBILD), // PLN-15
                n if n >= AUSFUEHRUNGSGRUNDRISSBILD => ausfuehrungsgrundrissbild::screen(self, n - AUSFUEHRUNGSGRUNDRISSBILD), // PLN-13
                n if n >= AUSFUEHRUNGSBLATTBILD => ausfuehrungsblattbild::screen(self, n - AUSFUEHRUNGSBLATTBILD), // PLN-18
                n if n >= REVISIONSBILD => revisionsbild::screen(self, n - REVISIONSBILD), // PLN-11
                n if n >= WANDFORMBILD => wandformbild::screen(self, n - WANDFORMBILD), // BIM-46
                n if n >= TRAGWERKSBILD => tragwerksbild::screen(self, n - TRAGWERKSBILD), // LIVE-05
                n if n >= KOSTENBILD => kostenbild::screen(self, n - KOSTENBILD), // KOS-03
                n if n >= KOLLISIONSBILD => kollisionsbild::screen(self, n - KOLLISIONSBILD), // KOD-04, KOD-05
                n if n >= ENTWAESSERUNGSBILD => entwaesserungsbild::screen(self, n - ENTWAESSERUNGSBILD), // REG-04
                n if n >= LISTENBILD => listenbild::screen(self, n - LISTENBILD), // PLN-08
                n if n >= PLANBILD => planbild::screen(self, n - PLANBILD), // PLN-05
                n if n >= BESCHRIFTUNGSBILD => beschriftungsbild::screen(self, n - BESCHRIFTUNGSBILD), // PLN-07
                n if n >= ENTSCHEIDUNGSBILD => entscheidungsbild::screen(self, n - ENTSCHEIDUNGSBILD), // LIVE-04
                n if n >= KENNZAHLENBILD => kennzahlenbild::screen(self, n - KENNZAHLENBILD), // LIVE-01
                n if n >= RICHTPREISBILD => richtpreisbild::screen(self, c, n - RICHTPREISBILD), // KOS-01
                n if n >= LEITUNGSBILD => leitungsbild::screen(self, n - LEITUNGSBILD), // LAND-10
                n if n >= GARTENBILD => gartenbild::screen(self, n - GARTENBILD), // LAND-09
                n if n >= BALKONBILD => balkonbild::screen(self, n - BALKONBILD), // BIM-32
                n if n >= HALLENBILD => hallenbild::screen(self, n - HALLENBILD), // BIM-42
                n if n >= HAUSGRUPPENBILD => hausgruppebild::screen(self, n - HAUSGRUPPENBILD), // BIM-40
                n if n >= AUSBAUBILD => ausbaubild::screen(self, n - AUSBAUBILD), // BIM-41
                n if n >= TUERBILD => tuerbild::screen(self, n - TUERBILD), // BIM-39
                n if n >= VORBAUBILD => vorbaubild::screen(self, n - VORBAUBILD), // BIM-38
                n if n >= DACHFORMBILD => dachformbild::screen(self, n - DACHFORMBILD), // BIM-36
                n if n >= EINHEITENBILD => einheitenbild::screen(self, n - EINHEITENBILD), // BIM-34
                n if n >= RAUMTYPBILD => raumtypbild::screen(self, n - RAUMTYPBILD), // BIM-35
                n if n >= ACHSENBILD => achsenbild::screen(self, n - ACHSENBILD), // BIM-33
                n if n >= ERDBAUBILD => erdbaubild::screen(self, n - ERDBAUBILD), // LAND-06, LAND-07
                n if n >= GRUNDSTUECKBILD => grundstueckbild::screen(self, n - GRUNDSTUECKBILD), // LAND-03, LAND-04
                n if n >= MEHRFAMILIENBILD => mehrfamilienbild::screen(self, n - MEHRFAMILIENBILD), // BIM-30
                n if n >= BUEROBILD => buerobild::screen(self, n - BUEROBILD), // BIM-29
                n if n >= HOTELBILD => hotelbild::screen(self, n - HOTELBILD), // BIM-28
                n if n >= UMBAUBILD => umbaubild::screen(self, n - UMBAUBILD), // BIM-31
                n if n >= REFERENZBILD => referenzbild::screen(self, n - REFERENZBILD), // BIM-20
                n if n >= FUSSBODENBILD => fussbodenbild::screen(self, n - FUSSBODENBILD), // HEI-03
                n if n >= SCHORNSTEINBILD => schornsteinbild::screen(self, n - SCHORNSTEINBILD), // BIM-37
                n if n >= KELLERBILD => kellerbild::screen(self, n - KELLERBILD), // BIM-37
                n if n >= ERSCHLIESSUNGSBILD => erschliessungsbild::screen(self, n - ERSCHLIESSUNGSBILD), // BIM-16
                n if n >= FLACHDACHBILD => flachdachbild::screen(self, n - FLACHDACHBILD), // BIM-25
                n if n >= DACHSICHERHEITBILD => dachsicherheitbild::screen(self, n - DACHSICHERHEITBILD), // BIM-26
                n if n >= DACHEINBAUBILD => dacheinbaubild::screen(self, n - DACHEINBAUBILD), // BIM-24
                n if n >= SOLARBILD => solarbild::screen(self, n - SOLARBILD), // BIM-22
                n if n >= GELAENDEBILD => gelaendebild::screen(self, n - GELAENDEBILD), // LAND-02
                n if n >= GRUENDACHBILD => gruendachbild::screen(self, n - GRUENDACHBILD), // BIM-23
                n if n >= DACHBILD => dachbild::screen(self, n - DACHBILD),
                n if n >= TECHNIKBILD => technikbild::screen(self, n - TECHNIKBILD),
                n if n >= FACHBILD => fachbild::screen(self, c, n - FACHBILD),
                // DET-01: schließt an die Bedienbilder an.
                n if n >= bedienbild::START + bedienbild::NAMEN.len() => crate::detailauftrag::probe::screen(
                    self,
                    n - bedienbild::START - bedienbild::NAMEN.len(),
                ),
                bedienbild::START.. => bedienbild::screen(self, c, r.index),
                _ => (),
            }
            self.notice = None;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn probe_laeuft_ohne_ki_und_ohne_konten() {
        let c = Context::default();
        let mut p = Plan::new(&c);
        startzustand(&mut p);
        assert!(p.entry.open && p.konto.manual());
        for name in ["Einstieg", "Grundriss", "Zeichenfelder"] {
            assert!(!verdeckt(name, &p), "{name}");
        }
        // Auch ein geöffneter Kontodialog startet keinen Zugriff auf Konten.
        p.konto.show();
        assert!(p.konto.showing() && p.konto.ohne_zugriff());
        assert!(verdeckt("Grundriss", &p));
        assert!(!verdeckt("Konto", &p));
        p.konto.erststart_ansicht();
        assert!(p.konto.showing() && p.konto.ohne_zugriff());
        assert!(!verdeckt(ERSTSTART, &p));
        p.konto.ohne_ki();
        assert!(p.konto.manual() && !p.konto.showing());
    }
}
