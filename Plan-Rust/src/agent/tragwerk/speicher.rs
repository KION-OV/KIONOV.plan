//! STR-17 · Übernommene Vorschläge und ihre Rücknahme.
//!
//! Anschluss für STR-13: [`Tragwerksvorschlaege`] ist vollständig
//! serialisierbar. Liegt der Typ im Projekt, genügt für die Rücknahme der
//! Änderungsverlauf und [`Schritt`] entfällt.
use super::{
    eingabe::{Quelle, Teil, Vorschlag, Wert},
    R,
};
use crate::{
    detail::Book,
    kern::Doc,
    tragangaben::{Auftrag, Tragangaben},
};
use serde::{Deserialize, Serialize};

/// Eine von einer Person übernommene Eingabe zu einem Bauteil. Sie ist weder
/// gerechnet noch freigegeben.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Uebernommen {
    /// Dauerhafte Bauteilkennung wie in den Tragangaben.
    pub bauteil: String,
    pub wert: Wert,
    pub begruendung: String,
    /// Fehlt sie, ist die Eingabe eine Annahme.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quelle: Option<Quelle>,
    /// Prüfsumme des Bauteils bei der Übernahme.
    pub abdruck: String,
}
impl Uebernommen {
    pub fn herkunft(&self) -> String {
        herkunft(self.quelle.as_ref())
    }
    /// Gehört die Eingabe noch zum heutigen Bauteil?
    pub fn gilt(&self, da: &[Teil]) -> bool {
        da.iter()
            .any(|t| t.key == self.bauteil && t.abdruck == self.abdruck)
    }
}
pub(super) fn herkunft(q: Option<&Quelle>) -> String {
    q.map_or_else(
        || "Annahme ohne Quelle".into(),
        |q| format!("Quelle: {}", q.text().replace(" · ", ", ")),
    )
}

/// Eingaben für das Tragwerk aus Vorschlägen des KI-Agenten, nach Bauteil.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Tragwerksvorschlaege {
    pub liste: Vec<Uebernommen>,
}
impl Tragwerksvorschlaege {
    pub fn zu(&self, key: &str, w: &Wert) -> Option<&Uebernommen> {
        self.liste
            .iter()
            .find(|e| e.bauteil == key && e.wert.gleiche_stelle(w))
    }
}

/// Eine Übernahme mit dem Stand davor und danach. Zurücknehmen geht nur
/// genau von diesem Stand aus.
pub(super) struct Schritt {
    pub vorher: Tragwerksvorschlaege,
    pub nachher: Tragwerksvorschlaege,
    /// Projektstand direkt nach der Übernahme.
    pub revision: u64,
    /// Die Übernahme hat auch belegte Tragangaben im Projekt geändert.
    pub projekt: bool,
}

/// Was eine Übernahme ergibt, ohne etwas zu ändern.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Folge {
    pub tragangaben: Tragangaben,
    pub vorschlaege: Tragwerksvorschlaege,
    /// Bauteile mit neuer belegter Tragangabe.
    pub belegt: usize,
    /// Neue oder geänderte Eingaben, die noch nicht im Projekt stehen.
    pub sitzung: usize,
    /// Frühere Eingaben zu geänderten oder entfernten Bauteilen.
    pub veraltet: usize,
}

pub(super) fn anwenden(
    doc: &Doc,
    book: &Book,
    alt: &Tragwerksvorschlaege,
    da: &[Teil],
    liste: &[Vorschlag],
) -> R<Folge> {
    let mut buch = book.clone();
    let mut neu = alt.clone();
    neu.liste.retain(|e| e.gilt(da));
    let veraltet = alt.liste.len() - neu.liste.len();
    let (mut belegt, mut sitzung) = (0, 0);
    for v in liste {
        if let (Wert::Tragfunktion(tragend), Some(q)) = (&v.wert, &v.quelle) {
            // Dieselbe Fachoperation wie von Hand.
            let offen: Vec<String> = v
                .teile
                .iter()
                .filter(|t| {
                    buch.tragangaben.zu(&t.key).is_none_or(|a| {
                        (a.tragend, &a.quelle, &a.stand) != (*tragend, &q.titel, &q.stand)
                    })
                })
                .map(|t| t.key.clone())
                .collect();
            if !offen.is_empty() {
                belegt += offen.len();
                let a = Auftrag::Angeben {
                    teile: offen,
                    tragend: *tragend,
                    quelle: q.titel.clone(),
                    stand: q.stand.clone(),
                };
                buch.tragangaben = a.anwenden(doc, &buch)?.0;
            }
            // Die belegte Angabe löst eine frühere Annahme ab.
            neu.liste.retain(|e| {
                !(e.wert.gleiche_stelle(&v.wert) && v.teile.iter().any(|t| t.key == e.bauteil))
            });
            continue;
        }
        for t in &v.teile {
            if matches!(v.wert, Wert::Tragfunktion(_)) && buch.tragangaben.zu(&t.key).is_some() {
                return Err(format!(
                    "{}: Die Tragfunktion ist schon mit Quelle belegt. Eine Annahme ersetzt sie nicht.",
                    t.titel
                ));
            }
            let e = Uebernommen {
                bauteil: t.key.clone(),
                wert: v.wert.clone(),
                begruendung: v.begruendung.clone(),
                quelle: v.quelle.clone(),
                abdruck: t.abdruck.clone(),
            };
            let stelle = neu
                .liste
                .iter_mut()
                .find(|x| x.bauteil == e.bauteil && x.wert.gleiche_stelle(&e.wert));
            match stelle {
                Some(x) if *x == e => continue,
                Some(x) => *x = e,
                None => neu.liste.push(e),
            }
            sitzung += 1;
        }
    }
    if buch.tragangaben == book.tragangaben && neu == *alt {
        return Err("Diese Angaben sind schon übernommen. Es gäbe nichts zu ändern.".into());
    }
    Ok(Folge {
        tragangaben: buch.tragangaben,
        vorschlaege: neu,
        belegt,
        sitzung,
        veraltet,
    })
}
