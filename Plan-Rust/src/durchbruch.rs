//! KOD-06 · Durchbrüche und Änderungsanfrage.
//!
//! Eine Überschneidung zwischen Leitung und Wand, Decke oder Träger wird zur
//! Anfrage mit Lage, Größe und Grund. Das Tragwerk stimmt zu, korrigiert die
//! Größe oder lehnt ab. Erst wenn die Architektur eine gültige Zustimmung
//! übernimmt, entsteht die Öffnung im Modell.
//!
//! Jede Zustimmung hält Person, Datum und den Stand von Leitung und Bauteil
//! fest. Der Zustand einer Anfrage wird nie gespeichert, er entsteht aus dem
//! heutigen Modell. Darum gilt eine Zustimmung nach dem Zurücknehmen einer
//! Änderung wieder.
//!
//! Ob ein Durchbruch statisch zulässig ist, entscheidet eine Person. PLAN
//! rechnet dazu nichts und zeigt nur vorhandene Werte.
use crate::{
    app::Plan,
    detail::Book,
    kern::{Doc, Pt},
    kollision::Beteiligt,
    netze::gesamt::{self, Rohr, Strecke},
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

mod ansicht;
mod beispiel;
mod fachauftrag;
mod fenster;
mod geometrie;
mod modell;
#[cfg(test)]
pub(crate) mod tests;

pub(crate) use fachauftrag::FACHAUFTRAG;
pub(crate) use fenster::{Seite, Tat};
pub(crate) use geometrie::Teil;
pub(crate) use modell::{
    decken_oeffnen, deckenloecher, frei, schnittstuecke, stanzen, traegerabzug, traegerstuecke, wandflaeche,
};

type R<T> = Result<T, String>;

/// Rechengenauigkeit für Längen in m.
const T: f64 = 1e-5;

/// Bauteil, das der Durchbruch öffnet. Wände und Träger stehen mit ihrer
/// Nummer, die Platte mit der dauerhaften Kennung ihres Geschosses.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Bauteil {
    Wand(u32),
    Traeger(u32),
    Decke(String),
}
impl Bauteil {
    /// Bauteil zum Schlüssel aus der Kollisionsprüfung.
    pub fn aus(objekt: &str, d: &Doc, b: &Book) -> R<Self> {
        if let Some(id) = objekt.strip_prefix("traeger/").and_then(|t| t.parse().ok()) {
            return Ok(Self::Traeger(id));
        }
        if let Some((_, _, w)) = gesamt::wand(d, b, objekt) {
            return Ok(Self::Wand(w.id));
        }
        let geschosse = b.house.as_ref().map_or(0, |h| h.levels.len());
        if (0..geschosse).any(|ix| b.identity.key(&format!("slab/{ix}")) == objekt) {
            return Ok(Self::Decke(objekt.into()));
        }
        Err(if objekt == b.identity.key("roof-slab") {
            "Durch das Dach führt ein Dacheinbau. Dafür gibt es keinen Durchbruch.".into()
        } else {
            "Durchbrüche gibt es in Wänden, Geschossplatten und Trägern. Hier die Leitung umlegen.".into()
        })
    }
    /// Schlüssel in der Kollisionsprüfung.
    pub fn objekt(&self, b: &Book) -> String {
        match self {
            Self::Wand(id) => b.identity.key(&format!("item/{id}")),
            Self::Traeger(id) => format!("traeger/{id}"),
            Self::Decke(k) => k.clone(),
        }
    }
}

/// Lage und Größe der Öffnung in m.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Lage {
    /// Mitte im Grundriss.
    pub p: Pt,
    /// Mitte über dem Fertigfußboden des Geschosses, bei Decken null.
    pub z: f64,
    /// Entlang der Achse von Wand oder Träger, bei Decken in X.
    pub breite: f64,
    /// Senkrecht, bei Decken in Y.
    pub hoehe: f64,
}
impl Lage {
    /// Auf tausendstel Millimeter, damit gespeicherte Zahlen kurz bleiben.
    fn gerundet(self) -> Self {
        let r = |v: f64| (v * 1e6).round() / 1e6 + 0.;
        Self { p: Pt::new(r(self.p.x), r(self.p.y)), z: r(self.z), breite: r(self.breite), hoehe: r(self.hoehe) }
    }
    fn gleich(&self, o: &Self) -> bool {
        let nah = |a: f64, b: f64| (a - b).abs() < T;
        self.p.dist(o.p) < T && nah(self.z, o.z) && nah(self.breite, o.breite) && nah(self.hoehe, o.hoehe)
    }
    fn pruefe(&self) -> R<()> {
        let gross = [self.p.x, self.p.y, self.z].iter().any(|v| !v.is_finite() || v.abs() > 100_000.);
        if gross || [self.breite, self.hoehe].iter().any(|v| !(0.009..=10.001).contains(v)) {
            return Err("Lage oder Größe einer Öffnung ist ungültig.".into());
        }
        Ok(())
    }
}

/// Gewünschte Größe in mm und Versatz der Mitte gegen die Leitungsachse.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Mass {
    pub breite: f64,
    pub hoehe: f64,
    /// Entlang der Bauteilachse vom Anfang zum Ende, bei Decken in X.
    #[serde(default, skip_serializing_if = "ist_null")]
    pub laengs: f64,
    /// Nach oben, bei Decken in Y (im Plan nach unten).
    #[serde(default, skip_serializing_if = "ist_null")]
    pub hoch: f64,
}
fn ist_null(v: &f64) -> bool {
    *v == 0.
}
impl Mass {
    fn pruefe(&self) -> R<()> {
        for (was, v) in [("Breite", self.breite), ("Höhe", self.hoehe)] {
            if !(10.0..=10_000.).contains(&v) {
                return Err(format!("{was} der Öffnung zwischen 10 und 10000 mm angeben."));
            }
        }
        if [self.laengs, self.hoch].iter().any(|v| !v.is_finite() || v.abs() > 5000.) {
            return Err("Der Versatz gegen die Leitungsachse liegt höchstens bei 5000 mm.".into());
        }
        Ok(())
    }
    pub fn text(&self) -> String {
        format!("{} × {} mm", zahl(self.breite), zahl(self.hoehe))
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Vermerk {
    pub person: String,
    pub datum: String,
}
impl Vermerk {
    fn neu(person: &str, datum: &str, rolle: &str) -> R<Self> {
        let v = Self { person: person.trim().into(), datum: datum.trim().into() };
        v.pruefe(rolle).map(|()| v)
    }
    fn pruefe(&self, rolle: &str) -> R<()> {
        if !text_ok(&self.person, 80) {
            return Err(format!("{rolle}: Name angeben."));
        }
        if !crate::ausgabe::date_ok(&self.datum) {
            return Err(format!("{rolle}: Datum als JJJJ-MM-TT angeben."));
        }
        Ok(())
    }
    pub fn text(&self) -> String {
        let teile: Vec<&str> = self.datum.splitn(3, '-').collect();
        let [jahr, monat, tag] = teile[..] else { return self.person.clone() };
        format!("{}, {tag}.{monat}.{jahr}", self.person)
    }
}

/// Antwort des Tragwerks.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Entscheid {
    Zugestimmt {
        vermerk: Vermerk,
        /// Größe, der das Tragwerk zugestimmt hat.
        mass: Mass,
        lage: Lage,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        anmerkung: String,
        /// Leitung und Bauteil mit ihrem Stand bei der Zustimmung.
        teile: Vec<Beteiligt>,
    },
    Abgelehnt {
        vermerk: Vermerk,
        grund: String,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Anfrage {
    /// Nummer der Strecke im Leitungsnetz.
    pub leitung: u32,
    pub bauteil: Bauteil,
    /// Namen von Leitung und Bauteil bei der Anfrage.
    pub namen: [String; 2],
    pub grund: String,
    pub mass: Mass,
    pub gestellt: Vermerk,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entscheid: Option<Entscheid>,
}

/// Anfragen mit ihrem Verlauf. Das Modell ändern sie nicht.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Anfragen {
    /// Höchste vergebene Nummer. Sie wird nie erneut vergeben.
    zaehler: u32,
    pub liste: BTreeMap<u32, Anfrage>,
}

/// Hergestellte Öffnung. Sie trägt die Nummer ihrer Anfrage.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Durchbruch {
    pub bauteil: Bauteil,
    pub lage: Lage,
    /// Übernahme durch die Architektur.
    pub uebernommen: Vermerk,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub(crate) struct Durchbrueche(pub BTreeMap<u32, Durchbruch>);

/// Kennung, etwa „DB-01“.
pub(crate) fn kennung(id: u32) -> String {
    format!("DB-{id:02}")
}
fn text_ok(t: &str, max: usize) -> bool {
    !t.trim().is_empty() && t.chars().count() <= max && !t.chars().any(char::is_control)
}
/// Höchstens eine Nachkommastelle, mit Komma.
fn zahl(v: f64) -> String {
    let r = (v * 10.).round() / 10. + 0.;
    format!("{r}").replace('.', ",").replace('-', "−")
}

impl Durchbrueche {
    pub fn leer(&self) -> bool {
        self.0.is_empty()
    }
    pub fn pruefe(&self) -> R<()> {
        if self.0.len() > 20_000 {
            return Err("Zu viele Durchbrüche im Projekt.".into());
        }
        for (id, d) in &self.0 {
            let wer = kennung(*id);
            d.lage.pruefe().map_err(|e| format!("{wer}: {e}"))?;
            d.uebernommen.pruefe(&wer)?;
        }
        Ok(())
    }
}

/// Träger vergeben ihre Nummer nach dem Löschen neu. Eine Öffnung endet
/// deshalb mit ihrem Bauteil, die Anfrage bleibt und meldet, dass es fehlt.
pub(crate) fn abgleichen(b: &mut Book, wand: impl Fn(u32) -> bool) {
    let traeger = &b.tragwerk.traeger;
    b.durchbrueche.0.retain(|_, x| match &x.bauteil {
        Bauteil::Wand(id) => wand(*id),
        Bauteil::Traeger(id) => traeger.contains_key(id),
        Bauteil::Decke(_) => true,
    });
}

impl Anfrage {
    fn pruefe(&self) -> R<()> {
        if !text_ok(&self.grund, 400) {
            return Err("Den Grund der Anfrage angeben.".into());
        }
        if self.namen.iter().any(|n| n.is_empty() || n.len() > 512) {
            return Err("Leitung oder Bauteil ist nicht benannt.".into());
        }
        self.mass.pruefe()?;
        self.gestellt.pruefe("Anfrage")?;
        match &self.entscheid {
            None => Ok(()),
            Some(Entscheid::Zugestimmt { vermerk, mass, lage, anmerkung, teile }) => {
                vermerk.pruefe("Zustimmung")?;
                mass.pruefe()?;
                lage.pruefe()?;
                if !anmerkung.is_empty() && !text_ok(anmerkung, 400) {
                    return Err("Die Anmerkung zur Zustimmung prüfen.".into());
                }
                if teile.len() != 2 || teile.iter().any(|t| t.stand.is_empty() || t.name.len() > 512) {
                    return Err("Der Stand der Zustimmung ist unvollständig.".into());
                }
                Ok(())
            }
            Some(Entscheid::Abgelehnt { vermerk, grund }) => {
                vermerk.pruefe("Ablehnung")?;
                if !text_ok(grund, 400) {
                    return Err("Den Grund der Ablehnung angeben.".into());
                }
                Ok(())
            }
        }
    }
    /// Zugestimmte Größe, sonst die angefragte.
    pub fn gilt(&self) -> Mass {
        match &self.entscheid {
            Some(Entscheid::Zugestimmt { mass, .. }) => *mass,
            _ => self.mass,
        }
    }
    fn strecke(&self, b: &Book) -> R<Strecke> {
        let s = gesamt::strecken(b).0.into_iter().find(|s| s.id == self.leitung);
        s.ok_or_else(|| format!("{} fehlt", self.namen[0]))
    }
    /// Netz der Leitung, etwa „Zuluft“. `None`, wenn die Leitung fehlt.
    pub fn gewerk(&self, b: &Book) -> Option<&'static str> {
        self.strecke(b).ok().map(|s| s.gewerk())
    }
    /// Leitung und Bauteil am heutigen Modell.
    pub fn stelle(&self, d: &Doc, b: &Book) -> R<(Rohr, Teil)> {
        let s = self.strecke(b)?;
        Ok((s.rohr(), Teil::neu(&self.bauteil, d, b)?))
    }
    /// Öffnung in dieser Größe an der heutigen Stelle.
    pub fn lage(&self, nr: u32, mass: &Mass, d: &Doc, b: &Book) -> R<Lage> {
        mass.pruefe()?;
        let (rohr, teil) = self.stelle(d, b)?;
        let lage = teil.lage(&rohr, mass)?;
        teil.passt(&lage, nr, &self.bauteil, d, b)?;
        Ok(lage)
    }
    /// Leitung und Bauteil mit ihrem heutigen Stand.
    fn beteiligte(&self, d: &Doc, b: &Book) -> R<Vec<Beteiligt>> {
        let schluessel = [format!("route/{}", self.leitung), self.bauteil.objekt(b)];
        let namen = [self.strecke(b)?.titel, Teil::neu(&self.bauteil, d, b)?.name];
        let paare = schluessel.into_iter().zip(namen);
        paare
            .map(|(schluessel, name)| {
                let stand = gesamt::fingerabdruck(&schluessel, d, b)
                    .ok_or_else(|| format!("{name}: Der Stand lässt sich nicht festhalten."))?;
                Ok(Beteiligt { schluessel, name, stand })
            })
            .collect()
    }
}

/// Zustand einer Anfrage am heutigen Modell.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Stand {
    Angefragt,
    Abgelehnt,
    /// Zustimmung liegt vor, die Öffnung fehlt oder hat noch ein altes Maß.
    Zugestimmt,
    Hergestellt,
    /// Was sich seit der Anfrage oder Zustimmung geändert hat.
    NeuPruefen(Vec<String>),
}
impl Stand {
    pub fn titel(&self) -> String {
        match self {
            Self::Angefragt => "Angefragt".into(),
            Self::Abgelehnt => "Abgelehnt".into(),
            Self::Zugestimmt => "Zugestimmt".into(),
            Self::Hergestellt => "Hergestellt".into(),
            Self::NeuPruefen(w) => format!("Neue Prüfung: {}", w.join(", ")),
        }
    }
    /// Wer als Nächstes dran ist.
    pub fn naechster(&self) -> Option<&'static str> {
        match self {
            Self::Angefragt | Self::NeuPruefen(_) => Some("Tragwerk entscheidet"),
            Self::Zugestimmt => Some("Architektur übernimmt"),
            Self::Abgelehnt => Some("Technik ändert die Anfrage oder legt um"),
            Self::Hergestellt => None,
        }
    }
}

impl Anfragen {
    pub fn leer(&self) -> bool {
        *self == Self::default()
    }
    pub fn pruefe(&self) -> R<()> {
        if self.liste.len() > 20_000 {
            return Err("Zu viele Durchbruchsanfragen im Projekt.".into());
        }
        for (id, a) in &self.liste {
            if *id == 0 || *id > self.zaehler {
                return Err(format!("Nummer von {} prüfen.", kennung(*id)));
            }
            a.pruefe().map_err(|e| format!("{}: {e}", kennung(*id)))?;
        }
        Ok(())
    }
    fn finde(&self, id: u32) -> R<&Anfrage> {
        self.liste.get(&id).ok_or_else(|| format!("{} gibt es nicht.", kennung(id)))
    }
    /// Anfrage zu dieser Leitung und diesem Bauteil.
    pub fn zu(&self, leitung: u32, objekt: &str, b: &Book) -> Option<u32> {
        let passt = |a: &&Anfrage| a.leitung == leitung && a.bauteil.objekt(b) == objekt;
        self.liste.iter().find(|(_, a)| passt(a)).map(|(id, _)| *id)
    }
}

/// Zustand der Anfrage `id`. `None`, wenn es sie nicht gibt.
pub(crate) fn stand(id: u32, d: &Doc, b: &Book) -> Option<Stand> {
    let a = b.durchbruchsanfragen.liste.get(&id)?;
    let (mass, zusage) = match &a.entscheid {
        Some(Entscheid::Abgelehnt { .. }) => return Some(Stand::Abgelehnt),
        Some(Entscheid::Zugestimmt { mass, lage, teile, .. }) => (mass, Some((lage, teile))),
        None => (&a.mass, None),
    };
    if let Some((_, teile)) = zusage {
        let heute = |t: &Beteiligt| gesamt::fingerabdruck(&t.schluessel, d, b);
        let anders: Vec<String> = teile
            .iter()
            .filter_map(|t| match heute(t) {
                None => Some(format!("{} fehlt", t.name)),
                Some(s) if s != t.stand => Some(format!("{} geändert", t.name)),
                Some(_) => None,
            })
            .collect();
        if !anders.is_empty() {
            return Some(Stand::NeuPruefen(anders));
        }
    }
    let lage = match a.lage(id, mass, d, b) {
        Ok(l) => l,
        Err(e) => return Some(Stand::NeuPruefen(vec![e.trim_end_matches('.').to_owned()])),
    };
    Some(match zusage {
        None => Stand::Angefragt,
        Some((zugesagt, _)) if !zugesagt.gleich(&lage) => Stand::NeuPruefen(vec!["Lage geändert".into()]),
        Some((zugesagt, _)) => {
            let da = b.durchbrueche.0.get(&id);
            let fertig = da.is_some_and(|x| x.bauteil == a.bauteil && x.lage.gleich(zugesagt));
            if fertig { Stand::Hergestellt } else { Stand::Zugestimmt }
        }
    })
}
/// Alle Anfragen, die eine neue Prüfung verlangen, mit Text für die Meldung.
pub(crate) fn verfallen(d: &Doc, b: &Book) -> Vec<(u32, String)> {
    let ids = b.durchbruchsanfragen.liste.keys();
    ids.filter_map(|id| match stand(*id, d, b)? {
        s @ Stand::NeuPruefen(_) => Some((*id, format!("{} · {}.", kennung(*id), s.titel()))),
        _ => None,
    })
    .collect()
}

/// Fachoperation. Oberfläche und Agent senden dieselbe. Ein Vorgang ist ein
/// Schritt im Änderungsverlauf.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "vorgang", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Vorgang {
    /// Technik: aus einer Überschneidung wird eine Anfrage.
    Anfordern { befund: String, mass: Mass, grund: String, person: String, datum: String },
    /// Technik: neue Größe oder neuer Grund. Eine Antwort entfällt damit.
    Aendern { anfrage: u32, mass: Mass, grund: String, person: String, datum: String },
    /// Tragwerk: ohne `mass` gilt die angefragte Größe.
    Zustimmen {
        anfrage: u32,
        #[serde(default)]
        mass: Option<Mass>,
        #[serde(default)]
        anmerkung: String,
        person: String,
        datum: String,
    },
    /// Tragwerk.
    Ablehnen { anfrage: u32, grund: String, person: String, datum: String },
    /// Architektur: Die Öffnung entsteht im Modell.
    Uebernehmen { anfrage: u32, person: String, datum: String },
    /// Architektur: Die Öffnung verschwindet aus dem Modell.
    Schliessen { anfrage: u32 },
    /// Technik: Die Anfrage entfällt.
    Zurueckziehen { anfrage: u32 },
}

/// Neuer Stand der Angaben und Text für den Verlauf.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Folge {
    pub anfragen: Anfragen,
    pub durchbrueche: Durchbrueche,
    pub text: String,
}

impl Vorgang {
    /// Rechnet die Änderung, ohne sie zu übernehmen.
    pub fn anwenden(&self, d: &Doc, b: &Book) -> R<Folge> {
        let mut neu = b.durchbruchsanfragen.clone();
        let mut offen = b.durchbrueche.clone();
        let text = match self {
            Self::Anfordern { befund, mass, grund, person, datum } => {
                let (leitung, objekt, namen) = ausgangspunkt(befund, d, b)?;
                if let Some(id) = neu.zu(leitung, &objekt, b) {
                    return Err(format!("Dafür gibt es schon {}. Dort die Größe ändern.", kennung(id)));
                }
                let gestellt = Vermerk::neu(person, datum, "Anfrage")?;
                let bauteil = Bauteil::aus(&objekt, d, b)?;
                let a = Anfrage { leitung, bauteil, namen, grund: grund.trim().into(), mass: *mass, gestellt, entscheid: None };
                neu.zaehler += 1;
                a.lage(neu.zaehler, mass, d, b)?;
                let text = format!("{} angefragt · {} · {}", kennung(neu.zaehler), a.namen[1], mass.text());
                neu.liste.insert(neu.zaehler, a);
                text
            }
            Self::Aendern { anfrage, mass, grund, person, datum } => {
                let mut a = neu.finde(*anfrage)?.clone();
                a.lage(*anfrage, mass, d, b)?;
                a.namen = [a.strecke(b)?.titel, Teil::neu(&a.bauteil, d, b)?.name];
                (a.mass, a.grund, a.entscheid) = (*mass, grund.trim().into(), None);
                a.gestellt = Vermerk::neu(person, datum, "Anfrage")?;
                let text = format!("{} geändert · {}", kennung(*anfrage), mass.text());
                neu.liste.insert(*anfrage, a);
                text
            }
            Self::Zustimmen { anfrage, mass, anmerkung, person, datum } => {
                let mut a = neu.finde(*anfrage)?.clone();
                let gilt = mass.unwrap_or(a.mass);
                let text = if gilt == a.mass {
                    format!("{} zugestimmt · {}", kennung(*anfrage), gilt.text())
                } else if gilt.text() == a.mass.text() {
                    format!("{} mit geänderter Lage zugestimmt · {}", kennung(*anfrage), gilt.text())
                } else {
                    format!("{} zugestimmt · {} statt {}", kennung(*anfrage), gilt.text(), a.mass.text())
                };
                a.entscheid = Some(Entscheid::Zugestimmt {
                    vermerk: Vermerk::neu(person, datum, "Zustimmung")?,
                    mass: gilt,
                    lage: a.lage(*anfrage, &gilt, d, b)?,
                    anmerkung: anmerkung.trim().into(),
                    teile: a.beteiligte(d, b)?,
                });
                neu.liste.insert(*anfrage, a);
                text
            }
            Self::Ablehnen { anfrage, grund, person, datum } => {
                let mut a = neu.finde(*anfrage)?.clone();
                let vermerk = Vermerk::neu(person, datum, "Ablehnung")?;
                a.entscheid = Some(Entscheid::Abgelehnt { vermerk, grund: grund.trim().into() });
                neu.liste.insert(*anfrage, a);
                format!("{} abgelehnt", kennung(*anfrage))
            }
            Self::Uebernehmen { anfrage, person, datum } => {
                let a = neu.finde(*anfrage)?;
                let wer = kennung(*anfrage);
                let lage = match (stand(*anfrage, d, b), &a.entscheid) {
                    (Some(Stand::Zugestimmt), Some(Entscheid::Zugestimmt { lage, .. })) => *lage,
                    (Some(Stand::Hergestellt), _) => return Err(format!("{wer} ist schon im Modell.")),
                    (Some(s @ Stand::NeuPruefen(_)), _) => {
                        return Err(format!("{wer} · {}. Das Tragwerk muss erneut zustimmen.", s.titel()))
                    }
                    (Some(Stand::Abgelehnt), _) => return Err(format!("Das Tragwerk hat {wer} abgelehnt.")),
                    _ => return Err(format!("Zu {wer} fehlt die Zustimmung des Tragwerks.")),
                };
                let uebernommen = Vermerk::neu(person, datum, "Übernahme")?;
                offen.0.insert(*anfrage, Durchbruch { bauteil: a.bauteil.clone(), lage, uebernommen });
                format!("{wer} hergestellt · {} · {}", a.namen[1], a.gilt().text())
            }
            Self::Schliessen { anfrage } => {
                offen.0.remove(anfrage).ok_or_else(|| format!("{} ist nicht im Modell.", kennung(*anfrage)))?;
                format!("{} geschlossen", kennung(*anfrage))
            }
            Self::Zurueckziehen { anfrage } => {
                neu.finde(*anfrage)?;
                if offen.0.contains_key(anfrage) {
                    return Err(format!("{} ist im Modell. Zuerst die Öffnung schließen.", kennung(*anfrage)));
                }
                neu.liste.remove(anfrage);
                format!("{} zurückgezogen", kennung(*anfrage))
            }
        };
        neu.pruefe()?;
        offen.pruefe()?;
        if neu == b.durchbruchsanfragen && offen == b.durchbrueche {
            return Err("Die Angaben sind unverändert.".into());
        }
        Ok(Folge { anfragen: neu, durchbrueche: offen, text })
    }

    pub fn ausfuehren(&self, p: &mut Plan) -> R<String> {
        let f = self.anwenden(&p.doc, &p.book)?;
        let mut book = p.book.clone();
        book.durchbruchsanfragen = f.anfragen;
        if book.durchbrueche != f.durchbrueche {
            book.durchbrueche = f.durchbrueche;
            let mut decken = book.decken.clone();
            decken_oeffnen(&book, &mut decken);
            book.decken = decken;
        }
        p.try_commit_all(p.doc.clone(), book, false)?;
        p.note(format!("{}. Strg+Z nimmt es zurück.", f.text), false);
        Ok(f.text)
    }
}

/// Strecke, Bauteil und Namen einer Überschneidung.
fn ausgangspunkt(befund: &str, d: &Doc, b: &Book) -> R<(u32, String, [String; 2])> {
    use crate::kollision::{befund_finden, Art, Umfang};
    let Some(Umfang::Strecke(leitung)) = Umfang::aus(befund) else {
        return Err("Einen Durchbruch gibt es nur für die Überschneidung einer Leitung mit einem Bauteil.".into());
    };
    let f = befund_finden(befund, d, b)?;
    if f.art != Art::Ueberschneidung {
        return Err("Die Leitung schneidet das Bauteil nicht. Ein Durchbruch ist nicht nötig.".into());
    }
    let [(_, wer), (objekt, was)] = f.teile;
    Ok((leitung, objekt, [wer, was]))
}

/// Kleinste Öffnung an der Stelle des Befunds oder das Maß einer noch gültigen
/// Anfrage aus der Trassenprüfung. Einen Zuschlag erfindet PLAN nicht.
pub(crate) fn vorschlag(befund: &str, d: &Doc, b: &Book) -> R<Mass> {
    let (leitung, objekt, _) = ausgangspunkt(befund, d, b)?;
    let bauteil = Bauteil::aus(&objekt, d, b)?;
    let strecke = gesamt::strecken(b).0.into_iter().find(|s| s.id == leitung).ok_or("Die Leitung fehlt.")?;
    let knapp = Teil::neu(&bauteil, d, b)?.mindestmass(&strecke.rohr())?;
    let Some([breite, hoehe]) = gesamt::anfragemass(leitung, &objekt, d, b) else { return Ok(knapp) };
    Ok(Mass { breite: breite.max(knapp.breite), hoehe: hoehe.max(knapp.hoehe), ..Default::default() })
}
