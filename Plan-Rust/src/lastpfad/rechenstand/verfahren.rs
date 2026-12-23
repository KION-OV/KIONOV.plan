//! Die Verfahren lesen nur ihre Eingaben und rechnen daraus nach, ob ein
//! Auflager fehlt.
use super::super::geometrie::{offene, stab_getragen, summe, vereint, Strecke};
use super::super::{R, VORBEHALT};
use super::{LUECKENMASS, WEITE};
use crate::rechnung::{Ausgabe, Werte};

/// Stämme aller Bauteile, erkennbar an der Eingabe `endung`.
fn staemme<'a>(w: &'a Werte, endung: &str) -> Vec<&'a str> {
    w.schluessel()
        .filter_map(|k| k.strip_suffix(endung))
        .filter(|k| !k.contains("/auflager/"))
        .collect()
}

/// Strecken eines Bauteils: nur belegte Auflager und alle.
fn strecken(w: &Werte, stamm: &str) -> R<(Vec<Strecke>, Vec<Strecke>)> {
    let vor = format!("{stamm}/auflager/");
    let (mut belegt, mut alle) = (Vec::new(), Vec::new());
    for k in w.schluessel().filter(|k| k.starts_with(&vor)) {
        let Some(stueck) = k.strip_suffix("/von") else {
            continue;
        };
        let s = (w.get(k, "m")?, w.get(&format!("{stueck}/bis"), "m")?);
        let auflager = stueck.rsplit_once('/').map_or(stueck, |(a, _)| a);
        alle.push(s);
        if traegt(w, auflager)? {
            belegt.push(s);
        }
    }
    Ok((belegt, alle))
}
fn traegt(w: &Werte, auflager: &str) -> R<bool> {
    Ok(w.optional(&format!("{auflager}/tragend"), "1")?
        .is_none_or(|v| v > 0.5))
}

/// Zählt Bauteile, Unterbrechungen und offene Fälle.
#[derive(Default)]
struct Zaehler {
    bauteile: f64,
    unterbrochen: f64,
    ungeklaert: f64,
}
impl Zaehler {
    fn dazu(&mut self, belegt: bool, mit_offenen: bool) {
        self.bauteile += 1.;
        if !belegt {
            if mit_offenen {
                self.ungeklaert += 1.;
            } else {
                self.unterbrochen += 1.;
            }
        }
    }
    fn schreiben(&self, a: &mut Ausgabe) {
        a.wert("bauteile", self.bauteile)
            .wert("unterbrochen", self.unterbrochen)
            .wert("ungeklaert", self.ungeklaert);
        if self.unterbrochen > 0. {
            a.warnung(format!(
                "{} von {} Bauteilen ohne ausreichendes Auflager.",
                self.unterbrochen, self.bauteile
            ));
        }
        if self.ungeklaert > 0. {
            a.warnung(format!(
                "{} Bauteile liegen auf Wänden ohne Angabe zur Tragfunktion.",
                self.ungeklaert
            ));
        }
    }
}

pub(super) fn linien(w: &Werte) -> R<Ausgabe> {
    let luecke = w.get(LUECKENMASS, "m")?;
    let mut a = Ausgabe::default();
    let mut z = Zaehler::default();
    let (mut gesamt, mut sicher, mut fraglich, mut leer) = (0., 0., 0., 0.);
    for t in staemme(w, "/laenge") {
        let l = w.get(&format!("{t}/laenge"), "m")?;
        let (belegt, alle) = strecken(w, t)?;
        let ohne_beleg = summe(&offene(l, &belegt, luecke));
        let offen = summe(&offene(l, &alle, luecke));
        z.dazu(ohne_beleg <= 0., offen <= 0.);
        gesamt += l;
        sicher += l - ohne_beleg;
        fraglich += ohne_beleg - offen;
        leer += offen;
        a.zwischenwert(&format!("{t}/aufgelagert"), l - ohne_beleg, "m")
            .zwischenwert(&format!("{t}/ungeklaert"), ohne_beleg - offen, "m")
            .zwischenwert(&format!("{t}/offen"), offen, "m");
    }
    z.schreiben(&mut a);
    a.wert("laenge", gesamt)
        .wert("aufgelagert", sicher)
        .wert("laenge_ungeklaert", fraglich)
        .wert("laenge_offen", leer);
    Ok(a)
}

pub(super) fn staebe(w: &Werte) -> R<Ausgabe> {
    let luecke = w.get(LUECKENMASS, "m")?;
    let mut a = Ausgabe::default();
    let mut z = Zaehler::default();
    for t in staemme(w, "/laenge") {
        let l = w.get(&format!("{t}/laenge"), "m")?;
        let (belegt, alle) = strecken(w, t)?;
        z.dazu(
            stab_getragen(l, &belegt, luecke),
            stab_getragen(l, &alle, luecke),
        );
        let v = vereint(belegt, luecke);
        a.zwischenwert(&format!("{t}/auflager"), v.len() as f64, "1");
        if let (Some(erstes), Some(letztes)) = (v.first(), v.last()) {
            a.zwischenwert(&format!("{t}/kragarm_anfang"), erstes.0, "m")
                .zwischenwert(&format!("{t}/kragarm_ende"), l - letztes.1, "m");
        }
    }
    z.schreiben(&mut a);
    Ok(a)
}

pub(super) fn punkte(w: &Werte) -> R<Ausgabe> {
    let weite = w.get(WEITE, "m")?;
    let mut a = Ausgabe::default();
    let mut z = Zaehler::default();
    for t in staemme(w, "/hoehe") {
        let vor = format!("{t}/auflager/");
        let (mut belegt, mut alle) = (0., 0.);
        let mut ausmitte = f64::INFINITY;
        for k in w.schluessel().filter(|k| k.starts_with(&vor)) {
            let Some(auflager) = k.strip_suffix("/ausmitte") else {
                continue;
            };
            alle += 1.;
            if traegt(w, auflager)? {
                belegt += 1.;
                ausmitte = ausmitte.min(w.get(k, "m")?);
            }
        }
        z.dazu(belegt > 0., alle > 0.);
        a.zwischenwert(&format!("{t}/auflager"), belegt, "1");
        if ausmitte.is_finite() {
            a.zwischenwert(&format!("{t}/ausmitte"), ausmitte, "m");
        }
        if let Some(d) = w
            .optional(&format!("{t}/naechstes"), "m")?
            .filter(|d| *d <= weite)
        {
            a.zwischenwert(&format!("{t}/versatz"), d, "m");
        }
    }
    z.schreiben(&mut a);
    Ok(a)
}

pub(super) fn flaechen(w: &Werte) -> R<Ausgabe> {
    let mut a = Ausgabe::default();
    let mut z = Zaehler::default();
    let mut inhalt = 0.;
    for t in staemme(w, "/flaeche") {
        inhalt += w.get(&format!("{t}/flaeche"), "m²")?;
        let belegt = w.optional(&format!("{t}/schwerpunkt_belegt"), "m")?;
        let alle = w.optional(&format!("{t}/schwerpunkt_alle"), "m")?;
        z.dazu(belegt.is_some_and(|d| d > 0.), alle.is_some_and(|d| d > 0.));
        if let Some(d) = belegt {
            a.zwischenwert(&format!("{t}/schwerpunkt_innen"), d, "m");
        }
    }
    z.schreiben(&mut a);
    a.wert("flaeche", inhalt);
    Ok(a)
}

pub(super) fn achsabstaende(w: &Werte) -> R<Ausgabe> {
    let mut a = Ausgabe::default();
    let mut anzahl = 0.;
    let mut vorige: Option<(f64, f64)> = None;
    for t in staemme(w, "/abstand") {
        let hier = (
            w.get(&format!("{t}/winkel"), "°")?,
            w.get(&format!("{t}/abstand"), "m")?,
        );
        // Nur gleichgerichtete Achsen haben einen Abstand.
        if let Some(v) = vorige.filter(|v| (v.0 - hier.0).abs() <= 0.5) {
            a.zwischenwert(&format!("{t}/zur_vorigen"), (hier.1 - v.1).abs(), "m");
        }
        vorige = Some(hier);
        anzahl += 1.;
    }
    a.wert("anzahl", anzahl);
    Ok(a)
}

pub(super) fn gesamt(w: &Werte) -> R<Ausgabe> {
    let (mut bauteile, mut unterbrochen, mut ungeklaert) = (0., 0., 0.);
    for k in w.schluessel() {
        match k.rsplit_once('.').map(|(_, n)| n) {
            Some("bauteile") => bauteile += w.get(k, "1")?,
            Some("unterbrochen") => unterbrochen += w.get(k, "1")?,
            Some("ungeklaert") => ungeklaert += w.get(k, "1")?,
            _ => {}
        }
    }
    let angeschlossen = w.get("pfade/angeschlossen", "1")?;
    let waende = w.get("waende/ohne_angabe", "1")?;
    let mut a = Ausgabe::default();
    a.wert("bauteile", bauteile)
        .wert("angeschlossen", angeschlossen)
        .wert("ohne_gruendung", bauteile - angeschlossen)
        .wert("unterbrochen", unterbrochen + w.get("pfade/kreise", "1")?)
        .wert("ungeklaert", ungeklaert)
        .wert("waende_ohne_angabe", waende)
        .wert("achsen", w.get("achsen.anzahl", "1")?);
    if waende > 0. {
        a.warnung(format!(
            "{waende} Wände ohne Angabe zur Tragfunktion. Sie zählen nicht als Auflager."
        ));
    }
    a.warnung(VORBEHALT);
    Ok(a)
}
