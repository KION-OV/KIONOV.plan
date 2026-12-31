//! ENT-03 · Ein gezeichneter Raum kann die lichten Innenmaße angeben.
//! Die Vorlage bleibt im selben Maßstab unter dem fertigen Modell liegen.
use super::*;

fn produkt(a: Pt, b: Pt) -> f64 {
    a.x * b.x + a.y * b.y
}
fn achse(a: Pt, b: Pt) -> R<Pt> {
    let l = a.dist(b);
    if !l.is_finite() || l < 0.001 {
        return Err("Zwei Raumecken liegen aufeinander.".into());
    }
    Ok((b - a) * (1. / l))
}

impl Sketch {
    pub(in crate::entwurf) fn wandachsen(&self, view: &Vorlage) -> R<Vec<Pt>> {
        let kontur: Vec<_> = self.lines.ring.iter().map(|&p| view.world(p)).collect();
        if !self.innen {
            return Ok(kontur);
        }
        if !self.room || !self.lines.inside.is_empty() {
            return Err(
                "Für die lichte Raumkontur nur den Einzelraum ohne Innenwände verwenden.".into(),
            );
        }
        if !(0.06..=0.8).contains(&self.widths[0]) {
            return Err("Wandstärke zwischen 6 und 80 cm wählen.".into());
        }
        crate::platte::pruefe(&kontur)?;
        let n = kontur.len();
        let flaeche = kontur
            .iter()
            .zip(kontur.iter().cycle().skip(1))
            .map(|(a, b)| a.x * b.y - a.y * b.x)
            .sum::<f64>();
        let r = self.widths[0] * 0.5 * flaeche.signum();
        let mut neu = Vec::with_capacity(n);
        for i in 0..n {
            let p = kontur[i];
            let u = achse(kontur[(i + n - 1) % n], p)?;
            let v = achse(p, kontur[(i + 1) % n])?;
            // Schnitt der um die halbe Wandstärke nach außen versetzten
            // Geraden. Das Vorzeichen gilt auch für einspringende Ecken.
            let nenner = 1. + produkt(u, v);
            if nenner < 0.03 {
                return Err(format!("Ecke {} ist zu spitz. Wandverlauf prüfen.", i + 1));
            }
            neu.push(p + Pt::new(u.y + v.y, -u.x - v.x) * (r / nenner));
        }
        crate::platte::pruefe(&neu)?;
        for i in 0..n {
            let j = (i + 1) % n;
            let u = achse(kontur[i], kontur[j])?;
            if produkt(neu[j] - neu[i], u) < 0.25 {
                return Err(format!("Die lichte Kontur lässt für Wand {} zu wenig Platz. Stärke oder Versprung prüfen.",i+1));
            }
        }
        Ok(neu)
    }
    /// Die Türmitte bezieht sich auf den gezeichneten Wandabschnitt.
    /// Bei schiefen Anschlüssen verlängert er sich ungleich an beiden Enden.
    pub(super) fn lage(
        &self,
        view: &Vorlage,
        ring: &[Pt],
        i: usize,
        [a, b]: [XY; 2],
        t: f64,
    ) -> R<(f64, f64)> {
        let (p, q) = (view.world(a), view.world(b));
        let (u, v) = if i < ring.len() {
            (ring[i], ring[(i + 1) % ring.len()])
        } else {
            (p, q)
        };
        let mitte = p + (q - p) * t;
        Ok((produkt(mitte - u, achse(u, v)?), u.dist(v)))
    }
    pub(in crate::entwurf) fn anlegen(&mut self, a: Pt, b: Pt) -> R<()> {
        let erste = self.lines.edges().next().ok_or("Erste Wand zeichnen.")?;
        let [dx, dy] = self.vektor(erste)?;
        let mut kopie = self.clone();
        kopie.angle = ((b.y - a.y).atan2(b.x - a.x) - dy.atan2(dx)).to_degrees();
        kopie.shift = [0., 0.];
        let versatz = kopie.wandachsen(&kopie.placement()?)?[0];
        self.angle = kopie.angle;
        self.shift = [a.x - versatz.x, a.y - versatz.y];
        Ok(())
    }
}
