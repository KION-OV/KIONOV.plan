//! BIM-41 · Feldraster und Revisionsöffnungen von Rasterdecke, Doppel- und
//! Hohlboden. Das Raster richtet sich nach der längsten Kante der Fläche und
//! liegt mittig, sodass die Randfelder möglichst breit sind.
use super::geometrie::{abziehen, aus_kontur, inhalt, raender, schneiden, strecken, Flaeche};
use super::Ausbau;
use crate::fassade::raster::{teilung, REST};
use crate::fassade::Ausrichtung;
use crate::kern::Pt;

/// Mehr Felder deuten auf einen Eingabefehler hin.
const MAX_FELDER: usize = 20_000;

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Felder {
    pub mass: [f64; 2],
    /// Felder mit vollem Maß.
    pub ganz: usize,
    /// Am Rand oder an einer Ecke zugeschnittene Felder.
    pub rand: usize,
    /// Fugen zwischen den Feldern, an der Fläche beschnitten.
    pub fugen: Vec<(Pt, Pt)>,
}

/// Revisionsöffnung im Grundriss.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Luke {
    pub ecken: [Pt; 4],
    pub mass: [f64; 2],
    /// Liegt vollständig in der Fläche.
    pub passt: bool,
}

/// Achsen der Fläche: `u` läuft entlang der längsten Kante.
struct Achsen {
    u: Pt,
    v: Pt,
}
impl Achsen {
    fn neu(kanten: &[(Pt, Pt)]) -> Option<Self> {
        let mut lang: Option<(f64, Pt)> = None;
        for (a, b) in kanten {
            let l = a.dist(*b);
            // Gleich lange Kanten: die erste entscheidet, Rundung nicht.
            if l > lang.map_or(1e-6, |x| x.0 + 1e-6) {
                lang = Some((l, (*b - *a) * (1. / l)));
            }
        }
        let u = lang?.1;
        let u = if u.x < -1e-9 || (u.x.abs() <= 1e-9 && u.y < 0.) { u * -1. } else { u };
        Some(Self { u, v: Pt::new(-u.y, u.x) })
    }
    fn lokal(&self, p: Pt) -> [f64; 2] {
        [p.x * self.u.x + p.y * self.u.y, p.x * self.v.x + p.y * self.v.y]
    }
    fn punkt(&self, x: f64, y: f64) -> Pt {
        self.u * x + self.v * y
    }
    fn ecken(&self, x: [f64; 2], y: [f64; 2]) -> [Pt; 4] {
        [self.punkt(x[0], y[0]), self.punkt(x[1], y[0]), self.punkt(x[1], y[1]), self.punkt(x[0], y[1])]
    }
}

/// Ob die Strecke durch das Innere des Rechtecks läuft.
fn quert(p: [f64; 2], q: [f64; 2], x: [f64; 2], y: [f64; 2]) -> bool {
    let (mut s, mut e) = (0f64, 1f64);
    for (k, [lo, hi]) in [x, y].into_iter().enumerate() {
        let (lo, hi) = (lo + 1e-6, hi - 1e-6);
        let d = q[k] - p[k];
        if d.abs() < 1e-12 {
            if p[k] <= lo || p[k] >= hi {
                return false;
            }
            continue;
        }
        let (a, b) = ((lo - p[k]) / d, (hi - p[k]) / d);
        s = s.max(a.min(b));
        e = e.min(a.max(b));
    }
    e - s > 1e-9
}

fn innen(kanten: &[([f64; 2], [f64; 2])], [x, y]: [f64; 2]) -> bool {
    let n = kanten.iter().filter(|(p, q)| (p[1] > y) != (q[1] > y) && x < p[0] + (y - p[1]) / (q[1] - p[1]) * (q[0] - p[0]));
    n.count() % 2 == 1
}

/// Raster, Revisionsöffnungen und Hinweis eines flächigen Bauteils.
pub(crate) fn auswerten(a: &Ausbau, umriss: &Flaeche) -> (Option<Felder>, Vec<Luke>, String) {
    if a.feld.is_none() && a.revision.is_empty() {
        return (None, vec![], String::new());
    }
    let rand = raender(umriss);
    let Some(achsen) = Achsen::neu(&rand) else { return (None, vec![], String::new()) };
    let kanten: Vec<_> = rand.iter().map(|(p, q)| (achsen.lokal(*p), achsen.lokal(*q))).collect();
    let grenze = |k: usize| {
        let werte = kanten.iter().flat_map(|(p, q)| [p[k], q[k]]);
        werte.fold([f64::INFINITY, f64::NEG_INFINITY], |[lo, hi], v| [lo.min(v), hi.max(v)])
    };
    let kasten = [grenze(0), grenze(1)];
    let mut hinweise = Vec::new();
    let mut netz = None;
    if let Some(mass) = a.feld {
        let reihe = |k: usize| -> Vec<[f64; 2]> {
            let [lo, hi] = kasten[k];
            teilung(hi - lo, 0., mass[k], Ausrichtung::Mitte).0.into_iter().map(|[p, q]| [lo + p, lo + q]).collect()
        };
        let (spalten, reihen) = (reihe(0), reihe(1));
        if spalten.len() * reihen.len() > MAX_FELDER {
            hinweise.push("Zu viele Felder. Größere Felder wählen.".to_owned());
        } else {
            netz = Some((mass, spalten, reihen));
        }
    }
    let felder = netz.as_ref().map(|(mass, spalten, reihen)| {
        let mut f = Felder { mass: *mass, ganz: 0, rand: 0, fugen: vec![] };
        for x in spalten {
            for y in reihen {
                let voll = (x[1] - x[0] - mass[0]).abs() < REST && (y[1] - y[0] - mass[1]).abs() < REST;
                if kanten.iter().any(|(p, q)| quert(*p, *q, *x, *y)) {
                    if inhalt(&schneiden(&aus_kontur(&achsen.ecken(*x, *y)), umriss)) > REST * REST {
                        f.rand += 1;
                    }
                } else if innen(&kanten, [(x[0] + x[1]) * 0.5, (y[0] + y[1]) * 0.5]) {
                    if voll {
                        f.ganz += 1;
                    } else {
                        f.rand += 1;
                    }
                }
            }
        }
        let mut fuge = |p: Pt, q: Pt| {
            let u = (q - p) * (1. / p.dist(q).max(1e-12));
            f.fugen.extend(strecken(umriss, p, q).into_iter().map(|(s, e)| (p + u * s, p + u * e)));
        };
        let [x, y] = kasten;
        for s in spalten.iter().skip(1) {
            fuge(achsen.punkt(s[0], y[0] - 0.01), achsen.punkt(s[0], y[1] + 0.01));
        }
        for s in reihen.iter().skip(1) {
            fuge(achsen.punkt(x[0] - 0.01, s[0]), achsen.punkt(x[1] + 0.01, s[0]));
        }
        f
    });
    let luken: Vec<Luke> = a
        .revision
        .iter()
        .map(|r| {
            let p = achsen.lokal(r.punkt);
            // Mit Raster ist ein ganzes Feld herausnehmbar.
            let feld = netz.as_ref().and_then(|(_, spalten, reihen)| {
                let im = |v: &[[f64; 2]], p: f64| v.iter().copied().find(|s| s[0] <= p && s[1] > p);
                Some([im(spalten, p[0])?, im(reihen, p[1])?])
            });
            let [x, y] = feld.unwrap_or_else(|| {
                std::array::from_fn(|k| [p[k] - r.mass[k] * 0.5, p[k] + r.mass[k] * 0.5])
            });
            let ecken = achsen.ecken(x, y);
            let passt = inhalt(&abziehen(&aus_kontur(&ecken), umriss)) < 1e-6;
            Luke { ecken, mass: [x[1] - x[0], y[1] - y[0]], passt }
        })
        .collect();
    let daneben: Vec<String> = luken.iter().zip(1..).filter(|(l, _)| !l.passt).map(|(_, n)| n.to_string()).collect();
    if !daneben.is_empty() {
        hinweise.push(format!("Revisionsöffnung {} liegt nicht mehr vollständig in der Fläche. Neu setzen.", daneben.join(", ")));
    }
    (felder, luken, hinweise.join(" "))
}
