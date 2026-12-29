//! Umordnung des Geschossstapels. Ein Eintrag im Anordnungsvektor ist die
//! bisherige Position eines Geschosses, None bezeichnet eine neue leere Ebene.
//! Ein Name oder eine Position wird nie als Ersatz für die Kennung benutzt.
use crate::{
    app::{find, Plan, Tool},
    detail::Book,
    gebaeude::{elevation, Floor, House, MAX_LEVELS},
    kern::Doc,
};
use std::collections::HashSet;
type Result<T> = std::result::Result<T, String>;
pub(crate) mod dialog;
#[cfg(test)]
mod tests;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Mode {
    Insert,
    Move,
    Remove,
}
use Mode::*;
#[derive(Clone, Debug)]
pub(super) struct Request {
    pub mode: Mode,
    pub source: usize,
    /// Position im Ziel, vom untersten Geschoss an gezählt.
    pub destination: usize,
    pub name: String,
    pub clear: f64,
}
impl Request {
    fn new(h: &House) -> Self {
        Self {
            mode: Insert,
            source: h.active,
            destination: 0,
            name: String::new(),
            clear: h.levels[h.active].clear,
        }
    }
    fn order(&self, h: &House) -> Result<Vec<Option<usize>>> {
        let n = h.levels.len();
        if self.source >= n {
            return Err("Das gewählte Geschoss fehlt.".into());
        }
        let mut order: Vec<_> = (0..n).map(Some).collect();
        match self.mode {
            Insert => {
                if self.destination > n || n >= MAX_LEVELS {
                    return Err(format!(
                        "Höchstens {MAX_LEVELS} Geschosse. Einfügeposition prüfen."
                    ));
                }
                if !(0.5..=100.).contains(&self.clear) {
                    return Err("Die lichte Höhe muss zwischen 0,50 und 100 m liegen.".into());
                }
                order.insert(self.destination, None);
            }
            Move => {
                if self.destination >= n || self.destination == self.source {
                    return Err("Eine andere Zielposition für das gewählte Geschoss wählen.".into());
                }
                let level = order.remove(self.source);
                order.insert(self.destination, level);
            }
            Remove => {
                if n < 2 || self.source == h.datum.ground {
                    return Err("Das Erdgeschoss gibt den Höhenbezug vor. Bei Bedarf zuerst einen anderen EG-Bezug festlegen.".into());
                }
                order.remove(self.source);
            }
        }
        Ok(order)
    }
}
#[derive(Clone)]
pub(crate) struct Row {
    pub before: String,
    pub after: String,
    pub points: usize,
    pub delta: Option<f64>,
    pub focus: bool,
}
pub(crate) struct Change {
    original: (Doc, Book),
    next: (Doc, Book),
    pub title: String,
    pub rows: Vec<Row>,
    pub notes: Vec<String>,
    pub apply: String,
    pub destructive: bool,
}
impl Change {
    pub(crate) fn ready(self, p: &Plan) -> Result<(Doc, Book, String)> {
        p.stack_ready()?;
        if self.original.0 != p.doc || self.original.1 != p.book {
            return Err("Modell seit der Vorschau geändert. Erneut prüfen.".into());
        }
        Ok((self.next.0, self.next.1, self.title))
    }
}
fn levels(h: &House, i: usize) -> String {
    format!("{} · {}", h.name(i), elevation(h.z(i)))
}
fn movement(m: f64) -> String {
    format!("{:+.0} mm", 1000. * m)
}
fn update_stairs(
    old: &House,
    h: &mut House,
    positions: &[Option<usize>],
    notes: &mut Vec<String>,
) -> Result<()> {
    let get = |i: usize| positions.get(i).copied().flatten();
    let pair = |lo: usize| match (get(lo), lo.checked_add(1).and_then(get)) {
        (Some(a), Some(b)) if a + 1 == b => Some(a),
        _ => None,
    };
    h.stairs.clear();
    for s in &old.stairs {
        let i = s.lower;
        let mut v = s.clone();
        let upper = i
            .checked_add(1)
            .filter(|n| *n < old.levels.len())
            .ok_or("Ungültiger Treppenbezug.")?;
        let label = format!("Treppe {} → {}", old.name(i), old.name(upper));
        if get(i).is_none() || get(upper).is_none() {
            notes.push(format!("{label} und zugehörige Deckenöffnung entfallen."));
            continue;
        }
        v.lower=pair(i).ok_or_else(||format!("{label} würde getrennt oder umgekehrt. Den Lauf zuerst im Treppenwerkzeug anpassen oder entfernen."))?;
        let step = v.rise(h) - s.rise(old);
        let head = v.air(h) - s.air(old);
        if step.abs() > 1e-8 || head.abs() > 1e-8 {
            notes.push(format!(
                "{label} · Steigung {} · Durchgang {}",
                movement(step),
                movement(head)
            ));
        }
        h.stairs.push(v);
    }
    h.stairs.sort_by_key(|s| s.lower);
    h.stair_log.retain_mut(|record| {
        for s in [
            &mut record.original,
            &mut record.proposed,
            &mut record.applied,
        ]
        .into_iter()
        .flatten()
        {
            let Some(i) = pair(s.lower) else { return false };
            s.lower = i;
        }
        true
    });
    let count = old.stair_log.len() - h.stair_log.len();
    if count > 0 {
        notes.push(format!(
            "Entfallende Treppenprotokolle im neuen Stand · {count}"
        ))
    }
    Ok(())
}
pub(super) fn prepare(doc: Doc, book: Book, r: &Request) -> Result<Change> {
    let old = book
        .house
        .as_ref()
        .ok_or("Das Projekt enthält noch kein Gebäude.")?;
    old.check(&doc)?;
    let order = r.order(old)?;
    let mut positions = vec![None; old.levels.len()];
    for (j, prior) in order.iter().enumerate() {
        if let Some(i) = prior {
            positions[*i] = Some(j);
        }
    }
    let mut next = book.clone();
    let mut notes = Vec::new();
    let mut rows = Vec::new();
    let h = next.house.as_mut().unwrap();
    let erased = if r.mode == Remove {
        Some(r.source)
    } else {
        None
    };
    let mut floors = std::mem::take(&mut h.levels);
    floors[old.active].plan = doc.clone().into();
    let mut tagged: Vec<_> = floors.into_iter().map(Some).collect();
    for &source in &order {
        h.levels.push(match source {
            Some(i) => tagged[i].take().ok_or("Doppelte Geschossposition.")?,
            None => Floor {
                clear: r.clear,
                plate: old.levels[r.source].plate.clone(),
                plan: Default::default(),
            },
        })
    }
    h.active = match r.mode {
        Insert | Move => r.destination,
        Remove => positions[old.active].unwrap_or_else(|| r.source.saturating_sub(1)),
    };
    let mut drawing: Doc = std::mem::take(&mut h.levels[h.active].plan).into();
    h.datum.ground = positions[old.datum.ground].ok_or("Der Bezug zum Erdgeschoss fehlt.")?;
    h.datum.names = old
        .datum
        .names
        .iter()
        .filter_map(|(&k, v)| positions[k].map(|i| (i, v.clone())))
        .collect();
    if r.mode == Insert {
        let name = r.name.trim();
        if !name.is_empty() {
            h.datum.names.insert(r.destination, name.to_owned());
        }
        notes.push(format!(
            "Leeres Geschoss mit Plattenkontur und Aufbau aus {}. Lichte Höhe {:.0} mm.",
            old.name(r.source),
            r.clear * 1000.
        ));
    }
    for p in &mut h.datum.planes {
        if let Some(ix) = p.anchor {
            p.anchor = Some(positions[ix].ok_or_else(|| {
                format!(
                    "Bezugsebene „{}“ folgt {}. Vor dem Löschen den Anker ändern.",
                    p.label,
                    old.name(ix)
                )
            })?);
        }
    }
    h.datum.validate(order.len())?;
    for (a, b) in old.datum.planes.iter().zip(&h.datum.planes) {
        let diff = h.plane_z(b) - old.plane_z(a);
        if diff.abs() > 1e-8 {
            notes.push(format!(
                "{} · {} → {}",
                a.label,
                elevation(old.plane_z(a)),
                elevation(h.plane_z(b))
            ))
        }
    }
    update_stairs(old, h, &positions, &mut notes)?;
    h.check(&drawing)?;
    if order.last().copied().flatten() != Some(old.levels.len() - 1) {
        notes.push(
            "Das oberste Geschoss ändert sich. Dachkontur und Anschlüsse an die Attika prüfen."
                .into(),
        )
    }
    if order[0] != Some(0) {
        notes.push(
            "Unterstes Geschoss geändert. Gründung, Bodenplatte und Abdichtung prüfen.".into(),
        )
    }
    if (h.top() - old.top()).abs() > 1e-8 {
        notes.push(format!(
            "Dach · {} → {}",
            elevation(old.top()),
            elevation(h.top())
        ))
    }
    let title = match r.mode {
        Insert => format!("{} einfügen", h.name(r.destination)),
        Move => format!(
            "{} an Position {} verschieben",
            old.name(r.source),
            r.destination + 1
        ),
        Remove => format!("{} löschen", old.name(r.source)),
    };
    for (j, &from) in order.iter().enumerate().rev() {
        rows.push(Row {
            before: from.map_or_else(|| "Neu".into(), |i| levels(old, i)),
            after: levels(h, j),
            delta: from.map(|i| h.z(j) - old.z(i)),
            points: h.doc(&drawing, j).items.len(),
            focus: from.is_none() || from == Some(r.source) && r.mode == Move,
        })
    }
    if let Some(i) = erased {
        let ids: HashSet<_> = old.doc(&doc, i).items.iter().map(|item| item.id).collect();
        rows.insert(
            rows.len().saturating_sub(i),
            Row {
                before: levels(old, i),
                after: "Entfällt".into(),
                points: ids.len(),
                delta: None,
                focus: true,
            },
        );
        notes.push(format!("{} Zeichnungsobjekte und eine Platte entfallen. Messungen und Quellbelege bleiben erhalten.",ids.len()));
        let len = next.history.len();
        next.history.retain(|v| {
            ![v.id, v.wall, v.source.id, v.source.wall]
                .iter()
                .any(|id| ids.contains(id))
        });
        if len != next.history.len() {
            notes.push(format!(
                "Entfallende Detailrevisionen · {}",
                len - next.history.len()
            ))
        }
    }
    next.identity = book
        .identity
        .reordered(&doc, &book, &drawing, &next, &order)?;
    let rooms = next.rooms.reorder_levels(&positions);
    let links = next.network.reorder_levels(&book, &positions)?;
    let (pages, orphans) = next.sheets.reorder_levels(&book, &positions);
    notes.push(format!("Geänderte Positionen · {rooms} Raumstempel · {links} Technikpunkte · {pages} Planansichten"));
    if links > 0 {
        notes.push("Leitungslängen, Steigstränge und zugehörige Berechnungen prüfen.".into());
    }
    match orphans{
        0=>(),
        1=>notes.push("Eine Ansicht verliert den Geschossbezug. Das betroffene Blatt vor der Ausgabe neu zuordnen.".into()),
        _=>notes.push(format!("{orphans} Ansichten verlieren den Geschossbezug. Betroffene Blätter vor der Ausgabe neu zuordnen.")),
    }
    // BIM-16: Rampen, Schächte und Aufzüge folgen der neuen Ordnung.
    notes.extend(crate::erschliessung::Erschliessung::umordnen(&mut next, &positions)?);
    notes.extend(crate::halle::Hallenbau::umordnen(&mut next, &positions)?); // BIM-42
    notes.extend(crate::balkon::Balkone::umordnen(&mut next, &positions)); // BIM-32
    notes.extend(crate::schornstein::umordnen(&mut next, &positions)?); // BIM-37
    crate::fussbodenheizung::umordnen(&mut next, &positions)?; // HEI-03
    notes.extend(crate::tragwerksumbau::Abfangungen::umordnen(&mut next, &positions)); // STR-09
    crate::stabmodell::umordnen(&mut next, &positions); // STR-02
    next.sync(&drawing);
    next.references.bind_ids(&next.identity);
    next.volumes.validate_levels(&next)?;
    next.sketches.levels(&next)?;
    if !next.cuts.is_empty() {
        notes.extend(next.cuts.effects(&book, &next)?);
    }
    crate::bindungen::follow(&doc, &book, &mut drawing, &mut next)?;
    let mut network = std::mem::take(&mut next.network);
    network.update(&drawing, &next)?;
    next.network = network;
    crate::raumdaten::reconcile(&doc, &book, &drawing, &mut next);
    crate::detail::validate_geometry_edit(&drawing, &next)?;
    if next.rooms.pending() > book.rooms.pending() {
        notes.push(format!(
            "Raumzuordnungen zur Prüfung · {}",
            next.rooms.pending() - book.rooms.pending()
        ))
    }
    let apply = match r.mode {
        Insert => "Geschoss einfügen",
        Move => "Reihenfolge übernehmen",
        Remove => "Geschoss löschen",
    };
    Ok(Change {
        original: (doc, book),
        next: (drawing, next),
        title,
        rows,
        notes,
        apply: apply.into(),
        destructive: r.mode == Remove,
    })
}
impl Plan {
    fn stack_ready(&self) -> Result<()> {
        self.floor_change_ready()?;
        if self.st.job.is_some()
            || self
                .st
                .edit
                .as_ref()
                .is_some_and(|e| e.changed() || e.place || e.a.is_some())
        {
            return Err("Den Treppenentwurf vor der Umordnung abschließen oder verwerfen.".into());
        }
        if self.out.job.is_some()
            || self.out.preview.is_some()
            || self.out.package_open
            || self.out.fix.is_some()
        {
            return Err("Die laufende Ausgabe vor der Umordnung abschließen.".into());
        }
        if self.ng.busy.is_some() || !self.ng.queue.is_empty() || !self.ng.drafts.is_empty() {
            return Err("Offene Detailaufträge zuerst prüfen oder verwerfen.".into());
        }
        Ok(())
    }
    pub(crate) fn finish_stack(&mut self, change: Change) -> Result<()> {
        let selection = self.sel;
        let title = self.commit_stack(change)?;
        self.view.overview();
        let selected = selection.filter(|id| find(&self.doc, *id).is_some());
        self.st.edit = None;
        self.st.error.clear();
        if find(self.book.plan(&self.doc, self.ng.id), self.ng.id).is_none() {
            self.ng.id = 0;
        }
        self.campaign
            .chosen
            .retain(|id| find(self.book.plan(&self.doc, *id), *id).is_some());
        if self.campaign.chosen.is_empty() {
            self.campaign.review = false
        }
        self.tool(Tool::Select);
        self.select(selected);
        self.section.cache = None;
        self.out.local = None;
        self.tech = Default::default();
        self.ng.agenda = false;
        self.height = self.current_height();
        self.fit = true;
        self.perspective = true;
        self.note(
            format!("{title} · Übernommen. Strg+Z macht den gesamten Schritt rückgängig."),
            false,
        );
        Ok(())
    }
}
