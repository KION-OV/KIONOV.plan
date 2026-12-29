//! Welche Maßketten ein Geschoss braucht. Reine Geometrie in Metern, ohne
//! Zeichnung. Alle Stationen liegen auf Rohbaukanten.
//!
//! - Außen auf jeder Seite: Öffnungen und Pfeiler, Wandanschlüsse und
//!   Vorsprünge, Gesamtmaß.
//! - Innen je Raum die lichten Maße mit der Wanddicke dahinter, dazu jede freie
//!   Kante.
//! - Entlang der Wand jede Öffnung, die außen nicht zu messen ist.
//! - Schräge und gebogene Wände zusätzlich entlang ihrer eigenen Achse.
//! - Stützen, Treppen und Unterzüge ab den nächsten Wandkanten.
//!
//! Jede Öffnung steht in genau einer Kette, jede Wanddicke mindestens einmal.
use super::super::mass::mm;
use super::super::oeffnung::Oeffnung;
use super::super::rohbau::{cross, dot, parallel, sammeln, Rohbau, Rohwand};
use crate::ausbau::geometrie::{aus_kontur, raender, Flaeche};
use crate::kern::Pt;
use std::collections::{BTreeMap, BTreeSet};

/// Kanten unter einem halben Millimeter Abstand gelten als eine.
const GLEICH: f64 = 0.0005;
/// Dickste Wand, die eine Innenkette noch überquert.
const WAND: f64 = 1.2;

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Station {
    /// Lage entlang der Messrichtung.
    pub bei: f64,
    /// Bauteile mit einer Kante an dieser Stelle.
    pub teile: Vec<u32>,
    /// Lage des gemessenen Punkts quer zur Messrichtung.
    pub quer: Option<f64>,
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Oeffnungsmass {
    pub id: u32,
    pub von: f64,
    pub bis: f64,
    pub hoehe: f64,
}
/// Wo eine Kette auf dem Blatt steht.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Platz {
    /// Vor dem Gebäude auf der Seite `seite` (±1 quer zur Messrichtung).
    Aussen { seite: f64, reihe: usize },
    /// Genau hier, quer zur Messrichtung in Metern.
    Fest(f64),
    /// Irgendwo zwischen diesen Lagen.
    Zwischen(f64, f64),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Zweck {
    Oeffnungen,
    Anschluesse,
    Gesamt,
    Raum,
    Wand,
    Dicke,
    Bauteil,
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Kettenplan {
    pub zweck: Zweck,
    pub name: String,
    pub schluessel: String,
    /// Messrichtung als Einheitsvektor.
    pub r: Pt,
    pub stationen: Vec<Station>,
    pub hoehen: Vec<Oeffnungsmass>,
    pub platz: Platz,
}
impl Kettenplan {
    pub fn lagen(&self) -> Vec<f64> {
        self.stationen.iter().map(|s| s.bei).collect()
    }
    /// Punkt im Modell: `s` entlang und `q` quer zur Messrichtung.
    pub fn ort(&self, s: f64, q: f64) -> Pt {
        self.r * s + links(self.r) * q
    }
}

/// Bauteil, das zwischen den Wänden steht: Stütze, Treppe, Unterzug.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Koerper {
    pub name: String,
    pub schluessel: String,
    pub id: u32,
    pub kontur: Vec<Pt>,
    /// Einzumessende Hauptrichtungen. Ein Unterzug braucht nur die quer zu ihm.
    pub richtungen: [bool; 2],
}

/// Beschriftung einer schrägen oder gebogenen Wand.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Wandhinweis {
    pub wand: u32,
    pub ort: Pt,
    pub richtung: Pt,
    pub hinweis: Hinweis,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Hinweis {
    /// Winkel zur Hauptrichtung in Grad.
    Winkel(f64),
    /// Radius, Stich und Länge des Bogens auf der Wandachse.
    Bogen { radius: f64, stich: f64, laenge: f64 },
}

pub(crate) struct Eingabe<'a> {
    pub rohbau: &'a Rohbau,
    pub oeffnungen: &'a [Oeffnung],
    /// Seite, zu der ein Türblatt aufschlägt, je Öffnung.
    pub anschlag: &'a BTreeMap<u32, Pt>,
    pub koerper: &'a [Koerper],
    /// Schlüssel und Name zum Rohbauumriss eines Raums.
    pub raum: &'a dyn Fn(&[Pt]) -> Option<(String, String)>,
    /// Meter im Modell je Millimeter auf dem Papier.
    pub je_mm: f64,
}
#[derive(Clone, Debug, Default)]
pub(crate) struct Ergebnis {
    /// Hauptrichtungen des Gebäudes.
    pub achsen: [Pt; 2],
    pub ketten: Vec<Kettenplan>,
    pub hinweise: Vec<Wandhinweis>,
    /// Lichte Umrisse im Rohbau.
    pub raeume: Vec<Vec<Pt>>,
}

pub(crate) fn links(r: Pt) -> Pt {
    Pt::new(-r.y, r.x)
}

/// Richtung mit der größten Wandlänge, auf ein Viertel gedreht. Ein schräg
/// liegendes Haus wird entlang seiner Wände gemessen.
fn hauptrichtung(rohbau: &Rohbau) -> Pt {
    let mut laengen = BTreeMap::<i64, (f64, Pt)>::new();
    for w in rohbau.waende.iter().filter(|w| w.gerade()) {
        let mut u = w.u;
        // In den Bereich über −45° bis 45° drehen.
        while !(u.x > 0. && u.y <= u.x + 1e-12 && u.y > -u.x + 1e-12) {
            u = links(u);
        }
        let grad = (u.y.atan2(u.x).to_degrees() * 50.).round() as i64;
        let e = laengen.entry(grad).or_insert((0., u));
        e.0 += w.a.dist(w.b);
    }
    let best = laengen.values().fold(None::<&(f64, Pt)>, |b, x| if b.is_none_or(|b| x.0 > b.0 + 1e-9) { Some(x) } else { b });
    best.map_or(Pt::new(1., 0.), |b| b.1)
}

/// Die beiden Messrichtungen eines Geschosses.
pub(crate) fn achsen(rohbau: &Rohbau) -> [Pt; 2] {
    let h = hauptrichtung(rohbau);
    [h, links(h)]
}

/// Ecken eines Rings ohne Zwischenpunkte auf geraden Kanten.
fn ecken(ring: &[[f64; 2]]) -> Vec<Pt> {
    let mut p: Vec<Pt> = Vec::new();
    for q in ring.iter().map(|q| Pt::new(q[0], q[1])) {
        if p.last().is_none_or(|l| l.dist(q) > 1e-6) {
            p.push(q);
        }
    }
    while p.len() > 1 && p[0].dist(p[p.len() - 1]) <= 1e-6 {
        p.pop();
    }
    let n = p.len();
    let knick = |i: usize| {
        let (a, b, c) = (p[(i + n - 1) % n], p[i], p[(i + 1) % n]);
        let (u, v) = (b - a, c - b);
        cross(u, v).abs() > 1e-5 * a.dist(b) * b.dist(c)
    };
    (0..n).filter(|&i| knick(i)).map(|i| p[i]).collect()
}
pub(crate) fn enthaelt(ring: &[Pt], p: Pt) -> bool {
    let n = ring.len();
    (0..n)
        .filter(|&i| {
            let (a, b) = (ring[i], ring[(i + 1) % n]);
            (a.y > p.y) != (b.y > p.y) && p.x < a.x + (p.y - a.y) * (b.x - a.x) / (b.y - a.y)
        })
        .count()
        % 2
        == 1
}

/// Ordnet Stationen und fasst gleiche zusammen. Es bleibt der Punkt, der am
/// weitesten auf der Seite `seite` liegt.
fn ordnen(mut s: Vec<Station>, seite: f64) -> Vec<Station> {
    s.sort_by(|a, b| a.bei.total_cmp(&b.bei));
    let mut out: Vec<Station> = Vec::new();
    for x in s {
        match out.last_mut().filter(|l| (l.bei - x.bei).abs() < GLEICH) {
            Some(l) => {
                l.teile.extend(x.teile);
                l.teile.sort_unstable();
                l.teile.dedup();
                l.quer = match (l.quer, x.quer) {
                    (Some(a), Some(b)) => Some(if a * seite >= b * seite { a } else { b }),
                    (a, b) => a.or(b),
                };
            }
            None => out.push(x),
        }
    }
    out
}
fn gleich(a: &[Station], b: &[Station]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(a, b)| (a.bei - b.bei).abs() < GLEICH)
}
fn hat(s: &[Station], bei: f64) -> bool {
    s.iter().any(|x| (x.bei - bei).abs() < GLEICH)
}

/// Kante eines Raums oder eines Wandstücks darin.
#[derive(Clone, Copy, Debug)]
struct Kante {
    a: Pt,
    b: Pt,
    raum: usize,
}
/// Lichte Strecke zwischen zwei Kanten über eine gewisse Breite.
#[derive(Clone, Debug)]
struct Strecke {
    kanten: [usize; 2],
    enden: [f64; 2],
    quer: [f64; 2],
}

struct Netz<'a> {
    e: &'a Eingabe<'a>,
    /// Rand des gesamten Rohbaus mit geschlossenen Öffnungen.
    rand: Vec<(Pt, Pt)>,
    /// Ecken am Außenrand.
    aussen: Vec<Pt>,
    raeume: Vec<Vec<Pt>>,
    kanten: Vec<Kante>,
    ketten: Vec<Kettenplan>,
    /// Öffnungen, die schon in einer Kette stehen.
    fertig: BTreeSet<u32>,
}

pub(crate) fn planen(e: &Eingabe<'_>) -> Ergebnis {
    let achsen = achsen(e.rohbau);
    let mut huelle = sammeln(e.rohbau.waende.iter().map(|w| &w.voll));
    let fugen = fugen(e.rohbau, &raender(&huelle));
    if !fugen.is_empty() {
        huelle = sammeln(fugen.iter().chain([&huelle]));
    }
    let raeume: Vec<Vec<Pt>> =
        huelle.iter().flat_map(|s| s.iter().skip(1)).map(|r| ecken(r)).filter(|r| r.len() > 2).collect();
    let aussenringe: Vec<Vec<Pt>> = huelle.iter().filter_map(|s| s.first()).map(|r| ecken(r)).collect();
    let mut kanten = Vec::new();
    let mut auf = |ring: &[Pt], raum: usize| {
        kanten.extend((0..ring.len()).map(|i| Kante { a: ring[i], b: ring[(i + 1) % ring.len()], raum }));
    };
    for (i, r) in raeume.iter().enumerate() {
        auf(r, i);
        // Ein Wandstück, das frei im Raum steht.
        for k in aussenringe.iter().filter(|k| k.first().is_some_and(|p| enthaelt(r, *p))) {
            auf(k, i);
        }
    }
    let mut n = Netz {
        e,
        rand: raender(&huelle),
        aussen: aussenringe.into_iter().filter(|k| !k.first().is_some_and(|p| raeume.iter().any(|r| enthaelt(r, *p)))).flatten().collect(),
        raeume,
        kanten,
        ketten: Vec::new(),
        fertig: BTreeSet::new(),
    };
    for r in achsen {
        n.aussenketten(r);
    }
    let hinweise = n.eigene_achsen(achsen);
    n.oeffnungen_innen(achsen);
    for r in achsen {
        n.raumketten(r);
    }
    n.koerper(achsen);
    n.dicken();
    Ergebnis { achsen, ketten: n.ketten, hinweise, raeume: n.raeume }
}

/// Größte Lücke zwischen einem Wandende und der Wand, vor der es steht. So
/// dick ist die Dämmung, an die ein Anbau stößt.
const LUECKE: f64 = 0.3;

/// Schließt die Lücke zwischen dem Rohbau eines Anbaus und der gedämmten Wand
/// davor. Ohne sie hätte der Anbau keinen Raum. Gezeichnet wird sie nicht.
fn fugen(rohbau: &Rohbau, rand: &[(Pt, Pt)]) -> Vec<Flaeche> {
    let mut out = Vec::new();
    for w in rohbau.waende.iter().filter(|w| w.gerade()) {
        for (i, sinn) in [(0, -1.), (1, 1.)] {
            let x = w.laengs.map(|l| l[i]);
            let ende = if sinn > 0. { x[0].max(x[1]) } else { x[0].min(x[1]) };
            let p = w.ort(ende + sinn * 0.001, (w.quer[0] + w.quer[1]) * 0.5);
            // Steht das Ende schon an oder in einer Wand, gibt es keine Fuge. Der
            // Strahl liefe sonst quer durch diese Wand bis an ihre Außenseite.
            if im_rohbau(rand, p) {
                continue;
            }
            let Some(weg) = strahl(rand, p, w.u * sinn).filter(|g| *g > 0.002 && *g < LUECKE) else { continue };
            // Nur vor einer quer laufenden Wand, nicht in einer Türnische.
            let quer = rohbau.waende.iter().any(|v| {
                let d = p + w.u * (sinn * (weg + 0.002)) - v.a;
                let (s, q) = (dot(d, v.u), dot(d, v.v));
                v.id != w.id && parallel(v.u, w.v) && s > 0. && s < v.a.dist(v.b) && q > v.quer[0] - 0.003 && q < v.quer[1] + 0.003
            });
            if quer {
                let (a, b) = (ende - sinn * 0.001, ende + sinn * (weg + 0.002));
                out.push(aus_kontur(&[w.ort(a, w.quer[0]), w.ort(b, w.quer[0]), w.ort(b, w.quer[1]), w.ort(a, w.quer[1])]));
            }
        }
    }
    out
}
/// Liegt `p` innerhalb des Rohbaus? Löcher zählen als außen.
fn im_rohbau(rand: &[(Pt, Pt)], p: Pt) -> bool {
    let trifft = |(a, b): &&(Pt, Pt)| (a.y > p.y) != (b.y > p.y) && p.x < a.x + (p.y - a.y) * (b.x - a.x) / (b.y - a.y);
    rand.iter().filter(trifft).count() % 2 == 1
}
/// Weg ab `p` in Richtung `o` bis zur nächsten Kante.
fn strahl(rand: &[(Pt, Pt)], p: Pt, o: Pt) -> Option<f64> {
    let r = links(o);
    let (s, t) = (dot(p, r), dot(p, o));
    rand.iter()
        .filter_map(|&(a, b)| {
            let (sa, sb) = (dot(a, r) - s, dot(b, r) - s);
            if (sa > 0.) == (sb > 0.) {
                return None;
            }
            let weg = dot(a, o) + (dot(b, o) - dot(a, o)) * sa / (sa - sb) - t;
            (weg > 1e-4).then_some(weg)
        })
        .min_by(f64::total_cmp)
}

/// Himmelsrichtung auf dem Blatt, oben ist Norden.
fn seitenname(o: Pt) -> &'static str {
    if o.y.abs() >= o.x.abs() {
        if o.y < 0. { "oben" } else { "unten" }
    } else if o.x < 0. {
        "links"
    } else {
        "rechts"
    }
}

impl Netz<'_> {
    /// Trifft ein Strahl ab `p` in Richtung `o` keine Wand mehr?
    fn frei(&self, p: Pt, o: Pt) -> bool {
        self.naechste(p, o).is_none()
    }
    /// Weg bis zur nächsten Wandkante ab `p` in Richtung `o`.
    fn naechste(&self, p: Pt, o: Pt) -> Option<f64> {
        strahl(&self.rand, p, o)
    }
    /// Wände mit einer Rohbaukante an diesem Punkt.
    fn teile(&self, p: Pt) -> Vec<u32> {
        let am = |w: &&Rohwand| {
            let (x, q) = (dot(p - w.a, w.u), dot(p - w.a, w.v));
            let von = w.laengs[0][0].min(w.laengs[1][0]) - 0.002;
            let bis = w.laengs[0][1].max(w.laengs[1][1]) + 0.002;
            x >= von && x <= bis && q >= w.quer[0] - 0.002 && q <= w.quer[1] + 0.002
        };
        self.e.rohbau.waende.iter().filter(|w| w.gerade()).filter(am).map(|w| w.id).collect()
    }
    fn station(&self, p: Pt, r: Pt) -> Station {
        Station { bei: dot(p, r), teile: self.teile(p), quer: Some(dot(p, links(r))) }
    }

    // ---- Außen ----

    fn aussenketten(&mut self, r: Pt) {
        let n = links(r);
        // Zuerst oben oder links, dann gegenüber.
        let erste = if matches!(seitenname(n), "oben" | "links") { 1. } else { -1. };
        let mut seiten = [self.seite(r, erste), self.seite(r, -erste)];
        // Eine Kante, die von keiner Seite zu sehen ist, kommt zur näheren.
        for p in self.aussen.clone() {
            let s = dot(p, r);
            if seiten.iter().any(|x| hat(&x.anschluesse, s) || hat(&x.oeffnungen, s)) {
                continue;
            }
            let q = dot(p, n);
            let weit = |x: &Seite| (x.rand - q * x.seite).abs();
            let i = if weit(&seiten[0]) <= weit(&seiten[1]) { 0 } else { 1 };
            let neu = self.station(p, r);
            let x = &mut seiten[i];
            x.anschluesse.push(neu);
            x.anschluesse = ordnen(std::mem::take(&mut x.anschluesse), x.seite);
        }
        let erste = seiten[0].anschluesse.clone();
        for (i, x) in seiten.into_iter().enumerate() {
            let wiederholt = i > 0 && x.hoehen.is_empty() && x.anschluesse.iter().all(|s| hat(&erste, s.bei));
            if x.gesamt.len() < 2 || wiederholt {
                continue;
            }
            let seite = x.seite;
            let ort = seitenname(n * seite);
            let mut reihe = 0;
            let mut dazu = |zweck: Zweck, was: &str, stationen: Vec<Station>, hoehen: Vec<Oeffnungsmass>| {
                self.ketten.push(Kettenplan {
                    zweck,
                    name: format!("Außen {ort}, {was}"),
                    schluessel: format!("aussen:{ort}:{}", zweck as u8),
                    r,
                    stationen,
                    hoehen,
                    platz: Platz::Aussen { seite, reihe },
                });
                reihe += 1;
            };
            if !x.hoehen.is_empty() {
                dazu(Zweck::Oeffnungen, "Öffnungen und Pfeiler", x.oeffnungen, x.hoehen);
            }
            if !gleich(&x.anschluesse, &x.gesamt) {
                dazu(Zweck::Anschluesse, "Wandanschlüsse", x.anschluesse, Vec::new());
            }
            dazu(Zweck::Gesamt, "Gesamtmaß", x.gesamt, Vec::new());
        }
    }
    fn seite(&mut self, r: Pt, seite: f64) -> Seite {
        let (e, o) = (self.e, links(r) * seite);
        let sichtbar = |p: &Pt| [-0.002, 0.002].iter().any(|d| self.frei(*p + r * *d, o));
        let ecken: Vec<Station> = self.aussen.iter().filter(|p| sichtbar(p)).map(|p| self.station(*p, r)).collect();
        let ecken = ordnen(ecken, seite);
        let rand = self.aussen.iter().map(|p| dot(*p, o)).fold(f64::NEG_INFINITY, f64::max);
        // Öffnungen in Wänden, die zu dieser Seite zeigen.
        let mut kandidaten = Vec::new();
        for x in e.oeffnungen.iter().filter(|x| !self.fertig.contains(&x.id)) {
            let Some(w) = e.rohbau.wand(x.wand).filter(|w| w.gerade() && parallel(w.u, r)) else { continue };
            let k = usize::from(dot(w.v, o) > 0.);
            let p = x.mitte() + w.v * w.quer[k];
            if self.frei(p, o) {
                let (a, b) = (dot(x.a, r), dot(x.b, r));
                kandidaten.push((dot(p, o), a.min(b), a.max(b), x, w.id));
            }
        }
        kandidaten.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.total_cmp(&b.1)));
        let mut hoehen: Vec<Oeffnungsmass> = Vec::new();
        let mut oeffnungen = ecken.clone();
        for (t, von, bis, x, wand) in kandidaten {
            let frei = !ecken.iter().any(|s| s.bei > von + GLEICH && s.bei < bis - GLEICH)
                && !hoehen.iter().any(|h| h.von < bis - GLEICH && von < h.bis - GLEICH);
            if !frei {
                continue;
            }
            for bei in [von, bis] {
                oeffnungen.push(Station { bei, teile: vec![x.id, wand], quer: Some(t * seite) });
            }
            hoehen.push(Oeffnungsmass { id: x.id, von, bis, hoehe: x.hoehe });
        }
        self.fertig.extend(hoehen.iter().map(|h| h.id));
        hoehen.sort_by(|a, b| a.von.total_cmp(&b.von));
        // Raumecken, die an einer Außenwand dieser Seite liegen.
        let mut anschluesse = ecken.clone();
        for k in &self.kanten {
            let mitte = (k.a + k.b) * 0.5;
            if !parallel((k.b - k.a) * k.a.dist(k.b).max(1e-9).recip(), r) || k.a.dist(k.b) < 0.02 {
                continue;
            }
            // Vor der Kante liegt nur noch die Außenwand.
            let Some(weg) = self.naechste(mitte, o).filter(|w| *w < WAND) else { continue };
            // Von der inneren Kante aus muss Wand folgen, kein Raum.
            let im_raum = enthaelt(&self.raeume[k.raum], mitte + o * 0.002);
            if !im_raum && self.frei(mitte + o * weg, o) {
                anschluesse.extend([self.station(k.a, r), self.station(k.b, r)]);
            }
        }
        let gesamt: Vec<Station> = match (ecken.first(), ecken.last()) {
            (Some(a), Some(b)) if b.bei - a.bei > GLEICH => vec![a.clone(), b.clone()],
            _ => Vec::new(),
        };
        let innen = |s: &Station| gesamt.len() == 2 && s.bei > gesamt[0].bei - GLEICH && s.bei < gesamt[1].bei + GLEICH;
        oeffnungen.retain(innen);
        anschluesse.retain(innen);
        Seite {
            seite,
            rand,
            oeffnungen: ordnen(oeffnungen, seite),
            anschluesse: ordnen(anschluesse, seite),
            gesamt,
            hoehen,
        }
    }

    // ---- Schräge und gebogene Wände ----

    fn eigene_achsen(&mut self, achsen: [Pt; 2]) -> Vec<Wandhinweis> {
        let e = self.e;
        let mut hinweise = Vec::new();
        let abstand = 9. * e.je_mm;
        for w in &e.rohbau.waende {
            let schraeg = !achsen.iter().any(|a| parallel(w.u, *a));
            if w.gerade() && !schraeg {
                continue;
            }
            let mitte = w.ort((w.laengs[0][0] + w.laengs[0][1]) * 0.5, 0.);
            // Bei einem Bogen liegt die Kette auf der Seite des Mittelpunkts.
            let (seite, versatz) = if w.gerade() {
                match (0..2).find(|&k| self.frei(mitte + w.v * w.quer[k], w.v * [-1., 1.][k])) {
                    Some(k) => ([-1., 1.][k], w.dicke * 0.5),
                    None => (0., 0.),
                }
            } else {
                let bauch = w.voll.iter().flatten().flatten().map(|p| dot(Pt::new(p[0], p[1]) - w.a, w.v));
                let [lo, hi] = bauch.fold([f64::INFINITY, f64::NEG_INFINITY], |[a, b], q| [a.min(q), b.max(q)]);
                (if hi + lo > 0. { -1. } else { 1. }, w.dicke * 0.5)
            };
            if w.gerade() {
                let bezug = achsen.map(|a| dot(w.u, a).abs().min(1.).acos().to_degrees());
                let grad = bezug[0].min(bezug[1]);
                hinweise.push(Wandhinweis { wand: w.id, ort: mitte, richtung: w.u, hinweis: Hinweis::Winkel(grad) });
            } else {
                let (sehne, stich) = (w.a.dist(w.b), w.stich.abs());
                let radius = (sehne * sehne * 0.25 + stich * stich) / (2. * stich);
                let halb = (sehne * 0.5 / radius).min(1.).asin();
                let halb = if stich > radius { std::f64::consts::PI - halb } else { halb };
                let bogen = Hinweis::Bogen { radius, stich, laenge: 2. * halb * radius };
                hinweise.push(Wandhinweis { wand: w.id, ort: mitte, richtung: w.u, hinweis: bogen });
            }
            // Eine schräge Innenwand misst der Raum, an dem sie liegt.
            if seite == 0. {
                continue;
            }
            let k = usize::from(seite > 0.);
            let enden = if w.gerade() { w.laengs[k] } else { [0., w.a.dist(w.b)] };
            let hier: Vec<&Oeffnung> = e.oeffnungen.iter().filter(|o| o.wand == w.id && !self.fertig.contains(&o.id)).collect();
            let q = dot(w.a, w.v) + seite * (versatz + abstand);
            let kette = entlang(w, w.u, enden.map(|x| w.ort(x, w.quer[k])), &hier, q, "Wand entlang ihrer Achse");
            self.fertig.extend(hier.iter().map(|o| o.id));
            self.ketten.push(kette);
        }
        hinweise
    }

    // ---- Öffnungen innen ----

    fn oeffnungen_innen(&mut self, achsen: [Pt; 2]) {
        /// Raumkante, an der eine Kette alle Öffnungen der Wand erreicht.
        struct Wahl {
            kante: usize,
            innen: Pt,
            tiefe: f64,
            wand: u32,
            oeffnungen: Vec<usize>,
        }
        let e = self.e;
        let mut wahl: Vec<Wahl> = Vec::new();
        let kante_an = |p: Pt, u: Pt| {
            self.kanten.iter().position(|k| {
                let l = k.a.dist(k.b);
                let d = (k.b - k.a) * l.max(1e-9).recip();
                let x = dot(p - k.a, d);
                parallel(d, u) && cross(d, p - k.a).abs() < 0.002 && x > 0. && x < l
            })
        };
        for (i, o) in e.oeffnungen.iter().enumerate().filter(|(_, o)| !self.fertig.contains(&o.id)) {
            let Some(w) = e.rohbau.wand(o.wand).filter(|w| w.gerade()) else { continue };
            for k in 0..2 {
                let (p, innen) = (o.mitte() + w.v * w.quer[k], w.v * [-1., 1.][k]);
                let Some(kante) = kante_an(p, w.u) else { continue };
                match wahl.iter_mut().find(|x| x.kante == kante && x.wand == w.id) {
                    Some(x) => x.oeffnungen.push(i),
                    None => {
                        let tiefe = self.naechste(p, innen).unwrap_or(0.);
                        wahl.push(Wahl { kante, innen, tiefe, wand: w.id, oeffnungen: vec![i] });
                    }
                }
            }
        }
        // Schräge Innenwände ohne Öffnung brauchen trotzdem ihre Länge.
        let schraeg: Vec<(u32, usize, Pt, f64)> = e
            .rohbau
            .waende
            .iter()
            .filter(|w| w.gerade() && !achsen.iter().any(|a| parallel(w.u, *a)))
            .filter(|w| !self.ketten.iter().any(|k| k.schluessel == format!("wand:{}", w.id)))
            .filter_map(|w| {
                (0..2).find_map(|k| {
                    let innen = w.v * [-1., 1.][k];
                    let p = w.ort((w.laengs[k][0] + w.laengs[k][1]) * 0.5, w.quer[k]);
                    Some((w.id, kante_an(p, w.u)?, innen, self.naechste(p, innen)?))
                })
            })
            .collect();
        let mut plaene = Vec::new();
        loop {
            let offen = |x: &Wahl| x.oeffnungen.iter().filter(|&&i| !self.fertig.contains(&e.oeffnungen[i].id)).count();
            // Türblätter, die in die Kette schlagen würden, zählen dagegen.
            let stoert = |x: &Wahl| {
                let auf = |i: &&usize| e.anschlag.get(&e.oeffnungen[**i].id).is_some_and(|v| dot(*v, x.innen) > 0.);
                x.oeffnungen.iter().filter(auf).count()
            };
            let eng = |x: &Wahl| x.tiefe < 14. * e.je_mm;
            let best = wahl.iter().filter(|x| offen(x) > 0).max_by(|a, b| {
                let rang = |x: &Wahl| (offen(x), !eng(x), std::cmp::Reverse(stoert(x)));
                rang(a).cmp(&rang(b)).then(a.tiefe.total_cmp(&b.tiefe)).then(b.kante.cmp(&a.kante))
            });
            let Some(x) = best else { break };
            let hier: Vec<&Oeffnung> =
                x.oeffnungen.iter().map(|&i| &e.oeffnungen[i]).filter(|o| !self.fertig.contains(&o.id)).collect();
            let ids: Vec<u32> = hier.iter().map(|o| o.id).collect();
            plaene.push((x.wand, x.kante, x.innen, x.tiefe, ids.clone()));
            self.fertig.extend(ids);
        }
        for (w, k, i, t) in schraeg {
            if !plaene.iter().any(|p| p.0 == w) {
                plaene.push((w, k, i, t, Vec::new()));
            }
        }
        for (wand, kante, innen, tiefe, ids) in plaene {
            let (Some(w), k) = (e.rohbau.wand(wand), self.kanten[kante]) else { continue };
            let hier: Vec<&Oeffnung> = e.oeffnungen.iter().filter(|o| ids.contains(&o.id)).collect();
            let weit = (7. * e.je_mm).min(tiefe * 0.5);
            let q = dot(k.a, w.v) + dot(innen, w.v) * weit;
            let name = match (e.raum)(&self.raeume[k.raum]) {
                Some((_, name)) => format!("Wand in {name}"),
                None => "Wand innen".to_owned(),
            };
            let mut kette = entlang(w, w.u, [k.a, k.b], &hier, q, &name);
            if let Some(o) = ids.first() {
                kette.schluessel = format!("wand:{wand}:{o}");
            }
            for p in [k.a, k.b] {
                let bei = dot(p, w.u);
                if let Some(s) = kette.stationen.iter_mut().find(|s| (s.bei - bei).abs() < GLEICH) {
                    s.teile.extend(self.teile(p));
                    s.teile.sort_unstable();
                    s.teile.dedup();
                }
            }
            self.ketten.push(kette);
        }
        // Wände ohne geschlossenen Raum daneben: Kette ab den Wandenden.
        let rest: BTreeSet<u32> = e.oeffnungen.iter().filter(|o| !self.fertig.contains(&o.id)).map(|o| o.wand).collect();
        for id in rest {
            let Some(w) = e.rohbau.wand(id) else { continue };
            let hier: Vec<&Oeffnung> = e.oeffnungen.iter().filter(|o| o.wand == id && !self.fertig.contains(&o.id)).collect();
            let q = dot(w.a, w.v) + w.dicke * 0.5 + 9. * e.je_mm;
            let enden = w.laengs[1].map(|x| w.ort(x, w.quer[1]));
            let kette = entlang(w, w.u, enden, &hier, q, "Wand ab ihren Enden");
            self.fertig.extend(hier.iter().map(|o| o.id));
            self.ketten.push(kette);
        }
    }

    // ---- Räume ----

    fn raumketten(&mut self, r: Pt) {
        let n = links(r);
        for raum in 0..self.raeume.len() {
            let mut offen: BTreeSet<usize> = (0..self.kanten.len())
                .filter(|&i| {
                    let k = self.kanten[i];
                    let l = k.a.dist(k.b);
                    let recht = dot(k.b - k.a, r).abs() < 1e-4;
                    k.raum == raum && if recht { l > 0.02 } else { l > 0.3 && dot(k.b - k.a, n).abs() > 1e-4 }
                })
                .collect();
            let mut strecken = self.strecken(raum, r);
            strecken.sort_by(|a, b| {
                let l = |s: &Strecke| s.enden[1] - s.enden[0];
                l(b).total_cmp(&l(a)).then((b.quer[1] - b.quer[0]).total_cmp(&(a.quer[1] - a.quer[0])))
            });
            let name = (self.e.raum)(&self.raeume[raum]);
            let (key, name) = name.unwrap_or_else(|| (format!("{raum}"), format!("Raum {}", raum + 1)));
            let mut nr = 0;
            for s in strecken {
                if !s.kanten.iter().any(|k| offen.contains(k)) || s.kanten.iter().any(|&k| self.klein(k, r)) {
                    continue;
                }
                for k in s.kanten {
                    offen.remove(&k);
                }
                let q = (s.quer[0] + s.quer[1]) * 0.5;
                let mut stationen = Vec::new();
                for (i, &k) in s.kanten.iter().enumerate() {
                    let k = self.kanten[k];
                    if dot(k.b - k.a, r).abs() < 1e-4 {
                        let mut st = self.station(r * s.enden[i] + n * q, r);
                        st.quer = None;
                        stationen.push(st);
                        stationen.extend(self.dahinter(r, s.enden[i], q, [-1., 1.][i]));
                    } else {
                        // Schräge Kante: beide Eckpunkte.
                        stationen.extend([self.station(k.a, r), self.station(k.b, r)]);
                    }
                }
                let stationen = ordnen(stationen, 1.);
                if stationen.len() < 2 {
                    continue;
                }
                nr += 1;
                self.ketten.push(Kettenplan {
                    zweck: Zweck::Raum,
                    name: name.clone(),
                    schluessel: format!("raum:{key}:{}:{nr}", if r.x.abs() > r.y.abs() { "x" } else { "y" }),
                    r,
                    stationen,
                    hoehen: Vec::new(),
                    platz: Platz::Zwischen(s.quer[0], s.quer[1]),
                });
            }
        }
    }
    /// Kurze schräge Kante, meist ein Stück eines Bogens.
    fn klein(&self, k: usize, r: Pt) -> bool {
        let k = self.kanten[k];
        dot(k.b - k.a, r).abs() >= 1e-4 && k.a.dist(k.b) <= 0.3
    }
    /// Alle lichten Strecken eines Raums in Richtung `r`, je über die größte
    /// Breite, auf der dieselben beiden Kanten gegenüberliegen.
    fn strecken(&self, raum: usize, r: Pt) -> Vec<Strecke> {
        let n = links(r);
        let hier: Vec<usize> = (0..self.kanten.len()).filter(|&i| self.kanten[i].raum == raum).collect();
        let mut lagen: Vec<f64> = hier.iter().map(|&i| dot(self.kanten[i].a, n)).collect();
        lagen.sort_by(f64::total_cmp);
        lagen.dedup_by(|a, b| (*a - *b).abs() < 1e-3);
        let mut out: Vec<Strecke> = Vec::new();
        for b in lagen.windows(2) {
            let q = (b[0] + b[1]) * 0.5;
            let mut treffer: Vec<(f64, usize)> = hier
                .iter()
                .filter_map(|&i| {
                    let k = self.kanten[i];
                    let (qa, qb) = (dot(k.a, n) - q, dot(k.b, n) - q);
                    if (qa > 0.) == (qb > 0.) {
                        return None;
                    }
                    let (sa, sb) = (dot(k.a, r), dot(k.b, r));
                    Some((sa + (sb - sa) * qa / (qa - qb), i))
                })
                .collect();
            treffer.sort_by(|a, b| a.0.total_cmp(&b.0));
            for p in treffer.chunks_exact(2) {
                let (kanten, enden) = ([p[0].1, p[1].1], [p[0].0, p[1].0]);
                if enden[1] - enden[0] < 0.02 {
                    continue;
                }
                match out.iter_mut().find(|s| s.kanten == kanten && (s.quer[1] - b[0]).abs() < 1e-3) {
                    Some(s) => s.quer[1] = b[1],
                    None => out.push(Strecke { kanten, enden, quer: [b[0], b[1]] }),
                }
            }
        }
        out
    }
    /// Andere Seite der Wand hinter einer Raumkante, wenn deren Dicke noch
    /// nirgends steht.
    fn dahinter(&self, r: Pt, s: f64, q: f64, sinn: f64) -> Option<Station> {
        let p = r * s + links(r) * q;
        let weg = self.naechste(p, r * sinn).filter(|w| *w < WAND)?;
        let innen = p + r * (sinn * weg * 0.5);
        let w = self.e.rohbau.waende.iter().find(|w| {
            let (x, quer) = (dot(innen - w.a, w.u), dot(innen - w.a, w.v));
            let l = w.laengs[0];
            w.gerade()
                && parallel(w.v, r)
                && x > l[0]
                && x < l[1]
                && quer > w.quer[0]
                && quer < w.quer[1]
                && (w.kerndicke() - weg).abs() < GLEICH
        })?;
        if self.dicke_steht(w) {
            return None;
        }
        let mut st = self.station(p + r * (sinn * weg), r);
        st.quer = None;
        Some(st)
    }

    // ---- Stützen, Treppen, Unterzüge ----

    fn koerper(&mut self, achsen: [Pt; 2]) {
        let e = self.e;
        for (i, r) in achsen.into_iter().enumerate() {
            let n = links(r);
            // Körper auf einer Linie teilen sich eine Kette.
            let mut reihen: Vec<(f64, Vec<&Koerper>)> = Vec::new();
            for k in e.koerper.iter().filter(|k| k.richtungen[i] && k.kontur.len() > 2) {
                let [a, b] = spanne(&k.kontur, n);
                let q = (a + b) * 0.5;
                match reihen.iter_mut().find(|x| (x.0 - q).abs() < 0.001) {
                    Some(x) => x.1.push(k),
                    None => reihen.push((q, vec![k])),
                }
            }
            let mut schon: Vec<Vec<Station>> = Vec::new();
            for (q, teile) in reihen {
                // Nur Körper zwischen denselben Wänden stehen in einer Kette.
                let mut felder: Vec<([Option<f64>; 2], Vec<Station>, String, String, f64)> = Vec::new();
                for k in teile {
                    let [a, b] = spanne(&k.kontur, r);
                    let halb = spanne(&k.kontur, n);
                    // Einen Millimeter weiter innen beginnen, damit eine
                    // anliegende Wand mitzählt.
                    let weg = |s: f64, sinn: f64| {
                        let p = r * (s - sinn * 0.001) + n * q;
                        Some(s + sinn * (self.naechste(p, r * sinn)? - 0.001).max(0.))
                    };
                    let grenzen = [weg(a, -1.), weg(b, 1.)];
                    let st = [a, b].map(|bei| Station { bei, teile: vec![k.id], quer: Some(q) });
                    let gleich = |x: &[Option<f64>; 2]| {
                        x.iter().zip(&grenzen).all(|(x, y)| match (x, y) {
                            (Some(x), Some(y)) => (x - y).abs() < GLEICH,
                            (None, None) => true,
                            _ => false,
                        })
                    };
                    let hoch = (halb[1] - halb[0]) * 0.5;
                    match felder.iter_mut().find(|f| gleich(&f.0)) {
                        Some(f) => {
                            f.1.extend(st);
                            f.2.push_str(&format!(", {}", k.name));
                            f.4 = f.4.max(hoch);
                        }
                        None => felder.push((grenzen, st.to_vec(), k.name.clone(), k.schluessel.clone(), hoch)),
                    }
                }
                for (grenzen, mut stationen, name, schluessel, hoch) in felder {
                    if grenzen == [None, None] {
                        // Vor dem Haus zählt die nächste Gebäudeecke.
                        let s = stationen[0].bei;
                        let weit = |p: &Pt| (dot(*p, r) - s).abs();
                        let nah = self.aussen.iter().min_by(|a, b| weit(a).total_cmp(&weit(b)));
                        stationen.extend(nah.map(|p| self.station(*p, r)));
                    }
                    for g in grenzen.into_iter().flatten() {
                        let mut st = self.station(r * g + n * q, r);
                        st.quer = None;
                        stationen.push(st);
                    }
                    let stationen = ordnen(stationen, 1.);
                    // Gleiche Abstände in der nächsten Reihe stehen nur einmal.
                    if schon.iter().any(|s| gleich(s, &stationen)) {
                        continue;
                    }
                    schon.push(stationen.clone());
                    self.ketten.push(Kettenplan {
                        zweck: Zweck::Bauteil,
                        name,
                        schluessel: format!("teil:{schluessel}:{i}"),
                        r,
                        stationen,
                        hoehen: Vec::new(),
                        platz: Platz::Fest(q + hoch + 5. * e.je_mm),
                    });
                }
            }
        }
    }

    /// Steht die Dicke der Wand als eigenes Maß in einer Kette?
    fn dicke_steht(&self, w: &Rohwand) -> bool {
        self.ketten.iter().filter(|k| parallel(k.r, w.v)).any(|k| {
            k.stationen.windows(2).any(|s| {
                (s[1].bei - s[0].bei - w.kerndicke()).abs() < GLEICH && s.iter().all(|s| s.teile.contains(&w.id))
            })
        })
    }
    /// Wanddicken, die noch in keiner Kette stehen.
    fn dicken(&mut self) {
        let e = self.e;
        for w in &e.rohbau.waende {
            if !w.gerade() || self.dicke_steht(w) {
                continue;
            }
            // Neben Öffnungen, sonst bei einem Drittel der Länge.
            let [von, bis] = w.laengs[0];
            let frei = |x: &f64| {
                !e.oeffnungen.iter().filter(|o| o.wand == w.id).any(|o| {
                    let [a, b] = o.stationen(w);
                    *x > a - 0.1 && *x < b + 0.1
                })
            };
            let anteil = [0.33, 0.67, 0.5, 0.2, 0.8, 0.1, 0.9].map(|f| von + (bis - von) * f);
            let x = anteil.into_iter().find(frei).unwrap_or(anteil[0]);
            let stationen = w.quer.map(|q| {
                let p = w.ort(x, q);
                Station { bei: dot(p, w.v), teile: vec![w.id], quer: None }
            });
            self.ketten.push(Kettenplan {
                zweck: Zweck::Dicke,
                name: "Wanddicke".into(),
                schluessel: format!("dicke:{}", w.id),
                r: w.v,
                stationen: ordnen(stationen.to_vec(), 1.),
                hoehen: Vec::new(),
                platz: Platz::Fest(dot(w.ort(x, 0.), links(w.v))),
            });
        }
    }
}

struct Seite {
    seite: f64,
    /// Äußerste Kante auf dieser Seite.
    rand: f64,
    oeffnungen: Vec<Station>,
    anschluesse: Vec<Station>,
    gesamt: Vec<Station>,
    hoehen: Vec<Oeffnungsmass>,
}

fn spanne(kontur: &[Pt], r: Pt) -> [f64; 2] {
    kontur.iter().map(|p| dot(*p, r)).fold([f64::INFINITY, f64::NEG_INFINITY], |[a, b], x| [a.min(x), b.max(x)])
}

/// Kette entlang einer Wand über ihre Öffnungen, zwischen zwei Punkten.
fn entlang(w: &Rohwand, r: Pt, enden: [Pt; 2], oeffnungen: &[&Oeffnung], q: f64, name: &str) -> Kettenplan {
    let n = links(r);
    let mut stationen: Vec<Station> =
        enden.iter().map(|p| Station { bei: dot(*p, r), teile: vec![w.id], quer: Some(dot(*p, n)) }).collect();
    let mut hoehen = Vec::new();
    for o in oeffnungen {
        let mut lagen = [o.a, o.b].map(|p| dot(p, r));
        lagen.sort_by(f64::total_cmp);
        for (bei, p) in lagen.into_iter().zip([o.a, o.b]) {
            // Die Hilfslinie endet an der Wandseite, vor der die Kette steht.
            let quer = if w.gerade() { stationen[0].quer } else { Some(dot(p, n)) };
            stationen.push(Station { bei, teile: vec![o.id, w.id], quer });
        }
        hoehen.push(Oeffnungsmass { id: o.id, von: lagen[0], bis: lagen[1], hoehe: o.hoehe });
    }
    hoehen.sort_by(|a, b| a.von.total_cmp(&b.von));
    Kettenplan {
        zweck: Zweck::Wand,
        name: name.to_owned(),
        schluessel: format!("wand:{}", w.id),
        r,
        stationen: ordnen(stationen, 1.),
        hoehen,
        platz: Platz::Fest(q),
    }
}

/// Öffnungen, die nicht genau einmal in den Ketten stehen.
pub(crate) fn fehlzaehlung(ketten: &[Kettenplan], oeffnungen: &[Oeffnung]) -> Vec<(u32, usize)> {
    oeffnungen
        .iter()
        .map(|o| (o.id, ketten.iter().flat_map(|k| &k.hoehen).filter(|h| h.id == o.id).count()))
        .filter(|(_, n)| *n != 1)
        .collect()
}
/// Summe der geschriebenen Abschnitte gegen das Maß vom Anfang zum Ende.
pub(crate) fn summe_stimmt(k: &Kettenplan) -> bool {
    let l = k.lagen();
    let summe: i64 = super::super::mass::abschnitte(&l).iter().sum();
    l.first().zip(l.last()).is_none_or(|(a, b)| summe == mm(b - a))
}
