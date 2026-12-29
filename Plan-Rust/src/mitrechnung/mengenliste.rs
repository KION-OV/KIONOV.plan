//! KOS-02 · Mengen je Bauteil als Zahlen mit dauerhafter Kennung.
//!
//! Ein neues Bauteil braucht hier genau eine Zeile in [`QUELLEN`] und eine
//! Funktion, die seine vorhandenen Zahlen in [`Posten`] übersetzt. Geometrie
//! rechnet diese Datei nicht. Bestand, Rückbau und Neubau ordnet [`einordnen`]
//! für alle Quellen gleich zu.

mod abdruck;
mod anbau;
mod ausbau;
mod aussen; // KOS-03
mod dach;
mod keller; // KOS-03
mod platten;
mod technik;
#[cfg(test)]
mod tests;
mod tragwerk;
mod waende;

pub(crate) use anbau::GLASVORDACH;
pub(crate) use waende::klassenzahl;

use super::{Abbruch, Modellstand};
use crate::{
    detail::Book,
    kern::Doc,
    phasen::stufen::{self, Stufen},
};
use abdruck::Abdruck;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, sync::Arc};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Einheit {
    Stueck,
    Meter,
    Quadratmeter,
    Kubikmeter,
    Kilogramm,
}
impl Einheit {
    pub const ALLE: [Self; 5] =
        [Self::Stueck, Self::Meter, Self::Quadratmeter, Self::Kubikmeter, Self::Kilogramm];
    pub fn kurz(self) -> &'static str {
        match self {
            Self::Stueck => "Stk.",
            Self::Meter => "m",
            Self::Quadratmeter => "m²",
            Self::Kubikmeter => "m³",
            Self::Kilogramm => "kg",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) enum Zustand {
    #[default]
    Neubau,
    /// Bleibt stehen und kostet nichts.
    Bestand,
    Rueckbau,
    /// Im Bestand ist nur ein Teil der Bauteile festgehalten. Ob dieses schon
    /// steht, weiß nur der Mensch.
    Ungeklaert,
}
impl Zustand {
    pub fn titel(self) -> &'static str {
        match self {
            Self::Neubau => "Neubau",
            Self::Bestand => "Bestand",
            Self::Rueckbau => "Rückbau",
            Self::Ungeklaert => "Bestand oder Neubau offen",
        }
    }
}

/// Bezug zu einem Preis am einzelnen Bauteil aus MEN-01.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Einzel {
    pub schluessel: String,
    /// Abrechnungsmenge ohne Übermessung in `einheit`.
    pub basis: f64,
    pub einheit: Einheit,
    /// Öffnungen mit Nummer und Fläche, die übermessen werden können.
    pub oeffnungen: Vec<(u32, f64)>,
    /// Schichtdicke in Metern.
    pub tiefe: f64,
}

/// Eine Menge eines Bauteils. Mehrere Posten können zum selben Bauteil gehören.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Posten {
    /// Dauerhafte Kennung, unabhängig von laufenden Nummern im Plan.
    pub kennung: String,
    pub geschoss: usize,
    /// Objektnummer im Geschoss, wenn der Posten zu einem Objekt gehört.
    pub objekt: Option<u32>,
    /// Bauteilart, etwa `wand/kern`, `wand/daemmung`, `decke/platte` oder `dach/eindeckung`.
    pub art: String,
    /// Schlüssel des Baustoffs, wie ihn Schichten und IFC verwenden.
    pub baustoff: Option<String>,
    pub bezeichnung: String,
    pub menge: f64,
    pub einheit: Einheit,
    /// Schicht- oder Bauteildicke in Metern, wenn der Preis davon abhängt.
    pub dicke: Option<f64>,
    /// Kurzer Rechenweg mit Abzügen.
    pub herleitung: String,
    /// Dieselbe Leistung in anderen Einheiten, etwa Fläche und Volumen.
    pub weitere: Vec<(Einheit, f64)>,
    pub zustand: Zustand,
    pub einzel: Option<Einzel>,
    /// Warum sich die Menge nicht bestimmen lässt. Sie zählt dann nie als null.
    pub offen: Option<String>,
}
impl Posten {
    pub fn neu(
        kennung: impl Into<String>,
        geschoss: usize,
        art: &str,
        bezeichnung: impl Into<String>,
        (menge, einheit): (f64, Einheit),
    ) -> Self {
        Self {
            kennung: kennung.into(),
            geschoss,
            objekt: None,
            art: art.into(),
            baustoff: None,
            bezeichnung: bezeichnung.into(),
            menge,
            einheit,
            dicke: None,
            herleitung: String::new(),
            weitere: Vec::new(),
            zustand: Zustand::Neubau,
            einzel: None,
            offen: None,
        }
    }
    pub fn am(mut self, objekt: u32) -> Self {
        self.objekt = Some(objekt);
        self
    }
    pub fn aus(mut self, baustoff: impl Into<String>) -> Self {
        self.baustoff = Some(baustoff.into());
        self
    }
    pub fn dick(mut self, meter: f64) -> Self {
        self.dicke = (meter > 1e-9).then_some(meter);
        self
    }
    pub fn auch(mut self, menge: f64, einheit: Einheit) -> Self {
        self.weitere.push((einheit, menge));
        self
    }
    pub fn weil(mut self, herleitung: impl Into<String>) -> Self {
        self.herleitung = herleitung.into();
        self
    }
    pub fn fehlt(mut self, grund: impl Into<String>) -> Self {
        self.offen = Some(grund.into());
        self
    }
    /// Dieselbe Menge in einer anderen Einheit. `None`, wenn das Bauteil sie
    /// nicht hergibt.
    pub fn menge_in(&self, einheit: Einheit) -> Option<f64> {
        if self.offen.is_some() {
            return None;
        }
        if self.einheit == einheit {
            return Some(self.menge);
        }
        if let Some((_, m)) = self.weitere.iter().find(|w| w.0 == einheit) {
            return Some(*m);
        }
        let d = self.dicke?;
        match (self.einheit, einheit) {
            (Einheit::Quadratmeter, Einheit::Kubikmeter) => Some(self.menge * d),
            (Einheit::Kubikmeter, Einheit::Quadratmeter) => Some(self.menge / d),
            _ => None,
        }
    }
    /// Bauteilgruppe, der erste Teil der Bauteilart.
    pub fn gruppe(&self) -> &str {
        self.art.split('/').next().unwrap_or_default()
    }
    fn gueltig(&self) -> bool {
        self.offen.is_some()
            || (self.menge.is_finite()
                && self.menge > 1e-9
                && self.weitere.iter().all(|w| w.1.is_finite()))
    }
}

/// Was eine Quelle liest. Danach richtet sich, wann ihr Ergebnis weiter gilt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Umfang {
    /// Grundriss, Platten und Angaben eines Geschosses. Läuft je Geschoss.
    Geschoss,
    /// Nur Projektdaten ohne Grundrisse.
    Projekt,
    /// Alles. Jede Änderung rechnet neu.
    Alles,
}
struct Quelle {
    umfang: Umfang,
    /// Die Bauteile stehen im festgehaltenen Bestand und haben eine Stufe.
    im_bestand: bool,
    /// Die Quelle kennt Bestand, Planung und Rückbau selbst.
    eigen: bool,
    posten: fn(&Umgebung) -> Vec<Posten>,
}
struct Umgebung<'a> {
    /// Aktives Geschoss, wie es alle Fachberechnungen erwarten.
    doc: &'a Doc,
    book: &'a Book,
    ix: usize,
}
impl<'a> Umgebung<'a> {
    fn plan(&self) -> &'a Doc {
        self.book.house.as_ref().map_or(self.doc, |h| h.doc(self.doc, self.ix))
    }
    fn kennung(&self, slot: &str) -> String {
        self.book.identity.key(slot)
    }
}

const fn quelle(umfang: Umfang, im_bestand: bool, posten: fn(&Umgebung) -> Vec<Posten>) -> Quelle {
    Quelle { umfang, im_bestand, eigen: false, posten }
}
/// KOS-03 · Außenbereich mit eigenem Zustand je Bauteil.
const fn eigen(umfang: Umfang, posten: fn(&Umgebung) -> Vec<Posten>) -> Quelle {
    Quelle { umfang, im_bestand: false, eigen: true, posten }
}
/// Alle Bauteile, die in die Kosten eingehen.
static QUELLEN: &[Quelle] = &[
    quelle(Umfang::Geschoss, true, waende::schichten),
    quelle(Umfang::Geschoss, true, waende::objekte),
    quelle(Umfang::Geschoss, false, platten::geschossplatte),
    quelle(Umfang::Geschoss, false, platten::fussboden),
    quelle(Umfang::Geschoss, false, ausbau::bekleidungen),
    quelle(Umfang::Projekt, false, platten::dachplatte),
    quelle(Umfang::Projekt, false, platten::schichtdecken),
    quelle(Umfang::Projekt, false, dach::koerper),
    quelle(Umfang::Projekt, false, dach::gefaelledaemmung),
    quelle(Umfang::Projekt, false, dach::begruenung),
    quelle(Umfang::Projekt, false, dach::einbauten),
    quelle(Umfang::Projekt, false, dach::sparrenlage),
    quelle(Umfang::Projekt, false, dach::traufholz),
    quelle(Umfang::Alles, false, dach::raender),
    quelle(Umfang::Alles, false, dach::sicherheit),
    quelle(Umfang::Projekt, false, tragwerk::staebe),
    quelle(Umfang::Projekt, false, tragwerk::fundamente),
    quelle(Umfang::Projekt, false, tragwerk::treppen),
    quelle(Umfang::Projekt, false, tragwerk::erschliessung),
    quelle(Umfang::Alles, false, ausbau::fassaden),
    quelle(Umfang::Projekt, false, ausbau::moebel),
    quelle(Umfang::Alles, false, technik::netz),
    quelle(Umfang::Projekt, false, technik::solar),
    eigen(Umfang::Projekt, technik::erdbau),
    quelle(Umfang::Alles, false, anbau::balkone),
    quelle(Umfang::Alles, false, anbau::vorbauten),
    quelle(Umfang::Projekt, false, anbau::hallen),
    quelle(Umfang::Alles, false, keller::bauteile),
    quelle(Umfang::Alles, false, keller::schornsteine),
    eigen(Umfang::Projekt, aussen::freianlagen),
    eigen(Umfang::Alles, aussen::leitungen),
];

/// Ergebnisse des letzten Laufs. Unveränderte Teile gelten weiter.
#[derive(Default)]
pub(crate) struct Speicher {
    stand: Option<Abdruck>,
    teile: BTreeMap<(usize, usize), Arc<Vec<Posten>>>,
    /// Neu gerechnete und wiederverwendete Teile des letzten Laufs.
    pub neu: usize,
    pub gleich: usize,
}
impl Speicher {
    /// Alle Mengen des Projekts. `None`, wenn der Lauf abgebrochen wurde. Der
    /// Speicher bleibt dann unverändert.
    pub fn liste(&mut self, doc: &Doc, book: &Book, abbruch: &Abbruch) -> Option<Vec<Posten>> {
        let geschosse = book.house.as_ref().map_or(1, |h| h.levels.len());
        let stand = Abdruck::neu(doc, book);
        let alt = self.stand.as_ref().map(|a| a.vergleich(&stand));
        let mut teile = BTreeMap::new();
        let (mut neu, mut gleich) = (0, 0);
        for (nr, q) in QUELLEN.iter().enumerate() {
            let laeufe = if q.umfang == Umfang::Geschoss { geschosse } else { 1 };
            for ix in 0..laeufe {
                if abbruch.gesetzt() {
                    return None;
                }
                let gilt = alt.as_ref().is_some_and(|v| match q.umfang {
                    Umfang::Geschoss => v.geschoss(ix),
                    Umfang::Projekt => v.projekt(),
                    Umfang::Alles => v.alles(),
                });
                let teil = match self.teile.get(&(nr, ix)).filter(|_| gilt) {
                    Some(t) => {
                        gleich += 1;
                        t.clone()
                    }
                    None => {
                        neu += 1;
                        let mut t = (q.posten)(&Umgebung { doc, book, ix });
                        t.retain(Posten::gueltig);
                        Arc::new(t)
                    }
                };
                teile.insert((nr, ix), teil);
            }
        }
        let stufen = stufen::lesen(doc, book);
        let mut out = Vec::with_capacity(teile.values().map(|t| t.len()).sum());
        for (&(nr, _), t) in &teile {
            out.extend(t.iter().cloned().map(|mut p| {
                if !QUELLEN[nr].eigen {
                    p.zustand = einordnen(&p, QUELLEN[nr].im_bestand, stufen.as_ref());
                }
                p
            }));
        }
        if let Some(s) = &stufen {
            out.extend(waende::umbau(book, s));
            out.extend(anbau::balkonrueckbau(s)); // BIM-47
        }
        (self.teile, self.stand, self.neu, self.gleich) = (teile, Some(stand), neu, gleich);
        Some(out)
    }
}
fn einordnen(p: &Posten, im_bestand: bool, stufen: Option<&Stufen>) -> Zustand {
    let Some(s) = stufen else { return Zustand::Neubau };
    // BIM-47: Balkone stehen mit ihrer eigenen Kennung im Bestand.
    let balkon = p.kennung.strip_prefix("balkon/").and_then(|k| k.parse::<u32>().ok());
    if let Some(neu) = balkon.and_then(|id| s.balkone.get(&id)) {
        return if *neu { Zustand::Neubau } else { Zustand::Bestand };
    }
    match p.objekt.filter(|_| im_bestand) {
        Some(id) if s.neu.contains(&(p.geschoss, id)) => Zustand::Neubau,
        Some(_) => Zustand::Bestand,
        None if s.bestand.contains(&p.geschoss) => Zustand::Ungeklaert,
        None => Zustand::Neubau,
    }
}

/// Alle Mengen des Projekts.
pub(crate) fn liste(m: &Modellstand) -> Vec<Posten> {
    Speicher::default().liste(&m.doc, &m.book, &Abbruch::default()).unwrap_or_default()
}

/// Bruttogrundfläche aller Geschosse aus den Einheiten und Flächen (BIM-34),
/// damit überall dieselbe Zahl steht. `None`, solange ein Geschoss keinen
/// geschlossenen Außenumriss hat.
pub(crate) fn bruttogrundflaeche(doc: &Doc, book: &Book) -> Option<f64> {
    crate::einheiten::rechnen(doc, book).gebaeude().bgf.filter(|f| *f > 1e-6)
}

/// Zahl in deutscher Schreibweise für Rechenwege.
pub(crate) fn zahl(v: f64, stellen: usize) -> String {
    format!("{v:.stellen$}").replace('.', ",")
}
