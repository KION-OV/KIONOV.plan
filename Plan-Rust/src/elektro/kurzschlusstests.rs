//! Rechenproben ELT-07. Handrechnung und Grenzen stehen in
//! `Test/ELT-07/Kurzschluss.md`. Alle Kennwerte sind frei gewählt und keine
//! Werte aus einer Norm oder einem Datenblatt.
use super::bemessungstests::*;
use super::kennwert::{Kennwert, KURZSCHLUSS};
use super::kurzschluss::{self, lies, schritt, strom};
use super::nachweis::{Nachweis, Pruefung};
use super::tests::{haus, klick, nah, referenz, rolle, rollklick, tippe, REIHUM};
use super::*;
use crate::rechnung::reproduziere;
use eframe::egui;

const STROEME: &str = "Kurzschlussströme";
const THERMISCH: &str = "Thermische Beanspruchung";

/// Netz 30 + j40 mΩ, Schleife 60 + j80 mΩ, Leiter im Fehlerfall 160 °C.
pub(super) fn kurzschlusswerte() -> Vec<Vorgang> {
    vec![
        am_verteiler(Kennwert::SpannungsfaktorMax, 1.05),
        am_verteiler(Kennwert::SpannungsfaktorMin, 0.95),
        am_verteiler(Kennwert::NetzwiderstandMin, 30.),
        am_verteiler(Kennwert::NetzreaktanzMin, 40.),
        am_verteiler(Kennwert::SchleifenwiderstandMax, 60.),
        am_verteiler(Kennwert::SchleifenreaktanzMax, 80.),
        am_verteiler(Kennwert::Kurzschlusstemperatur, 160.),
        am_verteiler(Kennwert::Materialbeiwert, 100.),
        am_kreis(1, Kennwert::Schutzleiter, 2.5),
        am_kreis(1, Kennwert::Durchlassenergie, 40_000.),
    ]
}
/// Stichleitung 50 m, 2,5 mm², Reaktanz 0,08 mΩ/m, vollständig belegt.
fn stich() -> (Modellstand, Elektro) {
    let (m, e) = Stich::neu(2300.).bemessen();
    let mut liste = kurzschlusswerte();
    liste.push(am_verteiler(Kennwert::Reaktanzbelag, 0.08));
    let e = setze(&e, &m, &liste);
    (m, e)
}
fn fall(s: &Stand) -> Nachweis<'_> {
    lies(&s.nachweise.kurzschluss, 1).expect("Kurzschluss E-01")
}
fn etwa(ist: f64, soll: f64) {
    assert!((ist - soll).abs() < 1e-6 * soll.abs(), "{ist} statt {soll}");
}
/// Einen belegten Kennwert dort zurücknehmen, wo er eingetragen ist.
pub(super) fn ohne(e: &Elektro, m: &Modellstand, kennwert: Kennwert) -> Elektro {
    let v = if e.kreise[&1].bemessung.kennwerte.contains_key(&kennwert) {
        Vorgang::KreisKennwert {
            kreis: 1,
            kennwert,
            beleg: None,
        }
    } else {
        Vorgang::VerteilerKennwert {
            verteiler: 1,
            kennwert,
            beleg: None,
        }
    };
    setze(e, m, &[v])
}

/// Fehler am Anfang und am Ende desselben Stromkreises.
#[test]
fn anfang_und_ende_nach_handrechnung() {
    let (m, e) = stich();
    let s = rechne(&e, &m);
    let n = fall(&s);
    // 1,05 · 230,940 V / |30 + j40| mΩ = 1,05 · 230,940 / 0,050.
    etwa(wert(&n, "ikmax_anfang"), 4_849.742_261_192_858);
    // Hin- und Rückleiter kalt: |30 + 800 + j(40 + 8)| mΩ.
    etwa(wert(&n, "ikmax_ende"), 291.665_822_727_428);
    etwa(wert(&n, "ikmin_anfang"), 2_193.931_022_920_578);
    // Außen- und Schutzleiter bei 160 °C: |60 + 1248 + j(80 + 8)| mΩ.
    etwa(wert(&n, "ikmin_ende"), 167.353_405_659_050);
    let z = &n.lauf.zwischenwerte;
    nah(z["leiterwiderstand_kalt"].0, 400.);
    nah(z["leiterreaktanz"].0, 4.);
    nah(z["widerstand_aussenleiter_und_schutzleiter_warm"].0, 1248.);
    assert_eq!(z["leiterwiderstand_kalt"].1, "mΩ");
    assert_eq!(n.pruefung("pruef_stroeme"), Pruefung::Erfuellt);
    assert_eq!(n.pruefung("pruef_thermisch"), Pruefung::Erfuellt);
    // (100 · 2,5)² = 62500 A²s, am Ende also 62500 / 167,35² s.
    etwa(wert(&n, "zulaessig"), 62_500.);
    etwa(wert(&n, "dauer_ende"), 2.231_572_022_160_665);
}

/// Dreipolig fließt kein Strom im Neutralleiter: nur eine Leiterlänge.
#[test]
fn drehstrom_rechnet_mit_einer_leiterlaenge() {
    let (m, e) = stich();
    let e = setze(
        &e,
        &m,
        &[Vorgang::KreisSetzen {
            kreis: 1,
            name: "Prüfkreis 1".into(),
            verteiler: 1,
            phase: Some(Phase::Drehstrom),
        }],
    );
    let s = rechne(&e, &m);
    let n = fall(&s);
    etwa(wert(&n, "ikmax_ende"), 560.994_214_748_369);
    // Der kleinste Strom folgt der Schleife zum Schutzleiter und bleibt gleich.
    etwa(wert(&n, "ikmin_ende"), 167.353_405_659_050);
}

#[test]
fn erwaermung_mit_dauer_und_durchlassenergie() {
    let (m, e) = stich();
    let dauer = |t: f64| {
        setze(
            &ohne(&e, &m, Kennwert::Durchlassenergie),
            &m,
            &[am_kreis(1, Kennwert::Kurzschlussdauer, t)],
        )
    };
    // 4849,74² · 0,2 = 4704000 A²s gegen 62500 A²s.
    let s = rechne(&dauer(0.2), &m);
    let n = fall(&s);
    etwa(wert(&n, "energie"), 4_704_000.);
    etwa(wert(&n, "mindestquerschnitt"), 21.688_706_738_761_5);
    assert_eq!(n.pruefung("pruef_thermisch"), Pruefung::NichtErfuellt);
    assert!(grund(&n, THERMISCH).contains("zulässig sind"));
    // Unter 0,1 s zählt nur die Angabe des Herstellers.
    let s = rechne(&dauer(0.099), &m);
    let n = fall(&s);
    assert_eq!(n.wert("energie"), None);
    assert_eq!(n.pruefung("pruef_thermisch"), Pruefung::Offen);
    assert!(grund(&n, THERMISCH).contains("Durchlassenergie"));
    let s = rechne(&dauer(0.1), &m);
    assert_eq!(
        fall(&s).pruefung("pruef_thermisch"),
        Pruefung::NichtErfuellt
    );
    // Die Durchlassenergie geht der Dauer vor. Der Grenzwert ist eingehalten.
    for (energie, soll) in [
        (62_500., Pruefung::Erfuellt),
        (62_501., Pruefung::NichtErfuellt),
    ] {
        let e = setze(
            &dauer(0.2),
            &m,
            &[am_kreis(1, Kennwert::Durchlassenergie, energie)],
        );
        let s = rechne(&e, &m);
        assert_eq!(fall(&s).pruefung("pruef_thermisch"), soll, "{energie}");
    }
}

#[test]
fn jeder_fehlende_kennwert_bleibt_offen_und_wird_genannt() {
    let (m, e) = stich();
    let thermisch = [
        Kennwert::Materialbeiwert,
        Kennwert::Kurzschlussdauer,
        Kennwert::Durchlassenergie,
    ];
    for &kw in KURZSCHLUSS.iter().filter(|kw| !thermisch.contains(kw)) {
        let s = rechne(&ohne(&e, &m, kw), &m);
        let n = fall(&s);
        assert_eq!(n.pruefung("pruef_stroeme"), Pruefung::Offen, "{kw:?}");
        assert!(grund(&n, STROEME).contains(kw.merkmal().titel), "{kw:?}");
    }
    for kw in [Kennwert::Materialbeiwert, Kennwert::Durchlassenergie] {
        let s = rechne(&ohne(&e, &m, kw), &m);
        let n = fall(&s);
        assert_eq!(n.pruefung("pruef_thermisch"), Pruefung::Offen, "{kw:?}");
        assert!(grund(&n, THERMISCH).contains(kw.merkmal().titel), "{kw:?}");
    }
    // Ohne Schutzleiter bleibt der größte Strom sichtbar.
    let s = rechne(&ohne(&e, &m, Kennwert::Schutzleiter), &m);
    let n = fall(&s);
    assert!(n.wert("ikmax_ende").is_some());
    assert_eq!(n.wert("ikmin_ende"), None);
}

#[test]
fn widerspruch_und_impedanz_null() {
    let (m, e) = stich();
    // Schleife kleiner als das Netz: der kleinste Strom wäre der größere.
    let falsch = setze(
        &e,
        &m,
        &[
            am_verteiler(Kennwert::SchleifenwiderstandMax, 10.),
            am_verteiler(Kennwert::SchleifenreaktanzMax, 10.),
        ],
    );
    let s = rechne(&falsch, &m);
    let n = fall(&s);
    assert_eq!(n.pruefung("pruef_stroeme"), Pruefung::NichtErfuellt);
    assert!(grund(&n, STROEME).contains("größer als der größte"));
    // Null ist je Anteil zulässig. Sind beide null, gibt es keinen Strom.
    let null = setze(
        &e,
        &m,
        &[
            am_verteiler(Kennwert::NetzwiderstandMin, 0.),
            am_verteiler(Kennwert::NetzreaktanzMin, 0.),
        ],
    );
    let s = rechne(&null, &m);
    let n = fall(&s);
    assert_eq!(n.wert("ikmax_anfang"), None);
    assert_eq!(n.pruefung("pruef_stroeme"), Pruefung::Offen);
    assert!(grund(&n, STROEME).contains("größer als null"));
    assert_eq!(strom(1., 400., 0., 0.), None);
}

/// Die Netzimpedanz gilt nur an ihrem Verteiler, weil die Zuleitung fehlt.
#[test]
fn impedanz_wird_nicht_vom_vorgelagerten_verteiler_uebernommen() {
    let (m, e) = stich();
    let netzpunkt = e.verteiler[&1].netzpunkt;
    let oben = |kennwert: Kennwert, wert: f64| Vorgang::VerteilerKennwert {
        verteiler: 2,
        kennwert,
        beleg: Some(beleg(wert)),
    };
    let e = ohne(&e, &m, Kennwert::NetzwiderstandMin);
    let e = ohne(&e, &m, Kennwert::SpannungsfaktorMax);
    let e = setze(
        &e,
        &m,
        &[
            Vorgang::VerteilerSetzen {
                verteiler: 2,
                name: "Hauptverteiler".into(),
                netzpunkt: None,
                einspeisung: None,
            },
            Vorgang::VerteilerSetzen {
                verteiler: 1,
                name: "Prüfverteiler".into(),
                netzpunkt,
                einspeisung: Some(2),
            },
            oben(Kennwert::NetzwiderstandMin, 5.),
            oben(Kennwert::SpannungsfaktorMax, 1.05),
        ],
    );
    assert!(e
        .kennwert_am_kreis(1, Kennwert::NetzwiderstandMin)
        .is_none());
    let (_, wo) = e
        .kennwert_am_kreis(1, Kennwert::SpannungsfaktorMax)
        .unwrap();
    assert_eq!(wo, "Hauptverteiler");
    let s = rechne(&e, &m);
    let text = grund(&fall(&s), STROEME);
    assert!(
        text.contains("Netz R") && !text.contains("Spannungsfaktor"),
        "{text}"
    );
}

#[test]
fn modell_und_kennwerte_veralten_gezielt() {
    // Drei Stromkreise des Wohnhauses am selben Verteiler.
    let (d, b) = haus();
    let m = Modellstand::lies(&d, &b);
    let mut liste = vorgaben();
    liste.extend(kurzschlusswerte());
    for kreis in 1..=3 {
        liste.push(Vorgang::QuerschnittSetzen {
            kreis,
            beleg: Some(beleg(1.5)),
        });
    }
    let e = setze(&referenz(&m, REIHUM), &m, &liste);
    let mut s = rechne(&e, &m);
    let mut erneut = |e: &Elektro| {
        kurzschluss::aktualisiere(&mut s.nachweise.kurzschluss, e, &m, &s.wege).unwrap()
    };
    assert!(erneut(&e).is_empty());
    let e = setze(&e, &m, &[am_kreis(2, Kennwert::Schutzleiter, 1.5)]);
    assert_eq!(erneut(&e), [schritt(2)]);
    // Der Leistungsfaktor gehört nicht zum Kurzschluss.
    let e = setze(&e, &m, &[am_verteiler(Kennwert::Leistungsfaktor, 0.9)]);
    assert!(erneut(&e).is_empty());
    let e = setze(&e, &m, &[am_verteiler(Kennwert::NetzwiderstandMin, 25.)]);
    assert_eq!(erneut(&e), [schritt(1), schritt(2), schritt(3)]);
}

#[test]
fn laengere_leitung_senkt_den_strom_am_ende() {
    let mut probe = Stich::neu(2300.);
    let (m, e) = probe.bemessen();
    let e = setze(&e, &m, &kurzschlusswerte());
    let mut s = rechne(&e, &m);
    let alt = s.nachweise.kurzschluss.ergebnisse[&schritt(1)]
        .gueltig()
        .unwrap()
        .clone();
    // Ein Verbraucher 10 m weiter kommt zum selben Stromkreis.
    let weiter = probe.p.punkt("Verbraucher", (0, 31., 51., 1.));
    probe.p.strecke(probe.last, weiter);
    let m = probe.p.modell();
    let e = setze(
        &e,
        &m,
        &[Vorgang::Zuordnen {
            verbraucher: vec![format!("net/{weiter}")],
            kreis: 1,
            phase: None,
        }],
    );
    neu_rechnen(&mut s, &e, &m);
    let n = fall(&s);
    // 1000 · 0,02 · 60 / 2,5.
    nah(n.lauf.zwischenwerte["leiterwiderstand_kalt"].0, 480.);
    assert!(wert(&n, "ikmin_ende") < alt.wert("ikmin_ende").unwrap());
    // Am Anfang ändert die Leitung nichts.
    nah(wert(&n, "ikmin_anfang"), alt.wert("ikmin_anfang").unwrap());
    assert!(reproduziere(&alt, kurzschluss::VERFAHREN)
        .unwrap()
        .is_empty());
    s.nachweise.kurzschluss.pruefe().unwrap();
}

#[test]
fn unzulaessige_eingaben_werden_abgelehnt() {
    let (m, e) = stich();
    for v in [
        am_kreis(1, Kennwert::Kurzschlussdauer, 5.1),
        am_kreis(1, Kennwert::Schutzleiter, 0.),
        am_kreis(1, Kennwert::NetzwiderstandMin, 30.),
        am_verteiler(Kennwert::Schutzleiter, 2.5),
        am_verteiler(Kennwert::Durchlassenergie, 1000.),
        am_verteiler(Kennwert::NetzwiderstandMin, -1.),
        am_verteiler(Kennwert::SpannungsfaktorMin, 0.),
    ] {
        assert!(v.anwenden(&e, &m).is_err(), "{v:?}");
    }
}

#[test]
fn speichern_laden_und_verzeichnis() {
    let (_, e) = stich();
    let probe = Stich::neu(2300.);
    let (d, mut b) = (probe.p.d.clone(), probe.p.b.clone());
    b.elektro = e.clone();
    let (d2, b2) = crate::detail::decode(crate::detail::encode(&d, &b).as_bytes()).unwrap();
    assert_eq!(b2.elektro, e);
    let csv = String::from_utf8(verzeichnis(&d2, &b2).unwrap().remove(0).1).unwrap();
    for text in [
        "Kleinster Strom am Leitungsende in A",
        "Prüfung Thermische Beanspruchung",
        "167,353",
    ] {
        assert!(csv.contains(text), "{text} fehlt in {csv}");
    }
}

#[test]
fn netzimpedanz_ueber_echte_klicks() {
    let c = egui::Context::default();
    let size = egui::vec2(1440., 900.);
    let mut p = plan(&c);
    p.open_elektro();
    klick(&c, &mut p, size, "Bemessung");
    klick(&c, &mut p, size, "Unterverteilung");
    klick(&c, &mut p, size, "Kurzschluss");
    klick(&c, &mut p, size, "Netz R für I max · offen");
    tippe(&c, &mut p, size, "Wert in mΩ", "30");
    tippe(
        &c,
        &mut p,
        size,
        "Quelle, z. B. Datenblatt und Position",
        QUELLE,
    );
    tippe(&c, &mut p, size, "Stand oder Ausgabe", "Probe 1");
    rollklick(&c, &mut p, size, "Ansetzen");
    assert_eq!(
        p.elektro.entwurf.verteiler[&1].bemessung.kennwerte[&Kennwert::NetzwiderstandMin],
        beleg(30.)
    );
    klick(&c, &mut p, size, "    E-01  Licht UG");
    rolle(&c, &mut p, size, STROEME);
}
