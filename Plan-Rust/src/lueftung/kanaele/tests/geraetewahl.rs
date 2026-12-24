//! LUE-06 · Anforderung, Betriebspunkt und spezifische Ventilatorleistung.
//! Alle Kennlinien sind frei erfunden und gehören zu keinem Produkt.
use super::bedienung::Tisch;
use super::*;
use crate::lueftung::kanaele::fenster::Reiter;
use crate::lueftung::kanaele::geraet::{bei, schnitte};
use crate::lueftung::kanaele::geraetbild::{punkte_lesen, teilung};
use crate::rechnung::Zustand;

pub(super) fn verlust(druck: f64, menge: f64) -> Kanalauftrag {
    Kanalauftrag::Zusatzverlust {
        strang: "zu-1".into(),
        nummer: None,
        name: "Filter und Außenluft".into(),
        druck,
        menge,
        quelle: Some(quelle()),
    }
}
fn punkte(liste: &[(f64, f64, Option<f64>)]) -> Vec<Kennpunkt> {
    liste
        .iter()
        .map(|(menge, druck, leistung)| Kennpunkt {
            menge: *menge,
            druck: *druck,
            leistung: *leistung,
        })
        .collect()
}
pub(super) fn kennlinie(liste: &[(f64, f64, Option<f64>)]) -> Kanalauftrag {
    Kanalauftrag::Kennlinie {
        strang: "zu-1".into(),
        geraet: "Prüfgerät, Stufe 3".into(),
        dichte: 1.2,
        punkte: punkte(liste),
        quelle: Some(quelle()),
    }
}
const LINIE: [(f64, f64, Option<f64>); 4] = [
    (0., 130., None),
    (120., 110., Some(14.)),
    (360., 50., Some(22.)),
    (420., 20., Some(23.)),
];
/// Referenzstrang aus LUE-04 mit 28,44 Pa bei 180 m³/h, dazu 16,56 Pa
/// außerhalb des Leitungsnetzes. Gefordert sind also 45 Pa.
fn mit_geraet(linie: &[(f64, f64, Option<f64>)]) -> Fall {
    let mut f = referenz();
    f.weiter(&[verlust(16.56, 180.), kennlinie(linie)]);
    f
}
fn hat(f: &Fall, offen: bool, text: &str) -> bool {
    let alle = &f.w.geraet.befunde;
    alle.iter()
        .any(|b| b.offen == offen && b.text.contains(text))
}

/// Handrechnung:
///
/// - Nutzleistung: 180 / 3600 · 45 = 2,25 W.
/// - Anlage: 45 · (Q / 180)² = Q² / 720. Bei 240 m³/h sind das 80 Pa.
/// - Gerät zwischen 120 und 360 m³/h: 110 − 0,25 · (Q − 120). Bei 240 m³/h
///   ebenfalls 80 Pa. Dort liegt der Betriebspunkt.
/// - Bei 180 m³/h liefert das Gerät 95 Pa, die Reserve beträgt 50 Pa.
/// - Leistungsaufnahme bei 240 m³/h: 18 W, geteilt durch 1/15 m³/s sind das
///   270 W/(m³/s). Wirkungsgrad 80 / 15 / 18 = 29,63 %.
#[test]
fn betriebspunkt_mit_handrechnung() {
    let f = mit_geraet(&LINIE);
    let g = &f.w.geraet;
    nah(g.menge, 180.);
    nah(g.druck, 45.);
    nah(g.nutz, 2.25);
    let [q, dp] = g.betrieb.unwrap();
    nah(Some(q), 240.);
    nah(Some(dp), 80.);
    nah(g.druck_bei_soll, 95.);
    nah(g.reserve, 50.);
    assert_eq!(g.erfuellt, Some(true));
    nah(g.leistung, 18.);
    nah(g.sfp, 270.);
    nah(g.wirkungsgrad, 80. / 15. / 18. * 100.);
    assert!(hat(
        &f,
        false,
        "Ungeregelt fördert das Gerät 240,0 statt 180,0 m³/h"
    ));
    assert!(g.befunde.iter().all(|b| !b.offen), "{:?}", g.befunde);

    let l = f.stand.ergebnisse["ventilator"].gueltig().unwrap();
    assert_eq!(l.werte["sfp"].1, "W/(m³/s)");
    let l = f.stand.ergebnisse["anforderung"].gueltig().unwrap();
    nah(Some(l.zwischenwerte["ausserhalb"].0), 16.56);
    assert!(l.eingaben["anlage/zusatz/z1/druck"]
        .herkunft
        .stand
        .contains("Beispieldatenblatt · Index A"));
    let text = f.w.text();
    assert!(
        text.contains("Betriebspunkt\t240,0 m³/h\t80,00 Pa"),
        "{text}"
    );
    f.stand.pruefe().unwrap();
    for l in &f.stand.archiv {
        assert!(reproduziere(l, VERFAHREN).unwrap().is_empty());
    }
}

/// Grenzpunkt: Das Gerät liefert bei der geforderten Menge genau den
/// geforderten Druck. Darunter ist die Anforderung nicht erfüllt.
#[test]
fn grenzpunkt_und_zu_schwaches_geraet() {
    // 90 − 0,25 · 180 = 45 Pa.
    let f = mit_geraet(&[(0., 90., None), (360., 0., None)]);
    let g = &f.w.geraet;
    assert!((g.betrieb.unwrap()[0] - 180.).abs() < 1e-9);
    assert!(g.reserve.unwrap().abs() < 1e-9);
    assert_eq!(g.erfuellt, Some(true));
    // Ohne Leistungsangabe bleibt nur die Ventilatorleistung offen.
    assert_eq!(g.sfp, None);
    assert!(hat(&f, true, "keine Leistungsaufnahme"));

    // 40 − Q / 6 trifft Q² / 720 bei 120 m³/h und 20 Pa. Bei 180 m³/h
    // liefert das Gerät 10 Pa, es fehlen 35 Pa.
    let f = mit_geraet(&[(0., 40., Some(5.)), (240., 0., Some(9.))]);
    let g = &f.w.geraet;
    let [q, dp] = g.betrieb.unwrap();
    assert!((q - 120.).abs() < 1e-9 && (dp - 20.).abs() < 1e-9);
    nah(g.reserve, -35.);
    assert_eq!(g.erfuellt, Some(false));
    assert!(hat(&f, true, "Das Gerät erreicht 120,0 statt 180,0 m³/h"));
}

/// Außerhalb der belegten Punkte wird nichts verlängert. Mehrere
/// Schnittpunkte ergeben keinen Betriebspunkt.
#[test]
fn unklare_kennlinien_liefern_keinen_betriebspunkt() {
    for (linie, text) in [
        // Bei 200 m³/h braucht die Anlage 55,6 Pa, das Gerät liefert 150.
        (
            vec![(100., 200., None), (200., 150., None)],
            "liegt über 200,0 m³/h, dem letzten belegten Punkt",
        ),
        (
            vec![(240., 60., None), (300., 40., None)],
            "Schon bei 240,0 m³/h",
        ),
        // Unter, über und wieder unter der Anlagenkennlinie.
        (
            vec![
                (0., 10., None),
                (60., 4., None),
                (120., 30., None),
                (240., 60., None),
            ],
            "schneiden sich mehrfach",
        ),
    ] {
        let f = mit_geraet(&linie);
        let g = &f.w.geraet;
        assert!(hat(&f, true, text), "{:?}", g.befunde);
        assert_eq!((g.betrieb, g.erfuellt, g.sfp), (None, None, None));
        nah(g.druck, 45.);
    }
}

#[test]
fn fehlende_angaben_bleiben_offen() {
    // Ohne weitere Verluste und Kennlinie.
    let mut f = referenz();
    assert_eq!(f.w.geraet.druck, None);
    assert!(hat(&f, true, "Verluste außerhalb des Leitungsnetzes"));
    assert!(hat(&f, true, "Die Gerätekennlinie fehlt"));
    // Die Befunde zum Gerät stören die Ansicht der Teilstrecken nicht.
    assert!(!f.w.befunde.iter().any(|b| b.offen));

    // Belegte 0 Pa genügen.
    f.weiter(&[verlust(0., 180.)]);
    nah(f.w.geraet.druck, 28.44);

    // Der Verlust gilt nur für seine Luftmenge.
    let mut f = referenz();
    f.weiter(&[verlust(10., 170.)]);
    assert_eq!(f.w.geraet.druck, None);
    assert!(hat(
        &f,
        true,
        "„Filter und Außenluft“ ist für 170,0 m³/h belegt, das Gerät fördert 180,0 m³/h"
    ));

    // Kennlinie ohne Quelle oder für eine andere Luftdichte.
    for (quelle, dichte, text) in [
        (None, 1.2, "Quelle zu Gerätekennlinie"),
        (
            Some(quelle()),
            1.15,
            "gilt für 1,15 kg/m³, der Strang rechnet mit 1,2 kg/m³",
        ),
    ] {
        let mut f = mit_geraet(&LINIE);
        f.weiter(&[Kanalauftrag::Kennlinie {
            strang: "zu-1".into(),
            geraet: "Prüfgerät".into(),
            dichte,
            punkte: punkte(&LINIE),
            quelle,
        }]);
        assert!(hat(&f, true, text), "{:?}", f.w.geraet.befunde);
        assert_eq!(f.w.geraet.betrieb, None);
    }

    // Ein offener Weg sperrt schon die Anforderung.
    let mut f = mit_geraet(&LINIE);
    f.weiter(&[Kanalauftrag::StreckeLeeren { strecke: 7 }]);
    assert_eq!((f.w.geraet.druck, f.w.geraet.betrieb), (None, None));
    assert!(hat(&f, true, "Der ungünstigste Weg ist offen"));
}

/// Unabhängige Gegenrechnung: Intervallhalbierung auf fallenden Kennlinien
/// mit drei bis acht Punkten.
#[test]
fn schnittpunkt_stimmt_mit_intervallhalbierung() {
    let mut z = Zahl(20_261_224);
    for _ in 0..60 {
        let anzahl = 3 + z.bis(6);
        let (mut q, mut p) = (0., z.von_bis(80., 400.));
        let mut linie = vec![(q, p, None)];
        for _ in 1..anzahl {
            q += z.von_bis(20., 150.);
            p = (p - z.von_bis(1., 90.)).max(0.);
            linie.push((q, p, None));
        }
        linie.push((q + 50., 0., None));
        let linie = punkte(&linie);
        let r = z.von_bis(1e-4, 1e-2);
        let abstand = |q: f64| bei(&linie, q, |p| Some(p.druck)).unwrap() - r * q * q;
        let (mut unten, mut oben) = (0., q + 50.);
        for _ in 0..200 {
            let m = (unten + oben) / 2.;
            if abstand(m) > 0. {
                unten = m;
            } else {
                oben = m;
            }
        }
        let ist = schnitte(&linie, r);
        assert_eq!(ist.len(), 1, "{ist:?}");
        assert!((ist[0] - unten).abs() < 1e-6, "{} statt {unten}", ist[0]);
    }
}

/// Eine längere Strecke macht Anforderung und Betriebspunkt veraltet.
#[test]
fn modellaenderung_macht_das_geraet_veraltet() {
    let mut f = mit_geraet(&LINIE);
    f.lage.netze[0].strecken.get_mut(&6).unwrap().laenge = 8.;
    let netz = f.lage.netz("zu-1").unwrap();
    let modell = aufbau(&f.lage, netz, &f.l).modell;
    f.stand.uebernehme(modell).unwrap();
    for s in ["anforderung", "betriebspunkt", "ventilator"] {
        let zustand = f.stand.zustand(s).unwrap();
        assert!(matches!(zustand, Zustand::Veraltet { .. }), "{s}");
    }
    assert_eq!(f.stand.wert("ventilator.sfp"), None);
    f.rechne();
    // 0,6 Pa/m auf 4 m zusätzlich.
    nah(f.w.geraet.druck, 47.4);
    assert!(f.w.geraet.betrieb.unwrap()[0] < 240.);
}

#[test]
fn geraet_ueber_agent_felder_und_alte_projekte() {
    let f = mit_geraet(&LINIE);
    for a in [
        verlust(16.56, 180.),
        kennlinie(&LINIE),
        Kanalauftrag::ZusatzverlustEntfernen {
            strang: "zu-1".into(),
            nummer: 1,
        },
        Kanalauftrag::KennlinieEntfernen {
            strang: "zu-1".into(),
        },
        Kanalauftrag::StrangLeeren {
            strang: "zu-1".into(),
        },
    ] {
        let text = serde_json::to_string(&a).unwrap();
        assert_eq!(Kanalauftrag::aus_json(&text).unwrap(), a);
        anwenden(&[a], &f.lage, &f.l).unwrap();
    }
    let json = r#"{"auftrag":"kennlinie","strang":"zu-1","geraet":"Prüfgerät","dichte":1.2,"punkte":[{"menge":0,"druck":90},{"menge":360,"druck":0,"leistung":20}]}"#;
    assert!(Kanalauftrag::aus_json(json).is_ok());

    // Felder: laden und unverändert wieder abgeben.
    let mut felder = Felder::default();
    felder.geraet_laden(f.l.kanaele.anlagen.get("zu-1"));
    (felder.titel, felder.stand) = ("Beispieldatenblatt".into(), "Index A".into());
    assert_eq!(felder.kennlinie("zu-1").unwrap(), kennlinie(&LINIE));
    assert_eq!(
        punkte_lesen(" 0; 90,5 \n\n360;0;20\n").unwrap(),
        punkte(&[(0., 90.5, None), (360., 0., Some(20.))])
    );
    assert!(punkte_lesen("0; 90\n360").unwrap_err().contains("Zeile 2"));
    assert!(punkte_lesen("0; 90; 1; 2").is_err());
    assert!(punkte_lesen("1.200; 90").unwrap_err().contains("Komma"));

    let fehler = |a: Kanalauftrag| anwenden(&[a], &f.lage, &f.l).unwrap_err();
    assert!(fehler(kennlinie(&LINIE[..1])).contains("Zwischen 2 und 50"));
    let rueckwaerts = [LINIE[1], LINIE[0]];
    assert!(fehler(kennlinie(&rueckwaerts)).contains("steigender Luftmenge"));
    assert!(fehler(verlust(-1., 180.)).contains("Druckverlust"));

    // Leeren entfernt auch den Eintrag. Alte Stände bekommen kein neues Feld.
    let (neu, _) = anwenden(
        &[
            Kanalauftrag::ZusatzverlustEntfernen {
                strang: "zu-1".into(),
                nummer: 1,
            },
            Kanalauftrag::KennlinieEntfernen {
                strang: "zu-1".into(),
            },
        ],
        &f.lage,
        &f.l,
    )
    .unwrap();
    assert!(neu.kanaele.anlagen.is_empty());
    let text = serde_json::to_string(&referenz().l).unwrap();
    assert!(!text.contains("anlagen"));
    let text = serde_json::to_string(&f.l).unwrap();
    assert_eq!(serde_json::from_str::<Lueftung>(&text).unwrap(), f.l);

    // Angaben eines gelöschten Strangs lassen sich entfernen.
    let mut f = f;
    f.lage.netze.clear();
    let leeren = Kanalauftrag::StrangLeeren {
        strang: "zu-1".into(),
    };
    let (neu, _) = anwenden(&[leeren.clone()], &f.lage, &f.l).unwrap();
    assert!(neu.kanaele.dichten.is_empty() && neu.kanaele.anlagen.is_empty());
    assert!(anwenden(&[leeren], &f.lage, &neu).is_err());
}

#[test]
fn achsen_haben_runde_teilung() {
    assert_eq!(teilung(6.), 1.);
    assert_eq!(teilung(441.), 100.);
    assert_eq!(teilung(143.), 50.);
    assert!((teilung(0.9) - 0.2).abs() < 1e-12);
}

/// Verlust und Kennlinie im Fenster eintragen und übernehmen.
#[test]
fn geraet_im_fenster_eintragen() {
    let mut t = Tisch::neu();
    t.klick("Gerät");
    assert_eq!(t.p.luft.kanaele.reiter, Reiter::Geraet);
    t.fuelle("Bezeichnung", "Filter");
    t.fuelle("Druckverlust Pa", "20");
    t.fuelle("Luft m³/h", "80");
    t.klick("Verlust vormerken");
    let f = &t.p.luft.kanaele;
    assert_eq!(f.entwurf.len(), 1, "{:?}", f.felder.fehler);
    assert!(t.p.book.lueftung.kanaele.anlagen.is_empty(), "nur Vorschau");

    // Ohne Quelle bleibt das Ergebnis offen, mit Quelle steht es fest.
    t.p.luft.kanaele.entwurf.clear();
    let menge = 80.;
    t.p.kanal_vormerken(vec![
        verlust(20., menge),
        kennlinie(&[(0., 300., Some(20.)), (400., 0., Some(60.))]),
    ])
    .unwrap();
    assert!(!t.suche("Betriebspunkt").is_empty(), "Marke im Diagramm");
    t.p.kanal_uebernehmen().unwrap();
    t.orte("Gerät");
    let bild = t.p.luft.kanaele.bild.clone().unwrap();
    let g = &bild.werte.as_ref().unwrap().geraet;
    assert_eq!(g.erfuellt, Some(true));
    assert!(g.sfp.is_some());
    t.p.history(false);
    assert!(t.p.book.lueftung.kanaele.anlagen.is_empty());
}
