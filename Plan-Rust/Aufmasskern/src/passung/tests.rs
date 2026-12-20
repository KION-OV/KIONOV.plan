use super::*;
use crate::wolke::example::{local, TARGETS};

fn xy() -> (Vec<Xyz>, Vec<Xyz>) {
    let target: Vec<_> = (0..35)
        .flat_map(|i| {
            (0..28).map(move |j| [i as f64 / 6., j as f64 / 7., (i * j % 17) as f64 * 0.1])
        })
        .collect();
    let mut source: Vec<_> = target.iter().skip(37).copied().map(local).collect();
    source.extend(vec![[8., 9., 10.]; 250]);
    (source, target)
}
#[test]
fn bekannte_raumlage_und_verschobene_kontrolle() {
    let (a, b) = xy();
    let mut markers = example();
    for p in &mut markers[..5] {
        p.target[0] += 0.003
    }
    let q = register(&a, &b, markers.clone(), true, |_| Ok(())).unwrap();
    assert!(q.sweeps.len() >= 2);
    assert!((q.sweeps[0].rms_mm - 3.).abs() < 1e-6);
    assert!((q.pose().yaw() - 36.869897645844).abs() < 1e-8);
    assert!(distance(q.pose().offset, [2.4, -1.8, 0.65]) < 1e-8);
    assert!(q.checks().max_mm < 1e-6 && q.issue().is_none());
    assert_eq!(q.sweeps[0].matched, 943);
    markers[5].target[0] += 0.026;
    let v = register(&a, &b, markers, true, |_| Ok(())).unwrap();
    assert_eq!(q.sweeps, v.sweeps);
    assert!(v.issue().is_some() && v.checks().outside == 1);
    let s = serde_json::to_string(&v).unwrap();
    let y: Report = serde_json::from_str(&s).unwrap();
    assert_eq!(v, y);
    y.validate().unwrap();
}
#[test]
fn mehrdeutige_lage_spiegelung_falsche_einheit_und_doppelte_punkte_abweisen() {
    let mut m = example();
    m.truncate(3);
    assert!(initial(&m).is_ok());
    m[2].source = local([3., 0., 0.]);
    m[2].target = [3., 0., 0.];
    assert!(initial(&m).is_err());
    let mut m = example();
    m[5].target = m[1].target;
    assert!(initial(&m).is_err());
    for k in [-1., 0.001, 1000.] {
        let mut m = example();
        for p in &mut m {
            p.source[0] *= k
        }
        assert!(initial(&m).is_err());
    }
}
#[test]
fn schraege_achse_mit_grossem_rechtswert_und_rueckweg() {
    let r = Rigid {
        rotation: [[1., 0., 0.], [0., 0.8, -0.6], [0., 0.6, 0.8]],
        offset: [38_617_033.1, 5_212_340.12, 733.],
    };
    let mut m = example();
    for p in &mut m {
        p.source = p.target;
        p.target = r.map(p.source)
    }
    let result = initial(&m).unwrap();
    for p in TARGETS {
        assert!(distance(result.unmap(r.map(p)), p) < 1e-7);
        assert!(distance(r.compose(result).map(p), r.map(result.map(p))) < 1e-7);
    }
}
#[test]
fn kleine_ueberdeckung_ohne_kontrollen_oder_nur_wiederholungen_bleibt_offen() {
    let (a, b) = xy();
    let mut m = example();
    m.truncate(5);
    assert!(register(&a, &b, m, false, |_| Ok(()))
        .unwrap()
        .issue()
        .is_some());
    let r = register(&vec![a[0]; 35], &b, example(), true, |_| Ok(())).unwrap();
    assert_eq!(r.sweeps[0].matched, 1);
    assert!(r.issue().is_some());
    let mut r = register(&a, &b, example(), false, |_| Ok(())).unwrap();
    r.sweeps[0].pose.offset[1] += 0.005;
    assert!(r.validate().is_err());
    assert_eq!(
        register(&a, &b, example(), true, |_| Err("Stopp".into())).unwrap_err(),
        "Stopp"
    );
}
