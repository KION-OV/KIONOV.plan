//! BIM-37 · Abnahme des Kellers am Hang. Die Sollwerte stehen in
//! Plan-Rust/Test/BIM-37/Handrechnung-Keller.md und wurden vor dem ersten
//! Vergleich festgelegt. Alle Maße und Quellen sind frei gewählt.
use super::stand::{summe, Erdlage};
use super::*;
use crate::agent::fachauftraege::probe::{ablauf, operation, Fall};
use crate::app::Plan;
use crate::einstieg::Action;
use crate::erschliessung::tests::bedienung::{Tisch, GROSS, STRG};
use crate::fensterprobe::kellerbild as probe;
use crate::ifc_schema::Schema;
use eframe::egui::{vec2, Context, Key, Modifiers};
use serde_json::{json, Value};

fn nah(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-6, "{a} != {b}");
}
fn leer() -> Box<Plan> {
    let mut p = Box::new(Plan::new(&Context::default()));
    let (doc, book) = probe::am_hang();
    p.load_project(doc, book, "BIM-37");
    p
}
fn voll() -> Box<Plan> {
    let mut p = leer();
    for v in probe::auftraege() {
        probe::tu(&mut p, &v);
    }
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
fn ohne(mut v: Value, pfad: &str, feld: &str) -> Value {
    v.pointer_mut(pfad).unwrap().as_object_mut().unwrap().remove(feld);
    v
}
/// Abdichtung und Drainage für die Prüfung der 3D-Ansicht an einem anderen
/// Haus.
pub(crate) fn ausstatten(p: &mut Plan) {
    probe::tu(p, &probe::abdichtung());
    probe::tu(p, &probe::drainage());
}

/// Volumen eines geschlossenen Körpers aus seinen Dreiecken.
fn volumen(k: &super::stand::Koerper) -> f64 {
    let sechstel = |f: crate::baukoerper::Face| {
        let [a, b, c] = f.points.map(|(p, z)| [p.x, p.y, z]);
        a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0]) + a[2] * (b[0] * c[1] - b[1] * c[0])
    };
    (k.stueck.dreiecke(0.).into_iter().map(sechstel).sum::<f64>() / 6.).abs()
}

#[test]
fn abnahme_keller_am_hang() {
    let p = voll();
    let s = werte(&p);
    nah(s.fussboden[0], -2.6);
    nah(s.fussboden[1], 0.);
    nah(s.unten, -3.);
    // Fläche je Himmelsrichtung, die Fenster sitzen im Norden.
    let mut je: Vec<(f64, f64)> = Vec::new();
    for (n, soll) in [((0., -1.), 28.8), ((1., 0.), 16.), ((0., 1.), 10.), ((-1., 0.), 16.)] {
        let seite = s.seiten.iter().find(|x| x.n().dist(Pt::new(n.0, n.1)) < 1e-9).unwrap();
        nah(summe(&seite.abdichtung), soll);
        je.push((seite.laenge(), summe(&seite.erde)));
    }
    nah(je[0].1, 27. - 2.94);
    nah(je[1].1, 13.6);
    nah(je[2].1, 7.);
    nah(je[3].1, 13.6);
    nah(s.wandflaeche().unwrap(), 70.8);
    nah(s.bodenflaeche(), 80.);
    nah(s.abdichtungsflaeche().unwrap(), 150.8);
    nah(s.umfang(), 36.);
    nah(s.erdflaeche().unwrap(), 58.26);

    assert_eq!(s.schaechte.len(), 2);
    for l in &s.schaechte {
        nah(l.sohle, -1.25);
        nah(l.tiefe(), 1.1);
        nah(l.rost(), 0.72);
        nah(l.volumen(), 0.384);
        // Die gezeichneten Betonkörper ergeben dasselbe Volumen.
        let beton = s.koerper().into_iter().filter(|k| {
            k.kennung == schachtkennung(l.id) && k.stueck.farbe == crate::dacheinbau::Farbe::Beton
        });
        nah(beton.map(|k| volumen(&k)).sum(), 0.384);
    }
    let r = s.ring.as_ref().unwrap();
    nah(r.laenge, 40.);
    nah(r.hoch, -2.95);
    nah(r.tief, -3.05);
    // Der Tiefpunkt liegt dem Hochpunkt gegenüber.
    let gegen = r.punkte[0].0 + r.tiefpunkt;
    nah(gegen.x, 10.);
    nah(gegen.y, 8.);

    assert_eq!(s.geeignet, Some(true));
    assert!(s.befunde.is_empty(), "{:?}", texte(&s));
}

/// Welche Wandteile berühren Erdreich?
#[test]
fn erdberuehrte_wandteile_am_hang() {
    let s = werte(&voll());
    let lage = |ebene: usize| -> Vec<Erdlage> {
        let mut w: Vec<_> = s.waende.iter().filter(|w| w.ebene == ebene).collect();
        w.sort_by_key(|w| w.wand);
        w.iter().map(|w| w.erde.unwrap().0).collect()
    };
    // Kellerwände von −3,00 bis −0,30 m: im Norden steht das Gelände genau an
    // der Oberkante, sonst darunter.
    assert_eq!(lage(0), [Erdlage::Ganz, Erdlage::Teilweise, Erdlage::Teilweise, Erdlage::Teilweise]);
    assert_eq!(lage(1), [Erdlage::Nicht; 4]);
    let brutto: f64 = s.waende.iter().map(|w| w.erde.unwrap().1).sum();
    nah(brutto, 61.2);
}

#[test]
fn keller_tiefer_zuruecknehmen_und_oeffnen() {
    use crate::detail::{decode, encode};
    let mut p = voll();
    let vorher = encode(&p.doc, &p.book);
    probe::lichte_hoehe(&mut p, 0, 2.6);
    let s = werte(&p);
    nah(s.fussboden[0], -2.9);
    nah(s.unten, -3.3);
    nah(s.wandflaeche().unwrap(), 81.6);
    nah(s.erdflaeche().unwrap(), 68.22);
    nah(s.abdichtungsflaeche().unwrap(), 161.6);
    for l in &s.schaechte {
        nah(l.sohle, -1.55);
        nah(l.tiefe(), 1.4);
        nah(l.angabe.oberkante, -0.15);
    }
    let r = s.ring.as_ref().unwrap();
    nah(r.laenge, 40.);
    nah(r.hoch, -3.25);
    nah(r.tief, -3.35);
    // Speichern und öffnen im geänderten Stand.
    let (d, b) = decode(encode(&p.doc, &p.book).as_bytes()).unwrap();
    assert_eq!(b.keller, p.book.keller);
    nah(auswerten(&d, &b).unwrap().abdichtungsflaeche().unwrap(), 161.6);
    // Ein Schritt zurück stellt alles wieder her.
    p.history(false);
    assert!(encode(&p.doc, &p.book) == vorher);
    nah(werte(&p).abdichtungsflaeche().unwrap(), 150.8);
    let (d, b) = decode(vorher.as_bytes()).unwrap();
    assert!(encode(&d, &b) == vorher);
    nah(auswerten(&d, &b).unwrap().erdflaeche().unwrap(), 58.26);
}

#[test]
fn altes_projekt_bleibt_unveraendert() {
    use crate::detail::{decode, encode};
    let p = leer();
    let alt = encode(&p.doc, &p.book);
    assert!(!alt.contains("keller"), "Ohne Angaben steht das Feld nicht in der Datei");
    let (d, b) = decode(alt.as_bytes()).unwrap();
    assert!(b.keller.is_empty() && encode(&d, &b) == alt);
    assert!(tabelle(&p.doc, &p.book, &p.book.meta).is_none());
    assert!(schnitt(&p.doc, &p.book, Pt::new(2.5, -2.), Pt::new(2.5, 10.)).is_empty());
}

#[test]
fn unterbrechungen_werden_gemeldet() {
    let unterbrochen = |p: &Plan| -> Vec<String> { werte(p).unterbrechungen().iter().map(|b| b.satz()).collect() };
    let faelle: [(Value, &str); 4] = [
        (
            mit(probe::abdichtung(), "/angabe/anschluss", Value::Null),
            "AB · Abdichtung unterbrochen, der Anschluss Boden an Wand fehlt auf 36,00 m",
        ),
        (mit(probe::abdichtung(), "/angabe/boden", Value::Null), "AB · Abdichtung unterbrochen, unter der Bodenplatte fehlt sie"),
        (
            json!({"vorgang": "entfernen", "bauteil": "LS-01"}),
            "AO-21 · Abdichtung unterbrochen, Fenster 21 liegt im Erdreich ohne Lichtschacht",
        ),
        (
            mit(mit(probe::rohr(), "/angabe/abdichtung", Value::Null), "/angabe/name", json!("Strom")),
            "DD-04 · Abdichtung unterbrochen, Strom hat keinen Anschluss",
        ),
    ];
    for (v, soll) in faelle {
        let mut p = voll();
        assert!(unterbrochen(&p).is_empty());
        probe::tu(&mut p, &v);
        assert_eq!(unterbrochen(&p), [soll]);
        p.history(false);
        assert!(unterbrochen(&p).is_empty());
    }
    // Ohne Anschluss am Lichtschacht fehlt die Verbindung zum Fenster.
    let mut p = voll();
    let mut v = mit(probe::schacht(21), "/angabe/anschluss", Value::Null);
    v["bauteil"] = json!("LS-01");
    probe::tu(&mut p, &v);
    assert_eq!(unterbrochen(&p), ["LS-01 · Abdichtung unterbrochen, der Anschluss an Fenster und Wand fehlt"]);
}

/// Die Eignung folgt nur aus zwei Angaben mit Quelle.
#[test]
fn eignung_bleibt_ohne_wassereinwirkung_offen() {
    let mut p = voll();
    probe::tu(&mut p, &json!({"vorgang": "entfernen", "bauteil": "WE"}));
    let s = werte(&p);
    assert_eq!(s.geeignet, None);
    assert_eq!(texte(&s), ["WE · Wassereinwirkung fehlt, die Eignung der Abdichtung bleibt offen"]);
    probe::tu(&mut p, &mit(probe::wasser(), "/angabe/einwirkung", json!("w2_1_e")));
    let s = werte(&p);
    assert_eq!(s.geeignet, Some(false));
    assert!(texte(&s)[0].starts_with("AB · Laut Angabe nicht geeignet für W2.1-E"), "{:?}", texte(&s));
    // Drainage gehört zu W1.2-E.
    probe::tu(&mut p, &probe::wasser());
    probe::tu(&mut p, &json!({"vorgang": "entfernen", "bauteil": "DR"}));
    assert_eq!(texte(&werte(&p)), ["DR · Die Einwirkung setzt eine Drainage voraus"]);
}

/// Ohne Geländeaufnahme gilt eine belegte Höhe, ohne beides bleibt es offen.
#[test]
fn gelaende_aus_eingabe_oder_offen() {
    let mut p = Box::new(Plan::new(&Context::default()));
    let (doc, book) = probe::modell();
    p.load_project(doc, book, "BIM-37");
    probe::tu(&mut p, &probe::abdichtung());
    let s = werte(&p);
    assert!(s.wandflaeche().is_none() && s.erdflaeche().is_none());
    assert!(texte(&s).contains(&"GH · Geländehöhe fehlt, erdberührte Wände sind nicht bestimmbar".to_owned()));
    let hoehe = json!({"vorgang": "gelaende", "angabe": {
        "meter": -0.3, "beleg": {"quelle": "Synthetische Prüfangabe", "stand": "2026-12-27"}}});
    probe::tu(&mut p, &hoehe);
    // Rundum 3,00 m Abdichtung und 2,70 m Erdreich, je ohne die zwei Fenster.
    let s = werte(&p);
    nah(s.wandflaeche().unwrap(), 108. - 1.2);
    nah(s.erdflaeche().unwrap(), 97.2 - 1.2);
    // Mit einer Geländeaufnahme hat die Eingabe keinen Platz.
    let e = probe::vorgang(&hoehe).anwenden(&leer().doc, &leer().book).unwrap_err();
    assert!(e.contains("Das Projekt hat ein Gelände"), "{e}");
}

#[test]
fn unpassende_angaben_aendern_nichts() {
    let p = voll();
    for (v, text) in [
        (probe::schacht(21), "Vor diesem Fenster steht schon LS-01"),
        (mit(probe::schacht(21), "/angabe/fenster", json!(99)), "keine Öffnung mit der Kennung 99"),
        (mit(probe::abdichtung(), "/angabe/sockel/beleg/quelle", json!(" ")), "Quelle"),
        (mit(probe::wasser(), "/angabe/beleg/stand", json!("")), "Wassereinwirkung"),
        (mit(probe::drainage(), "/angabe/gefaelle", json!(0.5)), "Gefälle"),
        (json!({"vorgang": "entfernen", "bauteil": "LS-77"}), "LS-77 gibt es nicht"),
    ] {
        let e = probe::vorgang(&v).anwenden(&p.doc, &p.book).unwrap_err();
        assert!(e.contains(text), "{text}: {e}");
    }
    // Die Datei nimmt keine Kennung an, die nie vergeben wurde.
    let mut b = p.book.clone();
    b.keller.zaehler = 1;
    assert!(crate::detail::decode(crate::detail::encode(&p.doc, &b).as_bytes()).is_err());
}

#[test]
fn mengen_schnitt_und_grundriss_zeigen_dieselben_masse() {
    let mut p = voll();
    let t = tabelle(&p.doc, &p.book, &p.book.meta).unwrap();
    let menge = |k: &str| {
        let z = t.rows.iter().find(|z| z[0] == k).unwrap_or_else(|| panic!("{k}: {:?}", t.rows));
        (z[3].clone(), z[4].clone())
    };
    for (k, soll, einheit) in [
        ("AB-B", "80,00", "m²"),
        ("AB-A", "36,00", "m"),
        ("AB-S", "58,26", "m²"),
        ("LS-01", "0,384", "m³"),
        ("LS-02-R", "0,72", "m²"),
        ("DD-03", "1", "Stk"),
        ("DR", "40,00", "m"),
    ] {
        assert_eq!(menge(k), (soll.to_owned(), einheit.to_owned()), "{k}");
    }
    let waende = t.rows.iter().filter(|z| z[0].starts_with("AB-W"));
    nah(waende.map(|z| z[3].replace(',', ".").parse::<f64>().unwrap()).sum(), 70.8);
    for lang in 0..4 {
        p.book.meta.lang = lang;
        let t = tabelle(&p.doc, &p.book, &p.book.meta).unwrap();
        assert!(t.rows.iter().all(|z| z.len() == t.columns.len()));
    }
    // Schnitt durch Fenster und Lichtschacht, Weg ab y = −2.
    let teile = schnitt(&p.doc, &p.book, Pt::new(2.5, -2.), Pt::new(2.5, 10.));
    let grenzen = |farbe: u32| {
        let punkte = teile.iter().filter(|t| t.1 == farbe).flat_map(|t| &t.0);
        punkte.fold([f64::MAX, f64::MIN, f64::MAX, f64::MIN], |g, q| {
            [g[0].min(q[0]), g[1].max(q[0]), g[2].min(q[1]), g[3].max(q[1])]
        })
    };
    // Beton: 0,70 m vor der Wand, von −1,35 bis −0,15 m.
    for (ist, soll) in grenzen(crate::dacheinbau::Farbe::Beton.zahl()).into_iter().zip([1.3, 2., -1.35, -0.15]) {
        nah(ist, soll);
    }
    // Abdichtung: Bahn unter der Platte bis 0,30 m über Gelände im Norden.
    let dicht = grenzen(crate::dacheinbau::Farbe::Abdichtung.zahl());
    nah(dicht[2], -3.008);
    nah(dicht[3], 0.);
}

#[test]
fn ifc_in_beiden_fassungen() {
    let (p, ohne) = (voll(), leer());
    for schema in Schema::ALLE {
        let zaehlen = |p: &Plan| {
            let (t, _) = crate::ifc_check::checked_schema(&p.doc, &p.book, &p.book.meta, schema).unwrap();
            let n = ["COVERING", "BUILDINGELEMENTPROXY", "PIPESEGMENT"].map(|k| t.matches(&format!("=IFC{k}(")).count());
            (t, n)
        };
        let ((t, mit), (_, vorher)) = (zaehlen(&p), zaehlen(&ohne));
        let dazu: Vec<usize> = mit.iter().zip(vorher).map(|(a, b)| a - b).collect();
        // Abdichtung und Schutzschicht, zwei Lichtschächte und ein Rohr, Drainage.
        assert_eq!(dazu, [2, 3, 1], "{schema:?}");
        for wert in ["IFCAREAMEASURE(80.)", "IFCAREAMEASURE(70.8)", "IFCAREAMEASURE(58.26)", "IFCLENGTHMEASURE(1.1)"] {
            assert!(t.contains(wert), "{wert} in {schema:?}");
        }
    }
}

fn merkmal(p: &Plan) -> Keller {
    p.book.keller.clone()
}

#[test]
fn agent_von_der_antwort_bis_zur_ruecknahme() {
    let mut p = leer();
    probe::tu(&mut p, &probe::abdichtung());
    let mut unbekannt = probe::schacht(21);
    unbekannt["bauteil"] = json!("LS-09");
    let v = ablauf(&mut p, &Fall { fach: &FACHAUFTRAG, gut: probe::schacht(21), unbekannt, stand: merkmal });
    assert!(v.betroffen.iter().any(|t| t.contains("Lichtschacht")), "{v:?}");
}

#[test]
fn jede_operation_mit_fehlender_angabe() {
    let mut p = voll();
    let teil = |v: Value| -> Value { v };
    let faelle = [
        (
            teil(json!({"vorgang": "abdichtung", "angabe": {"anschluss": "fugenband"}})),
            json!({"vorgang": "abdichtung", "angabe": {"sockel": {"meter": 0.4}}}),
            "Quelle der Sockelhöhe",
        ),
        (mit(probe::wasser(), "/angabe/einwirkung", json!("w1_1_e")), ohne(probe::wasser(), "/angabe", "beleg"), "Quelle der Wassereinwirkung"),
        (json!({"vorgang": "drainage", "angabe": {"abstand": 0.6}}), json!({"vorgang": "drainage", "angabe": {"abstand": null}}), "Abstand"),
        (
            json!({"vorgang": "lichtschacht", "bauteil": "LS-01", "angabe": {"ausladung": 0.8}}),
            ohne(probe::schacht(21), "/angabe", "breite"),
            "Lichte Breite",
        ),
        (json!({"vorgang": "durchdringung", "bauteil": "DD-03", "angabe": {"durchmesser": 0.15}}), ohne(probe::rohr(), "/angabe", "durchmesser"), "Durchmesser"),
        (json!({"vorgang": "entfernen", "bauteil": "DR"}), json!({"vorgang": "entfernen"}), "`bauteil`"),
    ];
    for (gut, luecke, fehlt) in faelle {
        operation(&mut p, &FACHAUFTRAG, &gut, Some((luecke, fehlt)), merkmal);
    }
}

/// Wer nur wiederholt, was schon eingetragen ist, bekommt keinen Vorschlag.
#[test]
fn unveraenderte_angaben_sind_kein_vorschlag() {
    let p = voll();
    for v in [probe::wasser(), json!({"vorgang": "drainage", "angabe": {"abstand": 0.5}})] {
        assert_eq!((FACHAUFTRAG.vorschau)(&p, &v.to_string()).unwrap_err(), "Die Angaben sind unverändert.");
    }
}

/// Handbedienung und KI-Agent führen zum selben Ergebnis.
#[test]
fn gleiche_fachoperation_wie_von_hand() {
    let (mut hand, mut agent) = (voll(), voll());
    let mut ganz = mit(probe::schacht(21), "/angabe/ausladung", json!(0.8));
    ganz["bauteil"] = json!("LS-01");
    probe::tu(&mut hand, &ganz);
    let teil = json!({"vorgang": "lichtschacht", "bauteil": "LS-01", "angabe": {"ausladung": 0.8}});
    (FACHAUFTRAG.ausfuehren)(&mut agent, &teil.to_string()).unwrap();
    assert!(merkmal(&hand) == merkmal(&agent));
}

/// Quellen verlassen den Rechner nicht.
#[test]
fn auszug_ohne_quellen() {
    let t = (FACHAUFTRAG.auszug)(&voll()).unwrap().to_string();
    assert!(!t.contains("Synthetische"), "{t}");
    for text in ["LS-01", "DD-03", "\"unterkante_bodenplatte\":-3.0", "oeffnungen"] {
        assert!(t.contains(text), "{text}: {t}");
    }
}

fn offen(groesse: eframe::egui::Vec2, p: Box<Plan>) -> Tisch {
    let mut t = Tisch::decken(groesse, p);
    t.p.run_entry_action(Action::Keller);
    assert!(t.p.keller.open);
    t.ruhe();
    t
}

#[test]
fn lichtschacht_und_drainage_mit_der_maus() {
    let mut t = offen(GROSS, leer());
    t.klick("Lichtschacht …");
    t.finden("Startwerte sind Vorschläge zum Weiterarbeiten, keine Normwerte.");
    t.finden("Lichte Maße 1,20 × 0,60 m · Tiefe 1,10 m");
    assert!(t.p.book.keller.is_empty(), "Die Vorschau ändert das Projekt nicht");
    t.klick("Übernehmen");
    nah(werte(&t.p).schaechte[0].volumen(), 0.384);
    t.klick("Drainage …");
    t.finden("Länge 40,00 m · Rohrsohle -2,95 m bis -3,05 m");
    t.klick("Übernehmen");
    assert!(t.p.book.keller.drainage.is_some());
    // Strg+Z nimmt genau diesen Schritt zurück.
    t.taste(Key::Z, STRG);
    assert!(t.p.book.keller.drainage.is_none() && t.p.book.keller.lichtschaechte.len() == 1);
    assert!(t.p.keller.open);
    t.taste(Key::Escape, Modifiers::NONE);
    assert!(!t.p.keller.open);
}

/// Eine Änderung am Geschoss läuft ohne weiteren Klick durch.
#[test]
fn aenderung_am_modell_meldet_neue_maengel() {
    let mut t = Tisch::decken(GROSS, voll());
    assert_eq!(werte(&t.p).befunde.len(), 0);
    // Das Fenster verschwindet, der Lichtschacht verliert seinen Bezug.
    let (mut doc, book) = (t.p.doc.clone(), t.p.book.clone());
    let geschoss = book.index();
    assert_eq!(geschoss, 0, "Der Keller ist das aktive Geschoss");
    doc.items.retain(|i| i.id != 21);
    t.p.try_commit_all(doc, book, false).unwrap();
    t.ruhe();
    let (text, warnung) = t.p.notice.as_ref().map(|n| (n.0.clone(), n.1)).expect("Meldung");
    assert!(warnung && text.starts_with("LS-01 · Fenster 21 fehlt in den Außenwänden"), "{text}");
}

#[test]
fn bedienung_ist_in_jeder_fenstergroesse_erreichbar() {
    for groesse in [GROSS, vec2(1280., 720.), vec2(1024., 768.), vec2(720., 640.)] {
        let mut t = offen(groesse, voll());
        for text in ["Keller", "Schließen", "Keine offenen Punkte"] {
            assert!(t.ort(text).is_some(), "{text} bei {groesse:?}");
        }
        for text in ["Lichtschacht …", "Durchdringung …", "LS-02 · Lichtschacht", "Erdberührte Wände"] {
            t.finden(text);
        }
        t.klick("Lichtschacht …");
        for text in ["Kellerfenster", "Sohle unter der Brüstung in m", "Entwässerung"] {
            t.finden(text);
        }
        assert!(t.ort("Übernehmen").is_some(), "{groesse:?}");
        t.klick("Abbrechen");
        t.klick("Schließen");
        assert!(!t.p.keller.open);
    }
}

/// Kennzahlen (62 px) und Hinweiszeile (32 px) verkleinern die Zeichenfläche
/// nacheinander. Der Plan muss danach wieder ganz im Bild stehen.
#[test]
fn eingepasster_plan_bleibt_neben_der_leiste_ganz_sichtbar() {
    use eframe::egui::{pos2, vec2, CentralPanel, Context, RawInput, Rect, TopBottomPanel};
    for reihe in [[0_f32, 32., 94.], [0., 62., 94.]] {
        let c = Context::default();
        let mut p = Box::new(crate::app::Plan::new(&c));
        p.entry.open = false;
        crate::fensterprobe::kellerbild::haus(&mut p, "Keller");
        p.perspective = false;
        p.fit = true;
        for unten in reihe {
            for _ in 0..2 {
                let input = RawInput { screen_rect: Some(Rect::from_min_size(pos2(0., 0.), vec2(1200., 800.))), ..Default::default() };
                let _ = c.run(input, |c| {
                    if unten > 0. {
                        TopBottomPanel::bottom("leiste").exact_height(unten).show(c, |_| {});
                    }
                    CentralPanel::default().show(c, |ui| p.canvas(ui));
                });
            }
        }
        let (o, r) = (p.area.center(), p.area);
        for q in umfang(&p.doc, &p.book, p.book.index()) {
            let ort = o + vec2((q.x - p.center.x) as f32, (q.y - p.center.y) as f32) * p.scale;
            assert!(r.contains(ort), "{reihe:?}: {ort:?} liegt außerhalb von {r:?}");
        }
    }
}
