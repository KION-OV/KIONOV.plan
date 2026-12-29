//! PLN-05 · Höhen eines Gebäudes für Ansicht, Schnitt und Lageplan. Alle
//! Zeichnungen lesen dieselben Werte aus dem Modell, absolut über ±0,00.
use crate::{
    baukoerper::{
        dach::{daecher, wand},
        Kind,
    },
    detail::Book,
};

/// Traufe und First eines Dachs.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Dachhoehe {
    pub name: String,
    /// Oberkante der Dachhaut in der Außenwandflucht. So führt auch das Dach
    /// seine Traufhöhe.
    pub traufe: f64,
    /// Höchster Punkt der Dachhaut.
    pub first: f64,
    /// Bis 5 Grad Neigung gibt es keinen First, nur einen Dachrand.
    pub flach: bool,
}

pub(crate) fn dachhoehen(b: &Book) -> Vec<Dachhoehe> {
    let mut out = Vec::new();
    for d in daecher(b) {
        let Some(ix) = wand::ebene_von(b, d) else { continue };
        let z = b.house.as_ref().map_or(0., |h| h.z(ix));
        let Ok(flaechen) = d.flaechen() else { continue };
        let first = flaechen
            .iter()
            .flat_map(|f| f.ring.iter().map(|&p| f.ebene.at(p)))
            .fold(d.traufe, f64::max);
        out.push(Dachhoehe {
            name: d.name.clone(),
            traufe: z + d.traufe,
            first: z + first,
            flach: d.neigung() <= 5.,
        });
    }
    // Frei gezeichnete Satteldächer ohne Dachteile.
    for k in b.volumes.bodies.iter().filter(|k| k.kind == Kind::Roof) {
        if daecher(b).iter().any(|d| k.id.starts_with(&d.id)) {
            continue;
        }
        let traufe = k.z(b);
        out.push(Dachhoehe { name: k.label.clone(), traufe, first: traufe + k.summit(), flach: false });
    }
    out
}
