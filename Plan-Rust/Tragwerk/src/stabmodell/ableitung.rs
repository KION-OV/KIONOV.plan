//! Vom Gebäudemodell zu Stäben, Lagern und Lasten.
//!
//! Träger laufen von Auflager zu Auflager, Stützen vom Fuß bis zur Trägerachse.
//! Achsen, die knapp nebeneinander liegen, rücken zusammen. Um wie viel, steht
//! bei den Annahmen.
use super::{Angaben, Auflager, Einwirkung, Lagerart, Modell, Stab, Zustand, P2};
use crate::{
    fem::Punkt,
    plan::{Bauteil, Plan},
    ueberschlag::{
        abstand,
        bauteile::{auflager, eigengewicht, profil, rund, stoff, LAST_FEHLT, RUND},
        innen, linie,
        stab::{lot, Glied, Ziel},
        Ergebnis, Stoff, NAH,
    },
};
use std::collections::{BTreeMap, BTreeSet};

/// Näher liegende Anschlüsse auf einem Träger in m sind ein Knoten.
const KNOTEN: f64 = 0.1;
/// Kürzester Stab in m.
const KURZ: f64 = 0.05;
/// So weit in m darf eine Stütze über den obersten Träger hinausragen, ohne
/// dort einen eigenen Stab zu bekommen.
const UEBERSTAND: f64 = 1.;
/// Raster der Einzellasten in m.
const RASTER: f64 = 0.005;
/// Hilfsfeder gegen das Verdrehen um die eigene Achse als Anteil von EI/L.
const HILFSFEDER: f64 = 1e-5;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Halt {
    Stuetze(usize),
    Wand(usize),
    Traeger,
    /// Hier liegt ein anderer Träger auf.
    Anschluss,
    Frei,
}
impl Halt {
    fn traegt(self) -> bool {
        matches!(self, Halt::Stuetze(_) | Halt::Wand(_) | Halt::Traeger)
    }
}
/// Knoten auf einem Träger. `x` zählt auf der gezeichneten Achse.
#[derive(Clone, Copy, Debug)]
struct Stelle {
    x: f64,
    ort: P2,
    halt: Halt,
}

/// Vereinigt zusammenhängende Nummern.
struct Gruppen(Vec<usize>);
impl Gruppen {
    fn neu(n: usize) -> Self {
        Self((0..n).collect())
    }
    fn wurzel(&self, mut i: usize) -> usize {
        while self.0[i] != i {
            i = self.0[i];
        }
        i
    }
    fn verbinden(&mut self, a: usize, b: usize) {
        let (a, b) = (self.wurzel(a), self.wurzel(b));
        self.0[a.max(b)] = a.min(b);
    }
}

struct Geschoss<'a> {
    p: &'a Plan,
    u: &'a Ergebnis,
    a: &'a Angaben,
    nr: usize,
    stuetzen: Vec<&'a Bauteil>,
    traeger: Vec<&'a Bauteil>,
    waende: Vec<&'a Bauteil>,
}
/// Räumliche Achse. Teile ohne Achse nimmt [`bilden`] nicht auf.
fn achse(t: &Bauteil) -> [Punkt; 2] {
    t.fach.linie.unwrap_or_default()
}
fn mitte(t: &Bauteil) -> f64 {
    let [a, b] = achse(t);
    (a[2] + b[2]) / 2.
}
/// Fuß und Kopf einer Stütze.
fn enden(t: &Bauteil) -> P2 {
    let [a, b] = achse(t);
    [a[2].min(b[2]), a[2].max(b[2])]
}
fn weit(a: P2, b: P2) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}
fn auf(s: &[P2; 2], x: f64) -> P2 {
    let t = x / weit(s[0], s[1]).max(1e-9);
    std::array::from_fn(|i| s[0][i] + t * (s[1][i] - s[0][i]))
}

pub(super) fn bilden(p: &Plan, u: &Ergebnis, a: &Angaben, nr: usize) -> Vec<Modell> {
    let staebe = |art: &str| -> Vec<_> {
        p.teile
            .iter()
            .filter(|t| t.art == art && t.geschoss == nr && t.fach.linie.is_some())
            .collect()
    };
    let waende = u.waende.iter().filter(|w| w.geschoss == nr && w.tragend);
    let g = Geschoss {
        p,
        u,
        a,
        nr,
        stuetzen: staebe("Stütze"),
        traeger: staebe("Träger").into_iter().filter(|t| t.laenge() > KURZ).collect(),
        waende: waende.filter_map(|w| p.index(&w.token).map(|i| &p.teile[i])).collect(),
    };
    if g.stuetzen.is_empty() && g.traeger.is_empty() {
        return vec![];
    }
    g.modelle()
}

impl Geschoss<'_> {
    /// Passt die Höhe eines Auflagers zum Träger `i`?
    fn darf(&self, i: usize, ziel: Ziel) -> bool {
        let t = self.traeger[i];
        let (z, unten) = (mitte(t), mitte(t) - t.hoehe / 2.);
        match ziel {
            Ziel::Fest(k) if k < self.stuetzen.len() => {
                let [fuss, kopf] = enden(self.stuetzen[k]);
                kopf >= unten - NAH && fuss < z - KURZ
            }
            Ziel::Fest(k) => {
                let w = self.waende[k - self.stuetzen.len()];
                let ffb = self.p.geschosse.get(self.nr).map_or(0., |g| g.ffb);
                ffb + w.hoehe >= unten - NAH
            }
            Ziel::Stab(k, _) => (z - mitte(self.traeger[k])).abs() < (t.hoehe + self.traeger[k].hoehe) / 2.,
        }
    }
    /// Knoten je Träger. Leer bleibt, wer sich im Kreis abstützt.
    fn stellen(&self) -> Vec<Vec<Stelle>> {
        let achsen: Vec<[P2; 2]> = self.traeger.iter().map(|t| linie(t)).collect();
        let fest: Vec<[P2; 2]> = self
            .stuetzen
            .iter()
            .map(|t| [[t.a.x, t.a.y]; 2])
            .chain(self.waende.iter().map(|t| linie(t)))
            .collect();
        let n = achsen.len();
        let glieder: Vec<Glied> =
            (0..n).map(|i| auflager(i, &achsen, &fest, |z| self.darf(i, z))).collect();
        let mut fertig: Vec<Vec<Stelle>> = vec![vec![]; n];
        loop {
            let mut weiter = false;
            for i in 0..n {
                let wartet = |z: &Ziel| matches!(z, Ziel::Stab(k, _) if fertig[*k].is_empty());
                if !fertig[i].is_empty() || glieder[i].ziele.iter().any(wartet) {
                    continue;
                }
                fertig[i] = self.legen(&glieder[i], &achsen[i], &fest, &mut fertig);
                weiter = true;
            }
            if !weiter {
                return fertig;
            }
        }
    }
    fn legen(&self, g: &Glied, s: &[P2; 2], fest: &[[P2; 2]], fertig: &mut [Vec<Stelle>]) -> Vec<Stelle> {
        let (l, n) = (g.stab.laenge, g.ziele.len());
        let mut aus: Vec<Stelle> = vec![];
        for (nr, (&x, z)) in g.stab.lager.iter().zip(&g.ziele).enumerate() {
            let x = if nr == 0 && x <= NAH {
                0.
            } else if nr + 1 == n && x >= l - NAH {
                l
            } else {
                x
            };
            let (ort, halt) = match *z {
                Ziel::Fest(k) if k < self.stuetzen.len() => (fest[k][0], Halt::Stuetze(k)),
                Ziel::Fest(k) => (auf(s, x), Halt::Wand(k - self.stuetzen.len())),
                Ziel::Stab(k, y) => anschliessen(&mut fertig[k], y),
            };
            aus.push(Stelle { x, ort, halt });
        }
        if aus.first().is_none_or(|a| a.x > 0.) {
            aus.insert(0, Stelle { x: 0., ort: s[0], halt: Halt::Frei });
        }
        if aus.last().is_some_and(|a| a.x < l) {
            aus.push(Stelle { x: l, ort: s[1], halt: Halt::Frei });
        }
        aus
    }

    fn modelle(&self) -> Vec<Modell> {
        let stellen = self.stellen();
        let (ns, n) = (self.stuetzen.len(), self.traeger.len());
        // Träger, die sich berühren, liegen auf einer gemeinsamen Höhe.
        let (mut hoehen, mut teile) = (Gruppen::neu(n), Gruppen::neu(ns + n));
        let mut an_stuetze: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for (i, s) in stellen.iter().enumerate() {
            for s in s {
                if let Halt::Stuetze(c) = s.halt {
                    an_stuetze.entry(c).or_default().push(i);
                    teile.verbinden(c, ns + i);
                }
            }
            for (k, andere) in stellen.iter().enumerate() {
                let beruehrt = |s: &Stelle| {
                    s.halt == Halt::Traeger && andere.iter().any(|a| a.halt == Halt::Anschluss && weit(a.ort, s.ort) < 1e-9)
                };
                if k != i && s.iter().any(beruehrt) {
                    hoehen.verbinden(i, k);
                    teile.verbinden(ns + i, ns + k);
                }
            }
        }
        for traeger in an_stuetze.values() {
            for &i in traeger {
                for &k in traeger.iter().filter(|&&k| k > i && self.darf(i, Ziel::Stab(k, 0.))) {
                    hoehen.verbinden(i, k);
                }
            }
        }
        let z: Vec<f64> = (0..n)
            .map(|i| {
                let gleich = (0..n).filter(|&k| hoehen.wurzel(k) == hoehen.wurzel(i));
                let (summe, zahl) = gleich.fold((0., 0.), |(s, m), k| (s + mitte(self.traeger[k]), m + 1.));
                summe / zahl
            })
            .collect();
        let kreis: Vec<usize> = (0..n).filter(|&i| stellen[i].is_empty()).collect();
        let mut alle: Vec<Modell> = vec![];
        for w in 0..ns + n {
            let mein: Vec<usize> = (0..ns + n).filter(|&i| teile.wurzel(i) == w).collect();
            let traeger: Vec<usize> = mein.iter().filter(|&&i| i >= ns).map(|i| i - ns).filter(|i| !kreis.contains(i)).collect();
            let stuetzen: Vec<usize> = mein.into_iter().filter(|&i| i < ns).collect();
            if !traeger.is_empty() || !stuetzen.is_empty() {
                alle.push(Bau { g: self, stellen: &stellen, z: &z, stuetzen, traeger }.modell());
            }
        }
        if !kreis.is_empty() {
            let namen: Vec<String> = kreis.iter().map(|&i| self.traeger[i].titel()).collect();
            let text = format!("{} stützen sich gegenseitig ab. Dafür gibt es kein Stabmodell.", namen.join(", "));
            for m in &mut alle {
                m.offen.push(format!("Es fehlt die Last von {}.", namen.join(", ")));
                m.last_fehlt = true;
            }
            alle.push(leer(self.nr, Zustand::Offen(text)));
        }
        alle
    }
}
/// Legt einen Träger auf einen anderen. Liegt dort schon ein Knoten, gilt er.
fn anschliessen(s: &mut Vec<Stelle>, y: f64) -> (P2, Halt) {
    if let Some(da) = s.iter_mut().find(|s| (s.x - y).abs() < KNOTEN) {
        return match da.halt {
            Halt::Stuetze(_) | Halt::Wand(_) => (da.ort, da.halt),
            Halt::Frei => {
                da.halt = Halt::Anschluss;
                (da.ort, Halt::Traeger)
            }
            Halt::Traeger | Halt::Anschluss => (da.ort, Halt::Traeger),
        };
    }
    let i = s.partition_point(|s| s.x < y).clamp(1, s.len() - 1);
    let (a, b) = (s[i - 1], s[i]);
    let ort = auf(&[a.ort, b.ort], (y - a.x) / (b.x - a.x) * weit(a.ort, b.ort));
    s.insert(i, Stelle { x: y, ort, halt: Halt::Anschluss });
    (ort, Halt::Traeger)
}
fn leer(geschoss: usize, zustand: Zustand) -> Modell {
    Modell {
        geschoss,
        staebe: vec![],
        lager: vec![],
        lasten: vec![],
        auflagerstellen: BTreeMap::new(),
        annahmen: vec![],
        offen: vec![],
        pruefwert: String::new(),
        zustand,
        last_fehlt: false,
        verschieblich: false,
    }
}

/// Ein zusammenhängender Teil des Geschosses.
struct Bau<'a> {
    g: &'a Geschoss<'a>,
    stellen: &'a [Vec<Stelle>],
    /// Höhe der Achse je Träger.
    z: &'a [f64],
    stuetzen: Vec<usize>,
    traeger: Vec<usize>,
}
/// Lasten je Stab, Fall, Quelle und Stelle in Rasterschritten.
type Sammlung = BTreeMap<(usize, bool, String, i64), Punkt>;

impl Bau<'_> {
    fn steif(&self, token: &str, ende: usize) -> bool {
        self.g.a.enden.get(token).is_some_and(|e| e[ende])
    }
    /// Träger mit Auflager auf der Stütze in dieser Höhe: Nummer und Ende.
    /// Ohne Ende läuft der Träger durch.
    fn auf_stuetze(&self, c: usize, z: f64) -> Vec<(usize, Option<usize>)> {
        let mut aus = vec![];
        for &i in self.traeger.iter().filter(|&&i| (self.z[i] - z).abs() < 1e-6) {
            let s = &self.stellen[i];
            for (k, _) in s.iter().enumerate().filter(|(_, s)| s.halt == Halt::Stuetze(c)) {
                aus.push((i, if k == 0 { Some(0) } else if k + 1 == s.len() { Some(1) } else { None }));
            }
        }
        aus
    }
    fn modell(self) -> Modell {
        let mut m = leer(self.g.nr, Zustand::Offen(String::new()));
        let mut kopf = BTreeMap::new();
        let mut fehlt = None;
        for &c in &self.stuetzen {
            match self.stuetze(c, &mut m) {
                Ok(ort) => {
                    kopf.insert(c, ort);
                }
                Err(e) => fehlt = Some(e),
            }
        }
        for &i in &self.traeger {
            if let Err(e) = self.traeger(i, &mut m) {
                fehlt = Some(e);
            }
        }
        if let Some(grund) = fehlt {
            m.staebe.clear();
            m.lager.clear();
            m.zustand = Zustand::Offen(grund);
            return m;
        }
        self.wandlager(&mut m);
        let gehalten = self.koepfe(&kopf, &mut m);
        self.lasten(&mut m);
        self.annahmen(gehalten, &mut m);
        m
    }
    fn stab(&self, t: &Bauteil, nr: usize, ab: f64, [von, bis]: [Punkt; 2], gelenke: [bool; 2]) -> Result<Stab, String> {
        let stoff = stoff(t).ok_or_else(|| format!("{} · Für diesen Baustoff fehlt die Steifigkeit.", t.titel()))?;
        let walz = if stoff == Stoff::Stahl { Some(profil(t)?) } else { None };
        let kante = if rund(t) { RUND } else { 1. };
        // Mittelwerte für C25/30, GL24h und Baustahl.
        let (e_gpa, g_gpa) = match stoff {
            Stoff::Beton => (31., None),
            Stoff::Holz => (11.5, Some(0.65)),
            Stoff::Stahl => (210., None),
        };
        Ok(Stab {
            id: format!("{}#{nr}", t.token),
            bauteil: t.token.clone(),
            titel: t.titel(),
            stuetze: t.art == "Stütze",
            von,
            bis,
            ab,
            gelenke,
            masse: [t.dicke * kante, t.hoehe * kante],
            stoff,
            e_gpa,
            g_gpa,
            profil: walz,
            drehung: t.fach.querschnitt.as_ref().map_or(0., |q| q.drehung),
        })
    }
    /// Stütze samt Fußlager. Zurück kommt der Kopf.
    fn stuetze(&self, c: usize, m: &mut Modell) -> Result<Punkt, String> {
        let t = self.g.stuetzen[c];
        let [fuss, oben] = enden(t);
        let mut hoehen: Vec<f64> = vec![];
        for &i in self.traeger.iter().filter(|&&i| self.stellen[i].iter().any(|s| s.halt == Halt::Stuetze(c))) {
            if hoehen.iter().all(|h| (h - self.z[i]).abs() > 1e-6) {
                hoehen.push(self.z[i]);
            }
        }
        hoehen.sort_by(f64::total_cmp);
        if hoehen.last().is_none_or(|h| oben - h > UEBERSTAND) {
            hoehen.push(oben);
        }
        let punkt = |z: f64| [t.a.x, t.a.y, z];
        let mut von = fuss;
        let n = hoehen.len();
        for (k, &bis) in hoehen.iter().enumerate() {
            if bis - von < KURZ {
                return Err(format!("{} · Die Stütze ist zu kurz für ein Stabmodell.", t.titel()));
            }
            let mut gelenke = [k == 0 && !self.steif(&t.token, 0), false];
            if k + 1 == n {
                // Unter einem durchlaufenden Träger steht die Stütze gelenkig.
                let hier = self.auf_stuetze(c, bis);
                let laeuft = hier.iter().any(|h| h.1.is_none());
                let steif = hier.iter().any(|(i, e)| e.is_some_and(|e| self.steif(&self.g.traeger[*i].token, e)));
                gelenke[1] = laeuft && !steif && !self.steif(&t.token, 1);
            }
            m.staebe.push(self.stab(t, k + 1, von - fuss, [punkt(von), punkt(bis)], gelenke)?);
            von = bis;
        }
        m.lager.push(Auflager {
            name: format!("Fuß {}", t.titel()),
            art: Lagerart::Fuss,
            bauteil: t.token.clone(),
            ort: punkt(fuss),
            fix: [true; 6],
            feder: [0.; 6],
        });
        Ok(punkt(von))
    }
    fn punkt(&self, i: usize, s: &Stelle) -> Punkt {
        [s.ort[0], s.ort[1], self.z[i]]
    }
    fn traeger(&self, i: usize, m: &mut Modell) -> Result<(), String> {
        let (t, s) = (self.g.traeger[i], &self.stellen[i]);
        let gelenk = |ende: usize| {
            let s = if ende == 0 { &s[0] } else { &s[s.len() - 1] };
            let kopf_steif = matches!(s.halt, Halt::Stuetze(c) if self.steif(&self.g.stuetzen[c].token, 1));
            s.halt.traegt() && !kopf_steif && !self.steif(&t.token, ende)
        };
        let (mut ab, mut stellen) = (0., vec![]);
        for (k, w) in s.windows(2).enumerate() {
            if k == 0 && w[0].halt.traegt() {
                stellen.push(0.);
            }
            let l = weit(w[0].ort, w[1].ort);
            if l < KURZ {
                return Err(format!("{} · Zwei Auflager liegen zu dicht beieinander.", t.titel()));
            }
            let gelenke = [k == 0 && gelenk(0), k + 2 == s.len() && gelenk(1)];
            let achse = [self.punkt(i, &w[0]), self.punkt(i, &w[1])];
            m.staebe.push(self.stab(t, k + 1, ab, achse, gelenke)?);
            ab += l;
            if w[1].halt.traegt() {
                stellen.push(ab);
            }
        }
        m.auflagerstellen.insert(t.token.clone(), stellen);
        Ok(())
    }
    /// Weiche Feder für einen Träger, dessen Verdrehung sonst niemand hält.
    fn hilfsfeder(&self, i: usize) -> f64 {
        let t = self.g.traeger[i];
        let auflager = self.stellen[i].iter().filter(|s| s.halt.traegt()).count();
        if auflager < 2 {
            return 0.;
        }
        // Der kleinste E-Modul genügt für die Größenordnung.
        HILFSFEDER * 11.5e6 * t.dicke * t.hoehe.powi(3) / 12. / t.laenge()
    }
    fn wandlager(&self, m: &mut Modell) {
        // Je Ort: Wand, enden dort alle Träger, Hilfsfeder.
        let mut orte: Vec<(Punkt, usize, bool, f64)> = vec![];
        for &i in &self.traeger {
            let s = &self.stellen[i];
            for (k, stelle) in s.iter().enumerate() {
                let Halt::Wand(w) = stelle.halt else { continue };
                let (ort, endet) = (self.punkt(i, stelle), k == 0 || k + 1 == s.len());
                let feder = self.hilfsfeder(i);
                match orte.iter_mut().find(|o| super::rechnung::abstand(o.0, ort) < 1e-6) {
                    Some(o) => (o.2, o.3) = (o.2 && endet, o.3.max(feder)),
                    None => orte.push((ort, w, endet, feder)),
                }
            }
        }
        for (ort, w, endet, feder) in orte {
            let t = self.g.waende[w];
            let feder = if endet { 0. } else { feder };
            m.lager.push(Auflager {
                name: t.titel(),
                art: Lagerart::Wand,
                bauteil: t.token.clone(),
                ort,
                fix: [true, true, true, endet, endet, endet],
                feder: [0., 0., 0., feder, feder, 0.],
            });
        }
    }
    /// Decke über einer Stelle im Grundriss.
    fn decke(&self, ort: Punkt) -> Option<&Bauteil> {
        let ort = [ort[0], ort[1]];
        self.g.u.decken.iter().filter(|d| d.geschoss == self.g.nr).find_map(|d| {
            let t = &self.g.p.teile[self.g.p.index(&d.token)?];
            let rand: Vec<P2> = t.fach.kontur.iter().map(|q| [q[0], q[1]]).collect();
            let nah = |k: usize| abstand(ort, &[rand[k], rand[(k + 1) % rand.len()]]) <= NAH;
            (innen(&rand, ort) || (0..rand.len()).any(nah)).then_some(t)
        })
    }
    /// Waagrechte Halterung der Köpfe durch die Decke. Zurück kommt, ob sie
    /// überall in beiden Richtungen wirkt.
    fn koepfe(&self, kopf: &BTreeMap<usize, Punkt>, m: &mut Modell) -> bool {
        let frei = self.g.a.frei.get(&self.g.nr).copied().unwrap_or_default();
        let mut gehalten = true;
        for (&c, &ort) in kopf {
            let t = self.g.stuetzen[c];
            let decke = self.decke(ort);
            let haelt = frei.map(|f| !f && decke.is_some());
            gehalten &= haelt[0] && haelt[1];
            let laeuft = self.auf_stuetze(c, ort[2]);
            let feder = laeuft.iter().filter(|h| h.1.is_none()).map(|h| self.hilfsfeder(h.0)).fold(0., f64::max);
            if !haelt[0] && !haelt[1] && feder == 0. {
                continue;
            }
            let wirkt = haelt[0] || haelt[1];
            m.lager.push(Auflager {
                name: format!("{} an {}", if wirkt { "Decke" } else { "Hilfslager" }, t.titel()),
                art: if wirkt { Lagerart::Decke } else { Lagerart::Hilfe },
                bauteil: decke.map_or(t.token.clone(), |d| d.token.clone()),
                ort,
                fix: [haelt[0], haelt[1], false, false, false, false],
                feder: [0., 0., 0., feder, feder, 0.],
            });
        }
        m.verschieblich = !gehalten;
        gehalten
    }

    /// Stab und Stelle darauf für einen Abstand auf der gezeichneten Achse.
    fn auf_traeger(&self, m: &Modell, i: usize, x: f64) -> Option<(usize, f64)> {
        let s = &self.stellen[i];
        let k = s.partition_point(|s| s.x <= x).clamp(1, s.len() - 1);
        let t = ((x - s[k - 1].x) / (s[k].x - s[k - 1].x)).clamp(0., 1.);
        let id = format!("{}#{k}", self.g.traeger[i].token);
        let nr = m.staebe.iter().position(|s| s.id == id)?;
        Some((nr, t * m.staebe[nr].laenge()))
    }
    fn auf_hoehe(&self, m: &Modell, token: &str, x: f64) -> Option<(usize, f64)> {
        let meine = m.staebe.iter().enumerate().filter(|(_, s)| s.bauteil == token);
        let (nr, s) = meine.filter(|(_, s)| s.ab <= x + 1e-9).last()?;
        Some((nr, (x - s.ab).min(s.laenge())))
    }
    fn lasten(&self, m: &mut Modell) {
        let mut punkte: Sammlung = BTreeMap::new();
        let mut dazu = |ort: Option<(usize, f64)>, q: bool, v: Punkt, quelle: &str| {
            let Some((nr, x)) = ort else { return };
            if v.iter().any(|v| v.abs() > 1e-9) {
                let ziel = punkte.entry((nr, q, quelle.to_owned(), (x / RASTER).round() as i64)).or_default();
                (0..3).for_each(|i| ziel[i] += v[i]);
            }
        };
        let traeger: BTreeMap<&str, usize> = self.traeger.iter().map(|&i| (self.g.traeger[i].token.as_str(), i)).collect();
        let stuetzen: BTreeSet<&str> = self.stuetzen.iter().map(|&c| self.g.stuetzen[c].token.as_str()).collect();
        let decken = self.g.u.decken.iter().filter(|d| d.geschoss == self.g.nr).flat_map(|d| {
            let name = self.g.p.index(&d.token).map_or(d.token.clone(), |i| self.g.p.teile[i].titel());
            d.kraefte.iter().map(move |k| (k, format!("{name}, Überschlag")))
        });
        let dach = self.g.u.dachkraefte.iter().map(|k| (k, "Dach, Überschlag".to_owned()));
        for (k, quelle) in decken.chain(dach) {
            let ort = if let Some(&i) = traeger.get(k.token.as_str()) {
                self.auf_traeger(m, i, lot(&linie(self.g.traeger[i]), k.ort).0)
            } else if stuetzen.contains(k.token.as_str()) {
                self.auf_hoehe(m, &k.token, f64::MAX)
            } else {
                None
            };
            for (f, q) in [false, true].into_iter().enumerate() {
                dazu(ort, q, [0., 0., -k.kraft[f]], &quelle);
            }
        }
        for l in &self.g.a.lasten {
            let [x, y, unten] = l.kraft;
            let ort = if let Some(&i) = traeger.get(l.bauteil.as_str()) {
                self.auf_traeger(m, i, l.stelle)
            } else {
                stuetzen.contains(l.bauteil.as_str()).then(|| self.auf_hoehe(m, &l.bauteil, l.stelle)).flatten()
            };
            let quelle = if l.quelle.trim().is_empty() { l.name.clone() } else { format!("{}, {}", l.name, l.quelle) };
            dazu(ort, l.veraenderlich, [x, y, -unten], &quelle);
        }
        // Das Eigengewicht zählt mit der gezeichneten Länge.
        for t in self.stuetzen.iter().map(|&c| self.g.stuetzen[c]).chain(self.traeger.iter().map(|&i| self.g.traeger[i])) {
            let meine: Vec<&Stab> = m.staebe.iter().filter(|s| s.bauteil == t.token).collect();
            let lang: f64 = meine.iter().map(|s| s.laenge()).sum();
            let [a, b] = achse(t);
            let gewicht = eigengewicht(t, super::rechnung::abstand(a, b));
            if gewicht <= 0. || lang <= 0. {
                continue;
            }
            m.lasten.extend(meine.iter().map(|s| Einwirkung {
                stab: s.id.clone(),
                veraenderlich: false,
                wert: [0., 0., -gewicht / lang],
                punkt: None,
                quelle: "Eigengewicht".into(),
            }));
        }
        for ((nr, veraenderlich, quelle, schritt), wert) in punkte {
            let s = &m.staebe[nr];
            let (l, x) = (s.laenge(), schritt as f64 * RASTER);
            let punkt = if x < RASTER {
                s.von
            } else if x > l - RASTER {
                s.bis
            } else {
                std::array::from_fn(|i| s.von[i] + x / l * (s.bis[i] - s.von[i]))
            };
            let stab = s.id.clone();
            m.lasten.push(Einwirkung { stab, veraenderlich, wert, punkt: Some(punkt), quelle });
        }
        let fehlt = |w: &crate::ueberschlag::Bauteilwert| w.geschoss == self.g.nr && w.offen.as_deref() == Some(LAST_FEHLT);
        if self.g.u.staebe.iter().any(fehlt) {
            m.last_fehlt = true;
            m.offen.push(LAST_FEHLT.into());
        }
    }
    fn annahmen(&self, gehalten: bool, m: &mut Modell) {
        let mut aus = vec![];
        let (mut seitlich, mut hoehe) = (0_f64, 0_f64);
        for &i in &self.traeger {
            let t = self.g.traeger[i];
            for s in &self.stellen[i] {
                seitlich = seitlich.max(weit(auf(&linie(t), s.x), s.ort));
            }
            hoehe = achse(t).iter().map(|q| (q[2] - self.z[i]).abs()).fold(hoehe, f64::max);
        }
        let cm = |m: f64| format!("{:.0} cm", (m * 100.).ceil());
        if seitlich > 0.005 {
            aus.push(format!("Trägerachsen rücken seitlich um bis zu {} auf die Achsen ihrer Auflager.", cm(seitlich)));
        }
        if hoehe > 0.005 {
            aus.push(format!("Verbundene Träger liegen auf einer gemeinsamen Höhe, bis zu {} neben ihrer eigenen Achse.", cm(hoehe)));
        }
        for (stoff, text) in [
            (Stoff::Beton, "Beton mit E = 31 GPa (C25/30), ohne Risse und Kriechen."),
            (Stoff::Holz, "Holz mit E = 11,5 GPa (GL24h), ohne Kriechen."),
            (Stoff::Stahl, "Stahl mit E = 210 GPa."),
        ] {
            if m.staebe.iter().any(|s| s.stoff == stoff) {
                aus.push(text.to_owned());
            }
        }
        if !self.stuetzen.is_empty() {
            aus.push("Die Stützenfüße setzen sich nicht.".into());
            if gehalten {
                aus.push("Die Decke hält die Stützenköpfe waagrecht, das Gebäude ist ausgesteift.".into());
            }
        }
        if m.lager.iter().any(|l| l.art == Lagerart::Wand) {
            aus.push("Wände halten die Träger lotrecht und waagrecht.".into());
        }
        aus.push("Stützen aus dem Geschoss darüber wirken nur mit ihrer Last, nicht mit ihrer Steifigkeit.".into());
        m.annahmen = aus;
    }
}
