//! PLN-11 · Zustände für die Prüfbilder. Die Ausgaben laufen über dieselben
//! Funktionen wie im Planbuch, nur ohne Paketordner.
use super::fassung::{Freigabe, Geoeffnet};
use super::revision;
use super::*;
use crate::anschlusskante::{Befehl, Freiraum};

const PERSON: &str = "Mara Beispiel";

impl Plan {
    /// Trägt eine Ausgabe des Beispielplanbuchs in das Protokoll ein.
    fn revision_eintragen(&mut self) -> Result<(), String> {
        let r = revision::prepare(&self.doc, &self.book, &self.book.sheets, &Freigabe::neu(PERSON)?)?;
        self.book.sheets = r.sheets;
        Ok(())
    }
    /// Musterhaus mit Ausgabe 01. Danach ist der seitliche Anschlag von
    /// Fenster 18 von 28 auf 40 mm vergrößert. `ausgaben` zählt die Ausgaben.
    pub(crate) fn revision_muster(&mut self, ausgaben: usize) -> Result<(), String> {
        self.sample_sheets();
        self.sheets = Default::default();
        self.revision_eintragen()?;
        let freiraum = Freiraum { anschlag_seitlich: Some(40.), quelle: "Aufmaß".into(), ..Default::default() };
        self.freiraum(&Befehl::Setzen { teil: 18, freiraum })?;
        if ausgaben > 1 {
            self.book.sheets.aenderung_setzen("A-02", "Äußere Laibung nach Aufmaß")?;
            self.revision_eintragen()?;
        }
        Ok(())
    }
    /// Öffnet die Liste vor der Freigabe.
    pub(crate) fn revision_abgleich_zeigen(&mut self) -> Result<(), String> {
        self.open_sheets();
        self.sheets.abgleich = Some(revision::abgleichen(&self.doc, &self.book, &self.sheets.draft)?);
        Ok(())
    }
    /// Öffnet die Prüfansicht mit einer Beispielperson.
    pub(crate) fn revision_pruefung_zeigen(&mut self) -> Result<(), String> {
        self.open_sheets();
        self.sheets.person = PERSON.into();
        self.sheets.review = Some(revision::prepare(&self.doc, &self.book, &self.sheets.draft, &Freigabe::neu(PERSON)?)?);
        Ok(())
    }
    /// Öffnet eine frühere Fassung zum Lesen.
    pub(crate) fn revision_fassung_zeigen(&mut self, ausgabe: usize, blatt: usize) -> Result<(), String> {
        self.open_sheets();
        let mut f = Geoeffnet::aus_projekt(&self.book.sheets, ausgabe)?;
        f.seite = blatt;
        self.sheets.fassung = Some(Box::new(f));
        Ok(())
    }
}
