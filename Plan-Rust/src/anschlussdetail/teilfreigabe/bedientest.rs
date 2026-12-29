//! Bedientest mit echten Zeiger- und Tastatureingaben über `Plan::ui`.
use super::{
    tests::{gleich, masse, vorschlagen, BESTAND, NUR_LAGE, PERSON},
    *,
};
use crate::anschlussdetail::{bedientest::Ui, tests::Q};
use eframe::egui::Modifiers;

/// Fenster „Fensterdetails“ mit dem Vorschlag aus der Handrechnung.
fn pruefung() -> Ui {
    let mut ui = Ui::neu();
    vorschlagen(&mut ui.plan, None);
    ui.plan.campaign.open = true;
    ruhe(&mut ui);
    ui
}
/// Der Dialog ist mittig ausgerichtet und rückt nach, wenn eine Zeile
/// dazukommt.
fn ruhe(ui: &mut Ui) {
    for _ in 0..3 {
        ui.frame(vec![], Modifiers::NONE);
    }
}
fn druecke(ui: &mut Ui, name: &str) {
    ui.druecke(name);
    ruhe(ui);
}
fn wahl(ui: &Ui, g: Gruppe) -> Wahl {
    let c = &ui.plan.campaign;
    let l = lagen(&c.gruppen.entscheide, &c.gruppen.vorschlaege(&ui.plan.ng.drafts, &c.chosen));
    l.into_iter().find(|l| l.gruppe == g).expect("Gruppe").wahl
}

/// Abnahme über die Oberfläche.
#[test]
fn zurueckweisen_uebernehmen_und_ein_schritt_zurueck() {
    let mut ui = pruefung();
    druecke(&mut ui, "Lage Übernehmen");
    ui.tippe("Lage Quelle", Q);
    druecke(&mut ui, "Dämmanschluss Zurückweisen");
    ui.tippe("Dämmanschluss Grund", "Falzmaß unklar");
    assert_eq!(wahl(&ui, Gruppe::Lage), Wahl::Uebernehmen);
    assert_eq!(wahl(&ui, Gruppe::Daemmanschluss), Wahl::Zurueckweisen);
    // Ohne Namen bleibt der Dialog mit der Meldung offen.
    druecke(&mut ui, "Auswahl übernehmen");
    assert!(ui.plan.campaign.message.starts_with("Name der prüfenden Person"), "{}", ui.plan.campaign.message);
    gleich(masse(&ui.plan), BESTAND);
    ui.tippe("Geprüft von", PERSON);
    druecke(&mut ui, "Auswahl übernehmen");
    assert!(!ui.plan.campaign.open, "{}", ui.plan.campaign.message);
    gleich(masse(&ui.plan), NUR_LAGE);
    ui.zurueck();
    gleich(masse(&ui.plan), BESTAND);
}

#[test]
fn die_app_bietet_eine_passende_auswahl_an() {
    let mut ui = pruefung();
    druecke(&mut ui, "Lage Zurückweisen");
    druecke(&mut ui, "Dämmanschluss Übernehmen");
    druecke(&mut ui, "Passende Auswahl");
    assert_eq!(wahl(&ui, Gruppe::Daemmanschluss), Wahl::Offen);
    assert_eq!(wahl(&ui, Gruppe::Lage), Wahl::Zurueckweisen);
}

#[test]
fn eine_gruppe_laesst_sich_im_bauteil_korrigieren() {
    let mut ui = pruefung();
    druecke(&mut ui, "Lage ändern");
    assert!(ui.plan.ng.open && ui.plan.ng.id == 10 && !ui.plan.campaign.open);

    // Die Angaben öffnen sich im Fenster „Anschluss ausarbeiten“.
    let mut ui = pruefung();
    druecke(&mut ui, "Abdichtung ergänzen");
    let meldung = ui.plan.notice.as_ref().map(|n| n.0.as_str());
    assert_eq!(ui.plan.anschlussdetail.offen(), Some(10), "Dialog offen: {}, Meldung: {meldung:?}", ui.plan.campaign.open);
    ui.tippe("Innere Abdichtung", "Probeband");
    druecke(&mut ui, "In den Vorschlag übernehmen");
    assert!(ui.plan.campaign.open && ui.plan.book.anschlussdetails.is_empty());
    let e = ui.plan.campaign.gruppen.eingaben.get(&10).expect("Vorschlag");
    assert!(e.neu.innen.values().any(|b| b.bezeichnung == "Probeband"));
    assert_eq!(wahl(&ui, Gruppe::Abdichtung), Wahl::Offen);
}
