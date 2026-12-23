//! BIM-15: Raster an Öffnungen und Geschossen. Die Sollwerte sind von Hand
//! gerechnet, siehe `Test/BIM-15/Fassade.md`. Alle Beispiele sind synthetisch.
use super::ansicht::{ansicht, flaechen, grundriss, schnitt};
use super::mengen::{mengenzeilen, stueckliste, tabelle};
use super::raster::{berechnen, teilung, Form, Lage};
use super::staebe::Rolle;
use super::*;
use crate::app::Plan;
use crate::detail::Book;
use crate::gebaeude::House;
use crate::kern::{Doc, Item, Kind, Op, Pt};
use eframe::egui::Context;

fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-6, "{a} != {b}");
}

/// Raum 6 × 4 m mit 36 cm Außenwänden, 2,75 m hoch. Wand 1 liegt auf y = 0,
/// ihre Außenfläche läuft von s = −0,18 bis 6,18 m.
fn raum() -> Doc {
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

fn oeffnung(d: &mut Doc, id: u32, kind: Kind, x: [f64; 2], sill: f64, height: f64) {
    d.items.push(Item {
        id,
        kind,
        a: Pt::new(x[0], 0.),
        b: Pt::new(x[1], 0.),
        thick: 0.08,
        height,
        sill,
        host: 1,
        back_swing: false,
    });
    crate::kern::validate(d).unwrap();
}

/// Plattenbekleidung 1000 × 910 mm mit 10 mm Fuge auf 6,05 m Länge.
fn bekleidung() -> Fassade {
    Fassade {
        raster: [1.01, 0.92],
        ausrichtung: Ausrichtung::Anfang,
        ueberstand: [-0.18, -0.13],
        anschluss: 0.01,
        ..Fassade::neu(1, typ("FA-01").unwrap(), 1, Wandseite::Minus)
    }
}

/// Ohne Fugen und Überstand auf 6,00 m Länge.
fn glatt(raster: [f64; 2]) -> Fassade {
    let mut f = Fassade { raster, ausrichtung: Ausrichtung::Anfang, ueberstand: [-0.18, -0.18], ..bekleidung() };
    f.typ.aufbau = Aufbau::Bekleidung { fuge: [0., 0.], uk: None };
    f
}

fn stand(f: Fassade) -> Book {
    let mut b = Book::default();
    b.fassaden.liste.insert(f.id, f);
    b
}

fn profile(l: &Lage) -> (usize, f64) {
    (l.staebe.len(), l.staebe.iter().map(|s| s.laenge()).sum())
}

#[test]
fn typen_und_teilung() {
    for t in typen() {
        t.pruefe().unwrap();
        assert!(t.name.starts_with("Beispiel"), "{} ohne Hinweis", t.id);
        Fassade::neu(1, t, 1, Wandseite::Minus).pruefe().unwrap();
    }
    let breiten = |a| teilung(3.5, 0.01, 1.01, a).0.iter().map(|x| x[1] - x[0]).collect::<Vec<_>>();
    // 3 ganze Felder und Fugen sind 3,03 m, es bleiben 0,47 m.
    let v = breiten(Ausrichtung::Anfang);
    assert_eq!(v.len(), 4);
    near(v[0], 1.);
    near(v[3], 0.47);
    near(breiten(Ausrichtung::Ende)[0], 0.47);
    // Platte auf der Mitte: Rand (3,5 − 1) / 2 − 1,01 − 0,01 = 0,23 m.
    // Fuge auf der Mitte: Rand 1,745 − 1,01 = 0,735 m, also breiter.
    let v = breiten(Ausrichtung::Mitte);
    assert_eq!(v.len(), 4);
    near(v[0], 0.735);
    near(v[3], 0.735);
    // 3,51 / 1,01 = 3,48, also 4 Felder mit 0,8775 − 0,01 m.
    let v = breiten(Ausrichtung::Gleich);
    assert_eq!(v.len(), 4);
    near(v[2], 0.8675);
    assert!(teilung(0., 0.01, 1.01, Ausrichtung::Gleich).0.is_empty());
}

/// Abnahme: Eine versetzte Öffnung unterbricht das Raster an der neuen Stelle.
#[test]
fn abnahme_versetzte_oeffnung() {
    let mut d = raum();
    let f = bekleidung();
    let l = berechnen(&d, &Book::default(), &f).unwrap();
    near(l.lauf.von, 0.);
    near(l.lauf.bis, 6.05);
    assert_eq!((l.spalten.len(), l.reihen.len()), (6, 3));
    assert_eq!(l.anzahl(Form::Ganz), 18);

    // Rohöffnung 1,00 × 0,91 m genau in Spalte 3, Reihe 2.
    oeffnung(&mut d, 10, Kind::Window, [2.02, 3.02], 0.92, 0.91);
    let l = berechnen(&d, &Book::default(), &f).unwrap();
    assert_eq!((l.stuecke.len(), l.anzahl(Form::Ganz)), (17, 17));
    assert!(!l.stuecke.iter().any(|s| (s.spalte, s.zeile) == (2, 1)));
    near(l.flaeche(), 17. * 0.91);
    // 10 Profile laufen durch, 3 enden an der Öffnung, 2 stehen daneben.
    let (n, laenge) = profile(&l);
    assert_eq!(n, 10 + 6 + 2);
    near(laenge, 10. * 2.75 + 3. * 2. * 0.91 + 2. * 0.93);

    // 505 mm nach rechts: Spalte 3 und 4 behalten je 495 mm.
    for i in d.items.iter_mut().filter(|i| i.id == 10) {
        i.a.x += 0.505;
        i.b.x += 0.505;
    }
    let l = berechnen(&d, &Book::default(), &f).unwrap();
    assert_eq!((l.stuecke.len(), l.anzahl(Form::Ganz), l.anzahl(Form::Passstueck)), (18, 16, 2));
    let rest: Vec<_> = l.stuecke.iter().filter(|s| s.form == Form::Passstueck).collect();
    assert_eq!((rest[0].spalte, rest[0].zeile, rest[1].spalte, rest[1].zeile), (2, 1, 3, 1));
    near(rest[0].x[0], 2.02);
    near(rest[0].x[1], 2.515);
    near(rest[1].x[0], 3.535);
    near(rest[1].x[1], 4.03);
    for s in rest {
        near(s.mass()[0], 0.495);
        near(s.mass()[1], 0.91);
    }
    near(l.flaeche(), 15.4609);
    let (n, laenge) = profile(&l);
    assert_eq!(n, 18);
    near(laenge, 34.82);
    // Kein Stück und kein Profil ragt in die Rohöffnung.
    let hohl = |x: [f64; 2], z: [f64; 2]| x[0] < 3.525 - 1e-6 && x[1] > 2.525 + 1e-6 && z[0] < 1.83 - 1e-6 && z[1] > 0.92 + 1e-6;
    assert!(!l.stuecke.iter().any(|s| hohl(s.x, s.z)));
    assert!(!l.staebe.iter().any(|s| hohl(s.x, s.z)));
    // Die Stückliste zählt dieselben Zuschnitte.
    let z = stueckliste(&f, &l);
    let pass = z.iter().find(|z| z.mass == "495 × 910").unwrap();
    assert_eq!(pass.anzahl, 2);
    near(pass.flaeche.unwrap(), 0.9009);
    assert_eq!(z.iter().find(|z| z.mass == "1000 × 910").unwrap().anzahl, 16);
}

/// Abnahme: Eine neue Geschosshöhe teilt die Reihen dieses Geschosses neu und
/// hebt die Reihen darüber an.
#[test]
fn abnahme_neue_geschosshoehe() {
    let mut d = raum();
    let mut h = House::new(&d).unwrap();
    h.add(&d, true).unwrap();
    let mut b = Book { house: Some(h), ..Default::default() };
    let f = Fassade { raster: [1.01, 0.78], geschosse: 2, ..bekleidung() };
    let reihen = |l: &Lage, ebene: usize| {
        let r: Vec<_> = l.reihen.iter().filter(|r| r.ebene == ebene).copied().collect();
        (r.len(), r[0].z[0], r[0].z[1] - r[0].z[0], r.last().unwrap().z[1])
    };
    let l = berechnen(&d, &b, &f).unwrap();
    let (n, unten, hoehe, oben) = reihen(&l, 0);
    assert_eq!(n, 4);
    near(unten, 0.);
    near(hoehe, 0.76);
    near(oben, 3.07);
    let (n, unten, hoehe, oben) = reihen(&l, 1);
    assert_eq!(n, 4);
    near(unten, 3.08);
    near(hoehe, 0.73);
    near(oben, 6.03);
    assert_eq!((l.stuecke.len(), l.anzahl(Form::Ganz)), (48, 48));
    near(l.flaeche(), 24. * 0.76 + 24. * 0.73);

    // Erdgeschoss von 2,75 auf 2,95 m lichte Höhe.
    b.house.as_mut().unwrap().resize(&mut d, 0, 2.95).unwrap();
    let l = berechnen(&d, &b, &f).unwrap();
    let (n, unten, hoehe, oben) = reihen(&l, 0);
    assert_eq!(n, 5);
    near(unten, 0.);
    near(hoehe, 0.646);
    near(oben, 3.27);
    let (n, unten, hoehe, oben) = reihen(&l, 1);
    assert_eq!(n, 4);
    near(unten, 3.28);
    near(hoehe, 0.73);
    near(oben, 6.23);
    assert_eq!(l.stuecke.len(), 54);
    near(l.flaeche(), 30. * 0.646 + 24. * 0.73);
    // Profile sind am Geschoss gestoßen: 13 Achsen je Geschoss.
    assert_eq!(l.staebe.len(), 26);
}

/// Öffnungen beider Geschosse, durchlaufendes Raster und zu viele Geschosse.
#[test]
fn oeffnungen_in_beiden_geschossen() {
    let mut d = raum();
    oeffnung(&mut d, 10, Kind::Window, [2.02, 3.02], 0.92, 0.91);
    let mut h = House::new(&d).unwrap();
    h.add(&d, true).unwrap();
    let b = Book { house: Some(h), ..Default::default() };
    let f = Fassade { geschosse: 5, hoehenbezug: Hoehenbezug::Durchlaufend, ..bekleidung() };
    let l = berechnen(&d, &b, &f).unwrap();
    assert_eq!(l.lauf.loecher.len(), 2);
    near(l.lauf.loecher[1].z[0], 3.08 + 0.92 - 0.01);
    assert!(l.lauf.hinweise.iter().any(|h| h.starts_with("5 Geschosse gewählt")), "{:?}", l.lauf.hinweise);
    // 6,03 m mit 0,92 m Reihenmaß: 6 ganze Reihen bis 5,51 m, Rest 0,51 m.
    assert_eq!(l.reihen.len(), 7);
    near(l.reihen[6].z[0], 5.52);
    near(l.reihen[6].z[1], 6.03);
    // Die Reihe von 2,76 bis 3,67 m läuft über die Geschossfuge.
    near(l.reihen[3].z[0], 2.76);
    assert_eq!(l.reihen[3].ebene, 0);
}

/// Grenzfälle: ausgeklinkte Platte, geteilte Platte, leeres Feld.
#[test]
fn ausschnitte_und_grenzfaelle() {
    // Eine Platte 6,00 × 2,75 m mit Tür 1,00 × 2,10 m und 10 mm Fuge.
    let mut d = raum();
    oeffnung(&mut d, 10, Kind::Door, [2., 3.], 0., 2.1);
    let f = glatt([10., 10.]);
    let l = berechnen(&d, &Book::default(), &f).unwrap();
    assert_eq!((l.stuecke.len(), l.anzahl(Form::Ausgeklinkt)), (1, 1));
    near(l.flaeche(), 16.5 - 1.02 * 2.11);
    // Wandhohe Öffnung: zwei getrennte Passstücke.
    d.items.iter_mut().find(|i| i.id == 10).unwrap().height = 2.75;
    let l = berechnen(&d, &Book::default(), &f).unwrap();
    assert_eq!((l.stuecke.len(), l.anzahl(Form::Passstueck)), (2, 2));
    near(l.flaeche(), (1.99 + 2.99) * 2.75);
    // Negative Ränder dürfen die Fassade nicht aufbrauchen.
    let e = berechnen(&d, &Book::default(), &Fassade { ueberstand: [-3.2, -3.1], ..f.clone() }).unwrap_err();
    assert!(e.contains("100 mm"), "{e}");
    assert!(Fassade { raster: [f64::NAN, 1.], ..f.clone() }.pruefe().is_err());
    // Tiefere Unterkonstruktion als Wandabstand.
    let mut g = bekleidung();
    g.typ.wandabstand = 0.03;
    assert!(g.pruefe().unwrap_err().contains("Wandabstand"));
}

/// Schräger Wandkopf von 2,75 auf 1,75 m: Reihen behalten ihr Maß, nur die
/// Platten am Kopf werden schräg geschnitten.
#[test]
fn schraeger_wandkopf() {
    let d = raum();
    let mut b = Book::default();
    let mut form = crate::baukoerper::wandform::Profile::from_wall(&d.items[0], &b);
    form.end_height = Some(1.75);
    b.volumes.forms.0.insert(1, form.clone());
    let l = berechnen(&d, &b, &glatt([1.5, 1.])).unwrap();
    assert_eq!((l.anzahl(Form::Ganz), l.anzahl(Form::Schraeg), l.stuecke.len()), (7, 4, 11));
    near(l.flaeche(), 6. * (2.75 + 1.75) * 0.5);
    let pr = Fassade::neu(1, typ("FA-04").unwrap(), 1, Wandseite::Minus);
    assert!(berechnen(&d, &b, &pr).unwrap_err().contains("schrägen Wandkopf"));
    // Eine gebogene Wand hat keine ebene Fassadenfläche.
    form.end_height = None;
    form.bow = 0.3;
    b.volumes.forms.0.insert(1, form);
    assert!(berechnen(&d, &b, &bekleidung()).unwrap_err().contains("gebogen"));
}

/// Pfosten, Riegel, Rahmen und Füllungen füllen das Feld ohne Lücke und
/// Überdeckung.
#[test]
fn pfosten_und_riegel_mit_oeffnung() {
    let mut d = raum();
    let f = Fassade { ueberstand: [-0.18, -0.18], anschluss: 0., ..Fassade::neu(1, typ("FA-04").unwrap(), 1, Wandseite::Minus) };
    let ansichtsflaeche = |l: &Lage| l.flaeche() + l.staebe.iter().map(|s| (s.x[1] - s.x[0]) * (s.z[1] - s.z[0])).sum::<f64>();
    let l = berechnen(&d, &Book::default(), &f).unwrap();
    // 5 Felder: 5,95 / 5 − 0,05 = 1,14 m. 2 Reihen: 2,70 / 2 − 0,05 = 1,30 m.
    assert_eq!((l.stuecke.len(), l.anzahl(Form::Ganz)), (10, 10));
    near(l.stuecke[0].mass()[0], 1.14);
    near(l.stuecke[0].mass()[1], 1.3);
    let zahl = |l: &Lage, r: Rolle| l.staebe.iter().filter(|s| s.rolle == r).count();
    assert_eq!((zahl(&l, Rolle::Pfosten), zahl(&l, Rolle::Riegel)), (6, 15));
    near(ansichtsflaeche(&l), 16.5);

    oeffnung(&mut d, 10, Kind::Window, [2.6, 3.4], 0.8, 1.);
    let l = berechnen(&d, &Book::default(), &f).unwrap();
    assert_eq!((l.anzahl(Form::Ganz), l.anzahl(Form::Ausgeklinkt)), (8, 2));
    // Der mittlere Riegel endet beidseits am Rahmen.
    assert_eq!((zahl(&l, Rolle::Pfosten), zahl(&l, Rolle::Riegel), zahl(&l, Rolle::Rahmen)), (6, 16, 4));
    near(ansichtsflaeche(&l), 16.5 - 0.8);
}

/// Fehlende Bezugswand: Die Fassade bleibt im Projekt und wird gemeldet.
#[test]
fn verwaiste_fassade_bleibt_erhalten() {
    let mut d = raum();
    let b = stand(bekleidung());
    d.items.retain(|i| i.id != 1);
    b.fassaden.pruefe().unwrap();
    let z = mengenzeilen(&d, &b);
    assert_eq!(z.len(), 1);
    assert!(z[0].hinweis.contains("Zuordnung prüfen"), "{}", z[0].hinweis);
    flaechen(&d, &b, 0., None, |_, _| panic!("Ohne Wand entsteht kein Körper"));
    assert!(grundriss(&d, &b, 0).is_empty());
}

/// Grundriss, Schnitt, Ansicht, 3D und Mengen lesen dieselbe Auswertung und
/// folgen einer Änderung am Modell.
#[test]
fn darstellungen_folgen_dem_modell() {
    let mut d = raum();
    oeffnung(&mut d, 10, Kind::Window, [2.02, 3.02], 0.92, 0.91);
    let b = stand(bekleidung());
    // Schnitthöhe 1,00 m liegt in Reihe 2: 5 Platten, 10 + 2 Profile.
    let g = grundriss(&d, &b, 0);
    assert_eq!((g.iter().filter(|t| !t.profil).count(), g.iter().filter(|t| t.profil).count()), (5, 12));
    // Alles liegt vor der Außenfläche y = −0,18 m.
    assert!(g.iter().flat_map(|t| t.ecken).all(|p| p.y < -0.18 && p.y > -0.249));
    // Schnitt bei x = 1,50 m: drei Platten und ein Profil.
    let s = schnitt(&d, &b, Pt::new(1.5, -2.), Pt::new(1.5, 6.));
    assert_eq!(s.len(), 4);
    let platte = s.iter().find(|(q, _)| (q[1][0] - q[0][0] - 0.008).abs() < 1e-6).unwrap().0;
    near(platte[0][0], 2. - 0.248);
    // Bei x = 2,60 m unterbricht das Fenster die mittlere Platte.
    let hoehen = |d: &Doc| {
        let mut z: Vec<_> = schnitt(d, &b, Pt::new(2.6, -2.), Pt::new(2.6, 6.)).iter().map(|(q, _)| [q[0][1], q[2][1]]).collect();
        z.sort_by(|a, b| a[0].total_cmp(&b[0]));
        z
    };
    let z = hoehen(&d);
    assert_eq!(z.len(), 2);
    near(z[0][1], 0.91);
    near(z[1][0], 1.84);
    // 3D: Körper reichen von 0 bis 2,75 m und stehen vor der Wand.
    let (mut n, mut lo, mut hi) = (0, f64::MAX, f64::MIN);
    flaechen(&d, &b, 0., None, |t, _| {
        n += 1;
        for (p, z) in t {
            assert!(p.y < -0.18);
            lo = lo.min(z);
            hi = hi.max(z);
        }
    });
    assert!(n > 0);
    near(lo, 0.);
    near(hi, 2.75);
    // Ansicht von außen zeigt 17 Platten, von der Raumseite keine.
    assert_eq!(ansicht(&d, &b, |p| (-p.x, -p.y)).len(), 17);
    assert!(ansicht(&d, &b, |p| (p.x, p.y)).is_empty());
    let zahl = |d: &Doc| mengenzeilen(d, &b).iter().filter(|z| z.flaeche.is_some()).map(|z| z.anzahl).sum::<usize>();
    assert_eq!(zahl(&d), 17);
    let t = tabelle(&d, &b, &Default::default()).unwrap();
    assert_eq!(t.title, "Fassaden");
    assert!(t.rows.iter().all(|r| r.len() == t.columns.len()));
    // Fenster nach links aus dem Schnitt: Die mittlere Platte ist wieder da.
    for i in d.items.iter_mut().filter(|i| i.id == 10) {
        i.a.x -= 1.01;
        i.b.x -= 1.01;
    }
    assert_eq!(hoehen(&d).len(), 3);
    assert_eq!(zahl(&d), 17);
}

/// Agent und Fenster nutzen denselben Auftrag. Er ist ein Schritt im Verlauf
/// und übersteht Speichern und Laden.
#[test]
fn auftrag_json_verlauf_und_datei() {
    let a = Auftrag::Anlegen { wand: 1, typ: "FA-01".into(), seite: None };
    let text = serde_json::to_string(&a).unwrap();
    assert!(text.contains("\"auftrag\":\"anlegen\""), "{text}");
    assert_eq!(Auftrag::aus_json(&text).unwrap(), a);
    assert!(Auftrag::aus_json(r#"{"auftrag":"sprengen"}"#).unwrap_err().contains("unlesbar"));

    let d = raum();
    let h = House::new(&d).unwrap();
    let mut p = Plan::new(&Context::default());
    p.doc = d;
    p.book = Book { house: Some(h), ..Default::default() };
    Auftrag::aus_json(&text).unwrap().ausfuehren(&mut p).unwrap();
    assert_eq!(p.book.fassaden.get(1).unwrap().seite, Wandseite::Minus, "Außenseite aus dem Raum");
    // Fehler lassen den Stand unverändert.
    let vorher = p.book.clone();
    for f in [
        Auftrag::Anlegen { wand: 99, typ: "FA-01".into(), seite: None },
        Auftrag::Anlegen { wand: 1, typ: "FA-99".into(), seite: None },
        Auftrag::Geschosse { fassade: 1, geschosse: 0 },
        Auftrag::Raster { fassade: 1, raster: [0.01, 1.], ausrichtung: Ausrichtung::Mitte, hoehenbezug: Hoehenbezug::Geschoss },
        Auftrag::Entfernen { fassade: 7 },
    ] {
        let e = f.ausfuehren(&mut p).unwrap_err();
        assert!(e.contains("Keine Änderung"), "{e}");
    }
    assert_eq!(p.book, vorher);

    let path = std::env::temp_dir().join(format!("{}.kplan", crate::ausgabe::uid()));
    crate::modellkern::save(&path, &p.doc, &p.book, None).unwrap();
    let geladen = crate::modellkern::load(&path);
    std::fs::remove_file(&path).unwrap();
    let (_, book, _) = geladen.unwrap();
    assert_eq!(book.fassaden, p.book.fassaden);
    p.history(false);
    assert!(p.book.fassaden.is_empty());
    p.history(true);
    assert_eq!(p.book.fassaden.liste.len(), 1);
}

/// Alte Projektdaten ohne Fassaden bleiben lesbar und erhalten kein neues Feld.
#[test]
fn buch_ohne_fassaden() {
    let text = serde_json::to_string(&Book::default()).unwrap();
    assert!(!text.contains("fassaden"));
    let b: Book = serde_json::from_str(&text).unwrap();
    assert!(b.fassaden.is_empty());
}

/// Der Entwurf im Fenster ändert das Projekt erst beim Übernehmen, und zwar
/// als einen Schritt.
#[test]
fn entwurf_vorschau_und_uebernahme() {
    let c = Context::default();
    let mut p = Plan::new(&c);
    p.doc = raum();
    p.book = Book::default();
    p.fassade_oeffnen(1);
    let ziel = Fassade { geschosse: 1, ..bekleidung() };
    p.fassade.entwurf = Some(ziel.clone());
    let _ = c.run(Default::default(), |c| p.fassade_fenster(c));
    assert!(p.fassade.fenster && p.book.fassaden.is_empty());
    let liste = dialog::auftraege(None, &ziel);
    Auftrag::ausfuehren_alle(&liste, &mut p).unwrap();
    assert_eq!(p.book.fassaden.get(1), Some(&ziel));
    // Verschieben des Fensters läuft über das vorhandene Werkzeug.
    let mut d = p.doc.clone();
    oeffnung(&mut d, 10, Kind::Window, [2.02, 3.02], 0.92, 0.91);
    let mut fenster = d.items.pop().unwrap();
    assert!(p.execute(&[Op::Add { item: fenster.clone() }]));
    let zahl = |p: &Plan| berechnen(&p.doc, &p.book, p.book.fassaden.get(1).unwrap()).unwrap().stuecke.len();
    assert_eq!(zahl(&p), 17);
    fenster = p.doc.items.iter().find(|i| i.kind == Kind::Window).unwrap().clone();
    fenster.a.x += 0.505;
    fenster.b.x += 0.505;
    assert!(p.execute(&[Op::Set { item: fenster }]));
    assert_eq!(zahl(&p), 18);
    p.history(false);
    assert_eq!(zahl(&p), 17);
    p.history(false);
    p.history(false);
    assert!(p.book.fassaden.is_empty());
    // Der Entwurf wurde mit dem Schritt zurückgenommen, das Fenster schließt.
    p.fassade.basis = Some(ziel);
    let _ = c.run(Default::default(), |c| p.fassade_fenster(c));
    assert!(!p.fassade.fenster);
}
