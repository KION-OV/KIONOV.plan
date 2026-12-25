use super::*;
use crate::{
    arbeit,
    bettung::Bettung,
    entwurf,
    norm::{Aktion, Art as Wirkung},
    system::Lager,
};
use std::{path::Path, sync::atomic::AtomicBool};
#[test]
fn trennwand_mit_ueberlagerter_oeffnung() {
    use crate::{bilanz::Quelle, plan::Bauteil};
    let mut p = Plan::neu();
    let t = Bauteil {
        token: "W".into(),
        a: Pt { x: 1., y: 1. },
        b: Pt { x: 4., y: 5. },
        art: "Wand".into(),
        dicke: 0.1,
        hoehe: 3.,
        geschoss: 0,
        bezug: None,
        fach: Quelle::default(),
    };
    let loch = |z, h| Bauteil {
        token: "T".into(),
        a: Pt { x: 2.8, y: 3.4 },
        b: Pt { x: 2.2, y: 2.6 },
        art: "Tür".into(),
        dicke: 0.1,
        hoehe: h,
        geschoss: 0,
        bezug: Some("W".into()),
        fach: Quelle {
            bruestung_m: Some(z),
            ..Default::default()
        },
    };
    p.teile = vec![loch(0., 2.), loch(2.5, 0.5)];
    let a = Ansatz {
        wichte: 20.,
        ..Default::default()
    };
    let w = fest(&p, &t, &a, "P", 1.3).unwrap();
    assert_eq!(w.len(), 3);
    assert!(
        (w.iter()
            .map(|l| -l.v[2] * l.linie.as_ref().unwrap().laenge())
            .sum::<f64>()
            - 25.)
            .abs()
            < 1e-8
    );
    p.teile.push(loch(1.5, 1.));
    assert!(fest(&p, &t, &a, "P", 1.3).is_err());
}
fn zuordnung(t: &Bauteil, quelle: &str) -> Ansatz {
    let mut a = Ansatz {
        beleg: quelle.into(),
        ..Default::default()
    };
    match t.art.as_str() {
        "Wand" if t.dicke < 0.2 => {
            a.art = Art::Fest;
            a.wichte = 12.;
        }
        "Wand" | "Gründung" | "Decke" | "Dach" => {
            a.art = Art::Schale;
            a.material = "C30/37".into();
            a.e_gpa = 33.;
            a.nu = 0.2;
            a.wichte = 25.;
            if t.art == "Dach" {
                a.g = 1.5;
            } else if t.art != "Wand" {
                a.q = 2.;
            }
        }
        "Bodenaufbau" => {
            a.art = Art::Aufbau;
            a.g = 2.;
        }
        "Treppe" => {
            a.art = Art::Treppe;
            a.g = 5.;
            a.q = 3.;
        }
        "Fenster" | "Tür" => {
            a.art = Art::Fuellung;
            a.g = 0.5;
        }
        "Maß" | "Luftauslass" | "Leuchte" => {
            a.art = Art::Ohne;
            a.beleg="Zeichenhilfe oder leichte Ausstattung in der Auflast der jeweiligen Gebäudefläche enthalten. Nur Vergleichsmodell.".into();
        }
        // STR-11 · Das Vergleichsmodell bildet Dach und Anbau weiterhin nur
        // über die Geschossplatten ab. Der Entfall ist hier begründet.
        "Freie Platte" | "Dachfläche" | "Kellerwand" => {
            a.art = Art::Ohne;
            a.beleg = "Freier Baukörper außerhalb des bisherigen Vergleichsmodells. Kein Ansatz im Softwarevergleich.".into();
        }
        x => panic!("Unerwartete Bauteilart {x}"),
    }
    a
}
fn haus(p: &Plan, land: &str, region: &str, teilung: usize) -> entwurf::Stand {
    let mut stand = entwurf::Stand::neu(p);
    let quelle =
        "Synthetische Prüfannahme zum Softwarevergleich. Kein Vorgabewert für die Bemessung."
            .to_string();
    let mut blatt = Eingabe::neu(p);
    for t in &p.teile {
        let a = zuordnung(t, &quelle);
        blatt.ansaetze.insert(t.token.clone(), a);
    }
    let h = blatt.vorbereiten(p, &stand.system).unwrap();
    assert_eq!(h.frei, 0);
    blatt.bindung = h.bindung;
    let mut s = h.system;
    let g = &p.geschosse[0];
    let grund = s.teile.iter_mut().find(|t| t.id == g.platte).unwrap();
    grund.bettung = Some(Bettung {
        ks: 20.,
        nur_druck: false,
        quelle: quelle.clone(),
        grenze_kpa: Some(250.),
        setzung_mm: Some(20.),
    });
    let z = g.mitte;
    let z1 = p.geschosse[1].mitte;
    s.lager = vec![
        Lager {
            ort: [0., 0., z],
            fix: [true, true, false, false, false, false],
            ..Default::default()
        },
        Lager {
            ort: [8., 0., z],
            fix: [false, true, false, false, false, false],
            ..Default::default()
        },
        Lager {
            ort: [16., 2., z1],
            fix: [false, false, true, false, false, false],
            ..Default::default()
        },
        Lager {
            ort: [16., 8., z1],
            fix: [false, false, true, false, false, false],
            ..Default::default()
        },
    ];
    s.teilung = teilung;
    s.zielweite = std::env::var("STRUCT_HAUS_ZIELWEITE")
        .ok()
        .map(|v| v.parse().unwrap());
    if p.modell.is_none() {
        s.modellkennung = "Vergleich-Gesamtgebaeude".into();
    }
    s.annahmen="Synthetische Softwareprüfung. Massivbau mit monolithischen Anschlüssen und horizontal geführter Flächenbettung. Der Anbau steht an beiden freien Ecken auf vertikalen Einzellagern. Treppen als Einfeldläufe ohne Steifigkeitsbeitrag. Gewicht nach Wandachsen ohne Knotenabzug. Gemeinsame variable Belegung aller Geschosse zu Vergleichszwecken. Klima, Bauzustände, weitere Laststellungen, Brand, Erdbeben, Grundbruch und Detailnachweise nicht abgedeckt.".into();
    let at = land == "AT";
    s.norm = Some(crate::norm::Ansatz {
        country: land.into(),
        region: region.into(),
        generation: 1,
        basis: if at {
            "ÖNORM EN 1990:2013-03-15 + ÖNORM B 1990-1:2013-01-01"
        } else {
            "DIN EN 1990:2010-12 + DIN EN 1990/NA:2010-12 + A1:2024-05"
        }
        .into(),
        probe: true,
        geltung: quelle.clone(),
        aktionen: BTreeMap::from([
            (
                "G".into(),
                Aktion {
                    art: Wirkung::G,
                    kategorie: "Eigengewicht und ständige Auflast".into(),
                    quelle: quelle.clone(),
                    gamma: [1., 1.35],
                    ..Default::default()
                },
            ),
            (
                "Q".into(),
                Aktion {
                    art: Wirkung::Q,
                    kategorie: "Nutzung und Treppen · Kontrollstellung".into(),
                    quelle,
                    alpha: 1.,
                    gamma: [0., 1.5],
                    psi: Some([0.7, 0.5, 0.3]),
                    ..Default::default()
                },
            ),
        ]),
        ..Default::default()
    });
    let nochmal = blatt.vorbereiten(p, &s).unwrap();
    assert_eq!(nochmal.system, s);
    let mut falsch = s.clone();
    falsch.lasten.pop();
    assert!(blatt.vorbereiten(p, &falsch).is_err());
    let mut falsch = s.clone();
    falsch.teile[0].material = "Direkt bearbeitet".into();
    assert!(blatt.vorbereiten(p, &falsch).is_err());
    let m = s.netz(p).unwrap();
    eprintln!(
        "{land} · {} Knoten, {} Elemente, {} Fälle, {} Lasten",
        m.punkte.len(),
        m.schalen.len(),
        m.faelle.len(),
        s.lasten.len()
    );
    for (fall, name) in m.faelle.iter().enumerate().take(2) {
        let soll = h
            .summe
            .iter()
            .filter(|((f, _), _)| f == name)
            .map(|(_, q)| q)
            .sum::<f64>();
        let ist = m
            .lasten
            .iter()
            .filter(|(_, j, _, f)| *f == fall && *j == 2)
            .map(|(_, _, z, _)| -z)
            .sum::<f64>();
        eprintln!("{name} · {soll} / {ist} kN");
        assert!((soll - ist).abs() < 1e-6);
    }
    s.pruefer = "Softwarevergleich · keine Freigabe".into();
    s.bestaetigt = s.stand(p);
    stand.system = s;
    stand.gebaeude = Some(blatt);
    stand.markierung = Some(g.platte.clone());
    stand
}
#[test]
#[ignore = "Benötigt das lokale PLAN-Referenzhaus im Format 2"]
fn referenzhaus() {
    let datei = std::env::var_os("STRUCT_HAUS_PLAN").expect("STRUCT_HAUS_PLAN");
    let datei = Path::new(&datei);
    let p = Plan::oeffnen(datei, &AtomicBool::new(false)).unwrap();
    assert_eq!(p.geschosse.len(), 3);
    let n = std::env::var("STRUCT_HAUS_TEILUNG")
        .unwrap_or("1".into())
        .parse()
        .unwrap();
    for (land, region) in [("DE", "Bayern"), ("AT", "Tirol")] {
        let stand = haus(&p, land, region, n);
        let b = arbeit::erneut(&p, &stand).unwrap();
        assert_eq!(b["sourceModel"]["origin"], "struct-input");
        assert_eq!(b["surfaceMembers"]["members"].as_array().unwrap().len(), 25);
        assert!(b["plateBedding"]["plates"][0]["areaM2"]
            .as_f64()
            .is_some_and(|x| (x - 88.).abs() < 1e-5));
        assert_eq!(b["syntheticAssumptions"], true);
        assert_eq!(b["designApproved"], false);
        if let Some(aus) = std::env::var_os("STRUCT_HAUS_EXPORT") {
            use std::fs;
            let dir = Path::new(&aus).join(land);
            assert!(dir.is_absolute() && !dir.exists());
            fs::create_dir_all(&dir).unwrap();
            fs::copy(datei, dir.join("Haus.kplan")).unwrap();
            let pfad = dir.join("Tragwerk.json");
            entwurf::speichern(&pfad, &p, &stand).unwrap();
            assert_eq!(entwurf::lesen(&pfad, &p).unwrap(), stand);
            let bytes = serde_json::to_vec(&b).unwrap();
            eprintln!("{land} · {} Bytes", bytes.len());
            fs::write(dir.join("Bericht.json"), bytes).unwrap();
        }
    }
    p.aktuell().unwrap();
}
/// STR-11 · Der offene Stand aus PLAN ohne Datei. Die bisherigen Teile lassen
/// sich zuordnen, Dach und Anbau bleiben ohne eigenen Ansatz offen.
#[test]
fn freie_bauteile_des_referenzhauses_bleiben_ohne_ansatz_offen() {
    let beleg = "Synthetische Prüfannahme zum Softwarevergleich.";
    let neu = crate::plan::uebergabe_test::referenz(true);
    let alt = crate::plan::uebergabe_test::referenz(false);
    let vorschau = |p: &Plan, freie: bool| {
        let mut blatt = Eingabe::neu(p);
        for t in p.teile.iter().filter(|t| freie || !t.frei()) {
            blatt.ansaetze.insert(t.token.clone(), zuordnung(t, beleg));
        }
        blatt.vorbereiten(p, &System::quelle(p)).unwrap()
    };
    let (a, b) = (vorschau(&alt, false), vorschau(&neu, false));
    assert_eq!(a.frei, 0);
    assert_eq!(b.frei, 4);
    assert_eq!(a.system.lasten, b.system.lasten);
    assert_eq!(a.summe, b.summe);
    assert_eq!(a.system.teile[..], b.system.teile[..a.system.teile.len()]);
    assert!(b.system.netz(&neu).is_err());
    // Ohne Datei zulässig, als Beispiel oder eigenes Tragwerk nicht.
    assert!(neu.pfad.is_none());
    let mut beispiel = neu.clone();
    beispiel.bezug.beispiel = true;
    let mut eigen = neu.clone();
    eigen.bezug.projekt_id = "struct-local-1".into();
    for p in [&beispiel, &eigen] {
        assert!(Eingabe::neu(p).vorbereiten(p, &System::quelle(p)).is_err());
    }
    let c = vorschau(&neu, true);
    assert_eq!(c.frei, 0);
    assert_eq!(c.system.lasten, a.system.lasten);
    // Auch die Gruppenvorlage schlägt freie Baukörper nicht als tragend vor.
    for t in neu.teile.iter().filter(|t| t.frei()) {
        assert_eq!(serien::start(t).art, Art::Einzel);
    }
}
/// STR-11 · Walzprofil und geneigte Dachfläche in der vorhandenen Mechanik.
#[test]
fn stuetze_und_dachflaeche_aus_plan_zuordnen() {
    use crate::plan::uebergabe_test::{plan, rechteck};
    let p = plan(serde_json::json!({
        "tragwerk":{"stuetzen":{"1":{"id":1,"ebene":0,"fuss":{"x":1,"y":1},"querschnitt":{"form":"profil","reihe":"heb","nenn":200},"drehung":90.0,"stoff":"ST","typ":"X"}}},
        "volumes":{"bodies":[{"id":"D","label":"Pultdach","kind":"roof","level":"1","z":3.2,"depth":0.2,"ring":rechteck(0.,0.,6.,5.),"cuts":[],"pitch":45.0,"angle":0.0,"ridge":1.0}]},
        "tragangaben":{"liste":{"koerper/D":{"tragend":true,"quelle":"Statik","stand":"2026-10"}}}
    }));
    let s = System::quelle(&p);
    let teil = |id: &str| &p.teile[p.index(id).unwrap()];
    let mut blatt = Eingabe::neu(&p);
    let offen = blatt.vorbereiten(&p, &s).unwrap().frei;
    let basis = Ansatz {
        beleg: "Synthetische Prüfannahme".into(),
        material: "Test".into(),
        e_gpa: 210.,
        nu: 0.3,
        wichte: 78.5,
        ..Default::default()
    };
    let stab = Ansatz {
        art: Art::Stab,
        stab: Some(serien::stab(teil("stuetze/1"))),
        ..basis.clone()
    };
    let mut falsch = stab.clone();
    falsch.stab.as_mut().unwrap().hoehe_m = 0.3;
    assert!(falsch.pruefen(teil("stuetze/1")).is_err());
    blatt.ansaetze.insert("stuetze/1".into(), stab);
    let dach = Ansatz {
        art: Art::Schale,
        g: 1.,
        ..basis
    };
    blatt.ansaetze.insert("koerper/D".into(), dach);
    let v = blatt.vorbereiten(&p, &s).unwrap();
    assert_eq!(v.frei, offen - 2);
    let summe = |art: &str| v.summe[&("G".to_string(), art.to_string())];
    // HEB 200 mit A = 78,08 cm² und 3,00 m Länge
    assert!((summe("Stütze") - 3. * 78.08e-4 * 78.5).abs() < 2e-3);
    let flaeche = 30. * 2_f64.sqrt();
    assert!((summe("Dachfläche") - flaeche * (0.2 * 78.5 + 1.)).abs() < 1e-6);
    let k = v.system.teile.iter().find(|t| t.id == "koerper/D").unwrap();
    assert!(k.grund.contains("Statik · 2026-10"));
}
