//! BIM-17: Modell, Mengen und Raumwechsel des Innenausbaus.
use super::geometrie::{self, inhalt};
use super::*;
use crate::detail::Book;
use crate::kern::Doc;

mod ausbau41; // BIM-41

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
    // An einer der beiden hat der Wandtyp schon Innenputz, WB-01 übernimmt ihn.
    assert!(w.hinweis.contains("übernommen"), "{}", w.hinweis);
    assert!((verlust - gewinn - 0.4 * 0.015).abs() < 1e-6, "{gewinn} {verlust}");
    // Die Mengen folgen demselben Stand.
    let zeilen = ansicht::mengenzeilen(&d, &b);
    let belag = zeilen.iter().find(|z| z.bauteil.contains("· FB-01 ") && z.stoff == Stoff::Belag).unwrap();
    assert!((belag.flaeche - nachher.0).abs() < 1e-9);
    assert!((belag.volumen.unwrap() - nachher.0 * 0.015).abs() < 1e-9);
    let abh = zeilen.iter().find(|z| z.bauteil.contains("· DB-02 ") && z.stoff == Stoff::Hohlraum).unwrap();
    assert!(abh.volumen.is_none());
}

/// PLN-16: Zwei Bekleidungen an verschiedenen Wänden stoßen in der Raumecke
/// aneinander. An derselben Wand bleibt nur eine möglich.
#[test]
fn bekleidungen_stossen_in_der_raumecke() {
    let (d, mut b) = haus();
    let raum = geometrie::raum(&d, LINKS).unwrap();
    let mut andere: Vec<u32> = raum.kanten.iter().filter_map(|k| k.wand).filter(|w| *w != 9).collect();
    andere.sort_unstable();
    andere.dedup();
    let neu = |b: &Book, typ: &str, waende: Vec<u32>| {
        Auftrag::Anlegen { ebene: 0, typ: typ.into(), ort: Ort::Raum { punkt: LINKS }, waende }.anwenden(&d, b)
    };
    b.ausbau = neu(&b, "WB-02", vec![9]).unwrap().0;
    b.ausbau = neu(&b, "WB-04", andere).unwrap().0;
    let ids: Vec<u32> = b.ausbau.liste.keys().copied().collect();
    let (schale, fliesen) = (lage(&d, &b, ids[0]), lage(&d, &b, ids[1]));
    assert!(inhalt(&schale.umriss) > 0.01 && inhalt(&fliesen.umriss) > 0.01);
    assert!(inhalt(&geometrie::schneiden(&schale.umriss, &fliesen.umriss)) < 1e-6);
    assert!(neu(&b, "WB-04", vec![9]).unwrap_err().contains("überlagern"));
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
    // FB-03 vier Schichten, WB-03 zwei Schichten, dazu die Fensterlaibungen.
    assert_eq!(t.rows.len(), 7, "{:?}", t.rows);
    assert!(t.rows.iter().any(|r| r.iter().any(|c| c.starts_with("Laibung"))), "{:?}", t.rows);
    assert!(t.rows.iter().any(|r| r[5] == "–"));
}

/// Raum aus Wänden mit 2,80 m Höhe, ohne Gebäude.
fn waende(punkte: &[(f64, f64)], dicke: f64) -> Doc {
    let mut d = Doc::default();
    for i in 0..punkte.len() {
        let (a, b) = (punkte[i], punkte[(i + 1) % punkte.len()]);
        d.items.push(crate::kern::Item {
            id: i as u32 + 1,
            kind: crate::kern::Kind::Wall,
            a: Pt::new(a.0, a.1),
            b: Pt::new(b.0, b.1),
            thick: dicke,
            height: 2.8,
            ..Default::default()
        });
    }
    d
}

fn liegt_in(f: &geometrie::Flaeche, p: Pt) -> bool {
    geometrie::strecken(f, p - Pt::new(1e-3, 0.), p + Pt::new(1e-3, 0.)).len() == 1
}

/// L-förmiger Raum: An der vorspringenden Wandecke läuft das Band ohne Kerbe
/// um die Ecke. Belag und Band füllen den Raum weiter lückenlos.
#[test]
fn band_ohne_kerbe_an_vorspringender_ecke() {
    let d = waende(&[(0., 0.), (6., 0.), (6., 3.), (3., 3.), (3., 6.), (0., 6.)], 0.2);
    let mut b = Book::default();
    let p = Pt::new(1., 1.);
    let raum = geometrie::raum(&d, p).unwrap();
    let wb = anlegen(&d, &mut b, "WB-02", p).unwrap();
    let fb = anlegen(&d, &mut b, "FB-01", p).unwrap();
    let (w, f) = (lage(&d, &b, wb), lage(&d, &b, fb));
    // Vorspringende Ecke der Innenkontur bei (2,9 | 2,9). Die Ecke liegt im Band.
    let ecke = Pt::new(2.9 - 0.05, 2.9 - 0.05);
    assert!(liegt_in(&w.umriss, ecke), "Kerbe an der vorspringenden Ecke");
    assert!(!liegt_in(&f.umriss, ecke));
    let flaeche = crate::platte::flaeche(&raum.kontur);
    assert!((inhalt(&w.umriss) + inhalt(&f.umriss) - flaeche).abs() < 1e-6);
    assert!(inhalt(&geometrie::schneiden(&w.umriss, &f.umriss)) < 1e-9);
    // Jede Schicht trägt das Eckstück, die Platte liegt außen herum.
    assert!(liegt_in(&w.teile[1].flaeche, Pt::new(2.9 - 0.06, 2.9 - 0.06)));
}

/// Hat der Wandtyp schon Innenputz, legt WB-01 keinen zweiten Putz darauf.
/// Ungeschichtete Wände erhalten ihn weiter.
#[test]
fn putz_aus_dem_wandtyp_nicht_doppelt() {
    let mut d = waende(&[(0., 0.), (6., 0.), (6., 4.), (0., 4.)], 0.2);
    let mut b = Book::default();
    let p = Pt::new(2., 2.);
    let rb = geometrie::rohbau(&d, &b);
    assert_eq!(rb.putz.len(), 4, "Standardaufbau 200 mm mit Putz");
    let wb = anlegen(&d, &mut b, "WB-01", p).unwrap();
    let l = lage(&d, &b, wb);
    assert!(inhalt(&l.umriss) < 1e-9 && l.teile[0].ansicht < 1e-9);
    assert!(l.hinweis.contains("übernommen") && l.hinweis.contains("1, 2, 3, 4"), "{}", l.hinweis);
    let z = ansicht::mengenzeilen(&d, &b);
    assert!(z.iter().any(|z| z.hinweis.contains("nicht doppelt")));
    // Wand 2 mit 100 mm hat keinen stimmigen Schichtaufbau und damit keinen Putz.
    d.items[1].thick = 0.1;
    let l = lage(&d, &b, wb);
    assert!(l.hinweis.contains("1, 3, 4"), "{}", l.hinweis);
    let wand2: f64 = geometrie::raum(&d, p).unwrap().kanten.iter().filter(|k| k.wand == Some(2)).map(|k| k.a.dist(k.b)).sum();
    assert!((inhalt(&l.umriss) - wand2 * 0.015).abs() < 1e-6, "{} {wand2}", inhalt(&l.umriss));
    assert!((l.teile[0].ansicht - wand2 * (l.hoehen.decke - l.hoehen.rohdecke)).abs() < 0.05);
    // Eine Vorsatzschale beginnt mit Dämmung und bleibt überall.
    let (neu, _) = Auftrag::Typ { ausbau: wb, typ: "WB-02".into() }.anwenden(&d, &b).unwrap();
    b.ausbau = neu;
    assert!(lage(&d, &b, wb).hinweis.is_empty());
}

fn mit_fenster() -> Doc {
    let mut d = waende(&[(0., 0.), (6., 0.), (6., 4.), (0., 4.)], 0.3);
    d.items.push(crate::kern::Item {
        id: 9,
        kind: crate::kern::Kind::Window,
        a: Pt::new(2., 0.),
        b: Pt::new(3.5, 0.),
        host: 1,
        sill: 0.9,
        height: 1.2,
        ..Default::default()
    });
    d
}

/// Laibung von der Wandfläche bis zum Rahmen: Seiten, Sturz und Brüstung mit
/// der raumseitigen Schicht. Vor dem Fenster bleibt die Bekleidung offen.
#[test]
fn fensterlaibung_mit_abschluss() {
    let d = mit_fenster();
    let mut b = Book::default();
    let p = Pt::new(2., 2.);
    let rb = geometrie::rohbau(&d, &b);
    let rl = rb.fenster[&9];
    // Der Rahmen sitzt nach dem Wandmodell: 123 mm Laibung zum Raum, 15 mm Putz.
    assert!((rl.tiefe[1] - 0.123).abs() < 1e-6 && (rl.putz[1] - 0.015).abs() < 1e-9, "{rl:?}");
    let wb = anlegen(&d, &mut b, "WB-02", p).unwrap();
    let l = lage(&d, &b, wb);
    assert_eq!(l.laibungen.len(), 1);
    let lb = &l.laibungen[0];
    assert!(lb.stoff == Stoff::Platte && !lb.nur_bruestung && lb.koerper.len() == 4);
    let (t, s, pz) = (0.123, 0.025, 0.015);
    let soll = t * (2. * (1.2 - pz) + 2. * (1.5 - 2. * pz - 2. * s));
    assert!((lb.flaeche - soll).abs() < 1e-6, "{} {soll}", lb.flaeche);
    // Seiten von der Brüstung bis unter den Wandputz am Sturz.
    let h = l.hoehen;
    let seite = &lb.koerper[0];
    assert!((seite.unten - (h.ffb + 0.9)).abs() < 1e-9 && (seite.oben - (h.ffb + 2.1 - pz)).abs() < 1e-9);
    // Die Laibung liegt in der Wand zwischen Wandfläche und Rahmen.
    for k in &lb.koerper {
        for q in geometrie::dreiecke(&k.flaeche).iter().flatten() {
            assert!(q.y > 0.15 - t - 1e-6 && q.y < 0.15 + 1e-6, "{q:?}");
        }
    }
    // Vor dem Fenster ist das Band in Fensterhöhe offen, darunter geschlossen.
    let m = Pt::new(2.75, 0.15 + 0.03);
    assert!(liegt_in(&l.scheibe(&l.umriss, h.ffb + 0.5), m));
    assert!(!liegt_in(&l.scheibe(&l.umriss, h.ffb + 1.5), m));
    let ansicht = l.laenge * (h.decke - h.rohdecke) - 1.8;
    assert!(l.teile.iter().all(|t| (t.ansicht - ansicht).abs() < 0.05), "{ansicht}");
    // Mengen: eigene Zeile für die Laibungen.
    let z = ansicht::mengenzeilen(&d, &b);
    let zeile = z.iter().find(|z| z.schicht.starts_with("Laibung")).unwrap();
    assert!((zeile.flaeche - soll).abs() < 1e-6 && (zeile.volumen.unwrap() - soll * s).abs() < 1e-9);
    // Putz WB-01 auf verputzter Wand: Seiten und Sturz verputzt das Wandmodell,
    // die Bekleidung ergänzt nur die Brüstung.
    let (neu, _) = Auftrag::Typ { ausbau: wb, typ: "WB-01".into() }.anwenden(&d, &b).unwrap();
    b.ausbau = neu;
    let lb = lage(&d, &b, wb).laibungen.remove(0);
    assert!(lb.nur_bruestung && lb.koerper.len() == 1 && lb.stoff == Stoff::Putz);
    assert!((lb.flaeche - t * (1.5 - 2. * pz)).abs() < 1e-6);
    // 3D mit Laibung, alle Punkte zwischen Rohdecke und Decke.
    let mut n = 0;
    ansicht::flaechen(&d, &b, 0., None, |tri, _| {
        n += 1;
        assert!(tri.iter().all(|(_, z)| *z >= h.rohdecke - 1e-9 && *z <= h.decke + 1e-9));
    });
    assert!(n >= 12);
}

/// Freier Bereich als Polygon über das Werkzeug: Er endet an der Wand und
/// ist ein Schritt im Verlauf.
#[test]
fn freier_bereich_gezeichnet() {
    let (d, b) = haus();
    let mut p = crate::app::Plan::new(&eframe::egui::Context::default());
    p.doc = d;
    p.book = b;
    p.ausbau_bereich_starten("FB-03");
    assert!(p.ausbau_bereich_aktiv());
    // Polygon über die Trennwand 9 bei x = 5,60 m.
    for (x, y) in [(4.6, 1.2), (6.6, 1.2), (6.6, 2.0), (4.6, 2.0)] {
        assert!(p.ausbau.zeichnen.setzen(Pt::new(x, y), 1e-3).is_none());
    }
    let k = p.ausbau.zeichnen.schliessen().unwrap();
    p.ausbau_bereich_abschliessen(k);
    assert_eq!(p.book.ausbau.liste.len(), 1);
    let a = p.book.ausbau.liste.values().next().unwrap().clone();
    assert!(matches!(a.ort, Ort::Bereich { .. }) && a.typ.id == "FB-03");
    let l = lage(&p.doc, &p.book, a.id);
    let wand9 = p.doc.items.iter().find(|i| i.id == 9).unwrap().thick;
    assert!((inhalt(&l.umriss) - (2.0 - wand9) * 0.8).abs() < 1e-6, "{}", inhalt(&l.umriss));
    // Ein Raumbelag links überlagert den Bereich und wird abgewiesen.
    let e = Auftrag::Anlegen { ebene: 0, typ: "FB-01".into(), ort: Ort::Raum { punkt: LINKS }, waende: vec![] }
        .anwenden(&p.doc, &p.book)
        .unwrap_err();
    assert!(e.contains("überlagern"), "{e}");
    // Wandbekleidung als freier Bereich gibt es nicht.
    p.ausbau_bereich_starten("WB-01");
    assert_ne!(p.ausbau.bereich.as_deref(), Some("WB-01"));
    // Werkzeugwechsel beendet das Zeichnen, Strg+Z nimmt den Bereich zurück.
    p.ausbau_bereich_starten("DB-01");
    p.tool(crate::app::Tool::Select);
    assert!(p.ausbau.bereich.is_none());
    p.history(false);
    assert!(p.book.ausbau.is_empty());
}
