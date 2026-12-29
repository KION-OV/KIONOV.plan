//! Die eine Fachoperation für das Leistungsverzeichnis. Fenster und KI-Agent
//! ändern Texte, Gewerke und Stände nur damit.
use super::angaben::{grundschluessel, Stand};
use super::{lesen, Gewerk, Verzeichnis};
use crate::{
    app::Plan,
    detail::Book,
    kern::Doc,
    mitrechnung::{
        kosten::{self, katalog},
        mengenliste::Speicher,
        Abbruch,
    },
};
use serde::{Deserialize, Serialize};

pub(super) type R<T> = Result<T, String>;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "vorgang", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Auftrag {
    /// Eigener Kurz- und Langtext. Ohne Angabe bleibt der Text, ein leerer
    /// Text stellt den Vorschlag wieder her.
    Text {
        position: String,
        #[serde(default)]
        kurztext: Option<String>,
        #[serde(default)]
        langtext: Option<String>,
    },
    /// Position einem Gewerk zuweisen. Ohne Angabe gilt wieder der Vorschlag.
    Gewerk {
        position: String,
        #[serde(default)]
        gewerk: Option<Gewerk>,
    },
    /// Heutige Mengen und Beträge unter einem Namen festhalten.
    StandFesthalten { name: String },
    StandLoeschen { name: String },
}

impl Auftrag {
    pub fn aus_json(text: &str) -> R<Self> {
        serde_json::from_str(text).map_err(|e| format!("Der Auftrag zum Leistungsverzeichnis ist unlesbar: {e}"))
    }
    /// Reine Fachoperation ohne Seiteneffekt.
    pub fn anwenden(&self, book: &Book, v: &Verzeichnis, datum: &str) -> R<Book> {
        let mut b = book.clone();
        let l = &mut b.costs.leistungen;
        match self {
            Self::Text { position, .. } | Self::Gewerk { position, .. } => {
                let grund = grundschluessel(position).to_owned();
                if v.position(position).is_none() && !l.positionen.contains_key(&grund) {
                    return Err("Diese Position gibt es im Leistungsverzeichnis nicht.".into());
                }
                let mut a = l.positionen.remove(&grund).unwrap_or_default();
                match self {
                    Self::Text { kurztext, langtext, .. } => {
                        // Der Vorschlag selbst ist kein eigener Text.
                        let vorgabe = v.position(position).map(|p| p.vorgabe.as_str());
                        if let Some(t) = kurztext {
                            a.kurztext = Some(t.trim()).filter(|t| !t.is_empty() && Some(*t) != vorgabe).map(str::to_owned);
                        }
                        if let Some(t) = langtext {
                            a.langtext = Some(t.trim()).filter(|t| !t.is_empty()).map(str::to_owned);
                        }
                    }
                    Self::Gewerk { gewerk, .. } => a.gewerk = *gewerk,
                    _ => {}
                }
                if !a.is_empty() {
                    l.positionen.insert(grund, a);
                }
            }
            Self::StandFesthalten { name } => {
                l.festhalten(Stand::mit_kosten(name, datum, v, book, None))?;
            }
            Self::StandLoeschen { name } => l.loeschen(name)?,
        }
        l.pruefe()?;
        if b.costs == book.costs {
            return Err("Am Leistungsverzeichnis ändert sich nichts.".into());
        }
        Ok(b)
    }
    fn text(&self, v: &Verzeichnis) -> String {
        let nummer = |k: &String| v.position(k).map_or_else(|| "Position".into(), |p| format!("Position {}", p.nummer));
        match self {
            Self::Text { position, .. } => format!("{}: Text geändert", nummer(position)),
            Self::Gewerk { position, .. } => format!("{}: Gewerk geändert", nummer(position)),
            Self::StandFesthalten { name } => format!("Stand „{}“ festgehalten", name.trim()),
            Self::StandLoeschen { name } => format!("Stand „{}“ gelöscht", name.trim()),
        }
    }
    /// Ein Schritt im Verlauf.
    pub fn ausfuehren(&self, p: &mut Plan) -> R<String> {
        if p.proposal.is_some() {
            return Err("Bitte zuerst den offenen Vorschlag abschließen.".into());
        }
        let v = p.leistungsverzeichnis();
        let book = self.anwenden(&p.book, &v, &crate::bestand::ansicht::heute())?;
        p.try_commit_all(p.doc.clone(), book, false)?;
        Ok(self.text(&v))
    }
}

impl Plan {
    /// Leistungsverzeichnis zum heutigen Modell, ohne Zwischenspeicher.
    pub(crate) fn leistungsverzeichnis(&self) -> Verzeichnis {
        aus_modell(&self.doc, &self.book)
    }
}
/// Leistungsverzeichnis zu einem Modell, etwa zu einer gemerkten Variante.
pub(crate) fn aus_modell(doc: &Doc, book: &Book) -> Verzeichnis {
    let k = katalog::fuer(book);
    kosten::gebaeude(&mut Speicher::default(), doc, book, k.as_deref(), &Abbruch::default())
        .map(|g| lesen(doc, book, &g, k.as_deref()))
        .unwrap_or_default()
}
