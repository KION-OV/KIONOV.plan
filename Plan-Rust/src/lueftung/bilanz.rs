//! Lesbare Bilanz aus dem Rechenstand: Zeilen je Raum, Weg und Geschoss sowie
//! Befunde mit Ort. Hier wird nichts gerechnet. Ohne gültiges Ergebnis bleibt
//! die Zeile offen und nennt den Grund.
use super::aufbau::{aufbau, geschossschritt, raumschritt, wegname};
use super::grundlage::Modell;
use super::rechnen::{OFFEN, VERFAHREN};
use super::*;
use crate::rechnung::{Rechenstand, Zustand};
use std::collections::BTreeSet;

/// Luftmengen in m³/h. `None` heißt offen.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Mengen {
    pub zu: Option<f64>,
    pub ab: Option<f64>,
    pub ein: Option<f64>,
    pub aus: Option<f64>,
    pub saldo: Option<f64>,
}
impl Mengen {
    fn lesen(stand: &Rechenstand, schritt: &str) -> Self {
        let w = |n: &str| stand.wert(&format!("{schritt}.{n}"));
        Self {
            zu: w("zu"),
            ab: w("ab"),
            ein: w("ein"),
            aus: w("aus"),
            saldo: w("saldo"),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Ort {
    /// Raumschlüssel
    Raum(String),
    Weg(u32),
    /// Verbundene Räume
    Verbund(Vec<String>),
    Geschoss(usize),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Befundart {
    Offen,
    Unwucht,
    Hinweis,
}
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Befund {
    pub ort: Ort,
    pub art: Befundart,
    pub text: String,
}

/// Raum oder Geschoss.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Zeile {
    /// Raumschlüssel. Bei Geschossen leer.
    pub key: String,
    pub ix: Option<usize>,
    pub name: String,
    pub mengen: Mengen,
    /// Grund, wenn die Bilanz offen ist.
    pub offen: Option<String>,
    pub quellen: Vec<String>,
    /// Rechenschritt. Fehlt bei Räumen ohne Eingaben.
    pub schritt: Option<String>,
}
impl Zeile {
    pub fn status(&self) -> String {
        match (self.mengen.saldo, &self.offen) {
            (Some(s), _) if s.abs() > GENAU => format!("Unwucht {} m³/h", saldo(s)),
            (Some(_), _) => "ausgeglichen".into(),
            (None, Some(t)) => t.clone(),
            (None, None) => "keine Angaben".into(),
        }
    }
}
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Wegzeile {
    pub id: u32,
    pub titel: String,
    /// Raumschlüssel in eingetragener Richtung.
    pub enden: [String; 2],
    pub ebenen: [Option<usize>; 2],
    pub namen: [String; 2],
    /// Positiv in eingetragener Richtung.
    pub menge: Option<f64>,
    /// Quelle einer belegten Menge.
    pub quelle: Option<String>,
    pub offen: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Bilanz {
    pub raeume: Vec<Zeile>,
    pub wege: Vec<Wegzeile>,
    pub geschosse: Vec<Zeile>,
    pub befunde: Vec<Befund>,
}

/// Fehlermeldung eines Schritts und ob sie in ihm selbst entstanden ist.
/// Fehlt nur eine Vorstufe, zählt deren Meldung.
pub(super) fn meldung(stand: &Rechenstand, schritt: &str) -> Option<(String, bool)> {
    let Some(Zustand::Fehler { meldung: t }) = stand.zustand(schritt) else {
        return None;
    };
    let vor = t
        .strip_prefix("Vorstufe ")
        .and_then(|t| t.split_once(" ohne "))
        .map(|(s, _)| s);
    match vor.and_then(|s| meldung(stand, s)) {
        Some((t, _)) => Some((t, false)),
        None => Some((t.clone(), true)),
    }
}
pub(super) fn warnungen(stand: &Rechenstand, schritt: &str) -> Vec<String> {
    stand
        .ergebnisse
        .get(schritt)
        .and_then(|e| e.gueltig())
        .map(|l| l.warnungen.clone())
        .unwrap_or_default()
}

/// Kurznamen des Rechenstands durch Raum- und Wegnamen ersetzen.
pub(super) fn klartext(text: &str, namen: &BTreeMap<String, String>) -> String {
    let mut out = String::with_capacity(text.len());
    let mut wort = String::new();
    for c in text.chars() {
        if c.is_ascii_alphanumeric() {
            wort.push(c);
            continue;
        }
        out.push_str(namen.get(&wort).unwrap_or(&wort));
        wort.clear();
        out.push(c);
    }
    out.push_str(namen.get(&wort).unwrap_or(&wort));
    out
}

fn liste(namen: &[String]) -> String {
    const MAX: usize = 6;
    if namen.len() <= MAX {
        namen.join(", ")
    } else {
        let rest = namen.len() - MAX;
        format!("{} und {rest} weitere", namen[..MAX].join(", "))
    }
}
fn seite(v: f64) -> &'static str {
    if v > 0. {
        "Zuluft"
    } else {
        "Abluft"
    }
}

impl Bilanz {
    /// Rechnet geänderte Schritte neu und liest das Ergebnis.
    pub fn neu(m: &Modell, l: &Lueftung, stand: &mut Rechenstand) -> R<Self> {
        let a = aufbau(m, l);
        stand.uebernehme(a.modell)?;
        stand.rechne(VERFAHREN)?;
        let stand = &*stand;
        let mut namen: BTreeMap<String, String> = a
            .knoten
            .values()
            .map(|k| (k.kurz.clone(), k.name.clone()))
            .collect();
        namen.extend(l.wege.keys().map(|id| (wegname(*id), format!("Ü{id}"))));
        let klar = |t: &str| klartext(t, &namen);
        let grund = |s: &str| meldung(stand, s).map(|(t, _)| klar(&t));
        let mut b = Self::default();

        for (key, k) in &a.knoten {
            let schritt = raumschritt(&k.kurz);
            let e = l.raeume.get(key);
            let mut mengen = Mengen::lesen(stand, &schritt);
            // Eingaben bleiben sichtbar, auch wenn die Bilanz offen ist.
            let zu = e.and_then(|e| e.zuluft.as_ref()).map(|s| s.wert);
            let ab = e.and_then(|e| e.abluft.as_ref()).map(|s| s.wert);
            mengen.zu = mengen.zu.or(zu);
            mengen.ab = mengen.ab.or(ab);
            let quellen = e
                .into_iter()
                .flat_map(|e| [("Zuluft", &e.zuluft), ("Abluft", &e.abluft)])
                .filter_map(|(n, s)| s.as_ref().map(|s| format!("{n}: {}", s.stand())))
                .collect();
            b.raeume.push(Zeile {
                key: key.clone(),
                ix: k.ix,
                name: k.name.clone(),
                mengen,
                offen: if k.da {
                    grund(&schritt)
                } else {
                    Some("fehlt im Modell".into())
                },
                quellen,
                schritt: k.erfasst.then_some(schritt),
            });
        }
        b.raeume
            .sort_by(|x, y| (x.ix, &x.name, &x.key).cmp(&(y.ix, &y.name, &y.key)));

        for w in l.wege.values() {
            let feld = a.felder.iter().find(|f| f.wege.contains(&w.id));
            let passt = m.passt(w);
            let menge = match (&w.menge, feld) {
                (Some(s), _) => Some(s.wert),
                (None, Some(f)) => stand.wert(&format!("{}.{}", f.schritt, wegname(w.id))),
                (None, None) => None,
            };
            let enden = [w.von.clone(), w.nach.clone()];
            b.wege.push(Wegzeile {
                id: w.id,
                titel: w.titel(),
                ebenen: [a.knoten[&w.von].ix, a.knoten[&w.nach].ix],
                namen: [
                    a.knoten[&w.von].name.clone(),
                    a.knoten[&w.nach].name.clone(),
                ],
                enden,
                menge: if passt.is_ok() { menge } else { None },
                quelle: w.menge.as_ref().map(|s| s.stand()),
                offen: match passt {
                    Err(e) => Some(e),
                    Ok(()) => feld.and_then(|f| grund(&f.schritt)),
                },
            });
        }

        for (ix, g) in m.geschosse.iter().enumerate() {
            let schritt = geschossschritt(ix);
            if stand.zustand(&schritt).is_none() {
                continue;
            }
            b.geschosse.push(Zeile {
                key: String::new(),
                ix: Some(ix),
                name: g.name.clone(),
                mengen: Mengen::lesen(stand, &schritt),
                offen: grund(&schritt),
                quellen: vec![],
                schritt: Some(schritt),
            });
        }

        let mut befunde: Vec<Befund> = Vec::new();
        let mut befund = |ort: Ort, art: Befundart, text: String| {
            befunde.push(Befund { ort, art, text });
        };
        for g in &b.geschosse {
            let (Some(ix), Some(schritt)) = (g.ix, &g.schritt) else {
                continue;
            };
            let ort = Ort::Geschoss(ix);
            if let Some(s) = g.mengen.saldo.filter(|s| s.abs() > GENAU) {
                let text = format!(
                    "{} · Unwucht {} m³/h. {} überwiegt.",
                    g.name,
                    saldo(s),
                    seite(s)
                );
                befund(ort, Befundart::Unwucht, text);
            } else if let Some((t, true)) = meldung(stand, schritt) {
                // Unpassende Wege stehen unten am Weg selbst.
                if t.starts_with(OFFEN) {
                    befund(ort, Befundart::Offen, format!("{} · {}", g.name, klar(&t)));
                }
            }
        }
        for f in &a.felder {
            let orte: Vec<String> = f.raeume.iter().map(|k| a.knoten[k].name.clone()).collect();
            let ort = || Ort::Verbund(f.raeume.clone());
            let unwucht = f
                .bilanz
                .as_ref()
                .and_then(|s| stand.wert(&format!("{s}.unwucht")))
                .filter(|u| u.abs() > GENAU);
            if let Some(u) = unwucht {
                let text = format!(
                    "Verbund aus {} · {} überwiegt um {} m³/h. Überströmung innerhalb dieser Räume kann das nicht ausgleichen.",
                    liste(&orte),
                    seite(u),
                    zahl(u.abs())
                );
                befund(ort(), Befundart::Unwucht, text);
            } else if let Some((t, true)) = meldung(stand, &f.schritt) {
                // Hier bleibt nur noch die Ringströmung als eigener Grund.
                if t.starts_with("Ringströmung") {
                    let text = format!("{} · {}", liste(&orte), klar(&t));
                    befund(ort(), Befundart::Offen, text);
                }
            }
            // Strömung entgegen der eingetragenen Richtung.
            for t in warnungen(stand, &f.schritt) {
                befund(ort(), Befundart::Hinweis, klar(&t));
            }
        }
        for r in &a.ringe {
            for t in warnungen(stand, &r.schritt) {
                let ort = Ort::Verbund(r.raeume.clone());
                befund(ort, Befundart::Hinweis, klar(&t));
            }
        }
        for w in l.wege.values() {
            if let Err(e) = m.passt(w) {
                let text = format!("{} · {e}", w.titel());
                befund(Ort::Weg(w.id), Befundart::Offen, text);
            }
        }
        for z in &b.raeume {
            let ort = || Ort::Raum(z.key.clone());
            if !a.knoten[&z.key].da {
                let text = format!(
                    "{} · Raum fehlt im Modell. Eingaben zuordnen oder entfernen.",
                    z.name
                );
                befund(ort(), Befundart::Offen, text);
                continue;
            }
            if let Some(s) = z.mengen.saldo.filter(|s| s.abs() > GENAU) {
                let verbunden = l.wege.values().any(|w| w.von == z.key || w.nach == z.key);
                let text = format!(
                    "{} · Unwucht {} m³/h. {}",
                    z.name,
                    saldo(s),
                    if verbunden {
                        "Belegte Überströmmengen passen nicht zu Zu- und Abluft."
                    } else {
                        "Der Raum hat keinen Überströmweg."
                    }
                );
                befund(ort(), Befundart::Unwucht, text);
            }
            let Some(schritt) = &z.schritt else { continue };
            for t in warnungen(stand, schritt) {
                // Die Unwucht steht bereits oben mit ihrer Ursache.
                if !t.starts_with("Unwucht") {
                    let text = format!("{} · {}", z.name, klar(&t));
                    befund(ort(), Befundart::Hinweis, text);
                }
            }
        }
        b.befunde = befunde;
        Ok(b)
    }

    pub fn raum(&self, key: &str) -> Option<&Zeile> {
        self.raeume.iter().find(|z| z.key == key)
    }
    pub fn geschoss(&self, ix: usize) -> Option<&Zeile> {
        self.geschosse.iter().find(|z| z.ix == Some(ix))
    }
    /// Räume, an denen eine Unwucht liegt.
    pub fn unwuchtraeume(&self) -> BTreeSet<&str> {
        let mut out = BTreeSet::new();
        for b in self.befunde.iter().filter(|b| b.art == Befundart::Unwucht) {
            match &b.ort {
                Ort::Raum(k) => {
                    out.insert(k.as_str());
                }
                Ort::Verbund(v) => out.extend(v.iter().map(String::as_str)),
                Ort::Weg(_) | Ort::Geschoss(_) => {}
            }
        }
        out
    }

    /// Tabelle mit Tabulatoren für Tabellenkalkulationen.
    pub fn text(&self) -> String {
        let menge = |v: Option<f64>| v.map_or_else(|| "offen".to_string(), zahl);
        let sauber = |t: &str| t.replace(['\t', '\n', '\r'], " ");
        let mut out = String::from("Luftmengen in m³/h\n");
        out += "Bereich\tZuluft\tAbluft\tÜber ein\tÜber aus\tSaldo\tStatus\tQuellen\n";
        for z in self.raeume.iter().chain(&self.geschosse) {
            if z.schritt.is_none() {
                continue;
            }
            let m = &z.mengen;
            out += &format!(
                "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
                sauber(&z.name),
                menge(m.zu),
                menge(m.ab),
                menge(m.ein),
                menge(m.aus),
                m.saldo.map_or_else(|| "offen".to_string(), saldo),
                sauber(&z.status()),
                sauber(&z.quellen.join("; "))
            );
        }
        out += "\nÜberströmweg\tVon\tNach\tMenge\tStatus\tQuelle\n";
        for z in &self.wege {
            out += &format!(
                "{}\t{}\t{}\t{}\t{}\t{}\n",
                sauber(&z.titel),
                sauber(&z.namen[0]),
                sauber(&z.namen[1]),
                menge(z.menge),
                sauber(z.offen.as_deref().unwrap_or("bestimmt")),
                sauber(z.quelle.as_deref().unwrap_or("aus der Raumbilanz"))
            );
        }
        if !self.befunde.is_empty() {
            out += "\nBefunde\n";
            for b in &self.befunde {
                out += &format!("{}\n", sauber(&b.text));
            }
        }
        out += &format!("\n{HINWEIS}\n");
        out
    }
}
