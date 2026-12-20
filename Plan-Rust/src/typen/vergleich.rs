//! Die Modellprüfung hat die Lage auf der Achse, Intervalle und Höhen
//! bereits geprüft. Die zusätzliche Prüfung betrachtet Laibung und Aufbau.
//! Ein Baum über die umschließenden Rechtecke verhindert einen Suchlauf
//! über alle Wände für jedes einzelne geänderte Fenster.
use super::*;
use crate::detail::Spec;
#[derive(Clone, Copy)]
struct Bounds([f64; 4]);
impl Bounds {
    fn new(i: &Item, t: f64) -> Self {
        let r = t * 0.5;
        Self([
            i.a.x.min(i.b.x) - r,
            i.a.y.min(i.b.y) - r,
            i.a.x.max(i.b.x) + r,
            i.a.y.max(i.b.y) + r,
        ])
    }
    fn join(self, other: Self) -> Self {
        let [a, b, c, d] = self.0;
        let [x, y, z, t] = other.0;
        Self([a.min(x), b.min(y), c.max(z), d.max(t)])
    }
    fn hits(self, other: Self) -> bool {
        let [a, b, c, d] = self.0;
        let [x, y, z, t] = other.0;
        a <= z && x <= c && b <= t && y <= d
    }
}
enum Cell<'a> {
    Set(Vec<(&'a Item, Bounds)>),
    Split(Box<Node<'a>>, Box<Node<'a>>),
}
struct Node<'a> {
    area: Bounds,
    cell: Cell<'a>,
}
impl<'a> Node<'a> {
    fn new(values: &mut [(&'a Item, Bounds)]) -> Self {
        let area = values
            .iter()
            .map(|t| t.1)
            .reduce(Bounds::join)
            .expect("mindestens eine Wand");
        let cell = if values.len() <= 12 {
            Cell::Set(values.to_vec())
        } else {
            let [x, y, z, t] = area.0;
            let k = usize::from(t - y > z - x);
            let half = values.len() / 2;
            let center = |b: Bounds| b.0[k] + b.0[k + 2];
            values.select_nth_unstable_by(half, |a, b| {
                center(a.1)
                    .total_cmp(&center(b.1))
                    .then_with(|| a.0.id.cmp(&b.0.id))
            });
            let (left, right) = values.split_at_mut(half);
            Cell::Split(Box::new(Self::new(left)), Box::new(Self::new(right)))
        };
        Self { area, cell }
    }
    fn conflict(
        &self,
        bb: Bounds,
        i: &Item,
        depth: f64,
        relevant: bool,
        changed: &BTreeSet<u32>,
    ) -> Option<u32> {
        if !self.area.hits(bb) {
            return None;
        }
        match &self.cell {
            Cell::Set(rows) => rows.iter().find_map(|&(w, rect)| {
                (w.id != i.host
                    && (relevant || changed.contains(&w.id))
                    && rect.hits(bb)
                    && serie::crosses(i, w, depth))
                .then_some(w.id)
            }),
            Cell::Split(a, b) => a
                .conflict(bb, i, depth, relevant, changed)
                .or_else(|| b.conflict(bb, i, depth, relevant, changed)),
        }
    }
}
pub(super) fn level(d: &Doc, b: &Book, ix: usize, changed: &BTreeSet<u32>) -> Result<(), String> {
    if changed.is_empty() || !d.items.iter().any(|i| changed.contains(&i.id)) {
        return Ok(());
    }
    let mut objects = Vec::new();
    let mut walls = rustc_hash::FxHashMap::default();
    let mut affected = BTreeSet::new();
    for i in &d.items {
        if i.kind == Kind::Wall {
            objects.push((i, Bounds::new(i, i.thick)));
            walls.insert(i.id, i);
        }
        if changed.contains(&i.id) {
            affected.insert(if i.kind.is_opening() { i.host } else { i.id });
        }
    }
    if objects.is_empty() {
        return Ok(());
    }
    let index = Node::new(&mut objects);
    let mut specs = rustc_hash::FxHashMap::default();
    for w in d
        .items
        .iter()
        .filter(|w| w.kind == Kind::Wall && affected.contains(&w.id))
    {
        let mut s = b
            .walls
            .get(&w.id)
            .cloned()
            .unwrap_or_else(|| Spec::for_wall((w.thick * 1000.) as f32));
        if let Some(h) = &b.house {
            h.levels[ix].plate.spec(&mut s)
        }
        if b.walls.contains_key(&w.id) {
            if (s.total() as f64 - w.thick * 1000.).abs() > 0.01 {
                return Err(format!("{} · W-{:02} hat einen eigenen Schichtaufbau. Dicke lokal behalten oder zuerst im Detail ändern.",b.level_name(ix),w.id));
            }
            s.dimensions((w.height * 1000.) as f32, None)
                .map_err(|why| format!("{} · W-{:02} · {why}", b.level_name(ix), w.id))?
        }
        specs.insert(w.id, s);
    }
    for i in d.items.iter().filter(|i| i.kind.is_opening()) {
        let w = walls.get(&i.host).ok_or("Bezugswand fehlt.")?;
        let test = changed.contains(&i.host) || changed.contains(&i.id);
        let pos = || format!("{} · {}", b.level_name(ix), code(i.kind, i.id));
        if let Some(other) = index.conflict(Bounds::new(i, w.thick), i, w.thick, test, changed) {
            return Err(format!("{} · Laibung schneidet Wand W-{other:02}.", pos()));
        }
        if i.kind == Kind::Window
            && (test || affected.contains(&w.id) && b.windows.contains_key(&i.id))
        {
            let mut s = specs
                .get(&w.id)
                .cloned()
                .ok_or("Aufbau der Bezugswand fehlt.")?;
            if let Some(own) = b.windows.get(&i.id) {
                s.window_from(own)
            }
            s.dimensions(
                (w.height * 1000.) as f32,
                Some(((i.a.dist(i.b) * 1000.) as f32, (i.height * 1000.) as f32)),
            )
            .map_err(|why| format!("{} · {why}", pos()))?
        }
    }
    Ok(())
}
