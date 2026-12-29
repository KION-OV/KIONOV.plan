//! LIVE-02 · Überschlag für Decken und Wände, während gezeichnet wird.
//! LIVE-05 · Dazu Holzbalken, Sparren, Träger, Stützen und Durchstanzen.
//!
//! Jede Decke wird für sich mit dem FE-Kern gerechnet, von oben nach unten.
//! Die Auflagerkräfte laufen über Wände, Träger und Stützen auf die Decke
//! darunter. Die Bemessung kommt aus den vorhandenen Fachmodulen. Das
//! Ergebnis ist ein Überschlag aus Startannahmen und nie ein Nachweis. Ein
//! bestätigtes Tragwerk und gespeicherte Ergebnisse bleiben unberührt.
use crate::{
    fem::{self, Netz},
    holzbau::ueberschlag::Dauerlast,
    plan::{Bauteil, Plan},
};
use bewehrung::ueberschlag as beton;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
};

pub(crate) mod bauteile;
mod dachwind; // LIVE-06
mod holzlage;
mod raster;
pub(crate) mod stab;
pub mod standort; // LIVE-06
pub use bauteile::{Bauteilwert, Durchstanz, Durchstanzen, Stoff};
pub use dachwind::Windwert;
pub use holzlage::{Balkenlage, Dachlage, Grund, Holzlage, Sparren, Sparrenart, Stabwert};
pub(crate) use raster::innen;
use raster::{Aufgabe, Raster, P2};

pub use beton::{ANNAHME as BETON, NORM as BETONNORM};
pub const HOLZNORM: &str = crate::holzbau::ueberschlag::NORM;
/// Stahlbeton nach DIN EN 1991-1-1 Anhang A in kN/m³.
pub const WICHTE_BETON: f64 = 25.;
/// Teilsicherheitsbeiwerte nach DIN EN 1990/NA für ständig und veränderlich.
pub const GAMMA: P2 = [1.35, 1.5];
/// Zeichenbereich von PLAN für Stahlbetondecken in cm.
const DICKEN_CM: std::ops::RangeInclusive<u32> = 12..=35;
/// So weit neben der Achse in m gilt eine Stütze oder Wand noch als darunter.
pub(crate) const NAH: f64 = 0.35;
const DECKE: &str = "Decke";
const MERKEN: usize = 128;

/// Eingaben aus PLAN, die das Modell für das Tragwerk nicht enthält.
#[derive(Clone, Debug, Default)]
pub struct Vorgaben {
    /// Tragende Wände nach Kennung. Fehlende gelten als nicht tragend.
    pub tragend: BTreeSet<String>,
    /// Eigengewicht je Wand in kN/m² Wandfläche.
    pub wandgewicht: BTreeMap<String, f64>,
    /// Ständige Last aus Aufbau und Auflasten je Decke in kN/m².
    pub aufbau: BTreeMap<String, f64>,
    /// Nutzlastkategorie je Decke. Sie geht der Raumnutzung vor.
    pub kategorie: BTreeMap<String, String>,
    /// Balkenlage je Holzbalkendecke.
    pub balken: BTreeMap<String, Balkenlage>,
    pub daecher: Vec<Dachlage>,
    /// Schnee für geneigte Dächer als Wert auf flachem Dach in kN/m², aus dem
    /// Projekt oder als Startannahme.
    pub dachschnee: f64,
    /// LIVE-06 · Der Ort liegt so hoch, dass Schnee länger liegen bleibt.
    pub hoch: bool,
    /// LIVE-06 · Wind am Standort. Ohne Angabe bleibt er offen.
    pub wind: Option<standort::Windansatz>,
    /// Kategorie für Räume ohne zuordenbare Nutzung.
    pub ersatz: String,
    pub lasten: Projektlasten,
}

/// Belegte Lasten aus dem gesicherten Tragwerksstand.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Projektlasten {
    /// Schneelast auf flachem Dach in kN/m² mit Beleg.
    pub schnee: Option<(f64, String)>,
    /// LIVE-06 · Winddruck mit Beleg.
    pub wind: Option<(standort::Windansatz, String)>,
    /// Nutzung in Kleinschreibung mit Kategorie und Wert in kN/m².
    pub nutzung: BTreeMap<String, (String, f64)>,
}
/// Liest Schnee und Nutzlasten aus einem gesicherten Tragwerksstand.
pub fn projektlasten(daten: &[u8]) -> Result<Projektlasten, String> {
    let Some(e) = crate::app::sicherung::lastansatz(daten)? else {
        return Ok(Projektlasten::default());
    };
    let mut nutzung = BTreeMap::new();
    for n in &e.nutzungen {
        let wert = n
            .qk
            .or_else(|| crate::lastansatz::kategorielast(&n.code).ok().map(|k| k.1));
        // Regeln für ein einzelnes Geschoss gelten nicht für das Gebäude.
        if let Some(q) = wert.filter(|q| q.is_finite() && *q > 0. && n.geschoss.is_empty()) {
            nutzung.insert(n.nutzung.trim().to_lowercase(), (n.code.clone(), q));
        }
    }
    Ok(Projektlasten {
        schnee: e.klima.as_ref().and_then(|k| k.flachdachschnee()),
        wind: e.klima.as_ref().and_then(|k| k.staudruck()),
        nutzung,
    })
}
/// Katalogwert zu einer Kategorie aus DIN EN 1991-1-1/NA Tabelle 6.1DE.
pub fn kategorielast(code: &str) -> Option<f64> {
    crate::lastansatz::kategorielast(code).ok().map(|k| k.1)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Nachweis {
    Biegeschlankheit,
    Biegung,
    Querkraft,
}
/// Deckenbereich mit einer Spannweite.
#[derive(Clone, Debug, PartialEq)]
pub struct Feld {
    pub spannweite: f64,
    /// Einheitsvektor der Spannrichtung im Grundriss.
    pub richtung: P2,
    pub mitte: P2,
    pub breite: f64,
    /// Beiwert K für Einfeld, Durchlauffeld, Flachdecke oder Kragarm.
    pub k: f64,
    pub krag: bool,
    /// Auflager auf Stützen ohne Wand oder Träger.
    pub flach: bool,
    /// Kennungen der Wände und Träger an den Enden.
    pub lager: Vec<String>,
}
impl Feld {
    /// Dicke in m, die allein die Biegeschlankheit 35 · K verlangt.
    pub fn mindestdicke(&self) -> f64 {
        self.spannweite / (35. * self.k) + beton::RAND_MM / 1000.
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Bemessung {
    pub auslastung: f64,
    pub nachweis: Nachweis,
    pub schlankheit: f64,
    pub biegung: f64,
    pub querkraft: f64,
    /// Nummer des maßgebenden Feldes bei der Biegeschlankheit.
    pub feld: usize,
    /// Größtes Feldmoment entlang der beiden Rasterachsen in kNm/m.
    pub feldmoment: P2,
    /// Größtes Stützmoment entlang der beiden Rasterachsen in kNm/m.
    pub stuetzmoment: P2,
    /// Maßgebende Querkraft in kN/m.
    pub querkraft_kn: f64,
    /// Kleinste ausreichende Dicke in m, sofern bis 35 cm eine reicht.
    pub reicht: Option<f64>,
}
/// STR-09: Kraft einer Decke auf eine Wand, einen Träger oder eine Stütze.
#[derive(Clone, Debug, PartialEq)]
pub struct Lagerkraft {
    pub token: String,
    pub ort: P2,
    /// G und Q in kN.
    pub kraft: P2,
}
#[derive(Clone, Debug)]
pub struct Decke {
    pub token: String,
    /// Geschoss unter der Decke. Dort stehen die tragenden Wände.
    pub geschoss: usize,
    pub dach: bool,
    pub holz: bool,
    pub dicke: f64,
    pub flaeche: f64,
    /// Ständige Last und mittlere Nutzlast in kN/m², ohne Wände darüber.
    pub g: f64,
    pub q: f64,
    /// Größte Spannweite im Verhältnis zu K zuerst.
    pub felder: Vec<Feld>,
    /// Mitten der Deckenteile ohne ausreichendes Auflager.
    pub lose: Vec<P2>,
    /// Summe der Lasten und der Auflagerkräfte, G und Q in kN.
    pub last: P2,
    pub reaktion: P2,
    /// STR-09: Die Auflagerkräfte einzeln nach ihrer Stelle.
    pub kraefte: Vec<Lagerkraft>,
    /// `None` vor der Rechnung und bei Holzbalkendecken.
    pub bemessung: Option<Bemessung>,
    /// Balken und Wechsel einer Holzbalkendecke.
    pub holzlage: Option<Holzlage>,
    /// Stützen und freie Wandenden unter einer Stahlbetondecke.
    pub durchstanzen: Durchstanzen,
    /// Warum es keine Rechnung gibt.
    pub offen: Option<String>,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Wand {
    pub token: String,
    pub geschoss: usize,
    pub tragend: bool,
    pub laenge: f64,
    /// Last am Wandfuß in kN/m, G und Q ohne Teilsicherheit.
    pub fuss: P2,
    /// Länge ohne tragende Wand, Träger oder Stütze darunter in m.
    pub ohne_auflager: f64,
    /// Nicht tragende Wand, auf der sie stattdessen steht.
    pub auf_trennwand: Option<String>,
}
impl Wand {
    pub fn bemessungslast(&self) -> f64 {
        GAMMA[0] * self.fuss[0] + GAMMA[1] * self.fuss[1]
    }
}
#[derive(Clone, Debug, Default)]
pub struct Ergebnis {
    pub decken: Vec<Decke>,
    pub waende: Vec<Wand>,
    /// Sparrenlage je geneigtem Dach.
    pub daecher: Vec<Holzlage>,
    /// Träger und Stützen, Geschoss für Geschoss von oben nach unten.
    pub staebe: Vec<Bauteilwert>,
    /// Träger ohne zwei Auflager.
    pub traeger_offen: Vec<(String, usize)>,
    /// Räume, für die die Ersatzkategorie gilt: Geschoss, Titel, Nutzung.
    pub raeume_ersatz: Vec<(usize, String, String)>,
    pub schnee: bool,
    /// Zahl der Decken, deren Lösung aus einem früheren Lauf stammt.
    pub wiederverwendet: usize,
    /// STR-02 · Lasten geneigter Dächer auf Pfetten nach ihrer Stelle.
    pub dachkraefte: Vec<Lagerkraft>,
    /// STR-05 · Dauer der veränderlichen Last je Geschoss.
    pub(crate) dauer: BTreeMap<usize, Dauerlast>,
}

/// Lösung je Decke für drei Einheitsfälle: 1 kN/m² auf der ganzen Fläche,
/// ständige Lasten aus Wänden, veränderliche Lasten.
struct Loesung {
    raster: Raster,
    bereiche: Vec<raster::Bereich>,
    /// Mx, My, Mxy, Qx, Qy je Zelle und Fall, Zug unten positiv.
    schnitte: [Vec<[f64; 5]>; 3],
    /// Abstand je Zelle zur Auflagerachse und zu Stützen oder freien
    /// Wandenden in m.
    abstand: Vec<[f64; 2]>,
    /// Vertikale Kraft je Auflager und Fall in kN.
    lager: Vec<[f64; 3]>,
    /// Dieselben Kräfte nach ihrer Stelle im Grundriss.
    kraefte: Vec<Kraft>,
    summe: [f64; 3],
    bemessen: Mutex<BTreeMap<[u64; 2], Bemessung>>,
    durchstanzen: bauteile::Merker,
}
/// Auflagerkraft an einer Stelle in kN je Einheitsfall.
struct Kraft {
    /// Auflager, Linien zuerst, danach Stützen.
    nr: usize,
    ort: P2,
    kraft: [f64; 3],
    /// Anteil, der hier von oben unmittelbar auf dem Auflager steht.
    direkt: [f64; 3],
    /// Kein anderes Auflager teilt sich die Stelle.
    allein: bool,
}
/// Gelöste Decken früherer Läufe. Der Schlüssel enthält alle Eingaben.
#[derive(Default)]
pub struct Speicher(Mutex<BTreeMap<Vec<u64>, Arc<Loesung>>>);
impl Speicher {
    fn holen(&self, k: &[u64]) -> Option<Arc<Loesung>> {
        self.0.lock().ok()?.get(k).cloned()
    }
    fn legen(&self, k: Vec<u64>, l: &Arc<Loesung>) {
        if let Ok(mut m) = self.0.lock() {
            if m.len() >= MERKEN {
                m.clear();
            }
            m.insert(k, l.clone());
        }
    }
}

/// Stufe 1: Spannweiten und Auflager aus der Geometrie, ohne Rechnung.
pub fn erkennen(p: &Plan, v: &Vorgaben, stop: &AtomicBool) -> Result<Option<Ergebnis>, String> {
    laufen(p, v, None, stop)
}
/// Stufe 2: dieselbe Erkennung samt Überschlagsrechnung. `Ok(None)` heißt
/// abgebrochen.
pub fn rechnen(
    p: &Plan,
    v: &Vorgaben,
    speicher: &Speicher,
    stop: &AtomicBool,
) -> Result<Option<Ergebnis>, String> {
    laufen(p, v, Some(speicher), stop)
}

fn laufen(
    p: &Plan,
    v: &Vorgaben,
    speicher: Option<&Speicher>,
    stop: &AtomicBool,
) -> Result<Option<Ergebnis>, String> {
    let mut e = Ergebnis {
        waende: waende(p, v),
        ..Default::default()
    };
    let n = p.geschosse.len();
    let mut stuetzlast: BTreeMap<String, P2> = BTreeMap::new();
    // Dächer zuerst, ihre Last steht auf den obersten Wänden und Pfetten.
    let mut traegerlast: BTreeMap<String, Vec<(P2, P2)>> = BTreeMap::new();
    daecher(p, v, speicher.is_some(), &mut e, &mut traegerlast);
    let pfetten: BTreeSet<String> = traegerlast.keys().cloned().collect();
    // Fehlt oben eine Decke in der Rechnung, fehlt ihre Last auch unten.
    let mut luecke = false;
    for i in (1..=n).rev() {
        if stop.load(Ordering::Relaxed) {
            return Ok(None);
        }
        let teil = if i == n {
            p.teile.iter().find(|t| t.art == "Dach")
        } else {
            p.teile.iter().find(|t| t.token == p.geschosse[i].platte)
        };
        let unten = i - 1;
        let alle_traeger = stab(p, "Träger", unten);
        let stuetzen = stab(p, "Stütze", unten);
        let tragend: Vec<usize> = (0..e.waende.len())
            .filter(|&w| e.waende[w].geschoss == unten && e.waende[w].tragend)
            .collect();
        // DIN EN 1990/NA Tabelle NA.A.1.1 und NTC 2018 Tab. 2.5.I.
        let mut dauer = if i == n {
            holzlage::schneedauer(v.hoch)
        } else {
            Dauerlast { kurz: false, psi2: 0. }
        };
        'decke: {
            let Some(teil) = teil else { break 'decke };
            // Pfetten tragen das Dach und nicht die Decke.
            let traeger: Vec<&Bauteil> = alle_traeger
                .iter()
                .copied()
                .filter(|t| !pfetten.contains(&t.token))
                .collect();
            let mut a = Aufgabe {
                umriss: teil.fach.kontur.iter().map(|q| [q[0], q[1]]).collect(),
                loecher: teil
                    .fach
                    .aussparungen
                    .iter()
                    .map(|r| r.iter().map(|q| [q[0], q[1]]).collect())
                    .collect(),
                lager: tragend
                    .iter()
                    .filter_map(|&w| achse(p, &e.waende[w].token))
                    .chain(traeger.iter().map(|t| linie(t)))
                    .collect(),
                stuetzen: stuetzen.iter().map(|t| [t.a.x, t.a.y]).collect(),
                balken: v.balken.get(&teil.token).map(|b| b.richtung),
                ..Default::default()
            };
            if i < n {
                dauer.psi2 = nutzlasten(p, v, i, &teil.token, &mut a, &mut e.raeume_ersatz);
                for w in e.waende.iter().filter(|w| w.geschoss == i) {
                    if let Some(l) = achse(p, &w.token) {
                        a.linien.push((l, w.fuss));
                    }
                }
                for s in stab(p, "Stütze", i) {
                    let f = stuetzlast.get(&s.token).copied().unwrap_or_default();
                    a.einzeln.push(([s.a.x, s.a.y], f));
                }
            } else if let Some((s, _)) = &v.lasten.schnee {
                a.nutzlast = *s;
                e.schnee = true;
            }
            let eigen = v
                .balken
                .get(&teil.token)
                .map_or(WICHTE_BETON * teil.dicke, |b| b.gewicht);
            let g = eigen + v.aufbau.get(&teil.token).copied().unwrap_or_default();
            let mut d = Decke {
                token: teil.token.clone(),
                geschoss: unten,
                dach: i == n,
                holz: a.balken.is_some(),
                dicke: teil.dicke,
                flaeche: 0.,
                g,
                q: a.nutzlast,
                felder: vec![],
                lose: vec![],
                last: [0.; 2],
                reaktion: [0.; 2],
                kraefte: vec![],
                bemessung: None,
                holzlage: None,
                durchstanzen: Durchstanzen::default(),
                offen: None,
            };
            let namen: Vec<String> = tragend
                .iter()
                .map(|&w| e.waende[w].token.clone())
                .chain(traeger.iter().map(|t| t.token.clone()))
                .collect();
            let schluessel = a.schluessel();
            let bekannt = speicher.and_then(|s| s.holen(&schluessel));
            e.wiederverwendet += usize::from(bekannt.is_some());
            let l = match bekannt {
                Some(l) => l,
                None => match loesen(&a, speicher.is_some(), stop) {
                    Ok(l) => {
                        let l = Arc::new(l);
                        if let Some(s) = speicher {
                            s.legen(schluessel, &l);
                        }
                        l
                    }
                    Err(_) if stop.load(Ordering::Relaxed) => return Ok(None),
                    Err(grund) => {
                        d.offen = Some(grund);
                        luecke = true;
                        e.decken.push(d);
                        break 'decke;
                    }
                },
            };
            let r = &l.raster;
            luecke |= !r.lose.is_empty();
            if let Some(b) = v.balken.get(&teil.token) {
                let auflast = g - eigen;
                d.holzlage = Some(holzlage::balkendecke(b, &a, &namen, auflast, dauer, speicher.is_some()));
            }
            d.flaeche = (0..r.zellen()).filter(|z| r.aktiv[*z]).map(|z| r.flaeche(z)).sum();
            d.lose = r.lose.clone();
            d.felder = l.bereiche.iter().map(|b| feld(b, r, &namen)).collect();
            if d.flaeche <= 0. {
                luecke = true;
                e.decken.push(d);
                break 'decke;
            }
            d.q = (0..r.zellen())
                .filter(|z| r.aktiv[*z])
                .map(|z| r.flaeche(z) * nutzlast_bei(&a, r.mitte(z)))
                .sum::<f64>()
                / d.flaeche;
            if speicher.is_some() {
                let kraft = |f: &[f64; 3]| [g * f[0] + f[1], f[2]];
                d.last = kraft(&l.summe);
                for (nr, f) in l.lager.iter().enumerate() {
                    let f = kraft(f);
                    d.reaktion = plus(d.reaktion, f);
                    if let Some(&w) = tragend.get(nr) {
                        auf_wand(&mut e.waende[w], f);
                    } else if let Some(s) = nr.checked_sub(namen.len()).and_then(|k| stuetzen.get(k)) {
                        let ziel = stuetzlast.entry(s.token.clone()).or_default();
                        *ziel = plus(*ziel, f);
                    }
                }
                let wer = |nr: usize| match nr.checked_sub(namen.len()) {
                    None => namen.get(nr).cloned(),
                    Some(k) => stuetzen.get(k).map(|s| s.token.clone()),
                };
                d.kraefte = l
                    .kraefte
                    .iter()
                    .filter_map(|k| {
                        Some(Lagerkraft { token: wer(k.nr)?, ort: k.ort, kraft: kraft(&k.kraft) })
                    })
                    .collect();
                for k in &l.kraefte {
                    if let Some(t) = k.nr.checked_sub(tragend.len()).and_then(|k| traeger.get(k)) {
                        let ziel = traegerlast.entry(t.token.clone()).or_default();
                        ziel.push((k.ort, kraft(&k.kraft)));
                    }
                }
                if a.balken.is_none() {
                    d.bemessung = match l.bemessen(teil.dicke, g - eigen) {
                        Ok(b) => Some(b),
                        Err(grund) => {
                            d.offen = Some(grund);
                            None
                        }
                    };
                    let waende: Vec<Option<&Bauteil>> = tragend
                        .iter()
                        .map(|&w| p.index(&e.waende[w].token).map(|i| &p.teile[i]))
                        .collect();
                    d.durchstanzen =
                        bauteile::durchstanzen(&l, &a, [teil.dicke, g - eigen], &waende, &stuetzen);
                }
            }
            e.decken.push(d);
        }

        e.dauer.insert(unten, dauer);
        // Träger geben ihre Last an Stützen und Wände ab.
        let mut fest: Vec<[P2; 2]> = stuetzen.iter().map(|s| linie(s)).collect();
        let mut wand_nr = vec![];
        for &w in &tragend {
            if let Some(l) = achse(p, &e.waende[w].token) {
                fest.push(l);
                wand_nr.push(w);
            }
        }
        let lasten = alle_traeger
            .iter()
            .map(|t| traegerlast.remove(&t.token).unwrap_or_default())
            .collect();
        let gerechnet = speicher.is_some();
        let (werte, kraefte) = bauteile::traeger(&alle_traeger, &fest, lasten, dauer, gerechnet, luecke);
        let lose = werte.iter().filter(|w| w.lose);
        e.traeger_offen.extend(lose.map(|w| (w.token.clone(), unten)));
        e.staebe.extend(werte);
        if !gerechnet {
            continue;
        }
        for (nr, f) in kraefte {
            if let Some(s) = stuetzen.get(nr) {
                let ziel = stuetzlast.entry(s.token.clone()).or_default();
                *ziel = plus(*ziel, f);
            } else {
                auf_wand(&mut e.waende[wand_nr[nr - stuetzen.len()]], f);
            }
        }
        for s in &stuetzen {
            let ziel = stuetzlast.entry(s.token.clone()).or_default();
            *ziel = plus(*ziel, [bauteile::eigengewicht(s, bauteile::hoehe(s)), 0.]);
            e.staebe.push(bauteile::stuetze(s, *ziel, luecke));
        }
    }
    e.decken.reverse();
    auflager(p, &mut e.waende);
    Ok(Some(e))
}

/// Trägt alle Sparrenlagen ab. Ein Kniestock reicht nicht bis zur Decke und
/// trägt das Dach trotzdem.
fn daecher(
    p: &Plan,
    v: &Vorgaben,
    rechnen: bool,
    e: &mut Ergebnis,
    traegerlast: &mut BTreeMap<String, Vec<(P2, P2)>>,
) {
    for d in &v.daecher {
        let Some(ffb) = p.geschosse.get(d.ebene).map(|g| g.ffb) else {
            continue;
        };
        let (mut fest, mut wand) = (vec![], vec![]);
        for (nr, w) in e.waende.iter().enumerate() {
            let (Some(i), Some(g)) = (p.index(&w.token), p.geschosse.get(w.geschoss)) else {
                continue;
            };
            if !v.tragend.contains(&w.token) {
                continue;
            }
            let t = &p.teile[i];
            let kopf = t.fach.bim.as_ref().and_then(|b| b["head"]["roof"].as_str());
            fest.push(holzlage::Fest {
                linie: linie(t),
                oben: g.ffb + t.hoehe,
                anschluss: kopf.is_some_and(|k| d.flaechen.iter().any(|f| f == k)),
                token: t.token.clone(),
            });
            wand.push(nr);
        }
        for t in p.teile.iter().filter(|t| t.art == "Träger") {
            let Some(l) = t.fach.linie else { continue };
            fest.push(holzlage::Fest {
                linie: linie(t),
                oben: (l[0][2] + l[1][2] + t.hoehe) / 2.,
                anschluss: false,
                token: t.token.clone(),
            });
        }
        let klima = holzlage::Dachklima {
            schnee: v.dachschnee,
            hoch: v.hoch,
            wind: v.wind.as_ref(),
        };
        let (lage, kraefte) = holzlage::dachstuhl(d, ffb, &fest, klima, rechnen);
        for (nr, ort, f) in kraefte {
            if let Some(&w) = wand.get(nr) {
                auf_wand(&mut e.waende[w], f);
            } else {
                let ziel = traegerlast.entry(fest[nr].token.clone()).or_default();
                ziel.push((ort, f));
                e.dachkraefte.push(Lagerkraft { token: fest[nr].token.clone(), ort, kraft: f });
            }
        }
        e.daecher.push(lage);
    }
}

fn plus(a: P2, b: P2) -> P2 {
    [a[0] + b[0], a[1] + b[1]]
}
fn auf_wand(w: &mut Wand, kraft: P2) {
    if w.laenge > 0. {
        w.fuss = plus(w.fuss, kraft.map(|x| x / w.laenge));
    }
}
fn stab<'a>(p: &'a Plan, art: &str, geschoss: usize) -> Vec<&'a Bauteil> {
    p.teile
        .iter()
        .filter(|t| t.art == art && t.geschoss == geschoss)
        .collect()
}
pub(crate) fn linie(t: &Bauteil) -> [P2; 2] {
    [[t.a.x, t.a.y], [t.b.x, t.b.y]]
}
fn achse(p: &Plan, token: &str) -> Option<[P2; 2]> {
    p.index(token).map(|i| linie(&p.teile[i]))
}
pub(crate) fn abstand(p: P2, s: &[P2; 2]) -> f64 {
    let d = [s[1][0] - s[0][0], s[1][1] - s[0][1]];
    let l = d[0] * d[0] + d[1] * d[1];
    let t = if l > 0. {
        (((p[0] - s[0][0]) * d[0] + (p[1] - s[0][1]) * d[1]) / l).clamp(0., 1.)
    } else {
        0.
    };
    (p[0] - s[0][0] - t * d[0]).hypot(p[1] - s[0][1] - t * d[1])
}

/// Wände mit ihrem Eigengewicht. Brüstungen reichen nicht bis zur Decke und
/// tragen sie deshalb nicht.
fn waende(p: &Plan, v: &Vorgaben) -> Vec<Wand> {
    p.teile
        .iter()
        .filter(|t| t.art == "Wand" && t.laenge() > 0.05)
        .map(|t| {
            let licht = p.geschosse.get(t.geschoss).map_or(t.hoehe, |g| g.licht);
            Wand {
                token: t.token.clone(),
                geschoss: t.geschoss,
                tragend: v.tragend.contains(&t.token) && t.hoehe >= 0.8 * licht,
                laenge: t.laenge(),
                fuss: [
                    v.wandgewicht.get(&t.token).copied().unwrap_or_default() * t.hoehe,
                    0.,
                ],
                ohne_auflager: 0.,
                auf_trennwand: None,
            }
        })
        .collect()
}

/// Sucht tragende Wände, unter denen im Geschoss darunter nichts trägt.
fn auflager(p: &Plan, waende: &mut [Wand]) {
    let alle = waende.to_vec();
    for w in waende.iter_mut().filter(|w| w.tragend && w.geschoss > 0) {
        let Some(i) = p.index(&w.token) else { continue };
        let (oben, dicke) = (linie(&p.teile[i]), p.teile[i].dicke);
        let darunter: Vec<_> = alle
            .iter()
            .filter(|u| u.geschoss + 1 == w.geschoss)
            .filter_map(|u| p.index(&u.token).map(|i| (u, &p.teile[i])))
            .collect();
        let staebe: Vec<_> = ["Träger", "Stütze"]
            .into_iter()
            .flat_map(|a| stab(p, a, w.geschoss - 1))
            .collect();
        let n = (w.laenge / 0.1).ceil().clamp(1., 2000.) as usize;
        let mut frei = 0;
        for k in 0..n {
            let t = (k as f64 + 0.5) / n as f64;
            let q = [
                oben[0][0] + t * (oben[1][0] - oben[0][0]),
                oben[0][1] + t * (oben[1][1] - oben[0][1]),
            ];
            let unter = |b: &Bauteil, tol: f64| abstand(q, &linie(b)) <= tol;
            let tol = |b: &Bauteil| (b.dicke + dicke) / 2. + 0.02;
            if darunter.iter().any(|(u, b)| u.tragend && unter(b, tol(b)))
                || staebe.iter().any(|b| unter(b, NAH))
            {
                continue;
            }
            frei += 1;
            if w.auf_trennwand.is_none() {
                w.auf_trennwand = darunter
                    .iter()
                    .find(|(u, b)| !u.tragend && parallel(&oben, &linie(b)) && unter(b, tol(b)))
                    .map(|(u, _)| u.token.clone());
            }
        }
        w.ohne_auflager = w.laenge * frei as f64 / n as f64;
    }
}
fn parallel(a: &[P2; 2], b: &[P2; 2]) -> bool {
    let d = |s: &[P2; 2]| [s[1][0] - s[0][0], s[1][1] - s[0][1]];
    let (u, v) = (d(a), d(b));
    (u[0] * v[1] - u[1] * v[0]).abs() <= 0.1 * u[0].hypot(u[1]) * v[0].hypot(v[1])
}

fn nutzlasten(
    p: &Plan,
    v: &Vorgaben,
    geschoss: usize,
    token: &str,
    a: &mut Aufgabe,
    ersatz: &mut Vec<(usize, String, String)>,
) -> f64 {
    a.nutzlast = kategorielast(&v.ersatz).unwrap_or_default();
    let projekt = v.kategorie.get(token);
    if let Some((k, q)) = projekt.and_then(|k| Some((k, kategorielast(k)?))) {
        a.nutzlast = q;
        return psi2(k);
    }
    let mut groesstes = psi2(&v.ersatz);
    for r in p.raeume.iter().filter(|r| r.geschoss == geschoss) {
        let name = r.nutzung.trim();
        let q = v
            .lasten
            .nutzung
            .get(&name.to_lowercase())
            .map(|n| (n.0.as_str(), n.1))
            .or_else(|| crate::lastansatz::raumlast(name).ok());
        match q {
            Some((code, q)) => {
                groesstes = groesstes.max(psi2(code));
                a.raeume.push((r.punkte.clone(), q));
            }
            None => ersatz.push((geschoss, r.titel(), name.into())),
        }
    }
    groesstes
}
/// Quasi-ständiger Anteil der Nutzlast nach DIN EN 1990/NA Tabelle NA.A.1.1.
/// Ohne eindeutige Kategorie gilt der Wert für Versammlungsräume.
fn psi2(code: &str) -> f64 {
    match code.trim().chars().next() {
        Some('A' | 'B') => 0.3,
        Some('E') => 0.8,
        _ => 0.6,
    }
}
fn nutzlast_bei(a: &Aufgabe, p: P2) -> f64 {
    a.raeume
        .iter()
        .find(|(r, _)| innen(r, p))
        .map_or(a.nutzlast, |r| r.1)
}

fn feld(b: &raster::Bereich, r: &Raster, namen: &[String]) -> Feld {
    let achse = if b.achse == 0 { [1., 0.] } else { [0., 1.] };
    let f: f64 = b.zellen.iter().map(|&z| r.flaeche(z)).sum();
    let mitte = b.zellen.iter().fold([0.; 2], |s, &z| {
        plus(s, r.mitte(z).map(|x| x * r.flaeche(z) / f))
    });
    Feld {
        spannweite: b.laenge,
        richtung: raster::drehen(achse, -r.winkel),
        mitte,
        breite: b.breite,
        k: b.k,
        krag: b.krag,
        flach: b.flach,
        lager: b.lager.iter().filter_map(|&i| namen.get(i).cloned()).collect(),
    }
}

/// Halbe Dicke der dünnsten tragenden Wand in m, von der Achse zum Rand.
const RANDABSTAND: f64 = 0.04;

fn loesen(a: &Aufgabe, rechnen: bool, stop: &AtomicBool) -> Result<Loesung, String> {
    let r = Raster::neu(a)?;
    let mut l = Loesung {
        bereiche: r.bereiche(a),
        raster: r,
        schnitte: Default::default(),
        abstand: vec![],
        lager: vec![[0.; 3]; a.lager.len() + a.stuetzen.len()],
        kraefte: vec![],
        summe: [0.; 3],
        bemessen: Default::default(),
        durchstanzen: Default::default(),
    };
    if !rechnen || !l.raster.aktiv.contains(&true) {
        return Ok(l);
    }
    l.abstand = (0..l.raster.zellen()).map(|z| zum_auflager(a, l.raster.mitte(z))).collect();
    let r = &l.raster;
    // Knotenlasten nach unten, je Fall.
    let mut last: BTreeMap<usize, [f64; 3]> = BTreeMap::new();
    let mut zellen = vec![[0.; 3]; r.zellen()];
    let mut dazu = |k: usize, f: [f64; 3]| {
        let z = last.entry(k).or_default();
        (0..3).for_each(|i| z[i] += f[i]);
    };
    for z in (0..r.zellen()).filter(|z| r.aktiv[*z]) {
        let f = r.flaeche(z);
        zellen[z] = [f, 0., f * nutzlast_bei(a, r.mitte(z))];
        for k in r.ecken(z) {
            dazu(k, zellen[z].map(|x| x / 4.));
        }
    }
    let linien = a
        .linien
        .iter()
        .flat_map(|(s, w)| r.linienlast(s, *w))
        .chain(a.einzeln.iter().filter_map(|(p, f)| Some((r.einzellast(*p)?, *f))));
    let mut direkt: BTreeMap<usize, [f64; 3]> = BTreeMap::new();
    for (k, [g, q]) in linien {
        // Lasten neben der verbliebenen Decke haben hier kein Auflager.
        if r.zelle_an(k).is_some() {
            dazu(k, [0., g, q]);
            let d = direkt.entry(k).or_default();
            d[1] += g;
            d[2] += q;
        }
    }
    for f in last.values() {
        (0..3).for_each(|i| l.summe[i] += f[i]);
    }
    if a.balken.is_some() {
        for (nr, ort, kraft) in r.hebel(a, &zellen) {
            (0..3).for_each(|i| l.lager[nr][i] += kraft[i]);
            l.kraefte.push(Kraft {
                nr,
                ort,
                kraft,
                direkt: [0.; 3],
                allein: true,
            });
        }
        return Ok(l);
    }

    let mut m = Netz::default();
    let mut nummer: BTreeMap<usize, usize> = BTreeMap::new();
    let mut zelle = vec![];
    for z in (0..r.zellen()).filter(|z| r.aktiv[*z]) {
        let q = r.ecken(z).map(|k| {
            let [x, y] = r.knoten(k);
            *nummer.entry(k).or_insert_with(|| m.knoten([x, y, 0.]))
        });
        // Momente einer gleichmäßig dicken Platte hängen nicht von der Dicke ab.
        m.schalen.push((q.to_vec(), 0.2, DECKE.into()));
        zelle.push(z);
    }
    m.material.insert(DECKE.into(), [31e6, 0.2]);
    m.faelle = ["Einheit", "Wände", "Nutzlast"].map(String::from).to_vec();
    m.basisanzahl = 3;
    for (&k, &nr) in &nummer {
        let haelt = r.gestuetzt.contains_key(&k);
        // In der Ebene und um die Hochachse hält die Scheibe das Gebäude.
        m.fix.insert(nr, [true, true, haelt, false, false, true]);
        if haelt {
            m.lager.insert(nr);
        }
        for (fall, f) in last.get(&k).copied().unwrap_or_default().into_iter().enumerate() {
            if f != 0. {
                m.lasten.push((nr, 2, -f, fall));
            }
        }
    }
    let lauf = fem::mit_abbruch(&m, false, stop)
        .map_err(|e| format!("Diese Decke ließ sich nicht überschlagen. {e}"))?;
    let knoten: BTreeMap<usize, usize> = nummer.iter().map(|(&k, &nr)| (nr, k)).collect();
    let mut schnitte: [Vec<[f64; 5]>; 3] = Default::default();
    let mut kraefte: BTreeMap<(usize, usize), [f64; 3]> = BTreeMap::new();
    for (fall, e) in lauf.faelle.iter().enumerate() {
        let mut roh = vec![[0.; 5]; r.zellen()];
        for (&z, w) in zelle.iter().zip(&e.mitte) {
            // Im Kern ist Zug an der Oberseite positiv, hier an der Unterseite.
            roh[z] = [-w[3], -w[4], -w[5], w[6], w[7]];
        }
        schnitte[fall] = mitteln(r, &roh);
        for (nr, f) in m.lager.iter().zip(&e.lager) {
            let Some((&k, wer)) = knoten.get(nr).and_then(|k| Some((k, r.gestuetzt.get(k)?))) else {
                continue;
            };
            for &w in wer {
                let teil = f[2] / wer.len() as f64;
                l.lager[w][fall] += teil;
                kraefte.entry((w, k)).or_default()[fall] += teil;
            }
        }
    }
    l.kraefte = kraefte
        .into_iter()
        .map(|((nr, k), kraft)| {
            let wer = r.gestuetzt[&k].len();
            let oben = direkt.get(&k).copied().unwrap_or_default();
            Kraft {
                nr,
                ort: raster::drehen(r.knoten(k), -r.winkel),
                kraft,
                direkt: oben.map(|x| x / wer as f64),
                allein: wer == 1,
            }
        })
        .collect();
    l.schnitte = schnitte;
    Ok(l)
}

/// Abstand zur nächsten Auflagerachse und zur nächsten Stütze oder zum
/// nächsten Wandende, an dem keine weitere Wand anschließt.
fn zum_auflager(a: &Aufgabe, p: P2) -> [f64; 2] {
    let linie = a.lager.iter().map(|s| abstand(p, s)).fold(f64::INFINITY, f64::min);
    let frei = |i: usize, e: P2| !a.lager.iter().enumerate().any(|(j, s)| i != j && abstand(e, s) < 0.3);
    let enden = a.lager.iter().enumerate().flat_map(|(i, s)| s.iter().filter(move |e| frei(i, **e)));
    let punkt = enden
        .chain(&a.stuetzen)
        .map(|e| (e[0] - p[0]).hypot(e[1] - p[1]))
        .fold(f64::INFINITY, f64::min);
    [linie, punkt]
}

/// Mittelt quer zur Tragrichtung über drei Zellen, damit einzelne Spitzen an
/// Wandenden nicht allein entscheiden. Entlang der Tragrichtung bleibt jeder
/// Wert stehen, sonst höben sich Kräfte beiderseits eines Auflagers auf.
fn mitteln(r: &Raster, roh: &[[f64; 5]]) -> Vec<[f64; 5]> {
    (0..r.zellen())
        .map(|z| {
            if !r.aktiv[z] {
                return [0.; 5];
            }
            let (i, j) = r.feld(z);
            let mut aus = roh[z];
            for (achse, werte) in [(1, [0, 3]), (0, [1, 4])] {
                let (mut summe, mut breite) = ([0.; 2], 0.);
                for d in [-1_isize, 0, 1] {
                    let (a, b) = if achse == 1 {
                        (Some(i), j.checked_add_signed(d))
                    } else {
                        (i.checked_add_signed(d), Some(j))
                    };
                    let (Some(a), Some(b)) = (a, b) else { continue };
                    if a >= r.x.len() - 1 || b >= r.y.len() - 1 {
                        continue;
                    }
                    let n = r.zelle(a, b);
                    if r.aktiv[n] {
                        let l = r.masse(n)[achse];
                        breite += l;
                        (0..2).for_each(|k| summe[k] += l * roh[n][werte[k]]);
                    }
                }
                (0..2).for_each(|k| aus[werte[k]] = summe[k] / breite);
            }
            aus
        })
        .collect()
}

impl Loesung {
    fn bemessen(&self, dicke: f64, auflast: f64) -> Result<Bemessung, String> {
        let key = [dicke.to_bits(), auflast.to_bits()];
        if let Some(b) = self.bemessen.lock().ok().and_then(|m| m.get(&key).cloned()) {
            return Ok(b);
        }
        let mut b = self.pruefen(dicke, auflast)?;
        b.reicht = DICKEN_CM.map(|cm| f64::from(cm) / 100.).find(|&h| {
            // Der Höchstwert 35 · K scheidet zu dünne Decken ohne Rechnung aus.
            self.bereiche
                .iter()
                .all(|f| f.laenge <= 35. * f.k * (h - beton::RAND_MM / 1000.) + 1e-9)
                && self
                    .pruefen(h, auflast)
                    .is_ok_and(|b| b.auslastung <= 1.)
        });
        if let Ok(mut m) = self.bemessen.lock() {
            m.insert(key, b.clone());
        }
        Ok(b)
    }

    fn pruefen(&self, h: f64, auflast: f64) -> Result<Bemessung, String> {
        let r = &self.raster;
        let g = WICHTE_BETON * h + auflast;
        let satz = |z: usize| -> [f64; 8] {
            let s = |i: usize| {
                GAMMA[0] * (g * self.schnitte[0][z][i] + self.schnitte[1][z][i])
                    + GAMMA[1] * self.schnitte[2][z][i]
            };
            [0., 0., 0., s(0), s(1), s(2), s(3), s(4)]
        };
        let aktiv: Vec<(usize, [f64; 8])> = (0..r.zellen())
            .filter(|z| r.aktiv[*z])
            .map(|z| (z, satz(z)))
            .collect();
        // Maßgebende Zellen: je Richtung Feld und Stütze, dazu die Querkraft.
        let mass = |s: &[f64; 8], i: usize| match i {
            0 | 1 => s[3 + i] + s[5].abs(),
            2 | 3 => -s[1 + i] + s[5].abs(),
            _ => s[6].hypot(s[7]),
        };
        let groesste = |liste: &mut dyn Iterator<Item = &(usize, [f64; 8])>, i: usize| {
            liste
                .max_by(|a, b| mass(&a.1, i).total_cmp(&mass(&b.1, i)))
                .map(|s| s.1)
        };
        let mut saetze = vec![];
        for i in 0..4 {
            saetze.extend(groesste(&mut aktiv.iter(), i));
        }
        // DIN EN 1992-1-1, 6.2.1 (8): Querkraft im Abstand d vom Auflagerrand.
        // Um Stützen und freie Wandenden gilt bis 2 d das Durchstanzen, siehe
        // `bauteile::durchstanzen`.
        let d = h - beton::RAND_MM / 1000.;
        let frei = |z: usize| self.abstand[z][0] >= d + RANDABSTAND && self.abstand[z][1] >= 2. * d + RANDABSTAND;
        let quer = groesste(&mut aktiv.iter().filter(|s| frei(s.0)), 4);
        // Die Biegung läuft ohne Querkraft mit, sonst zählte die Spitze doch.
        for s in &mut saetze {
            (s[6], s[7]) = (0., 0.);
        }
        saetze.extend(quer);
        let wo: BTreeMap<usize, usize> = aktiv.iter().enumerate().map(|(i, s)| (s.0, i)).collect();
        let mut je_feld = vec![];
        for b in &self.bereiche {
            let lage = b.achse + if b.krag { 2 } else { 0 };
            let mut zellen = b.zellen.iter().filter_map(|z| wo.get(z).map(|&i| &aktiv[i]));
            je_feld.push(groesste(&mut zellen, lage).map(|mut s| {
                (s[6], s[7]) = (0., 0.);
                saetze.push(s);
                (saetze.len() - 1, lage)
            }));
        }
        if saetze.is_empty() {
            return Err("Für diese Decke gibt es keine Schnittgrößen.".into());
        }
        let aussen_y = self.bereiche.first().is_some_and(|b| b.achse == 1);
        let e = beton::decke(h * 1000., aussen_y, &saetze)?;
        let d = h * 1000. - beton::RAND_MM;
        let (mut schlankheit, mut feld) = (0., 0);
        for (i, (b, s)) in self.bereiche.iter().zip(&je_feld).enumerate() {
            let stahl = s.and_then(|(n, lage)| e.stahl[n].map(|a| a[lage]));
            let wert = b.laenge * 1000. / d / beton::grenzschlankheit(b.k, stahl.unwrap_or(0.), d);
            if wert > schlankheit {
                (schlankheit, feld) = (wert, i);
            }
        }
        // Ohne Gleichgewicht reicht der Querschnitt sicher nicht.
        let biegung = if e.stahl.iter().any(Option::is_none) {
            e.biegung.max(9.99)
        } else {
            e.biegung
        };
        let (auslastung, nachweis) = [
            (schlankheit, Nachweis::Biegeschlankheit),
            (biegung, Nachweis::Biegung),
            (e.querkraft, Nachweis::Querkraft),
        ]
        .into_iter()
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .unwrap_or((0., Nachweis::Biegung));
        let spitze = |f: &dyn Fn(&[f64; 8]) -> f64| aktiv.iter().map(|s| f(&s.1)).fold(0., f64::max);
        Ok(Bemessung {
            auslastung,
            nachweis,
            schlankheit,
            biegung,
            querkraft: e.querkraft,
            feld,
            feldmoment: [spitze(&|s| s[3]), spitze(&|s| s[4])],
            stuetzmoment: [spitze(&|s| -s[3]), spitze(&|s| -s[4])],
            querkraft_kn: quer.map_or(0., |s| s[6].hypot(s[7])),
            reicht: None,
        })
    }
}

#[cfg(test)]
mod tests;
