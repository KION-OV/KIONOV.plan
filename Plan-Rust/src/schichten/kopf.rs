//! Erhaltene Tür- und Fensterstürze bei Änderungen an der Wand und ihren Öffnungen.
use super::*;

/// Die Wandhöhe muss die vorgesehene Sturzhöhe weiterhin aufnehmen.
/// Explizites Entfernen am Bauteil und Löschen der Öffnung bleiben möglich.
pub(crate) fn check(
    initial: &Doc,
    before: &Book,
    doc: &Doc,
    book: &Book,
    mut follows: Option<&mut Vec<String>>,
) -> Result<(), String> {
    check_cover(initial, before, doc, book)?;
    if !before
        .walls
        .values()
        .any(|s| s.lintel_mm.is_some() || s.lintels.is_some())
    {
        return Ok(());
    }
    let mut previous = HashMap::new();
    let mut heights = HashMap::new();
    for level in 0..before.house.as_ref().map_or(1, |h| h.levels.len()) {
        let floor = before
            .house
            .as_ref()
            .map_or(initial, |h| h.doc(initial, level));
        for item in &floor.items {
            if item.kind == Kind::Wall && before.walls.contains_key(&item.id) {
                heights.insert(item.id, item.height);
            } else if item.kind.is_opening() {
                if let Some(mm) = before
                    .walls
                    .get(&item.host)
                    .and_then(|s| s.opening_lintel(item))
                {
                    previous.insert(item.id, (item, mm));
                }
            }
        }
    }
    if previous.is_empty() {
        return Ok(());
    }
    for level in 0..book.house.as_ref().map_or(1, |h| h.levels.len()) {
        let floor = book.house.as_ref().map_or(doc, |h| h.doc(doc, level));
        let mut walls = HashMap::new();
        for wall in floor
            .items
            .iter()
            .filter(|w| w.kind == Kind::Wall && book.walls.contains_key(&w.id))
        {
            walls.insert(wall.id, wall);
        }
        let mut headers=HashMap::new();
        for door in floor.items.iter().filter(|o| o.kind.is_opening()) {
            let kind=if door.kind==Kind::Window{"Fenster"}else{"Tür"};
            let Some(&(old, [old_h, _])) = previous.get(&door.id) else {
                continue;
            };
            let Some([h, _]) = book
                .walls
                .get(&door.host)
                .and_then(|s| s.opening_lintel(door))
            else {
                continue;
            };
            let Some(wall) = walls.get(&door.host) else {
                continue;
            };
            let Some(&height) = heights.get(&old.host) else {
                continue;
            };
            let space = wall.height - door.sill - door.height - f64::from(h) * 0.001;
            let last = height - old.sill - old.height - f64::from(old_h) * 0.001;
            if space < -EPS && space < last - EPS {
                return Err(format!(
                    "Wand #{} · {kind} #{} · {:.1} mm fehlen über dem Sturzbereich. Wandhöhe, {kind} oder Decke anpassen.",
                    wall.id, door.id, -space * 1000.
                ));
            }
            if door.kind==Kind::Window {
                let parts=headers.entry(door.host).or_insert_with(||{
                    let openings=floor.items.iter().filter(|o|o.kind.is_opening() && o.host==door.host).collect::<Vec<_>>();
                    stuerze(floor,book,wall,&openings)
                });
                if !parts.iter().any(|t|t.tuer==Some(door.id)){
                    let past=before.plan(initial,old.host);
                    let openings=past.items.iter().filter(|o|o.kind.is_opening() && o.host==old.host).collect::<Vec<_>>();
                    if past.items.iter().find(|w|w.id==old.host).is_some_and(|w|
                        stuerze(past,before,w,&openings).iter().any(|t|t.tuer==Some(old.id))){
                        return Err(format!("Fenster #{} · Sturz verliert sein Auflager. Wandende und benachbarte Öffnungen prüfen.",door.id));
                    }
                }
            }
            if let Some(lines) = follows.as_deref_mut() {
                if (space - last).abs() > EPS {
                    lines.push(format!(
                        "Wand #{} · {kind} #{} · Abstand Sturz bis Wandkopf {:.1} → {:.1} mm",
                        wall.id,
                        door.id,
                        last * 1000.,
                        space * 1000.
                    ));
                }
            }
        }
    }
    Ok(())
}

/// Eine Änderung an Plattenrand oder Treppenloch darf den Anschluss
/// einer weiterhin als tragend geplanten raumhohen Wand nicht lösen.
fn check_cover(initial: &Doc, before: &Book, doc: &Doc, book: &Book) -> Result<(), String> {
    use crate::platte::boden::Foot;
    let (Some(old), Some(new)) = (&before.house, &book.house) else {
        return Ok(());
    };
    if before.feet.is_empty() || old.levels.len() != new.levels.len() {
        return Ok(());
    }
    for ix in 0..old.levels.len() {
        let a = old.levels.get(ix + 1).map_or(&old.roof, |f| &f.plate);
        let b = new.levels.get(ix + 1).map_or(&new.roof, |f| &f.plate);
        let deck_changed = a.outline != b.outline || !old.laeufe(ix).eq(new.laeufe(ix));
        let floor = new.doc(doc, ix);
        let prev = old.doc(initial, ix);
        let mut previous = None;
        for w in &floor.items {
            if w.kind != Kind::Wall
                || book.feet.get(&w.id) != Some(&Foot::Tragabsicht)
                || before.feet.get(&w.id) != Some(&Foot::Tragabsicht)
                || (w.height - new.levels[ix].clear).abs() > 1e-5
            {
                continue;
            }
            let indexed = previous.get_or_insert_with(|| {
                prev.items
                    .iter()
                    .filter(|p| {
                        p.kind == Kind::Wall && before.feet.get(&p.id) == Some(&Foot::Tragabsicht)
                    })
                    .map(|p| (p.id, p))
                    .collect::<HashMap<_, _>>()
            });
            let Some(&p) = indexed.get(&w.id) else {
                continue;
            };
            if (p.height - old.levels[ix].clear).abs() > 1e-5 {
                continue;
            }
            // Bei einem verschobenen, verlängerten oder verdickten Bauteil
            // kann die Überdeckung auch bei unveränderter Platte entfallen.
            if !deck_changed && w.a == p.a && w.b == p.b && w.thick == p.thick {
                continue;
            }
            if let Err(reason) = target_height(doc, book, w) {
                if target_height(initial, before, p).is_ok() {
                    return Err(format!(
                        "{} · Wand #{} verliert den Deckenanschluss. {reason}",
                        new.name(ix),
                        w.id
                    ));
                }
            }
        }
    }
    Ok(())
}
