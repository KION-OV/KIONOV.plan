//! Bauteile aus Holz und Stahl für die Montage, mit Positionen und Mengen.
//!
//! Gleiche Bauteile teilen sich eine Position. Gleich heißt: gleiche Art,
//! gleicher Querschnitt, gleicher Baustoff und auf den Millimeter gleiche
//! Länge. Querschnitt, Rohdichte und Verbindung bleiben offen, wenn das Modell
//! sie nicht nennt.
use super::fachstand::Lesung;
use crate::{
    ausfuehrung::mass::mm,
    baukoerper::dach::{auswechslung, auswechslung::Stabart, daecher},
    detail::Book,
    kern::Pt,
    platte::balken::{im_geschoss, Balkenlage},
    stuetze::{stoff, Hoehen, Schraffur},
};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Werkstoff {
    Holz,
    Stahl,
}
/// Reihenfolge der Montage: Jedes Bauteil kommt nach denen, auf denen es liegt.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Art {
    Stuetze,
    Traeger,
    Balken,
    Wechsel,
    /// Balken, der an einem Wechsel endet.
    Stichbalken,
    Gratsparren,
    Kehlsparren,
    Sparren,
    Dachwechsel,
    /// Sparren, der an Grat, Kehle oder Wechsel endet.
    Schifter,
}
impl Art {
    pub fn titel(self) -> &'static str {
        match self {
            Self::Stuetze => "Stütze",
            Self::Traeger => "Träger",
            Self::Balken => "Deckenbalken",
            Self::Wechsel => "Wechsel",
            Self::Stichbalken => "Balken am Wechsel",
            Self::Gratsparren => "Gratsparren",
            Self::Kehlsparren => "Kehlsparren",
            Self::Sparren => "Sparren",
            Self::Dachwechsel => "Wechsel im Dach",
            Self::Schifter => "Schifter und Sparren am Wechsel",
        }
    }
}

/// Teil des Gebäudes auf einem Montageplan.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Bereich {
    /// Unterste Platte als Holzbalkendecke. Sie läge sonst im Grundriss unter
    /// der Decke des ersten Geschosses.
    Boden,
    Geschoss(usize),
    Dach,
}

#[derive(Clone, Debug)]
pub(crate) struct Stueck {
    /// Kennung wie in den Tragangaben, bei Balken aus Platte und Nummer.
    pub key: String,
    pub name: String,
    pub art: Art,
    pub querschnitt: Option<String>,
    pub stoff: Option<String>,
    pub laenge: f64,
    pub volumen: Option<f64>,
    pub masse: Option<f64>,
    pub achse: [Pt; 2],
    /// Umriss im Grundriss. Leer, wenn der Querschnitt offen ist.
    pub kontur: Vec<Pt>,
    /// Unter- und Oberkante über ±0,00.
    pub z: Option<[f64; 2]>,
    /// Bearbeitete Anschlüsse an Anfang und Ende.
    pub anschluss: [Option<String>; 2],
    /// Es gibt Teile der Holzwerkplanung. Deren Maße gelten für den Zuschnitt.
    pub werkteil: bool,
}

#[derive(Clone, Debug)]
pub(crate) struct Position {
    pub nr: String,
    pub stuecke: Vec<Stueck>,
}
impl Position {
    pub fn erstes(&self) -> &Stueck {
        &self.stuecke[0]
    }
    pub fn volumen(&self) -> Option<f64> {
        self.stuecke.iter().map(|s| s.volumen).sum()
    }
    pub fn masse(&self) -> Option<f64> {
        self.stuecke.iter().map(|s| s.masse).sum()
    }
}

/// Alle Bauteile eines Bereichs aus dem gewählten Werkstoff.
pub(crate) fn stuecke(book: &Book, l: &Lesung, werkstoff: Werkstoff, bereich: Bereich) -> Vec<Stueck> {
    let mut out = match bereich {
        Bereich::Boden if werkstoff == Werkstoff::Holz => balken(book, bereich),
        Bereich::Boden => Vec::new(),
        Bereich::Geschoss(ix) => {
            let mut v = staebe(book, werkstoff, ix);
            if werkstoff == Werkstoff::Holz {
                v.extend(balken(book, bereich));
            }
            v
        }
        Bereich::Dach if werkstoff == Werkstoff::Holz => sparren(book),
        Bereich::Dach => Vec::new(),
    };
    if let Some(a) = &l.auszug {
        for s in &mut out {
            for x in a.anschluesse.iter().filter(|x| x.bauteil == s.key) {
                let ende = &mut s.anschluss[x.ende.min(1)];
                *ende = Some(ende.take().map_or_else(|| x.text.clone(), |t| format!("{t}; {}", x.text)));
            }
            s.werkteil = a.werkbild.as_ref().is_some_and(|w| w.zu(&s.key).next().is_some());
        }
    }
    out
}

fn staebe(book: &Book, werkstoff: Werkstoff, ix: usize) -> Vec<Stueck> {
    let h = Hoehen::aus(book);
    let passt = |key: &str| {
        stoff(key).filter(|s| match werkstoff {
            Werkstoff::Holz => s.schraffur == Schraffur::Holz,
            Werkstoff::Stahl => s.schraffur == Schraffur::Stahl,
        })
    };
    let mut out = Vec::new();
    for s in book.tragwerk.stuetzen.values().filter(|s| s.ebene == ix) {
        let Some(m) = passt(&s.stoff) else { continue };
        let (u, o) = s.z(&h);
        let volumen = s.volumen(&h);
        out.push(Stueck {
            key: format!("stuetze/{}", s.id),
            name: s.kennung(),
            art: Art::Stuetze,
            querschnitt: Some(s.querschnitt.text()),
            stoff: Some(m.name),
            laenge: s.laenge(&h),
            volumen: Some(volumen),
            masse: Some(volumen * m.rho),
            achse: [s.fuss; 2],
            kontur: s.kontur(),
            z: Some([u, o]),
            anschluss: [None, None],
            werkteil: false,
        });
    }
    for t in book.tragwerk.traeger.values().filter(|t| t.ebene == ix) {
        let Some(m) = passt(&t.stoff) else { continue };
        let (u, o) = t.z(&h);
        out.push(Stueck {
            key: format!("traeger/{}", t.id),
            name: t.kennung(),
            art: Art::Traeger,
            querschnitt: Some(t.querschnitt.text()),
            stoff: Some(m.name),
            laenge: t.laenge(),
            volumen: Some(t.volumen()),
            masse: Some(t.volumen() * m.rho),
            achse: [t.a, t.b],
            kontur: t.kontur(),
            z: Some([u, o]),
            anschluss: [None, None],
            werkteil: false,
        });
    }
    out
}

/// Holzbalkendecke mit allem, was ihre Verlegung bestimmt.
pub(crate) struct Lage {
    pub key: String,
    pub balken: Balkenlage,
    pub rand: Vec<Pt>,
    loecher: Vec<Vec<Pt>>,
    /// Unterkante der Balken über ±0,00.
    uk: f64,
}
/// Balkenlage über dem Geschoss oder die der untersten Platte.
pub(crate) fn balkenlage(book: &Book, bereich: Bereich) -> Option<Lage> {
    let h = book.house.as_ref()?;
    let platte = match bereich {
        Bereich::Boden => 0,
        Bereich::Geschoss(ix) if ix < h.levels.len() => ix + 1,
        _ => return None,
    };
    if let Some(l) = h.levels.get(platte) {
        let balken = l.plate.holz?;
        return Some(Lage {
            key: book.identity.key(&format!("slab/{platte}")),
            balken,
            rand: l.plate.outline.clone(),
            loecher: im_geschoss(h, book, platte),
            uk: h.z(platte) + balken.uk_balken(l.plate.finish),
        });
    }
    let balken = h.roof.holz?;
    let ix = platte - 1;
    Some(Lage {
        key: book.identity.key("roof-slab"),
        balken,
        rand: h.roof.outline.clone(),
        loecher: Vec::new(),
        uk: h.z(ix) + h.levels[ix].clear + balken.untersicht,
    })
}
fn balken(book: &Book, bereich: Bereich) -> Vec<Stueck> {
    let mut out = Vec::new();
    if let Some(Lage { key, balken: b, rand, loecher, uk }) = balkenlage(book, bereich) {
        let v = b.verlegen(&rand, &loecher);
        let am_wechsel = |p: Pt| v.wechsel.iter().any(|&(a, z)| abstand(p, a, z) < b.breite * 0.5 + 0.001);
        let balken = v.balken.iter().map(|&(a, z)| {
            let art = if am_wechsel(a) || am_wechsel(z) { Art::Stichbalken } else { Art::Balken };
            (art, a, z)
        });
        let alle: Vec<_> = balken.chain(v.wechsel.iter().map(|&(a, z)| (Art::Wechsel, a, z))).collect();
        for (n, (art, a, z)) in alle.into_iter().enumerate() {
            let laenge = a.dist(z);
            if laenge < 1e-6 {
                continue;
            }
            let u = (z - a) * (1. / laenge);
            let q = Pt::new(-u.y, u.x) * (b.breite * 0.5);
            out.push(Stueck {
                key: format!("{key}#{n}"),
                name: format!("{} {}", art.titel(), n + 1),
                art,
                querschnitt: Some(rechteck(b.breite, b.hoehe)),
                // Die Balkenlage nennt keine Festigkeitsklasse und keine Rohdichte.
                stoff: None,
                laenge,
                volumen: Some(laenge * b.breite * b.hoehe),
                masse: None,
                achse: [a, z],
                kontur: vec![a - q, z - q, z + q, a + q],
                z: Some([uk, uk + b.hoehe]),
                anschluss: [None, None],
                werkteil: false,
            });
        }
    }
    out
}
fn rechteck(b: f64, h: f64) -> String {
    let cm = |x: f64| {
        let t = format!("{:.1}", x * 100.);
        t.strip_suffix(".0").map_or_else(|| t.replace('.', ","), str::to_owned)
    };
    format!("{}/{} cm", cm(b), cm(h))
}
/// Abstand eines Punkts von einer Strecke.
fn abstand(p: Pt, a: Pt, b: Pt) -> f64 {
    let (u, v) = (b - a, p - a);
    let l = u.x * u.x + u.y * u.y;
    let t = if l > 0. { ((v.x * u.x + v.y * u.y) / l).clamp(0., 1.) } else { 0. };
    p.dist(a + u * t)
}

fn sparren(book: &Book) -> Vec<Stueck> {
    let mut out = Vec::new();
    let grund = |p: [f64; 3]| Pt::new(p[0], p[1]);
    for d in daecher(book) {
        let alle = auswechslung::staebe(book, d);
        let wechsel: Vec<_> = alle
            .iter()
            .filter(|s| s.art == Stabart::Wechsel)
            .map(|s| (grund(s.von), grund(s.bis)))
            .collect();
        for s in &alle {
            let (a, b) = (grund(s.von), grund(s.bis));
            let endet = |p: Pt| wechsel.iter().any(|&(x, y)| abstand(p, x, y) < 0.02);
            let art = match s.art {
                Stabart::Wechsel => Art::Dachwechsel,
                Stabart::Gratsparren => Art::Gratsparren,
                Stabart::Kehlsparren => Art::Kehlsparren,
                Stabart::Schifter => Art::Schifter,
                Stabart::Sparren if endet(a) || endet(b) => Art::Schifter,
                Stabart::Sparren => Art::Sparren,
            };
            out.push(Stueck {
                key: s.key.clone(),
                name: s.name.clone(),
                art,
                querschnitt: None,
                stoff: None,
                laenge: s.laenge,
                volumen: None,
                masse: None,
                achse: [a, b],
                kontur: Vec::new(),
                // Bezug ist das Geschoss des Dachs, nicht ±0,00.
                z: None,
                anschluss: [None, None],
                werkteil: false,
            });
        }
    }
    out
}

/// Fasst gleiche Bauteile zusammen. Die Nummer beginnt mit `H` oder `S` und
/// dem Geschoss, damit jede Position im Projekt nur einmal vorkommt.
pub(crate) fn positionen(stuecke: Vec<Stueck>, werkstoff: Werkstoff, bereich: Bereich) -> Vec<Position> {
    let mut gruppen: BTreeMap<(Art, String, String, i64, bool), Vec<Stueck>> = BTreeMap::new();
    for s in stuecke {
        let oder = |t: &Option<String>| t.clone().unwrap_or_default();
        let key = (s.art, oder(&s.querschnitt), oder(&s.stoff), mm(s.laenge), s.werkteil);
        gruppen.entry(key).or_default().push(s);
    }
    let w = if werkstoff == Werkstoff::Holz { "H" } else { "S" };
    let ort = match bereich {
        Bereich::Geschoss(ix) => (ix + 1).to_string(),
        Bereich::Boden => "B".into(),
        Bereich::Dach => "D".into(),
    };
    gruppen.into_values().enumerate().map(|(i, stuecke)| Position { nr: format!("{w}{ort}.{}", i + 1), stuecke }).collect()
}
/// Montageschritte in ihrer Reihenfolge mit den Nummern der Positionen.
pub(crate) fn folge(positionen: &[Position]) -> Vec<(Art, Vec<String>)> {
    let mut out: Vec<(Art, Vec<String>)> = Vec::new();
    for p in positionen {
        let art = p.erstes().art;
        match out.last_mut() {
            Some((a, v)) if *a == art => v.push(p.nr.clone()),
            _ => out.push((art, vec![p.nr.clone()])),
        }
    }
    out
}
