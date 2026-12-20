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

#[derive(Default)]
pub(crate) struct Facts {
    project: Option<u32>,
    units: HashMap<u32, Vec<u32>>,
    lengths: HashMap<u32, Option<Unit>>,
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
                    self.lengths
                        .insert(id, if k == "IFCSIUNIT" { si_unit(t) } else { None });
                }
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
        let first = *lengths.next().ok_or(missing)?;
        if lengths.next().is_some() {
            return Err(
                "Mehrere Längeneinheiten im IFC-Projekt. Der Maßstab ist nicht eindeutig.".into(),
            );
        }
        first.ok_or_else(|| {
            "Die Längeneinheit ist nicht unterstützt. Für 3D bitte in m oder mm exportieren.".into()
        })
    }
}
