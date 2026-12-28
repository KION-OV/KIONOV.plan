//! BIM-42 · Stellplatz und Fahrgasse, gemeinsam für Tiefgarage und Freiraum.
//!
//! Beide sind Rechtecke mit beliebiger Richtung. [`engstelle`] nennt die
//! Breite, die neben Stützen und anderen Hindernissen durchgehend frei
//! bleibt. Das Modul kennt weder Gebäude noch Gelände. Schleppkurven rechnet
//! es nicht. Maße in Metern, Winkel in Grad wie im Plan (x nach rechts, y nach
//! unten). Grenzmaße gelten nur mit Quelle und Stand, siehe [`Vorgaben`].
use crate::kern::Pt;
use serde::{Deserialize, Serialize};

type R<T> = Result<T, String>;

/// Ein Hindernis zählt erst ab dieser Tiefe. Kanten dürfen sich berühren.
pub(crate) const BERUEHRT: f64 = 1e-3;

/// Grenzmaß oder Herstellerangabe mit Herkunft.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Vorgabe {
    pub wert: f64,
    pub quelle: String,
    pub stand: String,
}
impl Vorgabe {
    pub fn pruefe(&self, von: f64, bis: f64, was: &str) -> R<()> {
        if !self.wert.is_finite() || !(von..=bis).contains(&self.wert) {
            return Err(format!("{was}: Der Wert liegt zwischen {} und {}.", kurz(von), kurz(bis)));
        }
        for (t, name) in [(&self.quelle, "Quelle"), (&self.stand, "Stand der Quelle")] {
            if t.trim().is_empty() || t.chars().count() > 192 || t.chars().any(char::is_control) {
                return Err(format!("{was}: {name} mit höchstens 192 Zeichen eingeben."));
            }
        }
        Ok(())
    }
    pub fn herkunft(&self) -> String {
        format!("{} · {}", self.quelle.trim(), self.stand.trim())
    }
}

/// Mindestmaße des Projekts. Was fehlt, ist eine offene Projektvorgabe.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Vorgaben {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub platzbreite: Option<Vorgabe>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub platzlaenge: Option<Vorgabe>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gassenbreite: Option<Vorgabe>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lichte_hoehe: Option<Vorgabe>,
}
impl Vorgaben {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
    /// Alle Grenzmaße mit Namen, in fester Reihenfolge.
    pub fn liste(&self) -> [(&'static str, Option<&Vorgabe>); 4] {
        [
            ("Mindestbreite der Stellplätze", self.platzbreite.as_ref()),
            ("Mindestlänge der Stellplätze", self.platzlaenge.as_ref()),
            ("Mindestbreite der Fahrgassen", self.gassenbreite.as_ref()),
            ("Geforderte lichte Höhe", self.lichte_hoehe.as_ref()),
        ]
    }
    pub fn pruefe(&self) -> R<()> {
        for (was, v) in self.liste() {
            v.map_or(Ok(()), |v| v.pruefe(0.5, 30., was))?;
        }
        Ok(())
    }
}

/// Einheitsvektor zu einem Winkel in Grad. Vielfache von 90° sind genau.
pub(crate) fn richtung(grad: f64) -> Pt {
    let g = grad.rem_euclid(360.);
    let genau = [(0., (1., 0.)), (90., (0., 1.)), (180., (-1., 0.)), (270., (0., -1.))];
    if let Some((_, (x, y))) = genau.into_iter().find(|(w, _)| *w == g) {
        return Pt::new(x, y);
    }
    let (s, c) = g.to_radians().sin_cos();
    Pt::new(c, s)
}
/// Um 90° weitergedreht, im Plan nach rechts.
pub(crate) fn quer(u: Pt) -> Pt {
    Pt::new(-u.y, u.x)
}

/// Rechteck in beliebiger Lage. Quer zur Fahrt liegt `breite`, in
/// Fahrtrichtung `laenge`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Feld {
    pub ecke: Pt,
    /// Einheitsvektor längs der Breite.
    pub u: Pt,
    /// Einheitsvektor längs der Länge.
    pub n: Pt,
    pub breite: f64,
    pub laenge: f64,
}
impl Feld {
    pub fn punkt(&self, b: f64, l: f64) -> Pt {
        self.ecke + self.u * b + self.n * l
    }
    pub fn kontur(&self) -> [Pt; 4] {
        let (b, l) = (self.breite, self.laenge);
        [self.punkt(0., 0.), self.punkt(b, 0.), self.punkt(b, l), self.punkt(0., l)]
    }
    pub fn mitte(&self) -> Pt {
        self.punkt(self.breite / 2., self.laenge / 2.)
    }
    pub fn flaeche(&self) -> f64 {
        self.breite * self.laenge
    }
    fn lokal(&self, p: Pt) -> [f64; 2] {
        let d = p - self.ecke;
        [d.x * self.u.x + d.y * self.u.y, d.x * self.n.x + d.y * self.n.y]
    }
}

/// Ein einzelner Stellplatz.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Stellplatz {
    /// Fortlaufend ab 1 innerhalb der Anlage.
    pub nummer: usize,
    pub feld: Feld,
}

/// Gleiche Stellplätze nebeneinander. Von `anfang` aus läuft die Reihe in
/// `richtung`, die Plätze liegen im Plan rechts davon.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stellplatzreihe {
    pub anfang: Pt,
    #[serde(default)]
    pub richtung: f64,
    pub anzahl: usize,
    pub breite: f64,
    pub laenge: f64,
}
impl Stellplatzreihe {
    pub fn pruefe(&self) -> R<()> {
        lage_pruefen(self.anfang, self.richtung)?;
        if !(1..=500).contains(&self.anzahl) {
            return Err("Eine Reihe hat 1 bis 500 Stellplätze.".into());
        }
        mass(self.breite, 1., 10., "Die Breite eines Stellplatzes")?;
        mass(self.laenge, 1., 30., "Die Länge eines Stellplatzes")
    }
    /// Stellplätze der Reihe. Der erste erhält die Nummer `ab`.
    pub(crate) fn plaetze(&self, ab: usize) -> impl Iterator<Item = Stellplatz> + '_ {
        let u = richtung(self.richtung);
        (0..self.anzahl).map(move |i| Stellplatz {
            nummer: ab + i,
            feld: Feld {
                ecke: self.anfang + u * (i as f64 * self.breite),
                u,
                n: quer(u),
                breite: self.breite,
                laenge: self.laenge,
            },
        })
    }
}

/// Gerades Stück einer Fahrgasse entlang ihrer Mittellinie.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fahrgasse {
    pub von: Pt,
    pub bis: Pt,
    pub breite: f64,
}
impl Fahrgasse {
    pub fn laenge(&self) -> f64 {
        self.von.dist(self.bis)
    }
    pub fn pruefe(&self) -> R<()> {
        lage_pruefen(self.von, 0.)?;
        lage_pruefen(self.bis, 0.)?;
        mass(self.laenge(), 0.5, 500., "Die Länge einer Fahrgasse")?;
        mass(self.breite, 1., 30., "Die Breite einer Fahrgasse")
    }
    pub(crate) fn feld(&self) -> Feld {
        let n = (self.bis - self.von) * self.laenge().max(1e-9).recip();
        // `quer(u)` ergibt wieder `n`, wie beim Stellplatz.
        let u = Pt::new(n.y, -n.x);
        Feld { ecke: self.von - u * (self.breite / 2.), u, n, breite: self.breite, laenge: self.laenge() }
    }
}

pub(crate) fn lage_pruefen(p: Pt, grad: f64) -> R<()> {
    if crate::stuetze::gueltig(p) && grad.is_finite() && grad.abs() <= 360. {
        return Ok(());
    }
    Err("Lage oder Richtung ist ungültig. Die Richtung liegt zwischen −360° und 360°.".into())
}
fn kurz(v: f64) -> String {
    format!("{v}").replace('.', ",")
}
/// Schranken gegen Tippfehler, keine Anforderung.
pub(crate) fn mass(v: f64, von: f64, bis: f64, was: &str) -> R<()> {
    if v.is_finite() && (von..=bis).contains(&v) {
        return Ok(());
    }
    Err(format!("{was} liegt zwischen {} und {} m.", kurz(von), kurz(bis)))
}

/// Was im Weg stehen kann, mit Namen für die Meldung.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Hindernis {
    pub name: String,
    pub kontur: Vec<Pt>,
}

/// Verbleibende Breite eines Felds neben seinen Hindernissen.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Engstelle {
    /// Größter durchgehend freier Streifen, quer gemessen ab der ersten Ecke.
    pub frei: [f64; 2],
    /// Hindernisse im Feld.
    pub namen: Vec<String>,
}
impl Engstelle {
    pub fn breite(&self) -> f64 {
        self.frei[1] - self.frei[0]
    }
}

/// Teil des Vielecks innerhalb des Rechtecks, in lokalen Koordinaten.
fn beschnitten(f: &Feld, k: &[Pt]) -> Vec<[f64; 2]> {
    let mut p: Vec<[f64; 2]> = k.iter().map(|p| f.lokal(*p)).collect();
    for (achse, grenze, darueber) in [(0, 0., true), (0, f.breite, false), (1, 0., true), (1, f.laenge, false)] {
        let innen = |q: &[f64; 2]| if darueber { q[achse] >= grenze } else { q[achse] <= grenze };
        let mut neu = Vec::with_capacity(p.len() + 2);
        for i in 0..p.len() {
            let (a, b) = (p[i], p[(i + 1) % p.len()]);
            if innen(&a) {
                neu.push(a);
            }
            if innen(&a) != innen(&b) {
                let t = (grenze - a[achse]) / (b[achse] - a[achse]);
                neu.push([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]);
            }
        }
        p = neu;
        if p.len() < 3 {
            return Vec::new();
        }
    }
    p
}

/// Prüft ein Feld gegen alle Hindernisse. `None`, wenn keines darin steht.
/// Gemessen wird der breiteste Streifen, der über die ganze Länge frei ist.
pub(crate) fn engstelle(f: &Feld, hindernisse: &[Hindernis]) -> Option<Engstelle> {
    let spanne = |p: &[[f64; 2]], i: usize| {
        p.iter().fold((f64::MAX, f64::MIN), |(a, b): (f64, f64), q| (a.min(q[i]), b.max(q[i])))
    };
    let mut schatten: Vec<[f64; 2]> = Vec::new();
    let mut namen = Vec::new();
    for h in hindernisse {
        let p = beschnitten(f, &h.kontur);
        if p.is_empty() {
            continue;
        }
        let ((b0, b1), (l0, l1)) = (spanne(&p, 0), spanne(&p, 1));
        if b1 - b0 > BERUEHRT && l1 - l0 > BERUEHRT {
            schatten.push([b0, b1]);
            if !namen.contains(&h.name) {
                namen.push(h.name.clone());
            }
        }
    }
    if schatten.is_empty() {
        return None;
    }
    schatten.sort_by(|a, b| a[0].total_cmp(&b[0]));
    let mut frei = [0_f64, 0.];
    let mut ab = 0_f64;
    for [a, b] in schatten.into_iter().chain([[f.breite, f.breite]]) {
        if a - ab > frei[1] - frei[0] {
            frei = [ab, a];
        }
        ab = ab.max(b);
    }
    Some(Engstelle { frei, namen })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quadrat(x: f64, y: f64, a: f64, name: &str) -> Hindernis {
        let h = a / 2.;
        let k = [(-h, -h), (h, -h), (h, h), (-h, h)].map(|(dx, dy)| Pt::new(x + dx, y + dy));
        Hindernis { name: name.into(), kontur: k.to_vec() }
    }
    fn nah(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-9, "{a} != {b}");
    }

    #[test]
    fn freie_breite_neben_stuetzen() {
        let r = Stellplatzreihe { anfang: Pt::new(0., 0.), richtung: 0., anzahl: 3, breite: 2.5, laenge: 5. };
        let p: Vec<_> = r.plaetze(1).collect();
        assert_eq!(p[2].nummer, 3);
        // Kante an Kante ist noch frei.
        assert_eq!(engstelle(&p[0].feld, &[quadrat(2.65, 2., 0.3, "S")]), None);
        // 30 cm tief am linken Rand, 2,20 m bleiben.
        let e = engstelle(&p[1].feld, &[quadrat(2.65, 2., 0.3, "S-03")]).unwrap();
        nah(e.breite(), 2.2);
        assert_eq!(e.namen, ["S-03"]);
        // In der Mitte zählt nur die breitere Seite.
        nah(engstelle(&p[0].feld, &[quadrat(1., 2., 0.4, "S")]).unwrap().breite(), 1.3);
    }

    #[test]
    fn gedrehte_reihe_und_fahrgasse() {
        // Gegenüberliegende Reihe: Lauf nach links, Plätze nach oben.
        let r = Stellplatzreihe { anfang: Pt::new(5., 16.), richtung: 180., anzahl: 2, breite: 2.5, laenge: 5. };
        let k = r.plaetze(1).next().unwrap().feld.kontur();
        nah(k[2].x, 2.5);
        nah(k[2].y, 11.);
        // Schräge Gasse, eine Stütze ragt 0,20 m hinein.
        let g = Fahrgasse { von: Pt::new(0., 0.), bis: Pt::new(6., 8.), breite: 6. };
        let f = g.feld();
        nah(f.laenge, 10.);
        nah(f.mitte().dist(Pt::new(3., 4.)), 0.);
        let m = f.punkt(0., 5.);
        let ecken = [(-0.2, -0.2), (0.2, -0.2), (0.2, 0.2), (-0.2, 0.2)].map(|(b, l)| m + f.u * b + f.n * l);
        let h = Hindernis { name: "S-01".into(), kontur: ecken.to_vec() };
        nah(engstelle(&f, &[h]).unwrap().breite(), 5.8);
    }

    #[test]
    fn vorgaben_brauchen_quelle_und_stand() {
        let v = |quelle: &str| Vorgabe { wert: 2.5, quelle: quelle.into(), stand: "2026".into() };
        assert!(Vorgaben { platzbreite: Some(v("Prüfwert")), ..Default::default() }.pruefe().is_ok());
        assert!(Vorgaben { platzbreite: Some(v(" ")), ..Default::default() }.pruefe().unwrap_err().contains("Quelle"));
        assert_eq!(Vorgaben::default().liste().iter().filter(|x| x.1.is_none()).count(), 4);
    }
}
