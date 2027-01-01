use crate::{beispiel, kern::*, lokal::Backend};
use eframe::egui::*;
use std::{
    sync::{
        mpsc::{self, Receiver},
        Arc,
    },
    time::Instant,
};

pub const NAVY: Color32 = Color32::from_rgb(16, 27, 44);
pub const INK: Color32 = Color32::from_rgb(17, 32, 51);
pub const SUB: Color32 = Color32::from_rgb(82, 98, 120);
pub const EDGE: Color32 = Color32::from_rgb(215, 223, 232);
pub const PAPER: Color32 = Color32::from_rgb(247, 248, 250);
pub const TEAL: Color32 = Color32::from_rgb(0, 120, 140);
pub const AQUA: Color32 = Color32::from_rgb(67, 213, 230);
pub const SOFT: Color32 = Color32::from_rgb(222, 246, 248);
pub const WHITE: Color32 = Color32::WHITE;
pub const RED: Color32 = Color32::from_rgb(180, 35, 24);
pub const GUT: Color32 = Color32::from_rgb(8, 121, 83);
pub const WARNUNG: Color32 = Color32::from_rgb(145, 71, 7);
/// Die eine hervorgehobene Aktion je Aufgabe. Petrol bleibt für Auswahl,
/// Verweise und Maße.
pub const HAUPT: Color32 = INK;
pub fn sem(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("Semi".into()))
}
pub fn bold(txt: impl Into<String>, size: f32) -> RichText {
    RichText::new(txt).font(sem(size)).color(INK)
}
pub fn txt(t: impl Into<String>) -> RichText {
    RichText::new(t).size(12.).color(SUB)
}
pub fn name(k: Kind) -> &'static str {
    match k {
        Kind::Wall => "Wand",
        Kind::Line => "Linie",
        Kind::Circle => "Kreis",
        Kind::Door => "Tür",
        Kind::Window => "Fenster",
        Kind::Dim => "Maß",
        Kind::Light => "Leuchte",
        Kind::Air => "Luftauslass",
    }
}
pub fn find(doc: &Doc, id: u32) -> Option<&Item> {
    doc.items.iter().find(|i| i.id == id)
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tool {
    Select,
    Draw(Kind),
    Box,
    Pan,
}
impl Tool {
    pub fn title(self) -> &'static str {
        match self {
            Self::Select => "Auswahl",
            Self::Draw(k) => name(k),
            Self::Box => "Wandzug",
            Self::Pan => "Verschieben",
        }
    }
    pub fn needs_end(self) -> bool {
        matches!(
            self,
            Self::Box | Self::Draw(Kind::Wall | Kind::Line | Kind::Circle | Kind::Dim)
        )
    }
}
#[derive(Clone)]
pub struct History {
    pub doc: Doc,
    pub book: crate::detail::Book,
    pub title: String,
}
pub struct Drag {
    pub id: u32,
    pub start: Pt,
    pub grip: u8,
    pub trial: Result<Doc, String>,
}
pub struct Proposal {
    pub scope_info: Option<String>,
    pub request: String,
    pub next: Doc,
    pub altered: bool,
    pub original: String,
    pub source: Option<u32>,
}
#[derive(Debug)]
pub enum ResponsePlan {
    Drawing(Vec<Op>),
    Selection(crate::gruppenauftrag::Proposal),
}
pub struct Job {
    pub context: Option<crate::ausschnitt::Snapshot>,
    pub linked: bool,
    pub rx: Receiver<Result<ResponsePlan, String>>,
    pub base: Doc,
    pub request: String,
    pub since: Instant,
    pub source: Option<u32>,
}
pub struct ModelView {
    pub yaw: f32,
    pub pitch: f32,
    pub zoom: f32,
    pub pan: [f32; 2],
    pub(crate) target: Option<crate::raum::Target>,
    pub(crate) single: bool,
    pub renderer: crate::raum::Viewport,
}
/// Ergebnis der regulären Geschossprüfung, vor dem einzigen Eintrag im Verlauf.
pub(crate) struct Zeichenstand {
    pub doc:Doc,
    pub book:crate::detail::Book,
    pub summary:String,
    pub change:crate::moebel::Reflow,
    pub issues:Vec<String>,
    layers:String,
    manual:bool,
    floor:usize,
}

pub struct Plan {
    pub(crate) status_dirty: std::cell::Cell<Option<bool>>,
    pub(crate) workspace: crate::arbeitsplatz::Workspace,
    pub(crate) rahmen: crate::rahmen::Rahmen,
    pub(crate) konto: crate::konto::Konto,
    // Große Bereiche liegen in einer Box: `Plan` wird beim Anlegen und in Prüfwegen als
    // Wert weitergereicht, jede Kopie belegt sonst rund 250 KB auf dem Stapel.
    // Der Dialog samt Fachaufträgen bleibt auch beim Verschieben eines
    // kompletten Arbeitsplatzes außerhalb des begrenzten Windows-Stacks.
    pub(crate) live: Box<crate::begleitung::Live>,
    pub(crate) concept: Box<crate::entwurf::Studio>,
    pub files: Box<crate::dateien::Files>,
    pub entry: crate::einstieg::Entry,
    pub join: Box<crate::verbinden::Join>,
    pub rooms: Box<crate::raumdaten::RoomUI>,
    pub types: Box<crate::typen::TypeUI>,
    pub constraints: Box<crate::bindungen::ConstraintUI>,
    pub field: crate::baustelle::Editor,
    pub help_open: bool,
    pub voice: Box<crate::buero::Voice>,
    pub(crate) part_dialog:Option<(String,crate::library::picker::Picker)>,
    pub analysis: Box<crate::analyse::Editor>,
    pub office: crate::buero::Editor,
    pub(crate) regeln: crate::regelwerk::Editor, // EUR-03
    pub(crate) entwaesserung: Box<crate::regenwasser::Editor>, // REG-01
    pub(crate) dachrand: Box<crate::baukoerper::dach::randfenster::Editor>, // BIM-13
    pub(crate) gruendach: Box<crate::gruendach::Editor>, // BIM-23
    pub(crate) flachdach: Box<crate::flachdach::Editor>, // BIM-25
    pub(crate) solar: Box<crate::solar::Editor>, // BIM-22
    pub(crate) dacheinbau: Box<crate::dacheinbau::Editor>, // BIM-24
    pub(crate) vorbau: Box<crate::vorbau::Editor>, // BIM-38
    pub(crate) dachsicherheit: Box<crate::dachsicherheit::Editor>, // BIM-26
    pub(crate) tragwerksumbau: Box<crate::tragwerksumbau::Editor>, // STR-09
    pub(crate) stabmodell: Box<crate::stabmodell::Editor>, // STR-02, STR-05
    pub(crate) hausgruppe: Box<crate::hausgruppe::Editor>, // BIM-40
    pub(crate) uebergabe: Box<crate::uebergabe::Editor>, // PLN-12, KOD-07
    pub(crate) erschliessung: Box<crate::erschliessung::Editor>, // BIM-16
    pub(crate) achsen: crate::achsen::werkzeug::Werkzeug, // BIM-33
    pub(crate) raumtypen: Box<crate::raumtypen::Editor>, // BIM-35
    pub(crate) halle: Box<crate::halle::Editor>, // BIM-42
    pub(crate) balkone: Box<crate::balkon::Editor>, // BIM-32
    pub(crate) aussenleitungen: Box<crate::aussenleitungen::Editor>, // LAND-10
    pub(crate) staende: Box<crate::referenzen::staende::Editor>, // KOD-04
    pub(crate) kollision: Box<crate::kollision::Editor>, // KOD-05
    pub(crate) offenliste: Box<crate::offenliste::Offenliste>, // KI-16
    pub(crate) papierplan: Box<crate::papierplan::Editor>, // ENT-04
    pub(crate) textentwurf: Box<crate::textentwurf::Editor>, // KI-08
    pub(crate) keller: Box<crate::werkbereich::Editor<crate::keller::Bereich>>, // BIM-37
    pub(crate) schornstein: Box<crate::werkbereich::Editor<crate::schornstein::Bereich>>, // BIM-37
    pub(crate) fussbodenheizung: Box<crate::werkbereich::Editor<crate::fussbodenheizung::Bereich>>, // HEI-03
    pub(crate) wandformen: Box<crate::werkbereich::Editor<crate::baukoerper::wandform::auftrag::Bereich>>, // BIM-46
    pub costs: Box<crate::kosten::Editor>,
    pub(crate) richtpreise: Box<crate::richtpreise::Fenster>, // KOS-01
    pub site: Box<crate::gelaende::Editor>,
    pub(crate) blender: crate::blender::Editor, // CAD-12
    pub(crate) grading: crate::gelaende::erdarbeit::Editor,
    pub(crate) land_tools: Option<Box<crate::gelaende::erdarbeit::hanghaus::formen::Editor>>,
    pub(crate) survey_frame: crate::vermessung::dialog::Editor,
    pub(crate) structure: crate::gliederung::Editor,
    pub(crate) survey: crate::aufmass::Editor,
    pub(crate) sources: crate::aufmass::belege::dialog::Editor,
    pub(crate) impact: crate::folgen::dialog::Editor,
    pub(crate) bestandsluecken: crate::bestandspruefung::Uebersicht, // KI-09
    pub(crate) inspections: crate::aufmass::kontrollstand::dialog::Panel,
    pub(crate) recordings: crate::aufnahme::Panel,
    pub(crate) camera: crate::kamera::dialog::Editor,
    pub(crate) scans: Box<crate::laserscan::dialog::Editor>,
    pub(crate) photos: crate::bildserie::dialog::Editor,
    pub(crate) bridges: crate::uebergaenge::dialog::Editor,
    pub sheets: crate::planbuch::Editor,
    pub network: Box<crate::netze::Editor>,
    pub(crate) elektro: Box<crate::elektro::Editor>, // ELT-04
    pub volumes: Box<crate::baukoerper::Editor>,
    pub(crate) footing: crate::baukoerper::gruendung::Editor,
    pub phases: crate::phasen::Editor,
    pub references: Box<crate::referenzen::Editor>,
    pub(crate) bcf: crate::bcf::fenster::Fenster,
    pub tech: crate::technik::Workspace,
    pub ifc_view: crate::ifc_modell::Viewer,
    pub ifc_space: bool,
    pub series: Box<crate::serie::Editor>,
    pub offset: Option<crate::versatz::Offset>,
    pub campaign: crate::werkstatt::Campaign,
    pub out: Box<crate::ausgabe_ki::Output>,
    pub st: crate::stufen::State,
    pub bau: Box<crate::ebenen::Bau>,
    pub section: crate::querschnitt::Section,
    pub book: crate::detail::Book,
    pub saved_book: Box<crate::detail::Book>,
    pub ng: Box<crate::studio::Studio>,
    pub(crate) threshold: crate::platte::boden::schwelle::Agent,
    pub doc: Doc,
    pub title: String,
    pub(crate) back: Vec<crate::journal::Step>,
    pub(crate) future: Vec<crate::journal::Step>,
    pub(crate) revision: crate::journal::Clock,
    pub(crate) journal: crate::journal::Editor,
    pub(crate) profiler: crate::profil::Editor,
    pub(crate) former: crate::profilbau::Editor,
    pub(crate) reshape: crate::umformen::Editor,
    pub(crate) cutter: crate::profilbau::schnitt::Editor,
    pub(crate) grips: crate::greifen::Editor,
    pub(crate) families: crate::typen::familie::Editor,
    pub(crate) furnishing: crate::moebel::Editor,
    pub(crate) studio: crate::atelier::Editor,
    pub(crate) start_render: bool,
    pub(crate) start_fachansicht: bool,
    pub(crate) fachansicht: Option<crate::modellkern::fachansicht::Fachansicht>,
    pub saved: Doc,
    pub tool: Tool,
    pub sel: Option<u32>,
    pub edit: Option<Item>,
    pub anchor: Option<Pt>,
    pub first: Option<Pt>,
    pub cursor: Pt,
    pub dist: String,
    pub(crate) masse: crate::masszahl::Zustand,
    pub(crate) decke: crate::platte::decke::werkzeug::Werkzeug,
    pub(crate) stuetze: crate::stuetze::werkzeug::Werkzeug,
    pub(crate) ausbau: crate::ausbau::Werkzeug, // BIM-17
    pub(crate) fassade: crate::fassade::dialog::Werkzeug, // BIM-15
    pub(crate) glaswand: crate::glaswand::dialog::Werkzeug, // BIM-39
    pub(crate) luft: crate::lueftung::Fenster, // LUE-03
    pub(crate) trinkwasser: crate::trinkwasser::Fenster, // SAN-01
    pub(crate) abwasser: crate::abwasser::Fenster, // SAN-04
    pub(crate) strangschema: Box<crate::strangschema::Editor>, // SAN-06
    pub(crate) tragwerkslauf: crate::tragwerkslauf::Fenster, // STR-10
    pub(crate) tragwerksagent: crate::agent::tragwerk::Tragwerksagent, // STR-17
    pub(crate) tragwerk: Box<crate::tragwerksbereich::Bereich>, // STR-12
    pub(crate) heizlast: crate::heizlast::Fenster, // HEI-01
    pub(crate) mitrechnung: Box<crate::mitrechnung::Mitrechnung>, // LIVE-01
    pub(crate) agentenlauf: Box<crate::agentenlauf::Agentenlauf>, // KI-15
    pub(crate) entscheidungen: Box<crate::mitrechnung::entscheidung::Entscheidungen>, // LIVE-04
    pub(crate) barrierefrei: crate::barrierefrei::Werkzeug, // BAA-01
    pub(crate) anschlussdetail: crate::anschlussdetail::Werkzeug, // DET-03
    // BIM-14: Bauart, Anschlag und Höhe beim Setzen von Türen und Fenstern.
    pub(crate) oeffnung: crate::oeffnung::werkzeug::Werkzeug,
    // BIM-11: Teilgeschoss, Luftraum und Rücksprung zeichnen.
    pub(crate) teilg: crate::teilgeschoss::Werkzeug,
    pub(crate) brandschutz: crate::brandschutz::Werkzeug, // BRA-01
    pub(crate) einheiten: crate::einheiten::Werkzeug, // BIM-34
    pub(crate) zonen: Box<crate::zonen::Werkzeug>, // ENE-01, KUE-01
    pub(crate) gebaeudehuelle: Box<crate::gebaeudehuelle::Werkzeug>, // ENE-02, ENE-03
    pub(crate) listen: crate::listen::Werkzeug, // PLN-08
    pub(crate) leistungen: Box<crate::leistungsverzeichnis::Werkzeug>, // PLN-09
    pub(crate) fortschreibung: Box<crate::kostenfortschreibung::Werkzeug>, // PLN-10
    pub(crate) fachformate: Box<crate::fachformate::Werkzeug>, // IFC-13
    pub(crate) text: crate::text::Werkzeug,
    pub drag: Option<Drag>,
    pub grid: f64,
    pub snap: bool,
    pub ortho: bool,
    pub linked: bool,
    pub focus_selection: bool,
    pub dictation: Option<Receiver<Result<String, String>>>,
    pub thick: f64,
    pub height: f64,
    pub door: f64,
    pub window: f64,
    pub scale: f32,
    pub center: Pt,
    pub fit: bool,
    pub area: Rect,
    pub perspective: bool,
    pub view: ModelView,
    pub prompt: String,
    pub proposal: Option<Proposal>,
    pub job: Option<Job>,
    pub server: Option<Arc<Backend>>,
    pub notice: Option<(String, bool, Instant)>,
    pub logo: TextureHandle,
    pub close_confirm: bool,
    pub allow_exit: bool,
    pub loading: Option<Receiver<Arc<Backend>>>,
    pub screenshot: crate::kontrolle::Capture,
    pub group: crate::gruppe::Group,
    pub remove_floor: bool,
    pub identity_open: bool,
    pub swap: bool,
}
// Neue große Bereiche gehören ebenfalls in eine Box. Sonst wächst jede Kopie
// auf dem Stapel wieder mit und die Übersetzung bricht hier ab.
const _: () = assert!(std::mem::size_of::<Plan>() <= 64 * 1024);
fn style(ctx: &Context) {
    let mut f = FontDefinitions::default();
    for (name, bytes) in [
        (
            "Inter",
            include_bytes!("../assets/Inter-Regular.ttf").as_slice(),
        ),
        (
            "Semi",
            include_bytes!("../assets/Inter-SemiBold.ttf").as_slice(),
        ),
        (
            "Brand",
            include_bytes!("../assets/Montserrat-SemiBold.ttf").as_slice(),
        ),
    ] {
        f.font_data
            .insert(name.into(), FontData::from_static(bytes).into());
        if name == "Inter" {
            f.families
                .get_mut(&FontFamily::Proportional)
                .unwrap()
                .insert(0, name.into());
        } else {
            let mut fonts = f.families[&FontFamily::Proportional].clone();
            fonts.insert(0, name.into());
            f.families.insert(FontFamily::Name(name.into()), fonts);
        }
    }
    ctx.set_fonts(f);
    let mut v = Visuals::light();
    v.override_text_color = Some(INK);
    v.window_fill = WHITE;
    v.panel_fill = WHITE;
    v.selection.bg_fill = SOFT;
    v.selection.stroke = Stroke::new(1.5_f32, TEAL);
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, EDGE);
    v.widgets.inactive.weak_bg_fill = PAPER;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, EDGE);
    v.widgets.hovered.weak_bg_fill = SOFT;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, TEAL);
    v.widgets.active.weak_bg_fill = SOFT;
    for w in [
        &mut v.widgets.noninteractive,
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.open,
    ] {
        w.corner_radius = CornerRadius::same(9);
    }
    v.menu_corner_radius = CornerRadius::same(14);
    v.window_corner_radius = CornerRadius::same(18);
    v.window_stroke = Stroke::new(1.0_f32, EDGE);
    ctx.set_visuals(v);
    ctx.style_mut(|s| {
        s.animation_time = 0.14;
        s.spacing.item_spacing = vec2(6., 6.);
        s.spacing.button_padding = vec2(9., 6.);
        s.spacing.interact_size.y = 26.;
        s.text_styles
            .insert(TextStyle::Body, FontId::proportional(14.));
        s.text_styles.insert(TextStyle::Button, sem(13.));
    });
}
impl Plan {
    pub fn new(ctx: &Context) -> Self {
        style(ctx);
        let logo = crate::arbeitsplatz::texture(ctx, "KIONOV", include_bytes!("../assets/KIONOV-Invers.png"));
        let doc = beispiel::haus();
        let edit = find(&doc, 18).cloned();
        Self {
            status_dirty: Default::default(),
            workspace: crate::arbeitsplatz::Workspace::new(ctx),
            rahmen: Default::default(),
            konto: Default::default(),
            live: Default::default(),
            concept: Default::default(),
            entry: Default::default(),
            join: Default::default(),
            rooms: Default::default(),
            types: Default::default(),
            constraints: Default::default(),
            field: Default::default(),
            help_open: false,
            voice: Default::default(),
            part_dialog:None,
            analysis: Default::default(),
            office: Default::default(),
            regeln: Default::default(), // EUR-03
            entwaesserung: Default::default(), // REG-01
            dachrand: Default::default(), // BIM-13
            gruendach: Default::default(), // BIM-23
            flachdach: Default::default(), // BIM-25
            solar: Default::default(), // BIM-22
            dacheinbau: Default::default(), // BIM-24
            vorbau: Default::default(), // BIM-38
            dachsicherheit: Default::default(), // BIM-26
            tragwerksumbau: Default::default(), // STR-09
            stabmodell: Default::default(), // STR-02, STR-05
            hausgruppe: Default::default(), // BIM-40
            uebergabe: Default::default(), // PLN-12, KOD-07
            erschliessung: Default::default(), // BIM-16
            achsen: Default::default(), // BIM-33
            raumtypen: Default::default(), // BIM-35
            halle: Default::default(), // BIM-42
            balkone: Default::default(), // BIM-32
            aussenleitungen: Default::default(), // LAND-10
            staende: Default::default(), // KOD-04
            kollision: Default::default(), // KOD-05
            offenliste: Default::default(), // KI-16
            papierplan: Default::default(), // ENT-04
            textentwurf: Default::default(), // KI-08
            keller: Default::default(), // BIM-37
            schornstein: Default::default(), // BIM-37
            fussbodenheizung: Default::default(), // HEI-03
            wandformen: Default::default(), // BIM-46
            costs: Default::default(),
            richtpreise: Default::default(), // KOS-01
            site: Default::default(),
            grading: Default::default(),
            land_tools: None,
            survey_frame: Default::default(),
            structure: Default::default(),
            survey: Default::default(),
            sources: Default::default(),
            impact: Default::default(),
            bestandsluecken: Default::default(), // KI-09
            inspections: Default::default(),
            recordings: Default::default(),
            camera: Default::default(),
            scans: Default::default(),
            photos: Default::default(),
            blender: Default::default(), // CAD-12
            bridges: Default::default(),
            sheets: Default::default(),
            network: Default::default(),
            elektro: Default::default(), // ELT-04
            volumes: Default::default(),
            footing: Default::default(),
            phases: Default::default(),
            references: Default::default(),
            bcf: Default::default(),
            files: Default::default(),
            bau: Default::default(),
            out: Default::default(),
            tech: Default::default(),
            ifc_view: Default::default(),
            ifc_space: false,
            series: Default::default(),
            offset: None,
            campaign: Default::default(),
            st: Default::default(),
            section: Default::default(),
            book: Default::default(),
            saved_book: Default::default(),
            ng: Box::new(crate::studio::Studio::new()),
            threshold: Default::default(),
            saved: doc.clone(),
            doc,
            title: "Haus am Hof".into(),
            back: vec![],
            future: vec![],
            revision: Default::default(),
            journal: Default::default(),
            profiler: Default::default(),
            former: Default::default(),
            reshape: Default::default(),
            cutter: Default::default(),
            grips: Default::default(),
            families: Default::default(),
            furnishing: Default::default(),
            studio: Default::default(),
            start_render: false,
            start_fachansicht: false,
            fachansicht: None,
            tool: Tool::Select,
            sel: Some(18),
            edit,
            anchor: None,
            first: None,
            cursor: Pt::new(0., 0.),
            dist: String::new(),
            masse: Default::default(),
            decke: Default::default(),
            stuetze: Default::default(),
            ausbau: Default::default(),
            fassade: Default::default(), // BIM-15
            glaswand: Default::default(), // BIM-39
            luft: Default::default(),
            trinkwasser: Default::default(), // SAN-01
            abwasser: Default::default(), // SAN-04
            strangschema: Default::default(), // SAN-06
            tragwerkslauf: Default::default(), // STR-10
            tragwerksagent: Default::default(), // STR-17
            tragwerk: Default::default(), // STR-12
            heizlast: Default::default(), // HEI-01
            mitrechnung: Default::default(), // LIVE-01
            agentenlauf: Default::default(), // KI-15
            entscheidungen: Default::default(), // LIVE-04
            barrierefrei: Default::default(), // BAA-01
            anschlussdetail: Default::default(), // DET-03
            oeffnung: Default::default(),
            teilg: Default::default(),
            brandschutz: Default::default(), // BRA-01
            einheiten: Default::default(), // BIM-34
            zonen: Default::default(), // ENE-01, KUE-01
            gebaeudehuelle: Default::default(), // ENE-02, ENE-03
            listen: Default::default(), // PLN-08
            leistungen: Default::default(), // PLN-09
            fortschreibung: Default::default(), // PLN-10
            fachformate: Default::default(), // IFC-13
            text: Default::default(),
            drag: None,
            grid: 0.1,
            snap: true,
            ortho: false,
            linked: true,
            focus_selection: true,
            dictation: None,
            thick: 0.36,
            height: 3.,
            door: 0.9,
            window: 1.5,
            scale: 64.,
            center: Pt::new(6., 4.),
            fit: true,
            area: Rect::NOTHING,
            perspective: false,
            view: ModelView {
                yaw: -0.65,
                pitch: 0.69,
                zoom: 1.,
                pan: [0.; 2],
                target: None,
                single: false,
                renderer: Default::default(),
            },
            prompt: String::new(),
            proposal: None,
            job: None,
            server: None,
            notice: None,
            logo,
            close_confirm: false,
            allow_exit: false,
            loading: None,
            screenshot: Default::default(),
            group: Default::default(),
            remove_floor: false,
            identity_open: false,
            swap: false,
        }
    }
    pub fn note(&mut self, s: impl Into<String>, err: bool) {
        self.notice = Some((s.into(), err, Instant::now()))
    }
    pub fn current(&self) -> &Doc {
        if !self.swap {
            if let Some(v) = &self.proposal {
                return &v.next;
            }
        }
        &self.doc
    }
    pub fn select(&mut self, id: Option<u32>) {
        self.section.panes.clear_stair();
        self.section.panes.clear_plate();
        self.clear_group();
        self.edit = id.and_then(|v| find(self.current(), v)).cloned();
        self.sel = self.edit.as_ref().map(|i| i.id)
    }
    pub fn tool(&mut self, t: Tool) {
        // UX-05: Jeder Werkzeugwechsel beendet zentral Decke, Dach, Treppe,
        // Stütze und Text (BIM-12, BIM-13, BIM-16, CAD-13, CAD-14).
        self.pan_werkzeuge_beenden();
        // BIM-11: ebenso das Werkzeug für Teilgeschoss und Luftraum.
        self.teilg.beenden();
        self.section.panes.cancel_tool();
        self.clear_group();
        self.remove_floor = false;
        self.bau.order = Default::default();
        self.tech.open = false;
        self.tragwerk.open = false; // STR-12
        self.out.open = false;
        self.st.open = false;
        self.section.close();
        self.ng.picked = None;
        self.ng.numeric = None;
        self.ng.open = false;
        self.anchor = None;
        self.first = None;
        self.eingabe_leeren();
        self.drag = None;
        self.tool = t;
        if t != Tool::Select {
            self.select(None)
        }
        if t != Tool::Pan {
            self.perspective = false;
        }
    }
    /// UX-05 · Beendet alle Werkzeuge, die intern das Verschiebewerkzeug
    /// nutzen: Decke, Dach, Treppe, Stütze und Text. `tool` ruft das bei
    /// jedem Wechsel auf. Die Startfunktionen setzen danach nur ihr eigenes
    /// Werkzeug aktiv und müssen die anderen nicht kennen.
    pub(crate) fn pan_werkzeuge_beenden(&mut self) {
        self.decke.beenden();
        let dach = &mut self.rahmen.dach;
        dach.aktiv = false;
        dach.punkte.clear();
        dach.eingabe.clear();
        self.st.zeichnen.beenden();
        self.st.zeichnen.aktiv = false;
        self.stuetze.beenden();
        self.achsen.beenden(); // BIM-33
        self.einheiten.wahl_beenden(); // BIM-34
        self.text.aktiv = false;
        self.ausbau.bereich = None; // BIM-17
        self.ausbau.zeichnen.abbrechen();
    }
    pub fn stop(&mut self) {
        if self.anchor.is_some() || self.drag.is_some() || self.eingabe_aktiv() {
            self.anchor = None;
            self.first = None;
            self.drag = None;
            self.eingabe_leeren()
        } else {
            self.tool(Tool::Select);
            self.select(None)
        }
    }
    #[cfg(test)]
    pub fn record(&self) -> History {
        History {
            doc: self.doc.clone(),
            book: self.book.clone(),
            title: self.title.clone(),
        }
    }
    // Bei einer einzelnen Öffnung ohne Maß-/Typbindung bleiben IDs, Wände,
    // Geschosshöhen, Technikpunkte und alle inaktiven Grundrisse unverändert.
    // Die gesamte aktive Ebene einschließlich aller Nachbaröffnungen prüfen.
    fn local_opening(&self, d: &Doc) -> bool {
        if self.doc.items.len() != d.items.len()
            || !self.book.volumes.furniture.is_empty()
            || !self.book.section_links.is_empty()
            || !self.book.constraints.is_empty()
            || self.book.physics.is_some()
            || self.book.bauphysik.is_some()
            || self.book.rechenstaende.enthaelt("analyse")
            || !self.book.types.is_empty()
            || !self.book.raumtypen.is_empty() // BIM-35
            || !self.book.rooms.is_empty()
        {
            return false;
        }
        let mut diff = self.doc.items.iter().zip(&d.items).filter(|(a, b)| a != b);
        diff.next().is_some_and(|(a, b)| {
            a.id == b.id && a.kind.is_opening() && a.kind == b.kind && a.host == b.host
                && !self.book.walls.get(&a.host).is_some_and(|s|s.lintels.is_some() || s.lintel_mm.is_some())
                && !self.book.network.has_wall_mount(a.host)
        }) && diff.next().is_none()
    }
    fn check_opening(&self, d: &Doc) -> Result<(), String> {
        crate::kern::validate(d)?;
        if let Some(h) = &self.book.house {
            h.check_stairs(d)?
        }
        Ok(())
    }
    fn replace_opening(&mut self, d: Doc) -> Result<(), String> {
        self.check_opening(&d)?;
        // Kein anderes Geschoss hat sich geändert. Die automatische
        // Detaillierung sieht denselben Vorher-/Nachher-Zustand.
        // DET-01: nur das Register ändert sich, das Projektbuch bleibt unkopiert.
        let mut auftraege = self.book.detailauftraege.clone();
        auftraege.nachfuehren(&self.doc, &self.book, &d, &self.book, self.revision.next());
        if self.ng.auto {
            let mut book = self.book.clone();
            book.detailauftraege = auftraege.clone();
            self.track_details(&d, &book);
        } else {
            self.ng.changed(&self.doc, &d);
            self.ng.trim_tickets()
        }
        let mut step = crate::journal::Step::record(
            &self.doc,
            &self.book,
            &d,
            &self.book,
            &self.title,
            &mut self.revision,
        );
        step.detailauftraege(self.book.detailauftraege.clone(), auftraege.clone());
        self.book.detailauftraege = auftraege;
        self.back.push(step);
        if self.back.len() > 100 {
            self.back.remove(0);
        }
        self.doc = d;
        self.after_install();
        Ok(())
    }
    pub fn checked_plan(&self, mut d: Doc) -> Result<Doc, String> {
        if self.local_opening(&d) {
            self.check_opening(&d)?;
            return Ok(d);
        }
        if let Some(h) = &self.book.house {
            h.unique(&mut d);
            h.check(&d)?
        }
        crate::bindungen::check_active(&self.doc, &self.book, &mut d)?;
        Ok(d)
    }
    pub fn commit(&mut self, d: Doc) {
        if let Err(e) = self.commit_drawing(d) {
            self.note(e, true);
        }
    }
    pub(crate) fn commit_drawing(&mut self, d: Doc) -> Result<(), String> {
        if self.local_opening(&d) {
            return self.replace_opening(d);
        }
        let d = self.checked_plan(d)?;
        let mut book = self.book.clone();
        book.sync(&d);
        self.commit_floor_drawing(d, book, self.book.index(), None).map(|_| ())
    }
    pub(crate) fn commit_floor_drawing(
        &mut self, d: Doc, book: crate::detail::Book, floor: usize,
        checked_wall: Option<(u32, bool)>,
    ) -> Result<String, String> {
        let v=self.zeichnung_pruefen(d,book,floor,checked_wall)?;
        Ok(self.zeichnung_uebernehmen(v))
    }
    pub(crate) fn zeichnung_pruefen(
        &self, mut d: Doc, mut book: crate::detail::Book, floor: usize,
        checked_wall: Option<(u32, bool)>,
    ) -> Result<Zeichenstand, String> {
        // Der Agent hat den Flächenvergleich für genau diesen Geschossstand erstellt.
        let expected = checked_wall.map(|(id, _)| (id, book.plan(&d, id).clone()));
        crate::bindungen::follow(&self.doc, &self.book, &mut d, &mut book)?;
        // BIM-11: Lufträume und Halbebenen auf einer Raumkontur folgen den Wänden.
        if floor == self.book.index() {
            crate::teilgeschoss::folgen::nachfuehren(&self.doc, &d, &mut book, floor);
        }
        if expected.is_some_and(|(id, plan)| book.plan(&d, id) != &plan) {
            return Err("Maßbindungen ändern den geplanten Versatz. Keine Änderung.".into());
        }
        // Beide Fachprüfungen lesen denselben Entwurf vor der gemeinsamen Übernahme.
        let (old, base) = (&self.doc, &self.book);
        let joints = || crate::platte::boden::versatz::report(old, base, &d, &book, floor, checked_wall);
        let arrange = || crate::moebel::follow(old, base, &d, &book, floor);
        let (mut change, layers) = if checked_wall.is_some() && !book.volumes.furniture.is_empty() {
            std::thread::scope(|scope| -> Result<_, String> {
                let job = std::thread::Builder::new().name("Wand- und Bodenanschluss".into())
                    .spawn_scoped(scope, joints);
                let furniture = arrange();
                let report = match job {
                    Ok(task) => task.join().map_err(|_| "Anschlussprüfung abgebrochen.")?,
                    Err(_) => joints(),
                }?;
                Ok((furniture, report))
            })?
        } else {
            (arrange(), joints()?)
        };
        if self.furnishing.freeze {
            change.hold();
        }
        if checked_wall.is_some() && !change.blocked.is_empty() {
            return Err(format!("Stellplatz prüfen · Keine Änderung. {}", change.obstacles()));
        }
        let mut summary = if checked_wall.is_some() { change.describe() } else { String::new() };
        summary.push_str(&layers);
        let manual = checked_wall.is_none() && !layers.is_empty();
        change.apply(&mut book, false)?;
        summary.push_str(&change.follow_fridges(&d,&mut book,floor)?);
        // Erst nach dem Nachführen der Leitungen ist der gemeinsame Endstand prüfbar.
        let ready=self.prepare_followed(&d,book)?;
        let issues=ready.network.new_module_problems(&ready,&self.book,floor);
        if checked_wall.is_some() && !issues.is_empty(){
            return Err(format!("Anschlüsse prüfen · Keine Änderung. {}",issues.join(" · ")));
        }
        Ok(Zeichenstand{doc:d,book:ready,summary,change,issues,layers,manual,floor})
    }
    pub(crate) fn zeichnung_uebernehmen(&mut self,v:Zeichenstand)->String{
        let Zeichenstand{doc:d,book:ready,summary,change,issues,mut layers,manual,floor}=v;
        let wiring = manual.then(|| self.book.network.clone());
        let empty = change.is_empty();
        self.install_ready(d,ready,true);
        self.follow_threshold(floor);
        self.show_reflow(change);
        if manual {
            if let Some(old) = wiring {
                layers.push_str(&self.book.network.moved_runs(&old, &self.book));
            }
            if empty {
                self.note(layers.trim_start_matches(" · "), false);
            } else if let Some((message, _, _)) = &mut self.notice {
                message.push_str(&layers);
            }
        }
        if !issues.is_empty(){
            self.note(format!("Anschlüsse prüfen · {}",issues.join(" · ")),true);
        }
        summary
    }
    /// Nur die Titelzeile der großen 3D-Ansicht ist zwischengespeichert.
    /// Speichern, Schließen und Wiederherstellung prüfen immer das ganze Modell.
    pub(crate) fn dirty_label(&self) -> bool {
        if !self.perspective || self.doc.items.len() < 1024 {
            self.status_dirty.set(None);
            return self.dirty();
        }
        if let Some(flag) = self.status_dirty.get() {
            return flag;
        }
        let changed = self.dirty();
        self.status_dirty.set(Some(changed));
        changed
    }
    pub fn dirty(&self) -> bool {
        self.files.restored
            || !self
                .book
                .equivalent(&self.doc, &self.saved_book, &self.saved)
    }
    #[cfg(test)]
    pub fn commit_all(&mut self, d: Doc, book: crate::detail::Book, observe: bool) {
        if let Err(e) = self.try_commit_all(d, book, observe) {
            self.note(e, true);
        }
    }
    pub fn try_commit_all(
        &mut self,
        mut d: Doc,
        mut book: crate::detail::Book,
        observe: bool,
    ) -> Result<(), String> {
        crate::bindungen::follow(&self.doc, &self.book, &mut d, &mut book)?;
        self.commit_followed(d, book, observe)
    }
    // Nur für zuvor mit bindungen::follow geprüfte Änderungen.
    pub(crate) fn commit_followed(
        &mut self,
        d: Doc,
        book: crate::detail::Book,
        observe: bool,
    ) -> Result<(), String> {
        let ready=self.prepare_followed(&d,book)?;
        self.install_ready(d,ready,observe);
        Ok(())
    }
    pub(crate) fn prepare_followed(&self,d:&Doc,mut book:crate::detail::Book)->Result<crate::detail::Book,String>{
        crate::identitaet::reconcile(&self.doc,&self.book,d,&mut book);
        crate::raumtypen::kopie::festlegen(d,&mut book); // BIM-35
        Self::checked_identified(&self.doc,&self.book,d,book)
    }
    // Der Bauteilbezug eines Scanvorschlags ist bereits an genau diese Kennungen gebunden.
    pub(crate) fn checked_identified(
        initial: &Doc,
        before: &crate::detail::Book,
        d: &Doc,
        mut book: crate::detail::Book,
    ) -> Result<crate::detail::Book, String> {
        crate::hausgruppe::aussenbereich_pruefen(before, &book)?; // BIM-47
        crate::platte::boden::check(d, &book)?;
        crate::schichten::kopf::check(initial, before, d, &book, None)?;
        book.references.bind_ids(&book.identity);
        crate::baukoerper::gruendung::Set::bind(d, &mut book)?;
        crate::baukoerper::dach::innenwand::aufraeumen(d, &mut book); // BIM-13
        book.volumes.validate_levels(&book)?;
        if let Some(f) = &book.volumes.fit { f.check_doc(d,&book)?; }
        book.types.validate_families(d, &book)?;
        if book.solids != before.solids || book.sketches != before.sketches {
            book.solids.validate(&book)?;
        }
        if !book.cuts.is_empty()
            && (book.cuts != before.cuts
                || book.solids != before.solids
                || book.sketches != before.sketches
                || book.cuts.elevations_changed(before, &book))
        {
            book.cuts.validate(&book)?;
        }
        if book.sketches != before.sketches {
            book.sketches.validate(&book)?
        } else {
            book.sketches.levels(&book)?
        }
        book.structure.validate()?;
        book.survey.validate()?;
        if book.inspections != before.inspections {
            book.inspections.validate()?;
        }
        if book.results != before.results {
            book.results.validate()?;
        }
        if book.sources != before.sources {
            book.sources.validate()?;
        }
        if book.bridges != before.bridges {
            book.bridges.validate()?;
        }
        if book.coordinates != before.coordinates {
            if let Some(g) = &book.coordinates {
                g.validate()?
            }
        }
        if book.blender != before.blender {
            book.blender.pruefe()?; // CAD-12
        }
        if book.cameras != before.cameras {
            book.cameras.validate()?;
        }
        if book.media != before.media {
            book.media.validate()?;
        }
        book.survey.validate_media(&book.media)?;
        if book.images != before.images || book.survey != before.survey {
            book.images.check_measures(&book.survey)?;
        }
        if book.images != before.images || book.media != before.media {
            book.images.validate(&book.media)?;
        }
        if book.stock != before.stock || book.media != before.media {
            book.stock.validate(&book.media)?;
        }
        if book.scans != before.scans || book.media != before.media {
            book.scans.validate(&book.media)?;
        }
        let mut network = std::mem::take(&mut book.network);
        network.update(d, &book)?;
        book.network = network;
        crate::raumdaten::reconcile(initial, before, d, &mut book);
        crate::vorbau::nachfuehren(initial, before, d, &mut book); // BIM-38
        crate::zonen::nachfuehren(before, &mut book); // ENE-01, KUE-01
        Ok(book)
    }
    pub(crate) fn commit_identified(
        &mut self,
        d: Doc,
        book: crate::detail::Book,
        observe: bool,
    ) -> Result<(), String> {
        let ready = Self::checked_identified(&self.doc, &self.book, &d, book)?;
        self.install_ready(d, ready, observe);
        Ok(())
    }
    pub(crate) fn install_ready(&mut self, d: Doc, book: crate::detail::Book, observe: bool) {
        self.install(d, book, observe);
    }
    pub(crate) fn commit_stack(&mut self, change: crate::stapel::Change) -> Result<String, String> {
        let (d, b, title) = change.ready(self)?;
        self.install(d, b, false);
        Ok(title)
    }
    fn install(&mut self, d: Doc, book: crate::detail::Book, observe: bool) {
        self.install_state(d, book, observe, true)
    }
    fn install_state(
        &mut self,
        d: Doc,
        mut book: crate::detail::Book,
        observe: bool,
        record: bool,
    ) {
        crate::querschnitt::follow_links(&d, &mut book);
        crate::tragangaben::abgleichen(&mut book); // STR-01
        crate::stabmodell::abgleichen(&mut book); // STR-02
        book.tech.sync(&d, book.house.as_ref());
        book.types.sync(&d, book.house.as_ref());
        book.types.sync_assemblies(&book.walls);
        crate::ifc_fach::nachfuehren(&d, &mut book); // IFC-10
        if record {
            crate::raumtypen::abgleich::nachfuehren(&self.book, &d, &mut book); // BIM-35
            crate::analyse::nachfuehren(&d, &mut book); // RECH-01
        }
        if self.doc == d && self.book == book {
            return;
        }
        if record {
            crate::achsen::abgleichen(&self.doc, &self.book, &d, &mut book); // BIM-33
            // DET-01: betroffene Anschlüsse vormerken, bevor der Schritt entsteht
            // und bevor die Hintergrundbearbeitung daraus ihre Arbeit plant.
            let mut auftraege = std::mem::take(&mut book.detailauftraege);
            auftraege.nachfuehren(&self.doc, &self.book, &d, &book, self.revision.next());
            book.detailauftraege = auftraege;
        }
        if observe {
            self.track_details(&d, &book)
        }
        if record {
            let step = crate::journal::Step::record(
                &self.doc,
                &self.book,
                &d,
                &book,
                &self.title,
                &mut self.revision,
            );
            self.back.push(step);
            if self.back.len() > 100 {
                self.back.remove(0);
            }
        }
        self.doc = d;
        self.book = book;
        self.after_install();
    }
    fn after_install(&mut self) {
        self.analyse_abgleichen();
        self.future.clear();
        self.status_dirty.set(None);
        self.impact.hint = None;
        self.ng.room_cache = None;
        self.bau.inputs = None;
        self.view
            .renderer
            .changed(self.back.last().and_then(|s| s.scene_delta(true)));
        self.ng
            .queue
            .retain(|&id| find(self.book.plan(&self.doc, id), id).is_some());
        self.ng.briefs.retain(|id, _| self.ng.queue.contains(id));
        self.select(self.sel);
    }
    pub fn execute(&mut self, ops: &[Op]) -> bool {
        if self.proposal.is_some() {
            return false;
        }
        match crate::anschluss::apply(&self.doc, ops, self.linked)
            .and_then(|d| self.commit_drawing(d))
        {
            Ok(()) => true,
            Err(e) => {
                self.note(e, true);
                false
            }
        }
    }
    pub fn history(&mut self, redo: bool) {
        // STR-12: Im Tragwerk gilt der Schritt dem, was dort zu sehen ist.
        if self.tragwerk.open {
            self.tragwerk.schritt(redo);
            return;
        }
        self.projektschritt(redo)
    }
    /// STR-13: Schritt im Verlauf des Projekts, auch wenn das Tragwerk offen ist.
    pub(crate) fn projektschritt(&mut self, redo: bool) {
        self.threshold.cancel();
        if self.proposal.is_some() {
            return;
        }
        {
            // Derselbe Bezug bleibt beim Vergleich von Vorher und Nachher markiert.
            let vergleich=self.sel.filter(|_|self.rahmen.cae.vergleich_aktiv() || self.rahmen.cae.rollen)
                .map(|id|(id,self.book.identity.key(&format!("item/{id}"))));
            match self.apply_step(redo) {
                Ok(false) => return,
                Err(e) => {
                    self.note(e, true);
                    return;
                }
                Ok(true) => {}
            }
            self.analyse_abgleichen();
            if self.talking() { self.end_talk(); self.live = Default::default(); self.live.open=true; }
            let show = self.ng.open;
            let output = self.out.open;
            let tech = self.tech.open;
            let stair = self.st.open;
            let step = self.st.edit.as_ref().map(|e| e.base.kennung());
            let preserve =
                self.st.edit.as_ref().is_some_and(|e| e.changed()) || self.st.job.is_some();
            let orbit = self.perspective;
            let cutting = self.section.open;
            self.status_dirty.set(None);
            self.ng.room_cache = None;
            self.impact.hint = None;
            self.height = self.current_height();
            let recorded = if redo {
                self.back.last()
            } else {
                self.future.last()
            };
            let delta = recorded.and_then(|s| s.scene_delta(redo));
            let maintain = self
                .sel
                .filter(|id| self.perspective && delta.as_ref().is_some_and(|q| q.after.id == *id))
                .or_else(||vergleich.and_then(|(id,key)|{
                    (find(&self.doc,id).is_some() && self.book.identity.key(&format!("item/{id}"))==key).then_some(id)
                }));
            self.view.renderer.changed(delta);
            self.bau.inputs = None;
            let achsen = self.achsen_aktiv();
            let raumwahl = self.einheiten.wahl;
            self.tool(Tool::Select);
            if achsen {
                self.achsen_fortsetzen(); // BIM-33
            }
            self.einheiten.wahl = raumwahl; // BIM-34: nach einem Fehlklick weiterwählen
            self.perspective = orbit;
            self.out.open = output;
            self.tech.open = tech;
            self.out.local = None;
            self.select(maintain);
            self.ng.clear_queue();
            if !preserve {
                self.st.edit = None
            }
            if stair {
                if let Some(k) = step.filter(|k| {
                    self.book
                        .house
                        .as_ref()
                        .is_some_and(|h| k.lower + 1 < h.levels.len())
                }) {
                    self.open_stair(k);
                }
            }
            if cutting {
                self.open_section();
            }
            if show && crate::detail::Basis::read(&self.doc, self.ng.id).is_some() {
                self.ng.open = true;
                self.select(Some(self.ng.id));
                self.ng.tab = 0;
            }
        }
    }
    pub fn replace(&mut self, d: Doc, title: &str) {
        let mut book = crate::detail::Book::default();
        book.meta = crate::ausgabe::Meta::project(title);
        self.load_project(d, book, title)
    }
    pub fn load_project(&mut self, d: Doc, book: crate::detail::Book, title: &str) {
        if self.proposal.is_some() {
            return;
        }
        self.live = Default::default();
        self.view.single = false;
        self.view.target = None;
        self.view.zoom = 1.;
        self.view.pan = [0.; 2];
        self.view.renderer.invalidate();
        self.view.renderer.reset_section();
        self.files.reset_project();
        self.entry = Default::default();
        self.hausgruppe = Default::default(); // BIM-40
        self.bereiche_zuruecksetzen();
        self.projekt_einsetzen(d, book, title)
    }
    /// Schließt alle Fachbereiche und verwirft ihre Zwischenstände.
    /// BIM-40: Auch beim Wechsel zu einem anderen Haus des Projekts.
    pub(crate) fn bereiche_zuruecksetzen(&mut self) {
        self.join = Default::default();
        self.barrierefrei = Default::default(); // BAA-01
        self.brandschutz = Default::default(); // BRA-03
        self.einheiten = Default::default(); // BIM-34
        self.zonen = Default::default(); // ENE-01, KUE-01
        self.gebaeudehuelle = Default::default(); // ENE-02, ENE-03
        self.listen = Default::default(); // PLN-08
        self.leistungen = Default::default(); // PLN-09
        self.fortschreibung = Default::default(); // PLN-10
        self.uebergabe = Default::default(); // PLN-12, KOD-07
        self.fachformate = Default::default(); // IFC-13
        self.anschlussdetail = Default::default(); // DET-03
        self.rahmen.agent.fach_zuruecksetzen(); // KI-10
        self.rooms = Default::default();
        self.types = Default::default();
        self.fassade = Default::default(); // BIM-15
        self.glaswand = Default::default(); // BIM-39
        self.constraints = Default::default();
        self.field = Default::default();
        self.help_open = false;
        self.voice = Default::default();
        self.part_dialog=None;
        self.analysis = Default::default();
        self.office = Default::default();
        self.regeln = Default::default(); // EUR-03
        self.entwaesserung = Default::default(); // REG-01
        self.dachrand = Default::default(); // BIM-13
        self.gruendach = Default::default(); // BIM-23
        self.flachdach = Default::default(); // BIM-25
        self.solar = Default::default(); // BIM-22
        self.dacheinbau = Default::default(); // BIM-24
        self.vorbau = Default::default(); // BIM-38
        self.dachsicherheit = Default::default(); // BIM-26
        self.tragwerksumbau = Default::default(); // STR-09
        self.stabmodell = Default::default(); // STR-02, STR-05
        self.erschliessung = Default::default(); // BIM-16
        self.achsen = Default::default(); // BIM-33
        self.raumtypen = Default::default(); // BIM-35
        self.halle = Default::default(); // BIM-42
        self.balkone = Default::default(); // BIM-32
        self.aussenleitungen = Default::default(); // LAND-10
        self.staende = Default::default(); // KOD-04
        self.kollision = Default::default(); // KOD-05
        self.offenliste.zuruecksetzen(); // KI-16
        self.papierplan = Default::default(); // ENT-04
        self.textentwurf = Default::default(); // KI-08
        self.keller = Default::default(); // BIM-37
        self.schornstein = Default::default(); // BIM-37
        self.fussbodenheizung = Default::default(); // HEI-03
        self.wandformen = Default::default(); // BIM-46
        self.costs = Default::default();
        self.richtpreise.zuruecksetzen(); // KOS-01
        self.site = Default::default();
        self.grading = Default::default();
        self.land_tools = None;
        self.survey_frame = Default::default();
        self.structure = Default::default();
        self.survey = Default::default();
        self.sources = Default::default();
        self.impact = Default::default();
        self.bestandsluecken = Default::default(); // KI-09
        self.agentenlauf.zuruecksetzen(); // KI-15
        self.inspections = Default::default();
        self.recordings = Default::default();
        self.camera = Default::default();
        self.scans = Default::default();
        self.photos = Default::default();
        self.bridges = Default::default();
        self.sheets = Default::default();
        self.network = Default::default();
        self.elektro = Default::default(); // ELT-04
        self.volumes = Default::default();
        self.footing = Default::default();
        self.phases = Default::default();
        self.references = Default::default();
        self.bcf = Default::default();
        self.luft = Default::default(); // LUE-03
        self.trinkwasser = Default::default(); // SAN-01
        self.abwasser = Default::default(); // SAN-04
        self.strangschema = Default::default(); // SAN-06
        self.tragwerkslauf = Default::default(); // STR-10
        self.tragwerksagent = Default::default(); // STR-17
        self.tragwerk = Default::default(); // STR-12
        self.heizlast = Default::default(); // HEI-01
        self.mitrechnung.zuruecksetzen(); // LIVE-01
        self.entscheidungen.zuruecksetzen(); // LIVE-04
        self.dictation = None;
        self.konto.cancel_drawing();
        if self.job.take().is_some() {
            self.loading = None;
            self.server = None;
        }
        if self.ng.busy.is_some() {
            self.server = None;
            self.loading = None
        }
        self.cancel_stair();
        self.cancel_output();
        self.tech = Default::default();
        self.series = Default::default();
        self.campaign = Default::default();
        self.offset = None;
        self.ifc_view = Default::default();
        self.ifc_space = false;
        self.out = Default::default();
        self.st = Default::default();
        *self.ng = crate::studio::Studio::new();
        self.bau = Default::default();
        self.section = Default::default();
        self.identity_open = false;
    }
    fn projekt_einsetzen(&mut self, d: Doc, book: crate::detail::Book, title: &str) {
        self.rahmen.cae = Default::default();
        self.workspace.anordnung_laden|=self.workspace.zuletzt.is_some();
        self.install_state(d, book, false, false);
        self.revision = Default::default();
        self.journal = Default::default();
        self.profiler = Default::default();
        self.former = Default::default();
        self.reshape = Default::default();
        self.cutter = Default::default();
        self.blender = Default::default(); // CAD-12
        self.grips = Default::default();
        self.families = Default::default();
        self.furnishing = Default::default();
        self.studio = Default::default();
        self.concept = Default::default();
        self.back.clear();
        self.future.clear();
        self.height = self.current_height();
        self.saved = self.doc.clone();
        *self.saved_book = self.book.clone();
        self.status_dirty.set(None);
        self.title = title.into();
        self.fit = true;
        self.tool(Tool::Select);
        self.select(None);
        self.notice = None;
        self.prompt.clear()
    }
    pub fn dictate(&mut self, ctx: &Context) {
        if self.live.listening() { return; }
        if self.dictation.is_some() || self.job.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.dictation = Some(rx);
        let c = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(crate::sprache::aufnehmen());
            c.request_repaint();
        });
    }
    pub fn start_ai(&mut self, ctx: &Context) {
        self.start_ai_mit_fachwahl(ctx,false)
    }
    pub(crate) fn start_ai_mit_fachwahl(&mut self, ctx:&Context, im_gespraech:bool) {
        if self.group.previewing() || self.group.marking() {
            self.note(
                "Bitte zuerst die aktuelle Auswahl oder Vorschau abschließen.",
                false,
            );
            return;
        }
        if self.ng.busy.is_some() || self.st.job.is_some() || self.out.job.is_some() {
            self.note(
                "Die Detail-KI rechnet noch. Von Hand kannst du weiterzeichnen.",
                false,
            );
            return;
        }
        if self.job.is_some() || self.proposal.is_some() {
            return;
        }
        let text = self.prompt.trim().to_owned();
        if text.is_empty() {
            self.note("Beschreibe, was am Plan geändert werden soll.", true);
            return;
        }
        let (tx, rx) = mpsc::channel();
        let source = self.sel;
        let focus = self.focus_selection;
        let scope = self.selected_scope();
        if let Some(item) = self.sel.and_then(|id| crate::app::find(&self.doc, id)) {
            if let Some(answer)=self.selected_material_report(&text,item){
                match answer { Ok(msg)=>self.note(msg,false), Err(e)=>self.note(e,true) }
                return;
            }
        }
        if let Some(report) = self.material_report(&text) {
            self.note(report, false);
            return;
        }
        if self.stack_prompt(&text) { return; }
        if crate::atelier::recognizes(&text) {
            self.open_studio(&text);
            return;
        }
        if let Some(request) = crate::moebel::optimise_command(&text) {
            self.optimise_furniture(ctx, request);
            return;
        }
        if self.furniture_command(&text) {
            return;
        }
        if crate::typen::familie::recognizes(&text) && !self.group_active() {
            self.open_families(&text);
            return;
        }
        if crate::baukoerper::gruendung::recognizes(&text) && !self.group_active() {
            self.open_footing(&text);
            return;
        }
        if crate::greifen::recognizes(&text)
            && self
                .sel
                .and_then(|id| find(&self.doc, id))
                .is_some_and(|v| v.kind.is_opening())
            && !self.group_active()
        {
            self.open_grips(&text);
            return;
        }
        if crate::profilbau::schnitt::recognizes(&text) {
            self.open_cut(&text);
            return;
        }
        if crate::umformen::recognizes(&text) && (self.group_active() || self.sel.is_some()) {
            self.open_reshape(&text);
            return;
        }
        if scope.is_none() && crate::gelaende::erdarbeit::auftrag::recognizes(&text) {
            self.open_earthwork(&text);
            return;
        }
        if scope.is_none() && crate::profilbau::recognizes(&text) {
            self.open_former(&text);
            return;
        }
        if scope.is_none() && crate::profil::recognizes(&text) {
            self.open_profiles(&text);
            return;
        }
        if scope.is_none() && crate::journal::multi_move(&text) {
            self.open_moves(&text);
            return;
        }
        if scope.is_none() && self.try_direct(&text) {
            return;
        }
        if im_gespraech && self.agent_fachwahl(ctx,&text) { return; }
        let context = if scope.is_none() {
            match crate::ausschnitt::Snapshot::capture(self, source, focus, &text) {
                Ok(s) => Some(s),
                Err(e) => {
                    self.note(e, true);
                    return;
                }
            }
        } else {
            None
        };
        if self.konto.manual(){self.note("KI ist ausgeschaltet. Unter KI und Konto einrichten.",true);return;}
        if (self.konto.configured() && !self.konto.builtin()) || self.konto.remote {
            if let Err(e) = self.stage_cloud(context, scope, text) {
                self.note(e, true);
            }
            return;
        }
        if !crate::lokal::available() {
            self.note(
                "Lokale KI fehlt. Bitte die Modellpfade in Liesmich.md prüfen.",
                true,
            );
            return;
        }
        let doc = self.doc.clone();
        self.job = Some(Job {
            context,
            linked: self.linked,
            rx,
            request: text.clone(),
            since: Instant::now(),
            base: doc.clone(),
            source,
        });
        self.anchor = None;
        self.eingabe_leeren();
        self.notice = None;
        self.tool = Tool::Select;
        let ctx = ctx.clone();
        let server = self.server.clone();
        let (ready, out) = mpsc::sync_channel(1);
        std::thread::spawn(move || {
            let result = (|| {
                let backend = if let Some(b) = server {
                    b
                } else {
                    let b = Arc::new(Backend::launch()?);
                    ready.send(b.clone()).map_err(|_| "Auftrag abgebrochen.")?;
                    b
                };
                let (port, model) = backend.connection();
                drop(backend);
                if let Some(scope) = scope {
                    return scope.ask(port, model, &text).map(ResponsePlan::Selection);
                }
                if let Some(id) = source.filter(|_| focus) {
                    let small = crate::ausschnitt::scope(&doc, id);
                    let ops = crate::agent::ask(port, &model, &text, &small, Some(id))?;
                    crate::ausschnitt::expand(&doc, &small, &ops)
                } else {
                    crate::agent::ask(port, &model, &text, &doc, source)
                }
                .map(ResponsePlan::Drawing)
            })();
            let _ = tx.send(result);
            ctx.request_repaint();
        });
        self.loading = Some(out)
    }
    pub fn poll(&mut self, ctx: &Context) {
        if let Some(rx) = &self.dictation {
            ctx.request_repaint_after(std::time::Duration::from_millis(250));
            let result = match rx.try_recv() {
                Ok(x) => Some(x),
                Err(mpsc::TryRecvError::Disconnected) => Some(Err("Diktat unterbrochen.".into())),
                _ => None,
            };
            if let Some(result) = result {
                self.dictation = None;
                if self.grading.voice {
                    self.grading.transcript(result);
                    return;
                }
                if self.studio.voice {
                    self.studio.transcript(result);
                    return;
                }
                if self.families.voice {
                    self.families.transcript(result);
                    return;
                }
                if self.footing.voice {
                    self.footing.transcript(result);
                    return;
                }
                if self.grips.voice {
                    self.grips.transcript(result);
                    return;
                }
                if self.cutter.voice {
                    self.cutter.transcript(result);
                    return;
                }
                if self.reshape.voice {
                    self.reshape.transcript(result);
                    return;
                }
                if self.former.voice {
                    self.former.transcript(result);
                    return;
                }
                if self.profiler.voice {
                    self.profiler.transcript(result);
                    return;
                }
                if self.journal.dictating() {
                    self.journal.transcript(result);
                    return;
                }
                match result {
                    Ok(s) => {
                        let dest = if self.out.voice {
                            self.out.voice = false;
                            &mut self.out.text
                        } else if self.st.voice {
                            self.st.voice = false;
                            &mut self.st.prompt
                        } else if self.section.voice {
                            self.section.voice = false;
                            &mut self.section.request
                        } else if self.ng.voice {
                            &mut self.ng.command
                        } else {
                            &mut self.prompt
                        };
                        if !dest.is_empty() {
                            dest.push(' ')
                        }
                        dest.push_str(&s);
                        self.note("Diktat eingefügt. Prüfe den Text vor dem Absenden.", false)
                    }
                    Err(e) => {
                        self.section.voice = false;
                        self.st.voice = false;
                        self.out.voice = false;
                        self.note(e, true)
                    }
                }
            }
        }
        if let Some(out) = &self.loading {
            if let Ok(server) = out.try_recv() {
                self.server = Some(server);
                self.loading = None;
            }
        }
        if let Some(j) = &self.job {
            ctx.request_repaint_after(std::time::Duration::from_millis(150));
            let result = match j.rx.try_recv() {
                Ok(r) => r,
                Err(mpsc::TryRecvError::Empty) => return,
                Err(_) => Err("Auftrag wurde unterbrochen.".into()),
            };
            let j = self.job.take().unwrap();
            self.konto.cancel_drawing();
            let parallel = j.base != self.doc;
            if j.context.as_ref().is_some_and(|s| !s.current(self))
                || (parallel
                    && !j
                        .context
                        .as_ref()
                        .is_some_and(|s| s.allows_parallel(&result)))
            {
                self.note("Zeichnung inzwischen geändert. Bitte den Auftrag auf dem neuen Stand wiederholen.",true);
                return;
            }
            let ops = match result {
                Ok(ResponsePlan::Selection(p)) => {
                    if let Err(e) = self.review_group(p, j.request) {
                        self.note(e, true);
                    }
                    return;
                }
                Ok(ResponsePlan::Drawing(ops)) => ops,
                Err(e) => {
                    self.note(e, true);
                    return;
                }
            };
            match (|| -> Result<_, String> {
                let next =
                    self.checked_plan(crate::anschluss::apply(&self.doc, &ops, j.linked)?)?;
                Ok((ops, next))
            })() {
                Ok((ops, next)) if next != self.doc => {
                    if parallel && !crate::ausschnitt::only_target(&self.doc, &next, j.source) {
                        self.note("Der Vorschlag würde weitere Objekte im geänderten Plan betreffen. Bitte erneut prüfen.",true);
                        return;
                    }
                    let current: std::collections::HashMap<_, _> =
                        self.doc.items.iter().map(|i| (i.id, i)).collect();
                    let id = next
                        .items
                        .iter()
                        .find(|i| current.get(&i.id).copied() != Some(*i))
                        .map(|i| i.id);
                    self.proposal = Some(Proposal {
                        scope_info: j.context.map(|s| s.summary(parallel)),
                        request: j.request,
                        next,
                        altered: false,
                        original: serde_json::to_string_pretty(&ops).unwrap(),
                        source: j.source,
                    });
                    self.swap = false;
                    self.tool(Tool::Select);
                    self.select(id);
                    // Bei Einzelkorrekturen die Detailansicht erhalten. War das
                    // Ziel während der Berechnung aus dem Bild gepannt, dorthin zurück.
                    if let Some(i) = self
                        .edit
                        .as_ref()
                        .filter(|i| j.source == Some(i.id) && i.kind.is_opening())
                    {
                        let at = (i.a + i.b) * 0.5;
                        let rel = at - self.center;
                        if rel.x.abs() as f32 * self.scale > self.area.width() * 0.43
                            || rel.y.abs() as f32 * self.scale > self.area.height() * 0.43
                        {
                            self.center = at;
                        }
                    } else {
                        self.fit = true
                    }
                }
                Ok(_) => self.note("Der Vorschlag enthält keine Änderung.", false),
                Err(e) => self.note(e, true),
            }
        }
    }
    pub fn resolve(&mut self, yes: bool) {
        if let Some(pr) = self.proposal.take() {
            self.swap = false;
            if yes {
                if let Err(e) = self.commit_drawing(pr.next.clone()) {
                    self.proposal = Some(pr);
                    self.note(e, true);
                    return;
                }
                // UX-06: Der eine Rücknahmeschritt trägt die Herkunft „Agent“.
                if let Some(schritt) = self.back.last_mut() {
                    schritt.agent = Some(pr.request.clone());
                }
                let stand = self.back.last().map(|s| s.revisions);
                self.rahmen.agent.entschieden(true, stand);
                self.prompt.clear();
                self.note("Änderung übernommen. Strg+Z macht sie rückgängig.", false)
            } else {
                self.rahmen.agent.entschieden(false, None);
                self.select(pr.source);
                self.note("Vorschlag verworfen. Der Plan bleibt unverändert.", false)
            }
        }
    }
}
