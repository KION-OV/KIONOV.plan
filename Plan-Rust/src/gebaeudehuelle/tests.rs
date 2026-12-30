//! ENE-02, ENE-03 · Abnahme und Regeln. Die Sollwerte stehen von Hand
//! gerechnet in `Test/ENE-02/Pruefblatt.csv` und `Test/ENE-03/Pruefblatt.csv`
//! und lagen vor dem ersten Programmwert fest.
use super::anschluesse::{Anschluss, Anschlussart as A};
use super::flaechen::Flaeche;
use super::stand::{auswerten, Huellstand};
use super::uebergabe::{Uebergabe, SCHEMA};
use super::*;
use crate::agent::fachauftraege::probe::{ablauf, Fall};
use crate::analyse::raumhuelle::Art;
use crate::app::Plan;
use crate::baukoerper::{Body, Kind as Koerper};
use crate::detail::{decode, encode};
use crate::fensterprobe::balkonbild;
use crate::heizlast::{Bauteilwerte, Kennwert as Uwert};
use crate::kern::Pt;
use crate::zonen::pruefhaus::{quelle, wohnhaus_mit_keller, zwei_raeume, zwei_zonen};
use crate::zonen::stand::{Grenzart, Ziel};
use crate::zonen::{Auftrag as Zonenauftrag, Konditionierung};
use serde_json::{json, Value};

const ENE02: &str = include_str!("../../Test/ENE-02/Pruefblatt.csv");
const ENE03: &str = include_str!("../../Test/ENE-03/Pruefblatt.csv");

fn soll(blatt: &str, kennung: &str) -> f64 {
    let zeile = blatt.lines().find(|z| z.split(';').next() == Some(kennung));
    let zeile = zeile.unwrap_or_else(|| panic!("{kennung} fehlt im Prüfblatt"));
    zeile.split(';').nth(3).unwrap().replace(',', ".").parse().unwrap()
}
#[track_caller]
fn nah(ist: f64, blatt: &str, kennung: &str) {
    let soll = soll(blatt, kennung);
    assert!((ist - soll).abs() < 1e-3, "{kennung}: {ist:.5} statt {soll:.5}");
}
fn stand(p: &Plan) -> Huellstand {
    auswerten(&p.doc, &p.book).unwrap()
}
fn summe(s: &Huellstand, passt: impl Fn(&Flaeche) -> bool) -> f64 {
    s.flaechen.iter().filter(|f| passt(f)).map(|f| f.flaeche).sum()
}
fn laenge(s: &Huellstand, art: A) -> f64 {
    s.anschluesse.iter().filter(|a| a.art == art).map(|a| a.laenge).sum()
}
fn richtung(f: &Flaeche, grad: f64) -> bool {
    f.planwinkel.is_some_and(|w| ((w - grad + 180.).rem_euclid(360.) - 180.).abs() < 1.)
}
fn nordpfeil(p: &mut Plan, nord: f64) {
    let mut b = p.book.clone();
    let mut v = serde_json::to_value(&b.analysis).unwrap();
    let w = |n: &str, e: &str, w: f64| json!({"name": n, "unit": e, "number": w});
    v["groups"][3] = json!({"source": "Synthetischer Lageplan", "version": "1", "values": [
        w("Breite N", "°", 46.5), w("Länge E", "°", 11.3),
        w("Nord ab Planoben rechtsherum", "°", nord), w("Ortzeit inkl. Sommerzeit", "h", 14.),
        w("Minute", "min", 0.), w("Versatz zu UTC", "h", 2.), w("Höhe Vergleichsstab", "m", 3.)]});
    b.analysis = serde_json::from_value(v).unwrap();
    p.try_commit_all(p.doc.clone(), b, false).unwrap();
}
/// Zwei Räume unter einem gedämmten Satteldach, First bei y = 2,50 m.
fn satteldach() -> Box<Plan> {
    let mut p = zwei_raeume().unwrap();
    let mut b = p.book.clone();
    let ring = [(-0.5, -0.5), (8.5, -0.5), (8.5, 5.5), (-0.5, 5.5)].map(|(x, y)| Pt::new(x, y)).to_vec();
    let mut v = Body::new(Koerper::Roof, ring, &b);
    v.z += 3.52 - v.z(&b);
    assert_eq!((v.depth, v.pitch), (0.24, 28.));
    b.analysis = serde_json::from_value(json!({"boundary": {"insulated_roof": v.id}})).unwrap();
    b.volumes.bodies.push(v);
    p.try_commit_all(p.doc.clone(), b, false).unwrap();
    p
}
fn kennwert(typ: &str, wert: f64, bezug: Bezug) -> Auftrag {
    Auftrag::Kennwert { typ: typ.into(), wert, bezug, quelle: quelle() }
}
/// Belegt alle Typen einer Art.
fn belegen(p: &mut Plan, art: A, wert: f64) {
    let typen: Vec<_> = stand(p).typen.into_iter().filter(|t| t.art == art).collect();
    assert!(!typen.is_empty(), "{art:?} fehlt");
    for t in typen {
        kennwert(&t.kennung, wert, Bezug::Plan).ausfuehren(p).unwrap();
    }
}

// ---- ENE-02 · Flächen ----

#[test]
fn flaechen_je_richtung_und_bereich_am_wohnhaus_mit_keller() {
    let s = stand(&wohnhaus_mit_keller().unwrap());
    assert!(!s.vorschlag && s.nord.is_none());
    for (grad, brutto, loch, netto) in
        [(0., "N1", "N2", "N3"), (90., "O1", "O2", "O3"), (180., "S1", "S2", "S3"), (270., "W1", "W2", "W3")]
    {
        let hier = |f: &Flaeche| f.huelle && f.neigung == Some(90.) && richtung(f, grad);
        nah(summe(&s, hier), ENE02, brutto);
        nah(summe(&s, |f| hier(f) && matches!(f.art, Art::Fenster | Art::Tuer)), ENE02, loch);
        nah(summe(&s, |f| hier(f) && f.art == Art::Aussenwand), ENE02, netto);
    }
    let bereich = |art| summe(&s, |f| f.huelle && f.bereich == art);
    nah(bereich(Grenzart::Aussenluft), ENE02, "H1");
    nah(bereich(Grenzart::Erdreich), ENE02, "H2");
    let decke = summe(&s, |f| f.huelle && matches!(f.art, Art::DeckeOben | Art::DeckeUnten));
    nah(decke, ENE02, "H3");
    nah(summe(&s, |f| f.huelle && f.art == Art::Dach), ENE02, "H4");
    nah(s.huelle, ENE02, "H5");
    for (neigung, k) in [(0., "H6"), (90., "H7"), (180., "H8")] {
        nah(summe(&s, |f| f.huelle && f.neigung == Some(neigung)), ENE02, k);
    }
    // Kellerwände und Kellerboden gehören nicht zur beheizten Hülle.
    nah(summe(&s, |f| !f.huelle), ENE02, "H9");
    nah(summe(&s, |_| true), ENE02, "H10");
    // Rechenstand und Liste stimmen überein.
    let bereiche: f64 = s.bereiche.iter().map(|b| b.flaeche).sum();
    assert!((bereiche - s.huelle).abs() < 1e-9);
}

#[test]
fn gemeinsame_flaeche_steht_einmal_auf_der_beheizten_seite() {
    let mut p = zwei_zonen().unwrap();
    let s = stand(&p);
    // Zwischen zwei beheizten Zonen liegt keine Hülle.
    assert!(s.flaechen.iter().filter(|f| f.gegenraum.is_some()).all(|f| !f.huelle));
    nah(s.huelle, ENE02, "Z6");
    Zonenauftrag::Aendern { zone: 2, name: None, konditionierung: Some(Konditionierung::Unbeheizt) }
        .ausfuehren(&mut p)
        .unwrap();
    let s = stand(&p);
    let wohnen = s.raeume.iter().position(|r| r.beheizt).unwrap();
    let hier = |f: &Flaeche| f.huelle && f.raum == wohnen;
    nah(summe(&s, |f| hier(f) && richtung(f, 0.)), ENE02, "Z1");
    nah(summe(&s, |f| hier(f) && richtung(f, 270.)), ENE02, "Z2");
    let innen: Vec<_> = s.flaechen.iter().filter(|f| f.gegenraum.is_some()).collect();
    assert!(innen.len() == 2 && innen.iter().all(|f| hier(f) && f.bereich == Grenzart::Unbeheizt));
    nah(innen.iter().map(|f| f.flaeche).sum(), ENE02, "Z3");
    nah(innen.iter().find(|f| f.art == Art::Tuer).unwrap().flaeche, ENE02, "Z4");
    nah(s.huelle, ENE02, "Z5");
    // Jede Kennung steht genau einmal.
    let mut ids: Vec<_> = s.flaechen.iter().map(|f| &f.kennung).collect();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), s.flaechen.len());
}

#[test]
fn leitwert_und_azimut_folgen_eingabe_und_nordrichtung() {
    let mut p = zwei_raeume().unwrap();
    let s = stand(&p);
    assert!(s.flaechen.iter().filter(|f| f.huelle).all(|f| f.u.is_err() && f.azimut.is_none()));
    assert!(s.befunde.iter().any(|b| b.text.contains("ohne U-Wert") && b.ziel.is_some()));
    let mut b = p.book.clone();
    b.heizung.eingabe = 1;
    for f in s.flaechen.iter().filter(|f| f.art == Art::Aussenwand) {
        let u = Some(Uwert { wert: 0.2, quelle: quelle(), eingabe: 1 });
        b.heizung.bauteile.insert(f.bauteil.clone(), Bauteilwerte { name: f.name.clone(), u, rand: None });
    }
    p.try_commit_all(p.doc.clone(), b, false).unwrap();
    nordpfeil(&mut p, 30.);
    let s = stand(&p);
    let aussen = s.bereiche.iter().find(|b| b.art == Grenzart::Aussenluft).unwrap();
    nah(aussen.leitwert, ENE02, "Z7");
    nah(s.flaechen.iter().filter(|f| f.huelle && f.art == Art::Aussenwand).filter_map(Flaeche::leitwert).sum(), ENE02, "Z7");
    let nord = s.flaechen.iter().find(|f| f.art == Art::Aussenwand && richtung(f, 0.)).unwrap();
    nah(nord.azimut.unwrap(), ENE02, "Z8");
    assert!(matches!(s.ziel(nord), Ziel::Bauteil { ix: 0, .. }));
}

#[test]
fn gedaemmtes_satteldach_hat_zwei_geneigte_haelften_und_einen_first() {
    let s = stand(&satteldach());
    let wand = |grad: f64| summe(&s, |f| f.huelle && f.neigung == Some(90.) && richtung(f, grad));
    for (grad, k) in [(0., "D3"), (180., "D3"), (90., "D4"), (270., "D4")] {
        nah(wand(grad), ENE02, k);
    }
    for grad in [0., 180.] {
        nah(summe(&s, |f| f.art == Art::Dach && f.neigung == Some(28.) && richtung(f, grad)), ENE02, "D5");
    }
    nah(s.huelle, ENE02, "D6");
    nah(laenge(&s, A::First), ENE03, "D1");
    nah(laenge(&s, A::Traufe), ENE03, "D2");
    nah(laenge(&s, A::Ortgang), ENE03, "D3");
    nah(laenge(&s, A::Aussenecke), ENE03, "D4");
    assert_eq!(laenge(&s, A::Dachrand), 0.);
}

// ---- ENE-03 · Längen ----

#[test]
fn anschluesse_am_wohnhaus_mit_unbeheiztem_keller() {
    let s = stand(&wohnhaus_mit_keller().unwrap());
    for (art, k) in [
        (A::Sockel, "S1"),
        (A::DeckenrandUnbeheizt, "S2"),
        (A::Kellerwand, "S3"),
        (A::Deckenrand, "S4"),
        (A::Dachanschluss, "S5"),
        (A::Traufe, "S6"),
        (A::Ortgang, "S7"),
        (A::First, "S8"),
        (A::Aussenecke, "E1"),
        (A::Innenecke, "E2"),
        (A::Innenwand, "E3"),
        (A::Fenstersturz, "F1"),
        (A::Fensterbank, "F2"),
        (A::Fensterschwelle, "F3"),
        (A::Fensterlaibung, "F4"),
        (A::Tuersturz, "F5"),
        (A::Tuerschwelle, "F6"),
        (A::Tuerlaibung, "F7"),
    ] {
        nah(laenge(&s, art), ENE03, k);
    }
    // Sonst steht nichts in der Liste, und jede Stelle führt in den Plan.
    let bekannt: f64 = s.typen.iter().map(|t| s.laenge(t)).sum();
    let alle: f64 = s.anschluesse.iter().map(|a| a.laenge).sum();
    assert!((bekannt - alle).abs() < 1e-6);
    assert!(s.anschluesse.iter().all(|a| !a.raeume.is_empty() && a.raeume.iter().all(|r| s.raeume[*r].beheizt)));
    assert!(s.anschluesse.iter().all(|a| matches!(s.stelle(a), Ziel::Bauteil { .. })));
    assert!(s.befunde.iter().any(|b| b.text.contains("First liegt außerhalb")));
}

/// Kein Meter liegt in zwei Randanschlüssen derselben Höhe.
fn keiner_doppelt(s: &Huellstand) {
    use A::*;
    let rand = |a: &&Anschluss| {
        !matches!(
            a.art,
            Aussenecke | Innenecke | Innenwand | Aufbauwechsel | Fenstersturz | Fensterbank | Fensterlaibung
                | Tuersturz | Tuerlaibung
        )
    };
    let liste: Vec<_> = s.anschluesse.iter().filter(rand).collect();
    for (i, a) in liste.iter().enumerate() {
        for b in &liste[i + 1..] {
            if (a.a[2] - b.a[2]).abs() > 0.6 {
                continue;
            }
            let weg = (a.b[0] - a.a[0], a.b[1] - a.a[1]);
            let l = weg.0.hypot(weg.1);
            let ort = |p: [f64; 3]| {
                let r = (p[0] - a.a[0], p[1] - a.a[1]);
                ((r.0 * weg.0 + r.1 * weg.1) / l, (r.0 * weg.1 - r.1 * weg.0) / l)
            };
            let (p, q) = (ort(b.a), ort(b.b));
            if p.1.abs() < 0.05 && q.1.abs() < 0.05 {
                let gemeinsam = p.0.max(q.0).min(l) - p.0.min(q.0).max(0.);
                assert!(gemeinsam < 1e-3, "{gemeinsam} m doppelt: {a:?}\n{b:?}");
            }
        }
    }
}

#[test]
fn balkon_ersetzt_den_deckenrand_und_die_schwelle() {
    let mut p = Box::new(Plan::new(&eframe::egui::Context::default()));
    balkonbild::laden(&mut p);
    let ohne = stand(&p);
    assert!(ohne.raeume.iter().all(|r| r.beheizt));
    assert_eq!(laenge(&ohne, A::Balkonplatte), 0.);
    balkonbild::auftrag(&balkonbild::sued()).ausfuehren(&mut p).unwrap();
    let s = stand(&p);
    nah(laenge(&s, A::Balkonplatte), ENE03, "B1");
    nah(laenge(&s, A::Balkonschwelle), ENE03, "B2");
    nah(laenge(&s, A::Deckenrand), ENE03, "B3");
    // Die Summe aller Längen bleibt gleich.
    let alle = |s: &Huellstand| s.anschluesse.iter().map(|a| a.laenge).sum::<f64>();
    assert!((alle(&s) - alle(&ohne)).abs() < 1e-6);
    keiner_doppelt(&s);
    let platte = s.typen.iter().find(|t| t.art == A::Balkonplatte).unwrap();
    assert!(platte.aufbau.contains("200 mm") && platte.aufbau.contains("Trennung 80 mm"), "{}", platte.aufbau);
    // Ohne Angabe zur Lagerung bleibt die Frage offen.
    balkonbild::auftrag(&balkonbild::knapp()).ausfuehren(&mut p).unwrap();
    assert!(stand(&p).befunde.iter().any(|b| b.text.contains("Lagerung fehlt")));
}

#[test]
fn kein_meter_zaehlt_doppelt() {
    keiner_doppelt(&stand(&wohnhaus_mit_keller().unwrap()));
    keiner_doppelt(&stand(&satteldach()));
}

// ---- ENE-03 · Kennwerte ----

#[test]
fn pauschale_gilt_bis_alle_anschluesse_belegt_sind() {
    let mut p = zwei_raeume().unwrap();
    let s = stand(&p);
    for (art, k) in [(A::Sockel, "Z1"), (A::Dachrand, "Z2"), (A::Aussenecke, "Z3"), (A::Innenwand, "Z4")] {
        nah(laenge(&s, art), ENE03, k);
    }
    assert!(!s.ansatz.einzeln && s.ansatz.zuschlag.annahme && s.ansatz.zuschlag.quelle.contains("EnEV"));
    nah(s.waermebruecken(), ENE03, "P1");
    assert_eq!(s.belegt, 0.);

    Auftrag::Pauschale { wert: 0.05, quelle: quelle() }.ausfuehren(&mut p).unwrap();
    let s = stand(&p);
    nah(s.waermebruecken(), ENE03, "P2");
    assert!(!s.ansatz.zuschlag.annahme);
    Auftrag::PauschaleZuruecksetzen.ausfuehren(&mut p).unwrap();
    assert!(Auftrag::PauschaleZuruecksetzen.anwenden(&p.doc, &p.book).is_err());

    // Ein Teil der Werte steht daneben, zählt aber nicht zusätzlich.
    belegen(&mut p, A::Sockel, 0.10);
    let s = stand(&p);
    nah(s.belegt, ENE03, "P3");
    nah(s.waermebruecken(), ENE03, "P1");
    belegen(&mut p, A::Dachrand, 0.08);
    belegen(&mut p, A::Aussenecke, -0.05);
    belegen(&mut p, A::Innenwand, 0.02);
    let s = stand(&p);
    assert!(s.ansatz.einzeln && s.ansatz.offen == 0);
    nah(s.waermebruecken(), ENE03, "P4");

    // Ein Wert weniger, und die Pauschale gilt wieder.
    let sockel = s.typen.iter().find(|t| t.art == A::Sockel).unwrap().kennung.clone();
    Auftrag::KennwertEntfernen { typ: sockel }.ausfuehren(&mut p).unwrap();
    nah(stand(&p).waermebruecken(), ENE03, "P1");
}

#[test]
fn kennwert_fuer_andere_masse_bleibt_offen() {
    let mut p = zwei_raeume().unwrap();
    let sockel = stand(&p).typen.into_iter().find(|t| t.art == A::Sockel).unwrap();
    kennwert(&sockel.kennung, 0.1, Bezug::Aussenmass).ausfuehren(&mut p).unwrap();
    let s = stand(&p);
    assert_eq!((s.belegt, s.ansatz.offen), (0., s.ansatz.typen));
    let b = s.befunde.iter().find(|b| b.text.contains("Der Kennwert gilt für Außenmaß")).unwrap();
    assert!(b.ziel.is_some());
    // An der Fensterlaibung spielt das Flächenmaß keine Rolle.
    let mut p = wohnhaus_mit_keller().unwrap();
    let t = stand(&p).typen.into_iter().find(|t| t.art == A::Fensterlaibung).unwrap();
    kennwert(&t.kennung, 0.04, Bezug::Aussenmass).ausfuehren(&mut p).unwrap();
    assert!((stand(&p).belegt - 0.04 * t.laenge).abs() < 1e-6);
}

#[test]
fn anderer_aufbau_macht_den_kennwert_ungueltig() {
    let mut p = zwei_raeume().unwrap();
    belegen(&mut p, A::Sockel, 0.10);
    let n = p.book.waermebruecken.kennwerte.len();
    let mut d = p.doc.clone();
    for i in d.items.iter_mut().filter(|i| i.thick == 0.3) {
        i.thick = 0.36;
    }
    p.try_commit_all(d, p.book.clone(), false).unwrap();
    let s = stand(&p);
    assert_eq!((s.belegt, s.ungenutzt.len()), (0., n));
    assert_eq!(p.book.waermebruecken.kennwerte.len(), n, "der Wert geht nicht verloren");
    p.history(false);
    nah(stand(&p).belegt, ENE03, "P3");
}

#[test]
fn jeder_auftrag_ist_ein_schritt_und_bleibt_beim_speichern() {
    let mut p = zwei_raeume().unwrap();
    let typ = stand(&p).typen[0].kennung.clone();
    let vorher = p.book.waermebruecken.clone();
    assert!(vorher.is_empty() && !encode(&p.doc, &p.book).contains("waermebruecken"));
    for a in [
        kennwert(&typ, 0.12, Bezug::Plan),
        Auftrag::Pauschale { wert: 0.05, quelle: quelle() },
        Auftrag::PauschaleZuruecksetzen,
        Auftrag::KennwertEntfernen { typ: typ.clone() },
    ] {
        let text = serde_json::to_string(&a).unwrap();
        assert_eq!(Auftrag::aus_json(&text).unwrap(), a);
        let (alt, schritte) = (p.book.waermebruecken.clone(), p.back.len());
        a.ausfuehren(&mut p).unwrap();
        let neu = p.book.waermebruecken.clone();
        assert_eq!(p.back.len(), schritte + 1, "{text}");
        p.history(false);
        assert_eq!(p.book.waermebruecken, alt);
        p.history(true);
        assert_eq!(p.book.waermebruecken, neu);
        let (d, b) = decode(encode(&p.doc, &p.book).as_bytes()).unwrap();
        assert_eq!(b.waermebruecken, neu);
        assert!((auswerten(&d, &b).unwrap().belegt - stand(&p).belegt).abs() < 1e-12);
    }
    // Derselbe Wert noch einmal ändert nichts.
    kennwert(&typ, 0.12, Bezug::Plan).ausfuehren(&mut p).unwrap();
    assert!(kennwert(&typ, 0.12, Bezug::Plan).anwenden(&p.doc, &p.book).is_err());
}

#[test]
fn falsche_angaben_erreichen_den_plan_nicht() {
    let mut p = zwei_raeume().unwrap();
    let typ = stand(&p).typen[0].kennung.clone();
    let ohne = heizlastquelle("", "");
    for a in [
        kennwert("a000000000000", 0.1, Bezug::Plan),
        kennwert(&typ, 9., Bezug::Plan),
        kennwert(&typ, f64::NAN, Bezug::Plan),
        Auftrag::Kennwert { typ: typ.clone(), wert: 0.1, bezug: Bezug::Plan, quelle: ohne.clone() },
        Auftrag::KennwertEntfernen { typ: typ.clone() },
        Auftrag::Pauschale { wert: -0.1, quelle: quelle() },
        Auftrag::Pauschale { wert: 0.05, quelle: ohne },
    ] {
        assert!(a.ausfuehren(&mut p).is_err(), "{a:?}");
        assert!(p.book.waermebruecken.is_empty());
    }
    for text in [
        json!({"auftrag": "kennwert", "typ": typ, "wert": 0.1, "bezug": "plan"}),
        json!({"auftrag": "kennwert", "typ": typ, "wert": 0.1, "bezug": "egal", "quelle": {"titel": "a", "stand": "b"}}),
        json!({"auftrag": "pauschale", "wert": 0.1, "quelle": {"titel": "a", "stand": "b"}, "mehr": 1}),
    ] {
        assert!(Auftrag::aus_json(&text.to_string()).is_err(), "{text}");
    }
    // Eine beschädigte Datei wird beim Öffnen erkannt.
    kennwert(&typ, 0.1, Bezug::Plan).ausfuehren(&mut p).unwrap();
    let datei = encode(&p.doc, &p.book);
    let mut v: Value = serde_json::from_str(&datei).unwrap();
    v["cad_ng"]["waermebruecken"]["kennwerte"][&typ]["eingabe"] = json!(7);
    assert!(decode(v.to_string().as_bytes()).is_err());
}
fn heizlastquelle(titel: &str, stand: &str) -> Quelle {
    Quelle { titel: titel.into(), stand: stand.into() }
}

#[test]
fn agent_und_fenster_verwenden_denselben_auftrag() {
    let mut p = zwei_raeume().unwrap();
    let typ = stand(&p).typen[0].kennung.clone();
    let quelle = json!({"titel": "Beispielvorgabe", "stand": "Index A"});
    let gut = json!({"auftrag": "kennwert", "typ": typ, "wert": 0.1, "bezug": "plan", "quelle": quelle});
    let unbekannt = json!({"auftrag": "kennwert", "typ": "a000000000000", "wert": 0.1, "bezug": "plan", "quelle": quelle});
    let v = ablauf(&mut p, &Fall { fach: &FACHAUFTRAG, gut, unbekannt, stand: |p| p.book.waermebruecken.clone() });
    assert!(v.betroffen[0].contains(" m") && v.unsicher.iter().any(|t| t.contains("pauschale Ansatz")));
    // Auch das große Haus passt in die Anfrage, ohne Raumschlüssel zu zeigen.
    let p = wohnhaus_mit_keller().unwrap();
    let text = (FACHAUFTRAG.auszug)(&p).unwrap().to_string();
    assert!(text.contains("Kellerwand") || text.contains("Sockel"));
    assert!(stand(&p).raeume.iter().all(|r| !text.contains(&r.key)));
}

// ---- Übergabe und laufende Zeichnung ----

#[test]
fn uebergabe_nennt_jede_flaeche_und_laenge_einmal() {
    let p = wohnhaus_mit_keller().unwrap();
    let s = stand(&p);
    let u = Uebergabe::aus(&s, &p.book.waermebruecken);
    assert!(u.schema == SCHEMA && u.zonen_bestaetigt);
    nah(u.inhalt.flaechen.iter().map(|f| f.flaeche).sum(), ENE02, "H10");
    let laengen: f64 = u.inhalt.anschlusstypen.iter().flat_map(|t| &t.stellen).map(|s| s.laenge).sum();
    let typen: f64 = u.inhalt.anschlusstypen.iter().map(|t| t.laenge).sum();
    assert!((laengen - typen).abs() < 1e-6);
    let v: Value = serde_json::from_str(&u.json()).unwrap();
    // Was fehlt, bleibt leer und wird nicht null als Zahl.
    assert!(v["inhalt"]["anschlusstypen"][0]["psi"].is_null());
    assert_eq!(v["inhalt"]["waermebruecken"]["zuschlag_annahme"], json!(true));
    assert!(v["inhalt"]["hinweise"].as_array().unwrap().iter().any(|t| t.as_str().unwrap().contains("Nicht erfasst")));
    assert_eq!(u, Uebergabe::aus(&stand(&p), &p.book.waermebruecken), "gleiches Modell, gleiche Übergabe");
}

#[test]
fn ansehen_aendert_nichts_und_folgt_der_zeichnung() {
    let mut p = wohnhaus_mit_keller().unwrap();
    let (datei, schritte) = (encode(&p.doc, &p.book), p.back.len());
    p.gebaeudehuelle.zeigen(0, None);
    let geduld = std::time::Duration::from_secs(60);
    p.huelle_abwarten(geduld);
    let alt = p.gebaeudehuelle.stand().expect("Ergebnis");
    assert!(encode(&p.doc, &p.book) == datei && p.back.len() == schritte);
    // Ein Fenster weniger: Die Wand wird größer, seine Anschlüsse entfallen.
    let mut d = p.doc.clone();
    let i = d.items.iter().position(|i| i.kind == crate::kern::Kind::Window && i.sill > 0.).unwrap();
    let f = d.items.remove(i);
    p.try_commit_all(d, p.book.clone(), false).unwrap();
    p.huelle_abwarten(geduld);
    let neu = p.gebaeudehuelle.stand().unwrap();
    assert!((neu.huelle - alt.huelle).abs() < 1e-6, "die Öffnung war ausgespart");
    let sturz = laenge(&alt, A::Fenstersturz) - laenge(&neu, A::Fenstersturz);
    assert!((sturz - f.a.dist(f.b)).abs() < 1e-6);
    // Ein leeres Blatt ist kein Fehler.
    let leer = auswerten(&Default::default(), &Default::default()).unwrap();
    assert!(leer.flaechen.is_empty() && leer.typen.is_empty() && !leer.ansatz.einzeln);
}
