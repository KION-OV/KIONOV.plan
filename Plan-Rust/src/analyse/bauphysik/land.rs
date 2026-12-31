//! Country-specific declarations, selections and supplementary forms use the
//! original domain types. A sheet is always a draft, never a signed submission.
use bp::{
    klimahaus::{
        phase,
        static137::{
            self as kh,
            application::{self as antrag, supplement as blatt},
            Settings,
        },
    },
    model::Lang,
    study::Study,
};
use eframe::egui::{ComboBox, DragValue, Ui};

#[derive(Default)]
pub(super) struct Arbeit {
    pub(super) lauf: [Option<(String, Box<kh::Run>)>; 2],
    fach: bauphysik_formulare::Forms,
    rueckimport: super::rueckimport::Vergleich,
    pub(super) dateien: super::dateien::Kontrolle,
    produkte: Vec<kh::environment::Slot>,
    stand: String,
    meldung: String,
}
fn auswahl<T: Copy + PartialEq>(
    ui: &mut Ui,
    name: &str,
    v: &mut Option<T>,
    werte: &[T],
    titel: impl Fn(T) -> String,
) {
    ui.horizontal_wrapped(|ui| {
        ui.label(name);
        ComboBox::from_id_salt(name)
            .selected_text(v.map(&titel).unwrap_or_else(|| "offen".into()))
            .show_ui(ui, |ui| {
                ui.selectable_value(v, None, "offen");
                for &k in werte {
                    ui.selectable_value(v, Some(k), titel(k));
                }
            });
    });
}
fn frage(ui: &mut Ui, t: &str, v: &mut Option<bool>) {
    auswahl(ui, t, v, &[true, false], |b| {
        if b {
            "Ja".into()
        } else {
            "Nein".into()
        }
    });
}
fn zahl(ui: &mut Ui, t: &str, v: &mut Option<f64>) {
    ui.horizontal_wrapped(|ui| {
        let mut an = v.is_some();
        if ui.checkbox(&mut an, t).changed() {
            *v = an.then_some(0.);
        }
        if let Some(v) = v {
            ui.add(DragValue::new(v).speed(0.01));
        }
    });
}
fn formular(ui: &mut Ui, a: &mut antrag::Application, l: Lang) {
    use antrag::{Certificate, Code, Group as G, Recipient as R, Suap};
    auswahl(ui, "Verfahren", &mut a.code, Code::ALL, |c| {
        format!("{} · {}", c.id(), c.title(l))
    });
    auswahl(
        ui,
        "Vorhandenes Zertifikat",
        &mut a.existing,
        Certificate::ALL,
        |c| c.title(l).into(),
    );
    auswahl(ui, "SUAP", &mut a.suap, &[Suap::Before, Suap::After], |c| {
        c.title(l).into()
    });
    auswahl(
        ui,
        "Rechnung an",
        &mut a.recipient,
        &[R::Private, R::Company, R::Public],
        |c| c.title(l).into(),
    );
    ui.checkbox(&mut a.contact, "Abweichende Kontaktperson");
    frage(ui, "Öffentliches Gebäude", &mut a.public_building);
    frage(ui, "Erweiterung", &mut a.extended);
    frage(ui, "Anlagen geändert", &mut a.plants_changed);
    frage(ui, "Unsaniert", &mut a.unrenovated);
    zahl(ui, "Hülle [%]", &mut a.envelope_percent);
    zahl(ui, "Bezugsfläche [m²]", &mut a.area);
    let mut jahr = a.built.is_some();
    if ui.checkbox(&mut jahr, "Baujahr bekannt").changed() {
        a.built = jahr.then_some(0);
    }
    if let Some(y) = &mut a.built {
        ui.add(DragValue::new(y));
    }
    for group in [
        G::Project,
        G::Technician,
        G::Contact,
        G::Private,
        G::Company,
        G::Public,
        G::Address,
        G::Schedule,
    ] {
        if !group.active(a.contact, a.recipient) {
            continue;
        }
        ui.collapsing(group.title(l), |ui| {
            for feld in group.list() {
                let mut v = a.value(feld).to_string();
                ui.label(feld.label(l));
                if ui.text_edit_singleline(&mut v).changed() {
                    if v.trim().is_empty() {
                        a.fields.remove(&feld);
                    } else {
                        a.fields.insert(feld, v);
                    }
                }
            }
        });
    }
    for k in blatt::Kind::ALL {
        if !k.available(a) && !a.sheets.contains_key(&k) {
            continue;
        }
        ui.collapsing(k.name(l), |ui| {
            ui.label(format!("{} · {}", k.format(), k.source()));
            let mut s = a.sheets.get(&k).cloned().unwrap_or_default();
            let felder = blatt::fields(k, l);
            for (i, titel) in k.groups(l).iter().enumerate() {
                ui.push_id(i, |ui| {
                    ui.collapsing(*titel, |ui| {
                        for f in felder.iter().filter(|v| v.group == i) {
                            let mut v = s.get(&f.key).to_owned();
                            ui.push_id(&f.key, |ui| {
                                ui.label(format!(
                                    "{} {}{}",
                                    f.title,
                                    f.unit,
                                    if f.required { " *" } else { "" }
                                ));
                                match f.control {
                                    blatt::Control::Choice => {
                                        ComboBox::from_id_salt("wahl")
                                            .selected_text(f.display(&v, l))
                                            .show_ui(ui, |ui| {
                                                ui.selectable_value(&mut v, String::new(), "offen");
                                                for q in &f.options {
                                                    ui.selectable_value(
                                                        &mut v,
                                                        q.id.into(),
                                                        q.title,
                                                    );
                                                }
                                            });
                                    }
                                    blatt::Control::Mark => {
                                        let mut b = v == "yes";
                                        if ui.checkbox(&mut b, "Zutreffend").changed() {
                                            v = if b { "yes".into() } else { String::new() };
                                        }
                                    }
                                    _ => {
                                        ui.text_edit_singleline(&mut v);
                                    }
                                }
                                if let Err(e) = f.validate(&v) {
                                    ui.colored_label(crate::app::RED, e.to_string());
                                }
                            });
                            if v.trim().is_empty() {
                                s.values.remove(&f.key);
                            } else {
                                s.values.insert(f.key.clone(), v);
                            }
                        }
                    });
                });
            }
            if s.empty() || ui.button("Beiblatt entfernen").clicked() {
                a.sheets.remove(&k);
            } else {
                a.sheets.insert(k, s);
            }
        });
    }
    if let Err(e) = a.validate() {
        ui.colored_label(crate::app::RED, e.to_string());
    }
}
impl Arbeit {
    pub fn offen(&self, s: &Study) -> bool {
        self.fach.pending(s)
    }
    pub fn fach(&mut self, ui: &mut Ui, d: &mut super::daten::Daten) {
        if std::mem::take(&mut self.dateien.wechsel) {
            self.fach.change_template();
            self.produkte.clear();
        }
        let Some(t) = self.dateien.buch.clone() else {
            if !self.dateien.meldung.is_empty() {
                ui.colored_label(crate::app::RED, &self.dateien.meldung);
                if ui.button("Erneut lesen").clicked() {
                    self.dateien.meldung.clear();
                }
            } else if !d.pruefung.fehler.is_empty() {
                ui.colored_label(crate::app::RED, &d.pruefung.fehler);
            } else {
                ui.spinner();
                ui.label("Rechenblatt und Fachformulare werden geladen.");
            }
            let next = self.fach.model_pages(ui, &d.studie);
            self.uebernehmen(d, next);
            return;
        };
        let i = d.studie.selected;
        let key = super::fenster::sichtkennung(d, 9, i, d.studie.zone);
        let run = self.lauf[i]
            .as_ref()
            .filter(|(k, _)| !key.is_empty() && *k == key)
            .map(|(_, r)| r.as_ref());
        ui.label(format!(
            "ProCasaClima {} · SHA-256 {:.12} · {}",
            kh::VERSION,
            t.sha256,
            d.studie.case().name
        ))
        .on_hover_text(&t.sha256);
        if let Some((path, _)) = &d.pruefung.vorlage {
            let l = d.studie.lang;
            ui.collapsing(
                l.t(
                    "Rückimport prüfen · XLSX und XLSM",
                    "Verifica reimportazione · XLSX e XLSM",
                ),
                |ui| {
                    self.rueckimport.zeigen(ui, l, t.clone(), path);
                },
            );
        }
        let next = self.fach.show(ui, &d.studie, t, run, &key, |i| {
            let q = super::auswertung::aktuell(d, i, 9)?;
            serde_json::from_value::<kh::ResultSet>(q.werte.clone())
                .ok()?
                .review
                .economics
        });
        super::fenster::probe::formulare(ui.ctx(), self.fach.navigation());
        self.uebernehmen(d, next);
    }
    fn uebernehmen(&mut self, d: &mut super::daten::Daten, next: Option<Settings>) {
        let i = d.studie.selected;
        if let Some(mut next) = next {
            let c = &mut d.studie.project.cases[i];
            if c.kh_static.as_ref().map(|q| &q.stock) != Some(&next.stock)
                && (!next.stock.items.is_empty()
                    || c.kh_static
                        .as_ref()
                        .is_some_and(|q| !q.stock.items.is_empty()))
            {
                match kh::stock::prepare(c, &mut next) {
                    Ok(neu) => *c = neu,
                    Err(e) => {
                        self.meldung = e.to_string();
                        return;
                    }
                }
            } else {
                c.kh_static = Some(next);
            }
            self.meldung = "Facheingaben übernommen. Rechenblatt neu berechnen.".into();
        }
    }
    pub fn zeigen(&mut self, ui: &mut Ui, s: &mut Study) {
        let i = s.selected;
        let l = s.lang;
        let p = &s.project;
        let c = &p.cases[i];
        let mut cfg = Settings::for_case(p, c);
        let mut anhang = None;
        ui.horizontal_wrapped(|ui| {
            use kh::review::Target;
            ui.label("Prüfziel");
            ui.selectable_value(&mut cfg.audit.target, Target::Automatic, "Laut Projekt");
            ui.selectable_value(&mut cfg.audit.target, Target::Nature, "Nature");
            ui.selectable_value(&mut cfg.audit.target, Target::Renovation, "KlimaHaus R");
        });
        ui.collapsing("Bauphasen · Bestand und Änderungen", |ui| {
            let mut aktiv = cfg.phase.is_some();
            if ui.checkbox(&mut aktiv, "Bestand vergleichen").changed() {
                cfg.phase = aktiv.then(phase::Selection::default);
            }
            if let Some(mut phase) = cfg.phase.clone() {
                let alt = phase.variant.clone();
                ui.selectable_value(&mut phase.variant, None, "Bestand im Plan");
                for v in p.cases.iter().filter(|v| v.name != c.name) {
                    ui.selectable_value(&mut phase.variant, Some(v.name.clone()), &v.name);
                }
                if alt != phase.variant {
                    phase = phase::Selection {
                        variant: phase.variant,
                        ..Default::default()
                    };
                }
                if ui.button("Bestandsquelle prüfen und binden").clicked() {
                    phase.sha256.clear();
                    self.meldung = phase
                        .bind(p, c, &cfg)
                        .map_or_else(|e| e.to_string(), |_| "Bestand zugeordnet".into());
                }
                if phase.valid(p, c, &cfg) {
                    match phase.selections(p, c, &cfg) {
                        Ok(zeilen) => {
                            for q in zeilen {
                                ui.push_id(&q.key, |ui| {
                                    ui.label(format!("{} · {} → {}", q.floor, q.old, q.new));
                                    let mut art = if phase.replace.contains(&q.key) {
                                        1
                                    } else if phase.retain.contains(&q.key) {
                                        2
                                    } else {
                                        0
                                    };
                                    ui.horizontal_wrapped(|ui| {
                                        ui.selectable_value(&mut art, 0, "Automatisch");
                                        ui.selectable_value(&mut art, 1, "Ersetzen");
                                        ui.selectable_value(&mut art, 2, "Erhalten");
                                    });
                                    phase.replace.remove(&q.key);
                                    phase.retain.remove(&q.key);
                                    if art == 1 {
                                        phase.replace.insert(q.key.clone());
                                    }
                                    if art == 2 {
                                        phase.retain.insert(q.key.clone());
                                    }
                                });
                            }
                        }
                        Err(e) => {
                            ui.colored_label(crate::app::RED, e.to_string());
                        }
                    }
                } else {
                    ui.label("Bestand noch nicht bestätigt oder inzwischen geändert.");
                }
                cfg.phase = Some(phase);
            }
        });
        ui.collapsing("Nature · Produkte und Umweltdeklarationen", |ui| {
            let stand = bp::store::fingerprint(&(i, &c.parts, &c.model, &c.name));
            if stand != self.stand {
                self.produkte.clear();
                self.stand = stand;
            }
            if ui
                .button("Produktzeilen aus Modell und Rechenblatt bestimmen")
                .clicked()
            {
                match self
                    .dateien
                    .buch
                    .as_deref()
                    .ok_or("Vorlage noch nicht geladen".to_string())
                    .and_then(|t| kh::plan(t, p, c, &cfg).map_err(|e| e.to_string()))
                {
                    Ok(plan) => {
                        self.produkte = plan.products;
                        self.meldung.clear();
                    }
                    Err(e) => self.meldung = e.to_string(),
                }
            }
            for slot in &self.produkte {
                ui.push_id(&slot.key, |ui| {
                    ui.collapsing(
                        format!("{} · je {}", slot.label(l), slot.part.unit()),
                        |ui| {
                            ui.label(slot.labels().join(" · "));
                            if !cfg.environment.contains_key(&slot.key)
                                && ui.button("Deklaration ergänzen").clicked()
                            {
                                cfg.environment.insert(
                                    slot.key.clone(),
                                    kh::environment::Declaration {
                                        source: String::new(),
                                        years: 0.,
                                        gwp: 0.,
                                        gwp_process: 0.,
                                        ap: 0.,
                                        penrt: 0.,
                                        moisture: None,
                                    },
                                );
                            }
                            if let Some(e) = cfg.environment.get_mut(&slot.key) {
                                ui.label("EPD und Ausgabe");
                                ui.text_edit_singleline(&mut e.source);
                                for (name, v) in [
                                    ("Nutzungsdauer [a]", &mut e.years),
                                    ("GWP", &mut e.gwp),
                                    ("GWP Prozess", &mut e.gwp_process),
                                    ("AP", &mut e.ap),
                                    ("PENRT", &mut e.penrt),
                                ] {
                                    ui.horizontal(|ui| {
                                        ui.label(name);
                                        ui.add(DragValue::new(v).speed(0.001));
                                    });
                                }
                                if slot.moisture().is_some() {
                                    zahl(ui, "Feuchte", &mut e.moisture);
                                }
                                if let Err(err) = e.validate() {
                                    ui.colored_label(crate::app::RED, err.to_string());
                                }
                                if ui.button("Zuordnung entfernen").clicked() {
                                    slot.clear(&mut cfg);
                                }
                            }
                        },
                    );
                });
            }
        });
        ui.collapsing("Verfahren und Beiblätter", |ui| {
            formular(ui, &mut cfg.application, l)
        });
        ui.collapsing("Planbeilagen und Belege", |ui| {
            for doc in cfg.application.requirements(l) {
                ui.push_id(&doc.id, |ui| {
                    ui.label(format!("{} · {} · {}", doc.letter, doc.title, doc.state));
                    if let Some(records) = cfg.audit.evidence.get(&doc.id) {
                        for r in records {
                            ui.monospace(&r.sha256);
                        }
                    }
                    if ui.button("Beleg zuordnen …").clicked() {
                        if let Some(file) = rfd::FileDialog::new().pick_file() {
                            anhang = Some((c.name.clone(), doc.id.clone(), file));
                        }
                    }
                    if cfg.audit.evidence.contains_key(&doc.id)
                        && ui.button("Bezüge entfernen").clicked()
                    {
                        cfg.audit.evidence.remove(&doc.id);
                    }
                });
            }
        });
        ui.collapsing("Weitere Modellangaben", |ui| {
            ui.checkbox(
                &mut cfg.internal_mass,
                "Innenbauteile für Speichermasse berücksichtigen",
            );
            ui.checkbox(
                &mut cfg.envelope_manual,
                "Hülle vollständig aus manuellen Rechenblattangaben beziehen",
            );
            ui.label("Annahmen und Grenzen");
            ui.text_edit_multiline(&mut cfg.notes);
        });
        s.project.cases[i].kh_static = Some(cfg);
        if let Some(beleg) = anhang {
            self.meldung = antrag::attach(s, &[beleg])
                .map_or_else(|e| e.to_string(), |_| "Beleg zugeordnet".into());
        }
        if !self.meldung.is_empty() {
            ui.label(&self.meldung);
        }
    }
}
