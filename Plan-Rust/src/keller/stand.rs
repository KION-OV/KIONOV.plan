//! Kellerbauteile am aktuellen Modell: Felder der Abdichtung, erdberührte
//! Wandteile, Höhen der Lichtschächte und Drainage, Körper und Befunde.
//! Alle Ausgaben lesen denselben Stand. Höhen gelten über Projekt-Null.
use super::*;
use crate::baukoerper::dach::{aus_waenden, versatz};
use crate::dacheinbau::{Farbe, Stueck};
use crate::gelaende::erdarbeit::profil::Profil;
use crate::kern::Kind;
use crate::werkbereich::maske::zahl;
use crate::werkbereich::{Befund, Stufe};

const EPS: f64 = 1e-6;
/// Darstellung einer Schicht ohne eingetragene Dicke.
const DUENN: f64 = 0.005;
const ROST: f64 = 0.03;

/// Rechteck in der Abwicklung einer Wandseite: Weg ab Kantenanfang, Höhe.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Feldloch {
    pub s: [f64; 2],
    pub z: [f64; 2],
}
/// Teilfläche einer Seite mit waagerechter Unterkante.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Feld {
    pub s: [f64; 2],
    pub unten: f64,
    pub oben: [f64; 2],
}
impl Feld {
    pub fn flaeche(&self) -> f64 {
        (self.s[1] - self.s[0]) * ((self.oben[0] + self.oben[1]) * 0.5 - self.unten)
    }
}
pub(crate) fn summe(f: &[Feld]) -> f64 {
    f.iter().map(Feld::flaeche).sum()
}

/// Fläche unter dem Profil zwischen `lo` und `hi`, ohne die Löcher. Die
/// Teilflächen überlappen sich nicht.
pub(crate) fn felder(profil: &[(f64, f64)], lo: f64, hi: f64, loecher: &[Feldloch]) -> Vec<Feld> {
    let mut out = Vec::new();
    for w in profil.windows(2) {
        let [(s0, z0), (s1, z1)] = [w[0], w[1]];
        if s1 - s0 < EPS {
            continue;
        }
        let z = |s: f64| z0 + (z1 - z0) * (s - s0) / (s1 - s0);
        // Teilen, wo ein Loch beginnt oder das Profil eine Kante erreicht.
        let mut teile = vec![s0, s1];
        teile.extend(loecher.iter().flat_map(|l| l.s));
        let kanten = [lo, hi].into_iter().chain(loecher.iter().flat_map(|l| l.z));
        if (z1 - z0).abs() > 1e-12 {
            teile.extend(kanten.map(|h| s0 + (h - z0) / (z1 - z0) * (s1 - s0)));
        }
        teile.retain(|s| *s >= s0 && *s <= s1);
        teile.sort_by(f64::total_cmp);
        teile.dedup_by(|a, b| *a - *b < EPS);
        for t in teile.windows(2) {
            let mitte = (t[0] + t[1]) * 0.5;
            let mut sperren: Vec<[f64; 2]> =
                loecher.iter().filter(|l| l.s[0] < mitte && mitte < l.s[1]).map(|l| l.z).collect();
            sperren.sort_by(|a, b| a[0].total_cmp(&b[0]));
            let mut unten = lo;
            let mut neu = |unten: f64, deckel: f64| {
                let oben = [z(t[0]).min(deckel), z(t[1]).min(deckel)];
                if oben[0] + oben[1] - 2. * unten > EPS {
                    out.push(Feld { s: [t[0], t[1]], unten, oben: oben.map(|o| o.max(unten)) });
                }
            };
            for [von, bis] in sperren {
                if von > unten {
                    neu(unten, von.min(hi));
                }
                unten = unten.max(bis);
            }
            if unten < hi {
                neu(unten, hi);
            }
        }
    }
    out
}

/// Lage eines Wandteils zum Erdreich.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Erdlage {
    Ganz,
    Teilweise,
    Nicht,
}
impl Erdlage {
    pub fn titel(self) -> &'static str {
        match self {
            Self::Ganz => "ganz erdberührt",
            Self::Teilweise => "teilweise erdberührt",
            Self::Nicht => "nicht erdberührt",
        }
    }
}
/// Wand eines Geschosses an der Außenseite.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Wandteil {
    pub wand: u32,
    pub ebene: usize,
    pub seite: usize,
    pub s: [f64; 2],
    /// Erdberührte Fläche ohne Abzug, `None` ohne Gelände.
    pub erde: Option<(Erdlage, f64)>,
}
/// Fenster oder Tür in der Außenwand.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Oeffnung {
    pub id: u32,
    pub fenster: bool,
    pub ebene: usize,
    pub seite: usize,
    pub loch: Feldloch,
    /// Mitte auf der Außenseite.
    pub ort: Pt,
}
impl Oeffnung {
    pub fn titel(&self) -> String {
        format!("{} {}", if self.fenster { "Fenster" } else { "Tür" }, self.id)
    }
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Seite {
    pub a: Pt,
    pub b: Pt,
    pub gelaende: Option<Profil>,
    /// Oberkante der Abdichtung. `None`, wenn Gelände oder Sockelhöhe fehlt.
    pub oben: Option<Profil>,
    /// Abdichtung ohne Öffnungen.
    pub abdichtung: Vec<Feld>,
    /// Erdberührte Fläche ohne Öffnungen und Lichtschächte.
    pub erde: Vec<Feld>,
}
impl Seite {
    pub fn laenge(&self) -> f64 {
        self.a.dist(self.b)
    }
    pub fn u(&self) -> Pt {
        (self.b - self.a) * (1. / self.laenge())
    }
    /// Richtung nach außen.
    pub fn n(&self) -> Pt {
        let u = self.u();
        Pt::new(u.y, -u.x)
    }
    /// Punkt `s` entlang der Außenseite, `t` davor.
    pub fn punkt(&self, s: f64, t: f64) -> Pt {
        self.a + self.u() * s + self.n() * t
    }
    fn weg(&self, p: Pt) -> (f64, f64) {
        let (u, d) = (self.u(), p - self.a);
        (d.x * u.x + d.y * u.y, d.x * u.y - d.y * u.x)
    }
    /// Quader oder schräger Körper vor der Wand, von `t0` bis `t1`.
    fn stueck(&self, f: &Feld, t0: f64, t1: f64, farbe: Farbe) -> Stueck {
        let ring = [(f.s[0], t1, 0), (f.s[1], t1, 1), (f.s[1], t0, 1), (f.s[0], t0, 0)];
        Stueck {
            unten: ring.map(|(s, t, _)| (self.punkt(s, t), f.unten)).to_vec(),
            oben: ring.map(|(s, t, i)| (self.punkt(s, t), f.oben[i])).to_vec(),
            farbe,
        }
    }
}
/// Lichtschacht an seinem Fenster.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Schacht {
    pub id: u32,
    pub angabe: Lichtschacht,
    pub seite: usize,
    pub ebene: usize,
    /// Lichte Breite in der Abwicklung der Seite.
    pub s: [f64; 2],
    pub sohle: f64,
}
impl Schacht {
    pub fn tiefe(&self) -> f64 {
        self.angabe.oberkante - self.sohle
    }
    pub fn rost(&self) -> f64 {
        self.angabe.breite * self.angabe.ausladung
    }
    /// Wände und Boden.
    pub fn volumen(&self) -> f64 {
        let (a, w) = (&self.angabe, self.angabe.wand);
        (a.breite + 2. * w) * (a.ausladung + w) * (self.tiefe() + w) - self.rost() * self.tiefe()
    }
    /// Umriss von außen und lichter Umriss im Grundriss.
    pub fn umrisse(&self, seite: &Seite) -> [Vec<Pt>; 2] {
        let (a, w) = (&self.angabe, self.angabe.wand);
        [w, 0.].map(|w| {
            let t = a.ausladung + w;
            vec![
                seite.punkt(self.s[0] - w, t),
                seite.punkt(self.s[1] + w, t),
                seite.punkt(self.s[1] + w, 0.),
                seite.punkt(self.s[0] - w, 0.),
            ]
        })
    }
}
/// Ringleitung. Das Wasser fließt vom Hochpunkt nach beiden Seiten.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Ring {
    /// Achse mit Rohrsohle, geschlossen vom Hochpunkt bis zum Hochpunkt.
    pub punkte: Vec<(Pt, f64)>,
    pub laenge: f64,
    pub hoch: f64,
    pub tief: f64,
    pub tiefpunkt: Pt,
}
/// Durchdringung mit ihrer Stelle in der Abdichtung.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Rohr {
    pub id: u32,
    pub angabe: Durchdringung,
    /// Seite und Weg bei einer Wand, sonst durch die Bodenplatte.
    pub wand: Option<(usize, f64)>,
    pub ort: Pt,
}
/// Körper eines Bauteils für 3D, Schnitt und IFC.
#[derive(Clone, Debug)]
pub(crate) struct Koerper {
    pub kennung: String,
    pub ebene: usize,
    pub stueck: Stueck,
}

#[derive(Clone, Debug)]
pub(crate) struct Stand {
    pub keller: Keller,
    pub umriss: Vec<Pt>,
    /// Unterkante der Bodenplatte.
    pub unten: f64,
    /// Oberkante der Rohplatte.
    pub rohplatte: f64,
    pub fussboden: Vec<f64>,
    pub seiten: Vec<Seite>,
    pub waende: Vec<Wandteil>,
    pub oeffnungen: Vec<Oeffnung>,
    pub schaechte: Vec<Schacht>,
    pub ring: Option<Ring>,
    pub rohre: Vec<Rohr>,
    /// Woher das Gelände stammt. `None`, wenn es fehlt.
    pub gelaende: Option<String>,
    /// `None` heißt offen.
    pub geeignet: Option<bool>,
    pub befunde: Vec<Befund>,
}
impl Stand {
    /// Bodenfläche bis zur Außenseite der Wände.
    pub fn bodenflaeche(&self) -> f64 {
        crate::platte::flaeche(&self.umriss)
    }
    pub fn umfang(&self) -> f64 {
        self.seiten.iter().map(Seite::laenge).sum()
    }
    /// Abgedichtete Wandfläche. `None`, solange Gelände oder Sockel fehlt.
    pub fn wandflaeche(&self) -> Option<f64> {
        let da = self.seiten.iter().all(|s| s.oben.is_some());
        da.then(|| self.seiten.iter().map(|s| summe(&s.abdichtung)).sum())
    }
    /// Erdberührte Wandfläche, zugleich Fläche der Schutzschicht.
    pub fn erdflaeche(&self) -> Option<f64> {
        let da = self.seiten.iter().all(|s| s.gelaende.is_some());
        da.then(|| self.seiten.iter().map(|s| summe(&s.erde)).sum())
    }
    /// Boden und Wand zusammen, soweit eingetragen.
    pub fn abdichtungsflaeche(&self) -> Option<f64> {
        let a = self.keller.abdichtung.as_ref()?;
        let boden = if a.boden.is_some() { self.bodenflaeche() } else { 0. };
        let wand = if a.wand.is_some() { self.wandflaeche()? } else { 0. };
        Some(boden + wand)
    }
    /// Stellen, an denen die Abdichtung unterbrochen ist.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn unterbrechungen(&self) -> Vec<&Befund> {
        self.befunde.iter().filter(|b| b.stufe == Stufe::Fehler && b.text.contains("unterbrochen")).collect()
    }

    /// Alle Körper. Dünne Schichten erscheinen mindestens 5 mm dick.
    pub fn koerper(&self) -> Vec<Koerper> {
        let mut out = Vec::new();
        if let Some(a) = &self.keller.abdichtung {
            if let Some(s) = &a.boden {
                let d = s.dicke.unwrap_or(DUENN).max(DUENN);
                let z = match a.lage {
                    Lage::Unter => self.unten - d,
                    Lage::Auf => self.rohplatte,
                };
                for t in crate::platte::dreiecke(&self.umriss) {
                    out.push(Koerper { kennung: ABDICHTUNG.into(), ebene: 0, stueck: prisma(&t, z, z + d, Farbe::Abdichtung) });
                }
            }
            let dicke = a.wand.as_ref().map(|s| s.dicke.unwrap_or(DUENN).max(DUENN));
            let schutz = a.schutz.as_ref().map(|s| s.dicke.unwrap_or(DUENN).max(DUENN));
            for s in &self.seiten {
                let mut neu = |f: &Feld, t0: f64, t1: f64, farbe| {
                    out.push(Koerper { kennung: ABDICHTUNG.into(), ebene: 0, stueck: s.stueck(f, t0, t1, farbe) });
                };
                if let Some(d) = dicke {
                    s.abdichtung.iter().for_each(|f| neu(f, 0., d, Farbe::Abdichtung));
                }
                if let Some(d) = schutz {
                    let t = dicke.unwrap_or(0.);
                    s.erde.iter().for_each(|f| neu(f, t, t + d, Farbe::Schutzschicht));
                }
            }
        }
        for l in &self.schaechte {
            let (seite, a, w) = (&self.seiten[l.seite], &l.angabe, l.angabe.wand);
            let ([s0, s1], t, ok) = (l.s, a.ausladung, a.oberkante);
            let mut neu = |s: [f64; 2], t: [f64; 2], z: [f64; 2], farbe| {
                let f = Feld { s, unten: z[0], oben: [z[1]; 2] };
                out.push(Koerper { kennung: schachtkennung(l.id), ebene: l.ebene, stueck: seite.stueck(&f, t[0], t[1], farbe) });
            };
            if w > EPS {
                neu([s0 - w, s1 + w], [0., t + w], [l.sohle - w, l.sohle], Farbe::Beton);
                if l.tiefe() > EPS {
                    neu([s0 - w, s0], [0., t + w], [l.sohle, ok], Farbe::Beton);
                    neu([s1, s1 + w], [0., t + w], [l.sohle, ok], Farbe::Beton);
                    neu([s0, s1], [t, t + w], [l.sohle, ok], Farbe::Beton);
                }
            }
            if a.rost.is_some() {
                neu([s0, s1], [0., t], [ok - ROST, ok], Farbe::Rost);
            }
        }
        if let (Some(r), Some(d)) = (&self.ring, &self.keller.drainage) {
            for w in r.punkte.windows(2) {
                let [(a, za), (b, zb)] = [w[0], w[1]];
                if a.dist(b) < EPS {
                    continue;
                }
                let u = (b - a) * (1. / a.dist(b));
                let n = Pt::new(u.y, -u.x) * (d.durchmesser * 0.5);
                let ring = [(a + n, za), (b + n, zb), (b - n, zb), (a - n, za)];
                out.push(Koerper {
                    kennung: DRAINAGE.into(),
                    ebene: 0,
                    stueck: Stueck {
                        unten: ring.to_vec(),
                        oben: ring.map(|(p, z)| (p, z + d.durchmesser)).to_vec(),
                        farbe: Farbe::Rohr,
                    },
                });
            }
        }
        for r in &self.rohre {
            let h = r.angabe.durchmesser * 0.5;
            let stueck = match (r.wand, r.angabe.hoehe) {
                (Some((i, s)), Some(z)) => {
                    let f = Feld { s: [s - h, s + h], unten: z - h, oben: [z + h; 2] };
                    self.seiten[i].stueck(&f, -0.4, 0.2, Farbe::Rohr)
                }
                _ => {
                    let k = [(-h, -h), (h, -h), (h, h), (-h, h)].map(|(x, y)| r.ort + Pt::new(x, y));
                    prisma(&k, self.unten - 0.2, self.fussboden[0], Farbe::Rohr)
                }
            };
            out.push(Koerper { kennung: rohrkennung(r.id), ebene: 0, stueck });
        }
        out
    }
}

/// Prisma über einem Umriss mit positivem Umlaufsinn.
fn prisma(k: &[Pt], unten: f64, oben: f64, farbe: Farbe) -> Stueck {
    let k = crate::baukoerper::dach::ccw(k.to_vec());
    Stueck {
        unten: k.iter().map(|p| (*p, unten)).collect(),
        oben: k.iter().map(|p| (*p, oben)).collect(),
        farbe,
    }
}

/// Wände eines Geschosses auf einer Außenseite, mit ihrem Abschnitt. An den
/// Ecken zählt die volle Länge der Außenseite.
fn waende(doc: &Doc, seite: &Seite) -> Vec<(u32, [f64; 2])> {
    let l = seite.laenge();
    let mut da: Vec<(u32, [f64; 2], f64)> = Vec::new();
    for w in doc.items.iter().filter(|i| i.kind == Kind::Wall) {
        let ((s0, t0), (s1, t1)) = (seite.weg(w.a), seite.weg(w.b));
        let gleichlaufend = (t0 - t1).abs() < 1e-3 && (-0.4..1e-3).contains(&t0);
        let s = [s0.min(s1), s0.max(s1)];
        if gleichlaufend && s[1] - s[0] > EPS && s[1] > EPS && s[0] < l - EPS {
            da.push((w.id, s, t0));
        }
    }
    // Nur die äußerste Reihe zählt, dahinter stehen Innenwände.
    let aussen = da.iter().map(|w| w.2).fold(f64::MIN, f64::max);
    da.retain(|w| aussen - w.2 < 1e-2);
    da.sort_by(|a, b| a.1[0].total_cmp(&b.1[0]));
    let n = da.len();
    da.into_iter()
        .enumerate()
        .map(|(i, (id, s, _))| {
            let von = if i == 0 { 0. } else { s[0].max(0.) };
            let bis = if i + 1 == n { l } else { s[1].min(l) };
            (id, [von, bis])
        })
        .collect()
}

/// Kellerstand am aktuellen Modell. Scheitert nur ohne Gebäude oder ohne
/// geschlossene Außenwände.
pub(crate) fn auswerten(doc: &Doc, book: &Book) -> R<Stand> {
    let k = &book.keller;
    let h = book.house.as_ref().ok_or("Zuerst ein Gebäude mit Geschossen anlegen.")?;
    let n = h.levels.len();
    let umriss = aus_waenden(h.doc(doc, 0)).map_err(|e| format!("Außenwände des untersten Geschosses: {e}"))?;
    let fussboden: Vec<f64> = (0..n).map(|i| h.z(i)).collect();
    let rohplatte = fussboden[0] - h.levels[0].plate.finish;
    let unten = fussboden[0] - h.levels[0].plate.depth();
    let krone = fussboden[n - 1] + h.levels[n - 1].clear;
    // Unterkante jedes Geschosses, darüber die Wandkrone.
    let mut baender: Vec<f64> = (0..n).map(|i| fussboden[i] - h.levels[i].plate.depth()).collect();
    baender.push(krone);

    let kanten: Vec<(Pt, Pt)> = (0..umriss.len()).map(|i| (umriss[i], umriss[(i + 1) % umriss.len()])).collect();
    let mut befunde = Vec::new();
    let sockel = k.abdichtung.as_ref().and_then(|a| a.sockel.as_ref()).map(|s| s.meter);
    let (gelaende, profile) = gelaendehoehen(book, &kanten, &mut befunde);
    let mut seiten: Vec<Seite> = kanten
        .iter()
        .enumerate()
        .map(|(i, &(a, b))| {
            let gelaende = profile.as_ref().map(|p| p[i].clone());
            let oben = gelaende.as_ref().zip(sockel).map(|(g, d)| g.iter().map(|(s, z)| (*s, z + d)).collect());
            Seite { a, b, gelaende, oben, abdichtung: Vec::new(), erde: Vec::new() }
        })
        .collect();

    // Wände und Öffnungen aller Geschosse in der Flucht des Kellers.
    let (mut teile, mut oeffnungen) = (Vec::new(), Vec::new());
    for ebene in 0..n {
        let d = h.doc(doc, ebene);
        for (i, seite) in seiten.iter().enumerate() {
            for (wand, s) in waende(d, seite) {
                let erde = seite.gelaende.as_ref().map(|g| erdlage(g, s, [baender[ebene], baender[ebene + 1]]));
                teile.push(Wandteil { wand, ebene, seite: i, s, erde });
                for o in d.items.iter().filter(|o| o.kind.is_opening() && o.host == wand) {
                    let (s0, s1) = (seite.weg(o.a).0, seite.weg(o.b).0);
                    let z = fussboden[ebene] + o.sill;
                    oeffnungen.push(Oeffnung {
                        id: o.id,
                        fenster: o.kind == Kind::Window,
                        ebene,
                        seite: i,
                        loch: Feldloch { s: [s0.min(s1), s0.max(s1)], z: [z, z + o.height] },
                        ort: seite.punkt((s0 + s1) * 0.5, 0.),
                    });
                }
            }
        }
    }

    let schaechte: Vec<Schacht> = k
        .lichtschaechte
        .iter()
        .filter_map(|(id, l)| {
            let o = oeffnungen.iter().find(|o| o.id == l.fenster && o.fenster)?;
            let mitte = (o.loch.s[0] + o.loch.s[1]) * 0.5;
            Some(Schacht {
                id: *id,
                angabe: l.clone(),
                seite: o.seite,
                ebene: o.ebene,
                s: [mitte - l.breite * 0.5, mitte + l.breite * 0.5],
                sohle: o.loch.z[0] - l.unter,
            })
        })
        .collect();

    for (i, seite) in seiten.iter_mut().enumerate() {
        let mut loecher: Vec<Feldloch> = oeffnungen.iter().filter(|o| o.seite == i).map(|o| o.loch).collect();
        if let Some(p) = &seite.oben {
            seite.abdichtung = felder(p, unten, krone, &loecher);
        }
        // Vor einem Lichtschacht liegt kein Erdreich an der Wand.
        loecher.extend(schaechte.iter().filter(|l| l.seite == i).map(|l| {
            let w = l.angabe.wand;
            Feldloch { s: [l.s[0] - w, l.s[1] + w], z: [l.sohle - w, l.angabe.oberkante.max(krone)] }
        }));
        if let Some(p) = &seite.gelaende {
            seite.erde = felder(p, unten, krone, &loecher);
        }
    }

    let ring = match &k.drainage {
        Some(d) => ringleitung(&umriss, d, rohplatte)
            .map_err(|e| {
                befunde.push(Befund::neu(Stufe::Fehler, DRAINAGE, "Verlauf passt nicht zum Umriss", e));
            })
            .ok(),
        None => None,
    };
    let rohre = k.durchdringungen.iter().map(|(id, r)| rohr(*id, r, &seiten)).collect();
    let mut s = Stand {
        keller: k.clone(),
        umriss,
        unten,
        rohplatte,
        fussboden,
        seiten,
        waende: teile,
        oeffnungen,
        schaechte,
        ring,
        rohre,
        gelaende,
        geeignet: None,
        befunde,
    };
    if !k.is_empty() {
        pruefen(&mut s, doc, book);
    }
    s.befunde.sort_by_key(|b| b.stufe);
    Ok(s)
}

/// Herkunft und Profile des Geländes an den Außenseiten.
pub(crate) fn gelaendehoehen(book: &Book, kanten: &[(Pt, Pt)], befunde: &mut Vec<Befund>) -> (Option<String>, Option<Vec<Profil>>) {
    if let Some(geplant) = book.site.gelaende_geplant() {
        return match book.site.gelaendeprofile(kanten) {
            Ok(p) => (Some(if geplant { "Geplantes Gelände" } else { "Bestandsgelände" }.into()), Some(p)),
            Err(e) => {
                let hilfe = "Das Gelände bis über alle Hausecken hinaus aufnehmen.";
                befunde.push(Befund::neu(Stufe::Offen, GELAENDE, e.trim_end_matches('.'), hilfe));
                (None, None)
            }
        };
    }
    match &book.keller.gelaende {
        Some(g) => {
            let p = kanten.iter().map(|(a, b)| vec![(0., g.meter), (a.dist(*b), g.meter)]).collect();
            (Some(format!("Eingabe {} m · {}", zahl(g.meter, 2), g.beleg.text())), Some(p))
        }
        None => (None, None),
    }
}

/// Lage und erdberührte Fläche eines Wandabschnitts im Höhenband.
fn erdlage(g: &[(f64, f64)], s: [f64; 2], z: [f64; 2]) -> (Erdlage, f64) {
    let links = Feldloch { s: [f64::MIN, s[0]], z: [f64::MIN, f64::MAX] };
    let rechts = Feldloch { s: [s[1], f64::MAX], z: [f64::MIN, f64::MAX] };
    let flaeche = summe(&felder(g, z[0], z[1], &[links, rechts]));
    let voll = (s[1] - s[0]) * (z[1] - z[0]);
    let lage = if flaeche < 1e-6 {
        Erdlage::Nicht
    } else if flaeche > voll - 1e-6 {
        Erdlage::Ganz
    } else {
        Erdlage::Teilweise
    };
    (lage, flaeche)
}

fn ringleitung(umriss: &[Pt], d: &Drainage, rohplatte: f64) -> R<Ring> {
    let k = versatz(umriss, &vec![d.abstand; umriss.len()])?;
    let laenge: f64 = (0..k.len()).map(|i| k[i].dist(k[(i + 1) % k.len()])).sum();
    let hoch = rohplatte - d.tiefe;
    let halb = laenge * 0.5;
    let sohle = |weg: f64| hoch - weg.min(laenge - weg) * d.gefaelle;
    let mut punkte = vec![(k[0], hoch)];
    let (mut weg, mut tiefpunkt) = (0., k[0]);
    for i in 0..k.len() {
        let (a, b) = (k[i], k[(i + 1) % k.len()]);
        let l = a.dist(b);
        if weg <= halb && halb < weg + l {
            tiefpunkt = a + (b - a) * ((halb - weg) / l);
            if halb - weg > EPS {
                punkte.push((tiefpunkt, sohle(halb)));
            }
        }
        weg += l;
        punkte.push((b, sohle(weg.min(laenge))));
    }
    Ok(Ring { punkte, laenge, hoch, tief: sohle(halb), tiefpunkt })
}

fn rohr(id: u32, r: &Durchdringung, seiten: &[Seite]) -> Rohr {
    let wand = r.hoehe.and_then(|_| {
        let naechste = seiten.iter().enumerate().map(|(i, s)| {
            let weg = s.weg(r.ort).0.clamp(0., s.laenge());
            (i, weg, s.punkt(weg, 0.).dist(r.ort))
        });
        naechste.min_by(|a, b| a.2.total_cmp(&b.2)).map(|(i, weg, _)| (i, weg))
    });
    let ort = wand.map_or(r.ort, |(i, s)| seiten[i].punkt(s, 0.));
    Rohr { id, angabe: r.clone(), wand, ort }
}

/// Höhe des Profils über einem Abschnitt: kleinster und größter Wert.
fn spanne(p: &[(f64, f64)], s: [f64; 2]) -> (f64, f64) {
    let z = |x: f64| {
        let i = p.windows(2).position(|w| w[0].0 <= x + EPS && x <= w[1].0 + EPS && w[1].0 - w[0].0 > EPS);
        i.map(|i| {
            let [(s0, z0), (s1, z1)] = [p[i], p[i + 1]];
            z0 + (z1 - z0) * ((x - s0) / (s1 - s0)).clamp(0., 1.)
        })
    };
    let innen = p.iter().filter(|q| s[0] < q.0 && q.0 < s[1]).map(|q| q.1);
    let werte = innen.chain(z(s[0])).chain(z(s[1]));
    werte.fold((f64::MAX, f64::MIN), |(u, o), z| (u.min(z), o.max(z)))
}

fn neu(stufe: Stufe, bauteil: impl Into<String>, text: impl Into<String>, hilfe: &str) -> Befund {
    Befund::neu(stufe, bauteil, text, hilfe)
}

fn pruefen(s: &mut Stand, doc: &Doc, book: &Book) {
    let mut b = std::mem::take(&mut s.befunde);
    let m = |v: f64| format!("{} m", zahl(v, 2));
    match &s.keller.abdichtung {
        None => b.push(neu(
            Stufe::Offen,
            ABDICHTUNG,
            "Keine Bauwerksabdichtung eingetragen",
            "Abdichtung für Bodenplatte und Wände wählen.",
        )),
        Some(a) => abdichtung(s, a, &mut b, doc, book),
    }
    // Die Einwirkung gehört dem Baugrund, die Eignung dem Produkt.
    let eignung = s.keller.abdichtung.as_ref().and_then(|a| a.eignung.as_ref());
    match (&s.keller.wasser, eignung) {
        (None, _) => b.push(neu(
            Stufe::Offen,
            WASSER,
            "Wassereinwirkung fehlt, die Eignung der Abdichtung bleibt offen",
            "Die Einwirkung aus dem Baugrundgutachten mit Quelle eintragen.",
        )),
        (Some(_), None) if s.keller.abdichtung.is_some() => b.push(neu(
            Stufe::Offen,
            ABDICHTUNG,
            "Eignung der Abdichtung für die Wassereinwirkung ist nicht belegt",
            "Aus dem Datenblatt eintragen, für welche Einwirkungen das System gilt.",
        )),
        (Some(w), Some(e)) => {
            let ok = e.einwirkungen.contains(&w.einwirkung);
            s.geeignet = Some(ok);
            if !ok {
                b.push(neu(
                    Stufe::Fehler,
                    ABDICHTUNG,
                    format!("Laut Angabe nicht geeignet für {}", w.einwirkung.titel()),
                    "Ein anderes System wählen oder die Angaben prüfen.",
                ));
            }
        }
        _ => {}
    }
    if s.keller.wasser.as_ref().is_some_and(|w| w.einwirkung == Einwirkung::W12) && s.keller.drainage.is_none() {
        b.push(neu(
            Stufe::Fehler,
            DRAINAGE,
            "Die Einwirkung setzt eine Drainage voraus",
            "Drainage einsetzen oder die Einwirkung klären.",
        ));
    }
    if s.gelaende.is_none() && !b.iter().any(|x| x.bauteil == GELAENDE) {
        b.push(neu(
            Stufe::Offen,
            GELAENDE,
            "Geländehöhe fehlt, erdberührte Wände sind nicht bestimmbar",
            "Gelände aufnehmen oder eine Höhe mit Quelle eintragen.",
        ));
    }
    if let (Some(d), Some(r)) = (&s.keller.drainage, &s.ring) {
        if d.ableitung.is_none() {
            let text = format!("Ableitung am Tiefpunkt bei {} fehlt", m(r.tief));
            b.push(neu(Stufe::Offen, DRAINAGE, text, "Vorfluter, Sickerschacht oder Pumpe angeben."));
        }
        if d.gefaelle < EPS {
            b.push(neu(Stufe::Hinweis, DRAINAGE, "Rohr ohne Gefälle", "Gefälle eintragen, damit das Wasser abläuft."));
        }
        if r.hoch > s.rohplatte + EPS {
            b.push(neu(Stufe::Fehler, DRAINAGE, "Rohr liegt über der Bodenplatte", "Die Rohrsohle tiefer legen."));
        }
    }
    schaechte(s, &mut b);
    for r in &s.rohre {
        let k = rohrkennung(r.id);
        let ausserhalb = match r.wand {
            None => !crate::teilgeschoss::innen(&s.umriss, r.ort),
            Some(_) => r.angabe.hoehe.is_some_and(|z| z < s.unten) || r.ort.dist(r.angabe.ort) > 1.,
        };
        if ausserhalb {
            b.push(neu(Stufe::Fehler, k, "Liegt neben Bodenplatte und Außenwand", "Lage oder Höhe ändern.").bei(r.ort));
        } else if r.angabe.abdichtung.is_none() {
            let text = format!("Abdichtung unterbrochen, {} hat keinen Anschluss", r.angabe.name.trim());
            b.push(neu(Stufe::Fehler, k, text, "Dichtflansch oder Manschette eintragen.").bei(r.ort));
        }
    }
    for id in s.keller.laibungen.keys().filter(|id| !s.oeffnungen.iter().any(|o| o.id == **id)) {
        let text = "Die Öffnung gibt es nicht mehr";
        b.push(neu(Stufe::Hinweis, laibungskennung(*id), text, "Den Eintrag entfernen."));
    }
    s.befunde = b;
}

/// Lücken der Fläche und Öffnungen in ihrem Bereich.
fn abdichtung(s: &Stand, a: &Abdichtung, b: &mut Vec<Befund>, doc: &Doc, book: &Book) {
    let ecke = s.umriss[0];
    if a.boden.is_none() {
        let text = "Abdichtung unterbrochen, unter der Bodenplatte fehlt sie";
        b.push(neu(Stufe::Fehler, ABDICHTUNG, text, "Eine Abdichtung für die Bodenplatte wählen."));
    }
    if a.wand.is_none() {
        let text = "Abdichtung unterbrochen, an den Wänden fehlt sie";
        b.push(neu(Stufe::Fehler, ABDICHTUNG, text, "Eine Abdichtung für die Wände wählen."));
    }
    if a.boden.is_some() && a.wand.is_some() && a.anschluss.is_none() {
        let text = format!("Abdichtung unterbrochen, der Anschluss Boden an Wand fehlt auf {} m", zahl(s.umfang(), 2));
        b.push(neu(Stufe::Fehler, ABDICHTUNG, text, "Hohlkehle, Überlappung oder Fugenabdichtung wählen.").bei(ecke));
    }
    if a.sockel.is_none() {
        let text = "Sockelhöhe über dem Gelände fehlt";
        b.push(neu(Stufe::Offen, ABDICHTUNG, text, "Die Höhe mit Quelle eintragen."));
    }
    if a.schutz.is_none() {
        let text = "Schutzschicht fehlt";
        b.push(neu(Stufe::Offen, ABDICHTUNG, text, "Schutz gegen das Verfüllen eintragen, etwa Noppenbahn oder Dämmung."));
    }
    for o in &s.oeffnungen {
        let seite = &s.seiten[o.seite];
        let schacht = s.schaechte.iter().any(|l| l.angabe.fenster == o.id);
        if schacht {
            continue;
        }
        let [z0, _] = o.loch.z;
        let k = laibungskennung(o.id);
        let gelaende = seite.gelaende.as_ref().map(|g| spanne(g, o.loch.s).1);
        if gelaende.is_some_and(|g| g > z0 + EPS) {
            let (text, hilfe) = if o.fenster {
                ("ohne Lichtschacht", "Einen Lichtschacht einsetzen, das Fenster höher setzen oder das Gelände senken.")
            } else {
                ("ohne Zugang", "Das Gelände vor der Tür senken oder einen Kellereingang planen.")
            };
            let text = format!("Abdichtung unterbrochen, {} liegt im Erdreich {text}", o.titel());
            b.push(neu(Stufe::Fehler, k, text, hilfe).bei(o.ort));
            continue;
        }
        let oben = seite.oben.as_ref().map(|g| spanne(g, o.loch.s).1);
        if a.wand.is_some() && oben.is_some_and(|g| g > z0 + EPS) && !s.keller.laibungen.contains_key(&o.id) {
            let text = format!("Abdichtung unterbrochen, der Anschluss an {} fehlt", o.titel());
            b.push(neu(Stufe::Fehler, k, text, "Den Anschluss an die Öffnung eintragen.").bei(o.ort));
        }
    }
    // Ein Geschoss mit anderer Außenflucht unterbricht die Wandfläche.
    let Some(h) = &book.house else { return };
    let hoechster = s.seiten.iter().filter_map(|x| x.oben.as_ref()).flatten().map(|p| p.1).fold(f64::MIN, f64::max);
    for i in 1..h.levels.len() {
        if hoechster < s.fussboden[i] - h.levels[i].plate.depth() + EPS {
            break;
        }
        let gleich = aus_waenden(h.doc(doc, i)).is_ok_and(|r| {
            r.len() == s.umriss.len() && r.iter().all(|p| s.umriss.iter().any(|q| q.dist(*p) < 1e-3))
        });
        if !gleich {
            let text = format!("Abdichtung unterbrochen, die Außenwände von {} stehen versetzt", book.level_label(i, 0, false));
            b.push(neu(Stufe::Fehler, ABDICHTUNG, text, "Den Versatz als Detail ausbilden und die Fläche dort gesondert planen."));
        }
    }
}

fn schaechte(s: &Stand, b: &mut Vec<Befund>) {
    for (id, l) in &s.keller.lichtschaechte {
        if !s.schaechte.iter().any(|x| x.id == *id) {
            let text = format!("Fenster {} fehlt in den Außenwänden", l.fenster);
            b.push(neu(Stufe::Fehler, schachtkennung(*id), text, "Ein anderes Fenster wählen oder den Lichtschacht entfernen."));
        }
    }
    for l in &s.schaechte {
        let (k, a, seite) = (schachtkennung(l.id), &l.angabe, &s.seiten[l.seite]);
        let ort = seite.punkt((l.s[0] + l.s[1]) * 0.5, a.ausladung * 0.5);
        let mut melden = |stufe, text: String, hilfe: &str| b.push(neu(stufe, k.clone(), text, hilfe).bei(ort));
        let Some(o) = s.oeffnungen.iter().find(|o| o.id == a.fenster) else { continue };
        let breite = o.loch.s[1] - o.loch.s[0];
        if a.breite < breite - EPS {
            melden(Stufe::Fehler, format!("Schmaler als das Fenster mit {} m", zahl(breite, 2)), "Den Lichtschacht verbreitern.");
        }
        if l.tiefe() < o.loch.z[1] - l.sohle - 1e-3 && l.tiefe() > 0. {
            melden(Stufe::Hinweis, "Oberkante liegt unter dem Fenstersturz".into(), "Oberkante oder Fensterhöhe prüfen.");
        }
        if l.tiefe() <= EPS {
            melden(Stufe::Fehler, "Oberkante liegt unter der Sohle".into(), "Die Oberkante höher setzen.");
        }
        let aussen = [l.s[0] - a.wand, l.s[1] + a.wand];
        if aussen[0] < -EPS || aussen[1] > seite.laenge() + EPS {
            melden(Stufe::Fehler, "Reicht über die Hausecke".into(), "Schmaler ausführen oder das Fenster versetzen.");
        }
        let nachbar = s.schaechte.iter().find(|x| {
            x.id < l.id && x.seite == l.seite && x.s[0] - x.angabe.wand < aussen[1] - EPS && aussen[0] < x.s[1] + x.angabe.wand - EPS
        });
        if let Some(x) = nachbar {
            melden(Stufe::Fehler, format!("Überschneidet {}", schachtkennung(x.id)), "Die Breite verringern oder beide zusammenlegen.");
        }
        if let Some(g) = seite.gelaende.as_ref().map(|g| spanne(g, aussen).1) {
            if g > a.oberkante + EPS {
                let text = format!("Oberkante liegt {} m unter dem Gelände", zahl(g - a.oberkante, 2));
                melden(Stufe::Fehler, text, "Die Oberkante über das Gelände setzen.");
            }
        }
        if s.keller.abdichtung.is_some() && a.anschluss.is_none() {
            let text = "Abdichtung unterbrochen, der Anschluss an Fenster und Wand fehlt";
            melden(Stufe::Fehler, text.into(), "Den Anschluss eintragen.");
        }
        if a.rost.is_none() {
            melden(Stufe::Offen, "Rost fehlt".into(), "Rost mit Sicherung gegen Abheben eintragen.");
        }
        if a.entwaesserung.is_none() {
            melden(Stufe::Offen, "Entwässerung fehlt".into(), "Ablauf eintragen, zum Beispiel an die Drainage.");
        }
    }
}
