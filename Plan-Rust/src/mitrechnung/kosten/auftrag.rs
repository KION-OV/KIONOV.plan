//! Die eine Fachoperation für Kostenansätze. Der Bereich „Baukosten“ und der
//! KI-Agent ändern Zuordnungen und Aufschläge nur damit.
use super::{
    katalog::{self, Katalog},
    typ, typtitel, Ansatz, OhneStufe, Preis, Zuordnung,
};
use crate::{
    app::Plan,
    kosten::Costs,
    mitrechnung::{mengenliste::Speicher, Abbruch},
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "vorgang", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Auftrag {
    /// Preispositionen für alle Bauteile dieses Typs.
    Zuordnen { bauteiltyp: String, positionen: Vec<Ansatz> },
    /// Kein eigener Preis für diesen Typ, mit Grund.
    OhnePreis { bauteiltyp: String, grund: String },
    /// Eigene Wahl löschen. Danach gilt wieder der Vorschlag.
    Zuruecksetzen { bauteiltyp: String },
    /// Aufschläge in Prozent. Ohne Wert entfällt der Aufschlag.
    Aufschlaege {
        #[serde(default)]
        nebenkosten: Option<f64>,
        #[serde(default)]
        mehrwertsteuer: Option<f64>,
    },
    /// Bauteile ohne eigene Stufe in Bestandsgeschossen. Ohne Wahl offen.
    OhneStufe {
        #[serde(default)]
        wahl: Option<OhneStufe>,
    },
    /// KOS-05 · Geprüfte Ergebnisse des Preis-Agenten für mehrere Bauteiltypen
    /// mit Begründung. Eine eigene Wahl bleibt bestehen. Als Antwort eines
    /// Sprachmodells ist dieser Vorgang nicht lesbar.
    #[serde(skip)]
    Fuellen { positionen: BTreeMap<String, Vec<Ansatz>>, gruende: BTreeMap<String, String> },
}
/// Kodexe aus Vorschlägen als Bezug, der eine neue Ausgabe übersteht.
fn mit_bezug(positionen: &[Ansatz], k: Option<&Katalog>) -> Result<Vec<Ansatz>, String> {
    let mut liste = positionen.to_vec();
    for a in &mut liste {
        if let Preis::Kodex(kodex) = &a.preis {
            a.preis = Preis::Position(katalog::bezug(k, kodex)?);
        }
    }
    Ok(liste)
}

impl Auftrag {
    /// Ändert die Kostenansätze. `typen` sind die Bauteiltypen im Modell.
    pub fn anwenden(&self, c: &mut Costs, typen: &BTreeSet<String>, k: Option<&Katalog>) -> Result<(), String> {
        let bekannt = |t: &String| {
            if typen.contains(t) {
                Ok(())
            } else {
                Err(format!("Im Modell gibt es kein Bauteil „{}“.", typtitel(t)))
            }
        };
        let mut neu = c.gebaeude.clone();
        match self {
            Self::Zuordnen { bauteiltyp, positionen } => {
                bekannt(bauteiltyp)?;
                let liste = mit_bezug(positionen, k)?;
                neu.agent.remove(bauteiltyp);
                neu.typen.insert(bauteiltyp.clone(), Zuordnung::Positionen { liste });
            }
            Self::OhnePreis { bauteiltyp, grund } => {
                bekannt(bauteiltyp)?;
                neu.agent.remove(bauteiltyp);
                neu.typen.insert(bauteiltyp.clone(), Zuordnung::Ohne { grund: grund.trim().into() });
            }
            Self::Zuruecksetzen { bauteiltyp } => {
                neu.agent.remove(bauteiltyp);
                if neu.typen.remove(bauteiltyp).is_none() {
                    return Err(format!("Für „{}“ gibt es keine eigene Wahl.", typtitel(bauteiltyp)));
                }
            }
            Self::Aufschlaege { nebenkosten, mehrwertsteuer } => {
                (neu.nebenkosten, neu.mwst) = (*nebenkosten, *mehrwertsteuer);
            }
            Self::OhneStufe { wahl } => neu.ohne_stufe = *wahl,
            Self::Fuellen { positionen, gruende } => {
                let mut gefuellt = false;
                for (t, liste) in positionen {
                    // In der Zwischenzeit selbst gewählt oder gelöscht.
                    if neu.typen.contains_key(t) || !typen.contains(t) {
                        continue;
                    }
                    neu.typen.insert(t.clone(), Zuordnung::Positionen { liste: mit_bezug(liste, k)? });
                    neu.agent.insert(t.clone(), gruende.get(t).cloned().unwrap_or_default());
                    gefuellt = true;
                }
                if !gefuellt {
                    return Err("Alle Lücken sind inzwischen anders gefüllt.".into());
                }
            }
        }
        neu.pruefe()?;
        c.gebaeude = neu;
        Ok(())
    }
    pub fn text(&self) -> String {
        match self {
            Self::Zuordnen { bauteiltyp, .. } => format!("Preis für „{}“ gewählt.", typtitel(bauteiltyp)),
            Self::OhnePreis { bauteiltyp, .. } => format!("„{}“ hat keinen eigenen Preis.", typtitel(bauteiltyp)),
            Self::Zuruecksetzen { bauteiltyp } => format!("Eigene Wahl für „{}“ gelöscht.", typtitel(bauteiltyp)),
            Self::Aufschlaege { .. } => "Aufschläge geändert.".into(),
            Self::OhneStufe { .. } => "Bestand oder Neubau gewählt.".into(),
            Self::Fuellen { positionen, .. } => format!("KI-Agent: Preise für {} Bauteiltypen.", positionen.len()),
        }
    }
}

/// Alle Bauteiltypen im Modell.
pub(crate) fn typen(p: &Plan) -> BTreeSet<String> {
    Speicher::default()
        .liste(&p.doc, &p.book, &Abbruch::default())
        .unwrap_or_default()
        .iter()
        .map(typ)
        .collect()
}

impl Plan {
    /// Führt den Auftrag als einen Schritt im Änderungsverlauf aus.
    pub(crate) fn baukosten_aendern(&mut self, a: &Auftrag) -> Result<String, String> {
        let mut book = self.book.clone();
        a.anwenden(&mut book.costs, &typen(self), katalog::fuer(&self.book).as_deref())?;
        if book.costs == self.book.costs {
            return Err("An den Kostenansätzen ändert sich nichts.".into());
        }
        self.try_commit_all(self.doc.clone(), book, false)?;
        Ok(a.text())
    }
}
