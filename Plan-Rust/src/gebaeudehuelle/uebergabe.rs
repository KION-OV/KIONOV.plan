//! Übergabe der Hüllflächen und Anschlüsse an einen Energiekern.
//!
//! Jede Fläche und jeder Anschluss steht genau einmal mit Quelle und
//! Rechenstand. Was fehlt, ist `null` und zusätzlich unter `offen` genannt.
//! Räume und Zonen stehen mit denselben Schlüsseln in der Übergabe der
//! thermischen Zonen (ENE-01).
use super::bilanz::Kennwert;
use super::stand::{Huellstand, NICHT_ERFASST};
use super::Waermebruecken;
use crate::rechnung::{pruefsumme, Rechenstand, PROGRAMMVERSION};
use crate::zonen::stand::{Grenzart, Stufe};
use serde::Serialize;

pub(crate) const SCHEMA: &str = "kionov.plan-huelle/1";

#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct Uebergabe {
    pub schema: &'static str,
    pub programm: &'static str,
    pub projekt: String,
    pub index: String,
    /// `false`, solange die Zonen nur vorgeschlagen sind.
    pub zonen_bestaetigt: bool,
    /// Prüfsumme über `inhalt`.
    pub pruefsumme: String,
    /// Flächen in m², Längen in m, U in W/(m²K), ψ in W/(m·K), Winkel in Grad.
    pub einheiten: [&'static str; 5],
    pub masse: &'static str,
    pub inhalt: Inhalt,
    pub rechnung: Rechenstand,
}
#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct Inhalt {
    pub nordwinkel: Option<f64>,
    pub flaechen: Vec<Flaeche>,
    pub anschlusstypen: Vec<Typ>,
    pub waermebruecken: Ansatz,
    pub offen: Vec<String>,
    pub hinweise: Vec<String>,
}
#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct Flaeche {
    pub id: String,
    pub art: &'static str,
    pub bereich: Grenzart,
    pub huelle: bool,
    pub bauteil: String,
    pub objekt: String,
    pub raum: String,
    pub gegenraum: Option<String>,
    pub flaeche: f64,
    pub planwinkel: Option<f64>,
    pub azimut: Option<f64>,
    /// 0° blickt nach oben, 90° zur Seite, 180° nach unten.
    pub neigung: Option<f64>,
    pub u_wert: Option<f64>,
    pub u_quelle: Option<String>,
    pub herkunft: String,
    pub annahme: bool,
}
#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct Typ {
    pub id: String,
    pub art: super::anschluesse::Anschlussart,
    pub name: String,
    pub laenge: f64,
    /// Nur ein Wert, der mit den Flächen von PLAN rechnet.
    pub psi: Option<f64>,
    pub quelle: Option<String>,
    pub stellen: Vec<Stelle>,
}
#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct Stelle {
    pub geschoss: usize,
    pub raeume: Vec<String>,
    pub bauteile: Vec<String>,
    pub von: [f64; 3],
    pub bis: [f64; 3],
    pub laenge: f64,
}
#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct Ansatz {
    /// `true`: Summe ψ · L. `false`: pauschaler Zuschlag auf die Hüllfläche.
    pub einzeln: bool,
    pub leitwert: f64,
    pub belegt: f64,
    pub zuschlag: f64,
    pub zuschlag_quelle: String,
    pub zuschlag_annahme: bool,
}

impl Uebergabe {
    pub fn aus(s: &Huellstand, w: &Waermebruecken) -> Self {
        let raum = |i: usize| s.raeume[i].key.clone();
        let texte = |stufe: Stufe| s.befunde.iter().filter(move |b| b.stufe == stufe).map(|b| b.text.clone());
        let inhalt = Inhalt {
            nordwinkel: s.nord,
            flaechen: (s.flaechen.iter())
                .map(|f| Flaeche {
                    id: f.kennung.clone(),
                    art: f.art.name(),
                    bereich: f.bereich,
                    huelle: f.huelle,
                    bauteil: f.bauteil.clone(),
                    objekt: f.objekt.clone(),
                    raum: raum(f.raum),
                    gegenraum: f.gegenraum.map(raum),
                    flaeche: f.flaeche,
                    planwinkel: f.planwinkel,
                    azimut: f.azimut,
                    neigung: f.neigung,
                    u_wert: f.u.as_ref().ok().map(|u| u.wert),
                    u_quelle: f.u.as_ref().ok().map(|u| u.quelle.clone()),
                    herkunft: f.herkunft.clone(),
                    annahme: f.annahme,
                })
                .collect(),
            anschlusstypen: (s.typen.iter())
                .map(|t| {
                    let k = Kennwert::von(t, w);
                    Typ {
                        id: t.kennung.clone(),
                        art: t.art,
                        name: t.titel(),
                        laenge: s.laenge(t),
                        psi: k.psi(),
                        quelle: match k {
                            Kennwert::Nutzbar(p) => Some(p.stand()),
                            _ => None,
                        },
                        stellen: (t.stellen.iter().map(|i| &s.anschluesse[*i]))
                            .map(|a| Stelle {
                                geschoss: a.ix,
                                raeume: a.raeume.iter().map(|i| raum(*i)).collect(),
                                bauteile: a.bauteile.clone(),
                                von: a.a,
                                bis: a.b,
                                laenge: a.laenge,
                            })
                            .collect(),
                    }
                })
                .collect(),
            waermebruecken: Ansatz {
                einzeln: s.ansatz.einzeln,
                leitwert: s.waermebruecken(),
                belegt: s.belegt,
                zuschlag: s.ansatz.zuschlag.wert,
                zuschlag_quelle: s.ansatz.zuschlag.quelle.clone(),
                zuschlag_annahme: s.ansatz.zuschlag.annahme,
            },
            offen: texte(Stufe::Offen).collect(),
            hinweise: texte(Stufe::Hinweis).chain([NICHT_ERFASST.to_owned()]).collect(),
        };
        Self {
            schema: SCHEMA,
            programm: PROGRAMMVERSION,
            projekt: s.projekt.clone(),
            index: s.index.clone(),
            zonen_bestaetigt: !s.vorschlag,
            pruefsumme: pruefsumme(&inhalt),
            einheiten: ["m²", "m", "W/(m²K)", "W/(m·K)", "°"],
            masse: "Wände im Achsmaß mit lichter Höhe ohne Öffnungen, Decken und Böden mit lichter Raumfläche",
            inhalt,
            rechnung: s.rechnung.clone(),
        }
    }
    pub fn json(&self) -> String {
        serde_json::to_string_pretty(self).expect("serialisierbare Übergabe")
    }
}
