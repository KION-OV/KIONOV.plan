//! Mehrschichtige Decken (BIM-12). Eine Decke hat einen Deckentyp mit
//! Schichtfolge von unten nach oben, eine freie Kontur, schichtweise Gefälle,
//! freie polygonale Öffnungen und Randanschlüsse je Schicht. Maße in Metern.
//!
//! Die Baustoffe stammen nur lesend aus der gemeinsamen Bauteilbibliothek
//! (`Bibliothek/Bauteile.json`). Änderungen laufen ausschließlich über
//! [`auftrag::Auftrag`], damit Hand- und Agentenänderungen denselben geprüften
//! und mit Strg+Z zurücknehmbaren Weg nehmen.
// Schnittstelle für Typwahl, Darstellung und Mengen. Noch nicht überall angeschlossen.
#![allow(dead_code)]
use super::{pruefe, EPS};
use crate::kern::Pt;
use crate::library::{components::Catalogue, components::Kind as Bauart, Material};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::OnceLock;

pub(crate) mod ansicht;
pub(crate) mod auftrag;
mod bedienung;
pub(crate) mod dialog;
pub(crate) mod geometrie;
pub(crate) mod werkzeug;
#[cfg(test)]
mod tests;

#[allow(unused_imports)]
pub(crate) use auftrag::Auftrag;

type R<T> = Result<T, String>;

/// Fachliche Aufgabe einer Schicht. Die Reihenfolge entspricht der Lage von
/// unten nach oben und wird bei jedem Deckentyp geprüft.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Rolle {
    Unterdecke,
    Tragschicht,
    Trittschall,
    Estrich,
    Belag,
}
impl Rolle {
    pub const ALLE: [Self; 5] = [
        Self::Unterdecke,
        Self::Tragschicht,
        Self::Trittschall,
        Self::Estrich,
        Self::Belag,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Unterdecke => "Unterdecke",
            Self::Tragschicht => "Tragschicht",
            Self::Trittschall => "Trittschalldämmung",
            Self::Estrich => "Estrich",
            Self::Belag => "Belag",
        }
    }
    /// Zulässige Dicke an jeder Stelle der Schicht, auch im Gefälle.
    pub fn bereich(self) -> (f64, f64) {
        match self {
            Self::Unterdecke => (0.005, 0.40),
            Self::Tragschicht => (0.01, 0.50),
            Self::Trittschall => (0.005, 0.20),
            Self::Estrich => (0.025, 0.15),
            Self::Belag => (0.002, 0.05),
        }
    }
    fn aus_bibliothek(role: &str) -> Option<Self> {
        Some(match role {
            "INTERIOR_PLASTER" | "BOARD" | "MINERAL_WOOL" | "WOOD_FIBRE" | "MEMBRANE" => {
                Self::Unterdecke
            }
            "REINFORCED_CONCRETE" | "CLT" | "WOOD" | "MASONRY" => Self::Tragschicht,
            "RESILIENT" | "INSULATION" => Self::Trittschall,
            "SCREED" => Self::Estrich,
            "FLOORING" | "COVERING" => Self::Belag,
            _ => return None,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Schicht {
    pub rolle: Rolle,
    /// Schlüssel des Baustoffs in der Bauteilbibliothek, etwa `S` für Estrich.
    pub stoff: String,
    /// Nenndicke. Bei Gefälle die Dicke am Tiefpunkt.
    pub dicke: f64,
}

/// Deckentyp mit Schichtfolge **von unten nach oben**.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Deckentyp {
    pub id: String,
    pub name: String,
    pub schichten: Vec<Schicht>,
}
impl Deckentyp {
    pub fn dicke(&self) -> f64 {
        self.schichten.iter().map(|s| s.dicke).sum()
    }
    pub fn titel(&self) -> String {
        format!("{} · {} · {:.0} mm", self.id, self.name, self.dicke() * 1000.)
    }
    /// Lesbare Schichtfolge von oben nach unten wie im Bauteilkatalog.
    pub fn aufbau(&self) -> String {
        self.schichten
            .iter()
            .rev()
            .map(|s| {
                format!(
                    "{} {} {:.0} mm",
                    s.rolle.label(),
                    baustoff(&s.stoff).map_or(s.stoff.as_str(), |m| kurz(&m.name)),
                    s.dicke * 1000.
                )
            })
            .collect::<Vec<_>>()
            .join(" · ")
    }
    pub fn pruefe(&self) -> R<()> {
        if self.id.trim().is_empty() || self.name.trim().is_empty() {
            return Err("Der Deckentyp braucht Kennung und Namen.".into());
        }
        if !(1..=16).contains(&self.schichten.len()) {
            return Err("Ein Deckentyp hat 1 bis 16 Schichten.".into());
        }
        if !self.schichten.iter().any(|s| s.rolle == Rolle::Tragschicht) {
            return Err("Ein Deckentyp braucht mindestens eine Tragschicht.".into());
        }
        for (i, pair) in self.schichten.windows(2).enumerate() {
            if pair[1].rolle < pair[0].rolle {
                return Err(format!(
                    "Schicht {} ({}) liegt über {}. Reihenfolge von unten: Unterdecke, Tragschicht, Trittschalldämmung, Estrich, Belag.",
                    i + 1,
                    pair[0].rolle.label(),
                    pair[1].rolle.label()
                ));
            }
        }
        for (i, s) in self.schichten.iter().enumerate() {
            if baustoff(&s.stoff).is_none() {
                return Err(format!(
                    "Schicht {}: Baustoff „{}“ fehlt in der Bauteilbibliothek.",
                    i + 1,
                    s.stoff
                ));
            }
            let (lo, hi) = s.rolle.bereich();
            if !s.dicke.is_finite() || s.dicke < lo - 1e-9 || s.dicke > hi + 1e-9 {
                return Err(format!(
                    "Schicht {} ({}): Dicke {:.0} mm außerhalb von {:.0} bis {:.0} mm.",
                    i + 1,
                    s.rolle.label(),
                    s.dicke * 1000.,
                    lo * 1000.,
                    hi * 1000.
                ));
            }
        }
        Ok(())
    }
    /// Index der n-ten Schicht dieser Rolle, gezählt von unten.
    pub fn finde(&self, rolle: Rolle, n: usize) -> Option<usize> {
        self.schichten
            .iter()
            .enumerate()
            .filter(|(_, s)| s.rolle == rolle)
            .nth(n)
            .map(|(i, _)| i)
    }
    fn rang(&self, i: usize) -> Option<(Rolle, usize)> {
        let rolle = self.schichten.get(i)?.rolle;
        Some((
            rolle,
            self.schichten[..i].iter().filter(|s| s.rolle == rolle).count(),
        ))
    }
}

fn kurz(name: &str) -> &str {
    name.split_once(" / ").map_or(name, |(de, _)| de)
}

fn bibliothek() -> &'static (BTreeMap<String, Material>, Vec<Deckentyp>) {
    static DATEN: OnceLock<(BTreeMap<String, Material>, Vec<Deckentyp>)> = OnceLock::new();
    DATEN.get_or_init(|| {
        let specs = Catalogue::examples();
        let mut stoffe = BTreeMap::new();
        for s in &specs {
            for (k, m) in &s.materials {
                stoffe.entry(k.clone()).or_insert_with(|| m.clone());
            }
        }
        let mut typen = Vec::new();
        for s in specs.iter().filter(|s| s.part.kind == Bauart::Slab) {
            let mut schichten = Vec::new();
            let mut stufe = Rolle::Unterdecke;
            // Die Bibliothek listet von oben nach unten.
            for ply in s.part.layers.iter().rev() {
                let Some(m) = s.materials.get(&ply.material) else {
                    continue;
                };
                let rolle = match Rolle::aus_bibliothek(&m.role) {
                    // Bekleidungen über der Tragschicht gehören noch zu ihr.
                    Some(r) if r < stufe => stufe,
                    Some(r) => r,
                    None => stufe,
                };
                stufe = rolle;
                schichten.push(Schicht {
                    rolle,
                    stoff: ply.material.clone(),
                    dicke: ply.mm / 1000.,
                });
            }
            let typ = Deckentyp {
                id: s.part.key(),
                name: kurz(&s.part.name).to_string(),
                schichten,
            };
            if typ.pruefe_ohne_bibliothek().is_ok() {
                typen.push(typ);
            }
        }
        (stoffe, typen)
    })
}
impl Deckentyp {
    fn pruefe_ohne_bibliothek(&self) -> R<()> {
        (!self.schichten.is_empty()
            && self.schichten.windows(2).all(|p| p[0].rolle <= p[1].rolle)
            && self.schichten.iter().any(|s| s.rolle == Rolle::Tragschicht))
        .then_some(())
        .ok_or_else(|| "Schichtfolge".into())
    }
}

/// Baustoff aus der gemeinsamen Bibliothek, nur lesend.
pub fn baustoff(key: &str) -> Option<&'static Material> {
    bibliothek().0.get(key)
}

/// Öffentliche Liste der Deckentypen für die Typwahl beim Zeichnen.
/// Quelle sind die Geschossdecken der Bauteilbibliothek. Die Kennung ist
/// `ID@Revision` und wird in [`Auftrag::Anlegen`] und [`Auftrag::Typ`] erwartet.
pub fn deckentypen() -> &'static [Deckentyp] {
    &bibliothek().1
}

pub fn deckentyp(id: &str) -> Option<&'static Deckentyp> {
    deckentypen().iter().find(|t| t.id == id)
}

/// Lineares Gefälle einer Schicht. Am Tiefpunkt hat die Schicht ihre
/// Nenndicke, bergauf wächst sie um `neigung` je Meter.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Gefaelle {
    pub schicht: usize,
    pub tiefpunkt: Pt,
    /// Richtung bergauf im Grundriss. Wird beim Prüfen normiert.
    pub richtung: Pt,
    /// Steigung als Verhältnis, 0,015 entspricht 1,5 %.
    pub neigung: f64,
}
impl Gefaelle {
    fn einheit(&self) -> Option<Pt> {
        let l = self.richtung.x.hypot(self.richtung.y);
        (l.is_finite() && l > EPS).then(|| self.richtung * l.recip())
    }
    pub fn zuwachs(&self, p: Pt) -> f64 {
        let Some(u) = self.einheit() else { return 0. };
        let d = p - self.tiefpunkt;
        self.neigung * (d.x * u.x + d.y * u.y)
    }
}

/// Freie polygonale Öffnung. `schichten = None` wirkt auf alle Schichten,
/// sonst nur auf die genannten (Indizes von unten).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Oeffnung {
    pub id: u32,
    pub name: String,
    pub kontur: Vec<Pt>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub schichten: Option<Vec<usize>>,
}
impl Oeffnung {
    pub fn wirkt(&self, schicht: usize) -> bool {
        self.schichten.as_ref().is_none_or(|l| l.contains(&schicht))
    }
}

/// Ausbildung einer Schicht an einer Deckenkante.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "art")]
pub enum Randart {
    /// Schicht endet an der Deckenkante.
    Buendig,
    /// Schicht endet um `abstand` vor der Kante, etwa eine Unterdecke vor der Wand.
    Ruecksprung { abstand: f64 },
    /// Wie Rücksprung, die Fuge ist mit einem Randdämmstreifen gefüllt.
    Randstreifen { dicke: f64 },
    /// Schicht läuft um `mass` über die Kante hinaus, etwa ein Auflager.
    Ueberstand { mass: f64 },
}
impl Randart {
    /// Versatz nach innen, positiv verkleinert die Schicht.
    pub fn versatz(self) -> f64 {
        match self {
            Self::Buendig => 0.,
            Self::Ruecksprung { abstand } => abstand,
            Self::Randstreifen { dicke } => dicke,
            Self::Ueberstand { mass } => -mass,
        }
    }
    fn wert(self) -> f64 {
        self.versatz().abs()
    }
}

/// Randanschluss einer Schicht an der Kante `kante` (von Ecke `kante` zu
/// `kante + 1`). Die Wand ist nur ein Bezug aus dem Wandplan.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rand {
    pub kante: usize,
    pub schicht: usize,
    pub art: Randart,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wand: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Decke {
    pub id: u32,
    pub ebene: usize,
    /// Kopie des Typs beim Zuweisen. Spätere Bibliotheksstände ändern die
    /// Decke erst durch einen neuen Typauftrag.
    pub typ: Deckentyp,
    pub kontur: Vec<Pt>,
    /// Unterkante der untersten Schicht über Geschossbezug.
    pub unterkante: f64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub gefaelle: Vec<Gefaelle>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub oeffnungen: Vec<Oeffnung>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub raender: Vec<Rand>,
}
impl Decke {
    pub fn schichten(&self) -> usize {
        self.typ.schichten.len()
    }
    /// Dicke der Schicht an einer Stelle des Grundrisses.
    pub fn dicke(&self, schicht: usize, p: Pt) -> f64 {
        let s = &self.typ.schichten[schicht];
        s.dicke
            + self
                .gefaelle
                .iter()
                .filter(|g| g.schicht == schicht)
                .map(|g| g.zuwachs(p))
                .sum::<f64>()
    }
    /// Unterkante der Schicht. Darüberliegende Schichten folgen dem Gefälle.
    pub fn z_unten(&self, schicht: usize, p: Pt) -> f64 {
        self.unterkante + (0..schicht).map(|i| self.dicke(i, p)).sum::<f64>()
    }
    pub fn z_oben(&self, schicht: usize, p: Pt) -> f64 {
        self.z_unten(schicht, p) + self.dicke(schicht, p)
    }

    pub fn pruefe(&self) -> R<()> {
        pruefe(&self.kontur)?;
        self.typ.pruefe()?;
        if !self.unterkante.is_finite() || self.unterkante.abs() > 1000. {
            return Err("Die Unterkante der Decke ist ungültig.".into());
        }
        let n = self.schichten();
        let mut belegt = Vec::new();
        for g in &self.gefaelle {
            if g.schicht >= n {
                return Err(format!("Gefälle auf Schicht {} ohne diese Schicht.", g.schicht + 1));
            }
            if belegt.contains(&g.schicht) {
                return Err(format!("Schicht {} hat schon ein Gefälle.", g.schicht + 1));
            }
            belegt.push(g.schicht);
            if g.einheit().is_none() || !g.tiefpunkt.x.is_finite() || !g.tiefpunkt.y.is_finite() {
                return Err("Das Gefälle braucht Tiefpunkt und Richtung.".into());
            }
            if !(0.0..=0.05).contains(&g.neigung) {
                return Err("Gefälle zwischen 0 und 5 % angeben.".into());
            }
        }
        if self.oeffnungen.len() > 64 {
            return Err("Höchstens 64 Öffnungen je Decke.".into());
        }
        for (k, o) in self.oeffnungen.iter().enumerate() {
            pruefe(&o.kontur).map_err(|e| format!("Öffnung {}: {e}", o.name))?;
            if self.oeffnungen[..k].iter().any(|v| v.id == o.id) {
                return Err(format!("Öffnungsnummer {} doppelt.", o.id));
            }
            if geometrie::treffer(self, &o.kontur) <= EPS {
                return Err(format!("Öffnung {} liegt außerhalb der Decke.", o.name));
            }
            if let Some(l) = &o.schichten {
                if l.is_empty() || l.iter().any(|&i| i >= n) {
                    return Err(format!(
                        "Öffnung {}: gewählte Schichten fehlen im Deckentyp.",
                        o.name
                    ));
                }
            }
        }
        for (k, r) in self.raender.iter().enumerate() {
            if r.kante >= self.kontur.len() || r.schicht >= n {
                return Err("Randanschluss ohne passende Kante oder Schicht.".into());
            }
            if !r.art.wert().is_finite() || r.art.wert() > 0.5 {
                return Err("Randanschluss zwischen 0 und 500 mm angeben.".into());
            }
            if self.raender[..k]
                .iter()
                .any(|v| v.kante == r.kante && v.schicht == r.schicht)
            {
                return Err("Für Kante und Schicht ist schon ein Randanschluss gesetzt.".into());
            }
        }
        // Erst die Geometrie zeigt, ob Gefälle, Ränder und Öffnungen zusammenpassen.
        for i in 0..n {
            let flaeche = geometrie::schicht(self, i)?;
            let (lo, hi) = self.typ.schichten[i].rolle.bereich();
            for p in flaeche.ecken() {
                let d = self.dicke(i, p);
                if d < lo - 1e-9 || d > hi + 1e-9 {
                    return Err(format!(
                        "{} erreicht im Gefälle {:.0} mm. Zulässig sind {:.0} bis {:.0} mm.",
                        self.typ.schichten[i].rolle.label(),
                        d * 1000.,
                        lo * 1000.,
                        hi * 1000.
                    ));
                }
            }
        }
        Ok(())
    }

    /// Überträgt schichtbezogene Angaben auf einen neuen Typ. Zuordnung über
    /// Rolle und Reihenfolge innerhalb der Rolle. Liefert verworfene Angaben.
    fn typ_wechseln(&mut self, neu: Deckentyp) -> Vec<String> {
        let alt = std::mem::replace(&mut self.typ, neu);
        let map = |i: usize| alt.rang(i).and_then(|(r, n)| self.typ.finde(r, n));
        let mut weg = Vec::new();
        let gefaelle = std::mem::take(&mut self.gefaelle);
        for mut g in gefaelle {
            match map(g.schicht) {
                Some(j) => {
                    g.schicht = j;
                    self.gefaelle.push(g)
                }
                None => weg.push(format!("Gefälle {}", alt.schichten[g.schicht].rolle.label())),
            }
        }
        let raender = std::mem::take(&mut self.raender);
        for mut r in raender {
            match map(r.schicht) {
                Some(j) => {
                    r.schicht = j;
                    self.raender.push(r)
                }
                None => weg.push(format!("Rand {}", alt.schichten[r.schicht].rolle.label())),
            }
        }
        for o in &mut self.oeffnungen {
            if let Some(l) = &mut o.schichten {
                let neu = l.iter().filter_map(|&i| map(i)).collect::<Vec<_>>();
                if neu.len() != l.len() {
                    weg.push(format!("Schichtwahl Öffnung {}", o.name));
                }
                // Ohne verbleibende Schicht wirkt die Öffnung sicherheitshalber überall.
                o.schichten = (!neu.is_empty()).then_some(neu);
            }
        }
        weg
    }
}

/// Alle mehrschichtigen Decken des Projekts.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Decken {
    pub liste: BTreeMap<u32, Decke>,
}
impl Decken {
    pub fn is_empty(&self) -> bool {
        self.liste.is_empty()
    }
    pub fn get(&self, id: u32) -> Option<&Decke> {
        self.liste.get(&id)
    }
    pub fn naechste_id(&self) -> u32 {
        self.liste.keys().next_back().map_or(1, |k| k + 1)
    }
    pub fn auf_ebene(&self, ebene: usize) -> impl Iterator<Item = &Decke> {
        self.liste.values().filter(move |d| d.ebene == ebene)
    }
    /// Prüfung beim Öffnen eines Projekts: Kennungen, Ebenen und jede Decke.
    pub fn pruefe(&self, ebenen: usize) -> R<()> {
        if self.liste.len() > 4096 {
            return Err("Mehr als 4096 Decken im Projekt.".into());
        }
        for (k, d) in &self.liste {
            if *k != d.id || d.id == 0 {
                return Err(format!("Decke D-{:02}: Kennung passt nicht zum Eintrag.", d.id));
            }
            if d.ebene >= ebenen.max(1) {
                return Err(format!("Decke D-{:02}: Ebene {} gibt es nicht.", d.id, d.ebene));
            }
            d.pruefe().map_err(|e| format!("Decke D-{:02}: {e}", d.id))?;
        }
        Ok(())
    }
}
