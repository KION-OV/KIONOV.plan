//! ENT-01. Lokale Vorentwürfe mit zwei Erschließungsformen.
//! Die Suche arbeitet nur mit Maßen. Erst die Vorauswahl wird im CAD nachgerechnet.
use super::*;
pub(super) const SIDES: [&str; 4] = ["Nord", "Ost", "Süd", "West"];
pub(super) const EXAMPLE:&str="Wohnen 30 m² Süd, Küche 13 m² neben Wohnen, zwei Schlafzimmer je 14 m², Bad 7 m², Eingang West";

#[derive(Clone, Debug)]
pub(super) struct Wish {
    pub name: String,
    pub area: Option<f64>,
    pub side: Option<usize>,
    pub near: Option<String>,
    weight: f64,
}
#[derive(Clone, Default)]
pub(super) struct Brief {
    pub rooms: Vec<Wish>,
    pub entry: Option<usize>,
    pub share: Option<f64>,
    pub sill: Option<f64>,
    pub clearance: Option<f64>,
    pub height: Option<f64>,
}

fn direction(s: &str) -> Option<usize> {
    s.split(|c: char| !c.is_alphabetic()).find_map(|s| match s {
        "nord" | "norden" | "nordseite" => Some(0),
        "ost" | "osten" | "ostseite" => Some(1),
        "süd" | "sueden" | "süden" | "südseite" => Some(2),
        "west" | "westen" | "westseite" => Some(3),
        _ => None,
    })
}
pub(super) fn space(s: &str) -> Option<(&'static str, f64)> {
    Some(match s {
        "wohnen" | "wohnraum" | "wohnzimmer" => ("Wohnen", 28.),
        "küche" | "kueche" => ("Küche", 13.),
        "schlafen" | "schlafzimmer" => ("Schlafen", 14.),
        "kinderzimmer" | "kind" => ("Kind", 14.),
        "büro" | "arbeitszimmer" | "homeoffice" => ("Büro", 12.),
        "bad" | "bäder" | "badezimmer" => ("Bad", 7.),
        "gäste" | "gästezimmer" => ("Gäste", 12.),
        "atelier" => ("Atelier", 18.),
        "technik" | "technikraum" => ("Technik", 6.),
        "essen" | "esszimmer" => ("Essen", 12.),
        "wc" | "gäste-wc" => ("WC", 3.),
        _ => return None,
    })
}
impl Brief {
    pub fn parse(text: &str) -> R<Self> {
        let mut r = Self::default();
        let lower = text.to_lowercase().replace([';', '\n'], ",");
        let mut normalized = String::new();
        let mut it = lower.chars().peekable();
        while let Some(c) = it.next() {
            if c == ','
                && normalized.ends_with(|x: char| x.is_ascii_digit())
                && it.peek().is_some_and(char::is_ascii_digit)
            {
                normalized.push('.');
            } else if c == ',' {
                normalized.push_str(" , ")
            } else {
                normalized.push(c)
            }
        }
        let norm = normalized
            .replace("m²", " m² ")
            .replace("m2", " m² ")
            .replace("qm", " m² ");
        let words: Vec<_> = norm
            .split_whitespace()
            .map(|s| s.trim_matches(['(', ')', ':', '!', '?', '.']))
            .collect();
        // Maße nur mit expliziter Einheit auswerten. Keine stillen cm/m-Umdeutungen.
        for (i, key) in words.iter().enumerate() {
            let slot = match *key {
                "fensteranteil" => &mut r.share,
                "brüstung" | "brüstungshöhe" => &mut r.sill,
                "fensterhöhe" => &mut r.height,
                _ => continue,
            };
            let raw = *words.get(i + 1).ok_or("Fenstermaß mit Einheit ergänzen.")?;
            let end = raw
                .find(|c: char| !c.is_ascii_digit() && c != '.')
                .unwrap_or(raw.len());
            let value = raw[..end]
                .parse::<f64>()
                .map_err(|_| "Fenstermaß als Zahl mit Einheit angeben.")?;
            let unit = if end == raw.len() {
                words.get(i + 2).copied().unwrap_or("")
            } else {
                &raw[end..]
            };
            let value = match (*key, unit) {
                ("fensteranteil", "%") if (1.0..=100.).contains(&value) => value,
                ("fensteranteil", _) => {
                    return Err("Fensteranteil in Prozent angeben, z. B. 22 %.".into())
                }
                (_, "m") => value,
                (_, "cm") => value / 100.,
                (_, "mm") => value / 1000.,
                _ => return Err("Fensterhöhe und Brüstung in m, cm oder mm angeben.".into()),
            };
            if slot.replace(value).is_some() {
                return Err("Jedes Fensterziel nur einmal angeben.".into());
            }
        }
        r.clearance = crate::gelaende::erdarbeit::entwurfsort::window_minimum(text)?;
        let [s, h] = [r.sill.unwrap_or(0.9), r.height.unwrap_or(1.5)];
        if h < 0.3 || s + h > 2.8 + 1e-8 {
            return Err(
                "Fensterhöhe ab 30 cm wählen. Brüstung und Höhe müssen in 2,80 m passen.".into(),
            );
        }
        let mut i = 0;
        while i < words.len() {
            let name = words[i];
            let entry = matches!(name, "eingang" | "hauseingang");
            if !entry && space(name).is_none() {
                i += 1;
                continue;
            }
            let start = i;
            i += 1;
            let mut near = None;
            let mut area = None;
            let mut side = None;
            while i < words.len() {
                let v = words[i];
                if v == "," || v == "eingang" || v == "hauseingang" || space(v).is_some() {
                    break;
                }
                if v == "neben" {
                    let other = words
                        .get(i + 1)
                        .and_then(|s| space(s))
                        .ok_or("Nach „neben“ einen Raumnamen eingeben.")?;
                    near = Some(other.0.to_owned());
                    i += 2;
                    continue;
                }
                if v == "m²" {
                    let m = words[i - 1]
                        .parse::<f64>()
                        .map_err(|_| "Fläche wie „Wohnen 28 m²“ angeben.")?;
                    if !(1.0..=2000.).contains(&m) {
                        return Err("Sollfläche zwischen 1 und 2000 m² angeben.".into());
                    }
                    area = Some(m);
                }
                if let Some(q) = direction(v) {
                    side = Some(q)
                }
                i += 1;
            }
            if entry {
                r.entry = Some(side.ok_or("Eingang mit Nord, Ost, Süd oder West angeben.")?);
                continue;
            }
            let (label, weight) = space(name).unwrap();
            let prev = if start > 0 { words[start - 1] } else { "" };
            if matches!(prev, "kein" | "keine" | "ohne") {
                return Err("Lokal nur gewünschte Räume auflisten. Für Ausschlüsse den KI-Auftrag prüfen.".into());
            }
            let count = match prev {
                "zwei" => 2,
                "drei" => 3,
                "vier" => 4,
                "fünf" => 5,
                "sechs" => 6,
                "sieben" => 7,
                "acht" => 8,
                "neun" | "zehn" => 9,
                _ => prev.parse::<usize>().unwrap_or(1),
            };
            if !(1..=8).contains(&count) || r.rooms.len() + count > 8 {
                return Err("Lokal sind bis zu acht Räume möglich.".into());
            }
            for _ in 0..count {
                r.rooms.push(Wish {
                    name: label.into(),
                    area,
                    side,
                    near: near.clone(),
                    weight: area.unwrap_or(weight),
                })
            }
        }
        if r.rooms.len() < 2 {
            return Err(
                "Mindestens zwei Räume auflisten, z. B. Wohnen 28 m² Süd, Küche neben Wohnen, Bad."
                    .into(),
            );
        }
        let mut seen = std::collections::BTreeMap::new();
        let original: Vec<_> = r.rooms.iter().map(|v| v.name.clone()).collect();
        for wish in &mut r.rooms {
            if let Some(next) = &wish.near {
                if next == &wish.name || !original.contains(next) {
                    return Err(format!(
                        "Für „{} neben {next}“ beide Räume einzeln aufführen.",
                        wish.name
                    ));
                }
            }
            if original.iter().filter(|n| **n == wish.name).count() > 1 {
                let seq = seen.entry(wish.name.clone()).or_insert(0);
                *seq += 1;
                wish.name = format!("{} {}", wish.name, seq);
            }
        }
        Ok(r)
    }
}
fn base(s: &str) -> &str {
    s.split_whitespace().next().unwrap_or("")
}

// Die vier Drehungen verändern die Raumverteilung, nie das Grundstück.
fn rotate(f: &mut Floor, turn: usize, w: f64, d: f64) {
    let xy = |[x, y]: XY| match turn {
        1 => [d - y, x],
        2 => [w - x, d - y],
        3 => [y, w - x],
        _ => [x, y],
    };
    for wall in &mut f.walls {
        *wall = wall.map(xy)
    }
    for (p, _) in &mut f.rooms {
        *p = xy(*p)
    }
    for (i, _, _) in f.windows.iter_mut().chain(&mut f.doors) {
        if *i <= 4 {
            *i = (*i - 1 + turn) % 4 + 1
        }
    }
}
pub(super) struct Candidate {
    pub floor: Floor,
    pub turn: usize,
    pub single: bool,
    cost: f64,
}
impl Candidate {
    pub fn title(&self) -> String {
        format!(
            "{} · Eingang {}",
            if self.single {
                "Seitenflur"
            } else {
                "Mittelflur"
            },
            SIDES[(self.turn + 3) % 4]
        )
    }
}
// Eine kleine, deterministische Suche über die Aufteilung auf beide Fassaden.
// Auf einer Seite werden zusammengehörige Räume nach Möglichkeit gruppiert.
fn group(row: &mut [usize], rooms: &[Wish]) {
    for i in 0..row.len() {
        if let Some(want) = &rooms[row[i]].near {
            if i > 0 && base(&rooms[row[i - 1]].name) == want {
                continue;
            }
            if let Some(j) = (i + 1..row.len()).find(|&j| base(&rooms[row[j]].name) == want) {
                row.swap(i + 1, j);
            }
        }
    }
}
fn layout(brief: &Brief, width: f64, depth: f64, turn: usize, mask: usize) -> Option<Candidate> {
    let (w, d) = if turn % 2 == 0 {
        (width, depth)
    } else {
        (depth, width)
    };
    let rooms = &brief.rooms;
    let (mut top, mut bottom): (Vec<_>, Vec<_>) =
        (0..rooms.len()).partition(|i| mask & (1 << i) != 0);
    let single = bottom.is_empty();
    if top.is_empty() || top.len().max(bottom.len()) as f64 * 2.1 > w + 1e-8 {
        return None;
    }
    group(&mut top, rooms);
    group(&mut bottom, rooms);
    let sum = |row: &[usize]| row.iter().map(|&j| rooms[j].weight).sum::<f64>();
    let a = if single {
        d - 1.6
    } else {
        ((d - 1.6) * sum(&top) / (sum(&top) + sum(&bottom))).clamp(2.2, d - 3.8)
    };
    let b = a + 1.6;
    let mut f = Floor::rectangular(width, depth);
    f.walls.push([[w, a], [0., a]]);
    if !single {
        f.walls.push([[0., b], [w, b]])
    }
    f.doors.push((4, d - a - 0.8, 1.05));
    f.rooms.push(([w / 2., a + 0.8], "Flur".into()));
    let mut cost = if brief.entry.is_some_and(|e| e != (turn + 3) % 4) {
        40.
    } else {
        0.
    };
    for (i, row) in [&top, &bottom].iter().enumerate() {
        if row.is_empty() {
            continue;
        }
        let (y0, y1) = if i == 0 { (0., a) } else { (b, d) };
        let mut shares = sum(row);
        let mut remaining = w;
        let mut widths = vec![0.; row.len()];
        let mut order: Vec<_> = (0..row.len()).collect();
        order.sort_by(|&j, &k| rooms[row[j]].weight.total_cmp(&rooms[row[k]].weight));
        for j in order {
            widths[j] = (remaining * rooms[row[j]].weight / shares).max(2.1);
            remaining -= widths[j];
            shares -= rooms[row[j]].weight;
        }
        let mut start = 0.;
        for (j, &idx) in row.iter().enumerate() {
            let wish = &rooms[idx];
            let x = start + widths[j] / 2.;
            if j > 0 {
                f.walls.push([[start, y0], [start, y1]])
            }
            start += widths[j];
            f.doors.push((5 + i, if i == 0 { w - x } else { x }, 0.9));
            let side = (turn + 2 * i) % 4;
            if wish.side.is_some_and(|s| s != side) {
                cost += 25.
            }
            if let Some(neighbor) = &wish.near {
                if !row
                    .iter()
                    .enumerate()
                    .any(|(k, &other)| j.abs_diff(k) == 1 && base(&rooms[other].name) == neighbor)
                {
                    cost += 18.
                }
            }
            let clear_x = widths[j]
                - 0.12
                - if j == 0 { 0.09 } else { 0. }
                - if j + 1 == row.len() { 0.09 } else { 0. };
            let clear_y = y1 - y0 - 0.21;
            let area = clear_x * clear_y;
            let fraction = (area / wish.weight - 1.).abs();
            cost += fraction * if wish.area.is_some() { 8. } else { 2. };
            cost += ((clear_x / clear_y).max(clear_y / clear_x) - 2.1).max(0.) * 2.;
            let height = brief.height.unwrap_or(1.5);
            let goal = brief.share.unwrap_or(16.);
            let glass = (area * (goal / 100.) / height)
                .clamp(1.0, 3.0)
                .min(widths[j] - 0.7);
            if brief.share.is_some() {
                cost += (glass * height / area * 100. - goal).abs() * 0.35;
            }
            if brief.sill.is_some() || brief.height.is_some() {
                f.window_z.push([brief.sill.unwrap_or(0.9), height]);
            }
            f.windows
                .push((1 + 2 * i, if i == 0 { x } else { w - x }, glass));
            f.rooms.push(([x, (y0 + y1) / 2.], wish.name.clone()));
        }
    }
    cost += w / d;
    rotate(&mut f, turn, w, d);
    f.note="Raumflächen nach Nutzung gewichtet. Fenster nach verfügbarer Breite. Annahmen für den Vorentwurf, keine Tageslichtberechnung.".into();
    Some(Candidate {
        floor: f,
        turn,
        single,
        cost,
    })
}

pub(super) fn candidates(brief: &Brief, w: f64, d: f64) -> R<Vec<Candidate>> {
    if !(6.0..=50.).contains(&w) || !(6.0..=40.).contains(&d) {
        return Err("Lokal 6–50 m Breite und 6–40 m Tiefe wählen.".into());
    }
    let mut choices = Vec::new();
    for turn in 0..4 {
        let mut best: [Option<Candidate>; 2] = [None, None];
        for mask in 1..(1 << brief.rooms.len()) {
            if let Some(c) = layout(brief, w, d, turn, mask) {
                let slot = &mut best[c.single as usize];
                if slot.as_ref().is_none_or(|b| c.cost < b.cost) {
                    *slot = Some(c)
                }
            }
        }
        choices.extend(best.into_iter().flatten());
    }
    choices.sort_by(|a, b| a.cost.total_cmp(&b.cost));
    if choices.is_empty() {
        return Err("Für die gewünschte Raumzahl mehr Breite oder Tiefe vorsehen.".into());
    }
    Ok(choices)
}

pub(super) fn generate(brief: &Brief, w: f64, d: f64) -> R<Vec<Candidate>> {
    let mut choices = candidates(brief, w, d)?;
    let mut out = vec![choices.remove(0)];
    // Zuerst eine andere Erschließung, anschließend eine andere Hauptachse.
    for i in 0..2 {
        if choices.is_empty() {
            break;
        }
        let idx = choices
            .iter()
            .position(|v| {
                if i == 0 {
                    v.single != out[0].single
                } else {
                    v.turn % 2 != out[0].turn % 2
                }
            })
            .unwrap_or(0);
        out.push(choices.remove(idx));
    }
    out.sort_by(|a, b| a.cost.total_cmp(&b.cost));
    Ok(out)
}

// Ergebnisse stammen aus den erzeugten CAD-Räumen und den tatsächlich
// zugehörigen Öffnungen, nicht aus den Gewichten der Suche.
pub(super) struct Measure {
    pub name: String,
    pub area: f64,
    pub target: Option<f64>,
    pub windows: String,
    pub share: f64,
    pub neighbors: Vec<String>,
}
pub(super) struct Threshold {
    pub id: u32,
    pub side: usize,
    pub points: [Pt; 3],
    pub delta: Option<[f64; 3]>,
    pub sill: f64,
    pub range: Option<[f64; 2]>,
}

pub(super) struct Review {
    pub thresholds: Vec<Threshold>,
    pub sills: Vec<Threshold>,
    pub metrics: Vec<Measure>,
    pub window_room: Vec<Option<usize>>,
    pub share_goal: Option<f64>,
    pub issues: Vec<String>,
    pub hall: f64,
    pub doors: String,
}
pub(super) struct Variant {
    pub title: String,
    pub floor: Floor,
    pub review: Review,
}
pub(super) fn near_edge(p: Pt, vertices: &[Pt]) -> bool {
    vertices
        .iter()
        .zip(vertices.iter().cycle().skip(1))
        .any(|(&a, &b)| a.dist(b) > 1e-6 && quelle::distance(p, a, b) < 0.001)
}
fn shares_wall(a: &[Pt], b: &[Pt]) -> bool {
    a.iter().zip(a.iter().cycle().skip(1)).any(|(&x, &y)| {
        let l = x.dist(y);
        if l < 0.01 {
            return false;
        }
        let v = (y - x) * (1. / l);
        let along = |p: Pt| (p.x - x.x) * v.x + (p.y - x.y) * v.y;
        let off = |p: Pt| ((p.x - x.x) * v.y - (p.y - x.y) * v.x).abs();
        b.iter().zip(b.iter().cycle().skip(1)).any(|(&c, &d)| {
            off(c) < 0.001
                && off(d) < 0.001
                && along(c).max(along(d)).min(l) - along(c).min(along(d)).max(0.) > 0.1
        })
    })
}
fn names(sides: &[usize]) -> String {
    if sides.is_empty() {
        return "–".into();
    }
    sides
        .iter()
        .map(|&q| SIDES[q])
        .collect::<Vec<_>>()
        .join(" / ")
}
pub(super) fn check(model: &mut Proposal, f: &Floor, brief: &Brief) -> R<Review> {
    let doc = &model.doc;
    let rooms = crate::raeume::erkennen(doc);
    let stamps = crate::raumdaten::stamps(&model.book, 0, &rooms);
    let mut issues = vec![];
    let mut metrics = vec![];
    let mut entries = vec![];
    let mut thresholds = vec![];
    let mut sills = vec![];
    let mut hall = 0.;
    let mut glass = vec![0.; rooms.len()];
    let mut window_room = vec![None; f.windows.len()];
    let mut windows = vec![vec![]; rooms.len()];
    let mut connected = vec![false; rooms.len()];
    let mut paths = Vec::new();
    let winding = f
        .hull
        .iter()
        .zip(f.hull.iter().cycle().skip(1))
        .map(|(a, b)| a[0] * b[1] - a[1] * b[0])
        .sum::<f64>()
        .signum();
    for cut in doc.items.iter().filter(|w| w.kind.is_opening()) {
        let center = (cut.a + cut.b) * 0.5;
        let adjoining: Vec<_> = rooms
            .iter()
            .enumerate()
            .filter_map(|(i, r)| near_edge(center, &r.achsen).then_some(i))
            .collect();
        if cut.host as usize > f.hull.len() {
            if cut.kind == Kind::Door && adjoining.len() == 2 {
                paths.push((adjoining[0], adjoining[1]));
            }
            continue;
        }
        let wall = &doc.items[cut.host as usize - 1];
        let axis = (wall.b - wall.a) * winding;
        let side = if axis.x.abs() >= axis.y.abs() {
            if axis.x > 0. {
                0
            } else {
                2
            }
        } else if axis.y > 0. {
            1
        } else {
            3
        };
        let outside = Pt::new(axis.y, -axis.x) * (wall.thick * 0.5 / wall.a.dist(wall.b));
        let opening = Threshold {
            id: cut.id,
            side,
            points: [cut.a, center, cut.b].map(|p| p + outside),
            delta: None,
            sill: cut.sill,
            range: None,
        };
        if cut.kind == Kind::Window {
            sills.push(opening);
        } else {
            thresholds.push(opening);
        }
        if cut.kind == Kind::Door {
            if !entries.contains(&side) {
                entries.push(side)
            }
            for i in adjoining {
                connected[i] = true
            }
        } else if adjoining.len() == 1 {
            let i = adjoining[0];
            let n = doc
                .items
                .iter()
                .filter(|v| v.kind == Kind::Window)
                .position(|v| v.id == cut.id)
                .ok_or("Fenster fehlt.")?;
            *window_room.get_mut(n).ok_or("Fensterliste prüfen.")? = Some(i);
            glass[i] += cut.a.dist(cut.b) * cut.height;
            if !windows[i].contains(&side) {
                windows[i].push(side)
            }
        } else {
            issues.push(format!("Fenster {} nicht eindeutig zugeordnet", cut.id))
        }
    }
    for _ in 0..rooms.len() {
        for &(i, j) in &paths {
            if connected[i] || connected[j] {
                connected[i] = true;
                connected[j] = true;
            }
        }
    }
    if entries.is_empty() {
        issues.push("Eingang fehlt".into())
    } else if let Some(side) = brief.entry {
        if !entries.contains(&side) {
            issues.push(format!("Eingang {} gewünscht", SIDES[side]))
        }
    }
    let mut targets = vec![];
    for (i, (r, stamp)) in rooms.iter().zip(&stamps).enumerate() {
        let name = if stamp.info.name.is_empty() {
            stamp.info.number.clone()
        } else {
            stamp.info.name.clone()
        };
        let neighbors: Vec<_> = rooms
            .iter()
            .enumerate()
            .filter_map(|(j, other)| {
                (i != j && shares_wall(&r.achsen, &other.achsen))
                    .then(|| stamps[j].info.name.clone())
            })
            .collect();
        let wish = brief
            .rooms
            .iter()
            .find(|q| q.name.eq_ignore_ascii_case(&name));
        let target = wish.and_then(|v| v.area);
        if let Some(wish) = wish {
            if let Some(a) = target {
                targets.push((name.clone(), a));
                if (r.flaeche - a).abs() > a * 0.1 {
                    issues.push(format!("{name} weicht um {:+.1} m² ab", r.flaeche - a))
                }
            }
            if let Some(side) = wish.side {
                if !windows[i].contains(&side) {
                    issues.push(format!("{name} ohne Fenster nach {}", SIDES[side]))
                }
            }
            if let Some(adj) = &wish.near {
                if !neighbors.iter().any(|other| base(other) == adj) {
                    issues.push(format!("{name} grenzt nicht an {adj}"))
                }
            }
        }
        if !connected[i] {
            issues.push(format!("{name} ohne Türweg ins Freie"))
        }
        if name == "Flur" {
            hall += r.flaeche
        } else if windows[i].is_empty() {
            issues.push(format!("{name} ohne Außenfenster"))
        }
        let share = 100. * glass[i] / r.flaeche.max(0.01);
        if let Some(goal) = brief.share {
            if name != "Flur" && (share - goal).abs() > 1.0 {
                issues.push(format!(
                    "{name} · Fensteranteil {share:.1} % statt {goal:.1} %"
                ));
            }
        }
        metrics.push(Measure {
            name,
            area: r.flaeche,
            target,
            windows: names(&windows[i]),
            share,
            neighbors,
        });
    }
    for q in &brief.rooms {
        if !metrics.iter().any(|m| m.name.eq_ignore_ascii_case(&q.name)) {
            issues.push(format!("{} fehlt oder ist anders benannt", q.name))
        }
    }
    model.book.rooms.apply_brief(&targets);
    model.book.rooms.validate(doc, &model.book)?;
    Ok(Review {
        thresholds,
        sills,
        window_room,
        share_goal: brief.share,
        metrics,
        issues,
        hall,
        doors: names(&entries),
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    fn plan() -> Plan {
        let mut p = Plan::new(&Default::default());
        p.replace(Doc::default(), "Studie");
        p
    }
    #[test]
    fn varianten_ziele_fenster_und_tuerwege() {
        let brief = Brief::parse(EXAMPLE).unwrap();
        assert_eq!(brief.rooms.len(), 5);
        assert_eq!(brief.entry, Some(3));
        let p = plan();
        let list = generate(&brief, 12., 9.).unwrap();
        assert_eq!(list.len(), 3);
        assert!(list.iter().any(|v| v.single));
        assert!(list.iter().any(|v| v.turn % 2 == 1));
        for (i, c) in list.iter().enumerate() {
            let mut m = c.floor.build(&p, None, [0., 0.]).unwrap();
            let review = check(&mut m, &c.floor, &brief).unwrap();
            assert!(review.metrics.len() == 6 && review.hall > 1.);
            assert!(
                review.issues.iter().all(|e| !e.contains("Türweg")),
                "{:?}",
                review.issues
            );
            assert!(review
                .metrics
                .iter()
                .filter(|v| v.name != "Flur")
                .all(|v| v.share > 0.));
            if i == 0 {
                assert_eq!(review.doors, "West");
                let living = review.metrics.iter().find(|r| r.name == "Wohnen").unwrap();
                assert_eq!(living.windows, "Süd");
                assert!(living.neighbors.contains(&"Küche".into()));
                assert_eq!(living.target, Some(30.));
                assert!(review.issues.is_empty(), "{:?}", review.issues);
            }
        }
    }
    #[test]
    fn zielkonflikte_und_fehlende_tuer_sind_sichtbar() {
        let b = Brief::parse("Wohnen 125,5 m² Nord, Küche Süd neben Wohnen, Eingang Ost").unwrap();
        let mut f = generate(&b, 11., 8.).unwrap().remove(0).floor;
        f.doors.pop();
        let mut m = f.build(&plan(), None, [0., 0.]).unwrap();
        let result = check(&mut m, &f, &b).unwrap();
        assert!(result.issues.iter().any(|x| x.contains("Türweg")));
        assert!(result
            .issues
            .iter()
            .any(|x| x.contains("abweicht") || x.contains("weicht um")));
        assert!(result.metrics.iter().any(|m| m.target == Some(125.5)));
        assert!(Brief::parse("Wohnen, Bad neben Küche").is_err());
        assert!(Brief::parse("Wohnen, 9 Schlafzimmer").is_err());
        assert!(Brief::parse("Wohnzimmer 0 m² und Bad").is_err());
        assert_eq!(
            Brief::parse("Übernimm den Umriss und entwirf innen Wohnen, Küche und Bad.")
                .unwrap()
                .rooms
                .len(),
            3
        );
        assert!(Brief::parse("Wohnen, acht Schlafzimmer").is_err());
    }
    #[test]
    fn alle_vier_eingangsseiten_mit_acht_raeumen() {
        let p = plan();
        for side in SIDES {
            let b = Brief::parse(&format!(
                "Wohnen, Küche, vier Schlafzimmer, Bad, WC, Eingang {side}"
            ))
            .unwrap();
            let candidates = generate(&b, 14., 10.).unwrap();
            let best = &candidates[0];
            let mut m = best.floor.build(&p, None, [0., 0.]).unwrap();
            let result = check(&mut m, &best.floor, &b).unwrap();
            assert_eq!(result.doors, side);
            assert_eq!(result.metrics.len(), 9);
            assert!(result.issues.iter().all(|x| !x.contains("Türweg")));
        }
    }
}
