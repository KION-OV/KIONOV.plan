//! Der gezeichnete Umriss und alle Fassadenöffnungen sind fest. Verglichen
//! werden Reihen und winklig aneinander anschließende Raumgruppen. Für jeden
//! Versuch zählen die im CAD entstandenen Innenflächen und Durchgänge.
use super::*;
use std::sync::atomic::{AtomicBool, Ordering};
mod tueren;

fn anteile(werte: &[f64], gesamt: f64) -> Vec<f64> {
    let mut grenze = gewichten(werte, gesamt);
    grenze.push(1.);
    let mut alt = 0.;
    grenze
        .into_iter()
        .map(|x| {
            let v = x - alt;
            alt = x;
            v
        })
        .collect()
}

fn prio(name: &str) -> f64 {
    match name
        .split_whitespace()
        .next()
        .unwrap_or("")
        .to_lowercase()
        .as_str()
    {
        "flur" | "diele" | "gang" => 0.,
        "wohnen" | "wohnzimmer" | "essen" => 0.003,
        "küche" => 0.04,
        "bad" | "wc" | "technik" => 3.,
        "kind" | "schlafen" | "gäste" => 0.8,
        _ => 0.12,
    }
}

struct Suche<'a> {
    basis: &'a Sketch,
    v: &'a Vorlage,
    aussen: &'a Doc,
    wuensche: &'a [(String, Option<f64>)],
    tuer: Option<f64>,
    abstand: [f64; 2],
}
/// Nummern der Eingabe bleiben stabil, auch wenn ein Raum im Bild seine
/// Position wechselt. Reihenfolge der Geschosse oder der Hülle ändert sich nie.
#[derive(Clone)]
struct Muster {
    k: usize,
    grenze: usize,
    folge: Vec<usize>,
}
impl Suche<'_> {
    fn schnitte(&self, m: &Muster, ziel: &[f64]) -> R<(Vec<[XY; 2]>, f64)> {
        use crate::textentwurf::skizze::{aufteilen, bereiche};
        let k = m.k;
        let ring = &self.basis.lines.ring;
        let anteile = |ids: &[usize]| {
            let sum = ids.iter().map(|&i| ziel[i]).sum::<f64>();
            let mut jetzt = 0.;
            ids.iter()
                .take(ids.len() - 1)
                .map(|&i| {
                    jetzt += ziel[i];
                    jetzt / sum
                })
                .collect::<Vec<_>>()
        };
        let frei = |paar| self.basis.wand_frei(self.v, self.aussen, paar, None);
        if m.grenze == 0 {
            let w = aufteilen(ring, &anteile(&m.folge), k, self.abstand[k], frei)?;
            return Ok((w, f64::INFINITY));
        }
        let (a, b) = m.folge.split_at(m.grenze);
        let ziel = a.iter().map(|&i| ziel[i]).sum::<f64>() / ziel.iter().sum::<f64>();
        let mut waende = aufteilen(ring, &[ziel], k, self.abstand[k], frei)?;
        let x = waende[0][0][k];
        let seiten = bereiche(ring, k, x)?;
        for (teil, ids) in seiten.iter().zip([a, b]) {
            if ids.len() > 1 {
                let neu = aufteilen(teil, &anteile(ids), 1 - k, self.abstand[1 - k], frei)?;
                waende.extend(neu);
            }
        }
        Ok((waende, x))
    }

    fn bewerten(&self, m: &Muster, ziel: &[f64]) -> R<(f64, Sketch, Vec<f64>)> {
        let (waende, grenze) = self.schnitte(m, ziel)?;
        let mut s = self.basis.clone();
        let k = m.k;
        s.lines.inside = waende;
        let (d, mut raeume) = s.grundriss(self.v)?;
        if raeume.len() != m.folge.len() {
            return Err("Die Teilung schließt nicht alle Räume.".into());
        }
        let ort = |r: &crate::raeume::Raum| self.v.bildpunkt(r.mitte);
        let quer = if m.grenze == 0 { k } else { 1 - k };
        raeume.sort_by(|a, b| {
            let (a, b) = (ort(a), ort(b));
            (a[k] > grenze)
                .cmp(&(b[k] > grenze))
                .then(a[quer].total_cmp(&b[quer]))
        });
        if m.grenze > 0 && raeume.iter().filter(|r| ort(r)[k] < grenze).count() != m.grenze {
            return Err("Raumaufteilung am Versprung prüfen.".into());
        }
        let n = raeume.len();
        let mut ist = vec![0.; n];
        let mut durchgang = vec![];
        let mut punkte = vec![[0., 0.]; n];
        for (r, &nr) in raeume.iter().zip(&m.folge) {
            punkte[nr] = ort(r);
            ist[nr] = r.flaeche;
            durchgang.push(prio(&self.wuensche[nr].0));
        }
        s.labels = self
            .wuensche
            .iter()
            .zip(punkte)
            .map(|((name, _), p)| (p, name.clone()))
            .collect();
        let summe = ist.iter().sum::<f64>();
        let soll = anteile(&s.soll, summe);
        let mut fehler = 0.;
        let mut naechste = Vec::new();
        for (i, &wert) in ist.iter().enumerate() {
            let wunsch = if s.soll[i] > 0. {
                s.soll[i]
            } else {
                soll[i] * summe
            };
            fehler +=
                ((wert - wunsch) / wunsch.max(1.)).powi(2) * if s.soll[i] > 0. { 1. } else { 0.25 };
            naechste.push((ziel[i] + soll[i] - wert / summe).max(0.001));
        }
        let sum = naechste.iter().sum::<f64>();
        for z in &mut naechste {
            *z /= sum;
        }
        if let Some(b) = self.tuer {
            fehler += tueren::verbinden(&mut s, self.v, &d, &raeume, &durchgang, b)?;
        }
        Ok((fehler, s, naechste))
    }
}
impl Sketch {
    pub(in crate::entwurf) fn kompakt(
        &self,
        wuensche: &[(String, Option<f64>)],
        tuer: Option<f64>,
        ersetzen: bool,
        stop: &AtomicBool,
    ) -> R<Self> {
        if stop.load(Ordering::Acquire) {
            return Err("Raumaufteilung abgebrochen.".into());
        }
        let (basis, v, aussen, flaeche) = self.teilungsbasis(wuensche, tuer, ersetzen)?;
        let suche = Suche {
            basis: &basis,
            v: &v,
            aussen: &aussen,
            wuensche,
            tuer,
            abstand: [basis.abstand(&v, 0), basis.abstand(&v, 1)],
        };
        let n = wuensche.len();
        let ziel = anteile(&basis.soll, flaeche);
        // Bei drei Räumen auch den spiegelbildlichen Anschluss betrachten.
        // Für größere Aufträge die Zahl der Versuche überschaubar halten.
        let mut folgen = std::collections::BTreeSet::new();
        let ids = (0..n).collect::<Vec<_>>();
        let mut gemein = ids.clone();
        gemein.sort_by(|&a, &b| prio(&wuensche[a].0).total_cmp(&prio(&wuensche[b].0)));
        for mut f in [ids, gemein] {
            folgen.insert(f.clone());
            f.reverse();
            folgen.insert(f.clone());
            if n <= 4 {
                for _ in 1..n {
                    f.rotate_left(1);
                    folgen.insert(f.clone());
                }
            }
        }
        let mut beste: Option<(f64, Self)> = None;
        let mut vorn = vec![];
        for folge in folgen {
            for k in 0..2 {
                for grenze in 0..if n == 2 { 1 } else { n } {
                    if stop.load(Ordering::Acquire) {
                        return Err("Raumaufteilung abgebrochen.".into());
                    }
                    let m = Muster {
                        k,
                        grenze,
                        folge: folge.clone(),
                    };
                    if let Ok((fehler, vorschlag, neu)) = suche.bewerten(&m, &ziel) {
                        if beste.as_ref().is_none_or(|(q, _)| fehler < *q) {
                            beste = Some((fehler, vorschlag));
                        }
                        vorn.push((fehler, m, neu));
                    }
                }
            }
        }
        vorn.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (mut alt, m, mut z) in vorn.into_iter().take(6) {
            for _ in 0..5 {
                if stop.load(Ordering::Acquire) {
                    return Err("Raumaufteilung abgebrochen.".into());
                }
                let Ok((fehler, vorschlag, neu)) = suche.bewerten(&m, &z) else {
                    break;
                };
                if fehler >= alt - 1e-10 {
                    break;
                }
                if beste.as_ref().is_none_or(|(q, _)| fehler < *q) {
                    beste = Some((fehler, vorschlag));
                }
                z = neu;
                alt = fehler;
            }
        }
        beste.map(|(_,v)|v).ok_or_else(||"Keine zusammenhängende Aufteilung gefunden. Türbreite, Raumzahl und fixierte Öffnungen prüfen.".to_owned())
    }
}
