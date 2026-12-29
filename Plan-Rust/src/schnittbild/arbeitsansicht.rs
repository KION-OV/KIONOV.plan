//! Treffer entstehen beim Schneiden, im selben Bezug wie die sichtbaren Körper.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Pick {
    Item(u32),
    Network(u32),
    /// Nummer der Treppe im Geschosspaar (BIM-27).
    Stair(u32),
    Plate,
    Roof,
}

#[derive(Default)]
pub(crate) struct ModelView {
    pub size: [f32; 2],
    // Schnittmitte, Fertigfußboden und Seitenmaßstab je Geschoss.
    pub planes: Vec<[f32; 3]>,
    pub targets: Vec<(usize, Pick, [f32; 2], [f32; 2])>,
    /// PLN-14: geschnittene Schichten in Blatteinheiten.
    pub zellen: Vec<super::zellen::Zelle>,
}
impl ModelView {
    pub(super) fn add(&mut self, level: usize, target: Pick, a: [f32; 2], b: [f32; 2]) {
        if (b[0] - a[0]).abs() > 0.0001 && (b[1] - a[1]).abs() > 0.0001 {
            self.targets.push((level, target, a, b));
        }
    }
    pub(super) fn walls(
        &mut self,
        level: usize,
        v: &Page,
        p: &Profil,
        items: &Elements,
        formen: &wandform::Formen,
    ) {
        if self.planes.len() <= level {
            self.planes.resize(level + 1, [0.; 3]);
        }
        self.planes[level] = [v.x(p.len * 0.5), v.ff, v.k];
        for part in &p.parts {
            let Some(w) = items.get(&part.wall) else {
                continue;
            };
            if formen.get(w.id).is_some() {
                continue;
            }
            let mut add = |id, bottom, top| {
                self.add(
                    level,
                    Pick::Item(id),
                    [v.x(part.x0), v.y(top)],
                    [v.x(part.x1), v.y(bottom)],
                )
            };
            if let Some(o) = part.opening.and_then(|id| items.get(&id)) {
                add(w.id, 0., o.sill);
                add(o.id, o.sill, o.sill + o.height);
                add(w.id, o.sill + o.height, w.height);
            } else {
                add(w.id, 0., w.height);
            }
        }
        // BIM-46: Trefferflächen folgen Bogen, Neigung und Oberkante.
        for form in formen.alle() {
            for (id, x, h) in wandform::ziele(form, p) {
                self.add(level, Pick::Item(id), [v.x(x[0]), v.y(h[1])], [v.x(x[1]), v.y(h[0])]);
            }
        }
    }
}
pub(crate) fn working(
    doc: &Doc,
    book: &Book,
    p: &Profil,
    selected: Option<u32>,
    compact: bool,
    mut cache: Option<&mut Prepared>,
) -> (Bild, Vec<Treffer>, ModelView) {
    let mut view = ModelView::default();
    let (b, hits) = match book
        .house
        .as_ref()
        .filter(|h| compact && h.active < h.levels.len())
    {
        Some(h) => {
            if let Some(data) = cache.as_deref_mut() {
                data.prepare(doc, book, h);
            }
            stack(doc, book, p, None, h, false, Some(&mut view), cache.as_deref(), true)
        }
        None => drawing(doc, book, p, selected, false, Some(&mut view)),
    };
    (b, hits, view)
}
