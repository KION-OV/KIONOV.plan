//! ENE-01, KUE-01 · Arbeitsablauf im Fenster mit echten Zeiger- und
//! Tastatureingaben.
use super::pruefhaus::{self, zwei_raeume, zwei_zonen, RAUM_A};
use super::Konditionierung;
use crate::app::Plan;
use crate::brandschutz::tisch::Tisch;
use std::time::Duration;

/// Öffnet den Fall in einem Fenster mit den Schriften der Anwendung.
fn tisch(mut haus: Box<Plan>) -> Tisch {
    Tisch::neu(|c| {
        let mut p = Box::new(Plan::new(c));
        p.load_project(std::mem::take(&mut haus.doc), std::mem::take(&mut haus.book), pruefhaus::ZWEI);
        p
    })
}
fn warten(t: &mut Tisch) {
    t.p.zonen_abwarten(Duration::from_secs(60));
}

#[test]
fn vorschlag_uebernehmen_und_zone_aendern() {
    let mut t = tisch(zwei_raeume().unwrap());
    t.p.zonen.zeigen(0, None);
    warten(&mut t);
    assert!(t.sieht("Thermische Zonen") && t.sieht("Am Projekt ist noch nichts geändert"));
    assert!(t.sieht("Bäder"));
    let schritte = t.p.back.len();
    t.klick("Vorschlag übernehmen");
    assert_eq!(t.p.back.len(), schritte + 1);
    assert_eq!(t.p.book.zonen.liste.len(), 2);
    warten(&mut t);
    assert!(!t.sieht("Am Projekt ist noch nichts geändert"));

    // Zone wählen und auflösen, danach meldet das Fenster den Raum.
    t.klick("Bäder");
    t.anker("Zone auflösen");
    t.klick("Zone auflösen");
    assert_eq!(t.p.book.zonen.liste.len(), 1);
    warten(&mut t);
    assert!(t.sieht("1 Raum ohne thermische Zone"));
    t.klick("Zonen ergänzen");
    assert_eq!(t.p.book.zonen.liste.len(), 2);
    assert!(t.p.notice.as_ref().is_none_or(|n| !n.1), "keine Fehlermeldung");
}

#[test]
fn neue_zone_anlegen_und_raum_ankreuzen() {
    let mut t = tisch(zwei_zonen().unwrap());
    t.p.zonen.zeigen(0, None);
    warten(&mut t);
    t.klick("Name, etwa Wohnbereich");
    t.anker("Zone anlegen");
    t.tippen("Name, etwa Wohnbereich", "Nassraum");
    t.waehle("Zone anlegen");
    let z = &t.p.book.zonen.liste[&3];
    assert_eq!((z.name.as_str(), z.konditionierung), ("Nassraum", Konditionierung::Beheizt));
    warten(&mut t);
    // Der Raum wechselt aus seiner bisherigen Zone.
    t.rollen("jetzt Bad");
    t.klick("jetzt Bad");
    assert_eq!(t.p.book.zonen.liste[&3].raeume.len(), 1);
    assert!(t.p.book.zonen.liste[&2].raeume.is_empty());
}

#[test]
fn grenzflaechen_und_lasten_lesen() {
    let mut t = tisch(zwei_zonen().unwrap());
    t.p.zonen.zeigen(1, None);
    warten(&mut t);
    // Übergang der Zone und Außenluft im Gebäude aus dem Prüfblatt.
    assert!(t.sieht("12,50") && t.sieht("100,25"));
    t.klick("Lasten und Luft");
    assert!(t.sieht("200 W") && t.sieht("120 W"));
    t.klick("Offene Punkte");
    assert!(t.sieht("Hinweise"));
}

#[test]
fn rechtsklick_waehlt_die_zone_des_raums() {
    let mut t = tisch(zwei_zonen().unwrap());
    t.texte();
    t.rechts(crate::kern::Pt::new(RAUM_A.x - 1., RAUM_A.y + 1.5));
    t.klick("Thermische Zone …");
    assert!(t.p.zonen.fenster);
    warten(&mut t);
    assert!(t.sieht("TZ-01 · Wohnen"));
}
