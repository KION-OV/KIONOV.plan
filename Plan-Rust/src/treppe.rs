//! Treppe mit gemeinsamem An- und Austritt und abgeleiteter Öffnung.
//! Die Oberkante des letzten Anstiegs ist der obere Fertigboden. Gerade Läufe
//! rechnen wie bisher. Gewendelte und Podesttreppen beschreibt [`form`].
pub mod auftrag;
pub(crate) mod ausstattung;
pub mod form;
pub(crate) mod oeffnung;
pub(crate) mod werkzeug;
#[cfg(test)]
mod bedientest;
#[cfg(test)]
mod formtest;
#[cfg(test)]
pub(crate) mod probe;
use self::form::{Abschnitt, Art, Linie, Stufe};
use crate::{
    gebaeude::House,
    kern::{Doc, Item, Kind, Pt},
    platte,
    querschnitt::Axis,
};
use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stair {
    pub lower: usize,
    pub start: Pt,
    pub end: Pt,
    pub width: f64,
    pub rises: usize,
    pub covered: usize,
    pub margin: f64,
    /// BIM-16 · Form, Knickpunkte, Geländer und Bauart. Fehlt bei geraden
    /// Treppen aus älteren Projekten.
    #[serde(default, skip_serializing_if = "Art::is_default")]
    pub art: Art,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Log {
    pub original: Option<Stair>,
    pub proposed: Option<Stair>,
    pub applied: Option<Stair>,
    pub task: String,
    pub question: String,
    pub height: f64,
    pub clear: f64,
}
pub fn rect(a: Pt, b: Pt) -> (Pt, Pt) {
    (
        Pt::new(a.x.min(b.x), a.y.min(b.y)),
        Pt::new(a.x.max(b.x), a.y.max(b.y)),
    )
}
fn overlap((a, b): (Pt, Pt), (x, y): (Pt, Pt)) -> bool {
    a.x < y.x && a.y < y.y && b.x > x.x && b.y > x.y
}
pub(crate) fn hits(i: &Item, (lo, hi): (Pt, Pt)) -> bool {
    // Trennachsen der achsparallelen Aussparung und der beliebig gedrehten Wand.
    let d = i.b - i.a;
    let u = d * (1. / d.dist(Pt::default()).max(1e-8));
    let v = Pt::new(-u.y, u.x);
    let dot = |a: Pt, b: Pt| a.x * b.x + a.y * b.y;
    let delta = (lo + hi - i.a - i.b) * 0.5;
    let half = (hi - lo) * 0.5;
    [u, v, Pt::new(1., 0.), Pt::new(0., 1.)]
        .into_iter()
        .all(|n| {
            dot(delta, n).abs()
                < dot(d, n).abs() * 0.5
                    + dot(v, n).abs() * i.thick * 0.5
                    + half.x * n.x.abs()
                    + half.y * n.y.abs()
                    - 1e-7
        })
}
impl Stair {
    pub fn sample() -> Self {
        Self {
            lower: 0,
            start: Pt::new(10.65, 7.10),
            end: Pt::new(10.65, 3.02),
            rises: 18,
            covered: 4,
            width: 1.04,
            margin: 0.04,
            art: Art::default(),
        }
    }
    /// Gerade Treppe ohne Knick, wie vor BIM-16.
    pub fn gerade(&self) -> bool {
        self.art.form.gerade() && self.art.knicke.is_empty()
    }
    pub fn linie(&self) -> Linie {
        let l = Linie::new(self.start, &self.art.knicke, self.end, self.width);
        if self.verziehbar() && self.art.verzogen {
            let ziel = self.art.nutzung.mindestauftritt() + form::VERZUG_RESERVE;
            l.verziehen(ziel, self.rises.saturating_sub(1))
        } else {
            l
        }
    }
    /// Viertel- und halbgewendelte Treppen, deren Stufen sich verziehen lassen.
    pub fn verziehbar(&self) -> bool {
        matches!(self.art.form, form::Form::Viertel | form::Form::Halb) && !self.art.knicke.is_empty()
    }
    /// Unterschrittener Mindestauftritt nach DIN 18065 als (ist, soll) in m.
    pub fn auftritt_unterschritten(&self) -> Option<(f64, f64)> {
        let soll = self.art.nutzung.mindestauftritt();
        self.innenauftritt().filter(|i| *i < soll - 1e-6).map(|i| (i, soll))
    }
    /// Meldung zum Innenauftritt gewendelter Stufen, sonst `None`.
    pub fn auftritt_hinweis(&self) -> Option<String> {
        let cm = |v: f64| format!("{:.1}", v * 100.).replace('.', ",");
        let ist = self.innenauftritt()?;
        Some(match self.auftritt_unterschritten() {
            None => format!("Innenauftritt {} cm", cm(ist)),
            Some((_, soll)) if self.art.verzogen => format!(
                "Innenauftritt {} cm unter {} cm nach DIN 18065, Lauf zum Verziehen zu kurz",
                cm(ist),
                cm(soll).trim_end_matches(",0")
            ),
            Some((_, soll)) => format!(
                "Innenauftritt {} cm unter {} cm nach DIN 18065, Rechtsklick › Stufen verziehen",
                cm(ist),
                cm(soll).trim_end_matches(",0")
            ),
        })
    }
    /// Auftritte und Podest als Flächen, Anzahl Steigungen minus eins.
    pub fn stufen(&self) -> Vec<Stufe> {
        self.linie().stufen(self.art.form, self.rises.saturating_sub(1))
    }
    /// Auftritte mit Kanten und Wangenzügen, auch für die gerade Treppe.
    pub fn abschnitte(&self) -> Vec<Abschnitt> {
        self.linie()
            .abschnitte(self.art.form, self.rises.saturating_sub(1))
    }
    /// Kleinster Auftritt an der inneren Wange gewendelter Stufen in m.
    /// `None` bei Treppen ohne Keilstufen.
    pub fn innenauftritt(&self) -> Option<f64> {
        if self.art.form.gerade() || self.art.form.podest() {
            return None;
        }
        let gerade = self.linie().laenge() / self.rises.saturating_sub(1).max(1) as f64;
        self.abschnitte()
            .iter()
            .filter(|a| !a.podest)
            .map(|a| Abschnitt::laenge(&a.links).min(Abschnitt::laenge(&a.rechts)))
            .filter(|l| *l < gerade - 1e-6)
            .min_by(f64::total_cmp)
    }
    pub fn len(&self) -> f64 {
        if self.gerade() {
            self.start.dist(self.end)
        } else {
            self.linie().laenge()
        }
    }
    /// Laufrichtung am Antritt.
    pub fn axis(&self) -> Pt {
        let next = self.art.knicke.first().copied().unwrap_or(self.end);
        (next - self.start) * (1. / self.start.dist(next).max(1e-8))
    }
    pub fn perp(&self) -> Pt {
        let u = self.axis();
        Pt::new(-u.y, u.x)
    }
    /// Auftritt auf der Lauflinie. Bei Podesttreppen ohne das Podest.
    pub fn going(&self) -> f64 {
        if self.gerade() || !self.art.form.podest() {
            return self.len() / (self.rises.saturating_sub(1).max(1) as f64);
        }
        let t = self.linie().teilung(self.art.form, self.rises.saturating_sub(1));
        let (sum, n) = t
            .iter()
            .filter(|v| !v.2)
            .fold((0., 0), |(s, n), v| (s + v.1 - v.0, n + 1));
        sum / (n.max(1) as f64)
    }
    /// Steighöhe. Endet die Treppe auf einem Teilgeschoss, dessen Höhe.
    pub fn height(&self, h: &House) -> f64 {
        if let Some(z) = &self.art.ziel {
            return z.hoehe;
        }
        h.z(self.lower + 1) - h.z(self.lower)
    }
    pub fn rise(&self, h: &House) -> f64 {
        self.height(h) / self.rises as f64
    }
    /// Freies Maß über dem höchsten Auftritt unter der Platte.
    pub fn air(&self, h: &House) -> f64 {
        let clear = h.levels[self.lower].clear;
        if self.gerade() {
            return clear - self.covered as f64 * self.rise(h);
        }
        clear - self.unter(self.hole()) as f64 * self.rise(h)
    }
    /// Zahl der Auftritte von unten bis zum letzten, der nicht vollständig
    /// in der Öffnung liegt. Ihre Oberkante ist die kritische Höhe.
    pub(crate) fn unter(&self, (lo, hi): (Pt, Pt)) -> usize {
        self.stufen()
            .iter()
            .rposition(|st| {
                let (a, b) = st.rahmen();
                a.x < lo.x - 1e-7 || a.y < lo.y - 1e-7 || b.x > hi.x + 1e-7 || b.y > hi.y + 1e-7
            })
            .map_or(0, |j| j + 1)
    }
    pub fn at(&self, j: usize) -> Pt {
        if self.gerade() {
            return self.start + self.axis() * (j as f64 * self.going());
        }
        let l = self.linie();
        let t = l.teilung(self.art.form, self.rises.saturating_sub(1));
        let s = t.get(j).map_or_else(|| l.laenge(), |v| v.0);
        l.punkt(s).0
    }
    pub fn tread(&self, j: usize) -> (Pt, Pt) {
        if self.gerade() {
            let s = self.perp() * (self.width / 2.);
            return rect(self.at(j) - s, self.at(j + 1) + s);
        }
        self.stufen().get(j).map_or((self.end, self.end), Stufe::rahmen)
    }
    pub fn bounds(&self) -> (Pt, Pt) {
        if self.gerade() {
            let s = self.perp() * (self.width / 2.);
            return rect(self.start - s, self.end + s);
        }
        let ecken: Vec<Pt> = self.stufen().into_iter().flat_map(|s| s.ecken).collect();
        form::rahmen(&ecken)
    }
    /// Laufrichtung am Austritt.
    pub fn exit_axis(&self) -> Pt {
        let prev = self.art.knicke.last().copied().unwrap_or(self.start);
        (self.end - prev) * (1. / self.end.dist(prev).max(1e-8))
    }
    /// Freizuhaltende Bodenfläche am Antritt bzw. Austritt im Entwurf.
    pub(crate) fn landing(&self,upper:bool)->(Pt,Pt){
        let edge=if upper{self.end}else{self.start};
        let u=if upper{self.exit_axis()}else{self.axis()};
        let step=u*(if upper{self.width}else{-self.width});
        let half=form::links(u)*(self.width*0.5);
        rect(edge-half,edge+step+half)
    }

    // Bei deckungsgleichen Läufen trägt der Grundriss allein keine Aussage
    // zur Kollision. Jede Trittfläche gegen die darüberliegenden prüfen.
    fn above(&self,below:&Stair,h:&House)->bool{
        if self.start.dist(below.start)>1e-7 || self.end.dist(below.end)>1e-7 ||
            (self.width-below.width).abs()>1e-7 || !(3..=48).contains(&below.rises){return false}
        let pitch_clear=2.10;
        let underside=0.20;
        for i in 0..below.rises-1{
            for j in 0..self.rises-1{
                if overlap(below.tread(i),self.tread(j)){
                    let space=below.height(h)+(j+1) as f64*self.rise(h)-(i+1) as f64*below.rise(h)-underside;
                    if space<pitch_clear{return false}
                }
            }
        }
        true
    }
    pub fn hole(&self) -> (Pt, Pt) {
        if self.gerade() {
            let s = self.perp() * (self.width / 2. + self.margin);
            return rect(self.at(self.covered) - s, self.end + s);
        }
        // Rand an allen Seiten außer am Austritt, dort schließt die Platte an.
        let ecken: Vec<Pt> = self
            .stufen()
            .into_iter()
            .skip(self.covered)
            .flat_map(|s| s.ecken)
            .collect();
        let (mut lo, mut hi) = form::rahmen(&ecken);
        let m = self.margin;
        let u = self.exit_axis();
        lo = lo - Pt::new(if u.x < -0.5 { 0. } else { m }, if u.y < -0.5 { 0. } else { m });
        hi = hi + Pt::new(if u.x > 0.5 { 0. } else { m }, if u.y > 0.5 { 0. } else { m });
        (lo, hi)
    }
    pub fn area(&self) -> f64 {
        let (lo, hi) = self.hole();
        (hi.x - lo.x) * (hi.y - lo.y)
    }
    pub fn line(&self) -> Axis {
        let d = self.axis() * 2.;
        let next = self.art.knicke.first().copied().unwrap_or(self.end);
        Axis {
            a: self.start - d,
            b: next + d,
        }
    }
    pub fn optimize(&mut self, h: &House, wanted: f64) -> Result<(), String> {
        if self.lower + 1 >= h.levels.len() || !(1.0..=4.5).contains(&wanted) {
            return Err("Höhenziel im Zeichenbereich 1,00 bis 4,50 m angeben.".into());
        }
        let n = ((h.levels[self.lower].clear - wanted + 1e-9) / self.rise(h)).floor();
        if n < 0. {
            return Err("Der Zielwert ist größer als die lichte Höhe der unteren Ebene.".into());
        }
        if !self.gerade() {
            // Größte Überdeckung, bei der das freie Maß noch reicht.
            let max = self.rises.saturating_sub(2);
            self.covered = 0;
            for c in (0..=max).rev() {
                let mut t = self.clone();
                t.covered = c;
                if t.air(h) >= wanted - 1e-9 {
                    self.covered = c;
                    break;
                }
            }
            return Ok(());
        }
        self.covered = (n as usize).min(self.rises.saturating_sub(2));
        Ok(())
    }
    pub fn check(&self, h: &House, doc: &Doc) -> Result<(), String> {
        if self.lower >= h.levels.len().saturating_sub(1) {
            return Err("Für den Austritt fehlt die nächste Ebene.".into());
        }
        let d = if self.gerade() { self.end - self.start } else { self.axis() };
        if !self.gerade() {
            if !(0.3..=2.).contains(&self.art.gelaender.hoehe) {
                return Err("Geländerhöhe zwischen 0,30 und 2,00 m angeben.".into());
            }
            self.linie().pruefen(self.art.form)?;
        }
        if !(3..=48).contains(&self.rises)
            || self.covered > self.rises.saturating_sub(2)
            || !(0.4..=4.).contains(&self.width)
            || !(0.0..=0.4).contains(&self.margin)
            || !(0.5..=24.).contains(&self.len())
            || d.x.abs().min(d.y.abs()) > 1e-8
            || !(0.04..=1.5).contains(&self.going())
            || !(0.03..=1.5).contains(&self.rise(h))
        {
            return Err("Laufrichtung, Breite, Länge und Stufenzahl prüfen. Nur achsparallele Läufe möglich.".into());
        }
        if self.air(h) <= 0. {
            return Err("Die Decke schneidet die Stufen. Öffnung verlängern.".into());
        }
        // Bei Wendungen zählt jede Stufe einzeln, nicht das umschließende Rechteck.
        let parts: Vec<(usize, (Pt, Pt))> = if self.gerade() {
            vec![(self.lower, self.bounds())]
        } else {
            self.stufen().iter().map(|s| (self.lower, s.rahmen())).collect()
        };
        for (ix, (lo, hi)) in parts.into_iter().chain([(self.lower + 1, self.hole())]) {
            platte::loch_ok(&h.levels[ix].plate.outline, lo, hi).map_err(|_| {
                format!(
                    "{} · {} liegt außerhalb oder am Rand der Platte.",
                    h.name(ix),
                    if ix == self.lower {
                        "Treppenlauf"
                    } else {
                        "Öffnung"
                    }
                )
            })?;
            if let Some(w) = h
                .doc(doc, ix)
                .items
                .iter()
                .find(|i| i.kind == Kind::Wall && hits(i, (lo, hi)))
            {
                return Err(format!(
                    "{} · {} überschneidet Wand {}.",
                    h.name(ix),
                    if ix == self.lower { "Lauf" } else { "Öffnung" },
                    w.id
                ));
            }
        }
        Ok(())
    }
}
impl House {
    pub fn stair(&self, lower: usize) -> Option<&Stair> {
        self.stairs.iter().find(|s| s.lower == lower)
    }
    pub fn cut_area(&self, ix: usize) -> f64 {
        ix.checked_sub(1)
            .and_then(|j| self.stair(j))
            .map_or(0., Stair::area)
    }
    pub fn net_m3(&self, ix: usize) -> f64 {
        let p = &self.levels[ix].plate;
        p.volume() - p.slab * self.cut_area(ix)
    }
    pub fn check_stairs(&self, d: &Doc) -> Result<(), String> {
        if self.stairs.len() >= self.levels.len() || self.stair_log.len() > 100 {
            return Err("Zu viele Treppen oder Änderungen.".into());
        }
        for (ix, s) in self.stairs.iter().enumerate() {
            s.check(self, d)?;
            if self.stairs[..ix].iter().any(|a| a.lower == s.lower) {
                return Err("Nur ein Lauf je Geschosspaar möglich.".into());
            }
            if let Some(below) = s.lower.checked_sub(1).and_then(|k| self.stair(k)) {
                if overlap(below.hole(), s.bounds()) && !s.above(below,self) {
                    return Err("Der Treppenlauf überlagert die darunterliegende Öffnung.".into());
                }
            }
        }
        Ok(())
    }
    pub fn set_stair(&mut self, lower: usize, new: Option<Stair>) {
        self.stairs.retain(|s| s.lower != lower);
        if let Some(s) = new {
            self.stairs.push(s);
            self.stairs.sort_by_key(|s| s.lower)
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn pair() -> (House, Doc) {
        let d = crate::beispiel::haus();
        let mut h = House::new(&d).unwrap();
        h.add(&d, true).unwrap();
        (h, d)
    }
    #[test]
    fn four_directions_and_cover() {
        let (h, d) = pair();
        let mut s = Stair::sample();
        s.check(&h, &d).unwrap();
        assert!((s.area() - 3.4944).abs() < 1e-7);
        assert!((s.air(&h) - 2.26).abs() < 1e-7);
        s.rises = 19;
        s.optimize(&h, 2.1).unwrap();
        assert_eq!(s.covered, 5);
        assert!(s.air(&h) > 2.1);
        assert!(s.air(&h) - s.rise(&h) < 2.1);
        for u in [
            Pt::new(-1., 0.),
            Pt::new(1., 0.),
            Pt::new(0., -1.),
            Pt::new(0., 1.),
        ] {
            s.end = s.start + u * 4.08;
            let (a, b) = s.tread(s.rises - 2);
            assert!(((b.x - a.x) * (b.y - a.y) - s.going() * s.width).abs() < 1e-7)
        }
    }
    #[test]
    fn reject_bad_stairs() {
        let (mut h, d) = pair();
        let mut s = Stair::sample();
        s.start.x = 7.2;
        s.end.x = 7.2;
        assert!(s.check(&h, &d).is_err());
        s = Stair::sample();
        s.rises = 0;
        assert!(s.check(&h, &d).is_err());
        s = Stair::sample();
        s.lower = usize::MAX;
        assert!(s.check(&h, &d).is_err());
        s = Stair::sample();
        h.stairs = vec![s.clone(), s];
        assert!(h.check(&d).is_err())
    }
}
