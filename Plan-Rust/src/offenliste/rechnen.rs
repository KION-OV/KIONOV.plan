//! Berechnung nach einer Änderung. Der [`Speicher`] vergleicht den neuen
//! Modellstand mit dem vorigen und fragt nur die betroffenen Quellen neu.
//!
//! Ein neues Feld im Projekt gilt ohne weiteres Zutun als Teil des Modells und
//! lässt alle Quellen neu rechnen. Nur die Felder in [`NEBEN`] sind ausgenommen.
use super::quellen::{self, Art, Kontext, QUELLEN};
use super::{Angabe, Lage, Liste, Rolle, Ziel};
use crate::{
    detail::Book,
    mitrechnung::{mengenliste, Abbruch, Modellstand},
    planbuch::offenliste as blaetter,
};
use std::collections::{BTreeMap, BTreeSet};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::Arc;

/// Felder, die eine Quelle nur liest, wenn sie in `liest_auch` stehen.
pub(crate) const NEBEN: &[&str] = &[
    "anschlussdetails",
    "ausfuehrung",
    "blender",
    "costs",
    "detailauftraege",
    "durchbruchsanfragen",
    "history",
    "kandidaten",
    "kollisionen",
    "meta",
    "papierplaene",
    "releases",
    "richtpreise",
    "sheets",
    "texte",
];
/// Felder, die keine Zeichnung liest.
const OHNE_BLATT: &[&str] =
    &["blender", "costs", "detailauftraege", "history", "kandidaten", "kollisionen", "papierplaene", "releases", "richtpreise"];
/// Felder, die der Speicher der Blätter selbst vergleicht.
const BLATT_SELBST: &[&str] = &["meta", "sheets"];

/// Teil einer Quelle: ihre Nummer und bei Geschossquellen das Geschoss.
type Platz = (usize, usize);

/// Was sich zwischen zwei Ständen geändert hat.
#[derive(Debug, PartialEq)]
enum Umfang {
    Alles,
    /// Nur Grundrisse oder Aufbauten in diesen Geschossen und diese Felder.
    Teil { geschosse: BTreeSet<usize>, felder: Vec<&'static str> },
}
fn vergleichen(a: &Modellstand, b: &Modellstand) -> Umfang {
    let (x, y) = (&a.book, &b.book);
    let mut geschosse = BTreeSet::new();
    match (&x.house, &y.house) {
        (None, None) => {
            if a.doc != b.doc {
                geschosse.insert(0);
            }
        }
        (Some(h), Some(g)) => {
            let platten = |a: &crate::gebaeude::House, b: &crate::gebaeude::House| {
                a.levels.iter().zip(&b.levels).all(|(a, b)| a.clear == b.clear && a.plate == b.plate)
            };
            let gleich = h.levels.len() == g.levels.len() && h.datum == g.datum && h.stairs == g.stairs && h.roof == g.roof && platten(h, g);
            if !gleich {
                return Umfang::Alles;
            }
            geschosse.extend((0..h.levels.len()).filter(|ix| h.doc(&a.doc, *ix) != g.doc(&b.doc, *ix)));
        }
        _ => return Umfang::Alles,
    }
    if x.identity != y.identity {
        return Umfang::Alles;
    }
    let mut felder = crate::journal::geaenderte_felder(x, y);
    // Den Aufbau des Hauses vergleicht der Abschnitt oben genauer.
    felder.retain(|f| *f != "house");
    // Der Aufbau einer Wand wirkt nur in ihrem Geschoss, für Projektquellen
    // und Blätter zählt er wie eine Änderung im Grundriss.
    let mut je_bauteil = |name: &str, ids: Vec<u32>| {
        if felder.contains(&name) {
            felder.retain(|f| *f != name);
            geschosse.extend(ids.into_iter().map(|id| y.level(id)));
        }
    };
    je_bauteil("walls", anders(&x.walls, &y.walls));
    je_bauteil("windows", anders(&x.windows, &y.windows));
    Umfang::Teil { geschosse, felder }
}
fn anders<T: PartialEq>(a: &BTreeMap<u32, T>, b: &BTreeMap<u32, T>) -> Vec<u32> {
    a.keys().chain(b.keys()).copied().filter(|id| a.get(id) != b.get(id)).collect()
}

/// Ergebnisse je Quelle und Geschoss. Bricht ein Lauf ab, bleibt gemerkt, was
/// noch fehlt.
#[derive(Default)]
pub(crate) struct Speicher {
    letzter: Option<Arc<Modellstand>>,
    teile: BTreeMap<Platz, Arc<Vec<Angabe>>>,
    faellig: BTreeSet<Platz>,
    mengen: mengenliste::Speicher,
    /// Fassung der geladenen Preiskataloge beim letzten Lauf.
    preise: Option<u64>,
    blaetter: blaetter::Speicher,
    blattstand: Option<(Vec<super::Blatt>, Vec<Angabe>)>,
    /// Zählt mit jeder Änderung hoch, die eine Zeichnung betreffen kann.
    modell: u64,
    /// Im letzten Lauf neu gerechnete und wiederverwendete Teile.
    pub neu: usize,
    pub gleich: usize,
}
impl Speicher {
    fn plaetze(b: &Book) -> BTreeSet<Platz> {
        let ebenen = b.house.as_ref().map_or(1, |h| h.levels.len());
        let je = |(i, q): (usize, &&quellen::Quelle)| (0..if matches!(q.art, Art::Geschoss(_)) { ebenen } else { 1 }).map(move |ix| (i, ix));
        QUELLEN.iter().enumerate().flat_map(je).collect()
    }
    fn vormerken(&mut self, m: &Arc<Modellstand>) {
        let alle = Self::plaetze(&m.book);
        let umfang = self.letzter.as_ref().map_or(Umfang::Alles, |a| vergleichen(a, m));
        match umfang {
            Umfang::Alles => {
                self.faellig = alle.clone();
                self.modell += 1;
            }
            Umfang::Teil { geschosse, felder } => {
                let modell = felder.iter().any(|f| !NEBEN.contains(f));
                for &(i, ix) in &alle {
                    let q = QUELLEN[i];
                    let hier = match q.art {
                        Art::Geschoss(_) => geschosse.contains(&ix),
                        _ => !geschosse.is_empty(),
                    };
                    if modell || hier || felder.iter().any(|f| q.liest_auch.contains(f)) {
                        self.faellig.insert((i, ix));
                    }
                }
                let am_blatt = |f: &&'static str| !OHNE_BLATT.contains(f) && !BLATT_SELBST.contains(f);
                if !geschosse.is_empty() || felder.iter().any(am_blatt) {
                    self.modell += 1;
                }
            }
        }
        let preise = crate::richtpreise::bestand::fassung();
        if self.preise.replace(preise) != Some(preise) {
            self.faellig.extend(alle.iter().filter(|p| matches!(QUELLEN[p.0].art, Art::Kosten)));
        }
        self.teile.retain(|p, _| alle.contains(p));
        self.faellig.retain(|p| alle.contains(p));
        self.letzter = Some(m.clone());
    }
    /// Nur die Quellen am Modell, die Blätter noch vom vorigen Lauf.
    pub fn modellteil(&mut self, m: &Arc<Modellstand>, abbruch: &Abbruch) -> Option<Liste> {
        self.vormerken(m);
        let k = Kontext::neu(&m.doc, &m.book, abbruch);
        self.neu = self.faellig.len();
        self.gleich = Self::plaetze(&m.book).len() - self.neu;
        for p in self.faellig.clone() {
            if abbruch.gesetzt() {
                return None;
            }
            let q = QUELLEN[p.0];
            // Scheitert eine Prüfung, bleiben die übrigen Quellen stehen.
            let out = catch_unwind(AssertUnwindSafe(|| {
                let mut out = Vec::new();
                match q.art {
                    Art::Geschoss(f) => f(&k, p.1, &mut out),
                    Art::Projekt(f) => f(&k, &mut out),
                    Art::Kosten => out = quellen::kosten(&k, &mut self.mengen)?,
                }
                Some(out)
            }));
            let out = match out {
                Ok(out) => out?,
                Err(_) => {
                    self.mengen = Default::default();
                    let was = format!("{}: Die Prüfung ist für diesen Stand nicht möglich.", q.name);
                    vec![Angabe::neu(format!("quelle/{}/{}", q.name, p.1), Rolle::Koordination, Ziel::Projekt, was, Lage::NichtPruefbar)]
                }
            };
            // Eine Quelle darf bei Abbruch früher enden, dann fehlt ihr Rest.
            if abbruch.gesetzt() {
                return None;
            }
            self.teile.insert(p, Arc::new(out));
            self.faellig.remove(&p);
        }
        let mut l = self.zusammen();
        l.vorlaeufig = true;
        Some(l)
    }
    /// Die vollständige Liste. `None`, wenn der Lauf abgebrochen wurde.
    pub fn liste(&mut self, m: &Arc<Modellstand>, abbruch: &Abbruch) -> Option<Liste> {
        self.modellteil(m, abbruch)?;
        self.mit_blaettern(m, abbruch)
    }
    /// Zweiter Schritt nach [`Speicher::modellteil`] mit demselben Stand.
    pub fn mit_blaettern(&mut self, m: &Arc<Modellstand>, abbruch: &Abbruch) -> Option<Liste> {
        self.blattstand = Some(blaetter::angaben(&mut self.blaetter, &m.doc, &m.book, self.modell, abbruch)?);
        Some(self.zusammen())
    }
    fn zusammen(&self) -> Liste {
        let (blaetter, angaben) = self.blattstand.as_ref().map_or((&[][..], &[][..]), |b| (&b.0[..], &b.1[..]));
        Liste::aus(self.teile.values().flat_map(|t| t.iter()).chain(angaben).cloned(), blaetter.to_vec())
    }
    /// Im letzten Lauf neu geprüfte und wiederverwendete Blätter.
    pub fn blattzahl(&self) -> (usize, usize) {
        (self.blaetter.neu, self.blaetter.gleich)
    }
}

#[cfg(test)]
pub(super) mod pruefung {
    use super::*;
    /// Alle nötigen Angaben mit ihrem schlechtesten Stand.
    pub fn angaben(m: &Arc<Modellstand>) -> BTreeMap<String, Lage> {
        let mut s = Speicher::default();
        s.liste(m, &Abbruch::default()).unwrap();
        let blaetter = &s.blattstand.as_ref().unwrap().1;
        s.teile.values().flat_map(|t| t.iter()).chain(blaetter).fold(BTreeMap::new(), |mut m, a| {
            let l = m.entry(a.schluessel.clone()).or_insert(a.lage);
            *l = a.lage.min(*l);
            m
        })
    }
    /// Name der Quellen, die nach der Änderung neu rechnen, mit Geschossen.
    pub fn betroffen(a: &Arc<Modellstand>, b: &Arc<Modellstand>) -> BTreeMap<&'static str, usize> {
        let mut s = Speicher { letzter: Some(a.clone()), preise: Some(crate::richtpreise::bestand::fassung()), ..Default::default() };
        s.vormerken(b);
        s.faellig.iter().fold(BTreeMap::new(), |mut m, p| {
            *m.entry(QUELLEN[p.0].name).or_default() += 1;
            m
        })
    }
}
