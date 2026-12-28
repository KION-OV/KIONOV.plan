use super::*;
use crate::{
    baukoerper::dach::daecher as dachliste,
    kern::Doc,
    modellkern,
    phasen::serie::{bilanz, umbauplaene, Zeile, Zustand},
    platte, raeume,
    referenzgebaeude::pruefung::{self, *},
};
use std::collections::{BTreeMap, BTreeSet};

/// Vor dem ersten Lauf von Hand gerechnet. Siehe `Test/BIM-31`.
const PRUEFBLATT: &str = include_str!("../../Test/BIM-31/Pruefblatt.csv");
const TOLERANZ: f64 = 0.001;

fn neubau() -> Box<Plan> {
    let mut p = leer(NAME);
    ausfuehren(&mut p, &BESTAND).unwrap();
    p
}
fn grundrisse(p: &Plan) -> Vec<Doc> {
    [EG, OG, DG].map(|ix| plan(p, ix).clone()).to_vec()
}
fn anzahl(d: &Doc) -> f64 {
    d.items.iter().filter(|i| i.kind.is_opening()).count() as f64
}
fn laenge(w: &[Item]) -> f64 {
    w.iter().map(|w| w.a.dist(w.b)).sum()
}
/// Summe aller Räume eines Geschosses. Jeder Raum hat lichte Kanten.
fn raumsumme(d: &Doc) -> f64 {
    let r = raeume::erkennen(d);
    assert!(!r.is_empty() && r.iter().all(|r| r.innen), "Raum ohne lichte Kanten");
    r.iter().map(|r| r.flaeche).sum()
}
/// Volumen bis zum Dach aus dem Aufmaß der Wandform.
fn bis_zum_dach(p: &Plan, achse: Achse) -> f64 {
    let id = waende(plan(p, DG), &[achse])[0].id;
    p.book.volumes.forms.0[&id].from_plan(&p.doc, &p.book, id).unwrap().quantify().volume
}
fn streifen(p: &Plan, w: &[Item]) -> f64 {
    p.book
        .volumes
        .footings
        .items
        .iter()
        .filter(|f| f.tie.as_ref().is_some_and(|t| w.iter().any(|w| w.id == t.number)))
        .map(|f| f.volume())
        .sum()
}
fn dachmengen(p: &Plan, form: Form) -> (f64, f64) {
    let m = dachliste(&p.book).iter().find(|d| d.form == form).expect("Dach").mengen().unwrap();
    (m.grund, m.dach)
}

fn bestand_messen(p: &Plan) -> Masse {
    let h = p.book.house.as_ref().expect("Gebäude");
    let [eg, og, dg] = [plan(p, EG), plan(p, OG), plan(p, DG)];
    let aussen = waende(eg, &AUSSEN);
    // Außenmaß aus Achse und Wanddicke, unabhängig von der Geschossplatte.
    let mass = |f: fn(&Pt) -> f64| {
        let enden: Vec<(f64, f64)> =
            aussen.iter().flat_map(|w| [(f(&w.a), w.thick / 2.), (f(&w.b), w.thick / 2.)]).collect();
        enden.iter().map(|(x, d)| x + d).fold(f64::MIN, f64::max)
            - enden.iter().map(|(x, d)| x - d).fold(f64::MAX, f64::min)
    };
    let sattel = dachliste(&p.book).iter().find(|d| d.form == Form::Sattel).expect("Satteldach");
    let first = sattel
        .flaechen()
        .unwrap()
        .iter()
        .flat_map(|f| f.ring.iter().map(|q| f.ebene.at(*q)).collect::<Vec<_>>())
        .fold(f64::MIN, f64::max);
    let [unten, oben] = [EG, OG].map(|i| h.stair(i).expect("Treppe"));
    assert_eq!((unten.start, unten.end, unten.width), (oben.start, oben.end, oben.width));
    assert!((unten.rise(h) - oben.rise(h)).abs() < 1e-9 && (unten.area() - oben.area()).abs() < 1e-9);
    let (grund, dach) = dachmengen(p, Form::Sattel);
    let alle: f64 = bilanz(&p.doc, &p.book).iter().map(|z| z.volumen).sum();
    BTreeMap::from([
        ("A1", laenge(&aussen[..1])),
        ("A2", laenge(&aussen[3..])),
        ("A3", mass(|p| p.x)),
        ("A4", mass(|p| p.y)),
        ("A5", laenge(&aussen)),
        ("H1", h.z(EG)),
        ("H2", h.z(OG)),
        ("H3", h.z(DG)),
        ("H4", h.z(EG) - h.levels[EG].plate.depth()),
        ("H5", h.top()),
        ("H6", h.z(DG) + first),
        ("T1", oben.rise(h)),
        ("T2", oben.going()),
        ("T3", oben.area()),
        ("R1", raum(eg, 2., 1.)),
        ("R2", raum(eg, 9., 1.)),
        ("R3", raum(eg, 1., 3.7)),
        ("R4", raum(eg, 4., 7.5)),
        ("R5", raum(eg, 10., 7.5)),
        ("R6", raum(og, 2., 1.)),
        ("R7", raum(og, 9., 1.)),
        ("R8", raum(og, 1., 3.7)),
        ("R9", raum(og, 4., 7.5)),
        ("R10", raum(og, 10., 7.5)),
        ("R11", raum(dg, 1., 1.)),
        ("R12", [eg, og, dg].map(raumsumme).iter().sum()),
        ("B1", volumen(p, EG, &aussen)),
        ("B2", volumen(p, EG, &waende(eg, &[A]))),
        ("B3", volumen(p, EG, &waende(eg, &[B, C, D]))),
        ("B4", volumen(p, OG, &waende(og, &AUSSEN))),
        ("B5", volumen(p, OG, &waende(og, &[A]))),
        ("B6", volumen(p, OG, &waende(og, &[B, C, D]))),
        ("B7", volumen(p, DG, &waende(dg, &[NORD, SUED]))),
        ("B8", volumen(p, DG, &waende(dg, &GIEBEL))),
        ("B9", alle),
        ("V1", bis_zum_dach(p, WEST_NORD)),
        ("V2", bis_zum_dach(p, SUED)),
        ("M1", platte::flaeche(&h.levels[EG].plate.outline)),
        ("M2", platte::flaeche(&h.levels[OG].plate.outline) - h.cut_area(OG)),
        ("M3", platte::flaeche(&h.levels[DG].plate.outline) - h.cut_area(DG)),
        ("M4", platte::flaeche(&h.roof.outline)),
        ("M5", streifen(p, &aussen)),
        ("D1", grund),
        ("D2", dach),
        ("O1", anzahl(eg)),
        ("O2", anzahl(og)),
        ("O3", anzahl(dg)),
    ])
}

fn summe(zeilen: &[Zeile], zustand: Zustand, ebene: Option<usize>) -> f64 {
    zeilen
        .iter()
        .filter(|z| z.zustand == zustand && ebene.is_none_or(|ix| z.ebene == ix))
        .map(|z| z.volumen)
        .sum()
}
fn nichts(v: f64, was: &str) {
    assert!(v.abs() < 1e-9, "{was}: {v}");
}
/// R2 bis R4 nacheinander. Jeder Zustand zählt gegen den Bestand.
fn umbau_messen(p: &mut Plan) -> Masse {
    let vorher = grundrisse(p);
    let mut ist = Masse::new();

    ausfuehren(p, &UMBAU[..1]).unwrap();
    let z = bilanz(&p.doc, &p.book);
    ist.insert("U1", summe(&z, Zustand::Rueckbau, Some(EG)));
    ist.insert("U2", summe(&z, Zustand::Rueckbau, Some(OG)));
    ist.insert("U3", summe(&z, Zustand::Neubau, None));
    nichts(summe(&z, Zustand::Rueckbau, Some(DG)), "Rückbau DG in R2");

    ausfuehren(p, &UMBAU[1..4]).unwrap();
    let z = bilanz(&p.doc, &p.book);
    let anbau = waende(plan(p, EG), &ANBAU);
    let neu_anbau: f64 = z
        .iter()
        .filter(|z| z.zustand == Zustand::Neubau && z.ebene == EG && anbau.iter().any(|w| w.id == z.id))
        .map(|z| z.volumen)
        .sum();
    ist.insert("U4", summe(&z, Zustand::Rueckbau, Some(EG)));
    ist.insert("U5", summe(&z, Zustand::Rueckbau, Some(OG)));
    ist.insert("U6", neu_anbau);
    ist.insert("U7", summe(&z, Zustand::Neubau, Some(EG)) - neu_anbau);
    ist.insert("U8", summe(&z, Zustand::Neubau, Some(OG)));
    nichts(summe(&z, Zustand::Rueckbau, Some(DG)) + summe(&z, Zustand::Neubau, Some(DG)), "DG in R3");
    let platte = p.book.volumes.bodies.iter().find(|b| b.label == "Bodenplatte 01").expect("Bodenplatte");
    let (grund, dach) = dachmengen(p, Form::Flach);
    ist.insert("A6", laenge(&anbau));
    ist.insert("U14", platte.net() * platte.depth);
    ist.insert("U15", streifen(p, &anbau));
    ist.insert("U16", grund);
    ist.insert("U17", dach);
    ist.insert("U18", ausbau::ansicht::mengenzeilen(&p.doc, &p.book).first().expect("Parkett").flaeche);

    ausfuehren(p, &UMBAU[4..]).unwrap();
    ist.extend(endstand_messen(p, &vorher));
    ist
}

fn endstand_messen(p: &Plan, vorher: &[Doc]) -> Masse {
    let nachher = grundrisse(p);
    let [eg, og, dg] = [&nachher[EG], &nachher[OG], &nachher[DG]];
    let z = bilanz(&p.doc, &p.book);
    let bilanz_ende = summe(&z, Zustand::Bestand, None) - summe(&z, Zustand::Rueckbau, None)
        + summe(&z, Zustand::Neubau, None);
    let direkt = wandvolumen(&nachher);
    assert!((bilanz_ende - direkt).abs() < 1e-6, "Bilanz {bilanz_ende}, Endstand {direkt}");
    let w = wechsel(&z, vorher, &nachher);
    BTreeMap::from([
        ("N1", raum(eg, 2., 1.)),
        ("N2", raum(eg, 9., 1.)),
        ("N3", raum(eg, 1., 3.7)),
        ("N4", raum(eg, 6., 7.5)),
        ("N5", raum(eg, 3., -2.)),
        ("N6", raum(og, 2., 1.)),
        ("N7", raum(og, 7., 1.)),
        ("N8", raum(og, 10., 1.)),
        ("N9", raum(og, 1., 3.7)),
        ("N10", raum(og, 6., 7.5)),
        ("N11", raum(dg, 3., 7.)),
        ("N12", raum(dg, 9., 7.)),
        ("N13", raum(dg, 1., 4.)),
        ("N14", raum(dg, 1., 1.)),
        ("N15", nachher.iter().map(raumsumme).sum()),
        ("U9", summe(&z, Zustand::Rueckbau, Some(DG))),
        ("U10", summe(&z, Zustand::Neubau, Some(DG))),
        ("U11", summe(&z, Zustand::Rueckbau, None)),
        ("U12", summe(&z, Zustand::Neubau, None)),
        ("U13", direkt),
        ("O4", anzahl(eg)),
        ("O5", anzahl(og)),
        ("O6", anzahl(dg)),
        ("Z1", w.ersetzt[0]),
        ("Z2", w.ersetzt[1]),
        ("Z3", w.umgebaut),
        ("Z4", w.entfernt[1]),
        ("Z5", w.neu[0]),
        ("Z6", w.neu[1]),
        ("Z7", w.zeilen[0]),
        ("Z8", w.zeilen[1]),
    ])
}
/// Volumen aller Wände direkt aus den Grundrissen, ohne das Register.
fn wandvolumen(d: &[Doc]) -> f64 {
    d.iter()
        .flat_map(|d| {
            d.items.iter().filter(|w| w.kind == Kind::Wall).map(|w| {
                let w1 = std::slice::from_ref(w);
                (w.a.dist(w.b) * w.height - oeffnungsflaeche(d, w1)) * w.thick
            })
        })
        .sum()
}

/// Zahl der gewechselten Öffnungen, jeweils Fenster und Türen.
#[derive(Default)]
struct Wechsel {
    ersetzt: [f64; 2],
    umgebaut: f64,
    entfernt: [f64; 2],
    neu: [f64; 2],
    /// Entfernte und neue Öffnungen im Register.
    zeilen: [f64; 2],
}
fn art(i: &Item) -> usize {
    match i.kind {
        Kind::Window => 0,
        Kind::Door => 1,
        _ => panic!("Öffnung {i:?}"),
    }
}
fn wirt<'a>(d: &'a Doc, i: &Item) -> &'a Item {
    d.items.iter().find(|w| w.id == i.host).expect("Wand der Öffnung")
}
/// Dieselbe Wandachse und eine gemeinsame Fläche in der Wandebene.
fn uebereinander((wa, a): (&Item, &Item), (wb, b): (&Item, &Item)) -> bool {
    if wa.a.dist(wb.a) > 1e-9 || wa.b.dist(wb.b) > 1e-9 {
        return false;
    }
    let von_bis = |i: &Item| {
        let (x, y) = (wa.a.dist(i.a), wa.a.dist(i.b));
        (x.min(y), x.max(y))
    };
    let (u, v) = (von_bis(a), von_bis(b));
    u.0.max(v.0) < u.1.min(v.1) - 1e-6 && a.sill.max(b.sill) < (a.sill + a.height).min(b.sill + b.height) - 1e-6
}
/// Ordnet entfernte und neue Öffnungen aus dem Register einander zu. Ersetzt
/// heißt: gleiche Art, gleiche Wand, gemeinsame Fläche.
fn wechsel(z: &[Zeile], vorher: &[Doc], nachher: &[Doc]) -> Wechsel {
    // Öffnungen stehen ohne Volumen im Register, Durchbrüche mit Volumen.
    let holen = |zustand, d: &[Doc]| -> Vec<(usize, Item)> {
        z.iter()
            .filter(|r| r.zustand == zustand && r.volumen == 0.)
            .map(|r| {
                let i = d[r.ebene].items.iter().find(|i| i.id == r.id).expect("Öffnung");
                assert!(i.kind.is_opening());
                (r.ebene, i.clone())
            })
            .collect()
    };
    let alt = holen(Zustand::Rueckbau, vorher);
    let mut neu = holen(Zustand::Neubau, nachher);
    let mut w = Wechsel { zeilen: [alt.len() as f64, neu.len() as f64], ..Default::default() };
    for (ix, a) in &alt {
        let platz = neu.iter().position(|(jx, n)| {
            ix == jx && uebereinander((wirt(&vorher[*ix], a), a), (wirt(&nachher[*jx], n), n))
        });
        match platz.map(|i| neu.remove(i).1) {
            Some(n) if n.kind == a.kind => w.ersetzt[art(a)] += 1.,
            Some(_) => w.umgebaut += 1.,
            None => w.entfernt[art(a)] += 1.,
        }
    }
    for (_, n) in &neu {
        w.neu[art(n)] += 1.;
    }
    nichts(w.entfernt[0], "Fenster ohne Ersatz");
    w
}

#[test]
fn alle_pflichtmasse_stimmen_mit_dem_pruefblatt() {
    let mut p = neubau();
    let mut ist = bestand_messen(&p);
    ist.extend(umbau_messen(&mut p));
    vergleichen(PRUEFBLATT, ist);
}

#[test]
fn baustoffe_folgen_den_wandtypen() {
    let p = bauen(&GEBAEUDE).unwrap();
    let stoff = |ix, achsen: &[Achse]| {
        let w = waende(plan(&p, ix), achsen);
        let s = &p.book.walls[&w[0].id];
        for w in &w {
            assert_eq!(p.book.walls[&w.id].layers(), s.layers());
            assert!((w.thick * 1000. - s.total() as f64).abs() < 1e-3);
            let (_, _, lokal) = p.book.types.typed_wall(w.id).expect("Wandtyp");
            assert!(!lokal, "Wand {}", w.id);
        }
        (s.material(), s.partition(), s.total())
    };
    for ix in [EG, OG] {
        assert_eq!(stoff(ix, &AUSSEN), (System::Masonry, false, 500.));
        assert_eq!(stoff(ix, &[A]), (System::Masonry, true, 240.));
        assert_eq!(stoff(ix, &[B, C]), (System::Masonry, true, 120.));
    }
    assert_eq!(stoff(DG, &[NORD, SUED, WEST_NORD, OST_SUED]), (System::Masonry, false, 500.));
    assert_eq!(stoff(DG, &[F, G, H, H_SCHRAEGE]), (System::Masonry, true, 120.));
    assert_eq!(stoff(EG, &ANBAU).0, System::Clt);
    let h = p.book.house.as_ref().unwrap();
    assert!(h.levels[EG].plate.holz.is_none());
    for ix in [OG, DG] {
        let b = h.levels[ix].plate.holz.expect("Holzbalkendecke");
        assert!((b.dicke() - 0.25).abs() < 1e-9 && (h.levels[ix].plate.slab - 0.25).abs() < 1e-9);
    }
}

/// Zwei Rechtecke entlang der Achsen als (x0, y0, x1, y1).
fn schnittflaeche(a: [f64; 4], b: [f64; 4]) -> f64 {
    (a[2].min(b[2]) - a[0].max(b[0])).max(0.) * (a[3].min(b[3]) - a[1].max(b[1])).max(0.)
}
#[test]
fn kein_bauteil_zaehlt_doppelt() {
    let mut p = neubau();
    for schritt in 0..=UMBAU.len() {
        if schritt > 0 {
            ausfuehren(&mut p, &UMBAU[schritt - 1..schritt]).unwrap();
        }
        // Jede Kennung kommt im ganzen Haus nur einmal vor.
        let mut ids = BTreeSet::new();
        for d in grundrisse(&p) {
            assert!(d.items.iter().all(|i| ids.insert(i.id)));
            let w: Vec<_> = d.items.iter().filter(|i| i.kind == Kind::Wall).collect();
            for (i, a) in w.iter().enumerate() {
                for b in &w[i + 1..] {
                    // Achsen dürfen sich berühren, aber nicht aufeinanderliegen.
                    let kasten = |w: &Item, s: f64| {
                        let quer = w.a.x == w.b.x;
                        let (dx, dy) = if quer { (s, 0.) } else { (0., s) };
                        [w.a.x.min(w.b.x) - dx, w.a.y.min(w.b.y) - dy, w.a.x.max(w.b.x) + dx, w.a.y.max(w.b.y) + dy]
                    };
                    let gleich = (a.a.x == a.b.x) == (b.a.x == b.b.x);
                    if gleich {
                        let f = schnittflaeche(kasten(a, a.thick / 2.), kasten(b, b.thick / 2.));
                        nichts(f, &format!("Schritt {schritt}, Wände {} und {}", a.id, b.id));
                    }
                }
            }
        }
        // Eine Registerzeile je Zustand und Bauteil. Durchbrüche und
        // Schließungen haben eigene Zeilen mit Volumen.
        let mut zeilen = BTreeSet::new();
        for z in bilanz(&p.doc, &p.book) {
            assert!(zeilen.insert((z.zustand as u8, z.ebene, z.id, z.volumen == 0.)), "Schritt {schritt}: {z:?}");
        }
        let fuss: Vec<_> = p
            .book
            .volumes
            .footings
            .items
            .iter()
            .map(|f| {
                let s = f.width / 2.;
                let (dx, dy) = if (f.a.x - f.b.x).abs() < 1e-9 { (s, 0.) } else { (0., s) };
                [f.a.x.min(f.b.x) - dx, f.a.y.min(f.b.y) - dy, f.a.x.max(f.b.x) + dx, f.a.y.max(f.b.y) + dy]
            })
            .collect();
        for (i, a) in fuss.iter().enumerate() {
            for b in &fuss[i + 1..] {
                nichts(schnittflaeche(*a, *b), "Fundamente");
            }
        }
    }
    assert_eq!(p.book.volumes.footings.items.len(), 7);
    assert_eq!(dachliste(&p.book).len(), 2);
}

#[test]
fn jeder_schritt_laesst_sich_zuruecknehmen_und_wiederholen() {
    pruefung::verlauf(&GEBAEUDE);
}

#[test]
fn speichern_und_oeffnen_erhalten_alle_bauzustaende() {
    let (p, q) = pruefung::speichern(&GEBAEUDE);
    let vorher = grundrisse(&neubau());
    // Beide Pläne messen gegen denselben, getrennt aufgebauten Bestand.
    assert_eq!(endstand_messen(&q, &vorher), endstand_messen(&p, &vorher));
    for (von, bis) in [(1, 2), (2, 3), (3, 4)] {
        assert_eq!(mengen(&q, von, bis), mengen(&p, von, bis));
    }
}

/// Rückbau und Neubau in m³ aus der Phasenliste eines Umbaupakets.
fn mengen(p: &Plan, von: u32, bis: u32) -> [f64; 2] {
    let plaene = umbauplaene(p, von, bis).unwrap();
    let csv = plaene.iter().find(|(n, _)| n == "Phasen.csv").expect("Phasen.csv");
    let csv = String::from_utf8(csv.1.clone()).unwrap();
    let mut out = [0.; 2];
    for zeile in csv.trim_start_matches('\u{feff}').lines().skip(1) {
        let f: Vec<_> = zeile.split(';').collect();
        assert_eq!(f.len(), 16, "{zeile}");
        let v: f64 = f[8].replace(',', ".").parse().unwrap_or_else(|_| panic!("{zeile}"));
        match f[0] {
            "Rückbau" => out[0] += v,
            "Neubau" => out[1] += v,
            _ => {}
        }
    }
    out
}

#[test]
fn vom_leeren_blatt_bis_zu_den_umbauplaenen_je_zustand() {
    let mut p = leer(NAME);
    assert!(p.doc.items.is_empty() && p.book.house.is_none());
    for a in BESTAND.iter().chain(&UMBAU) {
        let vorher = p.back.len();
        ausfuehren(&mut p, std::slice::from_ref(a)).unwrap();
        assert!(p.back.len() > vorher, "{}", a.titel);
        modellkern::BuildingModel::new(&p.doc, &p.book).unwrap_or_else(|e| panic!("{}: {e}", a.titel));
    }
    // Von Hand: Unterschied zum jeweils vorigen Stand, zuletzt R1 bis R4.
    for (von, bis, soll) in [
        (1, 2, [1.730538 + 0.972, 0.]),
        (2, 3, [1.255125 + 0.972, 9.820815 + 1.32575 + 0.797418]),
        (3, 4, [3.0102, 7.815864]),
        (1, 4, [7.939863, 19.759847]),
    ] {
        let plaene = umbauplaene(&p, von, bis).unwrap();
        let namen: Vec<_> = plaene.iter().map(|f| f.0.as_str()).collect();
        println!("R{von} bis R{bis}: {namen:?}");
        assert!(plaene.iter().all(|(_, inhalt)| !inhalt.is_empty()));
        assert!(namen.iter().any(|n| n.ends_with(".pdf")));
        // Je Geschoss Bestand, Rückbau, Neubau, Vergleich und Endzustand.
        for ix in [EG, OG, DG] {
            let vorsatz = format!("{ix:02}-");
            let n = namen.iter().filter(|n| n.starts_with(&vorsatz) && n.ends_with(".svg")).count();
            assert!(n >= 5, "R{bis}, Geschoss {ix}: {n} Blätter");
        }
        let ist = mengen(&p, von, bis);
        for (was, i, s) in [("Rückbau", ist[0], soll[0]), ("Neubau", ist[1], soll[1])] {
            assert!((i - s).abs() < TOLERANZ, "R{von} bis R{bis} {was}: Soll {s}, Modell {i}");
        }
    }
    assert!(umbauplaene(&p, 4, 5).is_err(), "Es gibt genau vier Stände.");
}

#[test]
fn zwei_laeufe_ergeben_dasselbe_haus() {
    pruefung::gleichlauf(&GEBAEUDE);
}

#[test]
fn einstieg_oeffnet_das_haus_ungeaendert_mit_verlauf() {
    let p = pruefung::einstieg(1);
    assert_eq!(p.title, NAME);
    assert_eq!(p.book.house.as_ref().unwrap().levels.len(), 3);
}
