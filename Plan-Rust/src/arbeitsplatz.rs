//! Arbeitsbereiche, Kopfzeile und Ansichtswechsel derselben lokalen Zeichnung.
use crate::{app::*, einstieg::Action};
use eframe::egui::*;
use std::path::PathBuf;

const ACTIVE: Color32 = Color32::from_rgb(34, 56, 80);
const LINE: Color32 = Color32::from_rgb(45, 65, 84);
const ON_DARK: Color32 = Color32::from_rgb(222, 232, 241);
const QUIET: Color32 = Color32::from_rgb(157, 181, 200);

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, serde::Serialize, serde::Deserialize)]
pub(crate) enum Menu {
    #[default]
    Auto,
    Text,
    Symbole,
    Aus,
}
impl Menu {
    fn actual(self, width: f32, full: bool) -> Self {
        match self {
            Self::Aus => Self::Aus,
            Self::Auto if width < 960. || full && width < 1230. => Self::Aus,
            Self::Auto if width < 1400. || full => Self::Symbole,
            Self::Auto => Self::Text,
            Self::Text if width < 980. || full && width < 1380. => Self::Symbole,
            other => other,
        }
    }
    fn next(self, width: f32, full: bool) -> Self {
        match self.actual(width, full) {
            Self::Text => Self::Symbole,
            Self::Symbole => Self::Aus,
            _ if width < 980. || full && width < 1380. => Self::Symbole,
            _ => Self::Text,
        }
    }
    pub(crate) fn width(self) -> f32 {
        match self {
            Self::Text => 224.,
            Self::Symbole => 72.,
            _ => 0.,
        }
    }
}
pub(crate) struct Workspace {
    logo: TextureHandle,
    product: TextureHandle,
    sprites: TextureHandle,
    pub(crate) left: Menu,
    path: Option<PathBuf>,
    pub(crate) anordnung: crate::rahmen::arbeitsraum::Anordnung,
    pub(crate) anordnung_laden: bool,
    pub(crate) zuletzt: Option<crate::rahmen::arbeitsraum::Anordnung>,
    pub(crate) inspector: Option<bool>,
    pub(crate) plan_rect: Option<(Rect, Vec2)>,
    /// Höhe der Zeichenfläche beim letzten Einpassen.
    pub(crate) fit_hoehe: f32,
    pub(crate) wechsel: Option<crate::bereich::Wechsel>,
}
pub(crate) fn texture(c: &Context, name: &str, data: &'static [u8]) -> TextureHandle {
    use std::sync::{Arc, OnceLock};
    // Die Wortmarken sind 2268 px breit. Das erste Fenster und die Bedienproben
    // melden teilweise nur 2048 px. Nur die beiden verkleinerten Fassungen teilen.
    static INVERS: OnceLock<Arc<ColorImage>> = OnceLock::new();
    static FARBE: OnceLock<Arc<ColorImage>> = OnceLock::new();
    let max = c.input(|i| i.max_texture_side) as u32;
    let decode = |limit: u32| {
        let t = eframe::icon_data::from_png_bytes(data).expect("KIONOV-Marke");
        let pixels = if t.width.max(t.height) > limit {
            let rgba = image::RgbaImage::from_raw(t.width, t.height, t.rgba).unwrap();
            let small = image::DynamicImage::ImageRgba8(rgba).thumbnail(limit, limit).into_rgba8();
            ColorImage::from_rgba_unmultiplied(
                [small.width() as usize, small.height() as usize],
                small.as_raw(),
            )
        } else {
            ColorImage::from_rgba_unmultiplied([t.width as usize, t.height as usize], &t.rgba)
        };
        Arc::new(pixels)
    };
    let pixels = match (name, max) {
        ("KIONOV", 1134..=2267) => INVERS.get_or_init(|| decode(1134)).clone(),
        ("KIONOV Farbe", 1134..=2267) => FARBE.get_or_init(|| decode(1134)).clone(),
        _ => decode(max),
    };
    c.load_texture(name, pixels, TextureOptions::LINEAR)
}
impl Workspace {
    pub(crate) fn new(c: &Context) -> Self {
        Self {
            logo: texture(
                c,
                "KIONOV Farbe",
                include_bytes!("../assets/KIONOV-Farbe.png"),
            ),
            product: texture(c, ".plan", include_bytes!("../assets/KIONOV-Zusatz.png")),
            sprites: texture(
                c,
                "KIONOV Bereiche",
                include_bytes!("../assets/KIONOV-Symbole.png"),
            ),
            left: Menu::default(),
            path: None,
            anordnung: Default::default(),
            anordnung_laden: false,
            zuletzt:None,
            inspector: None,
            plan_rect: None,
            fit_hoehe: 0.,
            wechsel: None,
        }
    }
    pub(crate) fn restore(&mut self, root: PathBuf) {
        let path = root.join("Navigation.json");
        if let Ok(bytes) = std::fs::read(&path) {
            if let Ok(mode) = serde_json::from_slice::<Menu>(&bytes) {
                self.left = mode
            }
        }
        if let Ok(bytes) = std::fs::read(root.join("Arbeitsplatz.json")) {
            if let Ok(layout) = serde_json::from_slice(&bytes) {
                self.anordnung = layout;
                self.anordnung_laden = true;
            }
        }
        self.zuletzt=std::fs::read(root.join("LetzterArbeitsplatz.json")).ok().and_then(|b|serde_json::from_slice(&b).ok());
        self.anordnung_laden|=self.zuletzt.is_some();
        self.path = Some(path)
    }
    pub(crate) fn zuletzt_sichern(&self)->std::io::Result<()>{
        if let (Some(p),Some(a))=(self.path.as_ref().and_then(|p|p.parent()),&self.zuletzt){
            std::fs::create_dir_all(p)?;
            let neu=p.join(format!("LetzterArbeitsplatz.{}.tmp",std::process::id()));
            std::fs::write(&neu,serde_json::to_vec(a)?)?;
            std::fs::rename(neu,p.join("LetzterArbeitsplatz.json"))?;
        }
        Ok(())
    }
    pub(crate) fn anordnung_sichern(&self) -> std::io::Result<bool> {
        let Some(p) = self.path.as_ref().and_then(|p| p.parent()) else {return Ok(false)};
        std::fs::create_dir_all(p)?;
        std::fs::write(p.join("Arbeitsplatz.json"),serde_json::to_vec(&self.anordnung)?)?;
        Ok(true)
    }
    fn change(&mut self, mode: Menu) -> std::io::Result<()> {
        self.left = mode;
        if let Some(p) = &self.path {
            if let Some(parent) = p.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::write(p, serde_json::to_vec(&mode)?)?;
        }
        Ok(())
    }
    fn icon(&self, p: &Painter, q: Pos2, i: usize, size: f32, color: Color32) {
        let uv = pos2((i % 8) as f32 / 8., (i / 8) as f32 / 3.);
        p.image(
            self.sprites.id(),
            Rect::from_center_size(q, Vec2::splat(size)),
            Rect::from_min_size(uv, vec2(1. / 8., 1. / 3.)),
            color,
        );
    }
    pub(crate) fn brand(&self, ui: &mut Ui, small: bool) -> Response {
        let w = if small { 150. } else { 198. };
        let (r, a) = ui.allocate_exact_size(vec2(w, 42.), Sense::click());
        let mark = w * 126. / 198.;
        let p = ui.painter();
        let uv = Rect::from_min_max(Pos2::ZERO, pos2(1., 1.));
        p.image(
            self.logo.id(),
            Rect::from_center_size(
                r.left_center() + vec2(mark / 2., 0.),
                vec2(mark, mark / 4.5),
            ),
            uv,
            WHITE,
        );
        p.image(
            self.product.id(),
            Rect::from_center_size(
                r.right_center() - vec2((w - mark) * 0.5, 0.),
                vec2(w - mark, (w - mark) * 0.5),
            ),
            uv,
            WHITE,
        );
        access(a, "Projekt wählen", None)
    }
    fn control(&self, ui: &mut Ui, icon: usize, title: &str, active: bool) -> Response {
        let (r, a) = ui.allocate_exact_size(Vec2::splat(36.), Sense::click());
        if a.hovered() || active {
            ui.painter()
                .rect_filled(r, 9, if active { SOFT } else { PAPER });
        }
        self.icon(
            ui.painter(),
            r.center(),
            icon,
            20.,
            if active { TEAL } else { INK },
        );
        access(a, title, Some(active)).on_hover_text(title)
    }
    fn search(&self, ui: &mut Ui, width: f32) -> Response {
        if width < 150. {
            return self.control(ui, 1, "Befehl suchen · Strg+K", false);
        }
        let (r, a) = ui.allocate_exact_size(vec2(width, 36.), Sense::click());
        let p = ui.painter();
        p.rect(
            r,
            9,
            PAPER,
            Stroke::new(1f32, if a.hovered() { TEAL } else { EDGE }),
            StrokeKind::Inside,
        );
        self.icon(p, r.left_center() + vec2(18., 0.), 1, 17., SUB);
        p.text(
            r.left_center() + vec2(34., 0.),
            Align2::LEFT_CENTER,
            if width >= 242. {
                "Befehl oder Bauteil"
            } else {
                "Suchen"
            },
            FontId::proportional(13.),
            SUB,
        );
        p.text(
            r.right_center() - vec2(12., 0.),
            Align2::RIGHT_CENTER,
            "Strg+K",
            sem(11.5),
            SUB,
        );
        access(a, "Befehl oder Bauteil suchen", None)
    }
    fn destination(&self, ui: &mut Ui, link: Link, active: bool, text: bool) -> Response {
        // STR-12: Mit „Tragwerk“ passt die Navigation so auch in 720 px Höhe.
        let row = if ui.ctx().screen_rect().height() < 760. {
            38.
        } else {
            42.
        };
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), row), Sense::hover());
        let a = ui.interact(r, Id::new(("KIONOV-Bereich", link.id)), Sense::click());
        let p = ui.painter();
        let ink = if active { WHITE } else { ON_DARK };
        if active || a.hovered() {
            p.rect_filled(r, 9, if active { ACTIVE } else { LINE });
        }
        if active {
            p.rect_filled(
                Rect::from_center_size(r.left_center() + vec2(1.5, 0.), vec2(3., 26.)),
                2,
                AQUA,
            );
        }
        let ort = if text { r.left_center() + vec2(22., 0.) } else { r.center() };
        let farbe = if active { AQUA } else { ON_DARK };
        if link.icon == TRAGWERK {
            tragwerkszeichen(p, ort, farbe); // STR-12
        } else {
            self.icon(p, ort, link.icon, 19., farbe);
        }
        if text {
            p.text(
                r.left_center() + vec2(42., 0.),
                Align2::LEFT_CENTER,
                link.title,
                if active {
                    sem(14.)
                } else {
                    FontId::proportional(14.)
                },
                ink,
            );
        }
        #[cfg(test)]
        ui.ctx().data_mut(|d| {
            d.insert_temp(Id::new(("Ziel", link.title)), r.intersect(ui.clip_rect()))
        });
        let a = access(a, link.title, Some(active));
        // Ein dynamisch gemessener Tooltip kann im allerersten Frame die
        // Schaltfläche blockieren. Der Hinweis sitzt außerhalb der Leiste
        // und hat selbst keine anklickbare Fläche.
        if !text && (a.hovered() || a.has_focus()) {
            let pen = ui
                .ctx()
                .layer_painter(LayerId::new(Order::Tooltip, Id::new(("Zielname", link.id))));
            let galley = pen.layout_no_wrap(link.title.into(), sem(13.), WHITE);
            let area = Rect::from_min_size(
                pos2(r.right() + 18., r.center().y - 16.),
                vec2(galley.size().x + 22., 32.),
            );
            pen.rect_filled(area, 6, NAVY);
            pen.galley(area.center() - galley.size() * 0.5, galley, WHITE);
        }
        a
    }
}
fn access(a: Response, label: &str, selected: Option<bool>) -> Response {
    a.widget_info(|| {
        if let Some(current) = selected {
            WidgetInfo::selected(WidgetType::SelectableLabel, a.enabled(), current, label)
        } else {
            WidgetInfo::labeled(WidgetType::Button, a.enabled(), label)
        }
    });
    if a.has_focus() {
        a.ctx.layer_painter(a.layer_id).rect_stroke(
            a.rect.expand(1.),
            6,
            Stroke::new(2f32, TEAL),
            StrokeKind::Outside,
        );
    }
    a.on_hover_cursor(CursorIcon::PointingHand)
}
#[derive(Clone, Copy)]
struct Link {
    id: &'static str,
    title: &'static str,
    icon: usize,
    action: Action,
}
const fn link(id: &'static str, title: &'static str, icon: usize, action: Action) -> Link {
    Link {
        id,
        title,
        icon,
        action,
    }
}
/// STR-12: Eigenes Zeichen, das Symbolbild enthält kein passendes.
const TRAGWERK: usize = usize::MAX;
/// Rahmen mit zwei Stützen, Riegel und Auflagern.
fn tragwerkszeichen(p: &Painter, q: Pos2, color: Color32) {
    let linie = |a: Vec2, b: Vec2| {
        p.line_segment([q + a, q + b], Stroke::new(1.7_f32, color));
    };
    linie(vec2(-8., -6.5), vec2(8., -6.5));
    for x in [-6., 6.] {
        linie(vec2(x, -6.5), vec2(x, 6.5));
        linie(vec2(x - 2.8, 7.), vec2(x + 2.8, 7.));
    }
    linie(vec2(-6., 0.), vec2(6., 0.));
}
const LINKS: &[(&str, &[Link])] = &[
    (
        "PROJEKT",
        &[
            link("projekt", "Projekt", 2, Action::Start),
            link("aufmass", "Aufmaß", 3, Action::Survey),
            link("standort", "Grundstück", 7, Action::Site),
            link("umbau", "Bestand und Umbau", 5, Action::Phases),
        ],
    ),
    (
        "PLANUNG",
        &[
            link("entwurf", "Architektur", 4, Action::Plan),
            link("ausbau", "Gebäudetechnik", 6, Action::Tech),
            link("tragwerk", "Tragwerk", TRAGWERK, Action::Tragwerk), // STR-12
            link("koordination", "Koordination", 9, Action::References),
            link("analyse", "Analyse", 8, Action::Analysis),
        ],
    ),
    (
        "ERGEBNISSE",
        &[
            link("ausgabe", "Planausgabe", 10, Action::Output),
            link("mengen", "Baukosten", 22, Action::Costs),
            link("baustelle", "Baustelle", 23, Action::Field),
        ],
    ),
];

impl Plan {
    fn special(&self) -> bool {
        self.tech.open || self.out.open || self.st.open || self.ng.open || self.section.open
            || self.tragwerk.open // STR-12
    }
    pub(crate) fn active_zone(&self) -> &'static str {
        if self.entry.startseite() || self.structure.open || self.journal.open || self.regeln.open || self.agentenlauf.offen {
            "projekt"
        } else if self.survey.open
            || self.recordings.open
            || self.camera.open
            || self.scans.open
            || self.photos.open
            || self.bridges.open
            || self.sources.open
            || self.inspections.open
            || self.bestandsluecken.open // KI-09
            || self.papierplan.open // ENT-04
        {
            "aufmass"
        } else if self.site.open || self.grading.open || self.survey_frame.open || self.aussenleitungen.open {
            "standort"
        } else if self.phases.open || self.tragwerksumbau.open {
            "umbau"
        } else if self.costs.open || self.richtpreise.open {
            "mengen"
        } else if self.references.open || self.bcf.open || self.staende.open || self.kollision.open {
            "koordination"
        } else if self.analysis.open {
            "analyse"
        } else if self.field.open {
            "baustelle"
        } else if self.sheets.open {
            "ausgabe"
        } else if self.tragwerk.open || self.stabmodell.open {
            "tragwerk" // STR-12, STR-02
        } else if self.strangschema.open {
            "ausbau" // SAN-06
        } else if self.tech.open || self.network.open || self.elektro.open || self.entwaesserung.open || self.solar.open {
            "ausbau"
        } else if self.fussbodenheizung.open {
            "ausbau" // HEI-03
        } else if self.dachsicherheit.open {
            "ausbau" // BIM-26
        } else if self.gruendach.open || self.dacheinbau.open || self.vorbau.open || self.flachdach.open || self.erschliessung.open || self.keller.open || self.schornstein.open || self.wandformen.open || self.dachrand.open || self.raumtypen.open || self.hausgruppe.open || self.halle.open || self.balkone.open {
            "entwurf" // BIM-23, BIM-24, BIM-38, BIM-25, BIM-16, BIM-37, BIM-13, BIM-35, BIM-40, BIM-42, BIM-32
        } else if self.out.open {
            "ausgabe"
        } else {
            "entwurf"
        }
    }
    pub(crate) fn menu_mode(&self, c: &Context) -> Menu {
        let mode = self
            .workspace
            .left
            .actual(c.screen_rect().width(), self.special() || self.section.panes.enabled);
        if self.grundriss_eingeklappt(c, mode) {
            Menu::Symbole
        } else {
            mode
        }
    }
    /// UX-03, Entscheidung Dietmar (18.12.2026): Im Grundriss mit CAD-Spalte
    /// startet die Navigation eingeklappt, damit Werkzeugpalette und
    /// Projektbrowser Platz haben. Nur bei „automatisch“; eine Wahl von Hand
    /// gilt weiter. Andere Arbeitsbereiche starten nach Standard aufgeklappt.
    fn grundriss_eingeklappt(&self, c: &Context, mode: Menu) -> bool {
        self.workspace.left == Menu::Auto && mode == Menu::Text && (self.cad_rahmen(c) || self.fachraum())
    }
    fn set_menu(&mut self, c: &Context, m: Menu) {
        if let Err(e) = self.workspace.change(m) {
            self.note(format!("Navigation für dieses Fenster geändert. Speichern der Einstellung fehlgeschlagen. {e}"),true);
        }
        c.request_repaint();
    }
    fn left_panel(&mut self, c: &Context) {
        let mode = self.menu_mode(c);
        if mode == Menu::Aus {
            return;
        }
        let text = mode == Menu::Text;
        let active = self.active_zone();
        SidePanel::left("kionov-bereiche")
            .resizable(false)
            .exact_width(mode.width())
            .frame(
                Frame::new()
                    .fill(NAVY)
                    .inner_margin(Margin::symmetric(10, 12)),
            )
            .show(c, |ui| {
                ui.spacing_mut().item_spacing.y = 3.;
                ui.style_mut().visuals.extreme_bg_color = NAVY;
                ui.style_mut().visuals.widgets.inactive.bg_fill = LINE;
                let spare = if ui.available_height() > 700. {
                    80.
                } else {
                    0.
                };
                ScrollArea::vertical()
                    .id_salt("bereiche")
                    .auto_shrink([false, true])
                    .max_height(ui.available_height() - spare)
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        for (n, (group, links)) in LINKS.iter().enumerate() {
                            if n > 0 {
                                ui.add_space(if text { 13. } else { 5. });
                            }
                            if text {
                                let (r, _) = ui.allocate_exact_size(
                                    vec2(ui.available_width(), 25.),
                                    Sense::hover(),
                                );
                                ui.painter().text(
                                    r.left_center() + vec2(13., 0.),
                                    Align2::LEFT_CENTER,
                                    *group,
                                    sem(10.5),
                                    QUIET,
                                );
                            } else if n > 0 {
                                let (r, _) = ui.allocate_exact_size(
                                    vec2(ui.available_width(), 6.),
                                    Sense::hover(),
                                );
                                ui.painter().hline(
                                    r.shrink(5.).x_range(),
                                    r.center().y,
                                    Stroke::new(1f32, LINE),
                                );
                            }
                            for &target in *links {
                                let enabled =
                                    self.proposal.is_none() || target.action == Action::Plan;
                                let a = ui
                                    .push_id(target.id, |ui| {
                                        ui.add_enabled_ui(enabled, |ui| {
                                            self.workspace.destination(
                                                ui,
                                                target,
                                                target.id == active,
                                                text,
                                            )
                                        })
                                        .inner
                                    })
                                    .inner;
                                if a.on_disabled_hover_text("Zuerst die aktuelle Änderung prüfen.")
                                    .clicked()
                                {
                                    self.gehe_zu(c, target.action)
                                }
                            }
                        }
                    });
                if spare > 0. {
                    ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                        let help = link("hilfe", "Tastaturhilfe", 16, Action::Search);
                        if self.workspace.destination(ui, help, false, text).clicked() {
                            self.help_open = true;
                        }
                        let (r, _) =
                            ui.allocate_exact_size(vec2(ui.available_width(), 6.), Sense::hover());
                        ui.painter()
                            .hline(r.x_range(), r.center().y, Stroke::new(1f32, LINE));
                    });
                }
            });
    }
    fn file_menu(&mut self, ui: &mut Ui) {
        ui.menu_button(bold("Datei", 13.), |ui| {
            ui.set_min_width(224.);
            for (name, act) in [
                ("Leeres Blatt     Strg+N", Action::Empty),
                ("Öffnen …     Strg+O", Action::Open),
                ("Projekt wählen", Action::Start),
                ("Gebäude entwerfen …", Action::Concept),
                ("Handskizze …", Action::Handskizze),
                ("Projektstruktur …", Action::Structure),
                ("Änderungsverlauf …", Action::Journal),
                ("Speichern     Strg+S", Action::Save),
            ] {
                if ui.button(name).clicked() {
                    ui.close_menu();
                    if act == Action::Save {
                        self.run_entry_action(act)
                    } else {
                        self.gehe_zu(ui.ctx(), act)
                    }
                }
            }
            if ui.button("Speichern unter …     Strg+Umschalt+S").clicked() {
                ui.close_menu();
                self.save_as("kplan");
            }
            ui.separator();
            if ui.button("Fachmodell in 3D").on_hover_text("Modell so ansehen wie in den anderen KIONOV-Programmen").clicked() {
                ui.close_menu();
                self.fachansicht_oeffnen();
            }
            if ui.button("Fachmodelle …").on_hover_text("Schreibrechte und Veröffentlichung je Fachmodell").clicked() {
                ui.close_menu();
                self.open_fachmodelle();
            }
            if ui.button("PDF, IFC und Listen …").clicked() {
                ui.close_menu();
                self.out.tab = 0;
                self.gehe_zu(ui.ctx(), Action::Output)
            }
            if ui.button("SVG · Schnitt mit Details").clicked() {
                ui.close_menu();
                self.export_section()
            }
            if self.ng.open && ui.button("SVG · Detailserie").clicked() {
                ui.close_menu();
                self.export_cuts()
            }
            // IFC-13: DXF und SVG stehen mit den übrigen Formaten im Fenster.
            if ui.button("Ausgeben …").on_hover_text("PDF, DXF, SVG, Excel, CSV, glTF und OBJ").clicked() {
                ui.close_menu();
                self.gehe_zu(ui.ctx(), Action::Ausgeben)
            }
            if ui.button("JSON · Austauschkopie").clicked() {
                ui.close_menu();
                self.save_as("json");
            }
            ui.separator();
            if ui.button("Tastaturhilfe     F1").clicked() {
                ui.close_menu();
                self.help_open = true;
            }
            if ui.button("Sprachbefehle …").clicked() {
                ui.close_menu();
                self.run_entry_action(Action::Voice);
            }
            if ui.button("Navigation automatisch anpassen").clicked() {
                ui.close_menu();
                self.set_menu(ui.ctx(), Menu::Auto);
            }
        });
    }
    fn work_header(&mut self, c: &Context) {
        TopBottomPanel::top("system")
            .exact_height(48.)
            .frame(
                Frame::new()
                    .fill(WHITE)
                    .inner_margin(Margin::symmetric(14, 0)),
            )
            .show(c, |ui| {
                ui.horizontal_centered(|ui| {
                    let width = c.screen_rect().width();
                    let small = width < 1000.;
                    let mode = self.menu_mode(c);
                    let automatisch = self
                        .workspace
                        .left
                        .actual(width, self.special() || self.section.panes.enabled);
                    // Eingeklappt gestartet: der erste Klick klappt auf.
                    let next = if self.grundriss_eingeklappt(c, automatisch) {
                        Menu::Text
                    } else {
                        self.workspace.left.next(width, self.special())
                    };
                    let label = match next {
                        Menu::Text => "Navigation aufklappen",
                        Menu::Aus => "Navigation ausblenden",
                        _ if mode == Menu::Aus => "Navigation einblenden",
                        _ => "Nur Symbole anzeigen",
                    };
                    if self.workspace.control(ui, 0, label, false).clicked() {
                        self.set_menu(c, next)
                    }
                    if self
                        .workspace
                        .brand(ui, small)
                        .on_hover_text("Projekt wählen")
                        .clicked()
                        && self.proposal.is_none()
                    {
                        self.gehe_zu(c, Action::Start)
                    }
                    ui.add_space(if small { 2. } else { 14. });
                    if self.proposal.is_none()
                        && self
                            .workspace
                            .search(ui, ((width - 840.) * 0.52).clamp(36., 340.))
                            .clicked()
                    {
                        self.open_commands()
                    }
                    if !small {
                        ui.add_space(12.);
                    }
                    if self.book.house.is_some() && !self.entry.startseite() && !self.special() {
                        self.fachkopf(ui);
                    }
                    let w = (ui.available_width() - if small { 194. } else { 335. }).clamp(48., 300.);
                    let ungesichert = self.dirty_label();
                    let name = format!(
                        "{}{}",
                        self.title,
                        if ungesichert { "  •" } else { "" }
                    );
                    if ui
                        .add_sized(
                            vec2(w, 34.),
                            Label::new(bold(name, 14.)).truncate().sense(Sense::click()),
                        )
                        .on_hover_text("Projekt wählen")
                        .clicked()
                        && self.proposal.is_none()
                    {
                        self.gehe_zu(c, Action::Start)
                    }
                    if !small && ui.available_width() > 390. {
                        let revision = self.files.revision().map_or_else(
                            || "Entwurf".to_string(),
                            |r| format!("Rev. {}", r.number),
                        );
                        ui.label(txt(revision))
                            .on_hover_text("Zuletzt lokal gesicherter Projektstand");
                        if ui.available_width()>480. {
                            if self.analysis.fachstand() {
                                ui.label(txt("Bauphysik · offen").color(WARNUNG))
                                    .on_hover_text("Entwurf vor dem Speichern in das Modell übernehmen.");
                            } else if self.analysis.pending() {
                                ui.label(txt("Analyse · Eingaben offen").color(WARNUNG));
                            } else if self.tragwerk.eingaben() {
                                ui.label(txt("Tragwerk · Eingaben offen").color(WARNUNG));
                            } else if self.unsaved_tools() {
                                ui.label(txt("Entwurf offen").color(WARNUNG));
                            } else if ungesichert {
                                ui.label(txt("Ungespeichert").color(WARNUNG));
                            }
                        }
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.add_enabled_ui(self.proposal.is_none(), |ui| {
                            let offen = ungesichert;
                            if ui
                                .add_sized(
                                    vec2(if small { 84. } else { 104. }, 36.),
                                    Button::new(bold("Speichern", 13.).color(if offen {
                                        WHITE
                                    } else {
                                        INK
                                    }))
                                        .fill(if offen { HAUPT } else { WHITE })
                                        .stroke(Stroke::new(1f32, if offen { HAUPT } else { EDGE }))
                                        .corner_radius(9),
                                )
                                .on_hover_text("Lokal als KPLAN speichern · Strg+S")
                                .clicked()
                            {
                                self.save("kplan");
                            }
                            self.file_menu(ui);
                        });
                        if self
                            .workspace
                            .control(ui, 12, "KI und Konto", self.konto.remote)
                            .clicked()
                        {
                            self.konto.show()
                        }
                    });
                });
            });
    }
    pub(crate) fn inspector_open(&self, c: &Context) -> bool {
        self.proposal.is_some()
            || self.ng.agenda
            || self.plate_selected()
            || self.stair_selected()
            || self.workspace.inspector.unwrap_or_else(|| {
                // Die CAD-Spalte nimmt die Breite nur, wenn daneben Platz für
                // den Inspektor bleibt (`crate::rahmen::spaltenbreite`).
                let width = c.screen_rect().width() - self.menu_mode(c).width();
                (!self.section.panes.enabled || width >= 1220.) && width >= 930.
                    && (self.sel.is_some()
                        || self.group_active()
                        || self.house_mode()
                        || self.tool != Tool::Select)
            })
    }
    pub(crate) fn workspace_ui(&mut self, c: &Context) {
        if self.workspace.anordnung_laden && self.book.house.is_some() && !self.entry.open {
            self.workspace.anordnung_laden=false;
            self.zuletzt_laden(c);
        }
        self.work_header(c);
        self.left_panel(c);
        self.statuszeile(c);
        if self.tech.open || self.tragwerk.open {
            self.kennzahlenzeilen(c); // LIVE-01, sonst nach den Seitenspalten
        }
        self.cad_spalte(c);
        crate::bereich::festlegen(c, c.available_rect());
        if self.tech.open || self.out.open || self.tragwerk.open || self.fachraum() {
            return;
        }
        TopBottomPanel::top("ansichten")
            .exact_height(40.)
            .frame(
                Frame::new()
                    .fill(WHITE)
                    .stroke(Stroke::new(1f32, EDGE))
                    .inner_margin(Margin::symmetric(14, 0)),
            )
            .show(c, |ui| {
                ui.horizontal_centered(|ui| {
                    let room = ui.available_width();
                    ui.spacing_mut().item_spacing.x = 3.;
                    let active = if self.st.open {
                        Action::Stairs
                    } else if self.ng.open {
                        Action::Detail
                    } else if self.section.open {
                        Action::Section
                    } else if self.perspective {
                        Action::Model
                    } else {
                        Action::Plan
                    };
                    // Die Geschosswahl steht in jeder Ansicht an derselben Stelle.
                    // Mit Projektbrowser liegt nur der Hausaufbau links.
                    let browser = self.cad_breite(c) >= crate::rahmen::BREIT;
                    if !self.special() && self.book.house.is_some() {
                        let frei = self.proposal.is_none() && self.job.is_none();
                        ui.add_enabled_ui(frei, |ui| self.level_picker(ui));
                        ui.add_space(6.);
                    }
                    if !browser && !self.special() {
                        self.build_house_menu(ui);
                    }
                    for (act, t, s, w) in [
                        (Action::Plan, "Grundriss", "plan", 106.),
                        (Action::Model, "3D", "cube", 59.),
                        (Action::Section, "Schnitt", "", 72.),
                    ] {
                        let available =
                            self.proposal.is_none() || matches!(act, Action::Model | Action::Plan);
                        if ui
                            .add_enabled_ui(available, |ui| {
                                let on=if active==Action::Plan && self.section.panes.section_visible() {
                                    act==Action::Section
                                }else{act==active};
                                // Ansichtsreiter: aktive Ansicht mit Petrol-Unterstrich.
                                let r = crate::bedienung::key(ui, w, 32., s, t, on, false);
                                if on {
                                    ui.painter().hline(
                                        r.rect.shrink2(vec2(8., 0.)).x_range(),
                                        r.rect.bottom() + 5.,
                                        Stroke::new(2.5f32, TEAL),
                                    );
                                }
                                r
                            })
                            .inner
                            .clicked()
                        {
                            if act==Action::Section && !self.special() {
                                self.split_section();
                            } else if act==Action::Plan && self.section.panes.enabled && active==Action::Plan {
                                self.single_plan();
                            } else if act!=active {
                                self.run_entry_action(act)
                            }
                        }
                    }
                    if !self.special() && !self.perspective && self.proposal.is_none() {
                        self.pane_menu(ui);
                        ui.add_space(10.);
                        // Bauteile und Änderungen stehen in der Palette, am
                        // Rechtsklick und in der Befehlssuche. Keine Fachmenüs.
                        if self.section.panes.placing() {
                            self.place_hint(ui);
                        }
                    }
                    if self.proposal.is_some() && room > 560. {
                        ui.add_space(10.);
                        ui.label(txt(if self.swap { "Original" } else { "KI-Vorschlag" }));
                        if let Some(i) = self.sel.and_then(|id| find(self.current(), id)) {
                            ui.label(bold(format!("{}  {:02}", name(i.kind), i.id), 13.).color(TEAL));
                        }
                    }
                    if !self.special() && self.proposal.is_none() && !self.ng.agenda && ui.available_width() > 430. {
                        self.cae_leiste(ui);
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        // UX-06: Agent und Eigenschaften teilen sich die rechte
                        // Spalte. Der aktive Knopf schließt sie wieder.
                        let agent = self.rahmen.agent.offen;
                        if !self.special() && !self.ng.agenda {
                            let r = crate::bedienung::key(ui, 78., 32., "ai", "Agent", agent, false)
                                .on_hover_text("Mit dem Agenten arbeiten: Auftrag, Vorschlag, Annehmen   Strg+J");
                            #[cfg(test)]
                            ui.ctx().data_mut(|d| d.insert_temp(Id::new(("Agent", "Knopf".to_owned())), r.rect));
                            if r.clicked() {
                                self.agent_umschalten()
                            }
                        }
                        if !self.special() && self.proposal.is_none() && !self.ng.agenda {
                            if ui
                                .selectable_label(
                                    self.inspector_open(c) && !agent,
                                    if room < 640. {
                                        "Daten"
                                    } else {
                                        "Eigenschaften"
                                    },
                                )
                                .clicked()
                            {
                                self.workspace.inspector = Some(agent || !self.inspector_open(c));
                                self.rahmen.agent.offen = false;
                                self.section.panes.clear_plate();
                                self.section.panes.clear_stair();
                            }
                        }
                        if self.ng.busy.is_some() || !self.ng.drafts.is_empty() || !self.ng.queue.is_empty() || self.ng.agenda {
                            if ui.available_width() > 162. {
                                self.task_button(ui);
                            }
                        }
                        // UX-06: Der Schalter „KI parallel“ steht nicht mehr hier. Er
                        // heißt „Details beim Zeichnen ausarbeiten“ und liegt im Menü
                        // „…“ des Agentenpanels und bei den Detailaufträgen.
                        if !self.special()
                            && !self.perspective
                            && self.book.section.is_some()
                            && self.tool == Tool::Select
                            && ui.available_width() > 75.
                        {
                            ui.toggle_value(&mut self.section.show_line, "A–A")
                                .on_hover_text("Schnittlinie einblenden");
                        }
                    });
                })
            });
    }
}
