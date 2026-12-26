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
    // BIM-04: Holzbalken und Beplankung der Holzbalkendecke.
    Holz,
    Holzwerkstoff,
    // BIM-21: Dachschichten aus dem Dachtyp von BIM-13.
    Deckung,
    Luft,
    Abdichtung,
    // BIM-23: Begrünung auf der Dachhaut.
    Substrat,
    Kies,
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
    /// BIM-21: Geneigte Ober- und Unterkante. `t` und `u` gelten bei `l`,
    /// bei `r` liegen die Kanten um `st` bzw. `su` tiefer. Null für Rechtecke.
    pub st: f32,
    pub su: f32,
}
impl Zelle {
    pub(crate) fn oben(&self, x: f32) -> f32 {
        self.t + self.st * self.anteil(x)
    }
    pub(crate) fn unten(&self, x: f32) -> f32 {
        self.u + self.su * self.anteil(x)
    }
    fn anteil(&self, x: f32) -> f32 {
        if self.r - self.l > 1e-6 { (x - self.l) / (self.r - self.l) } else { 0. }
    }
    pub(crate) fn schraeg(&self) -> bool {
        self.st.abs() > 1e-4 || self.su.abs() > 1e-4
    }
    fn enthaelt(&self, x: f32, y: f32) -> bool {
        x > self.l && x < self.r && y > self.oben(x) && y < self.unten(x)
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
    /// BIM-21: Blattlagen, an denen die Schnittlinie im Bauteil endet. Dort
    /// steht statt der Schnittkante eine Bruchlinie.
    pub bruch: Vec<f32>,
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
        Self { liste: Vec::new(), gewaehlt, bruch: Vec::new() }
    }
    /// Füllt sofort. Die Linien folgen in `kanten`.
    pub(super) fn add(&mut self, b: &mut Bild, l: f32, r: f32, t: f32, u: f32, art: Art, wand: Option<u32>) {
        let (l, r) = (l.min(r), l.max(r));
        let (t, u) = (t.min(u), t.max(u));
        if r - l < 0.01 || u - t < 0.01 {
            return;
        }
        let z = Zelle { l, r, t, u, art, wand, st: 0., su: 0. };
        let aktiv = wand.is_some() && wand == self.gewaehlt;
        fuellen(b, &z, aktiv);
        self.liste.push(z);
    }
    /// BIM-21: Zelle mit senkrechten Seiten und geneigter Ober- und
    /// Unterkante, etwa eine Dachschicht oder ein Wandkopf unter dem Dach.
    /// `oben` und `unten` gelten bei `l` und `r`.
    pub(super) fn schraeg(&mut self, b: &mut Bild, l: f32, r: f32, oben: [f32; 2], unten: [f32; 2], art: Art, wand: Option<u32>) {
        if r - l < 0.01 || (unten[0] - oben[0] < 0.01 && unten[1] - oben[1] < 0.01) {
            return;
        }
        let z = Zelle { l, r, t: oben[0], u: unten[0], art, wand, st: oben[1] - oben[0], su: unten[1] - unten[0] };
        let aktiv = wand.is_some() && wand == self.gewaehlt;
        fuellen(b, &z, aktiv);
        self.liste.push(z);
    }
    /// BIM-21: Ein geneigter Körper wie die Dachfläche schneidet die schon
    /// abgelegten Zellen. Was er überdeckt, entfällt; darüber und darunter
    /// bleiben geneigte Restzellen. Die Füllung darunter übermalt der Körper.
    /// `koerper`: Blattlage links und rechts, Ober- und Unterkante dort.
    pub(super) fn ausschneiden(&mut self, koerper: &[([f32; 2], [f32; 2], [f32; 2])]) {
        for &(x, oben, unten) in koerper {
            let gerade = |y: [f32; 2]| move |q: f32| y[0] + (y[1] - y[0]) * (q - x[0]) / (x[1] - x[0]).max(1e-6);
            let (ko, ku) = (gerade(oben), gerade(unten));
            let mut neu = Vec::with_capacity(self.liste.len());
            for c in std::mem::take(&mut self.liste) {
                let (a, e) = (c.l.max(x[0]), c.r.min(x[1]));
                if e - a < 0.01 {
                    neu.push(c);
                    continue;
                }
                // Stützstellen: Zellgrenzen, Körpergrenzen und Kreuzungen der Kanten.
                let mut xs = vec![c.l, a, e, c.r];
                for f in [&ko as &dyn Fn(f32) -> f32, &ku] {
                    for g in [&(|q| c.oben(q)) as &dyn Fn(f32) -> f32, &|q| c.unten(q)] {
                        let (d0, d1) = (f(a) - g(a), f(e) - g(e));
                        if d0 * d1 < 0. {
                            xs.push(a + (e - a) * d0 / (d0 - d1));
                        }
                    }
                }
                xs.sort_by(f32::total_cmp);
                xs.dedup_by(|p, q| (*p - *q).abs() < 0.005);
                for w in xs.windows(2) {
                    let (s, t) = (w[0], w[1]);
                    if t - s < 0.01 {
                        continue;
                    }
                    let teil = |o: &dyn Fn(f32) -> f32, u: &dyn Fn(f32) -> f32| Zelle {
                        l: s,
                        r: t,
                        t: o(s),
                        u: u(s),
                        st: o(t) - o(s),
                        su: u(t) - u(s),
                        ..c
                    };
                    let m = (s + t) * 0.5;
                    if m <= a || m >= e {
                        neu.push(teil(&|q| c.oben(q), &|q| c.unten(q)));
                        continue;
                    }
                    // Oberhalb der Körperoberkante und unterhalb der Unterkante.
                    if ko(m) - c.oben(m) > 0.01 {
                        neu.push(teil(&|q| c.oben(q), &|q| c.unten(q).min(ko(q))));
                    }
                    if c.unten(m) - ku(m) > 0.01 {
                        neu.push(teil(&|q| c.oben(q).max(ku(q)), &|q| c.unten(q)));
                    }
                }
            }
            self.liste = neu;
        }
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
        // Offene Enden an der Bruchstelle: senkrechte Strecken je Blattlage.
        let mut offen: Vec<(f32, f32, f32)> = Vec::new();
        for (i, z) in self.liste.iter().enumerate() {
            let aktiv = z.wand.is_some() && z.wand == self.gewaehlt;
            // Waagrechte Seiten: oben (−) und unten (+), dann senkrechte.
            // Bei geneigten Zellen folgen die waagrechten Seiten der Kante.
            for (waagrecht, lage, dir) in [
                (true, z.t, -1.),
                (true, z.u, 1.),
                (false, z.l, -1.),
                (false, z.r, 1.),
            ] {
                let kante = |x: f32| if dir < 0. { z.oben(x) } else { z.unten(x) };
                let (a, e) = if waagrecht { (z.l, z.r) } else { (z.oben(lage), z.unten(lage)) };
                let mut stellen = vec![a, e];
                for o in &self.liste {
                    if !waagrecht && (o.l > lage + 0.005 || o.r < lage - 0.005) {
                        continue;
                    }
                    let x = lage.clamp(o.l, o.r);
                    for s in if waagrecht { [o.l, o.r] } else { [o.oben(x), o.unten(x)] } {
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
                            b.push(([p, kante(p)], [q, kante(q)], w, c));
                        } else {
                            b.push(([lage, p], [lage, q], w, c));
                        }
                    }
                };
                let bruch = !waagrecht && self.bruch.iter().any(|x| (x - lage).abs() < 0.05);
                for paar in stellen.windows(2) {
                    let m = (paar[0] + paar[1]) * 0.5;
                    let (x, y) = if waagrecht { (m, kante(m) + dir * PROBE) } else { (lage + dir * PROBE, m) };
                    let stil = match self.nachbar(i, x, y) {
                        // Am Ende der Schnittlinie läuft das Bauteil weiter.
                        None if bruch => {
                            offen.push((lage, paar[0], paar[1]));
                            None
                        }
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
        for (mut p, mut q, w, c) in striche {
            // Kräftige Kanten mit halber Strichbreite Überstand, damit
            // Außenecken geschlossen sind (eckiges Linienende).
            if w >= KANTE {
                let (dx, dy) = (q[0] - p[0], q[1] - p[1]);
                let n = (dx * dx + dy * dy).sqrt();
                if n > 1e-4 {
                    let (ex, ey) = (dx / n * w * 0.5, dy / n * w * 0.5);
                    p = [p[0] - ex, p[1] - ey];
                    q = [q[0] + ex, q[1] + ey];
                }
            }
            b.line(p, q, w, c);
        }
        bruchlinien(b, offen);
    }
}

/// Bruchlinie nach DIN ISO 128-2 als schmale Linie mit Knick: je
/// zusammenhängendem offenen Bauteilende ein Strich, der etwas über die
/// Kanten hinausragt.
fn bruchlinien(b: &mut Bild, mut offen: Vec<(f32, f32, f32)>) {
    offen.sort_by(|p, q| p.0.total_cmp(&q.0).then(p.1.total_cmp(&q.1)));
    let mut gruppen: Vec<(f32, f32, f32)> = Vec::new();
    for (x, a, e) in offen {
        match gruppen.last_mut() {
            Some(g) if (g.0 - x).abs() < 0.05 && a <= g.2 + 0.05 => g.2 = g.2.max(e),
            _ => gruppen.push((x, a, e)),
        }
    }
    for (x, a, e) in gruppen {
        let m = (a + e) * 0.5;
        let h = ((e - a) * 0.22).clamp(0.6, 3.);
        let w = (h * 0.9).max(1.2);
        let punkte = [
            [x, a - 2.],
            [x, m - h],
            [x + w, m - h * 0.35],
            [x - w, m + h * 0.35],
            [x, m + h],
            [x, e + 2.],
        ];
        for p in punkte.windows(2) {
            b.line(p[0], p[1], 0.35, INK);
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
        Art::Holz => 0xe8c48c,
        Art::Holzwerkstoff => 0xefd9ad,
        // BIM-21: Dachdeckung, belüftete Ebene, Abdichtung und Dampfsperre.
        Art::Deckung => 0xc9b29c,
        Art::Luft => 0xf8f6f1,
        Art::Abdichtung => 0x4a5860,
        Art::Substrat => 0xa98a68,
        Art::Kies => 0xd3cdbf,
    };
    if z.schraeg() {
        return fuellen_schraeg(b, z, if aktiv { 0xc6f1f3 } else { farbe });
    }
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
        // Vollholz im Schnitt: Kreuzschraffur in Holzfarbe.
        Art::Holz => {
            schraffur(b, l, t, r, u, 4., 0xa8743a, true);
            schraffur(b, l, t, r, u, 8., 0xbf8f55, false);
        }
        Art::Holzwerkstoff => schraffur(b, l, t, r, u, 2.5, 0xbf8f55, false),
        Art::Substrat => schraffur(b, l, t, r, u, 3., 0x7a5f43, false),
        Art::Kies => schraffur(b, l, t, r, u, 3., 0xa59d89, true),
        Art::Deckung | Art::Luft | Art::Abdichtung => {}
    }
}

/// BIM-21: Geneigte Zelle. Füllung als Viereck, Schraffur an den Umriss
/// gekappt, Dämmsignatur entlang der Neigung. Die Phase bleibt auf dem Blatt.
fn fuellen_schraeg(b: &mut Bild, z: &Zelle, farbe: u32) {
    let q = [[z.l, z.t], [z.r, z.t + z.st], [z.r, z.u + z.su], [z.l, z.u]];
    b.poly(&q, farbe, NONE, 0.);
    let mut s = |step: f32, c: u32, steigend: bool| schraffur_in(b, &q, step, c, steigend);
    match z.art {
        // Stehende Schicht, etwa ein Wandkopf unter dem Dach: senkrechtes
        // Zickzack wie in der Wand. Über die geneigte Kante ragende Teile
        // liegen unter dem Dach, das danach gezeichnet wird.
        Art::Daemmung | Art::Trittschall if z.u - z.t > z.r - z.l => {
            zickzack(b, z.l, z.t.min(z.t + z.st), z.r, z.u.max(z.u + z.su), 0xa37c36)
        }
        Art::Daemmung | Art::Trittschall => zickzack_schraeg(b, z, 0xa37c36),
        Art::Holzfaser => s(5., 0xb18a3d, true),
        Art::Kern(n) => {
            use crate::detail::material::System;
            let (step, c) = match n {
                0 => (6., 0x83969e),
                2 => (5., System::Clt.color()),
                3 => (9., System::SteelFrame.color()),
                _ => (7.5, System::TimberComposite.color()),
            };
            s(step, c, true)
        }
        Art::Beton => {
            s(11., 0x9cadb5, true);
            s(11., 0xb6c3c9, false);
        }
        Art::Substrat => s(3., 0x7a5f43, false),
        Art::Kies => s(3., 0xa59d89, true),
        // Übrige Schichten ohne Signatur in der Neigung.
        _ => {}
    }
}

/// Schraffur in Blattphase (x ± y = n · Teilung), an ein konvexes Viereck
/// gekappt.
fn schraffur_in(b: &mut Bild, q: &[[f32; 2]; 4], step: f32, c: u32, steigend: bool) {
    let wert = |p: [f32; 2]| if steigend { p[0] + p[1] } else { p[0] - p[1] };
    let (lo, hi) = q.iter().fold((f32::MAX, f32::MIN), |(a, e), p| (a.min(wert(*p)), e.max(wert(*p))));
    // Richtung der Linie und Umlaufsinn des Vierecks.
    let dir = if steigend { [1., -1.] } else { [1., 1.] };
    let umlauf: f32 = (0..4).map(|i| q[i][0] * q[(i + 1) % 4][1] - q[(i + 1) % 4][0] * q[i][1]).sum();
    let mut k = (lo / step).ceil();
    while k * step < hi {
        let start = [k * step, 0.];
        // Cyrus-Beck gegen die vier Kanten.
        let (mut t0, mut t1) = (f32::MIN, f32::MAX);
        for i in 0..4 {
            let (p, n) = (q[i], q[(i + 1) % 4]);
            let e = [n[0] - p[0], n[1] - p[1]];
            let innen = if umlauf > 0. { [-e[1], e[0]] } else { [e[1], -e[0]] };
            let den = innen[0] * dir[0] + innen[1] * dir[1];
            let num = innen[0] * (start[0] - p[0]) + innen[1] * (start[1] - p[1]);
            if den.abs() < 1e-9 {
                if num < 0. {
                    t0 = f32::MAX;
                }
                continue;
            }
            let t = -num / den;
            if den > 0. {
                t0 = t0.max(t)
            } else {
                t1 = t1.min(t)
            }
        }
        if t1 - t0 > 0.01 {
            let at = |t: f32| [start[0] + dir[0] * t, start[1] + dir[1] * t];
            b.line(at(t0), at(t1), 0.4, c);
        }
        k += 1.;
    }
}

/// Dämmsignatur einer geneigten, liegenden Schicht: Zickzack entlang der
/// Neigung zwischen Ober- und Unterkante, Knoten in fester Blattteilung.
fn zickzack_schraeg(b: &mut Bild, z: &Zelle, c: u32) {
    let d = ((z.u - z.t) + (z.u + z.su - z.t - z.st)) * 0.5;
    if d < 0.3 || z.r - z.l < 0.05 {
        return;
    }
    let s = (d * 0.5).clamp(0.3, 9.);
    let inset = (d * 0.06).min(0.7);
    let y = |j: i64, x: f32| if j.rem_euclid(2) == 0 { z.oben(x) + inset } else { z.unten(x) - inset };
    let mut j = (z.l / s).floor() as i64;
    while (j as f32) * s < z.r {
        let (x0, x1) = (j as f32 * s, (j + 1) as f32 * s);
        let (a, e) = (y(j, x0), y(j + 1, x1));
        let p = |x: f32| [x, a + (e - a) * (x - x0) / s];
        let (von, bis) = (x0.max(z.l), x1.min(z.r));
        if bis > von {
            b.line(p(von), p(bis), 0.4, c);
        }
        j += 1;
    }
}
