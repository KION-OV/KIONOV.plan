//! LIVE-06 · Schnee und Wind am Standort des Projekts.
//! Bericht: Plan-Rust/Test/LIVE-06/Schnee-und-Wind.md
//!
//! Die Person wählt Land und Zonen oder trägt einen eigenen Wert mit Quelle
//! ein. Nur in Italien folgt die Zone auch aus der Provinz, weil das Gesetz
//! sie dort je Provinz nennt. Die Meereshöhe kommt aus der Vermessung oder dem
//! Gelände und wird hier nicht noch einmal gespeichert.
use super::meldungen::zahl;
use crate::{detail::Book, kern::Doc, vermessung::Source};
use serde::{Deserialize, Serialize};
use tragwerk::ueberschlag::{
    standort::{self as zonen, Windansatz, DE, IT},
    Projektlasten,
};

mod auftrag;
pub(in crate::mitrechnung) mod dialog;
pub(crate) mod fachauftrag;
pub(crate) use auftrag::Auftrag;

type R<T> = Result<T, String>;

/// Schnee am Boden in kN/m², solange im Projekt nichts zum Ort steht: Zone 2
/// bis 285 m Höhe nach DIN EN 1991-1-3/NA:2019-04.
const START: f64 = 0.85;
/// Diese Höhe in m gehört zur Startannahme.
const STARTHOEHE: f64 = 285.;
/// Formbeiwert für flache Dächer, DIN EN 1991-1-3 5.3 und NTC 2018 § 3.4.3.
const FLACH: f64 = 0.8;
/// Nach einer größeren Verschiebung in m muss jemand die Zone bestätigen.
const VERSETZT: f64 = 1000.;
/// So weit in m dürfen zwei Höhenangaben auseinanderliegen.
const HOEHE_GLEICH: f64 = 1.;

/// Kennwerte, an denen die Leiste erkennt, woher der Schnee stammt.
const BELEGT: &str = "Schneelast am Boden, belegt";
const ANGENOMMEN: &str = "Schneelast am Boden, angenommen";

/// Eigener Wert in kN/m² mit Quelle.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Eigen {
    pub wert: f64,
    pub quelle: String,
}
/// Lage des Projekts, für die jemand die Zonen gewählt hat.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Ort {
    /// Name des Lagebezugs, etwa „EPSG:25832“.
    pub bezug: String,
    pub punkt: [f64; 2],
}
/// Gewählte Zonen und eigene Werte. Sie gelten für alle Häuser des Projekts.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Standortlasten {
    /// Landeskürzel aus zwei Großbuchstaben, etwa „IT“.
    pub land: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub schneezone: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub windzone: String,
    /// Umgebung des Hauses, nur für den Wind in Italien.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub gelaende: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub schnee: Option<Eigen>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wind: Option<Eigen>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ort: Option<Ort>,
}
impl Standortlasten {
    pub fn is_empty(&self) -> bool {
        self == &Self::default()
    }
    pub fn pruefe(&self) -> R<()> {
        if self.is_empty() {
            return Ok(());
        }
        if self.land.len() != 2 || !self.land.bytes().all(|b| b.is_ascii_uppercase()) {
            return Err("Für Schnee und Wind zuerst das Land wählen.".into());
        }
        for (code, liste, was) in [
            (&self.schneezone, &zonen::SCHNEEZONEN[..], "Schneezone"),
            (&self.windzone, &zonen::WINDZONEN[..], "Windzone"),
            (&self.gelaende, &zonen::GELAENDE[..], "Umgebung"),
        ] {
            if !code.is_empty() && zonen::finde(liste, &self.land, code).is_none() {
                return Err(format!("{was} „{code}“ gibt es in diesem Land nicht."));
            }
        }
        for (eigen, code, hoechstens, was) in [
            (&self.schnee, &self.schneezone, 50., "Schnee"),
            (&self.wind, &self.windzone, 5., "Wind"),
        ] {
            let Some(e) = eigen else { continue };
            if !code.is_empty() {
                return Err(format!("{was}: entweder eine Zone oder einen eigenen Wert angeben."));
            }
            if !(e.wert > 0. && e.wert <= hoechstens) {
                return Err(format!("{was}: einen Wert über 0 und bis {hoechstens} kN/m² eingeben."));
            }
            let n = e.quelle.trim().chars().count();
            if n == 0 || n > 200 || e.quelle.chars().any(char::is_control) {
                return Err(format!("{was}: Zum eigenen Wert gehört eine Quelle mit höchstens 200 Zeichen."));
            }
        }
        if self.ort.as_ref().is_some_and(|o| o.bezug.chars().count() > 96 || !o.punkt.iter().all(|v| v.is_finite())) {
            return Err("Die gespeicherte Lage zu Schnee und Wind ist ungültig.".into());
        }
        Ok(())
    }
}

/// Land aus einer freien Gebietsangabe, wenn es eindeutig ist.
fn land_aus(text: &str) -> Option<&'static str> {
    match text.trim().to_lowercase().as_str() {
        "de" | "deu" | "deutschland" | "germany" | "germania" => Some(DE),
        "it" | "ita" | "italien" | "italia" | "italy" => Some(IT),
        "at" | "aut" | "österreich" | "austria" => Some("AT"),
        "ch" | "che" | "schweiz" | "svizzera" | "switzerland" => Some("CH"),
        _ => None,
    }
}
pub(super) fn landname(land: &str) -> &str {
    match land {
        DE => "Deutschland",
        IT => "Italien",
        "AT" => "Österreich",
        "CH" => "Schweiz",
        _ => land,
    }
}

/// Was das Projekt über seinen Ort weiß.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Lage {
    /// Meereshöhe von Projekt-Null in m und ihre Herkunft.
    pub hoehe: Option<(f64, &'static str)>,
    pub ort: Option<Ort>,
    /// Zwei Angaben passen nicht zusammen.
    pub widerspruch: Option<String>,
}
/// Vermessung und Gelände liegen beim ersten Haus und gelten für alle.
pub(super) fn lage(doc: &Doc, book: &Book) -> Lage {
    let b = book.hausgruppe.bezug().map_or(book, |h| crate::hausgruppe::inhalt(doc, book, h).1);
    let mut out = Lage::default();
    let vermessung = b.coordinates.as_ref().filter(|s| s.source != Source::Example);
    // Null heißt in beiden Feldern „nicht eingetragen“.
    let gelaende = Some(b.site.projektnull()).filter(|h| *h != 0.);
    let punkt = vermessung.map(|s| (s, s.placement.map([0.; 3])));
    let vermessen = punkt.map(|(_, p)| p[2]).filter(|h| *h != 0.);
    out.hoehe = match (vermessen, gelaende) {
        (Some(v), Some(g)) if (v - g).abs() > HOEHE_GLEICH => {
            out.widerspruch = Some(format!(
                "Die Vermessung nennt {} m Meereshöhe, das Gelände {} m. Bis das geklärt ist, gilt für Schnee und Wind der höhere Wert.",
                zahl(v, 1),
                zahl(g, 1)
            ));
            Some(if v > g { (v, "aus der Vermessung") } else { (g, "aus dem Gelände") })
        }
        (Some(v), _) => Some((v, "aus der Vermessung")),
        (None, g) => g.map(|g| (g, "aus dem Gelände")),
    };
    out.ort = match (punkt, b.site.grundstueck.as_deref().and_then(|g| g.lage.map(|l| (g.bezug, l)))) {
        (Some((s, p)), _) => Some(Ort { bezug: s.crs.clone(), punkt: [p[0], p[1]] }),
        (None, Some((bezug, l))) => Some(Ort {
            bezug: format!("EPSG:{}", bezug.epsg()),
            punkt: l.gitter(Default::default()),
        }),
        _ => None,
    };
    out
}
fn versetzt(gewaehlt: Option<&Ort>, heute: Option<&Ort>) -> bool {
    let (Some(a), Some(b)) = (gewaehlt, heute) else { return false };
    a.bezug != b.bezug || (a.punkt[0] - b.punkt[0]).hypot(a.punkt[1] - b.punkt[1]) > VERSETZT
}

/// Schnee und Wind, wie der Überschlag sie verwendet.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Klima {
    pub land: String,
    /// Schnee am Boden in kN/m². `None`, wenn der Tragwerksstand die Last auf
    /// dem Dach schon nennt.
    pub boden: Option<f64>,
    /// Der Schnee ist belegt und nicht angenommen.
    pub belegt: bool,
    /// Schnee auf flachem Dach in kN/m².
    pub dach: f64,
    /// Für die Dachdecke, sobald Zone oder Wert zum Ort feststehen.
    pub flachdach: Option<(f64, String)>,
    /// Über 1000 m Meereshöhe bleibt Schnee länger liegen.
    pub hoch: bool,
    pub wind: Option<Windansatz>,
    pub wind_belegt: bool,
    /// Herkunft in ganzen Zeilen für „Damit wurde gerechnet“.
    pub schneetext: String,
    pub windtext: Option<String>,
    /// Gilt nur für geneigte Dächer, solange die Zone fehlt.
    pub offen_dach: Vec<String>,
    pub offen: Vec<String>,
}

/// Löst alle Angaben auf. Zuerst gilt der Tragwerksstand, dann die Wahl im
/// Projekt oder die Provinz, zuletzt die Startannahme.
pub(super) fn aufloesen(doc: &Doc, book: &Book, stand: &Projektlasten) -> Klima {
    let (wahl, gebiet, lage) = (&book.standortlasten, &book.regelwerk.bezug.gebiet, lage(doc, book));
    let laut_projekt = land_aus(&gebiet.land);
    let land: &str = if wahl.land.is_empty() { laut_projekt.unwrap_or_default() } else { &wahl.land };
    let hoehe = lage.hoehe.map(|h| h.0);
    let mut k = Klima { land: land.into(), hoch: hoehe.is_some_and(|h| h > zonen::LANGER_SCHNEE), ..Default::default() };
    let hoehentext = lage.hoehe.map(|(h, woher)| format!("{} m Meereshöhe {woher}", zahl(h, 0)));

    // Eine Wahl gilt nur für den Ort, für den sie getroffen wurde.
    let woanders = versetzt(wahl.ort.as_ref(), lage.ort.as_ref());
    let anderes_land = !wahl.land.is_empty() && laut_projekt.is_some_and(|l| l != wahl.land);
    let gilt = !woanders && !anderes_land;
    let (mut nutzt_wahl, mut braucht_hoehe) = (false, false);
    let provinz = |suche: fn(&str) -> Option<&'static str>| (land == IT).then(|| suche(&gebiet.region)).flatten();

    // Schnee
    let (schneezone, aus_provinz) = match provinz(zonen::schneezone_der_provinz) {
        Some(z) if wahl.schneezone.is_empty() => (z, true),
        _ => (wahl.schneezone.as_str(), false),
    };
    if let Some((s, beleg)) = &stand.schnee {
        (k.dach, k.belegt) = (*s, true);
        k.flachdach = Some((*s, beleg.clone()));
        k.schneetext = format!("Schnee {} kN/m² auf flachem Dach · {beleg}", zahl(*s, 2));
    } else if let Some(e) = &wahl.schnee {
        nutzt_wahl = true;
        k.boden = Some(e.wert);
        k.belegt = gilt;
        k.schneetext = format!("Schnee am Boden {} kN/m² · eigener Wert, {}", zahl(e.wert, 2), e.quelle.trim());
    } else if let Some(z) = zonen::finde(&zonen::SCHNEEZONEN, land, schneezone) {
        nutzt_wahl = !aus_provinz;
        braucht_hoehe = hoehe.is_none();
        let h = hoehe.unwrap_or(STARTHOEHE);
        let zu_hoch = h > zonen::HOECHSTENS;
        let wert = zonen::schnee_am_boden(land, z.code, h.clamp(0., zonen::HOECHSTENS)).unwrap_or(START);
        k.boden = Some(wert);
        k.belegt = hoehe.is_some() && !zu_hoch && (gilt || aus_provinz);
        if zu_hoch {
            k.offen.push(format!(
                "Der Ort liegt über {} m. Dort gelten die Schneezonen nicht mehr, gerechnet ist mit der Last für {0} m. Den Wert für den Ort unter „Schnee und Wind“ mit Quelle eintragen.",
                zahl(zonen::HOECHSTENS, 0)
            ));
        }
        k.schneetext = format!(
            "Schnee am Boden {} kN/m²: {}{}, {} · {}",
            zahl(wert, 2),
            z.name,
            if aus_provinz { " laut Provinz im Projekt" } else { "" },
            hoehentext.clone().unwrap_or_else(|| format!("angenommen {} m Meereshöhe", zahl(STARTHOEHE, 0))),
            zonen::schneenorm(land)
        );
    } else {
        // Ohne Zone gilt in Italien die höchste, sonst wie bisher Zone 2.
        let h = hoehe.unwrap_or(STARTHOEHE).clamp(0., zonen::HOECHSTENS);
        let wert = if land == IT {
            let alle = zonen::SCHNEEZONEN.iter().filter(|z| z.land == IT);
            alle.filter_map(|z| zonen::schnee_am_boden(IT, z.code, h).ok()).fold(0., f64::max)
        } else if hoehe.is_some() {
            zonen::schnee_am_boden(DE, "2", h).unwrap_or(START).max(START)
        } else {
            START
        };
        k.boden = Some(wert);
        k.schneetext = format!(
            "Schnee auf geneigten Dächern: {} kN/m² am Boden, {}, {} · Startannahme, {}",
            zahl(wert, 2),
            if land == IT { "ungünstigste Zone in Italien" } else { "wie in Zone 2" },
            hoehentext.clone().unwrap_or_else(|| format!("bis {} m Höhe", zahl(STARTHOEHE, 0))),
            zonen::schneenorm(land)
        );
        k.offen_dach.push(if ["", DE, IT].contains(&land) {
            "Die Schneezone fehlt im Projekt. Für geneigte Dächer gilt vorläufig ein angenommener Wert.".into()
        } else {
            format!(
                "Für {} kennt die App keine Schneezonen. Für geneigte Dächer gilt vorläufig ein angenommener Wert. Den Wert für den Ort mit Quelle eintragen.",
                landname(land)
            )
        });
        if hoehe.is_some_and(|h| h > zonen::HOECHSTENS) {
            k.offen_dach.push("Über 1500 m Meereshöhe liegt oft mehr Schnee als angenommen.".into());
        }
    }
    if stand.schnee.is_none() {
        k.dach = FLACH * k.boden.unwrap_or(START);
        if k.offen_dach.is_empty() {
            k.flachdach = Some((k.dach, k.schneetext.clone()));
        }
    }

    // Wind
    let windzone = match provinz(zonen::windzone_der_provinz) {
        Some(z) if wahl.windzone.is_empty() => z,
        _ => wahl.windzone.as_str(),
    };
    if let Some((w, beleg)) = &stand.wind {
        (k.wind, k.wind_belegt) = (Some(w.clone()), true);
        k.windtext = Some(format!("Wind · {beleg}"));
    } else if let Some(e) = &wahl.wind {
        nutzt_wahl = true;
        (k.wind, k.wind_belegt) = (Some(Windansatz::Wert(e.wert)), gilt);
        k.windtext = Some(format!("Winddruck {} kN/m² · eigener Wert, {}", zahl(e.wert, 2), e.quelle.trim()));
    } else if let Some(z) = zonen::finde(&zonen::WINDZONEN, land, windzone) {
        nutzt_wahl |= !wahl.windzone.is_empty() || !wahl.gelaende.is_empty();
        braucht_hoehe |= hoehe.is_none();
        // Ohne Angabe gilt die windigste Umgebung.
        let umgebung = zonen::finde(&zonen::GELAENDE, land, &wahl.gelaende);
        let ansatz = Windansatz::Zone {
            land: land.into(),
            zone: z.code.into(),
            gelaende: umgebung.map_or("D", |g| g.code).into(),
            hoehe: hoehe.unwrap_or(0.),
        };
        match ansatz.druck(10.) {
            Ok(_) => {
                k.wind = Some(ansatz);
                k.wind_belegt = hoehe.is_some() && gilt && (land != IT || umgebung.is_some());
            }
            Err(grund) => k.offen.push(format!("Der Wind ist nicht gerechnet. {grund}")),
        }
        let offenes_feld = "Umgebung angenommen als offenes Feld".to_owned();
        let ort = (land == IT).then(|| umgebung.map_or(offenes_feld, |g| format!("Umgebung: {}", g.name)));
        k.windtext = k.wind.as_ref().map(|_| {
            let teile = [Some(z.name.to_owned()), ort, hoehentext.clone()];
            format!("Wind: {} · {}", teile.into_iter().flatten().collect::<Vec<_>>().join(", "), zonen::windnorm(land))
        });
    }

    if braucht_hoehe {
        k.offen.push(
            "Die Meereshöhe fehlt. Sie kommt aus der Vermessung oder dem Gelände und verändert Schnee und Wind deutlich."
                .into(),
        );
    }
    if nutzt_wahl && !gilt {
        k.offen.push(if woanders {
            "Das Grundstück liegt jetzt an einem anderen Ort als bei der Wahl von Schnee und Wind. Die Angaben dort noch einmal bestätigen.".into()
        } else {
            format!(
                "Schnee und Wind sind für {} gewählt, im Projekt steht {}. Eine der beiden Angaben berichtigen.",
                landname(&wahl.land),
                gebiet.land.trim()
            )
        });
    }
    k.offen.extend(lage.widerspruch);
    k
}

impl Klima {
    /// Kennwert für die Einzelheiten. Er trägt seine Herkunft im Namen.
    pub(super) fn kennwert(&self) -> Option<(&'static str, f64)> {
        Some((if self.belegt { BELEGT } else { ANGENOMMEN }, self.boden?))
    }
}
/// Kurzer Zusatz für die Leiste, sobald eine Schneelast mitrechnet.
pub(in crate::mitrechnung) fn zusatz(s: &crate::mitrechnung::Stand) -> Option<&'static str> {
    s.werte.iter().find_map(|w| match w.name.as_str() {
        BELEGT => Some("Schnee belegt"),
        ANGENOMMEN => Some("Schnee angenommen"),
        _ => None,
    })
}
