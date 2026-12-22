use super::*;
use crate::{
    app::{Job, ResponsePlan},
    kern::{apply, Op},
};
use eframe::egui::{vec2, Pos2, RawInput, Rect};
const TEST: &str = "Kannst du das markierte Fenster bitte 125 mm nach rechts schieben?";
#[test]
fn entwurf_braucht_das_gepruefte_astra_modell_und_denselben_auftrag() {
    let (mut p, _) = plan();
    let png: Arc<[u8]> = Arc::default();
    let approval = p
        .konto
        .stage_concept("Entwurf", "Haus".into(), png.clone())
        .unwrap();
    assert!(approval.recheck(&p.konto, "Haus", &png).is_ok());
    assert!(approval.recheck(&p.konto, "Anderes Haus", &png).is_err());
    let image: Arc<[u8]> = Arc::from(b"\x89PNG\r\n\x1a\n".as_slice());
    let crop = p
        .konto
        .stage_concept("Entwurf", "Plan".into(), image.clone())
        .unwrap();
    assert!(crop.recheck(&p.konto, "Plan", &png).is_err());
    p.konto.remote = false;
    assert!(approval.recheck(&p.konto, "Haus", &png).is_err());
}

const GOOD: &str = r#"{"dir":"right","n":125,"unit":"mm"}"#;
pub(super) fn plan() -> (Plan, Context) {
    let c = Context::default();
    let mut p = Plan::new(&c);
    p.replace(crate::beispiel::haus(), "Fiktives Haus");
    p.select(Some(21));
    p.prompt = TEST.into();
    p.focus_selection = true;
    p.konto.loaded = true;
    let key = Key::synthetic();
    p.konto.profiles = vec![Profile {
        key: key.clone(),
        name: "Testkonto".into(),
        astra: false,
        logged_in: true,
        allowed: true,
    }];
    p.konto
        .apply_event(Event::Models(
            key.clone(),
            vec![
                netz::Model {
                    slug: "demo".into(),
                    name: "Demo".into(),
                },
                netz::Model {
                    slug: "gpt-6.3-astra".into(),
                    name: "KI-Agent – Test".into(),
                },
            ],
        ))
        .unwrap();
    assert_eq!(p.konto.selected, 1);
    assert!(p.konto.verified().is_none());
    p.konto
        .apply_event(Event::Test(key, "gpt-6.3-astra".into(), Default::default()))
        .unwrap();
    p.konto.remote = true;
    (p, c)
}
#[test]
fn bildfreigabe_ist_an_ausschnitt_konto_und_masse_gebunden() {
    let (mut p, _) = plan();
    let first: Arc<[u8]> = Arc::from(&b"\x89PNG\r\n\x1a\n01"[..]);
    let second: Arc<[u8]> = Arc::from(&b"\x89PNG\r\n\x1a\n02"[..]);
    let task = "Fenster prüfen";
    let x = p
        .konto
        .stage_image("Regeln", task.into(), first.clone())
        .unwrap();
    assert!(x.recheck(&p.konto, task, &first).is_ok());
    assert!(x.recheck(&p.konto, task, &second).is_err());
    assert!(x.recheck(&p.konto, "Anderes Maß", &first).is_err());
    p.konto.remote = false;
    assert!(x.recheck(&p.konto, task, &first).is_err());
    p.konto.remote = true;
    p.konto.profiles[0].allowed = false;
    assert!(x.recheck(&p.konto, task, &first).is_err());
    p.konto.profiles[0].allowed = true;
    p.konto.selected = 0;
    assert!(x.recheck(&p.konto, task, &first).is_err());
    p.konto.selected = 1;
    p.konto.passed = None;
    assert!(x.recheck(&p.konto, task, &first).is_err());
    assert!(p.konto.stage_image("Regeln", task.into(), first).is_err());
}
#[test]
fn synthetic_job_requires_exact_result() {
    let (_, payload) = auftrag::test_input().unwrap();
    assert!(payload.contains("125 mm"));
    assert!(!payload.contains("items"));
    auftrag::check_test(GOOD).unwrap();
    for answer in [
        r#"{"dir":"right","n":12,"unit":"mm"}"#,
        r#"{"dir":"left","n":125,"unit":"mm"}"#,
        r#"{"dir":"right","n":125,"unit":"mm","delete":1}"#,
        r#"{"ops":[{"op":"delete","id":21}]}"#,
    ] {
        assert!(auftrag::check_test(answer).is_err());
    }
}
#[test]
fn approval_is_bound_to_content_and_session() {
    let (mut p, c) = plan();
    let saved = p.doc.clone();
    p.start_ai(&c);
    let s = p.konto.pending.as_ref().unwrap();
    assert_eq!(s.payload, auftrag::test_input().unwrap().1);
    assert!(!s.payload.contains("Fiktives"));
    assert!(!s.payload.contains("Testkonto"));
    assert!(p.job.is_none());
    p.check_consent(s).unwrap();
    p.prompt.push('!');
    assert!(p.check_consent(s).is_err());
    p.prompt.pop();
    p.konto.selected = 0;
    assert!(p.check_consent(s).is_err());
    p.konto.selected = 1;
    p.doc.items[0].b.x += 0.1;
    assert!(p.check_consent(s).is_err());
    p.doc = saved.clone();
    p.konto.cancel_drawing();
    assert!(p.send_confirmed(&c).is_err());
    assert_eq!(p.doc, saved);
}
#[test]
fn approved_and_manual_work_agree_undo_and_reject() {
    for yes in [true, false] {
        let (mut p, c) = plan();
        let base = p.doc.clone();
        let manual = apply(
            &base,
            &[Op::Move {
                id: 21,
                dx: 0.125,
                dy: 0.,
            }],
        )
        .unwrap();
        p.start_ai(&c);
        let pending = p.konto.pending.take().unwrap();
        p.check_consent(&pending).unwrap();
        let ops =
            auftrag::check_reply(&base, pending.source, pending.focus, &pending.request, GOOD)
                .unwrap();
        let (tx, rx) = mpsc::channel();
        p.job = Some(Job {
            context: pending.context,
            linked: p.linked,
            rx,
            base: base.clone(),
            request: TEST.into(),
            since: std::time::Instant::now(),
            source: Some(21),
        });
        tx.send(Ok(ResponsePlan::Drawing(ops))).unwrap();
        p.poll(&c);
        assert_eq!(p.doc, base);
        assert_eq!(p.proposal.as_ref().unwrap().next, manual);
        p.resolve(yes);
        if yes {
            assert_eq!(p.doc, manual);
            p.history(false)
        }
        assert_eq!(p.doc, base)
    }
}
#[test]
fn astra_auswahl_veraendert_keine_modellfreigabe() {
    let (mut p,c) = plan();
    let mut profiles = p.konto.profiles.clone();
    let mut other = profiles[0].clone();
    other.name = "Zweites Testkonto".into();
    other.allowed = false;
    other.logged_in = false;
    profiles.push(other);
    let was = p.konto.verified().unwrap().1.slug;
    let render = |p:&mut Plan| {
        p.konto.show();
        let mut labels = Vec::new();
        for _ in 0..3 {
            let frame = c.run(RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO,vec2(1280.,720.))),
                ..Default::default()
            }, |ctx| p.konto_ui(ctx));
            labels = frame.shapes.iter().filter_map(|s| match &s.shape {
                eframe::egui::Shape::Text(t) => Some(t.galley.text().to_owned()),
                _=>None,
            }).collect::<Vec<_>>();
        }
        labels
    };
    p.konto.profiles=profiles.clone();
    assert!(render(&mut p).iter().any(|s|s=="Konto 1 für den KI-Agenten merken"));
    profiles[0].astra=true;
    p.konto.apply_event(Event::AgentChoice(profiles.clone(),0,String::new())).unwrap();
    assert!(render(&mut p).iter().any(|s|s=="Auswahl aufheben"));
    assert_eq!(p.konto.verified().unwrap().1.slug,was);
    p.konto.apply_event(Event::AgentChoice(profiles,1,String::new())).unwrap();
    assert!(p.konto.verified().is_none());
    assert!(!p.konto.remote);
}

#[test]
fn account_and_review_can_be_drawn_offline() {
    for size in [vec2(1440., 900.), vec2(1280., 720.), vec2(720., 640.)] {
        let (mut p, c) = plan();
        for screen in 0..2 {
            if screen == 0 {
                p.konto.show()
            } else {
                p.konto.open = false;
                p.start_ai(&c)
            }
            for _ in 0..3 {
                let out = c.run(
                    RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                        ..Default::default()
                    },
                    |ctx| p.konto_ui(ctx),
                );
                assert!(!out.shapes.is_empty())
            }
            assert!(p.konto.showing());
            assert!(p.job.is_none());
            assert!(p.konto.work.is_none())
        }
    }
}

#[test]
fn astra_auswahl_ersetzt_hinweis_nach_profilladen() {
    let mut konto = Konto::default();
    konto.astra_notice("Konto wählen".into());
    konto.apply_event(Event::Accounts(vec![], 0, String::new())).unwrap();
    assert_eq!(konto.note, Some(("Konto wählen".into(), true)));
    konto.apply_event(Event::AgentChoice(vec![], 0, "Auswahl aufgehoben".into())).unwrap();
    assert_eq!(konto.note, Some(("Auswahl aufgehoben".into(), false)));
}
