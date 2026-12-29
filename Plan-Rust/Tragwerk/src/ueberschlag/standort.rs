//! LIVE-06 · Schnee und Wind am Standort für den Überschlag.
//!
//! Deutschland: Schnee mit den Zonenformeln aus [`crate::lastmodelle`], Wind
//! nach DIN EN 1991-1-4/NA:2010-12 Tabelle NA.B.3. Italien: NTC 2018, D.M.
//! 17.1.2018, § 3.3 und § 3.4. Andere Länder brauchen einen eigenen Wert mit
//! Quelle. Eine Zone folgt hier nie aus Koordinaten.
use crate::lastmodelle::{Profil, Schnee};

pub const DE: &str = "DE";
pub const IT: &str = "IT";
/// Ab dieser Meereshöhe in m wirkt Schnee länger. DIN EN 1990/NA Tabelle
/// NA.A.1.1, NTC 2018 Tab. 2.5.I und § 4.4.4.
pub const LANGER_SCHNEE: f64 = 1000.;
/// Darüber gelten die Zonenformeln für Schnee nicht mehr.
pub const HOECHSTENS: f64 = 1500.;
/// Bis hier in m hängt der Wind in Deutschland nicht von der Meereshöhe ab.
const WIND_DE_AB: f64 = 800.;
const WIND_DE_BIS: f64 = 1100.;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Zone {
    pub land: &'static str,
    pub code: &'static str,
    pub name: &'static str,
}
const fn zone(land: &'static str, code: &'static str, name: &'static str) -> Zone {
    Zone { land, code, name }
}
pub const SCHNEEZONEN: [Zone; 9] = [
    zone(DE, "1", "Zone 1, wenig Schnee"),
    zone(DE, "1a", "Zone 1a, ein Viertel mehr als Zone 1"),
    zone(DE, "2", "Zone 2, mittlere Schneelast"),
    zone(DE, "2a", "Zone 2a, ein Viertel mehr als Zone 2"),
    zone(DE, "3", "Zone 3, viel Schnee"),
    zone(IT, "I-A", "Zone I Alpin, etwa Südtirol und Trentino"),
    zone(IT, "I-M", "Zone I Mediterran, etwa Mailand und Bologna"),
    zone(IT, "II", "Zone II, etwa Florenz und Verona"),
    zone(IT, "III", "Zone III, etwa Rom und Neapel"),
];
pub const WINDZONEN: [Zone; 9] = [
    zone(DE, "1", "Windzone 1, Binnenland"),
    zone(DE, "2", "Windzone 2, Binnenland"),
    zone(DE, "2K", "Windzone 2, Küste und Ostseeinseln"),
    zone(DE, "3", "Windzone 3, Binnenland"),
    zone(DE, "3K", "Windzone 3, Küste und Ostseeinseln"),
    zone(DE, "4", "Windzone 4, Binnenland"),
    zone(DE, "4K", "Windzone 4, Küste und Ostseeinseln"),
    zone(DE, "4N", "Windzone 4, Nordseeinseln"),
    zone(IT, "1", "Windzone 1, mehr als 30 km vom Meer"),
];
/// Rauigkeitsklassen nach NTC 2018 Tab. 3.3.III, windigste zuerst.
pub const GELAENDE: [Zone; 4] = [
    zone(IT, "D", "Offenes Feld, Wiesen, Seeufer"),
    zone(IT, "C", "Einzelne Häuser, Bäume und Mauern"),
    zone(IT, "B", "Ortschaft, Gewerbegebiet oder Wald"),
    zone(IT, "A", "Dichte Stadt mit Häusern über 15 m"),
];
pub fn finde(zonen: &[Zone], land: &str, code: &str) -> Option<Zone> {
    zonen.iter().copied().find(|z| z.land == land && z.code == code)
}
pub fn schneenorm(land: &str) -> &'static str {
    if land == IT {
        "NTC 2018, § 3.4.2"
    } else {
        "DIN EN 1991-1-3/NA:2019-04"
    }
}
pub fn windnorm(land: &str) -> &'static str {
    if land == IT {
        "NTC 2018, § 3.3"
    } else {
        "DIN EN 1991-1-4/NA:2010-12, Tab. NA.B.3"
    }
}

/// Schneelast am Boden in kN/m². `hoehe` ist die Meereshöhe in m.
pub fn schnee_am_boden(land: &str, code: &str, hoehe: f64) -> Result<f64, String> {
    if !(-10.0..=HOECHSTENS).contains(&hoehe) {
        return Err(format!("Die Schneezonen gelten bis {HOECHSTENS:.0} m Meereshöhe."));
    }
    finde(&SCHNEEZONEN, land, code).ok_or("Diese Schneezone gibt es nicht.")?;
    if land == DE {
        return Schnee {
            ort: "Standort".into(),
            hoehe: Some(hoehe.max(0.)),
            zone: code.into(),
            ..Default::default()
        }
        .boden(DE);
    }
    // NTC 2018 § 3.4.2: fester Wert bis 200 m, darüber mit der Höhe.
    let (unten, a, b) = match code {
        "I-A" => (1.50, 1.39, 728.),
        "I-M" => (1.50, 1.35, 602.),
        "II" => (1.00, 0.85, 481.),
        _ => (0.60, 0.51, 481.),
    };
    Ok(if hoehe <= 200. { unten } else { a * (1. + (hoehe / b).powi(2)) })
}

/// Provinzen je Schneezone aus NTC 2018 § 3.4.2, dazu gebräuchliche deutsche
/// Namen.
const PROVINZEN: [(&str, &[&str]); 4] = [
    (
        "I-A",
        &[
            "aosta", "belluno", "bergamo", "biella", "bolzano", "brescia", "como", "cuneo", "lecco", "pordenone",
            "sondrio", "torino", "trento", "udine", "verbano-cusio-ossola", "vercelli", "vicenza", "bozen",
            "südtirol", "alto adige", "trient", "trentino", "turin",
        ],
    ),
    (
        "I-M",
        &[
            "alessandria", "ancona", "asti", "bologna", "cremona", "forlì-cesena", "lodi", "milano", "modena",
            "monza brianza", "novara", "parma", "pavia", "pesaro e urbino", "piacenza", "ravenna", "reggio emilia",
            "rimini", "treviso", "varese", "mailand",
        ],
    ),
    (
        "II",
        &[
            "arezzo", "ascoli piceno", "avellino", "bari", "barletta-andria-trani", "benevento", "campobasso",
            "chieti", "fermo", "ferrara", "firenze", "foggia", "frosinone", "genova", "gorizia", "imperia",
            "isernia", "l'aquila", "la spezia", "lucca", "macerata", "mantova", "massa carrara", "padova",
            "perugia", "pescara", "pistoia", "prato", "rieti", "rovigo", "savona", "teramo", "trieste", "venezia",
            "verona", "florenz", "genua", "venedig",
        ],
    ),
    (
        "III",
        &[
            "agrigento", "brindisi", "cagliari", "caltanissetta", "carbonia-iglesias", "caserta", "catania",
            "catanzaro", "cosenza", "crotone", "enna", "grosseto", "latina", "lecce", "livorno", "matera",
            "medio campidano", "messina", "napoli", "nuoro", "ogliastra", "olbia-tempio", "oristano", "palermo",
            "pisa", "potenza", "ragusa", "reggio calabria", "roma", "salerno", "sassari", "siena", "siracusa",
            "taranto", "terni", "trapani", "vibo valentia", "viterbo", "rom", "neapel",
        ],
    ),
];
/// Diese Provinzen liegen ganz in Windzone 1 und weiter als 30 km vom Meer.
const BINNENWIND: [&str; 7] = ["bolzano", "trento", "bozen", "südtirol", "alto adige", "trient", "trentino"];

/// Namen aus einer freien Gebietsangabe wie „Autonome Provinz Bozen – Südtirol“.
fn namen(text: &str) -> Vec<String> {
    let klar = |t: &str| {
        t.split_whitespace()
            .filter(|w| !["provinz", "provincia", "autonome", "autonoma", "von", "di"].contains(w))
            .collect::<Vec<_>>()
            .join(" ")
    };
    let t = text.to_lowercase().replace('’', "'");
    let mut n = vec![klar(&t)];
    n.extend(t.split(['-', '–', '—', '/', ',', '(', ')', '·']).map(klar));
    n.retain(|t| !t.is_empty());
    n
}
/// Schneezone einer italienischen Provinz nach der Liste im Gesetz. `None`,
/// wenn keine oder mehr als eine Zone passt.
pub fn schneezone_der_provinz(text: &str) -> Option<&'static str> {
    let mut zonen: Vec<&'static str> = vec![];
    for n in namen(text) {
        for (z, provinzen) in &PROVINZEN {
            if provinzen.contains(&n.as_str()) {
                zonen.push(*z);
            }
        }
    }
    let erste = *zonen.first()?;
    zonen.iter().all(|z| *z == erste).then_some(erste)
}
/// Windzone nach NTC 2018 Tab. 3.3.I, nur wo sie eindeutig ist.
pub fn windzone_der_provinz(text: &str) -> Option<&'static str> {
    namen(text).iter().any(|n| BINNENWIND.contains(&n.as_str())).then_some("1")
}

/// Woher der Böenstaudruck kommt.
#[derive(Clone, Debug, PartialEq)]
pub enum Windansatz {
    Zone {
        land: String,
        zone: String,
        /// Rauigkeitsklasse A bis D, nur in Italien.
        gelaende: String,
        /// Meereshöhe in m.
        hoehe: f64,
    },
    /// Eigener oder belegter Wert in kN/m².
    Wert(f64),
    /// Windprofil aus dem Tragwerksstand.
    Profil(Profil),
}
impl Windansatz {
    /// Böenstaudruck in kN/m² für ein Gebäude mit der Höhe `h` in m.
    pub fn druck(&self, h: f64) -> Result<f64, String> {
        match self {
            Self::Wert(q) if q.is_finite() && *q > 0. => Ok(*q),
            Self::Wert(_) => Err("Der Winddruck muss größer als null sein.".into()),
            Self::Profil(p) => p.druck(h),
            Self::Zone { land, zone, gelaende, hoehe } => {
                finde(&WINDZONEN, land, zone).ok_or("Diese Windzone gibt es nicht.")?;
                if land == IT {
                    italien(gelaende, *hoehe, h)
                } else {
                    deutschland(zone, *hoehe, h)
                }
            }
        }
    }
}
/// Vereinfachter Böenstaudruck nach NA.B.3.2 und Höhenzuschlag nach NA.A.2.
fn deutschland(zone: &str, hoehe: f64, h: f64) -> Result<f64, String> {
    let q: [f64; 3] = match zone {
        "1" => [0.50, 0.65, 0.75],
        "2" => [0.65, 0.80, 0.90],
        "2K" => [0.85, 1.00, 1.10],
        "3" => [0.80, 0.95, 1.10],
        "3K" => [1.05, 1.20, 1.30],
        "4" => [0.95, 1.15, 1.30],
        "4K" => [1.25, 1.40, 1.55],
        _ => [1.40, f64::NAN, f64::NAN],
    };
    let stufe = [10., 18., 25.].iter().position(|g| h <= *g);
    let q = stufe.map(|i| q[i]).filter(|q| q.is_finite());
    let q = q.ok_or("Für diese Gebäudehöhe reicht die einfache Windtabelle nicht.")?;
    if hoehe > WIND_DE_BIS {
        return Err(format!("Über {WIND_DE_BIS:.0} m Meereshöhe braucht der Wind einen eigenen Wert für den Ort."));
    }
    Ok(if hoehe > WIND_DE_AB { q * (0.2 + hoehe / 1000.) } else { q })
}
/// NTC 2018 § 3.3.1 bis 3.3.7 in Zone 1 mit 50 Jahren Wiederkehr und
/// Topografiebeiwert 1. Die Formel gleicht der im Windprofil.
fn italien(gelaende: &str, hoehe: f64, h: f64) -> Result<f64, String> {
    if hoehe > HOECHSTENS {
        return Err(format!("Über {HOECHSTENS:.0} m Meereshöhe braucht der Wind einen eigenen Wert für den Ort."));
    }
    // Fig. 3.3.2, Zone 1, mehr als 30 km von der Küste.
    let stufe = usize::from(hoehe > 500.) + usize::from(hoehe > 750.);
    let kategorie = match gelaende {
        "A" => 5,
        "B" => 4,
        "C" => [3, 4, 4][stufe],
        "D" => [2, 3, 4][stufe],
        _ => return Err("Die Umgebung des Hauses fehlt.".into()),
    };
    // Tab. 3.3.II
    let (kr, z0, zmin) = match kategorie {
        2 => (0.19, 0.05, 4.),
        3 => (0.20, 0.10, 5.),
        4 => (0.22, 0.30, 8.),
        _ => (0.23, 0.70, 12.),
    };
    // Tab. 3.3.I, Zone 1: vb,0 = 25 m/s, a0 = 1000 m, ks = 0,40.
    let ca = 1. + 0.40 * (hoehe / 1000. - 1.).max(0.);
    Profil {
        vb0: 25. * ca,
        cdir: 1.,
        cseason: 1.,
        rho: 1.25,
        co: 1.,
        ki: 1.,
        kr,
        z0,
        zmin,
    }
    .druck(h)
}
