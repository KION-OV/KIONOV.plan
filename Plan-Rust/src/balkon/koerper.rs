//! Körper des Balkons: Platte, Abdichtung, Belag, Geländer und Anschluss an
//! die Decke. Jeder Körper steht lotrecht über einem Vieleck und liegt
//! zwischen zwei Ebenen. 3D, Schnitt, Ansicht, Mengen und IFC lesen ihn.
//!
//! Festlegungen der Darstellung, keine Fachwerte: Das Geländer steht 5 cm
//! innerhalb der Kante und besteht aus Handlauf, Untergurt und Pfosten im
//! Abstand bis 1,20 m.
use super::anschluss::{belegte_laenge, freie, strecken, Strecke};
use super::*;
use crate::kern::Doc;

/// Abstand der Geländerachse von der Plattenkante.
const RAND: f64 = 0.05;
const STAB: f64 = 0.04;
const PFOSTENABSTAND: f64 = 1.2;
/// Untergurt über dem Belag.
const UNTERGURT: f64 = 0.1;

fn dot(a: Pt, b: Pt) -> f64 {
    a.x * b.x + a.y * b.y
}

/// Nach außen zeigende Einheitsnormale einer Kante. Der Umriss läuft
/// linksherum, siehe [`Angabe::geordnet`].
pub(super) fn aussen((a, b): (Pt, Pt)) -> Pt {
    let d = (b - a) * a.dist(b).max(EPS).recip();
    Pt::new(d.y, -d.x)
}

/// Schwerpunkt eines einfachen Vielecks.
pub(super) fn schwerpunkt(ring: &[Pt]) -> Pt {
    let Some(&o) = ring.first() else { return Pt::default() };
    let (mut f, mut s) = (0., Pt::default());
    for i in 1..ring.len().saturating_sub(1) {
        let (p, q) = (ring[i] - o, ring[i + 1] - o);
        let kreuz = p.x * q.y - p.y * q.x;
        f += kreuz;
        s = s + (p + q) * (kreuz / 3.);
    }
    if f.abs() < EPS * EPS {
        o
    } else {
        o + s * f.recip()
    }
}

/// Höhe als lineare Funktion des Orts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Ebene {
    c: f64,
    g: Pt,
}
impl Ebene {
    pub fn eben(z: f64) -> Self {
        Self { c: z, g: Pt::default() }
    }
    pub fn z(&self, p: Pt) -> f64 {
        self.c + dot(self.g, p)
    }
    pub fn plus(self, dz: f64) -> Self {
        Self { c: self.c + dz, ..self }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Teil {
    Platte,
    /// Beton zwischen Wandaußenseite und Rohdecke.
    Anschluss,
    /// Thermische Trennung in der Dämmebene.
    Trennung,
    Abdichtung,
    Belag,
    Gelaender,
}
impl Teil {
    pub fn farbe(self) -> u32 {
        match self {
            Self::Platte | Self::Anschluss => 0xb2b2ac,
            Self::Trennung => 0xf2d98b,
            Self::Abdichtung => 0x4a5358,
            Self::Belag => 0xd8cfc0,
            Self::Gelaender => 0x606874,
        }
    }
}

type Punkt3 = (Pt, f64);

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Koerper {
    pub teil: Teil,
    /// Linksherum.
    pub ring: Vec<Pt>,
    pub oben: Ebene,
    pub unten: Ebene,
}
impl Koerper {
    pub fn volumen(&self) -> f64 {
        let m = schwerpunkt(&self.ring);
        crate::platte::flaeche(&self.ring) * (self.oben.z(m) - self.unten.z(m))
    }
    /// Tiefste und höchste Stelle.
    pub fn hoehen(&self) -> (f64, f64) {
        let falte = |e: &Ebene, start: f64, f: fn(f64, f64) -> f64| self.ring.iter().map(|p| e.z(*p)).fold(start, f);
        (falte(&self.unten, f64::MAX, f64::min), falte(&self.oben, f64::MIN, f64::max))
    }
    /// Oberfläche als Dreiecke, um `dz` verschoben.
    pub fn dreiecke(&self, dz: f64, mut f: impl FnMut([Punkt3; 3])) {
        let o = |p: Pt| (p, self.oben.z(p) + dz);
        let u = |p: Pt| (p, self.unten.z(p) + dz);
        for [a, b, c] in crate::platte::dreiecke(&self.ring) {
            f([o(a), o(b), o(c)]);
            f([u(a), u(c), u(b)]);
        }
        for (i, &a) in self.ring.iter().enumerate() {
            let b = self.ring[(i + 1) % self.ring.len()];
            f([u(a), u(b), o(b)]);
            f([u(a), o(b), o(a)]);
        }
    }
    /// Schnittflächen mit der lotrechten Ebene durch a → b als Vierecke aus
    /// Abstand ab a und absoluter Höhe.
    pub fn schnitt(&self, a: Pt, b: Pt) -> Vec<[[f64; 2]; 4]> {
        let l = a.dist(b);
        let p = |s: f64| a + (b - a) * (s / l.max(EPS));
        crate::platte::strecken(&self.ring, a, b)
            .into_iter()
            .map(|(s, t)| {
                let (p, q) = (p(s), p(t));
                [[s, self.unten.z(p)], [t, self.unten.z(q)], [t, self.oben.z(q)], [s, self.oben.z(p)]]
            })
            .collect()
    }
}

impl Angabe {
    /// Richtung und Neigung des Gefälles und der kleinste Abstand in dieser
    /// Richtung, an dem die höchste Stelle liegt.
    fn falllinie(&self) -> Option<(Pt, f64, f64)> {
        let g = self.gefaelle.filter(|g| g.prozent > 0. && g.nach < self.umriss.len())?;
        let n = aussen(self.kante(g.nach));
        let min = self.umriss.iter().map(|p| dot(n, *p)).fold(f64::MAX, f64::min);
        Some((n, g.prozent / 100., min))
    }
    /// Höhenunterschied zwischen höchster und tiefster Stelle.
    pub(crate) fn absenkung(&self) -> f64 {
        self.falllinie().map_or(0., |(n, s, min)| {
            s * (self.umriss.iter().map(|p| dot(n, *p)).fold(f64::MIN, f64::max) - min)
        })
    }
    /// Beton der Platte ohne den Anschluss an die Decke.
    pub(crate) fn plattenvolumen(&self) -> f64 {
        let weniger = self.falllinie().map_or(0., |(n, s, min)| s * (dot(n, schwerpunkt(&self.umriss)) - min));
        self.flaeche() * (self.dicke - weniger)
    }
    /// Oberseite des Belags in absoluter Höhe.
    pub(crate) fn nutzflaeche(&self, h: &Hoehen) -> Ebene {
        let oben = h.z(self.ebene) + self.oberkante;
        match self.falllinie() {
            Some((n, s, min)) => Ebene { c: oben + s * min, g: n * -s },
            None => Ebene::eben(oben),
        }
    }
    /// Dicke der Lage, soweit angegeben.
    fn lagendicke(lage: &Option<Lage>) -> f64 {
        lage.as_ref().and_then(Lage::dicke).unwrap_or(0.)
    }
    /// Oberseite und Unterseite der Betonplatte.
    pub(crate) fn platte(&self, h: &Hoehen) -> (Ebene, Ebene) {
        let aufbau = Self::lagendicke(&self.abdichtung) + Self::lagendicke(&self.belag);
        let unten = h.z(self.ebene) + self.oberkante - aufbau - self.dicke;
        (self.nutzflaeche(h).plus(-aufbau), Ebene::eben(unten))
    }
    /// Platte und die Lagen mit bekannter Dicke, von unten nach oben.
    pub(crate) fn schichten(&self, h: &Hoehen) -> Vec<Koerper> {
        let (mut oben, unten) = self.platte(h);
        let neu = |teil, oben, unten| Koerper { teil, ring: self.umriss.clone(), oben, unten };
        let mut out = vec![neu(Teil::Platte, oben, unten)];
        for (teil, lage) in [(Teil::Abdichtung, &self.abdichtung), (Teil::Belag, &self.belag)] {
            let d = Self::lagendicke(lage);
            if d > 0. {
                out.push(neu(teil, oben.plus(d), oben));
                oben = oben.plus(d);
            }
        }
        out
    }

    /// Strecken der Kanten mit Geländer als Kante und Bereich.
    pub(crate) fn gelaenderstrecken(&self, an: &[Strecke]) -> Vec<(usize, [f64; 2])> {
        let Some(Gelaender::Gelaender { ohne, .. }) = &self.gelaender else { return Vec::new() };
        let kanten = (0..self.umriss.len()).filter(|i| !ohne.contains(i));
        kanten.flat_map(|i| freie(self, an, i).into_iter().map(move |t| (i, t))).collect()
    }
    /// Länge des Geländers entlang der Plattenkante.
    pub(crate) fn gelaenderlaenge(&self, an: &[Strecke]) -> f64 {
        self.gelaenderstrecken(an).iter().map(|(_, [u, o])| o - u).sum()
    }
    /// Länge aller Anschlüsse an Wände. Doppelt belegte Stücke zählen einmal.
    pub(crate) fn anschlusslaenge(&self, an: &[Strecke]) -> f64 {
        (0..self.umriss.len()).map(|i| belegte_laenge(an, i)).sum()
    }
    fn gelaenderkoerper(&self, an: &[Strecke], h: &Hoehen) -> Vec<Koerper> {
        let Some(hoch) = self.gelaender.as_ref().and_then(Gelaender::hoehe) else { return Vec::new() };
        let belag = self.nutzflaeche(h);
        let mut out = Vec::new();
        for (i, [t0, t1]) in self.gelaenderstrecken(an) {
            let (a, b) = self.kante(i);
            let l = a.dist(b);
            let (d, n) = ((b - a) * l.recip(), aussen((a, b)));
            // An einer Ecke endet der Stab an der Achse des Nachbarstabs.
            let ecke = RAND - STAB / 2.;
            let von = if t0 < EPS { ecke } else { t0 };
            let bis = if t1 > l - EPS { l - ecke } else { t1 };
            if bis - von < STAB {
                continue;
            }
            let ort = |t: f64| a + d * t - n * RAND;
            let quer = n * (STAB / 2.);
            let mut stab = |von: f64, bis: f64, unten: f64, oben: f64| {
                let (p, q) = (ort(von), ort(bis));
                out.push(Koerper {
                    teil: Teil::Gelaender,
                    ring: ausrichten(vec![p + quer, q + quer, q - quer, p - quer]),
                    oben: belag.plus(oben),
                    unten: belag.plus(unten),
                });
            };
            stab(von, bis, hoch - STAB, hoch);
            stab(von, bis, UNTERGURT, UNTERGURT + STAB);
            let felder = ((bis - von - STAB) / PFOSTENABSTAND).ceil().max(1.) as usize;
            for k in 0..=felder {
                let t = von + (bis - von - STAB) * k as f64 / felder as f64;
                stab(t, t + STAB, 0., hoch - STAB);
            }
        }
        out
    }

    /// Alle Körper mit absoluten Höhen. `doc` ist der Plan des Projekts.
    pub(crate) fn koerper(&self, doc: &Doc, book: &Book, h: &Hoehen) -> Vec<Koerper> {
        let an = strecken(doc, book, self);
        let mut out = self.schichten(h);
        out.extend(an.iter().flat_map(|s| s.koerper(book, self, h)));
        out.extend(self.gelaenderkoerper(&an, h));
        out
    }
}

/// Alle Balkone mit ihren Körpern.
pub(crate) fn alle<'a>(doc: &'a Doc, book: &'a Book) -> impl Iterator<Item = (&'a Balkon, Vec<Koerper>)> {
    let h = Hoehen::aus(book);
    book.balkone.liste.values().map(move |b| (b, b.angabe.koerper(doc, book, &h)))
}
/// Körper eines Balkons, für den IFC-Export.
pub(crate) fn bauteil(doc: &Doc, book: &Book, b: &Balkon) -> Vec<Koerper> {
    b.angabe.koerper(doc, book, &Hoehen::aus(book))
}
