//! Angaben, die schon ohne Triangulierung überprüft werden können.
//! Für die Einheit zählt ausschließlich IfcProject.UnitsInContext.
use ifc_lite_core::{is_subtype_of_for_schema, Token};
use std::collections::{BTreeMap, HashMap, HashSet};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Unit {
    pub label: &'static str,
    pub metres: f64,
}

fn enum_is(t: Option<&Token>, key: &[u8]) -> bool {
    matches!(t,Some(Token::Enum(s)) if s.eq_ignore_ascii_case(key))
}
fn si_unit(row: &[Token]) -> Option<Unit> {
    if !enum_is(row.get(3), b"METRE") {
        return None;
    }
    let (label, metres) = match row.get(2)? {
        Token::Null => ("m", 1.),
        Token::Enum(key) if key.eq_ignore_ascii_case(b"MILLI") => ("mm", 0.001),
        Token::Enum(key) if key.eq_ignore_ascii_case(b"CENTI") => ("cm", 0.01),
        Token::Enum(key) if key.eq_ignore_ascii_case(b"DECI") => ("dm", 0.1),
        Token::Enum(key) if key.eq_ignore_ascii_case(b"KILO") => ("km", 1000.),
        _ => return None,
    };
    Some(Unit { label, metres })
}

/// Umrechnungseinheiten nur mit bekanntem Namen und passendem Faktor. Ein
/// fremder oder widersprüchlicher Faktor bleibt eine Ablehnung.
fn conversion(name: &str, factor: f64) -> Result<Unit, String> {
    let (label, metres) = match name.trim().to_ascii_uppercase().as_str() {
        "FOOT" | "FEET" | "FT" | "INTERNATIONAL FOOT" => ("ft", 0.3048),
        "INCH" | "IN" => ("in", 0.0254),
        "YARD" | "YD" => ("yd", 0.9144),
        "US SURVEY FOOT" => ("US-ft", 1200. / 3937.),
        _ => {
            return Err(format!(
                "Die Längeneinheit {name} ist nicht unterstützt. Für 3D bitte in m, mm, ft oder in exportieren."
            ))
        }
    };
    if !factor.is_finite() || ((factor - metres) / metres).abs() > 1e-6 {
        return Err(format!(
            "Die Längeneinheit {name} hat den Faktor {factor} m statt {metres} m. Der Maßstab ist widersprüchlich."
        ));
    }
    Ok(Unit { label, metres })
}
fn number(t: Option<&Token>) -> Option<f64> {
    match t? {
        Token::Float(v) => Some(*v),
        Token::Integer(v) => Some(*v as f64),
        Token::TypedValue(_, inner) => number(inner.first()),
        _ => None,
    }
}
fn label(t: Option<&Token>) -> String {
    match t {
        Some(Token::String(raw)) => String::from_utf8_lossy(raw).into_owned(),
        _ => String::new(),
    }
}
enum Length {
    Si(Option<Unit>),
    Conversion { name: String, measure: Option<u32> },
    Other,
}

#[derive(Default)]
pub(crate) struct Facts {
    project: Option<u32>,
    units: HashMap<u32, Vec<u32>>,
    lengths: HashMap<u32, Length>,
    measures: HashMap<u32, (Option<f64>, Option<u32>)>,
    empty: BTreeMap<u32, String>,
    groups: HashSet<u32>,
}

impl Facts {
    pub fn metadata(k: &str) -> bool {
        matches!(
            k,
            "IFCPROJECT"
                | "IFCUNITASSIGNMENT"
                | "IFCSIUNIT"
                | "IFCCONVERSIONBASEDUNIT"
                | "IFCCONVERSIONBASEDUNITWITHOFFSET"
                | "IFCCONTEXTDEPENDENTUNIT"
                | "IFCMEASUREWITHUNIT"
                | "IFCRELAGGREGATES"
                | "IFCRELNESTS"
        )
    }

    pub fn record(&mut self, schema: &str, id: u32, k: &str, t: &[Token]) {
        match k {
            "IFCPROJECT" => {
                if let Some(Token::EntityRef(n)) = t.get(8) {
                    self.project = Some(*n)
                }
            }
            "IFCUNITASSIGNMENT" => {
                if let Some(Token::List(list)) = t.first() {
                    self.units.insert(
                        id,
                        list.iter()
                            .filter_map(|v| match v {
                                Token::EntityRef(i) => Some(*i),
                                _ => None,
                            })
                            .collect(),
                    );
                }
            }
            "IFCSIUNIT"
            | "IFCCONVERSIONBASEDUNIT"
            | "IFCCONVERSIONBASEDUNITWITHOFFSET"
            | "IFCCONTEXTDEPENDENTUNIT" => {
                if enum_is(t.get(1), b"LENGTHUNIT") {
                    let decl = match k {
                        "IFCSIUNIT" => Length::Si(si_unit(t)),
                        "IFCCONVERSIONBASEDUNIT" => Length::Conversion {
                            name: label(t.get(2)),
                            measure: match t.get(3) {
                                Some(Token::EntityRef(m)) => Some(*m),
                                _ => None,
                            },
                        },
                        _ => Length::Other,
                    };
                    self.lengths.insert(id, decl);
                }
            }
            "IFCMEASUREWITHUNIT" => {
                let unit = match t.get(1) {
                    Some(Token::EntityRef(u)) => Some(*u),
                    _ => None,
                };
                self.measures.insert(id, (number(t.first()), unit));
            }
            "IFCRELAGGREGATES" | "IFCRELNESTS" => {
                if let (Some(Token::EntityRef(group)), Some(Token::List(children))) =
                    (t.get(4), t.get(5))
                {
                    if !children.is_empty() {
                        self.groups.insert(*group);
                    }
                }
            }
            // Ein Dach oder eine Treppe mit eigener Zerlegung braucht keine
            // zweite Geometrie. Reine Raumstruktur zählt nicht als Fehlteil.
            _ if !matches!(t.get(6), Some(Token::EntityRef(_)))
                && is_subtype_of_for_schema(schema, k, "IfcElement") =>
            {
                self.empty.insert(id, k.into());
            }
            _ => {}
        }
    }
    pub fn missing(&self) -> impl Iterator<Item = (u32, &str)> {
        self.empty
            .iter()
            .filter(|(id, _)| !self.groups.contains(*id))
            .map(|(&id, k)| (id, k.as_str()))
    }
    pub fn unit(&self) -> Result<Unit, String> {
        let missing = "Längeneinheit im IFC-Projekt fehlt. Der Maßstab lässt sich nicht prüfen.";
        let set = self
            .project
            .and_then(|n| self.units.get(&n))
            .ok_or(missing)?;
        let mut lengths = set.iter().filter_map(|id| self.lengths.get(id));
        let first = lengths.next().ok_or(missing)?;
        if lengths.next().is_some() {
            return Err(
                "Mehrere Längeneinheiten im IFC-Projekt. Der Maßstab ist nicht eindeutig.".into(),
            );
        }
        let unsupported =
            "Die Längeneinheit ist nicht unterstützt. Für 3D bitte in m, mm, ft oder in exportieren.";
        match first {
            Length::Si(unit) => (*unit).ok_or_else(|| unsupported.into()),
            Length::Other => Err(unsupported.into()),
            Length::Conversion { name, measure } => {
                let (value, base) = measure
                    .and_then(|m| self.measures.get(&m))
                    .copied()
                    .unwrap_or((None, None));
                let base = match base.and_then(|b| self.lengths.get(&b)) {
                    Some(Length::Si(Some(u))) => u.metres,
                    _ => {
                        return Err(format!(
                            "Die Längeneinheit {name} verweist auf keine metrische Basiseinheit."
                        ))
                    }
                };
                let value = value.ok_or_else(|| {
                    format!("Die Längeneinheit {name} hat keinen lesbaren Umrechnungsfaktor.")
                })?;
                conversion(name, value * base)
            }
        }
    }
}
