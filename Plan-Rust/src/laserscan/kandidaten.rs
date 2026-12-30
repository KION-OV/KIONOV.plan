//! AUF-15: Bauteilkandidaten aus dem Scan im Projekt. Der Messbefund bleibt
//! nach der Bestätigung unverändert stehen. Aus einer Stütze oder einem
//! Unterzug entsteht dabei ein gewöhnliches Bauteil über die Aufträge des
//! Tragwerks. Weitere Fachmodelle werden über die manuelle Übernahme verknüpft.
use super::{Frame, Register};
use crate::{
    detail::Book,
    stuetze::{self, Teil, Tragwerk},
};
use aufmasskern::{
    kandidaten::{Herkunft, Kandidat, Klasse, Querschnitt},
    Result,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
mod fachauftrag; // KI-10
#[cfg(test)]
mod tests;
mod uebernahme;
mod vorgang;
pub(crate) use fachauftrag::FACHAUFTRAG;
pub(crate) use uebernahme::{Angabe, Ziel};
pub(crate) use vorgang::Vorgang;

const HOECHSTENS: usize = 2000;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "stand", deny_unknown_fields)]
pub(crate) enum Stand {
    #[default]
    Offen,
    Bestaetigt {
        /// Tragwerksteil. Die übrigen Fachmodelle sind über Eintrag::ziel verknüpft.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        teil: Option<Teil>,
    },
    Verworfen {
        grund: String,
    },
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Eintrag {
    pub id: u32,
    /// Prüfsumme des Scanoriginals. Die Punktnummern beziehen sich darauf.
    pub scan: String,
    /// Lage des Scans zum Zeitpunkt der Suche.
    pub bezug: Frame,
    pub toleranz: f64,
    pub kandidat: Kandidat,
    #[serde(default)]
    pub stand: Stand,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ziel: Option<Ziel>,
}
impl Eintrag {
    pub fn kennung(&self) -> String {
        format!("K-{:02}", self.id)
    }
    /// Kurzbeschreibung mit Maß und Unsicherheit.
    pub fn text(&self) -> String {
        format!("{} · {}", self.kennung(), beschreibung(&self.kandidat))
    }
    /// Vergleicht die Messung mit dem heutigen Querschnitt des Bauteils.
    pub fn abweichung(&self, t: &Tragwerk) -> Option<String> {
        let Stand::Bestaetigt { teil: Some(teil) } = &self.stand else {
            return None;
        };
        let heute = match teil {
            Teil::Stuetze(id) => t.stuetzen.get(id).map(|s| &s.querschnitt),
            Teil::Traeger(id) => t.traeger.get(id).map(|s| &s.querschnitt),
        };
        let Some(heute) = heute else {
            return Some(format!("{} ist nicht mehr im Modell.", teil.kennung()));
        };
        let gemessen = bauquerschnitt(&self.kandidat);
        (*heute != gemessen).then(|| {
            format!(
                "{}: gemessen {}, im Modell {}.",
                teil.kennung(),
                gemessen.text(),
                heute.text()
            )
        })
    }
}
fn meter(x: f64) -> String {
    format!("{x:.2} m").replace('.', ",")
}
fn mm(x: f64) -> f64 {
    (x * 1000.).round() / 1000.
}
/// Klasse, Querschnitt mit Unsicherheit und Länge des Kandidaten.
pub(crate) fn beschreibung(k: &Kandidat) -> String {
    let mass = |m: &aufmasskern::kandidaten::Mass| {
        let art = match m.herkunft {
            Herkunft::Gemessen => "",
            _ => " abgeleitet",
        };
        format!(
            "{:.0} ± {:.0} mm{art}",
            m.wert * 1000.,
            (m.unsicherheit * 1000.).ceil()
        )
    };
    let q = match &k.querschnitt {
        Querschnitt::Rechteck { breite, tiefe } => format!("{} × {}", mass(breite), mass(tiefe)),
        Querschnitt::Rund { durchmesser } => format!("Ø {}", mass(durchmesser)),
    };
    let mut s = format!("{} · {q} · {}", k.klasse.name(), meter(k.laenge()));
    if k.angenommen() > 0. {
        s.push_str(&format!(", davon {} angenommen", meter(k.angenommen())));
    }
    s
}
/// Gemessener Querschnitt als Bauteilquerschnitt, auf Millimeter gerundet.
fn bauquerschnitt(k: &Kandidat) -> stuetze::Querschnitt {
    match &k.querschnitt {
        Querschnitt::Rechteck { breite, tiefe } => stuetze::Querschnitt::Rechteck {
            breite: mm(breite.wert),
            tiefe: mm(tiefe.wert),
        },
        Querschnitt::Rund { durchmesser } => stuetze::Querschnitt::Rund {
            durchmesser: mm(durchmesser.wert),
        },
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Kandidaten {
    pub eintraege: BTreeMap<u32, Eintrag>,
}
impl Kandidaten {
    pub fn is_empty(&self) -> bool {
        self.eintraege.is_empty()
    }
    pub fn zum_scan<'a>(&'a self, scan: &'a str) -> impl Iterator<Item = &'a Eintrag> + 'a {
        self.eintraege.values().filter(move |e| e.scan == scan)
    }
    pub fn pruefe(&self, scans: &Register) -> Result<()> {
        if self.eintraege.len() > HOECHSTENS {
            return Err("Zu viele Scankandidaten in diesem Projekt.".into());
        }
        for (id, e) in &self.eintraege {
            let fehler = |t: &str| Err(format!("Scankandidat {}: {t}", e.kennung()));
            if *id == 0 || *id != e.id {
                return fehler("Die Kennung ist widersprüchlich.");
            }
            e.kandidat.pruefe()?;
            e.bezug.validate()?;
            if !(0.001..=0.02).contains(&e.toleranz) {
                return fehler("Der Suchabstand liegt außerhalb von 1 bis 20 mm.");
            }
            let quelle = scans
                .0
                .iter()
                .flat_map(|r| r.sources())
                .find(|s| s.hash == e.scan);
            let Some(quelle) = quelle else {
                return fehler("Der zugehörige Scan fehlt im Projekt.");
            };
            if e.kandidat
                .punkte
                .last()
                .is_some_and(|n| *n > quelle.info.records)
            {
                return fehler("Eine Punktnummer gehört nicht zum Scan.");
            }
            let passt = match (&e.stand, e.kandidat.klasse) {
                (Stand::Bestaetigt { teil: Some(t) }, k) => matches!(
                    (t, k),
                    (Teil::Stuetze(_), Klasse::Stuetze) | (Teil::Traeger(_), Klasse::Unterzug)
                ),
                (Stand::Verworfen { grund }, _) => grund_gueltig(grund),
                _ => true,
            };
            if !passt || !Ziel::passt(e) {
                return fehler("Stand und Klasse passen nicht zusammen.");
            }
        }
        Ok(())
    }
}
fn grund_gueltig(g: &str) -> bool {
    !g.trim().is_empty() && g.len() <= 400
}

/// Neue Kandidaten einer Suche, die noch nicht im Projekt stehen.
pub(crate) fn unbekannt(b: &Book, scan: &str, liste: &[Kandidat]) -> BTreeSet<usize> {
    (0..liste.len())
        .filter(|&i| {
            !b.kandidaten
                .zum_scan(scan)
                .any(|e| dieselben_punkte(&e.kandidat, &liste[i]))
        })
        .collect()
}
/// Beide Kandidaten stützen sich überwiegend auf dieselben Messpunkte.
pub(crate) fn dieselben_punkte(a: &Kandidat, b: &Kandidat) -> bool {
    let gemeinsam = a
        .punkte
        .iter()
        .filter(|n| b.punkte.binary_search(n).is_ok())
        .count();
    2 * gemeinsam > a.punkte.len().min(b.punkte.len())
}
