//! AUF-15: Bauteile und Anlagen aus den ermittelten Flächen suchen
//! und einzeln prüfen. Gemessene Abschnitte erscheinen durchgezogen, verdeckte
//! gestrichelt. Jede Übernahme zeigt vorher ihre Wirkung und ist ein
//! zurücknehmbarer Schritt.
use super::super::befund::Study;
use super::super::kandidaten::{unbekannt, Angabe, Eintrag, Stand, Vorgang};
use super::*;
use crate::netze::Service;
use crate::{
    app::{bold, txt, RED, SUB, TEAL},
    detail_ui::button,
    stuetze::{typ, typen_fuer, Art},
};
use aufmasskern::kandidaten::{self as suche, Abschnitt, Befund, Herkunft, Klasse};
use egui::Label;

const ANNAHME: Color32 = Color32::from_rgb(204, 107, 19);
struct Job {
    pr: Progress,
    rx: mpsc::Receiver<Result<Befund>>,
    scan: String,
    toleranz: f64,
}
impl Drop for Job {
    fn drop(&mut self) {
        self.pr.stop()
    }
}
struct Fund {
    scan: String,
    toleranz: f64,
    befund: Befund,
    /// Zahl der Projekteinträge, für die `neu` ermittelt wurde.
    stand: usize,
    neu: BTreeSet<usize>,
}
struct Strich {
    id: Option<u32>,
    abschnitte: Vec<Abschnitt>,
    verworfen: bool,
}
#[derive(Default)]
pub(super) struct Bauteile {
    job: Option<Job>,
    fund: Option<Fund>,
    striche: Vec<Strich>,
    gewaehlt: Option<u32>,
    /// Punktnummer des letzten Klicks in der Ansicht.
    klick: Option<u64>,
    typ: Option<String>,
    eingabe: Fachwahl,
    grund: String,
    vorschau: Option<(Vorgang, u64)>,
    auftrag: Option<Vorgang>,
    note: String,
    bad: bool,
}
impl Bauteile {
    pub fn laedt(&self) -> bool {
        self.job.is_some()
    }
    pub fn auftrag(&mut self) -> Option<Vorgang> {
        self.auftrag.take()
    }
    pub fn melden(&mut self, r: Result<String>) {
        self.bad = r.is_err();
        self.note = match r {
            Ok(t) | Err(t) => t,
        };
        self.vorschau = None;
    }
    pub fn pick(&mut self, hit: Option<Point>) {
        self.klick = hit.map(|p| p.row);
    }
    fn waehle(&mut self, id: Option<u32>) {
        if self.gewaehlt != id {
            self.gewaehlt = id;
            self.typ = None;
            self.eingabe = Fachwahl::default();
            self.grund.clear();
            self.vorschau = None;
            self.note.clear();
            self.bad = false;
        }
    }
    fn starte(&mut self, c: &Context, st: &Study, ignored: &BTreeSet<usize>, scan: &str) {
        let punkte = st.sample.clone();
        let flaechen = st
            .found
            .iter()
            .enumerate()
            .filter(|(i, _)| !ignored.contains(i))
            .map(|(_, f)| f.clone())
            .collect::<Vec<_>>();
        let toleranz = st.tol;
        let pr = Progress::default();
        let p = pr.clone();
        let ctx = c.clone();
        let (tx, rx) = mpsc::channel();
        self.melden(Ok(String::new()));
        match std::thread::Builder::new()
            .name("Bauteilsuche".into())
            .spawn(move || {
                let r = suche::suche(&punkte, &flaechen, toleranz, || p.check());
                let _ = tx.send(r);
                ctx.request_repaint()
            }) {
            Ok(_) => {
                self.job = Some(Job {
                    pr,
                    rx,
                    scan: scan.to_owned(),
                    toleranz,
                })
            }
            Err(e) => self.melden(Err(e.to_string())),
        }
    }
    fn poll(&mut self, c: &Context) {
        let Some(j) = self.job.as_ref() else { return };
        let r = match j.rx.try_recv() {
            Ok(v) => j.pr.check().and(v),
            Err(mpsc::TryRecvError::Disconnected) => Err("Bauteilsuche unterbrochen.".into()),
            Err(mpsc::TryRecvError::Empty) => {
                c.request_repaint_after(Duration::from_millis(100));
                return;
            }
        };
        let (scan, toleranz) = (j.scan.clone(), j.toleranz);
        self.job = None;
        match r {
            Ok(befund) => {
                self.melden(Ok(format!(
                    "{} Kandidaten gefunden · {} Stellen bleiben offen",
                    befund.kandidaten.len(),
                    befund.offen.len()
                )));
                self.fund = Some(Fund {
                    scan,
                    toleranz,
                    befund,
                    stand: usize::MAX,
                    neu: BTreeSet::new(),
                });
            }
            Err(e) => self.melden(Err(e)),
        }
    }
    /// Achsen aus dem letzten Bild. Verdeckte Abschnitte sind gestrichelt.
    pub fn mark(&self, p: &egui::Painter, cam: &Camera) {
        for s in &self.striche {
            let aktiv = s.id.is_some() && s.id == self.gewaehlt;
            let breite = if aktiv { 5_f32 } else { 3_f32 };
            for a in &s.abschnitte {
                let q = [cam.map(a.von), cam.map(a.bis)];
                let farbe = if s.verworfen {
                    SUB
                } else if a.herkunft == Herkunft::Angenommen {
                    ANNAHME
                } else {
                    TEAL
                };
                if a.herkunft == Herkunft::Angenommen {
                    p.extend(egui::Shape::dashed_line(
                        &q,
                        Stroke::new(breite, farbe),
                        8.,
                        6.,
                    ));
                } else {
                    p.line_segment(q, Stroke::new(breite + 2., Color32::WHITE));
                    p.line_segment(q, Stroke::new(breite, farbe));
                }
            }
        }
    }
    fn abgleichen(&mut self, scan: &str, plan: &Plan) {
        if self.fund.as_ref().is_some_and(|f| f.scan != scan) {
            self.fund = None;
        }
        let register = &plan.book.kandidaten;
        if let Some(f) = self.fund.as_mut() {
            if f.stand != register.eintraege.len() {
                f.stand = register.eintraege.len();
                f.neu = unbekannt(&plan.book, scan, &f.befund.kandidaten);
            }
        }
        self.striche = register
            .zum_scan(scan)
            .map(|e| Strich {
                id: Some(e.id),
                abschnitte: e.kandidat.abschnitte.clone(),
                verworfen: matches!(e.stand, Stand::Verworfen { .. }),
            })
            .collect();
        if let Some(f) = &self.fund {
            self.striche.extend(f.neu.iter().map(|&i| Strich {
                id: None,
                abschnitte: f.befund.kandidaten[i].abschnitte.clone(),
                verworfen: false,
            }));
        }
        if let Some(row) = self.klick.take() {
            let hit = register
                .zum_scan(scan)
                .find(|e| e.kandidat.punkte.binary_search(&row).is_ok())
                .map(|e| e.id);
            if hit.is_some() {
                self.waehle(hit);
            }
        }
        // Nach einer Rücknahme kann die Auswahl fehlen.
        if !register.zum_scan(scan).any(|e| Some(e.id) == self.gewaehlt) {
            let erster = register
                .zum_scan(scan)
                .find(|e| e.stand == Stand::Offen)
                .or_else(|| register.zum_scan(scan).next())
                .map(|e| e.id);
            let meldung = (std::mem::take(&mut self.note), self.bad);
            self.waehle(erster);
            (self.note, self.bad) = meldung;
        }
    }
    /// Bedienung unter der Ansicht. Liefert `true` für den Weg zurück zu den
    /// Flächen.
    pub fn zeigen(
        &mut self,
        ui: &mut Ui,
        study: Option<&Study>,
        ignored: &BTreeSet<usize>,
        scene: &Scene,
        andere: bool,
        plan: &Plan,
    ) -> bool {
        self.poll(ui.ctx());
        let Some(base) = scene.base.as_ref().filter(|_| !andere) else {
            ui.label(txt("Für Bauteile diesen Scan als Bezug A öffnen.").size(14.));
            return ui.button("Zu den Flächen").clicked();
        };
        let scan = base.scan.hash.as_str();
        self.abgleichen(scan, plan);
        self.kopf(ui, study, ignored, scan, scene, plan);
        let eintrag = self
            .gewaehlt
            .and_then(|id| plan.book.kandidaten.eintraege.get(&id));
        if let Some(e) = eintrag {
            self.pruefung(ui, e, plan);
        } else {
            ui.label(
                txt("Durchgezogene Achsen beruhen auf Messpunkten, gestrichelte sind angenommen. Zum Prüfen zuerst vormerken.")
                    .size(13.)
                    .color(SUB),
            );
        }
        ui.separator();
        let mut zurueck = false;
        ui.horizontal(|ui| {
            zurueck = ui.button("Zu den Flächen").clicked();
            let farbe = if self.bad { RED } else { SUB };
            ui.add(Label::new(txt(&self.note).size(13.).color(farbe)).truncate())
                .on_hover_text(&self.note);
        });
        zurueck
    }
    fn kopf(
        &mut self,
        ui: &mut Ui,
        study: Option<&Study>,
        ignored: &BTreeSet<usize>,
        scan: &str,
        scene: &Scene,
        plan: &Plan,
    ) {
        if let Some(j) = &self.job {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(bold("Bauteile und sichtbare Leitungen suchen", 14.));
                if ui.button("Stoppen").clicked() {
                    j.pr.stop()
                }
            });
            return;
        }
        ui.horizontal_wrapped(|ui| {
            let start = ui
                .add_enabled_ui(study.is_some(), |ui| {
                    button(ui, 140., "Bauteile suchen", self.fund.is_none())
                })
                .inner
                .on_disabled_hover_text("Zuerst die Flächen des Raums suchen.");
            if let Some(st) = study.filter(|_| start.clicked()) {
                self.starte(ui.ctx(), st, ignored, scan);
            }
            if let Some(f) = self.fund.as_ref().filter(|f| !f.neu.is_empty()) {
                let text = format!("{} vormerken", f.neu.len());
                if button(ui, 124., &text, true).clicked() {
                    self.auftrag = Some(Vorgang::Vormerken {
                        scan: scan.to_owned(),
                        bezug: scene.frame.clone(),
                        toleranz: f.toleranz,
                        kandidaten: f
                            .neu
                            .iter()
                            .map(|&i| f.befund.kandidaten[i].clone())
                            .collect(),
                    });
                }
            }
            if let Some(f) = self.fund.as_ref().filter(|f| !f.befund.offen.is_empty()) {
                let gruende = f
                    .befund
                    .offen
                    .iter()
                    .map(|o| {
                        format!(
                            "{:.2} / {:.2} / {:.2} · {}",
                            o.ort[0], o.ort[1], o.ort[2], o.grund
                        )
                    })
                    .collect::<Vec<_>>()
                    .join("\n");
                ui.label(
                    txt(format!("{} offen", f.befund.offen.len()))
                        .size(13.)
                        .color(ANNAHME),
                )
                .on_hover_text(gruende);
            }
            let titel = self
                .gewaehlt
                .and_then(|id| plan.book.kandidaten.eintraege.get(&id))
                .map(|e| format!("{} · {}", e.kennung(), e.kandidat.klasse.name()));
            if let Some(titel) = titel {
                let mut id = self.gewaehlt;
                egui::ComboBox::from_id_salt("Scankandidaten")
                    .width(170.)
                    .selected_text(titel)
                    .show_ui(ui, |ui| {
                        for e in plan.book.kandidaten.zum_scan(scan) {
                            let text = format!("{} · {}", e.text(), stand(e));
                            ui.selectable_value(&mut id, Some(e.id), text);
                        }
                    });
                self.waehle(id);
            }
        });
    }
    fn pruefung(&mut self, ui: &mut Ui, e: &Eintrag, plan: &Plan) {
        let k = &e.kandidat;
        ui.add(Label::new(bold(e.text(), 14.)).truncate())
            .on_hover_text(e.text());
        let mut hinweis = vec![stand(e)];
        hinweis.extend(e.abweichung(&plan.book.tragwerk));
        hinweis.extend(k.hinweise.iter().cloned());
        if let Some(z) = &e.ziel {
            hinweis.push(z.text());
            if !z.vollstaendig(&plan.book) {
                hinweis.push("Mindestens ein zugehöriges Fachobjekt fehlt im Modell.".into());
            }
        }
        if !k.alternativen.is_empty() {
            let namen = k.alternativen.iter().map(|k| k.name()).collect::<Vec<_>>();
            hinweis.push(format!("Auch möglich: {}.", namen.join(", ")));
        }
        ui.add(Label::new(txt(hinweis.join(" · ")).size(13.).color(SUB)).truncate())
            .on_hover_text(hinweis.join("\n"));
        ui.horizontal_wrapped(|ui| {
            if e.stand != Stand::Offen {
                if ui.button("Wieder öffnen").clicked() {
                    self.auftrag = Some(Vorgang::Oeffnen { kandidat: e.id });
                }
                return;
            }
            let art = match k.klasse {
                Klasse::Stuetze => Some(Art::Stuetze),
                Klasse::Unterzug => Some(Art::Traeger),
                _ => None,
            };
            if let Some(art) = art {
                // Ohne Vorauswahl, denn der Baustoff ist nicht gemessen.
                let titel = self
                    .typ
                    .as_deref()
                    .and_then(typ)
                    .map_or_else(|| "Typ und Baustoff wählen".to_owned(), |t| t.titel());
                egui::ComboBox::from_id_salt("Kandidatentyp")
                    .width(210.)
                    .selected_text(titel)
                    .show_ui(ui, |ui| {
                        for t in typen_fuer(art) {
                            let wert = Some(t.id.to_owned());
                            ui.selectable_value(&mut self.typ, wert, t.titel());
                        }
                    })
                    .response
                    .on_hover_text("Der Querschnitt kommt aus der Messung.");
            }
            let eingabe = self.eingabe.zeigen(ui, k.klasse);
            let v = match eingabe {
                Some(angabe) => Vorgang::Uebernehmen {
                    kandidat: e.id,
                    angabe,
                },
                None => Vorgang::Bestaetigen {
                    kandidat: e.id,
                    typ: self.typ.clone(),
                },
            };
            let bereit = self
                .vorschau
                .as_ref()
                .is_some_and(|(alt, stand)| *alt == v && *stand == plan.revision.epoch());
            let waehlbar = match k.klasse {
                Klasse::Front => !self.eingabe.nutzung.is_empty(),
                Klasse::Leitung => !self.eingabe.netz || self.eingabe.medium.is_some(),
                _ => art.is_none() || self.typ.is_some(),
            };
            if !bereit {
                let pruefen = ui
                    .add_enabled_ui(waehlbar, |ui| button(ui, 90., "Prüfen", true))
                    .inner;
                if pruefen.clicked() {
                    match v.mit_zeichnung(&plan.book, Some(&plan.doc)) {
                        Ok((_, text, _)) => {
                            self.melden(Ok(format!("Vorschau: {text}")));
                            self.vorschau = Some((v, plan.revision.epoch()));
                        }
                        Err(t) => self.melden(Err(t)),
                    }
                }
            } else if button(ui, 110., "Bestätigen", true).clicked() {
                self.auftrag = Some(v);
            }
            ui.add(
                egui::TextEdit::singleline(&mut self.grund)
                    .hint_text("Grund zum Verwerfen")
                    .desired_width(160.),
            );
            let grund = self.grund.trim().to_owned();
            if ui
                .add_enabled(!grund.is_empty(), egui::Button::new("Verwerfen"))
                .clicked()
            {
                self.auftrag = Some(Vorgang::Verwerfen {
                    kandidat: e.id,
                    grund,
                });
            }
        });
    }
}
fn stand(e: &Eintrag) -> String {
    match &e.stand {
        Stand::Offen => "offen".into(),
        Stand::Bestaetigt { teil: Some(t) } => format!("bestätigt als {}", t.kennung()),
        Stand::Bestaetigt { teil: None } => "bestätigt".into(),
        Stand::Verworfen { grund } => format!("verworfen: {grund}"),
    }
}

#[derive(Default)]
struct Fachwahl {
    netz: bool,
    medium: Option<Service>,
    strang: u16,
    dn: u16,
    mass_mm: f64,
    umkehren: bool,
    nutzung: String,
    ueberdeckt: usize,
}

impl Fachwahl {
    fn zeigen(&mut self, ui: &mut Ui, klasse: Klasse) -> Option<Angabe> {
        let mass = |ui: &mut Ui, mm: &mut f64, name: &str| {
            ui.label(name);
            ui.add(egui::DragValue::new(mm).speed(1.).suffix(" mm"));
            *mm / 1000.
        };
        match klasse {
            Klasse::Leitung => {
                ui.checkbox(&mut self.netz, "Ins Netz übernehmen")
                    .on_hover_text(
                    "Ohne Haken nur als Bestand bestätigen. Verdeckte Abschnitte bleiben offen.",
                );
                if !self.netz {
                    return None;
                }
                use Service::*;
                egui::ComboBox::from_id_salt("scan_medium")
                    .selected_text(self.medium.map_or("Medium wählen", Service::title))
                    .show_ui(ui, |ui| {
                        for m in [Heat, Return, Cold, CoolingReturn, Water, Drain] {
                            ui.selectable_value(&mut self.medium, Some(m), m.title());
                        }
                    });
                ui.add(egui::DragValue::new(&mut self.strang).prefix("Strang "));
                ui.add(egui::DragValue::new(&mut self.dn).prefix("DN "));
                mass(ui, &mut self.mass_mm, "Rohr außen");
                ui.checkbox(&mut self.umkehren, "Richtung umkehren");
                Some(Angabe::Leitung {
                    medium: self.medium?,
                    strang: self.strang,
                    dn: self.dn,
                    aussen_mm: self.mass_mm,
                    umkehren: self.umkehren,
                })
            }
            Klasse::Front => {
                let titel = if self.nutzung.is_empty() {
                    "Nutzung wählen"
                } else {
                    &self.nutzung
                };
                egui::ComboBox::from_id_salt("scan_nutzung")
                    .selected_text(titel)
                    .show_ui(ui, |ui| {
                        for name in ["Heizkörper", "Waschtisch", "WC", "Dusche"] {
                            ui.selectable_value(&mut self.nutzung, name.into(), name);
                        }
                    });
                match self.nutzung.as_str() {
                    "" => None,
                    "Heizkörper" => Some(Angabe::Heizkoerper),
                    _ => {
                        let tiefe = mass(ui, &mut self.mass_mm, "Tiefe");
                        ui.checkbox(&mut self.umkehren, "Rückseite wechseln");
                        Some(Angabe::Sanitaer {
                            art: self.nutzung.clone(),
                            tiefe,
                            umkehren: self.umkehren,
                        })
                    }
                }
            }
            Klasse::Dach => Some(Angabe::Dach {
                dicke: mass(ui, &mut self.mass_mm, "Dachstärke"),
            }),
            Klasse::Treppe => {
                let rand = mass(ui, &mut self.mass_mm, "Öffnungsrand");
                ui.add(egui::DragValue::new(&mut self.ueberdeckt).suffix(" Stufen überdeckt"));
                Some(Angabe::Treppe {
                    rand,
                    ueberdeckt: self.ueberdeckt,
                })
            }
            _ => None,
        }
    }
}
