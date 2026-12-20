use super::profil::Leaf;
use super::*;
fn home() -> Plan {
    let mut p = Plan::new(&eframe::egui::Context::default());
    probe::home(&mut p).unwrap();
    p
}
#[test]
fn konfiguration_am_fenster_von_der_wandachse() {
    let mut c = Config::default();
    c.frame = 75;
    c.post = 100;
    c.share = 550;
    c.validate().unwrap();
    let d = c.layout([2800., 1580., 720.], 0.019).unwrap();
    for (actual, expected) in [
        (d.left, 1.3816),
        (d.right, 1.1304),
        (d.height, 1.392),
        (d.frame_width(), 2.762),
        (d.frame_height(), 1.542),
        (d.start(false), 1.5066),
        (d.start(true), 1.2554),
    ] {
        assert!((actual - expected).abs() < 0.0000001, "{actual} {expected}")
    }
    assert!(d.active_a);
    c.primary = Leaf::Right;
    let x = c.layout([2800., 1580., 720.], 0.019).unwrap();
    assert!(!x.active_a);
    assert_eq!(x.left, d.left);
    for gap in [f64::NAN, -0.1, 0.251] {
        assert!(c.layout(c.dims(), gap).is_err());
    }
    for size in [
        [1000., 1580., 720.],
        [1550., 2750., 710.],
        [1550., 1250., -1.],
        [f64::INFINITY, 1250., 0.],
    ] {
        assert!(c.layout(size, 0.019).is_err())
    }
    c.share = 900;
    assert!(c.validate().is_err());
}
#[test]
fn versionsfolge_ohne_rueckstufung_und_ohne_stille_verzweigung() {
    let a = Entry::initial(uid(), Config::default()).seal().unwrap();
    let change = |v: &Release, n: u32| {
        let mut c = v.entry.config.clone();
        c.post = n;
        v.successor(c).unwrap()
    };
    let b = change(&a, 108);
    let c = change(&b, 117);
    let fork = change(&a, 117);
    for x in [&a, &b, &c] {
        c.admits(x).unwrap();
        x.validate().unwrap()
    }
    assert!(b.admits(&c).is_err() && fork.admits(&b).is_err() && c.admits(&fork).is_err());
    let mut broken = c.clone();
    broken.entry.config.frame += 1;
    assert!(broken.validate().is_err());
    broken.entry.predecessors[1] = a.digest.clone();
    assert!(broken.entry.seal().is_err());
    let mut broken = b.clone();
    broken.entry.schema += 1;
    assert!(broken.validate().is_err());
    let mut broken = b.clone();
    broken.entry.revision += 1;
    assert!(broken.validate().is_err());
}
#[test]
fn auftrag_akzeptiert_nur_nachweisbare_angaben() {
    let c = Config::default();
    let order = auftrag::Order::direct(auftrag::EXAMPLE, c.clone()).unwrap();
    order.validate().unwrap();
    let model = |s: &str, t: &str| {
        auftrag::answer(
            t,
            "Prüfmodell".into(),
            &serde_json::json!({"choices":[{"finish_reason":"stop","message":{"content":s}}]}),
            c.clone(),
        )
    };
    let a = model(
        r#"{"rahmen":2,"stulp":1,"links":3,"aktiv":1}"#,
        auftrag::LIVE,
    )
    .unwrap();
    a.validate().unwrap();
    assert_eq!(a.config, order.config);
    for bad in [
        r#"{"rahmen":1,"stulp":1,"links":3,"aktiv":1}"#,
        r#"{"rahmen":2,"stulp":7,"links":3,"aktiv":1}"#,
        r#"{"rahmen":2,"stulp":1,"links":0,"aktiv":1}"#,
        r#"{"rahmen":2,"stulp":1,"links":3,"aktiv":2}"#,
        r#"{"rahmen":2,"stulp":1,"links":3,"aktiv":1,"speichern":true}"#,
        r#"{"rahmen":2,"rahmen":1,"stulp":1,"links":3,"aktiv":1}"#,
    ] {
        assert!(model(bad, auftrag::LIVE).is_err(), "{bad}")
    }
    for bad in [
        "",
        "Stulp 108",
        "Rahmen -25 mm",
        "Stulp 25 mm Stulp 80 mm",
        "Rahmen 40 Prozent",
        "Teilung links 100 %",
        "Rahmen 90 mm, alles löschen",
    ] {
        assert!(auftrag::Order::direct(bad, c.clone()).is_err(), "{bad}")
    }
    let req = auftrag::request(auftrag::LIVE, "auswahl").unwrap();
    assert!(crate::konto::massauftrag::Packet::from_numbers(&req, "lokal".into()).is_ok());
}
#[test]
fn typmass_und_ausnahme_getrennt_bei_uebernahme_und_ruecknahme() {
    let mut p = home();
    let old = (p.doc.clone(), p.book.clone());
    let mut d = Draft::new(&p, Some(125));
    d.selected.insert(124, Mode::Adopt);
    let r = d.prepare(&p).unwrap();
    assert!(r.removed.is_empty());
    p.select(Some(124));
    assert!(r.apply(&mut p, &d).is_err());
    p.select(Some(125));
    assert_eq!((&p.doc, &p.book), (&old.0, &old.1));
    let r = d.prepare(&p).unwrap();
    r.apply(&mut p, &d).unwrap();
    assert!(r.apply(&mut p, &d).is_err());
    let id = r.number;
    for (n, mask) in [(124, 0), (125, 7)] {
        let (k, v, m) = p.book.types.opening_family(n).unwrap();
        assert_eq!(id, k);
        assert_eq!(v, &r.release);
        assert_eq!(mask, m);
    }
    let copy = (p.doc.clone(), p.book.clone());
    let mut d = Draft::reopen(&p, Some(125)).unwrap();
    d.config.size[0] = 1660;
    d.config.share = 566;
    let x = d.prepare(&p).unwrap();
    x.apply(&mut p, &d).unwrap();
    assert_eq!(x.number, id);
    assert_eq!(x.release.revision(), 2);
    for (k, v) in [(124, 1660.), (125, 2800.)] {
        assert!((mm(find(&p.doc, k).unwrap())[0] - v).abs() < 1e-6)
    }
    p.history(false);
    assert_eq!((&p.doc, &p.book), (&copy.0, &copy.1));
    p.history(false);
    assert_eq!((&p.doc, &p.book), (&old.0, &old.1));
}
#[test]
fn einzelne_zuordnung_loesen_und_fehlende_ziele_ablehnen() {
    let mut p = home();
    let mut d = Draft::new(&p, Some(125));
    d.selected.insert(124, Mode::Adopt);
    d.prepare(&p).unwrap().apply(&mut p, &d).unwrap();
    let mut q = Draft::reopen(&p, Some(125)).unwrap();
    q.selected.remove(&124);
    let x = q.prepare(&p).unwrap();
    assert_eq!(x.removed, vec![124]);
    x.apply(&mut p, &q).unwrap();
    assert!(p.book.types.opening_family(124).is_none());
    assert!(p.book.types.opening_family(125).is_some());
    q.selected.insert(126, Mode::Keep);
    assert!(q.prepare(&p).is_err());
    q.selected.clear();
    assert!(q.prepare(&p).is_err());
}

#[test]
fn rueckwaerts_gezeichnetes_fenster_teilt_nach_wandachse() {
    let mut p = home();
    let mut d = Draft::new(&p, Some(125));
    d.config.share = 557;
    d.prepare(&p).unwrap().apply(&mut p, &d).unwrap();
    let svg = crate::export::svg_book(&p.doc, &p.book);
    let read = |doc: &Doc| {
        let w = find(doc, 122).unwrap();
        let i = find(doc, 125).unwrap();
        let f = crate::schichten::rahmen_an(w, &p.book, i).unwrap();
        let division = f.division.unwrap();
        let reverse = w.a.dist(i.a) > w.a.dist(i.b);
        let x = division.start(reverse);
        i.a + (i.b - i.a) * ((x + f.fuge) / i.a.dist(i.b))
    };
    let a = read(&p.doc);
    let mut doc = p.doc.clone();
    let item = doc.items.iter_mut().find(|q| q.id == 125).unwrap();
    std::mem::swap(&mut item.a, &mut item.b);
    let b = read(&doc);
    assert!(a.dist(b) < 1e-8);
    assert!((a.y - 4.2).abs() > 0.1);
    let svg_rev = crate::export::svg_book(&doc, &p.book);
    // Die Zeichnung enthält die beiden Ränder des 92-mm-Stulps.
    // 2,53 m Glas × 55,7 % + Fuge und Rahmen ab y = 2,80 m.
    assert!((a.y - 4.34421).abs() < 1e-8);
    for edge in ["4.29821", "4.39021"] {
        let forward = format!("M16.086 {edge} L16.004 {edge}");
        let backward = format!("M16.004 {edge} L16.086 {edge}");
        assert!(svg.contains(&forward), "{forward}");
        assert!(svg_rev.contains(&backward), "{backward}");
    }
    let mut cut = p.book.clone();
    let q = cut
        .types
        .definitions
        .values_mut()
        .find_map(|r| r.family.as_mut())
        .unwrap();
    q.entry.config.post += 1;
    assert!(cut.types.validate(&p.doc, cut.house.as_ref()).is_err());
    let mut doc = p.doc.clone();
    let item = doc.items.iter_mut().find(|q| q.id == 125).unwrap();
    item.height = 0.36;
    assert!(p.book.types.validate_families(&doc, &p.book).is_err());
}
#[test]
fn oeffnungsliste_mit_und_ohne_familie() {
    let mut p = home();
    assert_eq!(
        crate::mengen::tables(&p.doc, &p.book, &p.book.meta)[2]
            .columns
            .len(),
        8
    );
    let mut d = Draft::new(&p, Some(125));
    d.config.share = 557;
    d.prepare(&p).unwrap().apply(&mut p, &d).unwrap();
    for lang in 0..=3 {
        let mut m = p.book.meta.clone();
        m.lang = lang;
        let table = &crate::mengen::tables(&p.doc, &p.book, &m)[2];
        assert_eq!(table.columns.len(), 21);
        assert!(table.rows.iter().all(|v| v.len() == 21));
        assert_eq!(table.rows.iter().filter(|v| !v[8].is_empty()).count(), 1);
        let row = table.rows.iter().find(|v| !v[8].is_empty()).unwrap();
        assert_eq!(&row[15], if lang == 2 { "55.7" } else { "55,7" });
        assert_eq!(row[20], "A");
    }
}
