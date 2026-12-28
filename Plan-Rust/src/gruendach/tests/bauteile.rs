//! Abläufe mit Durchmesser, Gauben, Randprofil, Schubschwellen, Übergaben an
//! Tragwerk und IFC sowie das Planblatt. Sollwerte von Hand, siehe
//! Test/BIM-23/Gruendach.md.
use super::*;
use crate::baukoerper::dach::{Gaube, Gaubenart};
use crate::baukoerper::Face;

const NEIGUNG: f64 = 35.;

/// Satteldach 10 × 6 m mit 35° und First längs, ohne Attika und Abläufe.
fn sattel() -> Dach {
    let mut d = l_dach();
    d.attika = None;
    d.form = Dachform::Sattel;
    d.umriss = vec![pt(0., 0.), pt(10., 0.), pt(10., 6.), pt(0., 6.)];
    let (t, g) = (Kante::Traufe, Kante::Giebel);
    d.teile = vec![Teil { ring: d.umriss.clone(), kanten: vec![t, g, t, g], neigung: NEIGUNG, profil: None }];
    d.ablaeufe.clear();
    d
}
fn ohne_kuppel() -> Gruendach {
    let mut g = begruenung();
    g.durchdringungen.clear();
    g
}
/// Rauminhalt aus den Dreiecken. Nur ein geschlossener Körper mit einheitlich
/// nach außen gerichteten Flächen trifft den Sollwert.
fn rauminhalt(netz: &[Face]) -> f64 {
    let v = |(p, z): (Pt, f64)| [p.x, p.y, z];
    netz.iter()
        .map(|f| {
            let [a, b, c] = f.points.map(v);
            let kreuz = [b[1] * c[2] - b[2] * c[1], b[2] * c[0] - b[0] * c[2], b[0] * c[1] - b[1] * c[0]];
            (a[0] * kreuz[0] + a[1] * kreuz[1] + a[2] * kreuz[2]) / 6.
        })
        .sum()
}

#[test]
fn ablaufdurchmesser_verbreitert_den_streifen() {
    let mut d = l_dach();
    for a in &mut d.ablaeufe {
        a.durchmesser = Some(200.);
    }
    let e = erg(&buch(d.clone(), Some(begruenung())));
    // Halbe Breite 0,4 + 0,1 m: 34,125 − 1 − 4 und 34,125 − 8 − 1 m².
    near(e.gruen, 29.125 + 25.125, 1e-6);
    near(e.gesamt, e.gruen + e.kies + e.durchdringung, 1e-6);
    assert!(e.meldungen.is_empty(), "{:?}", e.meldungen);
    d.ablaeufe[0].durchmesser = Some(5.);
    assert!(d.pruefen().unwrap_err().contains("20 bis 1000 mm"));
    // Projekte ohne Durchmesser bleiben gleich lesbar und gleich geschrieben.
    let alt = serde_json::to_value(ablauf("a", 1., 2.)).unwrap();
    assert!(alt.get("durchmesser").is_none());
    assert_eq!(serde_json::from_value::<Ablauf>(alt).unwrap(), ablauf("a", 1., 2.));
}

/// Der Ortgang läuft über den First. Seine Mitte liegt auf der Grenze zweier
/// Dachflächen, der Streifen darf dort bei keiner Lage und Breite entfallen.
#[test]
fn dachrandstreifen_laeuft_ueber_den_first() {
    for i in 0..60 {
        let (lang, breit) = (9.37 + 0.131 * i as f64, 6.13 + 0.077 * i as f64);
        let (sin, cos) = (0.1047 * i as f64).sin_cos();
        let mut d = sattel();
        d.ueberstand = if i % 2 == 0 { 0. } else { 0.5 };
        d.umriss = [(0., 0.), (lang, 0.), (lang, breit), (0., breit)]
            .map(|(x, y)| pt(3.7 + x * cos - y * sin, -1.9 + x * sin + y * cos))
            .to_vec();
        d.teile[0].ring = d.umriss.clone();
        let a = aufteilen(&Book::default(), &d, &ohne_kuppel()).unwrap();
        let am_rand = a.dachkanten();
        assert!(!am_rand.is_empty() && am_rand.iter().all(|k| k.0 == Bereich::Kies), "Lage {i}: {am_rand:?}");
        if d.ueberstand == 0. {
            near(a.grund(Bereich::Feld(0)), (lang - 1.) * (breit - 1.), 1e-6);
        }
    }
}

#[test]
fn gaube_ist_ausgeschnitten_und_hat_einen_streifen() {
    let mut d = sattel();
    d.gauben.push(Gaube {
        id: "gaube".into(),
        art: Gaubenart::Schlepp,
        teil: 0,
        kante: 0,
        mitte: 5.,
        abstand: 0.6,
        breite: 2.,
        hoehe: 1.,
        neigung: 10.,
    });
    let b = buch(d.clone(), Some(ohne_kuppel()));
    let e = erg(&b);
    // Tiefe 1 / (tan 35° − tan 10°) = 1,90883 m, Ende bei y = 2,50883 m.
    near(e.gaube, 2. * 1.908830, 1e-4);
    // 9 × 5 m ohne 3 m Breite von y = 0,5 bis 3,00883 m.
    near(e.gruen, 45. - 3. * 2.508830, 1e-4);
    near(e.gesamt, 60., 1e-9);
    near(e.gesamt, e.gruen + e.kies + e.gaube, 1e-6);
    // Das Gaubendach entwässert mit dem Beiwert des Dachs.
    assert!(crate::regenwasser::begruenung::dachbeiwert_noetig(&b, "dach-l"));
    let mut g = ohne_kuppel();
    g.angaben.angaben.remove("durchdringung");
    let e = erg(&buch(d, Some(g)));
    assert!(meldet(&e, Stufe::Offen, "Streifen um Durchdringungen und Gauben: Die Breite fehlt"), "{:?}", e.meldungen);
}

#[test]
fn randprofil_steht_an_jeder_kante_ohne_attika() {
    let mut d = l_dach();
    d.attika = None;
    let e = erg(&buch(d.clone(), Some(begruenung())));
    // 24 m waagerecht und 16 m mit 2 % Gefälle.
    near(e.dachkante, 24. + 16. * SCHRAEG, 1e-6);
    assert!(meldet(&e, Stufe::Offen, "Für 40,00 m Dachkante fehlt das Randprofil"), "{:?}", e.meldungen);
    let mit = |hoehe: f64| Gruendach { rand: Some(Randprofil { hoehe, breite: 2. }), ..begruenung() };
    let e = erg(&buch(d.clone(), Some(mit(60.))));
    assert!(!e.meldungen.iter().any(|m| m.stufe != Stufe::Hinweis), "{:?}", e.meldungen);
    let e = erg(&buch(d.clone(), Some(mit(40.))));
    assert!(meldet(&e, Stufe::Warnung, "mit 40 mm niedriger als der Aufbau an der Dachkante mit 50 mm"), "{:?}", e.meldungen);
    // Mit Attika braucht es keines.
    let e = erg(&buch(l_dach(), Some(mit(60.))));
    near(e.dachkante, 0., 1e-12);
    assert!(meldet(&e, Stufe::Hinweis, "Das Randprofil entfällt"));
    // Als Leiste in 3D, Schnitt und Mengen: 40,0032 m × 2 mm × 60 mm.
    let b = buch(d, Some(mit(60.)));
    let teile = fachteile(&b, 0);
    let r = teile.iter().find(|t| t.name == "Randprofil").unwrap();
    near(r.laenge, 40.0032, 1e-4);
    near(rauminhalt(&r.netz), 40.0032 * 0.002 * 0.06, 1e-6);
    let lagen = schnitt(&b, pt(-1., 1.), pt(9., 1.));
    assert_eq!(lagen.iter().filter(|l| l.name == "Randprofil").count(), 2);
    let t = tabelle(&b, &b.meta).unwrap();
    assert_eq!(t.rows.len(), 1);
    assert!(t.rows[0].iter().any(|z| z == "40,00"), "{:?}", t.rows);
}

#[test]
fn schubschwellen_liegen_auf_hoehenlinien() {
    let mut g = ohne_kuppel();
    let e = erg(&buch(sattel(), Some(g.clone())));
    assert!(meldet(&e, Stufe::Offen, "Die Dachneigung, ab der sie nötig ist, fehlt"), "{:?}", e.meldungen);
    g.felder[0].angaben.angaben.extend(werte(&[("schub", 15.)]).angaben);
    let e = erg(&buch(sattel(), Some(g.clone())));
    assert!(meldet(&e, Stufe::Warnung, "Bei 35,0° ist nach Eingabe eine Schubsicherung nötig"), "{:?}", e.meldungen);
    g.felder[0].schwellen = Some(Schwellen { abstand: 1., hoehe: 80., breite: 60. });
    let b = buch(sattel(), Some(g.clone()));
    let e = erg(&b);
    assert!(!e.meldungen.iter().any(|m| m.text.contains("Schubsicherung")), "{:?}", e.meldungen);
    // Je Dachseite 3,662 m Länge in der Neigung: Schwellen bei 1, 2 und 3 m,
    // jede 9 m lang.
    let s = e.felder[0].schwellen.unwrap();
    assert_eq!(s.anzahl, 6);
    near(s.laenge, 54., 1e-6);
    // 1,6 kN/m² · 1 m · sin 35°
    near(s.hangabtrieb.unwrap(), 0.917722, 1e-5);
    let schritt = NEIGUNG.to_radians().cos();
    for x in e.aufteilung.schwellen(0, 1.) {
        near(x.a.y, x.b.y, 1e-9);
        let ab_traufe = x.a.y.min(6. - x.a.y) / schritt;
        near(ab_traufe, ab_traufe.round(), 1e-9);
        assert!(x.a.y.min(6. - x.a.y) > 0.5);
    }
    let teile = fachteile(&b, 0);
    let leisten = teile.iter().find(|t| t.name.starts_with("Schubschwellen")).unwrap();
    // 54 m × 60 × 80 mm
    near(rauminhalt(&leisten.netz), 54. * 0.06 * 0.08, 1e-6);
    // Höher als der Aufbau von 130 mm.
    g.felder[0].schwellen = Some(Schwellen { abstand: 1., hoehe: 140., breite: 60. });
    let e = erg(&buch(sattel(), Some(g)));
    assert!(meldet(&e, Stufe::Warnung, "mit 140 mm höher als der Aufbau mit 130 mm"), "{:?}", e.meldungen);
    // Das Flachdach fragt nicht nach der Schubsicherung.
    assert!(!erg(&buch(l_dach(), Some(begruenung()))).meldungen.iter().any(|m| m.text.contains("Schub")));
}

/// Körper für IFC: je Schicht genau das Volumen der Mengen.
#[test]
fn ifc_koerper_haben_das_volumen_der_mengen() {
    let mut p = plan(Some(begruenung()));
    let e = erg(&p.book);
    let teile = fachteile(&p.book, 0);
    let namen: Vec<&str> = teile.iter().map(|t| t.name.as_str()).collect();
    assert_eq!(namen, ["Schutzlage · Fläche gruen", "Dränschicht · Fläche gruen", "Substrat · Fläche gruen", "Kiesstreifen"]);
    let soll = [e.felder[0].lagen[2].volumen, e.felder[0].lagen[1].volumen, e.felder[0].lagen[0].volumen, e.kies_volumen];
    for (t, v) in teile.iter().zip(soll) {
        near(t.mengen[2], v, 1e-9);
        near(rauminhalt(&t.netz), v, 1e-6);
    }
    // In der Datei je Körper ein IfcCovering mit Mengen und eigener Kennung.
    let zeilen = |p: &Plan| {
        let text = crate::ifc::write(&p.doc, &p.book, &p.book.meta).unwrap();
        text.lines().filter(|l| l.contains("=IFCCOVERING(") && l.contains(".USERDEFINED.")).map(str::to_owned).collect::<Vec<_>>()
    };
    let z = zeilen(&p);
    assert_eq!(z.len(), 4);
    assert_eq!(z, zeilen(&p), "Die Kennungen bleiben gleich");
    p.gruendach_setzen(&Vorgang::Entfernen { dach: "dach-l".into() }).unwrap();
    assert!(zeilen(&p).is_empty());
}

/// Die Eigenlast liegt als gleichmäßige Auflast auf der Dachplatte.
#[test]
fn eigenlast_geht_an_die_dachplatte() {
    // Ohne Gebäude gibt es keine Dachplatte.
    let last = dachlast(&buch(l_dach(), Some(begruenung())));
    assert_eq!((last.flaechenlast, last.enthalten.len(), last.fehlt.len()), (0., 0, 1));
    let mut p = haus_mit_gruendach();
    let flaeche = crate::platte::flaeche(&p.book.house.as_ref().unwrap().roof.outline);
    let last = dachlast(&p.book);
    near(last.flaechenlast, 108.004 * SCHRAEG / flaeche, 1e-6);
    assert!(last.enthalten[0].contains("108,03 kN wassergesättigt"), "{:?}", last.enthalten);
    assert!(eigenlasten(&p.book)[0].contains("wassergesättigt 108,03 kN"));
    // Eine offene Last zählt nicht still als null.
    let g = &mut p.book.volumes.fit.as_mut().unwrap().gruendaecher[0];
    g.felder[0].angaben.angaben.remove("nass");
    let last = dachlast(&p.book);
    assert_eq!((last.flaechenlast, last.offen.len()), (0., 1));
    // Ein Dach mit eigener Tragschicht belastet die Platte nicht.
    p.book.volumes.fit.as_mut().unwrap().daecher[0].typ = TYPEN[0].key.into();
    assert_eq!(dachlast(&p.book).fehlt, ["Begrünung auf Dach 1"]);
}

#[test]
fn planblatt_zeigt_dach_und_werte() {
    let b = buch(l_dach(), Some(begruenung()));
    let out = dateien(&b);
    let namen: Vec<&str> = out.iter().map(|d| d.0.as_str()).collect();
    assert_eq!(namen, ["Gruendach.txt", "Gruendach.pdf"]);
    let pdf = String::from_utf8_lossy(&out[1].1);
    assert!(pdf.starts_with("%PDF-1.4"));
    // 12 × 8 m passen mit 1:50 auf 264 × 246 mm.
    for t in ["1:50", "Ablauf ab-west", "Lichtkuppel", "108,03 kN", "Kein Nachweis"] {
        assert!(pdf.contains(t), "{t}");
    }
    // Zum Ansehen: BIM23_BLATT nennt einen Ordner.
    if let Some(ordner) = std::env::var_os("BIM23_BLATT") {
        let mut g = ohne_kuppel();
        g.felder[0].schwellen = Some(Schwellen { abstand: 1., hoehe: 80., breite: 60. });
        g.rand = Some(Randprofil { hoehe: 60., breite: 2. });
        for (name, b) in [("Flachdach.pdf", b), ("Satteldach.pdf", buch(sattel(), Some(g)))] {
            std::fs::write(std::path::Path::new(&ordner).join(name), &dateien(&b)[1].1).unwrap();
        }
    }
    // Ohne Begrünung gibt es kein Blatt.
    assert!(dateien(&buch(l_dach(), None)).is_empty());
}

/// Neue Angaben lassen sich im Formular lesen und schreiben.
#[test]
fn agent_setzt_randprofil_schwellen_und_speicherwahl() {
    use serde_json::json;
    let mut p = plan(Some(begruenung()));
    let mut los = |v: serde_json::Value| (FACHAUFTRAG.ausfuehren)(&mut p, &v.to_string()).unwrap();
    los(json!({"vorgang": "dach", "dach": "dach-l", "randprofil": {"hoehe": 60, "breite": 2}}));
    los(json!({"vorgang": "feld", "dach": "dach-l", "id": "gruen", "art": "retention",
        "schichten": {"retention": 40}, "schwellen": {"abstand": 1.5, "hoehe": 80, "breite": 60},
        "angaben": {"wahl": [{"feld": "speicher", "wert": "enthalten"}]}}));
    let g = finden(&p.book, "dach-l").unwrap();
    assert_eq!(g.rand, Some(Randprofil { hoehe: 60., breite: 2. }));
    assert_eq!(g.felder[0].schwellen, Some(Schwellen { abstand: 1.5, hoehe: 80., breite: 60. }));
    assert_eq!(g.felder[0].angaben.text("speicher"), Some("enthalten"));
    let falsch = json!({"vorgang": "feld", "dach": "dach-l", "id": "gruen", "angaben": {"wahl": [{"feld": "speicher", "wert": "vielleicht"}]}});
    assert!((FACHAUFTRAG.vorschau)(&p, &falsch.to_string()).is_err());
    // Null entfernt beides wieder.
    let mut los = |v: serde_json::Value| (FACHAUFTRAG.ausfuehren)(&mut p, &v.to_string()).unwrap();
    los(json!({"vorgang": "dach", "dach": "dach-l", "randprofil": {"hoehe": 0, "breite": 0}}));
    los(json!({"vorgang": "feld", "dach": "dach-l", "id": "gruen", "schwellen": {"abstand": 0, "hoehe": 0, "breite": 0}}));
    let g = finden(&p.book, "dach-l").unwrap();
    assert!(g.rand.is_none() && g.felder[0].schwellen.is_none());
}
