use super::*;
fn calc(s: &[Station]) -> Network {
    solve(s, &vec![true; s.len()]).unwrap()
}
#[test]
fn projektnorden_fassade_hauseingang_keller() {
    let s = beispiel::tour();
    let n = calc(&s);
    assert!(n.complete());
    assert_eq!(n.controls, 6);
    assert_eq!(n.within, 6);
    assert_eq!(n.links.len(), 3);
    for (i, p) in beispiel::locations().into_iter().enumerate() {
        let q = n.locations[i].unwrap();
        assert_eq!(q.via, p.via);
        assert_eq!(q.steps, p.steps);
        assert!((p.scale - q.scale).abs() < 1e-10);
        for at in [[2., 4., 5.], [-5., -12., 13.]] {
            assert!(passung::distance(p.map(at), q.map(at)) < 1e-9);
            assert!(passung::distance(at, q.local(q.map(at))) < 1e-9);
        }
    }
    assert!(
        passung::distance(
            n.map(3, s[3].ties.last().unwrap().at).unwrap(),
            [1.5, 6.8, -2.88]
        ) < 1e-9
    );
}
#[test]
fn luecke_verhindert_fortschreibung_auch_nach_dem_uebergang() {
    let mut s = beispiel::tour();
    s[2].ties.retain(|p| p.code != "T03" && p.code != "T04");
    let n = calc(&s);
    assert_eq!(n.open, vec![2, 3]);
    assert!(!n.complete());
    assert!(n.map(3, s[3].ties[0].at).is_none());
    let n = solve(&beispiel::tour(), &[true, false, true, true]).unwrap();
    assert_eq!(n.open, vec![1, 2, 3]);
    assert_eq!(n.controls, 0);
}
#[test]
fn kontrollfehler_dreht_die_kette_nicht() {
    let mut s = beispiel::tour();
    let before = calc(&s);
    s[2].ties[4].at[2] += 0.2;
    let n = calc(&s);
    assert_eq!(before.locations, n.locations);
    assert!(!n.complete());
    assert_eq!(n.within, 5);
    s[3].ties.retain(|p| p.role != Role::Check);
    assert!(calc(&s).links[2]
        .warning
        .as_deref()
        .unwrap()
        .contains("fehlt"));
}
#[test]
fn falsche_laserlaenge_wird_nicht_stillschweigend_skaliert() {
    let mut s = beispiel::tour();
    s[1].relative = false;
    let n = calc(&s);
    assert_eq!(n.open, vec![1, 2, 3]);
    assert!(n.links[0].warning.is_some());
    let mut s = beispiel::tour();
    for t in s[3].ties.iter_mut().take(4).enumerate() {
        t.1.at = [t.0 as f64, 3., 0.]
    }
    assert_eq!(calc(&s).open, vec![3]);
}
#[test]
fn indirekter_anschluss_und_kontrollschleife() {
    let mut s = beispiel::tour();
    let known = beispiel::locations();
    let t = s[0].ties[1].clone();
    let mut back = t.clone();
    back.at = known[3].local(t.at);
    s[3].ties.push(back);
    let initial = calc(&s);
    assert!(initial.complete());
    s[3].ties.last_mut().unwrap().at[0] += 0.03;
    let other = calc(&s);
    assert_eq!(other.locations, initial.locations);
    assert!(!other.complete());
    assert!(other.links.iter().any(|l| !l.used
        && l.warning
            .as_ref()
            .is_some_and(|s| s.contains("Widerspruch"))));
}
#[test]
fn doppelte_und_verwechselte_marken_verhindern() {
    let s = beispiel::tour();
    let mut n = s.clone();
    n[1].ties[4].role = Role::Anchor;
    assert!(validate(&n).is_err());
    let mut n = s.clone();
    n[3].ties[0].code = "k02".into();
    assert!(validate(&n).is_err());
    let mut n = s.clone();
    n[3].ties[0].at = n[3].ties[4].at;
    assert!(validate(&n).is_err());
    let mut n = s.clone();
    n[0].label = "=cmd".into();
    assert!(validate(&n).is_err());
    let mut n = s.clone();
    n[2].ties[4].at = [f64::NAN; 3];
    assert!(validate(&n).is_err());
    assert!(solve(&s, &[]).is_err());
}
