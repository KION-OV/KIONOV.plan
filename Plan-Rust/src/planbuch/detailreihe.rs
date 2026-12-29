//! DET-05 · Ein Fensteranschluss auf sechs Blättern, 1:100 bis 1:1.
use super::*;
use crate::detailstufe::MASSSTAEBE;

impl Source {
    /// Fensteranschluss mit Detailstufen statt Schnitt durch Sockel oder Decke.
    pub(super) fn fensteranschluss(&self) -> bool {
        matches!(self, Self::Detail(_, i) if CUTS.get(*i).is_some_and(|c| c.opening()))
    }
}
impl Sheets {
    /// Hängt sechs Blätter an und gibt den Index des ersten zurück. Jedes
    /// Blatt bekommt das kleinste Format, in das die Zeichnung passt. Bei
    /// einem Fehler bleibt das Planbuch unverändert.
    pub(super) fn detailreihe(&mut self, doc: &Doc, b: &Book, quelle: Source) -> Result<usize, String> {
        if !quelle.fensteranschluss() {
            return Err("Bitte Sohlbank, Laibung oder Sturz eines Fensters wählen.".into());
        }
        let erstes = self.pages.len();
        if erstes + MASSSTAEBE.len() > BLAETTER {
            return Err("Für sechs weitere Blätter ist im Planbuch kein Platz.".into());
        }
        let mut neu = self.clone();
        let titel = quelle.label(&b.meta, b);
        for massstab in MASSSTAEBE.into_iter().rev() {
            let nr = (1..)
                .map(|i| format!("D-{i:02}"))
                .find(|nr| !neu.pages.iter().any(|p| p.nr.trim().eq_ignore_ascii_case(nr)))
                .ok_or("Keine freie Blattnummer.")?;
            let ix = neu.pages.len();
            neu.pages.push(Sheet {
                nr,
                name: format!("{titel}  ·  1:{massstab}"),
                index: b.meta.revision.clone(),
                format: 0,
                views: vec![View::new(quelle.clone(), b, 14., 28., massstab)],
                ..Default::default()
            });
            let mut fehler = None;
            for format in 0..SIZES.len() {
                neu.pages[ix].format = format;
                fehler = layout::compose(doc, b, &neu, ix)?.errors.into_iter().next();
                if fehler.is_none() {
                    break;
                }
            }
            if let Some(e) = fehler {
                return Err(format!("1:{massstab} · {e}"));
            }
        }
        neu.validate()?;
        *self = neu;
        Ok(erstes)
    }
}
impl crate::app::Plan {
    /// Sechs Blätter zu einem Anschluss im Entwurf anlegen und eines davon
    /// zeigen, für die Fensterprobe.
    pub(crate) fn detailreihe_zeigen(&mut self, fenster: u32, schnitt: usize, blatt: usize) -> Result<(), String> {
        let quelle = Source::Detail(fenster, schnitt);
        let ix = self.sheets.draft.detailreihe(&self.doc, &self.book, quelle)?;
        self.sheets.page = ix + blatt;
        self.sheets.active = 0;
        Ok(())
    }
}
