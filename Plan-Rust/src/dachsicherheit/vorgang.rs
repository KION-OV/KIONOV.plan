//! Gemeinsame Fachoperation für Absturzsicherung und Schneefang. Bedienung und
//! KI-Agent übergeben denselben Vorgang, auch als JSON mit `"vorgang"`. Die
//! Prüfung liefert eine Vorschau. Übernommen wird sie als ein Schritt der
//! Projektgeschichte, Strg+Z nimmt ihn zurück.
use super::flaeche::Haut;
use super::kontrolle::{am_rand, Befund};
use super::*;
use crate::app::Plan;
use crate::baukoerper::dach::daecher;
use crate::detail::Book;
use crate::kern::Doc;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "vorgang", deny_unknown_fields)]
pub(crate) enum Vorgang {
    /// Grenzwerte eines Dachs, sie ersetzen die bisherigen.
    Grenzwerte { grenzwerte: Vorgabe },
    /// Neues Bauteil oder Ersatz des Bauteils mit derselben Kennung.
    Bauteil { bauteil: Bauteil },
    Entfernen { id: String },
    /// Anschlagpunkte entlang der freien Dachränder einer Fläche. Die
    /// Kennungen beginnen mit `id`.
    PunkteVorschlagen { id: String, dach: String, teil: usize, kante: usize },
    /// Schneefang parallel zur Traufe, an Gauben unterbrochen.
    SchneefangVorschlagen {
        id: String,
        dach: String,
        teil: usize,
        kante: usize,
        /// Zur Traufe, in der Dachfläche gemessen, in Metern.
        abstand: f64,
        /// Zu den Seiten der Dachfläche, zu Gauben und Modulen, in Metern.
        seite: f64,
    },
}

impl Vorgang {
    pub fn aus_json(text: &str) -> R<Self> {
        serde_json::from_str(text).map_err(|e| format!("Vorgang zur Dachsicherheit unlesbar: {e}"))
    }

    /// Reine Fachoperation ohne Seiteneffekt.
    pub fn anwenden(&self, alt: &Book) -> R<(Book, String)> {
        let mut book = alt.clone();
        let s = &mut book.dachsicherheit;
        let text = match self {
            Self::Grenzwerte { grenzwerte } => {
                grenzwerte.pruefe()?;
                let d = daecher(alt).iter().find(|d| d.id == grenzwerte.dach).ok_or("Das Dach fehlt.")?;
                s.vorgaben.retain(|v| v.dach != grenzwerte.dach);
                if Grenze::ALLE.iter().any(|g| grenzwerte.wert(*g).is_some()) {
                    s.vorgaben.push(grenzwerte.clone());
                    // Feste Reihenfolge, damit gleiche Angaben gleich bleiben.
                    s.vorgaben.sort_by(|a, b| a.dach.cmp(&b.dach));
                    format!("Grenzwerte für {} eingetragen", d.name)
                } else {
                    format!("Grenzwerte für {} entfernt", d.name)
                }
            }
            Self::Bauteil { bauteil } => {
                let mut neu = bauteil.clone();
                neu.pruefe()?;
                einordnen(alt, &mut neu)?;
                let was = format!("{} „{}“", neu.lage.titel(), neu.name.trim());
                match s.bauteile.iter_mut().find(|t| t.id == neu.id) {
                    Some(t) => {
                        *t = neu;
                        format!("{was} geändert")
                    }
                    None => {
                        s.bauteile.push(neu);
                        format!("{was} angelegt")
                    }
                }
            }
            Self::Entfernen { id } => {
                let i = s.bauteile.iter().position(|t| t.id == *id).ok_or("Das Bauteil fehlt.")?;
                let nutzt = |t: &&Bauteil| matches!(&t.lage, Lage::Seilsystem { punkte } if punkte.contains(id));
                if let Some(t) = s.bauteile.iter().find(nutzt) {
                    return Err(format!("{} hängt an diesem Punkt. Zuerst das Seilsystem ändern oder entfernen.", t.name));
                }
                let t = s.bauteile.remove(i);
                format!("{} „{}“ entfernt", t.lage.titel(), t.name.trim())
            }
            Self::PunkteVorschlagen { id, dach, teil, kante } => {
                let (neu, text) = vorschlag::punkte(alt, id, dach, (*teil, *kante))?;
                s.bauteile.extend(neu);
                text
            }
            Self::SchneefangVorschlagen { id, dach, teil, kante, abstand, seite } => {
                let (neu, text) = vorschlag::schneefang(alt, id, dach, (*teil, *kante), *abstand, *seite)?;
                s.bauteile.extend(neu);
                text
            }
        };
        if book.dachsicherheit == alt.dachsicherheit {
            return Err("Die Angaben zur Dachsicherheit sind unverändert.".into());
        }
        book.dachsicherheit.revision = book.dachsicherheit.revision.saturating_add(1);
        book.dachsicherheit.pruefe()?;
        if let Self::Bauteil { bauteil } = self {
            passt(&book, &bauteil.id)?;
        }
        Ok((book, text))
    }
}

/// Ordnet jede Stelle der Dachfläche zu, auf der sie liegt.
fn einordnen(b: &Book, t: &mut Bauteil) -> R<()> {
    let d = daecher(b).iter().find(|d| d.id == t.dach).ok_or("Das Dach fehlt.")?;
    let h = Haut::neu(d)?;
    for o in t.lage.orte_mut() {
        let f = h.flaeche_an(o.ort).ok_or_else(|| format!("{}: Die Stelle liegt nicht auf dem Dach.", t.name))?;
        if !h.liegt_auf((o.teil, o.kante), o.ort) {
            (o.teil, o.kante) = (f.teil, f.kante);
        }
    }
    Ok(())
}
/// Ein neues Geländer steht am Dachrand, ein neuer Schneefang liegt frei und
/// parallel zur Traufe. Spätere Dachänderungen meldet die Kontrolle.
fn passt(b: &Book, id: &str) -> R<()> {
    let Some(t) = b.dachsicherheit.bauteil(id) else { return Ok(()) };
    match &t.lage {
        Lage::Gelaender { strecken, .. } => {
            let d = daecher(b).iter().find(|d| d.id == t.dach).ok_or("Das Dach fehlt.")?;
            let h = Haut::neu(d)?;
            if strecken.iter().any(|s| am_rand(&h, s).1 > 0.) {
                return Err(format!("{}: Ein Geländer gehört an den freien Dachrand.", t.name));
            }
        }
        Lage::Schneefang { .. } => {
            let stand = auswerten(&Doc::default(), b);
            let befunde = stand.dach(&t.dach).map(|d| &d.befunde[..]).unwrap_or_default();
            let mangel = |x: &&Befund| x.stufe == Stufe::Mangel && x.bauteil.as_deref() == Some(id);
            if let Some(x) = befunde.iter().find(mangel) {
                return Err(x.text.clone());
            }
        }
        _ => {}
    }
    Ok(())
}

/// Führt die Angaben nach einer Dachänderung nach: Jede Stelle gehört danach
/// zur Fläche an derselben Stelle, auch wenn sich deren Nummer ändert. Mit
/// einem Dach entfallen seine Bauteile. Die Antwort nennt, was sich geändert
/// hat und welche Mängel neu sind.
pub(crate) fn nachfuehren(doc: &Doc, alt: &Book, neu: &mut Book) -> String {
    if neu.dachsicherheit.is_empty() {
        return String::new();
    }
    let vorher = neu.dachsicherheit.clone();
    let daecher_neu = daecher(neu).to_vec();
    let weg: Vec<&String> =
        daecher(alt).iter().map(|d| &d.id).filter(|id| !daecher_neu.iter().any(|d| d.id == **id)).collect();
    let s = &mut neu.dachsicherheit;
    s.vorgaben.retain(|v| !weg.contains(&&v.dach));
    s.bauteile.retain(|t| !weg.contains(&&t.dach));
    let entfallen = vorher.bauteile.len() - s.bauteile.len();
    let mut verlegt = 0;
    for d in &daecher_neu {
        if !s.bauteile.iter().any(|t| t.dach == d.id) {
            continue;
        }
        let Ok(h) = Haut::neu(d) else { continue };
        for t in s.bauteile.iter_mut().filter(|t| t.dach == d.id) {
            let mut anders = false;
            for o in t.lage.orte_mut() {
                if h.liegt_auf((o.teil, o.kante), o.ort) {
                    continue;
                }
                if let Some(f) = h.flaeche_an(o.ort) {
                    (o.teil, o.kante) = (f.teil, f.kante);
                    anders = true;
                }
            }
            verlegt += anders as usize;
        }
    }
    if *s != vorher {
        s.revision = s.revision.saturating_add(1);
    }
    let teile = |n: usize| if n == 1 { "1 Bauteil".to_owned() } else { format!("{n} Bauteile") };
    let mut out = String::new();
    if entfallen > 0 {
        out += &format!(" · {} der Dachsicherheit mit entfernt", teile(entfallen));
    }
    if verlegt > 0 {
        out += &format!(" · Dachsicherheit: {} der neuen Dachfläche zugeordnet", teile(verlegt));
    }
    let bisher = auswerten(doc, alt);
    let bekannt: Vec<&str> = bisher.daecher.iter().flat_map(|d| &d.befunde).map(|b| b.text.as_str()).collect();
    let stand = auswerten(doc, neu);
    let maengel: Vec<&str> = stand
        .daecher
        .iter()
        .flat_map(|d| d.fehler.iter().chain(d.befunde.iter().filter(|b| b.stufe == Stufe::Mangel).map(|b| &b.text)))
        .map(String::as_str)
        .filter(|t| !bekannt.contains(t))
        .collect();
    if let [erster, rest @ ..] = &maengel[..] {
        out += &format!(" · Dachsicherheit prüfen: {}", erster.trim_end_matches('.'));
        match rest.len() {
            0 => {}
            1 => out += " und ein weiterer Mangel",
            n => out += &format!(" und {n} weitere Mängel"),
        }
    }
    out
}

/// Geprüfte, noch nicht übernommene Änderung.
pub(crate) struct Wechsel {
    pub book: Book,
    pub text: String,
    /// Alle Dächer nach der Änderung.
    pub ergebnis: Auswertung,
    epoch: u64,
}

impl Plan {
    /// Prüft mehrere Vorgänge zusammen. Scheitert einer, bleibt alles.
    pub(crate) fn dachsicherheit_pruefen(&self, liste: &[Vorgang]) -> R<Wechsel> {
        if liste.is_empty() {
            return Err("Kein Vorgang zur Dachsicherheit.".into());
        }
        let mut book = self.book.clone();
        let mut texte = Vec::new();
        for v in liste {
            let (neu, text) = v.anwenden(&book)?;
            book = neu;
            texte.push(text);
        }
        let ergebnis = auswerten(&self.doc, &book);
        let text = texte.join(" · ") + &crate::solar::pruefhinweis(&self.book, &book);
        Ok(Wechsel { ergebnis, book, text, epoch: self.revision.epoch() })
    }
    pub(crate) fn dachsicherheit_uebernehmen(&mut self, w: Wechsel) -> R<String> {
        if w.epoch != self.revision.epoch() {
            return Err("Das Modell wurde inzwischen geändert. Dachsicherheit erneut prüfen.".into());
        }
        self.try_commit_all(self.doc.clone(), w.book, false)?;
        self.note(format!("{}. Strg+Z nimmt es zurück.", w.text), false);
        Ok(w.text)
    }
    /// Prüfen und Übernehmen in einem Schritt, für Bedienung und KI-Agent.
    pub(crate) fn dachsicherheit_setzen(&mut self, liste: &[Vorgang]) -> R<String> {
        let w = self.dachsicherheit_pruefen(liste)?;
        self.dachsicherheit_uebernehmen(w)
    }
}
