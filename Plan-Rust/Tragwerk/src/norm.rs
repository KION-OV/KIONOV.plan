//! EN 1990, erste Generation. Parameter bleiben an den konkreten Fachstand gebunden.
use crate::system::{Kombination, System, R};
use eframe::egui::{DragValue, Ui};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Ansatz {
    pub country: String,
    pub region: String,
    pub basis: String,
    pub geltung: String,
    pub generation: u8,
    pub probe: bool,
    pub paar: bool,
    pub equ: bool,
    pub aktionen: BTreeMap<String, Aktion>,
}
#[derive(Default, Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum Art {
    #[default]
    Offen,
    G,
    Q,
    Ad,
}
#[derive(Default, Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum Muster {
    #[default]
    Zusammen,
    Alternativ,
    Unabhaengig,
}
#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Aktion {
    pub art: Art,
    pub kategorie: String,
    pub quelle: String,
    pub gruppe: String,
    pub muster: Muster,
    pub ausschluss: BTreeSet<String>,
    pub gamma: [f64; 2],
    pub equ: [f64; 2],
    pub psi: Option<[f64; 3]>,
    pub alpha: f64,
    pub xi: f64,
    pub unfall: Option<bool>,
    /// Nutzlast nach EN 1991-1-1. Alle so gekennzeichneten Einwirkungen führen
    /// gemeinsam, siehe EN 1991-1-1, 3.3.1(2)P. Der Eintrag fehlt in älteren
    /// Entwürfen und lässt deren Prüfsummen unverändert.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub nutzlast: bool,
}
#[derive(Debug, Clone, Serialize)]
pub struct Fall {
    pub case: String,
    pub kind: &'static str,
    pub leading: Option<String>,
    pub factors: BTreeMap<String, f64>,
    #[serde(skip)]
    pub formel: &'static str,
}
impl Fall {
    pub fn text(&self) -> String {
        format!(
            "{} · {} · führt {} · {}",
            self.case,
            self.formel,
            self.leading.as_deref().unwrap_or("–"),
            self.factors
                .iter()
                .map(|(k, f)| format!("{f} × {k}"))
                .collect::<Vec<_>>()
                .join(" + ")
        )
    }
    pub fn kombi(&self) -> Kombination {
        Kombination {
            name: self.case.clone(),
            faktoren: self.factors.clone(),
        }
    }
}
impl crate::fem::Netz {
    pub fn familie(&self, i: usize) -> &'static str {
        self.design
            .iter()
            .find(|f| f.case == self.faelle[i])
            .map_or(
                if self.basisanzahl > 0 && i >= self.basisanzahl {
                    "Freie Kombinationen"
                } else {
                    "Freie Fälle"
                },
                |f| f.kind,
            )
    }
}
/// Grenze für Stellungen je Einwirkung und ihre Verknüpfung.
const LIMIT: usize = 512;
/// Bis hierhin wird über der Fallgrenze weitergezählt, nur für die Meldung.
const ZAEHLEN: usize = 8192;
type Stellung = Vec<String>;
struct Gruppe<'a> {
    a: &'a Aktion,
    namen: Vec<String>,
}
impl Ansatz {
    pub fn bilden(&self, s: &System) -> R<Vec<Fall>> {
        let de = self.country == "DE";
        if (!de && self.country != "AT") || self.generation != 1 || (de && self.paar) {
            return Err(
                "DE oder AT und Generation 1 wählen. Für DE ist hier nur 6.10 verfügbar.".into(),
            );
        }
        if !regionen(&self.country).contains(&self.region.as_str())
            || self.geltung.trim().is_empty()
            || !self.basis.contains(if de {
                "DIN EN 1990:2010-12"
            } else {
                "ÖNORM EN 1990:2013-03-15"
            })
            || !self.basis.contains(if de {
                "DIN EN 1990/NA:2010-12"
            } else {
                "ÖNORM B 1990-1:2013-01-01"
            })
            || !self.basis.contains(if de { "DIN" } else { "ÖNORM" })
            || self.basis.contains(if de { "ÖNORM" } else { "DIN" })
            || self.basis.contains("1990:2023")
        {
            return Err("Bundesland, passende EN 1990 mit nationaler Ausgabe und Geltungsgrundlage angeben.".into());
        }
        let namen = s.faelle();
        if namen.is_empty() || namen.len() > 64 || self.aktionen.keys().ne(namen.iter()) {
            return Err(
                "1 bis 64 Basisfälle erforderlich. Zuordnung mit Lastfällen abgleichen.".into(),
            );
        }
        let mut gruppen: BTreeMap<(bool, String), Gruppe> = BTreeMap::new();
        for (k, a) in &self.aktionen {
            crate::einwirkung::pruefen(k, &self.country, &self.region, &self.basis, a)?;
            if k.trim() != k
                || k.is_empty()
                || a.art == Art::Offen
                || a.kategorie.trim().is_empty()
                || a.quelle.trim().is_empty()
            {
                return Err(format!(
                    "{k} · Art, Kategorie und Fundstellen der Lasten und Faktoren ergänzen"
                ));
            }
            let g = a.art == Art::G;
            if !g
                && s.lasten
                    .iter()
                    .any(|l| &l.fall == k && (l.eigengewicht || l.manuelles_gewicht))
            {
                return Err(format!("{k} · Eigengewicht gehört zu G"));
            }
            if g && (a.muster != Muster::Zusammen || !a.ausschluss.is_empty())
                || a.ausschluss
                    .iter()
                    .any(|n| n == k || self.aktionen.get(n).is_none_or(|b| b.art == Art::G))
            {
                return Err(format!("{k} · unzulässiger Ausschluss oder G-Stellung"));
            }
            if a.art != Art::Ad {
                for gamma in [Some(a.gamma), self.equ.then_some(a.equ)]
                    .into_iter()
                    .flatten()
                {
                    if !gamma.iter().all(|v| v.is_finite())
                        || gamma[0] < 0.
                        || gamma[1] <= 0.
                        || gamma[1] < gamma[0]
                        || (!g && gamma[0] != 0.)
                    {
                        return Err(format!(
                            "{k} · γ günstig/ungünstig prüfen, günstige Q entfallen"
                        ));
                    }
                }
            }
            if a.nutzlast && a.art != Art::Q {
                return Err(format!("{k} · Nur veränderliche Lasten sind Nutzlasten"));
            }
            if g && self.paar && (!(0.0..=1.).contains(&a.xi) || a.xi == 0.) {
                return Err(format!("{k} · ξ für 6.10b fehlt"));
            }
            if a.art == Art::Q
                && (a.psi.is_none_or(|[x, y, z]| {
                    !(0.0..=1.).contains(&x) || !(0.0..=x).contains(&y) || !(0.0..=y).contains(&z)
                }) || !(0.0..=1.).contains(&a.alpha)
                    || a.alpha == 0.)
            {
                return Err(format!(
                    "{k} · 1 ≥ ψ0 ≥ ψ1 ≥ ψ2 ≥ 0 und 0 < α ≤ 1 erforderlich"
                ));
            }
            if a.art == Art::Ad && (a.unfall.is_none() || a.muster == Muster::Unabhaengig) {
                return Err(format!(
                    "{k} · Ad als einzelnes Ereignis und Begleitregel wählen"
                ));
            }
            let key = if a.gruppe.trim().is_empty() {
                (false, k.clone())
            } else {
                (true, a.gruppe.trim().to_owned())
            };
            let gr = gruppen.entry(key).or_insert(Gruppe { a, namen: vec![] });
            let b = gr.a;
            if (
                a.art, a.muster, a.gamma, a.psi, a.alpha, a.xi, a.equ, a.unfall, a.nutzlast,
            ) != (
                b.art, b.muster, b.gamma, b.psi, b.alpha, b.xi, b.equ, b.unfall, b.nutzlast,
            ) {
                return Err(format!(
                    "{k} · gemeinsame Aktion braucht identische Parameter und Stellungsart"
                ));
            }
            gr.namen.push(k.clone());
        }
        let mut permanent = vec![vec![]];
        let mut q: Vec<Vec<Stellung>> = vec![vec![]];
        let mut ad = vec![];
        for gr in gruppen.values() {
            if gr.a.art == Art::G {
                for v in &mut permanent {
                    v.push((gr.a, gr.namen.clone(), false));
                }
                if gr.a.gamma[0] != gr.a.gamma[1]
                    || self.equ && gr.a.equ[0] != gr.a.equ[1]
                    || self.paar
                {
                    let mut mehr = permanent.clone();
                    for v in &mut mehr {
                        v.last_mut().unwrap().2 = true;
                    }
                    permanent.extend(mehr);
                    if permanent.len() > LIMIT {
                        return Err("Zu viele unabhängige G-Gruppen".into());
                    }
                }
                continue;
            }
            let mut optionen: Vec<Stellung> = vec![];
            match gr.a.muster {
                Muster::Zusammen => optionen.push(gr.namen.clone()),
                Muster::Alternativ => optionen.extend(gr.namen.iter().map(|k| vec![k.clone()])),
                Muster::Unabhaengig => {
                    for n in &gr.namen {
                        let mut neu: Vec<Stellung> = optionen.clone();
                        for v in &mut neu {
                            v.push(n.clone())
                        }
                        optionen.push(vec![n.clone()]);
                        optionen.extend(neu);
                        optionen.retain(|v| self.vertraeglich(v, v));
                        if optionen.len() > LIMIT {
                            return Err("Zu viele unabhängige Stellungen".into());
                        }
                    }
                }
            }
            for v in &optionen {
                if !self.vertraeglich(v, v) {
                    return Err(format!("Ausschluss innerhalb der Aktion {:?}", v));
                }
            }
            if gr.a.art == Art::Ad {
                ad.extend(optionen);
                continue;
            }
            let mut neu = vec![];
            for alt in &q {
                for v in &optionen {
                    if alt.iter().all(|w: &Stellung| self.vertraeglich(v, w)) {
                        let mut x = alt.clone();
                        x.push(v.clone());
                        neu.push(x);
                        if neu.len() + q.len() > LIMIT {
                            return Err(
                                "Zu viele Q-Stellungen · Gruppen und Ausschlüsse prüfen".into()
                            );
                        }
                    }
                }
            }
            q.extend(neu);
        }
        let mut out = vec![];
        let mut gesehen = BTreeSet::new();
        let uebrige = namen.len() + s.kombinationen.len();
        // Über der Grenze wird gesperrt statt gekürzt. Bei 6.10 deckt keine
        // Kombination eine andere ab, siehe `keine_kombination_ist_abgedeckt`.
        // Wie viele Fälle möglich sind, hängt am Rechenverfahren.
        let grenze = s.fallgrenze();
        let mut anzahl = 0;
        'bilden: for stellung in &q {
            // Nutzlasten führen gemeinsam, jede begleitet mit ihrem eigenen ψ.
            // Quelle EN 1991-1-1, 3.3.1(2)P und für DE DIN EN 1990/NA, NDP zu
            // A.1.2.2, mehrkomponentige Einwirkungen.
            let nutzlast: Vec<bool> = stellung
                .iter()
                .map(|v| self.aktionen[&v[0]].nutzlast)
                .collect();
            let erste = nutzlast.iter().position(|n| *n);
            let mut regeln = vec![("SLS_QP", "6.16b", None, None)];
            for i in 0..stellung.len().max(1) {
                if nutzlast.get(i) == Some(&true) && erste != Some(i) {
                    continue;
                }
                let lead = (!stellung.is_empty()).then_some(i);
                if self.paar {
                    regeln.push(("ULS_STR", "6.10a", None, None));
                    regeln.push(("ULS_STR", "6.10b", lead, None));
                } else {
                    regeln.push(("ULS_STR", "6.10", lead, None));
                }
                if self.equ {
                    regeln.push(("ULS_EQU", "6.10", lead, None))
                }
                regeln.push(("SLS_CHAR", "6.14b", lead, None));
                regeln.push(("SLS_FREQ", "6.15b", lead, None));
                for event in &ad {
                    if stellung.iter().all(|w| self.vertraeglich(event, w)) {
                        let freq = self.aktionen[&event[0]].unfall.unwrap();
                        if freq || i == 0 {
                            regeln.push((
                                "ULS_ACC",
                                "6.11b",
                                if freq { lead } else { None },
                                Some(event),
                            ))
                        }
                    }
                }
            }
            for (kind, formel, lead, event) in regeln {
                let fuehrt = |i: usize| {
                    lead == Some(i) || nutzlast[i] && lead.is_some_and(|l: usize| nutzlast[l])
                };
                let str_ = kind == "ULS_STR";
                let equ = kind == "ULS_EQU";
                for gs in permanent
                    .iter()
                    .take(if str_ || equ { permanent.len() } else { 1 })
                {
                    let mut factors = BTreeMap::new();
                    for (a, gruppe, oben) in gs {
                        let f = if equ {
                            a.equ[*oben as usize]
                        } else if str_ {
                            a.gamma[*oben as usize]
                                * if *oben && formel == "6.10b" { a.xi } else { 1. }
                        } else {
                            1.
                        };
                        for k in gruppe {
                            factors.insert(k.clone(), f);
                        }
                    }
                    if let Some(event) = event {
                        for k in event {
                            factors.insert(k.clone(), 1.);
                        }
                    }
                    for (i, gruppe) in stellung.iter().enumerate() {
                        let a = &self.aktionen[&gruppe[0]];
                        let [p0, p1, p2] = a.psi.unwrap();
                        let first = fuehrt(i);
                        let rep = match kind {
                            "SLS_FREQ" | "ULS_ACC" => {
                                if first {
                                    p1
                                } else {
                                    p2
                                }
                            }
                            "SLS_QP" => p2,
                            _ => {
                                if first {
                                    a.alpha
                                } else {
                                    p0
                                }
                            }
                        };
                        let f = rep
                            * if str_ {
                                a.gamma[1]
                            } else if equ {
                                a.equ[1]
                            } else {
                                1.
                            };
                        for k in gruppe {
                            if f != 0. {
                                factors.insert(k.clone(), f);
                            }
                        }
                    }
                    if factors.values().all(|v| *v == 0.) {
                        continue;
                    }
                    if !factors.values().all(|v| v.is_finite()) {
                        return Err("Nicht endlicher Multiplikator".into());
                    }
                    // Benannt wird die erste wirksame führende Last. Ohne eine
                    // solche, etwa bei ψ1 = 0, entfällt die Regel.
                    let leading = stellung
                        .iter()
                        .enumerate()
                        .filter(|(i, _)| fuehrt(*i))
                        .flat_map(|(_, v)| v)
                        .find(|k| factors.contains_key(*k))
                        .cloned();
                    if lead.is_some() && leading.is_none() {
                        continue;
                    }
                    if !gesehen.insert((
                        kind,
                        formel,
                        leading.clone(),
                        crate::system::hash(&factors),
                    )) {
                        continue;
                    }
                    anzahl += 1;
                    if anzahl >= ZAEHLEN {
                        break 'bilden;
                    }
                    if anzahl + uebrige > grenze {
                        continue;
                    }
                    out.push(Fall {
                        case: format!("{kind}-{:03}", out.len() + 1),
                        kind,
                        leading,
                        factors,
                        formel,
                    });
                }
            }
        }
        if anzahl + uebrige > grenze {
            let mehr = if anzahl >= ZAEHLEN { "mindestens " } else { "" };
            let grund = if grenze == crate::fem::DIREKT {
                " Kontakt, Ausfall und Theorie II. Ordnung lassen keine Überlagerung zu, jeder Fall wird einzeln gerechnet."
            } else {
                ""
            };
            return Err(format!(
                "Über {grenze} Fälle · keine Teilrechnung. Nötig sind {mehr}{} Rechenfälle aus {anzahl} Kombinationen und {uebrige} weiteren Fällen.{grund} Es wird keine Kombination weggelassen. Gruppen und Ausschlüsse prüfen.",
                anzahl + uebrige
            ));
        }
        if !out.iter().any(|f| f.kind == "ULS_STR") {
            return Err("Keine reguläre STR-Kombination".into());
        }
        if let Some(b) = &s.ersatzbeben {
            out.extend(b.faelle(s, self)?);
            if out.len()
                + namen.len()
                + s.kombinationen.len()
                + crate::erdbeben::ersatz::FAELLE.len()
                > grenze
            {
                return Err(format!(
                    "Mit Erdbeben mehr als {grenze} Fälle. Unabhängige Stellungen prüfen."
                ));
            }
        }
        Ok(out)
    }
    fn vertraeglich(&self, a: &[String], b: &[String]) -> bool {
        a.iter().all(|i| {
            b.iter().all(|j| {
                !self.aktionen[i].ausschluss.contains(j) && !self.aktionen[j].ausschluss.contains(i)
            })
        })
    }
}

pub fn regionen(land: &str) -> &'static [&'static str] {
    match land {
        "DE" => &[
            "Baden-Württemberg",
            "Bayern",
            "Berlin",
            "Brandenburg",
            "Bremen",
            "Hamburg",
            "Hessen",
            "Mecklenburg-Vorpommern",
            "Niedersachsen",
            "Nordrhein-Westfalen",
            "Rheinland-Pfalz",
            "Saarland",
            "Sachsen",
            "Sachsen-Anhalt",
            "Schleswig-Holstein",
            "Thüringen",
        ],
        "AT" => &[
            "Burgenland",
            "Kärnten",
            "Niederösterreich",
            "Oberösterreich",
            "Salzburg",
            "Steiermark",
            "Tirol",
            "Vorarlberg",
            "Wien",
        ],
        _ => &[],
    }
}
fn feld(ui: &mut Ui, name: &str, v: &mut String) {
    ui.label(name);
    ui.add(eframe::egui::TextEdit::singleline(v).desired_width(ui.available_width()));
}
fn zahl(ui: &mut Ui, name: &str, v: &mut f64) {
    ui.label(name);
    ui.add(DragValue::new(v).speed(0.01).max_decimals(6));
}
pub fn eingabe(ui: &mut Ui, s: &mut System) {
    ui.separator();
    ui.strong("Hochbau · EN 1990 · Generation 1");
    if s.norm.is_none() {
        if ui
            .button("Einwirkungen zuordnen und Fälle bilden")
            .clicked()
        {
            s.norm = Some(Ansatz {
                generation: 1,
                aktionen: s
                    .faelle()
                    .into_iter()
                    .map(|k| (k, Aktion::default()))
                    .collect(),
                ..Default::default()
            });
        }
        return;
    }
    let namen = s.faelle();
    let a = s.norm.as_mut().unwrap();
    ui.label("Freie Kombinationen bleiben eigene Rechenfälle ohne Einstufung. Nationale Werte und Geltung projektbezogen prüfen.");
    ui.checkbox(&mut a.probe, "Synthetischer Prüfstand");
    ui.horizontal_wrapped(|ui| {
        for land in ["DE", "AT"] {
            if ui.selectable_label(a.country == land, land).clicked() && a.country != land {
                a.country = land.into();
                a.region.clear();
                a.basis.clear();
                a.geltung.clear();
                a.paar = false;
                for v in a.aktionen.values_mut() {
                    v.quelle.clear();
                }
            }
        }
        eframe::egui::ComboBox::from_id_salt("Land")
            .selected_text(if a.region.is_empty() {
                "Bundesland"
            } else {
                &a.region
            })
            .show_ui(ui, |ui| {
                for &name in regionen(&a.country) {
                    ui.selectable_value(&mut a.region, name.into(), name);
                }
            });
    });
    ui.label(if a.country == "DE" {
        "Format DIN EN 1990:2010-12 + DIN EN 1990/NA:2010-12 + Änderungen"
    } else {
        "Format ÖNORM EN 1990:2013-03-15 + ÖNORM B 1990-1:2013-01-01 + Änderungen"
    });
    feld(
        ui,
        "EN 1990 und nationaler Anhang mit Ausgabedaten",
        &mut a.basis,
    );
    feld(
        ui,
        "Geltung · Stichtag, Landesvorschrift, Situation und Abweichungen",
        &mut a.geltung,
    );
    if a.country == "AT" {
        ui.checkbox(
            &mut a.paar,
            "STR nach 6.10a und b mit ξ statt 6.10 · Beleg erforderlich",
        );
    }
    ui.checkbox(&mut a.equ, "Zusätzlich EQU nach 6.10 mit eigenen Faktoren");
    if a.aktionen.keys().ne(namen.iter()) {
        ui.label(
            "Geänderte Lastfälle · entfallene Zuordnungen werden entfernt, neue bleiben offen.",
        );
        if ui.button("Lastfälle abgleichen").clicked() {
            a.aktionen.retain(|n, _| namen.contains(n));
            for n in &namen {
                a.aktionen.entry(n.clone()).or_default();
            }
            for v in a.aktionen.values_mut() {
                v.ausschluss.retain(|n| namen.contains(n));
            }
        }
    }
    ui.label("Gleicher Gruppenname koppelt Fälle zu einer Einwirkung. Leer bedeutet unabhängig. Innerhalb der Gruppe gilt ein gemeinsamer Leitstatus. α wirkt nur auf unverminderte führende Q in STR, EQU und charakteristischem GZG. Ohne Reduktion 1 eingeben.");
    for (n, v) in &mut a.aktionen {
        ui.push_id(n, |ui| {
            eframe::egui::CollapsingHeader::new(format!("{n} · {:?} · {}", v.art, v.kategorie))
                .id_salt("Aktion")
                .show(ui, |ui| {
                    crate::einwirkung::zeigen(ui, n, &a.country, &a.region, &a.basis, v);
                    ui.horizontal_wrapped(|ui| {
                        for (typ, name) in [
                            (Art::G, "G ständig"),
                            (Art::Q, "Q veränderlich"),
                            (Art::Ad, "Ad außergewöhnlich"),
                        ] {
                            if ui.selectable_label(v.art == typ, name).clicked() && v.art != typ {
                                *v = Aktion {
                                    art: typ,
                                    gamma: [if typ == Art::G { -1. } else { 0. }, 0.],
                                    equ: [if typ == Art::G { -1. } else { 0. }, 0.],
                                    ..Default::default()
                                };
                            }
                        }
                    });
                    feld(
                        ui,
                        "EN 1991 · Teil und Kategorie, z. B. Nutzung, Schnee oder Wind",
                        &mut v.kategorie,
                    );
                    feld(
                        ui,
                        "Fundstellen mit Abschnitt für Lastwert, Faktoren und Abweichungen",
                        &mut v.quelle,
                    );
                    feld(ui, "Gruppe", &mut v.gruppe);
                    if v.art == Art::Q {
                        ui.checkbox(
                            &mut v.nutzlast,
                            "Nutzlast · führt gemeinsam mit allen anderen Nutzlasten",
                        );
                    }
                    if v.art != Art::G {
                        ui.horizontal_wrapped(|ui| {
                            ui.selectable_value(&mut v.muster, Muster::Zusammen, "Zusammen");
                            ui.selectable_value(&mut v.muster, Muster::Alternativ, "Alternativ");
                            if v.art == Art::Q {
                                ui.selectable_value(
                                    &mut v.muster,
                                    Muster::Unabhaengig,
                                    "Felder unabhängig",
                                );
                            }
                        });
                        ui.horizontal_wrapped(|ui| {
                            ui.label("Schließt aus");
                            for k in namen.iter().filter(|k| *k != n) {
                                if ui.selectable_label(v.ausschluss.contains(k), k).clicked()
                                    && !v.ausschluss.remove(k)
                                {
                                    v.ausschluss.insert(k.clone());
                                }
                            }
                        });
                    }
                    if v.art == Art::Ad {
                        ui.horizontal_wrapped(|ui| {
                            ui.label("6.11b · führende Q");
                            ui.selectable_value(&mut v.unfall, Some(true), "ψ1");
                            ui.selectable_value(&mut v.unfall, Some(false), "Alle ψ2");
                        });
                    } else {
                        for (titel, paar) in [("STR", &mut v.gamma), ("EQU", &mut v.equ)] {
                            if titel == "EQU" && !a.equ {
                                continue;
                            }
                            ui.horizontal_wrapped(|ui| {
                                ui.strong(titel);
                                if v.art == Art::G {
                                    zahl(ui, "γ günstig", &mut paar[0]);
                                }
                                zahl(ui, "γ ungünstig", &mut paar[1]);
                            });
                        }
                        if v.art == Art::G && a.paar {
                            ui.horizontal(|ui| zahl(ui, "ξ", &mut v.xi));
                        }
                        if v.art == Art::Q {
                            ui.horizontal_wrapped(|ui| {
                                zahl(ui, "α", &mut v.alpha);
                                if let Some(p) = &mut v.psi {
                                    for (i, x) in p.iter_mut().enumerate() {
                                        zahl(ui, &format!("ψ{i}"), x);
                                    }
                                } else if ui.button("ψ-Werte eintragen").clicked() {
                                    v.psi = Some([-1.; 3]);
                                }
                            });
                        }
                    }
                });
        });
    }
    match s.norm.as_ref().unwrap().bilden(s) {
        Ok(faelle) => {
            ui.collapsing(format!("{} Kombinationen prüfen", faelle.len()), |ui| {
                for f in faelle {
                    ui.label(f.text());
                }
            });
        }
        Err(e) => {
            ui.colored_label(crate::design::WARNUNG, e);
        }
    }
    ui.collapsing("Zuordnung entfernen", |ui| {
        if ui
            .button("Alle Normparameter entfernen und frei rechnen")
            .clicked()
        {
            s.norm = None;
        }
    });
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    #[test]
    fn stellungen() {
        let mut s = System::default();
        let mut a = Ansatz {
            country: "DE".into(),
            region: "Bayern".into(),
            generation: 1,
            basis: "DIN EN 1990:2010-12 + DIN EN 1990/NA:2010-12".into(),
            geltung: "Test".into(),
            ..Default::default()
        };
        for n in ["F1", "F2", "W+", "W-", "Ad"] {
            s.lasten.push(crate::system::Last {
                fall: n.into(),
                ..Default::default()
            });
            let mut v = Aktion {
                art: Art::Q,
                quelle: "Test".into(),
                kategorie: "Test".into(),
                gamma: [0., 1.5],
                alpha: 1.,
                psi: Some([0.6, 0.5, 0.3]),
                ..Default::default()
            };
            if n.starts_with('F') {
                v.gruppe = "Nutzung".into();
                v.muster = Muster::Unabhaengig;
            } else if n == "Ad" {
                v.art = Art::Ad;
                v.unfall = Some(true);
                v.ausschluss.insert("W-".into());
            } else {
                v.gruppe = "Wind".into();
                v.muster = Muster::Alternativ;
            }
            a.aktionen.insert(n.into(), v);
        }
        let f = a.bilden(&s).unwrap();
        s.norm = Some(a);
        let ctx = eframe::egui::Context::default();
        crate::design::style(&ctx);
        for (w, h) in [(720., 620.), (1280., 720.), (1440., 900.)] {
            use eframe::egui::*;
            let _ = ctx.run(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(w, h))),
                    ..Default::default()
                },
                |ctx| {
                    CentralPanel::default().show(ctx, |ui| {
                        super::eingabe(ui, &mut s);
                    });
                },
            );
        }
        assert_eq!(s.norm.as_ref().unwrap().bilden(&s).unwrap().len(), f.len());
        assert!(f.iter().all(|c| !c.factors.contains_key("W-")
            || !c.factors.contains_key("W+") && !c.factors.contains_key("Ad")));
        assert!(f.iter().any(|c| c.kind == "ULS_STR"
            && c.factors.get("F1") == Some(&1.5)
            && c.factors.get("F2") == Some(&1.5)
            && (c.factors.get("W+").copied().unwrap_or_default() - 0.9).abs() < 1e-8));
        assert!(f.iter().any(|c| c.kind == "ULS_ACC"
            && c.factors.get("F2") == Some(&0.5)
            && !c.factors.contains_key("F1")
            && c.factors.get("W+") == Some(&0.3)));
    }
    /// Hochbau nach 6.10 mit G, Nutzlasten, Schnee und alternativen Windfällen.
    /// Die Beiwerte sind Prüfannahmen.
    pub(crate) fn haus(nutzung: &[[f64; 3]], wind: usize) -> (System, Ansatz) {
        let mut s = System::default();
        let mut a = Ansatz {
            country: "DE".into(),
            region: "Bayern".into(),
            generation: 1,
            basis: "DIN EN 1990:2010-12 + DIN EN 1990/NA:2010-12".into(),
            geltung: "Test".into(),
            ..Default::default()
        };
        let mut neu = |fall: String, art, gamma, psi, gruppe: &str| {
            s.lasten.push(crate::system::Last {
                fall: fall.clone(),
                ..Default::default()
            });
            let muster = if gruppe.is_empty() {
                Muster::Zusammen
            } else {
                Muster::Alternativ
            };
            a.aktionen.insert(
                fall,
                Aktion {
                    art,
                    gamma,
                    psi,
                    muster,
                    gruppe: gruppe.into(),
                    alpha: 1.,
                    quelle: "Test".into(),
                    kategorie: "Test".into(),
                    ..Default::default()
                },
            );
        };
        neu("G".into(), Art::G, [1., 1.35], None, "");
        for (i, psi) in nutzung.iter().enumerate() {
            neu(format!("Q{i}"), Art::Q, [0., 1.5], Some(*psi), "");
        }
        neu("S".into(), Art::Q, [0., 1.5], Some([0.5, 0.2, 0.]), "");
        for i in 0..wind {
            neu(
                format!("W{i:02}"),
                Art::Q,
                [0., 1.5],
                Some([0.6, 0.2, 0.]),
                "Wind",
            );
        }
        (s, a)
    }
    /// Eine Kombination darf nur entfallen, wenn ihre Beiwerte in der konvexen
    /// Hülle der übrigen Kombinationen derselben Art liegen. Hier hat jede ein
    /// lineares Schnittgrößenbild, dessen Maximum allein bei ihr liegt. Damit
    /// liegt keine in der Hülle der anderen.
    #[test]
    fn keine_kombination_ist_abgedeckt() {
        let (s, a) = haus(&[[0.7, 0.5, 0.3]], 2);
        let f = a.bilden(&s).unwrap();
        // STR 2 · 21, CHAR 21, FREQ 8, QP 2.
        let zahl = |k: &str| f.iter().filter(|x| x.kind == k).count();
        assert_eq!(
            ["ULS_STR", "SLS_CHAR", "SLS_FREQ", "SLS_QP"].map(zahl),
            [42, 21, 8, 2]
        );
        assert_eq!(f.len(), 73);
        for x in &f {
            let zeuge = [1e-3, -1e-3].into_iter().any(|g| {
                // Schnittgröße je Basisfall für Beiwert 1.
                let einheit = |k: &str| {
                    if k == "G" {
                        g
                    } else if x.leading.as_deref() == Some(k) {
                        100.
                    } else if x.factors.contains_key(k) {
                        1.
                    } else {
                        -200.
                    }
                };
                let wert = |y: &Fall| y.factors.iter().map(|(k, b)| einheit(k) * b).sum::<f64>();
                f.iter()
                    .filter(|y| y.kind == x.kind && y.case != x.case)
                    .all(|y| wert(y) < wert(x) - 1e-9)
            });
            assert!(zeuge, "{} ist abgedeckt", x.text());
        }
    }
    /// Als Nutzlast gekennzeichnete Einwirkungen führen gemeinsam.
    #[test]
    fn nutzlasten_fuehren_gemeinsam() {
        let psi = [[0.7, 0.5, 0.3], [0.7, 0.7, 0.6]];
        let (s, getrennt) = haus(&psi, 2);
        let kennzeichnen = |a: &Ansatz| {
            let mut a = a.clone();
            for (k, v) in &mut a.aktionen {
                v.nutzlast = k.starts_with('Q');
            }
            a
        };
        let f = kennzeichnen(&getrennt).bilden(&s).unwrap();
        let alt = getrennt.bilden(&s).unwrap();
        assert_eq!((alt.len(), f.len()), (180, 161));
        let hat = |f: &[Fall], kind: &str, soll: &BTreeMap<String, f64>| {
            f.iter().any(|x| {
                x.kind == kind
                    && x.factors.keys().eq(soll.keys())
                    && x.factors
                        .values()
                        .zip(soll.values())
                        .all(|(a, b)| (a - b).abs() < 1e-9)
            })
        };
        let faktoren = |v: &[(&str, f64)]| -> BTreeMap<String, f64> {
            v.iter().map(|(k, x)| (k.to_string(), *x)).collect()
        };
        // Führend beide mit 1,5, begleitend jede mit ihrem eigenen ψ.
        let beide = faktoren(&[
            ("G", 1.35),
            ("Q0", 1.5),
            ("Q1", 1.5),
            ("S", 0.75),
            ("W00", 0.9),
        ]);
        assert!(hat(&f, "ULS_STR", &beide) && !hat(&alt, "ULS_STR", &beide));
        assert!(hat(
            &f,
            "ULS_STR",
            &faktoren(&[
                ("G", 1.35),
                ("Q0", 1.05),
                ("Q1", 1.05),
                ("S", 0.75),
                ("W00", 1.5)
            ])
        ));
        let haeufig = [("G", 1.), ("Q0", 0.5), ("Q1", 0.7)];
        assert!(hat(&f, "SLS_FREQ", &faktoren(&haeufig)));
        let wind = [("G", 1.), ("Q0", 0.3), ("Q1", 0.6), ("W01", 0.2)];
        assert!(hat(&f, "SLS_FREQ", &faktoren(&wind)));
        // Jede frühere Kombination liegt zwischen zweien der neuen, einmal mit
        // voller und einmal ohne die zweite Nutzlast.
        for x in &alt {
            if hat(&f, x.kind, &x.factors) {
                continue;
            }
            let zweite = ["Q0", "Q1"]
                .into_iter()
                .find(|k| x.leading.as_deref() != Some(*k))
                .unwrap();
            let voll = match x.kind {
                "ULS_STR" => 1.5,
                "SLS_CHAR" => 1.,
                _ => psi[(zweite == "Q1") as usize][1],
            };
            let (mut mit, mut ohne) = (x.factors.clone(), x.factors.clone());
            let w = mit.insert(zweite.into(), voll).unwrap();
            ohne.remove(zweite);
            assert!(
                (0.0..=voll).contains(&w) && hat(&f, x.kind, &mit) && hat(&f, x.kind, &ohne),
                "{} fehlt",
                x.text()
            );
        }
        // Mit ψ = 0 wie bei der Wartung wirkt eine Nutzlast nur führend. Als
        // führend benannt ist immer eine Last, die im Fall auch wirkt.
        let (s, a) = haus(&[[0.; 3], psi[0]], 1);
        let f = kennzeichnen(&a).bilden(&s).unwrap();
        let beide = faktoren(&[("G", 1.), ("Q0", 1.5), ("Q1", 1.5)]);
        assert!(hat(&f, "ULS_STR", &beide));
        assert!(f.iter().all(|x| {
            let q0 = x.factors.get("Q0").copied().unwrap_or_default();
            let voll = if x.kind == "ULS_STR" { 1.5 } else { 1. };
            (q0 == 0. || q0 == voll) && x.leading.iter().all(|k| x.factors.contains_key(k))
        }));
        // Ohne Kennzeichnung bleibt die Prüfsumme bestehender Entwürfe gleich.
        let text = serde_json::to_string(&getrennt).unwrap();
        assert!(!text.contains("nutzlast"));
        let mut a = getrennt;
        a.aktionen.get_mut("G").unwrap().nutzlast = true;
        assert!(a.bilden(&haus(&psi, 2).0).is_err());
    }
    #[test]
    fn grenze_nennt_die_volle_fallzahl() {
        let wohnen = [0.7, 0.5, 0.3];
        let (s, a) = haus(&[wohnen], 16);
        assert_eq!(a.bilden(&s).unwrap().len() + s.faelle().len(), 456);
        // Linear sind 1.096 Fälle möglich, die Kombinationen werden überlagert.
        let (mut s, a) = haus(&[wohnen, [0.7, 0.7, 0.6]], 16);
        assert_eq!(a.bilden(&s).unwrap().len(), 1076);
        // Mit Lastschritten bleibt es bei 512, die Meldung nennt den Bedarf.
        s.iteration = Some(Default::default());
        let e = a.bilden(&s).unwrap_err();
        assert!(
            e.starts_with("Über 512 Fälle")
                && e.contains("1096 Rechenfälle aus 1076 Kombinationen und 20"),
            "{e}"
        );
        // Ein abhebendes Lager genügt auch ohne eingeschaltete Lastschritte.
        s.iteration = None;
        s.lager.push(crate::system::Lager {
            kontakt: Some([0, 0, 1]),
            ..Default::default()
        });
        assert!(a.bilden(&s).is_err());
    }
}
