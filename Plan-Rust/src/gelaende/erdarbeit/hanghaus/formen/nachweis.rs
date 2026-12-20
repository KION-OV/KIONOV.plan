//! Lokale Vorprüfung einer homogenen, unendlich ausgedehnten Böschung.
//! USACE EM 1110-2-1902, 31.10.2003, Anhang C, Gl. C-2, C-22, C-23
//! und Abb. C-16. C-27 ist der trockene Sonderfall ohne Kohäsion.
//! https://www.publications.usace.army.mil/Portals/76/Publications/EngineerManuals/EM_1110-2-1902.pdf#page=85
//! Keine Suche nach der kritischen Gleitfläche und keine normative Bemessung.
use super::{Pit, R};
use eframe::egui::{self, TextEdit, Ui};
use serde::{Deserialize, Serialize};

// Leere und teilweise ausgefüllte Eingaben bleiben beim Tippen erhalten.
// Insbesondere dürfen unbekannte Wasserdrücke nie als null eingehen.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Input {
    source: String,
    phi_deg: String,
    cohesion_kpa: String,
    weight_kn_m3: String,
    pressure_kpa: String,
    vertical_m: String,
    target: String,
}

struct Values {
    phi: f64,
    cohesion: f64,
    weight: f64,
    pressure: f64,
    depth: f64,
    target: f64,
}

struct Check {
    angle_deg: f64,
    normal: f64,
    effective: f64,
    shear: f64,
    strength: f64,
    factor: f64,
}

fn number(text: &str, name: &str) -> R<f64> {
    let raw = text.trim();
    if raw.is_empty() {
        return Err(format!("{name} fehlt."));
    }
    let invalid = || format!("{name} als Dezimalzahl ohne Tausendertrennzeichen eingeben.");
    if text.len() > 24
        || text.chars().any(char::is_control)
        || !raw
            .bytes()
            .all(|c| c.is_ascii_digit() || matches!(c, b',' | b'.'))
    {
        return Err(invalid());
    }
    let v = raw
        .replace(',', ".")
        .parse::<f64>()
        .map_err(|_| invalid())?;
    if !v.is_finite() {
        return Err(invalid());
    }
    Ok(v)
}

impl Values {
    fn check(&self, pit: &Pit) -> R<Check> {
        // m = horizontaler Lauf / Höhe = cot(beta).
        let m = pit.run;
        if !(0.1..=4.).contains(&m) {
            return Err(
                "Für senkrechte oder ungültige Flanken ist das Verfahren ungeeignet.".into(),
            );
        }
        let vertical = self.weight * self.depth;
        let shear = vertical * m / (1. + m * m);
        let normal = shear * m;
        let effective = normal - self.pressure;
        if !effective.is_finite() || effective <= 1e-12 * normal || shear <= 0. {
            return Err(format!(
                "Keine positive wirksame Normalspannung. Normalspannung {normal:.3} kPa, Porenwasserdruck {:.3} kPa. Wasser und Gleitfuge fachlich prüfen.",
                self.pressure
            ));
        }
        let strength = self.cohesion + effective * self.phi.to_radians().tan();
        let factor = strength / shear;
        if !factor.is_finite() {
            return Err("Rechenergebnis außerhalb des Zahlenbereichs.".into());
        }
        Ok(Check {
            angle_deg: 1.0_f64.atan2(m).to_degrees(),
            normal,
            effective,
            shear,
            strength,
            factor,
        })
    }
}

impl Input {
    pub(super) fn example() -> Self {
        Self {
            source: "Synthetischer Rechenfall · freie Annahmen".into(),
            phi_deg: "30".into(),
            cohesion_kpa: "3".into(),
            weight_kn_m3: "20".into(),
            pressure_kpa: "2".into(),
            vertical_m: "0,5".into(),
            target: "1,3".into(),
        }
    }

    fn values(&self) -> R<Values> {
        if self.source.trim().is_empty()
            || self.source.chars().count() > 256
            || self.source.chars().any(char::is_control)
        {
            return Err("Quelle der Kennwerte und des Vergleichsziels angeben.".into());
        }
        let v = Values {
            phi: number(&self.phi_deg, "Reibungswinkel")?,
            cohesion: number(&self.cohesion_kpa, "Kohäsion")?,
            weight: number(&self.weight_kn_m3, "Wichte")?,
            pressure: number(&self.pressure_kpa, "Porenwasserdruck")?,
            depth: number(&self.vertical_m, "Gleitfugentiefe")?,
            target: number(&self.target, "Vergleichsziel")?,
        };
        if v.phi >= 90. {
            return Err("Der Reibungswinkel muss kleiner als 90° sein.".into());
        }
        if v.weight <= 0. || v.depth <= 0. {
            return Err("Wichte und vertikale Gleitfugentiefe müssen positiv sein.".into());
        }
        if v.target < 1. {
            return Err(
                "Das Vergleichsziel darf nicht unter dem Grenzgleichgewicht 1 liegen.".into(),
            );
        }
        Ok(v)
    }

    pub(super) fn validate(&self) -> R<()> {
        self.values().map(|_| ())
    }

    pub(super) fn controls(&mut self, ui: &mut Ui) {
        ui.label("Quelle für Eingaben und Zielwert");
        ui.add(
            TextEdit::singleline(&mut self.source)
                .desired_width(ui.available_width())
                .char_limit(256)
                .hint_text("Gutachten, Seite und Lastfall"),
        );
        ui.small("Homogener Boden. Gleitfuge parallel zur Flanke. Druck an der Gleitfuge separat vorgeben.");
        for (label, field, unit) in [
            ("Reibung φ′", &mut self.phi_deg, "°"),
            ("Kohäsion c′", &mut self.cohesion_kpa, "kPa"),
            ("Wichte γ", &mut self.weight_kn_m3, "kN/m³"),
            ("Wasserdruck u", &mut self.pressure_kpa, "kPa"),
            ("Tiefe z vertikal", &mut self.vertical_m, "m"),
            ("Zielwert F", &mut self.target, ""),
        ] {
            ui.horizontal_wrapped(|ui| {
                ui.label(label);
                ui.add(
                    TextEdit::singleline(field)
                        .char_limit(24)
                        .desired_width(68.)
                        .hint_text("offen"),
                );
                if !unit.is_empty() {
                    ui.label(unit);
                }
            });
        }
    }

    pub(super) fn summary(&self) -> String {
        format!(
            "{}\nφ′ {}° · c′ {} kPa · γ {} kN/m³\nu {} kPa · z {} m · Ziel {}",
            self.source,
            self.phi_deg,
            self.cohesion_kpa,
            self.weight_kn_m3,
            self.pressure_kpa,
            self.vertical_m,
            self.target
        )
    }

    pub(super) fn show(&self, ui: &mut Ui, pit: &Pit) {
        let below = self
            .values()
            .is_ok_and(|v| v.check(pit).is_ok_and(|s| s.factor < v.target - 1e-12));
        let report = self.report(pit);
        if below {
            let mut rows = report.lines();
            ui.label(rows.next().unwrap_or_default());
            for row in rows.by_ref().take(2) {
                ui.label(
                    egui::RichText::new(row)
                        .strong()
                        .color(egui::Color32::from_rgb(157, 56, 23)),
                );
            }
            ui.label(rows.collect::<Vec<_>>().join("\n"));
        } else {
            ui.label(report);
        }
    }

    pub(super) fn report(&self, pit: &Pit) -> String {
        let prefix = "Lokale Vorprüfung · Fachnachweis offen";
        let v = match self.values() {
            Ok(v) => v,
            Err(e) => return format!("{prefix}\n{e}"),
        };
        let check = match v.check(pit) {
            Ok(s) => s,
            Err(e) => return format!("{prefix}\n{e}"),
        };
        let decision = if check.factor < v.target - 1e-12 {
            "Vergleichsziel unterschritten"
        } else if check.factor > v.target + 1e-12 {
            "Vergleichsziel überschritten"
        } else {
            "Am Vergleichsziel"
        };
        format!(
            "{prefix}\nF = {:.4} · Ziel {}\n{decision}\n\
            Neigung {:.2}° · σ {:.3} kPa\n\
            σ′ {:.3} kPa · τ {:.3} kPa\n\
            Scherfestigkeit {:.3} kPa\n\
            F = (c′ + σ′ tan φ′) / τ\n\
            USACE EM 1110-2-1902 · Anhang C\n\
            Unendliche homogene Böschung unter Eigengewicht. Nur gerade Flanken fern von Ecken, Verschneidungen und Phasenübergängen. Keine Prüfung von Schichtwechseln, Auflast, Verbau oder Gesamtstandsicherheit. Keine Freigabe.",
            check.factor,self.target,check.angle_deg,check.normal,check.effective,check.shear,check.strength
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pit(run: f64) -> Pit {
        Pit {
            run,
            ..Default::default()
        }
    }

    #[test]
    fn trocken_ohne_kohaesion_entspricht_c27() {
        let mut i = Input::example();
        i.cohesion_kpa = "0".into();
        i.pressure_kpa = "0".into();
        i.phi_deg = "45".into();
        for m in [0.1, 0.65, 1., 2., 4.] {
            let s = i.values().unwrap().check(&pit(m)).unwrap();
            assert!((s.factor - m).abs() < 1e-10);
        }
        i.target = "1".into();
        assert!(i.report(&pit(1.)).contains("Am Vergleichsziel"));
        assert!(i.report(&pit(2.)).contains("Keine Freigabe"));
        assert!(i.report(&pit(0.65)).contains("unterschritten"));
    }

    #[test]
    fn handrechnung_mit_wasser_und_kohaesion() {
        let mut i = Input::example();
        i.phi_deg = "45".into();
        let s = i.values().unwrap().check(&pit(1.)).unwrap();
        // 45° und 10 kPa Auflast aus Eigengewicht ergeben je 5 kPa.
        assert!((s.normal - 5.).abs() < 1e-10);
        assert!((s.effective - 3.).abs() < 1e-10);
        assert!((s.shear - 5.).abs() < 1e-10);
        assert!((s.strength - 6.).abs() < 1e-10);
        assert!((s.factor - 1.2).abs() < 1e-10);
        i.pressure_kpa = "5".into();
        assert!(i.values().unwrap().check(&pit(1.)).is_err());
        assert!(!i.report(&pit(1.)).contains("F ="));
        i.pressure_kpa = "6".into();
        assert!(i.values().unwrap().check(&pit(1.)).is_err());
    }

    #[test]
    fn offene_eingaben_und_ausserhalb_des_modells() {
        assert!(Input::default().validate().is_err());
        let mut i = Input::example();
        let json = serde_json::to_string(&i).unwrap();
        assert_eq!(i, serde_json::from_str::<Input>(&json).unwrap());
        for v in [0., f64::NAN, -1., 5.] {
            assert!(i.values().unwrap().check(&pit(v)).is_err());
        }
        for u in ["", "-2", "NaN", "inf", "1.000,25"] {
            i.pressure_kpa = u.into();
            assert!(i.validate().is_err());
            assert!(i.report(&pit(1.)).contains("offen"));
        }
        i = Input::example();
        i.phi_deg = "90".into();
        assert!(i.validate().is_err());
        i = Input::example();
        i.vertical_m = "0".into();
        assert!(i.validate().is_err());
        i = Input::example();
        i.target = "0,9".into();
        assert!(i.validate().is_err());
    }
}
