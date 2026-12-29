//! Freie Boden- und Deckenplatten mit optionalem rechteckigem Ausschnitt.
//! Der Schluss von der letzten zur ersten Ecke ist implizit. Maße in Metern.
use crate::kern::{Doc, Kind, Pt};
use std::collections::{BTreeSet, HashMap, HashSet};

pub(crate) mod balken; // BIM-04
pub(crate) mod boden;
pub(crate) mod decke;

pub(crate) const EPS: f64 = 1e-8;
const JOIN: f64 = 1e-6;
const LIMIT: usize = 256;

fn dot(a: Pt, b: Pt) -> f64 {
    a.x * b.x + a.y * b.y
}
fn cross(a: Pt, b: Pt) -> f64 {
    a.x * b.y - a.y * b.x
}
fn turn(a: Pt, b: Pt, c: Pt) -> f64 {
    cross(b - a, c - a)
}
fn finite(a: Pt) -> bool {
    a.x.is_finite() && a.y.is_finite()
}
fn edges(p: &[Pt]) -> impl Iterator<Item = (Pt, Pt)> + '_ {
    p.iter().copied().zip(p.iter().copied().cycle().skip(1))
}

// Ein lokaler Ursprung reduziert Auslöschung bei großen Projektkoordinaten.
fn signed(p: &[Pt]) -> f64 {
    if p.len() < 3 {
        return 0.;
    }
    let o = p[0];
    let mut sum = 0.;
    let mut error = 0.;
    for (a, b) in edges(p) {
        let term = turn(o, a, b) - error;
        let next = sum + term;
        error = (next - sum) - term;
        sum = next;
    }
    0.5 * sum
}

pub fn flaeche(poly: &[Pt]) -> f64 {
    signed(poly).abs()
}

fn on_edge(p: Pt, a: Pt, b: Pt, tol: f64) -> bool {
    p.x >= a.x.min(b.x) - tol
        && p.x <= a.x.max(b.x) + tol
        && p.y >= a.y.min(b.y) - tol
        && p.y <= a.y.max(b.y) + tol
        && turn(a, b, p).abs() <= tol * a.dist(b)
}

fn apart(a: Pt, b: Pt, c: Pt, d: Pt, tol: f64) -> bool {
    a.x.max(b.x) + tol < c.x.min(d.x)
        || c.x.max(d.x) + tol < a.x.min(b.x)
        || a.y.max(b.y) + tol < c.y.min(d.y)
        || c.y.max(d.y) + tol < a.y.min(b.y)
}

fn intersects(a: Pt, b: Pt, c: Pt, d: Pt) -> bool {
    if apart(a, b, c, d, EPS) {
        return false;
    }
    (turn(a, b, c) * turn(a, b, d) < 0. && turn(c, d, a) * turn(c, d, b) < 0.)
        || on_edge(a, c, d, EPS)
        || on_edge(b, c, d, EPS)
        || on_edge(c, a, b, EPS)
        || on_edge(d, a, b, EPS)
}

pub fn pruefe(poly: &[Pt]) -> Result<(), String> {
    let n = poly.len();
    if !(3..=LIMIT).contains(&n) {
        return Err("Für eine Platte werden 3 bis 256 Eckpunkte benötigt.".into());
    }
    if !poly.iter().copied().all(finite) {
        return Err("Alle Eckpunkte brauchen endliche Koordinaten.".into());
    }
    if poly[0].dist(poly[n - 1]) <= EPS {
        return Err(
            "Den Anfangspunkt am Ende weglassen. Die Kontur schließt sich automatisch.".into(),
        );
    }
    for (i, (a, b)) in edges(poly).enumerate() {
        if a.dist(b) <= EPS {
            return Err(format!("Kante {} hat keine Länge.", i + 1));
        }
        let c = poly[(i + 2) % n];
        if on_edge(c, a, b, EPS) || on_edge(a, b, c, EPS) {
            return Err(format!(
                "Die Kontur läuft an Ecke {} auf derselben Kante zurück.",
                (i + 1) % n + 1
            ));
        }
        for (j, (u, v)) in edges(poly).enumerate().skip(i + 2) {
            if i == 0 && j == n - 1 {
                continue;
            }
            if intersects(a, b, u, v) {
                return Err(format!(
                    "Kanten {} und {} schneiden oder berühren sich.",
                    i + 1,
                    j + 1
                ));
            }
        }
    }
    let area = flaeche(poly);
    if !area.is_finite() || area <= EPS * EPS {
        return Err("Die Kontur hat keine berechenbare Fläche.".into());
    }
    Ok(())
}

/// Eine Schnittlinie kann eine konkave Platte mehrfach treffen. Vollständige
/// Randstrecken zählen mit, isolierte Berührpunkte liefern keine Schnittlänge.
pub fn strecken(poly: &[Pt], a: Pt, b: Pt) -> Vec<(f64, f64)> {
    let len = a.dist(b);
    if !len.is_finite() || len <= EPS || pruefe(poly).is_err() {
        return Vec::new();
    }
    let dir = (b - a) * len.recip();
    let project = |p: Pt| {
        let rel = p - a;
        let h = cross(dir, rel);
        Pt::new(dot(dir, rel), if h.abs() <= EPS { 0. } else { h })
    };
    let mut hits = Vec::new();
    let mut spans = Vec::new();
    for (p, q) in edges(poly) {
        let (u, v) = (project(p), project(q));
        if u.y == 0. && v.y == 0. {
            spans.push((u.x.min(v.x), u.x.max(v.x)));
        } else if (u.y > 0.) != (v.y > 0.) {
            hits.push(u.x + (v.x - u.x) * (-u.y / (v.y - u.y)));
        }
    }
    // Erst auf der ganzen Geraden paaren. A oder B können im Inneren liegen.
    hits.sort_unstable_by(f64::total_cmp);
    spans.extend(hits.chunks_exact(2).map(|p| (p[0], p[1])));
    spans.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
    let mut out: Vec<(f64, f64)> = Vec::new();
    for (l, r) in spans {
        let (l, r) = (l.max(0.), r.min(len));
        if r - l <= EPS {
            continue;
        }
        if let Some(last) = out.last_mut() {
            if l <= last.1 + EPS {
                last.1 = last.1.max(r);
                continue;
            }
        }
        out.push((l, r));
    }
    out
}

/// Ein Ohr ist nur dann zulässig, wenn auch auf seiner Diagonalen kein weiterer
/// Eckpunkt liegt. Die Dreiecke haben positiven Umlaufsinn im Bildschirmplan.
pub fn dreiecke(poly: &[Pt]) -> Vec<[Pt; 3]> {
    if pruefe(poly).is_err() {
        return Vec::new();
    }
    let mut ring = poly.to_vec();
    if signed(poly) < 0. {
        ring.reverse();
    }
    let mut tris = Vec::with_capacity(ring.len() - 2);
    while ring.len() > 3 {
        let n = ring.len();
        let mut ear = None;
        for i in 0..n {
            let j = (i + n - 1) % n;
            let k = (i + 1) % n;
            let (a, b, c) = (ring[j], ring[i], ring[k]);
            if turn(a, b, c) <= EPS * EPS {
                continue;
            }
            let blocked = ring.iter().enumerate().any(|(t, &p)| {
                t != i
                    && t != j
                    && t != k
                    && turn(a, b, p) >= -EPS * EPS
                    && turn(b, c, p) >= -EPS * EPS
                    && turn(c, a, p) >= -EPS * EPS
            });
            if !blocked {
                ear = Some((i, [a, b, c]));
                break;
            }
        }
        let Some((i, tri)) = ear else {
            return Vec::new();
        };
        tris.push(tri);
        ring.remove(i);
    }
    if turn(ring[0], ring[1], ring[2]) <= EPS * EPS {
        return Vec::new();
    }
    tris.push([ring[0], ring[1], ring[2]]);
    let area = flaeche(poly);
    let check = tris.iter().map(|t| signed(t)).sum::<f64>();
    if (check - area).abs() > 1e-8 * area.max(1.) {
        return Vec::new();
    }
    tris
}

fn rechteck(lo: Pt, hi: Pt) -> [Pt; 4] {
    [lo, Pt::new(hi.x, lo.y), hi, Pt::new(lo.x, hi.y)]
}

/// lo und hi sind die komponentenweisen Minimal- und Maximalwerte.
/// Die gesamte Öffnung muss Abstand zur äußeren Plattenkante haben.
pub fn loch_ok(ring: &[Pt], lo: Pt, hi: Pt) -> Result<(), String> {
    pruefe(ring)?;
    if !finite(lo) || !finite(hi) || hi.x - lo.x <= EPS || hi.y - lo.y <= EPS {
        return Err(
            "Der Ausschnitt braucht eine positive Breite und Tiefe sowie endliche Koordinaten."
                .into(),
        );
    }
    let hole = rechteck(lo, hi);
    // Auch bei vier innen liegenden Ecken kann eine konkave Einbuchtung
    // durch das Rechteck führen. Jede Kantenberührung ausschließen.
    for (a, b) in edges(ring) {
        if edges(&hole).any(|(u, v)| intersects(a, b, u, v)) {
            return Err("Der Ausschnitt berührt oder schneidet die Außenkante. Rücke ihn weiter in die Platte.".into());
        }
    }
    for p in hole {
        let mut inside = false;
        for (a, b) in edges(ring) {
            if (a.y > p.y) != (b.y > p.y) && a.x + (b.x - a.x) * (p.y - a.y) / (b.y - a.y) > p.x {
                inside = !inside;
            }
        }
        if !inside {
            return Err("Der Ausschnitt muss vollständig innerhalb der Platte liegen.".into());
        }
    }
    Ok(())
}

// Eine achsparallele Halbebene zerlegt das konvexe Reststück in zwei
// konvexe Polygone. Beide Seiten erhalten dieselben Schnittpunkte.
fn teile_an_kante(poly: &[Pt], vertical: bool, bound: f64, sign: f64) -> (Vec<Pt>, Vec<Pt>) {
    let offset = |p: Pt| sign * ((if vertical { p.x } else { p.y }) - bound);
    let mut outside = Vec::with_capacity(poly.len() + 1);
    let mut inside = Vec::with_capacity(poly.len() + 1);
    for (a, b) in edges(poly) {
        let (da, db) = (offset(a), offset(b));
        if da <= 0. {
            outside.push(a);
        }
        if da >= 0. {
            inside.push(a);
        }
        if (da < 0. && db > 0.) || (db < 0. && da > 0.) {
            // Für benachbarte Dreiecke immer von derselben Seite interpolieren.
            let (u, v, t) = if da < 0. {
                (a, b, da / (da - db))
            } else {
                (b, a, db / (db - da))
            };
            let mut q = u + (v - u) * t;
            if vertical {
                q.x = bound;
            } else {
                q.y = bound;
            }
            outside.push(q);
            inside.push(q);
        }
    }
    (outside, inside)
}

/// Zerlegt die Restfläche ohne das offene Rechteck. Die ausgegebenen
/// Dreiecke haben denselben Umlaufsinn wie bei dreiecke().
pub fn mit_loch(ring: &[Pt], lo: Pt, hi: Pt) -> Vec<[Pt; 3]> {
    if loch_ok(ring, lo, hi).is_err() {
        return Vec::new();
    }
    let mut result = Vec::new();
    for triangle in dreiecke(ring) {
        let mut rest = triangle.to_vec();
        for (vertical, bound, sign) in [
            (true, lo.x, 1.),
            (true, hi.x, -1.),
            (false, lo.y, 1.),
            (false, hi.y, -1.),
        ] {
            let (piece, remaining) = teile_an_kante(&rest, vertical, bound, sign);
            // Das äußere Stück kann die Öffnung nicht mehr treffen.
            // Nur das innere Stück an der nächsten Halbebene weiterteilen.
            for i in 2..piece.len() {
                let t = [piece[0], piece[i - 1], piece[i]];
                if turn(t[0], t[1], t[2]) > EPS * EPS {
                    result.push(t);
                }
            }
            rest = remaining;
            if rest.len() < 3 {
                break;
            }
        }
    }
    let expected = flaeche(ring) - (hi.x - lo.x) * (hi.y - lo.y);
    let actual = result.iter().map(|t| signed(t)).sum::<f64>();
    if !actual.is_finite() || (expected - actual).abs() > 1e-8 * expected.max(1.) {
        return Vec::new();
    }
    result
}

/// BIM-27 · Restfläche ohne alle Rechtecke. Sie dürfen sich nicht berühren.
/// Ohne Loch gilt [`dreiecke`], mit einem Loch [`mit_loch`].
pub fn mit_loechern(ring: &[Pt], loecher: &[(Pt, Pt)]) -> Vec<[Pt; 3]> {
    let Some((&(lo, hi), weitere)) = loecher.split_first() else {
        return dreiecke(ring);
    };
    let mut rest = mit_loch(ring, lo, hi);
    let mut soll = flaeche(ring) - (hi.x - lo.x) * (hi.y - lo.y);
    for &(lo, hi) in weitere {
        if loch_ok(ring, lo, hi).is_err() {
            return Vec::new();
        }
        rest = rest.iter().flat_map(|t| ohne_rechteck(t, lo, hi)).collect();
        soll -= (hi.x - lo.x) * (hi.y - lo.y);
    }
    let ist = rest.iter().map(|t| signed(t)).sum::<f64>();
    if !ist.is_finite() || (soll - ist).abs() > 1e-8 * soll.max(1.) {
        return Vec::new();
    }
    rest
}
/// Teile eines Dreiecks außerhalb des Rechtecks.
fn ohne_rechteck(t: &[Pt; 3], lo: Pt, hi: Pt) -> Vec<[Pt; 3]> {
    let (a, b) = t.iter().fold((t[0], t[0]), |(a, b), p| {
        (Pt::new(a.x.min(p.x), a.y.min(p.y)), Pt::new(b.x.max(p.x), b.y.max(p.y)))
    });
    if a.x >= hi.x || a.y >= hi.y || b.x <= lo.x || b.y <= lo.y {
        return vec![*t];
    }
    let mut result = Vec::new();
    let mut rest = t.to_vec();
    for (vertical, bound, sign) in [
        (true, lo.x, 1.),
        (true, hi.x, -1.),
        (false, lo.y, 1.),
        (false, hi.y, -1.),
    ] {
        let (piece, remaining) = teile_an_kante(&rest, vertical, bound, sign);
        for i in 2..piece.len() {
            let t = [piece[0], piece[i - 1], piece[i]];
            if turn(t[0], t[1], t[2]) > EPS * EPS {
                result.push(t);
            }
        }
        rest = remaining;
        if rest.len() < 3 {
            break;
        }
    }
    result
}
/// BIM-27 · Schnittstrecken der Platte ohne alle Rechtecke. Ohne Loch gilt
/// [`strecken`], mit einem Loch [`schnitt_mit_loch`].
pub fn schnitt_mit_loechern(ring: &[Pt], loecher: &[(Pt, Pt)], a: Pt, b: Pt) -> Vec<(f64, f64)> {
    let Some((&(lo, hi), weitere)) = loecher.split_first() else {
        return strecken(ring, a, b);
    };
    let mut spans = schnitt_mit_loch(ring, lo, hi, a, b);
    for &(lo, hi) in weitere {
        if loch_ok(ring, lo, hi).is_err() {
            return Vec::new();
        }
        spans = ohne_strecke(spans, strecken(&rechteck(lo, hi), a, b).into_iter().next());
    }
    spans
}
/// Zieht ein Intervall von sortierten Strecken ab.
fn ohne_strecke(spans: Vec<(f64, f64)>, loch: Option<(f64, f64)>) -> Vec<(f64, f64)> {
    let Some((start, end)) = loch else {
        return spans;
    };
    let mut result = Vec::with_capacity(spans.len() + 1);
    for (x0, x1) in spans {
        if x1.min(start) - x0 > EPS {
            result.push((x0, x1.min(start)));
        }
        if x1 - x0.max(end) > EPS {
            result.push((x0.max(end), x1));
        }
    }
    result
}

/// Endliche Strecken ab A in Metern. Ein Schnitt entlang der Ausschnittkante
/// entfernt wie bei strecken() die vollständige berührte Rechteckstrecke.
pub fn schnitt_mit_loch(ring: &[Pt], lo: Pt, hi: Pt, a: Pt, b: Pt) -> Vec<(f64, f64)> {
    if loch_ok(ring, lo, hi).is_err() {
        return Vec::new();
    }
    let spans = strecken(ring, a, b);
    // Das Rechteck ist konvex und liefert höchstens ein zusammenhängendes Intervall.
    ohne_strecke(spans, strecken(&rechteck(lo, hi), a, b).into_iter().next())
}

// Für die Übernahme aus dem Wandplan alle Achsen an Kreuzungen, T-Punkten
// und überlappenden Teilstücken aufteilen. Öffnungen verändern die Achse nicht.
struct Wall {
    a: Pt,
    b: Pt,
    dir: Pt,
    len: f64,
    cuts: Vec<Pt>,
}

fn split(a: &mut Wall, b: &mut Wall) {
    if apart(a.a, a.b, b.a, b.b, JOIN) {
        return;
    }
    for p in [a.a, a.b] {
        if on_edge(p, b.a, b.b, JOIN) {
            b.cuts.push(p);
        }
    }
    for p in [b.a, b.b] {
        if on_edge(p, a.a, a.b, JOIN) {
            a.cuts.push(p);
        }
    }
    let det = cross(a.dir, b.dir);
    if det.abs() < 1e-13 {
        return;
    }
    let offset = b.a - a.a;
    let t = cross(offset, b.dir) / det;
    let u = cross(offset, a.dir) / det;
    if t > JOIN && t < a.len - JOIN && u > JOIN && u < b.len - JOIN {
        let p = a.a + a.dir * t;
        a.cuts.push(p);
        b.cuts.push(p);
    }
}

#[derive(Default)]
struct Graph {
    pts: Vec<Pt>,
    near: HashMap<(i64, i64), Vec<usize>>,
    links: BTreeSet<[usize; 2]>,
}
impl Graph {
    fn node(&mut self, p: Pt) -> usize {
        let (x, y) = ((p.x / JOIN).floor() as i64, (p.y / JOIN).floor() as i64);
        for u in x - 1..=x + 1 {
            for v in y - 1..=y + 1 {
                if let Some(ids) = self.near.get(&(u, v)) {
                    if let Some(&j) = ids.iter().find(|&&j| self.pts[j].dist(p) <= JOIN) {
                        return j;
                    }
                }
            }
        }
        let j = self.pts.len();
        self.pts.push(p);
        self.near.entry((x, y)).or_default().push(j);
        j
    }
    fn build(doc: &Doc) -> Result<Self, String> {
        let mut walls = Vec::new();
        for i in doc.items.iter().filter(|i| i.kind == Kind::Wall) {
            if walls.len() >= 1024 {
                return Err("Für die automatische Kontur höchstens 1024 Wände verwenden.".into());
            }
            let len = i.a.dist(i.b);
            if !len.is_finite()
                || len <= JOIN
                || [i.a.x, i.a.y, i.b.x, i.b.y]
                    .iter()
                    .any(|x| x.abs() > 100_000.)
            {
                return Err(format!("Wand {} hat eine ungültige Achse.", i.id));
            }
            walls.push(Wall {
                a: i.a,
                b: i.b,
                dir: (i.b - i.a) * len.recip(),
                len,
                cuts: vec![i.a, i.b],
            });
        }
        if walls.len() < 3 {
            return Err("Zeichne zuerst eine geschlossene Außenkontur aus Wänden.".into());
        }
        let mut cuts = 0;
        for i in 0..walls.len() {
            let (earlier, later) = walls.split_at_mut(i);
            for w in earlier {
                let prev = w.cuts.len() + later[0].cuts.len();
                split(w, &mut later[0]);
                cuts += w.cuts.len() + later[0].cuts.len() - prev;
                if cuts > 65_536 {
                    return Err("Zu viele Wandüberschneidungen. Zeichne die Platte direkt.".into());
                }
            }
        }
        let mut g = Self::default();
        for mut wall in walls {
            wall.cuts
                .sort_by(|&p, &q| dot(p - wall.a, wall.dir).total_cmp(&dot(q - wall.a, wall.dir)));
            let mut last = g.node(wall.cuts[0]);
            for p in wall.cuts.into_iter().skip(1) {
                let id = g.node(p);
                if id != last {
                    g.links.insert([last.min(id), last.max(id)]);
                }
                last = id;
            }
        }
        Ok(g)
    }

    fn outer(&self, opening: Option<(Pt,Pt)>) -> Result<Vec<Pt>, String> {
        let err =
            "Die Außenwand ist offen. Verbinde die Wandenden zu genau einer geschlossenen Kontur.";
        let multiple =
            "Mehrere Hüllen oder ein Berührpunkt zwischen Gebäuden. Zeichne pro Hülle eine eigene Platte.";
        let mut adjacent = vec![Vec::new(); self.pts.len()];
        let mut ends = Vec::with_capacity(2 * self.links.len());
        let mut angles = Vec::with_capacity(2 * self.links.len());
        for &[a, b] in &self.links {
            for (i, j) in [(a, b), (b, a)] {
                let d = self.pts[j] - self.pts[i];
                adjacent[i].push(ends.len());
                ends.push(i);
                angles.push(d.y.atan2(d.x));
            }
        }
        // Die Umkehr einer Halbkante h ist h ^ 1. Der Vorgänger im Winkelkreis
        // hält die durchlaufene Fläche rechts. Nur die Außenfläche ist negativ.
        let mut next = vec![0; ends.len()];
        for arms in &mut adjacent {
            arms.sort_unstable_by(|&i, &j| angles[i].total_cmp(&angles[j]));
            for (k, &h) in arms.iter().enumerate() {
                next[h ^ 1] = arms[(k + arms.len() - 1) % arms.len()];
            }
        }
        let mut used = vec![false; ends.len()];
        let mut exterior = None;
        for start in 0..ends.len() {
            if used[start] {
                continue;
            }
            let mut h = start;
            let mut cycle = Vec::new();
            while !used[h] {
                used[h] = true;
                cycle.push(ends[h]);
                h = next[h];
            }
            let ring: Vec<_> = cycle.iter().map(|&j| self.pts[j]).collect();
            if signed(&ring) >= -EPS * EPS {
                continue;
            }
            if let Some((a,b)) = opening {
                // Ein freistehendes Nebengebäude liegt außerhalb. Ein geschlossener
                // Innenkern dagegen liegt in der Hülle und ist keine Fassade.
                let center = (a+b)*0.5;
                if !contains_point(&ring,center) { continue; }
                if !edges(&ring).any(|(u,v)| on_edge(center,u,v,JOIN)) {
                    return Err("Die Öffnung liegt innerhalb der Gebäudehülle.".into());
                }
            }
            if cycle.iter().any(|&j| adjacent[j].len() < 2) {
                return Err(err.into());
            }
            if exterior.is_some()
                || cycle.iter().copied().collect::<HashSet<_>>().len() != cycle.len()
            {
                return Err(multiple.into());
            }
            exterior = Some(ring);
        }
        let mut ring = exterior.ok_or(err)?;
        ring.reverse();
        let n = ring.len();
        // Anschlüsse an geraden Außenwänden brauchen keinen zusätzlichen Griff.
        let mut poly: Vec<_> = (0..n)
            .filter(|&i| !on_edge(ring[i], ring[(i + n - 1) % n], ring[(i + 1) % n], EPS))
            .map(|i| ring[i])
            .collect();
        pruefe(&poly)?;
        if let Some((a,b)) = opening {
            if edges(&poly).any(|(u,v)| on_edge(a,u,v,JOIN) && on_edge(b,u,v,JOIN)) {
                return Ok(poly);
            }
            return Err("Die Öffnung liegt nicht vollständig auf der Außenkontur.".into());
        }
        // Eine abgetrennte offene Wand darf nicht unbemerkt außerhalb bleiben.
        for &p in &self.pts {
            if !contains_point(&poly,p) {
                return Err(
                    "Mindestens eine Wand liegt außerhalb der geschlossenen Hülle. Prüfe offene Wandenden."
                        .into(),
                );
            }
        }
        // Gleiche Reihenfolge unabhängig von Zeichenrichtung und Eingabereihenfolge.
        let start = (0..poly.len())
            .min_by(|&i, &j| {
                poly[i]
                    .y
                    .total_cmp(&poly[j].y)
                    .then_with(|| poly[i].x.total_cmp(&poly[j].x))
            })
            .unwrap_or(0);
        poly.rotate_left(start);
        Ok(poly)
    }
}

fn contains_point(poly: &[Pt], p: Pt) -> bool {
    let mut inside = false;
    for (a,b) in edges(poly) {
        if on_edge(p,a,b,JOIN) { return true; }
        if (a.y > p.y) != (b.y > p.y) && a.x + (b.x-a.x)*(p.y-a.y)/(b.y-a.y) > p.x {
            inside = !inside;
        }
    }
    inside
}

/// Lokale Fassadenmessung an einer Öffnung, auch bei getrennten Gebäuden.
pub(crate) fn opening_outline(doc: &Doc, a: Pt, b: Pt) -> Result<Vec<Pt>,String> {
    Graph::build(doc)?.outer(Some((a,b)))
}

/// Übernimmt nur eine eindeutige Hülle. Innenwände dürfen die Fläche teilen.
pub fn umriss(doc: &Doc) -> Result<Vec<Pt>, String> {
    Graph::build(doc)?.outer(None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kern::Item;
    fn points(input: &[(f64, f64)]) -> Vec<Pt> {
        input.iter().map(|&(x, y)| Pt::new(x, y)).collect()
    }
    fn wall(doc: &mut Doc, a: Pt, b: Pt) {
        doc.items.push(Item {
            id: doc.items.len() as u32 + 1,
            kind: Kind::Wall,
            a,
            b,
            ..Default::default()
        });
    }
    fn outline(doc: &mut Doc, poly: &[Pt]) {
        for (a, b) in edges(poly) {
            wall(doc, a, b);
        }
    }
    fn near(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-7, "{a} != {b}");
    }
    fn check_tris(poly: &[Pt], expected: f64) {
        let ts = dreiecke(poly);
        assert_eq!(ts.len(), poly.len() - 2);
        assert!(ts.iter().all(|t| signed(t) > 0.));
        near(ts.iter().map(|t| flaeche(t)).sum(), expected);
    }

    #[test]
    fn beispielhaus_bleibt_konkav_mit_88_quadratmetern() {
        let mut d = crate::beispiel::haus();
        let p = umriss(&d).unwrap();
        assert_eq!(
            p,
            points(&[(0., 0.), (8., 0.), (8., 2.), (12., 2.), (12., 8.), (0., 8.)])
        );
        near(flaeche(&p), 88.);
        check_tris(&p, 88.);
        assert_eq!(
            strecken(&p, Pt::new(-1., 1.), Pt::new(13., 1.)),
            vec![(1., 9.)]
        );
        assert_eq!(
            strecken(&p, Pt::new(-1., 4.), Pt::new(13., 4.)),
            vec![(1., 13.)]
        );
        d.items.reverse();
        for w in &mut d.items {
            std::mem::swap(&mut w.a, &mut w.b);
        }
        assert_eq!(umriss(&d).unwrap(), p);
    }

    #[test]
    fn schlitz_erhaelt_zwei_getrennte_schnittstrecken() {
        let mut p = points(&[
            (0., 0.),
            (10., 0.),
            (10., 8.),
            (5.2, 8.),
            (5.2, 2.),
            (5., 2.),
            (5., 8.),
            (0., 8.),
        ]);
        let mut d = Doc::default();
        outline(&mut d, &p);
        assert_eq!(umriss(&d).unwrap(), p);
        check_tris(&p, 78.8);
        let (a, b) = (Pt::new(-1., 4.), Pt::new(12., 4.));
        let s = strecken(&p, a, b);
        assert_eq!(s.len(), 2);
        near(s[0].0, 1.);
        near(s[0].1, 6.);
        near(s[1].0, 6.2);
        near(s[1].1, 11.);
        p.reverse();
        check_tris(&p, 78.8);
        let r = strecken(&p, b, a);
        assert_eq!(r.len(), 2);
        near(r[0].0, 2.);
        near(r[0].1, 6.8);
        near(r[1].0, 7.);
        near(r[1].1, 12.);
    }

    #[test]
    fn achsenschnitte_beruehrpunkte_und_endliche_diagonale() {
        let p = points(&[(0., 0.), (4., 0.), (4., 4.), (0., 4.)]);
        let d = strecken(&p, Pt::new(-1., -1.), Pt::new(2., 2.));
        assert_eq!(d.len(), 1);
        near(d[0].0, 2_f64.sqrt());
        near(d[0].1, 3. * 2_f64.sqrt());
        assert_eq!(
            strecken(&p, Pt::new(1., 1.), Pt::new(3., 1.)),
            vec![(0., 2.)]
        );
        assert!(strecken(&p, Pt::new(-1., 1.), Pt::new(1., -1.)).is_empty());
        assert!(strecken(&p, Pt::new(8., 1.), Pt::new(11., 1.)).is_empty());
        assert!(strecken(&p, Pt::new(2., 2.), Pt::new(2., 2.)).is_empty());
        assert_eq!(
            strecken(&p, Pt::new(-1., 0.), Pt::new(6., 0.)),
            vec![(1., 5.)]
        );
    }

    #[test]
    fn selbstschnitt_zuruecklauf_und_doppelte_punkte_werden_abgelehnt() {
        for p in [
            points(&[(0., 0.), (4., 4.), (0., 3.), (4., 0.)]),
            points(&[(0., 0.), (4., 0.), (2., 0.), (3., 3.), (0., 3.)]),
            points(&[(0., 0.), (4., 0.), (4., 4.), (2., 0.), (0., 4.)]),
            points(&[(0., 0.), (1., 0.), (1., 1.), (0., 0.)]),
            points(&[(0., 0.), (f64::NAN, 0.), (1., 1.)]),
            points(&[(0., 0.), (1., 0.), (2., 0.)]),
            vec![Pt::default(); 257],
        ] {
            assert!(pruefe(&p).is_err());
            assert!(dreiecke(&p).is_empty());
        }
        let p = points(&[(0., 0.), (2., 0.), (4., 0.), (4., 4.), (0., 4.)]);
        pruefe(&p).unwrap();
        check_tris(&p, 16.);
    }

    #[test]
    fn t_stuecke_kreuzungen_und_innere_sackgassen() {
        let p = points(&[(0., 0.), (7., 0.), (7., 6.), (0., 6.)]);
        let mut d = Doc::default();
        outline(&mut d, &p);
        wall(&mut d, Pt::new(3., 0.), Pt::new(3., 6.));
        wall(&mut d, Pt::new(0., 4.), Pt::new(7., 4.));
        wall(&mut d, Pt::new(3., 1.), Pt::new(5., 2.));
        wall(&mut d, Pt::new(6., 6.), Pt::new(2., 6.));
        assert_eq!(umriss(&d).unwrap(), p);
        wall(&mut d, Pt::new(7., 4.), Pt::new(8., 4.));
        assert!(umriss(&d).is_err());
    }

    #[test]
    fn terrain_window_getrennte_gebaeude_und_innenkern() {
        let mut d=Doc::default();
        let p=points(&[(0.,0.),(5.,0.),(5.,4.),(0.,4.)]);
        let garage=points(&[(7.,0.),(10.,0.),(10.,4.),(7.,4.)]);
        let core=points(&[(1.,1.),(3.,1.),(3.,3.),(1.,3.)]);
        for ring in [&p,&garage,&core] { outline(&mut d,ring); }
        assert!(umriss(&d).is_err());
        for ring in [&p,&garage] {
            let actual=opening_outline(&d,ring[1],ring[0]).unwrap();
            assert_eq!(flaeche(&actual),flaeche(ring));
        }
        assert!(opening_outline(&d,core[0],core[1]).is_err());
        assert!(opening_outline(&d,p[0],garage[0]).is_err());
        d.items.remove(1);
        assert!(opening_outline(&d,p[0],p[1]).is_err());
    }

    #[test]
    fn offene_und_getrennte_huellen_liefern_keine_ersatzkontur() {
        let mut d = Doc::default();
        let p = points(&[(0., 0.), (3., 0.), (3., 3.), (0., 3.)]);
        outline(&mut d, &p);
        d.items.pop();
        assert!(umriss(&d).is_err());
        wall(&mut d, p[3], p[0]);
        outline(&mut d, &points(&[(8., 0.), (10., 0.), (9., 3.)]));
        assert!(umriss(&d).is_err());
        let mut house = crate::beispiel::haus();
        house.items.retain(|i| i.id != 3);
        assert!(umriss(&house).is_err());
    }

    fn u_platte() -> Vec<Pt> {
        points(&[
            (0., 0.),
            (8., 0.),
            (8., 6.),
            (5., 6.),
            (5., 2.),
            (3., 2.),
            (3., 6.),
            (0., 6.),
        ])
    }

    fn restflaeche(p: &[Pt], lo: Pt, hi: Pt, expected: f64) {
        loch_ok(p, lo, hi).unwrap();
        let tris = mit_loch(p, lo, hi);
        assert!(!tris.is_empty());
        near(tris.iter().map(|t| signed(t)).sum(), expected);
        for t in tris {
            assert!(signed(&t) > 0.);
            // Jedes Teilstück liegt ganz auf einer Außenseite des Rechtecks.
            assert!(
                t.iter().all(|p| p.x <= lo.x + EPS)
                    || t.iter().all(|p| p.x >= hi.x - EPS)
                    || t.iter().all(|p| p.y <= lo.y + EPS)
                    || t.iter().all(|p| p.y >= hi.y - EPS)
            );
        }
    }

    #[test]
    fn konkave_platte_mit_oeffnung_und_drei_schnittintervallen() {
        let mut p = u_platte();
        let (lo, hi) = (Pt::new(0.5, 3.), Pt::new(2.5, 5.));
        restflaeche(&p, lo, hi, 36.);
        p.reverse();
        restflaeche(&p, lo, hi, 36.);
        assert_eq!(
            schnitt_mit_loch(&p, lo, hi, Pt::new(-1., 4.), Pt::new(9., 4.)),
            vec![(1., 1.5), (3.5, 4.), (6., 9.)]
        );
    }

    #[test]
    fn beruehrung_aussenlage_und_ueberbrueckte_einbuchtung_ungueltig() {
        let p = u_platte();
        for (lo, hi) in [
            (Pt::new(2., 3.), Pt::new(6., 4.)), // Alle Ecken innen, mittig liegt der Schlitz.
            (Pt::new(0., 1.), Pt::new(1., 2.)),
            (Pt::new(-1., 1.), Pt::new(1., 2.)),
            (Pt::new(3.2, 3.), Pt::new(4.8, 4.)),
            (Pt::new(1., 1.), Pt::new(1., 2.)),
            (Pt::new(2., 3.), Pt::new(1., 4.)),
            (Pt::new(f64::NAN, 1.), Pt::new(1., 2.)),
        ] {
            assert!(loch_ok(&p, lo, hi).is_err());
            assert!(mit_loch(&p, lo, hi).is_empty());
            assert!(schnitt_mit_loch(&p, lo, hi, Pt::new(-1., 4.), Pt::new(9., 4.)).is_empty());
        }
    }

    #[test]
    fn ausschnitt_ueber_dreiecksdiagonale_und_im_schraegen_schnitt() {
        let p = points(&[(0., 0.), (8., 0.), (8., 8.), (0., 8.)]);
        restflaeche(&p, Pt::new(2., 2.), Pt::new(6., 6.), 48.);
        let (lo, hi) = (Pt::new(1., 1.), Pt::new(3., 4.));
        restflaeche(&p, lo, hi, 58.);
        let (a, b) = (Pt::new(-1., -1.), Pt::new(9., 9.));
        let d = 2_f64.sqrt();
        let s = schnitt_mit_loch(&p, lo, hi, a, b);
        assert_eq!(s.len(), 2);
        near(s[0].0, d);
        near(s[0].1, 2. * d);
        near(s[1].0, 4. * d);
        near(s[1].1, 9. * d);
        let r = schnitt_mit_loch(&p, lo, hi, b, a);
        assert_eq!(r.len(), 2);
        near(r[0].0, d);
        near(r[0].1, 6. * d);
        near(r[1].0, 8. * d);
        near(r[1].1, 9. * d);
        let short = schnitt_mit_loch(&p, lo, hi, Pt::new(2., 2.), Pt::new(5., 5.));
        assert_eq!(short.len(), 1);
        near(short[0].0, d);
        near(short[0].1, 3. * d);
        assert!(schnitt_mit_loch(&p, lo, hi, Pt::new(1.2, 2.), Pt::new(2., 2.)).is_empty());
    }

    #[test]
    fn beispielhaus_mit_deckenausschnitt() {
        let p = umriss(&crate::beispiel::haus()).unwrap();
        let (lo, hi) = (Pt::new(8.5, 4.), Pt::new(10., 6.5));
        restflaeche(&p, lo, hi, 84.25);
        let (a, b) = (Pt::new(-1., 3.), Pt::new(13., 3.));
        assert_eq!(schnitt_mit_loch(&p, lo, hi, a, b), strecken(&p, a, b));
    }
}
