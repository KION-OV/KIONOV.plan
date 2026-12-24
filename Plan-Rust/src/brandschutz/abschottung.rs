//! BRA-04 · Abschottungen in den Abschnittsgrenzen.
//!
//! Die Stellen kommen aus dem Leitungsnetz und der abgeleiteten Grenze. Als
//! Durchbruch zählt eine aktuelle Durchbruchsanfrage der Koordination oder
//! eine Öffnung in der Decke. Eine neue Kollisionsprüfung gibt es hier nicht.
//! Eine [`Schott`] fasst eine oder mehrere Stellen mit Nachweis und
//! Fachprüfung zusammen. Ändert sich eine Stelle, ein Maß oder der Nachweis,
//! gilt die Fachprüfung nicht mehr.
use super::grenze::Grenzen;
use super::luecken::Durchdringung;
use super::{kurz, text, Wert, R};
use crate::ausgabe::date_ok;
use crate::detail::Book;
use crate::kern::Doc;
use crate::rechnung::{pruefsumme, Art, Ausgabe, Eingabe, Rechenmodell, Verfahren, Werte};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

const MAX: usize = 5000;

/// Vermerk einer Fachperson zu genau einem Stand der Abschottung.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Fachpruefung {
    pub person: String,
    /// JJJJ-MM-TT.
    pub datum: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub vermerk: String,
    /// Prüfsumme über Stellen, Maße, Anforderung und Nachweis.
    pub stand: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Schott {
    pub id: u32,
    pub bezeichnung: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nachweis: Option<Wert>,
    /// Schlüssel der Durchdringungen.
    #[serde(default)]
    pub stellen: BTreeSet<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pruefung: Option<Fachpruefung>,
}
impl Schott {
    pub fn kennung(&self) -> String {
        format!("AS {}", self.id)
    }
    pub fn titel(&self) -> String {
        format!("{} · {}", self.kennung(), self.bezeichnung)
    }
}

pub(crate) type Schotts = BTreeMap<u32, Schott>;

pub(super) fn pruefe(schotts: &Schotts) -> R<()> {
    if schotts.len() > MAX {
        return Err("Zu viele Abschottungen im Projekt.".into());
    }
    let mut vergeben = BTreeSet::new();
    for (id, s) in schotts {
        if *id == 0 || s.id != *id {
            return Err("Kennung einer Abschottung passt nicht.".into());
        }
        let wo = |e: String| format!("{}: {e}", s.kennung());
        text(&s.bezeichnung, 80, "Bezeichnung").map_err(wo)?;
        if let Some(w) = &s.nachweis {
            w.pruefe().map_err(wo)?;
        }
        if let Some(p) = &s.pruefung {
            text(&p.person, 80, "Fachperson").map_err(wo)?;
            if !date_ok(&p.datum) {
                return Err(wo("Prüfdatum als JJJJ-MM-TT eingeben.".into()));
            }
            if p.vermerk.chars().count() > 240 || p.vermerk.chars().any(char::is_control) {
                return Err(wo("Der Vermerk hat höchstens 240 Zeichen.".into()));
            }
        }
        for k in &s.stellen {
            if k.is_empty() || !vergeben.insert(k) {
                return Err(wo("Eine Stelle gehört zu genau einer Abschottung.".into()));
            }
        }
    }
    Ok(())
}

/// Öffnung für die Leitung im Modell.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Durchbruch {
    Fehlt,
    /// Aktuelle Durchbruchsanfrage aus der Koordination, Maße in m.
    Anfrage([f64; 2]),
    Deckenoeffnung(String),
    /// Die Leitung ragt über die Deckenöffnung hinaus.
    ZuKlein(String),
}
impl Durchbruch {
    pub fn titel(&self) -> String {
        let z = |v: f64| super::ansicht::zahl(v * 100., 1);
        match self {
            Self::Fehlt => "kein Durchbruch im Modell".into(),
            Self::Anfrage([b, h]) => format!("Durchbruch angefragt, {} × {} cm", z(*b), z(*h)),
            Self::Deckenoeffnung(n) => format!("Öffnung „{n}“"),
            Self::ZuKlein(n) => format!("Öffnung „{n}“ ist kleiner als die Leitung"),
        }
    }
}

/// Warum eine Stelle nicht abgeschlossen ist.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Mangel {
    DurchbruchFehlt,
    DurchbruchZuKlein,
    AbschottungFehlt,
    AnforderungFehlt,
    NachweisFehlt,
    /// Nachgewiesene und geforderte Minuten.
    Minuten(f64, f64),
    PruefungFehlt,
    PruefungVeraltet,
}
impl Mangel {
    /// Widerspruch zwischen belegten Angaben, sonst nur eine offene Angabe.
    pub fn abweichung(&self) -> bool {
        matches!(self, Self::DurchbruchZuKlein | Self::Minuten(..))
    }
    pub fn titel(&self) -> String {
        match self {
            Self::DurchbruchFehlt => "Durchbruch fehlt im Modell".into(),
            Self::DurchbruchZuKlein => "Öffnung kleiner als die Leitung".into(),
            Self::AbschottungFehlt => "Abschottung fehlt".into(),
            Self::AnforderungFehlt => "Anforderung am Bauteil fehlt".into(),
            Self::NachweisFehlt => "Nachweis der Abschottung fehlt".into(),
            Self::Minuten(ist, soll) => format!(
                "Nachweis {} min, gefordert {} min",
                super::ansicht::zahl(*ist, 0),
                super::ansicht::zahl(*soll, 0)
            ),
            Self::PruefungFehlt => "Fachprüfung fehlt".into(),
            Self::PruefungVeraltet => "Fachprüfung veraltet".into(),
        }
    }
}

/// Durchdringung mit allem, was zu ihrer Abschottung bekannt ist.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Stelle {
    pub durchgang: Durchdringung,
    pub durchbruch: Durchbruch,
    pub anforderung: Option<Wert>,
    pub schott: Option<u32>,
    pub maengel: Vec<Mangel>,
}
impl Stelle {
    pub fn abweichend(&self) -> bool {
        self.maengel.iter().any(Mangel::abweichung)
    }
    pub fn status(&self) -> String {
        if self.maengel.is_empty() {
            return "belegt und fachlich geprüft".into();
        }
        let art = if self.abweichend() {
            "Abweichung"
        } else {
            "offen"
        };
        let t: Vec<String> = self.maengel.iter().map(Mangel::titel).collect();
        format!("{art}: {}", t.join(", "))
    }
}

/// Alle Leitungsdurchgänge der Abschnittsgrenzen mit ihrer Abschottung.
pub(crate) fn stellen(doc: &Doc, book: &Book, g: &Grenzen) -> Vec<Stelle> {
    let b = &book.brandschutz;
    let mut out: Vec<Stelle> = g
        .durchdringungen
        .iter()
        .flatten()
        .chain(&g.deckendurchgaenge)
        .map(|d| {
            // Eine eigene Anforderung an der Leitung geht vor.
            let anforderung = [&d.key, &d.bauteil]
                .into_iter()
                .find_map(|k| b.angaben.get(k)?.anforderung.clone());
            Stelle {
                durchbruch: durchbruch(doc, book, d),
                anforderung,
                schott: b
                    .schotts
                    .values()
                    .find(|s| s.stellen.contains(&d.key))
                    .map(|s| s.id),
                durchgang: d.clone(),
                maengel: Vec::new(),
            }
        })
        .collect();
    let staende: BTreeMap<u32, String> =
        b.schotts.values().map(|s| (s.id, stand(s, &out))).collect();
    for s in &mut out {
        s.maengel = maengel(s, s.schott.map(|id| (&b.schotts[&id], &staende[&id])));
    }
    out
}

fn durchbruch(doc: &Doc, book: &Book, d: &Durchdringung) -> Durchbruch {
    if let Some((name, passt)) = &d.oeffnung {
        return if *passt {
            Durchbruch::Deckenoeffnung(name.clone())
        } else {
            Durchbruch::ZuKlein(name.clone())
        };
    }
    let (Some(wand), Some(link)) = (
        d.wand,
        d.leitung
            .strip_prefix("S-")
            .and_then(|t| t.parse::<u32>().ok()),
    ) else {
        return Durchbruch::Fehlt;
    };
    book.network
        .requests()
        .iter()
        .filter(|q| q.concerns_wall(book, wand))
        .filter_map(|q| q.wall_request(doc, book))
        .find(|q| q.link == link && q.wall == wand && q.center.dist(d.ort) < 1e-3)
        .map_or(Durchbruch::Fehlt, |q| {
            Durchbruch::Anfrage(q.size.map(|mm| mm / 1000.))
        })
}

/// Prüfsumme über alles, was eine Fachperson beurteilt. Fehlt eine Stelle im
/// Modell, ändert sie sich ebenfalls. Maße zählen auf 0,1 mm, damit Speichern
/// und Laden nichts ändert.
fn stand(s: &Schott, stellen: &[Stelle]) -> String {
    let mm = |v: f64| (v * 10_000.).round() as i64;
    let lage: Vec<_> = s
        .stellen
        .iter()
        .map(|k| {
            stellen.iter().find(|x| x.durchgang.key == *k).map(|x| {
                let d = &x.durchgang;
                let lage = [d.ort.x, d.ort.y, d.z, d.mass[0], d.mass[1]].map(mm);
                (lage, &d.system, x.durchbruch.titel(), &x.anforderung)
            })
        })
        .collect();
    pruefsumme(&(&s.bezeichnung, &s.nachweis, &s.stellen, lage))[..16].to_string()
}

fn maengel(s: &Stelle, schott: Option<(&Schott, &String)>) -> Vec<Mangel> {
    let mut out = Vec::new();
    match s.durchbruch {
        Durchbruch::Fehlt => out.push(Mangel::DurchbruchFehlt),
        Durchbruch::ZuKlein(_) => out.push(Mangel::DurchbruchZuKlein),
        _ => {}
    }
    if s.anforderung.is_none() {
        out.push(Mangel::AnforderungFehlt);
    }
    let Some((schott, stand)) = schott else {
        out.push(Mangel::AbschottungFehlt);
        return out;
    };
    match (&schott.nachweis, &s.anforderung) {
        (None, _) => out.push(Mangel::NachweisFehlt),
        (Some(ist), Some(soll)) if ist.minuten < soll.minuten => {
            out.push(Mangel::Minuten(ist.minuten, soll.minuten));
        }
        _ => {}
    }
    match &schott.pruefung {
        None => out.push(Mangel::PruefungFehlt),
        Some(p) if p.stand != *stand => out.push(Mangel::PruefungVeraltet),
        Some(_) => {}
    }
    out
}

/// Zugeordnete Stellen, die es im Modell nicht mehr gibt.
pub(crate) fn verwaist(book: &Book, stellen: &[Stelle]) -> Vec<String> {
    let mut out = Vec::new();
    for s in book.brandschutz.schotts.values() {
        if s.stellen.is_empty() {
            out.push(format!("{} hat keine Durchdringung.", s.titel()));
        }
        for k in &s.stellen {
            if !stellen.iter().any(|x| x.durchgang.key == *k) {
                let leitung = k.split('/').nth(1).unwrap_or(k);
                out.push(format!(
                    "{}: Leitung {leitung} läuft dort nicht mehr durch die Abschnittsgrenze.",
                    s.titel()
                ));
            }
        }
    }
    out
}

/// Änderung an den Abschottungen, für Fenster und Agent gleich.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "art", deny_unknown_fields)]
pub(crate) enum Vorgang {
    Anlegen {
        bezeichnung: String,
        stellen: BTreeSet<String>,
    },
    Umbenennen {
        schott: u32,
        bezeichnung: String,
    },
    Entfernen {
        schott: u32,
    },
    /// Stellen aufnehmen. Eine Stelle aus einer anderen Abschottung wechselt.
    Zuordnen {
        schott: u32,
        stellen: BTreeSet<String>,
    },
    Loesen {
        stellen: BTreeSet<String>,
    },
    Nachweisen {
        schott: u32,
        wert: Wert,
    },
    NachweisEntfernen {
        schott: u32,
    },
    /// Vermerk einer Fachperson. Der Agent darf ihn nicht eintragen.
    Pruefen {
        schott: u32,
        person: String,
        datum: String,
        #[serde(default)]
        vermerk: String,
    },
}

fn finde(schotts: &mut Schotts, id: u32) -> R<&mut Schott> {
    schotts
        .get_mut(&id)
        .ok_or_else(|| format!("Abschottung AS {id} gibt es nicht."))
}

impl Vorgang {
    pub(super) fn anwenden(&self, schotts: &mut Schotts, doc: &Doc, book: &Book) -> R<String> {
        let alle = || {
            let g = super::ableiten(doc, book);
            stellen(doc, book, &g)
        };
        let vorhanden = |neu: &BTreeSet<String>| -> R<()> {
            let alle = alle();
            if neu.is_empty() {
                return Err("Mindestens eine Durchdringung wählen.".into());
            }
            for k in neu {
                if !alle.iter().any(|s| s.durchgang.key == *k) {
                    return Err("Eine gewählte Durchdringung gibt es nicht mehr.".into());
                }
            }
            Ok(())
        };
        Ok(match self {
            Self::Anlegen {
                bezeichnung,
                stellen,
            } => {
                vorhanden(stellen)?;
                loesen(schotts, stellen);
                let s = Schott {
                    id: schotts.keys().next_back().map_or(1, |k| k + 1),
                    bezeichnung: bezeichnung.trim().into(),
                    nachweis: None,
                    stellen: stellen.clone(),
                    pruefung: None,
                };
                let t = format!("{} angelegt · {} Durchdringungen", s.titel(), stellen.len());
                schotts.insert(s.id, s);
                t
            }
            Self::Umbenennen {
                schott,
                bezeichnung,
            } => {
                let s = finde(schotts, *schott)?;
                s.bezeichnung = bezeichnung.trim().into();
                format!("Abschottung heißt jetzt {}", s.titel())
            }
            Self::Entfernen { schott } => {
                finde(schotts, *schott)?;
                schotts.remove(schott);
                format!("Abschottung AS {schott} entfernt")
            }
            Self::Zuordnen { schott, stellen } => {
                finde(schotts, *schott)?;
                vorhanden(stellen)?;
                loesen(schotts, stellen);
                let s = finde(schotts, *schott)?;
                s.stellen.extend(stellen.iter().cloned());
                format!(
                    "{} · {} Durchdringungen zugeordnet",
                    s.titel(),
                    stellen.len()
                )
            }
            Self::Loesen { stellen } => {
                let n = loesen(schotts, stellen);
                if n == 0 {
                    return Err("Keine dieser Durchdringungen hat eine Abschottung.".into());
                }
                format!("{n} Durchdringungen aus ihrer Abschottung gelöst")
            }
            Self::Nachweisen { schott, wert } => {
                wert.pruefe()?;
                let s = finde(schotts, *schott)?;
                s.nachweis = Some(wert.clone());
                format!("{} · {} · {}", s.titel(), wert.anzeige(), wert.herkunft())
            }
            Self::NachweisEntfernen { schott } => {
                let s = finde(schotts, *schott)?;
                s.nachweis.take().ok_or("Der Nachweis ist bereits offen.")?;
                format!("{} · Nachweis entfernt", s.titel())
            }
            Self::Pruefen {
                schott,
                person,
                datum,
                vermerk,
            } => {
                let alle = alle();
                let s = finde(schotts, *schott)?;
                if s.nachweis.is_none() {
                    return Err(format!(
                        "{}: Vor der Fachprüfung den Nachweis eintragen.",
                        s.kennung()
                    ));
                }
                if s.stellen.is_empty()
                    || s.stellen
                        .iter()
                        .any(|k| !alle.iter().any(|x| x.durchgang.key == *k))
                {
                    return Err(format!(
                        "{}: Zuerst die zugeordneten Durchdringungen berichtigen.",
                        s.kennung()
                    ));
                }
                s.pruefung = Some(Fachpruefung {
                    person: person.trim().into(),
                    datum: datum.trim().into(),
                    vermerk: vermerk.trim().into(),
                    stand: stand(s, &alle),
                });
                format!("{} fachlich geprüft durch {}", s.titel(), person.trim())
            }
        })
    }
}

fn loesen(schotts: &mut Schotts, stellen: &BTreeSet<String>) -> usize {
    let mut n = 0;
    for s in schotts.values_mut() {
        for k in stellen {
            n += usize::from(s.stellen.remove(k));
        }
    }
    n
}

const NAME: (&str, u32) = ("Abschottungen der Leitungsdurchgänge", 1);
const REGEL: (&str, &str) = (
    "KIONOV.plan Zahlenvergleich ohne Aussage zur Zulässigkeit",
    "BRA-04/1",
);
pub(super) const VERFAHREN: Verfahren = Verfahren {
    name: NAME.0,
    version: NAME.1,
    rechne,
};

/// Rechenschritt nur, wenn es Abschottungen gibt. Sonst bleibt das Modell
/// aus BRA-01 unverändert.
pub(super) fn schritt(stellen: &[Stelle], book: &Book, m: &mut Rechenmodell) {
    let b = &book.brandschutz;
    if b.schotts.is_empty() {
        return;
    }
    let mut e = Vec::new();
    for s in stellen {
        let id = kurz(&s.durchgang.key);
        let objekt = super::rechenstand::objekt(&s.durchgang.key);
        let mut dazu = |name: &str, art, wert: f64, einheit: &str, stand: &str| {
            let key = format!("abschottung/{id}/{name}");
            m.eingabe(
                key.clone(),
                Eingabe::neu(art, wert, einheit, &objekt, stand),
            );
            e.push(key);
        };
        let schott = s.schott.and_then(|id| b.schotts.get(&id));
        let zahl = f64::from(u8::from(schott.is_some()));
        dazu("zugeordnet", Art::Geometrie, zahl, "1", "abgeleitet");
        if let Some(w) = &s.anforderung {
            dazu(
                "anforderung",
                Art::Randbedingung,
                w.minuten,
                "min",
                &w.herkunft(),
            );
        }
        if let Some(w) = schott.and_then(|x| x.nachweis.as_ref()) {
            dazu("vorhanden", Art::Kennwert, w.minuten, "min", &w.herkunft());
        }
        let fertig = f64::from(u8::from(s.maengel.is_empty()));
        dazu(
            "abgeschlossen",
            Art::Annahme,
            fertig,
            "1",
            "Angaben im Projekt",
        );
    }
    m.schritt(
        "abschottungen",
        NAME,
        REGEL,
        e,
        &[
            ("stellen", "1"),
            ("ohne_abschottung", "1"),
            ("nachweis_kleiner", "1"),
            ("offen", "1"),
        ],
    );
}

fn rechne(w: &Werte) -> R<Ausgabe> {
    let mut a = Ausgabe::default();
    let (mut n, mut ohne, mut kleiner, mut offen) = (0., 0., 0., 0.);
    for k in w.schluessel() {
        let Some(teil) = k.strip_suffix("/zugeordnet") else {
            continue;
        };
        n += 1.;
        ohne += 1. - w.get(k, "1")?;
        offen += 1. - w.get(&format!("{teil}/abgeschlossen"), "1")?;
        let soll = w.optional(&format!("{teil}/anforderung"), "min")?;
        let ist = w.optional(&format!("{teil}/vorhanden"), "min")?;
        if let (Some(soll), Some(ist)) = (soll, ist) {
            a.zwischenwert(&format!("{teil}/reserve"), ist - soll, "min");
            if ist < soll {
                kleiner += 1.;
            }
        }
    }
    a.wert("stellen", n)
        .wert("ohne_abschottung", ohne)
        .wert("nachweis_kleiner", kleiner)
        .wert("offen", offen);
    Ok(a)
}
