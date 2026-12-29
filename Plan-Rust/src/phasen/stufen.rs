//! KOS-02 · Bestand, Rückbau und Neubau je Bauteil als Zahlen. Grundlage ist
//! derselbe Vergleich wie im Umbauplan.
use super::{Baseline, Book, Doc, Kind, Report, Stage};
use std::collections::{BTreeMap, BTreeSet};

/// Teil, der durch den Umbau entfällt oder eine alte Öffnung schließt.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Eingriff {
    pub ix: usize,
    /// Bauteil zum Anspringen. Bei einem Ausschnitt ist es die Wand.
    pub id: u32,
    pub kennung: String,
    pub art: Kind,
    /// Durchbruch oder Schließung in einer Wand, die bleibt.
    pub ausschnitt: bool,
    pub bezeichnung: String,
    /// Volumen auf der Wandachse, bei Öffnungen 0.
    pub volumen: f64,
    pub dicke: f64,
}
/// BIM-47: Balkon, der ganz oder zum Umbau entfällt.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Balkonrueckbau {
    pub ix: usize,
    pub id: u32,
    pub titel: String,
    pub flaeche: f64,
    pub dicke: f64,
    /// Beton der Platte ohne Anschluss an die Decke.
    pub beton: f64,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Stufen {
    /// Neue und geänderte Bauteile des Entwurfs mit Geschoss und Nummer.
    pub neu: BTreeSet<(usize, u32)>,
    pub rueckbau: Vec<Eingriff>,
    pub schliessungen: Vec<Eingriff>,
    /// Geschosse, die es im festgehaltenen Bestand schon gibt.
    pub bestand: BTreeSet<usize>,
    /// BIM-47: Balkone des Entwurfs, `true` für neu oder geändert. Fehlt einer,
    /// wurde der Bestand ohne Balkone festgehalten.
    pub balkone: BTreeMap<u32, bool>,
    pub balkonrueckbau: Vec<Balkonrueckbau>,
}

/// `None`, solange kein Bestand festgehalten ist.
pub(crate) fn lesen(d: &Doc, b: &Book) -> Option<Stufen> {
    if b.phases.is_empty() {
        return None;
    }
    let jetzt = Baseline::read(d, b);
    let mut out = Stufen {
        bestand: jetzt
            .0
            .iter()
            .enumerate()
            .filter(|(_, f)| b.phases.0.iter().any(|g| g.uid == f.uid))
            .map(|(ix, _)| ix)
            .collect(),
        ..Stufen::default()
    };
    let bericht = Report::compare(&b.phases, &jetzt);
    for z in &bericht.balkone {
        let (id, a) = (z.balkon.id, &z.balkon.angabe);
        match z.stage {
            Stage::Added => {
                out.balkone.insert(id, true);
            }
            Stage::Stock if z.reason == "bleibt" => {
                out.balkone.insert(id, false);
            }
            Stage::Removed => out.balkonrueckbau.push(Balkonrueckbau {
                ix: z.ix,
                id,
                titel: z.balkon.titel(),
                flaeche: a.flaeche(),
                dicke: a.dicke,
                beton: a.plattenvolumen(),
            }),
            _ => {}
        }
    }
    for r in bericht.rows {
        let ziel = match r.stage {
            Stage::Removed => &mut out.rueckbau,
            Stage::Added if r.cut => &mut out.schliessungen,
            Stage::Added => {
                out.neu.insert((r.ix, r.item.id));
                continue;
            }
            _ => continue,
        };
        ziel.push(Eingriff {
            ix: r.ix,
            id: if r.cut { r.host } else { r.item.id },
            kennung: r.key.clone(),
            art: r.item.kind,
            ausschnitt: r.cut,
            bezeichnung: r.label(),
            volumen: r.wall,
            dicke: r.item.thick,
        });
    }
    Some(out)
}
