//! Nur tatsächlich entfernte, eingefügte oder veränderte Bauteile halten.
//! Die übrigen Einträge behalten ihre ursprüngliche Reihenfolge.
use super::{Book, Doc, Item};
use std::collections::HashMap;

#[derive(Clone, Debug, serde::Serialize)]
pub(super) struct At {
    pub row: usize,
    pub token: String,
    pub part: Item,
}
impl At {
    fn new(pos: usize, q: &Item, b: &Book) -> Self {
        Self {
            row: pos,
            token: b.identity.key(&format!("item/{}", q.id)),
            part: q.clone(),
        }
    }
}
#[derive(Clone, Debug, serde::Serialize)]
pub(super) struct Level {
    pub level: usize,
    pub name: [String; 2],
    pub count: [usize; 2],
    pub changes: [Vec<At>; 2],
}
pub(super) fn count(b: &Book) -> usize {
    b.house.as_ref().map_or(1, |h| h.levels.len())
}
fn items<'a>(d: &'a Doc, b: &'a Book, i: usize) -> &'a [Item] {
    if i >= count(b) {
        &[]
    } else if let Some(h) = &b.house {
        &h.doc(d, i).items
    } else {
        &d.items
    }
}
// Die längste gemeinsame Reihenfolge eindeutiger Kennungen verhindert, dass
// eine neue Zeile ganz vorn alle unveränderten Elemente als Änderung markiert.
fn matching(a: &[Item], b: &[Item]) -> Vec<(usize, usize)> {
    let positions = b
        .iter()
        .enumerate()
        .map(|(i, p)| (p.id, i))
        .collect::<HashMap<_, _>>();
    let mut trace = vec![];
    let mut last: Vec<(usize, usize)> = vec![];
    for (i, p) in a.iter().enumerate() {
        let Some(&j) = positions.get(&p.id) else {
            continue;
        };
        if *p != b[j] {
            continue;
        }
        let k = last.partition_point(|(at, _)| *at < j);
        let id = trace.len();
        trace.push((i, j, k.checked_sub(1).map(|pos| last[pos].1)));
        if k == last.len() {
            last.push((j, id))
        } else {
            last[k] = (j, id)
        }
    }
    let mut out = Vec::with_capacity(last.len());
    let mut tail = last.last().map(|p| p.1);
    while let Some(k) = tail {
        let (i, j, next) = trace[k];
        out.push((i, j));
        tail = next
    }
    out.reverse();
    out
}
fn slices<'a>(
    d: &'a Doc,
    b: &'a Book,
    n: &'a Doc,
    t: &'a Book,
    i: usize,
) -> Option<(&'a [Item], &'a [Item])> {
    if let (Some(old), Some(new)) = (&b.house, &t.house) {
        if i != old.active
            && i != new.active
            && i < old.levels.len()
            && i < new.levels.len()
            && old.levels[i].plan == new.levels[i].plan
        {
            return None;
        }
    }
    let a = items(d, b, i);
    let z = items(n, t, i);
    if a == z {
        None
    } else {
        Some((a, z))
    }
}
impl Level {
    pub fn all(d: &Doc, b: &Book, n: &Doc, t: &Book) -> Vec<Self> {
        (0..count(b).max(count(t)))
            .filter_map(|i| {
                let (a, z) = slices(d, b, n, t, i)?;
                let mut op = Self {
                    level: i,
                    name: [b, t].map(|book| {
                        if i < count(book) {
                            book.level_name(i)
                        } else {
                            String::new()
                        }
                    }),
                    count: [a.len(), z.len()],
                    changes: Default::default(),
                };
                let start = a.iter().zip(z).take_while(|(l, r)| l == r).count();
                let end = a[start..]
                    .iter()
                    .rev()
                    .zip(z[start..].iter().rev())
                    .take_while(|(l, r)| l == r)
                    .count();
                let (l, r) = (&a[start..a.len() - end], &z[start..z.len() - end]);
                let (mut x, mut y) = (0, 0);
                let stop = (l.len(), r.len());
                if l.len() == r.len() && l.iter().zip(r).all(|(p, q)| p.id == q.id) {
                    for (j, (p, q)) in l.iter().zip(r).enumerate() {
                        if p != q {
                            op.changes[0].push(At::new(start + j, p, b));
                            op.changes[1].push(At::new(start + j, q, t));
                        }
                    }
                } else {
                    for (u, v) in matching(l, r).into_iter().chain([stop]) {
                        for pos in x..u {
                            op.changes[0].push(At::new(start + pos, &l[pos], b))
                        }
                        for pos in y..v {
                            op.changes[1].push(At::new(start + pos, &r[pos], t))
                        }
                        x = u + 1;
                        y = v + 1;
                    }
                }
                Some(op)
            })
            .collect()
    }
    pub fn direct(&self) -> bool {
        self.count[0] == self.count[1]
            && self.changes[0].len() == self.changes[1].len()
            && self.changes[0]
                .iter()
                .zip(&self.changes[1])
                .all(|(a, b)| a.row == b.row)
    }
    pub fn accepts(&self, d: &Doc, b: &Book, from: usize) -> bool {
        let a = items(d, b, self.level);
        a.len() == self.count[from]
            && self.changes[from].iter().all(|v| {
                a.get(v.row) == Some(&v.part)
                    && b.identity.key(&format!("item/{}", v.part.id)) == v.token
            })
    }
    pub fn write(&self, d: &mut Doc, b: &mut Book, to: usize) {
        let index = self.level;
        if index >= count(b) {
            return;
        }
        let rows = if index == b.index() {
            &mut d.items
        } else {
            &mut b.house.as_mut().unwrap().levels[index].plan.items
        };
        if self.direct() {
            for c in &self.changes[to] {
                rows[c.row] = c.part.clone()
            }
            return;
        }
        let mut old = std::mem::take(rows).into_iter().enumerate();
        let mut remove = self.changes[1 - to].iter().peekable();
        let mut put = self.changes[to].iter().peekable();
        let mut fresh = Vec::with_capacity(self.count[to]);
        for pos in 0..self.count[to] {
            if let Some(c) = put.next_if(|c| c.row == pos) {
                fresh.push(c.part.clone())
            } else {
                let next = old.find(|(i, _)| remove.next_if(|q| q.row == *i).is_none());
                fresh.push(next.expect("Geprüfte Reihenfolge im Objektjournal").1)
            }
        }
        *rows = fresh
    }
}
