//! BIM-46 · Körper der 3D-Szene gegen Plan-Rust/Test/BIM-46/Handrechnung.md.
use super::*;
use crate::fensterprobe::wandformbild::{geformt, modell, GEBOGEN, GENEIGT, GERADE};

#[track_caller]
fn nah(a: f64, b: f64, e: f64) {
    assert!((a - b).abs() <= e, "Soll {b}, ist {a}");
}
fn szene(doc: &Doc, book: &Book) -> Scene {
    scene_at(doc, None, Pt::default(), book)
}
/// Inhalt lotrechter Bauteile, die Oberkante steigt längs um `rise`.
fn stehend(sc: &Scene, id: u32) -> f64 {
    let teile = sc.bricks.iter().filter(|b| b.owner == id);
    teile
        .map(|b| {
            let p = b.floor.map(|v| (v.0 as f64, v.1 as f64));
            let grund: f64 = (0..4).map(|i| p[i].0 * p[(i + 1) % 4].1 - p[(i + 1) % 4].0 * p[i].1).sum();
            0.5 * grund.abs() * (b.top - 0.5 * b.rise - b.floor[0].2) as f64
        })
        .sum()
}
fn liegend(sc: &Scene) -> f64 {
    let punkt = |v: V| -> Point { (Pt::new(v.0 as f64, v.1 as f64), v.2 as f64) };
    let t: Vec<[Point; 3]> = sc.volumes.iter().map(|t| t.0.map(punkt)).collect();
    crate::baukoerper::wandform::schichtung::volumen(&t)
}

#[test]
fn gebogene_wand_mit_fenster() {
    let (doc, book) = geformt();
    let sc = szene(&doc, &book);
    // Putz und Dämmung der Laibung liegen in der Öffnung und kommen dazu.
    let w = doc.items.iter().find(|w| w.id == GEBOGEN).unwrap();
    let holes: Vec<_> = doc.items.iter().filter(|o| o.host == GEBOGEN).collect();
    let teile = crate::schichten::einzelwand(&doc, &book, w, &holes).unwrap().teile;
    let laibung: f64 = teile.iter().filter(|t| t.laibung).map(|t| t.volumen()).sum();
    assert!(laibung > 0. && laibung < 0.1);
    nah(stehend(&sc, GEBOGEN), 4.358258 + laibung, 2e-3);
    let mut ohne = doc.clone();
    ohne.items.retain(|i| i.id == GEBOGEN);
    nah(stehend(&szene(&ohne, &book), GEBOGEN), 4.826258, 1e-3);
    // Der Rahmen sitzt im Scheitel, 1 m neben der Zeichenachse.
    let rahmen: Vec<_> = sc.bricks.iter().filter(|b| b.owner == GEBOGEN + 10).collect();
    assert!(!rahmen.is_empty());
    assert!(rahmen.iter().flat_map(|b| b.floor).all(|v| v.1 > 4.7 && v.1 < 5.3 && (v.0 - 3.).abs() < 0.75));
}

#[test]
fn geneigte_wand_ohne_und_mit_fenster() {
    let (mut doc, book) = geformt();
    doc.items.retain(|i| i.id == GENEIGT || i.host == GENEIGT);
    // Mit Fenster bleibt alles zwischen Fuß und versetzter Oberkante.
    let sc = szene(&doc, &book);
    assert!(!sc.volumes.is_empty());
    let y: Vec<f32> = sc.volumes.iter().flat_map(|t| t.0).filter(|v| v.2 < 1e-4 || v.2 > 2.4999).map(|v| v.1).collect();
    let grenze = y.iter().fold([f32::MAX, f32::MIN], |[a, b], &y| [a.min(y), b.max(y)]);
    nah(grenze[0] as f64, -0.15, 1e-4);
    nah(grenze[1] as f64, 0.40, 1e-4);
    // Ohne Fenster bestehen die freien Dreiecke nur aus der Wand.
    doc.items.retain(|i| i.id == GENEIGT);
    nah(liegend(&szene(&doc, &book)), 3., 1e-4);
}

/// Eine Form an anderen Wänden ändert die gerade Wand nicht.
#[test]
fn gerade_wand_bleibt_wie_vorher() {
    let teile = |(doc, book): (Doc, Book)| {
        let sc = szene(&doc, &book);
        let eigen = |id: u32| [GERADE, GERADE + 10].contains(&id);
        let steine: Vec<_> = sc
            .bricks
            .iter()
            .filter(|b| eigen(b.owner))
            .map(|b| (b.owner, b.floor.map(|v| [v.0, v.1, v.2]), b.top, b.rise, b.color))
            .collect();
        let scheiben: Vec<_> =
            sc.panes.iter().filter(|g| eigen(g.owner)).map(|g| g.corners.map(|v| [v.0, v.1, v.2])).collect();
        (steine, scheiben)
    };
    let (vorher, nachher) = (teile(modell()), teile(geformt()));
    assert!(!vorher.0.is_empty() && !vorher.1.is_empty());
    assert!(vorher == nachher);
}

/// BIM-48 · Beim Ausblenden verschwinden auch die Dreiecke ohne Kennung.
#[test]
fn ausgeblendete_wand_hinterlaesst_keine_freien_flaechen() {
    let (doc, book) = geformt();
    let ganz = szene(&doc, &book);
    let anzahl = |id: u32| ganz.freie.iter().filter(|f| f.0 == id).map(|f| f.1.len()).sum::<usize>();
    let (wand, fenster) = (anzahl(GENEIGT), anzahl(GENEIGT + 10));
    assert!(wand > 0 && fenster > 0);
    assert_eq!(wand + fenster, ganz.volumes.len());
    let mut sc = szene(&doc, &book);
    sc.ohne_freie(GENEIGT);
    assert_eq!(sc.volumes.len(), fenster);
    let bereich = ganz.freie.iter().find(|f| f.0 == GENEIGT + 10).unwrap().1.clone();
    let werte = |t: &[([V; 3], Rgb)]| t.iter().map(|(p, f)| (p.map(|v| [v.0, v.1, v.2]), *f)).collect::<Vec<_>>();
    assert!(werte(&sc.volumes) == werte(&ganz.volumes[bereich]));
    sc.ohne_freie(GENEIGT + 10);
    assert!(sc.volumes.is_empty() && sc.freie.is_empty());
}

/// BIM-48 · Gerade Wände liegen an der geneigten an. Zusammen füllen alle vier
/// Wände den Körper aus Plan-Rust/Test/BIM-48/Handrechnung.md.
#[test]
fn stoesse_im_abnahmeraum_schliessen() {
    let (doc, mut book) = crate::fensterprobe::wandformbild::raum_geformt();
    book.house = None;
    let sc = szene(&doc, &book);
    let mut frei = Scene::default();
    for (id, r) in &sc.freie {
        if *id <= 4 {
            frei.volumes.extend_from_slice(&sc.volumes[r.clone()]);
        }
    }
    nah(liegend(&frei) + stehend(&sc, 1), 15.378618, 5e-3);
}
