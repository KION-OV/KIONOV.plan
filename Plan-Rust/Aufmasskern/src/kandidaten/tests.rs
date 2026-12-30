use super::ausgleich::{Kreis, Zylinder};
use super::beispiel::*;
use super::*;

const T: f64 = 0.008;
fn finde(szene: &Szene) -> Befund {
    let p = szene.punkte();
    let f = crate::flaechen::detect(&p, T, 24, || Ok(())).unwrap();
    let b = suche(&p, &f, T, || Ok(())).unwrap();
    for k in &b.kandidaten {
        println!(
            "{} {:?} {:?} → {:?} · angenommen {:.2} · {:?}",
            k.klasse.name(),
            k.querschnitt,
            szene.raum(k.anfang()),
            szene.raum(k.ende()),
            k.angenommen(),
            k.hinweise
        );
        k.pruefe().unwrap();
    }
    for o in &b.offen {
        println!("offen {:?} · {}", szene.raum(o.ort), o.grund);
    }
    b
}
fn von(b: &Befund, klasse: Klasse) -> Vec<&Kandidat> {
    b.kandidaten.iter().filter(|k| k.klasse == klasse).collect()
}
fn nahe(a: f64, b: f64, spiel: f64) {
    assert!((a - b).abs() <= spiel, "{a} statt {b} ± {spiel}");
}
fn rechteck(k: &Kandidat) -> (Mass, Mass) {
    match k.querschnitt {
        Querschnitt::Rechteck { breite, tiefe } => (breite, tiefe),
        Querschnitt::Rund { .. } => panic!("Rechteck erwartet"),
    }
}
fn rund(k: &Kandidat) -> Mass {
    match k.querschnitt {
        Querschnitt::Rund { durchmesser } => durchmesser,
        Querschnitt::Rechteck { .. } => panic!("Kreis erwartet"),
    }
}
fn liste(k: &Kandidat, herkunft: Herkunft) -> Vec<&Abschnitt> {
    k.abschnitte
        .iter()
        .filter(|a| a.herkunft == herkunft)
        .collect()
}
/// Vergleicht alle Bauteile der Szene mit ihren eingebauten Sollmaßen.
fn vollstaendig(szene: &Szene, spiel: f64) {
    let b = finde(szene);
    let stuetzen = von(&b, Klasse::Stuetze);
    assert_eq!(stuetzen.len(), 2);
    let eckig = stuetzen
        .iter()
        .find(|k| matches!(k.querschnitt, Querschnitt::Rechteck { .. }))
        .unwrap();
    let (breite, tiefe) = rechteck(eckig);
    nahe(breite.wert, STUETZE[2], spiel);
    nahe(tiefe.wert, STUETZE[3], 2. * spiel);
    // Zwei gegenüberliegende Seiten sind sichtbar, die Rückseite nicht.
    assert_eq!(breite.herkunft, Herkunft::Gemessen);
    assert_eq!(tiefe.herkunft, Herkunft::Abgeleitet);
    assert!(tiefe.unsicherheit > breite.unsicherheit);
    let fuss = szene.raum(eckig.anfang());
    nahe(fuss[0], STUETZE[0], 2. * spiel);
    nahe(fuss[1], STUETZE[1], 2. * spiel);
    nahe(fuss[2], 0., spiel);
    nahe(eckig.laenge(), HOEHE, 2. * spiel);
    let drehung = eckig.richtung[1].atan2(eckig.richtung[0]).to_degrees();
    nahe(drehung, DREHUNG + STUETZE[4], 1.);

    let runde = stuetzen
        .iter()
        .find(|k| matches!(k.querschnitt, Querschnitt::Rund { .. }))
        .unwrap();
    nahe(rund(runde).wert, RUND[2], spiel);
    let fuss = szene.raum(runde.anfang());
    nahe(fuss[0], RUND[0], spiel);
    nahe(fuss[1], RUND[1], spiel);
    // Der Schaft fehlt zwischen 1,0 und 1,5 m und bleibt dort Annahme.
    nahe(runde.angenommen(), 0.5, 0.06);

    let balken = von(&b, Klasse::Unterzug);
    assert_eq!(balken.len(), 1);
    let (breite, tiefe) = rechteck(balken[0]);
    nahe(breite.wert, UNTERZUG[1] - UNTERZUG[0], spiel);
    nahe(tiefe.wert, UNTERZUG[2], spiel);
    nahe(balken[0].laenge(), BREITE, 0.05);
    let mitte = (UNTERZUG[0] + UNTERZUG[1]) / 2.;
    nahe(szene.raum(balken[0].anfang())[1], mitte, 2. * spiel);
    nahe(szene.raum(balken[0].ende())[1], mitte, 2. * spiel);

    let rohre = von(&b, Klasse::Leitung);
    assert_eq!(rohre.len(), 3);
    let fall = rohre.iter().find(|k| k.richtung[2] > 0.99).unwrap();
    nahe(rund(fall).wert, FALLROHR[2], spiel);
    assert_eq!(fall.alternativen, vec![Klasse::Stuetze]);
    let waagrecht = |z: f64| {
        *rohre
            .iter()
            .find(|k| k.richtung[2].abs() < 0.05 && (szene.raum(k.anfang())[2] - z).abs() < 0.015)
            .unwrap()
    };
    let offen_verlegt = waagrecht(ROHR[1] + 0.06);
    nahe(offen_verlegt.angenommen(), 0., 1e-9);
    verdeckt_bleibt_annahme(szene, waagrecht(ROHR[1]), spiel);

    // Nische und Schrank sind weder Stütze noch Unterzug.
    assert!(b.offen.iter().any(|o| {
        let [x, y, _] = szene.raum(o.ort);
        (0.7..1.7).contains(&x) && y < 0.1
    }));
}
fn verdeckt_bleibt_annahme(szene: &Szene, k: &Kandidat, spiel: f64) {
    nahe(rund(k).wert, ROHR[2], spiel);
    nahe(k.angenommen(), VERDECKT[1] - VERDECKT[0], 0.06);
    let luecken = liste(k, Herkunft::Angenommen);
    assert_eq!(luecken.len(), 1);
    assert_eq!(luecken[0].punkte, 0);
    nahe(szene.raum(luecken[0].von)[0], VERDECKT[0], 0.03);
    nahe(szene.raum(luecken[0].bis)[0], VERDECKT[1], 0.03);
    for a in liste(k, Herkunft::Gemessen) {
        let [x0, x1] = [szene.raum(a.von)[0], szene.raum(a.bis)[0]];
        assert!(x1 <= VERDECKT[0] + 0.03 || x0 >= VERDECKT[1] - 0.03);
    }
    assert!(k.hinweise.iter().any(|h| h.contains("angenommen")));
}

#[test]
fn technikraum_mit_luecken_und_stoerpunkten() {
    vollstaendig(&Szene::default(), 0.005);
}
#[test]
fn doppeltes_rauschen_und_viele_stoerpunkte() {
    vollstaendig(
        &Szene {
            rauschen: 0.006,
            ausreisser: 4000,
            ..Szene::default()
        },
        0.008,
    );
}
#[test]
fn grosse_koordinaten_aendern_das_ergebnis_nicht() {
    vollstaendig(
        &Szene {
            ursprung: [38_443_122.4, 5_149_387.1, 262.13],
            ..Szene::default()
        },
        0.005,
    );
}
#[test]
fn ohne_decke_bleiben_stuetzen_und_unterzuege_offen() {
    let szene = Szene {
        decke: false,
        ..Szene::default()
    };
    let b = finde(&szene);
    assert!(von(&b, Klasse::Stuetze).is_empty());
    assert!(von(&b, Klasse::Unterzug).is_empty());
    assert!(b.offen.iter().any(|o| o.grund.contains("Boden und Decke")));
    assert!(von(&b, Klasse::Leitung).iter().any(|k| k.angenommen() > 1.));
}
#[test]
fn haengender_kanal_wird_kein_unterzug() {
    let szene = Szene {
        kanal: true,
        ..Szene::default()
    };
    let b = finde(&szene);
    assert_eq!(von(&b, Klasse::Unterzug).len(), 1);
    assert!(b.offen.iter().any(|o| o.grund.contains("Kanal")));
}
#[test]
fn unterbrochener_unterzug_behaelt_die_luecke_als_annahme() {
    let szene = Szene {
        balkenluecke: Some([2.4, 3.4]),
        ..Szene::default()
    };
    let b = finde(&szene);
    let balken = von(&b, Klasse::Unterzug);
    assert_eq!(balken.len(), 1);
    nahe(balken[0].angenommen(), 1., 0.1);
    assert_eq!(liste(balken[0], Herkunft::Angenommen).len(), 1);
    assert_eq!(liste(balken[0], Herkunft::Gemessen).len(), 2);
}

/// Von Hand nachvollziehbar: acht Punkte auf einem Kreis um (2, 3) mit
/// Radius 0,15 m und dieselben Punkte auf einem Rohr entlang der X-Achse.
#[test]
fn ausgleich_trifft_kreis_und_zylinder_genau() {
    let q = (0..8)
        .map(|i| {
            let (s, c) = (f64::from(i) * 45.).to_radians().sin_cos();
            [2. + 0.15 * c, 3. + 0.15 * s]
        })
        .collect::<Vec<_>>();
    let k = Kreis::neu(&q, 8).unwrap();
    nahe(k.m[0], 2., 1e-9);
    nahe(k.m[1], 3., 1e-9);
    nahe(k.r, 0.15, 1e-9);
    let p = (0..5)
        .flat_map(|j| {
            q.iter()
                .map(move |q| V::new(f64::from(j) * 0.1, q[0], q[1]))
        })
        .collect::<Vec<_>>();
    let ids = (0..p.len()).collect::<Vec<_>>();
    // Anfangswerte absichtlich daneben.
    let achse = V::new(1., 0.02, -0.01).normalize();
    let z = Zylinder::neu(&p, &ids, V::new(0.2, 2.005, 2.996), achse, 0.14, 8).unwrap();
    nahe(z.r, 0.15, 1e-7);
    nahe(z.d.x, 1., 1e-9);
    nahe(z.rms, 0., 1e-7);
    assert!(Kreis::neu(&q[..5], 8).is_none());
}
/// Felder von 5 cm, Punkte bis 0,20 und ab 0,50 m. Dazwischen fehlen fünf
/// Felder, also bleibt ein Stück von rund 30 cm ohne Messung.
#[test]
fn luecke_zwischen_laeufen_wird_eigener_abschnitt() {
    let mut s = (0..=20).map(|i| f64::from(i) * 0.01).collect::<Vec<_>>();
    s.extend((50..=70).map(|i| f64::from(i) * 0.01));
    let l = laeufe(&s, 0.05);
    assert_eq!(l.len(), 2);
    let a = abschnitte(&l, |x| [x, 0., 0.]);
    assert_eq!(a.len(), 3);
    assert_eq!(a[1].herkunft, Herkunft::Angenommen);
    assert_eq!(a[1].punkte, 0);
    assert!(a[1].laenge() > 0.29 && a[1].laenge() < 0.37);
    assert_eq!(a[0].bis, a[1].von);
    assert_eq!(a[1].bis, a[2].von);
    // Eine Lücke bis zwei Felder gilt noch als Punktabstand.
    let eng = [0., 0.01, 0.02, 0.16, 0.17, 0.18];
    assert_eq!(laeufe(&eng, 0.05).len(), 1);
}
fn rohr() -> Kandidat {
    Kandidat {
        klasse: Klasse::Leitung,
        alternativen: vec![],
        querschnitt: Querschnitt::Rund {
            durchmesser: Mass {
                wert: 0.028,
                unsicherheit: 0.002,
                herkunft: Herkunft::Gemessen,
            },
        },
        richtung: [1., 0., 0.],
        abschnitte: abschnitte(
            &[
                Lauf {
                    zellen: [0, 19],
                    von: 0.,
                    bis: 1.,
                    n: 2,
                },
                Lauf {
                    zellen: [40, 59],
                    von: 2.,
                    bis: 3.,
                    n: 1,
                },
            ],
            |x| [x, 0., 0.],
        ),
        boden: None,
        decke: None,
        rms: 0.001,
        punkte: vec![3, 5, 9],
        hinweise: vec![],
    }
}
#[test]
fn verdecktes_stueck_laesst_sich_nicht_als_gemessen_ausgeben() {
    let gut = rohr();
    gut.pruefe().unwrap();
    nahe(gut.laenge(), 3., 1e-12);
    nahe(gut.angenommen(), 1., 1e-12);
    let mut k = gut.clone();
    k.abschnitte[1].herkunft = Herkunft::Gemessen;
    assert!(k.pruefe().is_err());
    k = gut.clone();
    k.abschnitte[1].punkte = 2;
    assert!(k.pruefe().is_err());
    k = gut.clone();
    k.abschnitte.remove(1);
    assert!(k.pruefe().is_err());
    k = gut.clone();
    k.punkte = vec![3, 3, 9];
    assert!(k.pruefe().is_err());
    let text = serde_json::to_string(&gut).unwrap();
    assert_eq!(serde_json::from_str::<Kandidat>(&text).unwrap(), gut);
    assert!(text.contains("\"angenommen\""));
}
#[test]
fn eingaben_und_abbruch() {
    let p = (1..=30)
        .map(|row| Point {
            xyz: [row as f64, 0., 0.],
            rgb: None,
            row,
            scan: 0,
        })
        .collect::<Vec<_>>();
    assert!(suche(&p, &[], 0.05, || Ok(())).is_err());
    assert!(suche(&[], &[], T, || Ok(())).is_err());
    assert_eq!(
        suche(&p, &[], T, || Err("Abbruch".into())),
        Err("Abbruch".into())
    );
    let mut doppelt = p.clone();
    doppelt[1].row = 1;
    assert!(suche(&doppelt, &[], T, || Ok(())).is_err());
    let b = suche(&p, &[], T, || Ok(())).unwrap();
    assert!(b.kandidaten.is_empty());
    assert_eq!(b.offen.len(), 1);
}

#[test]
fn lauf_podest_first_traufen_und_offene_front() {
    let mut punkte = vec![];
    let mut faces = vec![];
    let mut feld = |o: V, u: V, v: V| {
        let start = punkte.len();
        for x in 0..=12 {
            for y in 0..=20 {
                let p = o + u * (x as f64 / 12.) + v * (y as f64 / 20.);
                punkte.push(Point {
                    xyz: p.into(),
                    row: punkte.len() as u64 + 1,
                    rgb: None,
                    scan: 0,
                });
            }
        }
        let n = start as u64 + 1;
        faces.push(
            crate::flaechen::from_three(&punkte[start..], [n, n + 20, n + 252], 0.005).unwrap(),
        );
    };
    for i in 0..5 {
        feld(
            V::new(i as f64 * 0.28, 0., (i + 1) as f64 * 0.18),
            V::x() * if i == 4 { 1.2 } else { 0.28 },
            V::y(),
        );
    }
    feld(V::new(0., 0., 3.), V::new(3., 0., 2.), V::y() * 8.);
    feld(V::new(3., 0., 5.), V::new(3., 0., -2.), V::y() * 8.);
    feld(V::new(2., 4., 0.2), V::x() * 1.25, V::z() * 0.6);
    let b = suche(&punkte, &faces, 0.005, || Ok(())).unwrap();
    let t = von(&b, Klasse::Treppe)[0];
    assert_eq!(t.abschnitte.len(), 5);
    assert!((t.abschnitte[4].laenge() - 1.2).abs() < 1e-6);
    assert_eq!(t.punkte.len(), 5 * 273);
    let d = von(&b, Klasse::Dach)[0];
    assert!((d.abschnitte[0].bis[2] - 5.).abs() < 1e-6);
    assert!((d.laenge() - 2. * 13f64.sqrt()).abs() < 1e-6);
    let f = von(&b, Klasse::Front)[0];
    assert_eq!(f.alternativen, vec![Klasse::Heizkoerper, Klasse::Sanitaer]);
    let ohne = suche(&punkte, &faces[..6], 0.005, || Ok(())).unwrap();
    assert!(von(&ohne, Klasse::Dach).is_empty());
    assert!(ohne.offen.iter().any(|o| o.grund.contains("First")));
}
