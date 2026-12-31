//! Vergleich mit selbst gewählten Projektzielen in Millimetern.
use crate::{
    ausgabe::Meta,
    detail::Book,
    kern::{Doc, Kind},
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Issue {
    pub ix: usize,
    pub level: String,
    pub id: u32,
    pub title: String,
    pub actual: String,
    pub target: String,
    pub why: String,
}

// Bei der Breite können Projektion und Abstand derselben Punkte am Zielwert
// minimale Rundungsreste erzeugen. Erst nach dem Vergleich für die UI runden.
const EPS_MM: f64 = 1e-6;

fn mm(value: f64) -> String {
    let raw = format!("{value:.6}");
    let text = raw
        .trim_end_matches('0')
        .trim_end_matches('.')
        .replace('.', ",");
    format!("{text} mm")
}

fn check_floor(doc: &Doc, ix: usize, book: &Book, meta: &Meta, out: &mut Vec<Issue>) {
    for i in &doc.items {
        let (actual, target) = match i.kind {
            Kind::Door if meta.door_mm > 0 => (i.a.dist(i.b) * 1000., meta.door_mm),
            Kind::Window if meta.sill_mm > 0 => (i.sill * 1000., meta.sill_mm),
            _ => continue,
        };
        let gap = f64::from(target) - actual;
        if !gap.is_finite() || gap <= EPS_MM {
            continue;
        }
        let wall = format!("W-{:02}", i.host);
        let diff = mm(gap);
        let (title, why) = if i.kind == Kind::Door {
            (
                format!("Tür T-{:02} · Rohöffnung", i.id),
                format!("Wand {wall}. Die Rohöffnung ist {diff} schmaler als vorgesehen. Die lichte Durchgangsbreite gesondert prüfen."),
            )
        } else {
            let note = if actual.abs() <= EPS_MM {
                format!("Wand {wall}. Das Fenster ist bodentief. Prüfen, ob das Brüstungsziel für diese Öffnung gilt.")
            } else {
                format!("Wand {wall}. Die Fensterunterkante liegt {diff} unter dem Ziel. Bezug ist der fertige Fußboden.")
            };
            (format!("Fenster F-{:02} · Brüstung", i.id), note)
        };
        out.push(Issue {
            ix,
            level: book.level_name(ix),
            id: i.id,
            title,
            actual: mm(actual),
            target: format!("≥ {target} mm"),
            why,
        });
    }
}

/// Die aktive Zeichnung ersetzt den leeren Platzhalter der aktuellen Ebene.
/// Die Objekt-ID bleibt für den direkten Sprung in den Plan erhalten.
pub fn issues(doc: &Doc, book: &Book, meta: &Meta) -> Vec<Issue> {
    let mut list = Vec::new();
    if meta.door_mm == 0 && meta.sill_mm == 0 {
        return list;
    }
    if let Some(h) = &book.house {
        for ix in 0..h.levels.len() {
            check_floor(h.doc(doc, ix), ix, book, meta, &mut list);
        }
    } else {
        check_floor(doc, 0, book, meta, &mut list);
    }
    list.sort_unstable_by_key(|i| (i.ix, i.id));
    list
}

fn one_line(text: &str) -> String {
    let compact = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if compact.is_empty() {
        "–".into()
    } else {
        compact
    }
}

fn goal(v: u32) -> String {
    if v == 0 {
        "aus".into()
    } else {
        format!("mindestens {v} mm")
    }
}

/// Deutschsprachiges Textprotokoll der bereits angezeigten Liste.
pub fn report(list: &[Issue], meta: &Meta) -> String {
    let mut lines = vec![
        "KIONOV.plan · Prüfprotokoll für Türen und Fenster".to_owned(),
        String::new(),
        format!(
            "Projekt    {} · {}",
            one_line(&meta.code),
            one_line(&meta.project)
        ),
        format!(
            "Revision   {} · {}",
            one_line(&meta.revision),
            one_line(&meta.date)
        ),
        format!("Verfasst von {}", one_line(&meta.author)),
        String::new(),
        "Projektziele für alle Ebenen".into(),
        format!("Rohöffnungsbreite der Türen    {}", goal(meta.door_mm)),
        format!("Fensterbrüstung ab Fertigboden    {}", goal(meta.sill_mm)),
        String::new(),
    ];
    if meta.door_mm == 0 && meta.sill_mm == 0 {
        lines.push(
            "Beide Vergleiche sind ausgeschaltet. Es wurde kein Planungsziel geprüft.".into(),
        );
    } else if list.is_empty() {
        lines.push("Für die aktiven Projektziele wurden keine Unterschreitungen gemeldet.".into());
    } else {
        lines.push(format!("Zu prüfende Öffnungen    {}", list.len()));
        for (index, i) in list.iter().enumerate() {
            lines.push(String::new());
            lines.push(format!(
                "{:02} · {} · {}",
                index + 1,
                i.level,
                one_line(&i.title)
            ));
            lines.push(format!(
                "Gezeichnet    {}    Projektziel    {}",
                i.actual, i.target
            ));
            lines.push(one_line(&i.why));
        }
    }
    lines.push(String::new());
    lines.push("Der Vergleich bezieht sich auf die eingezeichneten Öffnungen und die gewählten Projektziele. Er ersetzt keine Normenprüfung oder Freigabe.".into());
    lines.push(String::new());
    lines.join("\r\n")
}

/// Protokoll der Prüfliste, dazu der Stand des Stromlaufplans, wenn er
/// überholt ist (ELT-09).
pub fn protokoll(doc: &Doc, book: &Book, meta: &Meta) -> String {
    let mut text = report(&issues(doc, book, meta), meta);
    if let Some(h) = crate::elektro::stromlauf_hinweis(doc, book) {
        text.push_str(&format!("\r\nElektroplanung\r\n{}\r\n", one_line(&h)));
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        beispiel,
        gebaeude::House,
        kern::{Item, Pt},
    };

    fn goals() -> Meta {
        let mut m = Meta::default();
        m.door_mm = 950;
        m.sill_mm = 800;
        m
    }

    #[test]
    fn targets_are_inclusive_and_can_be_switched_off_separately() {
        let doc = beispiel::haus();
        let mut m = goals();
        let book = Book::default();
        let ids = |m: &Meta| {
            issues(&doc, &book, m)
                .iter()
                .map(|i| i.id)
                .collect::<Vec<_>>()
        };
        assert_eq!(ids(&m), [15, 16, 17, 23]);
        let list = issues(&doc, &book, &m);
        assert_eq!(
            (list[0].actual.as_str(), list[0].target.as_str()),
            ("900 mm", "≥ 950 mm")
        );
        assert!(list[0].why.contains("W-07") && list[0].why.contains("50 mm"));
        assert_eq!(list[3].actual, "150 mm");
        m.door_mm = 0;
        assert_eq!(ids(&m), [23]);
        m.sill_mm = 0;
        assert!(ids(&m).is_empty());
        assert!(report(&[], &m).contains("ausgeschaltet"));
        m.door_mm = 950;
        assert_eq!(ids(&m), [15, 16, 17]);
    }

    #[test]
    fn checks_true_length_and_preserves_a_small_shortfall() {
        let mut doc = Doc {
            items: vec![
                Item {
                    id: 1,
                    b: Pt::new(3., 4.),
                    ..Default::default()
                },
                Item {
                    id: 2,
                    kind: Kind::Door,
                    host: 1,
                    b: Pt::new(0.57, 0.76),
                    height: 2.1,
                    ..Default::default()
                },
                Item {
                    id: 3,
                    kind: Kind::Window,
                    host: 1,
                    a: Pt::new(1.2, 1.6),
                    b: Pt::new(1.8, 2.4),
                    height: 1.2,
                    sill: 0.8,
                    ..Default::default()
                },
            ],
        };
        let m = goals();
        let book = Book::default();
        assert!(issues(&doc, &book, &m).is_empty());
        doc.items[1].b = Pt::new(0.6 * 0.9499, 0.8 * 0.9499);
        doc.items[2].sill = 0.;
        let list = issues(&doc, &book, &m);
        assert_eq!(list[0].actual, "949,9 mm");
        assert!(list[1].why.contains("bodentief"));
    }

    #[test]
    fn all_floors_have_stable_jump_destinations_and_german_report() {
        let mut doc = beispiel::haus();
        let mut house = House::new(&doc).unwrap();
        house.add(&doc, true).unwrap();
        let mut book = Book {
            house: Some(house),
            ..Default::default()
        };
        let mut m = goals();
        m.lang = 2;
        m.project = "Haus\r\nam Hof".into();
        let before = issues(&doc, &book, &m);
        assert_eq!(before.len(), 8);
        let house = book.house.as_mut().unwrap();
        house.switch(&mut doc, 1);
        for issue in &before {
            assert!(house
                .doc(&doc, issue.ix)
                .items
                .iter()
                .any(|i| i.id == issue.id));
        }
        assert_eq!(before, issues(&doc, &book, &m));
        let text = report(&before, &m);
        assert!(text.contains("Haus am Hof") && text.contains("1. OG"));
        assert!(text.contains("Fenster F-23") && text.contains("mindestens 800 mm"));
        assert!(text.contains("keine Normenprüfung"));
        assert!(text.ends_with("\r\n"));
    }
}
