//! Bedienproben mit wirklichen Zeigerereignissen im eframe-Layout.
use crate::{app::Plan, ausgabe, prueflauf};
#[path = "bereich/probe.rs"]
mod bereichsprobe;
#[path = "typen/familie/bedienprobe.rs"]
mod familienprobe;
#[path = "greifen/bedienprobe.rs"]
mod griffprobe;
#[path = "baukoerper/gruendung/bedienprobe.rs"]
mod gruendungsprobe;
#[path = "atelier/bedienprobe.rs"]
mod renderprobe;
#[path = "flaeche/teilung/probe.rs"]
mod flaechenprobe;
#[path = "entwurf/bedienprobe.rs"]
mod entwurfsprobe;
#[test]
fn schacht_von_der_suche_bis_zum_gemeinsamen_rueckgaengig() {
    for size in [vec2(1440., 900.), vec2(1280., 720.), vec2(720., 640.)] {
        let mut d = Desk::new(size);
        let (doc, b) = crate::typen::probe::residence().unwrap();
        d.p.show_residence(doc.clone(), b.clone());
        d.p.perspective = false;
        d.p.select(None);
        d.p.open_commands();
        d.run(vec![]);
        d.run(vec![]);
        d.run(vec![Event::Text("Körper verschneiden".into())]);
        d.click_front("Körper verschneiden");
        assert!(d.p.cutter.open);
        d.click_front("Zwei Decken");
        d.click_front("Schnitt");
        d.click_front("Grundriss");
        d.click_front("Werkzeug");
        d.click_front("Ergebnis");
        d.click_front(if size.x < 860. {
            "Auftrag"
        } else {
            "Auftrag eingeben"
        });
        d.click_front("Beispieltext");
        d.click_front("Auftrag prüfen");
        d.click_front("Verwerfen");
        assert_eq!(d.p.book, b);
        d.click_front("Auftrag prüfen");
        d.click_front("Bisher");
        d.click_front("Vorschlag");
        d.click_front("In den Entwurf");
        d.click_front("Form prüfen");
        d.click_front("Korrigieren");
        d.click_front("Form prüfen");
        assert_eq!(d.p.doc, doc);
        assert_eq!(d.p.book, b);
        d.click_front("Form übernehmen");
        assert!(!d.p.cutter.open);
        assert_eq!(d.p.doc, doc);
        assert_eq!(d.p.book.cuts.0.len(), 1);
        let q = d.p.book.cuts.0.values().next().unwrap();
        assert_eq!(q.offset, [0.24, -0.08, 0.]);
        assert_eq!(q.targets.len(), 2);
        d.p.history(false);
        assert_eq!(d.p.book, b);
        d.p.history(true);
        assert_eq!(d.p.book.cuts.0.len(), 1);
    }
}
#[test]
fn umformen_von_der_suche_zum_bauteil_und_zurueck() {
    for size in [vec2(1440., 900.), vec2(1280., 720.), vec2(720., 640.)] {
        let mut d = Desk::new(size);
        let (doc, b) = crate::typen::probe::residence().unwrap();
        d.p.show_residence(doc.clone(), b.clone());
        d.p.perspective = false;
        d.p.select(None);
        d.p.open_commands();
        d.run(vec![]);
        d.run(vec![]);
        d.run(vec![Event::Text("Umformen".into())]);
        d.click_front("Umformen");
        assert!(d.p.reshape.open);
        d.click_front("Wände im Anbau");
        assert_eq!(
            d.p.reshape.selection_check(),
            Some(vec![4, 121, 122, 123]),
            "Anbau nicht gewählt · {size:?}"
        );
        d.click_front("Weiter");
        assert_eq!(
            d.p.reshape.selection_check(),
            None,
            "Auswahl noch offen · {size:?}"
        );
        d.click_front(if size.x < 860. {
            "Auftrag"
        } else {
            "Auftrag eingeben"
        });
        d.click_front("Beispieltext");
        d.click_front("Auftrag prüfen");
        d.click_front("Verwerfen");
        assert_eq!(d.p.doc, doc);
        d.click_front("Auftrag prüfen");
        d.click_front("Bisher");
        d.click_front("Vorschlag");
        d.click_front("In den Entwurf");
        d.click_front("Änderung prüfen");
        d.click_front("Korrigieren");
        d.click_front("Änderung prüfen");
        assert_eq!(d.p.doc, doc);
        d.click_front("Änderung übernehmen");
        assert!(!d.p.reshape.open);
        assert_eq!(d.p.doc.items.len(), doc.items.len() + 8);
        d.p.history(false);
        assert_eq!(d.p.doc, doc);
        assert_eq!(d.p.book, b);
        d.p.select(Some(122));
        d.p.open_reshape("");
        if size.x < 860. {
            d.click_front("Maße")
        }
        d.click_front("Drittel");
        d.click_front("Änderung prüfen");
        assert_eq!(d.p.doc, doc);
        assert!(d.p.reshape.open);
        d.click_front("Verlängern");
        d.click_front("Änderung prüfen");
        d.click_front("Änderung übernehmen");
        assert_eq!(d.p.doc.items.len(), doc.items.len());
        let w = crate::app::find(&d.p.doc, 122).unwrap();
        assert!((w.b.y - 8.25).abs() < 1e-8);
        d.p.history(false);
        assert_eq!(d.p.doc, doc);
    }
}
#[test]
fn profilbau_vom_auftrag_zum_geschoss_mit_ruecknahme() {
    for size in [vec2(1440., 900.), vec2(1280., 720.), vec2(720., 640.)] {
        let mut d = Desk::new(size);
        d.p.replace(Default::default(), "Grundriss");
        d.p.open_commands();
        d.run(vec![]);
        d.run(vec![]);
        d.run(vec![Event::Text("Körper aus Profil".into())]);
        d.click_front("Körper aus Profil");
        assert!(d.p.former.open);
        d.click_front("Terrasse");
        d.click_front("Schnitt");
        d.click_front("Querschnitt");
        d.click_front("3D");
        d.click_front(if size.x < 860. {
            "Auftrag"
        } else {
            "Auftrag eingeben"
        });
        d.click_front("Beispieltext");
        d.click_front("Auftrag prüfen");
        d.click_front("Verwerfen");
        assert!(d.p.book.solids.is_empty());
        d.click_front("Auftrag prüfen");
        d.click_front("Bisher");
        d.click_front("Vorschlag");
        d.click_front("In den Entwurf");
        d.click_front("Körper prüfen");
        d.click_front("Korrigieren");
        d.click_front("Körper prüfen");
        assert!(d.p.book.sketches.is_empty());
        d.click_front("Körper übernehmen");
        assert!(!d.p.former.open);
        assert_eq!(d.p.book.solids.0.len(), 1);
        assert_eq!(d.p.book.sketches.0.len(), 1);
        d.p.history(false);
        assert!(d.p.book.sketches.is_empty() && d.p.book.solids.is_empty());
        d.p.history(true);
        assert_eq!(d.p.book.solids.0.len(), 1);
        d.p.open_former("");
        d.click_front("Entfernen …");
        d.click_front("Körper entfernen");
        assert!(d.p.book.solids.is_empty() && !d.p.book.sketches.is_empty());
        d.p.history(false);
        assert_eq!(d.p.book.solids.0.len(), 1)
    }
}
#[test]
fn gelaende_von_suche_bis_freigabe_und_ausgleich() {
    for size in [vec2(1440., 900.), vec2(1280., 720.), vec2(720., 640.)] {
        let mut d = Desk::new(size);
        d.p.replace(Default::default(), "Grundriss");
        d.p.open_commands();
        d.run(vec![]);
        d.run(vec![]);
        d.run(vec![Event::Text("Abtrag und Auftrag".into())]);
        d.click_front("Abtrag und Auftrag");
        d.click_front("Keil laden");
        assert!(d.p.book.site.is_empty());
        d.click_front("Bilanz prüfen");
        d.click_front("Korrigieren");
        assert!(d.p.book.site.is_empty());
        d.click_front("Bilanz prüfen");
        d.click_front("Gelände übernehmen");
        assert!(!d.p.grading.open);
        assert!(!d.p.book.site.is_empty());
        let first = d.p.book.site.clone();
        d.p.prompt = "Plane Gelände mit gleicher Erdmenge, X 2 Prozent, Y -1 Prozent".into();
        d.p.start_ai(&d.c);
        assert!(d.p.job.is_none() && d.p.grading.open);
        d.click_front("Verwerfen");
        d.click_front("Auftrag prüfen");
        d.click_front("Als Planum");
        assert_eq!(d.p.book.site, first);
        d.click_front("Bilanz prüfen");
        d.click_front("Gelände übernehmen");
        assert_ne!(d.p.book.site, first);
        d.p.history(false);
        assert_eq!(d.p.book.site, first);
        d.p.history(false);
        assert!(d.p.book.site.is_empty());
    }
}
use eframe::egui::*;
#[test]
fn profil_masse_polar_mit_tastatur_esc_und_ruecknahme() {
    fn key(d: &mut Desk, key: Key) {
        for pressed in [true, false] {
            d.run(vec![Event::Key {
                key,
                physical_key: Some(key),
                pressed,
                repeat: false,
                modifiers: Modifiers::NONE,
            }]);
        }
        d.run(vec![]);
    }
    for size in [
        vec2(1440., 900.),
        vec2(1280., 720.),
        vec2(1024., 620.),
        vec2(720., 640.),
    ] {
        let mut d = Desk::new(size);
        d.p.replace(Default::default(), "Anbau");
        d.p.open_profiles("");
        for _ in 0..4 {
            d.run(vec![]);
        }
        let first = d.p.profiler.spot(0., 2.);
        d.press(first);
        d.click_front("Maße am Punkt");
        d.run(vec![]);
        d.run(vec![Event::Text("4,25 m".into())]);
        key(&mut d, Key::Tab);
        d.run(vec![Event::Text("17,5°".into())]);
        key(&mut d, Key::Tab);
        d.run(vec![Event::Text("112 cm".into())]);
        key(&mut d, Key::Enter);
        let a = d.p.profiler.values();
        assert_eq!(a.0, 1, "{a:?} {size:?}");
        assert!((a.1 - 1.12).abs() < 1e-10, "{a:?}");
        let goal = [
            4.25 * 17.5f64.to_radians().cos(),
            2. + 4.25 * 17.5f64.to_radians().sin(),
        ];
        assert!(
            (goal[0] - a.2[0]).abs() < 1e-9 && (goal[1] - a.2[1]).abs() < 1e-9,
            "{a:?}"
        );
        d.click_front("Maße am Punkt");
        d.run(vec![]);
        d.run(vec![Event::Text("47".into())]);
        key(&mut d, Key::Escape);
        let b = d.p.profiler.values();
        assert_eq!((b.0, b.1, b.2, b.3), (a.0, a.1, a.2, false), "{b:?}");
        d.click_front("Zurück");
        let b = d.p.profiler.values();
        assert_eq!((b.0, b.1), (0, 0.));
        assert!(d.p.book.sketches.is_empty())
    }
}
#[test]
fn profil_bezug_per_taste_und_klick_ohne_modellaenderung() {
    let mut d = Desk::new(vec2(1280., 720.));
    d.p.replace(Default::default(), "Bezug");
    d.p.open_profiles("");
    for _ in 0..5 {
        d.run(vec![]);
    }
    let q = d.p.profiler.spot(2.5, 1.3);
    d.run(vec![Event::PointerMoved(q)]);
    for pressed in [true, false] {
        d.run(vec![Event::Key {
            key: Key::F,
            physical_key: Some(Key::F),
            pressed,
            repeat: false,
            modifiers: Modifiers::NONE,
        }]);
    }
    let pt = d.p.profiler.reference();
    assert_eq!(pt, Some([2.5, 1.3]));
    d.click_front("Bezug aktiv");
    d.click_front("Bezug lösen");
    assert_eq!(d.p.profiler.reference(), None);
    d.click_front("Bezug");
    d.click_front("Bezugspunkt setzen    F");
    d.press(q);
    assert_eq!(d.p.profiler.reference(), pt);
    assert_eq!(d.p.profiler.values().0, 0);
    assert!(d.p.book.sketches.is_empty());
}

#[test]
fn profil_mit_maus_bogen_loch_bis_zum_gemeinsamen_rueckgaengig() {
    for size in [vec2(1440., 900.), vec2(1280., 720.), vec2(720., 640.)] {
        let mut d = Desk::new(size);
        d.p.replace(Default::default(), "Grundriss");
        d.p.open_commands();
        d.run(vec![]);
        d.run(vec![]);
        d.run(vec![Event::Text("Profile zeichnen".into())]);
        d.click_front("Profile zeichnen");
        assert!(d.p.profiler.open);
        let point = |d: &mut Desk, x: f64, y: f64| {
            for _ in 0..4 {
                d.run(vec![]);
            }
            let pos = d.p.profiler.spot(x, y);
            d.press(pos);
        };
        point(&mut d, 0., 0.);
        point(&mut d, 6., 0.);
        point(&mut d, 6., 2.);
        d.click_front("Bogen");
        point(&mut d, 7., 3.);
        point(&mut d, 6., 4.);
        d.click_front("Linie");
        point(&mut d, 0., 4.);
        d.click_front("Schließen");
        d.click_front("+ Öffnung");
        d.click_front("Kreis");
        point(&mut d, 2., 1.5);
        point(&mut d, 3., 1.5);
        let debug = d.p.profiler.guide();
        assert!(
            debug.contains("Circle") == false && debug.contains("Arc"),
            "{debug}"
        );
        d.click_front("Änderung prüfen");
        assert!(d.p.book.sketches.is_empty());
        d.click_front("Korrigieren");
        d.click_front("Änderung prüfen");
        d.click_front("Profil übernehmen");
        assert!(!d.p.profiler.open);
        let f = &d.p.book.sketches.0.values().next().unwrap().shape;
        assert_eq!(f.holes.len(), 1);
        assert!(
            (f.measure().unwrap().area - 24. + std::f64::consts::PI / 2.).abs() < 1e-8,
            "{debug}"
        );
        d.p.history(false);
        assert!(d.p.book.sketches.is_empty());
        d.p.history(true);
        assert_eq!(d.p.book.sketches.0.len(), 1)
    }
}
#[test]
fn profil_splinegriff_frei_ziehen_und_verwerfen() {
    for size in [vec2(1440., 900.), vec2(1280., 720.), vec2(720., 640.)] {
        let mut d = Desk::new(size);
        d.p.open_profiles("");
        d.click_front(if size.x < 860. {
            "Nische"
        } else {
            "Beispielnische"
        });
        for _ in 0..4 {
            d.run(vec![]);
        }
        let a = d.p.profiler.spot(10. / 3., 6.);
        let b = d.p.profiler.spot(3.2, 6.35);
        let event = |pos, pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        d.run(vec![Event::PointerMoved(a)]);
        d.run(vec![event(a, true)]);
        for i in 1..=7 {
            d.run(vec![Event::PointerMoved(a.lerp(b, i as f32 / 7.))]);
        }
        d.run(vec![event(b, false)]);
        let info = d.p.profiler.guide();
        assert!(info.contains("x: 3.2"), "{info}");
        d.click_front("Zurück");
        assert!(!d.p.profiler.guide().contains("x: 3.2"));
        d.click_front("Abbrechen");
        d.click_front("Verwerfen");
        assert!(!d.p.profiler.open && d.p.book.sketches.is_empty())
    }
}
#[test]
fn profil_aus_auftrag_ohne_modellzugang_erst_nach_pruefung() {
    for size in [vec2(1440., 900.), vec2(1280., 720.), vec2(720., 640.)] {
        let mut d = Desk::new(size);
        d.p.prompt = "Rechteck 6000 x 5000 mm ab X 0 Y 0, Schacht 1300 mm bei X 2000 Y 2000".into();
        d.p.start_ai(&d.c);
        assert!(d.p.profiler.open && d.p.job.is_none());
        d.click_front("Als Entwurf");
        assert!(d.p.book.sketches.is_empty());
        d.click_front("Änderung prüfen");
        assert!(d.p.book.sketches.is_empty());
        d.click_front("Profil übernehmen");
        let s = &d.p.book.sketches.0.values().next().unwrap().shape;
        assert!(
            (s.measure().unwrap().area - 30. + std::f64::consts::PI * 0.65f64.powi(2)).abs() < 1e-8
        );
    }
}
#[test]
fn versatz_von_auftrag_ueber_freigabe_bis_zum_gemeinsamen_rueckgaengig() {
    for size in [vec2(1440., 900.), vec2(1280., 720.), vec2(720., 640.)] {
        let mut d = Desk::new(size);
        let (doc, book) = crate::wohnhaus::project().unwrap();
        d.p.show_residence(doc.clone(), book.clone());
        d.p.open_commands();
        d.run(vec![]);
        d.run(vec![]);
        d.run(vec![Event::Text("Öffnungen versetzen".into())]);
        d.click_front("Öffnungen versetzen");
        assert!(d.p.journal.open);
        d.click_front("Auftrag eingeben");
        d.click_front("Beispieltext");
        d.click_front("Zeilen einsetzen");
        let preview = |d: &mut Desk| {
            d.click_front("Versatz prüfen");
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
            while d.p.journal.checking() {
                assert!(std::time::Instant::now() < deadline);
                d.run(vec![]);
                std::thread::sleep(std::time::Duration::from_millis(15));
            }
        };
        preview(&mut d);
        d.click_front("Korrigieren");
        d.click_front("Abbrechen");
        assert_eq!(d.p.doc, doc);
        assert_eq!(d.p.book, book);
        d.p.prompt =
            "Versetze Fenster 125 um 125 mm zum Wandende und Fenster 57 um 175 mm zum Wandende."
                .into();
        d.p.start_ai(&d.c);
        assert!(d.p.job.is_none() && d.p.journal.open);
        preview(&mut d);
        d.click_front("Gemeinsam übernehmen");
        assert!(!d.p.journal.open);
        assert_eq!(d.p.back.len(), 1);
        assert_eq!(d.p.back[0].row_count(), 2);
        d.p.history(false);
        assert_eq!(d.p.doc, doc);
        assert_eq!(d.p.book, book)
    }
}
#[test]
fn bildausschnitt_ziehen_verwerfen_korrigieren_und_ohne_konto_uebernehmen() {
    for size in [vec2(1440., 900.), vec2(1280., 720.), vec2(720., 640.)] {
        let mut d = Desk::new(size);
        crate::laserscan::dialog::screen(&mut d.p, 56).unwrap();
        let initial = (d.p.doc.clone(), d.p.book.clone());
        d.click_front("Wandansicht");
        let narrow = size.x < 900.;
        if narrow {
            d.click_front("Maße")
        }
        d.click_front("Mit Bild prüfen");
        d.click_front("Fensterbeispiel");
        for _ in 0..5 {
            d.run(vec![]);
        }
        let r =
            d.c.data(|ctx| ctx.get_temp::<Rect>(Id::new("Bildbefund lokal")))
                .unwrap();
        let from = r.min + r.size() * vec2(0.145, 0.12);
        let to = r.min + r.size() * vec2(0.86, 0.83);
        let pulse = |pos, pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        d.run(vec![Event::PointerMoved(from), pulse(from, true)]);
        d.run(vec![Event::PointerMoved(from.lerp(to, 0.3))]);
        d.run(vec![Event::PointerMoved(to)]);
        d.run(vec![pulse(to, false)]);
        let rect =
            d.c.data(|ctx| ctx.get_temp::<[u32; 4]>(Id::new("Bildbefund Auswahl")))
                .unwrap();
        assert!((rect[0] as i32 - 131).abs() <= 1, "{rect:?}");
        assert!((rect[2] as i32 - 644).abs() <= 1, "{rect:?}");
        d.click_front("Ausschnitt prüfen");
        let start = std::time::Instant::now();
        while d.p.scans.busy() {
            d.run(vec![]);
            assert!(start.elapsed().as_secs() < 30, "{}", d.p.scans.state());
            std::thread::sleep(std::time::Duration::from_millis(8));
        }
        if narrow {
            d.click_front("Prüfart wählen")
        }
        d.click_front("Kanten auswerten");
        d.click_front("Vorschlag verwerfen");
        if narrow {
            d.click_front("Prüfart wählen")
        }
        d.click_front("Kanten auswerten");
        d.click_front("Verdeckt");
        d.click_front("In den Entwurf");
        assert_eq!((&d.p.doc, &d.p.book), (&initial.0, &initial.1));
        d.click_front("Änderungen prüfen");
        assert!(d.p.scans.state().is_empty(), "{}", d.p.scans.state());
        d.click_front("Korrigieren");
        d.click_front("Mit Bild prüfen");
        d.click_front("Zur Wand");
        d.click_front("Fenster");
        assert_eq!((&d.p.doc, &d.p.book), (&initial.0, &initial.1));
    }
}
#[test]
fn zwei_geschosse_mit_der_maus_zurueck_und_wieder_vor() {
    for size in [vec2(1440., 900.), vec2(1280., 720.), vec2(720., 640.)] {
        let mut d = Desk::new(size);
        crate::journal::screen(&mut d.p, 63).unwrap();
        d.p.journal = Default::default();
        let state = d.p.record();
        d.p.open_commands();
        d.run(vec![]);
        d.run(vec![]);
        d.run(vec![Event::Text("verlauf".into())]);
        d.click_front("Änderungsverlauf");
        assert!(d.p.journal.open);
        if size.x < 860. {
            d.click_front("Änderungen");
        }
        d.click_front("Schritt zurücknehmen");
        assert_eq!(d.p.revision.current(), 0);
        assert_eq!(d.p.future.len(), 1);
        assert_ne!(d.p.doc, state.doc);
        assert_ne!(d.p.book, state.book);
        d.click_front("Schritt wiederholen");
        assert_eq!(d.p.revision.current(), 1);
        assert_eq!(d.p.back.len(), 1);
        assert_eq!(d.p.doc, state.doc);
        assert_eq!(d.p.book, state.book);
        d.click_front("Zum Plan");
        assert!(!d.p.journal.open)
    }
}
#[test]
fn masskontrolle_aus_dem_feldbuch_und_zum_geprueften_element() {
    for size in [vec2(1440., 900.), vec2(1280., 720.), vec2(720., 640.)] {
        let mut d = Desk::new(size);
        let (doc, book) = crate::wohnhaus::project().unwrap();
        d.p.show_residence(doc.clone(), book);
        d.p.perspective = false;
        d.p.select(Some(122));
        d.navigate("Aufmaß");
        d.click_front("Maßkontrolle");
        assert!(d.p.inspections.open && !d.p.survey.open);
        if size.x < 861. {
            d.click_front("Messort");
        }
        d.click_front("Fertigung    einzeln");
        d.click_front("Feldbuch");
        assert!(!d.p.inspections.open && d.p.survey.open);
        d.click_front("Maßkontrolle");
        d.click_front("Detail    ±5 mm");
        d.click_front("Stand prüfen");
        assert!(d.p.inspections.pending());
        d.click_front("Prüfstand bestätigen");
        assert!(d.p.book.inspections.is_empty());
        d.click_front("Zurück");
        d.click_front("Zeigen #125");
        assert!(!d.p.inspections.open);
        assert_eq!(d.p.sel, Some(125));
        assert_eq!(d.p.doc, doc);
    }
}
#[test]
fn aenderungsfolgen_mit_pruefung_und_ruecknahme() {
    for size in [vec2(1440., 900.), vec2(1280., 720.), vec2(720., 640.)] {
        let mut d = Desk::new(size);
        let (doc, book) = crate::wohnhaus::project().unwrap();
        d.p.show_residence(doc.clone(), book);
        d.p.perspective = false;
        d.p.select(Some(125));
        d.p.open_commands();
        d.run(vec![]);
        d.run(vec![]);
        d.run(vec![Event::Text("folgen".into())]);
        d.click_front("Änderungsfolgen");
        assert!(d.p.impact.open, "{size:?} {:?}", d.p.notice);
        if size.x < 861. {
            d.click_front("Werte");
        }
        d.click_front("Mengen & Kosten");
        d.click_front("Wand prüfen");
        d.click_front("Abbrechen");
        assert!(d.p.book.results.is_empty());
        d.click_front("Wand prüfen");
        d.click_front("Stand bestätigen");
        assert!(!d.p.book.results.is_empty());
        d.click_front("Zum Plan");
        assert!(!d.p.impact.open);
        assert!(d.p.execute(&[crate::kern::Op::Move {
            id: 125,
            dx: 0.,
            dy: 0.125
        }]));
        assert_eq!(d.p.impact_label(125), "Änderungsfolgen prüfen");
        d.p.history(false);
        assert_eq!(d.p.doc, doc);
        assert_eq!(d.p.impact_label(125), "Änderungsfolgen");
        d.p.history(false);
        assert!(d.p.book.results.is_empty());
    }
}
#[test]
fn beleg_aus_dem_aufmass_angewendet_oder_verworfen() {
    for size in [vec2(1440., 900.), vec2(1280., 720.), vec2(720., 640.)] {
        let mut d = Desk::new(size);
        let (doc, book) = crate::wohnhaus::project().unwrap();
        d.p.show_residence(doc.clone(), book.clone());
        d.p.perspective = false;
        d.p.select(Some(122));
        d.navigate("Aufmaß");
        d.click("Bauteilquellen");
        assert!(d.p.sources.open && !d.p.survey.open, "{size:?}");
        d.click("Maß übernehmen");
        d.click("Beleg prüfen");
        assert!(d.p.sources.pending());
        d.click("Korrigieren");
        d.click("Abbrechen");
        d.click("Ja, verwerfen");
        assert!(!d.p.sources.pending());
        assert_eq!(d.p.doc, doc);
        assert!(d.p.book.sources.is_empty());
        d.click("Maß übernehmen");
        d.click("Beleg prüfen");
        d.click("Beleg übernehmen");
        assert!(d.p.sources.open && !d.p.sources.pending());
        assert!(!d.p.book.sources.is_empty());
        assert_eq!(d.p.book.survey, book.survey);
        let i = crate::app::find(&d.p.doc, 122).unwrap();
        assert!((i.a.dist(i.b) - 5.973).abs() < 1e-8);
        d.click("Verlauf");
        d.click("Zum Aufmaß");
        assert!(!d.p.sources.open && d.p.survey.open);
        d.click("Schließen");
        d.p.history(false);
        assert_eq!(d.p.doc, doc);
        assert!(d.p.book.sources.is_empty());
    }
}

#[test]
fn detail_als_wandtyp_laesst_sich_korrigieren_und_ablehnen() {
    let mut d = Desk::new(vec2(1440., 900.));
    let (mut p, brief) = crate::typen::auftrag::initial_plan().unwrap();
    let answer = crate::typen::auftrag::fixture(&brief);
    let was = p.book.clone();
    p.ng.drafts.insert(122, answer);
    p.ng.tab = 1;
    d.p = p;
    d.click("Als Wandtyp prüfen");
    assert!(d.p.types.open && !d.p.ng.open);
    d.click("Zum Detail");
    assert!(d.p.ng.open);
    assert_eq!(was, d.p.book);
    d.click("Als Wandtyp prüfen");
    d.click("Brettsperrholz");
    d.click("Holz-Beton-Verbund");
    d.click("Typ übernehmen");
    assert!(!d.p.types.open && d.p.ng.open);
    assert_eq!(
        d.p.book.walls[&73].material(),
        crate::detail::material::System::TimberComposite
    );
    assert_eq!(d.p.book.walls[&121], was.walls[&121]);
    let last = d.p.book.history.last().unwrap();
    assert!(last.ai && last.edited && last.suggested.is_some());
    d.p.history(false);
    assert_eq!(d.p.book, was);
}
#[test]
fn gemeinsamer_wandtyp_ueber_suche_auswahl_korrektur_und_ruecknahme() {
    for size in [vec2(1440., 900.), vec2(1280., 720.), vec2(720., 640.)] {
        let mut d = Desk::new(size);
        let (doc, book) = crate::wohnhaus::project().unwrap();
        d.p.show_residence(doc, book);
        d.p.select(Some(122));
        d.p.perspective = false;
        let old = d.p.book.clone();
        d.p.open_commands();
        d.run(vec![]);
        d.run(vec![]);
        d.run(vec![Event::Text("Bauteiltyp".into())]);
        d.click("Bauteiltypen");
        assert!(d.p.types.open, "Suche bei {size:?}");
        d.click("Gemeinsamer Wandaufbau");
        d.click("Mauerwerk");
        d.click("Brettsperrholz");
        if size.x < 860. {
            d.click("Bauteile zuordnen");
            d.click("Typ & Maße");
        }
        assert_eq!(d.p.book, old);
        d.click("Typ übernehmen");
        assert!(!d.p.types.open);
        for id in [121, 122, 123] {
            let s = &d.p.book.walls[&id];
            assert_eq!(s.material(), crate::detail::material::System::Clt);
            assert_eq!(s.total(), 320.);
        }
        let now = d.p.book.clone();
        d.p.open_types();
        d.click("Brettsperrholz");
        d.click("Stahlständer");
        d.click("Abbrechen");
        assert_eq!(d.p.book, now);
        d.p.history(false);
        assert_eq!(d.p.book, old);
        d.p.history(true);
        assert_eq!(d.p.book, now);
    }
}

#[test]
fn uebergaenge_im_aufmass_bis_zum_gemeinsamen_keller() {
    for size in [vec2(1440., 900.), vec2(1280., 720.), vec2(720., 640.)] {
        let mut d = Desk::new(size);
        let (doc, b) = crate::wohnhaus::project().unwrap();
        d.p.show_residence(doc, b);
        let old = d.p.book.clone();
        d.navigate("Aufmaß");
        d.click("Übergänge");
        assert!(d.p.bridges.open && !d.p.survey.open);
        d.click("Rundgang laden");
        d.click("Grundriss");
        d.click("Bereiche");
        d.click("Bereich hinzufügen");
        d.click("Eingabe abbrechen");
        d.click("Marken");
        d.click("Marke hinzufügen");
        d.click("Eingabe abbrechen");
        d.click("Bezug");
        d.click("Stand prüfen");
        d.click("Zur Übersicht");
        assert_eq!(d.p.book, old);
        d.click("Zum Aufmaß");
        d.click("Weiter prüfen");
        d.click("Stand prüfen");
        d.click("Übergänge übernehmen");
        let time = std::time::Instant::now();
        while d.p.bridges.open {
            d.run(vec![]);
            assert!(
                time.elapsed().as_secs() < 10,
                "Übernahme nicht abgeschlossen"
            );
            std::thread::sleep(std::time::Duration::from_millis(12));
        }
        assert!(!d.p.book.bridges.is_empty() && d.p.survey.open);
        d.click("Schließen");
        d.p.history(false);
        assert_eq!(d.p.book, old);
    }
}
#[test]
fn bildserie_vom_aufmass_bis_zum_ersten_gespeicherten_stand() {
    fn wait(d: &mut Desk) {
        let t = std::time::Instant::now();
        while d.p.photos.busy() {
            d.run(vec![]);
            assert!(t.elapsed().as_secs() < 120, "{}", d.p.photos.state());
            std::thread::sleep(std::time::Duration::from_millis(32));
        }
    }
    for size in [vec2(1440., 900.), vec2(720., 640.)] {
        let mut d = Desk::new(size);
        let (doc, book) = crate::wohnhaus::project().unwrap();
        d.p.show_residence(doc, book);
        let mut file = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("target")
            .join("Bildpaare");
        std::fs::create_dir_all(&file).unwrap();
        file.push(format!(
            "Probe-{}-{}.kplan",
            size.x,
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        d.p.save_to(&file, "kplan").unwrap();
        let before = d.p.book.clone();
        d.navigate("Aufmaß");
        d.click("Bildfolge");
        assert!(d.p.photos.open && !d.p.survey.open);
        d.click("Bildbeispiel laden");
        wait(&mut d);
        assert!(d.p.photos.pending(), "{}", d.p.photos.state());
        d.click("Raumtiefe");
        d.click("Geometrie berechnen");
        wait(&mut d);
        assert!(!d.p.photos.busy(), "{}", d.p.photos.state());
        d.click("Von oben");
        d.click("Schräg");
        d.click("Ausgleich & Maße");
        d.click("Spuren verfeinern");
        wait(&mut d);
        d.click("Jetzt ausgleichen");
        wait(&mut d);
        d.click("Testmaße laden");
        d.click("Zur Raumtiefe");
        d.click("Flächen");
        d.click("Tiefen berechnen");
        wait(&mut d);
        assert_eq!(d.p.photos.inside(), Some(0), "{}", d.p.photos.state());
        d.click("Gegenprobe");
        wait(&mut d);
        assert!(
            d.p.photos.inside().is_some_and(|c| c > 100),
            "{}",
            d.p.photos.state()
        );
        d.click("Innen");
        d.click("Lücken");
        d.click("Tiefe");
        d.click("Lösen");
        assert!(d.p.photos.inside().is_none());
        d.click("Zur Raumtiefe");
        d.click("Ausgleich & Maße");
        d.click("Ausgleich lösen");
        wait(&mut d);
        d.click("Spuren lösen");
        wait(&mut d);
        d.click("Zur Raumtiefe");
        d.click("Zum Bildpaar");
        d.click("Nächstes");
        d.click("Punkt verwerfen");
        d.click("Punkt wieder aufnehmen");
        d.click("Punkt verwerfen");
        d.click("Bilder");
        d.click("Optik");
        d.click("Vergleich");
        d.click("Raumtiefe");
        d.click("Geometrie berechnen");
        wait(&mut d);
        d.click("Von oben");
        assert_eq!(before, d.p.book);
        d.click("Auswahl prüfen");
        d.click("Zur Auswahl");
        d.click("Zum Aufmaß");
        d.click("Weiter prüfen");
        d.click("Auswahl prüfen");
        d.click("Bildfolge übernehmen");
        wait(&mut d);
        assert!(
            !d.p.photos.open && d.p.survey.open,
            "{}",
            d.p.photos.state()
        );
        assert_eq!(d.p.book.media.len(), 1);
        assert!(!d.p.book.images.is_empty());
        d.click("Schließen");
        d.p.history(false);
        assert_eq!(d.p.book, before);
    }
}
#[test]
fn wohnung_mit_nische_von_der_punktwolke_bis_zum_nachweis() {
    fn wait(d: &mut Desk) {
        let t = std::time::Instant::now();
        while d.p.scans.busy() {
            d.run(vec![]);
            assert!(t.elapsed().as_secs() < 120, "{}", d.p.scans.state());
            std::thread::sleep(std::time::Duration::from_millis(32));
        }
        if d.p.scans.open && d.p.scans.editing() {
            assert!(d.p.scans.state().is_empty(), "{}", d.p.scans.state());
        }
    }
    for size in [vec2(1440., 900.), vec2(1280., 720.), vec2(720., 640.)] {
        let mut d = Desk::new(size);
        let (doc, book) = crate::wohnhaus::project().unwrap();
        d.p.show_residence(doc, book);
        d.p.perspective = false;
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("target")
            .join("Konturprobe");
        std::fs::create_dir_all(&root).unwrap();
        d.p.enable_files(root.join(format!("Station-{}", size.x)));
        let file = root.join(format!(
            "Eingabe-{}-{}.kplan",
            size.x,
            crate::ausgabe::uid()
        ));
        d.p.save_to(&file, "kplan").unwrap();
        let start = (d.p.doc.clone(), d.p.book.clone());
        d.navigate("Aufmaß");
        d.click_front("Laserscans");
        d.click_front("Wohnung mit Nische");
        wait(&mut d);
        d.click_front("Punktwolke");
        wait(&mut d);
        assert!(d.p.scans.has_cloud());
        d.click_front("Flächen");
        d.click_front("Flächen suchen");
        wait(&mut d);
        assert!(d.p.scans.has_surfaces(), "{}", d.p.scans.state());
        d.click_front("Raum ableiten");
        wait(&mut d);
        assert!(d.p.scans.editing(), "{}", d.p.scans.state());
        d.click_front("Wandansicht");
        if size.x < 900. {
            d.click_front("Maße");
        }
        d.click_front("Fenster");
        d.click_front("Lage");
        d.click_front("Grundriss");
        d.click_front("Änderungen prüfen");
        assert!(d.p.scans.state().is_empty(), "{}", d.p.scans.state());
        d.click_front("Korrigieren");
        d.click_front("Zu den Flächen");
        d.click_front("Weiter prüfen");
        assert!(d.p.doc == start.0 && d.p.book == start.1);
        d.click_front("Änderungen prüfen");
        d.click_front("Ich habe Lage, Innenseite, Öffnungen und Annahmen geprüft.");
        d.click_front("Bestand übernehmen");
        wait(&mut d);
        assert!(!d.p.scans.open, "{}", d.p.scans.state());
        assert_eq!(d.p.doc.items.len(), start.0.items.len() + 13);
        assert_eq!(
            d.p.book.volumes.bodies.len(),
            start.1.volumes.bodies.len() + 4
        );
        let id =
            d.p.doc
                .items
                .iter()
                .find(|i| i.id > 130 && i.kind == crate::kern::Kind::Window)
                .unwrap()
                .id;
        assert!(d.p.book.stock.contains(&d.p.book, id));
        d.p.select(Some(id));
        d.p.open_sources(Some(id));
        d.click_front("Mit Scan prüfen");
        wait(&mut d);
        assert!(d.p.scans.editing());
        if size.x < 900. {
            d.click_front("Maße")
        }
        d.click_front(&format!("Zeigen #{id}"));
        assert!(!d.p.scans.open && !d.p.sources.open);
        assert_eq!(d.p.sel, Some(id));
        d.p.history(false);
        assert!(d.p.doc == start.0 && d.p.book == start.1);
    }
}
#[test]
fn laserscans_vom_aufmass_bis_zum_ersten_gespeicherten_stand() {
    fn wait(d: &mut Desk) {
        let t = std::time::Instant::now();
        while d.p.scans.busy() {
            d.run(vec![]);
            assert!(t.elapsed().as_secs() < 120, "{}", d.p.scans.state());
            std::thread::sleep(std::time::Duration::from_millis(32));
        }
    }
    for size in [
        vec2(1440., 900.),
        vec2(1280., 720.),
        vec2(1024., 620.),
        vec2(720., 640.),
    ] {
        let mut d = Desk::new(size);
        let (doc, book) = crate::wohnhaus::project().unwrap();
        d.p.show_residence(doc, book);
        let mut file = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("target")
            .join("Einpassen");
        d.p.enable_files(file.join(format!("Station-{}", size.x)));
        assert!(d.p.files.scan_root().is_some());
        std::fs::create_dir_all(&file).unwrap();
        file.push(format!(
            "Probe-{}-{}.kplan",
            size.x,
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        d.p.save_to(&file, "kplan").unwrap();
        let before = d.p.book.clone();
        d.navigate("Aufmaß");
        d.click("Laserscans");
        assert!(d.p.scans.open && !d.p.survey.open);
        d.click("Beispiel laden");
        wait(&mut d);
        assert!(d.p.scans.pending(), "{}", d.p.scans.state());
        d.click("Punktwolke");
        wait(&mut d);
        assert!(d.p.scans.has_cloud());
        d.click("Vorne");
        d.click("Flächen");
        d.click("Flächen suchen");
        wait(&mut d);
        assert!(d.p.scans.has_surfaces(), "{}", d.p.scans.state());
        d.click("Verwerfen");
        d.click("Einbeziehen");
        d.click("Drei Punkte");
        d.click("Automatisch");
        d.click("Zur Messung");
        d.click("Oben");
        d.click("Scan B");
        wait(&mut d);
        assert!(d.p.scans.has_cloud());
        d.click("Zum Scanvergleich");
        d.click("Punktpaare");
        d.click("In A wählen");
        d.click("Übersicht");
        d.click("Lage");
        d.click("Lokal einsetzen");
        d.click("Ansicht");
        d.click("Einpassen");
        wait(&mut d);
        assert_eq!(before, d.p.book);
        d.click("Stand prüfen");
        d.click("Zurück");
        d.click("Zum Aufmaß");
        d.click("Weiter prüfen");
        d.click("Stand prüfen");
        d.click("Scanstand übernehmen");
        wait(&mut d);
        assert!(!d.p.scans.open && d.p.survey.open, "{}", d.p.scans.state());
        assert_eq!(d.p.book.media.len(), 1);
        assert!(!d.p.book.scans.is_empty());
        d.click("Schließen");
        d.p.history(false);
        assert_eq!(d.p.book, before);
    }
}

#[test]
fn kamera_bildsatz_und_manuelle_werte_per_maus_bis_zur_ruecknahme() {
    let wait = |d: &mut Desk| {
        let start = std::time::Instant::now();
        while d.p.camera.busy() {
            d.run(vec![]);
            assert!(start.elapsed().as_secs() < 80);
            std::thread::sleep(std::time::Duration::from_millis(32));
        }
    };
    for size in [
        vec2(1440., 900.),
        vec2(1280., 720.),
        vec2(1024., 620.),
        vec2(720., 640.),
    ] {
        let mut d = Desk::new(size);
        let (doc, book) = crate::wohnhaus::project().unwrap();
        d.p.show_residence(doc, book);
        let before = (d.p.doc.clone(), d.p.book.clone());
        d.navigate("Aufmaß");
        d.click("Kameraprofil");
        assert!(d.p.camera.open && !d.p.survey.open);
        if size.x == 720. || size.x == 1440. {
            d.click("Beispiel laden");
            assert!(
                d.p.camera.busy() || d.p.camera.pending(),
                "{size:?} · {}",
                d.p.camera.state()
            );
            wait(&mut d);
            assert!(d.p.camera.pending(), "{size:?} · {}", d.p.camera.state());
            d.click("Zum Aufmaß");
            d.click("Weiter prüfen");
            d.click("Profil berechnen");
            wait(&mut d);
            assert_eq!(d.p.book, before.1);
            d.click("Profil übernehmen");
            let profile = d.p.book.cameras.current().unwrap();
            assert!(profile.usable([1280, 960]).is_err());
            assert!(d.p.survey.open && !d.p.camera.open);
            d.click("Kameraprofil");
            d.click("Zum Aufmaß");
            d.click("Schließen");
            d.p.history(false);
            assert_eq!(d.p.book, before.1);
            d.navigate("Aufmaß");
            d.click("Kameraprofil")
        }
        d.click("Werte eingeben");
        d.click("Profil übernehmen");
        assert_eq!(
            d.p.book
                .cameras
                .current()
                .unwrap()
                .usable([1280, 960])
                .unwrap(),
            crate::kamera::Lens::default()
        );
        d.click("Schließen");
        d.p.history(false);
        assert_eq!((&d.p.doc, &d.p.book), (&before.0, &before.1));
    }
}

#[test]
fn vermessung_pruefen_uebernehmen_und_zuruecknehmen() {
    for size in [
        vec2(1440., 900.),
        vec2(1280., 720.),
        vec2(1024., 620.),
        vec2(720., 640.),
    ] {
        let mut d = Desk::new(size);
        let (doc, book) = crate::wohnhaus::project().unwrap();
        d.p.show_residence(doc, book);
        let before = (d.p.doc.clone(), d.p.book.clone());
        d.navigate("Grundstück");
        d.click("Vermessung");
        assert!(d.p.survey_frame.open);
        d.click("Beispiel");
        d.click("Punktliste");
        d.click("Bezug berechnen");
        d.click("Abweichungen");
        d.click("Umrechnen");
        d.click("Gitter → Lokal");
        d.click("Bezug prüfen");
        assert_eq!(d.p.book, before.1);
        d.click("Zurück");
        d.click("Bezug prüfen");
        d.click("Bezug übernehmen");
        assert!(d.p.book.coordinates.is_some());
        assert_eq!(d.p.doc, before.0);
        d.p.history(false);
        assert_eq!(d.p.book, before.1)
    }
}

struct Desk {
    p: Plan,
    c: Context,
    time: f64,
    size: Vec2,
}

#[test]
fn schrank_reihen_im_hausfenster() {
    use crate::moebel::schrank::Task;
    for size in [vec2(1440.,900.),vec2(1280.,720.),vec2(720.,640.)] {
        let c=Context::default();
        let mut p=Plan::new(&c);
        p.cabinet_perspective(false).unwrap();
        p.workspace.inspector=Some(true);
        for line in ["In dieser Spalte vier Regalböden und drei Schubladen unten","Schublade 2 Griff Knopf"] {
            let Some(Task::Done(out))=p.cabinet_task(line,false) else{panic!()};
            out.unwrap();
        }
        let before=p.book.volumes.furniture.clone();
        let Some(Task::Done(out))=p.cabinet_task("Kopiere die zweite Schublade nach oben",false) else{panic!()};
        out.unwrap();
        let after=p.book.volumes.furniture.clone();
        p.undo_cabinet(false).unwrap();
        let Some(Task::Done(out))=p.cabinet_task("Schublade 2 Griff Knopf",false) else{panic!()};
        out.unwrap();
        let mut d=Desk{p,c,time:0.,size};
        for _ in 0..4{d.run(vec![]);}
        d.click_front("Teil ändern");
        d.click_front("Darüber kopieren");
        assert_eq!(before,d.p.book.volumes.furniture);
        d.click_front("Übernehmen");
        assert_eq!(after,d.p.book.volumes.furniture);
        d.p.undo_cabinet(false).unwrap();
        assert_eq!(before,d.p.book.volumes.furniture);
    }
}

#[test]
fn schrank_einzel_im_hausfenster() {
    use crate::moebel::schrank::Task;
    for size in [vec2(1440., 900.), vec2(1280., 720.), vec2(720., 640.)] {
        let c = Context::default();
        let mut p = Plan::new(&c);
        p.cabinet_perspective(false).unwrap();
        p.workspace.inspector = Some(true);
        let Some(Task::Done(out)) = p.cabinet_task("In dieser Spalte drei Schubladen unten",false) else {panic!()};
        out.unwrap();
        let before=p.book.volumes.furniture.clone();
        let Some(Task::Done(out)) = p.cabinet_task("Die zweite Schublade Griff Knopf",false) else {panic!()};
        out.unwrap();
        let mut d=Desk{p,c,time:0.,size};
        for _ in 0..4 { d.run(vec![]); }
        d.front_text("2•");
        if size.x>=1440. {
            d.click_front("Alles wie Spalte");
            d.click_front("Übernehmen");
            assert_eq!(before,d.p.book.volumes.furniture);
        }
        d.click_front("Zur Spalte");
        d.front_text("Fest");
    }
}

#[test]
fn schrank_werkstattkopie_galerie() {
    let c=Context::default();
    let mut p=Plan::new(&c);
    p.asset_demo().unwrap();
    let before=p.book.volumes.furniture.clone();
    let mut d=Desk{p,c,time:0.,size:vec2(1440.,900.)};
    d.click_front("Platten");
    d.click_front("Korpus");
    d.click_front("Werkstattkopie");
    d.front_text("Konstruktion");
    d.click_front("Material");
    d.click_front("‹ Möbel");
    assert!(d.p.furnishing.open);
    d.front_text("3D-Bibliothek");
    d.front_text("CSV kopieren");
    assert_eq!(before,d.p.book.volumes.furniture);
}

#[test]
fn schrank_rueckwand_inspektor() {
    for size in [vec2(1440., 900.), vec2(1280., 720.)] {
        let c = Context::default();
        let mut p = Plan::new(&c);
        p.cabinet_perspective(false).unwrap();
        let Some(crate::moebel::schrank::Task::Done(out))=p.cabinet_task(
            "Plattenstärken Korpus 22 mm und Rückwand 8 mm und Front 20 mm und Regalböden 25 mm",false
        ) else {panic!()};
        out.unwrap();
        p.workspace.inspector = Some(true);
        let before=p.book.volumes.furniture.clone();
        let mut d=Desk{p,c,time:0.,size};
        d.click_front("Rückwand teilen");
        d.click_front("Für Garnica");
        d.click_front("Übernehmen");
        assert_ne!(before,d.p.book.volumes.furniture);
        let Some(crate::moebel::schrank::Task::Done(out))=d.p.cabinet_task("Plattenstärken?",false) else{panic!()};
        assert!(out.unwrap().contains("20 Platten"));
        d.p.undo_cabinet(false).unwrap();
        assert_eq!(before,d.p.book.volumes.furniture);
    }
}

#[test]
fn schrank_vorbereitung_aus_dem_inspektor() {
    for size in [vec2(1440., 900.), vec2(1280., 720.)] {
        let c = Context::default();
        let mut p = Plan::new(&c);
        p.cabinet_perspective(false).unwrap();
        let Some(crate::moebel::schrank::Task::Done(out))=p.cabinet_task(
            "Plattenstärken Korpus 22 mm und Rückwand 8 mm und Front 20 mm und Regalböden 25 mm",false
        ) else {panic!()};
        out.unwrap();
        p.workspace.inspector = Some(true);
        let before=p.book.volumes.furniture.clone();
        let mut d=Desk{p,c,time:0.,size};
        // Der Auftrag über die Plattenstärken hat den Bereich bereits geöffnet.
        d.front_text("Platten am ganzen Möbel");
        d.click_front("Zuschnitt vorbereiten");
        assert!(d.p.has_preparation() && !d.p.furnishing.open);
        d.p.live.open = false;
        // Der Zuschnitt entsteht im Hintergrund. Auf dessen Ende warten.
        let start = std::time::Instant::now();
        while d.p.preparing_cut() {
            assert!(start.elapsed().as_secs() < 30, "Zuschnitt nicht fertig");
            d.run(vec![]);
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        for _ in 0..10 { d.run(vec![]); }
        d.click("Zuschnitt öffnen");
        assert!(d.p.furnishing.open && !d.p.has_preparation());
        d.front_text("Rohplatte · mm");
        d.front_text("19 Teile ohne Träger");
        d.click_front("Garnica · 18 Teile");
        d.front_text("1 Teil ohne Träger");
        d.click_front("Zurück");
        d.front_text("19 Teile ohne Träger");
        d.click_front("‹ Möbel");
        assert!(!d.p.furnishing.open);
        assert_eq!(before,d.p.book.volumes.furniture);
    }
}

#[test]
fn schrank_werkstattkopie_fenster() {
    use crate::moebel::schrank::Task;
    for size in [vec2(1440., 900.), vec2(1280., 720.), vec2(720., 640.)] {
        let c = Context::default();
        let mut p = Plan::new(&c);
        p.cabinet_perspective(false).unwrap();
        p.workspace.inspector = Some(true);
        let before=p.book.volumes.furniture.clone();
        let mut d=Desk{p,c,time:0.,size};
        if size.x>=1440.{
            d.click_front("Platten");
            d.click_front("Werkstattkopie");
        }else{
            let Some(Task::Done(out))=d.p.cabinet_task("Werkstattkopie öffnen",false) else{panic!()};
            out.unwrap();
        }
        assert!(d.p.furnishing.open);
        for _ in 0..4{d.run(vec![]);}
        d.click_front("Material");
        d.click_front("Zuschnitt");
        d.front_text("Rohplatte · mm");
        d.click_front("‹ Möbel");
        assert!(!d.p.furnishing.open);
        assert_eq!(before,d.p.book.volumes.furniture);
    }
}

#[test]
fn schrank_platten_im_hausfenster() {
    for size in [vec2(1440., 900.), vec2(1280., 720.), vec2(720., 640.)] {
        let c = Context::default();
        let mut p = Plan::new(&c);
        p.cabinet_perspective(false).unwrap();
        p.workspace.inspector = Some(true);
        let mut d = Desk { p, c, time: 0., size };
        let before = d.p.book.volumes.furniture.clone();
        d.click_front("Platten");
        d.click_front("Korpus");
        d.click_front("Übernehmen");
        assert_ne!(before, d.p.book.volumes.furniture);
        if size.x>=1440. {d.front_text("CSV kopieren");}
        d.click_front("Platten");
        d.front_text("Fest");
        d.p.undo_cabinet(false).unwrap();
        assert_eq!(before, d.p.book.volumes.furniture);
    }
}

#[test]
fn schrank_stellplatz_im_hausfenster() {
    for size in [vec2(1440., 900.), vec2(1280., 720.), vec2(720., 640.)] {
        let c = Context::default();
        let mut p = Plan::new(&c);
        p.cabinet_perspective(false).unwrap();
        p.workspace.inspector = Some(true);
        let mut d = Desk { p, c, time: 0., size };
        let before = d.p.book.volumes.furniture.clone();
        d.click_front("Stellplatz");
        d.click_front("Stellplatz");
        d.front_text("Fest");
        if size.x >= 1280. {
            d.click_front("Stellplatz");
            d.click_front("Vor");
            d.click_front("Verwerfen");
            assert_eq!(before,d.p.book.volumes.furniture);
            d.front_text("Fest");
        }
    }
}

#[test]
fn schrank_breite_fest_im_hausfenster() {
    for size in [vec2(1440., 900.), vec2(1280., 720.), vec2(720., 640.)] {
        let c = Context::default();
        let mut p = Plan::new(&c);
        p.cabinet_perspective(false).unwrap();
        p.workspace.inspector = Some(true);
        let mut d = Desk { p, c, time: 0., size };
        let before = d.p.book.volumes.furniture.clone();
        d.click_front("Fest");
        d.click_front("Übernehmen");
        assert_ne!(before, d.p.book.volumes.furniture);
        d.click_front("Fest");
        d.click_front("Übernehmen");
        assert_eq!(before, d.p.book.volumes.furniture);
    }
}

#[test]
fn schrank_spalten_menue_im_hausfenster() {
    for size in [vec2(1440., 900.), vec2(1280., 720.)] {
        let c = Context::default();
        let mut p = Plan::new(&c);
        p.cabinet_perspective(false).unwrap();
        p.workspace.inspector = Some(true);
        let mut d = Desk { p, c, time: 0., size };
        let before = d.p.book.volumes.furniture.clone();
        d.click_front("…");
        d.click_front("Leere Spalte links");
        assert_eq!(before, d.p.book.volumes.furniture);
        d.click("Übernehmen");
        assert_ne!(before, d.p.book.volumes.furniture);
        d.front_text("0 Böden · 0 Schubladen");
        d.click("Spalte 2 zurück");
        for _ in 0..6 { d.run(vec![]); }
        assert_eq!(before, d.p.book.volumes.furniture);
        for action in ["Spalte spiegeln", "Spiegelkopie links", "Spiegelkopie rechts"] {
            d.click_front("…");
            d.click_front(action);
            assert_eq!(before, d.p.book.volumes.furniture);
            d.click("Übernehmen");
            assert_ne!(before, d.p.book.volumes.furniture);
            d.click("Spalte 2 zurück");
            for _ in 0..6 { d.run(vec![]); }
            assert_eq!(before, d.p.book.volumes.furniture);
        }
    }
}

#[test]
fn schrank_3d_innenansicht_und_schubladen_im_hausfenster() {
    let c = Context::default();
    let mut p = Plan::new(&c);
    p.cabinet_perspective(false).unwrap();
    let mut d = Desk { p, c, time: 0., size: vec2(1440., 900.) };
    let before = d.p.book.volumes.furniture.clone();
    d.click("Schubladenblock");
    d.click("Verwerfen");
    assert_eq!(before, d.p.book.volumes.furniture);
    d.click("Schubladenblock");
    d.click("Übernehmen");
    assert_ne!(before, d.p.book.volumes.furniture);
    d.front_text("3 Böden · 2 Schubladen");
    d.click("Spalte 2 zurück");
    for _ in 0..6 { d.run(vec![]); }
    assert_eq!(before, d.p.book.volumes.furniture);
}

#[test]
fn raumfahrt_einzelgeschoss_und_auswahl_per_maus_ohne_modellaenderung() {
    let mut d = Desk::new(vec2(1440., 900.));
    d.p.sample_house();
    d.p.select(Some(21));
    let before = (d.p.doc.clone(), d.p.book.clone());
    d.click("Nur Geschoss");
    assert!(d.p.view.single);
    d.click("Alle Geschosse");
    assert!(!d.p.view.single);
    d.click("Zur Auswahl");
    assert!(d.p.view.target.is_some() && d.p.view.single);
    assert_eq!(d.p.sel, Some(21));
    d.click("Übersicht");
    assert!(!d.p.view.single && d.p.view.target.is_none());
    assert_eq!((&d.p.doc, &d.p.book), (&before.0, &before.1));
}

#[test]
fn stapel_vom_gebaeude_aus_pruefen_korrigieren_und_uebernehmen() {
    for size in [
        vec2(1440., 900.),
        vec2(1280., 720.),
        vec2(1024., 620.),
        vec2(720., 640.),
    ] {
        let mut d = Desk::new(size);
        let (doc, book) = crate::wohnhaus::project().unwrap();
        d.p.show_residence(doc, book);
        d.p.perspective = true;
        let before = (d.p.doc.clone(), d.p.book.clone());
        d.click("Geschosse");
        d.click("Geschosse anordnen …");
        assert!(d.p.bau.order.open());
        let review = |d: &mut Desk| {
            d.click("Änderungen prüfen");
            let start = std::time::Instant::now();
            while d.p.bau.order.busy() {
                d.run(vec![]);
                assert!(start.elapsed().as_secs() < 15);
                std::thread::sleep(std::time::Duration::from_millis(2));
            }
        };
        review(&mut d);
        d.click("Zurück");
        review(&mut d);
        d.click("Verwerfen");
        assert!(!d.p.bau.order.open());
        assert_eq!((&d.p.doc, &d.p.book), (&before.0, &before.1));
        d.click("Geschosse");
        d.click("Geschosse anordnen …");
        review(&mut d);
        d.click("Geschoss einfügen");
        assert!(!d.p.bau.order.open());
        assert!(d.p.doc.items.is_empty());
        assert_eq!(d.p.book.house.as_ref().unwrap().datum.ground, 2);
        d.p.history(false);
        assert_eq!((&d.p.doc, &d.p.book), (&before.0, &before.1));
    }
}
impl Desk {
    fn new(size: Vec2) -> Self {
        let c = Context::default();
        let mut p = Plan::new(&c);
        p.sample_output();
        let mut d = Self {
            c,
            p,
            time: 0.,
            size,
        };
        d.run(vec![]);
        d
    }
    fn run(&mut self, events: Vec<Event>) -> FullOutput {
        self.time += 1. / 30.;
        self.c.run(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.size)),
                time: Some(self.time),
                focused: true,
                events,
                ..Default::default()
            },
            |c| self.p.ui(c),
        )
    }
    #[track_caller]
    fn click(&mut self, s: &str) {
        // Nach einem Modalwechsel muss der neue Inhalt einmal vermessen und
        // dann in der endgültigen Fensterposition gezeichnet worden sein.
        for _ in 0..4 {
            self.run(vec![]);
        }
        let out = self.run(vec![]);
        let pos = out
            .shapes
            .iter()
            .find_map(|cs| {
                if let Shape::Text(t) = &cs.shape {
                    let center = t.pos + t.galley.size() * 0.5;
                    if t.galley.text() == s && cs.clip_rect.contains(center) {
                        return Some(center);
                    }
                }
                None
            })
            .unwrap_or_else(|| panic!("Schaltfläche fehlt oder abgeschnitten: {s} bei {:?}, Aufmaß {}, Aufnahmen {}, Bearbeitung {}",self.size,self.p.survey.open,self.p.recordings.open,self.p.recordings.pending()));
        self.press(pos);
    }
    // Bei einer schwebenden Suche kann die gleiche Beschriftung auch in den
    // verdeckten Eigenschaften stehen. Die oberste sichtbare Ebene bedienen.
    #[track_caller]
    fn click_front(&mut self, s: &str) {
        // Wie beim Positionieren mit der Maus erst auf die endgültige
        // Textposition zielen. Ein zentriertes Fenster passt seine Lage
        // noch an, sobald die Höhe der Bildlaufleiste feststeht.
        for _ in 0..4 {
            self.run(vec![]);
        }
        let mut pos = self.front_text(s);
        let mut stable = 0;
        for _ in 0..16 {
            self.run(vec![Event::PointerMoved(pos)]);
            let now = self.front_text(s);
            if now.distance(pos) < 0.51 {
                stable += 1
            } else {
                stable = 0
            }
            pos = now;
            if stable == 3 {
                break;
            }
        }
        assert!(
            stable >= 3,
            "Schaltfläche {s} bewegt sich vor dem Klick bei {:?}",
            self.size
        );
        self.press(pos);
    }
    #[track_caller]
    fn front_text(&mut self, s: &str) -> Pos2 {
        let out = self.run(vec![]);
        out.shapes
            .iter()
            .rev()
            .find_map(|cs| {
                if let Shape::Text(t) = &cs.shape {
                    let center = t.pos + t.galley.size() * 0.5;
                    if t.galley.text() == s && cs.clip_rect.contains(center) {
                        return Some(center);
                    }
                }
                None
            })
            .unwrap_or_else(|| {
                let last = out
                    .shapes
                    .iter()
                    .rev()
                    .filter_map(|cs| match &cs.shape {
                        Shape::Text(t) => Some((t.galley.text(), t.pos, cs.clip_rect)),
                        _ => None,
                    })
                    .take(12)
                    .collect::<Vec<_>>();
                panic!(
                    "Vordergrundschaltfläche {s} bei {:?} nicht gefunden. Letzte Texte {last:?}",
                    self.size
                )
            })
    }
    fn navigate(&mut self, label: &'static str) {
        let id = Id::new(("Ziel", label));
        for pass in 0..2 {
            self.c.data_mut(|d| d.remove::<Rect>(id));
            self.run(vec![]);
            self.run(vec![]);
            if let Some(r) = self.c.data(|d| d.get_temp::<Rect>(id)) {
                assert!(r.is_positive(), "Ziel außerhalb der Leiste {label}");
                self.press(r.center());
                self.run(vec![]);
                return;
            }
            if pass == 0 {
                self.press(pos2(32., 30.));
            }
        }
        panic!("Kein sichtbarer Zugang zu {label}");
    }
    fn press(&mut self, pos: Pos2) {
        self.run(vec![Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            self.run(vec![Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            }]);
        }
    }
}
#[test]
fn id_list_can_be_opened_and_closed() {
    let mut d = Desk::new(vec2(1440., 900.));
    d.click("IFC-Abgleich");
    d.click("Objektkennungen · Format 1");
    assert!(d.p.identity_open);
    d.click("Schließen");
    assert!(!d.p.identity_open);
}
#[test]
fn language_review_cancel_approve_and_undo() {
    let mut d = Desk::new(vec2(1440., 900.));
    d.click("IT");
    assert_eq!(d.p.out.preview.as_ref().unwrap().lang, 1);
    assert_eq!(d.p.book.meta.lang, 0);
    d.click("Verwerfen");
    assert!(d.p.out.preview.is_none());
    d.click("FR");
    d.click("A2");
    d.click("Übernehmen");
    assert_eq!((d.p.book.meta.lang, d.p.book.meta.format), (3, 1));
    d.click("Paket speichern …");
    assert!(d.p.out.package_open);
    d.click("Abbrechen");
    assert!(!d.p.out.package_open);
    d.p.history(false);
    assert!(d.p.out.open);
    assert_eq!(d.p.book.meta.lang, 0);
}
#[test]
fn follow_issue_to_selected_opening_and_return() {
    let mut d = Desk::new(vec2(1024., 620.));
    let issues = prueflauf::issues(&d.p.doc, &d.p.book, &d.p.book.meta);
    assert!(!issues.is_empty());
    d.click(&format!("Prüfliste   {}", issues.len()));
    assert_eq!(d.p.out.tab, 4);
    d.click("Im Plan zeigen");
    assert!(!d.p.out.open);
    assert_eq!(d.p.sel, Some(issues[0].id));
    d.navigate("Planausgabe");
    assert!(d.p.out.open);
    d.click("IFC-Abgleich");
    d.run(vec![]);
    assert!(d.p.out.local.as_ref().unwrap().3.is_ok());
}
#[test]
fn correct_a_door_from_the_issue_list_and_undo() {
    let mut d = Desk::new(vec2(1024., 620.));
    let source = d.p.doc.clone();
    d.click("Prüfliste   6");
    d.click("Anpassen …");
    assert!(d.p.out.fix.is_some());
    d.click("Verwerfen");
    assert!(d.p.out.fix.is_none());
    assert_eq!(d.p.doc, source);
    d.click("Anpassen …");
    d.click("Öffnung ändern");
    assert!(d.p.out.fix.is_none());
    assert_ne!(d.p.doc, source);
    assert_eq!(
        prueflauf::issues(&d.p.doc, &d.p.book, &d.p.book.meta).len(),
        5
    );
    d.p.history(false);
    assert_eq!(d.p.doc, source);
}
#[test]
fn design_workshop_navigation_at_laptop_and_desktop_widths() {
    for w in [1024., 1152., 1280., 1366., 1440., 1700.] {
        let mut d = Desk::new(vec2(w, 720.));
        d.p.sample_workshop();
        d.navigate("Gebäudetechnik");
        assert!(d.p.tech.open, "{w}");
        d.navigate("Planausgabe");
        assert!(d.p.out.open, "{w}");
        d.navigate("Architektur");
        assert!(!d.p.out.open && !d.p.tech.open, "{w}");
        d.click("Mehr");
        d.click_front("Bauteilserie · B");
        assert!(d.p.series.open, "{w}");
        d.click("Abbrechen");
        assert!(!d.p.series.open, "{w}");
        d.click("Mehr");
        d.click_front("Detailserie · J");
        assert!(d.p.campaign.open, "{w}");
        d.click("Maße vorprüfen");
        assert!(d.p.campaign.review, "{w}");
        d.click("Auswahl übernehmen");
        assert_eq!(d.p.book.history.len(), 2, "{w}");
    }
}
#[test]
fn aufmass_aus_arbeitsleiste_oeffnen_messung_entfernen_undo_und_verwerfen() {
    for size in [
        vec2(1440., 900.),
        vec2(1280., 720.),
        vec2(1024., 620.),
        vec2(720., 640.),
    ] {
        let mut d = Desk::new(size);
        let (doc, book) = crate::wohnhaus::project().unwrap();
        let initial = book.survey.clone();
        d.p.show_residence(doc, book);
        d.p.perspective = false;
        d.p.select(Some(125));
        d.navigate("Aufmaß");
        assert!(d.p.survey.open, "{size:?}");
        d.click("Schließen");
        assert!(!d.p.survey.open);
        assert_eq!(d.p.sel, Some(125));
        assert_eq!(d.p.book.survey, initial);
        if size.x >= 1280. {
            d.navigate("Aufmaß");
            d.click("Messung entfernen …");
            d.click("Entfernen vormerken");
            assert!(d.p.survey.pending());
            assert_eq!(d.p.book.survey, initial);
            d.click("Verwerfen");
            assert!(d.p.survey.open);
            d.click("Ja, verwerfen");
            assert!(!d.p.survey.open);
            assert_eq!(d.p.book.survey, initial);
            d.navigate("Aufmaß");
            d.click("Messung entfernen …");
            d.click("Entfernen vormerken");
            d.click("Übernehmen");
            assert!(!d.p.survey.open);
            assert_ne!(d.p.book.survey, initial);
            d.p.history(false);
            assert_eq!(d.p.book.survey, initial);
        }
    }
}
#[test]
fn aufnahmen_pruefen_verwerfen_zuordnen_und_einzeln_zuruecknehmen() {
    use crate::aufnahme::dialog::probe::screen;
    for size in [
        vec2(1440., 900.),
        vec2(1280., 720.),
        vec2(1024., 620.),
        vec2(720., 640.),
    ] {
        let mut d = Desk::new(size);
        let (doc, book) = crate::wohnhaus::project().unwrap();
        d.p.show_residence(doc, book);
        d.p.perspective = false;
        d.p.select(Some(124));
        d.navigate("Aufmaß");
        d.click("Aufnahmen …");
        assert!(d.p.recordings.open, "{size:?}");
        assert!(!d.p.survey.open);
        d.click("Zum Feldbuch");
        assert!(d.p.survey.open);
        d.click("Schließen");
        screen(&mut d.p, &d.c, 10).unwrap();
        d.click("Verwerfen");
        assert!(d.p.book.media.is_empty());
        assert!(!d.p.recordings.pending(), "Nach Verwerfen bei {size:?}");
        d.click("Schließen");
        assert!(!d.p.recordings.open);
        screen(&mut d.p, &d.c, 11).unwrap();
        d.run(vec![]);
        screen(&mut d.p, &d.c, 12).unwrap();
        let initial = d.p.book.survey.clone();
        let original = d.p.doc.clone();
        d.click("Dem Bauteil zuordnen");
        assert_ne!(d.p.book.survey, initial, "{size:?}");
        assert_eq!(d.p.doc, original);
        d.click("Zum Feldbuch");
        d.click("Schließen");
        assert!(!d.p.survey.open);
        d.p.history(false);
        assert_eq!(d.p.book.survey, initial);
        assert_eq!(d.p.doc, original);
        assert_eq!(d.p.book.media.len(), 2);
    }
}
#[test]
fn metadata_persists_without_changing_geometry() {
    let mut d = Desk::new(vec2(1440., 900.));
    let source = d.p.doc.clone();
    d.click("A2");
    d.click("1:100");
    d.click("Übernehmen");
    d.click("Räume");
    assert_eq!(d.p.out.tab, 1);
    assert!(d.p.doc == source);
    let fs = ausgabe::package(&d.p.doc, &d.p.book).unwrap();
    assert_eq!(fs.len(), 7);
    let (_, bytes) = fs.last().unwrap();
    let v: serde_json::Value = serde_json::from_slice(bytes).unwrap();
    assert_eq!(v["project"]["scale"], 100);
    assert_eq!(v["sheets"], 2);
    for ((name, data), entry) in fs.iter().zip(v["files"].as_array().unwrap()) {
        assert_eq!(name, entry["name"].as_str().unwrap());
        assert_eq!(data.len(), entry["bytes"].as_u64().unwrap() as usize);
    }
}
