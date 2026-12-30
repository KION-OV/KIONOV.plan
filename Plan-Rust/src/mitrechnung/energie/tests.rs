//! LIVE-03 · Prüffälle. Die Sollwerte stammen aus der Handrechnung unter
//! `Test/LIVE-03`, die vor dem ersten Programmwert entstand. Außentemperatur
//! und Quellen sind frei gewählte Prüfangaben.
use super::{
    annahmen::Nutzung,
    entwurf::{wirkung, Aussenteil, Entwurf, Speicher},
    *,
};
use crate::{
    analyse::raumhuelle::Raumhuelle,
    detail::Book,
    heizlast::{Groesse, Kennwert as Eingabe, Luft, Quelle, Raumwerte},
    kern::{Doc, Item, Kind, Pt},
    mitrechnung::{raumluft, Kennwert},
    raumdaten::auftrag::{Angabe, Auftrag, Bezug},
    referenzgebaeude::{bauen, LISTE},
};
use std::sync::Arc;

const PRUEFBLATT: &str = include_str!("../../../Test/LIVE-03/Pruefblatt.csv");
/// Das Prüfblatt nennt vier Nachkommastellen.
const GENAU: f64 = 1e-3;
const LINKS: Pt = Pt { x: 2.6, y: 3. };
const RECHTS: Pt = Pt { x: 7.8, y: 3. };

fn soll(name: &str) -> f64 {
    let zeile = PRUEFBLATT
        .lines()
        .find(|z| z.split(';').next() == Some(name))
        .unwrap_or_else(|| panic!("{name} fehlt im Prüfblatt"));
    zeile.split(';').nth(2).unwrap().replace(',', ".").parse().unwrap()
}
#[track_caller]
fn nah(ist: f64, name: &str) {
    let soll = soll(name);
    assert!((ist - soll).abs() < GENAU, "{name}: {ist} statt {soll}");
}

/// Zwei Räume mit 5,00 × 4,00 m lichter Fläche und 2,50 m Höhe. Die Nordwand
/// (Nr. 1) trägt im linken Raum ein Fenster (Nr. 6).
fn zeichnung(fenster: f64, wand: f64) -> Doc {
    let mut d = Doc::default();
    for (a, b, u, v, thick) in [
        (0., 0., 10.48, 0., wand),
        (10.48, 0., 10.48, 4.36, wand),
        (10.48, 4.36, 0., 4.36, wand),
        (0., 4.36, 0., 0., wand),
        (5.24, 4.36, 5.24, 0., 0.12),
    ] {
        let (a, b) = (Pt::new(a, b), Pt::new(u, v));
        d.items.push(Item { id: d.items.len() as u32 + 1, kind: Kind::Wall, a, b, height: 2.5, thick, ..Default::default() });
    }
    d.items.push(Item {
        id: 6,
        kind: Kind::Window,
        a: Pt::new(1., 0.),
        b: Pt::new(1. + fenster, 0.),
        host: 1,
        sill: 0.9,
        height: 1.2,
        thick: wand,
        ..Default::default()
    });
    d
}
fn eingabe(wert: f64) -> Eingabe {
    Eingabe { wert, quelle: Quelle { titel: "Prüfvorgabe".into(), stand: "Index A".into() }, eingabe: 1 }
}
fn kalt() -> Book {
    let mut b = Book::default();
    b.meta.uid = "live-03-pruefung".into();
    b.heizung.eingabe = 1;
    b.heizung.projekt.insert(Groesse::Aussentemperatur, eingabe(-12.));
    b
}
fn nordpfeil(b: &mut Book, nord: f64) {
    let mut v = serde_json::to_value(&b.analysis).unwrap();
    let w = |n: &str, e: &str, w: f64| serde_json::json!({"name": n, "unit": e, "number": w});
    v["groups"][3] = serde_json::json!({"source": "Synthetischer Lageplan", "version": "1", "values": [
        w("Breite N", "°", 46.5), w("Länge E", "°", 11.3),
        w("Nord ab Planoben rechtsherum", "°", nord), w("Ortzeit inkl. Sommerzeit", "h", 14.),
        w("Minute", "min", 0.), w("Versatz zu UTC", "h", 2.), w("Höhe Vergleichsstab", "m", 3.)]});
    b.analysis = serde_json::from_value(v).unwrap();
}
fn benennen(d: &Doc, b: &mut Book, ort: Pt, name: &str) {
    let raum = Angabe { name: Some(name.into()), ..Angabe::neu(0, Bezug::Punkt(ort)) };
    b.rooms = Auftrag::Benennen { raeume: vec![raum] }.anwenden(d, b).unwrap().0;
}
fn modell(doc: Doc, book: Book) -> Modellstand {
    Modellstand { doc, book, revision: [1, 0] }
}
fn hole(s: &Speicher, m: &Modellstand) -> Arc<Entwurf> {
    s.hole(m, &Abbruch::default()).unwrap().unwrap()
}
fn einmal(m: &Modellstand) -> Arc<Entwurf> {
    hole(&Speicher::neu(), m)
}
fn wert(s: &Stand, name: &str) -> Kennwert {
    s.werte.iter().find(|w| w.name == name).unwrap_or_else(|| panic!("{name} fehlt in {:?}", s.werte)).clone()
}
fn bedarf(e: &Entwurf, m: &Modellstand, ort: Pt) -> f64 {
    let h = Raumhuelle::ueberschlag(&m.doc, &m.book).huelle;
    let abstand = |x: f64| (x - ort.x).abs();
    let z = h.zonen.iter().min_by(|a, b| abstand(a.mitte.x).total_cmp(&abstand(b.mitte.x))).unwrap();
    e.raeume.iter().find(|r| r.key == z.key).unwrap().bedarf
}
fn enthaelt(v: &[String], teil: &str) -> bool {
    v.iter().any(|t| t.contains(teil))
}

#[test]
fn abnahmefall_gleicht_der_handrechnung() {
    let m = modell(zeichnung(1.5, 0.36), kalt());
    let e = einmal(&m);
    assert!(e.offen_waerme.is_empty(), "{:?}", e.offen_waerme);
    let teil = |art: Art| {
        let v: Vec<_> = e.teile.iter().filter(|t| t.art == art).collect();
        assert!(!v.is_empty(), "{art:?} fehlt");
        (v[0].u, v.iter().map(|t| t.verlust()).sum::<f64>() / 32.)
    };
    for (art, u, leitwert) in [
        (Art::Aussenwand, "U Außenwand", "Leitwert Außenwände"),
        (Art::Fenster, "U Fenster 1,50 x 1,20", "Leitwert Fenster"),
        (Art::Dach, "U Dach", "Leitwert Dach"),
        (Art::Boden, "U Boden", "Leitwert Boden"),
    ] {
        nah(teil(art).0, u);
        nah(teil(art).1, leitwert);
    }
    nah(e.huelle, "Hüllverlust bei -12 °C");
    nah(e.lueftung / 32., "Lüftung Gebäude");
    nah(e.summe(), "Wärmeverlust Gebäude bei -12 °C");
    nah(bedarf(&e, &m, LINKS), "Heizlast Raum mit Fenster");
    nah(bedarf(&e, &m, RECHTS), "Heizlast Raum ohne Fenster");

    let s = stand(&e);
    assert_eq!(s.guete, Guete::Ueberschlag);
    assert_eq!(s.werte[0].einheit, "kW");
    // ENE-03: Der Gesamtwert enthält die pauschalen Wärmebrücken.
    let pauschal = wert(&s, "Durch Wärmebrücken").wert;
    nah((s.werte[0].wert - pauschal) * 1000., "Wärmeverlust Gebäude bei -12 °C");
    assert!(enthaelt(&s.annahmen, "Wärmebrücken pauschal: 0,1 W/(m²K)"));
    // Jede ergänzte Angabe ist sichtbar, die eingetragene nicht.
    for t in ["Außenwand:", "Fenster:", "Dach", "Boden", "ohne Beleg", "20 °C", "Luftwechsel 0,5", "0,34"] {
        assert!(enthaelt(&s.annahmen, t), "{t} fehlt in {:#?}", s.annahmen);
    }
    assert!(!enthaelt(&s.annahmen, "Außentemperatur"));
    assert!(enthaelt(&s.offen, "Heizwärmebedarf") && enthaelt(&s.offen, "Überhitzung"));
}

#[test]
fn groesseres_fenster_und_mehr_daemmung_wirken_getrennt() {
    let s = Speicher::neu();
    let erst = hole(&s, &modell(zeichnung(1.5, 0.36), kalt()));
    assert_eq!(erst.wirkung, None);
    let breit = hole(&s, &modell(zeichnung(2.5, 0.36), kalt()));
    let w = breit.wirkung.unwrap();
    nah(w.flaeche, "Fenster 1,00 m breiter");
    // Ein größeres Fenster hat weniger Rahmenanteil. Das ist kein neuer Aufbau.
    assert!(w.aufbau.abs() < 1e-9 && w.temperatur.abs() < 1e-9, "{w:?}");
    // 40 mm dickere Außenwände erhalten 40 mm mehr Dämmung.
    let warm = hole(&s, &modell(zeichnung(2.5, 0.40), kalt()));
    let w = warm.wirkung.unwrap();
    nah(w.aufbau, "Danach 4 cm mehr Wanddämmung");
    nah(w.flaeche, "Kleinere Räume durch dickere Wände");
    let beide = wirkung(&erst.teile, &warm.teile);
    nah(beide.flaeche + beide.aufbau, "Beide Schritte zusammen");
    assert!(beide.flaeche > 0. && beide.aufbau < 0., "{beide:?}");
    let text = stand(&warm).meldungen.last().unwrap().text.clone();
    assert!(text.contains("Geänderte Flächen: −5 W") && text.contains("Geänderte Aufbauten: −81 W"), "{text}");
}

#[test]
fn rat_nennt_schwaechstes_bauteil_und_die_wirkung_der_daemmung() {
    let mut b = kalt();
    nordpfeil(&mut b, 0.);
    let e = einmal(&modell(zeichnung(1.5, 0.36), b));
    let d = |art| e.daemmung.iter().find(|d| d.art == art).unwrap();
    let spart = |art| d(art).vorher - d(art).nachher;
    nah(spart(Art::Aussenwand), "Rat Außenwände im Ausgangsfall");
    nah(spart(Art::Dach), "Rat Dach im Ausgangsfall");
    let s = stand(&e);
    assert!(s.meldungen[0].text.starts_with("Das Dach verliert am meisten Wärme: 194 W"), "{}", s.meldungen[0].text);
    assert!(s.meldungen[1].text.starts_with("Das Nordfenster ist die schwächste Stelle"), "{}", s.meldungen[1].text);
    assert_eq!(s.meldungen[1].ort, Some((0, 6)));
    let rat = s.meldungen[2].rat.as_ref().unwrap();
    assert!(rat.starts_with("4 cm mehr Dämmung an den Außenwänden senken den Wärmeverlust um 82 W auf 1536 W"), "{rat}");
    // Zeigt Nord im Plan nach rechts, liegt dieselbe Wand im Westen.
    let mut b = kalt();
    nordpfeil(&mut b, 90.);
    let s = stand(&einmal(&modell(zeichnung(1.5, 0.36), b)));
    assert!(s.meldungen[1].text.starts_with("Das Westfenster "), "{}", s.meldungen[1].text);
    // Ohne Nordpfeil gibt es keine Himmelsrichtung.
    let s = stand(&einmal(&modell(zeichnung(1.5, 0.36), kalt())));
    assert!(s.meldungen[1].text.starts_with("Das Fenster ist"), "{}", s.meldungen[1].text);
}

#[test]
fn ohne_aussentemperatur_erscheinen_keine_watt() {
    let m = modell(zeichnung(1.5, 0.36), Book::default());
    let speicher = Speicher::neu();
    let e = hole(&speicher, &m);
    nah(e.huelle, "Leitwert Hülle");
    nah(e.summe(), "Wärmeverlust Gebäude je Grad");
    let (energie, luft) = (stand(&e), raumluft::rechne(&speicher, &m, &Abbruch::default()).unwrap().unwrap());
    assert_eq!((energie.werte[0].name.as_str(), energie.werte[0].einheit.as_str()), ("Wärmeverlust je Grad", "W/K"));
    assert_eq!(energie.guete, Guete::Ueberschlag);
    assert!(energie.werte.iter().all(|w| !matches!(w.einheit.as_str(), "W" | "kW")), "{:?}", energie.werte);
    assert!(!energie.werte.iter().any(|w| w.name.contains("Heizlast")), "{:?}", energie.werte);
    assert!(enthaelt(&energie.offen, "Außentemperatur fehlt"), "{:?}", energie.offen);
    // Der innere Bezugswert darf nirgends als Angabe erscheinen.
    assert!(!enthaelt(&energie.annahmen, "Rechenbezug") && !enthaelt(&luft.annahmen, "Rechenbezug"));
    // BIM-47: Je Raum steht der Verlust bei der Energie, der größere zuerst.
    let raeume: Vec<_> = energie.werte.iter().filter(|w| w.name.starts_with("Wärmeverlust im Raum „")).collect();
    assert_eq!(raeume.len(), 2);
    for (w, name) in raeume.iter().zip(["Heizlast Raum mit Fenster", "Heizlast Raum ohne Fenster"]) {
        assert_eq!(w.einheit, "W/K");
        nah(w.wert * 32., name);
    }
    // Ohne erkennbare Nutzung gibt es keine Luftmenge und auch keinen Ersatz.
    assert_eq!((luft.guete, luft.werte.len()), (Guete::Offen, 0));
    assert!(enthaelt(&luft.offen, "Luftmengen fehlen") && !enthaelt(&luft.offen, "Außentemperatur"), "{:?}", luft.offen);
    assert!(energie.meldungen.iter().all(|t| !t.text.contains(" W,") && !t.text.contains(" W.")), "{:?}", energie.meldungen);
}

#[test]
fn projektangaben_ersetzen_annahmen_und_bleiben_unveraendert() {
    let d = zeichnung(1.5, 0.36);
    let mut b = kalt();
    let zonen = Raumhuelle::lesen(&d, &b).zonen;
    for z in &zonen {
        let werte = Raumwerte {
            name: z.name.clone(),
            temperatur: Some(eingabe(22.)),
            unbeheizt: false,
            luft: Some(Luft::Luftwechsel { wert: eingabe(0.4) }),
            ..Default::default()
        };
        b.heizung.raeume.insert(z.key.clone(), werte);
    }
    b.heizung.projekt.insert(Groesse::Luftwaerme, eingabe(0.33));
    b.heizung.projekt.insert(Groesse::Erdreichtemperatur, eingabe(8.));
    let vorher = b.clone();
    let m = modell(d, b);
    let e = einmal(&m);
    // 100 m³ × 0,4/h × 0,33 Wh/(m³K) × 34 K. Belegte Luftwechsel gelten voll.
    assert!((e.lueftung - 448.8).abs() < 1e-6, "{}", e.lueftung);
    let boden = e.teile.iter().find(|t| t.art == Art::Boden).unwrap();
    assert!((boden.faktor - 14.).abs() < 1e-9);
    for t in ["°C,", "Luftwechsel", "Wärmekapazität", "Erdreich"] {
        assert!(!enthaelt(&e.annahmen_waerme, t), "{t}: {:#?}", e.annahmen_waerme);
    }
    assert!(m.book == vorher);

    // Ein eingegebener U-Wert ersetzt den Startaufbau genau dieses Fensters.
    let mut b = vorher;
    let name = "Fenster 6".to_owned();
    b.heizung.bauteile.insert("F-6".into(), crate::heizlast::Bauteilwerte { name, u: Some(eingabe(1.1)), rand: None });
    let e = einmal(&modell(m.doc, b));
    assert_eq!(e.teile.iter().find(|t| t.art == Art::Fenster).unwrap().u, 1.1);
    assert!(!enthaelt(&e.annahmen_waerme, "Fenster:"));
}

#[test]
fn bad_neben_wohnraum_rechnet_den_waermestrom_zwischen_den_raeumen() {
    let d = zeichnung(1.5, 0.36);
    let mut b = kalt();
    benennen(&d, &mut b, LINKS, "Wohnen");
    benennen(&d, &mut b, RECHTS, "Bad");
    let m = modell(d, b);
    let speicher = Speicher::neu();
    let e = hole(&speicher, &m);
    nah(bedarf(&e, &m, RECHTS), "Heizlast als Bad mit 24 °C");
    nah(bedarf(&e, &m, LINKS), "Nachbarraum neben dem Bad");
    assert!(enthaelt(&e.annahmen_waerme, "Bäder und Umkleiden: 24 °C"));
    // 45 m³/h Abluft im Bad kommen als Zuluft in den einzigen Wohnraum.
    let s = raumluft::rechne(&speicher, &m, &Abbruch::default()).unwrap().unwrap();
    assert_eq!((wert(&s, "Zuluft").wert, wert(&s, "Abluft").wert), (45., 45.));
    assert_eq!(s.werte[0].name, "Zuluft");
    assert!(enthaelt(&s.annahmen, "nicht an der Norm geprüft"));
    // BIM-47: Heizlast und Hinweis dazu stehen bei der Energie.
    assert!(s.werte.iter().all(|w| w.einheit == "m³/h") && s.meldungen.is_empty(), "{s:?}");
    let s = stand(&e);
    let raeume: Vec<_> = s.werte.iter().filter(|w| w.name.starts_with("Heizlast im Raum „")).collect();
    assert!(raeume[0].name.contains("Bad") && raeume[1].name.contains("Wohnen"), "{raeume:?}");
    assert!(raeume.iter().all(|w| w.einheit == "W"));
    nah(raeume[0].wert, "Heizlast als Bad mit 24 °C");
    nah(raeume[1].wert, "Nachbarraum neben dem Bad");
    let hinweis = s.meldungen.iter().find(|m| m.text.contains("am meisten Heizleistung")).unwrap();
    assert!(hinweis.text.contains("Bad"), "{}", hinweis.text);
}

/// BIM-47: Raumnamen eintragen, speichern, öffnen und zurücknehmen.
#[test]
fn raumluft_nennt_nur_luft_auch_nach_speichern_und_ruecknahme() {
    let mut p = Box::new(crate::app::Plan::new(&eframe::egui::Context::default()));
    p.load_project(zeichnung(1.5, 0.36), Book::default(), "Raumluft");
    let luft = |d: &Doc, b: &Book| {
        raumluft::rechne(&Speicher::neu(), &modell(d.clone(), b.clone()), &Abbruch::default()).unwrap().unwrap()
    };
    assert_eq!(luft(&p.doc, &p.book).guete, Guete::Offen);
    let (d, mut b) = (p.doc.clone(), p.book.clone());
    benennen(&d, &mut b, LINKS, "Wohnen");
    benennen(&d, &mut b, RECHTS, "Bad");
    p.try_commit_all(d, b, false).unwrap();
    let s = luft(&p.doc, &p.book);
    // Die Außentemperatur fehlt weiterhin. Für die Luftmengen spielt sie keine Rolle.
    assert_eq!(s.guete, Guete::Ueberschlag);
    assert_eq!((wert(&s, "Zuluft").wert, wert(&s, "Abluft").wert, s.werte.len()), (45., 45., 2));
    assert!(s.offen.is_empty(), "{:?}", s.offen);
    let (d, b) = crate::detail::decode(crate::detail::encode(&p.doc, &p.book).as_bytes()).unwrap();
    assert_eq!(luft(&d, &b), s);
    p.history(false);
    let s = luft(&p.doc, &p.book);
    assert_eq!((s.guete, s.werte.len()), (Guete::Offen, 0));
}

#[test]
fn nur_der_ueberschlag_sieht_ueber_offene_wandenden_hinweg() {
    let mut d = zeichnung(1.5, 0.36);
    d.items.push(Item {
        id: 7,
        kind: Kind::Wall,
        a: Pt::new(2., 1.5),
        b: Pt::new(3., 1.5),
        height: 2.5,
        thick: 0.12,
        ..Default::default()
    });
    let m = modell(d, kalt());
    let streng = Raumhuelle::lesen(&m.doc, &m.book);
    assert!(!streng.zonen.is_empty() && streng.zonen.iter().all(|z| !z.unklar.is_empty()));
    let e = einmal(&m);
    assert_eq!(e.raeume.len(), 2, "{:?}", e.offen_waerme);
    let hinweis = e.annahmen_waerme.iter().find(|t| t.starts_with("Nur für den Überschlag")).unwrap();
    assert!(hinweis.contains("Wand 7") && hinweis.contains("Freies Wandende"), "{hinweis}");
    // Die Wand steht frei im linken Raum. Nur seine Fläche reicht bis zu den
    // Achsen, und der Hinweis sagt das.
    assert!(hinweis.contains("Fläche bis zu den Wandachsen"), "{hinweis}");
    nah(bedarf(&e, &m, LINKS), "Heizlast Raum mit Fenster und freier Wand");
    nah(bedarf(&e, &m, RECHTS), "Heizlast Raum ohne Fenster");
    // Ohne offene Stelle fehlt der Hinweis.
    let e = einmal(&modell(zeichnung(1.5, 0.36), kalt()));
    assert!(!enthaelt(&e.annahmen_waerme, "Nur für den Überschlag"));
}

#[test]
fn geteilte_wand_am_nachbarhaus_bleibt_ohne_scheinwirkung() {
    let teil = |gegen: &str, flaeche: f64, faktor: f64| Aussenteil {
        raum: "r".into(),
        ix: 0,
        key: "W-1".into(),
        art: Art::Aussenwand,
        gegen: gegen.into(),
        flaeche,
        u: 0.2,
        aufbau: "a".into(),
        faktor,
    };
    // 10 m² an Außenluft mit 32 K, 30 m² vor dem gleich warmen Nachbarhaus.
    let alt = vec![teil("Aussen", 10., 32.), teil("Nachbarhaus", 30., 0.)];
    assert_eq!(wirkung(&alt, &alt), Wirkung::default());
    // 5 m² mehr an Außenluft: 5 × 0,2 × 32 = 32 W.
    let neu = vec![teil("Aussen", 15., 32.), teil("Nachbarhaus", 25., 0.)];
    assert!((wirkung(&alt, &neu).flaeche - 32.).abs() < 1e-9);
    // Der Teil ohne Verlust zählt nicht zur Fläche des Mittelwerts.
    let mut e = Entwurf::default();
    e.teile = alt;
    let b = bauteile(&e);
    assert_eq!((b.len(), b[0].flaeche), (1, 10.));
}

#[test]
fn unveraenderte_raeume_und_ruecknahme_nutzen_vorhandene_ergebnisse() {
    let s = Speicher::neu();
    let schmal = modell(zeichnung(1.5, 0.36), kalt());
    let erst = hole(&s, &schmal);
    // Hülle, Luft und Summe je Raum.
    assert_eq!(erst.gerechnet, 6);
    assert!(Arc::ptr_eq(&erst, &hole(&s, &schmal)));
    // Nur der Raum mit Fenster ändert sich, seine Lüftung nicht.
    let breit = hole(&s, &modell(zeichnung(2.5, 0.36), kalt()));
    assert_eq!(breit.gerechnet, 2);
    // Rücknahme: gleiche Werte, umgekehrte Wirkung.
    let zurueck = hole(&s, &schmal);
    assert_eq!((zurueck.summe(), &zurueck.teile), (erst.summe(), &erst.teile));
    assert!((zurueck.wirkung.unwrap().flaeche + breit.wirkung.unwrap().flaeche).abs() < 1e-9);
    // Gespeichert und wieder geladen entsteht dasselbe Ergebnis.
    let laden = |v: String| serde_json::from_str(&v).unwrap();
    let book: Book = laden(serde_json::to_string(&schmal.book).unwrap());
    let doc: Doc = serde_json::from_str(&serde_json::to_string(&schmal.doc).unwrap()).unwrap();
    assert_eq!(stand(&einmal(&modell(doc, book))), stand(&erst));
    // Ein anderes Projekt bekommt keinen Vergleich mit dem vorigen.
    let mut fremd = kalt();
    fremd.meta.uid = "anderes-projekt".into();
    assert_eq!(hole(&s, &modell(zeichnung(2.5, 0.36), fremd)).wirkung, None);
}

#[test]
fn abbruch_und_leeres_blatt() {
    let halt = Abbruch::default();
    halt.setzen();
    let s = Speicher::neu();
    let m = modell(zeichnung(1.5, 0.36), kalt());
    assert!(s.hole(&m, &halt).unwrap().is_none());
    assert_eq!(rechne(&s, &m, &halt).unwrap(), None);
    // Danach rechnet derselbe Speicher ungestört weiter.
    assert_eq!(hole(&s, &m).raeume.len(), 2);
    let leer = stand(&einmal(&modell(Doc::default(), Book::default())));
    assert_eq!((leer.guete, leer.werte.len()), (Guete::Offen, 0));
    assert!(enthaelt(&leer.offen, "Noch kein geschlossener Raum"));
}

#[test]
fn raumart_folgt_name_und_nutzung() {
    use Nutzung::*;
    for (name, nutzung, art) in [
        ("R 01 · Wohnen", "Aufenthaltsraum", Wohnen),
        ("R 02 · Wohnen/Küche", "", Kueche),
        ("Waschküche", "Nebenraum", Hauswirtschaft),
        ("Gäste-WC", "Sanitär", Wc),
        ("Kinderbad", "Sanitär", Bad),
        ("Badminton", "", Unbekannt),
        ("Treppenhaus", "Verkehrsfläche", Treppenhaus),
        ("Flur", "Verkehrsfläche", Neben),
        ("Keller 1", "Lager", Unbeheizt),
        ("Garage", "", Unbeheizt),
        ("Büro 3", "Verwaltung", Buero),
        ("R 07", "Schlafen", Wohnen),
        ("R 07", "", Unbekannt),
    ] {
        assert_eq!(Nutzung::aus(name, nutzung), art, "{name} · {nutzung}");
    }
    assert_eq!(Unbeheizt.temperatur(), None);
    assert_eq!(Bad.temperatur().map(|t| t.0), Some(24.));
}

#[test]
fn jedes_referenzgebaeude_liefert_einen_ueberschlag() {
    for g in LISTE {
        let p = bauen(g).unwrap();
        let e = einmal(&modell(p.doc, p.book));
        assert!(!e.raeume.is_empty() && e.huelle > 0., "{} · {:#?}", g.name, e.offen_waerme);
        assert!(e.teile.iter().all(|t| t.verlust().is_finite() && t.u > 0.), "{}", g.name);
        assert!(!e.annahmen_waerme.is_empty(), "{}", g.name);
    }
}

// ---- ENE-03 · Wärmebrücken ----

/// Sollwerte aus `Test/ENE-03`, vor dem ersten Programmwert gerechnet.
#[track_caller]
fn nah_ene03(ist: f64, kennung: &str) {
    let blatt = include_str!("../../../Test/ENE-03/Pruefblatt.csv");
    let zeile = blatt.lines().find(|z| z.split(';').next() == Some(kennung)).unwrap();
    let soll: f64 = zeile.split(';').nth(3).unwrap().replace(',', ".").parse().unwrap();
    assert!((ist - soll).abs() < GENAU, "{kennung}: {ist} statt {soll}");
}

#[test]
fn waermebruecken_zaehlen_pauschal_und_nach_kennwerten() {
    use crate::gebaeudehuelle::{anschluesse::Anschlussart as A, stand::auswerten as huelle, Auftrag as Brueckenauftrag, Bezug as Masse};
    let mut m = modell(zeichnung(1.5, 0.36), kalt());
    let e = einmal(&m);
    let s = stand(&e);
    nah_ene03(e.bruecken.verlust, "L2");
    nah_ene03(e.bruecken.flaeche * 0.1, "L1");
    nah_ene03(s.werte[0].wert * 1000., "L3");
    // Dieselbe Hüllfläche wie im Fenster „Hüllflächen und Wärmebrücken“.
    let fenster = huelle(&m.doc, &m.book).unwrap();
    assert!((fenster.huelle - e.bruecken.flaeche).abs() < 1e-9);
    let meldung = |s: &Stand| s.meldungen.iter().find(|m| m.text.contains("Wärmebrücken")).unwrap().clone();
    let t = meldung(&s);
    assert!(t.text.contains("pauschal angesetzt: 493 W") && t.ort.is_some() && t.rat.is_some(), "{t:?}");
    let spart = e.daemmung[0].vorher - e.daemmung[0].nachher;
    nah_ene03(e.gesamt() - spart, "L4");

    // Je Grad ohne Außentemperatur.
    nah_ene03(einmal(&modell(zeichnung(1.5, 0.36), Book::default())).bruecken.verlust, "L1");

    for t in &fenster.typen {
        let wert = match t.art {
            A::Sockel | A::Dachrand => 0.10,
            A::Aussenecke => -0.05,
            A::Innenwand => 0.,
            A::Fenstersturz | A::Fensterbank => 0.05,
            A::Fensterlaibung => 0.04,
            a => panic!("{a:?} gehört nicht zum Abnahmefall"),
        };
        let quelle = Quelle { titel: "Prüfvorgabe".into(), stand: "Index A".into() };
        let a = Brueckenauftrag::Kennwert { typ: t.kennung.clone(), wert, bezug: Masse::Plan, quelle };
        m.book = a.anwenden(&m.doc, &m.book).unwrap().0;
    }
    let e = einmal(&m);
    let s = stand(&e);
    assert!(e.bruecken.einzeln && !enthaelt(&s.annahmen, "Wärmebrücken pauschal"));
    nah_ene03(e.bruecken.verlust / 32., "L5");
    nah_ene03(s.werte[0].wert * 1000., "L6");
    let t = meldung(&s);
    assert!(t.text.contains("nach ihren Kennwerten") && t.ort.is_some() && t.rat.is_none(), "{t:?}");
}
