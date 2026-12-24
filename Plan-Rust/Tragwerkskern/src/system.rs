//! Vom unveränderten Quellstand zum gemeinsam vernetzten, prüfbaren Fachmodell.
use crate::{
    bilanz::{Achsen, Lastwert, Rolle},
    fem::{norm, Netz, Punkt},
    plan::Plan,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
pub type R<T> = Result<T, String>;
// Die frühere 6.000/12.000-Grenze stammte aus der Profilzerlegung.
// Für große lineare Modelle begrenzt zusätzlich die tatsächlich ermittelte
// Besetzung des dünnen Faktors den Speicher, auch bei ungünstiger Kopplung.
pub const MAX_KNOTEN: usize = if cfg!(target_pointer_width = "64") {
    40_000
} else {
    10_000
};
pub const MAX_ELEMENTE: usize = if cfg!(target_pointer_width = "64") {
    80_000
} else {
    20_000
};
pub const MAX_ANTWORTEN: usize = if cfg!(target_pointer_width = "64") {
    3_200_000
} else {
    1_000_000
};

fn netzumfang(m: &Netz, iteration: bool) -> R<()> {
    let (n, e) = (m.punkte.len(), m.schalen.len() + m.staebe.len());
    let (kn, el) = if iteration {
        (6000, 12000)
    } else {
        (MAX_KNOTEN, MAX_ELEMENTE)
    };
    if n > kn || e > el {
        return Err(format!("Netz zu groß · {n} Knoten und {e} Elemente, zulässig sind {kn} und {el}. Verdichtung eingrenzen oder Teilung reduzieren."));
    }
    let grenze = if iteration { 1_000_000 } else { MAX_ANTWORTEN };
    if (n + e).saturating_mul(m.faelle.len()) > grenze {
        return Err(format!("{} Netzobjekte × {} Fälle überschreiten {grenze} Ergebnisse. Fallzahl oder Netz prüfen.", n+e,m.faelle.len()));
    }
    Ok(())
}
pub fn hash<T: Serialize>(v: &T) -> String {
    format!(
        "sha256:{:x}",
        Sha256::digest(serde_json::to_vec(v).unwrap())
    )
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct System {
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub modellkennung: String,
    pub revision: String,
    pub teile: Vec<Körper>,
    pub lager: Vec<Lager>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub linienlager: Vec<crate::linienlager::Linie>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub auflagerflaechen: Vec<crate::polster::Auflager>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub arme: Vec<crate::anschluss::Anschluss>,
    pub lasten: Vec<Last>,
    pub kombinationen: Vec<Kombination>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub norm: Option<crate::norm::Ansatz>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub iteration: Option<Iteration>,
    pub teilung: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zielweite: Option<f64>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub innenrotation: bool,
    pub annahmen: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub aenderungen: Vec<String>,
    pub hoehen: BTreeMap<String, f64>,
    pub pruefer: String,
    pub bestaetigt: String,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Körper {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bettung: Option<crate::bettung::Bettung>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub raster: Option<crate::stabschnitt::Raster>,
    pub id: String,
    pub geschoss: String,
    pub rolle: Rolle,
    pub ersatz: String,
    pub flaeche: bool,
    pub punkte: Option<[Punkt; 2]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bogen: Option<crate::kurve::Bogen>,
    pub loecher: Vec<[Punkt; 2]>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub kontur: Vec<Punkt>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub aussparungen: Vec<Vec<Punkt>>,
    pub versatz: Option<Punkt>,
    pub b: f64,
    pub h: f64,
    pub material: String,
    pub e_gpa: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub g_gpa: Option<f64>,
    pub nu: Option<f64>,
    pub wichte: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub verhalten: Option<Verhalten>,
    pub gelenke: Option<[bool; 2]>,
    pub gesperrt: bool,
    pub offen: String,
    pub grund: String,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Lager {
    pub ort: Punkt,
    pub fix: [bool; 6],
    pub feder: [f64; 6],
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kontakt: Option<[i8; 3]>,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Verhalten {
    NurZug,
    NurDruck,
    ZweiteOrdnung,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Iteration {
    pub schritte: usize,
    pub limit: usize,
    pub toleranz: f64,
}
impl Default for Iteration {
    fn default() -> Self {
        Self {
            schritte: 5,
            limit: 30,
            toleranz: 1e-7,
        }
    }
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Last {
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub thermisch: bool,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub brandbeleg: String,
    pub fall: String,
    pub id: String,
    pub v: Punkt,
    pub punkt: Option<Punkt>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub moment: Option<Punkt>,
    pub lokal: bool,
    pub eigengewicht: bool,
    pub manuelles_gewicht: bool,
    pub quelle: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub linie: Option<crate::streckenlast::Linie>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gewichtshoehe: Option<[f64; 2]>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Kombination {
    pub name: String,
    pub faktoren: BTreeMap<String, f64>,
}
pub fn minus(a: Punkt, b: Punkt) -> Punkt {
    std::array::from_fn(|i| a[i] - b[i])
}
pub fn plus(a: Punkt, b: Punkt) -> Punkt {
    std::array::from_fn(|i| a[i] + b[i])
}
pub fn kreuz([a, b, c]: Punkt, [x, y, z]: Punkt) -> Punkt {
    [b * z - c * y, c * x - a * z, a * y - b * x]
}
pub fn einheit(a: Punkt) -> Punkt {
    let l = norm(a);
    a.map(|x| x / l)
}
impl Körper {
    pub fn stabwerte(&self) -> R<[f64; 5]> {
        if self.flaeche {
            return Err("Für Schalen sind keine Stabprofile zulässig.".into());
        }
        let [a, iy, iz, j] = Netz::rechteck(self.b, self.h);
        let g = match self.g_gpa {
            Some(g) => g * 1e6,
            None => self.e_gpa * 1e6 / (2. * (1. + self.nu.ok_or("Querdehnzahl fehlt.")?)),
        };
        if ![a, iy, iz, j, g].iter().all(|v| v.is_finite() && *v > 0.)
            || a > self.b * self.h * (1. + 1e-8)
            || iy > a * self.h.powi(2) / 4.
            || iz > a * self.b.powi(2) / 4.
            || j > (iy + iz) * (1. + 1e-6)
        {
            return Err("Fläche, Trägheitsmomente, Torsionskonstante und Schubmodul mit dem Profil abgleichen.".into());
        }
        Ok([a, iy, iz, j, g])
    }

    pub fn grenzen(&self) -> Option<[Punkt; 2]> {
        if self.kontur.is_empty() {
            return self.punkte;
        }
        let a = *self.kontur.first()?;
        Some([a, *self.kontur.get(1)?])
    }
    pub fn eckpunkte(&self) -> Vec<Punkt> {
        if let Some(b) = &self.bogen {
            if let Ok(teile) = b.zerlegen(self) {
                return teile.iter().flat_map(Körper::eckpunkte).collect();
            }
        }
        if self.flaeche {
            crate::polygon::ringe(self)
                .ok()
                .and_then(|v| v.into_iter().next())
                .unwrap_or_default()
        } else {
            self.punkte
                .into_iter()
                .flatten()
                .map(|q| plus(q, self.versatz.unwrap_or_default()))
                .collect()
        }
    }
}
impl System {
    pub fn quelle(p: &Plan) -> Self {
        let mut s = Self {
            name: p.name.clone(),
            revision: p.bezug.revision.clone(),
            hoehen: p
                .ebenen
                .iter()
                .cloned()
                .zip(p.geschosse.iter().map(|g| g.ffb))
                .collect(),
            teilung: 2,
            ..Default::default()
        };
        for t in &p.teile {
            let q = &t.fach;
            let mut k = Körper {
                id: t.token.clone(),
                geschoss: p.ebenen[t.geschoss].clone(),
                rolle: q.rolle,
                flaeche: matches!(t.art.as_str(), "Decke" | "Wand" | "Gründung" | "Kern")
                    || !q.kontur.is_empty()
                    || t.art == "Dach" && q.linie.is_none(),
                punkte: q.linie,
                bogen: q.bogen.clone(),
                versatz: q.exzentrizitaet_m,
                b: t.dicke,
                h: t.hoehe,
                material: q.material.clone().unwrap_or_default(),
                e_gpa: q.e_gpa.unwrap_or_default(),
                nu: q.nu,
                wichte: q.wichte,
                offen: q.annahmen.join(" · "),
                grund: format!("PLAN · {}", t.art),
                ..Default::default()
            };
            if !q.kontur.is_empty() {
                k.kontur = q.kontur.clone();
                k.punkte = None;
            } else if let Some([a, b]) = q.bereich.filter(|_| q.linie.is_none()) {
                let (z0, z1) = if matches!(t.art.as_str(), "Wand" | "Stütze") {
                    (a, b)
                } else {
                    ((a + b) / 2., (a + b) / 2.)
                };
                k.punkte = Some([[t.a.x, t.a.y, z0], [t.b.x, t.b.y, z1]]);
                if t.art == "Stütze" {
                    k.h = 0.;
                }
            }
            k.aussparungen = q.aussparungen.clone();
            if q.anschluss.as_deref() == Some("starr") {
                k.gelenke = Some([false; 2]);
            }
            for l in &q.lasten {
                let f = match l.betrag {
                    Lastwert::PunktKn(_) => {
                        k.offen.push_str(" Punktlastort ergänzen.");
                        continue;
                    }
                    Lastwert::LinieKnM(v) if !k.flaeche => v,
                    Lastwert::FlaecheKnM2(v) if k.flaeche => v,
                    _ => {
                        k.offen.push_str(" Lastverteilung prüfen.");
                        continue;
                    }
                };
                s.lasten.push(Last {
                    id: t.token.clone(),
                    fall: l.fall.clone(),
                    v: l.richtung.map(|x| x * f),
                    lokal: l.achsen == Achsen::Lokal,
                    manuelles_gewicht: l.eigengewicht,
                    ..Default::default()
                });
            }
            s.teile.push(k)
        }
        s
    }
    pub fn regeln(&mut self, p: &Plan) {
        for k in &mut self.teile {
            if k.gesperrt {
                continue;
            }
            if let Some(i) = p.index(&k.id) {
                let t = &p.teile[i];
                if k.rolle == Rolle::Offen {
                    match t.art.as_str() {
                        "Linie" | "Maß" | "Kreis" => {
                            k.rolle = Rolle::Nichttragend;
                            k.grund = "Zeichenhilfe ohne eigenen Lastabtrag".into()
                        }
                        "Stütze" | "Träger" | "Dachstab" | "Wand" | "Decke" | "Gründung"
                        | "Kern" | "Dach" => {
                            k.rolle = Rolle::Tragend;
                            k.grund = format!(
                                "{} · mögliche Tragfunktion. Alternative als nichttragend prüfen.",
                                t.art
                            )
                        }
                        _ => {}
                    }
                }
                if let Some(g) = p.geschosse.get(t.geschoss) {
                    if t.token == g.platte || t.art == "Dach" {
                        if let Some([a, b]) = t.fach.bereich {
                            k.grund=format!("PLAN · {} · Rohplatte von {a:.4} bis {b:.4} m. Mittelfläche bei {:.4} m. {} Öffnungen. Tragwirkung und Auflager prüfen.",t.art,(a+b)/2.,t.fach.aussparungen.len());
                        }
                    } else if t.art == "Bodenaufbau" {
                        k.grund = format!(
                            "PLAN · Aufbau {:.4} m als Lastquelle prüfen. Gehört zur Platte {}.",
                            g.aufbau, g.platte
                        );
                    } else if t.art == "Treppe" {
                        k.grund=format!("PLAN · Öffnung in {} berücksichtigt. Treppenlauf und Lastabtrag separat zuordnen.",t.bezug.as_deref().unwrap_or_default());
                    }
                }
                if k.punkte.is_none()
                    && k.kontur.is_empty()
                    && !k.flaeche
                    && matches!(t.art.as_str(), "Stütze" | "Träger" | "Dachstab")
                {
                    if let Some(&z) = self.hoehen.get(&k.geschoss) {
                        if t.art == "Stütze" && t.hoehe > 0. {
                            k.punkte = Some([[t.a.x, t.a.y, z], [t.a.x, t.a.y, z + t.hoehe]]);
                            k.h = 0.;
                            k.grund.push_str(" Senkrechte Achse ab Geschossunterkante vorgeschlagen. Zweites Querschnittsmaß angeben.");
                        } else if t.laenge() > 1e-6 && t.art == "Träger" {
                            k.punkte = Some([[t.a.x, t.a.y, z], [t.b.x, t.b.y, z]]);
                            k.grund.push_str(" Waagrechte Achse auf Geschosskote vorgeschlagen. Höhenversatz prüfen.");
                        }
                    }
                }
                if t.art == "Wand"
                    && t.fach.bim.is_none()
                    && t.fach.linie.is_none()
                    && t.fach.kontur.is_empty()
                    && t.fach.bereich.is_none()
                {
                    if let Some(&z) = self.hoehen.get(&k.geschoss).filter(|_| t.hoehe > 0.) {
                        let (unten, oben) = if let Some(g) = p
                            .geschosse
                            .get(t.geschoss)
                            .filter(|g| (g.ffb - z).abs() < 1e-8)
                        {
                            (
                                g.mitte,
                                if (t.hoehe - g.licht).abs() < 1e-7 {
                                    g.oben
                                } else {
                                    z + t.hoehe
                                },
                            )
                        } else {
                            (z, z + t.hoehe)
                        };
                        k.kontur =
                            crate::polygon::rechteck([[t.a.x, t.a.y, unten], [t.b.x, t.b.y, oben]]);
                        k.punkte = None;
                        k.loecher.clear();
                        if !k.offen.contains("Geänderte Quelle") {
                            k.offen = t.fach.annahmen.join(" · ");
                        }
                        for o in p
                            .teile
                            .iter()
                            .filter(|o| o.bezug.as_ref() == Some(&t.token))
                        {
                            if let Some(h) = o.fach.bruestung_m.filter(|_| o.hoehe > 0.) {
                                k.loecher
                                    .push([[o.a.x, o.a.y, z + h], [o.b.x, o.b.y, z + h + o.hoehe]]);
                            } else {
                                k.offen.push_str(&format!(
                                    " {} · Brüstung und Höhe ergänzen",
                                    o.token
                                ));
                            }
                        }
                        k.grund=format!("PLAN-Wandachse ab FFB {z:.4} m · Höhe {:.4} m. Vorschlag für die Schale von {unten:.4} bis {oben:.4} m. Anschluss an Plattenmitten, Öffnungen und Eigengewicht der Verlängerung prüfen.",t.hoehe);
                    } else if k.punkte.is_none() {
                        k.offen = "Höhenlage der Wand und Öffnungen prüfen".into();
                    }
                }
                if matches!(t.art.as_str(), "Fenster" | "Tür")
                    && t.bezug.is_some()
                    && k.rolle == Rolle::Offen
                {
                    k.rolle = Rolle::Nichttragend;
                    k.grund = format!(
                        "Öffnung in {}. Rand und Lasten prüfen.",
                        t.bezug.as_deref().unwrap_or_default()
                    );
                }
            }
            if k.rolle == Rolle::Tragend {
                if k.gelenke.is_none() {
                    k.gelenke = Some([false; 2]);
                    k.grund
                        .push_str(" Gemeinsame Knoten für durchgehende Wirkung. Gelenke prüfen.");
                }
                if k.versatz.is_none() {
                    k.versatz = Some([0.; 3]);
                    k.grund
                        .push_str(" Zentriert vorgeschlagen. Achslage prüfen.");
                }
            }
        }
        if self.lager.is_empty() && self.linienlager.is_empty() && self.auflagerflaechen.is_empty()
        {
            let tief = self
                .teile
                .iter()
                .filter(|t| t.rolle == Rolle::Tragend)
                .flat_map(Körper::eckpunkte)
                .map(|a| a[2])
                .fold(f64::INFINITY, f64::min);
            for t in self
                .teile
                .iter()
                .filter(|t| t.rolle == Rolle::Tragend && !t.gesperrt)
            {
                let ecken = t.eckpunkte();
                if let Some(a) = ecken.first() {
                    if ecken.iter().any(|b| a[2] != b[2]) {
                        for ort in ecken {
                            if ort[2] == tief && !self.lager.iter().any(|l| l.ort == ort) {
                                self.lager.push(Lager {
                                    ort,
                                    fix: [true; 6],
                                    ..Default::default()
                                });
                            }
                        }
                    }
                }
            }
            if !self.lager.is_empty() {
                self.annahmen.push_str(
                    " Vorschlag am tiefsten Fußpunkt eingespannt. Boden und Lagerfreiheit prüfen.",
                );
            }
        }
        self.bestaetigt.clear();
    }
    pub fn stand(&self, p: &Plan) -> String {
        let mut s = self.clone();
        s.bestaetigt.clear();
        hash(&("struct-linear-3", &p.bezug, s))
    }
    /// Für Quelldateien ohne eingebettete Modellkennung. Eine lokale Eingabe
    /// darf die Kennung eines bestehenden Auftrags oder einer Datei nie ersetzen.
    pub fn modell<'a>(
        &'a self,
        p: &'a Plan,
        auftrag: Option<&'a serde_json::Value>,
    ) -> R<Option<&'a str>> {
        let fest = auftrag
            .and_then(|a| a["modelId"].as_str())
            .or(p.modell.as_deref());
        let id = self.modellkennung.as_str();
        if id.is_empty() {
            return Ok(fest);
        }
        if p.bezug.beispiel
            || id != id.trim()
            || id.len() > 255
            || id.chars().any(char::is_control)
            || fest.is_some_and(|s| s != id)
            || p.modell.as_deref().is_some_and(|s| s != id)
        {
            return Err("Die lokale Modellkennung muss zur geöffneten PLAN-Datei und zum verknüpften Auftrag passen.".into());
        }
        Ok(Some(id))
    }
    pub fn faelle(&self) -> Vec<String> {
        self.lasten
            .iter()
            .map(|l| l.fall.clone())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect()
    }
    pub fn netz(&self, p: &Plan) -> R<Netz> {
        self.modell(p, None)?;
        for l in &self.lasten {
            if l.gewichtshoehe.is_some()
                && (!l.eigengewicht
                    || l.thermisch
                    || !self.teile.iter().any(|t| t.id == l.id && t.flaeche))
            {
                return Err(
                    "Eine Höhenbegrenzung ist nur beim Eigengewicht einer Schale zulässig.".into(),
                );
            }
            if let Some(q) = &l.linie {
                let t = self
                    .teile
                    .iter()
                    .find(|t| t.id == l.id)
                    .ok_or("Schale der Streckenlast fehlt.")?;
                q.pruefen(l, t)?;
            }
            if !l.thermisch {
                if !l.brandbeleg.is_empty() {
                    return Err(format!(
                        "{} · Brandbegründung an mechanischer Last entfernen",
                        l.fall
                    ));
                }
                continue;
            }
            if !self
                .norm
                .as_ref()
                .and_then(|n| n.aktionen.get(&l.fall))
                .is_some_and(|a| a.art == crate::norm::Art::Ad)
                || l.brandbeleg.trim().len() < 8
                || self.lasten.iter().filter(|x| x.fall == l.fall).count() != 1
                || !l.id.is_empty()
                || !l.quelle.is_empty()
                || l.v != [0.; 3]
                || l.moment.is_some()
                || l.punkt.is_some()
                || l.lokal
                || l.eigengewicht
                || l.manuelles_gewicht
                || self
                    .kombinationen
                    .iter()
                    .any(|k| k.faktoren.contains_key(&l.fall))
            {
                return Err(format!("{} · Reiner Temperaturbrand benötigt eine eigene außergewöhnliche Einwirkung Ad ohne mechanischen Lastanteil sowie eine Begründung zur Behandlung thermischer Zwängungen.",l.fall));
            }
        }
        if let Some(a) = &self.norm {
            let design = a.bilden(self)?;
            for l in self.lasten.iter().filter(|l| l.thermisch) {
                if !design.iter().any(|k| {
                    k.kind == "ULS_ACC"
                        && k.factors.get(&l.fall) == Some(&1.)
                        && k.factors.iter().any(|(x, f)| {
                            x != &l.fall && *f != 0. && a.aktionen[x].art != crate::norm::Art::Ad
                        })
                }) {
                    return Err(format!(
                        "{} · Brand ohne zugehörige mechanische G/Q-Kombination.",
                        l.fall
                    ));
                }
            }
            let mut s = self.clone();
            s.norm = None;
            s.kombinationen.extend(design.iter().map(|f| f.kombi()));
            let mut m = s.aus_einwirkungen(p)?;
            m.regelstand = hash(&(a, &design, &self.kombinationen));
            m.design = design;
            return self.netz_abschliessen(m);
        }
        self.netz_abschliessen(self.aus_einwirkungen(p)?)
    }
    // Schnittgeometrie erst nach der Zuordnung der Schalenformulierung,
    // Zusammenführung der Bogenabschnitte und allen zusätzlichen Fällen.
    fn netz_abschliessen(&self, m: Netz) -> R<Netz> {
        netzumfang(&m, self.iteration.is_some())?;
        Ok(m)
    }
    fn aus_einwirkungen(&self, p: &Plan) -> R<Netz> {
        for t in self.teile.iter().filter(|t| t.rolle == Rolle::Tragend) {
            crate::stabschnitt::pruefen(t)?;
        }
        let orte = self.anker()?;
        let mut m = if self
            .teile
            .iter()
            .any(|t| t.bogen.is_some() && t.rolle == Rolle::Tragend)
        {
            crate::kurve::netz(self, p, &orte)?
        } else {
            self.linear(p, &orte)?
        };
        self.koppeln(&mut m, &orte)?;
        m.innenrotation = self.innenrotation;
        if m.innenrotation
            && (m.schalen.is_empty()
                || !m.orthotrop.is_empty()
                || !m.segmentbasis.is_empty()
                || m.schalen.iter().any(|t| t.0.len() != 3))
        {
            return Err("Schalen mit inneren Rotationen brauchen ebene, isotrope und je Element homogene Dreiecksflächen. Beim Standardansatz bleiben oder die Elementwahl prüfen.".into());
        }
        netzumfang(&m, self.iteration.is_some())?;
        for t in self.teile.iter().filter(|t| t.verhalten.is_some()) {
            if t.flaeche || t.bogen.is_some() || t.rolle != Rolle::Tragend {
                return Err(format!(
                    "{} · Sonderverhalten nur für gerade Tragstäbe",
                    t.id
                ));
            }
            let art = t.verhalten.unwrap();
            let axial = art != Verhalten::ZweiteOrdnung;
            if axial
                && (t.gelenke != Some([true; 2])
                    || self
                        .lasten
                        .iter()
                        .any(|l| l.id == t.id && l.punkt.is_none()))
            {
                return Err(format!("{} · reiner Axialstab braucht beide Biegegelenke und nur Knotenlasten an den Enden",t.id));
            }
            if !axial && (t.gelenke != Some([false; 2]) || self.teilung < 2) {
                return Err(format!("{} · II. Ordnung erfordert mindestens Teilung 2 und Stabenden ohne lokale Freigabe",t.id));
            }
            let mut count = 0;
            for (i, _) in m.staebe.iter().enumerate().filter(|(_, b)| b.4 == t.id) {
                count += 1;
                m.verhalten.insert(i, art);
            }
            if count == 0 || axial && count != 1 {
                return Err(format!(
                    "{} · Axialstab an jedem Zwischenanschluss in einzelne Stäbe aufteilen",
                    t.id
                ));
            }
        }
        for l in &self.lager {
            let i = m.knoten(l.ort);
            if let Some(k) = l.kontakt {
                for (j, d) in k.into_iter().enumerate() {
                    if d == 0 {
                        continue;
                    }
                    if !matches!(d, -1 | 1) || (!l.fix[j] && l.feder[j] <= 0.) {
                        return Err(format!(
                            "K{i} · Kontakt braucht Fixierung oder positive Feder in Richtung {}",
                            j + 1
                        ));
                    }
                    m.kontakt.insert((i, j), d);
                }
            }
        }
        if !m.verhalten.is_empty() || !m.kontakt.is_empty() || m.polster.iter().any(|q| q.einseitig)
        {
            let it = self
                .iteration
                .ok_or("Unter Netz und Lauf Lastschritte und Konvergenzkontrolle aktivieren")?;
            if !(1..=100).contains(&it.schritte)
                || !(2..=200).contains(&it.limit)
                || !(1e-10..=1e-5).contains(&it.toleranz)
            {
                return Err(
                    "Lastschritte 1–100, Iterationen 2–200, relative Toleranz 1e-10 bis 1e-5"
                        .into(),
                );
            }
            if (m.verhalten.len() + m.kontakt.len() + m.polster.len())
                * it.schritte
                * m.faelle.len()
                > 300000
            {
                return Err(
                    "Lastschrittprotokoll zu groß · weniger Schritte oder Fälle wählen".into(),
                );
            }
            m.iteration = Some(it);
        } else if self.iteration.is_some() {
            return Err("Kein einseitiger Kontakt oder Sonderstab definiert. Lastschritte deaktivieren oder Verhalten wählen.".into());
        }
        Ok(m)
    }
    /// Ein gemeinsamer Ansatz für das Tragwerk und die gesondert untersuchte
    /// Lagerungsvariante. Die zugelassenen Knoten bestimmt das übergebene Netz.
    pub fn lager_einsetzen(
        &self,
        m: &mut Netz,
        anteile: &BTreeMap<String, BTreeMap<usize, f64>>,
        zulässig: impl Fn(usize, Punkt) -> bool,
    ) -> R<()> {
        for l in &self.lager {
            let i = m.knoten(l.ort);
            if !zulässig(i, l.ort)
                || !m.lager.insert(i)
                || l.feder
                    .iter()
                    .enumerate()
                    .any(|(j, &c)| !c.is_finite() || c < 0. || c > 0. && l.fix[j])
                || !(l.fix.iter().any(|x| *x) || l.feder.iter().any(|x| *x > 0.))
            {
                return Err(format!(
                    "Lager {:?} · Anschluss, Belegung oder Steifigkeit prüfen",
                    l.ort
                ));
            }
            m.fix.insert(i, l.fix);
            m.federn.insert(i, l.feder);
        }
        let einzellager = m.lager.clone();
        crate::linienlager::einsetzen(self, m)?;
        for t in &self.teile {
            if let Some(b) = &t.bettung {
                b.anschliessen(
                    t,
                    m,
                    anteile
                        .get(&t.id)
                        .ok_or("Flächenbettung ohne tragende Platte.")?,
                )?;
            }
        }
        crate::polster::einsetzen(self, m)?;
        m.verteilt = m.lager.difference(&einzellager).copied().collect();
        if m.lager.is_empty() {
            return Err("Keine Lager definiert".into());
        }
        Ok(())
    }
    pub fn linear(&self, p: &Plan, orte: &[[Punkt; 2]]) -> R<Netz> {
        if self.teile.len() > 25000 || self.lasten.len() > 4096 || self.lager.len() > 6000 {
            return Err("Modell überschreitet die Kapazität des lokalen Solvers.".into());
        }
        if self.name.trim().is_empty() || self.revision.trim().is_empty() {
            return Err("Projekt und Revision ergänzen.".into());
        }
        if !(1..=24).contains(&self.teilung) {
            return Err("Teilung von 1 bis 24 wählen.".into());
        }
        let mut ids = BTreeSet::new();
        for t in &self.teile {
            if t.id.trim().is_empty() || !ids.insert(t.id.as_str()) {
                return Err(format!("Fehlende oder doppelte Kennung · {}", t.id));
            }
            if t.rolle == Rolle::Offen || !t.offen.trim().is_empty() {
                return Err(format!("{} · Zuordnung oder Annahme offen", t.id));
            }
            if t.rolle == Rolle::Ersetzt
                && !self
                    .teile
                    .iter()
                    .any(|x| x.id == t.ersatz && x.rolle == Rolle::Tragend)
            {
                return Err(format!("{} · tragender Ersatz fehlt", t.id));
            }
        }
        for t in &p.teile {
            if !ids.contains(t.token.as_str()) {
                return Err(format!("{} fehlt in der Bilanz", t.token));
            }
        }
        let mut m = Netz::default();
        m.faelle = self.faelle();
        if m.faelle.is_empty() || m.faelle.iter().any(|x| x.trim().is_empty()) {
            return Err("Lastfall mit Kennung ergänzen".into());
        }
        let basis = m.faelle.clone();
        m.basisanzahl = basis.len();
        for k in &self.kombinationen {
            if k.name.trim().is_empty()
                || m.faelle.contains(&k.name)
                || k.faktoren.keys().any(|x| !basis.contains(x))
                || k.faktoren.values().any(|x| !x.is_finite())
                || !k.faktoren.values().any(|v| *v != 0.)
            {
                return Err(format!(
                    "Kombination {} · Name oder Faktoren prüfen",
                    k.name
                ));
            }
            m.faelle.push(k.name.clone());
        }
        if m.faelle.len() > 512 {
            return Err("Höchstens 512 Lastfälle einschließlich Kombinationen".into());
        }
        let mut anker: Vec<_> = orte.iter().flatten().copied().collect();
        let mut ringe = BTreeMap::new();
        crate::linienlager::anker(self, &mut anker)?;
        for l in &self.lager {
            anker.push(l.ort)
        }
        for l in &self.lasten {
            if let Some(o) = l.punkt {
                anker.push(o)
            }
        }
        let mut aktiv = vec![];
        for t in self.teile.iter().filter(|t| t.rolle == Rolle::Tragend) {
            let [mut a, mut b] = t
                .grenzen()
                .ok_or_else(|| format!("{} · räumliche Geometrie fehlt", t.id))?;
            let e = t
                .versatz
                .ok_or_else(|| format!("{} · Versatz fehlt", t.id))?;
            if [a, b, e]
                .iter()
                .flatten()
                .any(|v| !v.is_finite() || v.abs() > 1e6)
            {
                return Err(format!("{} · XYZ außerhalb des Rechenbereichs", t.id));
            }
            a = plus(a, e);
            b = plus(b, e);
            if t.gelenke.is_none() || t.flaeche && t.gelenke != Some([false; 2]) {
                return Err(format!("{} · Kopplung der Freiheitsgrade prüfen", t.id));
            }
            if t.material.trim().is_empty()
                || !t.e_gpa.is_finite()
                || t.e_gpa <= 0.
                || !t.nu.is_some_and(|v| (-0.99..0.5).contains(&v))
            {
                return Err(format!("{} · Material, E oder ν fehlen", t.id));
            }
            if !t.b.is_finite()
                || t.b <= 0.
                || (!t.flaeche && (!t.h.is_finite() || t.h <= 0.))
                || norm(minus(a, b)) < 1e-6
            {
                return Err(format!("{} · Querschnitt oder Abmessungen prüfen", t.id));
            }
            if t.g_gpa.is_some() {
                let q = t.stabwerte().map_err(|e| format!("{} · {e}", t.id))?;
                m.querschnitte.insert(t.id.clone(), q);
            }
            m.material
                .insert(t.id.clone(), [t.e_gpa * 1e6, t.nu.unwrap()]);
            if !t.flaeche && (!t.kontur.is_empty() || !t.aussparungen.is_empty()) {
                return Err(format!("{} · Flächenränder an Stabachse", t.id));
            }
            if t.flaeche {
                let r = crate::polygon::ringe(t).map_err(|e| format!("{} · {e}", t.id))?;
                anker.extend(r.iter().flatten().copied());
                ringe.insert(&t.id, r);
            } else {
                anker.extend([a, b]);
            }
            aktiv.push((t, a, b));
        }
        if aktiv.is_empty() {
            return Err("Keine tragenden Körper".into());
        }
        let mut anteile: BTreeMap<String, BTreeMap<usize, f64>> = BTreeMap::new();
        let mut achsen = BTreeMap::new();
        let mut belegt = BTreeSet::new();
        let mut flaechen = vec![];
        let mut anschluesse = vec![];
        {
            for (id, r) in &ringe {
                for rand in r {
                    for (&a, &b) in rand.iter().zip(rand.iter().cycle().skip(1)) {
                        anschluesse.push((*id, a, b));
                    }
                }
            }
            for &(t, a, b) in &aktiv {
                if !t.flaeche {
                    anschluesse.push((&t.id, a, b))
                }
            }
        }
        let linien = crate::schnitt::sammeln(&ringe, &anschluesse, &mut anker)?;
        let mut vorab = crate::polygon::gemeinsam(&ringe, &mut anker, &linien, self.zielweite)?;
        for (t, a, b) in aktiv {
            let weights = anteile.entry(t.id.clone()).or_default();
            let d = minus(b, a);
            if t.flaeche {
                let rand = vorab
                    .remove(&t.id)
                    .ok_or("Schale fehlt im gemeinsamen Grundnetz.")?;
                for (id, alt) in &flaechen {
                    if crate::polygon::ueberlappung(alt, &rand) {
                        return Err(format!("{} und {id} · Schalen überlappen sich", t.id));
                    }
                }
                for &(id, start, ende) in &anschluesse {
                    if id != &t.id && rand.ungeteilt(start, ende) {
                        return Err(format!("{} und {id} · Anschluss schneidet eine Zelle. Am Schnitt teilen und gemeinsame Kanten anlegen.",t.id));
                    }
                }
                achsen.insert(&t.id, rand.achsen);
                rand.einbauen(&mut m, t, self.teilung, weights, &mut belegt)
                    .map_err(|e| format!("{} · {e}", t.id))?;
                flaechen.push((&t.id, rand));
            } else {
                if !t.loecher.is_empty() {
                    return Err(format!(
                        "{} · Stab mit Öffnung gesondert idealisieren",
                        t.id
                    ));
                }
                achsen.insert(&t.id, crate::stabschnitt::achsen(d));
                let mut schnitt = vec![0., 1.];
                {
                    schnitt.extend(
                        anker
                            .iter()
                            .filter_map(|&p| crate::polygon::parameter(a, b, p)),
                    );
                    schnitt.sort_by(f64::total_cmp);
                    schnitt.dedup_by(|x, y| (*x - *y).abs() < 1e-8);
                    let grob = schnitt.clone();
                    for paar in grob.windows(2) {
                        for j in 1..if matches!(
                            t.verhalten,
                            Some(Verhalten::NurZug | Verhalten::NurDruck)
                        ) {
                            1
                        } else {
                            self.teilung
                        } {
                            schnitt.push(
                                paar[0] + (paar[1] - paar[0]) * j as f64 / self.teilung as f64,
                            );
                        }
                    }
                }
                schnitt.sort_by(f64::total_cmp);
                schnitt.dedup_by(|x, y| (*x - *y).abs() < 1e-8);
                for ab in schnitt.windows(2) {
                    let [i, j] = [ab[0], ab[1]].map(|r| m.knoten(plus(a, d.map(|x| x * r))));
                    let l = norm(minus(m.punkte[i], m.punkte[j]));
                    for k in [i, j] {
                        *weights.entry(k).or_default() += l / 2.;
                    }
                    let [ga, gb] = t.gelenke.unwrap();
                    m.frei
                        .insert(m.staebe.len(), [ga && ab[0] == 0., gb && ab[1] == 1.]);
                    if !belegt.insert([i.min(j), i.max(j), usize::MAX, usize::MAX]) {
                        return Err(format!("{} · doppelter Stab", t.id));
                    }
                    m.staebe.push((i, j, t.b, t.h, t.id.clone()));
                }
            }
            if weights.is_empty() {
                return Err(format!("{} · keine Elemente übrig", t.id));
            }
            netzumfang(&m, self.iteration.is_some())?;
        }
        self.lager_einsetzen(&mut m, &anteile, |i, p| {
            anteile.values().any(|w| w.contains_key(&i))
                || orte.iter().any(|[a, _]| norm(minus(*a, p)) < 1e-9)
        })?;
        let mut eigen = BTreeSet::new();
        m.eingabezeilen = vec![[0.; 6]; self.lasten.len()];
        for (zeile, l) in self.lasten.iter().enumerate() {
            // Für Ad ohne direkte Ersatzkraft bleibt der Lastvektor null.
            // Der Ereignisfaktor gehört trotzdem zur außergewöhnlichen Kombination.
            if l.thermisch {
                continue;
            }
            let t = self
                .teile
                .iter()
                .find(|t| t.id == l.id)
                .ok_or_else(|| format!("Last {} · {} fehlt", l.fall, l.id))?;
            let w = anteile
                .get(&l.id)
                .ok_or_else(|| format!("Last auf {} · tragenden Empfänger auswählen", l.id))?;
            let mut v = l.v;
            if !l.quelle.is_empty() && !ids.contains(l.quelle.as_str()) {
                return Err(format!("{} · unbekannte Lastquelle {}", l.fall, l.quelle));
            }
            if l.manuelles_gewicht && (!eigen.insert(&l.id) || l.eigengewicht) {
                return Err(format!("{} · doppeltes Eigengewicht", t.id));
            }
            if l.eigengewicht {
                if !eigen.insert(&l.id) || l.punkt.is_some() || l.lokal || v != [0.; 3] {
                    return Err(format!(
                        "{} · doppeltes oder widersprüchliches Eigengewicht",
                        t.id
                    ));
                }
                let gamma = t
                    .wichte
                    .filter(|x| *x > 0.)
                    .ok_or_else(|| format!("{} · Wichte fehlt", t.id))?;
                v[2] = if let Some(q) = m.querschnitte.get(&t.id) {
                    -gamma * q[0]
                } else {
                    -gamma * t.b * if t.flaeche { 1. } else { t.h }
                };
            }
            let mut moment = l.moment.unwrap_or_default();
            if l.moment.is_some() && (l.punkt.is_none() || l.manuelles_gewicht || l.eigengewicht) {
                return Err(format!("{} · Einzelmoment braucht einen Angriffspunkt und eine eigene Lastzeile ohne Eigengewicht",t.id));
            }
            if v.iter().chain(&moment).any(|x| !x.is_finite())
                || norm(v) == 0. && norm(moment) == 0.
            {
                return Err(format!("{} · Lastbetrag fehlt", t.id));
            }
            if l.lokal {
                let basis = achsen[&l.id];
                v = std::array::from_fn(|i| (0..3).map(|j| v[j] * basis[j][i]).sum());
                moment = std::array::from_fn(|i| (0..3).map(|j| moment[j] * basis[j][i]).sum());
            }
            let punkt = l.punkt.map(|q| m.knoten(q));
            if punkt.is_some_and(|i| !w.contains_key(&i)) {
                return Err(format!("{} · Punktlast ohne Anschluss", t.id));
            }
            let fall = basis.iter().position(|k| k == &l.fall).unwrap();
            if punkt.is_none() && !t.flaeche {
                let [a, b]: [Punkt; 2] = t.eckpunkte().try_into().map_err(|_| {
                    format!("{} · keine eindeutige Stabachse zur Lastbilanz.", t.id)
                })?;
                let laenge = crate::fem::norm(minus(b, a));
                let [x, y, z] = v.map(|d| d * laenge);
                addiere(
                    &mut m.eingabezeilen[zeile],
                    [x, y, z, 0., 0., 0.],
                    plus(a, b).map(|d| 0.5 * d),
                    1.,
                );
                let q = m
                    .linien
                    .entry(t.id.clone())
                    .or_insert_with(|| vec![[0.; 3]; m.faelle.len()]);
                q[fall] = plus(q[fall], v);
                for (k, c) in self.kombinationen.iter().enumerate() {
                    if let Some(r) = c.faktoren.get(&l.fall) {
                        let j = k + basis.len();
                        q[j] = plus(q[j], v.map(|x| x * r));
                    }
                }
                continue;
            }
            let zonen = if let Some(b) = l.gewichtshoehe {
                Some(crate::streckenlast::band(&m, t, l, b)?)
            } else if let Some(q) = &l.linie {
                q.pruefen(l, t)?;
                Some(q.anteile(&m, &t.id)?)
            } else {
                None
            };
            for (&i, &a) in zonen.as_ref().unwrap_or(w) {
                if punkt.is_some_and(|k| k != i) {
                    continue;
                }
                let [x, y, z] = v;
                let [mx, my, mz] = moment;
                addiere(
                    &mut m.eingabezeilen[zeile],
                    [x, y, z, mx, my, mz],
                    m.punkte[i],
                    if punkt.is_some() { 1. } else { a },
                );
                for (j, &z) in v
                    .iter()
                    .chain(&moment)
                    .enumerate()
                    .filter(|(_, v)| **v != 0.)
                {
                    let f = z * if punkt.is_some() { 1. } else { a };
                    // Auch gegenläufige Beiträge einzeln halten. Aus einer
                    // saldierten Kraft ließe sich z.B. die Eignung für die
                    // Erdbebenmasse nicht mehr sicher ableiten.
                    let grenze = if self.iteration.is_some() {
                        1_000_000
                    } else {
                        MAX_ANTWORTEN
                    };
                    if m.lasten.len() >= grenze {
                        return Err(format!("Mehr als {grenze} Knotenlastanteile einschließlich Kombinationen. Laststellungen und Netzumfang prüfen."));
                    }
                    m.lasten.push((i, j, f, fall));
                    for (k, c) in self.kombinationen.iter().enumerate() {
                        if let Some(r) = c.faktoren.get(&l.fall) {
                            if m.lasten.len() >= grenze {
                                return Err(format!("Mehr als {grenze} Knotenlastanteile einschließlich Kombinationen. Laststellungen und Netzumfang prüfen."));
                            }
                            m.lasten.push((i, j, f * r, k + basis.len()))
                        }
                    }
                }
            }
        }
        netzumfang(&m, self.iteration.is_some())?;
        Ok(m)
    }
}

impl System {
}


type Kraft = [f64; 6];
/// Kraft und Moment im globalen Nullpunkt aufsummieren.
fn addiere(dst: &mut Kraft, v: Kraft, r: Punkt, faktor: f64) {
    let f = [v[0], v[1], v[2]].map(|x| faktor * x);
    let m = [v[3], v[4], v[5]].map(|x| faktor * x);
    let t = plus(m, kreuz(r, f));
    for (a, b) in dst.iter_mut().zip([f[0], f[1], f[2], t[0], t[1], t[2]]) {
        *a += b;
    }
}
