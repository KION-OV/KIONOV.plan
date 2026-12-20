use super::*;
#[test]
fn eingebettete_schrift_unicode_vier_sprachen_und_interne_verweise() {
    let mut p = sample();
    p.book.meta.project = "Höfè • Étage Ø ² – façade ß".into();
    p.book.sheets.secondary = Some(1);
    for lang in 0..4 {
        p.book.meta.lang = lang;
        let pdf = layout::pdf(&p.doc, &p.book, &p.book.sheets).unwrap();
        let visible = String::from_utf8_lossy(&pdf);
        assert_eq!(visible.matches("/Type /Page ").count(), 4);
        assert_eq!(visible.matches("/FontFile2").count(), 2);
        assert_eq!(visible.matches("/ToUnicode").count(), 2);
        assert!(visible.contains("/FitR "));
        let start = visible
            .rsplit("startxref\n")
            .next()
            .unwrap()
            .lines()
            .next()
            .unwrap()
            .parse::<usize>()
            .unwrap();
        assert!(pdf[start..].starts_with(b"xref"));
    }
    p.book.meta.project = "Büro 🏠".into();
    assert!(layout::pdf(&p.doc, &p.book, &p.book.sheets)
        .unwrap_err()
        .contains("U+1F3E0"));
}

#[test]
fn stapel_planbuch_folgt_dem_zwischengeschoss_auch_oberhalb_von_acht_ebenen() {
    use crate::stapel::{prepare, Mode, Request};
    let mut p = Plan::new(&Context::default());
    p.sample_house();
    for _ in 2..12 {
        p.create_building(Some(true)).unwrap();
    }
    assert!(p.switch_floor(9));
    let datum = &mut p.book.house.as_mut().unwrap().datum;
    datum.ground = 1;
    datum.names.insert(9, "Zwischenebene West".into());
    p.book.sheets = Sheets::first(&p.book);
    p.book.sheets.pages[0].format = 2;
    let token = p.book.sheets.pages[0].views[0].token.clone();
    assert_eq!(
        Source::Plan(0).label(&p.book.meta, &p.book),
        "Grundriss  ·  1. UG"
    );
    let mut m = p.book.meta.clone();
    m.lang = 1;
    assert_eq!(
        Source::Section(0).label(&m, &p.book),
        "Sezione A–A  ·  Interrato 1"
    );
    assert_eq!(
        Source::Plan(9).label(&m, &p.book),
        "Pianta  ·  Zwischenebene West"
    );
    p.book.sheets.validate().unwrap();
    let mut r = Request {
        mode: Mode::Move,
        source: 9,
        destination: 2,
        clear: 2.6,
        name: String::new(),
    };
    let c = prepare(p.doc.clone(), p.book.clone(), &r).unwrap();
    p.finish_stack(c).unwrap();
    let v = &p.book.sheets.pages[0].views[0];
    assert_eq!(v.source, Source::Plan(2));
    assert_eq!(v.token, token);
    assert_eq!(v.source.token(&p.book), token);
    assert!(v.source.label(&m, &p.book).contains("Zwischenebene West"));
    let bytes = layout::pdf(&p.doc, &p.book, &p.book.sheets).unwrap();
    assert!(bytes.starts_with(b"%PDF-"));
    let before = p.book.clone();
    r.mode = Mode::Remove;
    r.source = 2;
    let c = prepare(p.doc.clone(), p.book.clone(), &r).unwrap();
    assert!(c.notes.iter().any(|x| x.contains("Eine Ansicht verliert")));
    p.finish_stack(c).unwrap();
    assert!(layout::pdf(&p.doc, &p.book, &p.book.sheets)
        .unwrap_err()
        .contains("Bauteilzuordnung"));
    p.history(false);
    assert_eq!(p.book, before);
}
fn sample() -> Plan {
    let mut p = Plan::new(&Context::default());
    p.sample_sheets();
    p
}
#[test]
fn vier_blaetter_mit_fuenf_anschluessen_und_sprungziel() {
    let p = sample();
    let s = &p.book.sheets;
    s.validate().unwrap();
    let mut cuts = BTreeSet::new();
    let mut sizes = BTreeSet::new();
    let mut links = 0;
    for (i, sheet) in s.pages.iter().enumerate() {
        let l = layout::compose(&p.doc, &p.book, s, i).unwrap();
        assert!(
            l.errors.is_empty(),
            "{} {:?} {:?}",
            sheet.nr,
            l.errors,
            l.windows.iter().map(|w| w.rect).collect::<Vec<_>>()
        );
        sizes.insert(sheet.format);
        for w in &l.windows {
            if let Source::Detail(_, cut) = w.source {
                cuts.insert(cut);
            }
            for (_, target) in &w.pins {
                if let Some((ix, j)) = layout::linked(s, *target) {
                    assert_eq!(s.pages[ix].views[j].source, *target);
                    links += 1;
                }
            }
        }
    }
    assert_eq!(cuts.len(), 5);
    assert_eq!(sizes.len(), 2);
    assert!(links >= 2);
    let (d, b) = crate::detail::decode(crate::detail::encode(&p.doc, &p.book).as_bytes()).unwrap();
    assert_eq!(p.doc, d);
    assert_eq!(&b.sheets, s);
}
#[test]
fn drei_ansichten_aktualisieren_sich_und_handerganzung_bleibt_mit_pruefhinweis() {
    let p = sample();
    let mut s = p.book.sheets.clone();
    let hash = |d: &Doc, b: &Book, s: &Sheets, i| {
        layout::compose(d, b, s, i)
            .unwrap()
            .windows
            .into_iter()
            .map(|w| w.hash)
            .collect::<Vec<_>>()
    };
    let old = (0..4)
        .map(|i| hash(&p.doc, &p.book, &s, i))
        .collect::<Vec<_>>();
    s.pages[2].views[0].marks.push(Addition {
        a: [20., 40.],
        b: [107., 80.],
        author: "Test".into(),
        text: "Fuge".into(),
        basis: old[2][0].clone(),
    });
    let mut edit = crate::detail::Draft::new(&p.book, Basis::read(&p.doc, 18).unwrap());
    edit.spec.insulation += 30.;
    let (d, b) = edit.checked(&p.doc, &p.book).unwrap();
    let changed = (0..4).filter(|&i| hash(&d, &b, &s, i) != old[i]).count();
    assert!(changed >= 3, "{changed}");
    let test = layout::compose(&d, &b, &s, 2).unwrap();
    assert!(test.errors.iter().any(|e| e.contains("Ergänzung")));
    assert_eq!(s.pages[2].views[0].marks[0].author, "Test");
    assert!(layout::pdf(&d, &b, &s).is_err());
}
#[test]
fn pruefung_stoppt_ueberlauf_luecken_und_falsche_identitaet() {
    let p = sample();
    let mut s = p.book.sheets.clone();
    s.pages[0].views[0].x = 583.;
    assert!(layout::pdf(&p.doc, &p.book, &s)
        .unwrap_err()
        .contains("Zeichenfläche"));
    s.pages[0].views[0].x = 18.;
    s.pages[0].views[0].token = "getauscht".into();
    assert!(layout::pdf(&p.doc, &p.book, &s)
        .unwrap_err()
        .contains("Bauteilzuordnung"));
    s.pages[0].views[0].scale = 0;
    assert!(s.validate().is_err());
}
#[test]
fn kontrollbalken_bei_eins_zu_fuenfzig_misst_vierzig_mm() {
    let p = sample();
    let l = layout::compose(&p.doc, &p.book, &p.book.sheets, 0).unwrap();
    let mut lengths = Vec::new();
    for mark in l.page.d.marks {
        if let Mark::Path(line, _, w) = mark {
            if w == 0.15
                && line.len() == 5
                && (line[0].y - (l.page.h - 25.)).abs() < 0.001
                && line[0].x < 70.
            {
                lengths.push(line[0].distance(line[1]));
            }
        }
    }
    assert_eq!(lengths.len(), 4);
    assert!((lengths.into_iter().sum::<f32>() - 40.).abs() < 1e-5);
}
