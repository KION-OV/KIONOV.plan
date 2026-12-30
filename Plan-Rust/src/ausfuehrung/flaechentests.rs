//! PLN-17 · Boden-, Decken- und Dachplan gegen das Prüfblatt. Alle Sollwerte
//! sind von Hand gerechnet, siehe `Test/PLN-17/Handrechnung.md`.
use super::kennung::{Bauteil, Verzeichnis};
use super::raumflaechen::{enthaelt, Belegung, Geschoss};
use super::{aufbauten, bodenplan, dachaufsicht, deckenplan};
use crate::app::Plan;
use crate::ausbau::ansicht::mengenzeilen;
use crate::ausbau::geometrie::{abziehen, aus_kontur, inhalt, schneiden, Flaeche};
use crate::ausbau::verlegung::{senken, Bodenablauf, Fuge, Fugenart};
use crate::ausbau::{Art, Ausbau, Auftrag, Verlegung};
use crate::baukoerper::dach::{Ablauf, Attika, Dach, Form, Kante, Linienart, Teil, FLACH};
use crate::detail::Book;
use crate::fensterprobe::flaechenbild::{anlegen, auslaesse, belegen, mit_ablauf, wohnhaus, EG, NORDOST};
use crate::flachdach::{Flachdach, Notweg, Wegart};
use crate::kern::{Doc, Pt};
use crate::planblatt::Mark;
use crate::planbuch::blattarten::{kote, Blattart, Vorlage, Zeichnung};
use eframe::egui::Context;
use std::collections::BTreeSet;
use std::f64::consts::SQRT_2;

const PRUEFBLATT: &str = include_str!("../../Test/PLN-17/Pruefblatt.csv");

fn spalte(kennung: &str, i: usize) -> f64 {
    let z = PRUEFBLATT.lines().find(|z| z.split(';').next() == Some(kennung)).unwrap_or_else(|| panic!("{kennung} fehlt"));
    z.split(';').nth(i).unwrap().parse().unwrap()
}
fn soll(kennung: &str) -> f64 {
    spalte(kennung, 2)
}
#[track_caller]
fn pruefe(kennung: &str, ist: f64) {
    let (soll, toleranz) = (soll(kennung), spalte(kennung, 4));
    assert!((ist - soll).abs() <= toleranz + 1e-9, "{kennung}: {ist} statt {soll}");
}
#[track_caller]
fn nah(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-9, "{a} statt {b}");
}
fn ring(punkte: &[(f64, f64)]) -> Flaeche {
    aus_kontur(&punkte.iter().map(|p| Pt::new(p.0, p.1)).collect::<Vec<_>>())
}

/// Erdgeschoss mit der Belegung der Handrechnung.
fn haus() -> (Box<Plan>, [u32; 3]) {
    let mut p = wohnhaus().unwrap();
    let ids = belegen(&mut p).unwrap();
    (p, ids)
}
fn lesen(p: &Plan) -> Geschoss {
    Geschoss::lesen(&p.doc, &p.book, EG).unwrap()
}
/// Fläche aller Bauteile mit diesem Ausbautyp.
fn je_typ(p: &Plan, g: &Geschoss, art: Art, typ: &str) -> f64 {
    let passt = |id: u32| p.book.ausbau.get(id).is_some_and(|a| a.typ.id == typ);
    g.summe(art).into_iter().filter(|x| passt(x.0)).map(|x| x.1).sum()
}
fn blatt(doc: &Doc, book: &Book, art: &Blattart, objekt: &str) -> Zeichnung {
    let v = Vorlage { doc, book, objekt, massstab: art.massstaebe[0], meta: &book.meta, zahlen: 0 };
    (art.zeichnen)(&v).unwrap_or_else(|e| panic!("{} {objekt}: {e}", art.name))
}
fn texte(z: &Zeichnung) -> Vec<&str> {
    z.bild.marks.iter().filter_map(|m| if let Mark::Text(_, t, ..) = m { Some(t.as_str()) } else { None }).collect()
}
#[track_caller]
fn zeigt(z: &Zeichnung, text: &str) {
    let t = texte(z);
    assert!(t.iter().any(|t| t.contains(text)), "„{text}“ fehlt in {t:?}");
}
#[track_caller]
fn nennt(z: &Zeichnung, text: &str) {
    assert!(z.offen.iter().any(|t| t.contains(text)), "„{text}“ fehlt in {:?}", z.offen);
}
/// Zahl mit zwei Stellen wie in den Tabellen.
fn m2(kennung: &str) -> String {
    format!("{:.2}", soll(kennung)).replace('.', ",")
}

/// Abnahme: Beläge, offene Flächen und Öffnungen ergeben die Raumfläche.
#[test]
fn bodenflaechen_stimmen_mit_raumbuch_und_mengenliste() {
    let (p, _) = haus();
    let g = lesen(&p);
    assert!(g.meldungen.is_empty(), "{:?}", g.meldungen);
    pruefe("B1", je_typ(&p, &g, Art::Boden, "FB-01"));
    pruefe("B2", je_typ(&p, &g, Art::Boden, "FB-02"));
    pruefe("B3", g.raeume.iter().map(|r| r.boden.offen_m2()).sum());
    pruefe("B4", g.raeume.iter().map(|r| inhalt(&r.boden.loch)).sum());
    pruefe("B5", g.raeume.iter().map(|r| r.m2).sum());

    let raumbuch = crate::listen::zeilen(&p.doc, &p.book, crate::listen::Art::Raum);
    let eg = raumbuch.iter().filter(|z| z.geschoss == Some(EG)).map(|z| &z.mengen[&crate::listen::Spalte::Flaeche]);
    // Das Raumbuch führt den begehbaren Boden und zieht die Treppenöffnung ab.
    pruefe("B5", eg.clone().map(|m| m.brutto.or(m.wert).unwrap()).sum());
    pruefe("B16", eg.map(|m| m.wert.unwrap()).sum());
    let liste = mengenzeilen(&p.doc, &p.book);
    for (k, belag) in [("B1", "Eichenparkett"), ("B2", "Feinsteinzeug im Dünnbett")] {
        let zeilen = liste.iter().filter(|z| z.ebene == EG && z.schicht.ends_with(belag));
        pruefe(k, zeilen.map(|z| z.menge).sum());
    }
}

/// Abnahme: Jede Stelle gehört zu genau einem Aufbau oder ist offen.
#[test]
fn jede_flaeche_traegt_einen_aufbau_oder_ist_offen() {
    let (p, _) = haus();
    let mut raeume = 0;
    for ix in 0..p.book.house.as_ref().unwrap().levels.len() {
        let bestimmt = |b: &Belegung, raum: f64, wand: f64| {
            let belegt: f64 = b.stuecke.iter().map(|s| s.m2()).sum();
            let summe = belegt + b.offen_m2() + inhalt(&b.loch) + wand;
            assert!((summe - raum).abs() < 0.005, "Geschoss {ix}: {summe} statt {raum}");
            for (i, s) in b.stuecke.iter().enumerate() {
                assert!(p.book.ausbau.get(s.ausbau).is_some());
                assert!(b.stuecke[..i].iter().all(|t| inhalt(&schneiden(&s.flaeche, &t.flaeche)) < 1e-6));
            }
        };
        for r in &Geschoss::lesen(&p.doc, &p.book, ix).unwrap().raeume {
            raeume += 1;
            bestimmt(&r.boden, r.m2, r.bekleidung);
            bestimmt(&r.decke, r.m2, r.bekleidung);
        }
    }
    assert!(raeume > 6, "{raeume}");
}

#[test]
fn belagswechsel_sockel_und_hoehen() {
    let (mut p, [_, nordost, _]) = haus();
    let g = lesen(&p);
    pruefe("B6", g.tueren.iter().filter(|t| t.wechsel(&p.book)).count() as f64);
    pruefe("B7", g.tueren.iter().filter(|t| t.einseitig()).count() as f64);
    let sockel: Vec<f64> = g.sockel(&p.book).map(|(_, l)| l.laenge).collect();
    assert_eq!(sockel.len(), 1);
    pruefe("B8", sockel[0]);
    pruefe("B9", g.fertig(nordost).unwrap());
    pruefe("B10", g.hoehen.rohdecke);

    // Zuerst liegt auf beiden Seiten der Tür Nordost derselbe Aufbau. Mit dem
    // Heizestrich entsteht ein Wechsel mit Stufe.
    let tuer = |g: &Geschoss| {
        let hier = |a: Pt, b: Pt| ((a + b) * 0.5).dist(Pt::new(8.8, 3.5)) < 0.1;
        g.tueren.iter().find(|t| hier(t.a, t.b)).cloned().expect("Tür Nordost")
    };
    assert!(!tuer(&g).wechsel(&p.book));
    Auftrag::Typ { ausbau: nordost, typ: "FB-04".into() }.ausfuehren(&mut p).unwrap();
    let t = tuer(&lesen(&p));
    assert!(t.wechsel(&p.book));
    pruefe("B15", t.stufe.unwrap().abs());
}

#[test]
fn gefaelle_zum_ablauf() {
    let (p, [_, nordost, _]) = haus();
    let g = lesen(&p);
    let s = senken(&mit_ablauf(), &g.lage(nordost).unwrap().umriss);
    let [Ok(s)] = &s[..] else { panic!("{s:?}") };
    pruefe("B11", s.weg);
    pruefe("B12", g.fertig(nordost).unwrap() - s.tiefe);
    pruefe("B13", s.steilste);
    pruefe("B14", 65. - s.tiefe * 1000.);
    assert_eq!(s.ecken.len(), 4);

    // Zwei Abläufe in 4 × 2 m teilen den Boden in zwei Quadrate mit 2 m Seite.
    let ablauf = |x: f64| Bodenablauf { punkt: Pt::new(x, 1.), name: String::new(), nennweite: None };
    let v = Verlegung { gefaelle: Some(1.), ablaeufe: vec![ablauf(1.), ablauf(3.)], ..Default::default() };
    let zwei = senken(&v, &ring(&[(0., 0.), (4., 0.), (4., 2.), (0., 2.)]));
    assert_eq!(zwei.len(), 2);
    for s in zwei {
        let s = s.unwrap();
        nah(s.weg, SQRT_2);
        nah(s.tiefe, SQRT_2 / 100.);
        nah(s.steilste, SQRT_2);
    }
    // Um eine einspringende Ecke führt kein gerades Gefälle.
    let eins = Verlegung { ablaeufe: vec![ablauf(0.5)], ..v };
    let winkel = ring(&[(0., 0.), (4., 0.), (4., 0.5), (1., 0.5), (1., 3.), (0., 3.)]);
    assert!(senken(&eins, &winkel)[0].as_ref().unwrap_err().contains("springt ein"));
}

#[test]
fn verlegung_ist_ein_ruecknahmeschritt() {
    let mut p = wohnhaus().unwrap();
    let id = anlegen(&mut p, "FB-02", NORDOST).unwrap();
    // Ältere Projekte kennen das Feld nicht. Ohne Angabe steht es nicht in der Datei.
    let json = serde_json::to_value(p.book.ausbau.get(id).unwrap()).unwrap();
    assert!(json.get("verlegung").is_none());
    assert!(serde_json::from_value::<Ausbau>(json).unwrap().verlegung.is_none());

    let vorher = p.book.ausbau.clone();
    let setzen = |p: &mut Plan, v: Verlegung| Auftrag::Verlegen { ausbau: id, verlegung: Some(v) }.ausfuehren(p);
    setzen(&mut p, mit_ablauf()).unwrap();
    let nachher = p.book.ausbau.clone();
    assert_eq!(nachher.get(id).unwrap().verlegung, Some(mit_ablauf()));
    p.history(false);
    assert_eq!(p.book.ausbau, vorher);
    p.history(true);
    assert_eq!(p.book.ausbau, nachher);
    let (_, book) = crate::detail::decode(crate::detail::encode(&p.doc, &p.book).as_bytes()).unwrap();
    assert_eq!(book.ausbau, nachher);

    // Was nicht passt, ändert nichts.
    let mut aussen = mit_ablauf();
    aussen.ablaeufe[0].punkt = Pt::new(3., 1.5);
    let steil = Verlegung { gefaelle: Some(5.), ..mit_ablauf() };
    let ohne = Verlegung { ablaeufe: vec![], ..mit_ablauf() };
    for (v, text) in [(aussen, "liegt nicht im Fußboden"), (steil, "nur 65 mm dick"), (ohne, "braucht einen Ablauf")] {
        let e = setzen(&mut p, v).unwrap_err();
        assert!(e.contains(text) && e.contains("Keine Änderung"), "{e}");
        assert_eq!(p.book.ausbau, nachher);
    }
    // Ein anderer Belag verliert Verband und Format. Ablauf und Richtung bleiben.
    Auftrag::Typ { ausbau: id, typ: "FB-01".into() }.ausfuehren(&mut p).unwrap();
    let v = p.book.ausbau.get(id).unwrap().verlegung.clone().unwrap();
    assert_eq!((v.muster, v.format, v.richtung, v.ablaeufe.len()), (None, None, Some(0.), 1));
}

#[test]
fn verlegung_des_agenten_und_spiegelung() {
    let text = r#"{"auftrag":"verlegen","ausbau":3,"verlegung":{"richtung":30,"muster":"halbverband",
        "fugen":[{"von":{"x":1,"y":0},"bis":{"x":1,"y":2},"art":"bewegung"}],"ablaeufe":[{"punkt":{"x":2,"y":1}}]}}"#;
    let Auftrag::Verlegen { ausbau: 3, verlegung: Some(v) } = Auftrag::aus_json(text).unwrap() else { panic!("Falscher Auftrag") };
    v.pruefe().unwrap();
    // Spiegelung an der y-Achse: x wechselt das Vorzeichen, 30° werden 150°.
    let spiegeln = |v: &Verlegung| v.bewegt(|p| Pt::new(-p.x, p.y), |w| 180. - w);
    let s = spiegeln(&v);
    assert_eq!(s.fugen, [Fuge { von: Pt::new(-1., 0.), bis: Pt::new(-1., 2.), art: Fugenart::Bewegung }]);
    assert_eq!(s.ablaeufe[0].punkt, Pt::new(-2., 1.));
    nah(s.richtung.unwrap(), 150.);
    assert!(!s.gleich(&v) && spiegeln(&s).gleich(&v));
    // Eine Richtung hat kein Vorzeichen.
    assert!(v.gleich(&v.bewegt(|p| p, |w| w + 180.)));
}

#[test]
fn deckenflaechen_hoehen_und_raster() {
    let (p, _) = haus();
    let g = lesen(&p);
    for (k, typ) in [("D1", "DB-04"), ("D2", "DB-02"), ("D3", "DB-01")] {
        pruefe(k, je_typ(&p, &g, Art::Decke, typ));
    }
    pruefe("D4", g.raeume.iter().map(|r| r.decke.offen_m2()).sum());
    let nummer = |typ: &str| p.book.ausbau.liste.values().find(|a| a.typ.id == typ).unwrap().id;
    let raster = nummer("DB-04");
    pruefe("D5", g.fertig(raster).unwrap());
    pruefe("D6", g.fertig(nummer("DB-02")).unwrap());
    let f = g.lage(raster).unwrap().felder.as_ref().unwrap();
    pruefe("D7", f.ganz as f64);
    pruefe("D8", f.rand as f64);
    // Kleinster Wert der Fugen quer zur Messrichtung, ab der Innenkante bei 0,18 m.
    let erste = |mass: fn(Pt) -> f64| {
        let quer = f.fugen.iter().filter(|(a, b)| (mass(*a) - mass(*b)).abs() < 1e-6);
        quer.map(|(a, _)| mass(*a)).fold(f64::INFINITY, f64::min) - 0.18
    };
    pruefe("D9", erste(|p| p.x));
    pruefe("D10", erste(|p| p.y));
}

/// Satteldach und Pultdach des Referenzwohnhauses.
#[test]
fn geneigte_daecher() {
    let p = wohnhaus().unwrap();
    let (felder, offen) = dachaufsicht::felder(&p.book);
    assert!(offen.is_empty(), "{offen:?}");
    let feld = |n: usize| felder.iter().find(|f| f.flaechen.len() == n).unwrap();
    let hoehen = |f: &dachaufsicht::Feld| {
        let z = f.flaechen.iter().flat_map(|x| x.ring.iter().map(|q| x.ebene.at(*q) + f.null));
        z.fold((f64::INFINITY, f64::NEG_INFINITY), |s, z| (s.0.min(z), s.1.max(z)))
    };
    let (sattel, pult) = (feld(2), feld(1));
    let (tief, hoch) = hoehen(sattel);
    pruefe("G1", hoch);
    pruefe("G2", tief);
    for x in &sattel.flaechen {
        pruefe("G3", x.grundflaeche());
        pruefe("G4", x.dachflaeche());
        pruefe("G5", x.dachflaeche() / 11.36);
    }
    let v = Verzeichnis::lesen(&p.doc, &p.book);
    pruefe("G6", v.zu(&Bauteil::Dach(sattel.dach.unwrap().id.clone())).unwrap().dicke());
    let (tief, hoch) = hoehen(pult);
    pruefe("G7", hoch);
    pruefe("G8", tief);
    assert!(dachaufsicht::ohne_dach(&p.book) < 0.05);

    let z = blatt(&p.doc, &p.book, &dachaufsicht::BLATTART, "");
    for k in ["G1", "G2", "G7", "G8"] {
        zeigt(&z, &kote(soll(k), 0));
    }
    zeigt(&z, &m2("G4"));
    for t in ["First", "Traufe", "Ortgang", "35°", "10°"] {
        zeigt(&z, t);
    }
}

/// 10 × 6 m innerhalb der Attika, Ablauf in der Mitte, Notüberlauf im Westen.
fn flachdach() -> Book {
    let ring = [(-0.25, -0.25), (10.25, -0.25), (10.25, 6.25), (-0.25, 6.25)].map(|p| Pt::new(p.0, p.1)).to_vec();
    let mut book = Book::default();
    let d = Dach {
        id: "dach-f".into(),
        name: "Dach 1".into(),
        level: book.identity.part("storey", 0),
        traufe: 3.,
        ueberstand: 0.,
        typ: "flach-beton-warm".into(),
        form: Form::Flach,
        umriss: ring.clone(),
        teile: vec![Teil { ring, kanten: vec![Kante::Traufe, Kante::Giebel, Kante::Giebel, Kante::Giebel], neigung: FLACH, profil: None }],
        gauben: Vec::new(),
        ablaeufe: vec![Ablauf { id: "ablauf-1".into(), name: "Ablauf 1".into(), ort: Pt::new(5., 3.), durchmesser: None }],
        flaechen: Vec::new(),
        waende: false,
        attika: Some(Attika { hoehe: 0.25, breite: 0.25, abdeckung: None }),
        traufholz: Default::default(),
    };
    let west = Notweg {
        id: "west".into(),
        name: "Notüberlauf West".into(),
        art: Wegart::Ueberlauf,
        ort: Pt::new(0., 3.),
        breite: 400.,
        hoehe: 100.,
        ueber: 30.,
        angaben: Default::default(),
    };
    book.volumes.fit.get_or_insert_with(Default::default).daecher.push(d);
    book.flachdach.daecher.push(Flachdach { notwege: vec![west], ..Flachdach::neu("dach-f", 2., 120.) });
    book
}

#[test]
fn flaches_dach_mit_gefaelledaemmung() {
    // Richtet die Schrift für die Zeichnung ein.
    let _p = Box::new(Plan::new(&Context::default()));
    let b = flachdach();
    let (felder, offen) = dachaufsicht::felder(&b);
    assert!(offen.is_empty(), "{offen:?}");
    let e = felder[0].keil.as_ref().unwrap();
    let k = &e.stand.keil;
    pruefe("F1", k.grund);
    pruefe("F2", k.kleinste * 1000.);
    pruefe("F3", k.groesste * 1000.);
    pruefe("F4", k.dicke(Pt::new(5., 0.)).unwrap() * 1000.);
    pruefe("F5", k.volumen);
    pruefe("F6", k.abdichtung(k.kleinste));
    pruefe("F7", k.abdichtung(k.groesste));
    pruefe("F8", felder[0].dach.unwrap().attika_oben().unwrap());
    pruefe("F9", e.ueber_abdichtung.unwrap());
    let kehlen: Vec<_> = k.linien.iter().filter(|l| l.art == Linienart::Kehle).collect();
    pruefe("F10", kehlen.len() as f64);
    for l in kehlen {
        pruefe("F11", (l.za - l.zb).abs() / l.a.dist(l.b) * 100.);
    }
    let weg = &e.stand.stau.wege[0];
    assert_eq!(weg.fehler, None);
    pruefe("F12", k.abdichtung(weg.spiegel));

    let z = blatt(&Doc::default(), &b, &dachaufsicht::BLATTART, "");
    for k in ["F6", "F7", "F8", "F12"] {
        zeigt(&z, &kote(soll(k), 0));
    }
    for t in ["WD 120 mm", "WD 180 mm", "WD 220 mm", "Kehle 1,4 %", "Notüberlauf West", "400 × 100 mm", "2,0 %"] {
        zeigt(&z, t);
    }
    // Außenmaß 10,50 × 6,50 m, der Ablauf liegt 5,00 und 3,00 m vor der Attika.
    let masse = |name: &str| -> Vec<f64> {
        let ketten = z.angaben.ketten.iter().filter(|k| k.name == name);
        ketten.flat_map(|k| k.masse.iter().map(|m| m.as_ref().unwrap().wert)).collect()
    };
    assert_eq!((masse("Dach unten"), masse("Dach links")), (vec![10.5], vec![6.5]));
    assert_eq!(masse("Ablauf 1, Abstand"), [5., 3.]);
    // Fehlende Angaben stehen als offen da.
    for t in ["Ablauf 1: Der Durchmesser fehlt.", "Abdeckung der Attika ist offen", "Fallrohre fehlen", "Absturzsicherung ist nicht geplant"] {
        nennt(&z, t);
    }
}

/// Die Werte des Prüfblatts stehen auch auf dem Blatt.
#[test]
fn bodenplan_und_deckenplan_zeigen_die_werte() {
    let (mut p, [nordwest, ..]) = haus();
    auslaesse(&mut p).unwrap();
    let eg = p.book.identity.part("storey", EG);
    let z = blatt(&p.doc, &p.book, &bodenplan::BLATTART, &eg);
    for k in ["B1", "B2", "B3", "B4", "B5"] {
        zeigt(&z, &m2(k));
    }
    zeigt(&z, &format!("OK Rost {}", kote(soll("B12"), 0)));
    zeigt(&z, &Verzeichnis::lesen(&p.doc, &p.book).ausbau(nordwest).unwrap().kuerzel);
    for t in ["DN 70", "Estrich am Ablauf 28 mm", "2,3 %", "BWF", "1800 × 180 mm", "600 × 600 mm", "Profil offen"] {
        zeigt(&z, t);
    }
    // Zwei Räume und die Zeile der Tabelle.
    assert_eq!(texte(&z).iter().filter(|t| **t == "Belag und Verlegung offen").count(), 3);
    nennt(&z, "Belag und Verlegung offen");
    nennt(&z, "Übergangsprofil");

    let z = blatt(&p.doc, &p.book, &deckenplan::BLATTART, &eg);
    for k in ["D1", "D2", "D3", "D4", "B5"] {
        zeigt(&z, &m2(k));
    }
    for t in ["lichte Höhe 2,515 m", "abgehängt 21,5 cm", "Raster 625 × 625 mm", "Leuchten und Luftöffnungen"] {
        zeigt(&z, t);
    }
    nennt(&z, "Deckenbekleidung offen");
    assert!(!z.offen.iter().any(|t| t.contains("in keinem Raum")), "{:?}", z.offen);
}

/// Legende, Aufbauten und Maßketten gehen an den Blattaufbau aus PLN-18.
#[test]
fn angaben_fuer_legende_und_pruefung() {
    let (mut p, [nordwest, nordost, _]) = haus();
    auslaesse(&mut p).unwrap();
    let eg = p.book.identity.part("storey", EG);
    let v = Verzeichnis::lesen(&p.doc, &p.book);
    for (art, objekt) in [(&bodenplan::BLATTART, eg.as_str()), (&deckenplan::BLATTART, eg.as_str()), (&dachaufsicht::BLATTART, ""), (&aufbauten::BLATTART, "")] {
        assert!(art.ausfuehrung, "{}", art.name);
        let z = blatt(&p.doc, &p.book, art, objekt);
        let a = &z.angaben;
        let schluessel: BTreeSet<&str> = a.legende.iter().map(|l| l.schluessel.as_str()).collect();
        assert!(!schluessel.is_empty() && schluessel.len() == a.legende.len(), "{}: {schluessel:?}", art.name);
        // Keine zweite Legende, kein zweiter Nordpfeil in der Zeichnung.
        assert!(!texte(&z).iter().any(|t| ["Legende", "N"].contains(t)), "{}", art.name);
        assert_eq!(a.grundriss.is_some(), art.name != "aufbauten");

        // Jede Kette ist beschriftet und geht auf 1 mm auf.
        assert!(!a.ketten.is_empty(), "{}", art.name);
        for k in &a.ketten {
            assert_eq!(k.masse.len() + 1, k.stationen.len(), "{}", k.name);
            for (m, s) in k.masse.iter().zip(k.stationen.windows(2)) {
                let ist = m.as_ref().unwrap_or_else(|| panic!("{}: Zahl fehlt", k.name)).wert;
                assert!((ist - (s[1].bei - s[0].bei)).abs() < 0.00101, "{}: {ist}", k.name);
            }
            if let Some(g) = &k.gesamt {
                let summe: f64 = k.masse.iter().flatten().map(|m| m.wert).sum();
                assert!((summe - g.wert).abs() < 1e-6, "{}: {summe} statt {}", k.name, g.wert);
            }
        }
        // Was ein Maß braucht, steht an seiner Stelle in einer Kette.
        for m in &a.zu_messen {
            let steht = a.ketten.iter().any(|k| {
                let cos = k.richtung.x * m.richtung.x + k.richtung.y * m.richtung.y;
                (cos.abs() - 1.).abs() < 1e-6
                    && k.stationen.iter().any(|s| s.teile.contains(&m.teil) && (s.bei * cos.signum() - m.bei).abs() < 0.001)
            });
            assert!(steht, "{}: {}", art.name, m.was);
        }
        for x in &a.aufbauten {
            let soll = v.finden(&x.kuerzel).unwrap();
            nah(x.schichten.iter().map(|s| s.dicke.unwrap()).sum::<f64>() * 1000., soll.dicke());
        }
        let genannt: BTreeSet<&str> = a.aufbauten.iter().map(|x| x.kuerzel.as_str()).collect();
        match art.name {
            "bodenplan" => {
                for id in [nordwest, nordost] {
                    assert!(genannt.contains(v.ausbau(id).unwrap().kuerzel.as_str()), "{genannt:?}");
                }
                assert!(schluessel.contains("bodenablauf") && a.zu_messen.iter().any(|m| m.was.starts_with("Ablauf")));
            }
            // Fünf Auslässe, jeder in zwei Richtungen. Der Befund führt zum Bauteil.
            "deckenplan" => assert_eq!(a.zu_messen.iter().filter(|m| m.ziel.is_some()).count(), 10),
            "dachaufsicht" => assert!(!genannt.is_empty()),
            // Das Blatt zeigt die Schichten selbst.
            _ => assert!(genannt.is_empty()),
        }
    }
}

/// Jedes Kürzel des Projekts steht genau einmal auf den Aufbautenblättern.
#[test]
fn aufbautenblatt_ist_vollstaendig() {
    let (p, _) = haus();
    let v = Verzeichnis::lesen(&p.doc, &p.book);
    let teile = aufbauten::teile(&v);
    let folge: Vec<&str> = teile.iter().flatten().flatten().map(|a| a.kuerzel.as_str()).collect();
    let alle: BTreeSet<&str> = v.aufbauten.iter().map(|a| a.kuerzel.as_str()).collect();
    assert_eq!((folge.len(), folge.into_iter().collect::<BTreeSet<_>>()), (alle.len(), alle));
    let angebot = (aufbauten::BLATTART.angebot)(&p.doc, &p.book);
    let blaetter: Vec<Zeichnung> = angebot.iter().map(|a| blatt(&p.doc, &p.book, &aufbauten::BLATTART, &a.objekt)).collect();
    assert_eq!(blaetter.len(), teile.len());
    let zahl = |text: &str| blaetter.iter().flat_map(|z| texte(z)).filter(|t| *t == text).count();
    for a in &v.aufbauten {
        let kopf = format!("{}  {}", a.kuerzel, a.titel);
        assert_eq!(zahl(&kopf), 1, "{kopf}");
    }
    // Ziegel auf Sparren aus dem Prüfblatt, Parkett 35 + 60 + 15 mm.
    for t in [format!("{:.0} mm", soll("G6")), "110 mm".to_owned()] {
        assert!(zahl(&t) > 0, "{t}");
    }
}

/// Jedes angebotene Blatt lässt sich in jedem Maßstab zeichnen und passt im
/// üblichen Maßstab auf A1 neben die rechte Spalte.
#[test]
fn alle_blaetter_lassen_sich_zeichnen() {
    let (p, _) = haus();
    let vorlage = |objekt: &'_ str, massstab: u32, art: &Blattart| {
        (art.zeichnen)(&Vorlage { doc: &p.doc, book: &p.book, objekt, massstab, meta: &p.book.meta, zahlen: 0 })
    };
    for art in [&bodenplan::BLATTART, &deckenplan::BLATTART, &dachaufsicht::BLATTART, &aufbauten::BLATTART] {
        let angebot = (art.angebot)(&p.doc, &p.book);
        assert!(!angebot.is_empty(), "{}", art.name);
        for a in angebot {
            assert!(a.im_satz && !(art.titel)(&p.book.meta, &p.book, &a.objekt).is_empty());
            for &massstab in art.massstaebe {
                let z = vorlage(&a.objekt, massstab, art).unwrap_or_else(|e| panic!("{} 1:{massstab}: {e}", art.name));
                let r = z.bild.bounds();
                assert!(r.is_finite() && r.is_positive(), "{} 1:{massstab}: {r:?}", art.name);
                // Zeichenfläche auf A1 neben der rechten Spalte: 621 × 564 mm.
                if massstab == a.massstab {
                    assert!(r.width() < 600. && r.height() < 520., "{} 1:{massstab}: {:?}", art.name, r.size());
                }
                let einmal: BTreeSet<&String> = z.offen.iter().collect();
                assert_eq!(einmal.len(), z.offen.len(), "{}: {:?}", art.name, z.offen);
            }
        }
    }
    assert!(vorlage("gibt-es-nicht", 50, &bodenplan::BLATTART).is_err());
}

#[test]
fn punkt_im_loch_liegt_ausserhalb() {
    let f = abziehen(&ring(&[(0., 0.), (4., 0.), (4., 4.), (0., 4.)]), &ring(&[(1., 1.), (3., 1.), (3., 3.), (1., 3.)]));
    let drin = |x: f64| enthaelt(&f, Pt::new(x, 2.));
    assert!(drin(0.5) && !drin(2.) && drin(3.5) && !drin(5.));
}

/// Bei 1 mm Breite steht jedes Wort allein. Zahl und Einheit bleiben zusammen.
#[test]
fn einheit_bleibt_beim_umbruch_bei_ihrer_zahl() {
    let z = |t: &str| super::geruest::umbrechen(t, 2.5, false, 1.);
    assert_eq!(z("Rohbau licht 2,73 m"), ["Rohbau", "licht", "2,73 m"]);
    assert_eq!(z("Raum m 1,92 m²"), ["Raum", "m", "1,92 m²"]);
}
