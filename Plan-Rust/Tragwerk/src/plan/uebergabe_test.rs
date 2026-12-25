//! STR-11 · Je Bauteilart Lage, Maß und Kennung. Alle Projekte sind synthetisch.
use super::{koerper, uebergabe::uebergabe, Bauteil, Plan};
use crate::{
    bilanz::Rolle,
    system::{hash, System},
    Abbild, Zeile,
};
use serde_json::{json, Value};
use std::sync::atomic::AtomicBool;

fn bytes(v: &Value) -> Vec<u8> {
    serde_json::to_vec(v).unwrap()
}
fn nah(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-6, "{a} statt {b}");
}
pub(crate) fn rechteck(x0: f64, y0: f64, x1: f64, y1: f64) -> Value {
    json!([{"x":x0,"y":y0},{"x":x1,"y":y0},{"x":x1,"y":y1},{"x":x0,"y":y1}])
}
/// Zwei Geschosse 6 × 5 m, lichte Höhe 3 m, Rohplatte 0,20 m, Aufbau 0,10 m.
/// Fertigfußboden bei 0 und 3,30 m, Rohdecke über dem EG von 3,00 bis 3,20 m.
pub(crate) fn bild(extra: Value) -> Abbild {
    let platte = |finish: f64| json!({"outline":rechteck(0.,0.,6.,5.),"slab":0.2,"finish":finish});
    let stock = json!({"clear":3.0,"plate":platte(0.1)});
    let mut book = json!({
        "meta":{"project":"Prüfhaus","uid":"STR-11-TEST","revision":"A"},
        "house":{"levels":[stock,stock],"roof":platte(0.),"active":0,"stairs":[]}
    });
    for (k, v) in extra.as_object().unwrap() {
        if k == "house" {
            for (feld, wert) in v.as_object().unwrap() {
                book["house"][feld] = wert.clone();
            }
        } else {
            book[k] = v.clone();
        }
    }
    let mut other: Vec<Value> = [
        ("storey/0", "BUILDINGSTOREY"),
        ("storey/1", "BUILDINGSTOREY"),
        ("slab/0", "SLAB"),
        ("slab/1", "SLAB"),
        ("floor/0", "COVERING"),
        ("floor/1", "COVERING"),
        ("roof", "ROOF"),
        ("roof-slab", "SLAB"),
    ]
    .map(|(slot, kind)| json!({"slot":slot,"kind":kind,"token":slot}))
    .into();
    if !book["house"]["stairs"].as_array().unwrap().is_empty() {
        other.push(json!({"slot":"stair/0","kind":"STAIR","token":"stair/0"}));
    }
    let rows = (1..=2)
        .map(|id: u32| {
            let payload = json!({"item":{"id":id,"kind":"wall","a":{"x":0,"y":0},"b":{"x":6,"y":0},"thick":0.25,"height":3,"sill":0,"host":0}});
            (
                format!("item/{id}"),
                Zeile {
                    floor: id - 1,
                    local: id,
                    class: "WALL".into(),
                    host: None,
                    payload: bytes(&payload),
                },
            )
        })
        .collect();
    Abbild {
        project: bytes(&json!({"book":book,"levels":[[1],[2]],"other":other})),
        rows,
        nummer: 1,
        digest: hash(&book),
    }
}
pub(crate) fn plan(extra: Value) -> Plan {
    Plan::lesen(&bild(extra), &AtomicBool::new(false)).unwrap()
}
/// Synthetisches Referenzhaus, auf Wunsch ohne freie Baukörper.
pub(crate) fn referenz(koerper: bool) -> Plan {
    // STR-14 verschiebt die Datei aus dem Auszug in die Bibliothek.
    let ordner = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let datei = ["tests"]
        .map(|o| ordner.join(o).join("referenzhaus/Projekt.json"))
        .into_iter()
        .find(|d| d.is_file())
        .expect("Referenzhaus fehlt");
    let mut v: Value = serde_json::from_slice(&std::fs::read(datei).unwrap()).unwrap();
    if !koerper {
        v["project"]["book"]["volumes"]["bodies"] = json!([]);
    }
    let zahl = |v: &Value| v.as_u64().unwrap() as u32;
    let rows = v["rows"].as_object().unwrap().iter().map(|(token, r)| {
        let zeile = Zeile {
            floor: zahl(&r["floor"]),
            local: zahl(&r["local"]),
            class: r["class"].as_str().unwrap().into(),
            host: r["host"].as_str().map(Into::into),
            payload: bytes(&r["payload"]),
        };
        (token.clone(), zeile)
    });
    let bild = Abbild {
        project: bytes(&v["project"]),
        rows: rows.collect(),
        nummer: 1,
        digest: "Referenzhaus".into(),
    };
    Plan::lesen(&bild, &AtomicBool::new(false)).unwrap()
}
fn teil<'a>(p: &'a Plan, token: &str) -> &'a Bauteil {
    let i = p
        .index(token)
        .unwrap_or_else(|| panic!("{token} fehlt. Gemeldet: {:?}", p.meldungen));
    &p.teile[i]
}
fn gemeldet<'a>(p: &'a Plan, kennung: &str) -> &'a super::uebergabe::Meldung {
    p.meldungen
        .iter()
        .find(|m| m.kennung == kennung)
        .unwrap_or_else(|| panic!("{kennung} nicht gemeldet: {:?}", p.meldungen))
}
fn rolle_nach_regeln(p: &Plan, token: &str) -> Rolle {
    let mut s = System::quelle(p);
    s.regeln(p);
    s.teile.iter().find(|t| t.id == token).unwrap().rolle
}

#[test]
fn stuetzen_mit_achse_querschnitt_und_kennung() {
    let s = |id: u32, q: Value, drehung: f64| json!({"id":id,"ebene":0,"fuss":{"x":id,"y":1},"querschnitt":q,"drehung":drehung,"unten":{"bezug":"geschoss"},"oben":{"bezug":"decke_darueber","versatz":-0.2},"stoff":"B","typ":"T"});
    let recht = json!({"form":"rechteck","breite":0.3,"tiefe":0.4});
    let heb = json!({"form":"profil","reihe":"heb","nenn":200});
    let p = plan(json!({"tragwerk":{"stuetzen":{
        "1":s(1,recht.clone(),0.),
        "2":s(2,recht.clone(),90.),
        "3":s(3,recht,30.),
        "4":s(4,heb.clone(),90.),
        "5":s(5,heb,0.),
        "6":s(6,json!({"form":"rund","durchmesser":0.3}),0.),
        "7":s(7,json!({"form":"profil","reihe":"heb","nenn":200}),180.),
        "8":s(8,json!({"form":"profil","reihe":"heb","nenn":200}),45.)
    }}}));
    let t = teil(&p, "stuetze/1");
    assert_eq!(
        (t.art.as_str(), t.titel().as_str()),
        ("Stütze", "Stütze S-01")
    );
    assert_eq!(t.fach.material.as_deref(), Some("B"));
    let [a, b] = t.fach.linie.unwrap();
    assert_eq!(a, [1., 1., 0.]);
    nah(b[2], 2.8);
    // Lokal z liegt in Welt-x, die PLAN-Breite ist dort die Querschnittshöhe.
    nah(t.dicke, 0.4);
    nah(t.hoehe, 0.3);
    assert!(t.fach.annahmen.is_empty());
    let q = teil(&p, "stuetze/2");
    nah(q.dicke, 0.3);
    nah(q.hoehe, 0.4);
    let k = System::quelle(&p);
    let k = &k.teile[p.index("stuetze/4").unwrap()];
    assert!(!k.flaeche && k.offen.is_empty());
    assert_eq!(k.punkte, teil(&p, "stuetze/4").fach.linie);
    let mut k = k.clone();
    (k.e_gpa, k.nu) = (210., Some(0.3));
    // Tafelwert HEB 200 A = 78,1 cm²
    assert!((k.stabwerte().unwrap()[0] * 1e4 - 78.08).abs() < 0.05);
    // Steghöhe in Welt-y: Bei 0° und 180° ist das Profil um 90° gedreht.
    for (id, quer) in [(4, false), (5, true), (7, true)] {
        let s = System::quelle(&p);
        let mut t = s.teile[p.index(&format!("stuetze/{id}")).unwrap()].clone();
        assert!(t.offen.is_empty(), "{:?}", t.offen);
        assert_eq!(t.profil_quer(), quer);
        (t.e_gpa, t.nu) = (210., Some(0.3));
        // Tafelwerte HEB 200: 5696 und 2003 cm⁴
        let [_, iy, iz, ..] = t.stabwerte().unwrap();
        let (stark, schwach) = if quer { (iz, iy) } else { (iy, iz) };
        assert!((stark * 1e8 - 5696.).abs() < 5. && (schwach * 1e8 - 2003.).abs() < 5.);
    }
    for (id, wort) in [(3, "Drehung"), (6, "Runder"), (8, "90°-Schritten")] {
        let t = teil(&p, &format!("stuetze/{id}"));
        assert!(t.fach.annahmen[0].contains(wort), "{:?}", t.fach.annahmen);
    }
    // Schiefe Lagen und runde Stützen bleiben gesperrt.
    for id in ["stuetze/3", "stuetze/6", "stuetze/8"] {
        let mut s = System::quelle(&p);
        for t in &mut s.teile {
            t.rolle = Rolle::Nichttragend;
            if t.id == id {
                t.rolle = Rolle::Tragend;
            } else {
                t.offen.clear();
            }
        }
        let fehler = s.netz(&p).err().unwrap();
        assert_eq!(fehler, format!("{id} · Zuordnung oder Annahme offen"));
    }
    assert!(p.meldungen.is_empty());
}
#[test]
fn traeger_in_schwerachse_unter_der_decke() {
    let p = plan(
        json!({"tragwerk":{"traeger":{"7":{"id":7,"ebene":0,"a":{"x":1,"y":1},"b":{"x":5,"y":1},"querschnitt":{"form":"rechteck","breite":0.3,"tiefe":0.5},"unter_decke":0.1,"stoff":"B","typ":"T","von":1}}}}),
    );
    let t = teil(&p, "traeger/7");
    assert_eq!((t.art.as_str(), t.geschoss), ("Träger", 0));
    assert_eq!(t.titel(), "Träger T-07");
    let [a, b] = t.fach.linie.unwrap();
    assert_eq!((a[0], a[1], b[0], b[1]), (1., 1., 5., 1.));
    nah(a[2], 2.65);
    nah(b[2], 2.65);
    nah(t.dicke, 0.3);
    nah(t.hoehe, 0.5);
}
#[test]
fn mehrschichtige_decke_als_boden_eines_teilgeschosses() {
    let decke = json!({"id":3,"ebene":1,"unterkante":1.0,"kontur":rechteck(1.,1.,4.,3.),"typ":{"schichten":[{"rolle":"unterdecke","stoff":"P","dicke":0.02},{"rolle":"tragschicht","stoff":"B","dicke":0.2}]}});
    let p = plan(json!({
        "decken":{"liste":{"3":decke}},
        "teilebenen":{"teile":{
            "1":{"id":1,"name":"Galerie","ebene":1,"versatz":1.22,"kontur":rechteck(1.,1.,4.,3.),"decke":3},
            "2":{"id":2,"ebene":0,"versatz":0.6,"kontur":rechteck(1.,1.,4.,3.)}
        }}
    }));
    let t = teil(&p, "decke/3");
    assert_eq!((t.art.as_str(), t.geschoss), ("Decke", 1));
    assert_eq!(t.titel(), "Decke D-03 · Teilgeschoss TG-01 · Galerie");
    nah(t.dicke, 0.2);
    let [u, o] = t.fach.bereich.unwrap();
    nah(u, 4.32);
    nah(o, 4.52);
    nah(t.fach.kontur[0][2], 4.42);
    // Wie bisher offen, bis die Lasten der übrigen Schichten geklärt sind.
    assert!(!t.fach.annahmen.is_empty());
    let m = gemeldet(&p, "teilgeschoss/2");
    assert_eq!(m.titel, "Teilgeschoss TG-02");
}
#[test]
fn luftraum_und_ruecksprung_oeffnen_die_platte() {
    let b = |art: &str, k: Value| json!({"id":1,"art":art,"ebene":0,"bis":1,"kontur":k});
    let innen = plan(json!({"teilebenen":{"bereiche":{"1":b("luftraum",rechteck(3.,3.,5.,4.5))}}}));
    let t = teil(&innen, "slab/1");
    assert_eq!(t.fach.aussparungen.len(), 1);
    assert_eq!(&t.fach.aussparungen[0][0][..2], &[3., 3.]);
    nah(t.fach.aussparungen[0][0][2], 3.1);
    assert!(t.fach.annahmen.is_empty());
    assert!(teil(&innen, "slab/0").fach.aussparungen.is_empty());
    // Bündig am Rand folgt die Kontur dem Rücksprung, Luftraum daneben bleibt.
    let mut l = b("luftraum", rechteck(1., 1., 2., 2.));
    l["id"] = json!(2);
    let rand =
        plan(json!({"teilebenen":{"bereiche":{"1":b("ruecksprung",rechteck(4.,0.,6.,5.)),"2":l}}}));
    let t = teil(&rand, "slab/1");
    assert!(t.fach.annahmen.is_empty());
    assert_eq!((t.fach.kontur.len(), t.fach.aussparungen.len()), (4, 1));
    assert!(t.fach.kontur.iter().all(|p| p[0] <= 4. && p[2] == 3.1));
    // Quer durch die Platte entstehen zwei Flächen. Das bleibt offen.
    let mitte =
        plan(json!({"teilebenen":{"bereiche":{"1":b("ruecksprung",rechteck(2.,0.,4.,5.))}}}));
    let t = teil(&mitte, "slab/1");
    assert!(t.fach.aussparungen.is_empty() && t.fach.kontur.len() == 4);
    assert!(t.fach.annahmen[0].contains("Rücksprung R-01 teilt die Fläche in 2 Stücke"));
}
#[test]
fn satteldach_in_zwei_ebenen_flaechen() {
    let p = plan(
        json!({"volumes":{"bodies":[{"id":"K1","label":"Satteldach","kind":"roof","level":"1","z":3.2,"depth":0.24,"ring":rechteck(0.,0.,6.,5.),"cuts":[{"id":"a","lo":{"x":4,"y":1},"hi":{"x":5,"y":2}}],"pitch":45.0,"angle":90.0,"ridge":0.5,"clear":2.6,"wall":0.24}]}}),
    );
    let tiefe = 0.24 * 2_f64.sqrt();
    for (n, seite) in [(1, 1.), (2, -1.)] {
        let t = teil(&p, &format!("koerper/K1/{n}"));
        assert_eq!((t.art.as_str(), t.kennung()), (koerper::DACH, "koerper/K1"));
        assert_eq!(t.titel(), format!("Satteldach · Fläche {n}"));
        nah(t.dicke, 0.24);
        assert_eq!(t.fach.kontur.len(), 4);
        for q in &t.fach.kontur {
            assert!((q[0] - 3.) * seite >= -1e-9);
            // First-Oberkante 3,30 + 3,20 + 3,00 m
            nah(q[2], 9.5 - tiefe / 2. - (q[0] - 3.).abs());
        }
        let [u, o] = t.fach.bereich.unwrap();
        nah(u, 6.5 - tiefe);
        nah(o, 9.5);
        assert_eq!(t.fach.aussparungen.len(), usize::from(n == 1));
        assert_eq!(rolle_nach_regeln(&p, &t.token), Rolle::Offen);
    }
    assert_eq!(p.teile_zu("koerper/K1").count(), 2);
}
/// Ein Dachfenster über dem First nimmt aus beiden Flächen seinen Teil.
#[test]
fn oeffnung_ueber_dem_first() {
    let p = plan(
        json!({"volumes":{"bodies":[{"id":"K1","label":"Satteldach","kind":"roof","level":"1","z":3.2,"depth":0.24,"ring":rechteck(0.,0.,6.,5.),"cuts":[{"id":"a","lo":{"x":2.5,"y":2},"hi":{"x":4,"y":3}}],"pitch":45.0,"angle":90.0,"ridge":0.5,"clear":2.6,"wall":0.24}]}}),
    );
    for (n, ab) in [(1, 1.), (2, 0.5)] {
        let t = teil(&p, &format!("koerper/K1/{n}"));
        assert!(t.fach.annahmen.is_empty() && t.fach.aussparungen.is_empty());
        assert_eq!(t.fach.kontur.len(), 8);
        let r: Vec<super::Pt> = t
            .fach
            .kontur
            .iter()
            .map(|p| super::Pt { x: p[0], y: p[1] })
            .collect();
        nah(super::flaechen::flaeche(&r).abs(), 15. - ab);
        // Auch die neuen Ecken liegen in der Dachebene.
        let (first, tiefe) = (9.5, 0.24 * 2_f64.sqrt());
        for q in &t.fach.kontur {
            nah(q[2], first - tiefe / 2. - (q[0] - 3.).abs());
        }
    }
}
#[test]
fn verbundenes_dach_mit_gaube_und_beleg() {
    let p = plan(json!({
        "volumes":{
            "bodies":[{"id":"F1","label":"Walmdach · Fläche 1","kind":"roof","level":"1","z":3.0,"depth":0.3,"ring":rechteck(0.,0.,6.,5.),"cuts":[],"pitch":30.0,"angle":0.0,"ridge":1.0}],
            "fit":{"landing":null,"attic":null,"layers":null,"daecher":[{"id":"D1","name":"Walmdach","flaechen":["F1"],"gauben":[{"id":"G1"}]}]}
        },
        "tragangaben":{"liste":{"dach/D1":{"tragend":true,"quelle":"Statik","stand":"2026-10"}}}
    }));
    let t = teil(&p, "koerper/F1");
    assert_eq!(t.kennung(), "dach/D1");
    assert_eq!(t.fach.rolle, Rolle::Tragend);
    let (tan, cos) = (30_f64.to_radians().tan(), 30_f64.to_radians().cos());
    for q in &t.fach.kontur {
        nah(q[2], 6.3 + tan * q[1] - 0.15 / cos);
    }
    assert_eq!(gemeldet(&p, "dach/D1/gaube/G1").titel, "Gaube · Walmdach");
}
#[test]
fn freie_platten_und_doppelansatz() {
    let k = |id: &str, z: f64, d: f64, ring: Value| json!({"id":id,"label":format!("Platte {id}"),"kind":"slab","level":"1","z":z,"depth":d,"ring":ring,"cuts":[]});
    let p = plan(json!({"volumes":{"bodies":[
        k("Vordach",-0.1,0.15,rechteck(6.,0.,8.,3.)),
        k("Doppelt",-0.1,0.2,rechteck(4.,1.,5.,2.))
    ]}}));
    let t = teil(&p, "koerper/Vordach");
    assert_eq!(
        (t.art.as_str(), t.titel().as_str()),
        (koerper::PLATTE, "Platte Vordach")
    );
    nah(t.dicke, 0.15);
    nah(t.fach.kontur[0][2], 3.125);
    assert_eq!(t.fach.bereich.map(|b| (b[1] * 1e6).round()), Some(3.2e6));
    assert!(t.fach.annahmen.is_empty());
    assert_eq!(rolle_nach_regeln(&p, &t.token), Rolle::Offen);
    let d = teil(&p, "koerper/Doppelt");
    assert!(d.fach.annahmen[0].contains("Doppelansatz"));
}
#[test]
fn kellerkasten_mit_sohle_und_waenden() {
    let p = plan(
        json!({"volumes":{"bodies":[{"id":"K","label":"Keller","kind":"basement","level":null,"z":-2.6,"depth":0.25,"ring":rechteck(0.,0.,4.,4.),"cuts":[],"clear":2.0,"wall":0.24}]}}),
    );
    let s = teil(&p, "koerper/K");
    assert_eq!(s.titel(), "Keller · Sohle");
    nah(s.fach.kontur[0][2], -2.725);
    assert_eq!(p.teile_zu("koerper/K").count(), 5);
    let w = teil(&p, "koerper/K/wand/1");
    assert_eq!(w.art, koerper::KELLERWAND);
    nah(w.laenge(), 3.76);
    nah(w.dicke, 0.24);
    nah(w.hoehe, 2.);
    nah(w.fach.kontur[0][2], -2.725);
    nah(w.fach.kontur[2][2], -0.6);
}
#[test]
fn tragangaben_gehen_vor_und_ohne_bauteil_gemeldet() {
    let a = |tragend: bool| json!({"tragend":tragend,"quelle":"Bestandsstatik","stand":"Index b"});
    let p = plan(json!({"tragangaben":{"liste":{
        "item/1":a(false),
        "slab/1":a(true),
        "stuetze/99":a(true),
        "item/2":{"tragend":true,"quelle":" ","stand":"2026"}
    }}}));
    let w = teil(&p, "item/1");
    assert_eq!(w.fach.rolle, Rolle::Nichttragend);
    assert_eq!(rolle_nach_regeln(&p, "item/1"), Rolle::Nichttragend);
    assert_eq!(teil(&p, "slab/1").fach.rolle, Rolle::Tragend);
    // Eine Aussage ohne Quelle ist kein Beleg.
    assert_eq!(teil(&p, "item/2").fach.rolle, Rolle::Offen);
    gemeldet(&p, "item/2");
    assert!(gemeldet(&p, "stuetze/99").grund.contains("Bestandsstatik"));
    let u = p.uebergabe();
    let z = u.uebernommen.iter().find(|z| z.token == "item/1").unwrap();
    assert_eq!(z.tragend, Some(false));
    assert_eq!(z.beleg.as_deref(), Some("Bestandsstatik · Index b"));
}
#[test]
fn nicht_uebernommene_bauteile_mit_kennung_und_titel() {
    let u = uebergabe(
        &bild(json!({
            "tragwerk":{"stuetzen":{"1":{"id":1,"ebene":0,"fuss":{"x":1,"y":1},"querschnitt":{"form":"profil","reihe":"hea","nenn":500},"stoff":"ST","typ":"X"},"2":{"id":2}}},
            "volumes":{
                "bodies":[{"id":"X","label":"Rampe","kind":"slab","level":"fehlt","z":0,"depth":0.2,"ring":rechteck(8.,0.,9.,1.)}],
                "footings":{"items":[{"id":"F","label":"Achse A","form":"strip"}]},
                "turns":[{"id":"U","form":"U","host":"X"}]
            }
        })),
        &AtomicBool::new(false),
    )
    .unwrap();
    let v: Vec<_> = u
        .nicht_uebernommen
        .iter()
        .map(|m| (m.kennung.as_str(), m.titel.as_str()))
        .collect();
    assert_eq!(
        v,
        [
            ("koerper/X", "Rampe"),
            ("fundament/F", "Streifenfundament Achse A"),
            ("podesttreppe/U", "Podesttreppe 1"),
            ("stuetze/1", "Stütze S-01"),
            ("stuetze/2", "Stütze S-02"),
        ]
    );
    assert!(u.nicht_uebernommen.iter().all(|m| !m.grund.is_empty()));
    assert!(u.uebernommen.iter().any(|z| z.kennung == "slab/1"));
}
#[test]
fn holzbalkendecke_und_gewendelte_treppe_bleiben_offen() {
    let platte =
        |holz: Value| json!({"outline":rechteck(0.,0.,6.,5.),"slab":0.2,"finish":0.1,"holz":holz});
    let p = plan(json!({"house":{
        "levels":[{"clear":3.0,"plate":platte(Value::Null)},{"clear":3.0,"plate":platte(json!({"breite":0.1,"hoehe":0.2}))}],
        "stairs":[{"lower":0,"start":{"x":1,"y":1},"end":{"x":3,"y":3},"width":0.9,"rises":17,"covered":2,"margin":0.02,"art":{"form":"Viertel","knicke":[{"x":3,"y":1}]}}]
    }}));
    let t = teil(&p, "slab/1");
    assert!(t.fach.aussparungen.is_empty());
    assert!(t.fach.annahmen.iter().any(|a| a.contains("Holzbalken")));
    assert!(t.fach.annahmen.iter().any(|a| a.contains("Treppenöffnung")));
    assert!(!teil(&p, "stair/0").fach.annahmen.is_empty());
    assert!(teil(&p, "slab/0").fach.annahmen.is_empty());
}
#[test]
fn referenzhaus_behaelt_alle_bisherigen_teile() {
    let (neu, bisher) = (referenz(true), referenz(false));
    assert_eq!(bisher.teile.len(), 125);
    assert_eq!(neu.teile[..125], bisher.teile[..]);
    assert_eq!(neu.geschosse, bisher.geschosse);
    assert!(neu.meldungen.is_empty(), "{:?}", neu.meldungen);
    assert!(System::quelle(&neu).lasten.is_empty());
    let frei: Vec<_> = neu.teile[125..].iter().map(|t| t.titel()).collect();
    assert_eq!(
        frei,
        [
            "Bodenplatte Anbau",
            "Flachdach Anbau",
            "Satteldach Haupthaus · Fläche 1",
            "Satteldach Haupthaus · Fläche 2",
        ]
    );
    let grund: f64 = neu.teile[127..]
        .iter()
        .map(|t| {
            let r: Vec<super::Pt> = t
                .fach
                .kontur
                .iter()
                .map(|p| super::Pt { x: p[0], y: p[1] })
                .collect();
            super::flaechen::flaeche(&r).abs()
        })
        .sum();
    nah(grund, 100.36);
    for t in &neu.teile[125..] {
        assert!(t.frei() && t.fach.annahmen.is_empty());
        assert_eq!(rolle_nach_regeln(&neu, &t.token), Rolle::Offen);
    }
}
