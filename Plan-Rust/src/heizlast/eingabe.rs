//! Eingabefelder: Quelle, Projektwerte, Raum mit Luft und das gewählte Bauteil.
//! Jede Eingabe wird als Auftrag vorgemerkt und trägt die Quelle aus dem Kopf.
use super::auftrag::Auftrag;
use super::fenster::{Bild, Tat};
use super::*;
use crate::analyse::raumhuelle::{Art, Aufbau as Waermeschutz, Nach, Teil};
use std::collections::BTreeSet;

mod anzeige;
mod heizflaeche; // HEI-02
pub(super) use anzeige::{projekt_editor, quelle_editor, raum_editor};
pub(super) use heizflaeche::{farbe as deckungsfarbe, kreis_editor};

/// Eingabefeld, das sich den zuletzt geladenen Text merkt. So überlebt eine
/// angefangene Eingabe, wenn zuerst ein anderer Wert vorgemerkt wird.
#[derive(Default)]
pub(super) struct Feld {
    pub text: String,
    geladen: String,
}
impl Feld {
    fn laden(&mut self, neu: String, alles: bool) {
        if alles || self.text == self.geladen {
            self.text.clone_from(&neu);
        }
        self.geladen = neu;
    }
    /// Der Text ist vorgemerkt und darf beim nächsten Laden ersetzt werden.
    fn erledigt(&mut self) {
        self.geladen.clone_from(&self.text);
    }
}

#[derive(Default)]
pub(super) struct Felder {
    /// Raum, zu dem die Texte gehören.
    raum: Option<String>,
    veraltet: bool,
    pub titel: String,
    pub stand: String,
    projekt: [Feld; 4],
    pub temperatur: Feld,
    pub luftwechsel: Feld,
    pub zulufttemperatur: Feld,
    pub mengen: bool,
    mengen_geladen: bool,
    /// Eingabe auch für alle Räume ohne eigene Angabe.
    pub alle: bool,
    pub bauteil: Option<String>,
    pub u: Feld,
    pub gegen: Feld,
    /// U-Wert auch für alle offenen Bauteile gleicher Art.
    pub gleiche: bool,
    /// Gegenseite auch für alle Bauteile gleicher Art und Lage ohne Angabe.
    pub gleiche_seite: bool,
    ersatz: Option<String>,
    flaechen: heizflaeche::Flaechenfelder,
    pub fehler: Option<String>,
}

/// Zahl mit Komma. Leer heißt offen. Ein Punkt wird abgelehnt, weil „1.200“
/// sonst als 1,2 gelesen würde.
pub(super) fn wert_lesen(t: &str) -> R<Option<f64>> {
    let t = t.trim().replace('−', "-");
    if t.is_empty() {
        return Ok(None);
    }
    if t.contains('.') {
        return Err("Zahl mit Komma und ohne Tausenderpunkt eingeben, etwa 0,24.".into());
    }
    match t.replace(',', ".").parse::<f64>() {
        Ok(v) if v.is_finite() => Ok(Some(v)),
        _ => Err("Eine Zahl eingeben, etwa 20 oder −12,5.".into()),
    }
}
fn feldtext(k: Option<&Kennwert>) -> String {
    k.map(|k| knapp(k.wert)).unwrap_or_default()
}
fn gebraucht(t: &str, g: Groesse) -> R<f64> {
    wert_lesen(t)?.ok_or_else(|| format!("{} eingeben.", g.name()))
}

/// Decken stehen von beiden Seiten im Modell und zählen als eine Art.
fn gruppe(t: &Teil) -> (Art, bool) {
    let art = if t.art == Art::DeckeUnten {
        Art::DeckeOben
    } else {
        t.art
    };
    (art, matches!(t.nach, Nach::Zone(_)))
}
fn ohne_aufbau(t: &Teil) -> bool {
    !matches!(
        t.aufbau,
        Some(Waermeschutz::U { .. } | Waermeschutz::Schichten { .. })
    )
}

impl Felder {
    /// Beim nächsten Bild aus dem aktuellen Stand füllen. Das gewählte Bauteil
    /// bleibt gewählt.
    pub fn neu_laden(&mut self) {
        self.veraltet = true;
    }
    pub fn laden(&mut self, key: Option<&str>, h: &Heizung) {
        let gewechselt = self.raum.as_deref() != key;
        if !gewechselt && !self.veraltet {
            return;
        }
        self.veraltet = false;
        if gewechselt {
            self.raum = key.map(str::to_owned);
            self.bauteil = None;
            self.ersatz = None;
            self.flaechen.raum_gewechselt();
        }
        for (feld, g) in self.projekt.iter_mut().zip(Groesse::PROJEKT) {
            feld.laden(feldtext(h.projekt.get(&g)), false);
        }
        let e = key.and_then(|k| h.raeume.get(k));
        let temperatur = feldtext(e.and_then(|e| e.temperatur.as_ref()));
        self.temperatur.laden(temperatur, gewechselt);
        let (mengen, wechsel, zuluft) = match e.and_then(|e| e.luft.as_ref()) {
            None => (false, None, None),
            Some(Luft::Luftwechsel { wert }) => (false, Some(wert), None),
            Some(Luft::Luftmengen {
                zulufttemperatur,
                aussenluft,
            }) => (true, aussenluft.as_ref(), zulufttemperatur.as_ref()),
        };
        if gewechselt || self.mengen == self.mengen_geladen {
            self.mengen = mengen;
        }
        self.mengen_geladen = mengen;
        self.luftwechsel.laden(feldtext(wechsel), gewechselt);
        self.zulufttemperatur.laden(feldtext(zuluft), gewechselt);
        self.bauteil_laden(h, gewechselt);
        self.fehler = None;
    }
    fn bauteil_laden(&mut self, h: &Heizung, alles: bool) {
        let e = self.bauteil.as_ref().and_then(|k| h.bauteile.get(k));
        let u = feldtext(e.and_then(|e| e.u.as_ref()));
        let gegen = feldtext(e.and_then(|e| e.rand.as_ref()));
        self.u.laden(u, alles);
        self.gegen.laden(gegen, alles);
    }
    fn quelle(&self) -> R<Quelle> {
        let q = Quelle {
            titel: self.titel.trim().into(),
            stand: self.stand.trim().into(),
        };
        q.pruefe()?;
        Ok(q)
    }
    fn senden(&mut self, a: R<Auftrag>, taten: &mut Vec<Tat>) {
        match a {
            Ok(a) => {
                self.fehler = None;
                match &a {
                    Auftrag::Projektwert { groesse, .. } => {
                        for (feld, g) in self.projekt.iter_mut().zip(Groesse::PROJEKT) {
                            if g == *groesse {
                                feld.erledigt();
                            }
                        }
                    }
                    Auftrag::Raumtemperatur { .. } => self.temperatur.erledigt(),
                    Auftrag::Luftwechsel { .. } | Auftrag::Luftmengen { .. } => {
                        self.luftwechsel.erledigt();
                        self.zulufttemperatur.erledigt();
                        self.mengen_geladen = self.mengen;
                    }
                    Auftrag::UWert { .. } => self.u.erledigt(),
                    Auftrag::Gegenseite { .. } => self.gegen.erledigt(),
                    _ => {}
                }
                taten.push(Tat::Vormerken(a));
            }
            Err(e) => self.fehler = Some(e),
        }
    }

    /// Der gewählte Raum, auf Wunsch mit allen Räumen ohne diese Angabe.
    fn raeume(&self, b: &Bild, key: &str, fehlt: impl Fn(&Raumwerte) -> bool) -> Vec<String> {
        let mut out = vec![key.to_owned()];
        if self.alle {
            let offen = |k: &String| b.heizung.raeume.get(k).is_none_or(&fehlt);
            let andere = b.modell.zonen.iter().map(|z| &z.key);
            out.extend(andere.filter(|k| *k != key && offen(k)).cloned());
        }
        out
    }
    pub fn temperatur_auftrag(&self, b: &Bild, key: &str) -> R<Auftrag> {
        Ok(Auftrag::Raumtemperatur {
            raeume: self.raeume(b, key, |r| r.temperatur.is_none()),
            wert: gebraucht(&self.temperatur.text, Groesse::Raumtemperatur)?,
            quelle: self.quelle()?,
        })
    }
    pub fn luft_auftrag(&self, b: &Bild, key: &str) -> R<Auftrag> {
        if self.mengen {
            let zulufttemperatur = wert_lesen(&self.zulufttemperatur.text)?;
            let aussenluft = wert_lesen(&self.luftwechsel.text)?;
            let belegt = zulufttemperatur.is_some() || aussenluft.is_some();
            return Ok(Auftrag::Luftmengen {
                raum: key.into(),
                zulufttemperatur,
                aussenluft,
                quelle: if belegt { Some(self.quelle()?) } else { None },
            });
        }
        Ok(Auftrag::Luftwechsel {
            raeume: self.raeume(b, key, |r| r.luft.is_none() && !r.unbeheizt),
            wert: gebraucht(&self.luftwechsel.text, Groesse::Luftwechsel)?,
            quelle: self.quelle()?,
        })
    }
    pub fn u_auftrag(&self, b: &Bild, key: &str) -> R<Auftrag> {
        let mut bauteile = BTreeSet::from([key.to_owned()]);
        if let Some(muster) = b.modell.teile(key).next().filter(|_| self.gleiche) {
            let art = gruppe(muster);
            for t in b.modell.zonen.iter().flat_map(|z| &z.teile) {
                let belegt = |t: &Teil| {
                    let e = b.heizung.bauteile.get(&t.key);
                    e.is_some_and(|e| e.u.is_some())
                };
                if gruppe(t) == art && ohne_aufbau(t) && !belegt(t) {
                    bauteile.insert(t.key.clone());
                }
            }
        }
        Ok(Auftrag::UWert {
            bauteile: bauteile.into_iter().collect(),
            wert: gebraucht(&self.u.text, Groesse::UWert)?,
            quelle: self.quelle()?,
        })
    }
    pub fn gegen_auftrag(&self, b: &Bild, key: &str) -> R<Auftrag> {
        let mut bauteile = BTreeSet::from([key.to_owned()]);
        if let Some(muster) = b.modell.teile(key).next().filter(|_| self.gleiche_seite) {
            for t in b.modell.zonen.iter().flat_map(|z| &z.teile) {
                let e = b.heizung.bauteile.get(&t.key);
                let belegt = e.is_some_and(|e| e.rand.is_some());
                if (t.art, t.nach) == (muster.art, muster.nach) && !belegt {
                    bauteile.insert(t.key.clone());
                }
            }
        }
        Ok(Auftrag::Gegenseite {
            bauteile: bauteile.into_iter().collect(),
            wert: gebraucht(&self.gegen.text, Groesse::Randtemperatur)?,
            quelle: self.quelle()?,
        })
    }
}
