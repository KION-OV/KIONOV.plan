//! Kleiner Raum 6 × 8 m mit Mittelwand bei y 4. Balken spannen von Nord nach
//! Süd, G 2,0 und Q 1,5 kN/m². Sollwerte von Hand vor dem ersten Lauf:
//! vorher Mittelwand 48 / 36 kN, je Meter 14 kN. Entfallen 2 m davon, sind das
//! 16 / 12 kN. Mit Abfangungen bei y 3,4 und 4,6 trägt jede 2,3 m · 2 m =
//! 4,6 m², also 9,2 / 6,9 kN. Die Wandreste behalten 32 / 24 kN.
use super::*;
use crate::{
    plan::{Bezug, Geschoss},
    ueberschlag::Balkenlage,
};

fn teil(token: &str, art: &str, s: [P2; 2]) -> Bauteil {
    let p = |q: P2| Pt { x: q[0], y: q[1] };
    Bauteil {
        token: token.into(),
        fach: Default::default(),
        art: art.into(),
        geschoss: 0,
        a: p(s[0]),
        b: p(s[1]),
        dicke: 0.24,
        hoehe: 2.6,
        bezug: None,
    }
}
fn haus(holz: bool) -> (Plan, Vorgaben) {
    let geschoss = |i: usize| Geschoss {
        kennung: format!("g{i}"),
        ffb: i as f64 * 2.9,
        licht: 2.6,
        aufbau: 0.,
        bodenlagen: None,
        platte: format!("platte{i}"),
        mitte: 0.,
        oben: 0.,
        dachgruppe: None,
    };
    let mut decke = teil("platte1", "Decke", [[0., 0.], [6., 8.]]);
    decke.geschoss = 1;
    decke.fach.kontur = vec![[0., 0., 0.], [6., 0., 0.], [6., 8., 0.], [0., 8., 0.]];
    let bezug = Bezug {
        projekt_id: "p".into(),
        revision: "0".into(),
        digest: String::new(),
        beispiel: true,
    };
    let p = Plan {
        geschosse: vec![geschoss(0), geschoss(1)],
        teile: vec![
            teil("nord", "Wand", [[0., 0.], [6., 0.]]),
            teil("mitte", "Wand", [[0., 4.], [6., 4.]]),
            teil("sued", "Wand", [[0., 8.], [6., 8.]]),
            decke,
        ],
        ..Plan::lokaler_stand(bezug)
    };
    let mut v = Vorgaben { ersatz: "A2".into(), ..Default::default() };
    v.tragend.extend(["nord", "mitte", "sued"].map(String::from));
    v.aufbau.insert("platte1".into(), 1.);
    if holz {
        let lage = Balkenlage {
            richtung: std::f64::consts::FRAC_PI_2,
            gewicht: 1.,
            breite: 0.1,
            hoehe: 0.2,
            abstand: 0.625,
            balken: vec![],
            wechsel: vec![],
        };
        v.balken.insert("platte1".into(), lage);
    }
    (p, v)
}
/// Die Mittelwand entfällt zwischen x 2 und 4, danach liegt dort ein Träger.
fn lauf(holz: bool, y: &[f64]) -> Vergleich {
    mit_gewicht(holz, y, None)
}
fn mit_gewicht(holz: bool, y: &[f64], eigengewicht_kn_m: Option<f64>) -> Vergleich {
    let (p, v) = haus(holz);
    let (mut q, mut w) = (p.clone(), v.clone());
    q.teile.retain(|t| t.token != "mitte");
    q.teile.push(teil("mitte", "Wand", [[0., 4.], [2., 4.]]));
    q.teile.push(teil("rest", "Wand", [[4., 4.], [6., 4.]]));
    q.teile.push(teil("neu", "Träger", [[2., 4.], [4., 4.]]));
    w.tragend.insert("rest".into());
    let abfangungen = y.iter().enumerate().map(|(i, &y)| Abfangung {
        kennung: format!("AB-{i}"),
        eigengewicht_kn_m,
        geschoss: 0,
        linie: [[2., y], [4., y]],
    });
    let u = Umbau {
        vorher: (&p, &v),
        nachher: (&q, &w),
        reste: [("mitte".to_string(), vec![[[0., 4.], [2., 4.]], [[4., 4.], [6., 4.]]])].into(),
        abfangungen: abfangungen.collect(),
    };
    vergleichen(&u, Some(&Speicher::default()), &AtomicBool::new(false)).unwrap().unwrap()
}
#[track_caller]
fn nah(ist: P2, soll: P2) {
    for i in 0..2 {
        assert!((ist[i] - soll[i]).abs() <= 0.005 * soll[i].max(1.), "{ist:?} statt {soll:?}");
    }
}
fn kraft(v: &Vergleich, s: usize, token: &str) -> P2 {
    let alle = auflagerkraefte(&v.staende[s].ergebnis.decken[0]);
    let da = alle.iter().filter(|(k, _)| stamm(k) == token);
    da.fold([0.; 2], |s, (_, f)| [s[0] + f[0], s[1] + f[1]])
}

#[test]
fn str09_eigengewicht_nur_am_fuss() {
    let v = mit_gewicht(true, &[3.4, 4.6], Some(1.25));
    for a in &v.abfangungen {
        nah(a.kraft.unwrap(), [9.2 + 2. * 1.25, 6.9]);
    }
    nah(v.staende[1].ergebnis.decken[0].reaktion, [96., 72.]);
}

#[test]
fn drei_zustaende_bleiben_im_gleichgewicht() {
    let v = lauf(true, &[3.4, 4.6]);
    assert!(v.luecken.is_empty(), "{:?}", v.luecken);
    nah(kraft(&v, 0, "mitte"), [48., 36.]);
    nah(kraft(&v, 1, "mitte"), [32., 24.]);
    nah(kraft(&v, 1, "nord"), [22.8, 17.1]);
    nah(kraft(&v, 2, "neu"), [16., 12.]);
    for a in &v.abfangungen {
        nah(a.kraft.unwrap(), [9.2, 6.9]);
    }
    for s in &v.staende {
        let d = &s.ergebnis.decken[0];
        nah(d.last, [96., 72.]);
        nah(d.reaktion, [96., 72.]);
    }
    // Im Endzustand gibt es die Abfangung nicht.
    let nachher = auflagerkraefte(&v.staende[2].ergebnis.decken[0]);
    assert!(nachher.keys().all(|k| abfangung(k).is_none()));
}

#[test]
fn fehlende_abfangung_wird_gefunden() {
    let v = lauf(true, &[]);
    assert_eq!(v.luecken.len(), 1);
    let l = &v.luecken[0];
    assert!((l.laenge - 2.).abs() < 1e-6 && !l.einseitig && l.token == "mitte");
    nah(l.last.unwrap(), [16., 12.]);
    assert_eq!(l.vorschlag.len(), 2);
    assert_eq!(v.unguenstig, Zustand::Waehrend);
    assert!((v.staende[1].spannweite - 8.).abs() < 1e-6);
    // Die Summe stimmt auch hier, sie deckt den Mangel nicht auf.
    nah(v.staende[1].ergebnis.decken[0].reaktion, [96., 72.]);
}

#[test]
fn eine_seite_genuegt_nicht() {
    let v = lauf(true, &[3.4]);
    assert_eq!(v.luecken.len(), 1);
    assert!(v.luecken[0].einseitig);
    assert_eq!(v.luecken[0].vorschlag.len(), 1);
    // Weiter weg als die Suchgrenze zählt eine Abfangung nicht.
    assert!(!lauf(true, &[2.5, 5.5]).luecken.is_empty());
}

#[test]
fn bestandsbeton_bekommt_keine_auslastung() {
    let v = lauf(false, &[3.4, 4.6]);
    assert_eq!(v.bestandsbeton, ["platte1"]);
    assert!(v.staende[..2].iter().all(|s| s.auslastung.is_none()));
    for s in &v.staende {
        let d = &s.ergebnis.decken[0];
        assert!((d.last[0] - d.reaktion[0]).abs() < 1e-3 * d.last[0]);
    }
}

#[test]
fn str09_deckenausschnitt_und_durchbruch_allein() {
    let (p, v) = haus(true);
    let mut ziel = p.clone();
    let i = ziel.index("platte1").unwrap();
    ziel.teile[i].fach.aussparungen.push(vec![[1., 1., 0.], [1., 2., 0.], [2., 2., 0.], [2., 1., 0.]]);
    let u = Umbau { vorher: (&p, &v), nachher: (&ziel, &v), reste: BTreeMap::new(), abfangungen: vec![] };
    let stop = AtomicBool::new(false);
    let r = vergleichen(&u, Some(&Speicher::default()), &stop).unwrap().unwrap();
    assert!(r.eingriffe[0].contains("platte1"));
    assert!(r.geschosse.contains(&0));
    nah(r.staende[0].ergebnis.decken[0].last, [96., 72.]);
    for s in &r.staende[1..] {
        let d = &s.ergebnis.decken[0];
        assert!(d.offen.is_none(), "{:?}", d.offen);
        nah(d.last, [94., 70.5]);
    }
    let u = Umbau { nachher: (&p, &v), ..u };
    let r = mit_durchbruechen(&u, None, &stop, &[0].into()).unwrap().unwrap();
    assert!(r.geschosse.contains(&0));
}

#[test]
fn ohne_eingriff_gibt_es_keinen_vergleich() {
    let (p, v) = haus(true);
    let u = Umbau {
        vorher: (&p, &v),
        nachher: (&p, &v),
        reste: BTreeMap::new(),
        abfangungen: vec![],
    };
    assert!(vergleichen(&u, None, &AtomicBool::new(false)).unwrap().is_none());
}

/// STR-09: Eine Wand auf der Decke geht nach ihrem genauen Hebel an die
/// Auflager. 10 kN/m bei y 1 im Feld von 4 m: Nord 3/4, Mitte 1/4.
#[test]
fn wandlast_geht_nach_dem_hebel() {
    let (mut p, mut v) = haus(true);
    let mut w = teil("oben", "Wand", [[0., 1.], [6., 1.]]);
    w.geschoss = 1;
    p.teile.push(w);
    v.wandgewicht.insert("oben".into(), 10. / 2.6);
    let e = ueberschlag::rechnen(&p, &v, &Speicher::default(), &AtomicBool::new(false));
    let e = e.unwrap().unwrap();
    let f = auflagerkraefte(&e.decken[0]);
    nah(f["nord"], [24. + 45., 18.]);
    nah(f["mitte"], [48. + 15., 36.]);
    nah(f["sued"], [24., 18.]);
}
