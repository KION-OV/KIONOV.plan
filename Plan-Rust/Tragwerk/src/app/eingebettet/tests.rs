//! STR-12: Die Fachfläche ohne eigenes Fenster. Nur synthetische Daten.
use super::*;
use crate::app::einbau::Arbeitsplatz;

/// Das Katalogbeispiel als gewöhnliches Projekt aus PLAN.
fn projekt() -> Plan {
    let mut p = Plan::beispiel();
    p.bezug.beispiel = false;
    p
}
fn platz(c: &Context) -> Arbeitsplatz {
    Arbeitsplatz {
        app: App::eingebettet(c, projekt()),
    }
}
/// Ein Bild mit Kopfzeile, Navigation und Statuszeile wie in PLAN.
fn bild(
    c: &Context,
    a: &mut Arbeitsplatz,
    groesse: Vec2,
    tasten: bool,
    events: Vec<Event>,
) -> Vec<(String, Rect)> {
    let modifiers = events.iter().find_map(|e| match e {
        Event::Key { modifiers, .. } => Some(*modifiers),
        _ => None,
    });
    let eingabe = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, groesse)),
        events,
        modifiers: modifiers.unwrap_or_default(),
        focused: true,
        ..Default::default()
    };
    let mut frei = Rect::NOTHING;
    let out = c.run(eingabe, |c| {
        TopBottomPanel::top("system")
            .exact_height(60.)
            .show(c, |_| {});
        if groesse.x >= 1230. {
            SidePanel::left("kionov-bereiche")
                .exact_width(72.)
                .show(c, |_| {});
        }
        TopBottomPanel::bottom("status")
            .exact_height(34.)
            .show(c, |_| {});
        frei = c.available_rect();
        a.zeichnen(c, tasten);
    });
    let texte = out.shapes.iter().filter_map(|s| {
        let Shape::Text(t) = &s.shape else {
            return None;
        };
        let r = Rect::from_min_size(t.pos, t.galley.size());
        s.clip_rect
            .expand(1.)
            .contains_rect(r)
            .then(|| (t.galley.text().to_owned(), r))
    });
    let texte = texte.collect::<Vec<_>>();
    if !a.app.suche.offen {
        for (t, r) in &texte {
            assert!(
                frei.expand(2.).contains_rect(*r),
                "„{t}“ liegt außerhalb der Fläche bei {groesse:?} · {r:?}"
            );
        }
    }
    texte
}
fn taste(key: Key, modifiers: Modifiers) -> Vec<Event> {
    vec![Event::Key {
        key,
        physical_key: Some(key),
        pressed: true,
        repeat: false,
        modifiers,
    }]
}
const GROSS: Vec2 = vec2(1440., 900.);
const STRG: Modifiers = Modifiers {
    ctrl: true,
    command: true,
    ..Modifiers::NONE
};

/// Kopfzeile, Datei, Beispiel und KI-Konto gehören PLAN.
#[test]
fn eigene_rahmenteile_entfallen() {
    let c = Context::default();
    crate::design::style(&c);
    let mut a = platz(&c);
    for seite in [
        Seite::Arbeit,
        Seite::Projekt,
        Seite::Modell,
        Seite::Verlauf,
        Seite::Hilfe,
    ] {
        a.app.weg(seite);
        bild(&c, &mut a, GROSS, true, vec![]);
        let texte = bild(&c, &mut a, GROSS, true, vec![]);
        for fremd in [
            "Entwurf sichern",
            "Öffnen",
            "PLAN-Datei öffnen",
            "Entwurf laden",
            "Beispiel öffnen",
            "Einstellungen · KI-Agent",
        ] {
            assert!(
                texte.iter().all(|(t, _)| t != fremd),
                "{fremd} auf {}",
                seite.titel()
            );
        }
        assert!(texte.iter().any(|(t, _)| t == "Im Plan zeigen"));
    }
    a.app.anfordern(Aktion::Beispiel, &c);
    assert!(!a.app.plan.bezug.beispiel);
}

/// Alle Fachbereiche bleiben in jeder Breite erreichbar.
#[test]
fn fachbereiche_in_vier_breiten() {
    for breite in [1440., 1280., 1024., 720.] {
        let c = Context::default();
        crate::design::style(&c);
        let mut a = platz(&c);
        let g = vec2(breite, 720.);
        for &(name, id, _, _) in BEREICHE {
            a.app.zone(id);
            bild(&c, &mut a, g, true, vec![]);
            let texte = bild(&c, &mut a, g, true, vec![]);
            assert_eq!(gruppe(a.app.platz.seite()), name);
            let sichtbar = |s: &str| texte.iter().any(|(t, _)| t == s);
            if a.app.flaeche.width() >= REITER {
                for (reiter, ..) in BEREICHE {
                    assert!(sichtbar(reiter), "{reiter} bei {breite}");
                }
            } else {
                assert!(sichtbar(&format!("{name}  ⌄")), "{name} bei {breite}");
            }
            assert!(sichtbar("Im Plan zeigen") && sichtbar("Suchen"), "{breite}");
        }
    }
}

/// Regel des Einbaus: Der Stil von PLAN ist nach jedem Bild unverändert.
#[test]
fn stil_bleibt_beim_aufrufer() {
    let c = Context::default();
    crate::design::style(&c);
    c.style_mut(|s| {
        s.animation_time = 0.14;
        s.spacing.interact_size.y = 26.;
    });
    let vorher = c.style();
    let mut a = platz(&c);
    assert!(*c.style() == *vorher);
    for seite in [Seite::Arbeit, Seite::Modell, Seite::Hilfe] {
        a.app.weg(seite);
        bild(&c, &mut a, GROSS, true, vec![]);
        assert!(*c.style() == *vorher, "{}", seite.titel());
    }
    let innen = crate::design::im_plan(&vorher);
    assert_eq!(innen.spacing.interact_size.y, 36.);
    assert_eq!(innen.animation_time, 0.14);
}

#[test]
fn kuerzel_nur_wenn_plan_sie_freigibt() {
    let c = Context::default();
    crate::design::style(&c);
    let mut a = platz(&c);
    a.app.weg(Seite::Modell);
    bild(&c, &mut a, GROSS, true, vec![]);
    bild(&c, &mut a, GROSS, false, taste(Key::O, Modifiers::NONE));
    assert!(!a.app.ansicht.liste);
    bild(&c, &mut a, GROSS, true, taste(Key::O, Modifiers::NONE));
    assert!(a.app.ansicht.liste);
    // Diese drei gehören PLAN, auch wenn sie bis hierher durchkommen.
    for k in [Key::K, Key::O, Key::S] {
        bild(&c, &mut a, GROSS, true, taste(k, STRG));
        assert!(!a.app.suche.offen && a.app.pfad.is_none() && a.app.hinweis.is_none());
    }
    assert!(!a.offen());
    bild(&c, &mut a, GROSS, true, taste(Key::F, STRG));
    assert!(a.app.suche.offen);
}

#[test]
fn bauteil_hin_und_zurueck() {
    let c = Context::default();
    crate::design::style(&c);
    let mut a = platz(&c);
    let (id, ebene) = {
        let t = a.app.plan.teile.last().unwrap();
        (t.token.clone(), t.geschoss)
    };
    for seite in [Seite::Arbeit, Seite::Projekt, Seite::Modell] {
        a.app.weg(seite);
        a.app.wahl = None;
        a.zeigen(&id).unwrap();
        assert_eq!(a.planwahl(), Some(id.as_str()));
        assert_eq!(a.app.plan.aktiv, ebene);
        bild(&c, &mut a, GROSS, true, vec![]);
        assert_eq!(a.planwahl(), Some(id.as_str()));
    }
    assert!(a.zeigen("gibt-es-nicht").is_err());
    assert_eq!(a.planwahl(), Some(id.as_str()));

    let ziel = bild(&c, &mut a, GROSS, true, vec![])
        .into_iter()
        .find(|(t, _)| t == "Im Plan zeigen")
        .unwrap()
        .1
        .center();
    assert!(a.plansprung().is_none());
    bild(&c, &mut a, GROSS, true, vec![Event::PointerMoved(ziel)]);
    for pressed in [true, false] {
        let e = Event::PointerButton {
            pos: ziel,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        bild(&c, &mut a, GROSS, true, vec![e]);
    }
    assert_eq!(a.plansprung(), Some(id));
    assert!(a.plansprung().is_none());
}

/// Ein neuer Modellstand ohne Eingaben lässt Fachbereich und Auswahl stehen.
#[test]
fn neuer_stand_behaelt_ort_und_auswahl() {
    let c = Context::default();
    crate::design::style(&c);
    let mut a = platz(&c);
    let id = a.app.plan.teile[0].token.clone();
    a.zeigen(&id).unwrap();
    a.app.zone(9);
    a.app.wahl = Some(id.clone());
    let mut p = projekt();
    p.bezug.digest.push('0');
    let bezug = p.bezug.clone();
    a.app.neu_aufbauen(&c, p);
    assert_eq!(gruppe(a.app.platz.seite()), "Geotechnik");
    assert_eq!(a.planwahl(), Some(id.as_str()));
    assert!(a.app.plan.bezug == bezug);
    assert!(a.app.eingebettet && !a.offen());
}

#[test]
fn eingabe_gilt_als_offen_bis_zur_ruecknahme() {
    let c = Context::default();
    crate::design::style(&c);
    let mut a = platz(&c);
    assert!(!a.offen());
    // Außerhalb der großen 3D-Ansicht legt das Werkzeug sofort einen Stab an.
    a.app.zone(0);
    a.app.werkzeug(Werkzeug::Stab);
    assert!(a.offen());
    let texte = bild(&c, &mut a, GROSS, true, vec![]);
    assert!(texte.iter().any(|(t, _)| t == "Nicht gesichert"));
    // Ein Bauteil, das PLAN nicht kennt, hat dort kein Ziel.
    assert_eq!(a.planwahl(), None);
    a.verlauf_schritt(false);
    assert!(!a.offen());
    a.verlauf_schritt(true);
    assert!(a.offen());
}
/// STR-11 · Projektseite und Fortschreibung brauchen keine Projektdatei.
#[test]
fn projektseite_und_fortschreibung_ohne_datei() {
    let paar = crate::kplan::herkunft_test::Paar::neu();
    for p in [&paar.datei, &paar.speicher] {
        let c = Context::default();
        crate::design::style(&c);
        let mut a = Arbeitsplatz {
            app: App::eingebettet(&c, p.clone()),
        };
        a.app.weg(Seite::Projekt);
        bild(&c, &mut a, GROSS, true, vec![]);
        let texte = bild(&c, &mut a, GROSS, true, vec![]);
        assert!(texte
            .iter()
            .any(|(t, _)| t == "Wandachsen, ohne Einstufung der Tragfunktion"));
        let mut neu = p.clone();
        neu.bezug.digest = "0".repeat(64);
        neu.bezug.revision = "B".into();
        neu.teile[0].hoehe += 0.5;
        assert!(!a.app.rahmen.agent);
        a.app.neuer_stand(neu);
        assert!(!a.app.vergleich.is_empty() && a.app.rahmen.agent);
    }
}

/// STR-17: Künstlicher Anbieter anstelle von PLAN, ohne Netz.
struct Kunst(std::sync::atomic::AtomicUsize);
impl crate::ki::Anbieter for Kunst {
    fn lage(&self) -> crate::ki::Lage {
        crate::ki::Lage {
            titel: "Künstlicher Anbieter".into(),
            modell: "probe".into(),
            format: crate::ki::Format::Lokal,
            text_bytes: 5000,
            sperre: None,
            wartet: false,
        }
    }
    fn senden(
        &self,
        _: &Context,
        _: serde_json::Value,
        _: &std::sync::Arc<std::sync::atomic::AtomicBool>,
    ) -> Result<serde_json::Value, String> {
        Err("Der Test sendet nichts.".into())
    }
    fn einrichten(&self) {
        self.0.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }
}

/// STR-17: Die Fläche nennt den Anbieter aus PLAN. „KI und Konto“ öffnet die
/// Einrichtung dort und nie eine eigene.
#[test]
fn agent_zeigt_anbieter_und_konto_von_plan() {
    let c = Context::default();
    crate::design::style(&c);
    let mut a = platz(&c);
    a.app.werkzeug(Werkzeug::Agent);
    let hat = |texte: &[(String, Rect)], t: &str| texte.iter().any(|(s, _)| s == t);
    bild(&c, &mut a, GROSS, true, vec![]);
    let texte = bild(&c, &mut a, GROSS, true, vec![]);
    assert!(hat(&texte, "Ohne KI"), "Ohne Anbieter ist keine KI aktiv");

    let k = std::sync::Arc::new(Kunst(Default::default()));
    crate::ki::anbieten(&c, k.clone());
    bild(&c, &mut a, GROSS, true, vec![]);
    let texte = bild(&c, &mut a, GROSS, true, vec![]);
    assert!(hat(&texte, "Künstlicher Anbieter"));
    let ort = texte.iter().find(|(t, _)| t == "KI und Konto").unwrap().1;
    // Der Verweis folgt in derselben Zeile auf den Anbieter. Sein Rahmen
    // enthält den Einzug, die Schrift steht deshalb ganz rechts.
    let pos = ort.right_top() + vec2(-8., 10.);
    bild(&c, &mut a, GROSS, true, vec![Event::PointerMoved(pos)]);
    for pressed in [true, false] {
        let klick = Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        bild(&c, &mut a, GROSS, true, vec![klick]);
    }
    assert_eq!(k.0.load(std::sync::atomic::Ordering::Relaxed), 1);
    assert!(!a.app.agenten.offen(), "Keine eigene Einrichtung");
}

/// STR-17: Angaben aus PLAN einzeln wählen, in der Vorschau sehen, übernehmen
/// und zurücknehmen. Vor der Übernahme bleibt der Stand unverändert.
#[test]
fn angaben_aus_plan_ueber_die_vorschau() {
    use crate::{bilanz::Rolle, system::Körper, Angabe, Vorgabe};
    // Hoch genug, damit die ganze Leiste ohne Rollen sichtbar ist.
    const HOCH: Vec2 = vec2(1440., 2400.);
    let c = Context::default();
    crate::design::style(&c);
    let mut a = platz(&c);
    let id = a.app.plan.teile[0].token.clone();
    let leer = Körper {
        id: id.clone(),
        ..Default::default()
    };
    a.app.stand.system.teile = vec![leer];
    a.app.gesichert = a.app.stand.clone();
    a.app.wahl = None;
    let vorgabe = |angabe| Vorgabe {
        bauteil: id.clone(),
        titel: "Wand · EG".into(),
        angabe,
        begruendung: "Synthetische Begründung.".into(),
        quelle: None,
        gilt: true,
    };
    a.vorgaben(vec![
        vorgabe(Angabe::Material("C30/37".into())),
        vorgabe(Angabe::Tragfunktion(false)),
        vorgabe(Angabe::Auflast(1.5)),
    ]);
    assert!(!a.offen(), "Die Übergabe allein ändert nichts");
    a.app.werkzeug(Werkzeug::Agent);
    let klick = |a: &mut Arbeitsplatz, text: &str| {
        bild(&c, a, HOCH, true, vec![]);
        let texte = bild(&c, a, HOCH, true, vec![]);
        let ort = texte.iter().find(|(t, _)| t == text);
        let pos = ort
            .unwrap_or_else(|| panic!("Nicht sichtbar · {text}"))
            .1
            .center();
        bild(&c, a, HOCH, true, vec![Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            let e = Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            };
            bild(&c, a, HOCH, true, vec![e]);
        }
    };
    let sieht = |a: &mut Arbeitsplatz, text: &str| {
        bild(&c, a, HOCH, true, vec![]);
        let texte = bild(&c, a, HOCH, true, vec![]);
        texte.iter().any(|(t, _)| t.contains(text))
    };
    assert!(sieht(&mut a, "Angaben aus PLAN"));
    assert!(sieht(&mut a, "Annahme ohne Quelle"));
    let vorher = a.app.stand.clone();
    // Ohne Auswahl gibt es keine Vorschau.
    klick(&mut a, "In der Vorschau prüfen");
    assert!(a.app.platz.vorschau(&a.app.plan, &a.app.stand).is_none());
    klick(&mut a, "Wand · EG · Material C30/37");
    klick(&mut a, "In der Vorschau prüfen");
    let v = a.app.platz.vorschau(&a.app.plan, &a.app.stand).unwrap();
    assert_eq!(v.teile[0].material, "C30/37");
    assert_eq!(v.teile[0].rolle, Rolle::Offen, "Nicht gewählt");
    assert!(v.lasten.is_empty() && v.teile[0].e_gpa == 0.);
    assert!(a.app.stand == vorher && !a.offen());

    klick(&mut a, "Vorschlag übernehmen");
    assert_eq!(a.app.stand.system.teile[0].material, "C30/37");
    assert!(a.offen());
    a.app.werkzeug(Werkzeug::Agent);
    assert!(sieht(&mut a, "Übernommen."));
    a.verlauf_schritt(false);
    assert!(a.app.stand.system == vorher.system);
    assert!(!sieht(&mut a, "Übernommen."));
}
