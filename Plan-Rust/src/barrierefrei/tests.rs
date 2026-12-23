//! BAA-01 · Abnahmefälle für Geometrie und Rechnung. Alle Beispiele sind
//! synthetisch.
//!
//! Referenz: Wand 1 auf y = 0 von x = 0 bis 5 m, 20 cm dick. Tür 2 von
//! x = 2 bis 3 m, Band bei (2; 0), öffnet nach +y. Die Bewegungsfläche mit
//! 1,50 × 1,50 m liegt vor der Tür auf der Plusseite an der Wandfläche, also
//! x von 1,75 bis 3,25 m und y von 0,10 bis 1,60 m. Das Maß ist ein Testwert
//! und keine Anforderung.
use super::geometrie::{auswerten, Art, Hindernis, Koerper, Kontakt, Teil, Treffer};
use super::rechnung::{modell, schritt, OHNE_QUELLE, VERFAHREN};
use super::*;
use crate::detail::Book;
use crate::kern::{Doc, Item, Kind};
use crate::rechnung::{reproduziere, Rechenstand};

pub(super) const WAND: u32 = 1;
pub(super) const TUER: u32 = 2;

pub(super) fn nah(a: f64, b: f64, tol: f64) {
    assert!((a - b).abs() <= tol, "{a} statt {b}, zulässig {tol}");
}
fn wand(id: u32, a: Pt, b: Pt) -> Item {
    Item {
        id,
        kind: Kind::Wall,
        a,
        b,
        thick: 0.2,
        height: 2.6,
        ..Item::default()
    }
}
pub(super) fn tuer(back_swing: bool) -> Item {
    Item {
        id: TUER,
        kind: Kind::Door,
        a: Pt::new(2., 0.),
        b: Pt::new(3., 0.),
        thick: 0.08,
        height: 2.1,
        sill: 0.,
        host: WAND,
        back_swing,
    }
}
pub(super) fn doc(back_swing: bool) -> Doc {
    Doc {
        items: vec![
            wand(WAND, Pt::new(0., 0.), Pt::new(5., 0.)),
            tuer(back_swing),
        ],
    }
}
pub(super) const QUADRAT: Form = Form::Rechteck {
    breite: 1.5,
    tiefe: 1.5,
};
fn angaben(form: Form, bezug: Bezug) -> Angaben {
    Angaben {
        name: String::new(),
        form,
        bezug,
        drehung: 0.,
        quelle: Quelle {
            beleg: "Testvorgabe Blatt 1".into(),
            stand: "Fassung A".into(),
        },
    }
}
fn auf_seite(form: Form, seite: Wandseite) -> Angaben {
    angaben(
        form,
        Bezug::Tuer {
            tuer: TUER,
            seite,
            quer: 0.,
            vor: 0.,
        },
    )
}
pub(super) fn an_der_tuer(form: Form) -> Angaben {
    auf_seite(form, Wandseite::Plus)
}
pub(super) fn frei(form: Form, x: f64, y: f64) -> Angaben {
    angaben(
        form,
        Bezug::Frei {
            mitte: Pt::new(x, y),
        },
    )
}
pub(super) fn mit(doc: &Doc, mut book: Book, liste: &[Angaben]) -> Book {
    for a in liste {
        let auftrag = Auftrag::Anlegen {
            ebene: 0,
            angaben: a.clone(),
        };
        book.barrierefrei = auftrag.anwenden(doc, &book).unwrap().0;
    }
    book
}
pub(super) fn rechnen(doc: &Doc, book: &Book) -> Rechenstand {
    let mut s = Rechenstand::default();
    let (faelle, _) = umgebung::faelle(doc, book);
    s.uebernehme(modell(&faelle, umgebung::plan_beleg(book)))
        .unwrap();
    s.rechne(VERFAHREN).unwrap();
    s
}
pub(super) fn wert(s: &Rechenstand, id: u32, name: &str) -> f64 {
    s.wert(&format!("{}.{name}", schritt(id)))
        .unwrap_or_else(|| panic!("{name} fehlt: {:?}", s.zustand(&schritt(id))))
}
fn zwischen(s: &Rechenstand, id: u32, name: &str) -> f64 {
    let lauf = s.ergebnisse[&schritt(id)].gueltig().unwrap();
    lauf.zwischenwerte[name].0
}
fn treffer(doc: &Doc, book: &Book, a: &Angaben, art: Art) -> Treffer {
    let (_, e) = auftrag::probe(doc, book, 0, a).unwrap();
    e.treffer
        .into_iter()
        .find(|t| t.art == art)
        .expect("Hindernis in der Nähe")
}

/// Unabhängige Gegenrechnung: Fläche aus dünnen waagrechten Streifen. Je
/// Streifen zählt die gemeinsame Breite zweier Intervalle in x. Sie nutzt
/// weder die Vielecke noch die Flächenverschneidung des Rechenkerns.
fn streifen(
    y: [f64; 2],
    a: impl Fn(f64) -> Option<[f64; 2]>,
    b: impl Fn(f64) -> Option<[f64; 2]>,
) -> f64 {
    let n = 200_000;
    let h = (y[1] - y[0]) / n as f64;
    let mut summe = 0.;
    for i in 0..n {
        let y = y[0] + (i as f64 + 0.5) * h;
        if let (Some(a), Some(b)) = (a(y), b(y)) {
            summe += (a[1].min(b[1]) - a[0].max(b[0])).max(0.) * h;
        }
    }
    summe
}
/// Viertelkreis der Tür in Öffnungsrichtung +y als Intervall in x.
fn viertel(y: f64) -> Option<[f64; 2]> {
    if (0.0..=1.0).contains(&y) {
        Some([2., 2. + (1. - y * y).sqrt()])
    } else {
        None
    }
}

/// Abnahme: Türflügel in beiden Öffnungsrichtungen, Bewegungsfläche unverändert.
#[test]
fn tuerfluegel_in_beiden_oeffnungsrichtungen() {
    // Von Hand: ∫ √(1 − y²) dy von 0,1 bis 1 = π/4 − (0,1·√0,99 + asin 0,1)/2
    let hand = std::f64::consts::FRAC_PI_4 - (0.1 * 0.99_f64.sqrt() + 0.1_f64.asin()) / 2.;
    nah(hand, 0.685565, 1e-6);
    let gegen = streifen([0.1, 1.6], viertel, |_| Some([1.75, 3.25]));
    nah(gegen, hand, 1e-6);

    let nach_plus = doc(false);
    let a = an_der_tuer(QUADRAT);
    let b = mit(&nach_plus, Book::default(), &[a.clone()]);
    let s = rechnen(&nach_plus, &b);
    let fehler = zwischen(&s, 1, "bogenfehler");
    assert!(fehler > 0. && fehler < 1e-4, "Bogenfehler {fehler}");
    let ist = wert(&s, 1, "tuer");
    nah(ist, hand, fehler + 1e-6);
    assert!(ist <= hand + 1e-6, "Einbeschriebener Bogen, nie zu groß");
    nah(wert(&s, 1, "ueberschneidung"), ist, 1e-9);
    nah(wert(&s, 1, "flaeche"), 2.25, 1e-12);
    nah(wert(&s, 1, "frei"), 2.25 - ist, 1e-9);
    nah(wert(&s, 1, "betroffen"), 1., 0.);
    // Verortung: der Schwerpunkt liegt im überstrichenen Bereich.
    let t = treffer(&nach_plus, &b, &a, Art::Tuer);
    assert_eq!((t.id.as_str(), t.kontakt), ("2", Kontakt::Ueberschneidung));
    assert!(t.ort.x > 2. && t.ort.y > 0.1 && t.ort.dist(Pt::new(2., 0.)) < 1.);
    nah(zwischen(&s, 1, "tuer/2/ort_x"), t.ort.x, 1e-9);

    // Andere Öffnungsrichtung: gleiche Lage, keine Überschneidung.
    let nach_minus = doc(true);
    for d in [&nach_plus, &nach_minus] {
        let k = lage::koerper(d, &b, 0, &a).unwrap();
        nah(k.mitte.dist(Pt::new(2.5, 0.85)), 0., 1e-9);
    }
    let s = rechnen(&nach_minus, &b);
    nah(wert(&s, 1, "tuer"), 0., 0.);
    nah(wert(&s, 1, "ueberschneidung"), 0., 0.);
    nah(zwischen(&s, 1, "tuer/2/abstand"), 0.1, 1e-6);
    // Spiegelbild: Auf der Minusseite trifft diese Richtung mit gleicher Fläche.
    let t = treffer(
        &nach_minus,
        &b,
        &auf_seite(QUADRAT, Wandseite::Minus),
        Art::Tuer,
    );
    nah(t.flaeche, ist, 1e-6);
    assert!(t.ort.y < -0.1);
}

/// Grenzfall: Die Fläche liegt an der Wand an, überschneidet sie aber nicht.
#[test]
fn beruehrung_ohne_ueberschneidung() {
    let d = doc(true);
    let b = Book::default();
    let t = treffer(&d, &b, &an_der_tuer(QUADRAT), Art::Wand);
    assert_eq!(t.kontakt, Kontakt::Beruehrung);
    assert!(t.flaeche == 0. && t.gebiet.is_empty() && t.abstand <= 1e-6);
    nah(t.ort.y, 0.1, 1e-6);

    // Kreis mit Ø 1 m tangiert die Wandfläche in einem Punkt.
    let kreis = Form::Kreis { durchmesser: 1. };
    let t = treffer(&d, &b, &frei(kreis, 1., 0.6), Art::Wand);
    assert_eq!(t.kontakt, Kontakt::Beruehrung);
    nah(t.ort.dist(Pt::new(1., 0.1)), 0., 1e-3);
    // 1 mm weiter weg ist getrennt, der Abstand stimmt.
    let t = treffer(&d, &b, &frei(kreis, 1., 0.601), Art::Wand);
    assert_eq!(t.kontakt, Kontakt::Getrennt);
    nah(t.abstand, 0.001, 1e-6);
    // 1 cm in der Wand: Kreisabschnitt r² acos((r−h)/r) − (r−h) √(2rh−h²).
    let t = treffer(&d, &b, &frei(kreis, 1., 0.59), Art::Wand);
    assert_eq!(t.kontakt, Kontakt::Ueberschneidung);
    let (r, h) = (0.5_f64, 0.01_f64);
    let hand = r * r * ((r - h) / r).acos() - (r - h) * (2. * r * h - h * h).sqrt();
    nah(t.flaeche, hand, 1e-5);
    assert!(t.flaeche <= hand + 1e-6);
}

/// Zwei Bögen: Kreis vor der Tür gegen den Viertelkreis des Flügels.
#[test]
fn kreis_gegen_tuerfluegel() {
    let d = doc(false);
    let a = an_der_tuer(Form::Kreis { durchmesser: 1.5 });
    let b = mit(&d, Book::default(), &[a]);
    let s = rechnen(&d, &b);
    let gegen = streifen([0.1, 1.6], viertel, |y| {
        let q = 0.75_f64.powi(2) - (y - 0.85).powi(2);
        (q > 0.).then(|| [2.5 - q.sqrt(), 2.5 + q.sqrt()])
    });
    let ist = wert(&s, 1, "tuer");
    nah(ist, gegen, zwischen(&s, 1, "bogenfehler") + 1e-5);
    assert!(ist > 0.4 && ist < 0.685565);
    // π · 0,75²
    nah(wert(&s, 1, "flaeche"), 1.7671458676, 1e-9);
}

#[test]
fn waende_ecke_und_tueroeffnung() {
    let mut d = doc(false);
    d.items.push(wand(3, Pt::new(0., 0.), Pt::new(0., 4.)));
    let b = Book::default();
    let in_wand = |x: f64, y: f64, k: f64| -> f64 {
        let form = Form::Rechteck {
            breite: k,
            tiefe: k,
        };
        let (_, e) = auftrag::probe(&d, &b, 0, &frei(form, x, y)).unwrap();
        e.je_art[&Art::Wand]
    };
    // 10 cm tief auf 1 m Breite in der Wand.
    nah(in_wand(1.4, 0.5, 1.), 0.1, 1e-6);
    // In der Türöffnung steht keine Wand.
    nah(in_wand(2.5, 0., 0.5), 0., 0.);
    // Außenecke: 0,3 · 0,2 + 0,2 · 0,3 − 0,2 · 0,2 m², keine Fläche doppelt.
    nah(in_wand(0., 0., 0.4), 0.08, 1e-6);
}

/// Was sich zwei Hindernisse teilen, zählt in der Summe einmal.
#[test]
fn summe_ohne_doppelzaehlung() {
    let rechteck = |id: &str, art: Art, x: f64| Hindernis {
        art,
        id: id.into(),
        teile: vec![Teil::Polygon(vec![
            Pt::new(x, 0.),
            Pt::new(x + 0.4, 0.),
            Pt::new(x + 0.4, 0.5),
            Pt::new(x, 0.5),
        ])],
    };
    let k = Koerper {
        mitte: Pt::new(0.5, 0.5),
        winkel: 0.,
        form: Form::Rechteck {
            breite: 1.,
            tiefe: 1.,
        },
    };
    let e = auswerten(
        &k,
        &[
            rechteck("a", Art::Moebel, 0.1),
            rechteck("b", Art::Moebel, 0.3),
            rechteck("c", Art::Stuetze, 0.3),
        ],
    );
    assert_eq!(e.betroffen(), 3);
    nah(e.treffer.iter().map(|t| t.flaeche).sum::<f64>(), 0.6, 1e-6);
    nah(e.je_art[&Art::Moebel], 0.3, 1e-6);
    nah(e.je_art[&Art::Stuetze], 0.2, 1e-6);
    nah(e.gesamt, 0.3, 1e-6);
    nah(e.treffer[0].ort.dist(Pt::new(0.3, 0.25)), 0., 1e-6);
    // Um 90° gedreht bleibt das Quadrat gleich, um 45° nicht.
    let gedreht = |winkel: f64| {
        let k = Koerper { winkel, ..k };
        auswerten(&k, &[rechteck("a", Art::Moebel, 0.1)]).gesamt
    };
    nah(gedreht(90.), 0.2, 1e-6);
    assert!(gedreht(45.) < 0.19);
}

fn wc() -> crate::moebel::Piece {
    serde_json::from_value(serde_json::json!({
        "id": "wc-1", "level": Book::default().identity.part("storey", 0),
        "family": "toilet", "finish": "ceramic", "centre": {"x": 1.0, "y": 2.0},
        "angle": 0.0, "size": [0.4, 0.68, 0.46], "automatic": false, "offset": 0.0
    }))
    .unwrap()
}

#[test]
fn sanitaerobjekt_und_stuetze_aus_dem_modell() {
    let d = doc(false);
    let mut b = Book::default();
    b.volumes.furniture.push(wc());
    b.tragwerk.stuetzen.insert(
        4,
        crate::stuetze::Stuetze {
            id: 4,
            ebene: 0,
            fuss: Pt::new(1.6, 2.),
            querschnitt: crate::stuetze::Querschnitt::Rechteck {
                breite: 0.3,
                tiefe: 0.3,
            },
            drehung: 0.,
            unten: crate::stuetze::Kante::GESCHOSS,
            oben: crate::stuetze::Kante::DECKE,
            stoff: "Test".into(),
            typ: "Test".into(),
        },
    );
    let b = mit(&d, b, &[frei(QUADRAT, 1.3, 2.)]);
    let s = rechnen(&d, &b);
    nah(wert(&s, 1, "sanitaer"), 0.4 * 0.68, 1e-6);
    nah(wert(&s, 1, "stuetze"), 0.09, 1e-6);
    nah(wert(&s, 1, "moebel"), 0., 0.);
    nah(wert(&s, 1, "ueberschneidung"), 0.4 * 0.68 + 0.09, 1e-6);

    // Vor dem Objekt anliegend: Vorderkante bei y = 2,34 m.
    let vor = angaben(
        QUADRAT,
        Bezug::Objekt {
            objekt: "wc-1".into(),
            quer: 0.,
            vor: 0.,
        },
    );
    let k = lage::koerper(&d, &b, 0, &vor).unwrap();
    nah(k.mitte.dist(Pt::new(1., 2.34 + 0.75)), 0., 1e-9);
    let t = treffer(&d, &b, &vor, Art::Sanitaer);
    assert_eq!(t.kontakt, Kontakt::Beruehrung);
}

#[test]
fn zweifluegelige_tuer_und_schiebetuer() {
    let mut d = doc(false);
    d.items[1].b = Pt::new(3.76, 0.);
    let mut b = Book::default();
    let sektoren = |b: &Book| -> Vec<Teil> {
        umgebung::hindernisse(&d, b, 0)
            .into_iter()
            .filter(|(h, _)| h.art == Art::Tuer)
            .flat_map(|(h, _)| h.teile)
            .collect()
    };
    assert_eq!(sektoren(&b).len(), 1);
    let zwei = crate::oeffnung::vorlage("tuer_2").unwrap().ausstattung();
    b.oeffnungen.0.insert(TUER, zwei);
    let s = sektoren(&b);
    assert_eq!(s.len(), 2);
    let radius = |t: &Teil| match t {
        Teil::Sektor { band, zu, auf } => {
            nah(band.dist(*zu), band.dist(*auf), 1e-9);
            assert!(auf.y > band.y, "Beide Flügel öffnen nach +y");
            band.dist(*zu)
        }
        Teil::Polygon(_) => panic!("Viertelkreis erwartet"),
    };
    let (r0, r1) = (radius(&s[0]), radius(&s[1]));
    nah(r0, r1, 1e-9);
    assert!(r0 > 0.7 && r0 < 0.88);
    // Eine Schiebetür überstreicht keine Fläche im Raum.
    let schiebe = crate::oeffnung::vorlage("tuer_schiebe")
        .unwrap()
        .ausstattung();
    b.oeffnungen.0.insert(TUER, schiebe);
    assert!(sektoren(&b).is_empty());
}

#[test]
fn mass_ohne_quelle_bleibt_ungeklaert() {
    let d = doc(false);
    let mut ohne = an_der_tuer(QUADRAT);
    ohne.quelle.stand = "  ".into();
    let b = mit(&d, Book::default(), &[ohne, an_der_tuer(QUADRAT)]);
    let s = rechnen(&d, &b);
    let ungeklaert = s.ergebnisse[&schritt(1)].gueltig().unwrap();
    let belegt = s.ergebnisse[&schritt(2)].gueltig().unwrap();
    assert_eq!(ungeklaert.warnungen, vec![OHNE_QUELLE.to_string()]);
    let e = &ungeklaert.eingaben["bf/1/breite"];
    assert!(e.herkunft.objekt.contains("ohne Quelle"));
    assert!(belegt.warnungen.is_empty());
    let e = &belegt.eingaben["bf/2/breite"];
    assert_eq!((e.wert, e.einheit.as_str()), (1.5, "m"));
    assert_eq!(e.herkunft.objekt, "Testvorgabe Blatt 1");
    assert_eq!(e.herkunft.stand, "Fassung A · R1");
    let (_, a) = auftrag::probe(&d, &b, 0, &an_der_tuer(QUADRAT)).unwrap();
    assert!(ansicht::kurzzustand(&Ok(a), false).contains("Maß ohne Quelle"));
}

/// Eine Türänderung macht nur die betroffene Fläche veraltet. Ein Lauf lässt
/// sich aus seinen gespeicherten Eingaben bitgleich wiederholen.
#[test]
fn rechenstand_und_wiederholung() {
    let d = doc(false);
    let liste = [an_der_tuer(QUADRAT), frei(QUADRAT, 20., 20.)];
    let b = mit(&d, Book::default(), &liste);
    let mut s = rechnen(&d, &b);
    let neu = |d: &Doc| modell(&umgebung::faelle(d, &b).0, umgebung::plan_beleg(&b));
    assert!(s.uebernehme(neu(&d)).unwrap().is_empty());
    let betroffen = s.uebernehme(neu(&doc(true))).unwrap();
    assert_eq!(betroffen.into_iter().collect::<Vec<_>>(), vec![schritt(1)]);
    assert_eq!(s.rechne(VERFAHREN).unwrap(), vec![schritt(1)]);
    nah(wert(&s, 1, "tuer"), 0., 0.);
    for id in [1, 2] {
        let lauf = s.ergebnisse[&schritt(id)].gueltig().unwrap();
        assert!(reproduziere(lauf, VERFAHREN).unwrap().is_empty());
    }
}
