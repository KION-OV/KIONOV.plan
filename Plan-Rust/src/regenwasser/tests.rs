//! REG-01 · Abnahme am L-Haus aus BIM-13. Die Sollwerte sind von Hand
//! gerechnet, siehe Plan-Rust/Test/REG-01/Dachentwaesserung.md. Regenspende
//! und Abflussbeiwerte sind frei gewählte Prüfwerte ohne Normbezug.
use super::rechenstand::{auswerten, Auswertung, VERFAHREN};
use super::*;
use crate::baukoerper::dach::{Ablauf, Dach, Form, Kante, Teil, FLACH, TYPEN};
use crate::detail::Book;
use crate::rechnung::{Rechenstand, Zustand};

mod agent; // KI-10
mod bedienung;
mod grenzfall;
mod speicher; // REG-02
mod verbund; // REG-04
mod versickerung; // REG-03

fn pt(x: f64, y: f64) -> Pt {
    Pt::new(x, y)
}
fn near(a: f64, b: f64, tol: f64) {
    assert!((a - b).abs() < tol, "{a} != {b}");
}
fn beleg() -> Beleg {
    Beleg {
        quelle: "Synthetischer Prüfwert".into(),
        stand: "REG-01".into(),
    }
}
fn regen(spende: f64) -> Regen {
    Regen {
        spende,
        dauer: 5.,
        beleg: beleg(),
    }
}
fn ablauf(id: &str, x: f64, y: f64) -> Ablauf {
    Ablauf {
        id: id.into(),
        name: format!("Ablauf {id}"),
        ort: pt(x, y),
        durchmesser: None,
    }
}
fn rinne(id: &str, dach: &str, traufen: &[(usize, usize)], ablaeufe: &[&str]) -> Rinne {
    Rinne {
        id: id.into(),
        name: format!("Rinne {id}"),
        dach: dach.into(),
        traufen: traufen
            .iter()
            .map(|&(teil, kante)| Traufe { teil, kante })
            .collect(),
        ablaeufe: ablaeufe.iter().map(|a| a.to_string()).collect(),
        masse: Default::default(),
    }
}
fn fallrohr(id: &str, ablaeufe: &[&str]) -> Fallrohr {
    Fallrohr {
        id: id.into(),
        name: format!("Fallrohr {id}"),
        ablaeufe: ablaeufe.iter().map(|a| a.to_string()).collect(),
        ziel: Some(Ziel::Einleitung {
            name: "Übergabeschacht".into(),
        }),
        masse: Default::default(),
    }
}
fn beiwert(d: &Dach, wert: f64) -> (String, Beiwert) {
    let b = Beiwert {
        wert,
        typ: d.typ.clone(),
        beleg: beleg(),
    };
    (d.id.clone(), b)
}
/// Buch mit Dächern ohne erzeugte Dachkörper. Die Auswertung liest nur `Dach`.
fn buch(daecher: Vec<Dach>) -> Book {
    let mut b = Book::default();
    let level = b.identity.part("storey", 0);
    for mut d in daecher {
        d.level = level.clone();
        b.volumes
            .fit
            .get_or_insert_with(Default::default)
            .daecher
            .push(d);
    }
    b
}
/// Haupthaus 8 × 8 m als Walm, Anbau 4 × 6 m als Sattel, um 2 m hinter die
/// Hausfront gesetzt. Traufe 3 m, 35°, Überstand 0,5 m.
fn l_dach() -> Dach {
    let t = Kante::Traufe;
    Dach {
        id: "dach-l".into(),
        name: "Dach 1".into(),
        level: "0".into(),
        traufe: 3.,
        ueberstand: 0.5,
        typ: TYPEN[0].key.into(),
        form: Form::Kombiniert,
        umriss: vec![
            pt(0., 0.),
            pt(8., 0.),
            pt(8., 2.),
            pt(12., 2.),
            pt(12., 8.),
            pt(0., 8.),
        ],
        teile: vec![
            Teil {
                ring: vec![pt(0., 0.), pt(8., 0.), pt(8., 8.), pt(0., 8.)],
                kanten: vec![t; 4],
                neigung: 35.,
                profil: None,
            },
            Teil {
                ring: vec![pt(4., 2.), pt(12., 2.), pt(12., 8.), pt(4., 8.)],
                kanten: vec![t, Kante::Giebel, t, Kante::Anschluss],
                neigung: 35.,
                profil: None,
            },
        ],
        gauben: Vec::new(),
        ablaeufe: vec![
            ablauf("a-sw", -0.5, -0.5),
            ablauf("a-so", 12.5, 1.5),
            ablauf("a-nw", -0.5, 8.5),
            ablauf("a-no", 12.5, 8.5),
        ],
        flaechen: Vec::new(),
        waende: false,
        attika: None,
        traufholz: Default::default(),
    }
}
/// L-Haus mit vier Rinnen und vier Fallrohren, 300 l/(s·ha) und C = 0,9.
fn l_haus() -> Book {
    let d = l_dach();
    let c = beiwert(&d, 0.9);
    let mut b = buch(vec![d]);
    b.regenwasser = Entwaesserung {
        revision: 1,
        regen: Some(regen(300.)),
        beiwerte: BTreeMap::from([c]),
        rinnen: vec![
            rinne("sued", "dach-l", &[(0, 0)], &["a-sw"]),
            rinne("ost", "dach-l", &[(0, 1), (1, 0)], &["a-so"]),
            rinne("nord", "dach-l", &[(0, 2), (1, 2)], &["a-nw", "a-no"]),
            rinne("west", "dach-l", &[(0, 3)], &["a-nw"]),
        ],
        fallrohre: ["sw", "so", "nw", "no"]
            .iter()
            .map(|a| fallrohr(&format!("rohr-{a}"), &[format!("a-{a}").as_str()]))
            .collect(),
        ..Default::default()
    };
    b.regenwasser.pruefe().unwrap();
    b
}
fn frisch(b: &Book) -> (Auswertung, Rechenstand) {
    let mut s = Rechenstand::default();
    let a = auswerten(b, &mut s).unwrap();
    (a, s)
}
/// Sollflächen je Ablauf in der Reihenfolge sw, so, nw, no.
const SOLL: [f64; 4] = [20.25, 28.125, 37.875, 22.75];

/// Im Planblatt zählt y nach unten, Norden liegt oben.
#[test]
fn fliessrichtung_heisst_wie_im_grundriss_sichtbar() {
    use super::vorgang::planrichtung;
    for (x, y, name) in [
        (0., -1., "oben"),
        (0., 1., "unten"),
        (1., 0., "rechts"),
        (-1., 0., "links"),
        (1., -1., "rechts oben"),
        (-1., 1., "links unten"),
    ] {
        assert_eq!(planrichtung(pt(x, y)), name);
    }
}

#[test]
fn teilflaechen_und_abfluesse_summieren_sich_bis_zum_fallrohr() {
    let b = l_haus();
    let (a, s) = frisch(&b);
    // Grundfläche von Hand: 9 × 9 m Haupthaus und 4 × 7 m Anbau.
    near(a.netz.grund(), 81. + 28., 1e-6);
    assert_eq!(a.fallrohre.len(), 4);
    for (f, soll) in a.fallrohre.iter().zip(SOLL) {
        near(f.grund.unwrap(), soll, 1e-6);
        near(f.wirksam.unwrap(), soll * 0.9, 1e-6);
        // 300 l/(s·ha) sind 0,03 l/(s·m²).
        near(f.abfluss.unwrap(), soll * 0.9 * 0.03, 1e-6);
        assert_eq!(f.meldung, None);
    }
    near(a.fallrohre[1].abfluss.unwrap(), 0.759375, 1e-6);
    let q: f64 = a.fallrohre.iter().map(|f| f.abfluss.unwrap()).sum();
    near(q, 2.943, 1e-6);
    // Die Anteile jeder Teilfläche ergeben die Teilfläche.
    for (i, t) in a.netz.teilflaechen.iter().enumerate() {
        let teile: f64 = a
            .netz
            .anteile
            .iter()
            .filter(|x| x.flaeche == i)
            .map(|x| x.grund)
            .sum();
        near(teile, t.grund, 1e-9);
        near(t.geneigt, t.grund / 35f64.to_radians().cos(), 1e-9);
    }
    for schritt in ["dach/dach-l", "bilanz"] {
        near(s.wert(&format!("{schritt}.grund")).unwrap(), 109., 1e-6);
        near(
            s.wert(&format!("{schritt}.zugeordnet")).unwrap(),
            109.,
            1e-6,
        );
        assert_eq!(s.wert(&format!("{schritt}.offen")), Some(0.));
    }
    assert!(a.netz.befunde.is_empty(), "{:?}", a.netz.befunde);
    s.pruefe().unwrap();
}

/// Unabhängige Gegenrechnung ohne Dachmodell und Flächenschnitt: Auf einem
/// Raster von 5 cm läuft je ein Tropfen über die von Hand aufgestellte
/// Dachform bergab, bis er das Dach verlässt.
#[test]
fn tropfenraster_bestaetigt_die_flaechen_je_ablauf() {
    const ZELLE: f64 = 0.05;
    const SCHRITT: f64 = 0.02;
    // Höhe über der Traufe geteilt durch tan 35° und Richtung bergab.
    let lage = |x: f64, y: f64| -> Option<(f64, f64, f64)> {
        let tiefste = |v: &[(f64, f64, f64)]| {
            v.iter()
                .copied()
                .reduce(|a, b| if b.0 < a.0 { b } else { a })
        };
        let haus = (-0.5..=8.5).contains(&x) && (-0.5..=8.5).contains(&y);
        let haus = haus
            .then(|| {
                tiefste(&[
                    (x, -1., 0.),
                    (8. - x, 1., 0.),
                    (y, 0., -1.),
                    (8. - y, 0., 1.),
                ])
            })
            .flatten();
        let anbau = (4.0..=12.5).contains(&x) && (1.5..=8.5).contains(&y);
        let anbau = anbau
            .then(|| tiefste(&[(y - 2., 0., -1.), (8. - y, 0., 1.)]))
            .flatten();
        match (haus, anbau) {
            (Some(h), Some(a)) => Some(if a.0 > h.0 { a } else { h }),
            (h, a) => h.or(a),
        }
    };
    let mut summe = [0f64; 4];
    for i in 0..260 {
        for j in 0..180 {
            let mut x = -0.5 + (i as f64 + 0.5) * ZELLE;
            let mut y = -0.5 + (j as f64 + 0.5) * ZELLE;
            let mut richtung = None;
            for _ in 0..5000 {
                let Some((_, u, v)) = lage(x, y) else { break };
                richtung = Some((u, v));
                x += u * SCHRITT;
                y += v * SCHRITT;
            }
            let Some((u, v)) = richtung else { continue };
            assert!(lage(x, y).is_none(), "Tropfen bleibt bei {x} | {y} liegen");
            let k = if u < 0. {
                2 // Rinne West zum Ablauf nw
            } else if u > 0. {
                1 // Rinne Ost zum Ablauf so
            } else if v < 0. {
                usize::from(x > 8.5) // Süd zu sw, Anbau Süd zu so
            } else if x < 6. {
                2 // Nord, näher an nw
            } else {
                3
            };
            summe[k] += ZELLE * ZELLE;
        }
    }
    near(summe.iter().sum(), 109., 1e-6);
    let (a, _) = frisch(&l_haus());
    for ((raster, f), soll) in summe.iter().zip(&a.fallrohre).zip(SOLL) {
        // Rasterzellen auf Grat und Kehle fallen ganz auf eine Seite.
        near(*raster, soll, 0.3);
        near(*raster, f.grund.unwrap(), 0.3);
    }
}

#[test]
fn fliessrichtung_und_kehle_je_teilflaeche() {
    let (a, _) = frisch(&l_haus());
    // (Teil, Kante, Grundfläche, Richtung, Anteil über die Kehle)
    for (teil, kante, grund, r, kehle) in [
        (0, 0, 20.25, pt(0., -1.), 0.),
        (0, 1, 8., pt(1., 0.), 6.),
        (0, 2, 20.25, pt(0., 1.), 0.),
        (0, 3, 20.25, pt(-1., 0.), 0.),
        (1, 0, 20.125, pt(0., -1.), 6.125),
        // Liegt in einer Ebene mit Haupthaus Nord, also ohne Kehle.
        (1, 2, 20.125, pt(0., 1.), 0.),
    ] {
        let t = a
            .netz
            .teilflaechen
            .iter()
            .find(|t| t.traufe == Traufe { teil, kante })
            .unwrap();
        near(t.grund, grund, 1e-6);
        assert!(t.fliessrichtung.dist(r) < 1e-9, "{}", t.name());
        near(t.ueber_kehle, kehle, 1e-6);
        near(t.traufhoehe, 3. - 0.5 * 35f64.to_radians().tan(), 1e-9);
    }
}

#[test]
fn teilung_ist_fuer_beliebige_ablaeufe_lueckenlos() {
    let (a, _) = frisch(&l_haus());
    let orte = [
        pt(-3., 2.),
        pt(5., 9.),
        pt(5., 9.),
        pt(20., -7.),
        pt(6.3, 1.),
    ];
    for t in &a.netz.teilflaechen {
        for teile in [t.teilen_rinne(&orte), t.teilen_flach(&orte)] {
            let summe: f64 = teile.iter().map(|x| super::flaechen::summe(&x.1)).sum();
            near(summe, t.grund, 1e-9);
            // Von zwei Abläufen am selben Ort erhält nur der erste Wasser.
            assert!(teile.iter().all(|x| x.0 != 2));
        }
        assert!(t.teilen_rinne(&[]).is_empty());
        assert!(t.teilen_flach(&[]).is_empty());
    }
}

#[test]
fn abfluss_folgt_aus_regenspende_und_wirksamer_flaeche() {
    let (_, s) = frisch(&l_haus());
    let lauf = s.ergebnisse["abfluss/rohr-so"].gueltig().unwrap();
    let e = &lauf.eingaben["regen/spende"];
    assert_eq!((e.wert, e.einheit.as_str()), (300., "l/(s·ha)"));
    // Die Dauerstufe rechnet nicht mit, bleibt aber nachvollziehbar.
    assert!(e.herkunft.objekt.contains("über 5 min"));
    let (wert, einheit) = &lauf.werte["abfluss"];
    // 28,125 m² × 0,9 = 25,3125 m² und 300 l/(s·ha) = 0,03 l/(s·m²).
    near(*wert, 0.759375, 1e-6);
    assert_eq!(einheit, "l/s");
}

#[test]
fn ohne_belegte_werte_bleibt_der_abfluss_ungeklaert() {
    let mut b = l_haus();
    b.regenwasser.regen = None;
    let (a, _) = frisch(&b);
    for (f, soll) in a.fallrohre.iter().zip(SOLL) {
        near(f.grund.unwrap(), soll, 1e-6);
        near(f.wirksam.unwrap(), soll * 0.9, 1e-6);
        assert_eq!(f.abfluss, None);
        assert!(f.meldung.as_ref().unwrap().contains("Regenspende"));
    }
    let mut b = l_haus();
    b.regenwasser.beiwerte.clear();
    let (a, s) = frisch(&b);
    for (f, soll) in a.fallrohre.iter().zip(SOLL) {
        near(f.grund.unwrap(), soll, 1e-6);
        assert_eq!((f.wirksam, f.abfluss), (None, None));
        assert!(f.meldung.as_ref().unwrap().contains("Abflussbeiwert"));
    }
    assert!(matches!(
        s.zustand("wirksam-ablauf/a-so"),
        Some(Zustand::Fehler { .. })
    ));
    // Werte ohne Quelle werden nicht angenommen.
    let mut e = l_haus().regenwasser;
    e.regen.as_mut().unwrap().beleg.quelle = "  ".into();
    assert!(e.pruefe().is_err());
    let mut e = l_haus().regenwasser;
    e.beiwerte.get_mut("dach-l").unwrap().beleg.stand.clear();
    assert!(e.pruefe().is_err());
}

#[test]
fn geaenderte_eingabe_rechnet_nur_abhaengige_schritte_neu() {
    let mut b = l_haus();
    let (_, mut s) = frisch(&b);
    assert!(auswerten(&b, &mut s).unwrap().gerechnet.is_empty());
    let alt = s.ergebnisse["abfluss/rohr-so"].lauf.clone().unwrap();
    assert_eq!(alt.eingaben["regen/spende"].wert, 300.);

    // Regenspende: nur die Abflüsse.
    b.regenwasser.regen = Some(regen(400.));
    let a = auswerten(&b, &mut s).unwrap();
    assert_eq!(a.gerechnet.len(), 4);
    assert!(a.gerechnet.iter().all(|k| k.starts_with("abfluss/")));
    near(a.fallrohre[1].abfluss.unwrap(), 28.125 * 0.9 * 0.04, 1e-6);

    // Abflussbeiwert: wirksame Flächen und Abflüsse, keine Grundflächen.
    b.regenwasser.beiwerte.get_mut("dach-l").unwrap().wert = 0.8;
    let a = auswerten(&b, &mut s).unwrap();
    assert_eq!(a.gerechnet.len(), 12);
    assert!(a
        .gerechnet
        .iter()
        .all(|k| k.starts_with("wirksam-") || k.starts_with("abfluss/")));

    // Der alte Lauf bleibt im Archiv und lässt sich bitgleich wiederholen.
    let archiv = s.archiv.iter().find(|l| l.id == alt.id).unwrap();
    assert!(crate::rechnung::reproduziere(archiv, VERFAHREN)
        .unwrap()
        .is_empty());
    assert_eq!(archiv.wert("abfluss"), alt.wert("abfluss"));
    s.pruefe().unwrap();
}
