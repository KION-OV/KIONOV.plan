//! LAND-02 · Import aus Vermessungsdateien. Alle Dateien sind synthetisch,
//! die Sollwerte von Hand gerechnet, siehe `Test/LAND-02/Gelaendemodell.md`.
use super::*;

const XML: &str = include_str!("../../../Test/LAND-02/Import/Hang.xml");
const DXF: &str = include_str!("../../../Test/LAND-02/Import/Hang.dxf");
const ASC: &str = include_str!("../../../Test/LAND-02/Import/Kuppe.asc");

fn ganz() -> Vorgabe {
    Vorgabe {
        lage: None,
        umriss: vec![],
    }
}
/// Grundstück im lokalen System, Nullpunkt an Ost 675020 Nord 5151080.
fn grundstueck(ring: &[[f64; 2]]) -> Vorgabe {
    Vorgabe {
        lage: Some((
            Lage {
                ursprung: [675020., 5151080.],
                drehung: 0.,
            },
            Some(Bezug::Utm32),
        )),
        umriss: ring
            .iter()
            .enumerate()
            .map(|(i, &[x, y])| Node {
                code: format!("G{}", i + 1),
                p: Pt::new(x, y),
                z: 0.,
            })
            .collect(),
    }
}
#[track_caller]
fn lies(name: &str, daten: &str, v: &Vorgabe) -> Ergebnis {
    let e = gelaende(name, daten, v).unwrap();
    // Auch der eigene Austausch erhält das Netz.
    let t = Terrain::parse(&e.land.csv(), e.land.source.clone()).unwrap();
    assert_eq!(t, e.land);
    e
}
#[track_caller]
fn fehler(name: &str, daten: &str, v: &Vorgabe, soll: &str) {
    let m = gelaende(name, daten, v).unwrap_err();
    assert!(m.contains(soll), "„{m}“ statt „{soll}“");
}
fn z(t: &Terrain, x: f64, y: f64) -> f64 {
    t.height(&t.triangulate().unwrap(), Pt::new(x, y)).unwrap()
}
#[track_caller]
fn nahe(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-6, "{a} statt {b}");
}
fn hat(e: &Ergebnis, text: &str) -> bool {
    e.meldungen.iter().any(|m| m.contains(text))
}

#[test]
fn einlesen_netz_bleibt_genau_erhalten() {
    for (name, daten) in [("Hang.xml", XML), ("Hang.dxf", DXF)] {
        let e = lies(name, daten, &ganz());
        let t = &e.land;
        // Nullpunkt auf volle 100 m: Ost 675000, Nord 5151000.
        assert!(
            t.source.contains("Nullpunkt Ost 675000 Nord 5151000"),
            "{}",
            t.source
        );
        assert_eq!((t.points.len(), t.triangulate().unwrap().len()), (12, 14));
        nahe(t.net_area(), 1200.);
        // Lokal gilt X = Ost − 675000 und Y = 5151000 − Nord.
        let h = |x: f64, y: f64| z(t, x + 20., y - 80.);
        nahe(h(20., 4.), 104.);
        nahe(h(20., 13.), 102.);
        // Links gibt die Datei die längere Diagonale O2–U1 vor. Auf der
        // Ebene O2, U2, U1 gilt 104 − 0,4 · (14 − 8) = 101,6 m, die kürzere
        // Diagonale ergäbe dort 102 m.
        nahe(h(5., 14.), 101.6);
        // Rechts steht die kürzere O4–U3, in ihrer Mitte 102 m.
        nahe(h(35., 14.), 102.);
    }
    let e = lies("Hang.xml", XML, &ganz());
    assert_eq!(e.land.points.iter().filter(|n| n.code == "6").count(), 1);
    // Sechs Stücke der Bruchlinien und die längere Diagonale O2–U1.
    let kante = |a: &str, b: &str| {
        e.land.breaks.iter().any(|k| {
            let c = k.map(|i| e.land.points[i].code.as_str());
            c == [a, b] || c == [b, a]
        })
    };
    assert!(kante("6", "7") && kante("10", "11") && kante("6", "9"));
    assert!(e.land.breaks.len() < 10, "{:?}", e.land.breaks);
    let e = lies("Hang.dxf", DXF, &ganz());
    assert!(hat(&e, "1 Element ohne Höhe nicht übernommen"));
}

#[test]
fn einlesen_auf_das_grundstueck_zuschneiden() {
    // 20 × 20 m mitten im Hang. Höhen am Rand aus der Aufnahme.
    let v = grundstueck(&[[12., 4.], [28., 4.], [28., 24.], [12., 24.]]);
    for (name, daten) in [("Hang.xml", XML), ("Hang.dxf", DXF)] {
        let e = lies(name, daten, &v);
        let t = &e.land;
        nahe(t.net_area(), 320.);
        assert_eq!(t.points[0].code, "G1");
        assert_eq!(t.limits, [0, 1, 2, 3]);
        for (x, y, soll) in [
            (12., 4., 104.),
            (12., 24., 100.),
            (12., 13., 102.),
            (20., 8., 104.),
            (28., 10.5, 103.),
            (17., 18., 100.),
        ] {
            nahe(z(t, x, y), soll);
        }
        // Oberfläche über 100 m: 4 m · 4 m Höhe und 10 m Böschung, 16 m breit.
        let p = t.triangulate().unwrap();
        let volumen = p
            .iter()
            .map(|&d| {
                let [a, b, c] = t.xyz(d);
                let f = ((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])).abs() / 2.;
                f * ((a[2] + b[2] + c[2]) / 3. - 100.)
            })
            .sum::<f64>();
        nahe(volumen, 16. * (4. * 4. + 10. * 4. / 2.));
    }
    // Der Umriss reicht links 5 m über die Aufnahme hinaus.
    let v = grundstueck(&[[-5., 4.], [28., 4.], [28., 24.], [-5., 24.]]);
    fehler("Hang.xml", XML, &v, "nicht vollständig ab");
    let v = grundstueck(&[[500., 4.], [528., 4.], [528., 24.]]);
    fehler("Hang.xml", XML, &v, "liegt nicht beim Grundstück");
    // Derselbe Umriss wie die Aufnahme schneidet nichts ab.
    let v = grundstueck(&[[0., 0.], [40., 0.], [40., 30.], [0., 30.]]);
    let e = lies("Hang.xml", XML, &v);
    nahe(z(&e.land, 5., 14.), 101.6);
    assert_eq!(e.land.points.len(), 12);
}

#[test]
fn einlesen_gedrehtes_grundstueck_und_bezug() {
    // Die lokale X-Achse zeigt 30° gegen Gitterost.
    let lage = Lage {
        ursprung: [675040., 5151065.],
        drehung: 30.,
    };
    let mut v = grundstueck(&[[-6., -6.], [6., -6.], [6., 6.], [-6., 6.]]);
    v.lage = Some((lage, Some(Bezug::Utm32)));
    let e = lies("Hang.xml", XML, &v);
    nahe(e.land.net_area(), 144.);
    for (x, y) in [(0., 0.), (-6., 2.), (3.3, -4.1), (5.9, 5.9)] {
        // Im Gitter zurück: Ost 675040 liegt auf Plan-X 20, Nord auf Plan-Y 15.
        let [ost, nord] = lage.gitter(Pt::new(x, y));
        let (px, py) = (ost - 675020., 5151080. - nord);
        assert!((10. ..30.).contains(&px));
        nahe(
            z(&e.land, x, y),
            104. - 4. * ((py - 8.) / 10.).clamp(0., 1.),
        );
    }
    // Aus UTM 33 wird umgerechnet, Gauß-Boaga hat keine amtlichen Gitter.
    let v33 = XML.replace("25832", "25833");
    let mut w = grundstueck(&[[12., 4.], [28., 4.], [28., 24.]]);
    let p = umrechnen(Bezug::Utm33, Bezug::Utm32, [675020., 5151080.]).unwrap();
    w.lage = Some((
        Lage {
            ursprung: p,
            drehung: 0.,
        },
        Some(Bezug::Utm32),
    ));
    w.umriss.truncate(0);
    let e = lies("Hang.xml", &v33, &w);
    assert!(hat(&e, "nach EPSG:25832"), "{:?}", e.meldungen);
    let gb = XML.replace("25832", "3003");
    fehler(
        "Hang.xml",
        &gb,
        &grundstueck(&[[0., 0.], [1., 0.], [1., 1.]]),
        "Datumsverschiebung",
    );
    // Ohne Lage im Landessystem lässt sich nicht zuschneiden.
    let mut ohne = grundstueck(&[[12., 4.], [28., 4.], [28., 24.]]);
    ohne.lage = None;
    fehler("Hang.xml", XML, &ohne, "Lage des Grundstücks");
    // Der Nullpunkt einer früheren Datei genügt dafür.
    let vorher = lies("Hang.xml", XML, &ganz()).land;
    ohne.lage = nullpunkt(&vorher.source).map(|l| (l, None));
    ohne.umriss = [[32., -76.], [48., -76.], [48., -56.]]
        .iter()
        .enumerate()
        .map(|(i, &[x, y])| Node {
            code: format!("G{i}"),
            p: Pt::new(x, y),
            z: 0.,
        })
        .collect();
    let e = lies("Hang.xml", XML, &ohne);
    nahe(z(&e.land, 48., -67.), z(&vorher, 48., -67.));
}

#[test]
fn einlesen_raster_ausduennen() {
    // 61 × 51 Punkte sind 3.111, möglich sind rund 3.000 im Raster.
    let e = lies("Kuppe.asc", ASC, &ganz());
    let t = &e.land;
    assert!(
        hat(&e, "von 1,00 m auf 2,00 m ausgedünnt"),
        "{:?}",
        e.meldungen
    );
    nahe(t.net_area(), 3000.);
    assert!(t.points.len() < 900);
    // Auf einem erhaltenen Rasterpunkt gilt die Höhe der Datei, die Kuppe
    // liegt bei Ost 30 und Nord 25 zwischen zwei Zeilen.
    assert!((z(t, 30., -24.) - (100. + 3. + 2. * (-1f64 / 200.).exp())).abs() < 0.0006);
    // Auf 30 × 20 m passt jeder Punkt.
    let mut v = grundstueck(&[[5., -40.], [35., -40.], [35., -20.], [5., -20.]]);
    v.lage = Some((
        Lage {
            ursprung: [675000., 5151000.],
            drehung: 0.,
        },
        Some(Bezug::Utm32),
    ));
    let e = lies("Kuppe.asc", ASC, &v);
    // 31 × 21 Punkte einschließlich Rand.
    assert_eq!(e.land.points.len(), 31 * 21);
    assert!(hat(&e, "Raster mit 1,00 m Weite"));
    assert!(hat(&e, "Abweichung von den Rasterpunkten 0,00 m"));
    // Dieselben Werte als Punktliste, mit Zone vor dem Ostwert.
    let mut xyz = String::new();
    let hoch = |i: usize, j: usize| 100. + 0.1 * i as f64 + 0.02 * j as f64;
    for j in 0..21 {
        for i in 0..31 {
            xyz += &format!("32{} {} {:.3}\n", 675005 + i, 5151020 + j, hoch(i, j));
        }
    }
    let e = lies("dgm1.xyz", &xyz, &v);
    assert_eq!(e.land.points.len(), 31 * 21);
    nahe(z(&e.land, 20.5, -30.5), 100. + 0.1 * 15.5 + 0.02 * 10.5);
    let mut weit = v;
    weit.umriss[0].p.x = 4.;
    fehler("dgm1.xyz", &xyz, &weit, "nicht vollständig ab");
}

#[test]
fn einlesen_punkte_und_hoehenlinien() {
    let e = lies(
        "punkte.txt",
        "Nr Ost Nord Hoehe\n1 0 0 100\n2 20 0 102\n3 20 20 102\n4 0 20 100\n5 10 9 101\n",
        &ganz(),
    );
    assert_eq!(e.land.limits.len(), 4);
    assert_eq!(e.land.points[4].code, "5");
    nahe(z(&e.land, 5., -5.), 100.5);
    // Zwei Höhenlinien und Eckpunkte als DXF, dazu ein Text.
    let mut d = String::from("0\nSECTION\n2\nENTITIES\n");
    for [x, y, h] in [
        [0., 0., 100.],
        [20., 0., 102.],
        [20., 20., 102.],
        [0., 20., 100.],
    ] {
        d += &format!("0\nPOINT\n10\n{x}\n20\n{y}\n30\n{h}\n");
    }
    d += "0\nLWPOLYLINE\n70\n0\n38\n100.5\n10\n5\n20\n2\n10\n5\n20\n18\n";
    d += "0\nPOLYLINE\n66\n1\n70\n8\n0\nVERTEX\n10\n15\n20\n3\n30\n101.5\n0\nVERTEX\n10\n15\n20\n17\n30\n101.5\n0\nSEQEND\n";
    d += "0\nTEXT\n10\n1\n20\n1\n1\nHang\n0\nENDSEC\n0\nEOF\n";
    let e = lies("linien.dxf", &d, &ganz());
    assert_eq!((e.land.points.len(), e.land.breaks.len()), (8, 2));
    assert!(e.land.points.iter().any(|n| n.code == "H1.2"));
    nahe(z(&e.land, 10., -10.), 101.);
    assert!(hat(&e, "1 × TEXT") && hat(&e, "Ohne Einheit"));
}

#[test]
fn einlesen_weist_unklares_ab() {
    let g = ganz();
    fehler("a.xml", "<gml/>", &g, "kein LandXML");
    fehler(
        "a.xml",
        &XML.replace(
            "Metric linearUnit=\"meter\"",
            "Imperial linearUnit=\"foot\"",
        ),
        &g,
        "Fuß",
    );
    fehler(
        "a.xml",
        &XML.replace("\"meter\"", "\"millimeter\""),
        &g,
        "millimeter",
    );
    fehler(
        "a.xml",
        &XML.replace("epsgCode=\"25832\"", "epsgCode=\"31467\""),
        &g,
        "LandXML",
    );
    fehler(
        "a.xml",
        &XML.replace("<F>1 6 5</F>", "<F>1 6 99</F>"),
        &g,
        "fehlenden Punkt 99",
    );
    fehler(
        "a.xml",
        &XML.replace("<F>1 6 5</F>", "<F>1 2 7</F>"),
        &g,
        "überdecken",
    );
    fehler("a.dxf", "AutoCAD Binary DXF\r\n", &g, "Binäres DXF");
    fehler(
        "a.dxf",
        &DXF.replace("$INSUNITS\n70\n6", "$INSUNITS\n70\n2"),
        &g,
        "Einheit",
    );
    fehler(
        "a.dxf",
        "0\nSECTION\n2\nENTITIES\n0\nENDSEC\n0\nEOF\n",
        &g,
        "kein Gelände",
    );
    // Eine senkrechte Wand hat an einer Stelle zwei Höhen.
    let wand = DXF.replacen("0\nENDSEC\n0\nEOF", "0\n3DFACE\n10\n675020\n20\n5151080\n30\n90\n11\n675060\n21\n5151080\n31\n90\n12\n675060\n22\n5151080\n32\n104\n0\nENDSEC\n0\nEOF", 1);
    fehler("a.dxf", &wand, &g, "zwei Höhen übereinander");
    fehler("a.xyz", "1 2 3\n4 5 x\n", &g, "Zeile 2");
    fehler(
        "a.asc",
        "ncols 3\nnrows 2\nxllcorner 0\nyllcorner 0\ncellsize 1\n1 2 3 4\n",
        &g,
        "4 Höhen statt 6",
    );
    fehler("a.ifc", "", &g, "LandXML, DXF");
    // Zu viele freie Punkte: Zahl und Ausweg stehen in der Meldung.
    let viele = (0..4100)
        .map(|i| {
            format!(
                "{} {} {}\n",
                (i * 7919 % 4099) as f64 * 0.31,
                i as f64 * 0.17,
                i % 5
            )
        })
        .collect::<String>();
    fehler("a.xyz", &viele, &g, "möglich sind 4000");
}

#[test]
fn einlesen_grosse_aufnahme_bearbeiten() {
    // 3.600 unregelmäßige Punkte auf 180 × 180 m, dazu ein Eingriff.
    let mut text = String::new();
    for j in 0..60 {
        for i in 0..60 {
            let (dx, dy) = ((i * 37 + j * 17) % 11, (i * 13 + j * 29) % 11);
            let rand = |k: i32| k == 0 || k == 59;
            let x = 3. * i as f64 + if rand(i) { 0. } else { 0.1 * dx as f64 };
            let y = 3. * j as f64 + if rand(j) { 0. } else { 0.1 * dy as f64 };
            text += &format!(
                "{x:.2} {y:.2} {:.3}\n",
                100. + (x * 0.05).sin() * 3. + y * 0.04
            );
        }
    }
    let start = std::time::Instant::now();
    let e = lies("gross.xyz", &text, &ganz());
    assert_eq!(e.land.points.len(), 3600);
    println!("Einlesen {:?}", start.elapsed());
}

#[test]
fn einlesen_im_dialog_bis_zur_uebernahme() {
    let ordner = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("Test/LAND-02/Import");
    let mut p = Plan::new(&Default::default());
    // Erst die ganze Aufnahme.
    let mut e = dialog::Editor::start(&p.doc, &p.book);
    e.load(&ordner.join("Hang.xml"), false).unwrap();
    assert_eq!(p.book.site.land, None);
    e.apply(&mut p).unwrap();
    let hang = p.book.site.clone();
    hang.validate().unwrap();
    assert_eq!(hang.land.as_ref().unwrap().points.len(), 12);
    // Danach dasselbe Grundstück mit den Höhen einer zweiten Datei. Sie
    // enthält dieselbe Fläche, das Netz ändert sich nicht.
    let mut e = dialog::Editor::start(&p.doc, &p.book);
    assert!(e.behalten);
    e.load(&ordner.join("Hang.dxf"), false).unwrap();
    e.apply(&mut p).unwrap();
    let neu = p.book.site.land.clone().unwrap();
    nahe(neu.net_area(), 1200.);
    nahe(z(&neu, 25., -66.), 101.6);
    // Eine unlesbare Datei ändert nichts.
    let mut e = dialog::Editor::start(&p.doc, &p.book);
    let vorher = e.draft.clone();
    assert!(e.load(&ordner.join("fehlt.xml"), false).is_err());
    assert_eq!(e.draft, vorher);
    // Jede Übernahme ist ein Schritt.
    assert!(p.apply_step(false).unwrap());
    assert_eq!(p.book.site, hang);
    assert!(p.apply_step(false).unwrap());
    assert_eq!(p.book.site.land, None);
}
