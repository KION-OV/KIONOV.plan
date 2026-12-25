//! STR-04 · Überlagerte Kombinationen gegen die direkte Lösung.
//! Alle Lasten und Beiwerte sind synthetische Prüfannahmen.
use crate::{
    anschluss::{Anschluss, Stelle},
    bilanz::Rolle,
    entwurf::Stand,
    fem::{self, Fall, Netz, Punkt},
    lastmanager::eingang::Pruefung,
    plan::Plan,
    system::{Iteration, Kombination, Körper, Lager, Last, System},
};
use std::collections::BTreeMap;
use std::sync::atomic::AtomicBool;

/// Rundung etwa 1e-16 mal Konditionszahl. Der Löser verwirft Pivots unter
/// 1e-10, ungünstigstenfalls bleiben also rund 1e-6. Die gut gelagerten
/// Prüfkörper müssen eine Größenordnung darunter liegen.
const RELATIV: f64 = 1e-7;
const WOHNEN: [f64; 3] = [0.7, 0.5, 0.3];
const VERSAMMLUNG: [f64; 3] = [0.7, 0.7, 0.6];

fn teil(id: &str, a: Punkt, b: Punkt, flaeche: bool) -> Körper {
    Körper {
        id: id.into(),
        rolle: Rolle::Tragend,
        punkte: Some([a, b]),
        versatz: Some([0.; 3]),
        gelenke: Some([false; 2]),
        b: 0.2,
        h: 0.3,
        flaeche,
        material: "Test".into(),
        e_gpa: 28.,
        nu: Some(0.23),
        ..Default::default()
    }
}
fn last(fall: &str, id: &str, v: Punkt) -> Last {
    Last {
        fall: fall.into(),
        id: id.into(),
        v,
        ..Default::default()
    }
}
/// Streckenlast des Windfalls i auf eine Stütze, abwechselnd in X und Y.
fn wind(i: usize) -> Punkt {
    let q = 0.5 + 0.1 * i as f64;
    if i % 2 == 0 {
        [q, 0., 0.]
    } else {
        [0., q, 0.]
    }
}
/// Vier Stützen, Decke 6 × 4 m mit Öffnung 2 × 2 m und eine Wand. Decke
/// belastet über Knoten, Stützen über Streckenlasten.
fn haus(nutzung: &[[f64; 3]], winde: usize) -> (Plan, System) {
    let p = Plan::neu();
    let (mut s, norm) = crate::norm::tests::haus(nutzung, winde);
    s.name = "Synthetisches Haus".into();
    s.revision = "A".into();
    s.teilung = 1;
    for (i, [x, y]) in [[0., 0.], [6., 0.], [6., 4.], [0., 4.]]
        .into_iter()
        .enumerate()
    {
        s.teile
            .push(teil(&format!("S{i}"), [x, y, 0.], [x, y, 3.], false));
        s.lager.push(Lager {
            ort: [x, y, 0.],
            fix: [true; 6],
            ..Default::default()
        });
    }
    let mut d = teil("D", [0., 0., 3.], [6., 4., 3.], true);
    d.loecher.push([[2., 1., 3.], [4., 3., 3.]]);
    s.teile.push(d);
    s.teile.push(teil("W", [0., 0., 0.], [0., 4., 3.], true));
    s.lasten = vec![
        last("G", "D", [0., 0., -5.]),
        last("G", "S1", [0., 0., -1.5]),
        last("S", "D", [0., 0., -0.8]),
    ];
    for i in 0..nutzung.len() {
        s.lasten
            .push(last(&format!("Q{i}"), "D", [0., 0., -2. - i as f64]));
    }
    for i in 0..winde {
        let fall = format!("W{i:02}");
        s.lasten.push(last(&fall, "S1", wind(i)));
        s.lasten.push(last(&fall, "D", [0., 0., 0.3]));
    }
    s.norm = Some(norm);
    (p, s)
}
/// Von Hand: Decke 6 · 4 − 2 · 2 = 20 m², Stützenlast über 3 m.
fn resultierende(fall: &str) -> Punkt {
    if let Some(i) = fall.strip_prefix('W') {
        let [x, y, _] = wind(i.parse().unwrap());
        return [3. * x, 3. * y, 0.3 * 20.];
    }
    let z = match fall {
        "G" => 5. * 20. + 1.5 * 3.,
        "S" => 0.8 * 20.,
        "Q0" => 2. * 20.,
        "Q1" => 3. * 20.,
        _ => unreachable!(),
    };
    [0., 0., -z]
}
/// Dasselbe Netz mit Faktoren statt einzelner Kombinationslasten.
fn gebuendelt(m: &Netz, kombinationen: &[Kombination]) -> Netz {
    let n = m.basisanzahl;
    let mut q = m.clone();
    q.lasten.retain(|l| l.3 < n);
    for name in &m.faelle[n..] {
        let k = kombinationen.iter().find(|k| &k.name == name).unwrap();
        let mut z = vec![];
        for (i, b) in m.faelle[..n].iter().enumerate() {
            match k.faktoren.get(b) {
                Some(&w) if w != 0. => z.push((i, w)),
                _ => {}
            }
        }
        q.faktoren.push(z);
    }
    q
}
fn werte(f: &Fall) -> Vec<(&'static str, Vec<f64>)> {
    let arme = f
        .armkraefte
        .iter()
        .flat_map(|a| a.am_ende.into_iter().chain(a.am_bezug))
        .collect();
    // Hauptmoment und resultierende Querkraft erst am fertigen Fall.
    let abgeleitet = f
        .mitte
        .iter()
        .flat_map(|v| [fem::schalenwert(v, 8), fem::schalenwert(v, 9)])
        .collect();
    vec![
        ("Weg", f.u.iter().flatten().copied().collect()),
        ("Drehung", f.drehung.iter().flatten().copied().collect()),
        ("Lagerkraft", f.lager.iter().flatten().copied().collect()),
        ("Stabende", f.enden.iter().flatten().copied().collect()),
        ("Schale", f.mitte.iter().flatten().copied().collect()),
        ("Knotenkraft", f.schalen.iter().flatten().copied().collect()),
        ("Versatzarm", arme),
        ("Hauptwert", abgeleitet),
        ("Last", f.last.to_vec()),
        ("Reaktion", f.reaktion.to_vec()),
        ("Spitze", vec![f.spitze().1]),
    ]
}
/// Vergleich je Größe, bezogen auf ihren größten Betrag im direkten Lauf.
fn vergleichen(paare: &[(&Fall, &Fall)]) {
    let mut skala = BTreeMap::<&str, f64>::new();
    for (a, _) in paare {
        for (name, v) in werte(a) {
            let s = skala.entry(name).or_default();
            *s = v.iter().fold(*s, |m, x| m.max(x.abs()));
        }
    }
    for (nr, (a, b)) in paare.iter().enumerate() {
        for ((name, x), (_, y)) in werte(a).into_iter().zip(werte(b)) {
            assert_eq!(x.len(), y.len(), "{name}");
            let grenze = RELATIV * skala[name] + 1e-9;
            for (i, (p, q)) in x.iter().zip(&y).enumerate() {
                assert!(
                    (p - q).abs() <= grenze,
                    "Fall {nr} · {name} {i} · direkt {p}, überlagert {q}"
                );
            }
        }
    }
}
fn knotenlasten(m: &Netz) -> BTreeMap<(usize, usize, usize), f64> {
    let mut v = BTreeMap::new();
    for (i, j, x, k) in m.knotenlasten(|_| true) {
        *v.entry((k, i, j)).or_default() += x;
    }
    v
}
#[test]
fn dreiundsiebzig_kombinationen_direkt_und_ueberlagert() {
    let (p, s) = haus(&[WOHNEN], 2);
    let m = s.netz(&p).unwrap();
    assert_eq!((m.basisanzahl, m.design.len()), (5, 73));
    assert!(m.faktoren.is_empty());
    assert_eq!(m.verfahren(), "78 Fälle einzeln direkt gelöst");
    let kombis: Vec<_> = m.design.iter().map(|f| f.kombi()).collect();
    let q = gebuendelt(&m, &kombis);
    assert_eq!(
        q.verfahren(),
        "5 Basisfälle direkt gelöst, 73 Kombinationen daraus linear überlagert"
    );
    let (a, b) = (knotenlasten(&m), knotenlasten(&q));
    for ort in a.keys().chain(b.keys()) {
        let [x, y] = [&a, &b].map(|v| v.get(ort).copied().unwrap_or(0.));
        assert!((x - y).abs() < 1e-9, "{ort:?} · {x} statt {y}");
    }
    let direkt = fem::rechnen(&m, false).unwrap();
    let ueber = fem::rechnen(&q, false).unwrap();
    assert_eq!(direkt.faelle.len(), ueber.faelle.len());
    assert_eq!(direkt.anzahl, ueber.anzahl);
    let paare: Vec<_> = direkt.faelle.iter().zip(&ueber.faelle).collect();
    vergleichen(&paare);
    assert!(ueber.faelle.iter().all(|f| f.fehler < 1e-5));
    // Lastvergleich zwischen Eingabe, Netz und Lösung für beide Wege.
    let stop = AtomicBool::new(false);
    assert!(Pruefung::neu(&s, &m, &direkt, "Test", &stop).is_ok());
    assert!(Pruefung::neu(&s, &q, &ueber, "Test", &stop).is_ok());
    // Ein falscher Schneefaktor fällt im Lastvergleich auf. Schnee wirkt nur
    // auf die Decke, die Streckenlasten bleiben also stimmig.
    let mut falsch = q.clone();
    let schnee = m.faelle.iter().position(|f| f == "S").unwrap();
    let faktor = falsch.faktoren.iter_mut().flatten().find(|z| z.0 == schnee);
    faktor.unwrap().1 += 0.1;
    let lauf = fem::rechnen(&falsch, false).unwrap();
    let e = Pruefung::neu(&s, &falsch, &lauf, "Test", &stop).err();
    assert!(e.unwrap().contains("widerspricht Faktoren"));
    // Streckenlasten, die nicht zu den Faktoren passen, sperren schon vorher.
    let mut falsch = q.clone();
    falsch.linien.get_mut("S1").unwrap()[5][2] += 0.1;
    assert!(fem::rechnen(&falsch, false).is_err());
}
#[test]
fn versatzarm_direkt_und_ueberlagert() {
    let p = Plan::neu();
    let mut s = System::quelle(&p);
    let mut b = teil("B", [0.; 3], [3., 0., 0.], false);
    b.versatz = Some([0., 0.4, 0.]);
    s.teile.push(b);
    s.lager.push(Lager {
        fix: [true; 6],
        ..Default::default()
    });
    s.arme.push(Anschluss {
        id: "B".into(),
        stelle: Stelle::Anfang,
        ziel: String::new(),
        bezug: Stelle::Global([0.; 3]),
    });
    s.lasten = vec![
        Last {
            punkt: Some([3., 0.4, 0.]),
            ..last("P", "B", [0., 0., -10.])
        },
        last("G", "B", [0., 0., -2.]),
    ];
    s.kombinationen.push(Kombination {
        name: "K".into(),
        faktoren: BTreeMap::from([("P".into(), 1.5), ("G".into(), 1.)]),
    });
    let m = s.netz(&p).unwrap();
    let direkt = fem::rechnen(&m, false).unwrap();
    let ueber = fem::rechnen(&gebuendelt(&m, &s.kombinationen), false).unwrap();
    let paare: Vec<_> = direkt.faelle.iter().zip(&ueber.faelle).collect();
    vergleichen(&paare);
    // Von Hand: 1,5 · 10 + 2 · 3 = 21 kN, Moment um X 21 · 0,4 = 8,4 kNm.
    let k = &ueber.faelle[2];
    assert!((k.lager[0][2] - 21.).abs() < 1e-6);
    assert!((k.armkraefte[0].am_bezug[3] + 8.4).abs() < 1e-6);
}
/// Balken mit Kragarm. G drückt das linke Lager zu, Q hebt es ab.
#[test]
fn abhebendes_lager_rechnet_direkt() {
    let p = Plan::neu();
    let mut s = System::quelle(&p);
    s.teile.push(teil("B", [0.; 3], [6., 0., 0.], false));
    s.lager.push(Lager {
        fix: [false, false, true, false, false, false],
        kontakt: Some([0, 0, 1]),
        ..Default::default()
    });
    s.lager.push(Lager {
        ort: [4., 0., 0.],
        fix: [true, true, true, true, false, true],
        feder: [0., 0., 0., 0., 1e4, 0.],
        ..Default::default()
    });
    s.iteration = Some(Iteration::default());
    s.lasten = vec![
        last("G", "B", [0., 0., -2.]),
        Last {
            punkt: Some([6., 0., 0.]),
            ..last("Q", "B", [0., 0., -20.])
        },
    ];
    s.kombinationen.push(Kombination {
        name: "K".into(),
        faktoren: BTreeMap::from([("G".into(), 1.), ("Q".into(), 1.5)]),
    });
    let m = s.netz(&p).unwrap();
    assert!(m.faktoren.is_empty());
    assert_eq!(
        m.verfahren(),
        "3 Fälle einzeln in Lastschritten gelöst, keine Überlagerung"
    );
    let l = fem::rechnen(&m, false).unwrap();
    let links = m
        .lager
        .iter()
        .position(|&i| m.punkte[i] == [0.; 3])
        .unwrap();
    let r: Vec<_> = l.faelle.iter().map(|f| f.lager[links][2]).collect();
    assert!(r[0] > 1. && r[1].abs() < 1e-6 && r[2].abs() < 1e-6, "{r:?}");
    let summe: f64 = l.faelle[2].lager.iter().map(|k| k[2]).sum();
    assert!((summe - (2. * 6. + 1.5 * 20.)).abs() < 1e-6);
    // Überlagert bliebe links eine Druckkraft stehen, die es nicht gibt.
    assert!((r[0] + 1.5 * r[1] - r[2]).abs() > 1.);
    assert!(fem::rechnen(&gebuendelt(&m, &s.kombinationen), false)
        .err()
        .unwrap()
        .contains("keine Überlagerung"));
    // Mit einem solchen Lager bleibt auch für das Haus die Grenze von 512.
    let (p, mut s) = haus(&[WOHNEN, VERSAMMLUNG], 16);
    s.lager[0].kontakt = Some([0, 0, 1]);
    s.iteration = Some(Iteration::default());
    let e = s.netz(&p).err().unwrap();
    assert!(e.contains("Über 512 Fälle") && e.contains("1096"), "{e}");
}
/// 20 Basisfälle und 1.076 Kombinationen, zusammen 1.096 Rechenfälle.
#[test]
fn haus_mit_1096_faellen() {
    let (p, mut s) = haus(&[WOHNEN, VERSAMMLUNG], 16);
    s.pruefer = "Softwaretest".into();
    s.bestaetigt = s.stand(&p);
    let stop = AtomicBool::new(false);
    let e = crate::arbeit::mit_abbruch(&p, &s, &stop).unwrap();
    let (m, l) = (&e.m, &e.l);
    assert_eq!(
        (m.basisanzahl, m.faktoren.len(), l.faelle.len()),
        (20, 1076, 1096)
    );
    assert!(m.lasten.iter().all(|q| q.3 < 20));
    assert_eq!(
        m.verfahren(),
        "20 Basisfälle direkt gelöst, 1076 Kombinationen daraus linear überlagert"
    );
    // Lagersumme jeder Kombination gleich der von Hand gebildeten Lastsumme.
    for (k, f) in m.design.iter().zip(&l.faelle[20..]) {
        let mut soll = [0.; 3];
        for (name, w) in &k.factors {
            for (a, b) in soll.iter_mut().zip(resultierende(name)) {
                *a += w * b;
            }
        }
        for j in 0..3 {
            let ist: f64 = f.lager.iter().map(|r| r[j]).sum();
            assert!((ist + soll[j]).abs() < 1e-6, "{} · {ist}", k.case);
            assert!((f.last[j] - soll[j]).abs() < 1e-6, "{}", k.case);
        }
        assert!(f.fehler < 1e-5);
    }
    // Stichprobe von 40 Kombinationen, einzeln ohne Überlagerung gelöst.
    let mut t = s.clone();
    t.norm = None;
    t.kombinationen = m.design.iter().step_by(27).map(|f| f.kombi()).collect();
    assert_eq!(t.kombinationen.len(), 40);
    let n = t.netz(&p).unwrap();
    assert!(n.faktoren.is_empty());
    let direkt = fem::rechnen(&n, false).unwrap();
    let paare: Vec<_> = n
        .faelle
        .iter()
        .zip(&direkt.faelle)
        .map(|(name, f)| {
            let i = m.faelle.iter().position(|x| x == name).unwrap();
            (f, &l.faelle[i])
        })
        .collect();
    vergleichen(&paare);
    // Unabhängig davon K · u = f mit neu aufgebauter Steifigkeit und Last.
    // Ein reiner Windfall ohne G passt zu keiner Kombination.
    for i in [20, 500, 1095] {
        assert!(fem::knickbasis(m, i, &l.faelle[i], &stop).is_ok());
        assert!(fem::knickbasis(m, i, &l.faelle[19], &stop).is_err());
    }
}
#[test]
fn bericht_nennt_das_verfahren() {
    let p = Plan::neu();
    let mut stand = Stand::neu(&p);
    let mut s = System::quelle(&p);
    s.teile.push(teil("B", [0.; 3], [6., 0., 0.], false));
    s.lager.push(Lager {
        fix: [true, true, true, true, false, false],
        ..Default::default()
    });
    s.lager.push(Lager {
        ort: [6., 0., 0.],
        fix: [false, true, true, false, false, false],
        ..Default::default()
    });
    s.lasten = vec![last("G", "B", [0., 0., -2.]), last("Q", "B", [0., 0., -3.])];
    s.kombinationen = (1..=511)
        .map(|i| Kombination {
            name: format!("K{i:03}"),
            faktoren: BTreeMap::from([("G".into(), 1.), ("Q".into(), 0.01 * i as f64)]),
        })
        .collect();
    s.pruefer = "Softwaretest".into();
    // 513 Fälle liegen gerade über der direkten Grenze, 512 noch nicht.
    let mut bericht = |n: usize| {
        let mut s = s.clone();
        s.kombinationen.truncate(n);
        s.bestaetigt = s.stand(&p);
        stand.system = s;
        crate::arbeit::erneut(&p, &stand).unwrap()
    };
    assert_eq!(
        bericht(510)["caseMethod"],
        "512 Fälle einzeln direkt gelöst"
    );
    let b = bericht(511);
    assert_eq!(
        b["caseMethod"],
        "2 Basisfälle direkt gelöst, 511 Kombinationen daraus linear überlagert"
    );
    // Von Hand: 6 · (2 + 5,11 · 3) = 103,98 kN.
    let r = b["results"][512]["reaktion"][2].as_f64().unwrap();
    assert!((r - 103.98).abs() < 1e-6, "{r}");
}
