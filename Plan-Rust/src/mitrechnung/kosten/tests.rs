//! KOS-02 · Prüfungen gegen die Handrechnung im Prüfblatt unter
//! `Plan-Rust/Test/KOS-02/Pruefblatt.md`. Alle Preise sind erfunden.
mod abdeckung;
mod kos03;
mod luecken;
pub(crate) use luecken::{innenputz_ohne_preis, netto_und_offen};

use super::{auftrag::Auftrag, zuordnung::annahme, *};
use crate::{
    app::Plan,
    baukoerper::{gruendung::Base, Body, Kind as Koerper},
    detail::{Book, Spec},
    kern::{Doc, Item, Kind, Pt},
    kosten::Rate,
    mitrechnung::mengenliste::Einheit::*,
    phasen::Baseline,
    richtpreise::probe,
};
use serde_json::json;
use std::{collections::BTreeSet, sync::LazyLock, time::Instant};

/// Kodex, Einheit und erfundener Preis aus dem Prüfblatt.
const PREISE: [(&str, Einheit, f64); 9] = [
    ("02.07.01.08.E", Kubikmeter, 300.),
    ("02.12.03.01.A", Quadratmeter, 80.),
    ("02.12.03.01.B", Quadratmeter, 3.),
    ("02.09.01.03.A", Quadratmeter, 25.),
    ("04.01.03.03.A", Quadratmeter, 6.),
    ("03.05.02.01.A", Quadratmeter, 500.),
    ("02.04.80.15.E", Kubikmeter, 150.),
    ("02.04.71.01.A", Quadratmeter, 30.),
    ("02.05.01.01.A", Kilogramm, 2.),
];
/// Eine Zeile im Prüfkatalog der Richtpreise.
fn position(stamm: &'static str, einheit: Einheit, euro: f64, text: &'static str) -> probe::Zeile {
    let e = match einheit {
        Stueck => ["St", "cad"],
        Meter => ["m", "m"],
        Quadratmeter => ["m2", "m2"],
        Kubikmeter => ["m3", "m3"],
        Kilogramm => ["kg", "kg"],
    };
    probe::Zeile {
        stamm,
        gruppe: ["Prüfgruppe", "Gruppo di prova"],
        haupt: ["Prüfposition", "Voce di prova"],
        kurz: [text, "di prova"],
        lang: [text, "di prova"],
        einheit: e,
        cent: (euro * 100.).round() as i64,
        umweltkriterien: false,
        analyse: None,
    }
}
fn katalog_mit(jahr: u16, aendern: impl FnOnce(&mut Vec<probe::Zeile>)) -> Katalog {
    let mut z: Vec<_> = PREISE.iter().map(|p| position(p.0, p.1, p.2, "erfunden")).collect();
    // Der Import erkennt die Sprache einer Datei an ihren Einheiten. m², m³ und
    // kg heißen in beiden Sprachen gleich, ein Stück nicht.
    z.push(position("99.01.01.01.A", Stueck, 1., "Zeile zum Erkennen der Sprache"));
    aendern(&mut z);
    probe::bauen(jahr, &z).unwrap()
}
/// Der Katalog mit den Preisen aus dem Prüfblatt.
fn erfunden() -> &'static Katalog {
    static K: LazyLock<Katalog> = LazyLock::new(|| katalog_mit(2026, |_| {}));
    &K
}

const FENSTER: u32 = 5;
const LANGE_WAND: u32 = 1;

/// Raum 5,00 × 4,00 m aus dem Prüfblatt. `breite` ist die Breite von Fenster 1.
fn raum(breite: f64) -> (Doc, Book) {
    let (x0, y0, x1, y1) = (-0.195, -0.195, 5.195, 4.195);
    let mut doc = Doc::default();
    for (id, a, b) in [
        (1, (x0, y0), (x1, y0)),
        (2, (x1, y0), (x1, y1)),
        (3, (x1, y1), (x0, y1)),
        (4, (x0, y1), (x0, y0)),
    ] {
        doc.items.push(Item {
            id,
            kind: Kind::Wall,
            a: Pt::new(a.0, a.1),
            b: Pt::new(b.0, b.1),
            thick: 0.39,
            height: 2.6,
            ..Item::default()
        });
    }
    for (id, host, a, b) in [
        (FENSTER, 1, (1.5, y0), (1.5 + breite, y0)),
        (6, 3, (3.1, y1), (1.9, y1)),
    ] {
        doc.items.push(Item {
            id,
            kind: Kind::Window,
            host,
            a: Pt::new(a.0, a.1),
            b: Pt::new(b.0, b.1),
            sill: 0.9,
            height: 1.4,
            ..Item::default()
        });
    }
    let mut book = Book::default();
    let spec = Spec {
        outside: 10.,
        insulation: 120.,
        core: 240.,
        inside: 20.,
        recess: 115.,
        frame: 82.,
        gap: 12.,
        overlap: 28.,
        wood: false,
        ..Spec::default()
    };
    assert_eq!((spec.total(), spec.core_name()), (390., "Mauerwerk"));
    for id in 1..=4 {
        book.walls.insert(id, spec.clone());
    }
    let ring = vec![Pt::new(-0.39, -0.39), Pt::new(5.39, -0.39), Pt::new(5.39, 4.39), Pt::new(-0.39, 4.39)];
    let mut platte = Body::new(Koerper::Slab, ring, &book);
    platte.depth = 0.2;
    platte.label = "Bodenplatte".into();
    book.volumes.footings.bases.push(Base::body(&platte.id));
    book.volumes.bodies.push(platte);
    (doc, book)
}
fn rechne(doc: &Doc, book: &Book) -> Gebaeudekosten {
    gebaeude(&mut Speicher::default(), doc, book, Some(erfunden()), &Abbruch::default()).unwrap()
}
fn plan(breite: f64) -> Box<Plan> {
    let (doc, book) = raum(breite);
    probe::geladen();
    let mut p = Box::new(Plan::new(&eframe::egui::Context::default()));
    p.load_project(doc, book, "KOS-02");
    p
}
#[track_caller]
fn nah(ist: f64, soll: f64) {
    assert!((ist - soll).abs() < 1e-6, "{ist} statt {soll}");
}
/// Menge einer Bauteilart an einem Objekt.
#[track_caller]
fn menge(g: &Gebaeudekosten, art: &str, objekt: u32, e: Einheit) -> f64 {
    let treffer: Vec<_> =
        g.bauteile.iter().filter(|b| b.posten.art == art && b.posten.objekt == Some(objekt)).collect();
    assert_eq!(treffer.len(), 1, "{art} an {objekt}");
    treffer[0].posten.menge_in(e).unwrap()
}
fn betrag(g: &Gebaeudekosten, passt: impl Fn(&Bauteil) -> bool) -> i64 {
    g.bauteile.iter().filter(|b| passt(b)).map(Bauteil::cent).sum()
}
fn wand(g: &Gebaeudekosten, id: u32) -> i64 {
    betrag(g, |b| b.posten.objekt == Some(id))
}
fn typ_von(g: &Gebaeudekosten, art: &str) -> String {
    g.bauteile.iter().find(|b| b.posten.art == art).unwrap().typ.clone()
}
/// Eigener Stahlgehalt der Bodenplatte in kg je m³ Beton.
fn mit_stahl(doc: &Doc, book: &mut Book, kg: f64) {
    let g = rechne(doc, book);
    let t = typ_von(&g, "gruendung/bodenplatte");
    let Some(Zuordnung::Positionen { mut liste }) = g.vorschlag(&t) else { panic!("Vorschlag fehlt") };
    let stahl = liste.iter_mut().find(|a| annahme(&a.leistung).is_some()).unwrap();
    stahl.eigener_wert(kg);
    assert_eq!((stahl.leistung.as_str(), stahl.faktor), ("Betonstahl", Some(kg)));
    let a = Auftrag::Zuordnen { bauteiltyp: t.clone(), positionen: liste };
    a.anwenden(&mut book.costs, &BTreeSet::from([t]), Some(erfunden())).unwrap();
}
fn eigener(preis: f64) -> Rate {
    Rate {
        unit: Some(preis),
        currency: "EUR".into(),
        date: "2026-12-28".into(),
        source: "Erfundener Prüfpreis".into(),
        threshold: 0.,
    }
}

#[test]
fn mengen_stimmen_mit_der_handrechnung() {
    let (doc, book) = raum(1.2);
    let g = rechne(&doc, &book);
    for id in [1, 3] {
        nah(menge(&g, "wand/aussenputz", id, Quadratmeter), 13.717136);
        nah(menge(&g, "wand/daemmung", id, Quadratmeter), 13.097418667);
        nah(menge(&g, "wand/kern", id, Quadratmeter), 12.048);
        nah(menge(&g, "wand/kern", id, Kubikmeter), 2.89152);
        nah(menge(&g, "wand/innenputz", id, Quadratmeter), 12.13628);
    }
    for id in [2, 4] {
        nah(menge(&g, "wand/aussenputz", id, Quadratmeter), 12.402);
        nah(menge(&g, "wand/daemmung", id, Quadratmeter), 12.064);
        nah(menge(&g, "wand/kern", id, Kubikmeter), 2.67072);
        nah(menge(&g, "wand/innenputz", id, Quadratmeter), 10.452);
    }
    for id in [5, 6] {
        nah(menge(&g, "oeffnung/fenster", id, Quadratmeter), 1.68);
    }
    let platte: Vec<_> = g.bauteile.iter().filter(|b| b.posten.art == "gruendung/bodenplatte").collect();
    assert_eq!(platte.len(), 1);
    for (e, soll) in [(Kubikmeter, 5.52568), (Quadratmeter, 27.6284), (Meter, 21.12)] {
        nah(platte[0].posten.menge_in(e).unwrap(), soll);
    }
    nah(g.bgf.unwrap(), 27.6284);
    // Vier Wände mit vier Schichten, zwei Fenster und die Platte. Sonst nichts.
    assert_eq!(g.bauteile.len(), 4 * 4 + 2 + 1);
}

#[test]
fn summe_stimmt_mit_der_handrechnung() {
    let (doc, mut book) = raum(1.2);
    let g = rechne(&doc, &book);
    // Der Betonstahl steht mit angenommenen 80 kg je m³ in der Summe.
    assert_eq!((wand(&g, 1), wand(&g, 3)), (237_006, 237_006));
    assert_eq!((wand(&g, 2), wand(&g, 4)), (216_273, 216_273));
    assert_eq!((wand(&g, 5), wand(&g, 6)), (84_000, 84_000));
    assert_eq!((g.netto, g.nebenkosten, g.mwst), (1_258_526, None, None));
    assert_eq!((g.gezaehlt, g.offen), (19, 0));
    let s = stand(&g);
    assert_eq!(s.guete, Guete::Ueberschlag);
    assert_eq!((s.werte[0].name.as_str(), s.werte[0].einheit.as_str()), ("Baukosten netto", "EUR"));
    assert!(s.annahmen.iter().any(|t| t.contains("Betonstahl 80 kg je m³")), "{:?}", s.annahmen);
    nah((g.je_quadratmeter().unwrap() * 100.).round() / 100., 455.52);
    let gruppe = |t: &str| g.gruppen.iter().find(|s| s.titel == t).unwrap().cent;
    assert_eq!((gruppe("Wände"), gruppe("Fenster und Türen"), gruppe("Gründung")), (906_558, 168_000, 183_968));
    assert_eq!(g.gruppen.iter().map(|s| s.cent).sum::<i64>(), g.netto);
    assert_eq!(g.geschosse.iter().map(|s| s.1.cent).sum::<i64>(), g.netto);
    assert_eq!(geld(g.netto), "12.585,26 EUR");

    // Der Außenputz steckt im Dämmsystem und gilt nicht als offen.
    let putz = g.bauteile.iter().find(|b| b.posten.art == "wand/aussenputz").unwrap();
    assert!(putz.ohne.is_some() && putz.zeilen.is_empty() && putz.vollstaendig());

    // Ein eigener Gehalt ist keine Annahme mehr: 5,52568 m³ × 20 kg × 2 EUR mehr.
    let mut eigen = book.clone();
    mit_stahl(&doc, &mut eigen, 100.);
    let g = rechne(&doc, &eigen);
    assert_eq!(g.netto, 1_258_526 + 22_103);
    assert!(!stand(&g).annahmen.iter().any(|t| t.contains("Betonstahl")));

    // Aufschläge nur nach ausdrücklicher Wahl.
    let a = Auftrag::Aufschlaege { nebenkosten: Some(10.), mehrwertsteuer: Some(10.) };
    a.anwenden(&mut book.costs, &BTreeSet::new(), None).unwrap();
    let g = rechne(&doc, &book);
    assert_eq!((g.netto, g.nebenkosten, g.mwst), (1_258_526, Some(125_853), Some(138_438)));
    assert_eq!(g.gesamt(), 1_522_817);
}

#[test]
fn breiteres_fenster_teilt_sich_in_fenster_und_wand() {
    let kosten = |breite| {
        let (doc, book) = raum(breite);
        rechne(&doc, &book)
    };
    let (alt, neu) = (kosten(1.2), kosten(1.8));
    nah(menge(&neu, "wand/kern", LANGE_WAND, Kubikmeter), 2.68992);
    nah(menge(&neu, "wand/daemmung", LANGE_WAND, Quadratmeter), 12.274778667);
    nah(menge(&neu, "wand/innenputz", LANGE_WAND, Quadratmeter), 11.41208);
    nah(menge(&neu, "oeffnung/fenster", FENSTER, Quadratmeter), 2.52);
    assert_eq!(wand(&neu, FENSTER) - wand(&alt, FENSTER), 42_000);
    assert_eq!(wand(&neu, LANGE_WAND) - wand(&alt, LANGE_WAND), -15_368);
    assert_eq!((neu.netto, neu.netto - alt.netto), (1_285_158, 26_632));
    for id in [2, 3, 4, 6] {
        assert_eq!(wand(&neu, id), wand(&alt, id), "Bauteil {id} bleibt gleich");
    }
}

#[test]
fn bestand_rueckbau_und_neubau_bleiben_getrennt() {
    let (doc, mut book) = raum(1.2);
    book.phases = Baseline::read(&doc, &book);
    let neu = raum(1.8).0;
    let g = rechne(&neu, &book);
    let mit = |z: Zustand| g.bauteile.iter().filter(|b| b.posten.zustand == z).collect::<Vec<_>>();
    let rueckbau = mit(Zustand::Rueckbau);
    assert_eq!(rueckbau.len(), 2);
    let von = |art: &str| rueckbau.iter().find(|b| b.posten.art == art).unwrap().posten.menge;
    nah(von("rueckbau/fenster"), 1.);
    nah(von("rueckbau/wand"), 0.3276);
    let neubau = mit(Zustand::Neubau);
    assert_eq!(neubau.len(), 1, "{neubau:?}");
    assert_eq!(neubau[0].posten.objekt, Some(FENSTER));
    nah(neubau[0].posten.menge_in(Quadratmeter).unwrap(), 2.52);
    assert!(mit(Zustand::Bestand).iter().all(|b| b.cent() == 0 && !b.zaehlt()));

    // Ob die Bodenplatte steht, entscheidet der Mensch. Bis dahin ist sie offen.
    assert_eq!((g.ungeklaert, g.netto), (1, 126_000));
    let mut waehlen = |w| {
        Auftrag::OhneStufe { wahl: Some(w) }.anwenden(&mut book.costs, &BTreeSet::new(), None).unwrap();
        rechne(&neu, &book)
    };
    let g = waehlen(OhneStufe::Bestand);
    assert_eq!((g.ungeklaert, g.netto), (0, 126_000));
    let g = waehlen(OhneStufe::Neubau);
    assert_eq!((g.ungeklaert, g.netto), (0, 126_000 + 183_968));
}

#[test]
fn einzelpreis_vor_wahl_vor_vorschlag() {
    let (doc, mut book) = raum(1.2);
    let g = rechne(&doc, &book);
    let t = typ_von(&g, "wand/kern");
    let kern = |g: &Gebaeudekosten, id| {
        g.bauteile.iter().find(|b| b.posten.art == "wand/kern" && b.posten.objekt == Some(id)).unwrap().clone()
    };
    assert_eq!(kern(&g, 1).herkunft, Herkunft::Vorschlag);
    // Eine Wahl gilt für alle vier Wände.
    let a = Auftrag::Zuordnen {
        bauteiltyp: t.clone(),
        positionen: vec![Ansatz {
            leistung: "Eigener Preis".into(),
            preis: Preis::Eigen(eigener(100.)),
            einheit: Kubikmeter,
            aus: Kubikmeter,
            faktor: Some(1.),
        }],
    };
    a.anwenden(&mut book.costs, &BTreeSet::from([t.clone()]), Some(erfunden())).unwrap();
    let g = rechne(&doc, &book);
    assert!((1..=4).all(|id| kern(&g, id).herkunft == Herkunft::Gewaehlt));
    assert_eq!(kern(&g, 1).cent(), 28_915);
    // Der Preis am einzelnen Bauteil geht vor und gilt nur dort.
    let schluessel = kern(&g, 1).posten.einzel.unwrap().schluessel;
    crate::kosten::set_price(&mut book.costs, &schluessel, 200.);
    let g = rechne(&doc, &book);
    // 2,5 m² Übermessung: 2,89152 + 1,68 × 0,24 = 3,29472 m³.
    assert_eq!((kern(&g, 1).herkunft, kern(&g, 1).cent()), (Herkunft::Einzelpreis, 65_894));
    assert_eq!(kern(&g, 3).herkunft, Herkunft::Gewaehlt);
    // Zurücksetzen bringt den Vorschlag wieder.
    let a = Auftrag::Zuruecksetzen { bauteiltyp: t };
    a.anwenden(&mut book.costs, &BTreeSet::new(), None).unwrap();
    assert_eq!(kern(&rechne(&doc, &book), 3).herkunft, Herkunft::Vorschlag);
}

#[test]
fn fehlender_preis_ist_offen_und_nie_null() {
    let (doc, book) = raum(1.2);
    let ohne = gebaeude(&mut Speicher::default(), &doc, &book, None, &Abbruch::default()).unwrap();
    assert_eq!((ohne.netto, ohne.je_quadratmeter()), (0, None));
    // Nur der Außenputz im Dämmsystem braucht keinen Preis.
    assert_eq!(ohne.gezaehlt - ohne.offen, 4);
    let s = stand(&ohne);
    assert_eq!(s.guete, Guete::Offen);
    assert!(s.werte.is_empty() && !s.offen.is_empty());

    // Fremde Währung wird nicht umgerechnet und nicht addiert.
    let mut p = Posten::neu("x", 0, "moebel/stueck", "Tisch", (1., Stueck));
    let t = typ(&p);
    let mut c = Costs::default();
    let franken = Rate { currency: "CHF".into(), ..eigener(50.) };
    let ansatz = |preis| Ansatz { leistung: "Tisch".into(), preis, einheit: Stueck, aus: Stueck, faktor: Some(1.) };
    c.gebaeude.typen.insert(t, Zuordnung::Positionen { liste: vec![ansatz(Preis::Eigen(franken))] });
    let g = berechnen(vec![p.clone()], &c, None, None);
    assert_eq!((g.netto, g.offen), (0, 1));
    // Eine Menge, die sich nicht bestimmen lässt, bleibt offen.
    p.offen = Some("Umriss fehlt".into());
    let g = berechnen(vec![p], &Costs::default(), None, None);
    assert_eq!((g.offen, g.bauteile[0].grund()), (1, Some("Umriss fehlt")));

    let leer = berechnen(Vec::new(), &Costs::default(), Some(erfunden()), None);
    assert_eq!((stand(&leer).guete, leer.offener_anteil()), (Guete::Offen, None));
}

#[test]
fn vorschlag_nur_bei_passender_position() {
    let p = |art: &str, stoff: &str, mm: f64| {
        Posten::neu("x", 0, art, "", (1., Quadratmeter)).aus(stoff).dick(mm / 1000.)
    };
    let liste = |p: Posten| match vorschlag(&p, false) {
        Some(Zuordnung::Positionen { liste }) => liste,
        _ => Vec::new(),
    };
    let system = liste(p("wand/daemmung", "Mineralwolle", 140.));
    assert_eq!((system.len(), system[1].faktor), (2, Some(4.)));
    assert_eq!(liste(p("wand/daemmung", "Holzfaser", 100.)).len(), 1);
    for (art, stoff, mm) in [
        ("wand/daemmung", "Mineralwolle", 80.),
        ("wand/kern", "Mauerwerk", 200.),
        ("wand/kern", "Brettsperrholz", 90.),
        ("boden/estrich", "", 40.),
        ("technik/leitung", "", 0.),
    ] {
        assert!(liste(p(art, stoff, mm)).is_empty(), "{art} {stoff} {mm}");
    }
    // Fehlt die Dicke knapp, gilt die nächste größere und der Text sagt es.
    let naechste = |art: &str, stoff: &str, mm: f64| {
        let l = liste(p(art, stoff, mm));
        assert!(l[0].leistung.contains("nächste Dicke"), "{}", l[0].leistung);
        l
    };
    assert_eq!(naechste("wand/daemmung", "Mineralwolle", 90.).len(), 1);
    assert_eq!(naechste("wand/daemmung", "Mineralwolle", 150.)[1].faktor, Some(6.));
    assert_eq!(naechste("wand/kern", "Mauerwerk", 100.)[0].preis.stamm(), Some("02.07.03.03.B"));
    assert_eq!(naechste("wand/kern", "Mauerwerk", 210.)[0].preis.stamm(), Some("02.07.01.08.E"));
    // Aufpreis je m² und Zentimeter: nur für die 10 mm über den ersten 5 cm.
    let estrich = liste(p("boden/estrich", "", 60.));
    assert_eq!((estrich.len(), estrich[1].einheit, estrich[1].aus), (2, Kubikmeter, Quadratmeter));
    nah(estrich[1].faktor.unwrap(), 0.01);
    let k = katalog_mit(2026, |z| {
        let mut a = position("02.10.03.04.A", Quadratmeter, 3., "Aufpreis");
        a.einheit = ["m2/cm", "m2/cm"];
        z.push(a);
        z.push(position("02.10.03.01A.01", Quadratmeter, 20., "Estrich"));
    });
    let boden = Posten::neu("x", 0, "boden/estrich", "", (10., Quadratmeter)).dick(0.06);
    // 10 m² × 20 EUR + 10 m² × 1 cm × 3 EUR.
    assert_eq!(berechnen(vec![boden], &Costs::default(), Some(&k), None).netto, 23_000);
    // Glastür und Schutztür kosten anders als eine übliche Innentür.
    for art in ["oeffnung/glastuer", "oeffnung/schutztuer"] {
        assert!(vorschlag(&Posten::neu("x", 0, art, "", (1., Stueck)), false).is_none());
    }
    // Eine Wand aus Beton wird auf zwei Seiten geschalt.
    let beton = liste(p("wand/kern", "Stahlbeton", 200.));
    assert_eq!(beton.iter().map(|a| a.faktor).collect::<Vec<_>>(), [Some(1.), Some(2.), Some(70.)]);
}

/// BIM-41 · Raum 6,00 × 5,00 m. Was über einem Hohlraum liegt, bekommt nicht
/// den Preis eines einfachen Estrichs oder einer einfachen Decke.
#[test]
fn doppelboden_und_abgehaengte_decken_nach_ihrer_bauart() {
    use crate::ausbau::{self, Ort};
    // Bauteilart, Menge, Einheit und Kodex je Schicht eines Ausbautyps.
    let schichten = |typ: &str| {
        let (mut p, _) = crate::glaswand::tests::buero_plan();
        let ort = Ort::Raum { punkt: Pt::new(3., 2.5) };
        ausbau::Auftrag::Anlegen { ebene: 0, typ: typ.into(), ort, waende: vec![] }.ausfuehren(&mut p).unwrap();
        let l = Speicher::default().liste(&p.doc, &p.book, &Abbruch::default()).unwrap();
        l.iter()
            .filter(|q| q.kennung.starts_with("ausbau/"))
            .map(|q| {
                let kodex = match vorschlag(q, false) {
                    Some(Zuordnung::Positionen { liste }) => liste[0].preis.stamm().map(str::to_owned),
                    _ => None,
                };
                assert_ne!(arttitel(&q.art), q.art);
                (q.art.to_string(), q.menge, q.einheit, kodex)
            })
            .collect::<Vec<_>>()
    };
    for (typ, soll) in [
        ("DB-02", vec![("ausbau/unterdecke", 30., Quadratmeter, Some("04.05.01.02.A"))]),
        ("DB-04", vec![("ausbau/rasterdecke", 30., Quadratmeter, None)]),
        // Teppich bekommt einen angenommenen Preis, der Hohlboden keinen.
        (
            "FB-05",
            vec![
                ("boden/hohlboden", 30., Quadratmeter, None),
                ("boden/belag", 30., Quadratmeter, Some("06.02.05.02.A")),
            ],
        ),
        (
            "FB-06",
            vec![
                ("boden/hohlboden", 30., Quadratmeter, None),
                ("boden/hohlboden", 30., Quadratmeter, None),
                ("boden/belag", 30., Quadratmeter, Some("06.02.05.02.A")),
            ],
        ),
        ("SL-01", vec![("ausbau/sockelleiste", 21., Meter, None)]),
        ("SL-02", vec![("ausbau/sockelleiste", 21., Meter, Some("05.10.03.01.A"))]),
    ] {
        let ist = schichten(typ);
        assert_eq!(ist.len(), soll.len(), "{typ}: {ist:?}");
        for (i, (art, menge, einheit, kodex)) in ist.iter().zip(soll) {
            assert_eq!((i.0.as_str(), i.2, i.3.as_deref()), (art, einheit, kodex), "{typ}");
            nah(i.1, menge);
        }
    }
}

#[test]
fn rinne_und_fallrohr_nach_mass() {
    let p = |art: &str, form: &str, mm: f64| Posten::neu("x", 0, art, "", (1., Meter)).aus(form).dick(mm / 1000.);
    let kodex = |p: Posten| match vorschlag(&p, false) {
        Some(Zuordnung::Positionen { liste }) => liste[0].preis.stamm().map(str::to_owned),
        _ => None,
    };
    assert_eq!(kodex(p("dach/rinne", "Halbrund", 330.)).as_deref(), Some("08.20.01.02.A"));
    assert_eq!(kodex(p("dach/rinne", "Kasten", 400.)).as_deref(), Some("08.20.02.03.A"));
    assert_eq!(kodex(p("dach/fallrohr", "", 100.)).as_deref(), Some("08.20.11.02.A"));
    for x in [p("dach/rinne", "", 330.), p("dach/rinne", "Kasten", 250.), p("dach/fallrohr", "", 0.)] {
        assert_eq!(kodex(x), None);
    }
}

/// Im Projekt steht nur der Bezug. Er findet die Position in der nächsten
/// Ausgabe wieder und meldet, was sich geändert hat.
#[test]
fn wahl_uebersteht_eine_neue_ausgabe() {
    let (doc, mut book) = raum(1.2);
    let g = rechne(&doc, &book);
    let t = typ_von(&g, "oeffnung/fenster");
    let Some(Zuordnung::Positionen { liste }) = g.vorschlag(&t) else { panic!("Vorschlag fehlt") };
    let waehlen = Auftrag::Zuordnen { bauteiltyp: t.clone(), positionen: liste };
    // Ohne Verzeichnis gibt es keinen Bezug und damit keine Wahl.
    assert!(waehlen.anwenden(&mut book.costs, &BTreeSet::from([t.clone()]), None).is_err());
    waehlen.anwenden(&mut book.costs, &BTreeSet::from([t.clone()]), Some(erfunden())).unwrap();
    book.costs.validate().unwrap();
    let Zuordnung::Positionen { liste } = &book.costs.gebaeude.typen[&t] else { panic!() };
    assert!(matches!(&liste[0].preis, Preis::Position(b) if b.stamm == "03.05.02.01.A"));
    let text = crate::detail::encode(&doc, &book);
    assert!(text.contains("03.05.02.01.A") && !text.contains("TST26_"));

    const FENSTER_KODEX: &str = "03.05.02.01.A";
    let fenster = |k: &Katalog| {
        let g = gebaeude(&mut Speicher::default(), &doc, &book, Some(k), &Abbruch::default()).unwrap();
        g.bauteile.iter().find(|b| b.typ == t).unwrap().zeilen[0].clone()
    };
    let neu = |z: Option<probe::Zeile>| {
        katalog_mit(2027, |l| {
            l.retain(|x| x.stamm != FENSTER_KODEX);
            l.extend(z);
        })
    };
    // Neuer Preis, gleicher Text: 1,68 m² × 600 EUR.
    let z = fenster(&neu(Some(position(FENSTER_KODEX, Quadratmeter, 600., "erfunden"))));
    assert_eq!((z.cent, z.hinweis.is_some()), (Some(100_800), false));
    assert!(z.quelle.contains("2027"), "{}", z.quelle);
    // Anderer Text: Der Preis gilt, ist aber zu prüfen.
    let z = fenster(&neu(Some(position(FENSTER_KODEX, Quadratmeter, 600., "anders"))));
    assert_eq!((z.cent, z.hinweis.is_some()), (Some(100_800), true));
    // Andere Einheit, fehlender Preis oder entfallene Position bleiben offen.
    for p in [
        Some(position(FENSTER_KODEX, Stueck, 600., "erfunden")),
        Some(position(FENSTER_KODEX, Quadratmeter, 0., "erfunden")),
        None,
    ] {
        let z = fenster(&neu(p));
        assert!(z.cent.is_none() && z.offen.is_some(), "{z:?}");
    }
}

#[test]
fn sichern_oeffnen_und_rueckgaengig() {
    let mut p = plan(1.2);
    let vorher = p.book.costs.clone();
    assert!(vorher.is_empty());
    let t = typ_von(&rechne(&p.doc, &p.book), "wand/innenputz");
    let schritte = p.back.len();
    p.baukosten_aendern(&Auftrag::OhnePreis { bauteiltyp: t.clone(), grund: "Eigenleistung".into() }).unwrap();
    assert_eq!(p.back.len(), schritte + 1);
    let nachher = p.book.costs.clone();
    let (_, geladen) = crate::detail::decode(crate::detail::encode(&p.doc, &p.book).as_bytes()).unwrap();
    assert_eq!(geladen.costs, nachher);
    // Zweimal dasselbe ist kein neuer Schritt.
    assert!(p.baukosten_aendern(&Auftrag::OhnePreis { bauteiltyp: t, grund: "Eigenleistung".into() }).is_err());
    p.history(false);
    assert_eq!(p.book.costs, vorher);
    p.history(true);
    assert_eq!(p.book.costs, nachher);

    // Projekte mit Einzelpreisen aus MEN-01 bleiben lesbar und unverändert.
    let alt = json!({"rates": {"layer/x/1": {"unit": 12.5, "currency": "EUR", "date": "2026-12-12",
        "source": "Angebot 7", "threshold": 2.5}}});
    let c: Costs = serde_json::from_value(alt.clone()).unwrap();
    c.validate().unwrap();
    assert!(c.gebaeude.is_empty());
    assert_eq!(serde_json::to_value(&c).unwrap(), alt);
}

#[test]
fn unsinnige_auftraege_aendern_nichts() {
    let mut c = Costs::default();
    let typen = BTreeSet::from(["wand/kern|Mauerwerk|240".to_owned()]);
    let t = typen.first().unwrap().clone();
    let position = |kodex: &str, faktor| Ansatz {
        leistung: "Mauerwerk".into(),
        preis: Preis::Kodex(kodex.into()),
        einheit: Kubikmeter,
        aus: Kubikmeter,
        faktor,
    };
    let zuordnen = |t: &str, positionen| Auftrag::Zuordnen { bauteiltyp: t.into(), positionen };
    for a in [
        zuordnen("wand/kern|Gold|240", vec![position("02.07.01.08.E", Some(1.))]),
        zuordnen(&t, vec![]),
        zuordnen(&t, vec![position("99.99.99.99.A", Some(1.))]),
        zuordnen(&t, vec![position("BOL25_02.07.01.08.E", Some(1.))]),
        zuordnen(&t, vec![position("02.07.01.08.E", Some(0.))]),
        zuordnen(&t, vec![position("02.07.01.08.E", Some(f64::NAN))]),
        Auftrag::OhnePreis { bauteiltyp: t.clone(), grund: "  ".into() },
        Auftrag::Zuruecksetzen { bauteiltyp: t.clone() },
        Auftrag::Aufschlaege { nebenkosten: Some(-1.), mehrwertsteuer: None },
        Auftrag::Aufschlaege { nebenkosten: None, mehrwertsteuer: Some(101.) },
    ] {
        assert!(a.anwenden(&mut c, &typen, Some(erfunden())).is_err(), "{a:?}");
        assert!(c.is_empty());
    }
}

#[test]
fn agent_schlaegt_vor_und_der_mensch_uebernimmt() {
    use crate::agent::fachauftraege::probe::{ablauf, Fall};
    let mut p = plan(1.2);
    let t = typ_von(&rechne(&p.doc, &p.book), "wand/kern");
    let auftrag = |t: &str| {
        json!({"vorgang": "zuordnen", "bauteiltyp": t, "positionen": [{
            "leistung": "Mauerwerk laut Angebot", "einheit": "kubikmeter", "aus": "kubikmeter", "faktor": 1,
            "preis": {"eigen": {"unit": 300, "currency": "EUR", "source": "Angebot 7", "date": "2026-12-28"}}}]})
    };
    let fall = Fall {
        fach: &FACHAUFTRAG,
        gut: auftrag(&t),
        unbekannt: auftrag("wand/kern|Gold|240"),
        stand: |p| p.book.costs.clone(),
    };
    let v = ablauf(&mut p, &fall);
    // 11,12448 m³ × 300 EUR, je Wand gerundet: 2 × 867,46 + 2 × 801,22.
    let summe = v.aenderungen.iter().find(|z| z.titel == "Baukosten netto").unwrap();
    assert_eq!(summe.nachher.as_deref(), Some("3.337,36 EUR"));
    assert!(v.betroffen[0].contains("4 Bauteile"), "{:?}", v.betroffen);
}

#[test]
fn bereich_zeigt_die_uebersicht() {
    use eframe::egui::{vec2, Context, Pos2, RawInput, Rect};
    let c = Context::default();
    probe::geladen();
    let mut p = Plan::new(&c);
    let (doc, book) = raum(1.2);
    p.load_project(doc, book, "KOS-02");
    p.open_costs();
    for groesse in [vec2(1024., 620.), vec2(1440., 900.)] {
        let eingabe =
            || RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, groesse)), ..Default::default() };
        for _ in 0..3 {
            let bild = c.run(eingabe(), |c| p.costs_ui(c));
            assert!(!bild.shapes.is_empty());
        }
        // Ansehen allein ändert nichts.
        assert!(p.costs.open && !p.costs.pending());
    }
}

/// Der Speicher liefert nach jedem Schritt dasselbe wie eine neue Rechnung.
#[test]
fn speicher_rechnet_wie_neu_und_schnell_genug() {
    use crate::{referenzgebaeude::leer, referenzwohnhaus as haus};
    let mut p = leer(haus::NAME);
    let mut speicher = Speicher::default();
    let ab = Abbruch::default();
    for a in haus::NEUBAU.iter().chain(&haus::UMBAU) {
        (a.tun)(&mut p).unwrap();
        let gemerkt = speicher.liste(&p.doc, &p.book, &ab).unwrap();
        let frisch = Speicher::default().liste(&p.doc, &p.book, &ab).unwrap();
        assert!(gemerkt == frisch, "{}", a.titel);
        for q in &frisch {
            let t = typ(q);
            assert_ne!(arttitel(&q.art), q.art, "Bezeichnung fehlt für {t}");
            assert_ne!(gruppe(q), "Weitere Bauteile", "Gruppe fehlt für {t}");
        }
    }
    // Ohne Änderung rechnet nichts neu.
    speicher.liste(&p.doc, &p.book, &ab).unwrap();
    assert_eq!(speicher.neu, 0);
    // Eine Wand im aktiven Geschoss lässt die Grundrisse der übrigen Geschosse gelten.
    let mut doc = p.doc.clone();
    let w = doc.items.iter_mut().find(|i| i.kind == Kind::Wall).unwrap();
    w.height -= 0.1;
    let start = Instant::now();
    let g = gebaeude(&mut speicher, &doc, &p.book, Some(erfunden()), &ab).unwrap();
    let dauer = start.elapsed();
    assert!(speicher.gleich > 0 && g.gezaehlt > 0);
    println!("Neu gerechnet nach einer Änderung: {} ms, {} Teile neu, {} gleich", dauer.as_millis(), speicher.neu, speicher.gleich);
    // Das Ziel gilt für die ausgelieferte, optimierte Fassung.
    if !cfg!(debug_assertions) {
        assert!(dauer.as_secs_f64() < 0.3, "{dauer:?}");
    }
    // Ein abgebrochener Lauf lässt den Speicher unverändert.
    let (neu, gleich) = (speicher.neu, speicher.gleich);
    let aus = Abbruch::default();
    aus.setzen();
    assert!(speicher.liste(&p.doc, &p.book, &aus).is_none());
    assert_eq!((speicher.neu, speicher.gleich), (neu, gleich));
}
