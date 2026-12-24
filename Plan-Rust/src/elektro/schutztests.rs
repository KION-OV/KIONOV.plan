//! Rechenproben ELT-08. Handrechnung und Grenzen stehen in
//! `Test/ELT-08/Schutzkonzept.md`. Alle Gerätedaten sind frei gewählt und
//! gehören zu keinem wirklichen Produkt.
use super::bemessungstests::*;
use super::kennwert::{Kennwert, SCHUTZ};
use super::kurzschlusstests::{kurzschlusswerte, ohne};
use super::nachweis::{Nachweis, Pruefung};
use super::schutz::{self, lies, schritt, verteiler_schritt};
use super::tests::{klick, nah, ort, tippe};
use super::*;
use crate::rechnung::{reproduziere, Akteur};
use eframe::egui;

const DATUM: &str = "2026-12-24";

fn angabe(text: &str) -> Angabe {
    Angabe {
        text: text.into(),
        quelle: QUELLE.into(),
        stand: "Probe 1".into(),
    }
}
fn organ(stelle: Stelle, text: &str) -> Vorgang {
    Vorgang::OrganSetzen {
        stelle,
        angabe: Some(angabe(text)),
    }
}
fn selektiv(stelle: Stelle, wert: f64) -> Vorgang {
    Vorgang::SelektivitaetSetzen {
        stelle,
        beleg: Some(beleg(wert)),
    }
}
fn person() -> Akteur {
    Akteur::Person {
        name: "Prüfperson".into(),
    }
}
/// I_n = 12 A, I_2 = 20 A, f = 1,4, I_a = 100 A in 0,1 s, 30 mA.
fn geraetedaten() -> Vec<Vorgang> {
    vec![
        organ(Stelle::Verteiler(1), "Vorsicherung Probe"),
        am_verteiler(Kennwert::Nennstrom, 35.),
        am_verteiler(Kennwert::Pruefstromfaktor, 1.4),
        am_verteiler(Kennwert::AbschaltzeitGrenze, 0.4),
        am_verteiler(Kennwert::FehlerstromGrenze, 30.),
        organ(Stelle::Kreis(1), "Automat Probe"),
        am_kreis(1, Kennwert::Nennstrom, 12.),
        am_kreis(1, Kennwert::Pruefstrom, 20.),
        am_kreis(1, Kennwert::Schaltvermoegen, 6000.),
        am_kreis(1, Kennwert::Abschaltstrom, 100.),
        am_kreis(1, Kennwert::Abschaltzeit, 0.1),
        am_kreis(1, Kennwert::Fehlerstrom, 30.),
        selektiv(Stelle::Kreis(1), 5000.),
    ]
}
/// Stichleitung aus ELT-07 mit vollständigem Schutzkonzept. Grenze des
/// Spannungsfalls 5 %, damit 2,5 mm² ausreichen.
fn stich() -> (Modellstand, Elektro) {
    let (m, e) = Stich::neu(2300.).bemessen();
    let mut liste = kurzschlusswerte();
    liste.push(am_verteiler(Kennwert::Reaktanzbelag, 0.08));
    liste.push(am_verteiler(Kennwert::Spannungsfallgrenze, 5.));
    liste.extend(geraetedaten());
    let e = setze(&e, &m, &liste);
    (m, e)
}
fn fall(s: &Stand) -> Nachweis<'_> {
    lies(&s.nachweise.schutz, 1).expect("Schutz E-01")
}
const PRUEFUNGEN: [(&str, &str); 6] = [
    ("pruef_ueberlast", "Überlastschutz"),
    ("pruef_schaltvermoegen", "Schaltvermögen"),
    ("pruef_abschaltung", "Abschaltung am Leitungsende"),
    ("pruef_leitungsschutz", "Leitungsschutz am Ende"),
    ("pruef_fehlerstrom", "Fehlerstromschutz"),
    ("pruef_selektivitaet", "Selektivität"),
];

#[test]
fn vollstaendiges_konzept_und_freigabe_nur_durch_personen() {
    let (m, e) = stich();
    let mut s = rechne(&e, &m);
    let n = fall(&s);
    for (name, titel) in PRUEFUNGEN {
        assert_eq!(n.pruefung(name), Pruefung::Erfuellt, "{}", grund(&n, titel));
    }
    // 1,4 · 16 A und 167,353 / 100.
    nah(wert(&n, "pruefstrom_grenze"), 22.4);
    assert!((wert(&n, "abschaltreserve") - 1.673_534_056_59).abs() < 1e-8);
    let sperren = s.nachweise.sperren(&e, 1);
    assert!(sperren.is_empty(), "{sperren:?}");

    let agent = Akteur::Agent {
        name: "Agent".into(),
    };
    assert!(s.nachweise.freigeben(&e, 1, &agent, DATUM, "").is_err());
    assert!(fall(&s).lauf.freigabe.is_none());
    s.nachweise.freigeben(&e, 1, &person(), DATUM, "").unwrap();
    let n = fall(&s);
    assert_eq!(n.lauf.freigabe.as_ref().unwrap().person, "Prüfperson");
    assert!(reproduziere(n.lauf, schutz::VERFAHREN).unwrap().is_empty());
}

/// Der Wert genau an der Grenze gilt, knapp darüber nicht mehr.
#[test]
fn grenzfaelle_jeder_pruefung() {
    let (m, e) = stich();
    // Betriebsstrom 9,959 A, Belastbarkeit 16 A, größter Strom 4849,742 A,
    // kleinster Strom am Ende 167,353 A.
    let faelle = [
        (Kennwert::Nennstrom, 9.96, 9.95, "pruef_ueberlast"),
        (Kennwert::Nennstrom, 16., 16.01, "pruef_ueberlast"),
        (Kennwert::Pruefstrom, 22.4, 22.41, "pruef_ueberlast"),
        (
            Kennwert::Schaltvermoegen,
            4849.75,
            4849.74,
            "pruef_schaltvermoegen",
        ),
        (Kennwert::Abschaltstrom, 167.35, 167.36, "pruef_abschaltung"),
        (Kennwert::Abschaltzeit, 0.4, 0.401, "pruef_abschaltung"),
        (Kennwert::Fehlerstrom, 29.9, 30.1, "pruef_fehlerstrom"),
    ];
    for (kw, gut, schlecht, name) in faelle {
        for (v, soll) in [
            (gut, Pruefung::Erfuellt),
            (schlecht, Pruefung::NichtErfuellt),
        ] {
            let neu = setze(&e, &m, &[am_kreis(1, kw, v)]);
            let s = rechne(&neu, &m);
            assert_eq!(fall(&s).pruefung(name), soll, "{kw:?} {v}");
            assert_eq!(
                s.nachweise.sperren(&neu, 1).is_empty(),
                soll == Pruefung::Erfuellt,
                "{kw:?} {v}"
            );
        }
    }
    for (grenze, soll) in [
        (4849.75, Pruefung::Erfuellt),
        (4849.74, Pruefung::NichtErfuellt),
    ] {
        let neu = setze(&e, &m, &[selektiv(Stelle::Kreis(1), grenze)]);
        let s = rechne(&neu, &m);
        assert_eq!(fall(&s).pruefung("pruef_selektivitaet"), soll, "{grenze}");
    }
}

/// Fehlende Gerätedaten und eine nicht belegte Abschaltung sperren die
/// Freigabe, auch für eine Person.
#[test]
fn jede_fehlende_angabe_sperrt_die_freigabe() {
    let (m, e) = stich();
    let gesperrt = |neu: &Elektro, titel: &str| {
        let mut s = rechne(neu, &m);
        let sperren = s.nachweise.sperren(neu, 1);
        assert!(
            sperren.iter().any(|t| t.contains(titel)),
            "{titel} fehlt in {sperren:?}"
        );
        let f = s
            .nachweise
            .freigeben(neu, 1, &person(), DATUM, "")
            .unwrap_err();
        assert!(f.contains(titel), "{f}");
        assert!(fall(&s).lauf.freigabe.is_none());
    };
    for &kw in SCHUTZ {
        gesperrt(&ohne(&e, &m, kw), kw.merkmal().titel);
    }
    gesperrt(
        &setze(
            &e,
            &m,
            &[Vorgang::SelektivitaetSetzen {
                stelle: Stelle::Kreis(1),
                beleg: None,
            }],
        ),
        "Selektivitätsgrenze",
    );
    for (stelle, titel) in [
        (Stelle::Kreis(1), "Schutzorgan"),
        (Stelle::Verteiler(1), "Schutzorgan der Zuleitung"),
    ] {
        let neu = setze(
            &e,
            &m,
            &[Vorgang::OrganSetzen {
                stelle,
                angabe: None,
            }],
        );
        gesperrt(&neu, titel);
    }
    // Auch Lücken aus ELT-07 sperren.
    gesperrt(
        &ohne(&e, &m, Kennwert::SchleifenwiderstandMax),
        "Kleinster Strom am Leitungsende",
    );
}

#[test]
fn langsame_abschaltung_ueberlastet_die_leitung() {
    let (m, e) = stich();
    // Zulässig sind am Leitungsende 62500 / 167,353² = 2,232 s.
    for (zeit, soll) in [(2.23, Pruefung::Erfuellt), (2.24, Pruefung::NichtErfuellt)] {
        let neu = setze(
            &e,
            &m,
            &[
                am_kreis(1, Kennwert::AbschaltzeitGrenze, 5.),
                am_kreis(1, Kennwert::Abschaltzeit, zeit),
            ],
        );
        let s = rechne(&neu, &m);
        let n = fall(&s);
        assert_eq!(n.pruefung("pruef_abschaltung"), Pruefung::Erfuellt);
        assert_eq!(n.pruefung("pruef_leitungsschutz"), soll, "{zeit}");
    }
}

#[test]
fn ausnahme_vom_fehlerstromschutz_nur_mit_begruendung() {
    let (m, e) = stich();
    let e = ohne(&e, &m, Kennwert::Fehlerstrom);
    let s = rechne(&e, &m);
    let n = fall(&s);
    assert_eq!(n.pruefung("pruef_fehlerstrom"), Pruefung::Offen);
    assert!(grund(&n, "Fehlerstromschutz").contains("belegte Ausnahme"));
    let ausnahme = |quelle: &str| Vorgang::FehlerstromAusnahme {
        kreis: 1,
        angabe: Some(Angabe {
            quelle: quelle.into(),
            ..angabe("Fest angeschlossener Verbraucher")
        }),
    };
    assert!(ausnahme("ohne Quelle").anwenden(&e, &m).is_err());
    let neu = setze(&e, &m, &[ausnahme(QUELLE)]);
    let s = rechne(&neu, &m);
    assert_eq!(fall(&s).pruefung("pruef_fehlerstrom"), Pruefung::Erfuellt);
    assert!(s.nachweise.sperren(&neu, 1).is_empty());
}

#[test]
fn anderes_organ_nimmt_die_geraetedaten_zurueck() {
    let (m, e) = stich();
    let (neu, text) = organ(Stelle::Kreis(1), "Anderes Organ")
        .anwenden(&e, &m)
        .unwrap();
    assert!(text.contains("zurückgenommen"), "{text}");
    let b = &neu.kreise[&1].bemessung;
    assert!(b.selektivitaet.is_none());
    // Der Schutzleiter gehört zur Leitung und bleibt.
    assert_eq!(
        b.kennwerte.keys().copied().collect::<Vec<_>>(),
        [Kennwert::Schutzleiter]
    );
    let s = rechne(&neu, &m);
    let n = fall(&s);
    for (name, _) in PRUEFUNGEN {
        assert_eq!(n.pruefung(name), Pruefung::Offen, "{name}");
    }
    // Eine neue Quelle zum selben Organ verwirft nichts.
    let gleich = Vorgang::OrganSetzen {
        stelle: Stelle::Kreis(1),
        angabe: Some(Angabe {
            stand: "Probe 2".into(),
            ..angabe("Automat Probe")
        }),
    };
    let neu = setze(&e, &m, &[gleich]);
    assert_eq!(
        neu.kreise[&1].bemessung.kennwerte,
        e.kreise[&1].bemessung.kennwerte
    );
}

/// Hauptverteiler vor dem Prüfverteiler, Netz dort 10 + j20 mΩ.
fn mit_hauptverteiler() -> (Modellstand, Elektro) {
    let (m, e) = stich();
    let oben = |kennwert: Kennwert, wert: f64| Vorgang::VerteilerKennwert {
        verteiler: 2,
        kennwert,
        beleg: Some(beleg(wert)),
    };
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
                netzpunkt: e.verteiler[&1].netzpunkt,
                einspeisung: Some(2),
            },
            organ(Stelle::Verteiler(2), "Hauptsicherung Probe"),
            oben(Kennwert::Nennstrom, 63.),
            oben(Kennwert::Leiterspannung, 400.),
            oben(Kennwert::SpannungsfaktorMax, 1.05),
            oben(Kennwert::NetzwiderstandMin, 10.),
            oben(Kennwert::NetzreaktanzMin, 20.),
            am_verteiler(Kennwert::Schaltvermoegen, 11_000.),
            selektiv(Stelle::Verteiler(1), 11_000.),
        ],
    );
    (m, e)
}

#[test]
fn selektivitaet_zwischen_verteilern() {
    let (m, e) = mit_hauptverteiler();
    let s = rechne(&e, &m);
    let n = s.nachweise.verteiler(1).expect("Zuleitung");
    // 1,05 · 230,940 V / |10 + j20| mΩ.
    assert!((wert(&n, "ikmax_einbauort") - 10_844.353_369_38).abs() < 1e-4);
    assert_eq!(n.pruefung("pruef_schaltvermoegen"), Pruefung::Erfuellt);
    assert_eq!(n.pruefung("pruef_selektivitaet"), Pruefung::Erfuellt);
    assert!(s.nachweise.sperren(&e, 1).is_empty());
    // Der oberste Verteiler hat keine Zuleitung im Modell.
    assert!(s.nachweise.verteiler(2).is_none());

    // Eine Lücke in der Zuleitung sperrt auch den Stromkreis dahinter.
    let knapp = setze(&e, &m, &[selektiv(Stelle::Verteiler(1), 10_800.)]);
    let s = rechne(&knapp, &m);
    let sperren = s.nachweise.sperren(&knapp, 1);
    assert_eq!(sperren.len(), 1, "{sperren:?}");
    assert!(sperren[0].starts_with("Prüfverteiler · Selektivität nicht erfüllt"));

    // Gleicher Nennstrom in Reihe ist nie selektiv.
    let gleich = setze(&e, &m, &[am_verteiler(Kennwert::Nennstrom, 63.)]);
    let s = rechne(&gleich, &m);
    let n = s.nachweise.verteiler(1).unwrap();
    assert_eq!(n.pruefung("pruef_selektivitaet"), Pruefung::NichtErfuellt);
    assert!(grund(&n, "Selektivität").contains("keinen größeren Nennstrom"));
}

/// Die Grenze gehört zum Gerätepaar. Ein anderes Organ davor macht sie offen.
#[test]
fn anderes_vorgelagertes_organ_oeffnet_die_selektivitaet() {
    let (m, e) = mit_hauptverteiler();
    let neu = setze(
        &e,
        &m,
        &[
            organ(Stelle::Verteiler(2), "Andere Hauptsicherung"),
            Vorgang::VerteilerKennwert {
                verteiler: 2,
                kennwert: Kennwert::Nennstrom,
                beleg: Some(beleg(63.)),
            },
        ],
    );
    assert!(neu.verteiler[&1].bemessung.selektivitaet.is_some());
    assert!(neu.selektivitaet(Stelle::Verteiler(1)).is_none());
    let s = rechne(&neu, &m);
    let n = s.nachweise.verteiler(1).unwrap();
    assert_eq!(n.pruefung("pruef_selektivitaet"), Pruefung::Offen);
    assert!(!s.nachweise.sperren(&neu, 1).is_empty());
    // Der Stromkreis selbst hängt am unveränderten Organ davor.
    assert_eq!(fall(&s).pruefung("pruef_selektivitaet"), Pruefung::Erfuellt);
}

#[test]
fn modellaenderung_hebt_die_freigabe_auf() {
    let mut probe = Stich::neu(2300.);
    let (_, e) = stich();
    let m = probe.p.modell();
    let mut s = rechne(&e, &m);
    s.nachweise.freigeben(&e, 1, &person(), DATUM, "").unwrap();
    let alt = fall(&s).lauf.clone();
    probe.p.b.network.probe_last(probe.last, Some(3450.));
    let neu = probe.p.modell();
    neu_rechnen(&mut s, &e, &neu);
    let n = fall(&s);
    assert_ne!(n.lauf.id, alt.id);
    assert!(n.lauf.freigabe.is_none());
    // 14,94 A liegen über dem Nennstrom von 12 A.
    assert_eq!(n.pruefung("pruef_ueberlast"), Pruefung::NichtErfuellt);
    assert!(s.nachweise.freigeben(&e, 1, &person(), DATUM, "").is_err());
    // Mit der alten Last gilt der freigegebene Lauf wieder.
    neu_rechnen(&mut s, &e, &m);
    assert_eq!(fall(&s).lauf.id, alt.id);
    assert!(fall(&s).lauf.freigabe.is_some());
    s.nachweise.schutz.pruefe().unwrap();
}

#[test]
fn nur_betroffene_schritte_rechnen_neu() {
    let (m, e) = mit_hauptverteiler();
    let mut s = rechne(&e, &m);
    let mut erneut = |e: &Elektro| {
        let n = &mut s.nachweise;
        schutz::aktualisiere(&mut n.schutz, e, &m, &n.bemessung, &n.kurzschluss).unwrap()
    };
    assert!(erneut(&e).is_empty());
    let neu = setze(&e, &m, &[am_kreis(1, Kennwert::Abschaltzeit, 0.2)]);
    assert_eq!(erneut(&neu), [schritt(1)]);
    // Das Organ des Prüfverteilers steht in beiden Schritten.
    let neu = setze(&neu, &m, &[am_verteiler(Kennwert::Nennstrom, 40.)]);
    assert_eq!(erneut(&neu), [schritt(1), verteiler_schritt(1)]);
}

#[test]
fn unzulaessige_angaben_werden_abgelehnt() {
    let (m, e) = stich();
    for v in [
        am_kreis(1, Kennwert::Nennstrom, 0.),
        am_kreis(1, Kennwert::Abschaltzeit, 5.1),
        am_verteiler(Kennwert::Fehlerstrom, 30.),
        am_verteiler(Kennwert::Abschaltstrom, 100.),
        selektiv(Stelle::Kreis(1), 0.),
        // Vor dem obersten Verteiler liegt kein Organ.
        selektiv(Stelle::Verteiler(1), 5000.),
        organ(Stelle::Kreis(9), "Automat Probe"),
        organ(Stelle::Verteiler(9), "Automat Probe"),
        organ(Stelle::Kreis(1), " "),
    ] {
        assert!(v.anwenden(&e, &m).is_err(), "{v:?}");
    }
}

/// Der Nennstrom am Verteiler gehört zu dessen Zuleitung und nie zum
/// Stromkreis dahinter.
#[test]
fn geraetedaten_werden_nicht_vererbt() {
    let (m, e) = stich();
    let e = ohne(&e, &m, Kennwert::Nennstrom);
    assert!(e.kennwert_am_verteiler(1, Kennwert::Nennstrom).is_some());
    assert!(e.kennwert_am_kreis(1, Kennwert::Nennstrom).is_none());
    let s = rechne(&e, &m);
    assert_eq!(fall(&s).wert("nennstrom"), None);
}

#[test]
fn speichern_laden_und_verzeichnis() {
    let (_, e) = mit_hauptverteiler();
    let probe = Stich::neu(2300.);
    let (d, mut b) = (probe.p.d.clone(), probe.p.b.clone());
    b.elektro = e.clone();
    let (d2, b2) = crate::detail::decode(crate::detail::encode(&d, &b).as_bytes()).unwrap();
    assert_eq!(b2.elektro, e);
    let csv = |b: &crate::detail::Book| {
        String::from_utf8(verzeichnis(&d2, b).unwrap().remove(0).1).unwrap()
    };
    let text = csv(&b2);
    assert!(text.contains("Automat Probe") && text.contains("bereit zur Prüfung"));
    let mut luecke = b2.clone();
    luecke
        .elektro
        .verteiler
        .get_mut(&1)
        .unwrap()
        .bemessung
        .selektivitaet = None;
    let text = csv(&luecke);
    assert!(text.contains("gesperrt") && text.contains("Prüfverteiler · Selektivität offen"));
    // Eine Ausnahme vom Fehlerstromschutz am Verteiler ist keine gültige Datei.
    luecke
        .elektro
        .verteiler
        .get_mut(&1)
        .unwrap()
        .bemessung
        .ohne_fehlerstrom = Some(angabe("Begründung"));
    assert!(crate::detail::decode(crate::detail::encode(&d2, &luecke).as_bytes()).is_err());
}

#[test]
fn agent_traegt_ein_organ_ein_und_gibt_nichts_frei() {
    let mut p = plan(&egui::Context::default());
    let vorher = p.book.elektro.clone();
    p.elektro_vorschlag(
        r#"[{"vorgang":"organ_setzen","stelle":{"kreis":1},"angabe":{"text":"Automat Probe","quelle":"Synthetischer Kennwert","stand":"Probe 1"}},
            {"vorgang":"organ_setzen","stelle":{"verteiler":1},"angabe":{"text":"Vorsicherung Probe","quelle":"Synthetischer Kennwert","stand":"Probe 1"}},
            {"vorgang":"selektivitaet_setzen","stelle":{"kreis":1},"beleg":{"wert":5000,"quelle":"Synthetischer Kennwert","stand":"Probe 1"}}]"#,
    )
    .unwrap();
    assert_eq!(p.book.elektro, vorher);
    p.elektro_uebernehmen().unwrap();
    let s = p.book.elektro.kreise[&1]
        .bemessung
        .selektivitaet
        .clone()
        .unwrap();
    assert_eq!(
        (s.vor.as_str(), s.nach.as_str()),
        ("Vorsicherung Probe", "Automat Probe")
    );
    p.history(false);
    assert_eq!(p.book.elektro, vorher);
    assert!(p
        .elektro_vorschlag(r#"{"vorgang":"freigeben","kreis":1}"#)
        .is_err());
}

#[test]
fn organ_ueber_echte_klicks_und_sperre_sichtbar() {
    let c = egui::Context::default();
    let size = egui::vec2(1440., 900.);
    let mut p = plan(&c);
    p.open_elektro();
    klick(&c, &mut p, size, "Bemessung");
    klick(&c, &mut p, size, "Unterverteilung");
    klick(&c, &mut p, size, "Betriebsstrom und Spannungsfall");
    klick(&c, &mut p, size, "Schutz");
    klick(&c, &mut p, size, "Schutzorgan · offen");
    tippe(
        &c,
        &mut p,
        size,
        "Typ und Bezeichnung",
        "Vorsicherung Probe",
    );
    tippe(
        &c,
        &mut p,
        size,
        "Quelle, z. B. Datenblatt und Position",
        QUELLE,
    );
    tippe(&c, &mut p, size, "Stand oder Ausgabe", "Probe 1");
    klick(&c, &mut p, size, "Ansetzen");
    assert_eq!(
        p.elektro.entwurf.verteiler[&1].bemessung.organ,
        Some(angabe("Vorsicherung Probe"))
    );
    klick(&c, &mut p, size, "    E-01  Licht UG");
    assert!(ort(&c, &mut p, size, "Fachfreigabe gesperrt").is_some());
}
