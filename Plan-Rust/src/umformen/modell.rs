use super::*;
#[derive(Clone, Debug)]
pub(super) struct Basis {
    pub ids: Set<u32>,
    pub roots: Set<u32>,
    pub sources: Map<u32, Item>,
    pub new_ids: Map<u32, u32>,
    uid: String,
    rev: u64,
    floor: String,
    keys: Map<u32, String>,
    selection: Set<u32>,
}
#[derive(Clone, Debug, PartialEq, Serialize)]
pub(super) struct Preview {
    pub next: Map<u32, Item>,
    /// Zuordnung Original → zusätzliches Bauteil. Bei Teilung ist dies Stück B.
    pub copies: Map<u32, u32>,
    pub hosts: Vec<(u32, u32, u32)>,
    pub fixed: Vec<u32>,
    pub chosen: Set<u32>,
    pub following: Set<u32>,
    pub interrupted: Vec<u32>,
}
#[derive(Clone, Debug, PartialEq, Serialize)]
pub(super) struct Receipt {
    pub rev: u64,
    pub request: Request,
    pub preview: Preview,
    pub before: Map<u32, Item>,
    pub rooms: bool,
    pub network: bool,
    pub references: bool,
    pub keys: Map<u32, String>,
}
fn selection(p: &Plan) -> Set<u32> {
    if p.group_active() {
        p.highlighted().into_iter().collect()
    } else {
        p.sel.into_iter().collect()
    }
}
pub(super) fn editable(p: &Plan) -> R<()> {
    if p.proposal.is_some()
        || p.job.is_some()
        || p.group.previewing()
        || p.drag.is_some()
        || p.anchor.is_some()
        || p.bau.inputs.is_some()
        || p.edit
            .as_ref()
            .is_some_and(|v| find(&p.doc, v.id) != Some(v))
    {
        return Err("Bitte zuerst die laufende Bearbeitung beenden oder zurücknehmen.".into());
    }
    Ok(())
}
impl Basis {
    pub fn from(p: &Plan, ids: Set<u32>) -> R<Self> {
        editable(p)?;
        if ids.is_empty() {
            return Err("Im Plan eine Wand, Linie oder Gruppe wählen.".into());
        }
        let mut roots = ids.clone();
        let mut sources = Map::new();
        for i in &p.doc.items {
            let child = i.kind.is_opening() && ids.contains(&i.host);
            if child {
                roots.remove(&i.id);
            }
            if ids.contains(&i.id) || child {
                sources.insert(i.id, i.clone());
            }
        }
        if ids.iter().any(|id| !sources.contains_key(id)) {
            return Err("Die Auswahl enthält unbekannte Bauteile.".into());
        }
        let ids: Set<_> = sources.keys().copied().collect();
        let new_ids = p.new_group_ids(&ids, true);
        let keys = ids
            .iter()
            .map(|&id| (id, p.book.identity.part("item", id)))
            .collect();
        Ok(Self {
            ids,
            roots,
            sources,
            new_ids,
            keys,
            rev: p.revision.current(),
            floor: p.book.identity.part("storey", p.book.index()),
            uid: p.book.meta.uid.clone(),
            selection: selection(p),
        })
    }
    pub fn selected(p: &Plan) -> R<Self> {
        Self::from(p, selection(p))
    }
    pub fn check(&self, p: &Plan) -> R<()> {
        editable(p)?;
        if self.uid != p.book.meta.uid
            || self.rev != p.revision.current()
            || self.floor != p.book.identity.part("storey", p.book.index())
            || self.selection != selection(p)
            || self
                .keys
                .iter()
                .any(|(&id, k)| k != &p.book.identity.part("item", id))
            || self.sources
                != p.doc
                    .items
                    .iter()
                    .filter(|i| self.ids.contains(&i.id))
                    .map(|i| (i.id, i.clone()))
                    .collect()
        {
            return Err(
                "Die Auswahl oder das Projekt hat sich geändert. Umformen neu starten.".into(),
            );
        }
        Ok(())
    }
    pub fn first(&self) -> &Item {
        &self.sources[self.roots.first().unwrap()]
    }
    fn linear(&self) -> R<&Item> {
        let i = self.first();
        if self.roots.len() != 1 || !matches!(i.kind, Kind::Line | Kind::Wall) {
            return Err("Dafür genau eine Wand oder Linie wählen. Ihre Öffnungen gehen mit.".into());
        }
        Ok(i)
    }
    pub fn preview(&self, p: &Plan, request: Request) -> R<Preview> {
        let mut v = Preview {
            next: Map::new(),
            copies: Map::new(),
            hosts: Vec::new(),
            fixed: Vec::new(),
            chosen: self.roots.clone(),
            following: Set::new(),
            interrupted: Vec::new(),
        };
        match request.act {
            Act::Split { at } => {
                let i = self.linear()?;
                if !at.is_finite() || at < 0.001 - EPS || at > len(i) - 0.001 + EPS {
                    return Err(format!(
                        "Teilpunkt zwischen 1 mm und {} ab A setzen.",
                        mm(len(i) - 0.001)
                    ));
                }
                let m = i.a + unit(i) * at;
                let id = self.new_ids[&i.id];
                v.copies.insert(i.id, id);
                v.chosen.insert(id);
                v.next.insert(i.id, Item { b: m, ..i.clone() });
                v.next.insert(
                    id,
                    Item {
                        id,
                        a: m,
                        ..i.clone()
                    },
                );
                for o in self.sources.values().filter(|o| o.kind.is_opening()) {
                    let (a, b) = (dot(o.a - i.a, unit(i)), dot(o.b - i.a, unit(i)));
                    if a.min(b) < at - EPS && a.max(b) > at + EPS {
                        return Err(format!(
                            "Der Schnitt trifft {}. Vor {} oder nach {} teilen.",
                            desc(o),
                            mm(a.min(b)),
                            mm(a.max(b))
                        ));
                    }
                    if a.min(b) >= at - EPS {
                        v.next.insert(
                            o.id,
                            Item {
                                host: id,
                                ..o.clone()
                            },
                        );
                    }
                }
            }
            Act::Extend { delta, start } => {
                let i = self.linear()?;
                if !delta.is_finite() || delta.abs() < EPS || len(i) + delta < 0.001 - EPS {
                    return Err(
                        "Eine Länge ungleich null eingeben. Mindestens 1 mm Bauteil muss bleiben."
                            .into(),
                    );
                }
                let h = if start {
                    Item {
                        a: i.a - unit(i) * delta,
                        ..i.clone()
                    }
                } else {
                    Item {
                        b: i.b + unit(i) * delta,
                        ..i.clone()
                    }
                };
                v.next.insert(i.id, h.clone());
                for o in self.sources.values().filter(|o| o.kind.is_opening()) {
                    if [o.a, o.b].into_iter().any(|pt| {
                        let t = dot(pt - h.a, unit(&h));
                        t < -EPS || t > len(&h) + EPS
                    }) {
                        return Err(format!("Die gekürzte Wand würde {} abschneiden.", desc(o)));
                    }
                }
            }
            Act::Map { op, copy } => {
                op.validate().map_err(|_| {
                    "Bezug und Maße prüfen. Der Rahmen und der Versatz brauchen eine Ausdehnung."
                })?;
                if copy {
                    v.copies = self.new_ids.clone();
                    v.chosen = self.roots.iter().map(|id| self.new_ids[id]).collect();
                }
                let change = |pt: Pt| -> Pt {
                    let q = pos(op.apply(xy(pt)));
                    if q.dist(pt) < 1e-10 {
                        pt
                    } else {
                        q
                    }
                };
                for i in self.sources.values() {
                    let mut n = Item {
                        a: change(i.a),
                        b: change(i.b),
                        ..i.clone()
                    };
                    if atom(i) {
                        n.b = n.a;
                    }
                    if copy {
                        n.id = self.new_ids[&i.id];
                        n.host = *self.new_ids.get(&i.host).unwrap_or(&i.host);
                    }
                    match op {
                        Change::Reflect { .. } => {
                            // Die linke Seite der Wand bleibt außen. Der Bandpunkt der Tür bleibt A.
                            if i.kind == Kind::Wall {
                                std::mem::swap(&mut n.a, &mut n.b)
                            }
                            if i.kind == Kind::Door {
                                n.back_swing = !n.back_swing
                            }
                        }
                        Change::Stretch { .. } => {
                            if i.kind.is_opening() {
                                let ma = op.includes(xy(i.a));
                                let mb = op.includes(xy(i.b));
                                if ma != mb {
                                    return Err(format!("Der Rahmen schneidet {}. Beide Enden einschließen oder freilassen.",desc(i)));
                                }
                                if let Some(w) = self.sources.get(&i.host) {
                                    let next = Item {
                                        a: change(w.a),
                                        b: change(w.b),
                                        ..w.clone()
                                    };
                                    let a = op.includes(xy(w.a));
                                    let b = op.includes(xy(w.b));
                                    if a || b {
                                        if len(&next) < 0.001 - EPS {
                                            return Err(format!("{} ist zu kurz.", desc(w)));
                                        }
                                        if a != b && dot(unit(&next), unit(w)) <= EPS {
                                            return Err(format!("{} würde umklappen. Für größere Richtungswechsel drehen.",desc(w)));
                                        }
                                        let (at, now) = if a == ma {
                                            (w.a, next.a)
                                        } else {
                                            (w.b, next.b)
                                        };
                                        n.a = now + unit(&next) * dot(i.a - at, unit(w));
                                        n.b = now + unit(&next) * dot(i.b - at, unit(w));
                                    }
                                }
                            }
                        }
                        Change::Rotate { .. } => {}
                    }
                    if copy || n != *i {
                        v.next.insert(n.id, n);
                    }
                }
            }
        }
        if !request.act.copying() && !matches!(request.act, Act::Split { .. }) {
            super::folge::neighbors(p, self, request, &mut v)?;
        }
        for i in self.sources.values().filter(|o| o.kind.is_opening()) {
            let id = if request.act.copying() {
                self.new_ids[&i.id]
            } else {
                i.id
            };
            let o = v.next.get(&id).unwrap_or(i);
            v.hosts.push((id, i.host, o.host));
            if o.a == i.a && o.b == i.b {
                v.fixed.push(id)
            }
        }
        if v.next.is_empty() {
            return Err("Kein Punkt ändert sich. Achse oder Maß anpassen.".into());
        }
        Ok(v)
    }
}

/// Änderungen an Geschossen außerhalb der Auswahl sind hier nicht stillschweigend zulässig.
/// Der Beleg enthält nur betroffene Zeilen, das geprüfte Modell bleibt temporär.
impl Receipt {
    fn calculate(p: &Plan, b: &Basis, request: Request) -> R<(Self, Doc, Book)> {
        b.check(p)?;
        if matches!(request.act, Act::Split { .. }) {
            p.book.constraints.check_division(&b.ids)?;
        }
        let mut v = b.preview(p, request)?;
        let mut d = p.doc.clone();
        let mut book = p.book.clone();
        let mut seen = Set::new();
        for i in &mut d.items {
            if let Some(q) = v.next.get(&i.id) {
                if i.kind != q.kind || v.copies.values().any(|id| *id == i.id) {
                    return Err("Kennung des neuen Bauteils bereits vorhanden.".into());
                }
                seen.insert(i.id);
                *i = q.clone();
            }
        }
        let created = v.copies.values().copied().collect::<Set<_>>();
        let mut extra = v
            .next
            .values()
            .filter(|x| !seen.contains(&x.id))
            .cloned()
            .collect::<Vec<_>>();
        if extra.len() != created.len() || extra.iter().any(|x| !created.contains(&x.id)) {
            return Err("Die Zählung der neuen Teile stimmt nicht mehr.".into());
        }
        extra.sort_by_key(|i| i.kind.is_opening());
        d.items.extend(extra);
        for (&old, &new) in &v.copies {
            book.types.copy(old, new);
            book.freiraeume.kopieren(old, new); // DET-02
            if let Some(foot) = p.book.feet.get(&old) { book.feet.insert(new, *foot); }
            if let Some(s) = p.book.walls.get(&old) {
                book.walls.insert(new, s.clone());
            }
            if let Some(s) = p.book.windows.get(&old) {
                book.windows.insert(new, s.clone());
            }
        }
        kern::validate(&d)?;
        book.sync(&d);
        crate::bindungen::follow(&p.doc, &p.book, &mut d, &mut book)?;
        if p.book.house != book.house {
            return Err(
                "Eine Bindung würde ein weiteres Geschoss ändern. Zuerst die Maßbezüge prüfen."
                    .into(),
            );
        }
        let old = p.doc.items.iter().map(|i| (i.id, i)).collect::<Map<_, _>>();
        let mut before = Map::new();
        let mut keys = Map::new();
        for i in &d.items {
            if let Some(planned) = v.next.get(&i.id) {
                if i != planned {
                    return Err(format!("Eine Bindung würde die gewünschte Lage von {} verändern. Zuerst die Bindung anpassen.",desc(i)));
                }
            }
            if let Some(&start) = old.get(&i.id) {
                if start != i {
                    before.insert(i.id, start.clone());
                    keys.insert(i.id, p.book.identity.key(&format!("item/{}", i.id)));
                    if !v.next.contains_key(&i.id) {
                        v.following.insert(i.id);
                        v.next.insert(i.id, i.clone());
                    }
                }
            } else if !created.contains(&i.id) {
                return Err(
                    "Eine Bindung erfordert ein zusätzliches Maß. Zuerst die Bindungen prüfen."
                        .into(),
                );
            }
        }
        if before.is_empty() && created.is_empty() {
            return Err("Kein Objekt verändert.".into());
        }
        super::folge::conflicts(&d, &v.next)?;
        let changed_walls = v
            .next
            .values()
            .filter(|i| i.kind == Kind::Wall)
            .map(|i| i.id)
            .collect::<Set<_>>();
        for i in d.items.iter().filter(|o| {
            o.kind.is_opening() && (v.next.contains_key(&o.id) || changed_walls.contains(&o.host))
        }) {
            if book.walls.contains_key(&i.host) || book.windows.contains_key(&i.id) {
                crate::korrektur::details(&d, &book, i)
                    .map_err(|why| format!("{} · {why}", desc(i)))?;
            }
        }
        crate::identitaet::reconcile(&p.doc, &p.book, &d, &mut book);
        let book = Plan::checked_identified(&p.doc, &p.book, &d, book)?;
        if created.is_empty() {
            crate::detail::validate_geometry_edit(&d, &book)?;
        }
        let (d, book) = if created.is_empty() {
            (d, book)
        } else {
            let entries = book.identity.entries(&d, &book);
            crate::detail::from_registered(d, book, entries)?
        };
        let report = Self {
            rev: b.rev,
            request,
            preview: v,
            before,
            rooms: p.book.rooms != book.rooms,
            network: p.book.network != book.network,
            references: p.book.references != book.references,
            keys,
        };
        Ok((report, d, book))
    }
    pub fn prepare(p: &Plan, b: &Basis, request: Request) -> R<Self> {
        Self::calculate(p, b, request).map(|(r, ..)| r)
    }
    pub fn apply(&self, p: &mut Plan, b: &Basis, request: Request) -> R<()> {
        if request != self.request {
            return Err("Die Maße wurden geändert. Bitte nochmals prüfen.".into());
        }
        let (current, d, book) = Self::calculate(p, b, request)?;
        if current != *self {
            return Err("Die Änderungsfolgen haben sich geändert. Bitte nochmals prüfen.".into());
        }
        p.install_ready(d, book, true);
        p.out.local = None;
        p.out.last_folder.clear();
        p.tool(crate::app::Tool::Select);
        if self.preview.chosen.len() == 1 {
            p.select(self.preview.chosen.first().copied())
        } else {
            p.start_group(&self.preview.chosen.iter().copied().collect::<Vec<_>>())
        }
        p.note(
            format!(
                "{} · {} Objekte. Strg+Z nimmt alles gemeinsam zurück.",
                request.act.phrase(),
                self.preview.next.len()
            ),
            false,
        );
        Ok(())
    }
}
