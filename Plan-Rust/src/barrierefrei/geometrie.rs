//! Reine Flächengeometrie: Bewegungsfläche und Hindernisse, ihre
//! Schnittfläche, deren Ort und der kleinste Abstand.
//!
//! Bögen werden als einbeschriebene Vielecke gerechnet. Die Schnittfläche ist
//! daher nie zu groß. Um wie viel sie höchstens zu klein ist, steht als
//! `bogenfehler` im Ergebnis.
use super::Form;
use crate::ausbau::geometrie::{aus_kontur, dreiecke, inhalt, raender, schneiden, Flaeche};
use crate::kern::Pt;
use serde::Serialize;
use std::collections::BTreeMap;
use std::f64::consts::{FRAC_PI_2, PI, TAU};

/// Ab dieser Fläche in m² gilt eine Überschneidung, darunter ist es Rechenrauschen.
pub(crate) const FLAECHE_MIN: f64 = 1e-6;
/// Bis zu diesem Abstand in m gilt eine Berührung.
pub(crate) const BERUEHRT: f64 = 1e-4;
/// Hindernisse bis zu diesem Abstand in m gehen in die Rechnung ein.
const REICHWEITE: f64 = 0.1;
/// Zulässiger Pfeilhöhenfehler eines Bogens in m.
const PFEIL: f64 = 2e-5;

pub(super) fn dot(a: Pt, b: Pt) -> f64 {
    a.x * b.x + a.y * b.y
}
/// Um 90° von x nach y gedreht.
pub(super) fn normale(a: Pt) -> Pt {
    Pt::new(-a.y, a.x)
}
pub(super) fn einheit(a: Pt) -> Option<Pt> {
    let l = a.x.hypot(a.y);
    (l > 1e-9).then(|| a * (1. / l))
}

/// Bewegungsfläche in Projektkoordinaten. `winkel` in Grad von der x-Achse
/// zur Breitenrichtung.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Koerper {
    pub mitte: Pt,
    pub winkel: f64,
    pub form: Form,
}
impl Koerper {
    pub fn kontur(&self) -> Vec<Pt> {
        match self.form {
            Form::Rechteck { breite, tiefe } => {
                let w = self.winkel.to_radians();
                let u = Pt::new(w.cos(), w.sin());
                let v = normale(u);
                [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)]
                    .iter()
                    .map(|&(a, b)| self.mitte + u * (a * breite) + v * (b * tiefe))
                    .collect()
            }
            Form::Kreis { durchmesser } => {
                let r = durchmesser / 2.;
                let n = teilung(r);
                (0..n)
                    .map(|k| {
                        let w = TAU * k as f64 / n as f64;
                        self.mitte + Pt::new(w.cos(), w.sin()) * r
                    })
                    .collect()
            }
        }
    }
    /// Liegt der Punkt in der Fläche? Für den Zeiger.
    pub fn enthaelt(&self, p: Pt) -> bool {
        let d = p - self.mitte;
        match self.form {
            Form::Rechteck { breite, tiefe } => {
                let w = self.winkel.to_radians();
                let u = Pt::new(w.cos(), w.sin());
                dot(d, u).abs() <= breite / 2. && dot(d, normale(u)).abs() <= tiefe / 2.
            }
            Form::Kreis { durchmesser } => d.x.hypot(d.y) <= durchmesser / 2.,
        }
    }
    fn rahmen(&self) -> Option<(Pt, Pt)> {
        match self.form {
            Form::Rechteck { .. } => rechteck(&self.kontur()),
            Form::Kreis { durchmesser } => Some(quadrat(self.mitte, durchmesser / 2.)),
        }
    }
    fn fehlbetrag(&self) -> f64 {
        match self.form {
            Form::Rechteck { .. } => 0.,
            Form::Kreis { durchmesser } => kreisfehler(durchmesser / 2.),
        }
    }
}

/// Teile eines Vollkreises, durch vier teilbar. So liegt ein Viertelkreis auf
/// ganzen Schritten.
fn teilung(r: f64) -> usize {
    let n = PI / (2. * PFEIL / r.max(1e-3)).sqrt();
    (n / 4.).ceil().clamp(16., 512.) as usize * 4
}
/// Vollkreis minus einbeschriebenes Vieleck in m².
fn kreisfehler(r: f64) -> f64 {
    let n = teilung(r) as f64;
    (PI - n / 2. * (TAU / n).sin()) * r * r
}

/// Teil eines Hindernisses.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) enum Teil {
    Polygon(Vec<Pt>),
    /// Überstrichener Viertelkreis eines Flügels: Bandpunkt, freies Ende
    /// geschlossen und freies Ende bei 90° Öffnung.
    Sektor {
        band: Pt,
        zu: Pt,
        auf: Pt,
    },
}
impl Teil {
    pub fn kontur(&self) -> Vec<Pt> {
        match self {
            Self::Polygon(p) => p.clone(),
            Self::Sektor { band, zu, auf } => {
                let (a, b) = (*zu - *band, *auf - *band);
                let n = teilung(band.dist(*zu)) / 4;
                let mut out = vec![*band];
                out.extend((0..=n).map(|k| {
                    let w = FRAC_PI_2 * k as f64 / n as f64;
                    *band + a * w.cos() + b * w.sin()
                }));
                out
            }
        }
    }
    fn fehlbetrag(&self) -> f64 {
        match self {
            Self::Polygon(_) => 0.,
            Self::Sektor { band, zu, .. } => kreisfehler(band.dist(*zu)) / 4.,
        }
    }
    /// Umgebendes Rechteck. Der Viertelkreis liegt im Quadrat um den Bandpunkt.
    fn rahmen(&self) -> Option<(Pt, Pt)> {
        match self {
            Self::Polygon(p) => rechteck(p),
            Self::Sektor { band, zu, .. } => Some(quadrat(*band, band.dist(*zu))),
        }
    }
    /// Liegt das Teil höchstens [`REICHWEITE`] von der Bewegungsfläche weg?
    pub fn nahe(&self, koerper: &Koerper) -> bool {
        let (Some((a, b)), Some((c, d))) = (self.rahmen(), koerper.rahmen()) else {
            return false;
        };
        a.x <= d.x + REICHWEITE
            && c.x <= b.x + REICHWEITE
            && a.y <= d.y + REICHWEITE
            && c.y <= b.y + REICHWEITE
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Art {
    Wand,
    Tuer,
    Moebel,
    Sanitaer,
    Stuetze,
}
impl Art {
    pub const ALLE: [Self; 5] = [
        Self::Wand,
        Self::Tuer,
        Self::Moebel,
        Self::Sanitaer,
        Self::Stuetze,
    ];
    /// Name im Rechenstand, zugleich Name des Teilergebnisses.
    pub fn schluessel(self) -> &'static str {
        match self {
            Self::Wand => "wand",
            Self::Tuer => "tuer",
            Self::Moebel => "moebel",
            Self::Sanitaer => "sanitaer",
            Self::Stuetze => "stuetze",
        }
    }
    pub fn aus_schluessel(t: &str) -> Option<Self> {
        Self::ALLE.into_iter().find(|a| a.schluessel() == t)
    }
    pub fn titel(self) -> &'static str {
        match self {
            Self::Wand => "Wand",
            Self::Tuer => "Türflügel",
            Self::Moebel => "Möbel",
            Self::Sanitaer => "Sanitärobjekt",
            Self::Stuetze => "Stütze",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Hindernis {
    pub art: Art,
    pub id: String,
    pub teile: Vec<Teil>,
}
/// Alles, was so nah liegt, dass es überschneiden oder berühren kann.
pub(crate) fn in_der_naehe<'a>(
    koerper: &Koerper,
    alle: impl IntoIterator<Item = &'a Hindernis>,
) -> Vec<Hindernis> {
    alle.into_iter()
        .filter_map(|h| {
            let teile: Vec<Teil> = h
                .teile
                .iter()
                .filter(|t| t.nahe(koerper))
                .cloned()
                .collect();
            (!teile.is_empty()).then(|| Hindernis {
                art: h.art,
                id: h.id.clone(),
                teile,
            })
        })
        .collect()
}
fn quadrat(mitte: Pt, r: f64) -> (Pt, Pt) {
    (
        Pt::new(mitte.x - r, mitte.y - r),
        Pt::new(mitte.x + r, mitte.y + r),
    )
}
/// Kleinste und größte Koordinaten.
fn rechteck(punkte: &[Pt]) -> Option<(Pt, Pt)> {
    let mut a = *punkte.first()?;
    let mut b = a;
    for p in punkte {
        a = Pt::new(a.x.min(p.x), a.y.min(p.y));
        b = Pt::new(b.x.max(p.x), b.y.max(p.y));
    }
    Some((a, b))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kontakt {
    Getrennt,
    Beruehrung,
    Ueberschneidung,
}

/// Verhältnis der Bewegungsfläche zu einem Hindernis.
#[derive(Clone, Debug)]
pub(crate) struct Treffer {
    pub art: Art,
    pub id: String,
    pub flaeche: f64,
    /// Schwerpunkt der Überschneidung, sonst die Stelle des kleinsten Abstands.
    pub ort: Pt,
    /// Kleinster Abstand in m. Null bei Überschneidung.
    pub abstand: f64,
    pub kontakt: Kontakt,
    pub gebiet: Flaeche,
}

#[derive(Clone, Debug)]
pub(crate) struct Auswertung {
    pub treffer: Vec<Treffer>,
    pub je_art: BTreeMap<Art, f64>,
    /// Vereinigte Überschneidung ohne Doppelzählung in m².
    pub gesamt: f64,
    /// Fläche der Bewegungsfläche in m².
    pub inhalt: f64,
    /// Um höchstens so viel m² ist die Schnittfläche wegen der Bögen zu klein.
    pub bogenfehler: f64,
}
impl Auswertung {
    pub fn betroffen(&self) -> usize {
        self.treffer
            .iter()
            .filter(|t| t.kontakt == Kontakt::Ueberschneidung)
            .count()
    }
}

pub(crate) fn auswerten(koerper: &Koerper, hindernisse: &[Hindernis]) -> Auswertung {
    let kontur = aus_kontur(&koerper.kontur());
    let mut bogenfehler = koerper.fehlbetrag();
    let mut treffer = Vec::new();
    let mut alle: Flaeche = Vec::new();
    let mut nach_art: BTreeMap<Art, Flaeche> = BTreeMap::new();
    for h in hindernisse {
        let teile: Flaeche = h
            .teile
            .iter()
            .flat_map(|t| aus_kontur(&t.kontur()))
            .collect();
        if teile.is_empty() {
            continue;
        }
        bogenfehler += h.teile.iter().map(Teil::fehlbetrag).sum::<f64>();
        let gebiet = schneiden(&teile, &kontur);
        let flaeche = inhalt(&gebiet);
        if flaeche > FLAECHE_MIN {
            alle.extend(gebiet.iter().cloned());
            nach_art
                .entry(h.art)
                .or_default()
                .extend(gebiet.iter().cloned());
            treffer.push(Treffer {
                art: h.art,
                id: h.id.clone(),
                flaeche,
                ort: schwerpunkt(&gebiet).unwrap_or(koerper.mitte),
                abstand: 0.,
                kontakt: Kontakt::Ueberschneidung,
                gebiet,
            });
        } else {
            let (abstand, ort) = naechster(&teile, &kontur).unwrap_or((0., koerper.mitte));
            treffer.push(Treffer {
                art: h.art,
                id: h.id.clone(),
                flaeche: 0.,
                ort,
                abstand,
                kontakt: if abstand <= BERUEHRT {
                    Kontakt::Beruehrung
                } else {
                    Kontakt::Getrennt
                },
                gebiet: Vec::new(),
            });
        }
    }
    // Ein zweiter Schnitt vereinigt, was sich mehrere Hindernisse teilen.
    let vereint = |f: &Flaeche| inhalt(&schneiden(f, &kontur));
    let je_art = Art::ALLE
        .into_iter()
        .map(|a| (a, nach_art.get(&a).map_or(0., vereint)))
        .collect();
    Auswertung {
        gesamt: vereint(&alle),
        je_art,
        treffer,
        inhalt: koerper.form.inhalt(),
        bogenfehler,
    }
}

fn schwerpunkt(f: &Flaeche) -> Option<Pt> {
    let mut summe = 0.;
    let mut p = Pt::new(0., 0.);
    for t in dreiecke(f) {
        let a = dot(normale(t[1] - t[0]), t[2] - t[0]).abs() / 2.;
        p = p + (t[0] + t[1] + t[2]) * (a / 3.);
        summe += a;
    }
    (summe > 0.).then(|| p * (1. / summe))
}

/// Kleinster Abstand zweier Ränder und die Mitte aller Stellen mit diesem
/// Abstand. Bei anliegenden Kanten ist das die Mitte der gemeinsamen Strecke.
fn naechster(a: &Flaeche, b: &Flaeche) -> Option<(f64, Pt)> {
    let (ra, rb) = (raender(a), raender(b));
    let mut paare: Vec<(f64, Pt)> = Vec::new();
    let mut klein = f64::MAX;
    for (von, nach) in [(&ra, &rb), (&rb, &ra)] {
        for (p, _) in von {
            for (s, t) in nach {
                let q = lotpunkt(*p, *s, *t);
                let d = p.dist(q);
                if d <= klein + 1e-6 {
                    klein = klein.min(d);
                    paare.push((d, (*p + q) * 0.5));
                }
            }
        }
    }
    let nah: Vec<Pt> = paare
        .iter()
        .filter(|(d, _)| *d <= klein + 1e-6)
        .map(|(_, p)| *p)
        .collect();
    // Mitte des umgebenden Rechtecks: unabhängig davon, wie oft ein Eckpunkt vorkommt.
    rechteck(&nah).map(|(a, b)| (klein, (a + b) * 0.5))
}
fn lotpunkt(p: Pt, a: Pt, b: Pt) -> Pt {
    let v = b - a;
    let l2 = dot(v, v);
    if l2 < 1e-18 {
        return a;
    }
    a + v * (dot(p - a, v) / l2).clamp(0., 1.)
}
