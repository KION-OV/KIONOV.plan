//! PLN-08 · Prüfungen gegen `Test/PLN-08/Pruefblatt.csv`. Die Sollwerte sind
//! vor dem ersten Lauf von Hand gerechnet.
use super::auftrag::Auftrag;
use super::tabelle::tabelle;
use super::*;
use crate::agent::fachauftraege::probe::{ablauf, Fall};
use crate::app::Plan;
use crate::brandschutz::formen;
use crate::referenzgebaeude::{bauen, pruefung::vergleichen, pruefung::Masse};
use crate::{oeffnung, referenzbuero, referenzhotel, referenzumbau};
use eframe::egui::Context;
use serde_json::json;
use std::collections::BTreeSet;

const PRUEFBLATT: &str = include_str!("../../Test/PLN-08/Pruefblatt.csv");
const EG: usize = 0;
const OG: usize = 1;
const DG: usize = 2;

/// Zeilen des Prüfblatts, deren Kennung mit `gruppe` beginnt.
fn blatt_mit(gruppe: char) -> &'static str {
    let kopf = PRUEFBLATT.lines().next().unwrap();
    let hier = PRUEFBLATT.lines().filter(|z| z.starts_with(gruppe) && *z != kopf);
    let text: Vec<&str> = std::iter::once(kopf).chain(hier).collect();
    assert!(text.len() > 1);
    Box::leak(text.join("\n").into_boxed_str())
}
fn umbau() -> Box<Plan> {
    bauen(&referenzumbau::GEBAEUDE).unwrap()
}
fn lesen(p: &Plan, art: Art) -> Vec<Zeile> {
    zeilen(&p.doc, &p.book, art)
}
fn zahl(z: &[Zeile], sicht: Sicht, ix: Option<usize>) -> f64 {
    auswahl(z, sicht, ix).len() as f64
}
/// Raum um den Punkt.
fn raum(z: &[Zeile], ix: usize, x: f64, y: f64) -> &Zeile {
    let trifft = |z: &&Zeile| match &z.bezug {
        Bezug::Flaeche(k) => z.geschoss == Some(ix) && formen::enthaelt(&formen::aus(k), Pt::new(x, y)),
        _ => false,
    };
    let flaeche = |z: &Zeile| z.mengen[&Spalte::Flaeche].wert.unwrap();
    z.iter()
        .filter(trifft)
        .min_by(|a, b| flaeche(a).total_cmp(&flaeche(b)))
        .unwrap_or_else(|| panic!("Kein Raum bei {x} | {y}"))
}
fn wert(z: &Zeile, s: Spalte) -> f64 {
    let m = &z.mengen[&s];
    m.wert.unwrap_or_else(|| panic!("{} {s:?}: {:?}", z.nummer, m.offen))
}

#[test]
fn tueren_je_bauzustand_stimmen_mit_der_zaehlung_von_hand() {
    let p = umbau();
    let t = lesen(&p, Art::Tuer);
    let b = bilanz(&t, None);
    vergleichen(
        blatt_mit('T'),
        Masse::from([
            ("T1", zahl(&t, Sicht::Bestand, Some(EG))),
            ("T2", zahl(&t, Sicht::Bestand, Some(OG))),
            ("T3", zahl(&t, Sicht::Bestand, Some(DG))),
            ("T4", b.bestand as f64),
            ("T5", b.rueckbau as f64),
            ("T6", b.neubau as f64),
            ("T7", b.endstand as f64),
            ("T8", b.ersetzt as f64),
            ("T9", b.umgebaut as f64),
            ("T10", b.entfaellt as f64),
            ("T11", b.neu as f64),
            ("T12", zahl(&t, Sicht::Endstand, Some(EG))),
            ("T13", zahl(&t, Sicht::Endstand, Some(OG))),
            ("T14", zahl(&t, Sicht::Endstand, Some(DG))),
        ]),
    );
    assert_eq!(b.geaendert, 0);
    let f = lesen(&p, Art::Fenster);
    let b = bilanz(&f, None);
    vergleichen(
        blatt_mit('F'),
        Masse::from([
            ("F1", b.bestand as f64),
            ("F2", b.rueckbau as f64),
            ("F3", b.neubau as f64),
            ("F4", b.endstand as f64),
            ("F5", b.ersetzt as f64),
            ("F6", b.neu as f64),
        ]),
    );
    // Alte und neue Tür verweisen aufeinander und behalten ihre Kennung.
    let ersetzt: Vec<_> = t.iter().filter(|z| z.vorgang == Vorgang::Ersetzt).collect();
    assert_eq!(ersetzt.len(), 4);
    for z in ersetzt {
        let gegen = z.gegenstueck.as_ref().unwrap();
        let g = t.iter().find(|g| g.schluessel == *gegen).unwrap();
        assert_ne!(g.zustand, z.zustand);
        assert_eq!(g.gegenstueck.as_ref(), Some(&z.schluessel));
        assert_eq!(z.objekt.is_some(), z.zustand == Zustand::Neubau);
    }
    // Das umgebaute Fenster steht als Rückbau in der Fensterliste.
    let tuer = t.iter().find(|z| z.vorgang == Vorgang::Umgebaut).unwrap();
    let fenster = f.iter().find(|z| z.vorgang == Vorgang::Umgebaut).unwrap();
    assert_eq!(fenster.zustand, Zustand::Rueckbau);
    assert_eq!(tuer.gegenstueck.as_ref(), Some(&fenster.schluessel));
}

#[test]
fn raumbuch_des_hotelzimmers_stimmt_mit_der_handrechnung() {
    let p = bauen(&referenzhotel::GEBAEUDE).unwrap();
    let r = lesen(&p, Art::Raum);
    let (z, bad) = (raum(&r, OG, 5., 1.9), raum(&r, OG, 4., 4.9));
    assert_eq!((z.nummer.as_str(), bad.nummer.as_str()), ("101", "101.B"));
    vergleichen(
        blatt_mit('H'),
        Masse::from([
            ("H1", wert(z, Spalte::Flaeche)),
            ("H2", wert(z, Spalte::Umfang)),
            ("H3", wert(z, Spalte::Hoehe)),
            ("H4", wert(z, Spalte::Volumen)),
            ("H5", wert(z, Spalte::Wandflaeche)),
            ("H6", wert(z, Spalte::Tueren)),
            ("H7", wert(z, Spalte::Fenster)),
            ("H8", wert(bad, Spalte::Flaeche)),
            ("H9", wert(bad, Spalte::Umfang)),
            ("H10", wert(bad, Spalte::Volumen)),
            ("H11", wert(bad, Spalte::Wandflaeche)),
            ("H12", wert(bad, Spalte::Tueren)),
            ("H13", wert(bad, Spalte::Fenster)),
        ]),
    );
    // Drei Abzüge mit Bezug zur Öffnung: zwei Türen und ein Fenster.
    let wand = &z.mengen[&Spalte::Wandflaeche];
    assert_eq!(wand.abzuege.len(), 3);
    assert!(wand.abzuege.iter().all(|a| a.objekt.is_some()));
    assert!((wand.brutto.unwrap() - 52.63).abs() < 1e-3);
    // Ohne Bodenbelag im Modell steht dort „offen“ und keine Annahme.
    let mut m = p.book.meta.clone();
    m.lang = 0;
    assert_eq!(z.text(Spalte::Boden, &p.book, &m, &m), "offen");
    // Ohne festgehaltenen Bestand gibt es keinen Umbau.
    assert!(r.iter().all(|z| z.vorgang == Vorgang::Keiner && z.zustand == Zustand::Neubau));
}

#[test]
fn raumbuch_des_bueros_stimmt_mit_der_handrechnung() {
    let p = bauen(&referenzbuero::GEBAEUDE).unwrap();
    let r = lesen(&p, Art::Raum);
    let z = raum(&r, OG, 4.5, 2.5);
    assert_eq!((z.nummer.as_str(), z.titel.as_str()), ("1.02", "Büro 2"));
    vergleichen(
        blatt_mit('B'),
        Masse::from([
            ("B1", wert(z, Spalte::Flaeche)),
            ("B2", wert(z, Spalte::Umfang)),
            ("B3", wert(z, Spalte::Hoehe)),
            ("B4", wert(z, Spalte::Volumen)),
            ("B5", wert(z, Spalte::Wandflaeche)),
            ("B6", wert(z, Spalte::Tueren)),
            ("B7", wert(z, Spalte::Fenster)),
        ]),
    );
    assert_eq!(z.angaben[&Spalte::Boden], "Teppichfliesen");
    assert_eq!(z.angaben[&Spalte::Nutzung], "Zellenbüro");
}

#[test]
fn klick_zeigt_das_bauteil_und_eine_aenderung_die_neue_zeile() {
    let mut p = umbau();
    let t = lesen(&p, Art::Tuer);
    // Eine bestehende Innentür im Obergeschoss, während das Dach offen ist.
    let z = t.iter().find(|z| z.geschoss == Some(OG) && z.vorgang == Vorgang::Bleibt).unwrap().clone();
    p.perspective = true;
    p.listen_zeigen(&z);
    assert_eq!((p.book.index(), p.sel, p.perspective), (OG, z.objekt, false));
    let Bezug::Strecke(a, b) = z.bezug else { panic!("Tür ohne Achse") };
    let i = p.doc.items.iter().find(|i| Some(i.id) == z.objekt).unwrap();
    assert!(i.a.dist(a) < 1e-9 && i.b.dist(b) < 1e-9);

    // Breitere Tür: gleiche Zeile mit neuem Maß, im Umbau jetzt geändert.
    let schritte = p.back.len();
    let id = z.objekt.unwrap();
    let masse = oeffnung::Auftrag::Masse {
        id,
        bezug: Default::default(),
        breite: Some(1.01),
        hoehe: None,
        bruestung: None,
    };
    masse.ausfuehren(&mut p).unwrap();
    assert_eq!(p.back.len(), schritte + 1);
    let danach = lesen(&p, Art::Tuer);
    let paar: Vec<_> = danach.iter().filter(|n| n.schluessel == z.schluessel).collect();
    assert_eq!(paar.len(), 2);
    let neu = paar.iter().find(|n| n.zustand == Zustand::Neubau).unwrap();
    assert_eq!((neu.vorgang, neu.objekt), (Vorgang::Geaendert, z.objekt));
    assert_ne!(neu.angaben[&Spalte::Rohbau], z.angaben[&Spalte::Rohbau]);
    assert!((wert(neu, Spalte::Flaeche) - 1.01 * i_hoehe(&p, id)).abs() < 1e-9);
    assert_eq!(paar.iter().find(|n| n.zustand == Zustand::Rueckbau).unwrap().objekt, None);
    assert_eq!(bilanz(&danach, None).geaendert, 1);
    p.history(false);
    assert_eq!(lesen(&p, Art::Tuer), t);

    // Eine entfallene Tür öffnet ihr Geschoss, wählt aber nichts aus.
    let weg = t.iter().find(|z| z.vorgang == Vorgang::Entfaellt).unwrap().clone();
    p.listen_zeigen(&weg);
    assert_eq!((p.book.index(), p.sel), (EG, None));
}
fn i_hoehe(p: &Plan, id: u32) -> f64 {
    p.doc.items.iter().find(|i| i.id == id).unwrap().height
}

#[test]
fn auswahl_im_grundriss_markiert_die_zeile_im_fenster() {
    let c = Context::default();
    // Lädt die Schriften in den Bildschirm dieses Tests.
    drop(Box::new(Plan::new(&c)));
    let mut p = umbau();
    p.konto.ohne_ki();
    p.entry.open = false;
    p.perspective = false;
    assert!(p.switch_floor(OG));
    p.listen.zeigen(Art::Tuer, Sicht::Endstand);
    let tuer = p.doc.items.iter().find(|i| i.kind == crate::kern::Kind::Door).unwrap().id;
    p.select(Some(tuer));
    for _ in 0..3 {
        let _ = c.run(Default::default(), |c| p.ui(c));
    }
    assert_eq!(p.listen.gewaehlt().unwrap().objekt, Some(tuer));
    // Jeder Reiter lässt sich in jeder Sicht zeichnen.
    for art in Art::ALLE {
        for sicht in Sicht::ALLE {
            p.listen.zeigen(art, sicht);
            for _ in 0..2 {
                let _ = c.run(Default::default(), |c| p.ui(c));
            }
            assert!(p.listen.fenster);
        }
    }
}

#[test]
fn raeume_im_umbau_und_offene_werte() {
    let p = umbau();
    let r = lesen(&p, Art::Raum);
    // Aus Laden und Lager wird ein Büro. Beide alten Räume stehen im Rückbau.
    let buero = raum_im(&r, Sicht::Endstand, EG, 6., 7.5);
    assert_ne!(buero.vorgang, Vorgang::Bleibt);
    let alt = raum_im(&r, Sicht::Rueckbau, EG, 10., 7.5);
    assert_eq!(alt.zustand, Zustand::Rueckbau);
    let hoehe = &alt.mengen[&Spalte::Hoehe];
    assert!(hoehe.wert.is_none() && hoehe.offen.is_some());
    // Unter der Dachschräge gibt es keine einzelne lichte Höhe.
    let dach = raum_im(&r, Sicht::Endstand, DG, 3., 7.);
    for s in [Spalte::Hoehe, Spalte::Volumen, Spalte::Wandflaeche] {
        assert_eq!(dach.mengen[&s].wert, None);
        assert!(dach.rechenweg(s, &p.book.meta).unwrap().starts_with("offen, "));
    }
    assert!(wert(dach, Spalte::Flaeche) > 0.);
    // Der Fußbodenaufbau aus dem Modell steht als Bodenbelag da.
    assert!(buero.angaben[&Spalte::Boden].contains("Parkett auf Zementestrich"));
}
fn raum_im(z: &[Zeile], sicht: Sicht, ix: usize, x: f64, y: f64) -> &Zeile {
    let hier: Vec<Zeile> = auswahl(z, sicht, None).into_iter().cloned().collect();
    let marke = raum(&hier, ix, x, y).marke();
    z.iter().find(|z| z.marke() == marke).unwrap()
}

#[test]
fn bauteile_haben_kennung_bezug_und_keine_doppelten_oeffnungen() {
    let p = umbau();
    let z = lesen(&p, Art::Bauteil);
    let marken: BTreeSet<_> = z.iter().map(Zeile::marke).collect();
    assert_eq!(marken.len(), z.len(), "Jede Zeile hat ihre eigene Marke");
    assert!(z.iter().all(|z| !z.schluessel.is_empty()));
    // Der Wandfuß im Bodenaufbau ist eine Menge je Geschoss und liegt am Umriss.
    let fuss = |z: &&Zeile| z.teil.starts_with("wand/fuss");
    assert!(z.iter().filter(fuss).all(|z| matches!(z.bezug, Bezug::Flaeche(..))));
    let waende: Vec<_> = z.iter().filter(|z| z.angaben[&Spalte::Bauteilart] == "Wand" && !fuss(z)).collect();
    assert!(!waende.is_empty() && waende.iter().all(|z| matches!(z.bezug, Bezug::Strecke(..))));
    // Türen und Fenster stehen in ihren eigenen Listen.
    let fremd = |t: &str| t.starts_with("oeffnung/") && !t.starts_with("oeffnung/verschattung");
    assert!(z.iter().all(|z| !fremd(&z.teil) && !matches!(z.teil.as_str(), "rueckbau/tuer" | "rueckbau/fenster")));
    // Abgebrochene und neue Teile sind getrennt.
    let b = bilanz(&z, None);
    assert!(b.rueckbau > 0 && b.neubau > 0 && b.bestand > b.rueckbau);
}

#[test]
fn tabelle_hat_alle_spalten_und_kennt_offene_angaben() {
    let p = umbau();
    let mut m = p.book.meta.clone();
    for lang in 0..4 {
        m.lang = lang;
        for art in Art::ALLE {
            let z = lesen(&p, art);
            let t = tabelle(&auswahl(&z, Sicht::Endstand, None), &p.book, &m, art, Sicht::Endstand);
            assert_eq!(t.columns.len(), Spalte::alle(art).len());
            assert!(!t.rows.is_empty() && t.rows.iter().all(|r| r.len() == t.columns.len()));
        }
    }
    m.lang = 0;
    let z = lesen(&p, Art::Tuer);
    let csv = crate::mengen::csv(&tabelle(&auswahl(&z, Sicht::Neubau, None), &p.book, &m, Art::Tuer, Sicht::Neubau), &m);
    assert!(csv.contains("Türliste · Neubau") && csv.contains("offen"), "{csv}");
}

#[test]
fn spalten_passen_auf_blatt_und_fenster() {
    for art in Art::ALLE {
        let blatt: f32 = Spalte::blatt(art).iter().map(|s| s.1).sum();
        assert!(blatt <= blatt::BREITE, "{art:?} {blatt}");
        let fenster: f32 = Spalte::kurz(art).iter().map(|s| s.1).sum();
        assert!(fenster <= 560., "{art:?} {fenster}");
        assert!(Spalte::blatt(art).iter().chain(Spalte::kurz(art)).all(|s| Spalte::alle(art).contains(&s.0)));
    }
}

#[test]
fn nummern_sortieren_wie_gelesen() {
    for richtig in [["F-2", "F-9", "F-10"], ["1.02", "1.2.B", "1.10"], ["101", "101.B", "102"]] {
        let mut t = [richtig[2], richtig[0], richtig[1]].map(natuerlich);
        t.sort();
        assert_eq!(t, richtig.map(natuerlich));
    }
}

#[test]
fn listen_liegen_auf_blaettern_in_einem_schritt() {
    let mut p = umbau();
    let vorher = p.book.sheets.clone();
    let (schritte, blaetter) = (p.back.len(), vorher.blattzahl());
    let auftrag = Auftrag::AufBlaetter { liste: Art::Tuer, sicht: Sicht::Neubau, geschoss: None };
    auftrag.ausfuehren(&mut p).unwrap();
    assert_eq!((p.back.len(), p.book.sheets.blattzahl()), (schritte + 1, blaetter + 1));
    // Zweimal dasselbe legt nichts doppelt an.
    assert!(auftrag.ausfuehren(&mut p).unwrap_err().contains("schon"));
    // Speichern und Öffnen erhalten das Blatt.
    let (d, b) = crate::detail::decode(crate::detail::encode(&p.doc, &p.book).as_bytes()).unwrap();
    assert!(b.sheets == p.book.sheets && d == p.doc);
    assert!(b.sheets.fehler(&d, &b).is_empty(), "{:?}", b.sheets.fehler(&d, &b));
    p.history(false);
    assert!(p.book.sheets == vorher);
}

#[test]
fn auftraege_lesen_sich_mit_vorgaben() {
    let a = Auftrag::aus_json(r#"{"auftrag":"auf_blaetter","liste":"tuer"}"#).unwrap();
    assert_eq!(a, Auftrag::AufBlaetter { liste: Art::Tuer, sicht: Sicht::Endstand, geschoss: None });
    assert!(Auftrag::aus_json(r#"{"auftrag":"auf_blaetter","liste":"dach"}"#).is_err());
    let l: Blattliste = serde_json::from_str(r#"{"art":"raum"}"#).unwrap();
    assert_eq!(l, Blattliste { art: Art::Raum, sicht: Sicht::Endstand, geschoss: None, teil: 0 });
}

#[test]
fn ki_agent_legt_listen_auf_und_zaehlt() {
    let mut p = umbau();
    let auskunft = json!({"auftrag": "auskunft", "liste": "tuer"}).to_string();
    let v = (FACHAUFTRAG.vorschau)(&p, &auskunft).unwrap();
    assert!(v.auskunft);
    let zahl = |t: &str| v.aenderungen.iter().find(|z| z.titel == t).unwrap().nachher.clone().unwrap();
    assert_eq!((zahl("Ersetzt"), zahl("Rückbau"), zahl("Neubau")), ("2".into(), "3".into(), "7".into()));
    assert!((FACHAUFTRAG.ausfuehren)(&mut p, &auskunft).is_err());

    let gut = json!({"auftrag": "auf_blaetter", "liste": "tuer", "sicht": "endstand"});
    let unbekannt = json!({"auftrag": "auf_blaetter", "liste": "tuer", "geschoss": 77});
    let stand = |p: &Plan| p.book.sheets.clone();
    let v = ablauf(&mut p, &Fall { fach: &FACHAUFTRAG, gut, unbekannt, stand });
    assert_eq!(v.betroffen.len(), 1);
}
