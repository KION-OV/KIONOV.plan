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
use eframe::egui::{self, ComboBox, DragValue, Ui};
use std::path::Path;
#[derive(Default)]
pub(super) struct Arbeit {
    pub(super) lauf: Option<(String, Box<kh::Run>)>,
    fach: bauphysik_formulare::Forms,
    blatt: String,
    filter: String,
    zellen: Vec<(String, String)>,
    vorlage: String,
    produkte: Vec<kh::environment::Slot>,
    stand: String,
    meldung: String,
    editor: Option<(usize, String)>,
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
        ui.collapsing("Nature, Haustechnik und Mobilität",|ui|{
            let key=super::fenster::kennung(d,9,d.studie.selected,d.studie.zone);
            let Some((stamp,run))=&self.lauf else{
                ui.label("Rechenblatt mit der Originalvorlage berechnen, um die zugehörigen Fachformulare zu öffnen.");return
            };
            if stamp!=&key{ui.colored_label(crate::app::RED,"Berechnung für diese Variante erneuern.");return}
            let i=d.studie.selected;
            if let Some(next)=self.fach.show(ui,&d.studie,run,stamp){
                d.studie.project.cases[i].kh_static=Some(next);
                self.meldung="Facheingaben übernommen. Rechenblatt neu berechnen.".into();
            }
        });
    }
    pub fn zeigen(&mut self, ui: &mut Ui, s: &mut Study, path: Option<&Path>) {
        let i = s.selected;
        let l = s.lang;
        let p = &s.project;
        let c = &p.cases[i];
        let mut cfg = Settings::for_case(p, c);
        let mut anhang = None;
        ui.collapsing("Eingabezellen aus der Originalvorlage auswählen", |ui| {
            if ui.button("Blattverzeichnis und Zellwerte laden").clicked() {
                self.zellen.clear();
                self.vorlage.clear();
                match kh::Template::load(path) {
                    Ok(t) => {
                        self.vorlage = t.sha256.clone();
                        for name in t.book.sheets().iter().filter(|n| kh::is_input_sheet(n)) {
                            if let Ok(keys) = t.inputs(name) {
                                for k in keys {
                                    self.zellen
                                        .push((t.book.label(k), t.book.stored(k).to_string()));
                                }
                            }
                        }
                        self.meldung.clear();
                    }
                    Err(e) => self.meldung = e.to_string(),
                }
            }
            if self.zellen.is_empty() {
                return;
            }
            if !super::fenster::vorlagenschluessel(path).is_ok_and(|(_, h)| h == self.vorlage) {
                self.zellen.clear();
                ui.label("Vorlage geändert. Verzeichnis neu laden.");
                return;
            }
            let namen = self
                .zellen
                .iter()
                .filter_map(|(adr, _)| adr.rsplit_once('!').map(|x| x.0))
                .collect::<std::collections::BTreeSet<_>>();
            ComboBox::from_id_salt("kh-blatt")
                .selected_text(if self.blatt.is_empty() {
                    "Alle Blätter"
                } else {
                    self.blatt.as_str()
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.blatt, String::new(), "Alle Blätter");
                    for name in namen {
                        ui.selectable_value(&mut self.blatt, name.to_owned(), name);
                    }
                });
            ui.horizontal(|ui| {
                ui.label("Adresse suchen");
                ui.text_edit_singleline(&mut self.filter);
            });
            let filter = self.filter.to_lowercase();
            let zeilen = self
                .zellen
                .iter()
                .filter(|(k, _)| {
                    (self.blatt.is_empty()
                        || k.rsplit_once('!')
                            .is_some_and(|(name, _)| name == self.blatt))
                        && k.to_lowercase().contains(&filter)
                })
                .collect::<Vec<_>>();
            ui.label(format!(
                "{} Eingabezellen · Vorlagenwerte zur Orientierung",
                zeilen.len()
            ));
            egui::ScrollArea::vertical()
                .id_salt("kh-zellen")
                .max_height(225.)
                .show_rows(ui, 30., zeilen.len(), |ui, range| {
                    for n in range {
                        let (adr, wert) = zeilen[n];
                        ui.horizontal(|ui| {
                            if ui
                                .add_enabled(
                                    !cfg.fields.contains_key(adr),
                                    egui::Button::new("Ergänzen"),
                                )
                                .clicked()
                            {
                                cfg.fields.insert(adr.clone(), kh::Input::Blank);
                            }
                            ui.label(adr);
                            ui.add(egui::Label::new(wert).truncate());
                        });
                    }
                });
        });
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
                match kh::Template::load(path).and_then(|t| kh::plan(&t, p, c, &cfg)) {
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
        ui.collapsing("Weitere Fachdaten und vollständiger Eingabestand",|ui|{
            ui.label("Fachspezifische Eingaben einschließlich Wasser, Holz, Radon, Raumluft, Schall, Haustechnik und Mobilität im Originalformat. Nur geprüfte Werte werden übernommen.");
            if ui.button("Aktuelle Eingaben einlesen").clicked(){self.editor=serde_json::to_string_pretty(&cfg).ok().map(|t|(i,t));}
            if let Some((j,text))=&mut self.editor{
                if *j==i{
                    ui.add(egui::TextEdit::multiline(text).code_editor().desired_rows(12).desired_width(f32::INFINITY));
                    if ui.button("Eingaben prüfen und einsetzen").clicked(){
                        let pruefen=||->Result<Settings,String>{
                            let mut v:Settings=serde_json::from_str(text).map_err(|e|e.to_string())?;
                            v.example=cfg.example;
                            v.reference=cfg.reference.clone();
                            v.audit.evidence=cfg.audit.evidence.clone();
                            v.cad=cfg.cad.clone();
                            v.application.form=cfg.application.form.clone();
                            v.application.validate().map_err(|e|e.to_string())?;
                            v.audit.validate().map_err(|e|e.to_string())?;
                            let t=kh::Template::load(path).map_err(|e|e.to_string())?;
                            kh::plan(&t,p,c,&v).map_err(|e|e.to_string())?;
                            Ok(v)
                        };
                        match pruefen(){Ok(v)=>{cfg=v;self.meldung.clear();}Err(e)=>self.meldung=e}
                    }
                }
            }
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
