//! Alle Werte sind synthetisch. Die Handrechnungen stehen in
//! `Plan-Rust/Test/STR-07/Stahl-und-Mauerwerk.md`.
use super::*;
use crate::{entwurf::Stand, plan::Plan};

fn nah(ist: f64, soll: f64, grenze: f64) {
    assert!((ist - soll).abs() < grenze, "{ist} statt {soll}");
}
fn rechne(p: &Plan, s: &System) -> (Netz, Lauf) {
    let m = s.netz(p).unwrap();
    let l = fem::rechnen(&m, false).unwrap();
    (m, l)
}
fn vorschlag(p: &Plan, stand: &Stand, id: &str) -> Vorschlag {
    let s = &stand.system;
    let (netz, lauf) = rechne(p, s);
    let a = Auftrag {
        stand,
        run: &s.bestaetigt,
        netz: &netz,
        lauf: &lauf,
    };
    let t = s.teile.iter().find(|t| t.id == id).unwrap();
    suchen(&a, t).unwrap().unwrap()
}
/// Modell geändert: Stand neu bestätigen, die Eingabe bleibt an den alten Lauf
/// gebunden.
fn bestaetigen(p: &Plan, stand: &mut Stand) {
    stand.system.bestaetigt = stand.system.stand(p);
}
fn profil(stand: &mut Stand, name: &str) {
    let t = stand.system.teile[0].clone();
    let r = reihe::suchreihe(&t, &[]).unwrap();
    stand.system.teile[0] = r
        .profile
        .iter()
        .find(|k| k.name == name)
        .unwrap()
        .einsetzen(&t);
}
/// Ohne den Hinweis auf synthetische Eingaben.
fn offen(v: &Vorschlag) -> Vec<&str> {
    v.offen
        .iter()
        .map(String::as_str)
        .filter(|x| *x != PROBE)
        .collect()
}
fn wert<'a>(v: &'a Vorschlag, name: &str) -> [&'a str; 2] {
    let a = v
        .angaben
        .iter()
        .find(|a| a.name.ends_with(name))
        .unwrap_or_else(|| panic!("{name} fehlt in {v:?}"));
    [&a.vorher, &a.nachher]
}

#[test]
fn kleinstes_ipe_nach_handrechnung() {
    // q = 13,5 kN/m, M = 60,75 kNm. IPE 270 scheitert am Kippen mit 1,0975,
    // IPE 300 reicht mit 0,7886. Der Start liegt unter und über dem Ergebnis.
    for start in ["IPE 200", "IPE 300", "IPE 400"] {
        let (p, mut stand) = stahlbau::tests::beispiel("DE");
        profil(&mut stand, start);
        bestaetigen(&p, &mut stand);
        let v = vorschlag(&p, &stand, "ST-01");
        assert_eq!(v.nachweis, STAHL);
        assert_eq!(wert(&v, "Profil"), [start, "IPE 300"], "{v:?}");
        assert_eq!(wert(&v, "Breite")[1], "150");
        assert_eq!(wert(&v, "Höhe")[1], "300");
        // IPE 80 bis 200 in Zwanzigerschritten, 220, 240, 270 und 300.
        assert_eq!(v.geprueft, 11);
        assert!(offen(&v).is_empty(), "{:?}", v.offen);
        nah(v.ausnutzung.unwrap(), 0.788554775, 1e-5);
        assert!(v
            .massgebend
            .as_ref()
            .unwrap()
            .1
            .contains("Biegedrillknicken"));
        assert_eq!(v.eingabe["koerper"]["h"], 0.3);
        assert!(v.eingabe["koerper"]["stahlprofil"].is_object());
    }
}
#[test]
fn naechstkleineres_profil_faellt_durch() {
    let (p, stand) = stahlbau::tests::beispiel("DE");
    let s = &stand.system;
    let (m, l) = rechne(&p, s);
    let t = &s.teile[0];
    let vorlage =
        stahlbau::suche::Vorlage::neu(&stand.stahlbau["ST-01"], s, t, &s.bestaetigt, &m, &l)
            .unwrap();
    let r = reihe::suchreihe(t, &[]).unwrap();
    let mit = |name: &str| {
        let k = r.profile.iter().find(|k| k.name == name).unwrap();
        vorlage.pruefen(&k.einsetzen(t)).unwrap().1
    };
    let klein = mit("IPE 270");
    assert!(!klein.reicht());
    // Iₜ und Iω stammen beim IPE 270 aus der Näherung, daher die Toleranz.
    nah(klein.ausnutzung, 1.0975, 0.01);
    assert!(mit("IPE 300").reicht());
}
#[test]
fn synthetische_eingaben_sperren_die_annahme() {
    let (p, mut stand) = stahlbau::tests::beispiel("DE");
    profil(&mut stand, "IPE 400");
    bestaetigen(&p, &mut stand);
    let v = vorschlag(&p, &stand, "ST-01");
    assert_eq!(v.offen, [PROBE]);
    assert!(!v.annehmbar());
    stand.system.norm.as_mut().unwrap().probe = false;
    bestaetigen(&p, &mut stand);
    let v = vorschlag(&p, &stand, "ST-01");
    assert!(v.annehmbar(), "{:?}", v.offen);
}
#[test]
fn fehlende_angaben_sperren() {
    let (p, stand) = stahlbau::tests::beispiel("DE");
    let mut ohne = stand.clone();
    ohne.stahlbau.clear();
    let v = vorschlag(&p, &ohne, "ST-01");
    assert!(v.angaben.is_empty() && v.offen[0].contains("Stahlbau-Angaben fehlen"));

    let mut ohne = stand.clone();
    ohne.stahlbau.get_mut("ST-01").unwrap().ohne_grenzen();
    let v = vorschlag(&p, &ohne, "ST-01");
    assert!(offen(&v).iter().any(|x| x.contains("Grenzwerte fehlen")));

    let mut ohne = stand.clone();
    ohne.stahlbau.get_mut("ST-01").unwrap().regeln_offen();
    assert!(!offen(&vorschlag(&p, &ohne, "ST-01")).is_empty());

    let mut ohne = stand.clone();
    ohne.system.teile[0].stahlprofil = None;
    ohne.system.bestaetigt = ohne.system.stand(&p);
    let v = vorschlag(&p, &ohne, "ST-01");
    assert!(v.angaben.is_empty() && v.offen[0].contains("Stahlprofil"));

    // Der Nachweisplan verlangt Brand, Angaben dazu gibt es nicht.
    let mut ohne = stand.clone();
    ohne.pruefplan.insert(
        "ST-01".into(),
        serde_json::from_value(json!({ "pflicht": [BRAND] })).unwrap(),
    );
    let v = vorschlag(&p, &ohne, "ST-01");
    assert!(offen(&v).iter().any(|x| x.contains("Brandnachweis")));
}
#[test]
fn ohne_bestaetigten_lauf_keine_suche() {
    let (p, stand) = stahlbau::tests::beispiel("DE");
    let (netz, lauf) = rechne(&p, &stand.system);
    for run in ["", "anderer Lauf"] {
        let a = Auftrag {
            stand: &stand,
            run,
            netz: &netz,
            lauf: &lauf,
        };
        let v = suchen(&a, &stand.system.teile[0]).unwrap().unwrap();
        assert_eq!(v.geprueft, 0);
        assert!(v.offen[0].contains("nicht bestätigt"));
    }
}
#[test]
fn kein_profil_reicht_aus() {
    let (p, mut stand) = stahlbau::tests::beispiel("DE");
    // M = 1,35 · 300 · 36 / 8 = 1822,5 kNm. IPE 600 trägt ohne Kippen 1247 kNm.
    stand.system.lasten[0].v = [0., 0., -300.];
    bestaetigen(&p, &mut stand);
    let v = vorschlag(&p, &stand, "ST-01");
    assert!(v.angaben.is_empty() && !v.annehmbar());
    assert_eq!(v.geprueft, 18);
    assert!(v.ausnutzung.unwrap() > 1822.5 / 1247.);
    assert!(offen(&v)[0].contains("Kein Kandidat reicht aus"));
}
#[test]
fn vorgegebenes_mcr_gilt_nur_fuer_das_vorhandene_profil() {
    let (p, mut stand) = stahlbau::tests::beispiel("DE");
    stand
        .stahlbau
        .get_mut("ST-01")
        .unwrap()
        .mcr_vorgeben(101.49);
    let v = vorschlag(&p, &stand, "ST-01");
    assert_eq!(wert(&v, "Profil"), ["IPE 300", "IPE 300"]);
    nah(v.ausnutzung.unwrap(), 0.78855, 1e-3);
}
#[test]
fn last_am_obergurt_wandert_mit_der_traegerhoehe() {
    // Last am Obergurt, zg = h/2. Beim IPE 300 sinkt Mcr mit zg = 150 mm und
    // C2 = 0,454 von 101,49 auf 78,26 kNm. λ = 1,688, χ = 0,3031,
    // 60,75 / 61,47 = 0,988. Der Start liegt beim IPE 400 mit zg = 200 mm.
    let (p, mut stand) = stahlbau::tests::beispiel("DE");
    profil(&mut stand, "IPE 400");
    bestaetigen(&p, &mut stand);
    let e = stand.stahlbau.get_mut("ST-01").unwrap();
    nah(e.lasthoehe(Some(200.)), 200., 1e-9);
    let v = vorschlag(&p, &stand, "ST-01");
    assert_eq!(wert(&v, "Profil")[1], "IPE 300", "{v:?}");
    nah(v.ausnutzung.unwrap(), 0.98826, 1e-3);
    let mut neu = v.eingabe.clone();
    neu.as_object_mut().unwrap().remove("koerper");
    let mut neu: stahlbau::Eingabe = serde_json::from_value(neu).unwrap();
    nah(neu.lasthoehe(None), 150., 1e-9);

    // Dazwischen lässt sich die Lage nicht auf ein anderes Profil übertragen.
    stand
        .stahlbau
        .get_mut("ST-01")
        .unwrap()
        .lasthoehe(Some(90.));
    let (netz, lauf) = rechne(&p, &stand.system);
    let s = &stand.system;
    let t = &s.teile[0];
    let vorlage =
        stahlbau::suche::Vorlage::neu(&stand.stahlbau["ST-01"], s, t, &s.bestaetigt, &netz, &lauf)
            .unwrap();
    let r = reihe::suchreihe(t, &[]).unwrap();
    let gross = r.profile.iter().find(|k| k.name == "IPE 330").unwrap();
    assert!(vorlage.pruefen(&gross.einsetzen(t)).is_err());
    assert!(vorlage.pruefen(t).is_ok());
}
#[test]
fn alte_bestaetigung_wird_nicht_uebernommen() {
    let (p, mut stand) = stahlbau::tests::beispiel("DE");
    stand
        .stahlbau
        .get_mut("ST-01")
        .unwrap()
        .binden("früherer Lauf", "ST-01");
    let v = vorschlag(&p, &stand, "ST-01");
    assert!(offen(&v).is_empty(), "{:?}", v.offen);
    let mut neu = v.eingabe.clone();
    neu.as_object_mut().unwrap().remove("koerper");
    let neu: stahlbau::Eingabe = serde_json::from_value(neu).unwrap();
    assert!(neu.gilt(&stand.system.bestaetigt, "ST-01"));
    assert!(!stand.stahlbau["ST-01"].gilt(&stand.system.bestaetigt, "ST-01"));
}
#[test]
fn verformung_bestimmt_das_profil() {
    // w = 5 · 10 · 6000⁴ / (384 · 210000 · I). IPE 300 hat 9,617 mm. Mit
    // L/800 = 7,5 mm braucht es I ≥ 10714 cm⁴, also IPE 330 mit 11770 cm⁴.
    let (p, mut stand) = stahlbau::tests::beispiel("DE");
    stand.stahlbau.get_mut("ST-01").unwrap().wegegrenze(800.);
    let v = vorschlag(&p, &stand, "ST-01");
    assert_eq!(wert(&v, "Profil"), ["IPE 300", "IPE 330"]);
    nah(v.ausnutzung.unwrap(), 10714. / 11770., 0.002);
    assert!(v.massgebend.unwrap().1.contains("Durchbiegung in z"));
}
#[test]
fn brand_zaehlt_mit() {
    let (p, stand) = stahlbrand::tests::beispiel("DE");
    let s = &stand.system;
    let (m, l) = rechne(&p, s);
    let t = &s.teile[0];
    let v = stahlbrand::suche::Vorlage::neu(&stand.stahlbrand["BR-01"], s, t, &m, &l).unwrap();
    // Ungeschützt erreicht der IPE 300 seine Grenze bei 343 °C, lange vor R 30.
    let b = v.pruefen(t).unwrap();
    assert!(!b.reicht() && b.ausnutzung > 1.);
    assert!(b.verletzt.iter().any(|x| x.starts_with("Brand")));

    let mut kalt = stand.clone();
    kalt.stahlbrand.clear();
    let kalt = vorschlag(&p, &kalt, "BR-01");
    let heiss = vorschlag(&p, &stand, "BR-01");
    // Der Brandnachweis kann das Profil nur vergrößern oder ausschließen.
    assert!(heiss.angaben.is_empty() || heiss.geprueft > kalt.geprueft);
}
#[test]
fn anschluss_folgt_auf_das_ausreichende_profil() {
    let (p, stand) = stahlanschluss::tests::beispiel("DE");
    let v = vorschlag(&p, &stand, "ST-01");
    // IPE 300 bleibt. 12 mm Blech und 4 mm Naht sind für 40,5 kN zu viel.
    assert_eq!(v.nachweis, ANSCHLUSS, "{v:?}");
    let [vorher, nachher] = wert(&v, "Anschlussblech");
    assert_eq!(vorher, "12");
    assert!(nachher.parse::<f64>().unwrap() < 12.);
    assert_eq!(wert(&v, "Kehlnaht a"), ["4", "3"]);
    assert!(v.eingabe["SA-01"].is_object());
    assert!(v.ausnutzung.unwrap() <= 1.);

    // Ohne gültige Bestätigung des Stabs bleibt es beim Stab.
    let mut alt = stand.clone();
    alt.stahlbau
        .get_mut("ST-01")
        .unwrap()
        .binden("früherer Lauf", "ST-01");
    assert_eq!(vorschlag(&p, &alt, "ST-01").nachweis, STAHL);
}
#[test]
fn anschluss_ohne_ausreichenden_kandidaten() {
    let (p, mut stand) = stahlanschluss::tests::beispiel("DE");
    // V = 1,35 · 600 · 3 = 2430 kN, je Schraube 405 kN statt höchstens 94 kN.
    stand.system.lasten[0].v = [0., 0., -600.];
    bestaetigen(&p, &mut stand);
    let s = &stand.system;
    let (m, l) = rechne(&p, s);
    let r =
        stahlanschluss::suche::suchen(&stand.stahlanschluss, s, &s.teile[0], &s.bestaetigt, &m, &l)
            .unwrap();
    let a = &r[0].auswahl;
    assert!(a.gewaehlt.is_none() && a.geprueft > 0);
    assert!(a.beste.as_ref().unwrap().1.ausnutzung > 405. / 94.);
}
#[test]
fn stuetzenfuss_mit_kleinster_belegter_platte() {
    let (_, stand, m, l) = stuetzenfuss::tests::beispiel(true);
    let s = &stand.system;
    let t = &s.teile[0];
    let suche = |e: &stuetzenfuss::Eingabe| {
        stuetzenfuss::suche::suchen(e, s, t, &s.bestaetigt, &m, &l)
            .unwrap()
            .unwrap()
    };
    let e = stand.stuetzenfuss.as_ref().unwrap();
    // Dünnere Platten und andere Anker brauchen einen neuen Beleg für die
    // starre Platte. Ohne offene Punkte bleibt die vorhandene Ausführung.
    let r = suche(e);
    let (k, _, b) = r.auswahl.gewaehlt.as_ref().unwrap();
    assert!(b.reicht() && b.offen.is_empty(), "{b:?}");
    assert_eq!(k.anker(), "HPM 20 L");
    nah(k.t_mm(), 45., 1e-9);

    // Vorhandene 6 mm: dicker ist auf der sicheren Seite, dünner gibt es nicht.
    let mut duenn = e.clone();
    stuetzenfuss::suche::dicke_setzen(&mut duenn, &t.id, 6.);
    let r = suche(&duenn);
    let (k, _, b) = r.auswahl.gewaehlt.as_ref().unwrap();
    assert!(b.offen.is_empty());
    assert!(k.t_mm() > 6. && k.t_mm() <= 45.);

    assert!(
        stuetzenfuss::suche::suchen(&Default::default(), s, t, &s.bestaetigt, &m, &l)
            .unwrap()
            .is_none()
    );
}
#[test]
fn aluminiumrohr_aus_dem_modell() {
    // Drei Rohre mit 5 mm Wand, 3 m, 0,8 kN/m. w = 5 q L⁴ / (384 E I) mit
    // I = π (D⁴ − d⁴) / 64: 36,60 mm, 14,49 mm und 7,14 mm bei 15 mm Grenze.
    let (p, mut s, e) = aluminium::tests::probe(false);
    let rohr = |t: &mut Körper, d: f64| {
        (t.b, t.h) = (d, d);
        t.stahlprofil = Some(
            serde_json::from_value(json!({
                "form":"RohrWarm","steg_mm":5.0,"gurt_mm":0.0,"radius_mm":0.0,"innenradius_mm":0.0
            }))
            .unwrap(),
        );
    };
    rohr(&mut s.teile[0], 0.1);
    for (i, d) in [(2, 0.06), (3, 0.08)] {
        let mut t = s.teile[0].clone();
        t.id = format!("AL-0{i}");
        let y = f64::from(i);
        t.punkte = Some([[0., y, 0.], [3., y, 0.]]);
        rohr(&mut t, d);
        s.teile.push(t);
        for mut lager in s.lager[..2].to_vec() {
            lager.ort[1] = y;
            s.lager.push(lager);
        }
    }
    s.bestaetigt = s.stand(&p);
    let mut stand = Stand::neu(&p);
    stand.system = s;
    stand.aluminium = Some(e);
    let v = vorschlag(&p, &stand, "AL-01");
    assert_eq!(v.nachweis, ALUMINIUM);
    assert!(offen(&v).is_empty(), "{:?}", v.offen);
    assert_eq!(v.geprueft, 2);
    assert_eq!(wert(&v, "Höhe"), ["100", "80"]);
    nah(v.ausnutzung.unwrap(), 0.96579485, 1e-5);
    assert!(v.eingabe["koerper"]["stahlprofil"].is_object());

    // Dreifache Last: Auch das größte Rohr hat 21,4 mm. Keines reicht.
    for last in &mut stand.system.lasten {
        last.v = last.v.map(|x| 3. * x);
    }
    bestaetigen(&p, &mut stand);
    let v = vorschlag(&p, &stand, "AL-01");
    assert!(v.angaben.is_empty() && v.geprueft == 3);
    assert!(offen(&v)[0].contains("Kein Kandidat reicht aus"));

    stand.aluminium = None;
    let v = vorschlag(&p, &stand, "AL-01");
    assert!(v.offen[0].contains("Aluminium-Angaben fehlen"));
}
#[test]
fn duebelzahl_nach_handrechnung() {
    // Nc = 1264,58 kN, PRd = 49,245 kN, zwei Reihen. Sechs Dübel je Reihe und
    // Hälfte geben η = 0,467 < 0,5, sieben geben η = 0,545.
    let (p, s, e) = verbund::tests::probe(false);
    let mut stand = Stand::neu(&p);
    stand.system = s;
    stand.verbund = Some(e);
    let v = vorschlag(&p, &stand, "VT-01");
    assert_eq!(v.nachweis, VERBUND);
    assert_eq!(wert(&v, "Dübel je Trägerhälfte"), ["14", "7"], "{v:?}");
    // Geprüft von 2 bis 7.
    assert_eq!(v.geprueft, 6);
    assert!(offen(&v).is_empty(), "{:?}", v.offen);
    assert_eq!(v.eingabe["traeger"][0]["je_haelfte"], 7);

    // Zu enge Durchbiegungsgrenze: mehr Dübel helfen nicht.
    stand.verbund.as_mut().unwrap().traeger[0].zulaessig[1] = 0.01;
    let v = vorschlag(&p, &stand, "VT-01");
    assert!(v.angaben.is_empty());
    assert!(offen(&v)[0].contains("Kein Kandidat reicht aus"));

    // Ohne belegte Halterung im Bauzustand ist kein Kandidat erfüllt.
    let e = stand.verbund.as_mut().unwrap();
    e.traeger[0].zulaessig[1] = 24.;
    e.traeger[0].gehalten = false;
    let v = vorschlag(&p, &stand, "VT-01");
    assert!(offen(&v).iter().any(|x| x.contains("Seitliche Halterung")));
}
#[test]
fn zustaendigkeit() {
    let (p, stand) = stahlbau::tests::beispiel("DE");
    let s = &stand.system;
    let (netz, lauf) = rechne(&p, s);
    let a = Auftrag {
        stand: &stand,
        run: &s.bestaetigt,
        netz: &netz,
        lauf: &lauf,
    };
    let teil = |material: &str| Körper {
        id: "X".into(),
        rolle: Rolle::Tragend,
        material: material.into(),
        ..Default::default()
    };
    for fremd in [
        "Stahlbeton C30/37",
        "Betonstahl B500B",
        "GL24h",
        "Mauerwerk",
    ] {
        assert!(suchen(&a, &teil(fremd)).unwrap().is_none(), "{fremd}");
    }
    for (eigen, nr) in [("S355J2", STAHL), ("EN AW-6082 T6", ALUMINIUM)] {
        assert_eq!(suchen(&a, &teil(eigen)).unwrap().unwrap().nachweis, nr);
    }
    let mut platte = s.teile[0].clone();
    platte.flaeche = true;
    assert!(suchen(&a, &platte).unwrap().is_none());
}
#[test]
fn reihenfolge_der_auswahl() {
    let befund = |eta: f64, offen: bool| {
        let mut b = Befund::default();
        b.merke(eta, "Fall", "Test");
        if offen {
            b.offen.insert("Angabe fehlt.".into());
        }
        Ok((Value::Null, b))
    };
    let suche = |werte: &[(f64, bool)]| {
        kleinster(werte.to_vec(), |k| k.0.to_string(), |k| befund(k.0, k.1))
    };
    // Der erste ohne offene Punkte gewinnt vor einem früheren mit.
    let a = suche(&[(1.2, false), (0.9, true), (0.8, false), (0.3, false)]);
    assert_eq!(a.gewaehlt.unwrap().0, (0.8, false));
    assert_eq!(a.geprueft, 3);
    let a = suche(&[(1.2, false), (0.9, true), (0.8, true)]);
    assert_eq!(a.gewaehlt.unwrap().0, (0.9, true));
    // Genau 1 reicht aus, ein ungültiger Rechenwert nie.
    assert!(suche(&[(1., false)]).gewaehlt.is_some());
    assert!(suche(&[(f64::NAN, false)]).gewaehlt.is_none());
    let a = suche(&[(3., false), (1.4, false), (2., false)]);
    assert_eq!(a.beste.unwrap().0, "1.4");
}
#[test]
fn zahlen_mit_komma() {
    assert_eq!(
        [mm(300.), mm(10.7), mm(0.788_55)],
        ["300", "10,7", "0,79"].map(String::from)
    );
}
#[test]
fn suche_behaelt_die_drehung() {
    let (p, mut stand) = stahlbau::tests::beispiel("DE");
    profil(&mut stand, "IPE 400");
    crate::profildrehung_test::aufstellen(&mut stand.system);
    bestaetigen(&p, &mut stand);
    let v = vorschlag(&p, &stand, "ST-01");
    assert_eq!(wert(&v, "Profil"), ["IPE 400", "IPE 300"], "{v:?}");
    nah(v.ausnutzung.unwrap(), 0.788554775, 1e-5);
    // Der Vorschlag nennt nur Querschnittswerte. Die Annahme lässt die Drehung
    // am Bauteil unverändert.
    let teil = |s: &System| s.teile.iter().find(|t| t.id == "ST-01").unwrap().clone();
    let vorher = teil(&stand.system);
    assert_eq!(vorher.profildrehung, 90.);
    crate::bemessung::annahme::masse_setzen(&mut stand.system, &v).unwrap();
    let nachher = teil(&stand.system);
    assert_eq!((vorher.h, nachher.h), (0.4, 0.3));
    assert_ne!(nachher.stahlprofil, vorher.stahlprofil);
    assert_eq!(nachher.profildrehung, 90.);
}
#[test]
fn stuetzenfuss_folgt_der_drehung() {
    // Stütze samt Kopflast um 90° um die Lotrechte gedreht.
    let (p, mut stand, m, l) = stuetzenfuss::tests::beispiel(true);
    let e = stand.stuetzenfuss.clone().unwrap();
    let eta = |s: &System, m: &Netz, l: &Lauf| {
        let r = stuetzenfuss::suche::suchen(&e, s, &s.teile[0], &s.bestaetigt, m, l)
            .unwrap()
            .unwrap();
        let (k, _, b) = r.auswahl.gewaehlt.unwrap();
        (k.t_mm(), b.ausnutzung)
    };
    let gerade = eta(&stand.system, &m, &l);
    let s = &mut stand.system;
    s.teile[0].profildrehung = 90.;
    let q = s.lasten.iter_mut().find(|x| x.fall == "Q").unwrap();
    q.v = [-q.v[1], q.v[0], 0.];
    s.bestaetigt = s.stand(&p);
    let (m, l) = rechne(&p, s);
    let gedreht = eta(s, &m, &l);
    assert_eq!(gedreht.0, gerade.0);
    nah(gedreht.1, gerade.1, 1e-6);
}
#[test]
fn brand_folgt_der_drehung() {
    let eta = |stehend: bool| {
        let (p, mut stand) = stahlbrand::tests::beispiel("DE");
        let s = &mut stand.system;
        if stehend {
            crate::profildrehung_test::aufstellen(s);
        }
        s.bestaetigt = s.stand(&p);
        let (m, l) = rechne(&p, s);
        let t = &s.teile[0];
        stahlbrand::suche::Vorlage::neu(&stand.stahlbrand["BR-01"], s, t, &m, &l)
            .unwrap()
            .pruefen(t)
            .unwrap()
            .ausnutzung
    };
    let liegend = eta(false);
    assert!(liegend > 0.);
    nah(eta(true), liegend, 1e-6);
}
