//! Weg des Wassers: Teilfläche → Rinne → Ablauf → Fallrohr, auf Wunsch weiter
//! auf ein tieferes Dach.
//!
//! Was keinen vollständigen Weg hat, steht als Befund mit Ort und Fläche in
//! der Liste. Es wird nie stillschweigend einem Ablauf zugeschlagen.
use super::flaechen::{summe, teilflaechen, Teilflaeche};
use super::*;
use crate::baukoerper::dach::daecher;
use crate::detail::Book;

/// Kleinere Anteile sind Rechenreste.
const REST: f64 = 1e-9;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Stufe {
    /// Wasser ohne geklärten Weg.
    Offen,
    /// Weg vorhanden, eine Angabe ist zu prüfen.
    Hinweis,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Befund {
    pub stufe: Stufe,
    pub dach: String,
    /// Stelle im Grundriss.
    pub ort: Option<Pt>,
    /// Betroffene Grundfläche in m².
    pub grund: f64,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Ablaufstelle {
    pub id: String,
    pub name: String,
    pub dach: String,
    pub ort: Pt,
    /// Tiefste Traufe, von der hier Wasser ankommen kann.
    pub hoehe: Option<f64>,
}

/// Anteil einer Teilfläche an einem Ablauf.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Anteil {
    pub flaeche: usize,
    pub ablauf: usize,
    pub rinne: Option<String>,
    pub grund: f64,
    pub stuecke: Vec<Vec<Pt>>,
}

/// Fallrohr, das auf ein tieferes Dach entwässert.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Weiterleitung {
    pub fallrohr: usize,
    pub ablauf: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Netz {
    pub teilflaechen: Vec<Teilflaeche>,
    pub ablaeufe: Vec<Ablaufstelle>,
    pub anteile: Vec<Anteil>,
    /// Teilflächen ohne Rinne und ohne Ablauf.
    pub offen: Vec<usize>,
    /// Fallrohre in der Reihenfolge der Angaben, mit vorhandenen Abläufen.
    pub fallrohre: Vec<Vec<usize>>,
    pub weiter: Vec<Weiterleitung>,
    pub befunde: Vec<Befund>,
}

/// Wie das Wasser einer Teilfläche zu den Abläufen kommt.
enum Weg {
    Rinne {
        name: String,
        ablaeufe: Vec<usize>,
    },
    /// Flache Fläche mit Abläufen in der Fläche.
    Flach(Vec<usize>),
    Keiner(String),
}
impl Weg {
    fn ablaeufe(&self) -> &[usize] {
        match self {
            Self::Rinne { ablaeufe, .. } | Self::Flach(ablaeufe) => ablaeufe,
            Self::Keiner(_) => &[],
        }
    }
}

fn weg(e: &Entwaesserung, ablaeufe: &[Ablaufstelle], t: &Teilflaeche) -> Weg {
    let rinne = e
        .rinnen
        .iter()
        .find(|r| r.dach == t.dach && r.traufen.contains(&t.traufe));
    let am_dach = |f: &dyn Fn(&str) -> bool| -> Vec<usize> {
        ablaeufe
            .iter()
            .enumerate()
            .filter(|(_, a)| a.dach == t.dach && f(&a.id))
            .map(|(i, _)| i)
            .collect()
    };
    if let Some(r) = rinne {
        let ix = am_dach(&|id| r.ablaeufe.iter().any(|a| a == id));
        return if ix.is_empty() {
            Weg::Keiner(format!("{} hat keinen Ablauf", r.name))
        } else {
            Weg::Rinne {
                name: r.name.clone(),
                ablaeufe: ix,
            }
        };
    }
    if !t.flach {
        return Weg::Keiner("keine Rinne an der Traufe".into());
    }
    // Abläufe an einer Rinne liegen nicht in der Fläche.
    let ix = am_dach(&|id| {
        !e.rinnen
            .iter()
            .any(|r| r.dach == t.dach && r.ablaeufe.iter().any(|a| a == id))
    });
    if ix.is_empty() {
        Weg::Keiner("kein Ablauf in der Dachfläche".into())
    } else {
        Weg::Flach(ix)
    }
}

/// Bestimmt den Weg aller Dachflächen aus Dachmodell und Angaben.
pub(super) fn ermitteln(b: &Book) -> R<Netz> {
    let e = &b.regenwasser;
    let teilflaechen = teilflaechen(b)?;
    let mut n = Netz {
        ablaeufe: Vec::new(),
        anteile: Vec::new(),
        offen: Vec::new(),
        fallrohre: Vec::new(),
        weiter: Vec::new(),
        befunde: Vec::new(),
        teilflaechen,
    };
    let mut ids = BTreeSet::new();
    for d in daecher(b) {
        for a in &d.ablaeufe {
            if !ids.insert(a.id.as_str()) {
                return Err(format!(
                    "{} · Die Kennung von {} ist im Projekt doppelt.",
                    d.name, a.name
                ));
            }
            n.ablaeufe.push(Ablaufstelle {
                id: a.id.clone(),
                name: a.name.clone(),
                dach: d.id.clone(),
                ort: a.ort,
                hoehe: None,
            });
        }
    }
    let wege: Vec<Weg> = n
        .teilflaechen
        .iter()
        .map(|t| weg(e, &n.ablaeufe, t))
        .collect();
    n.zuteilen(&wege);
    n.angaben_pruefen(b);
    n.weiterleiten(e, &wege);
    n.enden_pruefen(e);
    n.ueberdeckung_melden();
    Ok(n)
}

impl Netz {
    fn orte(&self, ix: &[usize]) -> Vec<Pt> {
        ix.iter().map(|&i| self.ablaeufe[i].ort).collect()
    }
    fn hinweis(&mut self, dach: &str, ort: Option<Pt>, grund: f64, text: String) {
        self.befunde.push(Befund {
            stufe: Stufe::Hinweis,
            dach: dach.into(),
            ort,
            grund,
            text,
        });
    }
    fn luecke(&mut self, dach: &str, ort: Pt, grund: f64, text: String) {
        self.befunde.push(Befund {
            stufe: Stufe::Offen,
            dach: dach.into(),
            ort: Some(ort),
            grund,
            text,
        });
    }

    fn zuteilen(&mut self, wege: &[Weg]) {
        for (i, w) in wege.iter().enumerate() {
            let t = self.teilflaechen[i].clone();
            for &a in w.ablaeufe() {
                let h = &mut self.ablaeufe[a].hoehe;
                *h = Some(h.map_or(t.traufhoehe, |v| v.min(t.traufhoehe)));
            }
            let orte = self.orte(w.ablaeufe());
            let (rinne, teile) = match w {
                Weg::Rinne { name, .. } => (Some(name.clone()), t.teilen_rinne(&orte)),
                Weg::Flach(_) => (None, t.teilen_flach(&orte)),
                Weg::Keiner(grund) => {
                    let mut text = format!("{} · {grund}", t.name());
                    if let Some(u) = self.darunter(&t) {
                        text += &format!(". Das Wasser tropft auf {u}");
                    }
                    self.offen.push(i);
                    self.luecke(&t.dach, t.stelle(), t.grund, text);
                    continue;
                }
            };
            for (k, stuecke) in teile {
                let grund = summe(&stuecke);
                if grund > REST {
                    self.anteile.push(Anteil {
                        flaeche: i,
                        ablauf: w.ablaeufe()[k],
                        rinne: rinne.clone(),
                        grund,
                        stuecke,
                    });
                }
            }
        }
    }
    /// Name des höchsten Dachs unmittelbar unter der freien Traufe.
    fn darunter(&self, t: &Teilflaeche) -> Option<String> {
        let p = t.stelle() + t.fliessrichtung * 0.05;
        self.teilflaechen
            .iter()
            .filter(|u| u.dach != t.dach && u.enthaelt(p) && u.hoehe(p) < t.traufhoehe)
            .max_by(|a, b| a.hoehe(p).total_cmp(&b.hoehe(p)))
            .map(Teilflaeche::name)
    }

    /// Bezüge der Angaben auf das Dachmodell.
    fn angaben_pruefen(&mut self, b: &Book) {
        let e = &b.regenwasser;
        for r in &e.rinnen {
            for t in &r.traufen {
                if !self
                    .teilflaechen
                    .iter()
                    .any(|f| f.dach == r.dach && f.traufe == *t)
                {
                    let text = format!(
                        "{} · {} gibt es im Dachmodell nicht mehr",
                        r.name,
                        traufname(*t)
                    );
                    self.hinweis(&r.dach, None, 0., text);
                }
            }
            for a in &r.ablaeufe {
                if !self.ablaeufe.iter().any(|s| s.id == *a && s.dach == r.dach) {
                    let text = format!("{} · Ein Ablauf der Rinne fehlt im Dachmodell", r.name);
                    self.hinweis(&r.dach, None, 0., text);
                }
            }
        }
        for d in daecher(b) {
            if !d.gauben.is_empty() {
                let text = format!(
                    "{} · Gauben zählen im Grundriss zur Dachfläche, in der sie liegen",
                    d.name
                );
                self.hinweis(&d.id, None, 0., text);
            }
            if let Some(w) = e.beiwerte.get(&d.id) {
                if w.typ != d.typ {
                    let text = format!(
                        "{} · Der Abflussbeiwert gilt für einen anderen Dachtyp",
                        d.name
                    );
                    self.hinweis(&d.id, None, 0., text);
                }
            }
        }
        for f in &e.fallrohre {
            let ix: Vec<usize> = (0..self.ablaeufe.len())
                .filter(|&i| f.ablaeufe.contains(&self.ablaeufe[i].id))
                .collect();
            if ix.len() < f.ablaeufe.len() {
                let text = format!("{} · Ein Ablauf fehlt im Dachmodell", f.name);
                self.hinweis("", None, 0., text);
            }
            self.fallrohre.push(ix);
        }
    }

    /// Fallrohre mit Auslauf auf ein Dach. Der Auslauf muss unter der
    /// tiefsten Traufe des Fallrohrs liegen. Damit geht es immer bergab und
    /// ein Kreis ist ausgeschlossen.
    fn weiterleiten(&mut self, e: &Entwaesserung, wege: &[Weg]) {
        let mut fehler = Vec::new();
        for (i, f) in e.fallrohre.iter().enumerate() {
            let Some(Ziel::Dach { dach, ort }) = &f.ziel else {
                continue;
            };
            let von = self.fallrohre[i]
                .iter()
                .filter_map(|&a| self.ablaeufe[a].hoehe)
                .reduce(f64::min);
            // Ohne angeschlossene Fläche fließt nichts.
            let Some(von) = von else { continue };
            let ziel = (0..self.teilflaechen.len()).find(|&k| {
                self.teilflaechen[k].dach == *dach && self.teilflaechen[k].enthaelt(*ort)
            });
            let Some(k) = ziel else {
                fehler.push((
                    i,
                    *ort,
                    "Der Auslauf trifft das gewählte Dach nicht".to_string(),
                ));
                continue;
            };
            let t = &self.teilflaechen[k];
            if t.hoehe(*ort) >= von {
                fehler.push((
                    i,
                    *ort,
                    format!("{} liegt am Auslauf nicht tiefer als die Traufe", t.name()),
                ));
                continue;
            }
            let ix = wege[k].ablaeufe();
            let orte = self.orte(ix);
            let ablauf = match &wege[k] {
                Weg::Rinne { .. } => t.ziel_rinne(&orte, *ort),
                Weg::Flach(_) => t.ziel_flach(&orte, *ort),
                Weg::Keiner(_) => None,
            };
            match ablauf {
                Some(a) => self.weiter.push(Weiterleitung {
                    fallrohr: i,
                    ablauf: ix[a],
                }),
                None => fehler.push((
                    i,
                    *ort,
                    format!("{} führt das Wasser am Auslauf nicht weiter", t.name()),
                )),
            }
        }
        for (i, ort, text) in fehler {
            let grund = self.am_fallrohr(i);
            let dach = match &e.fallrohre[i].ziel {
                Some(Ziel::Dach { dach, .. }) => dach.clone(),
                _ => String::new(),
            };
            self.luecke(
                &dach,
                ort,
                grund,
                format!("{} · {text}", e.fallrohre[i].name),
            );
        }
    }

    fn enden_pruefen(&mut self, e: &Entwaesserung) {
        for i in 0..self.ablaeufe.len() {
            let a = self.ablaeufe[i].clone();
            let grund = self.am_ablauf(i);
            if grund <= REST {
                self.hinweis(
                    &a.dach,
                    Some(a.ort),
                    0.,
                    format!("{} · Hier kommt kein Wasser an", a.name),
                );
            } else if !self.fallrohre.iter().any(|f| f.contains(&i)) {
                self.luecke(
                    &a.dach,
                    a.ort,
                    grund,
                    format!("{} · Der Ablauf hat kein Fallrohr", a.name),
                );
            }
        }
        for (i, f) in e.fallrohre.iter().enumerate() {
            let grund = self.am_fallrohr(i);
            if f.ziel.is_none() && grund > REST {
                let ort = self.fallrohre[i].first().map(|&a| self.ablaeufe[a].ort);
                self.hinweis(
                    "",
                    ort,
                    grund,
                    format!("{} · Die Einleitstelle ist noch offen", f.name),
                );
            }
        }
    }

    /// Übereinanderliegende Dächer zählen im Grundriss doppelt.
    fn ueberdeckung_melden(&mut self) {
        let mut paare: BTreeMap<(String, String), (f64, Pt, String)> = BTreeMap::new();
        for (i, a) in self.teilflaechen.iter().enumerate() {
            for b in self.teilflaechen[..i].iter().filter(|b| b.dach != a.dach) {
                let g = a.ueberdeckung(b);
                if g > 1e-3 {
                    let p = paare
                        .entry((b.dach.clone(), a.dach.clone()))
                        .or_insert_with(|| {
                            let text = format!("{} und {}", b.dachname, a.dachname);
                            (0., a.schwerpunkt, text)
                        });
                    p.0 += g;
                }
            }
        }
        for ((dach, _), (g, ort, namen)) in paare {
            let text = format!(
                "{namen} liegen übereinander. {} m² zählen im Regenfall doppelt",
                zahl(g, 2)
            );
            self.hinweis(&dach, Some(ort), g, text);
        }
    }

    /// Angeschlossene Grundfläche eines Ablaufs samt höherer Dächer.
    pub fn am_ablauf(&self, ablauf: usize) -> f64 {
        let eigen: f64 = self
            .anteile
            .iter()
            .filter(|x| x.ablauf == ablauf)
            .map(|x| x.grund)
            .sum();
        let oben: f64 = self
            .weiter
            .iter()
            .filter(|w| w.ablauf == ablauf)
            .map(|w| self.am_fallrohr(w.fallrohr))
            .sum();
        eigen + oben
    }
    pub fn am_fallrohr(&self, fallrohr: usize) -> f64 {
        self.fallrohre[fallrohr]
            .iter()
            .map(|&a| self.am_ablauf(a))
            .sum()
    }
    /// Grundfläche aller Dächer.
    pub fn grund(&self) -> f64 {
        self.teilflaechen.iter().map(|t| t.grund).sum()
    }
}
