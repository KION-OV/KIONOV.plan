//! Rohbaupläne gegen `Test/PLN-15/Handrechnung.md`. Die Sollwerte standen vor
//! dem ersten Lauf fest.
use super::{
    aussparung::{aussparungen, Aussparung, Traeger},
    aussparungsblatt, beispiel,
    decke::{decke, decken},
    fundamentblatt,
    gruendung::gruendung,
    schalblatt,
};
use crate::{
    app::Plan,
    durchbruch::Stand,
    kern::Pt,
    mitrechnung::mengenliste::{Einheit, Speicher},
    planblatt::Mark,
    planbuch::blattarten::{Blattart, Vorlage, Zeichnung},
};
use eframe::egui::Context;

#[track_caller]
fn nah(ist: f64, soll: f64) {
    assert!((ist - soll).abs() < 1e-6, "{ist} statt {soll}");
}
fn haus(fertig: bool) -> Box<Plan> {
    let mut p = Box::new(Plan::new(&Context::default()));
    p.konto.ohne_ki();
    beispiel::laden(&mut p, fertig);
    p
}
fn zeichnen(p: &Plan, art: &Blattart, objekt: &str) -> Zeichnung {
    let (doc, book, meta) = (&p.doc, &p.book, &p.book.meta);
    (art.zeichnen)(&Vorlage { doc, book, objekt, massstab: 50, meta, zahlen: 0 }).unwrap()
}
fn schluessel(p: &Plan) -> String {
    p.book.identity.key("slab/1")
}
fn schalplan(p: &Plan) -> Zeichnung {
    zeichnen(p, &schalblatt::BLATTART, &schluessel(p))
}
fn aussparungsplan(p: &Plan) -> Zeichnung {
    zeichnen(p, &aussparungsblatt::BLATTART, &aussparungsblatt::schluessel(&p.book, 0))
}
fn texte(z: &Zeichnung) -> Vec<&str> {
    let text = |m| if let &Mark::Text(_, ref t, ..) = m { Some(t.as_str()) } else { None };
    z.bild.marks.iter().filter_map(text).collect()
}
#[track_caller]
fn steht(z: &Zeichnung, text: &str) {
    assert!(texte(z).contains(&text), "„{text}“ fehlt in {:?}", texte(z));
}
/// Steht ein Viereck mit diesen Ecken in Papiermillimetern auf dem Blatt?
fn viereck(z: &Zeichnung, [x0, y0, x1, y1]: [f32; 4]) -> bool {
    z.bild.marks.iter().any(|m| {
        let Mark::Path(p, _, w) = m else { return false };
        let ecke = |x: f32, y: f32| p.iter().any(|q| (q.x - x).abs() < 0.01 && (q.y - y).abs() < 0.01);
        p.len() == 5 && *w > 0. && ecke(x0, y0) && ecke(x1, y0) && ecke(x1, y1) && ecke(x0, y1)
    })
}
fn teil(p: &Plan, nr: &str) -> Aussparung {
    aussparungen(&p.doc, &p.book).teile.into_iter().find(|a| a.nr == nr).unwrap()
}

#[test]
fn decke_hat_hoehen_beton_und_schalflaeche_der_handrechnung() {
    let p = haus(true);
    let d = decke(&p.doc, &p.book, &schluessel(&p)).unwrap();
    nah(d.z[0], 2.6);
    nah(d.z[1], 2.8);
    nah(d.fertig.unwrap(), 2.91);
    let m = d.mengen;
    nah(m.brutto, 48.);
    nah(m.netto, 45.54);
    nah(m.beton, 9.108);
    nah(m.rand, 28.);
    nah(m.untersicht, 36.3336);
    nah(m.deckenrand(), 5.6);
    nah(m.oeffnungen(), 1.56);
    nah(m.schalung(), 43.4936);
    let t = &d.unterzuege[0];
    nah(t.z[0], 2.1);
    nah(t.volumen(), 0.696);
    nah(t.schalung(), 6.032);
    // Decke über EG und Dachplatte.
    assert_eq!(decken(&p.book).len(), 2);
}

/// Abnahme: Betonmenge, Fläche und Rand sind die der Mengenliste.
#[test]
fn schalplan_und_mengenliste_nennen_dieselbe_menge() {
    let p = haus(true);
    let d = decke(&p.doc, &p.book, &schluessel(&p)).unwrap();
    let liste = Speicher::default().liste(&p.doc, &p.book, &Default::default()).unwrap();
    let hier: Vec<_> = liste.iter().filter(|x| x.kennung == schluessel(&p) && x.art == "decke/platte").collect();
    assert_eq!(hier.len(), 1, "{hier:?}");
    nah(hier[0].menge_in(Einheit::Kubikmeter).unwrap(), 9.108);
    nah(hier[0].menge_in(Einheit::Kubikmeter).unwrap(), d.mengen.beton);
    nah(hier[0].menge_in(Einheit::Quadratmeter).unwrap(), d.mengen.netto);
    nah(hier[0].menge_in(Einheit::Meter).unwrap(), d.mengen.rand);
    let z = schalplan(&p);
    steht(&z, "9,108 m³");
    steht(&z, "45,54 m²");
    steht(&z, "43,49 m²");
}

#[test]
fn deckendurchbruch_liegt_ab_der_rohbaukante() {
    let p = haus(true);
    let a = teil(&p, "DB-01");
    assert_eq!((a.bauteil, a.geschoss), (Traeger::Platte(1), 0));
    assert_eq!(a.bezuege.len(), 2);
    for (x, soll) in a.bezuege.iter().zip([[1.85, 0.3, 5.85], [1.4, 0.2, 4.4]]) {
        for (ist, soll) in x.mass.into_iter().zip(soll) {
            nah(ist, soll);
        }
    }
    nah(a.tiefe.unwrap(), 0.2);
    nah(a.unterkante.unwrap(), 2.6);
    assert_eq!((a.ueber_rohdecke, a.gewerk), (None, Some("Lüftung")));
    assert!(a.stand.fest(), "{:?}", a.stand);
}
#[test]
fn wanddurchbruch_liegt_ab_der_naechsten_rohbauwand() {
    let p = haus(true);
    let a = teil(&p, "DB-02");
    assert_eq!((a.bauteil, a.geschoss), (Traeger::Wand(5), 0));
    let x = &a.bezuege[0];
    assert_eq!((x.von.as_str(), x.bis.as_str()), ("W-01", "W-03"));
    for (ist, soll) in x.mass.into_iter().zip([1.8, 0.4, 3.32]) {
        nah(ist, soll);
    }
    nah(a.hoehe, 0.25);
    nah(a.tiefe.unwrap(), 0.24);
    nah(a.ueber_rohdecke.unwrap(), 2.285);
    nah(a.unterkante.unwrap(), 2.175);
}

/// Abnahme: Modell, Schalplan, Aussparungsplan und Liste zeigen denselben
/// Durchbruch an derselben Stelle in derselben Größe.
#[test]
fn ein_durchbruch_ist_auf_allen_blaettern_derselbe() {
    let p = haus(true);
    let modell = p.book.durchbrueche.0[&1].lage;
    nah(modell.p.x, 2.);
    nah(modell.p.y, 1.5);
    let (schal, plan) = (schalplan(&p), aussparungsplan(&p));
    // 1:50: 1,85 bis 2,15 m und 1,40 bis 1,60 m.
    let papier = [37., 28., 43., 32.];
    for (name, z) in [("Schalplan", &schal), ("Aussparungsplan", &plan)] {
        assert!(viereck(z, papier), "{name}");
        steht(z, "DB-01  30/20");
        for (r, soll) in [(Pt::new(1., 0.), [0., 1.85, 2.15, 8.]), (Pt::new(0., 1.), [0., 1.4, 1.6, 6.])] {
            let kette = z.angaben.ketten.iter().find(|k| {
                k.richtung == r && k.stationen.iter().any(|s| s.teile.contains(&1)) && k.stationen.len() == 4
            });
            let kette = kette.unwrap_or_else(|| panic!("{name}: Kette fehlt"));
            for (s, soll) in kette.stationen.iter().zip(soll) {
                nah(s.bei, soll);
            }
            for (i, m) in kette.masse.iter().enumerate() {
                nah(m.as_ref().unwrap().wert, soll[i + 1] - soll[i]);
            }
        }
    }
    // Wanddurchbruch im Grundriss 8,0 × 4,8 mm.
    assert!(viereck(&plan, [97.6, 40.8, 102.4, 48.8]));
    steht(&plan, "X 1,85 m ab Plattenrand, Y 1,40 m ab Plattenrand");
    steht(&plan, "1,80 m ab W-01, Rest 3,32 m bis W-03");
    steht(&plan, "2,285 m");
    assert_eq!(texte(&plan).iter().filter(|t| **t == "Hergestellt").count(), 2);
}

/// Eine Anfrage ist noch keine Öffnung: gestrichelt, offen und ohne Abzug.
#[test]
fn angefragter_durchbruch_bleibt_offen() {
    let p = haus(false);
    let a = teil(&p, "DB-01");
    assert_eq!(a.stand, super::aussparung::Zustimmung::Durchbruch(Stand::Angefragt));
    for (ist, soll) in a.bezuege[0].mass.into_iter().zip([1.85, 0.3, 5.85]) {
        nah(ist, soll);
    }
    nah(decke(&p.doc, &p.book, &schluessel(&p)).unwrap().mengen.netto, 45.6);
    let z = schalplan(&p);
    assert!(!viereck(&z, [37., 28., 43., 32.]), "Durchgezogen heißt hergestellt");
    assert!(z.offen.contains(&"DB-01: Angefragt.".to_owned()), "{:?}", z.offen);
}

#[test]
fn fundamente_folgen_der_handrechnung() {
    let p = haus(true);
    let g = gruendung(&p.doc, &p.book);
    let soll = [(8.26, -1.16, 3.304), (8.26, -1.46, 3.943), (5.26, -1.16, 2.104), (5.26, -1.16, 2.104), (1., -0.86, 0.5)];
    assert_eq!(g.fundamente.len(), soll.len());
    for (f, (laenge, unten, beton)) in g.fundamente.iter().zip(soll) {
        nah(f.oberkante, -0.36);
        nah(f.laenge, laenge);
        nah(f.unterkante(), unten);
        nah(f.beton, beton);
    }
    let stufen: Vec<f64> = g.fundamente[1].stufen.iter().flat_map(|s| [s.von, s.bis, s.unterkante]).collect();
    for (ist, soll) in stufen.into_iter().zip([0., 4., -1.16, 4., 8.26, -1.46]) {
        nah(ist, soll);
    }
    nah(g.beton_fundamente(), 11.955);
    nah(g.beton_platten(), 12.);
    nah(g.platten[0].z[0], -0.36);
    nah(g.platten[0].z[1], -0.11);
    let z = zeichnen(&p, &fundamentblatt::BLATTART, "");
    for t in ["SF 01  b 50", "EF 01  1,00/1,00", "UKF -1,160", "411,140", "11,955", "12,000"] {
        steht(&z, t);
    }
}
/// Jede Fundamentkante steht in einer Maßkette.
#[test]
fn jedes_fundament_ist_in_beiden_richtungen_bemasst() {
    let p = haus(true);
    let z = zeichnen(&p, &fundamentblatt::BLATTART, "");
    assert_eq!(z.angaben.zu_messen.len(), 20);
    alles_bemasst(&z);
}
/// Jede genannte Messstelle steht als Station in einer Kette ihrer Richtung.
/// Eine Kette darf in Gegenrichtung laufen.
fn alles_bemasst(z: &Zeichnung) {
    for m in &z.angaben.zu_messen {
        let da = z.angaben.ketten.iter().any(|k| {
            let cos = k.richtung.x * m.richtung.x + k.richtung.y * m.richtung.y;
            (cos.abs() - 1.).abs() < 1e-6
                && k.stationen.iter().any(|s| (s.bei * cos.signum() - m.bei).abs() < 0.0006 && s.teile.contains(&m.teil))
        });
        assert!(da, "{}", m.was);
    }
}
/// Auflager, Öffnungen und Durchbrüche lassen sich vom Blatt einmessen.
#[test]
fn auflager_und_aussparungen_sind_bemasst() {
    let p = haus(true);
    for (z, namen) in [(schalplan(&p), &["DB-01", "W-01"][..]), (aussparungsplan(&p), &["DB-01", "DB-02"][..])] {
        for name in namen {
            assert!(z.angaben.zu_messen.iter().any(|m| m.was.starts_with(name)), "{name}");
        }
        alles_bemasst(&z);
    }
}

/// Fehlende Angaben stehen auf dem Blatt, nie als Zahl.
#[test]
fn offene_angaben_werden_genannt() {
    let p = haus(true);
    let z = zeichnen(&p, &fundamentblatt::BLATTART, "");
    for wort in ["Erdung", "Frostschürze", "Grundleitungen"] {
        assert!(z.offen.iter().any(|t| t.starts_with(wort)), "{wort}: {:?}", z.offen);
    }
    let z = schalplan(&p);
    steht(&z, "Beton offen");
    assert!(z.offen.iter().any(|t| t.starts_with("Betonfestigkeitsklasse")), "{:?}", z.offen);
    assert!(aussparungsplan(&p).offen.iter().any(|t| t.starts_with("Schlitze")));

    // Ohne Beleg zählt keine Wand als Auflager.
    let mut p = p;
    p.book.tragangaben = Default::default();
    let d = decke(&p.doc, &p.book, &schluessel(&p)).unwrap();
    nah(d.mengen.untersicht, 45.54 - 1.392);
    assert!(d.offen.iter().any(|t| t.starts_with("Tragfunktion ungeklärt: W-01")), "{:?}", d.offen);
}

/// Jedes Angebot lässt sich zeichnen, bleibt lesbar und erklärt seine Zeichen.
#[test]
fn alle_angebotenen_blaetter_entstehen() {
    let p = haus(true);
    let arten = [&fundamentblatt::BLATTART, &schalblatt::BLATTART, &aussparungsblatt::BLATTART];
    let anzahl = arten.map(|a| {
        let angebot = (a.angebot)(&p.doc, &p.book);
        for x in &angebot {
            assert!(x.im_satz && a.massstaebe.contains(&x.massstab));
            assert!(!(a.titel)(&p.book.meta, &p.book, &x.objekt).is_empty());
            let z = zeichnen(&p, a, &x.objekt);
            assert!(z.bild.bounds().is_finite() && !z.angaben.legende.is_empty(), "{}", a.name);
            for m in &z.bild.marks {
                if let Mark::Text(_, t, groesse, ..) = m {
                    assert!(*groesse >= 2., "{t}");
                    assert!(!t.contains("NaN") && !t.contains("inf"), "{t}");
                }
            }
            let mut schluessel: Vec<_> = z.angaben.legende.iter().map(|l| &l.schluessel).collect();
            schluessel.sort();
            schluessel.dedup();
            assert_eq!(schluessel.len(), z.angaben.legende.len());
        }
        angebot.len()
    });
    assert_eq!(anzahl, [1, 2, 1]);
}

/// Die Decke liegt auf der ganzen Außenwand auf, nicht nur bis zur Wandachse.
/// Ihr Beton ist die Platte der Mengenliste samt Plattenrand.
#[test]
fn decke_reicht_bis_zur_aussenkante_des_rohbaus() {
    use crate::{ausbau::geometrie as flaechen, referenzgebaeude as referenz, schichten};
    let _ = Plan::new(&Context::default());
    let p = referenz::bauen(&referenz::LISTE[4]).unwrap();
    let h = p.book.house.as_ref().unwrap();
    for (key, ix) in decken(&p.book) {
        let d = decke(&p.doc, &p.book, &key).unwrap();
        let platte = flaechen::aus_kontur(&d.umriss);
        for w in &d.waende {
            let frei = flaechen::inhalt(&flaechen::abziehen(&w.voll, &platte));
            assert!(frei < 0.001, "{}: {} steht mit {frei} m² über", d.name, w.name());
        }
        let (innen, rand) = match h.levels.get(ix) {
            Some(f) => (&f.plate.outline, schichten::randkoerper(h.doc(&p.doc, ix), &p.book, &f.plate, false)),
            None => (&h.roof.outline, schichten::dachrandkoerper(h.doc(&p.doc, ix - 1), &p.book)),
        };
        let rand: f64 = rand.iter().filter(|s| s.lage == schichten::Lage::Randbeton).map(|s| s.volumen()).sum();
        let summe = crate::platte::flaeche(innen) * d.dicke() + rand;
        assert!(rand > 0.1 && (summe - d.mengen.brutto * d.dicke()).abs() < 0.01, "{}: {summe}", d.name);
    }
}
