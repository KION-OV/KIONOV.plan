//! LIVE-05 · Träger, Stützen und Durchstanzen im Überschlag.
//!
//! Hier entstehen Lasten und Auflager. Bemessen wird in den Fachmodulen für
//! Stahlbeton, Holz und Stahl.
use super::{
    abstand,
    holzlage::{groesster, Grund},
    linie,
    raster::Aufgabe,
    stab::{abtragen, kreuzung, lot, Glied, Stab, Ziel},
    Kraft, Loesung, DICKEN_CM, GAMMA, NAH, P2, WICHTE_BETON,
};
use crate::{
    betontraeger::ueberschlag as betonbalken,
    druckglied::ueberschlag as betonstuetze,
    holzbau::ueberschlag::{self as holz, Dauerlast, Holz},
    plan::Bauteil,
    stahlbau::ueberschlag as stahl,
};
use bewehrung::durchstanzueberschlag as kern;
use std::{collections::BTreeMap, sync::Mutex};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stoff {
    Beton,
    Holz,
    Stahl,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Bauteilwert {
    pub token: String,
    pub titel: String,
    pub geschoss: usize,
    pub stuetze: bool,
    pub stoff: Option<Stoff>,
    /// Breite und Höhe in m.
    pub masse: P2,
    /// Größte Spannweite des Trägers oder Höhe der Stütze in m.
    pub laenge: f64,
    /// Bemessungslast in kN.
    pub last: f64,
    pub auslastung: Option<f64>,
    pub grund: Grund,
    /// Kleinste ausreichende Höhe des Trägers oder Seite der Stütze in m.
    pub reicht: Option<f64>,
    /// Träger ohne zwei Auflager.
    pub lose: bool,
    pub offen: Option<String>,
}

pub(crate) const LAST_FEHLT: &str = "Die Last einer Decke darüber fehlt, weil sie nicht vollständig gerechnet ist.";
const STOFF_FEHLT: &str = "Für diesen Baustoff gibt es keinen Überschlag.";
/// Seite des Quadrats, das eine runde Stütze ersetzt. Etwas kleiner als das
/// flächengleiche Quadrat mit 0,886.
pub(crate) const RUND: f64 = 0.876;

pub(crate) fn stoff(t: &Bauteil) -> Option<Stoff> {
    match t.fach.material.as_deref()? {
        "B" => Some(Stoff::Beton),
        "T" => Some(Stoff::Holz),
        "ST" => Some(Stoff::Stahl),
        _ => None,
    }
}
pub(crate) fn rund(t: &Bauteil) -> bool {
    t.fach.querschnitt.as_ref().is_some_and(|q| q.name.starts_with("Rund"))
}
pub(crate) fn profil(t: &Bauteil) -> Result<crate::stahlbau::Profil, String> {
    let q = t.fach.querschnitt.as_ref().and_then(|q| q.stahlprofil());
    q.ok_or_else(|| "Stahl wird nur mit einem Walzprofil überschlagen.".into())
}
/// Höhe einer Stütze in m.
pub(crate) fn hoehe(t: &Bauteil) -> f64 {
    t.fach.linie.map_or(t.hoehe, |l| (l[1][2] - l[0][2]).abs())
}
/// Eigengewicht in kN über die Länge in m.
pub(crate) fn eigengewicht(t: &Bauteil, laenge: f64) -> f64 {
    let form = if rund(t) { std::f64::consts::FRAC_PI_4 } else { 1. };
    let flaeche = form * t.dicke * t.hoehe;
    let je_meter = match stoff(t) {
        Some(Stoff::Beton) => WICHTE_BETON * flaeche,
        Some(Stoff::Holz) => holz::WICHTE * flaeche,
        Some(Stoff::Stahl) => profil(t)
            .and_then(|p| stahl::gewicht(&p, [t.dicke, t.hoehe]))
            .unwrap_or(78.5 * flaeche),
        None => 0.,
    };
    laenge * je_meter
}
pub(crate) fn grundwert(t: &Bauteil, stuetze: bool) -> Bauteilwert {
    Bauteilwert {
        token: t.token.clone(),
        titel: t.titel(),
        geschoss: t.geschoss,
        stuetze,
        stoff: stoff(t),
        masse: [t.dicke, t.hoehe],
        laenge: 0.,
        last: 0.,
        auslastung: None,
        grund: if stuetze { Grund::Druck } else { Grund::Biegung },
        reicht: None,
        lose: false,
        offen: None,
    }
}

/// Stütze unter mittiger Last am Fuß.
pub(super) fn stuetze(t: &Bauteil, n: P2, fehlt: bool) -> Bauteilwert {
    stuetze_mit_biegung(t, n, [0.; 2], fehlt)
}
/// Darunter in kNm gilt eine Stütze als mittig belastet.
const OHNE_BIEGUNG: f64 = 0.5;
const BIEGUNG_OFFEN: &str = "Biegung in Stützen aus Holz und Stahl prüft der Überschlag nicht.";
/// STR-05 · Wie [`stuetze`], dazu die Bemessungsmomente um die lokalen Achsen
/// y und z in kNm aus dem Stabmodell.
pub(crate) fn stuetze_mit_biegung(t: &Bauteil, n: P2, m: P2, fehlt: bool) -> Bauteilwert {
    let mut w = grundwert(t, true);
    let (l, stoff) = (hoehe(t), w.stoff);
    let nd = GAMMA[0] * n[0] + GAMMA[1] * n[1];
    (w.laenge, w.last) = (l, nd);
    if fehlt {
        w.offen = Some(LAST_FEHLT.into());
        return w;
    }
    let kante = if rund(t) { RUND } else { 1. };
    let biegung = m.iter().any(|m| m.abs() > OHNE_BIEGUNG);
    let eta = |mehr: f64| -> Result<f64, String> {
        let [b, h] = [(t.dicke + mehr) * kante, (t.hoehe + mehr) * kante];
        match stoff {
            Some(Stoff::Beton) => {
                let flaeche = b * h - t.dicke * t.hoehe * kante * kante;
                let schwerer = GAMMA[0] * WICHTE_BETON * l * flaeche;
                let mittig = (nd + schwerer) / betonstuetze::tragkraft(b, h, l)?;
                if !biegung || mittig >= 1. {
                    return Ok(mittig);
                }
                Ok(mittig.max(betonstuetze::mit_biegung([b, h], l, nd + schwerer, m)?))
            }
            Some(_) if biegung => Err(BIEGUNG_OFFEN.into()),
            Some(Stoff::Holz) => holz::druckstab(&Holz { b, h, bsh: true }, l, n),
            Some(Stoff::Stahl) => stahl::druckstab(&profil(t)?, [t.dicke, t.hoehe], l, n),
            None => Err(STOFF_FEHLT.into()),
        }
    };
    match eta(0.) {
        Ok(a) => {
            w.auslastung = Some(a);
            let schritt = match stoff {
                Some(Stoff::Beton) => 0.05,
                Some(Stoff::Holz) => 0.02,
                _ => return w,
            };
            if a > 1. {
                let klein = t.dicke.min(t.hoehe);
                w.reicht = (1..=20)
                    .map(|k| schritt * f64::from(k))
                    .take_while(|m| klein + m <= 0.80 + 1e-9)
                    .find(|m| eta(*m).is_ok_and(|a| a <= 1.))
                    .map(|m| klein + m);
            }
        }
        Err(grund) => w.offen = Some(grund),
    }
    w
}

fn feldwert(t: &Bauteil, h: f64, feld: &Stab, dauer: Dauerlast) -> Result<(f64, Grund), String> {
    match stoff(t) {
        Some(Stoff::Beton) => {
            let w = betonbalken::balken(t.dicke, h, feld)?;
            Ok([
                (w.biegung, Grund::Biegung),
                (w.querkraft, Grund::Querkraft),
                (w.schlankheit, Grund::Durchbiegung),
            ]
            .into_iter()
            .max_by(|a, b| a.0.total_cmp(&b.0))
            .unwrap_or((0., Grund::Biegung)))
        }
        Some(Stoff::Holz) => {
            let q = Holz { b: t.dicke, h, bsh: true };
            holz::biegestab(&q, feld, dauer).map(|w| groesster(&w))
        }
        Some(Stoff::Stahl) => {
            let w = stahl::traeger(&profil(t)?, [t.dicke, h], feld)?;
            Ok(if w.trag >= w.verformung {
                (w.trag, Grund::Biegung)
            } else {
                (w.verformung, Grund::Durchbiegung)
            })
        }
        None => Err(STOFF_FEHLT.into()),
    }
}

/// Auflager eines Trägers. `fest` sind Stützen als Punkt und Wände als Linie.
/// `darf` schließt einzelne Auflager aus, etwa wegen ihrer Höhe.
pub(crate) fn auflager(
    i: usize,
    achsen: &[[P2; 2]],
    fest: &[[P2; 2]],
    darf: impl Fn(Ziel) -> bool,
) -> Glied {
    let a = &achsen[i];
    let lang = |s: &[P2; 2]| (s[1][0] - s[0][0]).hypot(s[1][1] - s[0][1]);
    let l = lang(a);
    let enden = [(0., a[0]), (l, a[1])];
    let mut gefunden = vec![];
    for (nr, f) in fest.iter().enumerate().filter(|(nr, _)| darf(Ziel::Fest(*nr))) {
        if f[0] == f[1] {
            let (x, d) = lot(a, f[0]);
            if d <= NAH {
                gefunden.push((x, Ziel::Fest(nr)));
            }
        } else if let Some(x) = kreuzung(a, f, [NAH, NAH]) {
            gefunden.push((x, Ziel::Fest(nr)));
        } else {
            // Die Wand läuft in der Achse des Trägers weiter.
            let nah = enden.iter().filter(|(_, p)| abstand(*p, f) <= NAH);
            gefunden.extend(nah.map(|(x, _)| (*x, Ziel::Fest(nr))));
        }
    }
    for (k, b) in achsen.iter().enumerate().filter(|(k, _)| *k != i && darf(Ziel::Stab(*k, 0.))) {
        for (x, p) in enden {
            let (y, d) = lot(b, p);
            // Träger, die sich nur an den Enden treffen, stützen sich nicht.
            if d <= NAH && y > NAH && y < lang(b) - NAH {
                gefunden.push((x, Ziel::Stab(k, y)));
            }
        }
    }
    Glied::neu(l, gefunden)
}

/// Träger eines Geschosses. `lasten` nennt je Träger Stelle im Grundriss und
/// Kraft. Zurück kommen auch die Kräfte auf `fest`.
pub(super) fn traeger(
    alle: &[&Bauteil],
    fest: &[[P2; 2]],
    lasten: Vec<Vec<(P2, P2)>>,
    dauer: Dauerlast,
    rechnen: bool,
    fehlt: bool,
) -> (Vec<Bauteilwert>, Vec<(usize, P2)>) {
    let achsen: Vec<[P2; 2]> = alle.iter().map(|t| linie(t)).collect();
    let mut glieder: Vec<Glied> = (0..alle.len())
        .map(|i| {
            let mut g = auflager(i, &achsen, fest, |_| true);
            let l = g.stab.laenge;
            g.stab.strecken.push(([0., l], [eigengewicht(alle[i], 1.), 0.]));
            g.stab
                .einzeln
                .extend(lasten[i].iter().map(|(p, f)| (lot(&achsen[i], *p).0, *f)));
            g
        })
        .collect();
    let kraefte = abtragen(&mut glieder);
    let (mut ab, mut werte) = (vec![], vec![]);
    for (i, t) in alle.iter().enumerate() {
        let (g, s) = (&glieder[i], &glieder[i].stab);
        let mut w = grundwert(t, false);
        let last = s.last();
        w.laenge = s.spannweite();
        w.last = GAMMA[0] * last[0] + GAMMA[1] * last[1];
        let Some(r) = &kraefte[i] else {
            w.lose = true;
            // Ohne zwei Auflager geht die Last je zur Hälfte an die Enden, die
            // aufliegen. So fehlt sie weiter unten nicht ganz.
            for p in &achsen[i] {
                if let Some(nr) = fest.iter().position(|f| abstand(*p, f) <= NAH) {
                    ab.push((nr, last.map(|x| x / 2.)));
                }
            }
            werte.push(w);
            continue;
        };
        for (z, f) in g.ziele.iter().zip(r) {
            if let Ziel::Fest(nr) = z {
                ab.push((*nr, *f));
            }
        }
        if rechnen && fehlt {
            w.offen = Some(LAST_FEHLT.into());
        } else if rechnen {
            bemessen(t, &s.felder(), dauer, &mut w);
        }
        werte.push(w);
    }
    (werte, ab)
}
pub(crate) fn bemessen(t: &Bauteil, felder: &[Stab], dauer: Dauerlast, w: &mut Bauteilwert) {
    let groesste = |h: f64| -> Result<(f64, Grund), String> {
        let mehr = [eigengewicht(t, 1.) * (h / t.hoehe - 1.), 0.];
        let mut aus = (0., Grund::Biegung);
        for f in felder {
            let mut f = f.clone();
            f.strecken.push(([0., f.laenge], mehr));
            let neu = feldwert(t, h, &f, dauer)?;
            if neu.0 > aus.0 {
                aus = neu;
            }
        }
        Ok(aus)
    };
    match groesste(t.hoehe) {
        Ok((a, grund)) => {
            (w.auslastung, w.grund) = (Some(a), grund);
            let schritt = match w.stoff {
                Some(Stoff::Beton) => 0.05,
                Some(Stoff::Holz) => 0.04,
                _ => return,
            };
            if a > 1. {
                w.reicht = (1..=20)
                    .map(|k| t.hoehe + schritt * f64::from(k))
                    .take_while(|h| *h <= 1.2 + 1e-9)
                    .find(|h| groesste(*h).is_ok_and(|a| a.0 <= 1.));
            }
        }
        Err(grund) => w.offen = Some(grund),
    }
}

/// Beanspruchung einer Decke an einer Stütze oder einem freien Wandende.
#[derive(Clone, Debug, PartialEq)]
pub struct Durchstanz {
    pub token: String,
    pub stuetze: bool,
    pub ort: P2,
    /// Bemessungswert der Kraft in kN.
    pub last: f64,
    /// vEd gegen den Widerstand ohne Durchstanzbewehrung.
    pub ohne: f64,
    /// vEd gegen den größten Widerstand mit Bügeln. `None` bei Decken unter
    /// 20 cm, dort ist Durchstanzbewehrung nicht zulässig.
    pub mit: Option<f64>,
    /// Kleinste ausreichende Deckendicke in m bis 35 cm.
    pub reicht: Option<f64>,
}
impl Durchstanz {
    pub fn auslastung(&self) -> f64 {
        self.mit.unwrap_or(self.ohne)
    }
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Durchstanzen {
    pub groesste: Option<Durchstanz>,
    pub anzahl: usize,
    /// Stellen am Deckenrand, an Öffnungen oder mit nicht erfasster Form.
    pub offen: usize,
}
type Einheit = Result<kern::Wert, String>;
/// Rundschnitte je Stelle. Sie hängen nur von der Geometrie ab.
pub(super) type Merker = Mutex<BTreeMap<[u64; 7], Einheit>>;

struct Ort {
    token: String,
    stuetze: bool,
    ort: P2,
    /// Kraft je Einheitsfall in kN ohne den Teil, der von oben direkt auf dem
    /// Auflager steht.
    kraft: [f64; 3],
    winkel: f64,
    masse: P2,
    rund: bool,
}
/// Anrechenbare Seiten einer Lasteinleitung in m, lange Seite zuerst.
/// DIN EN 1992-1-1/NA Bild NA.6.12.1.
fn anrechenbar(lang: f64, kurz: f64, d: f64) -> P2 {
    let b = kurz.min(2.8 * d);
    [lang.min(2. * kurz).min(5.6 * d - b), b]
}
fn nutzhoehe(dicke: f64) -> f64 {
    kern::nutzhoehe(dicke * 1000.) / 1000.
}
impl Ort {
    fn pruefen(&self, l: &Loesung, a: &Aufgabe, dicke: f64) -> Einheit {
        let d = nutzhoehe(dicke);
        let (mut masse, mut achse) = (self.masse, self.ort);
        if !self.rund {
            masse = if masse[0] >= masse[1] {
                anrechenbar(masse[0], masse[1], d)
            } else {
                let [lang, kurz] = anrechenbar(masse[1], masse[0], d);
                [kurz, lang]
            };
        }
        if !self.stuetze {
            // Die halbe Ersatzstütze steht am Wandende.
            achse[0] += self.winkel.cos() * masse[0] / 2.;
            achse[1] += self.winkel.sin() * masse[0] / 2.;
        }
        let art = if self.stuetze { 1. } else { 0. };
        let key = [achse[0], achse[1], self.winkel, masse[0], masse[1], dicke, art].map(f64::to_bits);
        let bekannt = l.durchstanzen.lock().ok().and_then(|m| m.get(&key).cloned());
        if let Some(w) = bekannt {
            return w;
        }
        let mut ringe = vec![a.umriss.clone()];
        ringe.extend(a.loecher.iter().cloned());
        let stelle = kern::Stelle {
            achse,
            winkel: self.winkel,
            masse_mm: masse.map(|x| x * 1000.),
            rund: self.rund,
            beta: (!self.stuetze).then_some(kern::BETA_WANDENDE),
        };
        let w = kern::pruefen(dicke * 1000., &ringe, &stelle).and_then(|w| {
            if self.stuetze || w.lage == "Innen" {
                Ok(w)
            } else {
                Err("Das Wandende liegt am Deckenrand oder an einer Öffnung.".into())
            }
        });
        if let Ok(mut m) = l.durchstanzen.lock() {
            m.insert(key, w.clone());
        }
        w
    }
    /// Kraft und beide Ausnutzungen bei ständiger Last `g` in kN/m².
    fn wert(&self, w: &kern::Wert, dicke: f64, g: f64) -> (f64, f64, Option<f64>) {
        let v = GAMMA[0] * (g * self.kraft[0] + self.kraft[1]) + GAMMA[1] * self.kraft[2];
        // Am Wandende wirkt die Kraft der halben Ersatzstütze doppelt.
        let voll = if self.stuetze { v } else { 2. * v };
        let ohne = voll * w.je_kn / w.vrdc;
        let mit = (dicke >= kern::MINDESTDICKE - 1e-9).then_some(ohne / kern::HOECHSTENS);
        (v, ohne, mit)
    }
}
fn netto(k: &Kraft) -> [f64; 3] {
    std::array::from_fn(|i| k.kraft[i] - k.direkt[i])
}

/// Freie Enden einer Wand, an denen kein anderes Auflager anschließt.
fn wandenden(l: &Loesung, a: &Aufgabe, dicke: f64, nr: usize, t: &Bauteil, orte: &mut Vec<Ort>) {
    let Some(achse) = a.lager.get(nr) else { return };
    for (ende, p) in achse.iter().enumerate() {
        let q = achse[1 - ende];
        let anschluss = a.lager.iter().enumerate().any(|(j, s)| j != nr && abstand(*p, s) < 0.3)
            || a.stuetzen.iter().any(|s| abstand(*p, &[*s, *s]) < 0.3);
        if anschluss {
            continue;
        }
        let lang = t.laenge();
        let halb = anrechenbar(lang.max(t.dicke), t.dicke, nutzhoehe(dicke))[0] / 2.;
        let mut knoten: Vec<(f64, &Kraft)> = l
            .kraefte
            .iter()
            .filter(|k| k.nr == nr)
            .map(|k| (lot(&[*p, q], k.ort).0, k))
            .collect();
        knoten.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut kraft = [0.; 3];
        for (i, (x, k)) in knoten.iter().enumerate() {
            let von = if i == 0 { 0. } else { (knoten[i - 1].0 + x) / 2. };
            let bis = knoten.get(i + 1).map_or(lang, |n| (n.0 + x) / 2.);
            // Der Endknoten zählt ganz, die nächsten mit ihrem Anteil.
            let anteil = if i == 0 {
                1.
            } else {
                ((halb - von) / (bis - von).max(1e-6)).clamp(0., 1.)
            };
            let f = netto(k);
            (0..3).for_each(|j| kraft[j] += anteil * f[j]);
        }
        orte.push(Ort {
            token: t.token.clone(),
            stuetze: false,
            ort: *p,
            kraft,
            winkel: (q[1] - p[1]).atan2(q[0] - p[0]),
            masse: [lang, t.dicke],
            rund: false,
        });
    }
}

/// Alle Stützen und freien Wandenden unter einer Decke.
pub(super) fn durchstanzen(
    l: &Loesung,
    a: &Aufgabe,
    [dicke, auflast]: P2,
    waende: &[Option<&Bauteil>],
    stuetzen: &[&Bauteil],
) -> Durchstanzen {
    let mut aus = Durchstanzen::default();
    let mut orte = vec![];
    for (i, s) in stuetzen.iter().enumerate() {
        let hier = l.kraefte.iter().find(|k| k.nr == a.lager.len() + i);
        // Unter Trägern und Wänden durchstanzt die Stütze nicht die Decke.
        let Some(k) = hier.filter(|k| k.allein) else { continue };
        if stoff(s) != Some(Stoff::Beton) {
            aus.offen += 1;
            continue;
        }
        let drehung = s.fach.querschnitt.as_ref().map_or(0., |q| q.drehung);
        orte.push(Ort {
            token: s.token.clone(),
            stuetze: true,
            ort: [s.a.x, s.a.y],
            kraft: netto(k),
            // Bei lotrechten Stäben zeigt die Höhe in Welt-x.
            winkel: drehung.to_radians(),
            masse: [s.hoehe, s.dicke],
            rund: rund(s),
        });
    }
    for (nr, t) in waende.iter().enumerate() {
        if let Some(t) = t {
            wandenden(l, a, dicke, nr, t, &mut orte);
        }
    }
    let g = WICHTE_BETON * dicke + auflast;
    let mut schlimm: Option<(&Ort, Durchstanz)> = None;
    for o in &orte {
        let Ok(w) = o.pruefen(l, a, dicke) else {
            aus.offen += 1;
            continue;
        };
        let (last, ohne, mit) = o.wert(&w, dicke, g);
        if last <= 0. {
            continue;
        }
        aus.anzahl += 1;
        if schlimm.as_ref().is_none_or(|(_, s)| s.ohne < ohne) {
            let neu = Durchstanz {
                token: o.token.clone(),
                stuetze: o.stuetze,
                ort: o.ort,
                last,
                ohne,
                mit,
                reicht: None,
            };
            schlimm = Some((o, neu));
        }
    }
    aus.groesste = schlimm.map(|(o, mut s)| {
        if s.auslastung() > 1. {
            let mut dicker = DICKEN_CM.map(|cm| f64::from(cm) / 100.).filter(|h| *h > dicke + 1e-6);
            s.reicht = dicker.find(|&h| {
                o.pruefen(l, a, h).is_ok_and(|w| {
                    let (_, ohne, mit) = o.wert(&w, h, WICHTE_BETON * h + auflast);
                    mit.unwrap_or(ohne) <= 1.
                })
            });
        }
        s
    });
    aus
}
