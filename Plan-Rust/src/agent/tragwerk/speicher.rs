//! STR-17 · Übernommene Vorschläge.
//!
//! STR-13: [`Tragwerksvorschlaege`] liegt neben dem Tragwerksstand im
//! Projekt. Die Rücknahme gehört dem Änderungsverlauf.
use super::{
    eingabe::{self, Lagerung, Quelle, Teil, Vorschlag, Wert},
    R,
};
use crate::{
    detail::Book,
    kern::Doc,
    tragangaben::{Auftrag, Tragangaben},
};
use serde::{Deserialize, Serialize};

const MAX_EINGABEN: usize = 20_000;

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
    pub fn is_empty(&self) -> bool {
        self.liste.is_empty()
    }
    /// STR-13: Grenzen beim Öffnen eines Projekts. Ob eine Eingabe noch zum
    /// Bauteil passt, entscheidet erst [`Uebernommen::gilt`].
    pub fn pruefe(&self) -> R<()> {
        let lang = |t: &str| t.len() > 2000;
        let ungueltig = |e: &Uebernommen| {
            e.bauteil.is_empty()
                || [&e.bauteil, &e.begruendung, &e.abdruck]
                    .iter()
                    .any(|t| lang(t))
                || e.quelle
                    .as_ref()
                    .is_some_and(|q| q.titel.trim().is_empty() || lang(&q.titel) || lang(&q.stand))
                || match &e.wert {
                    Wert::Auflast(v) => !v.is_finite() || *v <= 0.,
                    Wert::Material(t) | Wert::Nutzungskategorie(t) | Wert::OffeneFrage(t) => {
                        t.trim().is_empty() || lang(t)
                    }
                    Wert::Tragfunktion(_) | Wert::Lagerung(_) => false,
                }
        };
        if self.liste.len() > MAX_EINGABEN || self.liste.iter().any(ungueltig) {
            return Err("Die übernommenen Eingaben für das Tragwerk sind unvollständig oder zu umfangreich.".into());
        }
        Ok(())
    }
    pub fn zu(&self, key: &str, w: &Wert) -> Option<&Uebernommen> {
        self.liste
            .iter()
            .find(|e| e.bauteil == key && e.wert.gleiche_stelle(w))
    }
}

/// STR-13: Übernommene Eingabe in Worten für die Übersicht im Projekt.
pub(crate) struct Annahme {
    pub bauteil: String,
    pub wert: String,
    pub herkunft: String,
    pub gilt: bool,
}
pub(crate) fn annahmen(doc: &Doc, book: &Book) -> Vec<Annahme> {
    let da = eingabe::teile(doc, book);
    let liste = &book.tragwerksstand.annahmen.liste;
    liste
        .iter()
        .map(|e| {
            let t = da.iter().find(|t| t.key == e.bauteil);
            Annahme {
                bauteil: t.map_or_else(
                    || format!("{} · nicht mehr im Plan", e.bauteil),
                    |t| format!("{} · {}", t.titel, t.geschoss),
                ),
                wert: format!("{} {}", e.wert.name(), e.wert.text()),
                herkunft: e.herkunft(),
                gilt: e.gilt(&da),
            }
        })
        .collect()
}

/// Übernommene Eingaben für die Auswahl im Tragwerk. Das Tragwerk entscheidet,
/// was davon ein leeres Feld füllen kann.
pub(crate) fn vorgaben(doc: &Doc, book: &Book) -> Vec<tragwerk::Vorgabe> {
    use tragwerk::Angabe;
    let liste = &book.tragwerksstand.annahmen.liste;
    if liste.is_empty() {
        return Vec::new();
    }
    let da = eingabe::teile(doc, book);
    liste
        .iter()
        .map(|e| {
            let t = da.iter().find(|t| t.key == e.bauteil);
            tragwerk::Vorgabe {
                bauteil: e.bauteil.clone(),
                titel: t.map_or_else(
                    || e.bauteil.clone(),
                    |t| format!("{} · {}", t.titel, t.geschoss),
                ),
                angabe: match &e.wert {
                    Wert::Tragfunktion(t) => Angabe::Tragfunktion(*t),
                    Wert::Material(m) => Angabe::Material(m.clone()),
                    Wert::Nutzungskategorie(k) => Angabe::Nutzungskategorie(k.clone()),
                    Wert::Auflast(v) => Angabe::Auflast(*v),
                    Wert::Lagerung(Lagerung::Gelenkig) => Angabe::Gelenkig(true),
                    Wert::Lagerung(Lagerung::Eingespannt) => Angabe::Gelenkig(false),
                    Wert::Lagerung(Lagerung::Flaechig) => Angabe::Bodenplatte,
                    Wert::OffeneFrage(t) => Angabe::Frage(t.clone()),
                },
                begruendung: e.begruendung.clone(),
                quelle: e.quelle.as_ref().map(Quelle::text),
                gilt: e.gilt(&da),
            }
        })
        .collect()
}

/// Was eine Übernahme ergibt, ohne etwas zu ändern.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Folge {
    pub tragangaben: Tragangaben,
    pub vorschlaege: Tragwerksvorschlaege,
    /// Bauteile mit neuer belegter Tragangabe.
    pub belegt: usize,
    /// Neue oder geänderte Eingaben neben den Tragangaben.
    pub eingaben: usize,
    /// Frühere Eingaben zu geänderten oder entfernten Bauteilen.
    pub veraltet: usize,
}

pub(super) fn anwenden(doc: &Doc, book: &Book, da: &[Teil], liste: &[Vorschlag]) -> R<Folge> {
    let alt = &book.tragwerksstand.annahmen;
    let mut buch = book.clone();
    let mut neu = alt.clone();
    neu.liste.retain(|e| e.gilt(da));
    let veraltet = alt.liste.len() - neu.liste.len();
    let (mut belegt, mut eingaben) = (0, 0);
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
            eingaben += 1;
        }
    }
    if buch.tragangaben == book.tragangaben && neu == *alt {
        return Err("Diese Angaben sind schon übernommen. Es gäbe nichts zu ändern.".into());
    }
    Ok(Folge {
        tragangaben: buch.tragangaben,
        vorschlaege: neu,
        belegt,
        eingaben,
        veraltet,
    })
}
