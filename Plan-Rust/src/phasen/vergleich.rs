//! PLN-08 · Öffnungen und Grundrisse im Vergleich mit dem festgehaltenen
//! Bestand. Was bleibt, entfällt oder neu ist, entscheidet derselbe Vergleich
//! wie im Umbauplan. Dieses Modul ergänzt nur, welche neue Öffnung eine alte
//! ersetzt.
use super::{width, Baseline, Book, Doc, Item, Kind, Pt, Report, Stage};
use std::collections::BTreeSet;

/// Öffnungen liegen übereinander, wenn sie mehr als diese Fläche teilen.
const GEMEINSAM: f64 = 1e-6;

/// Was der Umbau mit einer Öffnung macht.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Wechsel {
    Bleibt,
    /// Dieselbe Öffnung mit anderer Lage oder anderen Maßen.
    Geaendert,
    /// Gleiche Art an derselben Stelle. Kennung der anderen Öffnung.
    Ersetzt(String),
    /// Andere Art an derselben Stelle, etwa Fenster zu Tür.
    Umgebaut(String),
    /// Im Bestand ohne Nachfolger, im Entwurf ohne Vorgänger.
    Einzeln,
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Oeffnung {
    /// Geschoss im Entwurf. Fehlt, wenn es das Geschoss nicht mehr gibt.
    pub ix: Option<usize>,
    pub kennung: String,
    pub item: Item,
    pub wechsel: Wechsel,
}
/// Grundriss eines Geschosses im festgehaltenen Bestand.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Altgeschoss {
    pub ix: Option<usize>,
    pub kennung: String,
    pub doc: Doc,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Vergleich {
    pub alt: Vec<Oeffnung>,
    pub neu: Vec<Oeffnung>,
    pub geschosse: Vec<Altgeschoss>,
}
impl Vergleich {
    pub fn neue(&self, kennung: &str) -> Option<&Oeffnung> {
        self.neu.iter().find(|o| o.kennung == kennung)
    }
}

/// Gemeinsame Fläche zweier Öffnungen auf derselben Wandachse, sonst 0.
fn gemeinsam((wa, a): (&Item, &Item), (wb, b): (&Item, &Item)) -> f64 {
    let l = width(wa);
    if l < 1e-9 {
        return 0.;
    }
    let u = (wa.b - wa.a) * (1. / l);
    let quer = |p: Pt| ((p - wa.a).x * u.y - (p - wa.a).y * u.x).abs();
    if [wb.a, wb.b, b.a, b.b].into_iter().any(|p| quer(p) > 1e-6) {
        return 0.;
    }
    super::overlap(wa, a, b)
}

/// `None`, solange kein Bestand festgehalten ist.
pub(crate) fn lesen(d: &Doc, b: &Book) -> Option<Vergleich> {
    if b.phases.is_empty() {
        return None;
    }
    let jetzt = Baseline::read(d, b);
    let heute = |uid: &str| jetzt.0.iter().position(|f| f.uid == uid);
    let bericht = Report::compare(&b.phases, &jetzt);
    let zeilen = |stufe: Stage| {
        bericht.rows.iter().filter(move |r| r.stage == stufe && !r.cut && r.item.kind.is_opening())
    };
    let neu_oder_anders: BTreeSet<&str> = zeilen(Stage::Added).map(|r| r.key.as_str()).collect();
    // Der Bericht kennt je Öffnung nur „bleibt“, „geändert“ und „entfällt“.
    let art = |grund: &str| match grund {
        "bleibt" => Wechsel::Bleibt,
        "geändert" => Wechsel::Geaendert,
        _ => Wechsel::Einzeln,
    };
    let mut alt: Vec<Oeffnung> = zeilen(Stage::Stock)
        .map(|r| Oeffnung {
            ix: b.phases.0.get(r.ix).and_then(|f| heute(&f.uid)),
            kennung: r.key.clone(),
            item: r.item.clone(),
            wechsel: art(r.reason),
        })
        .collect();
    let mut neu: Vec<Oeffnung> = Vec::new();
    for (ix, f) in jetzt.0.iter().enumerate() {
        for i in f.doc.items.iter().filter(|i| i.kind.is_opening()) {
            let kennung = f.keys[&i.id].clone();
            let wechsel = if !neu_oder_anders.contains(kennung.as_str()) {
                Wechsel::Bleibt
            } else if alt.iter().any(|a| a.kennung == kennung) {
                Wechsel::Geaendert
            } else {
                Wechsel::Einzeln
            };
            neu.push(Oeffnung { ix: Some(ix), kennung, item: i.clone(), wechsel });
        }
    }
    zuordnen(b, &jetzt, &mut alt, &mut neu);
    let geschosse = b
        .phases
        .0
        .iter()
        .map(|f| Altgeschoss { ix: heute(&f.uid), kennung: f.uid.clone(), doc: f.doc.clone() })
        .collect();
    Some(Vergleich { alt, neu, geschosse })
}

/// Jede alte Öffnung bekommt höchstens eine neue. Die größte gemeinsame
/// Fläche geht vor.
fn zuordnen(b: &Book, jetzt: &Baseline, alt: &mut [Oeffnung], neu: &mut [Oeffnung]) {
    // Die alte Wand steht im archivierten Stand, nicht in der Teilung des Berichts.
    let alte_wand = |o: &Oeffnung| {
        let f = b.phases.0.iter().find(|f| f.keys.get(&o.item.id) == Some(&o.kennung))?;
        let host = f.doc.items.iter().find(|i| i.id == o.item.id)?.host;
        f.doc.items.iter().find(|w| w.id == host && w.kind == Kind::Wall)
    };
    let neue_wand = |o: &Oeffnung| {
        let f = jetzt.0.get(o.ix?)?;
        f.doc.items.iter().find(|w| w.id == o.item.host && w.kind == Kind::Wall)
    };
    let mut paare = Vec::new();
    for (i, a) in alt.iter().enumerate().filter(|(_, a)| a.wechsel == Wechsel::Einzeln && a.ix.is_some()) {
        let Some(wa) = alte_wand(a) else { continue };
        for (j, n) in neu.iter().enumerate().filter(|(_, n)| n.wechsel == Wechsel::Einzeln && n.ix == a.ix) {
            let Some(wn) = neue_wand(n) else { continue };
            let f = gemeinsam((wa, &a.item), (wn, &n.item));
            if f > GEMEINSAM {
                paare.push((f, i, j));
            }
        }
    }
    paare.sort_by(|x, y| y.0.total_cmp(&x.0).then((x.1, x.2).cmp(&(y.1, y.2))));
    for (_, i, j) in paare {
        if alt[i].wechsel != Wechsel::Einzeln || neu[j].wechsel != Wechsel::Einzeln {
            continue;
        }
        let als = if alt[i].item.kind == neu[j].item.kind { Wechsel::Ersetzt } else { Wechsel::Umgebaut };
        alt[i].wechsel = als(neu[j].kennung.clone());
        neu[j].wechsel = als(alt[i].kennung.clone());
    }
}

/// Achse einer Wand aus dem festgehaltenen Bestand, auch wenn es sie im
/// Entwurf nicht mehr gibt.
pub(crate) fn alte_wand(b: &Book, kennung: &str) -> Option<(Pt, Pt)> {
    b.phases.0.iter().find_map(|f| {
        let id = f.keys.iter().find(|(_, k)| *k == kennung)?.0;
        f.doc.items.iter().find(|i| i.id == *id && i.kind == Kind::Wall).map(|i| (i.a, i.b))
    })
}
