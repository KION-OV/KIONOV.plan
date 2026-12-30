//! Synthetische Vergleichsrechnung mit dem eingefrorenen STRUCT-Modell.
use serde_json::Value;
use std::sync::atomic::AtomicBool;
#[test]
fn vergleich_am_struct_referenzstand() -> Result<(), String> {
    let v: Value = serde_json::from_str(include_str!("referenzhaus/Projekt.json")).unwrap();
    let bytes = |v: &Value| serde_json::to_vec(v).unwrap();
    let zahl = |v: &Value| v.as_u64().unwrap() as u32;
    let rows = v["rows"]
        .as_object()
        .unwrap()
        .iter()
        .map(|(token, r)| {
            (
                token.clone(),
                tragwerk::Zeile {
                    floor: zahl(&r["floor"]),
                    local: zahl(&r["local"]),
                    class: r["class"].as_str().unwrap().into(),
                    host: r["host"].as_str().map(Into::into),
                    payload: bytes(&r["payload"]),
                },
            )
        })
        .collect();
    let stop = AtomicBool::new(false);
    let mut p = tragwerk::Plan::lesen(
        &tragwerk::Abbild {
            project: bytes(&v["project"]),
            rows,
            nummer: 0,
            digest: String::new(),
            solar: vec![],
        },
        &stop,
    )?;
    // Der eingefrorene STRUCT-Stand enthält die vier freien Körper noch nicht.
    let anzahl = p.teile.len();
    p.teile.retain(|t| !t.frei());
    assert_eq!(anzahl - p.teile.len(), 4);
    let v: Value = serde_json::from_str(include_str!("referenzhaus/STRUCT.json")).unwrap();
    let mut s: tragwerk::System = serde_json::from_value(v["system"].clone()).unwrap();
    tragwerk::lauf::kontrollnetz(&mut s)?;
    s.pruefer = "Synthetische Referenz".into();
    s.bestaetigt = s.stand(&p);
    let e = tragwerk::lauf::rechnen(&s, &p, &stop)?;
    let g = e.netzvergleich("G").ok_or("G fehlt")?;
    println!(
        "G · {} Knoten fein, {} gemeinsam, Rest {:?}, {} Fälle",
        g.knoten,
        g.gemeinsam,
        g.rest,
        e.faelle().len()
    );
    assert_eq!(e.netz().punkte.len(), v["punkte"].as_array().unwrap().len());
    assert_eq!(
        e.netz().schalen.len(),
        v["schalen"].as_array().unwrap().len()
    );
    let mut max = 0f64;
    for (i, f) in v["auszug"].as_array().unwrap().iter().enumerate() {
        let u = &e.lauf().faelle[f.as_u64().unwrap() as usize].u;
        for (j, p) in u.iter().enumerate() {
            for k in 0..3 {
                max = max.max((p[k] - v["ergebnisse"][i]["u"][j][k].as_f64().unwrap()).abs());
            }
        }
    }
    println!("Abweichung Verschiebung {max:e} mm");
    assert!(max < 1e-8);
    let ideal = e.stabilitaet("G", &stop)?;
    assert!((ideal.faktor - 111.87368076).abs() < 1e-4);
    let mut i = tragwerk::lauf::Imperfektion {
        start_mm: [-2., 4.],
        lastfaktor: ideal.faktor / 2.,
        quelle: "Halbe Verzweigungslast, synthetisch".into(),
    };
    let probe = ideal.vergleichen(&i)?;
    assert_eq!(probe.gesamt_mm, [-4., 8.]);
    assert_eq!(probe.zusatz_mm, i.start_mm);
    let norm = probe.versatz_mm[1]
        .iter()
        .map(|x| x * x)
        .sum::<f64>()
        .sqrt();
    assert!((norm - 8.).abs() < 1e-8);
    i.lastfaktor = ideal.faktor;
    assert!(ideal.vergleichen(&i).is_err());
    i.lastfaktor = 0.;
    assert_eq!(ideal.vergleichen(&i)?.zusatz_mm, [0.; 2]);
    assert!(e.konvergenz().is_none());

    let mut auftrag = tragwerk::lauf::Netzauftrag::default();
    auftrag.paare = 2;
    auftrag.begruendung = "Lokale Feldänderungen des Referenzhauses".into();
    assert!(auftrag.anwenden(&mut s).is_err());
    auftrag.grenzen = tragwerk::lauf::Grenzen {
        relativ_prozent: 1.,
        kraft_kn: 0.01,
        moment_knm: 0.01,
        weg_mm: 0.001,
        kraft_kn_m: 0.01,
        moment_knm_m: 0.01,
        quelle: "Synthetische Prüfziele".into(),
    };
    auftrag.anwenden(&mut s)?;
    assert!(tragwerk::lauf::rechnen(&s, &p, &stop).is_err());
    s.bestaetigt = s.stand(&p);
    let r = tragwerk::lauf::rechnen(&s, &p, &stop)?;
    let reihe = r.konvergenz().ok_or("Folgelaeufe fehlen")?;
    println!(
        "{} · {:?}",
        reihe.ende,
        reihe
            .stufen
            .iter()
            .map(|v| (v.knoten, v.feldueberschreitungen, v.unentschieden))
            .collect::<Vec<_>>()
    );
    assert_eq!(reihe.faelle, r.faelle());
    assert_eq!(reihe.stufen.len(), 2, "{}", reihe.ende);
    assert!(reihe.stufen[0].feldueberschreitungen > 0);
    assert!(!reihe.erreicht);
    assert_ne!(reihe.stufen[0].stand, reihe.stufen[1].stand);
    Ok(())
}
