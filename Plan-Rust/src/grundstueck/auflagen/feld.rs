//! LAND-14 · Abstandsflächen vor den Außenwänden und Bögen an den
//! Gebäudeecken. Faktor, Anteile und Radius kommen aus der Auflage.
use super::ansatz::{Giebelform, Posten};
use super::pruefung::{vereint, Lagebild};
use super::wandkopf::{koepfe, Kopf};
use super::*;
use flurstuecke::{kanten, weg};

/// Größter Winkel zwischen zwei Punkten eines gezeichneten Bogens in Grad.
const BOGEN: f64 = 1.;

/// Außenwand eines Geschosses mit ihrer Abstandsfläche.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Wand {
    pub von: XY,
    pub bis: XY,
    /// Größte anzurechnende Höhe einschließlich Dachanteil.
    pub hoehe: f64,
    /// Größter Dachanteil daran.
    pub dach: f64,
    /// Größte Tiefe.
    pub tiefe: f64,
    /// Station ab `von` und Tiefe. Doppelte Stationen sind Sprünge.
    pub profil: Vec<[f64; 2]>,
}
impl Wand {
    /// Einheitsvektor vom Haus weg.
    pub(super) fn aussen(&self) -> XY {
        let l = weg(self.von, self.bis);
        [(self.bis[1] - self.von[1]) / l, -(self.bis[0] - self.von[0]) / l]
    }
    /// Punkt an der Wand bei Station `s`, um `t` nach außen.
    fn ort(&self, s: f64, t: f64) -> XY {
        let l = weg(self.von, self.bis);
        let n = self.aussen();
        [0, 1].map(|i| self.von[i] + (self.bis[i] - self.von[i]) * (s / l) + n[i] * t)
    }
    /// Rand der Abstandsfläche.
    pub(crate) fn feld(&self) -> Vec<XY> {
        let mut out = vec![self.von];
        for p in &self.profil {
            let q = self.ort(p[0], p[1]);
            if out.last().is_none_or(|&r| weg(r, q) > 1e-6) {
                out.push(q);
            }
        }
        out.push(self.bis);
        out
    }
    /// Konvexe Streifen zum Zeichnen.
    pub(crate) fn streifen(&self) -> Vec<[XY; 4]> {
        self.profil
            .windows(2)
            .filter(|w| w[1][0] - w[0][0] > 1e-6)
            .map(|w| [self.ort(w[0][0], 0.), self.ort(w[0][0], w[0][1]), self.ort(w[1][0], w[1][1]), self.ort(w[1][0], 0.)])
            .collect()
    }
    /// Tiefe bei Station `s`, an einem Sprung die größere.
    pub(super) fn tiefe_bei(&self, s: f64) -> f64 {
        let bei = |w: &[[f64; 2]]| {
            let ([a, x], [b, y]) = (w[0], w[1]);
            (b - a > 1e-9 && (a - 1e-6..=b + 1e-6).contains(&s)).then(|| x + (y - x) * ((s - a) / (b - a)).clamp(0., 1.))
        };
        self.profil.windows(2).filter_map(bei).fold(0., f64::max)
    }
}

/// Kreisbogen um eine nach außen stehende Gebäudeecke.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Ecke {
    pub ort: XY,
    pub radius: f64,
    /// Richtung der ersten Wand und Drehung bis zur zweiten in rad.
    pub richtung: f64,
    pub drehung: f64,
}
impl Ecke {
    pub(crate) fn feld(&self) -> Vec<XY> {
        let n = (self.drehung.to_degrees() / BOGEN).ceil().max(1.) as usize;
        let mut out = vec![self.ort];
        out.extend((0..=n).map(|i| {
            let (s, c) = (self.richtung + self.drehung * i as f64 / n as f64).sin_cos();
            [self.ort[0] + c * self.radius, self.ort[1] + s * self.radius]
        }));
        out
    }
}

/// Vorgaben der Auflage. Was fehlt, ist `None`.
pub(super) struct Vorgaben {
    pub bezug: Gelaendebezug,
    pub faktor: f64,
    pub mindest: f64,
    pub traufe: Option<f64>,
    pub giebel: Option<f64>,
    pub form: Option<Giebelform>,
    /// Bis zu dieser Dachneigung in Grad gelten die Anteile.
    pub neigung: Option<f64>,
    pub ecken: Option<f64>,
}
/// Abstandsflächen und was daran noch fehlt. Mit einem fehlenden Ansatz sind
/// die Tiefen eine untere Schranke.
#[derive(Default)]
pub(super) struct Felder {
    pub waende: Vec<Wand>,
    pub ecken: Vec<Ecke>,
    pub fehlt: BTreeSet<Posten>,
    pub gruende: BTreeSet<String>,
}
impl Felder {
    pub(super) fn raender(&self) -> impl Iterator<Item = Vec<XY>> + '_ {
        self.waende.iter().filter(|w| w.tiefe > 0.).map(Wand::feld).chain(self.ecken.iter().map(Ecke::feld))
    }
    /// Anteil, soweit er für diese Dachneigung gilt.
    fn anteil(&mut self, v: &Vorgaben, posten: Posten, wert: Option<f64>, dach: &str, neigung: f64) -> f64 {
        if let Some(g) = v.neigung.filter(|g| neigung > g + 0.01) {
            self.gruende.insert(format!("Die Dachanteile gelten bis {}°, „{dach}“ hat {}°", de(g, 1), de(neigung, 1)));
            return 0.;
        }
        wert.unwrap_or_else(|| {
            self.fehlt.insert(posten);
            0.
        })
    }
    /// Station, anzurechnende absolute Höhe und Dachanteil entlang der Wand.
    fn hoehen(&mut self, v: &Vorgaben, haus: &haus::Hauslage, k: &haus::Koerper, a: Pt, b: Pt, innen: Pt) -> Vec<[f64; 3]> {
        let mut out = Vec::new();
        for x in koepfe(haus, k, a, b, innen) {
            let (von, bis) = (x.von, x.bis);
            match x.kopf {
                Kopf::Wand([z0, z1]) => out.extend([[von, z0, 0.], [bis, z1, 0.]]),
                Kopf::Traufe { z, dach, neigung } => {
                    let t = if dach > 0.01 { dach * self.anteil(v, Posten::Traufe, v.traufe, &x.dach, neigung) } else { 0. };
                    out.extend([[von, z + t, t], [bis, z + t, t]]);
                }
                Kopf::Giebel { profil, fuss, neigung } => {
                    let c = self.anteil(v, Posten::Giebel, v.giebel, &x.dach, neigung);
                    if c > 0. && v.form.is_none() {
                        self.gruende.insert("Es fehlt, ob die Tiefe der Giebellinie folgt oder über die ganze Breite gilt".into());
                    }
                    let first = profil.iter().map(|p| p[1]).fold(fuss, f64::max);
                    for [s, z] in profil {
                        let z = if v.form == Some(Giebelform::Voll) { first } else { z };
                        out.push([s, fuss + c * (z - fuss), c * (z - fuss)]);
                    }
                }
                Kopf::Offen { z, grund } => {
                    self.gruende.insert(grund);
                    out.extend([[von, z, 0.], [bis, z, 0.]]);
                }
            }
        }
        out
    }
}

pub(super) fn abstandsflaechen(l: &Lagebild, v: &Vorgaben) -> R<Felder> {
    let mut f = Felder::default();
    for k in l.haus.koerper.iter().filter(|k| k.geschoss) {
        let ring: Vec<XY> = k.ring.iter().map(|&p| l.lage.gitter(p)).collect();
        for s in vereint(std::iter::once(ring), l.o) {
            let mut reihe = Vec::new();
            for (von, bis) in kanten(&s[0]) {
                let bezug = l.bezug_wand(v.bezug, von, bis)?;
                let lang = weg(von, bis);
                let mut w = Wand { von, bis, hoehe: f64::NEG_INFINITY, dach: 0., tiefe: 0., profil: vec![] };
                // Gitter und Zeichnung haben entgegengesetzten Umlaufsinn. Die
                // Richtung ins Haus wird deshalb im Gitter bestimmt.
                let n = w.aussen();
                let (a, b) = (l.lage.lokal(von), l.lage.lokal(bis));
                let innen = l.lage.lokal([von[0] - n[0], von[1] - n[1]]) - a;
                let hoehen = f.hoehen(v, l.haus, k, a, b, innen);
                for (i, &[s, z, dach]) in hoehen.iter().enumerate() {
                    let h = z - bezug;
                    w.hoehe = w.hoehe.max(h);
                    w.dach = w.dach.max(dach);
                    let t = h * v.faktor;
                    // Knick, wo die Mindesttiefe endet oder beginnt.
                    if let Some(&[s0, z0, _]) = i.checked_sub(1).map(|j| &hoehen[j]) {
                        let t0 = (z0 - bezug) * v.faktor;
                        if s - s0 > 1e-6 && (t0 - v.mindest) * (t - v.mindest) < 0. {
                            w.profil.push([s0 + (s - s0) * (v.mindest - t0) / (t - t0), v.mindest]);
                        }
                    }
                    w.profil.push([s.min(lang), t.max(v.mindest).max(0.)]);
                }
                w.tiefe = w.profil.iter().map(|p| p[1]).fold(0., f64::max);
                reihe.push(w);
            }
            for i in 0..reihe.len() {
                let (w, x) = (&reihe[i], &reihe[(i + 1) % reihe.len()]);
                let (n, m) = (w.aussen(), x.aussen());
                let drehung = (n[0] * m[1] - n[1] * m[0]).atan2(n[0] * m[0] + n[1] * m[1]);
                // Nur Ecken, die nach außen stehen, haben einen Bogen.
                if drehung < 1e-3 {
                    continue;
                }
                let ende = w.profil.last().map_or(0., |p| p[1]);
                let tiefe = x.profil.first().map_or(0., |p| p[1]).max(ende);
                let Some(c) = v.ecken else {
                    f.fehlt.insert(Posten::Ecken);
                    continue;
                };
                if c * tiefe > 0. {
                    f.ecken.push(Ecke { ort: w.bis, radius: c * tiefe, richtung: n[1].atan2(n[0]), drehung });
                }
            }
            f.waende.extend(reihe);
        }
    }
    Ok(f)
}
