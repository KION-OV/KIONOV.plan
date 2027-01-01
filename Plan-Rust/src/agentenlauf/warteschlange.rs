//! Warteschlange mit Abhängigkeiten. Hier steht, was mit einer Aufgabe
//! geschieht, wenn sich ihre Werte ändern oder ein Lauf endet. Kein Zugriff auf
//! Projekt oder Oberfläche.
use super::{lauf::Arbeiter, unterschied, Anfrage, Arbeit, Aufgabe, Gelesen, Vorschlag, LAEUFE, R};
use crate::lokal::Backend;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

/// Wie weit eine Aufgabe ist. Ob gerade jemand daran arbeitet, sagt
/// [`Eintrag::arbeiter`].
pub(super) enum Phase {
    /// Wartet auf ihren Lauf oder auf andere Aufgaben.
    Wartet,
    /// Wartet auf das Sprachmodell.
    Anfragen(Vec<Anfrage>),
    Antworten(Vec<String>),
    /// Ausgearbeitet, noch ohne Prüfschritt.
    Pruefen(Box<Vorschlag>),
    /// Geprüft, liegt in der Mappe.
    Vorschlag(Box<Vorschlag>),
    /// Offene Frage mit Grund.
    Frage(String),
}
pub(super) enum Ertrag {
    Arbeit(Arbeit),
    Antworten(Vec<String>, Option<Arc<Backend>>),
    /// Nach dem Prüfschritt, mit allen gelesenen Werten samt Bezugsbauteil.
    Geprueft(Box<Vorschlag>, Gelesen),
}
impl From<Vorschlag> for Ertrag {
    fn from(v: Vorschlag) -> Self {
        Self::Arbeit(Arbeit::Vorschlag(v))
    }
}

pub(super) struct Eintrag {
    pub aufgabe: Aufgabe,
    pub gelesen: Gelesen,
    pub phase: Phase,
    /// Begonnene Läufe zu dieser Aufgabe.
    pub laeufe: u32,
    /// Neu mit jedem Lauf. Antworten zu einem früheren Lauf fallen so heraus.
    pub nummer: u64,
    /// Warum die Aufgabe neu begonnen hat.
    pub anlass: Option<String>,
    /// Woran der vorige Lauf gescheitert ist.
    pub hinweis: Option<String>,
    pub arbeiter: Option<Arbeiter<Ertrag>>,
}
impl Eintrag {
    pub fn vorschlag(&self) -> Option<&Vorschlag> {
        match &self.phase {
            Phase::Vorschlag(v) => Some(v),
            _ => None,
        }
    }
    pub fn frage(&self) -> Option<&str> {
        match &self.phase {
            Phase::Frage(t) => Some(t),
            _ => None,
        }
    }
    /// Noch in Arbeit, also weder Vorschlag noch Frage.
    pub fn offen(&self) -> bool {
        !matches!(self.phase, Phase::Vorschlag(_) | Phase::Frage(_))
    }
    /// Bezugsbauteil, dessen Werte in [`Eintrag::gelesen`] schon enthalten sind.
    pub fn bezug(&self) -> Option<u32> {
        match &self.phase {
            Phase::Vorschlag(v) => v.bezug,
            _ => None,
        }
    }
    /// Von vorn oder, nach dem letzten erlaubten Lauf, zur offenen Frage.
    fn nochmal(&mut self, grund: String, frage: String) {
        self.arbeiter = None;
        self.phase = if self.laeufe < LAEUFE { Phase::Wartet } else { Phase::Frage(frage) };
        self.anlass = Some(grund);
    }
    /// Der Lauf ist zu Ende.
    pub fn ergebnis(&mut self, r: R<Ertrag>) {
        self.arbeiter = None;
        match r {
            Ok(Ertrag::Arbeit(Arbeit::Vorschlag(v))) => self.phase = Phase::Pruefen(Box::new(v)),
            Ok(Ertrag::Arbeit(Arbeit::Anfragen(a))) => self.phase = Phase::Anfragen(a),
            Ok(Ertrag::Arbeit(Arbeit::Frage(t))) => self.phase = Phase::Frage(t),
            Ok(Ertrag::Antworten(a, _)) => self.phase = Phase::Antworten(a),
            Ok(Ertrag::Geprueft(v, gelesen)) => {
                self.phase = Phase::Vorschlag(v);
                self.gelesen = gelesen;
                self.hinweis = None;
            }
            Err(e) => {
                self.nochmal(format!("Erster Versuch: {e}"), e.clone());
                self.hinweis = Some(e);
            }
        }
    }
}

/// Von Hand abgelehnt. Kommt erst mit anderen Werten wieder.
pub(super) struct Abgelehnt {
    pub aufgabe: Aufgabe,
    gelesen: Gelesen,
    bezug: Option<u32>,
}

#[derive(Default)]
pub(super) struct Warteschlange {
    pub eintraege: Vec<Eintrag>,
    pub abgelehnt: Vec<Abgelehnt>,
    zaehler: u64,
}
impl Warteschlange {
    pub fn leer(&self) -> bool {
        self.eintraege.is_empty() && self.abgelehnt.is_empty()
    }
    pub fn finde(&self, schluessel: &str) -> Option<&Eintrag> {
        self.eintraege.iter().find(|e| e.aufgabe.schluessel == schluessel)
    }
    pub fn finde_mut(&mut self, schluessel: &str) -> Option<&mut Eintrag> {
        self.eintraege.iter_mut().find(|e| e.aufgabe.schluessel == schluessel)
    }
    /// Bezugsbauteile, die der nächste Abgleich mitlesen muss.
    pub fn bezuege(&self) -> BTreeMap<String, u32> {
        let offen = self.eintraege.iter().map(|e| (&e.aufgabe, e.bezug()));
        let weg = self.abgelehnt.iter().map(|a| (&a.aufgabe, a.bezug));
        offen.chain(weg).filter_map(|(a, b)| Some((a.schluessel.clone(), b?))).collect()
    }

    /// Vergleicht mit den offenen Aufgaben am heutigen Stand. `bezuege` sind die
    /// Bezugsbauteile, die dabei gelesen wurden. `false`, wenn inzwischen ein
    /// Vorschlag mit neuem Bezug dazukam und der Abgleich noch einmal nötig ist.
    pub fn abgleichen(&mut self, liste: Vec<(Aufgabe, Gelesen)>, bezuege: &BTreeMap<String, u32>) -> bool {
        let da: BTreeSet<&str> = liste.iter().map(|(a, _)| a.schluessel.as_str()).collect();
        self.eintraege.retain(|e| da.contains(e.aufgabe.schluessel.as_str()));
        self.abgelehnt.retain(|e| da.contains(e.aufgabe.schluessel.as_str()));
        let mut vollstaendig = true;
        let mut neu = Vec::new();
        for (aufgabe, gelesen) in liste {
            let bezug = bezuege.get(&aufgabe.schluessel).copied();
            if let Some(i) = self.abgelehnt.iter().position(|a| a.aufgabe.schluessel == aufgabe.schluessel) {
                if self.abgelehnt[i].bezug != bezug {
                    vollstaendig = false;
                    continue;
                }
                if self.abgelehnt[i].gelesen == gelesen {
                    continue;
                }
                self.abgelehnt.remove(i);
            }
            let Some(e) = self.finde_mut(&aufgabe.schluessel) else {
                neu.push(Eintrag {
                    aufgabe,
                    gelesen,
                    phase: Phase::Wartet,
                    laeufe: 0,
                    nummer: 0,
                    anlass: None,
                    hinweis: None,
                    arbeiter: None,
                });
                continue;
            };
            let neu_blockiert = !aufgabe.abhaengig_von.is_empty() && e.aufgabe.abhaengig_von != aufgabe.abhaengig_von;
            e.aufgabe = aufgabe;
            if neu_blockiert {
                e.arbeiter = None;
                e.phase = Phase::Wartet;
                e.laeufe = 0;
            }
            if e.bezug() != bezug {
                vollstaendig = false;
                continue;
            }
            if e.gelesen == gelesen {
                continue;
            }
            let was = unterschied(&e.gelesen, &gelesen);
            e.gelesen = gelesen;
            if e.laeufe > 0 {
                e.hinweis = None;
                e.nochmal(
                    format!("Neu vorbereitet: {was}."),
                    format!("Die Werte haben sich nach {LAEUFE} Läufen noch einmal geändert: {was}."),
                );
            }
        }
        self.eintraege.extend(neu);
        // Was ein Planblatt sperrt, kommt zuerst. Sonst gilt die Reihenfolge der Quelle.
        self.eintraege.sort_by_key(|e| !e.aufgabe.sperrt_blatt);
        self.kreise_melden();
        vollstaendig
    }

    /// Aufgaben, die über andere von sich selbst abhängen, kommen nie an die Reihe.
    fn kreise_melden(&mut self) {
        let von: BTreeMap<&str, &[String]> =
            self.eintraege.iter().map(|e| (e.aufgabe.schluessel.as_str(), e.aufgabe.abhaengig_von.as_slice())).collect();
        let im_kreis = |start: &str| {
            let mut stapel: Vec<&str> = von[start].iter().map(String::as_str).collect();
            let mut gesehen = BTreeSet::new();
            while let Some(k) = stapel.pop() {
                if k == start {
                    return true;
                }
                if gesehen.insert(k) {
                    stapel.extend(von.get(k).into_iter().flat_map(|v| v.iter()).map(String::as_str));
                }
            }
            false
        };
        let kreis: Vec<bool> = self.eintraege.iter().map(|e| im_kreis(&e.aufgabe.schluessel)).collect();
        for (e, _) in self.eintraege.iter_mut().zip(kreis).filter(|(e, k)| *k && matches!(e.phase, Phase::Wartet)) {
            e.phase = Phase::Frage("Diese Aufgabe wartet über andere Aufgaben auf sich selbst. Bitte von Hand beginnen.".into());
        }
    }

    /// Aufgaben, die noch vor dieser erledigt sein müssen.
    pub fn wartet_auf(&self, a: &Aufgabe) -> Vec<&Aufgabe> {
        if a.abhaengig_von.is_empty() { return Vec::new(); }
        let offen = self.eintraege.iter().map(|e| &e.aufgabe).chain(self.abgelehnt.iter().map(|e| &e.aufgabe));
        offen.filter(|o| a.abhaengig_von.contains(&o.schluessel)).collect()
    }
    /// Nächste Aufgabe, an der sofort gearbeitet werden kann.
    pub fn naechste(&self) -> Option<usize> {
        self.eintraege.iter().position(|e| {
            e.arbeiter.is_none()
                && match e.phase {
                    Phase::Wartet => self.wartet_auf(&e.aufgabe).is_empty(),
                    Phase::Antworten(_) | Phase::Pruefen(_) => true,
                    _ => false,
                }
        })
    }
    pub fn neue_nummer(&mut self) -> u64 {
        self.zaehler += 1;
        self.zaehler
    }
    /// Beendet laufende Arbeit. Ein so unterbrochener Lauf zählt nicht.
    pub fn anhalten(&mut self) {
        for e in &mut self.eintraege {
            if e.arbeiter.take().is_some() && matches!(e.phase, Phase::Wartet) {
                e.laeufe = e.laeufe.saturating_sub(1);
            }
        }
    }
    pub fn ablehnen(&mut self, schluessel: &str) {
        if let Some(i) = self.eintraege.iter().position(|e| e.aufgabe.schluessel == schluessel) {
            let e = self.eintraege.remove(i);
            let bezug = e.bezug();
            self.abgelehnt.push(Abgelehnt { aufgabe: e.aufgabe, gelesen: e.gelesen, bezug });
        }
    }
    /// Beginnt eine Aufgabe auf Wunsch noch einmal von vorn.
    pub fn erneut(&mut self, schluessel: &str) {
        if let Some(e) = self.finde_mut(schluessel) {
            e.arbeiter = None;
            (e.phase, e.laeufe, e.anlass, e.hinweis) = (Phase::Wartet, 0, None, None);
        }
    }
}
