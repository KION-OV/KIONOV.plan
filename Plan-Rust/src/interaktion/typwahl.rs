//! UX-04 · Typliste über Leertaste, T und Rechtsklick mit echten Ereignissen.
use super::*;
use eframe::egui::Id;

fn tippen(ui: &mut TestUi, s: &str) {
    ui.frame(vec![Event::Text(s.into())], Modifiers::NONE);
}
fn druecken(ui: &mut TestUi, pos: Pos2, button: PointerButton) {
    ui.frame(vec![Event::PointerMoved(pos)], Modifiers::NONE);
    for pressed in [true, false] {
        let e = Event::PointerButton {
            pos,
            button,
            pressed,
            modifiers: Modifiers::NONE,
        };
        ui.frame(vec![e], Modifiers::NONE);
    }
    ui.frame(vec![], Modifiers::NONE);
}
fn zeile(ui: &TestUi, titel: &str) -> Rect {
    ui.ctx
        .data(|d| d.get_temp(Id::new(("Typwahl", titel.to_string()))))
        .unwrap_or_else(|| panic!("Zeile fehlt: {titel}"))
}
fn wand_dicke(ui: &TestUi, id: u32) -> f64 {
    find(&ui.plan.doc, id).unwrap().thick
}

#[test]
fn typliste_mit_leertaste_t_und_rechtsklick() {
    let mut ui = TestUi::blank();
    ui.plan.book.types.sample_stack();
    let leicht = ui.plan.book.types.wandtyp_mit_aufbau("Leichtbau 30", 300.);
    let dicke = ui.plan.book.types.eintrag(leicht).unwrap().gesamt() / 1000.;
    let ziegel = ui.plan.book.types.eintraege(Kind::Wall)[0].clone();
    assert_ne!(ziegel.id, leicht);

    ui.key(Key::W, false);
    ui.key(Key::Space, false);
    assert!(ui.plan.types.wahl.offen(), "Leertaste öffnet die Typliste");
    assert_eq!(ui.plan.tool, Tool::Draw(Kind::Wall));
    tippen(&mut ui, "ziegel");
    ui.key(Key::Enter, false);
    assert!(!ui.plan.types.wahl.offen());
    assert_eq!(ui.plan.zeichenvorgabe(Kind::Wall).typ, Some(ziegel.id));

    ui.click(2., 2.);
    ui.click(6., 2.);
    let id = ui.plan.doc.items[0].id;
    assert!((wand_dicke(&ui, id) - 0.28).abs() < 1e-9);
    assert_eq!(ui.plan.book.types.quelle(id), Some(ziegel.id));

    // Beim laufenden Wandzug öffnet T die Liste statt des Türwerkzeugs.
    assert!(ui.plan.anchor.is_some());
    ui.key(Key::T, false);
    assert!(ui.plan.types.wahl.offen());
    assert_eq!(ui.plan.tool, Tool::Draw(Kind::Wall));
    ui.key(Key::Escape, false);
    assert!(!ui.plan.types.wahl.offen());
    ui.key(Key::Escape, false);
    assert!(ui.plan.anchor.is_none());
    // Ohne begonnenen Zug bleibt T das Türwerkzeug.
    ui.key(Key::T, false);
    assert_eq!(ui.plan.tool, Tool::Draw(Kind::Door));

    ui.key(Key::V, false);
    let pos = ui.hover(4., 2.);
    druecken(&mut ui, pos, PointerButton::Secondary);
    let r: Rect = ui
        .ctx
        .data(|d| d.get_temp(Id::new(("Kontext", "Typ ändern …"))))
        .expect("Menüpunkt Typ ändern fehlt");
    druecken(&mut ui, r.center(), PointerButton::Primary);
    assert_eq!(
        ui.plan.types.wahl.liste.as_ref().map(|l| l.ziel),
        Some(crate::typwahl::Ziel::Bauteil(id))
    );
    let name = ui.plan.book.types.eintrag(leicht).unwrap().name;
    let r = zeile(&ui, &name);
    druecken(&mut ui, r.center(), PointerButton::Primary);
    assert!(
        !ui.plan.types.wahl.offen(),
        "Liste noch offen · {:?}",
        ui.plan.notice.as_ref().map(|n| n.0.clone())
    );
    assert!((wand_dicke(&ui, id) - dicke).abs() < 1e-9);
    assert_eq!(ui.plan.book.types.quelle(id), Some(leicht));
    ui.key(Key::Z, true);
    assert!((wand_dicke(&ui, id) - 0.28).abs() < 1e-9);
    assert_eq!(ui.plan.book.types.quelle(id), Some(ziegel.id));
}
