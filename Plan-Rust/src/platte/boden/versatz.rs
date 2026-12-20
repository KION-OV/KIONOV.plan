//! Flächenänderungen beim Wandversatz. Gegenläufige Änderungen bleiben getrennt.
use super::*;

#[derive(Clone, Copy, Debug)]
struct Delta {
    add: f64,
    remove: f64,
}

fn difference(old: &Layout, new: &Layout, lower: bool) -> Option<Delta> {
    let paths = |l: &Layout| {
        l.floor
            .faces
            .iter()
            .chain(l.raised.faces.iter().filter(|_| lower))
            .map(|t| ring(t, false))
            .collect::<Vec<Ring>>()
    };
    let (a, b) = (paths(old), paths(new));
    let area = |l: &Layout| l.floor.area() + if lower { l.raised.area() } else { 0. };
    let (before, after) = (area(old), area(new));
    let shared = if a.is_empty() || b.is_empty() {
        0.
    } else {
        Field::build(a.overlay_as::<i64>(&b, OverlayRule::Intersect, FillRule::NonZero))?.area()
    };
    if !shared.is_finite() || shared > before.min(after) + 1e-6 {
        return None;
    }
    Some(Delta {
        add: (after - shared).max(0.),
        remove: (before - shared).max(0.),
    })
}

fn layers(old: &Layout, new: &Layout, plate: &Plate, it: bool) -> Option<String> {
    let mut result = String::new();
    let mut append = |name: &str, d: Delta| {
        result
            .push_str(&format!(" · {name} +{:.3} / −{:.3} m²", d.add, d.remove).replace('.', ","));
    };
    let cover = difference(old, new, false)?;
    if plate.top > EPS {
        append(if it { "Pavimento" } else { "Belag" }, cover);
    }
    let lower = if old.raised.faces.is_empty() && new.raised.faces.is_empty() {
        cover
    } else {
        difference(old, new, true)?
    };
    let name = match (
        plate.screed > EPS,
        plate.finish - plate.screed - plate.top > EPS,
        it,
    ) {
        (true, true, false) => "Estrich und Dämmung je",
        (true, true, true) => "Massetto e isolante ciascuno",
        (true, false, false) => "Estrich",
        (true, false, true) => "Massetto",
        (false, true, false) => "Dämmung",
        (false, true, true) => "Isolante",
        _ => return Some(result),
    };
    append(name, lower);
    Some(result)
}

pub(crate) fn report(
    doc: &Doc,
    book: &Book,
    next: &Doc,
    updated: &Book,
    ix: usize,
    checked: Option<(u32, bool)>,
) -> Result<String, String> {
    let (Some(h), Some(n)) = (&book.house, &updated.house) else {
        return Ok(String::new());
    };
    let (Some(level), Some(new_level)) = (h.levels.get(ix), n.levels.get(ix)) else {
        return Ok(String::new());
    };
    let (a, b) = (h.doc(doc, ix), n.doc(next, ix));
    let (wall, it) = if let Some((id, it)) = checked {
        let Some(w) = b.items.iter().find(|w| w.id == id) else {
            return Ok(String::new());
        };
        (w, it)
    } else {
        // Manuelle Einzelverschiebung. Keine Polygonoperation während der Mausvorschau.
        if a.items.len() != b.items.len() {
            return Ok(String::new());
        }
        let mut moved = a.items.iter().zip(&b.items).filter(|(u, v)| {
            u.id == v.id
                && v.kind == Kind::Wall
                && u.a.dist(v.a) > EPS
                && (v.a - u.a).dist(v.b - u.b) < EPS
        });
        let Some((_, w)) = moved.next() else {
            return Ok(String::new());
        };
        if moved.next().is_some() {
            return Ok(String::new());
        }
        (w, false)
    };
    let mut result = match crate::schichten::target_height(next, updated, wall) {
        Ok(target) if (wall.height - target).abs() < EPS => if it {
            " · Parete a filo intradosso"
        } else {
            " · UK Decke bündig"
        }
        .to_owned(),
        Ok(target) => format!(
            " · {} {:+.1} mm",
            if it {
                "Sommità rispetto all’intradosso"
            } else {
                "Wandkopf zu UK Decke"
            },
            (wall.height - target) * 1000.
        )
        .replace('.', ","),
        Err(_) => if it {
            " · Verificare appoggio superiore"
        } else {
            " · Wandkopf prüfen"
        }
        .to_owned(),
    };
    let joints = auflage::compare_partition(a, book, b, updated, wall, ix, it)?;
    if level.plate.finish <= EPS && new_level.plate.finish <= EPS {
        return Ok(result + &joints);
    }
    // Zwei vollständige Geschossverschneidungen im Eingabethread begrenzen.
    if b.items
        .iter()
        .filter(|w| w.kind == Kind::Wall)
        .nth(512)
        .is_some()
    {
        result.push_str(if it {
            " · Oltre 512 pareti, confronto pavimento sospeso"
        } else {
            " · Über 512 Wände, Bodenvergleich ausgesetzt"
        });
        return Ok(result + &joints);
    }
    let hole = |house: &crate::gebaeude::House| {
        ix.checked_sub(1)
            .and_then(|i| house.stair(i))
            .map(|s| s.hole())
    };
    let change = layout(a, book, &level.plate, hole(h)).and_then(|old| {
        let new = layout(b, updated, &new_level.plate, hole(n))?;
        let mut text = layers(&old, &new, &new_level.plate, it)?;
        if new_level.plate.top > EPS {
            if let (Some(before), Some(after)) = (
                belag::split(a, book, ix, &old.floor),
                belag::split(b, updated, ix, &new.floor),
            ) {
                let mut quantities = std::collections::BTreeMap::<String, f64>::new();
                for part in before {
                    *quantities.entry(part.name).or_default() -= part.field.area();
                }
                for part in after {
                    *quantities.entry(part.name).or_default() += part.field.area();
                }
                for (name, delta) in quantities {
                    if delta.abs() < 0.0005 {
                        continue;
                    }
                    let label = if name.is_empty() {
                        if it {
                            "Da assegnare"
                        } else {
                            "Offen"
                        }
                    } else {
                        &name
                    };
                    let amount = format!("{delta:+.3}").replace('.', ",");
                    text.push_str(&format!(" · {label} {amount} m²"));
                }
            }
        }
        Some(text)
    });
    result.push_str(change.as_deref().unwrap_or(if it {
        " · Verificare pavimento"
    } else {
        " · Bodenflächen prüfen"
    }));
    Ok(result + &joints)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hanghaus_bodenwechsel() {
        let mut p = crate::app::Plan::new(&eframe::egui::Context::default());
        p.kitchen_wall_case().unwrap();
        let before = p.doc.clone();
        let book = p.book.clone();
        assert!(p.execute(&[crate::kern::Op::Move {
            id: 9,
            dx: 0.4,
            dy: 0.
        }]));
        println!("Manuell {:?}", p.notice);
        let h = book.house.as_ref().unwrap();
        let plate = &h.levels[1].plate;
        let hole = h.stair(0).map(|s| s.hole());
        let w = before.items.iter().find(|w| w.id == 9).unwrap();
        let mid = (w.a + w.b) * 0.5;
        let cut = |l: &Layout| l.floor.spans(mid - Pt::new(1., 0.), mid + Pt::new(1., 0.));
        for raised in [false, true] {
            let mut b = book.clone();
            if raised {
                b.feet.insert(9, Foot::Estrich);
            }
            let calc = |d: &Doc| layout(d, &b, plate, hole).unwrap();
            let (old, new) = (calc(&before), calc(&p.doc));
            let (u, v) = (cut(&old), cut(&new));
            println!("Schnitt {u:?} => {v:?}");
            assert_eq!((u.len(), v.len()), (2, 2));
            assert!((v[0].1 - u[0].1 - 0.4).abs() < 1e-6 && (v[1].0 - u[1].0 - 0.4).abs() < 1e-6);
            let d = difference(&old, &new, false).unwrap();
            let lower = difference(&old, &new, true).unwrap();
            println!("Belag {d:?}, Unterbau {lower:?}");
            assert!(d.add > 0. && d.remove > 0.);
            let factor = if raised { 0. } else { 1. };
            assert!(
                (lower.add - factor * d.add).abs() < 1e-6
                    && (lower.remove - factor * d.remove).abs() < 1e-6
            );
            let rev = difference(&new, &old, false).unwrap();
            assert!((rev.add - d.remove).abs() < 1e-6 && (rev.remove - d.add).abs() < 1e-6);
        }
    }
}
