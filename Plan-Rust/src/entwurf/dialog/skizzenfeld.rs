//! Handskizze im Entwurfsstudio. Änderungen bleiben bis zur Bestätigung lokal.
use super::super::{
    linien::{self, dist, project},
    skizze::Sketch,
};
use super::*;
use egui::{Color32, Pos2, Rect, Sense};
use std::sync::Arc;
mod ausschnitt;
#[cfg(test)]
mod bildserie;
mod bildarbeit;
mod einrichtung;
use bildarbeit::Schritt;
mod aufteilungen;
mod bleistift;
mod beschriftung;
mod masse;
mod masskette;
mod moebelauswahl;
mod oeffnung;
mod probe;
mod raumliste;
mod raumplan;
mod rechteck;
pub(super) mod schnellstart;
mod stellen;
mod zugangswahl;
mod wunsch;
// Skizze, sichtbarer Ausschnitt und dazugehöriges Original bilden
// auch beim Zurückgehen über einen Bildwechsel einen gemeinsamen Stand.
type State = (Sketch, Option<Arc<Photo>>, Option<Arc<Photo>>);
#[derive(Default, Copy, Clone, PartialEq)]
enum Tool {
    #[default]
    Pen,
    Corner,
    Move,
    Split,
    Remove,
    Wall,
    Door,
    Window,
    Measure,
    Kontrolle,
    Crop,
    Teil,
    Label,
}
#[derive(Default)]
pub(super) struct Pad {
    state: State,
    past: Vec<State>,
    future: Vec<State>,
    texture: Option<egui::TextureHandle>,
    original: Option<(std::sync::Weak<Photo>, Arc<crate::papierplan::Grau>)>,
    fein: bool,
    tool: Tool,
    pending: Vec<XY>,
    drag: Option<XY>,
    stroke: Vec<XY>,
    hidden: bool,
    folge: bool,
    kontrast: bool,
    texte: beschriftung::Umfang,
    zeige_oeffnung: bool,
    spur: Option<linien::strich::Vorschlag>,
    rechteck: Option<rechteck::Vorschau>,
    masseingabe: Option<masskette::Vorschau>,
    ratio: f64,
    use_ratio: bool,
    selected: Option<usize>,
    preview: Option<Proposal>,
    spatial: bool,
    keller_zeigen: bool,
    arbeit: Option<bildarbeit::Arbeit>,
    startbild: Option<std::path::PathBuf>,
    mehrere_grundrisse: bool,
    initialized: bool,
    teilung: raumplan::Eingabe,
    varianten: Option<aufteilungen::Vergleich>,
    hilfe: wunsch::Hilfe,
    bilanz: Option<raumplan::Bilanz>,
    tuerwahl: Option<zugangswahl::Auswahl>,
    blatt: ausschnitt::Ausschnitt,
    ausstattung: einrichtung::Ausstattung,
}
impl Pad {
    pub(super) fn gebunden(&self) -> bool {
        self.hilfe.offen() || self.arbeit.is_some() || self.ausstattung.laeuft()
    }
    pub(super) fn abbrechen(&mut self) -> bool {
        if self.hilfe.abbrechen()
            || self.arbeit.take().is_some()
            || self.spur.take().is_some()
            || self.rechteck.take().is_some()
            || self.masseingabe.take().is_some()
            || self.tuerwahl.take().is_some()
        {
            return true;
        }
        if self.ausstattung.laeuft() {
            self.ausstattung = Default::default();
            return true;
        }
        if self.preview.take().is_some() {
            self.spatial = false;
            self.ausstattung = Default::default();
            return true;
        }
        if !self.pending.is_empty() || self.drag.is_some() || !self.stroke.is_empty() {
            if self.tool == Tool::Move && self.drag.is_some() && self.stroke.len() > 1 {
                self.history(false);
            } else {
                self.reset_tool(self.tool);
            }
            return true;
        }
        false
    }
    /// Lokale Schritte der Skizze bleiben getrennt von der Projekthistorie.
    pub(super) fn tasten(&mut self, c: &Context) -> bool {
        if self.gebunden()
            || self.folge
            || self.spur.is_some()
            || self.rechteck.is_some()
            || self.masseingabe.is_some()
            || self.drag.is_some()
            || self.preview.is_some()
        {
            return false;
        }
        let mut schritt = None;
        c.input_mut(|i| {
            use egui::{Key, Modifiers};
            if i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z)
                || i.consume_key(Modifiers::COMMAND, Key::Y)
            {
                schritt = Some(true)
            } else if i.consume_key(Modifiers::COMMAND, Key::Z) {
                schritt = Some(false)
            }
        });
        if let Some(redo) = schritt {
            if !redo && self.pending.pop().is_some() {
                return true;
            }
            if if redo {
                !self.future.is_empty()
            } else {
                !self.past.is_empty()
            } {
                self.history(redo);
            }
            return true;
        }
        false
    }
    fn oeffnung_beziehen(&mut self, ui: &mut Ui) -> R<()> {
        let skizze = &mut self.state.0;
        if skizze.locked || skizze.lines.cuts.is_empty() {
            return Ok(());
        }
        let mut nr = self
            .selected
            .or_else(|| skizze.referenztuer())
            .unwrap_or(0)
            .min(skizze.lines.cuts.len() - 1);
        let label = |n: usize| {
            let (wand, _, _, fenster) = skizze.lines.cuts[n];
            let art = if fenster { "Fenster" } else { "Tür" };
            format!("{art} {} an Wand {}", n + 1, wand + 1)
        };
        let mut wahl = None;
        let mut feld = |ui: &mut Ui| {
            egui::ComboBox::from_id_salt("skizze_bezug_loch")
                .selected_text(label(nr))
                .show_ui(ui, |ui| {
                    for j in 0..skizze.lines.cuts.len() {
                        ui.selectable_value(&mut nr, j, label(j));
                    }
                });
            self.selected = Some(nr);
            ui.horizontal_wrapped(|ui|{
                if ui.button("Breite als Maßstab").on_hover_text("Die markierten Laibungen ersetzen die Bezugsstrecke. Danach die gemessene Breite eingeben.").clicked(){
                    wahl=Some(false);
                }
                if !skizze.lines.cuts[nr].3 && ui.button("90 cm annehmen").on_hover_text("Alle Maße im Entwurf beruhen vorläufig auf einer angenommenen Türbreite von 90 cm.").clicked(){
                    wahl=Some(true)
                }
            });
            if !skizze.reference.is_empty() {
                ui.small("Ersetzt den bisherigen Maßstab. Kontrollmaß erneut prüfen.");
            }
        };
        if skizze.reference.is_empty() && skizze.length == 0. {
            ui.label(bold("Mit einer Öffnung beginnen", 15.));
            feld(ui);
        } else {
            ui.collapsing("Öffnung als neuen Maßstab wählen", feld);
        }
        if let Some(annahme) = wahl {
            skizze.oeffnungsbezug(nr, annahme)?;
            self.reset_tool(Tool::Move);
        }
        Ok(())
    }

    pub(super) fn geschoss(&self, b: &Book) -> String {
        let ix = if self.initialized {
            self.state.0.level
        } else {
            b.index()
        };
        if ix >= b.house.as_ref().map_or(1, |h| h.levels.len()) {
            "Neues Geschoss".into()
        } else {
            b.level_name(ix).to_owned()
        }
    }

    fn erkennen(&mut self) -> R<()> {
        let img = &self.state.1.as_ref().ok_or("Zuerst das Bild laden.")?.gray;
        let found = linien::detect(img, self.state.0.room)?;
        self.gefunden(found);
        Ok(())
    }

    fn gefunden(&mut self, found: linien::Lines) {
        // Bei einer weiteren Auswahl auf demselben Blatt bleibt die
        // Nullmarke des Bildes unverändert, auch bei Drehung und Kontrollmaß.
        if self.tool == Tool::Teil {
            self.state.0.auswahl_ausrichten(&found);
            if self.folge {
                self.teilung = Default::default();
                self.bilanz = None;
                self.state.0.locked = false;
                self.folge = false;
            }
        }
        self.hilfe = Default::default();
        self.state.0.lines = found;
        self.state.0.profile.clear();
        self.state.0.stroke.clear();
        self.state.0.labels.clear();
        self.state.0.soll.clear();
        self.selected = None;
        self.reset_tool(Tool::Move);
    }

    fn weiterer_teil(&mut self) {
        self.folge = true;
        self.hidden = false;
        self.spatial = false;
        self.past.clear();
        self.future.clear();
        self.reset_tool(Tool::Teil);
    }

    fn uebernehmen(&mut self, p: &mut Plan) -> R<()> {
        if self.tuerwahl.is_some() {
            return Err("Die neue Innentür zuerst prüfen oder verwerfen.".into());
        }
        if self.ausstattung.laeuft() {
            return Err("Die Einrichtung läuft noch. Ergebnis abwarten oder abbrechen.".into());
        }
        let built = self.preview.as_ref().ok_or("Entwurf zuerst prüfen.")?;
        if built.epoch != p.revision.epoch() {
            self.preview = None;
            return Err("Modell geändert. Vorschau erneut prüfen.".into());
        }
        p.floor_change_ready()?;
        p.commit_identified(built.doc.clone(), built.book.clone(), false)?;
        p.select(None);
        if self.state.0.hausaufbau.is_some() {
            p.bau.inputs = None;
            p.bau.gap = 0.;
            p.bau.cap = true;
            p.height = p.current_height();
            p.perspective = true;
        }
        p.fit = true;
        p.note(
            "Handskizze übernommen · Strg+Z nimmt den Schritt zurück.",
            false,
        );
        self.preview = None;
        self.ausstattung = Default::default();
        Ok(())
    }

    fn reset_tool(&mut self, tool: Tool) {
        self.mehrere_grundrisse = false;
        self.blatt.werkzeug();
        self.pending.clear();
        self.stroke.clear();
        self.drag = None;
        self.tool = tool;
    }
    fn record(&mut self, before: State) {
        self.tuerwahl = None;
        self.teilung.ersetzen = false;
        self.bilanz = None;
        if self.past.len() >= 40 {
            self.past.remove(0);
        }
        self.past.push(before);
        self.future.clear();
        self.preview = None;
    }
    fn history(&mut self, redo: bool) {
        self.tuerwahl = None;
        self.teilung.ersetzen = false;
        self.bilanz = None;
        let (from, to) = if redo {
            (&mut self.future, &mut self.past)
        } else {
            (&mut self.past, &mut self.future)
        };
        if let Some(s) = from.pop() {
            if !same(&s.1, &self.state.1) {
                self.blatt = Default::default();
            }
            to.push(std::mem::replace(&mut self.state, s));
            self.texture = None;
            self.preview = None;
            self.selected = None;
        }
        self.reset_tool(Tool::Move);
    }
    fn source(&mut self, img: Option<Arc<Photo>>, ix: usize) {
        self.teilung = Default::default();
        self.varianten = None;
        self.hilfe = Default::default();
        self.spur = None;
        self.rechteck = None;
        self.masseingabe = None;
        self.tuerwahl = None;
        self.bilanz = None;
        self.blatt = Default::default();
        self.folge = false;
        self.state = (
            Sketch {
                level: ix,
                room: self.state.0.room,
                innen: self.state.0.innen,
                ..Default::default()
            },
            img,
            self.state.2.clone(),
        );
        self.texture = None;
        self.selected = None;
        self.hidden = false;
        self.reset_tool(if self.state.1.is_some() {
            Tool::Corner
        } else {
            Tool::Pen
        });
    }
    fn size(&self) -> XY {
        self.state.1.as_ref().map_or([1200., 900.], |g| {
            [g.gray.width() as f64, g.gray.height() as f64]
        })
    }
    fn cut(&mut self) -> R<()> {
        let photo = Self::entzerren(
            self.state.1.as_deref(),
            &self.pending,
            self.use_ratio.then_some(self.ratio),
        )?;
        self.source(Some(Arc::new(photo)), self.state.0.level);
        Ok(())
    }
    pub(super) fn controls(
        &mut self,
        ui: &mut Ui,
        p: &mut Plan,
        plot: &mut Option<Plot>,
    ) -> R<bool> {
        if !self.initialized {
            self.state.0.level = p.book.index();
            self.initialized = true;
        }
        if let Some(pfad) = self.startbild.take() {
            self.starten(ui, Schritt::Laden(pfad))?;
        }
        let before = self.state.clone();
        let epoch = p.revision.epoch();
        let folge = self.folge;
        // Die nächste Aktion bleibt auch bei langen Raumlisten außerhalb des
        // Scrollbereichs. Erst die aktiven Felder geben sie tatsächlich frei.
        let vorschau = self.preview.is_some();
        let platz = ui.available_rect_before_wrap();
        let hoehe = if vorschau || self.masseingabe.is_some() { 92. } else { 56. };
        let mut unten = platz;
        unten.min.y = (unten.max.y - hoehe).max(platz.min.y);
        let mut fuss = ui.new_child(
            egui::UiBuilder::new()
                .id_salt(("Skizzenaktion", vorschau))
                .max_rect(unten),
        );
        fuss.spacing_mut().item_spacing.y = 6.;
        let result = egui::ScrollArea::vertical()
            .id_salt(("Handskizze", vorschau, self.gebunden(), self.folge, self.masseingabe.is_some(), self.tuerwahl.is_some()))
            .max_height((unten.top() - platz.top() - 4.).max(1.))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = 9.;
                self.fields(ui, &mut fuss, p, plot)
            })
            .inner;
        if !folge
            && p.revision.epoch() == epoch
            && (self.state.0 != before.0 || !same(&before.1, &self.state.1))
        {
            self.record(before);
        }
        result
    }
    fn fields(
        &mut self,
        ui: &mut Ui,
        fuss: &mut Ui,
        p: &mut Plan,
        plot: &mut Option<Plot>,
    ) -> R<bool> {
        ui.label(bold("Handskizze", 18.));
        if let Some(b) = self.preview.as_mut() {
            if b.epoch != p.revision.epoch() {
                self.tuerwahl = None;
                self.preview = None;
                self.ausstattung = Default::default();
                self.bilanz = None;
                return Err("Modell geändert. Vorschau erneut prüfen.".into());
            }
            if self.ausstattung.weiter(ui, b)? {
                return Ok(false);
            }
        } else {
            self.ausstattung = Default::default();
            self.tuerwahl = None;
        }
        if self.tuer_zeigen(ui, fuss, p, plot.as_ref())? {
            return Ok(false);
        }
        if self.arbeit.is_some() {
            self.fortsetzen(ui, p, plot.as_ref())?;
            return Ok(false);
        }
        if self.hilfe.offen() {
            if self
                .hilfe
                .weiter(ui, p, &mut self.state.0, &mut self.teilung, plot.as_ref())?
            {
                self.reset_tool(Tool::Move);
                self.bilanz = None;
            }
            return Ok(false);
        }
        if self.folge {
            ui.label("Übernommen. Auf demselben Blatt einen weiteren Teil anklicken. Maßstab, Drehung und Lage bleiben erhalten.");
            if self.state.0.assumed {
                ui.colored_label(RED, "Der Maßstab beruht weiter auf einer Annahme.");
            }
            fuss.separator();
            return Ok(primary(fuss, "Fertig"));
        }
        if self.masskette_zeigen(ui, fuss) || self.vorschau_kanten(ui) || self.rechteck_zeigen(ui) {
            return Ok(false);
        }
        if let Some(built) = &mut self.preview {
            let haus = self.state.0.hausaufbau.is_some();
            let ix = if haus {
                built.book.index()
            } else {
                self.state.0.level
            };
            let plan = built
                .book
                .house
                .as_ref()
                .map_or(&built.doc, |h| h.doc(&built.doc, ix));
            let old = p
                .book
                .house
                .as_ref()
                .filter(|h| ix < h.levels.len())
                .map_or(&p.doc, |h| h.doc(&p.doc, ix));
            let new = |w: &&Item| !old.items.iter().any(|o| o.id == w.id);
            let bilanz = self
                .bilanz
                .get_or_insert_with(|| raumplan::Bilanz::neu(&self.state.0, plan, &built.book, ix));
            bilanz.kopf(ui, &built.book.level_name(ix));
            if !self.state.0.room
                && !self.state.0.innen
                && !self.state.0.lines.inside.is_empty()
                && bilanz.getrennt()
                && ui.button("Innentür vorschlagen …")
                    .on_hover_text("Eine neue Verbindung zwischen Raumgruppen prüfen. Bereits gezeichnete Türen bleiben erhalten.")
                    .clicked()
            {
                self.tuer_suchen(p, self.teilung.innentuer.unwrap_or(0.90))?;
                return Ok(false);
            }
            ui.label(format!(
                "Neu · {} Wände und {} Öffnungen",
                plan.items
                    .iter()
                    .filter(new)
                    .filter(|w| w.kind == Kind::Wall)
                    .count(),
                plan.items
                    .iter()
                    .filter(new)
                    .filter(|w| w.kind.is_opening())
                    .count()
            ));
            if haus {
                if let Some(h) = &built.book.house {
                    ui.separator();
                    ui.label(bold("Vorschlag für das Haus", 15.));
                    for i in (0..h.levels.len()).rev() {
                        let eg = if i == ix {
                            " · gezeichnet"
                        } else {
                            " · abgeleitet"
                        };
                        let hoehe = format!("{:.2}", h.levels[i].clear).replace('.', ",");
                        ui.label(format!("{} · {hoehe} m{eg}", built.book.level_name(i)));
                    }
                    if let Some(optionen) = self.state.0.hausaufbau {
                        if self.spatial && optionen.keller && h.datum.ground > 0 {
                            ui.checkbox(&mut self.keller_zeigen, "Keller in 3D zeigen")
                                .on_hover_text("Ändert nur die Ansicht. Das Untergeschoss wird immer mit übernommen.");
                            if !self.keller_zeigen {
                                ui.small("Ansicht ab EG · Der Keller bleibt im Modell.");
                            }
                        }
                        optionen.umfang(ui);
                    }
                }
            } else {
                ui.label("Die vorhandenen Bauteile bleiben erhalten. Maße, Fenster und Türen vor der Übernahme prüfen.");
            }
            if self.state.0.innen {
                ui.label("Die Linien der Skizze liegen auf den Innenseiten der Wände.");
            }
            if self.state.0.assumed {
                ui.colored_label(RED, "Maßstab angenommen");
            }
            if let (Ok(Some(k)), Ok(f)) = (self.state.0.abgleich(), self.state.0.scale()) {
                ui.label(k.hinweis(f).replace('.', ","));
            }
            if self.state.1.is_some() {
                ui.label("Der sichtbare Bildausschnitt wird lokal im Projekt gespeichert.");
            }
            if let Some(j) = bilanz.zeigen(ui) {
                self.selected = Some(j);
                self.preview = None;
                self.spatial = false;
                self.reset_tool(Tool::Move);
                return Ok(false);
            }
            if self
                .ausstattung
                .zeigen(ui, built, &self.state.0, ix, &self.teilung.moebel)?
            {
                return Ok(false);
            }
            fuss.separator();
            let weiter = fuss.horizontal(|ui| {
                ui.checkbox(&mut self.spatial, "3D-Vorschau");
                ui.button("Weiterzeichnen").clicked()
            }).inner;
            let done = primary(fuss, "Ins Modell übernehmen");
            let more = !haus
                && self.state.2.is_some()
                && ui.button("Übernehmen und nächsten Plan wählen").clicked();
            let teil=!haus && self.state.1.is_some() && !self.state.0.innen &&
                ui.button(if self.state.0.room{"Übernehmen und weiteren Raum wählen"}else{"Übernehmen und weiteren Gebäudeteil wählen"})
                .on_hover_text("Ein weiterer Bereich aus derselben Zeichnung auf diesem Geschoss. Die Lage zum ersten Teil bleibt erhalten.").clicked();
            if done || more || teil {
                self.uebernehmen(p)?;
                if teil {
                    self.weiterer_teil();
                    *plot = None;
                    return Ok(false);
                }
                if more {
                    let ix = p.book.house.as_ref().map_or(1, |h| h.levels.len());
                    self.source(self.state.2.clone(), ix);
                    self.past.clear();
                    self.future.clear();
                    self.preview = None;
                    self.spatial = false;
                    *plot = None;
                    self.reset_tool(Tool::Crop);
                    return Ok(false);
                }
                return Ok(true);
            }
            if weiter {
                self.preview = None;
                self.spatial = false;
            }
            return Ok(false);
        }
        ui.add_enabled_ui(!self.state.0.locked,|ui|{
            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.state.0.room, false, "Gebäude");
                ui.selectable_value(&mut self.state.0.room, true, "Einzelraum");
            });
            let skizze=&mut self.state.0;
            if skizze.room {
                ui.horizontal_wrapped(|ui|{
                    ui.selectable_value(&mut skizze.innen,false,"Wandachsen");
                    ui.selectable_value(&mut skizze.innen,true,"Lichte Raummaße");
                });
                if skizze.innen {
                    let wert=format!("{:.1}",50.*skizze.widths[0]).replace('.',",");
                    ui.small(format!("Die Wandachsen liegen {wert} cm außerhalb des gezeichneten Raums."));
                } else if skizze.lines.cuts.iter().any(|&(i,_,w,_)| skizze.lines.edges().nth(i).is_some_and(|[a,b]|w>=dist(a,b)*0.999)) {
                    ui.colored_label(RED,"Die Öffnung reicht bis zur Ecke. Bei einer Messung von innen „Lichte Raummaße“ wählen.");
                }
            }else{skizze.innen=false;}
        });
        if self.hilfe.start(ui, p, &self.state.0, &self.teilung)? {
            return Ok(false);
        }
        let levels = p.book.house.as_ref().map_or(1, |h| h.levels.len());
        egui::ComboBox::from_id_salt("skizze_geschoss")
            .selected_text(if self.state.0.level == levels {
                "Neues Geschoss".into()
            } else {
                p.book.level_name(self.state.0.level)
            })
            .show_ui(ui, |ui| {
                for ix in 0..levels {
                    ui.selectable_value(&mut self.state.0.level, ix, p.book.level_name(ix));
                }
                if !p.doc.items.is_empty() {
                    ui.selectable_value(&mut self.state.0.level, levels, "Neues Geschoss darüber");
                }
            });
        if self.state.0.level != p.book.index() {
            ui.small("Die aktive Ansicht bleibt beim Übernehmen auf dem bisherigen Geschoss.");
        }
        if !self.state.0.locked {
            if let Some(datei) = self.ablegen(ui)? {
                self.starten(ui, Schritt::Laden(datei))?;
                return Ok(false);
            }
            if self.state.1.is_none() {
                ui.small("JPEG oder PNG direkt ins Fenster ziehen.");
            }
            if ui.button("Foto oder Zeichnung laden …").clicked() {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("Bild", &["jpg", "jpeg", "png"])
                    .pick_file()
                {
                    self.starten(ui, Schritt::Laden(path))?;
                    return Ok(false);
                }
            }
            if self.state.1.is_some() {
                if ui.button("Ausschnitt und Ausrichtung").clicked() {
                    self.reset_tool(Tool::Crop);
                }
                if self.tool == Tool::Crop {
                    if self.mehrere_grundrisse {
                        ui.strong("Welchen Grundriss möchtest du übernehmen?");
                        ui.label("Das Blatt enthält mehrere Wandgruppen. Grenze zuerst einen Grundriss ein.");
                    }
                    ui.label("Vier Ecken des Ausschnitts ab oben links im Uhrzeigersinn setzen. Die erste Seite wird waagerecht.");
                    if self.vollbild().is_some() {
                        ui.checkbox(&mut self.fein,"Details aus dem Original verwenden")
                            .on_hover_text("Erst entzerren, dann auf die Arbeitsgröße verkleinern. Hilft bei kleinen Bereichen und feinen Bleistiftlinien.");
                    }
                    ui.checkbox(&mut self.use_ratio, "Seitenverhältnis vorgeben");
                    if self.use_ratio {
                        number(ui, "Breite / Höhe", &mut self.ratio, 0.2..=5.);
                    } else {
                        ui.small("Das Seitenverhältnis wird aus dem Foto geschätzt.");
                    }
                    if ui
                        .add_enabled(
                            self.pending.len() == 4,
                            egui::Button::new("Entzerren und zuschneiden"),
                        )
                        .clicked()
                    {
                        self.starten(ui, Schritt::Zuschneiden)?;
                        return Ok(false);
                    }
                    if ui.button("Punkte neu setzen").clicked() {
                        self.pending.clear();
                    }
                }
                if ui.button("Ganzes Blatt wieder anzeigen").clicked() {
                    self.source(self.state.2.clone(), self.state.0.level);
                }
                if !self.state.0.lines.ring.is_empty()
                    && ui.button("Umriss neu nachziehen").clicked()
                {
                    self.state.0.lines = Default::default();
                    self.state.0.profile.clear();
                    self.state.0.stroke.clear();
                    self.state.0.labels.clear();
                    self.state.0.soll.clear();
                    self.reset_tool(Tool::Corner);
                }
                let beschriftung = if self.state.0.room {
                    "Raum im Bild wählen"
                } else {
                    "Gebäudeteil wählen"
                };
                if ui.selectable_label(self.tool==Tool::Teil,beschriftung)
                    .on_hover_text("In einen geschlossenen Raum der Zeichnung klicken. Ersetzt die Linien im Entwurf. Mit Zurück wiederherstellbar.").clicked(){
                    self.hidden=false;
                    self.reset_tool(Tool::Teil);
                }
                if ui.button("Wände vorschlagen").on_hover_text("Ersetzt die gezeichneten Linien im Ausschnitt. Mit Zurück wiederherstellbar.").clicked() {
                    self.starten(ui,Schritt::Vorschlag)?;
                    return Ok(false);
                }
                let l = &self.state.0.lines;
                if l.ring.len() >= 3
                    && l.inside.is_empty()
                    && l.cuts.is_empty()
                    && l.luecken.is_empty()
                    && self.tool != Tool::Crop
                {
                    if ui.button("Linien an meinen Ecken suchen").on_hover_text("Für blasse oder schräg gezeichnete Umrisse. Die eigene Kontur bleibt bis zur Übernahme stehen.").clicked(){
                        self.starten(ui,Schritt::Spur(l.ring.clone(),false))?;
                        return Ok(false)
                    }
                    if self.state.0.innen {
                        ui.small("Bei lichten Maßen an den Innenkanten entlang zeichnen. Für die Achsensuche zwischen zwei Strichen zuerst die lichten Raummaße ausschalten.");
                    }
                    if !self.state.0.innen && ui.button("Blasse Wandachsen suchen").on_hover_text("Für Wände mit zwei blassen, parallelen Strichen. Nur eine erkennbare Doppellinie ergibt eine Wandachse.").clicked(){
                        self.starten(ui,Schritt::Spur(l.ring.clone(),true))?;
                        return Ok(false)
                    }
                } else if l.ring.is_empty() && self.tool == Tool::Corner {
                    ui.small("Grobe Ecken des Umrisses setzen. Danach kann PLAN den gezeichneten Linien folgen.");
                }
                if self.size().into_iter().any(|v| v < 220.) {
                    ui.small(
                        "Kleine Bildvorlage. Innenwände und Öffnungen bitte selbst einzeichnen.",
                    );
                }
            }
        }
        ui.separator();
        self.oeffnung_beziehen(ui)?;
        self.stellen(ui)?;
        if self.masskette_anbieten(ui)? {
            return Ok(false);
        }
        self.masse(ui);
        if self.rechteck_anbieten(ui)? {
            return Ok(false);
        }
        if self.state.0.room
            && self.state.0.lines.inside.is_empty()
            && self.state.0.labels.is_empty()
            && self.state.0.lines.ring.len() >= 3
        {
            ui.horizontal_wrapped(|ui| {
                ui.label("Einzelraum benennen");
                ui.menu_button("Nutzung wählen", |ui| {
                    for art in [
                        "Schlafen", "Wohnen", "Küche", "Bad", "Büro", "Kind", "Gäste", "Essen",
                        "Atelier", "Flur", "Technik", "Zimmer",
                    ] {
                        if ui.button(art).clicked() {
                            ui.close_menu();
                            return Some(art);
                        }
                    }
                    None
                })
                .inner
                .flatten()
            })
            .inner
            .map(|art| self.state.0.einzelraum_beschriften(art, None))
            .transpose()?;
        }
        if self.varianten_zeigen(ui, p, plot.as_ref())? {
            return Ok(false);
        }
        let sketch = &mut self.state.0;
        ui.checkbox(
            &mut sketch.locked,
            "Außenkontur und ihre Öffnungen fixieren",
        );
        if sketch.locked
            && matches!(
                self.tool,
                Tool::Corner
                    | Tool::Pen
                    | Tool::Split
                    | Tool::Measure
                    | Tool::Kontrolle
                    | Tool::Crop
                    | Tool::Teil
            )
        {
            self.tool = Tool::Wall;
            self.pending.clear();
        }
        self.bilanz = None;
        if let Some(wunsch) = self.teilung.zeigen(ui, sketch, p)? {
            self.starten(ui, Schritt::Aufteilen(wunsch))?;
            return Ok(false);
        }
        if !sketch.lines.cuts.is_empty() {
            ui.separator();
            let count = sketch.lines.cuts.len();
            let i = self.selected.unwrap_or(0).min(count - 1);
            let mut choice = i;
            let wahl = egui::ComboBox::from_id_salt("skizze_loch")
                .selected_text(format!("Öffnung {} von {count}", i + 1))
                .show_ui(ui, |ui| {
                    for (j, (host, _, _, window)) in sketch.lines.cuts.iter().enumerate() {
                        ui.selectable_value(
                            &mut choice,
                            j,
                            format!(
                                "{} · {} an Wand {}",
                                j + 1,
                                if *window { "Fenster" } else { "Tür" },
                                host + 1
                            ),
                        );
                    }
                });
            if std::mem::take(&mut self.zeige_oeffnung) {
                wahl.response.scroll_to_me(Some(egui::Align::Center));
            }
            self.selected = Some(choice);
            if oeffnung::feld(ui, sketch, choice) {
                sketch.oeffnung_entfernen(choice);
                self.selected = None;
            }
        }
        if !sketch.labels.is_empty() {
            ui.separator();
            ui.label("Raum und Sollfläche");
            ui.small("0 m² lässt die Fläche offen. Namen wie Küche, Bad oder Schlafen erlauben eine Einrichtung in der Vorschau.");
            for (i, (_, name)) in sketch.labels.iter_mut().enumerate() {
                let mut ziel = sketch.soll.get(i).copied().unwrap_or_default();
                ui.horizontal_wrapped(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(name)
                            .desired_width((ui.available_width() - 100.).clamp(72., 160.)),
                    );
                    if ui
                        .add(
                            egui::DragValue::new(&mut ziel)
                                .range(0.0..=2000.)
                                .suffix(" m²")
                                .speed(0.1)
                                .max_decimals(2),
                        )
                        .changed()
                    {
                        if sketch.soll.len() <= i {
                            sketch.soll.resize(i + 1, 0.);
                        }
                        sketch.soll[i] = ziel;
                    }
                });
            }
        }
        self.teilung.moebel.waehlen(ui, sketch);
        if sketch.neues_haus(p) {
            let mut aufbau = sketch.hausaufbau.is_some();
            if ui
                .checkbox(&mut aufbau, "Haus mit Geschossen und Dach aufbauen")
                .changed()
            {
                sketch.hausaufbau = aufbau.then(Default::default);
            }
            if let Some(daten) = &mut sketch.hausaufbau {
                ui.small("Die Skizze bildet das Erdgeschoss. Weitere Ebenen sind Annahmen.");
                daten.eingabe(ui);
            }
        } else {
            sketch.hausaufbau = None;
        }
        let mut ausrichten = None;
        ui.collapsing("Annahmen und Lage", |ui| {
            number(ui, "Wandhöhe in m", &mut sketch.height, 2.5..=5.);
            ui.add_enabled_ui(!sketch.locked,|ui|{
                number(ui, "Umriss in m", &mut sketch.widths[0], 0.06..=0.8);
            });
            number(ui, "Innen in m", &mut sketch.widths[1], 0.06..=0.8);
            ui.small("Im Haus gilt die vorhandene Geschosshöhe. Standardhöhen für Türen und Fenster prüfen.");
            ui.add_enabled_ui(!sketch.locked, |ui| {
                number(ui, "Drehung in °", &mut sketch.angle, -360.0..=360.);
                number(ui, "Ecke 1 · X in m", &mut sketch.shift[0], -1000.0..=1000.);
                number(ui, "Ecke 1 · Y in m", &mut sketch.shift[1], -1000.0..=1000.);
                let first = sketch.lines.edges().next();
                if first.is_some() && sketch.scale().is_ok() {
                    let doc = p.book.house.as_ref().filter(|h| sketch.level < h.levels.len())
                        .map_or(&p.doc, |h| h.doc(&p.doc, sketch.level));
                    if sketch.level < levels && !doc.items.is_empty() {
                        ui.label("Wand 1 an Bestand ausrichten");
                        egui::ScrollArea::vertical().max_height(150.).show(ui, |ui| {
                            for w in doc.items.iter().filter(|w| w.kind == Kind::Wall) {
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(format!("Wand {}", w.id));
                                    for (title,x,y) in [("ab Anfang",w.a,w.b),("ab Ende",w.b,w.a)] {
                                        if ui.button(title).clicked(){
                                            ausrichten=Some((x,y));
                                        }
                                    }
                                });
                            }
                        });
                    }
                }
            });
        });
        if let Some((a, b)) = ausrichten {
            sketch.anlegen(a, b)?;
        }
        if p.book.site.is_empty() {
            if ui.button("Grundstück aus GeoJSON …").clicked() {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("Lokale Meter", &["json", "geojson"])
                    .pick_file()
                {
                    *plot = Some(Plot::parse(&quelle::read(&path, 1024 * 1024)?, true)?);
                }
            }
            if plot.is_some() && ui.button("Grundstück lösen").clicked() {
                *plot = None;
            }
        }
        ui.small(format!("Annahmen · Wände {:.0}/{:.0} cm, Höhe {} m. Nummerierte Achsen und Öffnungen prüfen.",sketch.widths[0]*100.,sketch.widths[1]*100.,format!("{:.2}",sketch.height).replace('.',",")));
        fuss.separator();
        if primary(fuss, "Entwurf prüfen") {
            if matches!(self.tool, Tool::Measure | Tool::Kontrolle) && !self.pending.is_empty() {
                return Err("Zweiten Messpunkt setzen oder die Eingabe abbrechen.".into());
            }
            let entwurf = sketch.prepare(p, self.state.1.as_deref(), plot.as_ref())?;
            if self.teilung.moebel.aktiv() {
                let ix = if sketch.hausaufbau.is_some() {
                    entwurf.book.index()
                } else {
                    sketch.level
                };
                self.ausstattung
                    .starten(ui, &entwurf, sketch, ix, &self.teilung.moebel)?;
            }
            self.preview = Some(entwurf);
            self.keller_zeigen = false;
            self.spatial = sketch.hausaufbau.is_some();
        }
        Ok(false)
    }

    pub(super) fn canvas(
        &mut self,
        ui: &mut Ui,
        p: &Plan,
        view: &mut Viewport,
        plot: Option<&Plot>,
    ) -> R<()> {
        if std::mem::take(&mut self.ausstattung.neu) {
            view.piece = None;
        }
        if let Some(model) = &self.preview {
            if self.spatial {
                let ab_eg = !self.keller_zeigen
                    && self.state.0.hausaufbau.is_some_and(|s| s.keller)
                    && model.book.house.as_ref().is_some_and(|h| h.datum.ground > 0);
                view.hausansicht(ui, model, ab_eg);
                return Ok(());
            }
        }
        let live = self.preview.is_none() && !self.gebunden() && self.spur.is_none() && self.rechteck.is_none() && self.masseingabe.is_none();
        if live {
            view.pick(None);
            // Auch ohne Fensterauswahl kann die Geometrie geändert worden sein.
            view.piece = None;
        }
        if live && !self.folge {
            ui.horizontal_wrapped(|ui| {
                let locked = self.state.0.locked;
                for (tool, name) in [
                    (Tool::Pen, "Freihand"),
                    (Tool::Corner, "Ecken"),
                    (Tool::Move, "Verschieben"),
                    (Tool::Split, "Teilen"),
                    (Tool::Wall, "Innenwand"),
                    (Tool::Door, "Tür"),
                    (Tool::Window, "Fenster"),
                    (Tool::Label, "Raum"),
                    (Tool::Remove, "Entfernen"),
                ] {
                    if locked && matches!(tool, Tool::Pen | Tool::Corner | Tool::Split) {
                        continue;
                    }
                    if ui.selectable_label(self.tool == tool, name).clicked() {
                        self.reset_tool(tool);
                    }
                }
                if ui
                    .add_enabled(!self.past.is_empty(), egui::Button::new("Zurück"))
                    .on_hover_text("Letzten Skizzenschritt zurücknehmen · Strg+Z")
                    .clicked()
                {
                    self.history(false);
                }
                if ui
                    .add_enabled(!self.future.is_empty(), egui::Button::new("Wiederholen"))
                    .on_hover_text("Skizzenschritt wiederholen · Strg+Y")
                    .clicked()
                {
                    self.history(true);
                }
            });
        }
        ui.horizontal_wrapped(|ui| {
            if self.state.1.is_some() || !self.state.0.stroke.is_empty() {
                if self.tool!=Tool::Teil{ui.checkbox(&mut self.hidden, "Skizze ausblenden");}
                if !self.hidden && self.state.1.is_some() && ui.checkbox(&mut self.kontrast,"Bleistift verstärken").on_hover_text("Nur die Darstellung, die Bilddatei bleibt unverändert.").changed(){self.texture=None;}
            }
            self.blatt.leiste(ui);
            if self.masseingabe.is_none() { self.texte.wahl(ui); }
            if live && self.blatt.zeichnen() {
                ui.label(match self.tool {
                    Tool::Pen => "Umriss in einem Zug zeichnen und nahe dem Startpunkt schließen.",
                    Tool::Corner => {
                        "Ecken der Reihe nach setzen. Die letzte Kante schließt automatisch."
                    }
                    Tool::Wall => "Anfang und Ende setzen. Nahe Wände rasten ein.",
                    Tool::Door | Tool::Window => "Beide Laibungen auf derselben Wand anklicken.",
                    Tool::Measure => "Anfang und Ende der bekannten Strecke wählen.",
                    Tool::Kontrolle => "Zwei Punkte für die zweite bekannte Strecke wählen, möglichst quer zum Bezug.",
                    Tool::Teil=>if self.state.0.room{"In die freie Fläche des gewünschten Raums klicken."}else{"In einen Raum klicken, um alle angrenzenden Räume des Gebäudeteils auszuwählen."},
                    Tool::Crop => "Ausschnitt ab oben links im Uhrzeigersinn markieren.",
                    Tool::Label => "In den Raum klicken, dann rechts benennen.",
                    Tool::Split => "Auf die Außenkante klicken, um eine Ecke einzufügen.",
                    Tool::Move => "Ecke, Wandende, Raumname oder Öffnungsmitte ziehen.",
                    Tool::Remove => "Ecke, Innenwand, Raumname oder Öffnung anklicken.",
                });
            }
            if !self.pending.is_empty() && ui.button("Abbrechen").clicked() {
                self.pending.clear();
            }
        });
        let [w, h] = self.size();
        let size = ui.available_size().max(vec2(1., 1.));
        let (r, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
        let (rect, z) = self.blatt.bild(ui, r, &response, vec2(w as f32, h as f32));
        #[cfg(test)]
        ui.ctx()
            .data_mut(|d| d.insert_temp(egui::Id::new("ENT-03.Zeichenfläche"), rect));
        let pos = |a: XY| rect.min + vec2(a[0] as f32, a[1] as f32) * z;
        let pixel = |a: Pos2| {
            let v = (a - rect.min) / z;
            [(v.x as f64).clamp(0., w), (v.y as f64).clamp(0., h)]
        };
        let painter = ui.painter_at(r);
        painter.rect_filled(rect, 0., WHITE);
        if !self.hidden {
            for pair in self.state.0.stroke.windows(2) {
                painter.line_segment([pos(pair[0]), pos(pair[1])], Stroke::new(1.5_f32, SUB));
            }
            if let Some(img) = &self.state.1 {
                let t = self.texture.get_or_insert_with(|| {
                    ui.ctx().load_texture(
                        "Skizzenausschnitt",
                        bleistift::anzeige(&img.gray, self.kontrast),
                        Default::default(),
                    )
                });
                painter.image(
                    t.id(),
                    rect,
                    Rect::from_min_max(Pos2::ZERO, egui::pos2(1., 1.)),
                    WHITE.gamma_multiply(0.72),
                );
            }
        }
        let tol = 11. / z as f64;
        if live && self.blatt.zeichnen() {
            if let Some(q) = response.interact_pointer_pos() {
                let v = pixel(q);
                if response.clicked() && rect.contains(q) {
                    let before = self.state.clone();
                    if self.tool == Tool::Teil {
                        self.starten(ui, Schritt::Teil(v))?;
                    } else {
                        self.click(v, tol)?;
                    }
                    if before.0 != self.state.0 {
                        self.record(before);
                    }
                }
                if response.drag_started_by(egui::PointerButton::Primary) {
                    let start = pixel(ui.input(|i| i.pointer.press_origin()).unwrap_or(q));
                    self.drag = Some(start);
                    self.stroke = vec![start];
                }
                if response.dragged_by(egui::PointerButton::Primary) && self.drag.is_some() {
                    if self.tool == Tool::Pen {
                        self.stroke.push(v);
                    } else if self.tool == Tool::Move {
                        let start = self.drag.unwrap();
                        let before = self.state.clone();
                        if self.move_to(start, v, tol) {
                            if self.stroke.len() == 1 {
                                self.record(before);
                                self.stroke.push(v);
                            }
                            self.drag = Some(v);
                        }
                    }
                }
            }
            if response.drag_stopped_by(egui::PointerButton::Primary) {
                self.drag = None;
                if self.tool == Tool::Pen && self.stroke.len() >= 3 {
                    let stroke = std::mem::take(&mut self.stroke);
                    if dist(stroke[0], *stroke.last().unwrap()) > tol * 2.5 {
                        return Err(
                            "Der Stiftzug ist offen. Bis zur ersten Ecke zurückzeichnen.".into(),
                        );
                    }
                    let mut ring = linien::simplify(&stroke, tol * 0.7);
                    if dist(ring[0], *ring.last().unwrap()) < tol * 2.5 {
                        ring.pop();
                    }
                    if !(3..=32).contains(&ring.len()) {
                        return Err("Drei bis 32 Ecken zeichnen.".into());
                    }
                    self.record(self.state.clone());
                    self.state.0.stroke = stroke;
                    self.state.0.profile.clear();
                    self.state.0.lines = linien::Lines {
                        ring,
                        ..Default::default()
                    };
                    self.state.0.labels.clear();
                    self.state.0.soll.clear();
                    self.selected = None;
                    self.reset_tool(Tool::Move);
                }
                self.drag = None;
                self.stroke.clear();
            }
        }
        let s = &self.state.0;
        if self.masskette_zeichnen(&painter, pos) {
            return Ok(());
        }
        let mut texte = beschriftung::Schrift::neu(r, self.texte);
        let aufteilung = self.varianten.as_ref().and_then(|v| v.bild(p, s, &self.teilung));
        let fertiger_plan = self.preview.is_some() || aufteilung.is_some();
        let papier = !self.hidden && self.state.1.is_some();
        let mut beschriftet = false;
        if let Ok(v) = s.placement() {
            let inv = |a: Pt| pos(v.bildpunkt(a));
            if let Some(b) = &self.preview {
                let ix = if s.hausaufbau.is_some() {
                    b.book.index()
                } else {
                    s.level
                };
                let d = b.book.house.as_ref().map_or(&b.doc, |h| h.doc(&b.doc, ix));
                crate::moebel::draw(&painter, &b.book, ix, inv);
                beschriftung::grundriss(&painter, d, inv, papier);
            } else if let Some((d,_)) = aufteilung {
                beschriftung::grundriss(&painter,d,inv,papier);
            }
            let bilanz = if self.preview.is_some() {
                self.bilanz.as_ref()
            } else {
                aufteilung.map(|(_,b)| b)
            };
            if let Some(b) = bilanz {
                for (ort,name,wert) in b.stempel() {
                    texte.raum(inv(ort), name, Some(wert));
                    beschriftet = true;
                }
            }
            if s.innen && !fertiger_plan {
                if let Ok(achsen) = s.wandachsen(&v) {
                    painter.add(egui::Shape::closed_line(
                        achsen.into_iter().map(inv).collect(),
                        Stroke::new(1.5_f32, NAVY),
                    ));
                }
            }
            if let Some(site) = plot {
                painter.add(egui::Shape::closed_line(
                    site.ring.iter().copied().map(inv).collect(),
                    Stroke::new(1.5_f32, TEAL),
                ));
            }
            let doc = match &p.book.house {
                Some(h) if s.level < h.levels.len() => Some(h.doc(&p.doc, s.level)),
                None if s.level == 0 => Some(&p.doc),
                _ => None,
            };
            if let Some(d) = doc.filter(|_| !fertiger_plan) {
                for i in &d.items {
                    if i.kind == Kind::Wall || i.kind.is_opening() {
                        painter.line_segment(
                            [inv(i.a), inv(i.b)],
                            Stroke::new(if i.kind.is_opening() { 7_f32 } else { 4_f32 }, SUB),
                        );
                    }
                }
            }
        }
        let windung = if s.lines.edges().take(s.lines.ring.len())
            .map(|[a,b]|a[0]*b[1]-b[0]*a[1]).sum::<f64>() < 0. { -1. } else { 1. };
        for (i, [a, b]) in s.lines.edges().enumerate() {
            let color = if s.locked && i < s.lines.ring.len() {
                NAVY
            } else {
                TEAL
            };
            if !fertiger_plan {
                painter.line_segment([pos(a), pos(b)], Stroke::new(2_f32, color));
            }
            if live {
                for ort in [pos(a),pos(b)] {
                    painter.circle_filled(ort, 3.8, WHITE);
                    painter.circle_stroke(ort, 3.8, Stroke::new(1.7_f32, color));
                }
            }
            let mass = s.wandmass([a, b]).ok();
            let length = mass
                .map(|scale| format!(" · {:.2} m", scale * dist(a, b)).replace('.', ","))
                .unwrap_or_default();
            let rand = if fertiger_plan {
                let k = usize::from(i >= s.lines.ring.len());
                (0.5 * s.widths[k] / mass.unwrap_or(1.).max(1e-8)) as f32 * z
            } else { 1. };
            texte.wand([pos(a),pos(b)],rand,i+1,length,color,windung);
        }
        // Ein Wandende ohne Anschluss kann Absicht sein. Die konkrete
        // Stelle markieren, ohne die Zeichnung künstlich zu schließen.
        for (i, edge) in s.lines.inside.iter().enumerate() {
            for &q in edge {
                if !s
                    .lines
                    .edges()
                    .enumerate()
                    .any(|(j, e)| j != i + s.lines.ring.len() && dist(project(e, q).0, q) < 0.01)
                {
                    texte.punkt(&painter,pos(q), "Anschluss?".into(), RED, true);
                }
            }
        }
        if let Some(&first) = s.lines.ring.first() {
            if live && !s.reference.contains(&first) && !s.kontrollpunkte.contains(&first) {
                texte.punkt(&painter,pos(first), "1".into(), NAVY, false);
            }
        }
        for (i, &[a, b]) in s.lines.luecken.iter().enumerate() {
            let farbe = if i == 0 {
                RED
            } else {
                Color32::from_rgb(145, 71, 7)
            };
            painter.line_segment(
                [pos(a), pos(b)],
                Stroke::new(if i == 0 { 7_f32 } else { 3_f32 }, farbe),
            );
            if i == 0 {
                texte.punkt(&painter,pos(lerp(a,b,0.5)), "A · Öffnung?".into(), farbe, true);
            }
        }
        for (j, &(i, t, width, window)) in s.lines.cuts.iter().enumerate() {
            if let Some([a, b]) = s.lines.edges().nth(i) {
                let center = pos(a).lerp(pos(b), t as f32);
                let half = (pos(b) - pos(a)).normalized() * (width as f32 * z / 2.);
                let aktiv = live && self.selected == Some(j);
                let c = if aktiv {
                    Color32::from_rgb(151,65,4)
                } else if fertiger_plan {
                    if window {TEAL} else {NAVY}
                } else {
                    Color32::from_rgb(145, 71, 7)
                };
                if !fertiger_plan || aktiv {
                    painter.line_segment([center-half,center+half], Stroke::new(5_f32,c));
                }
                if live {
                    painter.circle_filled(center,4.0, c);
                }
                let breite = s.wandmass([a,b]).ok().map(|m| m*width);
                texte.oeffnung(j+1,center,half,window,c,aktiv,breite);
            }
        }
        for (q,n) in &s.labels {
            if live { painter.circle_filled(pos(*q),3.0,INK); }
            if !beschriftet { texte.raum(pos(*q),n,None); }
        }
        let bezug = if fertiger_plan { &[][..] } else { s.reference.as_slice() };
        for list in [self.pending.as_slice(), bezug] {
            for (i, &q) in list.iter().enumerate() {
                texte.punkt(&painter,pos(q),(i+1).to_string(), RED, !self.pending.is_empty());
            }
            for e in list.windows(2) {
                painter.line_segment([pos(e[0]), pos(e[1])], Stroke::new(1.5_f32, RED));
            }
        }
        let blau = Color32::from_rgb(35, 83, 164);
        for (i, &q) in s.kontrollpunkte.iter().enumerate() {
            texte.punkt(&painter,pos(q),format!("K{}", i+1),blau,false);
        }
        for k in s.kontrollpunkte.windows(2) {
            painter.line_segment([pos(k[0]), pos(k[1])], Stroke::new(1.6_f32, blau));
        }
        if let (Some(w), Ok(v)) = (&self.tuerwahl, s.placement()) {
            w.zeichnen(&painter, |p| pos(v.bildpunkt(p)), &mut texte);
        }
        texte.zeichnen(&painter);
        self.kanten_zeigen(&painter, pos);
        self.rechteck_zeichnen(&painter, pos);
        if self.tool == Tool::Pen {
            for e in self.stroke.windows(2) {
                painter.line_segment([pos(e[0]), pos(e[1])], Stroke::new(2_f32, INK));
            }
        }
        Ok(())
    }

    fn click(&mut self, q: XY, tol: f64) -> R<()> {
        let s = &mut self.state.0;
        let n = s.lines.ring.len();
        let nearest = |p: XY| {
            s.lines
                .edges()
                .enumerate()
                .map(|(i, e)| {
                    let (a, t) = project(e, p);
                    (i, a, t, dist(a, p))
                })
                .filter(|v| v.3 < tol)
                .min_by(|a, b| a.3.total_cmp(&b.3))
        };
        let edge = nearest(q);
        let hit = self.pending.first().and_then(|&a| nearest(a));
        let opening = s.lines.cuts.iter().position(|&(i, t, _, _)| {
            s.lines
                .edges()
                .nth(i)
                .is_some_and(|[a, b]| dist(q, lerp(a, b, t)) < tol)
        });
        match self.tool {
            Tool::Crop => {
                if self.pending.len() < 4 {
                    self.pending.push(q);
                }
            }
            Tool::Measure | Tool::Kontrolle => {
                if s.locked {
                    return Err("Zuerst die Fixierung lösen.".into());
                }
                self.pending.push(q);
                if self.pending.len() == 2 {
                    if self.tool == Tool::Kontrolle {
                        s.kontrollpunkte = std::mem::take(&mut self.pending);
                    } else {
                        s.reference = std::mem::take(&mut self.pending);
                    }
                    s.wahl = None;
                    self.tool = Tool::Move;
                }
            }
            Tool::Corner if !s.locked => {
                if n >= 32 {
                    return Err("Höchstens 32 Ecken setzen.".into());
                }
                if n >= 3 && dist(q, s.lines.ring[0]) < tol {
                    self.tool = Tool::Move;
                    return Ok(());
                }
                if s.lines.cuts.iter().any(|c| c.0 < n) {
                    return Err("Kontur über Teilen oder Verschieben ändern.".into());
                }
                for c in &mut s.lines.cuts {
                    c.0 += 1;
                }
                s.lines.ring.push(q);
            }
            Tool::Label => s.labels.push((q, "Raum".into())),
            Tool::Wall => {
                let v = edge.map_or(q, |x| x.1);
                if let Some(a) = self.pending.pop() {
                    if dist(a, v) > 1. {
                        s.lines.inside.push([a, v]);
                    }
                } else {
                    self.pending.push(v);
                }
            }
            Tool::Door | Tool::Window => {
                let Some((i, v, t, _)) = edge else {
                    return Err("Eine Wand anklicken.".into());
                };
                if s.locked && i < n {
                    return Err("Die Außenkontur ist fixiert.".into());
                }
                if let Some((j, a, u, _)) = hit {
                    if j != i {
                        return Err("Die zweite Laibung auf derselben Wand setzen.".into());
                    }
                    self.pending.clear();
                    self.selected = Some(s.lines.cuts.len());
                    s.lines
                        .cuts
                        .push((i, (t + u) * 0.5, dist(a, v), self.tool == Tool::Window));
                } else {
                    self.pending = vec![q];
                }
            }
            Tool::Move => {
                // In der Zeichnung die ganze Öffnung anwählen. Das Verschieben
                // und Löschen bleibt am Griff in der Mitte, auch an einer Ecke.
                self.selected = opening.or_else(|| {
                    let (wand, _, anteil, _) = edge?;
                    let [a,b] = s.lines.edges().nth(wand)?;
                    s.lines.cuts.iter().position(|&(i,t,w,_)|
                        i==wand && (t-anteil).abs()*dist(a,b) <= w*0.5)
                });
                self.zeige_oeffnung = self.selected.is_some();
            }
            Tool::Split if !s.locked => {
                let Some((i, v, t, _)) = edge.filter(|e| e.0 < n) else {
                    return Err("Eine Außenkante wählen.".into());
                };
                let [a, b] = s.lines.edges().nth(i).unwrap();
                if t <= 0.
                    || t >= 1.
                    || s.lines
                        .cuts
                        .iter()
                        .any(|c| c.0 == i && (c.1 - t).abs() * dist(a, b) <= c.2 / 2.)
                {
                    return Err("Einen freien Punkt der Kante wählen.".into());
                }
                for c in &mut s.lines.cuts {
                    if c.0 > i {
                        c.0 += 1;
                    } else if c.0 == i {
                        if c.1 < t {
                            c.1 /= t;
                        } else {
                            c.0 += 1;
                            c.1 = (c.1 - t) / (1. - t);
                        }
                    }
                }
                s.lines.ring.insert(i + 1, v);
            }
            Tool::Remove => {
                if let Some(i) = opening {
                    if !s.locked || s.lines.cuts[i].0 >= n {
                        s.oeffnung_entfernen(i);
                        self.selected = None;
                    }
                } else if let Some(i) = s.labels.iter().position(|v| dist(v.0, q) < tol) {
                    s.labels.remove(i);
                    if i < s.soll.len() {
                        s.soll.remove(i);
                    }
                } else if let Some((i, _, _, _)) = edge.filter(|e| e.0 >= n) {
                    s.lines.inside.remove(i - n);
                    s.oeffnungen_behalten(|wand| wand != i);
                    for c in &mut s.lines.cuts {
                        if c.0 > i {
                            c.0 -= 1;
                        }
                    }
                } else if !s.locked {
                    if let Some(i) = s.lines.ring.iter().position(|&a| dist(a, q) < tol) {
                        if s.lines
                            .cuts
                            .iter()
                            .any(|c| c.0 == i || c.0 == (i + n - 1) % n)
                        {
                            return Err("Zuerst die angrenzende Öffnung neu zuordnen.".into());
                        }
                        s.lines.ring.remove(i);
                        for c in &mut s.lines.cuts {
                            if c.0 > i {
                                c.0 -= 1;
                            }
                        }
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }
    fn move_to(&mut self, start: XY, q: XY, tol: f64) -> bool {
        let s = &mut self.state.0;
        let n = s.lines.ring.len();
        for (p, _) in &mut s.labels {
            if dist(*p, start) < tol {
                *p = q;
                return true;
            }
        }
        let edges: Vec<_> = s.lines.edges().collect();
        for (i, c) in s.lines.cuts.iter_mut().enumerate() {
            if s.locked && c.0 < n {
                continue;
            }
            if let Some(&[a, b]) = edges.get(c.0) {
                if dist(lerp(a, b, c.1), start) < tol {
                    self.selected = Some(i);
                    c.1 = project([a, b], q).1;
                    return true;
                }
            }
        }
        let source = edges
            .iter()
            .skip(if s.locked { n } else { 0 })
            .flatten()
            .copied()
            .filter(|&p| dist(p, start) < tol)
            .min_by(|&a, &b| dist(a, start).total_cmp(&dist(b, start)));
        let Some(a) = source else { return false };
        let snap = edges
            .iter()
            .filter(|e| !e.contains(&a))
            .map(|&e| project(e, q).0)
            .filter(|&v| dist(q, v) < tol * 0.6)
            .min_by(|&a, &b| dist(q, a).total_cmp(&dist(q, b)))
            .unwrap_or(q);
        for p in s
            .lines
            .ring
            .iter_mut()
            .skip(if s.locked { n } else { 0 })
            .chain(s.lines.inside.iter_mut().flatten())
        {
            if *p == a {
                *p = snap;
            }
        }
        true
    }
}
fn number(ui: &mut Ui, name: &str, x: &mut f64, range: std::ops::RangeInclusive<f64>) -> bool {
    ui.horizontal(|ui| {
        ui.label(name);
        ui.add(
            egui::DragValue::new(x)
                .range(range)
                .speed(0.01)
                .max_decimals(4)
                .custom_formatter(|n, _| {
                    let mut text = format!("{n:.4}");
                    for _ in 0..2 {
                        if text.ends_with('0') {
                            text.pop();
                        }
                    }
                    text.replace('.', ",")
                })
                .custom_parser(|s| {
                    s.trim().replace(',', ".").parse::<f64>().ok().filter(|x| x.is_finite())
                }),
        )
        .changed()
    })
    .inner
}
fn lerp(a: XY, b: XY, t: f64) -> XY {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
}
fn same(a: &Option<Arc<Photo>>, b: &Option<Arc<Photo>>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => Arc::ptr_eq(a, b),
        (None, None) => true,
        _ => false,
    }
}
