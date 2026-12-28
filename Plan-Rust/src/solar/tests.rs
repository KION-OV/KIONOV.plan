//! BIM-22 · Abnahme am Satteldach mit Gaube und am Flachdach mit Attika. Die
//! Sollwerte sind von Hand gerechnet, siehe
//! Plan-Rust/Test/BIM-22/Solaranlage.md. Moduldaten und Abstände sind frei
//! gewählte Prüfwerte.
use super::belegung::reihen;
use super::*;
use crate::app::Plan;
use crate::baukoerper::dach::{
    daecher, Ablauf, Aenderung, Attika, Dach, Form as Dachform, Gaube, Gaubenart, Kante, Teil, FLACH, TYPEN,
};
use crate::detail::Book;
use crate::kern::Pt;
use eframe::egui::Context;

mod agent;
mod bedienung;
mod nachtrag;

fn pt(x: f64, y: f64) -> Pt {
    Pt::new(x, y)
}
fn near(a: f64, b: f64, tol: f64) {
    assert!((a - b).abs() < tol, "{a} != {b}");
}
fn beleg(quelle: &str) -> Beleg {
    Beleg { quelle: quelle.into(), stand: "Prüfung".into() }
}
fn pv() -> Modul {
    Modul {
        id: "pv".into(),
        name: "Probemodul".into(),
        art: Art::Photovoltaik,
        breite: 1000.,
        laenge: 1700.,
        dicke: Some(35.),
        leistung: Some(400.),
        masse: Some(22.),
        apertur: None,
        strom: None,
        beleg: beleg("Synthetisches Datenblatt"),
    }
}
fn kollektor() -> Modul {
    Modul { id: "st".into(), name: "Probekollektor".into(), art: Art::Solarthermie, leistung: None, ..pv() }
}
/// Satteldach 10 × 8 m, Überstand 0,5 m. Die untere Dachfläche gehört zur
/// Kante 2 und fällt im Plan nach unten.
fn satteldach(neigung: f64) -> Dach {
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
        teile: vec![Teil { ring, kanten: vec![t, g, t, g], neigung, profil: None }],
        gauben: Vec::new(),
        ablaeufe: Vec::new(),
        flaechen: Vec::new(),
        waende: false,
        attika: None,
        traufholz: Default::default(),
    }
}
/// 3 : 4 geneigt, der Kosinus ist genau 0,8.
fn steil() -> f64 {
    0.75f64.atan().to_degrees()
}
/// Schleppgaube 2 m breit. Mit der Gaubenneigung 1 : 4 ist die Öffnung
/// waagerecht 1/(0,75 − 0,25) = 2 m tief.
fn gaube(mitte: f64) -> Gaube {
    Gaube {
        id: "gaube".into(),
        art: Gaubenart::Schlepp,
        teil: 0,
        kante: 2,
        mitte,
        abstand: 1.,
        breite: 2.,
        hoehe: 1.,
        neigung: 0.25f64.atan().to_degrees(),
    }
}
/// Flachdach 12 × 8 m mit Attika, innen 11,28 × 7,28 m. Es steigt im Plan
/// nach unten mit 2 %.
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
        ..satteldach(FLACH)
    }
}
fn buch(mut d: Dach) -> Book {
    let mut b = Book::default();
    d.level = b.identity.part("storey", 0);
    b.volumes.fit.get_or_insert_with(Default::default).daecher.push(d);
    b.solar.module = vec![pv(), kollektor()];
    b
}
fn dach_mut(b: &mut Book) -> &mut Dach {
    &mut b.volumes.fit.as_mut().unwrap().daecher[0]
}
fn angabe(format: Format) -> Angabe {
    Angabe {
        dach: "sattel".into(),
        teil: 0,
        kante: 2,
        modul: "pv".into(),
        format,
        fuge: 20.,
        aufstellung: Aufstellung::Dachparallel {},
        abstand: Abstand { rand: 0.3, hindernis: 0.2, beleg: beleg("Synthetische Festlegung") },
        brandschutz: None,
        unterbau: None,
    }
}
fn flach_angabe(ausrichtung: f64) -> Angabe {
    Angabe {
        dach: "flach".into(),
        kante: 0,
        aufstellung: Aufstellung::Aufgestaendert { neigung: 15., ausrichtung, sonnenhoehe: 20. },
        abstand: Abstand { rand: 0.5, ..angabe(Format::Quer).abstand },
        ..angabe(Format::Quer)
    }
}
fn feld(id: &str, angabe: Angabe) -> Vorgang {
    Vorgang::Feld { id: id.into(), name: format!("Feld {id}"), angabe }
}
fn setzen(b: &Book, v: &Vorgang) -> Book {
    v.anwenden(b).unwrap().0
}
fn stand(b: &Book, id: &str) -> Feldstand {
    auswerten(b).felder.into_iter().find(|f| f.id == id).unwrap()
}
fn mit_gaube(mitte: f64) -> Book {
    let mut d = satteldach(steil());
    d.gauben.push(gaube(mitte));
    buch(d)
}
/// Satteldach mit Gaube und zwölf Modulen in einem Projekt. Auch für den Test
/// der 3D-Ansicht.
pub(crate) fn anlage(p: &mut Plan) {
    let mut d = satteldach(steil());
    d.level = p.book.identity.part("storey", 0);
    p.dach_setzen(Aenderung::Neu(d)).unwrap();
    p.dach_setzen(Aenderung::Gaube { dach: "sattel".into(), gaube: gaube(5.) }).unwrap();
    p.solar_setzen(&[Vorgang::Modul { modul: pv() }, feld("a", angabe(Format::Hoch))]).unwrap();
}
fn plan() -> Box<Plan> {
    let mut p = Box::new(Plan::new(&Context::default()));
    p.replace(crate::beispiel::haus(), "BIM-22");
    p
}

/// Dachfläche 11 × 5,625 m, nach Abzug des Rands 10,4 × 5,025 m.
#[test]
fn satteldach_ohne_gaube() {
    let b = buch(satteldach(steil()));
    // 10 Spalten zu 1,02 m und 2 Reihen zu 1,72 m.
    let f = stand(&setzen(&b, &feld("a", angabe(Format::Hoch))), "a");
    assert_eq!((f.anzahl, f.ungueltig()), (20, 0));
    near(f.modulflaeche, 34., 1e-9);
    near(f.neigung, steil(), 1e-9);
    near(f.seiten[0].plan, 180., 1e-9);
    assert!(f.seiten[0].azimut.is_none() && f.reihen.is_none());
    // Quer: 6 Spalten zu 1,72 m und 4 Reihen zu 1,02 m.
    let f = stand(&setzen(&b, &feld("a", angabe(Format::Quer))), "a");
    assert_eq!(f.anzahl, 24);
}

#[test]
fn satteldach_mit_gaube_von_hand_gerechnet() {
    let b = setzen(&mit_gaube(5.), &feld("a", angabe(Format::Hoch)));
    let f = stand(&b, "a");
    // Links und rechts der Gaube je 3 Spalten mit 2 Reihen.
    assert_eq!((f.anzahl, f.ungueltig()), (12, 0));
    near(f.modulflaeche, 20.4, 1e-9);
    near(f.belegt, 20.4, 1e-9);
    near(f.leistung.unwrap(), 4.8, 1e-9);
    near(f.last_module.unwrap(), 12. * 22. * 9.81 / 1000., 1e-12);
    near(f.last_module.unwrap() / f.belegt, 0.12695, 1e-5);
    // Ohne belegte Unterkonstruktion gibt es keine Gesamtlast.
    assert!(f.last_unterbau.is_none() && f.last().is_none());
    assert!(f.offen.iter().any(|t| t.contains("Unterkonstruktion")));
    assert!(f.offen.iter().any(|t| t.contains("Brandschutzabstand")));
}

/// Zweiter Rechenweg: Punkte in jedem Modul gegen Rand und Gaube, ohne die
/// Geometrie des Programms.
#[test]
fn kein_modul_ragt_in_sperrflaechen_oder_ueber_den_rand() {
    for (mitte, format) in [(5., Format::Hoch), (5., Format::Quer), (2., Format::Hoch), (7.3, Format::Quer)] {
        let f = stand(&setzen(&mit_gaube(mitte), &feld("a", angabe(format))), "a");
        assert!(f.anzahl > 0);
        for p in &f.plaetze {
            let e = p.ecken;
            for (i, j) in (0..=20).flat_map(|i| (0..=20).map(move |j| (i as f64 / 20., j as f64 / 20.))) {
                let q = e[0] + (e[1] - e[0]) * i + (e[3] - e[0]) * j;
                // Länge in der Dachfläche ist waagerechte Länge durch 0,8.
                assert!(q.x >= -0.2 - 1e-9 && q.x <= 10.2 + 1e-9, "Ortgang {q:?}");
                assert!((8.5 - q.y) / 0.8 >= 0.3 - 1e-9, "Traufe {q:?}");
                assert!((q.y - 4.) / 0.8 >= 0.3 - 1e-9, "First {q:?}");
                // Die Gaube zählt ab der rechten Hausecke.
                let g = 10. - mitte;
                let dx = ((q.x - g).abs() - 1.).max(0.);
                let dy = ((q.y - 6.).abs() - 1.).max(0.) / 0.8;
                assert!(dx.hypot(dy) >= 0.2 - 1e-9, "Gaube {q:?}");
            }
        }
        // Module überdecken sich nicht.
        for (i, a) in f.plaetze.iter().enumerate() {
            for b in &f.plaetze[i + 1..] {
                let gleich = |k: usize| (a.platz[k] as i64 - b.platz[k] as i64).abs();
                assert!(gleich(0) + gleich(1) > 0);
            }
        }
    }
}

#[test]
fn reihenabstand_von_hand_gerechnet() {
    // Modul 1 m, 15° geneigt: h = 0,258819 m, Tiefe 0,965926 m.
    let r = reihen(1., 15., 20., 0.).unwrap();
    near(r.hoehe, 0.258819, 1e-6);
    near(r.tiefe, 0.965926, 1e-6);
    // Waagerecht: 0,965926 + 0,258819 / tan 20° = 1,677025 m.
    near(r.abstand, 1.677025, 1e-6);
    near(r.gasse, 0.711099, 1e-6);
    // Dach steigt oder fällt hinter der Reihe um 2 %.
    near(reihen(1., 15., 20., 0.02).unwrap().abstand, 1.589674, 1e-6);
    near(reihen(1., 15., 20., -0.02).unwrap().abstand, 1.774536, 1e-6);
    // Der Schattenstrahl trifft genau die nächste Vorderkante.
    for (n, s, g) in [(10., 15., 0.02), (30., 18., -0.02), (25., 60., 0.05)] {
        let r = reihen(1.7, n, s, g).unwrap();
        let strahl = r.hoehe - (r.abstand - r.tiefe) * f64::to_radians(s).tan();
        near(strahl, r.abstand * g, 1e-12);
    }
    assert!(reihen(1., 1., 20., 0.05).is_err(), "Modul flacher als das Dach");
    assert!(reihen(1., 15., 1., -0.05).is_err(), "Sonne tiefer als das Dachgefälle");
}

#[test]
fn flachdach_mit_attika_von_hand_gerechnet() {
    let b = buch(flachdach());
    // Blick nach oben im Plan, das Dach steigt hinter den Modulen an.
    // Breite 10,28 m für 5 Spalten zu 1,72 m, Tiefe 6,28 m für 4 Reihen.
    let f = stand(&setzen(&b, &feld("a", flach_angabe(0.))), "a");
    assert_eq!((f.anzahl, f.ungueltig()), (20, 0));
    near(f.reihen.unwrap().abstand, 1.589674, 1e-6);
    near(f.modulflaeche, 34., 1e-9);
    near(f.belegt, 32.841478, 1e-5);
    near(f.neigung, 15., 1e-12);
    near(f.seiten[0].plan, 0., 1e-12);
    for p in &f.plaetze {
        for e in p.ecken {
            assert!(e.x >= 0.86 - 1e-6 && e.x <= 11.14 + 1e-6, "{e:?}");
            assert!(e.y >= 0.86 - 1e-6 && e.y <= 7.14 + 1e-6, "{e:?}");
        }
        // Hinten steht das Modul 0,2588 m höher als vorn.
        near(p.hoehen[3] - p.hoehen[0], 0.258819, 1e-6);
        near(p.hoehen[0], 3. + 0.02 * p.ecken[0].y, 1e-9);
    }
    // Gegenrichtung: das Dach fällt hinter den Modulen, eine Reihe weniger.
    let f = stand(&setzen(&b, &feld("a", flach_angabe(180.))), "a");
    assert_eq!(f.anzahl, 15);
    near(f.reihen.unwrap().abstand, 1.774536, 1e-6);
    // Schräg zum Gebäude bleibt jede Ecke innerhalb des Randabstands.
    let f = stand(&setzen(&b, &feld("a", flach_angabe(200.))), "a");
    assert!(f.anzahl > 0 && f.ungueltig() == 0);
    for e in f.plaetze.iter().flat_map(|p| p.ecken) {
        assert!(e.x >= 0.86 - 1e-6 && e.x <= 11.14 + 1e-6 && e.y >= 0.86 - 1e-6 && e.y <= 7.14 + 1e-6, "{e:?}");
    }
}

#[test]
fn aufstellung_passt_zur_dachneigung() {
    let sattel = buch(satteldach(steil()));
    let falsch = Angabe { aufstellung: flach_angabe(0.).aufstellung, ..angabe(Format::Hoch) };
    let e = feld("a", falsch).anwenden(&sattel).unwrap_err();
    assert!(e.contains("liegen Module parallel"), "{e}");
    let falsch = Angabe { aufstellung: Aufstellung::Dachparallel {}, ..flach_angabe(0.) };
    let e = feld("a", falsch).anwenden(&buch(flachdach())).unwrap_err();
    assert!(e.contains("aufgeständert"), "{e}");
}

#[test]
fn verschobene_gaube_und_flachere_neigung_melden_ungueltige_module() {
    let mut b = setzen(&mit_gaube(5.), &feld("a", angabe(Format::Hoch)));
    // Drei der sechs Spalten liegen nun an der Gaube, je mit zwei Reihen.
    dach_mut(&mut b).gauben[0].mitte = 2.;
    let f = stand(&b, "a");
    assert_eq!((f.anzahl, f.ungueltig()), (6, 6));
    near(f.modulflaeche, 10.2, 1e-9);
    assert!(f.meldung().unwrap().contains("Schleppgaube"), "{:?}", f.meldung());
    // Bereinigen behält die übrigen, neu belegen füllt die Fläche.
    let nur = Vorgang::Bereinigen { id: "a".into() };
    let rest = stand(&setzen(&b, &nur), "a");
    assert_eq!((rest.anzahl, rest.ungueltig()), (6, 0));
    let voll = stand(&setzen(&b, &Vorgang::Belegen { id: "a".into() }), "a");
    assert!(voll.anzahl > 6 && voll.ungueltig() == 0);

    // Flacher wird die Dachfläche kürzer: 4/cos 15° = 4,141 m bis zum First.
    // Die obere Reihe endet bei 3,898 m, frei wären 3,841 m.
    let mut b = setzen(&buch(satteldach(steil())), &feld("a", angabe(Format::Hoch)));
    dach_mut(&mut b).teile[0].neigung = 15.;
    let f = stand(&b, "a");
    assert_eq!((f.anzahl, f.ungueltig()), (10, 10));
    assert_eq!(f.gruende(), vec![("näher als 0,30 m an First".to_owned(), 10)]);
    // Unter 5° gilt die dachparallele Belegung nicht mehr.
    dach_mut(&mut b).teile[0].neigung = 3.;
    let f = stand(&b, "a");
    assert!(f.fehler.is_some() && f.anzahl == 0);
    // Ohne Dach bleibt das Feld erkennbar stehen.
    b.volumes.fit = None;
    b.solar.pruefe().unwrap();
    assert_eq!(stand(&b, "a").fehler.as_deref(), Some("Das Dach fehlt."));
}

/// BIM-23: Module weichen der Lichtkuppel aus und stehen auf der Begrünung.
#[test]
fn begruenung_unter_den_modulen() {
    use crate::gruendach::{self, Durchdringung, Gruendach, Schichten};
    use crate::trinkwasser::block::{Block, Stufe};
    let gruen = |dach: &str, ort: Pt| Gruendach {
        felder: vec![gruendach::Feld {
            id: "gruen".into(),
            name: "Begrünung".into(),
            art: gruendach::Art::Extensiv,
            umriss: Vec::new(),
            schichten: Schichten { substrat: 100., draen: 25., schutz: 5., ..Default::default() },
            schwellen: None,
            angaben: Block::default(),
        }],
        durchdringungen: vec![Durchdringung { id: "kuppel".into(), name: "Lichtkuppel".into(), ort, breite: 1., tiefe: 1. }],
        ..Gruendach::neu(dach)
    };
    let mit = |b: &Book, g: Gruendach| {
        let mut b = b.clone();
        b.volumes.fit.as_mut().unwrap().gruendaecher = vec![g];
        b
    };
    let leer = setzen(&buch(flachdach()), &feld("a", flach_angabe(0.)));
    let ohne = stand(&leer, "a");
    assert_eq!(ohne.anzahl, 20);
    // Neu verlegt bleibt die Kuppel frei, 0,2 m Abstand nach Eingabe.
    let b = setzen(&mit(&buch(flachdach()), gruen("flach", pt(6., 3.))), &feld("a", flach_angabe(0.)));
    let f = stand(&b, "a");
    assert!(f.anzahl > 0 && f.anzahl < 20 && f.ungueltig() == 0);
    for p in &f.plaetze {
        let (x, y) = (p.ecken.map(|e| e.x), p.ecken.map(|e| e.y));
        let ab = |v: [f64; 4], u: f64, o: f64| {
            let (lo, hi) = (v.iter().copied().fold(f64::MAX, f64::min), v.iter().copied().fold(f64::MIN, f64::max));
            (lo - o).max(u - hi).max(0.)
        };
        assert!(ab(x, 5.5, 6.5).hypot(ab(y, 2.5, 3.5)) >= 0.2 - 1e-6);
    }
    // Eine nachträgliche Kuppel macht vorhandene Module ungültig.
    let spaet = mit(&leer, gruen("flach", pt(6., 3.)));
    let f = stand(&spaet, "a");
    assert!(f.ungueltig() > 0 && f.plaetze.iter().any(|p| p.grund.as_deref() == Some("liegt auf Lichtkuppel")));
    assert!(pruefhinweis(&leer, &spaet).contains("Solaranlage prüfen"));
    // 130 mm Aufbau bei 2 % Gefälle.
    near(f.plaetze[0].hoehen[0] - ohne.plaetze[0].hoehen[0], 0.13 * 1.000_199_98, 1e-9);
    let e = gruendach::auswerten(&b, gruendach::finden(&b, "flach").unwrap()).unwrap();
    let meldet = |e: &gruendach::Ergebnis, s: Stufe, t: &str| e.meldungen.iter().any(|m| m.stufe == s && m.text.contains(t));
    assert!(meldet(&e, Stufe::Hinweis, "Module stehen auf") && meldet(&e, Stufe::Hinweis, "Ihre Eigenlast ist hier nicht enthalten"), "{:?}", e.meldungen);
    // Dachparallele Module und Begrünung schließen sich aus.
    let b = mit(&setzen(&buch(satteldach(steil())), &feld("a", angabe(Format::Hoch))), gruen("sattel", pt(5., 6.)));
    let e = gruendach::auswerten(&b, gruendach::finden(&b, "sattel").unwrap()).unwrap();
    assert!(meldet(&e, Stufe::Warnung, "Dort die Begrünung aussparen"), "{:?}", e.meldungen);
}

#[test]
fn ablauf_brandschutz_und_nachbarfeld_bleiben_frei() {
    // In der mittleren Gasse stört ein Ablauf nicht, 1 m daneben schon.
    let mut frei = flachdach();
    frei.ablaeufe.push(Ablauf { id: "gully".into(), name: "Gully".into(), ort: pt(6., 4.), durchmesser: None });
    assert_eq!(stand(&setzen(&buch(frei), &feld("a", flach_angabe(0.))), "a").anzahl, 20);
    let mut d = flachdach();
    d.ablaeufe.push(Ablauf { id: "gully".into(), name: "Gully".into(), ort: pt(6., 3.), durchmesser: None });
    let b = buch(d);
    let f = stand(&setzen(&b, &feld("a", flach_angabe(0.))), "a");
    assert!(f.anzahl < 20 && f.ungueltig() == 0);
    for p in &f.plaetze {
        let (x, y) = (p.ecken.map(|e| e.x), p.ecken.map(|e| e.y));
        let ab = |v: [f64; 4], q: f64| {
            let (lo, hi) = (v.iter().copied().fold(f64::MAX, f64::min), v.iter().copied().fold(f64::MIN, f64::max));
            (lo - q).max(q - hi).max(0.)
        };
        assert!(ab(x, 6.).hypot(ab(y, 3.)) >= 0.2 - 1e-6);
    }
    // 1,25 m ab der Außenwand am rechten Giebel.
    let brand = |abstand: f64, kanten: Vec<Dachkante>| Angabe {
        brandschutz: Some(Brandschutz { abstand, kanten, beleg: beleg("Synthetische Vorgabe") }),
        ..angabe(Format::Hoch)
    };
    let b = buch(satteldach(steil()));
    let giebel = vec![Dachkante { teil: 0, kante: 1 }];
    let f = stand(&setzen(&b, &feld("a", brand(1.25, giebel))), "a");
    // Von −0,2 bis 8,75 m passen 8 Spalten.
    assert_eq!((f.anzahl, f.ungueltig()), (16, 0));
    assert!(f.plaetze.iter().flat_map(|p| p.ecken).all(|e| e.x <= 8.75 + 1e-6));
    assert!(!f.offen.iter().any(|t| t.contains("Brandschutz")));
    assert!(feld("a", brand(1.25, vec![])).anwenden(&b).is_err(), "Abstand ohne Kante");
    let keiner = stand(&setzen(&b, &feld("a", brand(0., vec![]))), "a");
    assert_eq!(keiner.anzahl, 20);

    // Ein zweites Feld auf derselben Fläche weicht dem ersten.
    let klein = setzen(&b, &feld("a", angabe(Format::Hoch)));
    let plaetze = klein.solar.felder[0].plaetze.iter().copied().filter(|p| p[1] == 1).collect();
    let halb = setzen(&klein, &Vorgang::Weglassen { id: "a".into(), plaetze });
    let beide = setzen(&halb, &feld("b", Angabe { modul: "st".into(), ..angabe(Format::Quer) }));
    let a = auswerten(&beide);
    assert_eq!(a.felder[0].anzahl, 10);
    assert!(a.felder[1].anzahl > 0 && a.ungueltig() == 0);
    assert_eq!((a.module(Art::Photovoltaik), a.module(Art::Solarthermie)), (10, a.felder[1].anzahl));
    // Kollektoren zählen nicht zur elektrischen Leistung.
    near(a.leistung().unwrap(), 4., 1e-9);
    assert!(a.felder[1].leistung.is_none());
    assert!(!a.felder[1].offen.iter().any(|t| t.contains("leistung")));
    // Wächst das erste Feld, meldet das zweite die Überdeckung.
    let mut eng = beide.clone();
    eng.solar.felder[0].plaetze = klein.solar.felder[0].plaetze.clone();
    let a = auswerten(&eng);
    assert_eq!(a.felder[0].ungueltig(), 0);
    assert!(a.felder[1].meldung().unwrap().contains("überdeckt Feld a"));
}

#[test]
fn nichts_wird_geraten() {
    let b = buch(satteldach(steil()));
    let mut ohne = pv();
    (ohne.leistung, ohne.masse, ohne.dicke) = (None, None, None);
    let b2 = setzen(&setzen(&b, &Vorgang::Modul { modul: ohne }), &feld("a", angabe(Format::Hoch)));
    let f = stand(&b2, "a");
    assert_eq!(f.anzahl, 20);
    assert!(f.leistung.is_none() && f.last_module.is_none() && f.dicke.is_none());
    assert!(auswerten(&b2).leistung().is_none());
    let k = super::vorgang::kennwerte(&f);
    for name in ["Installierte Leistung", "Eigenlast der Module", "Eigenlast der Unterkonstruktion"] {
        assert!(k.contains(&(name, "offen".into())), "{name}: {k:?}");
    }
    // Ohne Quelle oder Stand kommt kein Wert ins Projekt.
    for (q, s) in [("", "2026"), ("Datenblatt", " ")] {
        let beleg = Beleg { quelle: q.into(), stand: s.into() };
        assert!(Vorgang::Modul { modul: Modul { beleg: beleg.clone(), ..pv() } }.anwenden(&b).is_err());
        let mut a = angabe(Format::Hoch);
        a.abstand.beleg = beleg.clone();
        assert!(feld("a", a).anwenden(&b).is_err());
        let a = Angabe { unterbau: Some(Wert { wert: 4., beleg }), ..angabe(Format::Hoch) };
        assert!(feld("a", a).anwenden(&b).is_err());
    }
    // Ein Kollektor hat keine Nennleistung in Watt.
    assert!(Vorgang::Modul { modul: Modul { leistung: Some(400.), ..kollektor() } }.anwenden(&b).is_err());
    assert!(Vorgang::Modul { modul: Modul { breite: 1800., ..pv() } }.anwenden(&b).is_err());
    assert!(Vorgang::Modul { modul: Modul { breite: f64::NAN, ..pv() } }.anwenden(&b).is_err());
}

#[test]
fn unterkonstruktion_und_himmelsrichtung_mit_quelle() {
    let mut a = angabe(Format::Hoch);
    a.unterbau = Some(Wert { wert: 4., beleg: beleg("Synthetisches Datenblatt") });
    let mut b = setzen(&mit_gaube(5.), &feld("a", a.clone()));
    let f = stand(&b, "a");
    // 12 · (22 + 4) · 9,81 / 1000 = 3,06072 kN auf 20,4 m².
    near(f.last().unwrap(), 3.06072, 1e-9);
    let zeile = &eigenlasten(&b)[0];
    assert!(zeile.contains("Module 2,59 kN") && zeile.contains("0,150 kN/m²"), "{zeile}");
    assert!(zeile.contains("Synthetisches Datenblatt · Prüfung"), "{zeile}");
    // Die Last allein ändert die Belegung nicht.
    let plaetze: Vec<_> = b.solar.felder[0].plaetze.iter().take(1).copied().collect();
    b = setzen(&b, &Vorgang::Weglassen { id: "a".into(), plaetze });
    a.unterbau.as_mut().unwrap().wert = 5.;
    let (b, text) = feld("a", a).anwenden(&b).unwrap();
    assert!(text.contains("Belegung unverändert"));
    assert_eq!(stand(&b, "a").anzahl, 11);

    // Nord liegt 30° rechts von Planoben. Blick nach unten ist dann 150°.
    let mut v = serde_json::to_value(&b.analysis).unwrap();
    let name = |n: &str, e: &str, w: f64| serde_json::json!({"name": n, "unit": e, "number": w});
    v["groups"][3] = serde_json::json!({"source": "Synthetischer Lageplan", "version": "1", "values": [
        name("Breite N", "°", 46.5), name("Länge E", "°", 11.3),
        name("Nord ab Planoben rechtsherum", "°", 30.), name("Ortzeit inkl. Sommerzeit", "h", 14.),
        name("Minute", "min", 0.), name("Versatz zu UTC", "h", 2.), name("Höhe Vergleichsstab", "m", 3.)]});
    let mut mit = b.clone();
    mit.analysis = serde_json::from_value(v.clone()).unwrap();
    let f = stand(&mit, "a");
    near(f.seiten[0].azimut.unwrap(), 150., 1e-9);
    assert_eq!(f.richtung(), "Südost (150°)");
    v["groups"][3]["source"] = "".into();
    mit.analysis = serde_json::from_value(v).unwrap();
    assert!(stand(&mit, "a").seiten[0].azimut.is_none(), "Ohne Quelle bleibt die Richtung offen");
}

#[test]
fn alte_projekte_und_json() {
    let b = buch(satteldach(steil()));
    let mut leer = b.clone();
    leer.solar = Default::default();
    let text = serde_json::to_string(&leer).unwrap();
    assert!(!text.contains("solar"), "Ohne Solaranlage bleibt die Datei gleich");
    let zurueck: Book = serde_json::from_str(&text).unwrap();
    assert!(zurueck.solar.is_empty() && zurueck == leer);
    let voll = setzen(&setzen(&b, &feld("a", angabe(Format::Hoch))), &feld("b", Angabe { kante: 0, ..angabe(Format::Quer) }));
    let text = serde_json::to_string(&voll).unwrap();
    assert_eq!(serde_json::from_str::<Book>(&text).unwrap(), voll);
    for v in [feld("a", flach_angabe(90.)), Vorgang::Modul { modul: pv() }, Vorgang::Belegen { id: "a".into() }] {
        let t = serde_json::to_string(&v).unwrap();
        assert_eq!(Vorgang::aus_json(&t).unwrap(), v);
    }
    assert!(Vorgang::aus_json(r#"{"vorgang":"belegen","id":"a","mehr":1}"#).is_err());
}

#[test]
fn vorgaenge_lehnen_ungueltiges_ab() {
    let b = setzen(&buch(satteldach(steil())), &feld("a", angabe(Format::Hoch)));
    let fehler = |v: Vorgang| v.anwenden(&b).unwrap_err();
    assert!(fehler(Vorgang::ModulEntfernen { id: "pv".into() }).contains("verwendet dieses Modul"));
    assert!(fehler(Vorgang::ModulEntfernen { id: "x".into() }).contains("fehlt"));
    assert!(fehler(Vorgang::Belegen { id: "x".into() }).contains("fehlt"));
    assert!(fehler(Vorgang::Bereinigen { id: "a".into() }).contains("Alle Module passen"));
    assert!(fehler(Vorgang::Belegen { id: "a".into() }).contains("unverändert"));
    let alle = b.solar.felder[0].plaetze.clone();
    assert!(fehler(Vorgang::Weglassen { id: "a".into(), plaetze: alle }).contains("kein Modul mehr"));
    assert!(fehler(Vorgang::Weglassen { id: "a".into(), plaetze: vec![[99, 0]] }).contains("kein Modul"));
    assert!(fehler(feld("b", angabe(Format::Hoch))).contains("passt kein Modul"), "Die Fläche ist belegt");
    assert!(fehler(feld("b", Angabe { kante: 1, ..angabe(Format::Hoch) })).contains("keine Dachfläche"));
    assert!(fehler(feld("b", Angabe { dach: "x".into(), ..angabe(Format::Hoch) })).contains("Dach fehlt"));
}

/// Jede Änderung ist ein Schritt. Eine Dachänderung meldet betroffene Module
/// sofort und Strg+Z stellt beides wieder her.
#[test]
fn im_projekt_mit_ruecknahme_mengen_und_3d() {
    let mut p = plan();
    let leer = p.book.clone();
    p.dach_setzen(Aenderung::Neu(Dach { level: p.book.identity.part("storey", 0), ..satteldach(steil()) })).unwrap();
    p.dach_setzen(Aenderung::Gaube { dach: "sattel".into(), gaube: gaube(5.) }).unwrap();
    let vorher = p.book.clone();
    p.solar_setzen(&[Vorgang::Modul { modul: pv() }, feld("a", angabe(Format::Hoch))]).unwrap();
    let voll = p.book.clone();
    assert_eq!(p.solar_stand().felder[0].anzahl, 12);
    p.history(false);
    assert!(p.book.solar == vorher.solar && p.solar_stand().felder.is_empty());
    p.history(true);
    assert!(p.book.solar == voll.solar);

    let text = p.dach_setzen(Aenderung::Gaube { dach: "sattel".into(), gaube: gaube(2.) }).unwrap();
    assert!(text.contains("Solaranlage prüfen: Feld a: 6 von 12 Modulen ungültig"), "{text}");
    assert_eq!(p.solar_stand().ungueltig(), 6);
    p.history(false);
    assert_eq!(p.solar_stand().ungueltig(), 0);
    let text = p.dach_setzen(Aenderung::Neigung { dach: "sattel".into(), grad: 33. }).unwrap();
    // Bei 33° passen Gaube und Module noch, ein Hinweis wäre falsch.
    assert!(p.solar_stand().ungueltig() == 0 && !text.contains("Solaranlage prüfen"), "{text}");
    p.history(false);

    // Eine veraltete Vorschau wird nicht übernommen.
    let w = p.solar_pruefen(&[Vorgang::FeldEntfernen { id: "a".into() }]).unwrap();
    assert!(p.book.solar == voll.solar, "Die Prüfung ändert nichts");
    p.dach_setzen(Aenderung::Traufe { dach: "sattel".into(), hoehe: 3.2 }).unwrap();
    assert!(p.solar_uebernehmen(w).unwrap_err().contains("inzwischen geändert"));
    p.history(false);

    // Mengen in vier Sprachen, Leistung und offene Eigenlast.
    for lang in 0..4 {
        p.book.meta.lang = lang;
        let t = tabelle(&p.book, &p.book.meta).unwrap();
        assert_eq!(t.rows.len(), 1);
        assert_eq!(t.rows[0].len(), t.columns.len());
        assert_eq!(t.rows[0][4], "12");
        assert_eq!(t.rows[0][5], if lang == 2 { "20.40" } else { "20,40" });
        assert_eq!(t.rows[0][11], ["offen", "da definire", "open", "à définir"][lang]);
    }
    assert!(tabelle(&leer, &leer.meta).is_none());

    // 3D: Deckfläche über der Dachhaut, je Modul sechs Seiten aus zwei Dreiecken.
    let mut n = 0;
    flaechen(&p.book, 0., |tri, _| {
        n += 1;
        for (q, z) in tri {
            let haut = 3. + 0.75 * (8. - q.y) + crate::baukoerper::dach::wand::hoehe_von(&p.book, 0);
            assert!(z >= haut + 0.05 && z <= haut + 0.2, "{z} bei {haut}");
        }
    });
    assert_eq!(n, 12 * 12);
    assert_eq!(daecher(&p.book).len(), 1);
}

/// Abstand zweier achsparalleler Rechtecke in der Dachfläche, Kosinus 0,8.
fn dachabstand(e: &[Pt; 4], lo: Pt, hi: Pt) -> f64 {
    let (x, y) = (e.map(|p| p.x), e.map(|p| p.y));
    let ab = |v: [f64; 4], u: f64, o: f64| {
        let (a, z) = (v.iter().copied().fold(f64::MAX, f64::min), v.iter().copied().fold(f64::MIN, f64::max));
        (a - o).max(u - z).max(0.)
    };
    ab(x, lo.x, hi.x).hypot(ab(y, lo.y, hi.y) / 0.8)
}

/// BIM-24, BIM-26: Module halten Dachfenster und Wartungswege frei.
#[test]
fn module_weichen_dachfenster_und_wartungsweg() {
    let leer = buch(satteldach(steil()));
    let voll = setzen(&leer, &feld("a", angabe(Format::Hoch)));
    let n = stand(&voll, "a").anzahl;
    // Fenster im Grundriss 0,78 × 1,12 m um (2 | 6).
    let (lo, hi) = (pt(1.61, 5.44), pt(2.39, 6.56));
    let spaet = crate::dacheinbau::tests::dachfenster_in(&voll, 2., 6.);
    let f = stand(&spaet, "a");
    assert!(f.plaetze.iter().any(|p| p.grund.as_deref() == Some("liegt auf Dachfenster a")));
    assert_eq!(f.anzahl + f.ungueltig(), n);
    // Betroffen ist genau, was näher als 0,2 m liegt.
    for p in &f.plaetze {
        assert_eq!(p.grund.is_some(), dachabstand(&p.ecken, lo, hi) < 0.2 - 1e-6, "{p:?}");
    }
    assert!(pruefhinweis(&voll, &spaet).contains("Solaranlage prüfen"));
    // Neu verlegt bleibt der Abstand überall frei.
    let neu = stand(&setzen(&crate::dacheinbau::tests::dachfenster_in(&leer, 2., 6.), &feld("a", angabe(Format::Hoch))), "a");
    assert!(neu.ungueltig() == 0 && neu.anzahl > 0 && neu.anzahl < n);
    assert!(neu.plaetze.iter().all(|p| dachabstand(&p.ecken, lo, hi) >= 0.2 - 1e-6));

    // Ein 0,6 m breiter Weg entlang der Traufe misst im Grundriss 0,48 m. Er
    // braucht keinen Abstand, Module dürfen ihn berühren.
    let b = crate::dachsicherheit::tests::weg_in(&leer, "sattel", 0.6, &[(0., 6.), (10., 6.)]);
    let f = stand(&setzen(&b, &feld("a", angabe(Format::Hoch))), "a");
    assert!(f.anzahl > 0 && f.anzahl < n && f.ungueltig() == 0);
    for p in &f.plaetze {
        let y = p.ecken.map(|e| e.y);
        let (u, o) = (y.iter().copied().fold(f64::MAX, f64::min), y.iter().copied().fold(f64::MIN, f64::max));
        assert!(o <= 5.76 + 1e-6 || u >= 6.24 - 1e-6 || p.ecken.iter().all(|e| e.x <= 1e-6 || e.x >= 10. - 1e-6), "{p:?}");
    }
    let spaet = crate::dachsicherheit::tests::weg_in(&voll, "sattel", 0.6, &[(0., 6.), (10., 6.)]);
    assert!(stand(&spaet, "a").plaetze.iter().any(|p| p.grund.as_deref() == Some("liegt auf Teil weg")));
}

/// Der Dacheinbau meldet betroffene Module schon beim Setzen.
#[test]
fn dachfenster_meldet_betroffene_module() {
    let mut p = plan();
    anlage(&mut p);
    let vorher = p.solar_stand().felder[0].ungueltig();
    crate::dacheinbau::tests::im_satteldach(&mut p);
    assert_eq!(vorher, 0);
    assert!(p.solar_stand().felder[0].ungueltig() > 0);
    assert!(p.notice.as_ref().is_some_and(|n| format!("{n:?}").contains("Solaranlage prüfen")));
}
