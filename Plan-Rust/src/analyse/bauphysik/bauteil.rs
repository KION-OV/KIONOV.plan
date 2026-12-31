//! The solver accepts paths. Project inputs only contain CSV content and source
//! names. Reopening a project must never read a path supplied by another user.
use super::daten::Paket;
use bp::{
    engine::Cancel,
    expertise::{dynamic, Assembly, Scenario},
    model::Case,
    store,
};
use eframe::egui::{DragValue, Ui};
use serde::{Deserialize, Serialize};
use std::{fs, path::PathBuf};
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
pub(super) struct Klima {
    aussen: Option<Paket>,
    innen: Option<Paket>,
    quelle: [String; 2],
    daten: Option<serde_json::Value>,
    kontrolle: Option<usize>,
}
impl Klima {
    pub(super) fn prueffall(w: &bp::weather::Weather) -> Result<Self, String> {
        let hours = 24;
        let csv = String::from_utf8(w.csv(0, hours).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
        let mut innen = String::from(
            "time_utc,temperature_c,rh_pct,rain_mm,wind_ms,wind_from_deg,ghi_wm2,dni_wm2,dhi_wm2\n",
        );
        for h in w.hours.iter().take(hours) {
            innen.push_str(&format!("{},20,50,0,0,0,0,0,0\n", h.time.to_rfc3339()));
        }
        let s = Scenario {
            hours,
            ..Scenario::default()
        };
        Ok(Self {
            aussen: Some(Paket::neu(&csv)?),
            innen: Some(Paket::neu(&innen)?),
            quelle: [
                "Synthetischer Wintertag".into(),
                "Konstant 20 °C und 50 %".into(),
            ],
            daten: Some(serde_json::json!(s)),
            kontrolle: None,
        })
    }
    pub fn formular(&mut self, ui: &mut Ui, fehler: &mut String, lat: f64, lon: f64) {
        ui.heading("Dynamische Bauteiluntersuchung");
        ui.label("Außen- und Innenklima mit denselben Stundenenden in UTC. Beide CSV-Dateien benötigen time_utc, temperature_c, rh_pct, rain_mm, wind_ms und wind_from_deg. In Innenräumen ohne Wind und Regen jeweils 0 eintragen.");
        for (i, (titel, datei)) in [
            ("Außenklima", &mut self.aussen),
            ("Innenklima", &mut self.innen),
        ]
        .into_iter()
        .enumerate()
        {
            if ui.button(format!("{titel} einlesen …")).clicked() {
                if let Some(pfad) = rfd::FileDialog::new()
                    .add_filter("Stundenwerte", &["csv"])
                    .pick_file()
                {
                    let lesen = || {
                        let bytes = store::read(&pfad, 48).map_err(|e| e.to_string())?;
                        let csv = std::str::from_utf8(&bytes).map_err(|e| e.to_string())?;
                        Paket::neu(&csv)
                    };
                    match lesen() {
                        Ok(d) => {
                            *datei = Some(d);
                            self.quelle[i] = pfad
                                .file_name()
                                .unwrap_or_default()
                                .to_string_lossy()
                                .into_owned();
                            fehler.clear();
                        }
                        Err(e) => *fehler = e,
                    }
                }
            }
            if let Some(p) = datei {
                ui.label(format!("{} · {}", self.quelle[i], p.sha256));
            }
        }
        let mut s: Scenario = self
            .daten
            .clone()
            .and_then(|v| serde_json::from_value(v).ok())
            .unwrap_or_else(|| Scenario {
                lat,
                lon,
                ..Default::default()
            });
        s.weather.clear();
        s.inside.clear();
        ui.horizontal(|ui| {
            ui.label("Szenario");
            ui.text_edit_singleline(&mut s.name);
            ui.add(DragValue::new(&mut s.hours).range(1..=440000).suffix(" h"));
        });
        for (t, v) in [
            ("Neigung [°]", &mut s.tilt),
            ("Azimut [°]", &mut s.azimuth),
            ("Absorption", &mut s.absorption),
            ("Emissionsgrad", &mut s.emissivity),
            ("Breite [°]", &mut s.lat),
            ("Länge [°]", &mut s.lon),
            ("Schlagregenfaktor", &mut s.rain),
        ] {
            ui.horizontal(|ui| {
                ui.label(t);
                ui.add(DragValue::new(v).speed(0.01));
            });
        }
        let mut an = s.equivalent_h.is_some();
        if ui
            .checkbox(&mut an, "Äquivalenten Wärmeübergang vorgeben")
            .changed()
        {
            s.equivalent_h = an.then_some(0.);
        }
        if let Some(h) = &mut s.equivalent_h {
            ui.add(DragValue::new(h).speed(0.01).suffix(" W/(m²K)"));
        }
        ui.checkbox(&mut s.bilateral, "Netz beidseitig verfeinern");
        ui.checkbox(&mut s.adaptive, "Adaptive Zeitschritte");
        ui.checkbox(&mut s.sdirk2, "SDIRK2");
        let mut pruefen = self.kontrolle.is_some();
        if ui
            .checkbox(&mut pruefen, "Netz- und Zeitschrittvergleich")
            .changed()
        {
            self.kontrolle = pruefen.then_some(s.hours);
        }
        if let Some(h) = &mut self.kontrolle {
            ui.add(DragValue::new(h).range(1..=s.hours.max(1)).suffix(" h"));
        }
        self.daten = Some(serde_json::json!(s));
    }
    pub fn berechnen(
        &self,
        c: &Case,
        stop: &Cancel,
    ) -> Result<serde_json::Value, Box<dyn std::error::Error + Send + Sync>> {
        let mut s: Scenario =
            serde_json::from_value(self.daten.clone().ok_or("Szenario anlegen")?)?;
        let a = Assembly::from_case(c);
        let ordner = std::env::temp_dir().join(format!("KIONOV-{}", store::unique()));
        fs::create_dir(&ordner)?;
        let tmp = Dateien(ordner);
        for (name, paket, pfad) in [
            ("aussen.csv", &self.aussen, &mut s.weather),
            ("innen.csv", &self.innen, &mut s.inside),
        ] {
            stop.check()?;
            let inhalt: String = paket.as_ref().ok_or("Klimadateien fehlen")?.lesen()?;
            let path = tmp.0.join(name);
            fs::write(&path, inhalt)?;
            *pfad = path.to_str().ok_or("Lokaler Pfad")?.into();
        }
        let mut run = dynamic::solve(&a, &s, &stop.0)?;
        if let Some(h) = self.kontrolle {
            run = dynamic::check(&a, &s, run, h, &stop.0)?;
        }
        Ok(serde_json::to_value(run)?)
    }
}
struct Dateien(PathBuf);
impl Drop for Dateien {
    fn drop(&mut self) {
        for name in ["aussen.csv", "innen.csv"] {
            let _ = fs::remove_file(self.0.join(name));
        }
        let _ = fs::remove_dir(&self.0);
    }
}
