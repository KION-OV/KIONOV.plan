//! LUE-05 · Reibungszahl aus der Rauheit, ungünstigster Weg, Mengenbilanz.
//! Rauheit, Zähigkeit und Beiwerte sind frei gewählt.
use super::bedienung::Tisch;
use super::*;
use crate::lueftung::kanaele::fenster::{Reiter, Wahl};
use crate::lueftung::kanaele::verlust::colebrook;
use crate::rechnung::Zustand;

pub(super) fn zaehigkeit(wert: f64) -> Kanalauftrag {
    Kanalauftrag::Zaehigkeit {
        strang: "zu-1".into(),
        wert,
        quelle: Some(quelle()),
    }
}
pub(super) fn rauheit(strecke: u32, wert: f64) -> Kanalauftrag {
    Kanalauftrag::Reibung {
        strecke,
        angabe: Reibwert::Rauheit { wert },
        quelle: Some(quelle()),
    }
}
/// Auf fünf Nachkommastellen, wie die Handrechnung.
fn rund5(ist: Option<f64>, soll: f64) {
    let ist = ist.unwrap_or_else(|| panic!("offen statt {soll}"));
    assert!((ist - soll).abs() < 1e-5, "{ist} statt {soll}");
}

/// Zwei parallele Wege aus runden Kanälen. Luftdichte 1,2 kg/m³, Zähigkeit
/// 15 mm²/s, Rauheit 0,15 mm.
pub(super) fn zwei_wege() -> Fall {
    Fall::neu(
        lage(referenznetz(), &[("Arbeiten", 6., 4.), ("Gäste", 9., 0.)]),
        luft(&[("Arbeiten", 144.), ("Gäste", 216.)]),
        &[
            dichte(1.2),
            zaehigkeit(15.),
            rund(5, 200., None),
            rauheit(5, 0.15),
            teil(5, 2, "Bogen", 0.3, None, None),
            rund(6, 125., None),
            rauheit(6, 0.15),
            teil(6, 1, "Abzweig", 1.4, None, Some(2)),
            rund(7, 160., None),
            rauheit(7, 0.15),
            teil(7, 1, "Durchgang", 0.9, None, Some(2)),
        ],
    )
}

/// Handrechnung außerhalb des Programms, λ über Intervallhalbierung:
///
/// | Strecke | m³/h | v m/s | Re | λ | Staudruck | Reibung | Einzel | Summe |
/// |---|---|---|---|---|---|---|---|---|
/// | 5, Ø 200, 6 m | 360 | 3,183099 | 42 441 | 0,023916 | 6,079271 | 4,361731 | 3,647563 | 8,009294 |
/// | 6, Ø 125, 4 m | 144 | 3,259493 | 27 162 | 0,026842 | 6,374578 | 5,475410 | 8,924409 | 14,399818 |
/// | 7, Ø 160, 3 m | 216 | 2,984155 | 31 831 | 0,025562 | 5,343109 | 2,560888 | 4,808798 | 7,369687 |
#[test]
fn zwei_parallele_wege_mit_handrechnung_und_mengenbilanz() {
    let f = zwei_wege();
    #[allow(clippy::type_complexity)]
    let soll: [(u32, f64, f64, f64, f64, f64, f64); 3] = [
        (
            5,
            3.183_099,
            42_441.318_16,
            0.023_916,
            4.361_731,
            3.647_563,
            8.009_294,
        ),
        (
            6,
            3.259_493,
            27_162.443_62,
            0.026_842,
            5.475_410,
            8.924_409,
            14.399_818,
        ),
        (
            7,
            2.984_155,
            31_830.988_62,
            0.025_562,
            2.560_888,
            4.808_798,
            7.369_687,
        ),
    ];
    for (id, v, re, lambda, reibung, einzel, gesamt) in soll {
        let z = f.w.strecke(id).unwrap();
        assert_eq!(z.offen, None, "Strecke {id}");
        rund5(z.v, v);
        rund5(z.reynolds, re);
        rund5(z.lambda, lambda);
        rund5(z.reibung, reibung);
        rund5(z.einzel, einzel);
        rund5(z.gesamt, gesamt);
    }
    rund5(f.w.auslass(3).unwrap().verlust, 22.409_112);
    rund5(f.w.auslass(4).unwrap().verlust, 15.378_981);
    assert_eq!(f.w.auslass(3).unwrap().weg, [5, 6]);
    assert_eq!(f.w.auslass(3).unwrap().geschoss, "EG");
    let n = &f.w.netz;
    assert_eq!(n.punkt, Some(3));
    rund5(n.druck, 22.409_112);
    // Mengenbilanz: 144 + 216 = 360 m³/h am Gerät.
    nah(n.menge, 360.);
    assert!(n.befunde.is_empty(), "{:?}", n.befunde);

    let l = f.stand.ergebnisse["unguenstig"].gueltig().unwrap();
    nah(Some(l.zwischenwerte["am_geraet"].0), 360.);
    rund5(Some(l.zwischenwerte["weg_p4"].0), 15.378_981);
    let l = f.stand.ergebnisse["reibungszahl_s6"].gueltig().unwrap();
    nah(Some(l.zwischenwerte["bezogene_rauheit"].0), 0.0012);
    assert_eq!(l.eingaben["strang/zaehigkeit"].einheit, "mm²/s");
    assert!(l.eingaben["strecke/s6/rauheit"]
        .herkunft
        .stand
        .contains("Beispieldatenblatt · Index A · Eingabe 2"));
    let text = f.w.text();
    assert!(
        text.contains("Ungünstigster Weg\tAuslass 3\t22,41 Pa"),
        "{text}"
    );
    for l in &f.stand.archiv {
        assert!(reproduziere(l, VERFAHREN).unwrap().is_empty());
    }
}

/// Unabhängige Gegenrechnung: Intervallhalbierung direkt in λ statt der
/// Fixpunktrechnung über 1/√λ.
#[test]
fn colebrook_stimmt_mit_intervallhalbierung() {
    let halbiert = |re: f64, k: f64| {
        let f = |l: f64| 1. / l.sqrt() + 2. * (2.51 / (re * l.sqrt()) + k / 3.71).log10();
        let (mut unten, mut oben) = (1e-3_f64, 1_f64);
        for _ in 0..200 {
            let m = (unten + oben) / 2.;
            if f(m) > 0. {
                unten = m;
            } else {
                oben = m;
            }
        }
        (unten + oben) / 2.
    };
    for re in [2321., 4000., 1e4, 3.7e4, 1e5, 1e6, 1e8] {
        for k in [0., 1e-6, 1e-4, 1e-3, 0.01, 0.05] {
            let (ist, schritte) = colebrook(re, k).unwrap();
            let soll = halbiert(re, k);
            assert!(
                (ist - soll).abs() < 1e-10,
                "Re {re}, k {k}: {ist} statt {soll}"
            );
            assert!(schritte < 40);
        }
    }
    assert!((colebrook(1e5, 1e-3).unwrap().0 - 0.022_165_459_965).abs() < 1e-11);
    // Unsinnige Rauheit liefert keinen Wert.
    assert!(colebrook(1e4, 10.).is_err());
}

/// Ein gerader Kanal ohne Abzweig, 1 m lang.
fn kanal(form: Kanalauftrag, menge: f64, k: f64) -> Fall {
    let n = netz(
        &[(1, Geraet, 0., 0.), (3, Auslass, 1., 0.)],
        &[(5, 1, 3, 1.)],
    );
    Fall::neu(
        lage(n, &[("A", 1., 0.)]),
        luft(&[("A", menge)]),
        &[
            dichte(1.2),
            zaehigkeit(15.),
            form,
            rauheit(5, k),
            teil(5, 1, "ohne Formteil", 0., None, None),
        ],
    )
}

/// Grenzfälle der Strömung: laminar, Übergang, laminar im Rechteckkanal,
/// ohne Luft und mit grober Rauheit.
#[test]
fn stroemungsbereiche_werden_unterschieden() {
    // 5 m³/h in Ø 100: v = 0,176839 m/s, Re = 1178,9255, λ = 64 / Re.
    let f = kanal(rund(5, 100., None), 5., 0.15);
    let z = f.w.strecke(5).unwrap();
    assert!((z.reynolds.unwrap() - 1178.925_504).abs() < 1e-5);
    nah(z.lambda, 64. / z.reynolds.unwrap());
    // Laminar gilt damit Hagen und Poiseuille: Δp = 128 η l Q / (π d⁴).
    let eta = 15e-6 * 1.2;
    nah(
        z.reibung,
        128. * eta * (5. / 3600.) / (std::f64::consts::PI * 1e-4),
    );
    assert!(f.w.befunde.iter().all(|b| !b.offen));

    let f = kanal(rund(5, 100., None), 10., 0.15);
    let z = f.w.strecke(5).unwrap();
    assert!((z.lambda.unwrap() - 0.048_123).abs() < 1e-6);
    assert!(f.befund(false, "Re 2358 liegt im Übergang"));

    let f = kanal(eckig(5, 100., 100.), 5., 0.15);
    assert_eq!(f.w.strecke(5).unwrap().gesamt, None);
    assert!(f.offen(5).contains("Laminare Strömung im Rechteckkanal"));
    assert_eq!(f.w.netz.druck, None);

    let f = kanal(rund(5, 100., None), 0., 0.15);
    nah(f.w.strecke(5).unwrap().gesamt, 0.);
    assert!(f.befund(false, "Ohne Luftstrom"));
    assert_eq!(f.w.netz.druck, None);
    let grund = &f.w.netz.befunde[0];
    assert!(
        grund.offen
            && grund
                .text
                .contains("Kein Auslass dieses Strangs führt Luft")
    );

    let f = kanal(rund(5, 100., None), 200., 8.);
    assert!(f.befund(false, "Die Rauheit beträgt 8,0 % des Durchmessers"));
    assert!(f.w.netz.druck.is_some());
}

/// Fehlt die Zähigkeit oder ihre Quelle, bleibt alles dahinter offen.
#[test]
fn ohne_zaehigkeit_bleibt_der_druckverlust_offen() {
    let mut f = referenz();
    f.weiter(&[rauheit(6, 0.15)]);
    assert_eq!(f.offen(6), "Offen: Zähigkeit der Luft.");
    assert_eq!(f.w.auslass(3).unwrap().verlust, None);
    // Der andere Weg ist fertig, der ungünstigste steht trotzdem nicht fest.
    nah(f.w.auslass(4).unwrap().verlust, 6.84);
    assert_eq!((f.w.netz.punkt, f.w.netz.druck), (None, None));
    let texte: Vec<&str> = f.w.netz.befunde.iter().map(|b| b.text.as_str()).collect();
    assert_eq!(
        texte,
        ["Weg zu Auslass 3 ist offen. Strecke 6: Offen: Zähigkeit der Luft."]
    );
    assert_eq!(f.w.netz.befunde[0].ort, Ort::Strecke(6));

    f.weiter(&[Kanalauftrag::Zaehigkeit {
        strang: "zu-1".into(),
        wert: 15.,
        quelle: None,
    }]);
    assert_eq!(f.offen(6), "Offen: Quelle zu Zähigkeit der Luft.");
    f.weiter(&[zaehigkeit(15.)]);
    assert!(f.w.netz.druck.is_some());
}

/// Ein loses Ende am zweiten Abgang des Geräts berührt keinen Auslassweg.
/// Der ungünstigste Weg bleibt trotzdem offen. Ringe werden abgelehnt.
#[test]
fn loses_ende_und_ring_liefern_keinen_unguenstigsten_weg() {
    let punkte = [
        (1, Geraet, 0., 0.),
        (2, Offen, 0., 5.),
        (3, Auslass, 6., 0.),
    ];
    let angaben = [
        dichte(1.2),
        eckig(5, 100., 100.),
        reibungszahl(5, 0.02),
        teil(5, 1, "ohne Formteil", 0., None, None),
    ];
    let n = netz(&punkte, &[(5, 1, 3, 6.), (6, 1, 2, 5.)]);
    let f = Fall::neu(lage(n, &[("A", 6., 0.)]), luft(&[("A", 72.)]), &angaben);
    assert!(f.w.auslass(3).unwrap().verlust.is_some());
    assert_eq!(f.w.netz.druck, None);
    assert!(f.w.netz.befunde[0]
        .text
        .contains("Offenes Ende an Offen 2 (Punkt 2)"));

    let n = netz(
        &[(1, Geraet, 0., 0.), (2, Teil, 0., 5.), (3, Auslass, 6., 0.)],
        &[(5, 1, 3, 6.), (6, 1, 2, 5.), (7, 2, 3, 8.)],
    );
    let f = Fall::neu(lage(n, &[("A", 6., 0.)]), luft(&[("A", 72.)]), &angaben);
    assert_eq!(f.w.netz.punkt, None);
    let b = &f.w.netz.befunde[0];
    assert!(
        b.offen
            && b.text
                .contains("Ringe und Vermaschungen werden nicht gerechnet")
    );
}

/// Eine Modelländerung macht genau die abhängigen Ergebnisse veraltet, auch
/// ohne neue Rechnung.
#[test]
fn modellaenderung_macht_ergebnisse_sofort_veraltet() {
    let mut f = zwei_wege();
    let vorher = f.w.netz.druck.unwrap();
    f.lage.netze[0].strecken.get_mut(&6).unwrap().laenge = 9.;
    let netz = f.lage.netz("zu-1").unwrap();
    let modell = aufbau(&f.lage, netz, &f.l).modell;
    f.stand.uebernehme(modell).unwrap();
    for s in ["druck_s6", "weg_p3", "unguenstig"] {
        let zustand = f.stand.zustand(s).unwrap();
        assert!(matches!(zustand, Zustand::Veraltet { .. }), "{s}");
    }
    assert_eq!(f.stand.wert("unguenstig.druck"), None);
    assert!(f.stand.wert("weg_p4.gesamt").is_some());
    f.rechne();
    // 5 m mehr bei 5,47541 Pa auf 4 m.
    rund5(f.w.netz.druck, vorher + 5.475_410 / 4. * 5.);
}

/// Bei gleichem Druckverlust zählt die kleinere Nummer. Ein Auslass ohne Luft
/// kann nicht der ungünstigste sein.
#[test]
fn gleichstand_und_auslass_ohne_luft() {
    let gleich = |a: f64, b: f64| {
        let n = netz(
            &[
                (1, Geraet, 0., 0.),
                (9, Auslass, 6., 0.),
                (10, Auslass, -6., 0.),
            ],
            &[(20, 1, 9, 6.), (21, 1, 10, 6.)],
        );
        let mut liste = vec![dichte(1.2)];
        for id in [20, 21] {
            liste.push(eckig(id, 100., 100.));
            liste.push(reibungszahl(id, 0.02));
            liste.push(teil(id, 1, "ohne Formteil", 0., None, None));
        }
        Fall::neu(
            lage(n, &[("A", 6., 0.), ("B", -6., 0.)]),
            luft(&[("A", a), ("B", b)]),
            &liste,
        )
    };
    assert_eq!(gleich(72., 72.).w.netz.punkt, Some(9));
    let f = gleich(0., 72.);
    assert_eq!(f.w.netz.punkt, Some(10));
    nah(f.w.netz.menge, 72.);
    let b = &f.w.netz.befunde[0];
    assert!(!b.offen && b.text.contains("Auslass 9 (Punkt 9) führt keine Luft"));
}

/// Zu- und Abluft sind eigene Stränge mit eigenem ungünstigstem Weg.
#[test]
fn zu_und_abluft_bleiben_getrennt() {
    let mut ab = netz(
        &[(31, Geraet, 0., 0.), (32, Auslass, 6., 4.)],
        &[(35, 31, 32, 7.)],
    );
    ab.kennung = "ab-1".into();
    ab.name = "Abluft 01".into();
    ab.zuluft = false;
    let mut f = referenz();
    f.lage.netze.push(ab);
    let r = f.l.raeume.get_mut("Arbeiten").unwrap();
    r.abluft = r.zuluft.clone().map(|s| Sollwert { wert: 72., ..s });
    f.weiter(&[
        Kanalauftrag::Dichte {
            strang: "ab-1".into(),
            wert: 1.2,
            quelle: Some(quelle()),
        },
        eckig(35, 100., 100.),
        gefaelle(35, 0.6, 72.),
        teil(35, 1, "ohne Formteil", 0., None, None),
    ]);
    nah(f.w.netz.druck, 28.44);
    let ab = Auswertung::neu(&f.lage, "ab-1", &f.l, &mut Rechenstand::default()).unwrap();
    assert_eq!(ab.netz.punkt, Some(32));
    nah(ab.netz.druck, 4.2);
    nah(ab.netz.menge, 72.);
}

#[test]
fn rauheit_ueber_agent_felder_und_alte_projekte() {
    let json = r#"{"auftrag":"reibung","strecke":6,"angabe":{"rauheit":{"wert":0.15}},"quelle":{"titel":"Beispieldatenblatt","stand":"Index A"}}"#;
    assert_eq!(Kanalauftrag::aus_json(json).unwrap(), rauheit(6, 0.15));
    let json = r#"{"auftrag":"zaehigkeit","strang":"zu-1","wert":15.0,"quelle":{"titel":"Beispieldatenblatt","stand":"Index A"}}"#;
    assert_eq!(Kanalauftrag::aus_json(json).unwrap(), zaehigkeit(15.));

    let f = zwei_wege();
    let mut felder = Felder::default();
    felder.strecke_laden(6, &f.l.kanaele);
    assert_eq!(felder.reibung(6).unwrap(), rauheit(6, 0.15));

    let fehler = |a: Kanalauftrag| anwenden(&[a], &f.lage, &f.l).unwrap_err();
    assert!(fehler(rauheit(6, -0.1)).contains("Rauheit"));
    assert!(fehler(rauheit(6, f64::NAN)).contains("Rauheit"));
    assert!(fehler(zaehigkeit(0.)).contains("Zähigkeit"));

    // Ein Stand aus LUE-04 bekommt beim Speichern kein neues Feld.
    let alt = referenz().l;
    let text = serde_json::to_string(&alt).unwrap();
    assert!(!text.contains("zaehigkeit") && !text.contains("rauheit"));
    assert_eq!(serde_json::from_str::<Lueftung>(&text).unwrap(), alt);
}

/// Ansicht wechseln, Weg anklicken, im Grundriss wiederfinden.
#[test]
fn weg_anklicken_und_im_grundriss_sehen() {
    let mut t = Tisch::neu();
    t.klick("Druckverlust");
    assert_eq!(t.p.luft.kanaele.reiter, Reiter::Verlust);
    let bild = t.p.luft.kanaele.bild.clone().unwrap();
    let w = bild.werte.as_ref().unwrap();
    let schlecht = w.netz.punkt.expect("alle Wege gerechnet");
    let anderer = if schlecht == 3 { 4 } else { 3 };
    let name = |id: u32| w.auslass(id).unwrap().name.clone();
    // Ohne Auswahl steht der ungünstigste Weg im Grundriss.
    let ende = |id: u32| {
        let v = fest(w.auslass(id).unwrap().verlust.unwrap(), 1);
        format!("{} · {v} Pa ab Gerät", name(id))
    };
    assert!(t.grundriss().contains(&ende(schlecht)));
    t.klick(&format!("Weg {anderer} · {}", name(anderer)));
    assert_eq!(t.p.luft.kanaele.wahl, Some(Wahl::Auslass(anderer)));
    let texte = t.grundriss();
    assert!(texte.contains(&ende(anderer)), "{texte:?}");
    assert!(!texte.contains(&ende(schlecht)));
    t.klick("Teilstrecken und Angaben");
    assert_eq!(t.p.luft.kanaele.reiter, Reiter::Kanaele);
}
