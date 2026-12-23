//! Vergleich des zurückgegebenen Netzes mit dem abgegebenen. Punkte gelten
//! innerhalb der Toleranz als unverändert und behalten ihren genauen
//! Ausgangswert, damit Rundung aus Blender nicht ins Projekt gelangt.
use super::netz::{geordnet, laenge, minus};
use super::*;
use std::collections::HashMap;

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Vergleich {
    /// Zu jedem neuen Punkt der unveränderte Ausgangspunkt.
    pub zu: Vec<Option<u32>>,
    /// Bei gleichem Netzaufbau: Zahl der verschobenen Punkte und größter Weg.
    pub bewegt: Option<(usize, f64)>,
    pub neu: usize,
    pub entfallen: usize,
    /// Dreiecke der Rückgabe, die es so im Original nicht gibt.
    pub geaendert: Vec<usize>,
    /// Dreiecke des Originals, die in der Rückgabe fehlen.
    pub ersetzt: usize,
    pub umgeordnet: bool,
}
impl Vergleich {
    pub fn gleich(&self) -> bool {
        self.neu == 0 && self.entfallen == 0 && self.geaendert.is_empty() && self.ersetzt == 0
    }
    pub fn text(&self) -> String {
        if self.gleich() {
            return "unverändert".into();
        }
        let punkte = match self.bewegt {
            Some((n, weit)) => format!(
                "{n} Punkte verschoben, größter Weg {} mm",
                zahl(weit * 1000., 2)
            ),
            None => format!("{} Punkte neu, {} entfallen", self.neu, self.entfallen),
        };
        format!("{punkte} · {} Dreiecke geändert", self.geaendert.len())
    }
}

type Liste = HashMap<[u32; 3], u32>;
fn abziehen(liste: &mut Liste, f: [u32; 3]) -> bool {
    match liste.get_mut(&geordnet(f)) {
        Some(n) if *n > 0 => {
            *n -= 1;
            true
        }
        _ => false,
    }
}
fn zelle(p: V, weite: f64) -> [i64; 3] {
    p.map(|v| (v / weite).floor() as i64)
}

/// Beide Netze sind vorher mit [`Netz::pruefe`] geprüft.
pub(super) fn vergleichen(alt: &Netz, neu: &Netz, tol: f64) -> Vergleich {
    let mut q = Vergleich {
        zu: vec![None; neu.punkte.len()],
        ..Vergleich::default()
    };
    let mut frei = vec![true; alt.punkte.len()];
    for (i, (a, b)) in alt.punkte.iter().zip(&neu.punkte).enumerate() {
        if laenge(minus(*a, *b)) <= tol {
            q.zu[i] = Some(i as u32);
            frei[i] = false;
        }
    }
    // Übrige Punkte über ihre Lage suchen. Blender ändert die Reihenfolge,
    // sobald Punkte gelöscht oder verschmolzen wurden.
    let weite = tol * 4.;
    let mut raster = HashMap::<[i64; 3], Vec<u32>>::new();
    for (i, p) in alt.punkte.iter().enumerate() {
        if frei[i] {
            raster.entry(zelle(*p, weite)).or_default().push(i as u32);
        }
    }
    for (i, p) in neu.punkte.iter().enumerate() {
        if q.zu[i].is_some() {
            continue;
        }
        let [x, y, z] = zelle(*p, weite);
        let mut bester: Option<(f64, u32)> = None;
        for n in 0..27i64 {
            let nachbar = [x + n % 3 - 1, y + n / 3 % 3 - 1, z + n / 9 - 1];
            for &k in raster.get(&nachbar).into_iter().flatten() {
                let d = laenge(minus(alt.punkte[k as usize], *p));
                if frei[k as usize] && d <= tol && bester.is_none_or(|(w, _)| d < w) {
                    bester = Some((d, k));
                }
            }
        }
        if let Some((_, k)) = bester {
            q.zu[i] = Some(k);
            frei[k as usize] = false;
            q.umgeordnet = true;
        }
    }
    q.neu = q.zu.iter().filter(|z| z.is_none()).count();
    q.entfallen = frei.iter().filter(|f| **f).count();

    let mut bestand = Liste::with_capacity(alt.flaechen.len());
    for f in &alt.flaechen {
        *bestand.entry(geordnet(*f)).or_default() += 1;
    }
    let mut aufbau = bestand.clone();
    let mut gleicher_aufbau = !q.umgeordnet
        && alt.punkte.len() == neu.punkte.len()
        && alt.flaechen.len() == neu.flaechen.len();
    for (i, f) in neu.flaechen.iter().enumerate() {
        gleicher_aufbau = gleicher_aufbau && abziehen(&mut aufbau, *f);
        let vorhanden = match f.map(|k| q.zu[k as usize]) {
            [Some(a), Some(b), Some(c)] => abziehen(&mut bestand, [a, b, c]),
            _ => false,
        };
        if !vorhanden {
            q.geaendert.push(i);
        }
    }
    q.ersetzt = bestand.values().map(|n| *n as usize).sum();
    if gleicher_aufbau && q.neu > 0 {
        let weit = (0..neu.punkte.len())
            .filter(|&i| q.zu[i].is_none())
            .map(|i| laenge(minus(alt.punkte[i], neu.punkte[i])))
            .fold(0f64, f64::max);
        q.bewegt = Some((q.neu, weit));
    }
    q
}

/// Unveränderte Punkte bekommen ihren genauen Ausgangswert zurück.
pub(super) fn einrasten(alt: &Netz, neu: &mut Netz, v: &Vergleich) {
    for (p, k) in neu.punkte.iter_mut().zip(&v.zu) {
        if let Some(k) = k {
            *p = alt.punkte[*k as usize];
        }
    }
}
