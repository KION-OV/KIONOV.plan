//! IFC-09 · Lese- und Schreibabdeckung für IFC4 und IFC4.3.
//!
//! [`tabelle`] stuft jede IFC-Klasse je Schema ein, [`inhalt`] zählt die
//! Modellinhalte, die der Export vereinfacht oder auslässt. Beide Tabellen
//! speisen den Bericht. [`austausch`] liest Georeferenz, Typbezüge,
//! Zuordnungen und GlobalIds zurück und weist nicht Ausgewertetes aus.
//! IFC2x3 hat mit IFC-08 eine eigene Prüfung und steht nicht in der Tabelle.
pub(crate) mod austausch;
pub(crate) mod bericht;
pub(crate) mod inhalt;
#[cfg(test)]
pub(crate) mod pruefmodell;
pub(crate) mod tabelle;
#[cfg(test)]
mod tests;

/// Zielschema des Exports. IFC4 bleibt die Voreinstellung.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Schema {
    #[default]
    Ifc4,
    Ifc4x3,
}
impl Schema {
    pub const ALLE: [Self; 2] = [Self::Ifc4, Self::Ifc4x3];
    /// Kennung im STEP-Kopf unter FILE_SCHEMA.
    pub fn kennung(self) -> &'static str {
        match self {
            Self::Ifc4 => "IFC4",
            Self::Ifc4x3 => "IFC4X3_ADD2",
        }
    }
    pub fn titel(self) -> &'static str {
        match self {
            Self::Ifc4 => "IFC4",
            Self::Ifc4x3 => "IFC4.3",
        }
    }
    /// Spalte in den Tabellen.
    pub fn spalte(self) -> usize {
        match self {
            Self::Ifc4 => 0,
            Self::Ifc4x3 => 1,
        }
    }
    /// Ordnet eine gelesene Kennung zu. Die Entwurfsstände IFC4X1 und IFC4X2
    /// sowie IFC2X3 haben keine Spalte.
    pub fn aus_kennung(kennung: &str) -> Option<Self> {
        match kennung.trim().to_ascii_uppercase().as_str() {
            "IFC4" | "IFC4_ADD1" | "IFC4_ADD2" | "IFC4_ADD2_TC1" => Some(Self::Ifc4),
            "IFC4X3" | "IFC4X3_ADD1" | "IFC4X3_ADD2" => Some(Self::Ifc4x3),
            _ => None,
        }
    }
}
