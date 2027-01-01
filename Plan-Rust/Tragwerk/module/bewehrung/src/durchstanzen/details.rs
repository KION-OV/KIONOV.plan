//! Einzelstütze. Widerstände und Verankerung aus der belegten Detailrechnung
//! des Projekts. Die Bestätigung bindet sie an genau diese Lagen und Lasten.
use super::*;
use sicht::{explizit, text, zahl};

pub(super) const KOLLISION: &str = "Durchstanzbügel mit der verlegten Flächenbewehrung abgleichen.";
const LAGEN: [&str; 4] = ["oben X", "oben Y", "unten X", "unten Y"];

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Details {
    pub quelle: String,
    pub rand: String,
    pub national: String,
    pub buegel: String,
    pub quer_y: Option<bool>,
    #[serde(default)]
    pub stuetzabstand_m: [f64; 2],
    pub minimum: [Option<f64>; 4],
    pub widerstand: [f64; 4],
    pub erforderlich: [f64; 2],
    pub verfuegbar: [f64; 2],
}

impl Ergebnis {
    pub(super) fn wert(&mut self, eta: f64, fall: &str, grund: String) -> R<()> {
        ok(
            eta.is_finite() && eta >= 0.,
            "Ungültige Ausnutzung am Stützenkopf.",
        )?;
        if self.spitze.as_ref().is_none_or(|x| eta > x.0) {
            self.spitze = Some((eta, fall.into(), grund));
        }
        Ok(())
    }
    pub(super) fn details(&mut self, s: &Stuetze, k: &Kontext) -> R<()> {
        let n = &s.name;
        let Some(d) = &s.nachweis else {
            self.offen.push(format!("{n} · Mindestmomente, Verankerung, Abreißbewehrung und konstruktive Details mit Beleg ergänzen."));
            return Ok(());
        };
        if !beleg(&d.quelle)
            || !beleg(&d.rand)
            || !beleg(&d.national)
            || (!s.reihen.is_empty() && !beleg(&d.buegel))
        {
            self.offen.push(format!("{n} · Belege für nationale Grenzen, Stützstreifen, Verankerung, Zulagen oder Bügel fehlen."));
            return Ok(());
        }
        self.zeilen.push(format!(
            "{n} · {} · {} · {} · {}",
            k.land, d.national, d.quelle, d.rand
        ));
        if s.reihen.is_empty() {
            self.zeilen.push(format!(
                "{n} · Keine Bügel angesetzt. Maßgebend bleibt vRd,c."
            ));
        } else {
            self.zeilen.push(format!(
                "{n} · Bügelform und räumliche Details · {}",
                d.buegel
            ));
        }
        let de = k.land == "DE";
        if de && s.lage == "Rand" && d.quer_y.is_none() {
            self.offen.push(format!(
                "{n} · Achse mit η = 0,25 nach Bild NA.6.22.1 zuordnen."
            ));
            return Ok(());
        }
        if de {
            for (i, b) in s.breiten(d).into_iter().enumerate() {
                let achse = ["X", "Y"][i];
                match b{
                    Some(m) if m>0. && m.is_finite()=>self.zeilen.push(format!("{n} · {achse} · Verteilungsbreite {m:.3} m aus {:.3} m Stützenabstand quer zur Bemessungsrichtung (DIN EN 1992-1-1/NA:2013-04, NA.6.1.1).",d.stuetzabstand_m[1-i])),
                    Some(_)=>self.offen.push(format!("{n} · Stützenabstand quer zur Bemessungsrichtung {achse} fehlt.")),
                    None=>self.zeilen.push(format!("{n} · {achse} · Je Meter Plattenbreite.")),
                }
            }
        }
        let mut mind = [0.; 4];
        for (i, lage) in LAGEN.iter().enumerate() {
            let Some(m) = d.minimum[i].filter(|m| m.is_finite() && *m >= 0.) else {
                self.offen
                    .push(format!("{n} · Belegtes Mindestmoment {lage} fehlt."));
                continue;
            };
            mind[i] = m;
        }
        // Untergrenzen wie in der Ausgabe NA.6.54.1. Die belegte Hüllkurve
        // darf für keinen STR-Fall unter diesen Werten liegen.
        let l = s
            .lasten
            .iter()
            .max_by(|a, b| a.v.total_cmp(&b.v))
            .ok_or("Stützenkraft fehlt.")?;
        let unter = if de {
            s.faktoren(d.quer_y.unwrap_or(false)).map(|x| x * l.v)
        } else {
            [0.; 4]
        };
        if mind.iter().all(|m| *m == 0.) {
            self.offen.push(format!(
                "{n} · Vollständiger Entfall der Mindestmomente ist gesondert nachzuweisen."
            ));
        }
        for (i, lage) in LAGEN.iter().enumerate() {
            let m = mind[i];
            if m < unter[i] {
                self.fehler.push(format!(
                    "{n} · {} · {lage} · Mindestmoment {m:.3} unter {:.3} kNm/m.",
                    l.fall, unter[i]
                ));
            }
            if m == 0. {
                continue;
            }
            let r = d.widerstand[i];
            if !(r > 0. && r.is_finite()) {
                self.offen
                    .push(format!("{n} · Biegewiderstand {lage} fehlt."));
                continue;
            }
            self.zeilen.push(format!(
                "{n} · {lage} · m,min / m,Rd = {m:.3} / {r:.3} kNm/m · η {:.3}",
                m / r
            ));
            if m > r {
                self.fehler
                    .push(format!("{n} · Mindestmoment {lage} nicht gedeckt."));
            }
            self.wert(m / r, "Hülle STR", format!("{n} · Mindestmoment {lage}"))?;
        }
        for (i, lage) in LAGEN[..2].iter().enumerate() {
            let (soll, ist) = (d.erforderlich[i], d.verfuegbar[i]);
            if !(soll > 0. && ist > 0. && soll.is_finite() && ist.is_finite()) {
                self.offen
                    .push(format!("{n} · Verankerungslängen {lage} ergänzen."));
                continue;
            }
            self.zeilen.push(format!("{n} · {lage} · Verankerung erforderlich / verfügbar = {soll:.1} / {ist:.1} mm · η {:.3}",soll/ist));
            if soll > ist {
                self.fehler
                    .push(format!("{n} · Verankerung {lage} zu kurz."));
            }
            self.wert(soll / ist, "Hülle STR", format!("{n} · Verankerung {lage}"))?;
        }
        Ok(())
    }
    /// Senkrechte Schenkel über die gesamte Höhe projizieren. Damit wird
    /// keine nicht modellierte Form von Haken oder Bögen unterstellt.
    pub(crate) fn kollisionen(&mut self, staebe: &[(P, P, f64, usize)]) {
        if self.schenkel.is_empty() {
            return;
        }
        if staebe.is_empty() || self.schenkel.len().saturating_mul(staebe.len()) > 10_000_000 {
            self.offen
                .push("Stabdaten fehlen oder zu viele Stabpaare für die Kollisionsprüfung.".into());
            return;
        }
        let mut min = f64::INFINITY;
        let mut kritisch = String::new();
        for &(i, p, phi) in &self.schenkel {
            for &(a, b, d, pos) in staebe {
                let v = [b[0] - a[0], b[1] - a[1]];
                let ll = v[0] * v[0] + v[1] * v[1];
                let t = if ll == 0. {
                    0.
                } else {
                    (((p[0] - a[0]) * v[0] + (p[1] - a[1]) * v[1]) / ll).clamp(0., 1.)
                };
                let frei = (p[0] - a[0] - t * v[0]).hypot(p[1] - a[1] - t * v[1]) - (d + phi) / 2.;
                if !frei.is_finite() {
                    return;
                }
                if frei < min {
                    min = frei;
                    kritisch = format!(
                        "{} · Schenkel bei {:.1}/{:.1} mm · Position {pos}",
                        self.bilder[i].name, p[0], p[1]
                    );
                }
            }
        }
        self.offen.retain(|x| x != KOLLISION);
        self.zeilen.push(format!("{kritisch} · Kleinster lichter Abstand in der Projektion {min:.3} mm. Haken und Biegeradien laut Detailbeleg."));
        if min <= 0. {
            self.fehler.push(format!(
                "{kritisch} · Bügel berührt oder schneidet die Bewehrung."
            ));
        }
    }
}
impl Stuetze {
    fn breiten(&self, d: &Details) -> [Option<f64>; 2] {
        let [x, y] = d.stuetzabstand_m;
        match self.lage.as_str() {
            "Innen" => [Some(0.3 * y), Some(0.3 * x)],
            "Rand" if d.quer_y == Some(true) => [None, Some(0.15 * x)],
            "Rand" => [Some(0.15 * y), None],
            _ => [None, None],
        }
    }
    pub(super) fn faktoren(&self, quer_y: bool) -> [f64; 4] {
        match self.lage.as_str() {
            "Innen" => [0.125, 0.125, 0., 0.],
            "Rand" if quer_y => [0.125, 0.25, 0.125, 0.],
            "Rand" => [0.25, 0.125, 0., 0.125],
            _ => [0.5; 4],
        }
    }
}
pub(super) fn zeigen(ui: &mut egui::Ui, s: &mut Stuetze, k: &Kontext) {
    ui.strong("Stützstreifen und Verankerung");
    let Some(d) = s.nachweis.as_mut() else {
        if ui.button("Detailnachweise ergänzen").clicked() {
            s.nachweis = Some(Details::default());
        }
        return;
    };
    text(
        ui,
        "Normausgabe, Nationaler Anhang, Geltungsbereich und Fundstelle",
        &mut d.national,
    );
    text(
        ui,
        "Beleg für Verteilungsbreiten, Momentenhülle aller STR-Fälle, Widerstände und Verankerung",
        &mut d.quelle,
    );
    text(
        ui,
        "Abreißbewehrung, Rand- und Öffnungszulagen oder belegter Entfall",
        &mut d.rand,
    );
    if !s.reihen.is_empty() {
        text(
            ui,
            "Bügelform, Verankerung, lichte Abstände und räumlicher Kollisionsnachweis",
            &mut d.buegel,
        );
    }
    if k.land == "DE" && s.lage != "Ecke" {
        ui.small("Stützenabstände und Achsen gemäß Bild NA.6.22.1. Für Randstützen die Achse des Moments mit η = 0,25 wählen.");
        zahl(ui, "Stützenabstand X [m]", &mut d.stuetzabstand_m[0]);
        zahl(ui, "Stützenabstand Y [m]", &mut d.stuetzabstand_m[1]);
    }
    if k.land == "DE" && s.lage == "Rand" {
        ui.horizontal_wrapped(|ui| {
            ui.label("Moment mit η = 0,25");
            ui.selectable_value(&mut d.quer_y, Some(false), "X");
            ui.selectable_value(&mut d.quer_y, Some(true), "Y");
        });
    }
    ui.label("Beträge je Meter aus der Detailrechnung für diese Lagen. Auch Null ausdrücklich angeben und begründen.");
    for (i, l) in LAGEN.iter().enumerate() {
        explizit(ui, &format!("m,min {l} [kNm/m]"), &mut d.minimum[i]);
        zahl(ui, &format!("m,Rd {l} [kNm/m]"), &mut d.widerstand[i]);
        if i < 2 {
            zahl(
                ui,
                &format!("lbd {l} erforderlich [mm]"),
                &mut d.erforderlich[i],
            );
            zahl(ui, &format!("lbd {l} verfügbar [mm]"), &mut d.verfuegbar[i]);
        }
    }
}
