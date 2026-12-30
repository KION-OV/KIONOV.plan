//! KOS-05 · Der KI-Agent füllt Preislücken. Handrechnung in
//! `Plan-Rust/Test/KOS-05/Bericht.md`. Antworten und Preise sind erfunden.
use super::super::luecken::{auftrag, lesen, luecken, pakete, weg, Luecke, Wahl};
use super::*;

const PUTZ: &str = "02.09.01.03.A";
/// Prüfkatalog, in dem der Innenputz wie im Original ohne Preis steht.
fn mit_luecke_bauen() -> Katalog {
    katalog_mit(2026, |z| {
        z.iter_mut().find(|z| z.stamm == PUTZ).unwrap().cent = 0;
        z.push(position("02.09.01.01.A", Quadratmeter, 20., "Innenputz aus Kalk"));
        z.push(position("02.09.01.02.A", Quadratmeter, 4., "Aufpreis Innenputz"));
        z.push(position("01.09.01.02.A", Quadratmeter, 5., "Innenputz nur Material"));
    })
}
fn mit_luecke() -> &'static Katalog {
    static K: LazyLock<Katalog> = LazyLock::new(mit_luecke_bauen);
    &K
}
/// KI-15 · Prüfmodell mit eigener Projektkennung. Nur dieses Projekt rechnet
/// mit dem Katalog ohne Innenputzpreis.
pub(crate) fn innenputz_ohne_preis() -> (Doc, Book) {
    use std::sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    };
    static K: LazyLock<Arc<Katalog>> = LazyLock::new(|| Arc::new(mit_luecke_bauen()));
    static NR: AtomicUsize = AtomicUsize::new(0);
    let (doc, mut book) = raum(1.2);
    book.meta.uid = format!("ki15-pruefung-{}", NR.fetch_add(1, Ordering::Relaxed));
    katalog::PROBE.lock().unwrap().insert(book.meta.uid.clone(), K.clone());
    (doc, book)
}
/// Baukosten in Cent und Zahl der Bauteile ohne Preis.
pub(crate) fn netto_und_offen(p: &Plan) -> (i64, usize) {
    let g = mit_luecke_rechnen(&p.doc, &p.book);
    (g.netto, g.offen)
}
fn mit_luecke_rechnen(doc: &Doc, book: &Book) -> Gebaeudekosten {
    gebaeude(&mut Speicher::default(), doc, book, Some(mit_luecke()), &Abbruch::default()).unwrap()
}
fn stelle() -> (Doc, Book, Gebaeudekosten, Vec<Luecke>) {
    let (doc, book) = raum(1.2);
    let g = mit_luecke_rechnen(&doc, &book);
    let l = luecken(&g, &book.costs, mit_luecke());
    (doc, book, g, l)
}
fn alle_typen(g: &Gebaeudekosten) -> BTreeSet<String> {
    g.bauteile.iter().map(|b| b.typ.clone()).collect()
}

#[test]
fn luecken_bekommen_nur_vergleichbare_positionen_mit_preis() {
    let (_, _, g, l) = stelle();
    assert_eq!((g.netto, g.offen), (1_145_584, 4));
    // Vier Wände, ein Bauteiltyp, eine Frage.
    assert_eq!(l.len(), 1, "{l:?}");
    assert_eq!((l[0].typen.len(), l[0].typen[0].1, l[0].einheit), (1, Some(0), Quadratmeter));
    let k = &l[0].kandidaten;
    assert_eq!((k[0].kodex.as_str(), k[0].euro), ("02.09.01.01.A", 20.));
    for falsch in [PUTZ, "02.09.01.02.A", "01.09.01.02.A"] {
        assert!(!k.iter().any(|k| k.kodex == falsch), "{falsch}");
    }
    let p = pakete(&l);
    assert_eq!((p.len(), p[0].nummern.as_slice()), (1, &[0][..]));
    // Menge und Ort bleiben auf dem Rechner.
    for geheim in ["menge", "Erdgeschoss", "12.13", "45.17"] {
        assert!(!p[0].nutzer.contains(geheim), "{}", p[0].nutzer);
    }
}

#[test]
fn erfundene_positionen_kommen_nicht_in_die_summe() {
    let (_, _, _, l) = stelle();
    let p = &pakete(&l)[0];
    let funde = |t: &str| lesen(&l, p, t).unwrap();
    assert!(funde(r#"{"preise":[{"nr":1,"kodex":"02.99.01.01.A","grund":"klingt gut"}]}"#).is_empty());
    assert!(funde(r#"{"preise":[{"nr":7,"schaetzung":30,"grund":"fremde Nummer"}]}"#).is_empty());
    assert!(funde(r#"{"preise":[{"nr":1,"schaetzung":-3,"grund":"negativ"}]}"#).is_empty());
    assert!(funde(r#"{"preise":[{"nr":1,"schaetzung":30,"grund":" "}]}"#).is_empty());
    assert!(lesen(&l, p, "Gern, hier sind die Preise.").is_err());
    // Doppelte Nummern: die erste Antwort zählt. Ein Rahmen stört nicht.
    let f = funde(
        r#"```json
{"preise":[{"nr":1,"kodex":"02.09.01.01.A","grund":"Kalk statt Gips"},{"nr":1,"schaetzung":9,"grund":"x"}]}
```"#,
    );
    assert_eq!(f.len(), 1);
    assert!(matches!(&f[0].wahl, Wahl::Position(k) if k.kodex == "02.09.01.01.A"));
}

#[test]
fn gefuellte_luecke_zaehlt_mit_und_bleibt_gekennzeichnet() {
    let (doc, mut book, g, l) = stelle();
    let p = &pakete(&l)[0];
    let alle = alle_typen(&g);
    let putz = typ_von(&g, "wand/innenputz");
    let f = lesen(&l, p, r#"{"preise":[{"nr":1,"kodex":"02.09.01.01.A","grund":"Kalkputz statt Gipsputz."}]}"#).unwrap();
    let a = auftrag(&g, &l, &f, "2026-12-29").unwrap();
    a.anwenden(&mut book.costs, &alle, Some(mit_luecke())).unwrap();
    let neu = mit_luecke_rechnen(&doc, &book);
    // 2 × 12,13628 m² und 2 × 10,452 m² zu 20 EUR: 903,54 EUR.
    assert_eq!((neu.netto, neu.offen), (1_145_584 + 90_354, 0));
    assert_eq!((neu.agent, neu.geschaetzt), (4, 0));
    let b = neu.bauteile.iter().find(|b| b.typ == putz).unwrap();
    assert_eq!((&b.herkunft, b.zeilen.len()), (&Herkunft::Agent, 2));
    assert!(b.zeilen[0].leistung.contains("Innenputz aus Kalk"), "{}", b.zeilen[0].leistung);
    let s = stand(&neu);
    assert_eq!(s.guete, Guete::Ueberschlag);
    assert!(s.annahmen.iter().any(|t| t.contains("KI-Agenten")), "{:?}", s.annahmen);
    // Die Kennzeichnung steht im Projekt und übersteht Speichern und Laden.
    let text = serde_json::to_string(&book.costs).unwrap();
    let geladen: Costs = serde_json::from_str(&text).unwrap();
    assert_eq!(geladen.gebaeude.agent[&putz], "Kalkputz statt Gipsputz.");
    // Ein zweiter Lauf ändert nichts, was schon gewählt ist.
    assert!(a.anwenden(&mut book.costs, &alle, Some(mit_luecke())).is_err());
    assert!(luecken(&neu, &book.costs, mit_luecke()).is_empty());
    // Bestätigen macht daraus eine eigene Wahl.
    let Zuordnung::Positionen { liste } = book.costs.gebaeude.typen[&putz].clone() else { panic!("Preis fehlt") };
    let ja = Auftrag::Zuordnen { bauteiltyp: putz, positionen: liste };
    ja.anwenden(&mut book.costs, &alle, Some(mit_luecke())).unwrap();
    let fest = mit_luecke_rechnen(&doc, &book);
    assert_eq!((fest.netto, fest.agent, book.costs.gebaeude.agent.len()), (neu.netto, 0, 0));
}

#[test]
fn schaetzung_steht_getrennt_und_laesst_sich_verwerfen() {
    let (doc, mut book, g, l) = stelle();
    let p = &pakete(&l)[0];
    let f = lesen(&l, p, r#"{"preise":[{"nr":1,"schaetzung":30.0,"grund":"Üblicher Gipsputz."}]}"#).unwrap();
    let a = auftrag(&g, &l, &f, "2026-12-29").unwrap();
    a.anwenden(&mut book.costs, &alle_typen(&g), Some(mit_luecke())).unwrap();
    let neu = mit_luecke_rechnen(&doc, &book);
    // Je Zeile gerundet: 2 × 364,09 EUR und 2 × 313,56 EUR.
    assert_eq!((neu.netto - g.netto, neu.geschaetzt), (135_530, 135_530));
    assert!(neu.agent_cent > neu.geschaetzt, "Der Anstrich hat einen amtlichen Preis.");
    let weg = Auftrag::Zuruecksetzen { bauteiltyp: typ_von(&g, "wand/innenputz") };
    weg.anwenden(&mut book.costs, &BTreeSet::new(), None).unwrap();
    assert_eq!((mit_luecke_rechnen(&doc, &book).netto, book.costs.gebaeude.is_empty()), (g.netto, true));
}

#[test]
fn sprachmodell_kann_den_sammelvorgang_nicht_selbst_ausloesen() {
    let text = r#"{"vorgang":"fuellen","positionen":{},"gruende":{}}"#;
    assert!(serde_json::from_str::<Auftrag>(text).is_err());
}

#[test]
fn auf_diesem_geraet_gilt_auch_bei_gewaehltem_chatgpt() {
    use crate::agent::fachauftraege::lauf::{Einstellung, Weg};
    let chatgpt = Einstellung { gewaehlt: true, chatgpt: true, ..Default::default() };
    assert_eq!(weg(false, chatgpt, || true), Ok(Weg::Freigabe));
    assert_eq!(weg(true, chatgpt, || true), Ok(Weg::Lokal));
    // Ohne lokales Modell wird nicht heimlich ausgewichen.
    assert!(weg(true, chatgpt, || false).is_err());
    let aus = Einstellung { ohne_ki: true, ..Default::default() };
    assert!(weg(true, aus, || true).is_err());
}
