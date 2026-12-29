//! LUE-08 · Schall im Luftnetz. Alle Spektren sind frei erfunden und gehören
//! zu keinem Produkt. Die Sollwerte sind vor dem Programm von Hand gerechnet,
//! der Rechenweg steht in `Test/LUE-08/Schall.md`.
use super::bedienung::Tisch;
use super::*;
use crate::lueftung::kanaele::fenster::{Reiter, Wahl};
use crate::lueftung::kanaele::schall::{
    oktaven_lesen, raumschall, Geraeusch, Oktaven, Raumschall, Schallauftrag, Teilart,
};

const ARBEITEN: &str = "Arbeiten";
const GAESTE: &str = "Gäste";

fn sch(angabe: Schallauftrag) -> Kanalauftrag {
    Kanalauftrag::Schall { angabe }
}
fn alle(werte: [f64; 8]) -> Oktaven {
    werte.map(Some)
}
fn geraet(leistung: Oktaven, menge: f64) -> Kanalauftrag {
    sch(Schallauftrag::Geraet {
        strang: "zu-1".into(),
        leistung,
        menge,
        quelle: Some(quelle()),
    })
}
fn kanal(strecke: u32, daempfung: Oktaven) -> Kanalauftrag {
    sch(Schallauftrag::Kanal {
        strecke,
        daempfung,
        quelle: Some(quelle()),
    })
}
fn daempfer(strecke: u32, daempfung: Oktaven, geraeusch: Option<(Oktaven, f64)>) -> Schallauftrag {
    Schallauftrag::Teil {
        strecke,
        nummer: None,
        name: "Dämpfer".into(),
        teilart: Teilart::Schalldaempfer,
        punkt: None,
        daempfung,
        geraeusch: geraeusch.map(|(werte, menge)| Geraeusch { werte, menge }),
        quelle: Some(quelle()),
    }
}
#[derive(Clone)]
struct Gitter {
    punkt: u32,
    daempfung: Oktaven,
    geraeusch: Oktaven,
    menge: f64,
    abstand: f64,
    oeffnung: Option<f64>,
}
fn gitter(g: &Gitter) -> Kanalauftrag {
    sch(Schallauftrag::Auslass {
        punkt: g.punkt,
        name: "Gitter".into(),
        daempfung: g.daempfung,
        geraeusch: Some(Geraeusch {
            werte: g.geraeusch,
            menge: g.menge,
        }),
        abstand: Some(g.abstand),
        richtfaktor: Some(2.),
        oeffnung: g.oeffnung,
        quelle: Some(quelle()),
    })
}
fn absorption(raum: &str, flaeche: Oktaven) -> Kanalauftrag {
    sch(Schallauftrag::Absorption {
        raum: raum.into(),
        flaeche,
        quelle: Some(quelle()),
    })
}
fn grenze(raum: &str, wert: f64) -> Kanalauftrag {
    sch(Schallauftrag::Grenze {
        raum: raum.into(),
        wert: Some(wert),
        quelle: Some(quelle()),
    })
}
fn paar(von: &str, nach: &str, mindest: Option<Oktaven>) -> Kanalauftrag {
    sch(Schallauftrag::Raumpaar {
        nummer: None,
        von: von.into(),
        nach: nach.into(),
        mindest,
        quelle: mindest.is_some().then(quelle),
    })
}

const LEISTUNG: [f64; 8] = [70., 72., 68., 65., 62., 58., 52., 45.];
const KANAL: [f64; 8] = [0.6, 0.6, 0.45, 0.3, 0.3, 0.3, 0.3, 0.3];
const KANAL_7: [f64; 8] = [0.1, 0.1, 0.15, 0.15, 0.3, 0.3, 0.3, 0.3];
const DAEMPFER: [f64; 8] = [4., 8., 14., 22., 28., 26., 18., 12.];
const RAUSCHEN: [f64; 8] = [40., 38., 35., 32., 30., 27., 22., 18.];
const A_ARBEITEN: [f64; 8] = [4., 5., 6., 8., 9., 10., 10., 11.];
const A_GAESTE: [f64; 8] = [8., 9., 10., 12., 13., 14., 14., 15.];

fn gitter_3() -> Gitter {
    Gitter {
        punkt: 3,
        daempfung: alle([18., 13., 8., 4., 1., 0., 0., 0.]),
        geraeusch: alle([30., 30., 28., 26., 24., 20., 15., 10.]),
        menge: 72.,
        abstand: 1.5,
        oeffnung: Some(0.02),
    }
}
fn gitter_4() -> Gitter {
    Gitter {
        punkt: 4,
        daempfung: alle([16., 11., 6., 3., 1., 0., 0., 0.]),
        geraeusch: alle([32., 31., 30., 28., 25., 21., 16., 12.]),
        menge: 108.,
        abstand: 2.,
        oeffnung: Some(0.03),
    }
}
fn schallauftraege() -> Vec<Kanalauftrag> {
    vec![
        geraet(alle(LEISTUNG), 180.),
        kanal(5, alle(KANAL)),
        sch(daempfer(5, alle(DAEMPFER), Some((alle(RAUSCHEN), 180.)))),
        kanal(6, alle(KANAL)),
        kanal(7, alle(KANAL_7)),
        gitter(&gitter_3()),
        gitter(&gitter_4()),
        absorption(ARBEITEN, alle(A_ARBEITEN)),
        absorption(GAESTE, alle(A_GAESTE)),
    ]
}
fn schallstrang() -> Fall {
    let mut f = referenz();
    f.weiter(&schallauftraege());
    f
}
/// Alle Stränge rechnen und daraus die Räume.
fn raeume(f: &Fall) -> (Raumschall, Rechenstand) {
    let alle: Vec<Auswertung> = (f.lage.netze.iter())
        .map(|n| Auswertung::neu(&f.lage, &n.kennung, &f.l, &mut Rechenstand::default()).unwrap())
        .collect();
    let mut stand = Rechenstand::default();
    let s = raumschall(&f.lage, &f.l.kanaele.schall, &alle, &mut stand).unwrap();
    stand.pruefe().unwrap();
    (s, stand)
}
fn nahe(ist: &Oktaven, soll: [f64; 8]) {
    for (ist, soll) in ist.iter().zip(soll) {
        nah(*ist, soll);
    }
}
fn hat(f: &Fall, offen: bool, text: &str) -> bool {
    let alle = &f.w.schall.as_ref().unwrap().befunde;
    (alle.iter()).any(|b| b.offen == offen && b.text.contains(text))
}
fn pegel(f: &Fall, punkt: u32) -> Oktaven {
    f.w.schall.as_ref().unwrap().auslass(punkt).unwrap().pegel
}
fn energie(l: f64) -> f64 {
    10_f64.powf(l / 10.)
}

/// Abnahme · Weg vom Ventilator in zwei Räume, je Oktavband von Hand.
#[test]
fn ventilator_bis_in_zwei_raeume_mit_handrechnung() {
    let f = schallstrang();
    let s = f.w.schall.as_ref().unwrap();
    assert!(!s.befunde.iter().any(|b| b.offen), "{:?}", s.befunde);
    nahe(
        &s.strecke(5).unwrap().leistung,
        [
            62.42491940939446,
            60.42491940939448,
            51.400633578502394,
            41.69305820175224,
            34.248141863482296,
            31.898595404903926,
            32.596120879806065,
            31.403045095338907,
        ],
    );
    nahe(
        &s.strecke(6).unwrap().leistung,
        [
            56.04551932267409,
            54.0455193226741,
            45.62123349178202,
            36.51365811503186,
            29.06874177676192,
            26.71919531818355,
            27.41672079308569,
            26.223645008618533,
        ],
    );
    nahe(
        &s.strecke(7).unwrap().leistung,
        [
            59.906431913230904,
            57.90643191323092,
            48.73214608233883,
            39.02457070558867,
            31.129654367318736,
            28.780107908740362,
            29.4776333836425,
            28.284557599175344,
        ],
    );
    nahe(
        &s.auslass(3).unwrap().leistung,
        [
            38.67824040619844,
            41.37414208093216,
            38.07099160070588,
            33.388523358707644,
            29.504682925511414,
            27.5572782013554,
            27.658797051510668,
            26.326042630304777,
        ],
    );
    nahe(
        &s.auslass(4).unwrap().leistung,
        [
            44.17776565352317,
            47.01649116002371,
            42.95769636819585,
            36.66013780199378,
            31.292166421900536,
            29.449776489303634,
            29.668376516181667,
            28.385545506185558,
        ],
    );
    nahe(
        &pegel(&f, 3),
        [
            38.975062547467125,
            40.77300474250628,
            36.748035872287225,
            30.952872455966553,
            26.62427265996354,
            24.285047994381834,
            24.386566844537104,
            22.70465979428755,
        ],
    );
    nahe(
        &pegel(&f, 4),
        [
            41.5000038287796,
            43.86703660487737,
            39.390137384830815,
            32.378647172799724,
            26.701477591939284,
            24.575326731991012,
            24.793926758869045,
            23.249218324628075,
        ],
    );
    let (r, stand) = raeume(&f);
    nah(r.raum(ARBEITEN).unwrap().bewertet, 34.552930109981006);
    nah(r.raum(GAESTE).unwrap().bewertet, 36.05415962575935);
    // Ohne Grenzwert gibt es keine Bewertung.
    assert_eq!(r.raum(ARBEITEN).unwrap().reserve, None);

    // Abzweig nach dem Querschnitt: 0,01 und 0,015 von zusammen 0,025 m².
    let l = |n: &str| f.stand.ergebnisse[n].gueltig().unwrap();
    nah(l("schallteilung_s5_s6").wert("teilung"), 3.979400086720376);
    nah(l("schallteilung_s5_s7").wert("teilung"), 2.218487496163564);
    // Zwischenwerte und Herkunft stehen im Lauf.
    assert_eq!(l("schall_s5").zwischenwerte["nach_kanal_b63"].1, "dB");
    nah(Some(l("schall_s5").zwischenwerte["nach_kanal_b63"].0), 66.4);
    let e = &l("schall_s5").eingaben["schall/s5/t1/daempfung/b500"];
    assert_eq!(e.einheit, "dB");
    assert!(e.herkunft.stand.contains("Beispieldatenblatt · Index A"));
    let k = kurz(ARBEITEN);
    let l = stand.ergebnisse[&format!("schallbewertung_{k}")]
        .gueltig()
        .unwrap();
    for (band, soll) in [("a_b63", -26.2), ("a_b500", -3.2), ("a_b8000", -1.1)] {
        // Veröffentlichte Werte der A-Bewertung, auf eine Stelle gerundet.
        assert!((l.zwischenwerte[band].0 - soll).abs() < 0.05, "{band}");
    }
    // Jeder Lauf lässt sich unverändert wiederholen.
    for (n, e) in &f.stand.ergebnisse {
        if n.starts_with("schall") {
            reproduziere(e.gueltig().unwrap(), VERFAHREN).unwrap();
        }
    }
}

/// Gegenrechnung auf anderem Weg: Statt Pegel zu addieren, wandert jede
/// Quelle einzeln als Leistung in Watt durch das Netz bis in den Raum.
#[test]
fn gegenrechnung_mit_schallleistungen() {
    let f = schallstrang();
    const W0: f64 = 1e-12;
    let g = gitter_3();
    for i in 0..8 {
        let faktor = |d: f64| 10_f64.powf(-d / 10.);
        let ventilator = W0 * energie(LEISTUNG[i]) * faktor(KANAL[i] * 6.) * faktor(DAEMPFER[i]);
        let rauschen = W0 * energie(RAUSCHEN[i]);
        let im_kanal = (ventilator + rauschen) * 0.01 / 0.025 * faktor(KANAL[i] * 4.);
        let raum =
            im_kanal * faktor(g.daempfung[i].unwrap()) + W0 * energie(g.geraeusch[i].unwrap());
        let feld = 2. / (4. * std::f64::consts::PI * 2.25) + 4. / A_ARBEITEN[i];
        nah(pegel(&f, 3)[i], 10. * (raum * feld / W0).log10());
    }
}

/// Abnahme · Weg zwischen den beiden Räumen über das Kanalnetz, in beiden
/// Richtungen je Oktavband von Hand.
#[test]
fn schallweg_zwischen_zwei_raeumen_mit_handrechnung() {
    let mut f = schallstrang();
    f.weiter(&[paar(ARBEITEN, GAESTE, None), paar(GAESTE, ARBEITEN, None)]);
    let (r, _) = raeume(&f);
    assert_eq!(r.paare.len(), 2);
    assert!(r.paare.iter().all(|p| p.offen.is_empty()), "{:?}", r.paare);
    nahe(
        &r.paare[0].differenz,
        [
            66.9596873227228,
            57.47121254719662,
            47.478787452803374,
            40.67059991327963,
            36.46822097587174,
            34.79006780958575,
            34.79006780958575,
            35.08970004336018,
        ],
    );
    nahe(
        &r.paare[1].differenz,
        [
            63.369467896306126,
            54.33856802638669,
            44.680380486862944,
            38.32976785294594,
            34.29129307741975,
            32.74886798302651,
            32.74886798302651,
            33.16279483460875,
        ],
    );
    let wert = |n: &str| f.stand.ergebnisse[n].gueltig().unwrap().wert("teilung");
    nah(wert("schallteilung_s6_s7"), 4.2596873227228125);
    nah(wert("schallteilung_s7_s6"), 5.440680443502757);

    // Der Ventilator ändert den Weg zwischen den Räumen nicht.
    f.weiter(&[geraet(alle([90.; 8]), 180.)]);
    let (neu, _) = raeume(&f);
    assert_eq!(neu.paare, r.paare);

    // Geforderte Pegeldifferenz aus dem Projekt. Das schwächste Band zählt.
    let soll = [60., 50., 45., 40., 35., 34., 34., 34.];
    f.weiter(&[sch(Schallauftrag::Raumpaar {
        nummer: Some(1),
        von: ARBEITEN.into(),
        nach: GAESTE.into(),
        mindest: Some(alle(soll)),
        quelle: Some(quelle()),
    })]);
    nah(raeume(&f).0.paare[0].reserve, 40.67059991327963 - 40.);
    // Ohne Quelle ist die Forderung kein Maßstab.
    f.weiter(&[sch(Schallauftrag::Raumpaar {
        nummer: Some(1),
        von: ARBEITEN.into(),
        nach: GAESTE.into(),
        mindest: Some(alle(soll)),
        quelle: None,
    })]);
    let p = raeume(&f).0.paare[0].clone();
    assert_eq!(p.reserve, None);
    assert!(p.offen[0].contains("Quelle"));
    nah(p.differenz[3], 40.67059991327963);

    // Ohne Öffnungsfläche ist der Eintritt in das Netz offen.
    f.weiter(&[gitter(&Gitter {
        oeffnung: None,
        ..gitter_3()
    })]);
    let (r, _) = raeume(&f);
    assert_eq!(r.paare[0].differenz, [None; 8]);
    assert!(!r.paare[0].offen.is_empty());
    assert!(hat(&f, true, "Öffnungsfläche"));
    nah(r.paare[1].differenz[0], 63.369467896306126);
}

/// Fehlt ein Wert des Herstellers, bleibt genau dieses Band offen.
#[test]
fn fehlende_herstellerwerte_bleiben_offen() {
    let mut f = schallstrang();
    let mut luecke = alle(DAEMPFER);
    luecke[0] = None;
    f.weiter(&[sch(Schallauftrag::Teil {
        strecke: 5,
        nummer: Some(1),
        name: "Dämpfer".into(),
        teilart: Teilart::Schalldaempfer,
        punkt: None,
        daempfung: luecke,
        geraeusch: Some(Geraeusch {
            werte: alle(RAUSCHEN),
            menge: 180.,
        }),
        quelle: Some(quelle()),
    })]);
    assert_eq!(pegel(&f, 3)[0], None);
    nah(pegel(&f, 3)[1], 40.77300474250628);
    assert!(hat(&f, true, "Kein Wert bei 63 Hz"));
    let (r, _) = raeume(&f);
    let raum = r.raum(ARBEITEN).unwrap();
    assert_eq!((raum.bewertet, raum.pegel[0]), (None, None));
    nah(raum.pegel[1], 40.77300474250628);
    assert!(raum.offen[0].contains("63 Hz"));

    // Ein Schalldämpfer ohne Strömungsgeräusch sperrt alles dahinter.
    let mut f = referenz();
    let mut liste = schallauftraege();
    liste[2] = sch(daempfer(5, alle(DAEMPFER), None));
    f.weiter(&liste);
    assert_eq!(pegel(&f, 3), [None; 8]);
    assert!(hat(
        &f,
        true,
        "Das Strömungsgeräusch des Schalldämpfers fehlt"
    ));

    // Ohne Kanaldämpfung ebenso, eine belegte Null rechnet dagegen.
    let mut f = referenz();
    let mut liste = schallauftraege();
    liste.remove(3);
    f.weiter(&liste);
    assert_eq!(pegel(&f, 3), [None; 8]);
    nah(pegel(&f, 4)[0], 41.5000038287796);
    assert!(hat(&f, true, "Noch ohne Schallangaben: Strecke 6"));
    f.weiter(&[kanal(6, alle([0.; 8]))]);
    assert!(pegel(&f, 3)[0].is_some());

    // Ohne Absorptionsfläche gibt es eine Leistung, aber keinen Pegel.
    let mut f = referenz();
    let mut liste = schallauftraege();
    liste.remove(7);
    f.weiter(&liste);
    let s = f.w.schall.as_ref().unwrap();
    nah(s.auslass(3).unwrap().leistung[0], 38.67824040619844);
    assert_eq!(s.auslass(3).unwrap().pegel, [None; 8]);
    assert!(hat(&f, true, "Die Absorptionsfläche fehlt"));
}

/// Ohne Quelle und bei anderer Luftmenge bleibt das Ergebnis offen.
#[test]
fn quelle_und_luftmenge_gehoeren_zum_kennwert() {
    let mut f = schallstrang();
    f.weiter(&[geraet(alle(LEISTUNG), 200.)]);
    assert_eq!(pegel(&f, 3), [None; 8]);
    assert!(hat(
        &f,
        true,
        "gilt für 200,0 m³/h, vorhanden sind 180,0 m³/h"
    ));

    f.weiter(&[geraet(alle(LEISTUNG), 180.)]);
    assert!(pegel(&f, 3)[0].is_some());
    f.weiter(&[gitter(&Gitter {
        menge: 60.,
        ..gitter_3()
    })]);
    assert_eq!(pegel(&f, 3), [None; 8]);
    assert!(pegel(&f, 4)[0].is_some());
    assert!(hat(
        &f,
        true,
        "Das Strömungsgeräusch des Auslasses gilt für 60,0"
    ));

    let mut f = schallstrang();
    f.weiter(&[sch(Schallauftrag::Kanal {
        strecke: 7,
        daempfung: alle(KANAL_7),
        quelle: None,
    })]);
    assert_eq!(pegel(&f, 4), [None; 8]);
    assert!(hat(&f, true, "Quelle zu Dämpfung des Kanals"));
    // Der andere Raum ist davon nicht betroffen.
    nah(pegel(&f, 3)[0], 38.975062547467125);
}

/// Ein zulässiger Pegel kommt aus dem Projekt und nur mit Quelle.
#[test]
fn grenzwert_aus_dem_projekt() {
    let mut f = schallstrang();
    f.weiter(&[grenze(ARBEITEN, 35.), grenze(GAESTE, 35.)]);
    let (r, _) = raeume(&f);
    nah(r.raum(ARBEITEN).unwrap().reserve, 35. - 34.552930109981006);
    nah(r.raum(GAESTE).unwrap().reserve, 35. - 36.05415962575935);
    let text = r.text();
    assert!(text.contains("Schallpegel im Raum über alle Stränge"));
    assert!(text.contains("34,6\t35,0\t0,4") && text.contains("36,1\t35,0\t−1,1"));

    f.weiter(&[sch(Schallauftrag::Grenze {
        raum: ARBEITEN.into(),
        wert: Some(35.),
        quelle: None,
    })]);
    let (r, _) = raeume(&f);
    let raum = r.raum(ARBEITEN).unwrap();
    assert_eq!(raum.reserve, None);
    nah(raum.bewertet, 34.552930109981006);
    assert!(raum
        .offen
        .iter()
        .any(|t| t.contains("Quelle zum Grenzwert")));
    f.weiter(&[sch(Schallauftrag::Grenze {
        raum: ARBEITEN.into(),
        wert: None,
        quelle: None,
    })]);
    assert!(raeume(&f).0.raum(ARBEITEN).unwrap().offen.is_empty());
}

/// Zu- und Abluft im selben Raum. Zwei gleiche Pegel ergeben drei Dezibel
/// mehr. Hat ein Strang keine Schallangaben, bleibt der Raum offen.
#[test]
fn raum_mit_zwei_straengen() {
    let mut f = schallstrang();
    // Der Abluftstrang wiederholt den Zuluftstrang mit eigenen Nummern.
    let mut ab = netz(
        &[
            (11, Geraet, 0., 0.),
            (12, Teil, 6., 0.),
            (13, Auslass, 6., 4.),
            (14, Auslass, 9., 0.),
        ],
        &[(15, 11, 12, 6.), (16, 12, 13, 4.), (17, 12, 14, 3.)],
    );
    ab.kennung = "ab-1".into();
    ab.name = "Abluft 01".into();
    ab.zuluft = false;
    f.lage.netze.push(ab);
    for r in f.l.raeume.values_mut() {
        r.abluft = r.zuluft.clone();
    }
    f.rechne();
    let (r, _) = raeume(&f);
    let raum = r.raum(ARBEITEN).unwrap();
    assert_eq!((raum.pegel, raum.bewertet), ([None; 8], None));
    assert!(raum.offen[0].contains("Abluft 01 hat keine Schallangaben"));

    let mut liste = vec![
        eckig(15, 200., 125.),
        eckig(16, 100., 100.),
        rund(17, 160., Some(0.015)),
        sch(Schallauftrag::Geraet {
            strang: "ab-1".into(),
            leistung: alle(LEISTUNG),
            menge: 180.,
            quelle: Some(quelle()),
        }),
        kanal(15, alle(KANAL)),
        sch(daempfer(15, alle(DAEMPFER), Some((alle(RAUSCHEN), 180.)))),
        kanal(16, alle(KANAL)),
        kanal(17, alle(KANAL_7)),
    ];
    liste.push(gitter(&Gitter {
        punkt: 13,
        ..gitter_3()
    }));
    liste.push(gitter(&Gitter {
        punkt: 14,
        ..gitter_4()
    }));
    f.weiter(&liste);
    let (r, _) = raeume(&f);
    let zwei = 10. * 2_f64.log10();
    let raum = r.raum(ARBEITEN).unwrap();
    nah(raum.bewertet, 34.552930109981006 + zwei);
    nah(raum.pegel[0], 38.975062547467125 + zwei);

    // Zwei gleiche Wege verschlechtern die Pegeldifferenz um drei Dezibel.
    f.weiter(&[paar(ARBEITEN, GAESTE, None)]);
    let (r, _) = raeume(&f);
    nah(r.paare[0].differenz[0], 66.9596873227228 - zwei);
}

/// Umlenkungen brauchen eine Schallangabe, Formteile ohne Strömungsgeräusch
/// einen Hinweis.
#[test]
fn umlenkung_und_formteile() {
    let n = netz(
        &[(1, Geraet, 0., 0.), (2, Teil, 6., 0.), (3, Auslass, 6., 4.)],
        &[(5, 1, 2, 6.), (6, 2, 3, 4.)],
    );
    let mut f = Fall::neu(
        lage(n, &[(ARBEITEN, 6., 4.)]),
        luft(&[(ARBEITEN, 72.)]),
        &[
            eckig(5, 100., 100.),
            eckig(6, 100., 100.),
            geraet(alle(LEISTUNG), 72.),
            kanal(5, alle(KANAL)),
            kanal(6, alle(KANAL)),
            gitter(&gitter_3()),
            absorption(ARBEITEN, alle(A_ARBEITEN)),
        ],
    );
    assert_eq!(pegel(&f, 3), [None; 8]);
    assert!(hat(&f, true, "An der Umlenkung bei Punkt 2 fehlt"));
    f.weiter(&[sch(Schallauftrag::Teil {
        strecke: 6,
        nummer: None,
        name: "Bogen".into(),
        teilart: Teilart::Formteil,
        punkt: Some(2),
        daempfung: alle([0., 0., 1., 2., 3., 3., 3., 3.]),
        geraeusch: None,
        quelle: Some(quelle()),
    })]);
    let s = f.w.schall.as_ref().unwrap();
    assert!(!s.befunde.iter().any(|b| b.offen), "{:?}", s.befunde);
    assert!(hat(&f, false, "Ohne Strömungsgeräusch gerechnet"));
    // 1000 Hz: 62 − 0,3 · 6 − 0,3 · 4 − 3 = 56 dB. Ohne Abzweig keine Teilung.
    nah(s.strecke(6).unwrap().leistung[4], 56.);
    // Beiwerte aus LUE-04 ohne Schallangabe werden genannt.
    f.weiter(&[teil(5, 1, "Klappe", 0.4, None, None)]);
    assert!(hat(&f, false, "Einzelwiderstände sind erfasst"));
}

#[test]
fn unpassende_auftraege_aendern_nichts() {
    let f = schallstrang();
    let nein = |a: Kanalauftrag, text: &str| {
        let e = anwenden(&[a], &f.lage, &f.l).map(|_| ()).unwrap_err();
        assert!(e.contains(text), "{e}");
    };
    nein(geraet([None; 8], 180.), "mindestens einem Oktavband");
    nein(geraet(alle(LEISTUNG), 0.), "Luftmenge");
    nein(kanal(9, alle(KANAL)), "Strecke 9");
    nein(kanal(5, alle([-1.; 8])), "Dämpfung in dB/m");
    nein(paar(ARBEITEN, ARBEITEN, None), "verschiedene Räume");
    nein(absorption("Keller", alle(A_GAESTE)), "fehlt im Modell");
    nein(absorption(GAESTE, alle([0.; 8])), "Absorptionsfläche");
    nein(
        sch(Schallauftrag::TeilEntfernen {
            strecke: 5,
            nummer: 4,
        }),
        "Schallteil 4",
    );
    let zweimal = [paar(ARBEITEN, GAESTE, None), paar(ARBEITEN, GAESTE, None)];
    assert!(anwenden(&zweimal, &f.lage, &f.l).is_err());
}

#[test]
fn acht_werte_lesen() {
    let l = |t: &str| oktaven_lesen(t, "Dämpfung");
    assert_eq!(l("  ").unwrap(), None);
    let soll = [
        Some(4.),
        Some(8.5),
        None,
        Some(1.),
        Some(2.),
        Some(3.),
        None,
        Some(0.),
    ];
    assert_eq!(l("4; 8,5; –; 1; 2; 3; -; 0").unwrap(), Some(soll));
    assert_eq!(l("4\t8,5\toffen\t1\t2\t3\t\t0").unwrap(), Some(soll));
    assert_eq!(l("1 2 3 4 5 6 7 8").unwrap().unwrap()[7], Some(8.));
    assert!(l("1; 2; 3").unwrap_err().contains("acht Werte"));
    assert!(l("1; 2; 3; 4; 5; 6; 7; x").is_err());
}

/// Der Agent nutzt dieselbe Operation: Vorschau, Übernahme als ein Schritt,
/// Rücknahme, Speichern und Laden. Ohne Schall bleibt die Datei wie bisher.
#[test]
fn auftrag_des_agenten_im_projekt() {
    let mut t = Tisch::neu();
    let vorher = t.p.book.lueftung.clone();
    assert!(!serde_json::to_string(&vorher).unwrap().contains("schall"));
    t.p.kanal_json(
        r#"{"auftrag":"schall","angabe":{"art":"geraet","strang":"zu-1","menge":80,
            "leistung":[70,72,68,65,62,58,null,45],
            "quelle":{"titel":"Beispieldatenblatt","stand":"Index A"}}}"#,
    )
    .unwrap();
    t.p.kanal_json(
        r#"{"auftrag":"schall","angabe":{"art":"kanal","strecke":5,"daempfung":[1,1,1,1,1,1,1,1]}}"#,
    )
    .unwrap();
    assert!(t
        .p
        .kanal_json(r#"{"auftrag":"schall","angabe":{"art":"kanal","strecke":5,"daempfung":[1]}}"#)
        .is_err());
    assert_eq!(t.p.book.lueftung, vorher);
    assert_eq!(t.p.luft.kanaele.entwurf.len(), 2);
    t.p.kanal_uebernehmen().unwrap();
    let gesetzt = t.p.book.lueftung.clone();
    assert_eq!(gesetzt.eingabe, vorher.eingabe + 1);
    assert_eq!(
        gesetzt.kanaele.schall.geraete["zu-1"].geraeusch.werte[6],
        None
    );
    let (_, geladen) = decode(encode(&t.p.doc, &t.p.book).as_bytes()).unwrap();
    assert_eq!(geladen.lueftung, gesetzt);
    t.p.history(false);
    assert_eq!(t.p.book.lueftung, vorher);
    t.p.history(true);
    assert_eq!(t.p.book.lueftung, gesetzt);
}

/// Mit Maus und Tastatur eingeben, vormerken und übernehmen.
#[test]
fn schall_im_fenster_eintragen() {
    let mut t = Tisch::neu();
    t.klick("Schall");
    assert_eq!(t.p.luft.kanaele.reiter, Reiter::Schall);
    t.fuelle("etwa Datenblatt oder Plan", "Beispieldatenblatt");
    t.fuelle("Datum oder Index", "Index A");
    t.fuelle("Gerät 63 bis 8000 Hz", "70; 72; 68; 65; 62; 58; 52; 45");
    t.fuelle("Gerät m³/h", "80");
    t.klick("Schallleistung vormerken");
    let f = &t.p.luft.kanaele;
    assert_eq!(f.entwurf.len(), 1, "{:?}", f.felder.fehler);

    let bild = t.p.luft.kanaele.bild.clone().unwrap();
    let z = &bild.werte.as_ref().unwrap().strecken[0];
    t.klick(&format!(
        "Strecke {} · {} → {}",
        z.id, z.enden[0], z.enden[1]
    ));
    assert_eq!(t.p.luft.kanaele.wahl, Some(Wahl::Strecke(z.id)));
    t.fuelle(
        "Kanal 63 bis 8000 Hz",
        "0,5; 0,5; 0,4; 0,3; 0,3; 0,3; 0,3; 0,3",
    );
    t.klick("Kanaldämpfung vormerken");
    let f = &t.p.luft.kanaele;
    assert_eq!(f.entwurf.len(), 2, "{:?}", f.felder.fehler);
    assert!(t.p.book.lueftung.kanaele.schall.is_empty());

    t.klick("Übernehmen");
    let s = &t.p.book.lueftung.kanaele.schall;
    assert_eq!(s.geraete["zu-1"].geraeusch.menge, 80.);
    assert_eq!(
        s.strecken[&z.id].kanal.as_ref().unwrap().werte[0],
        Some(0.5)
    );
    assert!(s.geraete["zu-1"].beleg.quelle.is_some());
    let texte = t.grundriss();
    let zahl = texte.iter().filter(|x| x.contains("Schall offen")).count();
    assert_eq!(zahl, 2, "{texte:?}");
    t.p.history(false);
    assert!(t.p.book.lueftung.kanaele.schall.is_empty());
}
