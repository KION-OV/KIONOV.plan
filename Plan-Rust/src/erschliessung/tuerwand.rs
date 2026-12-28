//! Im Grundriss gezeichnete Schachtwand an der Türseite des Aufzugs.
//!
//! Eine Wand gehört zum Schacht, wenn sie parallel zur Türseite an der
//! Außenkante anliegt. Hat sie an der Aufzugtür eine passende Türöffnung,
//! beginnt die freie Fläche erst hinter ihr. Ohne Öffnung bleibt sie ein
//! Hindernis.
use super::*;
use crate::kern::{Doc, Item, Kind};

/// So weit darf die Wandfläche von der Außenkante des Schachts abweichen.
const ANLIEGEND: f64 = 0.05;
/// Zulässige Abweichung der Öffnung von Türbreite und Türhöhe.
const SPIEL: f64 = 0.02;

fn schnittlaenge(a: (f64, f64), b: (f64, f64)) -> f64 {
    (a.1.min(b.1) - a.0.max(b.0)).max(0.)
}

impl Schachtangabe {
    /// Tiefe der gezeichneten Schachtwand vor der Tür. 0 ohne solche Wand oder
    /// wenn ihr die Türöffnung fehlt.
    pub(super) fn schachtwand(&self, doc: &Doc) -> f64 {
        let Some(a) = &self.aufzug else { return 0. };
        let (mitte, laengs, aussen) = self.tuerachse(a.tuerseite);
        let dot = |a: Pt, b: Pt| a.x * b.x + a.y * b.y;
        // Lage eines Bauteils längs der Türseite.
        let strecke = |i: &Item| {
            let (p, q) = (dot(i.a - mitte, laengs), dot(i.b - mitte, laengs));
            (p.min(q), p.max(q))
        };
        let tuer = (-a.tuer_breite / 2., a.tuer_breite / 2.);
        let mut tiefe = 0_f64;
        for w in doc.items.iter().filter(|i| i.kind == Kind::Wall) {
            let (p, q) = (dot(w.a - mitte, aussen), dot(w.b - mitte, aussen));
            let innen = p - w.thick / 2. - self.wand;
            let davor = schnittlaenge(strecke(w), tuer);
            if (p - q).abs() > 1e-3 || innen.abs() > ANLIEGEND || davor <= SPIEL {
                continue;
            }
            let passt = |i: &&Item| {
                i.kind == Kind::Door && i.host == w.id && i.sill <= SPIEL && i.height >= a.tuer_hoehe - SPIEL
            };
            let offen: f64 = doc.items.iter().filter(passt).map(|i| schnittlaenge(strecke(i), tuer)).sum();
            if offen < davor - SPIEL {
                return 0.;
            }
            tiefe = tiefe.max(p + w.thick / 2. - self.wand);
        }
        tiefe
    }
}
