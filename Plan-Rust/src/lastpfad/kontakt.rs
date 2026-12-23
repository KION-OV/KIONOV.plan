//! Welches Bauteil liegt worauf? Ein Auflager zählt, wenn seine Oberkante in
//! den Höhenbereich des oberen Bauteils reicht und dessen Achse oder Fußpunkt
//! in seiner Grundfläche liegt. Eine Platte dazwischen gibt die Höhe weiter,
//! trägt aber selbst nur als Bodenplatte.
use super::bauteile::{Art, Bauteil, Form, Modell, Platte, Plattenteil};
use super::geometrie::{
    abstand, dot, rahmen, rahmen_treffen, richtung, schnitt, strecken_mit_loechern, streifen,
    Rahmen, Strecke, RAND,
};
use crate::kern::Pt;
use crate::platte::strecken;

/// Höhen bis zu diesem Unterschied gelten als gleich, in Metern. Festlegung
/// des Programms für Rundung im Modell.
pub(super) const HOEHENTOLERANZ: f64 = 0.005;

/// Ein mögliches Auflager eines Bauteils.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Auflager {
    /// Index des tragenden Bauteils.
    pub teil: usize,
    /// Auf der Achse belegte Stationen. Leer bei Stützen und Flächen.
    pub strecken: Vec<Strecke>,
    /// Gemeinsame Fläche mit einer Decke.
    pub flaeche: Vec<Pt>,
    pub ort: Pt,
    /// Abstand des Fußpunkts zur Achse oder Mitte des Auflagers.
    pub ausmitte: f64,
}

/// Höhenbereich, in dem Auflager liegen dürfen.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Bereich {
    pub von: f64,
    pub bis: f64,
    /// Platten, auf denen das Bauteil aufsteht.
    pub platten: Vec<usize>,
}

pub(super) struct Suche<'a> {
    pub m: &'a Modell,
    rahmen: Vec<Rahmen>,
}

impl<'a> Suche<'a> {
    pub fn neu(m: &'a Modell) -> Self {
        Self {
            m,
            rahmen: m.teile.iter().map(|t| rahmen(&t.kontur)).collect(),
        }
    }
    pub fn teil(&self, i: usize) -> &'a Bauteil {
        &self.m.teile[i]
    }

    /// Unter dieser Höhe gibt es kein Tragteil mehr.
    pub fn unterste(&self, unten: f64) -> bool {
        !self.m.teile.iter().any(|t| {
            matches!(
                t.art,
                Art::Wand | Art::Stuetze | Art::Traeger | Art::Fundament
            ) && t.unten < unten - HOEHENTOLERANZ
        })
    }

    pub fn bereich(&self, i: usize) -> Bereich {
        let t = self.teil(i);
        let (von, bis) = t.fuss;
        let mut b = Bereich {
            von,
            bis,
            platten: Vec::new(),
        };
        for (n, p) in self.m.platten.iter().enumerate() {
            let hoehe = p.oben >= von - HOEHENTOLERANZ && p.oben <= bis + HOEHENTOLERANZ;
            if t.platte == Some(n) || !hoehe {
                continue;
            }
            if p.teile.iter().any(|s| auf_platte(t, s).is_some()) {
                b.von = b.von.min(p.unten);
                b.bis = b.bis.max(p.oben);
                b.platten.push(n);
            }
        }
        b
    }

    /// Reicht `j` in den Höhenbereich und liegt darunter?
    pub fn hoehe_passt(&self, i: usize, j: usize, b: &Bereich) -> bool {
        let (t, s) = (self.teil(i), self.teil(j));
        i != j
            && matches!(
                s.art,
                Art::Wand | Art::Stuetze | Art::Traeger | Art::Fundament
            )
            && s.unten < t.fuss.0 + HOEHENTOLERANZ
            // Träger und Balken liegen auch in Taschen höherer Bauteile auf.
            && ((s.oben >= b.von - HOEHENTOLERANZ
                && (t.art.stab() || s.oben <= b.bis + HOEHENTOLERANZ))
                || s.dachkoerper.iter().any(|d| t.dachkoerper.contains(d)))
    }

    /// Alle Auflager eines Bauteils, auch ungeklärte Wände.
    pub fn auflager(&self, i: usize, b: &Bereich) -> Vec<Auflager> {
        let t = self.teil(i);
        let mut out = Vec::new();
        for &n in &b.platten {
            let p: &Platte = &self.m.platten[n];
            if !p.gruendung && !self.unterste(p.unten) {
                continue;
            }
            for s in &p.teile {
                let (Some(j), Some(mut a)) = (s.bauteil, auf_platte(t, s)) else {
                    continue;
                };
                a.teil = j;
                out.push(a);
            }
        }
        for j in 0..self.m.teile.len() {
            let s = self.teil(j);
            let nachbar = matches!(
                (t.art, s.art),
                (Art::Balken, Art::Wechsel) | (Art::Wechsel, Art::Balken)
            ) && t.platte == s.platte;
            if !rahmen_treffen(self.rahmen[i], self.rahmen[j])
                || !(nachbar || self.hoehe_passt(i, j, b))
            {
                continue;
            }
            let treffer = if nachbar || (t.art == Art::Traeger && s.art == Art::Traeger) {
                stabenden(t, s, nachbar)
            } else {
                beruehrung(t, s)
            };
            if let Some(mut a) = treffer {
                a.teil = j;
                out.push(a);
            }
        }
        out
    }
}

fn auflager(ort: Pt) -> Auflager {
    Auflager {
        teil: 0,
        strecken: Vec::new(),
        flaeche: Vec::new(),
        ort,
        ausmitte: 0.,
    }
}
fn entlang(t: &Bauteil, strecken: Vec<Strecke>) -> Option<Auflager> {
    let (von, bis) = *strecken.first()?;
    let ort = t.punkt((von + bis) * 0.5);
    Some(Auflager {
        strecken,
        ..auflager(ort)
    })
}

/// Grundfläche von `t` auf der Fläche `s`.
fn beruehrung(t: &Bauteil, s: &Bauteil) -> Option<Auflager> {
    match t.form {
        Form::Linie { a, b, .. } if t.art == Art::Dachkante => {
            // Die Dachkante läuft bis zur Außenecke, die Wandachse endet eine
            // halbe Wanddicke davor.
            let kontur = match s.form {
                Form::Linie { a: c, b: d, breite } => {
                    let ecke = richtung(c, d) * (breite * 0.5);
                    streifen(c - ecke, d + ecke, breite, RAND)
                }
                _ => s.kontur.clone(),
            };
            entlang(t, zone(t, a, b, &kontur))
        }
        Form::Linie { a, b, .. } => entlang(t, strecken(&s.kontur, a, b)),
        Form::Punkt(p) => crate::teilgeschoss::innen(&s.kontur, p).then(|| Auflager {
            ausmitte: match s.form {
                Form::Linie { a, b, .. } => super::geometrie::abstand_strecke(p, a, b),
                Form::Punkt(q) => p.dist(q),
                Form::Flaeche { .. } => 0.,
            },
            ..auflager(p)
        }),
        Form::Flaeche { .. } => flaechig(&t.kontur, &s.kontur),
    }
}
fn flaechig(a: &[Pt], b: &[Pt]) -> Option<Auflager> {
    let punkte: Vec<Pt> = schnitt(a, b).into_iter().flatten().collect();
    if punkte.is_empty() {
        return None;
    }
    let ort = punkte.iter().fold(Pt::default(), |s, p| s + *p) * (1. / punkte.len() as f64);
    Some(Auflager {
        flaeche: punkte,
        ..auflager(ort)
    })
}

/// Schatten einer Fläche in der Auflagerzone auf die Dachkante.
fn zone(t: &Bauteil, a: Pt, b: Pt, kontur: &[Pt]) -> Vec<Strecke> {
    let u = richtung(a, b);
    schnitt(&t.kontur, kontur)
        .iter()
        .filter_map(|r| {
            let (von, bis) = r
                .iter()
                .map(|p| dot(*p - a, u))
                .fold((f64::MAX, f64::MIN), |(x, y), s| (x.min(s), y.max(s)));
            let (von, bis) = (von.max(0.), bis.min(a.dist(b)));
            (bis - von > 1e-9).then_some((von, bis))
        })
        .collect()
}

/// Steht `t` auf diesem Plattenteil? Eine Wand steht auf der Platte, wo diese
/// unter mindestens einer ihrer beiden Seiten liegt.
fn auf_platte(t: &Bauteil, s: &Plattenteil) -> Option<Auflager> {
    let aussen = s.ringe.first()?;
    if !rahmen_treffen(rahmen(&t.kontur), rahmen(aussen)) {
        return None;
    }
    let drauf = |p: Pt| {
        abstand(aussen, p) <= RAND
            && !s.ringe[1..]
                .iter()
                .any(|l| crate::teilgeschoss::innen(l, p))
    };
    match t.form {
        Form::Linie { a, b, .. } if t.art == Art::Dachkante => entlang(t, zone(t, a, b, aussen)),
        Form::Linie { a, b, breite } => {
            let u = richtung(a, b);
            let n = Pt::new(-u.y, u.x) * (breite * 0.5 - RAND).max(0.);
            let mut v = strecken_mit_loechern(&s.ringe, a + n, b + n);
            v.extend(strecken_mit_loechern(&s.ringe, a - n, b - n));
            entlang(t, super::geometrie::vereint(v, 1e-6))
        }
        Form::Punkt(p) => (drauf(p) || t.kontur.iter().any(|q| drauf(*q))).then(|| auflager(p)),
        Form::Flaeche { .. } => flaechig(&t.kontur, aussen),
    }
}

/// Stabende auf einem durchlaufenden zweiten Stab. Treffen sich zwei Enden,
/// trägt keines das andere.
fn stabenden(t: &Bauteil, s: &Bauteil, balkenlage: bool) -> Option<Auflager> {
    let Form::Linie {
        a,
        b,
        breite: eigene,
    } = t.form
    else {
        return None;
    };
    let Form::Linie { a: c, b: d, breite } = s.form else {
        return None;
    };
    let laenge = a.dist(b);
    let tiefe = (breite * 0.5).min(laenge * 0.5);
    let mut v = Vec::new();
    for (p, strecke) in [(a, (0., tiefe)), (b, (laenge - tiefe, laenge))] {
        // Balken stoßen stumpf an die Seite des Wechsels, daher kommt zur
        // Grundfläche noch eine Zugabe.
        let nah = abstand(&s.kontur, p) <= if balkenlage { 2. * RAND } else { 0. };
        let station = dot(p - c, richtung(c, d));
        let rand = if balkenlage { -2. * RAND } else { eigene * 0.5 };
        if nah && station > rand && station < c.dist(d) - rand {
            v.push(strecke);
        }
    }
    entlang(t, v)
}
