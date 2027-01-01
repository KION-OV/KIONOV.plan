use crate::{
    app::*,
    kern::{self, *},
    kontext::Ziel,
    masszahl::Mass,
    planbild,
    text::{
        bildschirm,
        schild::{Ansicht, Hand},
    },
};
use eframe::egui::*;

pub(crate) mod teilung;
fn vec(p: Pt) -> Vec2 {
    vec2(p.x as f32, p.y as f32)
}
fn point(v: Vec2) -> Pt {
    Pt::new(v.x as f64, v.y as f64)
}
fn axis(a: Pt, b: Pt) -> Pt {
    if (b.x - a.x).abs() > (b.y - a.y).abs() {
        Pt::new(b.x, a.y)
    } else {
        Pt::new(a.x, b.y)
    }
}
pub(crate) fn measure(s: &str, from: Option<Pt>, mouse: Pt) -> Result<Pt, String> {
    let s = s.trim();
    let n = crate::einstieg::length;
    if let Some((x, y)) = s.split_once(';') {
        let d = Pt::new(n(x.strip_prefix('=').unwrap_or(x))?, n(y)?);
        return Ok(if s.starts_with('=') {
            d
        } else {
            from.unwrap_or_default() + d
        });
    }
    let a = from.ok_or("Ersten Punkt anklicken oder X;Y eingeben.")?;
    let (l, angle) = if let Some((l, w)) = s.split_once('<') {
        let w = w.trim();
        let angle = w
            .strip_suffix('°')
            .unwrap_or(w)
            .trim()
            .replace(',', ".")
            .parse::<f64>()
            .ok()
            .filter(|v| v.is_finite() && v.abs() < 200001.)
            .ok_or("Bitte einen Winkel in Grad eingeben.")?;
        (n(l)?, angle.to_radians())
    } else {
        (n(s)?, (mouse.y - a.y).atan2(mouse.x - a.x))
    };
    Ok(a + Pt::new(l * angle.cos(), l * angle.sin()))
}
fn bounds(doc: &Doc, plate: &[Pt]) -> (Pt, f32, f32) {
    if doc.items.is_empty() && plate.is_empty() {
        return (Pt::new(5., 3.5), 12., 8.);
    }
    let (mut x, mut y, mut u, mut v) = (1e7f64, 1e7f64, -1e7f64, -1e7f64);
    for p in plate {
        x = x.min(p.x);
        u = u.max(p.x);
        y = y.min(p.y);
        v = v.max(p.y);
    }
    for i in &doc.items {
        let radius = if i.kind == Kind::Circle {
            i.a.dist(i.b)
        } else {
            0.
        };
        for p in [i.a, if radius > 0. { i.a } else { i.b }] {
            x = x.min(p.x - radius);
            u = u.max(p.x + radius);
            y = y.min(p.y - radius);
            v = v.max(p.y + radius)
        }
    }
    (
        Pt::new((x + u) / 2., (y + v) / 2.),
        ((u - x) as f32).max(3.),
        ((v - y) as f32).max(2.),
    )
}
fn visible_stairs(
    book: &crate::detail::Book,
) -> impl Iterator<Item = (&crate::treppe::Stair, bool)> {
    book.house.iter().flat_map(|h| {
        h.stairs.iter().filter_map(move |s| {
            let top = s.lower.checked_add(1)?;
            (top < h.levels.len() && (h.active == s.lower || h.active == top))
                .then_some((s, h.active == top))
        })
    })
}
fn stair_hit(book: &crate::detail::Book, pos: Pt) -> Option<crate::treppe::Kennung> {
    visible_stairs(book).find_map(|(s, upper)| {
        let (lo, hi) = if upper { s.hole() } else { s.bounds() };
        (pos.x >= lo.x && pos.x <= hi.x && pos.y >= lo.y && pos.y <= hi.y).then_some(s.kennung())
    })
}
fn paper(p: &Painter, r: Rect, o: Pos2, s: f32, grid: f64) {
    p.rect_filled(r, 0, PAPER);
    if grid <= 0. {
        return;
    }
    let mut step = s * grid as f32;
    while step < 10. {
        step *= 2.;
        if step < 10. {
            step *= 2.5
        }
    }
    let start = |q: f32, l: f32| ((l - q) / step).ceil() as i64;
    for i in start(o.x, r.left())..=start(o.x, r.right()) {
        let x = o.x + step * i as f32;
        for j in start(o.y, r.top())..=start(o.y, r.bottom()) {
            let y = o.y + step * j as f32;
            if r.contains(pos2(x, y)) {
                let strong = i % 5 == 0 && j % 5 == 0;
                p.rect_filled(
                    Rect::from_center_size(pos2(x, y), Vec2::splat(if strong { 1.8 } else { 1. })),
                    0,
                    if strong {
                        Color32::from_rgb(179, 198, 211)
                    } else {
                        Color32::from_rgb(213, 222, 230)
                    },
                );
            }
        }
    }
    if r.contains(o) {
        for t in [Vec2::X, Vec2::Y] {
            p.line_segment([o - 7. * t, o + 7. * t], Stroke::new(1.3_f32, TEAL));
        }
    }
}
pub(crate) fn tag(p: &Painter, r: Rect, at: Pos2, t: &str, bg: Color32) {
    let g = p.layout_no_wrap(t.into(), sem(12.), WHITE);
    let z = g.size() + vec2(16., 10.);
    let pos = pos2(
        at.x.min(r.right() - z.x - 5.).max(r.left() + 3.),
        at.y.min(r.bottom() - z.y - 5.).max(r.top() + 3.),
    );
    p.rect_filled(Rect::from_min_size(pos, z), 5, bg);
    p.galley(pos + vec2(8., 5.), g, WHITE)
}
impl Plan {
    fn model_scope(&mut self, ui: &mut Ui, area: Rect, reserved: f32) {
        let single = self.view.single && self.book.house.is_some();
        let levels = self.book.house.as_ref().is_some_and(|h| h.levels.len() > 1) || single;
        let selection = self.sel.is_some_and(|id| {
            find(self.current(), id).is_some_and(|i| {
                matches!(
                    i.kind,
                    Kind::Light | Kind::Door | Kind::Wall | Kind::Window | Kind::Air
                )
            })
        });
        let reset = self.view.target.is_some() || self.view.zoom != 1. || self.view.pan != [0.; 2];
        let width = area.width() - reserved - 42.;
        let full = 103. + if levels { 134. } else { 0. }
            + if selection { 126. } else { 0. }
            + if reset { 103. } else { 0. };
        let fold = full > width;
        let pos = if fold && width < 138. {
            area.left_top() + vec2(14., 58.)
        } else {
            area.left_top() + vec2(14., 14.)
        };
        let w = if fold {
            if single {
                134.
            } else {
                113.
            }
        } else {
            full
        };
        if area.width() < w + 20. || area.height() < 145. {
            return;
        }
        let at = Rect::from_min_size(pos, vec2(w, 36.));
        let mut strip = ui.new_child(
            UiBuilder::new()
                .id_salt("Ausschnitt")
                .max_rect(at)
                .layout(Layout::left_to_right(Align::Center)),
        );
        strip.painter().rect_filled(at, 8., WHITE);
        strip.spacing_mut().item_spacing.x = 0.;
        let mut menu = |ui: &mut Ui| {
            let action = |ui: &mut Ui, txt: &str, hint: &str, on: bool, x: f32| {
                let pressed = if fold {
                    ui.button(txt).on_hover_text(hint).clicked()
                } else {
                    let label = bold(txt, 12.).color(if on { WHITE } else { NAVY });
                    ui.add_sized(
                        [x, 36.],
                        Button::new(label)
                            .stroke(Stroke::NONE)
                            .fill(if on { TEAL } else { Color32::TRANSPARENT })
                            .corner_radius(9),
                    )
                    .on_hover_text(hint)
                    .clicked()
                };
                if pressed && fold {
                    ui.close_menu()
                }
                pressed
            };
            if action(ui, if self.studio.busy(){"Bild läuft …"}else{"Rendern"}, "Architekturbild mit Licht, Material, KI und Blender",false,103.) {
                self.open_studio("");
            }
            if levels
                && action(
                    ui,
                    if single {
                        "Alle Geschosse"
                    } else {
                        "Nur Geschoss"
                    },
                    if single {
                        "Dach und andere Ebenen wieder einblenden"
                    } else {
                        "Nur die aktive Platte mit Grundriss und ausgehendem Treppenlauf zeigen"
                    },
                    single,
                    134.,
                )
            {
                self.view.single = !single;
                self.view.overview();
            }
            if selection
                && action(
                    ui,
                    "Zur Auswahl",
                    "Zur Auswahl schwenken und nur diese Ebene zeigen · Ende",
                    false,
                    126.,
                )
            {
                self.aim_selection();
            }
            if reset
                && action(
                    ui,
                    "Übersicht",
                    "Gesamtes Modell · Pos1 oder Doppelklick",
                    false,
                    103.,
                )
            {
                self.view.home()
            }
        };
        if fold {
            strip.set_min_height(36.);
            strip.spacing_mut().button_padding = vec2(14., 8.);
            strip.menu_button(
                bold(
                    if single {
                        "Einzelgeschoss"
                    } else {
                        "3D-Ansicht"
                    },
                    12.,
                )
                .color(if single { TEAL } else { NAVY }),
                |ui| menu(ui),
            );
        } else {
            menu(&mut strip)
        }
    }
    pub fn model(&mut self, ui: &mut Ui, area: Rect, big: bool) {
        if area.width() < 1. || area.height() < 1. {
            return;
        }
        let action = ui
            .interact(
                area,
                ui.id().with(("model", big)),
                if big {
                    Sense::click_and_drag()
                } else {
                    Sense::click()
                },
            )
            .on_hover_cursor(if big {
                CursorIcon::Grab
            } else {
                CursorIcon::PointingHand
            });
        if big {
            let view = &mut self.view;
            if action.dragged() {
                let delta = action.drag_delta();
                if action.dragged_by(PointerButton::Middle)
                    || action.dragged_by(PointerButton::Secondary)
                    || ui.input(|i| i.modifiers.shift)
                {
                    view.pan[0] += delta.x / area.width();
                    view.pan[1] += delta.y / area.height();
                } else {
                    view.yaw += delta.x * 0.009;
                    view.pitch = (view.pitch + delta.y * 0.008).clamp(0.08, 1.52);
                }
            }
            if let Some(pos) = action.hover_pos() {
                let factor =
                    ui.input(|i| (i.smooth_scroll_delta.y * 0.0035).exp() * i.zoom_delta());
                if factor != 1. {
                    let z = if view.target.is_some() {
                        (view.zoom * factor).clamp(0.1, 8.)
                    } else {
                        (view.zoom * factor).clamp(1., 1024.)
                    };
                    let offset = pos - area.center();
                    for (n, x) in [offset.x / area.width(), offset.y / area.height()]
                        .into_iter()
                        .enumerate()
                    {
                        view.pan[n] = x - (x - view.pan[n]) * (z / view.zoom);
                    }
                    view.zoom = z;
                }
            }
            for v in &mut view.pan {
                let limit = if view.target.is_some() {
                    view.zoom.max(1.) * 6.
                } else {
                    view.zoom * 0.48
                };
                *v = v.clamp(-limit, limit)
            }
            if action.double_clicked() {
                view.home();
                if view.renderer.failed() {
                    view.renderer.invalidate();
                }
            }
        }
        let mut renderer = std::mem::take(&mut self.view.renderer);
        let (image, status) = renderer.texture(ui.ctx(), self, area.size(), big);
        let painter = ui.painter_at(area);
        let mut scene_slot = None;
        if let Some(callback) = renderer.callback(area) {
            let mut background = Mesh::default();
            let sky = Color32::from_rgb(229, 236, 241);
            let base = Color32::from_rgb(248, 250, 251);
            background.colored_vertex(area.left_top(), sky);
            background.colored_vertex(area.right_top(), sky);
            background.colored_vertex(area.right_bottom(), base);
            background.colored_vertex(area.left_bottom(), base);
            background.add_triangle(0, 1, 2);
            background.add_triangle(0, 2, 3);
            painter.add(background);
            scene_slot = Some(painter.add(callback));
        } else if let Some(id) = image {
            painter.image(
                id,
                area,
                Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)),
                WHITE,
            );
        }
        self.zonen_raum(&painter, big, |q, z| renderer.bildpunkt(self, area, q, z)); // ENE-01, KUE-01
        if big {
            self.achsen_raum(&painter, |q, z| renderer.bildpunkt(self, area, q, z)); // BIM-33
        }
        let mut reserved_lod = 0.;
        if big && area.width() >= 210. && area.height() >= 134. {
            if let Some(backend) = renderer.backend(ui.ctx()) {
                let width = if backend == "GPU" { 110. } else { 194. };
                if area.width() >= 548. && renderer.variable_detail() {
                    let full = renderer.full_detail();
                    let rect = Rect::from_min_size(
                        area.right_top() + vec2(-width - 144., 14.),
                        vec2(122., 36.),
                    );
                    let caption = if full {
                        "Alle Details"
                    } else {
                        "Details · Auto"
                    };
                    let btn = Button::new(RichText::new(caption).size(12.5).color(if full {
                        WHITE
                    } else {
                        NAVY
                    }))
                    .stroke(Stroke::NONE)
                    .fill(if full { TEAL } else { WHITE })
                    .corner_radius(9);
                    if ui.put(rect,btn).on_hover_text(if full{"Alle Rahmen und Beschläge aktiv. Zur automatischen Darstellung wechseln."}else{"Detailgrad folgt dem Zoom. Zum Vergleich alle Rahmen und Beschläge zeichnen."}).clicked(){renderer.set_detail(!full);ui.ctx().request_repaint()}
                    reserved_lod = 130.;
                }
                let bar = Rect::from_min_size(
                    area.right_top() + vec2(-width - 14., 14.),
                    vec2(width, 36.),
                );
                let mut strip = ui.new_child(
                    UiBuilder::new()
                        .max_rect(bar)
                        .layout(Layout::left_to_right(Align::Center)),
                );
                strip.painter().rect_filled(bar, 9., Color32::WHITE);
                strip.spacing_mut().item_spacing.x = 0.;
                for (cpu, label, x) in [(false, backend, width - 54.), (true, "CPU", 54.)] {
                    let active = cpu == renderer.cpu_requested();
                    let color = if active { WHITE } else { NAVY };
                    let fill = if active { NAVY } else { Color32::TRANSPARENT };
                    let tooltip = if cpu {
                        "CPU-Detailbild mit Schatten berechnen"
                    } else {
                        "3D-Modell direkt mit WGPU zeichnen"
                    };
                    let button = Button::new(RichText::new(label).size(12.).color(color))
                        .fill(fill)
                        .stroke(Stroke::NONE)
                        .corner_radius(9)
                        .selected(active);
                    if strip
                        .add_sized([x, 36.], button)
                        .on_hover_text(tooltip)
                        .clicked()
                    {
                        renderer.set_cpu(cpu);
                    }
                }
            }
        }
        if big {
            let reserved = match renderer.backend(ui.ctx()) {
                Some("GPU") => 110.,
                Some(_) => 194.,
                None => 0.,
            };
            self.model_scope(ui, area, reserved + reserved_lod);
            renderer.section_tools(ui, self, area);
            self.umfeld_legende(ui, area, renderer.umfeld()); // LAND-13
        }
        let allowed =
            big && self.proposal.is_none() && self.tool == Tool::Select && !self.group_active();
        let rechts = action.clicked_by(PointerButton::Secondary);
        let pressed = allowed
            && (action.clicked_by(PointerButton::Primary) || rechts)
            && !action.double_clicked()
            && (renderer.settled() || renderer.initial_visible());
        let unfinished = if self.bau.inputs.is_some() {
            Some("Die Höhenänderung zuerst übernehmen oder zurücksetzen.")
        } else if self
            .edit
            .as_ref()
            .is_some_and(|v| find(&self.doc, v.id) != Some(v))
        {
            Some("Die Eingaben am Bauteil zuerst anwenden oder zurücksetzen.")
        } else {
            None
        };
        let answer = if !allowed
            || unfinished.is_some()
            || action.dragged()
            || action.double_clicked()
            || ui.input(|i| i.key_pressed(Key::Escape))
        {
            renderer.cancel_click();
            if let Some(message) = unfinished.filter(|_| pressed) {
                self.note(message, false)
            }
            None
        } else if pressed {
            self.masse.menue = None;
            if rechts {
                self.kontext_setzen(Ziel::Warten, Pt::default(), true);
            }
            action
                .interact_pointer_pos()
                .and_then(|pos| renderer.choose_at(ui.ctx(), self, area, pos))
        } else {
            renderer.response(ui.ctx(), self, area)
        };
        if big && self.live.listening() {
            let hover = action.hover_pos();
            let pos = hover.filter(|_| !action.dragged() && !action.clicked()
                && !renderer.slice_open() && self.proposal.is_none() && !self.group_active()
                && self.drag.is_none() && unfinished.is_none());
            let hit = renderer.speech_at(ui.ctx(), self, area, pos);
            if let Some(cursor) = hover {
                match hit.flatten() {
                    Some(crate::raum::Hit3d::Cabinet(pick))=>self.sample_model_cabinet(pick,cursor),
                    item=>self.sample_model(item.and_then(crate::raum::Hit3d::element), cursor),
                }
            }
        }
        self.view.renderer = renderer;
        if let Some(answer) = answer {
            let menue = self.masse.menue.take().filter(|m| m.modell);
            match answer {
                Err(problem) => self.note(problem, false),
                Ok(Some(crate::raum::Hit3d::Cabinet(pick)))=>self.pick_model_cabinet(Some(pick)),
                Ok(Some(crate::raum::Hit3d::Element(ix, id))) => {
                    self.pick_model_cabinet(None);
                    // Beim Wechsel in ein anderes Geschoss bleibt das Blickfeld unverändert.
                    let camera = self.view.renderer.saved_frame();
                    let other = self.book.index() != ix;
                    if !other || self.switch_floor(ix) {
                        if other {
                            if let Some((zoom, pan)) = camera {
                                self.view.zoom = zoom;
                                self.view.pan = pan;
                            }
                        }
                        self.select(Some(id));
                        self.ng.agenda = false;
                        if menue.is_some() {
                            self.kontext_setzen(Ziel::Bauteil(id), Pt::default(), true);
                        } else if ui.ctx().screen_rect().width() < 1010. && !self.section.panes.model_visible() {
                            self.workspace.inspector = Some(true);
                        }
                    }
                }
                Ok(None) => {
                    self.pick_model_cabinet(None);
                    self.select(None);
                    if menue.is_some() {
                        self.kontext_setzen(Ziel::Leer, Pt::default(), true);
                    }
                }
            }
            // Dieselbe Zeichnung mit der neuen Auswahl ausgeben. Die Position unter
            // den Werkzeugen bleibt erhalten, die Kamera muss nicht neu aufgebaut werden.
            if let Some(slot) = scene_slot {
                let mut v = std::mem::take(&mut self.view.renderer);
                v.synchronize(self, big);
                if let Some(cb) = v.callback(area) {
                    painter.set(slot, cb);
                }
                self.view.renderer = v;
            }
            ui.ctx().request_repaint();
        }
        if big {
            self.kontext_zeigen(&action, true);
        }
        if !big && action.clicked() {
            self.perspective = true;
            self.anchor = None;
            self.drag = None;
        }
        if big {
            if let Some(status) = status
                .filter(|_| area.width() >= 440. || self.view.renderer.backend(ui.ctx()).is_none())
            {
                tag(
                    &painter,
                    area,
                    area.left_top() + vec2(18., if area.width() < 400. { 103. } else { 60. }),
                    status,
                    NAVY,
                );
            }
            let w = area.width()
                - if self.view.renderer.gpu_active() {
                    170.
                } else {
                    0.
                };
            if w > 194. && !self.view.renderer.slice_open() && !self.section.panes.model_visible() {
                let focus = self.cabinet_focus_name();
                let tip = if let Some(name) = focus.as_deref() {
                    name
                } else if w > 540. {
                    "Klick · Bauteil     Ziehen · Drehen     Umschalt + Ziehen · Verschieben     Rad · Zoom"
                } else if w > 337. {
                    "Klick · Bauteil     Ziehen · Drehen     Rad · Zoom"
                } else {
                    "Klick wählt · Rad zoomt"
                };
                tag(
                    &painter,
                    area,
                    area.left_bottom() + vec2(18., -43.),
                    tip,
                    NAVY,
                )
            }
        }
    }
    fn shapes(&self, b: Pt) -> Result<Vec<Item>, String> {
        let make = |kind: Kind, a: Pt, b: Pt| Item {
            kind,
            a,
            b,
            thick: self.thick,
            height: self.height,
            ..Default::default()
        };
        match self.tool {
            Tool::Draw(k) if k.is_opening() => {
                let width = if !self.dist.trim().is_empty() {
                    crate::einstieg::opening_width(&self.dist)?
                } else if k == Kind::Door {
                    self.door
                } else {
                    self.window
                };
                let mut i = kern::opening(&self.doc, 0, b, k, width)?;
                self.oeffnung.vorgabe(&mut i); // BIM-14: Höhe, Brüstung, Anschlag
                if ((i.a + i.b) * 0.5).dist(b) > i.thick * 0.5 + 10. / self.scale as f64 {
                    return Err("Auf eine Wand zeigen.".into());
                }
                Ok(vec![i])
            }
            Tool::Draw(k @ (Kind::Air | Kind::Light)) => Ok(vec![make(k, b, b)]),
            Tool::Draw(k) => Ok(vec![make(k, self.anchor.ok_or("Ersten Punkt setzen.")?, b)]),
            Tool::Box => {
                let a = self.anchor.ok_or("Erste Ecke setzen.")?;
                let c = Pt::new(b.x, a.y);
                let d = Pt::new(a.x, b.y);
                Ok(vec![(a, c), (c, b), (b, d), (d, a)]
                    .into_iter()
                    .map(|(a, b)| make(Kind::Wall, a, b))
                    .collect())
            }
            _ => Err("Zeichenwerkzeug wählen.".into()),
        }
    }
    pub(crate) fn oeffnung_vorschau(&self, b: Pt) -> Option<Item> {
        self.shapes(b).ok()?.pop()
    }
    pub fn place(&mut self, b: Pt) {
        if self.proposal.is_some() {
            return;
        }
        self.eingabe_leeren();
        if self.tool.needs_end() && self.anchor.is_none() {
            self.anchor = Some(b);
            self.first = Some(b);
            return;
        }
        match self.shapes(b) {
            Ok(items) => {
                let ops = items
                    .into_iter()
                    .map(|item| Op::Add { item })
                    .collect::<Vec<_>>();
                if crate::typwahl::ausfuehren(self, &ops) {
                    if self.tool == Tool::Draw(Kind::Wall) {
                        self.live_wall_placed();
                    }
                    self.notice = None;
                    if matches!(self.tool, Tool::Draw(Kind::Wall | Kind::Line))
                        && self.first.is_some_and(|a| a.dist(b) > 0.0001)
                    {
                        self.anchor = Some(b)
                    } else {
                        self.anchor = None;
                        self.first = None
                    }
                }
            }
            Err(e) => self.note(e, true),
        }
    }
    fn begin_drag(&mut self, raw: Pt, hit: Option<u32>) {
        let mut id = hit;
        let mut grip = 0;
        if let Some(i) = self.sel.and_then(|id| find(&self.doc, id)) {
            if !matches!(i.kind, Kind::Light | Kind::Air) && !i.kind.is_opening() {
                if i.a.dist(raw) < 10. / self.scale as f64 {
                    grip = 1;
                    id = Some(i.id)
                } else if i.b.dist(raw) < 10. / self.scale as f64 {
                    grip = 2;
                    id = Some(i.id)
                }
            }
        }
        self.select(id);
        if let Some(id) = id {
            self.drag = Some(Drag {
                id,
                start: raw,
                grip,
                trial: Ok(self.doc.clone()),
            })
        }
    }
    fn dragging(&mut self, raw: Pt, mut q: Pt, lock: bool, snap: bool, label: &mut &'static str) {
        let Some(d) = &mut self.drag else { return };
        let Some(i) = find(&self.doc, d.id) else {
            return;
        };
        let op = if d.grip != 0 {
            let mut item = i.clone();
            if d.grip == 1 {
                item.a = if lock { axis(i.b, q) } else { q }
            } else {
                item.b = if lock { axis(i.a, q) } else { q }
            }
            Op::Set { item }
        } else {
            let mut delta = raw - d.start;
            if snap {
                let near = if raw.dist(i.a) <= raw.dist(i.b) {
                    i.a
                } else {
                    i.b
                };
                (q, *label) = kern::snap(
                    &self.doc,
                    near + delta,
                    8. / self.scale as f64,
                    self.grid,
                    Some(i.id),
                );
                // BIM-33: verschobene Bauteile fangen auch an Achsen.
                if !self.achsen.verborgen {
                    (q, *label) = crate::achsen::werkzeug::fang(&self.book.achsen, near + delta, (q, *label), 8. / self.scale as f64);
                }
                delta = q - near
            }
            if lock {
                delta = axis(Pt::default(), delta)
            }
            Op::Move {
                id: i.id,
                dx: delta.x,
                dy: delta.y,
            }
        };
        if lock {
            *label = "Achse";
        }
        d.trial = crate::anschluss::apply(&self.doc, &[op], self.linked)
    }
    pub fn canvas(&mut self, ui: &mut Ui) {
        self.entry.snap_reason.clear();
        let r = ui.available_rect_before_wrap();
        let window = ui.ctx().screen_rect().size();
        if self.perspective {
            self.workspace.plan_rect = None;
        } else if let Some((old, size)) = self.workspace.plan_rect.replace((r, window)) {
            // Der Grundriss bleibt beim Öffnen und Schließen der Eigenschaften
            // unter dem Zeiger. Nur verdeckte Treffer schieben wir ins Sichtfeld.
            // Kennzahlen und Hinweiszeile erscheinen nacheinander und schneiden
            // den eingepassten Plan sonst unten ab. Eine kurze Zeile allein
            // ändert nichts.
            let eingepasst = self.section.panes.fitted == Some((self.center, self.scale));
            let leiste = self.workspace.fit_hoehe - r.height() > 40.;
            // Ein automatischer Ausschnitt folgt auch einer Vergrößerung und
            // dem Zonendock. Nach manuellem Zoomen oder Verschieben stimmt
            // die Kamera nicht mehr mit „fitted“ überein und bleibt erhalten.
            let groesse = window != size || self.zonen.fenster || self.section.panes.enabled;
            if (leiste || groesse && old.size() != r.size())
                && eingepasst
                && self.drag.is_none() && self.anchor.is_none()
            {
                self.fit = true;
            } else if !self.fit
                && !self.section.panes.enabled
                && self.tool == Tool::Select
                && window == size
                && old != r
                && !self.kollision_zentriert()
                && self.scale > 0.
                && self.drag.is_none()
            {
                let mut shift = r.center() - old.center();
                if let Some(cursor) = ui.input(|i| i.pointer.latest_pos()) {
                    if self.sel.is_some() && old.contains(cursor) && !r.contains(cursor) {
                        shift += cursor - r.shrink(32.).clamp(cursor);
                    }
                }
                self.center = self.center + point(shift / self.scale);
                if eingepasst {
                    self.section.panes.fitted = Some((self.center, self.scale));
                }
            }
        }
        self.area = r;
        if self.perspective {
            self.model(ui, r, true);
            return;
        }
        // Beim Wechsel von Statuszeile, Fanghinweis und Auswahl muss dieselbe
        // Zeichenfläche die komplette Mausgeste bis zum Loslassen behalten.
        let resp = ui.interact(
            r,
            ui.id().with("grundriss_zeichenfeld"),
            Sense::click_and_drag(),
        );
        ui.advance_cursor_after_rect(r);
        if self.fit {
            let plate = self
                .book
                .house
                .as_ref()
                .and_then(|h| h.levels.get(h.active))
                .map_or(&[][..], |f| f.plate.outline.as_slice());
            let mut extent = std::borrow::Cow::Borrowed(self.current());
            if self.group.previewing() && self.group_active() {
                extent
                    .to_mut()
                    .items
                    .extend(self.group.area_items(&self.doc));
            }
            let mut plate = plate.to_vec();
            for v in &self.book.volumes.bodies {
                if self.book.house.is_none() || v.ix(&self.book).unwrap_or(0) == self.book.index() {
                    plate.extend_from_slice(&v.ring);
                }
            }
            plate.extend(self.achsen_umfang()); // BIM-33
            plate.extend(crate::keller::umfang(&self.doc, &self.book, self.book.index())); // BIM-37
            // BIM-42: Eine Halle steht auch ohne Wände im Ausschnitt.
            plate.extend(crate::halle::rechtecke(&self.book, self.book.index()).into_iter().flat_map(|(a, b)| [a, b]));
            let (center, w, h) = bounds(&extent, &plate);
            self.center = center;
            self.scale = ((r.width() - 110.) / w)
                .min((r.height() - 94.) / h)
                .clamp(0.0005, 650.);
            self.section.panes.fitted = Some((self.center, self.scale));
            self.workspace.fit_hoehe = r.height();
            self.fit = false
        }
        self.kollision_einpassen(r);
        let inside = resp.hovered() || resp.dragged();
        let pos = ui.input(|i| i.pointer.latest_pos()).unwrap_or(r.center());
        let shift = ui.input(|i| i.modifiers.shift) || self.ortho;
        let alt = ui.input(|i| i.modifiers.alt);
        if inside {
            let wheel = ui.input(|i| i.smooth_scroll_delta.y);
            if wheel.abs() > 0.01 {
                let v = pos - r.center();
                let old = self.scale;
                self.scale = (old * (wheel * 0.0045).exp()).clamp(0.0005, 5000.);
                self.center = self.center + point(v / old - v / self.scale)
            }
            if resp.dragged_by(PointerButton::Middle)
                || (self.tool == Tool::Pan && !self.treppe_aktiv() && !self.achsen_haelt(ui) && resp.dragged_by(PointerButton::Primary))
            {
                self.center = self.center - point(resp.drag_delta() / self.scale)
            }
        }
        let o = r.center() - vec(self.center) * self.scale;
        let raw = point((pos - o) / self.scale);
        let tol = 8. / self.scale as f64;
        let hit = if inside {
            kern::hit(self.current(), self.auf_wandachse(raw), 6. / self.scale as f64)
        } else {
            None
        };
        if self.live.listening() && inside {
            self.sample_pointer(hit, raw, true);
        }
        let (mut q, mut label) = if self.snap && !alt && inside {
            kern::snap(
                self.current(),
                raw,
                tol,
                self.grid,
                self.drag.as_ref().map(|d| d.id),
            )
        } else {
            (raw, "Frei")
        };
        if self.snap && !alt && inside {
            (q, label) = self.achsen_fang(raw, (q, label), tol); // BIM-33
        }
        if let Some(a) = self.anchor {
            if shift
                || (!alt
                    && self.tool == Tool::Draw(Kind::Wall)
                    && (q.x - a.x).abs().min((q.y - a.y).abs()) < 4. / self.scale as f64
                    && matches!(label, "Raster" | "Frei" | "Kante"))
            {
                q = axis(a, q);
                label = "Achse"
            }
        }
        let scale = self.scale;
        let map = move |a: Pt| o + vec(a) * scale;
        if inside {
            self.cursor = if self.tool == Tool::Select { raw } else { q }
        }
        let placing=self.section.panes.placing();
        let can = self.proposal.is_none() && !placing;
        // BIM-34: Räume einer Nutzungseinheit durch Klick wählen.
        let raumwahl = can && self.einheiten_eingabe(ui, &resp, raw);
        let can = can && !raumwahl;
        let ansicht = Ansicht::Grundriss { ebene: self.book.index() };
        // CAD-14: Ein Zug, der auf einem Text beginnt, verschiebt den Text.
        let grouped = can
            && self.tool == Tool::Select
            && !self.schild_vorrang(ui, ansicht) // PLN-07
            && !self.text_vorrang(ui, o)
            && !self.bewegung_vorrang(ui, o) // BAA-01
            && self.group_pointer(ui, &resp, raw, q, hit, o);
        // PLN-07: Maßzahlen und Beschriftungen einzeln versetzen.
        let schild = can && !grouped && self.schild_eingabe(ui, &resp, ansicht);
        // BIM-12: Deckenwerkzeug und Wahl einer Decke.
        let decke = can && !grouped && !schild && (self.ausbau_bereich_eingabe(ui, &resp, q) || self.decke_eingabe(ui, &resp, raw, q, hit)); // BIM-17: freier Ausbaubereich
        // CAD-14: Textwerkzeug, Wahl, Verschieben und Inline-Bearbeitung.
        let text = schild || (can && !grouped && !decke && self.text_eingabe(ui, &resp, raw, q, hit, o));
        // BAA-01: Bewegungsfläche wählen und direkt verschieben.
        let text = text || (can && !grouped && !decke && self.bewegung_eingabe(ui, &resp, raw, o));
        // CAD-13: Stützen und Träger setzen und wählen.
        let stuetze = can && !grouped && !decke && !text && self.stuetze_eingabe(ui, &resp, raw, q, hit);
        // BIM-33: Achsen ziehen, einfügen und Raster setzen.
        let stuetze = stuetze || (can && !grouped && !decke && !text && self.achsen_eingabe(ui, &resp, raw, q, o));
        // BIM-16: Treppenwerkzeug mit Formen und Feldeingabe.
        let treppe = can && !grouped && !decke && !text && !stuetze && self.treppe_eingabe(ui, &resp, q);
        // BIM-13: Dachwerkzeug.
        let dach = can && !grouped && !decke && !text && !stuetze && !treppe && self.dach_eingabe(ui, &resp, raw, q);
        // BIM-11: Teilgeschoss, Luftraum und Rücksprung zeichnen.
        let teilg = can && !grouped && !decke && !text && !stuetze && !treppe && !dach && (self.teilgeschoss_eingabe(ui, &resp, q) || self.teilgeschoss_wahl(ui, &resp, q, hit.is_some()));
        if resp.secondary_clicked() && can && !grouped && !decke && !text && !stuetze && !treppe && !dach && !teilg {
            // Beim Zeichnen beendet der Rechtsklick den Zug. Das Menü gehört
            // zum Auswahlwerkzeug.
            if self.tool == Tool::Select && self.drag.is_none() {
                let ziel = if let Some(id) = hit {
                    Ziel::Bauteil(id)
                } else if let Some(k) = stair_hit(&self.book, raw) {
                    Ziel::Treppe(k)
                } else if let Some(t) = self.tragwerk_bei(raw) {
                    Ziel::Tragwerk(t)
                } else if let Some(ix) = self.vorbau_bei(raw) {
                    Ziel::Vorbau(ix) // BIM-38
                } else if let Some(ix) = self.dacheinbau_bei(raw, 8. / self.scale as f64) {
                    Ziel::Dacheinbau(ix) // BIM-24
                } else if let Some(ix) = self.dach_bei(raw, 8. / self.scale as f64) {
                    Ziel::Dach(ix)
                } else if let Some(id) = self.decke_bei(raw) {
                    Ziel::Decke(id)
                } else {
                    Ziel::Leer
                };
                self.kontext_setzen(ziel, raw, false);
            } else {
                self.stop()
            }
        }
        self.kontext_zeigen(&resp, false);
        // BIM-11: Ein gezogener Konturgriff verschiebt kein Bauteil.
        if self.tool == Tool::Select && can && !grouped && !text && !teilg {
            if resp.drag_started_by(PointerButton::Primary) {
                let origin = ui.input(|i| i.pointer.press_origin()).unwrap_or(pos);
                let start = point((origin - o) / scale);
                self.begin_drag(start, kern::hit(&self.doc, self.auf_wandachse(start), 8. / scale as f64));
            }
            if self.drag.is_some()
                && (resp.dragged_by(PointerButton::Primary)
                    || resp.drag_stopped_by(PointerButton::Primary))
            {
                self.dragging(raw, q, shift, self.snap && !alt, &mut label)
            }
            if resp.drag_stopped_by(PointerButton::Primary) {
                if let Some(d) = self.drag.take() {
                    match d.trial {
                        Ok(doc) => self.commit(doc),
                        Err(e) => self.note(e, true),
                    }
                }
            }
        }
        if resp.clicked() && !grouped && !placing && !text && !raumwahl {
            let zahl = self
                .masszahl_bei(pos)
                .filter(|_| self.tool == Tool::Select && can && !shift);
            if let Some(m) = zahl {
                self.masszahl_oeffnen(m, raw);
            } else if self.tool == Tool::Select {
                self.select(hit);
                if can && hit.is_none() && !shift && self.talking() && stair_hit(&self.book,raw).is_none(){
                    self.pick_dialog_cabinet(raw);
                }
            } else if self.tool != Tool::Pan && can {
                if !self.eingabe_aktiv() {
                    self.place(q)
                } else if self.masse.zweite.is_empty()
                    && matches!(self.tool, Tool::Draw(Kind::Door | Kind::Window))
                {
                    if self.accept_opening_width() {
                        self.place(q)
                    }
                } else {
                    self.precise()
                }
            }
        }
        self.masse.ziele.clear();
        let p = ui.painter_at(r);
        paper(&p, r, o, scale, self.grid);
        crate::entwurf::overlay(&p, &self.book, map);
        crate::baukoerper::overlay(&p, &self.book, o, scale);
        if self.bau.outline || self.doc.items.is_empty() {
            if let Some(h) = &self.book.house {
                let plate = &h.levels[h.active].plate;
                let pts = plate.outline.iter().copied().map(map).collect::<Vec<_>>();
                if pts.len() > 2 {
                    p.add(Shape::closed_line(pts, Stroke::new(1.65f32, TEAL)));
                }
            }
        }
        let mut changed = Vec::new();
        if let Some(pr) = &self.proposal {
            let other = if self.swap { &pr.next } else { &self.doc };
            let previous: std::collections::HashMap<_, _> =
                other.items.iter().map(|i| (i.id, i)).collect();
            changed = self
                .current()
                .items
                .iter()
                .filter(|i| previous.get(&i.id).copied() != Some(*i))
                .map(|i| i.id)
                .collect()
        }
        if self.ng.stamps
            && self
                .ng
                .room_cache
                .as_ref()
                .is_none_or(|(old, _)| old != &self.doc)
        {
            self.ng.room_cache = Some((
                self.doc.clone(),
                // BIM-11: ohne Lufträume der Geschosse darunter.
                crate::teilgeschoss::raeume(&self.doc, &self.book, self.book.index()),
            ))
        }
        let trial = if can && self.group.previewing() {
            Some(self.group_preview())
        } else {
            None
        };
        let preview = trial.as_ref().and_then(|v| v.as_ref().ok());
        if let Some(view) = preview {
            changed = view.ids.values().copied().collect();
        } else if can && (self.group_active() || self.group.drawing()) {
            changed = self.highlighted();
        }
        let doc = preview
            .map(|v| &v.doc)
            .or_else(|| self.drag.as_ref().and_then(|d| d.trial.as_ref().ok()))
            .unwrap_or(self.current());
        // PLN-07: Alle Texte bis zum Ende des Laufs ordnet `bildschirm` an.
        let handlagen = self.schild_texte();
        let lauf = bildschirm::beginnen(&p);
        self.halle_zeichnen(&p, o, scale); // BIM-42, unter Wänden und Stützen
        let zahlen = planbild::draw_layers(
            &p,
            doc,
            &self.book,
            o,
            scale,
            if self.group.drawing() { None } else { self.sel },
            &changed,
            if self.tool == Tool::Select && !self.group.drawing() {
                hit
            } else {
                None
            },
        );
        self.phase_overlay(&p,doc,o,scale);
        // UX-06: Im Vorschlag bleibt der bisherige Stand als gestrichelte
        // Achse sichtbar. So liest man Vorher und Nachher in einem Bild.
        if let Some(pr) = self.proposal.as_ref().filter(|_| !self.swap) {
            let neu: std::collections::HashMap<_, _> = pr.next.items.iter().map(|i| (i.id, i)).collect();
            let strich = Stroke::new(1.4f32, SUB);
            for alt in self.doc.items.iter().filter(|i| neu.get(&i.id).copied() != Some(*i)) {
                let (a, b) = (o + vec(alt.a) * scale, o + vec(alt.b) * scale);
                if alt.kind == Kind::Circle {
                    let n = 48;
                    let rad = a.distance(b);
                    let kreis: Vec<Pos2> = (0..=n)
                        .map(|k| a + Vec2::angled(k as f32 / n as f32 * std::f32::consts::TAU) * rad)
                        .collect();
                    p.add(Shape::dashed_line(&kreis, strich, 6., 4.));
                } else {
                    p.add(Shape::dashed_line(&[a, b], strich, 6., 4.));
                }
            }
        }
        self.hausgruppe_zeichnen(&p, o, scale); // BIM-40
        self.decken_zeichnen(&p, r, o, scale, inside.then_some(q));
        self.ausbau_zeichnen(&p, o, scale); // BIM-17
        self.fassaden_zeichnen(&p, o, scale); // BIM-15
        self.dach_zeichnen(&p, r, o, scale, inside.then_some(q));
        self.solar_zeichnen(&p, o, scale); // BIM-22
        self.dacheinbau_zeichnen(&p, o, scale); // BIM-24
        self.vorbau_zeichnen(&p, o, scale); // BIM-38
        self.dachsicherheit_zeichnen(&p, o, scale); // BIM-26
        self.abfangungen_zeichnen(&p, o, scale); // STR-09
        self.treppe_vorschau(&p, r, o, scale, inside.then_some(q));
        self.tragwerk_zeichnen(&p, r, o, scale, inside.then_some(q));
        // BIM-14: Anschlag, Teilung und Verschattung ausgestatteter Öffnungen.
        self.oeffnungen_zeichnen(&p, o, scale, inside.then_some(q));
        self.teilgeschoss_zeichnen(&p, r, o, scale, inside.then_some(q)); // BIM-11
        self.erschliessung_zeichnen(&p, o, scale); // BIM-16
        self.achsen_zeichnen(&p, r, o, scale, inside.then_some(q)); // BIM-33
        self.raumtypen_zeichnen(&p, o, scale); // BIM-35
        self.balkone_zeichnen(&p, o, scale); // BIM-32
        self.aussenleitungen_zeichnen(&p, o, scale); // LAND-10
        self.kollision_zeichnen(&p, o, scale); // KOD-05
        crate::werkbereich::zeichnen::<crate::keller::Bereich>(self, &p, o, scale); // BIM-37
        crate::werkbereich::zeichnen::<crate::schornstein::Bereich>(self, &p, o, scale); // BIM-37
        crate::werkbereich::zeichnen::<crate::fussbodenheizung::Bereich>(self, &p, o, scale); // HEI-03
        bildschirm::fest(&p, || self.texte_zeichnen(&p, o, scale));
        self.bestand_zeichnen(&p, o, scale); // BIM-18
        self.luft_zeichnen(&p, o, scale); // LUE-03
        self.trinkwasser_zeichnen(&p, o, scale); // SAN-01
        self.abwasser_zeichnen(&p, o, scale); // SAN-04
        self.tragwerkslauf_zeichnen(&p, o, scale); // STR-10
        self.heizlast_zeichnen(&p, o, scale); // HEI-01
        self.brandschutz_zeichnen(&p, o, scale); // BRA-01
        // Zwei Farbpläne übereinander wären nicht lesbar.
        if self.zonen_sichtbar() {
            self.zonen_zeichnen(&p, o, scale); // ENE-01, KUE-01
        } else {
            self.einheiten_zeichnen(&p, o, scale); // BIM-34
        }
        self.listen_zeichnen(&p, o, scale); // PLN-08
        self.leistungen_zeichnen(&p, o, scale); // PLN-09
        self.fortschreibung_zeichnen(&p, o, scale); // PLN-10
        self.bewegung_zeichnen(&p, o, scale); // BAA-01
        let idle = self.drag.is_none() && self.proposal.is_none() && !self.group.previewing();
        if idle {
            self.bauphysik_markieren(&p, o, scale);
            self.furniture_marks(&p, self.book.index(), o, scale);
        }
        let stair = if idle && inside && self.tool == Tool::Select {
            stair_hit(&self.book, raw)
        } else {
            None
        };
        if idle {
            crate::raumstempel::layers(&p, &self.book, doc, o, scale);
            // Stempel decken die Schnittlinie nur im Textbereich ab.
            if !placing && self.section.show_line && self.tool == Tool::Select {
                if let Some(a) = self.book.section.or_else(||self.section.panes.section_visible().then(||self.axis())) {
                    crate::schnittplan::overlay(&p, r, map(a.a), map(a.b));
                    if let Some(b) = self.comparison_axis() {
                        crate::schnittplan::comparison(&p, r, map(b.a), map(b.b));
                    }
                }
            }
            if self.ng.stamps {
                if let Some((_, rooms)) = &self.ng.room_cache {
                    // Nur für die Platzsuche die Rechtecke der Treppe freihalten.
                    // Die Zeichnung und ihre Fangpunkte bleiben unverändert.
                    let mut layout = std::borrow::Cow::Borrowed(doc);
                    for (s, upper) in visible_stairs(&self.book) {
                        let (a, b) = if upper { s.hole() } else { s.bounds() };
                        layout.to_mut().items.push(Item {
                            kind: Kind::Line,
                            a,
                            b,
                            ..Item::default()
                        });
                    }
                    // BIM-16: Rampen und Schächte behalten ihren Platz.
                    for (a, b) in crate::erschliessung::rechtecke(&self.doc, &self.book, self.book.index()) {
                        layout.to_mut().items.push(Item { kind: Kind::Line, a, b, ..Item::default() });
                    }
                    // BIM-42: Stellplatzreihen.
                    for (a, b) in crate::halle::belegt(&self.book, self.book.index()) {
                        layout.to_mut().items.push(Item { kind: Kind::Line, a, b, ..Item::default() });
                    }
                    // BIM-32: Balkone behalten ihren Platz.
                    for (a, b) in crate::balkon::rechtecke(&self.book, self.book.index()) {
                        layout.to_mut().items.push(Item { kind: Kind::Line, a, b, ..Item::default() });
                    }
                    // BIM-37: Lichtschächte, Schornstein und Feuerstätten behalten ihren Platz.
                    let mut fest = crate::werkbereich::rechtecke::<crate::keller::Bereich>(self);
                    fest.extend(crate::werkbereich::rechtecke::<crate::schornstein::Bereich>(self));
                    fest.extend(crate::werkbereich::rechtecke::<crate::fussbodenheizung::Bereich>(self)); // HEI-03
                    for (a, b) in fest {
                        layout.to_mut().items.push(Item { kind: Kind::Line, a, b, ..Item::default() });
                    }
                    // BIM-22: Dachabläufe und Modulfelder behalten ihre Schilder.
                    let mut belegt = self.dach_schilder(&p, o, scale);
                    belegt.extend(self.solar_schilder(&p, o, scale));
                    belegt.extend(self.dacheinbau_schilder(&p, o, scale)); // BIM-24
                    belegt.extend(self.vorbau_schilder(&p, o, scale)); // BIM-38
                    belegt.extend(self.dachsicherheit_schilder(&p, o, scale)); // BIM-26
                    crate::raumstempel::labels(&p, rooms, &layout, &self.book, o, scale, &belegt);
                }
            }
        }
        for (s, upper) in visible_stairs(&self.book) {
            crate::treppen_ui::draw_stair(&p, o, scale, s, upper, self.section.panes.picked_stair() == Some(s));
        }
        self.brandschutz_namen(&p, o, scale); // BRA-01
        let abbildung = bildschirm::grundriss(o, scale);
        let hand = Hand { ansicht, texte: &handlagen, abbildung };
        let schilder = lauf.ordnen(&p, Some(hand));
        // Der Klick auf eine Maßzahl gilt dort, wo sie jetzt steht.
        let zahlen: Vec<(u32, Rect)> = zahlen
            .into_iter()
            .filter_map(|(id, _)| {
                let name = format!("mass:{id}");
                let s = schilder.iter().find(|s| s.frei && s.schluessel.as_deref() == Some(name.as_str()))?;
                Some((id, s.feld.rahmen()))
            })
            .collect();
        drop(handlagen);
        let blick = bildschirm::Blick { ansicht, abbildung, schilder };
        if idle && !placing && !raumwahl {
            if resp.clicked() && hit.is_none() && !grouped && !ui.input(|i| i.modifiers.shift) {
                if let Some(k) = stair {
                    self.pick_model_stair(k);
                    return;
                }
            }
            if resp.double_clicked()
                && self.tool == Tool::Select
                && !grouped
                && !ui.input(|i| i.modifiers.shift)
            {
                if let Some(k) = stair {
                    self.pick_model_stair(k);
                    return;
                }
                if let Some(id) = hit.filter(|&id| crate::detail::Basis::read(doc, id).is_some()) {
                    self.select(Some(id));
                    self.ng.agenda = false;
                    self.workspace.inspector = Some(true);
                    return;
                }
            }
        }
        self.schild_merken(blick);
        if idle && !placing && !raumwahl && self.tool == Tool::Select {
            self.fenster_markieren(ui,&p,map);
            self.kollision_rueckweg(ui, &p, o, scale);
        }
        if idle && placing {
            self.place_model_line(&p, &resp, r, o, scale, q);
            return;
        }
        if self.doc.items.is_empty()
            && self.book.house.is_none()
            && self.anchor.is_none()
            && self.proposal.is_none()
            && self.tool == Tool::Select
        {
            p.text(
                r.center() - vec2(0., 46.),
                Align2::CENTER_CENTER,
                "Wie soll der Grundriss beginnen?",
                sem(19.),
                INK,
            );
            p.text(
                r.center() - vec2(0., 14.),
                Align2::CENTER_CENTER,
                "W für eine Wand    ·    R für vier Wände    ·    oder unten die KI beauftragen",
                FontId::proportional(14.),
                SUB,
            );
        }
        if idle && can && self.tool == Tool::Select && !self.group_active() && !self.group.drawing()
        {
            let zeiger = if inside { pos } else { Pos2::ZERO };
            self.masse
                .ziele
                .extend(zahlen.into_iter().map(|(id, r)| (r, Mass::Kette(id))));
            self.auswahlmasse(&p, map, zeiger);
        }
        if can && self.group.drawing() {
            self.group_marks(
                &p,
                r,
                o,
                scale,
                trial.as_ref().is_some_and(|v| v.is_err()),
                q,
            );
        }
        if can && self.rahmen.cae.rollen && self.daten_sichtbar(ui.ctx()) {
            let stand = self.modellrevision();
            let farbe = Color32::from_rgb(0, 115, 113);
            let mut marken = Vec::new();
            let mut oeffnungen = std::collections::HashMap::<u32, Vec<&Item>>::new();
            for i in self.doc.items.iter().filter(|i| i.kind.is_opening()) {
                oeffnungen.entry(i.host).or_default().push(i);
            }
            for w in self.doc.items.iter().filter(|i| i.kind == Kind::Wall) {
                let key = crate::tragangaben::wand(&self.book, w.id);
                if !self.rahmen.cae.tragliste.markiert(&key, stand) {
                    continue;
                }
                // Die Markierung unterbricht an Öffnungen. Der Haken steht
                // auf dem längsten freien Wandstück, nie im Fenster.
                let mut luecken: Vec<_> = oeffnungen.remove(&w.id).unwrap_or_default()
                    .into_iter().filter_map(|i| kern::interval(w, i).ok()).collect();
                luecken.sort_by(|x,y| x.0.total_cmp(&y.0));
                let laenge = w.a.dist(w.b);
                if laenge <= 0. { continue; }
                let achse = (w.b - w.a) * (1. / laenge);
                luecken.push((laenge, laenge));
                let mut von = 0.;
                let mut laengste = 16.;
                let mut marke = None;
                for (bis, weiter) in luecken {
                    if bis > von {
                        let a = map(w.a + achse * von);
                        let b = map(w.a + achse * bis);
                        p.line_segment([a, b], Stroke::new(3_f32, farbe));
                        if a.distance(b) > laengste {
                            marke = Some(a.lerp(b, 0.5));
                            laengste = a.distance(b);
                        }
                    }
                    von = weiter;
                }
                marken.extend(marke);
            }
            for m in marken {
                p.circle_filled(m, 8., farbe);
                p.line_segment([m + vec2(-4., 0.), m + vec2(-1., 3.)], Stroke::new(2_f32, Color32::WHITE));
                p.line_segment([m + vec2(-1., 3.), m + vec2(4., -3.)], Stroke::new(2_f32, Color32::WHITE));
            }
        }
        if inside {
            let icon = if self.group.drawing() {
                CursorIcon::Crosshair
            } else if self.tool == Tool::Pan && !self.decke_aktiv() && !self.ausbau_bereich_aktiv() && !self.stuetze_aktiv() && !self.achsen_aktiv() && !self.treppe_aktiv() && !self.dach_aktiv() && !self.text_aktiv() && !self.teilgeschoss_aktiv() {
                CursorIcon::Grab
            } else if self.tool != Tool::Select {
                CursorIcon::Crosshair
            } else if stair.is_some() {
                resp.on_hover_text("Doppelklick zum Bearbeiten der Treppe");
                CursorIcon::PointingHand
            } else if self.masszahl_bei(pos).is_some() {
                resp.on_hover_text("Klicken zum Ändern, Ziehen versetzt die Zahl");
                CursorIcon::Text
            } else if hit.is_some() {
                CursorIcon::Move
            } else if self.text.schildzug.is_some() {
                CursorIcon::Grabbing
            } else if can && self.schild_bei(ansicht, pos) {
                resp.on_hover_text("Ziehen versetzt die Beschriftung");
                CursorIcon::Grab
            } else {
                CursorIcon::Default
            };
            ui.ctx().set_cursor_icon(icon);
            let reason = match label {
                "Frei" if alt => "Frei · Alt",
                "Frei" if !self.snap => "Fang aus",
                "Achse" if shift => "Orthogonal",
                "Achse" => "Wandachse",
                "Mitte" => "Mittelpunkt",
                other => other,
            };
            if self.tool != Tool::Select && self.tool != Tool::Pan && can {
                let opening = matches!(self.tool, Tool::Draw(Kind::Door | Kind::Window));
                let typed = self.eingabe_aktiv();
                let input = if typed && opening {
                    self.oeffnung_eingabe(q).map(|v| v.1)
                } else if typed {
                    self.eingabe_punkt(q)
                } else {
                    Ok(q)
                };
                let m = input.as_ref().copied().unwrap_or(q);
                let hint = if typed && self.dist.contains(';') {
                    if self.dist.trim_start().starts_with('=') {
                        "Punkt absolut".to_owned()
                    } else {
                        "Versatz X/Y".to_owned()
                    }
                } else if typed && self.dist.contains('<') {
                    "Länge und Winkel".to_owned()
                } else if typed && !opening {
                    format!("Richtung · {reason}")
                } else {
                    reason.to_owned()
                };
                self.entry.snap_reason = hint.clone();
                if let Some(Ok(items)) = input.is_ok().then(|| self.shapes(m)) {
                    for i in items {
                        if i.a.dist(i.b) > 0.00001 || matches!(i.kind, Kind::Light | Kind::Air) {
                            planbild::ghost(&p, &i, o, scale);
                        }
                    }
                }
                let at = map(m);
                p.circle_filled(at, 5., WHITE);
                p.circle_stroke(at, 5., Stroke::new(1.8_f32, TEAL));
                let t = if input.is_err() {
                    format!("{}   ·   Maß prüfen", self.dist)
                } else if let Some(a) = self.anchor {
                    p.circle_filled(map(a), 4., TEAL);
                    if !self.dist.is_empty() {
                        format!("{}   ·   {hint}   ·   Enter", self.dist)
                    } else if self.tool == Tool::Box {
                        format!(
                            "{:.3} × {:.3} m   ·   {reason}",
                            (m.x - a.x).abs(),
                            (m.y - a.y).abs()
                        )
                        .replace('.', ",")
                    } else {
                        format!(
                            "{:.3} m    {:.1}°   ·   {}",
                            a.dist(m),
                            (m.y - a.y).atan2(m.x - a.x).to_degrees(),
                            reason
                        )
                        .replace('.', ",")
                    }
                } else if !self.dist.is_empty() {
                    format!("{}   ·   {hint}   ·   Enter", self.dist)
                } else if matches!(self.tool, Tool::Draw(Kind::Door | Kind::Window)) {
                    match self.shapes(m) {
                        Ok(v) => format!(
                            "{reason}   ·   Wand {}   ·   {:.0} mm",
                            v[0].host,
                            v[0].a.dist(v[0].b) * 1000.
                        ),
                        Err(_) => "Freie Wandstelle wählen".into(),
                    }
                } else if self.hoehe_vorab() {
                    format!("{reason}   ·   Tab Höhe")
                } else {
                    reason.into()
                };
                // UX-05: Das Höhenfeld steht auch vor dem ersten Punkt.
                if self.zwei_felder() || self.feldnummer() == 2 {
                    let t = match &input {
                        Err(e) if e.chars().count() < 38 => e.clone(),
                        Err(_) => "Maß prüfen".into(),
                        Ok(_) if typed => "Enter setzt   ·   Tab wechselt".into(),
                        Ok(_) if self.anchor.is_none() && self.feldnummer() == 2 => {
                            "Höhe tippen   ·   Enter übernimmt".into()
                        }
                        Ok(_) if opening && self.shapes(m).is_err() => {
                            "Auf eine Wand zeigen".into()
                        }
                        Ok(_) => format!("{reason}   ·   Maß eintippen, Tab"),
                    };
                    self.felder_zeichnen(&p, r, at, m, input.is_err(), &t);
                } else {
                    tag(
                        &p,
                        r,
                        at + vec2(14., 16.),
                        &t,
                        if input.is_ok() { TEAL } else { RED },
                    );
                }
            }
            if let Some(d) = &self.drag {
                self.entry.snap_reason = reason.to_owned();
                match &d.trial {
                    Err(_) => tag(&p, r, pos + vec2(14., 16.), "Ungültige Position", RED),
                    Ok(doc) => {
                        if let Some(i) = find(doc, d.id) {
                            let from = find(&self.doc, d.id).unwrap();
                            let diff = i.a - from.a;
                            let t = if d.grip == 0 {
                                format!("Versatz   {:.3} / {:.3} m", diff.x, diff.y)
                            } else {
                                format!("{:.3} m", i.a.dist(i.b))
                            };
                            tag(
                                &p,
                                r,
                                pos + vec2(14., 16.),
                                &format!("{t}   ·   {reason}").replace('.', ","),
                                TEAL,
                            )
                        }
                    }
                }
            }
        }
    }
    fn accept_opening_width(&mut self) -> bool {
        match crate::einstieg::opening_width(&self.dist) {
            Ok(width) => {
                if self.tool == Tool::Draw(Kind::Door) {
                    self.door = width
                } else {
                    self.window = width
                }
                self.dist.clear();
                self.note(
                    format!(
                        "Breite {:.0} mm. Jetzt die Mitte auf einer Wand wählen.",
                        width * 1000.
                    ),
                    false,
                );
                true
            }
            Err(message) => {
                self.note(message, true);
                false
            }
        }
    }
    pub fn precise(&mut self) {
        if matches!(self.tool, Tool::Draw(Kind::Door | Kind::Window)) {
            if self.masse.zweite.trim().is_empty() {
                self.accept_opening_width();
                return;
            }
            match self.oeffnung_eingabe(self.cursor) {
                Ok((breite, mitte)) => {
                    if self.tool == Tool::Draw(Kind::Door) {
                        self.door = breite
                    } else {
                        self.window = breite
                    }
                    self.place(mitte)
                }
                Err(e) => self.note(e, true),
            }
            return;
        }
        match self.eingabe_punkt(self.cursor) {
            Ok(b) => self.place(b),
            Err(e) => self.note(e, true),
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mass() {
        let a = Pt::new(1., 2.);
        assert_eq!(measure("3,1;-2", Some(a), a).unwrap(), Pt::new(4.1, 0.));
        assert!(measure("4<90", Some(a), a).unwrap().dist(Pt::new(1., 6.)) < 1e-8);
        assert_eq!(measure("=4;2", Some(a), a).unwrap(), Pt::new(4., 2.));
        assert!(measure("NaN", Some(a), a).is_err());
    }

    #[test]
    fn treppe_unten_und_nur_die_oeffnung_oben() {
        let mut doc = crate::beispiel::haus();
        let mut h = crate::gebaeude::House::new(&doc).unwrap();
        h.add(&doc, false).unwrap();
        h.add(&doc, false).unwrap();
        let s = crate::treppe::Stair::sample();
        let kennung = s.kennung();
        let first = (s.at(0) + s.at(1)) * 0.5;
        let (a, b) = s.hole();
        let opening = (a + b) * 0.5;
        h.stairs.push(s);
        let mut book = crate::detail::Book {
            house: Some(h),
            ..Default::default()
        };
        assert_eq!(stair_hit(&book, first), Some(kennung));
        book.house.as_mut().unwrap().switch(&mut doc, 1);
        assert!(doc.items.is_empty());
        assert_eq!(stair_hit(&book, first), None);
        assert_eq!(stair_hit(&book, opening), Some(kennung));
        let plate = &book.house.as_ref().unwrap().levels[1].plate.outline;
        assert_eq!(bounds(&doc, plate), (Pt::new(6., 4.), 12., 8.));
        book.house.as_mut().unwrap().switch(&mut doc, 2);
        assert_eq!(stair_hit(&book, opening), None);
    }
}
