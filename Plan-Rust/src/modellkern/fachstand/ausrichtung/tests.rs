use super::*;
use crate::vermessung::Source;

pub(in crate::modellkern::fachstand) fn toleranz(lage_mm: f64, hoehe_mm: f64) -> Toleranz {
    Toleranz {
        lage_mm,
        hoehe_mm,
        beleg: "Synthetische Vorgabe".into(),
    }
}
/// Dieselben Messpunkte, aber mit eigenem Nullpunkt und eigener Drehung. Die
/// lokalen Werte entstehen aus den Projektwerten über das Landessystem.
pub(in crate::modellkern::fachstand) fn eigener_nullpunkt(projekt: &System) -> System {
    let placement = Placement {
        local: [100., 50., 0.],
        grid: [670_020., 5_160_030., 260.],
        angle: 10.,
        scale: 1.,
    };
    let mut q = projekt.clone();
    for p in &mut q.pairs {
        p.local = placement.inverse(projekt.placement.map(p.local));
    }
    q.placement = placement;
    q.source = Source::Manual;
    q.evidence = "Synthetischer Bezug des Fachplaners".into();
    q
}
fn nah(a: P, b: P, eps: f64) {
    for i in 0..3 {
        assert!((a[i] - b[i]).abs() < eps, "{a:?} ≠ {b:?}");
    }
}
fn gruende(q: &System, p: &System, t: &Toleranz) -> String {
    ausrichten(q, p, t).unwrap_err().join("\n")
}
/// Von Hand nachvollziehbar: Projekt ohne Drehung bei E 1000, N 2000, H 100.
/// Die Quelle liegt 10 m weiter östlich, ihre X-Achse zeigt nach Norden.
fn handfall() -> (System, System) {
    let bezug = |grid: P, angle: f64, lokal: P| System {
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
        pairs: vec![Pair {
            name: "K1".into(),
            role: Role::Control,
            local: lokal,
            grid: [1010., 2004., 103.],
        }],
        source: Source::Manual,
    };
    (
        // 4 m entlang der eigenen X-Achse, 1 m über dem eigenen Nullpunkt.
        bezug([1010., 2000., 102.], 90., [4., 0., 1.]),
        // 10 m nach rechts, 4 m nach oben im Plan, 3 m über dem Nullpunkt.
        bezug([1000., 2000., 100.], 0., [10., -4., 3.]),
    )
}
#[test]
fn handrechnung_mit_versatz_drehung_und_hoehe() {
    let (q, p) = handfall();
    let a = ausrichten(&q, &p, &toleranz(1., 1.)).unwrap();
    nah(a.versatz, [10., 0., 2.], 1e-9);
    assert!((a.drehung - 90.).abs() < 1e-12);
    assert_eq!((a.faktor, a.kontrollen), (1., 1));
    // Y zeigt im Plan nach unten. Die Y-Achse der Quelle zeigt damit nach Osten.
    nah(a.abbilden([1., 0., 0.]), [10., -1., 2.], 1e-9);
    nah(a.abbilden([0., 1., 0.]), [11., 0., 2.], 1e-9);
    // Gegenrichtung: Das Projekt aus Sicht der Quelle.
    let r = ausrichten(&p, &q, &toleranz(1., 1.)).unwrap();
    assert!((r.drehung + 90.).abs() < 1e-12);
    nah(r.abbilden(a.abbilden([3., -7., 2.5])), [3., -7., 2.5], 1e-9);
}
#[test]
fn zwei_nullpunkte_im_landessystem_werden_aufgeloest() {
    let projekt = System::example();
    let quelle = eigener_nullpunkt(&projekt);
    let a = ausrichten(&quelle, &projekt, &toleranz(6., 3.)).unwrap();
    assert_eq!(a.kontrollen, 2);
    assert!(a.lage_mm < 1e-4 && a.hoehe_mm < 1e-4);
    // Unabhängige Gegenrechnung mit einer Drehmatrix ohne `Placement`.
    let winkel = |g: f64| (g.to_radians().cos(), g.to_radians().sin());
    let (qc, qs) = winkel(10.);
    let (pc, ps) = winkel(projekt.placement.angle);
    for p in [[0., 0., 0.], [100., 50., 0.], [87.25, 61.5, 3.2]] {
        let (x, y) = (p[0] - 100., p[1] - 50.);
        let e = 670_020. + x * qc + y * qs - projekt.placement.grid[0];
        let n = 5_160_030. + x * qs - y * qc - projekt.placement.grid[1];
        let soll = [
            projekt.placement.local[0] + e * pc + n * ps,
            projekt.placement.local[1] + e * ps - n * pc,
            projekt.placement.local[2] + p[2] + 260. - projekt.placement.grid[2],
        ];
        nah(a.abbilden(p), soll, 1e-6);
    }
}
#[test]
fn verschobener_kontrollpunkt_blockiert_in_quelle_und_projekt() {
    let projekt = System::example();
    let quelle = eigener_nullpunkt(&projekt);
    let t = toleranz(6., 3.);
    let mut p = projekt.clone();
    p.pairs[3].grid[0] += 0.06;
    let text = gruende(&quelle, &p, &t);
    assert!(text.contains("Kontrollpunkt „K1“ passt nicht zum Bezug des Projekts"));
    assert!(text.contains("Punkt „K1“ liegt in Quelle und Projekt"));
    assert!(!text.contains("„K2“"), "{text}");
    // Nur die lokale Lage in der Quelle ändert sich.
    let mut q = quelle.clone();
    q.pairs[4].local[1] += 0.25;
    let text = gruende(&q, &projekt, &t);
    assert!(
        text.contains("„K2“") && text.contains("Lage 250,0 mm"),
        "{text}"
    );
    // Nur die Höhe weicht ab.
    let mut q = quelle.clone();
    q.pairs[4].grid[2] += 0.01;
    assert!(gruende(&q, &projekt, &t).contains("Höhe 10,0 mm"));
    // Ein verschobener Nullpunkt trifft alle Punkte.
    let mut q = quelle;
    q.placement.grid[1] += 1.;
    let text = gruende(&q, &projekt, &t);
    assert!(text.contains("„P1“") && text.contains("„K2“"), "{text}");
}
#[test]
fn grenze_der_zulaessigen_abweichung() {
    // K1 weicht im Beispiel um 5 mm in der Lage und 2 mm in der Höhe ab.
    let projekt = System::example();
    let quelle = eigener_nullpunkt(&projekt);
    assert!(ausrichten(&quelle, &projekt, &toleranz(5., 2.)).is_ok());
    assert!(gruende(&quelle, &projekt, &toleranz(4.99, 2.)).contains("„K1“"));
    assert!(gruende(&quelle, &projekt, &toleranz(5., 1.99)).contains("„K1“"));
}
#[test]
fn fehlende_grundlagen_blockieren_mit_grund() {
    let projekt = System::example();
    let quelle = eigener_nullpunkt(&projekt);
    let t = toleranz(6., 3.);
    let mut q = quelle.clone();
    q.crs = "Anderes Gitter".into();
    q.height = "Andere Höhe".into();
    let text = gruende(&q, &projekt, &t);
    assert!(text.contains("Koordinatensystem verschieden") && text.contains("Höhenbezug"));
    // Groß- und Kleinschreibung trennt keine Systeme.
    let mut q = quelle.clone();
    q.crs = q.crs.to_uppercase();
    assert!(ausrichten(&q, &projekt, &t).is_ok());
    // Ohne gemeinsamen Kontrollpunkt fehlt der unabhängige Beleg.
    let mut q = quelle.clone();
    for p in &mut q.pairs[3..] {
        p.name = format!("{}-Fachplaner", p.name);
    }
    assert!(gruende(&q, &projekt, &t).contains("keinen gemeinsamen Kontrollpunkt"));
    let mut q = quelle.clone();
    for p in &mut q.pairs {
        p.role = Role::Tie;
    }
    assert!(gruende(&q, &projekt, &t).contains("keinen gemeinsamen Kontrollpunkt"));
    for falsch in [
        toleranz(0., 3.),
        toleranz(f64::NAN, 3.),
        toleranz(6., 1001.),
        Toleranz {
            beleg: " ".into(),
            ..t.clone()
        },
    ] {
        assert!(ausrichten(&quelle, &projekt, &falsch).is_err());
    }
}
#[test]
fn anderer_massstab_blockiert_erst_bei_messbarer_wirkung() {
    let (mut q, p) = handfall();
    let t = toleranz(5., 5.);
    // 0,1 mm auf 4 m bleibt innerhalb der Vorgabe.
    q.placement.scale = 1.000_025;
    let a = ausrichten(&q, &p, &t).unwrap();
    assert!((a.faktor - 1.000_025).abs() < 1e-12);
    // 40 mm auf 4 m nicht mehr. Der Punkt selbst passt auch dann nicht.
    q.placement.scale = 1.01;
    assert!(gruende(&q, &p, &t).contains("Maßstab"));
}
#[test]
fn zahlen_ohne_negative_null() {
    assert_eq!(zahl(-0.0001, 3), "0,000");
    assert_eq!(zahl(-1.25, 2), "-1,25");
}
