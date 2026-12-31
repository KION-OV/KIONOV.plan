//! Kurze native Fensterprobe für die gemeinsamen Ansichten.
//! Verwendet die vorhandenen Referenzgebäude und ausschließlich lokale Eingaben.
use super::{buerobild, hotelbild, referenzbild, stabmodellbild, umbaubild};
use crate::app::Plan;

pub(super) const NAMEN: [&str; 10] = [
    "Wohnhaus-F13",
    "Wohnhaus-Detail",
    "Umbau-W42",
    "Hotel-Restaurant",
    "Buero-Vergleich",
    "Buero-Traeger",
    "Buero-beweglich",
    "Wohnhaus-Anschluesse",
    "Wohnhaus-Gruppe",
    "Hotel-Profil",
];

/// Für eine einzelne Sichtprüfung gezielt nur die benannte Aufnahme schreiben.
pub(super) fn einzelbild() -> Option<usize> {
    let name = std::env::args_os()
        .find_map(|s| s.to_str()?.strip_prefix("--cae-nur=").map(str::to_owned))?;
    Some(
        NAMEN
            .iter()
            .position(|&n| n == name)
            .expect("Unbekanntes CAE-Bild"),
    )
}
pub(super) fn vorbereiten(p: &mut Plan, c: &Context, ix: usize, breite: u32) {
    screen(p, ix, breite);
    if ix == 2 {
        let key = crate::tragangaben::wand(&p.book, 42);
        let befund = p.tragwerk_bereitstellen(c).expect("Umbau einlesen")
            .wandbefund(&key).expect("Offener Wandbefund");
        p.tragbefund_zeigen(befund).expect("W42 aus der Netzprüfung");
        p.rahmen.cae.tragliste.geschossprobe(&p.doc, &p.book);
        assert_eq!(p.sel, Some(42));
        assert!(p.rahmen.cae.tragliste.markiert(&key, p.modellrevision()));
    }
    if ix == 5 {
        assert!(p.stabmodell.sprung_vergleichen(c, 3.), "Lastsprung an T-01");
        let vorher = p.stabmodell.station(c).expect("Gewählte Laststation");
        let bytes = serde_json::to_vec(&vorher).unwrap();
        let neu = Context::default();
        let fall = p.stabmodell.fall;
        p.stabmodell
            .stelle_setzen(&neu, fall, Some(serde_json::from_slice(&bytes).unwrap()));
        assert_eq!(
            p.stabmodell.station(&neu),
            Some(vorher),
            "Beide Seiten des Lastsprungs"
        );
    }
    if std::env::args_os().any(|a| a == "--cae-fenster") {
        p.analysis.liste_frei = ix == 3;
        p.stabmodell.separat = ix == 5;
    }
}

pub(super) fn screen(p: &mut Plan, ix: usize, breite: u32) {
    match ix {
        0 => {
            referenzbild::screen(p, 4);
            assert!(p.objekt_zeigen(p.book.index(), Some(13), true));
            if breite >= 1440 {
                p.drei_ansichten();
            }
            p.rahmen.cae.daten = Some(breite >= 1440);
        }
        1 => {
            p.single_plan();
            p.rahmen.cae.detail = true;
            p.rahmen.cae.daten = Some(true);
            p.rahmen
                .cae
                .merken(&p.book, p.edit.as_ref().unwrap(), p.modellrevision());
        }
        2 => {
            umbaubild::screen(p, 4);
            assert!(p.objekt_zeigen(p.book.level(42), Some(42), true));
            p.rahmen.cae.daten = Some(true);
            p.rahmen.cae.rollen = true;
        }
        3 => {
            hotelbild::screen(p, 3);
            p.open_analysis();
            let (_, id, _) = p
                .book
                .rooms
                .linked_labels()
                .find(|(_, _, info)| info.name.contains("Restaurant"))
                .expect("Restaurant");
            assert!(p.analysis.raum_waehlen(id));
        }
        4 => {
            buerobild::screen(p, 3);
            p.open_analysis();
            p.analysis.beispielvergleich().expect("Büro · Hülle");
        }
        5 => stabmodellbild::screen(p, 0),
        6 => stabmodellbild::screen(p, 2),
        7 => {
            super::huellenbild::screen(p, 1);
            let stand = p.gebaeudehuelle.stand().expect("Hüllstand");
            assert!(!stand.anschluesse.is_empty());
            if let Some(a) = stand
                .anschluesse
                .iter()
                .find(|a| a.bauteil().is_some_and(|(_, id)| id == 13))
            {
                p.gebaeudehuelle.anschluss_zeigen(a.ix, 13);
            }
        }
        8 => {
            referenzbild::screen(p, 4);
            p.rahmen.cae.daten = Some(true);
            p.gruppenprobe(&[9, 10, 12, 3], "81,5 cm")
                .expect("Brüstung im Wohnhaus");
        }
        9 => {
            hotelbild::screen(p, 3);
            p.hotelprofil_probe();
        }
        _ => return,
    }
    p.notice = None;
}

use eframe::egui::{Context, Event, Id, Key, Modifiers, ViewportClass, ViewportId};
use std::path::Path;

/// Eframe reicht raw_input_hook nur an das Hauptfenster durch. Für das
/// unmittelbare Fenster erfolgt die Tasteneingabe daher in dessen eigenem
/// Ereignisstrom, noch vor der Auswertung durch die Tabelle.
pub(crate) fn eingabe(c: &Context, klasse: ViewportClass) {
    let id = Id::new("Fensterprobe.Tabelle");
    let Some(key) = c.data_mut(|d| {
        let key = d.get_temp::<Key>(id);
        if key.is_some() {
            d.remove::<Key>(id);
        }
        key
    }) else {
        return;
    };
    assert!(klasse == ViewportClass::Immediate);
    assert_ne!(c.viewport_id(), ViewportId::ROOT);
    let modifiers = if key == Key::Enter {
        Modifiers::CTRL
    } else {
        Modifiers::NONE
    };
    c.input_mut(|i| {
        i.events.push(Event::Key {
            key,
            physical_key: Some(key),
            pressed: true,
            repeat: false,
            modifiers,
        })
    });
}

pub(super) fn fenster(p: &mut Plan, c: &Context, n: usize, dir: &Path) -> bool {
    let id = Id::new("Fensterprobe.Tabelle");
    let ort = id.with("Kamera");
    match n {
        4 => {
            assert_eq!(p.sel, Some(13));
            p.anordnung_merke(c);
            let bytes = serde_json::to_vec(&p.workspace.anordnung).unwrap();
            std::fs::write(dir.join("Arbeitsplatz.json"), bytes).unwrap();
            p.rahmen.cae.daten = Some(true);
            p.rahmen.cae.separat = true;
        }
        6 => c.data_mut(|d| d.insert_temp(id, Key::ArrowDown)),
        8 => {
            assert!(
                p.sel.is_some() && p.sel != Some(13),
                "Auswahl im zweiten Fenster"
            );
            c.data_mut(|d| d.insert_temp(id, Key::Enter));
        }
        10 => {
            assert!(!p.rahmen.cae.separat, "Zurück im Hauptfenster");
            p.letzte_auswahl();
            assert_eq!(p.sel, Some(13));
            p.rahmen.cae.separat = true;
            p.rahmen.cae.detail = true;
            p.rahmen.cae.detail_frei = true;
        }
        13 => {
            p.fenster_zurueck();
            assert!(!p.rahmen.cae.separat && !p.rahmen.cae.detail_frei);
            p.workspace.anordnung = Default::default();
            p.anordnen(c, true);
            assert!(!p.rahmen.cae.detail);
            p.workspace.anordnung =
                serde_json::from_slice(&std::fs::read(dir.join("Arbeitsplatz.json")).unwrap())
                    .unwrap();
            p.anordnen(c, false);
        }
        17 => {
            c.data_mut(|d| d.insert_temp(ort, (p.center, p.scale)));
            if p.section.panes.anordnung().1 {
                p.section.panes.maximieren(true);
            }
        }
        20 => {
            p.section.panes.alle_zeigen();
        }
        24 => {
            let (mitte, skala) = c
                .data(|d| d.get_temp::<(crate::kern::Pt, f32)>(ort))
                .unwrap();
            assert_eq!(p.sel, Some(13));
            assert!(
                p.center.dist(mitte) < 0.001 && (skala - p.scale).abs() < 0.01,
                "Kamera nach Rückkehr"
            );
            std::fs::write(dir.join("Fenster.txt"),format!("Viewport Immediate · Auswahl per Pfeiltaste · Strg+Enter · F13 · Rückholen und Layout · Kamera {skala} · Dreiteilung {}",p.section.panes.anordnung().1)).unwrap();
            p.scale = skala * 0.6;
            p.fit = false;
        }
        27 => {
            masse(p, dir, 2);
            let (mitte, skala) = c
                .data(|d| d.get_temp::<(crate::kern::Pt, f32)>(ort))
                .unwrap();
            p.center = mitte;
            p.scale = skala;
            p.fit = false;
        }
        _ => {}
    }
    n < 30
}

pub(super) fn masse(p: &Plan, dir: &Path, ix: usize) {
    let ziele = &p.masse.ziele;
    for (j, (r, _)) in ziele.iter().enumerate() {
        assert!(
            !ziele[..j].iter().any(|(s, _)| s.intersects(*r)),
            "Überlappende Maßtexte"
        );
    }
    std::fs::write(
        dir.join(format!("Masse-{ix}.txt")),
        format!("{} Maßkapseln ohne Überschneidung", ziele.len()),
    )
    .unwrap();
}
