//! BIM-17: Modell, Mengen und Raumwechsel des Innenausbaus.
use super::geometrie::{self, inhalt};
use super::*;
use crate::detail::Book;
use crate::kern::Doc;

/// Haus am Hof mit einem Geschoss. Innenwand 9 bei x = 5,60 m trennt zwei Räume.
fn haus() -> (Doc, Book) {
    let d = crate::beispiel::haus();
    let h = crate::gebaeude::House::new(&d).unwrap();
    (d, Book { house: Some(h), ..Default::default() })
}
const LINKS: Pt = Pt { x: 5.0, y: 1.6 };
const RECHTS: Pt = Pt { x: 6.2, y: 1.6 };

fn anlegen(d: &Doc, b: &mut Book, typ: &str, punkt: Pt) -> R<u32> {
    let (neu, _) = Auftrag::Anlegen { ebene: 0, typ: typ.into(), ort: Ort::Raum { punkt }, waende: vec![] }.anwenden(d, b)?;
    let id = neu.liste.keys().next_back().copied().unwrap();
    b.ausbau = neu;
    Ok(id)
}

fn lage(d: &Doc, b: &Book, id: u32) -> geometrie::Lage {
    geometrie::ebene(d, b, 0).into_iter().find(|(i, _)| *i == id).unwrap().1.unwrap()
}

#[test]
fn typen_sind_gueltig() {
    for t in typen() {
        t.pruefe().unwrap();
    }
    let zone = crate::gebaeude::Plate::from_outline(vec![], false).finish;
    for id in ["FB-01", "FB-02", "FB-03"] {
        assert!((typ(id).unwrap().dicke() - zone).abs() < 1e-9, "{id} passt in die Fußbodenzone");
    }
    assert!(typ("FB-04").unwrap().dicke() > zone);
    let mut t = typ("WB-01").unwrap().clone();
    t.schichten[0].dicke = 0.2;
    assert!(t.pruefe().unwrap_err().contains("Kalkgipsputz"));
}

/// Belag auf der Rohdecke bis an die Bekleidung, keine Überlagerung, Raumwechsel
/// nach dem Verschieben der Trennwand und lichte Höhe mit abgehängter Decke.
#[test]
fn boden_wand_und_decke_im_raum() {
    let (mut d, mut b) = haus();
    let raum = geometrie::raum(&d, LINKS).expect("Raum links der Wand 9");
    let flaeche = crate::platte::flaeche(&raum.kontur);
    let fb = anlegen(&d, &mut b, "FB-01", LINKS).unwrap();
    let wb = anlegen(&d, &mut b, "WB-01", LINKS).unwrap();
    let fb2 = anlegen(&d, &mut b, "FB-02", RECHTS).unwrap();
    let (l, w) = (lage(&d, &b, fb), lage(&d, &b, wb));
    // Fußbodenaufbau und Putzband füllen den Raum ohne Lücke und Überlagerung.
    assert!((inhalt(&l.umriss) + inhalt(&w.umriss) - flaeche).abs() < 1e-6);
    assert!(inhalt(&geometrie::schneiden(&l.umriss, &w.umriss)) < 1e-9);
    // Die Schichten liegen auf der Rohdecke und enden an OK FFB.
    let h = l.hoehen;
    assert!((l.teile[0].unten - h.rohdecke).abs() < 1e-9);
    assert!((l.teile.last().unwrap().oben - h.ffb).abs() < 1e-9);
    // Putz steht auf der Rohdecke und reicht bis UK Rohdecke darüber.
    assert!((w.teile[0].unten - h.rohdecke).abs() < 1e-9 && (w.teile[0].oben - h.decke).abs() < 1e-9);
    assert!(w.laenge > 2. * (raum.kontur.len() as f64 - 1.) && w.laenge < 40.);
    // Ein zweiter Belag im selben Raum wird abgewiesen.
    let e = anlegen(&d, &mut b, "FB-02", LINKS).unwrap_err();
    assert!(e.contains("überlagern") && e.contains("Keine Änderung"), "{e}");
    // Lichte Höhe ohne und mit abgehängter Decke.
    let lagen = geometrie::ebene(&d, &b, 0);
    let frei = geometrie::raumhoehe(&lagen, h, LINKS).frei();
    assert!((frei - (h.decke - h.ffb)).abs() < 1e-9);
    anlegen(&d, &mut b, "DB-02", LINKS).unwrap();
    let lagen = geometrie::ebene(&d, &b, 0);
    let rh = geometrie::raumhoehe(&lagen, h, LINKS);
    assert!((frei - rh.frei() - 0.2125).abs() < 1e-9 && rh.versatz.abs() < 1e-9);
    // Höherer Heizestrich: OK FF +45 mm.
    let (neu, _) = Auftrag::Typ { ausbau: fb, typ: "FB-04".into() }.anwenden(&d, &b).unwrap();
    let mut hoch = b.clone();
    hoch.ausbau = neu;
    let rh = geometrie::raumhoehe(&geometrie::ebene(&d, &hoch, 0), h, LINKS);
    assert!((rh.versatz - 0.045).abs() < 1e-9);
    // Falsche Bauteilart beim Typwechsel.
    assert!(Auftrag::Typ { ausbau: fb, typ: "WB-02".into() }.anwenden(&d, &b).is_err());

    // Umbau: Trennwand 9 um 40 cm nach rechts. Die Belagsgrenze folgt.
    let vorher = (inhalt(&l.umriss), inhalt(&lage(&d, &b, fb2).umriss));
    let wand = d.items.iter_mut().find(|i| i.id == 9).unwrap();
    assert!((wand.a.x - wand.b.x).abs() < 1e-9, "Wand 9 steht senkrecht");
    let tiefe = (wand.a.y - wand.b.y).abs();
    wand.a.x += 0.4;
    wand.b.x += 0.4;
    let nachher = (inhalt(&lage(&d, &b, fb).umriss), inhalt(&lage(&d, &b, fb2).umriss));
    let (gewinn, verlust) = (nachher.0 - vorher.0, vorher.1 - nachher.1);
    assert!(gewinn > 0.3 && verlust > 0.3, "{gewinn} {verlust}");
    assert!(verlust <= 0.4 * tiefe + 1e-6);
    // Links liegt das 15-mm-Putzband an zwei Querwänden, rechts kein Band.
    assert!((verlust - gewinn - 0.4 * 0.03).abs() < 1e-6, "{gewinn} {verlust}");
    // Die Mengen folgen demselben Stand.
    let zeilen = ansicht::mengenzeilen(&d, &b);
    let belag = zeilen.iter().find(|z| z.bauteil.contains("· FB-01 ") && z.stoff == Stoff::Belag).unwrap();
    assert!((belag.flaeche - nachher.0).abs() < 1e-9);
    assert!((belag.volumen.unwrap() - nachher.0 * 0.015).abs() < 1e-9);
    let abh = zeilen.iter().find(|z| z.bauteil.contains("· DB-02 ") && z.stoff == Stoff::Hohlraum).unwrap();
    assert!(abh.volumen.is_none());
}

/// Vorsatzschale nur an einer Wand, Türen schneiden das Band aus.
#[test]
fn wandbekleidung_an_einzelner_wand() {
    let (d, mut b) = haus();
    let raum = geometrie::raum(&d, LINKS).unwrap();
    let wb = anlegen(&d, &mut b, "WB-02", LINKS).unwrap();
    let alle = lage(&d, &b, wb);
    let (neu, text) = Auftrag::Waende { ausbau: wb, waende: vec![9] }.anwenden(&d, &b).unwrap();
    assert!(text.contains("1 Wand"));
    b.ausbau = neu;
    let eine = lage(&d, &b, wb);
    assert!(inhalt(&eine.umriss) < inhalt(&alle.umriss));
    // Band an Wand 9: Länge der Kante mal 75 mm, abzüglich Türen in Wand 9.
    let kante = raum.kanten.iter().filter(|k| k.wand == Some(9)).map(|k| k.a.dist(k.b)).sum::<f64>();
    assert!(inhalt(&eine.umriss) <= kante * 0.075 + 1e-6);
    assert!((eine.laenge * 0.075 - inhalt(&eine.umriss)).abs() < 0.075 * 0.08);
    // Eine Wand, die den Raum nicht begrenzt, wird abgewiesen.
    let fremd = d.items.iter().filter(|i| i.kind == crate::kern::Kind::Wall).map(|i| i.id).find(|id| !raum.kanten.iter().any(|k| k.wand == Some(*id))).unwrap();
    assert!(Auftrag::Waende { ausbau: wb, waende: vec![fremd] }.anwenden(&d, &b).unwrap_err().contains("begrenzt"));
    // Schichten in Typrichtung: Dämmung an der Wand, Platte zum Raum.
    let wand9 = d.items.iter().find(|i| i.id == 9).unwrap();
    let abstand = |f: &geometrie::Flaeche| {
        geometrie::dreiecke(f).iter().flatten().map(|p| (p.x - wand9.a.x).abs()).fold(0., f64::max)
    };
    assert!(abstand(&eine.teile[0].flaeche) < abstand(&eine.teile[1].flaeche));
}

#[test]
fn zuordnung_pruefen_und_bereich() {
    let (d, mut b) = haus();
    // Außerhalb des Hauses gibt es keinen Raum.
    let e = anlegen(&d, &mut b, "FB-01", Pt::new(-20., -20.)).unwrap_err();
    assert!(e.contains(geometrie::VERWAIST), "{e}");
    let fb = anlegen(&d, &mut b, "FB-01", LINKS).unwrap();
    // Als Bereich festgehalten bleibt die Grenze, auch wenn die Wand wandert.
    let k = geometrie::raum(&d, LINKS).unwrap().kontur;
    let (neu, _) = Auftrag::Ort { ausbau: fb, ort: Ort::Bereich { kontur: k.clone() } }.anwenden(&d, &b).unwrap();
    b.ausbau = neu;
    let mut d2 = d.clone();
    for w in d2.items.iter_mut().filter(|i| i.id == 9) {
        w.a.x += 0.4;
        w.b.x += 0.4;
    }
    assert!((inhalt(&lage(&d2, &b, fb).umriss) - crate::platte::flaeche(&k)).abs() < 1e-9);
    // Ein verwaister Raumbezug bleibt erhalten und wird gemeldet.
    b.ausbau.liste.get_mut(&fb).unwrap().ort = Ort::Raum { punkt: Pt::new(-20., -20.) };
    let e = geometrie::ebene(&d, &b, 0).into_iter().find(|(i, _)| *i == fb).unwrap().1.unwrap_err();
    assert_eq!(e, geometrie::VERWAIST);
    let z = ansicht::mengenzeilen(&d, &b);
    assert!(z.iter().any(|z| z.hinweis == geometrie::VERWAIST));
    // Wandbekleidung als Bereich ist nicht zulässig.
    assert!(Auftrag::Anlegen { ebene: 0, typ: "WB-01".into(), ort: Ort::Bereich { kontur: k }, waende: vec![] }
        .anwenden(&d, &b)
        .is_err());
}

/// Agent und Dialog nutzen denselben Auftrag. Er ist ein Schritt im Verlauf
/// und übersteht Speichern und Laden.
#[test]
fn auftrag_json_verlauf_und_datei() {
    let a = Auftrag::Anlegen { ebene: 0, typ: "FB-02".into(), ort: Ort::Raum { punkt: LINKS }, waende: vec![] };
    let text = serde_json::to_string(&a).unwrap();
    assert!(text.contains("\"auftrag\":\"anlegen\""), "{text}");
    assert_eq!(Auftrag::aus_json(&text).unwrap(), a);
    assert!(Auftrag::aus_json(r#"{"auftrag":"sprengen"}"#).unwrap_err().contains("unlesbar"));

    let (d, b) = haus();
    let mut p = crate::app::Plan::new(&eframe::egui::Context::default());
    p.doc = d;
    p.book = b;
    Auftrag::aus_json(&text).unwrap().ausfuehren(&mut p).unwrap();
    Auftrag::Anlegen { ebene: 0, typ: "DB-03".into(), ort: Ort::Raum { punkt: LINKS }, waende: vec![] }
        .ausfuehren(&mut p)
        .unwrap();
    assert_eq!(p.book.ausbau.liste.len(), 2);
    let path = std::env::temp_dir().join(format!("{}.kplan", crate::ausgabe::uid()));
    crate::modellkern::save(&path, &p.doc, &p.book, None).unwrap();
    let geladen = crate::modellkern::load(&path);
    std::fs::remove_file(&path).unwrap();
    let (_, book, _) = geladen.unwrap();
    assert_eq!(book.ausbau, p.book.ausbau);
    p.history(false);
    assert_eq!(p.book.ausbau.liste.len(), 1);
    p.history(false);
    assert!(p.book.ausbau.is_empty());
}

/// 3D: Schichtkörper zwischen Rohdecke und OK FFB, Mengentabelle vorhanden.
#[test]
fn darstellung_3d_und_tabelle() {
    let (d, mut b) = haus();
    anlegen(&d, &mut b, "FB-03", LINKS).unwrap();
    anlegen(&d, &mut b, "WB-03", LINKS).unwrap();
    let h = geometrie::hoehen(&d, &b, 0);
    let mut n = 0;
    ansicht::flaechen(&d, &b, 0., None, |tri, _| {
        n += 1;
        for (_, z) in tri {
            assert!(z >= h.rohdecke - 1e-9 && z <= h.decke + 1e-9);
        }
    });
    assert!(n > 20);
    let t = ansicht::tabelle(&d, &b, &crate::ausgabe::Meta::default()).unwrap();
    assert_eq!(t.title, "Innenausbau");
    // FB-03 vier Schichten, WB-03 zwei Schichten.
    assert_eq!(t.rows.len(), 6);
    assert!(t.rows.iter().any(|r| r[5] == "–"));
}
