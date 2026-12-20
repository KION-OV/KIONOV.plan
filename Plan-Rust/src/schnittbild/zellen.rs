//! BIM-21: Geschnittene Bauteilschichten als Zellen.
//!
//! Wand, Wandfuß, Deckenrand und Decke legen ihre geschnittenen Schichten
//! als achsparallele Zellen ab. Die Füllung entsteht sofort, die Linien erst
//! am Ende aus der Nachbarschaft. Grenzt eine Zelle an Luft, ist es die
//! kräftige Schnittkante. Grenzt sie an einen anderen Baustoff, entsteht eine
//! dünne Schichtgrenze. Gleicher Baustoff läuft ohne Linie durch, etwa die
//! Dämmung der Wand in die Randdämmung vor der Decke.
//! Schraffur und Dämmsignatur haben eine gemeinsame Phase auf dem Blatt und
//! laufen deshalb über Geschosse und Bauteilgrenzen hinweg.
use super::*;

/// Schnittkante nach DIN 1356-1 kräftig, Schichtgrenzen dünn.
pub(super) const KANTE: f32 = 1.5;
pub(super) const SCHICHT: f32 = 0.45;
const GEWAEHLT: f32 = 2.6;
/// Abstand der Probe neben einer Kante in Blatteinheiten.
const PROBE: f32 = 0.06;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Art {
    Putz,
    Daemmung,
    Holzfaser,
    /// Tragschicht der Wand nach Bausystem, ohne Stahlbeton.
    Kern(u8),
    Beton,
    Belag(u32),
    Estrich,
    Trittschall,
    // BIM-17: Gipskarton und Trockenestrichelemente, Ausgleichsschüttung.
    Platte,
    Schuettung,
}
impl Art {
    pub(super) fn kern(s: &Spec) -> Self {
        use crate::detail::material::System;
        match s.material() {
            System::Masonry => Self::Kern(0),
            System::Reinforced => Self::Beton,
            System::Clt => Self::Kern(2),
            System::SteelFrame => Self::Kern(3),
            System::TimberComposite => Self::Kern(4),
        }
    }
    pub(super) fn daemmung(s: &Spec) -> Self {
        if s.wood { Self::Holzfaser } else { Self::Daemmung }
    }
    #[cfg(test)]
    pub(crate) fn ist_daemmung(self) -> bool {
        matches!(self, Self::Daemmung | Self::Holzfaser | Self::Trittschall)
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Zelle {
    pub l: f32,
    pub r: f32,
    pub t: f32,
    pub u: f32,
    pub art: Art,
    pub wand: Option<u32>,
}
impl Zelle {
    fn enthaelt(&self, x: f32, y: f32) -> bool {
        x > self.l && x < self.r && y > self.t && y < self.u
    }
}

#[cfg(test)]
thread_local! {
    /// Zellen des zuletzt gezeichneten Schnitts für die Geometrietests.
    pub(crate) static LETZTE: std::cell::RefCell<Vec<Zelle>> = Default::default();
}

#[derive(Default)]
pub(crate) struct Zellen {
    pub liste: Vec<Zelle>,
    pub gewaehlt: Option<u32>,
}

/// Schraffur in Blattphase: Linien x + y = n · Teilung bzw. x − y.
pub(super) fn schraffur(b: &mut Bild, l: f32, t: f32, r: f32, u: f32, step: f32, c: u32, steigend: bool) {
    if r - l < 0.05 || u - t < 0.05 {
        return;
    }
    let (lo, hi) = if steigend { (l + t, r + u) } else { (l - u, r - t) };
    let mut k = (lo / step).ceil();
    while k * step < hi {
        let c0 = k * step;
        let (x0, x1) = if steigend {
            ((c0 - u).max(l), (c0 - t).min(r))
        } else {
            ((c0 + t).max(l), (c0 + u).min(r))
        };
        if x1 - x0 > 0.01 {
            let y = |x: f32| if steigend { c0 - x } else { x - c0 };
            b.line([x0, y(x0)], [x1, y(x1)], 0.4, c);
        }
        k += 1.;
    }
}

/// Dämmsignatur als Zickzack über die ganze Schichtdicke. Die Knoten liegen
/// auf festen Blattkoordinaten, damit gleich dicke Dämmschichten übergangslos
/// weiterlaufen. Liegende Schichten wie die Trittschalldämmung laufen waagrecht.
pub(super) fn zickzack(b: &mut Bild, l: f32, t: f32, r: f32, u: f32, c: u32) {
    let liegend = r - l > u - t;
    // Quer zur Laufrichtung: Dicke (q0..q1), längs: Lauf (a0..a1).
    let (q0, q1, a0, a1) = if liegend { (t, u, l, r) } else { (l, r, t, u) };
    let d = q1 - q0;
    if d < 0.3 || a1 - a0 < 0.05 {
        return;
    }
    let s = (d * 0.5).clamp(0.3, 9.);
    let inset = (d * 0.06).min(0.7);
    let q = |j: i64| if j.rem_euclid(2) == 0 { q0 + inset } else { q1 - inset };
    let punkt = |lauf: f32, quer: f32| if liegend { [lauf, quer] } else { [quer, lauf] };
    let mut j = (a0 / s).floor() as i64;
    while (j as f32) * s < a1 {
        let (y0, y1) = (j as f32 * s, (j + 1) as f32 * s);
        let (p0, p1) = (q(j), q(j + 1));
        let at = |y: f32| p0 + (p1 - p0) * ((y - y0) / s);
        let (p, z) = (y0.max(a0), y1.min(a1));
        if z > p {
            b.line(punkt(p, at(p)), punkt(z, at(z)), if liegend { 0.35 } else { 0.55 }, c);
        }
        j += 1;
    }
}

impl Zellen {
    pub(super) fn neu(gewaehlt: Option<u32>) -> Self {
        Self { liste: Vec::new(), gewaehlt }
    }
    /// Füllt sofort. Die Linien folgen in `kanten`.
    pub(super) fn add(&mut self, b: &mut Bild, l: f32, r: f32, t: f32, u: f32, art: Art, wand: Option<u32>) {
        let (l, r) = (l.min(r), l.max(r));
        let (t, u) = (t.min(u), t.max(u));
        if r - l < 0.01 || u - t < 0.01 {
            return;
        }
        let z = Zelle { l, r, t, u, art, wand };
        let aktiv = wand.is_some() && wand == self.gewaehlt;
        fuellen(b, &z, aktiv);
        self.liste.push(z);
    }
    fn nachbar(&self, i: usize, x: f32, y: f32) -> Option<usize> {
        self.liste
            .iter()
            .enumerate()
            .find(|(j, z)| *j != i && z.enthaelt(x, y))
            .map(|(j, _)| j)
    }
    /// Kanten nach Nachbarschaft, gleiche Linienart zusammengefasst.
    pub(super) fn kanten(&self, b: &mut Bild) {
        #[cfg(test)]
        LETZTE.with(|l| *l.borrow_mut() = self.liste.clone());
        // Dünne Schichtgrenzen zuerst, die Schnittkante liegt darüber.
        let mut striche: Vec<([f32; 2], [f32; 2], f32, u32)> = Vec::new();
        for (i, z) in self.liste.iter().enumerate() {
            let aktiv = z.wand.is_some() && z.wand == self.gewaehlt;
            // Waagrechte Seiten: oben (−) und unten (+), dann senkrechte.
            for (waagrecht, lage, dir) in [
                (true, z.t, -1.),
                (true, z.u, 1.),
                (false, z.l, -1.),
                (false, z.r, 1.),
            ] {
                let (a, e) = if waagrecht { (z.l, z.r) } else { (z.t, z.u) };
                let mut stellen = vec![a, e];
                for o in &self.liste {
                    for s in if waagrecht { [o.l, o.r] } else { [o.t, o.u] } {
                        if s > a && s < e {
                            stellen.push(s);
                        }
                    }
                }
                stellen.sort_by(f32::total_cmp);
                stellen.dedup_by(|p, q| (*p - *q).abs() < 0.005);
                let mut lauf: Option<(f32, f32, f32, u32)> = None;
                let zeichne = |b: &mut Vec<_>, lauf: Option<(f32, f32, f32, u32)>| {
                    if let Some((p, q, w, c)) = lauf {
                        if waagrecht {
                            b.push(([p, lage], [q, lage], w, c));
                        } else {
                            b.push(([lage, p], [lage, q], w, c));
                        }
                    }
                };
                for paar in stellen.windows(2) {
                    let m = (paar[0] + paar[1]) * 0.5;
                    let (x, y) = if waagrecht { (m, lage + dir * PROBE) } else { (lage + dir * PROBE, m) };
                    let stil = match self.nachbar(i, x, y) {
                        None => Some(if aktiv { (GEWAEHLT, BLUE) } else { (KANTE, INK) }),
                        Some(j) if self.liste[j].art == z.art => None,
                        Some(j) if j > i => Some((SCHICHT, SUB)),
                        Some(_) => None,
                    };
                    match (stil, lauf) {
                        (Some((w, c)), Some((p, q, w0, c0))) if w == w0 && c == c0 && (q - paar[0]).abs() < 0.005 => {
                            lauf = Some((p, paar[1], w, c));
                        }
                        (Some((w, c)), _) => {
                            zeichne(&mut striche, lauf.take());
                            lauf = Some((paar[0], paar[1], w, c));
                        }
                        (None, _) => zeichne(&mut striche, lauf.take()),
                    }
                }
                zeichne(&mut striche, lauf);
            }
        }
        striche.sort_by(|p, q| p.2.total_cmp(&q.2));
        for (p, q, w, c) in striche {
            b.line(p, q, w, c);
        }
    }
}

fn fuellen(b: &mut Bild, z: &Zelle, aktiv: bool) {
    let (l, t, r, u) = (z.l, z.t, z.r, z.u);
    let farbe = match z.art {
        Art::Putz => 0xf6f2ec,
        Art::Daemmung | Art::Trittschall => WOOL,
        Art::Holzfaser => 0xf1dcae,
        Art::Kern(_) | Art::Beton => CORE,
        Art::Belag(c) => c,
        Art::Estrich => 0xe9e9e5,
        Art::Platte => 0xe5e1e8,
        Art::Schuettung => 0xe2d6bd,
    };
    b.rect(l, t, r - l, u - t, if aktiv { 0xc6f1f3 } else { farbe }, NONE, 0.);
    match z.art {
        Art::Daemmung | Art::Trittschall => zickzack(b, l, t, r, u, 0xa37c36),
        Art::Holzfaser => schraffur(b, l, t, r, u, 5., 0xb18a3d, true),
        Art::Kern(n) => {
            use crate::detail::material::System;
            let (step, c) = match n {
                0 => (6., 0x83969e),
                2 => (5., System::Clt.color()),
                3 => (9., System::SteelFrame.color()),
                _ => (7.5, System::TimberComposite.color()),
            };
            schraffur(b, l, t, r, u, step, c, true)
        }
        // Stahlbeton: Kreuzschraffur, ohne Zuschlagsymbole.
        Art::Beton => {
            schraffur(b, l, t, r, u, 11., 0x9cadb5, true);
            schraffur(b, l, t, r, u, 11., 0xb6c3c9, false);
        }
        Art::Estrich | Art::Belag(_) | Art::Putz | Art::Platte => {}
        Art::Schuettung => schraffur(b, l, t, r, u, 3., 0xc2ad86, false),
    }
}
