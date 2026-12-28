//! LAND-04 · Was die Prüfung der Grundstücksauflagen vom Standort braucht:
//! Hauslagen der Studie, Bezugshöhe und Bestandsgelände. Hier wird nichts
//! geändert.
use super::*;

/// Hauslage der Studie mit absoluter Fußbodenhöhe.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Studie {
    pub name: String,
    pub ring: [Pt; 4],
    pub geschosse: usize,
    pub geschosshoehe: f64,
    pub fuss: f64,
}

impl Site {
    pub(crate) fn studien(&self) -> Vec<Studie> {
        self.variants
            .iter()
            .map(|v| Studie {
                name: v.name.clone(),
                ring: v.ring(),
                geschosse: v.count,
                geschosshoehe: v.height,
                fuss: v.base,
            })
            .collect()
    }
    /// Absolute Höhe von Projekt-Null.
    pub(crate) fn projektnull(&self) -> f64 {
        self.datum
    }
    /// Bestandsgelände entlang einer Linie: Station und absolute Höhe. Mehrere
    /// Züge heißen, dass dazwischen kein Gelände aufgenommen ist.
    pub(crate) fn bestandsprofil(&self, linie: &[Pt]) -> Result<Vec<Vec<[f64; 2]>>, String> {
        let land = self.land.as_ref().ok_or("Bestandsgelände fehlt.")?;
        erdarbeit::hanghaus::formen::bestandsprofil(land, linie)
    }
    /// Prüfsumme des Bestandsgeländes. Leer ohne Gelände.
    pub(crate) fn gelaendesumme(&self) -> String {
        self.land.as_ref().map(crate::rechnung::pruefsumme).unwrap_or_default()
    }
    /// Gelände aus Randpunkten mit Höhe und Hauslagen für Beispiele.
    pub(crate) fn beispielstudie(name: &str, rand: &[(Pt, f64)], lagen: Vec<Studie>) -> Result<Self, String> {
        let null = lagen.first().map_or(0., |s| s.fuss);
        let site = Self {
            land: Some(Terrain {
                points: rand
                    .iter()
                    .enumerate()
                    .map(|(i, &(p, z))| terrain::Node { code: format!("G{}", i + 1), p, z })
                    .collect(),
                limits: (0..rand.len()).collect(),
                source: name.into(),
                ..Terrain::default()
            }),
            variants: lagen
                .into_iter()
                .map(|s| Variant {
                    name: s.name,
                    p: s.ring[0],
                    width: s.ring[2].x - s.ring[0].x,
                    depth: s.ring[2].y - s.ring[0].y,
                    count: s.geschosse,
                    height: s.geschosshoehe,
                    base: s.fuss,
                })
                .collect(),
            datum: null,
            show_land: true,
            ..Self::default()
        };
        site.validate()?;
        Ok(site)
    }
}
