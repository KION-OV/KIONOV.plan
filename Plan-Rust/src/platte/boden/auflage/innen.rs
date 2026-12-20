//! Geometrische Deckung der drei Schichten einer gespeicherten Innenwand.
//! Die Modellflächen enthalten die Endversätze der T- und Eckanschlüsse.
use super::*;

struct Ends {
    head: [Schnitt; 3],
    foot: [Schnitt; 3],
}

fn measure(plan: &Doc, book: &Book, w: &Item, ix: usize) -> Option<Ends> {
    let h = book.house.as_ref()?;
    let floor = &h.levels.get(ix)?.plate;
    let ceiling = h.levels.get(ix + 1).map_or(&h.roof, |l| &l.plate);
    let above = h.stair(ix).map(|s| s.hole());
    let below = ix.checked_sub(1).and_then(|i| h.stair(i)).map(|s| s.hole());
    let openings = plan
        .items
        .iter()
        .filter(|o| o.host == w.id && o.kind.is_opening())
        .collect::<Vec<_>>();
    let body = crate::schichten::einzelwand(plan, book, w, &openings)?;
    let cut = |top, plate: &Plate, hole| {
        let f = |layer| layer_cut(&body, w, top, plate, hole, layer);
        Some([f(Lage::Aussen)?, f(Lage::Kern)?, f(Lage::Innen)?])
    };
    Some(Ends {
        head: cut(true, ceiling, above)?,
        foot: cut(false, floor, below)?,
    })
}

pub(in crate::platte::boden) fn compare_partition(
    a: &Doc,
    old: &Book,
    b: &Doc,
    new: &Book,
    w: &Item,
    ix: usize,
    it: bool,
) -> Result<String, String> {
    let Some(s) = new.walls.get(&w.id).filter(|s| s.partition()) else {
        return Ok(String::new());
    };
    let previous = a
        .items
        .iter()
        .find(|i| i.id == w.id && i.kind == Kind::Wall);
    let Some(now) = measure(b, new, w, ix) else {
        return Ok(if it {
            " · Verificare strati"
        } else {
            " · Schichtanschluss prüfen"
        }
        .into());
    };
    let labels = if it {
        ["Intonaco A", "Nucleo", "Intonaco B"]
    } else {
        ["Putz A", "Kern", "Putz B"]
    };
    let mut warnings = Vec::new();
    for (top, layers) in [(true, &now.head), (false, &now.foot)] {
        for (i, c) in layers.iter().enumerate() {
            if c.gesamt - c.gedeckt <= 1e-6 {
                continue;
            }
            let edge = match (top, it) {
                (true, true) => "Sommità",
                (true, false) => "Kopf",
                (false, true) => "Base",
                _ => "Fuß",
            };
            let range = c.offen.first().map_or_else(String::new, |(x, y)| {
                format!(" · {:.0}–{:.0} mm", 1000. * x, 1000. * y)
            });
            warnings.push(
                format!(
                    "{edge} {} · {:.1} cm² {}{range}",
                    labels[i],
                    (c.gesamt - c.gedeckt) * 1e4,
                    if it { "scoperti" } else { "ungedeckt" }
                )
                .replace('.', ","),
            );
        }
    }
    if !warnings.is_empty() {
        let reason = warnings.join(" · ");
        // Einen bereits bestehenden Versatz am Plattenrand nur melden.
        // Ein bisher vollständig aufliegender Kern darf seine Deckung nicht verlieren.
        if let Some(prev) = previous.and_then(|v| measure(a, old, v, ix)) {
            let lost = |x: &Schnitt, y: &Schnitt| {
                x.gesamt - x.gedeckt <= 1e-6 && y.gesamt - y.gedeckt > 1e-6
            };
            if lost(&prev.foot[1], &now.foot[1])
                || (lost(&prev.head[1], &now.head[1])
                    && new
                        .house
                        .as_ref()
                        .is_some_and(|h| (h.levels[ix].clear - w.height).abs() < EPS))
            {
                return Err(if it {
                    format!("Parete #{} invariata · {reason}", w.id)
                } else {
                    format!("Wand #{} nicht verschoben · {reason}", w.id)
                });
            }
        }
        return Ok(format!(" · {reason}"));
    }
    let area = |l: &[Schnitt; 3]| {
        l.iter()
            .map(|x| format!("{:.1}", x.gedeckt * 1e4).replace('.', ","))
            .collect::<Vec<_>>()
            .join("/")
    };
    let names = if it {
        "Intonaco/nucleo/intonaco"
    } else {
        "Putz/Kern/Putz"
    };
    let ends = if it {
        "Proiezione sommità/base"
    } else {
        "Projektion Kopf/Fuß"
    };
    Ok(format!(
        " · {names} {}/{}/{} mm · {ends} {} | {} cm²",
        s.outside,
        s.core,
        s.inside,
        area(&now.head),
        area(&now.foot)
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{app::Plan, kern::Op};
    #[test]
    fn hanghaus_schichten_plattenrand() -> Result<(), String> {
        let mut p = Plan::new(&eframe::egui::Context::default());
        p.kitchen_wall_case()?;
        let w = p.doc.items.iter().find(|w| w.id == 9).unwrap();
        let x = w.a.x + 0.4;
        let narrowed = |edge: f64| {
            vec![
                Pt::new(-10., -10.),
                Pt::new(edge, -10.),
                Pt::new(edge, 30.),
                Pt::new(-10., 30.),
            ]
        };
        let op = Op::Move {
            id: 9,
            dx: 0.4,
            dy: 0.,
        };
        let next = crate::anschluss::apply(&p.doc, &[op.clone()], true)?;
        let moved = next.items.iter().find(|w| w.id == 9).unwrap();
        let mut sample = p.book.clone();
        sample.house.as_mut().unwrap().levels[2].plate.outline = narrowed(x + 0.055);
        let note = compare_partition(&p.doc, &sample, &next, &sample, moved, 1, false)?;
        assert!(
            note.contains("Kopf Putz") && !note.contains("Kopf Kern"),
            "{note}"
        );
        for i in [1, 2] {
            let mut book = p.book.clone();
            book.house.as_mut().unwrap().levels[i].plate.outline = narrowed(x);
            let err = compare_partition(&p.doc, &book, &next, &book, moved, 1, false).unwrap_err();
            assert!(
                err.contains(if i == 1 { "Fuß Kern" } else { "Kopf Kern" }),
                "{err}"
            );
        }
        p.book.house.as_mut().unwrap().levels[2].plate.outline = narrowed(x);
        let before = (
            p.doc.clone(),
            p.book.network.clone(),
            p.book.volumes.furniture.clone(),
            p.back.len(),
        );
        assert!(!p.execute(&[op]));
        assert!(
            p.notice.as_ref().unwrap().0.contains("Kopf Kern"),
            "{:?}",
            p.notice
        );
        assert_eq!(
            before,
            (
                p.doc.clone(),
                p.book.network.clone(),
                p.book.volumes.furniture.clone(),
                p.back.len()
            )
        );
        Ok(())
    }

    #[test]
    fn hanghaus_schichten_kopf_fuss() -> Result<(), String> {
        let mut p = Plan::new(&eframe::egui::Context::default());
        p.kitchen_wall_case()?;
        let verify = |p: &Plan| {
            let w = p.doc.items.iter().find(|v| v.id == 9).unwrap();
            let data = measure(&p.doc, &p.book, w, 1).unwrap();
            let body = crate::schichten::modell(&p.doc, &p.book);
            let qty = body[&9].mengen(9);
            assert_eq!(qty.len(), 3);
            for (i, mm) in [10., 100., 10.].into_iter().enumerate() {
                let head = &data.head[i];
                let foot = &data.foot[i];
                assert!(head.offen.is_empty() && foot.offen.is_empty());
                assert!((head.gesamt - foot.gesamt).abs() < 1e-6);
                assert!((qty[i].mm - mm).abs() < 1e-6 && qty[i].confirmed);
                assert!((qty[i].volume - head.gedeckt * w.height).abs() < 1e-6);
            }
            data.head
        };
        let old = verify(&p);
        assert!(
            p.execute(&[Op::Move {
                id: 9,
                dx: 0.4,
                dy: 0.
            }]),
            "{:?}",
            p.notice
        );
        println!("{:?}", p.notice);
        assert!(p
            .notice
            .as_ref()
            .unwrap()
            .0
            .contains("Putz/Kern/Putz 10/100/10 mm"));
        verify(&p);
        p.history(false);
        assert_eq!(old, verify(&p));
        Ok(())
    }
}
