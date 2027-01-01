//! Symmetrische dünn besetzte Cholesky-Zerlegung ohne Weglassen kleiner Werte.
//! Symbolische Elimination auf Knotenblöcken. Im numerischen Schritt wird
//! jede Spalte der unteren Dreiecksmatrix einmal aufgebaut. Eine Spalte
//! wartet jeweils in der Liste ihrer nächsten betroffenen Zeile.
#![forbid(unsafe_code)]
pub mod feld;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
type Ergebnis<T> = Result<T, String>;
const AUS: usize = usize::MAX;

/// Unveränderte Beiträge des Assemblierers. Die Matrizen bleiben für
/// die spätere Rekonstruktion der Elementkräfte beim Aufrufer.
pub struct Teil<'a> {
    pub nr: &'a [usize],
    pub k: &'a [Vec<f64>],
}
/// Vier Bytes je Zeilenindex, acht je Koeffizient. Die Vorprüfung
/// beendet eine zu große symbolische Elimination vor dem Anlegen der
/// Zahlenfelder. Kein unbemerkter Wechsel auf einen Näherungslöser.
const GRENZE_MIB: usize = if cfg!(target_pointer_width = "64") {
    768
} else {
    192
};

use std::collections::BTreeSet;
#[derive(Clone)]
struct Spalte {
    index: Vec<u32>,
    wert: Vec<f64>,
}
#[derive(Clone)]
pub struct Faktor(Vec<Spalte>);

fn aktiv(stop: &AtomicBool) -> Ergebnis<()> {
    if stop.load(Ordering::Relaxed) {
        Err("Rechnung abgebrochen.".into())
    } else {
        Ok(())
    }
}

impl Faktor {
    pub fn aufbau(
        n: usize,
        federn: &HashMap<usize, [f64; 6]>,
        teile: &[Teil<'_>],
        frei: &[usize],
        stop: &AtomicBool,
    ) -> Ergebnis<(Vec<usize>, Self)> {
        Self::begrenzt(n, federn, teile, frei, stop, GRENZE_MIB)
    }
    /// Für den Eigenwertlauf werden unzerlegte Matrix und Faktor benötigt.
    /// Die Grenze je Matrix bleibt auch bei dünner Speicherung wirksam.
    pub fn begrenzt(
        n: usize,
        federn: &HashMap<usize, [f64; 6]>,
        teile: &[Teil<'_>],
        frei: &[usize],
        stop: &AtomicBool,
        mib: usize,
    ) -> Ergebnis<(Vec<usize>, Self)> {
        let grenze = mib.min(GRENZE_MIB);
        aktiv(stop)?;
        if n > u32::MAX as usize / 6 || n > usize::MAX / 6 {
            return Err("Knotenzahl außerhalb des Indexbereichs.".into());
        }
        let mut gesehen = vec![false; n * 6];
        let mut block = vec![Vec::<usize>::new(); n];
        let mut graph = vec![BTreeSet::<usize>::new(); n];
        for &i in frei {
            if i >= gesehen.len() || gesehen[i] {
                return Err("Unzulässige oder doppelte Gleichungsnummer.".into());
            }
            gesehen[i] = true;
            block[i / 6].push(i)
        }
        for t in teile {
            let mut k = Vec::with_capacity(3);
            if t.k.len() != t.nr.len()
                || t.k.iter().any(|q| q.len() != t.nr.len())
                || t.nr.iter().any(|&v| v >= n * 6)
            {
                return Err("Ungültige Dimension eines Elementbeitrags.".into());
            }
            for &d in t.nr {
                let i = d / 6;
                if !block[i].is_empty() && !k.contains(&i) {
                    k.push(i)
                }
            }
            for &i in &k {
                for &j in &k {
                    if i != j {
                        graph[i].insert(j);
                    }
                }
            }
        }
        let mut offen = (0..n)
            .filter(|&i| !block[i].is_empty())
            .map(|i| (graph[i].len(), i))
            .collect::<BTreeSet<_>>();
        let mut baum = Vec::new();
        let mut ids = Vec::with_capacity(frei.len());
        let mut eintraege = 0usize;
        while let Some((_, i)) = offen.pop_first() {
            aktiv(stop)?;
            let umfeld = std::mem::take(&mut graph[i]);
            let p = block[i].len();
            eintraege +=
                p * (p + 1) / 2 + p * umfeld.iter().map(|&j| block[j].len()).sum::<usize>();
            if eintraege > grenze * 1024 * 1024 / 12 {
                return Err(format!(
                    "Cholesky-Faktor über {grenze} MiB. Kopplungen und Teilung prüfen."
                ));
            }
            for &j in &umfeld {
                if umfeld.len() > 512 {
                    aktiv(stop)?;
                }
                offen.remove(&(graph[j].len(), j));
                graph[j].remove(&i);
                for &k in &umfeld {
                    if j != k {
                        graph[j].insert(k);
                    }
                }
                offen.insert((graph[j].len(), j));
            }
            ids.extend_from_slice(&block[i]);
            baum.push((i, umfeld));
        }
        let mut index = vec![AUS; n * 6];
        for (i, &j) in ids.iter().enumerate() {
            index[j] = i;
        }
        let mut spalten = Vec::with_capacity(ids.len());
        for (i, nachbar) in baum {
            let mut folge = nachbar
                .iter()
                .flat_map(|&j| block[j].iter().map(|&d| index[d]))
                .collect::<Vec<_>>();
            folge.sort_unstable();
            for (p, &d) in block[i].iter().enumerate() {
                let j = index[d];
                let idx = (j..j + block[i].len() - p)
                    .chain(folge.iter().copied())
                    .map(|i| i as u32)
                    .collect::<Vec<_>>();
                let mut wert = vec![0.; idx.len()];
                if let Some(c) = federn.get(&(d / 6)) {
                    wert[0] = c[d % 6];
                }
                spalten.push(Spalte { index: idx, wert });
            }
        }
        for t in teile {
            for (i, &r) in t.nr.iter().enumerate() {
                let a = index[r];
                if a == AUS {
                    continue;
                }
                for (j, &c) in t.nr.iter().enumerate() {
                    let b = index[c];
                    if b <= a {
                        let sp = &mut spalten[b];
                        let k = sp
                            .index
                            .binary_search(&(a as u32))
                            .map_err(|_| "Kopplung fehlt in der symbolischen Zerlegung.")?;
                        sp.wert[k] += t.k[i][j];
                    }
                }
            }
        }
        Ok((ids, Self(spalten)))
    }
    /// Beitrag im unteren Dreieck der unzerlegten Matrix. Das symbolische
    /// Muster umfasst vollständige Knotenblöcke einschließlich Starrarmen.
    pub fn ergaenzen(&mut self, i: usize, j: usize, x: f64) -> Ergebnis<()> {
        if i < j || i >= self.0.len() || !x.is_finite() {
            return Err("Ungültiger Beitrag zur verschobenen Matrix.".into());
        }
        let s = &mut self.0[j];
        let k = s
            .index
            .binary_search(&(i as u32))
            .map_err(|_| "Kopplung der verschobenen Matrix fehlt im symbolischen Muster.")?;
        s.wert[k] += x;
        Ok(())
    }
    /// Rest vor der Faktorisierung, im selben Gleichungsraum wie K.
    pub fn rest(&self, u: &[f64], r: &mut [f64]) {
        assert_eq!(u.len(), self.0.len());
        assert_eq!(r.len(), u.len());
        for (i, s) in self.0.iter().enumerate() {
            r[i] -= s.wert[0] * u[i];
            for (&j, &a) in s.index[1..].iter().zip(&s.wert[1..]) {
                r[j as usize] -= a * u[i];
                r[i] -= a * u[j as usize];
            }
        }
    }
    pub fn zerlegen(&mut self, stop: &AtomicBool) -> Ergebnis<()> {
        self.pivot(stop).map(|_| ())
    }
    pub fn pivot(&mut self, stop: &AtomicBool) -> Ergebnis<f64> {
        let mut pivot = 1_f64;
        let n = self.0.len();
        let mut arbeit = vec![0.; n];
        let mut naechste = vec![Vec::<(usize, usize)>::new(); n];
        for i in 0..n {
            aktiv(stop)?;
            let (vorher, rest) = self.0.split_at_mut(i);
            let sp = &mut rest[0];
            for (&j, &x) in sp.index.iter().zip(&sp.wert) {
                arbeit[j as usize] = x
            }
            for (k, a) in std::mem::take(&mut naechste[i]) {
                let alt = &vorher[k];
                let wert = alt.wert[a];
                if wert != 0. {
                    for (&j, &v) in alt.index[a..].iter().zip(&alt.wert[a..]) {
                        arbeit[j as usize] -= wert * v;
                    }
                }
                if let Some(&j) = alt.index.get(a + 1) {
                    naechste[j as usize].push((k, a + 1))
                }
            }
            let d = arbeit[i];
            if !d.is_finite() || sp.wert[0] <= 0. || d <= 1e-10 * sp.wert[0] {
                return Err(format!(
                    "System instabil oder schlecht konditioniert bei Gleichung {}.",
                    i + 1
                ));
            }
            pivot = pivot.min(d / sp.wert[0]);
            let wurzel = d.sqrt();
            sp.wert[0] = wurzel;
            for (&j, v) in sp.index[1..].iter().zip(&mut sp.wert[1..]) {
                *v = arbeit[j as usize] / wurzel
            }
            if let Some(&j) = sp.index.get(1) {
                naechste[j as usize].push((i, 1))
            }
        }
        Ok(pivot)
    }
    pub fn einsetzen(&self, f: &mut [Vec<f64>], stop: &AtomicBool) -> Ergebnis<()> {
        for b in f {
            aktiv(stop)?;
            if b.len() != self.0.len() {
                return Err("Lastvektor und Faktor unterschiedlich groß.".into());
            }
            self.vorwaerts(b, stop)?;
            self.rueckwaerts(b, stop)?;
        }
        Ok(())
    }
    /// L⁻¹ und L⁻ᵀ getrennt für das symmetrische Eigenproblem.
    pub fn vorwaerts(&self, b: &mut [f64], stop: &AtomicBool) -> Ergebnis<()> {
        if b.len() != self.0.len() {
            return Err("Vektor und Faktor unterschiedlich groß.".into());
        }
        for (i, sp) in self.0.iter().enumerate() {
            if i % 1024 == 0 {
                aktiv(stop)?;
            }
            b[i] /= sp.wert[0];
            let x = b[i];
            for (&j, &w) in sp.index[1..].iter().zip(&sp.wert[1..]) {
                b[j as usize] -= x * w;
            }
        }
        Ok(())
    }
    pub fn rueckwaerts(&self, b: &mut [f64], stop: &AtomicBool) -> Ergebnis<()> {
        if b.len() != self.0.len() {
            return Err("Vektor und Faktor unterschiedlich groß.".into());
        }
        for (i, sp) in self.0.iter().enumerate().rev() {
            if i % 1024 == 0 {
                aktiv(stop)?;
            }
            let mut x = b[i];
            for (&j, &w) in sp.index[1..].iter().zip(&sp.wert[1..]) {
                x -= w * b[j as usize];
            }
            b[i] = x / sp.wert[0];
        }
        Ok(())
    }
}

#[test]
fn zwei_rechte_seiten_feste_freiheitsgrade_und_stopp() {
    // Ungleichmäßige Federn 0--1--2, K0 fest, K2 zusätzlich gegen Grund.
    let z = AtomicBool::new(false);
    let links = [vec![2., -2.], vec![-2., 2.]];
    let rechts = [vec![3., -3.], vec![-3., 3.]];
    let teile = [
        Teil {
            nr: &[0, 6],
            k: &links,
        },
        Teil {
            nr: &[6, 12],
            k: &rechts,
        },
    ];
    let mut federn = HashMap::new();
    federn.insert(2, [1., 0., 0., 0., 0., 0.]);
    let (ids, mut f) = Faktor::aufbau(3, &federn, &teile, &[12, 6], &z).unwrap();
    let mut lasten: Vec<Vec<f64>> = [[-1., 5.], [13., -10.]]
        .into_iter()
        .map(|b| ids.iter().map(|&i| b[i / 6 - 1]).collect())
        .collect();
    let mut rest = lasten[0].clone();
    let u = ids.iter().map(|&j| [1., 2.][j / 6 - 1]).collect::<Vec<_>>();
    f.rest(&u, &mut rest);
    assert_eq!(rest, [0.; 2]);
    // Verlust der positiven Definitheit ohne die letzte Auflagerfeder
    // und ohne die Feder zum festen Rand. Kein kleiner Pivot wird übersprungen.
    let mut verschoben = f.clone();
    for (i, &j) in ids.iter().enumerate() {
        verschoben
            .ergaenzen(i, i, if j == 6 { -2. } else { -1. })
            .unwrap();
    }
    assert!(verschoben.pivot(&z).is_err());
    f.zerlegen(&z).unwrap();
    f.einsetzen(&mut lasten, &z).unwrap();
    for (x, u) in lasten.iter().zip([[1., 2.], [2., -1.]]) {
        for (i, &j) in ids.iter().enumerate() {
            assert!((x[i] - u[j / 6 - 1]).abs() < 1e-12);
        }
    }
    assert!(Faktor::aufbau(3, &federn, &teile, &[6, 6], &z).is_err());
    let (_, mut singular) = Faktor::aufbau(3, &HashMap::new(), &teile, &[0, 6, 12], &z).unwrap();
    assert!(singular.zerlegen(&z).is_err());
    z.store(true, Ordering::Relaxed);
    assert!(f.einsetzen(&mut lasten, &z).is_err());
}
