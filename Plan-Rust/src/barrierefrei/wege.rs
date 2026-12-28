//! Angaben zu barrierefreien Wegen im Projekt und ihr gemeinsamer Auftrag.
//! Hand und Agent ändern sie nur über [`Wegauftrag`]. Das Modul enthält keine
//! Normwerte: Jeder Grenzwert ist eine Eingabe mit Fundstelle und gilt für
//! ein gewähltes Regelprofil.
use super::{umgebung, Quelle, R};
use crate::app::Plan;
use crate::detail::Book;
use crate::kern::{Doc, Pt};
use crate::wegsuche::grenzwert::{Angabe, Grenzwert};
use crate::wegsuche::{Netz, Vorgaben};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Größen mit einem Grenzwert aus dem Regelprofil.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Groesse {
    #[default]
    Tuerbreite,
    Tuerhoehe,
    /// Flure, Durchgangsräume und Engstellen darin.
    Durchgangsbreite,
    Raumhoehe,
    /// Unterschied der Fußbodenhöhen an einer Tür (BAA-03).
    Stufenhoehe,
    /// Höhe je Meter Länge im Grundriss (BAA-03).
    Rampensteigung,
}
impl Groesse {
    /// Größen für Türen, Flure und Räume.
    pub const BREITEN: [Self; 4] = [
        Self::Tuerbreite,
        Self::Tuerhoehe,
        Self::Durchgangsbreite,
        Self::Raumhoehe,
    ];
    /// Größen für den stufenlosen Weg.
    pub const WEG: [Self; 4] = [
        Self::Tuerbreite,
        Self::Durchgangsbreite,
        Self::Stufenhoehe,
        Self::Rampensteigung,
    ];
    pub fn titel(self) -> &'static str {
        match self {
            Self::Tuerbreite => "Lichte Türbreite mindestens",
            Self::Tuerhoehe => "Lichte Türhöhe mindestens",
            Self::Durchgangsbreite => "Lichte Durchgangsbreite mindestens",
            Self::Raumhoehe => "Lichte Raumhöhe mindestens",
            Self::Stufenhoehe => "Höhenunterschied an Türen höchstens",
            Self::Rampensteigung => "Rampensteigung höchstens, Höhe je 1 m Länge",
        }
    }
    /// Kurze Bezeichnung für die Auswahl.
    pub fn kurz(self) -> &'static str {
        match self {
            Self::Tuerbreite => "Türbreite",
            Self::Tuerhoehe => "Türhöhe",
            Self::Durchgangsbreite => "Durchgangsbreite",
            Self::Raumhoehe => "Raumhöhe",
            Self::Stufenhoehe => "Höhenunterschied",
            Self::Rampensteigung => "Rampensteigung",
        }
    }
}

/// Stufenlose Verbindung zwischen Geschossen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Anlagenart {
    #[default]
    Aufzug,
    Rampe,
}
impl Anlagenart {
    pub fn titel(self) -> &'static str {
        match self {
            Self::Aufzug => "Aufzug",
            Self::Rampe => "Rampe",
        }
    }
    /// Was die eingetragene Breite misst.
    pub fn breite(self) -> &'static str {
        match self {
            Self::Aufzug => "lichte Türbreite",
            Self::Rampe => "lichte Laufbreite",
        }
    }
}

/// Anschluss an die Bodenfläche eines Geschosses.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Halt {
    /// Beständige Geschosskennung wie bei Bewegungsflächen.
    pub geschoss: String,
    pub ort: Pt,
}

/// Rampe oder Aufzug als Eingabe mit Quelle. Gezeichnete Rampen und Aufzüge
/// (BIM-16) liefern dieselben Angaben aus dem Bauteil, siehe [`alle_anlagen`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Anlage {
    pub art: Anlagenart,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    pub halte: Vec<Halt>,
    pub breite: f64,
    /// Länge der geneigten Rampenläufe im Grundriss, ohne Podeste.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lauf: Option<f64>,
    pub quelle: Quelle,
}
impl Anlage {
    pub fn titel(&self, id: u32) -> String {
        match self.name.trim() {
            "" => format!("{} {id}", self.art.titel()),
            n => format!("{} {n}", self.art.titel()),
        }
    }
    /// Halte mit ihrem Geschoss, von unten nach oben. Entfallene Geschosse
    /// fehlen.
    pub fn lagen(&self, book: &Book) -> Vec<(usize, Pt)> {
        (0..umgebung::ebenen(book))
            .filter_map(|ix| {
                let g = book.identity.part("storey", ix);
                let h = self.halte.iter().find(|h| h.geschoss == g)?;
                Some((ix, h.ort))
            })
            .collect()
    }
    fn pruefe(&self) -> R<()> {
        let texte = [&self.name, &self.quelle.beleg, &self.quelle.stand];
        if texte
            .iter()
            .any(|t| t.chars().count() > 192 || t.chars().any(char::is_control))
        {
            return Err("Name und Quelle: höchstens 192 Zeichen je Feld.".into());
        }
        let mass = |v: f64, max: f64| v.is_finite() && v > 0. && v <= max;
        if !mass(self.breite, 20.) {
            return Err(format!(
                "{}: Die {} liegt über 0 und höchstens bei 20 m.",
                self.art.titel(),
                self.art.breite()
            ));
        }
        match (self.art, self.lauf) {
            (Anlagenart::Rampe, Some(l)) if mass(l, 500.) => {}
            (Anlagenart::Rampe, _) => {
                return Err("Rampe: Die Länge der Läufe fehlt oder ist ungültig.".into())
            }
            (Anlagenart::Aufzug, None) => {}
            (Anlagenart::Aufzug, Some(_)) => {
                return Err("Ein Aufzug hat keine Lauflänge.".into());
            }
        }
        let mut geschosse: Vec<&str> = self.halte.iter().map(|h| h.geschoss.as_str()).collect();
        geschosse.sort_unstable();
        geschosse.dedup();
        if geschosse.len() != self.halte.len() || geschosse.iter().any(|g| g.is_empty()) {
            return Err("Je Geschoss gibt es genau einen Anschluss.".into());
        }
        let genug = match self.art {
            Anlagenart::Rampe => self.halte.len() == 2,
            Anlagenart::Aufzug => (2..=200).contains(&self.halte.len()),
        };
        if !genug {
            return Err(match self.art {
                Anlagenart::Rampe => "Eine Rampe verbindet genau zwei Geschosse.".into(),
                Anlagenart::Aufzug => "Ein Aufzug hält in mindestens zwei Geschossen.".into(),
            });
        }
        if self
            .halte
            .iter()
            .any(|h| !h.ort.x.is_finite() || !h.ort.y.is_finite())
        {
            return Err("Ein Anschluss hat keine gültige Lage.".into());
        }
        if !self.quelle.belegt() {
            return Err("Quelle und Stand der Maße eintragen.".into());
        }
        Ok(())
    }
}

/// Eingetippte Anlagen und dazu gezeichnete Rampen und Aufzüge (BIM-16). Eine
/// eingetippte Anlage, die dasselbe Bauteil beschreibt, zählt nur einmal.
pub(super) fn alle_anlagen(book: &Book) -> BTreeMap<u32, Anlage> {
    let mut alle = crate::erschliessung::anlagen(book);
    alle.extend(book.barrierefrei.wege.anlagen.clone());
    alle
}

/// Halt in einem Auftrag, mit der laufenden Nummer des Geschosses.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Haltangabe {
    pub ebene: usize,
    pub ort: Pt,
}

/// Alles, was Hand oder Agent zu Rampe oder Aufzug eingibt.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Anlagenangabe {
    pub art: Anlagenart,
    #[serde(default)]
    pub name: String,
    pub halte: Vec<Haltangabe>,
    pub breite: f64,
    #[serde(default)]
    pub lauf: Option<f64>,
    pub quelle: Quelle,
}
impl Anlagenangabe {
    pub fn binden(&self, book: &Book) -> R<Anlage> {
        let mut halte = Vec::new();
        for h in &self.halte {
            if h.ebene >= umgebung::ebenen(book) {
                return Err(format!("Geschoss {} gibt es nicht.", h.ebene));
            }
            halte.push(Halt {
                geschoss: book.identity.part("storey", h.ebene),
                ort: h.ort,
            });
        }
        let a = Anlage {
            art: self.art,
            name: self.name.trim().into(),
            halte,
            breite: self.breite,
            lauf: self.lauf,
            quelle: Quelle {
                beleg: self.quelle.beleg.trim().into(),
                stand: self.quelle.stand.trim().into(),
            },
        };
        a.pruefe()?;
        Ok(a)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Wege {
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) grenzwerte: BTreeMap<Groesse, Grenzwert>,
    /// Türen ins Freie, die als barrierefreier Eingang gelten.
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    pub(crate) eingaenge: BTreeSet<u32>,
    /// Räume, die stufenlos erreichbar sein sollen, mit ihrer Bezeichnung.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) ziele: BTreeMap<String, String>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) anlagen: BTreeMap<u32, Anlage>,
}
impl Wege {
    pub fn is_empty(&self) -> bool {
        self.grenzwerte.is_empty()
            && self.eingaenge.is_empty()
            && self.ziele.is_empty()
            && self.anlagen.is_empty()
    }
    pub(crate) fn pruefe(&self) -> R<()> {
        for (g, w) in &self.grenzwerte {
            w.pruefe().map_err(|e| format!("{}: {e}", g.titel()))?;
        }
        if self.eingaenge.len() + self.ziele.len() + self.anlagen.len() > 5000 {
            return Err("Zu viele Angaben zu barrierefreien Wegen im Projekt.".into());
        }
        if self.ziele.keys().any(|k| k.is_empty()) {
            return Err("Ein barrierefreier Raum hat keine Kennung.".into());
        }
        for (id, a) in &self.anlagen {
            a.pruefe().map_err(|e| format!("{}: {e}", a.titel(*id)))?;
        }
        Ok(())
    }
    /// Gültiger Grenzwert oder der Grund, warum der Vergleich offen bleibt.
    pub(crate) fn grenze(&self, book: &Book, g: Groesse) -> R<&Grenzwert> {
        crate::wegsuche::grenzwert::gueltig(self.grenzwerte.get(&g), &book.regelwerk, g.titel())
    }
}

/// Änderung an den Angaben zu barrierefreien Wegen.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "auftrag", deny_unknown_fields)]
pub(crate) enum Wegauftrag {
    GrenzwertSetzen { groesse: Groesse, angabe: Angabe },
    GrenzwertEntfernen { groesse: Groesse },
    EingangSetzen { tuer: u32 },
    EingangEntfernen { tuer: u32 },
    RaumKennzeichnen { raum: String },
    RaumLoesen { raum: String },
    AnlageAnlegen { angabe: Anlagenangabe },
    AnlageAendern { anlage: u32, angabe: Anlagenangabe },
    AnlageEntfernen { anlage: u32 },
}
impl Wegauftrag {
    #[cfg_attr(not(test), allow(dead_code))] // Eingang für den Agenten.
    pub fn aus_json(text: &str) -> R<Self> {
        serde_json::from_str(text).map_err(|e| format!("Auftrag zu Wegen unlesbar: {e}"))
    }

    /// Reine Fachoperation ohne Seiteneffekt. Liefert neuen Stand und Meldung.
    pub fn anwenden(&self, doc: &Doc, book: &Book) -> R<(Wege, String)> {
        let mut neu = book.barrierefrei.wege.clone();
        let text = match self {
            Self::GrenzwertSetzen { groesse, angabe } => {
                let g = angabe.binden(&book.regelwerk)?;
                let text = format!("{} {}", groesse.titel(), g.anzeige());
                neu.grenzwerte.insert(*groesse, g);
                text
            }
            Self::GrenzwertEntfernen { groesse } => {
                neu.grenzwerte
                    .remove(groesse)
                    .ok_or("Dieser Grenzwert ist bereits offen.")?;
                format!("{} entfernt, der Vergleich ist offen", groesse.titel())
            }
            Self::EingangSetzen { tuer } => {
                let netz = Netz::neu(doc, book, &Vorgaben::default())?;
                let t = netz
                    .tuer(*tuer)
                    .ok_or_else(|| format!("Tür #{tuer} gibt es nicht."))?;
                if !t.nach_aussen() {
                    return Err(format!("Tür #{tuer} führt nicht ins Freie."));
                }
                neu.eingaenge.insert(*tuer);
                format!("Tür #{tuer} ist barrierefreier Eingang")
            }
            Self::EingangEntfernen { tuer } => {
                if !neu.eingaenge.remove(tuer) {
                    return Err(format!("Tür #{tuer} ist kein barrierefreier Eingang."));
                }
                format!("Tür #{tuer} ist kein barrierefreier Eingang mehr")
            }
            Self::RaumKennzeichnen { raum } => {
                let label = crate::wegsuche::raeume(doc, book)
                    .into_iter()
                    .find(|r| r.key == *raum)
                    .map(|r| r.label)
                    .ok_or("Der gewählte Raum ist nicht mehr vorhanden.")?;
                let text = format!("{label} soll stufenlos erreichbar sein");
                neu.ziele.insert(raum.clone(), label);
                text
            }
            Self::RaumLoesen { raum } => {
                let label = neu
                    .ziele
                    .remove(raum)
                    .ok_or("Der Raum ist nicht gekennzeichnet.")?;
                format!("{label} ist nicht mehr gekennzeichnet")
            }
            Self::AnlageAnlegen { angabe } => {
                let a = angabe.binden(book)?;
                let id = neu.anlagen.keys().next_back().map_or(1, |k| k + 1);
                let text = format!("{} eingetragen", a.titel(id));
                neu.anlagen.insert(id, a);
                text
            }
            Self::AnlageAendern { anlage, angabe } => {
                let a = angabe.binden(book)?;
                let alt = neu
                    .anlagen
                    .get_mut(anlage)
                    .ok_or_else(|| format!("Rampe oder Aufzug {anlage} gibt es nicht."))?;
                let text = format!("{} geändert", a.titel(*anlage));
                *alt = a;
                text
            }
            Self::AnlageEntfernen { anlage } => {
                let a = neu
                    .anlagen
                    .remove(anlage)
                    .ok_or_else(|| format!("Rampe oder Aufzug {anlage} gibt es nicht."))?;
                format!("{} entfernt", a.titel(*anlage))
            }
        };
        neu.pruefe()?;
        if neu == book.barrierefrei.wege {
            return Err("Der Auftrag ändert nichts.".into());
        }
        Ok((neu, text))
    }

    /// Prüft und übernimmt als einen Schritt im Verlauf.
    pub fn ausfuehren(&self, p: &mut Plan) -> R<String> {
        let (neu, text) = self.anwenden(&p.doc, &p.book)?;
        let mut book = p.book.clone();
        book.barrierefrei.wege = neu;
        p.try_commit_all(p.doc.clone(), book, false)?;
        p.note(format!("{text}. Strg+Z nimmt es zurück."), false);
        Ok(text)
    }
}
