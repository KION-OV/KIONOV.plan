//! Sichtbare Geometrie für kleine lokale Modelle. Nur ganze Objekte übergeben.
//! Die Berechtigungen stammen aus der lokalen Auswahl, nie aus der Antwort.
use super::{apply, versatz::Versatz, Doc, Op, CONTEXT_LIMIT, RULES};
use crate::kern::{validate, Item, Kind, Pt};
use serde_json::json;
use std::collections::{HashMap, HashSet};

pub(crate) const FULL_ITEMS: usize = 48;
const MAX_SHOWN: usize = 24;
const GEOMETRY_BYTES: usize = 4608;
const PARTIAL: &str = r#"Der Kontext ist ein AUSSCHNITT, nicht der gesamte Plan. selected ist das gewählte Objekt. Die ID in scope.wall bezeichnet seine Wand. scope.editable sind die einzigen bearbeitbaren bestehenden IDs. Übrige Objekte dienen der Orientierung. Fehlende Objekte und freie Kennungen nicht erraten. Für globale oder unklare Aufträge stelle eine Rückfrage.
Bei Öffnungen ist host ausdrücklich als gezeigte Wand-ID anzugeben, auch bei set. Keine automatische Wandsuche. Neue Objekte mit id 0 anlegen. Nur wenn du eine neue Wand später referenzieren musst, verwende für sie scope.free_id und lege sie zuerst an. Ändere ausschließlich die verlangten Objekte."#;

pub(super) struct Kontext {
    pub text: String,
    pub count: usize,
    mode: Modus,
}
enum Modus {
    Plan,
    Gruppe(Scope),
    Einzelversatz(Versatz),
}
struct Scope {
    visible: HashSet<u32>,
    editable: HashSet<u32>,
    wall: Option<u32>,
}
fn distance(i: &Item, center: Pt) -> f64 {
    let ab = i.b - i.a;
    let v = center - i.a;
    let length2 = ab.x * ab.x + ab.y * ab.y;
    match i.kind {
        Kind::Circle => (center.dist(i.a) - length2.sqrt()).abs(),
        Kind::Light | Kind::Air => center.dist(i.a),
        _ => {
            let t = ((ab.x * v.x + ab.y * v.y) / length2.max(1e-18)).clamp(0., 1.);
            center.dist(i.a + ab * t)
        }
    }
}
/// Die Nachbarn sind deterministisch geordnet. Von jeder gezeigten Öffnung
/// muss auch die zugehörige Wand im Kontext stehen.
struct Slice<'a> {
    items: Vec<&'a Item>,
    shown: HashSet<u32>,
    bytes: usize,
}
impl<'a> Slice<'a> {
    fn insert(&mut self, item: &'a Item) -> bool {
        if self.shown.contains(&item.id) {
            return true;
        }
        if self.items.len() >= MAX_SHOWN {
            return false;
        }
        let len = serde_json::to_vec(item).map_or(usize::MAX, |v| v.len() + 1);
        if len > GEOMETRY_BYTES - self.bytes {
            return false;
        }
        self.bytes += len;
        self.shown.insert(item.id);
        self.items.push(item);
        true
    }
}
impl Kontext {
    pub fn new(doc: &Doc, selected: Option<u32>, request: &str) -> Result<Self, String> {
        let request = request.trim();
        if request.is_empty() || request.chars().count() > 4000 {
            return Err("Gib einen Auftrag mit 1 bis 4000 Zeichen ein.".into());
        }
        let chosen = selected
            .map(|id| {
                doc.items
                    .iter()
                    .find(|i| i.id == id)
                    .ok_or("Das gewählte Objekt fehlt. Wähle es erneut aus.")
            })
            .transpose()?;
        validate(doc)?;
        let total = doc.items.len();
        if let Some(item) = chosen.filter(|i| i.kind.is_opening()) {
            if let Some(shift) = Versatz::new(item, request)? {
                return Ok(Self {
                    text: json!({"selected":{"id":item.id,"kind":item.kind},"request":request})
                        .to_string(),
                    count: 1,
                    mode: Modus::Einzelversatz(shift),
                });
            }
        }
        if total <= FULL_ITEMS {
            let text = json!({"doc":doc,"selected":selected,"request":request}).to_string();
            if text.len() <= CONTEXT_LIMIT {
                return Ok(Self {
                    text,
                    count: total,
                    mode: Modus::Plan,
                });
            }
        }
        let chosen = chosen.ok_or(
            "Wähle im großen Plan zuerst das betroffene Objekt aus. Die lokale KI erhält dessen Umgebung.",
        )?;
        let root = if chosen.kind.is_opening() {
            chosen.host
        } else {
            chosen.id
        };
        let all: HashMap<_, _> = doc.items.iter().map(|i| (i.id, i)).collect();
        let anchor = all[&root];
        let center = match chosen.kind {
            Kind::Circle | Kind::Light | Kind::Air => chosen.a,
            _ => (chosen.a + chosen.b) * 0.5,
        };
        let mut slice = Slice {
            items: vec![],
            shown: HashSet::new(),
            bytes: 0,
        };
        slice.insert(chosen);
        slice.insert(anchor);
        let mut family = Vec::new();
        let mut neighbors = Vec::new();
        for i in &doc.items {
            if i.id == root {
                continue;
            }
            let rank = (distance(i, center), i);
            if i.host == root {
                family.push(rank)
            } else {
                neighbors.push(rank)
            }
        }
        let order =
            |a: &(f64, &Item), b: &(f64, &Item)| a.0.total_cmp(&b.0).then(a.1.id.cmp(&b.1.id));
        family.sort_unstable_by(order);
        // Bei sehr langen Fensterbändern bleiben Plätze für Nachbarbauteile
        // frei. Dann ist die Wand selbst gegen Änderungen gesperrt.
        let reserve = neighbors.len().min(5);
        for &(_, i) in &family {
            if slice.items.len() >= MAX_SHOWN - reserve {
                break;
            }
            if !slice.insert(i) {
                break;
            }
        }
        let shown_openings = family
            .iter()
            .filter(|(_, i)| slice.shown.contains(&i.id))
            .count();
        let complete = shown_openings == family.len();
        let editable: Vec<_> = slice
            .items
            .iter()
            .filter(|i| i.id != root || complete)
            .map(|i| i.id)
            .collect();
        if editable.is_empty() {
            return Err("Die Wand hat zu viele Öffnungen für eine vollständige Bearbeitung. Wähle ein Fenster oder eine Tür direkt aus.".into());
        }
        neighbors.sort_unstable_by(order);
        for (_, i) in neighbors {
            if slice.items.len() >= MAX_SHOWN {
                break;
            }
            if i.host != 0 && !slice.insert(all[&i.host]) {
                break;
            }
            if !slice.insert(i) {
                break;
            }
        }
        let free = (1..=total as u32 + 1).find(|id| !all.contains_key(id));
        let wall = (anchor.kind == Kind::Wall).then_some(root);
        let count = slice.items.len();
        let text = json!({"selected":selected,"request":request,"doc":{"items":slice.items},
            "scope":{"mode":"selection","partial":true,"total":total,"shown":count,
                "wall":wall,"openings":family.len(),"shown_openings":shown_openings,
                "editable":editable,"free_id":free}
        })
        .to_string();
        if text.len() > CONTEXT_LIMIT {
            return Err("Bitte kürze den Auftrag. Der Ausschnitt bleibt unverändert.".into());
        }
        Ok(Self {
            text,
            count,
            mode: Modus::Gruppe(Scope {
                visible: slice.shown,
                editable: editable.into_iter().collect(),
                wall,
            }),
        })
    }
    pub fn partial(&self) -> bool {
        !matches!(self.mode, Modus::Plan)
    }
    pub fn shift(&self) -> Option<&Versatz> {
        if let Modus::Einzelversatz(shift) = &self.mode {
            Some(shift)
        } else {
            None
        }
    }
    pub fn rules(&self) -> String {
        match &self.mode {
            Modus::Einzelversatz(_) => super::versatz::RULES.to_owned(),
            Modus::Gruppe(_) => format!("{RULES}\n\n{PARTIAL}"),
            Modus::Plan => RULES.to_owned(),
        }
    }
    pub fn check(&self, doc: &Doc, ops: Vec<Op>) -> Result<Vec<Op>, String> {
        if self.shift().is_some() {
            return Err("Für diese Öffnung wird nur ein einzelner Versatz geprüft.".into());
        }
        if let Modus::Gruppe(scope) = &self.mode {
            scope.references(doc, &ops)?;
            let next = apply(doc, &ops)?;
            scope.guard(doc, &next)?;
            // Die Oberfläche kann an einer versetzten Wand weitere Achsen
            // mitführen. Auch in diesem Modus kein unsichtbares Objekt ändern.
            if ops.iter().any(|op| match op {
                Op::Set { item } => item.kind == Kind::Wall,
                Op::Move { id, .. } => doc
                    .items
                    .iter()
                    .any(|i| i.id == *id && i.kind == Kind::Wall),
                _ => false,
            }) {
                let linked = crate::anschluss::apply(doc, &ops, true)?;
                scope.guard(doc, &linked)?;
            }
        } else {
            apply(doc, &ops)?;
        }
        Ok(ops)
    }
}
impl Scope {
    fn references(&self, doc: &Doc, ops: &[Op]) -> Result<(), String> {
        let reserved: HashSet<_> = doc.items.iter().map(|i| i.id).collect();
        let mut active: HashMap<u32, (Kind, u32)> = doc
            .items
            .iter()
            .filter(|i| self.editable.contains(&i.id) || Some(i.id) == self.wall)
            .map(|i| (i.id, (i.kind, i.host)))
            .collect();
        let mut declared = HashSet::new();
        for (i, op) in ops.iter().enumerate() {
            let step = i + 1;
            let target = match op {
                Op::Set { item } => Some(item.id),
                Op::Move { id, .. } | Op::Delete { id } => Some(*id),
                Op::Add { .. } => None,
            };
            if let Some(id) = target {
                if !active.contains_key(&id)
                    || (!self.editable.contains(&id) && !declared.contains(&id))
                {
                    if Some(id) == self.wall && !self.editable.contains(&id) {
                        return Err("Diese Wand hat weitere Öffnungen außerhalb des Ausschnitts. Ändere einzelne Öffnungen oder bearbeite die Wand im Plan.".into());
                    }
                    return Err(format!("Schritt {step} – Objekt {id} ist im Ausschnitt nicht bearbeitbar. Wähle das gewünschte Objekt direkt aus."));
                }
            }
            match op {
                Op::Add { item } | Op::Set { item } => {
                    if item.kind.is_opening()
                        && (item.host == 0
                            || !active
                                .get(&item.host)
                                .is_some_and(|(k, _)| *k == Kind::Wall))
                    {
                        return Err(format!("Schritt {step} – Bezugswand {} ist im Ausschnitt nicht verfügbar. Gib die Wand-ID ausdrücklich an oder lege die Wand zuerst mit eigener ID an.",item.host));
                    }
                    if matches!(op, Op::Add { .. })
                        && item.id != 0
                        && (reserved.contains(&item.id) || !declared.insert(item.id))
                    {
                        return Err(format!("Schritt {step} – Kennung {} ist belegt. Für neue Objekte id 0 oder die angebotene freie ID verwenden.",item.id));
                    }
                    // Die vom Kern später für id=0 vergebene Kennung ist dem
                    // Modell unbekannt und daher niemals ein erlaubtes Ziel.
                    if item.id != 0 {
                        active.insert(item.id, (item.kind, item.host));
                    }
                }
                Op::Delete { id } => {
                    active.retain(|other, (_, host)| *other != *id && *host != *id);
                }
                Op::Move { .. } => {}
            }
        }
        Ok(())
    }
    fn guard(&self, doc: &Doc, next: &Doc) -> Result<(), String> {
        let after: HashMap<_, _> = next.items.iter().map(|i| (i.id, i)).collect();
        if doc
            .items
            .iter()
            .any(|i| !self.visible.contains(&i.id) && after.get(&i.id).copied() != Some(i))
        {
            return Err("Die Änderung würde weitere Bauteile außerhalb des Ausschnitts betreffen. Wähle den Anschluss direkt aus oder bearbeite ihn im Plan.".into());
        }
        Ok(())
    }
}
