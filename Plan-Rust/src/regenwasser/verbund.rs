//! REG-04 · Grundstücksentwässerung.
//!
//! Dieses Modul verbindet, was schon da ist: Fallrohre (REG-01), Anlagen im
//! Gelände mit Senken und Überläufen (LAND-11), Leitungen und Schächte
//! (LAND-10), Vordächer und Wintergärten (BIM-38) und Balkone (BIM-32). Jede
//! dieser Quellen läuft über ihre Leitung bis zu einem Ziel: Rückhaltung
//! (REG-02), Versickerung (REG-03) oder Anschluss.
//!
//! Gespeichert werden nur das Ziel am Ende einer Leitung und die
//! Abflussbeiwerte von Vorbauten und Balkonen, beides mit Quelle. Der Verlauf
//! folgt allein aus den Leitungen. Ihre Punkte stehen in Fließrichtung.
//!
//! | Schritt | Rechnung |
//! |---|---|
//! | `quelle/…` | abflusswirksame Fläche einer Quelle |
//! | `menge/…` | Abfluss und Volumen, mit Überlauf voller Senken |
//! | `strecke/…`, `fluss/…` | Summen aller Quellen einer Strecke |
//! | `ziel/…`, `zielmenge/…` | Summen je Ziel |
//!
//! Rohre werden nicht bemessen. Fließzeit und Rückstau kommen nicht vor. Was
//! fehlt, bleibt offen und steht in den Befunden.
use super::rechenstand::{meldung, regenspende};
use super::speicher::{self, basismodell, Anlage};
use super::*;
use crate::aussenleitungen::{laeufe, Anschluss, Sparte, Teil, Zustand};
use crate::balkon::{Kennung, Wasserweg};
use crate::detail::Book;
use crate::gelaende::erdarbeit::hanghaus::formen::wasser::verbund as gelaende;
use crate::kern::Doc;
use crate::rechnung::{Art, Ausgabe, Eingabe, Rechenmodell, Rechenstand, Verfahren, Werte};
use crate::trinkwasser::block::{merke, merke_mass, ordne, pflicht, rechne, vor, Meldung, Stufe};
use crate::vorbau::Traufart;

pub(super) mod beispiel;
mod bericht;
mod fachauftrag;
pub(super) use bericht::{bericht, senkentext, streckenname, titel, wegtext, werte};
pub(crate) use fachauftrag::FACHAUFTRAG;

const REGEL: (&str, &str) = (
    "KIONOV.plan Grundstücksentwässerung · Summen ohne Rohrbemessung und Fließzeit",
    "REG-04/1",
);
const QUELLE: (&str, u32) = ("Abflusswirksame Fläche einer Quelle", 1);
const MENGE: (&str, u32) = ("Abfluss und Volumen einer Quelle", 1);
const MENGE_GELAENDE: (&str, u32) = ("Abfluss und Volumen mit vollen Senken", 1);
const SUMME: (&str, u32) = ("Abflusswirksame Fläche mehrerer Quellen", 1);
const FLUSS: (&str, u32) = ("Abfluss und Volumen mehrerer Quellen", 1);

pub(super) const VERFAHREN: &[Verfahren] = &[
    speicher::eintrag(QUELLE, quelle),
    speicher::eintrag(MENGE, menge),
    speicher::eintrag(MENGE_GELAENDE, menge_gelaende),
    speicher::eintrag(SUMME, summe),
    speicher::eintrag(FLUSS, fluss),
];

/// Schlüssel für den Überlauf eines vollen Speichers.
pub(super) fn ueberlaufstelle(a: Anlage) -> String {
    format!("ueberlauf/{}", a.key())
}

/// Wo das Wasser das Leitungsnetz verlässt.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "an", deny_unknown_fields)]
pub(crate) enum Endziel {
    /// REG-02 bemisst den Speicher.
    Rueckhaltung {},
    /// REG-03 bemisst Mulde oder Rigole.
    Versickerung {},
    /// Kanal, Vorfluter oder eine andere benannte Stelle.
    Anschluss { name: String },
}
impl Endziel {
    pub fn titel(&self) -> String {
        match self {
            Self::Rueckhaltung {} => "Rückhaltung".into(),
            Self::Versickerung {} => "Versickerung".into(),
            Self::Anschluss { name } => format!("Anschluss {name}"),
        }
    }
    pub fn anlage(&self) -> Option<Anlage> {
        match self {
            Self::Rueckhaltung {} => Some(Anlage::Rueckhaltung),
            Self::Versickerung {} => Some(Anlage::Versickerung),
            Self::Anschluss { .. } => None,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Zielangabe {
    pub ziel: Endziel,
    pub beleg: Beleg,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Flaechenwert {
    pub wert: f64,
    pub beleg: Beleg,
}

/// Gespeicherte Angaben. Die Schlüssel sind Kennungen: `AL-03` oder `AS-02`
/// für ein offenes Leitungsende, `vorbau/…` und `balkon/BK-01` für eine Quelle
/// ohne Leitung, `ueberlauf/rueck` und `ueberlauf/sicker` für volle Speicher.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Verbund {
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub ziele: BTreeMap<String, Zielangabe>,
    /// Abflussbeiwerte von Vorbauten und Balkonen.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub beiwerte: BTreeMap<String, Flaechenwert>,
}

/// Gelesener Schlüssel.
enum Stelle<'a> {
    Leitungsteil(Teil),
    Vorbau(&'a str),
    Balkon(u32),
    Ueberlauf(Anlage),
}
fn stelle(key: &str) -> R<Stelle<'_>> {
    if let Some(&a) = Anlage::ALLE.iter().find(|a| ueberlaufstelle(**a) == key) {
        return Ok(Stelle::Ueberlauf(a));
    }
    if let Some(id) = key.strip_prefix("vorbau/") {
        kennung(id, "Vorbau")?;
        return Ok(Stelle::Vorbau(id));
    }
    if let Some(id) = key.strip_prefix("balkon/") {
        let k = Kennung::try_from(id.to_string())?;
        // Eine Stelle hat genau eine Schreibweise.
        if k.text() != id {
            return Err(format!("Die Stelle heißt „balkon/{}“.", k.text()));
        }
        return Ok(Stelle::Balkon(k.0));
    }
    let teil = Teil::try_from(key.to_string())
        .map_err(|_| format!("„{key}“ ist keine Stelle der Grundstücksentwässerung."))?;
    if teil.kennung() == key {
        Ok(Stelle::Leitungsteil(teil))
    } else {
        Err(format!("Die Stelle heißt „{}“.", teil.kennung()))
    }
}
/// Name einer Stelle, die es im Projekt gibt.
pub(super) fn stellenname(b: &Book, key: &str) -> R<String> {
    let fehlt = || format!("Die Stelle „{key}“ gibt es im Projekt nicht.");
    match stelle(key)? {
        Stelle::Leitungsteil(t) => {
            let e = &b.aussenleitungen;
            let da = match t {
                Teil::Leitung(i) => e.leitungen.contains_key(&i),
                Teil::Schacht(i) => e.schaechte.contains_key(&i),
            };
            da.then(|| e.titel(t)).ok_or_else(fehlt)
        }
        Stelle::Vorbau(id) => {
            let v = &b.vorbauten;
            let dach = v.vordach(id).map(|x| x.name.clone());
            dach.or_else(|| v.wintergarten(id).map(|x| x.name.clone())).ok_or_else(fehlt)
        }
        Stelle::Balkon(i) => b.balkone.liste.get(&i).map(|x| x.titel()).ok_or_else(fehlt),
        Stelle::Ueberlauf(a) => Ok(format!("Überlauf der {}", a.name())),
    }
}

impl Verbund {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
    /// Prüft die Form. Fehlt eine Stelle inzwischen im Projekt, bleibt die
    /// Angabe stehen und erscheint als Hinweis.
    pub(super) fn pruefe(&self) -> R<()> {
        if self.ziele.len() > 400 || self.beiwerte.len() > 400 {
            return Err("Zu viele Angaben zur Grundstücksentwässerung.".into());
        }
        for (key, z) in &self.ziele {
            let s = stelle(key)?;
            z.beleg.pruefe().map_err(|e| format!("Ziel {key} · {e}"))?;
            if let Endziel::Anschluss { name } = &z.ziel {
                text(name, 60, "Name des Anschlusses")?;
            }
            if let Stelle::Ueberlauf(a) = s {
                if z.ziel.anlage() == Some(a) {
                    return Err(format!("Die {} kann nicht in sich selbst überlaufen.", a.name()));
                }
            }
        }
        for (key, w) in &self.beiwerte {
            if !matches!(stelle(key)?, Stelle::Vorbau(_) | Stelle::Balkon(_)) {
                return Err("Einen Abflussbeiwert gibt es hier nur für Vorbauten und Balkone.".into());
            }
            if !(w.wert > 0. && w.wert <= 1.) {
                return Err("Der Abflussbeiwert muss über 0 und höchstens 1 sein.".into());
            }
            w.beleg.pruefe().map_err(|e| format!("Abflussbeiwert {key} · {e}"))?;
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Quellart {
    Fallrohr,
    Anlage,
    Vorbau,
    Balkon,
}
/// Wie der Weg einer Quelle endet.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Schluss {
    /// Mit Leitung steht das Ziel an deren Ende, sonst an der Quelle selbst.
    Ziel { ziel: Endziel, ende: Option<String> },
    /// Leitungsende ohne Ziel.
    Ende(String),
    /// Keine Leitung und kein eigenes Ziel.
    Offen,
    /// Mehrere Abgänge an einer Stelle.
    Zweig(String),
    Kreis(String),
    /// Die Leitung läuft auf das Haus oder die Anlage zu.
    Gegenlauf,
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Quelle {
    /// Zugleich die Kennung des Übergabepunkts für Leitungen.
    pub key: String,
    pub name: String,
    pub art: Quellart,
    pub ort: Option<Pt>,
    /// Grundfläche von Vorbau und Balkon in m².
    pub flaeche: Option<f64>,
    /// Nummern der durchlaufenen Strecken.
    pub weg: Vec<usize>,
    pub schluss: Schluss,
    /// Was an der Quelle selbst fehlt.
    pub fehlt: Vec<String>,
}
impl Quelle {
    /// Hängt an einer Leitung im Außenbereich.
    pub fn an_leitung(&self) -> bool {
        !matches!(self.schluss, Schluss::Offen | Schluss::Ziel { ende: None, .. })
    }
}
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Knoten {
    Schacht(u32),
    Haus(String),
    Frei(u32, usize),
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Strecke {
    /// „AL-03-1“
    pub key: String,
    pub leitung: u32,
    pub lage: [Pt; 2],
    von: Knoten,
    nach: Knoten,
    /// Nummern der Quellen, deren Wasser hier läuft.
    pub quellen: Vec<usize>,
}
/// Alle Quellen, die am selben Ziel ankommen.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Zielgruppe {
    pub key: String,
    /// Fehlt für Wasser ohne Ziel.
    pub ziel: Option<Endziel>,
    pub quellen: Vec<usize>,
}
impl Zielgruppe {
    pub fn titel(&self) -> String {
        self.ziel.as_ref().map_or("Ohne Ziel".into(), Endziel::titel)
    }
}
/// Verlauf ohne Mengen.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Wege {
    pub quellen: Vec<Quelle>,
    pub strecken: Vec<Strecke>,
    /// Kennung und Lage jedes Leitungsendes.
    pub enden: BTreeMap<String, Pt>,
    pub gruppen: Vec<Zielgruppe>,
    befunde: Vec<Meldung>,
}

fn offen(text: impl Into<String>) -> Meldung {
    Meldung::neu(Stufe::Offen, None, text)
}
fn warnung(text: impl Into<String>) -> Meldung {
    Meldung::neu(Stufe::Warnung, None, text)
}
fn hinweis(text: impl Into<String>) -> Meldung {
    Meldung::neu(Stufe::Hinweis, None, text)
}

/// Quellen mit Grundfläche und direktem Ziel, noch ohne Leitungen.
fn quellen(d: &Doc, b: &Book, befunde: &mut Vec<Meldung>) -> Vec<(Quelle, Option<Endziel>)> {
    let e = &b.regenwasser;
    let mut out = Vec::new();
    let neu = |key: String, name: String, art: Quellart, ort: Option<Pt>| Quelle {
        key,
        name,
        art,
        ort,
        flaeche: None,
        weg: Vec::new(),
        schluss: Schluss::Offen,
        fehlt: Vec::new(),
    };
    let orte = crate::netze::uebergabe::regenquellen(d, b);
    let ort = |key: &str| orte.iter().find(|u| u.kennung == key).map(|u| u.ort);
    for f in &e.fallrohre {
        // Wasser auf ein tieferes Dach zählt erst am letzten Fallrohr.
        if matches!(f.ziel, Some(Ziel::Dach { .. })) {
            continue;
        }
        let key = format!("fallrohr/{}", f.id);
        let direkt = if e.rueckhaltung.bezug.contains(&f.id) {
            Some(Endziel::Rueckhaltung {})
        } else if e.versickerung.bezug.contains(&f.id) {
            Some(Endziel::Versickerung {})
        } else if let Some(Ziel::Einleitung { name }) = &f.ziel {
            Some(Endziel::Anschluss { name: name.clone() })
        } else {
            None
        };
        let q = neu(key.clone(), format!("Fallrohr {}", f.name), Quellart::Fallrohr, ort(&key));
        out.push((q, direkt));
    }
    for a in gelaende::anlagenorte(b) {
        let direkt = a.weiter.map(|w| match w {
            gelaende::Weiter::Rueckhaltung => Endziel::Rueckhaltung {},
            gelaende::Weiter::Versickerung => Endziel::Versickerung {},
            gelaende::Weiter::Einleitung(name) => Endziel::Anschluss { name },
        });
        let name = format!("{} {}", a.kennung, a.name);
        out.push((neu(format!("anlage/{}", a.kennung), name, Quellart::Anlage, Some(a.ort)), direkt));
    }
    let direkt = |key: &str| e.verbund.ziele.get(key).map(|z| z.ziel.clone());
    let beiwert = |q: &mut Quelle| {
        if !e.verbund.beiwerte.contains_key(&q.key) {
            q.fehlt.push("Abflussbeiwert fehlt. Wert mit Quelle eintragen.".into());
        }
    };
    for v in crate::vorbau::regenflaechen(d, b) {
        match v.entwaesserung.map(|x| x.art) {
            None => {
                befunde.push(offen(format!("{} · Entwässerung ist noch offen.", v.name)));
                continue;
            }
            Some(Traufart::Tropfkante) => {
                let text = "Das Wasser tropft frei ab und zählt zum Gelände.";
                befunde.push(hinweis(format!("{} · {text}", v.name)));
                continue;
            }
            Some(Traufart::Rinne) => {}
        }
        let key = format!("vorbau/{}", v.id);
        let ziel = direkt(&key);
        let mut q = neu(key, v.name, Quellart::Vorbau, v.ort);
        match v.m2 {
            Ok(m2) => q.flaeche = Some(m2),
            Err(grund) => q.fehlt.push(grund),
        }
        beiwert(&mut q);
        out.push((q, ziel));
    }
    for x in b.balkone.liste.values() {
        let a = &x.angabe;
        match a.entwaesserung.as_ref().map(|w| w.weg) {
            None => {
                befunde.push(offen(format!("{} · Entwässerung ist noch offen.", x.titel())));
                continue;
            }
            Some(Wasserweg::Kante) => {
                let text = "Das Wasser läuft frei über die Kante und zählt zum Gelände.";
                befunde.push(hinweis(format!("{} · {text}", x.titel())));
                continue;
            }
            Some(Wasserweg::Rinne | Wasserweg::Ablauf) => {}
        }
        let key = format!("balkon/{}", x.kennung().text());
        let (ziel, wo) = (direkt(&key), ort(&key));
        let mut q = neu(key, x.titel(), Quellart::Balkon, wo);
        q.flaeche = Some(a.flaeche());
        beiwert(&mut q);
        let text = a.entwaesserung.as_ref().map_or("", |w| w.ziel.trim());
        if !text.is_empty() {
            let text = format!("{} · Am Balkon steht als Ziel „{text}“.", q.name);
            befunde.push(hinweis(text));
        }
        out.push((q, ziel));
    }
    out
}

/// Verfolgt jede Quelle durch die Leitungen für Regen- und Mischwasser.
pub(crate) fn wege(d: &Doc, b: &Book) -> Wege {
    let e = &b.aussenleitungen;
    let mut w = Wege::default();
    let regen = |id: &u32| {
        e.leitungen.get(id).is_some_and(|l| {
            matches!(l.sparte, Sparte::Regenwasser | Sparte::Mischwasser)
                && l.zustand != Zustand::Stillgelegt
        })
    };
    for l in laeufe(d, b).iter().filter(|l| regen(&l.id)) {
        let knoten = |i: usize| match &l.stellen[i].an {
            Some(Anschluss::Schacht(s)) => Knoten::Schacht(*s),
            Some(Anschluss::Haus(k)) => Knoten::Haus(k.clone()),
            None => Knoten::Frei(l.id, i),
        };
        for i in 1..l.stellen.len() {
            w.strecken.push(Strecke {
                key: format!("{}-{i}", Teil::Leitung(l.id).kennung()),
                leitung: l.id,
                lage: [l.stellen[i - 1].ort, l.stellen[i].ort],
                von: knoten(i - 1),
                nach: knoten(i),
                quellen: Vec::new(),
            });
        }
    }
    let mut abgaenge: BTreeMap<Knoten, Vec<usize>> = BTreeMap::new();
    for (i, s) in w.strecken.iter().enumerate() {
        abgaenge.entry(s.von.clone()).or_default().push(i);
    }
    let name = |k: &Knoten| match k {
        Knoten::Schacht(i) => Teil::Schacht(*i).kennung(),
        Knoten::Frei(l, _) => Teil::Leitung(*l).kennung(),
        Knoten::Haus(k) => k.clone(),
    };
    for s in &w.strecken {
        if !abgaenge.contains_key(&s.nach) && !matches!(s.nach, Knoten::Haus(_)) {
            w.enden.insert(name(&s.nach), s.lage[1]);
        }
    }
    let ziele = &b.regenwasser.verbund.ziele;
    let mut befunde = Vec::new();
    for (nr, (mut q, direkt)) in quellen(d, b, &mut befunde).into_iter().enumerate() {
        let start = Knoten::Haus(q.key.clone());
        let ankunft = w.strecken.iter().any(|s| s.nach == start);
        q.schluss = if abgaenge.contains_key(&start) {
            let mut gesehen = BTreeSet::new();
            let mut k = start;
            loop {
                if !gesehen.insert(k.clone()) {
                    break Schluss::Kreis(name(&k));
                }
                match abgaenge.get(&k).map_or(&[][..], Vec::as_slice) {
                    [] if matches!(k, Knoten::Haus(_)) => break Schluss::Gegenlauf,
                    [] => {
                        let ende = name(&k);
                        break match ziele.get(&ende) {
                            Some(z) => Schluss::Ziel { ziel: z.ziel.clone(), ende: Some(ende) },
                            None => Schluss::Ende(ende),
                        };
                    }
                    &[i] => {
                        q.weg.push(i);
                        k = w.strecken[i].nach.clone();
                    }
                    _ => break Schluss::Zweig(name(&k)),
                }
            }
        } else if ankunft {
            Schluss::Gegenlauf
        } else {
            direkt.clone().map_or(Schluss::Offen, |ziel| Schluss::Ziel { ziel, ende: None })
        };
        for &i in &q.weg {
            w.strecken[i].quellen.push(nr);
        }
        widerspruch(&q, direkt.as_ref(), &mut befunde);
        w.quellen.push(q);
    }
    let mut gruppen: BTreeMap<Endziel, Vec<usize>> = BTreeMap::new();
    let mut ohne = Vec::new();
    for (i, q) in w.quellen.iter().enumerate() {
        match &q.schluss {
            Schluss::Ziel { ziel, .. } => gruppen.entry(ziel.clone()).or_default().push(i),
            _ => ohne.push(i),
        }
    }
    let mut nr = 0;
    for (ziel, quellen) in gruppen {
        let key = ziel.anlage().map_or_else(
            || {
                nr += 1;
                format!("anschluss-{nr}")
            },
            |a| a.key().to_string(),
        );
        w.gruppen.push(Zielgruppe { key, ziel: Some(ziel), quellen });
    }
    if !ohne.is_empty() {
        w.gruppen.push(Zielgruppe { key: "offen".into(), ziel: None, quellen: ohne });
    }
    w.befunde = befunde;
    w
}
/// Eine Anlage im Gelände nennt ein anderes Ziel als ihre Leitung.
fn widerspruch(q: &Quelle, direkt: Option<&Endziel>, befunde: &mut Vec<Meldung>) {
    let (Schluss::Ziel { ziel, ende: Some(ende) }, Some(direkt)) = (&q.schluss, direkt) else {
        return;
    };
    if q.art == Quellart::Anlage && ziel.anlage() != direkt.anlage() {
        befunde.push(warnung(format!(
            "{} · Im Gelände steht „{}“, die Leitung endet an {ende} in „{}“. Eine der beiden Angaben ändern, sonst zählt die Fläche an der falschen Stelle.",
            q.name,
            direkt.titel(),
            ziel.titel()
        )));
    }
}

/// Fallrohre, deren Leitung an einem Ziel endet, das nicht zur Zuordnung bei
/// Rückhaltung und Versickerung passt.
pub(super) fn zuordnung(b: &Book, w: &Wege) -> Vec<(String, Option<Anlage>)> {
    let e = &b.regenwasser;
    let mut out = Vec::new();
    for q in &w.quellen {
        let (Some(id), Schluss::Ziel { ziel, ende: Some(_) }) = (q.key.strip_prefix("fallrohr/"), &q.schluss) else {
            continue;
        };
        let soll = ziel.anlage();
        if Anlage::ALLE.iter().any(|a| a.angaben(e).bezug.contains(id) != (soll == Some(*a))) {
            out.push((id.to_string(), soll));
        }
    }
    out
}

/// Quellen, die zusätzlich zu den zugeordneten Fallrohren in einer Anlage
/// ankommen, und Anlagen im Gelände, die ihre Leitung dorthin führt.
pub(super) struct Zusatz {
    pub quellen: Vec<Quelle>,
    pub anlagen: Vec<String>,
}
pub(super) fn zusatz(d: &Doc, b: &Book, a: Anlage) -> Zusatz {
    let mut out = Zusatz { quellen: Vec::new(), anlagen: Vec::new() };
    // Ohne ein hier eingetragenes Ziel kommt nichts dazu.
    if b.regenwasser.verbund.ziele.is_empty() {
        return out;
    }
    for q in wege(d, b).quellen {
        let hier = matches!(&q.schluss, Schluss::Ziel { ziel, .. } if ziel.anlage() == Some(a));
        match q.art {
            _ if !hier => {}
            Quellart::Fallrohr => {}
            Quellart::Anlage => out.anlagen.extend(q.key.strip_prefix("anlage/").map(String::from)),
            Quellart::Vorbau | Quellart::Balkon => out.quellen.push(q),
        }
    }
    out
}

/// Schritt `quelle/…` mit seinen Eingaben. Liefert den Bezug auf das Ergebnis.
pub(super) fn quelle_eintragen(
    r: &mut Rechenmodell,
    b: &Book,
    q: &Quelle,
    fang: Option<&gelaende::Fang>,
) -> String {
    let mut ein = Vec::new();
    match q.art {
        Quellart::Fallrohr => {
            let schritt = format!("wirksam-{}", q.key);
            // Ohne Dach fehlt der Schritt, dann meldet sich die Quelle.
            if r.schritte.contains_key(&schritt) {
                ein.push(format!("{schritt}.wirksam"));
            }
        }
        Quellart::Anlage => {
            if let Some(m2) = fang.and_then(|f| f.wirksam) {
                let e = Eingabe::neu(Art::Geometrie, m2, "m²", &q.name, "Einzugsgebiet im geplanten Gelände");
                merke(r, &mut ein, format!("{}/wirksam", q.key), e);
            }
        }
        Quellart::Vorbau | Quellart::Balkon => {
            if let Some(m2) = q.flaeche {
                let objekt = format!("Grundfläche {}", q.name);
                merke_mass(r, &mut ein, format!("{}/flaeche", q.key), (m2, "m²"), &objekt);
            }
            if let Some(w) = b.regenwasser.verbund.beiwerte.get(&q.key) {
                let e = Eingabe::neu(Art::Kennwert, w.wert, "1", &w.beleg.quelle, &w.beleg.stand);
                merke(r, &mut ein, format!("{}/beiwert", q.key), e);
            }
        }
    }
    let name = format!("quelle/{}", q.key);
    r.schritt(&name, QUELLE, REGEL, ein, &[("wirksam", "m²")]);
    format!("{name}.wirksam")
}

const MENGEN: &[(&str, &str)] = &[("flaeche", "m²"), ("abfluss", "l/s"), ("volumen", "m³")];

fn modell(b: &Book, w: &Wege, o: Option<&gelaende::Oberflaeche>) -> R<Rechenmodell> {
    let n = netz::ermitteln(b)?;
    let mut r = basismodell(b, &n)?;
    regenspende(&mut r, &b.regenwasser);
    for q in &w.quellen {
        let kennung = q.key.strip_prefix("anlage/");
        let fang = o.zip(kennung).and_then(|(o, k)| o.anlagen.iter().find(|f| f.kennung == k));
        let mut ein = vec![quelle_eintragen(&mut r, b, q, fang)];
        if b.regenwasser.regen.is_some() {
            ein.extend(["regen/spende".to_string(), "regen/dauer".to_string()]);
        }
        let mut methode = MENGE;
        if q.art == Quellart::Anlage {
            methode = MENGE_GELAENDE;
            if let Some([m2, m3]) = fang.and_then(|f| f.ueber) {
                let objekt = format!("Volle Senken vor {}", q.name);
                let stand = "Senken und Überläufe im geplanten Gelände";
                let e = |v: f64, einheit: &str| Eingabe::neu(Art::Geometrie, v, einheit, &objekt, stand);
                merke(&mut r, &mut ein, format!("{}/senkenflaeche", q.key), e(m2, "m²"));
                merke(&mut r, &mut ein, format!("{}/senkenueberlauf", q.key), e(m3, "m³"));
            }
        }
        r.schritt(&format!("menge/{}", q.key), methode, REGEL, ein, MENGEN);
    }
    let strecken = w.strecken.iter().map(|s| (["strecke", "fluss"], &s.key, &s.quellen));
    let ziele = w.gruppen.iter().map(|g| (["ziel", "zielmenge"], &g.key, &g.quellen));
    for ([flaeche, mengen], key, quellen) in strecken.chain(ziele) {
        if quellen.is_empty() {
            continue;
        }
        let von = |schritt: &str, wert: &str| {
            let zeile = |&i: &usize| format!("{schritt}/{}.{wert}", w.quellen[i].key);
            quellen.iter().map(zeile).collect::<Vec<_>>()
        };
        r.schritt(&format!("{flaeche}/{key}"), SUMME, REGEL, von("quelle", "wirksam"), &[("wirksam", "m²")]);
        let ein = MENGEN.iter().flat_map(|(wert, _)| von("menge", wert)).collect();
        r.schritt(&format!("{mengen}/{key}"), FLUSS, REGEL, ein, MENGEN);
    }
    Ok(r)
}

fn quelle(w: &Werte) -> R<Ausgabe> {
    let mut out = Ausgabe::default();
    let fertig = w.schluessel().find(|k| k.ends_with(".wirksam") || k.ends_with("/wirksam"));
    if let Some(k) = fertig.map(String::from) {
        out.wert("wirksam", w.get(&k, "m²")?);
        return Ok(out);
    }
    let basis = vor(w, "/flaeche").into_iter().next().ok_or("Die Fläche der Quelle fehlt.")?;
    let m2 = w.get(&format!("{basis}/flaeche"), "m²")?;
    let c = pflicht(w, &format!("{basis}/beiwert"), "1", "Abflussbeiwert")?;
    out.wert("wirksam", m2 * c).zwischenwert("Grundfläche", m2, "m²");
    Ok(out)
}
/// Abfluss aus der Regenspende, Volumen über die Regendauer. `senken` steht für
/// Fläche und Volumen aus vollen Senken. Ist eine Senke voll, läuft ihr ganzer
/// Zufluss weiter. Beim Volumen fehlt, was in ihr stehen bleibt.
fn mengen(w: &Werte, [m2, m3]: [f64; 2]) -> R<Ausgabe> {
    let k = vor(w, ".wirksam").into_iter().next().ok_or("Die abflusswirksame Fläche fehlt.")?;
    let a = w.get(&format!("{k}.wirksam"), "m²")?;
    let spende = pflicht(w, "regen/spende", "l/(s·ha)", "Regenspende")?;
    let dauer = pflicht(w, "regen/dauer", "min", "Regendauer")?;
    // 1 ha sind 10 000 m², 1 m³ sind 1000 l.
    let direkt = a * spende / 10_000. * dauer * 60. / 1000.;
    let mut out = Ausgabe::default();
    out.wert("flaeche", a + m2)
        .wert("abfluss", (a + m2) * spende / 10_000.)
        .wert("volumen", direkt + m3)
        .zwischenwert("Regenspende", spende, "l/(s·ha)")
        .zwischenwert("Regendauer", dauer, "min");
    if m2 > 0. {
        out.zwischenwert("Volumen ohne Senken", direkt, "m³")
            .zwischenwert("Überlauf der Senken", m3, "m³");
    }
    Ok(out)
}
fn menge(w: &Werte) -> R<Ausgabe> {
    mengen(w, [0., 0.])
}
fn menge_gelaende(w: &Werte) -> R<Ausgabe> {
    let k = vor(w, "/senkenflaeche").into_iter().next();
    let k = k.ok_or("Wie viel Wasser aus Senken überläuft, steht noch nicht fest.")?;
    let senken = [
        w.get(&format!("{k}/senkenflaeche"), "m²")?,
        w.get(&format!("{k}/senkenueberlauf"), "m³")?,
    ];
    mengen(w, senken)
}
fn summiere(w: &Werte, endung: &str, einheit: &str) -> R<f64> {
    let mut summe = 0.;
    for k in vor(w, endung) {
        summe += w.get(&format!("{k}{endung}"), einheit)?;
    }
    Ok(summe)
}
fn summe(w: &Werte) -> R<Ausgabe> {
    let mut out = Ausgabe::default();
    out.wert("wirksam", summiere(w, ".wirksam", "m²")?);
    Ok(out)
}
fn fluss(w: &Werte) -> R<Ausgabe> {
    let mut out = Ausgabe::default();
    for (name, einheit) in MENGEN {
        out.wert(name, summiere(w, &format!(".{name}"), einheit)?);
    }
    Ok(out)
}

/// Werte einer Quelle, Strecke oder Zielgruppe. Was fehlt, ist ungeklärt.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Zahlen {
    /// Abflusswirksame Fläche ohne Senken in m².
    pub wirksam: Option<f64>,
    /// Mit der Fläche voller Senken in m².
    pub flaeche: Option<f64>,
    /// l/s
    pub abfluss: Option<f64>,
    /// m³
    pub volumen: Option<f64>,
}
/// Verlauf, Mengen und Befunde zu genau einem Projektstand.
#[derive(Clone, Debug)]
pub(crate) struct Ergebnis {
    pub wege: Wege,
    pub stand: Rechenstand,
    pub gelaende: Option<gelaende::Oberflaeche>,
    pub meldungen: Vec<Meldung>,
}
impl Ergebnis {
    fn zahlen(&self, [flaeche, menge]: [&str; 2], key: &str) -> Zahlen {
        let m = |wert: &str| self.stand.wert(&format!("{menge}/{key}.{wert}"));
        Zahlen {
            wirksam: self.stand.wert(&format!("{flaeche}/{key}.wirksam")),
            flaeche: m("flaeche"),
            abfluss: m("abfluss"),
            volumen: m("volumen"),
        }
    }
    pub fn quelle(&self, q: &Quelle) -> Zahlen {
        self.zahlen(["quelle", "menge"], &q.key)
    }
    pub fn strecke(&self, s: &Strecke) -> Zahlen {
        self.zahlen(["strecke", "fluss"], &s.key)
    }
    pub fn ziel(&self, g: &Zielgruppe) -> Zahlen {
        self.zahlen(["ziel", "zielmenge"], &g.key)
    }
}
/// „0,60 l/s und 1,21 m³“ oder der Hinweis, dass die Menge fehlt.
fn mengentext(z: &Zahlen) -> String {
    match (z.abfluss, z.volumen) {
        (Some(q), Some(v)) => format!("{} l/s und {} m³", zahl(q, 2), zahl(v, 2)),
        _ => "Menge noch ungeklärt".into(),
    }
}

/// Gibt es etwas zu verfolgen? Ein Dach allein führt REG-01.
pub(crate) fn gefragt(b: &Book) -> bool {
    let regen = |s: Sparte| matches!(s, Sparte::Regenwasser | Sparte::Mischwasser);
    !b.regenwasser.verbund.is_empty()
        || b.aussenleitungen.leitungen.values().any(|l| regen(l.sparte))
        || !gelaende::anlagenorte(b).is_empty()
}

pub(crate) fn auswerten(d: &Doc, b: &Book) -> R<Ergebnis> {
    let mut wege = wege(d, b);
    let mut meldungen = std::mem::take(&mut wege.befunde);
    let gelaende = match gelaende::oberflaeche(b) {
        Ok(o) => o,
        Err(e) => {
            meldungen.push(offen(format!("Gelände · {e}")));
            None
        }
    };
    let stand = rechne(modell(b, &wege, gelaende.as_ref())?, &speicher::verfahren())?;
    let mut x = Ergebnis { wege, stand, gelaende, meldungen };
    let neu = befunde(b, &x)?;
    x.meldungen.extend(neu);
    let mut da = BTreeSet::new();
    x.meldungen.retain(|m| da.insert(m.text.clone()));
    ordne(&mut x.meldungen);
    Ok(x)
}

fn befunde(b: &Book, x: &Ergebnis) -> R<Vec<Meldung>> {
    let e = &b.regenwasser;
    let w = &x.wege;
    let mut out = Vec::new();
    if e.regen.is_none() {
        out.push(offen("Regenspende fehlt. Abfluss und Volumen bleiben ungeklärt."));
    }
    if !w.quellen.is_empty() && w.quellen.iter().all(|q| !matches!(q.schluss, Schluss::Ziel { .. })) {
        out.push(offen("Kein Anschluss, keine Versickerung und keine Rückhaltung. Für kein Wasser vom Grundstück gibt es ein Ziel."));
    }
    let n = netz::ermitteln(b)?;
    let mut enden: BTreeMap<&str, Zahlen> = BTreeMap::new();
    for q in &w.quellen {
        for t in &q.fehlt {
            out.push(offen(format!("{} · {t}", q.name)));
        }
        let z = x.quelle(q);
        if let (Quellart::Fallrohr, None) = (q.art, z.wirksam) {
            let id = q.key.strip_prefix("fallrohr/").unwrap_or_default();
            let i = e.fallrohre.iter().position(|f| f.id == id);
            let grund = i.filter(|_| !n.teilflaechen.is_empty()).and_then(|i| meldung(&x.stand, &n, i, id));
            let grund = grund.unwrap_or_else(|| "Die Dachfläche dazu fehlt.".into());
            out.push(offen(format!("{} · {grund}", q.name)));
        }
        match &q.schluss {
            Schluss::Offen => out.push(offen(format!(
                "{} · Noch kein Weg ({}). Eine Leitung im Außenbereich anschließen oder ein Ziel eintragen.",
                q.name,
                mengentext(&z)
            ))),
            Schluss::Gegenlauf => out.push(offen(format!(
                "{} · Die Leitung läuft auf diese Stelle zu. Die Punkte stehen in Fließrichtung, die Reihenfolge umkehren.",
                q.name
            ))),
            Schluss::Zweig(k) => out.push(offen(format!(
                "{k} · Hier gehen mehrere Leitungen ab. Wie sich das Wasser verteilt, ist nicht bekannt. Einen Abgang entfernen oder stilllegen."
            ))),
            Schluss::Kreis(k) => out.push(offen(format!("{k} · Die Leitungen laufen im Kreis."))),
            Schluss::Ende(k) => {
                let plus = |a: Option<f64>, b: Option<f64>| a.zip(b).map(|(a, b)| a + b);
                let null = Zahlen { abfluss: Some(0.), volumen: Some(0.), ..Default::default() };
                let s = enden.entry(k.as_str()).or_insert(null);
                s.abfluss = plus(s.abfluss, z.abfluss);
                s.volumen = plus(s.volumen, z.volumen);
            }
            Schluss::Ziel { .. } => {}
        }
    }
    for (k, z) in &enden {
        out.push(offen(format!(
            "{k} endet ohne Anschluss, Versickerung oder Rückhaltung. Ohne Ziel: {}.",
            mengentext(z)
        )));
    }
    for (id, soll) in zuordnung(b, w) {
        let name = e.fallrohre.iter().find(|f| f.id == id).map_or("", |f| f.name.as_str());
        out.push(warnung(match soll {
            Some(a) => format!(
                "Fallrohr {name} · Die Leitung endet bei {}, dort fehlt die Zuordnung oder sie steht doppelt. Zuordnung angleichen.",
                a.name()
            ),
            None => format!(
                "Fallrohr {name} · Die Leitung endet an einem Anschluss, zugeordnet ist noch ein Speicher. Zuordnung angleichen."
            ),
        }));
    }
    let stehen = |a: Anlage| w.gruppen.iter().any(|g| g.ziel.as_ref().and_then(Endziel::anlage) == Some(a));
    for &a in Anlage::ALLE {
        let da = stehen(a) || !a.angaben(e).is_empty();
        if da && !e.verbund.ziele.contains_key(&ueberlaufstelle(a)) {
            out.push(offen(format!("{} · Wohin der volle Speicher überläuft, ist offen.", a.name())));
        }
    }
    for key in e.verbund.ziele.keys() {
        let gebraucht = match stelle(key)? {
            Stelle::Ueberlauf(_) => true,
            Stelle::Leitungsteil(_) => w.enden.contains_key(key),
            _ => w.quellen.iter().any(|q| q.key == *key && !q.an_leitung()),
        };
        if !gebraucht {
            let name = stellenname(b, key).unwrap_or_else(|_| format!("{key} fehlt im Projekt"));
            out.push(hinweis(format!("{name} · Das eingetragene Ziel wird nicht gebraucht.")));
        }
    }
    if let Some(o) = &x.gelaende {
        gelaendebefunde(w, o, &mut out);
    }
    Ok(out)
}

fn gelaendebefunde(w: &Wege, o: &gelaende::Oberflaeche, out: &mut Vec<Meldung>) {
    if !o.offen.is_empty() && !(o.anlagen.is_empty() && o.senken.is_empty()) {
        out.push(offen(format!(
            "Abflussbeiwert fehlt für {}. Im Gelände unter „Oberflächenwasser“ mit Quelle eintragen.",
            o.offen.join(", ")
        )));
    }
    for s in &o.senken {
        let Some(u) = &s.ueber else {
            out.push(offen(format!("Senke {} hat keinen Überlauf.", s.nummer)));
            continue;
        };
        let Some(m) = s.menge.filter(|m| m.ueber > 0.) else { continue };
        let text = format!(
            "Senke {} fasst {} m³ und ist voll. {} m³ laufen {}",
            s.nummer,
            zahl(m.bleibt, 2),
            zahl(m.ueber, 2),
            u.wohin
        );
        out.push(match &u.zuletzt {
            gelaende::Endstelle::Anlage(k) if u.kontrolliert() => hinweis(format!("{text}. Der Überlauf endet in {k}.")),
            gelaende::Endstelle::Oeffnung(n) => warnung(format!("{text}. Das Wasser erreicht „{n}“ am Haus.")),
            _ => warnung(format!("{text}. Der Überlauf endet in keiner Anlage.")),
        });
    }
    for f in o.anlagen.iter().filter(|f| f.ueber.is_some_and(|u| u[1] > 0.)) {
        let key = format!("anlage/{}", f.kennung);
        let speicher = w.quellen.iter().find(|q| q.key == key).and_then(|q| match &q.schluss {
            Schluss::Ziel { ziel, .. } => ziel.anlage(),
            _ => None,
        });
        if let Some(a) = speicher {
            out.push(hinweis(format!(
                "{} · Die Bemessung der {} zählt die Fläche vor {} ohne das Wasser aus vollen Senken.",
                f.name,
                a.name(),
                f.kennung
            )));
        }
    }
    if w.quellen.iter().any(|q| matches!(q.art, Quellart::Vorbau | Quellart::Balkon)) {
        out.push(hinweis("Flächen unter Vordach, Wintergarten und Balkon zählen im Gelände weiter mit. Dort kommt deshalb etwas zu viel Wasser an."));
    }
}
