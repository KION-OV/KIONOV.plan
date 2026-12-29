//! LAND-02 · Werkzeuge für das Geländenetz. Jede Schaltfläche führt einen
//! [`Eingriff`] aus, denselben wie der KI-Agent.
use super::*;
use crate::gelaende::erdarbeit::hanghaus::formen::{
    abfrage,
    ansicht::Orbit,
    netz::{self, diagonale::freie, meter, Eingriff},
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::gelaende::erdarbeit::hanghaus::formen) enum Art {
    Hoehenlinie,
    Aussparung,
    Grenze,
}
pub(in crate::gelaende::erdarbeit::hanghaus::formen) struct Netz {
    pub lageplan: bool,
    pub plan: Orbit,
    pub linien: bool,
    pub abstand: f64,
    pub isolinien: Vec<Isoline>,
    /// Was gerade gezeichnet wird. Die Punkte stehen in `Editor::drawing`.
    pub art: Option<Art>,
    pub kante: Option<[String; 2]>,
    /// Freie Netzkanten des Stands und die gewählte.
    pub diagonalen: Vec<Diagonale>,
    pub diagonale: Option<[String; 2]>,
    pub messung: Vec<Pt>,
    #[cfg(test)]
    pub bild: egui::Rect,
    pub quer: f64,
    dz: f64,
    zug: bool,
    kreuzung: Option<[String; 2]>,
    hoehe: f64,
    pub geschlossen: bool,
    pub meldung: String,
    /// Schritte innerhalb der Vorschau.
    stand: Forms,
    zurueck: Vec<Forms>,
    vor: Vec<Forms>,
}
impl Netz {
    pub(super) fn neu(base: &Site, forms: &Forms) -> Self {
        Self {
            lageplan: false,
            plan: Orbit::lageplan(),
            linien: false,
            abstand: base.work.as_ref().map_or(0.5, |w| w.interval),
            isolinien: vec![],
            art: None,
            kante: None,
            diagonalen: vec![],
            diagonale: None,
            messung: vec![],
            #[cfg(test)]
            bild: egui::Rect::NOTHING,
            quer: 0.,
            dz: 0.,
            zug: true,
            kreuzung: None,
            hoehe: 0.,
            geschlossen: false,
            meldung: String::new(),
            stand: forms.clone(),
            zurueck: vec![],
            vor: vec![],
        }
    }
}
pub(in crate::gelaende::erdarbeit::hanghaus::formen) use netz::diagonale::Diagonale;
/// So viele Diagonalen stehen in der Liste und im Bild.
pub(in crate::gelaende::erdarbeit::hanghaus::formen) const LISTE: usize = 5;
fn paare(v: &[Pt]) -> Vec<[f64; 2]> {
    v.iter().map(|p| [p.x, p.y]).collect()
}

/// Synthetischer Prüffall für die Fensterprobe.
const PRUEFFALL: &str = include_str!("../../../../../../Test/LAND-02/Boeschung-Hof.csv");
/// Synthetische Aufnahme mit 3.364 unregelmäßigen Punkten auf 171 × 171 m.
pub(in crate::gelaende::erdarbeit::hanghaus::formen) fn gross() -> Terrain {
    let n = 58;
    let mut t = Terrain {
        source: "Große Aufnahme".into(),
        ..Default::default()
    };
    for j in 0..n {
        for i in 0..n {
            let rand = i == 0 || j == 0 || i == n - 1 || j == n - 1;
            let ab = |a: usize, b: usize| {
                if rand {
                    0.
                } else {
                    ((i * a + j * b) % 11) as f64 / 10.
                }
            };
            let p = Pt::new(3. * i as f64 + ab(37, 17), 3. * j as f64 + ab(13, 29));
            t.points.push(terrain::Node {
                code: format!("V{i}.{j}"),
                p,
                z: ((100. + 3. * (p.x * 0.05).sin() + 0.04 * p.y) * 1000.).round() / 1000.,
            });
        }
    }
    t.limits = vec![0, n - 1, n * n - 1, n * (n - 1)];
    t
}
impl Plan {
    /// Bilder der Fensterprobe: Lageplan, Raum, Abfrage und Prüfansicht nach
    /// dem Versetzen der Oberkante.
    pub(crate) fn gelaendenetz_zeigen(&mut self, ix: usize) {
        let land = match ix {
            5 => gross(),
            _ => Terrain::parse(PRUEFFALL, "Böschung mit Hof".into()).expect("Prüffall"),
        };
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
        // Das Haus des Beispielprojekts gehört nicht zu diesem Grundstück.
        e.walls.clear();
        if ix == 5 {
            let ring = vec![[42., 40.], [120., 45.], [118., 121.], [45., 116.]];
            e.eingriff(&Eingriff::GrenzeSetzen { ring });
            e.recalc();
            e.netz.lageplan = true;
            e.netz.linien = true;
            e.linien_rechnen();
            e.tool = Tool::Zone;
            return;
        }
        let [von, bis] = ["O2".to_owned(), "O3".to_owned()];
        e.netz.kante = Some([von.clone(), bis.clone()]);
        let ring = vec![[5., 5.], [35., 5.], [35., 28.5], [5., 28.5]];
        e.eingriff(&Eingriff::GrenzeSetzen { ring });
        e.recalc();
        e.eingriff(&Eingriff::KanteVersetzen {
            von,
            bis,
            quer: -2.,
            dz: 0.,
            zug: false,
        });
        e.recalc();
        e.netz.lageplan = ix != 1;
        e.netz.linien = true;
        e.linien_rechnen();
        e.grid = true;
        e.tool = if ix == 2 { Tool::Query } else { Tool::Edge };
        e.netz.messung = vec![Pt::new(20., 2.), Pt::new(20., 29.)];
        e.review = ix == 3;
        if ix == 2 {
            e.netz_ruhig();
        }
        if ix == 4 {
            e.netz.kante = None;
            e.netz.diagonale = e.netz.diagonalen.first().map(|d| {
                d.kante
                    .map(|k| e.current.surface.points[k].code.clone())
            });
        }
    }
}

impl Editor {
    /// Führt einen Eingriff an der Vorschau aus.
    pub(in crate::gelaende::erdarbeit::hanghaus::formen) fn eingriff(
        &mut self,
        e: &Eingriff,
    ) -> bool {
        self.hint.clear();
        self.netz.kreuzung = None;
        self.netz.meldung.clear();
        if !self.error.is_empty() {
            self.hint = "Zuerst die gemeldete Eingabe korrigieren oder zurücknehmen.".into();
            return false;
        }
        match self.current.mit(&self.base, &self.params, e) {
            Ok((forms, neu, text, w)) => {
                self.params = forms;
                self.netz.meldung = if w.hoeher - w.tiefer < 0.0005 {
                    text
                } else {
                    format!(
                        "{text}. Höhen ändern sich um {} bis +{} m, Abtrag {} und Auftrag {} m³. {}",
                        meter(w.tiefer),
                        meter(w.hoeher),
                        meter(w.abtrag),
                        meter(w.auftrag),
                        w.offen(&neu).unwrap_or_default()
                    )
                };
                true
            }
            Err(m) => {
                if let Eingriff::KanteErzwingen {
                    von,
                    bis,
                    verbinden: false,
                } = e
                {
                    if m.starts_with("Kreuzt") {
                        self.netz.kreuzung = Some([von.clone(), bis.clone()]);
                    }
                }
                self.hint = m;
                false
            }
        }
    }
    /// Freie Diagonalen des gezeigten Stands.
    pub(super) fn diagonalen_rechnen(&mut self) {
        let s = &self.current;
        self.netz.diagonalen = freie(&s.surface, &s.tin);
        self.netz
            .diagonalen
            .retain(|d| d.kante.iter().all(|&k| k < s.ansprechbar));
    }
    pub(super) fn linien_rechnen(&mut self) {
        self.netz.isolinien.clear();
        if !self.netz.linien {
            return;
        }
        let v = surface(&self.current.surface)
            .and_then(|s| s.contours(self.netz.abstand, 0.).map_err(fault));
        match v {
            Ok(v) if v.len() <= 15000 => self.netz.isolinien = v,
            Ok(_) => self.hint = "Zu viele Höhenlinien. Größeren Abstand wählen.".into(),
            Err(e) => self.hint = e,
        }
    }
    /// Hält jede abgeschlossene Änderung als Schritt der Vorschau fest.
    pub(super) fn schritt_merken(&mut self, c: &Context) {
        let ruhig =
            self.drag.is_none() && !c.input(|i| i.pointer.any_down()) && !c.wants_keyboard_input();
        if ruhig && self.params != self.netz.stand {
            let alt = std::mem::replace(&mut self.netz.stand, self.params.clone());
            self.netz.zurueck.push(alt);
            if self.netz.zurueck.len() > 100 {
                self.netz.zurueck.remove(0);
            }
            self.netz.vor.clear();
        }
    }
    pub(super) fn schritt(&mut self, vor: bool) {
        // Eine noch nicht festgehaltene Eingabe zählt als eigener Schritt.
        if self.params != self.netz.stand && !vor {
            self.params = self.netz.stand.clone();
            return;
        }
        let n = &mut self.netz;
        let (von, nach) = if vor {
            (&mut n.vor, &mut n.zurueck)
        } else {
            (&mut n.zurueck, &mut n.vor)
        };
        if let Some(f) = von.pop() {
            nach.push(std::mem::replace(&mut n.stand, f.clone()));
            n.meldung.clear();
            n.kreuzung = None;
            self.params = f;
            self.edge_from = None;
        }
    }
    pub(super) fn netz_leiste(&mut self, ui: &mut Ui) {
        for (plan, name) in [(false, "3D"), (true, "Lageplan")] {
            if ui
                .selectable_label(self.netz.lageplan == plan, name)
                .clicked()
            {
                self.netz.lageplan = plan;
                self.drag = None;
            }
        }
        ui.separator();
    }
    pub(super) fn netz_leiste_ende(&mut self, ui: &mut Ui) {
        let mut neu = ui.checkbox(&mut self.netz.linien, "Höhenlinien").changed();
        if self.netz.linien {
            neu |= ui
                .add(
                    egui::DragValue::new(&mut self.netz.abstand)
                        .range(0.05..=50.)
                        .speed(0.05)
                        .max_decimals(2)
                        .suffix(" m"),
                )
                .changed();
        }
        if neu {
            self.hint.clear();
            self.linien_rechnen();
        }
    }
    /// Rücknahme innerhalb der Vorschau, im Kopf von rechts nach links.
    pub(super) fn netz_schritte(&mut self, ui: &mut Ui) {
        let kann = !self.review && !self.discard && self.drawing.is_none();
        for (vor, name) in [(true, "Wiederholen"), (false, "Rückgängig")] {
            let da = if vor {
                &self.netz.vor
            } else {
                &self.netz.zurueck
            };
            if ui
                .add_enabled(kann && !da.is_empty(), egui::Button::new(name))
                .clicked()
            {
                self.netz_tasten = Some(vor);
            }
        }
    }
    /// Meldungen gehören zum Werkzeug, das sie ausgelöst hat.
    pub(super) fn netz_ruhig(&mut self) {
        self.hint.clear();
        self.netz.meldung.clear();
        self.netz.kreuzung = None;
    }
    fn zeichnen(&mut self, art: Art) {
        self.drawing = Some(vec![]);
        self.netz.art = Some(art);
        self.original_view = false;
        self.excavation = false;
        self.placing = false;
        self.drag = None;
        self.hint.clear();
    }
    pub(super) fn netz_zeichnen(&mut self, ui: &mut Ui, art: Art) {
        ui.label(bold(
            match art {
                Art::Hoehenlinie => "Höhenlinie zeichnen",
                Art::Aussparung => "Aussparung zeichnen",
                Art::Grenze => "Bearbeitungsgrenze zeichnen",
            },
            19.,
        ));
        ui.label("Punkte nacheinander anklicken. Vorhandene Punkte rasten ein.");
        if art == Art::Hoehenlinie {
            number(ui, "Höhe", &mut self.netz.hoehe, -1e5, 1e5, " m");
            ui.checkbox(&mut self.netz.geschlossen, "Zum Ring schließen");
        }
        let v = self.drawing.as_mut().unwrap();
        ui.label(format!("{} / 64 Punkte", v.len()));
        if let Some(p) = v.last_mut() {
            xy(ui, p, "Zuletzt");
        }
        let voll = v.len() >= if art == Art::Hoehenlinie { 2 } else { 3 };
        if ui
            .add_enabled(!v.is_empty(), egui::Button::new("Letzten Punkt zurück"))
            .clicked()
        {
            v.pop();
        }
        let ring = paare(v);
        let name = match art {
            Art::Hoehenlinie => "Höhenlinie setzen",
            Art::Aussparung => "Aussparung setzen",
            Art::Grenze => "Grenze setzen",
        };
        if ui.add_enabled(voll, egui::Button::new(name)).clicked() {
            let e = match art {
                Art::Hoehenlinie => Eingriff::Hoehenlinie {
                    hoehe: self.netz.hoehe,
                    linie: ring,
                    geschlossen: self.netz.geschlossen,
                },
                Art::Aussparung => Eingriff::AussparungSetzen { ring },
                Art::Grenze => Eingriff::GrenzeSetzen { ring },
            };
            if self.eingriff(&e) {
                self.drawing = None;
                self.netz.art = None;
            }
        }
        if ui.button("Zeichnen abbrechen").clicked() {
            self.drawing = None;
            self.netz.art = None;
            self.hint.clear();
        }
        if !self.hint.is_empty() {
            ui.colored_label(RED, &self.hint);
        }
    }

    pub(super) fn netz_controls(&mut self, ui: &mut Ui) {
        let e = match self.tool {
            Tool::Edge => self.kanten_panel(ui),
            Tool::Contour => self.linien_panel(ui),
            Tool::Hole => self.loch_panel(ui),
            Tool::Zone => self.grenz_panel(ui),
            _ => {
                self.abfrage_panel(ui);
                None
            }
        };
        if let Some(e) = e {
            self.eingriff(&e);
        }
        if !self.hint.is_empty() {
            ui.colored_label(RED, &self.hint);
        }
        if let Some([von, bis]) = self.netz.kreuzung.clone() {
            if ui.button("Mit gemeinsamem Punkt verbinden").clicked() {
                self.eingriff(&Eingriff::KanteErzwingen {
                    von,
                    bis,
                    verbinden: true,
                });
            }
        }
        if !self.netz.meldung.is_empty() {
            ui.colored_label(TEAL, &self.netz.meldung);
        }
        if self.pending() && ui.button("Zum Projektstand").clicked() {
            self.edge_from = None;
            self.params = self.original.clone();
        }
    }
    fn kanten_panel(&mut self, ui: &mut Ui) -> Option<Eingriff> {
        let mut out = None;
        ui.label(bold("Bruchkante", 19.));
        ui.label("Zwei Punkte anklicken, um eine Kante zu erzwingen. Eine vorhandene Kante anklicken, um sie zu versetzen.");
        let t = &self.current.surface;
        if let Some(n) = self.edge_from.and_then(|i| t.points.get(i)) {
            ui.label(format!("Start {} · Ziel wählen", n.code));
            if ui.button("Abbrechen").clicked() {
                self.edge_from = None;
            }
        }
        if let Some([von, bis]) = self.netz.kante.clone() {
            let ids = [&von, &bis].map(|c| Forms::finde(&self.current, c));
            if let [Ok(a), Ok(b)] = ids {
                ui.separator();
                ui.label(bold(format!("Kante {von} → {bis}"), 15.));
                let zug = self.params.kantenzug(&self.current, a, b, true);
                if zug.as_ref().is_ok_and(|v| v.len() > 2) {
                    ui.checkbox(&mut self.netz.zug, "Ganzen Kantenzug versetzen");
                }
                number(
                    ui,
                    "Quer, + nach rechts",
                    &mut self.netz.quer,
                    -100.,
                    100.,
                    " m",
                );
                number(ui, "Höhe", &mut self.netz.dz, -5., 5., " m");
                ui.small("Der Pfeil im Modell zeigt die positive Richtung. Punkte auf der Grundstücksgrenze bleiben stehen.");
                let da = self.netz.quer != 0. || self.netz.dz != 0.;
                if ui
                    .add_enabled(da, egui::Button::new("Kante versetzen"))
                    .clicked()
                {
                    out = Some(Eingriff::KanteVersetzen {
                        von: von.clone(),
                        bis: bis.clone(),
                        quer: self.netz.quer,
                        dz: self.netz.dz,
                        zug: self.netz.zug,
                    });
                }
                if self
                    .params
                    .edges
                    .iter()
                    .any(|e| *e == [a, b] || *e == [b, a])
                    && ui.button("Kante lösen").clicked()
                {
                    out = Some(Eingriff::KanteLoesen { von, bis });
                    self.netz.kante = None;
                }
                ui.separator();
            } else {
                self.netz.kante = None;
            }
        }
        if let Some(e) = self.diagonal_panel(ui) {
            out = Some(e);
        }
        let t = &self.current.surface;
        for &[a, b] in &self.params.edges {
            let (Some(a), Some(b)) = (t.points.get(a), t.points.get(b)) else {
                continue;
            };
            let text = format!("{} → {} · {} m", a.code, b.code, meter(a.p.dist(b.p)));
            let ist = [a.code.clone(), b.code.clone()];
            if ui
                .selectable_label(self.netz.kante.as_ref() == Some(&ist), text)
                .clicked()
            {
                self.netz.kante = Some(ist);
            }
        }
        if self.hill && self.params.zone.is_none() {
            ui.small("Bei der ersten freien Kante entfallen die künstlichen H1-Rasterlinien.");
        }
        out
    }
    /// Freie Diagonalen mit Einfluss auf die Menge, zum Drehen oder Festhalten.
    fn diagonal_panel(&mut self, ui: &mut Ui) -> Option<Eingriff> {
        let mut out = None;
        let t = &self.current.surface;
        let code = |v: [usize; 2]| v.map(|k| t.points[k].code.clone());
        let gewaehlt = self.netz.diagonale.as_ref();
        let gewaehlt = self
            .netz
            .diagonalen
            .iter()
            .find(|d| Some(&code(d.kante)) == gewaehlt)
            .copied();
        if let Some(d) = gewaehlt {
            let ([von, bis], [a, b]) = (code(d.kante), code(d.gegen));
            ui.separator();
            ui.label(bold(format!("Freie Diagonale {von} – {bis}"), 15.));
            ui.label(format!(
                "Gedreht läge das Gelände zwischen {a} und {b} {}, der Unterschied beträgt {} m³.",
                if d.volumen > 0. { "höher" } else { "tiefer" },
                meter(d.volumen.abs())
            ));
            ui.horizontal(|ui| {
                if ui.button("Diagonale drehen").clicked() {
                    out = Some(Eingriff::DiagonaleDrehen {
                        von: von.clone(),
                        bis: bis.clone(),
                    });
                }
                if ui.button("Festhalten").clicked() {
                    out = Some(Eingriff::KanteErzwingen {
                        von: von.clone(),
                        bis: bis.clone(),
                        verbinden: false,
                    });
                }
            });
        }
        let gross = self
            .netz
            .diagonalen
            .iter()
            .filter(|d| d.offen && d.volumen.abs() >= 0.005)
            .take(LISTE)
            .map(|d| (code(d.kante), d.volumen))
            .collect::<Vec<_>>();
        if !gross.is_empty() {
            ui.separator();
            ui.label(bold("Freie Diagonalen", 15.));
            ui.small("Hier legt keine Bruchkante fest, wie das Viereck geteilt ist. Die Menge ändert sich beim Drehen um den genannten Wert.");
            for (c, v) in gross {
                let ist = self.netz.diagonale.as_ref() == Some(&c);
                let text = format!("{} – {} · {} m³", c[0], c[1], meter(v.abs()));
                if ui.selectable_label(ist, text).clicked() {
                    self.netz.diagonale = Some(c);
                    self.netz.kante = None;
                }
            }
            ui.separator();
        }
        if out.is_some() {
            self.netz.diagonale = None;
        }
        out
    }
    fn linien_panel(&mut self, ui: &mut Ui) -> Option<Eingriff> {
        ui.label(bold("Höhenlinie", 19.));
        ui.label("Punkte gleicher Höhe setzen und als Kante erzwingen.");
        if ui.button("Höhenlinie zeichnen").clicked() {
            if self.netz.hoehe == 0. {
                self.netz.hoehe = bounds(&self.current.surface).0[2].round();
            }
            self.zeichnen(Art::Hoehenlinie);
        }
        let flach = self.current.waagrechte();
        if flach > 0 {
            ui.colored_label(
                egui::Color32::from_rgb(145, 71, 7),
                format!("{flach} Dreiecke liegen waagrecht zwischen Punkten derselben Höhenlinie. Kuppen, Mulden und Rinnen mit Höhenpunkten ergänzen."),
            );
        }
        ui.small(
            "Aus einer CSV-Datei liest der Standortdialog Höhenlinien mit H;Höhe;X;Y;X;Y;… ein.",
        );
        None
    }
    fn loch_panel(&mut self, ui: &mut Ui) -> Option<Eingriff> {
        let mut out = None;
        ui.label(bold("Aussparung", 19.));
        ui.label("Fläche ohne Gelände, zum Beispiel für ein Gebäude oder eine getrennt geplante Baugrube. Kein Dreieck reicht hinein.");
        if ui.button("Aussparung zeichnen").clicked() {
            self.zeichnen(Art::Aussparung);
        }
        let t = &self.current.surface;
        for (k, ring) in t.hole_rings().iter().enumerate() {
            ui.horizontal(|ui| {
                ui.label(format!("{} · {} m²", k + 1, meter(platte::flaeche(ring))));
                if k >= self.current.grund.holes.len() {
                    if ui.button("Entfernen").clicked() {
                        out = Some(Eingriff::AussparungEntfernen { nummer: k + 1 });
                    }
                } else {
                    ui.colored_label(SUB, "aus dem Bestand");
                }
            });
        }
        ui.label(format!("Gelände im Grundriss {} m²", meter(t.net_area())));
        ui.small("Ecken unter Höhenpunkt verschieben. Die Aussparung darf den Rand des Grundstücks nicht berühren.");
        out
    }
    fn grenz_panel(&mut self, ui: &mut Ui) -> Option<Eingriff> {
        let mut out = None;
        ui.label(bold("Bearbeitungsgrenze", 19.));
        ui.label("Außerhalb und auf der Grenze bleiben Höhen und Kanten unverändert.");
        let ring = self.params.zonenring(&self.current.surface);
        if let Some(r) = &ring {
            ui.label(format!(
                "{} Ecken · {} m²",
                r.len(),
                meter(platte::flaeche(r))
            ));
            if ui.button("Grenze aufheben").clicked() {
                out = Some(Eingriff::GrenzeAufheben {});
            }
        }
        let name = if ring.is_some() {
            "Grenze neu zeichnen"
        } else {
            "Grenze zeichnen"
        };
        if ui.button(name).clicked() {
            self.zeichnen(Art::Grenze);
        }
        if ring.is_none() || self.params.schuetzt_bauten() {
            ui.small("Neue Stützmauern und Baugruben mit ihren Flanken müssen innerhalb liegen. Was hinausreicht, bleibt unverändert, bis du die Grenze aufhebst.");
        } else {
            ui.colored_label(
                egui::Color32::from_rgb(145, 71, 7),
                "Diese Grenze stammt aus einer älteren Fassung und schützt nur das Geländenetz. Neu zeichnen, um auch Stützmauern und Baugruben zu schützen.",
            );
        }
        out
    }
    fn abfrage_panel(&mut self, ui: &mut Ui) {
        ui.label(bold("Höhe und Profil", 19.));
        ui.label("Einen Ort anklicken. Mit jedem weiteren Punkt entsteht ein Profil.");
        let mut weg = None;
        for (i, p) in self.netz.messung.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                xy(ui, p, &format!("{}", i + 1));
                if ui.button("−").on_hover_text("Punkt entfernen").clicked() {
                    weg = Some(i);
                }
            });
        }
        if let Some(i) = weg {
            self.netz.messung.remove(i);
        }
        if !self.netz.messung.is_empty() && ui.button("Neue Abfrage").clicked() {
            self.netz.messung.clear();
        }
        let stock = self.base.land.as_ref().unwrap();
        let (t, tin) = (&self.current.surface, &self.current.tin);
        if let Some(&p) = self.netz.messung.last() {
            ui.separator();
            ui.label(bold(format!("Punkt {}", self.netz.messung.len()), 15.));
            let alt = abfrage::stelle(stock, &self.stock_tin, p);
            match abfrage::stelle(t, tin, p) {
                Some(s) => {
                    ui.label(bold(format!("Planung   {} m", meter(s.hoehe)), 16.).color(TEAL));
                    if let Some(a) = &alt {
                        ui.label(format!(
                            "Bestand   {} m   ·   Δ {} m",
                            meter(a.hoehe),
                            meter(s.hoehe - a.hoehe)
                        ));
                    }
                    for g in &s.gefaelle {
                        ui.label(g.text());
                    }
                    if s.gefaelle.len() > 1 {
                        ui.small("An einer Kante gelten beide Flächen.");
                    }
                }
                None => {
                    ui.colored_label(
                        RED,
                        "Kein Gelände. Ausgespart oder außerhalb des Grundstücks.",
                    );
                }
            }
            self.baugrund_an(ui, p); // LAND-06
        }
        if self.netz.messung.len() > 1 {
            ui.separator();
            match abfrage::profil(t, tin, &self.netz.messung) {
                Ok(q) => {
                    ui.label(bold(format!("Profil   {} m", meter(q.laenge)), 15.));
                    if let Some([lo, hi]) = q.grenzen() {
                        ui.label(format!("Höhen {} bis {} m", meter(lo), meter(hi)));
                    }
                    ui.label(format!(
                        "Größte Neigung im Profil {} %",
                        meter(q.steilste())
                    ));
                    for [a, b] in q.luecken() {
                        ui.colored_label(
                            SUB,
                            format!("Ohne Gelände von {} bis {} m", meter(a), meter(b)),
                        );
                    }
                }
                Err(e) => {
                    ui.colored_label(RED, e);
                }
            }
        }
    }
    /// Zeilen für „Änderungen prüfen“.
    pub(super) fn netz_aenderungen(&self) -> Vec<(String, Option<String>, Option<String>)> {
        let (old, new) = (&self.original, &self.params);
        let mut out = vec![];
        let grund = &self.current.grund;
        for k in old
            .moves
            .keys()
            .chain(new.moves.keys())
            .collect::<std::collections::BTreeSet<_>>()
        {
            if old.moves.get(k) != new.moves.get(k) {
                let ort = |f: &Forms| {
                    let p = f.moves.get(k).copied().unwrap_or(grund.points[*k].p);
                    Some(format!("X {} · Y {} m", meter(p.x), meter(p.y)))
                };
                out.push((
                    format!("{} · Lage", grund.points[*k].code),
                    ort(old),
                    ort(new),
                ));
            }
        }
        let (a, b) = (
            self.before.surface.hole_rings(),
            self.current.surface.hole_rings(),
        );
        for i in 0..a.len().max(b.len()) {
            if a.get(i) != b.get(i) {
                let text =
                    |r: &Vec<Pt>| format!("{} Ecken · {} m²", r.len(), meter(platte::flaeche(r)));
                out.push((
                    format!("Aussparung {}", i + 1),
                    a.get(i).map(text),
                    b.get(i).map(text),
                ));
            }
        }
        let (a, b) = (
            old.zonenring(&self.before.surface),
            new.zonenring(&self.current.surface),
        );
        if a != b {
            let text = |f: &Forms, r: &Vec<Pt>| {
                format!(
                    "{} Ecken · {} m² · {} Hilfspunkte",
                    r.len(),
                    meter(platte::flaeche(r)),
                    f.hilfspunkte().len()
                )
            };
            out.push((
                "Bearbeitungsgrenze".into(),
                a.as_ref().map(|r| text(old, r)),
                b.as_ref().map(|r| text(new, r)),
            ));
        }
        out
    }
    /// Neue Vorschau nur annehmen, wenn sie die Bearbeitungsgrenze achtet.
    /// Rücknahme und Projektstand führen immer zu einem geprüften Stand.
    pub(super) fn grenze_achten(&self, neu: &Study) -> R<()> {
        if self.params == self.original || self.params == self.netz.stand {
            return Ok(());
        }
        netz::bewacht(&self.current, neu).map(|_| ())
    }
}
