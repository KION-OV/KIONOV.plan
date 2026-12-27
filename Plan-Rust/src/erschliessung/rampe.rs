//! Geometrie der Rampe. Aus Lauflinie, Breite, größter Lauflänge und
//! Podestlänge entstehen Läufe und Podeste. Alle Läufe haben dieselbe
//! Steigung, Podeste liegen waagrecht. Jeder Richtungswechsel ist ein Podest.
use super::flaechen::{abziehen, vereinigen};
use super::{zahl, EPS, EPS_FLAECHE, R};
use crate::kern::Pt;
use crate::platte::flaeche;
use crate::treppe::oeffnung::KOPFHOEHE;

/// Kürzester Lauf im Grundriss. Kürzere Reste zählen zum Podest.
pub(super) const MIN_LAUF: f64 = 0.5;

/// Rechteckiges Stück der Rampe, längs von `a` nach `b`.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Stueck {
    pub lauf: bool,
    pub a: Pt,
    pub b: Pt,
    /// Ecken links und rechts am Anfang, dann rechts und links am Ende.
    pub ecken: [Pt; 4],
    /// Höhe am Anfang und am Ende über dem unteren Ende der Rampe.
    pub z: [f64; 2],
}
impl Stueck {
    fn neu(lauf: bool, a: Pt, b: Pt, breite: f64, z: [f64; 2]) -> Self {
        let l = a.dist(b);
        let n = Pt::new(-(b.y - a.y) / l, (b.x - a.x) / l) * (breite / 2.);
        Self { lauf, a, b, ecken: [a + n, a - n, b - n, b + n], z }
    }
    pub fn laenge(&self) -> f64 {
        self.a.dist(self.b)
    }
    /// Teilstück zwischen den Anteilen `t0` und `t1` der Länge.
    fn teil(&self, t0: f64, t1: f64) -> Self {
        let p = |t: f64| self.a + (self.b - self.a) * t;
        let z = |t: f64| self.z[0] + (self.z[1] - self.z[0]) * t;
        let breite = self.ecken[0].dist(self.ecken[1]);
        Self::neu(self.lauf, p(t0), p(t1), breite, [z(t0), z(t1)])
    }
    /// Höhe an einem Punkt des Stücks.
    fn hoehe(&self, p: Pt) -> f64 {
        let (d, l) = (self.b - self.a, self.laenge());
        let t = ((p.x - self.a.x) * d.x + (p.y - self.a.y) * d.y) / (l * l);
        self.z[0] + (self.z[1] - self.z[0]) * t.clamp(0., 1.)
    }
    /// Teilt an der Höhe `z`, wenn sie im Stück liegt.
    fn geteilt(&self, z: f64) -> Vec<Self> {
        let [u, o] = self.z;
        if z <= u + EPS || z >= o - EPS {
            return vec![self.clone()];
        }
        let t = (z - u) / (o - u);
        vec![self.teil(0., t), self.teil(t, 1.)]
    }
    /// Platte dieses Stücks. Am unteren Ende läuft sie keilförmig auf dem
    /// Boden aus.
    pub fn koerper(&self, dicke: f64) -> Vec<Koerper> {
        self.geteilt(dicke)
            .into_iter()
            .filter(|s| s.z[1] > EPS)
            .map(|s| {
                let [u, o] = s.z;
                let oben = [u, u, o, o];
                Koerper { ecken: s.ecken, unten: oben.map(|z| (z - dicke).max(0.)), oben }
            })
            .collect()
    }
}

/// Seitlicher Rand der Rampe für Handlauf und Geländer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Seite {
    pub a: Pt,
    pub b: Pt,
    pub z: [f64; 2],
}
impl Seite {
    /// Wahre Länge.
    pub fn laenge(&self) -> f64 {
        self.a.dist(self.b).hypot(self.z[1] - self.z[0])
    }
}

/// Körper zwischen Ober- und Unterkante über einem Rechteck.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Koerper {
    pub ecken: [Pt; 4],
    /// Unterkante je Ecke.
    pub unten: [f64; 4],
    pub oben: [f64; 4],
}
impl Koerper {
    pub fn volumen(&self) -> f64 {
        // Ober- und Unterseite sind eben, über dem Rechteck gilt das Mittel.
        let dicke: f64 = (0..4).map(|i| self.oben[i] - self.unten[i]).sum::<f64>() / 4.;
        flaeche(&self.ecken) * dicke
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Verlauf {
    pub stuecke: Vec<Stueck>,
    pub seiten: Vec<Seite>,
    /// Summe der geneigten Läufe im Grundriss.
    pub lauflaenge: f64,
    pub laeufe: usize,
    pub podeste: usize,
    /// Höhe je Meter Lauflänge.
    pub steigung: f64,
    pub hoehe: f64,
}

/// Lauflinie ohne Zwischenpunkte auf gerader Strecke.
fn vereinfacht(p: &[Pt]) -> R<Vec<Pt>> {
    if !(2..=64).contains(&p.len()) {
        return Err("Die Lauflinie braucht mindestens zwei und höchstens 64 Punkte.".into());
    }
    if p.iter().any(|q| !q.x.is_finite() || !q.y.is_finite() || q.x.abs() > 1e5 || q.y.abs() > 1e5) {
        return Err("Alle Punkte der Lauflinie brauchen endliche Koordinaten.".into());
    }
    let mut out = vec![p[0]];
    for &q in &p[1..] {
        let a = out[out.len() - 1];
        let (dx, dy) = ((q.x - a.x).abs(), (q.y - a.y).abs());
        if dx < 1e-6 && dy < 1e-6 {
            return Err("Zwei Punkte der Lauflinie liegen aufeinander.".into());
        }
        if dx > 1e-6 && dy > 1e-6 {
            return Err("Die Lauflinie verläuft nur waagrecht und senkrecht im Plan.".into());
        }
        // Kleinste Abweichungen aus gerundeten Eingaben glätten.
        let q = if dx > dy { Pt::new(q.x, a.y) } else { Pt::new(a.x, q.y) };
        if out.len() > 1 {
            let v = out[out.len() - 2];
            let (d, e) = (a - v, q - a);
            if (d.x * e.y - d.y * e.x).abs() < 1e-9 {
                if d.x * e.x + d.y * e.y < 0. {
                    return Err("Die Lauflinie läuft auf sich selbst zurück. Für eine Kehre einen Zwischenpunkt neben dem Lauf setzen.".into());
                }
                out.pop();
            }
        }
        out.push(q);
    }
    Ok(out)
}

struct Bau {
    breite: f64,
    stuecke: Vec<Stueck>,
    seiten: Vec<Seite>,
}
impl Bau {
    fn gerade(&mut self, lauf: bool, a: Pt, b: Pt) {
        let s = Stueck::neu(lauf, a, b, self.breite, [0.; 2]);
        let e = s.ecken;
        self.seiten.push(Seite { a: e[0], b: e[3], z: [0.; 2] });
        self.seiten.push(Seite { a: e[1], b: e[2], z: [0.; 2] });
        self.stuecke.push(s);
    }
    /// Podest am Richtungswechsel in `m`, Ankunft in Richtung `d`, weiter in
    /// Richtung `e`. Offen bleiben die Ankunfts- und die Abgangsseite.
    fn ecke(&mut self, m: Pt, d: Pt, e: Pt) {
        let h = self.breite / 2.;
        let s = Stueck::neu(false, m - d * h, m + d * h, self.breite, [0.; 2]);
        let q = s.ecken;
        self.seiten.push(Seite { a: q[3], b: q[2], z: [0.; 2] });
        // Die Seite gegenüber dem Abgang.
        let links = (q[0].x - m.x) * e.x + (q[0].y - m.y) * e.y < 0.;
        let (a, b) = if links { (q[0], q[3]) } else { (q[1], q[2]) };
        self.seiten.push(Seite { a, b, z: [0.; 2] });
        self.stuecke.push(s);
    }
}

impl Verlauf {
    pub fn neu(punkte: &[Pt], breite: f64, lauf: f64, podest: f64, hoehe: f64) -> R<Self> {
        if !(breite > 0. && lauf > 0. && podest > 0. && hoehe > 0. && hoehe.is_finite()) {
            return Err("Breite, Lauflänge, Podestlänge und Höhe liegen über 0.".into());
        }
        let k = vereinfacht(punkte)?;
        let n = k.len() - 1;
        let mut bau = Bau { breite, stuecke: Vec::new(), seiten: Vec::new() };
        let richtung = |i: usize| (k[i + 1] - k[i]) * k[i].dist(k[i + 1]).recip();
        for i in 0..n {
            let d = richtung(i);
            let (vorn, hinten) = (i > 0, i + 1 < n);
            let halb = |an: bool| if an { breite / 2. } else { 0. };
            // Ist das Podest länger als die Rampe breit, setzt es sich in
            // beide Läufe fort.
            let mehr = |an: bool| if an { (podest - breite).max(0.) / 2. } else { 0. };
            let anfang = k[i] + d * halb(vorn);
            let frei = k[i].dist(k[i + 1]) - halb(vorn) - halb(hinten);
            let am = |s: f64| anfang + d * s;
            if vorn && hinten && frei < -1e-6 {
                return Err(format!(
                    "Zwischen zwei Richtungswechseln liegen mindestens {} m, sonst überdecken sich die Läufe.",
                    zahl(breite, 2)
                ));
            }
            let geneigt = frei - mehr(vorn) - mehr(hinten);
            if geneigt < MIN_LAUF - 1e-6 {
                if !(vorn && hinten) {
                    return Err(format!(
                        "Der {} Abschnitt der Lauflinie ist zu kurz für einen Lauf neben dem Podest.",
                        if vorn { "letzte" } else { "erste" }
                    ));
                }
                if frei > 1e-6 {
                    bau.gerade(false, am(0.), am(frei));
                }
            } else {
                if mehr(vorn) > EPS {
                    bau.gerade(false, am(0.), am(mehr(vorn)));
                }
                let je = |m: usize| (geneigt - (m - 1) as f64 * podest) / m as f64;
                let mut m = 1;
                while je(m) > lauf + 1e-6 {
                    m += 1;
                }
                let l = je(m);
                if l < MIN_LAUF - 1e-6 {
                    return Err("Zwischen den Podesten bliebe kein Lauf übrig. Podestlänge oder größte Lauflänge ändern.".into());
                }
                let mut s = mehr(vorn);
                for j in 0..m {
                    if j > 0 {
                        bau.gerade(false, am(s), am(s + podest));
                        s += podest;
                    }
                    bau.gerade(true, am(s), am(s + l));
                    s += l;
                }
                if mehr(hinten) > EPS {
                    bau.gerade(false, am(s), am(s + mehr(hinten)));
                }
            }
            if hinten {
                bau.ecke(k[i + 1], d, richtung(i + 1));
            }
        }
        let Bau { mut stuecke, mut seiten, .. } = bau;
        let lauflaenge: f64 = stuecke.iter().filter(|s| s.lauf).map(Stueck::laenge).sum();
        if lauflaenge < EPS {
            return Err("Die Rampe hat keinen geneigten Lauf.".into());
        }
        let steigung = hoehe / lauflaenge;
        let mut z = 0.;
        for (s, rand) in stuecke.iter_mut().zip(seiten.chunks_mut(2)) {
            let o = if s.lauf { z + s.laenge() * steigung } else { z };
            s.z = [z, o];
            for x in rand {
                x.z = [z, o];
            }
            z = o;
        }
        // Rundungsreste am oberen Ende vermeiden.
        if let Some(s) = stuecke.last_mut() {
            s.z[1] = hoehe;
        }
        let konturen: Vec<Vec<Pt>> = stuecke.iter().map(|s| s.ecken.to_vec()).collect();
        let summe: f64 = konturen.iter().map(|k| flaeche(k)).sum();
        let belegt: f64 = vereinigen(&konturen).iter().map(|t| super::flaechen::inhalt(t)).sum();
        if summe - belegt > EPS_FLAECHE {
            return Err("Die Rampe überdeckt sich selbst. Die Lauflinie weiter auseinanderziehen.".into());
        }
        let gruppen = |lauf: bool| {
            let wechsel = stuecke.windows(2).filter(|w| w[0].lauf != w[1].lauf && w[1].lauf == lauf).count();
            wechsel + usize::from(stuecke[0].lauf == lauf)
        };
        Ok(Self { laeufe: gruppen(true), podeste: gruppen(false), stuecke, seiten, lauflaenge, steigung, hoehe })
    }

    /// Länge aller Podeste entlang der Lauflinie.
    pub fn podestlaenge(&self) -> f64 {
        self.stuecke.iter().filter(|s| !s.lauf).map(Stueck::laenge).sum()
    }
    /// Fläche im Grundriss, Gegenprobe zum Volumen.
    #[cfg(test)]
    pub fn grundflaeche(&self) -> f64 {
        self.stuecke.iter().map(|s| flaeche(&s.ecken)).sum()
    }
    /// Begehbare Fläche, Läufe in der Neigung gemessen.
    pub fn belag(&self) -> f64 {
        self.stuecke
            .iter()
            .map(|s| {
                let l = s.laenge();
                flaeche(&s.ecken) * l.hypot(s.z[1] - s.z[0]) / l
            })
            .sum()
    }
    /// Wahre Länge beider Seiten.
    pub fn seitenlaenge(&self) -> f64 {
        self.seiten.iter().map(Seite::laenge).sum()
    }
    /// Rampenplatte aus allen Stücken.
    pub fn koerper(&self, dicke: f64) -> Vec<Koerper> {
        self.stuecke.iter().flat_map(|s| s.koerper(dicke)).collect()
    }
    /// Stücke, deren Kopfhöhe unter der Decke in `frei` Metern über dem
    /// unteren Ende kleiner als 2,10 m wäre.
    fn zu_oeffnen(&self, frei: f64) -> Vec<Vec<Pt>> {
        let grenze = frei - KOPFHOEHE;
        self.stuecke
            .iter()
            .flat_map(|s| s.geteilt(grenze))
            .filter(|s| s.z[1] > grenze + EPS)
            .map(|s| s.ecken.to_vec())
            .collect()
    }
    /// Kontur der nötigen Deckenöffnung bis zum oberen Ende der Rampe.
    pub fn oeffnung(&self, frei: f64) -> R<Vec<Pt>> {
        let teile = vereinigen(&self.zu_oeffnen(frei));
        match teile.as_slice() {
            [t] if t.len() == 1 => Ok(crate::platte::decke::werkzeug::ausrichten(t[0].clone())),
            [t] if t.len() > 1 => {
                Err("Die Deckenöffnung würde eine Insel umschließen. Die Rampe öffnen oder als zwei Rampen anlegen.".into())
            }
            _ => Err("Für die Rampe lässt sich keine zusammenhängende Deckenöffnung bilden.".into()),
        }
    }
    /// Kleinste Kopfhöhe unter einer Decke mit dieser Kontur und Unterkante
    /// über dem unteren Ende. `None`, wenn kein Teil der Rampe überdeckt ist.
    pub fn kopfhoehe(&self, decke: Option<&[Pt]>, loecher: &[Vec<Pt>], unterkante: f64) -> Option<f64> {
        let mut hoch: Option<f64> = None;
        for s in &self.stuecke {
            for teil in abziehen(&s.ecken, decke, loecher) {
                for p in &teil[0] {
                    let z = s.hoehe(*p);
                    hoch = Some(hoch.map_or(z, |h: f64| h.max(z)));
                }
            }
        }
        hoch.map(|z| unterkante - z)
    }
    /// Alle Stücke, an der Höhe `z` geteilt.
    pub fn geteilt_bei(&self, z: f64) -> Vec<Stueck> {
        self.stuecke.iter().flat_map(|s| s.geteilt(z)).collect()
    }
    /// Alle Stücke als Vielecke.
    pub fn konturen(&self) -> Vec<Vec<Pt>> {
        self.stuecke.iter().map(|s| s.ecken.to_vec()).collect()
    }
}
