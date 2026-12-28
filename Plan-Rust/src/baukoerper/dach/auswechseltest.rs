//! BIM-36 · Abnahme der Sparrenlage mit Auswechslungen und Tragangaben. Die
//! Sollwerte sind von Hand gerechnet und stehen im Prüfblatt
//! Plan-Rust/Test/BIM-36/Sparrenlage.md, die unabhängige Gegenrechnung in
//! Sparrenlage.py. Alle Maße sind frei gewählte Prüfwerte.
use super::auswechslung::{staebe, verlegen, Lage, Stab, Stabart};
use super::formauftrag::FACHAUFTRAG;
use super::wandtest::{near, plan};
use super::*;
use crate::app::Plan;
use crate::dacheinbau::{Art as Einbauart, Bezug, Einbau, Vorgang};
use crate::tragangaben::{bauteile, Auftrag};
use serde_json::json;
use std::collections::BTreeMap;

const T: f64 = 3.;

fn pt(x: f64, y: f64) -> Pt {
    Pt::new(x, y)
}
fn grad(tan: f64) -> f64 {
    tan.atan().to_degrees()
}
/// Dach über 10 × 8 m ohne Überstand, mit Sparrenlage.
fn projekt(form: Form, neigung: f64, masse: Formmasse, abstand: f64) -> Plan {
    let umriss = vec![pt(0., 0.), pt(10., 0.), pt(10., 8.), pt(0., 8.)];
    let mut p = plan(crate::beispiel::haus(), false);
    let d = Dach {
        id: "dach-lage".into(),
        name: "Dach 1".into(),
        level: p.book.identity.part("storey", 0),
        traufe: T,
        ueberstand: 0.,
        typ: typ_fuer(form, false).into(),
        form,
        teile: umriss::teile_mit(&umriss, form, neigung, &masse).unwrap(),
        umriss,
        gauben: Vec::new(),
        ablaeufe: Vec::new(),
        flaechen: Vec::new(),
        waende: false,
        attika: None,
        traufholz: Default::default(),
    };
    p.dach_setzen(Aenderung::Neu(d)).unwrap();
    p.dach_setzen(Aenderung::Sparren { dach: "dach-lage".into(), abstand: Some(abstand) }).unwrap();
    p
}
fn mansard() -> Plan {
    let masse = Formmasse { hoehe: Some(2.), oben: Some(grad(2. / 3.)), giebel: Some(true), ..Default::default() };
    projekt(Form::Mansard, grad(2.), masse, 0.7)
}
fn sattel() -> Plan {
    projekt(Form::Sattel, grad(0.75), Formmasse::default(), 1.)
}
/// Schleppgaube 1,60 × 1,00 m in der unteren Fläche, 1 : 4.
fn gaube(p: &mut Plan, mitte: f64) {
    let gaube = Gaube {
        id: "gaube-a".into(),
        art: Gaubenart::Schlepp,
        teil: 0,
        kante: 0,
        mitte,
        abstand: 0.2,
        breite: 1.6,
        hoehe: 1.,
        neigung: grad(0.25),
    };
    p.dach_setzen(Aenderung::Gaube { dach: "dach-lage".into(), gaube }).unwrap();
}
/// Dachfenster 780 × 1400 mm.
fn fenster(p: &mut Plan, name: &str, x: f64, y: f64) {
    let einbau = Einbau {
        id: format!("fenster-{name}"),
        name: format!("Dachfenster {name}"),
        art: Einbauart::Dachfenster,
        dach: "dach-lage".into(),
        flaeche: Bezug::default(),
        ort: pt(x, y),
        breite: 0.78,
        laenge: 1.4,
        rund: false,
        hoehe: 0.1,
        oeffnung: None,
        abstand: None,
        produkt: None,
        verglasung: None,
    };
    p.dacheinbau_setzen(&[Vorgang::Setzen { einbau }]).unwrap();
}
fn dach(b: &Book) -> &Dach {
    &daecher(b)[0]
}
fn lage(b: &Book) -> Lage {
    let d = dach(b);
    verlegen(b, d, &d.flaechen().unwrap()).unwrap()
}
/// Anzahl und Länge der Sparren, dann der Wechsel.
#[track_caller]
fn soll(p: &Plan, sparren: (usize, f64), wechsel: (usize, f64)) {
    let l = lage(&p.book);
    assert_eq!((l.sparren.len(), l.wechsel.len()), (sparren.0, wechsel.0));
    near(l.sparren.iter().map(|s| s.laenge).sum(), sparren.1, 1e-3);
    near(l.wechsel.iter().map(|w| w.laenge).sum(), wechsel.1, 1e-3);
    // Mengen, Bericht und Tragangaben zeigen dieselbe Lage.
    let t = sparren::tabelle(&p.book, &p.book.meta).unwrap();
    let zeile = |was: &str| t.rows.iter().find(|r| r[3] == was).map(|r| (r[5].clone(), r[6].clone()));
    let text = |(n, l): (usize, f64)| (n.to_string(), format!("{l:.2}").replace('.', ","));
    assert_eq!(zeile("Sparren"), Some(text(sparren)));
    assert_eq!(zeile("Wechsel"), (wechsel.0 > 0).then(|| text(wechsel)));
    let bericht = sparren::bericht(&p.book, dach(&p.book));
    assert!(bericht.contains(&format!("Sparren · {} Stück", sparren.0)), "{bericht}");
    let stab: Vec<Stab> = bauteile(&p.doc, &p.book).into_iter().filter_map(|t| t.stab).collect();
    assert_eq!(stab, staebe(&p.book, dach(&p.book)));
    let ist = |arten: &[Stabart]| {
        let v: Vec<f64> = stab.iter().filter(|s| arten.contains(&s.art)).map(|s| s.laenge).collect();
        (v.len(), v.iter().sum::<f64>())
    };
    for (ist, soll) in [(ist(&[Stabart::Sparren, Stabart::Schifter]), sparren), (ist(&[Stabart::Wechsel]), wechsel)] {
        assert_eq!(ist.0, soll.0);
        near(ist.1, soll.1, 1e-3);
    }
    // Wahre Länge und Neigung passen zu den beiden Enden.
    for s in &stab {
        let (x, y, z) = (s.bis[0] - s.von[0], s.bis[1] - s.von[1], s.bis[2] - s.von[2]);
        near(s.laenge, (x * x + y * y + z * z).sqrt(), 1e-6);
        near(s.neigung, (z / x.hypot(y)).atan().to_degrees(), 1e-6);
    }
}
/// Stäbe nach Kennung. Jede Kennung kommt einmal vor.
fn kennungen(b: &Book) -> BTreeMap<String, Stab> {
    let alle = staebe(b, dach(b));
    let zahl = alle.len();
    let m: BTreeMap<String, Stab> = alle.into_iter().map(|s| (s.key.clone(), s)).collect();
    assert_eq!(m.len(), zahl, "Doppelte Kennung");
    assert!(m.keys().all(|k| k.len() <= 160 && k.starts_with("dach/dach-lage/")));
    m
}
fn wieder_geoeffnet(b: &Book) -> Book {
    serde_json::from_str(&serde_json::to_string(b).unwrap()).unwrap()
}

#[test]
fn mansarddach_mit_schleppgaube() {
    let mut p = mansard();
    soll(&p, (64, 186.931_82), (0, 0.));
    let ohne = kennungen(&p.book);
    // Je Fläche ergeben die Einzugsbreiten zusammen die Trauflänge.
    let breite: f64 = ohne.values().map(|s| s.einzug).sum();
    near(breite, 4. * 10., 1e-9);
    let rand = ohne.values().filter(|s| (s.einzug - 1. / 3.).abs() < 1e-9).count();
    let innen = ohne.values().filter(|s| (s.einzug - 2. / 3.).abs() < 1e-9).count();
    assert_eq!((rand, innen), (8, 56));
    let stand = p.book.clone();

    gaube(&mut p, 5.);
    soll(&p, (66, 184.376_314), (2, 4.));
    let mit = kennungen(&p.book);
    // Jeder Fußpunkt bleibt, dazu kommen zwei Stücke über der Gaube und zwei
    // Wechsel. Nur die beiden gekreuzten Sparren sind kürzer.
    assert_eq!(mit.len(), 68);
    let anders: Vec<&Stab> = ohne.iter().filter(|(k, s)| mit[*k] != **s).map(|(k, _)| &mit[k]).collect();
    assert_eq!(anders.len(), 2);
    for s in anders {
        near(s.laenge, 0.2 * 5f64.sqrt(), 1e-9);
        near(s.neigung, 63.434_949, 1e-6);
    }
    let unten = &mit["dach/dach-lage/wechsel/gaube-a-o/unten"];
    let oben = &mit["dach/dach-lage/wechsel/gaube-a-o/oben"];
    for (w, y, einzug) in [(unten, 0.2, 0.1), (oben, 0.771_428_6, 0.114_285_7)] {
        for (ist, soll) in w.von.iter().chain(&w.bis).zip([4., y, T + 2. * y, 6., y, T + 2. * y]) {
            near(*ist, soll, 1e-6);
        }
        near(w.laenge, 2., 1e-9);
        near(w.einzug, einzug, 1e-6);
        assert_eq!((w.art, w.neigung), (Stabart::Wechsel, 0.));
    }
    assert!(unten.name.ends_with("Wechsel unter Schleppgaube"), "{}", unten.name);

    // Versetzen, zurücknehmen und erneut öffnen.
    gaube(&mut p, 4.);
    soll(&p, (67, 183.098_561), (2, 5.333_333));
    let versetzt = kennungen(&p.book);
    assert!(ohne.keys().all(|k| versetzt.contains_key(k)));
    assert_eq!(kennungen(&wieder_geoeffnet(&p.book)), versetzt);
    p.history(false);
    assert_eq!(kennungen(&p.book), mit);
    p.history(true);
    assert_eq!(kennungen(&p.book), versetzt);
    p.history(false);
    p.history(false);
    assert_eq!(p.book, stand);
    assert_eq!(kennungen(&p.book), ohne);
    gaube(&mut p, 5.);
    assert_eq!(kennungen(&p.book), mit);
}

#[test]
fn satteldach_mit_dachfenster() {
    let mut p = sattel();
    soll(&p, (22, 110.), (0, 0.));
    let ohne = kennungen(&p.book);
    fenster(&mut p, "a", 5., 2.);
    soll(&p, (23, 108.6), (2, 4.));
    let mit = kennungen(&p.book);
    for seite in ["unten", "oben"] {
        near(mit[&format!("dach/dach-lage/wechsel/fenster-a-o/{seite}")].einzug, 0.72, 1e-9);
    }
    // Zwischen zwei Sparren bleibt alles, wie es war.
    p.dacheinbau_setzen(&[Vorgang::Versetzen { id: "fenster-a".into(), ort: pt(5.5, 2.) }]).unwrap();
    soll(&p, (22, 110.), (0, 0.));
    assert_eq!(kennungen(&p.book), ohne);
    p.history(false);
    assert_eq!(kennungen(&p.book), mit);
    assert_eq!(kennungen(&wieder_geoeffnet(&p.book)), mit);
    // Ohne Fenster ist der Sparren wieder ganz.
    p.dacheinbau_setzen(&[Vorgang::Entfernen { id: "fenster-a".into() }]).unwrap();
    assert_eq!(kennungen(&p.book), ohne);
}

#[test]
fn zwei_dachfenster_nebeneinander() {
    // Ohne durchlaufenden Sparren dazwischen teilen sie sich die Wechsel.
    let mut p = sattel();
    fenster(&mut p, "a", 4., 2.);
    fenster(&mut p, "b", 5., 2.);
    soll(&p, (24, 107.2), (2, 6.));
    let alle = kennungen(&p.book);
    let w = &alle["dach/dach-lage/wechsel/fenster-a-o/unten"];
    assert!(w.name.ends_with("Wechsel unter Dachfenster a und Dachfenster b"), "{}", w.name);
    // Mit einem Sparren dazwischen hat jedes Fenster eigene.
    let mut p = sattel();
    fenster(&mut p, "a", 3., 2.);
    fenster(&mut p, "b", 5., 2.);
    soll(&p, (24, 107.2), (4, 8.));
}

/// Der obere Wechsel endet am Gratsparren, weil der Schifter daneben schon
/// tiefer aufhört.
#[test]
fn zeltdach_mit_dachfenster_am_grat() {
    let mut p = projekt(Form::Zelt, grad(0.75), Formmasse::default(), 1.);
    soll(&p, (32, 96.647_616), (0, 0.));
    let ohne = kennungen(&p.book);
    let art = |m: &BTreeMap<String, Stab>, a: Stabart| m.values().filter(|s| s.art == a).cloned().collect::<Vec<_>>();
    let grate = art(&ohne, Stabart::Gratsparren);
    assert_eq!((ohne.len(), grate.len()), (36, 4));
    for g in &grate {
        near(g.laenge, 50f64.sqrt(), 1e-6);
        near(g.neigung, (3. / 41f64.sqrt()).atan().to_degrees(), 1e-6);
        near(g.einzug, 10. / 41f64.sqrt(), 1e-6);
        near(g.von[2], T, 1e-9);
    }
    // Die vier Sparren zur Spitze enden an keinem Grat, sondern in der Spitze.
    assert_eq!((art(&ohne, Stabart::Sparren).len(), art(&ohne, Stabart::Schifter).len()), (4, 28));

    fenster(&mut p, "a", 3., 1.4);
    let mit = kennungen(&p.book);
    near(mit["dach/dach-lage/wechsel/fenster-a-o/unten"].laenge, 2., 1e-6);
    let oben = &mit["dach/dach-lage/wechsel/fenster-a-o/oben"];
    near(oben.laenge, 1.55, 1e-6);
    near(oben.von[0], 2.45, 1e-6);
    near(mit["dach/dach-lage/sparren/1_1_3000_0"].laenge, 1.05, 1e-6);
    let stueck = &mit["dach/dach-lage/sparren/1_1_3000_1960"];
    near(stueck.laenge, 0.55, 1e-6);
    assert_eq!(stueck.art, Stabart::Schifter);
    // Die Gratsparren bleiben dieselben.
    assert_eq!(art(&mit, Stabart::Gratsparren), grate);
}

/// Eine belegte Angabe gehört zu ihrem Sparren und wandert nicht mit.
#[test]
fn tragangabe_bleibt_am_sparren() {
    let mut p = sattel();
    fenster(&mut p, "a", 5., 2.);
    let key = "dach/dach-lage/sparren/1_1_2000_0".to_owned();
    let auftrag = Auftrag::Angeben {
        teile: vec![key.clone()],
        tragend: true,
        quelle: "Synthetischer Tragwerksplan".into(),
        stand: "Index A".into(),
    };
    auftrag.ausfuehren(&mut p).unwrap();
    assert!(p.book.tragangaben.zu(&key).unwrap().tragend);
    p.dacheinbau_setzen(&[Vorgang::Versetzen { id: "fenster-a".into(), ort: pt(7., 2.) }]).unwrap();
    assert!(p.book.tragangaben.zu(&key).is_some());
    p.tragangabe_zeigen(&key).unwrap();
    // Mit 0,90 m gibt es an dieser Stelle keinen Sparren mehr. Die Angabe geht
    // auf keinen anderen über.
    p.dach_setzen(Aenderung::Sparren { dach: "dach-lage".into(), abstand: Some(0.9) }).unwrap();
    let belegt = |p: &Plan| {
        bauteile(&p.doc, &p.book).iter().filter(|t| p.book.tragangaben.zu(&t.key).is_some()).count()
    };
    assert_eq!(belegt(&p), 0);
    p.history(false);
    assert_eq!(belegt(&p), 1);
    // Ohne Sparrenlage nennt die Liste nur noch das Dach.
    p.dach_setzen(Aenderung::Sparren { dach: "dach-lage".into(), abstand: None }).unwrap();
    assert!(bauteile(&p.doc, &p.book).iter().all(|t| t.stab.is_none()));
    assert!(bauteile(&p.doc, &p.book).iter().any(|t| t.key == "dach/dach-lage"));
}

/// Der KI-Agent liest dieselbe Lage in der Vorschau.
#[test]
fn fachauftrag_nennt_die_wechsel() {
    let mut p = mansard();
    gaube(&mut p, 5.);
    let auftrag = json!({"vorgang": "sparrenlage", "dach": "dach-lage", "abstand": 0.8}).to_string();
    let v = (FACHAUFTRAG.vorschau)(&p, &auftrag).unwrap();
    let z = v.aenderungen.iter().find(|z| z.titel == "Sparrenlage").unwrap();
    let vorher = z.vorher.as_deref().unwrap();
    assert!(vorher.contains("66 Stück · 184,38 m · 2 Wechsel · 4,00 m"), "{vorher}");
}
