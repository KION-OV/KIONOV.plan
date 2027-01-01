//! Durchgehender starrer Verbund auf zwei versetzten, parallelen Kanten.
//! Beide Ufer erhalten dieselben Teilungspunkte. Jede tatsächliche FE-Kante
//! muss ein Gegenstück haben, auch bei Öffnungen und örtlicher Verfeinerung.
use super::*;
use std::collections::BTreeSet;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Linie {
    pub id: String,
    pub ziel: String,
    /// Dieselben Kanten an beiden Ufern, aber nur zwei Einzelanschlüsse.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub nur_enden: bool,
    pub oben: [Punkt; 2],
    pub unten: [Punkt; 2],
}
impl Linie {
    fn versatz(&self) -> R<Punkt> {
        let v = minus(self.oben[0], self.unten[0]);
        if self.id == self.ziel
            || self
                .oben
                .iter()
                .chain(&self.unten)
                .flatten()
                .any(|x| !x.is_finite() || x.abs() > 1e5)
            || norm(v) < 1e-8
            || norm(minus(self.oben[1], self.oben[0])) < 1e-8
            || norm(minus(minus(self.oben[1], self.unten[1]), v)) > 1e-8
        {
            return Err(format!("{} · Verbund mit {} braucht zwei parallele, gleich lange Linien mit konstantem Versatz.",self.id,self.ziel));
        }
        Ok(v)
    }
    fn kette(m: &Netz, id: &str, [a, b]: [Punkt; 2]) -> R<Vec<usize>> {
        let mut kanten = BTreeSet::new();
        let kante = |i: usize, j: usize| (i.min(j), i.max(j));
        for (q, _, _) in m.schalen.iter().filter(|v| v.2 == id) {
            for (&i, &j) in q.iter().zip(q.iter().cycle().skip(1)) {
                kanten.insert(kante(i, j));
            }
        }
        for &(i, j, ..) in m.staebe.iter().filter(|v| v.4 == id) {
            kanten.insert(kante(i, j));
        }
        let mut reihe = kanten
            .iter()
            .flat_map(|&(i, j)| [i, j])
            .collect::<BTreeSet<_>>()
            .into_iter()
            .filter_map(|i| {
                let p = m.punkte[i];
                let t = if norm(minus(a, p)) < 1e-8 {
                    0.
                } else if norm(minus(b, p)) < 1e-8 {
                    1.
                } else {
                    crate::polygon::parameter(a, b, p)?
                };
                Some((t, i))
            })
            .collect::<Vec<_>>();
        reihe.sort_by(|x, y| x.0.total_cmp(&y.0));
        if reihe.first().map(|q| q.0) != Some(0.)
            || reihe.last().map(|q| q.0) != Some(1.)
            || reihe
                .windows(2)
                .any(|q| !kanten.contains(&kante(q[0].1, q[1].1)))
        {
            return Err(format!("{id} · Verbund von {a:.4?} nach {b:.4?} m unterbrochen. Öffnung oder fehlende Netzkante prüfen."));
        }
        Ok(reihe.iter().map(|q| q.1).collect())
    }
    /// Physische Länge auf beiden Ufern und zugehörige Starrarme im
    /// fertigen Netz. Auch bei einer nicht verschachtelten Netzfolge.
    pub(crate) fn laenge(&self, m: &Netz) -> R<f64> {
        let oben = Self::kette(m, &self.id, self.oben)?;
        let unten = Self::kette(m, &self.ziel, self.unten)?;
        let arme = m
            .arme
            .iter()
            .filter(|a| a.id == self.id && a.ziel == self.ziel)
            .map(|a| (a.ende, a.bezug))
            .collect::<BTreeSet<_>>();
        if oben.len() != unten.len()
            || oben
                .iter()
                .zip(&unten)
                .any(|(&i, &j)| !arme.contains(&(i, j)))
        {
            return Err(format!(
                "{} · Unterbrochener Verbund mit {}.",
                self.id, self.ziel
            ));
        }
        let l = |v: &[usize]| {
            v.windows(2)
                .map(|p| norm(minus(m.punkte[p[1]], m.punkte[p[0]])))
                .sum::<f64>()
        };
        let soll = norm(minus(self.oben[0], self.oben[1]));
        let laenge = l(&oben);
        if (laenge - soll).abs() > 1e-8 || (l(&unten) - soll).abs() > 1e-8 {
            return Err(format!(
                "{} · Netzlänge im Verbund mit {} verändert.",
                self.id, self.ziel
            ));
        }
        Ok(laenge)
    }

    pub(crate) fn binden(&self, m: &mut Netz) -> R<()> {
        let r = self.versatz()?;
        let oben = Self::kette(m, &self.id, self.oben)?;
        let unten = Self::kette(m, &self.ziel, self.unten)?;
        if oben.len() != unten.len() {
            return Err(format!("{} · {} · unterschiedliche Knotenzahlen im Verbund. Netz und Anschlüsse an beiden Linien prüfen.",self.id,self.ziel));
        }
        let letzt = oben.len() - 1;
        for (i, (ende, bezug)) in oben.into_iter().zip(unten).enumerate() {
            let vektor = minus(m.punkte[ende], m.punkte[bezug]);
            if norm(minus(vektor, r)) > 1e-8 {
                return Err(format!(
                    "{} · Versatz zu {} bei {:?} m nicht konstant.",
                    self.id, self.ziel, m.punkte[ende]
                ));
            }
            if self.nur_enden && i != 0 && i != letzt {
                continue;
            }
            if let Some(q) = m.arme.iter().find(|q| q.ende == ende) {
                if q.bezug == bezug && q.id == self.id && q.ziel == self.ziel {
                    continue;
                }
                return Err(format!(
                    "{} · Mehrfache Bindung an {}.",
                    self.id,
                    m.bezug(ende)
                ));
            }
            if !self.nur_enden {
                m.linienenden.insert(ende);
            }
            m.arme.push(Arm {
                id: self.id.clone(),
                ziel: self.ziel.clone(),
                ende,
                bezug,
                vektor,
            });
        }
        Ok(())
    }
}

pub(crate) fn vorbereiten(
    s: &System,
    anker: &mut Vec<Punkt>,
    linien: &mut Vec<[Punkt; 2]>,
) -> R<()> {
    if s.verbund.is_empty() {
        return Ok(());
    }
    if s.verbund.len() > 1024 {
        return Err("Zu viele Verbundlinien.".into());
    }
    for l in &s.verbund {
        l.versatz()?;
        linien.extend([l.oben, l.unten]);
    }
    let mut da = anker
        .iter()
        .map(|p| p.map(|x| (x * 1e9).round() as i64))
        .collect::<BTreeSet<_>>();
    for _ in 0..=s.verbund.len() {
        let n = anker.len();
        for l in &s.verbund {
            for ([a, b], [x, y]) in [(l.oben, l.unten), (l.unten, l.oben)] {
                for i in 0..n {
                    if let Some(t) = crate::polygon::parameter(a, b, anker[i]) {
                        let p = plus(x, minus(y, x).map(|d| d * t));
                        if da.insert(p.map(|z| (z * 1e9).round() as i64)) {
                            anker.push(p);
                            if anker.len() > 100000 {
                                return Err("Zu viele Verbundknoten.".into());
                            }
                        }
                    }
                }
            }
        }
        if n == anker.len() {
            return Ok(());
        }
    }
    Err("Verbundlinien bilden kein gemeinsames Raster.".into())
}
