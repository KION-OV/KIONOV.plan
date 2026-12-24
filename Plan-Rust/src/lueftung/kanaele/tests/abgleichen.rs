//! LUE-07 · Druckverlust am Auslass, Drosselorgane und Abgleich. Alle
//! Bauteile sind frei erfunden und gehören zu keinem Produkt.
use super::bedienung::Tisch;
use super::*;
use crate::lueftung::kanaele::auswertung::Abgleichzeile;
use crate::lueftung::kanaele::fenster::{Reiter, Wahl};
use crate::rechnung::Zustand;

fn auslassverlust(punkt: u32, druck: f64, menge: f64) -> Kanalauftrag {
    Kanalauftrag::Auslassverlust {
        punkt,
        name: "Gitter".into(),
        druck,
        menge,
        quelle: Some(quelle()),
    }
}
fn drossel(punkt: u32, offen: f64, voll: f64, menge: f64, gewaehlt: Option<f64>) -> Kanalauftrag {
    Kanalauftrag::Drossel {
        punkt,
        name: "Klappe".into(),
        offen,
        voll,
        menge,
        gewaehlt,
        quelle: Some(quelle()),
    }
}
fn abweichung(wert: f64) -> Kanalauftrag {
    Kanalauftrag::Abweichung {
        strang: "zu-1".into(),
        wert: Some(wert),
        quelle: Some(quelle()),
    }
}
/// Abzweig mit zwei Auslässen. Alle Strecken rechnen mit einer Reibungszahl
/// und gelten damit für jede Luftmenge.
fn abgleichstrang() -> Fall {
    Fall::neu(
        lage(referenznetz(), &[("Arbeiten", 6., 4.), ("Gäste", 9., 0.)]),
        luft(&[("Arbeiten", 72.), ("Gäste", 108.)]),
        &[
            dichte(1.2),
            eckig(5, 250., 100.),
            reibungszahl(5, 0.03),
            teil(5, 2, "Bogen", 0.3, None, None),
            eckig(6, 100., 100.),
            reibungszahl(6, 0.025),
            teil(6, 1, "Abzweig", 1., None, Some(2)),
            eckig(7, 150., 100.),
            reibungszahl(7, 0.024),
            teil(7, 1, "Durchgang", 0.5, None, Some(2)),
            auslassverlust(3, 10., 72.),
            drossel(3, 1., 30., 72., None),
            auslassverlust(4, 6., 108.),
            drossel(4, 2., 50., 108., None),
        ],
    )
}
fn zeile(f: &Fall, id: u32) -> &Abgleichzeile {
    let alle = &f.w.abgleich.zeilen;
    alle.iter().find(|z| z.id == id).unwrap()
}
fn hat(f: &Fall, offen: bool, text: &str) -> bool {
    let alle = &f.w.abgleich.befunde;
    alle.iter()
        .any(|b| b.offen == offen && b.text.contains(text))
}

/// Handrechnung, überall 2 m/s und 2,4 Pa Staudruck:
///
/// - 5: dh = 1/7 m, 0,03 · 7 · 2,4 = 0,504 Pa/m auf 6 m = 3,024 Pa. Bögen
///   1,44 Pa. Summe 4,464 Pa.
/// - 6: dh = 0,1 m, 0,6 Pa/m auf 4 m = 2,4 Pa. Abzweig 2,4 Pa. Summe 4,8 Pa.
/// - 7: dh = 0,12 m, 0,48 Pa/m auf 3 m = 1,44 Pa. Durchgang 1,2 Pa. Summe
///   2,64 Pa.
/// - Weg 3: 4,464 + 4,8 + 10 + 1 = 20,264 Pa, der ungünstigste.
/// - Weg 4: 4,464 + 2,64 + 6 + 2 = 15,104 Pa.
/// - Auslass 4 muss 20,264 − 15,104 = 5,16 Pa zusätzlich abbauen. Mit den
///   2 Pa des offenen Organs steht die Klappe auf 7,16 Pa.
#[test]
fn abgleich_mit_handrechnung() {
    let mut f = abgleichstrang();
    nah(f.w.netz.druck, 20.264);
    assert_eq!(f.w.netz.punkt, Some(3));
    let z = zeile(&f, 3);
    nah(z.weg, 20.264);
    nah(z.bauteil, 10.);
    // Auf dem ungünstigsten Weg bleibt die Klappe offen.
    nah(z.noetig, 1.);
    nah(z.rest, 0.);
    let z = zeile(&f, 4);
    nah(z.weg, 15.104);
    nah(z.noetig, 7.16);
    nah(z.eingestellt, 7.16);
    nah(z.rest, 0.);
    assert_eq!(z.bereich, Some([2., 50.]));
    assert_eq!(
        (z.abgleichbar, z.eingehalten, z.offen.as_deref()),
        (Some(true), None, None)
    );
    assert!(hat(&f, false, "gezeigt, aber nicht bewertet"));

    let l = f.stand.ergebnisse["abgleich_p4"].gueltig().unwrap();
    nah(l.wert("ueberschuss"), 5.16);
    let l = f.stand.ergebnisse["drossel_p4"].gueltig().unwrap();
    let e = &l.eingaben["auslassteil/p4/drossel/voll"];
    assert!(e.herkunft.stand.contains("Beispieldatenblatt · Index A"));
    let text = f.w.text();
    assert!(text.contains("Nötige Drosselung Pa") && text.contains("7,16"));
    // Der Verlust am Auslass ist erfasst, der frühere Hinweis entfällt.
    assert!(!f.befund(false, "Kein Einzelwiderstand am Auslass"));

    // Feste Stellungen mit einer zulässigen Abweichung von 2,5 Pa.
    f.weiter(&[abweichung(2.5), drossel(4, 2., 50., 108., Some(5.))]);
    let z = zeile(&f, 4);
    nah(z.rest, 2.16);
    assert_eq!((z.eingehalten, z.offen.as_deref()), (Some(true), None));
    assert!(
        f.w.abgleich.befunde.is_empty(),
        "{:?}",
        f.w.abgleich.befunde
    );
    f.weiter(&[drossel(4, 2., 50., 108., Some(10.))]);
    let z = zeile(&f, 4);
    nah(z.rest, -2.84);
    assert_eq!((z.abgleichbar, z.eingehalten), (Some(true), Some(false)));
    assert!(hat(&f, true, "Um 2,84 Pa zu stark gedrosselt"));
    f.weiter(&[drossel(4, 2., 50., 108., Some(3.))]);
    assert!(hat(&f, true, "Zu wenig gedrosselt, es fehlen 4,16 Pa"));

    f.stand.pruefe().unwrap();
    for l in &f.stand.archiv {
        assert!(reproduziere(l, VERFAHREN).unwrap().is_empty());
    }
}

/// Abnahme: Doppelte Luftmenge am Auslass 3 wirkt über die gemeinsame Strecke
/// auf den Zweig 4.
///
/// - Hinter dem Abzweig zu 3 vervierfachen sich alle Verluste: Strecke
///   19,2 Pa, Gitter 40 Pa, offene Klappe 4 Pa.
/// - Strecke 5 führt 252 statt 180 m³/h: 4,464 · 1,96 = 8,74944 Pa.
/// - Weg 3: 71,94944 Pa. Weg 4: 8,74944 + 10,64 = 19,38944 Pa.
/// - Klappe 4: 52,56 + 2 = 54,56 Pa. Sie schafft höchstens 50 Pa, es bleiben
///   4,56 Pa.
#[test]
fn aenderung_eines_auslasses_wirkt_auf_den_anderen_zweig() {
    let mut f = abgleichstrang();
    let raum = f.l.raeume.get_mut("Arbeiten").unwrap();
    raum.zuluft.as_mut().unwrap().wert = 144.;
    let netz = f.lage.netz("zu-1").unwrap();
    let modell = aufbau(&f.lage, netz, &f.l).modell;
    f.stand.uebernehme(modell).unwrap();
    for s in ["bauteil_p3", "weg_p4", "abgleich_p3", "abgleich_p4"] {
        let zustand = f.stand.zustand(s).unwrap();
        assert!(matches!(zustand, Zustand::Veraltet { .. }), "{s}");
    }
    // Das Bauteil am unveränderten Auslass gilt weiter.
    assert_eq!(f.stand.zustand("bauteil_p4"), Some(&Zustand::Gueltig));

    f.rechne();
    nah(f.w.netz.druck, 71.949_44);
    let z = zeile(&f, 4);
    nah(z.weg, 19.389_44);
    nah(z.noetig, 54.56);
    nah(z.eingestellt, 50.);
    nah(z.rest, 4.56);
    assert_eq!(z.abgleichbar, Some(false));
    assert_eq!(z.offen.as_deref(), Some("nicht abgleichbar"));
    assert!(hat(
        &f,
        true,
        "Nötig sind 54,56 Pa, das Drosselorgan baut höchstens 50,00 Pa ab"
    ));
    assert!(hat(&f, false, "ist für 72,0 m³/h belegt"));

    // Mit 5 Pa zulässiger Abweichung genügt die geschlossene Klappe.
    f.weiter(&[abweichung(5.)]);
    let z = zeile(&f, 4);
    assert_eq!((z.abgleichbar, z.eingehalten), (Some(true), Some(true)));
}

/// Ohne Drosselorgan ist nur der ungünstigste Weg abgeglichen.
#[test]
fn ohne_drosselorgan_nicht_abgleichbar() {
    // 28,44 und 6,84 Pa aus LUE-04.
    let f = referenz();
    nah(zeile(&f, 3).rest, 0.);
    assert_eq!(zeile(&f, 3).abgleichbar, Some(true));
    let z = zeile(&f, 4);
    nah(z.rest, 21.6);
    assert_eq!((z.abgleichbar, z.bereich), (Some(false), None));
    assert!(hat(
        &f,
        true,
        "Abzubauen sind 21,60 Pa, ein Drosselorgan fehlt"
    ));
}

#[test]
fn fehlende_und_doppelte_angaben_bleiben_offen() {
    // Das Gitter steht schon als Einzelwiderstand an Punkt 3.
    let mut f = referenz();
    f.weiter(&[auslassverlust(3, 10., 72.)]);
    assert!(f.befund(true, "doppelt erfasst"));
    assert_eq!((f.w.netz.druck, zeile(&f, 4).rest), (None, None));
    assert!(hat(&f, true, "Der ungünstigste Weg ist offen"));
    f.weiter(&[Kanalauftrag::AuslassverlustEntfernen { punkt: 3 }]);
    nah(f.w.netz.druck, 28.44);

    // Ohne Quelle sperrt die Angabe den Weg.
    f.weiter(&[Kanalauftrag::Drossel {
        punkt: 4,
        name: "Klappe".into(),
        offen: 1.,
        voll: 30.,
        menge: 108.,
        gewaehlt: None,
        quelle: None,
    }]);
    assert!(f.befund(true, "Quelle zu Drosselorgan"));
    assert_eq!(zeile(&f, 4).noetig, None);
    assert!(zeile(&f, 4).offen.is_some());

    // Eine Abweichung ohne Quelle sperrt die Bewertung.
    let mut f = abgleichstrang();
    f.weiter(&[Kanalauftrag::Abweichung {
        strang: "zu-1".into(),
        wert: Some(2.),
        quelle: None,
    }]);
    assert!(hat(&f, true, "Quelle zu Abweichung"));
    assert_eq!(zeile(&f, 4).rest, None);

    // Ein Auslass ohne Luft gehört nicht zum Abgleich und ist kein Mangel.
    let mut f = abgleichstrang();
    let raum = f.l.raeume.get_mut("Gäste").unwrap();
    raum.zuluft.as_mut().unwrap().wert = 0.;
    f.rechne();
    assert_eq!(zeile(&f, 4).offen.as_deref(), Some("ohne Luft"));
    assert!(f.w.abgleich.befunde.iter().all(|b| !b.offen));

    // Ein Ring liefert keinen Abgleich, aber auch keine leere Zeile.
    let mut f = abgleichstrang();
    let ring = Strecke {
        von: 3,
        nach: 4,
        laenge: 5.,
        aussen: [400., 400.],
    };
    f.lage.netze[0].strecken.insert(8, ring);
    f.rechne();
    assert_eq!(zeile(&f, 4).rest, None);
    assert!(zeile(&f, 4).offen.is_some());
}

/// Unabhängige Gegenrechnung an Sternen mit zwei bis sechs Auslässen. Nach dem
/// Abgleich haben alle Wege denselben Druckverlust, außer eine Klappe ist
/// ganz geschlossen und reicht nicht.
#[test]
fn nach_dem_abgleich_sind_alle_wege_gleich() {
    let mut z = Zahl(20_261_225);
    let (mut gut, mut schlecht) = (0, 0);
    for _ in 0..24 {
        let anzahl = 2 + z.bis(5) as u32;
        let mut punkte = vec![(1_u32, Geraet, 0., 0.)];
        let mut strecken = Vec::new();
        let mut auftraege = vec![dichte(1.2)];
        let mut raeume = Vec::new();
        for i in 0..anzahl {
            let (p, s, y) = (10 + i, 100 + i, 5. * f64::from(i));
            let menge = 10. * (1 + z.bis(20)) as f64;
            punkte.push((p, Auslass, 6., y));
            strecken.push((s, 1, p, z.von_bis(1., 12.)));
            raeume.push((format!("Raum{i}"), y, menge));
            auftraege.push(rund(s, z.von_bis(100., 200.), None));
            auftraege.push(reibungszahl(s, z.von_bis(0.015, 0.04)));
            auftraege.push(teil(s, 1, "Abgang", z.von_bis(0., 2.), None, None));
            let offen = z.von_bis(0., 5.);
            let voll = offen + z.von_bis(0., 60.);
            auftraege.push(drossel(p, offen, voll, menge, None));
        }
        let orte: Vec<(&str, f64, f64)> = raeume
            .iter()
            .map(|(n, y, _)| (n.as_str(), 6., *y))
            .collect();
        let mengen: Vec<(&str, f64)> = raeume.iter().map(|(n, _, q)| (n.as_str(), *q)).collect();
        let f = Fall::neu(
            lage(netz(&punkte, &strecken), &orte),
            luft(&mengen),
            &auftraege,
        );
        let ziel = f.w.netz.druck.unwrap();
        for a in &f.w.abgleich.zeilen {
            let [offen, voll] = a.bereich.unwrap();
            let stellung = a.eingestellt.unwrap();
            assert!(stellung >= offen && stellung <= voll);
            let danach = a.weg.unwrap() - offen + stellung;
            if a.abgleichbar.unwrap() {
                gut += 1;
                assert!((danach - ziel).abs() < 0.0051, "{danach} statt {ziel}");
            } else {
                schlecht += 1;
                assert_eq!(stellung, voll);
                assert!((ziel - danach - a.rest.unwrap()).abs() < 1e-9);
            }
        }
    }
    assert!(gut > 20 && schlecht > 0, "{gut} und {schlecht}");
}

#[test]
fn abgleich_ueber_agent_felder_und_alte_projekte() {
    let mut f = abgleichstrang();
    f.weiter(&[abweichung(3.)]);
    for a in [
        auslassverlust(4, 6., 108.),
        drossel(4, 2., 50., 108., Some(5.)),
        abweichung(3.),
        Kanalauftrag::Abweichung {
            strang: "zu-1".into(),
            wert: None,
            quelle: None,
        },
        Kanalauftrag::AuslassverlustEntfernen { punkt: 4 },
        Kanalauftrag::DrosselEntfernen { punkt: 4 },
    ] {
        let text = serde_json::to_string(&a).unwrap();
        assert_eq!(Kanalauftrag::aus_json(&text).unwrap(), a);
        anwenden(&[a], &f.lage, &f.l).unwrap();
    }
    let json = r#"{"auftrag":"drossel","punkt":4,"name":"Klappe","offen":2,"voll":50,"menge":108}"#;
    assert!(Kanalauftrag::aus_json(json).is_ok());

    // Felder laden und unverändert wieder abgeben.
    let mut felder = Felder::default();
    felder.auslass_laden(4, &f.l.kanaele);
    assert_eq!(felder.titel, "Beispieldatenblatt");
    assert_eq!(
        felder.auslassverlust(4).unwrap(),
        auslassverlust(4, 6., 108.)
    );
    assert_eq!(
        felder.drosselorgan(4).unwrap(),
        drossel(4, 2., 50., 108., None)
    );

    let fehler = |a: Kanalauftrag| anwenden(&[a], &f.lage, &f.l).unwrap_err();
    assert!(fehler(drossel(4, 5., 4., 108., None)).contains("mindestens so groß"));
    assert!(fehler(drossel(4, 2., 50., 108., Some(51.))).contains("zwischen 2 und 50 Pa"));
    assert!(fehler(drossel(4, 2., 50., 0., None)).contains("über 0 m³/h"));
    assert!(fehler(auslassverlust(2, 6., 108.)).contains("kein Zu- oder Abluftauslass"));
    assert!(fehler(abweichung(-1.)).contains("ab 0 Pa"));

    // Speichern und Laden, alte Stände ohne neues Feld.
    let text = serde_json::to_string(&f.l).unwrap();
    assert!(text.contains("auslassteile"));
    assert_eq!(serde_json::from_str::<Lueftung>(&text).unwrap(), f.l);
    let text = serde_json::to_string(&referenz().l).unwrap();
    assert!(!text.contains("auslassteile") && !text.contains("toleranz"));

    // Ein gelöschter Auslass verliert seine Angaben erst auf Wunsch.
    f.lage.netze[0].punkte.remove(&4);
    f.lage.netze[0].strecken.remove(&7);
    f.rechne();
    assert!(f.befund(true, "Auslass 4 fehlt im Leitungsnetz"));
    f.weiter(&[
        Kanalauftrag::AuslassverlustEntfernen { punkt: 4 },
        Kanalauftrag::DrosselEntfernen { punkt: 4 },
    ]);
    assert!(!f.l.kanaele.auslassteile.contains_key(&4));
    assert!(!f.befund(true, "Auslass 4 fehlt"));
}

/// Auslass anklicken, Drosselorgan eintragen, Vorschau übernehmen und die
/// Drosselung im Grundriss sehen.
#[test]
fn drosselorgan_im_fenster_eintragen() {
    let mut t = Tisch::neu();
    t.klick("Abgleich");
    assert_eq!(t.p.luft.kanaele.reiter, Reiter::Abgleich);
    let bild = t.p.luft.kanaele.bild.clone().unwrap();
    let w = bild.werte.as_ref().unwrap();
    // Der günstigere der beiden Auslässe braucht die Klappe.
    let z = w
        .abgleich
        .zeilen
        .iter()
        .find(|z| Some(z.id) != w.netz.punkt)
        .unwrap();
    assert_eq!(z.abgleichbar, Some(false));
    let (id, menge) = (z.id, z.menge.unwrap());
    t.klick(&format!("Auslass {id} · {}", z.name));
    assert_eq!(t.p.luft.kanaele.wahl, Some(Wahl::Auslass(id)));

    t.fuelle("Drosselorgan", "Klappe");
    t.fuelle("offen Pa", "0");
    t.fuelle("geschlossen Pa", "500");
    t.fuelle("bei m³/h", &glatt(menge));
    t.klick("Drosselorgan vormerken");
    let f = &t.p.luft.kanaele;
    assert_eq!(f.entwurf.len(), 1, "{:?}", f.felder.fehler);
    assert!(t.p.book.lueftung.kanaele.auslassteile.is_empty());

    // Mit Quelle übernommen ist der Strang abgeglichen.
    t.p.luft.kanaele.entwurf.clear();
    t.p.kanal_vormerken(vec![drossel(id, 0., 500., menge, None)])
        .unwrap();
    t.klick("Übernehmen");
    assert!(t.p.book.lueftung.kanaele.auslassteile.contains_key(&id));
    let texte = t.grundriss();
    let zahl = texte.iter().filter(|x| x.contains("drosseln")).count();
    assert_eq!(zahl, 2, "{texte:?}");
    assert!(!texte.iter().any(|x| x.contains("nicht abgleichbar")));
    t.p.history(false);
    assert!(t.p.book.lueftung.kanaele.auslassteile.is_empty());
}
