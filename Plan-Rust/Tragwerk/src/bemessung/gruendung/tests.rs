//! Rein synthetische Fälle. Die Sollwerte stammen aus einer eigenen Rechnung
//! mit den Gleichungen aus Anhang D, siehe `Test/STR-08/Gruendung.md`.
use super::{
    lage::{bilanz, lagepruefung},
    *,
};
use crate::{
    bettung::Bettung,
    entwurf::Stand,
    fem::{self, Lauf, Netz},
    gruendung::{ArtFall, Bezug, Boden, Eingabe, Fall, Fundament},
    norm::{Aktion, Ansatz, Art},
    plan::Plan,
    streckenlast::Linie,
    system::{Lager, Last, System},
};
use serde_json::json;
use std::{collections::BTreeMap, sync::Arc};

const TEST: &str = "Rein synthetische Prüfannahme · keine Projektgeltung";

fn nah(x: f64, y: f64) {
    assert!((x - y).abs() < 1e-6 * y.abs().max(1.), "{x} statt {y}")
}
struct Probe {
    stand: Stand,
    netz: Netz,
    lauf: Lauf,
    run: String,
}
impl Probe {
    fn neu(p: &Plan, mut s: System) -> Self {
        s.bestaetigt = s.stand(p);
        let netz = s.netz(p).unwrap();
        let lauf = fem::rechnen(&netz, false).unwrap();
        let run = s.bestaetigt.clone();
        let mut stand = Stand::neu(p);
        stand.system = s;
        Self {
            stand,
            netz,
            lauf,
            run,
        }
    }
    fn auftrag(&self) -> Auftrag<'_> {
        Auftrag {
            stand: &self.stand,
            run: &self.run,
            netz: &self.netz,
            lauf: &self.lauf,
        }
    }
    fn suche(&self, i: usize) -> Vorschlag {
        suchen(&self.auftrag(), &self.stand.system.teile[i])
            .unwrap()
            .unwrap()
    }
}
fn system() -> System {
    let aktion = |art, gamma, equ, psi, alpha, kategorie: &str| Aktion {
        art,
        gamma,
        equ,
        psi,
        alpha,
        quelle: TEST.into(),
        kategorie: kategorie.into(),
        ..Default::default()
    };
    System {
        name: "STR-08".into(),
        revision: "1".into(),
        pruefer: "Softwaretest".into(),
        teilung: 1,
        norm: Some(Ansatz {
            country: "DE".into(),
            region: "Bayern".into(),
            basis: "DIN EN 1990:2010-12 + DIN EN 1990/NA:2010-12".into(),
            geltung: TEST.into(),
            generation: 1,
            probe: true,
            equ: true,
            aktionen: BTreeMap::from([
                (
                    "G".into(),
                    aktion(Art::G, [1., 1.35], [0.9, 1.1], None, 0., "G"),
                ),
                (
                    "Q".into(),
                    aktion(Art::Q, [0., 1.5], [0., 1.5], Some([0.7, 0.5, 0.3]), 1., "A"),
                ),
            ]),
            ..Default::default()
        }),
        ..Default::default()
    }
}
/// Eingespannte Stützen 300 × 300 mm mit mittiger Last am Kopf in kN.
fn stuetzen(orte: &[(f64, f64, f64)]) -> Probe {
    let p = Plan::neu();
    let mut s = system();
    for (i, &(x, g, q)) in orte.iter().enumerate() {
        let id = format!("S{}", i + 1);
        let (a, b) = ([x, 0., 0.], [x, 0., 3.]);
        s.teile.push(Körper {
            id: id.clone(),
            rolle: Rolle::Tragend,
            punkte: Some([a, b]),
            versatz: Some([0.; 3]),
            gelenke: Some([false; 2]),
            b: 0.3,
            h: 0.3,
            e_gpa: 30.,
            nu: Some(0.2),
            material: TEST.into(),
            ..Default::default()
        });
        s.lager.push(Lager {
            ort: a,
            fix: [true; 6],
            ..Default::default()
        });
        for (fall, v) in [("G", g), ("Q", q)] {
            s.lasten.push(Last {
                fall: fall.into(),
                id: id.clone(),
                punkt: Some(b),
                v: [0., 0., -v],
                ..Default::default()
            });
        }
    }
    Probe::neu(&p, s)
}
/// Wand 4,00 × 3,00 × 0,24 m mit 400 kN ständig und 160 kN veränderlich.
fn wand() -> Probe {
    let p = Plan::neu();
    let mut s = system();
    let ecken = vec![[0., 0., 0.], [4., 0., 0.], [4., 0., 3.], [0., 0., 3.]];
    s.teile.push(Körper {
        id: "W1".into(),
        rolle: Rolle::Tragend,
        geschoss: "EG".into(),
        flaeche: true,
        punkte: Some([ecken[0], ecken[2]]),
        kontur: ecken,
        versatz: Some([0.; 3]),
        gelenke: Some([false; 2]),
        b: 0.24,
        e_gpa: 33.,
        nu: Some(0.),
        material: TEST.into(),
        ..Default::default()
    });
    for (x, anteil) in [(0., 0.25), (2., 0.5), (4., 0.25)] {
        for (z, fix) in [
            (0., [true; 6]),
            (3., [true, true, false, false, false, false]),
        ] {
            s.lager.push(Lager {
                ort: [x, 0., z],
                fix,
                ..Default::default()
            });
        }
        for (fall, v) in [("G", 400.), ("Q", 160.)] {
            s.lasten.push(Last {
                id: "W1".into(),
                fall: fall.into(),
                punkt: Some([x, 0., 3.]),
                v: [0., 0., -v * anteil],
                ..Default::default()
            });
        }
    }
    Probe::neu(&p, s)
}
/// Vorlage zum Baugrund ohne Lagerknoten. φ = 30°, γ = 18 kN/m³, trocken.
fn baugrund() -> Eingabe {
    let fall = |art, bezug| Fall {
        name: format!("Vorlage {art:?}"),
        art,
        situation: "Synthetische Dauerstellung".into(),
        quelle: TEST.into(),
        bezug,
        trocken: true,
        g_beton: 1.,
        g_erde: 1.,
        g_wasser: 1.,
        ..Default::default()
    };
    let gzg = |art| Fall {
        kontakt_min: 1.,
        ks: 20000.,
        s_limit: 25.,
        neigung_limit: 0.002,
        ..fall(art, Bezug::Lauf)
    };
    let faktor = |f: Fall, x: f64| Fall {
        g_beton: x,
        g_erde: x,
        ..f
    };
    Eingabe {
        land: "DE".into(),
        region: "Bayern".into(),
        ausgabe: "DIN EN 1997-1/NA:2010-12 + DIN 1054:2021-04".into(),
        geltung: TEST.into(),
        fundamente: vec![Fundament {
            id: "Baugrund A".into(),
            ort: [0., 0., -1.],
            tiefe: 1.,
            beton: 25.,
            erde: 18.,
            satt: 20.,
            wasser: 10.,
            gutachten: TEST.into(),
            annahmen: TEST.into(),
            oberbau_allein: true,
            faelle: vec![
                Fall {
                    faktoren: BTreeMap::from([("G".into(), 1.35), ("Q".into(), 1.5)]),
                    boden: Boden::AnhangD,
                    phi: 30.,
                    wichte: 18.,
                    delta: 25.,
                    rv: 1.4,
                    rh: 1.1,
                    ..faktor(fall(ArtFall::Geo, Bezug::Basis), 1.35)
                },
                faktor(fall(ArtFall::Equ, Bezug::Lauf), 0.9),
                faktor(fall(ArtFall::Str, Bezug::Lauf), 1.35),
                gzg(ArtFall::Charakteristisch),
                gzg(ArtFall::Quasi),
            ],
            ..Default::default()
        }],
    }
}
/// C30/37, B500, 50 mm Deckung. Der Deckungsnachweis fehlt absichtlich.
fn bewehrung(p: &mut Probe) {
    let lage = json!({"phi": 14., "teilung": 150.});
    let f = json!({
        "id": "Vorlage", "land": "DE", "region": "Bayern",
        "norm": "DIN EN 1992-1-1:2011-01 mit A1:2015-03 und NA:2013-04 mit NA/A1:2015-12",
        "normbeleg": TEST, "verfahren": TEST, "stand": "", "pruefer": TEST,
        "ort": [0., 0., 0.], "winkel": 0., "b": [2000., 2000.], "h": 500.,
        "c": [300., 300.], "mitte": [0., 0.],
        "beton": 25., "erde": 0., "satt": 0., "wasser": 0., "tiefe": 500.,
        "lasten": [], "fck": 30., "fyk": 500., "dg": 16., "dichte": 7850.,
        "deck": [50., 50., 50., 50., 50., 50.],
        "lagen": [lage, lage, lage, lage], "y_aussen": [false, false],
        "beleg_verankerung": TEST, "querzug": false,
        "risse": TEST, "wlim": 0.3, "kriechen": 2., "zwang": [0., 0., 0., 0.],
        "ringe": [], "buegelnachweis": "",
        "boden": TEST, "horizontal": TEST, "ohne_gewicht": true,
    });
    let mut daten = bewehrung::Stand::default();
    daten.fundament = Some(
        serde_json::from_value(json!({"plan": null, "modell": null, "fundamente": [f]})).unwrap(),
    );
    p.stand.bewehrung = Some(Arc::new(crate::module::Akte {
        quelle: Plan::neu().bezug,
        eigen: None,
        achsen: vec![],
        abgleich: Default::default(),
        daten,
    }));
}
fn wert<'a>(v: &'a Vorschlag, name: &str) -> &'a str {
    &v.angaben
        .iter()
        .find(|a| a.name == name)
        .unwrap_or_else(|| panic!("{name} fehlt · {:?}", v.offen))
        .nachher
}
fn eingabe(v: &Vorschlag) -> Eingabe {
    serde_json::from_value(v.eingabe.clone()).unwrap()
}
/// Grundbruch nach Anhang D für mittige Last, φ = 30°, c = 0, γ = 18 kN/m³,
/// Tiefe 1 m, γRv = 1,4 und Gewichtsfaktor 1,35. Eigene Fassung im Test.
fn hand(bx: f64, by: f64, d: f64, v: f64) -> f64 {
    let (nq, ng) = (18.401122218708668, 20.093085194346052);
    let (b, l) = (bx.min(by), bx.max(by));
    let druck = v / (bx * by) + 1.35 * (25. * d + 18. * (1. - d));
    let rd = (18. * nq * (1. + 0.5 * b / l) + 0.5 * 18. * b * ng * (1. - 0.3 * b / l)) / 1.4;
    druck / rd
}

#[test]
fn einzelfundament_kleinster_kandidat_nach_handrechnung() {
    // V = 1,35 · 600 + 1,5 · 300 = 1260 kN.
    let mut p = stuetzen(&[(0., 600., 300.)]);
    p.stand.gruendung = Some(baugrund());
    let v = p.suche(0);
    assert_eq!(v.nachweis, 9);
    assert_eq!(wert(&v, "Fundamentart"), "Einzelfundament");
    for (name, soll) in [
        ("Fundamentlänge", "1700"),
        ("Fundamentbreite", "1700"),
        ("Fundamentdicke", "200"),
        ("Sohle Z", "-1,000"),
    ] {
        assert_eq!(wert(&v, name), soll, "{name}");
    }
    nah(v.ausnutzung.unwrap(), 0.9087385767910083);
    nah(v.ausnutzung.unwrap(), hand(1.7, 1.7, 0.2, 1260.));
    assert_eq!(v.geprueft, 314);
    // Ohne Angaben zur Bewehrung bleibt der Vorschlag gesperrt.
    assert!(v.offen.iter().any(|t| t.starts_with("Fundamentbewehrung")));
    assert!(!v.annehmbar());

    // Der nächstkleinere Grundriss fällt im Grundbruch durch.
    let a = p.auftrag();
    let mut e = eingabe(&v);
    assert!(flach::beurteilen(&a, &e).gruende.is_empty());
    (e.fundamente[0].bx, e.fundamente[0].by) = (1.6, 1.6);
    let u = flach::beurteilen(&a, &e);
    nah(u.eta, 1.03769099926163);
    assert!(
        u.gruende.iter().any(|t| t.contains("Grundbruchwiderstand")),
        "{:?}",
        u.gruende
    );
    // Alle kleineren Kandidaten fallen auch in der Handrechnung durch.
    let st = stelle::Stelle::finden(&a, &p.stand.system.teile[0]).unwrap();
    let alle = flach::kandidaten(&st, 1., 1.);
    for k in &alle[..v.geprueft - 1] {
        let [x, y, d] = k.map(|x| f64::from(x) / 1000.);
        assert!(hand(x, y, d, 1260.) > 1., "{k:?}");
    }
    assert_eq!(alle[v.geprueft - 1], [1700, 1700, 200]);
}

#[test]
fn einzelfundament_dicke_und_bewehrung() {
    let mut p = stuetzen(&[(0., 600., 300.)]);
    p.stand.gruendung = Some(baugrund());
    bewehrung(&mut p);
    let v = p.suche(0);
    assert_eq!(wert(&v, "Fundamentlänge"), "1700");
    assert_eq!(wert(&v, "Fundamentbreite"), "1700");
    // Überschlag für das Durchstanzen: h = 400 mm η ≈ 1,0 und h = 450 mm η ≈ 0,8.
    let h: f64 = wert(&v, "Fundamentdicke").parse().unwrap();
    assert!((400. ..=450.).contains(&h), "h = {h}");
    for lage in ["unten x", "unten y", "oben x", "oben y"] {
        assert!(wert(&v, &format!("Bewehrung {lage}")).starts_with("Ø "));
    }
    assert!((0.0..=1.).contains(&v.ausnutzung.unwrap()));
    assert!(["Gerade", "Winkelhaken 90°"].contains(&wert(&v, "Stabenden unten")));
    assert!(v.quellen.iter().any(|q| q.contains("6.2.1 (8)")));
    // Offen bleibt nur, was die Vorlage nicht belegt.
    assert!(
        !v.offen.is_empty() && v.offen.iter().all(|t| t.starts_with("Deckung")),
        "{:?}",
        v.offen
    );

    // 50 mm dünner: Der Baugrund reicht, die Bemessung in Beton nicht.
    let a = p.auftrag();
    let mut e = eingabe(&v);
    e.fundamente[0].dicke -= 0.05;
    let u = flach::beurteilen(&a, &e);
    assert!(u.gruende.is_empty(), "{:?}", u.gruende);
    let st = stelle::Stelle::finden(&a, &p.stand.system.teile[0]).unwrap();
    let (m, l) = flach::uebergabe(&e.fundamente[0], &st, &u.faelle).unwrap();
    let vorlage = p
        .stand
        .bewehrung
        .as_ref()
        .unwrap()
        .daten
        .fundamentvorlage(&[]);
    let b = vorlage.unwrap().waehlen(&m, &l);
    assert!(b.wahl.is_none() && !b.gruende.is_empty(), "{b:?}");
}

#[test]
fn streifenfundament_kleinster_kandidat_nach_handrechnung() {
    // V = 1,35 · 400 + 1,5 · 160 = 780 kN auf 4 m Länge.
    let mut p = wand();
    p.stand.gruendung = Some(baugrund());
    let v = p.suche(0);
    for (name, soll) in [
        ("Fundamentart", "Streifenfundament"),
        ("Fundamentlänge", "4000"),
        ("Fundamentbreite", "650"),
        ("Fundamentdicke", "200"),
        ("Sohlenmitte X", "2,000"),
    ] {
        assert_eq!(wert(&v, name), soll, "{name}");
    }
    nah(v.ausnutzung.unwrap(), 0.9717412421612555);
    nah(v.ausnutzung.unwrap(), hand(4., 0.65, 0.2, 780.));
    assert_eq!(v.geprueft, 14);
    let a = p.auftrag();
    let mut e = eingabe(&v);
    e.fundamente[0].by = 0.6;
    let u = flach::beurteilen(&a, &e);
    nah(u.eta, 1.0695791041376315);
    assert!(!u.gruende.is_empty());

    bewehrung(&mut p);
    let v = p.suche(0);
    assert!(wert(&v, "Bewehrung unten y").starts_with("Ø "));
    assert!((0.0..=1.).contains(&v.ausnutzung.unwrap()));
}

#[test]
fn fehlender_baugrund_sperrt() {
    let mut p = stuetzen(&[(0., 600., 300.)]);
    let gesperrt = |p: &Probe, text: &str| {
        let v = p.suche(0);
        assert!(v.angaben.is_empty() && v.ausnutzung.is_none() && v.eingabe.is_null());
        assert!(v.offen.iter().any(|t| t.contains(text)), "{:?}", v.offen);
        assert!(!v.annehmbar());
    };
    gesperrt(&p, "Baugrund · Keine Gründung");
    type Aendern = fn(&mut Eingabe);
    let faelle: [(&str, Aendern); 9] = [
        ("Baugrundgutachten fehlt", |e| {
            e.fundamente[0].gutachten.clear()
        }),
        ("Wichte des Bodens fehlt", |e| e.fundamente[0].erde = 0.),
        ("Reibungswinkel oder wirksame Wichte fehlt", |e| {
            e.fundamente[0].faelle[0].phi = 0.
        }),
        ("Teilsicherheitsbeiwert γRv fehlt", |e| {
            e.fundamente[0].faelle[0].rv = 0.
        }),
        (
            "Bettungsmodul, Setzungs- oder Verdrehungsgrenze fehlt",
            |e| e.fundamente[0].faelle[3].ks = 0.,
        ),
        ("Grundwasserstand oder trockene Situation fehlt", |e| {
            e.fundamente[0].faelle[0].trocken = false
        }),
        ("Bemessungssituation ULS_EQU fehlt", |e| {
            e.fundamente[0].faelle.remove(1);
        }),
        ("keine Vorlage ohne Lagerknoten", |e| e.fundamente.clear()),
        ("Mehrere Vorlagen", |e| {
            let mut f = e.fundamente[0].clone();
            f.id = "Baugrund B".into();
            e.fundamente.push(f);
        }),
    ];
    for (text, aendern) in faelle {
        let mut e = baugrund();
        aendern(&mut e);
        p.stand.gruendung = Some(e);
        gesperrt(&p, text);
    }
}

#[test]
fn summe_der_fundamentlasten_gleich_auflagersumme() {
    let mut p = stuetzen(&[(0., 600., 300.), (6., 400., 200.)]);
    p.stand.gruendung = Some(baugrund());
    let v = vec![p.suche(0), p.suche(1)];
    let a = p.auftrag();
    let b = bilanz(&a, &v);
    assert!(!b.is_empty());
    for x in &b {
        nah(x.fundamente_kn, x.auflager_kn);
        for (f, l) in x.sohlen_xy_mz.into_iter().zip(x.lager_xy_mz) {
            nah(f, l);
        }
        assert!(x.ohne.is_empty() && x.mehrfach.is_empty());
    }
    // 1,35 · 1000 + 1,5 · 500 = 2100 kN.
    nah(b.iter().map(|x| x.auflager_kn).fold(0., f64::max), 2100.);
    // Ein fehlendes und ein doppeltes Fundament fallen auf.
    let halb = bilanz(&a, &v[..1]);
    assert!(halb.iter().all(|x| x.ohne.len() == 1));
    assert!(halb.iter().any(|x| x.auflager_kn - x.fundamente_kn > 100.));
    let doppelt = bilanz(&a, &[v[0].clone(), v[0].clone(), v[1].clone()]);
    assert!(doppelt.iter().all(|x| x.mehrfach.len() == 1));
    // Zwei seitliche Halter mit entgegengesetzten Lasten. Die Summe
    // der Kräfte allein könnte die fehlende Zuordnung nicht erkennen.
    let mut m = a.netz.clone();
    let l = &mut p.lauf;
    let i = m.punkte.len();
    m.punkte.extend([[0., 0., 4.], [4., 0., 4.]]);
    m.lager.extend([i, i + 1]);
    for fall in &mut l.faelle {
        fall.lager
            .extend([[1., 0., 0., 0., 0., 0.], [-1., 0., 0., 0., 0., 0.]]);
    }
    let seitlich = bilanz(
        &Auftrag {
            netz: &m,
            lauf: l,
            stand: &p.stand,
            run: &p.run,
        },
        &v,
    );
    assert!(!seitlich.is_empty());
    assert!(seitlich.iter().all(|x| x.seitlich == [i, i + 1]));
}

#[test]
fn ueberschneidung_und_grundstuecksgrenze() {
    let mut p = stuetzen(&[(0., 600., 300.), (1.5, 600., 300.)]);
    p.stand.gruendung = Some(baugrund());
    let frei = vec![p.suche(0), p.suche(1)];
    // Beide Fundamente 1,70 × 1,70 m, Achsabstand 1,50 m: 0,20 · 1,70 m².
    let mut v = frei.clone();
    let b = lagepruefung(&mut v, None);
    assert_eq!(b.len(), 1);
    assert_eq!(b[0].bauteile, ["S1", "S2"]);
    assert!(b[0].text.contains("überschneiden sich") && b[0].text.contains("0,340 m²"));
    assert!(v.iter().all(|v| v.offen.contains(&b[0].text)));

    // Grenze bei x = −0,50 m: Das erste Fundament ragt 0,35 m darüber.
    let grenze = [[-0.5, -5.], [9., -5.], [9., 5.], [-0.5, 5.]];
    let mut v = frei[..1].to_vec();
    let b = lagepruefung(&mut v, Some(&grenze));
    assert_eq!(b.len(), 1);
    assert!(b[0].text.contains("Grundstücksgrenze") && b[0].text.contains("0,595 m²"));
    let weit = [[-5., -5.], [9., -5.], [9., 5.], [-5., 5.]];
    assert!(lagepruefung(&mut frei[..1].to_vec(), Some(&weit)).is_empty());

    // Ein eingetragenes Nachbarfundament meldet schon die einzelne Suche.
    let mut e = p.stand.gruendung.clone().unwrap();
    e.fundamente.extend(eingabe(&frei[1]).fundamente);
    p.stand.gruendung = Some(e);
    assert!(p
        .suche(0)
        .offen
        .iter()
        .any(|t| t.contains("überschneiden sich")));
}

#[test]
fn eigener_eintrag_wird_im_neuen_lauf_weiterverwendet() {
    let mut p = stuetzen(&[(0., 600., 300.)]);
    p.stand.gruendung = Some(baugrund());
    let erst = p.suche(0);
    let mut e = eingabe(&erst);
    assert_eq!(e.fundamente[0].id, "S1 · Fundament");
    assert!(e.fundamente[0].stand.is_empty());
    e.fundamente[0].bindung.clear();
    p.stand.gruendung = Some(e);
    let zweit = p.suche(0);
    assert_eq!(wert(&zweit, "Fundamentlänge"), "1700");
    assert_eq!(eingabe(&zweit).fundamente.len(), 1);
    let a = zweit
        .angaben
        .iter()
        .find(|a| a.name == "Fundamentbreite")
        .unwrap();
    assert_eq!((a.vorher.as_str(), a.im_modell), ("1700", false));
    assert_eq!(erst.ausnutzung, zweit.ausnutzung);

    // Rechenkopie im zweiten Durchlauf: Vorlage und Eintrag ohne Zusage.
    let mut e = p.stand.gruendung.clone().unwrap();
    e.fundamente[0].oberbau_allein = false;
    p.stand.gruendung = Some(e.clone());
    assert!(p.suche(0).offen.iter().any(|t| t.contains("Bestätigung")));
    e.fundamente.extend(baugrund().fundamente);
    p.stand.gruendung = Some(e);
    let dritt = p.suche(0);
    assert_eq!(erst.ausnutzung, dritt.ausnutzung);
    assert!(dritt
        .angaben
        .iter()
        .filter(|a| a.name.starts_with("Fundament"))
        .all(|a| a.vorher == a.nachher));
}

#[test]
fn kombination_ohne_situation_zum_baugrund_bleibt_offen() {
    let mut p = stuetzen(&[(0., 600., 300.)]);
    p.stand.gruendung = Some(baugrund());
    let mut fall = p.netz.design[0].clone();
    fall.kind = "ULS_ACC";
    fall.case = "Anprall".into();
    p.netz.design.push(fall);
    let v = p.suche(0);
    assert!(
        v.offen.iter().any(|t| t.contains("ULS_ACC")),
        "{:?}",
        v.offen
    );
}

#[test]
fn bodenplatte_mit_gleichlast() {
    // 6 und 4 kN/m² auf Bettung 10 MN/m³. Druck 10 kN/m² im charakteristischen
    // Fall, quasi-ständig 6 + 0,3 · 4 = 7,2 kN/m² und 0,72 mm Setzung.
    let plan = Plan::neu();
    let mut s = system();
    let ecken = vec![[0., 0., 0.], [4., 0., 0.], [4., 4., 0.], [0., 4., 0.]];
    s.teile.push(Körper {
        id: "BP".into(),
        rolle: Rolle::Tragend,
        geschoss: "EG".into(),
        flaeche: true,
        punkte: Some([ecken[0], ecken[2]]),
        kontur: ecken.clone(),
        versatz: Some([0.; 3]),
        gelenke: Some([false; 2]),
        b: 0.25,
        e_gpa: 33.,
        nu: Some(0.2),
        material: TEST.into(),
        bettung: Some(Bettung {
            ks: 10.,
            nur_druck: false,
            quelle: TEST.into(),
            grenze_kpa: Some(20.),
            setzung_mm: Some(1.),
        }),
        ..Default::default()
    });
    for ort in &ecken[..2] {
        s.lager.push(Lager {
            ort: *ort,
            fix: [true, true, false, false, false, false],
            ..Default::default()
        });
    }
    for (fall, q) in [("G", 6.), ("Q", 4.)] {
        s.lasten.push(Last {
            id: "BP".into(),
            fall: fall.into(),
            v: [0., 0., -q],
            ..Default::default()
        });
    }
    let p = Probe::neu(&plan, s);
    let v = p.suche(0);
    assert_eq!(v.nachweis, BETTUNG);
    assert_eq!(wert(&v, "Dicke"), "250");
    nah(v.ausnutzung.unwrap(), 0.72);
    assert_eq!(v.massgebend.as_ref().unwrap().1, "Setzung");
    assert!(v.offen.iter().any(|t| t.contains("Flächenbewehrung")));
    // Lager unter der Platte zählen nicht als Einzelfundament.
    assert!(stelle::lagerknoten(&p.stand.system, &p.netz).is_empty());
}

#[test]
fn pfahltypen_nach_betonvolumen() {
    let (plan, mut stand) = crate::pfahlgruppe::test::probe("DE", "Bayern");
    let s = stand.system.clone();
    let e = stand.pfahlgruppe.as_mut().unwrap();
    let mut klein = e.gruppen[0].typen[0].clone();
    klein.name = "B30".into();
    klein.d = 0.3;
    klein.versuche = vec![3.2, 3.1, 3.3];
    e.gruppen[0].typen.push(klein);
    let mut p = Probe::neu(&plan, s);
    p.stand.pfahlgruppe = stand.pfahlgruppe;
    let v = p.suche(0);
    assert_eq!(v.nachweis, PFAHLGRUPPE);
    // Der kleine Typ kommt zuerst und reicht nicht aus.
    assert_eq!(v.geprueft, 2);
    if v.angaben.is_empty() {
        assert!(v.offen[0].contains("Kein dokumentierter Pfahltyp"));
    } else {
        assert_eq!(wert(&v, "Pfahltyp"), "B60");
        assert!((0.0..=1.).contains(&v.ausnutzung.unwrap()));
    }
    // Ohne Gutachten keine Suche.
    p.stand.pfahlgruppe.as_mut().unwrap().gruppen[0]
        .gutachten
        .clear();
    let v = p.suche(0);
    assert!(v.angaben.is_empty() && v.offen[0].contains("Baugrundgutachten"));
}

#[test]
fn stuetzwand_uebernimmt_nachweis_und_offene_punkte() {
    let (plan, stand) = crate::stuetzwand::test::probe("DE", "Bayern");
    let p = Probe::neu(&plan, stand.system);
    for (id, dicke) in [("SW-01", "300"), ("F-01", "400")] {
        let i = p
            .stand
            .system
            .teile
            .iter()
            .position(|t| t.id == id)
            .unwrap();
        let v = p.suche(i);
        assert_eq!(v.nachweis, STUETZWAND);
        assert_eq!(wert(&v, "Dicke"), dicke);
        assert!(v.ausnutzung.is_some() && !v.annehmbar());
    }
}

#[test]
fn wandlast_als_linienlast_ergibt_dieselbe_auflagersumme() {
    // 1 kN/m auf 4 m. Die Lager am Wandkopf halten nur waagrecht.
    let mut p = wand();
    let mut s = p.stand.system.clone();
    s.lasten.push(Last {
        id: "W1".into(),
        fall: "G".into(),
        v: [0., 0., -1.],
        linie: Some(Linie {
            a: [0., 0., 3.],
            b: [4., 0., 3.],
            faktor_b: 1.,
        }),
        ..Default::default()
    });
    p = Probe::neu(&Plan::neu(), s);
    p.stand.gruendung = Some(baugrund());
    let v = p.suche(0);
    let b = bilanz(&p.auftrag(), &[v]);
    // 1,35 · 404 + 1,5 · 160 = 785,4 kN.
    nah(b.iter().map(|x| x.fundamente_kn).fold(0., f64::max), 785.4);
    assert!(b.iter().all(|x| x.ohne.is_empty()));
}
