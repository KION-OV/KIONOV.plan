//! Gezielte Auswahl auf einem karierten Blatt. Vier tatsächlich vorhandene
//! Wandstriche begrenzen den Raum. Die Rechenlinie folgt dem Strich und
//! nicht dem Raster. Unterbrechungen bleiben als Frage an den Anwender.
use super::*;

struct Blatt<'a> {
    bits: &'a [bool],
    groesse: [usize; 2],
    karo: Karo,
    baender: [Vec<Band>; 2],
}
#[derive(Clone, Debug)]
struct Seite {
    start: f64,
    steigung: f64,
    anteil: f64,
    breite: f64,
    offen: Option<[f64; 2]>,
}
impl Seite {
    fn ort(&self, v: f64) -> f64 {
        self.start + self.steigung * v
    }
    fn ecke(&self, quer: &Self) -> P {
        let x = (self.start + self.steigung * quer.start) / (1. - self.steigung * quer.steigung);
        [x, quer.ort(x)]
    }
}
impl Blatt<'_> {
    fn strich(&self, k: usize, v: usize, mitte: f64, r: usize) -> Option<(f64, f64)> {
        let m = mitte.round() as usize;
        let mut summe = 0;
        let mut n = 0;
        for q in m.saturating_sub(r)..=(m + r).min(self.groesse[k] - 1) {
            let i = if k == 0 {
                v * self.groesse[0] + q
            } else {
                q * self.groesse[0] + v
            };
            if self.bits[i] {
                n += 1;
                summe += q;
            }
        }
        (n > 0).then(|| (summe as f64 / n as f64, n as f64))
    }
    fn seite(&self, k: usize, b: Band, grenzen: [f64; 2]) -> Option<Seite> {
        let schritt = self.karo.schritt[1 - k];
        let von = grenzen[0].round() as usize;
        let bis = (grenzen[1].round() as usize).min(self.groesse[1 - k] - 1);
        if bis <= von + 8 || b.hi.min(grenzen[1]) - b.lo.max(grenzen[0]) < 0.36 * (bis - von) as f64
        {
            return None;
        }
        let grob = (0.20 * self.karo.schritt[k]).round().clamp(3., 7.) as usize;
        let fein = (0.08 * self.karo.schritt[k]).round().clamp(1., 3.) as usize;
        let l = (bis - von + 1) as f64;
        let (mut sy, mut sx, mut syx, mut syy, mut n) = (0., 0., 0., 0., 0.);
        for v in von..=bis {
            if let Some((x, _)) = self.strich(k, v, b.u, grob) {
                let y = v as f64;
                sy += y;
                sx += x;
                syy += y * y;
                syx += x * y;
                n += 1.;
            }
        }
        if n < l * 0.39 || n < 8. {
            return None;
        }
        let steigung = (syx - sy * sx / n) / (syy - sy * sy / n);
        if !steigung.is_finite() || steigung.abs() > 0.098 {
            return None;
        }
        let mut s = Seite {
            start: (sx - steigung * sy) / n,
            steigung,
            anteil: 0.,
            breite: 0.,
            offen: None,
        };
        let mut unterbrechungen: Vec<(usize, usize)> = Vec::new();
        let mut menge = 0.0_f64;
        let mut dicke = 0.;
        for v in von..=bis {
            if let Some((_, n)) = self.strich(k, v, s.ort(v as f64), fein) {
                menge += 1.;
                dicke += n;
            } else if let Some((_, ende)) = unterbrechungen.last_mut().filter(|(_, e)| v <= *e + 3)
            {
                *ende = v;
            } else {
                unterbrechungen.push((v, v));
            }
        }
        s.anteil = menge / l;
        s.breite = dicke / menge.max(1.);
        if s.anteil < 0.38 {
            return None;
        }
        for (i, j) in unterbrechungen {
            let laenge = (j - i + 1) as f64;
            if laenge < (schritt * 0.28).max(4.) {
                continue;
            }
            if laenge > 3.6 * schritt || laenge > 0.61 * l || s.offen.is_some() {
                return None;
            }
            s.offen = Some([i as f64 - 0.5, j as f64 + 0.5]);
        }
        if s.anteil < 0.86 && s.offen.is_none() {
            return None;
        }
        Some(s)
    }
    fn paare(&self, k: usize, p: P) -> Vec<[Band; 2]> {
        let einheit = self.karo.schritt[k];
        let richtung = |links: bool| {
            let mut achsen = self.baender[k]
                .iter()
                .copied()
                .filter(|b| {
                    (b.u < p[k]) == links
                        && (p[k] - b.u).abs() > 1.5
                        && b.reaches(p[1 - k], 2.65 * self.karo.schritt[1 - k])
                        && b.hi - b.lo > self.karo.schritt[1 - k] * 1.45
                })
                .collect::<Vec<_>>();
            achsen.sort_by(|a, b| (a.u - p[k]).abs().total_cmp(&(b.u - p[k]).abs()));
            achsen.dedup_by(|a, b| (a.u - b.u).abs() < 0.22 * einheit);
            achsen.truncate(6);
            achsen
        };
        let re = richtung(false);
        let mut achsen = Vec::new();
        for a in richtung(true) {
            for &b in &re {
                if b.u - a.u > 2.14 * einheit {
                    achsen.push([a, b]);
                }
            }
        }
        achsen.sort_by(|a, b| (a[1].u - a[0].u).total_cmp(&(b[1].u - b[0].u)));
        achsen
    }
    fn kontur(&self, p: P, einzeln: bool) -> Option<Lines> {
        let x = self.paare(0, p);
        let y = self.paare(1, p);
        let mut beste = None;
        let mut klein = f64::INFINITY;
        let mut cache = std::collections::BTreeMap::new();
        // Eine Seite wird von mehreren Rechteckkandidaten geteilt.
        let mut wand = |k, b: Band, [lo, hi]: [Band; 2]| {
            let key = (
                k,
                b.u.to_bits(),
                b.lo.to_bits(),
                b.hi.to_bits(),
                lo.u.to_bits(),
                hi.u.to_bits(),
            );
            cache
                .entry(key)
                .or_insert_with(|| self.seite(k, b, [lo.u, hi.u]))
                .clone()
        };
        for &[li, re] in &x {
            for &[ob, un] in &y {
                let flaeche = (re.u - li.u) * (un.u - ob.u);
                if flaeche >= klein {
                    break;
                }
                if !einzeln && flaeche < 0.24 * (self.groesse[0] * self.groesse[1]) as f64 {
                    continue;
                }
                let Some(links) = wand(0, li, [ob, un]) else {
                    continue;
                };
                let Some(rechts) = wand(0, re, [ob, un]) else {
                    continue;
                };
                let Some(oben) = wand(1, ob, [li, re]) else {
                    continue;
                };
                let Some(unten) = wand(1, un, [li, re]) else {
                    continue;
                };
                let seiten = [&oben, &rechts, &unten, &links];
                if seiten.iter().map(|s| s.anteil).sum::<f64>() < 3.19
                    || seiten.iter().map(|s| s.breite).sum::<f64>() < 5.4
                    || seiten.iter().filter(|s| s.offen.is_some()).count() > 2
                {
                    continue;
                }
                let ring = vec![
                    links.ecke(&oben),
                    rechts.ecke(&oben),
                    rechts.ecke(&unten),
                    links.ecke(&unten),
                ];
                if p[0] <= links.ort(p[1])
                    || p[0] >= rechts.ort(p[1])
                    || p[1] <= oben.ort(p[0])
                    || p[1] >= unten.ort(p[0])
                    || ring
                        .iter()
                        .any(|q| (0..2).any(|k| q[k] < 1. || q[k] >= self.groesse[k] as f64 - 1.))
                {
                    continue;
                }
                // Beim ganzen Blatt schützt zusätzliche Geometrie vor der
                // stillen Auswahl eines Raums oder eines Ausschnitts.
                let achsen = [[li.u, re.u], [ob.u, un.u]];
                let noch_wand = (0..2).any(|k| {
                    let [a, b] = achsen[k];
                    let [lo, hi] = achsen[1 - k];
                    let abstand = self.karo.schritt[k] * 0.55;
                    self.baender[k].iter().any(|&u| {
                        if !einzeln
                            && u.hi - u.lo > 4. * self.karo.schritt[1 - k]
                            && (u.u < a - 3. * abstand
                                || u.u > b + 3. * abstand
                                || u.lo < lo - 4. * abstand
                                || u.hi > hi + 4. * abstand)
                        {
                            return true;
                        }
                        if u.u <= a + abstand
                            || u.u >= b - abstand
                            || u.hi.min(hi) - u.lo.max(lo) < 0.76 * (hi - lo)
                        {
                            return false;
                        }
                        self.seite(k, u, [lo, hi])
                            .is_some_and(|s| s.breite >= 1.55 && s.anteil > 0.74)
                    })
                });
                if noch_wand {
                    continue;
                }
                let mut luecken = Vec::new();
                for (i, s) in seiten.iter().enumerate() {
                    if let Some(grenzen) = s.offen {
                        let e = [ring[i], ring[(i + 1) % 4]];
                        let stelle = grenzen.map(|t| {
                            project(
                                e,
                                if i % 2 == 0 {
                                    [t, s.ort(t)]
                                } else {
                                    [s.ort(t), t]
                                },
                            )
                            .0
                        });
                        if dist(stelle[0], stelle[1]) > 2. {
                            luecken.push(stelle);
                        }
                    }
                }
                klein = flaeche;
                beste = Some(Lines {
                    ring,
                    luecken,
                    ..Default::default()
                });
            }
        }
        beste
    }
}

impl Karo {
    pub(in crate::entwurf::linien) fn raum(
        self,
        maske: &[bool],
        w: usize,
        h: usize,
        wahl: Option<P>,
    ) -> Option<Lines> {
        let teil = self.schritt[0].min(self.schritt[1]);
        let d = (teil * 11.).clamp(128., w.min(h) as f64);
        let baender = [bands(maske, w, h, true, d), bands(maske, w, h, false, d)];
        let blatt = Blatt {
            bits: maske,
            groesse: [w, h],
            karo: self,
            baender,
        };
        blatt.kontur(
            wahl.unwrap_or([w as f64 * 0.5, h as f64 * 0.5]),
            wahl.is_some(),
        )
    }
}
