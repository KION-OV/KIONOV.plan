//! Ausgleich der Messpunkte und Bestandsschnitt. Der Schnitt verwendet die
//! Wandform aus BIM-10 mit der gemessenen Neigung und zieht die Nischen ab.
//! Er hängt nur am Befund, nie am aktuellen Entwurf.
use super::*;
use crate::baukoerper::wandform::{Profile, Section, Wall};

const EPS: f64 = 1e-9;

/// Ausgeglichene Wandmitte: Versatz am Fuß, Neigung und größte Restabweichung.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Ausgleich {
    pub versatz: f64,
    pub neigung: f64,
    pub rest: f64,
}

/// Mitte der Wand, wie sie ein einzelner Messpunkt nahelegt.
fn mitte(wand: &Item, m: &Messpunkt) -> f64 {
    m.lage - (m.seite.q() - 0.5) * wand.thick
}

pub(crate) fn ausgleichen(wand: &Item, punkte: &[Messpunkt]) -> R<Ausgleich> {
    let laenge = wand.a.dist(wand.b);
    if punkte.is_empty() {
        return Ok(Ausgleich { versatz: 0., neigung: 0., rest: 0. });
    }
    for m in punkte {
        if ![m.station, m.hoehe, m.lage].iter().all(|v| v.is_finite())
            || m.station < -1e-6
            || m.station > laenge + 1e-6
            || m.hoehe < 0.
            || m.hoehe > wand.height + 1e-6
            || m.lage.abs() > 3.
        {
            return Err(format!(
                "Messpunkt bei {} m / {} m liegt außerhalb der Wand.",
                ansicht::komma(m.station, 3),
                ansicht::komma(m.hoehe, 3)
            ));
        }
    }
    let n = punkte.len() as f64;
    let z0 = punkte.iter().map(|m| m.hoehe).sum::<f64>() / n;
    let u0 = punkte.iter().map(|m| mitte(wand, m)).sum::<f64>() / n;
    let (min, max) = punkte
        .iter()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), m| (a.min(m.hoehe), b.max(m.hoehe)));
    let neigung = if max - min < 0.05 {
        0.
    } else {
        let szz: f64 = punkte.iter().map(|m| (m.hoehe - z0).powi(2)).sum();
        let szu: f64 = punkte
            .iter()
            .map(|m| (m.hoehe - z0) * (mitte(wand, m) - u0))
            .sum();
        szu / szz
    };
    let versatz = u0 - neigung * z0;
    let rest = punkte
        .iter()
        .map(|m| (mitte(wand, m) - versatz - neigung * m.hoehe).abs())
        .fold(0., f64::max);
    if neigung.abs() > 0.65 || versatz.abs() > 1. {
        return Err("Die Messpunkte ergeben keine plausible Wandlage.".into());
    }
    Ok(Ausgleich { versatz, neigung, rest })
}

impl Wandbefund {
    /// Neuer Befund aus Wandkopie und Messung. Neigung und Versatz folgen
    /// allein aus den Messpunkten.
    pub fn aus_messung(
        wand: Item,
        oeffnungen: Vec<Item>,
        ebene: usize,
        messpunkte: Vec<Messpunkt>,
        nischen: Vec<Nische>,
        quelle: Quelle,
    ) -> R<Self> {
        let a = ausgleichen(&wand, &messpunkte)?;
        if a.rest > GRENZE {
            return Err(format!(
                "Wand #{} · Messpunkte weichen bis {:.0} mm von einer ebenen Wandfläche ab (Grenze {:.0} mm). Messung prüfen.",
                wand.id,
                a.rest * 1000.,
                GRENZE * 1000.
            ));
        }
        let b = Self {
            wand,
            oeffnungen,
            ebene,
            neigung: a.neigung,
            versatz: a.versatz,
            messpunkte,
            nischen,
            quelle,
        };
        b.schnitt()?;
        Ok(b)
    }
    pub fn ausgleich(&self) -> Ausgleich {
        ausgleichen(&self.wand, &self.messpunkte).unwrap_or(Ausgleich {
            versatz: self.versatz,
            neigung: self.neigung,
            rest: f64::NAN,
        })
    }
    /// Wandform des Bestands, gebaut aus der Kopie bei der Aufnahme.
    pub fn schnitt(&self) -> R<Bestandsschnitt> {
        let w = &self.wand;
        if !(self.neigung.is_finite() && self.versatz.is_finite() && self.versatz.abs() <= 1.) {
            return Err("Neigung oder Versatz ungültig.".into());
        }
        let d = w.b - w.a;
        let l = w.a.dist(w.b);
        if l < 0.04 {
            return Err("Die Wand ist zu kurz.".into());
        }
        let nrm = Pt::new(-d.y / l, d.x / l) * self.versatz;
        let schieben = |i: &Item| Item {
            a: i.a + nrm,
            b: i.b + nrm,
            ..i.clone()
        };
        let wand = schieben(w);
        let holes: Vec<Item> = self.oeffnungen.iter().map(schieben).collect();
        let profil = Profile {
            key: format!("bestand/{}", w.id),
            lean: self.neigung,
            ..Profile::default()
        };
        let wall = Wall::build(&wand, &holes.iter().collect::<Vec<_>>(), &profil, None)?;
        for n in &self.nischen {
            let [von, bis] = n.von_bis();
            let rest = [von, bis]
                .iter()
                .map(|s| wall.thickness(s.clamp(0., l)))
                .fold(f64::INFINITY, f64::min)
                - n.tiefe;
            if ![n.mitte, n.breite, n.bruestung, n.hoehe, n.tiefe]
                .iter()
                .all(|v| v.is_finite())
                || n.breite < 0.02
                || n.hoehe < 0.02
                || n.tiefe < 0.005
                || von < -1e-6
                || bis > l + 1e-6
                || n.bruestung < 0.
                || n.oben() > w.height + 1e-6
                || rest < 0.02
            {
                return Err(format!(
                    "Nische bei {} m passt nicht in die Wand. Mindestens 20 mm Restwand.",
                    ansicht::komma(n.mitte, 2)
                ));
            }
            for h in &wall.holes {
                let [a, b] = h.interval(n.seite.q());
                if von < b && bis > a && n.bruestung < h.top && n.oben() > h.sill {
                    return Err(format!("Nische bei {} m überschneidet Öffnung #{}.", ansicht::komma(n.mitte, 2), h.id));
                }
            }
        }
        Ok(Bestandsschnitt {
            wall,
            versatz: self.versatz,
            nischen: self.nischen.clone(),
        })
    }
}

/// Bestandswand mit Nischen. `u` ist überall auf die Achse der Wandkopie
/// bezogen, positiv nach links in Richtung A → B.
#[derive(Clone, Debug)]
pub(crate) struct Bestandsschnitt {
    pub wall: Wall,
    pub versatz: f64,
    pub nischen: Vec<Nische>,
}

/// Konvexes Abschneiden an der Halbebene f ≥ 0, f affin.
fn kappen(poly: &[[f64; 2]], f: impl Fn([f64; 2]) -> f64) -> Vec<[f64; 2]> {
    let mut out = Vec::with_capacity(poly.len() + 2);
    for (i, &p) in poly.iter().enumerate() {
        let q = poly[(i + 1) % poly.len()];
        let (fp, fq) = (f(p), f(q));
        if fp >= 0. {
            out.push(p);
        }
        if (fp >= 0.) != (fq >= 0.) {
            let t = fp / (fp - fq);
            out.push([p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t]);
        }
    }
    out
}
fn flaeche(p: &[[f64; 2]]) -> f64 {
    p.iter()
        .zip(p.iter().cycle().skip(1))
        .map(|(a, b)| a[0] * b[1] - b[0] * a[1])
        .sum::<f64>()
        .abs()
        * 0.5
}

impl Bestandsschnitt {
    pub fn laenge(&self) -> f64 {
        self.wall.length()
    }
    /// Lage der Wandfläche ohne Nische.
    pub fn flaeche(&self, s: f64, seite: Seite, z: f64) -> f64 {
        self.versatz + self.wall.offset(s, seite.q(), z)
    }
    /// Vertikaler Schnitt quer zur Achse an der Station `s`.
    pub fn schnitt(&self, s: f64) -> Section {
        let mut sec = self.wall.section(s);
        for part in &mut sec.parts {
            for p in part.iter_mut() {
                p[0] += self.versatz;
            }
        }
        let lean = self.wall.profile.lean;
        for n in &self.nischen {
            let [von, bis] = n.von_bis();
            if !(von..=bis).contains(&sec.station) {
                continue;
            }
            let (z0, z1) = (n.bruestung, n.oben());
            let t = self.wall.thickness(sec.station);
            let mut neu = Vec::new();
            for p in &sec.parts {
                let unten = kappen(p, |q| z0 - q[1]);
                let oben = kappen(p, |q| q[1] - z1);
                let band = kappen(&kappen(p, |q| q[1] - z0), |q| z1 - q[1]);
                let rest = match n.seite {
                    Seite::Links => {
                        let c = self.versatz + t * 0.5 - n.tiefe;
                        kappen(&band, |q| c - q[0] + lean * q[1])
                    }
                    Seite::Rechts => {
                        let c = self.versatz - t * 0.5 + n.tiefe;
                        kappen(&band, |q| q[0] - lean * q[1] - c)
                    }
                };
                neu.extend(
                    [unten, oben, rest]
                        .into_iter()
                        .filter(|p| p.len() >= 3 && flaeche(p) > 1e-10),
                );
            }
            sec.parts = neu;
        }
        sec
    }
    /// Äußerster Rand des Schnitts auf Höhe `z` an der gegebenen Seite.
    /// Ausgewertet an den gezeichneten Teilflächen, nicht an der Formel.
    pub fn rand(&self, s: f64, seite: Seite, z: f64) -> Option<f64> {
        let sec = self.schnitt(s);
        let mut werte = Vec::new();
        for p in &sec.parts {
            for (a, b) in p.iter().zip(p.iter().cycle().skip(1)) {
                let (lo, hi) = (a[1].min(b[1]), a[1].max(b[1]));
                if z < lo - EPS || z > hi + EPS {
                    continue;
                }
                if (b[1] - a[1]).abs() < EPS {
                    werte.extend([a[0], b[0]]);
                } else {
                    let t = (z - a[1]) / (b[1] - a[1]);
                    werte.push(a[0] + (b[0] - a[0]) * t);
                }
            }
        }
        match seite {
            Seite::Links => werte.into_iter().reduce(f64::max),
            Seite::Rechts => werte.into_iter().reduce(f64::min),
        }
    }
    /// Grundrisspunkt auf der Wandfläche.
    pub fn punkt(&self, s: f64, u: f64) -> Pt {
        let (p, v) = self.wall.axis.station(s.clamp(0., self.laenge()));
        p + v * (u - self.versatz)
    }
    /// Umriss beider Wandflächen auf Höhe `z` als Viereck im Grundriss.
    pub fn umriss(&self, z: f64) -> Vec<Pt> {
        let l = self.laenge();
        let n = if self.wall.axis.bow.abs() > 1e-9 { 24 } else { 1 };
        let mut links = Vec::new();
        let mut rechts = Vec::new();
        for i in 0..=n {
            let s = l * i as f64 / n as f64;
            links.push(self.punkt(s, self.flaeche(s, Seite::Links, z)));
            rechts.push(self.punkt(s, self.flaeche(s, Seite::Rechts, z)));
        }
        rechts.reverse();
        links.extend(rechts);
        links
    }
    /// Nischenumriss im Grundriss auf Höhe `z` (innerhalb der Nische).
    pub fn nische_umriss(&self, n: &Nische, z: f64) -> [Pt; 4] {
        let [von, bis] = n.von_bis();
        let tief = match n.seite {
            Seite::Links => -n.tiefe,
            Seite::Rechts => n.tiefe,
        };
        let f = |s: f64| self.flaeche(s, n.seite, z);
        [
            self.punkt(von, f(von)),
            self.punkt(bis, f(bis)),
            self.punkt(bis, f(bis) + tief),
            self.punkt(von, f(von) + tief),
        ]
    }
}
