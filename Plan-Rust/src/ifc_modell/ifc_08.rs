//! IFC-08 · IFC2x3-Referenz in Fuß mit verschachtelten Lagen. Die Sollwerte
//! entstehen aus der Fallbeschreibung in Test/IFC-08/Liesmich.md, nicht aus
//! der Datei und nicht aus der Geometriebibliothek.
use super::*;
use crate::ifc_check::{self, lesebericht::Lesebericht};

const DATEI: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/Test/IFC-08/Gebaeude-Fuss.ifc"
));
const FT: f64 = 0.3048;

// Unabhängige Kette: jede Lage als Drehung um Z und Verschiebung in Fuß.
fn drehen(p: V, cos: f64, sin: f64) -> V {
    [cos * p[0] - sin * p[1], sin * p[0] + cos * p[1], p[2]]
}
fn plus(a: V, b: V) -> V {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn grundstueck(p: V) -> V {
    plus([100., 40., 0.], drehen(p, 0., 1.))
}
fn gebaeude(p: V) -> V {
    grundstueck(plus([20., 10., 0.], drehen(p, 0.8, 0.6)))
}
fn wand_og(p: V) -> V {
    gebaeude(plus([0., 0., 10.], plus([5., 0., 0.], p)))
}
fn wand_eg(p: V) -> V {
    gebaeude(plus([2., 0., 0.], drehen(p, 0., 1.)))
}
/// Weltgrenzen eines lokalen Quaders in Metern.
fn quader(lage: fn(V) -> V, lo: V, hi: V) -> (V, V) {
    let mut min = [f64::MAX; 3];
    let mut max = [f64::MIN; 3];
    for i in 0..8 {
        let p = lage([
            if i & 1 == 0 { lo[0] } else { hi[0] },
            if i & 2 == 0 { lo[1] } else { hi[1] },
            if i & 4 == 0 { lo[2] } else { hi[2] },
        ]);
        for k in 0..3 {
            min[k] = min[k].min(p[k] * FT);
            max[k] = max[k].max(p[k] * FT);
        }
    }
    (min, max)
}
fn nah(a: f64, b: f64) {
    assert!((a - b).abs() < 0.00005, "{a} statt {b}")
}
fn grenzen(body: &Body, (lo, hi): (V, V)) {
    for k in 0..3 {
        nah(body.bounds.lo[k], lo[k]);
        nah(body.bounds.hi[k], hi[k]);
    }
}
fn volumen(body: &Body) -> f64 {
    let r = body.bounds.lo;
    body.tri
        .iter()
        .map(|&f| {
            let [a, b, c] = f.map(|p| sub(p, r));
            dot(a, cross(b, c)) / 6.
        })
        .sum::<f64>()
        .abs()
}
fn koerper(scene: &Scene, id: u32) -> &Body {
    scene
        .bodies
        .iter()
        .find(|b| b.info.step == id)
        .unwrap_or_else(|| panic!("#{id} fehlt"))
}

#[test]
fn handrechnung_stimmt_mit_der_beschreibung() {
    // Eckpunkte aus Liesmich.md, dort von Hand hergeleitet.
    let (lo, hi) = quader(wand_og, [0., 0., 0.], [20., 1., 9.]);
    for (a, b) in lo.iter().zip([74.2, 63.4, 10.]) {
        nah(*a, b * FT);
    }
    for (a, b) in hi.iter().zip([87., 80., 19.]) {
        nah(*a, b * FT);
    }
    let (lo, hi) = quader(wand_eg, [0., 0., 0.], [12., 0.8, 9.]);
    for (a, b) in lo.iter().zip([79.2, 53.76, 0.]) {
        nah(*a, b * FT);
    }
    for (a, b) in hi.iter().zip([89.28, 61.6, 9.]) {
        nah(*a, b * FT);
    }
}

#[test]
fn inventur_liest_ifc2x3_ohne_hinweise() {
    let inv = ifc_check::read(DATEI).unwrap();
    assert_eq!(inv.schema, "IFC2X3");
    assert!(inv.warnings.is_empty(), "{:?}", inv.warnings);
    assert_eq!(inv.kinds.get("IFCRELVOIDSELEMENT"), Some(&2));
    assert_eq!(inv.kinds.get("IFCRELFILLSELEMENT"), Some(&1));
}

#[test]
fn lesebericht_trennt_die_abschnitte() {
    let b = Lesebericht::lesen(DATEI);
    let u = b.laenge.clone().unwrap();
    assert_eq!(u.label, "ft");
    nah(u.metres, FT);
    assert!(b.einheiten.iter().any(|l| l.contains("FOOT = 0,3048 METRE")));
    assert!(b.einheiten.iter().any(|l| l.starts_with("Winkel: DEGREE")));
    assert!(b.einheiten.iter().any(|l| l.starts_with("Volumen: CUBIC_METRE")));
    // Grundstück absolut, Gebäude 2, Geschoss 3, Wand 4, Öffnung 5, Fenster 6 Ebenen.
    for (id, n) in [(60, 1), (61, 2), (62, 3), (63, 3), (109, 4), (119, 5), (130, 6), (209, 4), (219, 5), (316, 4)] {
        assert_eq!(b.tiefe.get(&id), Some(&n), "#{id}");
    }
    assert!(b.platzierungen[0].contains("größte Verschachtelung 6 Ebenen"));
    assert!(b.platzierungen.iter().all(|l| !l.contains("weicht")), "{:?}", b.platzierungen);
    assert!(b.platzierungen.iter().all(|l| !l.contains("absolut")));
    let tree: Vec<&str> = b.hierarchie.iter().map(|l| l.trim_start()).collect();
    let pos = |s: &str| tree.iter().position(|l| l.contains(s)).unwrap_or_else(|| panic!("{s} fehlt in {tree:?}"));
    assert!(pos("#34 IFCPROJECT") < pos("#60 IFCSITE"));
    assert!(pos("#60 IFCSITE") < pos("#61 IFCBUILDING"));
    assert!(pos("#62 IFCBUILDINGSTOREY") < pos("enthält #209") && pos("enthält #209") < pos("#63 IFCBUILDINGSTOREY"));
    assert!(pos("#63 IFCBUILDINGSTOREY") < pos("enthält #109"));
    assert!(b.hierarchie.iter().any(|l| l.starts_with("        enthält #130 IFCWINDOW")));
    assert!(b.hierarchie.iter().all(|l| !l.contains("Ohne Zuordnung")));
    assert_eq!(b.gebunden, vec![(109, 119, vec![130]), (209, 219, vec![])]);
    assert!(b.oeffnungen[1].ends_with("ohne Füllung"));
    assert!(b.nicht_unterstuetzt.is_empty(), "{:?}", b.nicht_unterstuetzt);
}

#[test]
fn fussmodell_stimmt_mit_unabhaengiger_messung() {
    ifc_check::read(DATEI).unwrap();
    let scene = decode(DATEI.to_vec(), &AtomicBool::new(false)).unwrap();
    assert_eq!(scene.unit.label, "ft");
    assert!(scene.suspect.is_none(), "{:?}", scene.suspect);
    let og = koerper(&scene, 109);
    assert_eq!(og.openings, 1);
    grenzen(og, quader(wand_og, [0., 0., 0.], [20., 1., 9.]));
    nah(volumen(og), (20. * 1. * 9. - 4. * 1. * 5.) * FT.powi(3));
    let fenster = koerper(&scene, 130);
    grenzen(fenster, quader(wand_og, [6., 0.25, 3.], [10., 0.75, 8.]));
    nah(volumen(fenster), 4. * 0.5 * 5. * FT.powi(3));
    let eg = koerper(&scene, 209);
    assert_eq!(eg.openings, 1);
    grenzen(eg, quader(wand_eg, [0., 0., 0.], [12., 0.8, 9.]));
    nah(volumen(eg), (12. * 0.8 * 9. - 3. * 0.8 * 5.) * FT.powi(3));
    // Die Profilfolge bleibt ausgelassen und steht im Bericht.
    assert_eq!(scene.bodies.len(), 3);
    assert_eq!(scene.skipped, 1);
    let b = scene.bericht.as_ref().unwrap();
    assert_eq!(b.nicht_unterstuetzt.len(), 1, "{:?}", b.nicht_unterstuetzt);
    let line = &b.nicht_unterstuetzt[0];
    assert!(line.starts_with("#316 IFCBUILDINGELEMENTPROXY"), "{line}");
    assert!(line.contains("IFCSECTIONEDSPINE (SectionedSpine)"), "{line}");
}

#[test]
fn fuss_mit_millimeterbasis_ergibt_denselben_massstab() {
    let text = String::from_utf8(DATEI.to_vec())
        .unwrap()
        .replace("#10=IFCSIUNIT(*,.LENGTHUNIT.,$,.METRE.)", "#10=IFCSIUNIT(*,.LENGTHUNIT.,.MILLI.,.METRE.)")
        .replace("IFCLENGTHMEASURE(0.3048)", "IFCLENGTHMEASURE(304.8)");
    let scene = decode(text.into_bytes(), &AtomicBool::new(false)).unwrap();
    nah(scene.unit.metres, FT);
    grenzen(koerper(&scene, 109), quader(wand_og, [0., 0., 0.], [20., 1., 9.]));
}

#[test]
fn falscher_fussfaktor_bleibt_gesperrt() {
    let text = String::from_utf8(DATEI.to_vec())
        .unwrap()
        .replace("IFCLENGTHMEASURE(0.3048)", "IFCLENGTHMEASURE(0.3)");
    let inv = ifc_check::read(text.as_bytes()).unwrap();
    assert!(inv.warnings[0].contains("widersprüchlich"), "{:?}", inv.warnings);
    let e = decode(text.into_bytes(), &AtomicBool::new(false)).err().unwrap();
    assert!(e.contains("FOOT"), "{e}");
}
