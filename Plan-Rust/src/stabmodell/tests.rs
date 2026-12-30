//! Abnahme am Referenzbüro. Sollwerte: Plan-Rust/Test/STR-02/Handrechnung.md
//! und Plan-Rust/Test/STR-05/Handrechnung.md, vor dem ersten Lauf festgelegt.
use super::*;
use crate::{
    agent::fachauftraege,
    kern::Pt,
    mitrechnung::{Abbruch, Rechner},
};
use ::tragwerk::stabmodell::{Lagerart, Verlauf, Werte, GEBRAUCH};
use eframe::egui::Context;
use std::time::Duration;

const TRAEGER: &str = "traeger/1";

/// Referenzbüro mit einem Unterzug 30/50 zwischen zwei Stützen des Rasters.
fn buero() -> Box<Plan> {
    let mut p = crate::referenzgebaeude::bauen(&crate::referenzbuero::GEBAEUDE).unwrap();
    let traeger = crate::stuetze::Auftrag::Traeger {
        ebene: 0,
        typ: "T-STB30-50".into(),
        a: Pt::new(24., 7.5),
        b: Pt::new(30., 7.5),
        unter_decke: 0.,
    };
    traeger.ausfuehren(&mut p).unwrap();
    p
}
fn last(kn: f64) -> Auftrag {
    Auftrag::Last {
        name: "Klimagerät".into(),
        bauteil: "T-01".into(),
        stelle: 3.,
        kraft_x: 0.,
        kraft_y: 0.,
        kraft_unten: kn,
        veraenderlich: true,
        quelle: "Datenblatt".into(),
    }
}
fn modell(p: &Plan) -> Modell {
    let alle = auswerten(&p.stabstand(), &AtomicBool::new(false)).unwrap().unwrap();
    alle.into_iter().find(|m| m.staebe.iter().any(|s| s.bauteil == TRAEGER)).unwrap()
}
fn werte(m: &Modell) -> (&Werte, &Verlauf) {
    let w = m.werte().unwrap_or_else(|| panic!("{:?}", m.zustand));
    (w, &w.verlaeufe[TRAEGER])
}
#[track_caller]
fn nah(was: &str, ist: f64, soll: f64, tol: f64) {
    assert!((ist - soll).abs() <= tol, "{was}: {ist} statt {soll}");
}
fn mitte(v: &Verlauf, wert: fn(&::tragwerk::stabmodell::Schnitt) -> f64) -> f64 {
    let s = v.stationen.iter().min_by(|a, b| (a.x - 3.).abs().total_cmp(&(b.x - 3.).abs())).unwrap();
    assert!((s.x - 3.).abs() < 1e-6, "Keine Station in Feldmitte: {}", s.x);
    wert(&s.werte[GEBRAUCH])
}

#[test]
fn zusatzlast_wirkt_wie_von_hand_gerechnet() {
    let mut p = buero();
    let vorher = modell(&p);
    last(40.).ausfuehren(&mut p).unwrap();
    let nachher = modell(&p);
    let ((a, va), (b, vb)) = (werte(&vorher), werte(&nachher));
    let mut zuwachs: Vec<f64> = vec![];
    for (i, l) in vorher.lager.iter().enumerate() {
        assert_eq!(l.name, nachher.lager[i].name);
        let d = b.reaktionen[i][GEBRAUCH][2] - a.reaktionen[i][GEBRAUCH][2];
        if d.abs() > 0.01 {
            assert_eq!(l.art, Lagerart::Fuss, "{}", l.name);
            zuwachs.push(d);
        }
    }
    assert_eq!(zuwachs.len(), 2, "{zuwachs:?}");
    for d in zuwachs {
        nah("Zuwachs je Auflager", d, 20., 0.02);
    }
    nah("Moment", mitte(vb, |s| s.m[0]) - mitte(va, |s| s.m[0]), 60., 0.06);
    nah("Durchbiegung", mitte(vb, |s| s.w) - mitte(va, |s| s.w), 1.858, 0.019);
    for (w, name) in [(a, "vorher"), (b, "nachher")] {
        for fall in 0..4 {
            for i in 0..3 {
                nah(name, w.reaktion[fall][i] + w.last[fall][i], 0., 0.01_f64.max(1e-3 * w.last[fall][i].abs()));
            }
        }
    }
    assert_ne!(vorher.pruefwert, nachher.pruefwert);
}

#[test]
fn angaben_sind_ein_schritt_und_lassen_sich_zuruecknehmen() {
    let mut p = buero();
    let schritte = p.back.len();
    last(40.).ausfuehren(&mut p).unwrap();
    assert_eq!(p.back.len(), schritte + 1);
    assert_eq!(p.book.stabmodell.lasten.len(), 1);
    // Unverändert heißt kein Schritt.
    assert!(last(40.).ausfuehren(&mut p).is_err());
    assert_eq!(p.back.len(), schritte + 1);
    p.history(false);
    assert!(p.book.stabmodell.is_empty());
}

#[test]
fn ohne_halterung_ist_das_geschoss_beweglich() {
    let mut p = buero();
    Auftrag::Halterung { ebene: 0, x: false, y: false }.ausfuehren(&mut p).unwrap();
    let m = modell(&p);
    let Zustand::Beweglich(b) = &m.zustand else { panic!("{:?}", m.zustand) };
    assert!(b.bauteile.iter().any(|t| t == TRAEGER) && !b.rat.is_empty());
    // Die Mitrechnung meldet es ebenfalls.
    let r = crate::mitrechnung::tragwerk::Tragwerk;
    let stand = r.rechne(&p.stabstand(), &Abbruch::default()).unwrap().unwrap();
    assert!(stand.meldungen.iter().any(|m| m.stufe == Stufe::Problem && m.text.starts_with("Stabmodell im")));
    // Eingespannte Füße geben den Halt zurück.
    let stuetzen: Vec<String> = m.bauteile().into_iter().filter(|b| b.starts_with("stuetze")).map(kennung).collect();
    for s in stuetzen {
        Auftrag::Anschluss { bauteil: s, anfang_biegesteif: true, ende_biegesteif: false }.ausfuehren(&mut p).unwrap();
    }
    assert!(modell(&p).werte().is_some());
}

#[test]
fn altes_ergebnis_gilt_nach_einer_aenderung_als_ueberholt() {
    let c = Context::default();
    let mut p = buero();
    let mut e = Editor::default();
    let warten = |p: &Plan, e: &mut Editor| {
        for _ in 0..1200 {
            p.stabmodell_takt(&c, e);
            if e.stand.is_some() && !e.ueberholt(p.modellrevision()) {
                return;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        panic!("Kein Ergebnis");
    };
    warten(&p, &mut e);
    let alt = e.stand.as_ref().unwrap().0;
    last(40.).ausfuehren(&mut p).unwrap();
    p.stabmodell_takt(&c, &mut e);
    assert!(e.ueberholt(p.modellrevision()));
    assert_eq!(e.stand.as_ref().unwrap().0, alt, "Das alte Ergebnis bleibt bis zum neuen stehen.");
    warten(&p, &mut e);
    assert!(!e.ueberholt(p.modellrevision()));
}

#[test]
fn fenster_zeigt_jeden_zustand() {
    let c = Context::default();
    // Lädt die Schriften der Oberfläche in den Kontext.
    let _ = Plan::new(&c);
    let mut p = buero();
    p.konto.ohne_ki();
    p.stabmodell_oeffnen();
    let zeigen = |p: &mut Plan| {
        for _ in 0..1200 {
            let _ = c.run(Default::default(), |c| p.stabmodell_ui(c));
            if p.stabmodell.stand.is_some() && !p.stabmodell.ueberholt(p.modellrevision()) {
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        for b in ["", TRAEGER, "stuetze/1"] {
            p.stabmodell.bauteil = b.into();
            let _ = c.run(Default::default(), |c| p.stabmodell_ui(c));
            assert!(!p.stabmodell.bauteil.is_empty());
        }
    };
    zeigen(&mut p);
    Auftrag::Halterung { ebene: 0, x: false, y: true }.ausfuehren(&mut p).unwrap();
    zeigen(&mut p);
}

#[test]
fn agent_nutzt_dieselbe_operation() {
    let mut p = buero();
    let f = fachauftraege::finde("stabmodell").unwrap();
    let auszug = (f.auszug)(&p).unwrap();
    assert!(auszug.to_string().contains("T-01"), "{auszug}");
    let text = serde_json::to_string(&last(40.)).unwrap();
    let v = (f.vorschau)(&p, &text).unwrap();
    assert_eq!(v.betroffen, ["Zusatzlast Klimagerät"]);
    assert!(v.unsicher.iter().any(|s| s.starts_with("T-01: größtes Moment")), "{:?}", v.unsicher);
    assert!(p.book.stabmodell.is_empty(), "Die Vorschau ändert nichts.");
    let schritte = p.back.len();
    (f.ausfuehren)(&mut p, &text).unwrap();
    assert_eq!(p.back.len(), schritte + 1);
    let vom_agenten = p.book.stabmodell.clone();
    p.history(false);
    last(40.).ausfuehren(&mut p).unwrap();
    assert_eq!(p.book.stabmodell, vom_agenten);
}

#[test]
fn falsche_angaben_werden_abgelehnt() {
    let p = buero();
    let fehler = |a: Auftrag| a.anwenden(&p.book).unwrap_err();
    let anschluss = |b: &str| Auftrag::Anschluss { bauteil: b.into(), anfang_biegesteif: true, ende_biegesteif: true };
    assert!(fehler(anschluss("T-99")).contains("gibt es nicht"));
    assert!(fehler(anschluss("Wand")).contains("gibt es nicht"));
    assert!(fehler(last(0.)).contains("über 0"));
    assert!(fehler(last(f64::NAN)).contains("über 0"));
    assert!(fehler(Auftrag::Halterung { ebene: 99, x: false, y: false }).contains("Geschoss"));
    let mut weit = last(10.);
    if let Auftrag::Last { stelle, .. } = &mut weit {
        *stelle = 7.;
    }
    assert!(fehler(weit).contains("nur 6,00 m lang"));
    let mut ohne = last(10.);
    if let Auftrag::Last { quelle, .. } = &mut ohne {
        quelle.clear();
    }
    assert!(fehler(ohne).contains("Quelle"));
}

#[test]
fn angaben_folgen_bauteil_und_geschoss() {
    let mut p = buero();
    last(40.).ausfuehren(&mut p).unwrap();
    Auftrag::Anschluss { bauteil: "T-01".into(), anfang_biegesteif: true, ende_biegesteif: false }
        .ausfuehren(&mut p)
        .unwrap();
    let mut b = p.book.clone();
    b.stabmodell.frei.insert(1, [true, false]);
    b.tragwerk.traeger.clear();
    abgleichen(&mut b);
    assert!(b.stabmodell.enden.is_empty() && b.stabmodell.lasten.is_empty());
    umordnen(&mut b, &[None, Some(0)]);
    assert_eq!(b.stabmodell.frei.get(&0), Some(&[true, false]));
    umordnen(&mut b, &[None]);
    assert!(b.stabmodell.is_empty());
}

#[test]
fn projektdateien_ohne_angaben_bleiben_gleich() {
    let alt = serde_json::to_value(Book::default()).unwrap();
    assert!(alt.get("stabmodell").is_none());
    assert!(serde_json::from_value::<Book>(alt).unwrap().stabmodell.is_empty());
    let mut p = buero();
    last(40.).ausfuehren(&mut p).unwrap();
    let neu: Book = serde_json::from_value(serde_json::to_value(&p.book).unwrap()).unwrap();
    assert_eq!(neu.stabmodell, p.book.stabmodell);
}
