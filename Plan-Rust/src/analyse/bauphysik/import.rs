//! Study import is a preview until the user accepts individual groups. No
//! file links from the imported study are followed by the PLAN workspace.
use super::daten::Daten;
use bp::study::Study;
use eframe::egui::Ui;
use std::collections::BTreeSet;

#[derive(Default)]
pub(super) struct Import {
    quelle: String,
    studie: Option<Study>,
    gewaehlt: BTreeSet<String>,
    fehler: String,
}
impl Import {
    pub fn zeigen(&mut self, ui: &mut Ui, d: &mut Daten) {
        ui.heading("Vorhandene Studie");
        ui.label("Die Studie bleibt unverändert. Übernommen werden nur die ausgewählten Eingaben. Geometrie, Bauteilbindungen und Ergebnisse bleiben im aktuellen Plan.");
        if ui.button("Studie prüfen …").clicked() {
            if let Some(pfad) = rfd::FileDialog::new()
                .add_filter("KIONOV.buildingphysics", &["kionovbp"])
                .pick_file()
            {
                self.studie = None;
                self.gewaehlt.clear();
                self.fehler.clear();
                self.quelle = pfad
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned();
                match bp::store::read(&pfad, 512).and_then(|b| {
                    Study::preview_import(&b, &bp::model::Project::from_plan(&d.original)?)
                }) {
                    Ok(s) => self.studie = Some(s),
                    Err(e) => self.fehler = format!("{e:#}"),
                }
            }
        }
        if !self.fehler.is_empty() {
            ui.colored_label(crate::app::RED, &self.fehler);
        }
        let Some(s) = self.studie.as_mut() else {
            return;
        };
        ui.label(&self.quelle);
        ui.horizontal_wrapped(|ui| {
            ui.label("Aus");
            for (i, c) in s.project.cases.iter().enumerate() {
                if ui.selectable_value(&mut s.selected, i, &c.name).changed() {
                    self.gewaehlt.clear();
                }
            }
            ui.label(format!("nach {}", d.studie.case().name));
        });
        let i = d.studie.selected;
        let mut neu = d.studie.project.clone();
        let k = &mut neu.cases[i];
        let aus = s.case();
        let mut gruppe =
            |ui: &mut Ui, id: &str, name: &str, l: serde_json::Value, r: serde_json::Value| {
                if l == r {
                    return false;
                }
                let mut an = self.gewaehlt.contains(id);
                if ui.checkbox(&mut an, name).changed() {
                    if an {
                        self.gewaehlt.insert(id.into());
                    } else {
                        self.gewaehlt.remove(id);
                    }
                }
                ui.push_id(id, |ui| {
                    ui.collapsing("Unterschiede", |ui| {
                        ui.strong("Plan");
                        ui.monospace(serde_json::to_string_pretty(&l).unwrap_or_default());
                        ui.strong("Studie");
                        ui.monospace(serde_json::to_string_pretty(&r).unwrap_or_default());
                    });
                });
                an
            };
        use serde_json::json;
        macro_rules! feld {
            ($name:literal,$key:ident) => {
                if gruppe(ui, stringify!($key), $name, json!(k.$key), json!(aus.$key)) {
                    k.$key = aus.$key.clone();
                }
            };
        }
        let mut gutachten = None;
        for (index, f) in s.dossiers.iter().enumerate() {
            let mut f = f.clone();
            f.runs.clear();
            f.scenarios.clear();
            if f.assembly.validate().is_err() {
                ui.label(format!("{} · Aufbau ungültig", f.title));
                continue;
            }
            let id = format!("dossier-{index}");
            if gruppe(
                ui,
                &id,
                &format!(
                    "Gutachten {} · Aufbau, Materialliste und Texte ohne Dateien oder Ergebnisse",
                    f.title
                ),
                json!(d.stand.gutachten[i]),
                json!(f),
            ) {
                if gutachten.is_some() {
                    self.fehler = "Nur ein Gutachten je Variante übernehmen.".into();
                }
                gutachten = Some(json!(f));
            }
        }
        if k.section.is_none()
            && !k.assigned_walls()
            && gruppe(
                ui,
                "fabric",
                "Referenzaufbau, Wärmeschutz und Produktdaten",
                json!((&k.fabric, &k.catalogue)),
                json!((&aus.fabric, &aus.catalogue)),
            )
        {
            k.fabric = aus.fabric.clone();
            k.catalogue = aus.catalogue.clone();
        }
        feld!("Detail", detail);
        feld!("Raumnutzung", usage);
        // Preserve PLAN's explicitly protected profiles and their absence.
        let mut profile = aus.per_zone.clone();
        for id in &d.stand.schutz[i] {
            if let Some(u) = k.per_zone.get(id) {
                profile.insert(id.clone(), u.clone());
            } else {
                profile.remove(id);
            }
        }
        if gruppe(
            ui,
            "per_zone",
            "Raumprofile ohne geschützte Ausnahmen",
            json!(k.per_zone),
            json!(profile),
        ) {
            k.per_zone = profile;
        }
        feld!("Zeitschritte", energy_steps);
        feld!("Licht", optics);
        feld!("Schall", sound);
        feld!("Schallwege", sound_paths);
        feld!("Indirekte Schallwege", bypasses);
        feld!("Hindernisse und Beleuchtung", scene);
        feld!("Feuchte", moisture);
        let ersetzt_anschluesse = gruppe(ui, "bridges", "Wärmebrücken", json!(k.bridges), json!(aus.bridges));
        if ersetzt_anschluesse {
            k.bridges = aus.bridges.clone();
            if !d.stand.plan_psi[i].is_empty() {
                ui.label("Die Studie ersetzt die Wärmebrückenwerte und trennt in dieser Variante die Verknüpfungen zur Gebäudehülle.");
            }
        }
        feld!("Anschlussfeuchte", ham_details);
        feld!("KlimaHaus-Monatsbilanz", kh);
        if let Some(mut cfg) = aus.kh_static.clone() {
            let alt = k.kh_static.clone().unwrap_or_default();
            cfg.example = alt.example;
            cfg.reference = alt.reference;
            cfg.audit.evidence = alt.audit.evidence;
            cfg.cad = alt.cad;
            cfg.application.form = alt.application.form;
            if gruppe(
                ui,
                "kh_static",
                "KlimaHaus-Eingaben ohne externe Belege",
                json!(k.kh_static),
                json!(cfg),
            ) {
                k.kh_static = Some(cfg);
            }
        }
        if gruppe(
            ui,
            "wetter",
            "Standort und Wetter für beide Varianten",
            json!([neu.site, neu.weather.source, neu.weather.digest]),
            json!([
                s.project.site,
                s.project.weather.source,
                s.project.weather.digest
            ]),
        ) {
            neu.site = s.project.site.clone();
            neu.weather = s.project.weather.clone();
            neu.weather_site = s.project.weather_site.clone();
        }
        if ui
            .add_enabled(
                !self.gewaehlt.is_empty()
                    && self
                        .gewaehlt
                        .iter()
                        .filter(|x| x.starts_with("dossier-"))
                        .count()
                        <= 1,
                eframe::egui::Button::new("In den Entwurf übernehmen"),
            )
            .clicked()
        {
            if let Err(e) = neu.validate() {
                self.fehler = e.to_string();
                return;
            }
            let bisher = d.stand.herkunft(i);
            if ersetzt_anschluesse {
                d.stand.plan_psi[i].clear();
            } else {
                d.planwerte.abgleichen(&mut neu.cases[i], &mut d.stand.plan_psi[i], &mut d.hinweise);
            }
            if let Some(q) = gutachten {
                d.stand.glaser[i] = Some(
                    json!({"klima":q["assembly"]["climate"],"monat":q["assembly"]["month"],"rippe":false}),
                );
                d.stand.gutachten[i] = Some(q);
            }
            d.studie.project = neu;
            d.stand.quelle[i] = self.quelle.clone();
            d.stand.ausgabe[i] = format!("{} · {}", s.case().model.revision, s.case().name);
            d.stand.annahme[i] = true;
            d.quellwechsel(i, bisher);
            self.gewaehlt.clear();
            self.studie = None;
        }
    }
}
