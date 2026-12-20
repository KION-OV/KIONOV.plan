use super::*;
use crate::{detail::Draft, kern, mengen as listen, raum};

fn nahe(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-7, "{a} statt {b}")
}
fn passend(p: Pt, q: Pt) {
    nahe(p.dist(q), 0.)
}
fn wand(id: u32, a: (f64, f64), b: (f64, f64), d: f64) -> Item {
    Item {
        id,
        a: Pt::new(a.0, a.1),
        b: Pt::new(b.0, b.1),
        thick: d,
        height: 3.,
        kind: Kind::Wall,
        ..Default::default()
    }
}
fn typen() -> [Spec; 3] {
    let eins = Spec::for_wall(240.);
    let mut zwei = Spec::for_wall(360.);
    zwei.wood = true;
    let mut drei = Spec::for_wall(500.);
    drei.concrete = true;
    [eins, zwei, drei]
}
// Unabhängiger Trennachsensatz für die konvexen Grundflächen.
fn getrennt(a: &Stueck, b: &Stueck) -> bool {
    if a.oben <= b.unten + EPS || b.oben <= a.unten + EPS {
        return true;
    }
    for poly in [&a.polygon, &b.polygon] {
        for i in 0..4 {
            let d = poly[(i + 1) % 4] - poly[i];
            let minmax = |p: &[Pt; 4]| {
                p.iter()
                    .map(|&v| cross(d, v))
                    .fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), x| {
                        (l.min(x), h.max(x))
                    })
            };
            let (lo, hi) = minmax(&a.polygon);
            let (l, h) = minmax(&b.polygon);
            if hi <= l + 1e-10 || h <= lo + 1e-10 {
                return true;
            }
        }
    }
    false
}
fn pruefe(model: &BTreeMap<u32, Wand>) {
    let alle: Vec<_> = model.values().flat_map(|w| w.teile.iter()).collect();
    for (j, a) in alle.iter().enumerate() {
        assert!(a.volumen() > 0.);
        for b in &alle[..j] {
            assert!(
                getrennt(a, b),
                "Kollision {:?} / {:?} an {:?} und {:?}",
                a.lage,
                b.lage,
                a.polygon,
                b.polygon
            );
        }
    }
}
#[test]
fn neun_l_kombinationen_stossen_schichtweise() {
    for s in typen() {
        for n in typen() {
            let a = s.total() as f64 / 1000.;
            let b = n.total() as f64 / 1000.;
            let d = Doc {
                items: vec![
                    wand(1, (0., 0.), (4., 0.), a),
                    wand(2, (4., 0.), (4., 3.), b),
                ],
            };
            let mut book = Book::default();
            book.walls.insert(1, s.clone());
            book.walls.insert(2, n.clone());
            let m = modell(&d, &book);
            pruefe(&m);
            for j in 0..4 {
                let left = &m[&1].teile[j];
                let right = &m[&2].teile[j];
                passend(left.polygon[1], right.polygon[0]);
                passend(left.polygon[2], right.polygon[3]);
                assert_eq!(left.lage, right.lage);
            }
            let total: f64 = mengen(&d, &book).iter().map(|x| x.volume).sum();
            nahe(total, (4. * a + 3. * b) * 3.);
        }
    }
}
#[test]
fn t_stoss_an_beiden_seiten_und_entgegen_der_zeichenrichtung() {
    for s in typen() {
        for n in typen() {
            for sign in [1., -1.] {
                let a = s.total() as f64 / 1000.;
                let b = n.total() as f64 / 1000.;
                let d = Doc {
                    items: vec![
                        wand(1, (0., 0.), (5., 0.), a),
                        wand(2, (2., sign * 3.), (2., 0.), b),
                    ],
                };
                let mut book = Book::default();
                book.walls.insert(1, s.clone());
                book.walls.insert(2, n.clone());
                let m = modell(&d, &book);
                pruefe(&m);
                for layer in &m[&2].teile {
                    nahe(layer.polygon[1].y, sign * a / 2.);
                    nahe(layer.polygon[2].y, sign * a / 2.);
                }
                nahe(
                    mengen(&d, &book).iter().map(|v| v.volume).sum(),
                    (5. * a + (3. - a / 2.) * b) * 3.,
                );
            }
        }
    }
}
#[test]
fn geteilter_t_stoss_und_gedrehte_gehrung() {
    let book = Book::default();
    let mut d = Doc {
        items: vec![
            wand(1, (0., 0.), (3., 0.), 0.36),
            wand(2, (3., 0.), (6., 0.), 0.36),
            wand(3, (3., 0.), (3., 2.), 0.24),
        ],
    };
    let m = modell(&d, &book);
    pruefe(&m);
    nahe(m[&3].teile[0].polygon[0].y, 0.18);
    d.items.remove(1);
    d.items[1].a = Pt::new(1.5, 2.);
    d.items[1].b = Pt::new(3., 0.);
    let m = modell(&d, &book);
    pruefe(&m);
    passend(m[&1].teile[0].polygon[1], m[&3].teile[3].polygon[2]);
}
fn fenster() -> Doc {
    Doc {
        items: vec![
            wand(1, (0., 0.), (4., 0.), 0.36),
            Item {
                id: 2,
                kind: Kind::Window,
                a: Pt::new(1., 0.),
                b: Pt::new(3., 0.),
                host: 1,
                height: 1.5,
                sill: 0.9,
                thick: 0.36,
                ..Default::default()
            },
        ],
    }
}
#[test]
fn laibung_und_sturz_belegen_einmal_das_lichte_rohbaumass() {
    let d = fenster();
    let book = Book::default();
    let m = modell(&d, &book);
    pruefe(&m);
    let w = &m[&1];
    let s = book.spec(&Basis::read(&d, 2).unwrap());
    let h = (s.gap + s.overlap) as f64 / 1000.;
    let r = s.recess as f64 / 1000. - 0.003;
    let innen = s.inside as f64 / 1000.;
    let f = (s.recess + s.frame) as f64 / 1000.;
    let ruecklauf = |d: f64, t: f64| d * (2. * t * (1.5 - t) + 2. * t);
    let zula = ruecklauf(r, h) + ruecklauf(0.36 - f, innen);
    let v: f64 = w
        .teile
        .iter()
        .filter(|v| v.laibung)
        .map(Stueck::volumen)
        .sum();
    nahe(v, zula);
    nahe(w.teile.iter().map(Stueck::volumen).sum(), 9. * 0.36 + zula);
    assert_eq!(w.teile.iter().filter(|v| v.laibung && v.im_plan).count(), 6);
    nahe(
        w.rahmen[&2].mitte - w.rahmen[&2].halb,
        s.recess as f64 / 1000. - 0.18,
    );
}
#[test]
fn detailaenderung_aktualisiert_grundriss_3d_mengen_und_export() {
    let d = fenster();
    kern::validate(&d).unwrap();
    let b = Book::default();
    let basis = Basis::read(&d, 2).unwrap();
    let mut entwurf = Draft::new(&b, basis.clone());
    entwurf.spec.insulation += 40.;
    entwurf.spec.wood = true;
    let before = modell(&d, &b);
    let test = vorschau(&d, &b, &basis, &entwurf.spec);
    let (neu, book) = entwurf.checked(&d, &b).unwrap();
    let after = modell(&neu, &book);
    let summe = mengen(&neu, &book);
    pruefe(&after);
    let innen = |w: &Wand| {
        w.teile
            .iter()
            .find(|p| p.im_plan && p.lage == Lage::Innen)
            .unwrap()
            .polygon[3]
            .y
    };
    nahe(innen(&before[&1]), 0.18);
    nahe(innen(&after[&1]), 0.20);
    nahe(
        book.spec(&Basis::read(&neu, 1).unwrap()).insulation as f64,
        200.,
    );
    for (v, w) in test.iter().zip(&summe) {
        nahe(v.volume, w.volume);
        assert!(w.confirmed);
    }
    let holz = &summe[1];
    assert_eq!(holz.material, "Holzfaser");
    nahe(holz.mm, 200.);
    nahe(holz.volume - mengen(&d, &b)[1].volume, 9. * 0.04);
    let image = |doc: &Doc, book: &Book| {
        raum::gebaeude(doc, book, None, -0.65, 1.3, 368, 214, 0., false).pixels
    };
    assert_ne!(image(&d, &b), image(&neu, &book));
    let mut meta = crate::ausgabe::Meta::default();
    meta.lang = 2;
    let (table, _) = listen::materialien(&neu, &book, &meta);
    assert_eq!(table.rows[1][3], "Wood fibre");
    assert_eq!(table.rows[1][6], format!("{:.4}", holz.volume));
    assert!(listen::csv(&table, &meta).contains("Wood fibre"));
}
#[test]
fn gleicher_wandquerschnitt_andere_grenzlage_aendert_das_3d_bild() {
    let d = fenster();
    let mut b = Book::default();
    let mut s = Spec::for_wall(360.);
    s.insulation -= 60.;
    s.core += 60.;
    b.walls.insert(1, s);
    let image = |b: &Book| raum::gebaeude(&d, b, None, -0.4, 1.4, 384, 215, 0., false).pixels;
    assert_ne!(image(&Book::default()), image(&b));
}
#[test]
fn duenne_oder_abweichende_wand_erhaelt_keine_erfundene_schichtung() {
    let mut b = Book::default();
    let d = Doc {
        items: vec![
            wand(1, (0., 0.), (3., 0.), 0.12),
            wand(2, (3., 0.), (3., 4.), 0.24),
        ],
    };
    b.walls.insert(2, Spec::for_wall(360.));
    let result = mengen(&d, &b);
    assert_eq!(result.len(), 2);
    assert!(result
        .iter()
        .all(|m| !m.confirmed && m.material == "Ungeschichtet"));
    nahe(result[0].mm, 120.);
    nahe(result[1].mm, 240.);
}

#[test]
fn ruecksprung_und_innenwaende_am_haus_bleiben_kollisionsfrei() {
    let d = crate::beispiel::haus();
    let b = Book::default();
    let m = modell(&d, &b);
    pruefe(&m);
    let ecke = &m[&2].teile;
    let ruecksprung = &m[&3].teile;
    let kante = ecke
        .iter()
        .find(|t| t.lage == Lage::Innen && t.im_plan && t.polygon[1].y > 2.)
        .unwrap();
    let quer = ruecksprung
        .iter()
        .find(|t| t.lage == Lage::Innen && t.im_plan)
        .unwrap();
    passend(kante.polygon[2], quer.polygon[3]);
    nahe(m[&10].teile[0].polygon[0].y, 2.18);
}

#[test]
fn sockel_und_deckenrand_folgen_dem_geschoss_und_bleiben_vor_der_platte() {
    let d = crate::beispiel::haus();
    let mut h = crate::gebaeude::House::new(&d).unwrap();
    h.add(&d, true).unwrap();
    let mut b = Book {
        house: Some(h),
        ..Default::default()
    };
    let eg = modell(&d, &b);
    pruefe(&eg);
    let rand = &eg[&1];
    let putz = rand
        .teile
        .iter()
        .find(|t| t.lage == Lage::Randputz)
        .unwrap();
    nahe(putz.unten, -0.18);
    let daemmung = rand
        .teile
        .iter()
        .find(|t| t.lage == Lage::Randdaemmung)
        .unwrap();
    nahe(daemmung.unten, -0.33);
    assert!(rand
        .teile
        .iter()
        .filter(|t| t.unten < 0.)
        .all(|t| t.polygon.iter().all(|p| p.y <= EPS)));
    let og = b.house.as_ref().unwrap().doc(&d, 1);
    let oben = modell(og, &b);
    pruefe(&oben);
    let deck = oben[&37]
        .teile
        .iter()
        .find(|t| t.lage == Lage::Randputz)
        .unwrap();
    nahe(deck.unten, -0.33);
    for p in &mut b.house.as_mut().unwrap().levels[0].plate.outline {
        p.y += 0.1;
    }
    b.walls.insert(1, Spec::for_wall(360.));
    let neu = modell(&d, &b);
    assert_eq!(neu[&1].rand, Some(false));
    assert!(neu[&1].teile.iter().all(|t| t.unten >= 0.));
}
