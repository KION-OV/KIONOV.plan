//! PLN-19 · Abnahme am Beispielnetz. Alle Sollwerte sind von Hand gerechnet,
//! siehe `Test/PLN-19/Handrechnung.md`.
use super::blatt::{self, Blattbild};
use super::daten::Gewerk::{self, *};
use super::einmessung::Messkette;
use super::*;
use crate::app::Plan;
use crate::ausfuehrung::mass::{abschnitte, lesen, mm};
use crate::netze::installation::{netzbild, Medium, Rolle};
use crate::planblatt::{lage, Mark};
use crate::referenzgebaeude::{ausfuehren, leer};
use crate::referenzwohnhaus::{GEBAEUDE, NAME};

const EG: usize = 1;
const ALLE: [Gewerk; 4] = [Elektro, Sanitaer, Heizung, Lueftung];

fn haus() -> Box<Plan> {
    let mut p = leer(NAME);
    ausfuehren(&mut p, GEBAEUDE.neubau).unwrap();
    p.book = beispiel::angaben(&p.doc, &p.book).unwrap();
    p
}
fn vorlage<'a>(p: &'a Plan, objekt: &'a str) -> Vorlage<'a> {
    Vorlage { doc: &p.doc, book: &p.book, objekt, massstab: 50, meta: &p.book.meta, zahlen: 0 }
}
fn bild(p: &Plan, g: Gewerk) -> Blattbild {
    blatt::zeichnen(&vorlage(p, ""), EG, g).unwrap()
}
fn texte(b: &Blattbild) -> Vec<&str> {
    b.bild.marks.iter().filter_map(|m| if let Mark::Text(_, t, ..) = m { Some(t.as_str()) } else { None }).collect()
}
fn element<'a>(b: &'a Blattbild, netz: u32) -> (usize, &'a daten::Element) {
    b.daten.elemente.iter().enumerate().find(|(_, e)| e.netz == Some(netz)).unwrap()
}
/// Kette, die genau diese Netzpunkte nennt, je Station in beliebiger Richtung.
fn kette<'a>(b: &'a Blattbild, punkte: &[u32], stationen: usize) -> &'a Messkette {
    let mut soll: Vec<u32> = punkte.iter().map(|&n| element(b, n).0 as u32).collect();
    soll.sort_unstable();
    let passt = |k: &&Messkette| {
        let mut ist: Vec<u32> = k.punkte.iter().flatten().copied().collect();
        ist.sort_unstable();
        ist == soll && k.stationen.len() == stationen
    };
    b.einmessung.ketten.iter().find(passt).unwrap_or_else(|| panic!("keine Kette für {punkte:?}: {:#?}", b.einmessung.ketten))
}
fn pruefe_kette(b: &Blattbild, punkte: &[u32], soll: &[i64]) {
    let mut ist = abschnitte(&kette(b, punkte, soll.len() + 1).stationen);
    if ist != soll {
        ist.reverse();
    }
    assert_eq!(ist, soll, "{punkte:?}");
}

#[test]
fn raum_mit_elektro() {
    let p = haus();
    let b = bild(&p, Elektro);
    // Schalter 3 und Steckdose 5 übereinander, Abzweigdose 2 daneben.
    pruefe_kette(&b, &[2, 3, 5], &[2535, 100, 1150]);
    pruefe_kette(&b, &[6], &[1050, 1835]);
    pruefe_kette(&b, &[7, 8], &[535, 2600, 650]);
    pruefe_kette(&b, &[1], &[3035, 6635]);
    // Die Leuchte steht frei und braucht zwei Maße.
    let id = element(&b, 4).0 as u32;
    let mut frei: Vec<Vec<i64>> =
        b.einmessung.ketten.iter().filter(|k| k.punkte.iter().any(|p| p.contains(&id))).map(|k| abschnitte(&k.stationen)).collect();
    frei.sort();
    assert_eq!(frei, [[1450, 1435], [1835, 1950]]);

    let zeilen = |n: u32| element(&b, n).1.zeilen.join(" | ");
    assert_eq!(zeilen(3), "E-01 | h 1,05 m");
    assert_eq!(zeilen(4), "E-01 | h 2,73 m");
    assert_eq!(zeilen(5), "E-02 | h 30 cm");
    assert_eq!(zeilen(6), "E-02 | h 30 cm");
    assert_eq!(zeilen(8), "E-? | h 30 cm");
    assert_eq!(b.daten.schaltungen, [(element(&b, 3).0, element(&b, 4).0)]);

    let stueck = |name: &str| b.daten.posten.iter().find(|p| p.name == name).map(|p| p.stueck);
    for (name, n) in [("Verteiler", 1), ("Leuchte", 1), ("Schalter", 1), ("Steckdose", 4), ("Abzweigdose", 1)] {
        assert_eq!(stueck(name), Some(n), "{name}");
    }
    let kreise: Vec<(&str, &str, usize)> = b.daten.kreise.iter().map(|k| (k.kreis.as_str(), k.leitung.as_str(), k.stueck)).collect();
    assert_eq!(kreise, [("E-01", "Mantelleitung · 1,5 mm²", 1), ("E-02", "Mantelleitung · 2,5 mm²", 3)]);
    assert_eq!(b.offen.iter().filter(|o| o.starts_with("Stromkreis fehlt")).collect::<Vec<_>>(), ["Stromkreis fehlt: Steckdose Süd 2."]);
}

#[test]
fn bad_mit_gefaelleleitung() {
    let p = haus();
    let b = bild(&p, Sanitaer);
    let zeile = |id: u32| b.daten.leitungen.iter().find(|l| l.id == id).unwrap();
    for (id, text) in [(56, "DN 100 · 2,0 %"), (57, "DN 50 · 2,0 %"), (58, "DN 50 · 2,0 %"), (59, "DN 50 · 2,0 %")] {
        assert_eq!(zeile(id).zeilen, [text], "{id}");
        assert!((zeile(id).gefaelle.unwrap() - 2.).abs() < 1e-6, "{id}");
    }
    // Steiler als 1:1 steht keine Prozentzahl.
    for id in [60, 61] {
        assert_eq!(zeile(id).gefaelle, None, "{id}");
    }
    let sohlen = |n: u32| {
        element(&b, n).1.zeilen.iter().filter(|z| z.starts_with("S ")).cloned().collect::<Vec<_>>()
    };
    assert_eq!(sohlen(11), ["S -0,190"]);
    assert_eq!(sohlen(12), ["S -0,170 (DN 100)", "S -0,145 (DN 50)"]);
    assert_eq!(sohlen(13), ["S -0,105"]);
    assert_eq!(sohlen(14), ["S -0,065"]);
    assert!(sohlen(15).is_empty(), "Innendurchmesser fehlt");
    assert!(b.offen.contains(&"Sohlhöhe fehlt ohne belegten Innendurchmesser an 1 Leitung.".to_string()), "{:?}", b.offen);
    // Der Pfeil folgt dem Abwasser zum Fallstrang.
    assert!((zeile(56).von.x - 7.25).abs() < 1e-9 && (zeile(56).nach.x - 6.25).abs() < 1e-9);

    pruefe_kette(&b, &[16, 22], &[1135, 100, 1995]);
    pruefe_kette(&b, &[17, 24], &[1000, 200, 2585]);
    pruefe_kette(&b, &[27], &[635, 2595]);
    let frei = [11, 12, 13, 14, 15, 20, 21, 23, 25, 26];
    pruefe_kette(&b, &frei, &[200, 200, 600, 200, 2000, 400, 185]);
    pruefe_kette(&b, &frei, &[635, 450, 50, 100, 1850, 145]);

    let posten = |teil: &str| b.daten.posten.iter().find(|p| p.name.contains(teil) && !p.name.contains("darunter")).unwrap();
    let dn100 = posten("Schmutzwasser, DN 100");
    assert_eq!(dn100.stueck, 2);
    // √(1,00² + 0,020²) + √(0,13² + 0,30²)
    assert!((dn100.laenge.unwrap() - 1.327).abs() < 0.001, "{dn100:?}");
    assert_eq!(posten("Entwässerungsgegenstand").stueck, 3);
    assert_eq!(posten("Entnahmestelle").stueck, 3);
    assert_eq!(zeile(65).zeilen[0], "DN 15 · Dämmung 9");
    assert_eq!(zeile(67).zeilen[0], "DN 15");
    assert!(b.offen.contains(&"Dämmdicke fehlt an 1 Leitung.".to_string()), "{:?}", b.offen);
}

#[test]
fn kanalzug() {
    let p = haus();
    let b = bild(&p, Lueftung);
    for (id, soll) in [
        (71, ["250 × 150 · 105 m³/h", "UK 2,375 m"]),
        (72, ["160 × 100 · 45 m³/h", "UK 2,40 m"]),
        (73, ["160 × 100 · 60 m³/h", "UK 2,40 m"]),
        (74, ["160 × 100 · 45 m³/h", "UK 2,40 m"]),
    ] {
        let l = b.daten.leitungen.iter().find(|l| l.id == id).unwrap();
        assert_eq!(l.zeilen, soll, "{id}");
    }
    let punkte = [28, 29, 30, 31, 32];
    pruefe_kette(&b, &punkte, &[635, 2200, 2200, 750]);
    pruefe_kette(&b, &punkte, &[835, 1600, 795]);
    let laenge = |name: &str| b.daten.posten.iter().find(|p| p.name == name).unwrap().laenge.unwrap();
    assert!((laenge("Zuluft, 250 × 150") - 2.2).abs() < 1e-6);
    assert!((laenge("Zuluft, 160 × 100") - 5.4).abs() < 1e-6);
    assert_eq!(b.daten.posten.iter().find(|p| p.name == "Auslass Zuluft").unwrap().stueck, 2);
    // Die Überströmung hat keine Luftmenge. Sie wird nicht als null geschrieben.
    assert_eq!(element(&b, 46).1.zeilen[1], "Luftmenge offen · h 5 cm");
    assert!(b.offen.iter().any(|o| o == "Luftmenge fehlt für: Überströmung Bad."), "{:?}", b.offen);
}

/// Abnahme: Jeder Punkt des Modells steht auf genau einem Blatt und ist
/// eingemessen. Jede Kette ergibt die Strecke zwischen ihren Rohkanten.
#[test]
fn jeder_punkt_ist_eingemessen() {
    let p = haus();
    let netz = netzbild(&p.doc, &p.book);
    let stil = crate::ausfuehrung::Stil::neu(&p.book, 50, 0);
    let mut gesehen = 0;
    for g in ALLE {
        let b = bild(&p, g);
        let mut ist: Vec<u32> = b.daten.elemente.iter().filter_map(|e| e.netz).collect();
        ist.sort_unstable();
        let soll: Vec<u32> = netz.punkte.values().filter(|n| n.ix == EG && g.fuehrt(n.medium)).map(|n| n.id).collect();
        assert_eq!(ist, soll, "{g:?}");
        gesehen += ist.len();
        assert!(b.einmessung.offen.is_empty(), "{g:?}: {:?}", b.einmessung.offen);
        for (i, e) in b.daten.elemente.iter().enumerate() {
            let id = i as u32;
            let soll = match (e.medium, e.rolle) {
                (Medium::Strom, Rolle::Bogen) => 0,
                _ if b.einmessung.normalen.contains_key(&id) => 1,
                _ => 2,
            };
            assert_eq!(b.einmessung.nennungen(id), soll, "{g:?} · {}", e.name);
        }
        assert_eq!(b.ketten.len(), b.einmessung.ketten.len());
        for (k, t) in b.einmessung.ketten.iter().zip(&b.ketten) {
            let summe: i64 = t.zahlen.iter().map(|z| lesen(z, stil.schreibweise).unwrap()).sum();
            assert_eq!(summe, mm(k.stationen[k.stationen.len() - 1]), "{}", t.schluessel);
        }
        // Nordpfeil und Übersicht brauchen den Bezug zum Geschoss.
        let grundriss = b.angaben.grundriss.unwrap();
        assert!(grundriss.ebene == EG && !grundriss.raeume && b.angaben.oeffnungen.is_empty());
        let am = lage(p.book.house.as_ref().unwrap().doc(&p.doc, EG), 50);
        for e in &b.daten.elemente {
            assert!(grundriss.abbildung.bild(e.ort).distance(am(e.ort)) < 0.01, "{}", e.name);
        }
        // Dieselben Maße gehen an die Prüfung vor der Ausgabe.
        assert_eq!(b.angaben.ketten.len(), b.ketten.len());
        for k in &b.angaben.ketten {
            assert_eq!(k.masse.len() + 1, k.stationen.len(), "{}", k.name);
            for (m, w) in k.masse.iter().zip(k.stationen.windows(2)) {
                let soll = (w[1].bei - w[0].bei).abs();
                assert!((m.as_ref().unwrap().wert - soll).abs() <= 0.001 + 1e-6, "{}", k.name);
            }
        }
        for m in &b.angaben.zu_messen {
            let da = b.angaben.ketten.iter().any(|k| {
                let c = k.richtung.x * m.richtung.x + k.richtung.y * m.richtung.y;
                (c.abs() - 1.).abs() < 1e-6
                    && k.stationen.iter().any(|s| s.teile.contains(&m.teil) && (s.bei * c.signum() - m.bei).abs() < 1e-3)
            });
            assert!(da, "{g:?}: {}", m.was);
        }
    }
    assert_eq!(gesehen, netz.punkte.values().filter(|n| n.ix == EG).count());
}

#[test]
fn angaben_folgen_dem_modell() {
    let mut p = haus();
    p.book.network = {
        // Ohne Leitungsnetz bleibt nur, was der Grundriss zeigt.
        let mut b = p.book.clone();
        b.network = Default::default();
        let leer = daten::vorhanden(&p.doc, &b, Sanitaer);
        assert!(leer.is_empty());
        p.book.network.clone()
    };
    assert!(daten::vorhanden(&p.doc, &p.book, Elektro).contains(&EG));
    p.book.elektro.verbraucher.remove("net/6");
    let b = bild(&p, Elektro);
    assert_eq!(element(&b, 6).1.kreis, None);
    assert_eq!(b.daten.kreise[1].stueck, 2);
    assert!(b.offen.iter().any(|o| o == "Stromkreis fehlt: Steckdose Ost, Steckdose Süd 2."), "{:?}", b.offen);
    // Ohne Angaben zum Strang stehen Nennweite und Sohle als offen da.
    p.book.strangschema = Default::default();
    p.book.abwasser = Default::default();
    let b = bild(&p, Sanitaer);
    assert!(b.daten.leitungen.iter().all(|l| l.zeilen[0].starts_with("DN offen")));
    assert!(!texte(&b).iter().any(|t| t.starts_with("S -")));
}

#[test]
fn legende_nennt_nur_was_vorkommt() {
    let p = haus();
    for g in ALLE {
        let b = bild(&p, g);
        let zeilen: Vec<String> = b.angaben.legende.iter().map(|z| z.text.clone()).collect();
        // Die Legende zeichnet der Blattaufbau, auf dem Blatt steht keine zweite.
        assert!(!texte(&b).contains(&"Legende"), "{g:?}");
        assert_eq!(zeilen.iter().any(|z| z.starts_with("Schaltverbindung")), g == Elektro);
        assert_eq!(zeilen.iter().any(|z| z.contains("Schmutzwasser")), g == Sanitaer);
        for e in &b.daten.elemente {
            assert!(zeilen.contains(&daten::benennung(e)), "{g:?}: {}", e.name);
        }
    }
}

/// Keine Schrift unter 2 mm und kein heller Strich im Gewerk.
#[test]
fn blatt_bleibt_schwarzweiss_lesbar() {
    let p = haus();
    for g in ALLE {
        for m in &bild(&p, g).bild.marks {
            if let Mark::Text(_, t, groesse, farbe, ..) = m {
                assert!(*groesse >= 2., "{t}");
                assert!(*farbe <= 0x7fffff, "{t}");
            }
        }
    }
    let helligkeit = |c: u32| {
        let [_, r, g, b] = c.to_be_bytes();
        (f64::from(r) * 0.3 + f64::from(g) * 0.59 + f64::from(b) * 0.11) / 255.
    };
    for m in netzbild(&p.doc, &p.book).punkte.values().map(|n| n.medium) {
        for warm in [false, true] {
            assert!(helligkeit(symbole::farbe(m, warm)) < 0.45, "{m:?}");
        }
    }
}

/// Die Blätter stehen im Ausführungssatz und lassen sich einzeln anlegen.
#[test]
fn blattarten_im_planbuch() {
    let mut p = haus();
    let objekt = kennung(&p.book, EG);
    for art in [&ELEKTRO, &SANITAER, &HEIZUNG, &LUEFTUNG] {
        let a = (art.angebot)(&p.doc, &p.book);
        assert!(a.iter().any(|x| x.objekt == objekt && x.massstab == 50), "{}", art.name);
        assert!(a.iter().all(|x| x.im_satz), "{}", art.name);
        assert!(art.ausfuehrung, "{}", art.name);
        let z = (art.zeichnen)(&vorlage(&p, &objekt)).unwrap();
        let r = z.bild.bounds();
        assert!(r.is_finite() && r.width() > 200., "{}: {r:?}", art.name);
        let a = crate::planbuch::Auftrag::Ausfuehrungsblatt { zeichnung: art.name.into(), gegenstand: objekt.clone() };
        a.ausfuehren(&mut p).unwrap();
    }
    assert!((ELEKTRO.zeichnen)(&vorlage(&p, "fehlt")).is_err());
}

/// Der Verlegeplan nennt jeden Kreis mit denselben Längen wie die Verlegung
/// (HEI-03). Das Haus hat hier kein Leitungsnetz.
#[test]
fn fussbodenheizung_steht_als_verlegeplan() {
    use crate::fensterprobe::fussbodenbild as probe;
    let mut p = leer("HEI-03");
    probe::grundlage(&mut p, "HEI-03");
    assert!((HEIZUNG.angebot)(&p.doc, &p.book).is_empty());
    probe::alles(&mut p);
    assert_eq!((HEIZUNG.angebot)(&p.doc, &p.book).len(), 1);
    let b = blatt::zeichnen(&vorlage(&p, ""), 0, Heizung).unwrap();
    let v = crate::fussbodenheizung::verlegung(&p.doc, &p.book);
    let t = texte(&b);
    let kreise: Vec<_> = v.raeume.iter().flat_map(|r| &r.kreise).collect();
    assert!(kreise.len() > 1);
    for k in &kreise {
        let nummer = k.nummer.as_ref().unwrap_or(&k.kennung);
        assert!(t.contains(&format!("Kreis {nummer}").as_str()), "{nummer}");
        assert!(b.bild.namen.iter().any(|n| n.schluessel == format!("heizkreis:{}", k.kennung)), "{nummer}");
    }
    let rohr: f64 = b.daten.posten.iter().filter(|p| p.name.starts_with("Heizkreis")).filter_map(|p| p.laenge).sum();
    let soll: f64 = v.raeume.iter().map(|r| r.rohrlaenge().unwrap()).sum();
    assert!((rohr - soll).abs() < 1e-9, "{rohr} {soll}");
    for hv in &v.verteiler {
        assert!(t.contains(&hv.titel.as_str()), "{}", hv.titel);
    }
    assert!(t.contains(&"Heizkreise") && t.contains(&"Beheizte Böden"));
}
