//! Dachfläche als ebenes Achsenkreuz, mit Rand, Gauben und Abläufen.
//!
//! Gemessen wird in Metern der Dachfläche. Dachparallel läuft `s` entlang der
//! Traufe und `t` die Neigung hinauf, `t` ist also die wahre Länge. Auf dem
//! Flachdach zeigt `t` von der Sonne weg, gemessen wird dort im Grundriss. Bei
//! höchstens 5° ist das weniger als 0,4 % kürzer als die Dachfläche, die
//! Abstände liegen damit auf der sicheren Seite.
use super::*;
use crate::baukoerper::dach::{innen, linien, Dach, Flaeche, Linienart};
use crate::kern::Pt;

/// Spielraum beim Vergleich von Längen in Metern.
pub(super) const TOL: f64 = 1e-6;
/// Spielraum beim Vergleich von Flächen in m².
const FLAECHE: f64 = 1e-5;

/// Rechteck im Achsenkreuz: s0, t0, s1, t1.
pub(super) type Kasten = [f64; 4];

fn dot(a: Pt, b: Pt) -> f64 {
    a.x * b.x + a.y * b.y
}
fn cross(a: Pt, b: Pt) -> f64 {
    a.x * b.y - a.y * b.x
}

/// Lage des Achsenkreuzes im Grundriss.
#[derive(Clone, Copy, Debug)]
pub(super) struct Kreuz {
    a: Pt,
    u: Pt,
    m: Pt,
    /// Länge in der Dachfläche je Meter Grundriss, entlang `t`.
    k: f64,
}
impl Kreuz {
    pub fn lokal(&self, p: Pt) -> Pt {
        let d = p - self.a;
        Pt::new(dot(d, self.u), dot(d, self.m) * self.k)
    }
    pub fn plan(&self, s: f64, t: f64) -> Pt {
        self.a + self.u * s + self.m * (t / self.k)
    }
    /// Ecken im Grundriss, ab der unteren linken Ecke reihum.
    pub fn ecken(&self, [s0, t0, s1, t1]: Kasten) -> [Pt; 4] {
        [self.plan(s0, t0), self.plan(s1, t0), self.plan(s1, t1), self.plan(s0, t1)]
    }
}

/// Bereich, der frei bleibt.
pub(super) struct Sperre {
    /// Steht nach „näher als 0,30 m an“.
    pub name: String,
    /// Grund, wenn das Modul den Bereich überdeckt.
    pub auf: String,
    pub abstand: f64,
    pub form: Form,
}
pub(super) enum Form {
    Strecke(Pt, Pt),
    Polygon(Vec<Pt>),
    Punkt(Pt),
}

/// Eine Dachebene mit allen ihren Stücken, bereit für die Belegung.
pub(super) struct Grund {
    pub kreuz: Kreuz,
    /// Stücke im Achsenkreuz.
    stuecke: Vec<Vec<Pt>>,
    pub sperren: Vec<Sperre>,
    /// Neigung der Dachfläche in Grad.
    pub neigung: f64,
    /// Waagerechte Richtung bergab, im Grundriss.
    pub gefaelle: Pt,
    ebene: [f64; 3],
}
impl Grund {
    /// Höhe der Dachoberfläche über dem Bezugsgeschoss.
    pub fn hoehe(&self, p: Pt) -> f64 {
        self.ebene[0] * p.x + self.ebene[1] * p.y + self.ebene[2]
    }
    /// Umschließendes Rechteck der Dachfläche.
    pub fn rahmen(&self) -> Kasten {
        let p = self.stuecke.iter().flatten();
        p.fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |r, p| {
            [r[0].min(p.x), r[1].min(p.y), r[2].max(p.x), r[3].max(p.y)]
        })
    }
    /// Warum ein Modul hier nicht liegen darf. `None` heißt, es passt.
    pub fn grund(&self, k: Kasten) -> Option<String> {
        let soll = (k[2] - k[0]) * (k[3] - k[1]);
        let drin: f64 = self.stuecke.iter().map(|p| ausschnitt(p, k)).sum();
        if drin < soll - FLAECHE {
            return Some("ragt über die Dachfläche hinaus".into());
        }
        self.sperren.iter().find_map(|x| {
            let (d, auf) = x.form.abstand(k);
            if auf {
                Some(x.auf.clone())
            } else {
                (d < x.abstand - TOL).then(|| format!("näher als {} m an {}", zahl(x.abstand, 2), x.name))
            }
        })
    }
}
impl Form {
    /// Kleinster Abstand zum Rechteck und ob es den Bereich überdeckt.
    /// Berühren zählt nicht als Überdeckung.
    fn abstand(&self, k: Kasten) -> (f64, bool) {
        match self {
            Self::Strecke(a, b) => (zur_strecke(k, *a, *b), false),
            Self::Punkt(p) => {
                let innen = p.x > k[0] + TOL && p.x < k[2] - TOL && p.y > k[1] + TOL && p.y < k[3] - TOL;
                (zum_punkt(k, *p), innen)
            }
            Self::Polygon(ring) => {
                let n = ring.len();
                let d = (0..n).map(|i| zur_strecke(k, ring[i], ring[(i + 1) % n])).fold(f64::MAX, f64::min);
                (d, ausschnitt(ring, k) > FLAECHE)
            }
        }
    }
}

fn zum_punkt(k: Kasten, p: Pt) -> f64 {
    let dx = (k[0] - p.x).max(p.x - k[2]).max(0.);
    let dy = (k[1] - p.y).max(p.y - k[3]).max(0.);
    dx.hypot(dy)
}
fn punkt_strecke(p: Pt, a: Pt, b: Pt) -> f64 {
    let (d, l) = (b - a, a.dist(b));
    if l < 1e-12 {
        return p.dist(a);
    }
    let t = (dot(p - a, d) / (l * l)).clamp(0., 1.);
    p.dist(a + d * t)
}
fn zur_strecke(k: Kasten, a: Pt, b: Pt) -> f64 {
    // Teil der Strecke im Rechteck. Gibt es ihn, ist der Abstand null.
    let d = b - a;
    let (mut t0, mut t1) = (0f64, 1f64);
    let mut trifft = true;
    for (p, q) in [(-d.x, a.x - k[0]), (d.x, k[2] - a.x), (-d.y, a.y - k[1]), (d.y, k[3] - a.y)] {
        if p.abs() < 1e-15 {
            trifft &= q >= 0.;
        } else if p < 0. {
            t0 = t0.max(q / p);
        } else {
            t1 = t1.min(q / p);
        }
    }
    if trifft && t0 <= t1 {
        return 0.;
    }
    let ecken = [(k[0], k[1]), (k[2], k[1]), (k[2], k[3]), (k[0], k[3])];
    let ecken = ecken.map(|(x, y)| punkt_strecke(Pt::new(x, y), a, b));
    ecken.into_iter().fold(zum_punkt(k, a).min(zum_punkt(k, b)), f64::min)
}
/// Fläche des Polygons innerhalb des Rechtecks.
fn ausschnitt(ring: &[Pt], k: Kasten) -> f64 {
    let mut p = ring.to_vec();
    for (gx, gy, c) in [(-1., 0., k[0]), (1., 0., -k[2]), (0., -1., k[1]), (0., 1., -k[3])] {
        let f = |q: Pt| gx * q.x + gy * q.y + c;
        let n = p.len();
        let mut neu = Vec::with_capacity(n + 2);
        for i in 0..n {
            let (a, b) = (p[i], p[(i + 1) % n]);
            let (fa, fb) = (f(a), f(b));
            if fa <= 0. {
                neu.push(a);
            }
            if (fa < 0. && fb > 0.) || (fa > 0. && fb < 0.) {
                neu.push(a + (b - a) * (fa / (fa - fb)));
            }
        }
        p = neu;
        if p.len() < 3 {
            return 0.;
        }
    }
    let n = p.len();
    (0..n).map(|i| cross(p[i], p[(i + 1) % n])).sum::<f64>().abs() * 0.5
}

/// Stücke derselben Ebene wie die genannte Dachfläche.
pub(super) fn ebene<'a>(f: &'a [Flaeche], teil: usize, kante: usize) -> Vec<&'a Flaeche> {
    let Some(x) = f.iter().find(|x| (x.teil, x.kante) == (teil, kante)) else {
        return Vec::new();
    };
    let e = x.ebene;
    f.iter()
        .filter(|y| {
            let o = y.ebene;
            (e.gx - o.gx).abs() < 1e-7 && (e.gy - o.gy).abs() < 1e-7 && (e.c - o.c).abs() < 1e-6
        })
        .collect()
}

/// Waagerechte Blickrichtung zu einem Planwinkel ab oben im Uhrzeigersinn.
pub(super) fn blick(grad: f64) -> Pt {
    let (s, c) = grad.to_radians().sin_cos();
    Pt::new(s, -c)
}
/// Planwinkel ab oben im Uhrzeigersinn, 0 bis unter 360.
pub(super) fn planwinkel(p: Pt) -> f64 {
    let g = p.x.atan2(-p.y).to_degrees().rem_euclid(360.);
    if g > 360. - 1e-9 {
        0.
    } else {
        g
    }
}

/// Stelle, die ein anderes Fachteil schon belegt.
pub(super) struct Belegung {
    pub name: String,
    /// Umriss im Grundriss oder eine einzelne Stelle.
    pub ring: Vec<Pt>,
    /// Gilt der eingegebene Abstand zu Hindernissen? Ein Wartungsweg und der
    /// Freiraum eines Anschlagpunkts enthalten ihren Platz schon.
    pub mit_abstand: bool,
}
/// Durchdringungen des Gründachs, Dachfenster, Kamine und andere Einbauten,
/// Wartungswege und Anschlagpunkte eines Dachs.
pub(super) fn belegungen(b: &crate::detail::Book, dach: &str) -> Vec<Belegung> {
    let fest = |(name, ring)| Belegung { name, ring, mit_abstand: true };
    let mut out: Vec<Belegung> = crate::gruendach::durchdringungen(b, dach).into_iter().map(fest).collect();
    out.extend(crate::dacheinbau::umrisse(b, dach).into_iter().map(|x| fest((x.name, x.ring))));
    for x in crate::dachsicherheit::belegte_flaechen(b, dach) {
        match (x.ring.is_empty(), x.ort) {
            (false, _) => out.push(Belegung { name: x.name, ring: x.ring, mit_abstand: false }),
            (true, Some(p)) => out.push(fest((x.name, vec![p]))),
            _ => {}
        }
    }
    out
}

/// Bereitet die Dachfläche für diese Angaben vor. `hoeher` sind andere Dächer
/// mit höherer Traufe. Ihr Umriss ist dort Gebäude und kein freies Dach.
pub(super) fn grund(d: &Dach, a: &Angabe, belegt: &[Belegung], hoeher: &[&Dach]) -> R<Grund> {
    let alle = d.flaechen()?;
    let gruppe = ebene(&alle, a.teil, a.kante);
    let teil = d.teile.get(a.teil);
    let (Some(teil), Some(erste)) = (teil, gruppe.first()) else {
        return Err(format!("{} hat keine Dachfläche {}.", d.name, d.teilname((a.teil, a.kante))));
    };
    if teil.gebogen() {
        return Err(format!(
            "{} ist ein Tonnendach. Ebene Module liegen auf der gebogenen Fläche nicht auf. Eine andere Dachfläche oder Dachform wählen.",
            d.name
        ));
    }
    let neigung = teil.neigung_von(a.kante);
    let (ecke, u, m) = teil.innen_normale(a.kante);
    let (kreuz, flach) = match a.aufstellung {
        Aufstellung::Dachparallel {} if neigung > FLACH_BIS => {
            (Kreuz { a: ecke, u, m, k: 1. / neigung.to_radians().cos() }, false)
        }
        Aufstellung::Aufgestaendert { ausrichtung, .. } | Aufstellung::OstWest { ausrichtung, .. }
            if neigung <= FLACH_BIS => {
            let v = blick(ausrichtung) * -1.;
            (Kreuz { a: ecke, u: Pt::new(v.y, -v.x), m: v, k: 1. }, true)
        }
        Aufstellung::Dachparallel {} => {
            return Err(format!(
                "Die Dachfläche hat nur {}° Neigung. Bis {}° werden Module aufgeständert.",
                zahl(neigung, 1),
                zahl(FLACH_BIS, 0)
            ))
        }
        Aufstellung::Aufgestaendert { .. } | Aufstellung::OstWest { .. } => {
            return Err(format!(
                "Die Dachfläche ist {}° geneigt. Über {}° liegen Module parallel zum Dach.",
                zahl(neigung, 1),
                zahl(FLACH_BIS, 0)
            ))
        }
    };
    let mut sperren = Vec::new();
    raender(d, &alle, &gruppe, flach, |p, q, name| {
        let form = Form::Strecke(kreuz.lokal(p), kreuz.lokal(q));
        sperren.push(Sperre { auf: String::new(), name, abstand: a.abstand.rand, form });
    });
    for g in &d.gauben {
        if !gruppe.iter().any(|x| (x.teil, x.kante) == (g.teil, g.kante)) {
            continue;
        }
        let ring = g.rahmen(d)?.ecken().map(|p| kreuz.lokal(p)).to_vec();
        let name = g.art.titel().to_owned();
        let auf = format!("liegt auf der {name}");
        sperren.push(Sperre { name, auf, abstand: a.abstand.hindernis, form: Form::Polygon(ring) });
    }
    for x in &d.ablaeufe {
        let form = Form::Punkt(kreuz.lokal(x.ort));
        let name = if x.name.starts_with("Ablauf") { x.name.clone() } else { format!("Ablauf {}", x.name) };
        let auf = format!("liegt auf {name}");
        sperren.push(Sperre { name, auf, abstand: a.abstand.hindernis, form });
    }
    for x in belegt {
        let ring: Vec<Pt> = x.ring.iter().map(|p| kreuz.lokal(*p)).collect();
        let form = if let [p] = ring[..] { Form::Punkt(p) } else { Form::Polygon(ring) };
        let abstand = if x.mit_abstand { a.abstand.hindernis } else { 0. };
        sperren.push(Sperre { name: x.name.clone(), auf: format!("liegt auf {}", x.name), abstand, form });
    }
    for x in hoeher {
        let ring = x.umriss.iter().map(|p| kreuz.lokal(*p)).collect();
        let auf = format!("liegt unter {}", x.name);
        sperren.push(Sperre { name: x.name.clone(), auf, abstand: a.abstand.hindernis, form: Form::Polygon(ring) });
    }
    if let Some(b) = a.brandschutz.as_ref().filter(|b| b.abstand > 0.) {
        for k in &b.kanten {
            let ring = brandstreifen(d, *k, b.abstand)?.map(|p| kreuz.lokal(p)).to_vec();
            let auf = format!("liegt im Brandschutzstreifen von {} m an {}", zahl(b.abstand, 2), k.name());
            sperren.push(Sperre { name: String::new(), auf, abstand: 0., form: Form::Polygon(ring) });
        }
    }
    let e = erste.ebene;
    let steil = e.steigung();
    let l = steil.dist(Pt::default());
    Ok(Grund {
        kreuz,
        stuecke: gruppe.iter().map(|x| x.ring.iter().map(|p| kreuz.lokal(*p)).collect()).collect(),
        sperren,
        neigung,
        gefaelle: if l > 0. { steil * (-1. / l) } else { m * -1. },
        ebene: [e.gx, e.gy, e.c],
    })
}

/// Streifen entlang einer Umrisskante, von außerhalb des Überstands bis zum
/// Abstand ab der Außenwandflucht.
pub(super) fn brandstreifen(d: &Dach, k: Dachkante, abstand: f64) -> R<[Pt; 4]> {
    let t = d.teile.get(k.teil).filter(|t| k.kante < t.ring.len());
    let t = t.ok_or_else(|| format!("{} hat keine {}.", d.name, k.name()))?;
    let (a, u, m) = t.innen_normale(k.kante);
    let l = a.dist(t.ring[(k.kante + 1) % t.ring.len()]);
    let aus = d.randmass().max(0.) + 1.;
    let p = |s: f64, t: f64| a + u * s + m * t;
    Ok([p(-aus, -aus), p(l + aus, -aus), p(l + aus, abstand), p(-aus, abstand)])
}

/// Außenrand der Ebene mit der Art der Dachlinie. Kanten zwischen zwei Stücken
/// derselben Ebene gehören nicht dazu.
fn raender(d: &Dach, alle: &[Flaeche], gruppe: &[&Flaeche], flach: bool, mut melden: impl FnMut(Pt, Pt, String)) {
    let l = linien(alle);
    for x in gruppe {
        let n = x.ring.len();
        for i in 0..n {
            let (a, b) = (x.ring[i], x.ring[(i + 1) % n]);
            let lang = a.dist(b);
            if lang < 1e-6 {
                continue;
            }
            let u = (b - a) * (1. / lang);
            let mut ts = vec![0., lang];
            for p in gruppe.iter().flat_map(|y| &y.ring) {
                let t = dot(*p - a, u);
                if t > 1e-6 && t < lang - 1e-6 && cross(u, *p - a).abs() < 1e-6 {
                    ts.push(t);
                }
            }
            ts.sort_by(f64::total_cmp);
            ts.dedup_by(|p, q| (*p - *q).abs() < 1e-9);
            for w in ts.windows(2) {
                let (p, q) = (a + u * w[0], a + u * w[1]);
                let mitte = (p + q) * 0.5;
                // Stücke laufen gegen den Uhrzeigersinn, rechts liegt außen.
                let aussen = mitte + Pt::new(u.y, -u.x) * 1e-4;
                if gruppe.iter().any(|y| innen(&y.ring, aussen)) {
                    continue;
                }
                melden(p, q, randname(d, &l, mitte, flach));
            }
        }
    }
}
fn randname(d: &Dach, l: &[crate::baukoerper::dach::Linie], p: Pt, flach: bool) -> String {
    let art = l.iter().filter(|x| punkt_strecke(p, x.a, x.b) < 1e-4).map(|x| x.art).next();
    match art {
        Some(a @ (Linienart::Grat | Linienart::Kehle | Linienart::Versatz | Linienart::Knick)) => a.titel(),
        _ if d.attika.is_some() => "Attika",
        _ if flach => "Dachrand",
        Some(a) => a.titel(),
        None => "Dachrand",
    }
    .into()
}
