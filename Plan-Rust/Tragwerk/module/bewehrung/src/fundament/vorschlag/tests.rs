//! Rein synthetische Fälle auf dem durchgerechneten Beispiel der
//! Fundamentbemessung: 2,00 × 2,00 × 0,50 m, C30/37, Deckung 50 mm.
use super::*;

fn vorlage() -> Vorlage {
    let (_, f) = super::super::tests::beispiel();
    let s = crate::Stand {
        fundament: Some(Eingabe {
            fundamente: vec![f],
            ..Default::default()
        }),
        ..Default::default()
    };
    s.fundamentvorlage(&["F-1"]).unwrap()
}
fn auftrag(v: &Vorlage) -> (Mass, Vec<Einwirkung>) {
    let f = &v.f;
    let l = f
        .lasten
        .iter()
        .map(|l| Einwirkung {
            name: l.name.clone(),
            art: l.art.clone(),
            beleg: l.beleg.clone(),
            aktion: l.aktion,
            faktoren: [1.; 3],
            // 25 · 2,00 · 2,00 · 0,50 = 50 kN Fundamentgewicht.
            gewichte: [50., 0., 0.],
            druck: 50. - l.aktion[2],
            ..Default::default()
        })
        .collect();
    let m = Mass {
        ort: f.ort,
        b: f.b,
        h: f.h,
        c: f.c,
        tiefe: f.tiefe,
        beton: f.beton,
        boden: f.boden.clone(),
        ..Default::default()
    };
    (m, l)
}
#[test]
fn kleinste_ausreichende_lagen_ohne_offene_punkte() {
    let v = vorlage();
    assert!(v.fehlt("DE", "Bayern").is_empty());
    assert!(!v.fehlt("AT", "Tirol").is_empty());
    let (m, l) = auftrag(&v);
    let b = v.waehlen(&m, &l);
    let w = b.wahl.as_ref().unwrap_or_else(|| panic!("{b:?}"));
    assert!(b.offen.is_empty(), "{:?}", b.offen);
    assert!(w.ausnutzung > 0. && w.ausnutzung <= 1. + 1e-8);
    // Die gewählten Lagen bestehen die vorhandene Bemessung ohne Zugang.
    let mut f = v.kandidat(&m, &l);
    for (x, (_, phi, teilung)) in f.lagen.iter_mut().zip(w.lagen) {
        *x = Lage { phi, teilung };
    }
    assert!(v.probe(&mut f, false).unwrap().grund().is_none());
    // Ø 14 / 150 unten und Ø 12 / 150 oben reicht im Handfall. Gesucht ist
    // höchstens so viel wie die gleiche Bewehrung Ø 14 / 150 in allen Lagen.
    for (_, phi, s) in w.lagen {
        assert!(flaeche(phi) / s <= flaeche(14.) / 150. + 1e-9);
    }
}
#[test]
fn durchstanzen_verwirft_ohne_alle_lagen_zu_rechnen() {
    let v = vorlage();
    let (m, mut l) = auftrag(&v);
    l[0].aktion[2] = -6000.;
    l[0].druck = 6050.;
    let b = v.waehlen(&m, &l);
    assert!(b.wahl.is_none());
    assert_eq!(b.laeufe, 1);
    assert!(b.gruende[0].contains("Durchstanzen"), "{:?}", b.gruende);
}
#[test]
fn streifen_rechnet_nur_die_kragarme_quer_zur_wand() {
    let v = vorlage();
    let (mut m, l) = auftrag(&v);
    m.wand = true;
    m.c = [1999., 240.];
    let f = v.kandidat(&m, &l);
    let e = f.streifen().unwrap();
    for q in &e.faelle {
        assert!(q.stanzen.is_none());
        assert!(q.schnitte.iter().all(|s| s.rand.ends_with('y')));
    }
    // 150 kPa auf 0,88 m Kragarm und 2 m Länge.
    let s = &e.faelle[0].schnitte[0];
    assert!((s.m_anschnitt_knm - 150. * 2. * 0.88 * 0.88 / 2.).abs() < 1e-6);
    assert!((s.v_anschnitt_kn - 150. * 2. * 0.88).abs() < 1e-6);
}
