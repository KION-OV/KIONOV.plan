//! PLN-09 · Prüfungen gegen `Test/PLN-09/Pruefblatt.csv`. Die Sollwerte sind
//! von Hand gerechnet. Der Wandkopf unter dem Dach kam nach dem ersten Lauf
//! dazu, siehe `Test/PLN-09/Bericht.md`. Alle Preise sind erfunden.
use super::auftrag::Auftrag;
use super::vergleich::{vergleichen as unterschiede, Art};
use super::*;
use crate::agent::fachauftraege::probe::{ablauf, Fall};
use crate::app::{Plan, WARNUNG};
use crate::kern::Pt;
use crate::kosten::set_price;
use crate::mitrechnung::{mengenliste::Speicher, Abbruch};
use crate::oeffnung;
use crate::referenzgebaeude::pruefung::{self, vergleichen, waende, Masse};
use crate::referenzgebaeude::{ausfuehren, geschoss, leer, Achse};
use crate::referenzwohnhaus::{NAME, NEUBAU};
use crate::richtpreise::probe;
use eframe::egui::{Context, Shape};
use serde_json::json;
use std::sync::LazyLock;

const PRUEFBLATT: &str = include_str!("../../Test/PLN-09/Pruefblatt.csv");
const UG: usize = 0;
const EG: usize = 1;
const OG: usize = 2;

const NORD: Achse = (Pt { x: 0., y: 0. }, Pt { x: 10., y: 0. });
const OST: Achse = (Pt { x: 10., y: 0. }, Pt { x: 10., y: 9. });
const SUED: Achse = (Pt { x: 10., y: 9. }, Pt { x: 0., y: 9. });
const WEST: Achse = (Pt { x: 0., y: 9. }, Pt { x: 0., y: 0. });
const B: Achse = (Pt { x: 0., y: 5.9 }, Pt { x: 10., y: 5.9 });
const C: Achse = (Pt { x: 6., y: 0. }, Pt { x: 6., y: 3.5 });
const D: Achse = (Pt { x: 4., y: 5.9 }, Pt { x: 4., y: 9. });

/// Kodex und erfundener Preis je m² aus dem Prüfblatt.
const TRENNWAND: &str = "02.07.03.03.B";
const HOLZWAND: &str = "07.01.10.02.C";
const FENSTER: &str = "03.05.02.01.A";
/// Holzwand einer Traufseite zwischen Dachplatte und Dachunterseite in m².
const TRAUFE: f64 = 1.9233987;
const PREISE: [(&str, i64); 3] = [(TRENNWAND, 4000), (HOLZWAND, 11000), (FENSTER, 48000)];

fn erfunden() -> &'static Katalog {
    static K: LazyLock<Katalog> = LazyLock::new(|| {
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
        let mut z: Vec<_> = PREISE.iter().map(|p| zeile(p.0, ["m2", "m2"], p.1)).collect();
        // An der Einheit Stück erkennt der Import die Sprache der Datei.
        z.push(zeile("99.01.01.01.A", ["St", "cad"], 100));
        probe::bauen(2026, &z).unwrap()
    });
    &K
}
/// Zeilen des Prüfblatts, deren Kennung mit `gruppe` beginnt.
fn blatt_mit(gruppe: char) -> &'static str {
    let kopf = PRUEFBLATT.lines().next().unwrap();
    let hier = PRUEFBLATT.lines().skip(1).filter(|z| z.starts_with(gruppe));
    let text: Vec<&str> = std::iter::once(kopf).chain(hier).collect();
    assert!(text.len() > 1);
    Box::leak(text.join("\n").into_boxed_str())
}
fn haus() -> Box<Plan> {
    let mut p = leer(NAME);
    ausfuehren(&mut p, &NEUBAU).unwrap();
    p
}
fn kosten_von(p: &Plan, k: Option<&Katalog>) -> Gebaeudekosten {
    kosten::gebaeude(&mut Speicher::default(), &p.doc, &p.book, k, &Abbruch::default()).unwrap()
}
fn lv(p: &Plan) -> Verzeichnis {
    let k = Some(erfunden());
    lesen(&p.doc, &p.book, &kosten_von(p, k), k)
}
fn schluessel(kodex: &str) -> String {
    format!("kodex|{kodex}|m²")
}
#[track_caller]
fn position<'a>(v: &'a Verzeichnis, kodex: &str) -> &'a Position {
    v.position(&schluessel(kodex)).unwrap_or_else(|| panic!("{kodex} fehlt"))
}
/// Menge der Position an einer Wand.
#[track_caller]
fn an_wand(p: &Plan, q: &Position, ix: usize, achse: Achse) -> f64 {
    let id = waende(pruefung::plan(p, ix), &[achse])[0].id;
    let hier: Vec<f64> = q
        .ansaetze
        .iter()
        .filter(|a| a.geschoss == ix && a.objekt == Some(id))
        .filter_map(|a| a.menge.wert)
        .collect();
    assert!(!hier.is_empty(), "Keine Menge an Wand {id} im Geschoss {ix}");
    hier.iter().sum()
}
fn im_geschoss(q: &Position, ix: usize) -> f64 {
    q.ansaetze.iter().filter(|a| a.geschoss == ix).filter_map(|a| a.menge.wert).sum()
}
fn euro(cent: Option<i64>) -> f64 {
    cent.unwrap() as f64 / 100.
}
#[track_caller]
fn nah(ist: f64, soll: f64) {
    assert!((ist - soll).abs() < 1e-6, "{ist} statt {soll}");
}
/// Nordfenster im Obergeschoss bei x 1,80 von 1,51 auf 2,01 m verbreitern.
fn verbreitern(p: &mut Plan) -> u32 {
    geschoss(p, OG).unwrap();
    let mitte = Pt::new(1.8, 0.);
    let i = p.doc.items.iter().find(|i| i.kind.is_opening() && ((i.a + i.b) * 0.5).dist(mitte) < 1e-3).unwrap();
    let (id, wand) = (i.id, i.host);
    let a = oeffnung::Auftrag::Masse {
        id,
        bezug: Default::default(),
        breite: Some(2.01),
        hoehe: None,
        bruestung: None,
    };
    a.ausfuehren(p).unwrap();
    wand
}

#[test]
fn trennwaende_stimmen_mit_der_handrechnung() {
    let p = haus();
    let v = lv(&p);
    let q = position(&v, TRENNWAND);
    assert_eq!(q.gewerk, Gewerk::Mauerwerk);
    vergleichen(
        blatt_mit('M'),
        Masse::from([
            ("M1", an_wand(&p, q, UG, B)),
            ("M2", an_wand(&p, q, EG, B)),
            ("M3", an_wand(&p, q, EG, C)),
            ("M4", an_wand(&p, q, EG, D)),
            ("M5", an_wand(&p, q, OG, B)),
            ("M6", an_wand(&p, q, OG, C)),
            ("M7", an_wand(&p, q, OG, D)),
            ("M8", q.menge.unwrap()),
            ("M9", q.abzuege()),
            ("M10", euro(q.cent)),
        ]),
    );
}

#[test]
fn holzwaende_stimmen_mit_der_handrechnung() {
    let p = haus();
    let v = lv(&p);
    let q = position(&v, HOLZWAND);
    assert_eq!(q.gewerk, Gewerk::Holzbau);
    vergleichen(
        blatt_mit('H'),
        Masse::from([
            ("H1", an_wand(&p, q, OG, NORD)),
            ("H2", an_wand(&p, q, OG, OST)),
            ("H3", an_wand(&p, q, OG, SUED)),
            ("H4", an_wand(&p, q, OG, WEST)),
            ("H5", q.menge.unwrap()),
            ("H6", q.abzuege()),
            ("H7", euro(q.cent)),
        ]),
    );
    // Vor Abzug steht die volle Wandfläche: 9,80 × 2,50 m an der Nordwand und
    // das Stück bis unter das Dach.
    let nord = waende(pruefung::plan(&p, OG), &[NORD])[0].id;
    let a = q.ansaetze.iter().find(|a| a.objekt == Some(nord)).unwrap();
    nah(a.menge.brutto.unwrap(), 24.5 + TRAUFE);
    assert_eq!(a.menge.abzuege.len(), 3);
    assert!(matches!(a.bezug, Bezug::Strecke(..)));
}

#[test]
fn fenster_stimmen_mit_der_handrechnung() {
    let v = lv(&haus());
    let q = position(&v, FENSTER);
    assert_eq!(q.gewerk, Gewerk::Fenster);
    // Ein Fenster zieht nichts ab.
    assert!(q.brutto().is_none() && q.abzuege() == 0.);
    vergleichen(
        blatt_mit('F'),
        Masse::from([
            ("F1", im_geschoss(q, EG)),
            ("F2", im_geschoss(q, OG)),
            ("F3", q.menge.unwrap()),
            ("F4", q.ansaetze.len() as f64),
            ("F5", euro(q.cent)),
        ]),
    );
}

#[test]
fn positionen_ergeben_die_baukosten_und_offenes_zaehlt_nie_als_null() {
    let p = haus();
    let k = Some(erfunden());
    let g = kosten_von(&p, k);
    let v = lesen(&p.doc, &p.book, &g, k);
    let summe: i64 = v.positionen.iter().filter_map(|q| q.cent).sum();
    assert_eq!((summe, v.netto), (g.netto, g.netto));
    assert_eq!(v.summen().iter().filter_map(|s| s.cent).sum::<i64>(), g.netto);
    // Jedes Bauteil steht in einer Position oder unter „Ohne eigene Position“.
    let zeilen: usize = g.bauteile.iter().filter(|b| b.zaehlt() && b.ohne.is_none()).map(|b| b.zeilen.len().max(1)).sum();
    assert_eq!(v.positionen.iter().map(|q| q.ansaetze.len()).sum::<usize>(), zeilen);
    let ohne = g.bauteile.iter().filter(|b| b.zaehlt() && b.ohne.is_some()).count();
    assert_eq!(v.enthalten.iter().map(|e| e.anzahl).sum::<usize>(), ohne);

    let offen: Vec<_> = v.positionen.iter().filter(|q| q.offene() == q.ansaetze.len()).collect();
    assert!(!offen.is_empty());
    for q in offen {
        assert_eq!(q.cent, None, "{}", q.kurztext);
        assert!(!q.offen.is_empty(), "{}", q.kurztext);
    }
    for q in &v.positionen {
        let mengen: Vec<f64> = q.ansaetze.iter().filter_map(|a| a.menge.wert).collect();
        assert_eq!(q.menge.is_none(), mengen.is_empty(), "{}", q.kurztext);
        for a in &q.ansaetze {
            assert_eq!(a.menge.wert.is_none(), a.menge.offen.is_some(), "{}", a.bezeichnung);
            assert_eq!(a.cent.is_none(), a.offen.is_some(), "{}", a.bezeichnung);
        }
    }
    // Schlüssel, Nummern und Bauteile sind eindeutig.
    let einmalig = |t: Vec<&String>| t.iter().collect::<BTreeSet<_>>().len() == t.len();
    assert!(einmalig(v.positionen.iter().map(|q| &q.schluessel).collect()));
    assert!(einmalig(v.positionen.iter().map(|q| &q.nummer).collect()));
    for q in &v.positionen {
        assert!(einmalig(q.ansaetze.iter().map(|a| &a.teil).collect()), "{}", q.kurztext);
    }

    // Ohne Preisverzeichnis bleiben Positionen und Mengen, jeder Betrag ist offen.
    let leer = lesen(&p.doc, &p.book, &kosten_von(&p, None), None);
    let q = position(&leer, HOLZWAND);
    assert_eq!((q.preis, q.cent), (None, None));
    nah(q.menge.unwrap(), position(&v, HOLZWAND).menge.unwrap());
    assert!(leer.positionen.iter().all(|q| q.cent.is_none()));
}

#[test]
fn einzelpreis_uebermisst_nach_seiner_eigenen_regel() {
    let mut p = haus();
    let g = kosten_von(&p, Some(erfunden()));
    // Ein Einzelpreis gilt nur für das eine Bauteil, darum bekommt ihn jede Wand.
    let schluessel = [NORD, SUED].map(|achse| {
        let id = waende(pruefung::plan(&p, OG), &[achse])[0].id;
        let passt = |b: &&Bauteil| b.posten.art == "wand/kern" && b.posten.geschoss == OG && b.posten.objekt == Some(id);
        g.bauteile.iter().find(passt).unwrap().posten.einzel.clone().unwrap().schluessel
    });
    // Grenze 2,50 m²: Fenster mit 2,09 m² bleiben in der Menge, das
    // dreiteilige Fenster mit 3,48 m² geht ab.
    for s in &schluessel {
        set_price(&mut p.book.costs, s, 500.);
    }
    let v = lv(&p);
    let zu = |achse| {
        let id = waende(pruefung::plan(&p, OG), &[achse])[0].id;
        let trifft = |a: &&Ansatz| a.geschoss == OG && a.objekt == Some(id);
        v.positionen.iter().filter(|q| q.schluessel.starts_with("einzel|wand/kern")).find_map(|q| q.ansaetze.iter().find(trifft))
    };
    let a = zu(NORD).unwrap();
    assert_eq!(a.menge.einheit, Einheit::Kubikmeter);
    nah(a.menge.wert.unwrap(), (9.8 * 2.5 + TRAUFE) * 0.12);
    assert!(a.menge.abzuege.is_empty() && a.menge.herleitung.contains("3 Öffnungen bis"));
    let a = zu(SUED).unwrap();
    nah(a.menge.brutto.unwrap(), (9.8 * 2.5 + TRAUFE) * 0.12);
    nah(a.menge.abzuege[0].wert, 2.51 * 1.385 * 0.12);
    assert_eq!(a.menge.abzuege.len(), 1);
}

#[test]
fn stand_zeigt_die_unterschiede_und_eigene_texte_bleiben() {
    let mut p = haus();
    let text = Auftrag::Text {
        position: schluessel(HOLZWAND),
        kurztext: Some("Holzwände im Obergeschoss".into()),
        langtext: Some("Sichtseite innen.\nMontage mit Kran.".into()),
    };
    text.ausfuehren(&mut p).unwrap();
    Auftrag::Gewerk { position: schluessel(TRENNWAND), gewerk: Some(Gewerk::Trockenbau) }.ausfuehren(&mut p).unwrap();
    Auftrag::StandFesthalten { name: "Vorentwurf".into() }.ausfuehren(&mut p).unwrap();
    let stand = p.book.costs.leistungen.stand("Vorentwurf").unwrap().clone();
    assert!(unterschiede(&stand, &lv(&p), &p.book).is_empty());

    let wand = verbreitern(&mut p);
    let v = lv(&p);
    let (f, h) = (position(&v, FENSTER), position(&v, HOLZWAND));
    assert_eq!(h.kurztext, "Holzwände im Obergeschoss");
    assert_eq!(h.langtext, "Sichtseite innen.\nMontage mit Kran.");
    assert_eq!(position(&v, TRENNWAND).gewerk, Gewerk::Trockenbau);
    let u = unterschiede(&stand, &v, &p.book);
    let zu = |kodex: &str| u.iter().find(|x| x.schluessel == schluessel(kodex)).unwrap();
    vergleichen(
        blatt_mit('A'),
        Masse::from([
            ("A1", f.menge.unwrap()),
            ("A2", h.menge.unwrap()),
            ("A3", zu(FENSTER).mehr.unwrap()),
            ("A4", zu(HOLZWAND).mehr.unwrap()),
        ]),
    );
    // Der Unterschied nennt genau die Wand mit dem Fenster.
    let x = zu(HOLZWAND);
    assert_eq!((x.art, x.teile.len()), (Art::Geaendert, 1));
    // 0,6925 m² × 110 EUR = 76,175 EUR, auf ganze Cent gerundet.
    assert!(matches!(x.cent, Some(-7618 | -7617)), "{:?}", x.cent);
    let a = h.ansaetze.iter().find(|a| a.teil == x.teile[0].teil).unwrap();
    assert_eq!((a.geschoss, a.objekt), (OG, Some(wand)));
    assert!(u.iter().all(|x| x.schluessel != schluessel(TRENNWAND)));
}

#[test]
fn vergleich_kennt_neue_entfallene_und_offene_positionen() {
    let p = haus();
    let v = lv(&p);
    let mut stand = angaben::Stand::neu("Probe", "2026-12-29", &v, |ix| p.book.level_name(ix));
    let ix = |s: &angaben::Stand, kodex: &str| s.positionen.iter().position(|x| x.schluessel == schluessel(kodex)).unwrap();
    // Trennwand fehlt im Stand, eine Position gibt es heute nicht mehr.
    let i = ix(&stand, TRENNWAND);
    let mut weg = stand.positionen.remove(i);
    weg.schluessel = "eigen|probe|m²|Alte Leistung".into();
    stand.positionen.push(weg);
    // An einem Fenster war die Menge offen.
    let i = ix(&stand, FENSTER);
    stand.positionen[i].teile.values_mut().next().unwrap().menge = None;
    let u = unterschiede(&stand, &v, &p.book);
    assert_eq!(u.len(), 3);
    let zu = |s: &str| u.iter().find(|x| x.schluessel == s).unwrap();
    let neu = zu(&schluessel(TRENNWAND));
    assert_eq!((neu.art, neu.alt), (Art::Neu, None));
    nah(neu.mehr.unwrap(), position(&v, TRENNWAND).menge.unwrap());
    let weg = zu("eigen|probe|m²|Alte Leistung");
    assert_eq!((weg.art, weg.neu, weg.cent, weg.nummer.is_none()), (Art::Entfallen, None, None, true));
    assert!((weg.mehr.unwrap() + neu.mehr.unwrap()).abs() < 1e-4);
    let offen = zu(&schluessel(FENSTER));
    assert_eq!((offen.art, offen.mehr, offen.cent), (Art::Geaendert, None, None));
}

#[test]
fn angaben_ueberstehen_speichern_und_ruecknahme() {
    let mut p = haus();
    // Ohne eigene Angaben ändert sich die Projektdatei nicht.
    let vorher = crate::detail::encode(&p.doc, &p.book);
    assert!(!vorher.contains("\"leistungen\""));
    let schritte = p.back.len();
    let gewerk = Auftrag::Gewerk { position: schluessel(FENSTER), gewerk: Some(Gewerk::Metallbau) };
    gewerk.ausfuehren(&mut p).unwrap();
    Auftrag::StandFesthalten { name: "Entwurf".into() }.ausfuehren(&mut p).unwrap();
    assert_eq!(p.back.len(), schritte + 2);
    let text = crate::detail::encode(&p.doc, &p.book);
    let (d, b) = crate::detail::decode(text.as_bytes()).unwrap();
    assert!(d == p.doc && b.costs == p.book.costs);
    assert!(gewerk.ausfuehren(&mut p).unwrap_err().contains("ändert sich nichts"));
    p.history(false);
    p.history(false);
    assert!(p.book.costs.leistungen.is_empty());
    assert_eq!(crate::detail::encode(&p.doc, &p.book), vorher);
}

#[test]
fn auftraege_pruefen_ihre_eingaben() {
    let p = haus();
    let v = lv(&p);
    let tun = |a: Auftrag| a.anwenden(&p.book, &v, "2026-12-29");
    let text = |k: &str, t: &str| Auftrag::Text { position: k.into(), kurztext: Some(t.into()), langtext: None };
    let hier = schluessel(HOLZWAND);
    assert!(tun(text("kodex|gibt es nicht|m²", "Text")).is_err());
    assert!(tun(text(&hier, "zwei\nZeilen")).is_err());
    assert!(tun(text(&hier, &"a".repeat(201))).is_err());
    // Der Vorschlag selbst zählt nicht als eigener Text.
    assert!(tun(text(&hier, &position(&v, HOLZWAND).vorgabe)).is_err());
    assert!(tun(Auftrag::StandLoeschen { name: "fehlt".into() }).is_err());
    assert!(tun(Auftrag::StandFesthalten { name: "  ".into() }).is_err());
    let mut b = p.book.clone();
    for i in 0..angaben::STAENDE {
        b = Auftrag::StandFesthalten { name: format!("Stand {i}") }.anwenden(&b, &v, "2026-12-29").unwrap();
    }
    assert!(Auftrag::StandFesthalten { name: "Stand 0".into() }.anwenden(&b, &v, "2026-12-29").is_err());
    assert!(Auftrag::StandFesthalten { name: "zu viel".into() }.anwenden(&b, &v, "2026-12-29").is_err());
    // Ein leerer Text stellt den Vorschlag wieder her.
    let b = tun(text(&hier, "Eigener Text")).unwrap();
    let b = text(&hier, "").anwenden(&b, &v, "2026-12-29").unwrap();
    assert!(b.costs == p.book.costs);
    // Der Text zu einem Einzelpreis gilt auch nach einer Preisänderung.
    assert_eq!(angaben::grundschluessel("einzel|wand/kern|X|120|500.0000"), "einzel|wand/kern|X|120");
    let a = Auftrag::aus_json(r#"{"vorgang":"gewerk","position":"x","gewerk":"holzbau"}"#).unwrap();
    assert_eq!(a, Auftrag::Gewerk { position: "x".into(), gewerk: Some(Gewerk::Holzbau) });
    assert!(Auftrag::aus_json(r#"{"vorgang":"gewerk","position":"x","menge":3}"#).is_err());
}

#[test]
fn klick_fuehrt_zur_wand_und_markiert_die_abgezogenen_flaechen() {
    let quelle = haus();
    let c = Context::default();
    let mut p = Box::new(Plan::new(&c));
    p.entry.open = false;
    p.konto.ohne_ki();
    p.load_project(quelle.doc.clone(), quelle.book.clone(), NAME);
    geschoss(&mut p, UG).unwrap();
    p.perspective = true;
    p.leistungen_oeffnen();
    p.leistung_zeigen(&schluessel(HOLZWAND), None).unwrap();
    assert_eq!(p.book.index(), OG);
    assert!(!p.perspective);
    let (q, a) = p.leistungen.gewaehlt().unwrap();
    let a = a.unwrap().clone();
    assert_eq!(q.schluessel, schluessel(HOLZWAND));
    assert_eq!((p.sel, p.sel.is_some()), (a.objekt, true));
    // Jeder Abzug nennt eine Öffnung in genau dieser Wand.
    assert!(!a.menge.abzuege.is_empty());
    for x in &a.menge.abzuege {
        let o = p.doc.items.iter().find(|i| Some(i.id) == x.objekt).unwrap();
        assert_eq!(Some(o.host), a.objekt);
    }
    // Im Grundriss liegt über jeder abgezogenen Öffnung eine Fläche.
    fn zaehlen(s: &Shape) -> usize {
        match s {
            Shape::Vec(v) => v.iter().map(zaehlen).sum(),
            Shape::Path(p) => usize::from(p.closed && p.fill == WARNUNG.gamma_multiply(0.4)),
            _ => 0,
        }
    }
    let mut flaechen = 0;
    for _ in 0..3 {
        let o = c.run(Default::default(), |c| p.ui(c));
        flaechen = o.shapes.iter().map(|s| zaehlen(&s.shape)).sum();
    }
    assert_eq!(flaechen, a.menge.abzuege.len());
    assert!(p.leistungen.fenster && p.leistungen.gewaehlt().is_some());

    // Ein bestimmtes Bauteil und ein unbekanntes.
    let teil = p.leistungsverzeichnis().position(&schluessel(TRENNWAND)).unwrap().ansaetze[0].clone();
    p.leistung_zeigen(&schluessel(TRENNWAND), Some(&teil.teil)).unwrap();
    assert_eq!((p.book.index(), p.sel), (teil.geschoss, teil.objekt));
    assert!(p.leistung_zeigen(&schluessel(TRENNWAND), Some("fehlt")).is_err());
    // Beide Fenster liegen am gleichen Platz, eines schließt das andere.
    p.listen_oeffnen();
    assert!(p.listen.fenster && !p.leistungen.fenster);
}

#[test]
fn csv_und_pdf_zeigen_dieselben_mengen() {
    let p = haus();
    let v = lv(&p);
    let mut m = p.book.meta.clone();
    m.lang = 0;
    let t = ausgabe::positionen(&v, &m);
    assert_eq!(t.rows.len(), v.positionen.len());
    assert!(t.rows.iter().all(|r| r.len() == t.columns.len()));
    let zahl = |t: &str| t.replace('.', "").replace(',', ".").parse::<f64>().unwrap();
    let a = ausgabe::ansaetze(&v, &p.book, &m);
    assert!(a.rows.iter().all(|r| r.len() == a.columns.len()));
    let q = position(&v, HOLZWAND);
    let spalte = |i: usize| -> f64 {
        a.rows.iter().filter(|r| r[0] == q.nummer && !r[i].is_empty()).map(|r| zahl(&r[i])).sum()
    };
    let (brutto, abzug, menge) = (spalte(5), spalte(6), spalte(7));
    assert!((menge - q.menge.unwrap()).abs() < 1e-3, "{menge}");
    assert!((brutto - abzug - menge).abs() < 2e-3, "{brutto} {abzug} {menge}");
    // Zahlen bleiben Zahlen: Die CSV-Ausgabe stellt keiner ein ' voran.
    let text = crate::mengen::csv(&a, &m);
    assert!(!text.contains(";'") && !text.contains(";-"));
    let offen = v.positionen.iter().find(|q| q.cent.is_none()).unwrap();
    assert_eq!(t.rows.iter().find(|r| r[0] == offen.nummer).unwrap()[9], "offen");

    let stand = angaben::Stand::neu("Probe", "2026-12-29", &v, |ix| p.book.level_name(ix));
    let u = unterschiede(&stand, &v, &p.book);
    let d = ausgabe::dateien(&v, &p.book, Some((&stand.name, &stand.datum, &u)));
    assert_eq!(d.len(), 3);
    // Mindermengen stehen ohne Minus in einer eigenen Spalte.
    let mut mehr = stand.clone();
    let i = mehr.positionen.iter().position(|x| x.schluessel == q.schluessel).unwrap();
    let t = mehr.positionen[i].teile.values_mut().next().unwrap();
    t.menge = t.menge.map(|m| m + 1.5);
    let u = unterschiede(&mehr, &v, &p.book);
    let t = ausgabe::unterschiede("Probe", "2026-12-29", &u, &m);
    assert!(t.rows.iter().all(|r| r.len() == t.columns.len()));
    assert_eq!((t.rows[0][6].as_str(), t.rows[0][7].as_str()), ("", "1,500"));
    assert_eq!((t.rows[0][9].as_str(), t.rows[0][10].as_str()), ("", "165,00"));
    assert_eq!(ausgabe::dateien(&v, &p.book, None).len(), 2);
    let pdf = blatt::pdf(&v, &p.book).unwrap();
    assert!(pdf.starts_with(b"%PDF"));
    assert!(blatt::pdf(&Verzeichnis::default(), &p.book).is_err());
    for text in ["Ein längerer Satz mit mehreren Wörtern für den Umbruch", "Donaudampfschifffahrtsgesellschaft"] {
        let z = blatt::umbrechen(text, 2.9, 30., false);
        assert!(z.len() > 1 && z.iter().all(|z| crate::planblatt::width(z, 2.9, false) <= 30.));
        assert_eq!(z.concat().replace(' ', ""), text.replace(' ', ""));
    }
}

#[test]
fn ki_agent_nutzt_dieselbe_fachoperation() {
    let mut p = haus();
    let auszug = (FACHAUFTRAG.auszug)(&p).unwrap().to_string();
    assert!(auszug.contains("schluessel") && !auszug.contains("amtlich"));
    let gut = json!({"vorgang": "text", "position": schluessel(HOLZWAND), "kurztext": "Holzwände im Obergeschoss"});
    let unbekannt = json!({"vorgang": "text", "position": "kodex|gibt es nicht|m²", "kurztext": "Text"});
    let stand = |p: &Plan| p.book.costs.clone();
    let v = ablauf(&mut p, &Fall { fach: &FACHAUFTRAG, gut, unbekannt, stand });
    assert_eq!((v.betroffen.len(), v.aenderungen.len()), (1, 1));
}

#[test]
fn gewerke_haben_feste_nummern_und_folgen_dem_bauteil() {
    for (i, g) in Gewerk::ALLE.into_iter().enumerate() {
        assert_eq!(g.nummer(), i + 1);
    }
    let v = lv(&haus());
    assert!(v.positionen.windows(2).all(|p| p[0].gewerk <= p[1].gewerk));
    let hat = |g: Gewerk| v.positionen.iter().any(|p| p.gewerk == g);
    for g in [Gewerk::Beton, Gewerk::Mauerwerk, Gewerk::Holzbau, Gewerk::Fassade, Gewerk::Fenster, Gewerk::Tueren] {
        assert!(hat(g), "{g:?}");
    }
    assert!(!hat(Gewerk::Abbruch));
}
