use super::*;
use crate::{
    app::{Job, ResponsePlan},
    ausschnitt as scope,
};
use std::sync::mpsc;
fn fresh() -> (Context, Plan) {
    let c = Context::default();
    let mut p = Plan::new(&c);
    let (d, b) = Size::new("klein").unwrap().build().unwrap();
    p.load_project(d, b, "Büropark");
    (c, p)
}
fn pending(p: &mut Plan, id: u32, focus: bool) {
    let (tx, rx) = mpsc::channel();
    let small = scope::scope(&p.doc, id);
    let ops = scope::expand(
        &p.doc,
        &small,
        &[Op::Move {
            id,
            dx: 0.125,
            dy: 0.,
        }],
    )
    .unwrap();
    p.job = Some(Job {
        context: Some(
            scope::Snapshot::capture(p, Some(id), focus, "Verschiebe die Öffnung").unwrap(),
        ),
        linked: p.linked,
        rx,
        base: p.doc.clone(),
        request: "Verschiebe die Öffnung".into(),
        since: Instant::now(),
        source: Some(id),
    });
    tx.send(Ok(ResponsePlan::Drawing(ops))).unwrap();
}
#[test]
fn direktbefehl_kein_modell_kein_falsches_ziel_keine_vorzeitige_aenderung() {
    let (c, mut p) = fresh();
    let before = p.record();
    p.select(Some(4));
    for wrong in [
        "Verschiebe diese Tür um 12 cm nach rechts.",
        "Verschiebe um 2 cm nach oben",
        "Sposta 7 m a destra",
        "Sposta 5 a destra",
    ] {
        p.prompt = wrong.to_owned();
        p.start_ai(&c);
        assert!(
            p.proposal.is_none() && p.job.is_none() && p.server.is_none(),
            "{wrong}"
        );
        assert_eq!(p.doc, before.doc);
    }
    p.prompt = "Sposta questa finestra di 125 mm a destra.".into();
    p.start_ai(&c);
    let proposal = p.proposal.as_ref().unwrap();
    assert!(proposal
        .scope_info
        .as_ref()
        .unwrap()
        .contains("Direktbefehl"));
    let target = proposal.next.clone();
    assert_ne!(target, before.doc);
    assert_eq!(p.doc, before.doc);
    p.resolve(true);
    assert_eq!(p.doc, target);
    p.history(false);
    assert_eq!(p.doc, before.doc);
    assert_eq!(p.book, before.book);
}
#[test]
fn parallele_eingaben_bleiben_getrennt_korrigierbar() {
    let (c, mut p) = fresh();
    let first = p.record();
    pending(&mut p, 4, true);
    assert!(p.execute(&[Op::Move {
        id: 11,
        dx: -0.10,
        dy: 0.
    }]));
    let manual = p.record();
    p.poll(&c);
    assert_eq!(p.doc, manual.doc);
    assert!(p
        .proposal
        .as_ref()
        .unwrap()
        .scope_info
        .as_ref()
        .unwrap()
        .contains("Parallel"));
    p.resolve(true);
    let both = p.record();
    assert_eq!(
        p.doc,
        kern::apply(
            &manual.doc,
            &[Op::Move {
                id: 4,
                dx: 0.125,
                dy: 0.
            }]
        )
        .unwrap()
    );
    p.history(false);
    assert_eq!(p.doc, manual.doc);
    p.history(false);
    assert_eq!(p.doc, first.doc);
    assert_eq!(p.book, first.book);
    p.history(true);
    p.history(true);
    assert_eq!(p.doc, both.doc);
    assert_eq!(p.book, both.book);
}
#[test]
fn keine_uebertragung_auf_geaenderte_wand_neue_identitaet_anderes_geschoss_oder_umgebung() {
    for case in 0..5 {
        let (c, mut p) = fresh();
        pending(&mut p, 4, case != 4);
        match case {
            0 => assert!(p.execute(&[Op::Move {
                id: 4,
                dx: 0.075,
                dy: 0.
            }])),
            1 => {
                let mut wall = p.doc.items[0].clone();
                wall.thick = 0.25;
                assert!(p.execute(&[Op::Set { item: wall }]))
            }
            2 => {
                let item = p.doc.items[3].clone();
                assert!(p.execute(&[Op::Delete { id: 4 }]));
                assert!(p.execute(&[Op::Add { item }]));
            }
            3 => {
                p.book.meta.uid.push('x');
            }
            _ => assert!(p.execute(&[Op::Move {
                id: 11,
                dx: 0.075,
                dy: 0.
            }])),
        }
        let manual = p.record();
        p.poll(&c);
        assert!(p.proposal.is_none(), "Fall {case}");
        assert_eq!(p.doc, manual.doc);
        assert_eq!(p.book, manual.book);
    }
}
#[test]
fn lichte_flaechen_aller_vier_groessen_gegen_rechteckrechnung() {
    for name in ["klein", "mittel", "gross", "xxl"] {
        let size = Size::new(name).unwrap();
        let (d, _) = size.build().unwrap();
        let rooms = crate::raeume::erkennen(&d);
        assert_eq!(rooms.len(), size.rooms());
        assert_eq!(d.items.len(), size.per_level());
        assert!(rooms.iter().all(|r| r.innen));
        assert!((rooms.iter().map(|r| r.flaeche).sum::<f64>() - size.net()).abs() < 1e-5);
    }
}
#[test]
fn bueropark_ifc_mit_echter_inventur() {
    if std::env::var("KIONOV_CAMPUS_IFC").as_deref() != Ok("1") {
        return;
    }
    let size = Size::new("mittel").unwrap();
    let (d, b) = size.build().unwrap();
    let t = Instant::now();
    let (s, inventory) = crate::ifc_check::checked(&d, &b, &b.meta).unwrap();
    let counts = json!({"zeit_ms":t.elapsed().as_millis(),"quelle_objekte":size.per_level()*size.floors,"bytes":s.len(),"step":inventory.n,"produkte":inventory.objects.len(),"klassen":inventory.kinds});
    std::fs::create_dir_all(root()).unwrap();
    std::fs::write(
        root().join("IFC.json"),
        serde_json::to_string_pretty(&counts).unwrap(),
    )
    .unwrap();
    std::fs::write(root().join("Bueropark-mittel.ifc"), s).unwrap();
    let n = size.bays * 2 * size.wings * size.floors;
    for (name, expected) in [
        ("IFCWINDOW", n),
        ("IFCDOOR", n),
        ("IFCSPACE", size.rooms() * size.floors),
        ("IFCLIGHTFIXTURE", n),
        ("IFCAIRTERMINAL", n),
    ] {
        assert_eq!(inventory.kinds.get(name), Some(&expected), "{name}")
    }
}
