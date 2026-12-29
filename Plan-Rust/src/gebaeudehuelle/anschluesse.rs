//! ENE-03 · Anschlüsse der beheizten Hülle mit ihrer Länge.
//!
//! Die Linien liefert der Geometriekern der Bibliothek. Hier bekommen sie eine
//! Bedeutung, und jede Länge zählt genau einmal: Unter einer bodentiefen
//! Öffnung gilt nur die Schwelle, nicht zusätzlich der Deckenrand darunter.
//! An einer auskragenden Platte gilt nur die Balkonplatte. Anschlüsse, an
//! denen kein beheizter Raum liegt, fehlen. Der First zählt nur, wenn das Dach
//! selbst die gedämmte Hülle ist.
//!
//! Fenster und laufende Energieanzeige verwenden dieselbe Funktion [`erkennen`].
use crate::analyse::raumhuelle::Lage;
use crate::kern::Pt;
use crate::library::components::{deck, wall};
use crate::library::joints::{Body, Kind, Line, Xyz};
use crate::rechnung::pruefsumme;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

/// Größter Querabstand zweier Linien, die auf derselben Kante liegen.
const QUER: f64 = 0.05;
/// Von der Wandachse bis zur Außenseite, wo eine Balkonplatte anschließt.
const WANDTIEFE: f64 = 0.75;
/// Kürzere Reste sind Rechenreste.
const KURZ: f64 = 1e-3;
/// Bis zu dieser Neigung in Grad gilt ein Dach als flach.
const FLACH_BIS: f64 = 5.;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Anschlussart {
    Sockel,
    /// Kellerwand, über der auf beiden Seiten Räume liegen.
    Kellerwand,
    DeckenrandUnbeheizt,
    Deckenrand,
    Balkonplatte,
    Auskragung,
    Dachanschluss,
    Dachrand,
    Traufe,
    Ortgang,
    Pultfirst,
    First,
    Aussenecke,
    Innenecke,
    Innenwand,
    Aufbauwechsel,
    Fenstersturz,
    Fensterbank,
    Fensterlaibung,
    Fensterschwelle,
    Tuersturz,
    Tuerlaibung,
    Tuerschwelle,
    Balkonschwelle,
}
impl Anschlussart {
    pub fn titel(self) -> &'static str {
        match self {
            Self::Sockel => "Sockel",
            Self::Kellerwand => "Kellerwand unter beheizten Räumen",
            Self::DeckenrandUnbeheizt => "Deckenrand zum unbeheizten Raum",
            Self::Deckenrand => "Deckenrand",
            Self::Balkonplatte => "Balkonplatte",
            Self::Auskragung => "Auskragung",
            Self::Dachanschluss => "Dach an aufgehender Wand",
            Self::Dachrand => "Dachrand",
            Self::Traufe => "Traufe",
            Self::Ortgang => "Ortgang",
            Self::Pultfirst => "First am Pultdach",
            Self::First => "First",
            Self::Aussenecke => "Außenecke",
            Self::Innenecke => "Innenecke",
            Self::Innenwand => "Einbindende Innenwand",
            Self::Aufbauwechsel => "Wechsel des Wandaufbaus",
            Self::Fenstersturz => "Fenstersturz",
            Self::Fensterbank => "Fensterbank",
            Self::Fensterlaibung => "Fensterlaibung",
            Self::Fensterschwelle => "Schwelle am bodentiefen Fenster",
            Self::Tuersturz => "Türsturz",
            Self::Tuerlaibung => "Türlaibung",
            Self::Tuerschwelle => "Türschwelle",
            Self::Balkonschwelle => "Schwelle über der Balkonplatte",
        }
    }
    /// Sturz, Bank und Laibung hängen nur an der Öffnung. Ihr Kennwert ist von
    /// den Maßen der Wand- und Deckenflächen unabhängig.
    pub fn nur_oeffnung(self) -> bool {
        use Anschlussart::*;
        matches!(self, Fenstersturz | Fensterbank | Fensterlaibung | Tuersturz | Tuerlaibung)
    }
}

/// Ein Stück eines Anschlusses. Längen in Metern.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Anschluss {
    pub art: Anschlussart,
    /// Schlüssel des Anschlusstyps.
    pub typ: String,
    /// Beteiligte Aufbauten in Worten.
    pub aufbau: String,
    pub ix: usize,
    /// Beheizte Räume daran, als Position in der Raumhülle.
    pub raeume: Vec<usize>,
    pub bauteile: Vec<String>,
    pub a: Xyz,
    pub b: Xyz,
    pub laenge: f64,
    /// Winkel im Raum in Grad, nur an Ecken.
    pub winkel: Option<f64>,
}
impl Anschluss {
    /// Geschoss und Nummer des Bauteils. Die Öffnung geht der Wand vor.
    pub fn bauteil(&self) -> Option<(usize, u32)> {
        let suche = |arten: &[&str]| {
            self.bauteile.iter().find_map(|k| {
                let (art, n) = k.split_once('-')?;
                arten.contains(&art).then(|| n.parse().ok()).flatten()
            })
        };
        suche(&["F", "T"]).or_else(|| suche(&["W"])).map(|n| (self.ix, n))
    }
    pub fn mitte(&self) -> Pt {
        (ort(self.a) + ort(self.b)) * 0.5
    }
}

/// Alle Anschlüsse mit gleicher Art und gleichen Aufbauten.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Typ {
    pub kennung: String,
    pub art: Anschlussart,
    pub aufbau: String,
    pub winkel: Option<f64>,
    pub laenge: f64,
    /// Positionen in der Liste der Anschlüsse.
    pub stellen: Vec<usize>,
}
impl Typ {
    pub fn titel(&self) -> String {
        let winkel = self.winkel.map_or_else(String::new, |w| format!(" {w:.0}°"));
        format!("{}{winkel} · {}", self.art.titel(), self.aufbau)
    }
}
/// Fasst zu Typen zusammen. Innerhalb einer Art steht der längste zuerst.
pub(crate) fn typen(liste: &[Anschluss]) -> Vec<Typ> {
    let mut je: BTreeMap<&str, Typ> = BTreeMap::new();
    for (i, a) in liste.iter().enumerate() {
        let t = je.entry(&a.typ).or_insert_with(|| Typ {
            kennung: a.typ.clone(),
            art: a.art,
            aufbau: a.aufbau.clone(),
            winkel: a.winkel,
            laenge: 0.,
            stellen: vec![],
        });
        t.laenge += a.laenge;
        t.stellen.push(i);
    }
    let mut out: Vec<Typ> = je.into_values().collect();
    out.sort_by(|a, b| a.art.cmp(&b.art).then(b.laenge.total_cmp(&a.laenge)).then(a.kennung.cmp(&b.kennung)));
    out
}

fn ort(p: Xyz) -> Pt {
    Pt::new(p[0], p[1])
}
fn mal(a: Pt, b: Pt) -> f64 {
    a.x * b.x + a.y * b.y
}
fn abstand(a: Xyz, b: Xyz) -> f64 {
    ort(a).dist(ort(b)).hypot(a[2] - b[2])
}
type Stueck = (Xyz, Xyz);

/// Teil der Strecke a–b, vor dem p–q liegt, in Metern ab a.
fn deckung((a, b): Stueck, (p, q): (Pt, Pt), quer: f64) -> Option<(f64, f64)> {
    let (a, b) = (ort(a), ort(b));
    let laenge = a.dist(b);
    if laenge < KURZ {
        return None;
    }
    let u = (b - a) * (1. / laenge);
    let lot = |r: Pt| (r.x - a.x) * u.y - (r.y - a.y) * u.x;
    if lot(p).abs() > quer || (lot(p) - lot(q)).abs() > QUER {
        return None;
    }
    let (s, t) = (mal(p - a, u), mal(q - a, u));
    let (s, t) = (s.min(t).max(0.), s.max(t).min(laenge));
    (t - s > KURZ).then_some((s, t))
}
/// Teilt eine Strecke an den Schnitten in Stücke darin und außerhalb.
fn schneiden((a, b): Stueck, schnitte: &[(f64, f64)]) -> (Vec<Stueck>, Vec<Stueck>) {
    if schnitte.is_empty() {
        return (vec![], vec![(a, b)]);
    }
    let laenge = ort(a).dist(ort(b));
    let mut grenzen = vec![0., laenge];
    grenzen.extend(schnitte.iter().flat_map(|s| [s.0, s.1]));
    grenzen.sort_by(f64::total_cmp);
    let punkt = |t: f64| std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t / laenge);
    let (mut innen, mut aussen) = (vec![], vec![]);
    for w in grenzen.windows(2).filter(|w| w[1] - w[0] > KURZ) {
        let mitte = (w[0] + w[1]) * 0.5;
        let drin = schnitte.iter().any(|s| s.0 < mitte && mitte < s.1);
        let ziel = if drin { &mut innen } else { &mut aussen };
        ziel.push((punkt(w[0]), punkt(w[1])));
    }
    (innen, aussen)
}

/// Alle Anschlüsse der beheizten Räume. `keys` und `warm` stehen in der
/// Reihenfolge der Räume in der Raumhülle.
pub(crate) fn erkennen(lage: &Lage, keys: &[&str], warm: &[bool]) -> Vec<Anschluss> {
    let ist_warm = |i: usize| warm.get(i).copied().unwrap_or(false);
    let linien: Vec<&Line> = lage.linien.iter().filter(|l| l.zones.iter().any(|z| ist_warm(*z))).collect();
    let schwellen: Vec<&Line> = linien.iter().copied().filter(|l| schwelle(lage, l)).collect();
    let mut out = Vec::new();
    for l in &linien {
        let oben = l.a[2] - lage.raeume[l.zones[0]].unten > KURZ;
        let rand = matches!(l.kind, Kind::Slab | Kind::Balcony) || (l.kind == Kind::Exposed && l.zones.len() > 1);
        let mut stuecke = vec![(l.a, l.b)];
        if rand && oben {
            let schnitte: Vec<_> = (schwellen.iter())
                .filter(|s| s.floor == l.floor + 1)
                .filter_map(|s| deckung((l.a, l.b), (ort(s.a), ort(s.b)), QUER))
                .collect();
            stuecke = schneiden((l.a, l.b), &schnitte).1;
        }
        let art = einordnen(lage, l, &ist_warm);
        let ebene = if oben { l.floor + 1 } else { l.floor };
        let mit_platte = rand || matches!(l.kind, Kind::Ground | Kind::Step) || schwelle(lage, l);
        for s in stuecke {
            let mut rest = vec![s];
            for k in lage.kragplatten.iter().filter(|k| mit_platte && k.ebene == ebene) {
                if !l.parts.contains(&wall(k.wand, true)) {
                    continue;
                }
                let platte = if schwelle(lage, l) { Anschlussart::Balkonschwelle } else { Anschlussart::Balkonplatte };
                let mut offen = Vec::new();
                for r in rest {
                    let schnitt: Vec<_> = deckung(r, (k.a, k.b), WANDTIEFE).into_iter().collect();
                    let (innen, aussen) = schneiden(r, &schnitt);
                    let dazu = Some(("P", &k.bauart.name, &k.bauart.marke));
                    out.extend(innen.into_iter().map(|t| bilden(lage, l, platte, t, &ist_warm, dazu)));
                    offen.extend(aussen);
                }
                rest = offen;
            }
            out.extend(rest.into_iter().map(|t| bilden(lage, l, art, t, &ist_warm, None)));
        }
    }
    firste(lage, keys, &ist_warm, &mut out);
    out
}

/// Untere Kante einer Öffnung, die bis zum Fußboden reicht.
fn schwelle(lage: &Lage, l: &Line) -> bool {
    matches!(l.kind, Kind::Sill | Kind::Threshold) && (l.a[2] - lage.raeume[l.zones[0]].unten).abs() < KURZ
}

fn einordnen(lage: &Lage, l: &Line, ist_warm: &dyn Fn(usize) -> bool) -> Anschlussart {
    use Anschlussart as A;
    match l.kind {
        Kind::Corner => A::Aussenecke,
        Kind::Reentrant => A::Innenecke,
        Kind::Partition => A::Innenwand,
        Kind::Seam => A::Aufbauwechsel,
        Kind::Slab if l.zones.iter().all(|z| ist_warm(*z)) => A::Deckenrand,
        Kind::Slab => A::DeckenrandUnbeheizt,
        Kind::Balcony => A::Balkonplatte,
        Kind::Ground => A::Sockel,
        Kind::Step => A::Dachanschluss,
        // Steht auch der äußere Raum darüber auf dem Boden, kragt nichts aus.
        Kind::Exposed => match l.zones.get(2).or(l.zones.get(1)) {
            Some(i) if lage.raeume[*i].ix <= lage.erdgeschoss => A::Kellerwand,
            _ => A::Auskragung,
        },
        Kind::Roof => dachlinie(lage, l),
        Kind::Head => A::Fenstersturz,
        Kind::Jamb => A::Fensterlaibung,
        Kind::Sill if schwelle(lage, l) => A::Fensterschwelle,
        Kind::Sill => A::Fensterbank,
        Kind::DoorHead => A::Tuersturz,
        Kind::DoorJamb => A::Tuerlaibung,
        Kind::Threshold => A::Tuerschwelle,
    }
}

fn enthaelt(ring: &[[f64; 2]], p: Pt) -> bool {
    let ring: Vec<Pt> = ring.iter().map(|q| Pt::new(q[0], q[1])).collect();
    crate::platte::decke::werkzeug::innen(&ring, p)
}
/// Traufe, Ortgang oder First am Pultdach. Unter einem flachen Dach oder ohne
/// Dachkörper bleibt es beim Dachrand.
fn dachlinie(lage: &Lage, l: &Line) -> Anschlussart {
    let Some(n) = l.parts.first().and_then(|w| lage.normalen.get(&(l.zones[0], w.clone()))) else {
        return Anschlussart::Dachrand;
    };
    let innen = (ort(l.a) + ort(l.b)) * 0.5 - *n * QUER;
    let hier = |d: &&Body| d.floor == Some(l.floor) && enthaelt(&d.ring, innen);
    let Some(d) = lage.huelldach.iter().chain(&lage.daecher).find(hier).filter(|d| d.pitch > FLACH_BIS) else {
        return Anschlussart::Dachrand;
    };
    let fall = Pt::new(d.normal[0], d.normal[1]);
    let hinaus = mal(*n, fall) * (mal(innen, fall) - d.ridge).signum();
    if hinaus > 0.5 {
        Anschlussart::Traufe
    } else if hinaus < -0.5 {
        Anschlussart::Pultfirst
    } else {
        Anschlussart::Ortgang
    }
}

/// Firstlinie über den beheizten Räumen unter einem gedämmten Dach.
fn firste(lage: &Lage, keys: &[&str], ist_warm: &dyn Fn(usize) -> bool, out: &mut Vec<Anschluss>) {
    let Some(d) = lage.huelldach.as_ref().filter(|d| d.pitch > FLACH_BIS) else { return };
    let (quer, laengs) = (Pt::new(d.normal[0], d.normal[1]), Pt::new(-d.normal[1], d.normal[0]));
    let oben: Vec<usize> =
        (0..lage.raeume.len()).filter(|i| ist_warm(*i) && Some(lage.raeume[*i].ix) == d.floor).collect();
    let seite = |s: f64| {
        oben.iter().flat_map(|i| &lage.raeume[*i].achsen).any(|p| (mal(*p, quer) - d.ridge) * s > QUER)
    };
    // Liegt alles auf einer Seite, ist der First ein Rand und zählt dort.
    if !seite(1.) || !seite(-1.) {
        return;
    }
    let weg = d.ring.iter().map(|q| mal(Pt::new(q[0], q[1]), laengs));
    let (von, bis) = weg.fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), t| (a.min(t), b.max(t)));
    let punkt = |t: f64| {
        let p = quer * d.ridge + laengs * t;
        [p.x, p.y, d.level([p.x, p.y])]
    };
    let (a, b) = (punkt(von), punkt(bis));
    // Teilt eine Wand genau unter dem First, liegt er an zwei Räumen. Jedes
    // Stück zählt nur beim ersten.
    let mut belegt: Vec<(f64, f64)> = Vec::new();
    for i in oben {
        let schluessel = keys.get(i).map_or_else(String::new, |k| deck(k, None, true));
        for (s, t) in crate::platte::strecken(&lage.raeume[i].achsen, ort(a), ort(b)) {
            let stueck = (punkt(von + s), punkt(von + t));
            let vergeben: Vec<_> =
                (belegt.iter()).map(|v| ((v.0 - s).max(0.), (v.1 - s).min(t - s))).filter(|v| v.1 - v.0 > KURZ).collect();
            let l = Line {
                kind: Kind::Roof,
                floor: lage.raeume[i].ix,
                zones: vec![i],
                parts: vec![schluessel.clone()],
                a,
                b,
                metres: t - s,
                angle: None,
            };
            for frei in schneiden(stueck, &vergeben).1 {
                out.push(bilden(lage, &l, Anschlussart::First, frei, ist_warm, None));
            }
            belegt.push((s, t));
        }
    }
}

fn bilden(
    lage: &Lage,
    l: &Line,
    art: Anschlussart,
    (a, b): Stueck,
    ist_warm: &dyn Fn(usize) -> bool,
    dazu: Option<(&str, &String, &String)>,
) -> Anschluss {
    let mut marken: BTreeSet<(String, String)> = BTreeSet::new();
    let mut namen: BTreeSet<(usize, String)> = BTreeSet::new();
    let mut merken = |sorte: &str, name: &str, marke: &str| {
        marken.insert((sorte.into(), marke.into()));
        let (rang, wort) = match sorte {
            "W" => (0, "Außenwand"),
            "I" => (1, "Innenwand"),
            "F" => (2, "Fenster"),
            "T" => (3, "Tür"),
            "D" => (4, "Decke"),
            "R" => (5, "Dach"),
            "B" => (6, "Boden"),
            _ => (7, "Balkonplatte"),
        };
        namen.insert((rang, format!("{wort} {name}")));
    };
    for k in &l.parts {
        let b = lage.bauart(k);
        merken(k.split_once('-').map_or(k.as_str(), |s| s.0), &b.name, &b.marke);
    }
    if let Some((sorte, name, marke)) = dazu {
        merken(sorte, name, marke);
    }
    let mut lagen: Vec<bool> = l.zones.iter().map(|z| ist_warm(*z)).collect();
    // An einer Ecke oder Öffnung sagt die Reihenfolge der Räume nichts.
    if !matches!(l.kind, Kind::Slab | Kind::Balcony | Kind::Exposed | Kind::Step) {
        lagen.sort_unstable();
        lagen.dedup();
    }
    let winkel = l.angle.map(f64::round);
    Anschluss {
        art,
        typ: format!("a{}", &pruefsumme(&(art, &marken, &lagen, winkel.map(|w| w as i64)))[..12]),
        aufbau: namen.into_iter().map(|n| n.1).collect::<Vec<_>>().join(", "),
        ix: l.floor,
        raeume: l.zones.iter().copied().filter(|z| ist_warm(*z)).collect(),
        bauteile: l.parts.clone(),
        a,
        b,
        laenge: abstand(a, b),
        winkel,
    }
}
