use super::*;
use crate::raumlage::{Frame, Observation, Sight, Track};
pub(super) fn setup(shift: f64) -> (Solution, Vec<Gray>, Lens) {
    let w = 160;
    let h = 112;
    let a = Lens {
        fx: 150.,
        fy: 150.,
        ..Lens::pinhole([w, h])
    };
    let poses: Vec<_> = (0..4)
        .map(|k| Pose {
            frame: Frame {
                number: k + 1,
                focal: [a.fx, a.fy],
            },
            center: [k as f64 * shift, 0., 0.],
            rotation: M::identity().into(),
        })
        .collect();
    let mut imgs = vec![];
    for p in &poses {
        let mut data = vec![];
        for j in 0..h {
            for i in 0..w {
                let x = i as i64 + (p.center[0] * 150. / 5.).round() as i64;
                let key = (x + (j as i64) * 1000) as u64;
                let v = (key ^ key.rotate_left(19)).wrapping_mul(0xbf58476d1ce4e5b9);
                data.push((v ^ (v >> 23) ^ (v >> 47)) as u8);
            }
        }
        imgs.push(Gray::new(w as usize, h as usize, data).unwrap());
    }
    let points = (0..20)
        .map(|id| {
            let xyz = [(id % 5) as f64 * 0.3 - 0.4, (id / 5) as f64 * 0.1, 5.];
            let views = poses
                .iter()
                .enumerate()
                .map(|(camera, p)| {
                    let xy = a.project(p.camera(xyz)).unwrap();
                    Sight {
                        camera,
                        image: Observation {
                            feature: id + 1,
                            pixel: xy,
                            ray: a.ray(xy).unwrap(),
                        },
                        error: 0.,
                    }
                })
                .collect();
            Track {
                xyz,
                views,
                angle: 5.,
                peak: 0.,
            }
        })
        .collect();
    (
        Solution {
            points,
            poses,
            steps: vec![],
        },
        imgs,
        a,
    )
}
#[test]
fn ebene_aus_bildverschiebung_mit_freien_raendern() {
    let (s, i, l) = setup(0.3);
    let set = Settings { pivot: 1, step: 4 };
    let map = compute(&s, &i, l, set, |_, _| Ok(())).unwrap();
    assert!(map.count() > 550, "{} {:?}", map.count(), map.gaps());
    assert!(map.cells[0].hit().is_none());
    for (k, c) in map.cells.iter().enumerate() {
        if let Some(hit) = c.hit() {
            assert!(hit.views.count_ones() >= 2);
            assert_eq!(map.index(map.pixel(k)), Some(k));
            assert_eq!(map.index([-1., 0.]), None);
            let xyz = map.xyz(k).unwrap();
            assert!((xyz[2] - 5.).abs() < 0.04);
            let p = map.project(k, map.frame).unwrap();
            assert!((p[0] - map.pixel(k)[0]).abs() < 1.0e-8);
        }
    }
}
#[test]
fn kein_hintergrund_auf_leerem_feld() {
    let (mut s, mut i, l) = setup(0.3);
    let set = Settings { pivot: 1, step: 4 };
    i.fill(Gray::new(160, 112, vec![127; 160 * 112]).unwrap());
    let map = compute(&s, &i, l, set, |_, _| Ok(())).unwrap();
    assert_eq!(map.count(), 0);
    assert!(map.gaps()[Gap::Contrast as usize] > 500);
    for p in &mut s.poses {
        p.center = [0.; 3];
    }
    assert!(compute(&s, &i, l, set, |_, _| Ok(())).is_err());
}
#[test]
fn fehlende_stuetzen_unsinnige_groesse_und_abbruch() {
    let (s, i, l) = setup(0.3);
    let set = Settings { pivot: 1, step: 4 };
    assert!(compute(&s, &i, l, Settings { step: 0, ..set }, |_, _| Ok(())).is_err());
    assert!(compute(&s, &i[..2], l, set, |_, _| Ok(())).is_err());
    assert_eq!(
        compute(&s, &i, l, set, |_, _| Err("Stopp".into())).unwrap_err(),
        "Stopp"
    );
}
