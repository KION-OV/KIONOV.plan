//! LAND-08 · Schleppkurve eines einteiligen Fahrzeugs. Die Mitte der
//! Vorderachse folgt der Achse der Strecke, die Hinterachse läuft nach.
use super::*;

/// Schrittweite in Metern.
const SCHRITT: f64 = 0.05;
/// So weit darf das Fahrzeug anliegen, ohne dass es als Berührung zählt.
const SPIEL: f64 = 0.01;

/// Fahrtrichtung in Bogenmaß an jedem Punkt des Wegs der Vorderachse.
pub(in super::super) fn nachlauf(weg: &[Pt], anfang: f64, radstand: f64) -> Vec<f64> {
    let mut out = vec![anfang];
    let mut w = anfang;
    for q in weg.windows(2) {
        let (d, h) = (q[1] - q[0], q[0].dist(q[1]));
        if h > 1e-12 {
            let b = d.y.atan2(d.x);
            let halb = w + h / 2. * (b - w).sin() / radstand;
            w += h * (b - halb).sin() / radstand;
        }
        out.push(w);
    }
    out
}
impl Fahrzeug {
    /// Ecken vorn links, vorn rechts, hinten rechts, hinten links. `rand`
    /// zieht den Umriss ringsum ein.
    pub fn umriss(&self, achse: Pt, w: f64, rand: f64) -> [Pt; 4] {
        let d = Pt::new(w.cos(), w.sin());
        let n = rechts(d) * (self.breite / 2. - rand);
        let vorn = achse + d * (self.vorn - rand);
        let hinten = achse + d * (self.vorn - self.laenge + rand);
        [vorn - n, vorn + n, hinten + n, hinten - n]
    }
    /// Alle Punkte, die am weitesten ausholen können.
    fn aussen(&self, achse: Pt, w: f64) -> [Pt; 6] {
        let [a, b, c, d] = self.umriss(achse, w, 0.);
        let r = Pt::new(w.cos(), w.sin());
        let hinten = achse - r * self.radstand;
        let n = rechts(r) * (self.breite / 2.);
        [a, b, c, d, hinten - n, hinten + n]
    }
}
#[derive(Clone, Debug, Default, PartialEq)]
pub(in super::super) struct Schlepp {
    /// Fahrzeugumrisse etwa jeden halben Meter.
    pub lagen: Vec<[Pt; 4]>,
    /// Überstand über den linken und den rechten Rand mit seiner Station.
    /// Negativ bleibt Platz.
    pub links: [f64; 2],
    pub rechts: [f64; 2],
    /// Erste Berührung mit einer Wand, Station und Name.
    pub kontakt: Option<(f64, String)>,
}
impl Schlepp {
    pub fn neu(a: &Achse, f: &Fahrzeug, waende: &[(String, Vec<Pt>)]) -> Option<Self> {
        // Das Fahrzeug hält mit der Front am Ende der Strecke.
        let ende = a.laenge - f.vorn;
        if ende < SCHRITT || !a.knicke.is_empty() {
            return None;
        }
        let n = (ende / SCHRITT).ceil() as usize;
        let s = |i: usize| ende * i as f64 / n as f64;
        let weg = (0..=n).map(|i| a.ort(s(i)).0).collect::<Vec<_>>();
        let d = a.ort(0.).1;
        let winkel = nachlauf(&weg, d.y.atan2(d.x), f.radstand);
        let mut out = Self {
            links: [f64::NEG_INFINITY, 0.],
            rechts: [f64::NEG_INFINITY, 0.],
            ..Self::default()
        };
        for (i, (&p, &w)) in weg.iter().zip(&winkel).enumerate() {
            for q in f.aussen(p, w) {
                let Some([bei, seite]) = a.lage(q) else {
                    continue;
                };
                let ueber = seite.abs() - a.breite(bei) / 2.;
                let rand = if seite < 0. {
                    &mut out.links
                } else {
                    &mut out.rechts
                };
                if ueber > rand[0] {
                    *rand = [ueber, bei];
                }
            }
            if i % 10 == 0 || i == n {
                out.lagen.push(f.umriss(p, w, 0.));
            }
            if out.kontakt.is_none() {
                let eng = f.umriss(p, w, SPIEL);
                out.kontakt = waende
                    .iter()
                    .find(|(_, r)| beruehrt(&eng, r))
                    .map(|(name, _)| (s(i), name.clone()));
            }
        }
        Some(out)
    }
}
pub(super) fn beruehrt(a: &[Pt], b: &[Pt]) -> bool {
    let seiten = |v: &[Pt]| {
        (0..v.len())
            .map(|i| (v[i], v[(i + 1) % v.len()]))
            .collect::<Vec<_>>()
    };
    let sb = seiten(b);
    seiten(a)
        .into_iter()
        .any(|(p, q)| sb.iter().any(|&(r, s)| terrain::crossing_point(p, q, r, s).is_some()))
        || a.iter().any(|&p| terrain::within(p, b))
        || b.iter().any(|&p| terrain::within(p, a))
        // Gleiche oder bündig eingepasste Flächen berühren sich nur an Kanten
        // und Ecken. Ein gemeinsamer Mittelpunkt zeigt die Überdeckung.
        || [a, b].into_iter().any(|v| {
            let n = v.len().max(1) as f64;
            let m = Pt::new(v.iter().map(|p| p.x).sum::<f64>() / n, v.iter().map(|p| p.y).sum::<f64>() / n);
            terrain::within(m, a) && terrain::within(m, b)
        })
}
