//! BIM-34 · Farbiger Plan auf Planblatt, im Planbuch und im PDF.
use super::pruefhaus;
use super::Auftrag;
use crate::app::Plan;
use crate::planblatt::{grundriss, pdf_all, Drawing, Mark};
use eframe::egui::Rect;

fn blatt(p: &Plan, ebene: usize, massstab: u32) -> Drawing {
    let mut m = p.book.meta.clone();
    (m.lang, m.scale) = (0, massstab);
    grundriss(&p.doc, &p.book, &m, ebene).unwrap()
}
fn texte(d: &Drawing) -> Vec<String> {
    let text = |m: &Mark| match m {
        Mark::Text(_, t, ..) => Some(t.clone()),
        Mark::Path(..) => None,
    };
    d.marks.iter().filter_map(text).collect()
}
fn hat(d: &Drawing, teil: &str) -> bool {
    texte(d).iter().any(|t| t.contains(teil))
}

#[test]
fn blaetter_bleiben_ohne_auftrag_unveraendert() {
    let ohne = pruefhaus::rohbau().unwrap();
    let mut p = pruefhaus::haus().unwrap();
    for ebene in 0..2 {
        let (a, b) = (blatt(&ohne, ebene, 100), blatt(&p, ebene, 100));
        assert_eq!(format!("{:?}", a.marks), format!("{:?}", b.marks), "Geschoss {ebene}");
    }
    let vorher = p.book.clone();
    Auftrag::Drucken { sichtbar: true }.ausfuehren(&mut p).unwrap();
    assert!(hat(&blatt(&p, 0, 100), "A · Wohnung West"));
    // Die Einstellung steht im Projekt und ist ein Schritt im Verlauf.
    let (_, b) = crate::detail::decode(crate::detail::encode(&p.doc, &p.book).as_bytes()).unwrap();
    assert!(b.einheiten.auf_blatt);
    p.history(false);
    assert!(p.book == vorher);
}

#[test]
fn blatt_zeigt_namen_flaechen_und_regel_und_folgt_der_zeichnung() {
    let mut p = pruefhaus::haus().unwrap();
    Auftrag::Drucken { sichtbar: true }.ausfuehren(&mut p).unwrap();
    let eg = blatt(&p, 0, 100);
    for teil in [
        "A · Wohnung West",
        "Wohnfläche 36,04 m²",
        "Wohnfläche 36,65 m²",
        "Wohnfläche 79,16 m²",
        "Wohnflächenverordnung",
    ] {
        assert!(hat(&eg, teil), "{teil}: {:?}", texte(&eg));
    }
    // Der Name der Wohnung über zwei Ebenen und ihr Balkon stehen auch oben.
    let dg = blatt(&p, 1, 50);
    assert!(hat(&dg, "C · Wohnung Ost") && hat(&dg, "C · Balkon"), "{:?}", texte(&dg));
    // Farbflächen liegen unter den Wänden, also ganz am Anfang.
    assert!(matches!(eg.marks[0], Mark::Path(_, _, w) if w == 0.));

    pruefhaus::trennwand_versetzen(&mut p).unwrap();
    let eg = blatt(&p, 0, 100);
    assert!(hat(&eg, "Wohnfläche 39,89 m²") && hat(&eg, "Wohnfläche 32,80 m²"), "{:?}", texte(&eg));
}

#[test]
fn schilder_ueberdecken_keinen_raumstempel() {
    let mut p = pruefhaus::haus().unwrap();
    Auftrag::Drucken { sichtbar: true }.ausfuehren(&mut p).unwrap();
    for massstab in [50, 100, 200] {
        let d = blatt(&p, 0, massstab);
        let einheiten: Vec<_> = d.marks.iter().filter(|m| matches!(m, Mark::Text(_, _, _, 0xffffff, ..))).collect();
        assert!(!einheiten.is_empty(), "1:{massstab}");
        let rahmen = |m: &Mark| Drawing { marks: vec![m.clone()], ..Default::default() }.bounds();
        let schilder: Vec<Rect> = einheiten.iter().map(|m| rahmen(m)).collect();
        for m in &d.marks {
            let Mark::Text(_, t, _, farbe, ..) = m else { continue };
            // Raumstempel nennen Nummer, Name oder Fläche.
            if *farbe != 0xffffff && (t.starts_with("0.") || t.ends_with("m²")) {
                assert!(schilder.iter().all(|s| !s.intersects(rahmen(m))), "1:{massstab} · {t}");
            }
        }
    }
}

#[test]
fn ohne_platz_nennt_der_hinweis_die_einheit() {
    let mut p = pruefhaus::haus().unwrap();
    let name = "Einheit mit sehr langem Namen im Haus";
    Auftrag::Aendern {
        einheit: 3,
        nummer: Some("WOHNUNG-C-EG-DG".into()),
        name: Some(name.into()),
        nutzung: None,
        lage: None,
    }
    .ausfuehren(&mut p)
    .unwrap();
    Auftrag::Drucken { sichtbar: true }.ausfuehren(&mut p).unwrap();
    // 1,50 m Balkonbreite sind bei 1:200 nur 7,5 mm.
    let d = blatt(&p, 1, 200);
    // Lange Hinweise brechen um und verlieren keinen Namen.
    assert!(hat(&d, "Ohne Platz im Plan (") && texte(&d).join(" ").contains(name), "{:?}", texte(&d));
}

#[test]
fn pdf_enthaelt_die_einheiten_aller_geschosse() {
    let mut p = pruefhaus::haus().unwrap();
    let mut m = p.book.meta.clone();
    (m.lang, m.scale, m.format) = (0, 100, 1);
    let ohne = pdf_all(&p.doc, &p.book, &m).unwrap();
    Auftrag::Drucken { sichtbar: true }.ausfuehren(&mut p).unwrap();
    let mit = pdf_all(&p.doc, &p.book, &m).unwrap();
    // Umlaute und Punkte stehen im PDF als oktale Zeichen.
    let text = |b: &[u8]| String::from_utf8_lossy(b).into_owned();
    let name = "A \\267 Wohnung West";
    assert!(!text(&ohne).contains(name));
    assert!(text(&mit).contains(name));
    assert_eq!(text(&mit).matches("C \\267 Wohnung Ost").count(), 2, "je Geschoss einmal");
    if let Some(ordner) = std::env::var_os("BIM34_BLATT") {
        std::fs::write(std::path::Path::new(&ordner).join("Nutzungseinheiten.pdf"), &mit).unwrap();
    }
}
