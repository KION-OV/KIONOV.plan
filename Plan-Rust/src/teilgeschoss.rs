//! Luftraum und Split-Level (BIM-11). Drei Dinge ergänzen das Geschossmodell:
//!
//! - Ein **Teilgeschoss** ist eine Halbebene mit eigener Kontur und eigenem
//!   Fertigfußboden, um `versatz` über oder unter dem Fertigfußboden seines
//!   Geschosses. Sein Boden ist eine mehrschichtige Decke (BIM-12). Wände
//!   bleiben im Plan des Geschosses und laufen durch die Halbebene durch.
//! - Ein **Luftraum** ist ein Bereich, dessen Boden auf `ebene` liegt und
//!   über dem bis einschließlich Geschoss `bis` keine Decke liegt.
//! - Ein **Rücksprung** ist derselbe Ausschnitt am Gebäuderand, etwa eine
//!   Terrasse vor einem zurückgesetzten Obergeschoss.
//!
//! Lufträume und Rücksprünge schneiden die Decken der Geschosse darüber aus
//! und zählen dort nicht zur Raumfläche. Gezählt wird nur, wo ein Boden liegt.
//! Änderungen laufen ausschließlich über [`auftrag::Auftrag`], damit Hand-
//! und Agentenänderungen denselben geprüften und mit Strg+Z zurücknehmbaren
//! Weg nehmen. Maße in Metern.
use crate::detail::Book;
use crate::treppe::Kennung;
use crate::kern::Pt;
use crate::platte::decke::{geometrie, Decke, Decken, Oeffnung};
pub(crate) use crate::stuetze::Hoehen;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub(crate) mod ansicht;
pub(crate) mod auftrag;
pub(crate) mod folgen;
pub(crate) mod griffe;
pub(crate) mod platte;
mod bedienung;
#[cfg(test)]
mod bedientest;
#[cfg(test)]
pub(crate) mod plattentest;
#[cfg(test)]
mod tests;

pub(crate) use auftrag::{Auftrag, Ziel};
pub(crate) use bedienung::Werkzeug;

type R<T> = Result<T, String>;

/// Kleinste Fläche in m², die als Überdeckung zählt.
pub(crate) const EPS: f64 = 1e-6;
/// Kleinster und größter Betrag des Höhenversatzes.
pub(crate) const VERSATZ: (f64, f64) = (0.05, 6.);
/// Zulässige Abweichung zwischen Podest und Teilgeschoss.
pub(crate) const PODEST_TOLERANZ: f64 = 0.005;

fn meter(v: f64) -> String {
    format!("{v:+.2} m").replace('.', ",")
}

/// Halbebene mit eigenem Fertigfußboden.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Teilgeschoss {
    pub id: u32,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// Geschoss, zu dem die Halbebene gehört.
    pub ebene: usize,
    /// Fertigfußboden über (positiv) oder unter dem des Geschosses.
    pub versatz: f64,
    pub kontur: Vec<Pt>,
    /// Mehrschichtige Decke, die den Boden bildet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decke: Option<u32>,
    /// Treppe (unteres Geschoss), deren Podest auf dieser Höhe liegt.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub podest: Option<usize>,
    /// BIM-27 · Nummer dieser Treppe im Geschosspaar. 0 steht nicht in der Datei.
    #[serde(default, skip_serializing_if = "crate::treppe::null")]
    pub podest_nr: u32,
}
impl Teilgeschoss {
    /// Treppe, an deren Podest die Halbebene gebunden ist.
    pub fn podesttreppe(&self) -> Option<Kennung> {
        self.podest.map(|lower| Kennung { lower, nr: self.podest_nr })
    }
    pub fn kennung(&self) -> String {
        format!("TG-{:02}", self.id)
    }
    /// Name für Listen, etwa „Galerie“ oder „TG-01“.
    pub fn titel(&self) -> String {
        if self.name.trim().is_empty() {
            self.kennung()
        } else {
            format!("{} · {}", self.kennung(), self.name.trim())
        }
    }
    /// Fertigfußboden absolut.
    pub fn z(&self, h: &Hoehen) -> f64 {
        h.z(self.ebene) + self.versatz
    }
    /// Lichte Höhe bis zur Unterkante der Decke über dem Geschoss.
    pub fn licht(&self, h: &Hoehen) -> f64 {
        h.decke_unten(self.ebene) - self.z(h)
    }
    pub fn flaeche(&self) -> f64 {
        crate::platte::flaeche(&self.kontur)
    }
    fn pruefe(&self, h: &Hoehen) -> R<()> {
        crate::platte::pruefe(&self.kontur)?;
        if self.ebene >= h.anzahl() {
            return Err(format!("Geschoss {} gibt es nicht.", self.ebene + 1));
        }
        if !self.versatz.is_finite() || !(VERSATZ.0..=VERSATZ.1).contains(&self.versatz.abs()) {
            return Err("Der Höhenversatz liegt zwischen 5 cm und 6 m, nach oben oder unten.".into());
        }
        if self.versatz > 0. && self.licht(h) < 0.5 {
            return Err(format!(
                "Über dem Teilgeschoss bleiben nur {:.2} m bis zur Decke.",
                self.licht(h)
            )
            .replace('.', ","));
        }
        if self.name.chars().count() > 60 {
            return Err("Der Name hat höchstens 60 Zeichen.".into());
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Art {
    /// Offener Bereich im Inneren über mehrere Geschosse.
    #[default]
    Luftraum,
    /// Zurückgesetzter Bereich am Gebäuderand.
    Ruecksprung,
    /// BIM-16: Deckenöffnung eines Schachts. Das Bauteil führt sie.
    Schacht,
    /// BIM-16: Deckenöffnung über einer Rampe. Das Bauteil führt sie.
    Rampe,
}
impl Art {
    /// Arten, die von Hand gezeichnet werden.
    pub const ALLE: [Self; 2] = [Self::Luftraum, Self::Ruecksprung];
    pub fn label(self) -> &'static str {
        match self {
            Self::Luftraum => "Luftraum",
            Self::Ruecksprung => "Rücksprung",
            Self::Schacht => "Schachtöffnung",
            Self::Rampe => "Rampenöffnung",
        }
    }
    fn kurz(self) -> &'static str {
        match self {
            Self::Luftraum => "L",
            Self::Ruecksprung => "R",
            Self::Schacht => "SÖ",
            Self::Rampe => "RÖ",
        }
    }
    /// BIM-16: Der Bereich folgt einem Schacht oder einer Rampe und ändert
    /// sich nur mit diesem Bauteil.
    pub fn gefuehrt(self) -> bool {
        matches!(self, Self::Schacht | Self::Rampe)
    }
}

/// Bereich ohne Decke über einem Boden.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bereich {
    pub id: u32,
    #[serde(default)]
    pub art: Art,
    /// Geschoss mit dem Boden des Bereichs.
    pub ebene: usize,
    /// Oberstes Geschoss, dessen Decke offen bleibt.
    pub bis: usize,
    pub kontur: Vec<Pt>,
}
impl Bereich {
    pub fn kennung(&self) -> String {
        format!("{}-{:02}", self.art.kurz(), self.id)
    }
    /// Name der Öffnung, die der Bereich in den Decken darüber hält.
    pub fn oeffnung(&self) -> String {
        format!("{} {}", self.art.label(), self.kennung())
    }
    pub fn flaeche(&self) -> f64 {
        crate::platte::flaeche(&self.kontur)
    }
    /// Der Boden von Geschoss `ebene` fehlt im Bereich.
    pub fn offen_auf(&self, ebene: usize) -> bool {
        self.ebene < ebene && ebene <= self.bis
    }
    fn pruefe(&self, h: &Hoehen) -> R<()> {
        crate::platte::pruefe(&self.kontur)?;
        if self.bis >= h.anzahl() || self.ebene >= self.bis {
            let (ein, sein) = if self.art.gefuehrt() { ("Eine", "ihrem") } else { ("Ein", "seinem") };
            return Err(format!(
                "{ein} {} braucht mindestens ein Geschoss über {sein} Boden.",
                self.art.label()
            ));
        }
        Ok(())
    }
}

/// Alle Teilgeschosse, Lufträume und Rücksprünge des Projekts.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Teilebenen {
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub teile: BTreeMap<u32, Teilgeschoss>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub bereiche: BTreeMap<u32, Bereich>,
}

/// Öffnung, die ein Teilgeschoss in der Decke seines Geschosses hält.
fn teiloeffnung(t: &Teilgeschoss) -> String {
    format!("Teilgeschoss {}", t.kennung())
}
/// Von BIM-11 verwaltete Öffnungen, erkennbar am Namen.
fn verwaltet(name: &str) -> bool {
    ["Luftraum L-", "Rücksprung R-", "Teilgeschoss TG-", "Schachtöffnung SÖ-", "Rampenöffnung RÖ-"]
        .iter()
        .any(|p| name.starts_with(p))
}

impl Teilebenen {
    pub fn is_empty(&self) -> bool {
        self.teile.is_empty() && self.bereiche.is_empty()
    }
    pub fn naechstes_teil(&self) -> u32 {
        self.teile.keys().next_back().map_or(1, |k| k + 1)
    }
    pub fn naechster_bereich(&self) -> u32 {
        self.bereiche.keys().next_back().map_or(1, |k| k + 1)
    }
    pub fn teile_auf(&self, ebene: usize) -> impl Iterator<Item = &Teilgeschoss> {
        self.teile.values().filter(move |t| t.ebene == ebene)
    }
    /// Teilgeschoss des Geschosses, in dem der Punkt liegt.
    pub fn teil_bei(&self, ebene: usize, p: Pt) -> Option<&Teilgeschoss> {
        self.teile_auf(ebene).find(|t| innen(&t.kontur, p))
    }
    /// Von Hand gezeichnete Lufträume und Rücksprünge, ohne die Öffnungen,
    /// die Schacht und Rampe führen (BIM-16).
    pub fn freie(&self) -> impl Iterator<Item = &Bereich> {
        self.bereiche.values().filter(|b| !b.art.gefuehrt())
    }
    /// Bereich mit Boden oder Ausschnitt auf diesem Geschoss am Punkt.
    pub fn bereich_bei(&self, ebene: usize, p: Pt) -> Option<&Bereich> {
        self.bereiche
            .values()
            .filter(|b| b.ebene <= ebene && ebene <= b.bis)
            .find(|b| innen(&b.kontur, p))
    }
    /// Fläche eines Raums auf `ebene`, unter der kein Boden liegt.
    pub fn abzug(&self, ebene: usize, raum: &[Pt]) -> f64 {
        self.bereiche
            .values()
            .filter(|b| b.offen_auf(ebene))
            .map(|b| schnittflaeche(raum, &b.kontur))
            .sum::<f64>()
            .min(crate::platte::flaeche(raum))
    }
    /// Prüfung beim Öffnen und nach jedem Auftrag.
    pub fn pruefe(&self, h: &Hoehen) -> R<()> {
        if self.teile.len() > 256 || self.bereiche.len() > 256 {
            return Err("Mehr als 256 Teilgeschosse oder Lufträume im Projekt.".into());
        }
        let teile: Vec<_> = self.teile.values().collect();
        for (k, t) in teile.iter().enumerate() {
            if self.teile.get(&t.id) != Some(*t) {
                return Err("Kennung eines Teilgeschosses passt nicht.".into());
            }
            t.pruefe(h).map_err(|e| format!("{}: {e}", t.kennung()))?;
            if let Some(o) = teile[..k]
                .iter()
                .find(|o| o.ebene == t.ebene && schnittflaeche(&o.kontur, &t.kontur) > EPS)
            {
                return Err(format!("{} überdeckt {}.", t.kennung(), o.kennung()));
            }
        }
        let bereiche: Vec<_> = self.bereiche.values().collect();
        for (k, b) in bereiche.iter().enumerate() {
            b.pruefe(h).map_err(|e| format!("{}: {e}", b.kennung()))?;
            if let Some(o) = bereiche[..k].iter().find(|o| {
                o.ebene < b.bis && b.ebene < o.bis && schnittflaeche(&o.kontur, &b.kontur) > EPS
            }) {
                return Err(format!(
                    "{} überdeckt {}. Die Fläche würde doppelt abgezogen.",
                    b.kennung(),
                    o.kennung()
                ));
            }
        }
        Ok(())
    }

    /// Öffnungen, die diese Decke nach dem Modell haben muss: Name und Kontur.
    fn soll(&self, d: &Decke) -> Vec<(String, Vec<Pt>)> {
        let eigen = self.teile.values().any(|t| t.decke == Some(d.id));
        let mut out: Vec<(String, Vec<Pt>)> = self
            .bereiche
            .values()
            .filter(|b| b.offen_auf(d.ebene))
            .map(|b| (b.oeffnung(), b.kontur.clone()))
            .collect();
        if !eigen {
            // Wo eine Halbebene liegt, endet die Decke des Geschosses.
            out.extend(self.teile_auf(d.ebene).map(|t| (teiloeffnung(t), t.kontur.clone())));
        }
        out.retain(|(_, k)| geometrie::treffer(d, k) > EPS);
        out
    }

    /// Führt die Öffnungen aller Decken nach. Eine Decke, die dadurch
    /// ungültig würde, steht mit ihrer Meldung im Fehler. Liefert die Zahl
    /// der geänderten Decken.
    pub fn abgleichen(&self, decken: &mut Decken) -> R<usize> {
        let mut geaendert = 0;
        for d in decken.liste.values_mut() {
            let soll = self.soll(d);
            let mut neu = d.clone();
            neu.oeffnungen
                .retain(|o| !verwaltet(&o.name) || soll.iter().any(|(n, _)| *n == o.name));
            for (name, kontur) in soll {
                match neu.oeffnungen.iter_mut().find(|o| o.name == name) {
                    Some(o) => {
                        o.kontur = kontur;
                        o.schichten = None;
                    }
                    None => {
                        let id = neu.oeffnungen.iter().map(|o| o.id).max().unwrap_or(0) + 1;
                        neu.oeffnungen.push(Oeffnung { id, name, kontur, schichten: None });
                    }
                }
            }
            if neu != *d {
                neu.pruefe().map_err(|e| format!("Decke D-{:02}: {e}", d.id))?;
                *d = neu;
                geaendert += 1;
            }
        }
        Ok(geaendert)
    }

    /// Wie [`Self::abgleichen`], lässt aber Decken unverändert, die den
    /// Ausschnitt nicht aufnehmen können. Für Aufträge an Decken selbst.
    pub fn abgleichen_soweit(&self, decken: &mut Decken) {
        if self.is_empty() {
            return;
        }
        let ids: Vec<u32> = decken.liste.keys().copied().collect();
        for id in ids {
            let mut eine = Decken::default();
            eine.liste.insert(id, decken.liste[&id].clone());
            if self.abgleichen(&mut eine).is_ok() {
                decken.liste.extend(eine.liste);
            }
        }
    }
}

/// Punkt im Polygon (gerade-ungerade Regel).
pub(crate) fn innen(k: &[Pt], p: Pt) -> bool {
    crate::platte::decke::werkzeug::innen(k, p)
}

/// Gemeinsame Fläche zweier einfacher Polygone in m².
pub(crate) fn schnittflaeche(a: &[Pt], b: &[Pt]) -> f64 {
    use i_overlay::{
        core::{fill_rule::FillRule, overlay_rule::OverlayRule},
        float::single::SingleFloatOverlay,
    };
    if a.len() < 3 || b.len() < 3 {
        return 0.;
    }
    let ring = |p: &[Pt]| p.iter().map(|p| [p.x, p.y]).collect::<Vec<[f64; 2]>>();
    let formen = vec![vec![ring(a)]].overlay_as::<i64>(
        &vec![ring(b)],
        OverlayRule::Intersect,
        FillRule::NonZero,
    );
    // Äußerer Ring minus Löcher je Teilfläche.
    formen
        .iter()
        .map(|form| {
            form.iter()
                .enumerate()
                .map(|(i, r)| {
                    let p: Vec<Pt> = r.iter().map(|[x, y]| Pt::new(*x, *y)).collect();
                    let f = crate::platte::flaeche(&p);
                    if i == 0 {
                        f
                    } else {
                        -f
                    }
                })
                .sum::<f64>()
                .max(0.)
        })
        .sum()
}

/// Höhe des Zwischenpodests der Treppe ab Geschoss `lower` über dessen
/// Fertigfußboden. `None` ohne Treppe oder ohne Podest.
///
/// Schnittstelle zu BIM-16: gelesen werden nur `House::treppe`,
/// `Stair::stufen` und `Stair::rise`. Das Podest ist der Auftritt `j` mit
/// `podest == true`, seine Oberkante liegt `(j + 1)` Steigungen über dem
/// Antritt.
pub(crate) fn podesthoehe(book: &Book, k: impl Into<Kennung>) -> Option<f64> {
    let h = book.house.as_ref()?;
    let s = h.treppe(k)?;
    let j = s.stufen().iter().position(|v| v.podest)?;
    Some((j + 1) as f64 * s.rise(h))
}

/// Grundriss des Zwischenpodests der Treppe ab Geschoss `lower`.
pub(crate) fn podestflaeche(book: &Book, k: impl Into<Kennung>) -> Option<Vec<Pt>> {
    let s = book.house.as_ref()?.treppe(k)?;
    s.stufen().into_iter().find(|v| v.podest).map(|v| v.ecken)
}

/// Befund der Kontrolle zwischen Halbebenen, Treppen und Decken.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Befund {
    pub(crate) ziel: Ziel,
    pub(crate) text: String,
    /// `false` ist eine bestandene Kontrolle, `true` ein offener Punkt.
    pub(crate) offen: bool,
}

/// Kontrolle nach Änderungen an Treppe, Geschosshöhe oder Decken. Ändert
/// nichts. BIM-16 kann sie nach einem Treppenauftrag aufrufen.
pub(crate) fn kontrolle(book: &Book) -> Vec<Befund> {
    let h = Hoehen::aus(book);
    let m = &book.teilebenen;
    let mut out = Vec::new();
    for t in m.teile.values() {
        let ziel = Ziel::Teil(t.id);
        if t.decke.is_none_or(|d| !book.decken.liste.contains_key(&d)) {
            out.push(Befund {
                ziel,
                text: format!("{} hat keine Decke als Boden.", t.kennung()),
                offen: true,
            });
        }
        let Some(k) = t.podesttreppe() else {
            continue;
        };
        let (treppe, name) = (k.wort(), crate::gebaeude::name(k.lower));
        match podesthoehe(book, k) {
            None => out.push(Befund {
                ziel,
                text: format!("{}: Die {treppe} ab {name} hat kein Podest mehr.", t.kennung()),
                offen: true,
            }),
            Some(p) => {
                let soll = h.z(k.lower) + p;
                let d = t.z(&h) - soll;
                out.push(if d.abs() <= PODEST_TOLERANZ {
                    Befund {
                        ziel,
                        text: format!(
                            "{} liegt auf dem Podest der {treppe} ab {name} ({}).",
                            t.kennung(),
                            crate::gebaeude::elevation(soll)
                        ),
                        offen: false,
                    }
                } else {
                    Befund {
                        ziel,
                        text: format!(
                            "{} liegt {} neben dem Podest der {treppe} ab {name}.",
                            t.kennung(),
                            meter(d)
                        ),
                        offen: true,
                    }
                });
            }
        }
    }
    out
}

/// BIM-16: Ziel einer Treppe, die auf einer Halbebene endet.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Treppenziel {
    /// Steighöhe ab dem Fertigfußboden des unteren Geschosses.
    pub hoehe: f64,
    /// Geschoss, zu dem die Halbebene gehört.
    pub ebene: usize,
    pub kontur: Vec<Pt>,
    /// Die Treppe führt durch die Decke über dem unteren Geschoss.
    pub durch_decke: bool,
}

/// Prüft, ob eine Treppe ab Geschoss `lower` auf der Halbebene `teil` enden
/// kann, und nennt Steighöhe und Austrittsfläche. Ändert nichts.
pub(crate) fn treppenziel(book: &Book, lower: usize, teil: u32) -> R<Treppenziel> {
    let t = book
        .teilebenen
        .teile
        .get(&teil)
        .ok_or_else(|| format!("Das Teilgeschoss TG-{teil:02} gibt es nicht."))?;
    if t.ebene != lower && t.ebene != lower + 1 {
        return Err(format!(
            "{} gehört zu {}. Die Treppe ab {} erreicht es nicht.",
            t.kennung(),
            crate::gebaeude::name(t.ebene),
            crate::gebaeude::name(lower)
        ));
    }
    let h = Hoehen::aus(book);
    let hoehe = t.z(&h) - h.z(lower);
    if hoehe < 0.3 {
        return Err(format!(
            "{} liegt nur {} über {}. Für eine Treppe sind mindestens 0,30 m nötig.",
            t.kennung(),
            meter(hoehe),
            crate::gebaeude::name(lower)
        ));
    }
    Ok(Treppenziel { hoehe, ebene: t.ebene, kontur: t.kontur.clone(), durch_decke: t.ebene > lower })
}

/// Räume eines Geschosses mit der Fläche, unter der wirklich ein Boden
/// liegt. Wie [`crate::raeume::mit_oeffnung`], zusätzlich ohne Lufträume und
/// Rücksprünge der Geschosse darunter.
pub(crate) fn raeume(doc: &crate::kern::Doc, book: &Book, ebene: usize) -> Vec<crate::raeume::Raum> {
    let mut rooms = crate::raeume::mit_oeffnung(doc, book.house.as_ref(), ebene);
    bereinigen(book, ebene, &mut rooms);
    rooms
}

/// Zieht Lufträume und Rücksprünge von bereits erkannten Räumen ab.
pub(crate) fn bereinigen(book: &Book, ebene: usize, rooms: &mut [crate::raeume::Raum]) {
    if book.teilebenen.bereiche.is_empty() {
        return;
    }
    for r in rooms {
        r.flaeche = (r.flaeche - book.teilebenen.abzug(ebene, &r.punkte)).max(0.);
    }
}
