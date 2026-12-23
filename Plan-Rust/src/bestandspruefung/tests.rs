//! KI-09 · Abnahme Bestandsprüfung. Nur synthetische Werte.
//! Bericht: Plan-Rust/Test/KI-09/Bestandspruefung.md
use super::befehl::{Befehl, Geraet};
use super::kandidat::{aus_json, Scans};
use super::*;
use crate::{
    aufmass::belege::auskunft::aussage,
    bestand::{Herkunft, Kategorie, Messpunkt, Ort, Quelle, Schaden, Seite, Wandbefund},
    detailauftrag::Durch,
    kern::{Op, Pt},
};
use eframe::egui::Context;
use serde_json::{json, Value};
mod bauteile;
mod echt;
mod fenster;
mod kandidaten;

/// Wand mit Fenster und Tür. Tatsächlich 300 mm stark, im Plan 240 mm.
const WAND: u32 = 101;
/// Nachbarwand ohne Öffnung.
const NACHBAR: u32 = 102;
const FENSTER: u32 = 201;
const TUER: u32 = 202;

fn teil(id: u32, kind: Kind, a: [f64; 2], b: [f64; 2], hoehe: f64, sill: f64, host: u32) -> Item {
    Item {
        id,
        kind,
        a: Pt::new(a[0], a[1]),
        b: Pt::new(b[0], b[1]),
        thick: 0.24,
        height: hoehe,
        sill,
        host,
        back_swing: false,
    }
}
fn plan() -> Box<Plan> {
    let items = vec![
        teil(WAND, Kind::Wall, [0., 0.], [6., 0.], 2.8, 0., 0),
        teil(NACHBAR, Kind::Wall, [6., 0.], [6., 4.], 2.8, 0., 0),
        teil(FENSTER, Kind::Window, [1., 0.], [2.2, 0.], 1.2, 0.9, WAND),
        teil(TUER, Kind::Door, [3., 0.], [3.9, 0.], 2.1, 0., WAND),
    ];
    let mut p = Box::new(Plan::new(&Context::default()));
    p.load_project(Doc { items }, Book::default(), "KI-09 Bestand");
    p
}
/// Bestandsbeleg in der gespeicherten Form, mit einer ungeklärten Lücke,
/// einer unbekannten Klasse und einem unbekannten Zusatzfeld.
fn beleg(p: &Plan) -> Value {
    let eintrag = |wand: u32, cut: Option<u32>, id: u32| {
        json!({
            "room": 0, "wall": wand, "cut": cut,
            "item": find(&p.doc, id).unwrap(),
            "key": p.book.identity.key(&format!("item/{id}")),
        })
    };
    let luecke = |von: f64, bis: f64, unten: f64, oben: f64| json!({"start": von, "end": bis, "sill": unten, "head": oben});
    let schnitt = |klasse: &str, von: f64, breite: f64, unten: f64, hoehe: f64, quelle: u32| json!({"label": klasse, "start": von, "width": breite, "sill": unten, "height": hoehe, "source": quelle});
    json!([{
        "snapshot": {
            "basis": {
                "scan": {"hash": "abcdef0123456789"},
                "rooms": [{
                    "height": 2.8001,
                    "walls": [
                        {"a": [0., 0.], "b": [6., 0.], "gaps": [
                            luecke(1., 2.2002, 0.9, 2.1),
                            luecke(3., 3.9, 0., 2.1),
                            luecke(4.2, 4.7, 1.0, 1.6),
                            luecke(5.2, 5.6, 0.3, 0.9),
                        ]},
                        {"a": [6., 0.], "b": [6., 4.], "gaps": []},
                    ],
                }],
            },
            "recipe": {
                "transform": {"scale": 1., "origin": [0., 0.], "at": {"x": 0., "y": 0.}, "angle": 0., "z": 0., "aligned": true},
                "rooms": [{"walls": [
                    {"create": true, "offset": {"x": 0., "y": 0.}, "thick": 0.24, "cuts": [
                        schnitt("Window", 1., 1.2, 0.9, 1.2, 0),
                        schnitt("Door", 3., 0.9, 0., 2.1, 1),
                        schnitt("Open", 4.2, 0.5, 1.0, 0.6, 2),
                        schnitt("Revisionsklappe", 5.2, 0.4, 0.3, 0.6, 3),
                    ]},
                    {"create": true, "offset": {"x": 0., "y": 0.}, "thick": 0.24, "cuts": []},
                ]}],
            },
            "items": [
                eintrag(0, None, WAND),
                eintrag(1, None, NACHBAR),
                eintrag(0, Some(0), FENSTER),
                eintrag(0, Some(1), TUER),
            ],
            "neues_feld": {"spaeter": true},
        },
        "sum": "",
    }])
}
fn scans(p: &Plan) -> Scans {
    aus_json(&p.doc, &p.book, &beleg(p))
}
fn bericht(p: &Plan, s: &Scans) -> Bericht {
    abgleich::bericht(&p.doc, &p.book, s, &[]).unwrap()
}
fn vorschlag(b: &Bericht, id: u32, m: Merkmal) -> &Vorschlag {
    b.vorschlaege
        .iter()
        .find(|v| v.stelle == Stelle::neu(id, m))
        .unwrap()
}
fn messung(id: u32, m: Merkmal, mm: f64, sigma: f64) -> Kontrollmessung {
    Kontrollmessung {
        bauteil: id,
        kandidat: None,
        merkmal: m,
        mm,
        unsicherheit_mm: sigma,
        geraet: Geraet::Laser,
        beleg: "Blatt 4".into(),
        durch: Durch::Hand,
        marke: None,
    }
}
/// Vorschau prüfen und genau diese übernehmen.
fn messen(p: &mut Plan, k: Kontrollmessung) -> Vorschau {
    let marke = p.kontrollmessung_vorschau(&k).unwrap().marke;
    p.kontrollmessung_uebernehmen(&Kontrollmessung {
        marke: Some(marke),
        ..k
    })
    .unwrap()
}
fn quelle() -> Quelle {
    Quelle {
        art: Herkunft::Aufmass,
        beleg: "Blatt 3".into(),
        datum: "2026-12-01".into(),
    }
}
fn stellen(a: &[Aenderung]) -> Vec<Stelle> {
    a.iter().map(|x| x.stelle.clone()).collect()
}
fn wandstaerke_und_laibungen() -> Vec<Stelle> {
    vec![
        Stelle::neu(WAND, Merkmal::Wandstaerke),
        Stelle::neu(FENSTER, Merkmal::Laibungstiefe),
        Stelle::neu(TUER, Merkmal::Laibungstiefe),
    ]
}

/// Abnahme 1: Die falsche Wandstärke bleibt offen, ob ungemessen, von Hand
/// bestätigt oder im Widerspruch zur Messung.
#[test]
fn falsche_wandstaerke_bleibt_ungeklaert() {
    let mut p = plan();
    let s = scans(&p);
    let offen = |b: &Bericht| {
        b.luecken
            .iter()
            .any(|l| l.stelle == Stelle::neu(WAND, Merkmal::Wandstaerke))
    };
    let b = bericht(&p, &s);
    let v = vorschlag(&b, WAND, Merkmal::Wandstaerke);
    assert_eq!(
        (v.stand, v.plan_mm, v.ziel_mm),
        (Stand::Angenommen, Some(240.), None)
    );
    assert!(v.grund.contains("Annahme") && offen(&b));

    aussage(&mut p, WAND, Mass::Dicke, false).unwrap();
    let b = bericht(&p, &s);
    let v = vorschlag(&b, WAND, Merkmal::Wandstaerke);
    assert_eq!(v.stand, Stand::Angenommen);
    assert!(v.grund.contains("ersetzt keine Messung") && offen(&b));

    let vorher = p.doc.clone();
    messen(&mut p, messung(WAND, Merkmal::Wandstaerke, 300., 2.));
    assert_eq!(p.doc, vorher);
    for bestaetigt in [false, true] {
        if bestaetigt {
            aussage(&mut p, WAND, Mass::Dicke, false).unwrap();
        }
        let b = bericht(&p, &s);
        let v = vorschlag(&b, WAND, Merkmal::Wandstaerke);
        assert_eq!(
            (v.stand, v.plan_mm, v.ziel_mm),
            (Stand::Widerspruch, Some(240.), Some(300.))
        );
        assert!(offen(&b));
    }

    // Erst nach der Korrektur des Plans ist die Lücke geschlossen. Die alte
    // Messung ist dann keine unabhängige Kontrolle, eine neue schon.
    let mut wand = find(&p.doc, WAND).unwrap().clone();
    wand.thick = 0.30;
    assert!(p.execute(&[Op::Set { item: wand }]));
    let b = bericht(&p, &s);
    assert_eq!(
        vorschlag(&b, WAND, Merkmal::Wandstaerke).stand,
        Stand::Gestuetzt
    );
    assert!(!offen(&b));
    messen(&mut p, messung(WAND, Merkmal::Wandstaerke, 300.5, 2.));
    let b = bericht(&p, &s);
    assert_eq!(
        vorschlag(&b, WAND, Merkmal::Wandstaerke).stand,
        Stand::Belegt
    );
}

/// Abnahme 2: Nach der Kontrollmessung ändern sich die Wandstärke und die
/// beiden Laibungstiefen, sonst nichts. Die Rücknahme stellt alles her.
#[test]
fn kontrollmessung_aendert_genau_die_verknuepften_vorschlaege() {
    let mut p = plan();
    let s = scans(&p);
    let stand = (p.doc.clone(), p.book.clone());
    let vorher = bericht(&p, &s);
    assert_eq!(vorher.vorschlaege.len(), 15);
    let v = messen(&mut p, messung(WAND, Merkmal::Wandstaerke, 300., 2.));
    let nachher = bericht(&p, &s);
    let geaendert = vergleichen(&vorher, &nachher);
    assert_eq!(stellen(&geaendert), wandstaerke_und_laibungen());
    assert_eq!(stellen(&v.aenderungen), wandstaerke_und_laibungen());
    for a in &geaendert {
        let neu = a.nachher.as_ref().unwrap();
        assert_eq!((neu.stand, neu.ziel_mm), (Stand::Widerspruch, Some(300.)));
    }
    for v in &nachher.vorschlaege {
        if !wandstaerke_und_laibungen().contains(&v.stelle) {
            assert_eq!(vorschlag_an(&vorher, &v.stelle), v);
        }
    }
    p.history(false);
    assert_eq!((&p.doc, &p.book), (&stand.0, &stand.1));
    assert_eq!(bericht(&p, &s), vorher);
}
fn vorschlag_an<'a>(b: &'a Bericht, s: &Stelle) -> &'a Vorschlag {
    b.vorschlaege.iter().find(|v| v.stelle == *s).unwrap()
}

/// Referenz von Hand: Plan 240 mm, gemessen 242 mm. Mit ± 2 mm passt es
/// gerade noch, 0,1 mm mehr passt nicht mehr.
#[test]
fn grenzfall_genau_an_der_messunsicherheit() {
    for (mm, stand) in [
        (242., Stand::Belegt),
        (238., Stand::Belegt),
        (242.1, Stand::Widerspruch),
        (237.9, Stand::Widerspruch),
    ] {
        let mut p = plan();
        messen(&mut p, messung(WAND, Merkmal::Wandstaerke, mm, 2.));
        let b = pruefen(&p.doc, &p.book, &[]).unwrap();
        assert_eq!(
            vorschlag(&b, WAND, Merkmal::Wandstaerke).stand,
            stand,
            "{mm}"
        );
        // Ohne Scan und Befund zählt nur das gemessene Merkmal mit Folgen.
        assert_eq!(b.vorschlaege.len(), 3);
    }
}

#[test]
fn widersprechende_messungen_erst_nach_dem_verwerfen_geklaert() {
    let mut p = plan();
    messen(&mut p, messung(WAND, Merkmal::Wandstaerke, 240., 1.));
    messen(&mut p, messung(WAND, Merkmal::Wandstaerke, 250., 1.));
    let stand = |p: &Plan| {
        let b = pruefen(&p.doc, &p.book, &[WAND]).unwrap();
        let v = vorschlag(&b, WAND, Merkmal::Wandstaerke);
        (v.stand, v.ziel_mm)
    };
    assert_eq!(stand(&p), (Stand::Widerspruch, None));
    aussage(&mut p, WAND, Mass::Dicke, true).unwrap();
    assert_eq!(stand(&p), (Stand::Angenommen, None));
    messen(&mut p, messung(WAND, Merkmal::Wandstaerke, 240., 1.));
    assert_eq!(stand(&p), (Stand::Belegt, Some(240.)));
}

#[test]
fn verschobenes_bauteil_macht_die_messung_ungueltig() {
    let mut p = plan();
    messen(&mut p, messung(NACHBAR, Merkmal::Wandstaerke, 240., 1.));
    let mut d = p.doc.clone();
    let wand = d.items.iter_mut().find(|i| i.id == NACHBAR).unwrap();
    wand.b.y += 0.5;
    let b = pruefen(&d, &p.book, &[]).unwrap();
    let v = vorschlag(&b, NACHBAR, Merkmal::Wandstaerke);
    assert_eq!((v.stand, v.ziel_mm), (Stand::Veraltet, None));
    assert!(v.belege[0].contains("frühere Lage"));
}

/// Messpunkte ohne Unsicherheit sind ein Hinweis, aber kein Nachweis.
#[test]
fn wandbefund_gibt_nur_einen_hinweis_auf_die_wandstaerke() {
    let mut p = plan();
    let mut messpunkte = Vec::new();
    for station in [0.5, 5.] {
        for (seite, lage) in [(Seite::Links, 0.15), (Seite::Rechts, -0.15)] {
            messpunkte.push(Messpunkt {
                station,
                hoehe: 1.,
                seite,
                lage,
            });
        }
    }
    let befund = Wandbefund {
        wand: find(&p.doc, WAND).unwrap().clone(),
        oeffnungen: Vec::new(),
        ebene: 0,
        neigung: 0.,
        versatz: 0.,
        messpunkte,
        nischen: Vec::new(),
        quelle: quelle(),
    };
    p.book.bestand.waende.insert(WAND, befund);
    let b = pruefen(&p.doc, &p.book, &[]).unwrap();
    let v = vorschlag(&b, WAND, Merkmal::Wandstaerke);
    assert_eq!((v.stand, v.ziel_mm), (Stand::Angenommen, None));
    assert!(v.grund.contains("300 bis 300 mm"));
}

/// Hand und Agent führen zum selben Beleg und zum selben Bericht.
#[test]
fn hand_und_json_sind_dieselbe_operation() {
    let mut p = plan();
    let k = messung(WAND, Merkmal::Wandstaerke, 300., 2.);
    messen(&mut p, k.clone());
    let hand = (
        p.book.sources.clone(),
        pruefen(&p.doc, &p.book, &[WAND]).unwrap(),
    );
    p.history(false);
    let leer = (p.doc.clone(), p.book.clone());

    let mut v = serde_json::to_value(Befehl::Kontrollmessung(k)).unwrap();
    assert_eq!(v["befehl"], "kontrollmessung");
    let antwort: Value =
        serde_json::from_str(&p.bestandspruefung_json(&v.to_string()).unwrap()).unwrap();
    assert_eq!((&p.doc, &p.book), (&leer.0, &leer.1));
    assert_eq!(antwort["aenderungen"].as_array().unwrap().len(), 3);
    v["marke"] = antwort["marke"].clone();
    p.bestandspruefung_json(&v.to_string()).unwrap();
    assert_eq!(p.book.sources, hand.0);
    assert_eq!(pruefen(&p.doc, &p.book, &[WAND]).unwrap(), hand.1);

    let text = p
        .bestandspruefung_json(r#"{"befehl":"pruefen","bauteile":[101]}"#)
        .unwrap();
    let gelesen: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(gelesen["luecken"][0]["stand"], "widerspruch");
}

#[test]
fn veraltete_vorschau_und_falsche_eingaben_ohne_nebenwirkung() {
    let mut p = plan();
    let k = messung(WAND, Merkmal::Wandstaerke, 300., 2.);
    let alt = Kontrollmessung {
        marke: Some(p.kontrollmessung_vorschau(&k).unwrap().marke),
        ..k.clone()
    };
    messen(&mut p, messung(WAND, Merkmal::Wandstaerke, 298., 2.));
    let stand = (p.doc.clone(), p.book.clone());
    assert!(p.kontrollmessung_uebernehmen(&alt).is_err());
    assert!(p.kontrollmessung_uebernehmen(&k).is_err());

    let mit = |f: &dyn Fn(&mut Kontrollmessung)| {
        let mut n = k.clone();
        f(&mut n);
        n
    };
    for falsch in [
        mit(&|n| n.mm = -300.),
        mit(&|n| n.mm = f64::NAN),
        mit(&|n| n.unsicherheit_mm = 0.),
        mit(&|n| n.beleg = "  ".into()),
        mit(&|n| n.bauteil = 999),
        mit(&|n| n.merkmal = Merkmal::Breite),
        mit(&|n| n.merkmal = Merkmal::Einordnung),
        mit(&|n| {
            n.bauteil = FENSTER;
            n.merkmal = Merkmal::Laibungstiefe
        }),
    ] {
        assert!(p.kontrollmessung_vorschau(&falsch).is_err(), "{falsch:?}");
    }
    for text in [
        r#"{"befehl":"freigeben"}"#,
        r#"{"befehl":"pruefen","wand":101}"#,
        r#"{"befehl":"pruefen","bauteile":[999]}"#,
        r#"{"befehl":"kontrollmessung","bauteil":101}"#,
    ] {
        assert!(p.bestandspruefung_json(text).is_err(), "{text}");
    }
    assert_eq!((&p.doc, &p.book), (&stand.0, &stand.1));
}
