//! Aufträge an die Listen. Fenster und KI-Agent senden denselben Auftrag.
use super::{Art, Blattliste, Sicht};
use crate::app::Plan;
use crate::detail::Book;
use crate::kern::Doc;
use crate::planbuch::Gelegt;
use serde::{Deserialize, Serialize};

pub(super) type R<T> = Result<T, String>;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "auftrag", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Auftrag {
    /// Liste auf Planblätter legen oder ihre Blätter an die Länge anpassen.
    AufBlaetter {
        liste: Art,
        #[serde(default)]
        sicht: Sicht,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        geschoss: Option<usize>,
    },
    /// Zahlen je Bauzustand. Ändert nichts.
    Auskunft {
        liste: Art,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        geschoss: Option<usize>,
    },
}
impl Auftrag {
    pub fn aus_json(text: &str) -> R<Self> {
        serde_json::from_str(text).map_err(|e| format!("Listenauftrag unlesbar: {e}"))
    }

    /// Reine Fachoperation ohne Seiteneffekt.
    pub fn anwenden(&self, d: &Doc, book: &Book) -> R<(Book, Gelegt)> {
        let Self::AufBlaetter { liste, sicht, geschoss } = self else {
            return Err("Die Auskunft ändert nichts. Es gibt nichts zu übernehmen.".into());
        };
        pruefe_geschoss(book, *geschoss)?;
        let mut b = book.clone();
        let l = Blattliste { art: *liste, sicht: *sicht, geschoss: *geschoss, teil: 0 };
        let gelegt = b.sheets.liste_legen(d, book, l)?;
        Ok((b, gelegt))
    }

    /// Ein Schritt im Verlauf.
    pub fn ausfuehren(&self, p: &mut Plan) -> R<String> {
        if p.proposal.is_some() {
            return Err("Bitte zuerst den offenen Vorschlag abschließen.".into());
        }
        if p.sheets.open {
            return Err("Bitte zuerst das Planbuch schließen.".into());
        }
        let (book, g) = self.anwenden(&p.doc, &p.book)?;
        let text = match (g.neu.len(), g.entfernt.len()) {
            (0, weg) => format!("{weg} überzählige Listenblätter entfernt"),
            (1, 0) => format!("Liste auf Blatt {} gelegt", g.neu[0].0),
            (n, 0) => format!("Liste auf {n} Blätter ab {} gelegt", g.neu[0].0),
            (n, weg) => format!("{n} Listenblätter angelegt, {weg} entfernt"),
        };
        p.try_commit_all(p.doc.clone(), book, false)?;
        p.note(format!("{text}. Strg+Z nimmt es zurück."), false);
        Ok(text)
    }
}

pub(super) fn pruefe_geschoss(book: &Book, geschoss: Option<usize>) -> R<()> {
    match geschoss {
        Some(ix) if ix >= super::grundlage::ebenen(book) => Err("Dieses Geschoss gibt es nicht.".into()),
        _ => Ok(()),
    }
}
