//! Treppenformen. Eine Lauflinie mit rechtwinkligen Knickpunkten beschreibt
//! gerade, L- und U-Treppen mit Podest sowie viertel- und halbgewendelte
//! Treppen. Daraus entstehen Auftritte, Podest, Wangen und Geländerlinien.
//! Die gerade Treppe ohne Knick bleibt der bisherige Sonderfall in `Stair`.
use crate::kern::Pt;
use serde::{Deserialize, Serialize};

const EPS: f64 = 1e-7;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Form {
    #[default]
    Gerade,
    LPodest,
    UPodest,
    Viertel,
    Halb,
}
impl Form {
    pub const ALLE: [Form; 5] = [
        Form::Gerade,
        Form::LPodest,
        Form::UPodest,
        Form::Viertel,
        Form::Halb,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Gerade => "Gerade",
            Self::LPodest => "L mit Podest",
            Self::UPodest => "U mit Podest",
            Self::Viertel => "Viertelgewendelt",
            Self::Halb => "Halbgewendelt",
        }
    }
    /// Anzahl der Knickpunkte auf der Lauflinie.
    pub fn knicke(self) -> usize {
        match self {
            Self::Gerade => 0,
            Self::LPodest | Self::Viertel => 1,
            Self::UPodest | Self::Halb => 2,
        }
    }
    pub fn podest(self) -> bool {
        matches!(self, Self::LPodest | Self::UPodest)
    }
    pub fn gerade(self) -> bool {
        self == Self::Gerade
    }
    /// Klicks im Grundriss bis zur fertigen Treppe.
    pub fn klicks(self) -> usize {
        if self.gerade() {
            2
        } else {
            3
        }
    }
}

/// Geländerseiten, links und rechts in Laufrichtung aufwärts. Die Wahl
/// „einseitig“ setzt die freie Seite anhand der Wände des Grundrisses.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Seiten {
    #[default]
    Keine,
    Links,
    Rechts,
    Beide,
}
impl Seiten {
    pub fn label(self) -> &'static str {
        match self {
            Self::Keine => "Kein Geländer",
            Self::Links => "Links",
            Self::Rechts => "Rechts",
            Self::Beide => "Beidseitig",
        }
    }
    pub fn links(self) -> bool {
        matches!(self, Self::Links | Self::Beide)
    }
    pub fn rechts(self) -> bool {
        matches!(self, Self::Rechts | Self::Beide)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Gelaender {
    pub seiten: Seiten,
    /// Höhe über Stufenvorderkante.
    pub hoehe: f64,
}
impl Default for Gelaender {
    fn default() -> Self {
        Self {
            seiten: Seiten::Keine,
            hoehe: 1.0,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Bauart {
    #[default]
    Massiv,
    Holz,
    Stahl,
}
impl Bauart {
    pub const ALLE: [Bauart; 3] = [Bauart::Massiv, Bauart::Holz, Bauart::Stahl];
    pub fn label(self) -> &'static str {
        match self {
            Self::Massiv => "Massivtreppe",
            Self::Holz => "Holztreppe",
            Self::Stahl => "Stahltreppe mit Belag",
        }
    }
    pub fn aufbau(self) -> &'static str {
        match self {
            Self::Massiv => "Stahlbeton-Laufplatte 18 cm, Stein- oder Fliesenbelag",
            Self::Holz => "Eiche, Wangen 5 cm, Trittstufen 4 cm",
            Self::Stahl => "Stahlwangen, Trittstufen aus Holz oder Gitterrost",
        }
    }
    /// Dicke unter der Stufenvorderkante für Schnitt und Mengen.
    pub fn laufplatte(self) -> f64 {
        match self {
            Self::Massiv => 0.18,
            Self::Holz => 0.05,
            Self::Stahl => 0.04,
        }
    }
}

/// Nutzung für den Mindestauftritt gewendelter Stufen nach DIN 18065.
/// An der schmalsten Stelle der Innenseite gelten in Wohngebäuden mit
/// höchstens zwei Wohnungen 5 cm, in anderen Gebäuden 10 cm.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Nutzung {
    #[default]
    Wohnhaus,
    Sonstige,
}
impl Nutzung {
    pub const ALLE: [Nutzung; 2] = [Nutzung::Wohnhaus, Nutzung::Sonstige];
    pub fn label(self) -> &'static str {
        match self {
            Self::Wohnhaus => "Wohngebäude bis 2 Wohnungen",
            Self::Sonstige => "Andere Gebäude",
        }
    }
    /// Mindestauftritt an der Innenseite in m.
    pub fn mindestauftritt(self) -> f64 {
        match self {
            Self::Wohnhaus => 0.05,
            Self::Sonstige => 0.10,
        }
    }
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}
fn nein(v: &bool) -> bool {
    !*v
}
/// Reserve über dem Mindestauftritt, auf die verzogene Stufen ausgelegt werden.
pub const VERZUG_RESERVE: f64 = 0.03;

/// Teilgeschoss, auf dem die Treppe endet (BIM-11). `hoehe` ist die
/// Steighöhe ab dem Fertigfußboden des unteren Geschosses. Sie wird beim
/// Setzen aus der Halbebene übernommen und von den Treppenbefunden geprüft.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ziel {
    pub teil: u32,
    pub hoehe: f64,
}

/// Zusätzliche Angaben zur Treppe. Der Standardwert entspricht genau der
/// bisherigen geraden Treppe und wird nicht gespeichert.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Art {
    pub form: Form,
    /// Knickpunkte der Lauflinie zwischen Antritt und Austritt.
    pub knicke: Vec<Pt>,
    pub gelaender: Gelaender,
    pub bauart: Bauart,
    /// Verzogene Stufen statt Keilstufen in der Innenecke (nur gewendelt).
    #[serde(skip_serializing_if = "nein")]
    pub verzogen: bool,
    /// Gebäudeart für den Mindestauftritt.
    #[serde(skip_serializing_if = "Nutzung::is_default")]
    pub nutzung: Nutzung,
    /// Austritt auf einem Teilgeschoss statt auf dem nächsten Geschoss.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ziel: Option<Ziel>,
}
impl Art {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

/// Ein Auftritt oder das Podest als Grundrissfläche.
#[derive(Clone, Debug, PartialEq)]
pub struct Stufe {
    pub ecken: Vec<Pt>,
    pub podest: bool,
}
impl Stufe {
    pub fn rahmen(&self) -> (Pt, Pt) {
        rahmen(&self.ecken)
    }
    pub fn flaeche(&self) -> f64 {
        let n = self.ecken.len();
        (0..n)
            .map(|i| {
                let (a, b) = (self.ecken[i], self.ecken[(i + 1) % n]);
                a.x * b.y - b.x * a.y
            })
            .sum::<f64>()
            .abs()
            * 0.5
    }
}

pub fn rahmen(p: &[Pt]) -> (Pt, Pt) {
    let mut lo = Pt::new(f64::INFINITY, f64::INFINITY);
    let mut hi = Pt::new(f64::NEG_INFINITY, f64::NEG_INFINITY);
    for q in p {
        lo = Pt::new(lo.x.min(q.x), lo.y.min(q.y));
        hi = Pt::new(hi.x.max(q.x), hi.y.max(q.y));
    }
    (lo, hi)
}
fn einheit(d: Pt) -> Pt {
    d * (1. / d.dist(Pt::default()).max(1e-12))
}
pub(crate) fn links(u: Pt) -> Pt {
    Pt::new(-u.y, u.x)
}
fn kreuz(a: Pt, b: Pt) -> f64 {
    a.x * b.y - a.y * b.x
}
fn skalar(a: Pt, b: Pt) -> f64 {
    a.x * b.x + a.y * b.y
}
/// Richtung nach einer Vierteldrehung.
pub fn drehen(u: Pt, nach_links: bool) -> Pt {
    if nach_links {
        links(u)
    } else {
        Pt::new(u.y, -u.x)
    }
}
/// Rastet eine Richtung auf die nächste Achse.
pub fn achse(d: Pt) -> Pt {
    if d.x.abs() >= d.y.abs() {
        Pt::new(d.x.signum(), 0.)
    } else {
        Pt::new(0., d.y.signum())
    }
}

/// Lauflinie aus Antritt, Knickpunkten und Austritt.
#[derive(Clone, Debug)]
pub struct Linie {
    pub punkte: Vec<Pt>,
    pub breite: f64,
    /// Verzogener Bereich auf der Lauflinie (Lauflänge von, bis). Darin
    /// enden die Stufenkanten innen nicht in der Ecke, sondern verteilt auf
    /// der Innenwange.
    pub zone: Option<(f64, f64)>,
}
impl Linie {
    pub fn new(start: Pt, knicke: &[Pt], end: Pt, breite: f64) -> Self {
        let mut punkte = vec![start];
        punkte.extend_from_slice(knicke);
        punkte.push(end);
        Self { punkte, breite, zone: None }
    }
    /// Verzieht die Stufen aller Wendungen gemeinsam, sodass der Auftritt an
    /// der Innenwange mindestens `ziel` erreicht. Die Kanten bleiben auf der
    /// Lauflinie im gleichen Abstand. Der Bereich wächst, bis das Ziel
    /// erreicht ist oder ein Lauf zu Ende ist.
    pub fn verziehen(mut self, ziel: f64, treads: usize) -> Self {
        let n = self.punkte.len() - 1;
        if n < 2 {
            return self;
        }
        let (w, total) = (self.breite, self.laenge());
        let (c0, c1) = (self.bis(1), self.bis(n - 1));
        let span = c1 - c0;
        // Länge der Innenwange zwischen den Ecken, bei Halbwendel das Auge.
        let innen = if n > 2 { (span - w).max(0.) } else { 0. };
        let g = total / treads.max(1) as f64;
        let r = ziel / g.max(1e-9);
        let grenze = c0.min(total - c1);
        let l = if r < 1. {
            ((w - innen + r * span) / (2. * (1. - r))).max(w * 0.5)
        } else {
            grenze
        }
        .min(grenze);
        if l >= w * 0.5 - 1e-9 {
            self.zone = Some((c0 - l, c1 + l));
        }
        self
    }
    /// Kante senkrecht zur Lauflinie.
    fn quer(&self, s: f64) -> (Pt, Pt) {
        let (p, k) = self.punkt(s);
        let n = links(self.richtung(k)) * (self.breite * 0.5);
        (p + n, p - n)
    }
    /// Stufenkante im verzogenen Bereich. Der innere Endpunkt wandert
    /// gleichmäßig über die Innenwange, der äußere liegt auf der Geraden
    /// durch den Punkt der Lauflinie.
    fn verzogen(&self, s: f64) -> Option<(Pt, Pt)> {
        let (s0, s1) = self.zone?;
        if s <= s0 + 1e-9 || s >= s1 - 1e-9 {
            return None;
        }
        let nach_links = self.linksdrehung(1);
        let v = if nach_links { 1. } else { -1. };
        let (innen, aussen) = (self.seite(v), self.seite(-v));
        let fuss = |s: f64| {
            let (l, r) = self.quer(s);
            if nach_links { l } else { r }
        };
        let (t0, t1) = (param(&innen, fuss(s0)), param(&innen, fuss(s1)));
        let q = auf(&innen, t0 + (t1 - t0) * (s - s0) / (s1 - s0));
        let (p, _) = self.punkt(s);
        let a = strahl(q, p, &aussen).unwrap_or(p);
        Some(if nach_links { (q, a) } else { (a, q) })
    }
    pub fn laenge(&self) -> f64 {
        self.punkte.windows(2).map(|w| w[0].dist(w[1])).sum()
    }
    /// Lauflänge bis zum Knickpunkt `i` (1 ist der erste Knick).
    pub fn bis(&self, i: usize) -> f64 {
        self.punkte[..=i].windows(2).map(|w| w[0].dist(w[1])).sum()
    }
    pub fn richtung(&self, k: usize) -> Pt {
        einheit(self.punkte[k + 1] - self.punkte[k])
    }
    /// Punkt auf der Lauflinie und Abschnitt.
    pub fn punkt(&self, s: f64) -> (Pt, usize) {
        let mut rest = s.max(0.);
        let n = self.punkte.len() - 1;
        for k in 0..n {
            let l = self.punkte[k].dist(self.punkte[k + 1]);
            if rest <= l + EPS || k + 1 == n {
                return (self.punkte[k] + self.richtung(k) * rest.min(l), k);
            }
            rest -= l;
        }
        (self.punkte[n], n - 1)
    }
    /// `true`, wenn die Linie an Knick `i` nach links dreht.
    pub fn linksdrehung(&self, i: usize) -> bool {
        kreuz(self.richtung(i - 1), self.richtung(i)) > 0.
    }
    /// Seitenlinie im Abstand der halben Breite, links (`+1`) oder rechts (`-1`).
    pub fn seite(&self, vorzeichen: f64) -> Vec<Pt> {
        let d = self.breite * 0.5 * vorzeichen;
        let n = self.punkte.len() - 1;
        let mut out = vec![self.punkte[0] + links(self.richtung(0)) * d];
        for i in 1..n {
            let (a, b) = (links(self.richtung(i - 1)), links(self.richtung(i)));
            out.push(self.punkte[i] + (a + b) * d);
        }
        out.push(self.punkte[n] + links(self.richtung(n - 1)) * d);
        out
    }
    /// Prüft rechtwinklige Knicke und ausreichende Abschnittslängen.
    pub fn pruefen(&self, form: Form) -> Result<(), String> {
        let n = self.punkte.len() - 1;
        if n != form.knicke() + 1 {
            return Err(format!("{} braucht {} Knickpunkt(e).", form.label(), form.knicke()));
        }
        for k in 0..n {
            let d = self.punkte[k + 1] - self.punkte[k];
            if d.dist(Pt::default()) < 0.05 || d.x.abs().min(d.y.abs()) > 1e-6 {
                return Err("Treppenläufe nur achsparallel und mindestens 5 cm lang.".into());
            }
        }
        for i in 1..n {
            if skalar(self.richtung(i - 1), self.richtung(i)).abs() > 1e-6 {
                return Err("Knickpunkte nur rechtwinklig.".into());
            }
        }
        let w = self.breite;
        if n == 3 {
            if self.linksdrehung(1) != self.linksdrehung(2) {
                return Err("Beide Wendungen der U-Treppe drehen in dieselbe Richtung.".into());
            }
            if self.punkte[1].dist(self.punkte[2]) < w - EPS {
                return Err("Zwischen den Läufen fehlt Platz. Abstand mindestens eine Laufbreite.".into());
            }
        }
        if n > 1 {
            let erster = self.punkte[0].dist(self.punkte[1]);
            let letzter = self.punkte[n - 1].dist(self.punkte[n]);
            let rand = if form.podest() { w * 0.5 + 0.05 } else { w * 0.5 - EPS };
            if erster < rand || letzter < rand {
                return Err("Ein Lauf ist zu kurz für die Wendung. Knickpunkt verschieben.".into());
            }
        }
        Ok(())
    }
    /// Innenecke einer Wendung und deren Seite.
    fn innenecke(&self, i: usize) -> (Pt, bool) {
        let nach_links = self.linksdrehung(i);
        let (a, b) = (links(self.richtung(i - 1)), links(self.richtung(i)));
        let d = self.breite * 0.5 * if nach_links { 1. } else { -1. };
        (self.punkte[i] + (a + b) * d, nach_links)
    }
    /// Stufenkante bei Lauflänge `s` als Punkt links und rechts.
    pub fn kante(&self, s: f64, gewendelt: bool) -> (Pt, Pt) {
        let (p, k) = self.punkt(s);
        let w = self.breite * 0.5;
        if gewendelt {
            if let Some(k) = self.verzogen(s) {
                return k;
            }
            for i in 1..self.punkte.len() - 1 {
                let c = self.bis(i);
                if (s - c).abs() < w - 1e-9 {
                    let (innen, nach_links) = self.innenecke(i);
                    let aussen = self.seite(if nach_links { -1. } else { 1. });
                    let aussen_pt = strahl(innen, p, &aussen).unwrap_or(p);
                    return if nach_links {
                        (innen, aussen_pt)
                    } else {
                        (aussen_pt, innen)
                    };
                }
            }
        }
        let n = links(self.richtung(k));
        (p + n * w, p - n * w)
    }
    /// Fläche zwischen zwei Stufenkanten.
    pub fn flaeche(&self, a: f64, b: f64, gewendelt: bool) -> Vec<Pt> {
        let (la, ra) = self.kante(a, gewendelt);
        let (lb, rb) = self.kante(b, gewendelt);
        let (l, r) = (self.seite(1.), self.seite(-1.));
        let mut out = vec![la];
        let (ta, tb) = (param(&l, la), param(&l, lb));
        out.extend(zwischen(&l, ta, tb));
        out.push(lb);
        out.push(rb);
        let (ta, tb) = (param(&r, ra), param(&r, rb));
        let mut rechts = zwischen(&r, ta, tb);
        rechts.reverse();
        out.extend(rechts);
        out.push(ra);
        let mut clean: Vec<Pt> = Vec::with_capacity(out.len());
        for q in out {
            if clean.last().is_none_or(|v| v.dist(q) > 1e-9) {
                clean.push(q)
            }
        }
        while clean.len() > 1 && clean[0].dist(*clean.last().unwrap()) < 1e-9 {
            clean.pop();
        }
        clean
    }
    /// Lauflängen von Vorder- und Hinterkante jedes Auftritts. `treads` ist
    /// die Zahl der Steigungen minus eins. Das Podest zählt als ein Auftritt
    /// auf seiner Höhe. Liefert auch, ob der Abschnitt ein Podest ist.
    pub fn teilung(&self, form: Form, treads: usize) -> Vec<(f64, f64, bool)> {
        let total = self.laenge();
        let treads = treads.max(1);
        let n = self.punkte.len() - 1;
        if !form.podest() || n < 2 || treads < 3 {
            let g = total / treads as f64;
            return (0..treads)
                .map(|j| (j as f64 * g, (j + 1) as f64 * g, false))
                .collect();
        }
        let half = self.breite * 0.5;
        let (la, lb) = (self.bis(1) - half, self.bis(n - 1) + half);
        let (f1, f2) = (la.max(0.), (total - lb).max(0.));
        let flights = treads - 1;
        let n1 = ((f1 / (f1 + f2).max(1e-9)) * flights as f64)
            .round()
            .clamp(1., (flights - 1) as f64) as usize;
        let (g1, g2) = (f1 / n1 as f64, f2 / (flights - n1) as f64);
        let mut out = Vec::with_capacity(treads);
        for j in 0..n1 {
            out.push((j as f64 * g1, (j + 1) as f64 * g1, false));
        }
        out.push((la, lb, true));
        for j in 0..flights - n1 {
            out.push((lb + j as f64 * g2, lb + (j + 1) as f64 * g2, false));
        }
        out
    }
    /// Auftritte und Podest als Grundrissflächen.
    pub fn stufen(&self, form: Form, treads: usize) -> Vec<Stufe> {
        let gewendelt = !form.gerade() && !form.podest();
        self.teilung(form, treads)
            .into_iter()
            .map(|(a, b, podest)| Stufe {
                ecken: self.flaeche(a, b, gewendelt),
                podest,
            })
            .collect()
    }
    /// Auftritte mit Vorder- und Hinterkante und den Wangenzügen links und
    /// rechts. Grundlage für Körper, Schnitt und Mindestauftritt.
    pub fn abschnitte(&self, form: Form, treads: usize) -> Vec<Abschnitt> {
        let gewendelt = !form.gerade() && !form.podest();
        let (l, r) = (self.seite(1.), self.seite(-1.));
        let zug = |poly: &[Pt], a: Pt, b: Pt| {
            let mut out = vec![a];
            out.extend(zwischen(poly, param(poly, a), param(poly, b)));
            out.push(b);
            out.dedup_by(|x, y| x.dist(*y) < 1e-9);
            out
        };
        self.teilung(form, treads)
            .into_iter()
            .map(|(a, b, podest)| {
                let (la, ra) = self.kante(a, gewendelt);
                let (lb, rb) = self.kante(b, gewendelt);
                Abschnitt {
                    ecken: self.flaeche(a, b, gewendelt),
                    podest,
                    vorne: (la, ra),
                    hinten: (lb, rb),
                    links: zug(&l, la, lb),
                    rechts: zug(&r, ra, rb),
                }
            })
            .collect()
    }
    /// Innenecken aller Wendungen, bei gewendelten Treppen der Treffpunkt der
    /// Keilstufen.
    pub fn innenecken(&self) -> Vec<Pt> {
        (1..self.punkte.len() - 1).map(|i| self.innenecke(i).0).collect()
    }
}

/// Ein Auftritt oder das Podest mit seinen Kanten. `vorne` und `hinten` sind
/// jeweils (links, rechts) in Laufrichtung, `links` und `rechts` die Wangenzüge
/// von vorn nach hinten.
#[derive(Clone, Debug, PartialEq)]
pub struct Abschnitt {
    pub ecken: Vec<Pt>,
    pub podest: bool,
    pub vorne: (Pt, Pt),
    pub hinten: (Pt, Pt),
    pub links: Vec<Pt>,
    pub rechts: Vec<Pt>,
}
impl Abschnitt {
    pub fn laenge(zug: &[Pt]) -> f64 {
        zug.windows(2).map(|w| w[0].dist(w[1])).sum()
    }
    /// Lage eines Punkts zwischen Vorderkante (0) und Hinterkante (1).
    /// Bei Keilstufen das Verhältnis der Abstände zu beiden Kanten.
    pub fn anteil(&self, q: Pt) -> f64 {
        let abstand = |(a, b): (Pt, Pt)| {
            let d = b - a;
            let l = d.dist(Pt::default());
            if l < 1e-12 {
                q.dist(a)
            } else {
                (kreuz(d, q - a) / l).abs()
            }
        };
        let (f, h) = (abstand(self.vorne), abstand(self.hinten));
        if f + h < 1e-12 {
            0.
        } else {
            (f / (f + h)).clamp(0., 1.)
        }
    }
}

/// Parameter eines Punkts auf einer Polylinie (Abstand ab Anfang).
fn param(poly: &[Pt], q: Pt) -> f64 {
    let mut best = (f64::INFINITY, 0.);
    let mut acc = 0.;
    for w in poly.windows(2) {
        let d = w[1] - w[0];
        let l = d.dist(Pt::default());
        let t = if l < 1e-12 {
            0.
        } else {
            (skalar(q - w[0], d) / (l * l)).clamp(0., 1.)
        };
        let e = (w[0] + d * t).dist(q);
        if e < best.0 - 1e-12 {
            best = (e, acc + t * l)
        }
        acc += l;
    }
    best.1
}
/// Punkt der Polylinie im Abstand `t` ab Anfang.
fn auf(poly: &[Pt], t: f64) -> Pt {
    let mut rest = t.max(0.);
    for w in poly.windows(2) {
        let l = w[0].dist(w[1]);
        if rest <= l {
            return w[0] + einheit(w[1] - w[0]) * rest;
        }
        rest -= l;
    }
    *poly.last().unwrap()
}
/// Innere Eckpunkte der Polylinie zwischen zwei Parametern.
fn zwischen(poly: &[Pt], a: f64, b: f64) -> Vec<Pt> {
    let mut out = vec![];
    let mut acc = 0.;
    for i in 1..poly.len().saturating_sub(1) {
        acc += poly[i - 1].dist(poly[i]);
        if acc > a + 1e-9 && acc < b - 1e-9 {
            out.push(poly[i])
        }
    }
    out
}
/// Schnitt des Strahls von `a` durch `b` mit der Polylinie hinter `b`.
fn strahl(a: Pt, b: Pt, poly: &[Pt]) -> Option<Pt> {
    let d = b - a;
    let mut best: Option<(f64, Pt)> = None;
    for w in poly.windows(2) {
        let e = w[1] - w[0];
        let den = kreuz(d, e);
        if den.abs() < 1e-12 {
            continue;
        }
        let t = kreuz(w[0] - a, e) / den;
        let u = kreuz(w[0] - a, d) / den;
        if t >= 1. - 1e-9 && (-1e-9..=1. + 1e-9).contains(&u) && best.is_none_or(|v| t < v.0) {
            best = Some((t, a + d * t))
        }
    }
    best.map(|v| v.1)
}

/// Grundrissentwurf einer Form aus Antritt, Laufrichtung und Auftrittsmaß.
/// `erster` ist die Zahl der Auftritte im ersten Lauf, `auge` der freie
/// Abstand zwischen den Läufen einer U-Form.
#[derive(Clone, Copy, Debug)]
pub struct Entwurf {
    pub start: Pt,
    pub richtung: Pt,
    pub breite: f64,
    pub treads: usize,
    pub auftritt: f64,
    pub nach_links: bool,
    pub erster: Option<usize>,
    pub auge: f64,
}
impl Entwurf {
    /// Knickpunkte und Austritt.
    pub fn anlegen(&self, form: Form) -> Result<(Vec<Pt>, Pt), String> {
        let u = achse(self.richtung);
        let (w, g, t) = (self.breite, self.auftritt, self.treads.max(2));
        let u2 = drehen(u, self.nach_links);
        let s = self.start;
        let flights = t.saturating_sub(1).max(2);
        let n1 = |vorgabe: usize, max: usize| {
            self.erster.unwrap_or(vorgabe).clamp(1, max.max(1))
        };
        let out = match form {
            Form::Gerade => (vec![], s + u * (t as f64 * g)),
            Form::LPodest => {
                let n = n1(flights.div_ceil(2), flights - 1);
                let k = s + u * (n as f64 * g + w * 0.5);
                (vec![k], k + u2 * (w * 0.5 + (flights - n) as f64 * g))
            }
            Form::UPodest => {
                let n = n1(flights.div_ceil(2), flights - 1);
                let k1 = s + u * (n as f64 * g + w * 0.5);
                let k2 = k1 + u2 * (w + self.auge.max(0.));
                (vec![k1, k2], k2 - u * (w * 0.5 + (flights - n) as f64 * g))
            }
            Form::Viertel => {
                let total = t as f64 * g;
                let n = n1(t.div_ceil(2), t - 1);
                let l1 = (n as f64 * g).max(w * 0.5);
                let k = s + u * l1;
                (vec![k], k + u2 * (total - l1))
            }
            Form::Halb => {
                let total = t as f64 * g;
                let m = w + self.auge.max(0.);
                let n = n1(((t as f64 * g - m) / (2. * g)).round().max(1.) as usize, t - 1);
                let l1 = (n as f64 * g).max(w * 0.5);
                let k1 = s + u * l1;
                let k2 = k1 + u2 * m;
                (vec![k1, k2], k2 - u * (total - l1 - m))
            }
        };
        let linie = Linie::new(s, &out.0, out.1, w);
        linie.pruefen(form)?;
        Ok(out)
    }
    /// Erster Lauf aus einem geklickten Knickpunkt.
    pub fn erster_aus(&self, form: Form, knick: Pt) -> usize {
        let l = skalar(knick - self.start, achse(self.richtung)).max(0.);
        let l = if form.podest() { l - self.breite * 0.5 } else { l };
        (l / self.auftritt.max(1e-6)).round().max(1.) as usize
    }
}
