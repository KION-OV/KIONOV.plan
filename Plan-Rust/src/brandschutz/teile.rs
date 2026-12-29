//! Teile der abgeleiteten Abschnittsgrenze: Seiten, Räume, Wandstücke,
//! Deckenfelder und belegbare Bauteile samt ihren Bezeichnungen.
use super::formen::{self, Formen};
use super::luecken::{Durchdringung, Luecke};
use crate::detail::Book;
use crate::kern::{Kind, Pt};
use std::collections::{BTreeMap, BTreeSet};

/// Was auf einer Seite eines Bauteils liegt.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Seite {
    Abschnitt(u32),
    /// Erkannter Raum ohne Zuordnung.
    Ohne,
    /// Innerhalb des Umrisses, aber kein geschlossener Raum.
    Unerkannt,
    Aussen,
}
impl Seite {
    pub fn titel(self) -> String {
        match self {
            Self::Abschnitt(id) => format!("BA {id}"),
            Self::Ohne => "ohne Abschnitt".into(),
            Self::Unerkannt => "kein Raum erkannt".into(),
            Self::Aussen => "außen".into(),
        }
    }
    pub fn schluessel(self) -> String {
        match self {
            Self::Abschnitt(id) => id.to_string(),
            Self::Ohne => "ohne".into(),
            Self::Unerkannt => "unerkannt".into(),
            Self::Aussen => "aussen".into(),
        }
    }
}
/// Beide Seiten in fester Reihenfolge. Die erste ist immer ein Abschnitt.
pub(crate) type Paar = [Seite; 2];
pub(crate) fn paartitel(p: Paar) -> String {
    format!("{} | {}", p[0].titel(), p[1].titel())
}
/// Grenze nur, wenn mindestens eine Seite ein Abschnitt ist und beide Seiten
/// verschieden sind.
pub(super) fn paar(a: Seite, b: Seite) -> Option<Paar> {
    let p = if a <= b { [a, b] } else { [b, a] };
    (a != b && matches!(p[0], Seite::Abschnitt(_))).then_some(p)
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Raumteil {
    pub ebene: usize,
    pub key: String,
    pub label: String,
    pub abschnitt: Option<u32>,
    pub achsen: Vec<Pt>,
    pub punkte: Vec<Pt>,
    pub mitte: Pt,
    /// Lichte Fläche in m².
    pub flaeche: f64,
    /// Anteil ohne Boden, etwa Treppenloch, Luftraum oder Schacht.
    pub abzug: f64,
}
impl Raumteil {
    pub(super) fn seite(&self) -> Seite {
        self.abschnitt.map_or(Seite::Ohne, Seite::Abschnitt)
    }
}

/// Tür oder Fenster in der Grenze. Stationen laufen entlang des Wandstücks.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Wandoeffnung {
    pub key: String,
    pub id: u32,
    pub kind: Kind,
    pub von: f64,
    pub bis: f64,
    pub unten: f64,
    pub oben: f64,
}
impl Wandoeffnung {
    pub fn flaeche(&self) -> f64 {
        (self.bis - self.von) * (self.oben - self.unten)
    }
    pub fn titel(&self) -> String {
        let art = if self.kind == Kind::Door {
            "Tür"
        } else {
            "Fenster"
        };
        format!("{art} #{}", self.id)
    }
}

/// Wandstück zwischen zwei Knoten des Raumgraphen.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Wandteil {
    pub key: String,
    pub id: u32,
    pub ebene: usize,
    pub a: Pt,
    pub b: Pt,
    pub paar: Paar,
    /// Fertigfußboden absolut.
    pub z: f64,
    /// Wandhöhe, höchstens bis zur Unterkante der Decke.
    pub hoehe: f64,
    /// Lichte Geschosshöhe.
    pub licht: f64,
    pub oeffnungen: Vec<Wandoeffnung>,
}
impl Wandteil {
    pub fn laenge(&self) -> f64 {
        self.a.dist(self.b)
    }
    pub fn netto(&self) -> f64 {
        let ab: f64 = self.oeffnungen.iter().map(Wandoeffnung::flaeche).sum();
        self.laenge() * self.hoehe - ab
    }
    pub fn punkt(&self, station: f64) -> Pt {
        self.a + (self.b - self.a) * (station / self.laenge().max(1e-9))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Deckenoeffnung {
    pub name: String,
    /// Öffnung aus dem Deckenmodell, kein Luftraum und kein Treppenloch.
    pub durchbruch: bool,
    pub formen: Formen,
}

/// Deckenfeld zwischen zwei Seiten. `ebene` ist das Geschoss darüber, die
/// Zahl der Geschosse steht für das Dach.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Deckenteil {
    pub key: String,
    pub ebene: usize,
    pub paar: Paar,
    pub unten: f64,
    pub oben: f64,
    pub flaeche: Formen,
    pub offen: Formen,
    /// Bereich ohne Decke im Modell.
    pub fehlt: Formen,
    pub oeffnungen: Vec<Deckenoeffnung>,
    /// BIM-47: Lichtkuppel, Dachausstieg und andere Einbauten im Dach.
    pub einbauten: Vec<super::dach::Dacheinbau>,
}
impl Deckenteil {
    pub fn netto(&self) -> f64 {
        formen::flaeche(&self.flaeche)
            - formen::flaeche(&self.offen)
            - formen::flaeche(&self.fehlt)
            - self.einbauflaeche()
    }
    pub fn einbauflaeche(&self) -> f64 {
        self.einbauten.iter().map(|e| formen::flaeche(&e.formen)).sum()
    }
    /// Alle Stellen ohne Deckenfläche: offen, nicht gezeichnet oder Einbau.
    pub fn durchlass(&self) -> Formen {
        let f = formen::vereint(&self.offen, &self.fehlt);
        self.einbauten.iter().fold(f, |f, e| formen::vereint(&f, &e.formen))
    }
    pub fn mitte(&self) -> f64 {
        (self.unten + self.oben) * 0.5
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Bauteilart {
    Wand,
    Tuer,
    Fenster,
    Decke,
    /// BIM-47: Einbau im Dach.
    Dacheinbau,
    Leitung,
}

/// Bauteil, zu dem Anforderung und Widerstand belegt werden können.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Bauteil {
    pub key: String,
    pub art: Bauteilart,
    pub titel: String,
    pub paar: Paar,
    /// Nettofläche. Leitungen haben keine.
    pub flaeche: Option<f64>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Grenzen {
    pub raeume: Vec<Raumteil>,
    pub waende: Vec<Wandteil>,
    pub decken: Vec<Deckenteil>,
    pub luecken: Vec<Luecke>,
    /// `None`, wenn das Leitungsnetz nicht auswertbar ist.
    pub durchdringungen: Option<Vec<Durchdringung>>,
    /// Leitungen durch eine modellierte Deckenöffnung (BRA-04). Die Öffnung
    /// selbst steht unter `luecken`.
    pub deckendurchgaenge: Vec<Durchdringung>,
    pub hinweise: Vec<String>,
}
impl Grenzen {
    pub fn paare(&self) -> BTreeSet<Paar> {
        self.waende
            .iter()
            .map(|w| w.paar)
            .chain(self.decken.iter().map(|d| d.paar))
            .collect()
    }
    /// Bauteile je Schlüssel und Seitenpaar, Wandstücke zusammengefasst.
    pub fn bauteile(&self, book: &Book) -> Vec<Bauteil> {
        let mut out: BTreeMap<(Paar, String), Bauteil> = BTreeMap::new();
        let mut dazu = |paar: Paar, art: Bauteilart, key: &str, titel: String, f: Option<f64>| {
            let b = out
                .entry((paar, key.to_string()))
                .or_insert_with(|| Bauteil {
                    key: key.into(),
                    art,
                    titel,
                    paar,
                    flaeche: None,
                });
            if let Some(f) = f {
                b.flaeche = Some(b.flaeche.unwrap_or(0.) + f);
            }
        };
        for w in &self.waende {
            let ort = ebenenname(book, w.ebene);
            dazu(
                w.paar,
                Bauteilart::Wand,
                &w.key,
                format!("Wand #{} · {ort}", w.id),
                Some(w.netto()),
            );
            for o in &w.oeffnungen {
                let art = if o.kind == Kind::Door {
                    Bauteilart::Tuer
                } else {
                    Bauteilart::Fenster
                };
                dazu(
                    w.paar,
                    art,
                    &o.key,
                    format!("{} · {ort}", o.titel()),
                    Some(o.flaeche()),
                );
            }
        }
        for d in &self.decken {
            dazu(
                d.paar,
                Bauteilart::Decke,
                &d.key,
                deckentitel(book, d.ebene),
                Some(d.netto()),
            );
            for e in &d.einbauten {
                let f = formen::flaeche(&e.formen);
                dazu(d.paar, Bauteilart::Dacheinbau, &e.key, format!("{} · Dach", e.name), Some(f));
            }
        }
        for x in self.durchdringungen.iter().flatten() {
            dazu(x.paar, Bauteilart::Leitung, &x.key, x.titel.clone(), None);
        }
        out.into_values().collect()
    }
}

pub(crate) fn ebenenname(book: &Book, ebene: usize) -> String {
    book.house
        .as_ref()
        .filter(|h| ebene < h.levels.len())
        .map_or_else(|| crate::gebaeude::name(ebene), |h| h.name(ebene))
}
pub(crate) fn deckentitel(book: &Book, ebene: usize) -> String {
    let n = book.house.as_ref().map_or(1, |h| h.levels.len());
    if ebene == 0 {
        format!("Boden {}", ebenenname(book, 0))
    } else if ebene >= n {
        "Dach".into()
    } else {
        format!("Decke über {}", ebenenname(book, ebene - 1))
    }
}
