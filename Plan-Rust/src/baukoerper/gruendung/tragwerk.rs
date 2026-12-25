//! STR-18 · Fundamente aus der Bemessung im Tragwerk. Lage und Sohlenhöhe
//! stehen dort im Koordinatensystem von PLAN. Den Höhenbezug wählt ein Mensch.
use super::*;

/// Lage und Maße gelten ab diesem Abstand in Metern als gleich.
const GLEICH: f64 = 1e-3;

/// Fundament, wie es die Bemessung vorgibt. Alle Längen in Metern.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Vorgabe {
    pub form: Form,
    /// Länge, Breite und Dicke in den Achsen des Fundaments.
    pub masse: [f64; 3],
    /// Mitte der Sohle.
    pub sohle: [f64; 3],
    pub grad: f64,
    /// Maße vor der Bemessung, falls es das Fundament schon gab.
    pub bisher: Option<[f64; 3]>,
}
impl Vorgabe {
    /// Oberkante des Fundaments.
    pub fn oben(&self) -> f64 {
        self.sohle[2] + self.masse[2]
    }
    /// Gleiche Form, Achse und Maße. Bei gleicher Länge und Breite passt auch
    /// die um 90° gedrehte Achse.
    fn passt(&self, f: &Footing, masse: [f64; 3]) -> bool {
        let [l, b, d] = masse;
        let gleich = |x: f64, y: f64| (x - y).abs() < GLEICH;
        let (s, c) = self.grad.to_radians().sin_cos();
        let u = f.tangent();
        let laengs = (c * u.y - s * u.x).abs() * l / 2. < GLEICH;
        let quer = (c * u.x + s * u.y).abs() * l / 2. < GLEICH && gleich(l, b);
        f.form == self.form
            && f.center().dist(Pt::new(self.sohle[0], self.sohle[1])) < GLEICH
            && gleich(f.length(), l)
            && gleich(f.width, b)
            && gleich(f.depth, d)
            && (laengs || quer)
    }
    /// Steht das Fundament so im Modell?
    pub fn vorhanden(&self, b: &Book) -> bool {
        b.volumes.footings.items.iter().any(|f| {
            f.steps.is_empty()
                && self.passt(f, self.masse)
                && f.top(b)
                    .is_ok_and(|z| (z - f.depth - self.sohle[2]).abs() < GLEICH)
        })
    }
    /// Legt das Fundament an oder ändert das bisherige. Liefert den Namen.
    pub fn einsetzen(&self, b: &mut Book, base: &Base) -> R<String> {
        let datum = base.resolve(b)?;
        let unter = datum.z - self.oben();
        if unter < -GLEICH {
            return Err(format!(
                "Die Oberkante liegt {} m über {}. Einen höheren Bezug wählen oder die Sohle prüfen.",
                format!("{:.3}", -unter).replace('.', ","),
                datum.title
            ));
        }
        let [laenge, breite, dicke] = self.masse;
        let mitte = Pt::new(self.sohle[0], self.sohle[1]);
        let set = &mut b.volumes.footings;
        let alt = self
            .bisher
            .and_then(|m| set.items.iter().position(|f| self.passt(f, m)));
        let i = match alt {
            Some(i) => {
                let f = &set.items[i];
                if f.tie.is_some() || !f.steps.is_empty() {
                    return Err(format!(
                        "{} ist an eine Wand gebunden oder abgetreppt. Im Gründungsplan ändern.",
                        f.label
                    ));
                }
                i
            }
            None => {
                let d = Pt::new(laenge / 2., 0.);
                set.add(base, self.form, mitte - d, mitte + d)?
            }
        };
        let f = &mut set.items[i];
        f.oriented(mitte, laenge, self.grad.to_radians());
        f.base = base.clone();
        f.width = breite;
        f.depth = dicke;
        f.drop = unter.max(0.);
        f.check().map_err(|e| format!("{} · {e}", f.label))?;
        let name = f.label.clone();
        set.mark(base);
        Ok(name)
    }
}
/// Mögliche Bezüge mit Namen und Höhe.
pub(crate) fn bezuege(b: &Book) -> Vec<(Base, String, f64)> {
    choices(b)
        .into_iter()
        .map(|d| (d.key, d.title, d.z))
        .collect()
}
/// Dieselben Prüfungen wie im Gründungsplan, auch auf Überschneidungen.
pub(crate) fn pruefen(d: &Doc, b: &Book) -> R<()> {
    b.volumes.validate()?;
    b.volumes.validate_levels(b)?;
    b.volumes.footings.validate(b)?;
    b.volumes.footings.verify(d, b)
}
/// Läuft in PLAN gerade eine andere Bearbeitung?
pub(crate) fn bereit(p: &crate::app::Plan) -> R<()> {
    vorgang::ready(p)
}
