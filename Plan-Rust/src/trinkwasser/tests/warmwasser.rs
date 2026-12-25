//! SAN-02 · Warmwasser. Alle Werte sind frei gewählt und synthetisch.
//! Bericht: Plan-Rust/Test/SAN-02/Warmwasser.md
use super::bedienung::{Tisch, GROSS};
use super::modell::{eingaben, plan_in};
use super::*;
use crate::rechnung::Zustand;
use crate::trinkwasser::block::{Block, Posten, Stufe};
use crate::trinkwasser::fenster::Reiter;
use crate::trinkwasser::warmwasser::{auswerten as warm, modell, Ergebnis, Warm, VERFAHREN};
use eframe::egui::{Context, Vec2};
use std::collections::BTreeSet;

fn block(angaben: &[(&str, f64)], art: Option<&str>) -> Block {
    let mut b = Block::default();
    for (k, v) in angaben {
        b.angaben.insert(k.to_string(), angabe(*v));
    }
    if let Some(a) = art {
        b.wahl.insert("art".into(), a.into());
    }
    b
}
fn zapfung(name: &str, menge: f64, temperatur: f64, beginn: f64, dauer: f64) -> Posten {
    let mut p = Posten {
        name: name.into(),
        werte: BTreeMap::new(),
        quelle: quelle(),
    };
    for (k, v) in [
        ("menge", menge),
        ("temperatur", temperatur),
        ("beginn", beginn),
        ("dauer", dauer),
    ] {
        p.werte.insert(k.into(), v);
    }
    p
}
pub(super) fn wasser() -> Block {
    let werte = [
        ("kalt", 10.),
        ("heiss", 60.),
        ("dichte", 1000.),
        ("waerme", 4.2),
        ("grenze", 3.),
    ];
    block(&werte, None)
}
/// Dusche und Spüle überschneiden sich, das Bad folgt am Abend.
pub(super) fn wohnung() -> Block {
    let mut b = block(&[("leistung", 2000.), ("nutzbar", 0.8)], Some("speicher"));
    b.posten = vec![
        zapfung("Dusche", 60., 40., 7., 6.),
        zapfung("Spüle", 20., 35., 7.05, 4.),
        zapfung("Bad", 150., 40., 19., 15.),
    ];
    b.bezug = [NAH, FERN, OBEN].map(|id| id.to_string()).into();
    b
}
fn mit(wasser: Block, einheit: Block) -> Kennwerte {
    let mut k = kennwerte(&netz(0., 4.));
    let w = Warm {
        wasser,
        einheiten: BTreeMap::from([("Wohnung 1".to_string(), einheit)]),
        ..Default::default()
    };
    k.warm.insert(1, w);
    k.pruefe().unwrap();
    k
}
fn ergebnis(k: &Kennwerte) -> Ergebnis {
    let n = netz(0., 4.);
    warm(&n, &n.ordne(), k, "A").unwrap()
}
fn wert(e: &Ergebnis, bezug: &str) -> f64 {
    e.wert(bezug)
        .unwrap_or_else(|| panic!("{bezug} fehlt: {:?}", e.meldungen))
}
fn meldet(e: &Ergebnis, stufe: Stufe, text: &str) -> bool {
    e.meldungen
        .iter()
        .any(|m| m.stufe == stufe && m.text.contains(text))
}

/// Von Hand mit 1 kg/l und 4,2 kJ/(kg·K):
/// Dusche 60 · 4,2 · 30 / 3600 = 2,1 kWh in 0,1 h, also 21 kW.
/// Spüle 20 · 4,2 · 25 / 3600 = 0,58333 kWh in 1/15 h, also 8,75 kW.
/// Bad 150 · 4,2 · 30 / 3600 = 5,25 kWh in 0,25 h, also 21 kW.
/// Von 7:03 bis 7:06 laufen Dusche und Spüle zugleich mit 29,75 kW.
#[test]
fn bedarf_und_gleichzeitige_zapfung_stimmen_mit_der_handrechnung() {
    let e = ergebnis(&mit(wasser(), wohnung()));
    gleich(wert(&e, "bedarf-00.tagesbedarf"), 7.933_333_333_333_333);
    // 60 · 0,6 + 20 · 0,5 + 150 · 0,6 Liter bei 60 °C
    gleich(wert(&e, "bedarf-00.volumen"), 136.);
    gleich(wert(&e, "bedarf-00.spitzenleistung"), 29_750.);
    // 29,75 kW · 3600 / (4,2 · 50 K) = 510 l/h
    gleich(wert(&e, "bedarf-00.spitzendurchfluss"), 0.51);
    let l = e.stand.as_ref().unwrap().ergebnisse["bedarf-00"]
        .gueltig()
        .unwrap();
    gleich(l.zwischenwerte["zeitpunkt_der_spitze"].0, 7.05);
    assert_eq!(l.zwischenwerte["gleichzeitige_zapfungen"].0, 2.);
}

/// Am Abend fehlen (21 − 2) kW · 0,25 h = 4,75 kWh, morgens nur 2,45 kWh.
/// 4,75 · 3600 / (4,2 · 50) = 81,42857 l, bei 80 % Nutzung 101,78571 l.
#[test]
fn speicher_folgt_der_summenlinie_und_die_bilanz_schliesst() {
    let e = ergebnis(&mit(wasser(), wohnung()));
    gleich(wert(&e, "erzeugung-00.speicher"), 101.785_714_285_714_29);
    let l = e.stand.as_ref().unwrap().ergebnisse["erzeugung-00"]
        .gueltig()
        .unwrap();
    gleich(l.zwischenwerte["groesster_fehlbetrag"].0, 4.75);
    // Was am Tag entnommen wird, heizt der Erwärmer am selben Tag nach.
    gleich(
        l.zwischenwerte["nachheizung_am_zweiten_tag"].0,
        l.zwischenwerte["entnahme_je_tag"].0,
    );
    assert!(meldet(&e, Stufe::Warnung, "Bereitschaftsverlust"));
}

/// Gegenprobe in Sekundenschritten, ohne die Ereignisse des Verfahrens.
#[test]
fn unabhaengige_gegenprobe_in_sekunden() {
    let e = ergebnis(&mit(wasser(), wohnung()));
    let zapfungen = [
        (2.1, 25_200, 360),
        (20. * 4.2 * 25. / 3600., 25_380, 240),
        (5.25, 68_400, 900),
    ];
    let last = |s: i64| -> f64 {
        let mut p = 0.;
        for (kwh, beginn, dauer) in zapfungen {
            if s >= beginn && s < beginn + dauer {
                p += kwh * 3600. / dauer as f64;
            }
        }
        p
    };
    let (mut fehlt, mut max, mut spitze) = (0f64, 0f64, 0f64);
    for s in 0..2 * 86_400i64 {
        let p = last(s % 86_400);
        spitze = spitze.max(p);
        fehlt = (fehlt + (p - 2.) / 3600.).max(0.);
        max = max.max(fehlt);
    }
    gleich(wert(&e, "bedarf-00.spitzenleistung"), spitze * 1000.);
    let liter = max * 3600. / (4.2 * 50.) / 0.8;
    gleich(wert(&e, "erzeugung-00.speicher"), liter);
}

#[test]
fn anschliessende_zapfungen_gelten_nicht_als_gleichzeitig() {
    let mut w = wohnung();
    // 7,1 h und 7 h + 6 min sind derselbe Zeitpunkt.
    w.posten = vec![
        zapfung("Erste", 60., 40., 7., 6.),
        zapfung("Zweite", 60., 40., 7.1, 6.),
    ];
    let e = ergebnis(&mit(wasser(), w.clone()));
    gleich(wert(&e, "bedarf-00.spitzenleistung"), 21_000.);
    // Dieselben Zapfungen über Mitternacht ergeben denselben Speicher.
    let morgens = wert(&e, "erzeugung-00.speicher");
    w.posten = vec![
        zapfung("Erste", 60., 40., 23.95, 6.),
        zapfung("Zweite", 60., 40., 0.05, 6.),
    ];
    let e = ergebnis(&mit(wasser(), w));
    gleich(wert(&e, "bedarf-00.spitzenleistung"), 21_000.);
    gleich(wert(&e, "erzeugung-00.speicher"), morgens);
}

#[test]
fn grenzfall_der_heizleistung() {
    // Genau der Tagesbedarf über 24 h reicht gerade noch.
    let genau = 7.933_333_333_333_333 / 24. * 1000.;
    let mut w = wohnung();
    w.angaben.insert("leistung".into(), angabe(genau));
    let e = ergebnis(&mit(wasser(), w.clone()));
    let l = wert(&e, "erzeugung-00.speicher");
    assert!((l - 110.729_166_666).abs() < 1e-3, "{l}");
    // Etwas weniger reicht nie, gleich mit welchem Speicher.
    w.angaben.insert("leistung".into(), angabe(genau * 0.99));
    let e = ergebnis(&mit(wasser(), w));
    assert_eq!(e.wert("erzeugung-00.speicher"), None);
    assert!(meldet(&e, Stufe::Offen, "deckt den Bedarf"));
}

#[test]
fn durchfluss_braucht_die_spitze_und_warnt_bei_zu_wenig_leistung() {
    let mut w = wohnung();
    w.wahl.insert("art".into(), "durchfluss".into());
    let e = ergebnis(&mit(wasser(), w.clone()));
    gleich(wert(&e, "erzeugung-00.leistung"), 29_750.);
    gleich(wert(&e, "erzeugung-00.speicher"), 0.);
    assert!(meldet(&e, Stufe::Warnung, "2000 W deckt"));
    w.angaben.insert("leistung".into(), angabe(29_750.));
    let e = ergebnis(&mit(wasser(), w));
    assert!(!meldet(&e, Stufe::Warnung, "deckt"));
}

/// Zwei gleiche Wohnungen an einem Erwärmer verdoppeln Bedarf und Spitze.
#[test]
fn gemeinsamer_erwaermer_fasst_alle_einheiten_zusammen() {
    let mut einheit = wohnung();
    einheit.wahl.clear();
    let mut w = wasser();
    w.wahl.insert("art".into(), "durchfluss".into());
    let mut k = mit(w, einheit.clone());
    let warm = k.warm.get_mut(&1).unwrap();
    warm.einheiten.insert("Wohnung 2".into(), einheit);
    let e = ergebnis(&k);
    gleich(wert(&e, "bedarf-alle.spitzenleistung"), 59_500.);
    gleich(wert(&e, "erzeugung-alle.leistung"), 59_500.);
    assert_eq!(e.wert("erzeugung-00.leistung"), None);
    assert!(!meldet(&e, Stufe::Offen, "wählen"));
    // Beide Einheiten nennen dieselben Entnahmestellen.
    assert!(meldet(&e, Stufe::Warnung, "in mehreren Nutzungseinheiten"));
}

/// π · 0,016² / 4 · 1000 = 0,2010619 l/m. Bis „nah“ sind es 12 m, bis „fern“
/// 30 m und bis „oben“ 29 m.
#[test]
fn wasserinhalt_entscheidet_ueber_die_zirkulation() {
    let e = ergebnis(&mit(wasser(), wohnung()));
    for (id, inhalt) in [
        (NAH, 2.412_743_157_956_961),
        (FERN, 6.031_857_894_892_402),
        (OBEN, 5.830_795_965_062_656),
    ] {
        gleich(wert(&e, &format!("inhalt_{id}.inhalt")), inhalt);
        gleich(wert(&e, &format!("grenze_{id}.reserve")), 3. - inhalt);
    }
    let noetig: Vec<Option<u32>> = e
        .meldungen
        .iter()
        .filter(|m| m.text.contains("Zirkulation"))
        .map(|m| m.ort)
        .collect();
    assert_eq!(noetig, [Some(FERN), Some(OBEN)]);
    // 6,03186 l bei 720 l/h stehen 0,50265 min an.
    let l = e.stand.as_ref().unwrap().ergebnisse[&format!("inhalt_{FERN}")]
        .gueltig()
        .unwrap();
    gleich(l.zwischenwerte["ausstosszeit"].0, 0.502_654_824_574_366_8);

    // Genau an der Grenze ist noch keine Zirkulation nötig.
    let mut w = wasser();
    w.angaben
        .insert("grenze".into(), angabe(6.031_857_894_892_402));
    let e = ergebnis(&mit(w, wohnung()));
    assert!(!meldet(&e, Stufe::Warnung, "Zirkulation"));
}

#[test]
fn fehlende_angaben_bleiben_offen_und_werden_genannt() {
    for (weg, text) in [
        ("kalt", "Kaltwassertemperatur fehlt"),
        ("heiss", "Temperatur am Erwärmer fehlt"),
        ("dichte", "Dichte des Wassers fehlt"),
        ("waerme", "Spezifische Wärmekapazität fehlt"),
    ] {
        let mut w = wasser();
        w.angaben.remove(weg);
        let e = ergebnis(&mit(w, wohnung()));
        assert!(meldet(&e, Stufe::Offen, text), "{:?}", e.meldungen);
        assert_eq!(e.wert("bedarf-00.tagesbedarf"), None);
        // Der Wasserinhalt hängt davon nicht ab.
        assert!(e.wert(&format!("inhalt_{NAH}.inhalt")).is_some());
    }
    let mut w = wasser();
    w.angaben.remove("grenze");
    let e = ergebnis(&mit(w, wohnung()));
    assert!(meldet(&e, Stufe::Offen, "Zulässiger Wasserinhalt"));
    for (weg, text) in [
        ("leistung", "Heizleistung fehlt"),
        ("nutzbar", "Nutzbarer Anteil"),
    ] {
        let mut w = wohnung();
        w.angaben.remove(weg);
        assert!(meldet(&ergebnis(&mit(wasser(), w)), Stufe::Offen, text));
    }
    let mut w = wohnung();
    w.wahl.clear();
    let e = ergebnis(&mit(wasser(), w));
    assert!(meldet(&e, Stufe::Offen, "Speicher oder Durchfluss wählen"));
    let mut w = wohnung();
    w.posten.clear();
    w.bezug.remove(&NAH.to_string());
    let e = ergebnis(&mit(wasser(), w));
    assert!(meldet(&e, Stufe::Offen, "Zapfungen fehlen"));
    assert!(meldet(&e, Stufe::Hinweis, "keiner Nutzungseinheit"));

    // Ohne Rohr gibt es keinen Innendurchmesser und keinen Inhalt.
    let mut k = mit(wasser(), wohnung());
    let s = k.straenge.get_mut(&1).unwrap();
    s.strecken.remove(&8);
    let e = ergebnis(&k);
    assert_eq!(e.wert(&format!("inhalt_{NAH}.inhalt")), None);
    assert!(meldet(&e, Stufe::Offen, "Strecke 8 · Rohr"));
}

#[test]
fn ungueltige_angaben_werden_abgelehnt() {
    let gut = mit(wasser(), wohnung());
    let mut falsch: Vec<Block> = Vec::new();
    let mut b = wohnung();
    b.angaben.insert("unbekannt".into(), angabe(1.));
    falsch.push(b);
    let mut b = wohnung();
    b.angaben.insert("nutzbar".into(), angabe(1.2));
    falsch.push(b);
    let mut b = wohnung();
    b.posten[0].quelle.titel.clear();
    falsch.push(b);
    let mut b = wohnung();
    b.posten[0].werte.remove("dauer");
    falsch.push(b);
    let mut b = wohnung();
    b.wahl.insert("art".into(), "irgendwas".into());
    falsch.push(b);
    let mut b = wohnung();
    b.bezug.insert("Bad".into());
    falsch.push(b);
    for b in falsch {
        let mut k = gut.clone();
        let w = k.warm.get_mut(&1).unwrap();
        w.einheiten.insert("Wohnung 1".into(), b);
        assert!(k.pruefe().is_err(), "{k:?}");
    }
    // Zu heißes Nutzwasser fällt erst mit dem Erwärmer auf.
    let mut b = wohnung();
    b.posten[0].werte.insert("temperatur".into(), 65.);
    let e = ergebnis(&mit(wasser(), b));
    assert!(meldet(&e, Stufe::Offen, "Nutztemperatur 65,0 °C"));
}

#[test]
fn laengeres_netz_macht_das_ergebnis_veraltet() {
    let k = mit(wasser(), wohnung());
    let n = netz(0., 4.);
    let rechenmodell = |n: &Netz| {
        let w = &k.warm[&1];
        modell(n, &n.ordne(), &k, w, &BTreeSet::new(), "A")
    };
    let mut s = crate::rechnung::Rechenstand::default();
    s.uebernehme(rechenmodell(&n)).unwrap();
    s.rechne(VERFAHREN).unwrap();
    let mut neu = n.clone();
    neu.strecken.get_mut(&8).unwrap().laenge = 4.;
    let betroffen = s.uebernehme(rechenmodell(&neu)).unwrap();
    // Nur die Leitung zu „nah“ ist betroffen, der Bedarf gilt weiter.
    let namen = [format!("grenze_{NAH}"), format!("inhalt_{NAH}")];
    assert_eq!(betroffen, BTreeSet::from(namen.clone()));
    for n in &namen {
        assert!(matches!(s.zustand(n), Some(Zustand::Veraltet { .. })));
    }
    assert_eq!(s.wert(&format!("inhalt_{NAH}.inhalt")), None);
    assert_eq!(s.zustand("bedarf-00"), Some(&Zustand::Gueltig));
    s.rechne(VERFAHREN).unwrap();
    gleich(
        s.wert(&format!("inhalt_{NAH}.inhalt")).unwrap(),
        14. * 0.201_061_929_829_746_74,
    );
}

fn vorgaenge() -> Vec<Vorgang> {
    vec![
        Vorgang::Warmwasser {
            strang: 1,
            angabe: wasser(),
        },
        Vorgang::Nutzungseinheit {
            strang: 1,
            name: "Wohnung 1".into(),
            angabe: Some(wohnung()),
        },
    ]
}

#[test]
fn speichern_laden_ruecknahme_und_bericht() {
    let mut p = plan_in(&Context::default());
    p.trinkwasser_ausfuehren(&eingaben()).unwrap();
    // Alte Projekte ohne Warmwasser bleiben im gespeicherten Text unverändert.
    assert!(!crate::detail::encode(&p.doc, &p.book).contains("\"warm\""));
    let vorher = p.book.trinkwasser.clone();
    for v in vorgaenge() {
        let json = serde_json::to_string(&v).unwrap();
        assert_eq!(Vorgang::aus_json(&json).unwrap(), v);
    }
    p.trinkwasser_ausfuehren(&vorgaenge()).unwrap();
    let text = crate::detail::encode(&p.doc, &p.book);
    let (d, b) = crate::detail::decode(text.as_bytes()).unwrap();
    assert_eq!(b.trinkwasser, p.book.trinkwasser);
    let datei = dateien(&d, &b).remove(0);
    let bericht = String::from_utf8(datei.1).unwrap();
    for t in [
        "Warmwasser · Trinkwasser 01",
        "Wohnung 1",
        "Synthetischer Prüffall",
        "Zirkulation oder Begleitheizung",
    ] {
        assert!(bericht.contains(t), "{t}");
    }
    p.history(false);
    assert_eq!(p.book.trinkwasser, vorher);

    // Entfernen der letzten Angabe hinterlässt keinen leeren Eintrag.
    p.trinkwasser_ausfuehren(&vorgaenge()[1..]).unwrap();
    let weg = Vorgang::Nutzungseinheit {
        strang: 1,
        name: "Wohnung 1".into(),
        angabe: None,
    };
    p.trinkwasser_ausfuehren(std::slice::from_ref(&weg))
        .unwrap();
    assert!(p.book.trinkwasser.warm.is_empty());
    assert!(p.trinkwasser_ausfuehren(&[weg]).is_err());
}

/// Neue Nutzungseinheit mit echten Klicks bis zur Übernahme und Rücknahme.
#[test]
fn nutzungseinheit_anlegen_vormerken_uebernehmen() {
    let mut t = Tisch::neu(GROSS);
    t.p.trinkwasser_ausfuehren(&eingaben()).unwrap();
    let vorher = t.p.book.clone();
    t.p.trinkwasser_oeffnen();
    t.klick("Warmwasser");
    assert_eq!(t.p.trinkwasser.reiter, Reiter::Warmwasser);
    assert!(t.sieht("Ganzer Strang"));
    t.fuelle("Neue Nutzungseinheit", "Wohnung 1");
    t.klick("Anlegen");
    assert_eq!(t.p.trinkwasser.warm.einheit.as_deref(), Some("Wohnung 1"));
    t.fuelle("offen", "2000");
    // Ohne Quelle entsteht kein Vorgang.
    t.klick("Vormerken");
    assert!(t.p.trinkwasser.entwurf.is_empty());
    let fehler = t.p.trinkwasser.warm.maske.fehler.clone().unwrap();
    assert!(fehler.contains("Quelle"), "{fehler}");
    // Offene Eingaben halten den Reiter fest.
    t.klick("Rohre");
    assert_eq!(t.p.trinkwasser.reiter, Reiter::Warmwasser);
    t.fuelle("etwa Datenblatt", "Synthetischer Prüffall");
    t.fuelle("Stand", "2026-12-23");
    t.klick("Vormerken");
    assert_eq!(t.p.trinkwasser.warm.maske.fehler, None);
    assert_eq!(t.p.book, vorher, "Die Vorschau ändert den Plan nicht");
    t.klick("Übernehmen");
    let e = &t.p.book.trinkwasser.warm[&1].einheiten["Wohnung 1"];
    assert_eq!(e.angaben["leistung"], angabe(2000.));
    t.p.history(false);
    assert_eq!(t.p.book.trinkwasser, vorher.trinkwasser);
}

#[test]
fn ergebnis_befund_und_rechenweg_sind_in_jeder_breite_erreichbar() {
    for groesse in [GROSS, Vec2::new(1280., 720.), Vec2::new(720., 640.)] {
        let mut t = Tisch::neu(groesse);
        let mut alle = eingaben();
        alle.extend(vorgaenge());
        t.p.trinkwasser_ausfuehren(&alle).unwrap();
        t.p.trinkwasser_oeffnen();
        t.klick("Warmwasser");
        assert!(t.sieht("Bedarf und Erwärmung"), "{groesse:?}");
        assert!(t.sieht("Alle Nutzungseinheiten"), "{groesse:?}");
    }
    let mut t = Tisch::neu(GROSS);
    let mut alle = eingaben();
    alle.extend(vorgaenge());
    t.p.trinkwasser_ausfuehren(&alle).unwrap();
    t.p.trinkwasser_oeffnen();
    t.klick("Warmwasser");
    for text in ["29,75", "102", "6,03", "nötig"] {
        assert!(t.sieht(text), "{text}");
    }
    // Ein Befund wählt seine Entnahmestelle, der Grundriss zeigt den Weg.
    let befund = t.p.trinkwasser.bild.as_ref().unwrap().warm[&1]
        .meldungen
        .iter()
        .find(|m| m.ort == Some(FERN))
        .unwrap()
        .clone();
    t.klick(&format!("{} · {}", befund.stufe.name(), befund.text));
    assert_eq!(t.p.trinkwasser.entnahme, Some(FERN));
}
