//! DET-06 · Maße und Texte im Anschlussdetail einzeln versetzen. Die Wege auf
//! dem Papier stehen in `Test/DET-06/Handrechnung.md`.
use super::{
    bedientest::Ui,
    tests::{plan, setzen, vollstaendig},
};
use crate::{
    app::Plan,
    detail::{decode, encode, Cut, CUTS},
    detailstufe::MASSSTAEBE,
    kern::Pt,
    planbuch::detailblatt,
    text::{
        schild::{Ansicht, Handlage, Sichtbar},
        Auftrag,
    },
};
use eframe::egui::{vec2, Event, Modifiers, PointerButton, Pos2, Vec2};
use std::collections::BTreeSet;

fn stelle(cut: Cut) -> usize {
    CUTS.iter().position(|c| *c == cut).unwrap()
}
fn schilder(p: &Plan, cut: Cut, massstab: u32, lang: usize) -> Vec<Sichtbar> {
    detailblatt(&p.doc, &p.book, 10, stelle(cut), massstab, lang).unwrap().schilder
}
fn mit(s: &[Sichtbar], schluessel: &str) -> Sichtbar {
    let treffer: Vec<_> = s.iter().filter(|s| s.schluessel.as_deref() == Some(schluessel)).collect();
    assert_eq!(treffer.len(), 1, "{schluessel}");
    treffer[0].clone()
}

/// Maßstab 1:5: 100 mm nach links und 50 mm nach oben sind auf dem Blatt 20 und
/// 10 mm.
#[test]
fn versetzter_text_wandert_auf_dem_blatt_um_den_gerechneten_weg() {
    let mut p = plan();
    for schluessel in ["detail:kette:schichten:1", "detail:seite:innen", "detail:text:Rohbaukante"] {
        let vorher = mit(&schilder(&p, Cut::Jamb, 5, 0), schluessel);
        assert!(vorher.hand.is_none());
        let grob = mit(&schilder(&p, Cut::Jamb, 10, 0), schluessel);
        let ansicht = Ansicht::Detail { fenster: 10, schnitt: stelle(Cut::Jamb), massstab: 5 };
        let ort = Pt::new(vorher.ort.x - 0.1, vorher.ort.y - 0.05);
        let lage = Handlage { ansicht, schild: schluessel.into(), anker: vorher.anker, ort };
        let schritte = p.back.len();
        Auftrag::SchildVersetzen { id: None, lage }.ausfuehren(&mut p).unwrap();
        assert_eq!(p.back.len(), schritte + 1);
        let neu = mit(&schilder(&p, Cut::Jamb, 5, 0), schluessel);
        let weg = neu.feld.mitte - vorher.feld.mitte;
        assert!((weg - vec2(-20., -10.)).length() < 0.05, "{schluessel}: {weg:?}");
        assert!(neu.hand.is_some() && neu.text == vorher.text, "Der Inhalt kommt aus dem Modell");
        // Die Lage gilt nur für ihren Maßstab.
        let danach = mit(&schilder(&p, Cut::Jamb, 10, 0), schluessel);
        assert!(danach.hand.is_none() && danach.feld.mitte == grob.feld.mitte);
        // Speichern und Laden erhält sie.
        let (_, book) = decode(encode(&p.doc, &p.book).as_bytes()).unwrap();
        assert_eq!(book.texte, p.book.texte);
        p.history(false);
        assert!(p.book.texte.lagen.is_empty());
    }
}

/// Jede Beschriftung hat eine eigene Kennung, unabhängig von der Blattsprache.
#[test]
fn kennungen_sind_eindeutig_und_in_jeder_sprache_gleich() {
    let mut p = plan();
    for ausgearbeitet in [false, true] {
        if ausgearbeitet {
            p.anschlussdetail(&setzen(&p, vollstaendig())).unwrap();
        }
        for cut in [Cut::Sill, Cut::Jamb, Cut::Head] {
            for massstab in MASSSTAEBE {
                let namen = |lang: usize| -> Vec<String> {
                    schilder(&p, cut, massstab, lang).into_iter().filter_map(|s| s.schluessel).collect()
                };
                let de = namen(0);
                let menge: BTreeSet<&String> = de.iter().collect();
                assert_eq!(menge.len(), de.len(), "1:{massstab} {de:?}");
                assert!(!de.is_empty() && de.iter().all(|s| s.starts_with("detail:")), "{de:?}");
                for lang in 1..4 {
                    let andere = namen(lang);
                    assert_eq!(andere.iter().collect::<BTreeSet<_>>(), menge, "1:{massstab} Sprache {lang}");
                }
            }
        }
    }
}

fn ziehen(ui: &mut Ui, von: Pos2, um: Vec2) {
    let taste = |pos, pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    ui.frame(vec![Event::PointerMoved(von)], Modifiers::NONE);
    ui.frame(vec![taste(von, true)], Modifiers::NONE);
    for t in [0.5, 1., 1.] {
        ui.frame(vec![Event::PointerMoved(von + um * t)], Modifiers::NONE);
    }
    ui.frame(vec![taste(von + um, false)], Modifiers::NONE);
    ui.frame(vec![], Modifiers::NONE);
    ui.frame(vec![], Modifiers::NONE);
}

/// Ziehen, Strg+Z und Rechtsklick im Fenster „Anschluss ausarbeiten“.
#[test]
fn ziehen_im_fenster_versetzt_genau_einen_text() {
    let mut ui = Ui::neu();
    ui.oeffnen();
    for _ in 0..3 {
        ui.frame(vec![], Modifiers::NONE);
    }
    let ansicht = Ansicht::Detail { fenster: 10, schnitt: stelle(Cut::Jamb), massstab: 5 };
    let blick = ui.plan.blick(ansicht).expect("Zeichnung").clone();
    let oben = blick.schilder.iter().filter(|s| s.frei && s.schluessel.is_some());
    let s = oben.min_by(|a, b| a.feld.mitte.y.total_cmp(&b.feld.mitte.y)).expect("Beschriftung").clone();
    let name = s.schluessel.clone().unwrap();
    let um = vec2(24., 18.);
    ziehen(&mut ui, s.feld.mitte, um);
    let lagen: Vec<_> = ui.plan.book.texte.lagen.values().cloned().collect();
    assert_eq!(lagen.len(), 1, "{name}");
    assert_eq!((lagen[0].ansicht, lagen[0].schild.as_str()), (ansicht, name.as_str()));
    let je_m = blick.abbildung.je_m;
    let soll = Pt::new(s.ort.x + (um.x / je_m.x) as f64, s.ort.y + (um.y / je_m.y) as f64);
    assert!(lagen[0].ort.dist(soll) < 0.002, "{:?} statt {soll:?}", lagen[0].ort);
    ui.zurueck();
    assert!(ui.plan.book.texte.lagen.is_empty(), "Ein Zug ist ein Schritt");

    ziehen(&mut ui, s.feld.mitte, um);
    let (pos, _) = ui.plan.schild_ort(ansicht, &name).expect("versetzt");
    ui.klick(pos, PointerButton::Secondary);
    assert!(ui.plan.book.texte.lagen.is_empty(), "Rechtsklick ordnet wieder automatisch an");

    // In einem anderen Maßstab steht dieselbe Beschriftung für sich.
    ui.druecke("1:10");
    ui.frame(vec![], Modifiers::NONE);
    let grob = Ansicht::Detail { fenster: 10, schnitt: stelle(Cut::Jamb), massstab: 10 };
    assert!(ui.plan.blick(ansicht).is_none() && ui.plan.blick(grob).is_some());
}
