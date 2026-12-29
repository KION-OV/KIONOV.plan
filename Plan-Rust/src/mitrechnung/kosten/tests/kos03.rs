//! KOS-03 · Keller, Schornstein, Baugrube, Freianlagen und Außenleitungen
//! gegen die Handrechnung in `Plan-Rust/Test/KOS-03/Pruefblatt.md`.
use super::*;
use crate::{
    aussenleitungen,
    fensterprobe::{kellerbild, schornsteinbild},
    gelaende::{erdarbeit::hanghaus::formen::garten::kosten as gartenkosten, Site},
};
use std::time::Duration;

/// Preise des Prüfblatts für Erdarbeiten und Schotter.
fn erdkatalog() -> &'static Katalog {
    static K: LazyLock<Katalog> = LazyLock::new(|| {
        katalog_mit(2026, |z| {
            for (k, euro) in [
                ("54.01.01.03.A", 8.),
                ("54.01.01.02.B", 10.),
                ("54.01.01.15.B", 40.),
                ("54.10.02.06.B", 9.),
                ("54.10.03.03.A", 30.),
                ("54.10.05.04.A", 35.),
            ] {
                z.push(position(k, Kubikmeter, euro, "erfunden"));
            }
        })
    });
    &K
}
fn kosten(doc: &Doc, book: &Book) -> Gebaeudekosten {
    gebaeude(&mut Speicher::default(), doc, book, Some(erdkatalog()), &Abbruch::default()).unwrap()
}
/// Eigener Preis für alle Typen einer Art, deren Baustoff `stoff` enthält.
#[track_caller]
fn preis(g: &Gebaeudekosten, book: &mut Book, art: &str, stoff: &str, e: Einheit, euro: f64) {
    let passt = |b: &&Bauteil| {
        b.posten.art == art && b.posten.baustoff.as_deref().unwrap_or_default().contains(stoff)
    };
    let typen: BTreeSet<String> = g.bauteile.iter().filter(passt).map(|b| b.typ.clone()).collect();
    assert!(!typen.is_empty(), "{art} {stoff} fehlt");
    for t in &typen {
        let ansatz = Ansatz {
            leistung: "Erfundener Prüfpreis".into(),
            preis: Preis::Eigen(eigener(euro)),
            einheit: e,
            aus: e,
            faktor: Some(1.),
        };
        let a = Auftrag::Zuordnen { bauteiltyp: t.clone(), positionen: vec![ansatz] };
        a.anwenden(&mut book.costs, &typen, Some(erdkatalog())).unwrap();
    }
}
fn der_gruppe<'a>(g: &'a Gebaeudekosten, gruppe: &'a str) -> impl Iterator<Item = &'a Bauteil> {
    g.bauteile.iter().filter(move |b| b.posten.gruppe() == gruppe)
}
fn offene(g: &Gebaeudekosten, gruppe: &str) -> usize {
    der_gruppe(g, gruppe).filter(|b| b.zaehlt() && !b.vollstaendig()).count()
}
/// Summe einer Art in einer Einheit, nur was zur Bausumme zählt.
#[track_caller]
fn ist(g: &Gebaeudekosten, art: &str, stoff: &str, e: Einheit, soll: f64) {
    let hier: Vec<_> = g
        .bauteile
        .iter()
        .filter(|b| b.zaehlt() && b.posten.art == art)
        .filter(|b| b.posten.baustoff.as_deref().unwrap_or_default().contains(stoff))
        .collect();
    assert!(!hier.is_empty(), "{art} {stoff} fehlt");
    let summe: f64 = hier.iter().map(|b| b.posten.menge_in(e).unwrap()).sum();
    assert!((summe - soll).abs() < 1e-6, "{art} {stoff}: {summe} statt {soll}");
}
/// Jede Leistung hat eine eigene Kennung, einen Namen und eine Gruppe.
fn sauber(g: &Gebaeudekosten) {
    let mut gesehen = BTreeSet::new();
    let neu = ["erdbau", "keller", "schornstein", "aussen", "aussenleitung"];
    for p in g.bauteile.iter().map(|b| &b.posten).filter(|p| neu.contains(&p.gruppe())) {
        assert!(gesehen.insert(&p.kennung), "{} doppelt", p.kennung);
        assert_ne!(arttitel(&p.art), p.art, "Bezeichnung fehlt");
        assert_ne!(gruppe(p), "Weitere Bauteile", "{}", p.art);
    }
}

fn kellerhaus() -> Box<Plan> {
    let mut p = Box::new(Plan::new(&eframe::egui::Context::default()));
    p.entry.open = false;
    p.konto.ohne_ki();
    let (doc, book) = kellerbild::am_hang();
    p.load_project(doc, book, "KOS-03");
    for v in kellerbild::auftraege() {
        kellerbild::tu(&mut p, &v);
    }
    p
}

/// Prüfblatt Abschnitt 1.
#[test]
fn keller_mit_lichtschacht_nach_handrechnung() {
    let mut p = kellerhaus();
    let g = kosten(&p.doc, &p.book);
    sauber(&g);
    // Ohne Preis ist jeder Posten offen und keiner null.
    assert_eq!(betrag(&g, |b| b.posten.gruppe() == "keller"), 0);
    assert_eq!(offene(&g, "keller"), der_gruppe(&g, "keller").count());
    for (art, e, euro) in [
        ("keller/abdichtung_boden", Quadratmeter, 20.),
        ("keller/abdichtung_wand", Quadratmeter, 30.),
        ("keller/anschluss", Meter, 15.),
        ("keller/schutz", Quadratmeter, 12.),
        ("keller/durchdringung", Stueck, 90.),
        ("keller/lichtschacht", Stueck, 400.),
        ("keller/rost", Quadratmeter, 250.),
        ("keller/drainage", Meter, 25.),
    ] {
        preis(&g, &mut p.book, art, "", e, euro);
    }
    let g = kosten(&p.doc, &p.book);
    ist(&g, "keller/abdichtung_boden", "", Quadratmeter, 80.);
    ist(&g, "keller/abdichtung_wand", "", Quadratmeter, 70.8);
    ist(&g, "keller/anschluss", "Hohlkehle", Meter, 36.);
    ist(&g, "keller/schutz", "Noppenbahn", Quadratmeter, 58.26);
    ist(&g, "keller/lichtschacht", "1,10 m tief", Kubikmeter, 0.768);
    ist(&g, "keller/rost", "", Quadratmeter, 1.44);
    ist(&g, "keller/drainage", "", Meter, 40.);
    let mut waende: Vec<_> =
        der_gruppe(&g, "keller").filter(|b| b.posten.art == "keller/abdichtung_wand").map(Bauteil::cent).collect();
    waende.sort_unstable();
    assert_eq!(waende, [30_000, 48_000, 48_000, 86_400]);
    assert_eq!(betrag(&g, |b| b.posten.gruppe() == "keller"), 721_312);
    assert_eq!(offene(&g, "keller"), 0);

    // 0,30 m tiefer: Für den tieferen Lichtschacht fehlt der Preis.
    kellerbild::lichte_hoehe(&mut p, 0, 2.6);
    let g = kosten(&p.doc, &p.book);
    ist(&g, "keller/abdichtung_wand", "", Quadratmeter, 81.6);
    ist(&g, "keller/schutz", "", Quadratmeter, 68.22);
    assert_eq!((betrag(&g, |b| b.posten.gruppe() == "keller"), offene(&g, "keller")), (685_664, 2));
    preis(&g, &mut p.book, "keller/lichtschacht", "1,40 m tief", Stueck, 460.);
    let g = kosten(&p.doc, &p.book);
    assert_eq!((betrag(&g, |b| b.posten.gruppe() == "keller"), offene(&g, "keller")), (777_664, 0));
}

/// Eine Dämmung im Wandaufbau kostet nicht noch einmal als Schutzschicht.
#[test]
fn daemmung_der_kellerwand_zaehlt_einmal() {
    let mut p = kellerhaus();
    let mut v = kellerbild::abdichtung();
    v["angabe"]["schutz"] = json!({"baustoff": "Extruderschaum", "dicke": 0.1});
    kellerbild::tu(&mut p, &v);
    let aufbau = |daemmung: f32| Spec {
        outside: 10.,
        insulation: daemmung,
        core: 275. - daemmung,
        inside: 15.,
        wood: false,
        ..Spec::default()
    };
    let h = p.book.house.clone().unwrap();
    let ids: Vec<u32> = (0..h.levels.len())
        .flat_map(|i| h.doc(&p.doc, i).items.iter().filter(|x| x.kind == Kind::Wall).map(|x| x.id).collect::<Vec<_>>())
        .collect();
    let schutz = |doc: &Doc, book: &Book| {
        let g = kosten(doc, book);
        der_gruppe(&g, "keller").find(|b| b.posten.art == "keller/schutz").map(|b| b.posten.clone())
    };
    for id in &ids {
        p.book.walls.insert(*id, aufbau(0.));
    }
    let allein = schutz(&p.doc, &p.book).unwrap();
    nah(allein.menge_in(Quadratmeter).unwrap(), 58.26);
    let Some(Zuordnung::Positionen { liste }) = vorschlag(&allein, false) else { panic!("Vorschlag fehlt") };
    assert_eq!(liste[0].preis.stamm(), Some("02.12.01.10.D"));
    for id in &ids {
        p.book.walls.insert(*id, aufbau(100.));
    }
    assert_eq!(schutz(&p.doc, &p.book), None);
    // Fehlt sie an einer Wand, bleibt die Schutzschicht offen.
    p.book.walls.insert(3, aufbau(0.));
    assert!(schutz(&p.doc, &p.book).unwrap().offen.is_some());
}

/// Prüfblatt Abschnitt 2.
#[test]
fn schornstein_mit_ofen_nach_handrechnung() {
    let mut p = kellerhaus();
    schornsteinbild::dach(&mut p);
    for v in [schornsteinbild::zug(), schornsteinbild::ofen()] {
        schornsteinbild::tu(&mut p, &v);
    }
    let g = kosten(&p.doc, &p.book);
    sauber(&g);
    ist(&g, "schornstein/zug", "Schamotte", Meter, 9.075);
    ist(&g, "schornstein/zug", "", Kubikmeter, 1.39392);
    ist(&g, "schornstein/reinigung", "", Stueck, 1.);
    ist(&g, "schornstein/feuerstaette", "Ofen", Stueck, 1.);
    ist(&g, "schornstein/rauchrohr", "", Meter, 1.28);
    // Die Durchführung im Dach gehört zum Zug.
    assert!(g.bauteile.iter().all(|b| b.posten.art != "dach/einbau"));
}

/// Prüfblatt Abschnitt 3.
#[test]
fn baugrube_in_vier_phasen_nach_handrechnung() {
    let doc = Doc::default();
    let mut book = Book { site: Site::grubenbeispiel().unwrap(), ..Default::default() };
    let g = kosten(&doc, &book);
    sauber(&g);
    preis(&g, &mut book, "erdbau/abfuhr", "Boden", Kubikmeter, 12.);
    preis(&g, &mut book, "erdbau/abfuhr", "Fels", Kubikmeter, 20.);
    let g = kosten(&doc, &book);
    for (kennung, menge, cent) in [
        ("1/aushub/oberboden", 50.793, 40_634),
        ("1/aushub/boden", 245.553666667, 245_554),
        ("1/aushub/fels", 113.573333333, 454_293),
        ("1/abfuhr/boden", 60., 72_000),
        ("1/abfuhr/fels", 113.5, 227_000),
        ("2/fuellung/lager", 169.92, 152_928),
        ("3/aushub/oberboden", 11.89125, 9_513),
        ("3/aushub/boden", 42.84, 42_840),
        ("3/aushub/hinterfuellung", 18.12375, 18_124),
        ("4/fuellung/lager", 20., 18_000),
        ("4/fuellung/geliefert", 5., 15_000),
        ("lager/oberboden", 62.68425, 0),
        ("lager/boden", 56.597416667, 0),
        ("lager/fels", 0.073333333, 0),
    ] {
        let b = g.bauteile.iter().find(|b| b.posten.kennung == format!("baugrube/{kennung}"));
        let b = b.unwrap_or_else(|| panic!("{kennung} fehlt"));
        assert!((b.posten.menge - menge).abs() < 1e-5, "{kennung}: {} statt {menge}", b.posten.menge);
        assert_eq!(b.cent(), cent, "{kennung}");
        assert_eq!(b.vollstaendig(), cent > 0, "{kennung}");
    }
    assert_eq!((g.netto, g.offen, g.gezaehlt), (1_295_886, 4, 15));
    let rest = g.bauteile.iter().find(|b| b.posten.kennung == "baugrube/4/fuellung/offen").unwrap();
    assert!((rest.posten.menge - 2.855).abs() < 1e-5);
    assert!(rest.grund().unwrap().contains("Wiedereinbau oder Zufuhr"));
}

/// Prüfblatt Abschnitt 5.
#[test]
fn terrasse_kostet_nach_dem_verschieben_dasselbe() {
    let doc = Doc::default();
    let mut book = Book { site: gartenkosten::prueffall(false).unwrap(), ..Default::default() };
    let g = kosten(&doc, &book);
    preis(&g, &mut book, "aussen/schicht", "Betonplatten", Quadratmeter, 45.);
    preis(&g, &mut book, "aussen/schicht", "Splitt", Kubikmeter, 50.);
    let g = kosten(&doc, &book);
    sauber(&g);
    let terrasse = |g: &Gebaeudekosten| betrag(g, |b| b.posten.bezeichnung.starts_with("Terrasse Süd"));
    assert_eq!(terrasse(&g), 115_000);
    ist(&g, "aussen/schicht", "Oberboden", Kubikmeter, 18.);
    ist(&g, "aussen/rasen", "", Quadratmeter, 96.);
    ist(&g, "aussen/pflanze", "Stauden", Stueck, 48.);
    ist(&g, "aussen/belag", "Weg", Quadratmeter, 16.);
    ist(&g, "aussen/mauer", "Naturstein", Kubikmeter, 1.);
    ist(&g, "aussen/zaun", "Lärche", Meter, 8.8);
    ist(&g, "aussen/zaun", "", Quadratmeter, 10.56);
    ist(&g, "aussen/tor", "", Stueck, 1.);
    ist(&g, "aussen/ausstattung", "Leuchte", Stueck, 1.);
    ist(&g, "aussen/ausstattung", "Lärche", Stueck, 1.);
    // Die vorhandene Linde steht in der Liste und kostet nichts.
    let linde = g.bauteile.iter().find(|b| b.posten.art == "aussen/baum").unwrap();
    assert_eq!((linde.posten.zustand, linde.zaehlt()), (Zustand::Bestand, false));

    book.site = gartenkosten::prueffall(true).unwrap();
    let g = kosten(&doc, &book);
    assert_eq!(terrasse(&g), 115_000);
    ist(&g, "aussen/schicht", "Oberboden", Kubikmeter, 17.1);
    ist(&g, "aussen/rasen", "", Quadratmeter, 102.);
    ist(&g, "aussen/pflanze", "Stauden", Stueck, 24.);
}

/// Prüfblatt Abschnitt 6.
#[test]
fn nur_geplante_leitungen_kosten_und_ein_graben_je_trasse() {
    let doc = Doc::default();
    let mut book = aussenleitungen::beispiel::projekt(&doc, &Book::default()).unwrap();
    let g = kosten(&doc, &book);
    sauber(&g);
    ist(&g, "aussenleitung/rohr", "Schmutzwasser · PP", Meter, 13.607898);
    ist(&g, "aussenleitung/graben", "", Kubikmeter, 20.014089);
    let bestand = der_gruppe(&g, "aussenleitung").filter(|b| b.posten.zustand == Zustand::Bestand).count();
    assert_eq!((bestand, offene(&g, "aussenleitung")), (3, 2));

    // Zwei Gräben in einer Trasse wären doppelter Aushub.
    let e = &mut book.aussenleitungen;
    let mut zweite = e.leitungen[&3].clone();
    zweite.trasse = "Süd".into();
    e.leitungen.insert(3, zweite.clone());
    e.leitungen.insert(4, zweite.clone());
    let graben = |book: &Book| {
        let g = kosten(&doc, book);
        let l: Vec<_> = g.bauteile.iter().filter(|b| b.posten.art == "aussenleitung/graben").cloned().collect();
        assert_eq!(l.len(), 1);
        l[0].posten.menge_in(Kubikmeter)
    };
    assert_eq!(graben(&book), None);
    // Liegt die zweite Leitung ohne eigenen Graben daneben, zählt er einmal.
    zweite.graben = None;
    book.aussenleitungen.leitungen.insert(4, zweite.clone());
    assert!((graben(&book).unwrap() - 20.014089).abs() < 1e-6);
    // Ganz ohne Angabe bleibt der Graben offen und fehlt nicht einfach.
    book.aussenleitungen.leitungen.insert(3, zweite);
    assert_eq!(graben(&book), None);
}

#[test]
fn vorschlaege_nur_fuer_passende_bauteile() {
    let kodex = |p: &Posten| match vorschlag(p, false) {
        Some(Zuordnung::Positionen { liste }) => liste[0].preis.stamm().unwrap().to_owned(),
        Some(Zuordnung::Ohne { .. }) => "enthalten".into(),
        None => String::new(),
    };
    let tuer = |stoff: &str, b: f64, h: f64| {
        Posten::neu("x", 0, "oeffnung/schutztuer", "", (1., Stueck)).aus(stoff).dick(b).auch(b * h, Quadratmeter)
    };
    for (stoff, b, h, soll) in [
        ("Innentür Drehflügel · EI2 60-C5", 0.9, 2.1, "03.06.03.01.K"),
        ("Innentür Drehflügel · EI2 60-C5", 0.98, 2.15, "03.06.03.01.L"),
        ("Haustür · REI 120", 1.1, 2.1, "03.06.03.01.T"),
        ("Tür zweiflügelig · EI2 60", 2., 2.1, "03.06.03.01.Q"),
        ("Glastür Drehflügel · EI2 60-C5", 1., 2.3, "03.06.03.03.A"),
        // Das Verzeichnis kennt dafür keine Position oder keinen Preis.
        ("Innentür Drehflügel · REI 120", 0.9, 2.1, ""),
        ("Innentür Drehflügel · EI2 60-C5", 0.94, 2.1, ""),
        ("Innentür Drehflügel · EI2 60-C5", 0.9, 2.3, ""),
        ("Innentür Drehflügel · EI2 30-C5", 0.9, 2.1, ""),
        ("Innentür Drehflügel · S200-C5", 0.9, 2.1, ""),
        ("Schiebetür · EI2 60", 0.9, 2.1, ""),
    ] {
        assert_eq!(kodex(&tuer(stoff, b, h)), soll, "{stoff} {b}");
    }
    let p = |art: &str, stoff: &str, mm: f64| Posten::neu("x", 0, art, "", (1., Meter)).aus(stoff).dick(mm / 1000.);
    let rund = "rund · Innenrohr Schamotte 20 mm · Wärmedämmung Mineralfaser 40 mm · Mantelstein Leichtbeton 60 mm";
    let eckig = rund.replace("rund", "eckig 0,20 × 0,20 m");
    for (art, stoff, mm, soll) in [
        ("schornstein/zug", rund, 200., "02.13.01.02.E"),
        ("schornstein/zug", rund, 250., ""),
        ("schornstein/zug", eckig.as_str(), 200., ""),
        ("schornstein/reinigung", rund, 200., "enthalten"),
        ("schornstein/reinigung", rund, 250., ""),
        ("schornstein/rauchrohr", "", 150., "13.02.08.15.C"),
        ("schornstein/feuerstaette", "Ofen", 0., ""),
        ("vorbau/dach", mengenliste::GLASVORDACH, 0., "03.14.01A.01.01"),
        ("vorbau/zugstange", mengenliste::GLASVORDACH, 0., "enthalten"),
        ("vorbau/dach", "Glas", 0., ""),
        ("vorbau/zugstange", "Stahl", 0., ""),
        ("keller/abdichtung_boden", "Bitumenbahn", 4., "02.11.10.02.A"),
        ("keller/abdichtung_boden", "Bitumenbahn", 8., ""),
        ("keller/abdichtung_boden", "Wasserundurchlässiger Beton", 4., ""),
        ("keller/schutz", "Noppenbahn", 8., ""),
        ("keller/schutz", "Drainagematte", 20., "02.11.90.01.B"),
        ("aussen/schicht", "Sandstein", 40., ""),
        ("aussen/schicht", "Sand", 40., "54.10.05.02.A"),
        ("aussen/zaun", "Zaun · Lärche · 1,20 m hoch", 0., ""),
        ("aussen/zaun", "Zaun · Maschendraht · 1,20 m hoch", 0., "03.03.04.02.A"),
        ("erdbau/aushub", "Ohne Einstufung", 0., ""),
        ("erdbau/lagerrest", "Boden", 0., ""),
        ("dach/shedverglasung", "Glas", 0., ""),
        ("halle/wand", "Sandwichpaneel", 120., ""),
        ("wand/glastrennwand", "Glas", 10., ""),
        ("oeffnung/glastuer", "Glastür Drehflügel", 0., ""),
    ] {
        assert_eq!(kodex(&p(art, stoff, mm)), soll, "{art} {stoff} {mm}");
    }
    // Der Querschnitt der Sparren fehlt, deshalb bleibt der Betrag offen.
    let Some(Zuordnung::Positionen { liste }) = vorschlag(&p("dach/sparrenholz", "Gratsparren", 0.), false) else {
        panic!("Vorschlag fehlt")
    };
    assert_eq!((liste[0].faktor, liste[0].einheit, liste[0].aus), (None, Kubikmeter, Meter));
}

/// Ziel aus LIVE-01: Kosten stehen nach einer Änderung in unter 0,3 s.
#[test]
fn laufzeit_mit_keller_und_aussenanlagen() {
    use crate::{referenzgebaeude::leer, referenzwohnhaus as haus};
    let ab = Abbruch::default();
    let mut gemessen = Vec::new();
    let mut messen = |titel: &str, s: &mut Speicher, doc: &Doc, book: &Book| {
        let start = Instant::now();
        let g = gebaeude(s, doc, book, Some(erdkatalog()), &ab).unwrap();
        let dauer = start.elapsed();
        println!("{titel}: {} ms, {} Bauteile, {} Teile neu", dauer.as_millis(), g.bauteile.len(), s.neu);
        gemessen.push((titel.to_owned(), dauer));
        g
    };
    let schmaler = |doc: &Doc| {
        let mut doc = doc.clone();
        doc.items.iter_mut().find(|i| i.kind == Kind::Wall).unwrap().height -= 0.1;
        doc
    };

    // Referenzwohnhaus auf dem Grundstück mit Baugrube, Garten und Leitungen.
    let mut p = leer(haus::NAME);
    for a in haus::NEUBAU.iter().chain(&haus::UMBAU) {
        (a.tun)(&mut p).unwrap();
    }
    let leitungen = aussenleitungen::beispiel::projekt(&Doc::default(), &Book::default()).unwrap();
    p.book.aussenleitungen = leitungen.aussenleitungen;
    let grube = Site::grubenbeispiel().unwrap();
    p.book.site = gartenkosten::anlegen(grube.clone(), false).unwrap();
    let mut s = Speicher::default();
    let g = messen("Wohnhaus, erster Lauf", &mut s, &p.doc, &p.book);
    for gruppe in ["erdbau", "aussen", "aussenleitung"] {
        assert!(der_gruppe(&g, gruppe).count() > 0, "{gruppe}");
    }
    messen("Wohnhaus, Wand geändert", &mut s, &schmaler(&p.doc), &p.book);
    p.book.site = gartenkosten::anlegen(grube, true).unwrap();
    messen("Wohnhaus, Terrasse verschoben", &mut s, &p.doc, &p.book);

    // Kellerhaus mit Schornstein. Beide rechnen bei jeder Änderung neu.
    let mut p = kellerhaus();
    schornsteinbild::dach(&mut p);
    schornsteinbild::tu(&mut p, &schornsteinbild::zug());
    let mut s = Speicher::default();
    messen("Kellerhaus, erster Lauf", &mut s, &p.doc, &p.book);
    messen("Kellerhaus, Wand geändert", &mut s, &schmaler(&p.doc), &p.book);

    // Das Ziel gilt für die ausgelieferte, optimierte Fassung.
    if !cfg!(debug_assertions) {
        for (titel, dauer) in gemessen.iter().filter(|m| !m.0.contains("erster Lauf")) {
            assert!(*dauer < Duration::from_millis(300), "{titel}: {dauer:?}");
        }
    }
}
