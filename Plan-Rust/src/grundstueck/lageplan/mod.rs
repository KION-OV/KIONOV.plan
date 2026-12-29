//! LAND-12 · Lageplan, Absteckung und Übergabe.
//!
//! Lageplan, Höhenkoten, Schnitte, Absteckpunkte und Mengen entstehen aus
//! einem [`Lagebild`]. Es wird immer aus dem aktuellen Projekt abgeleitet und
//! nie gespeichert. Gespeichert sind nur eigene Schnittlinien, eigene Punkte
//! und festgehaltene Planstände. Ein Planstand trägt je Teil eine Prüfsumme.
//! Daran erkennt PLAN, was sich seit der Übergabe geändert hat.
//!
//! Alle Änderungen laufen über [`Vorgang`], gleich ob von Hand oder vom
//! KI-Agenten, und sind je ein Schritt im Änderungsverlauf.
use super::{de, sauber};
use crate::app::Plan;
use crate::detail::Book;
use crate::gelaende::erdarbeit::hanghaus::formen::lageplan::Netz;
use crate::kern::{Doc, Pt};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub(crate) mod absteckung;
pub(crate) mod beispiel;
pub(crate) mod blatt;
mod dxf;
pub(crate) mod fachauftrag;
mod landxml;
pub(crate) mod lagebild;
pub(crate) mod rahmen;
pub(crate) mod schnitt;
pub(crate) mod stand;
#[cfg(test)]
mod tests;
pub(crate) mod umfang;

pub(crate) use lagebild::{lagebild, Lagebild};
pub(crate) use umfang::Ausgabe;

type R<T> = Result<T, String>;

pub(crate) const MAX_SCHNITTE: usize = 12;
pub(crate) const MAX_PUNKTE: usize = 200;
pub(crate) const MAX_STAENDE: usize = 12;

/// Eigene Schnittlinie durch das Gelände, lokale Meter.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Schnittlinie {
    pub name: String,
    pub von: [f64; 2],
    pub bis: [f64; 2],
}
/// Eigener Absteckpunkt, lokale Meter. Ohne Höhe bleibt sie offen.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Eigenpunkt {
    pub name: String,
    pub ort: [f64; 2],
    /// Absolute Höhe in Metern.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hoehe: Option<f64>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Lageplan {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub schnitte: Vec<Schnittlinie>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub punkte: Vec<Eigenpunkt>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub staende: Vec<stand::Stand>,
}

/// Gemeinsame Fachoperation für Oberfläche und Agenten.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case", tag = "vorgang", deny_unknown_fields)]
pub(crate) enum Vorgang {
    /// Hält den aktuellen Stand als übergebenen Plan fest.
    StandFesthalten { name: String },
    StandEntfernen { name: String },
    /// Legt eine Schnittlinie an oder ersetzt die gleichnamige.
    SchnittSetzen { name: String, von: [f64; 2], bis: [f64; 2] },
    SchnittEntfernen { name: String },
    /// Legt einen Absteckpunkt an oder ersetzt den gleichnamigen.
    PunktSetzen {
        name: String,
        ort: [f64; 2],
        #[serde(default)]
        hoehe: Option<f64>,
    },
    PunktEntfernen { name: String },
}

fn name_ok(t: &str, was: &str) -> R<()> {
    let n = t.chars().count();
    if t.trim() != t || !(1..=24).contains(&n) || t.chars().any(|c| c.is_control() || matches!(c, ';' | '"')) {
        return Err(format!("{was}: Einen Namen mit 1 bis 24 Zeichen ohne Semikolon angeben."));
    }
    Ok(())
}
fn ort_ok(p: [f64; 2]) -> bool {
    p.iter().all(|v| v.is_finite() && v.abs() <= 1e5)
}
fn einmalig<'a>(namen: impl Iterator<Item = &'a str>, was: &str) -> R<()> {
    let mut da = BTreeSet::new();
    for n in namen {
        name_ok(n, was)?;
        if !da.insert(n.to_lowercase()) {
            return Err(format!("{was} „{n}“ ist doppelt vorhanden."));
        }
    }
    Ok(())
}
/// Ersetzt den gleichnamigen Eintrag oder hängt an.
fn setzen<T: PartialEq>(v: &mut Vec<T>, neu: T, name: impl Fn(&T) -> &str) -> R<&'static str> {
    let k = name(&neu).to_lowercase();
    match v.iter().position(|a| name(a).to_lowercase() == k) {
        Some(i) if v[i] == neu => Err("Der Eintrag ändert nichts.".into()),
        Some(i) => {
            v[i] = neu;
            Ok("geändert")
        }
        None => {
            v.push(neu);
            Ok("angelegt")
        }
    }
}
fn entfernen<T>(v: &mut Vec<T>, k: &str, was: &str, name: impl Fn(&T) -> &str) -> R<()> {
    let i = v.iter().position(|a| name(a) == k).ok_or_else(|| format!("{was} „{k}“ ist nicht vorhanden."))?;
    v.remove(i);
    Ok(())
}

impl Lageplan {
    pub(crate) fn ist_leer(&self) -> bool {
        *self == Self::default()
    }
    pub(crate) fn validate(&self) -> R<()> {
        if self.schnitte.len() > MAX_SCHNITTE || self.punkte.len() > MAX_PUNKTE || self.staende.len() > MAX_STAENDE {
            return Err(format!(
                "Höchstens {MAX_SCHNITTE} eigene Schnitte, {MAX_PUNKTE} eigene Punkte und {MAX_STAENDE} Planstände."
            ));
        }
        einmalig(self.schnitte.iter().map(|s| s.name.as_str()), "Schnitt")?;
        einmalig(self.punkte.iter().map(|s| s.name.as_str()), "Absteckpunkt")?;
        einmalig(self.staende.iter().map(|s| s.name.as_str()), "Planstand")?;
        for s in &self.schnitte {
            if schnitt::AUTOMATISCH.iter().any(|a| a.eq_ignore_ascii_case(&s.name)) {
                return Err(format!("„{}“ ist für den automatischen Schnitt vergeben. Einen anderen Namen wählen.", s.name));
            }
            if !ort_ok(s.von) || !ort_ok(s.bis) || (s.von[0] - s.bis[0]).hypot(s.von[1] - s.bis[1]) < 0.5 {
                return Err(format!("Schnitt {}: Anfang und Ende mit mindestens 0,5 m Abstand angeben.", s.name));
            }
        }
        for p in &self.punkte {
            if !p.name.is_ascii() {
                return Err(format!("Absteckpunkt {}: Nur Zeichen ohne Umlaute verwenden, damit jedes Vermessungsgerät die Nummer liest.", p.name));
            }
            if !ort_ok(p.ort) || p.hoehe.is_some_and(|h| !h.is_finite() || h.abs() > 1e4) {
                return Err(format!("Absteckpunkt {}: Lage in lokalen Metern und Höhe in Metern prüfen.", p.name));
            }
        }
        self.staende.iter().try_for_each(|s| s.validate())
    }
    /// Führt einen Vorgang auf einer Kopie aus. `datum` ist der Tag, an dem ein
    /// Stand festgehalten wird.
    pub(crate) fn anwenden(&self, doc: &Doc, book: &Book, v: &Vorgang, datum: &str) -> R<(Self, String)> {
        let mut n = self.clone();
        let text = match v {
            Vorgang::StandFesthalten { name } => {
                let name = sauber(name, 25);
                let l = lagebild(doc, book)?;
                if n.staende.iter().any(|s| s.name.to_lowercase() == name.to_lowercase()) {
                    return Err(format!("Der Planstand „{name}“ ist schon vergeben. Übergebene Stände bleiben unverändert."));
                }
                let s = stand::Stand::aus(&l, &name, datum)?;
                let t = format!("Planstand „{name}“ mit {} Absteckpunkten festgehalten.", s.punkte.len());
                n.staende.push(s);
                t
            }
            Vorgang::StandEntfernen { name } => {
                entfernen(&mut n.staende, name, "Der Planstand", |s| &s.name)?;
                format!("Planstand „{name}“ entfernt.")
            }
            Vorgang::SchnittSetzen { name, von, bis } => {
                let s = Schnittlinie { name: sauber(name, 25), von: *von, bis: *bis };
                let t = format!("Schnitt „{}“", s.name);
                let was = setzen(&mut n.schnitte, s, |s| &s.name)?;
                format!("{t} {was}.")
            }
            Vorgang::SchnittEntfernen { name } => {
                entfernen(&mut n.schnitte, name, "Der Schnitt", |s| &s.name)?;
                format!("Schnitt „{name}“ entfernt.")
            }
            Vorgang::PunktSetzen { name, ort, hoehe } => {
                let p = Eigenpunkt { name: sauber(name, 25), ort: *ort, hoehe: *hoehe };
                let t = format!(
                    "Absteckpunkt „{}“ bei {} / {}, Höhe {}",
                    p.name,
                    de(ort[0], 3),
                    de(ort[1], 3),
                    hoehe.map_or("offen".into(), |h| format!("{} m", de(h, 3)))
                );
                let was = setzen(&mut n.punkte, p, |s| &s.name)?;
                format!("{t}, {was}.")
            }
            Vorgang::PunktEntfernen { name } => {
                entfernen(&mut n.punkte, name, "Der Absteckpunkt", |s| &s.name)?;
                format!("Absteckpunkt „{name}“ entfernt.")
            }
        };
        n.validate()?;
        if matches!(v, Vorgang::PunktSetzen { .. }) {
            // Eigene Nummern dürfen keinen abgeleiteten Punkt verdecken.
            let mut b = book.clone();
            b.site.lageplan = n.clone();
            lagebild(doc, &b)?.nummern_pruefen()?;
        }
        Ok((n, text))
    }
}

impl Plan {
    /// Gemeinsamer Weg für Oberfläche und Agenten, ein Rücknahmeschritt.
    pub(crate) fn lageplan_anwenden(&mut self, v: &Vorgang) -> R<String> {
        let (neu, text) = self.book.site.lageplan.anwenden(&self.doc, &self.book, v, &crate::ausgabe::calendar())?;
        let mut b = self.book.clone();
        b.site.lageplan = neu;
        b.site.validate()?;
        self.try_commit_all(self.doc.clone(), b, false)?;
        Ok(text)
    }
}
