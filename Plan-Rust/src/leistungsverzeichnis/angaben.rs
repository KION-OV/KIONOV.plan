//! Was das Projekt vom Leistungsverzeichnis speichert: eigene Texte, eigene
//! Gewerke und festgehaltene Stände. Mengen des heutigen Modells stehen nie
//! darin, Texte des Preisverzeichnisses auch nicht. Ein Stand hält seit PLN-10
//! die Einheitspreise und Beträge seines Tages fest. Nur so bleibt er gleich,
//! wenn ein neues Preisverzeichnis eingelesen wird.
use super::{Gewerk, Position, Verzeichnis};
use crate::{
    detail::Book,
    kostenfortschreibung::{Kostenkopf, Lage},
    mitrechnung::{kosten::Fremd, mengenliste::Einheit},
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

type R<T> = Result<T, String>;

pub(super) const KURZ: usize = 200;
pub(super) const LANG: usize = 4000;
const NAME: usize = 60;
/// So viele Stände hält ein Projekt höchstens fest.
pub(crate) const STAENDE: usize = 12;

/// Teil von [`crate::kosten::Costs`].
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Angaben {
    /// Bleibt auch stehen, solange eine Position im Modell fehlt.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub positionen: BTreeMap<String, Angabe>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub staende: Vec<Stand>,
}

/// Eigene Angaben zu einer Position. Was fehlt, schlägt die App vor.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Angabe {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kurztext: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub langtext: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gewerk: Option<Gewerk>,
}

/// Festgehaltene Mengen und Beträge. Stände aus PLN-09 haben nur Mengen.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Stand {
    pub name: String,
    pub datum: String,
    /// PLN-10 · Summe, Aufschläge, Preisstand und Variante.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kosten: Option<Kostenkopf>,
    pub positionen: Vec<Standposition>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Standposition {
    pub schluessel: String,
    pub gewerk: Gewerk,
    pub kurztext: String,
    pub einheit: Einheit,
    /// PLN-10 · Euro je Einheit am Tag des Stands.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preis: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fremd: Option<Fremd>,
    /// Woher der Preis kam.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub quelle: String,
    /// Bauteile mit ihrer dauerhaften Kennung.
    pub teile: BTreeMap<String, Standteil>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Standteil {
    pub name: String,
    pub geschoss: String,
    /// Fehlt, wenn die Menge offen war.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub menge: Option<f64>,
    /// PLN-10 · Fehlt, wenn der Betrag offen war.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cent: Option<i64>,
    /// PLN-10 · Lage im Grundriss. Damit lässt sich ein entferntes Bauteil
    /// noch zeigen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lage: Option<Lage>,
}

/// Schlüssel, unter dem die Angaben einer Position stehen. Ein geänderter
/// Einzelpreis lässt den Text stehen.
pub(crate) fn grundschluessel(schluessel: &str) -> &str {
    if schluessel.starts_with("einzel|") {
        schluessel.rsplit_once('|').map_or(schluessel, |t| t.0)
    } else {
        schluessel
    }
}

/// Einzeiliger Text ohne Steuerzeichen.
pub(super) fn zeile(t: &str, max: usize, was: &str) -> R<()> {
    if t.trim().is_empty() || t.chars().count() > max || t.chars().any(char::is_control) {
        return Err(format!("{was}: 1 bis {max} Zeichen in einer Zeile eingeben."));
    }
    Ok(())
}
fn absatz(t: &str) -> R<()> {
    if t.trim().is_empty() || t.chars().count() > LANG || t.chars().any(|c| c.is_control() && c != '\n') {
        return Err(format!("Langtext: höchstens {LANG} Zeichen eingeben."));
    }
    Ok(())
}
pub(super) fn standname(t: &str) -> R<()> {
    zeile(t, NAME, "Name des Stands")
}

impl Angabe {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
    fn pruefe(&self) -> R<()> {
        if let Some(t) = &self.kurztext {
            zeile(t, KURZ, "Kurztext")?;
        }
        self.langtext.as_deref().map_or(Ok(()), absatz)
    }
}
impl Stand {
    pub fn neu(name: &str, datum: &str, v: &Verzeichnis, geschoss: impl Fn(usize) -> String) -> Self {
        // Sechs Stellen lesen sich aus der Datei unverändert zurück.
        let rund = |m: f64| (m * 1e6).round() / 1e6;
        let position = |p: &Position| Standposition {
            schluessel: p.schluessel.clone(),
            gewerk: p.gewerk,
            kurztext: p.kurztext.clone(),
            einheit: p.einheit,
            preis: p.preis.map(rund),
            fremd: p.fremd.clone(),
            quelle: p.quelle.clone(),
            teile: p
                .ansaetze
                .iter()
                .map(|a| {
                    let t = Standteil {
                        name: a.bezeichnung.clone(),
                        geschoss: geschoss(a.geschoss),
                        menge: a.menge.wert.map(rund),
                        cent: a.cent,
                        lage: Lage::aus(&a.bezug),
                    };
                    (a.teil.clone(), t)
                })
                .collect(),
        };
        Self {
            name: name.trim().into(),
            datum: datum.into(),
            kosten: None,
            positionen: v.positionen.iter().map(position).collect(),
        }
    }
    /// PLN-10 · Mengen, Preise und Aufschläge zusammen festhalten.
    pub fn mit_kosten(name: &str, datum: &str, v: &Verzeichnis, book: &Book, variante: Option<String>) -> Self {
        let mut s = Self::neu(name, datum, v, |ix| book.level_name(ix));
        s.kosten = Some(Kostenkopf::neu(v, book, variante));
        s
    }
    fn pruefe(&self) -> R<()> {
        standname(&self.name)?;
        if !crate::ausgabe::date_ok(&self.datum) || self.positionen.len() > 5000 {
            return Err(format!("Der Stand „{}“ ist beschädigt.", self.name));
        }
        let mut gesehen = BTreeSet::new();
        for p in &self.positionen {
            let mengen = p.teile.values().all(|t| t.menge.is_none_or(|m| m.is_finite() && m.abs() < 1e12));
            let preis = p.preis.is_none_or(|v| v.is_finite() && v.abs() < 1e12);
            if !gesehen.insert(&p.schluessel) || !mengen || !preis {
                return Err(format!("Der Stand „{}“ ist beschädigt.", self.name));
            }
        }
        if let Some(k) = &self.kosten {
            k.pruefe(self).map_err(|e| format!("Der Stand „{}“ ist beschädigt. {e}", self.name))?;
        }
        Ok(())
    }
}
impl Angaben {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
    pub fn zu(&self, schluessel: &str) -> Option<&Angabe> {
        self.positionen.get(grundschluessel(schluessel))
    }
    pub fn stand(&self, name: &str) -> Option<&Stand> {
        self.staende.iter().find(|s| s.name == name)
    }
    /// Gemeinsam für das Leistungsverzeichnis und die Kostenfortschreibung.
    pub fn festhalten(&mut self, s: Stand) -> R<()> {
        standname(&s.name)?;
        if self.stand(&s.name).is_some() {
            return Err(format!("Einen Stand „{}“ gibt es schon.", s.name));
        }
        if self.staende.len() >= STAENDE {
            return Err(format!("Es sind schon {STAENDE} Stände festgehalten. Zuerst einen löschen."));
        }
        if s.positionen.is_empty() {
            return Err("Das Leistungsverzeichnis hat noch keine Positionen.".into());
        }
        self.staende.push(s);
        Ok(())
    }
    pub fn loeschen(&mut self, name: &str) -> R<()> {
        let vorher = self.staende.len();
        self.staende.retain(|s| s.name != name.trim());
        if self.staende.len() == vorher {
            return Err(format!("Einen Stand „{}“ gibt es nicht.", name.trim()));
        }
        Ok(())
    }
    pub fn pruefe(&self) -> R<()> {
        if self.positionen.len() > 5000 {
            return Err("Zu viele eigene Angaben im Leistungsverzeichnis.".into());
        }
        for (k, a) in &self.positionen {
            if k.is_empty() || k.len() > 1500 {
                return Err("Das Leistungsverzeichnis nennt eine unbekannte Position.".into());
            }
            a.pruefe()?;
        }
        if self.staende.len() > STAENDE {
            return Err(format!("Ein Projekt hält höchstens {STAENDE} Stände des Leistungsverzeichnisses fest."));
        }
        let namen: BTreeSet<&String> = self.staende.iter().map(|s| &s.name).collect();
        if namen.len() != self.staende.len() {
            return Err("Zwei Stände des Leistungsverzeichnisses haben denselben Namen.".into());
        }
        self.staende.iter().try_for_each(Stand::pruefe)
    }
}
