//! LIVE-04 · Prüffälle. Die Sollwerte stehen von Hand gerechnet unter
//! `Test/LIVE-04/Pruefblatt.csv`. Alle Preise und Kennwerte sind erfunden.
use super::{
    antwort::gefragt,
    fachauftrag::FACHAUFTRAG,
    lauf::rechnen,
    pruefrechner,
    tabelle::{zeilen, Spalte, Zelle},
    vergleich::{Gesamtstand, Grund, Urteil, Vergleich, FAECHER},
    vorgang::Vorgang,
    Entscheidungen, R,
};
use crate::{
    agent::fachauftraege::{
        probe::{ablauf, antwort, letzte_karte, operation, Fall},
        pruefen as antwort_pruefen, Antwort,
    },
    app::Plan,
    detail::{decode, encode, Basis, Draft},
    kern::{Item, Kind, Pt},
    mitrechnung::{dienst::Dienst, Abbruch, Fach, Guete, Kennwert, Modellstand, Stand},
    oeffnung::Auftrag,
    phasen::varianten,
    rahmen::agent::Rolle,
    referenzgebaeude::{bauen, leer, wand, zeichnen, Achse},
};
use eframe::egui::*;
use serde_json::{json, Value};
use std::time::Duration;

const GEDULD: Duration = Duration::from_secs(60);
/// Südfassade 6,00 × 3,00 m, 360 mm dick. Darin stecken 160 mm Dämmung.
const SUED: Achse = (Pt { x: 0., y: 0. }, Pt { x: 6., y: 0. });

fn pruefwerte(p: &mut Plan) {
    p.konto.ohne_ki();
    p.mitrechnung.dienst = Dienst::mit(pruefrechner::alle());
    p.mitrechnung.dienst.ruhe = Duration::ZERO;
    *p.entscheidungen = Entscheidungen::mit(pruefrechner::alle());
}
fn setzen(p: &mut Plan, breite: f64) {
    Auftrag::Setzen {
        wand: wand(p, SUED).unwrap(),
        mitte: 3.,
        bauart: "fenster_dk".into(),
        breite: Some(breite),
        hoehe: Some(1.5),
        bruestung: Some(0.9),
        band: None,
        richtung: None,
        verschattung: None,
    }
    .ausfuehren(p)
    .unwrap();
}
fn fassade(breite: f64) -> Box<Plan> {
    let mut p = leer("LIVE-04");
    pruefwerte(&mut p);
    zeichnen(&mut p, 3., &[(SUED, 0.36)]).unwrap();
    setzen(&mut p, breite);
    warten(&mut p);
    p
}
#[track_caller]
fn warten(p: &mut Plan) {
    assert!(p.entscheidungen_abwarten(GEDULD), "Die Ergebnisse kommen nicht.");
}
fn fenster(p: &Plan) -> &Item {
    p.doc.items.iter().find(|i| i.kind == Kind::Window).unwrap()
}
fn breite(p: &Plan) -> f64 {
    let f = fenster(p);
    (f.a.dist(f.b) * 1000.).round() / 1000.
}
fn verbreitern(p: &mut Plan, breite: f64) {
    let v = Vorgang::Fensterbreite { geschoss: 0, fenster: fenster(p).id, breite };
    p.entscheidung_ausfuehren(&v).unwrap();
    warten(p);
}
fn holzfaser(p: &mut Plan, mm: f32) {
    let id = wand(p, SUED).unwrap();
    let mut d = Draft::new(&p.book, Basis::read(&p.doc, id).unwrap());
    (d.spec.insulation, d.spec.wood) = (mm, true);
    let (doc, book) = d.checked(&p.doc, &p.book).unwrap();
    p.try_commit_all(doc, book, false).unwrap();
    warten(p);
}
fn merken(p: &mut Plan, name: &str) {
    p.entscheidung_ausfuehren(&Vorgang::Merken { name: name.into() }).unwrap();
    warten(p);
}
fn satz(p: &Plan) -> String {
    p.entscheidungen.verfolger.wirkung().expect("Wirkung").satz()
}
/// Drei Fassungen der Südfassade. Geöffnet bleibt danach der Entwurf C.
fn drei_varianten() -> Box<Plan> {
    let mut p = fassade(1.5);
    merken(&mut p, "A");
    verbreitern(&mut p, 2.);
    merken(&mut p, "B");
    verbreitern(&mut p, 1.5);
    holzfaser(&mut p, 240.);
    merken(&mut p, "C");
    p
}
fn z(wert: &str, differenz: Option<(&str, Urteil)>, hinweis: Option<&str>) -> Zelle {
    Zelle {
        wert: wert.into(),
        differenz: differenz.map(|(d, u)| (d.to_owned(), u)),
        hinweis: hinweis.map(str::to_owned),
    }
}
/// Vergleicht A, B und C mit dem Prüfblatt.
#[track_caller]
fn tabelle_pruefen(p: &Plan) {
    let e = &p.entscheidungen;
    let name = |n: u32| varianten::variante(&p.book, n).unwrap().name;
    let namen = [name(1), name(2), name(3)];
    assert_eq!(namen, ["A", "B", "C"]);
    let s: Vec<Spalte> =
        namen.iter().enumerate().map(|(i, n)| Spalte { name: n, stand: e.ergebnisse.get(&(i as u32 + 1)) }).collect();
    let t = zeilen(&s, 0, false);
    use Urteil::*;
    let gleich = Some(("unverändert", Neutral));
    let soll = [
        [
            z("5.760 €", None, None),
            z("6.000 €", Some(("+240 €", Schlechter)), None),
            // Der fehlende Preis ergibt keine scheinbare Ersparnis.
            z("bisher 4.500 €", None, Some("Unvollständig: Preis für Holzfaser 240 mm")),
        ],
        [z("36 %", None, None), z("64 %", Some(("+28 Prozentpunkte", Neutral)), None), z("36 %", gleich, None)],
        [
            z("162 W", None, None),
            z("180 W", Some(("+18 W", Schlechter)), None),
            z("135 W", Some(("−27 W", Besser)), None),
        ],
        [z("90 h", None, None), z("120 h", Some(("+30 h", Schlechter)), None), z("90 h", gleich, None)],
    ];
    assert_eq!(t.len(), 5);
    for (zeile, soll) in t.iter().zip(soll) {
        assert_eq!(zeile.zellen, soll, "{}", zeile.name);
    }
}

#[test]
fn satz_nennt_die_wirkung_jedes_schritts() {
    let mut p = fassade(1.5);
    verbreitern(&mut p, 2.);
    let soll =
        "Fenster 0,50 m breiter: +240 €, Sturz jetzt zu 64 % ausgelastet, +18 W Heizlast, +30 h Übertemperatur.";
    assert_eq!(satz(&p), soll);
    // Eine Variante zu merken ändert den Entwurf nicht. Der Satz bleibt.
    merken(&mut p, "B");
    assert_eq!(satz(&p), soll);
    p.history(false);
    p.history(false);
    // Vor dem neuen Ergebnis gehört der Satz erkennbar zum vorigen Schritt.
    p.entscheidungen_takt(None);
    assert!(!p.entscheidungen.verfolger.passt(p.modellrevision()));
    warten(&mut p);
    assert_eq!(
        satz(&p),
        "Fenster 0,50 m schmaler: −240 €, Sturz jetzt zu 36 % ausgelastet, −18 W Heizlast, −30 h Übertemperatur."
    );
    holzfaser(&mut p, 240.);
    assert_eq!(
        satz(&p),
        "Wand mit 80 mm mehr Dämmung und mit anderem Dämmstoff (Holzfaser): −27 W Heizlast. \
         Ohne Vergleich, weil Angaben fehlen: Kosten."
    );
}

/// Abnahmefall: drei Varianten vergleichen, eine übernehmen, zurücknehmen und
/// das Projekt neu öffnen.
#[test]
fn drei_varianten_der_suedfassade() {
    let mut p = drei_varianten();
    p.entscheidungen_oeffnen();
    warten(&mut p);
    tabelle_pruefen(&p);

    let vorher = (p.doc.clone(), encode(&p.doc, &p.book));
    let schritte = p.back.len();
    p.entscheidung_ausfuehren(&Vorgang::Uebernehmen { variante: 2 }).unwrap();
    assert_eq!(p.back.len(), schritte + 1, "Die Übernahme ist ein Schritt");
    assert_eq!(breite(&p), 2.);
    let liste = varianten::liste(&p.book);
    assert_eq!(liste.len(), 4);
    assert!(liste[3].sicherung && liste.iter().all(|v| v.vollstaendig));
    warten(&mut p);
    let heute = &p.entscheidungen.verfolger.heute(p.modellrevision()).unwrap().ergebnis;
    assert!(heute.gleich(p.entscheidungen.ergebnisse[&2].as_ref().unwrap()), "Entwurf und Variante B rechnen gleich");

    p.history(false);
    assert_eq!((p.doc.clone(), encode(&p.doc, &p.book)), vorher, "Die Rücknahme stellt alles wieder her");
    warten(&mut p);
    tabelle_pruefen(&p);

    // Neu öffnen: gleiche Varianten, gleiche Zahlen, nichts Altes.
    let (d, b) = decode(vorher.1.as_bytes()).unwrap();
    p.load_project(d, b, "LIVE-04 neu geöffnet");
    assert!(p.entscheidungen.verfolger.wirkung().is_none() && p.entscheidungen.ergebnisse.is_empty());
    p.entscheidungen_oeffnen();
    warten(&mut p);
    tabelle_pruefen(&p);
    assert_eq!(breite(&p), 1.5);
}

#[test]
fn aeltere_projektdateien_laden_unveraendert() {
    let mut p = drei_varianten();
    // So sahen Stände vor LIVE-04 aus: ohne die übrigen Bauteile.
    let mut alt: Value = serde_json::from_str(&encode(&p.doc, &p.book)).unwrap();
    for s in alt["cad_ng"]["renovation"]["states"].as_array_mut().unwrap() {
        assert!(s.as_object_mut().unwrap().remove("teile").is_some());
    }
    let (d, b) = decode(serde_json::to_string_pretty(&alt).unwrap().as_bytes()).unwrap();
    let neu: Value = serde_json::from_str(&encode(&d, &b)).unwrap();
    assert_eq!(neu, alt, "Laden und Speichern ergänzt nichts");

    p.load_project(d, b, "Älteres Projekt");
    let liste = varianten::liste(&p.book);
    assert_eq!(liste.len(), 3);
    assert!(liste.iter().all(|v| !v.vollstaendig && !v.sicherung));
    // Übernehmen geht weiterhin. Was der alte Stand nicht nennt, bleibt.
    let id = fenster(&p).id;
    let ausstattung = p.book.oeffnungen.zu(id).cloned();
    assert!(ausstattung.is_some());
    p.entscheidung_ausfuehren(&Vorgang::Uebernehmen { variante: 2 }).unwrap();
    assert_eq!(breite(&p), 2.);
    assert_eq!(p.book.oeffnungen.zu(id).cloned(), ausstattung);
    p.history(false);
    let zurueck: Value = serde_json::from_str(&encode(&p.doc, &p.book)).unwrap();
    assert_eq!(zurueck["cad_ng"]["renovation"], alt["cad_ng"]["renovation"]);
}

#[test]
fn was_hilft_ist_gerechnet_geordnet_und_nennt_den_zielkonflikt() {
    let mut p = fassade(2.75);
    p.entscheidungen_oeffnen();
    let vorher = encode(&p.doc, &p.book);
    warten(&mut p);
    let id = fenster(&p).id;
    let wand = wand(&p, SUED).unwrap();
    let weite = |breite| Vorgang::Fensterbreite { geschoss: 0, fenster: id, breite };
    let dicke = |dicke| Vorgang::Daemmung { geschoss: 0, wand, dicke };
    let raete = p.entscheidungen.raete.clone();
    let folge: Vec<_> = raete.iter().map(|r| r.vorgang.clone()).collect();
    assert_eq!(folge, [weite(2.25), weite(2.5), dicke(240.), dicke(200.)]);
    let teile: Vec<String> = raete.iter().map(|r| r.vergleich.teile().join(", ")).collect();
    assert_eq!(teile[0], "−240 €, Sturz jetzt zu 81 % ausgelastet, −18 W Heizlast, −30 h Übertemperatur");
    assert_eq!(teile[2], "+555 €, −24 W Heizlast");
    assert_eq!(raete[0].erledigt.len(), 2, "Sturz und Überwärmung sind gelöst");
    assert_eq!(raete[0].vergleich.zielkonflikt(), None);
    assert_eq!(
        raete[2].vergleich.zielkonflikt().unwrap(),
        "Zielkonflikt. Besser: Energie (−24 W Heizlast). Dafür schlechter: Kosten (+555 €)."
    );
    assert_eq!(encode(&p.doc, &p.book), vorher, "Die Proben ändern das Projekt nicht");

    // Die Übernahme ergibt genau das Ergebnis der Probe.
    for r in [&raete[0], &raete[2]] {
        let schritte = p.back.len();
        p.entscheidung_ausfuehren(&r.vorgang).unwrap();
        assert_eq!(p.back.len(), schritte + 1);
        warten(&mut p);
        assert_eq!(p.entscheidungen.verfolger.wirkung().unwrap().vergleich.teile(), r.vergleich.teile());
        p.history(false);
        warten(&mut p);
    }
}

#[test]
fn probe_auf_einem_anderen_geschoss_laesst_das_offene_stehen() {
    let p = bauen(&crate::referenzwohnhaus::GEBAEUDE).unwrap();
    let (aktiv, haus) = (p.book.index(), p.book.house.as_ref().unwrap());
    let v = (0..haus.levels.len())
        .filter(|ix| *ix != aktiv)
        .flat_map(|ix| haus.doc(&p.doc, ix).items.iter().filter(|i| i.kind == Kind::Window).map(move |i| (ix, i)))
        .map(|(geschoss, i)| Vorgang::Fensterbreite { geschoss, fenster: i.id, breite: i.a.dist(i.b) - 0.1 })
        .find_map(|v| v.erproben(&p.doc, &p.book, p.linked).ok().map(|m| (v, m)));
    let (v, (d, b)) = v.expect("Ein Fenster lässt sich schmaler planen");
    assert_eq!((b.index(), &d), (aktiv, &p.doc), "Das offene Geschoss bleibt unberührt");
    let Vorgang::Fensterbreite { geschoss, fenster, breite } = v else { unreachable!() };
    let neu = b.house.as_ref().unwrap().doc(&d, geschoss).items.iter().find(|i| i.id == fenster).unwrap();
    assert!((neu.a.dist(neu.b) - breite).abs() < 1e-6);
}

fn stand(wert: f64, offen: &[&str]) -> R<Stand> {
    Ok(Stand {
        guete: Guete::Ueberschlag,
        werte: vec![Kennwert { name: "Baukosten".into(), wert, einheit: "EUR".into() }],
        offen: offen.iter().map(|o| (*o).to_owned()).collect(),
        ..Default::default()
    })
}
fn nur_kosten(revision: [u64; 2], gerechnet: [u64; 2], s: R<Stand>) -> Gesamtstand {
    let mut g = Gesamtstand::neu(revision);
    g.eintragen(Fach::Kosten, gerechnet, s);
    g
}

#[test]
fn verglichen_werden_nur_vollstaendige_werte_desselben_stands() {
    let a = nur_kosten([1, 1], [1, 1], stand(1000., &[]));
    let kosten = |b: &Gesamtstand| Vergleich::neu(&a, b).fach(Fach::Kosten).clone();
    let delta = |b: &Gesamtstand| kosten(b).werte.first().and_then(|w| w.delta);
    assert_eq!(delta(&nur_kosten([2, 2], [2, 2], stand(1200., &[]))), Some(200.));

    let veraltet = nur_kosten([3, 3], [2, 2], stand(1200., &[]));
    assert_eq!((delta(&veraltet), kosten(&veraltet).grund), (None, Some(Grund::Veraltet([false, true]))));
    let leer = Gesamtstand::neu([2, 2]);
    assert_eq!((delta(&leer), kosten(&leer).grund), (None, Some(Grund::Ausstehend([false, true]))));
    let luecke = nur_kosten([2, 2], [2, 2], stand(900., &["Preis für das Dach"]));
    assert_eq!(delta(&luecke), None);
    assert_eq!(kosten(&luecke).grundtext(["A", "B"]).unwrap(), "Unvollständig bei „B“: Preis für das Dach");
    let fehler = nur_kosten([2, 2], [2, 2], Err("Abgebrochen.".into()));
    assert_eq!((delta(&fehler), kosten(&fehler).grundtext(["A", "B"])), (None, Some("Nicht gerechnet. B: Abgebrochen.".into())));
    let unzahl = nur_kosten([2, 2], [2, 2], stand(f64::NAN, &[]));
    assert!(matches!(kosten(&unzahl).grund, Some(Grund::Fehler(_))));

    // Fehlt auf beiden Seiten dasselbe, gilt die Differenz mit Vermerk.
    let x = nur_kosten([1, 1], [1, 1], stand(1000., &["Preis für das Dach"]));
    let y = nur_kosten([2, 2], [2, 2], stand(1100., &["Preis für das Dach"]));
    let v = Vergleich::neu(&x, &y);
    assert_eq!(v.fach(Fach::Kosten).werte[0].delta, Some(100.));
    assert_eq!(v.fach(Fach::Kosten).gemeinsam_offen, ["Preis für das Dach"]);
}

#[test]
fn abbruch_liefert_kein_ergebnis() {
    let p = fassade(1.5);
    let m = Modellstand { doc: p.doc.clone(), book: p.book.clone(), revision: [1, 1] };
    let halt = Abbruch::default();
    assert!(rechnen(&m, &pruefrechner::alle(), &halt).unwrap().vollzaehlig(&FAECHER));
    halt.setzen();
    assert!(rechnen(&m, &pruefrechner::alle(), &halt).is_none());
}

#[test]
fn namen_und_masse_werden_vor_der_aenderung_geprueft() {
    let mut p = fassade(1.5);
    merken(&mut p, "A");
    let (vorher, id) = (encode(&p.doc, &p.book), fenster(&p).id);
    let wand = wand(&p, SUED).unwrap();
    for v in [
        Vorgang::Merken { name: "A".into() },
        Vorgang::Merken { name: "  ".into() },
        Vorgang::Merken { name: "Sicherung vor R9".into() },
        Vorgang::Uebernehmen { variante: 7 },
        Vorgang::Fensterbreite { geschoss: 0, fenster: id, breite: 9. },
        Vorgang::Fensterbreite { geschoss: 0, fenster: id, breite: f64::NAN },
        Vorgang::Fensterbreite { geschoss: 5, fenster: id, breite: 1. },
        Vorgang::Fensterbreite { geschoss: 0, fenster: wand, breite: 1. },
        Vorgang::Daemmung { geschoss: 0, wand, dicke: 900. },
        Vorgang::Daemmung { geschoss: 0, wand: id, dicke: 200. },
    ] {
        assert!(p.entscheidung_ausfuehren(&v).is_err(), "{v:?}");
        assert_eq!(encode(&p.doc, &p.book), vorher, "{v:?}");
    }
}

fn breiten(p: &Plan) -> (f64, u32) {
    (breite(p), varianten::liste(&p.book).len() as u32)
}
#[test]
fn agent_nutzt_dieselben_vorgaenge() {
    let mut p = fassade(1.5);
    let id = fenster(&p).id;
    let auftrag = |id: u32| json!({"vorgang": "fensterbreite", "geschoss": 0, "fenster": id, "breite": 2.0});
    let v = ablauf(&mut p, &Fall { fach: &FACHAUFTRAG, gut: auftrag(id), unbekannt: auftrag(999), stand: breiten });
    assert_eq!(v.aenderungen[0].nachher.as_deref(), Some("2,00 m"));
    let merken = json!({"vorgang": "merken", "name": "Vom Agenten"});
    operation(&mut p, &FACHAUFTRAG, &merken, Some((json!({"vorgang": "merken"}), "name")), breiten);

    let mut p = drei_varianten();
    operation(&mut p, &FACHAUFTRAG, &json!({"vorgang": "uebernehmen", "variante": 2}), None, breiten);
}

#[test]
fn agent_erklaert_mit_belegten_zahlen() {
    let mut p = drei_varianten();
    p.entscheidungen_oeffnen();
    warten(&mut p);
    let vorher = encode(&p.doc, &p.book);
    let text = antwort(&FACHAUFTRAG, &json!({"vorgang": "erklaeren", "von": 1, "nach": 2}));
    let Antwort::Vorschlag(v) = antwort_pruefen(&p, &FACHAUFTRAG, &text).unwrap() else { panic!("Auskunft erwartet") };
    assert!(v.vorschau.auskunft);
    let kosten = v.vorschau.aenderungen.iter().find(|z| z.titel == "Kosten · Baukosten").unwrap();
    assert_eq!((kosten.vorher.as_deref(), kosten.nachher.as_deref()), (Some("5.760 €"), Some("6.000 € (+240 €)")));
    // C ist unvollständig. Eine Ersparnis darf die Auskunft nicht behaupten.
    let text = antwort(&FACHAUFTRAG, &json!({"vorgang": "erklaeren", "von": 1, "nach": 3}));
    let Antwort::Vorschlag(v) = antwort_pruefen(&p, &FACHAUFTRAG, &text).unwrap() else { panic!("Auskunft erwartet") };
    assert!(v.vorschau.aenderungen.iter().all(|z| !z.titel.starts_with("Kosten")));
    assert!(v.vorschau.unsicher.iter().any(|t| t.contains("Preis für Holzfaser 240 mm")));
    assert!((FACHAUFTRAG.ausfuehren)(&mut p, &v.json).is_err());
    assert_eq!(encode(&p.doc, &p.book), vorher);
}

#[test]
fn warum_teurer_beantwortet_plan_ohne_versand() {
    for (t, soll) in [
        ("Warum ist es teurer geworden?", true),
        ("Wieso ist die Heizlast gestiegen?", true),
        ("Warum ist die Wand schief?", false),
        ("Mach das Fenster billiger", false),
    ] {
        assert_eq!(gefragt(t), soll, "{t}");
    }
    let mut p = fassade(1.5);
    verbreitern(&mut p, 2.);
    p.prompt = "Warum ist es teurer geworden?".into();
    p.agent_senden(&Context::default());
    let e = p.rahmen.agent.verlauf.last().unwrap();
    assert_eq!(e.rolle, Rolle::Agent);
    assert!(e.text.starts_with("Fenster 0,50 m breiter.\nKosten · Baukosten: 5.760 € → 6.000 € (+240 €)"), "{}", e.text);
    assert!(p.job.is_none() && letzte_karte(&p).is_none() && p.prompt.is_empty());
}

#[test]
fn bereich_passt_in_alle_fenster_und_esc_schliesst() {
    let c = Context::default();
    let mut p = Box::new(Plan::new(&c));
    p.entry.open = false;
    let mut q = drei_varianten();
    p.load_project(std::mem::take(&mut q.doc), std::mem::take(&mut q.book), "LIVE-04");
    pruefwerte(&mut p);
    for (w, h) in [(1440., 900.), (1280., 720.), (720., 640.)] {
        let bild = |p: &mut Plan, events: Vec<Event>| {
            let raw = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(w, h))), events, ..Default::default() };
            let _ = c.run(raw, |c| p.ui(c));
        };
        p.entscheidungen_oeffnen();
        warten(&mut p);
        for fachlich in [false, true] {
            p.entscheidungen.fachlich = fachlich;
            p.entscheidungen.vorschau = Some(Vorgang::Uebernehmen { variante: 2 });
            for _ in 0..3 {
                bild(&mut p, vec![]);
            }
            assert!(p.entscheidungen.open && p.entscheidungen.vorschau.is_some());
        }
        let esc = || {
            vec![Event::Key { key: Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }]
        };
        bild(&mut p, esc());
        assert!(p.entscheidungen.open && p.entscheidungen.vorschau.is_none(), "Esc verwirft zuerst die Vorschau");
        bild(&mut p, vec![]);
        bild(&mut p, esc());
        assert!(!p.entscheidungen.open);
        for _ in 0..2 {
            bild(&mut p, vec![]);
        }
    }
}

#[test]
fn cae_preisabdeckung_ist_keine_ersparnis() {
    let stand_mit_luecke = |offen: f64, netto: f64| {
        let mut s = stand(netto, &[]).unwrap();
        s.werte.push(Kennwert {
            name: crate::mitrechnung::kosten::OFFENER_ANTEIL.into(), wert: offen, einheit: "%".into(),
        });
        nur_kosten([1, 1], [1, 1], Ok(s))
    };
    let a = stand_mit_luecke(5., 1000.);
    let b = stand_mit_luecke(10., 900.);
    let v = Vergleich::neu(&a, &b);
    let k = v.fach(Fach::Kosten);
    assert_eq!(k.grund, Some(Grund::Preisbasis));
    assert_eq!(k.werte[0].nachher, Some(900.));
    assert_eq!(k.werte[0].delta, None);
}
