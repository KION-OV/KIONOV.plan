//! Unabhängige Gegenrechnung. Sie benutzt weder die Fließordnung noch die
//! Rechenschritte des Moduls: Der Weg entsteht rückwärts durch Tiefensuche
//! ab der Entnahmestelle, der Durchfluss durch Abzählen aller Wege über eine
//! Strecke, die Bilanz in Metern Wassersäule statt in Pascal.
use super::*;

/// Weg von `p` zur Übergabe als Streckenliste.
fn suche(n: &Netz, p: u32, her: Option<u32>) -> Option<Vec<u32>> {
    if n.punkte[&p].art == Punktart::Uebergabe {
        return Some(vec![]);
    }
    for (&id, s) in &n.strecken {
        if Some(id) == her || (s.von != p && s.nach != p) {
            continue;
        }
        let ziel = if s.von == p { s.nach } else { s.von };
        if let Some(mut w) = suche(n, ziel, Some(id)) {
            w.push(id);
            return Some(w);
        }
    }
    None
}

/// Druckgefälle der Prüfkennlinie in Pa/m, Abschnitt für Abschnitt
/// ausgeschrieben.
fn kennlinie(q: f64) -> f64 {
    if q <= 360. {
        q / 1.8
    } else if q <= 720. {
        200. + (q - 360.) * 500. / 360.
    } else if q <= 1080. {
        700. + (q - 720.) * 800. / 360.
    } else {
        1500. + (q - 1080.) * 1000. / 360.
    }
}

/// Reserve je Entnahmestelle in m Wassersäule.
fn reserven(n: &Netz, k: &Kennwerte) -> BTreeMap<u32, f64> {
    let strang = &k.straenge[&1];
    let gamma = strang.dichte.as_ref().unwrap().wert * 9.80665;
    let wege: BTreeMap<u32, Vec<u32>> = n
        .entnahmen()
        .map(|(id, _)| (id, suche(n, id, None).unwrap()))
        .collect();
    let quelle = n
        .punkte
        .values()
        .find(|p| p.art == Punktart::Uebergabe)
        .unwrap();
    wege.iter()
        .map(|(id, weg)| {
            let a = &strang.entnahmen[id];
            let mut saeule = strang.druck.as_ref().unwrap().wert / gamma + quelle.hoehe;
            for s in weg {
                let q: f64 = wege
                    .iter()
                    .filter(|(_, w)| w.contains(s))
                    .map(|(e, _)| n.punkte[e].menge.unwrap() * n.punkte[e].gleichzeitigkeit)
                    .sum();
                saeule -= kennlinie(q) * n.strecken[s].laenge / gamma;
                // Geschwindigkeitshöhe v²/2g mit v in m/s aus l/h und mm.
                let v = q / (900. * std::f64::consts::PI * 16. * 16.) * 1000.;
                let zeta: f64 = strang.strecken[s]
                    .widerstaende
                    .iter()
                    .map(|z| z.zeta * f64::from(z.anzahl))
                    .sum();
                saeule -= zeta * v * v / (2. * 9.80665);
            }
            let bedarf = a.mindestdruck.as_ref().unwrap().wert / gamma + n.punkte[id].hoehe;
            (*id, saeule - bedarf)
        })
        .collect()
}

fn vergleiche(n: Netz) {
    let mut k = kennwerte(&n);
    k.straenge.get_mut(&1).unwrap().dichte = Some(angabe(998.));
    let soll = reserven(&n, &k);
    let a = rechne(n, &k);
    assert_eq!(a.offen, Vec::<String>::new());
    let gamma = 998. * 9.80665;
    for (id, h) in &soll {
        let ist = a.zeile(*id).unwrap().reserve / gamma;
        assert!(
            (ist - h).abs() < 1e-8,
            "Entnahmestelle {id}: {ist} statt {h} m"
        );
    }
    let kleinste = soll.values().copied().fold(f64::INFINITY, f64::min);
    let z = a.unguenstigste().unwrap();
    assert!((soll[&z.punkt] - kleinste).abs() < 1e-8);
    assert_eq!(z.weg, suche(&a.netz, z.punkt, None).unwrap());
}

#[test]
fn prueffaelle_stimmen_mit_der_gegenrechnung() {
    vergleiche(netz(0., 0.));
    vergleiche(netz(0., 4.));
    let mut n = netz(8., 4.);
    n.strecken.get_mut(&8).unwrap().laenge = 8.;
    vergleiche(n);
}

/// Wiederholbar erzeugte Bäume mit unterschiedlicher Tiefe, Höhe,
/// Zeichenrichtung und durchgeschleiften Entnahmestellen.
#[test]
fn erzeugte_verzweigungen_stimmen_mit_der_gegenrechnung() {
    let mut zufall = 20_261_223_u64;
    let mut wert = |bis: u64| {
        zufall = zufall
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (zufall >> 33) % bis
    };
    for _ in 0..200 {
        let punkte = 3 + wert(12) as u32;
        let mut n = Netz {
            strang: 1,
            name: "Trinkwasser 01".into(),
            ..Default::default()
        };
        n.punkte
            .insert(1, punkt(Punktart::Uebergabe, wert(5) as f64, None));
        for id in 2..=punkte {
            // Höchstens 13 Entnahmen mit je 100 l/h bleiben in der Kennlinie.
            let mut p = punkt(
                Punktart::Entnahme,
                wert(1200) as f64 / 100.,
                Some(20. + wert(81) as f64),
            );
            p.gleichzeitigkeit = 0.5 + wert(6) as f64 / 10.;
            n.punkte.insert(id, p);
            let vor = 1 + wert(u64::from(id) - 1) as u32;
            let laenge = 0.5 + wert(2000) as f64 / 100.;
            let s = if wert(4) == 0 {
                strecke(id, vor, laenge)
            } else {
                strecke(vor, id, laenge)
            };
            n.strecken.insert(100 + id, s);
        }
        vergleiche(n);
    }
}
