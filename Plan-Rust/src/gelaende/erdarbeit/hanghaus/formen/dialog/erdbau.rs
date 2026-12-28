//! LAND-06, LAND-07 · Eingaben zu Baugrund, Baugrube und Bilanz. Einträge
//! laufen über denselben [`Vorgang`] wie beim KI-Agenten.
use super::*;
use crate::gelaende::erdarbeit::hanghaus::formen::{
    baugrube::{Art, Bauschritt, Vorgang},
    baugrund::{self, plusminus, Eintrag, Klasse},
    netz::meter,
};

const WARNUNG: egui::Color32 = egui::Color32::from_rgb(145, 71, 7);

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::gelaende::erdarbeit::hanghaus::formen) enum Ziel {
    Belastung,
    Grube,
    /// Bauwerk zu einer vorhandenen Sohle
    Bauwerk(usize),
}
pub(in crate::gelaende::erdarbeit::hanghaus::formen) struct Eingabe {
    /// Was der gezeichnete Umriss werden soll. Ohne Ziel eine freie Sohle.
    pub ziel: Option<Ziel>,
    /// Schnitt zwischen zwei Bohrungen statt Körper oder Profilschnitt.
    pub bohrschnitt: bool,
    pub von: usize,
    pub bis: usize,
    pub kante: usize,
    name: String,
    quelle: String,
    datum: String,
    einstufung: String,
    material: String,
    zusatz: String,
    art: Art,
    oben: f64,
    unten: Option<f64>,
    genau: Option<f64>,
    wasser: f64,
    ruhe: Option<bool>,
    mass: f64,
    sohle: f64,
    ausladung: f64,
    phase: u8,
    pub meldung: String,
}
impl Default for Eingabe {
    fn default() -> Self {
        Self {
            ziel: None,
            bohrschnitt: false,
            von: 0,
            bis: 1,
            kante: 0,
            name: String::new(),
            quelle: String::new(),
            datum: String::new(),
            einstufung: String::new(),
            material: String::new(),
            zusatz: String::new(),
            art: Art::Verbau,
            oben: 0.,
            unten: None,
            genau: None,
            wasser: 0.,
            ruhe: None,
            mass: 0.,
            sohle: 0.,
            ausladung: 0.5,
            phase: 1,
            meldung: String::new(),
        }
    }
}
#[cfg(test)]
impl Eingabe {
    pub(in crate::gelaende::erdarbeit::hanghaus::formen) fn eingaben(
        &mut self,
        name: &str,
        arbeitsraum: f64,
        sohle: f64,
    ) {
        (self.name, self.mass, self.sohle) = (name.into(), arbeitsraum, sohle);
    }
}
/// Wert, der auch offen bleiben darf.
fn wahlweise(ui: &mut Ui, label: &str, val: &mut Option<f64>, start: f64, lo: f64, hi: f64) {
    ui.horizontal_wrapped(|ui| {
        let mut da = val.is_some();
        if ui.checkbox(&mut da, label).changed() {
            *val = da.then_some(start);
        }
        match val {
            Some(x) => {
                ui.add(
                    egui::DragValue::new(x)
                        .range(lo..=hi)
                        .speed(0.01)
                        .max_decimals(3)
                        .suffix(" m"),
                );
            }
            None => {
                ui.colored_label(SUB, "offen");
            }
        }
    });
}
fn feld(ui: &mut Ui, label: &str, val: &mut String, muster: &str) {
    ui.label(label);
    ui.add(egui::TextEdit::singleline(val).hint_text(muster));
}
fn paare(v: &[Pt]) -> Vec<[f64; 2]> {
    v.iter().map(|p| [p.x, p.y]).collect()
}

impl Editor {
    /// Trägt einen Vorgang in die Vorschau ein.
    pub(in crate::gelaende::erdarbeit::hanghaus::formen) fn eintragen(
        &mut self,
        e: &Vorgang,
    ) -> bool {
        self.hint.clear();
        self.erdbau.meldung.clear();
        if !self.error.is_empty() {
            self.hint = "Zuerst die gemeldete Eingabe korrigieren oder zurücknehmen.".into();
            return false;
        }
        match self.current.eintragen(&self.base, &self.params, e) {
            Ok((forms, _, text)) => {
                self.params = forms;
                self.erdbau.meldung = text;
                true
            }
            Err(m) => {
                self.hint = m;
                false
            }
        }
    }
    #[cfg(test)]
    pub(in crate::gelaende::erdarbeit::hanghaus::formen) fn hint_text(&self) -> &str {
        &self.hint
    }
    pub(super) fn erdbau_controls(&mut self, ui: &mut Ui) {
        if self.drawing.is_some() {
            return;
        }
        let e = match self.tool {
            Tool::Bore => self.baugrund_panel(ui),
            Tool::Pit => self.gruben_panel(ui),
            Tool::Wall => self.mauer_panel(ui),
            _ => None,
        };
        if let Some(e) = e {
            self.eintragen(&e);
        }
        if !self.erdbau.meldung.is_empty() {
            ui.colored_label(TEAL, &self.erdbau.meldung);
        }
    }
    fn umriss(&mut self, ziel: Ziel) {
        self.start_outline();
        if ziel == Ziel::Belastung {
            self.tool = Tool::Bore;
        }
        self.erdbau.ziel = Some(ziel);
        self.erdbau.meldung.clear();
    }
    fn baugrund_panel(&mut self, ui: &mut Ui) -> Option<Vorgang> {
        let mut out = None;
        let i = self.item;
        let e = &mut self.erdbau;
        if let Some(b) = self.params.bores.get_mut(i) {
            ui.separator();
            ui.label(bold("Unsicherheit", 15.));
            wahlweise(ui, "Lage ±", &mut b.mehr.lage, 0.5, 0., 100.);
            wahlweise(ui, "Schichtgrenzen ±", &mut b.mehr.tiefe, 0.1, 0., 100.);
            ui.separator();
            ui.label(bold("Weitere Wasserstände", 15.));
            for p in &b.mehr.pegel {
                ui.horizontal_wrapped(|ui| {
                    ui.label(p.text());
                    if ui.button("−").on_hover_text("Messung entfernen").clicked() {
                        out = Some(Eintrag::WasserEntfernen {
                            bohrung: i + 1,
                            datum: p.datum.clone(),
                        });
                    }
                });
            }
            feld(ui, "Messtag", &mut e.datum, "2026-12-10");
            number(ui, "Tiefe unter Bestand", &mut e.wasser, -100., 1000., " m");
            wahlweise(ui, "Messung ±", &mut e.genau, 0.05, 0., 100.);
            ui.horizontal_wrapped(|ui| {
                for (wert, name) in [
                    (Some(true), "Ruhewasser"),
                    (Some(false), "Angetroffen"),
                    (None, "Offen"),
                ] {
                    ui.selectable_value(&mut e.ruhe, wert, name);
                }
            });
            if ui.button("Wasserstand eintragen").clicked() {
                out = Some(Eintrag::WasserMessen {
                    bohrung: i + 1,
                    datum: e.datum.clone(),
                    tiefe: e.wasser,
                    ruhe: e.ruhe,
                    genau: e.genau,
                });
            }
        }
        let namen = self.params.schichtnamen();
        if !namen.is_empty() {
            ui.separator();
            ui.label(bold("Bodenklassen", 15.));
        }
        for name in namen.iter().filter(|n| !n.is_empty()) {
            let ist = self.params.klasse(name);
            ui.horizontal_wrapped(|ui| {
                ui.label(name);
                egui::ComboBox::from_id_salt(("Bodenklasse", name))
                    .selected_text(ist.map_or("Offen", Klasse::name))
                    .show_ui(ui, |ui| {
                        for k in Klasse::ALLE {
                            if ui.selectable_label(ist == Some(k), k.name()).clicked() {
                                out = Some(Eintrag::SchichtEinstufen {
                                    schicht: name.clone(),
                                    klasse: Some(k),
                                });
                            }
                        }
                    });
            });
        }
        ui.separator();
        ui.label(bold("Belastete Flächen", 15.));
        for (k, l) in self.params.lasten.iter().enumerate() {
            ui.horizontal_wrapped(|ui| {
                ui.label(l.text());
                if ui.button("−").on_hover_text("Fläche entfernen").clicked() {
                    out = Some(Eintrag::BelastungEntfernen { flaeche: k + 1 });
                }
            });
        }
        if ui.button("Belastete Fläche zeichnen").clicked() {
            self.umriss(Ziel::Belastung);
        }
        out.map(Vorgang::Baugrund)
    }
    fn mauer_panel(&mut self, ui: &mut Ui) -> Option<Vorgang> {
        let phase = self.params.wall.get(self.item)?.bauphase;
        let mut neu = phase;
        ui.horizontal_wrapped(|ui| {
            let mut da = phase.is_some();
            if ui.checkbox(&mut da, "Bauphase").changed() {
                neu = da.then_some(1);
            }
            match &mut neu {
                Some(p) => {
                    ui.add(egui::DragValue::new(p).range(1..=16));
                }
                None => {
                    ui.colored_label(SUB, "offen");
                }
            }
        });
        ui.small("Ab dieser Phase steht die Mauer auch in der Ansicht des Aushubs. Bemessen wird sie im Tragwerk.");
        (neu != phase).then_some(Vorgang::Baugrube(Bauschritt::MauerEinordnen {
            mauer: self.item + 1,
            phase: neu,
        }))
    }
    fn gruben_panel(&mut self, ui: &mut Ui) -> Option<Vorgang> {
        let mut out = None;
        let mut ziel = None;
        ui.separator();
        if self.params.pit.len() < 16 && ui.button("Grube aus Bauwerk zeichnen").clicked() {
            let (o, _, _, h) = bounds(&self.current.surface);
            self.erdbau.sohle = ((o[2] - h / 2. - 1.5) * 100.).round() / 100.;
            self.erdbau.phase = self
                .params
                .phasen()
                .last()
                .map_or(1, |p| p.saturating_add(1).min(15));
            ziel = Some(Ziel::Grube);
        }
        let grube = self.item + 1;
        let e = &mut self.erdbau;
        if let Some(p) = self.params.pit.get(self.item) {
            for t in p.bau_text().lines().filter(|t| !t.is_empty()) {
                ui.label(t);
            }
            if p.bauwerk().is_empty() && ui.button("Bauwerk in der Sohle zeichnen").clicked() {
                ziel = Some(Ziel::Bauwerk(self.item));
            }
            ui.separator();
            ui.label(bold("Kante der Sohle", 15.));
            let n = p.ring().len();
            let mut k = e.kante.min(n - 1) + 1;
            ui.horizontal_wrapped(|ui| {
                ui.label("Kante");
                ui.add(egui::DragValue::new(&mut k).range(1..=n));
                ui.label(p.senkrecht(k - 1).unwrap_or(Art::Boeschung).name());
            });
            e.kante = k - 1;
            ui.horizontal_wrapped(|ui| {
                for a in Art::ALLE {
                    ui.selectable_value(&mut e.art, a, a.name());
                }
            });
            feld(ui, "Bezeichnung", &mut e.zusatz, "Art des Verbaus");
            if ui.button("Kante übernehmen").clicked() {
                out = Some(Bauschritt::SeiteSetzen {
                    grube,
                    kante: k,
                    art: e.art,
                    text: e.zusatz.clone(),
                });
            }
            ui.separator();
            ui.label(bold("Hinterfüllung", 15.));
            ui.horizontal_wrapped(|ui| {
                ui.label("Bauphase");
                ui.add(egui::DragValue::new(&mut e.phase).range(1..=16));
            });
            feld(ui, "Material", &mut e.material, "Kies");
            let start = p.floor(self.base.datum) + p.depth;
            wahlweise(ui, "Oberkante auf Höhe", &mut e.unten, start, -1e5, 1e5);
            ui.small("Ohne Höhe reicht sie bis zum Endgelände.");
            if ui.button("Hinterfüllung setzen").clicked() {
                out = Some(Bauschritt::HinterfuellungSetzen {
                    grube,
                    phase: e.phase,
                    material: e.material.clone(),
                    bis: e.unten,
                });
            }
            if p.fuellung().is_some() && ui.button("Hinterfüllung entfernen").clicked() {
                out = Some(Bauschritt::HinterfuellungEntfernen { grube });
            }
            ui.separator();
            ui.label(bold("Gefordertes Maß im Arbeitsraum", 15.));
            number(ui, "Mindestens", &mut e.mass, 0., 10., " m");
            feld(ui, "Quelle", &mut e.quelle, "Norm, Vorgabe oder Plan");
            if ui.button("Mindestmaß eintragen").clicked() {
                out = Some(Bauschritt::MindestmassSetzen {
                    grube,
                    mass: e.mass,
                    quelle: e.quelle.clone(),
                });
            }
        }
        if let Some(z) = ziel {
            self.umriss(z);
        }
        out.map(Vorgang::Baugrube)
    }
    /// Umriss für Belastung, Grube oder Bauwerk.
    pub(super) fn erdbau_zeichnen(&mut self, ui: &mut Ui, ziel: Ziel) {
        let e = &mut self.erdbau;
        let (titel, knopf) = match ziel {
            Ziel::Belastung => ("Belastete Fläche", "Fläche eintragen"),
            Ziel::Grube => ("Grube aus Bauwerk", "Grube anlegen"),
            Ziel::Bauwerk(_) => ("Bauwerk in der Sohle", "Bauwerk setzen"),
        };
        ui.label(bold(titel, 19.));
        ui.label(match ziel {
            Ziel::Belastung => "Ecken der Fläche nacheinander anklicken.",
            _ => "Ecken des Bauwerks nacheinander anklicken, ohne Arbeitsraum.",
        });
        feld(ui, "Name", &mut e.name, "");
        match ziel {
            Ziel::Belastung => {
                feld(ui, "Gutachten", &mut e.quelle, "Titel und Nummer");
                feld(ui, "Messdatum", &mut e.datum, "2026-12-10");
                feld(ui, "Einstufung", &mut e.einstufung, "Laut Gutachten");
                number(ui, "Ab Tiefe", &mut e.oben, 0., 1000., " m");
                wahlweise(ui, "Bis Tiefe", &mut e.unten, e.oben + 1., 0., 1000.);
                wahlweise(ui, "Abgrenzung ±", &mut e.genau, 1., 0., 100.);
            }
            Ziel::Grube => {
                number(ui, "Arbeitsraum", &mut e.mass, 0., 10., " m");
                number(ui, "Sohle auf Höhe", &mut e.sohle, -1e5, 1e5, " m");
                number(ui, "Ausladung je m Höhe", &mut e.ausladung, 0.1, 4., " m");
                ui.horizontal_wrapped(|ui| {
                    ui.label("Bauphase");
                    ui.add(egui::DragValue::new(&mut e.phase).range(1..=16));
                });
            }
            Ziel::Bauwerk(_) => {}
        }
        let v = self.drawing.as_mut().unwrap();
        ui.label(format!("{} / 64 Ecken", v.len()));
        if let Some(p) = v.last_mut() {
            xy(ui, p, "Zuletzt");
        }
        if ui
            .add_enabled(!v.is_empty(), egui::Button::new("Letzte Ecke zurück"))
            .clicked()
        {
            v.pop();
        }
        let ring = paare(v);
        if ui
            .add_enabled(ring.len() >= 3, egui::Button::new(knopf))
            .clicked()
        {
            let e = &self.erdbau;
            let auftrag = match ziel {
                Ziel::Belastung => Vorgang::Baugrund(Eintrag::BelastungSetzen {
                    flaeche: None,
                    name: e.name.clone(),
                    ring,
                    von: e.oben,
                    bis: e.unten,
                    gutachten: e.quelle.clone(),
                    datum: e.datum.clone(),
                    genau: e.genau,
                    einstufung: e.einstufung.clone(),
                }),
                Ziel::Grube => Vorgang::Baugrube(Bauschritt::GrubeAnlegen {
                    name: e.name.clone(),
                    bauwerk: ring,
                    arbeitsraum: e.mass,
                    sohle: e.sohle,
                    ausladung: e.ausladung,
                    phase: e.phase,
                    seiten: vec![],
                }),
                Ziel::Bauwerk(i) => Vorgang::Baugrube(Bauschritt::BauwerkSetzen {
                    grube: i + 1,
                    name: e.name.clone(),
                    bauwerk: ring,
                }),
            };
            if self.eintragen(&auftrag) {
                self.drawing = None;
                self.erdbau.ziel = None;
                self.erdbau.name.clear();
                self.erdbau.unten = None;
                self.excavation = ziel != Ziel::Belastung;
                if ziel == Ziel::Grube {
                    self.item = self.params.pit.len() - 1;
                }
            }
        }
        if ui.button("Zeichnen abbrechen").clicked() {
            self.drawing = None;
            self.erdbau.ziel = None;
            self.hint.clear();
        }
        if !self.hint.is_empty() {
            ui.colored_label(RED, &self.hint);
        }
    }
    /// Bilanz je Bodenklasse unter den Gesamtmengen der Phase.
    pub(super) fn klassen_panel(&mut self, ui: &mut Ui) {
        let id = self.phase;
        ui.separator();
        ui.label(bold("Nach Bodenklasse", 15.));
        if self.error.is_empty() {
            if let Some(b) = self.current.bills.iter().find(|b| b.phase == id) {
                for t in b.klassen.zeilen() {
                    ui.label(t);
                }
            }
        }
        let flow = self.params.flows.get(&id).cloned().unwrap_or_default();
        let mut e = None;
        for klasse in Klasse::ALLE {
            let alt = flow.posten.iter().find(|p| p.klasse == klasse);
            let alt = alt.map_or((0., 0.), |p| (p.wiedereinbau, p.abfuhr));
            let mut neu = alt;
            ui.strong(klasse.name());
            number(ui, "Wiedereinbau", &mut neu.0, 0., 1e9, " m³");
            number(ui, "Abfuhr", &mut neu.1, 0., 1e9, " m³");
            if neu != alt {
                e = Some(Vorgang::Baugrube(Bauschritt::MengenSetzen {
                    phase: id,
                    klasse,
                    wiedereinbau: neu.0,
                    abfuhr: neu.1,
                }));
            }
        }
        if let Some(e) = e {
            self.eintragen(&e);
        }
        if !self.hint.is_empty() {
            ui.colored_label(RED, &self.hint);
        }
        self.offene_punkte(ui);
    }
    pub(super) fn offene_punkte(&self, ui: &mut Ui) {
        if self.current.offen.is_empty() || !self.error.is_empty() {
            return;
        }
        ui.separator();
        ui.label(bold("Noch offen", 15.));
        for t in &self.current.offen {
            ui.colored_label(WARNUNG, t);
        }
    }
    /// Auswahl und Erläuterung zum Schnitt zwischen zwei Bohrungen.
    pub(super) fn bohrschnitt_panel(&mut self, ui: &mut Ui) {
        if !self.erdbau.bohrschnitt {
            return;
        }
        let n = self.params.bores.len();
        if n < 2 {
            ui.label("Zuerst zwei Bohrungen unter Baugrund anlegen.");
            return;
        }
        let e = &mut self.erdbau;
        for (name, k) in [("Von", &mut e.von), ("Bis", &mut e.bis)] {
            ui.horizontal_wrapped(|ui| {
                ui.label(name);
                *k = (*k).min(n - 1);
                for i in 0..n {
                    ui.selectable_value(k, i, format!("B{}", i + 1));
                }
            });
        }
        match self.bohrschnitt() {
            Ok(q) => {
                ui.label(bold(format!("Schnitt   {} m", meter(q.laenge)), 15.));
                match &q.grund {
                    Some(t) => {
                        ui.colored_label(WARNUNG, t);
                    }
                    None => {
                        ui.label(format!(
                            "Dazwischen linear abgeleitet, Schichtgrenzen {}.",
                            plusminus(q.genau)
                        ));
                    }
                }
                for t in &q.spiegel {
                    ui.label(format!(
                        "Grundwasser am {} · {} bis {} m",
                        t.datum,
                        meter(t.z[0]),
                        meter(t.z[1])
                    ));
                }
            }
            Err(t) => {
                ui.colored_label(RED, t);
            }
        }
    }
    pub(in crate::gelaende::erdarbeit::hanghaus::formen) fn bohrschnitt(
        &self,
    ) -> R<baugrund::Schnitt> {
        let stock = self.base.land.as_ref().ok_or("Bestand fehlt.")?;
        baugrund::schnitt(
            &self.params,
            stock,
            &self.stock_tin,
            self.erdbau.von,
            self.erdbau.bis,
        )
    }
    /// Baugrund am abgefragten Ort.
    pub(super) fn baugrund_an(&self, ui: &mut Ui, p: Pt) {
        let Some(stock) = &self.base.land else {
            return;
        };
        if !self.error.is_empty() || (self.params.bores.is_empty() && self.params.lasten.is_empty())
        {
            return;
        }
        ui.separator();
        ui.label(bold("Baugrund", 15.));
        match self
            .current
            .boden_an(&self.params, stock, &self.stock_tin, p)
        {
            Ok(s) => {
                for (a, b) in s.zeilen(&self.params) {
                    ui.label(format!("{a}   {b}"));
                }
            }
            Err(t) => {
                ui.colored_label(SUB, t);
            }
        }
    }
    /// Zeilen für „Änderungen prüfen“, soweit sie dort noch fehlen.
    pub(super) fn erdbau_aenderungen(&self) -> Vec<(String, Option<String>, Option<String>)> {
        let (old, new) = (&self.original, &self.params);
        let mut out = vec![];
        for i in 0..old.bores.len().max(new.bores.len()) {
            let text = |f: &Forms| {
                f.bores.get(i).filter(|b| !b.mehr.leer()).map(|b| {
                    let mut t = format!(
                        "Lage {} · Schichtgrenzen {}",
                        plusminus(b.mehr.lage),
                        plusminus(b.mehr.tiefe)
                    );
                    for p in &b.mehr.pegel {
                        t.push_str(&format!("\n{}", p.text()));
                    }
                    t
                })
            };
            let (a, b) = (text(old), text(new));
            if a != b {
                out.push((format!("Bohrung {} · Messungen", i + 1), a, b));
            }
        }
        for name in old.schichtnamen().union(&new.schichtnamen()) {
            let text = |f: &Forms| {
                f.schichtnamen()
                    .contains(name)
                    .then(|| f.klasse(name).map_or("Offen", Klasse::name).to_owned())
            };
            let (a, b) = (text(old), text(new));
            if a != b {
                out.push((format!("Bodenklasse {name}"), a, b));
            }
        }
        for i in 0..old.lasten.len().max(new.lasten.len()) {
            if old.lasten.get(i) != new.lasten.get(i) {
                let text = |f: &Forms| f.lasten.get(i).map(|l| l.text());
                out.push((format!("Belastete Fläche {}", i + 1), text(old), text(new)));
            }
        }
        for i in 0..old.wall.len().max(new.wall.len()) {
            let text = |f: &Forms| {
                f.wall
                    .get(i)
                    .and_then(|w| w.bauphase)
                    .map(|p| format!("ab Phase {p}"))
            };
            let (a, b) = (text(old), text(new));
            if a != b {
                out.push((format!("Stützmauer {} · Bauphase", i + 1), a, b));
            }
        }
        for id in 1..=16 {
            let text = |f: &Forms| {
                f.flows.get(&id).filter(|q| !q.posten.is_empty()).map(|q| {
                    q.posten
                        .iter()
                        .map(|p| {
                            format!(
                                "{} · Wiedereinbau {} · Abfuhr {} m³",
                                p.klasse.name(),
                                meter(p.wiedereinbau),
                                meter(p.abfuhr)
                            )
                        })
                        .collect::<Vec<_>>()
                        .join("\n")
                })
            };
            let (a, b) = (text(old), text(new));
            if a != b {
                out.push((format!("Bodenklassen · Phase {id}"), a, b));
            }
        }
        out
    }
    /// Ergänzung im Prüfblatt, nach den bisherigen Abschnitten.
    pub(super) fn erdbau_blatt(&self) -> String {
        let f = &self.params;
        let mut v = vec![];
        for (i, b) in f.bores.iter().enumerate().filter(|(_, b)| !b.mehr.leer()) {
            v.push(format!(
                "\nB{} · Unsicherheit Lage {} · Schichtgrenzen {}",
                i + 1,
                plusminus(b.mehr.lage),
                plusminus(b.mehr.tiefe)
            ));
            v.extend(
                b.mehr
                    .pegel
                    .iter()
                    .map(|p| format!("Grundwasser {}", p.text())),
            );
        }
        for (i, l) in f.lasten.iter().enumerate() {
            v.push(format!("\nBelastete Fläche {} · {}", i + 1, l.text()));
        }
        for b in &self.current.bills {
            let zeilen = b.klassen.zeilen();
            if !zeilen.is_empty() {
                v.push(format!("\nBodenklassen nach Phase {}", b.phase));
                v.extend(zeilen);
            }
        }
        if let Some(cut) = &self.current.dig {
            for (i, (verbau, fuell)) in cut.verbau.iter().zip(&cut.gefuellt).enumerate() {
                if *verbau > 0.0005 || *fuell > 0.0005 {
                    v.push(format!(
                        "\nGrube {} · Verbau {} m² · Hinterfüllung {} m³",
                        i + 1,
                        meter(*verbau),
                        meter(*fuell)
                    ));
                }
            }
        }
        for (i, w) in f.wall.iter().enumerate() {
            v.push(format!(
                "\nStützmauer {} · {}",
                i + 1,
                w.bauphase
                    .map_or("Bauphase offen".into(), |p| format!("ab Phase {p}"))
            ));
        }
        if !self.current.offen.is_empty() {
            v.push("\nNoch offen".into());
            v.extend(self.current.offen.iter().map(|t| format!("- {t}")));
        }
        v.push(String::new());
        v.join("\n")
    }
}

const BOHRUNGEN: &str = include_str!("../../../../../../Test/LAND-06/Grundstueck.csv");
const KELLER: &str = include_str!("../../../../../../Test/LAND-07/Grundstueck.csv");
impl Plan {
    /// Bilder der Fensterprobe mit den synthetischen Prüffällen beider Pakete.
    pub(crate) fn erdbau_zeigen(&mut self, ix: usize) {
        let csv = if ix < 3 { BOHRUNGEN } else { KELLER };
        let land = Terrain::parse(csv, "Synthetisches Prüfgrundstück".into()).expect("Prüffall");
        self.book.site = Site {
            land: Some(land),
            datum: 100.,
            show_land: true,
            ..Default::default()
        };
        self.open_terrain_tools();
        let Some(e) = &mut self.land_tools else {
            return;
        };
        e.walls.clear();
        let vorgaenge = if ix < 3 {
            super::super::beispiel::bohrungen()
        } else {
            super::super::beispiel::keller_und_anbau()
        };
        for v in vorgaenge {
            assert!(e.eintragen(&v), "{}", e.hint);
            e.recalc();
        }
        e.erdbau.meldung.clear();
        match ix {
            0 | 1 => {
                e.tool = Tool::Layers;
                e.erdbau.bohrschnitt = true;
                (e.erdbau.von, e.erdbau.bis) = if ix == 0 { (0, 1) } else { (1, 2) };
            }
            2 => {
                e.tool = Tool::Query;
                e.netz.lageplan = true;
                e.netz.messung = vec![Pt::new(28., 12.)];
            }
            3..=6 => {
                e.tool = Tool::Phases;
                e.excavation = true;
                e.phase = ix as u8 - 2;
            }
            _ => {
                e.review = true;
                e.excavation = true;
            }
        }
    }
}
