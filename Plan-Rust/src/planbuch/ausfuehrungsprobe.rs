//! PLN-18 · Zustände für die Prüfbilder, über dieselben Aufträge wie von Hand.
use super::fassung::Freigabe;
use super::*;

const PERSON: &str = "Mara Beispiel";

impl Plan {
    /// Musterhaus mit allen Ausführungsplänen, die es heute gibt, und der
    /// Planliste. `kopf` füllt den Plankopf aus.
    pub(crate) fn ausfuehrung_muster(&mut self, kopf: bool) -> Result<(), String> {
        self.sample_sheets();
        self.sheets = Default::default();
        if kopf {
            let bauherrschaft = Some("Familie Beispiel".into());
            Auftrag::Plankopf { bauherrschaft, gezeichnet: Some("M. Beispiel".into()), hinweise: None }.ausfuehren(self)?;
        }
        if Auftrag::Ausfuehrungssatz.ausfuehren(self).is_err() {
            // Ohne eine Blattart der übrigen Pakete steht die Planliste allein.
            let blatt = ausfuehrungssatz::planlistenblatt(&self.doc, &self.book, &self.book.sheets)?;
            self.book.sheets.pages.insert(0, blatt);
        }
        Ok(())
    }
    /// Öffnet das erste Blatt der Art und wählt seinen ersten offenen Punkt.
    pub(crate) fn ausfuehrung_zeigen(&mut self, liste: bool) -> Result<(), String> {
        let s = &self.book.sheets;
        let blatt = s.pages.iter().position(|p| p.ausfuehrung.is_some() && planliste::auf(p) == liste);
        let ix = blatt.or_else(|| s.pages.iter().position(planliste::auf)).ok_or("Ausführungsplan fehlt.")?;
        let punkt = layout::compose(&self.doc, &self.book, s, ix)?.offen.into_iter().next();
        self.open_sheets();
        self.sheets.page = ix;
        self.sheets.punkt = punkt.map(|p| (ix, p));
        Ok(())
    }
    /// Übersicht vor der Ausgabe mit angekreuzter Freigabe, wo sie möglich ist.
    pub(crate) fn ausfuehrung_abgleich_zeigen(&mut self) -> Result<(), String> {
        self.open_sheets();
        let a = revision::abgleichen(&self.doc, &self.book, &self.sheets.draft)?;
        self.sheets.frei = a.iter().filter(|a| a.status.is_some() && a.offen.is_empty()).map(|a| a.nr.clone()).collect();
        self.sheets.person = PERSON.into();
        self.sheets.abgleich = Some(a);
        Ok(())
    }
    /// Trägt eine Ausgabe ein und gibt alle Blätter ohne offene Punkte frei.
    pub(crate) fn ausfuehrung_freigeben_probe(&mut self) -> Result<(), String> {
        let s = &self.book.sheets;
        let a = revision::abgleichen(&self.doc, &self.book, s)?;
        let frei = a.iter().filter(|a| a.status.is_some() && a.offen.is_empty()).map(|a| a.nr.clone()).collect();
        self.book.sheets = revision::prepare_mit(&self.doc, &self.book, s, &Freigabe::neu(PERSON)?, &frei)?.sheets;
        Ok(())
    }
}
