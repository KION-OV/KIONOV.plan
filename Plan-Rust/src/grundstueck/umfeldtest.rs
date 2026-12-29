//! LAND-13 · Abnahme nach `Test/LAND-13/Handrechnung.md`. Die Sollwerte stehen
//! dort und wurden vor der Umsetzung festgelegt. Das Luftbild prüft
//! `dialog/luftbild.rs`, die Szene der 3D-Ansicht `raum/umfeld.rs`.
use super::beispiel::{ohne_hoehe, xy};
use super::umgebung::koerper::{bilden, Ebenenbild, Gezeigt, Umfeld, ANGENOMMEN};
use super::umgebung::{legende::offen, Ebenenart, Form, Hoehen, Vorgang};
use super::*;
use crate::agent::fachauftraege::probe;
use crate::app::Plan;
use crate::baukoerper::Face;
use eframe::egui::Context;
use serde_json::json;

const OSM: &str = include_str!("../../Test/LAND-13/Umgebung.osm");

fn near(a: f64, b: f64, tol: f64) {
    assert!((a - b).abs() <= tol, "{a} ≠ {b} (±{tol})");
}
fn plan() -> Box<Plan> {
    let mut p = Box::new(Plan::new(&Context::default()));
    p.entry.open = false;
    p.konto.ohne_ki();
    p.doc = Default::default();
    p.book = Default::default();
    p.grundstueck_beispiel().unwrap();
    p.grundstueck_anwenden(None, ohne_hoehe()).unwrap();
    p
}
fn stand(p: &Plan) -> Option<Grundstueck> {
    p.book.site.grundstueck.as_deref().cloned()
}
fn ebene<'a>(u: &'a Umfeld, name: &str) -> &'a Ebenenbild {
    u.ebenen.iter().find(|e| e.name == name).unwrap_or_else(|| panic!("{name} fehlt"))
}
fn gezeigt<'a>(u: &'a Umfeld, name: &str) -> &'a Gezeigt {
    u.ebenen.iter().flat_map(|e| &e.gezeigt).find(|g| g.name == name).unwrap_or_else(|| panic!("{name} fehlt"))
}
fn hoehen(g: &Gezeigt, unten: f64, oben: f64, angenommen: bool) {
    near(g.unten, unten, 1e-6);
    near(g.oben, oben, 1e-6);
    assert_eq!(g.angenommen, angenommen, "{}", g.name);
}
/// Dreiecke, deren Ecken alle im Rechteck liegen.
fn darin(u: &Umfeld, x: [f64; 2], y: [f64; 2]) -> Vec<Face> {
    let t = 1e-6;
    let innen = |p: Pt| (x[0] - t..=x[1] + t).contains(&p.x) && (y[0] - t..=y[1] + t).contains(&p.y);
    u.flaechen.iter().filter(|f| f.points.iter().all(|&(p, _)| innen(p))).copied().collect()
}
/// Rauminhalt aus den Randflächen, nur bei geschlossenem Körper richtig.
fn inhalt(f: &[Face]) -> f64 {
    let o = f[0].points[0];
    f.iter()
        .map(|f| {
            let [a, b, c] = f.points.map(|(p, z)| [p.x - o.0.x, p.y - o.0.y, z - o.1]);
            (a[0] * (b[1] * c[2] - b[2] * c[1]) + a[1] * (b[2] * c[0] - b[0] * c[2]) + a[2] * (b[0] * c[1] - b[1] * c[0])) / 6.
        })
        .sum()
}

/// Abnahme: Nachbargebäude mit belegter Höhe.
#[test]
fn nachbarhaus_hat_die_belegte_hoehe() {
    let p = plan();
    let u = bilden(&p.book.site);
    hoehen(gezeigt(&u, "Nachbarhaus 200"), -0.1, 8.5, false);
    let f = darin(&u, [-12., -4.], [-18., -8.]);
    near(inhalt(&f).abs(), 768., 1e-6);
    // Alle Flächen zeigen nach außen.
    assert!(inhalt(&f) > 0.);
    let z = f.iter().flat_map(|f| f.points).map(|(_, z)| z);
    near(z.clone().fold(f64::INFINITY, f64::min), -1.1, 1e-6);
    near(z.fold(f64::NEG_INFINITY, f64::max), 8.5, 1e-6);
    assert!(f.iter().any(|f| f.points.iter().any(|&(_, z)| (z - 5.9).abs() < 1e-6)), "Traufe");
    assert!(f.iter().all(|f| f.color != ANGENOMMEN));
}

/// Abnahme: Baum ohne Höhenangabe, die Annahme bleibt erkennbar.
#[test]
fn baum_ohne_hoehe_bleibt_als_annahme_erkennbar() {
    let p = plan();
    let vorher = stand(&p);
    let u = bilden(&p.book.site);
    hoehen(gezeigt(&u, "Birke"), 1.5, 9.5, true);
    hoehen(gezeigt(&u, "Linde"), 1.8, 13.5, false);
    let f = darin(&u, [38., 42.], [-22., -18.]);
    assert!(!f.is_empty() && f.iter().all(|f| f.color == ANGENOMMEN));
    assert_eq!(offen(ebene(&u, "Bäume")), "1 Höhe angenommen");
    // Die Annahme gelangt nicht ins Projekt.
    assert_eq!(stand(&p), vorher);
    let g = vorher.unwrap();
    let birke = g.ebenen.iter().flat_map(|e| &e.objekte).find(|o| o.name == "Birke").unwrap();
    assert_eq!(birke.hoehen, Hoehen::default());

    hoehen(gezeigt(&u, "Schuppen"), 2.5, 8.5, true);
    assert_eq!(offen(ebene(&u, "Nachbargebäude")), "1 Höhe angenommen");
}

/// Abnahme: dieselbe Stelle im Lageplan und in 3D, auch bei gedrehter Lage.
#[test]
fn lageplan_und_3d_zeigen_dieselbe_stelle() {
    let mut p = plan();
    for lage in [Lage { ursprung: xy(0., 0.), drehung: 0. }, Lage { ursprung: xy(10., 5.), drehung: 30. }] {
        p.grundstueck_anwenden(None, vec![Schritt::Lage(lage)]).unwrap();
        let u = bilden(&p.book.site);
        for (name, soll) in [("Birke", xy(40., 20.)), ("Linde", xy(46., 26.)), ("Nachbarhaus 200", xy(-8., 13.))] {
            let ist = lage.gitter(gezeigt(&u, name).ort);
            near(ist[0], soll[0], 1e-3);
            near(ist[1], soll[1], 1e-3);
        }
    }
    let u = bilden(&p.book.site);
    let birke = gezeigt(&u, "Birke").ort;
    near(birke.x, 33.481, 1e-3);
    near(birke.y, 2.010, 1e-3);
}

/// Abnahme: Eine ausgeblendete Ebene fehlt in beiden Ansichten.
#[test]
fn ausgeblendete_ebene_fehlt_und_kommt_mit_ruecknahme_zurueck() {
    let mut p = plan();
    let (vorher, schritte) = (stand(&p), p.back.len());
    let alle = bilden(&p.book.site);
    let aus = Schritt::Umgebung(Vorgang::Sichtbar { ebene: "Nachbargebäude".into(), an: false });
    p.grundstueck_anwenden(None, vec![aus]).unwrap();
    assert_eq!(p.back.len(), schritte + 1);
    let u = bilden(&p.book.site);
    let namen: Vec<&str> = u.ebenen.iter().map(|e| e.name.as_str()).collect();
    assert_eq!(namen, ["Straßen", "Bäume", "Gewässer"]);
    assert!(darin(&u, [-12., -4.], [-18., -8.]).is_empty());
    assert!(!u.flaechen.is_empty() && u.flaechen.len() < alle.flaechen.len());
    // Der Lageplan zeichnet nach demselben Schalter.
    let formen = |p: &Plan| {
        let c = Context::default();
        // Der Programmstart richtet die Schriften ein.
        drop(Box::new(Plan::new(&c)));
        let g = stand(p).unwrap();
        let bild = |q: XY| eframe::egui::pos2((q[0] - xy(0., 0.)[0]) as f32, (xy(0., 0.)[1] - q[1]) as f32);
        let mut n = 0;
        let _ = c.run(Default::default(), |c| {
            let maler = c.layer_painter(eframe::egui::LayerId::background());
            dialog::ebenen_probe(&maler, &g, &bild);
            n = c.graphics(|g| g.get(maler.layer_id()).map_or(0, |l| l.all_entries().count()));
        });
        n
    };
    let ohne = formen(&p);

    // Speichern und erneut öffnen.
    let text = serde_json::to_string(&p.book).unwrap();
    let book: crate::detail::Book = serde_json::from_str(&text).unwrap();
    book.site.validate().unwrap();
    assert_eq!(bilden(&book.site).ebenen, u.ebenen);

    p.history(false);
    assert_eq!(stand(&p), vorher);
    assert_eq!(bilden(&p.book.site).ebenen, alle.ebenen);
    assert!(formen(&p) > ohne);
}

#[test]
fn ohne_gelaende_ohne_lage_und_ohne_grundstueck() {
    let mut p = plan();
    let mut site = crate::gelaende::Site::default();
    assert!(bilden(&site).ebenen.is_empty());
    site.grundstueck = p.book.site.grundstueck.take();
    // Projekt-Null liegt auf 0,00 m, ein Baum ohne Höhen steht darauf.
    hoehen(gezeigt(&bilden(&site), "Birke"), 0., 8., true);
    hoehen(gezeigt(&bilden(&site), "Linde"), 102.3, 114., false);
    let mut g = Grundstueck::neu(Bezug::Utm32).unwrap();
    g.ebenen = site.grundstueck.take().unwrap().ebenen;
    site.grundstueck = Some(Box::new(g));
    assert!(bilden(&site).flaechen.is_empty() && bilden(&site).ebenen.is_empty());
}

/// Entferntes und Gebäude, die nur als Linie vorliegen, werden gezählt.
#[test]
fn fehlende_koerper_werden_genannt() {
    let mut p = plan();
    let neu = |name: &str, form, punkte| {
        let objekt = umgebung::Objekt { name: name.into(), form, punkte, hoehen: Hoehen::default() };
        Schritt::Umgebung(Vorgang::Objekt { ebene: "Nachbargebäude".into(), objekt })
    };
    p.grundstueck_anwenden(
        None,
        vec![
            neu("Offener Umriss", Form::Linie, vec![xy(70., 0.), xy(80., 0.), xy(80., 9.)]),
            neu("Hof am Hang", Form::Flaeche, vec![xy(600., 0.), xy(610., 0.), xy(610., 10.)]),
        ],
    )
    .unwrap();
    let u = bilden(&p.book.site);
    let e = ebene(&u, "Nachbargebäude");
    assert_eq!((e.gezeigt.len(), e.ohne_koerper, e.entfernt), (3, 1, 1));
    assert_eq!(offen(e), "1 Höhe angenommen, 1 nur im Lageplan, 1 zu weit entfernt");
}

#[test]
fn osm_baeume_kommen_auf_eine_eigene_ebene() {
    let mut g = Grundstueck::neu(Bezug::Utm32).unwrap();
    let k = kontext_lesen("Umgebung.osm", OSM.as_bytes(), None, Some(Bezug::Utm32), "").unwrap();
    assert!(k.quelle.meldungen.iter().any(|m| m.starts_with("Bäume mit Höhe über Boden: 1.")), "{:?}", k.quelle.meldungen);
    g.anwenden(Schritt::Kontext(k)).unwrap();
    g.anwenden(Schritt::Umgebung(Vorgang::AusKontext { kontext: 0, stand: "2026-11-03".into() })).unwrap();
    assert!(g.kontext.is_empty());
    let zahl: Vec<_> = g.ebenen.iter().map(|e| (e.art, e.objekte.len(), e.stand.as_str())).collect();
    let tag = "2026-11-03";
    assert_eq!(zahl, [(Ebenenart::Strasse, 1, tag), (Ebenenart::Nachbar, 1, tag), (Ebenenart::Baum, 2, tag), (Ebenenart::Gewaesser, 1, tag)]);
    let baeume = &g.ebenen[2].objekte;
    assert!(baeume.iter().all(|o| o.form == Form::Punkt && o.hoehen == Hoehen::default()));
    // Baum 2 steht auf einer Hausecke mit denselben Weltkoordinaten.
    assert!(g.ebenen[1].objekte[0].punkte.contains(&baeume[1].punkte[0]));
    // Ein einzelner Punkt ist nur bei Bäumen zulässig.
    let mut k = kontext_lesen("Umgebung.osm", OSM.as_bytes(), None, Some(Bezug::Utm32), "").unwrap();
    k.linien.last_mut().unwrap().art = "Straße".into();
    assert!(g.anwenden(Schritt::Kontext(k)).is_err());
}

#[test]
fn agent_und_hand_blenden_gleich_aus() {
    let fach = &fachauftrag::FLURSTUECKE;
    let gut = json!({"vorgang": "ebene_zeigen", "ebene": "Bäume", "an": false});
    let falsch = json!({"vorgang": "ebene_zeigen", "ebene": "Wald", "an": false});
    let mut p = plan();
    probe::operation(&mut p, fach, &gut, Some((falsch, "Wald")), stand);

    let (mut agent, mut hand) = (plan(), plan());
    (fach.ausfuehren)(&mut agent, &gut.to_string()).unwrap();
    hand.grundstueck_anwenden(None, vec![Schritt::Umgebung(Vorgang::Sichtbar { ebene: "Bäume".into(), an: false })]).unwrap();
    assert_eq!(stand(&agent), stand(&hand));
    let auszug = (fach.auszug)(&agent).unwrap();
    assert!(auszug["ebenen"].to_string().contains("\"sichtbar\":false"), "{auszug}");
}
