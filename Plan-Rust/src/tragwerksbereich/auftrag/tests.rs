//! STR-18 · Änderungsauftrag am Entwurf, ohne Oberfläche. Nur synthetische
//! Werte, keine Bemessung. Bericht: Plan-Rust/Test/STR-18/Bemessungslauf.md
use super::*;
use crate::kern::Pt;
use crate::stuetze::{Kante, Stuetze, Traeger};
use crate::tragangaben;
use crate::tragwerkslauf::tests::referenzhaus;

/// Innenwand im Keller, 120 mm. Das Erdgeschoss ist aktiv.
const WAND: u32 = 84;

fn auftrag(masse: Vec<Modellmass>, fundamente: Vec<Modellfundament>) -> Modellauftrag {
    Modellauftrag {
        kennung: "Test".into(),
        person: "Softwaretest".into(),
        masse,
        fundamente,
    }
}
fn mass(bauteil: impl Into<String>, wert: Modellwert) -> Modellmass {
    Modellmass {
        bauteil: bauteil.into(),
        text: "Synthetisches Maß".into(),
        wert: Some(wert),
    }
}
/// 1,20 × 1,20 × 0,50 m genau unter der untersten Platte des Referenzhauses.
fn fundament() -> Modellfundament {
    Modellfundament {
        bauteil: "stuetze/1".into(),
        kennung: "stuetze/1 · Fundament".into(),
        text: "Synthetisches Fundament".into(),
        art: "Einzelfundament".into(),
        masse_m: [1.2, 1.2, 0.5],
        sohlenmitte_m: [4., 5.5, -3.71],
        winkel_grad: 0.,
        bisher_m: None,
    }
}
fn bezug(base: Base) -> Auswahl {
    Auswahl {
        ohne: BTreeSet::new(),
        bezug: BTreeMap::from([(fundament().kennung, base)]),
    }
}
fn wand(doc: &Doc, book: &Book, id: u32) -> f64 {
    let h = book.house.as_ref().unwrap();
    (0..h.levels.len())
        .find_map(|i| h.doc(doc, i).items.iter().find(|w| w.id == id))
        .unwrap()
        .thick
}
fn fehler(doc: &Doc, book: &Book, a: &Modellauftrag, w: &Auswahl) -> String {
    match entwerfen(doc, book, a, w) {
        Ok(_) => panic!("Der Auftrag müsste scheitern"),
        Err(x) => x,
    }
}

#[test]
fn wand_und_platte_in_anderen_geschossen() {
    let (doc, book) = referenzhaus();
    let haus = book.house.as_ref().unwrap();
    let decke = book.identity.key("slab/2");
    let a = auftrag(
        vec![
            mass(
                tragangaben::wand(&book, WAND),
                Modellwert::Dicke([0.12, 0.15]),
            ),
            mass(decke.clone(), Modellwert::Dicke([0.22, 0.24])),
        ],
        vec![],
    );
    let e = entwerfen(&doc, &book, &a, &Auswahl::default()).unwrap();
    assert_eq!(e.zeilen.len(), 2);
    assert!((wand(&e.doc, &e.book, WAND) - 0.15).abs() < 1e-9);
    let neu = e.book.house.as_ref().unwrap();
    assert_eq!(neu.active, haus.active);
    assert_eq!(neu.levels[2].plate.slab, 0.24);
    assert_eq!(neu.levels[1].plate.slab, haus.levels[1].plate.slab);
    // Lichte Höhen bleiben, das Geschoss darüber steigt um 2 cm.
    assert_eq!(neu.levels[1].clear, haus.levels[1].clear);
    assert!((neu.z(2) - haus.z(2) - 0.02).abs() < 1e-9);
    assert!(!e.folgen.is_empty());
    assert_eq!(e.doc.items.len(), doc.items.len());

    // Abgewählte Maße bleiben, wie sie sind.
    let w = Auswahl {
        ohne: BTreeSet::from([1]),
        ..Auswahl::default()
    };
    let e = entwerfen(&doc, &book, &a, &w).unwrap();
    assert_eq!(e.book.house.as_ref().unwrap().levels[2].plate.slab, 0.22);

    // 400 mm liegen außerhalb dessen, was PLAN als Platte zeichnet.
    let a = auftrag(vec![mass(decke, Modellwert::Dicke([0.22, 0.4]))], vec![]);
    assert!(fehler(&doc, &book, &a, &Auswahl::default()).contains("350 mm"));
}

#[test]
fn veraltete_und_unklare_masse_werden_nicht_geraten() {
    let (doc, mut book) = referenzhaus();
    let key = tragangaben::wand(&book, WAND);
    let ein = |m: Modellmass| auftrag(vec![m], vec![]);
    let alle = Auswahl::default();
    let a = ein(mass(key.clone(), Modellwert::Dicke([0.2, 0.24])));
    assert!(fehler(&doc, &book, &a, &alle).contains("Im Modell stehen 120 mm"));
    let a = ein(Modellmass {
        wert: None,
        ..mass(key.clone(), Modellwert::Dicke([0.12, 0.15]))
    });
    assert!(fehler(&doc, &book, &a, &alle).contains("nicht eindeutig"));
    let a = ein(mass("wand/unbekannt", Modellwert::Dicke([0.12, 0.15])));
    assert!(fehler(&doc, &book, &a, &alle).contains("kein eigenes Bauteil"));

    // Eine Wand mit Schichten ändert ihre Dicke nur über den Aufbau.
    let spec = crate::detail::Spec::for_wall(120.);
    book.walls.insert(WAND, spec);
    let a = ein(mass(key, Modellwert::Dicke([0.12, 0.15])));
    assert!(fehler(&doc, &book, &a, &alle).contains("Wandaufbau"));
    // Der Dialog wählt sie deshalb gar nicht erst aus.
    let v = Vorschau::neu(&doc, &book, 1, a, alle);
    assert!(v.sperren[0].is_some() && v.auswahl.ohne.contains(&0));
    assert!(v.entwurf.is_err());
}

#[test]
fn staebe_folgen_drehung_und_profilnamen() {
    let (_, mut book) = referenzhaus();
    let stuetze = |id, drehung, querschnitt| Stuetze {
        id,
        ebene: 0,
        fuss: Pt::new(2. + id as f64, 6.),
        querschnitt,
        drehung,
        unten: Kante::GESCHOSS,
        oben: Kante::DECKE,
        stoff: "B".into(),
        typ: String::new(),
    };
    let rechteck = Querschnitt::Rechteck {
        breite: 0.2,
        tiefe: 0.3,
    };
    let heb = Querschnitt::Profil {
        reihe: Profilreihe::Heb,
        nenn: 200,
    };
    for s in [
        stuetze(1, 0., rechteck.clone()),
        stuetze(2, 90., rechteck.clone()),
        stuetze(3, 90., heb.clone()),
    ] {
        book.tragwerk.stuetzen.insert(s.id, s);
    }
    book.tragwerk.traeger.insert(
        1,
        Traeger {
            id: 1,
            ebene: 0,
            a: Pt::new(1., 7.),
            b: Pt::new(5., 7.),
            querschnitt: rechteck,
            unter_decke: 0.,
            stoff: "B".into(),
            typ: String::new(),
            von: None,
            bis: None,
        },
    );
    // Ohne Drehung ist die Breite im Tragwerk die Tiefe in PLAN.
    stab_setzen(
        &mut book,
        Teil::Stuetze(1),
        &Modellwert::Breite([0.3, 0.35]),
    )
    .unwrap();
    stab_setzen(
        &mut book,
        Teil::Stuetze(2),
        &Modellwert::Breite([0.2, 0.25]),
    )
    .unwrap();
    stab_setzen(&mut book, Teil::Traeger(1), &Modellwert::Hoehe([0.3, 0.4])).unwrap();
    let q = |id| {
        let q = &book.tragwerk.stuetzen[&id].querschnitt;
        (q.breite(), q.tiefe())
    };
    assert_eq!((q(1), q(2)), ((0.2, 0.35), (0.25, 0.3)));
    let t = &book.tragwerk.traeger[&1].querschnitt;
    assert_eq!((t.breite(), t.tiefe()), (0.2, 0.4));

    // Beide Schreibweisen meinen dasselbe Profil.
    assert_eq!(profil("HE 200 B").unwrap(), heb);
    assert!(profil("IPE 300").is_err() && profil("HEB 220").is_err());
    let wert = |alt: &str| Modellwert::Profil([alt.into(), "HE 240 B".into()]);
    assert!(stab_setzen(&mut book, Teil::Stuetze(3), &wert("HEA 200")).is_err());
    stab_setzen(&mut book, Teil::Stuetze(3), &wert("HEB 200")).unwrap();
    assert_eq!(book.tragwerk.stuetzen[&3].querschnitt.text(), "HEB 240");
}

#[test]
fn fundament_unter_der_platte_anlegen_und_wiederfinden() {
    let (doc, book) = referenzhaus();
    let a = auftrag(vec![], vec![fundament()]);
    assert!(vorhandene(&book, &a).is_empty());
    // Ohne Höhenbezug entsteht nichts.
    assert!(fehler(&doc, &book, &a, &Auswahl::default()).contains("Höhenbezug"));
    let platte = Base::floor(&book, 0);
    let e = entwerfen(&doc, &book, &a, &bezug(platte.clone())).unwrap();
    let f = &e.book.volumes.footings.items[0];
    assert_eq!((f.form, f.width, f.depth), (Form::Pad, 1.2, 0.5));
    assert!(f.drop.abs() < 1e-9);
    assert!(f.center().dist(Pt::new(4., 5.5)) < 1e-9);
    assert!(e.book.volumes.footings.is_base(&platte));
    assert_eq!(
        vorhandene(&e.book, &a),
        BTreeSet::from([fundament().kennung])
    );

    // Neue Maße ändern dasselbe Fundament, statt ein zweites anzulegen.
    let groesser = auftrag(
        vec![],
        vec![Modellfundament {
            masse_m: [1.5, 1.2, 0.6],
            sohlenmitte_m: [4., 5.5, -3.81],
            winkel_grad: 90.,
            bisher_m: Some([1.2, 1.2, 0.5]),
            ..fundament()
        }],
    );
    assert!(vorhandene(&e.book, &groesser).is_empty());
    let n = entwerfen(&e.doc, &e.book, &groesser, &bezug(platte.clone())).unwrap();
    let g = &n.book.volumes.footings.items;
    assert_eq!((g.len(), &g[0].id, g[0].depth), (1, &f.id, 0.6));
    assert!((g[0].length() - 1.5).abs() < 1e-9 && g[0].tangent().y.abs() > 0.999);
    assert_eq!(vorhandene(&n.book, &groesser).len(), 1);

    // Ein zweites Fundament an derselben Stelle scheitert an der Prüfung.
    let doppelt = auftrag(
        vec![],
        vec![Modellfundament {
            sohlenmitte_m: [4.5, 5.5, -3.71],
            ..fundament()
        }],
    );
    let x = fehler(&e.doc, &e.book, &doppelt, &bezug(platte.clone()));
    assert!(x.contains("überschneiden sich"), "{x}");
    // Der Höhenbezug darf nicht unter der Oberkante liegen.
    let hoch = auftrag(
        vec![],
        vec![Modellfundament {
            sohlenmitte_m: [4., 5.5, -3.5],
            ..fundament()
        }],
    );
    let x = fehler(&doc, &book, &hoch, &bezug(platte));
    assert!(x.contains("0,210 m über"), "{x}");
}
