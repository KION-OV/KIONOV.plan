//! ENE-02, ENE-03 · Arbeitsablauf im Fenster mit echten Zeiger- und
//! Tastatureingaben.
use crate::app::Plan;
use crate::brandschutz::tisch::Tisch;
use crate::zonen::pruefhaus::{wohnhaus_mit_keller, zwei_raeume};
use std::time::Duration;

fn tisch(mut haus: Box<Plan>) -> Tisch {
    Tisch::neu(|c| {
        let mut p = Box::new(Plan::new(c));
        p.load_project(std::mem::take(&mut haus.doc), std::mem::take(&mut haus.book), "Hüllprüfung");
        p
    })
}
fn warten(t: &mut Tisch) {
    t.p.huelle_abwarten(Duration::from_secs(60));
}

#[test]
fn kennwert_eintragen_und_zuruecknehmen() {
    let mut t = tisch(zwei_raeume().unwrap());
    t.p.huelle_oeffnen();
    t.p.gebaeudehuelle.zeigen(1, None);
    warten(&mut t);
    assert!(t.sieht("Hüllflächen und Wärmebrücken") && t.sieht("13,55 W/K"));
    assert!(t.sieht("Annahme, pauschal"));
    t.klick("Sockel");
    t.anker("Kennwert ψ");
    let schritte = t.p.back.len();
    // Ohne Quelle nimmt das Fenster den Wert nicht an.
    t.tippen("W/mK", "0,1");
    t.klick("Setzen");
    assert!(t.p.back.len() == schritte && t.p.book.waermebruecken.is_empty());
    assert!(t.p.notice.as_ref().is_some_and(|n| n.1), "Fehlermeldung");
    t.tippen("Quelle", "Musterkatalog");
    t.tippen("Stand", "Ausgabe 1");
    t.klick("Setzen");
    assert_eq!(t.p.back.len(), schritte + 1);
    let werte: Vec<_> = t.p.book.waermebruecken.kennwerte.values().map(|k| (k.wert, k.quelle.titel.as_str())).collect();
    assert_eq!(werte, [(0.1, "Musterkatalog")]);
    warten(&mut t);
    // 26 m mal 0,1 sind belegt. Es gilt weiter der pauschale Ansatz.
    assert!(t.sieht("Belegt sind bisher 2,60 W/K") && t.sieht("13,55 W/K"));
    t.klick("Entfernen");
    assert!(t.p.book.waermebruecken.kennwerte.is_empty());
    t.p.history(false);
    assert_eq!(t.p.book.waermebruecken.kennwerte.len(), 1);
}

#[test]
fn zeigen_springt_zum_bauteil() {
    let mut t = tisch(wohnhaus_mit_keller().unwrap());
    t.p.gebaeudehuelle.zeigen(0, None);
    warten(&mut t);
    assert!(t.sieht("402,06 m²") && t.sieht("220,58 m²"));
    t.klick("Zeigen");
    assert!(t.p.sel.is_some(), "Bauteil ist gewählt");
    t.klick("Offene Punkte");
    assert!(t.sieht("Zu klären") && t.sieht("ohne U-Wert"));
}
