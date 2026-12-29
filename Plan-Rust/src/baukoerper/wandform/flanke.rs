//! BIM-48 · Wandseiten und Schichtgrenzen als Züge im Grundriss.
//!
//! Ein Zug folgt der Wandachse mit festem oder gleichmäßig wachsendem Abstand.
//! Vor und hinter der Wand läuft er in Richtung der Wandenden gerade weiter. An
//! einem Stoß schneiden sich die Züge beider Wände. Wandmodell, Raum und
//! Plattenkante benutzen dieselben Schnittpunkte.
use super::*;
pub(crate) use aufmass::integral;

fn cross(a: Pt, b: Pt) -> f64 {
    a.x * b.y - a.y * b.x
}
fn betrag(a: Pt) -> f64 {
    a.x.hypot(a.y)
}

/// Verlauf einer Wand im Grundriss mit ihrer Dicke und Neigung.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Lauf {
    axis: Axis,
    depths: [f64; 2],
    lean: f64,
    hoehe: f64,
}
impl Lauf {
    /// Gerade, lotrechte Wand zwischen zwei Punkten.
    pub fn gerade(a: Pt, b: Pt, dicke: f64) -> Self {
        let len = a.dist(b);
        let axis = Axis { a, b, direction: (b - a) * len.recip(), chord: len, length: len, curvature: 0., bow: 0. };
        Self { axis, depths: [dicke; 2], lean: 0., hoehe: f64::INFINITY }
    }
    /// Lauf einer Wand mit Bogen, Neigung oder Enddicke. `None` bei jeder
    /// anderen Wand.
    pub fn eigen(book: &Book, w: &Item) -> Option<Self> {
        let p = book.volumes.forms.0.get(&w.id)?;
        let ende = p.end_depth.unwrap_or(w.thick);
        if p.straight() && p.lean == 0. && (ende - w.thick).abs() <= EPS {
            return None;
        }
        let axis = Axis::new(w.a, w.b, p.bow).ok()?;
        Some(Self { axis, depths: [w.thick, ende], lean: p.lean, hoehe: w.height })
    }
    pub fn laenge(&self) -> f64 {
        self.axis.length
    }
    pub fn neigung(&self) -> f64 {
        self.lean
    }
    pub fn hoehe(&self) -> f64 {
        self.hoehe
    }
    pub fn gebogen(&self) -> bool {
        self.axis.curvature != 0.
    }
    /// Station zu einem Punkt auf der geraden Zeichenachse.
    pub fn station(&self, p: Pt) -> f64 {
        self.axis.fraction(p) * self.axis.length
    }
    /// Laufrichtung von A nach B an einer Station.
    pub fn richtung(&self, s: f64) -> Pt {
        let v = self.axis.station(s.clamp(0., self.axis.length)).1;
        Pt::new(v.y, -v.x)
    }
    /// Station und Abstand eines Punkts zur Achse, positiv nach innen.
    pub fn lage(&self, p: Pt) -> [f64; 2] {
        let l = self.axis.length;
        let k = self.axis.curvature;
        if k == 0. {
            let d = p - self.axis.a;
            return [dot(d, self.axis.direction), dot(d, flip(self.axis.direction))];
        }
        let (scheitel, v) = self.axis.station(0.5 * l);
        let t = Pt::new(v.y, -v.x);
        let r = (p - (scheitel - v * k.recip())) * k.signum();
        [dot(r, t).atan2(dot(r, v)) / k + 0.5 * l, (betrag(r) - k.abs().recip()) * k.signum()]
    }
    /// Wandseite: 0 rechts, 1 links der Planrichtung A nach B.
    pub fn seite(&self, q: f64) -> Flanke {
        Flanke { lauf: *self, lage: self.depths.map(|t| (q - 0.5) * t) }
    }
    /// Schichtgrenze in der Tiefe `d` ab Außenfläche. Außerhalb der Tragschicht
    /// `kern` behält jede Schicht ihre Dicke.
    pub fn grenze(&self, d: f64, kern: [f64; 2]) -> Flanke {
        let dicke = self.depths[0];
        let lage = self.depths.map(|t| {
            if d <= kern[0] + EPS {
                d - 0.5 * t
            } else if d >= kern[1] - EPS {
                0.5 * t - (dicke - d)
            } else {
                (d / dicke - 0.5) * t
            }
        });
        Flanke { lauf: *self, lage }
    }
    /// Zug mit festem Abstand zur Achse, positiv nach innen.
    pub fn abstand(&self, d: f64) -> Flanke {
        Flanke { lauf: *self, lage: [d; 2] }
    }
}

/// Ein Zug entlang der Wand.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Flanke {
    pub lauf: Lauf,
    /// Abstand zur Achse am Wandanfang und am Wandende.
    lage: [f64; 2],
}
impl Flanke {
    fn versatz(&self, s: f64, z: f64) -> f64 {
        let l = &self.lauf;
        // Über der Wandkrone bleibt die Flucht der Krone.
        mix(self.lage[0], self.lage[1], s / l.axis.length) + l.lean * z.min(l.hoehe)
    }
    pub fn ort(&self, s: f64, z: f64) -> Pt {
        let c = s.clamp(0., self.lauf.axis.length);
        let (p, v) = self.lauf.axis.station(c);
        let q = p + v * self.versatz(c, z);
        if c == s {
            q
        } else {
            q + Pt::new(v.y, -v.x) * (s - c)
        }
    }
    /// Ableitung von `ort` nach der Station.
    fn tangente(&self, s: f64, z: f64) -> Pt {
        let a = &self.lauf.axis;
        let c = s.clamp(0., a.length);
        let v = a.station(c).1;
        let t = Pt::new(v.y, -v.x);
        if c != s {
            return t;
        }
        t * (1. + a.curvature * self.versatz(c, z)) + v * ((self.lage[1] - self.lage[0]) / a.length)
    }
    /// Schnittpunkt zweier Züge in der Höhe `z`, gesucht ab den Stationen `s`
    /// und `t`. `None`, wenn sie fast gleich laufen oder sich nicht treffen.
    pub fn schnitt(&self, s: f64, n: &Self, t: f64, z: f64) -> Option<[f64; 2]> {
        let (mut s, mut t) = (s, t);
        for i in 0..60 {
            let d = n.ort(t, z) - self.ort(s, z);
            if betrag(d) < 1e-10 {
                return Some([s, t]);
            }
            let (u, v) = (self.tangente(s, z), n.tangente(t, z));
            let det = cross(u, v);
            if det.abs() < 0.02 * betrag(u) * betrag(v) {
                return None;
            }
            // An der Naht zwischen Bogen und Verlängerung kann der volle Schritt
            // pendeln. Der halbe Schritt beendet das.
            let f = if i < 20 { 1. } else { 0.5 };
            s += f * cross(d, v) / det;
            t += f * cross(d, u) / det;
        }
        None
    }
    /// Laufen beide Züge an diesen Stationen fast in einer Richtung?
    pub fn fluchtet(&self, s: f64, n: &Self, t: f64, z: f64) -> bool {
        let (u, v) = (self.tangente(s, z), n.tangente(t, z));
        cross(u, v).abs() < 0.02 * betrag(u) * betrag(v)
    }
    /// Fläche auf dieser Seite zur Fläche auf der Achse, mit der Neigung und in
    /// der Höhe `z`.
    pub fn dehnung(&self, z: f64) -> f64 {
        let l = &self.lauf;
        let steil = if z < l.hoehe { 1f64.hypot(l.lean) } else { 1. };
        (1. + l.axis.curvature * self.versatz(0.5 * l.axis.length, z)) * steil
    }
    /// Beide Enden in Laufrichtung und dazwischen die Nähte zwischen Wand und
    /// Verlängerung.
    fn abschnitte(&self, von: f64, bis: f64) -> Vec<f64> {
        let (lo, hi) = (von.min(bis), von.max(bis));
        let mut out = vec![lo];
        if self.lauf.gebogen() || self.lage[0] != self.lage[1] {
            out.extend([0., self.lauf.axis.length].into_iter().filter(|x| *x > lo + 1e-9 && *x < hi - 1e-9));
        }
        out.push(hi);
        if bis < von {
            out.reverse();
        }
        out
    }
    /// Länge des Zugs in der Höhe `z`.
    pub fn strecke(&self, von: f64, bis: f64, z: f64) -> f64 {
        self.laengs(von, bis, |s| betrag(self.tangente(s, z)))
    }
    /// Wandfläche je Meter Höhe in der Höhe `z`, in der Neigung gemessen.
    pub fn mantel(&self, von: f64, bis: f64, z: f64) -> f64 {
        let l = self.lauf;
        let steil = if z < l.hoehe { 1f64.hypot(l.lean) } else { 1. };
        self.laengs(von, bis, |s| {
            // Nur der Anteil in Laufrichtung steht quer zur Neigung.
            let (t, u) = (self.tangente(s, z), l.richtung(s));
            (dot(t, u) * steil).hypot(cross(t, u))
        })
    }
    fn laengs(&self, von: f64, bis: f64, wert: impl Fn(f64) -> f64) -> f64 {
        let k = self.lauf.axis.curvature;
        self.abschnitte(von.min(bis), von.max(bis)).windows(2).map(|w| aufmass::sections(w[0], w[1], k, &wert)).sum()
    }
    /// Punkte des Zugs mit beiden Enden. Die Zwischenpunkte eines Bogens liegen
    /// so weit neben ihm, dass der Sehnenzug dieselbe Fläche einschließt.
    pub fn punkte(&self, von: f64, bis: f64, z: f64, tol: f64) -> Vec<Pt> {
        let l = self.lauf.axis.length;
        let mut out = vec![self.ort(von, z)];
        for w in self.abschnitte(von, bis).windows(2) {
            let (a, b) = (w[0], w[1]);
            let bogen = self.lauf.gebogen() && a.min(b) > -1e-9 && a.max(b) < l + 1e-9;
            let n = if bogen { self.teile((b - a).abs(), tol) } else { 1 };
            out.extend(self.kette(a, b, z, n, tol).into_iter().skip(1));
        }
        out
    }
    /// `n` Sehnen zwischen zwei Stationen im Bogen.
    pub fn kette(&self, a: f64, b: f64, z: f64, n: usize, tol: f64) -> Vec<Pt> {
        let mut out = vec![self.ort(a, z)];
        if n > 1 {
            out.extend(self.zwischen(a, b, z, n, tol));
        }
        out.push(self.ort(b, z));
        out
    }
    fn zwischen(&self, a: f64, b: f64, z: f64, n: usize, tol: f64) -> Vec<Pt> {
        let axis = &self.lauf.axis;
        let anfang = self.ort(a, z);
        let s = |i: usize| mix(a, b, i as f64 / n as f64);
        let kette: Vec<Pt> = (0..=n).map(|i| self.ort(s(i), z) - anfang).collect();
        let quer: Vec<Pt> =
            (0..=n).map(|i| if i == 0 || i == n { Pt::default() } else { axis.station(s(i)).1 }).collect();
        // Doppelte Fläche zur Verschiebung e der Zwischenpunkte: f0 + f1·e + f2·e².
        let soll = (b - a).signum()
            * aufmass::sections(a.min(b), a.max(b), axis.curvature, |s| {
                cross(self.ort(s, z) - anfang, self.tangente(s, z))
            });
        let summe = |x: &[Pt], y: &[Pt]| (0..n).map(|i| cross(x[i], y[i + 1])).sum::<f64>();
        let (f0, f2) = (summe(&kette, &kette) - soll, summe(&quer, &quer));
        let f1 = summe(&kette, &quer) + summe(&quer, &kette);
        let mut e = 0.;
        for _ in 0..6 {
            let steigung = f1 + 2. * f2 * e;
            if steigung.abs() < 1e-12 {
                break;
            }
            e -= (f0 + e * (f1 + e * f2)) / steigung;
        }
        if !(e.abs() < 4. * tol) {
            e = 0.;
        }
        (1..n).map(|i| anfang + kette[i] + quer[i] * e).collect()
    }
    /// Anzahl der Sehnen, damit der Stich höchstens `tol` beträgt.
    pub fn teile(&self, laenge: f64, tol: f64) -> usize {
        let l = &self.lauf;
        let k = l.axis.curvature.abs();
        if k == 0. {
            return 1;
        }
        let weit = self.lage[0].abs().max(self.lage[1].abs()) + l.lean.abs() * l.hoehe.min(100.);
        let schritt = (8. * tol / (k * (1. + k * weit))).sqrt();
        ((laenge / schritt).ceil() as usize).clamp(1, 2000)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn nah(a: f64, b: f64, e: f64) {
        assert!((a - b).abs() <= e, "Soll {b}, ist {a}");
    }
    fn bogen(stich: f64) -> Lauf {
        let axis = Axis::new(Pt::new(0., 0.), Pt::new(6., 0.), stich).unwrap();
        Lauf { axis, depths: [0.3; 2], lean: 0., hoehe: 2.5 }
    }

    /// Kreis um (3; 4) mit r = 4,85 m trifft x = 0,15 bei y = 4 − √(4,85² − 2,85²).
    #[test]
    fn innenseite_trifft_die_nachbarwand_auf_dem_kreis() {
        let innen = bogen(-1.).seite(1.);
        let nachbar = Lauf::gerade(Pt::new(0., 5.), Pt::new(0., 0.), 0.3).seite(1.);
        let [s, t] = innen.schnitt(0., &nachbar, 5., 0.).unwrap();
        let p = innen.ort(s, 0.);
        nah(p.x, 0.15, 1e-9);
        nah(p.y, 4. - 15.4f64.sqrt(), 1e-9);
        nah(nachbar.ort(t, 0.).dist(p), 0., 1e-9);
        // Parallele Züge haben keinen Schnittpunkt.
        assert!(nachbar.schnitt(0., &nachbar.lauf.seite(0.), 0., 0.).is_none());
    }

    /// Der Sehnenzug umschließt den Kreisabschnitt r²·asin(c/2r) − c/2·√(r² − c²/4).
    #[test]
    fn sehnenzug_ist_flaechentreu() {
        for (stich, r) in [(-1., 5f64), (1., 5.)] {
            let l = bogen(stich);
            let achse = l.abstand(0.);
            let p = achse.punkte(0., l.laenge(), 0., 0.001);
            assert!(p.len() > 10);
            let doppelt: f64 = (0..p.len()).map(|i| cross(p[i], p[(i + 1) % p.len()])).sum();
            nah(0.5 * doppelt.abs(), r * r * 0.6f64.asin() - 3. * 4., 1e-9);
            nah(achse.strecke(0., l.laenge(), 0.), 10. * 0.6f64.asin(), 1e-9);
            // Rückwärts dieselben Punkte.
            let q = achse.punkte(l.laenge(), 0., 0., 0.001);
            assert!(p.iter().zip(q.iter().rev()).all(|(a, b)| a.dist(*b) < 1e-9));
        }
    }

    #[test]
    fn lage_ist_die_umkehrung_von_ort() {
        for stich in [-1., 0., 1.] {
            let l = bogen(stich);
            for (s, d) in [(0.5, 0.1), (3., -0.15), (5.5, 0.)] {
                let [a, b] = l.lage(l.abstand(d).ort(s, 0.));
                nah(a, s, 1e-9);
                nah(b, d, 1e-9);
            }
        }
    }
}
