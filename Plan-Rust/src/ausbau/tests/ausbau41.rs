//! BIM-41: Abnahme Büroraum 6,00 × 5,00 m. Alle Sollwerte stehen vorab in
//! `Test/BIM-41/Pruefblatt.md` und sind von Hand gerechnet.
use super::super::geometrie::{self, inhalt, Lage};
use super::super::*;
use crate::app::Plan;
use crate::glaswand::tests::buero_plan;
use crate::oeffnung;

const MITTE: Pt = Pt { x: 3., y: 2.5 };

fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-6, "{a} != {b}");
}
fn anlegen(p: &mut Plan, typ: &str) -> u32 {
    Auftrag::Anlegen { ebene: 0, typ: typ.into(), ort: Ort::Raum { punkt: MITTE }, waende: vec![] }.ausfuehren(p).unwrap();
    *p.book.ausbau.liste.keys().next_back().unwrap()
}
fn hoehe(p: &mut Plan, ausbau: u32, h: f64) -> R<String> {
    Auftrag::Hoehe { ausbau, hoehe: Some(h) }.ausfuehren(p)
}
fn lage(p: &Plan, id: u32) -> Lage {
    geometrie::ebene(&p.doc, &p.book, 0).into_iter().find(|(i, _)| *i == id).unwrap().1.unwrap()
}
fn raumhoehe(p: &Plan) -> geometrie::Raumhoehe {
    geometrie::raumhoehe(&geometrie::ebene(&p.doc, &p.book, 0), geometrie::hoehen(&p.doc, &p.book, 0), MITTE)
}
fn tuerbreite(p: &mut Plan, id: u32, breite: f64) {
    oeffnung::Auftrag::Masse { id, breite: Some(breite), hoehe: None, bruestung: None, bezug: oeffnung::Bezug::Rohbau }
        .ausfuehren(p)
        .unwrap();
}

/// Fall A: Aufbauhöhe, lichte Höhe, Schwelle und Durchgangshöhe.
#[test]
fn hohlboden_bestimmt_lichte_hoehe_und_schwelle() {
    let (mut p, tuer) = buero_plan();
    let boden = anlegen(&mut p, "FB-06");
    let decke = anlegen(&mut p, "DB-04");
    hoehe(&mut p, decke, 2.6).unwrap();
    hoehe(&mut p, boden, 0.11).unwrap();
    let l = lage(&p, boden);
    near(inhalt(&l.umriss), 30.);
    near(l.teile[0].dicke, 0.05);
    near(raumhoehe(&p).okff, 0.);
    near(raumhoehe(&p).frei(), 2.6);

    hoehe(&mut p, boden, 0.16).unwrap();
    near(raumhoehe(&p).okff, 0.05);
    near(raumhoehe(&p).frei(), 2.55);
    let lagen = geometrie::ebene(&p.doc, &p.book, 0);
    let s = geometrie::schwellen(&p.doc, &p.book, &lagen, geometrie::hoehen(&p.doc, &p.book, 0), MITTE);
    assert_eq!(s.len(), 1);
    assert_eq!(s[0].tuer, tuer);
    near(s[0].stufe, 0.05);
    near(s[0].durchgang, 2.01);

    let e = hoehe(&mut p, boden, 0.05).unwrap_err();
    assert!(e.contains("reichen nicht") && e.contains("0,070") && e.contains("Keine Änderung"), "{e}");
    let e = hoehe(&mut p, decke, 2.99).unwrap_err();
    assert!(e.contains("Rohdecke"), "{e}");
}

/// Fall B: Felder der Rasterdecke und des Doppelbodens, Revisionsöffnungen.
#[test]
fn felder_und_revisionsoeffnungen() {
    let (mut p, _) = buero_plan();
    let decke = anlegen(&mut p, "DB-04");
    hoehe(&mut p, decke, 2.6).unwrap();
    let l = lage(&p, decke);
    near(l.teile[0].dicke, 0.385);
    let f = l.felder.as_ref().unwrap();
    assert_eq!((f.ganz, f.rand), (64, 16));
    let boden = anlegen(&mut p, "FB-05");
    let f = lage(&p, boden).felder.unwrap();
    assert_eq!((f.ganz, f.rand), (70, 20));

    // Mit Raster ist ein ganzes Feld herausnehmbar.
    let luke = |x: f64, y: f64| Revision { punkt: Pt::new(x, y), mass: [0.4, 0.4] };
    let setzen = |p: &mut Plan, ausbau: u32, oeffnungen: Vec<Revision>| Auftrag::Revision { ausbau, oeffnungen }.ausfuehren(p);
    setzen(&mut p, boden, vec![luke(3.1, 2.5)]).unwrap();
    let k = &lage(&p, boden).luken[0];
    assert!(k.passt);
    near(k.mass[0], 0.6);
    near(k.mass[1], 0.6);
    assert!(setzen(&mut p, boden, vec![luke(3.1, 2.5), luke(3.2, 2.5)]).unwrap_err().contains("überdecken"));
    assert!(setzen(&mut p, boden, vec![luke(8., 2.5)]).unwrap_err().contains("nicht vollständig"));
    assert_eq!(p.book.ausbau.get(boden).unwrap().revision.len(), 1);
    let z = ansicht::mengenzeilen(&p.doc, &p.book);
    let menge = |k: String| z.iter().find(|z| z.kennung == k).map(|z| (z.menge, z.einheit)).unwrap();
    assert_eq!(menge(format!("A-{boden:02}/R")), (1., "Stück"));
    assert_eq!(menge(format!("A-{decke:02}/F")), (80., "Stück"));
}

/// Fall C: Leiste folgt der Tür, Rücknahme und erneutes Öffnen.
#[test]
fn sockelleiste_folgt_der_tuer() {
    let (mut p, tuer) = buero_plan();
    let id = anlegen(&mut p, "SL-01");
    let l = lage(&p, id);
    near(l.umfang, 22.);
    near(l.laenge, 21.);
    near(l.teile[0].ansicht, 1.26);
    tuerbreite(&mut p, tuer, 1.2);
    near(lage(&p, id).laenge, 20.8);
    p.history(false);
    near(lage(&p, id).laenge, 21.);

    let path = std::env::temp_dir().join(format!("{}.kplan", crate::ausgabe::uid()));
    crate::modellkern::save(&path, &p.doc, &p.book, None).unwrap();
    let geladen = crate::modellkern::load(&path);
    std::fs::remove_file(&path).unwrap();
    let (doc, book, _) = geladen.unwrap();
    assert_eq!(book.ausbau, p.book.ausbau);
    let l = geometrie::ebene(&doc, &book, 0).remove(0).1.unwrap();
    near(l.laenge, 21.);
    let z = ansicht::mengenzeilen(&doc, &book);
    assert_eq!((z[0].kennung.as_str(), z[0].einheit), ("A-01/1", "m"));
    near(z[0].menge, 21.);
    // Die Leiste steht vor einer Bekleidung, nicht darin.
    let wb = anlegen(&mut p, "WB-02");
    let (s, w) = (lage(&p, id), lage(&p, wb));
    assert!(inhalt(&geometrie::schneiden(&s.umriss, &w.umriss)) < 1e-6);
}

/// Fall D: Fliesen mit Höhe, Abzug der Tür, Bodenfläche bleibt.
#[test]
fn wandfliesen_mit_hoehe_und_flaeche() {
    let (mut p, _) = buero_plan();
    let boden = anlegen(&mut p, "FB-02");
    let id = anlegen(&mut p, "WB-04");
    let flaeche = |p: &Plan| lage(p, id).teile[0].ansicht;
    near(flaeche(&p), 42.);
    hoehe(&mut p, id, 2.5).unwrap();
    near(flaeche(&p), 52.9);
    hoehe(&mut p, id, 2.).unwrap();
    // Wand 2 ist innen 5,00 m lang.
    Auftrag::Waende { ausbau: id, waende: vec![2] }.ausfuehren(&mut p).unwrap();
    near(flaeche(&p), 10.);
    near(inhalt(&lage(&p, boden).umriss), 30.);
    let l = lage(&p, id);
    near(l.teile[0].unten, 0.);
    near(l.teile[0].oben, 2.);
}

/// Der Agent nutzt dieselbe Fachoperation, ein Schritt nimmt sie zurück.
#[test]
fn fachauftrag_vorschau_und_ausfuehrung() {
    let (mut p, _) = buero_plan();
    let auszug = (FACHAUFTRAG.auszug)(&p).unwrap();
    assert_eq!(auszug["ebene"], 0);
    let text = r#"{"auftrag":"anlegen","ebene":0,"typ":"FB-04","ort":{"raum":{"punkt":{"x":3.0,"y":2.5}}}}"#;
    let v = (FACHAUFTRAG.vorschau)(&p, text).unwrap();
    // FB-04 ist 155 mm hoch, die Zone 110 mm.
    assert!(v.unsicher.iter().any(|t| t.contains("45 mm")), "{:?}", v.unsicher);
    assert!(p.book.ausbau.is_empty(), "Die Vorschau ändert nichts.");
    (FACHAUFTRAG.ausfuehren)(&mut p, text).unwrap();
    near(raumhoehe(&p).okff, 0.045);
    p.history(false);
    assert!(p.book.ausbau.is_empty());
    let fremd = text.replace("\"ebene\":0", "\"ebene\":1");
    assert!((FACHAUFTRAG.vorschau)(&p, &fremd).unwrap_err().contains("aktiven Geschoss"));
}

/// Ältere Dateien ohne Höhe, Felder und Revisionsöffnungen bleiben lesbar und
/// werden unverändert geschrieben.
#[test]
fn bisherige_projekte_bleiben_lesbar() {
    let alt = r#"{"id":1,"ebene":0,"typ":{"id":"WB-01","name":"Innenputz","art":"wand","schichten":[{"stoff":"putz","name":"Kalkgipsputz","dicke":0.015}]},"ort":{"raum":{"punkt":{"x":3.0,"y":2.5}}}}"#;
    let a: Ausbau = serde_json::from_str(alt).unwrap();
    a.pruefe().unwrap();
    assert_eq!((a.hoehe, a.feld, a.revision.len()), (None, None, 0));
    assert_eq!(serde_json::to_string(&a).unwrap(), alt);
}

/// IFC: Boden, Decke und Sockel als IfcCovering mit ihrer Rolle.
#[test]
fn ifc_enthaelt_den_ausbau() {
    let (mut p, _) = buero_plan();
    for typ in ["FB-06", "DB-04", "SL-01"] {
        anlegen(&mut p, typ);
    }
    let text = crate::ifc::write(&p.doc, &p.book, &p.book.meta).unwrap();
    for rolle in [".FLOORING.", ".CEILING.", ".SKIRTINGBOARD."] {
        assert_eq!(text.lines().filter(|z| z.contains("IFCCOVERING(") && z.contains(rolle)).count(), 1, "{rolle}");
    }
    assert!(text.contains("'EdgePanelCount'"));
}
