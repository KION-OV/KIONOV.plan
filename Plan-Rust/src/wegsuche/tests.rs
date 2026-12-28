//! Prüfung der gemeinsamen Wegsuche. Nur synthetische Maße.
//! Bericht: Plan-Rust/Test/BRA-03/Fluchtwege.md
//!
//! Prüfhaus, Achsmaße in m, Wände 0,20 m dick, lichte Höhe 3,00 m:
//!
//! ```text
//!   0        4              10
//! 0 +--------+--------------+
//!   21   A   |              |   Tür 11: x = 4,  y 3 bis 4
//!   |        11      B      22  Tür 21: x = 0,  y 1 bis 2, ins Freie
//! 6 +--------+--------------+   Tür 22: x = 10, y 4 bis 5, ins Freie
//! ```
use super::gebiet::Gebiet;
use super::suche::{enden, Sichtnetz};
use super::*;
use crate::gebaeude::House;
use crate::kern::Item;
use crate::regelwerk::RuleProfile;
use crate::treppe::Stair;
use std::collections::BinaryHeap;

pub(crate) fn pt(x: f64, y: f64) -> Pt {
    Pt::new(x, y)
}
pub(crate) fn nah(ist: f64, soll: f64, was: &str) {
    assert!(
        (ist - soll).abs() < 1e-6,
        "{was}: Soll {soll:.6}, ist {ist:.6}"
    );
}
pub(crate) fn wand(id: u32, a: (f64, f64), b: (f64, f64)) -> Item {
    Item {
        id,
        kind: Kind::Wall,
        a: pt(a.0, a.1),
        b: pt(b.0, b.1),
        thick: 0.2,
        height: 3.,
        ..Item::default()
    }
}
pub(crate) fn tuer(id: u32, host: u32, a: (f64, f64), b: (f64, f64)) -> Item {
    Item {
        kind: Kind::Door,
        thick: 0.08,
        height: 2.1,
        host,
        ..wand(id, a, b)
    }
}
pub(crate) fn zeichnung() -> Doc {
    Doc {
        items: vec![
            wand(1, (0., 0.), (10., 0.)),
            wand(2, (10., 0.), (10., 6.)),
            wand(3, (10., 6.), (0., 6.)),
            wand(4, (0., 6.), (0., 0.)),
            wand(5, (4., 0.), (4., 6.)),
            tuer(11, 5, (4., 3.), (4., 4.)),
            tuer(21, 4, (0., 1.), (0., 2.)),
            tuer(22, 2, (10., 4.), (10., 5.)),
        ],
    }
}
/// Zwei Geschosse mit gerader Treppe in B, Antritt x = 8, Austritt x = 5.
pub(crate) fn haus_mit_treppe() -> (Doc, Book) {
    let doc = zeichnung();
    let mut h = House::new(&doc).unwrap();
    h.add(&doc, true).unwrap();
    h.set_stair(
        0,
        Some(Stair {
            lower: 0,
            nr: 0,
            start: pt(8., 1.),
            end: pt(5., 1.),
            width: 1.,
            rises: 16,
            covered: 4,
            margin: 0.04,
            art: Default::default(),
        }),
    );
    h.check_stairs(&doc).unwrap();
    let book = Book {
        house: Some(h),
        ..Default::default()
    };
    (doc, book)
}
/// Synthetisches Regelprofil anlegen und wählen.
pub(crate) fn profil_waehlen(book: &mut Book, fassung: &str) {
    let p = RuleProfile {
        kennung: "muster-wege".into(),
        fassung: fassung.into(),
        titel: "Erfundene Musterregel".into(),
        beispiel: true,
        ..Default::default()
    };
    if book.regelwerk.profil(&p.kennung, fassung).is_none() {
        book.regelwerk.profile.push(p);
    }
    book.regelwerk
        .auswahl
        .insert("muster-wege".into(), fassung.into());
}
pub(crate) fn angabe(wert: f64) -> grenzwert::Angabe {
    grenzwert::Angabe {
        wert,
        fundstelle: "Synthetisches Konzept, Abschnitt 1".into(),
        stand: "Fassung A".into(),
        profil: "muster-wege".into(),
    }
}

fn kasten(x0: f64, y0: f64, x1: f64, y1: f64) -> Vieleck {
    Vieleck::neu(vec![pt(x0, y0), pt(x1, y0), pt(x1, y1), pt(x0, y1)]).unwrap()
}
/// Netz aus einem Raum 10 × 4 m mit Hindernissen.
fn feldnetz(hindernisse: Vec<Vieleck>, breite: Option<f64>) -> Netz {
    let g = Gebiet::neu(vec![kasten(0., 0., 10., 4.)], hindernisse);
    let mut zustaende = 0;
    let sicht = Sichtnetz::neu(&g, enden(&[], 0), breite, &|_, _| true, &mut zustaende).unwrap();
    Netz {
        raeume: Vec::new(),
        tueren: Vec::new(),
        verbindungen: Vec::new(),
        hinweise: Vec::new(),
        gebiete: vec![g],
        sicht: vec![sicht],
        zustaende,
        schmal: BTreeSet::new(),
    }
}
fn weg(n: &Netz, von: Pt, bis: Pt) -> Option<Weg> {
    let ziel = Ziel {
        nummer: 0,
        ebene: 0,
        ort: bis,
    };
    n.weg(&n.feld(&[ziel], &Ohne::default()), 0, von)
}

/// Block bis an die untere Wand, darüber 1,00 m frei. Von Hand:
/// √(3² + 2²) + 2 + √(3² + 2²).
#[test]
fn weg_um_ein_hindernis_mit_engster_stelle() {
    let block = || vec![kasten(4., 0., 6., 3.)];
    let soll = 2. * 13_f64.sqrt() + 2.;
    let w = weg(&feldnetz(block(), None), pt(1., 1.), pt(9., 1.)).unwrap();
    nah(w.laenge, soll, "Länge");
    assert_eq!(w.punkte.len(), 4);
    let e = w.engste.unwrap();
    nah(e.breite, 1., "Engste Stelle");
    assert!(e.mitte().x >= 4. && e.mitte().x <= 6.);
    // Grenzfall: Genau 1,00 m gefordert geht, mehr nicht.
    let w = weg(&feldnetz(block(), Some(1.)), pt(1., 1.), pt(9., 1.)).unwrap();
    nah(w.laenge, soll, "Länge mit Breite");
    assert_eq!(
        weg(&feldnetz(block(), Some(1.001)), pt(1., 1.), pt(9., 1.)),
        None
    );
}

/// Oben 0,50 m, unten 1,00 m frei. Mit geforderter Breite wechselt die Seite.
#[test]
fn geforderte_breite_waehlt_den_anderen_durchgang() {
    let block = || vec![kasten(4., 1., 6., 3.5)];
    let (von, bis) = (pt(1., 3.4), pt(9., 3.4));
    let oben = weg(&feldnetz(block(), None), von, bis).unwrap();
    nah(oben.laenge, 2. * 3_f64.hypot(0.1) + 2., "oben");
    nah(oben.engste.unwrap().breite, 0.5, "oben eng");
    let unten = weg(&feldnetz(block(), Some(0.6)), von, bis).unwrap();
    nah(unten.laenge, 2. * 3_f64.hypot(2.4) + 2., "unten");
    nah(unten.engste.unwrap().breite, 1., "unten eng");
}

/// Aneinanderstoßende Hindernisse lassen keinen Spalt, auch nicht an einer
/// gemeinsamen Kante oder in einem einzigen Punkt.
#[test]
fn beruehrende_hindernisse_sind_kein_durchgang() {
    let kante = feldnetz(vec![kasten(4., 0., 6., 2.), kasten(4., 2., 6., 4.)], None);
    assert_eq!(weg(&kante, pt(1., 2.), pt(9., 2.)), None);
    let punkt = feldnetz(vec![kasten(3., 0., 5., 2.), kasten(5., 2., 7., 4.)], None);
    assert_eq!(weg(&punkt, pt(1., 1.), pt(9., 3.)), None);
    assert_eq!(weg(&punkt, pt(4., 3.), pt(6., 1.)), None);
}

#[test]
fn haus_wird_als_raeume_tueren_und_wege_gelesen() {
    let (doc, book) = (zeichnung(), Book::default());
    let n = Netz::neu(&doc, &book, &Vorgaben::default()).unwrap();
    assert_eq!(n.raeume.len(), 2);
    assert_eq!(n.hinweise, Vec::<String>::new());
    let aussen: Vec<u32> = n
        .tueren
        .iter()
        .filter(|t| t.nach_aussen())
        .map(|t| t.id)
        .collect();
    assert_eq!(aussen, [21, 22]);
    assert!(n.tueren.iter().all(|t| t.licht.is_none()));
    // Aus der Ecke von B: knickt an beiden Kanten der Laibung von Tür 11 ab.
    let f = n.feld(&[n.ziel_an(0, 21).unwrap()], &Ohne::default());
    let w = n.weg(&f, 0, pt(9.9, 0.1)).unwrap();
    nah(
        w.laenge,
        5.8_f64.hypot(2.9) + 0.2 + 3.9_f64.hypot(1.5),
        "Ecke von B",
    );
    assert_eq!(w.tueren, [11, 21]);
    let e = w.engste.unwrap();
    nah(e.breite, 1., "Türöffnung");
    assert!(e.roh, "Ohne Ausstattung ist nur das Rohbaumaß bekannt");
    // Die Tür ist zu: kein Weg.
    let zu = Vorgaben {
        gesperrt: [11].into(),
        ..Default::default()
    };
    let n = Netz::neu(&doc, &book, &zu).unwrap();
    let f = n.feld(&[n.ziel_an(0, 21).unwrap()], &Ohne::default());
    assert_eq!(n.weg(&f, 0, pt(9.9, 0.1)), None);
    assert!(n.weg(&f, 0, pt(3.9, 0.1)).is_some());
}

/// Entferntester Punkt zwischen zwei Ausgängen. Er liegt nicht in einer
/// Ecke, sondern dort, wo beide Wege gleich lang sind. Gegenrechnung durch
/// Halbieren der Strecke auf der unteren Wand.
#[test]
fn fernpunkt_liegt_zwischen_zwei_ausgaengen() {
    let (doc, book) = (zeichnung(), Book::default());
    let n = Netz::neu(&doc, &book, &Vorgaben::default()).unwrap();
    let ziele = [n.ziel_an(0, 21).unwrap(), n.ziel_an(1, 22).unwrap()];
    let f = n.feld(&ziele, &Ohne::default());
    let west = |x: f64| (x - 4.1).hypot(2.9) + 0.2 + 3.9_f64.hypot(1.5);
    let ost = |x: f64| (10. - x).hypot(4.4);
    let (mut a, mut b) = (4.1, 9.9);
    for _ in 0..60 {
        let m = (a + b) / 2.;
        if west(m) < ost(m) {
            a = m;
        } else {
            b = m;
        }
    }
    let raum = n
        .raeume
        .iter()
        .position(|r| r.form.enthaelt(pt(8., 3.)))
        .unwrap();
    let (fern, ohne) = n.fernpunkt(&f, raum);
    let fern = fern.unwrap();
    assert!((fern.laenge - west(a)).abs() < 5e-4, "{fern:?}");
    assert!((fern.ort.x - a).abs() < 5e-3 && fern.ort.y < 0.101);
    assert_eq!(ohne, None);
}

/// Unabhängige Gegenprobe: kürzester Weg auf einem Raster von 0,1 m mit 16
/// Richtungen, das nur die Rohmaße oben kennt. Ein Rasterweg ist nie kürzer
/// und höchstens 2,8 % plus zwei Zellen länger.
#[test]
fn gegenprobe_auf_dem_raster() {
    const S: f64 = 0.1;
    // Zellen in Dezimetern: beide Räume und die Türöffnungen 11 und 21.
    let frei = |i: i32, j: i32| {
        let innen = (1..=59).contains(&j);
        (1..=39).contains(&i) && innen
            || (41..=99).contains(&i) && innen
            || (39..=41).contains(&i) && (30..=40).contains(&j)
            || (-1..=1).contains(&i) && (10..=20).contains(&j)
    };
    let ziel = (0, 15);
    let mut dist = std::collections::BTreeMap::from([(ziel, 0_f64)]);
    let mut halde = BinaryHeap::from([(std::cmp::Reverse(0_i64), ziel)]);
    while let Some((_, p)) = halde.pop() {
        let d = dist[&p];
        for (dx, dy) in [
            (1, 0),
            (0, 1),
            (1, 1),
            (1, -1),
            (1, 2),
            (2, 1),
            (1, -2),
            (2, -1),
        ] {
            for v in [1, -1] {
                let q = (p.0 + v * dx, p.1 + v * dy);
                // Alle Rasterpunkte zwischen Anfang und Ende müssen frei sein.
                let (x0, x1) = (p.0.min(q.0), p.0.max(q.0));
                let (y0, y1) = (p.1.min(q.1), p.1.max(q.1));
                if !(x0..=x1).all(|i| (y0..=y1).all(|j| frei(i, j))) {
                    continue;
                }
                let neu = d + f64::from(dx * dx + dy * dy).sqrt() * S;
                if dist.get(&q).is_none_or(|x| neu < x - 1e-9) {
                    dist.insert(q, neu);
                    halde.push((std::cmp::Reverse((neu * 1e6) as i64), q));
                }
            }
        }
    }
    let n = Netz::neu(&zeichnung(), &Book::default(), &Vorgaben::default()).unwrap();
    let f = n.feld(&[n.ziel_an(0, 21).unwrap()], &Ohne::default());
    for (i, j) in [(98, 2), (98, 58), (42, 2), (42, 58), (38, 58), (70, 30)] {
        let genau = n
            .laenge(&f, 0, pt(f64::from(i) * S, f64::from(j) * S))
            .unwrap();
        let raster = dist[&(i, j)];
        assert!(
            genau <= raster + 1e-6 && raster <= genau * 1.028 + 0.2,
            "({i}, {j}): genau {genau:.4}, Raster {raster:.4}"
        );
    }
}

#[test]
fn treppe_verbindet_zwei_geschosse() {
    let (doc, book) = haus_mit_treppe();
    let v = Vorgaben {
        treppen: true,
        ..Default::default()
    };
    let n = Netz::neu(&doc, &book, &v).unwrap();
    assert_eq!(n.hinweise, Vec::<String>::new());
    let f = n.feld(&[n.ziel_an(0, 22).unwrap()], &Ohne::default());
    let w = n.weg(&f, 1, pt(4.5, 1.)).unwrap();
    let h = book.house.as_ref().unwrap();
    let hoehe = h.z(1) - h.z(0);
    let soll = 0.5 + 3_f64.hypot(hoehe) + 2_f64.hypot(3.5);
    nah(w.laenge, soll, "über die Treppe");
    assert_eq!(w.verbindungen(), [0]);
    assert_eq!(w.punkte.first().unwrap().ebene, 1);
    assert_eq!(w.punkte.last().unwrap().ebene, 0);
    // Ohne Treppe oder mit zu schmaler Treppe bleibt das Obergeschoss ohne Weg.
    let ohne = Netz::neu(&doc, &book, &Vorgaben::default()).unwrap();
    let f = ohne.feld(&[ohne.ziel_an(0, 22).unwrap()], &Ohne::default());
    assert_eq!(ohne.weg(&f, 1, pt(4.5, 1.)), None);
    let eng = Netz::neu(
        &doc,
        &book,
        &Vorgaben {
            breite: Some(1.01),
            ..v
        },
    )
    .unwrap();
    let f = eng.feld(&[eng.ziel_an(0, 22).unwrap()], &Ohne::default());
    assert_eq!(eng.weg(&f, 1, pt(4.5, 1.)), None);
}

#[test]
fn grenzwert_gilt_nur_fuer_die_gewaehlte_fassung() {
    let mut book = Book::default();
    let fehler = angabe(1.).binden(&book.regelwerk).unwrap_err();
    assert!(fehler.contains("nicht gewählt"));
    profil_waehlen(&mut book, "1");
    let g = angabe(1.).binden(&book.regelwerk).unwrap();
    assert_eq!(g.gilt(&book.regelwerk), Ok(()));
    profil_waehlen(&mut book, "2");
    assert!(g
        .gilt(&book.regelwerk)
        .unwrap_err()
        .contains("nicht gewählt"));
    profil_waehlen(&mut book, "1");
    book.regelwerk.profile[0].titel = "Andere Musterregel".into();
    assert!(g.gilt(&book.regelwerk).unwrap_err().contains("geändert"));
    for wert in [0., -1., f64::NAN] {
        assert!(angabe(wert).binden(&book.regelwerk).is_err());
    }
}

/// BIM-27: Zwei Treppen im selben Geschosspaar sind zwei Verbindungen. Der
/// Weg nimmt die nähere.
#[test]
fn weg_waehlt_zwischen_zwei_treppen() {
    let (doc, mut book) = haus_mit_treppe();
    let h = book.house.as_mut().unwrap();
    let erste = h.stairs[0].clone();
    h.stairs.push(Stair { nr: 1, start: pt(8., 3.), end: pt(5., 3.), ..erste });
    h.check_stairs(&doc).unwrap();
    let v = Vorgaben { treppen: true, ..Default::default() };
    let n = Netz::neu(&doc, &book, &v).unwrap();
    assert_eq!(n.verbindungen.len(), 2);
    assert_ne!(n.verbindungen[0].art, n.verbindungen[1].art);
    assert!(n.verbindungen[1].titel.contains("Treppe 2"), "{}", n.verbindungen[1].titel);
    let f = n.feld(&[n.ziel_an(0, 22).unwrap()], &Ohne::default());
    assert_eq!(n.weg(&f, 1, pt(4.5, 3.)).unwrap().verbindungen(), [1]);
    // Entfällt die nähere Treppe, bleibt der Weg über die erste.
    book.house.as_mut().unwrap().stairs.pop();
    let n = Netz::neu(&doc, &book, &v).unwrap();
    let f = n.feld(&[n.ziel_an(0, 22).unwrap()], &Ohne::default());
    assert_eq!(n.weg(&f, 1, pt(4.5, 3.)).unwrap().verbindungen(), [0]);
}
