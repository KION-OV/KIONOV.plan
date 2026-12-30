//! ENT-03 · Ein zweites, unabhängiges Maß prüft die Richtung quer zum ersten.
//! Eine Korrektur ändert erst nach Auswahl den Quermaßstab des gesamten
//! Entwurfs. Die Bildpunkte und die ursprüngliche Skizze bleiben unverändert.
use super::{linien::dist, skizze::Sketch, R, XY};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub(super) enum Wahl {
    NurBezug,
    QuerAnpassen,
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub(super) struct Abgleich {
    pub bezug: [XY; 2],
    pub kontrolle: [XY; 2],
    pub laenge: f64,
    pub wahl: Wahl,
}

fn differenz([a, b]: [XY; 2]) -> XY {
    [b[0] - a[0], b[1] - a[1]]
}

impl Abgleich {
    pub fn skizze(&self, mass: f64) -> f64 {
        dist(self.kontrolle[0], self.kontrolle[1]) * mass
    }
    pub fn pruefen(&self, mass: f64) -> R<()> {
        if self
            .bezug
            .iter()
            .chain(&self.kontrolle)
            .flatten()
            .any(|x| !(0.0..=1440.).contains(x))
            || !(0.01..=500.).contains(&self.laenge)
            || dist(self.kontrolle[0], self.kontrolle[1]) < 5.
            || dist(self.bezug[0], self.bezug[1]) < 5.
            || !mass.is_finite()
            || mass <= 0.
        {
            return Err(
                "Für das Kontrollmaß zwei gut getrennte Punkte und eine Länge in Metern angeben."
                    .into(),
            );
        }
        if self.wahl == Wahl::QuerAnpassen {
            self.streckung(mass)?;
        }
        Ok(())
    }
    fn normale(&self) -> XY {
        let [x, y] = differenz(self.bezug);
        let b = x.hypot(y);
        [-y / b, x / b]
    }
    /// Die Komponente in Richtung des Bezugs bleibt erhalten. Damit gilt
    /// für die zweite Strecke L² = längs² + (Faktor · quer)².
    fn komponenten(&self, mass: f64) -> (f64, f64) {
        let [nx, ny] = self.normale();
        let [x, y] = differenz(self.kontrolle);
        let laengs = mass * (ny * x - nx * y);
        let quer = mass * (nx * x + ny * y);
        (
            quer,
            ((self.laenge - laengs) * (self.laenge + laengs)).sqrt() / quer.abs(),
        )
    }
    pub fn streckung(&self, mass: f64) -> R<f64> {
        let (quer, faktor) = self.komponenten(mass);
        if quer.abs() < 0.5 * self.skizze(mass) {
            return Err("Das Kontrollmaß verläuft fast parallel zum Bezug. Wählen Sie eine Strecke quer dazu.".into());
        }
        if !(0.2..=5.).contains(&faktor) {
            return Err("Die zwei Maße ergeben eine zu starke Verzerrung. Punkte, Einheiten und Bildausschnitt prüfen.".into());
        }
        Ok(faktor)
    }
    pub fn transform(&self, mass: f64, p: XY, umkehr: bool) -> XY {
        if self.wahl == Wahl::NurBezug {
            return p;
        }
        // Aufruf nach pruefen() im Entwurf oder beim Einlesen der Vorlage.
        let (_, f) = self.komponenten(mass);
        let [x, y] = self.normale();
        let d = (if umkehr { f.recip() } else { f }) - 1.;
        let q = (p[0] * x + p[1] * y) * d;
        [p[0] + x * q, p[1] + y * q]
    }
    pub fn hinweis(&self, mass: f64) -> String {
        let roh = self.skizze(mass);
        let text = match self.wahl {
            Wahl::NurBezug => "Bezug beibehalten",
            Wahl::QuerAnpassen => "Querrichtung angepasst",
        };
        format!(
            "{text} · {:.3} m aus dem Bild, {:.3} m vorgegeben",
            roh, self.laenge
        )
    }
}

impl Sketch {
    pub fn vergleich(&self, wahl: Wahl) -> R<Abgleich> {
        let mass = self.scale()?;
        let abgleich = Abgleich {
            bezug: self
                .reference
                .as_slice()
                .try_into()
                .map_err(|_| "Zuerst das Bezugsmaß setzen.")?,
            kontrolle: self
                .kontrollpunkte
                .as_slice()
                .try_into()
                .map_err(|_| "Zwei Punkte für das Kontrollmaß setzen.")?,
            laenge: self.querlaenge,
            wahl,
        };
        abgleich.pruefen(mass)?;
        Ok(abgleich)
    }
    pub fn abgleich(&self) -> R<Option<Abgleich>> {
        if self.kontrollpunkte.is_empty() && self.querlaenge == 0. {
            return Ok(None);
        }
        let wahl = self
            .wahl
            .ok_or("Kontrollmaß prüfen. Bezugsmaß beibehalten oder Querrichtung anpassen.")?;
        Ok(Some(self.vergleich(wahl)?))
    }
    /// Bildvektor nach Queranpassung, vor Drehung und Verschiebung.
    pub fn vektor(&self, paar: [XY; 2]) -> R<XY> {
        let p = differenz(paar);
        Ok(if let Some(k) = self.abgleich()? {
            k.transform(self.scale()?, p, false)
        } else {
            p
        })
    }
    pub fn wandmass(&self, paar: [XY; 2]) -> R<f64> {
        let laenge = dist(paar[0], paar[1]);
        if !laenge.is_finite() || laenge <= 1e-8 {
            return Err("Die Wand hat keine Länge.".into());
        }
        let [x, y] = self.vektor(paar)?;
        Ok(x.hypot(y) * self.scale()? / laenge)
    }
}
