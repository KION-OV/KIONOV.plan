//! The solver accepts paths. Project inputs only contain CSV content and source
//! names. Reopening a project must never read a path supplied by another user.
use super::daten::Paket;
use bp::{
    engine::Cancel,
    expertise::{dynamic, Assembly, Scenario},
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
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    weitere: Vec<Klima>,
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
        let mut erste = Self {
            aussen: Some(Paket::neu(&csv)?),
            innen: Some(Paket::neu(&innen)?),
            quelle: ["Prüfklima außen".into(), "Konstant 20 °C und 50 %".into()],
            daten: Some(serde_json::json!(s)),
            kontrolle: None,
            weitere: vec![],
        };
        let mut zweite = erste.clone();
        zweite.daten = Some(serde_json::json!(Scenario {
            name: "02".to_string(),
            tilt: 45.,
            hours,
            ..Default::default()
        }));
        erste.weitere.push(zweite);
        Ok(erste)
    }
    pub fn formular(
        &mut self,
        sp: bp::model::Lang,
        ui: &mut Ui,
        fehler: &mut String,
        lat: f64,
        lon: f64,
    ) {
        ui.heading(sp.t(
            "Dynamische Bauteiluntersuchung",
            "Analisi dinamica del componente",
        ));
        self.szenario(sp, ui, fehler, lat, lon);
        let mut entfernen = None;
        for (i, k) in self.weitere.iter_mut().enumerate() {
            ui.push_id(i, |ui| {
                ui.collapsing(
                    fachtext!(
                        sp,
                        "Szenario {} · {}",
                        "Scenario {} · {}",
                        i + 2,
                        k.daten
                            .as_ref()
                            .and_then(|v| v["name"].as_str())
                            .unwrap_or("neu")
                    ),
                    |ui| {
                        k.szenario(sp, ui, fehler, lat, lon);
                        if ui
                            .button(sp.t("Szenario entfernen", "Elimina scenario"))
                            .clicked()
                        {
                            entfernen = Some(i);
                        }
                    },
                );
            });
        }
        if let Some(i) = entfernen {
            self.weitere.remove(i);
        }
        if ui
            .button(sp.t(
                "Weiteres Szenario aus dem ersten ableiten",
                "Crea un altro scenario a partire dal primo",
            ))
            .clicked()
        {
            let mut k = Klima {
                weitere: vec![],
                ..self.clone()
            };
            if let Some(v) = &mut k.daten {
                v["name"] = format!("{:02}", self.weitere.len() + 2).into();
            }
            self.weitere.push(k);
        }
    }
    fn szenario(
        &mut self,
        sp: bp::model::Lang,
        ui: &mut Ui,
        fehler: &mut String,
        lat: f64,
        lon: f64,
    ) {
        ui.label(sp.t("Außen- und Innenklima mit denselben Stundenenden in UTC. Beide CSV-Dateien benötigen time_utc, temperature_c, rh_pct, rain_mm, wind_ms und wind_from_deg. In Innenräumen ohne Wind und Regen jeweils 0 eintragen.","Clima esterno e interno con gli stessi orari di fine intervallo in UTC. Entrambi i CSV richiedono time_utc, temperature_c, rh_pct, rain_mm, wind_ms e wind_from_deg. Negli ambienti senza vento o pioggia inserire 0 nei relativi campi."));
        for (i, (titel, datei)) in [
            (sp.t("Außenklima", "Clima esterno"), &mut self.aussen),
            (sp.t("Innenklima", "Clima interno"), &mut self.innen),
        ]
        .into_iter()
        .enumerate()
        {
            if ui
                .button(fachtext!(sp, "{titel} einlesen …", "Importa {titel} …"))
                .clicked()
            {
                if let Some(pfad) = rfd::FileDialog::new()
                    .add_filter(sp.t("Stundenwerte", "Valori orari"), &["csv"])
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
            ui.label(sp.t("Szenario", "Scenario"));
            ui.text_edit_singleline(&mut s.name);
            ui.add(DragValue::new(&mut s.hours).range(1..=440000).suffix(" h"));
        });
        for (t, v) in [
            (sp.t("Neigung [°]", "Inclinazione [°]"), &mut s.tilt),
            ("Azimut [°]", &mut s.azimuth),
            (sp.t("Absorption", "Assorbimento"), &mut s.absorption),
            (sp.t("Emissionsgrad", "Emissività"), &mut s.emissivity),
            (sp.t("Breite [°]", "Latitudine [°]"), &mut s.lat),
            (sp.t("Länge [°]", "Longitudine [°]"), &mut s.lon),
            (
                sp.t("Schlagregenfaktor", "Fattore di pioggia battente"),
                &mut s.rain,
            ),
        ] {
            ui.horizontal(|ui| {
                ui.label(t);
                ui.add(DragValue::new(v).speed(0.01));
            });
        }
        let mut an = s.equivalent_h.is_some();
        if ui
            .checkbox(
                &mut an,
                sp.t(
                    "Äquivalenten Wärmeübergang vorgeben",
                    "Imposta lo scambio termico equivalente",
                ),
            )
            .changed()
        {
            s.equivalent_h = an.then_some(0.);
        }
        if let Some(h) = &mut s.equivalent_h {
            ui.add(DragValue::new(h).speed(0.01).suffix(" W/(m²K)"));
        }
        ui.checkbox(
            &mut s.bilateral,
            sp.t(
                "Netz beidseitig verfeinern",
                "Raffina la mesh su entrambi i lati",
            ),
        );
        ui.checkbox(
            &mut s.adaptive,
            sp.t("Adaptive Zeitschritte", "Passi adattivi"),
        );
        ui.checkbox(&mut s.sdirk2, "SDIRK2");
        let mut pruefen = self.kontrolle.is_some();
        if ui
            .checkbox(
                &mut pruefen,
                sp.t(
                    "Netz- und Zeitschrittvergleich",
                    "Confronto fra mesh e passi temporali",
                ),
            )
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
        sp: bp::model::Lang,
        a: &Assembly,
        stop: &Cancel,
    ) -> Result<serde_json::Value, Box<dyn std::error::Error + Send + Sync>> {
        let mut x = self.einzeln(sp, a, stop, 0)?;
        let mut namen =
            std::collections::BTreeSet::from([x["name"].as_str().unwrap_or("").to_string()]);
        let mut weitere = vec![];
        for (i, k) in self.weitere.iter().enumerate() {
            stop.check()?;
            if !k.weitere.is_empty() {
                return Err(sp.t("Verschachteltes Szenario", "Scenario annidato").into());
            }
            let q = k.einzeln(sp, a, stop, i + 1)?;
            if q["worker"] != x["worker"]
                || !namen.insert(q["name"].as_str().unwrap_or("").to_owned())
            {
                return Err(sp
                    .t(
                        "Eindeutige Szenarien und gleichen Solver verwenden.",
                        "Utilizzare scenari distinti e lo stesso solutore.",
                    )
                    .into());
            }
            weitere.push(q);
        }
        x["weitere"] = serde_json::json!(weitere);
        Ok(x)
    }
    fn angaben(&self, sp: bp::model::Lang, i: usize) -> Result<Scenario, String> {
        let mut s: Scenario = serde_json::from_value(
            self.daten
                .clone()
                .ok_or(sp.t("Szenario anlegen", "Crea scenario"))?,
        )
        .map_err(|e| e.to_string())?;
        if s.name.trim().is_empty() {
            return Err(sp
                .t("Szenarioname fehlt.", "Nome dello scenario mancante.")
                .into());
        }
        s.weather = format!("Aussen-{:02}.csv", i + 1);
        s.inside = format!("Innen-{:02}.csv", i + 1);
        Ok(s)
    }
    fn einzeln(
        &self,
        sp: bp::model::Lang,
        a: &Assembly,
        stop: &Cancel,
        i: usize,
    ) -> Result<serde_json::Value, Box<dyn std::error::Error + Send + Sync>> {
        let mut s = self.angaben(sp, i)?;
        let ordner = std::env::temp_dir().join(format!("KIONOV-{}", store::unique()));
        fs::create_dir(&ordner)?;
        let tmp = Dateien(ordner);
        for (name, paket, pfad) in [
            ("aussen.csv", &self.aussen, &mut s.weather),
            ("innen.csv", &self.innen, &mut s.inside),
        ] {
            stop.check()?;
            let inhalt: String = paket
                .as_ref()
                .ok_or(sp.t("Klimadateien fehlen", "Mancano i file climatici"))?
                .lesen()?;
            let path = tmp.0.join(name);
            fs::write(&path, inhalt)?;
            *pfad = path
                .to_str()
                .ok_or(sp.t("Lokaler Pfad", "Percorso locale"))?
                .into();
        }
        let mut run = dynamic::solve(&a, &s, &stop.0)?;
        if let Some(h) = self.kontrolle {
            run = dynamic::check(&a, &s, run, h, &stop.0)?;
        }
        // The temporary path is not a permanent source identifier. Bind the
        // verified run to its portable CSV names and preserve both byte hashes.
        if run.key != bp::expertise::stamp(&(a, &s)) || run.sources != s.sources()? {
            return Err(sp
                .t("Klimadaten verändert.", "Dati climatici modificati.")
                .into());
        }
        run.key = bp::expertise::stamp(&(a, self.angaben(sp, i)?));
        Ok(serde_json::to_value(run)?)
    }
    pub fn bericht(
        &self,
        sp: bp::model::Lang,
        x: &serde_json::Value,
        f: &mut bp::expertise::File,
        dir: &std::path::Path,
    ) -> Result<(), String> {
        let mut values = std::iter::once(x).chain(x["weitere"].as_array().into_iter().flatten());
        for (i, k) in std::iter::once(self).chain(&self.weitere).enumerate() {
            let s = k.angaben(sp, i)?;
            let r: bp::expertise::Run = serde_json::from_value(
                values
                    .next()
                    .ok_or(sp.t("Lauf fehlt", "Calcolo mancante"))?
                    .clone(),
            )
            .map_err(|e| e.to_string())?;
            if r.key != bp::expertise::stamp(&(&f.assembly, &s))
                || r.worker != x["worker"].as_str().unwrap_or("")
                || r.climates.is_empty()
                || r.maxima.len() != r.climates.len()
            {
                return Err(sp.t("Abweichende Szenarien.", "Scenari diversi.").into());
            }
            for ((paket, name), hash) in [(&k.aussen, &s.weather), (&k.innen, &s.inside)]
                .into_iter()
                .zip(&r.sources)
            {
                let csv: String = paket
                    .as_ref()
                    .ok_or(sp.t("Klimadatei fehlt", "Manca il file climatico"))?
                    .lesen()?;
                if store::hash(csv.as_bytes()) != *hash {
                    return Err(sp
                        .t("Klimadaten abweichend", "Dati climatici diversi")
                        .into());
                }
                fs::write(dir.join(name), csv).map_err(|e| e.to_string())?;
            }
            f.scenarios.push(s);
            f.runs.push(r);
        }
        if values.next().is_some() {
            return Err(sp.t("Überzählige Szenarien", "Scenari in eccesso").into());
        }
        Ok(())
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
