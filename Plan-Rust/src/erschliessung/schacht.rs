//! Geometrie von Schacht und Aufzug: Außenkontur, Wände mit Türöffnungen,
//! Kabine und freie Fläche vor der Tür.
use super::rampe::Koerper;
use super::{zahl, Aufzug, Schachtangabe, EPS, R};
use crate::kern::Pt;
use crate::teilgeschoss::{schnittflaeche, Hoehen};

/// Lichtes Maß der Kontur in Richtung der Tür und quer dazu.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Licht {
    pub breite: f64,
    pub tiefe: f64,
}

/// Rechteck an einer Schachtseite: Mitte der Seite, Richtung der Seite und
/// Richtung nach außen.
#[derive(Clone, Copy, Debug)]
struct Seite {
    mitte: Pt,
    laengs: Pt,
    aussen: Pt,
    laenge: f64,
}
impl Seite {
    /// Rechteck mit der Breite `b` längs der Seite zwischen den Abständen
    /// `von` und `bis` nach außen.
    fn rechteck(&self, b: f64, von: f64, bis: f64) -> [Pt; 4] {
        let p = |s: f64, t: f64| self.mitte + self.laengs * s + self.aussen * t;
        [p(-b / 2., von), p(b / 2., von), p(b / 2., bis), p(-b / 2., bis)]
    }
}

impl Schachtangabe {
    fn seite(&self, i: usize) -> Seite {
        let n = self.kontur.len();
        let (a, b) = (self.kontur[i % n], self.kontur[(i + 1) % n]);
        let laenge = a.dist(b);
        let d = (b - a) * laenge.recip();
        // Bei positiver Fläche liegt innen links der Kante.
        let gedreht = crate::platte::decke::werkzeug::ausrichten(self.kontur.clone()) != self.kontur;
        let s = if gedreht { -1. } else { 1. };
        Seite { mitte: (a + b) * 0.5, laengs: d, aussen: Pt::new(d.y, -d.x) * s, laenge }
    }

    /// Außenkante der Schachtwände, Ecke für Ecke zur lichten Kontur.
    pub fn aussen(&self) -> R<Vec<Pt>> {
        self.aussen_mit(self.wand)
    }
    /// Außenkante bei dieser Wanddicke.
    pub(super) fn aussen_mit(&self, wand: f64) -> R<Vec<Pt>> {
        if wand < EPS {
            return Ok(self.kontur.clone());
        }
        let n = self.kontur.len();
        let falsch = || "Die Wanddicke passt nicht zu dieser Kontur.".to_string();
        let mut out = Vec::with_capacity(n);
        for i in 0..n {
            let (v, w) = (self.seite(i + n - 1).aussen, self.seite(i).aussen);
            let c = 1. + v.x * w.x + v.y * w.y;
            if c < 0.05 {
                return Err(falsch());
            }
            out.push(self.kontur[i] + (v + w) * (wand / c));
        }
        crate::platte::pruefe(&out).map_err(|_| falsch())?;
        if crate::platte::flaeche(&out) <= crate::platte::flaeche(&self.kontur) {
            return Err(falsch());
        }
        Ok(out)
    }

    /// Lichte Tiefe von der Mitte der Türseite aus und Länge der Türseite.
    pub(super) fn licht(&self) -> Option<Licht> {
        let a = self.aufzug.as_ref()?;
        let s = self.seite(a.tuerseite);
        let innen = s.aussen * -1.;
        let n = self.kontur.len();
        let tiefe = (0..n)
            .filter(|i| *i != a.tuerseite)
            .filter_map(|i| {
                let (p, q) = (self.kontur[i], self.kontur[(i + 1) % n]);
                let d = q - p;
                let det = innen.x * d.y - innen.y * d.x;
                if det.abs() < EPS {
                    return None;
                }
                let v = p - s.mitte;
                let t = (v.x * d.y - v.y * d.x) / det;
                let u = (v.x * innen.y - v.y * innen.x) / det;
                ((-EPS..=1. + EPS).contains(&u) && t > EPS).then_some(t)
            })
            .fold(f64::MAX, f64::min);
        (tiefe < f64::MAX).then_some(Licht { breite: s.laenge, tiefe })
    }

    /// Kabine im Grundriss, mittig vor der Tür und mittig in der Tiefe.
    pub fn kabine(&self) -> R<Option<[Pt; 4]>> {
        let Some(a) = &self.aufzug else { return Ok(None) };
        let licht = self.licht().ok_or("Hinter der Türseite liegt kein Schachtraum.")?;
        let vorn = (licht.tiefe - a.kabine_tiefe) / 2.;
        let k = self.seite(a.tuerseite).rechteck(a.kabine_breite, -vorn, -vorn - a.kabine_tiefe);
        let flaeche = a.kabine_breite * a.kabine_tiefe;
        if vorn < -EPS || schnittflaeche(&k, &self.kontur) < flaeche - 1e-6 {
            return Err(format!(
                "Die Kabine {} × {} m passt nicht in den Schacht mit {} × {} m.",
                zahl(a.kabine_breite, 2),
                zahl(a.kabine_tiefe, 2),
                zahl(licht.breite, 2),
                zahl(licht.tiefe, 2)
            ));
        }
        Ok(Some(k))
    }

    /// Türöffnung in der Schachtwand. Ohne Wanddicke bleibt ein schmaler
    /// Streifen für die Zeichnung.
    pub fn tuer(&self) -> Option<[Pt; 4]> {
        let a = self.aufzug.as_ref()?;
        Some(self.seite(a.tuerseite).rechteck(a.tuer_breite, 0., self.wand.max(0.05)))
    }

    /// Freie Fläche vor der Tür.
    pub fn vorplatz(&self) -> Option<[Pt; 4]> {
        self.vorplatz_hinter(0.)
    }
    /// Der Vorplatz beginnt außen an der zusätzlichen Wand, wenn die
    /// gezeichnete Tür über die ganze benötigte Breite und Höhe reicht.
    pub(crate) fn vorplatz_im_plan(&self, doc:&crate::kern::Doc) -> Option<[Pt;4]> {
        let zusatz = self.schachtwand(doc);
        if zusatz > 0. { self.vorplatz_hinter(zusatz) } else { self.vorplatz() }
    }
    /// Freie Fläche hinter einer gezeichneten Schachtwand dieser Tiefe.
    pub(super) fn vorplatz_hinter(&self, tiefe: f64) -> Option<[Pt; 4]> {
        let a = self.aufzug.as_ref()?;
        let (b, ab) = (a.vorplatz.max(a.tuer_breite), self.wand + tiefe);
        Some(self.seite(a.tuerseite).rechteck(b, ab, ab + a.vorplatz))
    }
    /// Mitte der Schachtseite `i`, Richtung der Seite und Richtung nach außen.
    pub(super) fn tuerachse(&self, i: usize) -> (Pt, Pt, Pt) {
        let s = self.seite(i);
        (s.mitte, s.laengs, s.aussen)
    }

    /// Punkt auf der freien Fläche vor der Tür.
    pub fn anschluss(&self) -> Option<Pt> {
        let a = self.aufzug.as_ref()?;
        let s = self.seite(a.tuerseite);
        Some(s.mitte + s.aussen * (self.wand + a.vorplatz / 2.))
    }

    /// Unter- und Oberkante der Schachtwände in Geschoss `i`, absolut. Die
    /// Decken laufen bis an die lichte Kontur durch. Unter dem untersten Halt
    /// folgt die [`Grube`](super::grube::Grube).
    pub(super) fn wandhoehe(&self, i: usize, h: &Hoehen) -> (f64, f64) {
        let mut o = h.decke_unten(i);
        if let Some(a) = self.aufzug.as_ref().filter(|_| i == self.bis) {
            o = o.max(h.z(i) + a.kopf);
        }
        (h.z(i), o)
    }

    /// Wandstücke in Geschoss `i` mit absoluten Höhen, Türöffnungen
    /// ausgespart.
    pub fn waende(&self, i: usize, h: &Hoehen) -> Vec<Koerper> {
        let Ok(aussen) = self.aussen() else { return Vec::new() };
        if self.wand < EPS || !(self.von..=self.bis).contains(&i) {
            return Vec::new();
        }
        let (u, o) = self.wandhoehe(i, h);
        let n = self.kontur.len();
        let mut out = Vec::new();
        let mut stueck = |ecken: [Pt; 4], u: f64, o: f64| {
            if o - u > EPS && crate::platte::flaeche(&ecken) > EPS {
                out.push(Koerper { ecken, unten: [u; 4], oben: [o; 4] });
            }
        };
        for k in 0..n {
            let (a, b, c, d) = (self.kontur[k], self.kontur[(k + 1) % n], aussen[(k + 1) % n], aussen[k]);
            let tuer = self.aufzug.as_ref().filter(|x| x.tuerseite == k && x.halte.contains(&i));
            let Some(x) = tuer else {
                stueck([a, b, c, d], u, o);
                continue;
            };
            let [p, q, r, s] = self.seite(k).rechteck(x.tuer_breite, 0., self.wand);
            stueck([a, p, s, d], u, o);
            stueck([q, b, c, r], u, o);
            stueck([p, q, r, s], h.z(i) + x.tuer_hoehe, o);
        }
        out
    }

    /// Volumen der Schachtwände in Geschoss `i` ohne Türöffnungen.
    pub fn wandvolumen(&self, i: usize, h: &Hoehen) -> f64 {
        self.waende(i, h).iter().map(Koerper::volumen).sum()
    }

    /// Name der Türseite nach ihrer Lage im Plan.
    pub fn seitenname(&self, i: usize) -> String {
        let a = self.seite(i).aussen;
        let lage = if a.y < -0.99 {
            "oben"
        } else if a.y > 0.99 {
            "unten"
        } else if a.x < -0.99 {
            "links"
        } else if a.x > 0.99 {
            "rechts"
        } else {
            return format!("Seite {}", i + 1);
        };
        let gleiche = (0..self.kontur.len()).filter(|k| {
            let b = self.seite(*k).aussen;
            (a.x - b.x).abs() < 0.02 && (a.y - b.y).abs() < 0.02
        });
        if gleiche.count() > 1 {
            format!("{lage} (Seite {})", i + 1)
        } else {
            lage.into()
        }
    }
}

impl Aufzug {
    /// Dargestellte Höhe der Kabine. Sie steht nicht in den Angaben und
    /// folgt der Tür.
    pub fn kabinenhoehe(&self) -> f64 {
        self.tuer_hoehe + 0.1
    }
}
