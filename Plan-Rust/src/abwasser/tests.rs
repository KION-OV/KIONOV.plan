//! SAN-04 · Abnahme Schmutzwasser. Alle Kennwerte sind frei gewählt und
//! synthetisch. Bericht: Plan-Rust/Test/SAN-04/Schmutzwasser.md
//!
//! Prüfnetz siehe `netze::trinkwasser::abwassernetz`: Kanal 1, Zusammenfluss 2,
//! Falleitung 3 bis 4, WC 5, Waschtisch 6, Dusche 7, Lüftung 8.
use super::auswertung::VERFAHREN;
use super::fenster::{Reiter, Tat};
use super::verfahren::Kreisrohr;
use super::*;
use crate::kern::Pt;
use crate::netze::trinkwasser::{abwasser, abwassernetz};
use crate::rechnung::Rechenstand;
use crate::trinkwasser::block::Stufe;
use crate::trinkwasser::tests::bedienung::{Tisch, GROSS, NULL};
use crate::trinkwasser::{Angabe, Netz, Quelle};
use eframe::egui::{Shape, Vec2};

mod agent; // KI-10
mod hoehen; // SAN-05

const WC: u32 = 5;
const WASCHTISCH: u32 = 6;
const DUSCHE: u32 = 7;

fn angabe(wert: f64) -> Angabe {
    Angabe {
        wert,
        quelle: Quelle {
            titel: "Synthetischer Prüffall".into(),
            stand: "2026-12-24".into(),
            fundstelle: String::new(),
        },
    }
}
fn block(angaben: &[(&str, f64)]) -> Block {
    let mut b = Block::default();
    for (k, v) in angaben {
        b.angaben.insert(k.to_string(), angabe(*v));
    }
    b
}
fn vorgaben() -> Block {
    let mut b = block(&[
        ("k", 0.5),
        ("rauheit", 1.),
        ("zaeh", 1.31),
        ("fuellung", 0.5),
        ("tempo", 0.5),
        ("innen", 100.),
        ("falleitung", 4.),
        ("winkel", 45.),
        ("unbelueftet", 4.),
    ]);
    b.wahl.insert("lueftung".into(), "haupt".into());
    b
}
fn strang() -> Strang {
    let erde = |mut b: Block| {
        b.wahl.insert("lage".into(), "erde".into());
        b
    };
    Strang {
        vorgaben: vorgaben(),
        hoehen: block(&[
            ("mindestgefaelle", 1.5),
            ("aussen", 110.),
            ("kanal", -1.2),
            ("rueckstau", 0.),
            ("gelaende", 0.),
            ("ueberdeckung", 0.8),
        ]),
        strecken: BTreeMap::from([
            (9, erde(Block::default())),
            (10, erde(Block::default())),
            (12, block(&[("innen", 90.)])),
            (13, block(&[("innen", 50.), ("aussen", 58.)])),
            (14, erde(block(&[("innen", 50.), ("aussen", 58.)]))),
        ]),
        gegenstaende: BTreeMap::from([
            (WC, block(&[("du", 2.)])),
            (WASCHTISCH, block(&[("du", 0.5)])),
            (DUSCHE, block(&[("du", 0.6)])),
        ]),
    }
}
/// Netz des Prüffalls ohne Gebäude, also mit Höhen ab null.
fn netz() -> Netz {
    let mut b = Book::default();
    b.network = abwassernetz(&b);
    abwasser(&Doc::default(), &b).remove(&1).unwrap()
}
fn rechne(n: Netz, s: &Strang) -> Auswertung {
    s.pruefe("Abwasser 01").unwrap();
    Auswertung::rechne(n, s, vec![], (1, "A"))
}
fn wert(a: &Auswertung, bezug: &str) -> f64 {
    a.wert(bezug)
        .unwrap_or_else(|| panic!("{bezug} fehlt: {:?}", a.meldungen))
}
fn gleich(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-6 * b.abs().max(1.), "{a} statt {b}");
}
fn meldet(a: &Auswertung, stufe: Stufe, text: &str) -> bool {
    a.meldungen
        .iter()
        .any(|m| m.stufe == stufe && m.text.contains(text))
}

/// Falleitung: ΣDU = 2,5 und 0,5 · √2,5 = 0,79 l/s. Der größte Anschlusswert
/// 2,0 l/s ist maßgebend. Mit K = 1,5 sind es 1,5 · √2,5 = 2,3717 l/s und in
/// der Sammelleitung 1,5 · √3,1 = 2,6410 l/s.
#[test]
fn abfluss_folgt_anschlusswerten_und_groesstem_gegenstand() {
    let a = rechne(netz(), &strang());
    for (s, summe, q) in [
        (12, 2., 2.),
        (13, 0.5, 0.5),
        (14, 0.6, 0.6),
        (11, 2.5, 2.),
        (10, 2.5, 2.),
        (9, 3.1, 2.),
    ] {
        gleich(wert(&a, &format!("abfluss_{s}.summe")), summe);
        gleich(wert(&a, &format!("abfluss_{s}.abfluss")), q);
    }
    assert!(!a.meldungen.iter().any(|m| m.stufe == Stufe::Offen));

    let mut s = strang();
    s.vorgaben.angaben.insert("k".into(), angabe(1.5));
    let a = rechne(netz(), &s);
    gleich(wert(&a, "abfluss_11.abfluss"), 2.371_708_245_126_284_5);
    gleich(wert(&a, "abfluss_9.abfluss"), 2.641_022_529_248_851_4);

    // Ein Dauerabfluss kommt voll dazu, auch hinter dem Zusammenfluss.
    let b = s.gegenstaende.get_mut(&DUSCHE).unwrap();
    b.angaben.insert("dauer".into(), angabe(0.4));
    let a = rechne(netz(), &s);
    gleich(wert(&a, "abfluss_14.dauer"), 0.4);
    gleich(wert(&a, "abfluss_9.abfluss"), 3.041_022_529_248_851_4);
    gleich(wert(&a, "abfluss_11.abfluss"), 2.371_708_245_126_284_5);
}

/// Referenz außerhalb des Programms, in Python mit eigener Nullstellensuche.
#[test]
fn fuellungsgrad_und_geschwindigkeit_stimmen_mit_der_referenz() {
    let a = rechne(netz(), &strang());
    for (s, gefaelle, grad, v) in [
        (9, 2., 0.343_449_356_152_973_9, 0.837_712_918_900_559),
        (12, 2., 0.399_338_802_633_571_7, 0.843_508_624_706_822_5),
        (13, 3., 0.397_833_037_528_664_5, 0.686_700_957_816_156_5),
        (
            14,
            2.828_427_124_746_192_5,
            0.446_716_942_966_387_64,
            0.706_886_449_352_093_9,
        ),
    ] {
        gleich(wert(&a, &format!("gefaelle_{s}.gefaelle")), gefaelle);
        gleich(wert(&a, &format!("fuellung_{s}.fuellungsgrad")), grad);
        gleich(wert(&a, &format!("fuellung_{s}.geschwindigkeit")), v);
    }
    assert!(!a.meldungen.iter().any(|m| m.text.contains("Füllungsgrad")));
}

/// Halb gefüllt fließt genau die Hälfte der Vollfüllung. Bei etwa 94 % Höhe
/// liegt der größte Abfluss über der Vollfüllung.
#[test]
fn teilfuellung_haelt_die_bekannten_verhaeltnisse_ein() {
    let r = Kreisrohr {
        innen: 0.1,
        gefaelle: 0.02,
        rauheit: 0.001,
        zaehigkeit: 1.31e-6,
    };
    let voll = r.bei(1.);
    let halb = r.bei(0.5);
    gleich(halb.0 * 2., voll.0);
    gleich(halb.1, voll.1);
    let groesster = (1..=1000)
        .map(|i| (f64::from(i) / 1000., r.bei(f64::from(i) / 1000.).0))
        .fold((0., 0.), |a, b| if b.1 > a.1 { b } else { a });
    assert!((0.92..0.96).contains(&groesster.0), "{groesster:?}");
    assert!(groesster.1 > voll.0);
    // Die Umkehrung liefert denselben Abfluss zurück.
    for h in [0.05, 0.3, 0.5, 0.7, 0.9] {
        assert!((r.fuellung(r.bei(h).0).unwrap() - h).abs() < 1e-9);
    }
    assert_eq!(r.fuellung(0.), Some(0.));
    assert_eq!(r.fuellung(groesster.1 * 1.01), None);
}

#[test]
fn ueberlastete_leitung_und_falleitung_werden_gemeldet() {
    let mut s = strang();
    s.vorgaben.angaben.insert("fuellung".into(), angabe(0.3));
    s.vorgaben.angaben.insert("falleitung".into(), angabe(1.8));
    s.vorgaben.angaben.insert("tempo".into(), angabe(0.7));
    let a = rechne(netz(), &s);
    assert!(meldet(
        &a,
        Stufe::Warnung,
        "Strecke 9 · Füllungsgrad 0,34 über den zulässigen 0,30"
    ));
    assert!(meldet(
        &a,
        Stufe::Warnung,
        "Falleitung mit 2,00 l/s über den zulässigen 1,80"
    ));
    assert!(meldet(
        &a,
        Stufe::Warnung,
        "Strecke 13 · Geschwindigkeit 0,69 m/s"
    ));
    gleich(wert(&a, "falleitung_11.reserve"), -0.2);
    // 2 l/s passen nicht in 50 mm bei 2 %.
    let mut s = strang();
    s.vorgaben.angaben.insert("innen".into(), angabe(50.));
    let a = rechne(netz(), &s);
    gleich(wert(&a, "fuellung_9.fuellungsgrad"), 1.);
    assert!(meldet(
        &a,
        Stufe::Warnung,
        "laufen bei diesem Gefälle nicht"
    ));
    assert!(meldet(&a, Stufe::Warnung, "kleiner, von 90,0 auf 50,0 mm"));
}

/// Die Dusche kommt unter 45° mit der Fließrichtung an. Auf der anderen Seite
/// des Zusammenflusses fließt sie gegen den Strom.
#[test]
fn anschlussrichtung_am_sammelstrang() {
    let a = rechne(netz(), &strang());
    gleich(wert(&a, "winkel_14.winkel"), 45.);
    gleich(wert(&a, "winkel_10.winkel"), 0.);
    assert!(!meldet(&a, Stufe::Warnung, "winkel"));
    assert!(!meldet(&a, Stufe::Warnung, "Zufluss"));

    let mut n = netz();
    n.punkte.get_mut(&DUSCHE).unwrap().ort = Pt::new(4., 2.);
    let a = rechne(n, &strang());
    gleich(wert(&a, "winkel_14.winkel"), 90.);
    assert!(meldet(&a, Stufe::Warnung, "Anschlusswinkel 90°"));

    let mut n = netz();
    n.punkte.get_mut(&DUSCHE).unwrap().ort = Pt::new(2., 2.);
    let a = rechne(n, &strang());
    gleich(wert(&a, "winkel_14.winkel"), 135.);
    assert!(meldet(
        &a,
        Stufe::Warnung,
        "Strecke 14 · Zufluss mit 135° gegen die Fließrichtung"
    ));
}

#[test]
fn falleitung_braucht_lueftung_auch_im_modell() {
    let mut s = strang();
    s.vorgaben.wahl.clear();
    let a = rechne(netz(), &s);
    assert!(meldet(&a, Stufe::Offen, "Strecke 11 · Lüftung"));
    // Hauptlüftung gewählt, aber ohne offenes Ende über dem Kopf.
    let mut n = netz();
    n.strecken.remove(&15);
    n.punkte.remove(&8);
    let a = rechne(n.clone(), &strang());
    assert!(meldet(&a, Stufe::Warnung, "fehlt ein offenes Ende"));
    let mut s = strang();
    s.strecken
        .entry(11)
        .or_default()
        .wahl
        .insert("lueftung".into(), "ventil".into());
    let a = rechne(n, &s);
    assert!(!a.meldungen.iter().any(|m| m.text.contains("offenes Ende")));
}

/// Dusche: 2,83 m bis zum Zusammenfluss und 4 m bis zum Kanal, ohne Falleitung
/// dazwischen. WC und Waschtisch enden an der Falleitung.
#[test]
fn unbelueftete_anschlussleitung_endet_an_der_falleitung() {
    let a = rechne(netz(), &strang());
    assert!((wert(&a, "unbelueftet_5.laenge") - 2.0004).abs() < 1e-4);
    assert!((wert(&a, "unbelueftet_7.laenge") - 6.8303).abs() < 1e-3);
    assert!(meldet(&a, Stufe::Warnung, "über Strecke 14, 9 · 6,83 m"));
    // Mit belüfteter Sammelleitung zählt nur der eigene Anschluss.
    let mut s = strang();
    s.strecken
        .entry(9)
        .or_default()
        .wahl
        .insert("lueftung".into(), "leitung".into());
    let a = rechne(netz(), &s);
    assert!((wert(&a, "unbelueftet_7.laenge") - 2.8296).abs() < 1e-3);
    assert!(!meldet(&a, Stufe::Warnung, "ohne Belüftung"));
}

#[test]
fn gegengefaelle_und_fehlende_angaben_bleiben_sichtbar() {
    let mut n = netz();
    n.punkte.get_mut(&WASCHTISCH).unwrap().hoehe = 2.7;
    let a = rechne(n, &strang());
    assert!(meldet(
        &a,
        Stufe::Warnung,
        "Strecke 13 · Gegengefälle 3,33 %"
    ));
    assert_eq!(a.wert("fuellung_13.fuellungsgrad"), None);
    assert!(a.wert("abfluss_9.abfluss").is_some());

    let mut s = strang();
    s.gegenstaende.remove(&WASCHTISCH);
    let a = rechne(netz(), &s);
    assert!(meldet(
        &a,
        Stufe::Offen,
        "Gegenstand 6 · Anschlusswert DU fehlt"
    ));
    // Alles dahinter bleibt offen, die Dusche ist nicht betroffen.
    assert_eq!(a.wert("abfluss_9.abfluss"), None);
    gleich(wert(&a, "abfluss_14.abfluss"), 0.6);

    for (key, text) in [
        ("k", "Abflusskennzahl K fehlt"),
        ("rauheit", "Betriebliche Rauheit fehlt"),
        ("zaeh", "Kinematische Viskosität fehlt"),
        ("innen", "Strecke 9 · Innendurchmesser fehlt"),
        ("falleitung", "Zulässiger Abfluss der Falleitung fehlt"),
    ] {
        let mut s = strang();
        s.vorgaben.angaben.remove(key);
        let a = rechne(netz(), &s);
        assert!(meldet(&a, Stufe::Offen, text), "{:?}", a.meldungen);
    }
}

#[test]
fn ring_und_fehlender_anschluss_sperren_die_rechnung() {
    let mut n = netz();
    let mut s = n.strecken[&14];
    s.von = WC;
    s.nach = DUSCHE;
    n.strecken.insert(20, s);
    let a = rechne(n, &strang());
    assert!(a.stand.is_none());
    assert!(meldet(&a, Stufe::Offen, "Ring über Strecken"));
    let mut n = netz();
    n.strecken.remove(&9);
    let a = rechne(n, &strang());
    assert!(a.stand.is_none());
    assert!(meldet(&a, Stufe::Offen, "zum Kanalanschluss"));
}

#[test]
fn aenderung_im_netz_macht_nur_abhaengiges_veraltet() {
    let s = strang();
    let a = rechne(netz(), &s);
    let mut stand = Rechenstand::default();
    stand.uebernehme(a.modell(&s, (1, "A"))).unwrap();
    stand.rechne(VERFAHREN).unwrap();
    let mut n = netz();
    n.punkte.get_mut(&DUSCHE).unwrap().hoehe = -0.7;
    let neu = rechne(n, &s);
    let betroffen = stand.uebernehme(neu.modell(&s, (1, "A"))).unwrap();
    assert!(betroffen.contains("gefaelle_14") && betroffen.contains("fuellung_14"));
    assert!(!betroffen.contains("abfluss_9") && !betroffen.contains("fuellung_9"));
    assert_eq!(stand.wert("fuellung_14.fuellungsgrad"), None);
    // Ein anderer Anschlusswert zieht bis zum Kanal durch.
    let mut s = s;
    let b = s.gegenstaende.get_mut(&DUSCHE).unwrap();
    b.angaben.insert("du".into(), angabe(0.8));
    stand.rechne(VERFAHREN).unwrap();
    let betroffen = stand.uebernehme(neu.modell(&s, (1, "A"))).unwrap();
    assert!(betroffen.contains("fuellung_9") && !betroffen.contains("abfluss_11"));
}

#[test]
fn unzulaessige_angaben_werden_abgelehnt() {
    let mut s = strang();
    s.vorgaben.angaben.insert("fuellung".into(), angabe(1.2));
    assert!(s.pruefe("Abwasser 01").is_err());
    let mut s = strang();
    s.vorgaben
        .wahl
        .insert("lueftung".into(), BELUEFTET.0.into());
    assert!(s.pruefe("Abwasser 01").is_err());
    let mut s = strang();
    let ohne = Angabe {
        wert: 1.,
        quelle: Quelle::default(),
    };
    s.vorgaben.angaben.insert("k".into(), ohne);
    assert!(s.pruefe("Abwasser 01").is_err());
}

fn vorgaenge() -> Vec<Vorgang> {
    let s = strang();
    let mut v = vec![
        Vorgang::Vorgaben {
            strang: 1,
            angabe: s.vorgaben,
        },
        Vorgang::Hoehen {
            strang: 1,
            angabe: s.hoehen,
        },
    ];
    v.extend(
        s.strecken
            .into_iter()
            .map(|(strecke, angabe)| Vorgang::Strecke {
                strang: 1,
                strecke,
                angabe,
            }),
    );
    v.extend(
        s.gegenstaende
            .into_iter()
            .map(|(gegenstand, angabe)| Vorgang::Gegenstand {
                strang: 1,
                gegenstand,
                angabe,
            }),
    );
    v
}
/// Beispielhaus mit dem Prüfnetz im Gewerk Abwasser.
fn tisch(groesse: Vec2) -> Tisch {
    let mut t = Tisch::neu(groesse);
    let mut b = t.p.book.clone();
    b.network = abwassernetz(&b);
    let d = t.p.doc.clone();
    t.p.try_commit_all(d, b, false).unwrap();
    t
}

#[test]
fn speichern_laden_ruecknahme_und_aufraeumen() {
    let mut t = tisch(GROSS);
    let p = &mut t.p;
    // Ein Projekt ohne Angaben wird ohne das neue Feld gespeichert.
    let alt = crate::detail::encode(&p.doc, &p.book);
    assert!(!alt.contains("\"abwasser\""));
    let (_, b) = crate::detail::decode(alt.as_bytes()).unwrap();
    assert!(b.abwasser.is_empty());

    for v in vorgaenge() {
        let json = serde_json::to_string(&v).unwrap();
        assert_eq!(serde_json::from_str::<Vorgang>(&json).unwrap(), v);
    }
    p.abwasser_ausfuehren(&vorgaenge()).unwrap();
    let text = crate::detail::encode(&p.doc, &p.book);
    let (d, b) = crate::detail::decode(text.as_bytes()).unwrap();
    assert_eq!(b.abwasser, p.book.abwasser);
    let bericht = String::from_utf8(dateien(&d, &b).remove(0).1).unwrap();
    assert!(bericht.contains("abfluss_9") && bericht.contains("Synthetischer Prüffall"));
    p.history(false);
    assert!(p.book.abwasser.is_empty());

    p.abwasser_ausfuehren(&vorgaenge()).unwrap();
    let mut b = p.book.clone();
    b.network.probe_entfernen(DUSCHE);
    let d = p.doc.clone();
    p.try_commit_all(d, b, false).unwrap();
    p.abwasser_ausfuehren(&[Vorgang::Aufraeumen { strang: 1 }])
        .unwrap();
    let s = &p.book.abwasser.straenge[&1];
    assert!(!s.gegenstaende.contains_key(&DUSCHE) && !s.strecken.contains_key(&14));
    assert!(p
        .abwasser_ausfuehren(&[Vorgang::Aufraeumen { strang: 1 }])
        .is_err());
    let fremd = Vorgang::Strecke {
        strang: 1,
        strecke: 99,
        angabe: Block::default(),
    };
    assert!(p.abwasser_ausfuehren(&[fremd]).is_err());
}

/// Anschlusswert mit Klicks eintragen, in der Vorschau prüfen, übernehmen.
#[test]
fn anschlusswert_eingeben_und_uebernehmen() {
    let mut t = tisch(GROSS);
    t.p.abwasser_oeffnen();
    t.klick("Gegenstände");
    assert_eq!(t.p.abwasser.reiter, Reiter::Gegenstaende);
    t.klick("5 · WC");
    t.fuelle("offen", "2");
    // Ohne Quelle entsteht kein Vorgang.
    t.klick("Vormerken");
    assert!(t.p.abwasser.entwurf.is_empty());
    assert!(t.p.abwasser.maske.fehler.is_some());
    t.fuelle("etwa Datenblatt", "Synthetischer Prüffall");
    t.fuelle("Stand", "2026-12-24");
    t.klick("Vormerken");
    assert_eq!(t.p.abwasser.maske.fehler, None);
    assert!(t.p.book.abwasser.is_empty());
    assert!(t.sieht("Vorschau · noch nicht übernommen"));
    t.klick("Übernehmen");
    let g = &t.p.book.abwasser.straenge[&1].gegenstaende;
    assert_eq!(g[&WC].angaben["du"], angabe(2.));
    assert!(!t.p.abwasser.pending());
}

#[test]
fn wechsel_wartet_auf_offene_eingaben() {
    let mut t = tisch(GROSS);
    t.p.abwasser_oeffnen();
    t.klick("Vorgaben");
    t.fuelle("offen", "0,5");
    t.klick("Strecken");
    assert_eq!(t.p.abwasser.reiter, Reiter::Vorgaben);
    assert!(t.p.abwasser.pending());
    t.klick("Zurücksetzen");
    t.klick("Strecken");
    assert_eq!(t.p.abwasser.reiter, Reiter::Strecken);
}

#[test]
fn gewaehlte_strecke_erscheint_im_grundriss() {
    for groesse in [GROSS, Vec2::new(1280., 720.), Vec2::new(720., 720.)] {
        let mut t = tisch(groesse);
        t.p.abwasser_ausfuehren(&vorgaenge()).unwrap();
        t.p.abwasser_oeffnen();
        t.klick("9 · 2 > 1");
        assert_eq!(t.p.abwasser.strecke, Some(9));
        let formen = t.male(|p, maler| p.abwasser_zeichnen(maler, NULL, 20.));
        let schild = formen
            .iter()
            .any(|s| matches!(s, Shape::Text(t) if t.galley.text() == "Strecke 9 · 2,00 l/s"));
        assert!(schild);
        t.p.abwasser_tat(Tat::Gegenstand(WC));
        t.p.abwasser.offen = false;
        let formen = t.male(|p, maler| p.abwasser_zeichnen(maler, NULL, 20.));
        assert!(formen.is_empty());
    }
}

#[test]
fn projekt_ohne_abwassernetz_erklaert_den_naechsten_schritt() {
    let mut t = Tisch::neu(GROSS);
    t.p.run_entry_action(crate::einstieg::Action::Schmutzwasser);
    assert!(t.p.abwasser.offen);
    assert!(t.sieht("Noch kein Abwassernetz"));
    t.klick("Leitungsnetze öffnen");
    assert!(t.p.network.open);
}
