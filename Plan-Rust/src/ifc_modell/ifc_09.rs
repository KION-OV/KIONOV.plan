//! IFC-09 · Export und Rücklesen in IFC4 und IFC4.3. Die Sollmaße sind in
//! Test/IFC-09/Schemata.md von Hand hergeleitet.
use super::*;
use crate::{
    ifc::global_id,
    ifc_check::{self, lesebericht::Lesebericht},
    ifc_schema::{
        pruefmodell::{bezug, modell, EINZEL, STREIFEN, UID},
        Schema,
    },
};

fn nah(a: f64, b: f64) {
    assert!((a - b).abs() < 0.00005, "{a} statt {b}")
}
fn volumen(body: &Body) -> f64 {
    let r = body.bounds.lo;
    body.tri
        .iter()
        .map(|&f| {
            let [a, b, c] = f.map(|p| sub(p, r));
            dot(a, cross(b, c)) / 6.
        })
        .sum::<f64>()
        .abs()
}
fn koerper<'a>(scene: &'a Scene, klasse: &str, key: &str) -> &'a Body {
    let guid = global_id(UID, klasse, key);
    let body = scene
        .bodies
        .iter()
        .find(|b| b.info.guid == guid)
        .unwrap_or_else(|| panic!("{klasse} {key} fehlt"));
    assert_eq!(body.info.class, format!("IFC{klasse}"));
    body
}
fn grenzen(body: &Body, lo: V, hi: V) {
    for k in 0..3 {
        nah(body.bounds.lo[k], lo[k]);
        nah(body.bounds.hi[k], hi[k]);
    }
}

#[test]
fn masse_bleiben_in_beiden_schemata_erhalten() {
    let (doc, book, meta) = modell();
    for schema in Schema::ALLE {
        let (text, inv) = ifc_check::checked_schema(&doc, &book, &meta, schema).unwrap();
        assert_eq!(inv.schema, schema.kennung());
        let scene = decode(text.into_bytes(), &AtomicBool::new(false)).unwrap();
        assert_eq!(scene.skipped, 0, "{:?}", scene.misses);
        assert!(scene.suspect.is_none(), "{:?}", scene.suspect);
        assert_eq!(scene.unit.label, "m");
        // 4 Wände, Fenster, 2 Platten, Bodenaufbau, 2 Fundamente, Raum, 3 Technik.
        assert_eq!(scene.bodies.len(), 14);

        let wand = koerper(&scene, "WALL", "item/1");
        assert_eq!(wand.openings, 1);
        grenzen(wand, [0., -0.18, 0.], [6., 0.18, 2.5]);
        nah(volumen(wand), (6. * 2.5 - 1.2 * 1.2) * 0.36);
        let ost = koerper(&scene, "WALL", "item/2");
        assert_eq!(ost.openings, 0);
        grenzen(ost, [5.82, -4., 0.], [6.18, 0., 2.5]);
        nah(volumen(ost), 4. * 2.5 * 0.36);

        // Rahmen 82 mm tief, 155 mm hinter der Außenfläche, Fuge 12 mm.
        let fenster = koerper(&scene, "WINDOW", "item/5");
        grenzen(fenster, [2.012, -0.057, 0.912], [3.188, 0.025, 2.088]);

        let boden = koerper(&scene, "SLAB", "slab/0");
        grenzen(boden, [0., -4., -0.33], [6., 0., -0.11]);
        nah(volumen(boden), 24. * 0.22);
        let belag = koerper(&scene, "COVERING", "floor/0");
        grenzen(belag, [0., -4., -0.11], [6., 0., 0.]);
        let dach = koerper(&scene, "SLAB", "roof-slab");
        grenzen(dach, [0., -4., 2.5], [6., 0., 2.7]);
        nah(volumen(dach), 24. * 0.2);

        let streifen = koerper(&scene, "FOOTING", &format!("footing/{STREIFEN}"));
        grenzen(streifen, [0., -0.325, -0.83], [6., 0.325, -0.33]);
        nah(volumen(streifen), 6. * 0.65 * 0.5);
        let einzel = koerper(&scene, "FOOTING", &format!("footing/{EINZEL}"));
        grenzen(einzel, [2.4, -2.5, -0.83], [3.6, -1.5, -0.33]);
        nah(volumen(einzel), 1. * 1.2 * 0.5);

        let kanal = koerper(&scene, "DUCTSEGMENT", "net/3");
        grenzen(kanal, [1., -1.1, 2.15], [4., -0.9, 2.25]);
        nah(volumen(kanal), 3. * 0.2 * 0.1);
        let auslass = koerper(&scene, "AIRTERMINAL", "net/2");
        grenzen(auslass, [3.85, -1.15, 2.175], [4.15, -0.85, 2.225]);

        let raum = scene
            .bodies
            .iter()
            .find(|b| b.info.class == "IFCSPACE")
            .unwrap();
        grenzen(raum, [0.18, -3.82, 0.], [5.82, -0.18, 2.5]);
        nah(volumen(raum), 5.64 * 3.64 * 2.5);
    }
}

#[test]
fn zuordnung_und_kennungen_sind_in_beiden_schemata_gleich() {
    let (doc, book, meta) = modell();
    let [a, b] = Schema::ALLE.map(|schema| {
        let (text, inv) = ifc_check::checked_schema(&doc, &book, &meta, schema).unwrap();
        let bericht = Lesebericht::lesen(text.as_bytes());
        assert!(
            bericht.nicht_unterstuetzt.is_empty(),
            "{:?}",
            bericht.nicht_unterstuetzt
        );
        // Eine Öffnung in Wand 1, gefüllt mit einem Fenster.
        assert_eq!(bericht.gebunden.len(), 1);
        assert_eq!(bericht.gebunden[0].2.len(), 1);
        assert!(bericht
            .hierarchie
            .iter()
            .all(|l| !l.contains("Ohne Zuordnung")));
        for (klasse, n) in [
            ("IFCSITE", 1),
            ("IFCBUILDING", 1),
            ("IFCBUILDINGSTOREY", 1),
            ("IFCWALL", 4),
            ("IFCWINDOW", 1),
            ("IFCOPENINGELEMENT", 1),
            ("IFCSLAB", 2),
            ("IFCROOF", 1),
            ("IFCCOVERING", 1),
            ("IFCFOOTING", 2),
            ("IFCSPACE", 1),
            ("IFCDUCTSEGMENT", 1),
            ("IFCBUILDINGELEMENTPROXY", 1),
            ("IFCAIRTERMINAL", 1),
            ("IFCRELVOIDSELEMENT", 1),
            ("IFCRELFILLSELEMENT", 1),
        ] {
            assert_eq!(
                inv.kinds.get(klasse),
                Some(&n),
                "{} {klasse}",
                schema.titel()
            );
        }
        (inv, bericht.austausch)
    });
    // Gleiche GlobalId und Klasse für jedes Bauteil, jeden Typ und jede Beziehung.
    assert_eq!(ifc_check::compare(&a.0, &b.0), (a.0.objects.len(), 0, 0));
    let (a, b) = (a.1, b.1);
    assert_eq!(a.guids, b.guids);
    assert_eq!(a.typen, b.typen);
    assert_eq!(a.geschosse, b.geschosse);
    assert_eq!(a.systeme, b.systeme);

    let ids = |klasse: &str, keys: &[&str]| -> std::collections::BTreeSet<String> {
        keys.iter().map(|k| global_id(UID, klasse, k)).collect()
    };
    assert_eq!(a.typen.len(), 1);
    assert_eq!(a.typen[0].klasse, "IFCWALLTYPE");
    assert_eq!(a.typen[0].name, "Außenwand 36");
    assert_eq!(a.typen[0].guid, global_id(UID, "WALLTYPE", "wall-type/1"));
    assert_eq!(
        a.typen[0].bauteile,
        ids("WALL", &["item/1", "item/2", "item/3", "item/4"])
    );
    // 4 Wände, Fenster, Rohplatte, Bodenaufbau, Dach, 2 Fundamente, 3 Technik.
    let geschoss = &a.geschosse[&global_id(UID, "BUILDINGSTOREY", "storey/0")];
    assert_eq!(geschoss.len(), 13);
    assert!(geschoss.is_superset(&ids("WINDOW", &["item/5"])));
    assert!(geschoss.is_superset(&ids("FOOTING", &["footing/SF-1", "footing/EF-1"])));
    assert!(geschoss.is_superset(&ids("DUCTSEGMENT", &["net/3"])));
    assert_eq!(a.systeme.len(), 1);
    assert_eq!(a.systeme.values().next().unwrap().len(), 3);
}

#[test]
fn lokale_abweichung_loest_den_typbezug_und_wird_genannt() {
    use crate::ifc_schema::inhalt::auslassungen;
    let (doc, mut book, meta) = modell();
    assert!(auslassungen(&doc, &book, Schema::Ifc4).is_empty());
    let mut typen = serde_json::to_value(&book.types).unwrap();
    typen["links"]["4"]["local"] = 1.into();
    book.types = serde_json::from_value(typen).unwrap();
    for schema in Schema::ALLE {
        let (text, _) = ifc_check::checked_schema(&doc, &book, &meta, schema).unwrap();
        let bericht = Lesebericht::lesen(text.as_bytes());
        assert_eq!(bericht.austausch.typen[0].bauteile.len(), 3);
        let liste = auslassungen(&doc, &book, schema);
        assert_eq!(liste.len(), 1, "{liste:?}");
        assert_eq!(liste[0].titel, "Wände mit lokaler Abweichung vom Typ");
        assert_eq!(liste[0].anzahl, 1);
    }
}

#[test]
fn georeferenz_mit_und_ohne_kartenfaktor() {
    use crate::ifc_schema::{austausch::ERSATZ, inhalt::auslassungen};
    let (doc, mut book, meta) = modell();
    let (cos, sin) = (0.75_f64.sqrt(), 0.5);
    for (faktor, klassen) in [
        (1., ["IFCMAPCONVERSION"; 2]),
        (0.9996, [ERSATZ, "IFCMAPCONVERSIONSCALED"]),
    ] {
        book.coordinates = Some(bezug(faktor));
        for schema in Schema::ALLE {
            let (text, _) = ifc_check::checked_schema(&doc, &book, &meta, schema).unwrap();
            let a = Lesebericht::lesen(text.as_bytes()).austausch;
            assert_eq!(a.bezuege.len(), 1);
            let k = &a.bezuege[0];
            assert_eq!(k.klasse, klassen[schema.spalte()]);
            assert_eq!(k.crs, "EPSG:25832");
            assert_eq!(k.hoehenbezug, "DHHN2016");
            // Der Planpunkt (1 | 2) liegt in IFC bei (1 | −2).
            let [e, n, h] = k.abbilden([1., -2., 0.]);
            nah(e, 600_000.);
            nah(n, 5_200_000.);
            nah(h, 250.);
            // 10 m weiter auf der X-Achse und 3 m höher. Z behält sein Maß.
            let [e, n, h] = k.abbilden([11., -2., 3.]);
            nah(e, 600_000. + faktor * 10. * cos);
            nah(n, 5_200_000. + faktor * 10. * sin);
            nah(h, 253.);
            nah(k.winkel(), 30.);
            // 30° Drehung und −2° Nordabweichung ergeben 28° von der Y-Achse.
            let [x, y] = a.nord.unwrap();
            nah(x.atan2(y).to_degrees(), 28.);
            let gemeldet = auslassungen(&doc, &book, schema)
                .iter()
                .any(|l| l.titel.starts_with("Horizontaler Kartenfaktor"));
            assert_eq!(gemeldet, faktor != 1. && schema == Schema::Ifc4);
        }
    }
    book.coordinates = None;
    let (text, _) = ifc_check::checked_schema(&doc, &book, &meta, Schema::Ifc4x3).unwrap();
    let a = Lesebericht::lesen(text.as_bytes()).austausch;
    assert!(a.bezuege.is_empty() && a.nord.is_none());
    assert!(a.abschnitte()[0].1[0].starts_with("Kein Kartenbezug"));
}

/// Schreibt die Dateien für die Gegenprüfung mit einem dritten Werkzeug.
/// Aufruf und Ablauf stehen in Test/IFC-09/Schemata.md.
#[test]
#[ignore = "schreibt Dateien in den Ordner aus KIONOV_IFC09_ZIEL"]
fn pruefdateien_schreiben() {
    let ziel = std::path::PathBuf::from(
        std::env::var("KIONOV_IFC09_ZIEL").expect("KIONOV_IFC09_ZIEL nennt keinen Ordner"),
    );
    let (doc, mut book, meta) = modell();
    for (tag, faktor) in [("Faktor-1", 1.), ("Faktor-0,9996", 0.9996)] {
        book.coordinates = Some(bezug(faktor));
        for schema in Schema::ALLE {
            let (text, _) = ifc_check::checked_schema(&doc, &book, &meta, schema).unwrap();
            let name = format!("Pruefhaus-{}-{tag}.ifc", schema.kennung());
            std::fs::write(ziel.join(name), text).unwrap();
        }
    }
}
