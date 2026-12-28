//! STR-04 · Lasten und Kombinationen aus dem offenen PLAN-Modell.
//! Dieses Modul stellt Eingaben zusammen und ruft Lastmanager, Einwirkungen,
//! Lastmodelle und Gebäudelasten auf. Es enthält keine eigenen Kennwerte.
//! Fehlende Angaben stehen als offener Punkt mit Kennung in der Vorschau. Der
//! Ansatz gilt erst nach der Bestätigung und nur für denselben Modellstand.
use crate::{
    bilanz::Rolle,
    einwirkung::vorgabe::{Faktor, Rahmen},
    fem::Punkt,
    norm::Aktion,
    plan::Plan,
    system::{hash, Last, System, R},
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

mod ablauf;
mod gewicht;
mod klima;
mod nutzung;
mod sicht;
mod solar;
#[cfg(test)]
pub(crate) mod tests;
mod vorschau;
pub(crate) use nutzung::{kategorielast, raumlast}; // LIVE-02
pub(crate) use sicht::Sicht;
pub(crate) use vorschau::Fallbild;

const G: &str = "G";

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Eingabe {
    pub land: String,
    pub region: String,
    /// Stichtag JJJJ-MM-TT und eingeführte Landesregel.
    pub datum: String,
    pub regel: String,
    pub rc: u8,
    /// Projektgrundlage mit Ausgabe und Abschnitt.
    pub beleg: String,
    /// Wichten je Baustoff oder Schicht, Schlüssel wie im Modell.
    pub stoffe: BTreeMap<String, Stoff>,
    /// Eigene Schichten je Bauteil. Sie ersetzen die Schichten aus PLAN.
    pub schichten: BTreeMap<String, Vec<Schicht>>,
    pub nutzungen: Vec<Nutzung>,
    /// Ausreichende Querverteilung der Decken. Entscheidet zwischen A2 und A3.
    pub querverteilung: Option<bool>,
    pub trennwand: Trennwand,
    pub wartung: Vec<Wartung>,
    pub faktoren: BTreeMap<String, Faktor>,
    pub klima: Option<Box<crate::gebaeudelasten::Eingabe>>,
    /// Kennung eines offenen Punkts und die Begründung, warum er entfallen darf.
    pub abgrenzung: BTreeMap<String, String>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Stoff {
    pub wichte: f64,
    pub quelle: String,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Schicht {
    pub stoff: String,
    pub dicke_mm: f64,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Nutzung {
    /// Nutzung wie im Raumbuch. Leeres Geschoss gilt für alle Geschosse.
    pub nutzung: String,
    pub geschoss: String,
    pub code: String,
    pub klasse: String,
    pub qk: Option<f64>,
    pub einzelkn: Option<f64>,
    /// Lichte Höhe für A1 in m oder Verkaufsfläche für D1 in m².
    pub grenze: Option<f64>,
    pub beleg: String,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Wandart {
    #[default]
    Offen,
    /// Pauschaler Zuschlag zur Nutzlast, nur DE und bis 5 kN/m.
    Zuschlag,
    /// Ständige Linienlast an der Wandachse.
    Linie,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Trennwand {
    pub art: Wandart,
    /// Mittlere Wichte der Wand samt Putz in kN/m³.
    pub wichte: f64,
    pub quelle: String,
}
/// Mannlast für Wartung auf einem Dach, je Stelle eine eigene Stellung.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Wartung {
    pub bauteil: String,
    pub ort: [f64; 2],
    pub wert: Option<f64>,
    pub beleg: String,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Offen {
    pub kennung: String,
    pub text: String,
    /// Lässt sich nicht durch eine Begründung schließen.
    pub sperre: bool,
}
/// Übernommener Ansatz im Fachmodell. Bestätigt gilt er nur mit Prüfstand.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Stand {
    pub eingabe: Eingabe,
    pub offen: Vec<Offen>,
    pub hinweise: Vec<String>,
    /// Erzeugte Lastzeilen, damit eigene Lasten beim Erneuern erhalten bleiben.
    zeilen: BTreeMap<String, usize>,
    aktionen: BTreeSet<String>,
    /// Aus der Stoffliste gesetzte Wichten je Bauteil.
    wichten: BTreeMap<String, f64>,
    /// BIM-22: Prüfwert der Lastzeile und Name der Modulreihe.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    dachlasten: BTreeMap<String, String>,
    raumbuch: String,
    wetterbuch: String,
    pub pruefer: String,
    pruefstand: String,
    /// Nachgeführte Kopie eines Bemessungslaufs. Wird nie gespeichert.
    #[serde(skip)]
    probe: String,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Zustand {
    Unbestaetigt,
    Veraltet,
    Bestaetigt,
}
fn beleg(s: &str) -> bool {
    s.trim().chars().count() >= 5 && s.len() <= 1500 && !s.chars().any(char::is_control)
}
fn pos(x: f64) -> bool {
    x.is_finite() && x > 0. && x <= 1e7
}
impl Eingabe {
    fn basis(&self) -> &'static str {
        if self.land == "DE" {
            "DIN EN 1990:2010-12 + DIN EN 1990/NA:2010-12"
        } else {
            "ÖNORM EN 1990:2013-03-15 + ÖNORM B 1990-1:2013-01-01"
        }
    }
    /// Ausgabe für Schichten und Nutzung nach Teil 1-1.
    fn teil11(&self) -> &'static str {
        if self.land == "DE" {
            "DIN EN 1991-1-1:2010-12 + DIN EN 1991-1-1/NA:2010-12"
        } else {
            "ÖNORM EN 1991-1-1 + ÖNORM B 1991-1-1:2020-12-01"
        }
    }
    fn rahmen<'a>(&'a self, basis: &'a str) -> Rahmen<'a> {
        Rahmen {
            land: &self.land,
            region: &self.region,
            basis,
            rc: self.rc,
            datum: &self.datum,
            regel: &self.regel,
        }
    }
    fn wichte(&self, stoff: &str) -> R<&Stoff> {
        self.stoffe
            .get(stoff)
            .filter(|s| pos(s.wichte) && beleg(&s.quelle))
            .ok_or_else(|| format!("Wichte für „{stoff}“ mit Quelle ergänzen."))
    }
    fn kopf(&self) -> R<()> {
        if !matches!(self.land.as_str(), "DE" | "AT")
            || !crate::norm::regionen(&self.land).contains(&self.region.as_str())
        {
            return Err("Land DE oder AT und das Bundesland angeben.".into());
        }
        if !beleg(&self.beleg) || !beleg(&self.regel) || !(1..=3).contains(&self.rc) {
            return Err("Projektgrundlage, Landesregel und Zuverlässigkeitsklasse angeben.".into());
        }
        let fremd = if self.land == "DE" {
            "ÖNORM"
        } else {
            "DIN EN"
        };
        if self.beleg.contains(fremd) || self.regel.contains(fremd) {
            return Err("Projektgrundlage und Land passen nicht zusammen.".into());
        }
        Ok(())
    }
}
/// Fachbuch ohne seinen eigenen Prüfstand, für den Vergleich mit Eingriffen.
fn raumbuch(s: &System) -> String {
    s.raumlasten.as_ref().map_or_else(String::new, |b| {
        let mut b = b.clone();
        b.stand.clear();
        hash(&b)
    })
}
fn wetterbuch(s: &System) -> String {
    s.wetter.as_ref().map_or_else(String::new, |b| hash(b))
}
fn stand(s: &System, p: &Plan, a: &Stand) -> String {
    let teile: Vec<_> = s
        .teile
        .iter()
        .map(|t| {
            (
                (&t.id, &t.geschoss, t.rolle, t.flaeche, &t.punkte, &t.bogen),
                (&t.kontur, &t.aussparungen, &t.loecher, &t.versatz),
                (t.b, t.h, t.wichte, &t.material),
                (&t.stahlprofil, &t.kaltprofil, &t.beton_gurt),
            )
        })
        .collect();
    let grund = hash(&(
        "struct-lastansatz/1",
        &p.bezug,
        (&a.eingabe, &a.offen, &a.pruefer),
        teile,
        (&s.lasten, &s.norm, &s.kombinationen),
        (&s.raumlasten, &s.wetter),
    ));
    // STR-11 · Ohne Drehung bleiben vorhandene Bestätigungen gültig.
    let gedreht: Vec<_> = s
        .teile
        .iter()
        .filter(|t| t.profildrehung != 0.)
        .map(|t| (&t.id, t.profildrehung))
        .collect();
    if gedreht.is_empty() {
        grund
    } else {
        hash(&(grund, gedreht))
    }
}
impl Stand {
    pub(crate) fn zustand(&self, s: &System, p: &Plan) -> Zustand {
        if self.pruefstand.is_empty() {
            Zustand::Unbestaetigt
        } else if self.pruefstand == stand(s, p, self) {
            Zustand::Bestaetigt
        } else {
            Zustand::Veraltet
        }
    }
    /// Sperre vor jedem Netz und damit vor jedem Rechenlauf.
    pub(crate) fn pruefen(&self, s: &System, p: &Plan) -> R<()> {
        if !self.probe.is_empty() && self.probe == stand(s, p, self) {
            return Ok(());
        }
        match self.zustand(s, p) {
            Zustand::Bestaetigt => Ok(()),
            Zustand::Unbestaetigt => {
                Err("Lastansatz · Vorschau prüfen und bestätigen, bevor gerechnet wird.".into())
            }
            Zustand::Veraltet => Err("Lastansatz · Modell oder Lasten geändert. Ansatz erneuern, prüfen und neu bestätigen.".into()),
        }
    }
    /// Offene Punkte ohne Begründung. Sie verhindern die Bestätigung.
    pub(crate) fn ungeklaert(&self) -> Vec<&Offen> {
        self.offen
            .iter()
            .filter(|o| {
                o.sperre
                    || !self
                        .eingabe
                        .abgrenzung
                        .get(&o.kennung)
                        .is_some_and(|t| beleg(t))
            })
            .collect()
    }
}
/// Bestätigung durch einen Menschen. Der Aufrufer übergibt nur dessen Namen.
pub(crate) fn bestaetigen(s: &mut System, p: &Plan, name: &str) -> R<()> {
    let mut a = s.lastansatz.clone().ok_or("Kein Lastansatz übernommen.")?;
    if name.trim().chars().count() < 2 {
        return Err("Namen der prüfenden Person angeben.".into());
    }
    if let Some(o) = a.ungeklaert().first() {
        return Err(format!("{} · {}", o.kennung, o.text));
    }
    a.pruefer = name.trim().into();
    a.pruefstand = stand(s, p, &a);
    a.probe.clear();
    s.lastansatz = Some(a);
    s.bestaetigt.clear();
    Ok(())
}
/// Lasten für einen Suchschritt der Bemessung an geänderte Querschnitte anpassen.
/// Voraussetzung ist ein bestätigter Ausgangsstand. Die Kopie darf gerechnet
/// werden, gilt aber weiter als unbestätigt. Neue offene Punkte brechen ab.
pub(crate) fn nachfuehren(ausgang: &System, kopie: &System, p: &Plan) -> R<System> {
    let a = ausgang
        .lastansatz
        .as_ref()
        .ok_or("Kein Lastansatz übernommen.")?;
    if a.zustand(ausgang, p) != Zustand::Bestaetigt {
        return Err("Lastansatz des Ausgangsstands zuerst bestätigen.".into());
    }
    let mut s = ablauf::ansetzen(kopie, p, &a.eingabe)?.system;
    let mut neu = s.lastansatz.take().ok_or("Kein Lastansatz übernommen.")?;
    if let Some(o) = neu.ungeklaert().first() {
        return Err(format!("{} · {}", o.kennung, o.text));
    }
    neu.probe = stand(&s, p, &neu);
    s.lastansatz = Some(neu);
    Ok(s)
}
/// Neue PLAN-Revision. Der Ansatz bleibt sichtbar, gilt aber nicht weiter.
pub(crate) fn fortschreiben(alt: &System, neu: &mut System) {
    let Some(a) = &alt.lastansatz else { return };
    let mut a = a.clone();
    if a.raumbuch == raumbuch(alt) {
        a.raumbuch = raumbuch(neu);
    }
    if a.wetterbuch == wetterbuch(alt) {
        a.wetterbuch = wetterbuch(neu);
    }
    a.pruefstand.clear();
    a.pruefer.clear();
    a.probe.clear();
    neu.lastansatz = Some(a);
    neu.aenderungen.push(
        "Lastansatz · Mit der neuen Revision erneuern, offene Punkte prüfen und neu bestätigen."
            .into(),
    );
}
