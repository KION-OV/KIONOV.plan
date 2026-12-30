//! Wärmeleistung der verlegten Kreise und Deckung der Raumheizlast.
//!
//! Hier entsteht nur der Kennwert K_H aus dem Bodenaufbau, wenn der Hersteller
//! keinen nennt. Leistung, Grenze der Bodentemperatur und Deckung rechnet
//! HEI-02 im gemeinsamen Rechenstand, die Heizlast HEI-01.
//!
//! Die Wärme geht vom Heizwasser durch vier Widerstände in Reihe:
//!
//! * Rohrwand: T · ln(d_a / d_i) / (2π · λ_R)
//! * Rohrlage: T · ln(T / (π · d_a)) / (2π · λ_E)
//! * Estrich über der Rohrachse: (d_E − d_a / 2) / λ_E
//! * Schichten darüber: Σ d / λ
//!
//! T ist der Verlegeabstand. Der Übergang an der Oberfläche folgt der
//! Basiskennlinie aus HEI-02. Herleitung und Handrechnung stehen in
//! `Test/HEI-03/Fussbodenheizung.md`.
use super::stand::{Bodenaufbau, Raumstand};
use super::*;
use crate::analyse::raumhuelle::{Raumhuelle, Zone as Raumzone};
use crate::heizlast::{
    uebertemperatur, Bilanz, Deckung, Flaechenart, Groesse, Heizflaeche, Heizung, Kennwert, Quelle, AUS_VERLEGUNG, BASIS,
};
use crate::platte::decke::werkzeug::innen;
use crate::rechnung::Rechenstand;
use crate::werkbereich::maske::zahl;
use crate::werkbereich::{Befund, Stufe};
use std::f64::consts::{PI, TAU};

/// Vergleichsabstand für den Vorschlag „enger verlegen“ in m.
const ENG: f64 = 0.10;

/// Wärmewiderstand von der Rohrinnenseite bis zur Bodenoberfläche in m²K/W.
/// Der Fehler nennt alles, was dafür fehlt.
fn widerstand(a: Option<&Bodenaufbau>, v: &Vorgaben, abstand: f64) -> Result<f64, Vec<String>> {
    let mut offen = Vec::new();
    if v.rohr.is_none() {
        offen.push("Das Heizrohr ist nicht festgelegt".to_string());
    }
    let Some(a) = a else {
        offen.push("Ein Bodenaufbau mit Estrich fehlt".into());
        return Err(offen);
    };
    let mut lambda = |stoff: &str| {
        let l = v.lambda(stoff);
        if l.is_none() {
            offen.push(format!("Die Wärmeleitfähigkeit von „{}“ fehlt", stoff.trim()));
        }
        l
    };
    let estrich = lambda(&a.estrich);
    let belag: Vec<Option<f64>> = a.belag.iter().map(|(name, d)| lambda(name).map(|l| d / l)).collect();
    let (Some(r), Some(le), true) = (&v.rohr, estrich, offen.is_empty()) else { return Err(offen) };
    let ueber = a.dicke - r.aussen * 0.5;
    if ueber <= r.aussen * 0.5 {
        return Err(vec!["Das Rohr passt nicht in den Estrich".into()]);
    }
    if abstand <= PI * r.aussen {
        return Err(vec!["Für diesen engen Verlegeabstand ist der Kennwert K_H des Herstellers nötig".into()]);
    }
    let lage = abstand * (abstand / (PI * r.aussen)).ln() / (TAU * le);
    let wand = abstand * (r.aussen / (r.aussen - 2. * r.wand)).ln() / (TAU * r.lambda);
    Ok(ueber / le + belag.into_iter().flatten().sum::<f64>() + lage + wand)
}
/// Wärmestromdichte in W/m² aus (q / 8,92)^(1 / 1,1) + q · R = Δθ.
fn stromdichte(dt: f64, r: f64) -> f64 {
    let (basis, hoch) = BASIS;
    let (mut lo, mut hi) = (0., basis * dt.powf(hoch));
    for _ in 0..100 {
        let q = (lo + hi) * 0.5;
        if (q / basis).powf(1. / hoch) + q * r > dt {
            hi = q;
        } else {
            lo = q;
        }
    }
    (lo + hi) * 0.5
}
/// Mittlere Bodentemperatur in °C bei dieser Wärmestromdichte.
fn bodentemperatur(raum: f64, q: f64) -> f64 {
    raum + (q / BASIS.0).powf(1. / BASIS.1)
}

/// Rechenwerte einer Zone. `None` heißt offen.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Zonenwerte {
    pub zone: Zone,
    /// Belegte Fläche in m².
    pub flaeche: f64,
    /// K_H in W/(m²K).
    pub kennwert: Option<f64>,
    /// Kennwert aus dem Bodenaufbau statt vom Hersteller.
    pub gerechnet: bool,
    /// Bodentemperatur in °C ohne jede Begrenzung.
    pub boden: Option<f64>,
    /// Zulässige Bodentemperatur in °C.
    pub boden_max: Option<f64>,
    /// Angerechnete Wärmestromdichte in W/m².
    pub stromdichte: Option<f64>,
    /// Angerechnete Leistung in W.
    pub leistung: Option<f64>,
    /// Leistung bei 10 cm Verlegeabstand auf derselben Fläche in W.
    pub enger: Option<f64>,
    pub offen: Vec<String>,
}
/// Leistung eines Raums im Vergleich zu seiner Heizlast.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Raumleistung {
    pub id: u32,
    pub zonen: Vec<Zonenwerte>,
    /// Heizlast aus HEI-01 in W.
    pub heizlast: Option<f64>,
    pub deckung: Option<Deckung>,
    pub befunde: Vec<Befund>,
}
impl Raumleistung {
    /// Leistung der verlegten Kreise in W.
    pub fn leistung(&self) -> Option<f64> {
        if self.zonen.is_empty() {
            return None;
        }
        self.zonen.iter().map(|z| z.leistung).sum()
    }
}

/// Verlegte Kreise als Heizflächen für HEI-02.
pub(crate) struct Einsatz {
    verlegung: Verlegung,
    plan: Fussbodenheizungen,
}
impl Einsatz {
    pub fn neu(doc: &Doc, book: &Book) -> Self {
        let plan = (*book.fussbodenheizung).clone();
        let verlegung = if plan.raeume.is_empty() { Verlegung::default() } else { verlegung(doc, book) };
        Self { verlegung, plan }
    }
    /// Eingaben der Heizlast samt den Heizflächen aus der Verlegung. Räume ohne
    /// Eingaben bleiben unberührt, sie haben noch keine Raumtemperatur.
    pub fn einsetzen(&self, h: &Heizung, m: &Raumhuelle) -> Heizung {
        let mut neu = h.clone();
        for s in &self.verlegung.raeume {
            let Some(r) = self.plan.raeume.get(&s.id) else { continue };
            let Some(z) = raumzone(m, r) else { continue };
            let zonen = zonenwerte(s, r, &self.plan.vorgaben, h, &z.key);
            let Some(e) = neu.raeume.get_mut(&z.key) else { continue };
            for z in &zonen {
                e.heizflaechen.insert(nummer(s.id, z.zone), heizflaeche(s, r, &self.plan.vorgaben, h, z));
            }
        }
        neu
    }
}
fn nummer(raum: u32, z: Zone) -> u32 {
    AUS_VERLEGUNG + raum * 2 + u32::from(z == Zone::Rand)
}
fn raumzone<'a>(m: &'a Raumhuelle, r: &Raumheizung) -> Option<&'a Raumzone> {
    m.zonen.iter().find(|z| z.ix == r.ebene && innen(&z.kontur, r.punkt))
}
/// Nummer des Heizkreises, wenn es ihn noch gibt.
fn gruppe(r: &Raumheizung, h: &Heizung) -> Option<u32> {
    r.heizkreis.filter(|k| h.kreise.contains_key(k))
}
fn bodengrenze<'a>(r: &Raumheizung, v: &'a Vorgaben, z: Zone) -> Option<&'a Wert> {
    match (r.nutzung, z) {
        (Nutzung::Bad, _) => v.boden_bad.as_ref(),
        (_, Zone::Rand) => v.boden_rand.as_ref(),
        _ => v.boden_aufenthalt.as_ref(),
    }
}

/// Kennwert und Bodentemperatur je Zone, noch ohne Leistung.
fn zonenwerte(s: &Raumstand, r: &Raumheizung, v: &Vorgaben, h: &Heizung, key: &str) -> Vec<Zonenwerte> {
    let raum = h.raeume.get(key).and_then(|w| w.temperatur.as_ref()).map(|k| k.wert);
    let kreis = gruppe(r, h).map(|k| &h.kreise[&k]);
    let betrieb = raum.zip(kreis).map(|(i, k)| uebertemperatur(k.vorlauf.wert, k.ruecklauf.wert, i));
    let mut out = Vec::new();
    for zone in [Zone::Rand, Zone::Aufenthalt] {
        let erster = s.kreise.iter().find(|k| k.zone == zone);
        let Some(erster) = erster else { continue };
        let mut z = Zonenwerte {
            zone,
            flaeche: s.belegt_in(zone),
            kennwert: None,
            gerechnet: false,
            boden: None,
            boden_max: bodengrenze(r, v, zone).map(|w| w.wert),
            stromdichte: None,
            leistung: None,
            enger: None,
            offen: Vec::new(),
        };
        let dt = match &betrieb {
            Some(Ok(dt)) => Some(*dt),
            Some(Err(e)) => {
                z.offen.push(e.trim_end_matches('.').to_owned());
                None
            }
            None => None,
        };
        let eigen = if zone == Zone::Rand { &r.kennwert_rand } else { &r.kennwert };
        match eigen {
            Some(k) => z.kennwert = Some(k.wert),
            None => {
                z.gerechnet = true;
                match widerstand(s.aufbau.as_ref(), v, erster.abstand) {
                    Ok(w) => z.kennwert = dt.map(|dt| stromdichte(dt, w) / dt),
                    Err(e) => z.offen.extend(e),
                }
            }
        }
        if let (Some(k), Some(dt), Some(raum)) = (z.kennwert, dt, raum) {
            z.boden = Some(bodentemperatur(raum, k * dt));
            if z.gerechnet && erster.abstand > ENG + 1e-6 {
                if let Ok(w) = widerstand(s.aufbau.as_ref(), v, ENG) {
                    let grenze = z.boden_max.map_or(f64::INFINITY, |t| BASIS.0 * (t - raum).max(0.).powf(BASIS.1));
                    z.enger = Some(stromdichte(dt, w).min(grenze) * z.flaeche);
                }
            }
        }
        out.push(z);
    }
    out
}

fn kurz(t: &str, n: usize) -> String {
    t.trim().chars().take(n).collect::<String>().trim_end().to_owned()
}
fn heizflaeche(s: &Raumstand, r: &Raumheizung, v: &Vorgaben, h: &Heizung, z: &Zonenwerte) -> Heizflaeche {
    let eingabe = h.eingabe.max(1);
    let aus = |b: &Beleg| Quelle { titel: kurz(&b.quelle, 96), stand: kurz(&b.stand, 48) };
    let plan = |was: &str| Quelle { titel: format!("Fußbodenheizung {} · {was}", s.kennung), stand: "aus dem Modell gerechnet".into() };
    let mut werte = BTreeMap::new();
    let mut dazu = |g: Groesse, wert: f64, quelle: Quelle| {
        werte.insert(g, Kennwert { wert, quelle, eingabe });
    };
    // Veraltete Kreise zählen nicht, ihre Fläche bleibt offen.
    if !s.veraltet() && !s.kreise.iter().any(|k| k.bogenfehler && k.zone == z.zone) && z.flaeche >= 0.01 {
        dazu(Groesse::Heizflaeche, z.flaeche, plan("belegte Fläche"));
    }
    let eigen = if z.zone == Zone::Rand { &r.kennwert_rand } else { &r.kennwert };
    if let Some(k) = z.kennwert {
        dazu(Groesse::Waermekennwert, k, eigen.as_ref().map_or_else(|| plan("Kennwert aus dem Bodenaufbau"), |w| aus(&w.beleg)));
    }
    if let Some(w) = &r.grenzstrom {
        dazu(Groesse::Grenzwaermestrom, w.wert, aus(&w.beleg));
    }
    if let Some(w) = bodengrenze(r, v, z.zone) {
        dazu(Groesse::Bodentemperatur, w.wert, aus(&w.beleg));
    }
    let name = if z.zone == Zone::Rand { "Fußbodenheizung am Rand" } else { "Fußbodenheizung" };
    Heizflaeche { front: None, art: Flaechenart::Fussbodenheizung, name: format!("{} · {name}", s.kennung), kreis: gruppe(r, h), werte }
}

/// Leistung und Deckung aller Räume mit Fußbodenheizung.
pub(crate) fn leistungen(doc: &Doc, book: &Book, v: &Verlegung) -> Vec<Raumleistung> {
    let plan = &*book.fussbodenheizung;
    if v.raeume.is_empty() {
        return Vec::new();
    }
    let m = Raumhuelle::lesen(doc, book);
    let einsatz = Einsatz { verlegung: v.clone(), plan: plan.clone() };
    let bilanz = Bilanz::neu(&m, &book.lueftung, &einsatz.einsetzen(&book.heizung, &m), &mut Rechenstand::default());
    v.raeume
        .iter()
        .filter_map(|s| Some((s, plan.raeume.get(&s.id)?)))
        .map(|(s, r)| raum(s, r, plan, &book.heizung, &m, bilanz.as_ref()))
        .collect()
}

fn raum(s: &Raumstand, r: &Raumheizung, plan: &Fussbodenheizungen, h: &Heizung, m: &Raumhuelle, bilanz: Result<&Bilanz, &String>) -> Raumleistung {
    let mut out = Raumleistung { id: s.id, zonen: Vec::new(), heizlast: None, deckung: None, befunde: Vec::new() };
    if s.kreise.is_empty() {
        return out;
    }
    let mut offen: Vec<(String, &str)> = Vec::new();
    let key = raumzone(m, r).map(|z| z.key.as_str());
    out.zonen = zonenwerte(s, r, &plan.vorgaben, h, key.unwrap_or_default());
    let werte = key.and_then(|k| h.raeume.get(k));
    if werte.is_some_and(|w| w.unbeheizt) {
        offen.push(("Der Raum ist in der Heizlast als unbeheizt eingetragen".into(), "Unter „Heizlast je Raum“ ändern."));
    } else if werte.is_none_or(|w| w.temperatur.is_none()) {
        offen.push(("Die Raumtemperatur fehlt".into(), "Unter „Heizlast je Raum“ eintragen."));
    }
    if gruppe(r, h).is_none() {
        offen.push(("Vorlauf und Rücklauf fehlen".into(), "Unter „Heizlast je Raum“ einen Heizkreis anlegen und hier wählen."));
    }
    for t in out.zonen.iter().flat_map(|z| &z.offen) {
        if !offen.iter().any(|o| o.0 == *t) {
            offen.push((t.clone(), "Unter „Vorgaben“ ergänzen oder den Kennwert K_H des Herstellers eintragen."));
        }
    }
    for z in out.zonen.iter().filter(|z| z.boden_max.is_none()) {
        let hilfe = "Den Wert aus der Planung mit Quelle unter „Vorgaben“ eintragen.";
        let wo = match (r.nutzung, z.zone) {
            (Nutzung::Bad, _) => "im Bad",
            (_, Zone::Rand) => "in der Randzone",
            _ => "im Aufenthaltsraum",
        };
        let text = format!("Die zulässige Bodentemperatur {wo} ist nicht festgelegt");
        if !offen.iter().any(|o| o.0 == text) {
            offen.push((text, hilfe));
        }
    }
    let zeile = key.and_then(|k| bilanz.ok()?.raum(k));
    if let Some(b) = zeile {
        out.heizlast = b.summe;
        out.deckung = b.deckung.clone();
        for z in &mut out.zonen {
            let f = b.deckung.iter().flat_map(|d| &d.flaechen).find(|f| f.nr == nummer(s.id, z.zone));
            z.leistung = f.and_then(|f| f.leistung);
            z.stromdichte = f.and_then(|f| f.stromdichte);
        }
        if b.summe.is_none() && werte.is_some_and(|w| w.temperatur.is_some() && !w.unbeheizt) {
            let grund = b.offen.first().map_or(String::new(), |t| format!(": {}", t.trim_end_matches('.')));
            offen.push((format!("Die Heizlast des Raums ist noch offen{grund}"), "Unter „Heizlast je Raum“ ergänzen."));
        }
    } else if let Err(e) = bilanz {
        offen.push((e.trim_end_matches('.').to_owned(), "Die Angaben unter „Heizlast je Raum“ prüfen."));
    }
    out.befunde = offen.into_iter().map(|(t, hilfe)| Befund::neu(Stufe::Offen, s.kennung.as_str(), t, hilfe)).collect();
    let mut am_limit = false;
    for z in &out.zonen {
        let (Some(t), Some(max)) = (z.boden, z.boden_max) else { continue };
        if t > max + 1e-6 && !s.veraltet() {
            am_limit = true;
            let wo = if z.zone == Zone::Rand { "in der Randzone " } else { "" };
            let text = format!(
                "Der Boden würde {wo}{} °C warm, zulässig sind {} °C. Gerechnet ist nur bis zu dieser Grenze",
                zahl(t, 2),
                zahl(max, 1)
            );
            let hilfe = "Den Vorlauf senken. Für mehr Leistung mehr Fläche belegen oder einen Heizkörper ergänzen.";
            out.befunde.push(Befund::neu(Stufe::Fehler, s.kennung.as_str(), text, hilfe).bei(r.punkt));
        }
    }
    let rest = out.deckung.as_ref().and_then(|d| Some((d.leistung?, d.rest?, d.deckt()?, d.flaechen.len())));
    if let Some((leistung, rest, false, flaechen)) = rest {
        let wer = if flaechen > out.zonen.len() { "Alle Heizflächen zusammen schaffen" } else { "Die Fußbodenheizung schafft" };
        let text = format!(
            "{wer} {} W, der Raum braucht {} W. Es fehlen {} W",
            zahl(leistung, 1),
            zahl(leistung - rest, 1),
            zahl(-rest, 1)
        );
        let hilfe = abhilfe(&out, s, am_limit);
        out.befunde.push(Befund::neu(Stufe::Fehler, s.kennung.as_str(), text, hilfe).bei(r.punkt));
    }
    out
}

/// Was gegen fehlende Leistung hilft, in der Reihenfolge des Aufwands.
fn abhilfe(l: &Raumleistung, s: &Raumstand, am_limit: bool) -> String {
    if am_limit {
        return "Ein wärmerer Vorlauf hilft nicht, der Boden ist schon an seiner Grenze. Mehr Fläche belegen, einen Heizkörper ergänzen oder die Heizlast senken.".into();
    }
    let mut teile = Vec::new();
    if l.zonen.iter().any(|z| z.enger.is_some()) {
        let summe: Option<f64> = l.zonen.iter().map(|z| z.enger.or(z.leistung)).sum();
        if let Some(w) = summe {
            teile.push(format!("Enger verlegen: Mit 10 cm Abstand wären es etwa {} W", zahl(w, 0)));
        }
    }
    teile.push("Den Vorlauf anheben, bis der Boden seine zulässige Temperatur erreicht".into());
    if s.aufbau.as_ref().is_some_and(|a| !a.belag.is_empty()) {
        teile.push("Einen Belag wählen, der die Wärme besser durchlässt".into());
    }
    teile.push("Einen Heizkörper ergänzen".into());
    teile.join(". ") + "."
}
