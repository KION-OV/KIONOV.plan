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
    meldung: String,
}
fn auswahl<T: Copy + PartialEq>(
    sp: Lang,
    ui: &mut Ui,
    name: &str,
    v: &mut Option<T>,
    werte: &[T],
    titel: impl Fn(T) -> String,
) {
    ui.horizontal_wrapped(|ui| {
        ui.label(name);
        ComboBox::from_id_salt(name)
            .selected_text(
                v.map(&titel)
                    .unwrap_or_else(|| sp.t("offen", "da verificare").into()),
            )
            .show_ui(ui, |ui| {
                ui.selectable_value(v, None, sp.t("offen", "da verificare"));
                for &k in werte {
                    ui.selectable_value(v, Some(k), titel(k));
                }
            });
    });
}
fn frage(sp: Lang, ui: &mut Ui, t: &str, v: &mut Option<bool>) {
    auswahl(sp, ui, t, v, &[true, false], |b| {
        if b {
            sp.t("Ja", "Sì").into()
        } else {
            sp.t("Nein", "No").into()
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
    let sp = l;
    use antrag::{Certificate, Code, Group as G, Recipient as R, Suap};
    auswahl(
        sp,
        ui,
        sp.t("Verfahren", "Procedura"),
        &mut a.code,
        Code::ALL,
        |c| format!("{} · {}", c.id(), c.title(l)),
    );
    auswahl(
        sp,
        ui,
        sp.t("Vorhandenes Zertifikat", "Certificato esistente"),
        &mut a.existing,
        Certificate::ALL,
        |c| c.title(l).into(),
    );
    auswahl(
        sp,
        ui,
        "SUAP",
        &mut a.suap,
        &[Suap::Before, Suap::After],
        |c| c.title(l).into(),
    );
    auswahl(
        sp,
        ui,
        sp.t("Rechnung an", "Intestare la fattura a"),
        &mut a.recipient,
        &[R::Private, R::Company, R::Public],
        |c| c.title(l).into(),
    );
    ui.checkbox(
        &mut a.contact,
        sp.t("Abweichende Kontaktperson", "Contatto diverso"),
    );
    frage(
        sp,
        ui,
        sp.t("Öffentliches Gebäude", "Edificio pubblico"),
        &mut a.public_building,
    );
    frage(sp, ui, sp.t("Erweiterung", "Ampliamento"), &mut a.extended);
    frage(
        sp,
        ui,
        sp.t("Anlagen geändert", "Impianti modificati"),
        &mut a.plants_changed,
    );
    frage(
        sp,
        ui,
        sp.t("Unsaniert", "Non risanato"),
        &mut a.unrenovated,
    );
    zahl(
        ui,
        sp.t("Hülle [%]", "Involucro [%]"),
        &mut a.envelope_percent,
    );
    zahl(
        ui,
        sp.t("Bezugsfläche [m²]", "Superficie di riferimento [m²]"),
        &mut a.area,
    );
    let mut jahr = a.built.is_some();
    if ui
        .checkbox(
            &mut jahr,
            sp.t("Baujahr bekannt", "Anno di costruzione noto"),
        )
        .changed()
    {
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
                                                ui.selectable_value(
                                                    &mut v,
                                                    String::new(),
                                                    sp.t("offen", "da verificare"),
                                                );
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
                                        if ui
                                            .checkbox(&mut b, sp.t("Zutreffend", "Applicabile"))
                                            .changed()
                                        {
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
            if s.empty()
                || ui
                    .button(sp.t("Beiblatt entfernen", "Rimuovi allegato"))
                    .clicked()
            {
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
    pub fn nature(&mut self, ui: &mut Ui, l: Lang, errors: Option<&serde_json::Value>) -> bool {
        let missing = |id: &str| errors.is_none_or(|v| v.get(id).is_some());
        let water = [
            "drinking_water",
            "water_fraction",
            "water_gain",
            "water_impact",
            "water_reference",
        ]
        .into_iter()
        .any(missing);
        let products = missing("gwp_lifecycle");
        let mut clicked = false;
        if water || products {
            ui.horizontal_wrapped(|ui|{
                ui.strong("Nature");
                if water{
                    if errors.is_some(){ui.label(l.t("Wasserbilanz offen. Flächen, Armaturen und Betriebstage prüfen.","Bilancio idrico incompleto. Verificare superfici, rubinetteria e giorni di esercizio."));}
                    for (n,title) in [(4,l.t("Grundstück und Dach","Lotto e tetto")),(1,l.t("Flächen","Superfici")),(2,l.t("Armaturen","Rubinetteria")),(0,l.t("Betriebszeit und Regen","Esercizio e pioggia")),(3,l.t("Wasserbilanz","Bilancio idrico"))]{
                        if ui.link(title).clicked(){self.fach.nature_section(Some(n));clicked=true;}
                    }
                }
                if products {
                    if errors.is_some(){ui.label(l.t("Lebenszyklus offen. Quelle, Faktoren und Nutzungsdauer je Produktrevision prüfen.","Ciclo di vita incompleto. Verificare fonte, fattori e vita utile per revisione del prodotto."));}
                    if ui.link(l.t("Aufbauten und Umweltfaktoren","Stratigrafie e fattori ambientali")).clicked(){self.fach.nature_section(None);clicked=true;}
                }
            });
        }
        clicked
    }
    pub fn offen(&self, s: &Study) -> bool {
        self.fach.pending(s)
    }
    pub fn fach(&mut self, ui: &mut Ui, d: &mut super::daten::Daten) {
        let sp = d.studie.lang;
        if std::mem::take(&mut self.dateien.wechsel) {
            self.fach.change_template();
        }
        let Some(t) = self.dateien.buch.clone() else {
            if !self.dateien.meldung.is_empty() {
                ui.colored_label(crate::app::RED, &self.dateien.meldung);
                if ui.button(sp.t("Erneut lesen", "Riprova")).clicked() {
                    self.dateien.meldung.clear();
                }
            } else if !d.pruefung.fehler.is_empty() {
                ui.colored_label(crate::app::RED, &d.pruefung.fehler);
            } else {
                ui.spinner();
                ui.label(sp.t(
                    "Rechenblatt und Fachformulare werden geladen.",
                    "Caricamento del foglio di calcolo e dei moduli.",
                ));
            }
            let next = self.fach.model_pages(ui, &d.studie);
            self.uebernehmen(d, next);
            return;
        };
        let i = d.studie.selected;
        let key = super::fenster::sichtkennung(d, 9, i, d.studie.zone);
        self.nature(ui, d.studie.lang, None);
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
        let sp = d.studie.lang;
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
            self.meldung = sp
                .t(
                    "Facheingaben übernommen. Rechenblatt neu berechnen.",
                    "Dati applicati. Ricalcolare il foglio.",
                )
                .into();
        }
    }
    pub fn zeigen(&mut self, ui: &mut Ui, s: &mut Study) {
        let sp = s.lang;
        let i = s.selected;
        let l = s.lang;
        let p = &s.project;
        let c = &p.cases[i];
        let mut cfg = Settings::for_case(p, c);
        let mut anhang = None;
        ui.horizontal_wrapped(|ui| {
            use kh::review::Target;
            ui.label(sp.t("Prüfziel", "Obiettivo di verifica"));
            ui.selectable_value(
                &mut cfg.audit.target,
                Target::Automatic,
                sp.t("Laut Projekt", "Da progetto"),
            );
            ui.selectable_value(&mut cfg.audit.target, Target::Nature, "Nature");
            ui.selectable_value(
                &mut cfg.audit.target,
                Target::Renovation,
                sp.t("KlimaHaus R", "CasaClima R"),
            );
        });
        ui.collapsing(
            sp.t(
                "Bauphasen · Bestand und Änderungen",
                "Fasi · stato di fatto e modifiche",
            ),
            |ui| {
                let mut aktiv = cfg.phase.is_some();
                if ui
                    .checkbox(
                        &mut aktiv,
                        sp.t("Bestand vergleichen", "Confronta lo stato di fatto"),
                    )
                    .changed()
                {
                    cfg.phase = aktiv.then(phase::Selection::default);
                }
                if let Some(mut phase) = cfg.phase.clone() {
                    let alt = phase.variant.clone();
                    ui.selectable_value(
                        &mut phase.variant,
                        None,
                        sp.t("Bestand im Plan", "Stato di fatto nel piano"),
                    );
                    for v in p.cases.iter().filter(|v| v.name != c.name) {
                        ui.selectable_value(&mut phase.variant, Some(v.name.clone()), &v.name);
                    }
                    if alt != phase.variant {
                        phase = phase::Selection {
                            variant: phase.variant,
                            ..Default::default()
                        };
                    }
                    if ui
                        .button(sp.t(
                            "Bestandsquelle prüfen und binden",
                            "Verifica e associa la fonte dello stato di fatto",
                        ))
                        .clicked()
                    {
                        phase.sha256.clear();
                        self.meldung = phase.bind(p, c, &cfg).map_or_else(
                            |e| e.to_string(),
                            |_| {
                                sp.t("Bestand zugeordnet", "Stato di fatto associato")
                                    .into()
                            },
                        );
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
                                            ui.selectable_value(
                                                &mut art,
                                                0,
                                                sp.t("Automatisch", "Automatico"),
                                            );
                                            ui.selectable_value(
                                                &mut art,
                                                1,
                                                sp.t("Ersetzen", "Sostituisci"),
                                            );
                                            ui.selectable_value(
                                                &mut art,
                                                2,
                                                sp.t("Erhalten", "Conserva"),
                                            );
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
                        ui.label(sp.t(
                            "Bestand noch nicht bestätigt oder inzwischen geändert.",
                            "Stato di fatto da confermare o modificato.",
                        ));
                    }
                    cfg.phase = Some(phase);
                }
            },
        );
        ui.collapsing(
            sp.t("Verfahren und Beiblätter", "Procedura e schede integrative"),
            |ui| formular(ui, &mut cfg.application, l),
        );
        ui.collapsing(
            sp.t("Planbeilagen und Belege", "Allegati ed evidenze"),
            |ui| {
                for doc in cfg.application.requirements(l) {
                    ui.push_id(&doc.id, |ui| {
                        ui.label(format!("{} · {} · {}", doc.letter, doc.title, doc.state));
                        if let Some(records) = cfg.audit.evidence.get(&doc.id) {
                            for r in records {
                                ui.monospace(&r.sha256);
                            }
                        }
                        if ui
                            .button(sp.t("Beleg zuordnen …", "Associa documento …"))
                            .clicked()
                        {
                            if let Some(file) = rfd::FileDialog::new().pick_file() {
                                anhang = Some((c.name.clone(), doc.id.clone(), file));
                            }
                        }
                        if cfg.audit.evidence.contains_key(&doc.id)
                            && ui
                                .button(sp.t("Bezüge entfernen", "Elimina riferimenti"))
                                .clicked()
                        {
                            cfg.audit.evidence.remove(&doc.id);
                        }
                    });
                }
            },
        );
        ui.collapsing(
            sp.t("Weitere Modellangaben", "Altri dati del modello"),
            |ui| {
                ui.checkbox(
                    &mut cfg.internal_mass,
                    sp.t(
                        "Innenbauteile für Speichermasse berücksichtigen",
                        "Considera gli elementi interni per la massa di accumulo",
                    ),
                );
                ui.checkbox(
                    &mut cfg.envelope_manual,
                    sp.t(
                        "Hülle vollständig aus manuellen Rechenblattangaben beziehen",
                        "Usa solo i dati manuali del foglio per l’involucro",
                    ),
                );
                ui.label(sp.t("Annahmen und Grenzen", "Ipotesi e limiti"));
                ui.text_edit_multiline(&mut cfg.notes);
            },
        );
        s.project.cases[i].kh_static = Some(cfg);
        if let Some(beleg) = anhang {
            self.meldung = antrag::attach(s, &[beleg]).map_or_else(
                |e| e.to_string(),
                |_| sp.t("Beleg zugeordnet", "Documento associato").into(),
            );
        }
        if !self.meldung.is_empty() {
            ui.label(&self.meldung);
        }
    }
}
