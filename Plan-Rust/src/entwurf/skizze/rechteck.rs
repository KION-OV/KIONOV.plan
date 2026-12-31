//! Eine skizzierte vierseitige Kontur nach ausdrücklicher Auswahl
//! rechtwinklig ausrichten. Der Bezug zum Original und seine beiden
//! Maßstrecken bleiben erhalten. Nur die Entwurfsgeometrie ändert sich.
use super::*;

struct Bezug {
    v: Vorlage,
    ecken: [Pt; 4],
    x: Pt,
    y: Pt,
}
fn richtung(a: Pt, b: Pt) -> f64 {
    a.x * b.y - a.y * b.x
}
impl Sketch {
    fn viereck(&self) -> R<Bezug> {
        if self.locked {
            return Err("Zuerst die Fixierung der Außenkontur lösen.".into());
        }
        if !self.lines.luecken.is_empty() {
            return Err("Unklare Öffnungen zuerst zuordnen.".into());
        }
        let v = self.placement()?;
        let &[a, b, c, d] = self.lines.ring.as_slice() else {
            return Err("Vier Ecken der Reihe nach setzen.".into());
        };
        let ecken = [a, b, c, d].map(|p| v.world(p));
        crate::platte::pruefe(&ecken)?;
        let erste = ecken[1] - ecken[0];
        let seite = richtung(erste, ecken[3] - ecken[0]).signum();
        for i in 0..4 {
            let j = (i + 1) % 4;
            if richtung(ecken[j] - ecken[i], ecken[(i + 2) % 4] - ecken[j]) * seite <= 1e-7 {
                return Err("Nur ein Viereck ohne einspringende Ecke ausrichten.".into());
            }
        }
        let x = erste * (1. / ecken[0].dist(ecken[1]));
        Ok(Bezug {
            v,
            ecken,
            x,
            y: Pt::new(-x.y, x.x) * seite,
        })
    }

    pub(in crate::entwurf) fn rechteckmasse(&self) -> R<XY> {
        let Bezug {
            ecken: [a, b, c, d],
            y,
            ..
        } = self.viereck()?;
        let quer = |v: Pt| v.x * y.x + v.y * y.y;
        let mut masse = [a.dist(b), 0.5 * (quer(c - b) + quer(d - a))];
        // Eine an einer ganzen Wand gesetzte Maßstrecke hat Vorrang
        // vor der Schätzung aus den beiden gezeichneten Querwänden.
        for marke in [&self.kontrollpunkte, &self.reference] {
            let &[von, bis] = marke.as_slice() else {
                continue;
            };
            for (i, [u, v]) in self.lines.edges().take(4).enumerate() {
                if (dist(u, von) < 1e-5 && dist(v, bis) < 1e-5)
                    || (dist(v, von) < 1e-5 && dist(u, bis) < 1e-5)
                {
                    masse[i % 2] = dist(u, v) * self.wandmass([u, v])?;
                }
            }
        }
        Ok(masse)
    }

    pub(in crate::entwurf) fn rechteck(&self, masse: XY) -> R<Self> {
        if masse.iter().any(|a| !(0.30..=120.).contains(a)) {
            return Err("Beide Maße zwischen 0,30 und 120 m angeben.".into());
        }
        let Bezug { v, ecken, x, y } = self.viereck()?;
        let a = ecken[0];
        let (u, w) = (x * masse[0], y * masse[1]);
        let ziel = [a, a + u, a + u + w, a + w];
        let abbilden = crate::papierplan::Entzerrung::punktabbildung(ecken, ziel)?;
        let mut neu = self.clone();
        let punkt = |p| abbilden(v.world(p)).map(|q| v.bildpunkt(q));
        neu.lines.ring = ziel.map(|p| v.bildpunkt(p)).to_vec();
        // Den ersten Bezugspunkt auch im Bild bitgenau erhalten.
        neu.lines.ring[0] = self.lines.ring[0];
        for p in neu.lines.inside.iter_mut().flatten() {
            *p = punkt(*p)?
        }
        for (p, _) in &mut neu.labels {
            *p = punkt(*p)?
        }
        let alt = self.lines.edges().collect::<Vec<_>>();
        let kanten = neu.lines.edges().collect::<Vec<_>>();
        let mut cuts = Vec::new();
        for &(i, t, pixel, fenster) in &self.lines.cuts {
            let &[m, n] = alt.get(i).ok_or("Bezugswand der Öffnung fehlt.")?;
            let [p, q] = kanten[i];
            let mitte = abbilden(v.world(m) + (v.world(n) - v.world(m)) * t)?;
            let breite = pixel * self.wandmass([m, n])?;
            let wert = v.world(p).dist(mitte) / v.world(p).dist(v.world(q));
            cuts.push((i, wert, breite / neu.wandmass([p, q])?, fenster));
        }
        neu.lines.cuts = cuts;
        // Auch kurze Ecken, kollidierende Laibungen und die tatsächlichen
        // Innenflächen prüfen, bevor die Vorschau übernehmbar ist.
        let (_, raeume) = neu.grundriss(&v)?;
        if let Ok((_, vorher)) = self.grundriss(&v) {
            if vorher.len() != raeume.len() {
                return Err("Die Raumzahl würde sich ändern. Innenanschlüsse prüfen.".into());
            }
        }
        Ok(neu)
    }
}
