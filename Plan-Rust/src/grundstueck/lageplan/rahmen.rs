//! LAND-12 · Lage- und Höhenbezug der Ausgabe.
//!
//! Zuerst gilt die Projektvermessung. Fehlt sie, gilt die Lage des Grundstücks
//! ohne benannten Höhenbezug. Ohne beides bleiben die Koordinaten lokal und
//! heißen auch so. Widersprechen sich zwei Angaben, gibt es keine Absteckung.
use super::*;
use crate::grundstueck::Bezug;
use crate::vermessung::Placement;

/// Größter Widerspruch zwischen zwei Lageangaben in Metern. Darunter zählt er
/// als Rundung.
const GLEICH: f64 = 0.001;

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Rahmen {
    /// Name des Lagebezugs, etwa „EPSG:25832“.
    pub lage: String,
    pub epsg: Option<u32>,
    /// Name des Höhenbezugs, wenn er bekannt ist.
    pub hoehenbezug: Option<String>,
    /// Ohne Lagebezug sind Ost und Nord nur lokale Achsen.
    pub lokal: bool,
    /// Von lokalen Metern ins Gitter. Die Höhe bleibt absolut.
    platz: Placement,
    /// Absolute Höhen sind bekannt.
    pub hoehen: bool,
    pub offen: Vec<String>,
    /// Ein Widerspruch, der jede Ausgabe sperrt.
    pub sperre: Option<String>,
}
impl Rahmen {
    pub(crate) fn aus(book: &Book) -> Self {
        let null = book.site.projektnull();
        let lage = book.site.grundstueck.as_deref().and_then(|g| g.lage.map(|l| (g.bezug, l.placement())));
        let mut r = Self {
            lage: "Lokale Koordinaten".into(),
            epsg: None,
            hoehenbezug: None,
            lokal: true,
            platz: Placement::default(),
            hoehen: book.site.hat_gelaende() || null != 0.,
            offen: vec![],
            sperre: None,
        };
        if let Some(s) = &book.coordinates {
            r.lokal = false;
            r.lage = s.crs.clone();
            r.epsg = Bezug::erkennen(&s.crs).ok().map(|e| e.bezug.epsg());
            r.hoehenbezug = Some(s.height.clone());
            r.platz = s.placement;
            // Dieselbe Höhe aus zwei Quellen: Gelände und Vermessung.
            let vermessen = s.placement.map([0.; 3])[2];
            if r.hoehen && (vermessen - null).abs() > GLEICH {
                r.sperre = Some(format!(
                    "Projekt-Null liegt im Gelände auf {} m, in der Vermessung auf {} m. Zuerst den Höhenbezug klären.",
                    de(null, 3),
                    de(vermessen, 3)
                ));
            } else if !r.hoehen {
                r.offen.push(format!(
                    "Im Standort fehlt die absolute Höhe von Projekt-Null. Die Vermessung nennt {} m.",
                    de(vermessen, 3)
                ));
            }
            if let Some((bezug, l)) = lage {
                let weit = [[0., 0.], [100., 0.]].into_iter().any(|[x, y]| {
                    let (p, q) = (l.map([x, y, 0.]), s.placement.map([x, y, 0.]));
                    // Der Maßstab der Vermessung ist kein Widerspruch.
                    (p[0] - q[0]).hypot(p[1] - q[1]) > GLEICH + x * (s.placement.scale - 1.).abs()
                });
                if weit || r.epsg.is_some_and(|e| e != bezug.epsg()) {
                    r.sperre = Some("Die Lage des Grundstücks und die Projektvermessung widersprechen sich. Zuerst eine der beiden Angaben berichtigen.".into());
                }
            }
        } else if let Some((bezug, l)) = lage {
            r.lokal = false;
            r.lage = format!("EPSG:{}", bezug.epsg());
            r.epsg = Some(bezug.epsg());
            r.platz = l;
        }
        // BIM-40: Ein verschobenes Haus hat eigene lokale Koordinaten.
        if book.hausgruppe.aktiv().is_some_and(|h| h.lage != Pt::default() || h.drehung != 0. || h.hoehe != 0.) {
            r.sperre = Some("Das geöffnete Haus liegt nicht im Nullpunkt des Projekts. Für Lageplan und Absteckung das Bezugshaus öffnen.".into());
        }
        if r.lokal {
            r.offen.push("Kein Lagebezug. Ost und Nord sind lokale Achsen ab dem Ursprung der Zeichnung.".into());
        }
        if !r.hoehen {
            r.offen.push("Die absolute Höhe von Projekt-Null ist nicht festgelegt. Alle Höhen bleiben offen.".into());
        } else if r.hoehenbezug.is_none() {
            r.offen.push("Der Höhenbezug ist nicht benannt.".into());
        }
        r
    }
    /// Ost und Nord zu einem lokalen Punkt.
    pub(crate) fn gitter(&self, p: Pt) -> [f64; 2] {
        let q = self.platz.map([p.x, p.y, 0.]);
        [q[0], q[1]]
    }
    /// Lokale Meter zu Ost und Nord.
    pub(crate) fn lokal(&self, q: [f64; 2]) -> Pt {
        let p = self.platz.inverse([q[0], q[1], 0.]);
        Pt::new(p[0], p[1])
    }
    /// Gittermeter je lokalem Meter.
    pub(crate) fn massstab(&self) -> f64 {
        self.platz.scale
    }
    pub(crate) fn winkel(&self) -> f64 {
        self.platz.angle
    }
    pub(crate) fn hoehenname(&self) -> &str {
        match &self.hoehenbezug {
            Some(h) => h,
            None if self.hoehen => "nicht benannt",
            None => "offen",
        }
    }
}
