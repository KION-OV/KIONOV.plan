//! Stabile Reihenfolge für Schema 1. Farbtöne nur als eigene Orientierung.
//! Keine Annahme zur Lieferbarkeit auf einem bestimmten Träger.
use super::*;
// Ganzzahlige Nenndicken im gewählten Referenzformat. Fremde Beschriftungen
// und freier Zuschnitt bleiben ohne Herstellerbindung.
#[derive(Default, Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub(super) enum Ply {
    #[default]
    Free,
    WisaPremium,
    GarnicaPoplar,
}
impl Ply {
    pub const PRODUCTS: [Self; 2] = [Self::WisaPremium, Self::GarnicaPoplar];
    pub fn free(&self) -> bool {
        *self == Self::Free
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Free => "Birkensperrholz",
            Self::WisaPremium => "WISA-Birch Premium",
            Self::GarnicaPoplar => "Garnica Efficiency Poplar B/BB I",
        }
    }
    pub fn source(self) -> &'static str {
        match self {
            Self::Free=>"",
            Self::WisaPremium=>"https://www.wisaplywood.com/products/wisa-birch-premium/",
            Self::GarnicaPoplar=>"https://www.garnica.one/uploads/fb496f37-cbc0-488d-84e0-f7fcd79b7e09/fb496f37-cbc0-488d-84e0-f7fcd79b7e09.pdf#page=4",
        }
    }
    pub fn size(self) -> Option<[i32; 2]> {
        match self {
            Self::Free => None,
            Self::WisaPremium => Some([2500, 1250]),
            Self::GarnicaPoplar => Some([2500, 1220]),
        }
    }
    pub fn gauges(self) -> &'static [i32] {
        match self {
            Self::Free => &[],
            Self::WisaPremium => &[9, 12, 15, 18, 21, 24, 27, 30],
            Self::GarnicaPoplar => &[6, 7, 8, 9, 10, 12, 15, 18, 20, 22, 25, 30],
        }
    }
    pub fn named(name: &str) -> Self {
        Self::PRODUCTS
            .into_iter()
            .find(|p| p.name() == name)
            .unwrap_or_default()
    }
    pub fn check(self, mm: i32) -> R<()> {
        if self.free() || self.gauges().contains(&mm) {
            return Ok(());
        }
        Err(format!(
            "{} · {mm} mm nicht im Katalog. Verfügbare Nenndicken in mm: {:?}",
            self.name(),
            self.gauges()
        ))
    }
}
pub(super) const DECORS: &[(&str, [u8; 3], &str)] = &[
    ("Neutral", [196, 193, 184], ""),
    ("EGGER W1000 ST9 Premiumweiss", [240, 240, 236], "W1000_9"),
    (
        "EGGER H1180 ST37 Halifax Eiche natur",
        [190, 148, 103],
        "H1180_37",
    ),
    ("EGGER U702 ST9 Kaschmirgrau", [179, 168, 155], "U702_9"),
    (
        "EGGER H3734 ST9 Dijon Nussbaum natur",
        [126, 91, 66],
        "H3734_9",
    ),
    ("EGGER U604 ST9 Eukalyptusgrün", [111, 134, 119], "U604_9"),
    ("EGGER U504 ST9 Alpenseeblau", [88, 124, 145], "U504_9"),
    (
        "EGGER F186 ST9 Chicago Concrete hellgrau",
        [178, 173, 163],
        "F186_9",
    ),
    ("EGGER U999 PM Schwarz", [46, 46, 48], "U999_PM"),
    ("EGGER U750 ST9 Lichtgrau", [197, 192, 185], "U750_9"),
    ("EGGER U708 ST9 Hellgrau", [191, 190, 186], "U708_9"),
    (
        "EGGER H3303 ST10 Hamilton Eiche natur",
        [181, 139, 92],
        "H3303_10",
    ),
    (
        "EGGER H3157 ST12 Vicenza Eiche",
        [204, 175, 136],
        "H3157_12",
    ),
];
pub(super) fn url(id: usize) -> String {
    let code = DECORS[id].2;
    if code.is_empty() {
        String::new()
    } else {
        format!("https://www.egger.com/de/moebel-innenausbau/dekore/{code}")
    }
}
pub(super) const HINGES: [(&str, &str); 2] = [
    (
        "Blum CLIP top BLUMOTION",
        "https://www.blum.com/de/de/produkte/scharniersysteme/clip-top-blumotion/uebersicht/",
    ),
    (
        "Hettich Sensys",
        "https://www.hettich.com/de-de/produkte/scharniere/sensys",
    ),
];
pub(super) const SLIDES: [(&str, &str); 3] = [
    (
        "Blum MOVENTO",
        "https://www.blum.com/de/de/produkte/fuehrungssysteme/movento/uebersicht/",
    ),
    (
        "Blum LEGRABOX",
        "https://www.blum.com/de/de/produkte/boxsysteme/legrabox/uebersicht/",
    ),
    (
        "Hettich AvanTech YOU",
        "https://www.hettich.com/de-de/produkte/schubkastensysteme/avantech-you",
    ),
];
pub(super) const METOD: [(i32, &str); 5] = [
    (200, "302.125.62"),
    (300, "504.171.95"),
    (400, "802.134.32"),
    (600, "502.056.26"),
    (800, "102.056.33"),
];
pub(super) fn metod(width: i32) -> Option<&'static str> {
    METOD.iter().find(|e| e.0 == width).map(|e| e.1)
}
pub(super) fn ikea(code: &str) -> String {
    format!(
        "https://www.ikea.com/de/de/p/metod-unterschrank-weiss-{}/",
        code.replace('.', "")
    )
}
impl Design {
    pub(in crate::moebel) fn line() -> Self {
        Self::library().remove(0)
    }
    pub(super) fn library() -> Vec<Self> {
        use Front::*;
        let mut list = vec![];
        let mut preset = |name: &str, kitchen: bool, h, d, z, top, bays: &[(Front, i32, i32)]| {
            let s = System {
                bays: bays
                    .iter()
                    .map(|&(kind, width, count)| Bay {
                        wood: None,
                        kind,
                        width,
                        count,
                        decor: None,
                    })
                    .collect(),
                height: h,
                depth: d,
                toe: z,
                top,
                thick: 19,
                back: 8,
                front: 19,
                gap: 2,
                band: 10,
                finish: [1, if kitchen { 5 } else { 2 }, 1, 2],
                hinge: 0,
                slide: 1,
                supports: false,
                drilling: [37, 5, 5, 10],
            };
            let (boards, orders) = s.draw().expect("Vorlage");
            list.push(Design {
                name: name.into(),
                system: Some(s),
                kitchen,
                boards,
                orders,
            })
        };
        preset(
            "Küchenzeile",
            true,
            780,
            630,
            100,
            40,
            &[
                (Sink, 600, 0),
                (Gap, 600, 0),
                (Drawer, 900, 3),
                (Hob, 600, 2),
            ],
        );
        preset(
            "Kücheninsel",
            true,
            750,
            850,
            110,
            40,
            &[(Drawer, 900, 3), (Pair, 900, 2)],
        );
        preset(
            "Teeküche",
            true,
            760,
            600,
            100,
            40,
            &[(Sink, 600, 0), (Drawer, 600, 3)],
        );
        preset(
            "Vorratswand",
            true,
            2100,
            600,
            100,
            0,
            &[(Left, 500, 5), (Open, 600, 5), (Right, 500, 5)],
        );
        for (name, kind, n) in [
            ("Unterschrank links", Left, 1),
            ("Unterschrank rechts", Right, 1),
            ("Spülenschrank", Sink, 0),
            ("Kochfeldschrank", Hob, 2),
            ("Auszugschrank", Drawer, 3),
            ("Offener Unterschrank", Open, 2),
        ] {
            preset(name, true, 780, 600, 100, 0, &[(kind, 600, n)])
        }
        for (w, _) in METOD {
            preset(
                &format!("IKEA METOD {w}"),
                true,
                800,
                600,
                0,
                0,
                &[(Purchase, w, 0)],
            )
        }
        for (name, h, d, w, n, kind, count) in [
            ("Bücherregal", 2100, 320, 750, 5, Open, 2),
            ("Bibliothekswand", 2400, 350, 700, 6, Open, 4),
            ("Aktenregal", 1960, 400, 850, 4, Open, 2),
            ("Schuhschrank", 1100, 360, 800, 4, Pair, 1),
            ("Garderobe", 2180, 600, 900, 1, Pair, 2),
            ("Wäscheschrank", 2200, 580, 800, 5, Pair, 1),
            ("Kommode", 810, 470, 800, 4, Drawer, 1),
            ("Nachttisch", 440, 400, 430, 2, Drawer, 1),
            ("Badschrank", 1800, 380, 450, 4, Left, 1),
            ("Waschplatz", 730, 490, 800, 0, Sink, 1),
            ("Sideboard", 760, 440, 800, 1, Pair, 3),
            ("TV-Möbel", 390, 420, 600, 1, Open, 3),
            ("Raumregal", 1320, 350, 540, 3, Open, 3),
            ("Sitzbank mit Fächern", 440, 450, 500, 1, Open, 3),
            ("Werkstattschrank", 1900, 550, 900, 4, Pair, 1),
            ("Vitrinenkorpus", 1900, 380, 780, 5, Open, 1),
        ] {
            preset(name, false, h, d, 0, 0, &vec![(kind, w, n); count])
        }
        let originals = list.clone();
        for mut m in originals {
            let s = m.system.as_mut().unwrap();
            if !s.bays.iter().any(|b| b.kind == Drawer) {
                continue;
            }
            for b in &mut s.bays {
                if b.kind == Drawer {
                    b.wood = Some(super::Drawer::new(s.depth - s.front - s.back));
                }
            }
            m.name.push_str(" · Holzschubkästen");
            m.rebuild().expect("Holzschubkasten in Vorlage");
            list.push(m);
        }
        list
    }
}
