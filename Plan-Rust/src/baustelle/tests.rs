use super::*;
fn sample() -> Plan {
    let mut p = Plan::new(&Context::default());
    p.field_demo().unwrap();
    p
}
// Nach dem Browserlauf bei unveränderten Ausgaben anstoßen. Das Erzeugen der
// Belege ist ein eigener Testlauf, da jede Ausgabe ihre eigene Kennung hat.
#[test]
fn lokale_downloads_ueber_den_echten_eingang_ins_journal() {
    if std::env::var_os("KIONOV_BAU_BROWSER").is_none() {
        return;
    }
    assert!(
        std::env::var_os("KIONOV_BAU_BELEGE").is_none(),
        "Bitte vorhandene Belege unverändert lassen."
    );
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("Test/Baustelle");
    let bytes = paket::limited(&dir.join("Muster.kionov.json"), 64 * 1024 * 1024).unwrap();
    let (d, b) = crate::detail::decode(&bytes).unwrap();
    let mut p = Plan::new(&Context::default());
    p.load_project(d.clone(), b, "Muster · Rückkanal");
    let before = p.book.clone();
    for (category, n) in [
        (Category::Mangel, 1),
        (Category::Bautagebuch, 2),
        (Category::Protokoll, 2),
    ] {
        let file = dir
            .join("Browser")
            .join(format!("Rueckmeldung-{}-{n:02}.json", category.title()));
        let data = paket::limited(&file, 64 * 1024).unwrap();
        let mut e = Editor {
            open: true,
            ..Default::default()
        };
        e.receive(&data, &p.book).unwrap();
        let reply = e.incoming.as_ref().unwrap();
        assert_eq!((reply.category, reply.number), (category, n));
        if n == 1 {
            assert!(p.accept_field(reply, false).is_err());
        }
        p.accept_field(reply, n == 1).unwrap();
        assert!(p.accept_field(reply, true).is_err());
    }
    assert_eq!(p.book.field.replies.len(), 3);
    assert_eq!(p.doc, d);
    assert_eq!(p.book.sheets, before.sheets);
    assert_eq!(p.book.references, before.references);
}
#[test]
fn historischer_eingang_aendert_keine_zeichnung() {
    let mut p = sample();
    let r = p.field.incoming.clone().unwrap();
    let d = p.doc.clone();
    let b = p.book.clone();
    assert!(p.accept_field(&r, false).is_err());
    assert_eq!(p.book, b);
    p.accept_field(&r, true).unwrap();
    assert_eq!(p.book.field.replies.len(), 1);
    assert_eq!(p.doc, d);
    assert_eq!(p.book.references, b.references);
    assert!(p.accept_field(&r, true).is_err());
    let saved = crate::detail::encode(&p.doc, &p.book);
    assert_eq!(
        crate::detail::decode(saved.as_bytes()).unwrap().1.field,
        p.book.field
    );
    p.history(false);
    assert_eq!(p.book.field, b.field);
}
#[test]
fn rueckmeldung_ist_an_projekt_ausgabe_blatt_objekt_und_pruefpunkt_gebunden() {
    let mut p = sample();
    let r = p.field.incoming.clone().unwrap();
    let mut bad = vec![];
    for i in 0..10 {
        let mut v = r.clone();
        match i {
            0 => v.project.push('1'),
            1 => v.page.push('1'),
            2 => v.index.push('1'),
            3 => v.number += 1,
            4 => v.point = Some("fremd".into()),
            5 => v.object = Some("fremd".into()),
            6 => v.pdf.push('1'),
            7 => v.manifest.push('1'),
            8 => v.package.push('1'),
            _ => v.date = "2026-02-29".into(),
        }
        bad.push(v)
    }
    let before = p.book.clone();
    for v in bad {
        assert!(p.accept_field(&v, true).is_err());
    }
    assert_eq!(p.book, before);
    let mut e = Editor {
        open: true,
        ..Default::default()
    };
    assert!(e.receive(&vec![0; 65537], &p.book).is_err());
    let mut data = serde_json::to_value(&r).unwrap();
    data["path"] = serde_json::json!("keine Fremdpfade");
    assert!(e
        .receive(&serde_json::to_vec(&data).unwrap(), &p.book)
        .is_err());
    assert!(!e.pending());
    e.receive(&serde_json::to_vec(&r).unwrap(), &p.book)
        .unwrap();
    assert!(e.pending());
    assert_eq!(e.incoming, Some(r));
}
/// GlobalId eines Bauteils, so wie sie in der eigenen IFC-Datei steht. Der
/// Export schreibt die Nummer des Bauteils als Kennzeichen dazu.
fn aus_export(p: &Plan, id: u32, kind: &str) -> String {
    let ifc = crate::ifc::write(&p.doc, &p.book, &p.book.meta).unwrap();
    let start = format!("=IFC{kind}('");
    let nummer = format!(",'{id}',");
    let mut funde = ifc
        .lines()
        .filter(|z| z.contains(&nummer))
        .filter_map(|z| z.split_once(start.as_str()))
        .map(|(_, rest)| rest[..22].to_owned());
    let guid = funde.next().unwrap();
    assert!(
        funde.next().is_none(),
        "{kind} {id} steht mehrfach im Export"
    );
    guid
}
#[test]
fn bauteile_im_paket_tragen_die_globalid_des_ifc_exports() {
    let mut p = Plan::new(&Context::default());
    p.sample_sheets();
    // Einmal mit der üblichen Kennung, einmal mit einer neu vergebenen.
    for neu in [false, true] {
        if neu {
            let kennungen = p.book.identity.journal_slots();
            kennungen.insert("item/13".into(), format!("k{:040x}", 13));
        }
        let ifc = crate::ifc::write(&p.doc, &p.book, &p.book.meta).unwrap();
        let mut anzahl = [0; 3];
        for ix in 0..p.book.house.as_ref().map_or(1, |h| h.levels.len()) {
            let plan = p.book.house.as_ref().map_or(&p.doc, |h| h.doc(&p.doc, ix));
            for i in &plan.items {
                let (n, kind) = match i.kind {
                    crate::kern::Kind::Wall => (0, "WALL"),
                    crate::kern::Kind::Door => (1, "DOOR"),
                    crate::kern::Kind::Window => (2, "WINDOW"),
                    _ => continue,
                };
                let guid = paket::bauteil_id(&p.book, i.id, kind);
                assert!(
                    ifc.contains(&format!("=IFC{kind}('{guid}'")),
                    "{kind} {} fehlt im Export",
                    i.id
                );
                anzahl[n] += 1;
            }
        }
        assert!(anzahl.iter().all(|n| *n > 0), "{anzahl:?}");
        assert_eq!(
            paket::bauteil_id(&p.book, 13, "DOOR"),
            aus_export(&p, 13, "DOOR")
        );
    }
}
#[test]
fn schon_uebergebenes_paket_bleibt_unveraendert() {
    let mut p = Plan::new(&Context::default());
    p.sample_sheets();
    p.sheets = Default::default();
    p.book.meta.date = "2026-12-10".into();
    let tuer = aus_export(&p, 13, "DOOR");
    p.book.references.site_sample(tuer);
    let (sheets, source) = p.book.sheets.site_frozen(&p.doc, &p.book, "Mara Beispiel").unwrap();
    p.book.sheets = sheets;
    let neu = Prepared::build(&source, &p.doc, &p.book).unwrap().index;
    assert_eq!(neu.points[0].page.as_deref(), Some("A-01"));
    // So hat die frühere Fassung dieselbe Ausgabe übergeben.
    let mut alt = neu.clone();
    alt.points[0].page = None;
    p.book.field.register(&alt).unwrap();
    let wieder = Prepared::build(&source, &p.doc, &p.book).unwrap().index;
    assert_eq!(wieder, alt);
    p.book.field.register(&wieder).unwrap();
    assert_eq!(p.book.field.deliveries.len(), 1);
    // Jede andere Abweichung bleibt ein Widerspruch.
    p.book.field = Default::default();
    alt.points[0].title.push('!');
    p.book.field.register(&alt).unwrap();
    let anders = Prepared::build(&source, &p.doc, &p.book).unwrap().index;
    assert_eq!(anders, neu);
    assert!(p.book.field.register(&anders).is_err());
}
#[test]
fn paket_mit_drei_eintragstypen_und_zwei_ausgaben() {
    let mut p = Plan::new(&Context::default());
    p.sample_sheets();
    p.sheets = Default::default();
    p.book.meta.door_mm = 950;
    p.book.meta.date = "2026-12-10".into();
    let key = aus_export(&p, 13, "DOOR");
    p.book.references.site_sample(key.clone());
    let evidence = std::env::var_os("KIONOV_BAU_BELEGE")
        .map(|_| Path::new(env!("CARGO_MANIFEST_DIR")).join("Test/Baustelle"));
    let mut replies = vec![];
    for n in 1..=2 {
        if n == 2 {
            let door = p.doc.items.iter_mut().find(|i| i.id == 13).unwrap();
            door.a.x += 0.1;
            door.b.x += 0.1;
            assert_eq!(
                p.book.field.deliveries[0].stale(&p.doc, &p.book),
                Some("Planung seit Ausgabe geändert")
            );
        }
        let (sheets, source) = p.book.sheets.site_frozen(&p.doc, &p.book, "Mara Beispiel").unwrap();
        p.book.sheets = sheets;
        let mut wrong = source.clone();
        wrong.iter_mut().find(|f| f.0 == "Planbuch.pdf").unwrap().1[0] ^= 1;
        assert!(Prepared::build(&wrong, &p.doc, &p.book).is_err());
        let pack = Prepared::build(&source, &p.doc, &p.book).unwrap();
        let idx = &pack.index;
        assert_eq!(idx.number, n);
        assert!(idx.stale(&p.doc, &p.book).is_none());
        assert_eq!(idx.pages[0].index, if n == 1 { "A" } else { "B" });
        assert_eq!(idx.points[0].objects, vec![key.clone()]);
        assert_eq!(idx.points[0].page.as_deref(), Some("A-01"));
        assert!(idx.bcf.is_some());
        assert_eq!(pack.files.len(), 6);
        assert!(!pack.files.iter().any(|f| f.0.contains("Projekt")));
        let file = |name: &str| pack.files.iter().find(|f| f.0 == name).unwrap();
        let html = std::str::from_utf8(&file("Start.html").1).unwrap();
        assert!(html.contains(&digest(idx)) && html.contains(&idx.points[0].key));
        assert!(!html.contains("/*KIONOV_DATA*/"));
        assert_eq!(sha256(&file("Planbuch.pdf").1), idx.pdf);
        assert_eq!(
            file("Planbuch.pdf").1,
            source.iter().find(|f| f.0 == "Planbuch.pdf").unwrap().1
        );
        assert_eq!(
            serde_json::from_slice::<Index>(&file("Planindex.json").1).unwrap(),
            *idx
        );
        let mut reply = paket::demo_reply(idx);
        if n == 2 {
            reply.category = Category::Protokoll;
            reply.id = "DEMO-BAU-0002".into();
            reply.title = "Türanschlag abgestimmt".into();
            reply.text =
                "Öffnungsrichtung gemeinsam vermerkt. Bitte im Türverzeichnis nachführen.".into();
        }
        replies.push(reply);
        if n == 2 {
            let mut diary = paket::demo_reply(idx);
            diary.id = "DEMO-BAU-0003".into();
            diary.category = Category::Bautagebuch;
            diary.point = None;
            diary.object = None;
            diary.title = "Innenausbau im Erdgeschoss".into();
            diary.text =
                "Trockenbau im Flur fortgesetzt. Drei Personen vor Ort. Keine Unterbrechung."
                    .into();
            diary.owner.clear();
            diary.due.clear();
            replies.push(diary);
        }
        if let Some(dir) = &evidence {
            let folder = dir.join(format!("Ausgabe-{n:02}"));
            std::fs::create_dir_all(&folder).unwrap();
            for (name, data) in &pack.files {
                std::fs::write(folder.join(name), data).unwrap();
            }
        }
        p.book.field.register(idx).unwrap();
    }
    p.book.field.validate().unwrap();
    if let Some(dir) = &evidence {
        std::fs::write(
            dir.join("Muster.kionov.json"),
            crate::detail::encode(&p.doc, &p.book),
        )
        .unwrap();
        for r in &replies {
            std::fs::write(
                dir.join(format!(
                    "Rueckmeldung-{}-{:02}.json",
                    r.category.title(),
                    r.number
                )),
                serde_json::to_vec_pretty(r).unwrap(),
            )
            .unwrap();
        }
    }
    for r in replies {
        let mut editor = Editor {
            open: true,
            ..Default::default()
        };
        editor
            .receive(&serde_json::to_vec(&r).unwrap(), &p.book)
            .unwrap();
        let idx = p.book.field.source(&r).unwrap();
        assert_eq!(idx.stale(&p.doc, &p.book).is_some(), r.number == 1);
        p.accept_field(&r, r.number == 1).unwrap();
    }
    assert_eq!(p.book.field.replies.len(), 3);
}
#[test]
fn offline_formular_bettet_nur_daten_ein() {
    let p = sample();
    let mut index = p.field.prepared.unwrap().index;
    index.label = "</script><img src=x>".into();
    let html = String::from_utf8(paket::embed(&index).unwrap()).unwrap();
    assert_eq!(html.matches("</script>").count(), 1);
    assert!(!html.contains("<img src=x>"));
    assert!(html.contains("connect-src 'none'"));
    assert!(paket::local(Path::new(r"\\extern\ausgabe")).is_err());
}
#[test]
fn dialog_bleibt_beim_tabwechsel_lokal() {
    let ctx = Context::default();
    let mut p = Plan::new(&ctx);
    p.field_demo().unwrap();
    let original = p.book.clone();
    for tab in [1, 0, 2] {
        p.field.tab = tab;
        for _ in 0..3 {
            let _ = ctx.run(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1024., 620.))),
                    focused: true,
                    ..Default::default()
                },
                |c| p.field_ui(c),
            );
        }
        assert!(p.field.pending());
        assert!(p.field.error.is_empty());
    }
    assert_eq!(p.book, original);
}
