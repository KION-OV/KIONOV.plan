//! Übergabe der Zonen an einen Energiekern.
//!
//! Enthält, was ein Kern über Geometrie und Nutzung wissen muss, und nichts
//! Berechnetes darüber hinaus. Jede gemeinsame Fläche steht genau einmal unter
//! `grenzen`, mit beiden Räumen und beiden Zonen. Innere Last und Luft stehen
//! nur am Raum. Was fehlt, ist `null` und zusätzlich unter `offen` genannt.
//! Die Zuordnung zu den heutigen Eingaben von ENERGY und BUILDINGPHYSICS steht
//! in `Test/ENE-01/Thermische-Zonen.md`.
use super::stand::{Grenzart, Stufe, Zonensoll, Zonenstand};
use super::Konditionierung;
use crate::analyse::raumhuelle::Aufbau;
use crate::rechnung::{pruefsumme, Rechenstand, PROGRAMMVERSION};
use serde::Serialize;
use std::collections::BTreeMap;

pub(crate) const SCHEMA: &str = "kionov.plan-zonen/1";

#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct Uebergabe {
    pub schema: &'static str,
    pub programm: &'static str,
    /// Kennung und Index des Plans.
    pub projekt: String,
    pub index: String,
    /// `false`, solange die Zonen nur vorgeschlagen sind.
    pub bestaetigt: bool,
    /// Prüfsumme über `inhalt`.
    pub pruefsumme: String,
    pub einheiten: Einheiten,
    pub inhalt: Inhalt,
    /// Alle Summen mit Eingaben, Quellen, Verfahren und Zwischenwerten.
    pub rechnung: Rechenstand,
}
#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct Einheiten {
    pub flaeche: &'static str,
    pub volumen: &'static str,
    pub temperatur: &'static str,
    pub last: &'static str,
    pub luft: &'static str,
    pub u_wert: &'static str,
    pub widerstand: &'static str,
}
#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct Inhalt {
    pub zonen: Vec<Zone>,
    pub raeume: Vec<Raum>,
    pub grenzen: Vec<Grenze>,
    pub luftwege: Vec<Luftweg>,
    pub offen: Vec<String>,
    pub hinweise: Vec<String>,
}
/// Wert mit seiner Herkunft.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct Wert {
    pub wert: f64,
    pub quelle: String,
    pub annahme: bool,
}
#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct Zone {
    pub id: String,
    pub name: String,
    pub konditionierung: Konditionierung,
    /// Nur bei einheitlichem Sollwert. Sonst gilt der Wert am Raum.
    pub heizsoll: Option<f64>,
    pub kuehlsoll: Option<Wert>,
    pub flaeche: f64,
    pub volumen: f64,
}
#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct Raum {
    pub id: String,
    pub name: String,
    pub geschoss: usize,
    pub zone: Option<String>,
    pub nutzung: &'static str,
    pub flaeche: f64,
    pub hoehe: f64,
    pub volumen: f64,
    /// `None` in einer unbeheizten Zone.
    pub heizsoll: Option<Wert>,
    pub innere_last: Option<Wert>,
    pub zuluft: Option<Wert>,
    pub abluft: Option<Wert>,
    pub aussenluft: Option<Wert>,
}
#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct Grenze {
    pub id: String,
    pub art: Grenzart,
    pub bauteil: String,
    pub name: String,
    pub objekt: String,
    pub geometrie: String,
    pub flaeche: f64,
    pub zone: String,
    pub raum: String,
    /// Zone und Raum dahinter, wenn es sie im Modell gibt.
    pub gegenzone: Option<String>,
    pub gegenraum: Option<String>,
    pub aufbau: Option<Aufbauwert>,
    pub herkunft: String,
    pub annahme: bool,
}
/// Wärmeschutz aus dem Modell. Ein Aufbau, der nicht zum Plan passt, fehlt.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "snake_case", tag = "art")]
pub(crate) enum Aufbauwert {
    /// U-Wert mit Übergangswiderständen.
    UWert { wert: f64, kennung: String, version: String, quelle: String },
    /// Summe d/λ ohne Übergangswiderstände.
    Schichten { widerstand: f64, kennung: String, version: String, quelle: String },
}
impl Aufbauwert {
    fn aus(a: &Aufbau) -> Option<Self> {
        match a.clone() {
            Aufbau::U { wert, kennung, version, quelle } => Some(Self::UWert { wert, kennung, version, quelle }),
            Aufbau::Schichten { r, kennung, version, quelle } => {
                Some(Self::Schichten { widerstand: r, kennung, version, quelle })
            }
            Aufbau::Unpassend(_) => None,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct Luftweg {
    pub name: String,
    pub von: String,
    pub nach: String,
    pub menge: Option<f64>,
}

impl Uebergabe {
    pub fn aus(s: &Zonenstand) -> Self {
        let raum = |i: usize| s.raeume[i].key.clone();
        let zone_von = |i: usize| s.raumzone(i).map(|z| z.kennung());
        // Beide Seiten tragen dieselbe Kennung. Der unbeheizte Raum geht vor,
        // wie in der Gebäudesumme.
        let mut grenzen: BTreeMap<&str, Grenze> = BTreeMap::new();
        for g in &s.grenzen {
            let neu = || Grenze {
                id: g.kennung.clone(),
                art: g.art,
                bauteil: g.bauteil.clone(),
                name: g.name.clone(),
                objekt: g.objekt.clone(),
                geometrie: g.geometrie.clone(),
                flaeche: g.flaeche,
                zone: s.zonen[g.zone].kennung(),
                raum: raum(g.raum),
                gegenzone: g.gegenraum.and_then(zone_von),
                gegenraum: g.gegenraum.map(raum),
                aufbau: g.aufbau.as_ref().and_then(Aufbauwert::aus),
                herkunft: g.herkunft.clone(),
                annahme: g.annahme,
            };
            match grenzen.get(g.kennung.as_str()) {
                Some(alt) if alt.art == Grenzart::Unbeheizt || g.art != Grenzart::Unbeheizt => {}
                _ => {
                    grenzen.insert(&g.kennung, neu());
                }
            }
        }
        let inhalt = Inhalt {
            zonen: (s.zonen.iter())
                .map(|z| Zone {
                    id: z.kennung(),
                    name: z.name.clone(),
                    konditionierung: z.konditionierung,
                    heizsoll: match z.soll {
                        Zonensoll::Einheitlich { wert, .. } => Some(wert),
                        _ => None,
                    },
                    kuehlsoll: (z.kuehlsoll.as_ref()).map(|k| Wert { wert: k.wert, quelle: k.stand(), annahme: false }),
                    flaeche: z.summen.flaeche,
                    volumen: z.summen.volumen,
                })
                .collect(),
            raeume: (s.raeume.iter().enumerate())
                .map(|(i, r)| {
                    let menge = |m: &Option<super::stand::Menge>| {
                        m.as_ref().map(|m| Wert { wert: m.wert, quelle: m.herkunft.clone(), annahme: false })
                    };
                    let kalt = s.raumzone(i).map_or(r.unbeheizt, |z| !z.konditionierung.beheizt());
                    Raum {
                        id: r.key.clone(),
                        name: r.name.clone(),
                        geschoss: r.ix,
                        zone: zone_von(i),
                        nutzung: r.nutzung,
                        flaeche: r.flaeche,
                        hoehe: r.hoehe,
                        volumen: r.volumen,
                        heizsoll: (!kalt).then(|| Wert {
                            wert: r.soll.wert,
                            quelle: r.soll.herkunft.clone(),
                            annahme: r.soll.annahme,
                        }),
                        innere_last: (r.last.as_ref())
                            .map(|l| Wert { wert: l.last.wert, quelle: l.last.stand(), annahme: false }),
                        zuluft: menge(&r.zuluft),
                        abluft: menge(&r.abluft),
                        aussenluft: menge(&r.aussenluft),
                    }
                })
                .collect(),
            grenzen: grenzen.into_values().collect(),
            luftwege: (s.wege.iter())
                .map(|w| Luftweg { name: w.titel.clone(), von: raum(w.von), nach: raum(w.nach), menge: w.menge })
                .collect(),
            offen: texte(s, Stufe::Offen),
            hinweise: texte(s, Stufe::Hinweis),
        };
        Self {
            schema: SCHEMA,
            programm: PROGRAMMVERSION,
            projekt: s.projekt.clone(),
            index: s.index.clone(),
            bestaetigt: !s.vorschlag,
            pruefsumme: pruefsumme(&inhalt),
            einheiten: Einheiten {
                flaeche: "m²",
                volumen: "m³",
                temperatur: "°C",
                last: "W",
                luft: "m³/h",
                u_wert: "W/(m²K)",
                widerstand: "m²K/W",
            },
            inhalt,
            rechnung: s.rechnung.clone(),
        }
    }
    pub fn json(&self) -> String {
        serde_json::to_string_pretty(self).expect("serialisierbare Übergabe")
    }
}
fn texte(s: &Zonenstand, stufe: Stufe) -> Vec<String> {
    s.befunde.iter().filter(|b| b.stufe == stufe).map(|b| b.text.clone()).collect()
}
