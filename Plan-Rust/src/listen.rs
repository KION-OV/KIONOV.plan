//! PLN-08 · Listen und Raumbuch auf einer gemeinsamen Grundlage.
//!
//! Räume, Türen, Fenster und Bauteile stehen in derselben [`Zeile`]. Sie trägt
//! die dauerhafte Kennung, die Bezugsgeometrie, den Bauzustand und zu jeder
//! Menge den Rechenweg mit Abzügen. Gelesen wird sie bei jeder Änderung neu
//! aus dem Modell. Gespeichert ist davon nichts.
//!
//! Das Modul misst Räume und ordnet zu. Alles andere kommt von dort, wo es
//! schon gerechnet wird: Öffnungen aus `tuer::liste`, Bauteile aus
//! `mitrechnung::mengenliste`, der Umbau aus `phasen::vergleich`.
use crate::{
    ausgabe::Meta,
    detail::Book,
    kern::{Doc, Pt},
    mitrechnung::mengenliste::{Einheit, Zustand},
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub(crate) mod auftrag;
mod bauteil;
pub(crate) mod blatt;
mod fachauftrag;
pub(crate) mod fenster;
mod grundlage;
mod oeffnung;
mod raum;
mod tabelle;
#[cfg(test)]
mod tests;

pub(crate) use blatt::Blattliste;
pub(crate) use fachauftrag::FACHAUFTRAG;
pub(crate) use fenster::Werkzeug;
pub(crate) use tabelle::Spalte;

/// Welche Liste. Die Reihenfolge ist die der Reiter.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Art {
    #[default]
    Raum,
    Tuer,
    Fenster,
    Bauteil,
}
impl Art {
    pub const ALLE: [Self; 4] = [Self::Raum, Self::Tuer, Self::Fenster, Self::Bauteil];
    pub fn titel(self, m: &Meta) -> &'static str {
        match self {
            Self::Raum => m.t("Raumbuch", "Elenco vani", "Room book", "Livre des locaux"),
            Self::Tuer => m.t("Türliste", "Elenco porte", "Door schedule", "Tableau des portes"),
            Self::Fenster => m.t("Fensterliste", "Elenco finestre", "Window schedule", "Tableau des fenêtres"),
            Self::Bauteil => m.t("Bauteilliste", "Elenco elementi", "Element schedule", "Liste des éléments"),
        }
    }
}

/// Auswahl nach Bauzustand.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Sicht {
    /// Was nach dem Umbau da ist.
    #[default]
    Endstand,
    /// Was vor dem Umbau da war.
    Bestand,
    Rueckbau,
    Neubau,
}
impl Sicht {
    pub const ALLE: [Self; 4] = [Self::Endstand, Self::Bestand, Self::Rueckbau, Self::Neubau];
    pub fn titel(self, m: &Meta) -> &'static str {
        match self {
            Self::Endstand => m.t("Endstand", "Stato finale", "Final state", "État final"),
            Self::Bestand => m.t("Bestand", "Esistente", "Existing", "Existant"),
            Self::Rueckbau => m.t("Rückbau", "Demolizione", "Demolition", "Démolition"),
            Self::Neubau => m.t("Neubau", "Nuovo", "New", "Neuf"),
        }
    }
    pub fn zeigt(self, z: Zustand) -> bool {
        match self {
            Self::Endstand => z != Zustand::Rueckbau,
            Self::Bestand => matches!(z, Zustand::Bestand | Zustand::Rueckbau),
            Self::Rueckbau => z == Zustand::Rueckbau,
            Self::Neubau => z == Zustand::Neubau,
        }
    }
}

/// Was der Umbau mit der Zeile macht.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Vorgang {
    /// Ohne festgehaltenen Bestand gibt es keinen Umbau.
    #[default]
    Keiner,
    Bleibt,
    Geaendert,
    Ersetzt,
    Umgebaut,
    Entfaellt,
    Neu,
    /// Im Bestand nicht festgehalten.
    Offen,
}
impl Vorgang {
    pub fn titel(self, m: &Meta) -> &'static str {
        match self {
            Self::Keiner => "–",
            Self::Bleibt => m.t("bleibt", "resta", "remains", "conservé"),
            Self::Geaendert => m.t("geändert", "modificato", "changed", "modifié"),
            Self::Ersetzt => m.t("ersetzt", "sostituito", "replaced", "remplacé"),
            Self::Umgebaut => m.t("umgebaut", "trasformato", "converted", "transformé"),
            Self::Entfaellt => m.t("entfällt", "rimosso", "removed", "supprimé"),
            Self::Neu => m.t("neu", "nuovo", "new", "nouveau"),
            Self::Offen => m.t("offen", "da definire", "open", "ouvert"),
        }
    }
}

/// Bezugsgeometrie im Grundriss des Geschosses, in Metern.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) enum Bezug {
    /// Achse einer Wand oder Öffnung.
    Strecke(Pt, Pt),
    Flaeche(Vec<Pt>),
    /// Kein eigener Umriss im Grundriss.
    #[default]
    Keiner,
}
impl Bezug {
    pub fn mitte(&self) -> Option<Pt> {
        match self {
            Self::Strecke(a, b) => Some((*a + *b) * 0.5),
            Self::Flaeche(p) if !p.is_empty() => {
                Some(p.iter().fold(Pt::new(0., 0.), |s, q| s + *q) * (1. / p.len() as f64))
            }
            _ => None,
        }
    }
}

/// Einzelner Abzug, damit ein Leistungsverzeichnis später übermessen kann.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Abzug {
    pub text: String,
    pub wert: f64,
    /// Nummer der abgezogenen Öffnung im Geschoss.
    pub objekt: Option<u32>,
}
/// Eine Menge mit Herleitung. Ohne `wert` steht in `offen` der Grund.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Menge {
    pub wert: Option<f64>,
    pub einheit: Einheit,
    /// Menge vor den Abzügen, wenn es welche gibt.
    pub brutto: Option<f64>,
    pub abzuege: Vec<Abzug>,
    pub herleitung: String,
    pub offen: Option<String>,
}
impl Menge {
    pub fn neu(wert: f64, einheit: Einheit, herleitung: impl Into<String>) -> Self {
        Self { wert: Some(wert), einheit, brutto: None, abzuege: Vec::new(), herleitung: herleitung.into(), offen: None }
    }
    /// `brutto` ohne die Abzüge.
    pub fn mit_abzug(brutto: f64, abzuege: Vec<Abzug>, einheit: Einheit, herleitung: impl Into<String>) -> Self {
        let weg: f64 = abzuege.iter().map(|a| a.wert).sum();
        let mut m = Self::neu((brutto - weg).max(0.), einheit, herleitung);
        if !abzuege.is_empty() {
            m.brutto = Some(brutto);
            m.abzuege = abzuege;
        }
        m
    }
    pub fn fehlt(einheit: Einheit, grund: impl Into<String>) -> Self {
        Self { wert: None, offen: Some(grund.into()), ..Self::neu(0., einheit, "") }
    }
}

/// Eine Zeile einer Liste.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Zeile {
    pub art: Art,
    /// Geschoss im Entwurf. Fehlt bei Teilen eines entfallenen Geschosses.
    pub geschoss: Option<usize>,
    /// Dauerhafte Kennung des Bauteils im Projekt.
    pub schluessel: String,
    /// Teil des Bauteils, etwa eine Schicht. Leer, wenn die Zeile das ganze
    /// Bauteil meint.
    pub teil: String,
    pub nummer: String,
    pub titel: String,
    /// Nummer im heutigen Grundriss. Fehlt, wenn es dort kein Objekt gibt.
    pub objekt: Option<u32>,
    pub bezug: Bezug,
    pub zustand: Zustand,
    pub vorgang: Vorgang,
    /// Kennung der ersetzten oder ersetzenden Öffnung.
    pub gegenstueck: Option<String>,
    pub angaben: BTreeMap<Spalte, String>,
    pub mengen: BTreeMap<Spalte, Menge>,
    pub hinweise: Vec<String>,
}
impl Zeile {
    fn neu(art: Art, geschoss: Option<usize>, schluessel: impl Into<String>) -> Self {
        Self {
            art,
            geschoss,
            schluessel: schluessel.into(),
            teil: String::new(),
            nummer: String::new(),
            titel: String::new(),
            objekt: None,
            bezug: Bezug::Keiner,
            zustand: Zustand::Neubau,
            vorgang: Vorgang::Keiner,
            gegenstueck: None,
            angaben: BTreeMap::new(),
            mengen: BTreeMap::new(),
            hinweise: Vec::new(),
        }
    }
    /// Leere Angaben bleiben offen.
    fn setzen(&mut self, spalte: Spalte, text: impl Into<String>) {
        let text = text.into();
        if !text.trim().is_empty() {
            self.angaben.insert(spalte, text);
        }
    }
    /// Auswahl, die eine Änderung am Bauteil übersteht. Alter und neuer Stand
    /// desselben Bauteils sind zwei Zeilen.
    pub fn marke(&self) -> (String, String, bool) {
        (self.schluessel.clone(), self.teil.clone(), self.zustand == Zustand::Rueckbau)
    }
}

/// Alle Zeilen einer Liste, von unten nach oben und im Geschoss nach Nummer.
pub(crate) fn zeilen(doc: &Doc, book: &Book, art: Art) -> Vec<Zeile> {
    let mut out = match art {
        Art::Raum => raum::zeilen(&grundlage::Stand::lesen(doc, book)),
        Art::Tuer | Art::Fenster => oeffnung::zeilen(&grundlage::Stand::lesen(doc, book), art),
        Art::Bauteil => bauteil::zeilen(doc, book),
    };
    ordnen(&mut out, art);
    out
}
fn ordnen(out: &mut [Zeile], art: Art) {
    let rueck = |z: &Zeile| z.zustand == Zustand::Rueckbau;
    if art == Art::Bauteil {
        // Schichten eines Bauteils bleiben beieinander.
        out.sort_by_key(|z| (z.geschoss, rueck(z)));
    } else {
        out.sort_by(|a, b| {
            (a.geschoss, natuerlich(&a.nummer), rueck(a)).cmp(&(b.geschoss, natuerlich(&b.nummer), rueck(b)))
        });
    }
}

/// Zeilen einer Sicht. Ohne Geschoss alle.
pub(crate) fn auswahl(zeilen: &[Zeile], sicht: Sicht, geschoss: Option<usize>) -> Vec<&Zeile> {
    zeilen.iter().filter(|z| sicht.zeigt(z.zustand) && (geschoss.is_none() || z.geschoss == geschoss)).collect()
}

/// „F-9“ steht vor „F-10“.
fn natuerlich(text: &str) -> Vec<(u64, String)> {
    let mut out = Vec::new();
    let (mut zahl, mut wort) = (String::new(), String::new());
    for c in text.chars() {
        if c.is_ascii_digit() {
            if !wort.is_empty() {
                out.push((0, std::mem::take(&mut wort)));
            }
            zahl.push(c);
        } else {
            if !zahl.is_empty() {
                out.push((zahl.parse().unwrap_or(u64::MAX), String::new()));
                zahl.clear();
            }
            wort.push(c);
        }
    }
    if !zahl.is_empty() {
        out.push((zahl.parse().unwrap_or(u64::MAX), String::new()));
    }
    if !wort.is_empty() {
        out.push((0, wort));
    }
    out
}

/// Zahlen je Bauzustand, für Fenster und KI-Agent.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub(crate) struct Bilanz {
    pub bestand: usize,
    pub rueckbau: usize,
    pub neubau: usize,
    pub endstand: usize,
    /// Paare aus alter und neuer Öffnung gleicher Art.
    pub ersetzt: usize,
    pub umgebaut: usize,
    pub geaendert: usize,
    pub entfaellt: usize,
    pub neu: usize,
}
pub(crate) fn bilanz(zeilen: &[Zeile], geschoss: Option<usize>) -> Bilanz {
    let zahl = |s: Sicht| auswahl(zeilen, s, geschoss).len();
    let vorgang = |s: Sicht, v: Vorgang| auswahl(zeilen, s, geschoss).iter().filter(|z| z.vorgang == v).count();
    Bilanz {
        bestand: zahl(Sicht::Bestand),
        rueckbau: zahl(Sicht::Rueckbau),
        neubau: zahl(Sicht::Neubau),
        endstand: zahl(Sicht::Endstand),
        ersetzt: vorgang(Sicht::Neubau, Vorgang::Ersetzt),
        umgebaut: vorgang(Sicht::Neubau, Vorgang::Umgebaut),
        geaendert: vorgang(Sicht::Neubau, Vorgang::Geaendert),
        entfaellt: vorgang(Sicht::Rueckbau, Vorgang::Entfaellt),
        neu: vorgang(Sicht::Neubau, Vorgang::Neu),
    }
}
