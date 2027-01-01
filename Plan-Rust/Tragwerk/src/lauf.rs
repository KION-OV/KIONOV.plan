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

pub mod flaechen;
pub mod stab;
pub mod streifen;
mod vertiefung;
pub use vertiefung::{
    knickvergleich, Feldabweichung, Feldpunkt, Grenzen, Imperfektion, Konvergenz, Messpunkt,
    Netzabgleich, Netzauftrag, Netzstufe, Spitze, Vergleich,
};

/// Diskrete Arbeit am Endzustand des linearen Systems, kNm.
/// Beim proportionalen Hochfahren sind alle Werte zu halbieren.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Arbeit {
    pub aussen: f64,
    pub staebe: f64,
    pub schalen: f64,
    /// Unabhängig aus den Schnittgrößen integrierte doppelte Energie
    /// der isotropen Dreiecke je Bauteil. Membran, Biegung, Querschub.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub anteile: BTreeMap<String, [f64; 3]>,
    pub federn: f64,
    pub arme: f64,
    pub kinematik_m: f64,
    pub drehung_rad: f64,
}
impl Arbeit {
    pub fn rest(&self) -> f64 {
        self.staebe + self.schalen + self.federn - self.aussen
    }
}
pub struct Rechnung {
    /// Prüfwert des bestätigten Systems samt Projektstand.
    pub stand: String,
    ergebnis: Ergebnis,
    weitere: Vec<&'static str>,
}
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Sohldruck {
    /// Sohlpunkt, Einflussfläche, vertikale Reaktion und Pressung.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub streifen: Vec<(Punkt, f64, f64, f64)>,
    pub flaeche_m2: f64,
    pub kraft_kn: f64,
    pub druck_kpa: [f64; 2],
    pub orte_m: [Punkt; 2],
    pub zug_kn: f64,
    pub rest_kn: f64,
}
impl Rechnung {
    pub fn boden(&self, i: usize) -> BTreeMap<String, Sohldruck> {
        let mut aus = self
            .ergebnis
            .schnitte
            .pads
            .iter()
            .filter_map(|p| {
                let v = p.cases.get(i)?;
                Some((
                    p.pad.id.clone(),
                    Sohldruck {
                        streifen: Vec::new(),
                        flaeche_m2: p.area_m2,
                        kraft_kn: v.at_centre[2],
                        druck_kpa: [v.min_pressure_kpa, v.max_pressure_kpa],
                        orte_m: [v.min_at_m, v.max_at_m],
                        zug_kn: v.tension_kn,
                        rest_kn: v.max_node_residual_kn,
                    },
                ))
            })
            .collect();
        streifen::druck(self.netz(), &self.lauf().faelle[i], &mut aus);
        aus
    }
}
/// Die inneren Rotationen lösen zusätzlich die lokale Schubkontrolle aus.
/// Q* ist ein eigener Gleichgewichtsausgleich. Er ersetzt kein rohes Q.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Schubvergleich {
    pub ort_m: Punkt,
    pub roh: [f64; 2],
    pub ausgeglichen: [f64; 2],
    pub rms_delta_kn_m: f64,
    pub rest_kn: f64,
    pub ueber_ziel: Option<bool>,
}
impl Rechnung {
    pub fn schub(&self, i: usize) -> BTreeMap<String, R<Schubvergleich>> {
        let mut aus = BTreeMap::new();
        if let Some(q) = &self.ergebnis.schnitte.shear_recovery {
            for (id, fehler) in &q.open {
                aus.insert(id.clone(), Err(fehler.clone()));
            }
            if let Some(z) = q.cases.get(i) {
                for (id, b) in &z.members {
                    let p = &b.discrepancy_peak;
                    aus.insert(
                        id.clone(),
                        Ok(Schubvergleich {
                            ort_m: p.xyz_m,
                            roh: p.raw,
                            ausgeglichen: p.recovered,
                            rms_delta_kn_m: b.discrepancy_rms_kn_m,
                            rest_kn: b.force_residual_kn,
                            ueber_ziel: b.peak_exceeded.zip(b.rms_exceeded).map(|(x, y)| x || y),
                        }),
                    );
                }
            }
        }
        aus
    }
}
/// Größtwerte eines Bauteils in einem Lastfall.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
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
    }) || s
        .auflagerflaechen
        .iter()
        .any(|q| q.wirkung != Some(crate::polster::Wirkung::Nettoplatte))
        || (e.schnitte.shear_recovery.is_some() && !s.innenrotation);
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
        teilung: s.teilung,
        zielweite: s.zielweite,
        auszug: String::new(),
        lagerbild: None,
    };
    v.halbieren(s.teilung, s.zielweite)?;
    s.kontrollnetz = Some(v);
    Ok(())
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Netzwert {
    pub name: String,
    pub einheit: String,
    pub grob: f64,
    pub fein: f64,
    pub ort_grob: Punkt,
    pub ort_fein: Punkt,
    pub teil_grob: String,
    pub teil_fein: String,
    pub differenz_am_selben_ort: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Netzvergleich {
    pub stand: String,
    pub knoten: usize,
    pub schalen: usize,
    pub gemeinsam: usize,
    pub rest: [f64; 2],
    pub werte: Vec<Netzwert>,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Eigenform {
    pub faktor: f64,
    pub rest: f64,
    pub ort_m: Punkt,
    pub teile: Vec<String>,
    pub arbeit: [f64; 3],
    pub u: Vec<Punkt>,
}
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Stabilitaet {
    pub knoten: Vec<Punkt>,
    pub formen: Vec<Eigenform>,
    pub ort_m: Punkt,
    pub richtung: Punkt,
    pub faktor: f64,
    pub rest: f64,
    pub hinweise: Vec<String>,
    pub verfahren: String,
    pub grenzen: String,
}

impl Rechnung {
    pub fn netzvergleich(&self, fall: &str) -> Option<Netzvergleich> {
        self.ergebnis.vergleich.as_ref()?.plan_auszug(fall)
    }
    pub fn stabilitaet(&self, fall: &str, stop: &AtomicBool) -> R<Stabilitaet> {
        crate::knicklast::plan_faktor(fall, self.netz(), self.lauf(), stop)
    }
}

/// Statisch kondensierte Rotationsfreiheitsgrade der isotropen Dreiecksschale.
/// Die historische STRUCT-Rechnung behält den bisherigen Elementansatz.
pub fn innere_rotationen(s: &mut System, aktiv: bool) {
    s.innenrotation = aktiv;
}

/// Gleichgerichtete Innenreihen entlang der ersten Konturkante.
/// Zwangslinien und gemeinsame Randanker bleiben unverändert.
pub fn achsraster(s: &mut System, aktiv: bool) {
    s.achsraster = aktiv;
}
