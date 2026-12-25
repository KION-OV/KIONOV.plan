//! SAN-03 · Zirkulation. Alle Werte sind frei gewählt und synthetisch.
//! Bericht: Plan-Rust/Test/SAN-03/Zirkulation.md
use super::bedienung::{Tisch, GROSS, NULL};
use super::modell::{eingaben, plan_in};
use super::*;
use crate::rechnung::{Rechenstand, Zustand};
use crate::trinkwasser::block::{Block, Stufe};
use crate::trinkwasser::fenster::{Reiter, Tat};
use crate::trinkwasser::kreis::{auswerten as kreis, modell, Ergebnis, VERFAHREN};
use crate::trinkwasser::warmwasser::{self, Warm};
use eframe::egui::{Context, Shape};

fn block(angaben: &[(&str, f64)]) -> Block {
    let mut b = Block::default();
    for (k, v) in angaben {
        b.angaben.insert(k.to_string(), angabe(*v));
    }
    b
}
fn wasser() -> Block {
    block(&[
        ("kalt", 10.),
        ("heiss", 60.),
        ("dichte", 1000.),
        ("waerme", 4.2),
        ("grenze", 3.),
    ])
}
/// Strecken 7, 9, 10 und 11 haben einen Rücklauf, der kurze Stich 8 nicht.
pub(super) fn kreisdaten() -> Block {
    let mut b = block(&[
        ("abfall", 5.),
        ("mindest", 55.),
        ("umgebung", 20.),
        ("u_vor", 0.2),
        ("u_rueck", 0.25),
        ("geraete", 5000.),
    ]);
    b.wahl.insert("rohr".into(), "R10".into());
    b.bezug = ["7", "9", "10", "11"].map(String::from).into();
    b
}
pub(super) fn ruecklaufrohr() -> Rohr {
    let punkt = |menge, gefaelle| Stuetzpunkt { menge, gefaelle };
    Rohr {
        bezeichnung: "Rücklauf".into(),
        innen: 10.,
        kennlinie: vec![punkt(0., 0.), punkt(50., 100.), punkt(200., 1000.)],
        quelle: quelle(),
    }
}
fn mit(kreis: Block) -> Kennwerte {
    let mut k = kennwerte(&netz(0., 4.));
    k.rohre.insert("R10".into(), ruecklaufrohr());
    let w = Warm {
        wasser: wasser(),
        kreis,
        ..Default::default()
    };
    k.warm.insert(1, w);
    k.pruefe().unwrap();
    k
}
fn ergebnis(k: &Kennwerte) -> Ergebnis {
    let n = netz(0., 4.);
    kreis(&n, &n.ordne(), k, "A").unwrap()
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

/// Je Meter gehen (0,2 + 0,25) · 40 K = 18 W verloren, auf 34 m also 612 W.
/// 612 / (4 200 000 · 5) = 0,0000291429 m³/s = 104,914 l/h.
#[test]
fn volumenstrom_und_aufteilung_stimmen_mit_der_handrechnung() {
    let e = ergebnis(&mit(kreisdaten()));
    for (s, w) in [(7, 180.), (9, 270.), (10, 90.), (11, 72.)] {
        gleich(wert(&e, &format!("last_{s}.last")), w);
    }
    gleich(wert(&e, "umlauf.last"), 612.);
    gleich(wert(&e, "umlauf.volumenstrom"), 0.104_914_285_714_285_71);
    // Am Abzweig teilt sich der Strom im Verhältnis 90 zu 72.
    for (s, q) in [
        (7, 104.914_285_714_285_71),
        (9, 104.914_285_714_285_71),
        (10, 58.285_714_285_714_285),
        (11, 46.628_571_428_571_426),
    ] {
        gleich(wert(&e, &format!("strom_{s}.volumenstrom")) * 1000., q);
    }
}

/// Referenz außerhalb des Programms: exponentielle Abkühlung, von Hand
/// aufgestellt und mit einem schrittweisen Verfahren gegengeprüft.
#[test]
fn temperaturen_und_verlustleistung_stimmen_mit_der_referenz() {
    let e = ergebnis(&mit(kreisdaten()));
    for (bezug, t) in [
        ("vorlauf_7.temperatur", 59.351_716_089_718_01),
        ("vorlauf_9.temperatur", 58.398_937_153_306_57),
        ("vorlauf_10.temperatur", 57.838_378_756_270_615),
        ("vorlauf_11.temperatur", 57.838_378_756_270_615),
        ("ruecklauf_10.temperatur", 57.149_174_330_120_665),
        ("ruecklauf_9.temperatur", 56.028_283_786_242_78),
        ("ruecklauf_7.temperatur", 55.299_876_103_383_816),
        ("bilanz.ruecklauftemperatur", 55.299_876_103_383_816),
    ] {
        gleich(wert(&e, bezug), t);
    }
    let leistung = wert(&e, "bilanz.verlustleistung");
    gleich(leistung, 575.295_164_945_820_8);
    // Die Leistung am Erwärmer ist die Summe aller Leitungsverluste.
    let summe = e
        .zwischenwert("bilanz", "summe_der_leitungsverluste")
        .unwrap();
    gleich(leistung, summe);
    assert!(!meldet(&e, Stufe::Warnung, "Rücklauftemperatur"));
}

/// Gegenprobe mit 20 000 Schritten je Leitung statt der Exponentialfunktion.
#[test]
fn schrittweise_abkuehlung_kommt_auf_dieselbe_ruecklauftemperatur() {
    let e = ergebnis(&mit(kreisdaten()));
    let leitung = |mut t: f64, u: f64, l: f64, liter: f64| {
        let m = 4_200_000. * liter / 3.6e6;
        for _ in 0..20_000 {
            t -= u * l / 20_000. * (t - 20.) / m;
        }
        t
    };
    let (ganz, fern, oben) = (612. / 5.833_333_333_333_333, 58.285_714, 46.628_571);
    let abzweig = leitung(leitung(60., 0.2, 10., ganz), 0.2, 15., ganz);
    let strang = |l: f64, q: f64| leitung(leitung(abzweig, 0.2, l, q), 0.25, l, q);
    let misch = (fern * strang(5., fern) + oben * strang(4., oben)) / (fern + oben);
    let ende = leitung(leitung(misch, 0.25, 15., ganz), 0.25, 10., ganz);
    let t = wert(&e, "bilanz.ruecklauftemperatur");
    assert!((t - ende).abs() < 1e-3, "{t} statt {ende}");
}

/// Die Auslegung liegt auf der sicheren Seite: Kein Strang kühlt stärker ab
/// als zugelassen, gleich wie gut gedämmt ist.
#[test]
fn temperaturabfall_bleibt_immer_im_zulaessigen_rahmen() {
    for u in [0.01, 0.1, 0.5, 2., 10.] {
        for abfall in [0.5, 5., 20.] {
            let mut b = kreisdaten();
            b.angaben.insert("u_vor".into(), angabe(u));
            b.angaben.insert("abfall".into(), angabe(abfall));
            let e = ergebnis(&mit(b));
            let kleinste = wert(&e, "bilanz.kleinste_temperatur");
            assert!(60. - kleinste <= abfall + 1e-9, "u {u}, Abfall {abfall}");
        }
    }
}

/// Strang „fern“: 4877,714 + 7316,571 + 910,476 Pa Reibung hin und zurück und
/// 42,018 Pa aus ζ = 4 in Strecke 7. Dazu 5000 Pa für Geräte.
#[test]
fn foerderdruck_folgt_dem_unguenstigsten_strang() {
    let e = ergebnis(&mit(kreisdaten()));
    let zeta = {
        let v = 0.104_914_285_714_285_71 / 3600. / (std::f64::consts::PI * 0.008 * 0.008);
        4. * 1000. * v * v / 2.
    };
    gleich(
        wert(&e, &format!("strang_{FERN}.verlust")),
        13_104.761_904_761_905 + zeta,
    );
    gleich(
        wert(&e, &format!("strang_{OBEN}.verlust")),
        12_670.933_333_333_332 + zeta,
    );
    gleich(
        wert(&e, "pumpe.foerderdruck"),
        18_104.761_904_761_905 + zeta,
    );
    // Der günstigere Strang wird um den Unterschied gedrosselt.
    let drossel = |id: u32| {
        e.zwischenwert("pumpe", &format!("drosselung_{id}"))
            .unwrap()
    };
    gleich(drossel(FERN), 0.);
    gleich(drossel(OBEN), 433.828_571_428_572);

    let mut b = kreisdaten();
    b.angaben.insert("pumpe".into(), angabe(15_000.));
    assert!(meldet(
        &ergebnis(&mit(b)),
        Stufe::Warnung,
        "Förderdruck 15,00 kPa"
    ));
}

#[test]
fn zu_kalter_ruecklauf_wird_mit_grund_gemeldet() {
    let mut b = kreisdaten();
    b.angaben.insert("mindest".into(), angabe(57.));
    let e = ergebnis(&mit(b));
    assert!(meldet(&e, Stufe::Warnung, "55,30 °C"));
    let mut b = kreisdaten();
    b.angaben.remove("mindest");
    let e = ergebnis(&mit(b));
    assert!(meldet(&e, Stufe::Warnung, "nicht eingetragen"));
}

#[test]
fn abweichung_an_einer_strecke_geht_vor() {
    let mut k = mit(kreisdaten());
    let eigen = block(&[("umgebung", 0.), ("laenge_rueck", 20.), ("zeta", 3.)]);
    let w = k.warm.get_mut(&1).unwrap();
    w.strecken.insert(7, eigen);
    k.pruefe().unwrap();
    let e = ergebnis(&k);
    // (0,2 · 10 + 0,25 · 20) · 60 K
    gleich(wert(&e, "last_7.last"), 420.);
    gleich(wert(&e, "last_9.last"), 270.);
}

#[test]
fn luecke_im_kreis_und_fehlende_angaben_bleiben_offen() {
    let mut b = kreisdaten();
    b.bezug.remove("9");
    let k = mit(b);
    let e = ergebnis(&k);
    assert!(e.stand.is_none());
    assert!(meldet(&e, Stufe::Offen, "Auch Strecke 9 auswählen"));
    // Mit Lücke zählt der ganze Weg weiter zum Wasserinhalt.
    let n = netz(0., 4.);
    let w = warmwasser::auswerten(&n, &n.ordne(), &k, "A").unwrap();
    gleich(w.wert(&format!("inhalt_{FERN}.leitungsweg")).unwrap(), 30.);

    for (weg, text) in [
        ("abfall", "Zulässiger Temperaturabfall fehlt"),
        ("umgebung", "Umgebungstemperatur fehlt"),
        ("u_vor", "Wärmedurchgang des Vorlaufs fehlt"),
        ("u_rueck", "Wärmedurchgang des Rücklaufs fehlt"),
    ] {
        let mut b = kreisdaten();
        b.angaben.remove(weg);
        let e = ergebnis(&mit(b));
        assert!(meldet(&e, Stufe::Offen, text), "{:?}", e.meldungen);
        assert_eq!(e.wert("bilanz.ruecklauftemperatur"), None);
    }
    // Ohne Rohr fehlt nur der Druck, die Temperaturen gelten.
    let mut b = kreisdaten();
    b.wahl.clear();
    let e = ergebnis(&mit(b));
    assert!(meldet(&e, Stufe::Offen, "Rücklauf · Rohr fehlt"));
    assert!(e.wert("bilanz.ruecklauftemperatur").is_some());
    assert_eq!(e.wert("pumpe.foerderdruck"), None);
    // Außerhalb der belegten Kennlinie wird nicht gerechnet.
    let mut b = kreisdaten();
    b.angaben.insert("abfall".into(), angabe(1.));
    let e = ergebnis(&mit(b));
    assert!(meldet(&e, Stufe::Offen, "außerhalb der belegten Kennlinie"));
    // Umgebung so warm wie das Wasser.
    let mut b = kreisdaten();
    b.angaben.insert("umgebung".into(), angabe(60.));
    let e = ergebnis(&mit(b));
    assert!(meldet(&e, Stufe::Offen, "nicht kälter"));
}

#[test]
fn zirkulation_verkuerzt_den_wasserinhalt_bis_zur_entnahme() {
    let n = netz(0., 4.);
    let k = mit(kreisdaten());
    let e = warmwasser::auswerten(&n, &n.ordne(), &k, "A").unwrap();
    // Nur der Stich 8 mit 2 m bleibt: 2 · 0,2010619 l.
    gleich(
        e.wert(&format!("inhalt_{NAH}.inhalt")).unwrap(),
        0.402_123_859_659_493_5,
    );
    gleich(e.wert(&format!("inhalt_{FERN}.inhalt")).unwrap(), 0.);
    assert!(!e.meldungen.iter().any(|m| m.text.contains("Zirkulation")));
}

#[test]
fn unbekanntes_rohr_und_fremde_strecken_werden_abgelehnt() {
    let mut k = mit(kreisdaten());
    k.rohre.remove("R10");
    assert!(k.pruefe().unwrap_err().contains("R10"));
    let mut p = plan_in(&Context::default());
    p.trinkwasser_ausfuehren(&eingaben()).unwrap();
    let mut b = kreisdaten();
    b.wahl.clear();
    b.bezug.insert("99".into());
    let v = Vorgang::Zirkulation {
        strang: 1,
        angabe: b,
    };
    assert!(p.trinkwasser_ausfuehren(&[v]).is_err());
    assert!(p.book.trinkwasser.warm.is_empty());
}

#[test]
fn laengere_strecke_macht_nur_abhaengiges_veraltet() {
    let n = netz(0., 4.);
    let o = n.ordne();
    let k = mit(kreisdaten());
    let baum = ergebnis(&k).baum;
    let mut s = Rechenstand::default();
    s.uebernehme(modell(&n, &k, &k.warm[&1], &baum, "A"))
        .unwrap();
    s.rechne(VERFAHREN).unwrap();
    assert_eq!(s.zustand("pumpe"), Some(&Zustand::Gueltig));
    // Längere Strecke im Modell: Last, Umlauf und alles dahinter.
    let mut neu = n.clone();
    neu.strecken.get_mut(&11).unwrap().laenge = 9.;
    assert_eq!(neu.ordne().zulauf, o.zulauf);
    let alt = s.wert("umlauf.volumenstrom").unwrap();
    let betroffen = s
        .uebernehme(modell(&neu, &k, &k.warm[&1], &baum, "A"))
        .unwrap();
    assert!(betroffen.contains("last_11") && betroffen.contains("bilanz"));
    assert!(!betroffen.contains("last_10"));
    assert_eq!(s.wert("umlauf.volumenstrom"), None);
    s.rechne(VERFAHREN).unwrap();
    // 90 W mehr bei 612 W
    gleich(
        s.wert("umlauf.volumenstrom").unwrap(),
        alt * (612. + 90.) / 612.,
    );
}

fn vorgaenge() -> Vec<Vorgang> {
    vec![
        Vorgang::Rohr {
            kennung: "R10".into(),
            rohr: ruecklaufrohr(),
        },
        Vorgang::Warmwasser {
            strang: 1,
            angabe: wasser(),
        },
        Vorgang::Zirkulation {
            strang: 1,
            angabe: kreisdaten(),
        },
    ]
}

#[test]
fn projekt_mit_zirkulation_speichern_laden_und_aufraeumen() {
    let mut p = plan_in(&Context::default());
    p.trinkwasser_ausfuehren(&eingaben()).unwrap();
    let vorher = p.book.trinkwasser.clone();
    for v in vorgaenge() {
        let json = serde_json::to_string(&v).unwrap();
        assert_eq!(Vorgang::aus_json(&json).unwrap(), v);
    }
    p.trinkwasser_ausfuehren(&vorgaenge()).unwrap();
    let text = crate::detail::encode(&p.doc, &p.book);
    let (d, b) = crate::detail::decode(text.as_bytes()).unwrap();
    assert_eq!(b.trinkwasser, p.book.trinkwasser);
    let bericht = String::from_utf8(dateien(&d, &b).remove(0).1).unwrap();
    assert!(bericht.contains("Zirkulation · Trinkwasser 01"));
    assert!(bericht.contains("Verlustleistung: 575,3 W"));
    // Ein Rohr im Rücklauf lässt sich nicht entfernen.
    let weg = Vorgang::RohrEntfernen {
        kennung: "R10".into(),
    };
    assert!(p.trinkwasser_ausfuehren(&[weg]).is_err());
    p.history(false);
    assert_eq!(p.book.trinkwasser, vorher);

    // Strecke 11 verschwindet mit ihrer Entnahmestelle aus dem Netz.
    p.trinkwasser_ausfuehren(&vorgaenge()).unwrap();
    let mut b = p.book.clone();
    b.network.probe_entfernen(OBEN);
    let d = p.doc.clone();
    p.try_commit_all(d, b, false).unwrap();
    p.trinkwasser_ausfuehren(&[Vorgang::Aufraeumen { strang: 1 }])
        .unwrap();
    let bezug = &p.book.trinkwasser.warm[&1].kreis.bezug;
    assert!(!bezug.contains("11") && bezug.contains("10"));
}

#[test]
fn zirkulation_im_fenster_auswaehlen_und_im_grundriss_zeigen() {
    let mut t = Tisch::neu(GROSS);
    let mut alle = eingaben();
    alle.extend(vorgaenge());
    t.p.trinkwasser_ausfuehren(&alle).unwrap();
    t.p.trinkwasser_oeffnen();
    t.klick("Zirkulation");
    assert_eq!(t.p.trinkwasser.reiter, Reiter::Zirkulation);
    assert!(t.sieht("105 l/h · Rücklauf 55,3 °C · Verlust 575 W · Pumpe 18,15 kPa"));
    t.klick("9 · 2 > 3");
    assert_eq!(t.p.trinkwasser.strecke, Some(9));
    // Der Rücklauf liegt gestrichelt neben der Strecke.
    let gestrichelt = |formen: Vec<Shape>| {
        formen
            .iter()
            .filter(|s| {
                matches!(s, Shape::LineSegment { points, .. }
                    if (points[0].y - NULL.y).abs() > 5. && points[0].y == points[1].y)
            })
            .count()
    };
    assert!(gestrichelt(t.grundriss()) > 10);
    t.p.trinkwasser_tat(Tat::Reiter(Reiter::Ergebnis));
    assert_eq!(gestrichelt(t.grundriss()), 0);
}

/// Abweichung an einer Strecke mit Klicks eintragen und übernehmen.
#[test]
fn abweichung_eintragen_und_uebernehmen() {
    let mut t = Tisch::neu(GROSS);
    let mut alle = eingaben();
    alle.extend(vorgaenge());
    t.p.trinkwasser_ausfuehren(&alle).unwrap();
    t.p.trinkwasser_oeffnen();
    t.p.trinkwasser_tat(Tat::Reiter(Reiter::Zirkulation));
    t.p.trinkwasser_tat(Tat::Strecke(7));
    t.klick("Nur Strecke 7");
    assert!(t.p.trinkwasser.warm.einzeln);
    t.fuelle("offen", "5");
    t.fuelle("etwa Datenblatt", "Synthetischer Prüffall");
    t.fuelle("Stand", "2026-12-23");
    t.klick("Vormerken");
    assert_eq!(t.p.trinkwasser.warm.maske.fehler, None);
    assert!(t.sieht("Vorschau · noch nicht übernommen"));
    t.klick("Übernehmen");
    let w = &t.p.book.trinkwasser.warm[&1];
    assert_eq!(w.strecken[&7].angaben["umgebung"], angabe(5.));
}
