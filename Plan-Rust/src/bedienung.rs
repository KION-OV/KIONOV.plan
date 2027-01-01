use crate::{app::*, kern::*, symbol::icon};
use eframe::egui::*;
use std::time::Duration;
pub fn key(ui: &mut Ui, w: f32, h: f32, sym: &str, t: &str, active: bool, dark: bool) -> Response {
    let (r, resp) = ui.allocate_exact_size(vec2(w, h), Sense::click());
    let p = ui.painter();
    let color = if !ui.is_enabled() {
        if dark {
            WHITE
        } else {
            INK
        }
    } else if active {
        if dark {
            NAVY
        } else {
            TEAL
        }
    } else if dark {
        WHITE
    } else {
        INK
    };
    let bg = if active {
        if dark {
            AQUA
        } else {
            SOFT
        }
    } else if resp.hovered() {
        if dark {
            Color32::from_rgb(44, 63, 86)
        } else {
            Color32::from_rgb(235, 241, 245)
        }
    } else {
        Color32::TRANSPARENT
    };
    p.rect_filled(r, 9, bg);
    if h > 40. {
        icon(p, r.center() - vec2(0., 8.), sym, color);
        p.text(
            r.center() + vec2(0., 12.),
            Align2::CENTER_CENTER,
            t,
            sem(11.5),
            color,
        );
    } else {
        let mut pos = r.center();
        if !sym.is_empty() {
            let center = if t.is_empty() {
                pos
            } else {
                pos2(r.left() + 18., pos.y)
            };
            icon(p, center, sym, color);
            pos.x += 11.;
        }
        if !t.is_empty() {
            p.text(pos, Align2::CENTER_CENTER, t, sem(12.5), color);
        }
    }
    resp.on_hover_cursor(CursorIcon::PointingHand)
}
/// Tastenkürzel der Zeichenwerkzeuge. Die sichtbare Palette steht in
/// `rahmen::palette` und verwendet dieselben Tasten.
const TOOLS: [(Tool, Key, &str, &str, &str); 11] = [
    (
        Tool::Select,
        Key::V,
        "select",
        "Auswahl",
        "Bauteil wählen oder ziehen",
    ),
    (
        Tool::Draw(Kind::Wall),
        Key::W,
        "wall",
        "Wand",
        "Wandzug zeichnen",
    ),
    (
        Tool::Box,
        Key::R,
        "rect",
        "Raum",
        "Vier Wände über zwei Ecken",
    ),
    (
        Tool::Draw(Kind::Door),
        Key::T,
        "door",
        "Tür",
        "Tür in eine Wand setzen",
    ),
    (
        Tool::Draw(Kind::Window),
        Key::F,
        "window",
        "Fenster",
        "Fenster in eine Wand setzen",
    ),
    (
        Tool::Draw(Kind::Line),
        Key::L,
        "line",
        "Linie",
        "Linienzug zeichnen",
    ),
    (
        Tool::Draw(Kind::Circle),
        Key::K,
        "circle",
        "Kreis",
        "Mittelpunkt und Radius",
    ),
    (
        Tool::Draw(Kind::Dim),
        Key::M,
        "dim",
        "Maß",
        "Abstand zwischen zwei Punkten",
    ),
    (
        Tool::Draw(Kind::Light),
        Key::E,
        "light",
        "Leuchte",
        "Leuchte platzieren",
    ),
    (
        Tool::Draw(Kind::Air),
        Key::A,
        "air",
        "Luft",
        "Luftauslass platzieren",
    ),
    (Tool::Pan, Key::H, "pan", "Hand", "Ausschnitt verschieben"),
];
impl Plan {
    fn shortcuts(&mut self, c: &Context) {
        self.tragwerk.tasten = false; // STR-12
        if self.arbeitsraum_tasten(c){return}
        if self.masse.offen.is_some() || self.kontext_offen(c) {
            return;
        }
        if crate::bereich::offen(c)
            && !self.entry.open
            && c.memory(|m| m.top_modal_layer().is_none())
            && c.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::K))
        {
            self.open_commands();
            return;
        }
        // UX-06: Strg+J schaltet das Agentenpanel, auch während die Eingabe
        // den Fokus hat oder ein Vorschlag wartet. Aus der Eingabe heraus
        // öffnet Strg+K die Befehlssuche, Esc gibt die Tastatur zurück.
        if !self.entry.open && c.memory(|m| m.top_modal_layer().is_none()) {
            // STR-12: Im Tragwerk öffnet Strg+J den Agenten der Fachfläche.
            if !self.tragwerk.open && c.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::J)) {
                self.agent_umschalten();
                return;
            }
            let eingabe = Id::new("agentEingabe");
            if c.memory(|m| m.has_focus(eingabe)) {
                if c.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::K)) {
                    self.open_commands();
                    return;
                }
                if c.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
                    c.memory_mut(|m| m.surrender_focus(eingabe));
                    return;
                }
            }
        }
        if self.close_confirm
            || self.konto.showing()
            || self.entry.open
            || self.join.open
            || self.rooms.open
            || self.part_dialog.is_some()
            || self.types.open
            || self.constraints.open
            || self.field.open
            || self.help_open
            || self.voice.open
            || self.analysis.open
            || self.gebaeudehuelle.fenster
            || self.office.open
            || self.regeln.open // EUR-03
            || self.entwaesserung.open // REG-01
            || self.strangschema.open // SAN-06
            || self.dachrand.open // BIM-13
            || self.gruendach.open // BIM-23
            || self.flachdach.open // BIM-25
            || self.solar.open // BIM-22
            || self.dacheinbau.open // BIM-24
            || self.vorbau.open // BIM-38
            || self.dachsicherheit.open // BIM-26
            || self.tragwerksumbau.open // STR-09
            || self.stabmodell.open // STR-02, STR-05
            || self.entscheidungen.open // LIVE-04
            || self.erschliessung.open // BIM-16
            || self.raumtypen.open // BIM-35
            || self.hausgruppe.open // BIM-40
            || self.uebergabe.open // PLN-12, KOD-07
            || self.halle.open // BIM-42
            || self.balkone.open // BIM-32
            || self.aussenleitungen.open // LAND-10
            || self.staende.open // KOD-04
            || self.kollision.open // KOD-05
            || self.offenliste.open // KI-16
            || self.papierplan.open // ENT-04
            || self.textentwurf.open // KI-08
            || self.keller.open // BIM-37
            || self.schornstein.open // BIM-37
            || self.fussbodenheizung.open // HEI-03
            || self.wandformen.open // BIM-46
            || self.costs.open
            || self.richtpreise.open // KOS-01
            || self.site.open
            || self.grading.open
            || self.survey_frame.open
            || self.structure.open
            || self.survey.open
            || self.camera.open
            || self.scans.open
            || self.photos.open
            || self.bridges.open
            || self.sources.open
            || self.impact.open
            || self.bestandsluecken.open // KI-09
            || self.agentenlauf.offen // KI-15
            || self.journal.open
            || self.files.fachmodelle_offen()
            || self.inspections.open
            || self.recordings.open
            || self.sheets.open
            || self.network.open
            || self.elektro.open
            || self.volumes.open
            || self.footing.open
            || self.profiler.open
            || self.former.open
            || self.reshape.open
            || self.cutter.open
            || self.blender.open // CAD-12
            || self.grips.open
            || self.families.open
            || self.furnishing.open
            || self.studio.open
            || self.phases.open
            || self.references.open
            || self.bcf.open
            || self.bau.order.open()
            || self.remove_floor
            || self.identity_open
            || self.out.package_open
            || self.out.fix.is_some()
            || self.series.open
            || self.offset.is_some()
            || self.campaign.open
        {
            return;
        }
        if self.tragwerk.open {
            self.tragwerk_tasten(c); // STR-12
            return;
        }
        if c.wants_keyboard_input() {
            return;
        }
        if self.proposal.is_none() && !self.section.open && !self.st.open && !self.out.open && !self.tech.open && !self.ng.open {
            if c.input_mut(|i|i.consume_key(Modifiers::ALT,Key::ArrowLeft)){
                self.letzte_auswahl();
                return;
            }
            if c.input_mut(|i|i.consume_key(Modifiers::COMMAND | Modifiers::ALT,Key::T)){
                self.rahmen.cae.daten=Some(!self.daten_sichtbar(c));
                return;
            }
        }
        let hit = |k| c.input(|i| i.key_pressed(k));
        if hit(Key::F1) && self.proposal.is_none() {
            self.help_open = true;
            return;
        }
        if self.proposal.is_some() {
            if hit(Key::Escape) {
                self.resolve(false)
            }
            return;
        }
        if c.input(|i| i.modifiers.command) && hit(Key::K) {
            self.open_commands();
            return;
        }
        if self.measure_keys(c) || self.group_keys(c) {
            return;
        }
        if hit(Key::P) {
            if self.out.open && !c.input(|i| i.modifiers.command) {
                self.tool(Tool::Select)
            } else {
                self.open_output(self.out.tab)
            }
            return;
        }
        if c.input(|i| i.modifiers.command) {
            if hit(Key::Z) {
                self.history(c.input(|i| i.modifiers.shift))
            }
            if hit(Key::Y) {
                self.history(true)
            }
            if hit(Key::N) {
                self.request_empty()
            }
            if hit(Key::O) {
                self.open()
            }
            if hit(Key::S) {
                if c.input(|i| i.modifiers.shift) {
                    self.save_as("kplan");
                } else {
                    self.save("kplan");
                }
            }
            return;
        }
        if self.out.open || self.tech.open {
            if hit(Key::Escape) {
                self.tool(Tool::Select)
            }
            return;
        }
        if !self.ng.open && !self.section.open && !self.st.open && !self.perspective {
            if hit(Key::Z) {
                self.open_join();
                return;
            }
            if hit(Key::J) {
                self.open_campaign();
                return;
            }
            if hit(Key::B) {
                if let Some(id) = self
                    .sel
                    .filter(|id| find(&self.doc, *id).is_some_and(|x| x.kind.is_opening()))
                {
                    self.open_series(id)
                } else {
                    self.note("Bitte zuerst ein Fenster oder eine Tür wählen.", false)
                }
                return;
            }
            if hit(Key::O) {
                self.open_offset();
                return;
            }
        }
        if !self.ng.open && !self.section.open && !self.st.open && !self.perspective {
            for (k, w) in [
                (Key::N, crate::rahmen::Werkzeug::Decke),
                (Key::U, crate::rahmen::Werkzeug::Dach),
                (Key::C, crate::rahmen::Werkzeug::Stuetze),
                (Key::X, crate::rahmen::Werkzeug::Text),
                (Key::I, crate::rahmen::Werkzeug::Achsen), // BIM-33
                (Key::Q, crate::rahmen::Werkzeug::Luftraum), // BIM-11
            ] {
                if hit(k) {
                    // UX-05: Die Taste des aktiven Werkzeugs schaltet den Modus weiter.
                    if k == Key::N && self.decke_aktiv() {
                        self.decke_modus_weiter();
                    } else if k == Key::C && self.stuetze_aktiv() {
                        self.stuetze_modus_weiter();
                    } else if k == Key::I && self.achsen_aktiv() {
                        self.achsen_modus_weiter(); // BIM-33
                    } else if k == Key::Q && self.teilgeschoss_aktiv() {
                        self.teilgeschoss_modus_weiter(); // BIM-11
                    } else {
                        self.werkzeug(w);
                    }
                    return;
                }
            }
        }
        // UX-05: Bild auf/ab wechselt das Geschoss, Umschalt+Bild auf legt eins an.
        if !self.ng.open && !self.section.open && !self.st.open && self.geschoss_tasten(c) {
            return;
        }
        if hit(Key::G) {
            if self.st.open || self.section.open || self.ng.open {self.stair_link()} else {self.draw_stair_in_plan()}
            return;
        }
        if hit(Key::S) {
            if self.st.open || self.section.open || self.ng.open {self.open_section()} else {self.split_section()}
            return;
        }
        if self.st.open {
            if hit(Key::Escape) {
                self.tool(Tool::Select)
            }
            return;
        }
        if self.section.open && hit(Key::D) {
            self.section_detail();
            return;
        }
        if self.section.open {
            if hit(Key::Escape) {
                if self.section.large || self.section.draw {
                    self.section.stop_drawing()
                } else {
                    self.tool(Tool::Select)
                }
            }
            if hit(Key::Home) {
                self.section.fit()
            }
            for (tool, k, ..) in TOOLS {
                if hit(k) {
                    self.tool(tool);
                    return;
                }
            }
            return;
        }
        if hit(Key::D) {
            self.detail_link();
            return;
        }
        if self.ng.open {
            if self.ng.numeric.is_some() {
                return;
            }
            if hit(Key::Escape) {
                self.ng.open = false
            }
            if hit(Key::Home) {
                self.ng.pan = Vec2::ZERO;
                self.ng.zoom = 1.
            }
            for (tool, k, ..) in TOOLS {
                if hit(k) {
                    self.tool(tool);
                    return;
                }
            }
            return;
        }
        if hit(Key::Escape) {
            self.stop();
            return;
        }
        if self.perspective && hit(Key::End) {
            self.aim_selection();
            return;
        }
        if self.perspective && hit(Key::Home) {
            self.view.home();
            return;
        }
        if hit(Key::Home) {
            self.fit = true
        }
        if hit(Key::Delete) {
            if let Some(id) = self.sel {
                self.execute(&[Op::Delete { id }]);
            }
        }
        if hit(Key::F8) {
            self.ortho = !self.ortho
        }
        for (tool, k, ..) in TOOLS {
            if hit(k) {
                self.tool(tool);
                return;
            }
        }
    }
    fn header(&mut self, c: &Context) {
        self.workspace_ui(c);
        if self.fachraum() || self.tech.open
            || self.tragwerk.open // STR-12
            || self.out.open
            || self.st.open
            || self.ng.open
            || self.section.open
            || self.house_mode()
            || self.perspective
        {
            return;
        }
        // UX-03: Die Werkzeuge stehen links in der Palette. Oben bleibt nur
        // die Infoleiste des aktiven Werkzeugs. Im niedrigen Fenster schmaler.
        self.infoleiste(c, c.screen_rect().height() < 760.);
    }
    fn side(&mut self, c: &Context) {
        let breite = c.screen_rect().width();
        (if self.rahmen.cae.dock.eigenschaften_links{SidePanel::left("detail")}else{SidePanel::right("detail")})
            .resizable(true)
            .default_width(if breite < 1200. { 300. } else if self.rahmen.agent.offen { (breite * 0.26).clamp(360.,520.) } else { 340. })
            .width_range(286. ..= (breite * 0.35).clamp(300., 580.))
            .frame(
                Frame::new()
                    .fill(WHITE)
                    .stroke(Stroke::new(1.0_f32, EDGE))
                    .inner_margin(Margin::symmetric(16, 12)),
            )
            .show(c, |ui| {
                // UX-06: Der Agent teilt sich die rechte Spalte mit den Eigenschaften.
                if self.rahmen.agent.offen {
                    self.agent_panel(ui);
                    return;
                }
                if self.perspective && self.tool == Tool::Select && self.sel.is_none()
                    && self.proposal.is_none() && !self.group_active() && !self.ng.agenda
                    && self.cabinet_inspector(ui) {
                    return;
                }
                if self.stair_selected() {
                    ScrollArea::vertical().id_salt("Treppenlauf").show(ui, |ui| self.stair_properties(ui));
                    return;
                }
                if self.plate_selected() {
                    ScrollArea::vertical().id_salt("Deckenaufbau").show(ui, |ui| self.plate_inspector(ui));
                    return;
                }
                if self.sel.is_none() && !self.group_active() && !self.ng.agenda && !self.perspective && !self.section.panes.model_visible() && self.proposal.is_none() && ui.available_height() > 410. {
                    ui.label(bold("Gebäudemodell", 14.));
                    let h = (ui.available_height()
                        * if self.proposal.is_some() { 0.21 } else { 0.29 })
                    .clamp(104., 205.);
                    let r = ui.allocate_space(vec2(ui.available_width(), h)).1;
                    self.model(ui, r, false);
                    ui.painter()
                        .rect_stroke(r, 3, Stroke::new(1.0_f32, EDGE), StrokeKind::Inside);
                    ui.add_space(4.);
                }
                if self.group_active() && !self.perspective {
                    ScrollArea::vertical()
                        .id_salt("Mehrfach")
                        .show(ui, |ui| self.group_panel(ui));
                    return;
                }
                if self.ng.agenda {
                    self.tasks(ui);
                    return;
                }
                // UX-06: Projektaktionen stehen nur ohne Auswahl hier. Die
                // Befehle zum Bauteil folgen unter seinen Eigenschaften.
                if self.book.house.is_none() && self.proposal.is_none() && self.sel.is_none() {
                    ui.horizontal(|ui| {
                        self.level_picker(ui);
                        ui.label(txt("aus Wandachsen"));
                    });
                }
                ScrollArea::vertical()
                    .id_salt((
                        "inspektor",
                        self.proposal.is_some(),
                        self.tool.title(),
                        self.sel,
                    ))
                    .auto_shrink([false, false])
                    .show(ui, |ui| self.inspector(ui));
            });
    }
    pub fn ui(&mut self, c: &Context) {
        self.tragwerksagent_ui(c); // STR-17
        if self.fachansicht.is_some() {
            self.fachansicht_ui(c);
            return;
        }
        // KI-07: Beim ersten Start liegt „KI und Konto“ über dem Einstieg. Die
        // Oberfläche dahinter bleibt sichtbar, bekommt aber keine Tasten und
        // Texte. Den Zeiger hält der Dialog selbst ab.
        if self.entry.open && self.konto.showing() {
            let ereignisse = c.input_mut(|i| std::mem::take(&mut i.events));
            self.arbeitsplatz_ui(c);
            c.input_mut(|i| i.events = ereignisse);
            self.konto_ui(c);
        } else if self.arbeitsplatz_ui(c) {
            self.konto_ui(c);
        }
    }
    /// Alles unter „KI und Konto“. `false`, wenn eine eigene Vollansicht das
    /// Fenster belegt und der Kontodialog in diesem Bild entfällt.
    fn arbeitsplatz_ui(&mut self, c: &Context) -> bool {
        let outside_model = self.konto.showing() || self.land_tools.is_some() || self.concept.open
            || self.entry.open || self.tech.open || self.out.open || self.st.open || self.ng.open
            || self.tragwerk.open; // STR-12
        if outside_model { self.end_talk() }
        if self.live.listening() && (outside_model || !c.input(|i| i.focused)) { self.live.stop() }
        if self.land_tools.is_some() {
            self.terrain_tools_ui(c);
            self.file_ui(c);
            return false;
        }
        if self.concept.open { self.concept_ui(c); return false; }
        if self.opening_ui(c) {
            self.live.stop();
            return false;
        }
        if self.screenshot.stage == 0
            && std::env::args().any(|a| a == "--bilder" || a == "--ablauf")
        {
            self.ng.open = false;
        }
        self.poll(c);
        crate::inspektor::eingabe_abbrechen(c);
        self.mitrechnung_takt(c); // LIVE-01
        self.agentenlauf_takt(Some(c)); // KI-15
        self.entscheidungen_takt(Some(c)); // LIVE-04
        self.kollision_takt(c); // KOD-05
        self.zonen_takt(c); // ENE-01, KUE-01
        self.huelle_takt(c); // ENE-02, ENE-03
        self.agent_beobachten();
        self.watch_output(c);
        self.watch_stair(c);
        self.watch_details(c);
        self.watch_threshold(c);
        // STR-12: Einzeltasten der Zeichnung gelten nicht im Tragwerk.
        if !self.tragwerk.open {
            crate::oeffnung::bedienung::tasten(c, self); // BIM-14: vor der Typwahl
            crate::typwahl::tasten(c, self);
        }
        self.shortcuts(c);
        crate::raum::messfenster::mark("Ereignisse");
        self.header(c);
        self.wechsel_beginnen(c);
        if self.tech.open
            || self.tragwerk.open // STR-12
            || self.out.open
            || self.st.open
            || self.house_mode()
            || self.section.open
            || self.ng.open
        {
            self.workspace.plan_rect = None;
        }
        crate::raum::messfenster::mark("Kopfzeile");
        if !outside_model && self.has_preparation() {
            self.check_cabinet_preparation(c);
            if !self.furnishing.open {
                TopBottomPanel::bottom("Zuschnittstatus")
                    .frame(Frame::new().fill(WHITE).inner_margin(Margin::symmetric(12, 4)))
                    .show(c, |ui| self.preparation_row(ui));
            }
        }
        let mut zonen_gezeigt=false;
        if self.fachraum() {
            CentralPanel::default().frame(Frame::new().fill(PAPER)).show(c, |_| {});
        } else if self.tragwerk.open {
            self.tragwerk_ui(c) // STR-12
        } else if self.tech.open {
            self.technik_ui(c)
        } else if self.out.open {
            self.output_ui(c)
        } else if self.st.open && self.book.house.as_ref().is_some_and(|h| h.levels.len() > 1) {
            self.stair_ui(c)
        } else if self.house_mode() {
            self.begin_pointer_frame();
            self.building_ui(c);
            self.review_window(c);
            self.finish_pointer_frame();
        } else if self.section.open {
            self.begin_pointer_frame();
            self.section_ui(c);
            self.review_window(c);
            self.finish_pointer_frame();
        } else if self.ng.open {
            self.studio_ui(c)
        } else {
            // UX-06: Die Auftragszeile unter der Zeichnung entfällt. Der
            // Agent steht als Panel in der rechten Spalte.
            self.activity_bar(c);
            if self.rahmen.agent.offen || self.inspector_open(c) {
                self.side(c);
            }
            self.kennzahlenzeilen(c); // LIVE-01
            self.auswertung(c);
            if self.zonen.fenster && self.zonen.andocken(c) {
                self.zonen_fenster(c,true);
                zonen_gezeigt=true;
            }
            CentralPanel::default()
                .frame(Frame::new().fill(PAPER))
                .show(c, |ui| {
                    self.begin_pointer_frame();
                    self.drawing_area(ui);
                    self.kette_nachfuehren();
                    self.review_window(c);
                    self.finish_pointer_frame();
                });
        }
        if self.rooms.open {
            self.rooms_ui(c)
        }
        if self.part_dialog.is_some(){self.parts_ui(c)}
        if self.types.open {
            self.types_ui(c)
        }
        crate::typwahl::fenster(c, self);
        if self.constraints.open {
            self.constraints_ui(c)
        }
        if self.field.open {
            self.field_ui(c)
        }
        if self.help_open {
            self.help_ui(c)
        }
        if self.voice.open {
            self.voice_ui(c)
        }
        if self.analysis.open {
            self.analysis_ui(c)
        }
        if self.office.open {
            self.office_ui(c)
        }
        self.regeln_ui(c); // EUR-03
        self.entwaesserung_ui(c); // REG-01
        self.strangschema_ui(c); // SAN-06
        self.dachrand_ui(c); // BIM-13
        self.gruendach_ui(c); // BIM-23
        self.flachdach_ui(c); // BIM-25
        self.solar_ui(c); // BIM-22
        self.dacheinbau_ui(c); // BIM-24
        self.vorbau_ui(c); // BIM-38
        self.dachsicherheit_ui(c); // BIM-26
        self.lastabtrag_ui(c); // STR-09
        self.stabmodell_ui(c); // STR-02, STR-05
        self.huelle_fenster(c); // ENE-02, ENE-03
        self.entscheidungen_ui(c); // LIVE-04
        self.erschliessung_ui(c); // BIM-16
        self.raumtypen_ui(c); // BIM-35
        self.hausgruppe_ui(c); // BIM-40
        self.uebergabe_ui(c); // PLN-12, KOD-07
        self.halle_ui(c); // BIM-42
        self.balkone_ui(c); // BIM-32
        self.aussenleitungen_ui(c); // LAND-10
        self.staende_ui(c); // KOD-04
        self.kollision_ui(c); // KOD-05
        self.offenliste_ui(c); // KI-16
        self.papierplan_ui(c); // ENT-04
        self.textentwurf_ui(c); // KI-08
        crate::werkbereich::ui::<crate::keller::Bereich>(self, c); // BIM-37
        crate::werkbereich::ui::<crate::schornstein::Bereich>(self, c); // BIM-37
        crate::werkbereich::ui::<crate::fussbodenheizung::Bereich>(self, c); // HEI-03
        crate::werkbereich::ui::<crate::baukoerper::wandform::auftrag::Bereich>(self, c); // BIM-46
        if self.costs.open {
            self.costs_ui(c)
        }
        self.richtpreise_ui(c); // KOS-01
        if self.agentenlauf.offen {
            self.agentenmappe_ui(c) // KI-15
        } else if self.journal.open {
            self.journal_ui(c)
        } else if self.impact.open {
            self.impact_ui(c)
        } else if self.bestandsluecken.open {
            self.bestandsluecken_ui(c) // KI-09
        } else if self.sources.open {
            self.sources_ui(c)
        } else if self.bridges.open {
            self.bridges_ui(c)
        } else if self.photos.open {
            self.images_ui(c)
        } else if self.scans.open {
            self.scans_ui(c)
        } else if self.camera.open {
            self.camera_ui(c)
        } else if self.recordings.open {
            self.recordings_ui(c)
        } else if self.inspections.open {
            self.checks_ui(c)
        } else if self.survey.open {
            self.survey_ui(c)
        }
        if self.structure.open {
            self.structure_ui(c)
        }
        if self.survey_frame.open {
            self.coordinates_ui(c)
        } else if self.grading.open {
            self.grading_ui(c)
        } else if self.site.open {
            self.site_ui(c)
        }
        if self.sheets.open && !self.recordings.open {
            self.sheets_ui(c)
        }
        if self.network.open {
            self.network_ui(c)
        }
        if self.elektro.open {
            self.elektro_ui(c)
        }
        if self.profiler.open {
            self.profiles_ui(c)
        }
        self.atelier_ui(c);
        self.poll_furniture();
        if self.furnishing.open {
            self.furniture_ui(c)
        }
        if self.families.open {
            self.family_ui(c)
        }
        if self.grips.open {
            self.grip_ui(c)
        }
        if self.cutter.open {
            self.cut_ui(c)
        }
        if self.blender.open {
            self.blender_ui(c) // CAD-12
        }
        if self.reshape.open {
            self.reshape_ui(c)
        }
        if self.former.open {
            self.former_ui(c)
        }
        if self.footing.open {
            self.footing_ui(c);
        }
        if self.volumes.open {
            self.volumes_ui(c)
        }
        if self.phases.open {
            self.phases_ui(c)
        }
        if self.references.open {
            self.references_ui(c)
        }
        if self.bcf.open {
            self.bcf_ui(c)
        }
        if self.join.open {
            self.join_ui(c)
        }
        if self.entry.open {
            self.entry_ui(c)
        }
        if self.bau.order.open() {
            self.stack_ui(c)
        }
        if self.remove_floor {
            self.floor_removal_ui(c)
        }
        if self.identity_open {
            self.identity_dialog(c)
        }
        if self.series.open {
            self.series_dialog(c)
        }
        if self.offset.is_some() {
            self.offset_dialog(c)
        }
        if self.campaign.open {
            self.campaign_dialog(c)
        }
        self.wechsel_beenden(c);
        // STR-12: Fenster zum Grundriss liegen nicht über dem Tragwerk.
        if !self.tragwerk.open {
            self.masszahl_ui(c);
            self.decke_fenster(c);
            self.stuetze_fenster(c);
            self.achsen_fenster(c); // BIM-33
            self.ausbau_fenster(c); // BIM-17
            self.fassade_fenster(c); // BIM-15
            self.glaswand_fenster(c); // BIM-39
            self.giebel_fenster(c); // BIM-13
            self.luft_fenster(c); // LUE-03
            self.trinkwasser_fenster(c); // SAN-01
            self.abwasser_fenster(c); // SAN-04
            self.tragwerkslauf_fenster(c); // STR-10
            self.heizlast_fenster(c); // HEI-01
            self.bewegung_fenster(c); // BAA-01
            self.anschlussdetail_fenster(c); // DET-03
            // BIM-11
            self.teilgeschoss_fenster(c);
            self.brandschutz_fenster(c); // BRA-01
            self.einheiten_fenster(c); // BIM-34
            if !zonen_gezeigt { self.zonen_fenster(c,false); } // ENE-01, KUE-01
            self.listen_fenster(c); // PLN-08
            self.leistungen_fenster(c); // PLN-09
            self.fortschreibung_fenster(c); // PLN-10
            self.ausgeben_fenster(c); // IFC-13
        }
        self.kennzahlen_fenster(c); // LIVE-01
        if let Some((s, err, t)) = &self.notice {
            if t.elapsed() < Duration::from_secs(if *err { 16 } else { 5 }) {
                // UX-06: Über einem geöffneten Bereich, Dialog oder Fenster wird
                // der Hinweis nur gemalt und nimmt keine Klicks an. Sonst finge
                // er, seit die Zeichenfläche bis zur Statuszeile reicht, die
                // Schaltflächen am unteren Rand ab. Er verschwindet von selbst.
                let s = crate::hinweis::kurz(s, *err);
                let pos = self.area.left_bottom() + vec2(12., -12.);
                let breite = (self.area.width() - 55.).min(690.);
                let g = c.fonts(|f| f.layout(s.clone(), FontId::proportional(13.), WHITE, breite));
                let r = Rect::from_min_size(pos - vec2(0., g.size().y + 20.), g.size() + vec2(20., 20.));
                let mut close = false;
                if crate::hinweis::verdeckt(c, r.expand2(vec2(30., 4.))) {
                    // Nur gemalt, ohne Bedienelemente.
                    let p = c.layer_painter(LayerId::new(Order::Foreground, Id::new("Hinweis gemalt")));
                    p.rect_filled(r, 9, if *err { RED } else { NAVY });
                    p.galley(r.min + vec2(10., 10.), g, WHITE);
                } else {
                Area::new(Id::new("Hinweis"))
                    .order(Order::Foreground)
                    .fixed_pos(pos)
                    .pivot(Align2::LEFT_BOTTOM)
                    .show(c, |ui| {
                        Frame::new()
                            .fill(if *err { RED } else { NAVY })
                            .corner_radius(9)
                            .inner_margin(10)
                            .show(ui, |ui| {
                                ui.set_max_width(breite);
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(RichText::new(s).size(13.).color(WHITE));
                                    close = key(ui, 24., 24., "close", "", false, true).clicked();
                                });
                            });
                    });
                }
                c.request_repaint_after(Duration::from_secs(1));
                if close {
                    self.notice = None
                }
            } else {
                self.notice = None
            }
        }
        self.file_ui(c);
        true
    }
}
impl eframe::App for Plan {
    fn raw_input_hook(&mut self, c: &Context, raw: &mut RawInput) {
        if crate::raum::messfenster::qa05() {
            crate::raum::messfenster::dauerbetrieb::eingabe(self, c, raw);
        }
        if crate::fensterprobe::size().is_some() {
            crate::fensterprobe::bedienbild::ereignisse(c, raw);
        }
    }
    fn on_exit(&mut self,_gl:Option<&eframe::glow::Context>){
        if let Err(e)=self.workspace.zuletzt_sichern(){eprintln!("Anordnung konnte nicht gesichert werden. {e}");}
    }
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        if crate::laserscan::wolken::probe::enabled() {
            crate::laserscan::wolken::probe::poll(self, ctx);
            return;
        }
        if crate::raum::messfenster::qa05() && crate::raum::messfenster::dauerbetrieb::bild(self, ctx) {
            return;
        }
        let probe = crate::raum::messfenster::enabled();
        if probe {
            self.gpu_probe(ctx);
        }
        let screen = self.screen_probe(ctx);
        let started = probe.then(std::time::Instant::now);
        self.ui(ctx);
        if let Some(t) = started {
            self.gpu_probe_end(ctx, t.elapsed())
        }
        if crate::raum::einstieg::probe::enabled() {
            crate::raum::einstieg::probe::poll(self, ctx);
            return;
        }
        if !probe && !screen {
            self.zuletzt_merken(ctx);
            self.capture(ctx)
        }
    }
}
