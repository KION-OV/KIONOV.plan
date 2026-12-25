//! Vergleich mit KIONOV.struct am synthetischen Referenzhaus.
//!
//! `STRUCT.json` stammt aus dem unveränderten STRUCT-Stand 278eefb. Die Bibliothek
//! bekommt dieselbe Eingabe und muss Netz, Verschiebungen, Auflagerkräfte und
//! Schnittgrößen an jedem Knoten und Element treffen.
use serde::Deserialize;
use std::{collections::BTreeMap, sync::atomic::AtomicBool};
use tragwerk::{lauf, Abbild, Plan, System, Zeile};

#[derive(Deserialize)]
struct Projekt {
    nummer: u64,
    digest: String,
    project: serde_json::Value,
    rows: BTreeMap<String, Objekt>,
}
#[derive(Deserialize)]
struct Objekt {
    floor: u32,
    local: u32,
    class: String,
    host: Option<String>,
    payload: serde_json::Value,
}
#[derive(Deserialize)]
struct Referenz {
    faelle: Vec<String>,
    punkte: Vec<[f64; 3]>,
    schalen: Vec<(Vec<usize>, f64, String)>,
    lagerknoten: Vec<usize>,
    gleichungen: usize,
    system: System,
    auszug: Vec<usize>,
    ergebnisse: Vec<Werte>,
}
#[derive(Deserialize)]
struct Werte {
    u: Vec<[f64; 3]>,
    lager: Vec<[f64; 6]>,
    mitte: Vec<[f64; 8]>,
    last: [f64; 6],
    reaktion: [f64; 6],
}
/// Das Haus mit den Bauteilen, die auch der Entwurf aus STRUCT kennt.
fn projekt() -> Plan {
    let mut p = ganzes_projekt();
    p.teile.retain(|t| !t.frei());
    p
}
fn ganzes_projekt() -> Plan {
    let p: Projekt = serde_json::from_str(include_str!("referenzhaus/Projekt.json")).unwrap();
    let bild = Abbild {
        project: serde_json::to_vec(&p.project).unwrap(),
        rows: p
            .rows
            .into_iter()
            .map(|(token, o)| {
                let z = Zeile {
                    floor: o.floor,
                    local: o.local,
                    class: o.class,
                    host: o.host,
                    payload: serde_json::to_vec(&o.payload).unwrap(),
                };
                (token, z)
            })
            .collect(),
        nummer: p.nummer,
        digest: p.digest,
    };
    Plan::lesen(&bild, &AtomicBool::new(false)).unwrap()
}
fn referenz() -> Referenz {
    serde_json::from_str(include_str!("referenzhaus/STRUCT.json")).unwrap()
}
/// STR-14 · Der Entwurf aus STRUCT stammt aus der Zeit vor STR-11 und kennt die
/// vier freien Teile von Dach und Anbau nicht. Sie kommen hier ausdrücklich als
/// nichttragend und ohne Last dazu. Alle übrigen Angaben bleiben unverändert.
fn entwurf(p: &Plan) -> System {
    let mut v: serde_json::Value =
        serde_json::from_str(include_str!("referenzhaus/STRUCT.json")).unwrap();
    let mut s = v["system"].take();
    let neu = serde_json::to_value(System::quelle(p)).unwrap();
    let teile = s["teile"].as_array_mut().unwrap();
    for t in p.teile.iter().filter(|t| t.frei()) {
        let mut k = neu["teile"]
            .as_array()
            .unwrap()
            .iter()
            .find(|k| k["id"] == t.token.as_str())
            .unwrap()
            .clone();
        k["rolle"] = "Nichttragend".into();
        k["offen"] = "".into();
        k["grund"] = "Freier Baukörper außerhalb des Vergleichsmodells.".into();
        teile.push(k);
    }
    let mut s: System = serde_json::from_value(s).unwrap();
    s.bestaetigt = s.stand(p);
    s
}
fn abweichung<const N: usize>(a: &[[f64; N]], b: &[[f64; N]]) -> f64 {
    assert_eq!(a.len(), b.len());
    a.iter()
        .flatten()
        .zip(b.iter().flatten())
        .fold(0., |m, (x, y)| m.max((x - y).abs()))
}

#[test]
fn gleiche_eingabe_gleiches_ergebnis() {
    let (p, r) = (projekt(), referenz());
    // Derselbe Prüfwert über Projektstand und System wie in STRUCT.
    assert_eq!(r.system.stand(&p), r.system.bestaetigt);
    let k = lauf::rechnen(&entwurf(&p), &p, &AtomicBool::new(false)).unwrap();
    assert_eq!(k.netz().faelle, r.faelle);
    assert_eq!(k.netz().punkte, r.punkte);
    assert_eq!(k.netz().schalen, r.schalen);
    let lager: Vec<_> = k.netz().lager.iter().copied().collect();
    assert_eq!(lager, r.lagerknoten);
    assert_eq!(k.lauf().anzahl, r.gleichungen);
    assert_eq!(r.auszug.len(), r.ergebnisse.len());
    for (&i, soll) in r.auszug.iter().zip(&r.ergebnisse) {
        let ist = &k.lauf().faelle[i];
        let werte = [
            ("Verschiebung in mm", abweichung(&ist.u, &soll.u), 1e-9),
            (
                "Auflagerkraft in kN",
                abweichung(&ist.lager, &soll.lager),
                1e-6,
            ),
            (
                "Schnittgröße je m",
                abweichung(&ist.mitte, &soll.mitte),
                1e-6,
            ),
            ("Lastsumme", abweichung(&[ist.last], &[soll.last]), 1e-6),
            (
                "Reaktionssumme",
                abweichung(&[ist.reaktion], &[soll.reaktion]),
                1e-6,
            ),
        ];
        for (name, wert, grenze) in werte {
            println!("{} · {name} · größte Abweichung {wert:.3e}", r.faelle[i]);
            assert!(wert <= grenze, "{} · {name} · {wert:e}", r.faelle[i]);
        }
    }
}

/// Seit STR-11 enthält das Modell auch freie Platten und Dachflächen. Ein
/// Entwurf, der sie nicht nennt, darf nicht stillschweigend gerechnet werden.
#[test]
fn entwurf_ohne_freie_baukoerper_wird_abgelehnt() {
    let (p, r) = (ganzes_projekt(), referenz());
    assert_eq!(p.teile.iter().filter(|t| t.frei()).count(), 4);
    let e = lauf::rechnen(&r.system, &p, &AtomicBool::new(false)).err();
    assert!(e.unwrap().contains("fehlt in der Bilanz"));
}

#[test]
fn unbestaetigte_oder_geaenderte_eingabe_rechnet_nicht() {
    let p = projekt();
    let halt = AtomicBool::new(false);
    let mut s = entwurf(&p);
    s.lasten.pop();
    let e = lauf::rechnen(&s, &p, &halt).err().unwrap();
    assert!(e.contains("bestätigen"), "{e}");
    let mut s = entwurf(&p);
    s.pruefer.clear();
    s.bestaetigt = s.stand(&p);
    let e = lauf::rechnen(&s, &p, &halt).err().unwrap();
    assert!(e.contains("bestätigen"), "{e}");
    halt.store(true, std::sync::atomic::Ordering::Relaxed);
    assert!(lauf::rechnen(&entwurf(&p), &p, &halt).is_err());
}

/// STR-14 · Kennt ein älterer Entwurf Bauteile aus PLAN nicht, wird er
/// abgelehnt. Ein Bauteil fällt nie stillschweigend aus der Rechnung.
#[test]
fn entwurf_ohne_neue_bauteile_wird_abgelehnt() {
    let (p, r) = (projekt(), referenz());
    let frei: Vec<_> = p.teile.iter().filter(|t| t.frei()).collect();
    assert_eq!(frei.len(), 4);
    let e = lauf::rechnen(&r.system, &p, &AtomicBool::new(false))
        .err()
        .unwrap();
    assert!(e.contains("fehlt in der Bilanz"), "{e}");
    assert!(frei.iter().any(|t| e.contains(&t.token)), "{e}");
}

/// Unvollständige Sonderfächer meldet die Bibliothek, statt sie zu übergehen.
/// Der frühere Auszug hat solche Entwürfe schon beim Lesen abgewiesen.
#[test]
fn unvollstaendige_sonderfaecher_werden_gemeldet() {
    let p = projekt();
    let v = serde_json::to_value(entwurf(&p)).unwrap();
    for feld in ["ersatzbeben", "raumlasten", "wetter", "stuetzwand"] {
        let mut s = v.clone();
        s[feld] = serde_json::json!({});
        let mut s: System = serde_json::from_value(s).unwrap();
        // Ein zusätzliches Fach macht die alte Bestätigung ungültig.
        assert_ne!(s.stand(&p), s.bestaetigt, "{feld}");
        s.bestaetigt = s.stand(&p);
        let e = lauf::rechnen(&s, &p, &AtomicBool::new(false)).err();
        let e = e.unwrap_or_else(|| panic!("{feld} wurde übergangen"));
        assert!(!e.contains("bestätigen"), "{feld} · {e}");
    }
}

/// Der gewöhnliche Entwurf enthält keine Auswertung, die der Auszug verschweigt.
#[test]
fn referenzhaus_ohne_weitere_auswertungen() {
    let p = projekt();
    let k = lauf::rechnen(&entwurf(&p), &p, &AtomicBool::new(false)).unwrap();
    assert!(k.weitere().is_empty(), "{:?}", k.weitere());
}
