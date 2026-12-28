//! Wand- und Dachplatten der Halle: Lage, Teilung nach Baubreite und
//! Auflagern, Zuschnitt an Öffnungen, Fugen und Mengen.
//!
//! Jede Fläche hat eigene Koordinaten: `s` läuft längs der Wand oder des
//! Dachs, `t` nach oben oder quer über das Dach. Die Wände stehen außen an den
//! Stützen, die Längswände laufen an den Ecken durch. Das Dach deckt Binder
//! und Wände bis zur Außenkante.
use super::*;
use crate::fassade::{raster::teilung, Ausrichtung};
use crate::stellplatz::{quer, richtung};
use crate::stuetze::{stoff, STAHL};
use std::cell::RefCell;
use std::rc::Rc;

/// Gleiche Längen.
const GLEICH: f64 = 1e-6;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum Flaeche {
    Wand(Seite),
    Dach,
}
impl Flaeche {
    pub fn name(self) -> &'static str {
        match self {
            Self::Wand(s) => s.name(),
            Self::Dach => "Dach",
        }
    }
    /// Teil der dauerhaften Kennung.
    pub fn kurz(self) -> &'static str {
        match self {
            Self::Wand(Seite::Laengs1) => "L1",
            Self::Wand(Seite::Laengs2) => "L2",
            Self::Wand(Seite::Giebel1) => "G1",
            Self::Wand(Seite::Giebel2) => "G2",
            Self::Dach => "D",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum Form {
    /// Volle Baubreite, nur auf Länge geschnitten.
    Regel,
    /// Rechteck mit geringerer Breite oder an einer Öffnung geteilt.
    Passstueck,
    /// Mit Ausschnitt.
    Ausschnitt,
}
impl Form {
    pub fn name(self) -> &'static str {
        match self {
            Self::Regel => "Regelplatte",
            Self::Passstueck => "Passstück",
            Self::Ausschnitt => "mit Ausschnitt",
        }
    }
}

/// `[s von, bis]` und `[t von, bis]`.
pub(crate) type Rechteck = [[f64; 2]; 2];
fn inhalt(r: &Rechteck) -> f64 {
    (r[0][1] - r[0][0]) * (r[1][1] - r[1][0])
}

/// Eine Platte, wie sie geliefert und montiert wird.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Stueck {
    /// Reihe quer zur Verlegung, Feld längs dazu und Teil davon, je ab 1. Ein
    /// Feld zerfällt nur an einer Öffnung in mehrere Teile.
    pub reihe: usize,
    pub feld: usize,
    pub teil: usize,
    pub form: Form,
    /// Zusammenhängende Rechtecke ohne Überlappung.
    pub teile: Vec<Rechteck>,
    /// Größte Abmessung längs und quer zur Verlegung, ohne Überdeckung.
    pub laenge: f64,
    pub breite: f64,
    /// Sichtbare Fläche ohne Ausschnitte.
    pub flaeche: f64,
    /// Zusätzliche Fläche in der Überdeckung am Stoß.
    pub ueberdeckt: f64,
}

/// Wand oder Dach mit allen Platten.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Bauflaeche {
    pub art: Flaeche,
    pub huelle: Huelle,
    /// Länge und Höhe der Wand oder Länge und Breite des Dachs.
    pub laenge: f64,
    pub hoehe: f64,
    /// Punkt bei `s = 0` auf der Innenseite der Wand oder an der Dachecke.
    pub anfang: Pt,
    pub u: Pt,
    /// Nach außen, beim Dach quer über die Halle.
    pub n: Pt,
    /// Höhe der Unterkante über dem Fußboden.
    pub z: f64,
    pub oeffnungen: Vec<Rechteck>,
    pub stuecke: Vec<Stueck>,
    /// Summe der Fugen längs der Platten.
    pub laengsfugen: f64,
    /// Summe der Stöße an den Plattenenden.
    pub stoesse: f64,
}

/// Menge eines Baustoffs. `None` steht für eine offene Angabe.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Stoffmenge {
    pub stoff: String,
    pub volumen: Option<f64>,
    /// In Tonnen aus der Rohdichte oder dem Flächengewicht.
    pub masse: Option<f64>,
}

impl Aufbau {
    /// Baustoffe für eine sichtbare Fläche und die Überdeckung dazu.
    pub(crate) fn stoffe(&self, flaeche: f64, ueberdeckt: f64) -> Vec<Stoffmenge> {
        let aus = |k: &str, v: Option<f64>| Stoffmenge {
            stoff: k.into(),
            volumen: v,
            masse: v.zip(stoff(k)).map(|(v, s)| v * s.rho / 1000.),
        };
        match self {
            Self::Sandwich { dicke, blech_aussen_mm, blech_innen_mm, kern } => {
                let blech = (blech_aussen_mm + blech_innen_mm) / 1000.;
                vec![aus(STAHL, Some(flaeche * blech)), aus(kern, Some(flaeche * (dicke - blech)))]
            }
            Self::Trapezblech { gewicht, .. } => {
                let masse = gewicht.as_ref().map(|g| g.wert * (flaeche + ueberdeckt) / 1000.);
                let rho = stoff(STAHL).map_or(1., |s| s.rho);
                vec![Stoffmenge { stoff: STAHL.into(), volumen: masse.map(|m| m * 1000. / rho), masse }]
            }
            Self::Wandtafel { dicke } => vec![aus("B", Some(flaeche * dicke))],
            Self::Hohldiele { dicke, hohlanteil } => {
                let voll = hohlanteil.as_ref().map(|h| 1. - h.wert / 100.);
                vec![aus("B", voll.map(|v| flaeche * dicke * v))]
            }
        }
    }
}

impl Bauflaeche {
    pub fn flaeche(&self) -> f64 {
        self.stuecke.iter().map(|s| s.flaeche).sum()
    }
    pub fn ueberdeckt(&self) -> f64 {
        self.stuecke.iter().map(|s| s.ueberdeckt).sum()
    }
    pub fn stoffe(&self) -> Vec<Stoffmenge> {
        self.huelle.aufbau.stoffe(self.flaeche(), self.ueberdeckt())
    }
    pub fn dach(&self) -> bool {
        self.art == Flaeche::Dach
    }
    /// Dauerhafte Kennung einer Platte innerhalb der Halle, etwa „L1-3-2“.
    pub fn kennung(&self, s: &Stueck) -> String {
        let k = format!("{}-{}-{}", self.art.kurz(), s.reihe, s.feld);
        match s.teil {
            1 => k,
            n => format!("{k}-{n}"),
        }
    }
    /// Grundrissecken und Höhen über dem Fußboden.
    pub fn quader(&self, r: &Rechteck) -> ([Pt; 4], f64, f64) {
        let d = self.huelle.aufbau.dicke();
        let [[s0, s1], [t0, t1]] = *r;
        let p = |s: f64, q: f64| self.anfang + self.u * s + self.n * q;
        if self.dach() {
            ([p(s0, t0), p(s1, t0), p(s1, t1), p(s0, t1)], self.z, self.z + d)
        } else {
            ([p(s0, 0.), p(s1, 0.), p(s1, d), p(s0, d)], self.z + t0, self.z + t1)
        }
    }
}

/// Stoßpunkte: von Auflager zu Auflager, so weit die Plattenlänge reicht.
fn stossfolge(auflager: &[f64], laenge: f64, was: &str) -> R<Vec<f64>> {
    let mut out = vec![auflager[0]];
    let mut i = 0;
    while i + 1 < auflager.len() {
        let mut j = i + 1;
        let feld = auflager[j] - auflager[i];
        if feld > laenge + GLEICH {
            return Err(format!(
                "{was}: Zwischen zwei Auflagern liegen {} m, die Platten sind höchstens {} m lang. Längere Platten oder einen kleineren Abstand wählen.",
                zahl(feld, 2),
                zahl(laenge, 2)
            ));
        }
        while j + 1 < auflager.len() && auflager[j + 1] - auflager[i] <= laenge + GLEICH {
            j += 1;
        }
        out.push(auflager[j]);
        i = j;
    }
    Ok(out)
}
/// Platten zwischen den Stoßpunkten, an jedem Stoß um die halbe Fuge kürzer.
fn zwischen(stoss: &[f64], fuge: f64) -> Vec<[f64; 2]> {
    let n = stoss.len() - 1;
    (0..n)
        .map(|i| {
            let a = stoss[i] + if i > 0 { fuge / 2. } else { 0. };
            let b = stoss[i + 1] - if i + 1 < n { fuge / 2. } else { 0. };
            [a, b]
        })
        .collect()
}

/// Teile eines Rechtecks außerhalb der Öffnungen, je zusammenhängend.
fn reste(r: Rechteck, oeffnungen: &[Rechteck]) -> Vec<Vec<Rechteck>> {
    let trifft = |o: &&Rechteck| (0..2).all(|i| o[i][0] < r[i][1] - GLEICH && o[i][1] > r[i][0] + GLEICH);
    let da: Vec<&Rechteck> = oeffnungen.iter().filter(trifft).collect();
    if da.is_empty() {
        return vec![vec![r]];
    }
    let teiler = |i: usize| {
        let mut v: Vec<f64> = r[i].to_vec();
        v.extend(da.iter().flat_map(|o| o[i]).filter(|x| *x > r[i][0] + GLEICH && *x < r[i][1] - GLEICH));
        v.sort_by(f64::total_cmp);
        v.dedup_by(|a, b| (*a - *b).abs() < GLEICH);
        v
    };
    let (s, t) = (teiler(0), teiler(1));
    let (n, m) = (s.len() - 1, t.len() - 1);
    let frei = |i: usize, j: usize| {
        let (x, y) = ((s[i] + s[i + 1]) / 2., (t[j] + t[j + 1]) / 2.);
        !da.iter().any(|o| x > o[0][0] && x < o[0][1] && y > o[1][0] && y < o[1][1])
    };
    let mut offen: Vec<bool> = (0..n * m).map(|k| frei(k % n, k / n)).collect();
    let mut out = Vec::new();
    for start in 0..n * m {
        if !offen[start] {
            continue;
        }
        offen[start] = false;
        let (mut stapel, mut teile) = (vec![start], Vec::new());
        while let Some(k) = stapel.pop() {
            let (i, j) = (k % n, k / n);
            teile.push([[s[i], s[i + 1]], [t[j], t[j + 1]]]);
            let nachbarn = [
                (i > 0).then(|| k - 1),
                (i + 1 < n).then(|| k + 1),
                (j > 0).then(|| k - n),
                (j + 1 < m).then(|| k + n),
            ];
            for k in nachbarn.into_iter().flatten() {
                if std::mem::take(&mut offen[k]) {
                    stapel.push(k);
                }
            }
        }
        out.push(teile);
    }
    out
}

/// Länge einer Fuge ohne den Teil in den Öffnungen. `quer` ist die Achse, auf
/// der die Fuge bei `lage` liegt.
fn fugenlaenge(lage: f64, quer: usize, ganz: f64, oeffnungen: &[Rechteck]) -> f64 {
    let laengs = 1 - quer;
    let offen: f64 = oeffnungen
        .iter()
        .filter(|o| lage > o[quer][0] + GLEICH && lage < o[quer][1] - GLEICH)
        .map(|o| o[laengs][1] - o[laengs][0])
        .sum();
    ganz - offen
}

/// Teilt die Fläche. `auflager` sind die Stützstellen längs `s`.
fn teilen(f: &mut Bauflaeche, auflager: &[f64]) -> R<()> {
    let h = f.huelle.clone();
    // Achse der langen Plattenseite: 0 längs `s`, 1 längs `t`.
    let achse = usize::from(h.verlegung == Verlegung::Stehend);
    let maasse = [f.laenge, f.hoehe];
    let stoss = if achse == 0 {
        stossfolge(auflager, h.laenge, f.art.name())?
    } else {
        // Stehende Platten höher als die Plattenlänge haben gleich hohe Teile.
        let n = (f.hoehe / h.laenge - GLEICH).ceil().max(1.) as usize;
        (0..=n).map(|i| f.hoehe * i as f64 / n as f64).collect()
    };
    let laengen = zwischen(&stoss, h.fuge);
    let (breiten, regel) = teilung(maasse[1 - achse], h.fuge, h.breite, Ausrichtung::Anfang);
    for (i, b) in breiten.iter().enumerate() {
        for (k, l) in laengen.iter().enumerate() {
            let r = if achse == 0 { [*l, *b] } else { [*b, *l] };
            for (n, teile) in reste(r, &f.oeffnungen).into_iter().enumerate() {
                let rand = |a: usize| {
                    teile.iter().fold((f64::MAX, f64::MIN), |(u, o): (f64, f64), r| (u.min(r[a][0]), o.max(r[a][1])))
                };
                let (l0, l1) = rand(achse);
                let (b0, b1) = rand(1 - achse);
                let flaeche: f64 = teile.iter().map(inhalt).sum();
                let ganz = (flaeche - inhalt(&r)).abs() < GLEICH;
                let form = if ganz && (b1 - b0 - regel).abs() < GLEICH {
                    Form::Regel
                } else if (flaeche - (l1 - l0) * (b1 - b0)).abs() < GLEICH {
                    Form::Passstueck
                } else {
                    Form::Ausschnitt
                };
                // Überdeckt wird am unteren Ende jedes Felds nach dem ersten.
                let am_stoss = if k > 0 && (l0 - l[0]).abs() < GLEICH {
                    let am = teile.iter().filter(|r| (r[achse][0] - l0).abs() < GLEICH);
                    am.map(|r| r[1 - achse][1] - r[1 - achse][0]).sum()
                } else {
                    0.
                };
                f.stuecke.push(Stueck {
                    reihe: i + 1,
                    feld: k + 1,
                    teil: n + 1,
                    form,
                    teile,
                    laenge: l1 - l0,
                    breite: b1 - b0,
                    flaeche,
                    ueberdeckt: am_stoss * h.aufbau.ueberdeckung(),
                });
            }
        }
    }
    let fuge = |lage: f64, q: usize| fugenlaenge(lage, q, maasse[1 - q], &f.oeffnungen);
    f.laengsfugen = breiten.iter().skip(1).map(|b| fuge(b[0] - h.fuge / 2., 1 - achse)).sum();
    f.stoesse = stoss[1..stoss.len() - 1].iter().map(|s| fuge(*s, achse)).sum();
    Ok(())
}

fn oeffnungen(a: &Hallenangabe, seite: Seite, laenge: f64, hoehe: f64) -> R<Vec<Rechteck>> {
    let mut out: Vec<Rechteck> = Vec::new();
    for (i, o) in a.oeffnungen.iter().enumerate().filter(|(_, o)| o.seite == seite) {
        let name = format!("Öffnung {} in {}", i + 1, seite.name());
        let zahlen = [o.von, o.unten, o.breite, o.hoehe];
        if zahlen.iter().any(|v| !v.is_finite()) || o.breite < 0.1 || o.hoehe < 0.1 {
            return Err(format!("{name}: Breite und Höhe sind mindestens 0,10 m."));
        }
        let r = [[o.von, o.von + o.breite], [o.unten, o.unten + o.hoehe]];
        if o.von < -GLEICH || o.unten < -GLEICH || r[0][1] > laenge + GLEICH || r[1][1] > hoehe + GLEICH {
            return Err(format!(
                "{name} liegt außerhalb der Wand mit {} × {} m. Die Öffnung verschieben oder verkleinern.",
                zahl(laenge, 2),
                zahl(hoehe, 2)
            ));
        }
        let ueber = |q: &Rechteck| (0..2).all(|i| q[i][0] < r[i][1] - GLEICH && q[i][1] > r[i][0] + GLEICH);
        if out.iter().any(ueber) {
            return Err(format!("{name} überschneidet eine andere Öffnung."));
        }
        out.push(r);
    }
    Ok(out)
}

fn rechnen(a: &Hallenangabe) -> R<Vec<Bauflaeche>> {
    let (x, y) = (richtung(a.drehung), quer(richtung(a.drehung)));
    let ort = |px: f64, py: f64| a.ursprung + x * px + y * py;
    let (ax, ay) = (a.stuetze.querschnitt.breite() / 2., a.stuetze.querschnitt.tiefe() / 2.);
    let (l, b) = (a.laenge(), a.breite);
    let d = a.wand.as_ref().map_or(0., |w| w.aufbau.dicke());
    let hoch = a.oberkante();
    let achsen = a.achsen.lagen();
    // Auflager längs der Halle, an den Enden bis zur Außenkante.
    let laengs: Vec<f64> = {
        let n = achsen.len();
        let innen = achsen[1..n - 1].iter().map(|s| s + ax + d);
        std::iter::once(0.).chain(innen).chain([l + 2. * (ax + d)]).collect()
    };
    let giebel: Vec<f64> = {
        let n = a.giebelfelder;
        let innen = (1..n).map(|i| ay + b * i as f64 / n as f64);
        std::iter::once(0.).chain(innen).chain([b + 2. * ay]).collect()
    };
    let mut out = Vec::new();
    if let Some(w) = &a.wand {
        for seite in Seite::ALLE {
            let (anfang, u, n) = match seite {
                Seite::Laengs1 => (ort(-ax - d, -ay), x, y * -1.),
                Seite::Laengs2 => (ort(-ax - d, b + ay), x, y),
                Seite::Giebel1 => (ort(-ax, -ay), y, x * -1.),
                Seite::Giebel2 => (ort(l + ax, -ay), y, x),
            };
            let auflager = if seite.laengs() { &laengs } else { &giebel };
            let laenge = auflager[auflager.len() - 1];
            let mut f = Bauflaeche {
                art: Flaeche::Wand(seite),
                huelle: w.clone(),
                laenge,
                hoehe: hoch,
                anfang,
                u,
                n,
                z: 0.,
                oeffnungen: oeffnungen(a, seite, laenge, hoch)?,
                stuecke: Vec::new(),
                laengsfugen: 0.,
                stoesse: 0.,
            };
            teilen(&mut f, auflager)?;
            out.push(f);
        }
    }
    if let Some(w) = &a.dach {
        let mut f = Bauflaeche {
            art: Flaeche::Dach,
            huelle: w.clone(),
            laenge: laengs[laengs.len() - 1],
            hoehe: b + 2. * (ay + d),
            anfang: ort(-ax - d, -ay - d),
            u: x,
            n: y,
            z: hoch,
            oeffnungen: Vec::new(),
            stuecke: Vec::new(),
            laengsfugen: 0.,
            stoesse: 0.,
        };
        teilen(&mut f, &laengs)?;
        out.push(f);
    }
    Ok(out)
}

/// Alle Wand- und Dachflächen. Das Ergebnis zu den zuletzt gezeigten Angaben
/// bleibt im Speicher, weil Plan, Schnitt und 3D es in jedem Bild lesen.
pub(crate) fn flaechen(a: &Hallenangabe) -> R<Rc<Vec<Bauflaeche>>> {
    type Eintrag = (Hallenangabe, R<Rc<Vec<Bauflaeche>>>);
    thread_local!(static STAND: RefCell<Vec<Eintrag>> = const { RefCell::new(Vec::new()) });
    STAND.with(|stand| {
        let mut stand = stand.borrow_mut();
        if let Some(i) = stand.iter().position(|e| e.0 == *a) {
            let e = stand.remove(i);
            let out = e.1.clone();
            stand.push(e);
            return out;
        }
        let neu = rechnen(a).map(Rc::new);
        if stand.len() >= 12 {
            drop(stand.remove(0));
        }
        stand.push((a.clone(), neu.clone()));
        neu
    })
}
