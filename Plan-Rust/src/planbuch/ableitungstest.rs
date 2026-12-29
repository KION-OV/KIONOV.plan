//! PLN-05 · Abnahme am Referenzwohnhaus: Die Traufe steigt um 0,20 m, danach
//! passen alle Höhen in Schnitt und Ansichten und alle Blattverweise.
use super::*;
use super::{abwicklung, blattarten, dachbild, hoehen, layout, stand};
use crate::baukoerper::dach::{daecher, Aenderung};
use crate::querschnitt::Axis;
use crate::referenzgebaeude::{ausfuehren, leer};
use crate::referenzwohnhaus::{GEBAEUDE, NAME};

/// Vor dem ersten Lauf von Hand gerechnet. Siehe `Test/PLN-05`.
const PRUEFBLATT: &str = include_str!("../../Test/PLN-05/Pruefblatt.csv");
const EG: usize = 1;

struct Soll {
    vorher: f64,
    nachher: f64,
    toleranz: f64,
}
fn soll(kennung: &str) -> Soll {
    let zeile = PRUEFBLATT.lines().find(|z| z.split(';').next() == Some(kennung)).unwrap();
    let f: Vec<&str> = zeile.split(';').collect();
    let zahl = |i: usize| f[i].parse::<f64>().unwrap();
    Soll { vorher: zahl(2), nachher: zahl(3), toleranz: zahl(5) }
}
fn pruefe(kennung: &str, wert: f64, nachher: bool) {
    let s = soll(kennung);
    let erwartet = if nachher { s.nachher } else { s.vorher };
    assert!((wert - erwartet).abs() <= s.toleranz + 1e-9, "{kennung}: {wert} statt {erwartet}");
}
/// Sollhöhe in der Schreibweise des Blatts.
fn kote(kennung: &str, nachher: bool) -> String {
    let s = soll(kennung);
    blattarten::kote(if nachher { s.nachher } else { s.vorher }, 0)
}

fn haus() -> Box<Plan> {
    let mut p = leer(NAME);
    ausfuehren(&mut p, GEBAEUDE.neubau).unwrap();
    p.book.meta.date = "2026-12-29".into();
    // Quer zum First durch das Haupthaus.
    p.book.section = Some(Axis { a: Pt::new(3., -1.), b: Pt::new(3., 10.) });
    p
}
fn raum(p: &Plan) -> String {
    p.raum_im_plansatz(EG, Pt::new(2., 7.4)).unwrap()
}
fn abgeleitet() -> Box<Plan> {
    let mut p = haus();
    let raum = Some(raum(&p));
    Auftrag::Ableiten { raum }.ausfuehren(&mut p).unwrap();
    p
}
fn traufe_heben(p: &mut Plan) {
    let d = &daecher(&p.book)[0];
    let a = Aenderung::Traufe { dach: d.id.clone(), hoehe: d.traufe + 0.2 };
    p.dach_setzen(a).unwrap();
}
fn blatt(p: &Plan, nr: &str) -> layout::Layout {
    let ix = p.book.sheets.pages.iter().position(|s| s.nr == nr).unwrap_or_else(|| panic!("{nr} fehlt"));
    layout::compose(&p.doc, &p.book, &p.book.sheets, ix).unwrap()
}
fn veraltet(p: &Plan) -> Vec<String> {
    let nummern = p.book.sheets.pages.iter().map(|s| s.nr.clone());
    nummern.filter(|nr| !blatt(p, nr).veraltet.is_empty()).collect()
}
fn hat(l: &layout::Layout, text: &str) -> bool {
    l.page.d.marks.iter().any(|m| matches!(m, Mark::Text(_, t, ..) if t == text))
}

#[test]
fn hoehen_im_modell_stimmen_mit_dem_pruefblatt() {
    let mut p = haus();
    for nachher in [false, true] {
        let d = hoehen::dachhoehen(&p.book);
        assert_eq!(d.len(), 2);
        for (k, wert) in [("T1", d[0].traufe), ("T2", d[0].first), ("T3", d[1].traufe), ("T4", d[1].first)] {
            pruefe(k, wert, nachher);
        }
        let h = p.book.house.as_ref().unwrap();
        for (k, wert) in [("H1", h.z(0)), ("H2", h.z(1)), ("H3", h.z(2)), ("H4", h.top())] {
            pruefe(k, wert, nachher);
        }
        // Die gezeichneten Dachflächen enden auf derselben Höhe.
        let b = &p.book;
        let hoechste = |id: &[String]| {
            let k = dachbild::koerper(&p.doc, b, |p| (p.x, p.y));
            let kanten = k.iter().filter(|k| id.contains(&k.id)).flat_map(|k| k.kanten.iter().flatten().map(|q| q[1]).collect::<Vec<_>>());
            kanten.fold(f64::NEG_INFINITY, f64::max)
        };
        pruefe("T2", hoechste(&d[0].koerper), nachher);
        if !nachher {
            traufe_heben(&mut p);
        }
    }
}

/// Abnahme PLN-05.
#[test]
fn nach_der_traufaenderung_passen_alle_hoehen_und_blattverweise() {
    let mut p = abgeleitet();
    let nummern: Vec<_> = p.book.sheets.pages.iter().map(|s| s.nr.clone()).collect();
    pruefe("B1", nummern.len() as f64, false);
    assert_eq!(nummern, ["L-01", "A-01", "A-02", "A-03", "A-04", "A-05", "W-01"]);
    pruefe("B2", veraltet(&p).len() as f64, false);

    let hoehen_auf = |p: &Plan, nachher: bool| {
        for (nr, kennungen) in [
            ("L-01", &["T1", "T2", "T3", "T4"][..]),
            ("A-04", &["T1", "T2", "H1", "H2", "H3", "H4"][..]),
            ("A-05", &["T1", "T2", "T3", "T4", "H1", "H2", "H3", "H4"][..]),
        ] {
            let l = blatt(p, nr);
            assert!(l.errors.is_empty(), "{nr}: {:?}", l.errors);
            for k in kennungen {
                assert!(hat(&l, &kote(k, nachher)), "{nr}: {k} {} fehlt", kote(k, nachher));
            }
            // Vom jeweils anderen Stand bleibt nichts stehen.
            for k in ["T1", "T2"] {
                assert!(!hat(&l, &kote(k, !nachher)), "{nr}: {k} zeigt beide Stände");
            }
        }
    };
    hoehen_auf(&p, false);

    traufe_heben(&mut p);
    let alt = veraltet(&p);
    pruefe("B2", alt.len() as f64, true);
    assert_eq!(alt, ["L-01", "A-04", "A-05"]);
    // Bis zum Nachführen zeigt jedes Blatt seinen festgehaltenen Stand.
    hoehen_auf(&p, false);
    assert!(hat(&blatt(&p, "A-05"), "VERALTET"));
    assert!(!hat(&blatt(&p, "A-02"), "VERALTET"));
    let fehler = revision::prepare(&p.doc, &p.book, &p.book.sheets, &super::fassung::Freigabe::neu("Mara Beispiel").unwrap()).err().unwrap();
    assert!(fehler.contains("L-01") && fehler.contains("nachführen"), "{fehler}");

    let vorher = p.book.sheets.clone();
    let text = Auftrag::Nachfuehren { blaetter: vec![] }.ausfuehren(&mut p).unwrap();
    assert!(text.contains("3 Blätter") && text.contains("L-01, A-04, A-05"), "{text}");
    assert!(veraltet(&p).is_empty());
    hoehen_auf(&p, true);
    assert!(!hat(&blatt(&p, "A-05"), "VERALTET"));
    assert_eq!(p.book.sheets.staende.len(), 1, "Der alte Stand wird nicht mehr gebraucht");
    verweise_pruefen(&p);

    // Ein Schritt im Verlauf.
    assert!(p.apply_step(false).unwrap());
    assert_eq!(p.book.sheets, vorher);
    assert_eq!(veraltet(&p), alt);
    assert!(p.apply_step(true).unwrap());
    assert!(veraltet(&p).is_empty());
}

/// Marke und Zielblatt aller Verweise mit Zeichen, je Blatt.
fn marken(p: &Plan, nr: &str) -> Vec<(String, String)> {
    let l = blatt(p, nr);
    let s = &p.book.sheets;
    let mut out = Vec::new();
    for v in l.windows.iter().flat_map(|w| &w.pins) {
        let Some(marke) = &v.marke else { continue };
        let (i, j) = layout::linked(s, &v.ziel).unwrap_or_else(|| panic!("{nr}: {marke} ohne Ziel"));
        assert!(s.pages[i].views.get(j).is_some());
        // Im Zeichen steht genau die Nummer des Zielblatts.
        let im_zeichen = l.page.d.marks.iter().any(|m| {
            matches!(m, Mark::Text(q, t, ..) if *t == s.pages[i].nr && (*q - v.ort).length() < 5.)
        });
        assert!(im_zeichen, "{nr}: {marke} nennt nicht {}", s.pages[i].nr);
        out.push((marke.clone(), s.pages[i].nr.clone()));
    }
    out.sort();
    out
}
fn verweise_pruefen(p: &Plan) {
    let paare = |v: &[(&str, &str)]| -> Vec<(String, String)> { v.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect() };
    let rundum = [("A", "A-04"), ("A", "A-04"), ("N", "A-05"), ("O", "A-05"), ("S", "A-05"), ("W", "A-05")];
    assert_eq!(marken(p, "L-01"), paare(&rundum));
    assert_eq!(marken(p, "A-01"), paare(&rundum));
    let mut eg = rundum.to_vec();
    eg.push(("W", "W-01"));
    assert_eq!(marken(p, "A-02"), paare(&eg));
    assert_eq!(marken(p, "W-01"), paare(&[("G", "A-02")]));
}

#[test]
fn blattnummern_in_den_zeichen_folgen_der_umnummerierung() {
    let mut p = abgeleitet();
    verweise_pruefen(&p);
    let schnitt = p.book.sheets.pages.iter_mut().find(|s| s.nr == "A-04").unwrap();
    schnitt.nr = "S-10".into();
    assert_eq!(marken(&p, "L-01")[..2], [("A".to_owned(), "S-10".to_owned()), ("A".to_owned(), "S-10".to_owned())]);
    // Eine neue Nummer ist keine Modelländerung.
    assert!(veraltet(&p).is_empty());
}

#[test]
fn schnittlinie_und_abwicklung_haben_die_masse_des_pruefblatts() {
    let p = abgeleitet();
    let l = blatt(&p, "A-02");
    let enden: Vec<Pos2> = l.windows[0].pins.iter().filter(|v| matches!(v.ziel, Source::Section(_))).map(|v| v.ort).collect();
    assert_eq!(enden.len(), 2);
    pruefe("V1", f64::from(enden[0].distance(enden[1])), false);

    let meta = p.book.meta.clone();
    let key = raum(&p);
    let v = blattarten::Vorlage { doc: &p.doc, book: &p.book, objekt: &key, massstab: 50, meta: &meta, zahlen: 0 };
    let z = (abwicklung::BLATTART.zeichnen)(&v).unwrap();
    assert!(z.offen.is_empty(), "{:?}", z.offen);
    // Die vier Wandflächen stehen lückenlos nebeneinander.
    let mut r = Rect::NOTHING;
    let mut flaechen = 0;
    for m in &z.bild.marks {
        let Mark::Path(q, 0xf5f2ea, w) = m else { continue };
        if *w == 0. {
            flaechen += 1;
            for &p in q {
                r.extend_with(p);
            }
        }
    }
    assert_eq!(flaechen, 4);
    pruefe("W1", f64::from(r.width()), false);
    pruefe("W2", f64::from(r.height()), false);
}

#[test]
fn stand_uebersteht_speichern_und_oeffnen() {
    let mut p = abgeleitet();
    let (doc, book) = crate::detail::decode(crate::detail::encode(&p.doc, &p.book).as_bytes()).unwrap();
    assert_eq!(book.sheets, p.book.sheets);
    for i in 0..book.sheets.pages.len() {
        let l = layout::compose(&doc, &book, &book.sheets, i).unwrap();
        assert!(l.veraltet.is_empty() && !l.ohne_stand, "{:?}", l.veraltet);
    }
    // Ein Wechsel des aktiven Geschosses ist keine Modelländerung.
    assert!(p.switch_floor(2));
    assert!(veraltet(&p).is_empty());
}

#[test]
fn blaetter_ohne_stand_bleiben_wie_bisher() {
    let p = haus();
    let s = Sheets::first(&p.book);
    let text = serde_json::to_string(&s).unwrap();
    assert!(!text.contains("\"stand\"") && !text.contains("\"staende\""));
    let alt: Sheets = serde_json::from_str(&text).unwrap();
    assert_eq!(alt, s);
    let l = layout::compose(&p.doc, &p.book, &s, 0).unwrap();
    assert!(l.veraltet.is_empty());
    assert!(l.windows[0].pins.is_empty(), "Laufende Grundrisse erhalten keine neuen Zeichen");
}

#[test]
fn einzelnes_blatt_nachfuehren_und_laufendes_blatt_festhalten() {
    let mut p = haus();
    p.book.sheets = Sheets::first(&p.book);
    let nr = p.book.sheets.pages[0].nr.clone();
    Auftrag::Nachfuehren { blaetter: vec![nr.to_lowercase()] }.ausfuehren(&mut p).unwrap();
    assert_eq!(p.book.sheets.pages[0].stand, Some(1));
    let nochmal = Auftrag::Nachfuehren { blaetter: vec![] }.ausfuehren(&mut p);
    assert!(nochmal.unwrap_err().contains("heutigen Stand"));

    let mut p = abgeleitet();
    traufe_heben(&mut p);
    Auftrag::Nachfuehren { blaetter: vec!["A-04".into()] }.ausfuehren(&mut p).unwrap();
    assert_eq!(veraltet(&p), ["L-01", "A-05"]);
    assert_eq!(p.book.sheets.staende.len(), 2);
    assert!(Auftrag::Nachfuehren { blaetter: vec!["X-99".into()] }.ausfuehren(&mut p).is_err());
    // Vorhandene Blätter entstehen nicht ein zweites Mal.
    assert!(Auftrag::Ableiten { raum: None }.ausfuehren(&mut p).unwrap_err().contains("gibt es schon"));
}

#[test]
fn fehlende_schnittlinie_macht_den_schnitt_veraltet_und_nichts_geht_verloren() {
    let mut p = abgeleitet();
    p.book.section = None;
    assert!(veraltet(&p).contains(&"A-04".to_owned()));
    let vorher = p.book.sheets.clone();
    let e = Auftrag::Nachfuehren { blaetter: vec![] }.ausfuehren(&mut p).unwrap_err();
    assert!(e.contains("A-04") && e.contains("Schnittlinie"), "{e}");
    assert_eq!(p.book.sheets, vorher);
}

#[test]
fn benannte_schnittlinie_bekommt_ein_eigenes_blatt() {
    let mut p = haus();
    p.book.section_lines.insert("B".into(), Axis { a: Pt::new(-1., 7.), b: Pt::new(15.5, 7.) });
    Auftrag::Ableiten { raum: None }.ausfuehren(&mut p).unwrap();
    let l = blatt(&p, "S-01");
    assert!(l.errors.is_empty(), "{:?}", l.errors);
    // Der Schnitt trifft Haupthaus und Anbau.
    assert!(hat(&l, &kote("T1", false)) && hat(&l, &kote("T3", false)));
    assert_eq!(marken(&p, "L-01").iter().filter(|m| m.1 == "S-01").count(), 2);
}

#[test]
fn ungueltige_staende_werden_beim_lesen_abgelehnt() {
    let p = abgeleitet();
    let mut s = p.book.sheets.clone();
    s.pages[0].stand = Some(77);
    assert!(s.validate().is_err());
    let mut s = p.book.sheets.clone();
    s.staende[0].sha256 = "0".repeat(64);
    // Die Prüfsumme passt nicht zum Inhalt: Das Blatt zeigt das Modell, meldet
    // den Fehler und geht nicht in den Druck.
    let l = layout::compose(&p.doc, &p.book, &s, 0).unwrap();
    assert!(l.ohne_stand && !l.errors.is_empty());
    assert!(layout::pdf(&p.doc, &p.book, &s).is_err());
    assert!(stand::modell(&s, &s.pages[0], &p.book).is_err());
}

#[test]
fn agent_und_hand_nutzen_dieselbe_operation() {
    let mut p = haus();
    let key = raum(&p);
    let text = serde_json::json!({ "auftrag": "ableiten", "raum": key }).to_string();
    let v = (FACHAUFTRAG.vorschau)(&p, &text).unwrap();
    assert_eq!(v.aenderungen.len(), 7);
    assert!(v.unsicher.is_empty(), "{:?}", v.unsicher);
    assert!(p.book.sheets.is_empty(), "Die Vorschau ändert nichts");
    let (hand, _) = Auftrag::Ableiten { raum: Some(key) }.anwenden(&p.doc, &p.book).unwrap();
    (FACHAUFTRAG.ausfuehren)(&mut p, &text).unwrap();
    assert_eq!(p.book.sheets, hand.sheets);
    assert!(Auftrag::aus_json(r#"{"auftrag":"nachfuehren","unbekannt":1}"#).is_err());
}

#[test]
fn enge_koten_ruecken_auseinander_und_bleiben_in_der_reihe() {
    let y = [0., 1., 2., 20.];
    let neu = hoehen::spreizen(&y, 4.);
    assert!(neu.windows(2).all(|w| w[1] - w[0] >= 4. - 1e-4), "{neu:?}");
    // Die mittlere der drei engen Zeilen bleibt auf ihrer Höhe.
    assert!((neu[1] - 1.).abs() < 1e-4 && (neu[3] - 20.).abs() < 1e-4, "{neu:?}");
}

/// PLN-07: Eine versetzte Beschriftung gilt sofort auf dem abgeleiteten Blatt
/// und macht es nicht veraltet.
#[test]
fn versetzte_beschriftung_ist_keine_modellaenderung() {
    use crate::text::schild::{Ansicht, Handlage};
    let mut p = abgeleitet();
    let vorher = blatt(&p, "A-04");
    let m = p.book.meta.clone();
    let d = schnittblatt(&p.doc, &p.book, p.book.index(), m.scale, m.lang).unwrap();
    let s = d.schilder.iter().find(|s| s.schluessel.as_deref() == Some("hoehe:first")).expect("Firstkote");
    let ort = s.ort + Pt::new(-1., 0.5);
    let lage = Handlage { ansicht: Ansicht::Schnitt, schild: "hoehe:first".into(), anker: s.anker, ort };
    crate::text::Auftrag::SchildVersetzen { id: None, lage }.ausfuehren(&mut p).unwrap();
    assert!(veraltet(&p).is_empty());
    let nachher = blatt(&p, "A-04");
    assert!(hat(&nachher, &kote("T2", false)));
    assert_ne!(vorher.windows[0].hash, nachher.windows[0].hash, "Die Kote steht noch am alten Platz");
}

/// PLN-07: Auf keinem Blatt des Plansatzes steht ein Text im Verweiszeichen.
#[test]
fn verweiszeichen_verdecken_keinen_text() {
    let p = abgeleitet();
    for nr in ["L-01", "A-01", "A-02", "A-03", "W-01"] {
        let l = blatt(&p, nr);
        for v in l.windows.iter().flat_map(|w| &w.pins).filter(|v| v.marke.is_some()) {
            // Im Kreis stehen nur die Marke und die Nummer des Zielblatts.
            let drin = l.page.d.marks.iter().filter(|m| matches!(m, Mark::Text(q, ..) if q.distance(v.ort) < 5.)).count();
            assert_eq!(drin, 2, "{nr}: {:?} bei {:?}", v.marke, v.ort);
        }
    }
}
