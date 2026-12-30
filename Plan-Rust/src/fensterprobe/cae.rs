//! Kurze native Fensterprobe für die gemeinsamen Ansichten.
//! Verwendet die vorhandenen Referenzgebäude und ausschließlich lokale Eingaben.
use super::{buerobild, hotelbild, referenzbild, stabmodellbild, umbaubild};
use crate::app::Plan;

pub(super) const NAMEN: [&str; 7] = [
    "Wohnhaus-F13",
    "Wohnhaus-Detail",
    "Umbau-W42",
    "Hotel-Restaurant",
    "Buero-Vergleich",
    "Buero-Traeger",
    "Buero-beweglich",
];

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
        _ => return,
    }
    p.notice = None;
}
