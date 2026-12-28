//! Gemeinsame Fachoperation für Balkone. Formular, Kontextmenü und Agent
//! senden denselben Auftrag. Jeder Auftrag ist ein Schritt im Verlauf, auch
//! wenn er mehrere Balkone anlegt.
use super::*;
use crate::app::Plan;

/// So viele Balkone legt ein Auftrag höchstens an.
const GRENZE: usize = 256;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "auftrag", deny_unknown_fields)]
pub(crate) enum Auftrag {
    /// Neuer Balkon oder neue Angaben für den vorhandenen mit dieser Kennung.
    Balkon {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        bauteil: Option<Kennung>,
        angabe: Angabe,
    },
    /// Mehrere neue Balkone. Ist einer falsch, entsteht keiner.
    Mehrere { balkone: Vec<Angabe> },
    Entfernen { bauteil: Kennung },
}

/// Geprüfte, noch nicht übernommene Änderung.
#[derive(Clone, Debug)]
pub(crate) struct Ergebnis {
    pub balkone: Balkone,
    /// Neu angelegt oder geändert.
    pub betroffen: Vec<Kennung>,
    pub text: String,
}

impl Auftrag {
    /// Einstieg für Agenten.
    pub fn aus_json(text: &str) -> R<Self> {
        serde_json::from_str(text).map_err(|e| format!("Auftrag zum Balkon unlesbar: {e}"))
    }

    /// Reine Fachoperation ohne Seiteneffekt.
    pub fn anwenden(&self, book: &Book) -> R<Ergebnis> {
        self.rechnen(book).map_err(|e| {
            let punkt = if e.ends_with('.') { "" } else { "." };
            format!("{e}{punkt} Keine Änderung.")
        })
    }

    fn rechnen(&self, book: &Book) -> R<Ergebnis> {
        let geschosse = Hoehen::aus(book).anzahl();
        let mut balkone = book.balkone.clone();
        let mut naechste = balkone.liste.keys().next_back().map_or(1, |k| k + 1);
        let mut anlegen = |balkone: &mut Balkone, angabe: &Angabe| -> R<Kennung> {
            let angabe = angabe.geordnet();
            angabe.pruefe(geschosse)?;
            let id = naechste;
            naechste += 1;
            balkone.liste.insert(id, Balkon { id, angabe });
            Ok(Kennung(id))
        };
        let (betroffen, text) = match self {
            Self::Balkon { bauteil: None, angabe } => {
                let k = anlegen(&mut balkone, angabe)?;
                (vec![k], kurz(&balkone.liste[&k.0], "angelegt"))
            }
            Self::Balkon { bauteil: Some(k), angabe } => {
                let angabe = angabe.geordnet();
                angabe.pruefe(geschosse)?;
                let b = balkone.liste.get_mut(&k.0).ok_or_else(|| fehlt(*k))?;
                if b.angabe == angabe {
                    return Err("Die Angaben zum Balkon sind unverändert.".into());
                }
                b.angabe = angabe;
                (vec![*k], kurz(b, "geändert"))
            }
            Self::Mehrere { balkone: liste } => {
                if liste.is_empty() || liste.len() > GRENZE {
                    return Err(format!("Ein Auftrag legt 1 bis {GRENZE} Balkone an."));
                }
                let mut neu = Vec::with_capacity(liste.len());
                for (i, a) in liste.iter().enumerate() {
                    neu.push(anlegen(&mut balkone, a).map_err(|e| format!("Balkon {}: {e}", i + 1))?);
                }
                let flaeche: f64 = liste.iter().map(Angabe::flaeche).sum();
                let text = format!("{} Balkone angelegt · {} m²", neu.len(), zahl(flaeche, 2));
                (neu, text)
            }
            Self::Entfernen { bauteil } => {
                let b = balkone.liste.remove(&bauteil.0).ok_or_else(|| fehlt(*bauteil))?;
                (Vec::new(), format!("{} {} entfernt", b.angabe.art.titel(), b.titel()))
            }
        };
        balkone.pruefe(geschosse)?;
        Ok(Ergebnis { balkone, betroffen, text })
    }

    /// Übernimmt den Auftrag als einen zurücknehmbaren Schritt.
    pub fn ausfuehren(&self, p: &mut Plan) -> R<String> {
        if p.proposal.is_some() || p.job.is_some() {
            return Err("Laufende Änderung zuerst abschließen.".into());
        }
        let e = self.anwenden(&p.book)?;
        let mut book = p.book.clone();
        book.balkone = e.balkone;
        p.try_commit_all(p.doc.clone(), book, false)?;
        p.note(format!("{}. Strg+Z nimmt es zurück.", e.text), false);
        Ok(e.text)
    }
}
fn fehlt(k: Kennung) -> String {
    format!("{} gibt es nicht.", k.text())
}
fn kurz(b: &Balkon, was: &str) -> String {
    let a = &b.angabe;
    let gefaelle = a.gefaelle.map_or(String::new(), |g| format!(" · {} % Gefälle", zahl(g.prozent, 2)));
    format!("{} {} {was} · {} m²{gefaelle}", a.art.titel(), b.titel(), zahl(a.flaeche(), 2))
}
