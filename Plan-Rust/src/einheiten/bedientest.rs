//! BIM-34 · Arbeitsablauf im Fenster mit echten Zeiger- und Tastatureingaben.
use super::pruefhaus;
use crate::brandschutz::tisch::Tisch;

#[test]
fn einheit_im_fenster_anlegen_und_raeume_zuordnen() {
    let mut t = Tisch::neu(|_| pruefhaus::rohbau().unwrap());
    t.p.einheiten.zeigen(0, None);
    assert!(t.sieht("Nutzungseinheiten und Flächen"));
    let schritte = t.p.back.len();
    t.klick("Name, etwa Wohnung Ost");
    t.anker("Einheit anlegen");
    t.tippen("Name, etwa Wohnung Ost", "Wohnung Nord");
    t.waehle("Einheit anlegen");
    assert_eq!(t.p.back.len(), schritte + 1);
    assert_eq!(t.p.book.einheiten.liste[&1].name, "Wohnung Nord");

    // Die neue Einheit ist gewählt, ihre Räume stehen darunter.
    t.rollen("0.3 · Wohnen West");
    t.klick("0.3 · Wohnen West");
    assert_eq!(t.p.book.einheiten.liste[&1].raeume.len(), 1);
    assert_eq!(t.p.back.len(), schritte + 2);
    assert!(t.p.notice.as_ref().is_none_or(|n| !n.1), "keine Fehlermeldung");
    t.rollen("36,04 m²");
}

#[test]
fn versetzte_wand_zeigt_die_differenz_ohne_klick() {
    let mut t = Tisch::neu(|_| pruefhaus::haus().unwrap());
    t.p.einheiten.zeigen(0, None);
    assert!(t.sieht("Noch keine Flächenänderung"));
    pruefhaus::trennwand_versetzen(&mut t.p).unwrap();
    assert!(t.sieht("Wohnfläche +3,85 m²"));
    assert!(t.sieht("Wohnfläche −3,85 m²"));
    t.klick("Geschosse und Gebäude");
    assert!(t.sieht("320,32"));
    t.klick("Rechenregeln");
    assert!(t.sieht("Wohnflächenverordnung"));
}

#[test]
fn farbiger_plan_laesst_sich_ausblenden() {
    let mut t = Tisch::neu(|_| pruefhaus::haus().unwrap());
    t.p.einheiten.zeigen(0, None);
    t.anker("Letzte Änderung");
    t.waehle("Farbiger Plan");
    assert!(t.p.book.einheiten.verborgen);
    t.p.history(false);
    assert!(!t.p.book.einheiten.verborgen);
}
