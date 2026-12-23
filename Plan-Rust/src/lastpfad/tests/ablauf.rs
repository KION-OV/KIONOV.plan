//! Aufträge, Rücknahme, Neuberechnung, Speichern und Bedienung.
use super::super::bauteile::Ziel;
use super::super::dialog::{Reiter, Sprung};
use super::*;
use eframe::egui;

fn angabe(waende: Vec<u32>, quelle: &str, stand: &str) -> Auftrag {
    Auftrag::Angeben {
        waende,
        tragend: true,
        quelle: quelle.into(),
        stand: stand.into(),
    }
}

/// Hand und Agent nehmen denselben Weg. Ungültiges ändert nichts, jeder
/// Auftrag ist ein Schritt.
#[test]
fn auftraege_json_ruecknahme_und_ungueltige_eingaben() {
    let mut p = rohbau(4.);
    let eins = angabe(vec![1, 2], "Statik", "Index B");
    p.lastpfad_json(&serde_json::to_string(&eins).unwrap())
        .unwrap();
    let mut q = rohbau(4.);
    eins.ausfuehren(&mut q).unwrap();
    assert_eq!(p.book.lastpfade, q.book.lastpfade);
    let nachher = p.book.lastpfade.clone();
    p.history(false);
    assert!(p.book.lastpfade.is_empty());
    p.history(true);
    assert_eq!(p.book.lastpfade, nachher);
    for falsch in [
        angabe(vec![], "Statik", "Index B"),
        angabe(vec![99], "Statik", "Index B"),
        angabe(vec![1], " ", "Index B"),
        angabe(vec![1], "Statik", ""),
        angabe(vec![1, 2], "Statik", "Index B"),
        Auftrag::Loesen { waende: vec![3] },
        Auftrag::Bereinigen,
        Auftrag::Suchweite {
            meter: Some(f64::NAN),
        },
        Auftrag::Suchweite { meter: Some(50.) },
        Auftrag::Anzeigen { sichtbar: false },
    ] {
        assert!(falsch.ausfuehren(&mut p).is_err(), "{falsch:?}");
        assert_eq!(p.book.lastpfade, nachher);
    }
    for falsch in [
        r#"{"auftrag":"freigeben","waende":[1]}"#,
        r#"{"auftrag":"angeben","waende":[3],"tragend":true}"#,
    ] {
        assert!(p.lastpfad_json(falsch).is_err());
    }
}

/// Die Vorschau rechnet den neuen Stand, das Projekt bleibt unverändert.
#[test]
fn vorschau_aendert_nichts() {
    let p = rohbau(4.);
    let vorher = p.book.lastpfade.clone();
    let v = angabe((1..=10).collect(), "Statik", "Index B")
        .vorschau(&p.doc, &p.book)
        .unwrap();
    assert_eq!(p.book.lastpfade, vorher);
    let offen = |k: &[super::super::auftrag::Kennzahl]| {
        k.iter()
            .find(|k| k.titel == "Wände ohne Angabe")
            .unwrap()
            .wert
    };
    assert_eq!((offen(&v.vorher), offen(&v.nachher)), (10., 0.));
}

/// Eine gelöschte und neu gezeichnete Wand mit derselben Nummer beginnt
/// ungeklärt. Die alte Angabe bleibt sichtbar, bis sie bereinigt wird.
#[test]
fn neue_wand_mit_alter_nummer_ist_ungeklaert() {
    let mut p = abnahme();
    let wand5 = p.doc.items.iter().find(|i| i.id == 5).unwrap().clone();
    let mut doc = p.doc.clone();
    doc.items.retain(|i| i.id != 5);
    p.try_commit_all(doc, p.book.clone(), false).unwrap();
    let mut doc = p.doc.clone();
    doc.items.push(wand5);
    p.try_commit_all(doc, p.book.clone(), false).unwrap();
    let a = stand(&p);
    let w = a.bild.modell.waende.iter().find(|w| w.id == 5).unwrap();
    assert_eq!(w.angabe, None);
    assert_eq!(a.wert("gesamt.waende_ohne_angabe"), 1.);
    assert_eq!(super::super::auftrag::verwaist(&p.doc, &p.book).len(), 1);
    Auftrag::Bereinigen.ausfuehren(&mut p).unwrap();
    assert!(super::super::auftrag::verwaist(&p.doc, &p.book).is_empty());
}

/// Quelle, Einheit und Stand stehen im Lauf. Nur Betroffenes rechnet neu.
#[test]
fn rechenstand_ist_wiederholbar_und_rechnet_gezielt() {
    let mut p = abnahme();
    let vorher = stand(&p);
    assert_eq!(stand(&p).eingaberevision, vorher.eingaberevision);
    let lauf = vorher.rechenstand.ergebnisse["linien_0"].gueltig().unwrap();
    let e = lauf
        .eingaben
        .iter()
        .find(|(k, _)| k.ends_with("/tragend"))
        .unwrap()
        .1;
    assert_eq!(e.herkunft.stand, "Synthetischer Tragwerksplan · 2026-12-23");
    vorher.rechenstand.pruefe().unwrap();
    for r in vorher.rechenstand.ergebnisse.values() {
        let lauf = r.gueltig().expect("alle Schritte gerechnet");
        assert!(reproduziere(lauf, VERFAHREN).unwrap().is_empty());
        assert!(r.lauf.as_ref().unwrap().freigabe.is_none());
    }
    let summe = vorher.rechenstand.ergebnisse["gesamt"].gueltig().unwrap();
    assert!(summe.warnungen.iter().any(|w| w == VORBEHALT));

    stuetze(&mut p, 1, 7., 3.);
    let a = auswerten(&p.doc, &p.book, Some(vorher.rechenstand.clone())).unwrap();
    assert!(a.neu.contains("punkte_1") && a.neu.contains("gesamt"));
    for gleich in ["linien_0", "linien_1", "flaechen_0", "achsen"] {
        assert!(!a.neu.contains(gleich), "{gleich} unnötig gerechnet");
    }
    assert_ne!(a.eingaberevision, vorher.eingaberevision);
}

/// Speichern und Laden. Ältere Projekte haben das Feld nicht.
#[test]
fn speichern_laden_und_alter_bestand() {
    let p = abnahme();
    let path = std::env::temp_dir().join(format!("{}.kplan", crate::ausgabe::uid()));
    crate::modellkern::save(&path, &p.doc, &p.book, None).unwrap();
    let geladen = crate::modellkern::load(&path);
    std::fs::remove_file(path).unwrap();
    let (doc, book, _) = geladen.unwrap();
    assert_eq!(book.lastpfade, p.book.lastpfade);
    let neu = auswerten(&doc, &book, None).unwrap();
    assert_eq!(neu.eingaberevision, stand(&p).eingaberevision);

    let leer = Lastpfade::default();
    assert!(leer.is_empty());
    assert_eq!(serde_json::to_string(&leer).unwrap(), "{}");
    let ohne = serde_json::to_string(&Book::default()).unwrap();
    assert!(!ohne.contains("lastpfade"));
    assert!(serde_json::from_str::<Book>(&ohne)
        .unwrap()
        .lastpfade
        .is_empty());
}

/// Unveränderter Stand kommt aus dem Zwischenspeicher, eine Änderung nicht.
#[test]
fn auswertung_folgt_dem_modell() {
    let mut p = abnahme();
    let a = p.lastpfad_stand().unwrap();
    assert!(std::sync::Arc::ptr_eq(&a, &p.lastpfad_stand().unwrap()));
    stuetze(&mut p, 1, 7., 3.);
    let b = p.lastpfad_stand().unwrap();
    assert_eq!(unterbrechungen(&b).len(), 1);
}

/// Der Sprung wechselt das Geschoss, wählt das Bauteil und trifft die Stelle.
#[test]
fn sprung_zum_bauteil() {
    let mut p = abnahme();
    stuetze(&mut p, 1, 7., 3.);
    assert_eq!(p.book.index(), 0);
    let a = p.lastpfad_stand().unwrap();
    let s = Sprung::zum_befund(&a, einziger(&a));
    assert_eq!(s.ziel, Ziel::Stuetze(1));
    assert!(p.lastpfad_zeigen(s));
    assert_eq!(p.book.index(), 1);
    assert_eq!(p.stuetze.gewaehlt, Some(crate::stuetze::Teil::Stuetze(1)));
    nah(p.center.x, 7., "Mitte x");
    nah(p.center.y, 3., "Mitte y");
    // Der Geschosswechsel ändert die Auswertung nicht.
    assert_eq!(unterbrechungen(&stand(&p)).len(), 1);
}

fn bild(
    c: &egui::Context,
    p: &mut Plan,
    size: egui::Vec2,
    events: Vec<egui::Event>,
) -> egui::FullOutput {
    c.run(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
            events,
            focused: true,
            ..Default::default()
        },
        |c| p.ui(c),
    )
}
/// Mitte eines vollständig sichtbaren Textes.
fn ort(c: &egui::Context, p: &mut Plan, size: egui::Vec2, text: &str) -> Option<egui::Pos2> {
    for _ in 0..4 {
        bild(c, p, size, vec![]);
    }
    bild(c, p, size, vec![]).shapes.iter().rev().find_map(|s| {
        let egui::Shape::Text(t) = &s.shape else {
            return None;
        };
        let r = egui::Rect::from_min_size(t.pos, t.galley.size());
        (t.galley.text() == text
            && s.clip_rect.expand(1.).contains_rect(r)
            && egui::Rect::from_min_size(egui::Pos2::ZERO, size).contains_rect(r))
        .then_some(r.center())
    })
}
fn klick(c: &egui::Context, p: &mut Plan, size: egui::Vec2, text: &str) {
    let pos = ort(c, p, size, text).unwrap_or_else(|| panic!("Nicht sichtbar · {text}"));
    bild(c, p, size, vec![egui::Event::PointerMoved(pos)]);
    for pressed in [true, false] {
        let knopf = egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        bild(c, p, size, vec![knopf]);
    }
    bild(c, p, size, vec![]);
}
/// Prüfhaus an einem gemeinsamen Kontext, damit Schriften geladen sind.
fn am_schirm(c: &egui::Context) -> Box<Plan> {
    let q = rohbau(4.);
    let mut p = Box::new(Plan::new(c));
    p.load_project(q.doc.clone(), q.book.clone(), "STR-01 Prüfhaus");
    p.entry.open = false;
    p
}

/// Vorbehalt, Reiter und die Entscheidung der Vorschau bleiben in allen
/// geforderten Fensterbreiten sichtbar.
#[test]
fn fenster_passt_in_alle_breiten() {
    for size in [
        egui::vec2(1440., 900.),
        egui::vec2(1280., 720.),
        egui::vec2(1024., 620.),
        egui::vec2(720., 640.),
    ] {
        let c = egui::Context::default();
        let mut p = am_schirm(&c);
        p.lastpfad.fenster = true;
        for text in ["Befunde", "Tragende Wände", "Lastpfad", "Tragachsen"] {
            assert!(ort(&c, &mut p, size, text).is_some(), "{text} bei {size:?}");
        }
        assert!(
            ort(&c, &mut p, size, VORBEHALT).is_some(),
            "Vorbehalt bei {size:?}"
        );
        let a = angabe(vec![1], "Statik", "Index B");
        let v = a.vorschau(&p.doc, &p.book);
        p.lastpfad.vorschau = Some((a, v));
        for text in ["Übernehmen", "Verwerfen"] {
            assert!(ort(&c, &mut p, size, text).is_some(), "{text} bei {size:?}");
        }
    }
}

/// Von der Eingabe über die Vorschau bis zur Rücknahme.
#[test]
fn angabe_mit_vorschau_uebernehmen() {
    let c = egui::Context::default();
    let size = egui::vec2(1440., 900.);
    let mut p = am_schirm(&c);
    p.lastpfad.fenster = true;
    p.lastpfad.reiter = Reiter::Waende;
    p.lastpfad.quelle = "Statik".into();
    p.lastpfad.stand = "Index B".into();
    klick(&c, &mut p, size, "Ohne Angabe wählen");
    assert_eq!(p.lastpfad.wahl.len(), 5);
    klick(&c, &mut p, size, "Tragend prüfen");
    assert!(p.book.lastpfade.is_empty(), "Vorschau ändert nichts");
    klick(&c, &mut p, size, "Übernehmen");
    assert_eq!(p.book.lastpfade.angaben.len(), 5);
    assert!(p.lastpfad.vorschau.is_none());
    p.history(false);
    assert!(p.book.lastpfade.is_empty());
}
