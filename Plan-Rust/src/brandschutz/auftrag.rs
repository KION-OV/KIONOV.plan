//! Gemeinsame Fachoperation für Brandabschnitte. Fenster und Agent übergeben
//! denselben Auftrag, auch als JSON mit `"auftrag"`. Die Vorschau rechnet den
//! neuen Stand, ohne das Projekt zu ändern. Übernommen wird als ein Schritt.
use super::eigenschaften::{Merkmal, Merkmalswert};
use super::{ableiten, auswerten, Abschnitt, Auswertung, Brandschutz, Wert, R};
use crate::app::Plan;
use crate::detail::Book;
use crate::kern::Doc;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Belegart {
    /// Geforderte Dauer aus Konzept oder Vorgabe.
    #[default]
    Anforderung,
    /// Nachgewiesene Dauer des Bauteils aus dessen Unterlagen.
    Vorhanden,
}
impl Belegart {
    pub const ALLE: [Self; 2] = [Self::Anforderung, Self::Vorhanden];
    pub fn titel(self) -> &'static str {
        match self {
            Self::Anforderung => "Anforderung",
            Self::Vorhanden => "Vorhandener Feuerwiderstand",
        }
    }
    /// Bezeichnung bei den Eigenschaften aus BRA-02.
    pub fn seite(self) -> &'static str {
        match self {
            Self::Anforderung => "Anforderung",
            Self::Vorhanden => "Nachweis",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "auftrag", deny_unknown_fields)]
pub(crate) enum Auftrag {
    Anlegen {
        #[serde(default)]
        name: String,
        /// Raumschlüssel, auch aus verschiedenen Geschossen.
        #[serde(default)]
        raeume: Vec<String>,
    },
    Umbenennen {
        abschnitt: u32,
        name: String,
    },
    /// Entfernt den Abschnitt. Belege zu den Bauteilen bleiben erhalten.
    Entfernen {
        abschnitt: u32,
    },
    /// Räume aufnehmen. Ein Raum aus einem anderen Abschnitt wechselt.
    Zuordnen {
        abschnitt: u32,
        raeume: Vec<String>,
    },
    Loesen {
        raeume: Vec<String>,
    },
    /// Belegten Wert zu einem Bauteil der Grenze setzen oder ersetzen.
    Belegen {
        bauteil: String,
        art: Belegart,
        wert: Wert,
    },
    BelegEntfernen {
        bauteil: String,
        art: Belegart,
    },
    /// Baustoffverhalten, Rauchschutz oder Selbstschluss belegen (BRA-02).
    EigenschaftBelegen {
        bauteil: String,
        merkmal: Merkmal,
        art: Belegart,
        wert: Merkmalswert,
    },
    EigenschaftEntfernen {
        bauteil: String,
        merkmal: Merkmal,
        art: Belegart,
    },
    /// Ausgänge, gesicherte Bereiche, Sperren und Grenzwerte (BRA-03).
    Fluchtweg {
        vorgang: super::fluchtwege::Vorgang,
    },
    /// Abschottungen, Nachweise und Fachprüfungen (BRA-04).
    Abschottung {
        vorgang: super::abschottung::Vorgang,
    },
    Anzeigen {
        sichtbar: bool,
    },
}

fn abschnitt_mut(b: &mut Brandschutz, id: u32) -> R<&mut Abschnitt> {
    b.abschnitte
        .get_mut(&id)
        .ok_or_else(|| format!("Brandabschnitt BA {id} gibt es nicht."))
}

/// Räume aus ihrem bisherigen Abschnitt lösen. Liefert die Zahl der Wechsel.
fn loesen(b: &mut Brandschutz, raeume: &[String]) -> usize {
    let mut n = 0;
    for a in b.abschnitte.values_mut() {
        for r in raeume {
            n += usize::from(a.raeume.remove(r).is_some());
        }
    }
    n
}

/// Bezeichnungen zu vorhandenen Räumen. Unbekannte Schlüssel sind ein Fehler.
fn bezeichnungen(doc: &Doc, book: &Book, raeume: &[String]) -> R<BTreeMap<String, String>> {
    let alle = super::raeume(doc, book);
    raeume
        .iter()
        .map(|key| {
            alle.iter()
                .find(|r| r.key == *key)
                .map(|r| (key.clone(), r.label.clone()))
                .ok_or_else(|| "Ein gewählter Raum ist nicht mehr vorhanden.".to_string())
        })
        .collect()
}

impl Auftrag {
    pub fn aus_json(text: &str) -> R<Self> {
        serde_json::from_str(text).map_err(|e| format!("Brandschutzauftrag unlesbar: {e}"))
    }

    /// Reine Fachoperation ohne Seiteneffekt. Liefert neuen Stand und Meldung.
    pub fn anwenden(&self, doc: &Doc, book: &Book) -> R<(Brandschutz, String)> {
        let mut neu = book.brandschutz.clone();
        let text = match self {
            Self::Anlegen { name, raeume } => {
                let namen = bezeichnungen(doc, book, raeume)?;
                loesen(&mut neu, raeume);
                let a = Abschnitt {
                    id: neu.naechste_id(),
                    name: name.trim().into(),
                    raeume: namen,
                };
                let text = format!("{} angelegt · {}", a.titel(), crate::text::anzahl(a.raeume.len(), "Raum", "Räume"));
                neu.abschnitte.insert(a.id, a);
                text
            }
            Self::Umbenennen { abschnitt, name } => {
                let a = abschnitt_mut(&mut neu, *abschnitt)?;
                a.name = name.trim().into();
                format!("Brandabschnitt heißt jetzt {}", a.titel())
            }
            Self::Entfernen { abschnitt } => {
                let a = neu
                    .abschnitte
                    .remove(abschnitt)
                    .ok_or_else(|| format!("Brandabschnitt BA {abschnitt} gibt es nicht."))?;
                format!("{} entfernt", a.titel())
            }
            Self::Zuordnen { abschnitt, raeume } => {
                if raeume.is_empty() {
                    return Err("Mindestens einen Raum wählen.".into());
                }
                abschnitt_mut(&mut neu, *abschnitt)?;
                let namen = bezeichnungen(doc, book, raeume)?;
                loesen(&mut neu, raeume);
                let a = abschnitt_mut(&mut neu, *abschnitt)?;
                let n = namen.len();
                a.raeume.extend(namen);
                format!("{} · {} zugeordnet", a.titel(), crate::text::anzahl(n, "Raum", "Räume"))
            }
            Self::Loesen { raeume } => {
                let n = loesen(&mut neu, raeume);
                if n == 0 {
                    return Err("Keiner der Räume gehört zu einem Brandabschnitt.".into());
                }
                format!("{} aus dem Brandabschnitt gelöst", crate::text::anzahl(n, "Raum", "Räume"))
            }
            Self::Belegen { bauteil, art, wert } => {
                wert.pruefe()?;
                let titel = ableiten(doc, book)
                    .bauteile(book)
                    .into_iter()
                    .find(|b| b.key == *bauteil)
                    .map(|b| b.titel)
                    .ok_or("Das Bauteil liegt in keiner Abschnittsgrenze.")?;
                let a = neu.angaben.entry(bauteil.clone()).or_default();
                match art {
                    Belegart::Anforderung => a.anforderung = Some(wert.clone()),
                    Belegart::Vorhanden => a.vorhanden = Some(wert.clone()),
                }
                format!(
                    "{titel} · {} {} · {}",
                    art.titel(),
                    wert.anzeige(),
                    wert.herkunft()
                )
            }
            Self::BelegEntfernen { bauteil, art } => {
                let a = neu
                    .angaben
                    .get_mut(bauteil)
                    .ok_or("Zu diesem Bauteil gibt es keinen Beleg.")?;
                let alt = match art {
                    Belegart::Anforderung => a.anforderung.take(),
                    Belegart::Vorhanden => a.vorhanden.take(),
                };
                if alt.is_none() {
                    return Err("Diese Angabe ist bereits offen.".into());
                }
                if a.anforderung.is_none() && a.vorhanden.is_none() {
                    neu.angaben.remove(bauteil);
                }
                format!("{} entfernt, das Bauteil ist ungeklärt", art.titel())
            }
            Self::EigenschaftBelegen {
                bauteil,
                merkmal,
                art,
                wert,
            } => {
                wert.pruefe(*merkmal, *art)?;
                let ziel = ableiten(doc, book)
                    .bauteile(book)
                    .into_iter()
                    .find(|b| b.key == *bauteil)
                    .ok_or("Das Bauteil liegt in keiner Abschnittsgrenze.")?;
                if !merkmal.fuer(ziel.art) {
                    return Err(format!(
                        "{} wird bei {} nicht geführt.",
                        merkmal.titel(),
                        ziel.titel
                    ));
                }
                let a = neu.eigenschaften.entry(bauteil.clone()).or_default();
                *a.entry(*merkmal).or_default().feld(*art) = Some(wert.clone());
                format!(
                    "{} · {} · {}: {} · {}",
                    ziel.titel,
                    merkmal.titel(),
                    art.seite(),
                    wert.anzeige(*art),
                    wert.quelle()
                )
            }
            Self::EigenschaftEntfernen {
                bauteil,
                merkmal,
                art,
            } => {
                let a = neu
                    .eigenschaften
                    .get_mut(bauteil)
                    .ok_or("Zu diesem Bauteil gibt es keine Eigenschaft.")?;
                let alt = a.get_mut(merkmal).and_then(|m| m.feld(*art).take());
                if alt.is_none() {
                    return Err("Diese Angabe ist bereits offen.".into());
                }
                a.retain(|_, m| !m.is_empty());
                if a.is_empty() {
                    neu.eigenschaften.remove(bauteil);
                }
                format!("{} · {} entfernt", merkmal.titel(), art.seite())
            }
            Self::Fluchtweg { vorgang } => vorgang.anwenden(&mut neu.fluchtwege, doc, book)?,
            Self::Abschottung { vorgang } => vorgang.anwenden(&mut neu.schotts, doc, book)?,
            Self::Anzeigen { sichtbar } => {
                neu.verborgen = !sichtbar;
                if *sichtbar {
                    "Brandabschnitte eingeblendet".into()
                } else {
                    "Brandabschnitte ausgeblendet".into()
                }
            }
        };
        neu.pruefe()?;
        if neu == book.brandschutz {
            return Err("Der Auftrag ändert nichts.".into());
        }
        Ok((neu, text))
    }

    /// Vorher und nachher, ohne das Projekt zu ändern.
    pub fn vorschau(&self, doc: &Doc, book: &Book) -> R<Vorschau> {
        let (brandschutz, text) = self.anwenden(doc, book)?;
        let vorher = auswerten(doc, book, None)?;
        let mut neu = book.clone();
        neu.brandschutz = brandschutz;
        let nachher = auswerten(doc, &neu, None)?;
        Ok(Vorschau {
            text,
            vorher: kennzahlen(&vorher),
            nachher: kennzahlen(&nachher),
        })
    }

    pub fn ausfuehren(&self, p: &mut Plan) -> R<String> {
        let (neu, text) = self.anwenden(&p.doc, &p.book)?;
        let mut book = p.book.clone();
        book.brandschutz = neu;
        p.try_commit_all(p.doc.clone(), book, false)?;
        p.note(format!("{text}. Strg+Z nimmt es zurück."), false);
        Ok(text)
    }
}

/// Kennzahlen für die Gegenüberstellung in der Vorschau.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Kennzahl {
    pub titel: &'static str,
    pub wert: f64,
    pub einheit: &'static str,
}
pub(crate) fn kennzahlen(a: &Auswertung) -> Vec<Kennzahl> {
    let zahl = |f: fn(&super::eigenschaften::Befund) -> usize| -> f64 {
        a.befunde.iter().map(f).sum::<usize>() as f64
    };
    let eigenschaften = [
        (
            "Eigenschaften offen",
            zahl(super::eigenschaften::Befund::offen),
        ),
        (
            "Eigenschaften abweichend",
            zahl(super::eigenschaften::Befund::abweichend),
        ),
        (
            "Leitungsdurchgänge offen",
            a.stellen.iter().filter(|s| !s.maengel.is_empty()).count() as f64,
        ),
    ];
    [
        ("Grenzfläche innen", "gesamt.netto_innen", "m²"),
        ("Offene Fläche", "gesamt.offen", "m²"),
        ("Lücken", "gesamt.luecken", ""),
        ("Durchdringungen", "gesamt.durchdringungen", ""),
        ("Bauteile ungeklärt", "gesamt.ungeklaert", ""),
    ]
    .into_iter()
    .filter_map(|(titel, bezug, einheit)| {
        Some(Kennzahl {
            titel,
            wert: a.rechenstand.wert(bezug)?,
            einheit,
        })
    })
    .chain(eigenschaften.map(|(titel, wert)| Kennzahl {
        titel,
        wert,
        einheit: "",
    }))
    .collect()
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Vorschau {
    pub text: String,
    pub vorher: Vec<Kennzahl>,
    pub nachher: Vec<Kennzahl>,
}

impl Plan {
    /// Eingang für den Agenten: derselbe Auftrag als JSON.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn brandschutz_json(&mut self, text: &str) -> R<String> {
        let auftrag = Auftrag::aus_json(text)?;
        if let Auftrag::Abschottung {
            vorgang: super::abschottung::Vorgang::Pruefen { .. },
        } = auftrag
        {
            return Err("Eine Fachprüfung trägt nur eine Fachperson im Fenster ein.".into());
        }
        auftrag.ausfuehren(self)
    }
}
