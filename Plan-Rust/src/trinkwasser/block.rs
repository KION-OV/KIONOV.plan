//! Belegte Angaben für Warmwasser, Zirkulation, Entwässerung, Rückhaltung und
//! Versickerung. Ein [`Block`] enthält Kennwerte mit Quelle, eine Liste
//! gleichartiger Posten, Auswahlen und Bezüge. Eine [`Form`] legt fest, welche
//! Schlüssel, Einheiten und Grenzen dafür gelten.
//!
//! Die Grenzen fangen Tippfehler ab. Sie sind keine Fachwerte.
use super::{bereich, text_ok, Angabe, Quelle, R};
use crate::rechnung::{
    pruefsumme, Art, Eingabe, Rechenmodell, Rechenstand, Verfahren, Werte, Zustand,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub(crate) mod auftrag; // KI-10

/// Ein Kennwert mit fester Einheit und Eingabegrenzen.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Kennfeld {
    pub key: &'static str,
    pub name: &'static str,
    pub einheit: &'static str,
    pub min: f64,
    pub max: f64,
}
pub(crate) const fn feld(
    key: &'static str,
    name: &'static str,
    einheit: &'static str,
    min: f64,
    max: f64,
) -> Kennfeld {
    Kennfeld {
        key,
        name,
        einheit,
        min,
        max,
    }
}

pub(crate) struct Form {
    pub titel: &'static str,
    pub felder: &'static [Kennfeld],
    /// Überschrift der Postenliste und ihre Spalten. Ohne Spalten gibt es
    /// keine Liste.
    pub liste: &'static str,
    pub spalten: &'static [Kennfeld],
    /// Schlüssel und Name der Auswahlen und freien Texte.
    pub wahl: &'static [(&'static str, &'static str)],
    /// Überschrift der Bezüge, etwa auf Punkte oder Fallrohre. Leer, wenn es
    /// keine gibt.
    pub bezug: &'static str,
}
impl Form {
    fn feld(&self, key: &str) -> Option<&'static Kennfeld> {
        self.felder.iter().find(|f| f.key == key)
    }
}

/// Zeile einer Liste, etwa eine Zapfung oder eine Regendauer. Eine Quelle
/// belegt alle Werte der Zeile.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Posten {
    pub name: String,
    pub werte: BTreeMap<String, f64>,
    pub quelle: Quelle,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Block {
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub angaben: BTreeMap<String, Angabe>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub posten: Vec<Posten>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub wahl: BTreeMap<String, String>,
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    pub bezug: BTreeSet<String>,
}
impl Block {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
    pub fn wert(&self, key: &str) -> Option<f64> {
        self.angaben.get(key).map(|a| a.wert)
    }
    pub fn text(&self, key: &str) -> Option<&str> {
        self.wahl.get(key).map(String::as_str)
    }
    pub fn pruefe(&self, form: &Form, was: &str) -> R<()> {
        for (k, a) in &self.angaben {
            let f = form
                .feld(k)
                .ok_or_else(|| format!("{was} · Unbekannte Angabe {k}."))?;
            a.pruefe(f.min, f.max, &format!("{was} · {}", beschriftung(f)))?;
        }
        if self.posten.len() > 500 || self.bezug.len() > 10_000 {
            return Err(format!("{was} · Zu viele Zeilen."));
        }
        if form.spalten.is_empty() && !self.posten.is_empty() {
            return Err(format!("{was} · Hier gibt es keine Liste."));
        }
        for p in &self.posten {
            if !text_ok(&p.name, 80) {
                return Err(format!("{was} · Bezeichnung der Zeile angeben."));
            }
            let was = format!("{was} · {}", p.name);
            for k in p.werte.keys() {
                if !form.spalten.iter().any(|f| f.key == k.as_str()) {
                    return Err(format!("{was} · Unbekannte Angabe {k}."));
                }
            }
            for f in form.spalten {
                let v = p
                    .werte
                    .get(f.key)
                    .ok_or_else(|| format!("{was} · {} fehlt.", f.name))?;
                bereich(*v, f.min, f.max, &format!("{was} · {}", beschriftung(f)))?;
            }
            p.quelle.pruefe(&was)?;
        }
        for (k, t) in &self.wahl {
            let bekannt = form.wahl.iter().any(|w| w.0 == k.as_str());
            if !bekannt || !text_ok(t, 120) {
                return Err(format!("{was} · Auswahl {k} prüfen."));
            }
        }
        if form.bezug.is_empty() && !self.bezug.is_empty() {
            return Err(format!("{was} · Hier gibt es keine Bezüge."));
        }
        if self.bezug.iter().any(|b| !text_ok(b, 128)) {
            return Err(format!("{was} · Bezug prüfen."));
        }
        Ok(())
    }
}

/// Name mit Einheit, bei reinen Zahlen ohne.
pub(crate) fn beschriftung(f: &Kennfeld) -> String {
    match f.einheit {
        "1" => f.name.to_string(),
        e => format!("{} in {e}", f.name),
    }
}

/// Eingabe aufnehmen und dem Schritt zuordnen.
pub(crate) fn merke(r: &mut Rechenmodell, ein: &mut Vec<String>, key: String, e: Eingabe) {
    r.eingabe(key.clone(), e);
    ein.push(key);
}
/// Maß aus dem Modell. Der Stand ist eine Prüfsumme des Werts.
pub(crate) fn merke_mass(
    r: &mut Rechenmodell,
    ein: &mut Vec<String>,
    key: String,
    (wert, einheit): (f64, &str),
    objekt: &str,
) {
    let stand = pruefsumme(&wert);
    let e = Eingabe::neu(Art::Geometrie, wert, einheit, objekt, &stand[..16]);
    merke(r, ein, key, e);
}
/// Genannte Kennwerte eines Blocks als `basis/schluessel`. Was fehlt, bleibt
/// weg. Das Verfahren meldet es dann mit Namen.
pub(crate) fn merke_angaben(
    r: &mut Rechenmodell,
    ein: &mut Vec<String>,
    basis: &str,
    (was, block, form): (&str, Option<&Block>, &Form),
    keys: &[&str],
) {
    let Some(b) = block else {
        return;
    };
    for k in keys {
        if let (Some(a), Some(f)) = (b.angaben.get(*k), form.feld(k)) {
            let objekt = format!("{was}/{}", f.name);
            let e = Eingabe::neu(Art::Kennwert, a.wert, f.einheit, &objekt, &a.quelle.kurz());
            merke(r, ein, format!("{basis}/{k}"), e);
        }
    }
}
/// Alle Posten eines Blocks als `basis/pNNN/schluessel`.
pub(crate) fn merke_posten(
    r: &mut Rechenmodell,
    ein: &mut Vec<String>,
    basis: &str,
    (was, block, form): (&str, &Block, &Form),
) {
    for (i, p) in block.posten.iter().enumerate() {
        for f in form.spalten {
            if let Some(v) = p.werte.get(f.key) {
                let objekt = format!("{was}/{}/{}", p.name, f.name);
                let e = Eingabe::neu(Art::Kennwert, *v, f.einheit, &objekt, &p.quelle.kurz());
                merke(r, ein, format!("{basis}/p{i:03}/{}", f.key), e);
            }
        }
    }
}

/// Wert lesen oder sein Fehlen beim Namen nennen.
pub(crate) fn pflicht(w: &Werte, key: &str, einheit: &str, was: &str) -> R<f64> {
    w.optional(key, einheit)?
        .ok_or_else(|| format!("{was} fehlt. Wert mit Quelle eintragen."))
}
/// Alle Schlüssel vor dieser Endung, in fester Reihenfolge.
pub(crate) fn vor(w: &Werte, endung: &str) -> Vec<String> {
    w.schluessel()
        .filter_map(|k| k.strip_suffix(endung))
        .map(String::from)
        .collect()
}

/// Neuer Rechenstand mit allen rechenbaren Schritten.
pub(crate) fn rechne(m: Rechenmodell, verfahren: &[Verfahren]) -> R<Rechenstand> {
    let mut s = Rechenstand::default();
    s.uebernehme(m)?;
    s.rechne(verfahren)?;
    Ok(s)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Stufe {
    /// Eine Angabe fehlt, das Ergebnis ist ungeklärt.
    Offen,
    /// Gerechnet, aber eine Vorgabe ist nicht eingehalten.
    Warnung,
    Hinweis,
}
impl Stufe {
    pub fn name(self) -> &'static str {
        match self {
            Self::Offen => "Offen",
            Self::Warnung => "Prüfen",
            Self::Hinweis => "Hinweis",
        }
    }
}

/// Befund mit Grund. `ort` ist die Nummer des Netzpunkts oder der Strecke.
/// Beide teilen sich im Leitungsnetz einen Nummernkreis.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Meldung {
    pub stufe: Stufe,
    pub ort: Option<u32>,
    pub text: String,
}
impl Meldung {
    pub fn neu(stufe: Stufe, ort: Option<u32>, text: impl Into<String>) -> Self {
        Self {
            stufe,
            ort,
            text: text.into(),
        }
    }
}

/// Fehler und Warnungen aller Schritte. Folgefehler entfallen. Schrittnamen
/// wie `name_12` gehören zum Netzteil 12.
pub(crate) fn meldungen(s: &Rechenstand) -> Vec<Meldung> {
    let mut out: Vec<Meldung> = Vec::new();
    // Dieselbe fehlende Angabe betrifft oft viele Strecken.
    let mut melde = |m: Meldung| {
        if !out.iter().any(|x| x.text == m.text) {
            out.push(m);
        }
    };
    for (k, e) in &s.ergebnisse {
        let ort: Option<u32> = k.rsplit_once('_').and_then(|(_, n)| n.parse().ok());
        match &e.zustand {
            Zustand::Fehler { meldung } if !meldung.starts_with("Vorstufe ") => {
                melde(Meldung::neu(Stufe::Offen, ort, meldung.clone()));
            }
            Zustand::Gueltig => {
                for t in e.lauf.iter().flat_map(|l| &l.warnungen) {
                    melde(Meldung::neu(Stufe::Warnung, ort, t.clone()));
                }
            }
            _ => {}
        }
    }
    ordne(&mut out);
    out
}
/// Offenes zuerst, danach nach Netzteil.
pub(crate) fn ordne(liste: &mut [Meldung]) {
    liste.sort_by_key(|m| (m.stufe, m.ort));
}
