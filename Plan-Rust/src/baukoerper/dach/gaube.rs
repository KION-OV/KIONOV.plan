//! Schlepp- und Satteldachgaube als Öffnung in einer Dachfläche.
//!
//! Örtliche Koordinaten an der Traufkante: s entlang der Traufe, t waagerecht
//! ins Dach. Die Dachfläche steigt mit tan α, das Gaubendach mit tan β.
use super::flaechen::{innen, Flaeche};
use super::*;
use crate::baukoerper::{Face, Span};

pub(crate) struct Rahmen {
    a: Pt,
    u: Pt,
    m: Pt,
    pub s0: f64,
    pub s1: f64,
    pub t0: f64,
    /// Hinterkante der Öffnung.
    pub t1: f64,
    /// Traufhöhe der Gaube.
    pub e: f64,
    /// Firsthöhe der Satteldachgaube.
    pub r: f64,
    /// Bei der Satteldachgaube: Ende der waagerechten Gaubentraufe.
    pub te: f64,
    traufe: f64,
    ta: f64,
    tb: f64,
    sattel: bool,
}
impl Rahmen {
    pub fn punkt(&self, s: f64, t: f64) -> Pt {
        self.a + self.u * s + self.m * t
    }
    fn lokal(&self, p: Pt) -> (f64, f64) {
        let d = p - self.a;
        (d.x * self.u.x + d.y * self.u.y, d.x * self.m.x + d.y * self.m.y)
    }
    /// Dachfläche über dem Bezugsgeschoss.
    pub fn dach(&self, t: f64) -> f64 {
        self.traufe + self.ta * t
    }
    /// Gaubendach, ohne Rücksicht auf die Dachfläche.
    fn gaube(&self, s: f64, t: f64) -> f64 {
        if self.sattel {
            self.r - self.tb * (s - (self.s0 + self.s1) * 0.5).abs()
        } else {
            self.e + self.tb * (t - self.t0)
        }
    }
    /// Sichtbare Oberfläche innerhalb der Öffnung.
    pub fn oben(&self, p: Pt) -> f64 {
        let (s, t) = self.lokal(p);
        self.dach(t).max(self.gaube(s, t))
    }
    /// BIM-34: Gaubendach als ebene Stücke im Grundriss. Über jedem gilt die
    /// höhere aus diesem Stück und der Dachfläche.
    pub fn stuecke(&self) -> Vec<([Pt; 4], Ebene)> {
        let ebene = |c0: f64, cs: f64, ct: f64| {
            let g = self.u * cs + self.m * ct;
            Ebene { gx: g.x, gy: g.y, c: c0 - g.x * self.a.x - g.y * self.a.y }
        };
        let feld = |s0: f64, s1: f64| {
            [self.punkt(s0, self.t0), self.punkt(s1, self.t0), self.punkt(s1, self.t1), self.punkt(s0, self.t1)]
        };
        if !self.sattel {
            return vec![(feld(self.s0, self.s1), ebene(self.e - self.tb * self.t0, 0., self.tb))];
        }
        let m = (self.s0 + self.s1) * 0.5;
        vec![
            (feld(self.s0, m), ebene(self.r - self.tb * m, self.tb, 0.)),
            (feld(m, self.s1), ebene(self.r + self.tb * m, -self.tb, 0.)),
        ]
    }
    pub fn ecken(&self) -> [Pt; 4] {
        [
            self.punkt(self.s0, self.t0),
            self.punkt(self.s1, self.t0),
            self.punkt(self.s1, self.t1),
            self.punkt(self.s0, self.t1),
        ]
    }
}

impl Gaube {
    pub fn masse_pruefen(&self) -> R<()> {
        if !(0.6..=6.).contains(&self.breite)
            || !(0.5..=3.).contains(&self.hoehe)
            || !(3.0..=45.).contains(&self.neigung)
            || !(0.0..=20.).contains(&self.abstand)
            || !self.mitte.is_finite()
        {
            return Err(
                "Gaube: Breite 0,6 bis 6 m, Fronthöhe 0,5 bis 3 m, Gaubenneigung 3° bis 45° wählen."
                    .into(),
            );
        }
        Ok(())
    }
    pub fn rahmen(&self, d: &Dach) -> R<Rahmen> {
        let t = d.teile.get(self.teil).ok_or("Das Dachteil der Gaube fehlt.")?;
        if t.gebogen() {
            return Err("Auf dem gebogenen Tonnendach gibt es keine Gaube. Ein Dachfenster setzen.".into());
        }
        if t.kanten[t.basis(self.kante)] != Kante::Traufe || !t.dachkanten().contains(&self.kante) {
            return Err("Gauben sitzen in der Fläche einer Traufe.".into());
        }
        let (a, u, m) = t.innen_normale(self.kante);
        if u.x.abs().min(u.y.abs()) > 1e-9 {
            return Err("Gauben gehen nur an achsparallelen Traufen.".into());
        }
        let ta = t.neigung_von(self.kante).to_radians().tan();
        // Über einem Knick zählt der Abstand ab der Knicklinie.
        let traufe = d.traufe + t.beginn(self.kante).1;
        let tb = self.neigung.to_radians().tan();
        let t0 = self.abstand;
        let e = traufe + ta * t0 + self.hoehe;
        let sattel = self.art == Gaubenart::Sattel;
        let (s0, s1) = (self.mitte - self.breite * 0.5, self.mitte + self.breite * 0.5);
        let (t1, r, te) = if sattel {
            let r = e + tb * self.breite * 0.5;
            ((r - traufe) / ta, r, (e - traufe) / ta)
        } else {
            if ta - tb < 0.05 {
                return Err("Die Schleppgaube braucht eine flachere Neigung als das Dach.".into());
            }
            let t1 = t0 + self.hoehe / (ta - tb);
            (t1, e, t1)
        };
        Ok(Rahmen { a, u, m, s0, s1, t0, t1, e, r, te, traufe, ta, tb, sattel })
    }
    /// Öffnung als achsparalleles Rechteck.
    pub fn oeffnung(&self, d: &Dach) -> R<Cut> {
        let r = self.rahmen(d)?;
        let c = r.ecken();
        let mut cut = Cut::new(c[0], c[2]);
        cut.id = format!("{}-o", self.id);
        Ok(cut)
    }
    /// Index der Dachfläche, in der die Öffnung liegt.
    pub fn flaeche(&self, d: &Dach, f: &[Flaeche]) -> R<usize> {
        let c = self.oeffnung(d)?;
        f.iter()
            .position(|x| {
                x.teil == self.teil
                    && x.kante == self.kante
                    && innen(&x.ring, (c.lo + c.hi) * 0.5)
                    && crate::platte::loch_ok(&x.ring, c.lo, c.hi).is_ok()
            })
            .ok_or_else(|| format!("{} liegt nicht ganz in einer Dachfläche. Lage oder Breite ändern.", self.art.titel()))
    }
    /// Gaubendach, Front und Wangen als Dreiecke. `z` ist die Geschosshöhe.
    pub fn flaechen(&self, d: &Dach, z: f64) -> Vec<Face> {
        let Ok(r) = self.rahmen(d) else { return Vec::new() };
        let p = |s: f64, t: f64, h: f64| (r.punkt(s, t), z + h);
        let mut out = Vec::new();
        let mut tri = |a, b, c, color| out.push(Face { points: [a, b, c], color });
        let dach = [91, 96, 98];
        let wand = [223, 219, 207];
        let glas = [110, 166, 194];
        let (s0, s1, t0, t1) = (r.s0, r.s1, r.t0, r.t1);
        let h0 = r.dach(t0);
        // Front mit Fenster.
        let sm = (s0 + s1) * 0.5;
        let front_oben = |s: f64| if r.sattel { r.gaube(s, t0) } else { r.e };
        tri(p(s0, t0, h0), p(s1, t0, h0), p(s1, t0, front_oben(s1)), glas);
        tri(p(s0, t0, h0), p(s1, t0, front_oben(s1)), p(s0, t0, front_oben(s0)), glas);
        if r.sattel {
            tri(p(s0, t0, r.e), p(s1, t0, r.e), p(sm, t0, r.r), wand);
            // Wangen bis zur Gaubentraufe, dann Dachflächen bis zur Kehle.
            for s in [s0, s1] {
                tri(p(s, t0, h0), p(s, t0, r.e), p(s, r.te, r.e), wand);
                tri(p(s, t0, r.e), p(sm, t0, r.r), p(sm, t1, r.r), dach);
                tri(p(s, t0, r.e), p(sm, t1, r.r), p(s, r.te, r.e), dach);
                // Restfläche des Hauptdachs hinter der Kehle.
                tri(p(s, r.te, r.e), p(sm, t1, r.r), p(s, t1, r.dach(t1)), [112, 147, 162]);
            }
        } else {
            for s in [s0, s1] {
                tri(p(s, t0, h0), p(s, t0, r.e), p(s, t1, r.dach(t1)), wand);
            }
            tri(p(s0, t0, r.e), p(s1, t0, r.e), p(s1, t1, r.dach(t1)), dach);
            tri(p(s0, t0, r.e), p(s1, t1, r.dach(t1)), p(s0, t1, r.dach(t1)), dach);
        }
        out
    }
    /// Schnitt durch das Gaubendach entlang a → b.
    pub fn spans(&self, d: &Dach, z: f64, a: Pt, b: Pt, out: &mut Vec<Span>) {
        let Ok(r) = self.rahmen(d) else { return };
        let len = a.dist(b);
        if len < 1e-9 {
            return;
        }
        let dir = (b - a) * (1. / len);
        let ring = r.ecken();
        for (x0, x1) in crate::platte::strecken(&ring, a, b) {
            // Knickstellen: Gaubenfirst und Schnitt mit der Dachfläche.
            let mut xs = vec![x0, x1];
            let sa = r.lokal(a + dir * x0).0;
            let sb = r.lokal(a + dir * x1).0;
            let sm = (r.s0 + r.s1) * 0.5;
            if (sa - sm) * (sb - sm) < 0. {
                xs.push(x0 + (x1 - x0) * (sm - sa) / (sb - sa));
            }
            for k in 0..24 {
                // Feine Stützstellen für den Übergang zur Dachfläche.
                let x = x0 + (x1 - x0) * (k as f64 + 0.5) / 24.;
                let (s, t) = r.lokal(a + dir * x);
                if (r.dach(t) - r.gaube(s, t)).abs() < 0.02 {
                    xs.push(x)
                }
            }
            xs.sort_by(f64::total_cmp);
            xs.dedup_by(|u, v| (*u - *v).abs() < 1e-6);
            for w in xs.windows(2) {
                out.push(Span {
                    x0: w[0],
                    x1: w[1],
                    z0: z + r.oben(a + dir * w[0]),
                    z1: z + r.oben(a + dir * w[1]),
                    depth: 0.1,
                    base: None,
                    kind: BodyKind::Roof,
                    wall: false,
                });
            }
        }
    }
    /// Grundfläche des Hauptdachs hinter den beiden Kehlen der
    /// Satteldachgaube. Sie liegt in der rechteckigen Öffnung des
    /// Dachkörpers und bleibt trotzdem Hauptdach.
    pub fn rest(&self, d: &Dach) -> R<f64> {
        let r = self.rahmen(d)?;
        Ok(if r.sattel { 0.5 * (r.s1 - r.s0) * (r.t1 - r.te) } else { 0. })
    }
    /// Gaubendachfläche (wahr), Frontfläche und Wangenfläche in m².
    pub fn mengen(&self, d: &Dach) -> R<(f64, f64, f64)> {
        let r = self.rahmen(d)?;
        let b = r.s1 - r.s0;
        let cb = self.neigung.to_radians().cos();
        if r.sattel {
            let tief = r.t1 - r.t0;
            let flach = 2. * (b * 0.5 * tief - 0.5 * b * 0.5 * (r.t1 - r.te));
            let front = b * self.hoehe + 0.5 * b * (r.r - r.e);
            let wangen = 2. * 0.5 * (r.te - r.t0) * self.hoehe;
            Ok((flach / cb, front, wangen))
        } else {
            let tief = r.t1 - r.t0;
            Ok((b * tief / cb, b * self.hoehe, 2. * 0.5 * tief * self.hoehe))
        }
    }
}
