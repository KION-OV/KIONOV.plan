//! Ergebnis, ungeklärte Angaben und Weg im Grundriss, dazu die Bedienung in
//! allen Fensterbreiten. Punkte und Strecken wie im Prüfnetz.
use super::bedienung::{Tisch, GROSS, NULL};
use super::modell::eingaben;
use super::*;
use crate::app::{TEAL, WARNUNG};
use crate::trinkwasser::fenster::Tat;
use eframe::egui::*;

const GROESSEN: [Vec2; 4] = [
    GROSS,
    Vec2::new(1280., 720.),
    Vec2::new(1024., 620.),
    Vec2::new(720., 640.),
];

/// Hervorgehobene Strecken des Wegs.
fn weglinien(formen: &[Shape]) -> Vec<[Pos2; 2]> {
    formen
        .iter()
        .filter_map(|s| match s {
            Shape::LineSegment { points, stroke } if stroke.color == TEAL && stroke.width == 5. => {
                Some(*points)
            }
            _ => None,
        })
        .collect()
}
fn hat_text(formen: &[Shape], text: &str) -> bool {
    formen
        .iter()
        .any(|s| matches!(s, Shape::Text(t) if t.galley.text() == text))
}

#[test]
fn ergebnis_nennt_die_unguenstigste_entnahmestelle_und_den_weg() {
    let mut t = Tisch::neu(GROSS);
    t.p.trinkwasser_ausfuehren(&eingaben()).unwrap();
    t.p.trinkwasser_oeffnen();
    for text in [
        "Alle Eingaben belegt",
        "Reserve 204,56 kPa",
        "Weg im Grundriss: Punkte 1 > 2 > 3 > 6 · 29,00 m",
    ] {
        assert!(t.sieht(text), "{text}");
    }
    t.klick("Teilstrecken");
    // Strecke 7: 1440 l/h, 2500 Pa/m, 25 kPa Reibung und 7,92 kPa einzeln.
    for text in ["7 · 1 > 2", "1440", "2500", "25,00", "7,92", "32,92"] {
        assert!(t.sieht(text), "{text}");
    }
}

#[test]
fn grundriss_hebt_den_weg_hervor() {
    let mut t = Tisch::neu(GROSS);
    t.p.trinkwasser_ausfuehren(&eingaben()).unwrap();
    assert!(t.grundriss().is_empty(), "Fenster ist noch zu");
    t.p.trinkwasser_oeffnen();
    let [a, b, c, d] = [0., 10., 25., 30.].map(|x| NULL + vec2(x * 20., 0.));
    let formen = t.grundriss();
    // Strecke 11 steigt lotrecht und erscheint als Kreis an Punkt 3.
    assert_eq!(weglinien(&formen), [[a, b], [b, c]]);
    assert!(formen
        .iter()
        .any(|s| matches!(s, Shape::Circle(k) if k.center == c && k.stroke.color == TEAL)));
    assert!(hat_text(&formen, "Ungünstigste Entnahmestelle 6"));
    assert!(hat_text(&formen, "Reserve 204,6 kPa"));

    // Eine andere Entnahmestelle zeigt ihren eigenen Weg.
    t.p.trinkwasser_tat(Tat::Entnahme(Some(FERN)));
    let formen = t.grundriss();
    assert_eq!(weglinien(&formen), [[a, b], [b, c], [c, d]]);
    assert!(hat_text(&formen, "Entnahmestelle 5"));
    t.p.trinkwasser_tat(Tat::Entnahme(None));
    assert_eq!(weglinien(&t.grundriss()).len(), 2);
}

#[test]
fn fehlende_quelle_bleibt_sichtbar_ungeklaert() {
    let mut t = Tisch::neu(GROSS);
    let ohne: Vec<Vorgang> = eingaben()
        .into_iter()
        .filter(|v| !matches!(v, Vorgang::DurchflussBelegen { entnahme, .. } if *entnahme == NAH))
        .collect();
    t.p.trinkwasser_ausfuehren(&ohne).unwrap();
    t.p.trinkwasser_oeffnen();
    for text in [
        "Ungeklärt · 1 offen",
        "Vorläufig, Angaben sind ungeklärt.",
        "• Entnahmestelle 4 · Durchfluss ohne Quelle.",
    ] {
        assert!(t.sieht(text), "{text}");
    }
    assert!(hat_text(&t.grundriss(), "Reserve 204,6 kPa · ungeklärt"));
    // Der unbelegte Durchfluss läuft durch die Strecken 7 und 8.
    t.klick("Teilstrecken");
    assert_eq!(t.orte("Quelle fehlt").len(), 2);
    assert_eq!(t.orte("belegt").len(), 3);
    t.klick("Entnahmestellen");
    assert_eq!(t.orte("fehlt").len(), 1);
}

#[test]
fn ring_ist_ungeklaert_und_hat_keinen_weg() {
    let mut t = Tisch::neu(GROSS);
    t.p.trinkwasser_ausfuehren(&eingaben()).unwrap();
    let neu = t.ring();
    t.p.trinkwasser_oeffnen();
    assert!(t.sieht("Ungeklärt · Ring im Netz"));
    assert!(t.sieht("Ungeklärt"));
    t.p.trinkwasser_tat(Tat::Entnahme(Some(FERN)));
    let formen = t.grundriss();
    assert!(weglinien(&formen).is_empty());
    assert!(hat_text(&formen, "Ring · ungeklärt"));
    assert!(formen.iter().any(
        |s| matches!(s, Shape::LineSegment { stroke, .. } if stroke.color == WARNUNG && stroke.width == 4.)
    ));
    // Strecken 8, 9, 10 und die neue bilden den Ring.
    let a = &t.p.trinkwasser.bild.as_ref().unwrap().straenge[0];
    assert!(a
        .offen
        .iter()
        .any(|z| z.contains(&format!("Ring über Strecken 8, 9, 10, {neu}"))));
    t.klick("Teilstrecken");
    assert_eq!(t.orte("Ring").len(), 4);
}

#[test]
fn esc_schliesst_und_der_entwurf_bleibt_vorgemerkt() {
    let mut t = Tisch::neu(GROSS);
    t.vorschlag(&eingaben());
    let ort = t.orte("Verwerfen")[0];
    t.bild(vec![Event::PointerMoved(ort)], Modifiers::NONE);
    t.taste(Key::Escape, false);
    assert!(!t.p.trinkwasser.offen);
    assert!(t.p.trinkwasser.pending());
    assert!(t.p.book.trinkwasser.is_empty());
    t.p.trinkwasser_oeffnen();
    assert!(t.sieht("Übernehmen"));
}

#[test]
fn bedienung_bleibt_in_allen_breiten_erreichbar() {
    for groesse in GROESSEN {
        let mut t = Tisch::neu(groesse);
        t.vorschlag(&eingaben());
        for text in [
            "Übernehmen",
            "Verwerfen",
            "Ergebnis",
            "Teilstrecken",
            "Entnahmestellen",
            "Rohre",
            "Versorgung",
            "Ungünstigste Entnahmestelle",
        ] {
            assert!(t.sieht(text), "{text} bei {groesse:?}");
        }
        t.klick("Teilstrecken");
        for text in ["Strecke", "Stand", "7 · 1 > 2"] {
            assert!(t.sieht(text), "{text} bei {groesse:?}");
        }
        t.klick("Übernehmen");
        t.klick("Versorgung");
        for text in ["Versorgungsdruck", "kPa", "Dichte", "Vormerken"] {
            assert!(t.sieht(text), "{text} bei {groesse:?}");
        }
        // Auch im Bereich Leitungsnetze bleibt der Einstieg sichtbar.
        t.p.open_network();
        let name = if t.orte("Trinkwassernetz").is_empty() {
            "Trinkwasser"
        } else {
            "Trinkwassernetz"
        };
        t.klick(name);
        assert!(!t.p.network.open, "{name} bei {groesse:?}");
        assert!(t.sieht("Teilstrecken"), "Rückweg bei {groesse:?}");
    }
}
