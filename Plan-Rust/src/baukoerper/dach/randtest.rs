//! BIM-13 · Rinne, Fallrohr und Attikaabdeckung. Die Sollwerte sind von Hand
//! gerechnet. Alle Maße sind frei gewählte Prüfwerte.
use super::bedientest::TestUi;
use super::rand::{abschnitte, krone, laeufe, rohre, schnitt, tabelle, zeilen, Ecke, Koerper, Offen};
use super::randfenster::Wahl;
use super::vorgang::Vorgabe;
use super::*;
use crate::app::Plan;
use crate::kern::{Doc, Item, Kind as ItemKind};
use crate::regenwasser::{Bauform, Rinne, Rinnenmass, Rohrmass, Traufe};
use eframe::egui::{Id, Key, Modifiers, PointerButton, Rect};

fn near(a: f64, b: f64, tol: f64) {
    assert!((a - b).abs() < tol, "{a} != {b}");
}
fn plan(doc: Doc) -> Plan {
    let mut p = Plan::new(&Default::default());
    p.replace(doc, "Haus");
    p
}
/// 10 × 6 m in den Wandachsen, 36 cm Wand, außen 10,36 × 6,36 m.
fn rechteck() -> Doc {
    let e = [Pt::new(0., 0.), Pt::new(10., 0.), Pt::new(10., 6.), Pt::new(0., 6.)];
    let mut d = Doc::default();
    for i in 0..4 {
        let (a, b) = (e[i], e[(i + 1) % 4]);
        d.items.push(Item { id: i as u32 + 1, kind: ItemKind::Wall, a, b, thick: 0.36, ..Item::default() });
    }
    d
}
fn dach(p: &mut Plan, form: Form) -> Dach {
    let v = Vorgabe { typ: typ_fuer(form, false).into(), ..Vorgabe { form, ..Default::default() } };
    p.dach_aus_gebaeude(Pt::new(4., 4.), &v).unwrap();
    daecher(&p.book)[0].clone()
}
fn halbrund() -> Rinnenmass {
    Rinnenmass {
        bauform: Some(Bauform::Halbrund),
        zuschnitt: Some(333.),
        breite: Some(150.),
        gefaelle: Some(5.),
        absenkung: Some(30.),
        ..Default::default()
    }
}
/// Eine Rinne an jeder Traufe, alle in einem Eintrag.
fn umlaufend(p: &mut Plan, masse: Rinnenmass) {
    let d = &daecher(&p.book)[0];
    let mut traufen: Vec<Traufe> = Vec::new();
    for a in abschnitte(&d.flaechen().unwrap()) {
        let t = Traufe { teil: a.teil, kante: a.kante };
        if !traufen.contains(&t) {
            traufen.push(t);
        }
    }
    let r = Rinne { id: "r".into(), name: "Rinne".into(), dach: d.id.clone(), traufen, ablaeufe: vec![], masse };
    p.book.regenwasser.rinnen = vec![r];
}
fn abdeckung(art: Abdeckungsart, dicke: f64, gefaelle: f64) -> Abdeckung {
    Abdeckung {
        dicke: Some(dicke),
        innen: Some(30.),
        aussen: Some(30.),
        tropfkante: Some(if art == Abdeckungsart::Blech { 40. } else { 15. }),
        gefaelle: Some(gefaelle),
        ..Abdeckung::neu(art)
    }
}
fn decken(p: &mut Plan, a: Abdeckung) -> String {
    let d = daecher(&p.book)[0].clone();
    let attika = d.attika.map(|x| Attika { abdeckung: Some(a), ..x });
    p.dach_setzen(Aenderung::Attika { dach: d.id, attika }).unwrap()
}
/// Inhalt aus der Oberfläche. Er stimmt nur, wenn sie geschlossen ist und
/// nach außen zeigt. Verschoben muss derselbe Wert herauskommen.
fn volumen(k: &Koerper) -> f64 {
    let ab = |o: [f64; 3]| -> f64 {
        let det = |t: &[(Pt, f64); 3]| {
            let [a, b, c] = t.map(|(p, z)| [p.x - o[0], p.y - o[1], z - o[2]]);
            a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0]) + a[2] * (b[0] * c[1] - b[1] * c[0])
        };
        k.dreiecke.iter().map(det).sum::<f64>() / 6.
    };
    let v = ab([0., 0., 0.]);
    near(v, ab([7., -5., 11.]), 1e-9);
    v
}

#[test]
fn rechteck_hat_zwei_rinnen_mit_je_11_36_m() {
    let mut p = plan(rechteck());
    let d = dach(&mut p, Form::Sattel);
    umlaufend(&mut p, halbrund());
    let l = laeufe(&p.book, &d);
    assert_eq!((l.len(), l[0].stuecke.len()), (1, 2));
    // 10,36 m Wand und zweimal 0,50 m Überstand.
    for s in &l[0].stuecke {
        near(s.ab.laenge(), 11.36, 1e-9);
    }
    near(l[0].laenge(), 22.72, 1e-9);
    assert_eq!(l[0].formstuecke(), (0, 0, 4));
    // Ohne Ablauf ist die Richtung offen und die Rinne liegt waagerecht.
    assert_eq!(l[0].offen, [Offen::Richtung]);
    assert!(l[0].stuecke.iter().all(|s| s.verlauf.iter().all(|v| v.2 == 0.)));
}

#[test]
fn l_haus_schliesst_aussen_und_innenecke_auf_gehrung() {
    let mut p = plan(crate::beispiel::haus());
    let d = dach(&mut p, Form::Kombiniert);
    let kasten = Rinnenmass { bauform: Some(Bauform::Kasten), breite: Some(200.), tiefe: Some(100.), ..Default::default() };
    umlaufend(&mut p, kasten);
    let l = laeufe(&p.book, &d);
    // Haupthaus 3 × 9,36 m und 2 m vor dem Rücksprung, Anbau 2 × 4 m.
    near(l[0].laenge(), 38.08, 1e-6);
    // Drei Außenecken am Haupthaus, die Innenecke am Rücksprung, zwei Enden
    // am Giebel des Anbaus. Im Norden läuft die Rinne gerade durch.
    assert_eq!(l[0].formstuecke(), (3, 1, 2));
    let gerade = l[0].stuecke.iter().flat_map(|s| s.ecken).filter(|e| *e == Ecke::Gerade).count();
    assert_eq!(gerade, 2);
    // Blechquerschnitt 2 · 4 · 100 + 192 · 4 = 1568 mm². Seine Schwerachse
    // liegt 100 mm vor der Traufe, dort ist die Rinne 38,08 + 4 · 0,1 m lang.
    // Dazu zwei Endböden 192 · 96 · 4 mm.
    let soll = 0.001568 * 38.48 + 2. * 0.192 * 0.096 * 0.004;
    near(volumen(&l[0].koerper().unwrap()), soll, 1e-9);
}

#[test]
fn rinne_faellt_zum_ablauf_und_das_rohr_reicht_bis_unten() {
    let mut p = plan(rechteck());
    let d = dach(&mut p, Form::Sattel);
    let a = abschnitte(&d.flaechen().unwrap())[0];
    p.dach_setzen(Aenderung::Rinne { dach: d.id.clone(), teil: a.teil, kante: a.kante, masse: halbrund() }).unwrap();
    let ablauf = Ablauf { id: "ablauf-1".into(), name: String::new(), ort: a.punkt(2.), durchmesser: None };
    let mut masse = Rohrmass { durchmesser: Some(100.), ort: None, unten: Some(0.) };
    p.dach_setzen(Aenderung::Fallrohr { dach: d.id.clone(), ablauf: ablauf.clone(), masse }).unwrap();
    let d = daecher(&p.book)[0].clone();
    let l = laeufe(&p.book, &d);
    assert!(l[0].offen.is_empty(), "{:?}", l[0].offen);
    // Der Hochpunkt liegt am fernen Ende, 9,36 m vom Ablauf: 46,8 mm Fall.
    // Das nahe Ende liegt 2 m entfernt und damit 36,8 mm tiefer als er.
    let v = &l[0].stuecke[0].verlauf;
    assert_eq!(v.len(), 3);
    for (x, soll) in v.iter().zip([(0., 0.0368), (2., 0.0468), (11.36, 0.)]) {
        near(x.0, soll.0, 1e-9);
        near(x.2, soll.1, 1e-9);
    }
    // Von der Unterkante der Rinne bis ±0,00.
    let traufe = d.traufe - 0.5 * 35f64.to_radians().tan();
    let hoch = traufe - 0.03 - 0.0468 - 0.075;
    let r = rohre(&p.book, &d, &l);
    near(r[0].laenge.unwrap(), hoch, 1e-9);
    near(r[0].ort.dist(a.punkt(2.) + a.normale() * 0.075), 0., 1e-9);
    // Zwölfeck mit 50 mm Radius: 6 · r² · sin 30° je Halbkreis, zusammen 3 r².
    near(volumen(&r[0].koerper().unwrap()), 3. * 0.05 * 0.05 * hoch, 1e-9);
    // 0,40 m versetzt: 45° länger um 0,4 · (√2 − 1).
    masse.ort = Some(r[0].auslauf + a.normale() * -0.4);
    p.dach_setzen(Aenderung::Fallrohr { dach: d.id.clone(), ablauf: ablauf.clone(), masse }).unwrap();
    let l = laeufe(&p.book, &d);
    let r = rohre(&p.book, &d, &l);
    near(r[0].laenge.unwrap(), hoch + 0.4 * (2f64.sqrt() - 1.), 1e-9);
    // Ohne Höhe des unteren Endes bleibt die Länge offen, das Stück zählt.
    masse.unten = None;
    p.dach_setzen(Aenderung::Fallrohr { dach: d.id.clone(), ablauf, masse }).unwrap();
    let z = zeilen(&p.doc, &p.book, &d, 0);
    let rohr = z.iter().find(|z| z.id == p.book.regenwasser.fallrohre[0].id).unwrap();
    assert_eq!((rohr.stueck, rohr.laenge), (1, None));
    assert!(rohr.offen.contains(&Offen::Unten));
}

#[test]
fn schnitt_trifft_rinne_und_abdeckung_in_ihren_massen() {
    let grenzen = |t: &[Vec<(f64, f64)>]| {
        t.iter().flatten().fold([f64::MAX, f64::MIN, f64::MAX, f64::MIN], |g, p| {
            [g[0].min(p.0), g[1].max(p.0), g[2].min(p.1), g[3].max(p.1)]
        })
    };
    let mut p = plan(rechteck());
    let d = dach(&mut p, Form::Sattel);
    umlaufend(&mut p, Rinnenmass { gefaelle: None, ..halbrund() });
    let l = laeufe(&p.book, &d);
    let k = l[0].koerper().unwrap();
    // Quer durch das Haus: Traufe bei y = −0,68, die Rinne davor.
    let oben = d.traufe - 0.5 * 35f64.to_radians().tan() - 0.03;
    let g = grenzen(&schnitt(&k, Pt::new(5., -2.), Pt::new(5., 3.)));
    for (ist, soll) in g.into_iter().zip([1.17, 1.32, oben - 0.075, oben]) {
        near(ist, soll, 1e-9);
    }
    assert!(schnitt(&k, Pt::new(5., 1.), Pt::new(5., 3.)).is_empty(), "Im Haus liegt keine Rinne");

    let mut p = plan(rechteck());
    let d = dach(&mut p, Form::Flach);
    p.dach_attika(&d.id, Some(0.25)).unwrap();
    decken(&mut p, abdeckung(Abdeckungsart::Platte, 40., 5.));
    let d = daecher(&p.book)[0].clone();
    let k = krone(&p.doc, &p.book, &d).unwrap().koerper.unwrap();
    let g = grenzen(&schnitt(&k, Pt::new(5., -2.), Pt::new(5., 3.)));
    // 36 cm Wand ab y = −0,18 mit 3 cm Überstand auf beiden Seiten. Die
    // Platte liegt innen auf und fällt mit 5 % nach innen: 0,42 m · 5 %.
    let (z, dick) = (d.attika_oben().unwrap(), 0.04 * 1.0025f64.sqrt());
    for (ist, soll) in g.into_iter().zip([1.79, 2.21, z - 0.0015, z + 0.0195 + dick]) {
        near(ist, soll, 1e-9);
    }
}

#[test]
fn abdeckung_schliesst_an_allen_ecken_und_misst_wie_von_hand() {
    // Rechteck: Achse 32 m. L-Haus: Umfang 41,44 m, Achse 41,44 − 8 · 0,18.
    for (doc, laenge, stueck) in [(rechteck(), 32., 4), (crate::beispiel::haus(), 40., 6)] {
        let mut p = plan(doc);
        let d = dach(&mut p, Form::Flach);
        p.dach_attika(&d.id, Some(0.25)).unwrap();
        // Ohne Angaben steht die Länge fest, die Fläche ist offen.
        let k = krone(&p.doc, &p.book, &daecher(&p.book)[0]).unwrap();
        near(k.laenge, laenge, 1e-9);
        assert!(k.flaeche.is_none() && k.koerper.is_none());
        assert_eq!(k.offen, [Offen::Abdeckung]);
        // 0,42 m breit: 13,44 m² am Rechteck und 16,80 m² am L-Haus.
        let grund = laenge * 0.42;
        let schraeg = 1.0025f64.sqrt();
        decken(&mut p, abdeckung(Abdeckungsart::Platte, 40., 5.));
        let k = krone(&p.doc, &p.book, &daecher(&p.book)[0]).unwrap();
        assert_eq!((k.stuecke, k.offen.len()), (stueck, 0));
        near(k.flaeche.unwrap(), grund * schraeg, 1e-9);
        // 40 mm senkrecht zur Oberfläche.
        near(volumen(&k.koerper.unwrap()), grund * 0.04 * schraeg, 1e-9);
        // Blech: beide Ränder zusammen sind doppelt so lang wie die Achse,
        // an jedem hängt eine Abkantung von 40 mm.
        decken(&mut p, abdeckung(Abdeckungsart::Blech, 1., 0.));
        let k = krone(&p.doc, &p.book, &daecher(&p.book)[0]).unwrap();
        near(k.flaeche.unwrap(), grund + 2. * laenge * 0.04, 1e-9);
        // Die Abkantungen sind 1 mm dick und liegen um 0,5 mm nach innen.
        // Außen kürzt das ihre Mitte um 4 mm, innen verlängert es sie um 4 mm.
        near(volumen(&k.koerper.unwrap()), (grund + 2. * laenge * 0.04) * 0.001, 1e-9);
        // Ein offener Überstand lässt die Fläche offen.
        decken(&mut p, Abdeckung { innen: None, ..abdeckung(Abdeckungsart::Platte, 40., 5.) });
        let k = krone(&p.doc, &p.book, &daecher(&p.book)[0]).unwrap();
        assert_eq!((k.flaeche, k.offen.as_slice()), (None, &[Offen::Innen][..]));
    }
}

#[test]
fn mengenliste_nennt_laengen_stueck_und_offenes() {
    let mut p = plan(rechteck());
    assert!(tabelle(&p.doc, &p.book, &p.book.meta).is_none());
    let d = dach(&mut p, Form::Sattel);
    assert!(tabelle(&p.doc, &p.book, &p.book.meta).is_none(), "Ohne Rinne keine Tabelle");
    let ab = abschnitte(&d.flaechen().unwrap());
    p.dach_setzen(Aenderung::Rinne { dach: d.id.clone(), teil: ab[0].teil, kante: ab[0].kante, masse: Default::default() }).unwrap();
    let t = tabelle(&p.doc, &p.book, &p.book.meta).unwrap();
    assert_eq!(t.rows.len(), 1);
    assert_eq!(t.rows[0][4..7], ["1", "11,36", "–"]);
    assert!(t.rows[0][7].starts_with("Bauform, Zuschnitt, Breite, Gefälle, Höhenlage"), "{}", t.rows[0][7]);
    // Dieselbe Tabelle steht in der Mengenliste.
    let alle = crate::mengen::tables(&p.doc, &p.book, &p.book.meta);
    assert!(alle.iter().any(|x| x.title == t.title && x.rows == t.rows));
    let mut meta = p.book.meta.clone();
    for lang in 0..4 {
        meta.lang = lang;
        let t = tabelle(&p.doc, &p.book, &meta).unwrap();
        assert_eq!(t.rows[0][5], if lang == 2 { "11.36" } else { "11,36" });
    }
}

#[test]
fn jede_aenderung_ist_ein_schritt_und_ungueltiges_bleibt_draussen() {
    let mut p = plan(rechteck());
    let d = dach(&mut p, Form::Sattel);
    let a = abschnitte(&d.flaechen().unwrap())[0];
    let rinne = |masse| Aenderung::Rinne { dach: d.id.clone(), teil: a.teil, kante: a.kante, masse };
    let vorher = p.book.clone();
    p.dach_setzen(rinne(halbrund())).unwrap();
    let mit_rinne = p.book.clone();
    // Ablauf, Zuordnung zur Rinne und Fallrohr sind ein Schritt.
    let ablauf = Ablauf { id: String::new(), name: String::new(), ort: a.punkt(1.), durchmesser: None };
    p.dach_setzen(Aenderung::Fallrohr { dach: d.id.clone(), ablauf, masse: Default::default() }).unwrap();
    let e = &p.book.regenwasser;
    assert_eq!(e.fallrohre[0].ablaeufe, e.rinnen[0].ablaeufe);
    assert_eq!(daecher(&p.book)[0].ablaeufe[0].id, e.fallrohre[0].ablaeufe[0]);
    let rohr = e.fallrohre[0].id.clone();
    p.dach_setzen(Aenderung::FallrohrEntfernen { dach: d.id.clone(), id: rohr }).unwrap();
    assert!(p.book.regenwasser.fallrohre.is_empty());
    p.history(false);
    p.history(false);
    assert_eq!(p.book, mit_rinne);
    let id = p.book.regenwasser.rinnen[0].id.clone();
    p.dach_setzen(Aenderung::RinneEntfernen { dach: d.id.clone(), id }).unwrap();
    assert!(p.book.regenwasser.rinnen.is_empty());
    p.history(false);
    p.history(false);
    assert_eq!(p.book, vorher);
    // Unzulässiges ändert nichts.
    let giebel = (0..4).find(|k| d.teile[0].kanten[*k] == Kante::Giebel).unwrap();
    for falsch in [
        rinne(Rinnenmass { breite: Some(-1.), ..halbrund() }),
        Aenderung::Rinne { dach: d.id.clone(), teil: 0, kante: giebel, masse: halbrund() },
        Aenderung::RinneEntfernen { dach: d.id.clone(), id: "fehlt".into() },
        Aenderung::FallrohrEntfernen { dach: d.id.clone(), id: "fehlt".into() },
    ] {
        assert!(p.dach_setzen(falsch).is_err());
        assert_eq!(p.book, vorher);
    }

    let mut p = plan(rechteck());
    let d = dach(&mut p, Form::Flach);
    p.dach_attika(&d.id, Some(0.25)).unwrap();
    let ohne = p.book.clone();
    let blech = abdeckung(Abdeckungsart::Blech, 1., 5.);
    assert!(decken(&mut p, blech).contains("Abdeckung Blech"));
    // Eine neue Höhe der Attika behält die Abdeckung.
    p.dach_attika(&d.id, Some(0.4)).unwrap();
    assert_eq!(daecher(&p.book)[0].attika.unwrap().abdeckung, Some(blech));
    p.history(false);
    p.history(false);
    assert_eq!(p.book, ohne);
    // Die Abkantung braucht Platz vor der Wand.
    let attika = daecher(&p.book)[0].attika;
    let knapp = attika.map(|x| Attika { abdeckung: Some(Abdeckung { aussen: Some(0.), ..blech }), ..x });
    assert!(p.dach_setzen(Aenderung::Attika { dach: d.id.clone(), attika: knapp }).is_err());
    let e = p.dach_setzen(Aenderung::Rinne { dach: d.id, teil: 0, kante: 0, masse: halbrund() }).unwrap_err();
    assert!(e.contains("Attika"), "{e}");
}

/// Dateien ohne die neuen Angaben laden und speichern Zeichen für Zeichen
/// gleich.
#[test]
fn altes_dateiformat_bleibt_unveraendert() {
    let rinne = r#"{"id":"r1","name":"Rinne Süd","dach":"d1","traufen":[{"teil":0,"kante":0}],"ablaeufe":["a1"]}"#;
    let rohr = r#"{"id":"f1","name":"Fallrohr 1","ablaeufe":["a1"]}"#;
    let attika = r#"{"hoehe":0.25,"breite":0.36}"#;
    let r: Rinne = serde_json::from_str(rinne).unwrap();
    assert!(r.masse.is_empty());
    assert_eq!(serde_json::to_string(&r).unwrap(), rinne);
    let f: crate::regenwasser::Fallrohr = serde_json::from_str(rohr).unwrap();
    assert!(f.masse.is_empty());
    assert_eq!(serde_json::to_string(&f).unwrap(), rohr);
    let a: Attika = serde_json::from_str(attika).unwrap();
    assert_eq!(a.abdeckung, None);
    assert_eq!(serde_json::to_string(&a).unwrap(), attika);
    // Mit Angaben kommt derselbe Stand zurück.
    let neu = Rinne { masse: halbrund(), ..r };
    assert_eq!(serde_json::from_str::<Rinne>(&serde_json::to_string(&neu).unwrap()).unwrap(), neu);
    let neu = Attika { abdeckung: Some(abdeckung(Abdeckungsart::Blech, 1., 5.)), ..a };
    assert_eq!(serde_json::from_str::<Attika>(&serde_json::to_string(&neu).unwrap()).unwrap(), neu);
}

fn rechteck_von(ui: &TestUi, name: &str) -> Rect {
    ui.ctx.data(|d| d.get_temp(Id::new(("Dachrand", name.to_owned().as_str())))).unwrap_or_else(|| panic!("{name} fehlt"))
}
fn druecken(ui: &mut TestUi, name: &str) {
    ui.frame(vec![], Modifiers::NONE);
    let r = rechteck_von(ui, name);
    ui.maus(r.center(), PointerButton::Primary);
    ui.frame(vec![], Modifiers::NONE);
}
fn eintragen(ui: &mut TestUi, name: &str, wert: &str) {
    druecken(ui, name);
    ui.tippen(wert);
}

#[test]
fn rechtsklick_masse_eintippen_uebernehmen_und_zuruecknehmen() {
    let mut ui = TestUi::haus();
    ui.plan.scale *= 0.7;
    ui.frame(vec![], Modifiers::NONE);
    ui.key(Key::U, false);
    ui.click(4., 4.);
    ui.key(Key::V, false);
    let d = ui.daecher()[0].clone();
    let vorher = ui.plan.book.clone();
    let a = abschnitte(&d.flaechen().unwrap())[0];
    // Rechtsklick auf den Überstand, 30 cm vor der Wand.
    let q = a.punkt(a.laenge() * 0.5) + a.normale() * -0.2;
    let pos = ui.hover(q.x, q.y);
    ui.maus(pos, PointerButton::Secondary);
    ui.frame(vec![], Modifiers::NONE);
    let r: Rect = ui.ctx.data(|d| d.get_temp(Id::new(("Kontext", "Rinne und Fallrohr …")))).expect("Menüpunkt fehlt");
    ui.maus(r.center(), PointerButton::Primary);
    ui.frame(vec![], Modifiers::NONE);
    assert!(ui.plan.dachrand.open);
    assert_eq!(ui.plan.dachrand.wahl, Wahl::Rinne(a.teil, a.kante));
    // Ein Punkt als Komma wird abgelehnt und lässt sich nicht übernehmen.
    druecken(&mut ui, "Halbrundrinne");
    eintragen(&mut ui, "Zuschnitt oder Nennmaß", "333");
    eintragen(&mut ui, "Breite oben", "1.50");
    druecken(&mut ui, "Übernehmen");
    assert_eq!(ui.plan.book, vorher);
    assert!(ui.plan.dachrand.pending());
    druecken(&mut ui, "Breite oben");
    ui.key(Key::A, true);
    ui.tippen("150,5");
    druecken(&mut ui, "Übernehmen");
    let m = ui.plan.book.regenwasser.rinnen[0].masse;
    assert_eq!((m.bauform, m.zuschnitt, m.breite), (Some(Bauform::Halbrund), Some(333.), Some(150.5)));
    assert_eq!((m.gefaelle, m.absenkung), (None, None), "Leere Felder bleiben offen");
    assert!(!ui.plan.dachrand.pending());
    // Fallrohr an einem Ende, danach sein Durchmesser.
    let r = a.richtung();
    druecken(&mut ui, if r.x.abs() >= r.y.abs() { "Fallrohr links" } else { "Fallrohr oben" });
    assert_eq!(ui.plan.book.regenwasser.fallrohre.len(), 1, "{:?}", ui.plan.notice);
    assert!(matches!(ui.plan.dachrand.wahl, Wahl::Rohr(_)));
    eintragen(&mut ui, "Durchmesser außen", "100");
    druecken(&mut ui, "Übernehmen");
    assert_eq!(ui.plan.book.regenwasser.fallrohre[0].masse.durchmesser, Some(100.));
    // Drei Übernahmen, drei Schritte zurück.
    druecken(&mut ui, "Rückgängig");
    assert_eq!(ui.plan.book.regenwasser.fallrohre[0].masse.durchmesser, None);
    druecken(&mut ui, "Schließen");
    assert!(!ui.plan.dachrand.open);
    ui.key(Key::Z, true);
    assert!(ui.plan.book.regenwasser.fallrohre.is_empty());
    ui.key(Key::Z, true);
    assert_eq!(ui.plan.book, vorher);
}

#[test]
fn attikaabdeckung_im_arbeitsbereich() {
    let mut ui = TestUi::haus();
    let v = Vorgabe { form: Form::Flach, typ: typ_fuer(Form::Flach, false).into(), ..Default::default() };
    ui.plan.dach_aus_gebaeude(Pt::new(4., 4.), &v).unwrap();
    let id = ui.daecher()[0].id.clone();
    ui.plan.dach_attika(&id, Some(0.25)).unwrap();
    ui.plan.dachrand_oeffnen(Some(&id), Wahl::Krone);
    // Das erste Bild misst nur die Größe, danach steht die Aufteilung.
    for _ in 0..3 {
        ui.frame(vec![], Modifiers::NONE);
    }
    druecken(&mut ui, "Platte");
    for (name, wert) in [("Dicke", "40"), ("Überstand außen", "30"), ("Überstand innen", "30"), ("Tropfkante", "15")] {
        eintragen(&mut ui, name, wert);
    }
    druecken(&mut ui, "Übernehmen");
    let a = ui.daecher()[0].attika.unwrap().abdeckung.unwrap();
    assert_eq!(a, Abdeckung { gefaelle: None, ..abdeckung(Abdeckungsart::Platte, 40., 0.) });
    // Gefälle offen, also keine Fläche.
    let k = krone(&ui.plan.doc, &ui.plan.book, &ui.daecher()[0]).unwrap();
    assert_eq!((k.flaeche, k.offen.as_slice()), (None, &[Offen::Gefaelle][..]));
    druecken(&mut ui, "Abdeckung entfernen");
    assert_eq!(ui.daecher()[0].attika.unwrap().abdeckung, None);
    druecken(&mut ui, "Rückgängig");
    assert_eq!(ui.daecher()[0].attika.unwrap().abdeckung, Some(a));
}

/// Der Auftrag des Agenten nutzt dieselben Maße. Nicht genannte bleiben.
#[test]
fn agent_setzt_und_behaelt_masse_der_rinne() {
    let mut p = plan(rechteck());
    let d = dach(&mut p, Form::Sattel);
    let a = abschnitte(&d.flaechen().unwrap())[0];
    p.dach_setzen(Aenderung::Rinne { dach: d.id.clone(), teil: a.teil, kante: a.kante, masse: halbrund() }).unwrap();
    let auftrag = &crate::regenwasser::FACHAUFTRAG;
    let id = p.book.regenwasser.rinnen[0].id.clone();
    let text = |masse: Option<serde_json::Value>| {
        let mut r = serde_json::json!({"id": id, "name": "Rinne Süd", "dach": d.id,
            "traufen": [{"teil": a.teil, "kante": a.kante}], "ablaeufe": []});
        if let Some(m) = masse {
            r["masse"] = m;
        }
        serde_json::json!({"vorgang": "rinne", "rinne": r}).to_string()
    };
    (auftrag.ausfuehren)(&mut p, &text(None)).unwrap();
    let r = &p.book.regenwasser.rinnen[0];
    assert_eq!((r.name.as_str(), r.masse), ("Rinne Süd", halbrund()));
    let neu = text(Some(serde_json::json!({"bauform": "kasten", "breite": 120, "tiefe": 90})));
    let v = (auftrag.vorschau)(&p, &neu).unwrap();
    assert_eq!(v.aenderungen.len(), 1);
    (auftrag.ausfuehren)(&mut p, &neu).unwrap();
    assert_eq!(p.book.regenwasser.rinnen[0].masse.querschnitt(), Some((Bauform::Kasten, 0.12, 0.09)));
    p.history(false);
    assert_eq!(p.book.regenwasser.rinnen[0].masse, halbrund());
}

/// Die Abdeckung der Attika setzt der Agent mit derselben Fachoperation.
#[test]
fn agent_deckt_die_attika_ab() {
    use crate::agent::fachauftraege::probe::{ablauf, operation, Fall};
    use serde_json::json;
    let auftrag = &super::fachauftrag::FACHAUFTRAG;
    let mut p = plan(rechteck());
    let d = dach(&mut p, Form::Flach);
    let stand = |p: &Plan| p.book.volumes.clone();
    let platte = |dach: &str| {
        json!({"vorgang": "attikaabdeckung", "dach": dach, "art": "platte", "dicke": 40, "innen": 30, "aussen": 30,
            "tropfkante": 15, "gefaelle": 5})
    };
    // Ohne Attika gibt es nichts abzudecken.
    let _ = p.dach_attika(&d.id, None);
    assert_eq!((auftrag.vorschau)(&p, &platte(&d.id).to_string()).unwrap_err(), "Das Dach hat keine Attika.");
    p.dach_attika(&d.id, Some(0.25)).unwrap();
    let mut luecke = platte(&d.id);
    luecke.as_object_mut().unwrap().remove("art");
    let v = ablauf(&mut p, &Fall { fach: auftrag, gut: platte(&d.id), unbekannt: platte("fehlt"), stand });
    let z = v.aenderungen.iter().find(|z| z.titel == "Attikaabdeckung").unwrap();
    assert_eq!(
        z.nachher.as_deref(),
        Some("Platte · Dicke 40 mm · Überstand innen 30 mm · Überstand außen 30 mm · Tropfkante 15 mm · Gefälle 5 %")
    );
    let a = |p: &Plan| daecher(&p.book)[0].attika.unwrap().abdeckung;
    let weg = json!({"vorgang": "attikaabdeckung_entfernen", "dach": d.id}).to_string();
    if a(&p).is_some() {
        (auftrag.ausfuehren)(&mut p, &weg).unwrap();
    }
    assert_eq!((auftrag.vorschau)(&p, &weg).unwrap_err(), "Diese Attika hat keine Abdeckung.");
    operation(&mut p, auftrag, &platte(&d.id), Some((luecke, "Blech oder Platte")), stand);
    if a(&p).is_some() {
        (auftrag.ausfuehren)(&mut p, &weg).unwrap();
    }
    // Hand und Agent kommen zum selben Stand.
    let vorher = p.book.clone();
    decken(&mut p, abdeckung(Abdeckungsart::Platte, 40., 5.));
    let hand = p.book.volumes.clone();
    p.history(false);
    assert_eq!(p.book, vorher);
    (auftrag.ausfuehren)(&mut p, &platte(&d.id).to_string()).unwrap();
    assert_eq!(p.book.volumes, hand);
    // Nur die Dicke ändert sich.
    (auftrag.ausfuehren)(&mut p, &json!({"vorgang": "attikaabdeckung", "dach": d.id, "dicke": 50}).to_string()).unwrap();
    assert_eq!(a(&p), Some(abdeckung(Abdeckungsart::Platte, 50., 5.)));
    (auftrag.ausfuehren)(&mut p, &weg).unwrap();
    assert_eq!(a(&p), None);
}
