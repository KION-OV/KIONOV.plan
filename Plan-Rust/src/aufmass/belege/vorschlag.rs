//! Originalauftrag und tatsächlich umgesetzte Eigenschaft bleiben getrennt.
//! Ein typgebundener Vorschlag berührt nur die ausgewählten Instanzen.
use super::verlauf::{Evidence, Suggestion};
use super::*;
use crate::detail::Draft;
fn one_line(s: &str, n: usize, empty: &str) -> String {
    let t = s.split_whitespace().collect::<Vec<_>>().join(" ");
    let t = t.chars().take(n).collect::<String>();
    if t.trim().is_empty() {
        empty.into()
    } else {
        t.trim().to_owned()
    }
}
pub(crate) fn details(
    before: &Doc,
    base: &Book,
    draft: &Draft,
    next: &Doc,
    out: &mut Book,
    members: Option<BTreeSet<u32>>,
) -> R<()> {
    let Some(proposed) = draft.suggested.as_ref().filter(|_| draft.ai) else {
        return Ok(());
    };
    let note = out
        .history
        .last()
        .filter(|n| n.ai && n.id == draft.base.id && n.suggested.as_ref() == Some(proposed))
        .ok_or("Der Ausgangsentwurf des Detailauftrags fehlt.")?;
    let origin = Subject::new(find(before, draft.base.id).ok_or(BAD)?, base);
    let mut records = vec![];
    let shared = members.is_some();
    let mut remaining = members.unwrap_or_else(|| BTreeSet::from([draft.base.id, draft.base.wall]));
    let request = one_line(&note.request, 1600, "Automatische Detaillierung");
    let reason = one_line(&note.reason, 1200, "Keine Begründung angegeben.");
    let check = one_line(&note.check, 1200, "Fachliche Prüfung offen.");
    for ix in 0..base.house.as_ref().map_or(1, |h| h.levels.len()) {
        if !shared && ix != base.index() {
            continue;
        }
        let (old, z) = base
            .house
            .as_ref()
            .map_or((before, 0.), |h| (h.doc(before, ix), h.z(ix)));
        let new = out.house.as_ref().map_or(next, |h| h.doc(next, ix));
        if old.items.len() != new.items.len() {
            return Err(BAD.into());
        }
        for (i, j) in old.items.iter().zip(&new.items) {
            if remaining.is_empty() {
                break;
            }
            if !remaining.remove(&i.id) {
                continue;
            }
            if i.id != j.id || i.kind != j.kind {
                return Err(BAD.into());
            }
            let input = Instance::at_level(i, old, base, z);
            let result = Instance::at_level(j, new, out, z);
            for &property in Property::properties(i.kind) {
                let Some(value) = property.by_spec(proposed) else {
                    continue;
                };
                if property.by_spec(&draft.was).as_ref() == Some(&value) {
                    continue;
                }
                let from = input.basis(property).ok_or(BAD)?;
                let saved = result.basis(property).ok_or(BAD)?;
                if !saved.same(&from) {
                    return Err(BAD.into());
                }
                if from.value == value {
                    continue;
                }
                let user_changed = value != saved.value;
                let entry = Suggestion {
                    origin: origin.clone(),
                    before: from.value,
                    suggested: value,
                    history: note.index,
                    request: request.clone(),
                    reason: reason.clone(),
                    check: check.clone(),
                    shared,
                    user_changed,
                };
                let how = if user_changed {
                    "Vor der Übernahme korrigiert"
                } else {
                    "Entwurf übernommen"
                };
                records.push((
                    saved,
                    Evidence::Agent(Box::new(entry)),
                    format!("{how} · Detail {} an #{}", note.index, origin.id),
                ));
            }
        }
        if remaining.is_empty() {
            break;
        }
    }
    if !remaining.is_empty() {
        return Err("Beteiligte Bauteile im Ausgangsstand fehlen.".into());
    }
    out.sources.batch(records)
}
pub(super) fn proposed(b: &Basis, p: &Plan) -> Option<String> {
    // Vorschläge im Detailfenster bleiben flüchtig, bis jemand sie dort
    // übernimmt. Die Abfrage verändert die Quelle im Buch nicht.
    let item = find(&p.doc, b.subject.id)?;
    let host = if item.kind.is_opening() {
        item.host
    } else {
        item.id
    };
    let d =
        p.ng.drafts
            .get(&item.id)
            .or_else(|| p.ng.drafts.get(&host))?;
    if !d.ai || d.base.id != item.id && d.base.wall != item.id {
        return None;
    }
    let value = b.field.by_spec(d.suggested.as_ref()?)?;
    if b.field.by_spec(&d.was)? == value {
        return None;
    }
    let status = if d.fresh(&p.doc, &p.book) {
        "im Detail prüfen"
    } else {
        "inzwischen veraltet"
    };
    Some(format!(
        "Offener KI-Vorschlag   {} · {status}\n{}\n{}",
        value.show(),
        d.reason,
        d.check
    ))
}
