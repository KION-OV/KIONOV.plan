//! BIM-26 · Abnahme am Satteldach und am Flachdach mit Attika. Die Sollwerte
//! sind von Hand gerechnet, siehe Plan-Rust/Test/BIM-26/Dachsicherheit.md.
//! Grenzwerte und Maße sind frei gewählte Prüfwerte.
use super::kontrolle::Befund;
use super::*;
use crate::app::Plan;
use crate::baukoerper::dach::{
    daecher, Aenderung, Attika, Dach, Form as Dachform, Gaube, Gaubenart, Kante, Teil, FLACH, TYPEN,
};
use crate::detail::Book;
use crate::kern::{Doc, Item, Kind};
use eframe::egui::Context;

mod agent;
mod bedienung;

fn pt(x: f64, y: f64) -> Pt {
    Pt::new(x, y)
}
fn near(a: f64, b: f64, tol: f64) {
    assert!((a - b).abs() < tol, "{a} != {b}");
}
/// Satteldach 10 × 8 m, Überstand 0,5 m, 3 : 4 geneigt. Der Kosinus ist genau
/// 0,8, jede Dachfläche misst 11 × 5,625 m. Die untere gehört zur Kante 2.
fn satteldach() -> Dach {
    let (t, g) = (Kante::Traufe, Kante::Giebel);
    let ring = vec![pt(0., 0.), pt(10., 0.), pt(10., 8.), pt(0., 8.)];
    Dach {
        id: "sattel".into(),
        name: "Satteldach".into(),
        level: "0".into(),
        traufe: 3.,
        ueberstand: 0.5,
        typ: TYPEN[0].key.into(),
        form: Dachform::Sattel,
        umriss: ring.clone(),
        teile: vec![Teil { ring, kanten: vec![t, g, t, g], neigung: 0.75f64.atan().to_degrees(), profil: None }],
        gauben: Vec::new(),
        ablaeufe: Vec::new(),
        flaechen: Vec::new(),
        waende: false,
        attika: None,
        traufholz: Default::default(),
    }
}
/// Schleppgaube 2 m breit, im Grundriss von x 4 bis 6 und y 5 bis 7.
fn gaube() -> Gaube {
    Gaube {
        id: "gaube".into(),
        art: Gaubenart::Schlepp,
        teil: 0,
        kante: 2,
        mitte: 5.,
        abstand: 1.,
        breite: 2.,
        hoehe: 1.,
        neigung: 0.25f64.atan().to_degrees(),
    }
}
/// Flachdach 12 × 8 m mit Attika, innen 11,28 × 7,28 m von x 0,36 bis 11,64
/// und y 0,36 bis 7,64. Es steigt im Plan nach unten mit 2 %.
fn flachdach() -> Dach {
    let g = Kante::Giebel;
    let ring = vec![pt(0., 0.), pt(12., 0.), pt(12., 8.), pt(0., 8.)];
    Dach {
        id: "flach".into(),
        name: "Flachdach".into(),
        form: Dachform::Flach,
        umriss: ring.clone(),
        teile: vec![Teil { ring, kanten: vec![Kante::Traufe, g, g, g], neigung: FLACH, profil: None }],
        attika: Some(Attika { hoehe: 0.25, breite: 0.36, abdeckung: None }),
        ..satteldach()
    }
}
fn buch(mut d: Dach) -> Book {
    let mut b = Book::default();
    d.level = b.identity.part("storey", 0);
    b.volumes.fit.get_or_insert_with(Default::default).daecher.push(d);
    b
}
fn dach_mut(b: &mut Book) -> &mut Dach {
    &mut b.volumes.fit.as_mut().unwrap().daecher[0]
}
fn wert(wert: f64) -> Option<Wert> {
    Some(Wert { wert, beleg: Beleg { quelle: "Synthetische Festlegung".into(), stand: "Prüfung".into() } })
}
fn grenzwerte(dach: &str, randabstand: f64, seil: f64) -> Vorgang {
    Vorgang::Grenzwerte {
        grenzwerte: Vorgabe {
            dach: dach.into(),
            randabstand: wert(randabstand),
            seillaenge: wert(seil),
            ..Default::default()
        },
    }
}
fn teil(id: &str, dach: &str, lage: Lage) -> Vorgang {
    Vorgang::Bauteil { bauteil: Bauteil { id: id.into(), name: format!("Teil {id}"), dach: dach.into(), lage } }
}
fn ort(x: f64, y: f64) -> Ort {
    Ort::neu((0, 0), pt(x, y))
}
fn punkt(id: &str, dach: &str, x: f64, y: f64) -> Vorgang {
    teil(id, dach, Lage::Anschlagpunkt { ort: ort(x, y) })
}
fn weg(id: &str, dach: &str, breite: f64, punkte: &[(f64, f64)]) -> Vorgang {
    teil(id, dach, Lage::Wartungsweg { breite, punkte: punkte.iter().map(|p| ort(p.0, p.1)).collect() })
}
fn gelaender(id: &str, hoehe: f64, strecken: &[(Pt, Pt)]) -> Vorgang {
    let strecken = strecken.iter().map(|s| Strecke { von: s.0, bis: s.1 }).collect();
    teil(id, "flach", Lage::Gelaender { hoehe, strecken })
}
fn setzen(b: &Book, liste: &[Vorgang]) -> Book {
    liste.iter().fold(b.clone(), |b, v| v.anwenden(&b).unwrap().0)
}
fn stand(b: &Book) -> Dachstand {
    auswerten(&Doc::default(), b).daecher.remove(0)
}
fn texte(d: &Dachstand, stufe: Stufe) -> Vec<&str> {
    d.befunde.iter().filter(|b| b.stufe == stufe).map(|b: &Befund| b.text.as_str()).collect()
}
fn plan() -> Box<Plan> {
    let mut p = Box::new(Plan::new(&Context::default()));
    p.replace(crate::beispiel::haus(), "BIM-26");
    p
}
fn dach_setzen(p: &mut Plan, d: Dach) {
    let level = p.book.identity.part("storey", 0);
    p.dach_setzen(Aenderung::Neu(Dach { level, ..d })).unwrap();
}
/// Alle fünf Bauteilarten auf dem Satteldach, das schon im Projekt ist. Für
/// den Test der 3D-Ansicht.
pub(crate) fn anlage(p: &mut Plan) {
    p.dachsicherheit_setzen(&[
        punkt("a", "sattel", 1.5, 2.),
        punkt("b", "sattel", 8., 2.),
        teil("seil", "sattel", Lage::Seilsystem { punkte: vec!["a".into(), "b".into()] }),
        weg("weg", "sattel", 0.6, &[(1., 3.), (9., 3.)]),
        teil("fang", "sattel", Lage::Schneefang { von: ort(0., 0.), bis: ort(10., 0.) }),
    ])
    .unwrap();
    let rand = Strecke { von: pt(-0.5, -0.5), bis: pt(10.5, -0.5) };
    p.dachsicherheit_setzen(&[teil("gel", "sattel", Lage::Gelaender { hoehe: 1., strecken: vec![rand] })]).unwrap();
}

/// Punkt 2 m vor dem unteren Rand des Flachdachs, Seil 3 m.
#[test]
fn einzelner_punkt_am_flachdach() {
    let b = setzen(&buch(flachdach()), &[grenzwerte("flach", 2., 3.), punkt("a", "flach", 6., 2.36)]);
    let d = stand(&b);
    // Bei 2 % Gefälle sind 2 m im Grundriss 2·√1,0004 = 2,0004 m.
    near(d.punkte[0].randabstand.unwrap(), 2.0004, 1e-6);
    // Umlaufender Rand 2·11,28 + 2·7,28·1,0002 = 37,1229 m.
    near(d.randlaenge(), 37.122911, 1e-5);
    // Am Rand reicht das Seil um √(9 − 4,0016) = 2,235710 m nach beiden Seiten.
    let r = d.rand.iter().find(|r| r.seil > 0.).unwrap();
    near(r.seil, 4.471420, 1e-5);
    assert_eq!(r.offen.len(), 2);
    near(r.offen[0].0.dist(r.offen[0].1), 5.64 - 2.235710, 1e-5);
    near(d.luecke().unwrap(), 37.122911 - 4.471420, 1e-5);
    // Kreis 9π weniger Abschnitt 3,0957 m², im Grundriss durch 1,0002.
    near(d.punkte[0].flaeche, 25.1736, 0.05);
    let m = texte(&d, Stufe::Mangel);
    assert_eq!(m, ["Dachrand nicht abgedeckt: 5 Abschnitte mit zusammen 32,65 m von 37,12 m."]);
    // Näher am Rand als gefordert ist ein Mangel, genau auf dem Maß nicht.
    let nah = stand(&setzen(&b, &[punkt("a", "flach", 6., 2.)]));
    assert!(texte(&nah, Stufe::Mangel)[1..].iter().chain(&texte(&nah, Stufe::Mangel)[..1])
        .any(|t| t.contains("1,64 m zum Dachrand, gefordert 2,00 m")), "{:?}", nah.befunde);
}

/// Das Seil folgt der Dachhaut über den First, der Weg wird dabei länger.
#[test]
fn reichweite_ueber_den_first_in_wahrer_laenge() {
    let b = setzen(&buch(satteldach()), &[grenzwerte("sattel", 2., 4.), punkt("a", "sattel", 5., 5.)]);
    let d = stand(&b);
    // 1 m bis zum First sind 1,25 m, dahinter bleiben 2,75 m, also 2,2 m.
    let hoch = d.punkte[0].bereich.iter().map(|p| p.y).fold(f64::MAX, f64::min);
    near(hoch, 4. - 2.2, 1e-9);
    // Zur Traufe sind es 3,5 m im Grundriss und 4,375 m in der Dachfläche.
    near(d.punkte[0].randabstand.unwrap(), 4.375, 1e-9);
    // An der Gaube endet das Seil.
    let mut g = b.clone();
    dach_mut(&mut g).gauben.push(gaube());
    let g = setzen(&g, &[punkt("a", "sattel", 5., 4.6)]);
    let tief = stand(&g).punkte[0].bereich.iter().filter(|p| (p.x - 5.).abs() < 1e-6).map(|p| p.y).fold(0., f64::max);
    near(tief, 5., 1e-9);
}

/// Der Ortgang knickt am First. Im Grundriss liegen beide Stücke auf einer
/// Geraden, für Länge und Randabstand zählt der Knick.
#[test]
fn ortgang_knickt_am_first() {
    let b = setzen(&buch(satteldach()), &[grenzwerte("sattel", 2., 4.), punkt("a", "sattel", 9., 4.5)]);
    let d = stand(&b);
    let ortgang: Vec<f64> = d.rand.iter().filter(|r| r.name == "Ortgang").map(|r| r.laenge).collect();
    assert_eq!(ortgang.len(), 4);
    ortgang.iter().for_each(|l| near(*l, 5.625, 1e-9));
    near(d.randlaenge(), 2. * 11. + 4. * 5.625, 1e-9);
    // Waagrecht 1,5 m zum Ortgang, auf gleicher Höhe.
    near(d.punkte[0].randabstand.unwrap(), 1.5, 1e-9);
    assert!(texte(&d, Stufe::Mangel).iter().any(|t| t.contains("1,50 m zum Dachrand, gefordert 2,00 m")), "{:?}", d.befunde);
}

/// Flachdach mit Randabstand 2 m und Seil 3 m: Teilung höchstens
/// 2·√5 = 4,472 m. Lang 7,28 m und quer 3,28 m zwischen den Ecken.
#[test]
fn vorschlag_am_flachdach_deckt_den_ganzen_rand() {
    let b = setzen(&buch(flachdach()), &[grenzwerte("flach", 2., 3.)]);
    let v = Vorgang::PunkteVorschlagen { id: "v".into(), dach: "flach".into(), teil: 0, kante: 0 };
    let (b, text) = v.anwenden(&b).unwrap();
    assert_eq!(text, "6 Anschlagpunkte auf Flachdach Teil 1 · Traufe 1 vorgeschlagen");
    let d = stand(&b);
    let mut orte: Vec<(i64, i64)> =
        d.punkte.iter().map(|p| ((p.ort.x * 100.).round() as i64, (p.ort.y * 100.).round() as i64)).collect();
    orte.sort_unstable();
    assert_eq!(orte, [(236, 236), (236, 564), (600, 236), (600, 564), (964, 236), (964, 564)]);
    for p in &d.punkte {
        near(p.randabstand.unwrap(), 2., 1e-6);
    }
    assert_eq!((d.luecke(), d.maengel()), (Some(0.), 0));
    // Noch einmal vorschlagen setzt keine Punkte doppelt.
    let e = Vorgang::PunkteVorschlagen { id: "w".into(), dach: "flach".into(), teil: 0, kante: 0 };
    assert!(e.anwenden(&b).unwrap_err().contains("keine freie Stelle"));
}

/// Satteldachfläche mit Randabstand 2 m und Seil 4 m: halbe Teilung
/// √12 = 3,464 m, drei Punkte an der Traufe und je einer am Ortgang bei
/// 2 + 3,625/1,5 = 4,4167 m über der Traufe.
#[test]
fn vorschlag_am_satteldach_von_hand_gerechnet() {
    let b = setzen(&buch(satteldach()), &[grenzwerte("sattel", 2., 4.)]);
    let v = |id: &str, kante| Vorgang::PunkteVorschlagen { id: id.into(), dach: "sattel".into(), teil: 0, kante };
    let eine = setzen(&b, &[v("s", 2)]);
    let d = stand(&eine);
    let mut orte: Vec<(i64, i64)> =
        d.punkte.iter().map(|p| ((p.ort.x * 1000.).round() as i64, (p.ort.y * 1000.).round() as i64)).collect();
    orte.sort_unstable();
    assert_eq!(orte, [(1500, 4967), (1500, 6900), (5000, 6900), (8500, 4967), (8500, 6900)]);
    // Offen bleiben die andere Traufe mit 11 m und je Ortgang 3,369229 m: Über
    // den First reicht das Seil bis y = 4,966667 − 3,464102/1,25 = 2,195385.
    near(d.luecke().unwrap(), 11. + 2. * 3.369231, 1e-4);
    assert!(eine.dachsicherheit.bauteile.iter().all(|t| matches!(t.lage, Lage::Anschlagpunkt { ort } if ort.kante == 2)));
    let d = stand(&setzen(&eine, &[v("n", 0)]));
    assert_eq!((d.punkte.len(), d.maengel()), (10, 0));
    near(d.randlaenge(), 44.5, 1e-9);
    near(d.luecke().unwrap(), 0., 1e-9);
}

/// Zweiter Rechenweg: dichte Prüfstellen am Rand gegen Kreise in der
/// Dachfläche, ohne die Geometrie des Programms.
#[test]
fn vorschlag_haelt_auch_mit_anderen_werten() {
    for (rand, seil) in [(1., 1.5), (1.5, 6.), (2.5, 3.6), (0.5, 2.)] {
        let b = setzen(&buch(flachdach()), &[grenzwerte("flach", rand, seil)]);
        let v = Vorgang::PunkteVorschlagen { id: "v".into(), dach: "flach".into(), teil: 0, kante: 0 };
        let d = stand(&setzen(&b, &[v]));
        assert_eq!(d.maengel(), 0, "{rand} {seil}: {:?}", d.befunde);
        let k = 1.0004f64.sqrt();
        for i in 0..=1000 {
            let t = i as f64 / 1000.;
            let (x, y) = (0.36 + 11.28 * t, 0.36 + 7.28 * t);
            for q in [pt(x, 0.36), pt(x, 7.64), pt(0.36, y), pt(11.64, y)] {
                let nah = d.punkte.iter().map(|p| (p.ort.x - q.x).hypot((p.ort.y - q.y) * k)).fold(f64::MAX, f64::min);
                assert!(nah <= seil + 1e-6, "{rand} {seil}: {q:?} {nah}");
            }
        }
    }
}

/// Ist das Seil kürzer als der Randabstand mal √2, erreicht kein zulässiger
/// Punkt eine Dachecke. Der Vorschlag verschweigt das nicht: Je Ecke bleiben
/// zweimal 2,5 − √(9 − 6,25) = 0,841688 m offen.
#[test]
fn vorschlag_mit_zu_kurzem_seil_laesst_die_ecken_offen() {
    let b = setzen(&buch(flachdach()), &[grenzwerte("flach", 2.5, 3.)]);
    let v = Vorgang::PunkteVorschlagen { id: "v".into(), dach: "flach".into(), teil: 0, kante: 0 };
    let d = stand(&setzen(&b, &[v]));
    near(d.luecke().unwrap(), 8. * 0.841688, 1e-3);
    assert_eq!(texte(&d, Stufe::Mangel), ["Dachrand nicht abgedeckt: 8 Abschnitte mit zusammen 6,73 m von 37,12 m."]);
}

#[test]
fn seilsystem_reicht_auf_ganzer_laenge() {
    let b = setzen(
        &buch(flachdach()),
        &[
            grenzwerte("flach", 2., 3.),
            punkt("a", "flach", 2.36, 2.36),
            punkt("b", "flach", 9.64, 2.36),
            teil("seil", "flach", Lage::Seilsystem { punkte: vec!["a".into(), "b".into()] }),
        ],
    );
    let d = stand(&b);
    near(d.seile[0].laenge, 7.28, 1e-9);
    // Die lange Kante ist ganz erreicht, zwischen den Punkten läuft man mit.
    let r = d.rand.iter().find(|r| r.a.y < 0.5 && r.b.y < 0.5).unwrap();
    near(r.seil, 11.28, 1e-6);
    // Ohne Seil bliebe die Mitte offen: 7,28 − 2·2,235710 = 2,808580 m.
    let ohne = stand(&setzen(&b, &[Vorgang::Entfernen { id: "seil".into() }]));
    let r = ohne.rand.iter().find(|r| r.a.y < 0.5 && r.b.y < 0.5).unwrap();
    near(r.laenge - r.seil, 2.808580, 1e-5);
    // Ein Punkt am Seil lässt sich nicht einzeln entfernen.
    let e = Vorgang::Entfernen { id: "a".into() }.anwenden(&b).unwrap_err();
    assert!(e.contains("hängt an diesem Punkt"), "{e}");
}

#[test]
fn gelaender_und_attika_zaehlen_ab_der_belegten_hoehe() {
    let unten = (pt(0.36, 0.36), pt(11.64, 0.36));
    let mit = |hoehe: f64, umwehrung: Option<Wert>| {
        let v = Vorgabe { dach: "flach".into(), umwehrung, ..Default::default() };
        let mut liste = vec![gelaender("g", hoehe, &[unten])];
        if Grenze::ALLE.iter().any(|g| v.wert(*g).is_some()) {
            liste.push(Vorgang::Grenzwerte { grenzwerte: v });
        }
        stand(&setzen(&buch(flachdach()), &liste))
    };
    // Ohne belegte Höhe zählt das Geländer, die Höhe bleibt offen.
    let d = mit(1., None);
    near(d.luecke().unwrap(), 37.122911 - 11.28, 1e-5);
    assert_eq!(texte(&d, Stufe::Offen).len(), 2, "{:?}", d.befunde);
    // Zu niedrig zählt es nicht.
    let d = mit(0.9, wert(1.));
    near(d.luecke().unwrap(), 37.122911, 1e-5);
    assert!(texte(&d, Stufe::Mangel).iter().any(|t| t.contains("0,90 m hoch, gefordert 1,00 m")));
    // Die Attikakrone liegt 0,25 m über dem höchsten Dachrand. Bei 2 % sind
    // 0,30 m erst 2,5 m vor diesem Rand erreicht: 4,78 m je Seite, dazu die
    // ganze tiefe Kante.
    let d = mit(1., wert(0.3));
    near(d.rand.iter().map(|r| r.attika).sum(), 11.28 + 2. * 4.78 * 1.0004f64.sqrt(), 1e-5);
    near(d.luecke().unwrap(), 11.28 + 2. * 2.5 * 1.0004f64.sqrt(), 1e-5);
    // Neben dem Dachrand gibt es kein Geländer.
    let e = gelaender("g", 1., &[(pt(1., 1.), pt(5., 1.))]).anwenden(&buch(flachdach())).unwrap_err();
    assert!(e.contains("freien Dachrand"), "{e}");
}

#[test]
fn wartungsweg_an_gaube_dachrand_und_first() {
    let mut d = satteldach();
    d.gauben.push(gaube());
    let b = buch(d);
    // Quer zum Gefälle durch die Gaube von x 4 bis 6.
    let s = stand(&setzen(&b, &[weg("w", "sattel", 0.6, &[(1., 6.), (9., 6.)])]));
    let w = &s.wege[0];
    near(w.laenge, 8., 1e-9);
    assert_eq!(w.unterbrechungen.len(), 1);
    near(w.unterbrechungen[0].laenge, 2., 1e-9);
    assert_eq!(w.unterbrechungen[0].grund, "Schleppgaube");
    assert_eq!(texte(&s, Stufe::Mangel), ["Teil w: 1 Unterbrechung, zusammen 2,00 m (Schleppgaube)."]);
    // 0,6 m in der Dachfläche sind im Grundriss 0,48 m. Bis zur Gaube bei
    // y = 7 bleibt der Weg in der Achse y = 7,24 gerade frei.
    for (y, n) in [(7.2, 1), (7.24, 0), (7.3, 0)] {
        let s = stand(&setzen(&b, &[weg("w", "sattel", 0.6, &[(1., y), (9., y)])]));
        assert_eq!(s.wege[0].unterbrechungen.len(), n, "{y}");
        near(s.wege[0].baender[0][0].dist(s.wege[0].baender[0][3]), 0.48, 1e-9);
    }
    // Über den First: 4 m im Grundriss sind 5 m Weg.
    let mut voll = setzen(&b, &[weg("w", "sattel", 0.6, &[(2., 6.), (2., 2.)])]);
    let s = stand(&voll);
    near(s.wege[0].laenge, 5., 1e-9);
    assert!(s.wege[0].unterbrechungen.is_empty() && s.maengel() == 0);
    // Ein kleinerer Überstand schneidet das Ende ab: Dachrand bei y = 8.
    voll = setzen(&voll, &[weg("w", "sattel", 0.6, &[(2., 6.), (2., 8.4)])]);
    dach_mut(&mut voll).ueberstand = 0.;
    let s = stand(&voll);
    near(s.wege[0].unterbrechungen[0].laenge, 0.4, 1e-9);
    assert_eq!(s.wege[0].unterbrechungen[0].grund, "außerhalb der Dachfläche");
    // Zwei Meter auf dem Dach zählen 2,5 m, der Rest im Grundriss.
    near(s.wege[0].laenge, 2.5 + 0.4, 1e-9);
}

#[test]
fn schneefang_parallel_zur_traufe() {
    let mut d = satteldach();
    d.gauben.push(gaube());
    let b = buch(d);
    let v = |abstand: f64, seite: f64| Vorgang::SchneefangVorschlagen {
        id: "s".into(),
        dach: "sattel".into(),
        teil: 0,
        kante: 2,
        abstand,
        seite,
    };
    // 0,5 m über der Traufe, unter der Gaube durchgehend 11 − 2·0,2 m.
    let s = stand(&setzen(&b, &[v(0.5, 0.2)]));
    assert_eq!(s.faenge.len(), 1);
    near(s.faenge[0].laenge, 10.6, 1e-9);
    near(s.faenge[0].abstand.unwrap(), 0.5, 1e-9);
    near(s.faenge[0].von.y, 8.1, 1e-9);
    near(s.faenge[0].von.x, -0.3, 1e-9);
    // 3 m über der Traufe liegt die Gaube im Weg: zweimal 4,5 − 0,4 m.
    let (hoch, text) = v(3., 0.2).anwenden(&b).unwrap();
    assert!(text.starts_with("Schneefang in 2 Abschnitten"), "{text}");
    let s = stand(&hoch);
    assert_eq!(s.faenge.len(), 2);
    for f in &s.faenge {
        near(f.laenge, 4.1, 1e-9);
    }
    assert_eq!(s.maengel(), 0);
    // Schräg, durch die Gaube und auf dem Flachdach geht es nicht.
    let linie = |a: (f64, f64), e: (f64, f64)| teil("x", "sattel", Lage::Schneefang { von: ort(a.0, a.1), bis: ort(e.0, e.1) });
    assert!(linie((1., 8.), (9., 7.5)).anwenden(&b).unwrap_err().contains("nicht parallel zur Traufe"));
    assert!(linie((1., 6.), (9., 6.)).anwenden(&b).unwrap_err().contains("quert die Schleppgaube"));
    let flach = Vorgang::SchneefangVorschlagen {
        id: "s".into(),
        dach: "flach".into(),
        teil: 0,
        kante: 0,
        abstand: 0.5,
        seite: 0.,
    };
    assert!(flach.anwenden(&buch(flachdach())).unwrap_err().contains("geneigte Dachfläche"));
    assert!(v(6., 0.).anwenden(&b).is_err(), "Über dem First");
}

/// Eine Tür an der Traufe ist nur ein Hinweis und kein Mangel.
#[test]
fn tuer_unter_der_traufe_ohne_schneefang() {
    let tuer = Item {
        id: 7,
        kind: Kind::Door,
        a: pt(4., 7.85),
        b: pt(5., 7.85),
        thick: 0.3,
        height: 2.1,
        ..Item::default()
    };
    let innen = Item { id: 8, a: pt(4., 5.), b: pt(5., 5.), ..tuer.clone() };
    let giebel = Item { id: 9, a: pt(0.15, 5.), b: pt(0.15, 6.), ..tuer.clone() };
    let doc = Doc { items: vec![tuer, innen, giebel] };
    let b = setzen(&buch(satteldach()), &[weg("w", "sattel", 0.6, &[(1., 5.), (9., 5.)])]);
    let hinweise = |b: &Book| -> Vec<String> {
        let d = auswerten(&doc, b).daecher.remove(0);
        assert_eq!(d.maengel(), 0);
        texte(&d, Stufe::Hinweis).into_iter().map(str::to_owned).collect()
    };
    let h = hinweise(&b);
    assert!(h.len() == 1 && h[0].contains("Tür #7") && h[0].contains("auf 1,00 m"), "{h:?}");
    let fang = |von: f64, bis: f64| teil("f", "sattel", Lage::Schneefang { von: ort(von, 8.), bis: ort(bis, 8.) });
    let h = hinweise(&setzen(&b, &[fang(4.6, 9.)]));
    assert!(h.len() == 1 && h[0].contains("auf 0,60 m"), "{h:?}");
    assert!(hinweise(&setzen(&b, &[fang(3., 9.)])).is_empty());
}

#[test]
fn nichts_wird_geraten() {
    let b = setzen(&buch(satteldach()), &[punkt("a", "sattel", 5., 6.)]);
    let d = stand(&b);
    // Ohne Seillänge gibt es weder Bereich noch ein Urteil über den Dachrand.
    assert!(d.punkte[0].bereich.is_empty() && !d.geprueft && d.luecke().is_none());
    assert_eq!(texte(&d, Stufe::Offen).len(), 2, "{:?}", d.befunde);
    assert_eq!(d.maengel(), 0);
    let v = Vorgang::PunkteVorschlagen { id: "v".into(), dach: "sattel".into(), teil: 0, kante: 2 };
    assert!(v.anwenden(&b).unwrap_err().contains("mit Quelle eintragen"));
    let kurz = setzen(&b, &[grenzwerte("sattel", 2., 2.)]);
    assert!(v.anwenden(&kurz).unwrap_err().contains("größer sein als der Randabstand"));
    for (q, s) in [("", "2026"), ("Datenblatt", " ")] {
        let w = Wert { wert: 2., beleg: Beleg { quelle: q.into(), stand: s.into() } };
        let v = Vorgabe { dach: "sattel".into(), randabstand: Some(w), ..Default::default() };
        assert!(Vorgang::Grenzwerte { grenzwerte: v }.anwenden(&b).is_err());
    }
    assert!(punkt("x", "sattel", 5., 9.).anwenden(&b).unwrap_err().contains("nicht auf dem Dach"));
    assert!(punkt("x", "fehlt", 5., 6.).anwenden(&b).unwrap_err().contains("Dach fehlt"));
    assert!(punkt("a", "sattel", 5., 6.).anwenden(&b).unwrap_err().contains("unverändert"));
    let seil = teil("s", "sattel", Lage::Seilsystem { punkte: vec!["a".into(), "x".into()] });
    assert!(seil.anwenden(&b).unwrap_err().contains("fehlt auf diesem Dach"));
}

/// Module aus BIM-22 stören Punkte und Wege. Gelesen wird nur ihre Lage.
#[test]
fn solarmodule_versperren_punkt_und_weg() {
    let mut p = plan();
    crate::solar::tests::anlage(&mut p);
    let e = p.solar_stand().felder[0].plaetze[0].ecken;
    let m = (e[0] + e[2]) * 0.5;
    p.dachsicherheit_setzen(&[punkt("a", "sattel", m.x, m.y), weg("w", "sattel", 0.6, &[(m.x, 4.2), (m.x, 8.4)])]).unwrap();
    let a = p.dachsicherheit_stand();
    let d = a.dach("sattel").unwrap();
    let t = texte(d, Stufe::Mangel);
    assert!(t.iter().any(|t| t.contains("liegt unter einem Modul von Feld a")), "{t:?}");
    // Zwei Reihen mit 2 cm Fuge zählen als eine Unterbrechung.
    assert_eq!(d.wege[0].unterbrechungen.len(), 1);
    near(d.wege[0].unterbrechungen[0].laenge, 3.42, 1e-6);
    assert_eq!(d.wege[0].unterbrechungen[0].grund, "Solarmodule Feld a");
}

/// Lesefunktion für Solaranlage und Gründach.
#[test]
fn belegte_flaechen_je_dach() {
    let v = Vorgabe { dach: "sattel".into(), freiraum: wert(0.5), ..Default::default() };
    let b = setzen(&buch(satteldach()), &[punkt("a", "sattel", 5., 6.), weg("w", "sattel", 0.6, &[(1., 7.), (9., 7.)])]);
    let f = belegte_flaechen(&b, "sattel");
    assert_eq!(f.len(), 2);
    assert!(f[0].ring.is_empty() && f[0].ort == Some(pt(5., 6.)), "Ohne Freiraum bleibt nur die Lage");
    assert_eq!((f[1].teil, f[1].kante), (0, 2));
    near(crate::baukoerper::dach::signed(&f[1].ring).abs(), 8. * 0.48, 1e-9);
    let f = belegte_flaechen(&setzen(&b, &[Vorgang::Grenzwerte { grenzwerte: v }]), "sattel");
    // Das Vieleck umschließt den Kreis: 24·0,25·tan(π/24) mal Kosinus 0,8.
    let soll = 24. * 0.25 * (std::f64::consts::PI / 24.).tan() * 0.8;
    near(crate::baukoerper::dach::signed(&f[0].ring).abs(), soll, 1e-9);
    assert!(belegte_flaechen(&b, "fehlt").is_empty());
}

/// Wechselt die Nummer der Traufkante, folgt das Bauteil seiner Lage.
#[test]
fn bauteile_folgen_der_neuen_dachflaeche() {
    let alt = setzen(&buch(satteldach()), &[punkt("a", "sattel", 5., 6.), punkt("n", "sattel", 5., 2.)]);
    assert!(matches!(alt.dachsicherheit.bauteile[0].lage, Lage::Anschlagpunkt { ort } if ort.kante == 2));
    let mut neu = alt.clone();
    let t = &mut dach_mut(&mut neu).teile[0];
    t.ring.rotate_left(2);
    t.kanten.rotate_left(2);
    let text = nachfuehren(&Doc::default(), &alt, &mut neu);
    assert!(text.contains("2 Bauteile der neuen Dachfläche zugeordnet"), "{text}");
    let kante = |b: &Book, i: usize| match b.dachsicherheit.bauteile[i].lage {
        Lage::Anschlagpunkt { ort } => ort.kante,
        _ => panic!(),
    };
    assert_eq!((kante(&neu, 0), kante(&neu, 1)), (0, 2));
    assert_eq!(neu.dachsicherheit.revision, alt.dachsicherheit.revision + 1);
    // Ohne Änderung am Dach bleibt alles gleich.
    let mut gleich = alt.clone();
    assert!(nachfuehren(&Doc::default(), &alt, &mut gleich).is_empty() && gleich == alt);
}

#[test]
fn alte_projekte_und_json() {
    let leer = buch(satteldach());
    let text = serde_json::to_string(&leer).unwrap();
    assert!(!text.contains("dachsicherheit"), "Ohne Angaben bleibt die Datei gleich");
    assert_eq!(serde_json::from_str::<Book>(&text).unwrap(), leer);
    let voll = setzen(
        &leer,
        &[
            grenzwerte("sattel", 2., 4.),
            punkt("a", "sattel", 3., 6.),
            punkt("b", "sattel", 7., 6.),
            teil("s", "sattel", Lage::Seilsystem { punkte: vec!["a".into(), "b".into()] }),
            weg("w", "sattel", 0.6, &[(1., 5.), (9., 5.)]),
        ],
    );
    let text = serde_json::to_string(&voll).unwrap();
    assert_eq!(serde_json::from_str::<Book>(&text).unwrap(), voll);
    for v in [
        grenzwerte("sattel", 2., 4.),
        gelaender("g", 1., &[(pt(0., 0.), pt(1., 0.))]),
        teil("f", "sattel", Lage::Schneefang { von: ort(0., 8.), bis: ort(1., 8.) }),
        Vorgang::Entfernen { id: "a".into() },
        Vorgang::PunkteVorschlagen { id: "v".into(), dach: "sattel".into(), teil: 0, kante: 2 },
    ] {
        let t = serde_json::to_string(&v).unwrap();
        assert_eq!(Vorgang::aus_json(&t).unwrap(), v);
    }
    assert!(Vorgang::aus_json(r#"{"vorgang":"entfernen","id":"a","mehr":1}"#).is_err());
}

/// Jede Änderung ist ein Schritt. Eine Dachänderung führt die Bauteile nach
/// und meldet neue Mängel, Strg+Z stellt beides wieder her.
#[test]
fn im_projekt_mit_ruecknahme_mengen_3d_und_schnitt() {
    let mut p = plan();
    dach_setzen(&mut p, satteldach());
    let vorher = p.book.clone();
    p.dachsicherheit_setzen(&[grenzwerte("sattel", 2., 4.)]).unwrap();
    p.history(false);
    assert!(p.book.dachsicherheit == vorher.dachsicherheit);
    p.history(true);
    p.dachsicherheit_setzen(&[punkt("a", "sattel", 5., 6.), weg("w", "sattel", 0.6, &[(1., 5.6), (9., 5.6)])]).unwrap();
    let voll = p.book.clone();
    let text = p.dach_setzen(Aenderung::Gaube { dach: "sattel".into(), gaube: gaube() }).unwrap();
    assert!(text.contains("Dachsicherheit prüfen: Teil a liegt auf der Schleppgaube"), "{text}");
    p.history(false);
    assert!(p.book.dachsicherheit == voll.dachsicherheit);

    // Eine veraltete Vorschau wird nicht übernommen.
    let w = p.dachsicherheit_pruefen(&[Vorgang::Entfernen { id: "w".into() }]).unwrap();
    assert!(p.book.dachsicherheit == voll.dachsicherheit, "Die Prüfung ändert nichts");
    p.dach_setzen(Aenderung::Traufe { dach: "sattel".into(), hoehe: 3.2 }).unwrap();
    assert!(p.dachsicherheit_uebernehmen(w).unwrap_err().contains("inzwischen geändert"));
    p.history(false);

    // Mit dem Dach gehen seine Bauteile und Grenzwerte, zurück kommen beide.
    let text = p.dach_setzen(Aenderung::Loeschen { dach: "sattel".into() }).unwrap();
    assert!(text.contains("2 Bauteile der Dachsicherheit mit entfernt"), "{text}");
    assert!(p.book.dachsicherheit.bauteile.is_empty() && p.book.dachsicherheit.vorgaben.is_empty());
    p.history(false);
    assert!(p.book.dachsicherheit == voll.dachsicherheit);

    for lang in 0..4 {
        p.book.meta.lang = lang;
        let t = tabelle(&p.doc, &p.book, &p.book.meta).unwrap();
        assert_eq!(t.rows.len(), 2);
        assert!(t.rows.iter().all(|r| r.len() == t.columns.len()));
        assert_eq!(t.rows[1][4], if lang == 2 { "8.00" } else { "8,00" });
        assert_eq!(t.rows[1][6], if lang == 2 { "4.80" } else { "4,80" });
    }
    assert!(tabelle(&p.doc, &vorher, &vorher.meta).is_none());

    // 3D: alles liegt auf der Dachhaut 3 + 0,75·(8 − y), höchstens 0,35 m hoch.
    // Punkt mit Platte und Pfosten, Weg als ein Quader je Dachfläche.
    let mut n = 0;
    flaechen(&p.book, 0., |tri, _| {
        n += 1;
        for (q, z) in tri {
            let haut = 3. + 0.75 * (8. - q.y) + crate::baukoerper::dach::wand::hoehe_von(&p.book, 0);
            assert!(z >= haut - 0.15 && z <= haut + 0.47, "{z} bei {haut}");
        }
    });
    assert_eq!(n, 3 * 12);
    assert_eq!(daecher(&p.book).len(), 1);

    // Querschnitt durch den Punkt bei x = 5: Weg von 5,36 bis 5,84.
    let z = schnitt(&p.book, pt(5., 0.), pt(5., 8.));
    assert_eq!(z.len(), 2, "{z:?}");
    let grund = crate::baukoerper::dach::wand::hoehe_von(&p.book, 0);
    let Schnittzeichen::Punkt { x, z: hoehe } = z[0] else { panic!("{z:?}") };
    near(x, 6., 1e-9);
    near(hoehe[0], grund + 4.5, 1e-9);
    let Schnittzeichen::Belag { x, z: hoehe, .. } = z[1] else { panic!("{z:?}") };
    near(x[0], 5.36, 1e-9);
    near(x[1], 5.84, 1e-9);
    near(hoehe[0], grund + 4.98, 1e-9);
    near(hoechster_punkt(&z).unwrap(), grund + 5.03, 1e-9);
}

/// Wartungsweg für Tests anderer Fachteile.
pub(crate) fn weg_in(b: &Book, dach: &str, breite: f64, punkte: &[(f64, f64)]) -> Book {
    setzen(b, &[weg("weg", dach, breite, punkte)])
}

/// BIM-24: Ein Dachfenster 0,78 × 1,12 m bei (2 | 6) stört Punkt und Weg.
#[test]
fn dachfenster_versperrt_punkt_und_weg() {
    let liste = [punkt("a", "sattel", 2., 6.), weg("w", "sattel", 0.6, &[(1., 6.), (9., 6.)])];
    let frei = setzen(&buch(satteldach()), &liste);
    assert!(stand(&frei).wege[0].unterbrechungen.is_empty());
    let b = crate::dacheinbau::tests::dachfenster_in(&frei, 2., 6.);
    let d = stand(&b);
    assert!(texte(&d, Stufe::Mangel).contains(&"Teil a liegt auf Dachfenster a."), "{:?}", d.befunde);
    assert!(!d.punkte[0].gueltig);
    let u = &d.wege[0].unterbrechungen;
    assert_eq!((u.len(), u[0].grund.as_str()), (1, "Dachfenster a"));
    near(u[0].laenge, 0.78, 1e-9);
    // Ein Weg neben dem Fenster bleibt frei: Rand bei 4,9 + 0,24 m, das
    // Fenster beginnt bei 5,44 m.
    let b = setzen(&b, &[weg("w", "sattel", 0.6, &[(1., 4.9), (9., 4.9)])]);
    assert!(stand(&b).wege[0].unterbrechungen.is_empty());
}
