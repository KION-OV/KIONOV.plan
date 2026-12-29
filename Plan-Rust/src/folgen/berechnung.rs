use super::*;
#[derive(Default, Debug, Clone, PartialEq, Serialize)]
pub(super) struct Changes {
    pub shape: bool,
    pub joints: bool,
    pub net: bool,
    pub material: bool,
    pub price: bool,
    pub cost: bool,
    pub documents: bool,
    pub association: bool,
    pub openings: Vec<u32>,
}
#[derive(Clone, Debug, Serialize)]
pub(super) struct Pair {
    pub key: String,
    pub prior: Option<Ref>,
    pub current: Option<State>,
    pub calculated: bool,
    pub repriced: bool,
    pub change: Changes,
}
impl Pair {
    pub fn old(&self) -> Option<&State> {
        self.prior.as_ref().map(|a| &a.0.data)
    }
    pub fn shown(&self) -> &State {
        self.current.as_ref().or_else(|| self.old()).unwrap()
    }
    pub fn dirty(&self) -> bool {
        self.current.as_ref() != self.old()
    }
    pub fn title(&self) -> &'static str {
        if self.current.is_none() {
            "Entfernt"
        } else if self.prior.is_none() {
            "Erstprüfung"
        } else if self.change.net {
            "Fläche geändert"
        } else if self.change.material {
            "Menge geändert"
        } else if self.change.shape {
            "Geometrie geändert"
        } else if self.repriced {
            "Preis geändert"
        } else if self.dirty() {
            "Bezug geändert"
        } else {
            "Unverändert"
        }
    }
    fn check(&mut self) {
        let Some(old) = self.old() else { return };
        let Some(now) = &self.current else { return };
        let a = &old.shape;
        let b = &now.shape;
        let old_openings = a
            .holes
            .iter()
            .map(|o| (&o.key, o))
            .collect::<BTreeMap<_, _>>();
        let mut changed = BTreeSet::new();
        let mut missing = old_openings;
        for o in &b.holes {
            if missing.remove(&o.key) != Some(o) {
                changed.insert(o.item.id);
            }
        }
        changed.extend(missing.values().map(|o| o.item.id));
        let p = &old.prices;
        let q = &now.prices;
        let materials = |rows: &[Position]| {
            rows.iter()
                .filter(|v| !v.opening)
                .map(|p| (p.key.clone(), p.volume))
                .collect::<Vec<_>>()
        };
        let mut price = self.repriced;
        let mut cost = false;
        for (u, v) in p.iter().zip(q) {
            price |= u.rate != v.rate;
            cost |= u.charge != v.charge || u.rate.currency != v.rate.currency;
        }
        let m = materials(p);
        let n = materials(q);
        self.change = Changes {
            shape: self.calculated,
            joints: a.limits != b.limits || a.band != b.band,
            net: (old.net - now.net).abs() > 1e-8,
            material: m.len() != n.len()
                || m.iter()
                    .zip(&n)
                    .any(|(i, j)| i.0 != j.0 || (i.1 - j.1).abs() > 1e-9),
            price,
            cost: cost || p.len() != q.len() && p.iter().chain(q).any(|r| r.charge.is_some()),
            documents: old.drawings != now.drawings
                || self.calculated
                || old.at.z != now.at.z
                || old.at.storey != now.at.storey,
            association: old.at != now.at,
            openings: changed.into_iter().collect(),
        };
    }
}
#[derive(Clone, Debug, Serialize)]
pub(super) struct Analysis {
    pub scope: Scope,
    pub rows: Vec<Pair>,
}
impl Analysis {
    pub fn dirty(&self) -> usize {
        self.rows.iter().filter(|r| r.dirty()).count()
    }
    pub fn calculated(&self) -> usize {
        self.rows.iter().filter(|r| r.calculated).count()
    }
    pub fn reused(&self) -> usize {
        self.rows
            .iter()
            .filter(|r| r.current.is_some() && !r.calculated)
            .count()
    }
    pub fn scan(d: &Doc, b: &Book, scope: Scope) -> R<Self> {
        let mut rows = Vec::new();
        let mut tracked = BTreeSet::new();
        let mut overflow = false;
        for ix in 0..b.house.as_ref().map_or(1, |h| h.levels.len()) {
            let level = b.identity.part("storey", ix);
            let floor = b.house.as_ref().map_or(d, |h| h.doc(d, ix));
            if let Scope::Wall(target) = &scope {
                if !floor
                    .items
                    .iter()
                    .any(|i| i.kind == Kind::Wall && key(b, i.id) == *target)
                {
                    continue;
                }
            }
            if matches!(scope, Scope::Level(ref k) if *k!=level) {
                for w in floor.items.iter().filter(|w| w.kind == Kind::Wall) {
                    let id = key(b, w.id);
                    if b.results.0.contains_key(&id) {
                        tracked.insert(id);
                    }
                }
                continue;
            }
            let name = b.level_label(ix, b.meta.lang, false);
            let z = b.house.as_ref().map_or(0., |h| h.z(ix));
            crate::schichten::for_each(floor, b, |q| {
                if overflow {
                    return;
                }
                let wall = q.wall();
                let k = key(b, wall.id);
                if b.results.0.contains_key(&k) {
                    tracked.insert(k.clone());
                }
                if matches!(scope,Scope::Wall(ref key) if k!=*key) {
                    return;
                }
                let group = b.scope_of(ix, wall.id);
                if !scope.matches(&k, group.as_ref(), &level) {
                    return;
                }
                if rows.len() >= 16000 {
                    overflow = true;
                    return;
                }
                let shape = Geometry {
                    wall: wall.clone(),
                    spec: q.spec().cloned(),
                    saved: b.walls.contains_key(&wall.id) && q.spec().is_some(),
                    holes: q
                        .openings
                        .iter()
                        .map(|o| Opening::new(b, wall, o, q.spec()))
                        .collect(),
                    limits: q.limits(),
                    band: q.band(),
                    glas: b.glaswaende.zu(wall.id).cloned(), // BIM-39
                    durchbruch: crate::durchbruch::wandflaeche(b, wall, q.openings), // KOD-06
                    form: b.volumes.forms.0.get(&wall.id).cloned(), // BIM-48
                };
                let at = Place {
                    storey: level.clone(),
                    name: name.clone(),
                    z,
                    group,
                    adjoining: q
                        .neighbours()
                        .map(|n| n.into_iter().map(|id| (id, key(b, id))).collect()),
                };
                let prior = b.results.0.get(&k).cloned();
                let cached = b
                    .results
                    .get(&k)
                    .filter(|a| a.method == METHOD && shape == a.shape);
                let mut repriced = false;
                let (prices, gross, deductions, net) = if let Some(prev) = cached {
                    // Ein Preiswechsel darf keine Neuberechnung der Geometrie auslösen.
                    let mut prices = prev.prices.clone();
                    if prices.iter().any(|x| !x.priced(&b.costs)) {
                        let h = shape
                            .holes
                            .iter()
                            .map(|o| (o.item.id, o.area()))
                            .collect::<Vec<_>>();
                        for p in &mut prices {
                            if !p.priced(&b.costs) {
                                p.adjust(&b.costs, &h)
                            }
                        }
                        repriced = true;
                    }
                    (prices, prev.gross, prev.deductions, prev.net)
                } else {
                    let layers = q.build().mengen(wall.id);
                    let prices = crate::kosten::for_wall(b, ix, q.openings, &layers);
                    let gross = wall.a.dist(wall.b) * wall.height;
                    let deductions = shape.abzug();
                    (prices, gross, deductions, gross - deductions)
                };
                let drawings = b.sheets.affected_views(b, ix, wall.id, q.openings);
                let current = State {
                    method: METHOD,
                    wall: k.clone(),
                    at,
                    shape,
                    drawings,
                    prices,
                    gross,
                    deductions,
                    net,
                };
                let mut pair = Pair {
                    key: k,
                    prior,
                    current: Some(current),
                    calculated: cached.is_none(),
                    repriced,
                    change: Default::default(),
                };
                if pair.dirty() {
                    pair.check()
                }
                rows.push(pair);
            });
            if overflow {
                return Err(
                    "Über 16.000 Wände. Bitte ein Geschoss oder einen Gebäudeteil prüfen.".into(),
                );
            }
        }
        for (k, v) in &b.results.0 {
            let at = &v.0.data.at;
            if !tracked.contains(k) && scope.matches(k, at.group.as_ref(), &at.storey) {
                rows.push(Pair {
                    key: k.clone(),
                    prior: Some(v.clone()),
                    current: None,
                    calculated: false,
                    repriced: false,
                    change: Default::default(),
                });
            }
        }
        rows.sort_by_key(|r| (!r.dirty(), r.shown().id(), r.current.is_none()));
        Ok(Self { scope, rows })
    }
    pub fn apply(&self, p: &mut Plan, only: Option<&str>) -> R<usize> {
        // Noch einmal aus dem aktiven Zustand auflösen, auch bei inzwischen
        // verschobenen Öffnungen und einer geänderten Geschosszuordnung.
        let now = Self::scan(&p.doc, &p.book, self.scope.clone())?;
        let pick = |r: &&Pair| only.is_none_or(|k| k == r.key) && r.dirty();
        let selected = self.rows.iter().filter(pick).collect::<Vec<_>>();
        let fresh = now.rows.iter().filter(pick).collect::<Vec<_>>();
        if selected.len() != fresh.len()
            || selected
                .iter()
                .zip(&fresh)
                .any(|(a, b)| a.key != b.key || a.prior != b.prior || a.current != b.current)
        {
            return Err(
                "Seit der Vorschau hat sich die Grundlage geändert. Bitte neu vergleichen.".into(),
            );
        }
        if selected.is_empty() {
            return Err("Keine neue Änderung zur Bestätigung.".into());
        }
        let mut book = p.book.clone();
        let n = selected.len();
        for r in selected {
            if let Some(data) = &r.current {
                data.check()?;
                let sum = checksum(data)?;
                book.results.0.insert(
                    r.key.clone(),
                    Ref(Arc::new(Signed {
                        data: data.clone(),
                        sum,
                    })),
                );
            } else {
                book.results.0.remove(&r.key);
            }
        }
        book.results.validate()?;
        p.try_commit_all(p.doc.clone(), book, false)?;
        Ok(n)
    }
}
