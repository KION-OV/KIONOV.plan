use super::*;
use super::{
    dialog::Pad,
    fang::{Background, Feature, Query},
    mass::Mode,
    skizze::{Sketch, Tool},
};
use crate::kern::{Doc, Item, Kind, Pt};
use eframe::egui::Context;
use geometriekern::konstruktion::Frame;
fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 2e-10, "{a} <> {b}")
}
fn xy(close: Point, want: Point) {
    near(close.dist(want), 0.)
}
fn line(id: u32, a: Point, b: Point) -> Item {
    Item {
        id,
        kind: Kind::Line,
        a: Pt { x: a.x, y: a.y },
        b: Pt { x: b.x, y: b.y },
        ..Default::default()
    }
}
fn query(x: f64, y: f64) -> Query {
    Query {
        at: p(x, y),
        scale: 150.,
        snap: true,
        grid: 0.1,
        shift: false,
        pin: None,
        detach: false,
    }
}
fn plan() -> Plan {
    let mut v = Plan::new(&Context::default());
    let (d, b) = crate::wohnhaus::project().unwrap();
    v.show_residence(d, b);
    v
}
#[test]
fn masse_in_gemischten_einheiten_und_vorzeichen() {
    for x in [
        "−2,354 m",
        "-235.4 cm",
        "-2354 mm",
        "  −2354    ",
        "-2354mm",
        "-235,4 Centimetri",
    ] {
        near(number(x).unwrap(), -2.354)
    }
    for x in ["+90°", "90", "100 gon", "1,57079632679 rad"] {
        near(mass::angle(x).unwrap(), std::f64::consts::FRAC_PI_2)
    }
    for x in [
        "cm",
        "12.5.8",
        "2 5",
        "NaN",
        "3e5",
        "--7",
        "1,5 cm mm",
        "1:50",
        "0.1°",
        "4 m 5 cm",
        "3 mm²",
    ] {
        assert!(number(x).is_err(), "{x}")
    }
    assert!(mass::angle("15 mm").is_err());
    assert!(mass::height(10000.0001).is_err());
}
#[test]
fn lageauftrag_italienisch_deutsch_und_bearbeiteter_text() {
    let one = auftrag::direct(mass::EXAMPLE).unwrap();
    let two = auftrag::direct("Ampliamento 425 cm x 2,8 m da X 20 cm Y 3,8 m a 17,5° quota 1,12 m")
        .unwrap();
    assert_eq!(one.recipe, two.recipe);
    near(one.recipe.profile().unwrap().measure().unwrap().area, 11.9);
    for bad in ["bei 90 Grad", "und 7 m", "Unterkante -30", " 200 mm"] {
        assert!(auftrag::direct(&format!("{} {bad}", mass::EXAMPLE)).is_err())
    }
    for (good, w) in [("17,5 Meter", 17500.), ("7.2mm", 7.2)] {
        near(
            auftrag::direct(&mass::EXAMPLE.replace("4,25 m", good))
                .unwrap()
                .recipe
                .breite,
            w,
        )
    }
    for bad in ["0 m", "−2 m", "17,5 Grad", "7.2mm mm", "1,5 cm 7mm", "−2"] {
        assert!(auftrag::direct(&mass::EXAMPLE.replace("4,25 m", bad)).is_err())
    }
    let mut s = one.clone();
    s.recipe.placement.as_mut().unwrap().z += 0.1;
    assert!(s.validate().is_err());
    let mut s = one;
    s.model = Some("test".into());
    assert!(s.validate().is_err())
}
#[test]
fn fang_reihenfolge_bei_kreuzung_lot_und_hilfslinie() {
    let doc = Doc {
        items: vec![
            line(5, p(0., 2.), p(9., 2.)),
            line(3, p(4., 1.), p(4., 4.)),
            line(4, p(2.8, 2.025), p(4., 2.025)),
        ],
    };
    let bg = Background::build(&doc, &Registry::default(), "", None);
    let sk = Sketch::default();
    let all = query(4.001, 2.001).hits(&sk, Some(&bg));
    assert_eq!(all.choices[0].feature, Feature::Intersection);
    xy(all.choices[0].at, p(4., 2.));
    assert!(all
        .choices
        .iter()
        .any(|q| q.feature == Feature::End && q.at == p(4., 2.025)));
    let mut s = Sketch::default();
    s.append(p(3., 4.)).unwrap();
    let h = query(3.008, 1.97).hits(&s, Some(&bg));
    assert_eq!(h.choices[0].feature, Feature::Foot);
    xy(h.choices[0].at, p(3., 2.));
    let mut q = query(1.51, 2.001);
    q.pin = Some(Frame::new(p(1., 1.), p(1., 2.)).unwrap());
    q.shift = true;
    let h = q.hits(&s, Some(&bg));
    xy(h.choices[0].at, p(1.5, 2.));
    assert_eq!(h.choices[0].feature, Feature::Along);
    q.snap = false;
    q.shift = false;
    let r = q.hits(&s, Some(&bg));
    assert_eq!(r.choices.len(), 1);
    xy(r.choices[0].at, q.at)
}
#[test]
fn kreismitte_weit_vom_bogen_und_ausgeblendete_quellen() {
    let mut profile = niche();
    profile.outside = Path::new(p(0., 2.));
    profile.outside.edges = vec![Edge::arc(p(2., 0.), p(4., 2.))];
    profile.holes.clear();
    let mut sk = Sketch::existing(profile);
    let q = query(1.986, 2.01).hits(&sk, None);
    assert_eq!(q.choices[0].feature, Feature::Center);
    xy(q.choices[0].at, p(2., 2.));
    let mut shape = Drawing {
        title: "Bogen".into(),
        shape: sk.geom.take().unwrap(),
        floor: "OG".into(),
        source: None,
        z: 0.,
    };
    let mut dict = Registry::default();
    dict.0.insert("a".into(), shape.clone());
    shape.floor = "EG".into();
    dict.0.insert("b".into(), shape);
    let bg = Background::build(&Doc::default(), &dict, "OG", Some("a"));
    let hit = query(1.986, 2.01).hits(&sk, Some(&bg));
    assert_eq!(hit.choices[0].feature, Feature::Grid);
    assert_eq!(hit.visits, 0)
}
#[test]
fn achsenfesthaltung_ueber_zoombereich_und_ausserhalb_des_rasters() {
    let mut sk = Sketch::default();
    sk.append(p(-1.000012, 4.562)).unwrap();
    let a = Frame::new(p(5.123, 2.345), p(7., 2.)).unwrap();
    let goal = a.place(p(4.225, 0.)).unwrap();
    for scale in [0.02, 36., 179., 2000., 2_000_000.] {
        let mut q = query(0., 0.);
        q.at = goal + a.axis().normal() * 0.0441;
        q.pin = Some(a);
        q.scale = scale;
        q.shift = true;
        q.snap = false;
        let hit = q.hits(&sk, None);
        xy(hit.choices[0].at, goal);
        let data = mass::point(a, Mode::Relative, ["4225", "0"]).unwrap();
        xy(data, goal);
        xy(
            mass::point(a, Mode::Polar, ["422,5cm", "0 rad"]).unwrap(),
            goal,
        )
    }
}
#[test]
fn ungeltende_massfelder_veraendern_weder_zeichnung_noch_hoehe() {
    let plan = plan();
    let mut a = Pad::new(&plan, None).unwrap();
    a.start_measure(false);
    let m = a.sheet.as_mut().unwrap();
    m.input = ["-1,2 m".into(), "445 cm".into()];
    m.z = "91°".into();
    assert!(a.finish_measure().is_err() && a.sheet.is_some());
    assert!(a.state.sketch.geom.is_none() && a.state.z == 0.);
    a.sheet.as_mut().unwrap().z = "0,1625 m".into();
    a.finish_measure().unwrap();
    near(a.state.z, 0.1625);
    let base = a.state.sketch.clone();
    a.start_measure(false);
    let s = a.sheet.as_mut().unwrap();
    s.mode = Mode::Polar;
    s.input = ["0 mm".into(), "125,3°".into()];
    s.z = "240mm".into();
    assert!(a.finish_measure().is_err());
    assert!(a.state.sketch == base);
    assert_eq!(a.state.z, 0.1625);
    assert!(a.prepare(&plan, false).is_err());
    a.sheet = None;
    a.start_measure(false);
    let s = a.sheet.as_mut().unwrap();
    s.mode = Mode::Polar;
    s.input = ["425cm".into(), "17,5 grad".into()];
    a.finish_measure().unwrap();
    let r = a.state.sketch.current().unwrap();
    near(r.start.dist(r.end()), 4.25);
    near((r.end() - r.start).angle().to_degrees(), 17.5)
}
#[test]
fn kreisradius_aus_polarem_feld_und_keine_autorundung() {
    let plan = plan();
    let mut a = Pad::new(&plan, None).unwrap();
    a.state.sketch.choose(Tool::Circle).unwrap();
    let exact = p(2.345678912341, 1.009283746551);
    a.state.sketch.append(exact).unwrap();
    a.start_measure(false);
    let s = a.sheet.as_mut().unwrap();
    xy(s.at.origin(), exact);
    assert!(s.input.iter().all(String::is_empty));
    s.input = ["675,5 mm".into(), "76,34 gon".into()];
    s.mode = Mode::Polar;
    a.finish_measure().unwrap();
    let ring = a.state.sketch.current().unwrap();
    assert!(ring.closed());
    near(
        Profile::new(ring.clone()).measure().unwrap().area,
        std::f64::consts::PI * 0.6755f64.powi(2),
    )
}
#[test]
fn vorgabe_nur_fuer_neue_koerper_und_migration() {
    let mut plan = plan();
    let mut a = Pad::new(&plan, None).unwrap();
    a.load_example();
    let plain = a.state.candidate().unwrap();
    let old = serde_json::to_value(&plain).unwrap();
    assert!(old.get("z").is_none());
    assert_eq!(serde_json::from_value::<Drawing>(old).unwrap(), plain);
    a.state.z = 1.36;
    a.prepare(&plan, false).unwrap();
    let rec = a.check.take().unwrap();
    rec.apply(&mut plan).unwrap();
    let f = plan.form_from_profile(&rec.key).unwrap();
    near(f.base, 1.36);
    let mut q = rec.after.unwrap();
    q.z = 1.31;
    let r = modell::Receipt::preview(&plan, Some(&rec.key), Some(q)).unwrap();
    r.apply(&mut plan).unwrap();
    near(plan.form_from_profile(&r.key).unwrap().base, 1.31);
    near(f.base, 1.36)
}
