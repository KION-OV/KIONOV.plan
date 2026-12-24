use super::*;
const A: &str = include_str!("../../Test/IFC-02/01-Raum-m.ifc");
const B: &str = include_str!("../../Test/IFC-02/03-Raum-mm-gedreht.ifc");
fn load(bytes: &str) -> Model {
    modell::read(bytes.as_bytes().to_vec(), &AtomicBool::new(false)).unwrap()
}
fn item(rows: &[Row], n: u32) -> &Row {
    rows.iter().find(|r| r.guid == format!("{n:022}")).unwrap()
}
fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 0.00005, "{a} statt {b}")
}
#[test]
fn fingerprint_standardvektoren() {
    assert_eq!(
        fingerabdruck::sha256(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    assert_eq!(
        fingerabdruck::sha256(b""),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
}
#[test]
fn zwei_bezugspunkte_kontrolle_bleibt_unabhaengig() {
    let mut t = sample_alignment();
    t.register().unwrap();
    close(t.north_deg, -36.86989765);
    close(t.residual(0), 0.);
    close(t.residual(1), 0.);
    close(t.residual(2), 0.005);
    let result = t.map([14.8, 23.6, 2.1]);
    close(result[0], 6.);
    close(result[1], 0.);
    close(result[2], 2.1);
    t.project[2] = [20., 1., 45.];
    t.project[0][2] = 1.25;
    t.register().unwrap();
    close(t.map([14.8, 23.6, 2.1])[2], 3.35);
    close(t.north_deg, -36.86989765);
    t.local[1] = t.local[0];
    let old = t.clone();
    assert!(t.register().is_err());
    assert_eq!(t, old);
}
#[test]
fn dateien_mit_unterschiedlichem_ursprung_und_einheiten() {
    let a = load(A);
    let b = load(B);
    assert_ne!(a.fingerprint, b.fingerprint);
    assert_eq!(a.unit, "m");
    assert_eq!(b.unit, "mm");
    let mut settings = References::default();
    assert!(item(&compare(&a, &b, &settings), 37).flags & LOCATION != 0);
    let mut alignment = sample_alignment();
    alignment.register().unwrap();
    settings.sources[1] = Some(Source {
        path: "Test B.ifc".into(),
        fingerprint: b.fingerprint.clone(),
        unit: b.unit.clone(),
        alignment,
    });
    let rows = compare(&a, &b, &settings);
    for n in [27, 37, 47, 57, 67, 87, 97] {
        let r = item(&rows, n);
        assert_eq!(r.flags, 0, "{n} · {:?}", r.info);
    }
}
#[test]
fn lage_form_typ_und_eigenschaft_unabhaengig() {
    let mut e = Editor::default();
    e.sample().unwrap();
    let wall = item(&e.rows, 37);
    assert_eq!(wall.flags, LOCATION);
    close(norm(wall.delta), 0.08);
    let other = item(&e.rows, 47);
    assert_eq!(other.flags, FORM | TYPE | PROPS, "{:?}", other.info);
    assert_eq!(item(&e.rows, 57).flags, GONE);
    assert_eq!(item(&e.rows, 157).flags, NEW);
    e.settings.properties.clear();
    e.refresh();
    assert_eq!(item(&e.rows, 47).flags, FORM | TYPE);
    e.settings.tolerance_mm = 81.;
    e.refresh();
    assert_eq!(item(&e.rows, 37).flags, 0);
}
#[test]
fn reihenfolge_rundung_und_sprachwechsel_bleiben_unauffaellig() {
    let text = A
        .replace("Nordwand", "North wall")
        .replace("(3.,3.9,0.)", "(3.,3.9002,0.)");
    let mut lines = text.lines().collect::<Vec<_>>();
    let a = lines.iter().position(|l| l.starts_with("#30=")).unwrap();
    let b = lines.iter().position(|l| l.starts_with("#33=")).unwrap();
    lines.swap(a, b);
    let old = load(A);
    let new = load(&lines.join("\n"));
    let mut settings = References::default();
    let rows = compare(&old, &new, &settings);
    assert!(rows.iter().all(|r| r.flags == 0));
    settings.tolerance_mm = 0.1;
    assert_eq!(item(&compare(&old, &new, &settings), 37).flags, LOCATION);
}
#[test]
fn alte_datei_fehlt_das_projekt_bleibt_nutzbar() {
    let ctx = Context::default();
    let mut p = Plan::new(&ctx);
    let d = p.doc.clone();
    p.sample_references();
    let mut e = std::mem::take(&mut p.references);
    assert!(e.demo && !e.pending());
    e.demo = false;
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/Test/IFC-02/nicht-vorhanden-03.ifc"
    );
    e.settings.sources[1].as_mut().unwrap().path = path.into();
    assert!(e.pending());
    assert!(load_path(path, &AtomicBool::new(false)).is_err());
    assert!(load_path(r"\\extern\modell.ifc", &AtomicBool::new(false)).is_err());
    p.finish_references(&e).unwrap();
    assert_eq!(p.doc, d);
    let data = crate::detail::encode(&p.doc, &p.book);
    let (doc, book) = crate::detail::decode(data.as_bytes()).unwrap();
    assert_eq!(doc, d);
    assert_eq!(book.references, e.settings);
    p.history(false);
    assert_eq!(p.doc, d);
    assert!(p.book.references.is_empty());
}
#[test]
fn auswahl_in_plan_und_3d_fuer_neu_entfallen_und_geaendert() {
    let ctx = Context::default();
    let mut p = Plan::new(&ctx);
    p.sample_references();
    for flat in [false, true] {
        for (f, n) in [(NEW, 157), (GONE, 57), (LOCATION, 37), (FORM, 47)] {
            p.references.view.filter = f;
            p.references.view.solo = true;
            p.references.view.flat = flat;
            p.references.selection = format!("{n:022}");
            for frame in 0..3 {
                let _ = ctx.run(
                    RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1024., 620.))),
                        focused: true,
                        time: Some((frame as f64 + 1.) / 30.),
                        ..Default::default()
                    },
                    |c| p.references_ui(c),
                );
            }
            let image = p.references.image.as_ref().unwrap();
            assert!(!image.ids.is_empty(), "{n} fehlt");
            assert!(image.ids.iter().all(|i| i == &p.references.selection));
            assert!(image.pixels.iter().any(|&v| (v as usize) < image.ids.len()));
        }
    }
}
#[test]
fn fehlerhafte_datei_oder_doppelte_id_wird_abgewiesen() {
    let bad = include_bytes!("../../Test/IFC-02/05-ID-doppelt.ifc");
    assert!(modell::read(bad.to_vec(), &AtomicBool::new(false)).is_err());
    let mut e = Editor::default();
    e.sample().unwrap();
    e.settings.sources[1].as_mut().unwrap().alignment.north_deg = f64::NAN;
    assert!(e.settings.validate().is_err());
}
fn import(p: &Plan, source: &str, n: u32) -> Editor {
    let m = load(source);
    let mut settings = p.book.references.clone();
    settings.sources[0] = Some(Source {
        path: "Synthetisch.ifc".into(),
        fingerprint: m.fingerprint.clone(),
        unit: m.unit.clone(),
        alignment: Alignment::default(),
    });
    let guid = format!("{n:022}");
    Editor {
        open: true,
        settings,
        base: Some((p.doc.clone(), p.book.clone())),
        models: [Some(m), None],
        selection: guid.clone(),
        slot: 0,
        tab: 3,
        transfer: Some(uebernahme::Choice {
            guid,
            slot: 0,
            keep: false,
        }),
        ..Default::default()
    }
}
#[test]
fn wand_mit_fenster_ein_schritt_erneute_uebernahme_und_lokale_ausnahme() {
    let mut p = Plan::new(&Context::default());
    p.replace(Doc::default(), "IFC-05");
    let e = import(&p, A, 27);
    p.finish_references(&e).unwrap();
    let (w, o) = (&p.doc.items[0], &p.doc.items[1]);
    assert_eq!(w.kind, crate::kern::Kind::Wall);
    assert_eq!(o.kind, crate::kern::Kind::Window);
    assert_eq!(o.host, w.id);
    close(o.a.dist(o.b), 1.6);
    close(o.sill, 0.9);
    close(o.height, 1.3);
    close(w.a.y, -0.1);
    assert_eq!(
        p.book.references.links[0].members[1].opening,
        Some(format!("{:022}", 77))
    );
    let before = p.doc.clone();
    let next = import(&p, A, 27);
    let v = next.proposed(next.transfer.as_ref().unwrap()).unwrap();
    assert!(!v.local);
    assert_eq!(v.d, before);
    p.finish_references(&next).unwrap();
    assert_eq!(p.doc, before);
    assert_eq!(p.book.references.links.len(), 1);
    p.history(false);
    assert!(p.doc.items.is_empty());
    assert!(p.book.references.links.is_empty());
    p.history(true);
    let mut item = p.doc.items[1].clone();
    item.b.x -= 0.2;
    assert!(p.execute(&[crate::kern::Op::Set { item }]));
    let local = p.doc.clone();
    let mut next = import(&p, A, 27);
    let v = next.proposed(next.transfer.as_ref().unwrap()).unwrap();
    assert!(v.local);
    assert!(v
        .lines
        .iter()
        .any(|t| t.contains("Lokal") && t.contains("1400")));
    assert!(v
        .lines
        .iter()
        .any(|t| t.contains("Quelle") && t.contains("1600")));
    next.transfer.as_mut().unwrap().keep = true;
    p.finish_references(&next).unwrap();
    assert_eq!(p.doc, local);
    assert!(p.book.references.links[0].keep);
    let replace = import(&p, A, 27);
    p.finish_references(&replace).unwrap();
    assert_eq!(p.doc, before);
    assert!(!p.book.references.links[0].keep);
    p.history(false);
    assert_eq!(p.doc, local);
}
#[test]
fn unsichere_wand_ohne_eindeutige_fuellung_oder_geschoss_bleibt_referenz() {
    let mut p = Plan::new(&Context::default());
    p.replace(Doc::default(), "IFC-05");
    for text in [
        A.replace("#77,#87", "#77,#67"),
        A.replace("(#27,#37,", "(#37,"),
        A.replace(
            "#23=IFCRECTANGLEPROFILEDEF(.AREA.,$,$,",
            "#23=IFCRECTANGLEPROFILEDEF(.AREA.,$,#2,",
        ),
    ] {
        if let Ok(model) = modell::read(text.as_bytes().to_vec(), &AtomicBool::new(false)) {
            let mut e = import(&p, A, 27);
            e.settings.sources[0].as_mut().unwrap().fingerprint = model.fingerprint.clone();
            e.models[0] = Some(model);
            assert!(p.finish_references(&e).is_err());
            assert!(p.doc.items.is_empty());
        }
    }
}
const FUSS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/Test/IFC-08/Gebaeude-Fuss.ifc");
#[test]
fn fussdatei_laesst_sich_speichern_und_wieder_oeffnen() {
    let mut p = Plan::new(&Context::default());
    let model = load_path(FUSS, &AtomicBool::new(false)).unwrap();
    assert_eq!(model.unit, "ft");
    let mut settings = p.book.references.clone();
    settings.sources[1] = Some(Source {
        path: FUSS.into(),
        fingerprint: model.fingerprint.clone(),
        unit: model.unit.clone(),
        alignment: Alignment::default(),
    });
    let e = Editor {
        open: true,
        settings,
        base: Some((p.doc.clone(), p.book.clone())),
        models: [None, Some(model)],
        slot: 1,
        ..Default::default()
    };
    p.finish_references(&e).unwrap();
    let saved = crate::detail::encode(&p.doc, &p.book);
    let (doc, book) = crate::detail::decode(saved.as_bytes()).unwrap();
    assert_eq!(doc, p.doc);
    assert_eq!(book.references, e.settings);
    // Mit dem gespeicherten Verweis dieselbe Datei erneut laden.
    let src = book.references.sources[1].as_ref().unwrap();
    let again = load_path(&src.path, &AtomicBool::new(false)).unwrap();
    assert_eq!(again.fingerprint, src.fingerprint);
    assert_eq!(again.unit, src.unit);
}
#[test]
fn jede_lesbare_laengeneinheit_ist_speicherbar() {
    let fuss = include_str!("../../Test/IFC-08/Gebaeude-Fuss.ifc");
    let mut settings = References::default();
    for (name, faktor, kurz) in [
        ("FOOT", "0.3048", "ft"),
        ("INCH", "0.0254", "in"),
        ("YARD", "0.9144", "yd"),
        ("US SURVEY FOOT", "0.3048006096012192", "US-ft"),
    ] {
        let text = fuss
            .replace("'FOOT'", &format!("'{name}'"))
            .replace("(0.3048)", &format!("({faktor})"));
        let model = load(&text);
        assert_eq!(model.unit, kurz);
        settings.sources[0] = Some(Source {
            path: "Fremd.ifc".into(),
            fingerprint: model.fingerprint,
            unit: model.unit,
            alignment: Alignment::default(),
        });
        settings.validate().unwrap();
    }
    for unit in ["m", "mm", "cm", "dm", "km"] {
        settings.sources[0].as_mut().unwrap().unit = unit.into();
        settings.validate().unwrap();
    }
    for unit in ["", "mi", "FT", "ft\n", "Fuß"] {
        settings.sources[0].as_mut().unwrap().unit = unit.into();
        assert!(settings.validate().is_err(), "{unit:?}");
    }
}
