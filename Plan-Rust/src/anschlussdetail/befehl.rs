//! Fachoperation für Hand und Agent. Ein Vorschlag gilt nur für den Stand,
//! aus dem er entstanden ist. Freigeben kann nur eine Person.
use super::{befestigung, verlauf, Abdichtung, Anschluss, Befestigung, Freigabe, Grundlage, R};
use crate::{app::Plan, detail::Book, detailauftrag::Durch, kern::Doc};
use serde::{Deserialize, Serialize};

/// Teil des Anschlussdetails, den ein Befehl betrifft.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Paket {
    /// DET-03
    #[default]
    Abdichtung,
    /// DET-04
    Befestigung,
}
impl Paket {
    pub(crate) const ALLE: [Self; 2] = [Self::Abdichtung, Self::Befestigung];
    pub(crate) fn titel(self) -> &'static str {
        match self {
            Self::Abdichtung => "Dämmung und Abdichtung",
            Self::Befestigung => "Befestigung und Sonnenschutz",
        }
    }
}

/// JSON-Form zum Beispiel
/// `{"befehl":"abdichtung","teil":7,"stand":"…","abdichtung":{"schwelle":{"text":"…","quelle":"…"}}}`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "befehl", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Befehl {
    /// Ersetzt die Eingaben zu Dämmung und Abdichtung vollständig.
    Abdichtung { teil: u32, stand: String, abdichtung: Abdichtung },
    /// Ersetzt die Eingaben zu Befestigung und Sonnenschutz vollständig.
    Befestigung { teil: u32, stand: String, befestigung: Befestigung },
    /// Entfernt Eingaben und Freigaben eines Pakets.
    Zuruecksetzen { teil: u32, paket: Paket },
    /// Gibt einen Anschluss für genau den gezeigten Stand frei.
    Freigeben {
        teil: u32,
        paket: Paket,
        anschluss: Anschluss,
        stand: String,
        name: String,
        #[serde(default)]
        durch: Durch,
    },
}
impl Befehl {
    /// Einstieg für Agenten. Der Agentenkanal ist noch nicht angeschlossen.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn aus_json(text: &str) -> R<Self> {
        serde_json::from_str(text).map_err(|e| format!("Anschlussdetail nicht lesbar: {e}"))
    }

    /// Neues Projektbuch und Meldung, ohne etwas zu ändern.
    pub(crate) fn anwenden(&self, doc: &Doc, book: &Book) -> R<(Book, String)> {
        let lies = |teil: u32| book.anschlussdetails.zu(teil).cloned().unwrap_or_default();
        let (teil, d, text) = match self {
            Self::Abdichtung { teil, stand, abdichtung } => {
                let g = Grundlage::neu(doc, book, *teil)?;
                aktuell(&g, stand)?;
                abdichtung.pruefe()?;
                let (mut d, neu) = (lies(*teil), abdichtung.bereinigt());
                if neu == d.abdichtung {
                    return Err(format!("{}: Keine Änderung.", g.kennung()));
                }
                d.abdichtung = neu;
                (*teil, d, format!("{} · Dämmung und Abdichtung übernommen", g.kennung()))
            }
            Self::Befestigung { teil, stand, befestigung } => {
                let g = Grundlage::neu(doc, book, *teil)?;
                aktuell(&g, stand)?;
                befestigung.pruefe()?;
                let (mut d, neu) = (lies(*teil), befestigung.bereinigt());
                if neu == d.befestigung {
                    return Err(format!("{}: Keine Änderung.", g.kennung()));
                }
                d.befestigung = neu;
                (*teil, d, format!("{} · Befestigung und Sonnenschutz übernommen", g.kennung()))
            }
            Self::Zuruecksetzen { teil, paket } => {
                let mut d = lies(*teil);
                match paket {
                    Paket::Abdichtung => {
                        d.abdichtung = Abdichtung::default();
                        d.freigabe_abdichtung.clear();
                    }
                    Paket::Befestigung => {
                        d.befestigung = Befestigung::default();
                        d.freigabe_befestigung.clear();
                    }
                }
                if d == lies(*teil) {
                    return Err("Hier ist nichts eingegeben.".into());
                }
                (*teil, d, format!("Öffnung {teil:02} · Eingaben zum Anschluss entfernt"))
            }
            Self::Freigeben { teil, paket, anschluss, stand, name, durch } => {
                if *durch == Durch::Agent {
                    return Err("Ein Agent kann keinen Anschluss freigeben. Das entscheidet eine Fachperson.".into());
                }
                if !anschluss.cut().opening() {
                    return Err(format!("{} ist kein Anschluss einer Öffnung.", anschluss.name()));
                }
                let g = Grundlage::neu(doc, book, *teil)?;
                let mut d = lies(*teil);
                let (neuer, sperren) = match paket {
                    Paket::Abdichtung => {
                        let v = verlauf::ableiten(&g, &d.abdichtung, *anschluss);
                        let sperren = v.sperren(&d.abdichtung);
                        (v.stand, sperren)
                    }
                    Paket::Befestigung => {
                        let p = befestigung::ableiten(&g, &d.abdichtung, &d.befestigung, *anschluss);
                        let sperren = p.sperren(&d.befestigung);
                        (p.stand, sperren)
                    }
                };
                if *stand != neuer {
                    return Err("Der Anschluss hat sich geändert. Bitte den neuen Stand prüfen.".into());
                }
                if let Some(erster) = sperren.first() {
                    return Err(format!("Noch nicht freigabefähig, {} offen. {erster}", sperren.len()));
                }
                let f = Freigabe { stand: neuer, name: name.trim().into() };
                f.pruefe()?;
                match paket {
                    Paket::Abdichtung => d.freigabe_abdichtung.insert(*anschluss, f),
                    Paket::Befestigung => d.freigabe_befestigung.insert(*anschluss, f),
                };
                (*teil, d, format!("{} · {} freigegeben", g.kennung(), g.name(*anschluss)))
            }
        };
        let mut neu = book.clone();
        neu.anschlussdetails.setzen(teil, d);
        Ok((neu, text))
    }
}
fn aktuell(g: &Grundlage, stand: &str) -> R<()> {
    if g.stand() != stand {
        return Err("Der Vorschlag gehört zu einem älteren Modellstand. Nichts wurde geändert.".into());
    }
    Ok(())
}

impl Plan {
    /// Gemeinsamer Weg für Hand und Agent, ein Schritt im Verlauf.
    pub(crate) fn anschlussdetail(&mut self, befehl: &Befehl) -> R<String> {
        if self.proposal.is_some() {
            return Err("Zuerst den offenen Vorschlag übernehmen oder verwerfen.".into());
        }
        let (book, text) = befehl.anwenden(&self.doc, &self.book)?;
        self.try_commit_all(self.doc.clone(), book, false)?;
        Ok(format!("{text}. Strg+Z nimmt es zurück."))
    }
}
