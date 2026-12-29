//! Schneller Erstaufbau großer Häuser. Die Platten, Aussparungen, Treppen,
//! freien Körper und Öffnungsmaße stammen direkt aus dem Modell. Während des
//! Aufbaus fehlen noch die Schichtstöße, Beschläge und Anschlüsse.
use super::*;

pub(super) fn initial(
    doc: &Doc,
    house: &crate::gebaeude::House,
    selected: Option<u32>,
    explode: f32,
    cap: bool,
    book: &crate::detail::Book,
) -> Scene {
    storey_scene(doc, house, selected, explode, cap, book, false, basic)
}

pub(super) fn basic(
    doc: &Doc,
    selected: Option<u32>,
    origin: Pt,
    book: &crate::detail::Book,
) -> Scene {
    let mut scene = Scene::default();
    let mut by_host: HashMap<u32, Vec<&Item>> = HashMap::new();
    for i in &doc.items {
        if i.kind.is_opening() {
            by_host.entry(i.host).or_default().push(i);
        }
    }
    for w in doc.items.iter().filter(|w| w.kind == Kind::Wall) {
        let v = V::from(w.b - w.a);
        let len = v.len();
        if len <= 0.0001 {
            continue;
        }
        let holes = by_host.get(&w.id).map(Vec::as_slice).unwrap_or_default();
        if wandform::erstbild(&mut scene, doc, w, holes, book, origin, selected) {
            continue; // BIM-46
        }
        let u = v * (1. / len);
        let ax = Axis {
            origin: V::from(w.a - origin),
            u,
            v: u.side(),
        };
        let t = w.thick as f32 * 0.5;
        let h = w.height as f32;
        let color = if selected == Some(w.id) {
            PETROL
        } else {
            WHITE
        };
        let mut start = 0.;
        let ab = scene.bricks.len();
        let dist = |i: &Item| {
            let a = V::from(i.a - w.a).dot(u);
            let b = V::from(i.b - w.a).dot(u);
            (a.min(b).clamp(0., len), a.max(b).clamp(0., len))
        };
        if let Some(holes) = by_host.get_mut(&w.id) {
            holes.sort_unstable_by(|a, b| dist(a).0.total_cmp(&dist(b).0));
            for hole in holes {
                let (l, r) = dist(hole);
                let base = (hole.sill as f32).clamp(0., h);
                let head = (base + hole.height as f32).clamp(base, h);
                ax.brick(&mut scene, [start, l], [-t, t], [0., h], color);
                ax.brick(&mut scene, [l, r], [-t, t], [0., base], color);
                ax.brick(&mut scene, [l, r], [-t, t], [head, h], color);
                scene.panes.push(Pane {
                    owner: hole.id,
                    corners: [
                        ax.p(l, 0., base),
                        ax.p(r, 0., base),
                        ax.p(r, 0., head),
                        ax.p(l, 0., head),
                    ],
                    selected: selected == Some(hole.id),
                });
                start = r;
            }
        }
        ax.brick(&mut scene, [start, len], [-t, t], [0., h], color);
        wandkopf(&mut scene, ab, book, w, origin);
    }
    scene
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn erstbild_behaelt_wandvolumen_und_alle_oeffnungen() {
        let mut d = crate::beispiel::haus();
        d.items.reverse();
        let walls = d.items.iter().filter(|i| i.kind == Kind::Wall);
        let gross: f64 = walls.map(|i| i.a.dist(i.b) * i.height * i.thick).sum();
        let holes: Vec<_> = d.items.iter().filter(|i| i.kind.is_opening()).collect();
        let cut: f64 = holes
            .iter()
            .map(|i| i.a.dist(i.b) * i.height * i.thick)
            .sum();
        let sc = basic(&d, Some(21), Pt::default(), &crate::detail::Book::default());
        let net: f64 = sc
            .bricks
            .iter()
            .map(|b| {
                let [x, y, z, _] = b.floor;
                ((y - x).len() * (z - y).len() * (b.top - x.2)) as f64
            })
            .sum();
        assert!((gross - cut - net).abs() < 0.0001);
        assert_eq!(sc.panes.len(), holes.len());
        assert_eq!(sc.panes.iter().filter(|p| p.selected).count(), 1);
    }
    #[test]
    fn erstbild_und_detail_haben_gleiche_geschosshoehen() {
        let (d, b) = crate::wohnhaus::project().unwrap();
        let h = b.house.as_ref().unwrap();
        for cap in [false, true] {
            let a = initial(&d, h, None, 0.5, cap, &b);
            let z = prepare(&d, &b, None, 0.5, cap);
            assert_eq!(a.decks.len(), z.decks.len());
            assert_eq!(a.volumes.len(), z.volumes.len());
            for (p, q) in a.decks.iter().zip(&z.decks) {
                assert_eq!(
                    (p.low, p.top, p.wells.len()),
                    (q.low, q.top, q.wells.len())
                );
            }
        }
    }
}
