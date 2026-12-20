use super::kontext::Kontext;
use super::*;
use crate::kern::{Item, Kind, Pt};

fn wall(id: u32, y: f64) -> Item {
    Item {
        id,
        a: Pt::new(0., y),
        b: Pt::new(160., y),
        kind: Kind::Wall,
        ..Default::default()
    }
}
fn window(id: u32, host: u32, x: f64) -> Item {
    Item {
        id,
        a: Pt::new(x, 0.),
        b: Pt::new(x + 1., 0.),
        kind: Kind::Window,
        host,
        height: 1.4,
        sill: 0.9,
        ..Default::default()
    }
}
fn fixture() -> Doc {
    let mut items: Vec<_> = (1..=4500).map(|id| wall(id, id as f64 + 100.)).collect();
    items.push(wall(7000, 0.));
    items.push(window(7001, 7000, 12.));
    items.push(window(7002, 7000, 4.));
    items.push(Item {
        id: 7003,
        kind: Kind::Light,
        a: Pt::new(12.5, 0.2),
        b: Pt::new(12.5, 0.2),
        ..Default::default()
    });
    Doc { items }
}
fn shift(id: u32) -> Op {
    Op::Move {
        id,
        dx: 0.1,
        dy: 0.,
    }
}
fn build(d: &Doc) -> Kontext {
    Kontext::new(
        d,
        Some(7001),
        "Nur das gewählte Fenster um 10 cm nach rechts verschieben.",
    )
    .unwrap()
}

#[test]
fn grosse_zeichnung_ist_begrenzt_und_unabhaengig_von_der_reihenfolge() {
    let mut d = fixture();
    let ctx = build(&d);
    let text = &ctx.text;
    let payload: Value = serde_json::from_str(text).unwrap();
    let snippet: Doc = serde_json::from_value(payload["doc"].clone()).unwrap();
    crate::kern::validate(&snippet).unwrap();
    assert!(ctx.partial());
    assert_eq!(payload["selected"], 7001);
    assert_eq!(payload["scope"]["partial"], true);
    assert_eq!(payload["scope"]["total"], d.items.len());
    assert_eq!(payload["scope"]["wall"], 7000);
    assert_eq!(payload["scope"]["shown_openings"], 2);
    assert_eq!(payload["scope"]["shown"], snippet.items.len());
    assert!(snippet.items.len() <= 24 && text.len() < 5500);
    assert_eq!(
        &snippet
            .items
            .iter()
            .take(4)
            .map(|i| i.id)
            .collect::<Vec<_>>(),
        &[7001, 7000, 7002, 7003]
    );
    assert!(!snippet.items.iter().any(|i| i.id == 4499));
    assert!(ctx.rules().contains("AUSSCHNITT"));
    let (n, len, part) = context_stats(&d, Some(7001), "Probe").unwrap();
    assert!(part && n == snippet.items.len() && len < 5500);
    d.items.reverse();
    assert_eq!(build(&d).text, *text);
    let ok = ctx.check(&d, vec![shift(7001)]).unwrap();
    let next = apply(&d, &ok).unwrap();
    assert_eq!(
        next.items
            .iter()
            .zip(&d.items)
            .filter(|(a, b)| a != b)
            .count(),
        1
    );
    assert_eq!(next.items.iter().find(|i| i.id == 7001).unwrap().a.x, 12.1);
}

#[test]
fn fehlende_auswahl_ist_lokale_rueckfrage_kleine_plaene_bleiben_vollstaendig() {
    let d = fixture();
    assert!(context(&d, None, "Verschiebe es.")
        .unwrap_err()
        .contains("Wähle"));
    assert!(context(&d, Some(35_555), "verschieben")
        .unwrap_err()
        .contains("fehlt"));
    let small = Doc {
        items: vec![wall(1, 0.), window(2, 1, 1.)],
    };
    let ctx = Kontext::new(&small, None, "Zeichne eine Linie.").unwrap();
    assert!(!ctx.partial());
    assert_eq!(ctx.rules(), RULES);
    let v: Value = serde_json::from_str(&ctx.text).unwrap();
    assert_eq!(
        v,
        json!({"doc":small,"selected":null,"request":"Zeichne eine Linie."})
    );
    let ops = ctx
        .check(
            &small,
            vec![Op::Add {
                item: window(0, 0, 9.),
            }],
        )
        .unwrap();
    assert_eq!(apply(&small, &ops).unwrap().items.last().unwrap().host, 1);
}

#[test]
fn fremde_fehlende_und_nur_automatisch_vergebene_nummern_sind_keine_ziele() {
    let d = fixture();
    let ctx = build(&d);
    for id in [0, 4499, 7003, 98000] {
        for op in [shift(id), Op::Delete { id }, Op::Set { item: wall(id, 3.) }] {
            assert!(ctx.check(&d, vec![shift(7001), op]).is_err());
        }
    }
    for host in [0, 4499, 98000, 7001] {
        assert!(ctx
            .check(
                &d,
                vec![Op::Add {
                    item: window(0, host, 6.)
                }]
            )
            .is_err());
        assert!(ctx
            .check(
                &d,
                vec![Op::Set {
                    item: window(7001, host, 6.)
                }]
            )
            .is_err());
    }
    assert!(ctx
        .check(
            &d,
            vec![Op::Add {
                item: wall(4499, 6.)
            }]
        )
        .is_err());
    let automatic = Op::Add { item: wall(0, 6.) };
    assert!(ctx.check(&d, vec![automatic.clone(), shift(7004)]).is_err());
    assert!(ctx
        .check(
            &d,
            vec![
                automatic,
                Op::Add {
                    item: window(0, 7004, 10.)
                }
            ]
        )
        .is_err());
    let add = Op::Add {
        item: wall(8000, 0.),
    };
    let opening = Op::Add {
        item: window(0, 8000, 12.),
    };
    assert!(ctx.check(&d, vec![opening.clone(), add.clone()]).is_err());
    assert!(ctx
        .check(
            &d,
            vec![add.clone(), Op::Delete { id: 8000 }, opening.clone()]
        )
        .is_err());
    let ops = ctx.check(&d, vec![add, opening]).unwrap();
    assert_eq!(apply(&d, &ops).unwrap().items.last().unwrap().host, 8000);
}

#[test]
fn viele_geschwister_sperren_die_wand_aber_nicht_das_gewaehlte_fenster() {
    let mut d = fixture();
    for k in 0..68 {
        d.items.push(window(8100 + k, 7000, 20. + k as f64 * 2.));
    }
    let ctx = build(&d);
    assert!(ctx.check(&d, vec![shift(7000)]).is_err());
    assert!(ctx.check(&d, vec![Op::Delete { id: 7000 }]).is_err());
    assert!(ctx
        .check(
            &d,
            vec![Op::Set {
                item: window(7001, 7000, 12.3)
            }]
        )
        .is_ok());
    // Die letzte Öffnung steht nicht im Ausschnitt, der Gesamtplan prüft
    // trotzdem ihre Überschneidung vor einer möglichen Übernahme.
    assert!(ctx
        .check(
            &d,
            vec![Op::Add {
                item: window(0, 7000, 154.)
            }]
        )
        .is_err());
}

#[test]
fn unsichtbare_angeschlossene_wand_bleibt_unveraendert() {
    let mut d = fixture();
    for k in 0..32 {
        d.items.push(wall(9000 + k, 1. + k as f64 * 0.1));
    }
    d.items.push(Item {
        id: 9100,
        a: Pt::new(160., 0.),
        b: Pt::new(160., 6.),
        ..wall(9100, 0.)
    });
    let ctx = build(&d);
    let proposal = Op::Move {
        id: 7000,
        dx: 0.,
        dy: 0.5,
    };
    let linked = crate::anschluss::apply(&d, &[proposal.clone()], true).unwrap();
    assert_ne!(linked.items.last(), d.items.last());
    assert!(ctx
        .check(&d, vec![proposal])
        .unwrap_err()
        .contains("außerhalb"));
}
