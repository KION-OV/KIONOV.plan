//! Sollwerte getrennt vom Programm gerechnet, siehe
//! `Plan-Rust/Test/STR-08/Horizontalkraft.md`. Nur synthetische Daten.
//! Grundfall: 2,00 × 2,00 × 0,50 m, C30/37, B500, Stütze 350 × 350 mm.
use super::*;

const TEST: &str = "Synthetische Prüfwerte. Keine Projektannahme.";
/// 2,25 · 0,7 · 0,3 · 30^(2/3) / 1,5.
const FBD: f64 = 3.041_291_561_5;
const FYD: f64 = 500. / 1.15;

fn passt(x: f64, soll: f64, grenze: f64) {
    assert!((x - soll).abs() <= grenze * soll.abs(), "{x} statt {soll}");
}
/// 8 Ø 16 gerade auf dem unteren Netz, raue Fuge.
fn angaben() -> Anschluss {
    Anschluss {
        fuge: "rau".into(),
        beleg_fuge: TEST.into(),
        fck: 30.,
        phi: 16.,
        zahl: [3, 3],
        achse: 60.,
        beleg: TEST.into(),
        ..Default::default()
    }
}
/// Moment am Fundament so, dass an der Fuge genau `fuge` in kNm um y bleibt.
fn belasten(f: &mut Fundament, n: f64, h: f64, fuge: f64) {
    for l in &mut f.lasten {
        let k = if l.art == "ULS_STR" { 1. } else { 0.6 };
        l.aktion = [k * h, 0., -k * n, 0., k * (fuge + h * f.h / 1000.), 0.];
    }
}
fn fall(n: f64, h: f64, fuge: f64) -> (Plan, Fundament) {
    let (p, mut f) = super::super::tests::beispiel();
    f.anschluss = Some(angaben());
    belasten(&mut f, n, h, fuge);
    (p, f)
}
fn rechne(p: &Plan, f: &Fundament) -> Ergebnis {
    let mut f = f.clone();
    f.stand = f.signatur(p);
    f.rechnen(&f.stand).unwrap()
}
fn waagrecht(e: &Ergebnis) -> &Nachweis {
    e.faelle[0].horizontal.as_ref().unwrap()
}
fn schubfuge(e: &Ergebnis) -> &Fuge {
    waagrecht(e).fuge.as_ref().unwrap()
}
fn querschnitt(phi: f64) -> Querschnitt {
    let a = Anschluss { phi, ..angaben() };
    Querschnitt {
        c: [350.; 2],
        fcd: 17.,
        fyd: FYD,
        staebe: a.staebe([350.; 2], false),
    }
}

#[test]
fn ausreichender_fall_nach_handrechnung() {
    let (p, f) = fall(600., 40., 0.);
    let e = rechne(&p, &f);
    assert!(e.fehler.is_empty(), "{:?}", e.fehler);
    assert!(e.offen.is_empty(), "{:?}", e.offen);
    // Fuge: N/(fcd·A) = 600/2082,5. VRdi = min(0,7·600; 0,25·17·122,5).
    let q = schubfuge(&e);
    assert!(!q.bewehrt && q.klemm_kn == 0.);
    passt(q.eta_m.unwrap(), 600. / 2082.5, 1e-9);
    passt(q.vrd_kn, 420., 1e-9);
    passt(q.eta_v, 40. / 420., 1e-9);
    // Einbindung 500 − 50 − 2·14 = 422 mm, voll verankert ab 571,84 mm.
    passt(q.einbindung.fbd_mpa, FBD, 1e-9);
    passt(q.einbindung.lb_mm, 571.839_430_6, 1e-9);
    passt(q.einbindung.min_zug_mm, 171.551_829_2, 1e-9);
    passt(q.einbindung.zug_mm, 422., 1e-12);
    passt(q.einbindung.anteil_zug, 422. / 571.839_430_6, 1e-9);
    // Kragarm +x: T = 40/2, Fs = 77,019 + 20·0,31066·(1 + 57/398,7).
    let h = waagrecht(&e);
    let i = e.faelle[0]
        .schnitte
        .iter()
        .position(|s| s.rand == "+x" && s.streifen == "Gesamt")
        .unwrap();
    let (s, x) = (&e.faelle[0].schnitte[i], &h.zug[i]);
    passt(s.m_unten_knm_m, 54.747_773, 1e-6);
    passt(x.zug_kn_m, 20., 1e-9);
    // Rechnerisch 338,6 mm²/m, maßgebend bleibt das Rissmoment.
    passt(x.as_erf, 567.032_5, 1e-5);
    passt(x.vrd_kn_m, s.vrd_kn_m - 0.12 * 20. / 500. * 444., 1e-9);
    let lb = 14. * 84.120_30 * 1000. / x.as_vorh / (4. * FBD);
    let k = x.anker.as_ref().unwrap();
    passt(k.fs_kn_m, 84.120_30, 1e-6);
    passt(k.lb_mm, lb.max(0.3 * 14. * FYD / (4. * FBD)), 1e-6);
    passt(k.eta, k.lb_mm / 200., 1e-9);
    // Kragarm +y: Biegung in Plattenebene, 6 · 40 · 0,4125 / 2².
    let quer = h
        .zug
        .iter()
        .find(|q| q.rand == "+y" && q.streifen == "Gesamt")
        .unwrap();
    passt(quer.zug_kn_m, 24.75, 1e-9);
    // Durchstanzen mit dem größten Zug 24,75 kN/m und k1 = 0,10.
    let b = e.faelle[0].stanzen.as_ref().unwrap();
    let k = &b.kritisch;
    let vrd = k.vrd_mpa - 0.1 * 24.75 / 500. * 2. * b.d_mm / k.a_mm;
    passt(h.eta_stanzen.unwrap(), k.ved_mpa / vrd, 1e-9);
    assert!(h.eta_stanzen.unwrap() > k.eta);
    assert!(e.faelle[1..].iter().all(|q| {
        let h = q.horizontal.as_ref().unwrap();
        h.fuge.is_none() && h.eta_stanzen.is_none() && h.zug.iter().all(|z| z.gzg.is_some())
    }));
}
#[test]
fn zug_im_fundament_wird_massgebend() {
    // N = 1800 kN, H = 150 kN. m = 167,019 kNm/m und T = 75 kN/m.
    let (p, f) = fall(1800., 150., 0.);
    let e = rechne(&p, &f);
    let i = e.faelle[0]
        .schnitte
        .iter()
        .position(|s| s.rand == "+x" && s.streifen == "Gesamt")
        .unwrap();
    passt(e.faelle[0].schnitte[i].m_unten_knm_m, 167.018_994, 1e-6);
    let x = &waagrecht(&e).zug[i];
    passt(x.zug_kn_m, 75., 1e-9);
    passt(x.as_erf, 1085.920_9, 1e-6);
    let sigma = 262.562_27 * 1000. / x.as_vorh;
    passt(
        x.anker.as_ref().unwrap().lb_mm,
        14. * sigma / (4. * FBD),
        1e-6,
    );
}
/// Kragarm +x über die ganze Breite.
fn kragarm(e: &Ergebnis) -> (&Schnitt, &Zug) {
    let q = &e.faelle[0].schnitte;
    let i = q
        .iter()
        .position(|s| s.rand == "+x" && s.streifen == "Gesamt")
        .unwrap();
    (&q[i], &waagrecht(e).zug[i])
}
#[test]
fn querkraft_im_abstand_d_mit_zug_bis_dorthin() {
    let (p, mut f) = fall(600., 40., 0.);
    f.quer_d = true;
    let e = rechne(&p, &f);
    let (s, x) = kragarm(&e);
    // xd = 825 − 443 = 382 mm, v = 150 · 0,382 + 15 · 0,30904.
    passt(s.v_max_kn_m, 61.935_57, 1e-6);
    // Bis dorthin sind 47,2 % der 20 kN/m eingetragen.
    passt(
        s.vrd_kn_m - x.vrd_kn_m,
        0.12 * 9.440_209_8 / 500. * 444.,
        1e-6,
    );
    passt(x.eta_v, s.v_max_kn_m / x.vrd_kn_m, 1e-9);
    // Biegung und Zug am Stützenrand ändern sich nicht.
    passt(x.zug_kn_m, 20., 1e-9);
    passt(x.as_erf, 567.032_5, 1e-5);
}
#[test]
fn endhaken_mit_zug_im_unguenstigsten_schnitt() {
    // N = 1200 kN, H = 100 kN. Ohne Zug zählt der Schnitt bei h/2, mit Zug
    // der Stützenrand: Fs = 314,256 + 50 · (1 + 57/398,7).
    let (p, mut f) = fall(1200., 100., 0.);
    f.deckung = None;
    f.endhaken = true;
    let e = rechne(&p, &f);
    let (s, x) = kragarm(&e);
    passt(s.lagen[0].anker.as_ref().unwrap().x_mm, 250., 1e-9);
    let k = x.anker.as_ref().unwrap();
    passt(k.x_mm, 825., 1e-9);
    passt(k.fs_kn_m, 371.404_50, 1e-6);
    // Ø 14 mit 50 mm Randdeckung über 3 Ø, daher α1 = 0,7.
    let sigma = 371.404_50 * 1000. / x.as_vorh;
    passt(k.lb_mm, 0.7 * 14. * sigma / (4. * FBD), 1e-6);
    passt(k.eta, sigma / FYD, 1e-6);
}
#[test]
fn schubfuge_knapp_ausreichend_und_knapp_ueberschritten() {
    // Glatte Fuge: VRdi = min(0,6·600; 0,5·0,2·17·122,5) = 208,25 kN.
    for (h, reicht) in [(208., true), (209., false)] {
        let (p, mut f) = fall(600., h, 0.);
        f.anschluss.as_mut().unwrap().fuge = "glatt".into();
        let e = rechne(&p, &f);
        let q = schubfuge(&e);
        passt(q.vrd_kn, 208.25, 1e-9);
        passt(q.eta_v, h / 208.25, 1e-9);
        assert_eq!(q.mangel.is_none(), reicht, "{:?}", q.mangel);
        let gemeldet = e
            .fehler
            .iter()
            .any(|m| m.starts_with(LASTABTRAG) && m.contains("Schubfuge überschritten"));
        assert_eq!(gemeldet, !reicht, "{:?}", e.fehler);
    }
}
#[test]
fn klemmkraft_nur_mit_verankertem_anteil() {
    // 8 Ø 16 mit 422/571,84 ergeben 516,096 kN. Obergrenze 0,25·17·122,5.
    let w = angaben().beiwerte();
    let kz = 422. / 571.839_430_6;
    let r = querschnitt(16.).lage(&w, 600e3, 425e3, [0.; 2], [kz, 0.]);
    passt(r.klemm, 516_095.83, 1e-7);
    passt(r.vrd, 520_625., 1e-9);
    let r = querschnitt(16.).lage(&w, 600e3, 425e3, [0.; 2], [0.; 2]);
    passt(r.vrd, 420e3, 1e-9);
    assert!(!r.reicht());
}
#[test]
fn n_und_m_in_der_fuge_mit_bewehrung() {
    let q = querschnitt(20.);
    // Einachsig geschlossen gelöst: x = 148,923 mm, MRd = 172,410 kNm.
    let [m, beton] = q.widerstand(600e3, [200., 0.], [1.; 2]).unwrap();
    passt(m, 172.409_576e6, 1e-6);
    passt(beton, 708.875_43e3, 1e-6);
    let [quer, _] = q.widerstand(600e3, [0., 200.], [1.; 2]).unwrap();
    passt(quer, m, 1e-7);
    // Anteil 0,59 auf Zug, Druckstäbe ohne Ansatz.
    let kz = 422. / 714.799_288_2;
    let [m, _] = q.widerstand(600e3, [250., 0.], [kz, 0.]).unwrap();
    passt(m, 115.591_302e6, 1e-6);
    // Zweiachsig mit 0,9 fcd gegen eine Streifensumme mit 2000 Streifen.
    let [m, beton] = q.widerstand(600e3, [150., 100.], [1.; 2]).unwrap();
    passt(m, 137.871_78e6, 1e-4);
    passt(beton, 616.643_2e3, 1e-4);
    // Querkraft: Druckkraft höchstens N, Fläche N/fcd, also 0,25 · N.
    let r = q.lage(&angaben().beiwerte(), 600e3, 40e3, [200., 0.], [1.; 2]);
    assert!(r.bewehrt && r.reicht());
    passt(r.vrd, 150e3, 1e-9);
    // Mehr Druck, als Beton und Stahl zusammen tragen.
    assert!(q.widerstand(4000e3, [200., 0.], [1.; 2]).is_none());
}
#[test]
fn kurze_verankerung_braucht_dickeres_fundament() {
    // Fuge mit 150 kNm und Ø 20. Bei 500 mm ist η = 1,298, voll 0,870.
    let (p, mut f) = fall(600., 40., 150.);
    f.anschluss.as_mut().unwrap().phi = 20.;
    let e = rechne(&p, &f);
    passt(schubfuge(&e).eta_m.unwrap(), 1.297_675_5, 1e-6);
    assert!(schubfuge(&e).mangel.is_none());
    assert!(
        e.fehler
            .iter()
            .any(|m| m.starts_with("Anschlussbewehrung") && m.contains("reicht nicht")),
        "{:?}",
        e.fehler
    );
    f.h = 900.;
    f.tiefe = 900.;
    f.deckung = None;
    belasten(&mut f, 600., 40., 150.);
    let e = rechne(&p, &f);
    let q = schubfuge(&e);
    passt(q.eta_m.unwrap(), 0.870_021_3, 1e-6);
    assert!(q.einbindung.anteil_zug == 1. && q.einbindung.anteil_druck == 1.);
    assert!(!e.fehler.iter().any(|m| m.starts_with("Anschlussbewehrung")));
}
#[test]
fn abgebogener_stab_zaehlt_bis_fuenf_durchmesser_hinter_der_biegung() {
    let (p, mut f) = fall(600., 40., 0.);
    let a = f.anschluss.as_mut().unwrap();
    a.schenkel = 200.;
    a.dorn = 64.;
    let q = schubfuge(&rechne(&p, &f)).einbindung.clone();
    // 422 − 32 − 16 und dazu π/4 · 80 + 5 · 16.
    passt(q.druck_mm, 374., 1e-12);
    passt(q.zug_mm, 516.831_853_1, 1e-9);
    // 1000 mm Schenkel ragen über die Seitendeckung hinaus.
    f.anschluss.as_mut().unwrap().schenkel = 1000.;
    assert!(rechne(&p, &f).fehler.iter().any(|m| m.contains("Schenkel")));
}
#[test]
fn fehlende_angaben_und_torsion_bleiben_offen() {
    let offen = |f: &Fundament, p: &Plan| -> Vec<String> {
        let e = rechne(p, f);
        assert!(e.offen.iter().all(|m| m.starts_with(LASTABTRAG)));
        e.offen
    };
    let (p, f) = fall(600., 40., 0.);
    let mut ohne = f.clone();
    ohne.anschluss = None;
    assert_eq!(offen(&ohne, &p), [OHNE_ANGABEN[0]]);
    assert!(rechne(&p, &ohne)
        .faelle
        .iter()
        .all(|q| q.horizontal.is_none()));
    let aendern = |g: fn(&mut Anschluss)| {
        let mut f = f.clone();
        g(f.anschluss.as_mut().unwrap());
        f
    };
    for (g, wort) in [
        (aendern(|a| a.beleg_fuge.clear()), "Rauigkeit"),
        (aendern(|a| a.beleg.clear()), "Übergreifung"),
        (aendern(|a| a.fuge.clear()), "Oberfläche"),
        (aendern(|a| a.fck = 0.), "Betonfestigkeit"),
        (aendern(|a| a.phi = 0.), "Durchmesser"),
        (aendern(|a| a.zahl = [0; 2]), "Anzahl"),
        (aendern(|a| a.schenkel = 200.), "Biegerolle"),
        (aendern(|a| a.at = Some(Default::default())), "Beiwerte"),
    ] {
        let o = offen(&g, &p);
        assert_eq!(o.len(), 1, "{o:?}");
        assert!(o[0].contains(wort), "{wort} · {o:?}");
    }
    let mut dreh = f.clone();
    dreh.lasten[0].aktion[5] = 5.;
    let o = offen(&dreh, &p);
    assert_eq!(o.len(), 1, "{o:?}");
    assert!(o[0].contains("Torsion"));
    assert!(schubfuge(&rechne(&p, &dreh)).mangel.is_none());
    // Nur Torsion, keine Horizontalkraft.
    let (_, mut nur) = fall(600., 0., 0.);
    nur.lasten[0].aktion[5] = 5.;
    assert!(offen(&nur, &p)[0].contains("Torsion"));
}
#[test]
fn str08_torsion_im_kraeftepaar() {
    let (p, mut f) = fall(600., 0., 0.);
    f.lasten[0].aktion[5] = 5.;
    let mut paar = Drehpaar {
        hebel_mm: 200.,
        y: false,
        rd_kn: 25.,
        beleg: TEST.into(),
    };
    f.anschluss.as_mut().unwrap().drehpaar = Some(paar.clone());
    let e = rechne(&p, &f);
    let b = waagrecht(&e).paar.as_ref().unwrap();
    assert_eq!(b.kraefte_kn, [[0., -25.], [0., 25.]]);
    assert_eq!(b.eta, 1.);
    assert!(e.offen.iter().any(|o| o.contains("Torsion")));
    paar.y = true;
    let r = paar.aufteilen(f.c, [20., 0.], 5.).unwrap();
    assert_eq!(r.kraefte_kn, [[35., 0.], [-15., 0.]]);
    assert_eq!(r.eta, 1.4);
    paar.hebel_mm = f.c[1];
    assert!(paar.aufteilen(f.c, [0., 0.], 5.).is_err());
}
#[test]
fn ueberwiegende_biegung_bleibt_offen() {
    // e/h = 135/100/0,35 = 3,86.
    let (p, mut f) = fall(100., 5., 135.);
    f.b = [4000.; 2];
    f.deckung = None;
    let e = rechne(&p, &f);
    assert!(
        e.offen
            .iter()
            .any(|m| m.contains("überwiegend auf Biegung")),
        "{:?}",
        e.offen
    );
}
#[test]
fn ohne_horizontalkraft_bleibt_alles_gleich() {
    let (p, ohne) = super::super::tests::beispiel();
    let mut mit = ohne.clone();
    mit.anschluss = Some(angaben());
    let (a, b) = (rechne(&p, &ohne), rechne(&p, &mit));
    let text = |e: &Ergebnis| serde_json::to_string(&e.faelle).unwrap();
    assert_eq!(text(&a), text(&b));
    assert!(!text(&a).contains("horizontal"));
    assert_eq!((&a.offen, &a.fehler), (&b.offen, &b.fehler));
    // Dateien und Signaturen ohne Anschluss enthalten das Feld nicht.
    let alt = serde_json::to_string(&ohne).unwrap();
    assert!(!alt.contains("\"anschluss\""));
    assert_eq!(serde_json::from_str::<Fundament>(&alt).unwrap(), ohne);
    let neu = serde_json::to_string(&mit).unwrap();
    assert_eq!(serde_json::from_str::<Fundament>(&neu).unwrap(), mit);
}
#[test]
fn wand_mit_verteilter_bewehrung() {
    let (_, mut f) = fall(600., 0., 0.);
    f.c = [1999., 240.];
    let a = f.anschluss.as_mut().unwrap();
    (a.phi, a.teilung, a.achse, a.zahl) = (12., 150., 45., [0; 2]);
    // 13 Stäbe Ø 12 je Seite, Abstand der Reihen 150 mm.
    let v = a.staebe([1999., 240.], true);
    assert_eq!(v.len(), 26);
    passt(v.iter().map(|s| s.1).sum(), 26. * 36. * PI, 1e-12);
    assert!(v.iter().all(|(p, _)| nah(p[1].abs(), 75.)));
    // Lange Wände werden zu 24 Gruppen gefasst, die Stahlfläche bleibt.
    let v = a.staebe([9000., 240.], true);
    assert_eq!(v.len(), 48);
    passt(v.iter().map(|s| s.1).sum(), 120. * 36. * PI, 1e-12);
    // 20 kN quer zur Wand: T = 20/2 kN/m, VRdi = 0,7 · 600 kN.
    for l in &mut f.lasten {
        l.aktion = [0., 20., l.aktion[2], -10., 0., 0.];
    }
    f.deckung = None;
    let e = f.streifen().unwrap();
    assert!(!e.offen.iter().any(|m| m.starts_with(LASTABTRAG)));
    let h = waagrecht(&e);
    passt(h.fuge.as_ref().unwrap().vrd_kn, 420., 1e-9);
    passt(
        h.fuge.as_ref().unwrap().eta_m.unwrap(),
        600e3 / (17. * 1999. * 240.),
        1e-9,
    );
    assert!(h.zug.iter().all(|q| q.rand.ends_with('y')));
    assert!(h.eta_stanzen.is_none());
    passt(h.zug[0].zug_kn_m, 10., 1e-9);
}
#[test]
fn oesterreich_nur_mit_belegten_projektwerten() {
    let mut a = angaben();
    let (_, mut f) = fall(600., 40., 0.);
    f.land = "AT".into();
    assert_eq!(a.fehlt(&f, false).len(), 1);
    a.at = Some(Fugenwerte {
        mu: 0.6,
        nu: 0.4,
        k1_schub: 0.15,
        k1_stanz: 0.1,
        beleg: String::new(),
    });
    assert_eq!(a.fehlt(&f, false).len(), 1);
    a.at.as_mut().unwrap().beleg = TEST.into();
    assert!(a.fehlt(&f, false).is_empty());
    let w = a.beiwerte();
    assert!(nah(w.mu, 0.6) && nah(w.grenze, 0.2) && nah(w.k1_schub, 0.15));
}
