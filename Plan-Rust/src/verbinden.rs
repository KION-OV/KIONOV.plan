//! CAD-03. Achsenschnitt in Modellmetern, Öffnungen bleiben ortsfest.
//! Direkte Eingabe und lokaler Auftrag führen durch dieselbe Vorschau.
use crate::{
    app::*,
    detail::Book,
    detail_ui::button,
    kern::{self, Doc, Item, Kind, Pt},
    lokal::Backend,
};
use eframe::egui::*;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::{
    sync::{mpsc, Arc},
    time::{Duration, Instant},
};

const EPS: f64 = 1e-8;
const ORANGE: Color32 = Color32::from_rgb(188, 82, 29);
const INDIGO: Color32 = Color32::from_rgb(53, 91, 157);

#[derive(Clone, Copy, Debug, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum ShapeKind {
    Corner,
    #[default]
    Tee,
    Cross,
    Unclear,
}
#[derive(Clone, Copy, Debug, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Keep {
    #[default]
    A,
    B,
}
#[derive(Clone, Copy, Debug, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Face {
    #[default]
    Axis,
    Near,
    Far,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Command {
    first: u32,
    second: u32,
    shape: ShapeKind,
    keep_first: Keep,
    keep_second: Keep,
    face: Face,
    run_mm: u32,
}
impl Default for Command {
    fn default() -> Self {
        Self {
            first: 0,
            second: 0,
            shape: ShapeKind::Tee,
            keep_first: Keep::A,
            keep_second: Keep::A,
            face: Face::Axis,
            run_mm: 1000,
        }
    }
}
fn axis(i: &Item) -> bool {
    matches!(i.kind, Kind::Wall | Kind::Line)
}
fn len(i: &Item) -> f64 {
    i.a.dist(i.b)
}
fn unit(i: &Item) -> Pt {
    (i.b - i.a) * (1. / len(i).max(EPS))
}
fn dot(a: Pt, b: Pt) -> f64 {
    a.x * b.x + a.y * b.y
}
fn cross(a: Pt, b: Pt) -> f64 {
    a.x * b.y - a.y * b.x
}
fn perp(p: Pt) -> Pt {
    Pt::new(-p.y, p.x)
}
fn half(i: &Item) -> f64 {
    if i.kind == Kind::Wall {
        i.thick * 0.5
    } else {
        0.
    }
}
fn id(i: &Item) -> String {
    format!(
        "{}-{:02}",
        match i.kind {
            Kind::Wall => "W",
            Kind::Window => "F",
            Kind::Door => "T",
            _ => "L",
        },
        i.id
    )
}
fn number(n: f64) -> String {
    format!("{:.3}", if n.abs() < 0.0005 { 0. } else { n }).replace('.', ",")
}
fn intersection(a: &Item, b: &Item) -> Result<(Pt, f64), String> {
    if a.id == b.id || !axis(a) || !axis(b) {
        return Err("Zwei verschiedene Wände oder Linien wählen.".into());
    }
    let u = unit(a);
    let v = unit(b);
    let sine = cross(u, v);
    if sine.abs() < EPS {
        return Err("Parallele Achsen haben keinen eindeutigen Schnittpunkt.".into());
    }
    let point = a.a + u * (cross(b.a - a.a, v) / sine);
    if !point.x.is_finite() || !point.y.is_finite() || point.x.abs().max(point.y.abs()) > 100000. {
        return Err("Der Schnittpunkt liegt außerhalb des Zeichenbereichs.".into());
    }
    Ok((point, sine.abs()))
}
fn keep_far(i: &Item, p: Pt) -> Keep {
    if i.a.dist(p) >= i.b.dist(p) {
        Keep::A
    } else {
        Keep::B
    }
}
fn ends(i: &Item, k: Keep) -> (Pt, Pt) {
    if k == Keep::A {
        (i.a, i.b)
    } else {
        (i.b, i.a)
    }
}

#[derive(Debug)]
struct Change {
    before: Item,
    after: Item,
    keep: Keep,
}
impl Change {
    fn diff(&self) -> f64 {
        len(&self.after) - len(&self.before)
    }
    fn segment(&self) -> (Pt, Pt) {
        (
            ends(&self.before, self.keep).1,
            ends(&self.after, self.keep).1,
        )
    }
}
#[derive(Debug)]
struct Study {
    changes: Vec<Change>,
    point: Pt,
    openings: Vec<u32>,
    error: Option<String>,
}

// Bei schrägen Achsen ist die Strecke bis zur Wandfläche größer als die
// halbe Wandstärke. Die Projektion erfolgt immer entlang der bearbeiteten Achse.
fn change(i: &Item, k: Keep, p: Pt, face_distance: f64, cmd: Command) -> Result<Change, String> {
    let (fixed, _) = ends(i, k);
    let dir = unit(i) * if k == Keep::A { 1. } else { -1. };
    let station = dot(p - fixed, dir);
    if station < 0.001 - EPS {
        return Err(format!(
            "{} würde entfallen oder die Richtung wechseln. Anderen Haltepunkt wählen.",
            id(i)
        ));
    }
    let extension = match cmd.shape {
        ShapeKind::Corner => 0.,
        ShapeKind::Tee => match cmd.face {
            Face::Axis => 0.,
            Face::Near => -face_distance,
            Face::Far => face_distance,
        },
        ShapeKind::Cross => face_distance + cmd.run_mm as f64 / 1000.,
        ShapeKind::Unclear => return Err("Bitte die gewünschte Verbindung präzisieren.".into()),
    };
    if station + extension < 0.001 - EPS {
        return Err(format!("{} hätte weniger als 1 mm Restlänge.", id(i)));
    }
    if cmd.shape == ShapeKind::Cross && station <= face_distance + EPS {
        return Err(format!(
            "{} reicht auf der gehaltenen Seite nicht über die Gegenwand hinaus.",
            id(i)
        ));
    }
    let mut after = i.clone();
    if !(cmd.shape == ShapeKind::Cross && station + extension < len(i)) {
        let q = p + dir * extension;
        if k == Keep::A {
            after.b = q
        } else {
            after.a = q
        }
    }
    if (len(&after) - len(i)).abs() < EPS {
        after = i.clone()
    }
    Ok(Change {
        before: i.clone(),
        after,
        keep: k,
    })
}
fn cuts_opening(w: &Item, o: &Item, depth: f64) -> bool {
    if w.kind != Kind::Wall || w.id == o.host || o.sill >= w.height - EPS {
        return false;
    }
    let u = unit(w);
    let v = unit(o);
    let n = perp(u);
    let m = perp(v);
    [u, n, v, m].into_iter().all(|q| {
        dot(w.a + w.b - o.a - o.b, q).abs()
            < dot(w.b - w.a, q).abs()
                + dot(o.b - o.a, q).abs()
                + w.thick * dot(n, q).abs()
                + depth * dot(m, q).abs()
                - EPS
    })
}
pub(crate) fn overlap(a: &Item, b: &Item) -> bool {
    if a.id == b.id || a.kind != b.kind {
        return false;
    }
    let u = unit(a);
    if cross(u, unit(b)).abs() > EPS
        || cross(u, b.a - a.a).abs() > (half(a) + half(b) - EPS).max(EPS)
    {
        return false;
    }
    let x = dot(b.a - a.a, u);
    let y = dot(b.b - a.a, u);
    x.min(y) < len(a) - EPS && x.max(y) > EPS
}
impl Command {
    fn pair<'a>(&self, d: &'a Doc) -> Result<(&'a Item, &'a Item), String> {
        let get = |v| {
            find(d, v)
                .filter(|i| axis(i))
                .ok_or_else(|| "Wand oder Linie im Plan wählen.".to_string())
        };
        Ok((get(self.first)?, get(self.second)?))
    }
    fn suggested_sides(&mut self, d: &Doc) {
        if let Ok((a, b)) = self.pair(d) {
            if let Ok((p, _)) = intersection(a, b) {
                self.keep_first = keep_far(a, p);
                self.keep_second = keep_far(b, p);
            }
        }
    }
    fn study(self, d: &Doc) -> Result<Study, String> {
        let (a, b) = self.pair(d)?;
        let (point, sine) = intersection(a, b)?;
        if self.shape != ShapeKind::Tee && self.face != Face::Axis {
            return Err("Eine Wandfläche lässt sich für einen T-Anschluss wählen.".into());
        }
        if self.shape == ShapeKind::Tee {
            let t = dot(point - b.a, unit(b));
            if t < -EPS || t > len(b) + EPS {
                return Err(format!(
                    "Schnittpunkt außerhalb von {}. Für beide Enden die Ecke wählen.",
                    id(b)
                ));
            }
            if self.face != Face::Axis && b.kind != Kind::Wall {
                return Err("Eine Linie hat nur eine Achse.".into());
            }
        }
        if !(1..=100_000).contains(&self.run_mm) {
            return Err("Überstand zwischen 1 und 100 000 mm wählen.".into());
        }
        let mut changes = vec![change(a, self.keep_first, point, half(b) / sine, self)?];
        if self.shape != ShapeKind::Tee {
            changes.push(change(b, self.keep_second, point, half(a) / sine, self)?);
        }
        let mut openings = vec![];
        let mut error = None;
        let depths = d
            .items
            .iter()
            .filter(|i| i.kind == Kind::Wall)
            .map(|w| (w.id, w.thick))
            .collect::<std::collections::HashMap<_, _>>();
        for o in d.items.iter().filter(|i| i.kind.is_opening()) {
            let depth = depths.get(&o.host).copied().unwrap_or(o.thick);
            let mut involved = o.host == a.id || o.host == b.id;
            for c in &changes {
                if o.host == c.after.id {
                    let u = unit(&c.after);
                    if [o.a, o.b].into_iter().any(|q| {
                        let v = dot(q - c.after.a, u);
                        v < -EPS || v > len(&c.after) + EPS
                    }) {
                        error.get_or_insert_with(|| {
                            format!(
                                "{} würde aus {} herausragen. Die Öffnung bleibt an ihrem Ort.",
                                id(o),
                                id(&c.after)
                            )
                        });
                    }
                } else if cuts_opening(&c.after, o, depth) && !cuts_opening(&c.before, o, depth) {
                    involved = true;
                    error.get_or_insert_with(|| {
                        format!("{} schneidet die Öffnung {}.", id(&c.after), id(o))
                    });
                }
            }
            if involved {
                openings.push(o.id)
            }
        }
        for c in &changes {
            if let Some(other) = d
                .items
                .iter()
                .find(|i| overlap(&c.after, i) && !overlap(&c.before, i))
            {
                error.get_or_insert_with(|| {
                    format!("{} würde {} überlagern.", id(&c.after), id(other))
                });
            }
        }
        if changes.iter().all(|c| c.diff().abs() < EPS) {
            error.get_or_insert("Der Anschluss hat bereits diese Geometrie.".into());
        }
        Ok(Study {
            changes,
            point,
            openings,
            error,
        })
    }
}
impl Study {
    fn result(&self, p: &Plan, d: &Doc) -> Result<Doc, String> {
        if let Some(e) = &self.error {
            return Err(e.clone());
        }
        let mut next = d.clone();
        // Ein Schnitt verändert ausschließlich den gewählten Endpunkt.
        // Die Weltkoordinaten, Kennungen und Anschläge der Öffnungen bleiben fest.
        for c in &self.changes {
            let item = next
                .items
                .iter_mut()
                .find(|i| i.id == c.before.id)
                .ok_or("Das Element fehlt.")?;
            if item != &c.before {
                return Err("Auswahl inzwischen geändert.".into());
            }
            *item = c.after.clone();
        }
        kern::validate(&next)?;
        let next = p.checked_plan(next)?;
        for &oid in &self.openings {
            let opening = find(&next, oid).ok_or("Eine Öffnung fehlt.")?;
            if Some(opening) != find(d, oid) {
                return Err("Die Öffnung hat sich verschoben.".into());
            }
            crate::korrektur::details(&next, &p.book, opening)?;
        }
        Ok(next)
    }
}

type Reply = Result<(Arc<Backend>, String), String>;
struct Job {
    rx: mpsc::Receiver<Reply>,
    before: Command,
    text: String,
}
#[derive(Default)]
pub struct Join {
    pub open: bool,
    cmd: Command,
    second: bool,
    base: Option<(Doc, Book)>,
    request: String,
    error: String,
    proposal: Option<Command>,
    job: Option<Job>,
}
fn initial(d: &Doc) -> Doc {
    if !d.items.is_empty() {
        return d.clone();
    }
    // Beim leeren Plan sind dies temporäre Arbeitsachsen. Erst die Freigabe
    // schreibt beide Wände und den Anschluss als einen gemeinsamen Schritt.
    Doc {
        items: vec![
            Item {
                id: 1,
                a: Pt::new(0., 3.),
                b: Pt::new(6., 3.),
                thick: 0.24,
                ..Item::default()
            },
            Item {
                id: 2,
                a: Pt::new(4., 0.),
                b: Pt::new(4., 2.),
                thick: 0.36,
                ..Item::default()
            },
        ],
    }
}
impl Join {
    fn check(&self, p: &Plan) -> Result<(), String> {
        if p.proposal.is_some()
            || p.job.is_some()
            || !self
                .base
                .as_ref()
                .is_some_and(|(d, b)| d == &p.doc && b == &p.book)
        {
            return Err("Plan inzwischen geändert. Anschluss neu öffnen.".into());
        }
        Ok(())
    }
    fn accept(&mut self, p: &Plan, raw: &str, locked: bool) -> Result<(), String> {
        self.check(p)?;
        let c: Command =
            serde_json::from_str(raw.trim()).map_err(|_| "Ungültiger Anschlussbefehl.")?;
        if locked && (self.cmd.first, self.cmd.second) != (c.first, c.second) {
            return Err("Die KI darf keine anderen Bauteile wählen.".into());
        }
        let d = p.join_source();
        c.study(&d)?.result(p, &d)?;
        self.cmd = c;
        self.error.clear();
        self.proposal = Some(c);
        Ok(())
    }
}
impl Plan {
    fn join_source(&self) -> Doc {
        let mut d = initial(&self.doc);
        if self.doc.items.is_empty() {
            if let Some(h) = &self.book.house {
                h.unique(&mut d);
            }
        }
        d
    }
    pub fn open_join(&mut self) {
        if self.proposal.is_some() || self.job.is_some() || self.group.previewing() {
            self.note("Zuerst den offenen Vorschlag abschließen.", false);
            return;
        }
        let d = self.join_source();
        let first = self.sel.and_then(|id| find(&d, id)).map(|i| {
            if i.kind.is_opening() {
                i.host
            } else {
                i.id
            }
        });
        let mut ids = self
            .highlighted()
            .into_iter()
            .filter(|&id| find(&d, id).is_some_and(axis))
            .collect::<Vec<_>>();
        if let Some(id) = first.filter(|&k| find(&d, k).is_some_and(axis)) {
            ids.insert(0, id)
        }
        let mut cmd = Command::default();
        if self.doc.items.is_empty() {
            cmd.shape = ShapeKind::Corner;
        }
        cmd.first = ids
            .first()
            .copied()
            .or_else(|| d.items.iter().find(|i| axis(i)).map(|i| i.id))
            .unwrap_or(0);
        cmd.second = ids.iter().copied().find(|&id| id != cmd.first).unwrap_or(0);
        if cmd.second == 0 {
            let mut fallback = 0;
            for i in d.items.iter().filter(|i| axis(i)).take(256) {
                if cmd.first == i.id {
                    continue;
                }
                if fallback == 0 {
                    fallback = i.id
                }
                cmd.second = i.id;
                cmd.suggested_sides(&d);
                if cmd.study(&d).is_ok_and(|s| s.error.is_none()) {
                    fallback = i.id;
                    break;
                }
            }
            cmd.second = fallback;
        }
        cmd.suggested_sides(&d);
        *self.join = Join {
            open: true,
            cmd,
            second: true,
            base: Some((self.doc.clone(), self.book.clone())),
            ..Default::default()
        };
    }
    pub fn review_join(&mut self, raw: &str) -> Result<(), String> {
        let locked = self.join.open;
        if !locked {
            self.open_join();
        }
        let mut join = std::mem::take(&mut self.join);
        let result = join.accept(self, raw, locked);
        if let Err(e) = &result {
            join.error = e.clone();
            join.proposal = None;
        }
        self.join = join;
        result
    }
    fn finish_join(&mut self, j: &Join) -> Result<(), String> {
        j.check(self)?;
        if !j.error.is_empty() {
            return Err(j.error.clone());
        }
        let d = self.join_source();
        let next = j.cmd.study(&d)?.result(self, &d)?;
        self.commit(next);
        self.tool(Tool::Select);
        self.select(Some(j.cmd.first));
        self.out.local = None;
        self.out.last_folder.clear();
        self.fit = true;
        self.note(
            "Anschluss übernommen. Strg+Z nimmt die Änderung zurück.",
            false,
        );
        Ok(())
    }
}

// Der lokale Agent darf nur die Geometrieoptionen für das gewählte Paar
// vorschlagen. Schnittpunkt, Öffnungen und Freigabe bleiben beim Zeichenkern.
fn ask(
    previous: Option<Arc<Backend>>,
    cmd: Command,
    objects: serde_json::Value,
    text: String,
) -> Reply {
    let server = match previous {
        Some(s) => s,
        None => Arc::new(Backend::launch()?),
    };
    let (port, mut model) = server.connection();
    let until = Instant::now() + Duration::from_secs(200);
    if model.is_empty() {
        model = crate::agent::http(port, None, until)?["data"][0]["id"]
            .as_str()
            .ok_or("Kein lokales Modell.")?
            .to_owned()
    }
    let schema = json!({"type":"object","properties":{
        "first":{"type":"integer","enum":[cmd.first]},"second":{"type":"integer","enum":[cmd.second]},
        "shape":{"type":"string","enum":["tee","corner","cross","unclear"]},
        "keep_first":{"type":"string","enum":["a","b"]},"keep_second":{"type":"string","enum":["a","b"]},
        "face":{"type":"string","enum":["axis","near","far"]},"run_mm":{"type":"integer","minimum":1,"maximum":100000}
        },"required":["first","second","shape","keep_first","keep_second","face","run_mm"],"additionalProperties":false});
    let system="Du wählst die Parameter eines einzelnen Anschlusses. IDs first und second sowie deren Reihenfolge sind fest. keep_first und keep_second sind die stehen bleibenden Endpunkte a oder b. Für T-Trimmung oder Verlängerung des ersten Bauteils bis zum zweiten wähle tee. face axis ist die Achse, near die zugewandte Wandfläche, far die abgewandte. Für eine gemeinsame L-Ecke beider Bauteile wähle corner. Für beidseitiges Durchführen wähle cross mit Mindestüberstand run_mm in mm. Für corner und cross ist face axis. Unveränderte Felder aus der Vorgabe übernehmen. Bei unklarer Aufgabe oder anderen Operationen wähle unclear. Gib nur JSON aus.";
    let content = json!({"vorgabe":cmd,"bauteile_meter":objects,"auftrag":text});
    let body = json!({"model":model,"temperature":0.0,"max_tokens":200,"stream":false,"response_format":{"type":"json_schema","json_schema":{"name":"Anschluss","strict":true,"schema":schema}},"messages":[{"role":"system","content":system},{"role":"user","content":content.to_string()}]});
    let raw = crate::agent::http(port, Some(&body), until)?["choices"][0]["message"]["content"]
        .as_str()
        .ok_or("Keine lokale Antwort.")?
        .to_owned();
    Ok((server, raw))
}
impl Join {
    fn send(&mut self, p: &Plan, c: &Context, d: &Doc) -> Result<(), String> {
        self.check(p)?;
        let pair = self.cmd.pair(d)?;
        if self.request.trim().is_empty() {
            return Err("Einen Anschluss beschreiben.".into());
        }
        if p.ng.busy.is_some() || p.st.job.is_some() || p.out.job.is_some() {
            return Err("Das lokale Modell ist gerade beschäftigt.".into());
        }
        if p.server.is_none() && !crate::lokal::available() {
            return Err(
                "Kein lokales Modell. Der Anschluss kann manuell bearbeitet werden.".into(),
            );
        }
        let (tx, rx) = mpsc::channel();
        let before = self.cmd;
        let objects = json!([pair.0, pair.1]);
        let context = c.clone();
        let text = self.request.clone();
        let backend = p.server.clone();
        self.job = Some(Job {
            rx,
            before,
            text: text.clone(),
        });
        self.error.clear();
        std::thread::spawn(move || {
            let _ = tx.send(ask(backend, before, objects, text));
            context.request_repaint();
        });
        Ok(())
    }
    fn choose(&mut self, d: &Doc, target: u32, k: Keep) {
        if self.second {
            self.cmd.second = target
        } else {
            self.cmd.first = target
        }
        self.cmd.suggested_sides(d);
        if self.second {
            self.cmd.keep_second = k
        } else {
            self.cmd.keep_first = k
        }
        if find(d, self.cmd.second).is_some_and(|i| i.kind == Kind::Line) {
            self.cmd.face = Face::Axis
        }
        self.second = !self.second;
    }
}

fn extent(d: &Doc, study: Option<&Study>) -> (Pt, Vec2) {
    let mut lo = Pt::new(f64::INFINITY, f64::INFINITY);
    let mut hi = Pt::new(f64::NEG_INFINITY, f64::NEG_INFINITY);
    let mut add = |q: Pt| {
        lo.x = lo.x.min(q.x);
        lo.y = lo.y.min(q.y);
        hi.x = hi.x.max(q.x);
        hi.y = hi.y.max(q.y)
    };
    for i in d.items.iter().filter(|i| axis(i)) {
        add(i.a);
        add(i.b)
    }
    if let Some(s) = study {
        for i in &s.changes {
            add(i.after.a);
            add(i.after.b);
        }
        add(s.point);
    }
    if !lo.x.is_finite() {
        return (Pt::default(), vec2(4., 3.));
    }
    (
        (lo + hi) * 0.5,
        vec2((hi.x - lo.x).max(0.5) as f32, (hi.y - lo.y).max(0.5) as f32),
    )
}
fn drawing(ui: &mut Ui, d: &Doc, j: &mut Join, s: Option<&Study>, height: f32) {
    let (r, mouse) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click());
    let p = ui.painter_at(r);
    p.rect_filled(r, 7, PAPER);
    let inner = r.shrink2(vec2(42., 54.));
    let (center, span) = extent(d, s);
    let k = (inner.width() / span.x)
        .min(inner.height() / span.y)
        .max(0.0001);
    let origin = inner.center() - vec2(center.x as f32, center.y as f32) * k;
    let at = |q: Pt| origin + vec2(q.x as f32, q.y as f32) * k;
    let mut shown = Doc {
        items: d
            .items
            .iter()
            .filter(|i| axis(i) || i.kind.is_opening())
            .cloned()
            .collect(),
    };
    if let Some(study) = s.filter(|s| s.error.is_none()) {
        for c in &study.changes {
            if let Some(i) = shown.items.iter_mut().find(|i| i.id == c.before.id) {
                *i = c.after.clone()
            }
        }
    }
    crate::planbild::draw(
        &p,
        &shown,
        origin,
        k,
        None,
        &[j.cmd.first, j.cmd.second],
        None,
    );
    let pointer = mouse.hover_pos().or_else(|| mouse.interact_pointer_pos());
    let mut best = None;
    let mut distance = f32::INFINITY;
    if let Some(q) = pointer {
        for i in d.items.iter().filter(|i| axis(i)) {
            let a = at(i.a);
            let v = at(i.b) - a;
            let along = ((q - a).dot(v) / v.length_sq().max(0.000001)).clamp(0., 1.);
            let diff = (a + v * along).distance(q);
            if diff < distance && diff <= 9. + half(i) as f32 * k {
                distance = diff;
                best = Some((i.id, if along <= 0.5 { Keep::A } else { Keep::B }));
            }
        }
    }
    let line = |a, b, w, ink| {
        p.line_segment([a, b], Stroke::new(w, ink));
    };
    if let Some((id, _)) = best {
        let i = find(d, id).unwrap();
        line(at(i.a), at(i.b), 3_f32, AQUA);
    }
    if let Some(study) = s {
        for c in &study.changes {
            let (old, new) = c.segment();
            if c.diff().abs() < EPS {
                continue;
            }
            let (a, b) = (at(old), at(new));
            let color = if c.diff() < 0. { ORANGE } else { TEAL };
            line(
                a,
                b,
                (2. * half(&c.after) as f32 * k).max(5.),
                color.gamma_multiply(0.23),
            );
            if c.diff() < 0. {
                p.extend(Shape::dashed_line(
                    &[a, b],
                    Stroke::new(2.6_f32, ORANGE),
                    6.,
                    4.,
                ));
            } else {
                line(a, b, 3_f32, AQUA);
            }
            p.circle(a, 3., WHITE, Stroke::new(1.7_f32, color));
        }
        for oid in &study.openings {
            if let Some(i) = find(d, *oid) {
                let center = at((i.a + i.b) * 0.5);
                let tint = if study.error.is_some() { RED } else { INDIGO };
                p.circle(center, 4.2, WHITE, Stroke::new(1.9_f32, tint));
            }
        }
        let q = at(study.point);
        p.circle(q, 6., WHITE, Stroke::new(1.8_f32, INK));
        for v in [Vec2::X, Vec2::Y] {
            line(q - 10. * v, q + 10. * v, 1.3_f32, INK)
        }
    }
    for (n, item, keep) in [
        (1, j.cmd.first, j.cmd.keep_first),
        (2, j.cmd.second, j.cmd.keep_second),
    ] {
        let Some(i) = find(d, item) else { continue };
        let color = if n == 1 { TEAL } else { INDIGO };
        for (pt, dir, label, side) in [
            (i.a, unit(i) * -1., "A", Keep::A),
            (i.b, unit(i), "B", Keep::B),
        ] {
            let q = at(pt) + vec2(dir.x as f32, dir.y as f32) * 18.;
            let mark = Rect::from_center_size(q, vec2(26., 18.));
            let fixed = keep == side && (n == 1 || j.cmd.shape != ShapeKind::Tee);
            p.rect_filled(mark, 4, if fixed { color } else { WHITE });
            p.rect_stroke(mark, 4, Stroke::new(1_f32, color), StrokeKind::Inside);
            p.text(
                q,
                Align2::CENTER_CENTER,
                format!("{n}{label}"),
                sem(11.),
                if fixed { WHITE } else { color },
            );
            if pointer.is_some_and(|q| mark.contains(q)) {
                best = Some((i.id, side))
            }
        }
    }
    let caption = if j.second {
        "2. Bauteil im Plan wählen"
    } else {
        "1. Bauteil im Plan wählen"
    };
    p.text(
        r.left_top() + vec2(12., 15.),
        Align2::LEFT_CENTER,
        caption,
        sem(12.),
        if j.second { INDIGO } else { TEAL },
    );
    if let Some(study) = s {
        p.text(
            r.right_top() + vec2(-12., 15.),
            Align2::RIGHT_CENTER,
            format!(
                "S   {} / {} m",
                number(study.point.x),
                number(study.point.y)
            ),
            sem(11.5),
            SUB,
        );
    }
    for (x, color, title) in [
        (15., TEAL, "Verlängerung"),
        (135., ORANGE, "Entfällt"),
        (224., INDIGO, "Öffnungen"),
    ] {
        let a = r.left_bottom() + vec2(x, -15.);
        if color == INDIGO {
            p.circle(a + vec2(5., 0.), 3.8, WHITE, Stroke::new(1.6_f32, color));
        } else {
            line(a, a + vec2(12., 0.), 3_f32, color)
        }
        p.text(
            a + vec2(19., 0.),
            Align2::LEFT_CENTER,
            title,
            FontId::proportional(11.5),
            SUB,
        );
    }
    if let Some((item, side)) = best {
        if mouse.clicked() {
            if item == j.cmd.first {
                j.cmd.keep_first = side;
                j.second = true
            } else if item == j.cmd.second {
                j.cmd.keep_second = side;
                j.second = false
            } else {
                j.choose(d, item, side)
            }
        }
        mouse.on_hover_cursor(CursorIcon::PointingHand);
    }
}

fn settings(ui: &mut Ui, d: &Doc, j: &mut Join) -> Result<Study, String> {
    ui.spacing_mut().item_spacing = vec2(5., 5.);
    ui.horizontal(|ui| {
        for (k, t) in [
            (ShapeKind::Corner, "L · Ecke"),
            (ShapeKind::Tee, "T · Stoß"),
            (ShapeKind::Cross, "X · Kreuz"),
        ] {
            if ui.selectable_value(&mut j.cmd.shape, k, t).changed() {
                j.cmd.face = Face::Axis
            }
        }
    });
    for (second, num) in [(false, 1), (true, 2)] {
        let current = if second { j.cmd.second } else { j.cmd.first };
        let desc = |i: &Item| {
            if i.kind == Kind::Wall {
                format!("{}   ·   {:.0} mm", id(i), 1000. * i.thick)
            } else {
                id(i)
            }
        };
        ui.horizontal(|ui| {
            if ui
                .selectable_label(second == j.second, format!("{num}. Bauteil"))
                .on_hover_text("Anschließend im Plan anklicken")
                .clicked()
            {
                j.second = second
            }
            let label = find(d, current)
                .map(desc)
                .unwrap_or_else(|| "Wählen".into());
            ComboBox::from_id_salt(("bauteil", second))
                .width(ui.available_width() - 3.)
                .selected_text(label)
                .show_ui(ui, |ui| {
                    for i in d.items.iter().filter(|i| axis(i)) {
                        if ui.selectable_label(current == i.id, desc(i)).clicked() {
                            if second {
                                j.cmd.second = i.id
                            } else {
                                j.cmd.first = i.id
                            }
                            j.cmd.suggested_sides(d);
                            if second && i.kind == Kind::Line {
                                j.cmd.face = Face::Axis;
                            }
                            j.second = !second;
                        }
                    }
                });
        });
        if !second || j.cmd.shape != ShapeKind::Tee {
            let keep = if second {
                &mut j.cmd.keep_second
            } else {
                &mut j.cmd.keep_first
            };
            ui.horizontal(|ui| {
                ui.label(txt("Halten"));
                ui.selectable_value(keep, Keep::A, format!("{num}A"));
                ui.selectable_value(keep, Keep::B, format!("{num}B"));
            });
        }
    }
    ui.horizontal(|ui| {
        if ui
            .small_button("Tauschen")
            .on_hover_text("Reihenfolge tauschen")
            .clicked()
        {
            std::mem::swap(&mut j.cmd.first, &mut j.cmd.second);
            std::mem::swap(&mut j.cmd.keep_first, &mut j.cmd.keep_second);
            j.cmd.face = Face::Axis;
        }
        if ui.small_button("Seiten automatisch").clicked() {
            j.cmd.suggested_sides(d);
        }
    });
    ui.separator();
    match j.cmd.shape {
        ShapeKind::Tee => {
            ui.label(txt("Bauteil 1 endet an Bauteil 2"));
            let wall = find(d, j.cmd.second).is_some_and(|i| i.kind == Kind::Wall);
            ui.horizontal(|ui| {
                ui.add_enabled_ui(wall, |ui| {
                    ui.selectable_value(&mut j.cmd.face, Face::Near, "Vorne")
                });
                ui.selectable_value(&mut j.cmd.face, Face::Axis, "Achse");
                ui.add_enabled_ui(wall, |ui| {
                    ui.selectable_value(&mut j.cmd.face, Face::Far, "Hinten")
                });
            });
        }
        ShapeKind::Cross => {
            ui.label(txt("Mindestüberstand ab gegenüberliegender Fläche"));
            ui.add(
                DragValue::new(&mut j.cmd.run_mm)
                    .speed(5.)
                    .range(1..=100000)
                    .suffix(" mm"),
            );
        }
        _ => {
            ui.label(txt(
                "Beide Achsen enden im Schnittpunkt. Die markierten Enden bleiben stehen.",
            ));
        }
    }
    let study = j.cmd.study(d);
    if let Ok(study) = &study {
        ui.separator();
        for c in &study.changes {
            ui.horizontal(|ui| {
                ui.label(bold(id(&c.before), 12.5));
                ui.label(txt(format!(
                    "{} → {} m",
                    number(len(&c.before)),
                    number(len(&c.after))
                )));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        bold(format!("{:+.3} m", c.diff()).replace('.', ","), 12.)
                            .color(if c.diff() < 0. { ORANGE } else { TEAL }),
                    );
                });
            });
        }
        let openings = study
            .openings
            .iter()
            .filter_map(|&oid| find(d, oid))
            .map(id)
            .collect::<Vec<_>>()
            .join(", ");
        ui.label(txt(if openings.is_empty() {
            "Keine Öffnungen am Anschluss".into()
        } else {
            format!("Öffnungen   {openings}")
        }));
    }
    if j.proposal.is_some() {
        let label = if j.proposal == Some(j.cmd) {
            "Lokaler Vorschlag"
        } else {
            "Von Hand angepasst"
        };
        ui.label(bold(label, 12.).color(TEAL));
        ui.collapsing("Ursprünglicher Befehl", |ui| {
            ui.monospace(serde_json::to_string_pretty(&j.proposal).unwrap_or_default());
        });
    }
    study
}
impl Plan {
    fn join_poll(&mut self, c: &Context) {
        let Some(job) = self.join.job.as_ref() else {
            return;
        };
        let response = match job.rx.try_recv() {
            Err(mpsc::TryRecvError::Empty) => {
                c.request_repaint_after(Duration::from_millis(180));
                return;
            }
            Err(_) => Err("Lokaler Auftrag wurde unterbrochen.".into()),
            Ok(reply) => reply,
        };
        let job = self.join.job.take().unwrap();
        let result = response.and_then(|(server, raw)| {
            self.server = Some(server);
            if self.join.cmd != job.before || self.join.request != job.text {
                return Err("Auswahl oder Maße inzwischen geändert. Vorschlag verworfen.".into());
            }
            self.review_join(&raw)
        });
        if let Err(e) = result {
            self.join.error = e
        }
    }
    pub fn join_ui(&mut self, c: &Context) {
        self.join_poll(c);
        let mut j = std::mem::take(&mut self.join);
        let screen = c.screen_rect();
        let width = (screen.width() - 110.).clamp(700., 1150.);
        let height = (screen.height() - 100.).clamp(380., 690.);
        let d = self.join_source();
        let mut close = false;
        let mut commit = false;
        let panel = Frame::new()
            .fill(WHITE)
            .inner_margin(16)
            .corner_radius(14)
            .stroke(Stroke::new(1.0_f32, EDGE));
        let resp = Modal::new(Id::new("achsenschnitt"))
            .frame(panel)
            .show(c, |ui| {
                ui.set_width(width);
                ui.spacing_mut().item_spacing = vec2(6., 5.);
                ui.horizontal(|ui| {
                    ui.label(bold("Trimmen und verbinden", 20.));
                    ui.label(txt(if self.doc.items.is_empty() {
                        "Zwei neue Wände zur Vorschau"
                    } else {
                        "Bauteile oder Haltepunkte im Plan anklicken"
                    }));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button("Schließen").clicked() {
                            close = true
                        }
                    });
                });
                ui.separator();
                let body_height = height - 113.;
                let (r, _) = ui.allocate_exact_size(vec2(width, body_height), Sense::hover());
                let side = Rect::from_min_max(pos2(r.right() - 288., r.top()), r.max);
                let area = Rect::from_min_max(r.min, pos2(side.left() - 16., r.bottom()));
                let mut opts = ui.new_child(UiBuilder::new().id_salt("optionen").max_rect(side));
                let before = j.cmd;
                let study = ScrollArea::vertical()
                    .id_salt("regler")
                    .max_height(body_height)
                    .show(&mut opts, |ui| settings(ui, &d, &mut j))
                    .inner;
                let mut left = ui.new_child(UiBuilder::new().id_salt("darstellung").max_rect(area));
                let drawn = j.cmd;
                drawing(
                    &mut left,
                    &d,
                    &mut j,
                    study.as_ref().ok(),
                    body_height - 69.,
                );
                if before != j.cmd {
                    j.error.clear();
                }
                left.horizontal(|ui| {
                    ui.label(bold("Lokale KI", 12.5));
                    if ui.small_button("Beispiel").clicked() {
                        j.request = "Verbinde beide Bauteile zur L-Ecke. Halte jeweils A.".into();
                    }
                    if !j.error.is_empty() {
                        if ui.small_button("Manuell fortfahren").clicked() {
                            j.error.clear();
                            j.proposal = None;
                        }
                    }
                });
                left.horizontal(|ui| {
                    let waiting = j.job.is_some();
                    ui.add_sized(
                        vec2(ui.available_width() - 113., 30.),
                        TextEdit::singleline(&mut j.request)
                            .hint_text("Anschluss für dieses Paar beschreiben …"),
                    );
                    if waiting {
                        if ui.button("Abbrechen").clicked() {
                            j.job = None;
                            j.error = "Auftrag verworfen.".into();
                        }
                    } else if ui.button("Vorschlagen").clicked() {
                        if let Err(e) = j.send(self, c, &d) {
                            j.error = e
                        }
                    }
                });
                if drawn != j.cmd {
                    c.request_repaint()
                }
                let result = j
                    .check(self)
                    .and_then(|_| study.and_then(|s| s.result(self, &d)));
                ui.separator();
                ui.horizontal(|ui| {
                    ui.allocate_ui_with_layout(
                        vec2(width - 305., 37.),
                        Layout::top_down(Align::Min),
                        |ui| {
                            if j.job.is_some() {
                                ui.label(txt("Der lokale Agent berechnet einen Vorschlag …"));
                            } else if !j.error.is_empty() {
                                ui.add(Label::new(bold(&j.error, 13.).color(RED)).truncate())
                                    .on_hover_text(&j.error);
                                ui.label(txt("Erneut versuchen oder manuell fortfahren."));
                            } else if let Err(e) = &result {
                                ui.add(Label::new(bold(e, 13.).color(RED)).truncate())
                                    .on_hover_text(e);
                                ui.label(txt("Der Grundriss bleibt unverändert."));
                            } else {
                                ui.label(bold("Anschluss geprüft", 13.).color(TEAL));
                                ui.label(txt(if self.doc.items.is_empty() {
                                    "Erst bei Übernahme werden zwei Wände angelegt."
                                } else {
                                    "Öffnungen bleiben ortsfest. Strg+Z nimmt den Schritt zurück."
                                }));
                            }
                        },
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add_enabled_ui(
                                result.is_ok()
                                    && j.error.is_empty()
                                    && j.job.is_none()
                                    && drawn == j.cmd,
                                |ui| button(ui, 159., "Übernehmen", true),
                            )
                            .inner
                            .clicked()
                        {
                            commit = true
                        }
                        if button(ui, 119., "Verwerfen", false).clicked() {
                            close = true
                        }
                    });
                });
            });
        if commit {
            match self.finish_join(&j) {
                Ok(()) => return,
                Err(e) => j.error = e,
            }
        }
        if !close && !resp.should_close() {
            self.join = j
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plan(d: &Doc) -> Plan {
        kern::validate(d).unwrap();
        let mut p = Plan::new(&Context::default());
        p.replace(d.clone(), "Anschlussprobe");
        p
    }

    fn near(a: Pt, b: Pt) {
        assert!(a.dist(b) < 1e-8, "{a:?} statt {b:?}");
    }

    // Jede Zeichnung hat eine Öffnung in jeder der beiden Wände. Die Endpunkte
    // werden absichtlich unterschiedlich herum erfasst. Erwartete Abstände
    // ergeben sich aus 240 und 360 mm Wandstärke und dem 3-4-5-Dreieck.
    fn probe(shape: ShapeKind, face: Face, ix: usize) {
        let s = Pt::new(4., 3.);
        let (u, v, sin) = [
            (Pt::new(1., 0.), Pt::new(0., 1.), 1.),
            (Pt::new(0., 1.), Pt::new(-1., 0.), 1.),
            (Pt::new(1., 0.), Pt::new(0.6, 0.8), 0.8),
            (Pt::new(0.8, 0.6), Pt::new(0., 1.), 0.8),
        ][ix];
        let reverse = ix % 2 != 0;
        let keep_first = if reverse { Keep::B } else { Keep::A };
        let keep_second = if ix < 2 { Keep::A } else { Keep::B };
        let fixed1 = s - u * 4.;
        let fixed2 = s - v * 4.;
        let end1 = if reverse || shape == ShapeKind::Cross {
            s - u
        } else {
            s + u
        };
        let end2 = if shape == ShapeKind::Tee {
            s + v * 2.
        } else if reverse && shape == ShapeKind::Corner {
            s + v
        } else {
            s - v
        };
        let wall = |id, fixed, end, keep, thick| Item {
            id,
            thick,
            a: if keep == Keep::A { fixed } else { end },
            b: if keep == Keep::A { end } else { fixed },
            ..Default::default()
        };
        let d = Doc {
            items: vec![
                wall(1, fixed1, end1, keep_first, 0.24),
                wall(2, fixed2, end2, keep_second, 0.36),
                Item {
                    back_swing: false,
                    id: 3,
                    kind: Kind::Window,
                    host: 1,
                    a: s - u * 3.4,
                    b: s - u * 2.4,
                    thick: 0.24,
                    sill: 0.9,
                    height: 1.5,
                },
                Item {
                    back_swing: false,
                    id: 4,
                    kind: Kind::Door,
                    host: 2,
                    a: s - v * 3.4,
                    b: s - v * 2.4,
                    thick: 0.36,
                    sill: 0.,
                    height: 2.1,
                },
            ],
        };
        let cmd = Command {
            first: 1,
            second: 2,
            shape,
            face,
            keep_first,
            keep_second,
            run_mm: 600,
        };
        let mut p = plan(&d);
        let study = cmd.study(&d).unwrap();
        near(study.point, s);
        assert_eq!(study.openings, [3, 4]);
        let manual = study.result(&p, &d).unwrap();
        let extend = match shape {
            ShapeKind::Corner => 0.,
            ShapeKind::Tee => match face {
                Face::Near => -0.18 / sin,
                Face::Far => 0.18 / sin,
                Face::Axis => 0.,
            },
            ShapeKind::Cross => 0.18 / sin + 0.6,
            _ => unreachable!(),
        };
        let target2 = match shape {
            ShapeKind::Corner => s,
            ShapeKind::Tee => end2,
            ShapeKind::Cross => s + v * (0.12 / sin + 0.6),
            _ => unreachable!(),
        };
        let x = ends(&manual.items[0], keep_first);
        let y = ends(&manual.items[1], keep_second);
        near(x.0, fixed1);
        near(y.0, fixed2);
        near(x.1, s + u * extend);
        near(y.1, target2);
        assert_eq!(&manual.items[2..], &d.items[2..]);
        assert!(manual.items.iter().all(|i| len(i) >= 0.001));
        kern::validate(&manual).unwrap();

        // Der strukturierte Befehl erzeugt erst eine Vorschau. Die Freigabe
        // führt genau zu derselben Zeichnung wie die manuellen Parameter.
        p.review_join(&serde_json::to_string(&cmd).unwrap())
            .unwrap();
        assert_eq!(p.doc, d);
        let j = std::mem::take(&mut p.join);
        assert_eq!(j.proposal, Some(cmd));
        p.finish_join(&j).unwrap();
        assert_eq!(p.doc, manual);
        p.history(false);
        assert_eq!(p.doc, d);
        p.history(true);
        assert_eq!(p.doc, manual);
    }
    macro_rules! fall {
        ($name:ident, $shape:ident, $face:ident, $ix:expr) => {
            #[test]
            fn $name() {
                probe(ShapeKind::$shape, Face::$face, $ix);
            }
        };
    }
    fall!(l_waagrecht, Corner, Axis, 0);
    fall!(l_senkrecht, Corner, Axis, 1);
    fall!(l_zweite_wand_schraeg, Corner, Axis, 2);
    fall!(l_erste_wand_schraeg, Corner, Axis, 3);
    fall!(t_achse, Tee, Axis, 0);
    fall!(t_vorderseite, Tee, Near, 1);
    fall!(t_schraeg_rueckseite, Tee, Far, 2);
    fall!(t_schraeg_vorderseite, Tee, Near, 3);
    fall!(x_waagrecht, Cross, Axis, 0);
    fall!(x_senkrecht, Cross, Axis, 1);
    fall!(x_zweite_wand_schraeg, Cross, Axis, 2);
    fall!(x_erste_wand_schraeg, Cross, Axis, 3);

    #[test]
    fn dialog_per_maus_bei_kleiner_und_grosser_ansicht() {
        for size in [vec2(1024., 620.), vec2(1440., 900.)] {
            let ctx = Context::default();
            let mut p = Plan::new(&ctx);
            p.replace(Doc::default(), "Anschlussprobe");
            let mut time = 0.;
            let mut run = |p: &mut Plan, events: Vec<Event>| {
                time += 1. / 30.;
                ctx.run(
                    RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                        time: Some(time),
                        focused: true,
                        events,
                        ..Default::default()
                    },
                    |c| {
                        if p.join.open {
                            p.join_ui(c)
                        }
                    },
                )
            };
            let mut click = |p: &mut Plan, label: &str| {
                for _ in 0..3 {
                    run(p, vec![]);
                }
                let out = run(p, vec![]);
                let pos = out
                    .shapes
                    .iter()
                    .find_map(|cs| {
                        let Shape::Text(t) = &cs.shape else {
                            return None;
                        };
                        let center = t.pos + t.galley.size() * 0.5;
                        (t.galley.text() == label && cs.clip_rect.contains(center))
                            .then_some(center)
                    })
                    .unwrap_or_else(|| panic!("{label} fehlt bei {size:?}"));
                run(p, vec![Event::PointerMoved(pos)]);
                for pressed in [true, false] {
                    run(
                        p,
                        vec![Event::PointerButton {
                            pos,
                            button: PointerButton::Primary,
                            pressed,
                            modifiers: Modifiers::NONE,
                        }],
                    );
                }
            };
            p.open_join();
            click(&mut p, "Verwerfen");
            assert!(!p.join.open);
            assert!(p.doc.items.is_empty());
            p.open_join();
            click(&mut p, "X · Kreuz");
            assert_eq!(p.join.cmd.shape, ShapeKind::Cross);
            assert!(p.doc.items.is_empty());
            click(&mut p, "Übernehmen");
            assert!(!p.join.open);
            assert_eq!(p.doc.items.len(), 2);
            near(p.doc.items[1].b, Pt::new(4., 4.12));
            p.history(false);
            assert!(p.doc.items.is_empty());
        }
    }

    #[test]
    fn leerer_plan_erst_bei_freigabe() {
        let mut p = plan(&Doc::default());
        p.open_join();
        assert!(p.join.open);
        assert!(p.doc.items.is_empty());
        *p.join = Join::default();
        assert!(p.doc.items.is_empty());
        p.open_join();
        let j = std::mem::take(&mut p.join);
        p.finish_join(&j).unwrap();
        assert_eq!(p.doc.items.len(), 2);
        near(p.doc.items[0].b, Pt::new(4., 3.));
        near(p.doc.items[1].b, Pt::new(4., 3.));
        p.history(false);
        assert!(p.doc.items.is_empty());
    }
    #[test]
    fn haus_am_hof_befehl_gebunden_und_vor_freigabe_neu_geprueft() {
        let d = crate::beispiel::haus();
        let mut p = plan(&d);
        let raw = r#"{"first":9,"second":8,"shape":"corner","keep_first":"a","keep_second":"a","face":"axis","run_mm":1000}"#;
        p.review_join(raw).unwrap();
        assert!(p
            .review_join(&raw.replace("\"first\":9", "\"first\":10"))
            .is_err());
        assert!(p
            .review_join(&raw.replace("\"run_mm\":", "\"delete\":1,\"run_mm\":"))
            .is_err());
        assert_eq!(p.doc, d);
        let rejected = std::mem::take(&mut p.join);
        assert!(p.finish_join(&rejected).is_err());
        assert_eq!(p.doc, d);
        p.review_join(raw).unwrap();
        let j = std::mem::take(&mut p.join);
        p.doc.items[8].height = 3.1;
        assert!(p.finish_join(&j).is_err());
        p.doc = d.clone();
        p.finish_join(&j).unwrap();
        near(find(&p.doc, 9).unwrap().b, Pt::new(5.6, 4.75));
        near(find(&p.doc, 8).unwrap().b, Pt::new(5.6, 4.75));
        assert_eq!(&d.items[12..], &p.doc.items[12..]);
    }
    #[test]
    fn keine_verlorene_oder_geschnittene_oeffnung() {
        for start in [4.5, 3.5] {
            let mut d = initial(&Doc::default());
            d.items.push(Item {
                back_swing: false,
                id: 3,
                kind: Kind::Window,
                host: 1,
                a: Pt::new(start, 3.),
                b: Pt::new(start + 1., 3.),
                thick: 0.24,
                sill: 0.9,
                height: 1.5,
            });
            let mut p = plan(&d);
            p.open_join();
            let mut j = std::mem::take(&mut p.join);
            j.cmd.shape = if start > 4. {
                ShapeKind::Corner
            } else {
                ShapeKind::Cross
            };
            let study = j.cmd.study(&d).unwrap();
            assert_eq!(study.openings, [3]);
            assert!(study.error.unwrap().contains("F-03"));
            assert!(p.finish_join(&j).is_err());
            assert_eq!(p.doc, d);
        }
    }
    #[test]
    fn linien_nullkante_parallel_und_eindeutige_ecke() {
        let mut d = initial(&Doc::default());
        for i in &mut d.items {
            i.kind = Kind::Line;
        }
        let c = Command {
            first: 1,
            second: 2,
            shape: ShapeKind::Corner,
            ..Default::default()
        };
        let next = c.study(&d).unwrap().result(&plan(&d), &d).unwrap();
        near(next.items[0].b, next.items[1].b);
        d.items[1].a.x = 0.;
        d.items[1].b.x = 0.;
        assert!(c.study(&d).is_err());
        d.items[1].b = Pt::new(4., 0.);
        assert!(c.study(&d).is_err());
    }
}
