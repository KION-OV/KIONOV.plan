//! EUR-08 · Auflagen, Grenzen und Ausnahmen an die gemeinsamen Grundlagen des
//! Projekts binden.
//!
//! Eine Grundlage zählt nur, wenn ihre Quelle vollständig ist, ihr Gebiet jedes
//! Flurstück des Baugrundstücks umfasst und sie am Stichtag gilt. Sonst bleibt
//! die Prüfung offen. Eine Ausnahme ist eine Entscheidung für genannte
//! Flurstücke und wirkt auf keinem anderen.
use super::*;
use crate::regelwerk::grundlage::{Bindung, Bindungsstand, Grundlagenart};
use crate::regelwerk::{Regelwerk, RuleProfile};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Ergebnis {
    Erteilt,
    Abgelehnt,
}
/// Entscheidung über eine Ausnahme. Der Beleg steht bei der Ausnahme, ein
/// Bescheid aus den Grundlagen des Projekts zusätzlich hier.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Entscheidung {
    pub ergebnis: Ergebnis,
    /// Behörde oder Person, die entschieden hat.
    pub durch: String,
    pub datum: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bescheid: Option<Bindung>,
}
impl Entscheidung {
    pub(super) fn pruefen(&self) -> R<()> {
        text(&self.durch, 96, "Wer über die Ausnahme entschieden hat,")?;
        if self.datum.is_empty() {
            return Err("Das Datum der Entscheidung fehlt.".into());
        }
        stand_pruefen(&self.datum, "Datum der Entscheidung")?;
        self.bescheid.as_ref().map_or(Ok(()), Bindung::pruefe)
    }
    pub(crate) fn text(&self) -> String {
        let was = match self.ergebnis {
            Ergebnis::Erteilt => "Erteilt",
            Ergebnis::Abgelehnt => "Abgelehnt",
        };
        format!("{was} am {} durch {}", self.datum, self.durch)
    }
}

/// Grundlage der Grundstücksgrenzen zusammen mit dem Kataster, für das sie
/// eingetragen wurde.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Grenzbezug {
    pub grundlage: Bindung,
    /// Prüfsumme der eingelesenen Katasterdatei.
    pub kataster: String,
}

/// Verweis auf eine gewählte Grundlage für den Verlauf der Grenzen.
pub(crate) fn grenzen_binden(r: &Regelwerk, kennung: &str) -> R<Bindung> {
    let b = Bindung::an(r, kennung)?;
    match b.profil_in(r) {
        Some(p) if p.art == Some(Grundlagenart::Grenzen) => Ok(b),
        _ => Err(format!("„{}“ ist keine Grundlage für Grundstücksgrenzen.", b.name(r))),
    }
}

/// Was an den Grundlagen einer Auflage fehlt oder veraltet ist.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Belege {
    pub offen: Vec<String>,
    pub veraltet: Vec<String>,
}
impl Belege {
    /// Prüft eine Bindung. `genannt` heißt, dass die Meldung zum veralteten
    /// Wert schon beim Wert selbst entsteht.
    fn aufnehmen(&mut self, b: &Bindung, r: &Regelwerk, bezug: &regelwerk::Projektbezug, namen: &[String], genannt: bool) {
        match b.stand(r) {
            Bindungsstand::Aktuell => {
                if let Some(p) = b.profil_in(r) {
                    for t in p.luecken(bezug, namen) {
                        merken(&mut self.offen, t);
                    }
                }
            }
            Bindungsstand::Veraltet(t) => {
                if !genannt {
                    merken(&mut self.offen, t.clone());
                }
                merken(&mut self.veraltet, t);
            }
            Bindungsstand::Fehlt(t) => {
                if !genannt {
                    merken(&mut self.offen, t);
                }
            }
        }
    }
}
fn merken(ziel: &mut Vec<String>, t: String) {
    if !ziel.contains(&t) {
        ziel.push(t);
    }
}

impl Auflage {
    /// Ausgaben, auf die sich die Werte beziehen, ohne Wiederholung.
    fn wertbindungen(&self) -> BTreeSet<Bindung> {
        self.angaben().map(|(_, w)| Bindung { profil: w.profil.clone(), fassung: w.fassung.clone(), inhalt: w.inhalt.clone() }).collect()
    }
    /// Alle Verweise der Auflage auf Grundlagen.
    pub(crate) fn bindungen(&self) -> BTreeSet<Bindung> {
        self.wertbindungen().into_iter().chain(self.grundlage.clone()).collect()
    }
    pub(crate) fn veraltet(&self, r: &Regelwerk) -> bool {
        self.bindungen().iter().any(|b| matches!(b.stand(r), Bindungsstand::Veraltet(_)))
    }
    /// Dieselbe Auflage auf der jetzt gewählten Ausgabe. Vorher muss jemand
    /// alle Werte mit dieser Ausgabe verglichen haben.
    pub(crate) fn nachgefuehrt(&self, r: &Regelwerk) -> R<Self> {
        let mut a = self.clone();
        for w in a.wert.iter_mut().chain(&mut a.mindest).chain(a.ansaetze.values_mut().map(ansatz::Ansatz::quelle_mut)) {
            let b = Bindung::an(r, &w.profil)?;
            if b.fassung != w.fassung {
                w.stand = b.fassung.clone();
            }
            (w.fassung, w.inhalt) = (b.fassung, b.inhalt);
        }
        if let Some(b) = &mut a.grundlage {
            *b = Bindung::an(r, &b.profil)?;
        }
        Ok(a)
    }
    /// Hängt das Ergebnis vom Verlauf der Grundstücksgrenzen ab?
    fn braucht_grenzen(&self) -> bool {
        matches!(self.art, Art::Grenzabstand | Art::Abstandsflaeche | Art::Grundflaechenzahl | Art::Geschossflaechenzahl)
    }
    pub(super) fn belege(&self, g: &Grundstueck, r: &Regelwerk) -> Belege {
        let namen = g.baugrundstueck();
        let mut out = Belege::default();
        for b in self.wertbindungen() {
            out.aufnehmen(&b, r, &r.bezug, namen, true);
        }
        if !self.verlauf.is_empty() {
            match &self.grundlage {
                Some(b) => out.aufnehmen(b, r, &r.bezug, namen, false),
                None => out.offen.push("Der Verlauf ist noch keiner Grundlage des Projekts zugeordnet".into()),
            }
        }
        if let Some(x) = g.auflagen.grenzen.as_ref().filter(|_| self.braucht_grenzen()) {
            out.aufnehmen(&x.grundlage, r, &r.bezug, namen, false);
            if g.kataster.as_ref().is_none_or(|k| k.quelle.pruefsumme != x.kataster) {
                merken(&mut out.offen, NEUES_KATASTER.into());
                merken(&mut out.veraltet, NEUES_KATASTER.into());
            }
        }
        out
    }
}
const NEUES_KATASTER: &str = "Das Kataster wurde neu eingelesen. Die Grundlage der Grenzen gehört zum früheren Stand";

impl Ausnahme {
    /// Umfasst die Entscheidung jedes dieser Flurstücke?
    pub(crate) fn umfasst(&self, namen: &[String]) -> bool {
        !namen.is_empty() && namen.iter().all(|n| self.flurstuecke.contains(n))
    }
    /// Zugelassener Wert oder der Grund, warum die Ausnahme hier nicht wirkt.
    pub(crate) fn wirkung(&self, r: &Regelwerk, namen: &[String]) -> R<f64> {
        let fehlt = self.fehlt();
        if !fehlt.is_empty() {
            return Err(format!("Die Ausnahme ist nicht vollständig belegt und wirkt nicht. Es fehlt {}", fehlt.join(" und ")));
        }
        if !self.umfasst(namen) {
            let andere: Vec<&str> = namen.iter().filter(|n| !self.flurstuecke.contains(n)).map(String::as_str).collect();
            return Err(format!("Die Ausnahme gilt nur für {}, nicht für {}", self.flurstuecke.join(", "), andere.join(", ")));
        }
        if let Some(e) = &self.entscheidung {
            if e.ergebnis == Ergebnis::Abgelehnt {
                return Err(format!("Die Ausnahme wirkt nicht. {}", e.text()));
            }
            if let Some(b) = &e.bescheid {
                let mut x = Belege::default();
                x.aufnehmen(b, r, &r.bezug, namen, false);
                if let Some(t) = x.offen.into_iter().next() {
                    return Err(format!("Die Ausnahme wirkt nicht. {t}"));
                }
            }
        }
        self.wert.ok_or_else(|| "Der zugelassene Wert fehlt".into())
    }
}
impl Auflagen {
    /// Ausnahme für diese Hauslage. Eine, die alle Flurstücke umfasst, geht
    /// vor. Sonst zeigt die Prüfung, warum eine andere nicht wirkt.
    pub(super) fn ausnahme_fuer(&self, auflage: &str, hauslage: &str, unten: bool, namen: &[String]) -> Option<&Ausnahme> {
        let mut alle = self.ausnahmen.iter().filter(|x| x.gleiche(auflage, hauslage, unten));
        let erste = alle.clone().next();
        alle.find(|x| x.umfasst(namen)).or(erste)
    }
}

// ------------------------------------------------------------ Übersicht

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Zustand {
    Belegt,
    /// Eingetragen, aber noch nicht vollständig oder hier nicht gültig.
    Offen,
    Veraltet,
    Fehlt,
    /// Betrifft ein anderes Flurstück.
    Woanders,
}
impl Zustand {
    pub(crate) fn titel(self) -> &'static str {
        match self {
            Self::Belegt => "Belegt",
            Self::Offen => "Unvollständig",
            Self::Veraltet => "Veraltet",
            Self::Fehlt => "Fehlt",
            Self::Woanders => "Gilt hier nicht",
        }
    }
}

/// Eine Zeile unter „Was gilt hier“.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Zeile {
    /// Ohne Art ist es ein Regelprofil, das Auflagen verwenden.
    pub art: Option<Grundlagenart>,
    /// Kennung des Profils. Leer, wenn die Grundlage fehlt.
    pub kennung: String,
    pub titel: String,
    /// Stelle, Fundstelle, Ausgabe, Gültigkeit und Gebiet in Worten.
    pub herkunft: Vec<String>,
    /// Was daraus für das Grundstück eingetragen ist.
    pub vorgaben: Vec<String>,
    pub zustand: Zustand,
    /// Was fehlt oder zu tun ist.
    pub offen: Vec<String>,
}

fn herkunft(p: &RuleProfile) -> Vec<String> {
    let mut out = Vec::new();
    let quelle: Vec<&str> = [&p.quelle.stelle, &p.quelle.fundstelle].into_iter().map(|t| t.trim()).filter(|t| !t.is_empty()).collect();
    if !quelle.is_empty() {
        out.push(quelle.join(" · "));
    }
    let gueltig = match (p.gueltig_ab.as_str(), p.gueltig_bis.as_str()) {
        ("", _) => "Beginn der Gültigkeit offen".to_owned(),
        (ab, "") => format!("gültig ab {ab}"),
        (ab, bis) => format!("gültig {ab} bis {bis}"),
    };
    out.push(format!("Ausgabe {} · {gueltig}", p.fassung));
    let gebiet = p.gebiet.text();
    if !gebiet.is_empty() {
        out.push(format!("Gilt in {gebiet}"));
    }
    if p.beispiel {
        out.push("Erfundenes Beispiel ohne Geltung".into());
    }
    out
}

fn zeile(p: &RuleProfile, r: &Regelwerk, g: &Grundstueck) -> Zeile {
    let namen = g.baugrundstueck();
    let mut z = Zeile { art: p.art, kennung: p.kennung.clone(), titel: p.titel.clone(), herkunft: herkunft(p), vorgaben: vec![], zustand: Zustand::Belegt, offen: vec![] };
    if !namen.is_empty() && !namen.iter().any(|n| p.fuer_flurstueck(n)) {
        z.zustand = Zustand::Woanders;
        return z;
    }
    z.offen = p.luecken(&r.bezug, namen);
    if !z.offen.is_empty() {
        z.zustand = Zustand::Offen;
    }
    let mut alt = Vec::new();
    for a in &g.auflagen.liste {
        let eigene: Vec<Bindung> = a.bindungen().into_iter().filter(|b| b.profil == p.kennung).collect();
        if eigene.is_empty() {
            continue;
        }
        z.vorgaben.push(format!("{}: {}", a.name, pruefung::soll(a)));
        if eigene.iter().any(|b| b.stand(r) != Bindungsstand::Aktuell) {
            alt.push(a.name.as_str());
        }
    }
    let gibt_vor = matches!(p.art, Some(Grundlagenart::Bauordnung | Grundlagenart::Bebauungsplan | Grundlagenart::Auflage));
    if gibt_vor && z.vorgaben.is_empty() {
        z.zustand = Zustand::Offen;
        z.offen.push("Noch keine Vorgabe daraus eingetragen".into());
    }
    if !alt.is_empty() {
        z.zustand = Zustand::Veraltet;
        z.offen.insert(0, format!("Nach einer früheren Ausgabe eingetragen: {}. Mit Ausgabe {} vergleichen", alt.join(", "), p.fassung));
    }
    for x in &g.auflagen.ausnahmen {
        let Some(b) = x.entscheidung.as_ref().and_then(|e| e.bescheid.as_ref()).filter(|b| b.profil == p.kennung) else { continue };
        z.vorgaben.push(format!("Ausnahme von {}", x.wofuer()));
        if b.stand(r) != Bindungsstand::Aktuell {
            z.zustand = Zustand::Veraltet;
            z.offen.insert(0, format!("Die Ausnahme von {} beruht auf einer früheren Ausgabe", x.wofuer()));
        }
    }
    if p.art == Some(Grundlagenart::Grenzen) {
        match g.auflagen.grenzen.as_ref().filter(|x| x.grundlage.profil == p.kennung) {
            None if g.auflagen.grenzen.is_none() => {
                z.zustand = Zustand::Offen;
                z.offen.push("Noch nicht mit dem eingelesenen Kataster verbunden".into());
            }
            None => {}
            Some(x) => {
                let datei = g.kataster.as_ref();
                if x.grundlage.stand(r) != Bindungsstand::Aktuell || datei.is_none_or(|k| k.quelle.pruefsumme != x.kataster) {
                    z.zustand = Zustand::Veraltet;
                    z.offen.push("Kataster oder Ausgabe haben sich geändert. Grenzen neu verbinden".into());
                } else if let Some(k) = datei {
                    z.vorgaben.push(format!("Grenzen aus {}", k.quelle.datei));
                }
            }
        }
    }
    z
}

/// Was auf dem Baugrundstück gilt, woher es kommt und was noch fehlt. Jede Art
/// kommt mindestens einmal vor.
pub(crate) fn uebersicht(r: &Regelwerk, g: &Grundstueck) -> Vec<Zeile> {
    let profile = r.auswahl_profile();
    let mut out = Vec::new();
    for art in Grundlagenart::ALLE {
        let eigene: Vec<Zeile> = profile.iter().filter(|p| p.art == Some(art)).map(|p| zeile(p, r, g)).collect();
        if !eigene.iter().any(|z| z.zustand != Zustand::Woanders) {
            out.push(Zeile {
                art: Some(art),
                kennung: String::new(),
                titel: art.titel().into(),
                herkunft: vec![],
                vorgaben: vec![],
                zustand: Zustand::Fehlt,
                offen: vec![art.fehlt().into()],
            });
        }
        out.extend(eigene);
    }
    // Regelprofile ohne Art, die Auflagen verwenden, auch abgewählte.
    let genutzt: BTreeSet<Bindung> = g.auflagen.liste.iter().flat_map(Auflage::bindungen).collect();
    let mut gesehen = BTreeSet::new();
    for b in &genutzt {
        if !gesehen.insert(b.profil.as_str()) {
            continue;
        }
        match profile.iter().find(|p| p.kennung == b.profil) {
            Some(p) if p.art.is_none() => out.push(zeile(p, r, g)),
            Some(_) => {}
            None => {
                let namen: Vec<&str> = g.auflagen.liste.iter().filter(|a| a.bindungen().iter().any(|x| x.profil == b.profil)).map(|a| a.name.as_str()).collect();
                out.push(Zeile {
                    art: b.profil_in(r).and_then(|p| p.art),
                    kennung: String::new(),
                    titel: b.name(r),
                    herkunft: vec![format!("Ausgabe {}", b.fassung)],
                    vorgaben: vec![],
                    zustand: Zustand::Fehlt,
                    offen: vec![format!("Im Projekt nicht gewählt. Betrifft {}", namen.join(", "))],
                });
            }
        }
    }
    out
}

/// Übersicht in einem Satz.
pub(crate) fn kurzfassung(zeilen: &[Zeile]) -> String {
    let n = |z: Zustand| zeilen.iter().filter(|x| x.zustand == z).count();
    let fehlt = zeilen.iter().filter(|x| x.zustand == Zustand::Fehlt && x.art.is_none_or(Grundlagenart::noetig)).count();
    let mut teile = vec![format!("{} belegt", n(Zustand::Belegt))];
    for (zahl, was) in [(n(Zustand::Veraltet), "veraltet"), (n(Zustand::Offen), "unvollständig"), (fehlt, "fehlt")] {
        if zahl > 0 {
            teile.push(format!("{zahl} {}", if was == "fehlt" && zahl > 1 { "fehlen" } else { was }));
        }
    }
    teile.join(", ")
}
