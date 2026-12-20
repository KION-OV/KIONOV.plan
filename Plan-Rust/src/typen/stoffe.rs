//! Einzelbaustoffe bleiben mit ihren Kennwerten im jeweiligen Wandaufbau.
//! Derselbe Text allein bezeichnet noch keinen austauschbaren Baustoff.
use super::*;
use crate::library::{Entry, Library, Material};
mod ansicht;
mod auskunft;
mod datei;
mod innen;
mod mengen;
pub(crate) use innen::{interior_ui, Interior};
#[cfg(test)]
mod tests;
pub(crate) use ansicht::View;
pub(super) use datei::Card;
type R<T> = Result<T, String>;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Key {
    id: String,
    value: Material,
}
impl Key {
    fn at(e: &Entry, i: usize) -> Self {
        Self {
            id: e.wall.layers[i].clone(),
            value: e.materials[i].clone(),
        }
    }
    fn layer(&self, e: &Entry) -> Option<usize> {
        e.materials
            .iter()
            .enumerate()
            .position(|(i, m)| m == &self.value && e.wall.layers[i] == self.id)
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
enum Scope {
    Type(u32),
    Single(u32),
}
#[derive(Clone, Debug, PartialEq)]
struct Usage {
    kind: Scope,
    faces: u8,
    model: Option<f64>,
    title: String,
    layer: usize,
    mm: f64,
    walls: Vec<(u32, usize, f64)>,
    local: Vec<u32>,
    assigned: Vec<u32>,
}
impl Usage {
    fn area(&self) -> f64 {
        self.walls.iter().map(|(_, _, area)| *area).sum::<f64>() * self.faces as f64
    }
    fn volume(&self) -> f64 {
        self.area() * self.mm / 1000.
    }
}
#[derive(Clone, Debug, PartialEq)]
struct Record {
    key: Key,
    uses: Vec<Usage>,
}
fn catalog(d: &Doc, b: &Book, examples: &[Entry]) -> Vec<Record> {
    let mut list = Vec::<Record>::new();
    let mut keys = BTreeMap::<String, Vec<usize>>::new();
    let mut members = BTreeMap::<Scope, Vec<_>>::new();
    let mut bodies = BTreeMap::new();
    for ix in 0..floors(b.house.as_ref()) {
        let doc = floor(d, b.house.as_ref(), ix);
        mengen::collect(doc, b, &mut bodies);
        let mut cuts = BTreeMap::new();
        for i in doc.items.iter().filter(|i| i.kind.is_opening()) {
            *cuts.entry(i.host).or_insert(0.) += i.height * i.a.dist(i.b);
        }
        for w in doc.items.iter().filter(|i| i.kind == Kind::Wall) {
            let area = w.a.dist(w.b) * w.height - cuts.get(&w.id).copied().unwrap_or(0.);
            let mut individual = true;
            if let Some(link) = b.types.links.get(&w.id) {
                let local = link.local & 1 != 0;
                members
                    .entry(Scope::Type(link.source))
                    .or_default()
                    .push((w.id, ix, area, local));
                individual = local
                    || !b
                        .types
                        .definitions
                        .get(&link.source)
                        .is_some_and(|t| t.assembly.is_some());
            }
            if individual
                && b.walls
                    .get(&w.id)
                    .is_some_and(|s| s.interior.is_some() || s.library_entry().is_some())
            {
                members
                    .entry(Scope::Single(w.id))
                    .or_default()
                    .push((w.id, ix, area, false));
            }
        }
    }
    let mut add = |key: Key, usage: Option<Usage>| {
        let options = keys.entry(key.id.clone()).or_default();
        let index = options
            .iter()
            .copied()
            .find(|&j| list[j].key == key)
            .unwrap_or_else(|| {
                let k = list.len();
                options.push(k);
                list.push(Record { key, uses: vec![] });
                k
            });
        if let Some(usage) = usage {
            list[index].uses.push(usage);
        }
    };
    let typed = b.types.definitions.iter().filter_map(|(&id, def)| {
        let a = def.assembly.as_ref()?;
        if a.catalogue.is_none() && a.interior.is_none() {
            return None;
        }
        Some((Scope::Type(id), def.office_title(), a.spec()))
    });
    let single = members.keys().filter_map(|scope| {
        let Scope::Single(id) = *scope else {
            return None;
        };
        Some((
            *scope,
            format!("Einzelwand W-{id:02}"),
            b.walls.get(&id)?.clone(),
        ))
    });
    for (kind, title, s) in typed.chain(single) {
        for i in 0..4 {
            let (key, mm, faces) = if let Some(inner) = &s.interior {
                if i == 0 {
                    continue;
                }
                let Some(key) = inner.key(i) else { continue };
                if i == 3 {
                    (key.clone(), s.inside, 2)
                } else {
                    (key.clone(), s.core, 1)
                }
            } else if let Some(e) = &s.catalogue {
                (Key::at(e, i), e.wall.mm[i], 1)
            } else {
                continue;
            };
            let mut u = Usage {
                kind,
                title: title.clone(),
                layer: i,
                mm: mm as f64,
                faces,
                model: Some(0.),
                walls: vec![],
                local: vec![],
                assigned: vec![],
            };
            for &(wall, ix, area, local) in members.get(&kind).into_iter().flatten() {
                if local {
                    u.local.push(wall);
                    continue;
                }
                if b.physics.as_ref().is_some_and(|p| {
                    [false, true].iter().any(|&side| {
                        p.get(&crate::library::components::wall(wall, side))
                            .is_some()
                    })
                }) {
                    u.assigned.push(wall);
                }
                u.walls.push((wall, ix, area));
                u.model = u.model.zip(bodies.get(&wall)).map(|(v, body)| {
                    v + body.layers[i] + if faces == 2 { body.layers[0] } else { 0. }
                });
            }
            add(key, Some(u));
        }
    }
    for e in examples {
        for i in 0..4 {
            add(Key::at(e, i), None)
        }
    }
    list
}
impl Record {
    fn model(&self, selected: &BTreeSet<Scope>) -> Option<f64> {
        self.uses
            .iter()
            .filter(|u| selected.contains(&u.kind))
            .map(|u| u.model)
            .sum()
    }
    fn totals(&self, selected: &BTreeSet<Scope>) -> (usize, f64) {
        self.uses
            .iter()
            .filter(|u| selected.contains(&u.kind))
            .fold((0, 0.), |(n, v), u| (n + u.walls.len(), v + u.volume()))
    }
    fn checked(&self, d: &Doc, b: &Book, selected: &BTreeSet<Scope>, new: &Card) -> R<Book> {
        if selected.is_empty()
            || selected
                .iter()
                .any(|id| !self.uses.iter().any(|u| u.kind == *id))
        {
            return Err("Wandtypen neu auswählen.".into());
        }
        if !catalog(d, b, &[]).contains(self) {
            return Err("Materialbezüge haben sich geändert. Neu laden.".into());
        }
        b.types.validate_assemblies(&b.walls)?;
        let mut out = b.clone();
        for u in self.uses.iter().filter(|u| selected.contains(&u.kind)) {
            if !u.assigned.is_empty() {
                return Err(format!(
                    "{} · Eigene Fachzuordnung an Wand {:?} zuerst prüfen.",
                    u.title, u.assigned
                ));
            }
            let id = match u.kind {
                Scope::Type(id) => id,
                Scope::Single(id) => {
                    let s = out.walls.get_mut(&id).ok_or("Einzelwand fehlt.")?;
                    if let Some(inner) = s.interior.as_mut() {
                        inner.replace(u.layer, &self.key, new)?;
                    } else {
                        let e = s.library_entry().ok_or("Aufbau der Einzelwand prüfen.")?;
                        if self.key.layer(e) != Some(u.layer) {
                            return Err("Schicht ist inzwischen geändert.".into());
                        }
                        s.catalogue = Some(Box::new(new.replace(e, u.layer)?));
                    }
                    s.range()?;
                    continue;
                }
            };
            let def = out.types.definitions.get_mut(&id).ok_or("Wandtyp fehlt.")?;
            let a = def.assembly.as_mut().ok_or("Aufbau fehlt.")?;
            if let Some(inner) = a.interior.as_mut() {
                inner.replace(u.layer, &self.key, new)?;
            } else {
                let entry = a.catalogue.as_mut().ok_or("Schicht fehlt.")?;
                if self.key.layer(entry) != Some(u.layer) {
                    return Err("Schicht ist inzwischen geändert.".into());
                }
                **entry = new.replace(entry, u.layer)?;
            }
            for &(id, _, _) in &u.walls {
                let s = out.walls.get_mut(&id).ok_or("Wanddetail fehlt.")?;
                a.write(s);
                s.range()?;
                if s.layer_material(u.layer).is_none() {
                    return Err(format!("Aufbau an Wand {id} prüfen."));
                }
            }
        }
        out.types.validate(d, out.house.as_ref())?;
        out.types.validate_assemblies(&out.walls)?;
        Ok(out)
    }
    fn commit(
        &self,
        p: &mut Plan,
        epoch: u64,
        selected: &BTreeSet<Scope>,
        next: &Card,
    ) -> R<String> {
        if epoch != p.revision.epoch() || p.types.open || p.proposal.is_some() || p.group_active() {
            return Err("Plan geändert oder in Bearbeitung. Baustoffe neu öffnen.".into());
        }
        let out = self.checked(&p.doc, &p.book, selected, next)?;
        p.try_commit_all(p.doc.clone(), out, true)?;
        let (n, v) = self.totals(selected);
        Ok(format!(
            "{} · {} Zuordnungen · {n} Wände · Achse {} m³ · Strg+Z",
            next.value.name,
            selected.len(),
            fmt(v)
        ))
    }
}
/// Nur das synthetische, noch nicht geöffnete Einrichtungsbeispiel mit
/// Katalogeinträgen ausstatten. Lage und Dicke der Hülle bleiben gleich.
pub(crate) fn sample(d: &Doc, b: &mut Book) -> R<()> {
    for (k, mut e) in Library::examples().into_iter().take(2).enumerate() {
        let ids = if k == 0 { [1, 3] } else { [2, 4] };
        let title = if k == 0 {
            "H1 · Ziegel"
        } else {
            "H1 · Beton"
        };
        let mut s = Spec::default();
        s.insulation = if k == 0 { 100. } else { 75. };
        if k == 1 {
            s.concrete = true;
            s.core = 200.;
        }
        e.wall.id = format!("H1-{}", k + 1);
        e.wall.name = title.into();
        e.wall.mm[1] = s.insulation;
        e.wall.r_db = None;
        e.wall.r_source = None;
        s.catalogue = Some(Box::new(e));
        let a = Assembly::from_spec(&s);
        a.validate()?;
        let source = b.types.last.unwrap_or_default() + 1;
        let mut mm0 = None;
        for id in ids {
            let w = find(d, id)
                .filter(|i| i.kind == Kind::Wall)
                .ok_or("H1 · Außenwand fehlt.")?;
            if (mm(w)[0] - a.mm()).abs() > EPS || b.types.links.contains_key(&id) {
                return Err("H1 · Geänderte Außenwand.".into());
            }
            let values = *mm0.get_or_insert(mm(w));
            b.types.links.insert(
                id,
                Link {
                    source,
                    local: differences(mm(w), values),
                },
            );
            a.write(b.walls.entry(id).or_default());
        }
        b.types.definitions.insert(
            source,
            Definition {
                kind: Kind::Wall,
                name: title.into(),
                mm: mm0.unwrap(),
                assembly: Some(a),
                family: None,
                office: None,
            },
        );
        b.types.last = Some(source);
    }
    b.types.validate(d, b.house.as_ref())?;
    b.types.validate_assemblies(&b.walls)
}
