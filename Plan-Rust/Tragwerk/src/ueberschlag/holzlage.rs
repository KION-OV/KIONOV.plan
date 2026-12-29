//! LIVE-05 · Holzbalkendecken und Sparrenlagen im Überschlag.
//!
//! PLAN gibt die Achsen vor. Hier entstehen daraus Auflager, Lasten und
//! Spannweiten. Bemessen wird mit [`crate::holzbau::ueberschlag`].
use super::{
    dachwind::{Huelle, Windwert},
    nutzlast_bei,
    raster::Aufgabe,
    stab::{abtragen, kreuzung, lot, Glied, Stab, Ziel},
    standort::Windansatz,
    NAH, P2,
};
use crate::holzbau::ueberschlag::{biegestab, Dauerlast, Holz, Werte, WICHTE};
use std::collections::BTreeMap;

/// Balkenlage einer Decke. Achsen im Grundriss in m.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Balkenlage {
    /// Balkenrichtung in rad.
    pub richtung: f64,
    /// Eigengewicht samt Balken in kN/m².
    pub gewicht: f64,
    pub breite: f64,
    pub hoehe: f64,
    pub abstand: f64,
    pub balken: Vec<[P2; 2]>,
    pub wechsel: Vec<[P2; 2]>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sparrenart {
    Sparren,
    Wechsel,
    /// Grat- oder Kehlsparren. Er gilt als Auflager und bleibt selbst offen.
    Schraeg,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Sparren {
    pub art: Sparrenart,
    /// Enden an der Dachhaut, unten zuerst. Höhe über dem Bezugsgeschoss.
    pub von: [f64; 3],
    pub bis: [f64; 3],
    /// Einzugsbreite im Grundriss in m.
    pub einzug: f64,
}
/// Sparrenlage eines geneigten Dachs.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Dachlage {
    pub token: String,
    pub name: String,
    /// Bezugsgeschoss des Dachs.
    pub ebene: usize,
    /// Kennungen der Dachflächen, an die Wände anschließen.
    pub flaechen: Vec<String>,
    pub breite: f64,
    pub hoehe: f64,
    pub abstand: f64,
    /// Dicke des ganzen Dachaufbaus in m.
    pub aufbau: f64,
    /// Ständige Last ohne Sparren in kN/m² Dachfläche.
    pub gewicht: f64,
    pub sparren: Vec<Sparren>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grund {
    Biegung,
    Querkraft,
    Durchbiegung,
    Druck,
}
/// Ergebnis des ungünstigsten Stabs einer Gruppe.
#[derive(Clone, Debug, PartialEq)]
pub struct Stabwert {
    pub auslastung: f64,
    pub grund: Grund,
    pub biegung: f64,
    pub querkraft: f64,
    pub durchbiegung: f64,
    pub spannweite: f64,
    /// Kleinste ausreichende Höhe in m, sofern bis 32 cm eine reicht.
    pub reicht: Option<f64>,
    /// Kennungen der Wände und Träger darunter.
    pub lager: Vec<String>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Holzlage {
    pub token: String,
    pub name: String,
    pub geschoss: usize,
    /// Breite, Höhe und Achsabstand in m.
    pub masse: [f64; 3],
    /// Größte Spannweite entlang der Stäbe in m.
    pub spannweite: f64,
    /// Durchgehende Balken oder Sparren.
    pub regel: Option<Stabwert>,
    /// Wechsel und die Stäbe, auf denen sie liegen.
    pub auswechslung: Option<Stabwert>,
    pub anzahl: usize,
    pub ohne_auflager: usize,
    /// Der First oder ein Grat gilt als Auflager, obwohl keines gezeichnet ist.
    pub angenommen: bool,
    pub offen: Option<String>,
    /// LIVE-06 · Abheben durch Wind, nur bei geneigten Dächern.
    pub wind: Option<Windwert>,
    /// Warum der Wind hier trotz Angabe nicht gerechnet ist.
    pub wind_offen: Option<String>,
}
impl Holzlage {
    pub fn auslastung(&self) -> Option<f64> {
        [&self.regel, &self.auswechslung]
            .into_iter()
            .flatten()
            .map(|w| w.auslastung)
            .max_by(f64::total_cmp)
    }
}

/// Höchste Balken in PLAN in m.
const HOECHSTENS: f64 = 0.32;
const GERADE: f64 = 1e-6;

/// LIVE-06 · Schnee und Wind auf ein Dach.
#[derive(Clone, Copy, Debug)]
pub(super) struct Dachklima<'a> {
    /// Schnee auf flachem Dach in kN/m².
    pub schnee: f64,
    pub hoch: bool,
    pub wind: Option<&'a Windansatz>,
}
/// Schnee wirkt unter 1000 m Meereshöhe kurz, darüber mittellang und zu einem
/// Fünftel dauernd. DIN EN 1995-1-1/NA Tab. NA.1, DIN EN 1990/NA Tab. NA.A.1.1.
pub(super) fn schneedauer(hoch: bool) -> Dauerlast {
    Dauerlast {
        kurz: !hoch,
        psi2: if hoch { 0.2 } else { 0. },
    }
}

pub(super) fn laenge(s: &[P2; 2]) -> f64 {
    (s[1][0] - s[0][0]).hypot(s[1][1] - s[0][1])
}
fn punkt(s: &[P2; 2], x: f64) -> P2 {
    let t = x / laenge(s).max(1e-9);
    [s[0][0] + t * (s[1][0] - s[0][0]), s[0][1] + t * (s[1][1] - s[0][1])]
}
/// Liegt `s` mit einem Ende auf `k`? Zurück kommen beide Stellen.
fn am_ende(s: &[P2; 2], k: &[P2; 2], tol: f64) -> Option<(f64, f64)> {
    let x = kreuzung(s, k, [tol, tol])?;
    (x <= 0.15 || x >= laenge(s) - 0.15).then(|| (x, lot(k, punkt(s, x)).0))
}

/// Größter der drei Nachweise.
pub(super) fn groesster(w: &Werte) -> (f64, Grund) {
    [
        (w.biegung, Grund::Biegung),
        (w.schub, Grund::Querkraft),
        (w.verformung, Grund::Durchbiegung),
    ]
    .into_iter()
    .max_by(|a, b| a.0.total_cmp(&b.0))
    .unwrap_or((0., Grund::Biegung))
}

/// Viele Stäbe gleichen sich. Jeder wird nur einmal bemessen.
struct Pruefer {
    holz: Holz,
    dauer: Dauerlast,
    bekannt: BTreeMap<Vec<i64>, Result<Werte, String>>,
}
impl Pruefer {
    fn wert(&mut self, s: &Stab) -> Result<Werte, String> {
        let rund = |v: f64| (v * 1e4).round() as i64;
        let mut key = vec![rund(s.laenge), s.lager.len() as i64, s.strecken.len() as i64];
        key.extend(s.lager.iter().map(|x| rund(*x)));
        for ([a, b], [g, q]) in &s.strecken {
            key.extend([*a, *b, *g, *q].map(rund));
        }
        for (x, [g, q]) in &s.einzeln {
            key.extend([*x, *g, *q].map(rund));
        }
        let (holz, dauer) = (self.holz, self.dauer);
        self.bekannt
            .entry(key)
            .or_insert_with(|| biegestab(&holz, s, dauer))
            .clone()
    }
}
#[derive(Clone, Copy, PartialEq)]
enum Gruppe {
    Regel,
    Auswechslung,
}
struct Schlimmster {
    werte: Werte,
    feld: Stab,
    ziele: [Ziel; 2],
    cos: f64,
}

/// Bemisst alle Stäbe, denen `gruppe` eine Gruppe und einen Neigungskosinus gibt.
fn bewerten(
    l: &mut Holzlage,
    (glieder, kraefte): (&[Glied], &[Option<Vec<P2>>]),
    dauer: Dauerlast,
    gruppe: &dyn Fn(usize) -> Option<(Gruppe, f64)>,
    name: &dyn Fn(usize) -> Option<String>,
    rechnen: bool,
) {
    let [b, h, _] = l.masse;
    let holz = |h: f64| Holz { b, h, bsh: false };
    let mut pruefer = Pruefer {
        holz: holz(h),
        dauer,
        bekannt: BTreeMap::new(),
    };
    let mut schlimm: [Option<Schlimmster>; 2] = [None, None];
    for (i, g) in glieder.iter().enumerate() {
        let Some((gruppe, cos)) = gruppe(i) else {
            continue;
        };
        l.anzahl += 1;
        if kraefte[i].is_none() {
            l.ohne_auflager += 1;
            continue;
        }
        let s = g.stab.geneigt(cos);
        l.spannweite = l.spannweite.max(s.spannweite());
        if !rechnen {
            continue;
        }
        for (k, feld) in s.felder().into_iter().enumerate() {
            match pruefer.wert(&feld) {
                Ok(werte) => {
                    let ziel = &mut schlimm[usize::from(gruppe == Gruppe::Auswechslung)];
                    if ziel
                        .as_ref()
                        .is_none_or(|z| groesster(&z.werte).0 < groesster(&werte).0)
                    {
                        *ziel = Some(Schlimmster {
                            werte,
                            feld,
                            ziele: [g.ziele[k], g.ziele[k + 1]],
                            cos,
                        });
                    }
                }
                Err(grund) => {
                    l.offen.get_or_insert(grund);
                }
            }
        }
    }
    let ergebnis = |s: Schlimmster| {
        let (auslastung, grund) = groesster(&s.werte);
        let reicht = if auslastung <= 1. {
            Some(h)
        } else {
            let stufen = ((HOECHSTENS - h) / 0.02 + 1e-6).max(0.) as usize;
            (1..=stufen).map(|n| h + 0.02 * n as f64).find(|&neu| {
                let mut feld = s.feld.clone();
                let mehr = WICHTE * b * (neu - h) * s.cos;
                feld.strecken.push(([0., feld.laenge], [mehr, 0.]));
                biegestab(&holz(neu), &feld, dauer).is_ok_and(|w| groesster(&w).0 <= 1.)
            })
        };
        Stabwert {
            auslastung,
            grund,
            biegung: s.werte.biegung,
            querkraft: s.werte.schub,
            durchbiegung: s.werte.verformung,
            spannweite: s.feld.spannweite(),
            reicht,
            lager: s
                .ziele
                .iter()
                .filter_map(|z| match z {
                    Ziel::Fest(nr) => name(*nr),
                    Ziel::Stab(..) => None,
                })
                .collect(),
        }
    };
    let [regel, auswechslung] = schlimm;
    l.regel = regel.map(ergebnis);
    l.auswechslung = auswechslung.map(ergebnis);
}

/// Teil einer Linienlast im Streifen eines Balkens. Quer stehende Wände geben
/// eine Einzellast, längs stehende eine Streckenlast.
fn auf_streifen(s: &[P2; 2], breite: f64, w: &[P2; 2], last: P2, stab: &mut Stab) {
    let l = laenge(s);
    let u = [(s[1][0] - s[0][0]) / l, (s[1][1] - s[0][1]) / l];
    let lokal = |p: P2| {
        let d = [p[0] - s[0][0], p[1] - s[0][1]];
        [d[0] * u[0] + d[1] * u[1], u[0] * d[1] - u[1] * d[0]]
    };
    let (a, b) = (lokal(w[0]), lokal(w[1]));
    let (mut t0, mut t1) = (0_f64, 1_f64);
    for (i, lo, hi) in [(1, -breite / 2., breite / 2.), (0, 0., l)] {
        let d = b[i] - a[i];
        if d.abs() < GERADE {
            if a[i] < lo || a[i] >= hi {
                return;
            }
            continue;
        }
        let (x, y) = ((lo - a[i]) / d, (hi - a[i]) / d);
        t0 = t0.max(x.min(y));
        t1 = t1.min(x.max(y));
    }
    if t1 - t0 < GERADE {
        return;
    }
    let kraft = last.map(|v| v * laenge(w) * (t1 - t0));
    let stelle = |t: f64| a[0] + t * (b[0] - a[0]);
    let x0 = stelle(t0).min(stelle(t1)).max(0.);
    let x1 = stelle(t0).max(stelle(t1)).min(l);
    if x1 - x0 < 0.05 {
        stab.einzeln.push(((x0 + x1) / 2., kraft));
    } else {
        stab.strecken.push(([x0, x1], kraft.map(|v| v / (x1 - x0))));
    }
}

/// Balken und Wechsel einer Decke. `namen` gehört zu `a.lager`, `auflast` ist
/// der Fußbodenaufbau in kN/m².
pub(super) fn balkendecke(
    b: &Balkenlage,
    a: &Aufgabe,
    namen: &[String],
    auflast: f64,
    dauer: Dauerlast,
    rechnen: bool,
) -> Holzlage {
    let eigen = WICHTE * b.breite * b.hoehe;
    let schichten = (b.gewicht - eigen / b.abstand).max(0.) + auflast;
    let n = b.balken.len();
    let achsen: Vec<[P2; 2]> = b.balken.iter().chain(&b.wechsel).copied().collect();
    let mut glieder: Vec<Glied> = achsen
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let wand = a.lager.iter().enumerate();
            let mut gefunden: Vec<_> = wand
                .filter_map(|(nr, w)| Some((kreuzung(s, w, [NAH, 0.15])?, Ziel::Fest(nr))))
                .collect();
            // Ausgewechselte Balken liegen auf dem Wechsel, der Wechsel auf
            // den beiden Nachbarbalken.
            let andere = if i < n { n..achsen.len() } else { 0..n };
            gefunden.extend(andere.filter_map(|k| {
                let (x, y) = am_ende(s, &achsen[k], b.breite + 0.02)?;
                Some((x, Ziel::Stab(k, y)))
            }));
            Glied::neu(laenge(s), gefunden)
        })
        .collect();
    let mut traegt = vec![false; glieder.len()];
    for g in &glieder {
        for z in &g.ziele {
            if let Ziel::Stab(k, _) = z {
                traegt[*k] = true;
            }
        }
    }
    for (i, (g, s)) in glieder.iter_mut().zip(&achsen).enumerate() {
        let l = g.stab.laenge;
        if i >= n {
            g.stab.strecken.push(([0., l], [eigen, 0.]));
            continue;
        }
        let teile = (l / 0.25).ceil().max(1.) as usize;
        let mut lauf: Vec<([f64; 2], f64)> = vec![];
        for k in 0..teile {
            let x = [k, k + 1].map(|k| l * k as f64 / teile as f64);
            let q = nutzlast_bei(a, punkt(s, (x[0] + x[1]) / 2.));
            match lauf.last_mut() {
                Some(r) if r.1 == q => r.0[1] = x[1],
                _ => lauf.push((x, q)),
            }
        }
        let g_je_m = schichten * b.abstand + eigen;
        g.stab
            .strecken
            .extend(lauf.into_iter().map(|(x, q)| (x, [g_je_m, q * b.abstand])));
        for (w, last) in &a.linien {
            auf_streifen(s, b.abstand, w, *last, &mut g.stab);
        }
        for (p, last) in &a.einzeln {
            let (x, d) = lot(s, *p);
            if d <= b.abstand / 2. {
                g.stab.einzeln.push((x, *last));
            }
        }
    }
    let kraefte = abtragen(&mut glieder);
    let mut out = Holzlage {
        masse: [b.breite, b.hoehe, b.abstand],
        ..Default::default()
    };
    let gruppe = |i: usize| {
        let leer = i >= n && !traegt[i];
        if leer || glieder[i].stab.laenge < 0.5 {
            None
        } else if traegt[i] {
            Some((Gruppe::Auswechslung, 1.))
        } else {
            Some((Gruppe::Regel, 1.))
        }
    };
    let name = |nr: usize| namen.get(nr).cloned();
    bewerten(&mut out, (&glieder, &kraefte), dauer, &gruppe, &name, rechnen);
    out
}

/// Kombinationsbeiwert ψ0 für Wind, DIN EN 1990/NA Tab. NA.A.1.1 und NTC 2018
/// Tab. 2.5.I.
const PSI0_WIND: f64 = 0.6;
/// Der ungünstigere zweier Lastfälle. Die Höhe muss für beide reichen.
fn schlimmer(a: Option<Stabwert>, b: Option<Stabwert>) -> Option<Stabwert> {
    let (Some(a), Some(b)) = (&a, &b) else {
        return a.or(b);
    };
    let reicht = a.reicht.zip(b.reicht).map(|(a, b)| a.max(b));
    let groesser = if b.auslastung > a.auslastung { b } else { a };
    Some(Stabwert {
        reicht,
        ..groesser.clone()
    })
}

/// Mögliches Auflager eines Dachs: Wand, Kniestock oder Pfette.
pub(super) struct Fest {
    pub linie: [P2; 2],
    /// Oberkante über Projekt-Null in m.
    pub oben: f64,
    /// Die Wand schließt in PLAN oben an dieses Dach an.
    pub anschluss: bool,
    pub token: String,
}
/// Formbeiwert μ1 nach DIN EN 1991-1-3 Tabelle 5.2, Neigung in Grad.
pub(super) fn formbeiwert(neigung: f64) -> f64 {
    if neigung <= 30. {
        0.8
    } else {
        (0.8 * (60. - neigung) / 30.).max(0.)
    }
}
/// So weit in m darf die Oberkante eines Auflagers von der Dachunterseite
/// abweichen. Der Sparren liegt über Lattung und Verkleidung.
const HOEHENTOLERANZ: f64 = 0.5;
/// Nummer eines Auflagers, das nur angenommen ist.
const ANNAHME: usize = usize::MAX;

/// Sparren mit Auflagern, Lasten und Spannweiten. Zurück kommen auch die Kräfte
/// auf die Auflager mit ihrer Stelle im Grundriss. Wind geht in die Sparren
/// ein, aber nicht in diese Kräfte.
pub(super) fn dachstuhl(
    d: &Dachlage,
    ffb: f64,
    fest: &[Fest],
    klima: Dachklima,
    rechnen: bool,
) -> (Holzlage, Vec<(usize, P2, P2)>) {
    let achsen: Vec<[P2; 2]> = d
        .sparren
        .iter()
        .map(|s| [[s.von[0], s.von[1]], [s.bis[0], s.bis[1]]])
        .collect();
    let cos: Vec<f64> = d
        .sparren
        .iter()
        .zip(&achsen)
        .map(|(s, a)| {
            let l = laenge(a);
            (l / l.hypot(s.bis[2] - s.von[2]).max(1e-9)).clamp(0.05, 1.)
        })
        .collect();
    let richtung = |i: usize| {
        let (a, l) = (&achsen[i], laenge(&achsen[i]).max(1e-9));
        [(a[1][0] - a[0][0]) / l, (a[1][1] - a[0][1]) / l]
    };
    // Höhe der Dachhaut an einer Stelle der Achse.
    let haut = |i: usize, x: f64| {
        let s = &d.sparren[i];
        s.von[2] + (s.bis[2] - s.von[2]) * x / laenge(&achsen[i]).max(1e-9)
    };
    // Im First treffen sich die oberen Enden gegenüberliegender Sparren.
    let first = |i: usize| {
        let (p, u) = (d.sparren[i].bis, richtung(i));
        d.sparren.iter().enumerate().any(|(k, s)| {
            let v = richtung(k);
            k != i
                && s.art == Sparrenart::Sparren
                && u[0] * v[0] + u[1] * v[1] < 0.
                && (s.bis[0] - p[0]).hypot(s.bis[1] - p[1]) <= d.abstand + 0.05
                && (s.bis[2] - p[2]).abs() < 0.05
        })
    };
    let leer: Vec<Glied> = d
        .sparren
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let (a, l) = (&achsen[i], laenge(&achsen[i]));
            let mut gefunden = vec![];
            let gegenart = match s.art {
                Sparrenart::Schraeg => return Glied::neu(l, gefunden),
                Sparrenart::Sparren => Sparrenart::Wechsel,
                Sparrenart::Wechsel => Sparrenart::Sparren,
            };
            if s.art == Sparrenart::Sparren {
                for (nr, f) in fest.iter().enumerate() {
                    let Some(x) = kreuzung(a, &f.linie, [0.1, 0.15]) else {
                        continue;
                    };
                    let unterseite = ffb + haut(i, x) - d.aufbau / cos[i];
                    if f.anschluss || (f.oben - unterseite).abs() <= HOEHENTOLERANZ {
                        gefunden.push((x, Ziel::Fest(nr)));
                    }
                }
            }
            for (k, o) in d.sparren.iter().enumerate() {
                if o.art == gegenart {
                    // Dachteile übereinander stützen sich nicht.
                    if let Some((x, y)) = am_ende(a, &achsen[k], 0.05) {
                        if (haut(i, x) - haut(k, y)).abs() < 0.1 {
                            gefunden.push((x, Ziel::Stab(k, y)));
                        }
                    }
                } else if o.art == Sparrenart::Schraeg {
                    for (x, p) in [(0., a[0]), (l, a[1])] {
                        if lot(&achsen[k], p).1 <= 0.05 {
                            gefunden.push((x, Ziel::Fest(ANNAHME)));
                        }
                    }
                }
            }
            if s.art == Sparrenart::Sparren && first(i) {
                gefunden.push((l, Ziel::Fest(ANNAHME)));
            }
            Glied::neu(l, gefunden)
        })
        .collect();
    let mut traegt = vec![false; leer.len()];
    let mut angenommen = false;
    for g in &leer {
        for z in &g.ziele {
            match z {
                Ziel::Stab(k, _) => traegt[*k] = true,
                Ziel::Fest(nr) => angenommen |= *nr == ANNAHME,
            }
        }
    }
    // Ständige Last und Schnee je Sparren in kN je m Grundriss.
    let grundlast: Vec<P2> = d
        .sparren
        .iter()
        .zip(&cos)
        .map(|(s, cos)| {
            let mu = formbeiwert(cos.acos().to_degrees());
            [
                (s.einzug * d.gewicht + WICHTE * d.breite * d.hoehe) / cos,
                s.einzug * klima.schnee * mu / formbeiwert(0.),
            ]
        })
        .collect();
    // Trägt einen Lastfall ab: Anteil des Schnees und dazu der Wind je Sparren.
    let lastfall = |schnee: f64, wind: &dyn Fn(usize) -> Vec<(P2, f64)>| {
        let mut glieder = leer.clone();
        for (i, (g, s)) in glieder.iter_mut().zip(&d.sparren).enumerate() {
            if s.art != Sparrenart::Sparren {
                continue;
            }
            let l = g.stab.laenge;
            g.stab.strecken.push(([0., l], [grundlast[i][0], schnee * grundlast[i][1]]));
            let wind = wind(i).into_iter().map(|(x, w)| (x, [0., w]));
            g.stab.strecken.extend(wind);
        }
        let kraefte = abtragen(&mut glieder);
        (glieder, kraefte)
    };
    let (glieder, kraefte) = lastfall(1., &|_| vec![]);
    let mut out = Holzlage {
        token: d.token.clone(),
        name: d.name.clone(),
        geschoss: d.ebene,
        masse: [d.breite, d.hoehe, d.abstand],
        angenommen,
        ..Default::default()
    };
    let gruppe = |i: usize| {
        let zaehlt = d.sparren[i].art == Sparrenart::Sparren && glieder[i].stab.laenge >= 0.5;
        let g = if traegt[i] { Gruppe::Auswechslung } else { Gruppe::Regel };
        zaehlt.then_some((g, cos[i]))
    };
    let name = |nr: usize| fest.get(nr).map(|f| f.token.clone());
    let dauer = schneedauer(klima.hoch);
    bewerten(&mut out, (&glieder, &kraefte), dauer, &gruppe, &name, rechnen);
    // LIVE-06 · Wind zusammen mit Schnee, DIN EN 1990 Gl. 6.10.
    let huelle = klima.wind.filter(|_| rechnen).map(|w| Huelle::neu(d, ffb, w));
    match huelle {
        Some(Ok(h)) => {
            let ende = |i: usize| match leer[i].stab.lager[..] {
                [a, .., b] => [a, b],
                _ => [0., leer[i].stab.laenge],
            };
            let psi0 = if klima.hoch { 0.7 } else { 0.5 };
            for [schnee, wind] in [[1., PSI0_WIND], [psi0, 1.]] {
                let druck = |i: usize| -> Vec<(P2, f64)> {
                    let w = h.druck(&achsen[i], cos[i], d.sparren[i].einzug, ende(i));
                    w.into_iter().map(|(x, w)| (x, wind * w)).collect()
                };
                let (glieder, kraefte) = lastfall(schnee, &druck);
                // Wind ist die kürzere Last und bestimmt die Festigkeit.
                let dauer = Dauerlast { kurz: true, ..dauer };
                let mut fall = Holzlage {
                    masse: out.masse,
                    ..Default::default()
                };
                bewerten(&mut fall, (&glieder, &kraefte), dauer, &gruppe, &name, true);
                out.regel = schlimmer(out.regel.take(), fall.regel);
                out.auswechslung = schlimmer(out.auswechslung.take(), fall.auswechslung);
                out.offen = out.offen.take().or(fall.offen);
            }
            let mut wert = h.wert();
            for lage in h.soglagen() {
                let sog = |i: usize| {
                    let feld = leer[i].stab.spannweite() / cos[i];
                    let flaeche = d.sparren[i].einzug * feld / 2.;
                    h.sog(lage, &achsen[i], [cos[i], d.sparren[i].einzug], ende(i), flaeche)
                };
                let (glieder, kraefte) = lastfall(0., &sog);
                for (i, g) in glieder.iter().enumerate() {
                    if kraefte[i].is_none() || d.sparren[i].art != Sparrenart::Sparren {
                        continue;
                    }
                    // Quer zum Sparren, denn so zieht der Wind an der Verbindung.
                    let Some(r) = g.stab.geneigt(cos[i]).reaktionen() else {
                        continue;
                    };
                    for (z, kraft) in g.ziele.iter().zip(r) {
                        if let Ziel::Fest(nr) = z {
                            wert.auflager(kraft, h.am_giebel(&achsen[i]), name(*nr));
                        }
                    }
                }
            }
            out.wind = Some(wert);
        }
        Some(Err(grund)) => out.wind_offen = Some(grund),
        None => {}
    }
    let mut ab = vec![];
    for (i, r) in kraefte.iter().enumerate() {
        let Some(r) = r else { continue };
        let g = &glieder[i];
        for ((x, z), f) in g.stab.lager.iter().zip(&g.ziele).zip(r) {
            if let Ziel::Fest(nr) = z {
                if *nr != ANNAHME {
                    ab.push((*nr, punkt(&achsen[i], *x), *f));
                }
            }
        }
    }
    (out, ab)
}
