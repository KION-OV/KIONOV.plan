//! LAND-12 · Abnahme nach `Test/LAND-12/Handrechnung.md`. Die Sollwerte stehen
//! dort und wurden vor dem ersten Lauf festgelegt. Dateien liest hier eigener
//! Code, damit Schreiben und Prüfen nicht denselben Fehler teilen.
use super::beispiel::{projekt, veraltet, STAND};
use super::*;
use crate::agent::fachauftraege::probe::{ablauf, Fall};
use crate::gelaende::erdarbeit::hanghaus::formen::lageplan::hanghaus;
use crate::grundstueck::Grundstueck;
use crate::kern::{Item, Kind};
use eframe::egui::Context;
use serde_json::json;
use std::collections::HashMap;

/// Die Handrechnung nennt vier Nachkommastellen.
const RUNDUNG: f64 = 0.000_11;

#[track_caller]
fn nahe(a: f64, b: f64, tol: f64) {
    assert!((a - b).abs() <= tol, "{a} ≠ {b} (±{tol})");
}
fn text(a: Ausgabe, d: &Doc, b: &Book) -> String {
    String::from_utf8(a.schreiben(d, b).unwrap()).unwrap()
}
/// Punkte der Punktliste ohne den Leser des Programms.
fn liste(csv: &str) -> HashMap<String, (f64, f64, Option<f64>)> {
    csv.lines()
        .filter(|z| !z.starts_with('#'))
        .skip(1)
        .map(|z| {
            let f: Vec<&str> = z.split(';').collect();
            assert_eq!(f.len(), 7, "{z}");
            (f[0].to_owned(), (f[1].parse().unwrap(), f[2].parse().unwrap(), f[3].parse().ok()))
        })
        .collect()
}
/// Werte aller Elemente `<name …>Inhalt</name>` mit ihrem Attribut.
fn elemente<'a>(xml: &'a str, name: &str, attribut: &str) -> Vec<(&'a str, Vec<f64>)> {
    xml.split(&format!("<{name} "))
        .skip(1)
        .map(|t| {
            let (kopf, rest) = t.split_once('>').unwrap();
            let inhalt = rest.split_once('<').unwrap().0;
            let a = kopf.split_once(&format!("{attribut}=\"")).unwrap().1.split_once('"').unwrap().0;
            (a, inhalt.split_whitespace().map(|v| v.parse().unwrap()).collect())
        })
        .collect()
}
/// Dreiecke einer Fläche der LandXML-Datei als Ost, Nord, Höhe.
fn flaeche(xml: &str, name: &str) -> Vec<[[f64; 3]; 3]> {
    let teil = xml.split_once(&format!("<Surface name=\"{name}\"")).unwrap().1.split_once("</Surface>").unwrap().0;
    let p: HashMap<&str, [f64; 3]> = elemente(teil, "P", "id").into_iter().map(|(i, v)| (i, [v[1], v[0], v[2]])).collect();
    teil.split("<F>")
        .skip(1)
        .map(|t| {
            let ids: Vec<&str> = t.split_once('<').unwrap().0.split_whitespace().collect();
            [p[ids[0]], p[ids[1]], p[ids[2]]]
        })
        .collect()
}
/// Doppelte Fläche mit Vorzeichen, positiv gegen den Uhrzeigersinn.
fn doppelt([a, b, c]: [[f64; 3]; 3]) -> f64 {
    (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1])
}
/// Rauminhalt aller Prismen über einer festen Höhe.
fn prismen(f: &[[[f64; 3]; 3]], unten: f64) -> f64 {
    f.iter().map(|d| doppelt(*d) / 2. * ((d[0][2] + d[1][2] + d[2][2]) / 3. - unten)).sum()
}
fn plan(d: Doc, b: Book) -> Box<Plan> {
    let mut p = Box::new(Plan::new(&Context::default()));
    p.entry.open = false;
    p.konto.ohne_ki();
    p.doc = d;
    p.book = b;
    p
}

/// Sollwerte aus Abschnitt 2: Punkt, Ost, Nord, Höhe.
const SOLL: [(&str, f64, f64, Option<f64>); 18] = [
    ("G1.1", 599_999.7541, 5_200_000.0659, Some(640.)),
    ("G1.2", 600_006.9941, 5_200_004.2459, Some(640.)),
    ("G1.3", 600_007.9941, 5_200_002.5138, Some(640.)),
    ("G1.4", 600_014.9223, 5_200_006.5138, Some(640.)),
    ("G1.5", 600_018.1023, 5_200_001.0059, Some(640.)),
    ("G1.6", 600_003.9341, 5_199_992.8259, Some(640.)),
    ("G2.1", 599_992.7739, 5_199_998.2760, Some(640.)),
    ("G2.2", 599_996.4458, 5_200_000.3960, Some(640.)),
    ("G2.3", 599_999.5658, 5_199_994.9920, Some(640.)),
    ("G2.4", 599_995.8939, 5_199_992.8720, Some(640.)),
    ("W1.1", 599_990.6699, 5_200_006.1603, Some(640.95)),
    ("W1.1L", 599_992.4019, 5_200_007.1603, Some(640.97)),
    ("W1.1R", 599_988.9378, 5_200_005.1603, Some(640.93)),
    ("W1.E", 599_994.6699, 5_199_999.2321, Some(639.96)),
    ("AL-01.1", 600_005.9321, 5_199_993.7254, Some(637.9)),
    ("AL-01.2", 600_010.7321, 5_199_985.4115, Some(637.7)),
    ("AL-02.1", 0., 0., None),
    ("AL-02.2", 0., 0., None),
];
/// Der letzte Achspunkt der Zufahrt trägt die höchste Nummer.
fn nummer(n: &str, l: &Lagebild) -> String {
    match n {
        "W1.E" => format!("W1.{}", l.wege[0].querschnitte.len()),
        n => n.to_owned(),
    }
}

#[test]
fn absteckpunkte_in_liste_landxml_und_dxf_stimmen_mit_der_handrechnung() {
    let (d, b) = projekt(0).unwrap();
    let l = lagebild(&d, &b).unwrap();
    let csv = liste(&text(Ausgabe::Punktliste, &d, &b));
    let xml = text(Ausgabe::LandXml, &d, &b);
    let xml: HashMap<&str, Vec<f64>> = elemente(&xml, "CgPoint", "name").into_iter().collect();
    // DXF: jeder POINT steht vor seiner Nummer.
    let dxf = text(Ausgabe::Dxf, &d, &b);
    let zeilen: Vec<&str> = dxf.lines().map(str::trim).collect();
    let paare: Vec<(&str, &str)> = zeilen.chunks(2).map(|z| (z[0], z[1])).collect();
    let mut punkte: HashMap<String, [f64; 3]> = HashMap::new();
    let mut zuletzt = None;
    for (i, p) in paare.iter().enumerate() {
        let hol = |k: &str| paare[i + 1..].iter().find(|q| q.0 == k).unwrap().1;
        if *p == ("0", "POINT") {
            zuletzt = Some(["10", "20", "30"].map(|k| hol(k).parse::<f64>().unwrap()));
        } else if let (("0", "TEXT"), Some(q)) = (p, zuletzt) {
            if hol("8") == "ABSTECKPUNKT_NUMMER" {
                punkte.insert(hol("1").split_whitespace().next().unwrap().to_owned(), q);
            }
        }
    }
    assert_eq!((csv.len(), xml.len(), punkte.len()), (l.punkte.len(), l.punkte.len(), l.punkte.len()));
    for (n, ost, nord, hoehe) in SOLL {
        let n = nummer(n, &l);
        let (e, no, h) = csv[&n];
        let x = &xml[n.as_str()];
        let q = punkte[&n];
        assert_eq!((h.is_some(), x.len()), (hoehe.is_some(), if hoehe.is_some() { 3 } else { 2 }), "{n}");
        let Some(z) = hoehe else { continue };
        for (ist, soll) in [(e, ost), (no, nord), (h.unwrap(), z), (x[1], ost), (x[0], nord), (x[2], z), (q[0], ost), (q[1], nord), (q[2], z)] {
            nahe(ist, soll, RUNDUNG);
        }
    }
    // Ohne Höhe steht „offen“ da und nicht 0.
    let offen = l.punkte.iter().filter(|p| p.nummer.starts_with("AL-02")).collect::<Vec<_>>();
    assert!(offen.len() == 2 && offen.iter().all(|p| p.hoehe.is_none() && p.bezug == "offen"));
    assert!(l.offen.iter().any(|t| t == "2 Absteckpunkte haben keine Höhe."), "{:?}", l.offen);
    let gefaelle = l.wege[0].gradiente.last().unwrap()[1] - l.wege[0].gradiente[0][1];
    nahe(gefaelle / 8. * 100., -12.375, 1e-6);
}

/// Löst die Lage eines IFC-Punkts über Platzierung und Kartenbezug auf.
#[test]
fn ifc_punkte_liegen_im_gitter_an_derselben_stelle() {
    let (d, b) = projekt(0).unwrap();
    let l = lagebild(&d, &b).unwrap();
    let ifc = text(Ausgabe::Ifc, &d, &b);
    let zeilen: HashMap<&str, &str> = ifc.lines().filter_map(|z| z.strip_prefix('#')?.split_once('=')).collect();
    let felder = |t: &str| -> Vec<String> {
        let innen = t.split_once('(').unwrap().1.trim_end_matches(';');
        innen[..innen.len() - 1].split(',').map(|f| f.trim_matches(['(', ')']).to_owned()).collect()
    };
    let hol = |r: &str| zeilen[r.trim_start_matches('#')];
    // Summe aller Verschiebungen bis zum Ursprung, ohne Drehungen.
    let ort = |platz: &str| {
        let mut summe = [0.; 3];
        let mut p = platz.to_owned();
        while p.starts_with('#') {
            let f = felder(hol(&p));
            let achse = felder(hol(&f[1]));
            let q = felder(hol(&achse[0]));
            for i in 0..3 {
                summe[i] += q[i].parse::<f64>().unwrap();
            }
            p = f[0].clone();
        }
        summe
    };
    let karte = zeilen.values().find(|z| z.starts_with("IFCMAPCONVERSION(")).expect("Kartenbezug");
    let k: Vec<f64> = felder(karte)[2..7].iter().map(|v| v.parse().unwrap()).collect();
    let mut da = HashMap::new();
    for z in zeilen.values().filter(|z| z.starts_with("IFCANNOTATION(")) {
        let f = felder(z);
        let [x, y, h] = ort(&f[5]);
        da.insert(f[2].trim_matches('\'').to_owned(), [k[0] + x * k[3] - y * k[4], k[1] + x * k[4] + y * k[3], k[2] + h]);
    }
    let mit = l.punkte.iter().filter(|p| p.hoehe.is_some()).count();
    assert_eq!(da.len(), mit);
    for (n, ost, nord, hoehe) in SOLL {
        let n = nummer(n, &l);
        let Some(z) = hoehe else {
            assert!(!da.contains_key(&n));
            continue;
        };
        for (ist, soll) in da[&n].into_iter().zip([ost, nord, z]) {
            nahe(ist, soll, RUNDUNG);
        }
    }
    // Gelände, zwei Leitungen, nur eingestufte Klassen und eine lesbare Datei.
    assert_eq!(ifc.matches(".TERRAIN.").count(), 1);
    crate::ifc_check::read(ifc.as_bytes()).unwrap();
    for klasse in crate::ifc_schema::austausch::Austausch::lesen(ifc.as_bytes()).klassen.keys() {
        assert!(crate::ifc_schema::tabelle::zeile(klasse).is_some(), "{klasse}");
    }
}

#[test]
fn punktliste_kommt_ohne_abweichung_zurueck() {
    let (d, b) = projekt(0).unwrap();
    let l = lagebild(&d, &b).unwrap();
    let m = absteckung::lesen(&text(Ausgabe::Punktliste, &d, &b)).unwrap();
    assert_eq!((m.lagebezug.as_deref(), m.hoehenbezug.as_deref()), (Some("EPSG:25832"), Some("Übungsbezug H1")));
    let v = absteckung::vergleichen(&l, &m, None).unwrap();
    assert!(v.fehlt.is_empty() && v.unbekannt.is_empty() && v.hinweise.is_empty(), "{v:?}");
    assert_eq!(v.zeilen.len(), l.punkte.len());
    // Die Liste rundet auf 0,1 mm, also höchstens 0,05 mm je Achse.
    for z in &v.zeilen {
        assert!(z.lage <= 0.075 && z.hoehe.is_none_or(|h| h.abs() <= 0.051) && z.eingehalten.is_none(), "{z:?}");
    }
}

#[test]
fn rueckmessung_nennt_abweichung_und_nur_eine_eingegebene_toleranz() {
    let (d, b) = projekt(0).unwrap();
    let l = lagebild(&d, &b).unwrap();
    let p = l.punkte.iter().find(|p| p.nummer == "G1.1").unwrap();
    let [e, n] = l.rahmen.gitter(p.ort);
    let zeile = |kopf: &str, a: f64, c: f64| format!("{kopf}\nG1.1;{a:.6};{c:.6};640,005\nX9;{e};{n};\n");
    let m = absteckung::lesen(&zeile("Punkt;Ost;Nord;Höhe", e + 0.012, n - 0.009)).unwrap();
    for (toleranz, urteil) in [(None, None), (Some(20.), Some(true)), (Some(10.), Some(false))] {
        let v = absteckung::vergleichen(&l, &m, toleranz).unwrap();
        let z = &v.zeilen[0];
        nahe(z.lage, 15., 0.01);
        nahe(z.hoehe.unwrap(), 5., 0.01);
        assert_eq!((v.zeilen.len(), z.eingehalten, v.unbekannt.as_slice()), (1, urteil, &["X9".to_owned()][..]));
        assert_eq!(v.fehlt.len(), l.punkte.len() - 1);
        assert_eq!(v.hinweise.len(), 2, "Lage- und Höhenbezug fehlen in der Liste");
    }
    assert!(absteckung::vergleichen(&l, &m, Some(0.)).is_err());
    // Nord vor Ost mit Titelzeile ist eindeutig, X und Y sind es nicht.
    let m = absteckung::lesen(&zeile("Punkt;Nord;Ost;Höhe", n, e)).unwrap();
    nahe(absteckung::vergleichen(&l, &m, None).unwrap().zeilen[0].lage, 0., 0.01);
    assert!(absteckung::lesen(&zeile("Punkt;X;Y;Z", e, n)).is_err());
    // Vertauschte Spalten ohne Titelzeile fallen am Plan auf.
    let m = absteckung::lesen(&format!("G1.1 {n} {e} 640")).unwrap();
    assert!(absteckung::vergleichen(&l, &m, None).unwrap_err().contains("vertauscht"));
    // Ein anderer Lagebezug wird nicht verglichen.
    let m = absteckung::lesen(&format!("# Lagebezug;EPSG:25833\nG1.1;{e};{n};640")).unwrap();
    assert!(absteckung::vergleichen(&l, &m, None).unwrap_err().contains("EPSG:25833"));
    for falsch in ["", "Punkt;Ost;Nord\n", "A;1;2;3\na;1;2;3", "A;1;zwei;3\nB;x;2;3", "A;1;2;hoch"] {
        assert!(absteckung::lesen(falsch).is_err(), "{falsch}");
    }
}

#[test]
fn versprung_der_wanddicke_ergibt_zwei_ecken() {
    let ecken = [[0., 0.], [6., 0.], [10., 0.], [10., 5.], [0., 5.]];
    let dick = [0.36, 0.30, 0.36, 0.36, 0.36];
    let items = (0..5)
        .map(|i| {
            let [a, b] = [ecken[i], ecken[(i + 1) % 5]].map(|p| Pt::new(p[0], p[1]));
            Item { id: i as u32 + 1, kind: Kind::Wall, a, b, thick: dick[i], height: 2.5, ..Default::default() }
        })
        .collect();
    let ring = lagebild::aussenseite(&Doc { items }).unwrap();
    assert_eq!(ring.len(), 6, "{ring:?}");
    for (x, y) in [(-0.18, -0.18), (6., -0.18), (6., -0.15), (10.18, -0.15), (10.18, 5.18), (-0.18, 5.18)] {
        assert!(ring.iter().any(|p| p.dist(Pt::new(x, y)) < 1e-9), "{x}/{y} fehlt in {ring:?}");
    }
}

#[test]
fn gelaendeschnitte_haben_die_flaechen_der_handrechnung() {
    let (d, b) = projekt(0).unwrap();
    let v = Vorgang::SchnittSetzen { name: "C-C".into(), von: [6., 0.], bis: [6., 11.5] };
    let mut b = b;
    b.site.lageplan = b.site.lageplan.anwenden(&d, &b, &v, "2026-12-29").unwrap().0;
    let l = lagebild(&d, &b).unwrap();
    let s = |n: &str| l.schnitte.iter().find(|s| s.name == n).unwrap();
    let q = s("B-B");
    assert!(!q.luecken);
    nahe(q.laenge(), 30., 1e-6);
    nahe(q.von.y, 4., 1e-9);
    // Station 0 liegt bei x = −10.
    for (x, alt, neu) in [(-10., 639.64, 639.64), (-7., 639.67, 639.96), (0., 639.74, 639.56), (10.1, 639.841, 639.56), (16.5, 639.905, 639.96)] {
        nahe(schnitt::hoehe(&q.bestand, x + 10.).unwrap(), alt, 1e-6);
        nahe(schnitt::hoehe(q.planung.as_ref().unwrap(), x + 10.).unwrap(), neu, 1e-6);
    }
    let [ab, auf] = q.flaechen.unwrap();
    nahe(ab, 2.637_957, 1e-5);
    nahe(auf, 2.202_957, 1e-5);
    let [ab, auf] = s("C-C").flaechen.unwrap();
    nahe(ab, 5.79375, 1e-6);
    nahe(auf, 0., 1e-6);
    // Der Schnitt trifft Garage und Haus, C-C kreuzt keine Leitung.
    assert_eq!(q.gebaeude.iter().map(|g| g.1.as_str()).collect::<Vec<_>>(), ["G2", "G1"]);
    assert!(s("C-C").querungen.is_empty());
}

#[test]
fn differenz_zweier_netze_ist_exakt() {
    let netz = |z: [f64; 4]| Netz {
        punkte: [[0., 0.], [10., 0.], [10., 10.], [0., 10.]].iter().zip(z).map(|(p, z)| [p[0], p[1], z]).collect(),
        dreiecke: vec![[0, 1, 2], [0, 2, 3]],
    };
    let u = netz([100.; 4]).unterschied(&netz([99.9, 100.1, 100.1, 99.9])).unwrap();
    nahe(u.abtrag, 2.5, 1e-6);
    nahe(u.auftrag, 2.5, 1e-6);
    assert!(!u.teilweise);
    nahe(netz([1., 2., 2., 1.]).hoehe(Pt::new(2.5, 7.)).unwrap(), 1.25, 1e-12);
    assert!(netz([1.; 4]).hoehe(Pt::new(11., 5.)).is_none());
}

/// Abnahme: Nach einer Geländeänderung gilt der alte Plan als veraltet.
#[test]
fn angehobenes_gelaende_macht_den_stand_veraltet_und_belegt_die_mengen() {
    let (d0, b0) = projekt(0).unwrap();
    let v = Vorgang::StandFesthalten { name: STAND.into() };
    let mut fest = b0.clone();
    fest.site.lageplan = b0.site.lageplan.anwenden(&d0, &b0, &v, "2026-12-29").unwrap().0;
    let l0 = lagebild(&d0, &fest).unwrap();
    let a = stand::vergleichen(&fest.site.lageplan.staende[0], &l0).unwrap();
    assert!(a.gilt() && a.punkte.is_empty() && a.mengen.is_empty(), "{a:?}");
    assert_eq!(a.text(), "Aktuell");

    let (d, b) = veraltet().unwrap();
    let l = lagebild(&d, &b).unwrap();
    let a = stand::vergleichen(&b.site.lageplan.staende[0], &l).unwrap();
    assert!(!a.gilt() && a.geaendert.contains(&stand::GELAENDE), "{}", a.text());
    assert!(a.text().starts_with("Veraltet"));
    let g = a.gelaende.unwrap();
    assert!(!g.teilweise);
    nahe(g.abtrag, 0., 1e-6);
    assert!((53.60..=55.46).contains(&g.auftrag), "{}", g.auftrag);
    // Dieselbe Menge aus den Dreiecken beider LandXML-Dateien.
    let [alt, neu] = [(&d0, &b0), (&d, &b)].map(|(d, b)| flaeche(&text(Ausgabe::LandXml, d, b), "Planung"));
    nahe(prismen(&neu, 600.) - prismen(&alt, 600.), g.auftrag, 0.02);

    // Gebäudeecken steigen um 10 cm und bleiben in der Lage.
    let bewegt: BTreeMap<_, _> = a.punkte.iter().cloned().collect();
    for i in 1..=6 {
        let stand::Punktaenderung::Bewegt { lage, hoehe } = &bewegt[&format!("G1.{i}")] else { panic!("G1.{i}") };
        nahe(*lage, 0., 1e-6);
        nahe(hoehe.unwrap(), 0.1, 1e-6);
    }
    let gleich = ["W1.1", "W1.1L", "W1.1R", "AL-01.1"];
    assert!(gleich.iter().all(|n| !bewegt.contains_key(*n)), "{bewegt:?}");
    let tor = l.wege[0].querschnitte.last().unwrap();
    nahe(tor.achse[2], 640.06, 1e-6);
    nahe(l.wege[0].querschnitte[0].achse[2], 640.95, 1e-6);
    // Die Mengenänderung im Modell folgt aus beiden Bilanzen.
    let m = a.mengen.iter().find(|m| m.name == "Geländeauftrag").unwrap();
    assert!(m.differenz().unwrap() > 0.);
    // Der alte Stand bleibt unverändert und lässt sich nicht überschreiben.
    assert!(b.site.lageplan.anwenden(&d, &b, &v, "2026-12-30").unwrap_err().contains("schon vergeben"));
}

#[test]
fn landxml_kommt_als_gelaende_im_selben_bezug_zurueck() {
    let (d, b) = projekt(0).unwrap();
    let l = lagebild(&d, &b).unwrap();
    let xml = text(Ausgabe::LandXml, &d, &b);
    for (name, netz) in [("Planung", &l.planung), ("Bestand", &l.bestand)] {
        let f = flaeche(&xml, name);
        let netz = netz.as_ref().unwrap();
        assert_eq!(f.len(), netz.dreiecke.len());
        assert!(f.iter().all(|d| doppelt(*d) > 0.), "{name} läuft im Uhrzeigersinn");
        nahe(f.iter().map(|d| doppelt(*d) / 2.).sum(), 900., 0.01);
    }
    // Der vorhandene Leser aus LAND-02 nimmt die erste Fläche, die Planung.
    let (dreiecke, bezug) = crate::gelaende::einlesen_probe("xml", &xml).unwrap();
    assert_eq!((dreiecke.len(), bezug.unwrap().epsg()), (l.planung.as_ref().unwrap().dreiecke.len(), 25832));
    for t in &dreiecke {
        for p in t {
            // Die Datei rundet auf 0,1 mm. Jede Ecke trifft daher einen Netzpunkt.
            let q = l.rahmen.lokal([p[0], p[1]]);
            let netz = &l.planung.as_ref().unwrap().punkte;
            let trifft = netz.iter().any(|n| q.dist(Pt::new(n[0], n[1])) < 0.00015 && (n[2] - p[2]).abs() < 0.0001);
            assert!(trifft, "Kein Netzpunkt bei {p:?}");
        }
    }
    // Eine Achse je Weg mit Länge und Höhen an den Enden.
    assert_eq!(xml.matches("<Alignment ").count(), 2);
    assert!(xml.contains("<Alignment name=\"Zufahrt Garage\"") && xml.contains("length=\"8.0000\""));
    assert!(xml.contains("<PVI>0.0000 640.9500</PVI>") && xml.contains("<PVI>8.0000 639.9600</PVI>"));
    assert!(xml.contains("epsgCode=\"25832\"") && xml.contains("verticalDatum=\"Übungsbezug H1\""));
    // Das DXF trägt dasselbe Netz genau einmal.
    let (dreiecke, _) = crate::gelaende::einlesen_probe("dxf", &text(Ausgabe::Dxf, &d, &b)).unwrap();
    assert_eq!(dreiecke.len(), l.planung.as_ref().unwrap().dreiecke.len());
}

#[test]
fn jede_ausgabe_nennt_ihren_umfang_und_laesst_sich_schreiben() {
    let (d, b) = projekt(0).unwrap();
    let l = lagebild(&d, &b).unwrap();
    for a in Ausgabe::ALLE {
        let u = a.umfang(&l);
        assert!(!u.enthalten.is_empty() && !u.fehlt.is_empty() && !u.hinweise.is_empty(), "{}", a.name());
        assert_eq!(u.offen, l.offen);
        assert!(a.schreiben(&d, &b).unwrap().len() > 500, "{}", a.name());
    }
    assert!(text(Ausgabe::Dxf, &d, &b).is_ascii());
    let pdf = Ausgabe::Pdf.schreiben(&d, &b).unwrap();
    let kopf = String::from_utf8_lossy(&pdf[..400]).into_owned();
    // Außenanlagen, Absteckplan, A-A, B-B und zwei Längsprofile.
    assert!(kopf.starts_with("%PDF-") && kopf.contains("/Count 6"), "{kopf}");
    // Alle Dateien nennen denselben Stand.
    let kurz = stand::kurz(&l);
    for a in [Ausgabe::Punktliste, Ausgabe::LandXml, Ausgabe::Dxf] {
        assert!(text(a, &d, &b).contains(&kurz), "{}", a.name());
    }
}

#[test]
fn planbuch_bietet_die_neuen_blaetter_nur_mit_gelaende_an() {
    let (d, b) = projekt(0).unwrap();
    let leer = Book::default();
    for (art, n) in [(&blatt::AUSSENANLAGEN, 1), (&blatt::ABSTECKPLAN, 1), (&blatt::GELAENDESCHNITT, 4)] {
        assert!((art.angebot)(&d, &leer).is_empty());
        let angebot = (art.angebot)(&d, &b);
        assert_eq!(angebot.len(), n, "{}", art.name);
        for a in angebot {
            assert!(art.massstaebe.contains(&a.massstab));
            let v = crate::planbuch::blattarten::Vorlage { doc: &d, book: &b, objekt: &a.objekt, massstab: a.massstab, meta: &b.meta, zahlen: 0 };
            let z = (art.zeichnen)(&v).unwrap();
            assert!(!z.bild.marks.is_empty(), "{} {}", art.name, a.objekt);
            let r = z.bild.bounds();
            assert!(r.is_finite() && r.width() < 2000. && r.height() < 2000., "{r:?}");
        }
    }
}

#[test]
fn ohne_bezug_bleibt_die_liste_lokal_und_ein_widerspruch_sperrt() {
    let (d, mut b) = projekt(0).unwrap();
    b.coordinates = None;
    let l = lagebild(&d, &b).unwrap();
    assert!(l.rahmen.lokal && l.rahmen.epsg.is_none());
    assert!(l.offen.iter().any(|t| t.starts_with("Kein Lagebezug")));
    let csv = text(Ausgabe::Punktliste, &d, &b);
    assert!(csv.contains("# Lagebezug;Lokale Koordinaten"));
    // Nord zeigt auch lokal nach oben.
    let (e, n, _) = liste(&csv)["G1.5"];
    nahe(e, 16.18, 1e-6);
    nahe(n, -8.18, 1e-6);
    assert!(!text(Ausgabe::LandXml, &d, &b).contains("epsgCode"));
    assert!(!text(Ausgabe::Ifc, &d, &b).contains("IFCMAPCONVERSION"));

    // Die Vermessung nennt für Projekt-Null eine andere Höhe als das Gelände.
    b.coordinates = Some(beispiel::bezug(639.));
    let l = lagebild(&d, &b).unwrap();
    assert!(l.rahmen.sperre.as_ref().unwrap().contains("Projekt-Null"));
    for a in Ausgabe::ALLE {
        assert!(a.schreiben(&d, &b).is_err(), "{}", a.name());
    }
    let v = Vorgang::StandFesthalten { name: "A".into() };
    assert!(b.site.lageplan.anwenden(&d, &b, &v, "2026-12-29").is_err());

    // Eine Lage des Grundstücks an anderer Stelle ist ebenfalls ein Widerspruch.
    b.coordinates = Some(beispiel::bezug(640.));
    let mut g = Grundstueck::neu(crate::grundstueck::Bezug::Utm32).unwrap();
    g.lage = Some(crate::grundstueck::Lage { ursprung: [600_000.5, 5_200_000.], drehung: 30. });
    b.site.grundstueck = Some(Box::new(g));
    assert!(lagebild(&d, &b).unwrap().rahmen.sperre.is_some());
}

#[test]
fn eigene_eintraege_sind_je_ein_schritt_und_alte_projekte_oeffnen_sich() {
    let (d, b) = projekt(0).unwrap();
    // Ohne Eintrag steht nichts Neues in der Datei.
    let roh = serde_json::to_value(&b.site).unwrap();
    assert!(roh.get("lageplan").is_none());
    let alt: crate::gelaende::Site = serde_json::from_value(roh).unwrap();
    assert_eq!(alt, b.site);

    let mut p = plan(d, b);
    let vorher = p.book.site.lageplan.clone();
    let schritte = [
        Vorgang::PunktSetzen { name: "F1".into(), ort: [12., 12.], hoehe: Some(639.5) },
        Vorgang::SchnittSetzen { name: "C-C".into(), von: [6., 0.], bis: [6., 11.5] },
        Vorgang::StandFesthalten { name: STAND.into() },
    ];
    for v in &schritte {
        p.lageplan_anwenden(v).unwrap();
    }
    let voll = p.book.site.lageplan.clone();
    assert_eq!((voll.punkte.len(), voll.schnitte.len(), voll.staende.len()), (1, 1, 1));
    let zurueck: Lageplan = serde_json::from_value(serde_json::to_value(&voll).unwrap()).unwrap();
    assert_eq!(zurueck, voll);
    for _ in &schritte {
        p.history(false);
    }
    assert_eq!(p.book.site.lageplan, vorher);
    for _ in &schritte {
        p.history(true);
    }
    assert_eq!(p.book.site.lageplan, voll);

    // Abgelehnt wird vor jeder Änderung.
    for v in [
        Vorgang::PunktSetzen { name: "G1.1".into(), ort: [0., 0.], hoehe: None },
        Vorgang::PunktSetzen { name: "Fläche".into(), ort: [0., 0.], hoehe: None },
        Vorgang::PunktSetzen { name: "F1".into(), ort: [12., 12.], hoehe: Some(639.5) },
        Vorgang::SchnittSetzen { name: "A-A".into(), von: [0., 0.], bis: [5., 0.] },
        Vorgang::SchnittSetzen { name: "D-D".into(), von: [0., 0.], bis: [0.1, 0.] },
        Vorgang::PunktEntfernen { name: "F9".into() },
        Vorgang::StandEntfernen { name: "B".into() },
    ] {
        assert!(p.lageplan_anwenden(&v).is_err(), "{v:?}");
        assert_eq!(p.book.site.lageplan, voll);
    }
}

#[test]
fn mengen_ohne_angabe_bleiben_offen() {
    let (d, mut b) = hanghaus(0).unwrap();
    b.site.planung_entfernen();
    let l = lagebild(&d, &b).unwrap();
    let m = l.mengen.iter().find(|m| m.name == "Geländeabtrag").unwrap();
    assert!(m.menge.is_none() && !m.hinweis.is_empty());
    assert!(l.planung.is_none() && l.schnitte.iter().all(|s| s.flaechen.is_none()));
    // Ganz ohne Gelände und Höhe bleibt jede Höhe offen.
    let l = lagebild(&d, &Book { house: b.house.clone(), ..Book::default() }).unwrap();
    assert!(!l.punkte.is_empty() && l.punkte.iter().all(|p| p.hoehe.is_none()));
    assert!(l.schnitte.is_empty() && !l.rahmen.hoehen);
}

#[test]
fn agent_haelt_einen_stand_ueber_dieselbe_operation_fest() {
    let (d, b) = projekt(0).unwrap();
    let mut p = plan(d, b);
    let v = ablauf(
        &mut p,
        &Fall {
            fach: &fachauftrag::FACHAUFTRAG,
            gut: json!({"vorgang": "stand_festhalten", "name": STAND}),
            unbekannt: json!({"vorgang": "stand_entfernen", "name": "Unbekannt"}),
            stand: |p| p.book.site.lageplan.clone(),
        },
    );
    assert_eq!(v.betroffen, [format!("Planstand {STAND}")]);
    let v = (fachauftrag::FACHAUFTRAG.vorschau)(&p, "{\"vorgang\":\"pruefen\"}").unwrap();
    assert!(v.auskunft && v.aenderungen.len() > 3);
}
