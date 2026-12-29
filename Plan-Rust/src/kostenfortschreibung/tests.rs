//! PLN-10 · Prüfungen gegen `Test/PLN-10/Pruefblatt.csv`. Die Sollwerte sind
//! von Hand gerechnet. Der Wandkopf unter dem Dach kam nach dem ersten Lauf
//! dazu, siehe `Test/PLN-09/Bericht.md`. Alle Preise, Kurse und Budgets sind
//! erfunden.
use super::angaben::{Budget, Kostenkopf, Kurs, Lage, WAEHRUNG};
use super::auftrag::{stand_heute, vergleich, Auftrag};
use super::fenster::{betrag_lesen, kurs_lesen, Reiter};
use super::vergleich::{vergleichen as gegen, Anteile, Art, Posten, Vergleich};
use super::{ausgabe, FACHAUFTRAG};
use crate::agent::fachauftraege::probe::{ablauf, Fall};
use crate::app::{Plan, WARNUNG};
use crate::fensterprobe::kostenstandbild::{
    aenderung_zeigen, eigene_preise, festhalten, frueher, ohne_nordfenster, spaeter, FENSTER, FRUEHER, HOLZWAND,
};
use crate::leistungsverzeichnis::{
    angaben::{Stand, Standposition, Standteil},
    lesen, Gewerk, Verzeichnis,
};
use crate::mitrechnung::{
    kosten::{self, auftrag as preise, katalog::Katalog, Fremd},
    mengenliste::{Einheit, Speicher},
    Abbruch, Abstand, Modellstand, Rechner,
};
use crate::referenzgebaeude::pruefung::{vergleichen, Masse};
use crate::referenzgebaeude::{ausfuehren, leer};
use crate::referenzwohnhaus::{NAME, NEUBAU};
use crate::richtpreise::probe;
use eframe::egui::{Context, Shape};
use serde_json::json;
use std::collections::BTreeMap;

const PRUEFBLATT: &str = include_str!("../../Test/PLN-10/Pruefblatt.csv");
const TAG: &str = "2026-12-29";

/// Zeilen des Prüfblatts, deren Kennung mit `gruppe` beginnt.
fn blatt_mit(gruppe: char) -> &'static str {
    let kopf = PRUEFBLATT.lines().next().unwrap();
    let hier = PRUEFBLATT.lines().skip(1).filter(|z| z.starts_with(gruppe));
    let text: Vec<&str> = std::iter::once(kopf).chain(hier).collect();
    assert!(text.len() > 1);
    Box::leak(text.join("\n").into_boxed_str())
}
fn euro(cent: i64) -> f64 {
    cent as f64 / 100.
}
fn haus() -> Box<Plan> {
    let mut p = leer(NAME);
    ausfuehren(&mut p, &NEUBAU).unwrap();
    p
}
fn posten<'a>(v: &'a Vergleich, name: &str) -> &'a Posten {
    v.posten.iter().find(|p| p.kurztext.contains(name)).unwrap_or_else(|| panic!("{name} fehlt"))
}
/// Die Regel gilt auf jeder Ebene: Bauteil, Position, Gewerk und Summe.
#[track_caller]
fn geht_auf(v: &Vergleich) {
    assert_eq!(v.anteile.summe(), v.bis.kosten.netto - v.von.kosten.netto);
    assert_eq!(v.posten.iter().map(|p| p.anteile.summe()).sum::<i64>(), v.anteile.summe());
    assert_eq!(v.gewerke().iter().map(|g| g.1.summe()).sum::<i64>(), v.anteile.summe());
    for p in &v.posten {
        assert_eq!(p.teile.iter().map(|t| t.anteile.summe()).sum::<i64>(), p.anteile.summe(), "{}", p.kurztext);
        for t in &p.teile {
            // Ein Betrag je Seite, sonst ist es eine Lücke.
            let c = |b: Option<super::vergleich::Betrag>| b.and_then(|b| b.cent);
            assert_eq!(t.anteile.summe(), c(t.neu).unwrap_or(0) - c(t.alt).unwrap_or(0), "{}", t.name);
        }
    }
    let (x, y) = (&v.von.kosten, &v.bis.kosten);
    assert_eq!(v.gesamt(), y.netto + v.zuschlaege.neu - x.netto - v.zuschlaege.alt);
}

/// Position mit ihren Bauteilen: Kennung und Menge.
struct Zeile<'a> {
    schluessel: &'a str,
    name: &'a str,
    einheit: Einheit,
    preis: Option<f64>,
    fremd: Option<Fremd>,
    teile: &'a [(&'a str, f64)],
}
fn zeile<'a>(schluessel: &'a str, name: &'a str, preis: Option<f64>, teile: &'a [(&'a str, f64)]) -> Zeile<'a> {
    Zeile { schluessel, name, einheit: Einheit::Quadratmeter, preis, fremd: None, teile }
}
fn stand(name: &str, zeilen: &[Zeile]) -> Stand {
    let mut netto = 0;
    let mut position = |z: &Zeile| {
        let teil = |(k, menge): &(&str, f64)| {
            let cent = z.preis.map(|p| kosten::cent(menge * p));
            netto += cent.unwrap_or(0);
            let t = Standteil { name: (*k).into(), geschoss: "EG".into(), menge: Some(*menge), cent, lage: None };
            ((*k).to_owned(), t)
        };
        Standposition {
            schluessel: z.schluessel.into(),
            gewerk: Gewerk::Weitere,
            kurztext: z.name.into(),
            einheit: z.einheit,
            preis: z.preis,
            fremd: z.fremd.clone(),
            quelle: "Erfundener Prüfpreis".into(),
            teile: z.teile.iter().map(teil).collect::<BTreeMap<_, _>>(),
        }
    };
    let positionen = zeilen.iter().map(&mut position).collect();
    let kosten = Kostenkopf {
        waehrung: WAEHRUNG.into(),
        netto,
        nebenkosten: None,
        mwst: None,
        preisstand: None,
        variante: None,
        haus: None,
    };
    Stand { name: name.into(), datum: TAG.into(), kosten: Some(kosten), positionen }
}
fn franken(preis: f64, kurs: f64) -> Option<Fremd> {
    Some(Fremd { waehrung: "CHF".into(), preis, kurs: Some(kurs) })
}

#[test]
fn handrechnung_mit_entfallener_neuer_und_offener_position() {
    use Einheit::{Meter, Stueck};
    let alt = stand(
        "Damals",
        &[
            zeile("einzel|fenster|400.0000", "Fenster", Some(400.), &[("f1", 10.)]),
            zeile("eigen|wand", "Wand", Some(90.), &[("w1", 50.), ("w2", 30.)]),
            Zeile { einheit: Stueck, ..zeile("eigen|vordach", "Vordach", Some(1800.), &[("v1", 1.)]) },
            Zeile { fremd: franken(100., 1.05), ..zeile("einzel|stein|100.0000 CHF", "Naturstein", Some(105.), &[("n1", 5.)]) },
            Zeile { einheit: Stueck, ..zeile("typ|treppe", "Treppe", None, &[("t1", 1.)]) },
            Zeile { einheit: Meter, ..zeile("typ|gelaender", "Geländer", None, &[("g1", 6.5)]) },
        ],
    );
    let neu = stand(
        "Später",
        &[
            zeile("einzel|fenster|450.0000", "Fenster", Some(450.), &[("f1", 12.)]),
            zeile("eigen|wand", "Wand", Some(90.), &[("w1", 46.5), ("w2", 30.)]),
            Zeile { einheit: Stueck, ..zeile("eigen|markise", "Markise", Some(650.), &[("m1", 2.)]) },
            Zeile { fremd: franken(110., 1.1), ..zeile("einzel|stein|110.0000 CHF", "Naturstein", Some(121.), &[("n1", 6.)]) },
            Zeile { einheit: Stueck, ..zeile("eigen|treppe", "Treppe aus Holz", Some(5200.), &[("t1", 1.)]) },
            Zeile { einheit: Meter, ..zeile("typ|gelaender", "Geländer", None, &[("g1", 6.5)]) },
        ],
    );
    let v = gegen(&alt, &neu).unwrap();
    geht_auf(&v);
    let a = |name: &str| posten(&v, name).anteile;
    vergleichen(
        blatt_mit('T'),
        Masse::from([
            ("T1", euro(v.von.kosten.netto)),
            ("T2", euro(v.bis.kosten.netto)),
            ("T3", euro(a("Fenster").menge)),
            ("T4", euro(a("Fenster").preis)),
            ("T5", euro(a("Wand").menge)),
            ("T6", euro(a("Vordach").entfallen)),
            ("T7", euro(a("Markise").neu)),
            ("T8", euro(a("Naturstein").menge)),
            ("T9", euro(a("Naturstein").preis)),
            ("T10", euro(a("Naturstein").kurs)),
            ("T11", euro(a("Treppe").luecke)),
            ("T12", euro(v.anteile.summe())),
            ("T13", euro(v.anteile.vergleichbar())),
            ("T14", v.offen_neu() as f64),
        ]),
    );
    // Nur Anteile, die es auch gibt.
    assert_eq!(a("Wand"), Anteile { menge: -31_500, ..Default::default() });
    assert_eq!(posten(&v, "Wand").teile.len(), 1);
    assert_eq!((posten(&v, "Vordach").art, posten(&v, "Markise").art), (Art::Entfallen, Art::Neu));
    // Die Treppe ist nicht neu. Ihr Preis war offen und steht nur einmal da.
    let treppe = posten(&v, "Treppe");
    assert_eq!((treppe.art, treppe.offen_alt, treppe.offen_neu), (Art::Geaendert, 1, 0));
    assert_eq!(v.posten.iter().filter(|p| p.kurztext.contains("Treppe")).count(), 1);
    // Das Geländer bleibt sichtbar offen und hat nirgends einen Betrag.
    let g = posten(&v, "Geländer");
    assert_eq!((g.anteile, g.offen_alt, g.offen_neu), (Anteile::default(), 1, 1));
    assert_eq!(g.neu.as_ref().unwrap().cent, None);
    // Rückwärts dreht sich nur die Summe um, die Regel gilt weiter.
    let r = gegen(&neu, &alt).unwrap();
    geht_auf(&r);
    assert_eq!(r.anteile.summe(), -v.anteile.summe());
    assert_eq!(posten(&r, "Treppe").offen_neu, 1);
}

#[test]
fn weitere_bauteile_und_runden_gehen_auf_den_cent_auf() {
    // Drittel und halbe Cent, dazu ein neues und ein entferntes Bauteil in
    // derselben Position.
    let alt = stand("A", &[zeile("einzel|x|33.3333", "Putz", Some(33.3333), &[("a", 1. / 3.), ("b", 2.005), ("c", 0.015)])]);
    let neu = stand("B", &[zeile("einzel|x|35.1111", "Putz", Some(35.1111), &[("a", 2. / 3.), ("b", 2.005), ("d", 1.115)])]);
    let v = gegen(&alt, &neu).unwrap();
    geht_auf(&v);
    let p = posten(&v, "Putz");
    let teil = |k: &str| p.teile.iter().find(|t| t.teil == k).unwrap();
    // Gleiche Menge: alles ist Preis. Neues Bauteil: Menge zum alten Preis.
    assert_eq!(teil("b").anteile.menge, 0);
    assert_eq!(teil("d").anteile.menge, kosten::cent(1.115 * 33.3333));
    assert_eq!((teil("d").art, teil("c").art), (Art::Neu, Art::Entfallen));
    assert_eq!(teil("c").anteile.menge, -kosten::cent(0.015 * 33.3333));
    assert_eq!((p.art, p.anteile.neu, p.anteile.entfallen), (Art::Geaendert, 0, 0));
    assert!(gegen(&alt, &alt).unwrap().posten.is_empty());
    // Eine neue Währung ist ein neuer Preis, kein Kurs.
    let chf = stand("C", &[Zeile { fremd: franken(30., 1.1), ..zeile("einzel|x|30.0000 CHF", "Putz", Some(33.), &[("b", 2.005)]) }]);
    let v = gegen(&alt, &chf).unwrap();
    geht_auf(&v);
    assert_eq!(v.anteile.kurs, 0);
    assert!(posten(&v, "Putz").hinweise.iter().any(|h| h.contains("andere")));
}

#[test]
fn fehlender_preis_in_einer_anderen_position_ist_keine_ersparnis() {
    // Ohne Preisverzeichnis fehlt der Kennung die Dicke. Dasselbe Bauteil steht
    // dann unter einem anderen Schlüssel.
    let alt = stand("A", &[zeile("kodex|x|m²|120", "Wand", Some(50.), &[("a", 2.)]), zeile("typ|y", "Y", None, &[("b", 1.)])]);
    let neu = stand("B", &[zeile("kodex|x|m²", "Wand", None, &[("a", 2.)]), zeile("ungeklaert|y", "Y", None, &[("b", 1.)])]);
    for (x, y, luecke) in [(&alt, &neu, -10_000), (&neu, &alt, 10_000)] {
        let v = gegen(x, y).unwrap();
        geht_auf(&v);
        assert_eq!(v.anteile, Anteile { luecke, ..Default::default() });
        // Jede Position steht einmal da, keine gilt als neu oder entfallen.
        assert_eq!(v.posten.iter().map(|p| p.art).collect::<Vec<_>>(), [Art::Geaendert; 2]);
        assert_eq!((v.offen_alt(), v.offen_neu()), if luecke < 0 { (1, 2) } else { (2, 1) });
        assert!(posten(&v, "Y").nur_offen());
    }
    // Ein zweiter Preis am selben Bauteil, der noch fehlt, ist neu und offen.
    let mehr = stand("C", &[zeile("eigen|a", "Wand", Some(50.), &[("a", 2.)]), zeile("eigen|b", "Anstrich", None, &[("a", 2.)])]);
    let nur = stand("D", &[zeile("eigen|a", "Wand", Some(50.), &[("a", 2.)])]);
    let v = gegen(&nur, &mehr).unwrap();
    assert_eq!((v.posten.len(), v.posten[0].art, v.offen_neu(), v.anteile.summe()), (1, Art::Neu, 1, 0));
}

#[test]
fn unvergleichbare_staende_werden_nicht_verrechnet() {
    let a = stand("A", &[zeile("eigen|x", "X", Some(1.), &[("a", 1.)])]);
    let mut b = stand("B", &[zeile("eigen|x", "X", Some(1.), &[("a", 1.)])]);
    b.kosten.as_mut().unwrap().waehrung = "CHF".into();
    assert!(gegen(&a, &b).unwrap_err().contains("Währungen"));
    b.kosten.as_mut().unwrap().waehrung = WAEHRUNG.into();
    b.kosten.as_mut().unwrap().haus = Some(super::angaben::Haus { kennung: "haus-2".into(), name: "Haus B".into() });
    assert!(gegen(&a, &b).unwrap_err().contains("Haus B"));
    b.kosten = None;
    assert!(gegen(&b, &a).unwrap_err().contains("nur Mengen"));
}

#[test]
fn fensterpreis_und_wandflaeche_zugleich_am_referenzhaus() {
    let mut p = haus();
    frueher(&mut p);
    let auf = |n| preise::Auftrag::Aufschlaege { nebenkosten: Some(n), mehrwertsteuer: Some(10.) };
    p.baukosten_aendern(&auf(8.)).unwrap();
    festhalten(&mut p, FRUEHER);
    spaeter(&mut p);
    p.baukosten_aendern(&auf(10.)).unwrap();
    let v = vergleich(&p.doc, &p.book, None, None).unwrap();
    geht_auf(&v);
    // Je Fensterart gibt es eine Position. Das Prüfblatt zählt alle zusammen.
    let fenster: Vec<_> = v.posten.iter().filter(|p| p.kurztext.contains(FENSTER)).collect();
    let alle = |wert: fn(&Posten) -> i64| euro(fenster.iter().map(|p| wert(p)).sum());
    let w = posten(&v, HOLZWAND);
    let summe = |s: &Option<super::vergleich::Seite>| euro(s.as_ref().unwrap().cent.unwrap());
    vergleichen(
        blatt_mit('H'),
        Masse::from([
            ("H1", alle(|p| p.alt.as_ref().unwrap().cent.unwrap())),
            ("H2", alle(|p| p.neu.as_ref().unwrap().cent.unwrap())),
            ("H3", alle(|p| p.anteile.menge)),
            ("H4", alle(|p| p.anteile.preis)),
            ("H5", summe(&w.alt)),
            ("H6", euro(w.anteile.menge)),
            ("H7", euro(posten(&v, "Anstrich").anteile.neu)),
            ("H8", euro(posten(&v, "Schutzfolie").anteile.entfallen)),
            ("H9", euro(v.von.kosten.netto)),
            ("H10", euro(v.bis.kosten.netto)),
            ("H11", euro(v.anteile.summe())),
        ]),
    );
    let z = v.zuschlaege;
    vergleichen(
        blatt_mit('Z'),
        Masse::from([
            ("Z1", euro(z.alt)),
            ("Z2", euro(z.neu)),
            ("Z3", euro(z.folge)),
            ("Z4", euro(z.satz)),
            ("Z5", euro(v.gesamt())),
        ]),
    );
    // Der Holzwandpreis ist gleich, also gibt es dort nur eine Mindermenge an
    // genau einer Wand. Die Trennwand hat keinen Preis und bleibt offen.
    assert_eq!((w.anteile.preis, w.teile.len()), (0, 1));
    assert!(v.offen_neu() > 0 && v.anteile.luecke == 0);
    assert!(posten(&v, "Schutzfolie").hinweise.iter().any(|h| h.contains("Anstrich")));
}

fn erfunden(fenster: i64) -> Katalog {
    let zeile = |stamm, einheit, cent| probe::Zeile {
        stamm,
        gruppe: ["Prüfgruppe", "Gruppo di prova"],
        haupt: ["Prüfposition", "Voce di prova"],
        kurz: ["erfunden", "di prova"],
        lang: ["erfunden", "di prova"],
        einheit,
        cent,
        umweltkriterien: false,
        analyse: None,
    };
    let z = [zeile("03.05.02.01.A", ["m2", "m2"], fenster), zeile("99.01.01.01.A", ["St", "cad"], 100)];
    probe::bauen(2026, &z).unwrap()
}
fn lv(p: &Plan, k: Option<&Katalog>) -> Verzeichnis {
    let g = kosten::gebaeude(&mut Speicher::default(), &p.doc, &p.book, k, &Abbruch::default()).unwrap();
    lesen(&p.doc, &p.book, &g, k)
}

#[test]
fn stand_bleibt_bei_einem_neuen_preisverzeichnis_gleich() {
    let mut p = haus();
    let (alt, neu) = (erfunden(48_000), erfunden(49_000));
    let s = Stand::mit_kosten("Vorentwurf", TAG, &lv(&p, Some(&alt)), &p.book, None);
    let k = s.kosten.clone().unwrap();
    assert!(k.netto > 0 && k.preisstand.is_some());
    p.book.costs.leistungen.festhalten(s.clone()).unwrap();
    p.book.costs.validate().unwrap();
    let text = crate::detail::encode(&p.doc, &p.book);
    // Amtliche Texte stehen auch jetzt nicht im Projekt.
    assert!(!text.contains("di prova"));
    let (_, b) = crate::detail::decode(text.as_bytes()).unwrap();
    assert!(b.costs == p.book.costs);
    // Mit dem neuen Preisverzeichnis ändert sich nur die heutige Seite.
    let heute = Stand::mit_kosten("Heute", TAG, &lv(&p, Some(&neu)), &p.book, None);
    let v = gegen(b.costs.leistungen.stand("Vorentwurf").unwrap(), &heute).unwrap();
    geht_auf(&v);
    assert_eq!(v.von.kosten, k);
    assert_eq!((v.anteile.menge, v.anteile.neu, v.anteile.entfallen, v.anteile.luecke), (0, 0, 0, 0));
    assert!(v.anteile.preis > 0);
    // Ohne Preisverzeichnis fehlen heute alle Beträge. Das ist keine Ersparnis.
    let ohne = Stand::mit_kosten("Heute", TAG, &lv(&p, None), &p.book, None);
    let v = gegen(&s, &ohne).unwrap();
    geht_auf(&v);
    assert_eq!((v.anteile.vergleichbar(), v.anteile.luecke), (0, -k.netto));
}

#[test]
fn aeltere_staende_und_dateien_bleiben_lesbar() {
    let text = r#"{"name":"Alt","datum":"2026-12-28","positionen":[{"schluessel":"eigen|x","gewerk":"fenster","kurztext":"F",
        "einheit":"quadratmeter","teile":{"a|b":{"name":"F1","geschoss":"EG","menge":1.5}}}]}"#;
    let s: Stand = serde_json::from_str(text).unwrap();
    assert!(s.kosten.is_none());
    // Was fehlte, kommt auch beim Speichern nicht dazu.
    let zurueck = serde_json::to_string(&s).unwrap();
    assert!(["kosten", "preis", "cent", "lage", "quelle", "fremd"].iter().all(|f| !zurueck.contains(f)));
    let mut p = haus();
    let vorher = crate::detail::encode(&p.doc, &p.book);
    assert!(!vorher.contains("fortschreibung"));
    p.book.costs.leistungen.festhalten(s).unwrap();
    p.book.costs.validate().unwrap();
    assert!(super::bezug::letzter(&p.book).is_none());
    assert!(vergleich(&p.doc, &p.book, Some("Alt"), None).unwrap_err().contains("nur Mengen"));
}

#[test]
fn ein_schritt_im_verlauf_und_pruefung_der_eingaben() {
    let mut p = haus();
    frueher(&mut p);
    let vorher = crate::detail::encode(&p.doc, &p.book);
    let schritte = p.back.len();
    let kurs = |euro, quelle: &str, datum: &str| Auftrag::Kurs {
        waehrung: "chf".into(),
        euro,
        quelle: quelle.into(),
        datum: datum.into(),
    };
    festhalten(&mut p, FRUEHER);
    Auftrag::Budget { betrag: Some(400_000.), mit_aufschlaegen: true }.ausfuehren(&mut p).unwrap();
    kurs(Some(1.05), "Erfundener Prüfkurs", TAG).ausfuehren(&mut p).unwrap();
    assert_eq!(p.back.len(), schritte + 3);
    let f = p.book.costs.fortschreibung.clone();
    assert_eq!(f.budget, Some(Budget { cent: 40_000_000, mit_aufschlaegen: true }));
    assert_eq!(f.kurse["CHF"], Kurs { euro: 1.05, quelle: "Erfundener Prüfkurs".into(), datum: TAG.into() });
    let text = crate::detail::encode(&p.doc, &p.book);
    assert!(crate::detail::decode(text.as_bytes()).unwrap().1.costs == p.book.costs);
    let tun = |a: Auftrag| a.anwenden(&p.doc, &p.book, TAG);
    let fest = |name: &str| Auftrag::StandFesthalten { name: name.into(), variante: None };
    for a in [
        fest(FRUEHER),
        fest("Heute"),
        fest(" "),
        Auftrag::StandFesthalten { name: "Variante".into(), variante: Some(99) },
        Auftrag::StandLoeschen { name: "fehlt".into() },
        Auftrag::Budget { betrag: Some(0.), mit_aufschlaegen: false },
        Auftrag::Budget { betrag: Some(f64::NAN), mit_aufschlaegen: false },
        Auftrag::Budget { betrag: Some(400_000.), mit_aufschlaegen: true },
        kurs(Some(1.05), "", TAG),
        kurs(Some(1.05), "Quelle", "gestern"),
        kurs(Some(0.), "Quelle", TAG),
        Auftrag::Kurs { waehrung: "EUR".into(), euro: Some(1.), quelle: "Quelle".into(), datum: TAG.into() },
        Auftrag::Kurs { waehrung: "USD".into(), euro: None, quelle: String::new(), datum: String::new() },
        Auftrag::Vergleichen { von: None, bis: None },
    ] {
        assert!(tun(a.clone()).is_err(), "{a:?}");
    }
    assert!(Auftrag::aus_json(r#"{"vorgang":"budget","euro":3}"#).is_err());
    for _ in 0..3 {
        p.history(false);
    }
    assert_eq!(crate::detail::encode(&p.doc, &p.book), vorher);
}

#[test]
fn fremde_waehrung_zaehlt_erst_mit_eingetragenem_kurs() {
    let mut p = haus();
    eigene_preise(&mut p, "oeffnung/fenster", "", &[(FENSTER, 500., "CHF")]);
    festhalten(&mut p, "Ohne Kurs");
    let offen = p.leistungsverzeichnis();
    let q = offen.positionen.iter().find(|q| q.kurztext.contains(FENSTER)).unwrap();
    assert_eq!((offen.netto, q.preis, q.cent), (0, None, None));
    assert_eq!(q.fremd, Some(Fremd { waehrung: "CHF".into(), preis: 500., kurs: None }));
    assert!(q.offen.iter().any(|t| t.contains("Ohne eingetragenen Kurs")));
    let kurs = |euro| Auftrag::Kurs { waehrung: "CHF".into(), euro: Some(euro), quelle: "Erfunden".into(), datum: TAG.into() };
    kurs(1.05).ausfuehren(&mut p).unwrap();
    let mit = p.leistungsverzeichnis();
    let q = mit.positionen.iter().find(|q| q.kurztext.contains(FENSTER)).unwrap();
    for a in &q.ansaetze {
        assert_eq!(a.cent, Some(kosten::cent(a.menge.wert.unwrap() * 525.)));
    }
    // Erst durch den Kurs gibt es einen Betrag. Das ist keine Verteuerung.
    let v = vergleich(&p.doc, &p.book, Some("Ohne Kurs"), None).unwrap();
    geht_auf(&v);
    assert_eq!((v.anteile.vergleichbar(), v.anteile.luecke), (0, mit.netto));
    // Ein anderer Kurs ist nur ein Kursanteil, der Stand behält seinen.
    festhalten(&mut p, "Mit Kurs");
    kurs(1.1).ausfuehren(&mut p).unwrap();
    let v = vergleich(&p.doc, &p.book, Some("Mit Kurs"), None).unwrap();
    geht_auf(&v);
    assert_eq!((v.anteile.menge, v.anteile.preis, v.von.kosten.netto), (0, 0, mit.netto));
    assert!(v.anteile.kurs > 0);
}

#[test]
fn varianten_werden_als_eigener_stand_gefuehrt() {
    let mut p = haus();
    frueher(&mut p);
    festhalten(&mut p, FRUEHER);
    let entwurf = p.book.costs.clone();
    spaeter(&mut p);
    let nummer = p.variante_merken("Breites Fenster").unwrap();
    let soll = p.leistungsverzeichnis().netto;
    // Zurück zum schmalen Fenster, die Preise bleiben die von heute.
    ohne_nordfenster(&mut p);
    assert_ne!(p.leistungsverzeichnis().netto, soll);
    Auftrag::StandFesthalten { name: "Mit breitem Fenster".into(), variante: Some(nummer) }.ausfuehren(&mut p).unwrap();
    let s = p.book.costs.leistungen.stand("Mit breitem Fenster").unwrap();
    let k = s.kosten.as_ref().unwrap();
    assert_eq!((k.variante.as_deref(), k.netto), (Some("Breites Fenster"), soll));
    // Der laufende Baupreis vergleicht den Entwurf nie mit einer Variante.
    assert_eq!(super::bezug::letzter(&p.book).unwrap().name, FRUEHER);
    assert!(entwurf.leistungen.staende[0] == p.book.costs.leistungen.staende[0]);
    let v = vergleich(&p.doc, &p.book, Some(FRUEHER), Some("Mit breitem Fenster")).unwrap();
    geht_auf(&v);
    assert_eq!((v.von.kosten.variante.is_none(), v.bis.kosten.variante.is_some()), (true, true));
}

fn abstand(p: &Plan) -> Option<Abstand> {
    let m = Modellstand { doc: p.doc.clone(), book: p.book.clone(), revision: [0, 0] };
    kosten::Kosten.rechne(&m, &Abbruch::default()).unwrap().unwrap().abstand
}
#[test]
fn laufender_baupreis_nennt_budget_und_letzten_stand() {
    let mut p = haus();
    let budget = |betrag, mit_aufschlaegen| Auftrag::Budget { betrag: Some(betrag), mit_aufschlaegen };
    assert_eq!(abstand(&p), None);
    // Ohne jeden Preis gibt es keinen Abstand, schon gar nicht das volle Budget.
    budget(34_200., false).ausfuehren(&mut p).unwrap();
    let a = abstand(&p).unwrap();
    assert!(a.kurz.is_empty() && !a.warnt && a.saetze[0].contains("34.200 €"), "{a:?}");
    frueher(&mut p);
    festhalten(&mut p, FRUEHER);
    spaeter(&mut p);
    // 34.200,00 − 33.973,10 = 226,90 EUR
    let a = abstand(&p).unwrap();
    assert_eq!((a.kurz.as_str(), a.warnt), ("227 € unter Budget", false));
    assert_eq!(a.saetze[0], "Bis zum Budget von 34.200 € sind es noch 227 €.");
    assert!(a.saetze[1].contains("fehlt noch ein Preis"), "{a:?}");
    assert!(a.saetze.iter().any(|s| s.starts_with("Seit dem Stand „Vorentwurf“") && s.ends_with("sind es 1.659 € mehr.")));
    assert!(a.saetze.iter().any(|s| s.contains("andere Mengen 256 € mehr, andere Preise 421 € mehr")), "{a:?}");
    // 33.000,00 − 33.973,10 = −973,10 EUR
    budget(33_000., false).ausfuehren(&mut p).unwrap();
    let a = abstand(&p).unwrap();
    assert_eq!((a.kurz.as_str(), a.warnt), ("973 € über Budget", true));
    assert_eq!(a.saetze[0], "Das Budget von 33.000 € ist um 973 € überschritten.");
    budget(40_000., true).ausfuehren(&mut p).unwrap();
    assert!(abstand(&p).unwrap().saetze.iter().any(|s| s.contains("noch nicht eingetragen und fehlen")));
    // Ohne Budget bleibt der Abstand zum letzten Stand.
    Auftrag::Budget { betrag: None, mit_aufschlaegen: false }.ausfuehren(&mut p).unwrap();
    assert_eq!(abstand(&p).unwrap().kurz, "1.659 € mehr als im letzten Stand");
}

#[test]
fn jede_aenderung_fuehrt_zum_bauteil_auch_zu_einem_entfernten() {
    let quelle = haus();
    let c = Context::default();
    let mut p = Box::new(Plan::new(&c));
    p.entry.open = false;
    p.konto.ohne_ki();
    p.load_project(quelle.doc.clone(), quelle.book.clone(), NAME);
    frueher(&mut p);
    festhalten(&mut p, FRUEHER);
    spaeter(&mut p);
    p.fortschreibung_oeffnen();
    let v = vergleich(&p.doc, &p.book, None, None).unwrap();
    let mut gezeigt = 0;
    for q in &v.posten {
        for t in &q.teile {
            p.switch_floor(0);
            p.kostenaenderung_zeigen(q, t).unwrap_or_else(|e| panic!("{} · {}: {e}", q.kurztext, t.name));
            assert_eq!(p.book.level_name(p.book.index()), t.geschoss, "{}", t.name);
            assert_eq!(p.fortschreibung.gewaehlt(), (Some(q.schluessel.as_str()), Some(t.teil.as_str())));
            assert!(p.fortschreibung.frueher.is_none());
            gezeigt += 1;
        }
    }
    assert!(gezeigt > 20);

    ohne_nordfenster(&mut p);
    aenderung_zeigen(&mut p, FENSTER);
    let f = p.fortschreibung.frueher.clone().unwrap();
    assert_eq!((f.geschoss, p.sel), (2, None));
    let Lage::Strecke([x0, y0, x1, y1]) = f.lage else { panic!("{:?}", f.lage) };
    // Früher 1,51 m breit um x 1,80 in der Nordwand.
    assert!(((x0 + x1) * 0.5 - 1.8).abs() < 2e-3 && (x1 - x0).abs() < 1.6 && y0 == y1);
    fn gestrichelt(s: &Shape) -> usize {
        match s {
            Shape::Vec(v) => v.iter().map(gestrichelt).sum(),
            Shape::LineSegment { stroke, .. } => usize::from(stroke.color == WARNUNG && stroke.width == 3.),
            _ => 0,
        }
    }
    let mut striche = 0;
    for r in [Reiter::Vergleich, Reiter::Staende, Reiter::Budget, Reiter::Vergleich] {
        p.fortschreibung.reiter = r;
        for _ in 0..3 {
            let o = c.run(Default::default(), |c| p.ui(c));
            striche = o.shapes.iter().map(|s| gestrichelt(&s.shape)).sum();
        }
        assert!(striche > 1, "{r:?}");
    }
    // Die drei Fenster teilen sich einen Platz.
    p.leistungen_oeffnen();
    assert!(p.leistungen.fenster && !p.fortschreibung.fenster);
    p.fortschreibung_oeffnen();
    assert!(!p.leistungen.fenster && p.fortschreibung.fenster);
}

#[test]
fn csv_ergibt_dieselbe_differenz() {
    let mut p = haus();
    frueher(&mut p);
    festhalten(&mut p, FRUEHER);
    spaeter(&mut p);
    let v = vergleich(&p.doc, &p.book, None, None).unwrap();
    let d = ausgabe::dateien(&v, &p.book);
    assert_eq!(d.iter().map(|f| f.0.as_str()).collect::<Vec<_>>(), ["Kostenvergleich.csv", "Aenderungen.csv"]);
    for (name, text) in &d {
        let text = String::from_utf8(text.clone()).unwrap();
        assert!(!text.contains(";'") && !text.contains(";-"), "{name}");
    }
    // Mehr minus Weniger über alle Zeilen ist der Unterschied der Baukosten.
    let mut m = p.book.meta.clone();
    m.lang = 0;
    let t = ausgabe::aenderungen(&v, &m);
    assert!(t.rows.iter().all(|r| r.len() == t.columns.len()));
    let zahl = |t: &String| if t.is_empty() { 0. } else { t.replace('.', "").replace(',', ".").parse::<f64>().unwrap() };
    let summe: f64 = t.rows.iter().map(|r| zahl(&r[11]) - zahl(&r[12])).sum();
    assert!((summe - euro(v.anteile.summe())).abs() < 1e-6, "{summe}");
    let heute = stand_heute(&p.doc, &p.book, TAG);
    assert_eq!(heute.kosten.unwrap().netto, v.bis.kosten.netto);
}

#[test]
fn ki_agent_nutzt_dieselbe_fachoperation_und_gibt_auskunft() {
    let mut p = haus();
    frueher(&mut p);
    let stand = |p: &Plan| p.book.costs.clone();
    let gut = json!({"vorgang": "budget", "betrag": 400000.0, "mit_aufschlaegen": true});
    let unbekannt = json!({"vorgang": "stand_loeschen", "name": "gibt es nicht"});
    let v = ablauf(&mut p, &Fall { fach: &FACHAUFTRAG, gut, unbekannt, stand });
    assert_eq!((v.betroffen.len(), v.aenderungen.len()), (1, 1));
    festhalten(&mut p, FRUEHER);
    spaeter(&mut p);
    let auszug = (FACHAUFTRAG.auszug)(&p).unwrap().to_string();
    assert!(auszug.contains("\"zusammen_eur\":1658.91"), "{auszug}");
    let v = (FACHAUFTRAG.vorschau)(&p, r#"{"vorgang":"vergleichen"}"#).unwrap();
    assert!(v.auskunft && v.aenderungen.len() > 4);
    assert!((FACHAUFTRAG.vorschau)(&p, r#"{"vorgang":"vergleichen","von":"fehlt"}"#).is_err());
}

#[test]
fn betraege_und_kurse_in_deutscher_schreibweise() {
    for (t, soll) in [
        ("400.000", Some(400_000.)),
        ("400.000,50 €", Some(400_000.5)),
        ("1.250.000", Some(1_250_000.)),
        ("400000", Some(400_000.)),
        ("400000.5", Some(400_000.5)),
        ("viel", None),
        ("", None),
    ] {
        assert_eq!(betrag_lesen(t), soll, "{t}");
    }
    assert_eq!((kurs_lesen("1,052"), kurs_lesen("1.052"), kurs_lesen("x")), (Some(1.052), Some(1.052), None));
}
