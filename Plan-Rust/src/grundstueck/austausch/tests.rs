//! LAND-15 · Abnahme nach `Test/LAND-15/Handrechnung.md`. Die Sollwerte stehen
//! dort und wurden vor der Umsetzung festgelegt.
use super::*;
use crate::app::Plan;
use crate::grundstueck::beispiel::{grundstueck, teilen_innenring, xy};
use crate::grundstueck::umgebung::Ebenenart;
use eframe::egui::Context;
use std::collections::BTreeMap;

const NEU: [Format; 2] = [Format::Dxf, Format::Gml];

fn near(a: f64, b: f64, tol: f64) {
    assert!((a - b).abs() <= tol, "{a} ≠ {b} (±{tol})");
}
/// Sechs amtliche Flurstücke und die Teilung von 201/2.
fn entwurf() -> Grundstueck {
    let mut g = grundstueck().unwrap();
    g.anwenden(teilen_innenring()).unwrap();
    g
}
fn fehler(text: &str) -> String {
    match lesen(text.as_bytes()) {
        Ok(_) => panic!("Datei wurde angenommen"),
        Err(e) => e,
    }
}

// ------------------------------- Unabhängiger Blick in die geschriebene Datei

/// Fläche nach der Gaußschen Trapezformel, bezogen auf den ersten Punkt.
fn trapez(r: &[XY]) -> f64 {
    let o = r[0];
    let mut s = 0.;
    for i in 0..r.len() {
        let (a, b) = (r[i], r[(i + 1) % r.len()]);
        s += (a[1] - o[1] + b[1] - o[1]) * (a[0] - b[0]);
    }
    (s / 2.).abs()
}
fn paare(text: &str) -> Vec<(String, String)> {
    let z: Vec<&str> = text.split("\r\n").collect();
    z.chunks_exact(2).map(|p| (p[0].to_owned(), p[1].to_owned())).collect()
}
/// Alle Polylinien eines Layers.
fn dxf_ringe(text: &str, layer: &str) -> Vec<Vec<XY>> {
    let mut out: Vec<Vec<XY>> = Vec::new();
    let (mut linie, mut hier, mut x) = (false, false, 0.);
    for (k, v) in paare(text) {
        match k.as_str() {
            "0" => (linie, hier) = (v == "LWPOLYLINE", false),
            "8" if linie && v == layer => {
                hier = true;
                out.push(vec![]);
            }
            "10" if hier => x = v.parse().unwrap(),
            "20" if hier => out.last_mut().unwrap().push([x, v.parse().unwrap()]),
            _ => {}
        }
    }
    out
}
/// Ringe eines Objekts, der Schlusspunkt ist geprüft und entfernt.
fn gml_ringe(text: &str, art: &str, kennung: &str) -> Vec<Vec<XY>> {
    let objekt = text
        .split("<gml:featureMember>")
        .find(|t| t.starts_with(&format!("<kionov:{art} ")) && t.contains(&format!("<kionov:kennung>{kennung}</kionov:kennung>")))
        .unwrap_or_else(|| panic!("{art} {kennung} fehlt"));
    objekt
        .split("<gml:posList>")
        .skip(1)
        .map(|t| {
            let z: Vec<f64> = t.split("</gml:posList>").next().unwrap().split(' ').map(|v| v.parse().unwrap()).collect();
            let mut r: Vec<XY> = z.chunks_exact(2).map(|c| [c[0], c[1]]).collect();
            assert_eq!(r.first(), r.last());
            r.pop();
            r
        })
        .collect()
}
fn punkte_gleich(r: &[XY], soll: &[(f64, f64)]) {
    assert_eq!(r.len(), soll.len(), "{r:?}");
    for &(o, n) in soll {
        let s = xy(o, n);
        assert!(r.iter().any(|p| (p[0] - s[0]).abs() <= 1e-4 && (p[1] - s[1]).abs() <= 1e-4), "{o} / {n} fehlt in {r:?}");
    }
}

const EINS: [(f64, f64); 4] = [(0., 0.), (24., 0.), (24., 30.), (0., 26.)];
const ZWEI: [(f64, f64); 4] = [(24., 0.), (54., 0.), (54., 34.), (24., 30.)];
const LOCH: [(f64, f64); 4] = [(36., 12.), (36., 18.), (42., 18.), (42., 12.)];
const WEST: [(f64, f64); 4] = [(24., 0.), (48., 0.), (48., 33.2), (24., 30.)];
const OST: [(f64, f64); 4] = [(48., 0.), (54., 0.), (54., 34.), (48., 33.2)];

/// Vergleicht die Ringe der Datei mit der Handrechnung.
fn handrechnung(eins: &[XY], zwei: [&[XY]; 2], west: [&[XY]; 2], ost: &[XY]) {
    punkte_gleich(eins, &EINS);
    punkte_gleich(zwei[0], &ZWEI);
    punkte_gleich(zwei[1], &LOCH);
    punkte_gleich(west[0], &WEST);
    punkte_gleich(west[1], &LOCH);
    punkte_gleich(ost, &OST);
    near(trapez(eins), 672., 0.01);
    near(trapez(zwei[0]) - trapez(zwei[1]), 924., 0.01);
    near(trapez(west[0]) - trapez(west[1]), 722.4, 0.01);
    near(trapez(ost), 201.6, 0.01);
}

/// Abnahme, zweiter Teil: Die Datei ergibt genau das Ausgangsgrundstück, und
/// ein Entwurf bleibt ein Entwurf.
fn zurueck(g: &Grundstueck, format: Format) {
    let neu = lesen(g.ausgeben(format).unwrap().as_bytes()).unwrap();
    assert_eq!(&neu, g, "{format:?}");
    let k = neu.kataster.as_ref().unwrap();
    let namen: Vec<&str> = k.flurstuecke.iter().map(|f| f.kennung.as_str()).collect();
    assert_eq!(namen, ["200", "201/1", "201/2", "201/3", "202", "203"], "{format:?}");
    let stand = neu.parzellen().unwrap();
    for t in ["T West", "T Ost"] {
        let p = flurstuecke::finden(&stand, t).unwrap();
        assert!(p.entwurf && p.herkunft == ["201/2"], "{format:?}");
    }
    assert!(!flurstuecke::finden(&stand, "201/1").unwrap().entwurf);
    assert!(neu.pruefen(&[], None).iter().any(|m| m.thema == Thema::Entwurf));
}

#[test]
fn dxf_schreiben_und_zuruecklesen() {
    let g = entwurf();
    let text = g.ausgeben(Format::Dxf).unwrap();
    let ringe = |l: &str| dxf_ringe(&text, l);
    let (amtlich, innen) = (ringe("FLURSTUECK_AMTLICH"), ringe("FLURSTUECK_AMTLICH_INNENRING"));
    let (neu, neu_innen) = (ringe("FLURSTUECK_ENTWURF"), ringe("FLURSTUECK_ENTWURF_INNENRING"));
    assert_eq!((amtlich.len(), innen.len(), neu.len(), neu_innen.len()), (6, 1, 2, 1));
    // Reihenfolge wie im Kataster: 200, 201/1, 201/2 …
    handrechnung(&amtlich[1], [&amtlich[2], &innen[0]], [&neu[0], &neu_innen[0]], &neu[1]);
    assert_eq!(amtlich[2][0], [680_024., 5_150_000.]);
    zurueck(&g, Format::Dxf);
}

#[test]
fn gml_schreiben_und_zuruecklesen() {
    let g = entwurf();
    let text = g.ausgeben(Format::Gml).unwrap();
    let eins = gml_ringe(&text, "Flurstueck", "201/1");
    let zwei = gml_ringe(&text, "Flurstueck", "201/2");
    let west = gml_ringe(&text, "Flurstuecksentwurf", "T West");
    let ost = gml_ringe(&text, "Flurstuecksentwurf", "T Ost");
    assert_eq!((eins.len(), zwei.len(), west.len(), ost.len()), (1, 2, 2, 1));
    handrechnung(&eins[0], [&zwei[0], &zwei[1]], [&west[0], &west[1]], &ost[0]);
    zurueck(&g, Format::Gml);
}

/// Der gemeinsame Leseweg gilt auch für GeoJSON.
#[test]
fn geojson_liest_die_teilung_ebenso() {
    zurueck(&entwurf(), Format::GeoJson);
}

#[test]
fn angaben_stehen_lesbar_in_der_datei() {
    let g = entwurf();
    let dxf = g.ausgeben(Format::Dxf).unwrap();
    assert!(dxf.contains("$INSUNITS\r\n70\r\n6\r\n"));
    assert!(dxf.contains("Bezugssystem EPSG:25832"));
    for t in ["T West", "T Ost"] {
        // „·“ steht in DXF als Sonderzeichen.
        assert!(dxf.contains(&format!("\r\n1\r\n{t} \\U+00B7 Entwurf\r\n")), "{t}");
    }
    let p = paare(&dxf);
    let i = p.iter().position(|x| x.0 == "1000" && x.1 == "name=Linde").unwrap();
    let anfang = p[..i].iter().rposition(|x| x.0 == "0").unwrap();
    let ende = i + p[i..].iter().position(|x| x.0 == "0").unwrap();
    let linde = &p[anfang..ende];
    let da = |k: &str, v: &str| assert!(linde.iter().any(|x| x.0 == k && x.1 == v), "{k} {v}");
    for (k, v) in [("0", "POINT"), ("8", "UMGEBUNG_BAUM"), ("10", "680046"), ("20", "5150026")] {
        da(k, v);
    }
    for v in ["stand=2026-11-03", "hoehensystem=Musterh\\U+00F6he", "gelaende_m=102.3", "oben_m=114"] {
        da("1000", v);
    }

    let gml = g.ausgeben(Format::Gml).unwrap();
    let linde = gml.split("<gml:featureMember>").find(|t| t.contains("<kionov:name>Linde<")).unwrap();
    for t in ["<gml:pos>680046 5150026</gml:pos>", ">2026-11-03<", ">Musterhöhe<", "<kionov:gelaende_m>102.3<", "<kionov:oben_m>114<", "urn:ogc:def:crs:EPSG::25832"] {
        assert!(linde.contains(t), "{t}");
    }
    assert!(gml.contains("<gml:name>T West · Entwurf</gml:name>"));
    assert!(gml.contains("Entwürfe sind keine amtlichen Flurstücke"));
}

#[test]
fn dxf_ist_in_sich_stimmig() {
    let text = entwurf().ausgeben(Format::Dxf).unwrap();
    assert!(text.is_ascii() && text.ends_with("0\r\nEOF\r\n"));
    let p = paare(&text);
    assert!(p.iter().all(|x| x.0.parse::<i32>().is_ok()));
    // Eindeutige Kennungen, nur angemeldete Layer, keine zu langen Zeilen.
    let mut nummern = BTreeMap::new();
    for x in p.iter().filter(|x| x.0 == "5") {
        assert!(nummern.insert(&x.1, ()).is_none(), "{} doppelt", x.1);
    }
    let layer: Vec<&str> = p.windows(12).filter(|w| w[0].1 == "LAYER" && w[0].0 == "0").flat_map(|w| w.iter().find(|x| x.0 == "2")).map(|x| x.1.as_str()).collect();
    for x in p.iter().filter(|x| x.0 == "8") {
        assert!(layer.contains(&x.1.as_str()), "{}", x.1);
    }
    assert!(p.iter().all(|x| x.1.len() <= 255));
}

/// Der vorhandene Leser für fremde Kataster dient als zweites Programm.
#[test]
fn andere_leser_finden_die_geometrie() {
    let g = entwurf();
    let roh = einlesen::lesen(Format::Gml, &g.ausgeben(Format::Gml).unwrap()).unwrap();
    assert_eq!(roh.bezug.as_ref().map(|b| (b.bezug, b.breite_zuerst)), Some((Bezug::Utm32, false)));
    let finden = |k: &str| roh.flaechen.iter().find(|f| f.kennung == k).unwrap_or_else(|| panic!("{k} fehlt"));
    punkte_gleich(&finden("201/2").ringe[0], &ZWEI);
    punkte_gleich(&finden("201/2").ringe[1], &LOCH);
    punkte_gleich(&finden("T Ost · Entwurf").ringe[0], &OST);

    let roh = einlesen::lesen(Format::Dxf, &g.ausgeben(Format::Dxf).unwrap()).unwrap();
    // Meter ohne Umrechnung, kein erfundenes Bezugssystem.
    assert!(roh.bezug.is_none());
    assert!(roh.flaechen.iter().any(|f| (trapez(&f.ringe[0]) - 520.).abs() < 0.01));
    assert!(roh.linien.iter().any(|l| l.art == "DXF UMGEBUNG_STRASSE" && l.punkte == [xy(0., -4.), xy(54., -4.)]));
}

#[test]
fn entwurf_wird_nie_amtlich() {
    let g = entwurf();
    for f in NEU {
        let text = g.ausgeben(f).unwrap();
        let datei = format!("Austausch.{}", if f == Format::Dxf { "dxf" } else { "gml" });
        let als_kataster = |t: &str| kataster_lesen(&datei, t.as_bytes(), Some(Bezug::Utm32), None);
        assert!(als_kataster(&text).unwrap_err().contains("Entwürfe"), "{datei}");
        // Ein anderes Programm hat den Projektstand weggelassen.
        let ohne = if f == Format::Dxf {
            paare(&text).into_iter().filter(|p| p.0 != "999").map(|p| format!("{}\r\n{}\r\n", p.0, p.1)).collect::<String>()
        } else {
            let (a, b) = (text.find("<gml:metaDataProperty>").unwrap(), text.find("<gml:description>").unwrap());
            format!("{}{}", &text[..a], &text[b..])
        };
        assert!(als_kataster(&ohne).unwrap_err().contains("Entwürfe"), "{datei}");
        assert!(fehler(&ohne).contains("Projektstand"), "{datei}");
        // Nur der Status ist geändert, danach Status und Einordnung.
        let status = text.replace("status=entwurf", "status=amtlich").replace(">entwurf<", ">amtlich<");
        assert_ne!(status, text);
        assert!(fehler(&status).contains("verändert"), "{datei}");
        let beides = status.replace("FLURSTUECK_ENTWURF", "FLURSTUECK_AMTLICH").replace("Flurstuecksentwurf", "Flurstueck");
        assert_ne!(beides, status);
        assert!(lesen(beides.as_bytes()).is_err(), "{datei}");
    }
}

#[test]
fn gml_nennt_zuerst_ost_dann_nord() {
    let text = entwurf().ausgeben(Format::Gml).unwrap();
    assert!(text.contains("axisLabels=\"E N\" uomLabels=\"m m\""));
    assert!(text.contains("<gml:posList>680024 5150000 680054 5150000 "));
    assert!(text.contains("<gml:lowerCorner>679980 5149992</gml:lowerCorner><gml:upperCorner>680054 5150060</gml:upperCorner>"));
    // Vertauschte Werte und eine andere Achsenangabe werden nicht still gedreht.
    let mut vertauscht = String::new();
    for (i, t) in text.split("<gml:posList>").enumerate() {
        if i == 0 {
            vertauscht.push_str(t);
            continue;
        }
        let (z, rest) = t.split_once('<').unwrap();
        let z: Vec<&str> = z.split(' ').collect();
        let z: Vec<String> = z.chunks_exact(2).map(|c| format!("{} {}", c[1], c[0])).collect();
        vertauscht.push_str(&format!("<gml:posList>{}<{rest}", z.join(" ")));
    }
    assert!(fehler(&vertauscht).contains("Falsches Bezugssystem"));
    assert!(fehler(&text.replace("\"E N\"", "\"N E\"")).contains("Achsenfolge"));
    assert!(fehler(&text.replace(" axisLabels=\"E N\"", "")).contains("Achsenfolge"));
    assert!(fehler(&text.replace("EPSG::25832", "EPSG::25833")).contains("Falsches Bezugssystem"));
}

#[test]
fn geaenderte_dateien_werden_abgewiesen() {
    let g = entwurf();
    let dxf = g.ausgeben(Format::Dxf).unwrap();
    assert!(fehler(&dxf.replace("$INSUNITS\r\n70\r\n6", "$INSUNITS\r\n70\r\n4")).contains("Einheit"));
    // Ein amtlicher Grenzpunkt von 201/1 rückt um 1 m.
    let verschoben = dxf.replacen("10\r\n680000\r\n20\r\n5150026\r\n1001", "10\r\n680000\r\n20\r\n5150027\r\n1001", 1);
    assert_ne!(verschoben, dxf);
    assert!(fehler(&verschoben).contains("201/1"));
    let gml = g.ausgeben(Format::Gml).unwrap();
    let flaeche = gml.replace("<kionov:flaeche_m2>672<", "<kionov:flaeche_m2>675<");
    assert_ne!(flaeche, gml);
    assert!(fehler(&flaeche).contains("201/1"));
    // Der Entwurf muss Punkt für Punkt aus seinen Schritten folgen.
    let teil = gml.find("<kionov:kennung>T Ost<").unwrap();
    let entwurf = format!("{}{}", &gml[..teil], gml[teil..].replacen("680054 5150034", "680054 5150034.002", 1));
    assert_ne!(entwurf, gml);
    assert!(fehler(&entwurf).contains("T Ost"));
    // Fremde Dateien gehören in das Kataster.
    for fremd in [include_str!("../../../Test/ENT-02/Flurstuecke.dxf"), include_str!("../../../Test/ENT-02/Flurstuecke.gml")] {
        assert!(!erkannt(fremd));
        assert!(fehler(fremd).contains("als Kataster einlesen"));
    }
}

#[test]
fn sonderzeichen_und_kleinste_stellen_bleiben_erhalten() {
    let mut g = grundstueck().unwrap();
    let name = "Süd <Müller & Söhne> \"50 %\" ^ \\U+00E4 😀";
    let e = Eingriff::Teilen { parzelle: "201/2".into(), linie: vec![xy(48., -1.), xy(48., 40.)], kennungen: [name.into(), "ä".repeat(80)] };
    g.anwenden(Schritt::Flurstuecke(flurstuecke::Vorgang::Eingriff(e))).unwrap();
    let e = Eingriff::Grenzpunkt { von: xy(0., 26.), nach: [680_000.012_345_6, 5_150_026.000_123_4] };
    g.anwenden(Schritt::Flurstuecke(flurstuecke::Vorgang::Eingriff(e))).unwrap();
    // Leerzeichen am Rand und eine unbekannte Höhe.
    let ebene = " Hecke  am Müllerweg ".to_owned();
    let objekt = Objekt { name: "=+Hecke ".into(), form: Form::Linie, punkte: vec![xy(1. / 3., 2.), xy(9., 2. / 3.)], hoehen: Hoehen { oben: Some(101.1), ..Default::default() } };
    let neu = Ebene {
        name: ebene,
        art: Ebenenart::Baum,
        quelle: "Erfundene Begehung · ".repeat(11),
        stand: String::new(),
        hoehensystem: "Musterhöhe".into(),
        datei: None,
        objekte: vec![objekt],
        bild: None,
        sichtbar: false,
    };
    g.anwenden(Schritt::Umgebung(umgebung::Vorgang::Ebene(neu))).unwrap();
    for f in NEU {
        assert_eq!(lesen(g.ausgeben(f).unwrap().as_bytes()).unwrap(), g, "{f:?}");
    }
}

/// Gauß-Boaga behält sein System und die Achsnamen X und Y.
#[test]
fn gauss_boaga_bleibt_im_eigenen_system() {
    let datei = include_str!("../../../Test/ENT-02/Gauss-Boaga.geojson");
    let k = kataster_lesen("Gauss-Boaga.geojson", datei.as_bytes(), None, None).unwrap();
    let mut g = Grundstueck::neu(k.bezug).unwrap();
    g.anwenden(Schritt::Kataster(k)).unwrap();
    let gml = g.ausgeben(Format::Gml).unwrap();
    assert!(gml.contains("EPSG::3003") && gml.contains("axisLabels=\"X Y\""));
    for f in NEU {
        assert_eq!(lesen(g.ausgeben(f).unwrap().as_bytes()).unwrap(), g);
    }
}

#[test]
fn umfang_nennt_was_fehlt() {
    let mut p = Box::new(Plan::new(&Context::default()));
    p.konto.ohne_ki();
    p.doc = Default::default();
    p.book = Default::default();
    p.grundstueck_beispiel().unwrap();
    let mut g = p.book.site.grundstueck.as_deref().cloned().unwrap();
    g.anwenden(teilen_innenring()).unwrap();
    g.ebenen[0].stand.clear();
    let stand = g.parzellen().unwrap();
    for f in [Format::GeoJson, Format::Dxf, Format::Gml] {
        let u = g.umfang(f, &stand);
        assert!(u.enthalten.starts_with("6 amtliche Flurstücke, 2 Entwürfe und 6 Objekte in 5 Ebenen. EPSG:25832"), "{}", u.enthalten);
        assert_eq!(u.fehlt, ["10 Auflagen"]);
        assert_eq!(u.offen, ["Stand des Katasters", "Stand der Ebene Straßen"]);
        assert!(u.eingeschraenkt.iter().any(|t| t.contains("Entwurfsschritte")));
        // Der Austausch enthält die Auflagen tatsächlich nicht.
        assert!(!g.ausgeben(f).unwrap().contains("Wegerecht"));
    }
    assert!(g.umfang(Format::Dxf, &stand).eingeschraenkt.iter().any(|t| t.contains("Bezugssystem")));
    assert!(g.umfang(Format::Gml, &stand).eingeschraenkt.iter().any(|t| t.contains("kein amtliches Katasterformat")));
    assert!(Grundstueck::neu(Bezug::Utm32).unwrap().ausgeben(Format::Dxf).is_err());
    assert!(g.ausgeben(Format::Osm).is_err());
}

#[test]
fn einlesen_ist_ein_schritt_mit_speichern_und_ruecknahme() {
    let g = entwurf();
    for f in NEU {
        let datei = g.ausgeben(f).unwrap();
        let mut p = Box::new(Plan::new(&Context::default()));
        p.entry.open = false;
        p.konto.ohne_ki();
        p.doc = Default::default();
        p.book = Default::default();
        let schritte = p.back.len();
        let neu = lesen(datei.as_bytes()).unwrap();
        p.grundstueck_anwenden(Some(neu.bezug), vec![Schritt::Einlesen(Box::new(neu))]).unwrap();
        assert_eq!(p.back.len(), schritte + 1);
        assert_eq!(p.book.site.grundstueck.as_deref(), Some(&g));
        // Der KI-Agent sieht den Entwurf ebenfalls als Entwurf.
        let auszug = (fachauftrag::FLURSTUECKE.auszug)(&p).unwrap().to_string();
        assert!(auszug.contains("entwurf_aus"));

        let text = serde_json::to_string(&p.book).unwrap();
        let book: crate::detail::Book = serde_json::from_str(&text).unwrap();
        assert_eq!(book.site.grundstueck.as_deref(), Some(&g));
        p.history(false);
        assert!(p.book.site.grundstueck.is_none());
    }
}

/// Auflagen des Projekts bleiben, eigene Entwürfe werden nicht überschrieben.
#[test]
fn einlesen_schuetzt_das_vorhandene_projekt() {
    let mut p = Box::new(Plan::new(&Context::default()));
    p.konto.ohne_ki();
    p.doc = Default::default();
    p.book = Default::default();
    p.grundstueck_beispiel().unwrap();
    let vorher = p.book.site.grundstueck.as_deref().cloned().unwrap();
    for f in NEU {
        let neu = lesen(entwurf().ausgeben(f).unwrap().as_bytes()).unwrap();
        let mut g = vorher.clone();
        g.anwenden(Schritt::Einlesen(Box::new(neu.clone()))).unwrap();
        assert_eq!((&g.auflagen, &g.kataster), (&vorher.auflagen, &vorher.kataster));
        assert_eq!(g.entwurf, neu.entwurf);
        let mut eigen = vorher.clone();
        eigen.anwenden(crate::grundstueck::beispiel::verbinden()).unwrap();
        let stand = eigen.clone();
        assert!(eigen.anwenden(Schritt::Einlesen(Box::new(neu))).unwrap_err().contains("eigene Entwürfe"));
        assert_eq!(eigen, stand);
    }
}
