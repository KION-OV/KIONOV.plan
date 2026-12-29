//! BIM-37 · Abnahme des Schornsteins durch zwei Decken und das Satteldach. Die
//! Sollwerte stehen in Plan-Rust/Test/BIM-37/Handrechnung-Schornstein.md und
//! wurden vor dem ersten Vergleich festgelegt. Alle Werte sind frei gewählt.
use super::*;
use crate::agent::fachauftraege::probe::{ablauf, operation, Fall};
use crate::app::Plan;
use crate::baukoerper::dach::Aenderung;
use crate::dacheinbau::{abzug as dachabzug, umrisse, Farbe, Vorgang as Einbauvorgang};
use crate::detail::{decode, encode};
use crate::einstieg::Action;
use crate::erschliessung::tests::bedienung::{Tisch, GROSS, STRG};
use crate::fensterprobe::{kellerbild, schornsteinbild as probe};
use crate::ifc_schema::Schema;
use crate::teilgeschoss::platte::abzug;
use eframe::egui::{vec2, Context, Key, Modifiers};
use serde_json::{json, Value};

mod raumflaeche; // BIM-47

#[track_caller]
fn nah(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-6, "{a} != {b}");
}
/// Keller am Hang ohne Dach und ohne Schornstein.
fn ohne_dach() -> Box<Plan> {
    let mut p = Box::new(Plan::new(&Context::default()));
    let (doc, book) = kellerbild::am_hang();
    p.load_project(doc, book, "BIM-37");
    p
}
fn leer() -> Box<Plan> {
    let mut p = ohne_dach();
    probe::dach(&mut p);
    p
}
fn voll() -> Box<Plan> {
    let mut p = leer();
    probe::tu(&mut p, &probe::zug());
    probe::tu(&mut p, &probe::ofen());
    p
}
fn werte(p: &Plan) -> Stand {
    auswerten(&p.doc, &p.book).unwrap()
}
fn texte(s: &Stand) -> Vec<String> {
    s.befunde.iter().map(|b| b.satz()).collect()
}
fn mit(mut v: Value, pfad: &str, wert: Value) -> Value {
    *v.pointer_mut(pfad).unwrap() = wert;
    v
}
fn ohne(mut v: Value, feld: &str) -> Value {
    v["angabe"].as_object_mut().unwrap().remove(feld);
    v
}
fn am(mut v: Value, bauteil: &str) -> Value {
    v["bauteil"] = json!(bauteil);
    v
}
/// Fläche der Öffnungen in der Decke über dem Keller und in der Dachplatte.
fn platten(p: &Plan) -> [f64; 3] {
    let h = p.book.house.as_ref().unwrap();
    let umriss = |i: usize| h.levels.get(i).map_or(&h.roof, |l| &l.plate).outline.clone();
    [0, 1, 2].map(|i| abzug(&p.book, i, &umriss(i)))
}
fn dachloch(p: &Plan) -> f64 {
    dachabzug(&p.book, probe::DACH)
}
/// Zug und Ofen für die Prüfung der 3D-Ansicht an einem anderen Haus.
pub(crate) fn ausstatten(p: &mut Plan) {
    let ort = json!({"x": 6.5, "y": 3.0});
    probe::tu(p, &mit(probe::zug(), "/angabe/ort", ort));
    probe::tu(p, &mit(probe::ofen(), "/angabe/ort", json!({"x": 6.5, "y": 4.1})));
}
fn volumen(k: &crate::dacheinbau::Stueck) -> f64 {
    let sechstel = |f: crate::baukoerper::Face| {
        let [a, b, c] = f.points.map(|(p, z)| [p.x, p.y, z]);
        a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0]) + a[2] * (b[0] * c[1] - b[1] * c[0])
    };
    (k.dreiecke(0.).into_iter().map(sechstel).sum::<f64>() / 6.).abs()
}

#[test]
fn abnahme_zug_durch_zwei_decken_und_dach() {
    let mut p = leer();
    for v in kellerbild::auftraege() {
        kellerbild::tu(&mut p, &v);
    }
    probe::tu(&mut p, &probe::zug());
    probe::tu(&mut p, &probe::ofen());
    let s = werte(&p);
    let z = &s.zuege[0];
    nah(z.unten, -2.6);
    nah(z.oben, 6.475);
    nah(z.laenge(), 9.075);
    nah(z.ueber_first().unwrap(), 0.475);
    nah(z.angabe.querschnitt(), 0.04);
    let (b, t) = z.angabe.aussen();
    nah(b, 0.44);
    nah(t, 0.44);
    for (ist, soll) in z.schalen().into_iter().zip([0.15972, 0.40656, 0.82764]) {
        nah(ist, soll);
    }
    nah(z.volumen(), 1.39392);
    // Die gezeichneten Schalen ergeben dasselbe Volumen, auch je Geschoss.
    let schale = |f: Farbe| matches!(f, Farbe::Metall | Farbe::Rohr | Farbe::Mauerwerk);
    nah(s.ganz("ZU-01").iter().filter(|k| schale(k.farbe)).map(volumen).sum(), 1.39392);
    let je = s.koerper().into_iter().filter(|k| k.kennung == "ZU-01" && schale(k.stueck.farbe));
    nah(je.map(|k| volumen(&k.stueck)).sum(), 1.39392);

    assert_eq!(z.decken.iter().map(|d| (d.ebene, d.holz)).collect::<Vec<_>>(), [(1, false), (2, false)]);
    z.decken.iter().for_each(|d| nah(d.flaeche, 0.2304));
    for (ist, soll) in platten(&p).into_iter().zip([0., 0.2304, 0.2304]) {
        nah(ist, soll);
    }
    let [d] = &z.daecher[..] else { panic!("{:?}", z.daecher) };
    nah(d.flaeche, 0.3645);
    nah(dachloch(&p), 0.3645);
    let u = umrisse(&p.book, probe::DACH);
    assert!(u.len() == 1 && u[0].gueltig);
    nah(u[0].oben, 6.475);

    nah(s.oefen[0].rohr.as_ref().unwrap().laenge(), 1.28);
    assert!(s.befunde.is_empty(), "{:?}", texte(&s));
    // Abdichtung und Lichtschächte bleiben, wie im Keller gerechnet.
    let k = crate::keller::auswerten(&p.doc, &p.book).unwrap();
    nah(k.abdichtungsflaeche().unwrap(), 150.8);
}

#[test]
fn keller_tiefer_zuruecknehmen_und_oeffnen() {
    let mut p = voll();
    let vorher = encode(&p.doc, &p.book);
    kellerbild::lichte_hoehe(&mut p, 0, 2.6);
    let s = werte(&p);
    nah(s.zuege[0].unten, -2.9);
    nah(s.zuege[0].oben, 6.475);
    nah(s.zuege[0].laenge(), 9.375);
    nah(s.zuege[0].volumen(), 1.44);
    nah(platten(&p)[1], 0.2304);
    nah(dachloch(&p), 0.3645);
    let (d, b) = decode(encode(&p.doc, &p.book).as_bytes()).unwrap();
    assert_eq!(b.schornsteine, p.book.schornsteine);
    nah(auswerten(&d, &b).unwrap().zuege[0].laenge(), 9.375);
    p.history(false);
    assert!(encode(&p.doc, &p.book) == vorher);
    nah(werte(&p).zuege[0].laenge(), 9.075);
    let (d, b) = decode(vorher.as_bytes()).unwrap();
    assert!(encode(&d, &b) == vorher);
}

/// Das Dach ändert sich, der Zug folgt ohne eigenen Auftrag.
#[test]
fn zug_folgt_dem_dach() {
    let mut p = voll();
    p.dach_setzen(Aenderung::Traufe { dach: probe::DACH.into(), hoehe: 3.5 }).unwrap();
    let s = werte(&p);
    nah(s.zuege[0].oben, 6.975);
    nah(s.zuege[0].laenge(), 9.575);
    nah(dachloch(&p), 0.3645);
    p.history(false);
    nah(werte(&p).zuege[0].laenge(), 9.075);
}

#[test]
fn altes_projekt_bleibt_unveraendert() {
    let p = leer();
    let alt = encode(&p.doc, &p.book);
    assert!(!alt.contains("schornsteine"), "Ohne Angaben steht das Feld nicht in der Datei");
    let (d, b) = decode(alt.as_bytes()).unwrap();
    assert!(b.schornsteine.is_empty() && encode(&d, &b) == alt);
    assert!(tabelle(&p.doc, &p.book, &p.book.meta).is_none());
    assert!(schnitt(&p.doc, &p.book, Pt::new(6., -2.), Pt::new(6., 10.)).is_empty());
    assert_eq!(platten(&p), [0.; 3]);
    assert_eq!(dachloch(&p), 0.);
}

/// Freistehender Kamin aus BIM-24 mit 1,60 m über der Dachfläche.
fn kamin() -> Einbau {
    Einbau {
        id: "kamin-1".into(),
        name: "Kamin".into(),
        art: Einbauart::Kamin,
        dach: probe::DACH.into(),
        flaeche: Default::default(),
        ort: Pt::new(6., 2.5),
        breite: 0.5,
        laenge: 0.5,
        rund: false,
        hoehe: 1.6,
        oeffnung: None,
        abstand: None,
        produkt: None,
        verglasung: None,
    }
}
fn mit_kamin() -> Box<Plan> {
    let mut p = leer();
    p.dacheinbau_setzen(&[Einbauvorgang::Setzen { einbau: kamin() }]).unwrap();
    p
}

/// Auf der Dachplatte zählen die Einbauten aus BIM-24 und der Zug je einmal:
/// 2,310960 + 0,48² = 2,541360 m².
#[test]
fn einbauten_und_zug_oeffnen_dieselbe_dachplatte() {
    use crate::dacheinbau::{platte, tests::platte as flach};
    let mut p = flach::flach_auf_platte();
    p.dacheinbau_setzen(&flach::drei()).unwrap();
    probe::tu(&mut p, &mit(probe::zug(), "/angabe/ort", json!({"x": 2.0, "y": 1.5})));
    assert_eq!(platte::loecher(&p.book).len(), 3);
    assert_eq!(platte::ringe(&p.book).len(), 4);
    assert!((platte::abzug(&p.book) - 2.541_360).abs() < 1e-6);
    // Beton für die Baukosten: (88 − 2,541360) · 0,2.
    assert!((flach::beton(&p) - 17.091_728).abs() < 1e-6);
    let stand = crate::dacheinbau::auswerten(&p.book);
    assert!(stand.len() == 4 && stand.iter().all(|s| s.gueltig() && s.gefuehrt == s.platte.is_none()));
}

/// Der Zug übernimmt den Kamin am Dach und gibt ihn unverändert zurück.
#[test]
fn zug_fuehrt_vorhandenen_kamin() {
    let mut p = mit_kamin();
    let alt = p.book.dacheinbauten.clone();
    nah(dachloch(&p), 0.3125);
    // Ein altes Projekt mit Kamin öffnet und speichert unverändert.
    let datei = encode(&p.doc, &p.book);
    let (d, b) = decode(datei.as_bytes()).unwrap();
    assert!(encode(&d, &b) == datei);

    let text = probe::tu(&mut p, &probe::zug());
    assert!(text.contains("führt jetzt „Kamin“ am Dach"), "{text}");
    assert!(p.book.dacheinbauten.liste.is_empty());
    assert_eq!(p.book.schornsteine.zuege[&1].kamin.as_ref(), alt.liste.first());
    nah(dachloch(&p), 0.3645);
    let stand = crate::dacheinbau::auswerten(&p.book);
    assert!(stand.len() == 1 && stand[0].gefuehrt && stand[0].einbau.id == "kamin-1");
    // Am Dach lässt er sich nicht mehr einzeln ändern.
    for v in [
        Einbauvorgang::Entfernen { id: "kamin-1".into() },
        Einbauvorgang::Versetzen { id: "kamin-1".into(), ort: Pt::new(3., 2.5) },
        Einbauvorgang::Setzen { einbau: kamin() },
    ] {
        let e = v.anwenden(&p.book).unwrap_err();
        assert!(e.contains("folgt ZU-01"), "{e}");
    }
    // Eine Änderung am Zug behält ihn.
    probe::tu(&mut p, &am(mit(probe::zug(), "/angabe/ueber_dach", json!(1.8)), "ZU-01"));
    assert!(p.book.schornsteine.zuege[&1].kamin.is_some());
    let (_, b) = decode(encode(&p.doc, &p.book).as_bytes()).unwrap();
    assert_eq!(b.schornsteine, p.book.schornsteine);
    probe::tu(&mut p, &json!({"vorgang": "entfernen", "bauteil": "ZU-01"}));
    assert_eq!(p.book.dacheinbauten, alt);
    nah(dachloch(&p), 0.3125);
}

#[test]
fn fehlende_angaben_bleiben_offen() {
    let mut p = leer();
    probe::tu(&mut p, &ohne(ohne(probe::zug(), "abstand"), "reinigung"));
    let s = werte(&p);
    assert_eq!(
        texte(&s),
        ["ZU-01 · Abstand zu Holz fehlt", "ZU-01 · Reinigungsöffnung fehlt", "ZU-01 · Keine Feuerstätte angeschlossen"]
    );
    // Ohne Abstand hat die Dachöffnung nur das Außenmaß.
    nah(dachloch(&p), 0.44 * 0.44 / 0.8);

    let mut p = ohne_dach();
    probe::tu(&mut p, &probe::zug());
    probe::tu(&mut p, &probe::ofen());
    let s = werte(&p);
    // Dachplatte bis 2,70 m, dazu 1,60 m.
    nah(s.zuege[0].oben, 4.3);
    assert_eq!(texte(&s), ["ZU-01 · Dachmodell über dem Zug fehlt, die Oberkante bleibt offen"]);
}

#[test]
fn maengel_werden_gemeldet() {
    let faelle: [(Value, &str); 4] = [
        // 0,10 m neben dem First reicht der Zug in beide Dachflächen.
        (
            am(mit(probe::zug(), "/angabe/ort", json!({"x": 7.5, "y": 3.9})), "ZU-01"),
            "ZU-01 · Keine Öffnung in Satteldach, der Zug reicht über First",
        ),
        (
            am(mit(probe::zug(), "/angabe/ort", json!({"x": 6.0, "y": 0.2})), "ZU-01"),
            "ZU-01 · Steht in Wand ",
        ),
        (am(mit(probe::ofen(), "/angabe/ort/y", json!(2.6)), "FS-02"), "FS-02 · Steht in ZU-01"),
        (
            am(mit(probe::ofen(), "/angabe/anschluss/durchmesser", json!(0.25)), "FS-02"),
            "FS-02 · Rauchrohr ist weiter als der Zug mit 0,20 m",
        ),
    ];
    for (v, soll) in faelle {
        let mut p = voll();
        probe::tu(&mut p, &v);
        let t = texte(&werte(&p));
        assert!(t.iter().any(|t| t.starts_with(soll)), "{soll}: {t:?}");
        p.history(false);
        assert!(werte(&p).befunde.is_empty());
    }
    // Am First bleibt das Dach geschlossen.
    let mut p = voll();
    probe::tu(&mut p, &am(mit(probe::zug(), "/angabe/ort", json!({"x": 7.5, "y": 3.9})), "ZU-01"));
    assert_eq!(dachloch(&p), 0.);
}

#[test]
fn unpassende_angaben_aendern_nichts() {
    let p = voll();
    for (v, text) in [
        (mit(probe::zug(), "/angabe/schalen", json!([])), "Schalen"),
        (mit(probe::zug(), "/angabe/von", json!(7)), "Geschoss gibt es nicht"),
        (mit(probe::zug(), "/angabe/abstand/beleg/quelle", json!(" ")), "Quelle"),
        (mit(probe::ofen(), "/angabe/anschluss/zug", json!(9)), "ZU-09 gibt es nicht"),
        (json!({"vorgang": "entfernen", "bauteil": "ZU-77"}), "ZU-77 gibt es nicht"),
    ] {
        let e = probe::vorgang(&v).anwenden(&p.doc, &p.book).unwrap_err();
        assert!(e.contains(text), "{text}: {e}");
    }
    let mut b = p.book.clone();
    b.schornsteine.zaehler = 1;
    assert!(decode(encode(&p.doc, &b).as_bytes()).is_err());
}

/// Eine mehrschichtige Decke erhält die Öffnung als benannten Ausschnitt.
#[test]
fn mehrschichtige_decke_wird_ausgespart() {
    use crate::platte::decke::{deckentypen, Decke};
    let mut p = leer();
    let kontur = p.book.house.as_ref().unwrap().levels[1].plate.outline.clone();
    let typ = deckentypen()[0].clone();
    let d = Decke { id: 1, ebene: 1, typ, kontur, unterkante: -0.3, gefaelle: vec![], oeffnungen: vec![], raender: vec![] };
    let mut b = p.book.clone();
    b.decken.liste.insert(1, d.clone());
    p.try_commit_all(p.doc.clone(), b, false).unwrap();
    probe::tu(&mut p, &probe::zug());
    let o = &p.book.decken.liste[&1].oeffnungen;
    assert!(o.len() == 1 && o[0].name == "Schornstein ZU-01" && o[0].schichten.is_none());
    nah(crate::platte::flaeche(&o[0].kontur), 0.2304);
    probe::tu(&mut p, &json!({"vorgang": "entfernen", "bauteil": "ZU-01"}));
    assert_eq!(p.book.decken.liste[&1], d);
}

#[test]
fn neue_geschossordnung() {
    let s = voll().book.schornsteine.clone();
    let mut n = s.clone();
    n.umordnen(&[Some(1), Some(2)]).unwrap();
    assert!(n.zuege[&1].von == 1 && n.zuege[&1].reinigung[0].ebene == 1 && n.feuerstaetten[&2].ebene == 2);
    let e = s.clone().umordnen(&[None, Some(0)]).unwrap_err();
    assert!(e.contains("ZU-01") && e.contains("gelöschten Geschoss"), "{e}");
}

#[test]
fn mengen_und_schnitt_zeigen_dieselben_masse() {
    let mut p = voll();
    let t = tabelle(&p.doc, &p.book, &p.book.meta).unwrap();
    for (k, soll, einheit) in [
        ("ZU-01", "9,075", "m"),
        ("ZU-01-S1", "0,160", "m³"),
        ("ZU-01-S2", "0,407", "m³"),
        ("ZU-01-S3", "0,828", "m³"),
        ("ZU-01-R1", "1", "Stk"),
        ("ZU-01-D1", "0,2304", "m²"),
        ("ZU-01-D2", "0,2304", "m²"),
        ("ZU-01-DA1", "0,3645", "m²"),
        ("FS-02", "1", "Stk"),
        ("FS-02-R", "1,28", "m"),
    ] {
        let z = t.rows.iter().find(|z| z[0] == k).unwrap_or_else(|| panic!("{k}: {:?}", t.rows));
        assert_eq!((z[3].as_str(), z[4].as_str()), (soll, einheit), "{k}");
    }
    for lang in 0..4 {
        p.book.meta.lang = lang;
        let t = tabelle(&p.doc, &p.book, &p.book.meta).unwrap();
        assert!(t.rows.iter().all(|z| z.len() == t.columns.len()));
    }
    // Schnitt durch die Mitte des Zugs, Weg ab y = −2.
    let teile = schnitt(&p.doc, &p.book, Pt::new(6., -2.), Pt::new(6., 10.));
    let mantel = teile.iter().filter(|t| t.1 == Farbe::Mauerwerk.zahl()).flat_map(|t| &t.0);
    let g = mantel.fold([f64::MAX, f64::MIN, f64::MAX, f64::MIN], |g, q| {
        [g[0].min(q[0]), g[1].max(q[0]), g[2].min(q[1]), g[3].max(q[1])]
    });
    for (ist, soll) in g.into_iter().zip([4.28, 4.72, -2.6, 6.475]) {
        nah(ist, soll);
    }
}

#[test]
fn ifc_in_beiden_fassungen() {
    let (p, ohne) = (voll(), leer());
    for schema in Schema::ALLE {
        let zaehlen = |p: &Plan| {
            let (t, _) = crate::ifc_check::checked_schema(&p.doc, &p.book, &p.book.meta, schema).unwrap();
            let n = ["CHIMNEY", "BUILDINGELEMENTPROXY", "OPENINGELEMENT"].map(|k| t.matches(&format!("=IFC{k}(")).count());
            (t, n)
        };
        let ((t, mit), (_, vorher)) = (zaehlen(&p), zaehlen(&ohne));
        let dazu: Vec<usize> = mit.iter().zip(vorher).map(|(a, b)| a - b).collect();
        // Rohplatte, Bodenaufbau, Dachplatte und Dachfläche haben je eine Öffnung.
        assert_eq!(dazu, [1, 1, 4], "{schema:?}");
        for wert in ["IFCLENGTHMEASURE(9.075)", "IFCLENGTHMEASURE(1.28)", "IFCAREAMEASURE(0.2304)", "IFCAREAMEASURE(0.3645)"] {
            assert!(t.contains(wert), "{wert} in {schema:?}");
        }
    }
    // Ein übernommener Kamin steht nur einmal in der Datei.
    let mut p = mit_kamin();
    probe::tu(&mut p, &probe::zug());
    let (t, _) = crate::ifc_check::checked_schema(&p.doc, &p.book, &p.book.meta, Schema::ALLE[0]).unwrap();
    assert_eq!(t.matches("=IFCCHIMNEY(").count(), 1);
}

fn merkmal(p: &Plan) -> (Schornsteine, crate::dacheinbau::Dacheinbauten) {
    (p.book.schornsteine.clone(), p.book.dacheinbauten.clone())
}

#[test]
fn agent_von_der_antwort_bis_zur_ruecknahme() {
    let mut p = mit_kamin();
    let unbekannt = am(probe::zug(), "ZU-09");
    let v = ablauf(&mut p, &Fall { fach: &FACHAUFTRAG, gut: probe::zug(), unbekannt, stand: merkmal });
    assert!(v.betroffen.iter().any(|t| t.contains("Schornstein")), "{v:?}");
}

#[test]
fn jede_operation_mit_fehlender_angabe() {
    let mut p = voll();
    let zug = |angabe: Value| json!({"vorgang": "zug", "bauteil": "ZU-01", "angabe": angabe});
    let faelle = [
        (zug(json!({"ueber_dach": 1.8})), ohne(probe::zug(), "fuge"), "Spalt zu Betondecken"),
        (zug(json!({"fuge": 0.03})), zug(json!({"abstand": {"meter": 0.1}})), "Quelle des Abstands zu Holz"),
        (
            json!({"vorgang": "feuerstaette", "bauteil": "FS-02", "angabe": {"hoehe": 1.2}}),
            ohne(probe::ofen(), "ort"),
            "Lage",
        ),
        (json!({"vorgang": "entfernen", "bauteil": "FS-02"}), json!({"vorgang": "entfernen"}), "`bauteil`"),
    ];
    for (gut, luecke, fehlt) in faelle {
        operation(&mut p, &FACHAUFTRAG, &gut, Some((luecke, fehlt)), merkmal);
    }
}

/// Handbedienung und KI-Agent führen zum selben Ergebnis.
#[test]
fn gleiche_fachoperation_wie_von_hand() {
    let (mut hand, mut agent) = (voll(), voll());
    probe::tu(&mut hand, &am(mit(probe::zug(), "/angabe/ueber_dach", json!(1.8)), "ZU-01"));
    let teil = json!({"vorgang": "zug", "bauteil": "ZU-01", "angabe": {"ueber_dach": 1.8}});
    (FACHAUFTRAG.ausfuehren)(&mut agent, &teil.to_string()).unwrap();
    assert!(merkmal(&hand) == merkmal(&agent));
}

/// Quellen verlassen den Rechner nicht.
#[test]
fn auszug_ohne_quellen() {
    let t = (FACHAUFTRAG.auszug)(&voll()).unwrap().to_string();
    assert!(!t.contains("Synthetische"), "{t}");
    for text in ["ZU-01", "FS-02", "\"laenge\":9.075", "Satteldach"] {
        assert!(t.contains(text), "{text}: {t}");
    }
}

fn offen(groesse: eframe::egui::Vec2, p: Box<Plan>) -> Tisch {
    let mut t = Tisch::decken(groesse, p);
    t.p.run_entry_action(Action::Schornstein);
    assert!(t.p.schornstein.open);
    t.ruhe();
    t
}

/// Aus dem Kamin am Dach entsteht mit zwei Klicks der ganze Zug.
#[test]
fn zug_zum_kamin_mit_der_maus() {
    let mut t = offen(GROSS, mit_kamin());
    t.klick("Zug zum Kamin am Dach …");
    t.finden("Zuglänge 9,075 m · von -2,600 bis 6,475 m");
    assert!(t.p.book.schornsteine.is_empty(), "Die Vorschau ändert das Projekt nicht");
    t.klick("Übernehmen");
    nah(werte(&t.p).zuege[0].laenge(), 9.075);
    assert!(t.p.book.dacheinbauten.is_empty());
    // Strg+Z nimmt genau diesen Schritt zurück.
    t.taste(Key::Z, STRG);
    assert!(t.p.book.schornsteine.is_empty() && t.p.book.dacheinbauten.liste.len() == 1);
    assert!(t.p.schornstein.open);
    t.taste(Key::Escape, Modifiers::NONE);
    assert!(!t.p.schornstein.open);
}

/// Nach einer Änderung am Modell läuft die Prüfung ohne Klick mit.
#[test]
fn aenderung_am_modell_meldet_neue_maengel() {
    let mut t = Tisch::decken(GROSS, voll());
    assert!(werte(&t.p).befunde.is_empty());
    let mut book = t.p.book.clone();
    // Der Anschluss des Ofens liegt danach unter dem Fuß des Zugs.
    let z = book.schornsteine.zuege.get_mut(&1).unwrap();
    (z.von, z.fuss) = (1, 2.);
    z.reinigung.clear();
    t.p.try_commit_all(t.p.doc.clone(), book, false).unwrap();
    t.ruhe();
    let (text, warnung) = t.p.notice.as_ref().map(|n| (n.0.clone(), n.1)).expect("Meldung");
    assert!(warnung && text.starts_with("FS-02 · Anschluss liegt außerhalb von ZU-01"), "{text}");
}

#[test]
fn bedienung_ist_in_jeder_fenstergroesse_erreichbar() {
    for groesse in [GROSS, vec2(1280., 720.), vec2(1024., 768.), vec2(720., 640.)] {
        let mut t = offen(groesse, voll());
        for text in ["Schornstein", "Schließen", "Keine offenen Punkte"] {
            assert!(t.ort(text).is_some(), "{text} bei {groesse:?}");
        }
        for text in ["Neuer Schornstein …", "Neue Feuerstätte …", "ZU-01 · Schornstein", "FS-02 · Ofen"] {
            t.finden(text);
        }
        t.klick("Neue Feuerstätte …");
        for text in ["Mitte x in m", "Rohrachse am Zug über dem Fußboden in m"] {
            t.finden(text);
        }
        assert!(t.ort("Übernehmen").is_some(), "{groesse:?}");
        t.klick("Abbrechen");
        t.klick("Schließen");
        assert!(!t.p.schornstein.open);
    }
}
