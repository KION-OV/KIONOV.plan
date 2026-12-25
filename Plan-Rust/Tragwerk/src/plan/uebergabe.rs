//! STR-11 · Was aus dem offenen PLAN-Modell im Tragwerk ankommt und was nicht.
//! Jedes Bauteil, das hier nicht ankommt, steht mit Kennung und Titel in der
//! Liste. PLAN fragt sie über [`uebergabe`] ab.
use super::{staebe::Tragwerk, Bauteil, Lage, Plan};
use crate::bilanz::{Rolle, Tragangabe};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::atomic::AtomicBool,
};

/// Bauteil oder Angabe aus PLAN ohne Entsprechung im Tragwerk.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Meldung {
    /// Dauerhafte Kennung in PLAN.
    pub kennung: String,
    pub titel: String,
    pub grund: String,
}
impl Meldung {
    pub(super) fn neu(
        kennung: impl Into<String>,
        titel: impl Into<String>,
        grund: impl Into<String>,
    ) -> Self {
        Self {
            kennung: kennung.into(),
            titel: titel.into(),
            grund: grund.into(),
        }
    }
}
/// Ein im Tragwerk angekommenes Bauteil.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Position {
    /// Dauerhafte Kennung in PLAN. Mehrere Teilflächen teilen sich eine Kennung.
    pub kennung: String,
    /// Kennung im Tragwerk, je Position eindeutig.
    pub token: String,
    pub titel: String,
    pub art: String,
    pub geschoss: String,
    /// Belegte Aussage aus PLAN, sonst `None`.
    pub tragend: Option<bool>,
    /// Quelle und Stand der belegten Aussage.
    pub beleg: Option<String>,
    /// Punkte, die vor einem Lauf zu klären sind.
    pub offen: Vec<String>,
}
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Uebergabe {
    pub uebernommen: Vec<Position>,
    pub nicht_uebernommen: Vec<Meldung>,
}
impl Uebergabe {
    /// Übernommene Bauteile mit offenen Punkten.
    pub fn offen(&self) -> impl Iterator<Item = &Position> {
        self.uebernommen.iter().filter(|p| !p.offen.is_empty())
    }
}
/// Liest das Modell und stellt übernommene und nicht übernommene Bauteile
/// zusammen. Rechnet nicht und verändert nichts.
pub fn uebergabe(bild: &crate::Abbild, stop: &AtomicBool) -> Result<Uebergabe, String> {
    Ok(Plan::lesen(bild, stop)?.uebergabe())
}
impl Plan {
    pub fn uebergabe(&self) -> Uebergabe {
        let uebernommen = self
            .teile
            .iter()
            .filter(|t| !matches!(t.art.as_str(), "Linie" | "Maß" | "Kreis"))
            .map(|t| {
                let mut offen = t.fach.annahmen.clone();
                if t.art.starts_with("Unbekannt") {
                    offen.push("Bauteilart im Tragwerk nicht bekannt".into());
                }
                Position {
                    kennung: t.kennung().into(),
                    token: t.token.clone(),
                    titel: t.titel(),
                    art: t.art.clone(),
                    geschoss: self.ebenen.get(t.geschoss).cloned().unwrap_or_default(),
                    tragend: t.fach.tragangabe.as_ref().map(|a| a.tragend),
                    beleg: t.fach.tragangabe.as_ref().map(Tragangabe::herkunft),
                    offen,
                }
            })
            .collect();
        Uebergabe {
            uebernommen,
            nicht_uebernommen: self.meldungen.clone(),
        }
    }
    /// Alle Teile zu einer PLAN-Kennung, etwa sämtliche Flächen eines Dachs.
    // Für den Probelauf (STR-14) vorgesehen, bisher nur in Tests verwendet.
    #[allow(dead_code)]
    pub fn teile_zu<'a>(&'a self, kennung: &'a str) -> impl Iterator<Item = &'a Bauteil> {
        self.teile
            .iter()
            .filter(move |t| t.token == kennung || t.kennung() == kennung)
    }
}
pub(super) fn staebe(v: Value, l: &Lage, teile: &mut Vec<Bauteil>, melden: &mut Vec<Meldung>) {
    match serde_json::from_value::<Option<Tragwerk>>(v) {
        Ok(t) => t.unwrap_or_default().lesen(l, teile, melden),
        Err(e) => melden.push(Meldung::neu(
            "tragwerk",
            "Stützen und Träger",
            format!("Angaben unlesbar. {e}"),
        )),
    }
}
#[derive(Default, Deserialize)]
struct Angaben {
    #[serde(default)]
    liste: BTreeMap<String, Value>,
}
pub(super) fn angaben(v: Value, teile: &mut [Bauteil], melden: &mut Vec<Meldung>) {
    match serde_json::from_value::<Option<Angaben>>(v) {
        Ok(a) => tragangaben(a.unwrap_or_default().liste, teile, melden),
        Err(e) => melden.push(Meldung::neu(
            "tragangaben",
            "Belegte Tragangaben",
            format!("Angaben unlesbar. {e}"),
        )),
    }
}
/// Belegte Tragangaben (STR-01) auf die Bauteile übertragen. Sie gehen vor
/// jeder Vermutung aus Bauteilart oder Dicke.
fn tragangaben(liste: BTreeMap<String, Value>, teile: &mut [Bauteil], melden: &mut Vec<Meldung>) {
    let bekannt: BTreeSet<String> = melden.iter().map(|m| m.kennung.clone()).collect();
    for (key, wert) in liste {
        let angabe = serde_json::from_value::<Tragangabe>(wert)
            .ok()
            .filter(|a| !a.quelle.trim().is_empty() && !a.stand.trim().is_empty());
        let Some(angabe) = angabe else {
            melden.push(Meldung::neu(
                &key,
                format!("Tragangabe zu {key}"),
                "Aussage ohne lesbare Quelle und Stand. Nicht als Beleg übernommen.",
            ));
            continue;
        };
        let mut treffer = false;
        for t in teile
            .iter_mut()
            .filter(|t| t.token == key || t.kennung() == key)
        {
            treffer = true;
            let soll = if angabe.tragend {
                Rolle::Tragend
            } else {
                Rolle::Nichttragend
            };
            if t.fach.rolle == Rolle::Offen || t.fach.rolle == soll {
                t.fach.rolle = soll;
            } else {
                t.fach.rolle = Rolle::Offen;
                t.fach
                    .annahmen
                    .push("Tragangabe und Bauteildaten widersprechen sich · Rolle klären".into());
            }
            t.fach.tragangabe = Some(angabe.clone());
        }
        // Ein bereits gemeldetes Bauteil braucht keine zweite Zeile.
        if !treffer && !bekannt.contains(&key) {
            melden.push(Meldung::neu(
                &key,
                format!("Tragangabe zu {key}"),
                format!(
                    "Kein Bauteil mit dieser Kennung im Tragwerk. Beleg {}.",
                    angabe.herkunft()
                ),
            ));
        }
    }
}
