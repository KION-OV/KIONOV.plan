use super::*;
use crate::app::Plan;
use eframe::egui::Context;

const GEOJSON: &str = include_str!("../../Test/ENT-02/Flurstuecke.geojson");
const DXF: &str = include_str!("../../Test/ENT-02/Flurstuecke.dxf");
const GML: &str = include_str!("../../Test/ENT-02/Flurstuecke.gml");
const OSM: &str = include_str!("../../Test/ENT-02/Umgebung.osm");
const GB: &str = include_str!("../../Test/ENT-02/Gauss-Boaga.geojson");

fn near(a: f64, b: f64, tol: f64) {
    assert!((a - b).abs() <= tol, "{a} ≠ {b} (±{tol})");
}
fn kataster(datei: &str, text: &str, gewaehlt: Option<Bezug>) -> Kataster {
    kataster_lesen(datei, text.as_bytes(), gewaehlt, None).unwrap()
}
fn grundstueck() -> Grundstueck {
    let mut g = Grundstueck::neu(Bezug::Utm32).unwrap();
    g.anwenden(Schritt::Kataster(kataster("Flurstuecke.geojson", GEOJSON, None))).unwrap();
    g
}
fn rechteck(x: f64, y: f64, w: f64, h: f64) -> Vec<Pt> {
    vec![Pt::new(x, y), Pt::new(x + w, y), Pt::new(x + w, y + h), Pt::new(x, y + h)]
}
fn fehler(m: &[Meldung], thema: Thema) -> Vec<&Meldung> {
    m.iter().filter(|x| x.stufe == Stufe::Fehler && x.thema == thema).collect()
}

// ------------------------------------------------------------- Bezug

#[test]
fn utm_trifft_meridianbogen_und_rechnet_hin_und_zurueck() {
    // Auf dem Zentralmeridian ist N = k0 · Meridianbogen. GRS80, 45°: 4 984 944,378 m.
    let a = bezug::utm(Bezug::Utm32, 9., 45.).unwrap();
    near(a.p[0], 500_000., 1e-6);
    near(a.p[1], 0.9996 * 4_984_944.378, 0.01);
    near(a.faktor, 0.9996, 1e-9);
    near(a.konvergenz, 0., 1e-9);
    // Östlich des Zentralmeridians liegt geografisch Nord links von Gitternord.
    let b = bezug::utm(Bezug::Utm32, 11.35, 46.5).unwrap();
    near(b.konvergenz, -(2.35_f64.to_radians().tan() * 46.5_f64.to_radians().sin()).atan().to_degrees(), 0.01);
    assert!(b.faktor > 0.9996 && b.faktor < 1.0001);
    for (l, br) in [(11.35, 46.5), (6.2, 44.1), (13.9, 47.8)] {
        let p = bezug::utm(Bezug::Utm32, l, br).unwrap().p;
        let q = bezug::geografisch(Bezug::Utm32, p).unwrap();
        near(q[0], l, 1e-8);
        near(q[1], br, 1e-8);
    }
}

#[test]
fn zonenwechsel_32_33_erhaelt_strecken_bis_auf_den_abbildungsfaktor() {
    let a32 = bezug::utm(Bezug::Utm32, 12.01, 46.6).unwrap();
    let b32 = bezug::utm(Bezug::Utm32, 12.02, 46.61).unwrap();
    let a33 = bezug::umrechnen(Bezug::Utm32, Bezug::Utm33, a32.p).unwrap();
    let b33 = bezug::umrechnen(Bezug::Utm32, Bezug::Utm33, b32.p).unwrap();
    let s32 = (b32.p[0] - a32.p[0]).hypot(b32.p[1] - a32.p[1]) / a32.faktor;
    let k33 = bezug::abbildung_bei(Bezug::Utm33, a33).unwrap().faktor;
    let s33 = (b33[0] - a33[0]).hypot(b33[1] - a33[1]) / k33;
    near(s32, s33, 0.02);
    let back = bezug::umrechnen(Bezug::Utm33, Bezug::Utm32, a33).unwrap();
    near(back[0], a32.p[0], 2e-3);
    near(back[1], a32.p[1], 2e-3);
}

#[test]
fn bezugstexte_werden_erkannt_und_unbekannte_abgelehnt() {
    let e = |s| Bezug::erkennen(s).unwrap();
    assert_eq!(e("EPSG:25832").bezug, Bezug::Utm32);
    assert_eq!(e("urn:ogc:def:crs:EPSG::25833").bezug, Bezug::Utm33);
    assert_eq!(e("http://www.opengis.net/def/crs/EPSG/0/3004").bezug, Bezug::GaussBoagaOst);
    assert_eq!(e("EPSG:3003").bezug, Bezug::GaussBoagaWest);
    assert!(e("urn:ogc:def:crs:EPSG::4326").breite_zuerst);
    assert!(!e("EPSG:4326").breite_zuerst);
    assert!(!e("urn:ogc:def:crs:OGC:1.3:CRS84").breite_zuerst);
    assert!(e("EPSG:6707").hinweis.unwrap().contains("RDN2008"));
    assert!(Bezug::erkennen("EPSG:31467").unwrap_err().contains("Gauß-Krüger"));
    assert!(Bezug::erkennen("Lokales Netz").is_err());
}

// ------------------------------------------------------------- Import

#[test]
fn geojson_dxf_und_gml_liefern_dasselbe_kataster_mit_innenring() {
    let mut alle = Vec::new();
    for (datei, text, wahl) in [("Flurstuecke.geojson", GEOJSON, None), ("Flurstuecke.dxf", DXF, Some(Bezug::Utm32)), ("Flurstuecke.gml", GML, None)] {
        let k = kataster(datei, text, wahl);
        assert_eq!(k.quelle.bezug, Bezug::Utm32, "{datei}");
        assert_eq!(k.quelle.pruefsumme.len(), 64);
        let mut f = k.flurstuecke.clone();
        f.sort_by(|a, b| a.kennung.cmp(&b.kennung));
        let namen: Vec<_> = f.iter().map(|x| x.kennung.as_str()).collect();
        assert_eq!(namen, ["101/1", "101/2", "101/3", "102"], "{datei}");
        let zwei = &f[1];
        assert_eq!(zwei.innen.len(), 1, "{datei}: Innenring");
        near(zwei.flaeche(), 750. - 25., 1e-6);
        near(f[0].flaeche(), 600., 1e-6);
        near(f[2].flaeche(), 25., 1e-6);
        assert!(k.quelle.meldungen.iter().any(|m| m.contains("Innenring")), "{datei}");
        alle.push(f.iter().map(|x| (x.kennung.clone(), x.flaeche(), x.innen.len())).collect::<Vec<_>>());
    }
    assert_eq!(alle[0], alle[1]);
    assert_eq!(alle[0], alle[2]);
}

#[test]
fn dxf_ohne_bezug_wird_nicht_still_angenommen_und_millimeter_werden_skaliert() {
    let e = kataster_lesen("Flurstuecke.dxf", DXF.as_bytes(), None, None).unwrap_err();
    assert!(e.contains("Bezugssystem fehlt") && e.contains("EPSG:25832"), "{e}");
    let mm = DXF
        .replace("\r\n", "\n")
        .replace("$INSUNITS\n70\n6", "$INSUNITS\n70\n4")
        .lines()
        .map(|l| l.parse::<f64>().ok().filter(|v| *v > 100_000.).map_or(l.to_owned(), |v| format!("{}", v * 1000.)))
        .collect::<Vec<_>>()
        .join("\n");
    let k = kataster("x.dxf", &mm, Some(Bezug::Utm32));
    near(k.finden("101/1").unwrap().flaeche(), 600., 1e-6);
}

#[test]
fn gml_mit_breite_vor_laenge_wird_gedreht() {
    let gml = r#"<wfs:FeatureCollection xmlns:wfs="w" xmlns:gml="g"><wfs:member><Fs gml:id="A"><label>7</label>
      <gml:Polygon srsName="urn:ogc:def:crs:EPSG::4326"><gml:exterior><gml:LinearRing>
      <gml:posList>46.5 11.35 46.5 11.3503 46.5002 11.3503 46.5002 11.35 46.5 11.35</gml:posList>
      </gml:LinearRing></gml:exterior></gml:Polygon></Fs></wfs:member></wfs:FeatureCollection>"#;
    let k = kataster_lesen("a.gml", gml.as_bytes(), None, None).unwrap();
    assert_eq!(k.quelle.bezug, Bezug::Wgs84);
    let f = k.finden("7").unwrap();
    let ziel = bezug::utm(Bezug::Utm32, 11.35, 46.5).unwrap().p;
    assert!((f.aussen[0][0] - ziel[0]).abs() < 0.01 && (f.aussen[0][1] - ziel[1]).abs() < 0.01);
    // 0,0003° Länge ≈ 23 m, 0,0002° Breite ≈ 22 m
    assert!(f.flaeche() > 450. && f.flaeche() < 560., "{}", f.flaeche());
}

// ------------------------------------------------------ Falsches Bezugssystem

#[test]
fn falsches_bezugssystem_wird_in_allen_formen_erkannt() {
    // 1. Datei nennt UTM, Werte sind Gauß-Boaga.
    let gb_werte = GEOJSON.replace("[680", "[1680");
    let e = kataster_lesen("a.geojson", gb_werte.as_bytes(), None, None).unwrap_err();
    assert!(e.starts_with("Falsches Bezugssystem") && e.contains("3003"), "{e}");
    // 2. Datei und Auswahl widersprechen sich.
    let e = kataster_lesen("a.geojson", GEOJSON.as_bytes(), Some(Bezug::Utm33), None).unwrap_err();
    assert!(e.contains("Die Datei nennt EPSG:25832"), "{e}");
    // 3. Breite und Länge vertauscht in GeoJSON (RFC 7946 verlangt Länge zuerst).
    let vertauscht = r#"{"type":"Feature","properties":{"name":"x"},"geometry":{"type":"Polygon","coordinates":[[[46.5,11.35],[46.5,11.3503],[46.5002,11.3503],[46.5,11.35]]]}}"#;
    let e = kataster_lesen("a.geojson", vertauscht.as_bytes(), None, None).unwrap_err();
    assert!(e.contains("vertauscht"), "{e}");
    // 4. Projektvermessung in anderem System.
    let g = grundstueck();
    let mut s = crate::vermessung::System::example();
    s.crs = "EPSG:25833".into();
    let m = g.pruefen(&[], Some(&s));
    assert!(fehler(&m, Thema::Bezug).iter().any(|x| x.text.contains("Projektvermessung nutzt EPSG:25833")));
    // 5. Kontext fern vom Kataster: OSM-Auszug in Zone 33 interpretiert.
    let mut g = grundstueck();
    let mut k = kontext_lesen("Umgebung.osm", OSM.as_bytes(), None, Some(Bezug::Utm32), "").unwrap();
    for l in &mut k.linien {
        for p in &mut l.punkte {
            p[0] -= 5_000.;
        }
    }
    g.anwenden(Schritt::Kontext(k)).unwrap();
    let m = g.pruefen(&[], None);
    assert!(fehler(&m, Thema::Bezug).iter().any(|x| x.text.contains("km neben dem Kataster")), "{m:?}");
    // 6. Ein Kataster in einem fremden System wird nicht gespeichert.
    let mut g = grundstueck();
    let fremd = kataster("Gauss-Boaga.geojson", GB, None);
    assert!(g.anwenden(Schritt::Kataster(fremd)).unwrap_err().contains("Falsches Bezugssystem"));
}

#[test]
fn gauss_boaga_wird_erkannt_gemeldet_und_nicht_umgerechnet() {
    let e = kataster_lesen("Gauss-Boaga.geojson", GB.as_bytes(), None, Some(Bezug::Utm32)).unwrap_err();
    assert!(e.contains("Gauß-Boaga") && e.contains("Datumsverschiebung"), "{e}");
    let k = kataster("Gauss-Boaga.geojson", GB, None);
    assert_eq!(k.quelle.bezug, Bezug::GaussBoagaWest);
    assert!(k.quelle.meldungen.iter().any(|m| m.contains("Gauß-Boaga West erkannt")));
    let mut g = Grundstueck::neu(Bezug::GaussBoagaWest).unwrap();
    g.anwenden(Schritt::Kataster(k)).unwrap();
    let m = g.pruefen(&[], None);
    assert!(m.iter().any(|x| x.stufe == Stufe::Hinweis && x.text.contains("Gauß-Boaga")));
}

// ------------------------------------------------------ Abnahme

#[test]
fn zwei_flurstuecke_waehlen_mit_kontrollstrecke_pruefen_und_lage_bearbeiten() {
    let mut g = grundstueck();
    let amtlich = g.kataster.clone();
    g.anwenden(Schritt::Waehlen(vec!["101/1".into(), "101/2".into()])).unwrap();
    assert_eq!(g.lage, Some(Lage { ursprung: [680000., 5150000.], drehung: 0. }));
    let m = g.pruefen(&[], None);
    // Vereinigung: 600 + 725 m², ein zusammenhängender Teil mit Innenring.
    assert!(m.iter().any(|x| x.thema == Thema::Auswahl && x.text.contains("1325.00 m²")), "{m:?}");
    assert!(!m.iter().any(|x| x.text.contains("getrennten Teilen")));
    assert!(m.iter().any(|x| x.thema == Thema::Innenring && x.stufe == Stufe::Hinweis && x.text.contains("101/2")));
    let u = g.umriss_lokal().unwrap();
    assert_eq!(u.len(), 1);
    assert_eq!(u[0].len(), 2, "Außenring und Innenring");

    // Kontrollstrecke entlang der Südgrenze 45 m. Grenzpunkte werden auf
    // 0,5 m gefangen. Der Abbildungsfaktor wird herausgerechnet.
    let k = bezug::abbildung_bei(Bezug::Utm32, [680022.5, 5150000.]).unwrap().faktor;
    let boden = 45. / k;
    g.anwenden(Schritt::Kontrolle(Kontrollstrecke { name: "K1".into(), von: [680000.2, 5149999.9], bis: [680045.1, 5150000.3], gemessen: boden + 0.012, toleranz: 0.02 })).unwrap();
    g.anwenden(Schritt::Kontrolle(Kontrollstrecke { name: "K2".into(), von: [680000., 5150000.], bis: [680000., 5150030.], gemessen: 30.25, toleranz: 0.02 })).unwrap();
    g.anwenden(Schritt::Kontrolle(Kontrollstrecke { name: "K3".into(), von: [679990., 5150000.], bis: [680000., 5150030.], gemessen: 30., toleranz: 0.02 })).unwrap();
    let m = g.pruefen(&[], None);
    let k1 = m.iter().find(|x| x.text.starts_with("K1:")).unwrap();
    assert_eq!(k1.stufe, Stufe::Ok, "{}", k1.text);
    assert!(k1.text.contains("+1.2 cm") || k1.text.contains("-1.2 cm"), "{}", k1.text);
    assert_eq!(m.iter().find(|x| x.text.starts_with("K2:")).unwrap().stufe, Stufe::Fehler);
    assert!(m.iter().find(|x| x.text.starts_with("K3:")).unwrap().text.contains("Kein amtlicher Grenzpunkt"));

    // Haus 30 × 10 m über beide Flurstücke, nördlich des Innenrings. Lokales Y zeigt nach Süden.
    let haus = vec![("Haus".to_owned(), rechteck(2., -28., 30., 10.))];
    let m = g.pruefen(&haus, None);
    assert!(fehler(&m, Thema::Grenze).is_empty(), "{m:?}");
    // Lage bearbeiten: 5 m nach Westen verschieben → Grenzübertritt.
    g.anwenden(Schritt::Lage(Lage { ursprung: [679995., 5150000.], drehung: 0. })).unwrap();
    let m = g.pruefen(&haus, None);
    let f = fehler(&m, Thema::Grenze);
    assert_eq!(f.len(), 1, "{m:?}");
    assert!(f[0].text.contains("Grenzübertritt") && f[0].text.contains("30.00 m²"), "{}", f[0].text);
    // Drehung um 90° um den Ursprung in der Südwestecke bringt das Haus ganz heraus.
    g.anwenden(Schritt::Lage(Lage { ursprung: [680000., 5150000.], drehung: 90. })).unwrap();
    assert_eq!(fehler(&g.pruefen(&haus, None), Thema::Grenze).len(), 1);
    // Zurück auf die erste Lage: wieder innerhalb.
    g.anwenden(Schritt::Lage(Lage { ursprung: [680000., 5150000.], drehung: 0. })).unwrap();
    assert!(fehler(&g.pruefen(&haus, None), Thema::Grenze).is_empty());
    // Ein Anbau über dem Innenring (Enklave 101/3) ist ebenfalls ein Grenzübertritt.
    let anbau = vec![("Anbau".to_owned(), rechteck(29., -16., 8., 8.))];
    let m = g.pruefen(&anbau, None);
    assert!(fehler(&m, Thema::Grenze)[0].text.contains("25.00 m²"), "{m:?}");
    // Amtliche Koordinaten bleiben bei allen Schritten unverändert.
    assert_eq!(g.kataster, amtlich);
}

#[test]
fn ueberlappende_auswahl_und_unbekannte_flurstuecke_werden_gemeldet() {
    let mut g = grundstueck();
    assert!(g.anwenden(Schritt::Waehlen(vec!["999".into()])).unwrap_err().contains("nicht enthalten"));
    g.anwenden(Schritt::Waehlen(vec!["101/1".into(), "102".into()])).unwrap();
    assert!(g.pruefen(&[], None).iter().any(|m| m.text.contains("2 getrennten Teilen")));
    // Überlappende Flurstücke im Bestand (fehlerhafter Export).
    let ueber = GEOJSON.replace("[680065,5150000],[680065,5150030],[680045,5150030],[680045,5150000]", "[680065,5150000],[680065,5150030],[680040,5150030],[680040,5150000]").replace("[[680045,5150000],[680065", "[[680040,5150000],[680065");
    let mut g = Grundstueck::neu(Bezug::Utm32).unwrap();
    g.anwenden(Schritt::Kataster(kataster("u.geojson", &ueber, None))).unwrap();
    g.anwenden(Schritt::Waehlen(vec!["101/2".into(), "102".into()])).unwrap();
    let m = g.pruefen(&[], None);
    assert!(fehler(&m, Thema::Grenze).iter().any(|x| x.text.contains("überlappen um 150.00 m²")), "{m:?}");
}

// ------------------------------------------------------ Kontext

#[test]
fn osm_auszug_ist_getrennter_kontext_mit_quelle_nord_und_massstab() {
    let mut g = grundstueck();
    let vorher = g.kataster.clone();
    let k = kontext_lesen("Umgebung.osm", OSM.as_bytes(), None, Some(g.bezug), "").unwrap();
    assert_eq!(k.art, KontextArt::Osm);
    assert!(k.quelle.hinweis.starts_with("© OpenStreetMap-Mitwirkende, ODbL"));
    assert_eq!(k.quelle.bezug, Bezug::Wgs84);
    assert!(k.quelle.meldungen.iter().any(|m| m.contains("umgerechnet")));
    assert!(k.linien.iter().any(|l| l.art == "Gebäude" && l.geschlossen));
    assert!(k.linien.iter().any(|l| l.art == "Straße" && !l.geschlossen));
    assert!(k.nord < -1.5 && k.nord > -2., "Konvergenz {}", k.nord);
    assert!(k.faktor > 0.9996 && k.faktor < 1.0001);
    assert_eq!(k.massstab, None);
    g.anwenden(Schritt::Kontext(k)).unwrap();
    // Kontext verändert keine amtliche Grenze und liegt am Kataster.
    assert_eq!(g.kataster, vorher);
    let m = g.pruefen(&[], None);
    assert!(fehler(&m, Thema::Bezug).is_empty(), "{m:?}");
    assert!(m.iter().any(|x| x.thema == Thema::Kontext && x.text.contains("nicht amtlich")));
    // OSM ist kein Kataster.
    assert!(kataster_lesen("Umgebung.osm", OSM.as_bytes(), None, None).unwrap_err().contains("GeoJSON, DXF oder GML"));
    let osm_geojson = r#"{"type":"FeatureCollection","features":[{"type":"Feature","id":"way/1","properties":{"building":"yes"},"geometry":{"type":"Polygon","coordinates":[[[11.35,46.5],[11.3501,46.5],[11.3501,46.5001],[11.35,46.5]]]}}]}"#;
    assert!(kataster_lesen("o.geojson", osm_geojson.as_bytes(), None, None).unwrap_err().contains("OpenStreetMap"));
    // Ein Plan ohne Quellenhinweis wird abgelehnt.
    let plan = r#"{"type":"Feature","properties":{},"geometry":{"type":"LineString","coordinates":[[11.35,46.5],[11.3501,46.5]]}}"#;
    assert!(kontext_lesen("p.geojson", plan.as_bytes(), None, Some(Bezug::Utm32), "").unwrap_err().contains("Quellenhinweis"));
    assert!(kontext_lesen("p.geojson", plan.as_bytes(), None, Some(Bezug::Utm32), "Gemeinde Musterdorf, Stand 2026").is_ok());
}

#[test]
fn kartenausschnitt_mit_quelle_bezug_nord_und_massstab() {
    let a = KartenAngabe { breite_px: 1000, hoehe_px: 500, massstab: 500, dpi: 254., ursprung: [680000., 5150040.], nord: 0., bezug: Bezug::Utm32, hinweis: "Synthetische Karte, CC0".into() };
    let k = karte_zuordnen("karte.png", b"png", &a, Bezug::Utm32).unwrap();
    // 1:500 bei 254 dpi ergibt 5 cm je Pixel. 1000 × 500 px = 50 × 25 m.
    near(k.meter_je_px().unwrap(), 0.05, 1e-12);
    let r = &k.linien[0].punkte;
    near(r[1][0] - r[0][0], 50., 1e-9);
    near(r[2][1] - r[1][1], -25., 1e-9);
    // Gedreht: Bild oben zeigt 90° im Uhrzeigersinn nach Gitterost.
    let k = karte_zuordnen("karte.png", b"png", &KartenAngabe { nord: 90., ..a.clone() }, Bezug::Utm32).unwrap();
    let r = &k.linien[0].punkte;
    near(r[1][0], 680000., 1e-9);
    near(r[1][1], 5150040. - 50., 1e-9);
    assert!(karte_zuordnen("karte.png", b"png", &KartenAngabe { hinweis: " ".into(), ..a.clone() }, Bezug::Utm32).unwrap_err().contains("Quellenhinweis"));
    assert!(karte_zuordnen("karte.png", b"png", &KartenAngabe { bezug: Bezug::Utm33, ..a.clone() }, Bezug::Utm32).unwrap_err().contains("Falsches Bezugssystem"));
    assert!(karte_zuordnen("karte.png", b"png", &KartenAngabe { ursprung: [11.3, 46.5], ..a.clone() }, Bezug::Utm32).unwrap_err().contains("Falsches Bezugssystem"));
    assert!(karte_zuordnen("karte.png", b"png", &KartenAngabe { massstab: 10, ..a }, Bezug::Utm32).is_err());
}

// ------------------------------------------------------ Projekt

#[test]
fn schritte_landen_als_ein_zuruecknehmbarer_projektschritt_und_ueberstehen_speichern() {
    let mut p = Plan::new(&Context::default());
    let start = p.book.clone();
    let k = kataster("Flurstuecke.gml", GML, None);
    let log = p
        .grundstueck_anwenden(Some(Bezug::Utm32), vec![Schritt::Kataster(k), Schritt::Waehlen(vec!["101/1".into(), "101/2".into()])])
        .unwrap();
    assert_eq!(log.len(), 2);
    let g = p.book.site.grundstueck.clone().unwrap();
    assert_eq!(g.auswahl, ["101/1", "101/2"]);
    // Agent und Oberfläche nutzen denselben Weg. Ein veralteter Entwurf wird abgelehnt.
    assert!(p.grundstueck_uebernehmen(None, None).is_err());
    p.grundstueck_anwenden(None, vec![Schritt::Lage(Lage { ursprung: [680001., 5150002.], drehung: 3. })]).unwrap();
    let (d, b) = crate::detail::decode(crate::detail::encode(&p.doc, &p.book).as_bytes()).unwrap();
    assert_eq!(b.site.grundstueck, p.book.site.grundstueck);
    assert_eq!(d, p.doc);
    p.history(false);
    assert_eq!(p.book.site.grundstueck, Some(g));
    p.history(false);
    assert_eq!(p.book, start);
    // Ohne Bezug kein neues Grundstück.
    assert!(p.grundstueck_anwenden(None, vec![Schritt::KatasterEntfernen]).is_err());
}

#[test]
fn lage_aus_vermessung_nur_bei_gleichem_system_und_massstab_eins() {
    let mut s = crate::vermessung::System::example();
    s.crs = "EPSG:25832".into();
    // Beispielvermessung hat einen Maßstab ≠ 1
    if !s.exact_ifc() {
        assert!(Lage::aus_vermessung(&s, Bezug::Utm32).unwrap_err().contains("Maßstab"));
    }
    s.placement.scale = 1.;
    let l = Lage::aus_vermessung(&s, Bezug::Utm32).unwrap();
    let o = s.placement.map([0.; 3]);
    assert_eq!(l.ursprung, [o[0], o[1]]);
    let p = Pt::new(3., 4.);
    let q = s.placement.map([3., 4., 0.]);
    let g = l.gitter(p);
    near(g[0], q[0], 1e-9);
    near(g[1], q[1], 1e-9);
    let back = l.lokal(g);
    near(back.x, 3., 1e-9);
    near(back.y, 4., 1e-9);
    assert!(Lage::aus_vermessung(&s, Bezug::Utm33).unwrap_err().contains("Falsches Bezugssystem"));
}
