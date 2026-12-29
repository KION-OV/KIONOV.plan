//! LIVE-06 · Winddruck auf ein einzelnes Sattel- oder Pultdach im Überschlag.
//!
//! Bereiche und Beiwerte cpe,10 kommen aus der Gebäudehülle. Dazu kommen die
//! Beiwerte cpe,1 für kleine Lasteinflussflächen aus denselben Tabellen,
//! DIN EN 1991-1-4:2010-12 Tab. 7.3 und 7.4.
use super::{kennwerte::interpolation, *};

/// Eine Windrichtung mit einem Satz Beiwerte.
struct Lage {
    mass: Mass,
    sog: bool,
    druck: bool,
    /// cpe,10 und cpe,1 je Bereich in der Reihenfolge von [`ZONEN`].
    beiwerte: [[f64; 11]; 2],
}
/// Rechteckiges Dach. X läuft von der Traufe zum First, Y längs der Traufe,
/// beides ab der unteren linken Ecke.
pub(crate) struct Dachwind {
    dach: Dach,
    lagen: Vec<Lage>,
}
/// Beiwert der luvseitigen Wand für kleine Flächen, Tabelle 7.1.
const WAND_KLEIN: f64 = 1.0;
const D: usize = 3;

/// cpe,1 der Dachbereiche ab F, bei Sog.
fn kleine_flaeche(d: &Dach, m: &Mass) -> [f64; 6] {
    let a = d.alpha.abs();
    let laengs = m.a != d.form.achse();
    if d.form.sattel() {
        let v = if laengs {
            interpolation(
                a,
                &[
                    (15., [-2.0, -2.0, -1.2, -0.5, 0.]),
                    (30., [-1.5, -2.0, -1.2, -0.5, 0.]),
                    (45., [-1.5, -2.0, -1.2, -0.5, 0.]),
                ],
            )
        } else {
            interpolation(
                a,
                &[
                    (15., [-2.0, -1.5, -0.3, -0.4, -1.5]),
                    (30., [-1.5, -1.5, -0.2, -0.4, -0.5]),
                    (45., [0., 0., 0., -0.2, -0.3]),
                ],
            )
        };
        [v[0], v[1], v[2], v[3], v[4], 0.]
    } else if laengs {
        // F an der hohen Traufe, zuletzt F an der niedrigen.
        interpolation(
            a,
            &[
                (5., [-2.6, -2.0, -1.2, -0.5, 0., -2.4]),
                (15., [-2.9, -2.5, -1.2, -1.2, 0., -2.4]),
                (30., [-2.9, -2.0, -1.3, -1.2, 0., -2.0]),
                (45., [-2.4, -2.0, -1.3, -1.2, 0., -2.0]),
                (60., [-2.0, -2.0, -1.3, -1.2, 0., -2.0]),
                (75., [-2.0, -2.0, -1.3, -0.5, 0., -2.0]),
            ],
        )
    } else {
        let v = if d.alpha * m.vorzeichen < 0. {
            interpolation(
                a,
                &[
                    (5., [-2.5, -2.0, -1.2]),
                    (15., [-2.8, -2.0, -1.2]),
                    (30., [-2.3, -1.5, -0.8]),
                    (45., [-1.3, -0.5, -0.7]),
                    (60., [-1.0, -0.5, -0.5]),
                    (75., [-1.0, -0.5, -0.5]),
                ],
            )
        } else {
            interpolation(
                a,
                &[
                    (5., [-2.5, -2.0, -1.2]),
                    (15., [-2.0, -1.5, -0.3]),
                    (30., [-1.5, -1.5, -0.2]),
                    (45., [0., 0., 0.]),
                ],
            )
        };
        [v[0], v[1], v[2], 0., 0., 0.]
    }
}
/// Zwischen 1 und 10 m² nach DIN EN 1991-1-4 Bild 7.2.
fn nach_flaeche(gross: f64, klein: f64, flaeche: f64) -> f64 {
    klein - (klein - gross) * flaeche.clamp(1., 10.).log10()
}

impl Dachwind {
    /// `tiefe` quer und `breite` längs zur Traufe in m, `traufe` als Höhe der
    /// Dachhaut über dem Gelände in m, `neigung` in Grad.
    pub(crate) fn neu(sattel: bool, [tiefe, breite]: XY, traufe: f64, neigung: f64) -> R<Self> {
        let dach = Dach {
            name: "Dach".into(),
            ring: vec![[0., 0.], [tiefe, 0.], [tiefe, breite], [0., breite]],
            form: if sattel { Typ::SattelX } else { Typ::PultX },
            z: traufe,
            alpha: neigung,
            first: tiefe / 2.,
            ..Default::default()
        };
        let mut lagen = vec![];
        for r in 0..4 {
            for v in kennwerte::din(&dach, &Mass::neu(&dach, 0., r)?)? {
                let mass = Mass::neu(&dach, 0., r)?;
                let Some(tafel) = v.werte.get(&dach.id) else {
                    continue;
                };
                let gross = tafel.cpe.map(Option::unwrap_or_default);
                let sog = gross[5..].iter().all(|c| *c <= 0.);
                let druck = gross[5..].iter().all(|c| *c >= 0.);
                let mut klein = gross;
                klein[D] = WAND_KLEIN;
                if sog && !druck {
                    for (ziel, wert) in klein[5..].iter_mut().zip(kleine_flaeche(&dach, &mass)) {
                        *ziel = ziel.min(wert);
                    }
                }
                lagen.push(Lage {
                    mass,
                    sog,
                    druck,
                    beiwerte: [gross, klein],
                });
            }
        }
        Ok(Self { dach, lagen })
    }
    /// Höhe des Dachs über dem Gelände in m.
    pub(crate) fn hoehe(&self) -> f64 {
        self.dach.oben()
    }
    /// Nummern der Windlagen mit reinem Sog oder reinem Druck.
    pub(crate) fn lagen(&self, sog: bool) -> Vec<usize> {
        let passt = |l: &Lage| if sog { l.sog } else { l.druck };
        (0..self.lagen.len()).filter(|&i| passt(&self.lagen[i])).collect()
    }
    /// Beiwerte cpe entlang eines Stabs quer zur Traufe von `x[0]` nach `x[1]`.
    /// `teile` sind zusätzliche Grenzen. Alle Stellen zählen ab dem
    /// Stabanfang in m.
    pub(crate) fn entlang(&self, lage: usize, y: f64, x: XY, teile: &[f64], flaeche: f64) -> Vec<(XY, f64)> {
        let l = &self.lagen[lage];
        let (laenge, sinn) = ((x[1] - x[0]).abs(), (x[1] - x[0]).signum());
        let mut t = vec![0., laenge];
        t.extend(teile);
        t.extend(l.mass.streifen(&self.dach)[0].iter().map(|g| (g - x[0]) * sinn));
        t.retain(|t| *t >= 0. && *t <= laenge);
        t.sort_by(f64::total_cmp);
        t.windows(2)
            .filter(|w| w[1] - w[0] > 1e-6)
            .map(|w| {
                let mitte = x[0] + sinn * (w[0] + w[1]) / 2.;
                let z = l.mass.dachzone(&self.dach, [mitte, y]);
                let [gross, klein] = l.beiwerte.map(|b| b[z]);
                ([w[0], w[1]], nach_flaeche(gross, klein, flaeche))
            })
            .collect()
    }
    /// Beiwert, mit dem der Wind von unten gegen einen Überstand drückt, nach
    /// 7.2.1 (3). `aussen` ist die Richtung des Überstands in X, 1 oder −1.
    /// Sog von unten entlastet und zählt nicht.
    pub(crate) fn unter_ueberstand(&self, lage: usize, aussen: f64, flaeche: f64) -> f64 {
        let l = &self.lagen[lage];
        if l.mass.a == 0 && aussen * l.mass.vorzeichen < 0. {
            let [gross, klein] = l.beiwerte.map(|b| b[D]);
            nach_flaeche(gross, klein, flaeche)
        } else {
            0.
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Satteldach 30°, 8,00 × 8,08 m, Traufe 3,00 m. Beiwerte von Hand aus
    /// Tab. 7.4a und 7.4b.
    #[test]
    fn satteldach_mit_grossen_und_kleinen_beiwerten() {
        let d = Dachwind::neu(true, [8., 8.08], 3., 30.).unwrap();
        assert!((d.hoehe() - 5.3094).abs() < 1e-3);
        let am = |y: f64, x: XY, a: f64| {
            d.lagen(true)
                .into_iter()
                .map(|i| d.entlang(i, y, x, &[], a).iter().map(|([u, v], c)| (v - u) * c).sum::<f64>())
                .fold(0_f64, f64::min)
        };
        // Giebel: F auf 2 m und G auf 2 m, daneben H.
        assert!((am(0.04, [0., 4.], 10.) + 2. * (1.1 + 1.4)).abs() < 1e-9);
        assert!((am(0.04, [8., 4.], 1.) + 2. * (1.5 + 2.0)).abs() < 1e-9);
        assert!((am(0.84, [0., 4.], 10.) + 4. * 0.8).abs() < 1e-9);
        let druck = d.lagen(false).into_iter().map(|i| d.entlang(i, 4., [0., 4.], &[], 2.));
        let t = druck.into_iter().find(|t| t.len() == 2).unwrap();
        assert!((t[0].0[1] - 0.808).abs() < 1e-9);
        assert!((t[0].1 - 0.7).abs() < 1e-9 && (t[1].1 - 0.4).abs() < 1e-9);
    }
    #[test]
    fn nur_die_luvseite_drueckt_unter_den_ueberstand() {
        let d = Dachwind::neu(true, [8., 8.08], 3., 30.).unwrap();
        let werte: Vec<f64> = (0..d.lagen.len()).map(|i| d.unter_ueberstand(i, -1., 1.)).collect();
        assert!(werte.contains(&1.) && werte.contains(&0.));
    }
    #[test]
    fn ausserhalb_der_tabellen_gibt_es_keinen_wert() {
        assert!(Dachwind::neu(true, [8., 8.], 3., 50.).is_err());
        assert!(Dachwind::neu(false, [8., 8.], 3., 3.).is_err());
        assert!(Dachwind::neu(false, [6., 8.], 3., 10.).is_ok());
        assert!(Dachwind::neu(true, [8., 8.], 14., 30.).is_err());
    }
}
