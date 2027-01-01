//! STR-09 · Umbauzustände: Lastabtrag vor, während und nach dem Umbau.
//! Bericht: Plan-Rust/Test/STR-09/Umbauzustaende.md
//!
//! Der Bestand kommt aus den Bauphasen, gerechnet wird mit dem Überschlag aus
//! `Tragwerk`. Eine Abfangung ist ein eigenes, zeitlich begrenztes Bauteil. Sie
//! steht weder im Endzustand noch in Mengen, Kosten oder IFC.
use crate::{
    app::Plan,
    detail::Book,
    kern::Pt,
    mitrechnung::Modellstand,
};
use serde::{Deserialize, Serialize};

mod auswertung;
mod fachauftrag;
mod fenster;
#[cfg(test)]
mod tests;

pub(crate) use auswertung::{auswerten, ergaenzen, Auswertung};
pub(crate) use fachauftrag::FACHAUFTRAG;
pub(crate) use fenster::Editor;

type R<T> = Result<T, String>;

const HOECHSTENS: usize = 200;

/// Tragkraft einer Stütze der Abfangung mit ihrer Quelle.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Tragkraft {
    /// Bemessungswert in kN.
    pub kn: f64,
    pub beleg: String,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Eigengewicht {
    pub kn_m: f64,
    pub beleg: String,
}
/// Alles, was sich an einer Abfangung einstellen lässt. Maße in m.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Angabe {
    pub ebene: usize,
    pub a: Pt,
    pub b: Pt,
    /// Abstand der Stützen. Ohne Angabe bleibt die Last je Stütze offen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub abstand: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tragkraft: Option<Tragkraft>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub eigengewicht: Option<Eigengewicht>,
    /// Erster und letzter Bautag, an dem die Abfangung steht.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bautage: Option<[u32; 2]>,
}
impl Angabe {
    pub fn laenge(&self) -> f64 {
        self.a.dist(self.b)
    }
    fn pruefe(&self, ebenen: usize) -> R<()> {
        if self.ebene >= ebenen {
            return Err("Das Geschoss der Abfangung gibt es nicht.".into());
        }
        if ![self.a.x, self.a.y, self.b.x, self.b.y].iter().all(|v| v.is_finite() && v.abs() <= 1e5) {
            return Err("Die Lage der Abfangung ist ungültig.".into());
        }
        if !(0.3..=30.).contains(&self.laenge()) {
            return Err("Eine Abfangung ist zwischen 0,30 und 30 m lang.".into());
        }
        if self.abstand.is_some_and(|a| !(0.2..=5.).contains(&a)) {
            return Err("Der Abstand der Stützen liegt zwischen 0,20 und 5 m.".into());
        }
        if let Some(t) = &self.tragkraft {
            if !(t.kn > 0. && t.kn <= 5000.) {
                return Err("Die Tragkraft je Stütze liegt über 0 und höchstens bei 5000 kN.".into());
            }
            let beleg = t.beleg.trim();
            if beleg.is_empty() || beleg.chars().count() > 160 || beleg.chars().any(char::is_control) {
                return Err("Zur Tragkraft die Quelle angeben, etwa das Datenblatt der Stütze.".into());
            }
        }
        if let Some(g) = &self.eigengewicht {
            if !g.kn_m.is_finite()
                || g.kn_m <= 0.
                || !(g.kn_m * self.laenge()).is_finite()
                || g.beleg.trim().is_empty()
                || g.beleg.chars().count() > 160
                || g.beleg.chars().any(char::is_control)
            {
                return Err("Positives Eigengewicht in kN/m mit Quelle für die Abfangung angeben.".into());
            }
        }
        if self.bautage.is_some_and(|[von, bis]| von == 0 || von > bis || bis > 10_000) {
            return Err("Der erste Bautag liegt vor dem letzten, gezählt wird ab 1.".into());
        }
        Ok(())
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Abfangung {
    pub id: u32,
    pub angabe: Angabe,
}
pub(crate) fn kennung(id: u32) -> String {
    format!("AB-{id:02}")
}
fn nummer(kennung: &str) -> R<u32> {
    kennung
        .trim()
        .strip_prefix("AB-")
        .and_then(|n| n.parse().ok())
        .ok_or_else(|| format!("Die Abfangung „{kennung}“ gibt es nicht."))
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Termin {
    pub tag: u32,
    pub reste: Vec<[[f64; 2]; 2]>,
}
/// Alle Abfangungen des Projekts.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Abfangungen {
    #[serde(default)]
    pub liste: Vec<Abfangung>,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub abbruch: std::collections::BTreeMap<String, Termin>,
}
impl Abfangungen {
    pub fn is_empty(&self) -> bool {
        self.liste.is_empty() && self.abbruch.is_empty()
    }
    pub fn pruefe(&self, ebenen: usize) -> R<()> {
        if self.liste.len() > HOECHSTENS {
            return Err(format!("Höchstens {HOECHSTENS} Abfangungen je Projekt."));
        }
        for (wand, termin) in &self.abbruch {
            if wand.trim().is_empty()
                || !(1..=10_000).contains(&termin.tag)
                || !termin.reste.iter().flatten().flatten().all(|x| x.is_finite())
            {
                return Err(
                    "Für jede Bestandswand eine gültige Kennung, Geometrie und einen Bautag von 1 bis 10 000 angeben."
                        .into(),
                );
            }
        }
        let mut ids = std::collections::BTreeSet::new();
        for a in &self.liste {
            if a.id == 0 || !ids.insert(a.id) {
                return Err("Die Nummern der Abfangungen sind nicht eindeutig.".into());
            }
            a.angabe.pruefe(ebenen)?;
        }
        Ok(())
    }
    fn neu(&mut self, angabe: Angabe) -> u32 {
        let id = self.liste.iter().map(|a| a.id).max().unwrap_or(0) + 1;
        self.liste.push(Abfangung { id, angabe });
        id
    }
    /// Folgt einer neuen Geschossordnung. Im gelöschten Geschoss entfallen sie.
    pub fn umordnen(book: &mut Book, positionen: &[Option<usize>]) -> Vec<String> {
        let vorher = book.abfangungen.liste.len();
        book.abfangungen.liste.retain_mut(|a| {
            let ziel = positionen.get(a.angabe.ebene).copied().flatten();
            a.angabe.ebene = ziel.unwrap_or_default();
            ziel.is_some()
        });
        match vorher - book.abfangungen.liste.len() {
            0 => vec![],
            n => vec![format!("Entfallende Abfangungen · {n}")],
        }
    }
}

/// Gemeinsame Fachoperation für Fenster und Agent. Ein Schritt im Verlauf.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "vorgang", deny_unknown_fields)]
pub(crate) enum Auftrag {
    Setzen {
        angabe: Angabe,
    },
    Aendern {
        abfangung: String,
        angabe: Angabe,
    },
    Entfernen {
        abfangung: String,
    },
    Abbruchtag {
        wand: String,
        tag: u32,
    },
    TerminLoeschen {
        wand: String,
    },
    /// Setzt an jeder Stelle ohne Ersatz die fehlenden Abfangungen.
    Vorschlagen {},
}
impl Auftrag {
    /// Reine Fachoperation. Liefert neuen Stand und Meldung.
    pub fn anwenden(&self, m: &Modellstand) -> R<(Abfangungen, String)> {
        let mut neu = m.book.abfangungen.clone();
        let stelle = |neu: &Abfangungen, k: &str| {
            let id = nummer(k)?;
            let da = neu.liste.iter().position(|a| a.id == id);
            da.ok_or_else(|| format!("Die Abfangung „{k}“ gibt es nicht."))
        };
        let text = match self {
            Self::Setzen { angabe } => format!("Abfangung {} gesetzt", kennung(neu.neu(angabe.clone()))),
            Self::Aendern { abfangung, angabe } => {
                let i = stelle(&neu, abfangung)?;
                neu.liste[i].angabe = angabe.clone();
                format!("Abfangung {} geändert", kennung(neu.liste[i].id))
            }
            Self::Entfernen { abfangung } => {
                let i = stelle(&neu, abfangung)?;
                format!("Abfangung {} entfernt", kennung(neu.liste.remove(i).id))
            }
            Self::Abbruchtag { wand, tag } => {
                let b = crate::phasen::lastabtrag::bestand(&m.doc, &m.book)?.ok_or("Bestand fehlt.")?;
                let reste = b.reste.get(wand).ok_or("Diese Bestandswand ist nicht zum Abbruch vorgesehen.")?;
                neu.abbruch.insert(wand.clone(), Termin { tag: *tag, reste: reste.clone() });
                format!("Abbruch {wand} ab Bautag {tag}")
            }
            Self::TerminLoeschen { wand } => {
                neu.abbruch.remove(wand).ok_or("Kein Abbruchtag für diese Wand gespeichert.")?;
                format!("Abbruchtag von {wand} entfernt")
            }
            Self::Vorschlagen {} => {
                let vorschlag = auswertung::vorschlag(m)?;
                if vorschlag.is_empty() {
                    return Err("Im Überschlag fehlt keine Abfangung.".into());
                }
                let namen: Vec<_> = vorschlag.into_iter().map(|a| kennung(neu.neu(a))).collect();
                match namen.as_slice() {
                    [eine] => format!("Abfangung {eine} vorgeschlagen"),
                    alle => format!("Abfangungen {} vorgeschlagen", alle.join(", ")),
                }
            }
        };
        neu.pruefe(m.book.house.as_ref().map_or(1, |h| h.levels.len()))?;
        Ok((neu, text))
    }
    pub fn ausfuehren(&self, p: &mut Plan) -> R<String> {
        let (neu, text) = self.anwenden(&p.umbaumodell())?;
        if neu == p.book.abfangungen {
            return Err("Daran ändert sich nichts.".into());
        }
        let mut book = p.book.clone();
        book.abfangungen = neu;
        p.install_ready(p.doc.clone(), book, false);
        p.note(format!("{text}. Strg+Z nimmt es zurück."), false);
        Ok(text)
    }
}
impl Plan {
    fn umbaumodell(&self) -> Modellstand {
        Modellstand {
            doc: self.doc.clone(),
            book: self.book.clone(),
            revision: self.modellrevision(),
        }
    }
}
