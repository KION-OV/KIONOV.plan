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
        let sp = d.studie.lang;
        ui.heading(sp.t("Vorhandene Studie", "Studio esistente"));
        ui.label(sp.t("Die Studie bleibt unverändert. Übernommen werden nur die ausgewählten Eingaben. Geometrie, Bauteilbindungen und Ergebnisse bleiben im aktuellen Plan.","Lo studio rimane invariato. Si importano solo i dati scelti. Geometria, assegnazioni ai componenti e risultati restano nel piano attuale."));
        if ui
            .button(sp.t("Studie prüfen …", "Verifica studio …"))
            .clicked()
        {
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
            ui.label(sp.t("Aus", "Da"));
            for (i, c) in s.project.cases.iter().enumerate() {
                if ui.selectable_value(&mut s.selected, i, &c.name).changed() {
                    self.gewaehlt.clear();
                }
            }
            ui.label(fachtext!(sp, "nach {}", "a {}", d.studie.case().name));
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
                    ui.collapsing(sp.t("Unterschiede", "Differenze"), |ui| {
                        ui.strong(sp.t("Plan", "Piano"));
                        ui.monospace(serde_json::to_string_pretty(&l).unwrap_or_default());
                        ui.strong(sp.t("Studie", "Studio"));
                        ui.monospace(serde_json::to_string_pretty(&r).unwrap_or_default());
                    });
                });
                an
            };
        use serde_json::json;
        macro_rules! feld {
            ($name:expr,$key:ident) => {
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
                ui.label(fachtext!(
                    sp,
                    "{} · Aufbau ungültig",
                    "{} · Stratigrafia non valida",
                    f.title
                ));
                continue;
            }
            let id = format!("dossier-{index}");
            if gruppe(
                ui,
                &id,
                &fachtext!(
                    sp,
                    "Gutachten {} · Aufbau, Materialliste und Texte ohne Dateien oder Ergebnisse",
                    "Perizia {} · Stratigrafia, elenco materiali e testi senza file o risultati",
                    f.title
                ),
                json!(d.stand.gutachten[i]),
                json!(f),
            ) {
                if gutachten.is_some() {
                    self.fehler = sp
                        .t(
                            "Nur ein Gutachten je Variante übernehmen.",
                            "Importare una sola perizia per variante.",
                        )
                        .into();
                }
                gutachten = Some(json!(f));
            }
        }
        if k.section.is_none()
            && !k.assigned_walls()
            && gruppe(
                ui,
                "fabric",
                sp.t(
                    "Referenzaufbau, Wärmeschutz und Produktdaten",
                    "Stratigrafia di riferimento, isolamento termico e dati di prodotto",
                ),
                json!((&k.fabric, &k.catalogue)),
                json!((&aus.fabric, &aus.catalogue)),
            )
        {
            k.fabric = aus.fabric.clone();
            k.catalogue = aus.catalogue.clone();
        }
        feld!(sp.t("Detail", "Dettaglio"), detail);
        feld!(sp.t("Raumnutzung", "Uso del locale"), usage);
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
            sp.t(
                "Raumprofile ohne geschützte Ausnahmen",
                "Profili dei locali escluse le eccezioni protette",
            ),
            json!(k.per_zone),
            json!(profile),
        ) {
            k.per_zone = profile;
        }
        feld!(sp.t("Zeitschritte", "Passi temporali"), energy_steps);
        feld!(sp.t("Licht", "Luce"), optics);
        feld!(sp.t("Schall", "Acustica"), sound);
        feld!(sp.t("Schallwege", "Percorsi acustici"), sound_paths);
        feld!(
            sp.t("Indirekte Schallwege", "Percorsi acustici indiretti"),
            bypasses
        );
        feld!(
            sp.t("Hindernisse und Beleuchtung", "Ostacoli e illuminazione"),
            scene
        );
        feld!(sp.t("Feuchte", "Umidità"), moisture);
        let ersetzt_anschluesse = gruppe(ui, "bridges", sp.t("Wärmebrücken", "Ponti termici"), json!(k.bridges), json!(aus.bridges));
        if ersetzt_anschluesse {
            k.bridges = aus.bridges.clone();
            if !d.stand.plan_psi[i].is_empty() {
                ui.label(sp.t("Die Studie ersetzt die Wärmebrückenwerte und trennt in dieser Variante die Verknüpfungen zur Gebäudehülle.", "Lo studio sostituisce i valori dei ponti termici e rimuove i collegamenti all’involucro per questa variante."));
            }
        }
        feld!(sp.t("Anschlussfeuchte", "Umidità nei nodi"), ham_details);
        feld!(
            sp.t("KlimaHaus-Monatsbilanz", "Bilancio mensile CasaClima"),
            kh
        );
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
                sp.t(
                    "KlimaHaus-Eingaben ohne externe Belege",
                    "Dati CasaClima senza documenti esterni",
                ),
                json!(k.kh_static),
                json!(cfg),
            ) {
                k.kh_static = Some(cfg);
            }
        }
        if gruppe(
            ui,
            "wetter",
            sp.t(
                "Standort und Wetter für beide Varianten",
                "Località e meteo per entrambe le varianti",
            ),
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
                eframe::egui::Button::new(sp.t("In den Entwurf übernehmen", "Applica alla bozza")),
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
