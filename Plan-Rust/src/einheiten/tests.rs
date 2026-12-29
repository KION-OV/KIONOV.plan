//! BIM-34 · Abnahmefall und Regeln. Alle Sollwerte stammen aus der
//! Handrechnung in `Test/BIM-34/Pruefblatt.md` und wurden vor dem ersten
//! Vergleich festgelegt.
use super::profil::{eingebaut, Beleg, Posten, Profilart, SUEDTIROL, WOFLV};
use super::rechnung::{Ergebnis, Geschosswert};
use super::*;
use crate::agent::fachauftraege::probe::{ablauf, operation, Fall};
use crate::app::Plan;
use crate::baukoerper::plattenserie::Platte;
use crate::kern::Pt;
use crate::raumdaten::auftrag::Bezug;
use crate::referenzgebaeude::{leer, zeichnen};
use serde_json::json;
use std::sync::Arc;

fn pt(x: f64, y: f64) -> Pt {
    Pt::new(x, y)
}
fn nah(ist: f64, soll: f64, was: &str) {
    assert!((ist - soll).abs() < 2e-3, "{was}: {ist:.4} statt {soll:.4}");
}
fn stand(p: &Plan) -> Ergebnis {
    rechnen(&p.doc, &p.book)
}
fn flaeche(e: &Ergebnis, id: u32) -> f64 {
    e.einheit(id).unwrap().ergebnis.unwrap()
}
fn raum(e: &Ergebnis, name: &str) -> f64 {
    e.raeume.iter().find(|r| r.label.ends_with(name)).unwrap_or_else(|| panic!("{name}")).flaeche
}
fn nr(geschoss: usize, n: &str) -> Raumbezug {
    Raumbezug { geschoss, raum: Bezug::Nummer(n.into()) }
}
fn bei(geschoss: usize, x: f64, y: f64) -> Raumbezug {
    Raumbezug { geschoss, raum: Bezug::Punkt(pt(x, y)) }
}
fn anlegen(name: &str, raeume: Vec<Raumbezug>) -> Auftrag {
    Auftrag::Anlegen { nummer: String::new(), name: name.into(), nutzung: Nutzung::Wohnen, lage: String::new(), raeume }
}
fn geschosswert(g: &Geschosswert, soll: [f64; 8]) {
    let ist = [g.bgf.unwrap(), g.kgf().unwrap(), g.nrf, g.nuf, g.tf, g.vf, g.frei, g.bri.unwrap()];
    for (i, was) in ["BGF", "KGF", "NRF", "NUF", "TF", "VF", "Freifläche", "BRI"].iter().enumerate() {
        nah(ist[i], soll[i], &format!("{} · {was}", g.name));
    }
}

// ---- Abnahmefall ----

#[test]
fn alle_flaechen_stimmen_mit_der_handrechnung() {
    let p = pruefhaus::haus().unwrap();
    let e = stand(&p);
    assert!(e.hinweise.is_empty(), "{:?}", e.hinweise);
    for (name, soll) in [
        ("Flur", 13.175),
        ("Technik", 3.111),
        ("Wohnen West", 36.036),
        ("Wohnen Mitte", 36.652),
        ("Wohnen Ost", 44.928),
        ("Dachboden", 92.928),
        ("Galerie", 44.928),
    ] {
        nah(raum(&e, name), soll, name);
    }
    geschosswert(&e.geschosse[0], [160.16, 26.258, 133.902, 117.616, 3.111, 13.175, 0., 480.48]);
    geschosswert(&e.geschosse[1], [160.16, 22.304, 137.856, 137.856, 0., 0., 6., 643.3465]);
    geschosswert(&e.gebaeude(), [320.32, 48.562, 271.758, 255.472, 3.111, 13.175, 6., 1123.8265]);

    // Dachschräge der oberen Ebene, Treppenöffnung schon abgezogen.
    let galerie = e.raeume.iter().find(|r| r.label.ends_with("Galerie")).unwrap();
    nah(galerie.zonen.voll, 34.632 - 2.8, "ab 2 m ohne Treppenöffnung");
    nah(galerie.zonen.teil, 9.36, "1 bis 2 m");
    nah(galerie.zonen.niedrig, 0.936, "unter 1 m");

    for (id, soll) in [(1, 36.036), (2, 36.652), (3, 79.16)] {
        nah(flaeche(&e, id), soll, "Wohnfläche");
        assert_eq!(e.einheit(id).unwrap().wohn.offen, 0.);
        assert_eq!(e.einheit(id).unwrap().wohn.beleg, Some(Beleg::Amtlich));
    }
    let c = e.einheit(3).unwrap();
    assert_eq!((c.titel.as_str(), c.raeume, c.ebenen.len()), ("C · Wohnung Ost", 2, 2));
    nah(c.nrf, 89.856, "C netto");
    nah(c.frei, 6., "Balkon");
    // Gemeinschaftsflächen haben keine Wohnfläche.
    assert_eq!(e.einheit(4).unwrap().ergebnis, None);
}

#[test]
fn trennwand_versetzen_zuruecknehmen_und_erneut_oeffnen() {
    let mut p = pruefhaus::haus().unwrap();
    let vorher = p.einheiten_stand();
    let (doc, book, schritte) = (p.doc.clone(), p.book.clone(), p.back.len());

    pruefhaus::trennwand_versetzen(&mut p).unwrap();
    assert_eq!(p.back.len(), schritte + 1);
    // Ohne weiteren Aufruf gilt schon der neue Stand.
    let nachher = p.einheiten_stand();
    nah(flaeche(&nachher, 1), 39.886, "A nachher");
    nah(flaeche(&nachher, 2), 32.802, "B nachher");
    nah(flaeche(&nachher, 3), 79.16, "C nachher");
    let d = nachher.differenz(&vorher);
    assert_eq!(d.iter().map(|d| d.id).collect::<Vec<_>>(), [1, 2], "C und Gemeinschaft bleiben");
    for (d, soll) in d.iter().zip([3.85, -3.85]) {
        nah(d.nrf, soll, &d.titel);
        nah(d.ergebnis.unwrap(), soll, &d.titel);
    }
    // Den Vergleichsstand führt das Programm selbst mit.
    let (merk, von_hand) = p.einheiten_vergleich().unwrap();
    assert!(!von_hand);
    assert_eq!(nachher.differenz(&merk), d);
    nah(nachher.gebaeude().bgf.unwrap(), 320.32, "BGF bleibt");
    nah(nachher.gebaeude().nrf, 271.758, "NRF bleibt");

    // Der versetzte Stand übersteht Speichern und Öffnen.
    let (d2, b2) = crate::detail::decode(crate::detail::encode(&p.doc, &p.book).as_bytes()).unwrap();
    assert_eq!(b2.einheiten, p.book.einheiten);
    assert!(nachher.differenz(&rechnen(&d2, &b2)).is_empty());

    p.history(false);
    assert!(p.doc == doc && p.book.einheiten == book.einheiten);
    assert_eq!(*p.einheiten_stand(), *vorher);
    let (d3, b3) = crate::detail::decode(crate::detail::encode(&p.doc, &p.book).as_bytes()).unwrap();
    p.load_project(d3, b3, "Erneut geöffnet");
    let e = p.einheiten_stand();
    for (id, soll) in [(1, 36.036), (2, 36.652), (3, 79.16)] {
        nah(flaeche(&e, id), soll, "nach dem Öffnen");
    }
    assert!(e.hinweise.is_empty(), "{:?}", e.hinweise);
}

#[test]
fn ohne_aenderung_wird_nicht_neu_gerechnet() {
    let mut p = pruefhaus::haus().unwrap();
    let a = p.einheiten_stand();
    assert!(Arc::ptr_eq(&a, &p.einheiten_stand()));
    p.scale *= 2.;
    assert!(Arc::ptr_eq(&a, &p.einheiten_stand()), "Der Bildausschnitt ändert keine Fläche");
    pruefhaus::trennwand_versetzen(&mut p).unwrap();
    assert!(!Arc::ptr_eq(&a, &p.einheiten_stand()));
}

// ---- Regeln ----

#[test]
fn suedtirol_rechnet_belegtes_und_nennt_offenes() {
    let mut p = pruefhaus::haus().unwrap();
    let vorher = p.einheiten_stand();
    Auftrag::ProfilWaehlen { profil: SUEDTIROL.into() }.ausfuehren(&mut p).unwrap();
    let e = p.einheiten_stand();
    assert_eq!(e.mass, "Konventionalfläche");
    nah(flaeche(&e, 1), 45.045, "A");
    nah(flaeche(&e, 3), 86.875, "C, belegter Teil");
    let c = &e.einheit(3).unwrap().wohn;
    nah(c.offen, 14.976, "C unter der Schräge");
    assert!(c.gruende.contains("Fläche unter der Schräge"), "{:?}", c.gruende);
    assert!(c.beleg.unwrap().zu_pruefen());
    // Verschiedene Regeln sind keine Flächenänderung.
    assert!(e.differenz(&vorher).is_empty());
    // Grundflächen hängen nicht am Wohnflächenprofil.
    assert_eq!(e.geschosse, vorher.geschosse);
    // Die Vorgabe steht nicht in der Datei.
    Auftrag::ProfilWaehlen { profil: WOFLV.into() }.ausfuehren(&mut p).unwrap();
    assert!(p.book.einheiten.wohnprofil.is_empty());
}

/// Beispiel des Landes: 80 m² Wohnfläche, 20 Garage, 30 Keller, 12 Balkon.
#[test]
fn landesbeispiel_ergibt_124_quadratmeter() {
    let mut p = leer("Landesbeispiel");
    let (x, y) = (16.85, 8.2);
    let aussen = [(pt(0., 0.), pt(x, 0.)), (pt(x, 0.), pt(x, y)), (pt(x, y), pt(0., y)), (pt(0., y), pt(0., 0.))];
    // Lichte Breiten 10,00 · 2,50 · 3,75 bei 8,00 m Tiefe.
    let innen = [(pt(10.2, 0.), pt(10.2, y)), (pt(12.9, 0.), pt(12.9, y))];
    zeichnen(&mut p, 2.6, &aussen.map(|a| (a, 0.2))).unwrap();
    zeichnen(&mut p, 2.6, &innen.map(|a| (a, 0.2))).unwrap();
    p.platten_setzen(&[Platte {
        name: "Balkon".into(),
        ebene: 0,
        umriss: vec![pt(1., -1.6), pt(9., -1.6), pt(9., -0.1), pt(1., -0.1)],
        oberkante: 0.,
        dicke: 0.2,
    }])
    .unwrap();
    anlegen("Beispiel", vec![bei(0, 5., 4.), bei(0, 11.5, 4.), bei(0, 15., 4.)]).ausfuehren(&mut p).unwrap();
    for (x, art) in [(11.5, Wohnart::Garage), (15., Wohnart::Keller)] {
        Auftrag::Einstufen { raeume: vec![bei(0, x, 4.)], flaechenart: None, wohnart: Some(art) }
            .ausfuehren(&mut p)
            .unwrap();
    }
    let flaeche_key = stand(&p).freie[0].key.clone();
    Auftrag::Freiflaeche { einheit: 1, flaeche: flaeche_key, art: Freiart::Balkon, anteil: None }
        .ausfuehren(&mut p)
        .unwrap();
    Auftrag::ProfilWaehlen { profil: SUEDTIROL.into() }.ausfuehren(&mut p).unwrap();
    let e = stand(&p);
    nah(e.einheit(1).unwrap().nrf, 130., "80 + 20 + 30");
    nah(e.einheit(1).unwrap().frei, 12., "Balkon");
    nah(flaeche(&e, 1), 124., "Konventionalfläche");
    assert_eq!(e.einheit(1).unwrap().wohn.offen, 0.);
}

#[test]
fn mitgelieferte_profile_nennen_quelle_stand_und_beleg() {
    for p in eingebaut() {
        p.pruefe().unwrap();
        for x in Posten::ALLE.iter().filter(|x| x.fuer(p.art)) {
            let r = p.regeln.get(x).unwrap_or_else(|| panic!("{} · {}", p.name, x.titel()));
            assert!(!r.fundstelle.is_empty(), "{} · {}", p.name, x.titel());
            assert_eq!(r.wert.is_none(), r.beleg == Beleg::Offen);
        }
    }
    // Nur die Verordnung wurde im amtlichen Text gelesen.
    for p in eingebaut().iter().filter(|p| p.schluessel != WOFLV) {
        assert!(p.regeln.values().all(|r| r.beleg != Beleg::Amtlich), "{}", p.name);
    }
}

#[test]
fn eigenes_profil_braucht_quelle_und_fundstelle() {
    let mut p = pruefhaus::haus().unwrap();
    let anfang = p.book.einheiten.clone();
    let regel = |profil: &str, wert, fundstelle: &str| Auftrag::ProfilRegel {
        profil: profil.into(),
        posten: Posten::Balkon,
        wert,
        fundstelle: fundstelle.into(),
    };
    let e = regel(WOFLV, Some(0.5), "Vertrag").ausfuehren(&mut p).unwrap_err();
    assert!(e.contains("eigenes Profil"), "{e}");
    let neu = |quelle: &str| Auftrag::ProfilAnlegen {
        vorlage: WOFLV.into(),
        schluessel: "eigen-1".into(),
        name: "Vertrag".into(),
        quelle: quelle.into(),
        stand: "2026".into(),
    };
    assert!(neu(" ").ausfuehren(&mut p).unwrap_err().contains("Quelle"));
    neu("Erfundener Vertrag").ausfuehren(&mut p).unwrap();
    assert_eq!(p.book.einheiten.profil(Profilart::Wohnflaeche).schluessel, "eigen-1");
    assert!(regel("eigen-1", Some(0.5), "").ausfuehren(&mut p).unwrap_err().contains("Fundstelle"));
    assert!(regel("eigen-1", Some(1.5), "§ 3").ausfuehren(&mut p).is_err());
    regel("eigen-1", Some(0.5), "§ 3").ausfuehren(&mut p).unwrap();
    nah(flaeche(&stand(&p), 3), 79.16 + 1.5, "Balkon zur Hälfte");
    // Ohne Wert ist die Regel offen und der Balkon steht daneben.
    regel("eigen-1", None, "").ausfuehren(&mut p).unwrap();
    let e = stand(&p);
    nah(flaeche(&e, 3), 79.16 - 1.5, "ohne Balkon");
    nah(e.einheit(3).unwrap().wohn.offen, 6., "Balkon offen");
    let (d, b) = crate::detail::decode(crate::detail::encode(&p.doc, &p.book).as_bytes()).unwrap();
    assert_eq!(rechnen(&d, &b).einheiten, e.einheiten);
    Auftrag::ProfilEntfernen { profil: "eigen-1".into() }.ausfuehren(&mut p).unwrap();
    assert_eq!(p.book.einheiten, anfang);
}

#[test]
fn eigener_anteil_bleibt_unter_dem_hoechstwert() {
    let mut p = pruefhaus::haus().unwrap();
    let flaeche_key = stand(&p).freie[0].key.clone();
    let setzen = |anteil| Auftrag::Freiflaeche { einheit: 3, flaeche: flaeche_key.clone(), art: Freiart::Balkon, anteil };
    assert!(setzen(Some(0.6)).ausfuehren(&mut p).unwrap_err().contains("höchstens 50 %"));
    setzen(Some(0.5)).ausfuehren(&mut p).unwrap();
    nah(flaeche(&stand(&p), 3), 80.66, "Balkon mit 50 %");
}

// ---- Geometrie der übrigen Bausteine ----

#[test]
fn luftraum_und_stuetze() {
    let mut p = pruefhaus::haus().unwrap();
    let vorher = stand(&p);
    let rechteck = |x: f64, y: f64, b: f64, t: f64| vec![pt(x, y), pt(x + b, y), pt(x + b, y + t), pt(x, y + t)];
    // Luftraum 2 × 2 m im Dachboden: keine Grundfläche, gleicher Rauminhalt.
    crate::teilgeschoss::auftrag::Auftrag::Bereich {
        art: crate::teilgeschoss::Art::Luftraum,
        // Über dem Boden des Erdgeschosses, offen ist damit der im Dachgeschoss.
        ebene: 0,
        bis: None,
        kontur: rechteck(4., 4., 2., 2.),
    }
    .ausfuehren(&mut p)
    .unwrap();
    let e = stand(&p);
    nah(e.geschosse[1].nrf, 137.856 - 4., "NRF");
    nah(e.geschosse[1].bgf.unwrap(), 160.16 - 4., "BGF");
    nah(e.geschosse[1].kgf().unwrap(), 22.304, "KGF");
    nah(e.geschosse[1].bri.unwrap(), vorher.geschosse[1].bri.unwrap(), "BRI");

    // Eine Stütze steht in der Konstruktionsfläche. Bis 0,1 m² Querschnitt
    // bleibt die Wohnfläche gleich, darüber wird sie abgezogen.
    for (seite, wohnen) in [(0.3, 36.036), (0.4, 36.036 - 0.16)] {
        let mut b = p.book.clone();
        b.tragwerk.stuetzen.insert(
            1,
            crate::stuetze::Stuetze {
                id: 1,
                ebene: 0,
                fuss: pt(2.5, 6.),
                querschnitt: crate::stuetze::Querschnitt::Rechteck { breite: seite, tiefe: seite },
                drehung: 0.,
                unten: crate::stuetze::Kante::GESCHOSS,
                oben: crate::stuetze::Kante::DECKE,
                stoff: "beton".into(),
                typ: String::new(),
            },
        );
        let e = rechnen(&p.doc, &b);
        nah(raum(&e, "Wohnen West"), 36.036 - seite * seite, "Raum mit Stütze");
        nah(e.geschosse[0].kgf().unwrap(), 26.258 + seite * seite, "KGF mit Stütze");
        nah(flaeche(&e, 1), wohnen, "Wohnfläche mit Stütze");
    }
}

/// BIM-47: Ein Schornstein steht in der Konstruktionsfläche. Bis 0,1 m²
/// Querschnitt bleibt die Wohnfläche gleich, darüber wird er abgezogen.
#[test]
fn schornstein_zaehlt_wie_ein_pfeiler() {
    let p = pruefhaus::haus().unwrap();
    for (licht, aussen, wohnen) in [(0.06, 0.09, 36.036), (0.2, 0.1936, 35.8424)] {
        let mut b = p.book.clone();
        let angabe = crate::fensterprobe::schornsteinbild::zug()["angabe"].clone();
        let mut zug: crate::schornstein::Zug = serde_json::from_value(angabe).unwrap();
        (zug.breite, zug.tiefe, zug.ort) = (licht, licht, pt(2.5, 6.));
        b.schornsteine.zuege.insert(1, zug);
        let e = rechnen(&p.doc, &b);
        nah(raum(&e, "Wohnen West"), 36.036 - aussen, "Raum mit Schornstein");
        nah(e.geschosse[0].kgf().unwrap(), 26.258 + aussen, "KGF mit Schornstein");
        nah(flaeche(&e, 1), wohnen, "Wohnfläche mit Schornstein");
    }
}

/// Über dem Teilgeschoss bleiben 1,77 m. Die Fläche zählt zur Hälfte.
#[test]
fn teilgeschoss_rechnet_mit_eigener_hoehe() {
    let p = pruefhaus::haus().unwrap();
    let mut b = p.book.clone();
    b.teilebenen.teile.insert(
        1,
        crate::teilgeschoss::Teilgeschoss {
            id: 1,
            name: String::new(),
            ebene: 0,
            versatz: 0.9,
            kontur: vec![pt(1., 4.), pt(3., 4.), pt(3., 6.), pt(1., 6.)],
            decke: None,
            podest: None,
            podest_nr: 0,
        },
    );
    let e = rechnen(&p.doc, &b);
    nah(flaeche(&e, 1), 34.036, "A mit Teilgeschoss");
    nah(raum(&e, "Wohnen West"), 36.036, "Netto-Raumfläche bleibt");
}

/// Gaube über Wohnung C auf der Nordseite, Mitte bei x = 12,50.
fn mit_gaube(art: crate::baukoerper::dach::Gaubenart, [abstand, breite, hoehe, neigung]: [f64; 4]) -> Ergebnis {
    use crate::baukoerper::dach::{daecher, Aenderung, Gaube};
    let mut p = pruefhaus::haus().unwrap();
    let d = daecher(&p.book)[0].clone();
    // Traufe auf der Nordseite: Die Dachfläche steigt nach Süden.
    let (kante, a) = (0..4)
        .find_map(|k| {
            let (a, _, innen) = d.teile[0].innen_normale(k);
            (innen.y > 0.5).then_some((k, a))
        })
        .unwrap();
    let gaube = Gaube {
        id: String::new(),
        art,
        teil: 0,
        kante,
        mitte: (12.5 - a.x).abs(),
        abstand,
        breite,
        hoehe,
        neigung,
    };
    p.dach_setzen(Aenderung::Gaube { dach: d.id, gaube }).unwrap();
    stand(&p)
}

#[test]
fn gauben_bringen_hoehe_und_rauminhalt() {
    use crate::baukoerper::dach::Gaubenart;
    for (art, masse, [voll, teil, wohnen, bri]) in [
        (Gaubenart::Schlepp, [1., 2., 1.2, 15.], [32.832, 8.36, 79.66, 645.3136]),
        (Gaubenart::Sattel, [0.5, 2.4, 0.5, 45.], [33.232, 7.96, 79.86, 644.9425]),
    ] {
        let e = mit_gaube(art, masse);
        let galerie = e.raeume.iter().find(|r| r.label.ends_with("Galerie")).unwrap();
        nah(galerie.zonen.voll, voll, "ab 2 m");
        nah(galerie.zonen.teil, teil, "1 bis 2 m");
        nah(galerie.zonen.niedrig, 0.936, "unter 1 m");
        nah(flaeche(&e, 3), wohnen, "C mit Gaube");
        nah(e.geschosse[1].bri.unwrap(), bri, "BRI mit Gaube");
        nah(e.geschosse[1].nrf, 137.856, "Netto-Raumfläche bleibt");
    }
}

/// Zwei Geschosse mit flacher Dachplatte. `tiefe` ist die Achse der südlichen
/// Außenwand im Obergeschoss.
fn flaches_haus(tiefe: f64) -> Box<Plan> {
    let ring = |y: f64| {
        let e = [pt(0., 0.), pt(10., 0.), pt(10., y), pt(0., y)];
        [0, 1, 2, 3].map(|i| ((e[i], e[(i + 1) % 4]), 0.3))
    };
    let mut p = leer("Flaches Haus");
    zeichnen(&mut p, 2.67, &ring(8.)).unwrap();
    p.create_building(Some(false)).unwrap();
    let mut e = crate::ebenen::Edit::from(p.book.house.as_ref().unwrap());
    e.height = 2.5;
    e.cap = vec![pt(0., 0.), pt(10., 0.), pt(10., tiefe), pt(0., tiefe)];
    let v = crate::ebenen::revise(&p.doc, &p.book, &e).unwrap();
    p.try_commit_all(v.doc, v.book, false).unwrap();
    p.height = p.current_height();
    zeichnen(&mut p, 2.5, &ring(tiefe)).unwrap();
    p
}

#[test]
fn ruecksprung_ergibt_eine_terrasse_im_geschoss_darueber() {
    let mut p = flaches_haus(8.);
    crate::teilgeschoss::auftrag::Auftrag::Bereich {
        art: crate::teilgeschoss::Art::Ruecksprung,
        ebene: 0,
        bis: None,
        kontur: vec![pt(-1., 6.), pt(3., 6.), pt(3., 9.), pt(-1., 9.)],
    }
    .ausfuehren(&mut p)
    .unwrap();
    anlegen("Oben", vec![bei(1, 6., 3.)]).ausfuehren(&mut p).unwrap();
    let f = stand(&p).freie[0].clone();
    assert_eq!((f.ebene, f.art_oder_vorschlag()), (1, Freiart::Terrasse));
    nah(f.flaeche, 6.7725, "Terrasse");
    Auftrag::Freiflaeche { einheit: 1, flaeche: f.key, art: Freiart::Terrasse, anteil: None }.ausfuehren(&mut p).unwrap();
    let e = stand(&p);
    geschosswert(&e.geschosse[0], [85.49, 10.8, 74.69, 74.69, 0., 0., 0., 258.7049]);
    geschosswert(&e.geschosse[1], [78.7175, 9.3, 69.4175, 69.4175, 0., 0., 6.7725, 238.514]);
    nah(flaeche(&e, 1), 71.1106, "Raum und Terrasse");
}

#[test]
fn zurueckgesetztes_obergeschoss() {
    let p = flaches_haus(5.);
    let e = stand(&p);
    geschosswert(&e.geschosse[0], [85.49, 10.8, 74.69, 74.69, 0., 0., 0., 266.667]);
    geschosswert(&e.geschosse[1], [54.59, 9., 45.59, 45.59, 0., 0., 0., 165.4077]);
}

#[test]
fn klick_im_plan_trifft_raum_oder_freiflaeche() {
    use super::planwahl::treffer;
    let p = pruefhaus::haus().unwrap();
    let e = stand(&p);
    let key = |ebene, x, y| treffer(&e, ebene, pt(x, y)).map(|t| t.key().to_owned());
    let raum = |name: &str| e.raeume.iter().find(|r| r.label.ends_with(name)).map(|r| r.key.clone());
    assert_eq!(key(0, 2.5, 6.), raum("Wohnen West"));
    assert_eq!(key(1, 12.5, 5.), raum("Galerie"));
    assert_eq!(key(1, 16., 5.), Some(e.freie[0].key.clone()));
    // Der Balkon liegt nur oben. Wände und die Fläche vor dem Haus zählen nicht.
    for (ebene, x, y) in [(0, 16., 5.), (0, 5., 6.), (0, -3., 5.)] {
        assert_eq!(key(ebene, x, y), None, "{ebene} · {x} · {y}");
    }
    let auftrag = |id| treffer(&e, 0, pt(2.5, 6.)).unwrap().auftrag(id);
    assert!(matches!(auftrag(1), Auftrag::Loesen { .. }));
    assert!(matches!(auftrag(2), Auftrag::Zuordnen { einheit: 2, .. }));
}

#[test]
fn offene_aussenwand_und_verschwundener_raum_werden_genannt() {
    let mut p = leer("Zwei Räume");
    let aussen = [(pt(0., 0.), pt(10., 0.)), (pt(10., 0.), pt(10., 4.)), (pt(10., 4.), pt(0., 4.)), (pt(0., 4.), pt(0., 0.))];
    zeichnen(&mut p, 2.5, &aussen.map(|a| (a, 0.2))).unwrap();
    zeichnen(&mut p, 2.5, &[((pt(6., 0.), pt(6., 4.)), 0.2)]).unwrap();
    anlegen("Links", vec![bei(0, 2., 2.)]).ausfuehren(&mut p).unwrap();
    let e = stand(&p);
    nah(flaeche(&e, 1), 5.8 * 3.8, "links");
    nah(e.geschosse[0].bgf.unwrap(), 10.2 * 4.2, "BGF");
    assert_eq!(e.geschosse[0].bri, None);
    assert!(e.hinweise.iter().any(|h| h.contains("Rauminhalt folgt")), "{:?}", e.hinweise);

    // Ohne Trennwand gibt es den Raum nicht mehr. Die Einheit bleibt stehen.
    let id = crate::referenzgebaeude::wand(&p, (pt(6., 0.), pt(6., 4.))).unwrap();
    let d = crate::anschluss::apply(&p.doc, &[crate::kern::Op::Delete { id }], p.linked).unwrap();
    p.commit_drawing(d).unwrap();
    let e = stand(&p);
    assert_eq!(p.book.einheiten.liste[&1].raeume.len(), 1);
    assert_eq!(e.einheit(1).unwrap().raeume, 0);
    assert!(e.hinweise.iter().any(|h| h.contains("fehlt im Modell")), "{:?}", e.hinweise);
    // Der verschwundene Raum lässt sich lösen.
    let key = p.book.einheiten.liste[&1].raeume.keys().next().unwrap().clone();
    Auftrag::Loesen { raeume: vec![Raumbezug::schluessel(0, &key)] }.ausfuehren(&mut p).unwrap();
    assert!(!stand(&p).hinweise.iter().any(|h| h.contains("fehlt im Modell")));

    let id = crate::referenzgebaeude::wand(&p, aussen[0]).unwrap();
    let d = crate::anschluss::apply(&p.doc, &[crate::kern::Op::Delete { id }], p.linked).unwrap();
    p.commit_drawing(d).unwrap();
    let e = stand(&p);
    assert_eq!((e.geschosse[0].bgf, e.gebaeude().bgf), (None, None), "keine Summe aus halben Angaben");
    assert!(e.hinweise.iter().any(|h| h.contains("nicht geschlossen")), "{:?}", e.hinweise);
}

// ---- Aufträge, Verlauf und Datei ----

#[test]
fn ein_auftrag_ist_ein_schritt_und_ein_raum_gehoert_zu_einer_einheit() {
    let mut p = pruefhaus::rohbau().unwrap();
    let (leer, schritte) = (p.book.clone(), p.back.len());
    anlegen("Eins", vec![nr(0, "0.3"), nr(1, "1.2")]).ausfuehren(&mut p).unwrap();
    anlegen("Zwei", vec![nr(0, "0.3")]).ausfuehren(&mut p).unwrap();
    assert_eq!(p.back.len(), schritte + 2);
    let anzahl = |p: &Plan, id: u32| p.book.einheiten.liste[&id].raeume.len();
    assert_eq!((anzahl(&p, 1), anzahl(&p, 2)), (1, 1), "Der Raum ist gewechselt");
    // Eine gelöschte Kennung kommt nicht wieder.
    Auftrag::Entfernen { einheit: 2 }.ausfuehren(&mut p).unwrap();
    anlegen("Drei", vec![]).ausfuehren(&mut p).unwrap();
    assert_eq!(p.book.einheiten.liste.keys().copied().collect::<Vec<_>>(), [1, 3]);

    let vorher = (p.book.einheiten.clone(), p.back.len());
    let umbenennen = |id, name: String| Auftrag::Aendern {
        einheit: id,
        nummer: None,
        name: Some(name),
        nutzung: None,
        lage: None,
    };
    for (a, teil) in [
        (anlegen("X", vec![nr(0, "0.3"), nr(0, "0.3")]), "doppelt"),
        (anlegen("X", vec![nr(0, "9.9")]), "9.9"),
        (anlegen("X", vec![nr(7, "0.3")]), "Geschoss 7"),
        (anlegen("X", vec![bei(0, 50., 50.)]), "kein geschlossener Raum"),
        (umbenennen(9, "Y".into()), "NE-09"),
        (umbenennen(1, "x".repeat(41)), "höchstens 40"),
        (umbenennen(1, "Eins".into()), "ändert nichts"),
        (Auftrag::Loesen { raeume: vec![nr(0, "0.4")] }, "keiner Einheit"),
        (Auftrag::ProfilWaehlen { profil: "fehlt".into() }, "gibt es nicht"),
    ] {
        let e = a.ausfuehren(&mut p).unwrap_err();
        assert!(e.contains(teil), "{teil}: {e}");
        assert!(p.book.einheiten == vorher.0 && p.back.len() == vorher.1, "{teil}");
    }
    for _ in 0..4 {
        p.history(false);
    }
    assert!(p.book == leer);
}

/// Ein noch unbenannter Raum bekommt seinen Raumbucheintrag im selben Schritt.
#[test]
fn unbenannter_raum_behaelt_seine_einheit_beim_versetzen() {
    let mut p = leer("Unbenannt");
    let aussen = [(pt(0., 0.), pt(10., 0.)), (pt(10., 0.), pt(10., 4.)), (pt(10., 4.), pt(0., 4.)), (pt(0., 4.), pt(0., 0.))];
    zeichnen(&mut p, 2.5, &aussen.map(|a| (a, 0.2))).unwrap();
    zeichnen(&mut p, 2.5, &[((pt(6., 0.), pt(6., 4.)), 0.2)]).unwrap();
    let schritte = p.back.len();
    anlegen("Links", vec![bei(0, 2., 2.)]).ausfuehren(&mut p).unwrap();
    assert_eq!(p.back.len(), schritte + 1);
    assert!(!p.book.rooms.is_empty());
    let id = crate::referenzgebaeude::wand(&p, (pt(6., 0.), pt(6., 4.))).unwrap();
    let d = crate::anschluss::apply(&p.doc, &[crate::kern::Op::Move { id, dx: 1., dy: 0. }], p.linked).unwrap();
    p.commit_drawing(d).unwrap();
    nah(flaeche(&stand(&p), 1), 6.8 * 3.8, "nach dem Versetzen");
    p.history(false);
    p.history(false);
    assert!(p.book.rooms.is_empty() && p.book.einheiten.is_empty());
}

#[test]
fn projekte_ohne_einheiten_bleiben_unveraendert() {
    let mut p = pruefhaus::rohbau().unwrap();
    let datei = crate::detail::encode(&p.doc, &p.book);
    let wert: serde_json::Value = serde_json::from_str(&datei).unwrap();
    fn enthaelt(v: &serde_json::Value) -> bool {
        match v {
            serde_json::Value::Object(o) => o.contains_key("einheiten") || o.values().any(enthaelt),
            serde_json::Value::Array(a) => a.iter().any(enthaelt),
            _ => false,
        }
    }
    assert!(!enthaelt(&wert), "Kein neues Feld ohne Einheiten");
    let (d, b) = crate::detail::decode(datei.as_bytes()).unwrap();
    assert!(b.einheiten.is_empty());
    assert_eq!(crate::detail::encode(&d, &b), datei);
    assert!(tabellen(&p.doc, &p.book, &p.book.meta).is_empty());
    // Anlegen und zurücknehmen lässt nichts zurück.
    anlegen("Eins", vec![nr(0, "0.3")]).ausfuehren(&mut p).unwrap();
    p.history(false);
    assert_eq!(p.book.einheiten, Einheiten::default());
}

#[test]
fn beschaedigte_angaben_werden_beim_oeffnen_abgelehnt() {
    let p = pruefhaus::haus().unwrap();
    let gut = p.book.einheiten.clone();
    let fall = |f: fn(&mut Einheiten)| {
        let mut e = gut.clone();
        f(&mut e);
        e.pruefe().is_err()
    };
    assert!(fall(|e| e.vergeben = 1));
    assert!(fall(|e| e.liste.get_mut(&2).unwrap().nummer = "a".into()));
    assert!(fall(|e| e.wohnprofil = "fehlt".into()));
    assert!(fall(|e| {
        let raeume = e.liste[&1].raeume.clone();
        e.liste.get_mut(&2).unwrap().raeume = raeume;
    }));
    assert!(fall(|e| {
        for f in e.liste.get_mut(&3).unwrap().freiflaechen.values_mut() {
            f.anteil = Some(1.2);
        }
    }));
}

// ---- KI-Agent ----

#[test]
fn von_hand_und_ueber_den_ki_agenten_derselbe_stand() {
    let anfang = pruefhaus::rohbau().unwrap();
    let datei = crate::detail::encode(&anfang.doc, &anfang.book);
    let laden = || {
        let (d, b) = crate::detail::decode(datei.as_bytes()).unwrap();
        let mut p = leer("Vergleich");
        p.load_project(d, b, "Vergleich");
        p
    };
    let (mut hand, mut agent) = (laden(), laden());
    Auftrag::Anlegen {
        nummer: "C".into(),
        name: "Wohnung Ost".into(),
        nutzung: Nutzung::Wohnen,
        lage: String::new(),
        raeume: vec![nr(0, "0.5"), nr(1, "1.2")],
    }
    .ausfuehren(&mut hand)
    .unwrap();
    let text = json!({"auftrag": "anlegen", "nummer": "C", "name": " Wohnung Ost ", "nutzung": "wohnen", "raeume": [
        {"geschoss": 0, "raum": {"punkt": {"x": 12.5, "y": 5.}}}, {"geschoss": 1, "raum": {"nummer": "1.2"}}]});
    (FACHAUFTRAG.ausfuehren)(&mut agent, &text.to_string()).unwrap();
    assert_eq!(hand.book.einheiten, agent.book.einheiten);
    assert_eq!(rechnen(&hand.doc, &hand.book), rechnen(&agent.doc, &agent.book));
}

#[test]
fn ki_agent_schlaegt_vor_und_rechnet_nichts_selbst() {
    let mut p = pruefhaus::haus().unwrap();
    let einheiten = |p: &Plan| p.book.einheiten.clone();
    let gut = json!({"auftrag": "zuordnen", "einheit": 1, "raeume": [{"geschoss": 0, "raum": {"nummer": "0.4"}}]});
    let mut unbekannt = gut.clone();
    unbekannt["einheit"] = json!(77);
    let v = ablauf(&mut p, &Fall { fach: &FACHAUFTRAG, gut, unbekannt, stand: einheiten });
    // Beide betroffenen Wohnungen stehen mit neuer Fläche in der Vorschau.
    assert_eq!(v.betroffen, ["A · Wohnung West", "B · Wohnung Mitte"]);

    let frei = stand(&p).freie[0].key.clone();
    let raum = json!([{"geschoss": 0, "raum": {"nummer": "0.3"}}]);
    for (gut, luecke) in [
        (json!({"auftrag": "aendern", "einheit": 2, "lage": "EG Mitte"}), Some((json!({"auftrag": "aendern", "lage": "EG"}), "einheit"))),
        (json!({"auftrag": "anlegen", "nutzung": "gewerbe", "name": "Laden", "raeume": raum}), Some((json!({"auftrag": "anlegen", "name": "Laden"}), "nutzung"))),
        (json!({"auftrag": "loesen", "raeume": raum}), None),
        (json!({"auftrag": "einstufen", "raeume": raum, "wohnart": "keller"}), None),
        (json!({"auftrag": "freiflaeche", "einheit": 2, "flaeche": frei, "art": "terrasse"}), Some((json!({"auftrag": "freiflaeche", "einheit": 2, "flaeche": frei}), "art"))),
        (json!({"auftrag": "freiflaeche_loesen", "flaeche": frei}), None),
        (json!({"auftrag": "profil_waehlen", "profil": SUEDTIROL}), None),
        (json!({"auftrag": "anzeigen", "sichtbar": false}), None),
        (json!({"auftrag": "drucken", "sichtbar": true}), None),
        (json!({"auftrag": "entfernen", "einheit": 2}), None),
    ] {
        operation(&mut p, &FACHAUFTRAG, &gut, luecke, einheiten);
    }
    // Offene Regeln stehen als Unsicherheit in der Karte.
    let v = (FACHAUFTRAG.vorschau)(&p, &json!({"auftrag": "profil_waehlen", "profil": SUEDTIROL}).to_string()).unwrap();
    assert!(v.unsicher.iter().any(|t| t.contains("14,98 m² ohne belegte Regel")), "{:?}", v.unsicher);
}

// ---- Ausgaben und Nachbarfächer ----

#[test]
fn tabellen_und_ifc_nennen_dieselben_flaechen() {
    let p = pruefhaus::haus().unwrap();
    let mut meta = p.book.meta.clone();
    meta.lang = 0;
    let t = tabellen(&p.doc, &p.book, &meta);
    assert_eq!(t.len(), 2);
    for t in &t {
        assert!(t.columns.len() == 8 && t.rows.iter().all(|r| r.len() == 8), "{}", t.title);
    }
    assert_eq!(t[0].rows[2][6], "79,16");
    assert_eq!(t[1].rows[2][1], "320,32");
    let namen: Vec<_> = crate::mengen::tables(&p.doc, &p.book, &meta).into_iter().map(|t| t.title).collect();
    assert!(namen.iter().any(|n| n == "Nutzungseinheiten"), "{namen:?}");

    let ifc = crate::ifc::write(&p.doc, &p.book, &meta).unwrap();
    assert_eq!(ifc.matches("=IFCZONE(").count(), 4);
    let zeile = |id: &str| ifc.lines().find(|z| z.starts_with(&format!("#{id}="))).unwrap().to_owned();
    // Wohnung C fasst genau zwei Räume zusammen.
    let zone = ifc.lines().find(|z| z.contains("=IFCZONE(") && z.contains("'C'")).unwrap();
    let nr = zone.trim_start_matches('#').split('=').next().unwrap();
    let ende = format!(",$,#{nr});");
    let gruppe = ifc.lines().find(|z| z.contains("=IFCRELASSIGNSTOGROUP(") && z.ends_with(&ende)).unwrap();
    let liste = gruppe.rsplit_once(",$,").unwrap().0.rsplit_once('(').unwrap().1.trim_end_matches(')');
    let raeume: Vec<&str> = liste.split(',').map(|r| r.trim_start_matches('#')).collect();
    assert_eq!(raeume.len(), 2);
    assert!(raeume.iter().all(|r| zeile(r).contains("=IFCSPACE(")));
    // Ohne Einheiten entsteht keine Zone.
    let roh = pruefhaus::rohbau().unwrap();
    assert!(!crate::ifc::write(&roh.doc, &roh.book, &meta).unwrap().contains("=IFCZONE("));
}

#[test]
fn warmwasser_folgt_der_umbenannten_einheit() {
    let p = pruefhaus::haus().unwrap();
    let mut b = p.book.clone();
    let w = b.trinkwasser.warm.entry(1).or_default();
    w.einheiten.insert("A · Wohnung West".into(), Default::default());
    w.einheiten.insert("Altbestand".into(), Default::default());
    let a = Auftrag::Aendern { einheit: 1, nummer: Some("A1".into()), name: None, nutzung: None, lage: None };
    let (neu, _) = a.anwenden(&p.doc, &b).unwrap();
    let namen: Vec<_> = neu.trinkwasser.warm[&1].einheiten.keys().cloned().collect();
    // Eigene Namen aus älteren Projekten bleiben stehen.
    assert_eq!(namen, ["A1 · Wohnung West", "Altbestand"]);
}
