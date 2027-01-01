//! Horizontalkraft am Fuß von Stütze und Wand. EC2 Generation 1.
//! Schubfuge nach 6.2.5, Verankerung der Anschlussbewehrung nach 8.4 und
//! Zug im Fundament aus der Reibung in der Sohle. Die Schnittgrößen kommen aus
//! `kontakt` und `schnitte`. Torsion bleibt offen. Keine Freigabe.
use super::{
    kontakt::{momente, schnitt, Sohle},
    schnitte::{anker_mit_zug, gebrauch, Anker, Gebrauch, Schnitt},
    stahl::{dorn, Planung},
    *,
};

pub(super) const KLASSEN: [&str; 4] = ["sehr glatt", "glatt", "rau", "verzahnt"];
/// Anfang aller Punkte, die ein größeres Fundament nicht behebt.
pub(super) const LASTABTRAG: &str = "Horizontaler Lastabtrag";
/// Ohne Angaben zum Anschluss. Einzelfundament und Streifen unter einer Wand.
const OHNE_ANGABEN: [&str; 2] = [
    "Horizontaler Lastabtrag, Torsion und Anschlussbewehrung separat untersuchen. Die Streifenrechnung erfasst den vertikalen Anteil und die Sohlenmomente.",
    "Horizontaler Lastabtrag, Torsion und Anschlussbewehrung separat untersuchen.",
];
const ES: f64 = 200000.;
/// Ab dieser bezogenen Ausmitte gilt ein Bauteil als überwiegend auf Biegung
/// beansprucht. DIN EN 1992-1-1/NA, NCI zu 1.5.2.
const BIEGUNG: f64 = 3.5;

/// μ, Obergrenze als Anteil von fcd und k1 für Längszug.
struct Beiwerte {
    mu: f64,
    grenze: f64,
    k1_schub: f64,
    k1_stanz: f64,
}
#[derive(Clone, Debug, Serialize)]
pub(super) struct Nachweis {
    pub h_kn: P,
    pub paar: Option<Paar>,
    pub fuge: Option<Fuge>,
    pub zug: Vec<Zug>,
    pub eta_stanzen: Option<f64>,
}
#[derive(Clone, Debug, Serialize)]
pub(super) struct Fuge {
    pub n_kn: f64,
    pub v_kn: f64,
    pub e_mm: P,
    pub fcd_mpa: f64,
    pub mu: f64,
    pub grenze_mpa: f64,
    /// Gedrückte Fläche und Druckkraft, die in den Schubnachweis eingehen.
    pub druck_mm2: f64,
    pub druck_kn: f64,
    /// Klemmkraft aus nicht anderweitig benötigter Anschlussbewehrung.
    pub klemm_kn: f64,
    pub vrd_kn: f64,
    pub eta_v: f64,
    /// Der Beton allein trägt N und M nicht. Die Bewehrung wird gebraucht.
    pub bewehrt: bool,
    /// Ohne Wert, wenn der Querschnitt die Druckkraft nicht aufnimmt.
    pub eta_m: Option<f64>,
    pub einbindung: Einbindung,
    pub mangel: Option<String>,
}
impl Fuge {
    /// Größte Ausnutzung zum Vergleich der Lastfälle.
    pub(super) fn eta(&self) -> f64 {
        self.eta_m.map_or(f64::INFINITY, |m| m.max(self.eta_v))
    }
}
#[derive(Clone, Debug, Serialize)]
pub(super) struct Einbindung {
    pub fbd_mpa: f64,
    /// Länge für fyd einschließlich Querzug.
    pub lb_mm: f64,
    pub min_zug_mm: f64,
    pub min_druck_mm: f64,
    pub zug_mm: f64,
    pub druck_mm: f64,
    /// Anteil der Stahlfläche, der mit fyd verankert ist.
    pub anteil_zug: f64,
    pub anteil_druck: f64,
}
/// Untere Bewehrung eines Kragstreifens mit zusätzlicher Zugkraft.
#[derive(Clone, Debug, Serialize)]
pub(super) struct Zug {
    pub rand: String,
    pub streifen: String,
    pub lage: String,
    pub zug_kn_m: f64,
    pub as_erf: f64,
    pub as_vorh: f64,
    pub eta: f64,
    pub vrd_kn_m: f64,
    pub eta_v: f64,
    pub anker: Option<Anker>,
    pub gzg: Option<Gebrauch>,
}

impl Anschluss {
    /// Die Angaben gelten für den eigenen Eintrag und die genannten Bauteile.
    pub(super) fn gilt(&self, eintrag: &str, ids: &[&str]) -> bool {
        ids.iter().any(|id| {
            *id == eintrag
                || self
                    .bauteile
                    .split([',', ';'])
                    .any(|b| !b.trim().is_empty() && b.trim() == *id)
        })
    }
    /// Werte, ohne die nicht gerechnet werden kann.
    fn fehlt(&self, f: &Fundament, wand: bool) -> Vec<&'static str> {
        let halb = if wand { f.c[1] } else { f.c[0].min(f.c[1]) } / 2.;
        let national = match &self.at {
            None => f.de(),
            Some(w) => {
                !f.de()
                    && bereich(w.mu, 0.1, 1.5)
                    && bereich(w.nu, 0.01, 1.)
                    && bereich(w.k1_schub, 0.01, 1.)
                    && bereich(w.k1_stanz, 0.01, 1.)
                    && beleg(&w.beleg)
            }
        };
        let menge = if wand {
            bereich(self.teilung, self.phi + 20., 500.) && self.teilung <= f.c[0]
        } else {
            self.zahl.iter().all(|n| (2..=20).contains(n))
        };
        [
            (
                KLASSEN.contains(&self.fuge.as_str()),
                "Oberfläche der Fuge angeben.",
            ),
            (
                self.fuge != KLASSEN[3] || f.dg >= 16.,
                "Verzahnte Fuge nur mit Größtkorn ab 16 mm ansetzen.",
            ),
            (
                bereich(self.fck, 12., 50.),
                "Betonfestigkeit von Stütze oder Wand angeben.",
            ),
            (
                bereich(self.phi, 10., 32.) && self.achse > self.phi / 2. && self.achse < halb,
                "Durchmesser und Achsabstand der Anschlussbewehrung angeben.",
            ),
            (menge, "Anzahl oder Teilung der Anschlussbewehrung angeben."),
            (
                bereich(self.schenkel, 0., 5000.)
                    && (self.schenkel == 0. || bereich(self.dorn, dorn(self.phi), 1000.)),
                "Schenkel und Biegerolle der Anschlussbewehrung nach 8.3 angeben.",
            ),
            (
                national,
                "Nationale Beiwerte der Fuge passend zum Land angeben und belegen.",
            ),
        ]
        .into_iter()
        .filter(|(ok, _)| !ok)
        .map(|(_, m)| m)
        .collect()
    }
    /// 6.2.5 (2) mit NDP, 6.2.2 (1) und 6.4.4 (1). Dieselben Werte für μ und ν
    /// wie in `schubfuge`. Die Adhäsion bleibt außer Ansatz.
    fn beiwerte(&self) -> Beiwerte {
        if let Some(w) = &self.at {
            return Beiwerte {
                mu: w.mu,
                grenze: 0.5 * w.nu,
                k1_schub: w.k1_schub,
                k1_stanz: w.k1_stanz,
            };
        }
        let (mu, grenze) = match self.fuge.as_str() {
            "verzahnt" => (0.9, 0.5 * 0.7),
            "rau" => (0.7, 0.5 * 0.5),
            "glatt" => (0.6, 0.5 * 0.2),
            // Sehr glatt: ν = 0, nur Reibung bis 0,1 fcd.
            _ => (0.5, 0.1),
        };
        Beiwerte {
            mu,
            grenze,
            k1_schub: 0.12,
            k1_stanz: 0.10,
        }
    }
    /// Stäbe in mm um die Mitte der Fuge mit Fläche in mm².
    fn staebe(&self, c: P, wand: bool) -> Vec<(P, f64)> {
        let [x, y] = c.map(|c| c / 2. - self.achse);
        let fl = flaeche(self.phi);
        let mut v = vec![];
        if wand {
            // Gleichmäßig verteilt. Bei langen Wänden zu Gruppen gefasst.
            let n = (c[0] / self.teilung).floor();
            let m = n.min(24.);
            for i in 0..m as usize {
                let p = ((i as f64 + 0.5) / m - 0.5) * c[0];
                v.push(([p, -y], fl * n / m));
                v.push(([p, y], fl * n / m));
            }
            return v;
        }
        let ort = |i: usize, n: usize, r: f64| r * (2. * i as f64 / (n - 1) as f64 - 1.);
        for i in 0..self.zahl[0] {
            let q = ort(i, self.zahl[0], y);
            v.push(([-x, q], fl));
            v.push(([x, q], fl));
        }
        for i in 1..self.zahl[1] - 1 {
            let q = ort(i, self.zahl[1], x);
            v.push(([q, -y], fl));
            v.push(([q, y], fl));
        }
        v
    }
    fn einbindung(&self, f: &Fundament, n: &National, p: &Planung) -> Einbindung {
        // Senkrechte Stäbe liegen nach 8.4.2 (2) im guten Verbund, η1 = 1.
        let fbd = verbund(f, n, 1.);
        let grund = self.phi * f.fyk / n.gamma_s / (4. * fbd);
        let lb = grund * if self.querzug { n.faktor_querzug } else { 1. };
        let min = |anteil: f64| {
            (anteil * grund)
                .max(n.lb_min_phi * self.phi)
                .max(n.lb_min_mm)
        };
        // Die Stäbe stehen auf dem unteren Netz.
        let tief = f.h - f.deck[0] - p.lagen[0].phi - p.lagen[1].phi;
        let (druck, zug) = if self.schenkel > 0. {
            let stiel = tief - self.dorn / 2. - self.phi;
            // Hinter der Krümmung höchstens 5 Ø. Sonst wäre der Beton in der
            // Biegung nach 8.3 (3) eigens nachzuweisen.
            let bogen = PI / 4. * (self.dorn + self.phi);
            (stiel, stiel + bogen + self.schenkel.min(5. * self.phi))
        } else {
            (tief, tief)
        };
        // 8.4.4 (1): Mindestlänge bei Druck mit dem Faktor 0,6.
        let (min_zug_mm, min_druck_mm) = (min(n.lb_min_faktor), min(0.6));
        let anteil = |l: f64, min: f64| if l >= min { (l / lb).min(1.) } else { 0. };
        Einbindung {
            fbd_mpa: fbd,
            lb_mm: lb,
            min_zug_mm,
            min_druck_mm,
            zug_mm: zug,
            druck_mm: druck,
            anteil_zug: anteil(zug, min_zug_mm),
            anteil_druck: anteil(druck, min_druck_mm),
        }
    }
}
/// 8.4.2 (2) mit fctd aus fctk;0,05.
fn verbund(f: &Fundament, n: &National, eta1: f64) -> f64 {
    2.25 * eta1 * n.act_b * 0.7 * f.fctm() / n.gamma_c
}

/// Querschnitt der Fuge in mm und MPa. Druck positiv.
struct Querschnitt {
    c: P,
    fcd: f64,
    fyd: f64,
    staebe: Vec<(P, f64)>,
}
/// Kräfte in N, Fläche in mm².
struct Lage {
    eta_m: Option<f64>,
    eta_v: f64,
    vrd: f64,
    druck: f64,
    flaeche: f64,
    klemm: f64,
    bewehrt: bool,
}
impl Lage {
    fn reicht(&self) -> bool {
        self.eta_m.is_some_and(|x| x <= 1. + 1e-8) && self.eta_v <= 1. + 1e-8
    }
}
impl Querschnitt {
    /// 3.1.7 (3): fcd um 10 % kleiner, wenn die Druckzone zum Rand schmaler wird.
    fn fcd(&self, e: P) -> f64 {
        self.fcd * if e[0] > 0. && e[1] > 0. { 0.9 } else { 1. }
    }
    /// Kraft und erste Momente bei Druckrichtung w und Nulllinientiefe x, dazu
    /// die Betonkraft. Spannungsblock 0,8x, ebene Dehnungen, εcu3 = 3,5 ‰.
    fn kraefte(&self, fcd: f64, w: f64, x: f64, anteil: P) -> (Ort, f64) {
        let (sin, cos) = w.sin_cos();
        let [a, b] = self.c.map(|c| c / 2.);
        let rand = a * cos + b * sin;
        let ecken = [[-a, -b], [a, -b], [a, b], [-a, b]];
        let k = momente(&schnitt(&ecken, [0.8 * x - rand, cos, sin]));
        let mut r = k[0].map(|v| v * fcd);
        let beton = r[0];
        for &(p, fl) in &self.staebe {
            let t = rand - p[0] * cos - p[1] * sin;
            let eps = if x <= 2. * rand {
                0.0035 * (x - t) / x
            } else {
                0.00175 * (x - t) / (x - rand)
            };
            let s = (eps * ES).clamp(-self.fyd, self.fyd);
            let kraft = if s < 0. {
                s * fl * anteil[0]
            } else if t < 0.8 * x {
                // Vom Stab verdrängter Beton zählt nicht doppelt.
                (s - fcd) * fl * anteil[1]
            } else {
                s * fl * anteil[1]
            };
            r[0] += kraft;
            r[1] += kraft * p[0];
            r[2] += kraft * p[1];
        }
        (r, beton)
    }
    /// Aufnehmbares Moment in Richtung von e bei fester Druckkraft und die
    /// Druckkraft im Beton. Beides in N und mm.
    fn widerstand(&self, n: f64, e: P, anteil: P) -> Option<P> {
        let fcd = self.fcd(e);
        let l = e[0].hypot(e[1]);
        if l <= 0. {
            return None;
        }
        let u = [e[0] / l, e[1] / l];
        let hoch = self.c[0].hypot(self.c[1]);
        let bei = |w: f64| -> Option<(Ort, f64)> {
            let (mut lo, mut hi) = (1e-6 * hoch, 50. * hoch);
            if self.kraefte(fcd, w, hi, anteil).0[0] < n {
                return None;
            }
            for _ in 0..48 {
                let x = (lo + hi) / 2.;
                if self.kraefte(fcd, w, x, anteil).0[0] < n {
                    lo = x
                } else {
                    hi = x
                }
            }
            Some(self.kraefte(fcd, w, lo, anteil))
        };
        let (r, beton) = if e[1] <= 0. {
            bei(0.)?
        } else if e[0] <= 0. {
            bei(PI / 2.)?
        } else {
            let (mut lo, mut hi) = (0., PI / 2.);
            for _ in 0..30 {
                let w = (lo + hi) / 2.;
                let r = bei(w)?.0;
                if r[1] * u[1] > r[2] * u[0] {
                    lo = w
                } else {
                    hi = w
                }
            }
            bei((lo + hi) / 2.)?
        };
        let m = r[1] * u[0] + r[2] * u[1];
        (m > 0. && beton > 0.).then_some([m, beton])
    }
    /// N und V in N, e in mm. `anteil` gilt für Zug- und Druckstäbe.
    fn lage(&self, w: &Beiwerte, n: f64, v: f64, e: P, anteil: P) -> Lage {
        let fcd = self.fcd(e);
        // 6.2.5 (1) ohne Adhäsion, σn höchstens 0,6 fcd.
        let schub =
            |n: f64, fl: f64| (w.mu * n.min(0.6 * self.fcd * fl)).min(w.grenze * self.fcd * fl);
        // Um die Resultierende gleichmäßig gedrückte Fläche.
        let fl = (self.c[0] - 2. * e[0]).max(0.) * (self.c[1] - 2. * e[1]).max(0.);
        if n <= fcd * fl {
            let mut klemm = 0.;
            let mut vrd = schub(n, fl);
            if v > vrd {
                let stahl: f64 = self.staebe.iter().map(|s| s.1).sum();
                klemm = (stahl * self.fyd * anteil[0]).min(fcd * fl - n);
                vrd = schub(n + klemm, fl);
            }
            return Lage {
                eta_m: Some(n / (fcd * fl)),
                eta_v: v / vrd,
                vrd,
                druck: n,
                flaeche: fl,
                klemm,
                bewehrt: false,
            };
        }
        // Die Bewehrung trägt mit und zählt beim Schub nicht noch einmal.
        // Kleinstmögliche Druckzone ist der Block mit fcd.
        let r = self.widerstand(n, e, anteil);
        let druck = r.map_or(0., |r| r[1].min(n));
        let fl = druck / fcd;
        let vrd = schub(druck, fl);
        Lage {
            eta_m: r.map(|r| n * e[0].hypot(e[1]) / r[0]),
            eta_v: if vrd > 0. { v / vrd } else { 1e6 },
            vrd,
            druck,
            flaeche: fl,
            klemm: 0.,
            bewehrt: true,
        }
    }
}

/// Bruttokraft des Sohldrucks auf einem Kragstreifen bis x vom freien Rand in
/// kN und ihr Abstand vom Schnitt in m.
fn sohldruck(s: &Sohle, i: usize, quer: P, x: f64) -> P {
    let a = i / 2;
    let v = kennung(i);
    let rand = v * s.b_m[a] / 2.;
    let ort = rand - v * x;
    let (mut lo, mut hi) = ([quer[0]; 2], [quer[1]; 2]);
    lo[a] = rand.min(ort);
    hi[a] = rand.max(ort);
    let r = s.rechteck(lo, hi);
    let g = s.g_kpa * (hi[0] - lo[0]) * (hi[1] - lo[1]);
    let kraft = r[0] + g;
    if kraft <= 1e-9 {
        return [0.; 2];
    }
    let moment = r[1 + a] + g * (lo[a] + hi[a]) / 2.;
    [kraft, v * (moment / kraft - ort)]
}

/// Ein Lastfall mit Horizontalkraft und vollständigen Angaben zum Anschluss.
struct Rechnung<'a> {
    f: &'a Fundament,
    a: &'a Anschluss,
    n: &'a National,
    w: Beiwerte,
    s: &'a Sohle,
    l: &'a Last,
    wand: bool,
}
impl Rechnung<'_> {
    fn fuge(&self, e: &mut Ergebnis) -> Fuge {
        let Self {
            f, a, n, w, s, l, ..
        } = self;
        let q = Querschnitt {
            c: f.c,
            fcd: n.acc * f.fck.min(a.fck) / n.gamma_c,
            fyd: f.fyk / n.gamma_s,
            staebe: a.staebe(f.c, self.wand),
        };
        let nk = s.stuetze_kn;
        let v = l.aktion[0].hypot(l.aktion[1]);
        let m = [s.momente_kopf_knm[1], s.momente_kopf_knm[0]];
        let aussen: P = std::array::from_fn(|i| {
            let x = m[i].abs() / nk * 1000.;
            if x < 1e-6 * f.c[i] {
                0.
            } else {
                x
            }
        });
        let b = a.einbindung(f, n, &e.bewehrung);
        if b.zug_mm < b.min_zug_mm {
            anmerkung(
                &mut e.fehler,
                format!(
                    "Anschlussbewehrung · Einbindung {} mm unter der Mindestlänge {} mm.",
                    z(b.zug_mm),
                    z(b.min_zug_mm)
                ),
            );
        }
        let bedarf = a.schenkel + (a.dorn + a.phi) / 2.;
        for i in if self.wand { 2..4 } else { 0..4 } {
            // Winkelhaken der unteren Lage stehen am Rand im Weg.
            let phi = f.lagen[i / 2].phi;
            let haken = if f.endhaken { phi + dorn(phi) / 2. } else { 0. };
            let platz = f.arm(i) + a.achse - f.deck[2 + i] - haken;
            if a.schenkel > 0. && bedarf > platz {
                anmerkung(
                    &mut e.fehler,
                    format!(
                        "Anschlussbewehrung · Schenkel an {} braucht {} mm, verfügbar sind {} mm.",
                        KANTEN[i],
                        z(bedarf),
                        z(platz)
                    ),
                );
            }
        }
        let rechne = |anteil: P| q.lage(w, nk * 1000., v * 1000., aussen, anteil);
        let r = rechne([b.anteil_zug, b.anteil_druck]);
        let mut mangel = None;
        if !r.reicht() {
            let kurz = b.anteil_zug.min(b.anteil_druck) < 1.;
            if kurz && rechne([1.; 2]).reicht() {
                // Ein dickeres Fundament behebt diesen Punkt.
                anmerkung(
                    &mut e.fehler,
                    format!(
                        "Anschlussbewehrung · {} · Einbindung {} mm auf Zug und {} mm auf Druck reicht nicht. Mit {} mm wäre der Anschluss ausreichend.",
                        l.name,
                        z(b.zug_mm),
                        z(b.druck_mm),
                        z(b.lb_mm)
                    ),
                );
            } else {
                let grund = match r.eta_m {
                    None => format!("Druckkraft {} kN in der Fuge nicht aufnehmbar.", z(nk)),
                    Some(x) if x > 1. + 1e-8 => format!(
                        "Anschlussbewehrung für N und M in der Fuge nicht ausreichend (η = {}).",
                        z(x)
                    ),
                    Some(_) => format!(
                        "Schubfuge überschritten, VEd {} kN über VRdi {} kN (η = {}).",
                        z(v),
                        z(r.vrd / 1000.),
                        z(r.eta_v)
                    ),
                };
                let text = format!("{LASTABTRAG} · {} · {grund}", l.name);
                anmerkung(&mut e.fehler, text.clone());
                mangel = Some(text);
            }
        }
        if (0..2).any(|i| aussen[i] >= BIEGUNG * f.c[i]) {
            anmerkung(
                &mut e.offen,
                format!("{LASTABTRAG} · Fuge überwiegend auf Biegung beansprucht (e/h ab 3,5). Querkraft an der Fuge nach NCI zu 6.2.5 gesondert nachweisen."),
            );
        }
        Fuge {
            n_kn: nk,
            v_kn: v,
            e_mm: aussen,
            fcd_mpa: q.fcd,
            mu: w.mu,
            grenze_mpa: w.grenze * q.fcd,
            druck_mm2: r.flaeche,
            druck_kn: r.druck / 1000.,
            klemm_kn: r.klemm / 1000.,
            vrd_kn: r.vrd / 1000.,
            eta_v: r.eta_v,
            bewehrt: r.bewehrt,
            eta_m: r.eta_m,
            einbindung: b,
            mangel,
        }
    }
    /// Zug aus der Reibung in der Sohle. Jeder Kragarm erhält die volle
    /// Horizontalkraft, in Breite und Tiefe verteilt wie der Sohldruck.
    fn zug(&self, q: &Schnitt, e: &mut Ergebnis) -> R<Zug> {
        let Self { f, n, w, s, l, .. } = self;
        let i = KANTEN
            .iter()
            .position(|k| *k == q.rand)
            .ok_or("Kante des Kragstreifens unbekannt.")?;
        let a = i / 2;
        let b = s.b_m[a ^ 1];
        let quer = if q.streifen.ends_with('−') {
            [-b / 2., -b / 2. + q.breite_m]
        } else if q.streifen.ends_with('+') {
            [b / 2. - q.breite_m, b / 2.]
        } else {
            [-b / 2., b / 2.]
        };
        let [ganz, hebel] = sohldruck(s, i, [-b / 2., b / 2.], q.arm_m);
        let teil = sohldruck(s, i, quer, q.arm_m)[0];
        let t = if ganz > 0. {
            l.aktion[a].abs() * (1. / b).max(teil / (ganz * q.breite_m))
                + 6. * l.aktion[a ^ 1].abs() * hebel / (b * b)
        } else {
            0.
        };
        let p = &e.bewehrung.lagen[a];
        let alt = q
            .lagen
            .first()
            .ok_or("Untere Lage des Kragstreifens fehlt.")?;
        let name = format!("{} · {} · {} · {}", l.name, q.rand, LAGEN[a], q.streifen);
        // Die Reibung greift an der Unterkante an, also h − d unter der Achse.
        let zs = (f.h - p.d) / 1000.;
        let m = q.m_unten_knm_m + t * zs;
        let mut r = Zug {
            rand: q.rand.clone(),
            streifen: q.streifen.clone(),
            lage: LAGEN[a].into(),
            zug_kn_m: t,
            as_erf: 0.,
            as_vorh: p.as_mm2_m,
            eta: 0.,
            vrd_kn_m: 0.,
            eta_v: 0.,
            anker: None,
            gzg: None,
        };
        if l.art != "ULS_STR" {
            // Gleichwertiges Moment mit derselben Stahlkraft M/z + T.
            let lang = l.art == "SLS_QP";
            let hebel = (p.d - gebrauch(f, n, p, 1., lang).x_mm / 3.) / 1000.;
            let g = gebrauch(f, n, p, m + t * hebel, lang);
            if l.art == "SLS_CHAR" && (g.sigma_s > n.char_s * f.fyk || g.sigma_c > n.char_c * f.fck)
            {
                anmerkung(
                    &mut e.fehler,
                    format!("{name} · Charakteristische Spannungsgrenze mit Horizontalkraft überschritten."),
                );
            }
            if lang && g.wk_mm > f.wlim {
                anmerkung(
                    &mut e.fehler,
                    format!(
                        "{name} · Rissbreite mit Horizontalkraft {} mm über {} mm.",
                        z(g.wk_mm),
                        z(f.wlim)
                    ),
                );
            }
            if lang && g.sigma_c > n.qp_c * f.fck {
                anmerkung(
                    &mut e.offen,
                    format!("{name} · Nichtlineares Kriechen mit Horizontalkraft prüfen."),
                );
            }
            r.gzg = Some(g);
            return Ok(r);
        }
        let fcd = n.acc * f.fck / n.gamma_c;
        let fyd = f.fyk / n.gamma_s;
        let mu = m * 1e6 / (1000. * fcd * p.d * p.d);
        let xi = n.xi.min(0.0035 / (0.0035 + fyd / ES));
        let arm = p.d / 2. * (1. + (1. - 2. * mu).max(0.).sqrt());
        r.as_erf = (m * 1e6 / (arm * fyd) + t * 1000. / fyd)
            .max(alt.as_min)
            .max(alt.as_zwang);
        r.eta = (r.as_erf / p.as_mm2_m).max(mu / (0.8 * xi * (1. - 0.4 * xi)));
        if r.eta > 1. + 1e-8 {
            anmerkung(
                &mut e.fehler,
                format!(
                    "{name} · Biegung mit Zug aus Horizontalkraft überschritten (η = {}).",
                    z(r.eta)
                ),
            );
        }
        // Zug aus der Reibung zwischen freiem Rand und Schnitt x.
        let vor = |x: f64| {
            if teil > 0. && x > 0. {
                t * sohldruck(s, i, quer, x)[0] / teil
            } else {
                0.
            }
        };
        // 6.2.2 (1) mit σcp = −T/h am Ort der Querkraft, also am Rand oder nach
        // 6.2.1 (8) im Abstand d. Der Abzug gilt auch für vmin.
        let ort = if f.quer_d {
            (q.arm_m - p.d / 1000.).max(0.)
        } else {
            q.arm_m
        };
        let d = p.d.max(e.bewehrung.lagen[a + 2].d);
        r.vrd_kn_m = q.vrd_kn_m - w.k1_schub * vor(ort) / f.h * d;
        r.eta_v = if r.vrd_kn_m > 0. {
            q.v_max_kn_m / r.vrd_kn_m
        } else {
            1e6
        };
        if r.eta_v > 1. + 1e-8 {
            anmerkung(
                &mut e.fehler,
                format!(
                    "{name} · Querkraft mit Zug aus Horizontalkraft überschritten (η = {}).",
                    z(r.eta_v)
                ),
            );
        }
        // 9.8.2.2 (3) mit der Zugkraft, die vor dem Schnitt eingetragen wird. Mit
        // Endhaken gilt sie in jedem untersuchten Schnitt.
        let zi = 0.9 * p.d / 1000.;
        let anker = anker_mit_zug(f, n, s, (i, quer), p, |x| vor(x) * (1. + zs / zi))?;
        if let Some(k) = anker.as_ref().filter(|k| k.eta > 1. + 1e-8) {
            anmerkung(
                &mut e.fehler,
                format!(
                    "{name} · Verankerung mit Zug aus Horizontalkraft · {} von {} mm verfügbar, σsd {} MPa.",
                    z(k.frei_mm),
                    z(k.lb_mm),
                    z(k.sigma_mpa)
                ),
            );
        }
        r.anker = anker;
        Ok(r)
    }
}

/// Statische Aufteilung auf genau zwei symmetrische, gleich steife
/// Lasteinleitungen. Die Richtung der Verbindung ist die Hebelachse.
/// Keine Ableitung eines Torsionswiderstandes aus der Fugenreibung.
#[derive(Clone, Debug, Serialize)]
pub(super) struct Paar {
    pub torsion_knm: f64,
    pub hebel_mm: f64,
    pub achse: &'static str,
    pub kraefte_kn: [P; 2],
    pub eta: f64,
    pub quelle: String,
}
impl Drehpaar {
    fn aufteilen(&self, c: P, h: P, t: f64) -> R<Paar> {
        let i = usize::from(self.y);
        pruefe(beleg(&self.beleg) && self.hebel_mm.is_finite() && self.hebel_mm>0. && self.hebel_mm<c[i]
            && self.rd_kn.is_finite() && self.rd_kn>0.,
            "Torsion · Hebel der beiden Lasteinleitungen innerhalb des Stützenfußes und belegte Tragkraft je Seite erforderlich.")?;
        let kraft = t * 1000. / self.hebel_mm;
        let kraefte_kn = [-1., 1.].map(|s| {
            let mut k = h.map(|v| v / 2.);
            k[1 - i] += if self.y { -s * kraft } else { s * kraft };
            k
        });
        let eta = kraefte_kn
            .iter()
            .map(|k| k[0].hypot(k[1]) / self.rd_kn)
            .fold(0., f64::max);
        pruefe(
            eta.is_finite() && kraft.is_finite(),
            "Torsion · Lasteinleitung nicht auswertbar.",
        )?;
        Ok(Paar {
            torsion_knm: t,
            hebel_mm: self.hebel_mm,
            achse: if self.y { "Y" } else { "X" },
            kraefte_kn,
            eta,
            quelle: self.beleg.clone(),
        })
    }
}

/// Einziger Zugang. `wand` steht für den Streifen unter einer Wand.
/// Ohne Horizontalkraft und Torsion geschieht nichts.
pub(super) fn rechnen(
    f: &Fundament,
    n: &National,
    s: &Sohle,
    l: &Last,
    (schnitte, stanzen): (&[Schnitt], Option<&stanzen::Nachweis>),
    wand: bool,
    e: &mut Ergebnis,
) -> R<Option<Nachweis>> {
    let schub = l.aktion[0].hypot(l.aktion[1]) > 1e-6;
    let torsion = s.torsion_knm.abs() > 1e-6;
    if !schub && !torsion {
        return Ok(None);
    }
    let Some(a) = &f.anschluss else {
        anmerkung(&mut e.offen, OHNE_ANGABEN[usize::from(wand)]);
        return Ok(None);
    };
    if torsion {
        anmerkung(
            &mut e.offen,
            format!("{LASTABTRAG} · Torsion in der Fuge und im Fundament gesondert nachweisen."),
        );
    }
    let h_kn = [l.aktion[0], l.aktion[1]];
    let paar = if !wand && l.art == "ULS_STR" {
        a.drehpaar
            .as_ref()
            .map(|v| v.aufteilen(f.c, h_kn, s.torsion_knm))
            .transpose()?
    } else {
        None
    };
    if let Some(q) = &paar {
        if q.eta > 1. {
            anmerkung(
                &mut e.fehler,
                format!(
                    "{} · Horizontale Lasteinleitung überschritten (η = {}).",
                    l.name,
                    z(q.eta)
                ),
            );
        }
    }
    if !schub {
        return Ok(paar.map(|p| Nachweis {
            h_kn,
            paar: Some(p),
            fuge: None,
            zug: vec![],
            eta_stanzen: None,
        }));
    }
    let fehlt = a.fehlt(f, wand);
    for (ok, m) in [
        (
            beleg(&a.beleg_fuge),
            "Rauigkeit der Fuge nach 6.2.5 (2) belegen.",
        ),
        (
            beleg(&a.beleg),
            "Lage, Querschnitt und Übergreifung der Anschlussbewehrung in Stütze oder Wand belegen.",
        ),
        (
            f.ringe.is_empty(),
            "Durchstanzbewehrung mit Zug aus Horizontalkraft gesondert nachweisen.",
        ),
    ]
    .into_iter()
    .chain(fehlt.iter().map(|m| (false, *m)))
    {
        if !ok {
            anmerkung(&mut e.offen, format!("{LASTABTRAG} · {m}"));
        }
    }
    if !fehlt.is_empty() {
        return Ok(None);
    }
    let r = Rechnung {
        f,
        a,
        n,
        w: a.beiwerte(),
        s,
        l,
        wand,
    };
    let fuge = if l.art == "ULS_STR" {
        Some(r.fuge(e))
    } else {
        None
    };
    let mut zug = Vec::with_capacity(schnitte.len());
    for q in schnitte {
        zug.push(r.zug(q, e)?);
    }
    // Gleichung 6.50 enthält keinen Anteil aus Längszug. Der Abzug aus 6.4.4 (1)
    // gilt hier zusätzlich. Er ändert den kritischen Abstand nicht.
    let eta_stanzen = stanzen.map(|b| {
        let t = zug.iter().map(|q| q.zug_kn_m).fold(0., f64::max);
        let k = &b.kritisch;
        let vrd = k.vrd_mpa - r.w.k1_stanz * t / f.h * 2. * b.d_mm / k.a_mm;
        if vrd > 0. {
            k.ved_mpa / vrd
        } else {
            1e6
        }
    });
    if let Some(x) = eta_stanzen.filter(|x| *x > 1. + 1e-8 && f.ringe.is_empty()) {
        anmerkung(
            &mut e.fehler,
            format!(
                "{} · Durchstanzen mit Zug aus Horizontalkraft überschritten (η = {}).",
                l.name,
                z(x)
            ),
        );
    }
    Ok(Some(Nachweis {
        h_kn,
        paar,
        fuge,
        zug,
        eta_stanzen,
    }))
}

#[cfg(test)]
mod tests;
