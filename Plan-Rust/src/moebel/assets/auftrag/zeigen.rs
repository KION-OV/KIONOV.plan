//! Lokaler Zeigebezug aus dem Grundriss oder dem Schnittpunkt mit einer
//! sichtbaren 3D-Möbelfläche. Der Bildschirmort allein ist kein Modellpunkt.
use super::*;
#[cfg(test)]
#[test]
fn schrank_zeigen_zahlen_und_bezug() {
    let a = "Questo armadio, quattro ripiani e tre cassetti in basso.";
    let b = "Questo armadio, 4 ripiani e 3 cassetti in basso.";
    assert!(super::fast_command([a.into(), b.into(), b.into()], true));
    for (old, new) in [
        ("4", "5"),
        ("3", "4"),
        ("in basso", "in alto"),
        ("Questo armadio", "Questa libreria"),
        ("4", "non 4"),
    ] {
        let changed = b.replace(old, new);
        assert!(!super::fast_command(
            [a.into(), changed.clone(), changed.clone()],
            true
        ));
        assert!(!super::fast_command([a.into(), b.into(), changed], true));
    }
}
#[cfg(test)]
#[test]
fn schrank_breite_gedrehte_spalte_und_trennwand() -> R<()> {
    let c = eframe::egui::Context::default();
    let mut p = Box::new(Plan::new(&c));
    p.cabinet_perspective(false)?;
    let mut f = p.furnishing.cabinet.focus.as_ref().unwrap().piece.clone();
    f.angle = 1.27;
    f.asset.as_mut().unwrap().bays[1].fixed_mm = Some(480);
    for (offset, slot) in [
        (-0.260, Some(0)),
        (-0.251, None),
        (-0.239, Some(1)),
        (0.239, Some(1)),
        (0.251, None),
        (0.260, Some(2)),
    ] {
        assert_eq!(f.column_at(f.centre + f.axis() * offset), slot);
    }
    Ok(())
}
#[cfg(test)]
#[test]
fn schrank_zeigen_drehung_trennwand_und_konflikt() -> R<()> {
    let c = eframe::egui::Context::default();
    let mut p = Box::new(Plan::new(&c));
    p.cabinet_case(false)?;
    let (slot, a, other) = p.twin_cabinets();
    let ix = p.book.index();
    let mut f = p.book.volumes.furniture[slot].clone();
    f.angle = 1.27;
    f.asset.as_mut().unwrap().bays[0].weight = 350;
    assert_eq!(f.column_at(f.centre), Some(0));
    assert_eq!(
        f.column_at(f.centre + f.axis() * (f.size[0] * 0.4)),
        Some(2)
    );
    assert_eq!(f.column_at(f.centre - f.axis() * (f.size[0] * 0.499)), None);
    let mut trail = Trail::default();
    let start = Instant::now();
    trail.sample(start, Some((&p.book, ix, a)));
    let pick = trail.resolve(start, &[0]).unwrap();
    assert!(trail.resolve(start, &[220]).is_none());
    trail.sample(
        start + Duration::from_millis(44),
        Some((&p.book, ix, other)),
    );
    assert!(trail.resolve(start, &[0]).is_none());
    let line = "Dieser Schrank, vier Regalböden";
    let Some(Task::Astra(target)) = p.cabinet_task_at(line, true, Some(pick.clone())) else {
        panic!()
    };
    let payload = target.payload();
    assert!(
        !payload.contains("Schlafen")
            && !payload.contains(&pick.piece.id)
            && !payload.contains("dieser")
    );
    let no_change = |task: Option<Task>| assert!(matches!(task, Some(Task::Done(Err(_)))));
    p.select_cabinet_column(other, false).unwrap();
    no_change(p.cabinet_task(line, true));
    no_change(p.cabinet_task("In dieser Spalte vier Regalböden", false));
    for bad in [
        "Dieses Regal vier Regalböden",
        "Dieser Schrank Spalte 12 vier Regalböden",
        "Dieser Schrank im OG vier Regalböden",
        "Dieser Schrank nicht vier Regalböden",
    ] {
        no_change(p.cabinet_task_at(bad, true, Some(pick.clone())));
    }
    p.book.volumes.furniture[slot].size[2] -= 0.1;
    no_change(p.cabinet_task_at(line, true, Some(pick)));
    assert!(target.valid(&p).is_err());
    assert!(p.cabinet_step().is_none());
    Ok(())
}
use crate::app::TEAL;
use eframe::egui::{vec2, Align2, FontId};
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Pick {
    piece: Arc<Piece>,
    column: Option<usize>,
    row: Option<(bool, u8)>,
}
impl Pick {
    pub(crate) fn surface(piece: &Piece, at: Pt) -> Self {
        Self {
            piece: Arc::new(piece.clone()),
            column: piece.column_at(at),
            row: None,
        }
    }
    // Nur ein eindeutiger sichtbarer Mesh-Treffer trägt eine Teiladresse.
    // Ein Grundriss oder eine bündige Kante hat keine Höheninformation.
    pub(crate) fn mesh(piece: &Piece, at: Pt, first: usize, last: usize) -> Self {
        let mut pick = Self::surface(piece, at);
        if let Some(column) = pick.column {
            let mut end = 0;
            for part in piece.solids(None) {
                end += part.face_count();
                if first < end {
                    if last < end {
                        if let Some((_, drawer, n)) = part.row.filter(|(i, _, _)| *i == column) {
                            pick.row = Some((drawer, n));
                        }
                    }
                    break;
                }
            }
        }
        pick
    }
}
#[derive(Default)]
pub(crate) struct Trail(VecDeque<(Instant, Option<Pick>)>);

impl Piece {
    // Gleicher lichter Querschnitt wie im 3D-Korpus, auch bei
    // unterschiedlichen Breiten und gedrehten Schränken.
    fn bays_at(&self, mut visit: impl FnMut(usize, f64, f64)) {
        let Some(a) = self.asset.as_ref() else { return };
        let [w, d, h] = self.size.map(|v| v * 1000.);
        let (_, t, _, _) = a.inside(w, d, h);
        let Ok(widths) = a.widths(w, t) else { return };
        let mut x = t;
        for (i, width) in widths.iter().take(a.bays.len()).enumerate() {
            let end = x + width;
            visit(i, x / w, end / w);
            x = end + t;
        }
    }
    fn column_at(&self, point: Pt) -> Option<usize> {
        let x = 0.5 + dot(self.axis(), point - self.centre) / self.size[0];
        let mut found = None;
        self.bays_at(|i, left, right| {
            if x > left && x < right {
                found = Some(i)
            }
        });
        found
    }
}
fn hit(book: &Book, ix: usize, point: Pt) -> Option<&Piece> {
    if book.volumes.furniture.is_empty() {
        return None;
    }
    let level = book.identity.part("storey", ix);
    let mut hits = book
        .volumes
        .furniture
        .iter()
        .filter(|p| p.level == level && p.hit(point));
    let found = hits.next()?;
    (hits.next().is_none() && found.library_item()).then_some(found)
}
impl Trail {
    pub(crate) fn sample(&mut self, time: Instant, plan: Option<(&Book, usize, Pt)>) {
        let pick = plan.and_then(|(book, ix, pt)| {
            let f = hit(book, ix, pt)?;
            let previous = self
                .0
                .back()
                .and_then(|(_, p)| p.as_ref())
                .filter(|p| p.piece.as_ref() == f);
            let piece = previous.map_or_else(|| Arc::new(f.clone()), |p| Arc::clone(&p.piece));
            Some(Pick {
                piece,
                column: f.column_at(pt),
                row: None,
            })
        });
        self.record(time, pick);
    }
    pub(crate) fn record(&mut self, time: Instant, pick: Option<Pick>) {
        if self.0.back().is_some_and(|(at, p)| {
            time.saturating_duration_since(*at) < Duration::from_millis(25) && p == &pick
        }) {
            return;
        }
        self.0.push_back((time, pick));
        while self.0.len() > 3600
            || self.0.front().is_some_and(|(at, _)| {
                time.saturating_duration_since(*at) > Duration::from_secs(90)
            })
        {
            self.0.pop_front();
        }
    }
    pub(crate) fn resolve(&self, start: Instant, marks: &[u32]) -> Option<Pick> {
        let [ms] = marks else { return None };
        let time = start.checked_add(Duration::from_millis(u64::from(*ms)))?;
        let distance = |at: Instant| time.max(at).duration_since(time.min(at));
        let (at, pick) = self.0.iter().min_by_key(|(at, _)| distance(*at))?;
        let limit = distance(*at) + Duration::from_millis(60);
        if distance(*at) >= Duration::from_millis(220)
            || self
                .0
                .iter()
                .any(|(t, p)| distance(*t) <= limit && p != pick)
        {
            return None;
        }
        pick.clone()
    }
    pub(crate) fn label(&self, it: bool) -> Option<String> {
        let (at, p) = self.0.back()?;
        let p = p.as_ref()?;
        if at.elapsed() >= Duration::from_millis(220) {
            return None;
        }
        let mut label = format!("↖ {}", p.piece.name());
        if let Some(i) = p.column {
            label += &format!(" · {} {}", tr(it, "Spalte", "Colonna"), i + 1);
        }
        if let Some((drawer, n)) = p.row {
            let title = if drawer {
                tr(it, "Schublade", "Cassetto")
            } else {
                tr(it, "Boden", "Ripiano")
            };
            label += &format!(" · {title} {n}");
        }
        Some(label)
    }
}

pub(super) fn prefix(line: &str) -> Option<(bool, &str, &str)> {
    let line = line
        .strip_prefix("bitte ")
        .or_else(|| line.strip_prefix("per favore "))
        .unwrap_or(line);
    let (a, b) = line.split_once(' ')?;
    // Verben vor dem Zeigewort nur mit eindeutigem Teil und vollständigem Auftrag.
    if matches!(
        a,
        "entferne"
            | "lösche"
            | "kopiere"
            | "dupliziere"
            | "elimina"
            | "rimuovi"
            | "copia"
            | "duplica"
    ) {
        let (article, rest) = b.split_once(' ')?;
        let (part, tail) = rest.split_once(' ').unwrap_or((rest, ""));
        let it = match (article, part) {
            ("diese", "schublade") | ("diesen", "regalboden" | "fachboden") => false,
            ("questo", "cassetto" | "ripiano") => true,
            _ => return None,
        };
        let action = match (it, a, tail) {
            (false, "entferne" | "lösche", "") => "entfernen",
            (true, "elimina" | "rimuovi", "") => "elimina",
            (false, "kopiere" | "dupliziere", "nach oben") => "darüber kopieren",
            (false, "kopiere" | "dupliziere", "nach unten") => "darunter kopieren",
            (true, "copia" | "duplica", "sopra") => "copia sopra",
            (true, "copia" | "duplica", "sotto") => "copia sotto",
            _ => return None,
        };
        return Some((it, part, action));
    }
    let (kind, rest) = b.split_once(' ').unwrap_or((b, ""));
    let it = match (a, kind) {
        (
            "dieser" | "diesen" | "diesem",
            "schrank" | "kleiderschrank" | "sessel" | "stuhl" | "hocker" | "tisch" | "schreibtisch"
            | "couchtisch",
        )
        | (
            "dieses" | "diesem",
            "regal" | "bücherregal" | "möbel" | "sideboard" | "sofa" | "bett",
        )
        | ("diese" | "dieser", "kommode" | "bank") => false,
        ("diese" | "dieser", "schublade") | ("dieser" | "diesen", "regalboden" | "fachboden") => {
            false
        }
        ("questo", "cassetto" | "ripiano") => true,
        (
            "questo",
            "armadio" | "mobile" | "divano" | "tavolo" | "letto" | "sgabello" | "tavolino",
        )
        | ("questa", "cassettiera" | "libreria" | "poltrona" | "sedia" | "panca" | "scrivania") => {
            true
        }
        _ => return None,
    };
    Some((it, kind, rest))
}
pub(crate) fn pointed(text: &str) -> bool {
    let s = sprache::normal(text.trim().trim_end_matches(['.', '!', '?']));
    prefix(stellplatz::verb(&s).1).is_some()
}
pub(super) fn address(p: &Plan, line: &str, pick: Option<Pick>) -> Option<R<Target>> {
    let (it, kind, rest) = prefix(line)?;
    let missed = || {
        tr(
            it,
            "Beim Sprechen eindeutig auf das Möbel oder die Spalte zeigen.",
            "Indica il mobile o la colonna mentre parli.",
        )
        .to_owned()
    };
    Some((|| {
        let pick = pick.ok_or_else(missed)?;
        let piece = pick.piece.as_ref();
        if matches!(
            kind,
            "schublade" | "cassetto" | "regalboden" | "fachboden" | "ripiano"
        ) {
            let (drawer, n) = pick.row.ok_or_else(missed)?;
            if drawer != matches!(kind, "schublade" | "cassetto") {
                return Err(missed());
            }
            let column = pick.column.ok_or_else(missed)?;
            let room = sprache::room(p, piece).ok_or_else(|| conflict(it))?;
            let instruction = format!("{kind} {n} {rest}");
            if einzel::parse(
                &instruction,
                &piece.asset.as_ref().ok_or_else(missed)?.bays[column],
            )
            .is_none()
            {
                return Err(error(it));
            }
            return Ok(Target {
                piece: piece.clone(),
                room,
                column,
                it,
                instruction,
            });
        }
        if !sprache::matches_kind(piece, kind) {
            return Err(missed());
        }
        let variant = (!it)
            .then(|| {
                rest.strip_prefix("schalte ")
                    .or_else(|| rest.strip_prefix("kalte "))
            })
            .flatten();
        let (column, command) = if let Some(action) = rest
            .strip_prefix(if it { "colonna " } else { "spalte " })
            .or(variant)
        {
            let (n, command) = action.split_once(' ').unwrap_or((action, ""));
            (
                usize::from(
                    sprache::num(n)
                        .and_then(|n| n.checked_sub(1))
                        .ok_or_else(missed)?,
                ),
                command,
            )
        } else {
            (
                if piece.has_bays() {
                    pick.column.ok_or_else(missed)?
                } else {
                    0
                },
                rest,
            )
        };
        let bays = &piece.asset.as_ref().unwrap().bays;
        if column >= bays.len().max(1)
            || (bays.is_empty() && command != rest)
            || (variant.is_some() && sprache::local(command, &bays[column]).is_none())
            || command.split_whitespace().any(|s| {
                matches!(
                    s,
                    "schalte"
                        | "kalte"
                        | "spalte"
                        | "colonna"
                        | "eg"
                        | "og"
                        | "erdgeschoss"
                        | "obergeschoss"
                        | "piano"
                        | "schrank"
                        | "armadio"
                )
            })
        {
            return Err(missed());
        }
        let room = sprache::room(p, piece).ok_or_else(|| conflict(it))?;
        Ok(Target {
            piece: piece.clone(),
            room,
            it,
            column,
            instruction: command.into(),
        })
    })())
}
impl Plan {
    pub(crate) fn cabinet_perspective(&mut self, it: bool) -> R<()> {
        self.cabinet_case(it)?;
        self.clear_cabinet_example();
        self.single_plan();
        self.perspective = true;
        self.view.overview();
        self.view.single = true;
        self.bau.cap = false;
        self.bau.gap = 0.;
        let f = self
            .book
            .volumes
            .furniture
            .iter()
            .find(|f| {
                f.family == Family::Wardrobe
                    && f.has_bays()
                    && f.ix(&self.book) == Some(self.book.index())
                    && sprache::room(self, f).is_some_and(|s| s.contains("Schlafen 1"))
            })
            .ok_or("Schrank in Schlafen 1 fehlt.")?;
        self.view.yaw = -f.angle as f32;
        self.view.pitch = 0.90;
        self.view.target = Some(crate::raum::Target {
            point: f.centre + normal(f.axis()) * (f.size[1] * 0.47),
            height: (f.offset + 0.55 * f.size[2]) as f32,
            span: 4.7,
            part: 1.,
        });
        let pick = Pick::surface(f, f.centre);
        self.select_cabinet_pick(Some(pick), it)
            .ok_or("Spalte fehlt.")?;
        Ok(())
    }
    pub(crate) fn cabinet_focus_name(&self) -> Option<String> {
        let focus = self.furnishing.cabinet.focus.as_ref()?;
        let f = &focus.piece;
        if self.view.single && f.ix(&self.book) != Some(self.book.index()) {
            return None;
        }
        self.book
            .volumes
            .furniture
            .contains(f)
            .then(|| focus.name())
    }
    pub(crate) fn furniture_without_bays(&self) -> bool {
        self.furnishing
            .cabinet
            .focus
            .as_ref()
            .is_some_and(|t| !t.piece.has_bays())
    }
    pub(crate) fn view_drawer(&mut self, n: u8) -> Option<()> {
        let target = self.furnishing.cabinet.focus.as_ref()?;
        let f = &target.piece;
        let panel = f
            .solids(None)
            .into_iter()
            .find(|p| p.row == Some((target.column, true, n)))?;
        let [l, _, bottom, r, front, top] = panel.bounds;
        self.view.yaw = -f.angle as f32;
        self.view.pitch = 0.82;
        self.view.target = Some(crate::raum::Target {
            point: f.centre
                + f.axis() * ((l + r) * 0.0005 - f.size[0] * 0.5)
                + normal(f.axis()) * (front * 0.001 - f.size[1] * 0.5),
            height: (f.offset + (bottom + top) * 0.0005) as f32,
            span: 1.55,
            part: 1.,
        });
        Some(())
    }
    pub(crate) fn view_furniture_position(&mut self) -> Option<()> {
        let f = &self.furnishing.cabinet.focus.as_ref()?.piece;
        self.view.yaw = -f.angle as f32;
        self.view.pitch = 1.05;
        self.view.target = Some(crate::raum::Target {
            point: f.centre,
            height: (f.offset + 0.5 * f.size[2]) as f32,
            span: (f.size[0].max(f.size[1]) * 3.6) as f32,
            part: 1.,
        });
        Some(())
    }
    #[cfg(test)]
    pub(crate) fn drawer_pick(&self, n: u8) -> Option<Pick> {
        let target = self.furnishing.cabinet.focus.as_ref()?;
        let f = &target.piece;
        let mut first = 0;
        for part in f.solids(None) {
            if part.row == Some((target.column, true, n)) {
                let [l, _, _, r, y, _] = part.bounds;
                let at = f.centre
                    + f.axis() * ((l + r) * 0.0005 - f.size[0] * 0.5)
                    + normal(f.axis()) * (y * 0.001 - f.size[1] * 0.5);
                return Some(Pick::mesh(f, at, first, first));
            }
            first += part.face_count();
        }
        None
    }
    #[cfg(test)]
    pub(crate) fn twin_cabinets(&mut self) -> (usize, Pt, Pt) {
        let ix = self.book.index();
        let slot = self
            .book
            .volumes
            .furniture
            .iter()
            .position(|f| {
                f.ix(&self.book) == Some(ix) && f.family == Family::Wardrobe && f.has_bays()
            })
            .unwrap();
        let f = &mut self.book.volumes.furniture[slot];
        let offset = f.axis() * (f.size[0] * 0.26);
        f.size[0] *= 0.46;
        f.automatic = false;
        let mut other = f.clone();
        other.id = crate::baukoerper::uid();
        other.centre = other.centre + offset;
        f.centre = f.centre - offset;
        let result = (slot, f.centre, other.centre);
        self.book.volumes.furniture.push(other);
        result
    }
    pub(crate) fn select_cabinet_column(&mut self, point: Pt, it: bool) -> Option<String> {
        let pick = hit(&self.book, self.book.index(), point).map(|p| Pick::surface(p, point));
        self.select_cabinet_pick(pick, it)
    }
    pub(crate) fn select_cabinet_pick(&mut self, pick: Option<Pick>, it: bool) -> Option<String> {
        self.furnishing.cabinet.focus = None;
        let pick = pick?;
        let f = pick.piece.as_ref();
        if !self.book.volumes.furniture.contains(f) {
            return None;
        }
        if !f.library_item() {
            return None;
        }
        let column = if f.has_bays() { pick.column? } else { 0 };
        let room = sprache::room(self, f)?;
        let target = Target {
            piece: f.clone(),
            column,
            room,
            it,
            instruction: String::new(),
        };
        let name = target.name();
        let m = &mut self.furnishing.cabinet;
        if !m
            .editor
            .as_mut()
            .is_some_and(|e| e.select_row(&target, pick.row))
        {
            m.editor = pick
                .row
                .map(|row| Box::new(eigenschaften::Editor::for_row(target.clone(), row)));
        }
        self.furnishing.cabinet.focus = Some(target);
        Some(name)
    }
    pub(crate) fn draw_cabinet_focus(&self, p: &Painter, ix: usize, o: Pos2, k: f32) {
        if !self.talking() {
            return;
        }
        let Some(focus) = &self.furnishing.cabinet.focus else {
            return;
        };
        let f = &focus.piece;
        if f.level != self.book.identity.part("storey", ix)
            || !self.book.volumes.furniture.contains(f)
        {
            return;
        }
        if !f.has_bays() {
            let ring = f.ring().map(|pt| o + vec2(pt.x as f32, pt.y as f32) * k);
            p.add(Shape::convex_polygon(
                ring.to_vec(),
                TEAL.gamma_multiply(0.13),
                Stroke::new(1.8_f32, TEAL),
            ));
            p.line_segment([ring[2], ring[3]], Stroke::new(4_f32, TEAL));
            return;
        }
        f.opening_lines(focus.column, |points| {
            let path = points
                .into_iter()
                .map(|pt| o + vec2(pt.x as f32, pt.y as f32) * k)
                .collect();
            p.add(Shape::line(path, Stroke::new(1.5_f32, TEAL)));
        });
        f.bays_at(|i, l, r| {
            if i != focus.column {
                return;
            }
            let ring = f
                .rect([l, 0., r, 1.])
                .map(|pt| o + vec2(pt.x as f32, pt.y as f32) * k);
            let center = ring[0].lerp(ring[2], 0.5);
            p.add(Shape::convex_polygon(
                ring.to_vec(),
                TEAL.gamma_multiply(0.13),
                Stroke::new(1.8_f32, TEAL),
            ));
            if ring[0].distance(ring[1]) >= 19. && ring[0].distance(ring[3]) >= 19. {
                p.circle_filled(center, 9., TEAL);
                p.text(
                    center,
                    Align2::CENTER_CENTER,
                    (i + 1).to_string(),
                    FontId::proportional(12.),
                    Color32::WHITE,
                );
            }
        });
    }
}
