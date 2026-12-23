//! Verbraucher und Zentralen aus dem Modell. Eine Leuchte der Zeichnung und
//! ihr gebundener Netzpunkt sind derselbe Verbraucher.
use super::Leitungsnetz;
use crate::{
    detail::Book,
    kern::{Doc, Kind},
    netze::Network,
};
use serde::Serialize;
use std::collections::BTreeMap;

/// Sprungziel eines Eintrags.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub(crate) enum Ziel {
    /// Punkt im Grundriss mit Ebene und Nummer.
    Bauteil(usize, u32),
    /// Punkt im Leitungsnetz.
    Netzpunkt(u32),
    /// Strecke im Leitungsnetz.
    Strecke(u32),
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct Verbraucher {
    pub name: String,
    pub ebene: usize,
    pub ebenenname: String,
    pub raum: Option<String>,
    /// Anschlussleistung in W. `None` heißt fehlend und zählt nicht als null.
    pub leistung: Option<f64>,
    /// Faktor des Verbrauchers aus dem Leitungsnetz.
    pub faktor: f64,
    pub ziel: Ziel,
    /// Punkt im Leitungsnetz. Dort beginnt der Verlegeweg.
    pub netzpunkt: Option<u32>,
    /// Gruppe aus Technik oder Netz. Vorschlag für den Stromkreis.
    pub strang: Option<u16>,
    pub zentrale: Option<u32>,
    pub hinweis: Option<String>,
}
impl Verbraucher {
    pub fn ort(&self) -> String {
        match &self.raum {
            Some(r) => format!("{} · {r}", self.ebenenname),
            None => format!("{} · Raum offen", self.ebenenname),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct Zentrale {
    pub name: String,
    pub ebenenname: String,
}

/// Elektrisch relevanter Ausschnitt des Modells zu einem Zeitpunkt.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub(crate) struct Modellstand {
    pub projekt: String,
    pub planindex: String,
    /// Schlüssel ist die dauerhafte Objektkennung.
    pub verbraucher: BTreeMap<String, Verbraucher>,
    pub zentralen: BTreeMap<u32, Zentrale>,
    /// ELT-05: Punkte und Strecken des Gewerks Elektro.
    pub netz: Leitungsnetz,
}

impl Modellstand {
    pub fn lies(d: &Doc, b: &Book) -> Self {
        let mut out = Self {
            projekt: b.meta.uid.clone(),
            planindex: b.meta.revision.clone(),
            ..Default::default()
        };
        let ebenen = b.house.as_ref().map_or(1, |h| h.levels.len());
        for ix in 0..ebenen {
            let plan = b.house.as_ref().map_or(d, |h| h.doc(d, ix));
            let leuchten: Vec<_> = plan
                .items
                .iter()
                .filter(|i| i.kind == Kind::Light)
                .collect();
            let orte: Vec<_> = leuchten.iter().map(|i| i.a).collect();
            let raeume = Network::raumnamen(d, b, ix, &orte);
            for (i, raum) in leuchten.into_iter().zip(raeume) {
                let technik = b.tech.design_data(i.id);
                out.verbraucher.insert(
                    b.identity.key(&format!("item/{}", i.id)),
                    Verbraucher {
                        name: format!("Leuchte {}", i.id),
                        ebene: ix,
                        ebenenname: b.level_name(ix),
                        raum,
                        leistung: technik.map(|t| t.1),
                        faktor: 1.,
                        ziel: Ziel::Bauteil(ix, i.id),
                        netzpunkt: None,
                        strang: technik.map(|t| u16::from(t.0)),
                        zentrale: None,
                        hinweis: None,
                    },
                );
            }
        }
        let (punkte, netz) = b.network.elektronetz(d, b);
        out.netz = netz;
        for p in punkte {
            if p.verteiler {
                out.zentralen.insert(
                    p.id,
                    Zentrale {
                        name: p.name,
                        ebenenname: b.level_name(p.ebene),
                    },
                );
                continue;
            }
            let leuchte = p.anker.map(|id| b.identity.key(&format!("item/{id}")));
            let leuchte = match &leuchte {
                Some(k) => out.verbraucher.get_mut(k),
                None => None,
            };
            if let Some(v) = leuchte {
                // Mit einem Netzpunkt gilt dessen Anschlusswert, auch wenn er
                // fehlt. Eine andere Angabe der Technikplanung bleibt sichtbar.
                let mut hinweise: Vec<String> = p.hinweis.into_iter().collect();
                if let Some(t) = v.leistung.filter(|t| p.last != Some(*t)) {
                    hinweise.push(format!(
                        "Die Technikplanung nennt {} W, es gilt das Leitungsnetz.",
                        super::komma(t, 1)
                    ));
                }
                v.leistung = p.last;
                v.name = p.name;
                v.faktor = p.faktor;
                v.strang = Some(p.strang);
                v.zentrale = p.zentrale;
                v.netzpunkt = Some(p.id);
                v.hinweis = (!hinweise.is_empty()).then(|| hinweise.join(" "));
                continue;
            }
            out.verbraucher.insert(
                format!("net/{}", p.id),
                Verbraucher {
                    name: if p.name.contains(p.rolle) {
                        p.name
                    } else {
                        format!("{} · {}", p.name, p.rolle)
                    },
                    ebene: p.ebene,
                    ebenenname: b.level_name(p.ebene),
                    raum: p.raum,
                    leistung: p.last,
                    faktor: p.faktor,
                    ziel: Ziel::Netzpunkt(p.id),
                    netzpunkt: Some(p.id),
                    strang: Some(p.strang),
                    zentrale: p.zentrale,
                    hinweis: p.hinweis,
                },
            );
        }
        out
    }
}
