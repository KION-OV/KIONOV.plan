//! Vergleich extern belegter Ergebnisse für genau einen Aufbau und Lauf.
//! Keine Ableitung von Grenzwerten oder einer Abbrandrate aus dem Katalog.
use super::*;
use eframe::egui::Ui;
use sicht::{text, zahl};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Nachweise {
    pub(super) quelle: String,
    pub(super) norm: String,
    pub(super) fall: String,
    // Mindestfrequenz / f1, Einheitslastdurchbiegung / Grenzwert,
    // Spitzenbeschleunigung / Grenzwert, Feuerwiderstand Soll / Ist.
    pub(super) schwingung: Option<[[f64; 2]; 3]>,
    pub(super) brand: Option<[f64; 2]>,
    bezug: String,
}
impl Nachweise {
    fn key(&self, p: &Platte, id: &str, run: &str, land: &str, region: &str) -> String {
        let mut a = p.clone();
        a.zusatz = None;
        a.stand.clear();
        let mut z = self.clone();
        z.bezug.clear();
        hash(&("BSP-Zusatz/1", id, run, land, region, a, z))
    }
    pub(super) fn rechnen(
        &self,
        p: &Platte,
        id: &str,
        run: &str,
        land: &str,
        region: &str,
    ) -> R<BTreeMap<&'static str, f64>> {
        if run.is_empty() || self.bezug != self.key(p, id, run, land, region) {
            return Err(
                "Zusatznachweise für diesen Plattenaufbau, Standort und Gebäudelauf neu zuordnen."
                    .into(),
            );
        }
        if !beleg(&self.norm) || !beleg(&self.quelle) || self.fall.trim().is_empty() {
            return Err("Ausgabe, Nationalen Anhang, Lastfälle und Quelle der externen Fachrechnung ergänzen.".into());
        }
        let mut werte = BTreeMap::new();
        let mut pruefen = |name: &'static str, [x, y]: [f64; 2]| -> R<()> {
            if !(x > 0. && y > 0. && x.is_finite() && y.is_finite() && (x / y).is_finite()) {
                return Err(format!(
                    "{name} · Rechenwert und Grenze müssen positiv und endlich sein."
                ));
            }
            werte.insert(name, x / y);
            Ok(())
        };
        if let Some([f, w, a]) = self.schwingung {
            pruefen("Mindestfrequenz / Eigenfrequenz", f)?;
            pruefen("Nachgiebigkeit / Grenze", w)?;
            pruefen("Spitzenbeschleunigung / Grenze", a)?;
        }
        if let Some(t) = self.brand {
            pruefen("Branddauer erforderlich / nachgewiesen", t)?;
        }
        if werte.is_empty() {
            return Err("Schwingung oder Brand wählen.".into());
        }
        Ok(werte)
    }
}
pub(super) fn zeigen(ui: &mut Ui, p: &mut Platte, id: &str, run: &str, land: &str, region: &str) {
    ui.collapsing("Schwingung und Brand aus externer Fachrechnung", |ui| {
        let mut aktiv = p.zusatz.is_some();
        if ui
            .checkbox(&mut aktiv, "Zusatznachweise für diesen Aufbau vergleichen")
            .changed()
        {
            p.zusatz = aktiv.then(Nachweise::default);
        }
        let Some(z) = p.zusatz.as_mut() else { return };
        text(
            ui,
            "Normausgaben, Nationaler Anhang und Geltung",
            &mut z.norm,
        );
        text(
            ui,
            "Beleg mit Massen, Lagerung, Anregung bzw. Brandseiten, Schutz und Leistungsklasse",
            &mut z.quelle,
        );
        text(ui, "Maßgebende Lastfälle und Prüforte", &mut z.fall);
        let mut s = z.schwingung.is_some();
        if ui.checkbox(&mut s, "Schwingung").changed() {
            z.schwingung = s.then_some([[0.; 2]; 3]);
        }
        let mut b = z.brand.is_some();
        if ui
            .checkbox(&mut b, "Brand bei gleicher Leistungsklasse")
            .changed()
        {
            z.brand = b.then_some([0.; 2]);
        }
        let mut paar = |a: &str, b: &str, q: &mut [f64; 2]| {
            zahl(ui, a, &mut q[0], 0.01);
            zahl(ui, b, &mut q[1], 0.01);
        };
        if let Some([f, w, a]) = &mut z.schwingung {
            paar("Minimum [Hz]", "Eigenfrequenz [Hz]", f);
            paar("Nachgiebigkeit [mm/kN]", "Grenze [mm/kN]", w);
            paar("Spitzenbeschleunigung [m/s²]", "Grenze [m/s²]", a);
        }
        if let Some(t) = &mut z.brand {
            paar("Erforderlich [min]", "Nachgewiesen [min]", t);
        }
        let z = p.zusatz.as_ref().unwrap();
        let bezug = z.key(p, id, run, land, region);
        if !run.is_empty()
            && z.bezug != bezug
            && ui
                .button("Vergleichswerte an Aufbau und Lauf binden")
                .clicked()
        {
            p.zusatz.as_mut().unwrap().bezug = bezug;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn str07_zusatz_grenzwert_und_stand() {
        let mut p = Platte::default();
        let mut z = Nachweise {
            quelle: "Test V".into(),
            norm: "Test Norm".into(),
            fall: "K1".into(),
            schwingung: Some([[8., 10.], [1., 1.], [0.2, 0.1]]),
            brand: Some([60., 60.]),
            ..Default::default()
        };
        z.bezug = z.key(&p, "D", "R", "AT", "Tirol");
        let werte = z.rechnen(&p, "D", "R", "AT", "Tirol").unwrap();
        assert_eq!(werte["Spitzenbeschleunigung / Grenze"], 2.);
        assert_eq!(werte["Mindestfrequenz / Eigenfrequenz"], 0.8);
        assert!(z.rechnen(&p, "D", "R2", "AT", "Tirol").is_err());
        p.masse = "neuer Aufbau".into();
        assert!(z.rechnen(&p, "D", "R", "AT", "Tirol").is_err());
    }
}
