//! Lastpfade: Zustand jedes Tragteils, Befunde mit Ort und der Weg bis zur
//! Gründung. Grundlage ist die Kontaktsuche in `kontakt`.
use super::bauteile::{Art, Bauteil, Form, Modell};
use super::geometrie::{huelle, offene, stab_getragen, tiefe_in, Strecke};
use super::kontakt::{Auflager, Bereich, Suche};
use crate::kern::Pt;
use std::collections::BTreeSet;

mod fall;
mod ordnen;
use fall::Fall;
use ordnen::{kreise, zusammenfassen};

/// Kürzere offene Stücke zählen nicht, in Metern. Festlegung des Programms.
pub(super) const LUECKE: f64 = 0.01;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Befundart {
    /// Unter dem Bauteil liegt nichts Tragendes.
    Fehlt,
    /// Das Bauteil steht auf einer Decke ohne Träger, Wand oder Stütze darunter.
    OhneUnterzug,
    /// Das nächste Auflager liegt seitlich daneben.
    Versetzt,
    /// Das Auflager liegt an der richtigen Stelle, endet aber zu tief.
    Hoehenluecke,
    /// Auflager vorhanden, aber alle auf einer Seite der Mitte.
    Einseitig,
    /// Unterstes Bauteil ohne zugeordnete Gründung.
    Gruendung,
    /// Bauteile stützen sich nur gegenseitig.
    Kreis,
    /// Der Pfad hängt an einer Wand ohne Angabe zur Tragfunktion.
    Ungeklaert,
}
impl Befundart {
    pub fn titel(self) -> &'static str {
        match self {
            Self::Fehlt => "Auflager fehlt",
            Self::OhneUnterzug => "Auf Decke ohne Unterzug",
            Self::Versetzt => "Auflager versetzt",
            Self::Hoehenluecke => "Auflager endet zu tief",
            Self::Einseitig => "Auflager nur auf einer Seite",
            Self::Gruendung => "Gründung fehlt",
            Self::Kreis => "Pfad ohne Ende",
            Self::Ungeklaert => "Wand ungeklärt",
        }
    }
    pub fn unterbrechung(self) -> bool {
        self != Self::Ungeklaert
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Befund {
    /// Laufende Nummer, getrennt nach Unterbrechung (U) und offen (O).
    pub nr: usize,
    pub art: Befundart,
    pub teil: usize,
    pub ebene: usize,
    pub ort: Pt,
    /// Absolute Höhe der Stelle in Metern.
    pub z: f64,
    /// Länge ohne Auflager in Metern, nur bei Wänden und Dachkanten.
    #[cfg_attr(not(test), allow(dead_code))]
    pub laenge: Option<f64>,
    /// Seitlicher Versatz oder Höhenabstand in Metern.
    #[cfg_attr(not(test), allow(dead_code))]
    pub versatz: Option<f64>,
    /// Beteiligte Auflager: das nächste oder die ungeklärten Wände.
    pub andere: Vec<usize>,
    pub text: String,
}
impl Befund {
    pub fn kennung(&self) -> String {
        let art = if self.art.unterbrechung() { 'U' } else { 'O' };
        format!("{art}{}", self.nr)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Zustand {
    Getragen,
    /// Reicht nur, wenn eine ungeklärte Wand trägt.
    Ungeklaert,
    Unterbrochen,
}

/// Ergebnis für ein Tragteil.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Stand {
    pub auflager: Vec<Auflager>,
    pub zustand: Zustand,
    /// Der Pfad erreicht die Gründung.
    pub gegruendet: bool,
    /// Nächstes versetztes Auflager einer Stütze in Metern.
    pub naechstes: Option<f64>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Lastbild {
    pub modell: Modell,
    pub staende: Vec<Stand>,
    pub befunde: Vec<Befund>,
}
impl Lastbild {
    /// Alle Bauteile, über die `teil` seine Last weitergibt, von oben nach
    /// unten. Beginnt mit `teil`.
    pub fn pfad(&self, teil: usize) -> Vec<usize> {
        let mut weg = Vec::new();
        if teil >= self.staende.len() {
            return weg;
        }
        let mut gesehen = BTreeSet::from([teil]);
        weg.push(teil);
        let mut n = 0;
        while n < weg.len() {
            for a in &self.staende[weg[n]].auflager {
                if self.modell.teile[a.teil].geklaert && gesehen.insert(a.teil) {
                    weg.push(a.teil);
                }
            }
            n += 1;
        }
        weg
    }
    /// Getragen, aber weiter unten endet der Pfad.
    pub fn folge(&self, teil: usize) -> bool {
        let s = &self.staende[teil];
        s.zustand == Zustand::Getragen && !s.gegruendet
    }
}

/// Genügen die Auflager, die `zaehlt` zulässt?
fn genuegt(t: &Bauteil, auflager: &[Auflager], zaehlt: impl Fn(usize) -> bool) -> bool {
    if t.art.gruendung() {
        return true;
    }
    let zaehlt = &zaehlt;
    let liste = || auflager.iter().filter(move |a| zaehlt(a.teil));
    match t.form {
        Form::Punkt(_) => liste().next().is_some(),
        Form::Flaeche { mitte, .. } => schwerpunktlage(mitte, liste()).is_some_and(|d| d > 0.),
        Form::Linie { .. } => {
            let s: Vec<Strecke> = liste().flat_map(|a| a.strecken.iter().copied()).collect();
            if t.art.stab() {
                stab_getragen(t.laenge(), &s, LUECKE)
            } else {
                !s.is_empty() && offene(t.laenge(), &s, LUECKE).is_empty()
            }
        }
    }
}

/// Abstand des Schwerpunkts zum Rand der Fläche, die die Auflager
/// aufspannen. Positiv heißt innen. `None` ohne Auflager.
pub(super) fn schwerpunktlage<'a>(
    mitte: Pt,
    auflager: impl Iterator<Item = &'a Auflager>,
) -> Option<f64> {
    let punkte: Vec<Pt> = auflager.flat_map(|a| a.flaeche.iter().copied()).collect();
    (!punkte.is_empty()).then(|| tiefe_in(&huelle(&punkte), mitte))
}

pub(crate) fn verfolgen(modell: Modell, weite: f64) -> Lastbild {
    let suche = Suche::neu(&modell);
    let n = modell.teile.len();
    let bereiche: Vec<Bereich> = (0..n).map(|i| suche.bereich(i)).collect();
    let mut staende = Vec::with_capacity(n);
    let mut befunde = Vec::new();
    let mut hinweise = Vec::new();
    for i in 0..n {
        let t = suche.teil(i);
        let auflager: Vec<Auflager> = if t.art.gruendung() {
            // Bodenplatte auf Fundament: nur zur Anzeige des Wegs.
            suche
                .auflager(i, &bereiche[i])
                .into_iter()
                .filter(|a| suche.teil(a.teil).art == Art::Fundament && t.art == Art::Bodenplatte)
                .collect()
        } else {
            suche.auflager(i, &bereiche[i])
        };
        let fall = Fall {
            suche: &suche,
            i,
            t,
            bereich: &bereiche[i],
            auflager: &auflager,
            weite,
        };
        let zustand = if !t.geklaert {
            // Eine Wand ohne Angabe wird nicht verfolgt. Sie steht in der
            // Liste der offenen Angaben.
            Zustand::Ungeklaert
        } else if genuegt(t, &auflager, |j| suche.teil(j).geklaert) {
            fall.hinweise(&mut hinweise);
            Zustand::Getragen
        } else if genuegt(t, &auflager, |_| true) {
            befunde.extend(fall.ungeklaert());
            Zustand::Ungeklaert
        } else {
            befunde.extend(fall.unterbrochen());
            Zustand::Unterbrochen
        };
        let naechstes = fall.naechstes_einer_stuetze();
        staende.push(Stand {
            auflager,
            zustand,
            gegruendet: t.art.gruendung(),
            naechstes,
        });
    }
    // Von der Gründung nach oben: Ein Bauteil ist angeschlossen, wenn die
    // bereits angeschlossenen Auflager allein genügen.
    loop {
        let neu: Vec<usize> = (0..n)
            .filter(|&i| {
                let s = &staende[i];
                !s.gegruendet
                    && s.zustand == Zustand::Getragen
                    && genuegt(&modell.teile[i], &s.auflager, |j| staende[j].gegruendet)
            })
            .collect();
        if neu.is_empty() {
            break;
        }
        for i in neu {
            staende[i].gegruendet = true;
        }
    }
    let mut bild = Lastbild {
        modell,
        staende,
        befunde,
    };
    kreise(&mut bild);
    zusammenfassen(&mut bild);
    bild.modell.hinweise.extend(hinweise);
    bild
}
