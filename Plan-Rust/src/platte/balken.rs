//! BIM-04: Holzbalkendecke als Geschossplatte.
//!
//! Die Rohdecke besteht von unten nach oben aus Untersicht, Balkenlage mit
//! Einschub oder Dämmung zwischen den Balken und Beplankung. Darüber liegt
//! wie bei jeder Geschossplatte der Fußbodenaufbau. Die Summe ist
//! `Plate::slab`, damit Höhen, Wandanschluss und Randkörper unverändert
//! derselben Logik folgen wie bei der Stahlbetonplatte.
//!
//! Die Balken liegen parallel zur Richtung `richtung` im festen Achsabstand.
//! Der erste Balken liegt einen Achsabstand vom Plattenrand entfernt. Der
//! Plattenrand selbst liegt auf der Wand. Die Balkenenden reichen bis zur
//! Plattenkante in der Wandachse und liegen damit auf der inneren
//! Wandhälfte auf.
//!
//! An Treppenloch, Luftraum und Rücksprung enden die getroffenen Balken an
//! einem Wechsel. Der Wechsel liegt quer zu den Balken außen an der
//! Aussparung und spannt zwischen den beiden Balken, die sie seitlich
//! begrenzen. Fehlt ein solcher Balken, reicht er bis zur Plattenkante.
//! Maßgebend ist das Rechteck der Aussparung in Balkenrichtung.
use crate::kern::Pt;
use serde::{Deserialize, Serialize};

const EPS: f64 = 1e-9;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Balkenlage {
    /// Balkenbreite in Metern.
    pub breite: f64,
    /// Balkenhöhe in Metern.
    pub hoehe: f64,
    /// Achsabstand der Balken in Metern.
    pub abstand: f64,
    /// Balkenrichtung in Grad gegen die x-Achse.
    pub richtung: f64,
    /// Einschub oder Dämmung zwischen den Balken, ab UK Balken.
    pub fuellung: f64,
    /// Beplankung über den Balken, etwa OSB oder Holzdielen.
    pub beplankung: f64,
    /// Untersicht unter den Balken, etwa Lattung und Gipskarton.
    pub untersicht: f64,
}

impl Default for Balkenlage {
    fn default() -> Self {
        Self {
            breite: 0.10,
            hoehe: 0.20,
            abstand: 0.625,
            richtung: 0.,
            fuellung: 0.10,
            beplankung: 0.022,
            untersicht: 0.025,
        }
    }
}

/// Verlegte Balkenlage als Achsstrecken: Balkenstücke und Wechsel.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Verlegung {
    pub balken: Vec<(Pt, Pt)>,
    pub wechsel: Vec<(Pt, Pt)>,
}

impl Verlegung {
    /// Alle Hölzer der Balkenlage, Balken zuerst.
    pub fn alle(&self) -> impl Iterator<Item = &(Pt, Pt)> {
        self.balken.iter().chain(&self.wechsel)
    }

    /// Laufende Meter aus Balken und Wechseln.
    pub fn laufmeter(&self) -> f64 {
        self.alle().map(|(a, b)| a.dist(*b)).sum()
    }

    pub fn wechsel_laufmeter(&self) -> f64 {
        self.wechsel.iter().map(|(a, b)| a.dist(*b)).sum()
    }
}

/// Aussparungen einer Geschossplatte: Treppenloch, wenn es in der Platte
/// liegt, und die Konturen von Lufträumen und Rücksprüngen.
pub fn aussparungen(outline: &[Pt], treppe: Option<(Pt, Pt)>, mut luft: Vec<Vec<Pt>>) -> Vec<Vec<Pt>> {
    if let Some((lo, hi)) = treppe.filter(|&(lo, hi)| super::loch_ok(outline, lo, hi).is_ok()) {
        luft.push(vec![lo, Pt::new(hi.x, lo.y), hi, Pt::new(lo.x, hi.y)]);
    }
    luft
}

/// Aussparungen der Geschossplatte `ix` im Haus: Treppenloch der Treppe
/// darunter sowie Lufträume und Rücksprünge.
pub(crate) fn im_geschoss(house: &crate::gebaeude::House, book: &crate::detail::Book, ix: usize) -> Vec<Vec<Pt>> {
    let Some(level) = house.levels.get(ix) else { return Vec::new() };
    let treppe = house.stairs.iter().find(|s| s.lower.checked_add(1) == Some(ix)).map(|s| s.hole());
    aussparungen(&level.plate.outline, treppe, crate::teilgeschoss::platte::loecher(book, ix))
}

/// Mengenposten einer Schicht. Die Balken haben zusätzlich laufende Meter.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Posten {
    pub teil: Teil,
    pub dicke: f64,
    pub flaeche: f64,
    pub volumen: f64,
    pub laufmeter: f64,
}

/// Lage einer Schicht der Holzbalkendecke, von unten nach oben.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Teil {
    Untersicht,
    Balken,
    Fuellung,
    Beplankung,
}

impl Balkenlage {
    /// Dicke der Rohdecke aus Untersicht, Balkenhöhe und Beplankung.
    pub fn dicke(&self) -> f64 {
        self.untersicht + self.hoehe + self.beplankung
    }

    pub fn pruefe(&self) -> Result<(), String> {
        let mm = |v: f64| format!("{:.0} mm", v * 1000.);
        let feld = |name: &str, v: f64, lo: f64, hi: f64| -> Result<(), String> {
            if !v.is_finite() || v < lo - EPS || v > hi + EPS {
                Err(format!("{name} {} außerhalb von {} bis {}.", mm(v), mm(lo), mm(hi)))
            } else {
                Ok(())
            }
        };
        feld("Balkenbreite", self.breite, 0.06, 0.30)?;
        feld("Balkenhöhe", self.hoehe, 0.10, 0.32)?;
        feld("Beplankung", self.beplankung, 0.012, 0.06)?;
        feld("Untersicht", self.untersicht, 0., 0.08)?;
        feld("Einschub", self.fuellung, 0., self.hoehe)?;
        feld("Achsabstand", self.abstand, self.breite + 0.15, 1.25)?;
        if !self.richtung.is_finite() {
            return Err("Balkenrichtung ungültig.".into());
        }
        Ok(())
    }

    /// Einheitsvektor längs der Balken und Normale quer dazu.
    pub fn achsen(&self) -> (Pt, Pt) {
        let r = self.richtung.to_radians();
        let d = Pt::new(r.cos(), r.sin());
        (d, Pt::new(-d.y, d.x))
    }

    /// Lage der Balkenachsen quer zur Balkenrichtung, gemessen entlang der Normale.
    pub fn reihen(&self, outline: &[Pt]) -> Vec<f64> {
        let (_, n) = self.achsen();
        let (lo, hi) = outline
            .iter()
            .map(|p| p.x * n.x + p.y * n.y)
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| (a.min(v), b.max(v)));
        if !(hi - lo > self.abstand) {
            return Vec::new();
        }
        let count = ((hi - lo) / self.abstand - 1e-6).floor() as usize;
        (1..=count).map(|k| lo + k as f64 * self.abstand).collect()
    }

    /// Balkenachsen als Strecken innerhalb des Plattenumrisses, ohne Aussparungen.
    pub fn balken(&self, outline: &[Pt]) -> Vec<(Pt, Pt)> {
        self.verlegen(outline, &[]).balken
    }

    /// Balken und Wechsel innerhalb des Plattenumrisses. Die Balken enden
    /// an der Außenseite des Wechsels, der Wechsel an den Seiten der
    /// Nachbarbalken.
    pub fn verlegen(&self, outline: &[Pt], loecher: &[Vec<Pt>]) -> Verlegung {
        let (d, n) = self.achsen();
        let spanne = |f: &dyn Fn(Pt) -> f64, ring: &[Pt]| {
            ring.iter().map(|&p| f(p)).fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| (a.min(v), b.max(v)))
        };
        let in_d = |p: Pt| p.x * d.x + p.y * d.y;
        let in_n = |p: Pt| p.x * n.x + p.y * n.y;
        let (lo, hi) = spanne(&in_d, outline);
        let (nlo, nhi) = spanne(&in_n, outline);
        let mut v = Verlegung::default();
        if !(hi > lo) {
            return v;
        }
        let half = self.breite * 0.5;
        // Rahmen jeder Aussparung in Balkenrichtung und quer dazu.
        let rahmen: Vec<((f64, f64), (f64, f64))> = loecher
            .iter()
            .filter(|l| l.len() >= 3)
            .map(|l| (spanne(&in_d, l), spanne(&in_n, l)))
            .filter(|((a, b), (c, e))| b - a > EPS && e - c > EPS)
            .collect();
        let reihen = self.reihen(outline);
        let trifft = |s: f64, (m0, m1): (f64, f64)| s + half > m0 + EPS && s - half < m1 - EPS;
        for &s in &reihen {
            let a = n * s + d * (lo - 1.);
            let b = n * s + d * (hi + 1.);
            let mut stuecke: Vec<(f64, f64)> = super::strecken(outline, a, b)
                .into_iter()
                .map(|(t0, t1)| (lo - 1. + t0, lo - 1. + t1))
                .collect();
            for &((d0, d1), quer) in &rahmen {
                if !trifft(s, quer) {
                    continue;
                }
                // Der Balken endet an der Außenseite des Wechsels.
                let (von, bis) = (d0 - self.breite, d1 + self.breite);
                stuecke = stuecke
                    .into_iter()
                    .flat_map(|(x0, x1)| [(x0, x1.min(von)), (x0.max(bis), x1)])
                    .filter(|(x0, x1)| x1 - x0 > EPS)
                    .collect();
            }
            v.balken.extend(stuecke.into_iter().map(|(x0, x1)| (n * s + d * x0, n * s + d * x1)));
        }
        for &((d0, d1), (m0, m1)) in &rahmen {
            if !reihen.iter().any(|&s| trifft(s, (m0, m1))) {
                continue;
            }
            // Nachbarbalken links und rechts der Aussparung.
            let von = reihen.iter().copied().filter(|&s| s + half <= m0 + EPS).fold(f64::NEG_INFINITY, f64::max) + half;
            let bis = reihen.iter().copied().filter(|&s| s - half >= m1 - EPS).fold(f64::INFINITY, f64::min) - half;
            for t in [d0 - half, d1 + half] {
                let a = d * t + n * (nlo - 1.);
                let b = d * t + n * (nhi + 1.);
                for (t0, t1) in super::strecken(outline, a, b) {
                    let (x0, x1) = ((nlo - 1. + t0).max(von), (nlo - 1. + t1).min(bis));
                    if x1 - x0 > EPS {
                        v.wechsel.push((d * t + n * x0, d * t + n * x1));
                    }
                }
            }
        }
        v
    }

    /// Laufende Meter aller Balken.
    pub fn laufmeter(&self, outline: &[Pt]) -> f64 {
        self.verlegen(outline, &[]).laufmeter()
    }

    /// Holzvolumen der Balken in m³.
    pub fn holzvolumen(&self, outline: &[Pt]) -> f64 {
        self.laufmeter(outline) * self.breite * self.hoehe
    }

    /// Höhen der Schichten relativ zu OK FFB für eine Platte mit diesem Aufbau.
    /// `finish` ist der Fußbodenaufbau über der Beplankung.
    pub fn hoehen(&self, finish: f64) -> [(Teil, f64, f64); 4] {
        let ok = -finish;
        let beplankung = ok - self.beplankung;
        let uk_balken = beplankung - self.hoehe;
        let unten = uk_balken - self.untersicht;
        [
            (Teil::Untersicht, unten, uk_balken),
            (Teil::Balken, uk_balken, beplankung),
            (Teil::Fuellung, uk_balken, uk_balken + self.fuellung),
            (Teil::Beplankung, beplankung, ok),
        ]
    }

    /// UK Balken relativ zu OK FFB. Bis hier reicht die Wand als Auflager.
    pub fn uk_balken(&self, finish: f64) -> f64 {
        -finish - self.beplankung - self.hoehe
    }

    /// Mengen der Rohdecke über der Nettofläche der Platte. Die Gefache sind
    /// die Nettofläche ohne die Aufsicht von Balken und Wechseln.
    pub fn posten(&self, verlegung: &Verlegung, netto: f64) -> [Posten; 4] {
        let lfm = verlegung.laufmeter();
        let aufsicht = lfm * self.breite;
        let gefach = (netto - aufsicht).max(0.);
        let p = |teil, dicke: f64, flaeche: f64, laufmeter| Posten {
            teil,
            dicke,
            flaeche,
            volumen: flaeche * dicke,
            laufmeter,
        };
        [
            p(Teil::Untersicht, self.untersicht, netto, 0.),
            p(Teil::Balken, self.hoehe, aufsicht, lfm),
            p(Teil::Fuellung, self.fuellung, gefach, 0.),
            p(Teil::Beplankung, self.beplankung, netto, 0.),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rechteck() -> Vec<Pt> {
        vec![
            Pt::new(0., 0.),
            Pt::new(5., 0.),
            Pt::new(5., 4.),
            Pt::new(0., 4.),
        ]
    }

    #[test]
    fn balken_liegen_im_achsabstand_und_enden_an_der_plattenkante() {
        let b = Balkenlage::default();
        assert!(b.pruefe().is_ok());
        assert!((b.dicke() - 0.247).abs() < 1e-9);
        // Balken parallel zu x, quer über 4 m: 6 Balken bei 0,625 m.
        let reihen = b.reihen(&rechteck());
        assert_eq!(reihen.len(), 6);
        assert!((reihen[0] - 0.625).abs() < 1e-9);
        let balken = b.balken(&rechteck());
        assert_eq!(balken.len(), 6);
        for (a, z) in &balken {
            assert!(a.x.abs() < 1e-9 && (z.x - 5.).abs() < 1e-9);
        }
        assert!((b.laufmeter(&rechteck()) - 30.).abs() < 1e-9);
        assert!((b.holzvolumen(&rechteck()) - 30. * 0.1 * 0.2).abs() < 1e-9);
        let posten = b.posten(&b.verlegen(&rechteck(), &[]), 20.);
        assert!((posten[1].volumen - b.holzvolumen(&rechteck())).abs() < 1e-12);
        assert!((posten[1].laufmeter - 30.).abs() < 1e-12);
        assert!((posten[2].flaeche - 17.).abs() < 1e-12);
        assert!((posten[3].volumen - 20. * 0.022).abs() < 1e-12);
        // Gedreht spannen sie über 4 m.
        let quer = Balkenlage { richtung: 90., ..b };
        assert_eq!(quer.balken(&rechteck()).len(), 7);
        assert!((quer.laufmeter(&rechteck()) - 28.).abs() < 1e-9);
    }

    #[test]
    fn schichten_schliessen_an_ok_rohdecke_an() {
        let b = Balkenlage::default();
        let h = b.hoehen(0.11);
        assert!((h[3].2 + 0.11).abs() < 1e-12);
        assert!((h[0].1 + 0.11 + b.dicke()).abs() < 1e-12);
        assert!((h[1].1 - b.uk_balken(0.11)).abs() < 1e-12);
        for w in [h[0], h[1], h[3]].windows(2) {
            assert!((w[0].2 - w[1].1).abs() < 1e-12);
        }
        assert!(Balkenlage { fuellung: 0.3, ..b }.pruefe().is_err());
        assert!(Balkenlage { abstand: 0.2, ..b }.pruefe().is_err());
    }

    #[test]
    fn wechsel_fangen_die_balken_an_der_aussparung_ab() {
        let b = Balkenlage::default();
        let loch = vec![Pt::new(2., 1.5), Pt::new(3., 1.5), Pt::new(3., 2.8), Pt::new(2., 2.8)];
        let v = b.verlegen(&rechteck(), &[loch]);
        // Getroffen sind die Balken bei 1,875 und 2,5 m. Sie enden an der
        // Außenseite der Wechsel bei x = 1,9 und 3,1 m.
        assert_eq!(v.balken.len(), 8);
        for (a, z) in v.balken.iter().filter(|(a, _)| (a.y - 1.875).abs() < 1e-9 || (a.y - 2.5).abs() < 1e-9) {
            assert!((z.x - 1.9).abs() < 1e-9 || (a.x - 3.1).abs() < 1e-9, "{a:?}–{z:?}");
        }
        // Zwei Wechsel außen am Loch zwischen den Balken bei 1,25 und 3,125 m.
        assert_eq!(v.wechsel.len(), 2);
        for (a, z) in &v.wechsel {
            assert!((a.x - 1.95).abs() < 1e-9 || (a.x - 3.05).abs() < 1e-9);
            assert!((a.x - z.x).abs() < 1e-9);
            assert!((a.y.min(z.y) - 1.3).abs() < 1e-9 && (a.y.max(z.y) - 3.075).abs() < 1e-9);
        }
        assert!((v.wechsel_laufmeter() - 3.55).abs() < 1e-9);
        assert!((v.laufmeter() - (4. * 5. + 2. * 3.8 + 3.55)).abs() < 1e-9);
        // Die Posten zählen die Wechsel mit.
        let posten = b.posten(&v, 18.7);
        assert!((posten[1].laufmeter - v.laufmeter()).abs() < 1e-12);
        assert!((posten[2].flaeche - (18.7 - v.laufmeter() * 0.1)).abs() < 1e-12);
        // Am Plattenrand entfällt der äußere Wechsel, der Balken endet am inneren.
        let rand = vec![Pt::new(0., 1.5), Pt::new(1., 1.5), Pt::new(1., 2.8), Pt::new(0., 2.8)];
        let v = b.verlegen(&rechteck(), &[rand]);
        assert_eq!(v.wechsel.len(), 1);
        assert!((v.wechsel[0].0.x - 1.05).abs() < 1e-9);
        assert!(v.balken.iter().filter(|(a, _)| (a.y - 2.5).abs() < 1e-9).all(|(a, _)| (a.x - 1.1).abs() < 1e-9));
        // Ein Loch zwischen zwei Balken braucht keinen Wechsel.
        let schmal = vec![Pt::new(2., 1.32), Pt::new(3., 1.32), Pt::new(3., 1.8), Pt::new(2., 1.8)];
        let v = b.verlegen(&rechteck(), &[schmal]);
        assert!(v.wechsel.is_empty() && v.balken.len() == 6);
        // Treppenloch zählt nur, wenn es in der Platte liegt.
        assert_eq!(aussparungen(&rechteck(), Some((Pt::new(2., 1.5), Pt::new(3., 2.8))), Vec::new()).len(), 1);
    }
}
