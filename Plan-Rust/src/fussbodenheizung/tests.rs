//! HEI-03 · Abnahme an Bad mit Dusche und Wohnraum mit Kücheninsel. Die
//! Sollwerte stehen in Plan-Rust/Test/HEI-03/Handrechnung.md und wurden vor dem
//! Programm festgelegt. Alle Angaben sind frei gewählt.
use super::leistung::{leistungen, Raumleistung};
use super::stand::{Kreis, Raumstand};
use super::*;
use crate::agent::fachauftraege::probe::{ablauf, operation, Fall};
use crate::app::Plan;
use crate::detail::{decode, encode};
use crate::einstieg::Action;
use crate::erschliessung::tests::bedienung::{Tisch, GROSS, STRG};
use crate::fensterprobe::fussbodenbild as probe;
use crate::werkbereich::{Befund, Fach, Maske, Stufe};
use eframe::egui::{vec2, Context, Key, Modifiers};
use serde_json::{json, Value};

#[track_caller]
fn nah(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-6, "{a} != {b}");
}
#[track_caller]
fn etwa(a: Option<f64>, b: f64, genau: f64) {
    let a = a.unwrap_or_else(|| panic!("offen statt {b}"));
    assert!((a - b).abs() < genau, "{a} != {b}");
}
/// Grundriss mit Einbauten, Bodenaufbau und Heizlast.
fn leer() -> Box<Plan> {
    let mut p = Box::new(Plan::new(&Context::default()));
    probe::grundlage(&mut p, "HEI-03");
    p
}
fn voll() -> Box<Plan> {
    let mut p = leer();
    probe::alles(&mut p);
    p
}
fn werte(p: &Plan) -> Verlegung {
    verlegung(&p.doc, &p.book)
}
fn raum(p: &Plan, id: u32) -> Raumstand {
    werte(p).raeume.into_iter().find(|r| r.id == id).unwrap()
}
fn wohnraum(p: &Plan) -> Raumstand {
    raum(p, 3)
}
fn bad(p: &Plan) -> Raumstand {
    raum(p, 4)
}
fn leistung(p: &Plan, id: u32) -> Raumleistung {
    leistungen(&p.doc, &p.book, &werte(p)).into_iter().find(|l| l.id == id).unwrap()
}
fn befunde(p: &Plan) -> Vec<Befund> {
    Bereich::bericht(&p.doc, &p.book).befunde
}
fn texte(p: &Plan) -> Vec<String> {
    befunde(p).iter().map(|b| b.satz()).collect()
}
#[track_caller]
fn meldet(p: &Plan, stufe: Stufe, text: &str) {
    let b = befunde(p);
    assert!(b.iter().any(|b| b.stufe == stufe && b.satz().contains(text)), "{text}: {:?}", texte(p));
}
fn mit(mut v: Value, pfad: &str, wert: Value) -> Value {
    *v.pointer_mut(pfad).unwrap() = wert;
    v
}
fn dazu(mut v: Value, feld: &str, wert: Value) -> Value {
    v["angabe"][feld] = wert;
    v
}
fn ohne(mut v: Value, feld: &str) -> Value {
    v["angabe"].as_object_mut().unwrap().remove(feld).unwrap();
    v
}
fn am(mut v: Value, bauteil: &str) -> Value {
    v["bauteil"] = json!(bauteil);
    v
}
/// Längen im Feld, der Größe nach.
fn feldlaengen(r: &Raumstand) -> Vec<f64> {
    let mut l: Vec<f64> = r.kreise.iter().map(|k| k.feldlaenge).collect();
    l.sort_by(f64::total_cmp);
    l
}
#[track_caller]
fn alle_nah(ist: &[f64], soll: &[f64], genau: f64) {
    assert_eq!(ist.len(), soll.len(), "{ist:?}");
    for (a, b) in ist.iter().zip(soll) {
        assert!((a - b).abs() < genau, "{ist:?} statt {soll:?}");
    }
}
/// Das gezeichnete Rohr ist geschlossen, hat die genannte Länge und schneidet
/// sich nicht.
fn rohr_pruefen(k: &Kreis) {
    let l: f64 = k.rohr.windows(2).map(|w| w[0].dist(w[1])).sum();
    nah(l, k.feldlaenge);
    nah(l * k.abstand, k.flaeche);
    assert!(k.rohr[0].dist(k.rohr[k.rohr.len() - 1]) < 1e-9);
    let s: Vec<_> = k.rohr.windows(2).collect();
    for (i, a) in s.iter().enumerate() {
        assert!((a[0].x - a[1].x).abs() < 1e-6 || (a[0].y - a[1].y).abs() < 1e-6, "rechtwinklig");
        for b in s.iter().skip(i + 2) {
            let (lo, hi) = (|w: &[Pt], f: fn(&Pt) -> f64| f(&w[0]).min(f(&w[1])), |w: &[Pt], f: fn(&Pt) -> f64| f(&w[0]).max(f(&w[1])));
            let frei = |f: fn(&Pt) -> f64| hi(a, f) < lo(b, f) - 0.05 || hi(b, f) < lo(a, f) - 0.05;
            let nachbar = a.iter().any(|p| b.iter().any(|q| p.dist(*q) < k.abstand + 1e-6));
            assert!(nachbar || frei(|p| p.x) || frei(|p| p.y), "{a:?} {b:?}");
        }
    }
    if let Some(a) = &k.anbindung {
        assert!(a[a.len() - 1].dist(k.rohr[0]) < 1e-9, "Anbindung endet am Anschluss");
    }
}
/// Beheizter Raum und Verteiler für die Prüfung der 3D-Ansicht an einem
/// anderen Haus.
pub(crate) fn ausstatten(p: &mut Plan) {
    let ebene = p.book.index();
    let raeume = crate::raeume::erkennen(&p.doc);
    let groesster = raeume.iter().max_by(|a, b| a.flaeche.total_cmp(&b.flaeche)).expect("Raum");
    let m = groesster.mitte;
    let v = json!({"vorgang": "raum", "angabe": {"ebene": ebene, "punkt": {"x": m.x, "y": m.y},
        "nutzung": "aufenthalt", "abstand": 0.15, "randabstand": 0.1}});
    probe::tu(p, &v);
    let v = json!({"vorgang": "verteiler", "angabe": {"ebene": ebene, "ort": {"x": m.x, "y": m.y},
        "breite": 0.6, "tiefe": 0.12, "hoehe": 0.7}});
    probe::tu(p, &v);
}

#[test]
fn abnahme_bad_mit_dusche() {
    let p = voll();
    let r = bad(&p);
    nah(r.raumflaeche, 7.5);
    nah(r.belegbar, 5.5375);
    nah(r.belegt, 5.16);
    nah(r.feldlaenge(), 51.6);
    assert_eq!(r.einbauten.iter().map(|e| e.name.as_str()).collect::<Vec<_>>(), ["Duschtasse"]);
    let [k] = &r.kreise[..] else { panic!("{:?}", r.kreise) };
    rohr_pruefen(k);
    assert_eq!((k.kennung.as_str(), k.nummer.as_deref()), ("BH-04.1", Some("1.1")));
    etwa(k.gesamtlaenge, 57.157, 0.001);

    let l = leistung(&p, 4);
    let [z] = &l.zonen[..] else { panic!("{:?}", l.zonen) };
    assert!(z.gerechnet);
    etwa(z.kennwert, 5.513_243_831_560_155, 1e-6);
    etwa(z.stromdichte, 45.478_618_810_220_01, 1e-6);
    etwa(z.boden, 28.396_726_648_775_143, 1e-6);
    etwa(l.leistung(), 234.669_673_060_735_28, 1e-6);
    etwa(l.heizlast, 432.975, 1e-6);
    etwa(l.deckung.as_ref().unwrap().rest, 234.669_673_060_735_28 - 432.975, 1e-6);
    assert_eq!(
        texte(&p),
        ["BH-04 · Die Fußbodenheizung schafft 234,7 W, der Raum braucht 433,0 W. Es fehlen 198,3 W"]
    );
    let hilfe = &befunde(&p)[0].hilfe;
    for t in ["Vorlauf anheben", "Belag", "Heizkörper"] {
        assert!(hilfe.contains(t), "{hilfe}");
    }
    assert!(!hilfe.contains("Enger verlegen"), "10 cm liegen schon: {hilfe}");
}

#[test]
fn abnahme_wohnraum_mit_kuecheninsel() {
    let p = voll();
    let r = wohnraum(&p);
    nah(r.raumflaeche, 40.);
    nah(r.belegbar, 34.58);
    nah(r.belegt, 33.84);
    nah(r.feldlaenge(), 225.6);
    alle_nah(&feldlaengen(&r), &[67.2, 76.8, 81.6], 1e-6);
    r.kreise.iter().for_each(rohr_pruefen);
    let mut ganz: Vec<f64> = r.kreise.iter().map(|k| k.gesamtlaenge.unwrap()).collect();
    ganz.sort_by(f64::total_cmp);
    alle_nah(&ganz, &[71.071, 80.075, 81.95], 0.001);
    etwa(r.rohrlaenge(), ganz.iter().sum(), 1e-9);
    let mut nummern: Vec<_> = r.kreise.iter().map(|k| k.nummer.clone().unwrap()).collect();
    nummern.sort();
    assert_eq!(nummern, ["2.1", "2.2", "2.3"]);
    let v = werte(&p);
    assert_eq!(v.verteiler.iter().map(|x| (x.id, x.kreise)).collect::<Vec<_>>(), [(1, 1), (2, 3)]);

    let l = leistung(&p, 3);
    etwa(l.zonen[0].stromdichte, 41.953_681_661_087_145, 1e-6);
    etwa(l.zonen[0].boden, 24.085_803_503_459_68, 1e-6);
    etwa(l.leistung(), 1419.712_587_411_189_1, 1e-5);
    etwa(l.heizlast, 1351.5, 1e-6);
    etwa(l.zonen[0].enger, 1534.496_701_641_976_6, 1e-5);
    assert_eq!(l.deckung.unwrap().deckt(), Some(true));
}

/// 45/40 °C würden den Badboden auf 33,45 °C bringen, zulässig sind 33 °C.
#[test]
fn grenzfall_oberflaechentemperatur() {
    let mut p = voll();
    probe::tu(&mut p, &am(mit(probe::bad(), "/angabe/heizkreis", json!(3)), "BH-04"));
    let l = leistung(&p, 4);
    etwa(l.zonen[0].boden, 33.449_361_076_640_095, 1e-6);
    etwa(l.zonen[0].stromdichte, 100.007_279_832_333_75, 1e-6);
    etwa(l.leistung(), 516.037_563_934_842_2, 1e-5);
    etwa(l.deckung.unwrap().rest, 516.037_563_934_842_2 - 432.975, 1e-5);
    meldet(&p, Stufe::Fehler, "BH-04 · Der Boden würde 33,45 °C warm, zulässig sind 33,0 °C");

    // Reicht es auch an der Grenze nicht, hilft kein wärmerer Vorlauf.
    probe::tu(&mut p, &mit(probe::vorgaben(), "/angabe/boden_bad/wert", json!(29.)));
    let b = befunde(&p);
    let b = b.iter().find(|b| b.text.contains("Es fehlen")).unwrap();
    assert!(b.hilfe.contains("wärmerer Vorlauf hilft nicht") && b.hilfe.contains("Heizkörper"), "{}", b.hilfe);
}

/// Estrichfelder bis 6 m: Eine Fuge bei x = 4 teilt den Raum, kein Kreis quert
/// sie.
#[test]
fn bewegungsfuge_teilt_die_kreise() {
    let mut p = voll();
    probe::tu(&mut p, &mit(probe::vorgaben(), "/angabe/feldlaenge/wert", json!(6.)));
    let r = wohnraum(&p);
    let [[a, b]] = r.fugen[..] else { panic!("{:?}", r.fugen) };
    for q in [a, b] {
        nah(q.x, 4.);
    }
    nah(a.dist(b), 5.);
    alle_nah(&feldlaengen(&r), &[55.2, 55.2, 57.6, 57.6], 1e-6);
    nah(r.belegt, 33.84);
    for k in &r.kreise {
        rohr_pruefen(k);
        let links = k.rohr.iter().filter(|q| q.x < 4.).count();
        assert!(links == 0 || links == k.rohr.len());
    }
    assert!(bad(&p).fugen.is_empty());

    // Eine eigene Fuge ersetzt die Teilung nach den Vorgaben.
    let fuge = json!([[{"x": -1., "y": 1.}, {"x": 9., "y": 1.}]]);
    probe::tu(&mut p, &am(dazu(probe::wohnraum(), "fugen", fuge), "BH-03"));
    let r = wohnraum(&p);
    let [[a, b]] = r.fugen[..] else { panic!("{:?}", r.fugen) };
    nah(a.dist(b), 8.);
    assert!(r.kreise.iter().all(|k| k.rohr.iter().all(|q| q.y < 1.) || k.rohr.iter().all(|q| q.y > 1.)));
    // Der Verteiler liegt oben, die unteren Kreise queren die Fuge.
    meldet(&p, Stufe::Hinweis, "Die Anbindung quert eine Bewegungsfuge");
}

#[test]
fn verschobene_wand_fuehrt_die_kreise_nach() {
    let mut p = voll();
    let vorher = encode(&p.doc, &p.book);
    probe::wand_versetzen(&mut p);
    let r = wohnraum(&p);
    nah(r.raumflaeche, 37.5);
    nah(r.belegt, 31.32);
    nah(r.feldlaenge(), 208.8);
    assert!(!r.veraltet() && r.kreise.iter().flat_map(|k| &k.rohr).all(|q| q.x < 7.4 + 1e-6));
    r.kreise.iter().for_each(rohr_pruefen);
    p.history(false);
    assert!(encode(&p.doc, &p.book) == vorher);
    nah(wohnraum(&p).belegt, 33.84);
}

/// Von Hand geführte Kreise bleiben liegen und gelten nach der Wandänderung
/// als veraltet. Ihre Leistung zählt dann nicht mehr.
#[test]
fn von_hand_gefuehrte_kreise_werden_veraltet() {
    let mut p = voll();
    let alt = wohnraum(&p);
    // Ein Punkt der ersten Schleife rückt 3 cm nach innen.
    let nr = 2;
    let q = alt.kreise[0].rohr[nr];
    let innen = Pt::new(4., 2.5);
    let ziel = q + (innen - q) * (0.03 / q.dist(innen));
    let text = probe::tu(&mut p, &json!({"vorgang": "punkt", "kreis": "BH-03.1", "teil": "feld", "griff": "verschieben",
        "nr": nr, "ort": {"x": ziel.x, "y": ziel.y}}));
    assert!(text.contains("BH-03.1"), "{text}");
    let r = wohnraum(&p);
    assert!(r.kreise.iter().all(|k| k.von_hand && !k.veraltet));
    assert!(r.kreise[0].rohr[nr].dist(ziel) < 1e-9);
    assert_eq!(r.kreise[1].rohr, alt.kreise[1].rohr);
    assert!(leistung(&p, 3).leistung().is_some());

    probe::wand_versetzen(&mut p);
    let r = wohnraum(&p);
    assert!(r.kreise.iter().all(|k| k.veraltet));
    assert!(r.kreise[0].rohr[nr].dist(ziel) < 1e-9, "Das Rohr bleibt liegen");
    assert!(leistung(&p, 3).leistung().is_none());
    meldet(&p, Stufe::Fehler, "BH-03 · Raum, Einbauten oder Verteiler haben sich geändert");
    meldet(&p, Stufe::Fehler, "verlässt die belegbare Fläche");
    // Das Bad war nicht festgehalten und folgt dem Modell.
    assert!(!bad(&p).veraltet());

    probe::tu(&mut p, &json!({"vorgang": "fuehrung", "bauteil": "BH-03", "art": "automatisch"}));
    let r = wohnraum(&p);
    assert!(!r.veraltet());
    nah(r.belegt, 31.32);
}

/// Kollineare Punkte und ein anderer Anfang der Kontur ändern nichts. Eine
/// Wand an anderer Stelle schon.
#[test]
fn stempel_folgt_nur_der_geometrie() {
    let mut p = voll();
    probe::tu(&mut p, &json!({"vorgang": "fuehrung", "bauteil": "BH-03", "art": "festhalten"}));
    let mut d = p.doc.clone();
    // Dieselbe Außenwand in zwei Stücken.
    let mitte = Pt::new(3., -0.1);
    let mut stueck = d.items[0].clone();
    stueck.id = 20;
    stueck.a = mitte;
    d.items[0].b = mitte;
    d.items.push(stueck);
    p.try_commit_all(d, p.book.clone(), false).unwrap();
    assert!(!wohnraum(&p).veraltet());
    let mut b = p.book.clone();
    b.fussbodenheizung.verteiler.get_mut(&2).unwrap().ort.x = 4.5;
    p.try_commit_all(p.doc.clone(), b, false).unwrap();
    assert!(wohnraum(&p).veraltet());
}

#[test]
fn punkte_bearbeiten() {
    let mut p = voll();
    let punkt = |griff: &str, teil: &str, nr: usize, ort: Option<[f64; 2]>| {
        let mut v = json!({"vorgang": "punkt", "kreis": "BH-04.1", "teil": teil, "griff": griff, "nr": nr});
        if let Some([x, y]) = ort {
            v["ort"] = json!({"x": x, "y": y});
        }
        v
    };
    let n = bad(&p).kreise[0].rohr.len();
    let q = bad(&p).kreise[0].rohr[3];
    probe::tu(&mut p, &punkt("einfuegen", "feld", 3, Some([q.x, q.y])));
    assert_eq!(bad(&p).kreise[0].rohr.len(), n + 1);
    probe::tu(&mut p, &punkt("entfernen", "feld", 4, None));
    assert_eq!(bad(&p).kreise[0].rohr.len(), n);
    // Der Anschluss bewegt Rohr und Anbindung zugleich.
    let k = bad(&p).kreise.remove(0);
    let neu = k.rohr[0] + Pt::new(0.02, 0.);
    probe::tu(&mut p, &punkt("verschieben", "feld", 0, Some([neu.x, neu.y])));
    let k = bad(&p).kreise.remove(0);
    let a = k.anbindung.unwrap();
    assert!([k.rohr[0], k.rohr[n - 1], a[a.len() - 1]].iter().all(|q| q.dist(neu) < 1e-9));

    let vorher = p.book.clone();
    for (v, text) in [
        (punkt("verschieben", "anbindung", 0, Some([1., 1.])), "Verteiler versetzen"),
        (punkt("entfernen", "feld", 0, None), "Anfang und Ende"),
        (punkt("verschieben", "feld", 9999, Some([1., 1.])), "fehlt"),
        (punkt("verschieben", "feld", 1, None), "neue Lage"),
        (json!({"vorgang": "punkt", "kreis": "BH-04.7", "teil": "feld", "griff": "entfernen", "nr": 1}), "nur 1 Kreise"),
    ] {
        let e = probe::vorgang(&v).anwenden(&p.doc, &p.book).unwrap_err();
        assert!(e.contains(text), "{text}: {e}");
    }
    assert!(p.book == vorher);
}

#[test]
fn einbauten_waehlen() {
    let mut p = voll();
    let dusche = p.book.volumes.furniture.iter().find(|m| m.name() == "Duschtasse").unwrap().id.clone();
    // Unter einer bodengleichen Dusche darf geheizt werden, wenn es jemand will.
    probe::tu(&mut p, &am(dazu(probe::bad(), "frei", json!([dusche])), "BH-04"));
    let r = bad(&p);
    assert!(r.einbauten.is_empty());
    nah(r.belegbar, 6.44);
    nah(r.belegt, 14. * 11. * 0.04);
}

#[test]
fn randzone_vor_aussenwaenden() {
    let mut p = voll();
    let rand = json!({"breite": 0.8, "abstand": 0.1});
    probe::tu(&mut p, &am(dazu(probe::wohnraum(), "randzone", rand), "BH-03"));
    let r = wohnraum(&p);
    let (innen, aussen): (Vec<_>, Vec<_>) = r.kreise.iter().partition(|k| k.zone == Zone::Aufenthalt);
    assert!(!innen.is_empty() && !aussen.is_empty());
    assert!(innen.iter().all(|k| k.abstand == 0.15) && aussen.iter().all(|k| k.abstand == 0.1));
    r.kreise.iter().for_each(rohr_pruefen);
    // Der Streifen liegt an den drei Außenwänden, nicht vor der Wand zum Bad.
    assert!(aussen.iter().flat_map(|k| &k.rohr).all(|q| q.x < 0.8 || q.y < 0.8 || q.y > 4.2));
    assert!(innen.iter().flat_map(|k| &k.rohr).all(|q| q.x > 0.8 && q.y > 0.8 && q.y < 4.2));
    nah(r.belegt, r.belegt_in(Zone::Aufenthalt) + r.belegt_in(Zone::Rand));
    // Ohne Vorgabe zur Randzone bleibt ihre Leistung offen.
    assert_eq!(leistung(&p, 3).zonen.len(), 2);
    meldet(&p, Stufe::Offen, "Die zulässige Bodentemperatur in der Randzone ist nicht festgelegt");
    assert!(leistung(&p, 3).leistung().is_none());
}

#[test]
fn fehlende_angaben_bleiben_offen() {
    let mut p = leer();
    let v = ohne(ohne(probe::wohnraum(), "verteiler"), "heizkreis");
    probe::tu(&mut p, &v);
    let r = raum(&p, 1);
    // Ohne Vorgabe wird nicht geteilt und nichts erfunden.
    assert_eq!(r.kreise.len(), 1);
    assert!(r.rohrlaenge().is_none() && r.kreise[0].anbindung.is_none() && r.kreise[0].nummer.is_none());
    nah(r.feldlaenge(), 225.6);
    let l = leistung(&p, 1);
    assert!(l.leistung().is_none() && l.zonen[0].kennwert.is_none());
    for t in [
        "Der Verteiler fehlt",
        "Die höchste Kreislänge ist nicht festgelegt",
        "Ob der Estrich Bewegungsfugen braucht, ist offen",
        "Das Heizrohr ist nicht festgelegt",
        "Vorlauf und Rücklauf fehlen",
        "Die Wärmeleitfähigkeit von „Eichenparkett“ fehlt",
        "Die zulässige Bodentemperatur im Aufenthaltsraum ist nicht festgelegt",
    ] {
        meldet(&p, Stufe::Offen, t);
    }
    assert!(befunde(&p).iter().all(|b| b.stufe != Stufe::Fehler), "{:?}", texte(&p));
    let t = tabelle(&p.doc, &p.book, &p.book.meta).unwrap();
    assert!(t.rows.iter().any(|z| z[0] == "BH-01.1" && z[2] == "offen" && z[3] == "offen"), "{:?}", t.rows);

    // Im Flur liegt kein Bodenaufbau. Ein Kennwert des Herstellers genügt.
    let mut p = voll();
    let flur = json!({"vorgang": "raum", "angabe": {"name": "Flur", "ebene": 0,
        "punkt": {"x": probe::FLUR.x, "y": probe::FLUR.y}, "verteiler": 1, "heizkreis": 1,
        "nutzung": "aufenthalt", "abstand": 0.15, "randabstand": 0.1}});
    probe::tu(&mut p, &flur);
    meldet(&p, Stufe::Offen, "BH-05 · Der Raum hat keinen Bodenaufbau");
    assert!(leistung(&p, 5).leistung().is_none());
    probe::tu(&mut p, &am(dazu(flur, "kennwert", probe::wert(4.)), "BH-05"));
    let l = leistung(&p, 5);
    assert!(!l.zonen[0].gerechnet);
    etwa(l.leistung(), 4. * 11.135_704_058_598_67 * raum(&p, 5).belegt, 1e-6);
}

#[test]
fn unpassende_angaben_aendern_nichts() {
    let p = voll();
    for (v, text) in [
        (probe::bad(), "hat schon eine Fußbodenheizung"),
        (mit(probe::bad(), "/angabe/punkt", json!({"x": 40., "y": 40.})), "kein geschlossener Raum"),
        (am(mit(probe::bad(), "/angabe/verteiler", json!(9)), "BH-04"), "HV-09 gibt es nicht"),
        (am(mit(probe::bad(), "/angabe/abstand", json!(0.)), "BH-04"), "Verlegeabstand"),
        (am(probe::bad(), "BH-44"), "BH-44 gibt es nicht"),
        (mit(probe::vorgaben(), "/angabe/kreislaenge/beleg/quelle", json!(" ")), "Quelle"),
        (mit(probe::vorgaben(), "/angabe/rohr/wand", json!(0.009)), "Wanddicke"),
    ] {
        let e = probe::vorgang(&v).anwenden(&p.doc, &p.book).unwrap_err();
        assert!(e.contains(text), "{text}: {e}");
    }
    let mut b = p.book.clone();
    b.fussbodenheizung.zaehler = 1;
    assert!(decode(encode(&p.doc, &b).as_bytes()).is_err());
}

#[test]
fn verteiler_entfernen_laesst_die_anbindung_offen() {
    let mut p = voll();
    probe::tu(&mut p, &json!({"vorgang": "entfernen", "bauteil": "HV-02"}));
    let r = wohnraum(&p);
    assert!(r.rohrlaenge().is_none() && r.kreise.iter().all(|k| k.nummer.is_none()));
    nah(r.belegt, 33.84);
    p.history(false);
    assert!(wohnraum(&p).rohrlaenge().is_some());
}

#[test]
fn speichern_oeffnen_und_zuruecknehmen() {
    let mut p = leer();
    let alt = encode(&p.doc, &p.book);
    assert!(!alt.contains("fussbodenheizung"), "Ohne Angaben steht das Feld nicht in der Datei");
    let (d, b) = decode(alt.as_bytes()).unwrap();
    assert!(b.fussbodenheizung.is_empty() && encode(&d, &b) == alt);
    assert!(tabelle(&p.doc, &p.book, &p.book.meta).is_none());

    for v in [probe::vorgaben(), probe::verteiler_flur(), probe::bad()] {
        let vorher = encode(&p.doc, &p.book);
        let schritte = p.back.len();
        let v = if v["vorgang"] == "raum" { mit(v, "/angabe/verteiler", json!(1)) } else { v };
        probe::tu(&mut p, &v);
        assert_eq!(p.back.len(), schritte + 1);
        p.history(false);
        assert!(encode(&p.doc, &p.book) == vorher);
        probe::tu(&mut p, &v);
    }
    let mut p = voll();
    probe::tu(&mut p, &json!({"vorgang": "fuehrung", "bauteil": "BH-03", "art": "festhalten"}));
    let (d, b) = decode(encode(&p.doc, &p.book).as_bytes()).unwrap();
    assert_eq!(b.fussbodenheizung, p.book.fussbodenheizung);
    let neu = verlegung(&d, &b);
    assert!(neu.raeume.iter().all(|r| !r.veraltet()), "Der Stempel hält Speichern und Öffnen aus");
    assert_eq!(neu, werte(&p));
}

#[test]
fn neue_geschossordnung() {
    let mut f = voll().book.fussbodenheizung.clone();
    let alt = f.clone();
    f.umordnen(&[Some(1)]).unwrap();
    assert!(f.raeume.values().all(|r| r.ebene == 1) && f.verteiler.values().all(|v| v.ebene == 1));
    let e = alt.clone().umordnen(&[None]).unwrap_err();
    assert!(e.contains("gelöschten Geschoss"), "{e}");
}

#[test]
fn bogen_von_der_maske_bis_zum_preis() {
    use crate::mitrechnung::{
        kosten::{self, Ansatz, Preis, Zuordnung},
        mengenliste::{Einheit::Meter, Speicher},
        Abbruch,
    };
    let mut p = voll();
    let alt = bad(&p);
    let maske = |p: &Plan, mm: &str| {
        let b = Bereich::bericht(&p.doc, &p.book);
        let mut m = b
            .bauteile
            .into_iter()
            .filter_map(|e| e.aendern)
            .find(|m| m.hat("radius_mm"))
            .unwrap();
        m.setzen("radius_mm", mm);
        Bereich::lesen(&m, &p.doc, &p.book).and_then(|a| a.anwenden(&p.doc, &p.book))
    };
    assert!(maske(&p, "1").is_err());
    let (b, _) = maske(&p, "20").unwrap();
    p.try_commit_all(p.doc.clone(), b, false).unwrap();
    let (d, b) = decode(encode(&p.doc, &p.book).as_bytes()).unwrap();
    assert_eq!(b.fussbodenheizung.vorgaben.rohr.as_ref().unwrap().radius_mm, Some(20.));
    let r = bad(&p);
    let k = &r.kreise[0];
    assert_eq!(k.rohr, alt.kreise[0].rohr);
    assert!(
        k.feldweg.is_some() && !k.bogenfehler && k.feldlaenge < alt.feldlaenge(),
        "{:?}",
        r.befunde
    );
    let mut cache = Speicher::default();
    let liste = cache.liste(&d, &b, &Abbruch::default()).unwrap();
    assert_eq!(
        liste.iter().filter(|z| z.art == "technik/heizkreisverteiler").count(),
        b.fussbodenheizung.verteiler.len()
    );
    let id = "fussbodenheizung/BH-04.1";
    let z = liste.iter().find(|z| z.kennung == id).unwrap();
    nah(z.menge_in(Meter).unwrap(), k.gesamtlaenge.unwrap());
    let mut preise = b.costs.clone();
    preise.gebaeude.typen.insert(
        kosten::typ(z),
        Zuordnung::Positionen {
            liste: vec![Ansatz {
                leistung: "Heizrohr".into(),
                einheit: Meter,
                aus: Meter,
                faktor: Some(1.),
                preis: Preis::Eigen(crate::kosten::Rate {
                    unit: Some(2.),
                    currency: "EUR".into(),
                    date: "2026-12-30".into(),
                    source: "Synthetisch".into(),
                    threshold: 0.,
                }),
            }],
        },
    );
    let g = kosten::berechnen(liste, &preise, None, None);
    assert_eq!(
        g.bauteile.iter().find(|z| z.posten.kennung == id).unwrap().cent(),
        kosten::cent(k.gesamtlaenge.unwrap() * 2.)
    );
    for schema in crate::ifc_schema::Schema::ALLE {
        let (s, _) = crate::ifc_check::checked_schema(&d, &b, &b.meta, schema).unwrap();
        assert!(s
            .lines()
            .any(|z| z.contains("IFCPIPESEGMENT(") && z.contains("BH-04.1")));
        assert!(s.contains("FieldLength") && s.contains("MinimumBendRadius") && s.contains("HV-01"));
    }
    let (zu_eng, _) = maske(&p, "500").unwrap();
    p.try_commit_all(p.doc.clone(), zu_eng, false).unwrap();
    meldet(&p, Stufe::Fehler, "Biegeradius");
    let (s, _) = crate::ifc_check::checked(&p.doc, &p.book, &p.book.meta).unwrap();
    assert!(!s
        .lines()
        .any(|z| z.contains("IFCPIPESEGMENT(") && z.contains("BH-04.1")));
    assert!(bad(&p).rohrlaenge().is_none() && leistung(&p, 4).leistung().is_none());
    let neu = cache.liste(&p.doc, &p.book, &Abbruch::default()).unwrap();
    assert!(neu.iter().find(|z| z.kennung == id).unwrap().menge_in(Meter).is_none());
    p.history(false);
    assert_eq!(bad(&p), r);
    p.history(false);
    assert_eq!(bad(&p), alt);
}

#[test]
fn mengen_und_zeichnung() {
    let mut p = voll();
    let t = tabelle(&p.doc, &p.book, &p.book.meta).unwrap();
    for (k, soll, einheit) in
        [("BH-04", "5,16", "m²"), ("BH-04.1", "57,2", "m"), ("BH-03", "33,84", "m²"), ("HV-01", "1", "Stk")]
    {
        let z = t.rows.iter().find(|z| z[0] == k).unwrap_or_else(|| panic!("{k}: {:?}", t.rows));
        assert_eq!((z[3].as_str(), z[4].as_str()), (soll, einheit), "{k}");
    }
    for lang in 0..4 {
        p.book.meta.lang = lang;
        let t = tabelle(&p.doc, &p.book, &p.book.meta).unwrap();
        assert!(t.rows.iter().all(|z| z.len() == t.columns.len()));
    }
    use crate::erschliessung::ansicht::Form;
    let f = formen(&werte(&p), 0);
    let text = |t: &str| f.iter().any(|f| matches!(f, Form::Text { text, .. } if text == t));
    assert!(text("1.1 · 57,2 m") && text("HV-01"));
    assert!(formen(&werte(&p), 1).is_empty());
}

/// Vorlauf und Rücklauf bleiben auch an Ecken auf ihrer Seite. Der Weg geht
/// nach links, dann nach oben. Von Hand mit 0,1 m Abstand zu jeder Seite.
#[test]
fn anbindung_behaelt_ihre_seite() {
    let weg = [Pt::new(2., 2.), Pt::new(0., 2.), Pt::new(0., 0.)];
    for (d, soll) in [
        (0.1, [Pt::new(2., 1.9), Pt::new(0.1, 1.9), Pt::new(0.1, 0.)]),
        (-0.1, [Pt::new(2., 2.1), Pt::new(-0.1, 2.1), Pt::new(-0.1, 0.)]),
    ] {
        let ist = super::ansicht::neben(&weg, d);
        assert_eq!(ist.len(), 3);
        for (a, b) in ist.iter().zip(soll) {
            assert!(a.dist(b) < 1e-9, "{ist:?}");
        }
    }
}

/// Rohre liegen in 3D auf der Unterkante des Estrichs und lassen sich auf
/// Wunsch freilegen.
#[test]
fn rohre_in_3d() {
    let mut p = voll();
    let hoehen = |p: &Plan| {
        let mut z = [f64::MAX, f64::MIN];
        let mut n = 0;
        let mut nur_rohre = p.book.clone();
        nur_rohre.fussbodenheizung.verteiler.clear();
        for r in nur_rohre.fussbodenheizung.raeume.values_mut() {
            r.verteiler = None;
        }
        flaechen(&p.doc, &nur_rohre, 0., None, |t, _| {
            n += 1;
            for (_, h) in t {
                z = [z[0].min(h), z[1].max(h)];
            }
        });
        (z, n)
    };
    let v = werte(&p);
    let unten: Vec<f64> = v.raeume.iter().map(|r| r.aufbau.as_ref().unwrap().unten).collect();
    let (z, n) = hoehen(&p);
    assert!(n > 0);
    let versatz = crate::ausbau::ansicht::ANZEIGE_VERSATZ;
    nah(z[0], unten.iter().copied().fold(f64::MAX, f64::min) + versatz);
    nah(z[1], unten.iter().copied().fold(f64::MIN, f64::max) + 0.016 + versatz);

    let schichten = |p: &Plan| {
        let mut n = 0;
        crate::ausbau::ansicht::flaechen(&p.doc, &p.book, 0., None, |_, _| n += 1);
        n
    };
    let voll = schichten(&p);
    probe::tu(&mut p, &dazu(probe::vorgaben(), "rohre_in_3d", json!(true)));
    assert!(schichten(&p) < voll, "Estrich und Belag fehlen in der Ansicht");
}

fn merkmal(p: &Plan) -> Fussbodenheizungen {
    (*p.book.fussbodenheizung).clone()
}

#[test]
fn agent_von_der_antwort_bis_zur_ruecknahme() {
    let mut p = leer();
    for v in [probe::vorgaben(), probe::verteiler_flur()] {
        probe::tu(&mut p, &v);
    }
    let unbekannt = am(probe::bad(), "BH-09");
    let v = ablauf(&mut p, &Fall { fach: &FACHAUFTRAG, gut: probe::bad(), unbekannt, stand: merkmal });
    assert!(v.betroffen.iter().any(|t| t.contains("BH-02")), "{v:?}");
    assert!(v.unsicher.iter().any(|t| t.contains("Es fehlen 198,3 W")), "{v:?}");
}

#[test]
fn jede_operation_mit_fehlender_angabe() {
    let mut p = voll();
    let raum = |angabe: Value| json!({"vorgang": "raum", "bauteil": "BH-04", "angabe": angabe});
    let vorgaben = |angabe: Value| json!({"vorgang": "vorgaben", "angabe": angabe});
    let faelle = [
        (raum(json!({"abstand": 0.15})), ohne(probe::bad(), "nutzung"), "Nutzung"),
        (raum(json!({"kennwert": probe::wert(5.)})), raum(json!({"kennwert": {"wert": 5.}})), "Quelle des Kennwerts"),
        (
            json!({"vorgang": "verteiler", "bauteil": "HV-01", "angabe": {"breite": 0.8}}),
            ohne(probe::verteiler_flur(), "ort"),
            "Lage",
        ),
        (
            vorgaben(json!({"kreislaenge": probe::wert(90.)})),
            vorgaben(json!({"kreislaenge": {"wert": 90.}})),
            "Quelle der höchsten Kreislänge",
        ),
        (
            json!({"vorgang": "fuehrung", "bauteil": "BH-03", "art": "festhalten"}),
            json!({"vorgang": "fuehrung", "art": "festhalten"}),
            "`bauteil`",
        ),
        (json!({"vorgang": "entfernen", "bauteil": "HV-02"}), json!({"vorgang": "entfernen"}), "`bauteil`"),
    ];
    for (gut, luecke, fehlt) in faelle {
        operation(&mut p, &FACHAUFTRAG, &gut, Some((luecke, fehlt)), merkmal);
    }
}

/// Handbedienung und KI-Agent führen zum selben Ergebnis.
#[test]
fn gleiche_fachoperation_wie_von_hand() {
    let (mut hand, mut agent) = (voll(), voll());
    probe::tu(&mut hand, &am(mit(probe::bad(), "/angabe/abstand", json!(0.15)), "BH-04"));
    let teil = json!({"vorgang": "raum", "bauteil": "BH-04", "angabe": {"abstand": 0.15}});
    (FACHAUFTRAG.ausfuehren)(&mut agent, &teil.to_string()).unwrap();
    assert!(merkmal(&hand) == merkmal(&agent));

    // Ein Stoff ändert sich, alle anderen Vorgaben bleiben.
    let mut v = probe::vorgaben();
    v["angabe"]["stoffe"][3] = json!({"stoff": "Eichenparkett", "wert": 0.18, "beleg": {"quelle": "Datenblatt", "stand": "A"}});
    probe::tu(&mut hand, &v);
    let stoff = v["angabe"]["stoffe"][3].clone();
    let teil = json!({"vorgang": "vorgaben", "angabe": {"stoffe": [stoff]}});
    (FACHAUFTRAG.ausfuehren)(&mut agent, &teil.to_string()).unwrap();
    let lambda = |p: &Plan| p.book.fussbodenheizung.vorgaben.lambda("Eichenparkett");
    assert_eq!((lambda(&hand), lambda(&agent)), (Some(0.18), Some(0.18)));
    assert_eq!(agent.book.fussbodenheizung.vorgaben.stoffe.len(), 4);
    assert_eq!(hand.book.fussbodenheizung.vorgaben.rohr, agent.book.fussbodenheizung.vorgaben.rohr);
}

/// Quellen verlassen den Rechner nicht.
#[test]
fn auszug_ohne_quellen() {
    let t = (FACHAUFTRAG.auszug)(&voll()).unwrap().to_string();
    assert!(!t.contains("Synthetische"), "{t}");
    for text in ["BH-03", "HV-01", "Eichenparkett", "\"belegt\":5.16"] {
        assert!(t.contains(text), "{text}: {t}");
    }
}

/// Jede Maske gibt das gespeicherte Bauteil unverändert zurück.
#[test]
fn masken_aendern_ohne_eingabe_nichts() {
    let mut p = voll();
    let v = dazu(probe::wohnraum(), "randzone", json!({"breite": 0.8, "abstand": 0.1, "waende": [1]}));
    let v = dazu(v, "fugen", json!([[{"x": 4., "y": -1.}, {"x": 4., "y": 6.}]]));
    probe::tu(&mut p, &am(dazu(v, "kennwert_rand", probe::wert(6.)), "BH-03"));
    let b = Bereich::bericht(&p.doc, &p.book);
    assert_eq!(b.bauteile.len(), 5);
    for e in &b.bauteile {
        let m = e.aendern.as_ref().unwrap();
        let a = Bereich::lesen(m, &p.doc, &p.book).unwrap_or_else(|f| panic!("{}: {f}", e.titel));
        let (book, _) = a.anwenden(&p.doc, &p.book).unwrap();
        // Zahlen laufen über Zentimeter und Millimeter, deshalb der Vergleich
        // über die Rechnung und nicht über das letzte Bit.
        let (alt, neu) = (werte(&p), verlegung(&p.doc, &book));
        assert_eq!(alt.raeume.len(), neu.raeume.len(), "{}", e.titel);
        for (a, n) in alt.raeume.iter().zip(&neu.raeume) {
            nah(a.belegt, n.belegt);
            nah(a.feldlaenge(), n.feldlaenge());
            assert_eq!(a.fugen.len(), n.fugen.len());
        }
        assert_eq!(book.fussbodenheizung.vorgaben.stoffe, p.book.fussbodenheizung.vorgaben.stoffe);
    }
}

/// Zwei Klicks im Grundriss versetzen einen Punkt des Rohrs.
#[test]
fn rohr_mit_zwei_klicks_verschieben() {
    let p = voll();
    let b = Bereich::bericht(&p.doc, &p.book);
    let mut m: Maske = b.neu.into_iter().find(|n| n.1.art == "punkt").unwrap().1;
    assert!(Bereich::lesen(&m, &p.doc, &p.book).unwrap_err().contains("auf ein Rohr klicken"));
    let q = bad(&p).kreise[0].rohr[5];
    Bereich::klick(&mut m, &p.doc, &p.book, 0, q + Pt::new(0.01, 0.01));
    assert_eq!((m.roh("kreis"), m.bauteil.as_deref()), ("BH-04.1", Some("BH-04")));
    assert!(Bereich::lesen(&m, &p.doc, &p.book).unwrap_err().contains("neue Lage"));
    Bereich::klick(&mut m, &p.doc, &p.book, 0, Pt::new(9.01, 1.02));
    let a = Bereich::lesen(&m, &p.doc, &p.book).unwrap();
    let Vorgang::Punkt { ort: Some(ort), .. } = &a else { panic!("{a:?}") };
    assert!(ort.dist(Pt::new(9., 1.)) < 1e-9, "Raster 5 cm: {ort:?}");
    let (book, _) = a.anwenden(&p.doc, &p.book).unwrap();
    assert!(verlegung(&p.doc, &book).raeume.iter().any(|r| r.id == 4 && r.kreise[0].von_hand));
}

fn offen(groesse: eframe::egui::Vec2, p: Box<Plan>) -> Tisch {
    let mut t = Tisch::decken(groesse, p);
    t.p.run_entry_action(Action::Fussbodenheizung);
    assert!(t.p.fussbodenheizung.open);
    t.ruhe();
    t
}

#[test]
fn rohrfuehrung_mit_der_maus_und_zurueck() {
    let mut t = offen(GROSS, voll());
    t.klick("Rohrführung …");
    t.klick("Bitte wählen");
    t.klick("So festhalten");
    assert!(t.p.book.fussbodenheizung.raeume[&3].hand.is_none(), "Die Vorschau ändert das Projekt nicht");
    t.klick("Übernehmen");
    assert!(t.p.book.fussbodenheizung.raeume[&3].hand.is_some());
    t.taste(Key::Z, STRG);
    assert!(t.p.book.fussbodenheizung.raeume[&3].hand.is_none());
    t.taste(Key::Escape, Modifiers::NONE);
    assert!(!t.p.fussbodenheizung.open);
}

/// Nach einer Änderung am Modell läuft die Prüfung ohne Klick mit.
#[test]
fn aenderung_am_modell_meldet_veraltete_kreise() {
    let mut p = voll();
    probe::tu(&mut p, &json!({"vorgang": "fuehrung", "bauteil": "BH-03", "art": "festhalten"}));
    let mut t = Tisch::decken(GROSS, p);
    probe::wand_versetzen(&mut t.p);
    t.ruhe();
    let (text, warnung) = t.p.notice.as_ref().map(|n| (n.0.clone(), n.1)).expect("Meldung");
    assert!(warnung && text.starts_with("BH-03 · Raum, Einbauten oder Verteiler haben sich geändert"), "{text}");
}

#[test]
fn bedienung_ist_in_jeder_fenstergroesse_erreichbar() {
    for groesse in [GROSS, vec2(1280., 720.), vec2(1024., 768.), vec2(720., 640.)] {
        let mut t = offen(groesse, voll());
        for text in ["Fußbodenheizung", "Schließen", "1 Mangel"] {
            assert!(t.ort(text).is_some(), "{text} bei {groesse:?}");
        }
        for text in ["Raum beheizen …", "Neuer Verteiler …", "Vorgaben …", "BH-04 · Bad", "HV-01 · Verteiler"] {
            t.finden(text);
        }
        t.klick("Raum beheizen …");
        for text in ["Verlegeabstand in cm", "Abstand zu Wand und Einbauten in cm"] {
            t.finden(text);
        }
        assert!(t.ort("Übernehmen").is_some(), "{groesse:?}");
        t.klick("Abbrechen");
        t.klick("Schließen");
        assert!(!t.p.fussbodenheizung.open);
    }
}

/// Abgeleitete Heizflächen stehen nur in der Rechnung, nie im Projekt.
#[test]
fn heizlast_zaehlt_die_verlegten_kreise() {
    use crate::analyse::raumhuelle::Raumhuelle;
    let p = voll();
    let m = Raumhuelle::lesen(&p.doc, &p.book);
    let h = Einsatz::neu(&p.doc, &p.book).einsetzen(&p.book.heizung, &m);
    let zahl = |h: &crate::heizlast::Heizung| h.raeume.values().map(|r| r.heizflaechen.len()).sum::<usize>();
    assert_eq!((zahl(&p.book.heizung), zahl(&h)), (0, 2));
    h.pruefe().unwrap();
}
