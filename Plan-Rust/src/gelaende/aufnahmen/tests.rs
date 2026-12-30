//! LAND-01 · Abnahme an zwei unabhängigen Aufnahmen. Die Sollwerte stehen in
//! `Test/LAND-01/Handrechnung.md` und sind vor dem ersten Lauf von Hand
//! festgelegt.
use super::{
    abgleich::{pruefen, Befund, Mass, Pruefung, Stufe, Weg},
    beispiel::{aufnahme, gnss_fehlerhaft, standort, FESTPUNKTE, GNSS, TACHYMETER},
    *,
};
use crate::agent::fachauftraege::probe::{ablauf, Fall};
use serde_json::json;
use std::path::PathBuf;

const GSI: &str = include_str!("../../../Test/LAND-01/Aufnahmen/Tachymeter.gsi");

fn ordner() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("Test/LAND-01/Aufnahmen")
}
fn a() -> Aufnahme {
    aufnahme("Tachymeter", TACHYMETER).unwrap()
}
fn b(inhalt: &str) -> Aufnahme {
    aufnahme("GNSS", inhalt).unwrap()
}
fn gegen(x: &Aufnahme, y: &Aufnahme) -> Pruefung {
    pruefen(x, std::slice::from_ref(y), Some(Bezug::Utm32))
}
fn mass(p: &Pruefung) -> &Mass {
    p.vergleiche[0].mass.as_ref().expect("Vergleich")
}
/// Versatz, Streuung und Grenze in Millimetern.
fn soll(p: &Pruefung, versatz: f64, streuung: f64, grenze: f64) {
    let m = mass(p);
    let ist = [m.versatz * 1000., m.streuung * 1000., p.vergleiche[0].grenze * 1000.];
    for (i, s) in ist.into_iter().zip([versatz, streuung, grenze]) {
        assert!((i - s).abs() < 0.05, "{ist:?} statt {versatz} {streuung} {grenze}");
    }
}
fn finde<'a>(p: &'a Pruefung, text: &str) -> &'a Befund {
    p.befunde.iter().find(|b| b.text.contains(text)).unwrap_or_else(|| panic!("„{text}“ fehlt in {:#?}", p.befunde))
}
fn fehlt(p: &Pruefung, text: &str) {
    assert!(p.befunde.iter().all(|b| !b.text.contains(text)), "{:#?}", p.befunde);
}
/// Dieselben Punkte ohne Landeskoordinaten.
fn oertlich(mut a: Aufnahme, k: f64) -> Aufnahme {
    let mut q = (*a.quelle).clone();
    for p in &mut q.punkte {
        // Auf Millimeter gerundet, wie in einer örtlichen Liste.
        let r = |x: f64| (x * 1000.).round() / 1000. * k;
        p.ort = [r(p.ort[0] - 675_000.), r(p.ort[1] - 5_151_000.)];
        p.hoehe = p.hoehe.map(|h| h * k);
    }
    q.bezug = None;
    a.zuordnung.bezug = None;
    a.quelle = Arc::new(q);
    a
}
fn tauschen(mut a: Aufnahme) -> Aufnahme {
    let mut q = (*a.quelle).clone();
    q.punkte.iter_mut().for_each(|p| p.ort.swap(0, 1));
    a.quelle = Arc::new(q);
    a
}

#[test]
fn aufnahme_passend_ohne_versatz() {
    let p = gegen(&b(GNSS), &a());
    soll(&p, 0., 3., 100.);
    assert_eq!((mass(&p).weg, mass(&p).anzahl, mass(&p).von), (Weg::Flaeche, 5, 5));
    assert!(p.stufe() < Stufe::Klaeren, "{:#?}", p.befunde);
    assert_eq!(finde(&p, "passt zu „Tachymeter“").stufe, Stufe::Gut);
}

#[test]
fn aufnahme_hoehenversatz_faellt_auf() {
    let p = gegen(&b(&gnss_fehlerhaft(false, 0.3)), &a());
    soll(&p, 300., 3., 100.);
    let f = finde(&p, "0,300 m höher");
    assert_eq!(f.stufe, Stufe::Klaeren);
    assert!(f.text.contains("5 unabhängigen Punkten") && f.hilfe.contains("Höhenbezug"), "{f:?}");
    assert_eq!(p.stufe(), Stufe::Klaeren);
    fehlt(&p, "vertauscht");
    // Umgekehrt liegt das Tachymeter tiefer.
    let p = gegen(&a(), &b(&gnss_fehlerhaft(false, 0.3)));
    soll(&p, -300., 3., 100.);
    finde(&p, "0,300 m tiefer");
    // Höhen über dem Ellipsoid liegen im Alpenraum rund 50 m darüber.
    let p = gegen(&b(&gnss_fehlerhaft(false, 48.)), &a());
    assert!(finde(&p, "48,000 m höher").hilfe.contains("Geoidmodell"));
}

#[test]
fn aufnahme_vertauschte_achsen_fallen_auf() {
    for (versatz, text) in [(0., ""), (0.3, "0,300 m höher")] {
        let x = b(&gnss_fehlerhaft(true, versatz));
        let p = gegen(&x, &a());
        soll(&p, versatz * 1000., 3., 100.);
        assert_eq!(p.stufe(), Stufe::Sperre);
        let f = finde(&p, "Ost und Nord sind vertauscht");
        assert_eq!(f.stufe, Stufe::Sperre);
        let v = f.vorschlag.clone().unwrap();
        assert_eq!((v.name.as_str(), v.zuordnung.tauschen), ("GNSS", true));
        // Beide Fehler stehen gleichzeitig da.
        if !text.is_empty() {
            assert_eq!(finde(&p, text).stufe, Stufe::Klaeren);
        }
        // Mit dem Vorschlag bleibt nur der Höhenversatz.
        let p = gegen(&Aufnahme { zuordnung: v.zuordnung, ..x }, &a());
        fehlt(&p, "vertauscht");
        assert_eq!(p.stufe() >= Stufe::Klaeren, versatz != 0.);
        // In Landeskoordinaten genügt eine einzige Aufnahme.
        let allein = pruefen(&b(&gnss_fehlerhaft(true, versatz)), &[], None);
        assert_eq!(allein.stufe(), Stufe::Sperre);
    }
}

#[test]
fn aufnahme_oertliche_achsen_nur_im_vergleich() {
    let (x, y) = (tauschen(oertlich(b(GNSS), 1.)), oertlich(a(), 1.));
    assert!(pruefen(&x, &[], None).stufe() < Stufe::Klaeren);
    let p = gegen(&x, &y);
    let f = finde(&p, "Ost und Nord sind vertauscht");
    // Von Hand: Median der Abstände 340 mm an der falschen Stelle.
    assert!(f.stufe == Stufe::Sperre && f.text.contains("340 mm"), "{f:?}");
    soll(&p, 0., 3., 100.);
    let richtig = Aufnahme { zuordnung: f.vorschlag.clone().unwrap().zuordnung, ..x };
    assert!(gegen(&richtig, &y).stufe() < Stufe::Klaeren);
    // Bei gleichem Gefälle in beide Richtungen bleibt die Lesart offen.
    let eben = |mut a: Aufnahme| {
        let mut q = (*a.quelle).clone();
        q.punkte.iter_mut().for_each(|p| p.hoehe = Some(640. + 0.05 * (p.ort[0] + p.ort[1])));
        a.quelle = Arc::new(q);
        a
    };
    let p = gegen(&eben(oertlich(b(GNSS), 1.)), &eben(y));
    assert_eq!(finde(&p, "nicht sicher unterscheiden").stufe, Stufe::Hinweis);
    assert!(p.stufe() < Stufe::Klaeren, "{:#?}", p.befunde);
}

#[test]
fn aufnahme_einheit_faellt_auf() {
    let mut x = oertlich(b(GNSS), 1000.);
    let p = gegen(&x, &oertlich(a(), 1.));
    let f = finde(&p, "Millimeter statt Meter");
    assert_eq!(f.stufe, Stufe::Sperre);
    x.zuordnung = f.vorschlag.clone().unwrap().zuordnung;
    let p = gegen(&x, &oertlich(a(), 1.));
    soll(&p, 0., 3., 100.);
    assert!(p.stufe() < Stufe::Klaeren, "{:#?}", p.befunde);
    // Ist die ältere Aufnahme falsch, trifft der Vorschlag diese.
    let p = gegen(&oertlich(b(GNSS), 1.), &oertlich(a(), 1000.));
    let f = finde(&p, "Millimeter statt Meter");
    assert!(f.stufe == Stufe::Sperre && f.text.contains("639360 m auseinander"), "{f:?}");
    let v = f.vorschlag.clone().unwrap();
    assert_eq!((v.name.as_str(), v.zuordnung.einheit), ("Tachymeter", Einheit::Millimeter));
    // Auch ein Grundstück von 200 m, in Millimetern 200 000 breit.
    let gross = |a: Aufnahme| {
        let mut q = (*a.quelle).clone();
        q.punkte.iter_mut().for_each(|p| p.ort = p.ort.map(|x| x * 5.));
        Aufnahme { quelle: Arc::new(q), ..a }
    };
    let p = gegen(&gross(oertlich(b(GNSS), 1.)), &gross(oertlich(a(), 1000.)));
    assert_eq!(finde(&p, "Millimeter statt Meter").vorschlag.as_ref().unwrap().name, "Tachymeter");
}

/// Die Oberfläche schreibt das Bezugssystem so, wie der Auftrag es liest.
#[test]
fn aufnahme_lagebezug_hin_und_zurueck() {
    for b in crate::grundstueck::bezug::ALLE.into_iter().filter(|b| b.metrisch()) {
        let z = Zuordnung { bezug: Some(b), ..Zuordnung::default() };
        assert_eq!(Bezug::erkennen(&z.kennung()).unwrap().bezug, b);
    }
    assert_eq!(Zuordnung::default().kennung(), "örtlich");
}

#[test]
fn aufnahme_gegen_festpunkte() {
    let f = aufnahme("Festpunkte", FESTPUNKTE).unwrap();
    let p = gegen(&b(GNSS), &f);
    soll(&p, 2., 2., 45.398);
    assert_eq!((mass(&p).weg, mass(&p).anzahl), (Weg::Nummern, 3));
    assert!(p.stufe() < Stufe::Klaeren, "{:#?}", p.befunde);
    let p = gegen(&b(&gnss_fehlerhaft(false, 0.3)), &f);
    soll(&p, 302., 2., 45.398);
    finde(&p, "0,302 m höher");
    // Gleiche Nummern an anderen Orten sind nicht dieselben Punkte.
    let mut n = GNSS.to_owned();
    for i in 1..=5 {
        n = n.replace(&format!("\n20{i};"), &format!("\n{i};"));
    }
    let p = gegen(&b(&n), &a());
    assert_eq!(mass(&p).weg, Weg::Flaeche);
    soll(&p, 0., 3., 100.);
    // Festpunkte ergeben kein Gelände.
    let mut s = standort(false).unwrap();
    s.aufnahmen.liste.push(f);
    let v = Vorgang::Uebernehmen { name: "Festpunkte".into(), grenze_behalten: true, begruendung: String::new(), projektnull: None };
    assert!(s.aufnahme_anwenden(&v, "2026-12-29").unwrap_err().contains("kein Gelände"));
}

#[test]
fn aufnahme_hoehensystem_genauigkeit_und_fix() {
    let x = b(&GNSS.replace("DHHN2016", "Genua 1942"));
    let p = gegen(&x, &a());
    let f = finde(&p, "nennt Genua 1942");
    assert_eq!(f.stufe, Stufe::Sperre);
    // Ein anderes System gilt nur mit Beleg.
    let mut s = standort(false).unwrap();
    s.aufnahmen.liste[1] = x;
    let ohne = Vorgang::Zuordnen {
        name: "GNSS".into(), art: None, tauschen: None, einheit: None, bezug: None,
        hoehensystem: Some(Hoehensystem::Dhhn2016), versatz: Some(-0.25), beleg: None, s_lage: None, s_hoehe: None,
    };
    assert!(s.aufnahme_anwenden(&ohne, "2026-12-29").unwrap_err().contains("Beleg"));
    let Vorgang::Zuordnen { name, hoehensystem, versatz, .. } = ohne else { unreachable!() };
    let mit = Vorgang::Zuordnen {
        name, art: None, tauschen: None, einheit: None, bezug: None,
        hoehensystem, versatz, beleg: Some("Festpunkt 203".into()), s_lage: None, s_hoehe: Some(8.),
    };
    let (neu, _) = s.aufnahme_anwenden(&mit, "2026-12-29").unwrap();
    let g = &neu.aufnahmen.liste[1];
    assert_eq!((g.zuordnung.versatz, g.genauigkeit()), (-0.25, ([10., 8.], false)));
    // Die Quelle ist unverändert.
    assert_eq!(g.quelle, s.aufnahmen.liste[1].quelle);
    let p = gegen(&b(&GNSS.replacen("Fix", "Float", 2)), &a());
    assert_eq!(finde(&p, "2 GNSS-Punkte").stufe, Stufe::Klaeren);
    // Ohne Überdeckung gibt es keinen Vergleich, aber eine Aussage.
    let p = gegen(&b(&GNSS.replace(";675", ";679")), &a());
    assert!(p.vergleiche[0].mass.is_none());
    finde(&p, "überdecken sich");
}

#[test]
fn aufnahme_dateien_lesen() {
    for (datei, art, n) in [("Tachymeter.csv", Art::Punktliste, 9), ("GNSS.csv", Art::Gnss, 5), ("Tachymeter.gsi", Art::Tachymeter, 3)] {
        let a = lesen::datei(&ordner().join(datei), None).unwrap();
        assert_eq!((a.quelle.art, a.quelle.anzahl()), (art, n), "{datei}");
        assert_eq!((a.quelle.einheit, a.quelle.pruefsumme.len()), (Some(Einheit::Meter), 64));
    }
    // GSI und CSV nennen dieselben drei Punkte.
    let g = lesen::text("gsi", GSI, None).unwrap();
    let c = lesen::text("csv", GNSS, None).unwrap();
    for (x, y) in g.punkte.iter().zip(&c.punkte) {
        assert_eq!((&x.nummer, x.ort, x.hoehe), (&y.nummer, y.ort, y.hoehe));
    }
    assert!(g.meldungen[0].contains("1 Messungen ohne Koordinaten"), "{:?}", g.meldungen);
    let q = &c.punkte[0];
    assert_eq!((q.s_lage, q.s_hoehe, q.loesung), (Some(10.), Some(15.), Some(Loesung::Fix)));
    assert_eq!((c.bezug, c.hoehensystem, c.messdatum.as_str()), (Some(Bezug::Utm32), Hoehensystem::Dhhn2016, "2026-12-08"));
    // Unklare Achsen werden genannt, gemischte Einheiten abgelehnt.
    let x = lesen::text("txt", "Nr X Y Z\n1 1,5 2 3\n", None).unwrap();
    assert!(x.punkte[0].ort == [1.5, 2.] && x.meldungen[0].contains("X oft für Nord"));
    for (t, soll) in [
        ("Nr;Ost_m;Nord_mm;H_m\n1;1;2;3", "verschiedenen Einheiten"),
        ("Nr;Ost;Nord;H\n1;a;2;3", "keine Zahl"),
        ("# Lagebezug;EPSG:31468\nNr;Ost;Nord;H\n1;1;2;3", "nicht unterstützt"),
        ("P;P1;0;0;1\n", "Gelände öffnen"),
    ] {
        let e = lesen::text("csv", t, None).unwrap_err();
        assert!(e.contains(soll), "{e}");
    }
    let e = lesen::text("gsi", "110001+00000001 21.102+01234560 31..00+00012345\n", None).unwrap_err();
    assert!(e.contains("SURVEY"), "{e}");
}

#[test]
fn aufnahme_landxml_und_raster() {
    let xml = r#"<LandXML><Units><Metric linearUnit="meter"/></Units>
<CoordinateSystem epsgCode="25832" verticalDatum="DHHN2016"/>
<CgPoints><CgPoint name="F1">5151008 675010 640.70</CgPoint></CgPoints>
<Surfaces><Surface name="S"><Definition surfType="TIN"><Pnts>
<P id="1">5151000 675000 640</P><P id="2">5151000 675040 642</P><P id="3">5151030 675040 642.6</P><P id="4">5151030 675000 640.6</P>
</Pnts><Faces><F>1 2 3</F><F>1 3 4</F></Faces></Definition></Surface></Surfaces></LandXML>"#;
    let q = lesen::text("xml", xml, None).unwrap();
    assert_eq!((q.art, q.hoehensystem, q.bezug), (Art::Gelaendemodell, Hoehensystem::Dhhn2016, Some(Bezug::Utm32)));
    assert_eq!((q.punkte.len(), q.dreiecke.len(), q.punkte[4].nummer.as_str()), (5, 2, "F1"));
    let m = Aufnahme::neu("Modell", q);
    soll(&gegen(&b(GNSS), &m), 0., 3., 100.623);
    // Der lose Festpunkt gehört nicht zum Netz.
    let r = m.roh().unwrap();
    assert_eq!((r.dreiecke.len(), r.punkte.len()), (2, 4));

    // Raster mit 10 m Weite, einmal richtig und einmal gespiegelt gelesen.
    let zeile = |n: i32| (0..5).map(|i| format!("{:.2}", 640. + 0.5 * f64::from(i) + 0.2 * f64::from(n))).collect::<Vec<_>>().join(" ");
    let asc = format!(
        "ncols 5\nnrows 4\nxllcenter 675000\nyllcenter 5151000\ncellsize 10\n{}\n{}\n{}\n{}\n",
        zeile(3), zeile(2), zeile(1), zeile(0)
    );
    let mut r = Aufnahme::neu("Raster", lesen::text("asc", &asc, None).unwrap());
    soll(&gegen(&b(GNSS), &r), 0., 3., 452.244);
    let gerade = r.roh().unwrap().raster.unwrap();
    assert_eq!((gerade.spalten, gerade.zeilen, gerade.an(4, 0), gerade.an(0, 3)), (5, 4, Some(642.), Some(640.6)));
    r.zuordnung.tauschen = true;
    let quer = r.roh().unwrap().raster.unwrap();
    assert_eq!((quer.spalten, quer.zeilen, quer.an(0, 4), quer.an(3, 0)), (4, 5, Some(642.), Some(640.6)));
    // Ein Fenster schneidet zu, die Höhen bleiben gemessen.
    let q = lesen::text("asc", &asc, Some([[675_012., 5_151_002.], [675_018., 5_151_008.]])).unwrap();
    let z = q.raster.unwrap();
    assert_eq!((z.spalten, z.zeilen, z.ecke, z.z[0]), (2, 2, [675_010., 5_151_000.], Some(640.5)));
}

#[test]
fn aufnahme_punktwolke_ausduennen() {
    let pfad = std::env::temp_dir().join(format!("kionov-land01-{}.xyz", std::process::id()));
    let mut t = String::new();
    for i in 0..200 {
        for j in 0..150 {
            // Versetzt, damit kein Raster erkannt wird.
            let x = 675_000. + 0.2 * f64::from(i) + 0.003 * f64::from((7 * i + 3 * j) % 11);
            let y = 5_151_000. + 0.2 * f64::from(j) + 0.003 * f64::from((5 * i + 2 * j) % 13);
            let z = 640. + 0.05 * (x - 675_000.) + 0.02 * (y - 5_151_000.);
            t.push_str(&format!("{x:.3} {y:.3} {z:.5}\n"));
        }
    }
    std::fs::write(&pfad, t).unwrap();
    let gelesen = lesen::datei(&pfad, None);
    let wieder = lesen::datei(&pfad, None);
    std::fs::remove_file(&pfad).unwrap();
    let a = gelesen.unwrap();
    let n = a.quelle.punkte.len();
    assert!((2000..=3600).contains(&n), "{n}");
    assert_eq!((a.quelle.art, a.quelle.einheit), (Art::Punktwolke, None));
    assert!(a.quelle.meldungen.iter().any(|m| m.contains("von 30000 gemessenen")), "{:?}", a.quelle.meldungen);
    for p in &a.quelle.punkte {
        let soll = 640. + 0.05 * (p.ort[0] - 675_000.) + 0.02 * (p.ort[1] - 5_151_000.);
        assert!((p.hoehe.unwrap() - soll).abs() < 1e-4);
    }
    // Dieselbe Datei ergibt dieselben Punkte.
    assert_eq!(a.quelle, wieder.unwrap().quelle);
    let start = std::time::Instant::now();
    let p = gegen(&b(GNSS), &a);
    println!("Vergleich mit {n} Punkten: {} ms", start.elapsed().as_millis());
    assert!((mass(&p).versatz * 1000.).abs() < 0.5);
}

fn uebernehmen(name: &str, grund: &str, null: Option<f64>) -> Vorgang {
    Vorgang::Uebernehmen { name: name.into(), grenze_behalten: true, begruendung: grund.into(), projektnull: null }
}

#[test]
fn aufnahme_uebernehmen_ein_schritt() {
    let mut p = Plan::new(&Default::default());
    p.aufnahmen_beispiel(false).unwrap();
    let vorher = p.book.site.clone();
    p.aufnahme_anwenden(&uebernehmen("Tachymeter", "", Some(641.3))).unwrap();
    let s = p.book.site.clone();
    let land = s.land.as_ref().unwrap();
    assert_eq!((land.points.len(), s.projektnull()), (9, 641.3));
    // Ost 675 000 und Nord 5 151 000 liegen lokal bei −10 und 20.
    let n = land.points.iter().find(|n| n.code == "1").unwrap();
    assert!((n.p.x + 10.).abs() < 1e-6 && (n.p.y - 20.).abs() < 1e-6 && (n.z - 640.).abs() < 1e-9, "{n:?}");
    let u = s.aufnahmen.uebernommen.as_ref().unwrap();
    assert_eq!((u.name.as_str(), &u.gelaende), ("Tachymeter", &s.gelaendesumme()));
    // Speichern und öffnen erhält Quelle und Zuordnung getrennt.
    let text = serde_json::to_string(&s).unwrap();
    assert_eq!(serde_json::from_str::<Site>(&text).unwrap(), s);
    // Die andere Aufnahme wird nicht doppelt mit dem Gelände verglichen.
    assert_eq!(s.aufnahme_pruefen("GNSS").unwrap().vergleiche.len(), 1);
    assert!(p.apply_step(false).unwrap());
    assert_eq!(p.book.site, vorher);
}

#[test]
fn aufnahme_uebernahme_verlangt_klaerung() {
    let mut p = Plan::new(&Default::default());
    p.aufnahmen_beispiel(true).unwrap();
    // Vertauschte Achsen sperren, auch mit Begründung.
    let e = p.aufnahme_anwenden(&uebernehmen("GNSS", "trotzdem", None)).unwrap_err();
    assert!(e.contains("Nicht übernommen") && e.contains("vertauscht"), "{e}");
    let k = p.book.site.aufnahme_pruefen("GNSS").unwrap();
    let v = finde(&k, "vertauscht").vorschlag.clone().unwrap();
    p.aufnahme_anwenden(&Vorgang::zuordnen(&v.name, &v.zuordnung)).unwrap();
    // Danach bleibt der Höhenversatz, er braucht eine Begründung.
    let e = p.aufnahme_anwenden(&uebernehmen("GNSS", " ", None)).unwrap_err();
    assert!(e.contains("0,300 m höher"), "{e}");
    assert!(!p.book.site.hat_gelaende());
    let t = p.aufnahme_anwenden(&uebernehmen("GNSS", "Festpunkt 203 bestätigt GNSS", None)).unwrap();
    assert!(t.contains("±0,00 ist nicht festgelegt"), "{t}");
    assert_eq!(p.book.site.aufnahmen.uebernommen.as_ref().unwrap().begruendung, "Festpunkt 203 bestätigt GNSS");
    // Dieselbe Datei gibt es nur einmal.
    let doppelt = Vorgang::Einlesen { aufnahme: Box::new(a()) };
    assert!(p.aufnahme_anwenden(&doppelt).unwrap_err().contains("schon eingelesen"));
    p.aufnahme_anwenden(&Vorgang::Entfernen { name: "GNSS".into() }).unwrap();
    assert!(p.book.site.hat_gelaende());
}

/// „Gelände öffnen“ warnt mit demselben Vergleich.
#[test]
fn aufnahme_direktes_oeffnen_warnt() {
    let mut s = standort(false).unwrap();
    s.aufnahmen.liste.truncate(1);
    let xyz = |dz: f64| b(&gnss_fehlerhaft(false, dz)).quelle.punkte.iter().map(|p| format!("{} {} {}\n", p.ort[0], p.ort[1], p.hoehe.unwrap())).collect::<String>();
    let land = |dz| einlesen::gelaende("Neu.xyz", &xyz(dz), &s.vorgabe(true)).unwrap().land;
    assert!(s.gelaende_vergleichen(&land(0.)).is_empty());
    let w = s.gelaende_vergleichen(&land(0.3));
    assert!(w.len() == 1 && w[0].contains("0,300 m höher"), "{w:?}");
    // Ohne Vergleich bleibt alles wie bisher.
    assert!(Site::default().gelaende_vergleichen(&land(0.3)).is_empty());
}

#[test]
fn aufnahme_agent_nutzt_dieselbe_operation() {
    let mut p = Plan::new(&Default::default());
    p.aufnahmen_beispiel(true).unwrap();
    let f = &fachauftrag::FACHAUFTRAG;
    let v = ablauf(
        &mut p,
        &Fall {
            fach: f,
            gut: json!({"vorgang": "zuordnen", "name": "GNSS", "tauschen": true}),
            unbekannt: json!({"vorgang": "zuordnen", "name": "Unbekannt", "tauschen": true}),
            stand: |p| p.book.site.aufnahmen.clone(),
        },
    );
    assert_eq!(v.betroffen, ["Aufnahme GNSS"]);
    assert!(v.unsicher.iter().any(|t| t.contains("0,300 m höher")), "{:?}", v.unsicher);
    let v = (f.vorschau)(&p, r#"{"vorgang":"pruefen","name":"GNSS"}"#).unwrap();
    assert!(v.auskunft && !v.aenderungen.is_empty());
    // Koordinaten verlassen den Rechner nicht.
    let t = (f.auszug)(&p).unwrap().to_string();
    assert!(t.contains("GNSS") && !t.contains("675") && !t.contains("5151"), "{t}");
}
