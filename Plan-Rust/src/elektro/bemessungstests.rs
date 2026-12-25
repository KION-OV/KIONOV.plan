//! Rechenproben ELT-06. Handrechnung und Grenzen stehen in
//! `Test/ELT-06/Spannungsfall.md`. Alle Kennwerte sind frei gewählt und keine
//! Werte aus einer Norm oder einem Datenblatt.
use super::kennwert::{Kennwert, BEMESSUNG, GRUPPEN};
use super::nachweis::{Nachweis, Nachweise, Pruefung};
use super::rechnung::kreis_schritt;
use super::spannungsfall::{self, massgebend, schritt};
use super::tests::{haus, klick, nah, ort, referenz, rolle, rollklick, tippe, REIHUM};
use super::wegtests::{verteilen, Probe};
use super::*;
use crate::{
    app::Plan,
    rechnung::{reproduziere, Rechenstand, Zustand},
};
use eframe::egui;

pub(super) const QUELLE: &str = "Synthetischer Kennwert";

pub(super) fn beleg(wert: f64) -> Beleg {
    Beleg {
        wert,
        quelle: QUELLE.into(),
        stand: "Probe 1".into(),
    }
}
pub(super) fn am_verteiler(kennwert: Kennwert, wert: f64) -> Vorgang {
    Vorgang::VerteilerKennwert {
        verteiler: 1,
        kennwert,
        beleg: Some(beleg(wert)),
    }
}
pub(super) fn am_kreis(kreis: u16, kennwert: Kennwert, wert: f64) -> Vorgang {
    Vorgang::KreisKennwert {
        kreis,
        kennwert,
        beleg: Some(beleg(wert)),
    }
}
fn stufe(querschnitt: f64, strom: f64) -> Vorgang {
    Vorgang::BelastbarkeitSetzen {
        kreis: 1,
        querschnitt,
        beleg: Some(beleg(strom)),
    }
}
/// ρ(70 °C) = 0,02 · (1 + 0,004 · 50) = 0,024 Ω·mm²/m, ohne Reaktanz.
pub(super) fn vorgaben() -> Vec<Vorgang> {
    vec![
        am_verteiler(Kennwert::Leiterspannung, 400.),
        am_verteiler(Kennwert::Leistungsfaktor, 1.),
        am_verteiler(Kennwert::SpezifischerWiderstand, 0.02),
        am_verteiler(Kennwert::Temperaturbeiwert, 0.004),
        am_verteiler(Kennwert::Betriebstemperatur, 70.),
        am_verteiler(Kennwert::Reaktanzbelag, 0.),
        am_verteiler(Kennwert::Spannungsfallgrenze, 3.),
    ]
}
pub(super) struct Stand {
    pub leistung: Rechenstand,
    pub wege: Rechenstand,
    pub nachweise: Nachweise,
}
pub(super) fn rechne(e: &Elektro, m: &Modellstand) -> Stand {
    let mut s = Stand {
        leistung: Rechenstand::default(),
        wege: Rechenstand::default(),
        nachweise: Nachweise::default(),
    };
    neu_rechnen(&mut s, e, m);
    for (k, x) in &s.nachweise.bemessung.ergebnisse {
        assert_eq!(x.zustand, Zustand::Gueltig, "{k}");
    }
    s
}
pub(super) fn neu_rechnen(s: &mut Stand, e: &Elektro, m: &Modellstand) {
    super::rechnung::aktualisiere(&mut s.leistung, e, m).unwrap();
    let v = super::wege::verlege(e, m);
    super::laengen::aktualisiere(&mut s.wege, e, m, &v).unwrap();
    s.nachweise.rechne(e, m, &s.leistung, &s.wege).unwrap();
}
fn fall(s: &Stand) -> Nachweis<'_> {
    spannungsfall::lies(&s.nachweise.bemessung, 1).expect("Bemessung E-01")
}
pub(super) fn wert(n: &Nachweis, name: &str) -> f64 {
    n.wert(name).unwrap_or_else(|| panic!("{name} fehlt"))
}
pub(super) fn grund(n: &Nachweis, titel: &str) -> String {
    n.pruefungen()
        .into_iter()
        .find(|p| p.0 == titel)
        .unwrap_or_else(|| panic!("Prüfung {titel} fehlt"))
        .2
}
pub(super) fn setze(e: &Elektro, m: &Modellstand, liste: &[Vorgang]) -> Elektro {
    Vorgang::alle(liste, e, m).expect("Vorgänge").0
}

/// Stichleitung über 30 m und 40 m, also 50 m, an L1.
pub(super) struct Stich {
    pub p: Probe,
    pub last: u32,
    zentrale: u32,
}
impl Stich {
    pub fn neu(watt: f64) -> Self {
        let mut p = Probe::neu();
        let zentrale = p.punkt("Zentrale", (0, 1., 1., 1.));
        let last = p.punkt("Verbraucher", (0, 31., 41., 1.));
        p.strecke(zentrale, last);
        p.b.network.probe_last(last, Some(watt));
        Self { p, last, zentrale }
    }
    /// Belegte Leistung, Vorgaben und Querschnitt 2,5 mm².
    pub fn bemessen(&self) -> (Modellstand, Elektro) {
        let m = self.p.modell();
        let e = verteilen(&m, Some(self.zentrale), &[&[self.last]]);
        let mut liste = vorgaben();
        liste.extend([
            Vorgang::LeistungBelegen {
                verbraucher: vec![format!("net/{}", self.last)],
                quelle: QUELLE.into(),
                stand: "Probe 1".into(),
            },
            Vorgang::KreisGleichzeitigkeit {
                kreis: 1,
                beleg: Some(beleg(1.)),
            },
            Vorgang::VerteilerGleichzeitigkeit {
                verteiler: 1,
                beleg: Some(beleg(1.)),
            },
            Vorgang::QuerschnittSetzen {
                kreis: 1,
                beleg: Some(beleg(2.5)),
            },
            stufe(1.5, 9.),
            stufe(2.5, 16.),
            stufe(6., 30.),
            stufe(4., 22.),
        ]);
        let e = setze(&e, &m, &liste);
        (m, e)
    }
}

/// U₀² = 160000 / 3. ΔU = 100 · 2 · P · L · r / U₀².
#[test]
fn lange_stichleitung_nach_handrechnung() {
    let (m, e) = Stich::neu(2300.).bemessen();
    let s = rechne(&e, &m);
    let n = fall(&s);
    // 2300 / 230,9401 = 9,95929 A.
    assert!((wert(&n, "betriebsstrom") - 9.959_292_143_52).abs() < 1e-8);
    // 100 · 2 · 2300 · 50 · 0,0096 / 53333,33 = 4,14 %.
    nah(wert(&n, "spannungsfall"), 4.14);
    assert!((wert(&n, "spannungsfall_v") - 9.560_920_457_78).abs() < 1e-8);
    assert_eq!(n.pruefung("pruef_belastbarkeit"), Pruefung::Erfuellt);
    assert_eq!(n.pruefung("pruef_spannungsfall"), Pruefung::NichtErfuellt);
    assert!(grund(&n, "Spannungsfall").contains("4,14 % bei einer Grenze von 3,00 %"));
    // 4 mm²: 2,5875 %. 2,5 mm² scheitert nur am Spannungsfall.
    nah(wert(&n, "vorschlag"), 4.);
    assert_eq!(massgebend(wert(&n, "massgebend")), "Spannungsfall");
    let z = &n.lauf.zwischenwerte;
    nah(z["stufe/4/spannungsfall"].0, 2.5875);
    nah(z["spezifischer_widerstand_warm"].0, 0.024);
    assert_eq!(z["spezifischer_widerstand_warm"].1, "Ω·mm²/m");
}

#[test]
fn lastaenderung_verlangt_den_naechsten_querschnitt() {
    let mut stich = Stich::neu(2300.);
    let (m, e) = stich.bemessen();
    let mut s = rechne(&e, &m);
    let alt = s.nachweise.bemessung.ergebnisse[&schritt(1)]
        .gueltig()
        .unwrap()
        .clone();
    stich.p.b.network.probe_last(stich.last, Some(3450.));
    let m = stich.p.modell();
    // Der bisherige Beleg nennt 2300 W. Bis zur neuen Quelle bleibt alles offen.
    neu_rechnen(&mut s, &e, &m);
    let n = fall(&s);
    nah(wert(&n, "spannungsfall"), 6.21);
    assert_eq!(n.wert("vorschlag"), None);
    assert!(grund(&n, "Querschnittsvorschlag").contains("Belege zur Leistungssumme"));
    // Der Verstoß bleibt trotzdem sichtbar.
    assert_eq!(n.pruefung("pruef_spannungsfall"), Pruefung::NichtErfuellt);
    let e = setze(
        &e,
        &m,
        &[Vorgang::LeistungBelegen {
            verbraucher: vec![format!("net/{}", stich.last)],
            quelle: QUELLE.into(),
            stand: "Probe 2".into(),
        }],
    );
    neu_rechnen(&mut s, &e, &m);
    let n = fall(&s);
    // 4 mm²: 3,88125 %. 6 mm²: 2,5875 %.
    nah(n.lauf.zwischenwerte["stufe/4/spannungsfall"].0, 3.88125);
    nah(wert(&n, "vorschlag"), 6.);
    assert_ne!(n.lauf.eingabe_hash, alt.eingabe_hash);
    assert!(reproduziere(&alt, spannungsfall::VERFAHREN)
        .unwrap()
        .is_empty());
    s.nachweise.bemessung.pruefe().unwrap();
}

/// Drei Verbraucher auf einem Drehstromkreis, alle am Ende derselben Leitung.
fn drehstrom(lasten: [f64; 3], cos: f64, reaktanz: f64) -> f64 {
    let mut p = Probe::neu();
    let z = p.punkt("Zentrale", (0, 1., 1., 1.));
    let ende = p.punkt("Abzweig", (0, 31., 41., 1.));
    p.strecke(z, ende);
    let mut liste = vec![Vorgang::KreisSetzen {
        kreis: 1,
        name: "Prüfkreis 1".into(),
        verteiler: 1,
        phase: Some(Phase::Drehstrom),
    }];
    let mut ids = Vec::new();
    for (i, watt) in lasten.into_iter().enumerate() {
        if watt == 0. {
            continue;
        }
        // Die Stichmaße von wenigen Millimetern fallen bei der Toleranz nicht ins Gewicht.
        let id = p.punkt("Verbraucher", (0, 31., 41., 1. + 0.002 * (i + 1) as f64));
        p.strecke(ende, id);
        p.b.network.probe_last(id, Some(watt));
        // Beim Wechsel auf Drehstrom bleiben alle Verbraucher zuerst an L1.
        if i > 0 {
            liste.push(Vorgang::Zuordnen {
                verbraucher: vec![format!("net/{id}")],
                kreis: 1,
                phase: Some(Phase::ALLE[i]),
            });
        }
        ids.push(id);
    }
    let m = p.modell();
    let e = verteilen(&m, Some(z), &[ids.as_slice()]);
    liste.extend(vorgaben());
    liste.push(am_kreis(1, Kennwert::Reaktanzbelag, reaktanz));
    if cos != 1. {
        liste.push(am_kreis(1, Kennwert::Leistungsfaktor, cos));
    }
    liste.push(Vorgang::QuerschnittSetzen {
        kreis: 1,
        beleg: Some(beleg(4.)),
    });
    let e = setze(&e, &m, &liste);
    let s = rechne(&e, &m);
    let n = fall(&s);
    wert(&n, "spannungsfall")
}

/// Vergleichswerte aus einer getrennten Zeigerrechnung, siehe Bericht.
#[test]
fn drehstrom_gegen_unabhaengige_zeigerrechnung() {
    let rund = |ist: f64, soll: f64| assert!((ist - soll).abs() < 2e-3, "{ist} statt {soll}");
    // Gleiche Lasten: 100 · P · L · (r + x · tan φ) / U².
    let tan = (1_f64 - 0.81).sqrt() / 0.9;
    let soll = 100. * 9000. * 50. * (0.006 + 0.000_08 * tan) / 160_000.;
    rund(drehstrom([3000.; 3], 0.9, 0.08), soll);
    // Nur L1 belastet: wie einphasig mit Hin- und Rückleiter.
    rund(drehstrom([2300., 0., 0.], 1., 0.), 2.5875);
    // Zwei gleiche Außenleiter: 1,5 statt 2 Leiterlängen.
    rund(
        drehstrom([1000., 1000., 0.], 1., 0.),
        100. * 1.5 * 1000. * 50. * 0.006 / (160_000. / 3.),
    );
    rund(drehstrom([2000., 1000., 500.], 0.8, 0.08), 1.666_977);
}

#[test]
fn grenzwert_gilt_noch_als_eingehalten() {
    let (m, e) = Stich::neu(2300.).bemessen();
    for (grenze, soll) in [(4.14, Pruefung::Erfuellt), (4.139, Pruefung::NichtErfuellt)] {
        let e = setze(
            &e,
            &m,
            &[am_kreis(1, Kennwert::Spannungsfallgrenze, grenze)],
        );
        let s = rechne(&e, &m);
        assert_eq!(fall(&s).pruefung("pruef_spannungsfall"), soll, "{grenze}");
    }
}

#[test]
fn jeder_fehlende_kennwert_bleibt_offen_und_wird_genannt() {
    let (m, e) = Stich::neu(2300.).bemessen();
    for &kw in BEMESSUNG {
        let ohne = setze(
            &e,
            &m,
            &[Vorgang::VerteilerKennwert {
                verteiler: 1,
                kennwert: kw,
                beleg: None,
            }],
        );
        let s = rechne(&ohne, &m);
        let n = fall(&s);
        assert_eq!(n.pruefung("pruef_spannungsfall"), Pruefung::Offen, "{kw:?}");
        assert!(
            grund(&n, "Spannungsfall").contains(kw.merkmal().titel),
            "{kw:?}"
        );
        assert_eq!(n.wert("vorschlag"), None, "{kw:?}");
        if kw != Kennwert::Spannungsfallgrenze {
            assert_eq!(n.wert("spannungsfall"), None, "{kw:?}");
        }
    }
    // Ohne Phase gibt es keinen Strom, auch nicht null.
    let offen = setze(
        &e,
        &m,
        &[Vorgang::KreisSetzen {
            kreis: 1,
            name: "Prüfkreis 1".into(),
            verteiler: 1,
            phase: None,
        }],
    );
    let s = rechne(&offen, &m);
    let n = fall(&s);
    assert_eq!(n.wert("betriebsstrom"), None);
    assert!(grund(&n, "Belastbarkeit").contains("Phase"));
    // Belastbarkeit nur für andere Querschnitte eingetragen.
    let ohne = setze(
        &e,
        &m,
        &[Vorgang::BelastbarkeitSetzen {
            kreis: 1,
            querschnitt: 2.5,
            beleg: None,
        }],
    );
    let s = rechne(&ohne, &m);
    let n = fall(&s);
    assert_eq!(n.pruefung("pruef_belastbarkeit"), Pruefung::Offen);
    assert!(grund(&n, "Belastbarkeit").contains("gewählten Querschnitts"));
}

#[test]
fn keine_stufe_reicht_und_erste_stufe_reicht() {
    let (m, e) = Stich::neu(2300.).bemessen();
    let eng = setze(&e, &m, &[am_kreis(1, Kennwert::Spannungsfallgrenze, 0.5)]);
    let s = rechne(&eng, &m);
    let n = fall(&s);
    assert_eq!(n.pruefung("pruef_vorschlag"), Pruefung::NichtErfuellt);
    assert_eq!(n.wert("vorschlag"), None);
    assert!(grund(&n, "Querschnittsvorschlag").contains("Keine eingetragene Stufe"));

    // 1,5 mm² trägt nur 9 A bei 9,96 A Betriebsstrom.
    let weit = setze(&e, &m, &[am_kreis(1, Kennwert::Spannungsfallgrenze, 20.)]);
    let s = rechne(&weit, &m);
    let n = fall(&s);
    nah(wert(&n, "vorschlag"), 2.5);
    assert_eq!(massgebend(wert(&n, "massgebend")), "Belastbarkeit");
    let traegt = setze(&weit, &m, &[stufe(1.5, 12.)]);
    let s = rechne(&traegt, &m);
    let n = fall(&s);
    nah(wert(&n, "vorschlag"), 1.5);
    assert!(massgebend(wert(&n, "massgebend")).contains("kleinste"));
}

#[test]
fn vorgabe_am_verteiler_und_eigener_wert() {
    let (m, e) = Stich::neu(2300.).bemessen();
    let kw = Kennwert::Leistungsfaktor;
    assert_eq!(e.kennwert_am_kreis(1, kw).unwrap().1, "Prüfverteiler");
    let eigen = setze(&e, &m, &[am_kreis(1, kw, 0.8)]);
    let (b, wo) = eigen.kennwert_am_kreis(1, kw).unwrap();
    assert_eq!((b.wert, wo.as_str()), (0.8, "E-01"));
    // Vom vorgelagerten Verteiler übernommen.
    let oben = setze(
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
            Vorgang::VerteilerKennwert {
                verteiler: 1,
                kennwert: kw,
                beleg: None,
            },
            Vorgang::VerteilerKennwert {
                verteiler: 2,
                kennwert: kw,
                beleg: Some(beleg(0.7)),
            },
        ],
    );
    let (b, wo) = oben.kennwert_am_kreis(1, kw).unwrap();
    assert_eq!((b.wert, wo.as_str()), (0.7, "Hauptverteiler"));
    // Umbenennen hat die übrigen Vorgaben nicht verloren.
    assert_eq!(oben.verteiler[&1].bemessung.kennwerte.len(), 6);
}

#[test]
fn nur_betroffene_nachweise_veralten() {
    let (d, b) = haus();
    let m = Modellstand::lies(&d, &b);
    let mut liste = vorgaben();
    for kreis in 1..=3 {
        liste.push(Vorgang::QuerschnittSetzen {
            kreis,
            beleg: Some(beleg(1.5)),
        });
    }
    let e = setze(&referenz(&m, REIHUM), &m, &liste);
    let mut s = rechne(&e, &m);
    let wiederholt = |s: &mut Stand, e: &Elektro, m: &Modellstand| {
        super::rechnung::aktualisiere(&mut s.leistung, e, m).unwrap();
        let v = super::wege::verlege(e, m);
        super::laengen::aktualisiere(&mut s.wege, e, m, &v).unwrap();
        spannungsfall::aktualisiere(&mut s.nachweise.bemessung, e, m, &s.leistung, &s.wege).unwrap()
    };
    assert!(wiederholt(&mut s, &e, &m).is_empty());
    // Eigener Wert an einem Stromkreis.
    let e = setze(&e, &m, &[am_kreis(2, Kennwert::Leistungsfaktor, 0.9)]);
    assert_eq!(wiederholt(&mut s, &e, &m), [schritt(2)]);
    // Andere Gleichzeitigkeit ändert die Leistung nur dort.
    let e = setze(
        &e,
        &m,
        &[Vorgang::KreisGleichzeitigkeit {
            kreis: 3,
            beleg: Some(beleg(1.)),
        }],
    );
    assert_eq!(wiederholt(&mut s, &e, &m), [schritt(3)]);
    assert!(s.leistung.ergebnisse[&kreis_schritt(3)].gueltig().is_some());
    // Eine Vorgabe am Verteiler betrifft alle ohne eigenen Wert.
    let e = setze(&e, &m, &[am_verteiler(Kennwert::Leistungsfaktor, 0.95)]);
    assert_eq!(wiederholt(&mut s, &e, &m), [schritt(1), schritt(3)]);
}

#[test]
fn andere_verlegung_nimmt_die_belastbarkeit_zurueck() {
    let (m, e) = Stich::neu(2300.).bemessen();
    let art = |text: &str| Vorgang::VerlegeartSetzen {
        kreis: 1,
        angabe: Some(Angabe {
            text: text.into(),
            quelle: QUELLE.into(),
            stand: "Probe 1".into(),
        }),
    };
    // Die erste Angabe verwirft nichts.
    let e = setze(&e, &m, &[art("Prüfverlegung A")]);
    assert_eq!(e.kreise[&1].bemessung.belastbarkeit.len(), 4);
    let (neu, text) = art("Prüfverlegung B").anwenden(&e, &m).unwrap();
    assert!(neu.kreise[&1].bemessung.belastbarkeit.is_empty());
    assert!(text.contains("zurückgenommen"), "{text}");
    let s = rechne(&neu, &m);
    assert_eq!(fall(&s).pruefung("pruef_belastbarkeit"), Pruefung::Offen);
}

#[test]
fn unzulaessige_eingaben_werden_abgelehnt() {
    let (m, e) = Stich::neu(2300.).bemessen();
    for (kw, wert) in [
        (Kennwert::Leistungsfaktor, 0.),
        (Kennwert::Leistungsfaktor, 1.01),
        (Kennwert::SpezifischerWiderstand, -0.02),
        (Kennwert::Leiterspannung, f64::NAN),
        (Kennwert::Spannungsfallgrenze, f64::INFINITY),
        (Kennwert::Betriebstemperatur, 0.),
    ] {
        assert!(
            am_verteiler(kw, wert).anwenden(&e, &m).is_err(),
            "{kw:?} {wert}"
        );
    }
    // Die Spannung gehört zum Netz, nicht zum einzelnen Stromkreis.
    let f = am_kreis(1, Kennwert::Leiterspannung, 400.)
        .anwenden(&e, &m)
        .unwrap_err();
    assert!(f.contains("gehört nicht hierher"), "{f}");
    for (querschnitt, strom) in [
        (0., 10.),
        (-1., 10.),
        (4., 0.),
        (f64::NAN, 10.),
        (2001., 10.),
    ] {
        assert!(
            stufe(querschnitt, strom).anwenden(&e, &m).is_err(),
            "{querschnitt} {strom}"
        );
    }
    let ohne = Vorgang::VerteilerKennwert {
        verteiler: 1,
        kennwert: Kennwert::Leistungsfaktor,
        beleg: Some(Beleg {
            quelle: "ohne Quelle".into(),
            ..beleg(0.9)
        }),
    };
    assert!(ohne.anwenden(&e, &m).is_err());
}

/// Name im Rechenlauf, in der Datei und im Vorgang ist derselbe. Jeder
/// Kennwert steht genau einmal in der Eingabe.
#[test]
fn kennwerte_haben_einen_namen_und_eine_eingabe() {
    let mut namen = BTreeSet::new();
    for &kw in GRUPPEN.iter().flat_map(|g| g.1) {
        let name = kw.merkmal().name;
        assert_eq!(serde_json::to_string(&kw).unwrap(), format!("\"{name}\""));
        assert!(namen.insert(name), "{name} doppelt");
        assert!(kw.am_kreis() || kw.am_verteiler(), "{name}");
        assert!(crate::rechnung::EINHEITEN.contains(&kw.merkmal().einheit));
    }
    for g in Nachweise::KREIS.iter().flat_map(|g| g.iter()) {
        assert!(
            crate::rechnung::EINHEITEN.contains(&g.einheit),
            "{}",
            g.name
        );
    }
}

#[test]
fn speichern_laden_und_alte_verteilung() {
    let stich = Stich::neu(2300.);
    let (m, e) = stich.bemessen();
    let (d, mut b) = (stich.p.d.clone(), stich.p.b.clone());
    // Ohne Kennwerte bleibt die Datei in der bisherigen Form.
    b.elektro = referenz(&Modellstand::lies(&haus().0, &haus().1), REIHUM);
    let alt = serde_json::to_string(&b.elektro).unwrap();
    assert!(!alt.contains("bemessung"));
    assert_eq!(serde_json::from_str::<Elektro>(&alt).unwrap(), b.elektro);

    b.elektro = e.clone();
    let (d2, b2) = crate::detail::decode(crate::detail::encode(&d, &b).as_bytes()).unwrap();
    assert_eq!(b2.elektro, e);
    let m2 = Modellstand::lies(&d2, &b2);
    let (vorher, nachher) = (rechne(&e, &m), rechne(&b2.elektro, &m2));
    nah(
        wert(&fall(&nachher), "spannungsfall"),
        wert(&fall(&vorher), "spannungsfall"),
    );
    b.elektro
        .kreise
        .get_mut(&1)
        .unwrap()
        .bemessung
        .belastbarkeit[0]
        .strom
        .wert = 0.;
    assert!(crate::detail::decode(crate::detail::encode(&d, &b).as_bytes()).is_err());
}

#[test]
fn verzeichnis_nennt_werte_und_offene_pruefungen() {
    let (d, mut b) = haus();
    assert!(verzeichnis(&d, &b).unwrap().is_empty());
    let stich = Stich::neu(2300.);
    let (_, e) = stich.bemessen();
    b = stich.p.b.clone();
    b.elektro = e;
    let dateien = verzeichnis(&stich.p.d, &b).unwrap();
    assert_eq!(dateien.len(), 1);
    assert_eq!(dateien[0].0, "Stromkreisverzeichnis.csv");
    let csv = String::from_utf8(dateien[0].1.clone()).unwrap();
    let zeilen: Vec<Vec<&str>> = csv
        .trim_start_matches('\u{feff}')
        .lines()
        .map(|z| z.split("\";\"").collect())
        .collect();
    assert_eq!(zeilen.len(), 2);
    assert_eq!(zeilen[0].len(), zeilen[1].len());
    let feld = |kopf: &str| {
        let i = zeilen[0]
            .iter()
            .position(|t| t.trim_matches('"') == kopf)
            .unwrap_or_else(|| panic!("Spalte {kopf} fehlt"));
        zeilen[1][i].trim_matches('"')
    };
    assert_eq!(feld("Stromkreis"), "E-01");
    assert_eq!(feld("Betriebsstrom in A"), "9,959");
    assert_eq!(feld("Spannungsfall in %"), "4,140");
    assert_eq!(feld("Prüfung Spannungsfall"), "nicht erfüllt");
    assert_eq!(feld("Maßgebende Bedingung"), "Spannungsfall");
    assert_eq!(feld("Leitungstyp"), "offen");
    assert_eq!(feld("Status"), "Vorbemessung, nicht freigegeben");
}

pub(super) fn plan(c: &egui::Context) -> Plan {
    let (d, mut b) = haus();
    let m = Modellstand::lies(&d, &b);
    b.elektro = referenz(&m, REIHUM);
    let mut p = Plan::new(c);
    p.load_project(d, b, "Wohnhaus");
    p
}

#[test]
fn agent_setzt_kennwerte_mit_vorschau_und_ruecknahme() {
    let mut p = plan(&egui::Context::default());
    let vorher = p.book.elektro.clone();
    p.elektro_vorschlag(
        r#"[{"vorgang":"verteiler_kennwert","verteiler":1,"kennwert":"leistungsfaktor","beleg":{"wert":0.9,"quelle":"Synthetischer Kennwert","stand":"Probe 1"}},
            {"vorgang":"belastbarkeit_setzen","kreis":1,"querschnitt":1.5,"beleg":{"wert":12,"quelle":"Synthetischer Kennwert","stand":"Probe 1"}}]"#,
    )
    .unwrap();
    assert!(p.elektro.pending());
    assert_eq!(p.book.elektro, vorher);
    p.elektro_uebernehmen().unwrap();
    assert_eq!(p.book.elektro.kreise[&1].bemessung.belastbarkeit.len(), 1);
    p.history(false);
    assert_eq!(p.book.elektro, vorher);
    p.history(true);
    let (b, _) = p
        .book
        .elektro
        .kennwert_am_kreis(3, Kennwert::Leistungsfaktor)
        .unwrap();
    nah(b.wert, 0.9);
}

#[test]
fn kennwert_und_stufe_ueber_echte_klicks() {
    let c = egui::Context::default();
    let size = egui::vec2(1440., 900.);
    let mut p = plan(&c);
    p.open_elektro();
    klick(&c, &mut p, size, "Bemessung");
    klick(&c, &mut p, size, "Unterverteilung");
    klick(&c, &mut p, size, "Leistungsfaktor · offen");
    tippe(&c, &mut p, size, "Wert ohne Einheit", "0,9");
    tippe(
        &c,
        &mut p,
        size,
        "Quelle, z. B. Datenblatt und Position",
        QUELLE,
    );
    tippe(&c, &mut p, size, "Stand oder Ausgabe", "Probe 1");
    rollklick(&c, &mut p, size, "Ansetzen");
    let v = &p.elektro.entwurf.verteiler[&1];
    assert_eq!(
        v.bemessung.kennwerte[&Kennwert::Leistungsfaktor],
        beleg(0.9)
    );
    rolle(&c, &mut p, size, "Leistungsfaktor · 0,9");

    klick(&c, &mut p, size, "    E-01  Licht UG");
    rollklick(&c, &mut p, size, "Eingaben");
    // Den am Verteiler aufgeklappten Kennwert wieder schließen.
    rollklick(&c, &mut p, size, "Leistungsfaktor · 0,9");
    tippe(&c, &mut p, size, "Querschnitt in mm²", "1,5");
    tippe(&c, &mut p, size, "Belastbarkeit in A", "12");
    tippe(
        &c,
        &mut p,
        size,
        "Quelle, z. B. Datenblatt und Position",
        QUELLE,
    );
    tippe(&c, &mut p, size, "Stand oder Ausgabe", "Probe 1");
    rollklick(&c, &mut p, size, "Stufe eintragen");
    let k = &p.elektro.entwurf.kreise[&1];
    assert_eq!(k.bemessung.belastbarkeit.len(), 1);
    assert_eq!(k.bemessung.belastbarkeit[0].strom, beleg(12.));
}

#[test]
fn sprung_zum_ende_des_laengsten_wegs() {
    let c = egui::Context::default();
    let size = egui::vec2(1440., 900.);
    let mut p = plan(&c);
    let m = Modellstand::lies(&p.doc, &p.book);
    p.open_elektro();
    klick(&c, &mut p, size, "Bemessung");
    klick(&c, &mut p, size, "    E-03  Licht OG");
    klick(&c, &mut p, size, "Im Grundriss zeigen");
    assert!(!p.elektro.open);
    // Der längste Ast der Handliste aus ELT-05 misst im OG 6,454 m und endet
    // an der Leuchte bei (1,80 | 6,375).
    let (_, v) = m
        .verbraucher
        .iter()
        .find(|(_, v)| v.ziel == Ziel::Bauteil(2, p.sel.unwrap()))
        .expect("gewählte Leuchte");
    let ende = &m.netz.punkte[&v.netzpunkt.unwrap()];
    assert!((ende.ort.x - 1.8).abs() < 1e-6 && (ende.ort.y.abs() - 6.375).abs() < 1e-6);
    assert_eq!(p.book.index(), 2);
}

#[test]
fn bemessung_passt_in_die_fenstergroessen() {
    for size in [
        egui::vec2(1440., 900.),
        egui::vec2(1280., 720.),
        egui::vec2(1024., 620.),
        egui::vec2(720., 640.),
    ] {
        let c = egui::Context::default();
        let mut p = plan(&c);
        p.open_elektro();
        klick(&c, &mut p, size, "Bemessung");
        for text in [
            "Verbraucher und Verteilung",
            "Verteilung",
            "Leitungen",
            "Bemessung",
            "Verbraucher",
            "Verteiler und Stromkreis",
            "    E-01  Licht UG",
            "Prüfungen",
        ] {
            assert!(
                ort(&c, &mut p, size, text).is_some(),
                "{text} sichtbar bei {size:?}"
            );
        }
        if size.x > 800. {
            klick(&c, &mut p, size, "    E-01  Licht UG");
            for text in ["Nachweise", "Eingaben", "Schließen"] {
                assert!(
                    ort(&c, &mut p, size, text).is_some(),
                    "{text} sichtbar bei {size:?}"
                );
            }
        }
    }
}
