//! HEI-06 · Druck bei Sollmenge aus der angegebenen Kennlinie.
//! Geschlossener Kreis mit Wasser (ρ = 1000 kg/m³), kein freier Betriebspunkt.
use super::{zahl, Erzeuger, Id, Verbraucher};
use std::collections::BTreeMap;

#[derive(Debug)]
pub(super) struct Probe {
    pub druck_pa: f64,
    pub ventile: BTreeMap<Id, Ventil>,
}
#[derive(Debug)]
pub(super) struct Ventil {
    pub rest_pa: f64,
    pub kv: Option<f64>,
    pub status: &'static str,
}

fn druck(kennlinie: &str, soll: f64) -> Result<f64, String> {
    let mut vor = None;
    let mut wert = None;
    for s in kennlinie.split_whitespace() {
        let (x, y) = s
            .split_once(':')
            .ok_or("Pumpenpunkte als l/h:Pa angeben.")?;
        let (q, p) = (zahl(x)?, zahl(y)?);
        if !(0. ..=1e12).contains(&q) || !(0. ..=1e12).contains(&p) {
            return Err("Menge oder Druck der Pumpenkennlinie ungültig.".into());
        }
        if let Some((a, b)) = vor {
            if q <= a {
                return Err(
                    "Kennlinie nach steigender Menge ordnen. Doppelte Menge entfernen.".into(),
                );
            }
            if (a..=q).contains(&soll) {
                wert = Some(b + (p - b) * ((soll - a) / (q - a)));
            }
        }
        vor = Some((q, p));
    }
    wert.ok_or_else(|| format!("Mindestens zwei Pumpenpunkte angeben, die {soll:.2} l/h einschließen. Keine Extrapolation."))
}

impl Erzeuger {
    pub(super) fn probe(
        &self,
        lasten: &[Verbraucher],
        r: &super::Betrieb,
    ) -> Result<Option<Probe>, String> {
        if self.pumpe.trim().is_empty() && self.paare.values().all(|p| p.ventil.trim().is_empty()) {
            return Ok(None);
        }
        let druck_pa = druck(&self.pumpe, r.summe_l_h)?;
        let mut ventile = BTreeMap::new();
        for v in lasten {
            let rest_pa = druck_pa - r.zweige[&v.punkt][0];
            let kv = (rest_pa > 0.).then(|| v.liter_h / 1000. * (100000. / rest_pa).sqrt());
            let bereich = self.paare[&v.punkt]
                .ventil
                .split_whitespace()
                .map(zahl)
                .collect::<Result<Vec<_>, _>>()?;
            let status = match (&bereich[..], kv) {
                (_, None) if rest_pa < 0. => "Pumpendruck zu klein",
                (_, None) => "Kein Druck für das Ventil",
                ([], _) => "Ventilbereich fehlt",
                ([min, max], Some(k)) if *min > 0. && min <= max => {
                    if k < *min {
                        "Benötigter Kv unter Minimum"
                    } else if k > *max {
                        "Benötigter Kv über Maximum"
                    } else {
                        "Im angegebenen Kv-Bereich"
                    }
                }
                _ => return Err(format!(
                    "Anschluss {} · zwei positive Kv-Werte in aufsteigender Reihenfolge eintragen.",
                    v.punkt
                )),
            };
            ventile.insert(
                v.punkt,
                Ventil {
                    rest_pa,
                    kv,
                    status,
                },
            );
        }
        Ok(Some(Probe { druck_pa, ventile }))
    }
}

#[test]
fn kennlinie_ohne_extrapolation() {
    assert_eq!(druck("0:16000 500:12000 1500:8000", 1000.).unwrap(), 10000.);
    assert!(druck("500:12000 500:8000", 500.).is_err());
    assert!(druck("0:16000 500:12000", 501.).is_err());
    assert!(druck("500:12000", 500.).is_err());
}
