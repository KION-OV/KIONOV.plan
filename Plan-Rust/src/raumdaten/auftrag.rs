//! BIM-27 · Fachoperation für das Raumbuch. Das Raumbuchfenster, der KI-Agent
//! und die Referenzgebäude setzen Namen und Nutzung über denselben Auftrag.
//! Er wird vollständig geprüft, bevor der Projektstand wechselt, und ist ein
//! Schritt im Verlauf (Strg+Z). Ein Fehler in einer Angabe verwirft alle.
use super::{places_auf, Info, Place, Record, RoomBook, Status};
use crate::{
    app::Plan,
    detail::Book,
    kern::{Doc, Pt},
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};

type R<T> = Result<T, String>;

/// Welcher Raum gemeint ist.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Bezug {
    /// Raum, in dem dieser Punkt des Grundrisses liegt.
    Punkt(Pt),
    /// Raumnummer im Stempel, etwa „R 01“ vor der ersten Benennung.
    Nummer(String),
    /// Dauerhafter Schlüssel aus dem Raumbuch.
    Schluessel(String),
}

/// Angaben zu einem Raum. Was fehlt, bleibt wie im Projekt.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Angabe {
    pub geschoss: usize,
    pub raum: Bezug,
    /// Schlüssel eines Stempels ohne Raum, dessen Angaben hierher gehören.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bisher: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nummer: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nutzung: Option<String>,
    /// Sollfläche in m², 0 ohne Vorgabe.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sollflaeche: Option<f64>,
    /// Höhenbezug ab Fertigfußboden in m.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hoehenbezug: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bodenbelag: Option<String>,
}
impl Angabe {
    pub fn neu(geschoss: usize, raum: Bezug) -> Self {
        Self {
            geschoss,
            raum,
            bisher: None,
            nummer: None,
            name: None,
            nutzung: None,
            sollflaeche: None,
            hoehenbezug: None,
            bodenbelag: None,
        }
    }
    fn leer(&self) -> bool {
        *self == Self::neu(self.geschoss, self.raum.clone())
    }
    /// Trägt die genannten Angaben ein, ohne äußere Leerzeichen.
    fn eintragen(&self, info: &mut Info) {
        for (ziel, wert) in [
            (&mut info.number, &self.nummer),
            (&mut info.name, &self.name),
            (&mut info.usage, &self.nutzung),
            (&mut info.finish, &self.bodenbelag),
        ] {
            if let Some(w) = wert {
                *ziel = w.trim().to_owned();
            }
        }
        info.target = self.sollflaeche.unwrap_or(info.target);
        info.offset = self.hoehenbezug.unwrap_or(info.offset);
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "auftrag", deny_unknown_fields)]
pub(crate) enum Auftrag {
    /// Setzt Nummer, Name, Nutzung und weitere Angaben eines oder mehrerer Räume.
    Benennen { raeume: Vec<Angabe> },
    /// Legt einen Stempel ohne Raum ab. Seine Daten bleiben im Raumbuch.
    Ablegen { schluessel: String },
}

fn finden<'a>(raeume: &'a [Place], raum: &Bezug, wo: &str) -> R<&'a Place> {
    let passt = |r: &&Place| match raum {
        Bezug::Punkt(p) => crate::gelaende::contains_path(&r.room.punkte, &[*p]),
        Bezug::Nummer(n) => r.stamp.info.number.to_lowercase() == n.trim().to_lowercase(),
        Bezug::Schluessel(k) => r.stamp.key == *k,
    };
    let zahl = |v: f64| format!("{v:.2}").replace('.', ",");
    raeume.iter().find(passt).ok_or_else(|| match raum {
        Bezug::Punkt(p) => {
            format!("{wo}: Bei X {} · Y {} liegt kein geschlossener Raum.", zahl(p.x), zahl(p.y))
        }
        Bezug::Nummer(n) => format!("{wo}: Den Raum {} gibt es nicht.", n.trim()),
        Bezug::Schluessel(_) => format!("{wo}: Der gesuchte Raum ist nicht mehr vorhanden."),
    })
}

impl Auftrag {
    pub fn aus_json(text: &str) -> R<Self> {
        serde_json::from_str(text).map_err(|e| format!("Raumauftrag unlesbar: {e}"))
    }

    /// Reine Fachoperation ohne Seiteneffekt: das neue Raumbuch und die Meldung.
    pub fn anwenden(&self, d: &Doc, b: &Book) -> R<(RoomBook, String)> {
        let mut neu = b.rooms.clone();
        let raeume = match self {
            Self::Ablegen { schluessel } => {
                let r = neu
                    .records
                    .iter_mut()
                    .find(|r| r.key == *schluessel && r.state == Status::Review)
                    .ok_or("Unter diesem Schlüssel wartet kein Stempel auf eine Zuordnung.")?;
                r.state = Status::Archived;
                let text = format!("Stempel {} abgelegt", r.info.label());
                return Ok((neu, text));
            }
            Self::Benennen { raeume } => raeume,
        };
        if raeume.is_empty() || raeume.iter().any(Angabe::leer) {
            return Err("Im Auftrag fehlt eine Angabe zum Raum.".into());
        }
        // Räume je Geschoss einmal ermitteln, auch bei vielen Angaben.
        let mut je_ebene: BTreeMap<usize, Vec<Place>> = BTreeMap::new();
        let mut belegt = HashSet::new();
        let mut namen = Vec::new();
        for a in raeume {
            if a.geschoss >= super::levels(b) {
                return Err(format!("Das Geschoss {} gibt es nicht.", a.geschoss));
            }
            let ebene = je_ebene
                .entry(a.geschoss)
                .or_insert_with(|| places_auf(d, b, a.geschoss));
            let wo = b.level_name(a.geschoss).to_string();
            let ort = finden(ebene, &a.raum, &wo)?;
            if !belegt.insert((ort.ix, ort.stamp.slot.clone())) {
                return Err(format!(
                    "{wo}: Der Raum {} kommt im Auftrag doppelt vor.",
                    ort.stamp.info.number
                ));
            }
            let eintrag = match &a.bisher {
                None => ort.stamp.index,
                Some(k) => Some(
                    neu.records
                        .iter()
                        .position(|r| r.key == *k && r.state != Status::Linked)
                        .ok_or("Der bisherige Stempel fehlt oder gehört schon zu einem Raum.")?,
                ),
            };
            if ort.stamp.index.is_some() && ort.stamp.index != eintrag {
                return Err("Für diesen Raum ist schon ein eigener Stempel vorhanden.".into());
            }
            let mut info = match (&a.bisher, eintrag) {
                (Some(_), Some(n)) => neu.records[n].info.clone(),
                _ => ort.stamp.info.clone(),
            };
            a.eintragen(&mut info);
            info.check()?;
            namen.push(info.label());
            let mut satz = Record {
                key: ort.stamp.key.clone(),
                slot: ort.stamp.slot.clone(),
                ix: ort.ix,
                info,
                state: Status::Linked,
                last_area: ort.room.flaeche,
            };
            match eintrag {
                Some(n) => {
                    satz.key = neu.records[n].key.clone();
                    neu.records[n] = satz;
                }
                None => neu.records.push(satz),
            }
        }
        neu.validate(d, b)?;
        let text = match namen.as_slice() {
            [n] => format!("Raum {n} eingetragen"),
            n => format!("{} Räume eingetragen", n.len()),
        };
        Ok((neu, text))
    }

    /// Übernimmt den Auftrag in das Projekt als ein zurücknehmbarer Schritt.
    pub fn ausfuehren(&self, p: &mut Plan) -> R<String> {
        if p.proposal.is_some() {
            return Err("Bitte zuerst den offenen Vorschlag abschließen.".into());
        }
        let (rooms, text) = self.anwenden(&p.doc, &p.book)?;
        if rooms == p.book.rooms {
            return Err("Diese Angaben stehen schon im Raumbuch.".into());
        }
        let mut book = p.book.clone();
        book.rooms = rooms;
        p.try_commit_all(p.doc.clone(), book, false)?;
        p.ng.stamps = true;
        p.note(format!("{text}. Strg+Z nimmt es zurück."), false);
        Ok(text)
    }
}
