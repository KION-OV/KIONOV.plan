use super::*;
use crate::kern::Pt;
use crate::modellkern::fachstand::{ausrichtung::Toleranz, referenz::Quelle};
use crate::stuetze::Auftrag;
use crate::vermessung::System;
use eframe::egui::epaint::Shape;

struct Ordner(PathBuf);
impl Drop for Ordner {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn projekt() -> (Ordner, PathBuf, Plan) {
    let dir = std::env::temp_dir().join(format!("Fachbedienung-{}", local_id()));
    fs::create_dir(&dir).unwrap();
    let path = dir.join("Werkstatt.kplan");
    let mut p = Plan::new(&Context::default());
    p.sample_workshop();
    // Ein Schritt vorab gleicht abgeleitete Angaben des Beispiels ab. Danach
    // ändert eine Stütze nur noch das Tragwerk.
    plankopf(&mut p);
    p.save_to(&path, "kplan").unwrap();
    (Ordner(dir), path, p)
}
fn oeffnen(path: &Path) -> Plan {
    let mut p = Plan::new(&Context::default());
    p.transition(Next::Open(path.into()), false).unwrap();
    p
}
fn stuetze(p: &mut Plan) {
    Auftrag::Stuetzen {
        ebene: 0,
        typ: "S-STB30".into(),
        punkte: vec![Pt::new(-20., -20.)],
        drehung: 0.,
    }
    .ausfuehren(p)
    .unwrap();
}
fn plankopf(p: &mut Plan) {
    let mut b = p.book.clone();
    b.meta.revision.push('B');
    p.commit_all(p.doc.clone(), b, false);
}
#[test]
fn zwei_fenster_vom_schreibrecht_bis_zur_veroeffentlichung() {
    let (_dir, path, mut p) = projekt();
    p.fachmodelle_einrichten().unwrap();
    // Ohne Schreibrecht lässt sich die Datei nicht mehr überschreiben.
    plankopf(&mut p);
    assert!(p
        .save_to(&path, "kplan")
        .unwrap_err()
        .contains("Schreibrecht"));
    let mut p = oeffnen(&path);
    assert!(p.notice.as_ref().unwrap().0.contains("Freigegebener Stand"));
    p.fachmodell_uebernehmen(Fachmodell::Tragwerk, false)
        .unwrap();
    let mut q = oeffnen(&path);
    assert!(q
        .fachmodell_uebernehmen(Fachmodell::Tragwerk, false)
        .unwrap_err()
        .contains("abgewiesen"));
    assert!(q.files.fachmodell_text().is_none());
    q.fachmodell_uebernehmen(Fachmodell::Architektur, false)
        .unwrap();
    stuetze(&mut p);
    p.save_to(&path, "kplan").unwrap();
    assert!(!p.dirty());
    // Ein unveröffentlichter Stand trägt keine Dateirevision.
    assert!(p.files.revision().is_none());
    assert!(oeffnen(&path).book.tragwerk.is_empty());
    p.fachmodell_veroeffentlichen().unwrap();
    assert_eq!(p.files.revision().unwrap().number, 2);
    assert_eq!(oeffnen(&path).book.tragwerk, p.book.tragwerk);
    p.fachmodell_abgeben().unwrap();
    assert!(p.files.fach.zugriff.is_none());
    q.fachmodell_uebernehmen(Fachmodell::Tragwerk, false)
        .unwrap();
    assert_eq!(q.book.tragwerk, p.book.tragwerk);
}
#[test]
fn schritt_an_fremden_daten_wird_zurueckgenommen() {
    let (_dir, _path, mut p) = projekt();
    p.fachmodelle_einrichten().unwrap();
    p.fachmodell_uebernehmen(Fachmodell::Tragwerk, false)
        .unwrap();
    let vorher = p.book.clone();
    plankopf(&mut p);
    assert_ne!(p.book, vorher);
    p.fachmodell_waechter();
    assert_eq!(p.book, vorher);
    assert!(p.back.is_empty() && p.future.is_empty());
    assert!(p.notice.as_ref().unwrap().0.contains("Architektur"));
    stuetze(&mut p);
    p.fachmodell_waechter();
    assert!(!p.book.tragwerk.is_empty());
    assert_eq!(p.back.len(), 1);
}
#[test]
fn wechsel_nur_ohne_offene_aenderungen_und_kopie_loest_das_recht() {
    let (dir, path, mut p) = projekt();
    p.fachmodelle_einrichten().unwrap();
    p.fachmodell_uebernehmen(Fachmodell::Architektur, false)
        .unwrap();
    plankopf(&mut p);
    assert!(p.fachmodell_abgeben().is_err());
    assert!(p
        .fachmodell_uebernehmen(Fachmodell::Elektro, false)
        .is_err());
    let geaendert = p.book.clone();
    let kopie = dir.0.join("Kopie.kplan");
    p.save_to(&kopie, "kplan").unwrap();
    assert!(p.files.fach.zugriff.is_none());
    assert_eq!(modellkern::load(&kopie).unwrap().1, geaendert);
    assert_ne!(modellkern::load(&path).unwrap().1, geaendert);
    // Das Original ist wieder frei.
    let mut q = oeffnen(&path);
    q.fachmodell_uebernehmen(Fachmodell::Architektur, false)
        .unwrap();
    plankopf(&mut q);
    q.save_to(&path, "kplan").unwrap();
    q.fachmodell_verwerfen().unwrap();
    assert_eq!(q.book, modellkern::load(&path).unwrap().1);
}
fn texte(s: &Shape, breite: f32, aus: &mut String) {
    match s {
        Shape::Text(t) => {
            let rechts = t.visual_bounding_rect().right();
            assert!(rechts <= breite, "{} endet bei {rechts}", t.galley.text());
            aus.push_str(t.galley.text());
            aus.push('\n');
        }
        Shape::Vec(v) => v.iter().for_each(|s| texte(s, breite, aus)),
        _ => {}
    }
}
/// Zeichnet den Dialog und liefert alle sichtbaren Texte.
fn bild(ctx: &Context, p: &mut Plan, breite: f32) -> String {
    let mut aus = String::new();
    for frame in 0..3 {
        let eingabe = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(breite, 900.))),
            focused: true,
            time: Some((frame as f64 + 1.) / 30.),
            ..Default::default()
        };
        let o = ctx.run(eingabe, |c| p.fachmodelle_ui(c));
        aus.clear();
        for s in &o.shapes {
            texte(&s.shape, breite, &mut aus);
        }
    }
    aus
}
const BREITEN: [f32; 4] = [1440., 1280., 1024., 720.];

#[test]
fn formatwechsel_wird_vor_dem_einrichten_angekuendigt() {
    assert!(FORMAT_TITEL.contains("Projektformat 3"));
    assert!(FORMAT_HINWEIS.contains("Ältere Programmversionen können sie danach nicht mehr öffnen"));
    let (_dir, path, _) = projekt();
    let ctx = Context::default();
    let mut p = Plan::new(&ctx);
    p.transition(Next::Open(path.clone()), false).unwrap();
    p.open_fachmodelle();
    for breite in BREITEN {
        let t = bild(&ctx, &mut p, breite);
        for s in [FORMAT_TITEL, FORMAT_HINWEIS, "Fachmodelle einrichten"] {
            assert!(t.contains(s), "„{s}“ fehlt bei {breite} in {t}");
        }
    }
    // Das Anzeigen allein wechselt das Format nicht.
    assert!(!fachstand::eingerichtet(&path));
}
#[test]
fn dialog_zeigt_aktuellen_und_veralteten_referenzstand() {
    let (dir, path, mut p) = projekt();
    let bezug = System::example();
    let mut b = p.book.clone();
    b.coordinates = Some(bezug.clone());
    p.commit_all(p.doc.clone(), b, false);
    p.save_to(&path, "kplan").unwrap();
    let quelle = dir.0.join("Architektur.ifc");
    let bericht = dir.0.join("Vermessung.json");
    fs::write(&quelle, b"synthetisch 1").unwrap();
    fs::write(&bericht, &bezug.report().unwrap()[0].1).unwrap();
    let ctx = Context::default();
    let mut p = Plan::new(&ctx);
    p.transition(Next::Open(path.clone()), false).unwrap();
    p.fachmodelle_einrichten().unwrap();
    p.fachmodell_uebernehmen(Fachmodell::Architektur, false)
        .unwrap();
    let toleranz = Toleranz {
        lage_mm: 6.,
        hoehe_mm: 3.,
        beleg: "Synthetische Vorgabe".into(),
    };
    let q = Quelle::lesen(&path, &quelle, Some(&bericht), toleranz).unwrap();
    let z = p.files.fach.zugriff.as_mut().unwrap();
    z.referenz_setzen(Some(q)).unwrap();
    for (inhalt, erwartet) in [
        (b"synthetisch 1", "Referenzstand aktuell"),
        (b"synthetisch 2", "Referenzstand veraltet"),
    ] {
        fs::write(&quelle, inhalt).unwrap();
        p.open_fachmodelle();
        let ende = Instant::now() + Duration::from_secs(20);
        while bild(&ctx, &mut p, 1440.).contains("Referenzstand wird geprüft") {
            assert!(Instant::now() < ende, "Der Vergleich endet nicht.");
            std::thread::sleep(Duration::from_millis(10));
        }
        for breite in BREITEN {
            let t = bild(&ctx, &mut p, breite);
            assert!(t.contains(erwartet), "{erwartet} fehlt bei {breite} in {t}");
            assert!(t.contains("Quelle „Architektur.ifc“"));
            assert!(t.contains("Mit externer Quelle verknüpfen …"));
        }
    }
}
