//! STR-14 · Probelauf für PLAN: Gesamtrechnung und Auszug je Bauteil.
//!
//! Gerechnet wird auf demselben Weg wie im Arbeitsplatz und in der
//! Kommandozeile (`arbeit::mit_abbruch`). Es gibt keinen zweiten Ablauf, der
//! ein Fach übergehen könnte. Gerechnet wird nur ein bestätigter Stand, und die
//! Bestätigung gilt genau für diese Eingaben.
use crate::{
    arbeit::{self, Ergebnis},
    fem::{self, schalenwert, Lauf, Netz, Punkt},
    plan::Plan,
    system::{System, R},
};
use std::{collections::BTreeMap, sync::atomic::AtomicBool};

mod vertiefung;
pub use vertiefung::{Grenzen, Imperfektion, Konvergenz, Netzauftrag, Netzstufe, Spitze, Vergleich};

pub struct Rechnung {
    /// Prüfwert des bestätigten Systems samt Projektstand.
    pub stand: String,
    ergebnis: Ergebnis,
    weitere: Vec<&'static str>,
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
    let e = arbeit::mit_abbruch(p, s, stop)?;
    // Ein reiner Toleranzsatz gehört zur Netzfolge. Echte Schnitte weiterhin melden.
    let schnitte = s.schnitte.as_ref().is_some_and(|x| {
        s.netzfolge.is_none() || !x.ebenen.is_empty() || !x.linien.is_empty() || !x.wege.is_empty()
    })
        || !s.auflagerflaechen.is_empty()
        || e.schnitte.shear_recovery.is_some();
    let weitere = [
        (e.beben.is_some(), "Erdbeben mit Ersatzkräften"),
        (e.vergleich.is_some(), "Netzvergleich"),
        (e.eigentest.is_some(), "Schwingungsvergleich"),
        (schnitte, "Kontrollschnitte und Auflagerflächen"),
    ];
    Ok(Rechnung {
        stand: s.bestaetigt.clone(),
        ergebnis: e,
        weitere: weitere
            .into_iter()
            .filter_map(|(da, name)| da.then_some(name))
            .collect(),
    })
}
impl Rechnung {
    pub fn netz(&self) -> &Netz {
        &self.ergebnis.m
    }
    pub fn lauf(&self) -> &Lauf {
        &self.ergebnis.l
    }
    /// Beauftragte Auswertungen, die der Auszug je Bauteil nicht wiedergibt.
    /// Wer nur den Auszug zeigt, muss sie nennen oder ablehnen.
    pub fn weitere(&self) -> &[&'static str] {
        &self.weitere
    }
    pub fn faelle(&self) -> &[String] {
        &self.netz().faelle
    }
    /// Größtwerte je Bauteil für einen Lastfall.
    pub fn bauteile(&self, fall: usize) -> BTreeMap<&str, Bauteilwert> {
        let netz = self.netz();
        let mut out = BTreeMap::<&str, Bauteilwert>::new();
        let Some(f) = self.lauf().faelle.get(fall) else {
            return out;
        };
        let knoten = |w: &mut Bauteilwert, i: usize| {
            let u = f.u[i];
            let betrag = fem::norm(u);
            if betrag > w.weg_mm {
                w.weg_mm = betrag;
                w.ort = netz.punkte[i];
            }
            w.absenkung_mm = w.absenkung_mm.max(-u[2]);
        };
        for (i, (q, _, id)) in netz.schalen.iter().enumerate() {
            let w = out.entry(id).or_default();
            w.elemente += 1;
            q.iter().for_each(|&k| knoten(w, k));
            if let Some(v) = f.mitte.get(i) {
                w.moment_knm_m = w.moment_knm_m.max(schalenwert(v, 8));
            }
        }
        for (a, b, _, _, id) in &netz.staebe {
            let w = out.entry(id).or_default();
            w.elemente += 1;
            [*a, *b].into_iter().for_each(|k| knoten(w, k));
        }
        out
    }
    /// Vertikale Last, Auflagerkraft in kN und relativer Restfehler.
    pub fn bilanz(&self, fall: usize) -> Option<(f64, f64, f64)> {
        let f = self.lauf().faelle.get(fall)?;
        Some((f.last[2], f.reaktion[2], f.fehler))
    }
}

/// Das Arbeitsblatt gilt nur für ein Modell aus PLAN. Beispiel und eigenes
/// Tragwerk bleiben ausgeschlossen, auch wenn sie Geschosse enthalten.
#[cfg(test)]
#[test]
fn arbeitsblatt_braucht_ein_modell_aus_plan() {
    use crate::gebaeude::Eingabe;
    let geschoss = || crate::plan::Geschoss {
        kennung: "EG".into(),
        ffb: 0.,
        licht: 3.,
        aufbau: 0.,
        bodenlagen: None,
        platte: "P".into(),
        mitte: -0.1,
        oben: 3.,
        dachgruppe: None,
    };
    let geht = |p: &Plan| {
        Eingabe::neu(p)
            .vorbereiten(p, &System::quelle(p))
            .map(|_| ())
    };
    let mut lokal = Plan::neu();
    assert!(lokal.lokal());
    assert!(geht(&lokal).is_err());
    lokal.geschosse = vec![geschoss()];
    assert!(geht(&lokal).is_err());
    let mut beispiel = Plan::beispiel();
    beispiel.geschosse = vec![geschoss()];
    assert!(geht(&beispiel).is_err());
    // Derselbe Inhalt mit einer Projektkennung aus PLAN, ohne Datei.
    let mut offen = lokal.clone();
    offen.bezug.projekt_id = "K-synthetisch".into();
    // STR-11 · Das Speicherbild belegt die Herkunft aus PLAN.
    assert!(offen.pfad.is_none());
    assert!(geht(&offen).is_err());
    offen.bild = Some(std::sync::Arc::new(crate::Abbild {
        project: vec![],
        rows: Default::default(),
        nummer: 0,
        digest: String::new(),
        solar: vec![],
    }));
    geht(&offen).unwrap();
}

/// STR-03. Die Kontrollteilung gehört vor der Bestätigung zum System.
pub fn kontrollnetz(s: &mut System) -> R<()> {
    let mut v = crate::netzpruefung::kontrolle::Vorgabe {
        teilung: s.teilung, zielweite: s.zielweite, auszug: String::new(), lagerbild: None,
    };
    v.halbieren(s.teilung, s.zielweite)?;
    s.kontrollnetz = Some(v);
    Ok(())
}

#[derive(Clone, Debug, PartialEq)]
pub struct Netzwert {
    pub name: &'static str,
    pub einheit: &'static str,
    pub grob: f64,
    pub fein: f64,
    pub ort_grob: Punkt,
    pub ort_fein: Punkt,
    pub teil_grob: String,
    pub teil_fein: String,
    pub differenz_am_selben_ort: Option<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Netzvergleich {
    pub stand: String,
    pub knoten: usize,
    pub schalen: usize,
    pub gemeinsam: usize,
    pub rest: [f64; 2],
    pub werte: Vec<Netzwert>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Stabilitaet {
    pub ort_m: Punkt,
    pub richtung: Punkt,
    pub faktor: f64,
    pub rest: f64,
    pub hinweise: Vec<String>,
    pub verfahren: &'static str,
    pub grenzen: &'static str,
}

impl Rechnung {
    pub fn netzvergleich(&self, fall: &str) -> Option<Netzvergleich> {
        self.ergebnis.vergleich.as_ref()?.plan_auszug(fall)
    }
    pub fn stabilitaet(&self, fall: &str, stop: &AtomicBool) -> R<Stabilitaet> {
        crate::knicklast::plan_faktor(fall, self.netz(), self.lauf(), stop)
    }
}
