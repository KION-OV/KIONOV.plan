//! IFC-13 · Abnahme der Fachformate. Die Sollwerte sind vorab von Hand
//! gerechnet, siehe Plan-Rust/Test/IFC-13/Fachformate.md. Gelesen wird mit
//! eigenen kleinen Lesern in `leser`, die nichts mit den Schreibern teilen.
use super::umfang::Zahlen;
use super::*;
use crate::{
    achsen::{Achse, Raster},
    app::Plan,
    gebaeude::House,
    kern::{Item, Kind, Pt},
    mengen::Table,
    text::{Stil, Text},
};
use eframe::egui::Context;
use leser::*;
use std::collections::{BTreeMap, BTreeSet};

mod leser;

static LAEUFT: AtomicBool = AtomicBool::new(false);

fn pt(x: f64, y: f64) -> Pt {
    Pt::new(x, y)
}
fn nah(a: f64, b: f64, genau: f64) {
    assert!((a - b).abs() <= genau, "{a} statt {b}");
}
fn nah3(a: [f64; 3], b: [f64; 3], genau: f64) {
    for i in 0..3 {
        assert!((a[i] - b[i]).abs() <= genau, "{a:?} statt {b:?}");
    }
}
/// Kleines Haus 6 × 4 m mit zwei gleichen Geschossen, Achsraster und Text.
fn haus() -> (Doc, Book) {
    let wand = |id, a, b| Item { id, kind: Kind::Wall, a, b, thick: 0.3, height: 2.5, ..Default::default() };
    let doc = Doc {
        items: vec![
            wand(1, pt(0., 0.), pt(6., 0.)),
            wand(2, pt(6., 0.), pt(6., 4.)),
            wand(3, pt(6., 4.), pt(0., 4.)),
            wand(4, pt(0., 4.), pt(0., 0.)),
            Item { id: 5, kind: Kind::Door, a: pt(1., 0.), b: pt(2., 0.), thick: 0.3, height: 2.1, host: 1, ..Default::default() },
            Item {
                id: 6,
                kind: Kind::Window,
                a: pt(6., 1.),
                b: pt(6., 2.5),
                thick: 0.3,
                height: 1.2,
                sill: 0.9,
                host: 2,
                ..Default::default()
            },
        ],
    };
    let mut h = House::new(&doc).unwrap();
    h.add(&doc, true).unwrap();
    let mut book = Book { house: Some(h), ..Default::default() };
    let achse = |id, name: &str, lage| Achse { id, name: name.into(), lage, zwischen: false };
    book.achsen.raster.push(Raster {
        id: 1,
        name: "Haus".into(),
        ursprung: pt(0., 0.),
        drehung: 0.,
        zahlen: vec![achse(1, "1", 0.), achse(2, "2", 6.)],
        buchstaben: vec![achse(3, "A", 0.), achse(4, "B", 4.)],
        ueberstand: 1.,
    });
    let stil = Stil { groesse: 2.5, ..Default::default() };
    book.texte.liste.insert(1, Text::neu(0, pt(1.5, 3.), "Küche & Bad", stil));
    (doc, book)
}
fn datei(doc: &Doc, book: &Book, format: Format, geschoss: usize) -> Vec<u8> {
    erzeugen(doc, book, Auswahl { format, geschoss, ..Default::default() }, &LAEUFT).unwrap()
}
fn text(doc: &Doc, book: &Book, format: Format, geschoss: usize) -> String {
    String::from_utf8(datei(doc, book, format, geschoss)).unwrap()
}
fn stand(doc: &Doc, book: &Book) -> String {
    angaben::Angaben::aus(doc, book).stand
}

#[test]
fn dxf_hat_masse_layer_achsen_und_schrift() {
    let _ = Plan::new(&Context::default());
    let (d, b) = haus();
    let roh = text(&d, &b, Format::Dxf, 0);
    assert!(roh.is_ascii());
    let x = Dxf::lesen(&roh);
    assert_eq!(x.kopf["$INSUNITS"], [(70, "6".to_owned())], "Meter");
    assert_eq!(x.punkt("$EXTMIN"), (-1.65, -5.25));
    assert_eq!(x.punkt("$EXTMAX"), (7.25, 1.65));
    for hinweis in ["Einheit: Meter", "Achsen: X nach rechts, Y im Plan nach oben", "Kartenbezug: offen"] {
        assert!(x.kommentare.iter().any(|k| k == hinweis), "{hinweis}: {:?}", x.kommentare);
    }
    assert!(x.kommentare.contains(&format!("Modellstand: {}", stand(&d, &b))));

    assert_eq!(x.auf("WAND", "LINE").len(), 24);
    let glas = x.auf("FENSTER", "LINE");
    assert_eq!(glas.len(), 4);
    for l in &glas {
        for (px, py) in [l.punkt(0), l.punkt(1)] {
            assert!((px - 6.).abs() < 0.0661 && (-2.5001..=-0.9999).contains(&py), "{px} {py}");
        }
    }
    let blatt = x.auf("TUER", "LINE");
    assert_eq!(blatt.len(), 1);
    assert_eq!((blatt[0].punkt(0), blatt[0].punkt(1)), ((1., 0.), (1., -1.)));
    let bogen = x.auf("TUER", "ARC");
    assert_eq!(bogen.len(), 1);
    assert_eq!(bogen[0].punkt(0), (1., 0.));
    for (code, soll) in [(40, 1.), (50, 270.)] {
        nah(bogen[0].zahl(code), soll, 1e-6);
    }
    nah(bogen[0].zahl(51).rem_euclid(360.), 0., 1e-6);

    let achsen = x.auf("ACHSEN", "LINE");
    let linie = |a, b| achsen.iter().any(|l| (l.punkt(0), l.punkt(1)) == (a, b));
    assert_eq!(achsen.len(), 4);
    assert!(linie((0., 1.), (0., -5.)) && linie((-1., 0.), (7., 0.)));
    let blasen = x.auf("ACHSEN", "CIRCLE");
    assert_eq!(blasen.len(), 4);
    let namen = x.auf("ACHSEN", "TEXT");
    for (name, px, py) in [("1", 0., 1.2), ("A", -1.2, 0.)] {
        let t = namen.iter().find(|t| t.wort(1) == name).unwrap();
        nah(t.punkt(1).0, px, 1e-6);
        nah(t.punkt(1).1, py, 1e-6);
        nah(t.zahl(40), 0.12924, 1e-6);
        assert_eq!((t.wort(72), t.wort(73)), ("1", "2"), "mittig");
        assert!(blasen.iter().any(|k| {
            (k.punkt(0).0 - px).abs() < 1e-6 && (k.punkt(0).1 - py).abs() < 1e-6 && (k.zahl(40) - 0.2).abs() < 1e-6
        }));
    }
    let frei = x.auf("TEXT", "TEXT");
    assert_eq!(frei.len(), 1);
    assert_eq!(frei[0].wort(1), "K\\U+00FCche & Bad");
    nah(frei[0].zahl(40), 0.08975, 1e-6);
    nah(frei[0].punkt(1).0, 1.5, 1e-6);
    nah(frei[0].punkt(1).1, -3., 1e-6);
    let raum: Vec<String> = x.auf("RAUMTEXT", "TEXT").iter().map(|t| t.wort(1).to_owned()).collect();
    assert_eq!(raum.len(), 2);
    assert!(raum[0].starts_with("R 01"));
    assert_eq!(raum[1], "21,09 m\\U+00B2");

    // Jede Kennung nur einmal, jeder benutzte Layer ist angemeldet.
    let nummern: Vec<&str> = x.objekte.iter().map(|o| o.wort(5)).collect();
    assert_eq!(nummern.iter().collect::<BTreeSet<_>>().len(), nummern.len());
    for o in &x.objekte {
        assert!(x.layer.contains(o.wort(8)), "{}", o.wort(8));
    }
}

#[test]
fn dxf_texte_bleiben_ohne_steuerzeichen() {
    assert_eq!(crate::export::dxf_text("Ä 5 % ^J \\P\n\u{1F3E0}"), "\\U+00C4 5 \\U+0025 \\U+005EJ \\U+005CP \\U+D83C\\U+DFE0");
}

#[test]
fn svg_hat_massstab_gruppen_und_beschreibung() {
    let _ = Plan::new(&Context::default());
    let (d, b) = haus();
    let x = xml(&text(&d, &b, Format::Svg, 0));
    let kopf = &x[0];
    assert_eq!((kopf.name.as_str(), kopf.wert("viewBox")), ("svg", "-1.65 -1.65 8.9 6.9"));
    assert_eq!((kopf.wert("width"), kopf.wert("height")), ("8900mm", "6900mm"));
    let desc = &x.iter().find(|e| e.name == "desc").unwrap().text;
    assert!(desc.contains("Y im Plan nach unten") && desc.contains(&stand(&d, &b)));
    let in_gruppe = |g: &str, art: &str| x.iter().filter(|e| e.gruppe == g && e.name == art).collect::<Vec<_>>();
    assert_eq!(in_gruppe("ACHSEN", "circle").len(), 4);
    let eins = in_gruppe("ACHSEN", "text").into_iter().find(|t| t.text == "1").unwrap();
    assert_eq!(eins.wert("transform"), "translate(0 -1.2) rotate(0)");
    nah(eins.wert("font-size").parse().unwrap(), 0.18, 1e-9);
    assert_eq!(eins.wert("text-anchor"), "middle");
    let frei = in_gruppe("TEXT", "text");
    assert_eq!((frei.len(), frei[0].text.as_str()), (1, "Küche & Bad"));
    assert_eq!(frei[0].wert("transform"), "translate(1.5 3) rotate(0)");
    nah(frei[0].wert("font-size").parse().unwrap(), 0.125, 1e-9);
    assert_eq!(in_gruppe("RAUMTEXT", "text")[1].text, "21,09 m²");
}

#[test]
fn das_gewaehlte_geschoss_haengt_nicht_vom_offenen_ab() {
    let _ = Plan::new(&Context::default());
    let (mut d, mut b) = haus();
    let unten = (text(&d, &b, Format::Dxf, 0), text(&d, &b, Format::Svg, 0));
    let oben = text(&d, &b, Format::Dxf, 1);
    // Der Text steht nur im unteren Geschoss.
    assert!(Dxf::lesen(&oben).auf("TEXT", "TEXT").is_empty());
    assert_eq!(Dxf::lesen(&oben).auf("WAND", "LINE").len(), 24);
    let mut h = b.house.take().unwrap();
    h.switch(&mut d, 1);
    b.house = Some(h);
    assert!(unten == (text(&d, &b, Format::Dxf, 0), text(&d, &b, Format::Svg, 0)));
    assert!(oben == text(&d, &b, Format::Dxf, 1));
    let w = Auswahl { format: Format::Dxf, geschoss: 2, ..Default::default() };
    assert!(erzeugen(&d, &b, w, &LAEUFT).is_err());
}

#[test]
fn der_modellstand_folgt_nur_dem_modell() {
    let (mut d, mut b) = haus();
    let s = stand(&d, &b);
    assert!(s.len() == 12 && s.bytes().all(|c| c.is_ascii_hexdigit()));
    let mut h = b.house.take().unwrap();
    h.switch(&mut d, 1);
    b.house = Some(h);
    assert_eq!(stand(&d, &b), s, "offenes Geschoss");
    (b.meta.lang, b.meta.format, b.meta.scale) = (2, 1, 100);
    assert_eq!(stand(&d, &b), s, "Sprache, Blatt und Maßstab");
    d.items[0].height = 2.6;
    assert_ne!(stand(&d, &b), s, "Wandhöhe");
}

#[test]
fn alle_formate_nennen_denselben_stand() {
    let _ = Plan::new(&Context::default());
    let (d, b) = haus();
    let s = stand(&d, &b);
    let dateien = paket(&d, &b, &LAEUFT).unwrap();
    let namen: BTreeSet<&str> = dateien.iter().map(|(n, _)| n.as_str()).collect();
    // PDF, je Geschoss DXF und SVG, sechs CSV, XLSX, GLB, OBJ und der Umfang.
    assert_eq!((dateien.len(), namen.len()), (1 + 4 + 6 + 1 + 2 + 1, 15));
    for (name, bytes) in &dateien {
        let hat = match name.rsplit_once('.').unwrap().1 {
            "pdf" => Pdf::lesen(bytes).info.values().any(|t| t.contains(&s)),
            "xlsx" => {
                let m = Mappe::lesen(bytes);
                m.blaetter.iter().all(|(_, z)| z.values().any(|z| z.text.contains(&s)))
            }
            _ => String::from_utf8_lossy(bytes).contains(&s),
        };
        assert!(hat, "{name}");
    }
    let halt = AtomicBool::new(true);
    assert!(paket(&d, &b, &halt).is_err(), "Abbruch");
}

#[test]
fn pdf_traegt_angaben_und_behaelt_die_blaetter() {
    let _ = Plan::new(&Context::default());
    let (d, b) = haus();
    let bytes = datei(&d, &b, Format::Pdf, 0);
    let blaetter = crate::planblatt::pdf_all(&d, &b, &b.meta).unwrap();
    assert!(bytes.starts_with(&blaetter));
    let p = Pdf::lesen(&bytes);
    assert_eq!(p.info["Title"], format!("{} · {} · {}", b.meta.project, b.meta.code, b.meta.revision));
    assert_eq!(p.info["Subject"], format!("Modellstand {}", stand(&d, &b)));
    assert_eq!(p.info["Author"], b.meta.author);
    assert_eq!(p.seiten, 2);
}

#[test]
fn csv_und_xlsx_fuehren_keine_formeln_aus() {
    let (d, mut b) = haus();
    b.meta.project = "=2+3 Haus".into();
    b.meta.author = "@KIONOV".into();
    for liste in Liste::ALLE {
        let w = Auswahl { format: Format::Csv, liste, ..Default::default() };
        let roh = String::from_utf8(erzeugen(&d, &b, w, &LAEUFT).unwrap()).unwrap();
        let zeilen = csv(&roh);
        assert_eq!(zeilen[1][1], "'=2+3 Haus", "{liste:?}");
        for z in zeilen.iter().flatten() {
            assert!(!z.starts_with(['=', '+', '@']), "{z}");
        }
        let breite = zeilen[4].len();
        assert!(zeilen[5..].iter().all(|z| z.len() == breite), "{liste:?}");
        // Ohne Bauteiltypen gibt es keine Schichten.
        assert!(liste == Liste::Schichten || zeilen.len() > 5, "{liste:?}");
    }
    let m = Mappe::lesen(&datei(&d, &b, Format::Xlsx, 0));
    let namen: Vec<&str> = m.blaetter.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!((namen.len(), namen[0]), (7, "Angaben"));
    assert!(!m.formeln);
    let raeume = &m.blaetter[1].1;
    assert_eq!((raeume["B2"].text.as_str(), raeume["B2"].geschuetzt), ("=2+3 Haus", true));
    assert!(raeume.values().any(|z| z.zahl == Some(21.09)));
}

#[test]
fn xlsx_trennt_zahlen_nummern_und_offene_angaben() {
    let zeile = |v: [&str; 6]| v.map(str::to_owned).to_vec();
    let t = Table {
        title: "Räume: [EG]/OG '".into(),
        columns: zeile(["Nr", "Fläche", "Text", "Code", "Anzahl", "Kennung"]),
        rows: vec![
            zeile(["101", "21,09", "=SUMME(A1:A9)", "012", "3", "1234567890123456"]),
            zeile(["101a", "offen", "+49 <a> & \"b\"", "7", "-4", "2"]),
            zeile(["102", "-0,50", " _x0041_\u{1}", "8", "", "3"]),
        ],
        info: String::new(),
    };
    let zwilling = Table { title: "RÄUME:  EG  OG".into(), ..Default::default() };
    let lang = Table { title: "x".repeat(40), ..Default::default() };
    let m = crate::ausgabe::Meta::default();
    let x = Mappe::lesen(&xlsx::schreiben(&[&t, &zwilling, &lang], &m).unwrap());
    let namen: Vec<&str> = x.blaetter.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(namen[0], "Räume   EG  OG");
    assert!(namen.iter().all(|n| n.chars().count() <= 31));
    assert_eq!(namen.iter().map(|n| n.to_lowercase()).collect::<BTreeSet<_>>().len(), 3);
    let z = &x.blaetter[0].1;
    // Kopf in Zeile 1 bis 4, Spaltennamen in Zeile 5.
    assert_eq!(z["B5"].text, "Fläche");
    for (ort, text) in [("A6", "101"), ("A7", "101a"), ("B7", "offen"), ("D6", "012"), ("D7", "7"), ("F6", "1234567890123456"), ("F7", "2")] {
        assert_eq!((z[ort].text.as_str(), z[ort].zahl), (text, None), "{ort}");
    }
    for (ort, zahl, format) in [("B6", 21.09, "0.00"), ("B8", -0.5, "0.00"), ("E6", 3., "0"), ("E7", -4., "0")] {
        assert_eq!((z[ort].zahl, z[ort].format.as_str()), (Some(zahl), format), "{ort}");
    }
    assert!(!z.contains_key("E8"), "leer bleibt leer und wird nicht null");
    for (ort, text) in [("C6", "=SUMME(A1:A9)"), ("C7", "+49 <a> & \"b\"")] {
        assert_eq!((z[ort].text.as_str(), z[ort].geschuetzt), (text, true), "{ort}");
    }
    assert_eq!(z["C8"].text, " _x005F_x0041_ ");
    assert!(!x.formeln);
    // Positionsnummern wie 10.001 sind mit Komma als Dezimalzeichen keine Zahl.
    let positionen = Table {
        columns: vec!["Position".into()],
        rows: ["10.001", "19.004"].map(|p| vec![p.to_owned()]).to_vec(),
        ..Default::default()
    };
    for lang in [0, 1, 3] {
        let m = crate::ausgabe::Meta { lang, ..Default::default() };
        let x = Mappe::lesen(&xlsx::schreiben(&[&positionen], &m).unwrap());
        let z = &x.blaetter[0].1["A6"];
        assert_eq!((z.text.as_str(), z.zahl), ("10.001", None), "Sprache {lang}");
    }
    let zu_lang = Table { columns: vec!["a".into()], rows: vec![vec!["y".repeat(32_768)]], ..Default::default() };
    assert!(xlsx::schreiben(&[&zu_lang], &m).is_err());
    assert!(xlsx::schreiben(&[], &m).is_err());
}

/// Volumen je Klasse und Grenzen, gleich für OBJ und glTF.
fn koerper_pruefen(teile: &[(String, Vec<[[f64; 3]; 3]>)], hoch: usize) {
    let mut volumen: BTreeMap<&str, f64> = BTreeMap::new();
    let mut anzahl: BTreeMap<&str, usize> = BTreeMap::new();
    for (klasse, tri) in teile {
        let v = tri
            .iter()
            .map(|[a, b, c]| {
                a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0]) + a[2] * (b[0] * c[1] - b[1] * c[0])
            })
            .sum::<f64>()
            / 6.;
        assert!(v > 0., "{klasse} ist nach innen gewendet");
        let art = if klasse.starts_with("IFCWALL") { "WAND" } else { klasse.as_str() };
        *volumen.entry(art).or_default() += v;
        *anzahl.entry(art).or_default() += 1;
    }
    assert_eq!(teile.len(), 17, "{anzahl:?}");
    assert_eq!((anzahl["WAND"], anzahl["IFCDOOR"], anzahl["IFCWINDOW"]), (8, 2, 2));
    nah(volumen["WAND"], 27.66, 2e-3);
    nah(volumen["IFCSLAB"], 2. * 5.28 + 4.8, 2e-3);
    nah(volumen["IFCCOVERING"], 2. * 2.64, 2e-3);
    let ecken = || teile.iter().flat_map(|(_, t)| t.iter().flatten());
    let lo = std::array::from_fn(|i| ecken().map(|p| p[i]).fold(f64::INFINITY, f64::min));
    let hi = std::array::from_fn(|i| ecken().map(|p| p[i]).fold(f64::NEG_INFINITY, f64::max));
    if hoch == 2 {
        nah3(lo, [-0.15, -4.15, -0.33], 2e-5);
        nah3(hi, [6.15, 0.15, 5.53], 2e-5);
    } else {
        nah3(lo, [-0.15, -0.33, -0.15], 2e-5);
        nah3(hi, [6.15, 5.53, 4.15], 2e-5);
    }
}

#[test]
fn obj_hat_z_nach_oben_und_ein_objekt_je_bauteil() {
    let (d, b) = haus();
    let roh = text(&d, &b, Format::Obj, 0);
    assert!(roh.lines().any(|z| z == "# Einheit: Meter"));
    assert!(roh.lines().any(|z| z == "# Achsen: X nach rechts, Y im Plan nach oben, Z in die Höhe"));
    let o = obj(&roh);
    koerper_pruefen(&o.teile, 2);
    assert_eq!(o.namen.len(), 17, "jeder Objektname nur einmal");
    assert_eq!(o.gruppen.len(), 2, "{:?}", o.gruppen);
}

#[test]
fn gltf_hat_y_nach_oben_kennungen_und_geschosse() {
    let (d, b) = haus();
    let g = Glb::lesen(&datei(&d, &b, Format::Gltf, 0));
    koerper_pruefen(&g.teile, 1);
    assert_eq!(g.json["asset"]["version"], "2.0");
    assert_eq!(g.json["asset"]["extras"]["Einheit"], "Meter");
    assert_eq!(g.json["asset"]["extras"]["Modellstand"], stand(&d, &b));
    let knoten = g.json["nodes"].as_array().unwrap();
    let wurzel = &knoten[g.json["scenes"][0]["nodes"][0].as_u64().unwrap() as usize];
    assert_eq!(wurzel["name"], b.meta.project);
    assert!(wurzel.get("translation").is_none(), "nahe am Nullpunkt");
    let geschosse = wurzel["children"].as_array().unwrap();
    let anzahl: Vec<usize> =
        geschosse.iter().map(|i| knoten[i.as_u64().unwrap() as usize]["children"].as_array().unwrap().len()).collect();
    assert_eq!((anzahl.len(), anzahl.iter().sum::<usize>()), (2, 17));
    let ids: BTreeSet<&str> = knoten.iter().filter_map(|k| k["extras"]["GlobalId"].as_str()).collect();
    assert_eq!(ids.len(), 17);
    assert!(ids.iter().all(|i| i.len() == 22), "GlobalId wie im IFC");
    // Dieselben Kennungen stehen im IFC und im OBJ.
    let ifc = crate::ifc_check::checked(&d, &b, &b.meta).unwrap().0;
    let o = text(&d, &b, Format::Obj, 0);
    assert!(ids.iter().all(|i| ifc.contains(i) && o.contains(i)));
}

#[test]
fn gltf_rueckt_ferne_modelle_zum_nullpunkt() {
    let (_, b) = haus();
    let a = angaben::Angaben::aus(&Doc::default(), &b);
    let fern = |x: f64| [500_000. + x, 5_000_000. + x, x];
    let m = modell::Modell {
        geschosse: vec!["EG".into()],
        teile: vec![modell::Teil {
            kennung: "k".into(),
            klasse: "IFCWALL".into(),
            name: "Wand".into(),
            geschoss: Some(0),
            tri: vec![[fern(0.), fern(2.), [500_002., 5_000_000., 0.]]],
        }],
        hinweise: vec!["Teilmodell".into()],
    };
    let g = Glb::lesen(&gltf::schreiben(&m, &a).unwrap());
    let nr = g.json["scenes"][0]["nodes"][0].as_u64().unwrap() as usize;
    let v: Vec<f64> = g.json["nodes"][nr]["translation"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect();
    // Mitte 500001 | 5000001 | 1, in glTF X | Z | −Y.
    assert_eq!(v, [500_001., 1., -5_000_001.]);
    nah3(g.teile[0].1[0][0], [-1., -1., 1.], 1e-6);
    assert_eq!(g.json["asset"]["extras"]["Hinweis"][0], "Teilmodell");
}

#[test]
fn umfang_nennt_zahlen_luecken_und_die_dwg_grenze() {
    let (d, mut b) = haus();
    let z = Zahlen::aus(&d, &b);
    assert_eq!((z.geschosse, z.waende, z.tueren, z.fenster, z.raeume), (2, 8, 2, 2, 2));
    assert_eq!((z.achsen, z.texte, z.stuetzen), (4, 1, 0));
    assert!(z.plan_fehlt.is_empty(), "{:?}", z.plan_fehlt);
    for f in Format::ALLE {
        let u = f.umfang(&z);
        assert!(!u.wofuer.is_empty() && !u.enthalten.is_empty());
        assert_eq!(u.gesperrt.is_some(), f == Format::Dwg);
        assert_eq!(u.fehlt.is_empty(), f == Format::Dwg, "{f:?}");
    }
    let w = Auswahl { format: Format::Dwg, ..Default::default() };
    let grund = erzeugen(&d, &b, w, &LAEUFT).unwrap_err();
    assert!(grund.contains("lizenzierte Schnittstelle") && grund.contains("DXF"));
    // Der Umfang hängt nicht vom offenen Geschoss ab.
    let mut offen = d.clone();
    let mut h = b.house.take().unwrap();
    h.switch(&mut offen, 1);
    b.house = Some(h);
    assert_eq!(Zahlen::aus(&offen, &b), z);
}

#[test]
fn fachauftrag_gibt_nur_auskunft() {
    let (d, b) = haus();
    let mut p = Box::new(Plan::new(&Context::default()));
    p.load_project(d, b, "IFC-13 Prüfhaus");
    let vorher = (p.doc.clone(), p.book.clone());
    let v = (FACHAUFTRAG.vorschau)(&p, r#"{"auftrag":"auskunft","format":"dxf"}"#).unwrap();
    assert!(v.auskunft && v.betroffen == ["DXF"] && v.aenderungen.len() >= 3);
    let v = (FACHAUFTRAG.vorschau)(&p, r#"{"auftrag":"auskunft","format":"dwg"}"#).unwrap();
    assert_eq!(v.unsicher, [umfang::DWG_SPERRE]);
    for falsch in [r#"{"auftrag":"auskunft","format":"skp"}"#, r#"{"auftrag":"schreiben","format":"dxf"}"#, r#"{"format":"dxf"}"#, "x"] {
        assert!((FACHAUFTRAG.vorschau)(&p, falsch).is_err(), "{falsch}");
    }
    assert!((FACHAUFTRAG.ausfuehren)(&mut p, r#"{"auftrag":"auskunft","format":"dxf"}"#).is_err());
    assert!((p.doc.clone(), p.book.clone()) == vorher);
}

#[test]
fn fenster_zaehlt_im_hintergrund_und_schreibt_die_datei() {
    let c = Context::default();
    let mut p = Box::new(Plan::new(&c));
    p.entry.open = false;
    p.konto.ohne_ki();
    let (d, b) = haus();
    p.load_project(d, b, "IFC-13 Prüfhaus");
    p.ausgeben_oeffnen();
    let warten = |p: &mut Plan, fertig: &dyn Fn(&Plan) -> bool| {
        for _ in 0..1200 {
            let _ = c.run(Default::default(), |c| p.ui(c));
            if fertig(p) {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
        panic!("Der Hintergrundlauf wurde nicht fertig.");
    };
    warten(&mut p, &|p| p.fachformate.bereit());
    let ordner = std::env::temp_dir().join(format!("kionov-ifc13-{}", crate::ausgabe::uid()));
    std::fs::create_dir(&ordner).unwrap();
    let ziel = ordner.join("plan.dxf");
    let w = Auswahl { format: Format::Dxf, ..Default::default() };
    p.ausgabe_starten(&c, w, Some(ziel.clone()), None).unwrap();
    assert!(p.ausgabe_starten(&c, w, Some(ziel.clone()), None).is_err(), "nur eine Ausgabe zugleich");
    warten(&mut p, &|p| !p.ausgabe_laeuft());
    let geschrieben = std::fs::read(&ziel).unwrap();
    assert!(geschrieben == datei(&p.doc, &p.book, Format::Dxf, 0));
    assert!(p.ausgabe_starten(&c, w, Some(ordner.join("haus.kplan")), None).is_err(), "Projektdatei");
    std::fs::remove_dir_all(&ordner).unwrap();
}
