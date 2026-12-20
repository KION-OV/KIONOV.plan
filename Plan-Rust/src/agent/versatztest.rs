use super::*;
use crate::kern::{Item, Kind, Pt};

const COMMANDS: [&str; 3] = [
    "Verschiebe nur das ausgewählte Fenster um 10 cm nach rechts. Nutze move.",
    "Sposta soltanto la finestra selezionata di 15 cm verso destra. Usa move.",
    "Verschiebe das ausgewählte Fenster um 20 cm nach rechts. Nutze move.",
];
fn drawing(axis: Pt, kind: Kind) -> Doc {
    let wall = Item {
        id: 1,
        b: axis * 8.,
        ..Item::default()
    };
    let selected = Item {
        id: 2,
        kind,
        host: 1,
        a: axis * 2.,
        b: axis * 3.,
        height: 2.1,
        ..Item::default()
    };
    let sibling = Item {
        id: 3,
        a: axis * 4.,
        b: axis * 5.,
        ..selected.clone()
    };
    let line = Item {
        id: 4,
        kind: Kind::Line,
        a: Pt::new(0., 12.),
        b: Pt::new(5., 12.),
        ..Item::default()
    };
    Doc {
        items: vec![wall, selected, sibling, line],
    }
}
fn answer(raw: &str) -> Value {
    json!({"finish_reason":"stop","message":{"content":raw}})
}
fn propose(doc: &Doc, text: &str, raw: &str) -> Result<Vec<Op>, String> {
    Kontext::new(doc, Some(2), text)?
        .shift()
        .unwrap()
        .check(doc, &answer(raw))
}

#[test]
fn bueropark_drei_auftraege_zaehlen_nur_den_tatsaechlichen_nutzertext() {
    let d = drawing(Pt::new(1., 0.), Kind::Window);
    let family = crate::ausschnitt::scope(&d, 2);
    for (i, text) in COMMANDS.iter().enumerate() {
        let doc = if i == 0 { &d } else { &family };
        let ctx = Kontext::new(doc, Some(2), text).unwrap();
        let body = versatz::body("synthetisch", &ctx.text);
        let wire = body["messages"][1]["content"].as_str().unwrap();
        assert_eq!(
            context_stats(doc, Some(2), text).unwrap(),
            (1, wire.len(), true)
        );
        assert_eq!(
            serde_json::from_str::<Value>(wire).unwrap(),
            json!({"selected":{"id":2,"kind":"window"},"request":text})
        );
        assert_eq!(body["messages"][0]["content"], ctx.rules());
        assert_eq!(body["response_format"]["json_schema"]["strict"], true);
        assert!(wire.len() < 160 && ctx.rules().len() < 200);
        let n = [10, 15, 20][i];
        let raw = json!({"dir":"right","n":n,"unit":"cm"}).to_string();
        let ops = propose(doc, text, &raw).unwrap();
        assert_eq!(
            ops,
            [Op::Move {
                id: 2,
                dx: n as f64 / 100.,
                dy: 0.
            }]
        );
        let expanded = crate::ausschnitt::expand(&d, &family, &ops).unwrap();
        assert!(matches!(expanded.as_slice(), [Op::Set{item}] if item.id==2));
        assert_eq!(apply(&d, &expanded).unwrap(), apply(&d, &ops).unwrap());
        assert!(ctx.check(doc, vec![Op::Delete { id: 2 }]).is_err());
    }
}

#[test]
fn fehlerhafte_modellantwort_wird_nie_durch_den_text_ersetzt() {
    let doc = drawing(Pt::new(1., 0.), Kind::Window);
    for bad in [
        r#"{"dir":"left","n":10,"unit":"cm"}"#,
        r#"{"dir":"right","n":10,"unit":"mm"}"#,
        r#"{"dir":"right","n":-10,"unit":"cm"}"#,
        r#"{"dir":"right","n":15,"unit":"cm"}"#,
        r#"{"dir":"right","n":10,"unit":"cm","id":3}"#,
        r#"{"dir":"right","n":10,"unit":"cm","dir":"left"}"#,
        r#"["right",10,"cm"]"#,
        r#"{"ops":[{"op":"delete","id":3}]}"#,
        "",
    ] {
        assert!(propose(&doc, COMMANDS[0], bad).unwrap_err().contains('?'));
    }
    let question = propose(&doc, COMMANDS[0], r#"{"dir":"ask","n":0,"unit":"m"}"#).unwrap_err();
    assert!(question.starts_with("Rückfrage des Modells"));
    let ctx = Kontext::new(&doc, Some(2), COMMANDS[0]).unwrap();
    let mut cut = answer(r#"{"dir":"right","n":10,"unit":"cm"}"#);
    cut["finish_reason"] = json!("length");
    assert!(ctx.shift().unwrap().check(&doc, &cut).is_err());
}

#[test]
fn kollision_wandende_und_ungewollte_projektion_stoppen() {
    for axis in [Pt::new(1., 1.), Pt::new(0., 1.)] {
        let d = drawing(axis, Kind::Window);
        assert!(
            propose(&d, COMMANDS[0], r#"{"dir":"right","n":10,"unit":"cm"}"#)
                .unwrap_err()
                .contains("Wandachse")
        );
    }
    let d = drawing(Pt::new(1., 0.), Kind::Window);
    assert!(propose(
        &d,
        "Verschiebe dieses Fenster um 125 cm nach rechts.",
        r#"{"dir":"right","n":125,"unit":"cm"}"#
    )
    .is_err());
    assert!(propose(
        &d,
        "Sposta questa finestra di 3 m a sinistra.",
        r#"{"dir":"left","n":3,"unit":"m"}"#
    )
    .is_err());
}

#[test]
fn tuer_dezimalkomma_millimeter_und_achsenrichtung() {
    let d = drawing(Pt::new(0., 1.), Kind::Door);
    assert_eq!(
        propose(
            &d,
            "Sposta questa porta di 0,125 m in alto.",
            r#"{"dir":"up","n":0.125,"unit":"m"}"#
        )
        .unwrap(),
        [Op::Move {
            id: 2,
            dx: 0.,
            dy: -0.125
        }]
    );
    assert_eq!(
        propose(
            &d,
            "Verschiebe die ausgewählte Tür um 125mm nach unten.",
            r#"{"dir":"down","n":125,"unit":"mm"}"#
        )
        .unwrap(),
        [Op::Move {
            id: 2,
            dx: 0.,
            dy: 0.125
        }]
    );
    let d = drawing(Pt::new(-1., 0.), Kind::Window);
    assert_eq!(
        propose(
            &d,
            "Sposta questa finestra di 12,5 cm verso sinistra.",
            r#"{"dir":"left","n":12.5,"unit":"cm"}"#
        )
        .unwrap(),
        [Op::Move {
            id: 2,
            dx: -0.125,
            dy: 0.
        }]
    );
}

#[test]
fn natuerliche_fragen_erreichen_die_ki_und_lassen_den_direktbefehl_in_ruhe() {
    let d = drawing(Pt::new(1., 0.), Kind::Window);
    let mut plan = crate::app::Plan::new(&eframe::egui::Context::default());
    for (text, raw, dx) in [
        (
            "Kannst du das markierte Fenster bitte 125 mm nach rechts schieben?",
            r#"{"dir":"right","n":125,"unit":"mm"}"#,
            0.125,
        ),
        (
            "Puoi spostare la finestra selezionata di 12 cm a destra?",
            r#"{"dir":"right","n":12,"unit":"cm"}"#,
            0.12,
        ),
        (
            "Kannst du das markierte Fenster bitte 12,5 cm nach links schieben?",
            r#"{"dir":"left","n":12.5,"unit":"cm"}"#,
            -0.125,
        ),
        (
            "Puoi spostare la finestra selezionata di 12 cm a sinistra?",
            r#"{"dir":"left","n":12,"unit":"cm"}"#,
            -0.12,
        ),
        (
            "Schiebe bitte das markierte Fenster um 12,5 Zentimeter nach links.",
            r#"{"dir":"left","n":12.5,"unit":"cm"}"#,
            -0.125,
        ),
        (
            "Bitte verschiebe dieses Fenster um 125 Millimeter nach rechts.",
            r#"{"dir":"right","n":125,"unit":"mm"}"#,
            0.125,
        ),
        (
            "Könntest du bitte dieses Fenster um 0,12 Meter nach rechts verschieben?",
            r#"{"dir":"right","n":0.12,"unit":"m"}"#,
            0.12,
        ),
        (
            "Per favore, sposta questa finestra di 12 centimetri verso destra.",
            r#"{"dir":"right","n":12,"unit":"cm"}"#,
            0.12,
        ),
        (
            "Potresti spostare la finestra evidenziata di 125 millimetri a sinistra, per favore?",
            r#"{"dir":"left","n":125,"unit":"mm"}"#,
            -0.125,
        ),
    ] {
        assert!(!plan.try_direct(text), "{text}");
        let ctx = Kontext::new(&d, Some(2), text).unwrap();
        assert_eq!(ctx.count, 1, "{text}");
        assert_eq!(
            serde_json::from_str::<Value>(&ctx.text).unwrap()["request"],
            text
        );
        assert_eq!(
            propose(&d, text, raw).unwrap(),
            [Op::Move { id: 2, dx, dy: 0. }],
            "{text}"
        );
    }
    for text in COMMANDS {
        assert!(!plan.try_direct(text), "{text}");
    }
    for text in [
        "Verschiebe dieses Fenster um 10 cm nach rechts.",
        "Sposta questa finestra di 125 mm a destra.",
    ] {
        assert!(plan.try_direct(text), "{text}");
    }
}

#[test]
fn hoefliche_tuerauftraege_erfordern_das_richtige_mass_und_den_richtigen_typ() {
    let d = drawing(Pt::new(0., 1.), Kind::Door);
    let text = "Puoi per favore spostare questa porta di 0,12 metri in basso?";
    assert_eq!(
        propose(&d, text, r#"{"dir":"down","n":0.12,"unit":"m"}"#).unwrap(),
        [Op::Move {
            id: 2,
            dx: 0.,
            dy: 0.12
        }]
    );
    assert!(propose(&d, text, r#"{"dir":"down","n":0.12,"unit":"mm"}"#).is_err());
    let de = "Kannst du die markierte Tür bitte 120 Millimeter nach oben schieben?";
    assert_eq!(
        propose(&d, de, r#"{"dir":"up","n":120,"unit":"mm"}"#).unwrap(),
        [Op::Move {
            id: 2,
            dx: 0.,
            dy: -0.12
        }]
    );
    assert!(Kontext::new(
        &d,
        Some(2),
        "Bitte schiebe das markierte Fenster 12 cm nach oben."
    )
    .is_err());
}

#[test]
fn andere_auftraege_nutzen_weiterhin_den_allgemeinen_kontext() {
    let doc = drawing(Pt::new(1., 0.), Kind::Window);
    for text in [
        "Verschiebe dieses Fenster nach rechts.",
        "Verschiebe dieses Fenster um 10 cm nach rechts und lösche die Wand.",
        "Sposta questa finestra di 10 cm verso destra e allargala.",
        "Verschiebe alle Fenster um 10 cm nach rechts.",
        "Verschiebe dieses Fenster um 10 oder 20 cm nach rechts.",
        "Verschiebe dieses Fenster um 10 cm nach rechts?",
        "Kannst du das markierte Fenster bitte 12 cm nach rechts schieben, wenn genug Platz ist?",
        "Schiebe das markierte Fenster bitte 12 cm nach links und die Tür nach rechts.",
        "Kannst du das markierte Fenster bitte nicht 12 cm nach links schieben?",
        "Kannst du das markierte Fenster bitte 12 cm oder 14 cm nach links schieben?",
        "Schiebe das markierte Fenster 1 m 20 cm nach links.",
        "Bitte schiebe das Fenster #17 um 12 cm nach rechts.",
        "Puoi spostare la finestra selezionata di 12 cm a sinistra e allargarla?",
        "Puoi spostare la finestra selezionata di 12 cm a destra, se possibile?",
        "Puoi spostare la finestra selezionata di 12 cm a destra? Poi cancella la porta.",
        "Per favore, sposta entrambe le finestre di 12 cm a destra.",
        "Zeichne eine Linie.",
    ] {
        let c = Kontext::new(&doc, Some(2), text).unwrap();
        assert!(c.shift().is_none());
        assert_eq!(c.rules(), RULES);
    }
    assert!(Kontext::new(&doc, None, COMMANDS[0])
        .unwrap()
        .shift()
        .is_none());
    assert!(Kontext::new(&doc, Some(1), COMMANDS[0])
        .unwrap()
        .shift()
        .is_none());
    assert!(Kontext::new(&doc, Some(2), "Sposta questa porta di 1 m a destra.").is_err());
}
