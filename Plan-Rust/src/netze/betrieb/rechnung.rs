//! HEI-04 bis HEI-06. Lastgang und hydraulischer Auslegungspunkt sind
//! getrennt. Keine Ableitung von Rohrwiderständen aus dem Außendurchmesser.
use std::collections::{BTreeMap, BTreeSet};

pub struct Verbraucher {
    pub punkt: u32,
    pub leistung_kw: Vec<f64>,
    pub liter_h: f64,
    pub weg: Vec<u32>,
}
pub struct Betrieb {
    /// Je Zeitschritt Bedarf, geliefert und ungedeckt in kW.
    pub gang: Vec<[f64; 3]>,
    pub energie: [f64; 3],
    /// Je Netzstrecke Sollmenge in l/h und Druckverlust in Pa.
    pub strecken: BTreeMap<u32, [f64; 2]>,
    /// Je Verbraucher Druckverlust und zusätzlicher Ventildruck in Pa.
    pub zweige: BTreeMap<u32, [f64; 2]>,
    pub wege: BTreeMap<u32, Vec<u32>>,
    pub summe_l_h: f64,
    pub foerderdruck_pa: f64,
    pub ventilprobe: Result<Option<super::pumpe::Probe>, String>,
}

pub fn rechnen(
    kw: f64,
    minuten: u32,
    lasten: &[Verbraucher],
    widerstand: &BTreeMap<u32, f64>,
) -> Result<Betrieb, String> {
    if !(0.0..=1e9).contains(&kw) || !(1..=1440).contains(&minuten) {
        return Err("Leistungsgrenze in kW und Dauer in Minuten prüfen.".into());
    }
    let n = lasten.first().map_or(0, |v| v.leistung_kw.len());
    if !(1..=35040).contains(&n) {
        return Err("Einen Lastgang je Verbraucher eintragen.".into());
    }
    let mut gang = vec![[0.; 3]; n];
    let mut strecken = BTreeMap::new();
    let mut summe_l_h = 0.;
    let mut ids = BTreeSet::new();
    for v in lasten {
        if !ids.insert(v.punkt)
            || v.leistung_kw.len() != n
            || v.leistung_kw.iter().any(|q| !(0.0..=1e9).contains(q))
            || !(1e-6..=1e9).contains(&v.liter_h)
            || v.weg.is_empty()
            || v.weg.iter().collect::<BTreeSet<_>>().len() != v.weg.len()
        {
            return Err(format!(
                "Anschluss {} · Lastgang, Zeitraster, Sollmenge oder Weg prüfen.",
                v.punkt
            ));
        }
        for (reihe, p) in gang.iter_mut().zip(&v.leistung_kw) {
            reihe[0] += p;
        }
        summe_l_h += v.liter_h;
        for &id in &v.weg {
            strecken.entry(id).or_insert([0., 0.])[0] += v.liter_h;
        }
    }
    let mut energie = [0.; 3];
    for reihe in &mut gang {
        reihe[1] = reihe[0].min(kw);
        reihe[2] = reihe[0] - reihe[1];
        for i in 0..3 {
            energie[i] += reihe[i] * (minuten as f64 / 60.);
        }
    }
    for (id, werte) in &mut strecken {
        let r = widerstand
            .get(id)
            .copied()
            .filter(|x| (1e-12..=1e15).contains(x))
            .ok_or_else(|| format!("Strecke {id} · Widerstand fehlt oder ist ungültig."))?;
        werte[1] = r * (werte[0] / 1000.).powi(2);
    }
    let mut zweige = BTreeMap::new();
    let mut foerderdruck_pa = 0f64;
    for v in lasten {
        let dp = v.weg.iter().map(|id| strecken[id][1]).sum::<f64>();
        foerderdruck_pa = foerderdruck_pa.max(dp);
        zweige.insert(v.punkt, [dp, 0.]);
    }
    for werte in zweige.values_mut() {
        werte[1] = foerderdruck_pa - werte[0];
    }
    Ok(Betrieb {
        gang,
        energie,
        strecken,
        zweige,
        wege: lasten.iter().map(|v| (v.punkt, v.weg.clone())).collect(),
        summe_l_h,
        foerderdruck_pa,
        ventilprobe: Ok(None),
    })
}

#[test]
fn gemeinsamer_strang_und_begrenzter_erzeuger() {
    let mut abnehmer = [
        Verbraucher {
            punkt: 10,
            leistung_kw: vec![4., 1.],
            liter_h: 400.,
            weg: vec![1, 2],
        },
        Verbraucher {
            punkt: 11,
            leistung_kw: vec![3., 2.],
            liter_h: 600.,
            weg: vec![1, 3],
        },
    ];
    let r = BTreeMap::from([(1, 1000.), (2, 2500.), (3, 5000.)]);
    let b = rechnen(5., 30, &abnehmer, &r).unwrap();
    assert_eq!(b.gang, [[7., 5., 2.], [3., 3., 0.]]);
    assert_eq!(b.energie, [5., 4., 1.]);
    assert_eq!(b.summe_l_h, 1000.);
    assert_eq!(b.strecken[&1], [1000., 1000.]);
    assert_eq!(b.foerderdruck_pa, 2800.);
    assert_eq!(b.zweige[&10], [1400., 1400.]);
    assert_eq!(b.zweige[&11], [2800., 0.]);
    abnehmer[1].leistung_kw.pop();
    assert!(rechnen(5., 30, &abnehmer, &r).is_err());
}
