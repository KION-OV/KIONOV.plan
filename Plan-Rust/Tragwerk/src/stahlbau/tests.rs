use super::stabilitaet::Haltung;
use super::*;
use crate::{
    entwurf::{self, Stand},
    fem,
    norm::{Aktion, Ansatz, Art},
    plan::Plan,
    system::{Lager, Last},
};

fn nah(ist: f64, soll: f64, grenze: f64) {
    assert!((ist - soll).abs() < grenze, "{ist} statt {soll}");
}

pub(crate) fn einfeld_s355(land: &str, region: &str, run: &str, id: &str) -> Eingabe {
    let mut v = beispiel(land).1.stahlbau.remove("ST-01").unwrap();
    v.region = region.to_string();
    v.bestaetigt = v.schluessel(run, id);
    v
}
pub(crate) fn beispiel(land: &str) -> (Plan, Stand) {
    let p = Plan::neu();
    let mut stand = Stand::neu(&p);
    let s = &mut stand.system;
    let de = land == "DE";
    let region = if de { "Bayern" } else { "Tirol" };
    let basis = if de {
        "DIN EN 1990:2010-12 + DIN EN 1990/NA:2010-12 + A1:2024-05"
    } else {
        "ÖNORM EN 1990:2013-03-15 + ÖNORM B 1990-1:2013-01-01"
    };
    let probe = "Nur Softwarevergleich mit synthetischen Parametern. Keine Projektgeltung.";
    s.name = format!("IPE 300 · {land} · synthetischer Softwaretest");
    s.revision = "E1".into();
    s.teilung = 1;
    s.teile.push(Körper {
        id: "ST-01".into(),
        rolle: Rolle::Tragend,
        punkte: Some([[0.; 3], [6., 0., 0.]]),
        versatz: Some([0.; 3]),
        gelenke: Some([false; 2]),
        b: 0.15,
        h: 0.3,
        stahlprofil: Some(Profil::ipe300()),
        material: "S355JR · Test".into(),
        e_gpa: 210.,
        nu: Some(0.3),
        ..Default::default()
    });
    for b in [false, true] {
        s.lager.push(Lager {
            ort: [if b { 6. } else { 0. }, 0., 0.],
            fix: [!b, true, true, true, false, false],
            ..Default::default()
        });
    }
    s.annahmen = "Synthetische Gleichlast 10 kN/m einschließlich Eigengewicht.".into();
    s.lasten.push(Last {
        id: "ST-01".into(),
        fall: "G".into(),
        v: [0., 0., -10.],
        manuelles_gewicht: true,
        ..Default::default()
    });
    s.norm = Some(Ansatz {
        country: land.into(),
        region: region.into(),
        basis: basis.into(),
        generation: 1,
        geltung: probe.into(),
        probe: true,
        aktionen: BTreeMap::from([(
            "G".into(),
            Aktion {
                art: Art::G,
                kategorie: "ständig".into(),
                quelle: "Prüfwert 6.10".into(),
                gamma: [1., 1.35],
                ..Default::default()
            },
        )]),
        ..Default::default()
    });
    s.pruefer = "Softwaretest".into();
    s.bestaetigt = s.stand(&p);
    let mut v = Eingabe {
        land: land.into(),
        region: region.into(),
        norm: if de {
            "DIN EN 1993-1-1:2010-12 + A1:2014-07 + NA:2015-08 · Test"
        } else {
            "ÖNORM EN 1993-1-1:2014-10-15 + ÖNORM B 1993-1-1:2017-11-01 · Test"
        }
        .into(),
        anwendung: probe.into(),
        quelle: "Synthetischer Vergleich zu 6.1, 6.2 und 6.3. Kein nationaler Parameterbeleg."
            .into(),
        national: NationaleWerte {
            de_2015: de,
            gamma_m0: 1.,
            gamma_m1: 1.1,
            eta_schub: 1.2,
        },
        stahl: Stahl {
            sorte: "S355JR".into(),
            nenn: 355,
            fy_mpa: 355.,
            fu_mpa: 510.,
            abgedeckt_bis_mm: 40.,
            produkt: "Synthetisch · Tabelle 3.1, EN 10025-2".into(),
        },
        knicklaenge_m: [6.; 3],
        stabilitaet:
            "Synthetischer Einfeldträger mit Gabelauflagern und Gleichlast im Schubmittelpunkt."
                .into(),
        kippen: Kippen {
            art: Haltung::Gabel,
            laenge_m: 6.,
            k: 1.,
            kw: 1.,
            c1: 1.127,
            c2: 0.454,
            zg_mm: 0.,
            beleg: "NCCI SN003a, Einfeldträger mit Gleichlast, z_g = 0.".into(),
            ..Default::default()
        },
        gzg: std::array::from_fn(|_| Grenze {
            aktiv: true,
            relativ: true,
            y: 300.,
            z: 300.,
            ..Default::default()
        }),
        gzg_beleg: "Synthetischer Grenzwert L/300 für die Rechenkontrolle".into(),
        ungeschwaecht: true,
        ausgesteift: true,
        regeln: true,
        ..Default::default()
    };
    v.bestaetigt = v.schluessel(&s.bestaetigt, "ST-01");
    stand.stahlbau.insert("ST-01".into(), v);
    (p, stand)
}

#[test]
fn profil_und_torsion() {
    // Unabhängige tabellierte Kennwerte, Rundungen der Tabelle berücksichtigen.
    for (p, b, h, a, iy, iz, it, wy) in [
        (
            Profil::ipe300(),
            0.15,
            0.3,
            53.8,
            8356.,
            603.7,
            19.91,
            628.3,
        ),
        (Profil::heb200(), 0.2, 0.2, 78.1, 5696., 2003., 59.70, 642.5),
    ] {
        let w = p.werte(b, h).unwrap();
        nah(w.a_mm2 * 1e-2, a, 0.05);
        nah(w.iy_mm4 * 1e-4, iy, 0.5);
        nah(w.iz_mm4 * 1e-4, iz, 0.5);
        nah(w.j_mm4 * 1e-4, it, 1e-8);
        nah(w.wpl_y_mm3 * 1e-3, wy, 0.1);
        assert!(
            p.fem(b, h * 1.01).is_err(),
            "Tabellenbezug muss sich bei Geometrieänderung lösen"
        );
    }
    let q = Profil::default().werte(0.1, 0.1).unwrap();
    nah(q.j_mm4 / 100f64.powi(4), 0.140577, 1e-6);
    nah(q.wt_mm3 / 100f64.powi(3), 0.208, 0.001);
    let rohr = Profil {
        form: Form::RohrWarm,
        steg_mm: 8.,
        ..Default::default()
    };
    let c = rohr.werte(0.2, 0.2).unwrap();
    assert!(rohr
        .brandwerte(0.2, 0.2, 355.)
        .unwrap()
        .umfang_drei_mm
        .is_none());
    let fire = Profil::ipe300().brandwerte(0.15, 0.3, 355.).unwrap();
    nah(fire.umfang_mm, 1160., 0.1);
    nah(fire.umfang_drei_mm.unwrap(), 1010., 0.1);
    assert_eq!((fire.klasse_druck, fire.klasse_my), (4, 1));
    nah(c.j_mm4, 2. * c.iy_mm4, 1e-8);
    assert!(rohr.fem(0.2, 0.3).is_err());
    let mut rhs = Profil {
        form: Form::KastenKalt,
        steg_mm: 5.,
        radius_mm: 10.,
        innenradius_mm: 5.,
        ..Default::default()
    };
    let r = rhs.werte(0.1, 0.15).unwrap();
    nah(r.a_mm2, 2400. - 75. * (4. - std::f64::consts::PI), 1e-8);
    assert!(r.iy_mm4 > r.iz_mm4 && r.wt_mm3 > 0.);
    rhs.steg_mm = 51.;
    assert!(rhs.fem(0.1, 0.15).is_err());
}

#[test]
fn einfeldtraeger_gesamtmodell_de_at() {
    for land in ["DE", "AT"] {
        let (p, stand) = beispiel(land);
        let s = &stand.system;
        let m = s.netz(&p).unwrap();
        let l = fem::rechnen(&m, false).unwrap();
        let v = &stand.stahlbau["ST-01"];
        let e = rechnen(v, &s.teile[0], &s.bestaetigt, s, Some((&m, &l))).unwrap();
        assert_eq!(e.tragfaehigkeit.len(), 2);
        let z = e
            .tragfaehigkeit
            .iter()
            .max_by(|a, b| a.ausnutzung.total_cmp(&b.ausnutzung))
            .unwrap();
        nah(z.schnitt.max_abs[4], 60.75, 1e-7);
        nah(z.schnitt.orte_m[4], 3., 1e-7);
        nah(z.schnitt.max_abs[2], 40.5, 1e-7);
        assert_eq!((e.druckteile.klasse_druck, e.druckteile.klasse_my), (4, 1));
        assert!(e.druckteile.a_eff_mm2 < e.geometrie.a_mm2);
        let k = z.stab.as_ref().unwrap().kippen.as_ref().unwrap();
        // Sondereinwirkung im Schwerpunkt. Unabhängige Form der Lösung
        // Mcr=C1 π/L sqrt(E Iz G J) sqrt(1+π² E Iw/(L² G J)).
        nah(k.m_cr_knm, 101.490225, 1e-5);
        nah(k.m_b_rd_knm, 77.039670, 1e-5);
        nah(z.ausnutzung, 0.788554775, 1e-6);
        for f in &e.gebrauch {
            // Gelenkig gelagerter Balken, -5 q L⁴ / (384 E Iy).
            assert!(f.quer.abgleich_mm < 1e-8);
            nah(f.z_mm.wert, -9.616574, 1e-5);
            nah(f.z_mm.ort_m, 3., 1e-7);
            nah(f.ausnutzung.unwrap(), 9.616574 / 20., 1e-6);
        }
        assert_eq!(e.gebrauch.len(), 3);
        let export = ausgabe(&stand.stahlbau, s, &s.bestaetigt, &m, &l);
        assert_eq!(
            ausgabe(&Liste::new(), s, &s.bestaetigt, &m, &l)["coverage"]["blockedCount"],
            1
        );
        assert_eq!(export["designApproved"], false);
        assert!(export["members"][0]["result"]["stand"].is_string());
        assert_eq!(
            stand,
            serde_json::from_slice(&serde_json::to_vec(&stand).unwrap()).unwrap()
        );
        if let Some(dir) = std::env::var_os("STRUCT_STAHL_ORDNER") {
            let o = std::path::Path::new(&dir);
            let dst = o.join(format!("Stahl-{land}.json"));
            assert!(o.is_absolute() && o.is_dir() && !dst.exists());
            entwurf::speichern(&dst, &p, &stand).unwrap();
            assert_eq!(entwurf::lesen(&dst, &p).unwrap(), stand);
        }
        let mut v = v.clone();
        v.stahl.fy_mpa = 300.;
        assert!(rechnen(&v, &s.teile[0], &s.bestaetigt, s, Some((&m, &l))).is_err());
        v.region = "Wien".into();
        assert!(v.modell(s, &s.teile[0]).is_err());
    }
}

#[test]
fn querweg_mit_eigener_grenze_und_kombination() {
    let (p, mut stand) = beispiel("DE");
    let s = &mut stand.system;
    s.lasten[0].v = [0., 0.2, -10.];
    s.bestaetigt = s.stand(&p);
    let v = stand.stahlbau.get_mut("ST-01").unwrap();
    v.gzg[0].quer = Some(crate::querweg::Ziel::probe(12.));
    v.bestaetigt = v.schluessel(&s.bestaetigt, "ST-01");
    let m = s.netz(&p).unwrap();
    let l = fem::rechnen(&m, false).unwrap();
    let e = rechnen(v, &s.teile[0], &s.bestaetigt, s, Some((&m, &l))).unwrap();
    let f = e.gebrauch.iter().find(|f| f.familie == "SLS_CHAR").unwrap();
    let weg = |q: f64, i: f64| 5. * q * 6000_f64.powi(4) / (384. * 210000. * i);
    nah(
        f.quer.eta().unwrap(),
        weg(10., e.geometrie.iy_mm4).hypot(weg(0.2, e.geometrie.iz_mm4)) / 12.,
        1e-7,
    );
    assert!(f.quer.abgleich_mm < 1e-7);
    if let Some(dir) = std::env::var_os("STRUCT_MATERIAL_PROBEN") {
        crate::nachweisplan::pruefaufgabe(
            &mut stand,
            "ST-01",
            6,
            "Kombinierte Durchbiegung und Stabilität am IPE 300",
        );
        let datei = std::path::Path::new(&dir).join("Stahl-Querweg.json");
        assert!(!datei.exists());
        entwurf::speichern(&datei, &p, &stand).unwrap();
        assert_eq!(stand, entwurf::lesen(&datei, &p).unwrap());
    }
}

#[test]
fn biaxialitaet_torsion_und_stabilitaet() {
    let (_, mut stand) = beispiel("DE");
    let t = &mut stand.system.teile[0];
    t.stahlprofil = Some(Profil::heb200());
    t.b = 0.2;
    t.h = 0.2;
    let t = &stand.system.teile[0];
    let v = stand.stahlbau.get_mut("ST-01").unwrap();
    v.manuell = true;
    v.knicklaenge_m = [3.; 3];
    v.kippen.art = Haltung::Extern;
    v.kippen.mcr_knm = 200.;
    v.schnitte = vec![
        Handwert {
            fall: "Druck".into(),
            station_m: 0.,
            werte: [-200., 1., 0., 0., 20., 2.],
        },
        Handwert {
            fall: "Druck".into(),
            station_m: 3.,
            werte: [-200., 1., 20., 0.1, 10., 12.],
        },
        Handwert {
            fall: "Zug".into(),
            station_m: 6.,
            werte: [100., 1., 0., 0., 0., 0.],
        },
    ];
    v.bestaetigt = v.schluessel("Test", "ST-01");
    let e = rechnen(v, t, "Test", &stand.system, None).unwrap();
    assert_eq!(e.tragfaehigkeit.len(), 2);
    let a = &e.tragfaehigkeit[0];
    assert!(a.offen.iter().any(|o| o.contains("Wölb")));
    let stab = a.stab.as_ref().unwrap();
    assert!(stab.y.unwrap().n_cr_kn > stab.z.unwrap().n_cr_kn);
    assert!(stab.drill.is_some());
    let i = stab.interaktion.as_ref().unwrap();
    assert!(i.gl_661 > 0. && i.gl_662 > 0.);
    assert!(e.tragfaehigkeit[1].stab.as_ref().unwrap().y.is_none());
    v.schnitte[0].werte[0] = -5000.;
    v.bestaetigt = v.schluessel("Test", "ST-01");
    let e = rechnen(v, t, "Test", &stand.system, None).unwrap();
    assert!(e.tragfaehigkeit[0].ausnutzung > 1.);
}

/// Um 90° gedrehtes Profil mit einer Last, die in den Profilachsen gleich
/// liegt. Profil z liegt in Stab −y, −10 in Stab z wird also zu +10 in Stab y.
pub(crate) fn beispiel_quer(land: &str) -> (Plan, Stand) {
    let (p, mut stand) = beispiel(land);
    let s = &mut stand.system;
    s.teile[0].stahlprofil = Some(Profil::ipe300().mit_lage(true));
    s.lasten[0].v = [0., 10., 0.];
    s.bestaetigt = s.stand(&p);
    let v = stand.stahlbau.get_mut("ST-01").unwrap();
    v.bestaetigt = v.schluessel(&s.bestaetigt, "ST-01");
    (p, stand)
}
#[test]
fn gedrehtes_profil_mit_gedrehter_last_ergibt_dasselbe() {
    let lauf = |(p, stand): (Plan, Stand)| {
        let s = &stand.system;
        let m = s.netz(&p).unwrap();
        let l = fem::rechnen(&m, false).unwrap();
        let v = &stand.stahlbau["ST-01"];
        rechnen(v, &s.teile[0], &s.bestaetigt, s, Some((&m, &l))).unwrap()
    };
    let (a, b) = (lauf(beispiel("DE")), lauf(beispiel_quer("DE")));
    assert_eq!(a.tragfaehigkeit.len(), b.tragfaehigkeit.len());
    for (x, y) in a.tragfaehigkeit.iter().zip(&b.tragfaehigkeit) {
        for (u, v) in x.schnitt.max_abs.iter().zip(y.schnitt.max_abs) {
            nah(v, *u, 1e-7);
        }
        nah(y.ausnutzung, x.ausnutzung, 1e-9);
    }
    // Von Hand: M = 60,75 kNm, Ausnutzung 0,7886, w = 9,617 mm.
    let max = b
        .tragfaehigkeit
        .iter()
        .map(|x| x.ausnutzung)
        .fold(0., f64::max);
    nah(max, 0.788554775, 1e-6);
    assert_eq!(a.gebrauch.len(), b.gebrauch.len());
    for (x, y) in a.gebrauch.iter().zip(&b.gebrauch) {
        nah(y.z_mm.wert, x.z_mm.wert, 1e-7);
        nah(y.z_mm.wert, -9.616574, 1e-5);
        nah(y.y_mm.wert, 0., 1e-7);
        assert!(y.quer.abgleich_mm < 1e-8);
    }
}
#[test]
fn lotrechte_kragstuetze_in_beiden_lagen() {
    // Kopflast 10 kN in Welt-x, 3 m, w = F L³ / (3 E I). Steg in Welt-x mit
    // Iy = 8356 cm⁴: 5,129 mm. Um 90° gedreht mit Iz = 603,8 cm⁴: 70,98 mm.
    for (quer, soll) in [(false, 5.129), (true, 70.98)] {
        let (p, mut stand) = beispiel("DE");
        let s = &mut stand.system;
        let t = &mut s.teile[0];
        t.punkte = Some([[0.; 3], [0., 0., 3.]]);
        t.stahlprofil = Some(Profil::ipe300().mit_lage(quer));
        s.lager.truncate(1);
        s.lager[0].fix = [true; 6];
        s.lasten[0].v = [10., 0., 0.];
        s.lasten[0].punkt = Some([0., 0., 3.]);
        s.bestaetigt = s.stand(&p);
        let m = s.netz(&p).unwrap();
        let l = fem::rechnen(&m, false).unwrap();
        let kopf = m.punkte.iter().position(|q| q[2] > 2.999).unwrap();
        let j = m.faelle.iter().position(|f| f == "G").unwrap();
        nah(l.faelle[j].u[kopf][0], soll, soll * 0.002);
        // Fußmoment 30 kNm: um die starke oder um die schwache Achse.
        let reihe = stabschnitt::im_profil(&s.teile[0], &m, &l, &[0]).unwrap();
        let [_, _, _, _, my, mz] = reihe.cases[j].samples[0].values;
        nah(my.abs(), if quer { 0. } else { 30. }, 1e-6);
        nah(mz.abs(), if quer { 30. } else { 0. }, 1e-6);
    }
}
#[test]
fn profillage_aendert_nur_die_achsen() {
    let (p, q) = (Profil::ipe300(), Profil::ipe300().mit_lage(true));
    // Ohne Drehung bleibt die gespeicherte Form wie bisher.
    assert!(serde_json::to_value(&p).unwrap().get("quer").is_none());
    let w = serde_json::to_value(&q).unwrap();
    assert_eq!(w["quer"], true);
    assert_eq!(serde_json::from_value::<Profil>(w).unwrap(), q);
    let ([a, iy, iz, j], [a2, iy2, iz2, j2]) =
        (p.fem(0.15, 0.3).unwrap(), q.fem(0.15, 0.3).unwrap());
    assert_eq!([a, iy, iz, j], [a2, iz2, iy2, j2]);
    assert!(iy > 13. * iz);
    assert_eq!(p.katalog_key(0.15, 0.3), q.katalog_key(0.15, 0.3));
    assert_eq!(
        p.werte(0.15, 0.3).unwrap().iy_mm4,
        q.werte(0.15, 0.3).unwrap().iy_mm4
    );
}
