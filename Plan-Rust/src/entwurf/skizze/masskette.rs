//! Maßketten für rechtwinklige, auch einspringende Umrisse. Die Reihenfolge
//! bezieht sich auf das Blatt vor der Projektdrehung. Ein Versprung ist eine
//! eigene Teilstrecke und wird nie aus der Länge einer Nachbarwand erraten.
use super::*;
use crate::entwurf::linien::project;

#[derive(Clone, Debug)]
pub(in crate::entwurf) struct Kette {
    // Die Stützstellen sind um Maßstab und Kontrollmaß bereinigte Bildpunkte.
    achsen: [Vec<f64>; 2],
    knoten: Vec<[usize; 2]>,
    pub(in crate::entwurf) skaliert: bool,
}
impl Kette {
    pub(in crate::entwurf) fn anzahl(&self, k: usize) -> usize {
        self.achsen[k].len() - 1
    }
    pub(in crate::entwurf) fn strecken(&self, k: usize, mass: f64) -> Vec<f64> {
        self.achsen[k]
            .windows(2)
            .map(|p| mass * (p[1] - p[0]))
            .collect()
    }
    /// Ein Gesamtmaß darf genau eine offene Teilstrecke auflösen. Quelle
    /// der Einheit ist allein die Eingabe. Keine Längenschätzung per OCR.
    pub(in crate::entwurf) fn lesen(&self, k: usize, text: &str, einheit: &str) -> R<Vec<f64>> {
        let mal = match einheit {
            "m" => 1.,
            "cm" => 0.01,
            "mm" => 0.001,
            _ => return Err("Die Einheit wählen, in der die Maße auf dem Blatt stehen.".into()),
        };
        let zahl = |s: &str| -> R<f64> {
            let v = s.trim();
            if v.is_empty()
                || !v
                    .chars()
                    .all(|c| c.is_ascii_digit() || c == ',' || c == '.')
            {
                return Err(
                    "Für jede Teilstrecke eine Länge eingeben. Ein fehlendes Maß mit ? markieren."
                        .into(),
                );
            }
            let a = v
                .replace(',', ".")
                .parse::<f64>()
                .map_err(|_| "Zahl mit höchstens einem Dezimaltrennzeichen eingeben.")?
                * mal;
            if a.is_finite() && a > 0. && a <= 120. {
                Ok(a)
            } else {
                Err("Positive Länge bis 120 m angeben und die Einheit prüfen.".into())
            }
        };
        let (links, gesamt) = match text.split_once('=') {
            Some((a, b)) => (a, Some(zahl(b)?)),
            None => (text, None),
        };
        let a = links.split('+').map(str::trim).collect::<Vec<_>>();
        let n = self.anzahl(k);
        if a.len() != n {
            return Err(if n == 1 {
                "Genau ein Maß angeben.".to_string()
            } else {
                format!("{n} Teilmaße eingeben und mit + trennen.")
            });
        }
        let mut offen = None;
        let mut werte = Vec::new();
        for (i, s) in a.iter().enumerate() {
            if *s == "?" {
                if offen.replace(i).is_some() {
                    return Err(
                        "Höchstens ein Teilmaß lässt sich aus dem Gesamtmaß berechnen.".into(),
                    );
                }
                werte.push(0.);
            } else {
                werte.push(zahl(s)?);
            }
        }
        let summe = werte.iter().sum::<f64>();
        if let Some(i) = offen {
            let differenz = gesamt.ok_or("Hinter = das Gesamtmaß ergänzen.")? - summe;
            if differenz < 0.001 {
                return Err("Das Gesamtmaß muss größer sein als die bekannten Teile.".into());
            }
            werte[i] = differenz;
        } else if gesamt.is_some_and(|g| (g - summe).abs() > 1e-7) {
            return Err(format!(
                "Die Teilmaße ergeben {} {einheit}. Das Gesamtmaß stimmt damit nicht überein.",
                dezimal(summe / mal)
            ));
        }
        if werte.iter().sum::<f64>() > 120.0000001 {
            return Err("Gesamtlänge bis 120 m eingeben.".into());
        }
        Ok(werte)
    }

    /// Die Stützstellen auf derselben Achse bilden einen Bezug, auch wenn
    /// zwischen zwei Wandstücken ein Rücksprung liegt.
    fn aufbauen(s: &Sketch) -> R<Self> {
        if s.locked {
            return Err("Zuerst die Fixierung der Außenkontur lösen.".into());
        }
        if !s.lines.luecken.is_empty() {
            return Err("Unklare Öffnungen zuerst zuordnen.".into());
        }
        let n = s.lines.ring.len();
        if !(4..=32).contains(&n) || n % 2 != 0 {
            return Err("Die Maßkette braucht einen Umriss mit abwechselnd waagrechten und senkrechten Wänden.".into());
        }
        let skaliert = !s.reference.is_empty()
            || s.length != 0.
            || !s.kontrollpunkte.is_empty()
            || s.querlaenge != 0.;
        if skaliert {
            s.placement()?;
        }
        let z = &s.lines.ring;
        crate::platte::pruefe(&z.iter().map(|&q| point(q)).collect::<Vec<_>>())?;
        let punkte = z
            .iter()
            .map(|&q| s.vektor([z[0], q]))
            .collect::<R<Vec<_>>>()?;
        let mut richtungen = Vec::new();
        for i in 0..n {
            let a = punkte[i];
            let b = punkte[(i + 1) % n];
            let dx = (a[0] - b[0]).abs();
            let dy = (a[1] - b[1]).abs();
            if dx.min(dy) > dx.max(dy) * 0.20 || dx.max(dy) < 2. {
                return Err(format!("Wand {} ist schräg oder zu kurz. Für eine Maßkette den Verlauf parallel zu den Blatträndern zeichnen.",i+1));
            }
            richtungen.push(usize::from(dx > dy));
        }
        if (0..n).any(|i| richtungen[i] == richtungen[(i + 1) % n]) {
            return Err("Überzählige Ecken auf geraden Wänden entfernen. Jeder Eckpunkt soll einen Richtungswechsel bezeichnen.".into());
        }
        let mut achsen: [Vec<f64>; 2] = [Vec::new(), Vec::new()];
        let mut knoten = vec![[usize::MAX; 2]; n];
        for k in 0..2 {
            let mut gruppen = (0..n)
                .filter(|&i| richtungen[i] == k)
                .map(|i| (0.5 * (punkte[i][k] + punkte[(i + 1) % n][k]), i))
                .collect::<Vec<_>>();
            gruppen.sort_by(|a, b| a.0.total_cmp(&b.0));
            let toleranz = ((gruppen.last().unwrap().0 - gruppen[0].0) * 0.012).max(0.5);
            for (ort, i) in gruppen {
                if achsen[k].last().is_none_or(|&v| ort - v > toleranz) {
                    achsen[k].push(ort);
                }
                let letzte = achsen[k].len() - 1;
                knoten[i][k] = letzte;
                knoten[(i + 1) % n][k] = letzte;
            }
            if achsen[k].len() < 2 || knoten.iter().any(|q| q[k] >= achsen[k].len()) {
                return Err("Die Eckpunkte ergeben keine geschlossene Maßkette.".into());
            }
        }
        if (0..n).any(|i| knoten[i] == knoten[(i + 1) % n]) {
            return Err(
                "Zu wenig Abstand zwischen zwei Eckpunkten. Versprung genauer zeichnen.".into(),
            );
        }
        Ok(Self {
            achsen,
            knoten,
            skaliert,
        })
    }
}
pub(in crate::entwurf) fn dezimal(x: f64) -> String {
    format!("{x:.4}")
        .trim_end_matches('0')
        .trim_end_matches('.')
        .replace('.', ",")
}
fn umlegen(knoten: &[f64], werte: &[f64], x: f64) -> f64 {
    let b = knoten
        .partition_point(|&a| a < x)
        .clamp(1, knoten.len() - 1);
    let t = (x - knoten[b - 1]) / (knoten[b] - knoten[b - 1]);
    werte[b - 1] + (werte[b] - werte[b - 1]) * t
}
impl Sketch {
    pub(in crate::entwurf) fn masskette(&self) -> R<Kette> {
        Kette::aufbauen(self)
    }
    pub(in crate::entwurf) fn bemassen(&self, anstieg: [&str; 2], einheit: &str) -> R<Self> {
        let k = self.masskette()?;
        let werte = [
            k.lesen(0, anstieg[0], einheit)
                .map_err(|e| format!("Breite · {e}"))?,
            k.lesen(1, anstieg[1], einheit)
                .map_err(|e| format!("Tiefe · {e}"))?,
        ];
        let mut neu = self.clone();
        let anfang = self.lines.ring[0];
        let mut meter = [vec![0.], vec![0.]];
        for achse in 0..2 {
            for &wert in &werte[achse] {
                let summe = meter[achse].last().unwrap() + wert;
                meter[achse].push(summe);
            }
        }
        // Ohne bisherigen Bezug stammen beide Gesamtmaße aus der Eingabe.
        // Bestehende Bezugsstrecken und bestätigte Querkorrekturen bleiben.
        if !k.skaliert {
            let links = anfang[0] + k.achsen[0][0];
            let oben = anfang[1] + k.achsen[1][0];
            let rechts = anfang[0] + k.achsen[0].last().unwrap();
            let unten = anfang[1] + k.achsen[1].last().unwrap();
            neu.length = *meter[0].last().unwrap();
            neu.reference = vec![[links, oben], [rechts, oben]];
            neu.querlaenge = *meter[1].last().unwrap();
            neu.kontrollpunkte = vec![[links, oben], [links, unten]];
            neu.wahl = Some(Wahl::QuerAnpassen);
        }
        let v = neu.placement()?;
        let (sin, cos) = self.angle.to_radians().sin_cos();
        let erster = k.knoten[0];
        let bild = |x: f64, y: f64| {
            let (dx, dy) = (x - meter[0][erster[0]], y - meter[1][erster[1]]);
            v.bildpunkt(point(self.shift) + Pt::new(cos * dx - sin * dy, sin * dx + cos * dy))
        };
        let abbilden = |p| -> R<XY> {
            let [x, y] = self.vektor([anfang, p])?;
            Ok(bild(
                umlegen(&k.achsen[0], &meter[0], x),
                umlegen(&k.achsen[1], &meter[1], y),
            ))
        };
        neu.lines.ring = k
            .knoten
            .iter()
            .map(|&[i, j]| bild(meter[0][i], meter[1][j]))
            .collect();
        neu.lines.ring[0] = anfang;
        for (p, _) in &mut neu.labels {
            *p = abbilden(*p)?;
        }
        let alt = self.lines.edges().collect::<Vec<_>>();
        let n = self.lines.ring.len();
        let mut punkte = Vec::new();
        for (i, p) in self.lines.inside.iter().flatten().copied().enumerate() {
            let q = if let Some(j) = self.lines.ring.iter().position(|&a| dist(a, p) < 1e-5) {
                neu.lines.ring[j]
            } else {
                // Behalte den Anteil zwischen den beiden Enden einer
                // Bezugswand. Auch ein T-Anschluss folgt deren Verlegung.
                if let Some((j, t)) = alt.iter().enumerate().find_map(|(j, &e)| {
                    if j == n + i / 2 {
                        return None;
                    }
                    let (a, t) = project(e, p);
                    (dist(a, p) < 1e-5 && t > 1e-6 && t < 1. - 1e-6).then_some((j, t))
                }) {
                    punkte.push((i, j, t));
                }
                abbilden(p)?
            };
            neu.lines.inside[i / 2][i % 2] = q;
        }
        for _ in 0..=neu.lines.inside.len() {
            let kanten = neu.lines.edges().collect::<Vec<_>>();
            let mut anders = false;
            for &(i, j, t) in &punkte {
                let [a, b] = kanten[j];
                let p = &mut neu.lines.inside[i / 2][i % 2];
                let ziel = [a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1])];
                anders |= dist(*p, ziel) > 1e-7;
                *p = ziel;
            }
            if !anders {
                break;
            }
        }
        let kanten = neu.lines.edges().collect::<Vec<_>>();
        for &(i, j, _) in &punkte {
            let p = neu.lines.inside[i / 2][i % 2];
            if dist(p, project(kanten[j], p).0) > 1e-5 {
                return Err(
                    "Innenanschlüsse sind nicht eindeutig. Wände einzeln nachführen.".into(),
                );
            }
        }
        for (i, _, pixel, _) in &mut neu.lines.cuts {
            let &wand = alt.get(*i).ok_or("Öffnung ohne Wand.")?;
            let vorher = if k.skaliert {
                self.wandmass(wand)?
            } else {
                v.world(wand[0]).dist(v.world(wand[1])) / dist(wand[0], wand[1])
            };
            let [a, b] = kanten[*i];
            *pixel *= vorher * dist(a, b) / v.world(a).dist(v.world(b));
        }
        let (_, raeume) = neu.grundriss(&v)?;
        if let Ok((_, vorher)) = self.grundriss(&v) {
            if raeume.len() != vorher.len() {
                return Err("Die Aufteilung würde sich ändern. Innenwände prüfen.".into());
            }
        }
        Ok(neu)
    }
}

impl Kette {
    /// Position der Maßhilfslinien im Originalbild. Bei einer schiefen
    /// Handskizze liegt jede Marke zwischen den beteiligten Eckpunkten.
    pub(in crate::entwurf) fn marken(&self, ring: &[XY], k: usize) -> Vec<f64> {
        let mut x = vec![(0., 0usize); self.achsen[k].len()];
        for (i, p) in self.knoten.iter().zip(ring) {
            x[i[k]].0 += p[k];
            x[i[k]].1 += 1;
        }
        x.into_iter()
            .map(|(summe, n)| summe / n.max(1) as f64)
            .collect()
    }
}
impl Sketch {
    pub(in crate::entwurf) fn masskettenflaeche(&self) -> R<(usize, f64)> {
        let (_, r) = self.grundriss(&self.placement()?)?;
        Ok((r.len(), r.iter().map(|r| r.flaeche).sum()))
    }
}
