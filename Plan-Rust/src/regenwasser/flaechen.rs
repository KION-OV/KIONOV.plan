//! Dachteilflächen im Grundriss mit Fließrichtung und Traufe.
//!
//! Eine Teilfläche umfasst alle sichtbaren Stücke derselben Traufebene. Das
//! Wasser läuft im Grundriss senkrecht zur Traufe. Liegt unter einer Stelle
//! keine sichtbare Traufe, erreicht es sie über eine Kehle am nächsten Ende
//! des sichtbaren Traufabschnitts.
use super::*;
use crate::baukoerper::dach::{daecher, Dach, Form};
use crate::detail::Book;

pub(super) type Stuecke = Vec<Vec<Pt>>;

fn dot(a: Pt, b: Pt) -> f64 {
    a.x * b.x + a.y * b.y
}
fn cross(a: Pt, b: Pt) -> f64 {
    a.x * b.y - a.y * b.x
}
fn inhalt(p: &[Pt]) -> f64 {
    let n = p.len();
    (0..n).map(|i| cross(p[i], p[(i + 1) % n])).sum::<f64>() * 0.5
}
pub(super) fn summe(s: &[Vec<Pt>]) -> f64 {
    s.iter().map(|p| inhalt(p).abs()).sum()
}
/// Flächenschwerpunkt mehrerer Stücke.
fn schwerpunkt(s: &[Vec<Pt>]) -> Pt {
    let mut m = Pt::default();
    let mut a = 0f64;
    for p in s {
        // Dreiecke ab der ersten Ecke, damit große Koordinaten nicht stören.
        let o = p[0];
        for w in p[1..].windows(2) {
            let f = cross(w[0] - o, w[1] - o) * 0.5;
            m = m + (o + w[0] + w[1]) * (f / 3.);
            a += f;
        }
    }
    if a.abs() < 1e-12 {
        return s.first().map_or(Pt::default(), |p| p[0]);
    }
    m * (1. / a)
}
/// Teil eines konvexen Stücks mit f(p) ≤ 0. `f` ist linear.
fn halb(p: &[Pt], f: impl Fn(Pt) -> f64) -> Vec<Pt> {
    let n = p.len();
    let mut out = Vec::with_capacity(n + 2);
    for i in 0..n {
        let (a, b) = (p[i], p[(i + 1) % n]);
        let (fa, fb) = (f(a), f(b));
        if fa <= 0. {
            out.push(a);
        }
        if (fa < 0. && fb > 0.) || (fa > 0. && fb < 0.) {
            out.push(a + (b - a) * (fa / (fa - fb)));
        }
    }
    if out.len() < 3 || inhalt(&out).abs() < 1e-12 {
        Vec::new()
    } else {
        out
    }
}
fn schneiden(s: &[Vec<Pt>], f: impl Fn(Pt) -> f64) -> Stuecke {
    s.iter()
        .map(|p| halb(p, &f))
        .filter(|p| !p.is_empty())
        .collect()
}
/// Stücke zwischen zwei Lagen entlang der Traufe.
fn streifen(s: &[Vec<Pt>], entlang: Pt, von: f64, bis: f64) -> Stuecke {
    let s = schneiden(s, |p| von - dot(p, entlang));
    schneiden(&s, |p| dot(p, entlang) - bis)
}
fn naechster(orte: &[Pt], p: Pt) -> Option<usize> {
    (0..orte.len()).min_by(|a, b| orte[*a].dist(p).total_cmp(&orte[*b].dist(p)))
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Teilflaeche {
    pub dach: String,
    pub dachname: String,
    pub traufe: Traufe,
    /// Bis 5° gilt die Fläche wie im Dachmodell als flach.
    pub flach: bool,
    /// Dachneigung in Grad.
    pub neigung: f64,
    /// Fläche im Grundriss in m².
    pub grund: f64,
    /// Geneigte Fläche in m².
    pub geneigt: f64,
    /// Einheitsvektor im Grundriss, bergab.
    pub fliessrichtung: Pt,
    pub schwerpunkt: Pt,
    /// Höhe der Traufe über Projekt-Null.
    pub traufhoehe: f64,
    /// Äußere Enden der sichtbaren Traufe, samt Dachteilen in derselben Ebene.
    pub sichtbar: Option<(Pt, Pt)>,
    /// Grundfläche, die ihre Traufe nur über eine Kehle erreicht.
    pub ueber_kehle: f64,
    /// Konvexe Stücke gegen den Uhrzeigersinn.
    pub stuecke: Vec<Vec<Pt>>,
    /// Richtung entlang der Traufe.
    entlang: Pt,
    /// Traufabschnitt in Richtung `entlang` und Lage quer dazu, bergauf positiv.
    von: f64,
    bis: f64,
    quer: f64,
    /// Höhe über Projekt-Null: x-, y- und konstanter Anteil.
    ebene: [f64; 3],
}

/// Höhe des Bezugsgeschosses über Projekt-Null.
fn bezugshoehe(b: &Book, level: &str) -> f64 {
    let h = b.house.as_ref();
    (0..h.map_or(1, |h| h.levels.len()))
        .find(|i| b.identity.part("storey", i) == level)
        .and_then(|i| h.map(|h| h.z(i)))
        .unwrap_or(0.)
}

/// Alle Dachteilflächen des Projekts in der Reihenfolge des Dachmodells.
pub(super) fn teilflaechen(b: &Book) -> R<Vec<Teilflaeche>> {
    let mut out = Vec::new();
    for d in daecher(b) {
        aus_dach(d, bezugshoehe(b, &d.level), &mut out).map_err(|e| format!("{} · {e}", d.name))?;
    }
    Ok(out)
}

fn aus_dach(d: &Dach, z: f64, out: &mut Vec<Teilflaeche>) -> R<()> {
    let f = d.flaechen()?;
    for ((teil, kante), ix) in d.wasserflaechen(&f) {
        let t = d.teile.get(teil).ok_or("Ein Dachteil fehlt.")?;
        let e = f[ix[0]].ebene;
        let g = e.steigung();
        let s = g.dist(Pt::default());
        if s < 1e-9 {
            return Err("Eine Dachfläche hat kein Gefälle.".into());
        }
        let auf = g * (1. / s);
        let entlang = Pt::new(auf.y, -auf.x);
        let stuecke: Stuecke = ix.iter().map(|&i| f[i].ring.clone()).collect();
        let traufkante = dot(t.ring[kante], auf) - t.ueberstand(kante, d.randmass());
        // Dachteile in derselben Ebene teilen sich eine durchgehende Traufe.
        let in_ebene: Stuecke = f
            .iter()
            .filter(|x| {
                (x.ebene.gx - e.gx).abs() < 1e-7
                    && (x.ebene.gy - e.gy).abs() < 1e-7
                    && (x.ebene.c - e.c).abs() < 1e-6
            })
            .map(|x| x.ring.clone())
            .collect();
        let abschnitte = traufabschnitte(&in_ebene, auf, entlang, traufkante);
        let grund = summe(&stuecke);
        let (von, bis, quer) = match (abschnitte.first(), abschnitte.last()) {
            (Some(a), Some(b)) => (a.0, b.1, traufkante),
            // Die Traufe liegt ganz unter einem anderen Dachteil. Alles
            // Wasser sammelt sich an der tiefsten Stelle der Fläche.
            _ => {
                let p = stuecke
                    .iter()
                    .flatten()
                    .copied()
                    .min_by(|a, b| dot(*a, auf).total_cmp(&dot(*b, auf)))
                    .ok_or("Eine Dachfläche ist leer.")?;
                (dot(p, entlang), dot(p, entlang), dot(p, auf))
            }
        };
        let direkt: f64 = abschnitte
            .iter()
            .map(|(u, v)| summe(&streifen(&stuecke, entlang, *u, *v)))
            .sum();
        let punkt = |t: f64| entlang * t + auf * quer;
        // BIM-36: Am Tonnendach gilt an der Traufe der Bogen, nicht der Streifen.
        let bogen = crate::baukoerper::dach::tonne::bogen(d, kante).map(|b| b.tangente(punkt(von)));
        let neigung = if bogen.is_some() { t.neigung } else { t.neigung_von(kante) };
        let e = bogen.unwrap_or(e);
        out.push(Teilflaeche {
            dach: d.id.clone(),
            dachname: d.name.clone(),
            traufe: Traufe { teil, kante },
            flach: t.form() == Form::Flach,
            neigung,
            grund,
            geneigt: ix.iter().map(|&i| d.dachflaeche(&f[i])).sum(),
            fliessrichtung: auf * -1.,
            schwerpunkt: schwerpunkt(&stuecke),
            traufhoehe: e.at(punkt(von)) + z,
            sichtbar: (!abschnitte.is_empty()).then(|| (punkt(von), punkt(bis))),
            ueber_kehle: (grund - direkt).max(0.),
            stuecke,
            entlang,
            von,
            bis,
            quer,
            ebene: [e.gx, e.gy, e.c + z],
        });
    }
    Ok(())
}

/// Sichtbare Abschnitte der Traufe, zusammengefasst und aufsteigend.
fn traufabschnitte(s: &[Vec<Pt>], auf: Pt, entlang: Pt, traufkante: f64) -> Vec<(f64, f64)> {
    let mut teile: Vec<(f64, f64)> = Vec::new();
    for p in s {
        for i in 0..p.len() {
            let (a, b) = (p[i], p[(i + 1) % p.len()]);
            if [a, b]
                .iter()
                .all(|q| (dot(*q, auf) - traufkante).abs() < 1e-6)
            {
                let (u, v) = (dot(a, entlang), dot(b, entlang));
                teile.push((u.min(v), u.max(v)));
            }
        }
    }
    teile.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out: Vec<(f64, f64)> = Vec::new();
    for (u, v) in teile {
        match out.last_mut() {
            Some(l) if u <= l.1 + 1e-6 => l.1 = l.1.max(v),
            _ => out.push((u, v)),
        }
    }
    out
}

impl Teilflaeche {
    pub fn name(&self) -> String {
        format!("{} · {}", self.dachname, traufname(self.traufe))
    }
    /// Höhe der Dachoberfläche über Projekt-Null.
    pub fn hoehe(&self, p: Pt) -> f64 {
        self.ebene[0] * p.x + self.ebene[1] * p.y + self.ebene[2]
    }
    pub fn enthaelt(&self, q: Pt) -> bool {
        self.stuecke.iter().any(|p| {
            let n = p.len();
            (0..n).all(|i| {
                let (a, b) = (p[i], p[(i + 1) % n]);
                cross(b - a, q - a) >= -1e-9 * a.dist(b).max(1.)
            })
        })
    }
    /// Stelle für Hinweise: Mitte der sichtbaren Traufe, sonst der Schwerpunkt.
    pub fn stelle(&self) -> Pt {
        self.sichtbar
            .map_or(self.schwerpunkt, |(a, b)| (a + b) * 0.5)
    }
    fn traufpunkt(&self, t: f64) -> Pt {
        self.entlang * t - self.fliessrichtung * self.quer
    }
    /// Ablauf für Wasser, das bei `p` auf der Fläche ankommt, über die Rinne.
    pub fn ziel_rinne(&self, orte: &[Pt], p: Pt) -> Option<usize> {
        let t = dot(p, self.entlang).clamp(self.von, self.bis);
        naechster(orte, self.traufpunkt(t))
    }
    /// Ablauf für Wasser bei `p` auf einer flachen Fläche ohne Rinne.
    pub fn ziel_flach(&self, orte: &[Pt], p: Pt) -> Option<usize> {
        naechster(orte, p)
    }
    /// Teilt die Fläche nach dem Ablauf auf, der ihrem Traufpunkt am nächsten
    /// liegt. Die Streifen grenzen lückenlos aneinander.
    pub fn teilen_rinne(&self, orte: &[Pt]) -> Vec<(usize, Vec<Vec<Pt>>)> {
        let auf = self.fliessrichtung * -1.;
        let mut grenzen = vec![self.von, self.bis];
        for (i, a) in orte.iter().enumerate() {
            for b in &orte[..i] {
                let (ta, tb) = (dot(*a, self.entlang), dot(*b, self.entlang));
                let (da, db) = (dot(*a, auf) - self.quer, dot(*b, auf) - self.quer);
                if (ta - tb).abs() > 1e-9 {
                    let t = (ta * ta + da * da - tb * tb - db * db) / (2. * (ta - tb));
                    if t > self.von && t < self.bis {
                        grenzen.push(t);
                    }
                }
            }
        }
        grenzen.sort_by(f64::total_cmp);
        let letzte = grenzen.len() - 2;
        let mut out = Vec::new();
        for (i, w) in grenzen.windows(2).enumerate() {
            // Wasser aus einer Kehle kommt am Ende des Traufabschnitts an.
            let von = if i == 0 { f64::NEG_INFINITY } else { w[0] };
            let bis = if i == letzte { f64::INFINITY } else { w[1] };
            let Some(k) = naechster(orte, self.traufpunkt((w[0] + w[1]) * 0.5)) else {
                continue;
            };
            anfuegen(&mut out, k, streifen(&self.stuecke, self.entlang, von, bis));
        }
        out
    }
    /// Teilt eine flache Fläche nach dem nächstgelegenen Ablauf auf.
    pub fn teilen_flach(&self, orte: &[Pt]) -> Vec<(usize, Vec<Vec<Pt>>)> {
        let mut out = Vec::new();
        for (k, a) in orte.iter().enumerate() {
            // Zwei Abläufe an derselben Stelle: der erste erhält das Wasser.
            if orte[..k].iter().any(|o| o.dist(*a) < 1e-6) {
                continue;
            }
            let mut s = self.stuecke.clone();
            for o in orte.iter().filter(|o| o.dist(*a) >= 1e-6) {
                let (mitte, r) = ((*a + *o) * 0.5, *o - *a);
                s = schneiden(&s, |p| dot(p - mitte, r));
            }
            anfuegen(&mut out, k, s);
        }
        out
    }
    /// Gemeinsame Grundfläche mit einer Teilfläche eines anderen Dachs.
    pub fn ueberdeckung(&self, o: &Self) -> f64 {
        let mut a = 0.;
        for q in &o.stuecke {
            let mut s = self.stuecke.clone();
            for i in 0..q.len() {
                let (p0, r) = (q[i], q[(i + 1) % q.len()] - q[i]);
                s = schneiden(&s, |p| -cross(r, p - p0));
            }
            a += summe(&s);
        }
        a
    }
}

fn anfuegen(out: &mut Vec<(usize, Stuecke)>, k: usize, s: Stuecke) {
    if s.is_empty() {
        return;
    }
    match out.iter_mut().find(|x| x.0 == k) {
        Some(x) => x.1.extend(s),
        None => out.push((k, s)),
    }
}
