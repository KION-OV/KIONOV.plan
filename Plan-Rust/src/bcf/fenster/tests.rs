//! Bereich „BCF-Aufgaben“. Zeichnen, Zurücknehmen und der Weg über die Datei.
use super::*;
use crate::bcf::{paket::NeuesThema, tests::fremd};
use eframe::egui::epaint::Shape;

const A: &str = "11111111-1111-4111-8111-111111111111";

fn texte(s: &Shape, aus: &mut String) {
    match s {
        Shape::Text(t) => {
            aus.push_str(t.galley.text());
            aus.push('\n');
        }
        Shape::Vec(v) => v.iter().for_each(|s| texte(s, aus)),
        _ => {}
    }
}
fn bild(ctx: &Context, p: &mut Plan, g: Vec2) -> String {
    let mut aus = String::new();
    for frame in 0..3 {
        let eingabe = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, g)),
            focused: true,
            time: Some((frame as f64 + 1.) / 30.),
            ..Default::default()
        };
        let o = ctx.run(eingabe, |c| p.bcf_ui(c));
        aus.clear();
        o.shapes.iter().for_each(|s| texte(&s.shape, &mut aus));
    }
    aus
}
fn status(f: &Fenster) -> String {
    let p = f.paket.as_ref().unwrap();
    let t = p.themen().iter().find(|t| t.guid() == A).unwrap();
    t.status().into()
}
fn schliessen(f: &mut Fenster, ziel: &str) -> bool {
    let a = Aenderung::Status {
        thema: A.into(),
        status: ziel.into(),
    };
    f.aendern(&a, "Prüfung")
}

#[test]
fn bereich_zeigt_thema_status_und_offene_bezuege() {
    let ctx = Context::default();
    let mut p = Plan::new(&ctx);
    p.sample_house();
    p.open_bcf();
    assert!(bild(&ctx, &mut p, vec2(1024., 620.)).contains("BCF-Aufgaben"));
    for v in [Version::V21, Version::V30] {
        p.bcf.laden("Prüfung.bcf".into(), fremd(v)).unwrap();
        for g in [vec2(1024., 620.), vec2(1440., 900.)] {
            let t = bild(&ctx, &mut p, g);
            assert!(p.bcf.open);
            assert_eq!(p.bcf.thema, A);
            for s in [
                "Türlaibung & Wand abstimmen",
                "Offen",
                "Speichern unter …",
                "In 3D zeigen",
            ] {
                assert!(t.contains(s), "{s} fehlt bei {g:?} in {t}");
            }
        }
        assert!(p.bcf.orte.as_ref().unwrap().is_empty());
        assert!(!p.bcf.pending());
    }
}
#[test]
fn aenderung_zuruecknehmen() {
    let mut f = Fenster::default();
    f.laden("x.bcfzip".into(), fremd(Version::V21)).unwrap();
    let vorher = f.paket.as_ref().unwrap().schreiben().unwrap();
    assert!(schliessen(&mut f, "Closed"));
    assert!(!schliessen(&mut f, "Closed"), "Gleicher Status zählt nicht");
    assert!(!f.fehler.is_empty());
    assert_eq!((status(&f).as_str(), f.schritte.len()), ("Closed", 1));
    assert!(f.pending());
    f.zuruecknehmen();
    assert_eq!(status(&f), "Open");
    assert!(!f.pending());
    assert_eq!(f.paket.as_ref().unwrap().schreiben().unwrap(), vorher);
}
#[test]
fn neues_thema_zuruecknehmen_schliesst_das_leere_paket() {
    let mut f = Fenster {
        paket: Some(Paket::neu(Version::V30)),
        ..Default::default()
    };
    let neu = Aenderung::Thema(NeuesThema {
        titel: "Prüfen".into(),
        beschreibung: "Text".into(),
        objekte: Vec::new(),
        kamera: None,
        modell: "Pruefhaus.ifc".into(),
        projekt: "0PruefProjekt000000001".into(),
    });
    assert!(f.aendern(&neu, "Prüfung"));
    f.zuruecknehmen();
    assert!(f.paket.is_none() && !f.pending());
}
#[test]
fn speichern_und_wieder_oeffnen() {
    for v in [Version::V21, Version::V30] {
        let name = format!("kionov-bcf-{}-{}", std::process::id(), v.endung());
        let ordner = std::env::temp_dir().join(name);
        std::fs::create_dir_all(&ordner).unwrap();
        let pfad = ordner.join(format!("Pruefung.{}", v.endung()));
        let mut f = Fenster::default();
        f.laden("x".into(), fremd(v)).unwrap();
        let ziel = f.paket.as_ref().unwrap().statuswerte()[2].clone();
        assert!(schliessen(&mut f, &ziel));
        f.speichern(&pfad).unwrap();
        assert!(!f.pending());
        let bezuege = f.paket.as_ref().unwrap().bezuege().unwrap();
        let mut g = Fenster::default();
        g.oeffnen(&pfad).unwrap();
        assert_eq!(status(&g), ziel);
        assert_eq!(g.paket.as_ref().unwrap().bezuege().unwrap(), bezuege);
        std::fs::remove_dir_all(&ordner).unwrap();
    }
    let mut f = Fenster::default();
    assert!(f.oeffnen(Path::new("\\\\server\\freigabe\\x.bcf")).is_err());
}
