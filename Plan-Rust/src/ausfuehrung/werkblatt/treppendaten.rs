//! PLN-16 · Treppe in Zahlen für den Treppenplan: Läufe, Podeste, Durchgang und
//! Unterseite, alles entlang der Lauflinie. Gerechnet wird mit denselben
//! Funktionen wie in Grundriss, Schnitt und Mengen.
use crate::detail::Book;
use crate::gebaeude::House;
use crate::kern::Pt;
use crate::treppe::{form::Bauart, oeffnung, Kennung, Stair};

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Lauf {
    /// Lauflänge am Anfang und Ende.
    pub von: f64,
    pub bis: f64,
    pub auftritte: usize,
    pub steigungen: usize,
    /// Zahl der Steigungen unterhalb des Laufs.
    pub ab: usize,
}
impl Lauf {
    pub fn laenge(&self) -> f64 {
        self.bis - self.von
    }
    pub fn auftritt(&self) -> f64 {
        self.laenge() / self.auftritte.max(1) as f64
    }
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Podest {
    pub von: f64,
    pub bis: f64,
    /// Steigungen bis zur Oberkante.
    pub nach: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Treppendaten {
    pub name: String,
    /// OK Fertigfußboden am Antritt und am Austritt über ±0,00.
    pub z: [f64; 2],
    pub hoehe: f64,
    pub steigungen: usize,
    pub steigung: f64,
    pub auftritt: f64,
    pub breite: f64,
    /// Länge der Lauflinie.
    pub laenge: f64,
    pub laeufe: Vec<Lauf>,
    pub podeste: Vec<Podest>,
    pub gewendelt: bool,
    pub innenauftritt: Option<f64>,
    pub bauart: Bauart,
    /// Kleinste lichte Höhe über den Auftritten unter der Decke.
    pub durchgang: f64,
    /// Auftritte unter der Decke. Über dem letzten liegt die engste Stelle.
    pub bedeckt: usize,
    /// Abschnitte der Lauflinie unter der Decke.
    pub decke: Vec<[f64; 2]>,
    /// Öffnung in der Decke, kleine und große Ecke im Grundriss.
    pub loch: (Pt, Pt),
    /// Dicke des Bodenaufbaus unten und oben.
    pub aufbau: [f64; 2],
    /// Dicke der Rohdecke oben.
    pub rohdecke: f64,
    /// Unterkante Rohdecke über OK Fertigfußboden unten.
    pub licht: f64,
}

pub(crate) fn kennungen(book: &Book) -> Vec<Kennung> {
    let Some(h) = &book.house else { return Vec::new() };
    h.stairs.iter().filter(|s| s.lower + 1 < h.levels.len()).map(Stair::kennung).collect()
}
pub(crate) fn treppe<'a>(book: &'a Book, objekt: &str) -> Result<(&'a House, &'a Stair), String> {
    let h = book.house.as_ref().ok_or("Ohne Geschosse gibt es keine Treppe.")?;
    let k = Kennung::lesen(objekt).ok_or("Die Kennung dieses Blatts ist unvollständig.")?;
    let s = h
        .treppe(k)
        .filter(|s| s.lower + 1 < h.levels.len())
        .ok_or("Diese Treppe gibt es im Modell nicht mehr.")?;
    Ok((h, s))
}

/// Abschnitte der Lauflinie außerhalb der Deckenöffnung.
fn unter_decke(s: &Stair, laenge: f64) -> Vec<[f64; 2]> {
    const N: usize = 400;
    let linie = s.linie();
    let (lo, hi) = s.hole();
    let bedeckt = |x: f64| {
        let p = linie.punkt(x).0;
        !(p.x > lo.x - 1e-9 && p.x < hi.x + 1e-9 && p.y > lo.y - 1e-9 && p.y < hi.y + 1e-9)
    };
    // Zwischen zwei Rasterpunkten sucht eine Halbierung die Kante der Öffnung.
    let kante = |mut a: f64, mut b: f64| {
        let links = bedeckt(a);
        for _ in 0..40 {
            let m = (a + b) * 0.5;
            if bedeckt(m) == links {
                a = m;
            } else {
                b = m;
            }
        }
        (a + b) * 0.5
    };
    let x = |i: usize| laenge * i as f64 / N as f64;
    let mut out: Vec<[f64; 2]> = Vec::new();
    let mut offen = bedeckt(0.).then_some(0.);
    for i in 1..=N {
        match (offen, bedeckt(x(i))) {
            (None, true) => offen = Some(kante(x(i - 1), x(i))),
            (Some(von), false) => {
                out.push([von, kante(x(i - 1), x(i))]);
                offen = None;
            }
            _ => {}
        }
    }
    out.extend(offen.map(|von| [von, laenge]));
    out.retain(|a| a[1] - a[0] > 1e-3);
    out
}

pub(crate) fn lesen(book: &Book, objekt: &str) -> Result<Treppendaten, String> {
    let (h, s) = treppe(book, objekt)?;
    let teilung = s.linie().teilung(s.art.form, s.rises.saturating_sub(1));
    let (mut laeufe, mut podeste): (Vec<Lauf>, Vec<Podest>) = (Vec::new(), Vec::new());
    let mut neu = true;
    for (i, &(von, bis, podest)) in teilung.iter().enumerate() {
        if podest {
            podeste.push(Podest { von, bis, nach: i + 1 });
            neu = true;
        } else if neu {
            // Vor dem ersten und hinter dem letzten Auftritt liegt je eine Steigung.
            laeufe.push(Lauf { von, bis, auftritte: 1, steigungen: 2, ab: i });
            neu = false;
        } else if let Some(l) = laeufe.last_mut() {
            l.bis = bis;
            l.auftritte += 1;
            l.steigungen += 1;
        }
    }
    let laenge = s.linie().laenge();
    let z0 = h.z(s.lower);
    let hoehe = s.height(h);
    let oben = &h.levels[s.lower + 1].plate;
    Ok(Treppendaten {
        name: oeffnung::name(h, s.kennung()),
        z: [z0, z0 + hoehe],
        hoehe,
        steigungen: s.rises,
        steigung: s.rise(h),
        auftritt: s.going(),
        breite: s.width,
        laenge,
        laeufe,
        podeste,
        gewendelt: s.verziehbar(),
        innenauftritt: s.innenauftritt(),
        bauart: s.art.bauart,
        durchgang: oeffnung::kopfhoehe(s, h, &book.decken),
        bedeckt: s.unter(s.hole()),
        decke: unter_decke(s, laenge),
        loch: s.hole(),
        aufbau: [h.levels[s.lower].plate.finish, oben.finish],
        rohdecke: oben.slab,
        licht: h.levels[s.lower].clear,
    })
}

impl Treppendaten {
    /// Schrittmaß aus zwei Steigungen und einem Auftritt.
    pub fn schrittmass(&self) -> f64 {
        2. * self.steigung + self.auftritt
    }
    /// Neigung in Grad.
    pub fn neigung(&self) -> f64 {
        self.steigung.atan2(self.auftritt).to_degrees()
    }
    /// Oberseite der Stufen als Linienzug über OK Fertigfußboden unten.
    pub fn stufen(&self) -> Vec<[f64; 2]> {
        let mut out = vec![[0., 0.]];
        let mut kante = |von: f64, bis: f64, nach: usize| {
            let z = nach as f64 * self.steigung;
            out.extend([[von, z], [bis, z]]);
        };
        let mut teile: Vec<(f64, f64, usize)> = self.podeste.iter().map(|p| (p.von, p.bis, p.nach)).collect();
        for l in &self.laeufe {
            let g = l.auftritt();
            teile.extend((0..l.auftritte).map(|j| (l.von + g * j as f64, l.von + g * (j + 1) as f64, l.ab + j + 1)));
        }
        teile.sort_by_key(|t| t.2);
        for (von, bis, nach) in teile {
            kante(von, bis, nach);
        }
        out.push([self.laenge, self.hoehe]);
        out
    }
    /// Unterseite der Laufplatte als Linienzug über OK Fertigfußboden unten.
    /// Nur bei Massivtreppen mit geraden Läufen. Die Dicke gilt rechtwinklig
    /// zum Lauf ab der inneren Stufenecke.
    pub fn unterseite(&self) -> Option<Vec<[f64; 2]>> {
        if self.bauart != Bauart::Massiv || self.gewendelt {
            return None;
        }
        let d = self.bauart.laufplatte();
        // Geraden z = m · s + b in der Reihenfolge der Lauflinie.
        let mut teile: Vec<(f64, [f64; 2])> = Vec::new();
        for l in &self.laeufe {
            let m = self.steigung / l.auftritt();
            let fuss = l.ab as f64 * self.steigung;
            teile.push((l.von, [m, fuss - m * l.von - d * (1. + m * m).sqrt()]));
        }
        for p in &self.podeste {
            teile.push((p.von, [0., p.nach as f64 * self.steigung - d]));
        }
        teile.sort_by(|a, b| a.0.total_cmp(&b.0));
        let wert = |g: [f64; 2], s: f64| g[0] * s + g[1];
        let (erste, letzte) = (teile.first()?.1, teile.last()?.1);
        // Unten steht die Platte auf der Rohdecke.
        let boden = -self.aufbau[0];
        let mut out = vec![if wert(erste, 0.) < boden && erste[0] > 1e-9 {
            [(boden - erste[1]) / erste[0], boden]
        } else {
            [0., wert(erste, 0.)]
        }];
        for w in teile.windows(2) {
            let (a, b) = (w[0].1, w[1].1);
            if (a[0] - b[0]).abs() > 1e-9 {
                let s = (b[1] - a[1]) / (a[0] - b[0]);
                out.push([s, wert(a, s)]);
            }
        }
        out.push([self.laenge, wert(letzte, self.laenge)]);
        Some(out)
    }
}
