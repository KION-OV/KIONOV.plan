//! Schraffur je Baustoff auf beliebigen Vielecken mit Löchern und die Einträge
//! der Legende. Jede Schraffur ist ohne Farbe erkennbar. Ein unbekannter
//! Baustoff ([`None`]) bleibt leer, das Blatt nennt ihn als offen.
use super::stift::{self, Stift, ANGABE, GRAU, PAPIER, TINTE};
use super::Stil;
use crate::ausbau::Stoff;
use crate::detail::material::System;
use crate::planblatt::Drawing;
use eframe::egui::{pos2, vec2, Pos2, Rect, Vec2};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Baustoff {
    Stahlbeton,
    Beton,
    Mauerwerk,
    /// Holz, längs zur Faser geschnitten.
    HolzLaengs,
    /// Holz, quer zur Faser geschnitten, und Brettsperrholz.
    HolzQuer,
    Stahl,
    /// Wand aus Ständern mit gefülltem Zwischenraum.
    Staenderwerk,
    /// Holz und Beton im Verbund.
    Verbund,
    DaemmungWeich,
    DaemmungHart,
    Putz,
    Estrich,
    /// Gipsplatten und andere Trockenbauplatten.
    Platte,
    Belag,
    Schuettung,
    Glas,
    /// Abdichtung, Dampfsperre und andere Bahnen.
    Bahn,
    Erdreich,
}
impl Baustoff {
    pub fn titel(self) -> &'static str {
        match self {
            Self::Stahlbeton => "Stahlbeton",
            Self::Beton => "Beton unbewehrt",
            Self::Mauerwerk => "Mauerwerk",
            Self::HolzLaengs => "Holz längs",
            Self::HolzQuer => "Holz quer, Brettsperrholz",
            Self::Stahl => "Stahl, Metall",
            Self::Staenderwerk => "Ständerwand",
            Self::Verbund => "Holz-Beton-Verbund",
            Self::DaemmungWeich => "Dämmung weich",
            Self::DaemmungHart => "Dämmung hart",
            Self::Putz => "Putz",
            Self::Estrich => "Estrich",
            Self::Platte => "Bauplatte",
            Self::Belag => "Belag",
            Self::Schuettung => "Schüttung",
            Self::Glas => "Glas",
            Self::Bahn => "Abdichtung, Bahn",
            Self::Erdreich => "Erdreich",
        }
    }
    /// Tragende Baustoffe erhalten die kräftige Schnittkante.
    pub fn tragend(self) -> bool {
        self <= Self::Verbund
    }
    pub fn kern(s: System) -> Self {
        match s {
            System::Masonry => Self::Mauerwerk,
            System::Reinforced => Self::Stahlbeton,
            System::Clt => Self::HolzQuer,
            System::SteelFrame => Self::Staenderwerk,
            System::TimberComposite => Self::Verbund,
        }
    }
    /// Schicht des Innenausbaus. Ein Hohlraum hat keinen Baustoff.
    pub fn ausbau(s: Stoff, name: &str) -> Option<Self> {
        match s {
            Stoff::Belag => Some(Self::Belag),
            Stoff::Estrich => Some(Self::Estrich),
            Stoff::Trittschall | Stoff::Daemmung => Self::aus_name(name).filter(|b| b.gedaemmt()).or(Some(Self::DaemmungWeich)),
            Stoff::Schuettung => Some(Self::Schuettung),
            Stoff::Putz => Some(Self::Putz),
            Stoff::Platte => Some(Self::Platte),
            Stoff::Hohlraum => None,
        }
    }
    fn gedaemmt(self) -> bool {
        matches!(self, Self::DaemmungWeich | Self::DaemmungHart)
    }
    /// Baustoff aus dem Namen einer Schicht. Unbekannte Namen ergeben `None`,
    /// geraten wird nichts.
    pub fn aus_name(name: &str) -> Option<Self> {
        let n = name.to_lowercase();
        let hat = |w: &[&str]| w.iter().any(|w| n.contains(w));
        // Die spezielleren Begriffe stehen zuerst: „Holzfaser“ ist keine
        // Holzbohle, „Stahlbeton“ kein Stahl, „Estrichdämmung“ kein Estrich.
        Some(if hat(&["xps", "eps", "pur", "pir", "schaumglas", "perimeter", "hartschaum", "polystyrol"]) {
            Self::DaemmungHart
        } else if hat(&["mineralwolle", "steinwolle", "glaswolle", "holzfaser", "zellulose", "dämm", "trittschall"]) {
            Self::DaemmungWeich
        } else if hat(&["abdichtung", "dampfsperre", "dampfbremse", "bahn", "folie", "dränmatte"]) {
            Self::Bahn
        } else if hat(&["dachziegel", "dachstein"]) {
            Self::Belag
        } else if hat(&["stahlbeton", "bewehrt"]) && !hat(&["unbewehrt"]) {
            Self::Stahlbeton
        } else if hat(&["porenbeton", "mauerwerk", "ziegel", "kalksandstein", "bimsstein", "naturstein"]) {
            Self::Mauerwerk
        } else if hat(&["estrich"]) {
            Self::Estrich
        } else if hat(&["beton"]) {
            Self::Beton
        } else if hat(&["putz"]) {
            Self::Putz
        } else if hat(&["gips", "zementplatte", "bauplatte"]) {
            Self::Platte
        } else if hat(&["parkett", "fliese", "feinsteinzeug", "linoleum", "teppich", "belag"]) {
            Self::Belag
        } else if hat(&["schüttung", "kies", "splitt", "substrat"]) {
            Self::Schuettung
        } else if hat(&["brettsperrholz", "sparren", "balken"]) {
            Self::HolzQuer
        } else if hat(&["holz", "osb", "schalung", "lattung", "bohle", "beplankung"]) {
            Self::HolzLaengs
        } else if hat(&["stahl", "blech"]) {
            Self::Stahl
        } else if hat(&["glas"]) {
            Self::Glas
        } else if hat(&["erdreich", "boden gewachsen", "hinterfüllung"]) {
            Self::Erdreich
        } else {
            return None;
        })
    }
}

/// Schar paralleler Linien: Richtung, Abstand, Versatz, Strichmuster.
type Schar = (Vec2, f32, f32, &'static [f32]);
const VOLL: &[f32] = &[];

/// Füllt eine geschnittene Fläche. `ringe` sind Außenrand und Löcher in
/// Papiermillimetern. `laengs` ist die Richtung des Bauteils, daran richten
/// sich Dämmung und Holz aus. Den Rand zeichnet der Aufrufer.
pub(crate) fn fuellen(d: &mut Drawing, stil: &Stil, ringe: &[Vec<Pos2>], stoff: Option<Baustoff>, laengs: Vec2) {
    let punkte = || ringe.iter().flatten();
    let Some(stoff) = stoff.filter(|_| punkte().count() > 2) else { return };
    let u = if laengs.length() < 1e-6 { vec2(1., 0.) } else { laengs.normalized() };
    let v = vec2(-u.y, u.x);
    let spanne = |r: Vec2| {
        punkte().fold([f32::INFINITY, f32::NEG_INFINITY], |[a, b], p| {
            let x = p.to_vec2().dot(r);
            [a.min(x), b.max(x)]
        })
    };
    let quer = spanne(v);
    let dicke = quer[1] - quer[0];
    let breite = Stift::Fein.mm(stil.massstab);
    let schraeg = |g: f32| Vec2::angled(g.to_radians());
    let mut scharen: Vec<Schar> = Vec::new();
    match stoff {
        Baustoff::Stahl | Baustoff::Bahn => {
            // Bahnen, Bleche und schlanke Profile sind auf dem Papier schwarz.
            if dicke < 1.2 || stoff == Baustoff::Bahn {
                if let [ring] = ringe {
                    for t in dreiecke(ring) {
                        d.path(t, TINTE, 0.);
                    }
                }
                return;
            }
            scharen.extend([(schraeg(-45.), 1.6, 0., VOLL), (schraeg(-45.), 1.6, 0.4, VOLL)]);
        }
        // Dünne Schichten bleiben lesbar, wenn nur ihr Rand steht.
        _ if dicke < 0.9 => return,
        Baustoff::Mauerwerk => scharen.push((schraeg(-45.), 1.8, 0., VOLL)),
        Baustoff::Stahlbeton => scharen.extend([(schraeg(-45.), 2.8, 0., VOLL), (schraeg(-45.), 2.8, 1.4, &[1.4, 0.8])]),
        Baustoff::Beton => scharen.push((schraeg(-45.), 1.8, 0., &[1.4, 0.8])),
        Baustoff::HolzLaengs => scharen.push((u, 0.9, 0., VOLL)),
        Baustoff::HolzQuer => scharen.extend([(v, 1.1, 0., VOLL)]),
        Baustoff::Staenderwerk => scharen.extend([(v, 9., 0., VOLL), (v, 9., 0.8, VOLL)]),
        Baustoff::Verbund => scharen.extend([(v, 2.2, 0., VOLL), (schraeg(-45.), 2.2, 0., &[1.4, 0.8])]),
        Baustoff::DaemmungHart => scharen.extend([(u + v, 2.2, 0., VOLL), (u - v, 2.2, 0., VOLL)]),
        Baustoff::Putz => scharen.push((u, 0.7, 0.35, &[0.25, 0.9])),
        Baustoff::Estrich => scharen.push((u, 1.1, 0.55, &[0.3, 1.6])),
        Baustoff::Platte => scharen.push((v, 2., 0., VOLL)),
        Baustoff::Belag => scharen.push((u, 0.6, 0.3, VOLL)),
        Baustoff::Schuettung => scharen.push((u, 1.3, 0.65, &[0.7, 1.3])),
        Baustoff::Glas => scharen.push((u, 1.2, 0.6, VOLL)),
        Baustoff::Erdreich => {
            scharen.extend([(schraeg(-45.), 6., 0., VOLL), (schraeg(-45.), 6., 0.7, VOLL), (schraeg(-45.), 6., 1.4, VOLL)])
        }
        Baustoff::DaemmungWeich => {
            zickzack(d, ringe, u, v, spanne(u), quer, breite);
            return;
        }
    }
    for (richtung, abstand, versatz, muster) in scharen {
        schar(d, ringe, richtung.normalized(), abstand, versatz, muster, breite);
    }
}

/// Dreiecke eines einfachen Vielecks als Fächer. Er genügt für konvexe Profile.
fn dreiecke(ring: &[Pos2]) -> Vec<Vec<Pos2>> {
    (1..ring.len().saturating_sub(1)).map(|i| vec![ring[0], ring[i], ring[i + 1]]).collect()
}

/// Abschnitte der Strecke `a`–`b` innerhalb der Ringe, als Anteile.
fn innen(ringe: &[Vec<Pos2>], a: Pos2, b: Pos2) -> Vec<[f32; 2]> {
    let r = b - a;
    let n = vec2(-r.y, r.x);
    let mut t = Vec::new();
    for ring in ringe {
        for (i, &p) in ring.iter().enumerate() {
            let q = ring[(i + 1) % ring.len()];
            let (h, k) = ((p - a).dot(n), (q - a).dot(n));
            // Halboffen: Eine getroffene Ecke zählt genau einmal.
            if (h > 0.) != (k > 0.) {
                let s = p + (q - p) * (h / (h - k));
                t.push((s - a).dot(r) / r.length_sq());
            }
        }
    }
    t.sort_by(f32::total_cmp);
    t.chunks_exact(2).map(|c| [c[0].clamp(0., 1.), c[1].clamp(0., 1.)]).filter(|c| c[1] - c[0] > 1e-5).collect()
}

fn schar(d: &mut Drawing, ringe: &[Vec<Pos2>], u: Vec2, abstand: f32, versatz: f32, muster: &[f32], breite: f32) {
    let v = vec2(-u.y, u.x);
    let (mut lo, mut hi) = (vec2(f32::INFINITY, f32::INFINITY), vec2(f32::NEG_INFINITY, f32::NEG_INFINITY));
    for p in ringe.iter().flatten() {
        let q = vec2(p.to_vec2().dot(u), p.to_vec2().dot(v));
        (lo, hi) = (lo.min(q), hi.max(q));
    }
    // Gemeinsamer Nullpunkt auf dem Papier: Die Schraffur läuft über
    // Bauteilgrenzen durch.
    let n0 = ((lo.y - versatz) / abstand).ceil() as i64;
    let n1 = ((hi.y - versatz) / abstand).floor() as i64;
    for n in (n0..=n1).take(20_000) {
        let quer = v * (n as f32 * abstand + versatz + 1e-4);
        let (a, b) = ((u * (lo.x - 1.) + quer).to_pos2(), (u * (hi.x + 1.) + quer).to_pos2());
        let len = a.distance(b);
        for [s, t] in innen(ringe, a, b) {
            if muster.is_empty() {
                d.line(a + u * (s * len), a + u * (t * len), breite, GRAU);
                continue;
            }
            // Das Muster hat denselben Ursprung, jede zweite Reihe ist versetzt.
            let takt = muster[0] + muster[1];
            let start = lo.x - 1. + s * len;
            let ende = lo.x - 1. + t * len;
            let halb = if n % 2 == 0 { 0. } else { takt * 0.5 };
            let mut k = ((start - halb) / takt).floor() * takt + halb;
            while k < ende {
                let (x, y) = (k.max(start), (k + muster[0]).min(ende));
                if y - x > 0.05 {
                    d.line((u * x + quer).to_pos2(), (u * y + quer).to_pos2(), breite, GRAU);
                }
                k += takt;
            }
        }
    }
}

/// Weiche Dämmung: eine Welle aus geraden Strichen zwischen beiden Rändern.
fn zickzack(d: &mut Drawing, ringe: &[Vec<Pos2>], u: Vec2, v: Vec2, laengs: [f32; 2], quer: [f32; 2], breite: f32) {
    let schritt = ((quer[1] - quer[0]) * 0.45).clamp(0.7, 2.5);
    let n0 = (laengs[0] / schritt).floor() as i64;
    let n1 = (laengs[1] / schritt).ceil() as i64;
    let punkt = |n: i64| (u * (n as f32 * schritt) + v * quer[usize::from(n.rem_euclid(2) == 1)]).to_pos2();
    for n in (n0..n1).take(20_000) {
        let (a, b) = (punkt(n), punkt(n + 1));
        for [s, t] in innen(ringe, a, b) {
            d.line(a + (b - a) * s, a + (b - a) * t, breite, GRAU);
        }
    }
}

/// Felder der Legende für die verwendeten Baustoffe, untereinander ab `ort`.
/// Liefert die belegte Fläche.
pub(crate) fn legende(d: &mut Drawing, stil: &Stil, stoffe: &BTreeSet<Baustoff>, ort: Pos2) -> Rect {
    const FELD: Vec2 = vec2(12., 5.);
    const REIHE: f32 = 6.6;
    let von = d.marks.len();
    let mut rechts: f32 = 0.;
    for (i, s) in stoffe.iter().enumerate() {
        let r = Rect::from_min_size(ort + vec2(0., REIHE * i as f32), FELD);
        let ring = vec![r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()];
        d.fill(r, PAPIER);
        fuellen(d, stil, std::slice::from_ref(&ring), Some(*s), vec2(1., 0.));
        let kante = if s.tragend() { Stift::Tragend } else { Stift::Schnitt };
        stift::umriss(d, &ring, stift::Strichart::Voll, kante.mm(stil.massstab), TINTE);
        d.text(r.right() + 2.5, r.center().y, s.titel(), ANGABE, TINTE, false, -1);
        rechts = rechts.max(FELD.x + 2.5 + crate::planblatt::width(s.titel(), ANGABE, false));
    }
    d.feststellen(von);
    Rect::from_min_max(ort, pos2(ort.x + rechts, ort.y + REIHE * stoffe.len() as f32))
}
