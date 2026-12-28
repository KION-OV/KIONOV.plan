//! BIM-36 · Sheddach: gleich tiefe Pultstreifen hintereinander.
//!
//! Zwischen der hohen Kante eines Streifens und der Dachhaut des nächsten steht
//! eine senkrechte Glasfläche. Sie ist ein eigenes Bauteil mit dauerhafter
//! Kennung. 3D, Schnitt, Mengen und IFC lesen denselben Körper. Die letzte hohe
//! Kante liegt über der Außenwand, dort führt das Dach die Wand hoch. Das
//! Wasser sammelt sich innen am Fuß der Glasflächen.
use super::flaechen::{ccw, Ebene};
use super::formen::{dot, meter, Richtung};
use super::wand::Kopf;
use super::*;
use crate::schichten::Lage;

/// Bautiefe der Glasfläche im Entwurf. Aufbau und U-Wert bleiben offen.
const TIEFE: f64 = 0.10;
/// Kleinste lichte Höhe einer Glasfläche.
const HOEHE: f64 = 0.20;

/// Glasfläche zwischen zwei Shedstreifen.
#[derive(Clone, Debug)]
pub(crate) struct Glasband {
    pub id: String,
    pub name: String,
    /// Körper über dem Bezugsgeschoss.
    pub kopf: Kopf,
    /// Länge, lichte Höhe an der Außenseite und Ansichtsfläche.
    pub laenge: f64,
    pub hoehe: f64,
    pub flaeche: f64,
    /// Beginn der Außenseite im Grundriss und Richtung entlang der Fläche.
    pub start: Pt,
    pub entlang: Pt,
    /// Wohin das Glas zeigt.
    pub blick: Pt,
}
impl Glasband {
    /// Innenseite des Glases im Grundriss, vom Anfang bis zum Ende.
    pub(crate) fn innenseite(&self) -> (Pt, Pt) {
        let a = self.start - self.blick * TIEFE;
        (a, a + self.entlang * self.laenge)
    }
}

fn rechteck(p: &[Pt]) -> bool {
    p.len() == 4
        && (0..4).all(|i| {
            let (u, v) = (p[(i + 1) % 4] - p[i], p[(i + 2) % 4] - p[(i + 1) % 4]);
            dot(u, v).abs() < 1e-6 * u.dist(Pt::default()) * v.dist(Pt::default())
        })
}

/// Streifen ab der Kante, zu der das Glas zeigt. Ohne Eingabe liegen die
/// Streifen quer zur längeren Seite und sind etwa 5 m tief. `ring` läuft gegen
/// den Uhrzeigersinn.
pub(super) fn teile(ring: &[Pt], neigung: f64, sheds: Option<usize>, blick: Option<Pt>) -> R<Vec<Teil>> {
    if !rechteck(ring) {
        return Err("Ein Sheddach besteht aus gleichen Streifen und braucht einen rechteckigen Umriss. Den Umriss als Rechteck zeichnen oder das Haus mit mehreren Dächern decken.".into());
    }
    let laenge = |i: usize| ring[i].dist(ring[(i + 1) % 4]);
    let aussen = |i: usize| {
        let u = (ring[(i + 1) % 4] - ring[i]) * (1. / laenge(i));
        Pt::new(u.y, -u.x)
    };
    let kurz = usize::from(laenge(1) < laenge(0) - 1e-9);
    let (auswahl, ziel) = match blick {
        Some(r) => (vec![0, 1, 2, 3], r),
        // Von beiden Schmalseiten die obere, bei gleicher Höhe die linke.
        None => (vec![kurz, kurz + 2], Pt::new(-1e-3, -1.)),
    };
    let passt = |i: &usize| dot(aussen(*i), ziel);
    let vorn = auswahl.into_iter().max_by(|a, b| passt(a).total_cmp(&passt(b))).unwrap_or(0);
    let (tief, breit) = (laenge((vorn + 1) % 4), laenge(vorn));
    let zahl = sheds.unwrap_or(((tief / 5.).round() as usize).clamp(2, 8));
    if !(2..=8).contains(&zahl) {
        return Err("Ein Sheddach hat 2 bis 8 Sheds. Für einen einzelnen Streifen ein Pultdach wählen.".into());
    }
    let (a, u) = (ring[vorn], (ring[(vorn + 1) % 4] - ring[vorn]) * (1. / breit));
    let n = Pt::new(-u.y, u.x);
    let p = |s: f64, j: usize| a + u * s + n * (tief * j as f64 / zahl as f64);
    Ok((0..zahl)
        .map(|j| Teil {
            ring: vec![p(0., j), p(breit, j), p(breit, j + 1), p(0., j + 1)],
            // Die hohe Kante innen endet bündig am Glas, ohne Überstand.
            kanten: vec![
                if j == 0 { Kante::Pultfirst } else { Kante::Anschluss },
                Kante::Giebel,
                Kante::Traufe,
                Kante::Giebel,
            ],
            neigung,
            profil: None,
        })
        .collect())
}

/// Wohin die Glasflächen zeigen.
pub(super) fn blick(d: &Dach) -> Option<Pt> {
    Some(d.teile.first()?.umrisskante(0).2 * -1.)
}
/// Dasselbe als Richtung, wenn das Dach zum Plan ausgerichtet ist.
pub(super) fn richtung(d: &Dach) -> Option<Richtung> {
    let b = blick(d)?;
    Richtung::ALLE.into_iter().find(|r| dot(r.vektor(), b) > 0.999)
}

/// Höhe der Glasfläche unter der hohen Kante eines Streifens.
fn lichte_hoehe(d: &Dach, t: &Teil) -> f64 {
    t.firsthoehe(true) - d.dachtyp().dicke() / t.neigung.to_radians().cos()
}

pub(super) fn pruefen(d: &Dach) -> R<()> {
    for t in d.teile.iter().skip(1) {
        let h = lichte_hoehe(d, t);
        if h < HOEHE {
            return Err(format!(
                "Zwischen den Sheds bleiben nur {} für die Glasfläche, nötig sind {}. Die Neigung vergrößern oder weniger Sheds wählen.",
                meter(h.max(0.)),
                meter(HOEHE)
            ));
        }
    }
    Ok(())
}

impl Dach {
    /// Traufe zwischen zwei Sheds. Dort liegt eine Shedrinne im Dach und keine
    /// vorgehängte Rinne.
    pub(crate) fn shedrinne(&self, teil: usize) -> bool {
        self.form == Form::Shed && teil + 1 < self.teile.len()
    }
    /// Glasflächen zwischen den Shedstreifen, bei anderen Formen keine.
    pub(crate) fn glasbaender(&self) -> Vec<Glasband> {
        if self.form != Form::Shed {
            return Vec::new();
        }
        let baender = self.teile.iter().enumerate().skip(1).filter_map(|(j, t)| {
            let traufe = t.kanten.iter().position(|k| *k == Kante::Traufe)?;
            let hoch = t.kanten.iter().position(|k| *k == Kante::Anschluss)?;
            let e = t.ebene(traufe, self.traufe);
            let oben = Ebene { c: e.c - self.dachtyp().dicke() / t.neigung.to_radians().cos(), ..e };
            let (a, u, m) = t.umrisskante(hoch);
            let laenge = a.dist(t.ring[(hoch + 1) % t.ring.len()]);
            let ring = ccw(vec![a, a + u * laenge, a + u * laenge + m * TIEFE, a + m * TIEFE]);
            // Vor dem Glas liegt die Dachhaut des nächsten Streifens auf
            // Traufhöhe. Dort beginnt die Glasfläche.
            let hoehe = lichte_hoehe(self, t);
            Some(Glasband {
                id: format!("{}-g{j}", self.id),
                name: format!("{} · Shedverglasung {j}", self.name),
                kopf: Kopf { lage: Lage::Massiv, ring, unten: self.traufe, oben },
                laenge,
                hoehe,
                flaeche: laenge * hoehe,
                start: a,
                entlang: u,
                blick: m * -1.,
            })
        });
        baender.collect()
    }
}
