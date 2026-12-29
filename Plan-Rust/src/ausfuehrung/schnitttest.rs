//! PLN-14 · Abnahme von Schnitt und Ansicht an den Referenzgebäuden. Die
//! Sollwerte stehen in `Test/PLN-14` und sind vor dem ersten Lauf von Hand
//! gerechnet.
use super::ansicht::{self, Ansichtsdaten};
use super::feder::Feder;
use super::schnitt;
use super::schnittdaten::{hoehe_an, Oeffnungsschnitt, Schnittdaten};
use super::{mass, oeffnung, Schreibweise, Stil};
use crate::app::Plan;
use crate::baukoerper::dach::{daecher, rand, Ablauf, Aenderung};
use crate::kern::Pt;
use crate::planblatt::Mark;
use crate::querschnitt::Axis;
use crate::referenzgebaeude::{ausfuehren, leer};
use crate::regenwasser::{Bauform, Rinnenmass, Rohrmass};
use crate::{referenzhotel, referenzwohnhaus};

const PRUEFBLATT: &str = include_str!("../../Test/PLN-14/Pruefblatt.csv");

fn soll(kennung: &str) -> (f64, f64) {
    let zeile = PRUEFBLATT.lines().find(|z| z.split(';').next() == Some(kennung)).unwrap_or_else(|| panic!("{kennung} fehlt"));
    let f: Vec<&str> = zeile.split(';').collect();
    (f[2].parse().unwrap(), f[4].parse().unwrap())
}
fn pruefe(kennung: &str, wert: f64) {
    let (soll, toleranz) = soll(kennung);
    assert!((wert - soll).abs() <= toleranz + 1e-9, "{kennung}: {wert} statt {soll}");
}
fn linie(a: [f64; 2], b: [f64; 2]) -> Axis {
    Axis { a: Pt::new(a[0], a[1]), b: Pt::new(b[0], b[1]) }
}
fn quer() -> Axis {
    linie([1.8, -1.5], [1.8, 10.5])
}
fn durch_die_treppe() -> Axis {
    linie([-1.5, 4.68], [15.5, 4.68])
}
fn wohnhaus() -> Box<Plan> {
    let mut p = leer(referenzwohnhaus::NAME);
    ausfuehren(&mut p, referenzwohnhaus::GEBAEUDE.neubau).unwrap();
    p.book.section = Some(quer());
    p
}
fn hotel() -> Box<Plan> {
    let mut p = leer(referenzhotel::NAME);
    ausfuehren(&mut p, referenzhotel::GEBAEUDE.neubau).unwrap();
    p.book.section = Some(linie([1.9, -1.5], [1.9, 15.5]));
    p
}
fn daten(p: &Plan, l: Axis) -> Schnittdaten {
    Schnittdaten::lesen(&p.doc, &p.book, l).unwrap()
}
fn stil(p: &Plan) -> Stil {
    Stil::neu(&p.book, 50, 0)
}
fn hat(f: &Feder, text: &str) -> bool {
    f.d.marks.iter().any(|m| matches!(m, Mark::Text(_, t, ..) if t.contains(text)))
}
/// Öffnung der äußersten Wand eines Geschosses am Anfang oder Ende der Linie.
fn aussen(s: &Schnittdaten, ix: usize, links: bool) -> &Oeffnungsschnitt {
    let o = s.oeffnungen.iter().filter(|o| o.geschoss == ix && o.aussen);
    let ort = |o: &&Oeffnungsschnitt| if links { o.x[0] } else { -o.x[0] };
    o.min_by(|a, b| ort(a).total_cmp(&ort(b))).unwrap()
}

#[test]
fn geschosshoehe_ist_rohdecke_aufbau_und_lichte_hoehe() {
    let p = wohnhaus();
    let s = daten(&p, quer());
    assert!(s.kontrolle().is_empty(), "{:?}", s.kontrolle());
    for (i, g) in s.geschosse.iter().enumerate() {
        pruefe(&format!("W-F{i}"), g.okff);
        pruefe(&format!("W-R{i}"), g.okrd);
        pruefe(&format!("W-U{i}"), g.ukd);
        pruefe(&format!("W-L{i}"), g.licht_roh());
        pruefe(&format!("W-G{i}"), g.hoehe);
        pruefe(&format!("W-G{i}"), g.rohdecke + g.aufbau + g.licht);
    }
    pruefe("W-BP", s.geschosse[0].uk_platte);
    let roh: f64 = s.geschosse.iter().map(|g| g.okrd - g.uk_platte + g.licht_roh()).sum();
    pruefe("W-K", roh + s.geschosse[2].rohdecke);
    // Drei Räume je Geschoss, jeder mit Decke, Boden- und Deckenaufbau.
    for ix in 0..3 {
        let r: Vec<_> = s.raeume.iter().filter(|r| r.geschoss == ix).collect();
        assert_eq!(r.len(), 3, "Geschoss {ix}");
        for r in r {
            assert!(r.decke.is_some() && r.rohdecke.is_some() && r.boden.is_some(), "{r:?}");
            pruefe(&format!("W-G{ix}"), s.geschosse[ix].rohdecke + s.geschosse[ix].aufbau + r.licht() + r.abhaengung);
        }
    }
}

#[test]
fn querketten_im_erdgeschoss() {
    let p = wohnhaus();
    let s = daten(&p, quer());
    let eg: Vec<_> = s.waende.iter().filter(|w| w.geschoss == 1).collect();
    assert_eq!(eg.len(), 4);
    let spanne = |x: Vec<[f64; 2]>| x.iter().map(|x| x[1]).fold(f64::MIN, f64::max) - x.iter().map(|x| x[0]).fold(f64::MAX, f64::min);
    pruefe("W-Q", spanne(eg.iter().map(|w| w.x).collect()));
    pruefe("W-KQ", spanne(eg.iter().map(|w| w.kern.unwrap()).collect()));
    // Stationen ab y = -1,50.
    for (w, k) in eg.iter().zip([[-0.075, 0.165], [3.395, 3.605], [5.85, 5.95], [8.835, 9.075]]) {
        let ist = w.kern.unwrap();
        assert!((ist[0] - 1.5 - k[0]).abs() < 5e-4 && (ist[1] - 1.5 - k[1]).abs() < 5e-4, "{ist:?} statt {k:?}");
    }
}

#[test]
fn dach_und_gruendung_des_wohnhauses() {
    let p = wohnhaus();
    let s = daten(&p, quer());
    let d = &s.daecher[0];
    pruefe("W-TR", d.traufe);
    pruefe("W-FI", d.first);
    pruefe("W-NE", d.neigung);
    pruefe("W-KS", d.kniestockhoehe().unwrap());
    let sohle = s.fundamente.iter().map(|f| f.uk).fold(f64::MAX, f64::min);
    pruefe("W-FU", sohle);
    // Der Anbau liegt in der Linie durch die Treppe.
    let s = daten(&p, durch_die_treppe());
    let d = s.daecher.iter().min_by(|a, b| a.traufe.total_cmp(&b.traufe)).unwrap();
    pruefe("W-TA", d.traufe);
    pruefe("W-FN", d.first);
    let sohle = s.fundamente.iter().map(|f| f.uk).fold(f64::MIN, f64::max);
    pruefe("W-FA", sohle);
}

#[test]
fn oeffnungen_im_schnitt() {
    let p = wohnhaus();
    let s = daten(&p, quer());
    let o = aussen(&s, 1, true);
    pruefe("W-B1", o.o.bruestung_roh.unwrap());
    pruefe("W-H1", o.oben - o.unten);
    pruefe("W-S1", o.sturz);
    let o = aussen(&s, 2, true);
    pruefe("W-S2", o.sturz);
    pruefe("W-ZB", o.unten);
    pruefe("W-ZS", o.oben);
    let s = daten(&p, durch_die_treppe());
    let tuer = aussen(&s, 1, true);
    assert!(!tuer.o.fenster && tuer.o.bodentief());
    pruefe("W-HT", tuer.sturz);
}

/// Schnitt, Ansicht und Grundriss nennen für dieselbe Öffnung dieselben Werte.
#[test]
fn gleiche_oeffnung_hat_ueberall_gleiche_werte() {
    for (p, l) in [(wohnhaus(), quer()), (hotel(), linie([1.9, -1.5], [1.9, 15.5]))] {
        let s = daten(&p, l);
        let h = p.book.house.as_ref().unwrap();
        let ansichten: Vec<_> = (0..4).map(|dir| Ansichtsdaten::lesen(&p.doc, &p.book, dir).unwrap()).collect();
        let mut geprueft = 0;
        for o in &s.oeffnungen {
            let grundriss = oeffnung::alle(h.doc(&p.doc, o.geschoss), &p.book, o.geschoss);
            assert_eq!(grundriss.iter().find(|g| g.id == o.o.id), Some(&o.o));
            let mut gesehen = 0;
            for a in ansichten.iter().flat_map(|a| &a.oeffnungen).filter(|a| a.sichtbar && a.o.id == o.o.id) {
                assert_eq!((a.geschoss, &a.o), (o.geschoss, &o.o));
                assert!((a.unten - o.unten).abs() < 1e-9 && (a.oben - o.oben).abs() < 1e-9);
                gesehen += 1;
            }
            if o.aussen {
                assert_eq!(gesehen, 1, "{} steht in genau einer Ansicht", o.o.nummer);
                geprueft += 1;
            }
        }
        assert!(geprueft >= 4, "nur {geprueft} Außenöffnungen");
    }
}

#[test]
fn treppe_im_wohnhaus() {
    let p = wohnhaus();
    let s = daten(&p, durch_die_treppe());
    assert_eq!(s.treppen.len(), 2);
    for t in &s.treppen {
        assert_eq!(t.steigungen, 17);
        pruefe("W-TS", t.steigung);
        pruefe("W-TB", t.auftritt);
    }
    pruefe("W-TD", s.treppen[0].durchgang.unwrap().hoehe());
}

#[test]
fn hotel_mit_treppe_und_fenstern() {
    let p = hotel();
    let s = daten(&p, p.book.section.unwrap());
    assert!(s.kontrolle().is_empty(), "{:?}", s.kontrolle());
    for i in 1..4 {
        pruefe(&format!("H-F{i}"), s.geschosse[i].okff);
    }
    for i in 0..2 {
        pruefe(&format!("H-L{i}"), s.geschosse[i].licht_roh());
        pruefe(&format!("H-G{i}"), s.geschosse[i].hoehe);
        pruefe(&format!("H-B{i}"), aussen(&s, i, false).sturz);
    }
    pruefe("H-DP", s.dachplatte.unwrap());
    pruefe("H-FU", s.fundamente.iter().map(|f| f.uk).fold(f64::MAX, f64::min));
    pruefe("H-ZB", aussen(&s, 1, false).unten);
    pruefe("H-ZS", aussen(&s, 1, false).oben);
    assert_eq!(s.treppen.len(), 3);
    for (i, t) in s.treppen.iter().enumerate() {
        assert_eq!(t.steigungen, 20);
        pruefe(if i == 0 { "H-S0" } else { "H-S1" }, t.steigung);
        pruefe("H-A", t.auftritt);
        let podeste: Vec<_> = t.podeste().collect();
        assert_eq!(podeste.len(), 1);
        pruefe(&format!("H-P{i}"), podeste[0].oben);
        pruefe(&format!("H-D{i}"), t.durchgang.unwrap().hoehe());
    }
}

fn mit_gelaende(p: &mut Plan) {
    let punkte = [([-5., -5.], -0.30), ([15., -5.], -0.30), ([15., 15.], -0.80), ([-5., 15.], -0.80)];
    let punkte = punkte.map(|(p, z)| (Pt::new(p[0], p[1]), z));
    p.book.site = crate::gelaende::Site::aus_hoehen(&punkte, "Synthetische Aufnahme").unwrap();
}

#[test]
fn gelaende_abhaengung_und_unterzug() {
    let mut p = wohnhaus();
    mit_gelaende(&mut p);
    let ort = crate::ausbau::Ort::Raum { punkt: Pt::new(2., 7.4) };
    crate::ausbau::Auftrag::Anlegen { ebene: 1, typ: "DB-02".into(), ort, waende: Vec::new() }.ausfuehren(&mut p).unwrap();
    crate::stuetze::Auftrag::Traeger { ebene: 1, typ: "T-STB30-50".into(), a: Pt::new(0.5, 1.7), b: Pt::new(3.5, 1.7), unter_decke: 0. }
        .ausfuehren(&mut p)
        .unwrap();
    let s = daten(&p, quer());
    let g = s.gelaende.as_ref().unwrap();
    pruefe("Z-GN", hoehe_an(g.massgebend(), 1.5 - 0.18).unwrap());
    pruefe("Z-GS", hoehe_an(g.massgebend(), 1.5 + 9.18).unwrap());
    let r = s.raeume.iter().find(|r| r.geschoss == 1 && r.abhaengung > 0.).unwrap();
    pruefe("Z-AU", r.ukfd);
    pruefe("Z-AH", r.abhaengung);
    let bekleidung = r.bekleidung.clone().unwrap();
    assert!(s.kontrolle().is_empty(), "{:?}", s.kontrolle());
    let t = s.tragteile.iter().find(|t| t.traeger).unwrap();
    pruefe("Z-UZ", t.uk);
    assert_eq!(t.geschoss, 1);
    let (f, _) = schnitt::blatt(&p.doc, &p.book, quer(), stil(&p)).unwrap();
    for text in ["UKUZ", "UKFD", "Gelände Bestand", &bekleidung, &t.kennung] {
        assert!(hat(&f, text), "{text} fehlt");
    }
}

/// Die absolute Höhe steht nur auf dem Blatt, wenn sie im Projekt belegt ist.
#[test]
fn absolute_hoehe_steht_einmal_je_blatt() {
    let mut p = wohnhaus();
    let zeilen = |p: &Plan| {
        let (f, s) = schnitt::blatt(&p.doc, &p.book, quer(), stil(p)).unwrap();
        let da = f.d.marks.iter().filter(|m| matches!(m, Mark::Text(_, t, ..) if t.starts_with("±0,000 = "))).count();
        (da, s.offen.iter().any(|t| t.starts_with("Absolute Höhe")))
    };
    assert_eq!(zeilen(&p), (0, true));
    let mut site = serde_json::to_value(&p.book.site).unwrap();
    site["datum"] = serde_json::json!(562.3);
    p.book.site = serde_json::from_value(site).unwrap();
    assert_eq!(zeilen(&p), (1, false));
}

#[test]
fn fallrohr_steht_in_der_suedansicht() {
    let mut p = wohnhaus();
    let d = daecher(&p.book).iter().max_by(|a, b| a.traufe.total_cmp(&b.traufe)).map(|d| (*d).clone()).unwrap();
    let kanten = rand::abschnitte(&d.flaechen().unwrap());
    // Die Südtraufe liegt am größten y.
    let a = kanten.iter().max_by(|a, b| a.punkt(a.laenge() * 0.5).y.total_cmp(&b.punkt(b.laenge() * 0.5).y)).unwrap();
    let masse = Rinnenmass {
        bauform: Some(Bauform::Halbrund),
        zuschnitt: Some(333.),
        breite: Some(150.),
        gefaelle: Some(5.),
        absenkung: Some(30.),
        ..Default::default()
    };
    p.dach_setzen(Aenderung::Rinne { dach: d.id.clone(), teil: a.teil, kante: a.kante, masse }).unwrap();
    let ablauf = Ablauf { id: String::new(), name: String::new(), ort: a.punkt(1.), durchmesser: None };
    let masse = Rohrmass { durchmesser: Some(100.), ort: None, unten: Some(0.) };
    p.dach_setzen(Aenderung::Fallrohr { dach: d.id.clone(), ablauf, masse }).unwrap();
    let sued = Ansichtsdaten::lesen(&p.doc, &p.book, 0).unwrap();
    assert_eq!(sued.rohre.len(), 1);
    pruefe("Z-FR", sued.rohre[0].z[0]);
    assert!(sued.rohre[0].text.contains("100 mm"));
    assert!(Ansichtsdaten::lesen(&p.doc, &p.book, 2).unwrap().rohre.is_empty());
}

/// Jede Kette summiert sich auf ihr Gesamtmaß, in beiden Schreibweisen.
#[test]
fn ketten_gehen_auf_und_koten_stehen_auf_dem_blatt() {
    for schreibweise in [Schreibweise::Baumass, Schreibweise::Millimeter] {
        let mut p = wohnhaus();
        p.book.ausfuehrung.schreibweise = schreibweise;
        let mut blaetter = Vec::new();
        for l in [quer(), durch_die_treppe()] {
            let (f, s) = schnitt::blatt(&p.doc, &p.book, l, stil(&p)).unwrap();
            assert!(!s.offen.is_empty(), "Gelände und Fundamentbaustoff fehlen im Modell");
            blaetter.push(f);
        }
        for text in ["±0,00", "Traufe", "OK First", "Dachneigung 35°", "OKFF", "OKRD", "UKD"] {
            assert!(hat(&blaetter[0], text), "{text} fehlt im Schnitt");
        }
        assert!(hat(&blaetter[1], "17 Stg") && hat(&blaetter[1], "Durchgang"));
        assert!(blaetter[0].verweise.len() >= 8, "Sturz, Sohlbank, Sockel und Deckenrand");
        blaetter.extend((0..4).map(|dir| ansicht::blatt(&p.doc, &p.book, dir, stil(&p)).unwrap().0));
        assert!(blaetter[2..].iter().all(|f| hat(f, "OK First") && hat(f, "Außenputz")));
        for f in &blaetter {
            assert!(f.ketten.len() >= 4);
            assert!(f.ketten.iter().any(|k| k.lotrecht));
            for k in &f.ketten {
                let (stationen, g) = (k.kette.stationen(), &k.geschrieben);
                let summe: i64 = g.zahlen.iter().map(|z| mass::lesen(z, schreibweise).unwrap()).sum();
                assert_eq!(summe, mass::mm(stationen[stationen.len() - 1] - stationen[0]), "{}", g.schluessel);
            }
        }
    }
}

#[test]
fn blattarten_fehlen_ohne_gebaeude_und_zeichnen_mit() {
    use crate::planbuch::blattarten::{finden, Vorlage};
    let leer = leer("Leer");
    let p = wohnhaus();
    for (name, anzahl) in [(schnitt::NAME, 1), (ansicht::NAME, 4)] {
        let art = finden(name).unwrap();
        assert!((art.angebot)(&leer.doc, &leer.book).is_empty());
        let angebot = (art.angebot)(&p.doc, &p.book);
        assert_eq!(angebot.len(), anzahl);
        for a in &angebot {
            let v = Vorlage { doc: &p.doc, book: &p.book, objekt: &a.objekt, massstab: a.massstab, meta: &p.book.meta, zahlen: 0 };
            let z = (art.zeichnen)(&v).unwrap();
            assert!(z.bild.bounds().is_finite() && !z.offen.is_empty());
            assert!(!(art.titel)(&p.book.meta, &p.book, &a.objekt).contains('–') || name == schnitt::NAME);
        }
        let fremd = Vorlage { doc: &p.doc, book: &p.book, objekt: "linie:Z", massstab: 50, meta: &p.book.meta, zahlen: 0 };
        assert!((art.zeichnen)(&fremd).is_err());
    }
}
