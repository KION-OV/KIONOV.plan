//! Eingaben und kompakter Auszug für den Probelauf in PLAN.
use super::{Punkt, Rechnung, Stabilitaet, System, R};
pub use crate::bauwerkslauf::schnitte::Grenzen;
use crate::netzpruefung::kontrolle::folge;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Netzauftrag {
    pub grenzen: Grenzen,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub messpunkte: Vec<Messpunkt>,
    pub begruendung: String,
    pub paare: usize,
    /// Die lokale Markierung bleibt für bestehende Aufträge unverändert.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub einheitlich: bool,
    pub elementgrenze: usize,
    pub anteil_prozent: f64,
    pub bereiche: usize,
}
impl Default for Netzauftrag {
    fn default() -> Self {
        let q = folge::Auftrag::default();
        Self {
            grenzen: Grenzen::default(),
            messpunkte: vec![],
            begruendung: String::new(),
            paare: q.schritte,
            einheitlich: false,
            elementgrenze: q.max_elemente,
            anteil_prozent: q.anteil_prozent,
            bereiche: q.bereiche,
        }
    }
}
impl Netzauftrag {
    pub fn anwenden(&self, s: &mut System) -> R<()> {
        if s.schnitte.is_some() || s.netzfolge.is_some() {
            return Err("Bestehenden Schnitt- oder Netzauftrag im Fachmodell prüfen.".into());
        }
        let auftrag = folge::Auftrag {
            schritte: self.paare,
            messpunkte: self.messpunkte.clone(),
            einheitlich: self.einheitlich,
            max_elemente: self.elementgrenze,
            anteil_prozent: self.anteil_prozent,
            bereiche: self.bereiche,
            begruendung: self.begruendung.clone(),
            ..Default::default()
        };
        self.grenzen.pruefen()?;
        s.schnitte = Some(crate::bauwerkslauf::schnitte::Plan {
            grenzen: Some(self.grenzen.clone()),
            ..Default::default()
        });
        if let Err(e) = auftrag.pruefen(s) {
            s.schnitte = None;
            return Err(e);
        }
        s.netzfolge = Some(auftrag);
        Ok(())
    }
    pub fn pruefen(&self, teilung: usize) -> R<()> {
        let mut s = System::default();
        s.teilung = teilung;
        super::kontrollnetz(&mut s)?;
        self.anwenden(&mut s)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Netzstufe {
    pub stand: String,
    pub grund: String,
    pub knoten: usize,
    pub elemente: usize,
    pub pruefungen: usize,
    pub ueberschritten: usize,
    pub feldpruefungen: usize,
    pub feldueberschreitungen: usize,
    pub unentschieden: usize,
    pub offene: Vec<String>,
    pub in_folge: usize,
    pub spitzen: Vec<Spitze>,
    pub durchgehend_feiner: bool,
    pub kleinster_winkel_grad: f64,
    pub formzahl_max: f64,
    pub kanten_m: [f64; 2],
    pub abgleich: Netzabgleich,
    /// Je Einleitung, Rand und Feld. Innerhalb der Gruppe je Komponente
    /// die Zahl aller, überschrittenen und unentschiedenen Prüfungen.
    pub zonen: [std::collections::BTreeMap<String, [usize; 3]>; 3],
    /// Überschreitung mit Gegenzeichen am maßgebenden Punkt der Zelle.
    #[serde(default, skip_serializing_if = "leer")]
    pub wechsel: [std::collections::BTreeMap<String, usize>; 3],
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub messorte: Vec<Feldpunkt>,
    /// MAC der globalen Translationen an unveränderten Koordinaten.
    pub gemeinsam: usize,
    pub mac: Vec<Vec<Option<f64>>>,
    pub felder: Vec<Feldabweichung>,
    pub alle_felder: bool,
    pub stabilitaet: Option<R<Stabilitaet>>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Messpunkt {
    pub teil: String,
    pub fall: String,
    pub groesse: String,
    pub ort_m: Punkt,
    pub achsen: [Punkt; 3],
}
impl From<&Feldpunkt> for Messpunkt {
    fn from(p: &Feldpunkt) -> Self {
        Self {
            teil: p.teil.clone(),
            fall: p.fall.clone(),
            groesse: p.groesse.clone(),
            ort_m: p.ort_m,
            achsen: p.achsen,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Feldpunkt {
    pub teil: String,
    pub fall: String,
    pub groesse: String,
    pub einheit: String,
    pub zone: usize,
    pub ort_m: Punkt,
    pub achsen: [Punkt; 3],
    pub werte: Option<[f64; 2]>,
    pub grenze: f64,
    pub sprung: [Option<f64>; 2],
}
fn leer(v: &[std::collections::BTreeMap<String, usize>; 3]) -> bool {
    v.iter().all(|q| q.is_empty())
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Netzabgleich {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub streifen: Vec<super::streifen::Messung>,
    /// Je globaler Achse [Anzahl, Überschreitungen]. Knoten werden pro
    /// Lastfall genau einmal gezählt, auch an einer gemeinsamen Kante.
    pub gemeinsam_xyz: [[usize; 2]; 3],
    pub neu_xyz: [[usize; 2]; 3],
    pub lager: [usize; 2],
    pub bettung_kn_m: [f64; 2],
    pub arme: usize,
    #[serde(default, skip_serializing_if = "keine_linien")]
    pub linienarme: [usize; 2],
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub verbund_m: Vec<(String, String, [Punkt; 2], [f64; 2])>,
    pub nahtpunkte: [usize; 2],
    /// Je Bauteilpaar die Länge der tatsächlich gemeinsamen FE-Kanten.
    pub naehte_m: Vec<(String, String, [f64; 2])>,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub arbeit: std::collections::BTreeMap<String, [super::Arbeit; 2]>,
    pub last_delta: [f64; 6],
    pub lager_delta: [f64; 6],
    pub rest: [f64; 2],
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Feldabweichung {
    pub teil: String,
    pub fall: String,
    pub groesse: String,
    pub einheit: String,
    pub ueberschritten: usize,
    pub rms: [f64; 3],
    pub unentschieden: usize,
    pub ort_m: Punkt,
    pub vorher: f64,
    pub nachher: f64,
    pub grenze: f64,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Spitze {
    pub teil: String,
    pub fall: String,
    pub groesse: String,
    pub einheit: String,
    pub vorher: f64,
    pub nachher: f64,
    pub grenze: f64,
    pub ort_m: Punkt,
    pub hinweis: Option<String>,
    pub merkmale: Vec<String>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Konvergenz {
    pub stufen: Vec<Netzstufe>,
    pub erreicht: bool,
    pub ende: String,
    pub faelle: Vec<String>,
}
fn keine_linien(v: &[usize; 2]) -> bool {
    *v == [0; 2]
}
impl Rechnung {
    pub fn konvergenz(&self) -> Option<Konvergenz> {
        Some(
            self.ergebnis
                .vergleich
                .as_ref()?
                .adaptive
                .as_ref()?
                .planbericht(),
        )
    }
}

/// Abweichung in der ersten positiven, auf maximale Translation eins normierten
/// Eigenform. Vorzeichen beziehen sich auf die Orientierung des FEM-Laufs.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Imperfektion {
    pub start_mm: [f64; 2],
    pub lastfaktor: f64,
    pub quelle: String,
}
impl Default for Imperfektion {
    fn default() -> Self {
        Self {
            start_mm: [0.; 2],
            lastfaktor: 1.,
            quelle: String::new(),
        }
    }
}
impl Imperfektion {
    pub fn pruefen(&self) -> R<()> {
        if self.quelle.trim().is_empty()
            || self.start_mm[0] == self.start_mm[1]
            || !self.start_mm.iter().all(|v| v.is_finite())
            || !self.lastfaktor.is_finite()
            || self.lastfaktor < 0.
        {
            return Err("Zwei unterschiedliche Anfangsauslenkungen, nichtnegativen Lastfaktor und Quelle angeben.".into());
        }
        Ok(())
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Vergleich {
    pub anteil: f64,
    pub vergroesserung: f64,
    pub zusatz_mm: [f64; 2],
    pub gesamt_mm: [f64; 2],
    pub versatz_mm: [Punkt; 2],
}
impl Stabilitaet {
    /// Projektion auf K φ = α G φ für proportionales Lastbild.
    /// (α − λ) Δe = λ e₀. Kein Ersatz für geometrisch nichtlineare Traglastanalyse.
    pub fn vergleichen(&self, i: &Imperfektion) -> R<Vergleich> {
        i.pruefen()?;
        if !self.faktor.is_finite() || i.lastfaktor >= self.faktor {
            return Err("Lastniveau erreicht oder überschreitet die erste Verzweigung. Keine elastische Vergrößerung ausgeben.".into());
        }
        let anteil = i.lastfaktor / self.faktor;
        let vergroesserung = self.faktor / (self.faktor - i.lastfaktor);
        let gesamt_mm = i.start_mm.map(|e| e * vergroesserung);
        let zusatz_mm = i
            .start_mm
            .map(|e| e * (i.lastfaktor / (self.faktor - i.lastfaktor)));
        if !vergroesserung.is_finite() || !gesamt_mm.iter().chain(&zusatz_mm).all(|x| x.is_finite())
        {
            return Err("Zu nahe am Verzweigungspunkt. Lastniveau prüfen.".into());
        }
        let versatz_mm = gesamt_mm.map(|a| self.richtung.map(|d| a * d));
        Ok(Vergleich {
            anteil,
            vergroesserung,
            zusatz_mm,
            gesamt_mm,
            versatz_mm,
        })
    }
}

/// Auf dem jeweils tatsächlich gelösten Netz, getrennt vom Feldkriterium.
pub fn knickvergleich(s: &mut System, fall: &str) -> R<()> {
    let a = s
        .netzfolge
        .as_mut()
        .ok_or("Netzfolge für den Eigenwertvergleich fehlt.")?;
    a.knickfall = Some(fall.to_owned());
    Ok(())
}

impl Konvergenz {
    /// Vergleiche jede alte positive Eigenform mit jeder neuen. Die
    /// Knotenreihenfolge und das Vorzeichen der Eigenvektoren sind beliebig.
    /// Ohne gemeinsame Translationen gibt es keine Modenzuordnung.
    pub fn moden_abgleichen(&mut self, basis: Option<&Stabilitaet>) {
        let key = |p: &Punkt| p.map(|x| (x * 1e9).round() as i64);
        let mut vor = basis;
        for schritt in &mut self.stufen {
            let neu = schritt.stabilitaet.as_ref().and_then(|r| r.as_ref().ok());
            if let (Some(a), Some(b)) = (vor, neu) {
                let index: std::collections::BTreeMap<_, _> = b
                    .knoten
                    .iter()
                    .enumerate()
                    .map(|(i, p)| (key(p), i))
                    .collect();
                let paare = a
                    .knoten
                    .iter()
                    .enumerate()
                    .filter_map(|(i, p)| Some((i, *index.get(&key(p))?)))
                    .collect::<Vec<_>>();
                schritt.gemeinsam = paare.len();
                schritt.mac = a
                    .formen
                    .iter()
                    .map(|v| {
                        b.formen
                            .iter()
                            .map(|w| {
                                let (mut aa, mut ab, mut bb) = (0., 0., 0.);
                                for &(i, j) in &paare {
                                    for (x, y) in v.u[i].into_iter().zip(w.u[j]) {
                                        aa += x * x;
                                        ab += x * y;
                                        bb += y * y;
                                    }
                                }
                                (aa > 0. && bb > 0.).then(|| (ab * ab / (aa * bb)).clamp(0., 1.))
                            })
                            .collect()
                    })
                    .collect();
            }
            vor = neu;
        }
        // Im Projekt bleiben die MAC-Matrix, Orte und Arbeitsanteile.
        // Keine Kopie aller Knoten der Zwischennetze im Projektkopf.
        for stufe in &mut self.stufen {
            if let Some(Ok(s)) = &mut stufe.stabilitaet {
                s.knoten = Vec::new();
                for f in &mut s.formen {
                    f.u = Vec::new();
                }
            }
        }
    }
}
