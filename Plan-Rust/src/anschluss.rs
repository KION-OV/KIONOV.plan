//! Verbindet nur Endpunkte, die im Ausgangsstand auf der bearbeiteten Wand liegen.
//! Ein Zug verändert keine weiteren Anschlüsse in einer zweiten Kaskade.
use crate::kern::{self, Doc, Item, Kind, Op, Pt};
use std::collections::{HashMap, HashSet};

// Modellkoordinaten in Metern. Die Fangweite des Mauszeigers spielt hier keine Rolle.
const EPS: f64 = 1e-8;

pub(crate) fn follow(p: Pt, old: &Item, new: &Item) -> Pt {
    if p.dist(old.a) <= EPS {
        return new.a;
    }
    if p.dist(old.b) <= EPS {
        return new.b;
    }
    let d = old.b - old.a;
    let offset = p - old.a;
    let t = (offset.x * d.x + offset.y * d.y) / (d.x * d.x + d.y * d.y);
    // Ein T-Anschluss behält bei Drehung und Längenänderung seine relative
    // Station auf dem Segment. Die Verlängerung der Achse zählt nicht.
    if t > 0. && t < 1. && p.dist(old.a + d * t) <= EPS {
        new.a + (new.b - new.a) * t
    } else {
        p
    }
}

pub fn apply(doc: &Doc, ops: &[Op], linked: bool) -> Result<Doc, String> {
    let next = kern::apply(doc, ops)?;
    if !linked {
        return Ok(next);
    }
    let mut explicit = HashSet::new();
    let mut replaced = HashSet::new();
    for op in ops {
        match op {
            Op::Move { id, .. } => {
                explicit.insert(*id);
            }
            Op::Set { item } => {
                explicit.insert(item.id);
            }
            Op::Delete { id } => {
                replaced.insert(*id);
            }
            Op::Add { item } => {
                replaced.insert(item.id);
            }
        }
    }
    if explicit.is_empty() {
        return Ok(next);
    }
    let after: HashMap<_, _> = next
        .items
        .iter()
        .filter(|w| w.kind == Kind::Wall)
        .map(|w| (w.id, w))
        .collect();
    let mut changed = doc.items.iter().filter_map(|old| {
        if old.kind != Kind::Wall || !explicit.contains(&old.id) || replaced.contains(&old.id) {
            return None;
        }
        let new = *after.get(&old.id)?;
        (old.a != new.a || old.b != new.b).then_some((old, new))
    });
    let Some((old, new)) = changed.next() else {
        return Ok(next);
    };
    if changed.next().is_some() {
        return Ok(next);
    }
    let mut linked_ops = Vec::new();
    for w in &doc.items {
        if w.kind != Kind::Wall || explicit.contains(&w.id) || replaced.contains(&w.id) {
            continue;
        }
        let a = follow(w.a, old, new);
        let b = follow(w.b, old, new);
        if a.dist(w.a) > EPS || b.dist(w.b) > EPS {
            linked_ops.push(Op::Set {
                item: Item { a, b, ..w.clone() },
            });
        }
    }
    if linked_ops.is_empty() {
        return Ok(next);
    }
    // Nur der Kern versetzt die Öffnungen und prüft das vollständige Ergebnis.
    // Bei Fehlern bleibt das Original erhalten. Keine stille Entkopplung.
    kern::apply(&next,&linked_ops).map_err(|why|format!(
        "Die Anschlüsse von Wand {} lassen sich so nicht mitführen. {why} Prüfe die Maße oder löse die Wandverbindungen für diesen Schritt.",old.id))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn wall(id: u32, x: f64, y: f64, u: f64, v: f64) -> Item {
        Item {
            id,
            a: Pt::new(x, y),
            b: Pt::new(u, v),
            ..Item::default()
        }
    }
    fn room() -> Doc {
        Doc {
            items: vec![
                wall(1, 0., 0., 6., 0.),
                wall(2, 6., 0., 6., 4.),
                wall(3, 6., 4., 0., 4.),
                wall(4, 0., 4., 0., 0.),
            ],
        }
    }
    fn shift(y: f64) -> Op {
        Op::Move {
            id: 1,
            dx: 0.,
            dy: y,
        }
    }

    #[test]
    fn closed_room_stays_closed_or_moves_freely() {
        let doc = room();
        let linked = apply(&doc, &[shift(1.)], true).unwrap();
        for n in 0..4 {
            assert_eq!(linked.items[n].b, linked.items[(n + 1) % 4].a);
        }
        assert_eq!(linked.items[1].a, Pt::new(6., 1.));
        assert_eq!(linked.items[2], doc.items[2]);
        let free = apply(&doc, &[shift(1.)], false).unwrap();
        assert_eq!(&free.items[1..], &doc.items[1..]);
        assert_eq!(free, kern::apply(&doc, &[shift(1.)]).unwrap());
    }

    #[test]
    fn tee_follows_axis_but_not_its_extension_or_dimensions() {
        let mut doc = room();
        doc.items.push(wall(5, 1.5, 2., 1.5, 0.));
        doc.items.push(wall(6, 7., 0., 7., 2.));
        doc.items.push(Item {
            kind: Kind::Dim,
            ..wall(7, 0., 0., 6., 0.)
        });
        let after = apply(
            &doc,
            &[Op::Set {
                item: wall(1, 0., 0., 8., 2.),
            }],
            true,
        )
        .unwrap();
        assert_eq!(after.items[4].b, Pt::new(2., 0.5));
        assert_eq!(after.items[4].a, doc.items[4].a);
        assert_eq!(&after.items[5..], &doc.items[5..]);
    }

    #[test]
    fn explicit_edits_have_priority_and_multiwall_batches_are_literal() {
        let doc = room();
        let mut right = doc.items[1].clone();
        right.thick = 0.36;
        let edited = apply(
            &doc,
            &[
                shift(1.),
                Op::Set {
                    item: right.clone(),
                },
            ],
            true,
        )
        .unwrap();
        assert_eq!(edited.items[1], right);
        assert_eq!(edited.items[3].b, Pt::new(0., 1.));
        let batch = [
            shift(1.),
            Op::Move {
                id: 2,
                dx: 0.5,
                dy: 0.,
            },
        ];
        assert_eq!(apply(&doc, &batch, true), kern::apply(&doc, &batch));
        let add = [Op::Add {
            item: wall(5, 3., 0., 3., 1.),
        }];
        assert_eq!(apply(&doc, &add, true), kern::apply(&doc, &add));
    }

    #[test]
    fn kernel_moves_window_once_and_rejects_impossible_followup() {
        let mut doc = room();
        let mut win = kern::opening(&doc, 2, Pt::new(6., 2.), Kind::Window, 1.).unwrap();
        win.id = 5;
        doc.items.push(win);
        let after = apply(&doc, &[shift(0.5)], true).unwrap();
        assert_eq!(after.items[4].a, Pt::new(6., 2.));
        assert_eq!(after.items[4].b, Pt::new(6., 3.));
        assert!(apply(&doc, &[shift(2.)], true).is_err());
        assert!(apply(&doc, &[shift(4.)], true).is_err());
        assert_eq!(doc.items[1].a, Pt::new(6., 0.));
        assert!(apply(&doc, &[shift(2.)], false).is_ok());
    }
}
