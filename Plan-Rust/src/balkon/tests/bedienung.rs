//! Arbeitsbereich „Balkone“ mit echten Eingabeereignissen im ganzen Fenster.
//! Alle Werte sind frei gewählte Prüfwerte.
use super::*;
use crate::einstieg::Action;
use crate::erschliessung::tests::bedienung::{Tisch, STRG};
use eframe::egui::{vec2, Key, PointerButton, Vec2};

/// Klick im Grundriss des Bereichs, in Metern.
fn plan(t: &mut Tisch, x: f32, y: f32) {
    let (o, scale) = t.p.balkone.blick.lage;
    t.maus(o + vec2(x, y) * scale, PointerButton::Primary);
}
fn offen_bei(groesse: Vec2) -> Tisch {
    let mut t = Tisch::decken(groesse, leer());
    t.p.run_entry_action(Action::Balkone);
    assert!(t.p.balkone.open);
    t.ruhe();
    t
}

#[test]
fn balkon_mit_der_maus_und_ruecknahme() {
    let mut t = offen_bei(vec2(1440., 900.));
    t.klick("Neuer Balkon …");
    // Beide Klicks liegen neben dem Raster, an der Wand rastet der erste ein.
    plan(&mut t, 5.01, 12.22);
    plan(&mut t, 8.99, 13.96);
    t.schreiben("leer, solange offen", "2");
    t.finden("Fläche: 7,20 m²");
    assert!(t.p.book.balkone.is_empty(), "Die Vorschau ändert das Projekt nicht");
    t.klick("Übernehmen");
    let a = t.p.book.balkone.liste[&1].angabe.clone();
    let von_hand = probe::auftrag(&probe::sued());
    let Auftrag::Balkon { angabe, .. } = von_hand else { unreachable!() };
    assert_eq!((a.ebene, a.gefaelle, a.oberkante, a.dicke), (1, angabe.gefaelle, -0.02, 0.2));
    for (ist, soll) in a.umriss.iter().zip(&angabe.umriss) {
        nah(ist.dist(*soll), 0.);
    }
    // Was das Formular nicht nennt, bleibt offen.
    assert!(a.belag.is_none() && a.gelaender.is_none() && a.lasten.is_none());
    t.finden("1 offener Punkt");
    t.taste(Key::Z, STRG);
    assert!(t.p.book.balkone.is_empty());
    assert!(t.p.balkone.open);
}

#[test]
fn schmales_fenster_aendern_und_entfernen() {
    let mut t = offen_bei(vec2(720., 900.));
    probe::auftrag(&probe::sued()).ausfuehren(&mut t.p).unwrap();
    t.ruhe();
    t.klick("Ändern …");
    t.finden("Balkon ändern");
    t.finden("Zugang aus");
    t.klick("Abbrechen");
    t.klick("Entfernen …");
    t.finden("BK-01 · Süd entfernen");
    assert_eq!(t.p.book.balkone.liste.len(), 1);
    t.klick("Entfernen");
    assert!(t.p.book.balkone.is_empty());
}

/// Offene Eingaben gehen beim Schließen nicht verloren.
#[test]
fn schliessen_fragt_nach_offenen_eingaben() {
    let mut t = offen_bei(vec2(1440., 900.));
    t.klick("Neuer Balkon …");
    t.schreiben("Name des Balkons, wahlweise", "Probe");
    t.klick("Schließen");
    assert!(t.p.balkone.open);
    t.klick("Weiter bearbeiten");
    t.finden("Neuer Balkon");
    t.klick("Schließen");
    t.klick("Verwerfen");
    t.klick("Schließen");
    assert!(!t.p.balkone.open);
}
