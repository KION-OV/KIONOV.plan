//! Umrechnung der IFC-Werte in die SI-Einheiten, in denen IDS-Sollwerte stehen.
//!
//! Der Bibliotheksaufruf setzt für fehlende Angaben SI ein. Für eine Prüfung
//! wäre das geraten. Hier führt jede fehlende, doppelte oder unvollständige
//! Einheit zu einem `Err`, und das Ergebnis bleibt ungeklärt.
use super::kurz;
use crate::ifc_check::referenz::Facts;
use ifc_lite_core::{
    project_units::{measure_unit, symbols::si_unit_name, MeasureUnit},
    si_prefix, Token,
};
use std::collections::HashMap;

const MAX_TIEFE: usize = 4;
const MAX_SCHRITTE: usize = 64;

struct Einheit {
    art: String,
    inhalt: Inhalt,
}
enum Inhalt {
    Si {
        vorsatz: Option<String>,
        name: String,
    },
    /// Verweis auf IfcMeasureWithUnit.
    Umrechnung(Option<u32>),
    Abgeleitet(Vec<u32>),
    NichtLesbar,
}
#[derive(Clone, Copy)]
struct Faktor {
    mal: f64,
    plus: f64,
}
#[derive(Default)]
pub(super) struct Einheiten {
    projekte: Vec<u32>,
    zuordnung: HashMap<u32, Vec<u32>>,
    einheiten: HashMap<u32, Einheit>,
    masse: HashMap<u32, (Option<f64>, Option<u32>)>,
    teile: HashMap<u32, (Option<u32>, Option<i64>)>,
    laenge: Facts,
    /// `None` steht für mehrere Einheiten derselben Art.
    projekt: HashMap<String, Option<u32>>,
    meter: Option<Result<f64, String>>,
}

fn verweis(t: Option<&Token>) -> Option<u32> {
    match t {
        Some(Token::EntityRef(n)) => Some(*n),
        _ => None,
    }
}
fn verweise(t: Option<&Token>) -> Vec<u32> {
    match t {
        Some(Token::List(l)) => l.iter().filter_map(|t| verweis(Some(t))).collect(),
        _ => Vec::new(),
    }
}
fn schluessel(t: Option<&Token>) -> Option<String> {
    match t {
        Some(Token::Enum(raw)) => Some(String::from_utf8_lossy(raw).to_ascii_uppercase()),
        _ => None,
    }
}
fn zahl(t: Option<&Token>) -> Option<f64> {
    match t? {
        Token::Float(v) => Some(*v),
        Token::Integer(v) => Some(*v as f64),
        Token::TypedValue(_, innen) => match innen.first()? {
            Token::Float(v) => Some(*v),
            Token::Integer(v) => Some(*v as f64),
            _ => None,
        },
        _ => None,
    }
}
/// 2800 mm sollen genau 2,8 m ergeben. Teilen durch 1000 rundet dafür richtig,
/// Malnehmen mit 0,001 nicht. Grenzwerte haben in IDS keine Toleranz.
fn umrechnen(v: f64, f: Faktor) -> f64 {
    let kehrwert = 1. / f.mal;
    let ganz = kehrwert.round();
    let mal = if f.mal < 1. && (kehrwert - ganz).abs() <= ganz * 1e-12 {
        v / ganz
    } else {
        v * f.mal
    };
    mal + f.plus
}

impl Einheiten {
    /// Nimmt eine Zeile auf. `schema` und `id` gehören zur gelesenen IFC-Datei.
    pub fn merken(&mut self, schema: &str, id: u32, klasse: &str, t: &[Token]) {
        if matches!(
            klasse,
            "IFCPROJECT"
                | "IFCUNITASSIGNMENT"
                | "IFCSIUNIT"
                | "IFCCONVERSIONBASEDUNIT"
                | "IFCCONVERSIONBASEDUNITWITHOFFSET"
                | "IFCCONTEXTDEPENDENTUNIT"
                | "IFCMEASUREWITHUNIT"
        ) {
            self.laenge.record(schema, id, klasse, t);
        }
        let inhalt = match klasse {
            "IFCPROJECT" => {
                self.projekte.extend(verweis(t.get(8)));
                return;
            }
            "IFCUNITASSIGNMENT" => {
                self.zuordnung.insert(id, verweise(t.first()));
                return;
            }
            "IFCMEASUREWITHUNIT" => {
                self.masse.insert(id, (zahl(t.first()), verweis(t.get(1))));
                return;
            }
            "IFCDERIVEDUNITELEMENT" => {
                let hoch = match t.get(1) {
                    Some(Token::Integer(n)) => Some(*n),
                    _ => None,
                };
                self.teile.insert(id, (verweis(t.first()), hoch));
                return;
            }
            "IFCSIUNIT" => match (t.get(2), schluessel(t.get(3))) {
                (Some(Token::Null), Some(name)) => Inhalt::Si {
                    vorsatz: None,
                    name,
                },
                (Some(Token::Enum(_)), Some(name)) => Inhalt::Si {
                    vorsatz: schluessel(t.get(2)),
                    name,
                },
                _ => Inhalt::NichtLesbar,
            },
            "IFCCONVERSIONBASEDUNIT" => Inhalt::Umrechnung(verweis(t.get(3))),
            "IFCDERIVEDUNIT" => Inhalt::Abgeleitet(verweise(t.first())),
            "IFCCONVERSIONBASEDUNITWITHOFFSET" | "IFCCONTEXTDEPENDENTUNIT" => Inhalt::NichtLesbar,
            _ => return,
        };
        if let Some(art) = schluessel(t.get(1)) {
            self.einheiten.insert(id, Einheit { art, inhalt });
        }
    }
    /// Einmal nach dem Lesen: Einheiten des Projekts nach ihrer Art ordnen.
    pub fn abschliessen(&mut self) {
        if let [gruppe] = self.projekte[..] {
            for id in self.zuordnung.get(&gruppe).into_iter().flatten() {
                if let Some(e) = self.einheiten.get(id) {
                    self.projekt
                        .entry(e.art.clone())
                        .and_modify(|alt| *alt = None)
                        .or_insert(Some(*id));
                }
            }
        }
        self.meter = Some(self.laenge.unit().map(|u| u.metres));
    }

    /// Wert in SI und Kurzzeichen der Einheit. `eigene` ist die Einheit direkt
    /// an der Eigenschaft oder Menge. Sie geht der Projekteinheit vor.
    pub fn si(
        &self,
        typ: &str,
        v: f64,
        eigene: Option<u32>,
    ) -> Result<(f64, &'static str), String> {
        let (art, zeichen) = match measure_unit(typ) {
            Some(MeasureUnit::Typed {
                unit_type,
                default_symbol,
            }) => (unit_type, default_symbol),
            Some(MeasureUnit::Monetary) => {
                return Err("Geldbeträge werden nicht verglichen.".into())
            }
            Some(MeasureUnit::Dimensionless) | None => {
                return match eigene {
                    None => Ok((v, "")),
                    Some(_) => Err(format!(
                        "Der Wert hat eine eigene Einheit, der Datentyp {} kennt aber keine.",
                        kurz(typ)
                    )),
                }
            }
        };
        let pegel = matches!(art, "SOUNDPOWERLEVELUNIT" | "SOUNDPRESSURELEVELUNIT");
        let faktor = match eigene {
            Some(id) => self.faktor(id, Some(art))?,
            None if art == "LENGTHUNIT" => Faktor {
                mal: self
                    .meter
                    .clone()
                    .unwrap_or_else(|| Err("Die Längeneinheit ist nicht gelesen.".into()))?,
                plus: 0.,
            },
            None => match self.projekt.get(art) {
                Some(Some(id)) => self.faktor(*id, Some(art))?,
                Some(None) => {
                    return Err(format!("Im Projekt stehen mehrere Einheiten der Art {art}."))
                }
                // Schallpegel stehen in IFC und in IDS in Dezibel.
                None if pegel => Faktor { mal: 1., plus: 0. },
                None => {
                    return Err(format!(
                        "Im Projekt fehlt die Einheit der Art {art}. Der Zahlenwert ist nicht eindeutig."
                    ))
                }
            },
        };
        let wert = umrechnen(v, faktor);
        if !wert.is_finite() {
            return Err("Der umgerechnete Wert ist keine gültige Zahl.".into());
        }
        Ok((wert, zeichen))
    }
    fn faktor(&self, id: u32, art: Option<&str>) -> Result<Faktor, String> {
        let f = self.aufloesen(id, art, 0, &mut 0)?;
        if !f.mal.is_finite() || f.mal <= 0. {
            return Err("Der Umrechnungsfaktor einer Einheit ist ungültig.".into());
        }
        Ok(f)
    }
    fn aufloesen(
        &self,
        id: u32,
        art: Option<&str>,
        tiefe: usize,
        schritte: &mut usize,
    ) -> Result<Faktor, String> {
        *schritte += 1;
        if tiefe > MAX_TIEFE || *schritte > MAX_SCHRITTE {
            return Err("Eine Einheit in der IFC-Datei ist zu tief verschachtelt.".into());
        }
        let e = self
            .einheiten
            .get(&id)
            .ok_or_else(|| format!("Die Einheit #{id} fehlt oder ist nicht lesbar."))?;
        if art.is_some_and(|a| a != e.art) {
            return Err(format!(
                "Die Einheit #{id} hat die Art {}. Sie passt nicht zum Datentyp.",
                kurz(&e.art)
            ));
        }
        match &e.inhalt {
            Inhalt::Si { vorsatz, name } => {
                let einheit = si_unit_name(name)
                    .ok_or_else(|| format!("Die SI-Einheit {} ist nicht bekannt.", kurz(name)))?;
                let mal = match vorsatz {
                    None => 1.,
                    Some(v) => si_prefix(v)
                        .ok_or_else(|| format!("Der SI-Vorsatz {} ist nicht bekannt.", kurz(v)))?
                        .factor
                        .powi(einheit.prefix_power),
                };
                Ok(Faktor {
                    mal: mal * einheit.base_scale,
                    plus: if name == "DEGREE_CELSIUS" { 273.15 } else { 0. },
                })
            }
            Inhalt::Umrechnung(mass) => {
                let (wert, basis) = mass
                    .and_then(|m| self.masse.get(&m))
                    .copied()
                    .unwrap_or((None, None));
                let (Some(wert), Some(basis)) = (wert, basis) else {
                    return Err(format!("Zur Einheit #{id} fehlt der Umrechnungsfaktor."));
                };
                let f = self.aufloesen(basis, Some(&e.art), tiefe + 1, schritte)?;
                if f.plus != 0. {
                    return Err(format!(
                        "Die Einheit #{id} hat einen Nullpunkt, der offen bleibt."
                    ));
                }
                Ok(Faktor {
                    mal: wert * f.mal,
                    plus: 0.,
                })
            }
            Inhalt::Abgeleitet(teile) if !teile.is_empty() => {
                let mut mal = 1.;
                for teil in teile {
                    let (Some(basis), Some(hoch)) =
                        self.teile.get(teil).copied().unwrap_or((None, None))
                    else {
                        return Err(format!("Die abgeleitete Einheit #{id} ist unvollständig."));
                    };
                    let hoch = i32::try_from(hoch)
                        .ok()
                        .filter(|n| n.abs() <= 12)
                        .ok_or_else(|| {
                            format!("Die Einheit #{id} hat einen ungültigen Exponenten.")
                        })?;
                    // Innerhalb einer abgeleiteten Einheit steht Grad Celsius
                    // für einen Unterschied. Der Nullpunkt spielt keine Rolle.
                    mal *= self
                        .aufloesen(basis, None, tiefe + 1, schritte)?
                        .mal
                        .powi(hoch);
                }
                Ok(Faktor { mal, plus: 0. })
            }
            Inhalt::Abgeleitet(_) | Inhalt::NichtLesbar => Err(format!(
                "Die Einheit #{id} der Art {} lässt sich nicht umrechnen.",
                kurz(&e.art)
            )),
        }
    }
}
