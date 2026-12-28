//! BIM-14 · Abnahmefälle für Öffnung und Verschattung. Alle Beispiele sind
//! synthetisch.
use super::ansicht::{flaechen, schnitt, tabelle, zeilen};
use super::auftrag::Auftrag;
use super::*;
use crate::app::Plan;
use crate::kern::{Doc, Item, Kind, Pt};
use eframe::egui::Context;

fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-9, "{a} != {b}");
}

/// Raum 6 × 4 m mit 36 cm Außenwänden, 2,75 m hoch. Wand 1 liegt auf y = 0.
pub(super) fn raum() -> Doc {
    let ecken = [(0., 0.), (6., 0.), (6., 4.), (0., 4.)];
    let items = (0..4)
        .map(|i| {
            let (a, b) = (ecken[i], ecken[(i + 1) % 4]);
            Item {
                id: i as u32 + 1,
                kind: Kind::Wall,
                a: Pt::new(a.0, a.1),
                b: Pt::new(b.0, b.1),
                thick: 0.36,
                height: 2.75,
                ..Item::default()
            }
        })
        .collect();
    let d = Doc { items, ..Doc::default() };
    crate::kern::validate(&d).unwrap();
    d
}

struct Stand {
    doc: Doc,
    o: Oeffnungen,
}
impl Stand {
    fn neu() -> Self {
        Self { doc: raum(), o: Oeffnungen::default() }
    }
    fn tu(&mut self, a: Auftrag) -> u32 {
        let (d, o, id, _) = a.anwenden(&self.doc, &self.book(), true).unwrap();
        self.doc = d;
        self.o = o;
        id.unwrap_or(0)
    }
    fn fehler(&self, a: Auftrag) -> String {
        a.anwenden(&self.doc, &self.book(), true).unwrap_err()
    }
    fn item(&self, id: u32) -> &Item {
        self.doc.items.iter().find(|i| i.id == id).unwrap()
    }
    fn wand(&self, id: u32) -> &Item {
        let host = self.item(id).host;
        self.item(host)
    }
    fn masse(&self, id: u32) -> Masse {
        masse(self.item(id), self.o.zu(id).unwrap())
    }
    fn book(&self) -> Book {
        Book { oeffnungen: self.o.clone(), ..Book::default() }
    }
}

fn setzen(bauart: &str) -> Auftrag {
    voll(1, 3., bauart, None, None)
}
fn voll(wand: u32, mitte: f64, bauart: &str, anschlag: Option<(Seite, Richtung)>, v: Option<Verschattung>) -> Auftrag {
    Auftrag::Setzen {
        wand,
        mitte,
        bauart: bauart.into(),
        breite: None,
        hoehe: None,
        bruestung: None,
        band: anschlag.map(|a| a.0),
        richtung: anschlag.map(|a| a.1),
        verschattung: v,
    }
}
fn rollladen(lage: Kastenlage) -> Verschattung {
    let mut v = Verschattung::vorgabe(Verschattungsart::Rollladen);
    v.kasten.as_mut().unwrap().lage = lage;
    v
}

/// Größte Ausdehnung aller 3D-Flächen entlang der Wand 1 und in der Höhe.
fn ausdehnung(s: &Stand) -> ([f64; 2], [f64; 2]) {
    let (mut x, mut z) = ([f64::MAX, f64::MIN], [f64::MAX, f64::MIN]);
    flaechen(&s.doc, &s.book(), 0., None, |tri, _| {
        for (p, h) in tri {
            x = [x[0].min(p.x), x[1].max(p.x)];
            z = [z[0].min(h), z[1].max(h)];
        }
    });
    (x, z)
}

#[test]
fn abnahme_breitenaenderung_fuehrt_ansicht_rohbau_beschattung_und_bestellliste_nach() {
    let mut s = Stand::neu();
    let id = s.tu(voll(1, 3., "fenster_dk", None, Some(rollladen(Kastenlage::Aufsatz))));
    let m = s.masse(id);
    near(m.rohbau[0], 1.01);
    near(m.rohbau[1], 1.385);
    near(m.stock[0], 0.98);
    near(m.stock[1], 1.385 - 0.015 - 0.03 - 0.22);
    near(m.licht[0], 0.82);
    near(m.kasten.unwrap()[0], 0.98);
    near(m.behang.unwrap()[0], 0.93);

    s.tu(Auftrag::Masse { id, bezug: Bezug::Rohbau, breite: Some(1.51), hoehe: None, bruestung: None });
    // Rohbauöffnung = Wandaussparung der Zeichnung, die Mitte bleibt stehen.
    let i = s.item(id);
    near(i.a.dist(i.b), 1.51);
    near(i.opening_center(s.wand(id)), 3.);
    crate::kern::validate(&s.doc).unwrap();
    let m = s.masse(id);
    near(m.stock[0], 1.48);
    near(m.licht[0], 1.32);
    near(m.fluegel[0].1, 1.32);
    // Beschattung: Kasten so lang wie der Stock, Behang zwischen den Schienen.
    near(m.kasten.unwrap()[0], 1.48);
    near(m.behang.unwrap()[0], 1.43);
    near(m.kasten_z[0], m.stock_z[1]);
    near(m.kasten_z[1], m.sturz - 0.015);

    // Bestellliste: dieselben Maße.
    let book = s.book();
    let z = zeilen(&s.doc, &book);
    assert_eq!(z.len(), 1);
    assert_eq!(z[0].masse, m);
    assert_eq!(z[0].kennung, kennung(s.item(id)));
    let t = tabelle(&s.doc, &book, &crate::ausgabe::Meta::default()).unwrap();
    assert_eq!(t.rows.len(), 1);
    let zeile = t.rows[0].join(" | ");
    for teil in [
        format!("{} × {}", mm(1.51), mm(1.385)),
        format!("{} × {}", mm(1.48), mm(m.stock[1])),
        format!("Behang {} × {}", mm(1.43), mm(m.behang.unwrap()[1])),
        "Rollladen · Aufsatzkasten".to_owned(),
    ] {
        assert!(zeile.contains(&teil), "{teil} fehlt in {zeile}");
    }

    // 3D: Flügel, Kasten und Einbaufuge füllen genau die Rohbauöffnung um die
    // Öffnungsmitte, von der Brüstung bis zum Sturz.
    let (x, h) = ausdehnung(&s);
    near(x[0], 3. - 0.755);
    near(x[1], 3. + 0.755);
    near(h[0], m.bruestung);
    near(h[1], m.sturz);

    // Schnitt quer durch die Öffnung: genau der Kasten. Die Rahmenprofile
    // zeichnet das Schnittbild selbst, hier kämen sie doppelt.
    let q = schnitt(&s.doc, &book, Pt::new(3., -2.), Pt::new(3., 2.));
    assert_eq!(q.len(), 1, "{} Schnittflächen", q.len());
    let hoch = q.iter().flat_map(|(v, _)| v.iter().map(|p| p[1])).fold(f64::MIN, f64::max);
    let tief = q.iter().flat_map(|(v, _)| v.iter().map(|p| p[1])).fold(f64::MAX, f64::min);
    near(hoch, m.kasten_z[1]);
    near(tief, m.kasten_z[0]);
}

#[test]
fn mass_mit_bezug_stock_und_licht_fuehrt_die_rohbauoeffnung() {
    let mut s = Stand::neu();
    let id = s.tu(setzen("fenster_2"));
    s.tu(Auftrag::Masse { id, bezug: Bezug::Stock, breite: Some(1.2), hoehe: Some(1.2), bruestung: None });
    let m = s.masse(id);
    near(m.stock[0], 1.2);
    near(m.stock[1], 1.2);
    near(m.rohbau[0], 1.23);
    near(m.rohbau[1], 1.245);
    s.tu(Auftrag::Masse { id, bezug: Bezug::Licht, breite: Some(1.), hoehe: None, bruestung: Some(1.) });
    let m = s.masse(id);
    near(m.licht[0], 1.);
    near(m.bruestung, 1.);
    // Zwei Flügel und ein Pfosten füllen das lichte Maß.
    near(m.fluegel[0].1 + m.fluegel[1].1 + 0.1, 1.);
    near(m.fluegel[1].0, 0.08 + m.fluegel[0].1 + 0.1);
    // Zu schmal: Der Stand bleibt.
    let e = s.fehler(Auftrag::Masse { id, bezug: Bezug::Rohbau, breite: Some(0.4), hoehe: None, bruestung: None });
    assert!(e.contains("Flügel") || e.contains("lichtes Maß"), "{e}");
}

#[test]
fn anschlag_spiegeln_bei_fenster_und_tuer() {
    let mut s = Stand::neu();
    let f = s.tu(setzen("fenster_2"));
    let vorher = s.o.zu(f).unwrap().clone();
    assert_eq!(vorher.fluegel[0].art, Fluegelart::Dreh);
    // Bei mehreren Flügeln zählt die Bandseite des Gehflügels (Dreh-Kipp).
    assert_eq!(anschlag(s.item(f), s.wand(f), &vorher), (Seite::Rechts, Richtung::Innen));
    s.tu(Auftrag::Spiegeln { id: f });
    let a = s.o.zu(f).unwrap().clone();
    assert_eq!(anschlag(s.item(f), s.wand(f), &a).0, Seite::Links);
    assert_eq!(a.fluegel[0].art, Fluegelart::DrehKipp);
    assert_eq!((a.fluegel[0].band, a.fluegel[1].band), (Seite::Links, Seite::Rechts));
    assert_ne!(a.teilung(), vorher.teilung());
    s.tu(Auftrag::Spiegeln { id: f });
    assert_eq!(s.o.zu(f).unwrap(), &vorher);
    s.tu(Auftrag::Anschlag { id: f, band: None, richtung: Some(Richtung::Aussen) });
    assert_eq!(s.o.zu(f).unwrap().richtung, Richtung::Aussen);

    let mut s = Stand::neu();
    let t = s.tu(voll(1, 3., "tuer_haus", Some((Seite::Links, Richtung::Innen)), None));
    let a = s.o.zu(t).unwrap().clone();
    assert_eq!(anschlag(s.item(t), s.wand(t), &a), (Seite::Links, Richtung::Innen));
    let (band, blatt) = (s.item(t).a, s.item(t).leaf());
    s.tu(Auftrag::Spiegeln { id: t });
    assert_eq!(anschlag(s.item(t), s.wand(t), &a), (Seite::Rechts, Richtung::Innen));
    // Das Band sitzt jetzt am anderen Ende, die Öffnung selbst bleibt.
    assert!(s.item(t).a.dist(band) > 0.5);
    near(s.item(t).opening_center(s.wand(t)), 3.);
    s.tu(Auftrag::Anschlag { id: t, band: None, richtung: Some(Richtung::Aussen) });
    assert_eq!(anschlag(s.item(t), s.wand(t), &a), (Seite::Rechts, Richtung::Aussen));
    s.tu(Auftrag::Anschlag { id: t, band: Some(Seite::Links), richtung: Some(Richtung::Innen) });
    assert!(s.item(t).a.dist(band) < 1e-9 && s.item(t).leaf().dist(blatt) < 1e-9);
    // Die Bestellliste nennt den Anschlag.
    assert_eq!(zeilen(&s.doc, &s.book())[0].anschlag, "links · nach innen");
}

#[test]
fn einfache_tuer_bleibt_beim_spiegeln_ohne_ausstattung() {
    let mut s = Stand::neu();
    let item = crate::kern::opening(&s.doc, 1, Pt::new(3., 0.), Kind::Door, 0.9).unwrap();
    s.doc = crate::anschluss::apply(&s.doc, &[crate::kern::Op::Add { item }], true).unwrap();
    let id = s.doc.items.last().unwrap().id;
    let band = s.item(id).a;
    s.tu(Auftrag::Spiegeln { id });
    assert!(s.o.is_empty());
    assert!(s.item(id).a.dist(band) > 0.5);
}

#[test]
fn schiebeanlage_ohne_pfosten_und_schiebetuer_mit_eigenem_symbol() {
    let mut s = Stand::neu();
    let id = s.tu(setzen("hebeschiebe"));
    let a = s.o.zu(id).unwrap().clone();
    assert!(a.schiebt());
    assert!(a.fluegel.iter().any(|f| f.art == Fluegelart::Hebeschiebe));
    let m = s.masse(id);
    near(m.bruestung, 0.);
    near(m.fluegel.iter().map(|f| f.1).sum::<f64>(), m.licht[0]);
    // Breiter: Die Felder teilen sich das neue lichte Maß im selben Verhältnis.
    let anteil = m.fluegel[0].1 / m.licht[0];
    s.tu(Auftrag::Masse { id, bezug: Bezug::Rohbau, breite: Some(3.5), hoehe: None, bruestung: None });
    let m = s.masse(id);
    near(m.fluegel[0].1 / m.licht[0], anteil);
    near(m.fluegel.iter().map(|f| f.1).sum::<f64>(), m.licht[0]);
    assert!(zeilen(&s.doc, &s.book())[0].teilung.contains("Hebeschiebe"));
    // Ein einzelnes Schiebefeld ist keine Anlage.
    let e = s.fehler(Auftrag::Teilung { id, fluegel: vec![Fluegel::neu(Fluegelart::Schiebe, Seite::Links)] });
    assert!(e.contains("mindestens zwei Felder"), "{e}");
    // Kippflügel gibt es an Türen nicht.
    let mut s = Stand::neu();
    let t = s.tu(setzen("tuer_schiebe"));
    assert!(s.o.eigenes_symbol(s.item(t)));
    let e = s.fehler(Auftrag::Teilung { id: t, fluegel: vec![Fluegel::neu(Fluegelart::Kipp, Seite::Links)] });
    assert!(e.contains("Türflügel"), "{e}");
    let e = s.fehler(Auftrag::Bauart { id: t, bauart: "fenster_dk".into() });
    assert!(e.contains("Bauart für Fenster"), "{e}");
}

#[test]
fn rollladen_raffstore_und_fensterladen_folgen_der_oeffnung() {
    let mut s = Stand::neu();
    let id = s.tu(setzen("fenster_dk"));
    let ohne = s.masse(id);
    assert!(ohne.kasten.is_none() && ohne.behang.is_none() && ohne.laden.is_none());

    // Aufsatzkasten: Der Stock wird um die Kastenhöhe niedriger.
    s.tu(Auftrag::Verschattung { id, verschattung: Some(rollladen(Kastenlage::Aufsatz)) });
    let m = s.masse(id);
    near(m.stock[1], ohne.stock[1] - 0.22);
    near(m.behang.unwrap()[1], m.stock[1]);

    // Vorbaukasten: Das Stockmaß bleibt, der Kasten hängt unter dem Sturz.
    s.tu(Auftrag::Verschattung { id, verschattung: Some(Verschattung::vorgabe(Verschattungsart::Raffstore)) });
    let m = s.masse(id);
    assert_eq!(m.stock, ohne.stock);
    near(m.kasten_z[1], m.sturz - 0.015);
    near(m.behang.unwrap()[1], m.stock[1] - 0.24);

    // Sturzkasten: über der Öffnung, so lang wie die Rohbauöffnung.
    s.tu(Auftrag::Verschattung { id, verschattung: Some(rollladen(Kastenlage::Sturz)) });
    let m = s.masse(id);
    assert_eq!(m.stock, ohne.stock);
    near(m.kasten.unwrap()[0], m.rohbau[0]);
    near(m.kasten_z[0], m.sturz);
    // Reicht der Kasten über die Wand, wird die Änderung abgelehnt.
    let e = s.fehler(Auftrag::Masse { id, bezug: Bezug::Rohbau, breite: None, hoehe: Some(1.7), bruestung: None });
    assert!(e.contains("Sturzkasten reicht über die Wand"), "{e}");

    // Fensterläden: ab 90 cm zwei Läden in halber Breite.
    s.tu(Auftrag::Verschattung { id, verschattung: Some(Verschattung::vorgabe(Verschattungsart::Fensterladen)) });
    let (n, l) = s.masse(id).laden.unwrap();
    assert_eq!(n, 2);
    near(l[0], 0.505);
    s.tu(Auftrag::Masse { id, bezug: Bezug::Rohbau, breite: Some(0.8), hoehe: None, bruestung: None });
    let (n, l) = s.masse(id).laden.unwrap();
    assert_eq!(n, 1);
    near(l[0], 0.8);
    assert!(zeilen(&s.doc, &s.book())[0].verschattung.starts_with("Fensterladen · 1 × "));

    // Ein Laden mit Kasten ist widersprüchlich.
    let mut falsch = rollladen(Kastenlage::Aufsatz);
    falsch.art = Verschattungsart::Fensterladen;
    assert!(s.fehler(Auftrag::Verschattung { id, verschattung: Some(falsch) }).contains("keinen Kasten"));
    s.tu(Auftrag::Verschattung { id, verschattung: None });
    assert_eq!(s.masse(id).laden, None);
}

#[test]
fn aussenseite_zeigt_vom_raum_weg() {
    let mut s = Stand::neu();
    for wand in 1..=4 {
        let w = s.item(wand).clone();
        let id = s.tu(voll(wand, w.a.dist(w.b) / 2., "fenster_fest", None, None));
        let lage = Lage::neu(s.item(id), s.wand(id), s.o.zu(id).unwrap().aussen);
        let draussen = lage.mitte + lage.aussen * 1.;
        assert!(
            draussen.dist(Pt::new(3., 2.)) > lage.mitte.dist(Pt::new(3., 2.)),
            "Wand {wand}: außen zeigt in den Raum"
        );
    }
    let id = 5;
    s.tu(Auftrag::Aussenseite { id, seite: s.o.zu(id).unwrap().aussen.andere() });
    let lage = Lage::neu(s.item(id), s.wand(id), s.o.zu(id).unwrap().aussen);
    assert!((lage.mitte + lage.aussen).dist(Pt::new(3., 2.)) < lage.mitte.dist(Pt::new(3., 2.)));
}

#[test]
fn auftrag_als_json_fuer_agenten() {
    let a = Auftrag::aus_json(
        r#"{"auftrag":"setzen","wand":1,"mitte":2.5,"bauart":"fenster_3","breite":2.01,
            "verschattung":{"art":"raffstore","kasten":{"lage":"vorbau","hoehe":0.24,"tiefe":0.13},"fuehrung":0.025}}"#,
    )
    .unwrap();
    let mut s = Stand::neu();
    let id = s.tu(a.clone());
    near(s.masse(id).rohbau[0], 2.01);
    assert_eq!(s.o.zu(id).unwrap().fluegel.len(), 3);
    assert_eq!(Auftrag::aus_json(&serde_json::to_string(&a).unwrap()).unwrap(), a);
    let b = Auftrag::aus_json(&format!(r#"{{"auftrag":"masse","id":{id},"bezug":"stock","breite":1.8}}"#)).unwrap();
    s.tu(b);
    near(s.masse(id).stock[0], 1.8);
    assert_eq!(
        Auftrag::aus_json(&format!(r#"{{"auftrag":"spiegeln","id":{id}}}"#)).unwrap(),
        Auftrag::Spiegeln { id }
    );
    assert!(Auftrag::aus_json(r#"{"auftrag":"spiegeln","id":1,"extra":true}"#).is_err());
    assert!(Auftrag::aus_json(r#"{"auftrag":"sprengen","id":1}"#).unwrap_err().contains("unlesbar"));
    assert!(s.fehler(setzen("unbekannt")).contains("unbekannt"));
    assert!(s.fehler(Auftrag::Spiegeln { id: 99 }).contains("99"));
}

#[test]
fn zuruecksetzen_und_entfernen() {
    let mut s = Stand::neu();
    let id = s.tu(setzen("fenster_dk"));
    let item = s.item(id).clone();
    s.tu(Auftrag::Zuruecksetzen { id });
    assert!(s.o.is_empty());
    assert_eq!(s.item(id), &item);
    let id = s.tu(Auftrag::Bauart { id, bauart: "fenster_fest".into() });
    assert_eq!(s.o.zu(id).unwrap().vorlage, "fenster_fest");
    s.tu(Auftrag::Entfernen { id });
    assert!(s.o.is_empty());
    assert!(s.doc.items.iter().all(|i| i.id != id));
    assert_eq!(s.doc.items.len(), 4);
}

#[test]
fn ruecknahme_und_wiederholen_im_verlauf() {
    let ctx = Context::default();
    let mut p = Plan::new(&ctx);
    p.replace(raum(), "Raum");
    setzen("fenster_dk").ausfuehren(&mut p).unwrap();
    let id = p.doc.items.iter().find(|i| i.kind == Kind::Window).unwrap().id;
    let (doc1, o1) = (p.doc.clone(), p.book.oeffnungen.clone());
    Auftrag::Masse { id, bezug: Bezug::Rohbau, breite: Some(1.51), hoehe: None, bruestung: None }
        .ausfuehren(&mut p)
        .unwrap();
    assert!(p.notice.as_ref().is_some_and(|n| n.0.contains("Stock 1480")), "{:?}", p.notice);
    Auftrag::Verschattung { id, verschattung: Some(rollladen(Kastenlage::Aufsatz)) }.ausfuehren(&mut p).unwrap();
    let (doc3, o3) = (p.doc.clone(), p.book.oeffnungen.clone());
    assert_eq!(doc3, {
        // Die Verschattung ändert die Zeichnung nicht.
        let mut d = doc1.clone();
        let w = d.items[0].clone();
        let i = d.items.iter_mut().find(|i| i.id == id).unwrap();
        i.set_opening_span(&w, 3., 1.51);
        d
    });
    p.history(false);
    assert!(p.book.oeffnungen.zu(id).unwrap().verschattung.is_none());
    p.history(false);
    assert_eq!((&p.doc, &p.book.oeffnungen), (&doc1, &o1));
    p.history(false);
    assert!(p.doc.items.iter().all(|i| i.kind == Kind::Wall) && p.book.oeffnungen.is_empty());
    for _ in 0..3 {
        p.history(true);
    }
    assert_eq!((&p.doc, &p.book.oeffnungen), (&doc3, &o3));
    // Löschen der Öffnung in der Zeichnung räumt die Ausstattung mit ab.
    assert!(p.execute(&[crate::kern::Op::Delete { id }]));
    assert!(p.book.oeffnungen.is_empty());
    p.history(false);
    assert_eq!(p.book.oeffnungen, o3);
    // Ein abgelehnter Auftrag ändert nichts.
    let vorher = (p.doc.clone(), p.book.clone());
    assert!(!p.oeffnung_auftrag(Auftrag::Masse {
        id,
        bezug: Bezug::Rohbau,
        breite: Some(9.),
        hoehe: None,
        bruestung: None
    }));
    assert!(p.doc == vorher.0 && p.book == vorher.1);
}

#[test]
fn speichern_laden_und_alter_bestand() {
    let mut s = Stand::neu();
    let f = s.tu(voll(1, 3., "fenster_2", None, Some(rollladen(Kastenlage::Vorbau))));
    let t = s.tu(voll(3, 2., "tuer_schiebe", None, None));
    let book = s.book();
    book.oeffnungen.pruefe(&s.doc, &book).unwrap();
    let path = std::env::temp_dir().join(format!("{}.kplan", crate::ausgabe::uid()));
    crate::modellkern::save(&path, &s.doc, &book, None).unwrap();
    let geladen = crate::modellkern::load(&path);
    std::fs::remove_file(path).unwrap();
    let (doc, book2, _) = geladen.unwrap();
    assert_eq!(doc, s.doc);
    assert_eq!(book2.oeffnungen, s.o);
    assert_eq!(zeilen(&doc, &book2), zeilen(&s.doc, &book));
    assert_eq!(zeilen(&doc, &book2).iter().map(|z| z.id).collect::<Vec<_>>(), vec![f, t]);

    // Alter Bestand: Ein Projekt ohne Ausstattung kennt das Feld nicht und
    // schreibt es auch nicht. Tabelle, 3D und Schnitt bleiben leer.
    let alt = serde_json::to_value(Book::default()).unwrap();
    assert!(alt.get("oeffnungen").is_none());
    let leer: Book = serde_json::from_value(alt).unwrap();
    assert!(leer.oeffnungen.is_empty());
    let mut d = raum();
    let item = crate::kern::opening(&d, 1, Pt::new(3., 0.), Kind::Window, 1.2).unwrap();
    d = crate::anschluss::apply(&d, &[crate::kern::Op::Add { item }], true).unwrap();
    assert!(tabelle(&d, &leer, &crate::ausgabe::Meta::default()).is_none());
    assert!(schnitt(&d, &leer, Pt::new(3., -2.), Pt::new(3., 2.)).is_empty());
    let mut n = 0;
    flaechen(&d, &leer, 0., None, |_, _| n += 1);
    assert_eq!(n, 0);
    assert!(!leer.oeffnungen.eigenes_symbol(d.items.last().unwrap()));

    // Verwaiste oder unpassende Ausstattung fällt beim Abgleich weg.
    let mut book = s.book();
    book.oeffnungen.0.insert(77, vorlage("fenster_dk").unwrap().ausstattung());
    book.sync(&s.doc);
    assert_eq!(book.oeffnungen, s.o);
}

#[test]
fn jede_bauart_laesst_sich_setzen_und_pruefen() {
    for id in BAUARTEN {
        let v = vorlage(id).unwrap();
        assert_eq!(v.id, id);
        assert_eq!(standard(v.kind) == id, id == STANDARD_FENSTER || id == STANDARD_TUER);
        let mut s = Stand::neu();
        let nr = s.tu(setzen(id));
        let m = s.masse(nr);
        near(m.rohbau[0], v.masse[0]);
        assert!(m.licht[0] > 0.2 && m.stock[0] < m.rohbau[0], "{id}");
        assert_eq!(m.fluegel.len(), v.fluegel.len());
        s.o.pruefe(&s.doc, &s.book()).unwrap();
        assert!(bauarten(v.kind).iter().any(|b| b.id == id));
        let mut n = 0;
        flaechen(&s.doc, &s.book(), 0., None, |_, _| n += 1);
        // Jede Bauart zeigt in 3D mindestens ihre Einbaufuge.
        assert!(n > 0, "{id}: kein 3D-Körper");
    }
    assert!(vorlage("gibt_es_nicht").is_none());
}

#[test]
fn einbaufuge_und_stulp_der_zweifluegeligen_tuer_in_3d() {
    let zaehle = |s: &Stand, farbe: [u8; 3]| {
        let (mut n, mut x) = (0, [f64::MAX, f64::MIN]);
        flaechen(&s.doc, &s.book(), 0., None, |tri, f| {
            if f == farbe {
                n += 1;
                for (p, _) in tri {
                    x = [x[0].min(p.x), x[1].max(p.x)];
                }
            }
        });
        (n, x)
    };
    const FUGE: [u8; 3] = [72, 76, 80];
    const STULP: [u8; 3] = [112, 90, 64];
    let mut s = Stand::neu();
    let id = s.tu(setzen("tuer_2"));
    let m = s.masse(id);
    // Drei Fugenbänder (links, rechts, oben), unten steht die Tür auf dem Boden.
    let (n, x) = zaehle(&s, FUGE);
    assert_eq!(n, 3 * 12);
    near(x[0], 3. - m.rohbau[0] / 2.);
    near(x[1], 3. + m.rohbau[0] / 2.);
    // Ein Stulp in der Mitte teilt das Blatt in zwei Flügel.
    let (n, x) = zaehle(&s, STULP);
    assert_eq!(n, 12);
    near((x[0] + x[1]) / 2., 3.);
    // Die einflügelige Tür hat keinen Stulp, das Fenster eine Fuge auch unten.
    let mut s = Stand::neu();
    s.tu(setzen("tuer_innen"));
    assert_eq!(zaehle(&s, STULP).0, 0);
    let mut s = Stand::neu();
    s.tu(setzen("fenster_fest"));
    assert_eq!(zaehle(&s, FUGE).0, 4 * 12);
}

#[test]
fn kopie_uebernimmt_die_ausstattung() {
    let mut s = Stand::neu();
    let id = s.tu(voll(1, 3., "fenster_2", None, Some(rollladen(Kastenlage::Aufsatz))));
    let mut o = s.o.clone();
    o.kopieren(id, 40);
    o.kopieren(99, 41);
    assert_eq!(o.zu(40), s.o.zu(id));
    assert!(o.zu(41).is_none());

    // Duplizieren in den Eigenschaften: ein Schritt, Kopie mit Ausstattung.
    let ctx = Context::default();
    let mut p = Plan::new(&ctx);
    p.replace(raum(), "Raum");
    voll(1, 1.5, "fenster_2", None, Some(rollladen(Kastenlage::Aufsatz))).ausfuehren(&mut p).unwrap();
    let quelle = p.doc.items.iter().find(|i| i.kind == Kind::Window).unwrap().clone();
    let mut kopie = quelle.clone();
    kopie.id = 0;
    let w = p.doc.items[0].clone();
    kopie.set_opening_span(&w, 4., quelle.a.dist(quelle.b));
    assert!(p.oeffnung_duplizieren(quelle.id, kopie));
    let neu = p.doc.items.iter().rev().find(|i| i.kind == Kind::Window).unwrap().id;
    assert_ne!(neu, quelle.id);
    assert_eq!(p.book.oeffnungen.zu(neu), p.book.oeffnungen.zu(quelle.id));
    assert_eq!(zeilen(&p.doc, &p.book).len(), 2);
    p.history(false);
    assert_eq!(p.book.oeffnungen.0.len(), 1);
    assert_eq!(p.doc.items.iter().filter(|i| i.kind == Kind::Window).count(), 1);

    // Geschosskopie: Das neue Geschoss führt dieselben Bauarten.
    p.history(true);
    p.create_building(Some(true)).unwrap();
    let h = p.book.house.as_ref().expect("Haus mit zwei Geschossen");
    assert_eq!(h.levels.len(), 2);
    assert_eq!(p.book.oeffnungen.0.len(), 4, "{:?}", p.notice);
    let z = zeilen(&p.doc, &p.book);
    assert_eq!(z.iter().filter(|z| z.ebene == 1).count(), 2);
    assert!(z.iter().all(|z| z.verschattung.starts_with("Rollladen")));
}

/// Ecken aller Körper einer Farbe: (Punkt, Höhe).
fn ecken(p: &Plan, farbe: [u8; 3]) -> Vec<(Pt, f64)> {
    let mut v = Vec::new();
    flaechen(&p.doc, &p.book, 0., None, |tri, f| {
        if f == farbe {
            v.extend(tri);
        }
    });
    assert!(!v.is_empty(), "Keine Körper der Farbe {farbe:?}");
    v
}

#[test]
fn bogenwand_und_anlauf_tragen_die_oeffnung_mit() {
    use crate::baukoerper::wandform::Profile;
    const FUGE: [u8; 3] = [72, 76, 80];
    let ctx = Context::default();
    let mut p = Plan::new(&ctx);
    p.replace(raum(), "Raum");
    voll(1, 3., "fenster_dk", None, Some(rollladen(Kastenlage::Aufsatz))).ausfuehren(&mut p).unwrap();
    let id = p.doc.items.iter().find(|i| i.kind == Kind::Window).unwrap().id;
    let gerade = ecken(&p, FUGE);
    let (y0, y1) = gerade.iter().fold((f64::MAX, f64::MIN), |(a, b), (q, _)| (a.min(q.y), b.max(q.y)));
    assert!(y0 > -0.3 && y1 < 0.3, "Gerade Wand {y0} … {y1}");

    // Bogen mit 0,4 m Stich nach innen: Die Öffnungsmitte liegt bei y = 0,4.
    let wand = p.doc.items[0].clone();
    let mut form = Profile::from_wall(&wand, &p.book);
    form.bow = 0.4;
    p.wandform_setzen(1, Some(form.clone()), false).unwrap();
    let bogen = ecken(&p, FUGE);
    for (q, _) in &bogen {
        assert!(q.y > y0 + 0.4 - 0.02 && q.y < y1 + 0.4 + 0.02, "Körper neben dem Bogen: {q:?}");
    }
    let kasten = schnitt(&p.doc, &p.book, Pt::new(3., -2.), Pt::new(3., 2.));
    assert_eq!(kasten.len(), 1, "Der Kasten liegt im Schnitt auf dem Bogen");

    // Ein gerades Element von 3 m Breite passt in einen engen Bogen nicht.
    form.bow = 2.9;
    p.wandform_setzen(1, Some(form.clone()), false).unwrap();
    let vorher = (p.doc.clone(), p.book.clone());
    let e = Auftrag::Masse { id, bezug: Bezug::Rohbau, breite: Some(3.), hoehe: None, bruestung: None }
        .ausfuehren(&mut p)
        .unwrap_err();
    assert!(e.contains("gekrümmt"), "{e}");
    assert!(p.doc == vorher.0 && p.book == vorher.1);

    // Anlauf 0,1 m je Meter: Die Körper neigen sich mit der Wand nach innen.
    form.bow = 0.;
    form.lean = 0.1;
    p.wandform_setzen(1, Some(form), false).unwrap();
    let schraeg = ecken(&p, FUGE);
    for (q, h) in &schraeg {
        let y = q.y - 0.1 * h;
        assert!(y > y0 - 1e-6 && y < y1 + 1e-6, "Körper nicht mit der Wand geneigt: {q:?} in {h} m");
    }
    let oben = schraeg.iter().map(|(q, _)| q.y).fold(f64::MIN, f64::max);
    assert!(oben > y1 + 0.2, "Oben {oben} gegenüber {y1}");
}

#[test]
fn wandform_schraege_laibung_und_geneigter_wandkopf() {
    use crate::baukoerper::wandform::{Profile, Splay};
    let ctx = Context::default();
    let mut p = Plan::new(&ctx);
    p.replace(raum(), "Raum");
    voll(1, 3., "fenster_dk", None, Some(Verschattung::vorgabe(Verschattungsart::Fensterladen))).ausfuehren(&mut p).unwrap();
    let id = p.doc.items.iter().find(|i| i.kind == Kind::Window).unwrap().id;
    let ohne = zeilen(&p.doc, &p.book)[0].masse.clone();
    assert_eq!(ohne.laibung, [0., 0.]);
    assert_eq!(ohne.laden.unwrap().0, 2);

    // Wand 1 fällt von 2,75 auf 2,45 m, die Laibung ist außen aufgeweitet.
    let wand = p.doc.items[0].clone();
    let mut form = Profile::from_wall(&wand, &p.book);
    form.end_height = Some(2.45);
    form.openings.insert(id, Splay { start: 0.15, end: 0.1 });
    p.wandform_setzen(1, Some(form), false).unwrap();
    let item = p.doc.items.iter().find(|i| i.id == id).unwrap().clone();
    let wand = p.doc.items[0].clone();
    let a = p.book.oeffnungen.zu(id).unwrap().clone();

    // Läden schlagen an der äußeren Laibungskante an und teilen sich die
    // äußere Breite von 1,01 + 0,15 + 0,10 m.
    let z = &zeilen(&p.doc, &p.book)[0];
    let mut l = z.masse.laibung;
    l.sort_by(f64::total_cmp);
    assert_eq!(l, [0.1, 0.15]);
    let (n, laden) = z.masse.laden.unwrap();
    assert_eq!(n, 2);
    near(laden[0], 0.63);
    assert!(z.verschattung.contains("Laibung außen"), "{}", z.verschattung);
    assert_eq!(z.masse.stock, ohne.stock, "Die Laibung ändert das Bestellmaß nicht");
    let (mut x0, mut x1) = (f64::MAX, f64::MIN);
    flaechen(&p.doc, &p.book, 0., None, |tri, farbe| {
        if farbe == [120, 142, 124] {
            for (q, _) in tri {
                x0 = x0.min(q.x);
                x1 = x1.max(q.x);
            }
        }
    });
    near(x1 - x0, 1.26 + 2. * 0.63);

    // Wandkopf: niedrigste Oberkante über der äußeren Öffnung.
    let kopf = wandform::wandkopf(&p.doc, &p.book, &item, &wand);
    assert!(kopf < 2.6 && kopf > 2.75 - 0.3 * 3.655 / 6. - 1e-9, "Wandkopf {kopf}");
    wandform::pruefe(&p.doc, &p.book, &item, &wand, &a).unwrap();

    // Ein Sturzkasten passt noch unter den Wandkopf, eine höhere Öffnung nicht.
    Auftrag::Verschattung { id, verschattung: Some(rollladen(Kastenlage::Sturz)) }.ausfuehren(&mut p).unwrap();
    let vorher = (p.doc.clone(), p.book.clone());
    let e = Auftrag::Masse { id, bezug: Bezug::Rohbau, breite: None, hoehe: Some(1.5), bruestung: None }
        .ausfuehren(&mut p)
        .unwrap_err();
    assert!(e.contains("Wandkopf"), "{e}");
    assert!(p.doc == vorher.0 && p.book == vorher.1);
    // Ohne Wandform bleibt die Wandhöhe der Zeichnung maßgebend.
    let w3 = p.doc.items[2].clone();
    assert_eq!(wandform::wandkopf(&p.doc, &p.book, &item, &w3), w3.height);
}

/// Jedes Geschoss zählt seine Nummern für sich weiter. Die Ausstattung muss
/// trotzdem bei der neuen Öffnung bleiben und darf keine fremde ersetzen.
#[test]
fn ausstattung_bleibt_ueber_geschosse_bei_ihrer_oeffnung() {
    let mut p = Plan::new(&Context::default());
    p.replace(raum(), "Raum");
    p.create_building(Some(true)).unwrap();
    let setze = |p: &mut Plan, ebene: usize, mitte: f64, bauart: &str| {
        assert!(p.switch_floor(ebene));
        let wand = p.doc.items.iter().find(|w| w.kind == Kind::Wall && w.a == Pt::new(0., 0.)).unwrap().id;
        let vorher: Vec<u32> = p.doc.items.iter().map(|i| i.id).collect();
        voll(wand, mitte, bauart, None, None).ausfuehren(p).unwrap();
        p.doc.items.iter().map(|i| i.id).find(|id| !vorher.contains(id)).unwrap()
    };
    // Abwechselnd, damit die im Geschoss nächste Nummer oben oder unten
    // schon vergeben ist.
    let mut gesetzt = Vec::new();
    for (ebene, mitte, bauart) in
        [(0, 1.5, "tuer_haus"), (1, 1.5, "fenster_dk"), (0, 4.5, "fenster_2"), (1, 4.5, "tuer_innen")]
    {
        gesetzt.push((setze(&mut p, ebene, mitte, bauart), bauart));
        assert_eq!(p.book.oeffnungen.0.len(), gesetzt.len());
        for (id, bauart) in &gesetzt {
            let a = p.book.oeffnungen.zu(*id).unwrap_or_else(|| panic!("{bauart} {id} ohne Ausstattung"));
            assert_eq!(a.fluegel, vorlage(bauart).unwrap().ausstattung().fluegel, "{bauart} {id}");
        }
        p.book.oeffnungen.pruefe(&p.doc, &p.book).unwrap();
    }
    crate::modellkern::BuildingModel::new(&p.doc, &p.book).unwrap();
}
