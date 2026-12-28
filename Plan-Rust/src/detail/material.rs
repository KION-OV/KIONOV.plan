//! Gemeinsamer Baustoffschlüssel für Tragschicht, Schnitt und Austausch.
//! Bei Ständern und Verbund beschreibt die geometrische Lage den Systemraum.
use super::Spec;
use serde::{Deserialize, Serialize};
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub(crate) enum System {
    Masonry,
    Reinforced,
    Clt,
    SteelFrame,
    TimberComposite,
}
impl System {
    pub const ALL: [System; 5] = [
        Self::Masonry,
        Self::Reinforced,
        Self::Clt,
        Self::SteelFrame,
        Self::TimberComposite,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Self::Masonry => "Mauerwerk",
            Self::Reinforced => "Stahlbeton",
            Self::Clt => "Brettsperrholz",
            Self::SteelFrame => "Stahlständer",
            Self::TimberComposite => "Holz-Beton-Verbund",
        }
    }
    pub fn code(self) -> &'static str {
        match self {
            Self::Masonry => "MASONRY",
            Self::Reinforced => "REINFORCED_CONCRETE",
            Self::Clt => "CLT",
            Self::SteelFrame => "STEEL_STUD_WALL",
            Self::TimberComposite => "TIMBER_CONCRETE_COMPOSITE",
        }
    }
    /// Tragschichten, die ohne Dämmung als verputzte Innenwand vorkommen. Bei
    /// Ständern und Verbund beschreibt der Schlüssel nur den Systemraum.
    pub const INNEN: [System; 3] = [Self::Masonry, Self::Reinforced, Self::Clt];
    pub fn innenwand(self) -> bool {
        Self::INNEN.contains(&self)
    }
    pub fn envelope(self) -> bool {
        matches!(self, Self::SteelFrame | Self::TimberComposite)
    }
    pub fn color(self) -> u32 {
        match self {
            Self::Masonry => 0xC79F88,
            Self::Reinforced => 0x9DB0BF,
            Self::Clt => 0xD5B175,
            Self::SteelFrame => 0x7796B0,
            Self::TimberComposite => 0xB4A28D,
        }
    }
    pub fn rgb(self) -> eframe::egui::Color32 {
        let [_, r, g, b] = self.color().to_be_bytes();
        eframe::egui::Color32::from_rgb(r, g, b)
    }
}
impl Spec {
    pub(crate) fn material(&self) -> System {
        self.system.unwrap_or(if self.concrete {
            System::Reinforced
        } else {
            System::Masonry
        })
    }
    pub(crate) fn assign_material(&mut self, mat: System) {
        // Bestehende Projekte speichern das historische Bit. Der neue Schlüssel
        // wird nur für die über diese zwei Möglichkeiten hinausgehenden Kerne benötigt.
        self.concrete = mat == System::Reinforced;
        self.system = match mat {
            System::Masonry | System::Reinforced => None,
            _ => Some(mat),
        };
    }
    /// Wechselt den Kern auf Wunsch des Nutzers oder des KI-Agenten. Ein
    /// Baustoff, der zum bisherigen Kern gehört, wird dabei gelöst.
    pub(crate) fn kern_wechseln(&mut self, mat: System) {
        if mat != self.material() {
            self.interior = self.interior.take().and_then(|i| i.ohne_kern()).map(Box::new);
        }
        self.assign_material(mat);
    }
    pub(crate) fn layers(&self) -> [(&'static str, &'static str, f32); 4] {
        [
            ("EXTERIOR_RENDER", "Außenputz", self.outside),
            (
                if self.wood {
                    "WOOD_FIBRE"
                } else {
                    "MINERAL_WOOL"
                },
                self.insulation_name(),
                self.insulation,
            ),
            (self.material().code(), self.core_name(), self.core),
            ("INTERIOR_PLASTER", "Innenputz", self.inside),
        ]
    }
}
