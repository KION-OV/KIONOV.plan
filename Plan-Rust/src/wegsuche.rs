//! Gemeinsame Wegsuche für Fluchtwege (BRA-03) und barrierefreie Wege
//! (BAA-02, BAA-03).
//!
//! Begehbar sind die erkannten Raumflächen und die Türöffnungen eines
//! Geschosses ohne Wände, Möbel, Sanitärobjekte, Stützen, Treppenläufe,
//! Treppenöffnungen, Lufträume und Teilgeschosse. Gerechnet wird auf den Eckpunkten des
//! Modells, ohne Raster (siehe [`gebiet`] und [`suche`]). Geschosse verbinden
//! sich über Treppen und weitere [`Verbindung`]en.
//!
//! Das Modul kennt keine Grenzwerte und trifft keine Aussage zur
//! Zulässigkeit. Es liefert Linienzug, Länge, engste Stelle und den Ort, an
//! dem ein Weg endet.
use crate::ausbau::geometrie::ebenen_doc;
use crate::barrierefrei::{durchgang, hindernisse, Hindernisart};
use crate::detail::Book;
use crate::kern::{Doc, Kind, Pt};
use crate::oeffnung::wandform;
use std::collections::BTreeSet;

pub(crate) mod ansicht;
mod fern;
mod gebiet;
pub(crate) mod grenzwert;
pub(crate) mod strecke;
mod suche;
#[cfg(test)]
pub(crate) mod tests;

pub(crate) use fern::Fernpunkt;
use gebiet::Gebiet;
pub(crate) use gebiet::Vieleck;
use suche::Sichtnetz;
pub(crate) use suche::{Feld, Ohne, Ziel, TOLERANZ};

type R<T> = Result<T, String>;

/// Prüfabstand neben der Wandfläche, um den Raum an einer Tür zu finden, in m.
const NEBEN: f64 = 0.02;

/// Erkannter Raum eines Geschosses.
#[derive(Clone, Debug)]
pub(crate) struct Raum {
    pub ebene: usize,
    pub key: String,
    pub label: String,
    pub form: Vieleck,
    pub mitte: Pt,
    /// Falsch bei einem Raum ganz ohne Boden, etwa über einem Luftraum.
    pub boden: bool,
}

/// Türöffnung mit den Räumen auf beiden Seiten. `None` steht für außen.
#[derive(Clone, Debug)]
pub(crate) struct Tuer {
    pub id: u32,
    pub ebene: usize,
    pub a: Pt,
    pub b: Pt,
    pub zelle: Vieleck,
    /// Lichte Breite aus der Ausstattung. Ohne Ausstattung ist nur das
    /// Rohbaumaß bekannt.
    pub licht: Option<f64>,
    /// Nummern in [`Netz::raeume`], links und rechts der Tür.
    pub raeume: [Option<usize>; 2],
}
impl Tuer {
    pub fn mitte(&self) -> Pt {
        (self.a + self.b) * 0.5
    }
    pub fn rohbau(&self) -> f64 {
        self.a.dist(self.b)
    }
    /// Punkt dicht vor der Tür im angegebenen Raum.
    pub fn vor(&self, raum: &Raum) -> Option<Pt> {
        let u = gebiet::einheit(self.b - self.a)?;
        let (n, m) = (Pt::new(-u.y, u.x), self.mitte());
        let ecken = self.zelle.punkte.iter();
        let halb = ecken.map(|p| gebiet::dot(*p - m, n).abs());
        let v = n * (halb.fold(0., f64::max) + NEBEN);
        [m + v, m - v].into_iter().find(|p| raum.form.enthaelt(*p))
    }
    /// Liegt genau auf einer Seite ein Raum?
    pub fn nach_aussen(&self) -> bool {
        self.raeume[0].is_some() != self.raeume[1].is_some()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Verbindungsart {
    /// Treppe ab diesem Geschoss.
    Treppe(usize),
    /// Eingetragene Rampe oder Aufzug aus BAA-03.
    Stufenlos(u32),
}

/// Übergang zwischen zwei Stellen, meist in verschiedenen Geschossen.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Verbindung {
    pub art: Verbindungsart,
    pub titel: String,
    /// Geschoss und Anschlusspunkt an beiden Enden.
    pub von: (usize, Pt),
    pub nach: (usize, Pt),
    /// Lauflänge in m.
    pub laenge: f64,
    pub breite: Option<f64>,
    /// Lauflinie im Grundriss.
    pub linie: Vec<Pt>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Wegpunkt {
    pub ebene: usize,
    pub ort: Pt,
    /// Verbindung, über die dieser Punkt vom vorigen aus erreicht wird.
    pub verbindung: Option<usize>,
}

/// Schmale Stelle auf einem Weg.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Engstelle {
    pub ebene: usize,
    pub von: Pt,
    pub bis: Pt,
    pub breite: f64,
    /// Tür, Raum oder Verbindung.
    pub name: String,
    pub tuer: Option<u32>,
    /// Rohbaumaß einer Tür. Die lichte Breite ist kleiner und unbekannt.
    pub roh: bool,
}
impl Engstelle {
    pub fn mitte(&self) -> Pt {
        (self.von + self.bis) * 0.5
    }
}

/// Kürzester Weg als Linienzug.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Weg {
    /// Nummer des erreichten Ziels.
    pub ziel: usize,
    pub laenge: f64,
    pub punkte: Vec<Wegpunkt>,
    /// Türen in Laufrichtung.
    pub tueren: Vec<u32>,
    pub engste: Option<Engstelle>,
}
impl Weg {
    /// Teilstrecken auf der Fläche mit ihrer laufenden Nummer.
    pub fn strecken(&self) -> impl Iterator<Item = (usize, Wegpunkt, Wegpunkt)> + '_ {
        self.abschnitte().filter(|(_, _, b)| b.verbindung.is_none())
    }
    /// Alle Teilstrecken, auch Treppen und andere Verbindungen.
    pub fn abschnitte(&self) -> impl Iterator<Item = (usize, Wegpunkt, Wegpunkt)> + '_ {
        self.punkte
            .windows(2)
            .enumerate()
            .map(|(i, w)| (i, w[0], w[1]))
    }
    /// Anfang des Wegs bis zum Eckpunkt mit dieser Nummer, um Stellen davor
    /// zu suchen. Länge und Türen bleiben die des ganzen Wegs.
    pub fn bis(&self, n: usize) -> Self {
        Self {
            punkte: self.punkte[..=n.min(self.punkte.len() - 1)].to_vec(),
            ..self.clone()
        }
    }
    /// Benutzte Verbindungen in Laufrichtung.
    pub fn verbindungen(&self) -> Vec<usize> {
        self.punkte.iter().filter_map(|p| p.verbindung).collect()
    }
}

/// Was das Netz enthalten soll.
#[derive(Clone, Debug, Default)]
pub(crate) struct Vorgaben {
    /// Türen, die geschlossen bleiben.
    pub gesperrt: BTreeSet<u32>,
    /// Geforderte Breite. Schmalere Stellen sind dann kein Weg.
    pub breite: Option<f64>,
    /// Eigene Breite für Türöffnungen. Ohne Angabe gilt `breite`.
    pub tuerbreite: Option<f64>,
    /// Möbel, Sanitärobjekte und Stützen weglassen, um eine Stelle zu
    /// finden, die nur sie versperren.
    pub ohne_einbauten: bool,
    /// Treppen als Verbindung zulassen. Ihr Lauf bleibt immer Hindernis.
    pub treppen: bool,
    pub weitere: Vec<Verbindung>,
}

/// Wegenetz aller Geschosse.
#[derive(Clone, Debug)]
pub(crate) struct Netz {
    pub raeume: Vec<Raum>,
    pub tueren: Vec<Tuer>,
    pub verbindungen: Vec<Verbindung>,
    /// Stellen, die die Suche nicht auswerten kann.
    pub hinweise: Vec<String>,
    gebiete: Vec<Gebiet>,
    sicht: Vec<Sichtnetz>,
    zustaende: usize,
    /// Verbindungen unter der geforderten Breite. Sie bleiben in der Liste,
    /// damit ihre Nummern in jedem Netz gleich sind.
    schmal: BTreeSet<usize>,
}

impl Netz {
    pub fn neu(doc: &Doc, book: &Book, v: &Vorgaben) -> R<Self> {
        let anzahl = book.house.as_ref().map_or(1, |h| h.levels.len());
        let mut n = Self {
            raeume: raeume(doc, book),
            tueren: Vec::new(),
            verbindungen: Vec::new(),
            hinweise: Vec::new(),
            gebiete: Vec::new(),
            sicht: Vec::new(),
            zustaende: 0,
            schmal: BTreeSet::new(),
        };
        for ebene in 0..anzahl {
            n.tueren_lesen(doc, book, ebene);
        }
        if v.treppen {
            n.treppen_lesen(book);
        }
        n.verbindungen.extend(v.weitere.iter().cloned());
        if let Some(b) = v.breite {
            let eng = |x: &Verbindung| x.breite.is_some_and(|x| x < b - TOLERANZ);
            let alle = n.verbindungen.iter().enumerate();
            n.schmal = alle.filter(|(_, x)| eng(x)).map(|(i, _)| i).collect();
        }
        let tuerbreite = v.tuerbreite.or(v.breite);
        let gesucht = match (v.breite, tuerbreite) {
            (Some(a), Some(b)) => Some(a.max(b)),
            (a, b) => a.or(b),
        };
        for ebene in 0..anzahl {
            let mut zellen: Vec<Vieleck> = n
                .raeume
                .iter()
                .filter(|r| r.ebene == ebene)
                .map(|r| r.form.clone())
                .collect();
            for t in n.tueren.iter().filter(|t| t.ebene == ebene) {
                let schmal = match (tuerbreite, t.licht) {
                    (Some(b), Some(l)) => l < b - TOLERANZ,
                    _ => false,
                };
                if !schmal && !v.gesperrt.contains(&t.id) {
                    zellen.push(t.zelle.clone());
                }
            }
            let g = Gebiet::neu(zellen, n.verbaut(doc, book, ebene, v.ohne_einbauten));
            let enden = suche::enden(&n.verbindungen, ebene);
            let oeffnungen: Vec<Vieleck> = n
                .tueren
                .iter()
                .filter(|t| t.ebene == ebene)
                .map(|t| t.zelle.clone())
                .collect();
            let eng = |von: Pt, bis: Pt| {
                let mitte = (von + bis) * 0.5;
                let soll = if oeffnungen.iter().any(|z| z.enthaelt(mitte)) {
                    tuerbreite
                } else {
                    v.breite
                };
                soll.is_some_and(|b| von.dist(bis) < b - TOLERANZ)
            };
            let sicht = Sichtnetz::neu(&g, enden, gesucht, &eng, &mut n.zustaende)
                .map_err(|e| format!("{}: {e}", ebenenname(book, ebene)))?;
            n.gebiete.push(g);
            n.sicht.push(sicht);
        }
        n.anschluesse_pruefen(book);
        Ok(n)
    }

    fn tueren_lesen(&mut self, doc: &Doc, book: &Book, ebene: usize) {
        let Some(plan) = ebenen_doc(doc, book, ebene) else {
            return;
        };
        for t in plan.items.iter().filter(|i| i.kind == Kind::Door) {
            let zelle = durchgang(doc, plan, book, t).and_then(Vieleck::neu);
            let wand = plan
                .items
                .iter()
                .find(|w| w.id == t.host && w.kind == Kind::Wall);
            let (Some(zelle), Some(wand)) = (zelle, wand) else {
                self.hinweise.push(format!(
                    "{}: Tür #{} ohne auswertbare Wand.",
                    ebenenname(book, ebene),
                    t.id
                ));
                continue;
            };
            let Some(u) = gebiet::einheit(t.b - t.a) else {
                continue;
            };
            let quer = Pt::new(-u.y, u.x) * (wand.thick / 2. + NEBEN);
            let m = (t.a + t.b) * 0.5;
            let raum = |p: Pt| {
                self.raeume
                    .iter()
                    .position(|r| r.ebene == ebene && r.form.enthaelt(p))
            };
            let tuer = Tuer {
                id: t.id,
                ebene,
                a: t.a,
                b: t.b,
                zelle,
                licht: book
                    .oeffnungen
                    .zu(t.id)
                    .map(|a| wandform::masse_an(book, t, wand, a).licht[0]),
                raeume: [raum(m + quer), raum(m - quer)],
            };
            if tuer.raeume == [None, None] {
                self.hinweise.push(format!(
                    "{}: Tür #{} grenzt an keinen erkannten Raum.",
                    ebenenname(book, ebene),
                    t.id
                ));
            }
            self.tueren.push(tuer);
        }
    }

    fn treppen_lesen(&mut self, book: &Book) {
        let Some(h) = &book.house else { return };
        for s in &h.stairs {
            let titel = format!("Treppe {}", ebenenname(book, s.lower));
            if s.art.ziel.is_some() || s.lower + 1 >= h.levels.len() {
                self.hinweise.push(format!(
                    "{titel} endet auf einem Teilgeschoss und zählt nicht als Verbindung."
                ));
                continue;
            }
            // Läufe schräg, Podeste waagrecht gemessen.
            let laeufe = s.stufen().iter().filter(|x| !x.podest).count() as f64 * s.going();
            let podest = (s.len() - laeufe).max(0.);
            self.verbindungen.push(Verbindung {
                art: Verbindungsart::Treppe(s.lower),
                titel,
                von: (s.lower, s.start),
                nach: (s.lower + 1, s.end),
                laenge: laeufe.hypot(s.height(h)) + podest,
                breite: Some(s.width),
                linie: s.linie().punkte,
            });
        }
    }

    /// Alles, was am Boden eines Geschosses im Weg steht. Türflügel zählen
    /// nicht, sie lassen sich öffnen.
    fn verbaut(
        &mut self,
        doc: &Doc,
        book: &Book,
        ebene: usize,
        ohne_einbauten: bool,
    ) -> Vec<Vieleck> {
        let mut out: Vec<Vieleck> = hindernisse(doc, book, ebene)
            .iter()
            .filter(|(h, _)| h.art != Hindernisart::Tuer)
            .filter(|(h, _)| !ohne_einbauten || h.art == Hindernisart::Wand)
            .flat_map(|(h, _)| &h.teile)
            .filter_map(|t| Vieleck::neu(t.kontur()))
            .collect();
        if let Some(h) = &book.house {
            if let Some(s) = h.stair(ebene) {
                out.extend(s.stufen().into_iter().filter_map(|x| Vieleck::neu(x.ecken)));
            }
            if let Some(s) = ebene.checked_sub(1).and_then(|u| h.stair(u)) {
                if s.art.ziel.is_none() {
                    let (lo, hi) = s.hole();
                    out.extend(Vieleck::neu(vec![
                        lo,
                        Pt::new(hi.x, lo.y),
                        hi,
                        Pt::new(lo.x, hi.y),
                    ]));
                }
            }
        }
        let offen = book
            .teilebenen
            .bereiche
            .values()
            .filter(|b| b.offen_auf(ebene));
        out.extend(offen.filter_map(|b| Vieleck::neu(b.kontur.clone())));
        for t in book.teilebenen.teile_auf(ebene) {
            self.hinweise.push(format!(
                "{}: {} liegt auf eigener Höhe und wird nicht durchsucht.",
                ebenenname(book, ebene),
                t.titel()
            ));
            out.extend(Vieleck::neu(t.kontur.clone()));
        }
        out
    }

    fn anschluesse_pruefen(&mut self, book: &Book) {
        for v in &self.verbindungen {
            for (ebene, p) in [v.von, v.nach] {
                if !self.gebiete.get(ebene).is_some_and(|g| g.frei(p)) {
                    self.hinweise.push(format!(
                        "{}: Der Anschluss in {} liegt nicht auf freier Bodenfläche.",
                        v.titel,
                        ebenenname(book, ebene)
                    ));
                }
            }
        }
    }

    pub fn tuer(&self, id: u32) -> Option<&Tuer> {
        self.tueren.iter().find(|t| t.id == id)
    }
    pub fn raum(&self, key: &str) -> Option<usize> {
        self.raeume.iter().position(|r| r.key == key)
    }
    /// Türen eines Raums.
    pub fn raumtueren(&self, raum: usize) -> impl Iterator<Item = &Tuer> {
        self.tueren
            .iter()
            .filter(move |t| t.raeume.contains(&Some(raum)))
    }
    /// Ziel in der Mitte einer Türöffnung.
    pub fn ziel_an(&self, nummer: usize, tuer: u32) -> Option<Ziel> {
        self.tuer(tuer).map(|t| Ziel {
            nummer,
            ebene: t.ebene,
            ort: t.mitte(),
        })
    }
    /// Liegt der Punkt auf freier Bodenfläche?
    pub fn frei(&self, ebene: usize, p: Pt) -> bool {
        self.gebiete.get(ebene).is_some_and(|g| g.frei(p))
    }
}

/// Erkannte Räume aller Geschosse.
pub(crate) fn raeume(doc: &Doc, book: &Book) -> Vec<Raum> {
    crate::brandschutz::raeume(doc, book)
        .into_iter()
        .filter_map(|r| {
            Some(Raum {
                ebene: r.ebene,
                key: r.key,
                label: r.label,
                form: Vieleck::neu(r.punkte)?,
                mitte: r.mitte,
                boden: r.flaeche - r.abzug > 1e-6,
            })
        })
        .collect()
}

pub(crate) fn ebenenname(book: &Book, ebene: usize) -> String {
    book.house
        .as_ref()
        .filter(|h| ebene < h.levels.len())
        .map_or_else(|| crate::gebaeude::name(ebene), |h| h.name(ebene))
}
