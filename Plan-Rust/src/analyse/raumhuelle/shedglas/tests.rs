//! BIM-36 · Shedverglasung in der Raumhülle. Die Sollwerte sind von Hand
//! gerechnet und stehen in Plan-Rust/Test/BIM-36/Shedverglasung.md.
use super::*;
use crate::app::Plan;
use crate::baukoerper::dach::shedglas::tests::{beispiel, halle};
use crate::baukoerper::dach::{Aenderung, Formmasse, Richtung};

/// Eine Glasfläche bei 4 Sheds mit Glas nach links.
const EINE: f64 = 4.424_250_568;

fn nah(ist: f64, soll: f64) {
    assert!((ist - soll).abs() < 1e-6, "{ist} statt {soll}");
}
/// Innenwand bei y = 3 m.
fn laengs() -> (Pt, Pt) {
    (Pt::new(0.18, 3.), Pt::new(9.82, 3.))
}
/// Glasteile je Raum, die Räume nach ihrer Lage sortiert.
fn glas(p: &Plan, lage: fn(Pt) -> f64) -> Vec<Vec<Teil>> {
    let mut zonen = Raumhuelle::lesen(&p.doc, &p.book).zonen;
    zonen.sort_by(|a, b| lage(a.mitte).total_cmp(&lage(b.mitte)));
    zonen.into_iter().map(|z| z.teile.into_iter().filter(|t| t.glas.is_some()).collect()).collect()
}
fn vergleiche(ist: &[Teil], soll: &[f64]) {
    assert_eq!(ist.len(), soll.len(), "{ist:?}");
    ist.iter().zip(soll).for_each(|(i, s)| nah(i.flaeche, *s));
}

#[test]
fn glas_verteilt_sich_auf_die_raeume_darunter() {
    let (mut p, id) = halle(Some(laengs()));
    let r = glas(&p, |m| m.y);
    assert_eq!(r.len(), 2);
    vergleiche(&r[0], &[1.659_093_963; 3]);
    vergleiche(&r[1], &[2.765_156_605; 3]);
    nah(r.iter().flatten().map(|t| t.flaeche).sum(), 13.272_751_704);
    for t in &r {
        let keys: Vec<_> = t.iter().map(|t| t.key.clone()).collect();
        assert_eq!(keys, [1, 2, 3].map(|n| format!("R-{id}-g{n}")));
        for t in t {
            assert_eq!((t.art, t.nach, &t.aufbau), (Art::Fenster, Nach::Aussen, &None));
            let g = t.glas.as_ref().unwrap();
            assert_eq!((g.neigung, g.azimut, &g.angaben), (90., None, &None));
            nah(g.planwinkel, 270.);
        }
    }
    let m = Raumhuelle::lesen(&p.doc, &p.book);
    for z in &m.zonen {
        assert!(z.hinweise.iter().any(|h| h.contains("270° ab Planoben") && h.contains("g-Wert offen")), "{:?}", z.hinweise);
        assert!(!z.hinweise.iter().any(|h| h.contains("über keinem Raum")), "{:?}", z.hinweise);
    }

    // Mit belegter Nordrichtung 30° rechts von Planoben zeigt das Glas nach 240°.
    p.book.analysis = crate::analyse::Settings::example();
    p.book.analysis.groups[3].values[2].number = Some(30.);
    for t in glas(&p, |m| m.y).iter().flatten() {
        nah(t.glas.as_ref().unwrap().azimut.unwrap(), 240.);
    }
}

#[test]
fn ganze_glasflaechen_neben_einer_querwand() {
    let (p, id) = halle(Some((Pt::new(4., 0.18), Pt::new(4., 7.82))));
    let r = glas(&p, |m| m.x);
    vergleiche(&r[0], &[EINE]);
    vergleiche(&r[1], &[EINE; 2]);
    assert_eq!(r[0][0].objekt, format!("{id}-g1"));
    // Ohne Innenwand gehört alles zu einem Raum.
    let (p, _) = halle(None);
    let r = glas(&p, |m| m.x);
    assert_eq!(r.len(), 1);
    vergleiche(&r[0], &[EINE; 3]);
}

#[test]
fn zahl_und_richtung_aendern_zuruecknehmen_und_oeffnen() {
    let (mut p, dach) = halle(Some(laengs()));
    let (start, glas_start) = (p.book.clone(), glas(&p, |m| m.y));
    let masse = Formmasse { richtung: Some(Richtung::Oben), ..Default::default() };
    p.dach_setzen(Aenderung::Formmasse { dach: dach.clone(), masse }).unwrap();
    let r = glas(&p, |m| m.y);
    vergleiche(&r[0], &[3.530_313_210]);
    vergleiche(&r[1], &[3.530_313_210; 2]);
    for t in r.iter().flatten() {
        // 0° und 360° sind dieselbe Richtung.
        nah((t.glas.as_ref().unwrap().planwinkel + 180.).rem_euclid(360.), 180.);
    }
    let gedreht = p.book.clone();
    let masse = Formmasse { sheds: Some(2), ..Default::default() };
    p.dach_setzen(Aenderung::Formmasse { dach, masse }).unwrap();
    let r = glas(&p, |m| m.y);
    vergleiche(&r[0], &[]);
    vergleiche(&r[1], &[11.530_313_210]);

    // Erneut geöffnet liest die Raumhülle dieselben Teile.
    let offen: Book = serde_json::from_str(&serde_json::to_string(&p.book).unwrap()).unwrap();
    assert_eq!(Raumhuelle::lesen(&p.doc, &offen), Raumhuelle::lesen(&p.doc, &p.book));
    p.history(false);
    assert_eq!(p.book, gedreht);
    p.history(false);
    assert_eq!(p.book, start);
    assert_eq!(glas(&p, |m| m.y), glas_start);
}

#[test]
fn belegte_angaben_kommen_an_jeder_flaeche_an() {
    let (mut p, dach) = halle(Some(laengs()));
    p.dach_setzen(Aenderung::Shedglas { dach: dach.clone(), angaben: Some(beispiel()) }).unwrap();
    for t in glas(&p, |m| m.y).iter().flatten() {
        let Some(Aufbau::U { wert, kennung, quelle, .. }) = &t.aufbau else { panic!("{:?}", t.aufbau) };
        assert_eq!((*wert, kennung.as_str()), (1.3, "Prüfverglasung"));
        assert_eq!(quelle, "Frei gewählter Prüfwert · Index A");
        assert_eq!(t.glas.as_ref().unwrap().angaben, Some(beispiel()));
    }
    // Nur ein g-Wert lässt den U-Wert offen.
    let nur_g = shedglas::Angaben { u_wert: None, ..beispiel() };
    p.dach_setzen(Aenderung::Shedglas { dach, angaben: Some(nur_g) }).unwrap();
    assert!(glas(&p, |m| m.y).iter().flatten().all(|t| t.aufbau.is_none()));
}

/// Aufteilung ohne Modell: Räume 0 und 1, dazu ein kleiner Raum 2 im Raum 1.
#[test]
fn anteile_ergeben_die_laenge() {
    let gross = |i: usize| [20., 30., 4.][i];
    let summe = |a: &[(f64, f64, usize)], raum: Option<usize>| -> f64 {
        a.iter().filter(|x| raum.is_none_or(|r| r == x.2)).map(|x| x.1 - x.0).sum()
    };
    let a = anteile(&[(0.18, 3., 0), (3., 7.82, 1)], 8., gross);
    nah(summe(&a, None), 8.);
    nah(summe(&a, Some(0)), 3.);
    let a = anteile(&[(0., 8., 1), (2., 3., 2)], 8., gross);
    nah(summe(&a, None), 8.);
    nah(summe(&a, Some(2)), 1.);
    // 3 m ohne Raum in der Mitte: 0,60 m auf jeder Seite, 1,80 m bleiben frei.
    let a = anteile(&[(0., 2., 0), (5., 8., 1)], 8., gross);
    nah(summe(&a, None), 6.2);
    assert!(anteile(&[], 8., gross).is_empty());
}
