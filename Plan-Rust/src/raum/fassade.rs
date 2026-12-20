//! Dasselbe Modell mit und ohne Teilung. Die Gegenprobe liest die Pixel aus
//! der eigentlichen Windows-Ansicht und prüft gesondert die Überdeckung.
use super::*;
use crate::app::Plan;
#[cfg(test)]
use crate::detail::Book;
fn sample(split: bool, window: bool, fold: bool, incline: bool) -> Doc {
    let (a, b) = if incline {
        (Pt::new(1.7, -0.4), Pt::new(10.7, 3.8))
    } else {
        (Pt::new(0., 0.), Pt::new(10., 0.))
    };
    let pos = |x: f64| a + (b - a) * x;
    let mut items = Vec::new();
    let mut add = |id, a, b| {
        items.push(Item {
            id,
            a,
            b,
            kind: Kind::Wall,
            height: 3.60,
            thick: 0.36,
            ..Default::default()
        })
    };
    if split {
        add(1, a, pos(0.20));
        add(2, pos(0.20), pos(0.72));
        add(3, pos(0.72), b);
    } else if fold {
        let d = Pt::new(0., 1.4);
        add(1, a, pos(0.2));
        add(2, pos(0.2), pos(0.2) + d);
        add(3, pos(0.2) + d, b + d);
    } else {
        add(1, a, b);
    }
    if window {
        items.push(Item {
            id: 8,
            kind: Kind::Window,
            a: pos(0.34),
            b: pos(0.58),
            height: 1.55,
            sill: 0.90,
            thick: 0.36,
            host: if split || fold { 2 } else { 1 },
            ..Default::default()
        });
    }
    Doc { items }
}
pub(crate) fn screen(p: &mut Plan, k: usize) -> Result<(), String> {
    let (yaw, pitch) = match k {
        130..=136 => {
            let split = matches!(k, 131 | 133 | 135);
            let slanted = matches!(k, 134 | 135);
            let d = sample(split, matches!(k, 132..=135), k == 136, slanted);
            crate::kern::validate(&d)?;
            p.replace(d, "Fassade am Hof");
            if slanted {
                (-0.74, 0.34)
            } else if k == 136 {
                (-0.62, 0.31)
            } else {
                (0., 0.14)
            }
        }
        _ => {
            let (d, b) = crate::typen::probe::residence()?;
            p.show_residence(d, b);
            match k {
                137 => (-0.64, 0.27),
                138 => (2.82, 0.29),
                139 => (0., 0.075),
                _ => (1.95, 0.32),
            }
        }
    };
    p.view.overview();
    p.view.yaw = yaw;
    p.view.pitch = pitch;
    p.bau.gap = 0.;
    p.bau.cap = true;
    p.perspective = true;
    p.select(None);
    p.notice = None;
    p.ng.auto = false;
    p.ng.open = false;
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn teilung_aendert_weder_haut_noch_verdeckte_auswahl() {
        for sloping in [false, true] {
            let d = sample(true, true, false, sloping);
            let sc = scene_at(&d, None, Pt::new(0., 0.), &Book::default());
            for id in 1..=3 {
                let pieces = sc
                    .bricks
                    .iter()
                    .filter(|v| v.owner == id)
                    .collect::<Vec<_>>();
                assert!(!pieces.is_empty() && pieces.iter().all(|v| v.skin));
            }
            assert!(sc.bricks.iter().any(|v| v.owner == 8 && !v.skin));
            assert!(sc.bricks.iter().all(|v| !v.skin || v.owner != 8));
            let sel = scene_at(&d, Some(2), Pt::new(0., 0.), &Book::default());
            for (a, b) in sc.bricks.iter().zip(sel.bricks.iter()) {
                assert_eq!(a.owner, b.owner);
                assert_eq!(a.skin, b.skin);
                assert_eq!(a.color != b.color, a.owner == 2)
            }
        }
    }
    #[test]
    fn deckenrand_hat_durchlaufenden_putz_auch_bei_duennen_platten() {
        let (d, b) = crate::typen::probe::residence().unwrap();
        let h = b.house.as_ref().unwrap();
        let level = h.doc(&d, 2);
        let layers = crate::schichten::modell(level, &b);
        let mut n = 0;
        for w in layers.values() {
            for t in &w.teile {
                if t.lage == crate::schichten::Lage::Randputz {
                    assert!(!w.sockel);
                    n += 1;
                }
            }
        }
        assert!(n > 0);
    }
}
