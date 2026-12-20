//! Gerichteter Wandversatz anhand zweier Raumstempel, ohne Netzaufruf.
use super::*;

fn clean(line: &str) -> String {
    let line = norm(line.trim().trim_end_matches(['.', '!']));
    line.strip_prefix("bitte ")
        .or_else(|| line.strip_prefix("per favore "))
        .unwrap_or(&line)
        .to_owned()
}

pub(super) fn matches_order(line: &str) -> bool {
    let s = clean(line);
    ["verschiebe ", "verschieb ", "versetze ", "sposta "]
        .iter()
        .any(|prefix| s.starts_with(prefix))
}

pub(super) fn run(p: &mut Plan, line: &str) -> R<(u32, String)> {
    let it = clean(line).starts_with("sposta ");
    let help = if it {
        "Sposta la parete tra cucina e soggiorno al piano terra di 40 cm verso la cucina."
    } else {
        "Verschiebe die Wand zwischen Küche und Wohnen im EG um 40 cm Richtung Küche."
    };
    if p.proposal.is_some() || p.live.talk.slab.is_some() || p.drag.is_some() || p.group_active() {
        return Err(if it {
            "Concludi prima la modifica in corso."
        } else {
            "Zuerst die laufende Bearbeitung abschließen."
        }
        .into());
    }
    let text = clean(line).replace("parete fra ", "parete tra ");
    let (_, command) = text.split_once(' ').ok_or(help)?;
    let (address, rest) = command
        .rsplit_once(" um ")
        .or_else(|| command.rsplit_once(" di "))
        .ok_or(help)?;
    let (amount, dest) = rest
        .split_once(" in richtung ")
        .or_else(|| rest.split_once(" richtung "))
        .or_else(|| rest.split_once(" verso "))
        .ok_or(help)?;
    if !amount.ends_with('m') {
        return Err(help.into());
    }
    let length = crate::einstieg::length(amount).map_err(|_| help)?;
    if length < 0.001 {
        return Err(help.into());
    }
    let (pair, action) = Pair::resolve(p, address)?;
    if !action.is_empty() || pair.kitchen.is_some() {
        return Err(help.into());
    }
    let names = parse(address, it)?.names;
    let labels = names.each_ref().map(|s| match (it, s.as_str()) {
        (true, "küche") => "Cucina",
        (true, "wohnen") => "Soggiorno",
        (true, "bad") => "Bagno",
        (true, "flur") => "Corridoio",
        (false, "küche") => "Küche",
        (false, "wohnen") => "Wohnen",
        _ => s.as_str(),
    });
    let index = names.iter().position(|v| *v == name(dest)).ok_or(help)?;
    let old = p.book.plan(&p.doc, pair.wall);
    let wall = find(old, pair.wall).ok_or(help)?;
    let rooms = crate::raeume::erkennen(old);
    let stamps = crate::raumdaten::stamps(&p.book, pair.floor, &rooms);
    let indices = pair
        .rooms
        .each_ref()
        .map(|key| stamps.iter().position(|s| s.custom && &s.key == key));
    let target = &rooms[indices[index].ok_or(help)?];
    // Der Umlaufsinn bestimmt, auf welcher Seite der Wand der Raum liegt.
    let winding = target
        .achsen
        .iter()
        .zip(target.achsen.iter().cycle().skip(1))
        .map(|(a, b)| a.x * b.y - b.x * a.y)
        .sum::<f64>()
        .signum();
    let sign = if side(target, wall).ok_or(help)? {
        winding
    } else {
        -winding
    };
    let axis = wall.b - wall.a;
    let delta = Pt::new(-axis.y, axis.x) * (sign * length / wall.a.dist(wall.b));
    let mut next = crate::anschluss::apply(
        old,
        &[Op::Move {
            id: pair.wall,
            dx: delta.x,
            dy: delta.y,
        }],
        p.linked,
    )?;
    if pair.floor == p.book.index() {
        next = p.checked_plan(next)?;
    }
    let moved = find(&next, pair.wall).ok_or(help)?;
    let after = crate::raeume::erkennen(&next);
    let invalid = if it {
        "Controlla i confini dei locali e i vincoli."
    } else {
        "Raumgrenzen und Maßbindungen prüfen."
    };
    let mut areas = Vec::new();
    for (j, ix) in indices.into_iter().enumerate() {
        let was = &rooms[ix.ok_or(help)?];
        let mut candidates = after
            .iter()
            .filter(|r| r.innen && r.waende == was.waende && side(r, moved) == side(was, wall));
        let now = candidates.next().ok_or(invalid)?;
        if candidates.next().is_some()
            || (j == index && now.flaeche >= was.flaeche)
            || (j != index && now.flaeche <= was.flaeche)
        {
            return Err(invalid.into());
        }
        areas.push(
            format!("{} {:.2} → {:.2} m²", labels[j], was.flaeche, now.flaeche).replace('.', ","),
        );
    }
    let (mut doc, mut book) = (p.doc.clone(), p.book.clone());
    ausbau::write_floor(&mut doc, &mut book, pair.floor, next)?;
    book.sync(&doc);
    let before = p.book.network.clone();
    let mut result = p.commit_floor_drawing(doc, book, pair.floor, Some((pair.wall, it)))?;
    result.push_str(&p.book.network.wall_report(&before, &p.book, pair.wall, it));
    let label = if it { "Parete" } else { "Wand" };
    Ok((
        pair.wall,
        format!(
            "{label} #{} · {:.0} mm → {} · {} {result}",
            pair.wall,
            length * 1000.,
            labels[index],
            areas.join(" · ")
        ),
    ))
}
