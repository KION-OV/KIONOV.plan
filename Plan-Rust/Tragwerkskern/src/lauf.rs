//! Aufruf des Kerns und Auszug je Bauteil. Der Ablauf entspricht
//! `arbeit::vollstaendig` in KIONOV.struct: Gerechnet wird nur ein bestätigter
//! Stand, und die Bestätigung gilt genau für diese Eingaben.
use crate::{
    fem::{self, schalenwert, Lauf, Netz, Punkt},
    plan::Plan,
    system::{System, R},
};
use std::{collections::BTreeMap, sync::atomic::AtomicBool};

pub struct Rechnung {
    /// Prüfwert des bestätigten Systems samt Projektstand.
    pub stand: String,
    pub netz: Netz,
    pub lauf: Lauf,
}
/// Größtwerte eines Bauteils in einem Lastfall.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Bauteilwert {
    /// Betrag der größten Verschiebung in mm und ihr Ort im Modell.
    pub weg_mm: f64,
    pub ort: Punkt,
    /// Größte Verschiebung nach unten in mm, positiv.
    pub absenkung_mm: f64,
    /// Größtes Hauptmoment der Schale in kNm/m, Werte in Elementmitte.
    pub moment_knm_m: f64,
    pub elemente: usize,
}

pub fn rechnen(s: &System, p: &Plan, stop: &AtomicBool) -> R<Rechnung> {
    if s.pruefer.trim().is_empty() || s.bestaetigt != s.stand(p) {
        return Err("Annahmen zuerst prüfen und bestätigen.".into());
    }
    let netz = s.netz(p)?;
    let lauf = fem::mit_abbruch(&netz, false, stop)?;
    Ok(Rechnung {
        stand: s.bestaetigt.clone(),
        netz,
        lauf,
    })
}
impl Rechnung {
    pub fn faelle(&self) -> &[String] {
        &self.netz.faelle
    }
    /// Größtwerte je Bauteil für einen Lastfall.
    pub fn bauteile(&self, fall: usize) -> BTreeMap<&str, Bauteilwert> {
        let mut out = BTreeMap::<&str, Bauteilwert>::new();
        let Some(f) = self.lauf.faelle.get(fall) else {
            return out;
        };
        let knoten = |w: &mut Bauteilwert, i: usize| {
            let u = f.u[i];
            let betrag = fem::norm(u);
            if betrag > w.weg_mm {
                w.weg_mm = betrag;
                w.ort = self.netz.punkte[i];
            }
            w.absenkung_mm = w.absenkung_mm.max(-u[2]);
        };
        for (i, (q, _, id)) in self.netz.schalen.iter().enumerate() {
            let w = out.entry(id).or_default();
            w.elemente += 1;
            q.iter().for_each(|&k| knoten(w, k));
            if let Some(v) = f.mitte.get(i) {
                w.moment_knm_m = w.moment_knm_m.max(schalenwert(v, 8));
            }
        }
        for (a, b, _, _, id) in &self.netz.staebe {
            let w = out.entry(id).or_default();
            w.elemente += 1;
            [*a, *b].into_iter().for_each(|k| knoten(w, k));
        }
        out
    }
    /// Vertikale Last, Auflagerkraft in kN und relativer Restfehler.
    pub fn bilanz(&self, fall: usize) -> Option<(f64, f64, f64)> {
        let f = self.lauf.faelle.get(fall)?;
        Some((f.last[2], f.reaktion[2], f.fehler))
    }
}
