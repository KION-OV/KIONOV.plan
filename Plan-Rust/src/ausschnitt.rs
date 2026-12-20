//! A model only sees the selection and its complete wall/attachment group.
use crate::kern::{apply, Doc, Item, Op};
use std::collections::{HashMap, HashSet};

/// Ein einzelner Öffnungsauftrag bleibt prüfbar, wenn parallel in einem
/// unabhängigen Teil desselben Plans gezeichnet wurde.
pub struct Snapshot {
    selected: Option<u32>,
    storey: usize,
    project: String,
    family: Doc,
    ids: crate::identitaet::Registry,
    focus: bool,
    description: String,
}
impl Snapshot {
    pub fn capture(
        p: &crate::app::Plan,
        selected: Option<u32>,
        focus: bool,
        request: &str,
    ) -> Result<Self, String> {
        let family = selected.map_or_else(Doc::default, |id| scope(&p.doc, id));
        let focus = focus && selected.is_some();
        let visible = if focus { &family } else { &p.doc };
        let (shown, _, partial) = crate::agent::context_stats(visible, selected, request)?;
        let mode = if partial && shown == 1 {
            "Einzelöffnung"
        } else if focus {
            "Auswahl"
        } else if partial {
            "Umgebung"
        } else {
            "Gesamter Grundriss"
        };
        let description = format!(
            "{mode} · {shown} von {} Objekten im KI-Kontext",
            p.doc.items.len()
        );
        Ok(Self {
            selected,
            storey: p.book.index(),
            project: p.book.meta.uid.clone(),
            ids: p.book.identity.subset(family.items.iter().map(|i| i.id)),
            family,
            focus,
            description,
        })
    }
    pub(crate) fn with_model(mut self, name: &str) -> Self {
        self.description = format!("ChatGPT · {name}\n{}", self.description);
        self
    }
    pub fn summary(self, parallel: bool) -> String {
        if parallel {
            format!("{}\nParallel bearbeitet. Wand und Öffnungen erneut geprüft. Deine anderen Änderungen bleiben erhalten.",self.description)
        } else {
            self.description
        }
    }
    pub fn current(&self, p: &crate::app::Plan) -> bool {
        self.project == p.book.meta.uid
            && self.storey == p.book.index()
            && self
                .selected
                .is_none_or(|id| scope(&p.doc, id) == self.family)
            && self.ids
                == p.book
                    .identity
                    .subset(self.family.items.iter().map(|i| i.id))
    }
    pub fn allows_parallel(&self, result: &Result<crate::app::ResponsePlan, String>) -> bool {
        if !self.focus {
            return false;
        }
        let Ok(crate::app::ResponsePlan::Drawing(ops)) = result else {
            return false;
        };
        let [Op::Set { item }] = ops.as_slice() else {
            return false;
        };
        self.selected == Some(item.id)
            && item.kind.is_opening()
            && self
                .family
                .items
                .iter()
                .any(|o| o.id == item.id && o.host == item.host && o.kind == item.kind)
    }
}
pub fn only_target(a: &Doc, b: &Doc, id: Option<u32>) -> bool {
    a.items.len() == b.items.len()
        && a.items.iter().zip(&b.items).all(|(x, y)| {
            x == y || (Some(x.id) == id && x.id == y.id && x.kind == y.kind && x.host == y.host)
        })
}

pub fn scope(doc: &Doc, id: u32) -> Doc {
    let Some(chosen) = doc.items.iter().find(|i| i.id == id) else {
        return Doc::default();
    };
    let root = if chosen.kind.is_opening() {
        chosen.host
    } else {
        id
    };
    if root == 0 {
        return Doc::default();
    }
    Doc {
        items: doc
            .items
            .iter()
            .filter(|i| i.id == root || (i.kind.is_opening() && i.host == root))
            .cloned()
            .collect(),
    }
}

fn index(doc: &Doc) -> HashMap<u32, &Item> {
    doc.items.iter().map(|item| (item.id, item)).collect()
}

// Projecting a cut onto a diagonal wall a second time can change its last decimal.
fn same(a: &Item, b: &Item) -> bool {
    a.id == b.id
        && a.kind == b.kind
        && a.host == b.host
        && a.thick == b.thick
        && a.height == b.height
        && a.sill == b.sill
        && a.a.dist(b.a) < 1e-8
        && a.b.dist(b.b) < 1e-8
}

pub fn expand(doc: &Doc, small: &Doc, ops: &[Op]) -> Result<Vec<Op>, String> {
    let first = small
        .items
        .first()
        .ok_or("Bitte zuerst ein Objekt auswählen.")?;
    let before = index(small);
    if before != index(&scope(doc, first.id)) {
        return Err(
            "Der Ausschnitt ist unvollständig oder veraltet. Bitte erneut auswählen.".into(),
        );
    }

    // Resolve every reference, including host=0 and automatic IDs, *inside* the
    // selection. Never replay raw model operations against the full drawing.
    let mut target = apply(small, ops)?;
    let full = index(doc);
    let mut reserved: HashSet<u32> = full
        .keys()
        .copied()
        .chain(target.items.iter().map(|i| i.id))
        .collect();
    let mut next = reserved.iter().max().copied().unwrap_or(0);
    let mut remap = HashMap::new();
    for i in &mut target.items {
        if !before.contains_key(&i.id) && full.contains_key(&i.id) {
            loop {
                next = next.checked_add(1).unwrap_or(1);
                if reserved.insert(next) {
                    break;
                }
            }
            remap.insert(i.id, next);
            i.id = next;
        }
    }
    for i in &mut target.items {
        if let Some(&id) = remap.get(&i.host) {
            i.host = id;
        }
    }

    let desired = index(&target);
    let removed: HashSet<u32> = before
        .keys()
        .copied()
        .filter(|id| !desired.contains_key(id))
        .collect();
    let mut result = Vec::new();
    for i in &small.items {
        // Deleting a wall also deletes its attached openings.
        if removed.contains(&i.id) && !removed.contains(&i.host) {
            result.push(Op::Delete { id: i.id });
        }
    }
    let write = |item: &Item| {
        if before
            .get(&item.id)
            .is_some_and(|old| !removed.contains(&old.host))
        {
            Op::Set { item: item.clone() }
        } else {
            Op::Add { item: item.clone() }
        }
    };
    for i in target.items.iter().filter(|i| !i.kind.is_opening()) {
        if before.get(&i.id).copied() != Some(i) {
            result.push(write(i));
        }
    }
    // A changed wall normally carries its cuts. Only write absolute opening
    // geometry if it still differs. If the intermediate wall is temporarily
    // too short, write all final cuts and validate the transaction as a whole.
    let carried = apply(small, &result).ok();
    let stage = carried.as_ref().map(index).unwrap_or_default();
    for i in target.items.iter().filter(|i| i.kind.is_opening()) {
        if !stage.get(&i.id).is_some_and(|other| same(i, other)) {
            result.push(write(i));
        }
    }

    let final_doc = apply(doc, &result)?;
    let checked = index(&final_doc);
    let untouched = doc
        .items
        .iter()
        .filter(|i| !before.contains_key(&i.id))
        .all(|i| checked.get(&i.id).copied() == Some(i));
    let matched = target
        .items
        .iter()
        .all(|i| checked.get(&i.id).is_some_and(|other| same(i, other)));
    if !untouched || !matched || checked.len() != full.len() - before.len() + desired.len() {
        return Err(
            "Der Vorschlag lässt sich nicht eindeutig auf den Gesamtplan übertragen.".into(),
        );
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kern::{Kind, Pt};

    fn wall(id: u32, y: f64) -> Item {
        Item {
            id,
            kind: Kind::Wall,
            a: Pt::new(0., y),
            b: Pt::new(9., y),
            ..Item::default()
        }
    }
    fn window(id: u32, host: u32, x: f64, y: f64) -> Item {
        Item {
            id,
            host,
            kind: Kind::Window,
            a: Pt::new(x, y),
            b: Pt::new(x + 1., y),
            sill: 0.9,
            height: 1.5,
            ..Item::default()
        }
    }
    fn plan() -> Doc {
        Doc {
            items: vec![
                wall(1, 0.),
                wall(2, 4.),
                window(3, 1, 1., 0.),
                window(4, 1, 5., 0.),
            ],
        }
    }

    #[test]
    fn scope_includes_siblings_and_moves_them_exactly_once() {
        let doc = plan();
        let small = scope(&doc, 3);
        assert_eq!(scope(&doc, 1), small);
        assert_eq!(small.items.len(), 3);
        assert!(scope(&doc, 999).items.is_empty());
        let ops = expand(
            &doc,
            &small,
            &[Op::Move {
                id: 1,
                dx: 0.,
                dy: 2.,
            }],
        )
        .unwrap();
        assert_eq!(ops.len(), 1);
        let moved = apply(&doc, &ops).unwrap();
        assert_eq!(index(&moved)[&3].a, Pt::new(1., 2.));
        assert_eq!(index(&moved)[&4].a, Pt::new(5., 2.));
        assert_eq!(index(&moved)[&2], index(&doc)[&2]);
        let del = expand(&doc, &small, &[Op::Delete { id: 1 }]).unwrap();
        assert_eq!(apply(&doc, &del).unwrap().items, vec![wall(2, 4.)]);
    }

    #[test]
    fn remaps_collisions_and_resolves_auto_hosts_locally() {
        let doc = plan();
        let small = scope(&doc, 1);
        let ops = expand(
            &doc,
            &small,
            &[Op::Add {
                item: window(2, 0, 7., 4.),
            }],
        )
        .unwrap();
        let merged = apply(&doc, &ops).unwrap();
        assert_eq!(index(&merged)[&2], index(&doc)[&2]);
        let new = merged.items.last().unwrap();
        assert_ne!(new.id, 2);
        assert_eq!(new.host, 1);
        assert_eq!(new.a.y, 0.);

        let ops = expand(
            &doc,
            &small,
            &[
                Op::Add { item: wall(2, 7.) },
                Op::Add {
                    item: window(0, 2, 2., 7.),
                },
            ],
        )
        .unwrap();
        let merged = apply(&doc, &ops).unwrap();
        let new = merged.items.last().unwrap();
        assert_ne!(new.host, 2);
        assert_eq!(index(&merged)[&new.host].a.y, 7.);
        assert_eq!(new.a.y, 7.);
    }

    #[test]
    fn rejects_external_references_and_stale_or_partial_scopes() {
        let doc = plan();
        let mut small = scope(&doc, 1);
        for op in [
            Op::Move {
                id: 2,
                dx: 1.,
                dy: 0.,
            },
            Op::Set { item: wall(2, 5.) },
            Op::Delete { id: 2 },
            Op::Add {
                item: window(0, 2, 1., 4.),
            },
        ] {
            assert!(expand(&doc, &small, &[op]).is_err());
        }
        small.items.pop();
        assert!(expand(&doc, &small, &[Op::Delete { id: 1 }]).is_err());
        let mut stale = scope(&doc, 1);
        stale.items[0].height = 4.;
        assert!(expand(&doc, &stale, &[]).is_err());
    }
}
