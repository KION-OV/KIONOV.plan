//! Eine Ebene räumlicher Anschlüsse. Die weiteren Fachbindungen verarbeitet
//! anschließend der Bindungslöser gemeinsam mit der Bemaßung.
use super::*;
pub(super) fn neighbors(p: &Plan, b: &Basis, request: Request, v: &mut Preview) -> R<()> {
    let pairs = b
        .sources
        .values()
        .filter(|w| w.kind == Kind::Wall)
        .filter_map(|w| {
            let mut next = v.next.get(&w.id)?.clone();
            if matches!(
                request.act,
                Act::Map {
                    op: Change::Reflect { .. },
                    ..
                }
            ) {
                std::mem::swap(&mut next.a, &mut next.b);
            }
            Some((w, next))
        })
        .collect::<Vec<_>>();
    if pairs.is_empty() {
        return Ok(());
    }
    let mut budget = 8_000_000usize;
    for w in p
        .doc
        .items
        .iter()
        .filter(|i| i.kind == Kind::Wall && !b.ids.contains(&i.id))
    {
        let mut next = w.clone();
        for pt in [&mut next.a, &mut next.b] {
            let mut target = None::<Pt>;
            for (prev, new) in &pairs {
                if budget == 0 {
                    return Err(
                        "Zu viele mögliche Anschlussbeziehungen. Einen kürzeren Wandzug wählen."
                            .into(),
                    );
                }
                budget -= 1;
                if pt.x < prev.a.x.min(prev.b.x) - EPS
                    || pt.x > prev.a.x.max(prev.b.x) + EPS
                    || pt.y < prev.a.y.min(prev.b.y) - EPS
                    || pt.y > prev.a.y.max(prev.b.y) + EPS
                {
                    continue;
                }
                let u = crate::anschluss::follow(*pt, prev, new);
                if pt.dist(u) <= EPS {
                    continue;
                }
                if request.linked && target.is_some_and(|s| s.dist(u) > EPS) {
                    return Err(format!(
                        "Zwei widersprüchliche Anschlusslagen an {}. Auswahl prüfen.",
                        desc(w)
                    ));
                }
                target = Some(u);
            }
            if let Some(q) = target {
                *pt = q
            }
        }
        if *w == next {
            continue;
        }
        if !request.linked {
            v.interrupted.push(w.id);
            continue;
        }
        if len(&next) < 0.001 - EPS || dot(unit(w), unit(&next)) <= EPS {
            return Err(format!(
                "{} würde umklappen. Den Anschluss lösen oder weitere Wände mitnehmen.",
                desc(w)
            ));
        }
        v.following.insert(w.id);
        v.next.insert(w.id, next);
    }
    for i in p
        .doc
        .items
        .iter()
        .filter(|i| i.kind.is_opening() && v.following.contains(&i.host))
    {
        if b.ids.contains(&i.id) {
            return Err(format!("{} ist direkt gewählt und die Wand ändert sich als Anschluss. Die Wand in die Auswahl aufnehmen.",desc(i)));
        }
        let old = find(&p.doc, i.host).ok_or("Bezugswand fehlt.")?;
        let new = &v.next[&old.id];
        let (from, to) = if old.a.dist(new.a) <= old.b.dist(new.b) {
            (old.a, new.a)
        } else {
            (old.b, new.b)
        };
        let anchor = |pt: Pt| {
            let value = to + unit(new) * dot(pt - from, unit(old));
            if value.dist(pt) < 1e-10 {
                pt
            } else {
                value
            }
        };
        let item = Item {
            a: anchor(i.a),
            b: anchor(i.b),
            ..i.clone()
        };
        v.hosts.push((i.id, i.host, i.host));
        if item != *i {
            v.next.insert(i.id, item);
        } else {
            v.fixed.push(i.id)
        }
    }
    for (&id, _) in &v.next {
        if !b.ids.contains(&id) {
            v.following.insert(id);
        }
    }
    Ok(())
}
/// Breite Phase auf X, anschließend genauer Test der vier Trennachsen.
/// Wandkreuzungen sind zulässig, ein überdeckter Durchgang ist es nicht.
pub(super) fn conflicts(d: &Doc, changes: &Map<u32, Item>) -> R<()> {
    let mut spans = d
        .items
        .iter()
        .filter(|i| i.kind.is_opening() || i.kind == Kind::Wall)
        .map(|i| {
            (
                i.a.x.min(i.b.x) - i.thick * 0.5,
                i.a.x.max(i.b.x) + i.thick * 0.5,
                i.a.y.min(i.b.y) - i.thick * 0.5,
                i.a.y.max(i.b.y) + i.thick * 0.5,
                changes.contains_key(&i.id),
                i,
            )
        })
        .collect::<Vec<_>>();
    spans.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
    // Bei kleinen Änderungen nur um die bearbeiteten Stellen prüfen.
    let mut budget = 40_000_000usize;
    for (n, &(lo, hi, a, b, active, i)) in spans.iter().enumerate() {
        if !active {
            continue;
        }
        for (m, &(ol, oh, c, f, other, j)) in spans.iter().enumerate() {
            if ol >= hi - EPS {
                break;
            }
            if budget == 0 {
                return Err(
                    "Sehr viele überlagerte Bauteile. Die Auswahl im Geschoss eingrenzen.".into(),
                );
            }
            budget -= 1;
            if oh <= lo + EPS
                || c >= b - EPS
                || f <= a + EPS
                || other && m <= n
                || i.kind.is_opening() && j.kind.is_opening()
            {
                continue;
            }
            if crate::gruppe::conflicts(i, j) {
                return Err(format!(
                    "{} überlagert {}. Die Geometrie oder die Anschlüsse prüfen.",
                    desc(i),
                    desc(j)
                ));
            }
        }
    }
    Ok(())
}
