use super::*;
/// BIM-23: Begrünung und Kies stehen auch im gedruckten Gebäudeschnitt.
#[test]
fn gruendach_im_schnitt_auf_dem_blatt() {
    let mut p = crate::gruendach::tests::haus_mit_gruendach();
    p.book.section = Some(crate::querschnitt::Axis { a: Pt::new(-1., 5.), b: Pt::new(13., 5.) });
    let mut s = Sheets::first(&p.book);
    s.pages[0].views = vec![View::new(Source::Section(0), &p.book, 18., 29., 50)];
    let mit = layout::pdf(&p.doc, &p.book, &s).unwrap();
    if let Some(ordner) = std::env::var_os("BIM23_BLATT") {
        std::fs::write(std::path::Path::new(&ordner).join("Schnittblatt.pdf"), &mit).unwrap();
    }
    p.book.volumes.fit.as_mut().unwrap().gruendaecher.clear();
    let ohne = layout::pdf(&p.doc, &p.book, &s).unwrap();
    assert!(mit.len() > ohne.len(), "Der Schnitt zeigt die Begrünung nicht");
}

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
            for pin in &w.pins {
                if let Some((ix, j)) = layout::linked(s, &pin.ziel) {
                    assert_eq!(s.pages[ix].views[j].source, pin.ziel);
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

/// Alle Texte eines Blatts.
fn blatttexte(l: &layout::Layout) -> Vec<&str> {
    l.page.d.marks.iter().filter_map(|m| if let Mark::Text(_, t, ..) = m { Some(t.as_str()) } else { None }).collect()
}
/// Abnahme DET-05: Ein geändertes Rohbaumaß steht auf allen sechs Blättern
/// gleich, nur die Zeichnungstiefe unterscheidet sich.
#[test]
fn sechs_massstaebe_lesen_dasselbe_geaenderte_rohbaumass() {
    let p = sample();
    let rohbau = |d: &Doc| {
        let i = d.items.iter().find(|i| i.id == 18).unwrap();
        let [b, h] = [i.a.dist(i.b), i.height].map(|m| crate::anschlusskante::zahl(m * 1000.));
        format!("{b} × {h} mm")
    };
    let mut neu = p.doc.clone();
    let f = neu.items.iter_mut().find(|i| i.id == 18).unwrap();
    f.height += 0.035;
    f.b = f.b + (f.b - f.a) * (0.025 / f.a.dist(f.b));
    let (alt, soll) = (rohbau(&p.doc), rohbau(&neu));
    assert_ne!(alt, soll);

    for cut in 0..3 {
        let mut s = p.book.sheets.clone();
        let erstes = s.detailreihe(&p.doc, &p.book, Source::Detail(18, cut)).unwrap();
        assert_eq!((erstes, s.pages.len()), (4, 10));
        let massstaebe: Vec<u32> = s.pages[erstes..].iter().map(|b| b.views[0].scale).collect();
        assert_eq!(massstaebe, [100, 50, 20, 10, 5, 1]);
        let mut tiefen = BTreeSet::new();
        for ix in erstes..s.pages.len() {
            let vorher = layout::compose(&p.doc, &p.book, &s, ix).unwrap();
            let nachher = layout::compose(&neu, &p.book, &s, ix).unwrap();
            let massstab = s.pages[ix].views[0].scale;
            for (l, da, weg) in [(&vorher, &alt, &soll), (&nachher, &soll, &alt)] {
                assert!(l.errors.is_empty(), "1:{massstab} {:?}", l.errors);
                let t = blatttexte(l);
                assert_eq!(t.iter().filter(|t| **t == da.as_str()).count(), 1, "1:{massstab} {t:?}");
                assert!(!t.contains(&weg.as_str()), "1:{massstab}");
            }
            assert_ne!(vorher.windows[0].hash, nachher.windows[0].hash, "1:{massstab}");
            // Welche Zeilen die Maßtafel führt, hängt nur am Maßstab.
            let t = blatttexte(&nachher);
            assert_eq!(t.contains(&"Stockmaß"), massstab <= 50);
            assert_eq!(t.contains(&"Rahmentiefe"), massstab <= 10);
            assert_eq!(t.contains(&"Schlagregendichtes Band"), massstab <= 5);
            tiefen.insert(nachher.page.d.marks.len());
        }
        assert_eq!(tiefen.len(), 6, "Jedes Blatt hat eine eigene Zeichnungstiefe.");
        // Schrift, Verweise und Prüfregeln gelten auch für das PDF.
        assert!(layout::pdf(&p.doc, &p.book, &s).unwrap().starts_with(b"%PDF-"));
    }
}
#[test]
fn detailreihe_braucht_ein_fenster_und_platz_im_planbuch() {
    let p = sample();
    let mut s = p.book.sheets.clone();
    let vorher = s.clone();
    // Sockel und Deckenrand bleiben bei 1:5 und 1:10.
    assert!(s.detailreihe(&p.doc, &p.book, Source::Detail(6, 3)).is_err());
    assert_eq!(Source::Detail(6, 3).scales(), [5, 10]);
    assert_eq!(Source::Detail(18, 1).scales().len(), 6);
    assert!(s.detailreihe(&p.doc, &p.book, Source::Detail(9999, 0)).is_err());
    assert_eq!(s, vorher, "Ein Fehler lässt das Planbuch unverändert.");
    let blatt = s.pages[0].clone();
    s.pages.resize(BLAETTER - 5, blatt);
    assert!(s.detailreihe(&p.doc, &p.book, Source::Detail(18, 1)).unwrap_err().contains("Platz"));
}
#[test]
fn kontrollbalken_bei_eins_zu_eins_passt_in_das_schriftfeld() {
    let p = sample();
    let mut s = p.book.sheets.clone();
    let ix = s.detailreihe(&p.doc, &p.book, Source::Detail(18, 1)).unwrap() + 5;
    let l = layout::compose(&p.doc, &p.book, &s, ix).unwrap();
    assert!(blatttexte(&l).contains(&"1:1   ·   50 mm"));
}
/// DET-03, DET-04: Auf dem fertigen Blatt bleibt die Schrift in jeder Sprache
/// gleich groß, freie Angaben behalten ihren Wortlaut.
#[test]
fn blatt_mit_eigenen_angaben_bleibt_in_vier_sprachen_lesbar() {
    use crate::anschlussdetail::{Abdichtung, Angabe, Befehl, Grundlage};
    let mut p = sample();
    let stand = Grundlage::neu(&p.doc, &p.book, 18).unwrap().stand();
    let fugendaemmung = Angabe { text: "Fugendämmung".into(), quelle: "Synthetisch".into() };
    let abdichtung = Abdichtung { fugendaemmung, ..Abdichtung::default() };
    p.book = Befehl::Abdichtung { teil: 18, stand, abdichtung }.anwenden(&p.doc, &p.book).unwrap().0;
    for lang in 0..4 {
        p.book.meta.lang = lang;
        let mut s = p.book.sheets.clone();
        let erstes = s.detailreihe(&p.doc, &p.book, Source::Detail(18, 1)).unwrap();
        for ix in erstes..s.pages.len() {
            let massstab = s.pages[ix].views[0].scale;
            let l = layout::compose(&p.doc, &p.book, &s, ix).unwrap();
            assert!(l.errors.is_empty(), "1:{massstab} {:?}", l.errors);
            let ansicht = l.windows[0].inside.expand(0.1);
            for m in &l.page.d.marks {
                if let Mark::Text(ort, t, groesse, ..) = m {
                    assert!(!ansicht.contains(*ort) || *groesse >= 2.199, "1:{massstab} „{t}“ {groesse} mm");
                }
            }
            let soll = ["Innere Abdichtung", "Sigillatura interna", "Inner seal", "Étanchéité intérieure"][lang];
            let gefunden = blatttexte(&l).iter().any(|t| t.contains(soll));
            assert_eq!(gefunden, massstab <= 20, "1:{massstab}, Sprache {lang}");
        }
    }
}
