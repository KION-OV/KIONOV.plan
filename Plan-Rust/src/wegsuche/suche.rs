//! Kürzeste Wege im Netz aller Geschosse.
//!
//! Auf der freien Fläche knickt ein kürzester Weg nur an Ecken ab, die in den
//! Raum ragen. Das Netz verbindet deshalb alle Ecken, die einander sehen,
//! dazu Antritt und Austritt der Treppen und weiterer Verbindungen. Ist eine
//! Breite gefordert, wird jeder engere Spalt zur Sperre. Eine Ecke an einer
//! Sperre zerfällt in Sektoren, damit kein Weg um sie herum durch den Spalt
//! schlüpft.
use super::gebiet::{
    aufeinander, dot, einheit, kreuz, richtungswinkel, schnittstation, sektor, Gebiet, EPS,
};
use super::{Engstelle, Netz, Verbindung, Weg, Wegpunkt};
use crate::kern::Pt;
use std::cmp::Ordering;
use std::collections::{BTreeSet, BinaryHeap};

/// Mehr Punkte je Geschoss werden nicht mehr verbunden.
pub(super) const MAX_PUNKTE: usize = 1500;

/// Breite, bis zu der eine Stelle noch als gleich breit gilt, in m.
pub(crate) const TOLERANZ: f64 = 1e-6;

#[derive(Clone, Copy, Debug)]
struct Kante {
    nach: usize,
    laenge: f64,
    sektor_von: usize,
    sektor_nach: usize,
}

/// Punkt des Sichtnetzes. `ende` ist der Anschluss einer Verbindung.
#[derive(Clone, Debug)]
struct Knoten {
    ort: Pt,
    trennung: Vec<f64>,
    ende: Option<(usize, bool)>,
    /// Erster Zustand dieses Knotens in der gemeinsamen Zählung.
    erster: usize,
    kanten: Vec<Kante>,
}
impl Knoten {
    fn zustaende(&self) -> usize {
        if self.ende.is_some() {
            // Angekommen über die Fläche, angekommen über die Verbindung.
            2
        } else {
            self.trennung.len().max(1)
        }
    }
}

/// Sichtnetz eines Geschosses.
#[derive(Clone, Debug, Default)]
pub(super) struct Sichtnetz {
    knoten: Vec<Knoten>,
    /// Spalte unter der geforderten Breite.
    sperren: Vec<(Pt, Pt)>,
}

impl Sichtnetz {
    pub fn neu(
        g: &Gebiet,
        enden: Vec<(Pt, usize, bool)>,
        breite: Option<f64>,
        eng: &dyn Fn(Pt, Pt) -> bool,
        zustaende: &mut usize,
    ) -> Result<Self, String> {
        let spalte =
            breite.map_or_else(Vec::new, |b| g.spalte(b - TOLERANZ, |s| eng(s.von, s.bis)));
        let sperren: Vec<(Pt, Pt)> = spalte.iter().map(|s| (s.von, s.bis)).collect();
        let mut knoten = Vec::new();
        for e in g.ecken.iter().filter(|e| e.knick) {
            let mut trennung: Vec<f64> = Vec::new();
            for (von, bis) in &sperren {
                for (p, q) in [(von, bis), (bis, von)] {
                    if p.dist(e.ort) <= 1e-6 {
                        trennung.push(richtungswinkel(*q - *p));
                    }
                }
            }
            if !trennung.is_empty() {
                trennung.extend(&e.verbaut);
                trennung.sort_by(f64::total_cmp);
                trennung.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
            }
            knoten.push(Knoten {
                ort: e.ort,
                trennung,
                ende: None,
                erster: 0,
                kanten: Vec::new(),
            });
        }
        for (ort, verbindung, unten) in enden {
            knoten.push(Knoten {
                ort,
                trennung: Vec::new(),
                ende: Some((verbindung, unten)),
                erster: 0,
                kanten: Vec::new(),
            });
        }
        if knoten.len() > MAX_PUNKTE {
            return Err(format!(
                "Das Geschoss hat {} Eckpunkte. Die Wegsuche verbindet höchstens {MAX_PUNKTE}.",
                knoten.len()
            ));
        }
        for k in &mut knoten {
            k.erster = *zustaende;
            *zustaende += k.zustaende();
        }
        let mut netz = Self { knoten, sperren };
        netz.verbinden(g);
        Ok(netz)
    }

    fn verbinden(&mut self, g: &Gebiet) {
        for i in 0..self.knoten.len() {
            for j in i + 1..self.knoten.len() {
                let (a, b) = (&self.knoten[i], &self.knoten[j]);
                if !streift(g, a, b.ort) || !streift(g, b, a.ort) {
                    continue;
                }
                if !self.offen(g, a.ort, b.ort) {
                    continue;
                }
                let laenge = a.ort.dist(b.ort);
                let (si, sj) = (
                    sektor(&a.trennung, b.ort - a.ort),
                    sektor(&b.trennung, a.ort - b.ort),
                );
                for (von, nach, sektor_von, sektor_nach) in [(i, j, si, sj), (j, i, sj, si)] {
                    self.knoten[von].kanten.push(Kante {
                        nach,
                        laenge,
                        sektor_von,
                        sektor_nach,
                    });
                }
            }
        }
    }

    /// Frei und ohne Sperre. Sperren an den Endpunkten regeln die Sektoren.
    fn offen(&self, g: &Gebiet, a: Pt, b: Pt) -> bool {
        let l = a.dist(b);
        self.sperren.iter().all(|&(p, q)| {
            let quer = schnittstation(a, b, p, q).is_some_and(|x| x > EPS && x < l - EPS);
            !quer && !aufeinander(a, b, p, q)
        }) && g.sichtbar(a, b)
    }
}

/// Kann ein kürzester Weg von `k` nach `p` an `k` abknicken? Dann läuft die
/// Verlängerung hinter der Ecke frei weiter. Alle anderen Kanten kommen in
/// keinem kürzesten Weg vor.
fn streift(g: &Gebiet, k: &Knoten, p: Pt) -> bool {
    if k.ende.is_some() || !k.trennung.is_empty() {
        return true;
    }
    match einheit(k.ort - p) {
        Some(u) => g.frei(k.ort + u * 1e-5),
        None => true,
    }
}

/// Ziel einer Suche. `nummer` nennt den Ausgang.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Ziel {
    pub nummer: usize,
    pub ebene: usize,
    pub ort: Pt,
}

/// Was ein Weg nicht benutzen darf.
#[derive(Clone, Debug, Default)]
pub(crate) struct Ohne {
    pub tueren: BTreeSet<u32>,
    pub verbindungen: BTreeSet<usize>,
}

/// Entfernung aller Netzpunkte zum nächsten Ziel.
#[derive(Clone, Debug)]
pub(crate) struct Feld {
    ziele: Vec<Ziel>,
    /// Türen, die dieser Weg nicht benutzen darf.
    verboten: Vec<(usize, Pt, Pt)>,
    dist: Vec<f64>,
    /// Nächster Zustand in Richtung Ziel. `None` führt direkt ins Ziel.
    weiter: Vec<Option<usize>>,
    ziel: Vec<usize>,
}

struct Halde(f64, usize);
impl PartialEq for Halde {
    fn eq(&self, o: &Self) -> bool {
        self.cmp(o) == Ordering::Equal
    }
}
impl Eq for Halde {}
impl PartialOrd for Halde {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}
impl Ord for Halde {
    // Umgekehrt, damit der kleinste Abstand oben liegt. Bei Gleichstand
    // entscheidet die Nummer, damit jede Wiederholung denselben Weg liefert.
    fn cmp(&self, o: &Self) -> Ordering {
        o.0.total_cmp(&self.0).then(o.1.cmp(&self.1))
    }
}

impl Netz {
    fn zustand(&self, z: usize) -> (usize, usize, usize) {
        let e = self
            .sicht
            .iter()
            .rposition(|s| s.knoten.first().is_some_and(|k| k.erster <= z))
            .unwrap_or(0);
        let k = self.sicht[e].knoten.partition_point(|k| k.erster <= z) - 1;
        (e, k, z - self.sicht[e].knoten[k].erster)
    }
    fn quert(verboten: &[(usize, Pt, Pt)], ebene: usize, a: Pt, b: Pt) -> bool {
        verboten
            .iter()
            .any(|(e, p, q)| *e == ebene && schnittstation(a, b, *p, *q).is_some())
    }

    /// Entfernungen zu den Zielen, ohne die ausgeschlossenen Übergänge.
    pub fn feld(&self, ziele: &[Ziel], ohne: &Ohne) -> Feld {
        let n = self.zustaende;
        let verboten: Vec<(usize, Pt, Pt)> = self
            .tueren
            .iter()
            .filter(|t| ohne.tueren.contains(&t.id))
            .map(|t| (t.ebene, t.a, t.b))
            .collect();
        let mut f = Feld {
            ziele: ziele.to_vec(),
            verboten,
            dist: vec![f64::INFINITY; n],
            weiter: vec![None; n],
            ziel: vec![0; n],
        };
        let mut halde = BinaryHeap::new();
        for (i, t) in ziele.iter().enumerate() {
            let (Some(sicht), Some(g)) = (self.sicht.get(t.ebene), self.gebiete.get(t.ebene))
            else {
                continue;
            };
            for k in &sicht.knoten {
                let d = k.ort.dist(t.ort);
                let z = k.erster
                    + if k.ende.is_some() {
                        0
                    } else {
                        sektor(&k.trennung, t.ort - k.ort)
                    };
                if d < f.dist[z]
                    && !Self::quert(&f.verboten, t.ebene, k.ort, t.ort)
                    && sicht.offen(g, k.ort, t.ort)
                {
                    f.dist[z] = d;
                    f.weiter[z] = None;
                    f.ziel[z] = i;
                    halde.push(Halde(d, z));
                }
            }
        }
        while let Some(Halde(d, z)) = halde.pop() {
            if d > f.dist[z] {
                continue;
            }
            let (e, k, s) = self.zustand(z);
            let knoten = &self.sicht[e].knoten[k];
            let mut nachbarn: Vec<(usize, f64)> = Vec::new();
            match knoten.ende {
                // Über die Fläche angekommen: nur die Verbindung führt weiter.
                Some((v, unten)) if s == 0 => {
                    let zu = ohne.verbindungen.contains(&v) || self.schmal.contains(&v);
                    if let Some(z) = self.gegenueber(v, unten).filter(|_| !zu) {
                        nachbarn.push((z + 1, self.verbindungen[v].laenge));
                    }
                }
                ende => {
                    for x in &knoten.kanten {
                        let ziel = &self.sicht[e].knoten[x.nach];
                        if ende.is_none() && x.sektor_von != s
                            || Self::quert(&f.verboten, e, knoten.ort, ziel.ort)
                        {
                            continue;
                        }
                        let s = if ziel.ende.is_some() {
                            0
                        } else {
                            x.sektor_nach
                        };
                        nachbarn.push((ziel.erster + s, x.laenge));
                    }
                    // Liegen zwei Anschlüsse aufeinander, geht es dort weiter.
                    if ende.is_some() {
                        for y in &self.sicht[e].knoten {
                            if y.ende.is_some()
                                && y.erster != knoten.erster
                                && y.ort.dist(knoten.ort) <= EPS
                            {
                                nachbarn.push((y.erster, 0.));
                            }
                        }
                    }
                }
            }
            for (y, l) in nachbarn {
                if d + l < f.dist[y] {
                    f.dist[y] = d + l;
                    f.weiter[y] = Some(z);
                    f.ziel[y] = f.ziel[z];
                    halde.push(Halde(d + l, y));
                }
            }
        }
        f
    }

    /// Erster Zustand am anderen Ende einer Verbindung.
    fn gegenueber(&self, v: usize, unten: bool) -> Option<usize> {
        let verb = &self.verbindungen[v];
        let ebene = if unten { verb.nach.0 } else { verb.von.0 };
        self.sicht
            .get(ebene)?
            .knoten
            .iter()
            .find(|k| k.ende == Some((v, !unten)))
            .map(|k| k.erster)
    }

    /// Bester Anschluss eines Punkts: Länge, Zustand und Nummer des Ziels.
    fn anschluss(&self, f: &Feld, ebene: usize, p: Pt) -> Option<(f64, Option<usize>, usize)> {
        let (sicht, g) = (self.sicht.get(ebene)?, self.gebiete.get(ebene)?);
        let mut kandidaten: Vec<(f64, Option<usize>, usize, Pt)> = f
            .ziele
            .iter()
            .enumerate()
            .filter(|(_, t)| t.ebene == ebene)
            .map(|(i, t)| (p.dist(t.ort), None, i, t.ort))
            .collect();
        for k in &sicht.knoten {
            let z = k.erster
                + if k.ende.is_some() {
                    1
                } else {
                    sektor(&k.trennung, p - k.ort)
                };
            if f.dist[z].is_finite() {
                kandidaten.push((p.dist(k.ort) + f.dist[z], Some(z), f.ziel[z], k.ort));
            }
        }
        kandidaten.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        kandidaten
            .into_iter()
            .find(|(_, _, _, q)| !Self::quert(&f.verboten, ebene, p, *q) && sicht.offen(g, p, *q))
            .map(|(l, z, i, _)| (l, z, i))
    }

    /// Weglänge von einem Punkt zum nächsten Ziel.
    pub fn laenge(&self, f: &Feld, ebene: usize, p: Pt) -> Option<f64> {
        self.anschluss(f, ebene, p).map(|a| a.0)
    }

    /// Kürzester Weg als Linienzug vom Punkt zum Ziel.
    pub fn weg(&self, f: &Feld, ebene: usize, p: Pt) -> Option<Weg> {
        let (laenge, mut z, i) = self.anschluss(f, ebene, p)?;
        let ziel = f.ziele[i];
        let mut punkte = vec![Wegpunkt {
            ebene,
            ort: p,
            verbindung: None,
        }];
        while let Some(y) = z {
            let (e, k, s) = self.zustand(y);
            let ort = self.sicht[e].knoten[k].ort;
            // Den ersten Zustand eines Anschlusses erreicht ein Weg nur über
            // die Verbindung selbst.
            let verbindung = match self.sicht[e].knoten[k].ende {
                Some((v, _)) if s == 0 => Some(v),
                _ => None,
            };
            punkte.push(Wegpunkt {
                ebene: e,
                ort,
                verbindung,
            });
            z = f.weiter[y];
        }
        punkte.push(Wegpunkt {
            ebene: ziel.ebene,
            ort: ziel.ort,
            verbindung: None,
        });
        punkte.dedup_by(|b, a| {
            a.ebene == b.ebene && b.verbindung.is_none() && a.ort.dist(b.ort) <= EPS
        });
        let mut weg = Weg {
            ziel: ziel.nummer,
            laenge,
            tueren: Vec::new(),
            engste: None,
            punkte,
        };
        weg.tueren = self.tueren_auf(&weg);
        weg.engste = self
            .engstellen(&weg, f64::INFINITY)
            .into_iter()
            .min_by(|a, b| a.breite.total_cmp(&b.breite));
        Some(weg)
    }

    fn tueren_auf(&self, w: &Weg) -> Vec<u32> {
        let mut out = Vec::new();
        for (_, a, b) in w.strecken() {
            let mut hier: Vec<(f64, u32)> = self
                .tueren
                .iter()
                .filter(|t| t.ebene == a.ebene)
                .filter_map(|t| schnittstation(a.ort, b.ort, t.a, t.b).map(|x| (x, t.id)))
                .collect();
            hier.sort_by(|x, y| x.0.total_cmp(&y.0).then(x.1.cmp(&y.1)));
            for (_, id) in hier {
                if !out.contains(&id) {
                    out.push(id);
                }
            }
        }
        out
    }

    /// Alle Stellen des Wegs, die schmaler als `grenze` sind, in Laufrichtung.
    pub fn engstellen(&self, w: &Weg, grenze: f64) -> Vec<Engstelle> {
        let mut out: Vec<(usize, f64, Engstelle)> = Vec::new();
        for (e, g) in self.gebiete.iter().enumerate() {
            let strecken: Vec<(usize, Pt, Pt)> = w
                .strecken()
                .filter(|(_, a, _)| a.ebene == e)
                .map(|(i, a, b)| (i, a.ort, b.ort))
                .collect();
            if strecken.is_empty() {
                continue;
            }
            let treffer = |von: Pt, bis: Pt, ecke: Option<usize>| -> Option<(usize, f64)> {
                strecken.iter().enumerate().find_map(|(n, &(i, a, b))| {
                    let x = schnittstation(a, b, von, bis)?;
                    let l = a.dist(b);
                    // Am Anfang und am Ende steht die Person schon in der Stelle.
                    let am_anfang = x <= EPS;
                    let am_ende = x >= l - EPS;
                    let davor = (n > 0 && strecken[n - 1].0 + 1 == i).then(|| strecken[n - 1].1);
                    let danach = strecken.get(n + 1).filter(|s| s.0 == i + 1).map(|s| s.2);
                    if am_anfang && davor.is_none() || am_ende && danach.is_none() {
                        return None;
                    }
                    let ort = a + (b - a) * (x / l);
                    let rueck = if am_anfang { davor? } else { a };
                    let vor = if am_ende { danach? } else { b };
                    self.dazwischen(g, ecke, von, bis, ort, rueck, vor)
                        .then_some((i, x))
                })
            };
            for s in g.spalte(grenze, |s| treffer(s.von, s.bis, Some(s.ecke)).is_some()) {
                if let Some((i, x)) = treffer(s.von, s.bis, Some(s.ecke)) {
                    out.push((i, x, self.stelle(e, s.von, s.bis)));
                }
            }
            for &(i, a, b) in &strecken {
                for (von, bis) in g.streifen(a, b) {
                    if von.dist(bis) < grenze {
                        let x = schnittstation(a, b, von, bis).unwrap_or(0.);
                        out.push((i, x, self.stelle(e, von, bis)));
                    }
                }
            }
            // Türblätter und Rahmen verengen die Öffnung in der Wand.
            for t in self.tueren.iter().filter(|t| t.ebene == e) {
                let Some(licht) = t.licht.filter(|l| *l < grenze) else {
                    continue;
                };
                for &(i, a, b) in &strecken {
                    if let Some(x) = schnittstation(a, b, t.a, t.b) {
                        let mut stelle = self.stelle(e, t.a, t.b);
                        stelle.breite = licht;
                        stelle.roh = false;
                        out.push((i, x, stelle));
                    }
                }
            }
        }
        for (i, a, b) in w.abschnitte() {
            let Some(v) = b.verbindung.map(|v| &self.verbindungen[v]) else {
                continue;
            };
            if let Some(breite) = v.breite.filter(|x| *x < grenze) {
                out.push((
                    i,
                    0.,
                    Engstelle {
                        ebene: a.ebene,
                        von: a.ort,
                        bis: b.ort,
                        breite,
                        name: v.titel.clone(),
                        tuer: None,
                        roh: false,
                    },
                ));
            }
        }
        // Ist die lichte Breite einer Tür bekannt, zählt ihr Rohbaumaß nicht.
        out.retain(|(_, _, s)| {
            !s.roh
                || s.tuer
                    .and_then(|t| self.tuer(t))
                    .is_none_or(|t| t.licht.is_none())
        });
        out.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
        out.into_iter().map(|x| x.2).collect()
    }

    /// Läuft der Weg wirklich zwischen beiden Rändern hindurch? Berührt er
    /// die Ecke, muss der Spalt auf der anderen Wegseite liegen als die Wand.
    #[allow(clippy::too_many_arguments)]
    fn dazwischen(
        &self,
        g: &Gebiet,
        ecke: Option<usize>,
        von: Pt,
        bis: Pt,
        ort: Pt,
        rueck: Pt,
        vor: Pt,
    ) -> bool {
        let (Some(u1), Some(u2)) = (einheit(rueck - ort), einheit(vor - ort)) else {
            return false;
        };
        let mut grenzen = vec![richtungswinkel(u1), richtungswinkel(u2)];
        grenzen.sort_by(f64::total_cmp);
        let seite = |v: Pt| sektor(&grenzen, v);
        if ort.dist(von) <= EPS {
            let spalt = seite(bis - von);
            return ecke.is_some_and(|e| {
                g.ecken[e]
                    .verbaut
                    .iter()
                    .any(|w| seite(Pt::new(w.cos(), w.sin())) != spalt)
            });
        }
        if ort.dist(bis) <= EPS {
            // Hinter dem Fußpunkt liegt die Wand in Verlängerung des Spalts.
            return seite(von - bis) != seite(bis - von);
        }
        // Mitten im Spalt: Der Weg muss ihn queren und nicht nur berühren.
        let d = bis - von;
        (kreuz(d, u1) > 0.) != (kreuz(d, u2) > 0.) || dot(u1, u2) < -1. + 1e-9
    }

    fn stelle(&self, ebene: usize, von: Pt, bis: Pt) -> Engstelle {
        let mitte = (von + bis) * 0.5;
        let tuer = self
            .tueren
            .iter()
            .find(|t| t.ebene == ebene && t.zelle.enthaelt(mitte));
        let name = tuer.map_or_else(
            || {
                self.raeume
                    .iter()
                    .find(|r| r.ebene == ebene && r.form.enthaelt(mitte))
                    .map_or_else(|| "Durchgang".to_string(), |r| r.label.clone())
            },
            |t| format!("Tür #{}", t.id),
        );
        Engstelle {
            ebene,
            von,
            bis,
            breite: von.dist(bis),
            name,
            tuer: tuer.map(|t| t.id),
            roh: tuer.is_some(),
        }
    }
}

/// Anschlüsse aller Verbindungen eines Geschosses.
pub(super) fn enden(verbindungen: &[Verbindung], ebene: usize) -> Vec<(Pt, usize, bool)> {
    let mut out = Vec::new();
    for (i, v) in verbindungen.iter().enumerate() {
        if v.von.0 == ebene {
            out.push((v.von.1, i, true));
        }
        if v.nach.0 == ebene {
            out.push((v.nach.1, i, false));
        }
    }
    out
}
