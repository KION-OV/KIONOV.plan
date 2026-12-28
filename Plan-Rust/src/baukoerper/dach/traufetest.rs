//! BIM-13 · Fußpfette und Traufbrett. Die Sollwerte sind von Hand gerechnet
//! und stehen im Bericht `Test/BIM-13/Dach.md`. Alle Maße sind frei gewählte
//! Prüfwerte: Pfette 140 × 100 mm, Kerve 30 mm, 60 mm hinter der Wandflucht,
//! 400 mm Überstand am Giebel, Brett 24 × 180 mm.
use super::bedientest::TestUi;
use super::rand::traufe::{hoelzer, tabelle, Holz, Holzart};
use super::rand::{schnitt, Koerper, Offen};
use super::randfenster::Wahl;
use super::vorgang::Vorgabe;
use super::wand::{koepfe, Wandkopf};
use super::wandtest::{geschlossen, near, plan, rechteck};
use super::*;
use crate::app::Plan;
use eframe::egui::{Id, Modifiers, PointerButton, Rect};

fn pfette() -> Fusspfette {
    Fusspfette { breite: Some(140.), hoehe: Some(100.), kerve: Some(30.), abstand: Some(60.), auskragung: Some(400.) }
}
fn brett() -> Traufbrett {
    Traufbrett { dicke: Some(24.), hoehe: Some(180.) }
}
fn dach(p: &mut Plan, form: Form) -> Dach {
    let v = Vorgabe { typ: typ_fuer(form, false).into(), ..Vorgabe { form, ..Default::default() } };
    p.dach_aus_gebaeude(Pt::new(4., 4.), &v).unwrap();
    daecher(&p.book)[0].clone()
}
fn beide(p: &mut Plan, d: &Dach) {
    p.dach_setzen(Aenderung::Fusspfette { dach: d.id.clone(), pfette: Some(pfette()) }).unwrap();
    p.dach_setzen(Aenderung::Traufbrett { dach: d.id.clone(), brett: Some(brett()) }).unwrap();
}
fn holz(p: &Plan) -> [Holz; 2] {
    let v = hoelzer(&p.book, &daecher(&p.book)[0]);
    assert_eq!(v.iter().map(|h| h.art).collect::<Vec<_>>(), [Holzart::Pfette, Holzart::Brett]);
    v.try_into().unwrap()
}
/// Inhalt aus der Oberfläche, unabhängig von Länge mal Querschnitt.
fn volumen(k: &[Koerper]) -> f64 {
    let det = |t: &[(Pt, f64); 3]| {
        let [a, b, c] = t.map(|(p, z)| [p.x - 7., p.y + 5., z - 11.]);
        a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0]) + a[2] * (b[0] * c[1] - b[1] * c[0])
    };
    k.iter().flat_map(|k| &k.dreiecke).map(det).sum::<f64>() / 6.
}

#[test]
fn satteldach_misst_laenge_lage_und_inhalt() {
    let mut p = plan(rechteck(), false);
    let d = dach(&mut p, Form::Sattel);
    beide(&mut p, &d);
    let [pf, br] = holz(&p);
    // 10,36 m Wandflucht und zweimal 0,40 m. Das Brett läuft an der 11,36 m
    // langen Dachkante.
    assert_eq!((pf.anzahl, br.anzahl), (2, 2));
    near(pf.laenge.unwrap(), 22.32, 1e-9);
    near(br.laenge.unwrap(), 22.72, 1e-9);
    near(pf.volumen().unwrap(), 0.31248, 1e-9);
    near(br.volumen().unwrap(), 0.098_150_4, 1e-9);
    near(volumen(&pf.koerper()), 0.31248, 1e-9);
    near(volumen(&br.koerper()), 0.098_150_4, 1e-9);
    // Über dem Sparren liegen 170 mm, der Sparren ist 200 mm hoch.
    // Pfette: 0,06 · tan 35° − (0,370 − 0,030) / cos 35° = −0,373051 m.
    // Brett: −0,50 · tan 35° − 0,170 / cos 35° = −0,557635 m.
    for (h, oben, hoch) in [(&pf, -0.373_051, 0.1), (&br, -0.557_635, 0.18)] {
        for s in &h.stuecke {
            near(s.oben, d.traufe + oben, 1e-6);
            near(s.oben - s.unten, hoch, 1e-12);
        }
    }
    // Waagerechtes Auflager in der Kerve: 30 / sin 35° = 52,30 mm.
    near(pf.auflager.unwrap(), 0.052_303, 1e-6);
    assert!(pf.offen.is_empty() && br.offen.is_empty());
}

#[test]
fn l_haus_laeuft_an_ecken_auf_gehrung_und_in_der_flucht_durch() {
    let mut p = plan(crate::beispiel::haus(), false);
    let d = dach(&mut p, Form::Kombiniert);
    beide(&mut p, &d);
    let [pf, br] = holz(&p);
    // Sechs Traufkanten, die beiden im Norden liegen in einer Flucht.
    assert_eq!((pf.anzahl, br.anzahl), (5, 5));
    // Wandflucht 41,44 m Umfang ohne den 6,36 m breiten Giebel. Die Achse
    // liegt 0,13 m dahinter: Drei Außenecken kürzen um je 0,26 m, die
    // Innenecke verlängert um 0,26 m. Dazu zweimal 0,40 m am Giebel.
    near(pf.laenge.unwrap(), 35.08 - 0.52 + 0.8, 1e-6);
    near(volumen(&pf.koerper()), 35.36 * 0.014, 1e-8);
    // Das Brett misst an der Dachkante, seine Achse liegt 12 mm dahinter.
    near(br.laenge.unwrap(), 38.08, 1e-6);
    near(volumen(&br.koerper()), (38.08 - 0.048) * 0.024 * 0.18, 1e-8);
    near(br.volumen().unwrap(), 0.164_298_24, 1e-8);
}

#[test]
fn wand_endet_unter_der_fusspfette() {
    let mut p = plan(rechteck(), false);
    let d = dach(&mut p, Form::Sattel);
    // Die Pfette beginnt 5 cm über der Wandkrone.
    let krone = p.doc.items[0].height;
    p.dach_setzen(Aenderung::Traufe { dach: d.id.clone(), hoehe: krone + 0.05 + 0.473_051 }).unwrap();
    let vorher: f64 = koepfe(&p.doc, &p.book).iter().map(Wandkopf::volumen).sum();
    p.dach_setzen(Aenderung::Fusspfette { dach: d.id.clone(), pfette: Some(pfette()) }).unwrap();
    let k = koepfe(&p.doc, &p.book);
    assert_eq!(k.len(), 4);
    assert!(k.iter().all(geschlossen));
    // Zwischen Pfettenunterkante und Dachunterseite entfallen im Mittel
    // 0,07 · tan 35° − 0,075 / cos 35° + 0,100 = 57,456 mm, 140 mm breit und
    // zweimal 10,36 m lang.
    near(vorher - k.iter().map(Wandkopf::volumen).sum::<f64>(), 0.166_670, 1e-5);
    // Unter der Pfette ist die Wand 5 cm hoch, daneben bleibt sie am Dach.
    let unter: Vec<f64> = k.iter().flat_map(|k| &k.huelle).filter(|h| h.oben.gx == 0. && h.oben.gy == 0.).map(|h| h.oben.c - h.unten).collect();
    assert!(!unter.is_empty() && unter.iter().all(|h| (h - 0.05).abs() < 1e-6), "{unter:?}");
    // Das Traufbrett berührt keine Wand.
    let mit = p.book.clone();
    p.dach_setzen(Aenderung::Traufbrett { dach: d.id, brett: Some(brett()) }).unwrap();
    let danach: f64 = koepfe(&p.doc, &p.book).iter().map(Wandkopf::volumen).sum();
    near(danach, koepfe(&p.doc, &mit).iter().map(Wandkopf::volumen).sum::<f64>(), 1e-12);
}

#[test]
fn schnitt_und_3d_zeigen_beide_querschnitte() {
    let mut p = plan(rechteck(), false);
    let d = dach(&mut p, Form::Sattel);
    beide(&mut p, &d);
    // Quer durch das Haus ab y = −2: Wandflucht bei 1,82 m, Dachkante bei
    // 1,32 m. Der Schnitt endet in der Hausmitte.
    for (h, soll) in holz(&p).iter().zip([[1.88, 2.02, -0.473_051, -0.373_051], [1.32, 1.344, -0.737_635, -0.557_635]]) {
        let teile: Vec<_> = h.koerper().iter().flat_map(|k| schnitt(k, Pt::new(5., -2.), Pt::new(5., 3.))).collect();
        assert_eq!(teile.len(), 1);
        let g = teile[0].iter().fold([f64::MAX, f64::MIN, f64::MAX, f64::MIN], |g, q| {
            [g[0].min(q.0), g[1].max(q.0), g[2].min(q.1), g[3].max(q.1)]
        });
        for (i, ist) in g.into_iter().enumerate() {
            near(ist, soll[i] + if i < 2 { 0. } else { d.traufe }, 1e-6);
        }
    }
    // 3D erhält dieselben Körper, zwei je Bauteil.
    assert_eq!(super::rand::koerper(&p.doc, &p.book).len(), 4);
}

#[test]
fn offene_angaben_bleiben_offen() {
    let mut p = plan(rechteck(), false);
    let d = dach(&mut p, Form::Walm);
    // Am Walm gibt es kein freies Ende: vier Stücke, die Achse 0,13 m hinter
    // der Wandflucht. 2 · (10,36 + 6,36) − 8 · 0,13 = 32,40 m.
    let ohne = Fusspfette { auskragung: None, ..pfette() };
    p.dach_setzen(Aenderung::Fusspfette { dach: d.id.clone(), pfette: Some(ohne) }).unwrap();
    let h = &hoelzer(&p.book, &daecher(&p.book)[0])[0];
    assert_eq!((h.anzahl, h.offen.len()), (4, 0));
    near(h.laenge.unwrap(), 32.4, 1e-9);

    let mut p = plan(rechteck(), false);
    let d = dach(&mut p, Form::Sattel);
    // Ohne Überstand am Giebel endet der Körper in der Wandflucht. Länge und
    // Inhalt bleiben offen.
    p.dach_setzen(Aenderung::Fusspfette { dach: d.id.clone(), pfette: Some(ohne) }).unwrap();
    let h = &hoelzer(&p.book, &daecher(&p.book)[0])[0];
    assert_eq!((h.laenge, h.volumen(), h.offen.as_slice()), (None, None, &[Offen::Auskragung][..]));
    near(h.stuecke[0].laenge, 10.36, 1e-9);
    // Ohne Kerve gibt es keine Höhenlage und keinen Körper.
    let nur = Fusspfette { kerve: None, ..pfette() };
    p.dach_setzen(Aenderung::Fusspfette { dach: d.id.clone(), pfette: Some(nur) }).unwrap();
    let h = &hoelzer(&p.book, &daecher(&p.book)[0])[0];
    assert!(h.stuecke.is_empty());
    near(h.laenge.unwrap(), 22.32, 1e-9);
    assert_eq!(h.offen, [Offen::Kerve]);
    p.dach_setzen(Aenderung::Traufbrett { dach: d.id.clone(), brett: Some(Traufbrett { dicke: Some(24.), hoehe: None }) }).unwrap();
    let h = &hoelzer(&p.book, &daecher(&p.book)[0])[1];
    assert_eq!((h.offen.as_slice(), h.volumen()), (&[Offen::Hoehe][..], None));
    // Ein späterer Dachtyp ohne Sparren zeigt beides nicht mehr und sagt es.
    p.dach_setzen(Aenderung::Typ { dach: d.id, typ: "gruendach-holz".into() }).unwrap();
    for h in hoelzer(&p.book, &daecher(&p.book)[0]) {
        assert_eq!((h.offen.as_slice(), h.stuecke.len()), (&[Offen::Sparren][..], 0));
    }
}

#[test]
fn mengenliste_und_ifc_nennen_beide_hoelzer() {
    let mut p = plan(rechteck(), true);
    let d = dach(&mut p, Form::Sattel);
    assert!(tabelle(&p.book, &p.book.meta).is_none(), "Ohne Angaben keine Tabelle");
    let ifc = |p: &Plan| crate::ifc::write(&p.doc, &p.book, &p.book.meta).unwrap();
    assert!(!ifc(&p).contains("=IFCMEMBER("));
    beide(&mut p, &d);
    let t = tabelle(&p.book, &p.book.meta).unwrap();
    assert_eq!(t.rows.len(), 2);
    assert_eq!(t.rows[0][2], "Fußpfette");
    assert!(t.rows[0][3].starts_with("140 × 100 mm · UK über FFB ") && t.rows[0][3].ends_with("Auflager Sparren 52,3 mm"), "{}", t.rows[0][3]);
    assert_eq!(t.rows[0][4..], ["2", "22,32", "0,312", "–"]);
    assert_eq!(t.rows[1][4..], ["2", "22,72", "0,098", "–"]);
    let alle = crate::mengen::tables(&p.doc, &p.book, &p.book.meta);
    assert!(alle.iter().any(|x| x.title == t.title && x.rows == t.rows));
    let text = ifc(&p);
    let hoelzer: Vec<&str> = text.lines().filter(|l| l.contains("=IFCMEMBER(")).collect();
    assert_eq!(hoelzer.len(), 4);
    assert_eq!(hoelzer.iter().filter(|l| l.contains(".PURLIN.")).count(), 2);
    assert_eq!(hoelzer.iter().filter(|l| l.contains(".USERDEFINED.")).count(), 2);
}

#[test]
fn jede_aenderung_ist_ein_schritt_und_ungueltiges_bleibt_draussen() {
    let mut p = plan(rechteck(), false);
    let d = dach(&mut p, Form::Sattel);
    let id = || d.id.clone();
    let vorher = p.book.clone();
    beide(&mut p, &d);
    p.dach_setzen(Aenderung::Fusspfette { dach: id(), pfette: None }).unwrap();
    assert_eq!(daecher(&p.book)[0].traufholz, Traufholz { pfette: None, brett: Some(brett()) });
    for _ in 0..3 {
        p.history(false);
    }
    assert_eq!(p.book, vorher);
    let mass = |f: fn(&mut Fusspfette)| {
        let mut x = pfette();
        f(&mut x);
        Aenderung::Fusspfette { dach: id(), pfette: Some(x) }
    };
    for (falsch, grund) in [
        (mass(|x| x.breite = Some(5.)), "Breite"),
        (mass(|x| x.kerve = Some(-1.)), "Kerventiefe"),
        // Der Dachüberstand ist 500 mm breit.
        (mass(|x| x.abstand = Some(-501.)), "Dachkante"),
        (mass(|x| x.auskragung = Some(501.)), "über das Dach hinaus"),
        (Aenderung::Fusspfette { dach: id(), pfette: Some(Default::default()) }, "Ein Maß"),
        (Aenderung::Fusspfette { dach: id(), pfette: None }, "keine Fußpfette"),
        (Aenderung::Traufbrett { dach: id(), brett: Some(Traufbrett { dicke: Some(200.), hoehe: None }) }, "Dicke"),
        (Aenderung::Traufbrett { dach: id(), brett: None }, "kein Traufbrett"),
    ] {
        let e = p.dach_setzen(falsch).unwrap_err();
        assert!(e.contains(grund), "{grund}: {e}");
        assert_eq!(p.book, vorher);
    }
    let mut p = plan(rechteck(), false);
    let d = dach(&mut p, Form::Flach);
    let e = p.dach_setzen(Aenderung::Traufbrett { dach: d.id.clone(), brett: Some(brett()) }).unwrap_err();
    assert!(e.contains("keine Sparren"), "{e}");
    p.dach_attika(&d.id, Some(0.25)).unwrap();
    let e = p.dach_setzen(Aenderung::Fusspfette { dach: d.id, pfette: Some(pfette()) }).unwrap_err();
    assert!(e.contains("Attika"), "{e}");
}

/// Dächer ohne die neuen Angaben speichern wie bisher. Mit Angaben kommt
/// derselbe Stand zurück.
#[test]
fn altes_dateiformat_bleibt_unveraendert() {
    let mut p = plan(rechteck(), false);
    let d = dach(&mut p, Form::Sattel);
    let alt = serde_json::to_string(&d).unwrap();
    assert!(!alt.contains("traufholz"));
    assert_eq!(serde_json::from_str::<Dach>(&alt).unwrap(), d);
    beide(&mut p, &d);
    let neu = &daecher(&p.book)[0];
    assert_eq!(&serde_json::from_str::<Dach>(&serde_json::to_string(neu).unwrap()).unwrap(), neu);
}

fn druecken(ui: &mut TestUi, name: &str) {
    ui.frame(vec![], Modifiers::NONE);
    let r: Rect = ui.ctx.data(|d| d.get_temp(Id::new(("Dachrand", name)))).unwrap_or_else(|| panic!("{name} fehlt"));
    ui.maus(r.center(), PointerButton::Primary);
    ui.frame(vec![], Modifiers::NONE);
}

#[test]
fn eingabe_im_arbeitsbereich() {
    let mut ui = TestUi::haus();
    dach(&mut ui.plan, Form::Sattel);
    let vorher = ui.plan.book.clone();
    ui.plan.dachrand_oeffnen(None, Wahl::Pfette);
    // Das erste Bild misst nur die Größe, danach steht die Aufteilung.
    for _ in 0..3 {
        ui.frame(vec![], Modifiers::NONE);
    }
    for (name, wert) in [("Breite", "140"), ("Höhe", "100"), ("Kerventiefe", "30"), ("Abstand von der Außenwandflucht", "60")] {
        druecken(&mut ui, name);
        ui.tippen(wert);
    }
    druecken(&mut ui, "Übernehmen");
    // Das leere Feld bleibt offen.
    let soll = Fusspfette { auskragung: None, ..pfette() };
    assert_eq!(ui.daecher()[0].traufholz.pfette, Some(soll), "{:?}", ui.plan.notice);
    druecken(&mut ui, "Traufbrett");
    assert_eq!(ui.plan.dachrand.wahl, Wahl::Brett);
    for (name, wert) in [("Dicke", "24"), ("Höhe", "180")] {
        druecken(&mut ui, name);
        ui.tippen(wert);
    }
    druecken(&mut ui, "Übernehmen");
    assert_eq!(ui.daecher()[0].traufholz.brett, Some(brett()));
    druecken(&mut ui, "Traufbrett entfernen");
    assert_eq!(ui.daecher()[0].traufholz.brett, None);
    druecken(&mut ui, "Rückgängig");
    assert_eq!(ui.daecher()[0].traufholz.brett, Some(brett()));
    ui.plan.history(false);
    ui.plan.history(false);
    assert_eq!(ui.plan.book, vorher);
}

/// Der Agent nutzt dieselbe Fachoperation. Nicht genannte Maße bleiben.
#[test]
fn agent_setzt_fusspfette_und_traufbrett() {
    use crate::agent::fachauftraege::probe::{ablauf, operation, Fall};
    use serde_json::json;
    let auftrag = &super::fachauftrag::FACHAUFTRAG;
    let mut p = plan(rechteck(), false);
    let d = dach(&mut p, Form::Sattel);
    let stand = |p: &Plan| p.book.volumes.clone();
    let gut = |dach: &str| {
        json!({"vorgang": "fusspfette", "dach": dach, "breite": 140, "hoehe": 100, "kerve": 30, "abstand": 60, "auskragung": 400})
    };
    let v = ablauf(&mut p, &Fall { fach: auftrag, gut: gut(&d.id), unbekannt: gut("fehlt"), stand });
    assert!(v.unsicher.iter().any(|t| t.contains("alle Traufen")));
    // Danach ist alles wie zuvor.
    assert!(daecher(&p.book)[0].traufholz.leer());
    let luecke = json!({"vorgang": "fusspfette", "dach": d.id});
    let v = operation(&mut p, auftrag, &gut(&d.id), Some((luecke, "Breite und Höhe der Fußpfette")), stand);
    let z = v.aenderungen.iter().find(|z| z.titel == "Fußpfette").unwrap();
    assert_eq!(
        z.nachher.as_deref(),
        Some("Breite 140 mm · Höhe 100 mm · Kerventiefe 30 mm · Abstand von der Außenwandflucht 60 mm · Überstand am Giebel 400 mm")
    );
    // Hand und Agent kommen zum selben Stand.
    beide(&mut p, &d);
    let hand = p.book.volumes.clone();
    p.history(false);
    p.history(false);
    (auftrag.ausfuehren)(&mut p, &gut(&d.id).to_string()).unwrap();
    (auftrag.ausfuehren)(&mut p, &json!({"vorgang": "traufbrett", "dach": d.id, "dicke": 24, "hoehe": 180}).to_string()).unwrap();
    assert_eq!(p.book.volumes, hand);
    // Nur die Höhe ändert sich.
    (auftrag.ausfuehren)(&mut p, &json!({"vorgang": "traufbrett", "dach": d.id, "hoehe": 200}).to_string()).unwrap();
    assert_eq!(daecher(&p.book)[0].traufholz.brett, Some(Traufbrett { hoehe: Some(200.), ..brett() }));
    (auftrag.ausfuehren)(&mut p, &json!({"vorgang": "traufbrett_entfernen", "dach": d.id}).to_string()).unwrap();
    assert_eq!(daecher(&p.book)[0].traufholz.brett, None);
}
