//! Der örtliche Nachweis löst kein zweites Bodenmodell. Nur ein belegter
//! gleichmäßiger Verschiebungsanteil darf zur Eigenverformung hinzukommen.
use super::*;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Geltung {
    pub quelle: String,
    pub breite: [f64; 2],
    pub laenge: [f64; 2],
    pub tiefe: [f64; 2],
    pub neigung: f64,
}
impl Geltung {
    pub(super) fn pruefen(&self, f: &Fundament, w: &Wirkung) -> R<()> {
        if leer(&self.quelle) || !self.neigung.is_finite() || self.neigung < 0. {
            return Err("Gutachten · Fundstelle und maximale Lastneigung H/N angeben.".into());
        }
        for (titel, [a, b], x) in [
            ("Breite", self.breite, f.bx.min(f.by)),
            ("Länge", self.laenge, f.bx.max(f.by)),
            ("Tiefe", self.tiefe, f.tiefe),
        ] {
            if !positiv(a) || !positiv(b) || !(a..=b).contains(&x) {
                return Err(format!("Gutachten · {titel} {x:.3} m außerhalb des belegten Bereichs {a:.3} bis {b:.3} m."));
            }
        }
        if w.h / w.n > self.neigung {
            return Err("Gutachten · Lastneigung H/N über der belegten Grenze.".into());
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Umfeld {
    pub quelle: String,
    pub nachbar: String,
    pub zusatz: f64,
    pub vergleich: f64,
    pub grenze: f64,
    pub bezug: String,
}
impl Fundament {
    pub(super) fn umfeldbezug(&self, e: &Eingabe, run: &str, f: &Fall) -> String {
        let mut a = self.clone();
        let mut fall = f.clone();
        if let Some(u) = &mut fall.umfeld {
            u.bezug.clear();
        }
        a.faelle = vec![fall];
        a.schluessel(e, run)
    }
}
impl Umfeld {
    pub(super) fn anwenden(
        &self,
        a: &Fundament,
        e: &Eingabe,
        run: &str,
        f: &Fall,
        r: &mut Value,
    ) -> R<()> {
        if !f.art.gzg() || leer(run) || self.bezug != a.umfeldbezug(e, run, f) {
            return Err("Nachbareinfluss · Geometrie, Lastfall oder Bodenangaben geändert. Werte neu zuordnen.".into());
        }
        if leer(&self.quelle)
            || leer(&self.nachbar)
            || self.nachbar.trim() == a.id.trim()
            || !positiv(self.grenze)
            || !self.zusatz.is_finite()
            || self.zusatz < 0.
            || !self.vergleich.is_finite()
            || self.vergleich < 0.
        {
            return Err("Nachbareinfluss · Quelle, anderer Vergleichspunkt, Setzungen und Differenzgrenze erforderlich. Hebung gesondert untersuchen.".into());
        }
        let max = r["settlement"]["maxMm"]
            .as_f64()
            .ok_or("Eigene Setzung fehlt.")?
            + self.zusatz;
        let mitte = r["settlement"]["centreMm"]
            .as_f64()
            .ok_or("Setzung am Bezugspunkt fehlt.")?
            + self.zusatz;
        let delta = (mitte - self.vergleich).abs();
        let eta = [max / f.s_limit, delta / self.grenze];
        if !eta.iter().all(|x| x.is_finite()) || mitte < 0. {
            return Err("Setzungsdifferenz nicht auswertbar.".into());
        }
        r["interaction"] = json!({"source":self.quelle,"other":self.nachbar,"extraMm":self.zusatz,"otherTotalMm":self.vergleich,"totalMaxMm":max,"totalCentreMm":mitte,"differenceMm":delta,"limitMm":self.grenze,"ratio":eta,"model":"uniform additional displacement only"});
        if eta.iter().any(|&x| x > 1.) {
            r["open"]
                .as_array_mut()
                .ok_or("Fallauswertung fehlt.")?
                .push(json!("Gesamtsetzung oder Setzungsdifferenz überschritten."));
        }
        Ok(())
    }
}
