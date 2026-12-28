//! Stützen, Träger, Treppen, Schächte, Netzpunkte und Leitungen eines Typs:
//! lesen, vergleichen und mischen. Das Schreiben steht bei [`super::schreiben`].
use super::lesen::Blick;
use super::*;
use crate::treppe::form::Seiten;

/// Zeigt ein Träger oder eine Leitung auf vorhandene Teile des Typs?
pub(super) fn bezug_ok(teil: &Teil, teile: &BTreeMap<u32, Teil>) -> bool {
    match teil {
        Teil::Traeger(t) => {
            [t.von, t.bis].into_iter().flatten().all(|nr| matches!(teile.get(&nr), Some(Teil::Stuetze(_))))
        }
        Teil::Leitung(l) => l.a != l.b && [l.a, l.b].iter().all(|nr| matches!(teile.get(nr), Some(Teil::Netzpunkt(_)))),
        _ => true,
    }
}

/// Treppe an einer anderen Stelle. Gespiegelt wechselt das Geländer die Seite.
pub(super) fn treppe_abbilden(s: &Stair, gespiegelt: bool, punkt: impl Fn(Pt) -> Pt) -> Stair {
    let mut n = s.clone();
    (n.start, n.end) = (punkt(s.start), punkt(s.end));
    n.art.knicke = s.art.knicke.iter().map(|p| punkt(*p)).collect();
    if gespiegelt {
        n.art.gelaender.seiten = match s.art.gelaender.seiten {
            Seiten::Links => Seiten::Rechts,
            Seiten::Rechts => Seiten::Links,
            s => s,
        };
    }
    n
}

/// Dieselbe Kontur gegen den Uhrzeigersinn ab der Ecke mit dem kleinsten x
/// und y. Die Türseite des Aufzugs wandert mit. So sind Konturen vergleichbar.
fn kontur_ordnen(a: &mut Schachtangabe) {
    let n = a.kontur.len();
    if n < 3 {
        return;
    }
    let mut seite = a.aufzug.as_ref().map(|x| x.tuerseite);
    let flaeche: f64 = (0..n).map(|i| (a.kontur[i], a.kontur[(i + 1) % n])).map(|(p, q)| p.x * q.y - q.x * p.y).sum();
    if flaeche < 0. {
        a.kontur.reverse();
        seite = seite.map(|i| (2 * n - 2 - i.min(n - 1)) % n);
    }
    let runden = |v: f64| (v / TOL).round();
    let schluessel = |p: &Pt| (runden(p.x), runden(p.y));
    let erste = (0..n).min_by(|i, j| {
        let (p, q) = (schluessel(&a.kontur[*i]), schluessel(&a.kontur[*j]));
        p.0.total_cmp(&q.0).then(p.1.total_cmp(&q.1))
    });
    let k = erste.unwrap_or(0);
    a.kontur.rotate_left(k);
    if let (Some(x), Some(i)) = (&mut a.aufzug, seite) {
        x.tuerseite = (i + n - k) % n;
    }
}
/// Schacht an einer anderen Stelle, die Geschosse um `ebenen` verschoben.
pub(super) fn schacht_abbilden(a: &Schachtangabe, ebenen: isize, punkt: impl Fn(Pt) -> Pt) -> Schachtangabe {
    let ix = |e: usize| e.saturating_add_signed(ebenen);
    let mut n = a.clone();
    (n.von, n.bis) = (ix(a.von), ix(a.bis));
    if let Some(x) = &mut n.aufzug {
        x.halte = x.halte.iter().map(|e| ix(*e)).collect::<BTreeSet<_>>().into_iter().collect();
    }
    n.kontur = a.kontur.iter().map(|p| punkt(*p)).collect();
    // Eine Spiegelung kehrt den Umlauf um, `kontur_ordnen` dreht ihn zurück.
    kontur_ordnen(&mut n);
    n
}

impl Blick<'_> {
    /// Bauteil `ziel` aus Geschoss `ix` in den Koordinaten des Typs. `nummer`
    /// nennt die Teilnummer eines anderen Bauteils im selben Vorkommen.
    pub fn weiteres(self, ix: usize, lage: &Lage, ziel: &Ziel, nummer: impl Fn(&Ziel) -> Option<u32>) -> Option<Teil> {
        let p = |q: Pt| lage.zurueck(q);
        Some(match ziel {
            Ziel::Stuetze(id) => {
                let mut s = self.b.tragwerk.stuetzen.get(id).filter(|s| s.ebene == ix)?.clone();
                (s.id, s.ebene, s.fuss, s.drehung) = (0, 0, p(s.fuss), lage.grad_zurueck(s.drehung));
                Teil::Stuetze(Box::new(s))
            }
            Ziel::Traeger(id) => {
                let mut t = self.b.tragwerk.traeger.get(id).filter(|t| t.ebene == ix)?.clone();
                let stuetze = |id: Option<u32>| id.and_then(|id| nummer(&Ziel::Stuetze(id)));
                (t.von, t.bis) = (stuetze(t.von), stuetze(t.bis));
                (t.id, t.ebene, t.a, t.b) = (0, 0, p(t.a), p(t.b));
                Teil::Traeger(Box::new(t))
            }
            Ziel::Treppe(nr) => {
                let s = self.b.house.as_ref()?.treppe(crate::treppe::Kennung { lower: ix, nr: *nr })?;
                let mut n = treppe_abbilden(s, lage.gespiegelt, p);
                (n.lower, n.nr) = (0, 0);
                Teil::Treppe(Box::new(n))
            }
            Ziel::Schacht(id) => {
                let a = &self.b.erschliessung.schaechte.get(id)?.angabe;
                Teil::Schacht(Box::new(schacht_abbilden(a, -(ix as isize), p)))
            }
            Ziel::Netzpunkt(id) => {
                self.b.network.geschoss(*id).filter(|e| *e == ix)?;
                Teil::Netzpunkt(Box::new(self.b.network.typpunkt(*id, p, |i| nummer(&Ziel::Bauteil(i)))?))
            }
            Ziel::Leitung(id) => {
                let l = self.b.network.strecke(*id)?;
                let (a, b) = (nummer(&Ziel::Netzpunkt(l.a))?, nummer(&Ziel::Netzpunkt(l.b))?);
                Teil::Leitung(Leitung { a, b, ..l })
            }
            _ => return None,
        })
    }
    /// Bauteile dieser Arten im Geschoss. `darin` prüft einen Ort. Träger dürfen
    /// auf den Wänden aufliegen, für ihre Enden gilt `rand`.
    pub fn weitere_im(self, ix: usize, darin: impl Fn(Pt) -> bool, rand: impl Fn(Pt) -> bool) -> Vec<Ziel> {
        let b = self.b;
        let alle = |punkte: &[Pt]| punkte.iter().all(|p| darin(*p));
        let mut out: Vec<Ziel> = Vec::new();
        out.extend(b.tragwerk.stuetzen.values().filter(|s| s.ebene == ix && darin(s.fuss)).map(|s| Ziel::Stuetze(s.id)));
        let traeger = b.tragwerk.traeger.values().filter(|t| t.ebene == ix && rand(t.a) && rand(t.b));
        out.extend(traeger.filter(|t| darin((t.a + t.b) * 0.5)).map(|t| Ziel::Traeger(t.id)));
        if let Some(h) = &b.house {
            // Eine Treppe auf ein Teilgeschoss hängt an diesem und bleibt frei.
            let laeufe = h.laeufe(ix).filter(|s| s.art.ziel.is_none() && alle(&[s.start, s.end]) && alle(&s.art.knicke));
            out.extend(laeufe.map(|s| Ziel::Treppe(s.nr)));
        }
        let schaechte = b.erschliessung.schaechte.values().filter(|s| s.angabe.von == ix && alle(&s.angabe.kontur));
        out.extend(schaechte.map(|s| Ziel::Schacht(s.id)));
        let punkte: BTreeSet<u32> = b.network.punkte_im(ix).filter(|(_, p)| darin(*p)).map(|(id, _)| id).collect();
        out.extend(punkte.iter().map(|id| Ziel::Netzpunkt(*id)));
        let innen = b.network.strecken().filter(|(_, l)| punkte.contains(&l.a) && punkte.contains(&l.b));
        out.extend(innen.map(|(id, _)| Ziel::Leitung(id)));
        out
    }
}

fn weit(a: f64, b: f64) -> bool {
    (a - b).abs() > TOL
}
fn fern(a: &[Pt], b: &[Pt]) -> bool {
    a.len() != b.len() || a.iter().zip(b).any(|(p, q)| p.dist(*q) > TOL)
}
/// Unterschied in Lage, Höhe und Ausführung.
pub(super) fn anders(soll: &Teil, ist: &Teil) -> [bool; 3] {
    match (soll, ist) {
        (Teil::Stuetze(a), Teil::Stuetze(b)) => {
            let d = (a.drehung - b.drehung).rem_euclid(360.);
            [
                a.fuss.dist(b.fuss) > TOL || d.min(360. - d) > TOL,
                a.unten != b.unten || a.oben != b.oben,
                a.querschnitt != b.querschnitt || a.stoff != b.stoff || a.typ != b.typ,
            ]
        }
        (Teil::Traeger(a), Teil::Traeger(b)) => [
            a.a.dist(b.a) > TOL || a.b.dist(b.b) > TOL,
            weit(a.unter_decke, b.unter_decke),
            a.querschnitt != b.querschnitt || a.stoff != b.stoff || a.typ != b.typ,
        ],
        (Teil::Treppe(a), Teil::Treppe(b)) => {
            let art = |s: &Stair| {
                let mut art = s.art.clone();
                art.knicke.clear();
                (s.rises, s.covered, art)
            };
            let lage = a.start.dist(b.start) > TOL || a.end.dist(b.end) > TOL || fern(&a.art.knicke, &b.art.knicke);
            [lage, false, art(a) != art(b) || weit(a.width, b.width) || weit(a.margin, b.margin)]
        }
        (Teil::Schacht(a), Teil::Schacht(b)) => {
            let ohne = |s: &Schachtangabe| Schachtangabe { kontur: Vec::new(), von: 0, bis: 0, ..s.clone() };
            [fern(&a.kontur, &b.kontur), a.von != b.von || a.bis != b.bis, ohne(a) != ohne(b)]
        }
        (Teil::Netzpunkt(a), Teil::Netzpunkt(b)) => {
            let (lage, art) = a.anders(b);
            [lage, false, art]
        }
        (Teil::Leitung(a), Teil::Leitung(b)) => [(a.a, a.b) != (b.a, b.b), false, a.mass != b.mass],
        _ => [false; 3],
    }
}
/// Übernimmt Lage, Höhe oder Ausführung aus dem Stand des Vorkommens.
pub(super) fn mischen(n: &mut Teil, i: &Teil, [lage, hoehe, art]: [bool; 3]) {
    match (n, i) {
        (Teil::Stuetze(n), Teil::Stuetze(i)) => {
            if lage {
                (n.fuss, n.drehung) = (i.fuss, i.drehung);
            }
            if hoehe {
                (n.unten, n.oben) = (i.unten, i.oben);
            }
            if art {
                (n.querschnitt, n.stoff, n.typ) = (i.querschnitt.clone(), i.stoff.clone(), i.typ.clone());
            }
        }
        (Teil::Traeger(n), Teil::Traeger(i)) => {
            if lage {
                (n.a, n.b, n.von, n.bis) = (i.a, i.b, i.von, i.bis);
            }
            if hoehe {
                n.unter_decke = i.unter_decke;
            }
            if art {
                (n.querschnitt, n.stoff, n.typ) = (i.querschnitt.clone(), i.stoff.clone(), i.typ.clone());
            }
        }
        (Teil::Treppe(n), Teil::Treppe(i)) => {
            let ort = if lage { i.clone() } else { n.clone() };
            if art {
                *n = i.clone();
            }
            (n.start, n.end, n.art.knicke) = (ort.start, ort.end, ort.art.knicke);
        }
        (Teil::Schacht(n), Teil::Schacht(i)) => {
            let ort = if lage { i.kontur.clone() } else { n.kontur.clone() };
            let (von, bis) = if hoehe { (i.von, i.bis) } else { (n.von, n.bis) };
            if art {
                *n = i.clone();
            }
            (n.kontur, n.von, n.bis) = (ort, von, bis);
        }
        (Teil::Netzpunkt(n), Teil::Netzpunkt(i)) => n.mischen(i, lage, art),
        (Teil::Leitung(n), Teil::Leitung(i)) => {
            if lage {
                (n.a, n.b) = (i.a, i.b);
            }
            if art {
                n.mass = i.mass;
            }
        }
        _ => {}
    }
}
/// Ort eines Teils für Markierung und Vorschau, in den Koordinaten des Typs.
pub(super) fn ort(teil: &Teil) -> Option<Pt> {
    match teil {
        Teil::Stuetze(s) => Some(s.fuss),
        Teil::Traeger(t) => Some((t.a + t.b) * 0.5),
        Teil::Treppe(s) => Some((s.start + s.end) * 0.5),
        Teil::Schacht(a) => {
            let summe = a.kontur.iter().fold(Pt::default(), |s, p| s + *p);
            Some(summe * (1. / a.kontur.len().max(1) as f64))
        }
        Teil::Netzpunkt(n) => Some(n.ort()),
        _ => None,
    }
}

impl Typ {
    /// Punkte an Leuchten und Luftauslässen folgen diesen.
    pub(super) fn anker_nachziehen(&mut self) {
        let orte: BTreeMap<u32, Pt> = self.teile.iter().filter_map(|(nr, t)| Some((*nr, t.item()?.a))).collect();
        for t in self.teile.values_mut() {
            if let Teil::Netzpunkt(n) = t {
                if let Some(p) = n.anker().and_then(|nr| orte.get(&nr)) {
                    **n = n.as_ref().clone().an(*p);
                }
            }
        }
    }
    /// Punkte auf der Oberfläche einer Wand bleiben an ihr, wenn sie im Typ
    /// wandert oder dicker wird. `waehlen` nennt die Teile, für die das gilt.
    pub(super) fn wandpunkte_nachziehen(&mut self, alt: &Item, neu: &Item, waehlen: impl Fn(u32) -> bool) {
        let (u, l) = (richtung(alt), alt.a.dist(alt.b));
        let (v, m) = (richtung(neu), neu.a.dist(neu.b));
        for (nr, t) in &mut self.teile {
            let Teil::Netzpunkt(n) = t else { continue };
            if !waehlen(*nr) {
                continue;
            }
            let d = n.ort() - alt.a;
            let (s, quer) = (skalar(d, u), skalar(d, Pt::new(-u.y, u.x)));
            let sitzt = n.wand() && (quer.abs() - alt.thick * 0.5).abs() <= 1e-3 && (-TOL..=l + TOL).contains(&s);
            if sitzt {
                let s = skalar(auf_neuer_wand(alt, neu, n.ort()) - neu.a, v).clamp(0., m);
                let p = neu.a + v * s + Pt::new(-v.y, v.x) * (quer.signum() * neu.thick * 0.5);
                **n = n.as_ref().clone().an(p);
            }
        }
    }
}
/// Ort auf der neuen Wand. Gleich lang bleibt die Station, bei gleicher
/// Richtung bleibt der Punkt längs der Wand stehen, sonst gilt das Verhältnis.
pub(super) fn auf_neuer_wand(alt: &Item, neu: &Item, p: Pt) -> Pt {
    let (l, m) = (alt.a.dist(alt.b).max(1e-12), neu.a.dist(neu.b));
    let s = skalar(p - alt.a, richtung(alt));
    if (l - m).abs() <= TOL {
        neu.a + richtung(neu) * s
    } else if skalar(richtung(alt), richtung(neu)) > 1. - 1e-9 {
        p
    } else {
        neu.a + richtung(neu) * (s / l * m)
    }
}
