use super::*;
use crate::vermessung::{Placement, Source};

/// Derselbe Bezug, aber der Nullpunkt liegt 10 m östlicher und 2 m tiefer.
pub(in crate::modellkern::fachstand) fn anderer_nullpunkt(s: &System) -> System {
    let mut n = s.clone();
    n.placement.grid[0] += 10.;
    n.placement.grid[2] -= 2.;
    n.source = Source::Manual;
    n
}
fn text(a: &System, b: &System) -> String {
    abweichungen(a, b).join("\n")
}
#[test]
fn unveraenderter_bezug_ist_ohne_befund() {
    let s = System::example();
    assert!(verwendbar(&s).is_ok());
    assert!(abweichungen(&s, &s).is_empty());
    // Dieselbe Abbildung, nur über einen anderen Ankerpunkt beschrieben.
    let mut n = s.clone();
    n.placement.local = [40., -25., 3.];
    n.placement.grid = s.placement.map(n.placement.local);
    n.source = Source::Manual;
    n.crs = format!(" {} ", s.crs.to_uppercase());
    assert_eq!(text(&s, &n), "");
}
#[test]
fn abweichender_nullpunkt_von_hand_gerechnet() {
    let bezug = |grid: P, angle: f64| System {
        crs: "Beispielgitter M1".into(),
        height: "Lokale Beispielhöhe".into(),
        evidence: "Handrechnung".into(),
        convergence: None,
        placement: Placement {
            local: [0.; 3],
            grid,
            angle,
            scale: 1.,
        },
        pairs: vec![],
        source: Source::Manual,
    };
    let a = bezug([1000., 2000., 100.], 0.);
    let b = bezug([1010., 2000., 102.], 90.);
    assert_eq!(nullpunkt(&a, &b), [10., 0., 2.]);
    assert_eq!(
        text(&a, &b),
        "Nullpunkt abweichend: Ost 10,000 m, Nord 0,000 mm, Höhe 2,000 m.\nDrehung abweichend: 90,000000°."
    );
    assert!(text(&b, &a).contains("Drehung abweichend: -90,000000°"));
    // 350° und −10° sind dieselbe Richtung.
    assert_eq!(text(&bezug([0.; 3], 350.), &bezug([0.; 3], -10.)), "");
}
#[test]
fn abweichender_nullpunkt_gegen_drehmatrix() {
    // Unabhängige Gegenrechnung: Nullpunkt = Gitterpunkt − Drehung · Anker.
    let ursprung = |s: &System| {
        let w = s.placement.angle.to_radians();
        let [x, y, z] = s.placement.local;
        let f = s.placement.scale;
        [
            s.placement.grid[0] - f * (x * w.cos() + y * w.sin()),
            s.placement.grid[1] - f * (x * w.sin() - y * w.cos()),
            s.placement.grid[2] - z,
        ]
    };
    let a = System::example();
    let mut b = anderer_nullpunkt(&a);
    b.placement.angle += 7.5;
    let (von, nach, ist) = (ursprung(&a), ursprung(&b), nullpunkt(&a, &b));
    for i in 0..3 {
        assert!((nach[i] - von[i] - ist[i]).abs() < 1e-6);
    }
    let t = text(&a, &b);
    assert!(
        t.contains("Nullpunkt abweichend") && t.contains("7,500000°"),
        "{t}"
    );
}
#[test]
fn verschobener_oder_fehlender_kontrollpunkt() {
    let a = System::example();
    let mut b = a.clone();
    b.pairs[3].grid[1] += 0.06;
    assert_eq!(
        text(&a, &b),
        "Kontrollpunkt „K1“ verschoben: Landeskoordinate um 60,000 mm, Lage im Projekt um 0,000 mm."
    );
    let mut b = a.clone();
    b.pairs[4].local[0] -= 0.25;
    assert!(text(&a, &b).contains("„K2“ verschoben"));
    let mut b = a.clone();
    b.pairs[3].role = Role::Tie;
    assert_eq!(text(&a, &b), "„K1“ ist kein Kontrollpunkt mehr.");
    let mut b = a.clone();
    b.pairs.remove(4);
    assert_eq!(text(&a, &b), "Kontrollpunkt „K2“ fehlt.");
    // Ein zusätzlicher Punkt verschiebt nichts.
    assert_eq!(text(&b, &a), "");
}
#[test]
fn grenze_zwischen_rauschen_und_messbarer_verschiebung() {
    let a = System::example();
    let mut b = a.clone();
    b.pairs[3].local[2] += 1e-7;
    assert_eq!(text(&a, &b), "");
    b.pairs[3].local[2] += 1e-5;
    assert!(text(&a, &b).contains("„K1“ verschoben"));
}
#[test]
fn anderes_system_wird_nicht_in_zahlen_verglichen() {
    let a = System::example();
    let mut b = anderer_nullpunkt(&a);
    b.crs = "Anderes Gitter".into();
    b.height = "Andere Höhe".into();
    let g = abweichungen(&a, &b);
    assert_eq!(g.len(), 2);
    assert!(g[0].contains("Koordinatensystem") && g[1].contains("Höhenbezug"));
}
#[test]
fn bezug_ohne_kontrollpunkt_ist_nicht_verwendbar() {
    let mut s = System::example();
    s.pairs.truncate(3);
    assert!(verwendbar(&s).unwrap_err().contains("Kontrollpunkt"));
}
