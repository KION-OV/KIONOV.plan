//! PLN-11 · Ausgegebene Fassungen. Das Protokoll hält je Ausgabe die Blätter,
//! den Modellstand und die Markierungen fest. Daraus lässt sich jede Fassung
//! wieder zeichnen und die nächste mit ihr vergleichen. Eine ausgegebene
//! Fassung wird nie geändert.
use super::revision::{self, Entry};
use super::vergleich::Bereich;
use super::*;
use std::collections::BTreeMap;
use std::path::Path;
use std::rc::Rc;

/// Zeile der Revisionstabelle im Plankopf.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Revision {
    pub index: String,
    pub datum: String,
    pub text: String,
    pub geprueft: String,
}
/// Längster Kurztext einer Änderung.
pub(super) const KURZTEXT: usize = 80;
/// So viele Zeilen behält ein Blatt. Der Plankopf zeigt die letzten vier.
const ZEILEN: usize = 64;

/// Freigabe einer Ausgabe. Es gibt sie nur mit dem Namen einer Person, und
/// kein Auftrag des KI-Agenten kann sie erzeugen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Freigabe(String);
impl Freigabe {
    pub fn neu(person: &str) -> Result<Self, String> {
        let person = person.trim();
        if person.chars().filter(|c| c.is_alphabetic()).count() < 2 || !valid_text(person, 80) {
            return Err("Bitte den Namen der prüfenden Person eintragen.".into());
        }
        let wort: String = person.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect();
        let kein_mensch = ["ki", "ai", "kiagent", "aiagent", "agent", "assistent", "assistenz", "assistant", "bot", "kionov"];
        if kein_mensch.contains(&wort.as_str()) {
            return Err("Eine Ausgabe kann nur eine Person freigeben. Bitte deren Namen eintragen.".into());
        }
        Ok(Self(person.into()))
    }
    pub fn person(&self) -> &str {
        &self.0
    }
}

/// Alles, was zum erneuten Zeichnen einer Ausgabe nötig ist.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Fassung {
    /// Wer geprüft und freigegeben hat.
    pub person: String,
    /// Modellstand der laufenden Blätter und der Projektangaben.
    pub stand: u32,
    pub blaetter: Vec<Sheet>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub secondary: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub terms: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dates: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub numbers: Option<usize>,
    /// PLN-18: Plankopf der Ausführungspläne bei dieser Ausgabe.
    #[serde(default, skip_serializing_if = "super::ausfuehrungsblatt::Kopfangaben::ist_leer")]
    pub kopf: super::ausfuehrungsblatt::Kopfangaben,
    /// Markierungen nach Blattnummer, in Papiermillimetern.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub bereiche: BTreeMap<String, Vec<Bereich>>,
    /// Prüfsumme von Planbuch.pdf dieser Ausgabe.
    pub pdf: String,
}
impl Fassung {
    pub fn staende(&self) -> impl Iterator<Item = u32> + '_ {
        self.blaetter.iter().filter_map(|p| p.stand).chain([self.stand])
    }
}

/// Prüft Kurztext und Revisionszeilen eines Blatts.
pub(super) fn zeilen_gueltig(p: &Sheet) -> bool {
    valid_text(&p.aenderung, KURZTEXT)
        && p.revisionen.len() <= ZEILEN
        && p.revisionen.iter().all(|r| {
            valid_text(&r.index, 12)
                && crate::ausgabe::date_ok(&r.datum)
                && valid_text(&r.text, KURZTEXT)
                && valid_text(&r.geprueft, 80)
        })
}
pub(super) fn pruefen(s: &Sheets) -> Result<(), String> {
    let da: BTreeSet<u32> = s.staende.iter().map(|x| x.nr).collect();
    for e in &s.log {
        let Some(f) = &e.fassung else { continue };
        let sprachen = [f.secondary, f.terms, f.dates, f.numbers];
        f.kopf.pruefen().map_err(|t| format!("Ausgabe {:02} · {t}", e.number))?;
        let gut = Freigabe::neu(&f.person).is_ok()
            && revision::hex(&f.pdf)
            && !f.blaetter.is_empty()
            && sprachen.into_iter().flatten().all(|l| l <= 3)
            && f.staende().all(|nr| da.contains(&nr))
            && f.bereiche.iter().all(|(nr, b)| {
                b.len() <= 4096 && b.iter().all(Bereich::gueltig) && f.blaetter.iter().any(|p| p.nr == *nr)
            });
        if !gut {
            return Err(format!("Ausgabe {:02} · Die festgehaltene Fassung ist ungültig.", e.number));
        }
        blaetter_pruefen(&f.blaetter).map_err(|t| format!("Ausgabe {:02} · {t}", e.number))?;
    }
    Ok(())
}
/// Neue Zeile im Plankopf. Die ältesten entfallen erst nach vielen Ausgaben.
pub(super) fn eintragen(p: &mut Sheet, r: Revision) {
    p.revisionen.push(r);
    let zu_viel = p.revisionen.len().saturating_sub(ZEILEN);
    p.revisionen.drain(..zu_viel);
}
/// Reicht der Platz nicht, entfallen die ältesten Fassungen aus dem Projekt.
/// Ihre Pakete bleiben. Liefert die betroffenen Ausgaben.
pub(super) fn platz_schaffen(s: &mut Sheets) -> Vec<usize> {
    let mut weg = Vec::new();
    s.aufraeumen();
    while !stand::passt(s) {
        let Some(e) = s.log.iter_mut().find(|e| e.fassung.is_some()) else { break };
        e.fassung = None;
        weg.push(e.number);
        s.aufraeumen();
    }
    weg
}

/// Womit ein Blatt verglichen wird.
pub(super) enum Basis<'a> {
    /// Das Blatt war noch in keiner Ausgabe.
    Keine,
    /// Eine Ausgabe aus einer früheren Programmversion, nur mit Prüfsummen.
    Pruefsummen,
    Blatt { blatt: &'a Sheet, stand: String, modell: Rc<(Doc, Book)> },
}
pub(super) fn basis<'a>(s: &'a Sheets, nr: &str, b: &Book) -> Basis<'a> {
    if !s.last.as_ref().is_some_and(|l| l.hat(nr)) {
        return Basis::Keine;
    }
    let Some(f) = s.log.last().and_then(|e| e.fassung.as_ref()) else { return Basis::Pruefsummen };
    let Some(blatt) = f.blaetter.iter().find(|p| p.nr == nr) else { return Basis::Keine };
    match stand::modell_nr(s, blatt.stand.unwrap_or(f.stand), b) {
        Ok((stand, modell)) => Basis::Blatt { blatt, stand, modell },
        Err(_) => Basis::Pruefsummen,
    }
}

/// Eine frühere Ausgabe, nur zum Lesen.
pub(super) struct Geoeffnet {
    pub titel: String,
    pub hinweis: String,
    pub sheets: Sheets,
    pub seite: usize,
    doc: Doc,
    book: Book,
    /// Markierungen aus dem Protokoll. Ein Paket bringt seinen Vergleich mit.
    bereiche: Option<BTreeMap<String, Vec<Bereich>>>,
    pdf: Original,
}
enum Original {
    Pruefsumme(String),
    Datei(Vec<u8>),
}
impl Geoeffnet {
    /// Aus dem Projekt, mit dem festgehaltenen Modellstand.
    pub fn aus_projekt(s: &Sheets, ausgabe: usize) -> Result<Self, String> {
        let e = s.log.iter().find(|e| e.number == ausgabe).ok_or("Diese Ausgabe fehlt im Protokoll.")?;
        let f = e.fassung.as_ref().ok_or("Diese Ausgabe steht nur in ihrem Paketordner.")?;
        let (doc, book) = stand::lesen(s, f.stand)?;
        let benutzt: BTreeSet<u32> = f.staende().collect();
        let sheets = Sheets {
            pages: f.blaetter.clone(),
            secondary: f.secondary,
            terms: f.terms,
            dates: f.dates,
            numbers: f.numbers,
            kopf: f.kopf.clone(),
            staende: s.staende.iter().filter(|x| benutzt.contains(&x.nr)).cloned().collect(),
            ..Default::default()
        };
        Ok(Self {
            titel: format!("Ausgabe {:02} · {}", e.number, e.date),
            hinweis: format!("Geprüft und freigegeben von {}", f.person),
            sheets,
            seite: 0,
            doc,
            book,
            bereiche: Some(f.bereiche.clone()),
            pdf: Original::Pruefsumme(f.pdf.clone()),
        })
    }
    /// Aus einem geprüften Paketordner, auch für Ausgaben früherer Versionen.
    pub fn aus_paket(e: &Entry, dir: &Path) -> Result<Self, String> {
        let files = revision::checked_files(e, dir, true)?;
        let datei = |name: &str| files.iter().find(|f| f.0 == name).map(|f| f.1.clone()).ok_or_else(|| format!("{name} fehlt."));
        let (doc, mut book) = crate::detail::decode(&datei("Projekt.kionov.json")?)?;
        let sheets = std::mem::take(&mut book.sheets);
        Ok(Self {
            titel: format!("Ausgabe {:02} · {}", e.number, e.date),
            hinweis: "Aus dem Paketordner. Manifest und Prüfsummen stimmen.".into(),
            sheets,
            seite: 0,
            doc,
            book,
            bereiche: None,
            pdf: Original::Datei(datei("Planbuch.pdf")?),
        })
    }
    fn marken(&self) -> layout::Marken<'_> {
        self.bereiche.as_ref().map_or(layout::Marken::Vergleich, layout::Marken::Fest)
    }
    pub fn blatt(&self, ix: usize) -> Result<layout::Layout, String> {
        layout::compose_mit(&self.doc, &self.book, &self.sheets, ix, &self.marken())
    }
    /// Das ausgegebene Planbuch. Zeichnet eine neuere Programmversion es
    /// anders, gilt nur die Datei im Paketordner.
    pub fn pdf(&self) -> Result<Vec<u8>, String> {
        match &self.pdf {
            Original::Datei(d) => Ok(d.clone()),
            Original::Pruefsumme(soll) => {
                let d = layout::pdf_mit(&self.doc, &self.book, &self.sheets, &self.marken())?;
                if crate::referenzen::sha256(&d) != *soll {
                    return Err("Diese Programmversion zeichnet die Fassung anders als bei der Ausgabe. Das Original steht im Paketordner.".into());
                }
                Ok(d)
            }
        }
    }
}

impl Sheets {
    /// Kurztext der nächsten Ausgabe. Von Hand und vom Agenten derselbe Weg.
    pub(super) fn aenderung_setzen(&mut self, nr: &str, text: &str) -> Result<(), String> {
        if !valid_text(text, KURZTEXT) {
            return Err(format!("Der Kurztext darf höchstens {KURZTEXT} Zeichen lang sein."));
        }
        let p = self.pages.iter_mut().find(|p| p.nr.trim().eq_ignore_ascii_case(nr.trim()));
        p.ok_or_else(|| format!("Das Blatt {} fehlt im Planbuch.", nr.trim()))?.aenderung = text.into();
        Ok(())
    }
}
