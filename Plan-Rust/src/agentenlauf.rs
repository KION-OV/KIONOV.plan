//! KI-15 · Koordinator für Agenten im Hintergrund.
//!
//! Eine [`Arbeitsquelle`] nennt, was offen ist. Der Koordinator ordnet die
//! Aufgaben nach Abhängigkeit und Wirkung auf die Pläne und gibt sie an die
//! zuständige [`Fachrolle`]. Gearbeitet wird auf einer Kopie des Projekts, nie
//! am Projekt selbst. Jeder Vorschlag merkt sich, was er gelesen hat, und
//! durchläuft einen eigenen Prüfschritt. Erst dann kommt er in die Mappe. Dort
//! entscheidet eine Person. Übernommen wird mit denselben Fachoperationen wie
//! von Hand, eine Gruppe als ein Schritt im Verlauf.
//!
//! Die Regeln für alle Rollen stehen in `Plan-Rust/Agenten.md`.

mod werkplan;
mod bilder;
pub(crate) mod folge;
mod ortung;
mod trasse;
mod wirkung;
mod wirkung_kosten;
pub(crate) mod fenster;
mod konstruktion;
mod koordinator;
mod lauf;
mod mappe;
mod pruefung;
#[cfg(test)]
mod tests;
mod warteschlange;

pub(crate) use koordinator::Agentenlauf;
pub(crate) use lauf::Halt;

use crate::{
    app::Plan,
    kern::Doc,
    mitrechnung::{
        kosten::{katalog::Katalog, rolle::Preislage},
        Abbruch, Modellstand,
    },
    rahmen::agent::Zeile,
};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{Arc, OnceLock},
};

type R<T> = Result<T, String>;

/// Dieselbe Aufgabe läuft höchstens so oft. Danach wartet sie als offene Frage.
const LAEUFE: u32 = 2;

/// Werte, die eine Aufgabe gelesen hat, mit lesbarem Namen. Nur wenn sich genau
/// diese ändern, entfällt ihr Vorschlag.
pub(crate) type Gelesen = BTreeMap<String, String>;

/// Eintrag im Rollenverzeichnis.
pub(crate) struct Rolle {
    /// Name, unter dem die Offenliste eine Aufgabe zuordnet.
    pub name: &'static str,
    pub titel: &'static str,
    pub zustaendig: &'static str,
    /// Wonach die Rolle arbeitet und was sie Personen überlässt.
    pub regeln: &'static str,
    /// Fachaufträge, die ein Vorschlag dieser Rolle enthalten darf.
    pub fachauftraege: &'static [&'static str],
    /// Bereiche im Projektbuch, die sich durch einen Vorschlag ändern dürfen.
    pub felder: &'static [&'static str],
    /// Ob ein Vorschlag Wände und Öffnungen ändern darf.
    pub zeichnung: bool,
    /// Welche Antwort die Rolle vom Sprachmodell erwartet.
    pub antwortform: &'static str,
}

/// Rollen, die in der App arbeiten.
pub(crate) fn verzeichnis() -> Vec<Arc<dyn Fachrolle>> {
    let mut rollen: Vec<Arc<dyn Fachrolle>> = vec![Arc::new(crate::mitrechnung::kosten::rolle::Kosten), Arc::new(konstruktion::Konstruktion)];
    rollen.extend(werkplan::rollen());
    rollen
}
/// Die Offenliste verknüpft die fachlichen Gruppen mit ihren Voraussetzungen.
fn arbeitsquellen() -> Vec<Arc<dyn Arbeitsquelle>> {
    vec![Arc::new(werkplan::Quelle)]
}

/// Ein offener Punkt, den eine Rolle bearbeiten kann.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Aufgabe {
    pub schluessel: String,
    /// Name aus dem Rollenverzeichnis.
    pub rolle: String,
    /// Geschoss und Bauteilnummer für den Sprung in den Plan.
    pub ziel: Option<(usize, u32)>,
    pub was: String,
    /// Schlüssel, die vorher erledigt sein müssen.
    pub abhaengig_von: Vec<String>,
    /// Ohne diese Angabe lässt sich ein Planblatt nicht ausgeben.
    pub sperrt_blatt: bool,
}

/// Liefert die offenen Aufgaben zu einem Projektstand. Was nicht mehr in der
/// Liste steht, gilt als erledigt.
pub(crate) trait Arbeitsquelle: Send + Sync {
    fn aufgaben(&self, l: &Lage, h: &Halt) -> R<Vec<Aufgabe>>;
}

/// Arbeitsweise einer Rolle. Alle Aufrufe laufen abseits der Oberfläche.
pub(crate) trait Fachrolle: Send + Sync {
    fn rolle(&self) -> &'static Rolle;
    /// Was die Aufgabe liest, einschließlich des Bezugsbauteils eines früheren
    /// Vorschlags. `None`, wenn die Rolle hier nichts tun kann.
    fn gelesen(&self, l: &Lage, a: &Aufgabe, bezug: Option<u32>) -> R<Option<Gelesen>>;
    /// Löst die Aufgabe nach Regeln oder bereitet eine Anfrage vor. `hinweis`
    /// nennt, woran der vorige Lauf gescheitert ist.
    fn arbeiten(&self, l: &Lage, a: &Aufgabe, hinweis: Option<&str>, h: &Halt) -> R<Arbeit>;
    /// Macht aus den Antworten des Sprachmodells einen Vorschlag.
    fn auswerten(&self, l: &Lage, a: &Aufgabe, antworten: &[String], h: &Halt) -> R<Vorschlag>;
}

pub(crate) enum Arbeit {
    Vorschlag(Vorschlag),
    /// Anfragen, die nacheinander an das gewählte Sprachmodell gehen.
    Anfragen(Vec<Anfrage>),
    /// Das kann nur eine Person klären.
    #[allow(dead_code)]
    Frage(String),
}

/// Vollständige Anfrage mit Anweisung, Angaben und Antwortformat. Das Modell
/// setzt erst der Weg ein.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Anfrage(pub Value);
impl Anfrage {
    fn json(&self, modell: &str) -> Value {
        let mut v = self.0.clone();
        v["model"] = modell.into();
        v
    }
}

/// Worauf sich ein Vorschlag stützt.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Beleg {
    Quelle(String),
    Annahme(String),
    Wirkung(wirkung::Wirkung),
}

pub(crate) type Operation = Arc<dyn Fn(&mut Plan) -> R<String> + Send + Sync>;
/// Ein Teil eines Vorschlags. Beide Wege führen über vorhandene Fachoperationen.
#[derive(Clone)]
pub(crate) enum Schritt {
    /// Auftrag aus dem Verzeichnis der Fachaufträge.
    #[allow(dead_code)]
    Fachauftrag { name: &'static str, json: String },
    /// Fachoperation mit bereits geprüften Angaben.
    Operation(Operation),
    Trasse(trasse::Trasse),
}

#[derive(Clone)]
pub(crate) struct Vorschlag {
    pub bilder: bilder::Bilder,
    pub titel: String,
    /// Vorschläge mit derselben Gruppe werden zusammen angeboten.
    pub gruppe: String,
    pub grund: String,
    pub belege: Vec<Beleg>,
    /// Was die Person vor der Übernahme klären muss.
    pub fragen: Vec<String>,
    pub zeilen: Vec<Zeile>,
    pub schritte: Vec<Schritt>,
    /// Weiteres Bauteil, dessen Werte eingeflossen sind.
    pub bezug: Option<u32>,
    /// Öffnet den Vorschlag im passenden Editor.
    pub aendern: Option<Arc<dyn Fn(&mut Plan) -> R<()> + Send + Sync>>,
}

/// Kopie des Projekts, auf der alle Rollen arbeiten.
pub(crate) struct Lage {
    pub stand: Modellstand,
    /// Bauteile, an denen in der Detailprüfung schon gearbeitet wird.
    pub belegt: BTreeSet<u32>,
    pub katalog: Option<Arc<Katalog>>,
    offen: Arc<crate::offenliste::Liste>,
    werkplan: bool,
    ortungen: OnceLock<ortung::Bedarf>,
    vorlagen: OnceLock<werkplan::Vorlagen>,
    preise: OnceLock<R<Preislage>>,
}
impl Lage {
    pub(crate) fn neu(stand: Modellstand, belegt: BTreeSet<u32>) -> Self {
        let katalog = crate::mitrechnung::kosten::katalog::fuer(&stand.book);
        Self { stand, belegt, katalog, offen: Arc::default(), werkplan: false, ortungen:OnceLock::new(), vorlagen: OnceLock::new(), preise: OnceLock::new() }
    }
    /// Baukosten und Preislücken, einmal je Kopie gerechnet.
    pub(crate) fn preise(&self, halt: &Abbruch) -> R<&Preislage> {
        self.preise
            .get_or_init(|| Preislage::rechnen(&self.stand, self.katalog.as_deref(), halt))
            .as_ref()
            .map_err(Clone::clone)
    }
    pub(crate) fn plan(&self, id: u32) -> &Doc {
        self.stand.book.plan(&self.stand.doc, id)
    }
}

/// Geänderte Werte in einem Satz, etwa „Wandhöhe 2.600 mm → 2.800 mm“.
fn unterschied(alt: &Gelesen, neu: &Gelesen) -> String {
    let namen: BTreeSet<&String> = alt.keys().chain(neu.keys()).collect();
    let mut teile = Vec::new();
    for n in namen {
        match (alt.get(n), neu.get(n)) {
            (a, b) if a == b => {}
            (Some(a), Some(b)) if a.chars().count() <= 40 && b.chars().count() <= 40 => {
                teile.push(format!("{n} {a} → {b}"))
            }
            _ => teile.push(format!("{n} geändert")),
        }
    }
    // Lange Werte sagen neben einem genannten Maß nichts Neues.
    if teile.iter().any(|t| t.contains('→')) {
        teile.retain(|t| t.contains('→'));
    }
    let mehr = teile.len().saturating_sub(3);
    teile.truncate(3);
    let mut text = teile.join(", ");
    if mehr > 0 {
        text.push_str(&format!(" und {mehr} weitere"));
    }
    text
}
