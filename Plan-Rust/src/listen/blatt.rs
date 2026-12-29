//! Listen auf dem Planblatt. Gespeichert ist nur die Auswahl, die Zeilen
//! entstehen beim Zeichnen aus dem Modell. Eine lange Liste läuft über
//! mehrere Blätter.
use super::{auswahl, Art, Sicht, Spalte, Zeile};
use crate::ausgabe::Meta;
use crate::detail::Book;
use crate::kern::Doc;
use crate::planblatt::{width, Drawing};
use eframe::egui::{pos2, vec2, Rect};
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::sync::Arc;

/// Größte Breite einer Liste in mm. Sie passt mit Rand auf A3 quer.
pub(crate) const BREITE: f32 = 380.;
/// Zeilen je Blatt.
pub(crate) const ZEILEN: usize = 38;
const HOCH: f32 = 5.;
const KOPF: f32 = 7.;
const SCHRIFT: f32 = 2.6;
/// Kleinste Schrift, darunter kürzt [`Drawing::field`].
const KLEIN: f32 = 2.45;
const TINTE: u32 = 0x112033;
const GRAU: u32 = 0x526278;
const LINIE: u32 = 0xd7dfe8;

/// Auswahl einer Liste und welches Stück davon auf dem Blatt steht.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Blattliste {
    pub art: Art,
    #[serde(default)]
    pub sicht: Sicht,
    /// Ohne Angabe alle Geschosse.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub geschoss: Option<usize>,
    /// Stück der Liste ab 0.
    #[serde(default)]
    pub teil: usize,
}
impl Blattliste {
    /// Dieselbe Liste, unabhängig vom Stück.
    pub fn gleiche_liste(&self, o: &Self) -> bool {
        Self { teil: 0, ..*self } == Self { teil: 0, ..*o }
    }
    pub fn titel(&self, m: &Meta, book: &Book) -> String {
        let mut t = self.art.titel(m).to_owned();
        if !book.phases.is_empty() {
            t.push_str(&format!("  ·  {}", self.sicht.titel(m)));
        }
        if let Some(ix) = self.geschoss {
            t.push_str(&format!("  ·  {}", book.level_label(ix, m.lang, false)));
        }
        if self.teil > 0 {
            t.push_str(&format!("  ·  {} {}", m.t("Teil", "Parte", "Part", "Partie"), self.teil + 1));
        }
        t
    }
}

type Merker = Option<(Doc, Box<Book>, BTreeMap<Art, Arc<Vec<Zeile>>>)>;
thread_local! {
    /// Das Planbuch zeichnet laufend neu. Gelesen wird nur nach einer Änderung.
    static LETZTER: RefCell<Merker> = const { RefCell::new(None) };
}
fn stand(doc: &Doc, book: &Book, art: Art) -> Arc<Vec<Zeile>> {
    LETZTER.with(|l| {
        let mut l = l.borrow_mut();
        if !l.as_ref().is_some_and(|(d, b, _)| d == doc && **b == *book) {
            *l = Some((doc.clone(), Box::new(book.clone()), BTreeMap::new()));
        }
        let (_, _, listen) = l.as_mut().expect("Stand");
        listen.entry(art).or_insert_with(|| Arc::new(super::zeilen(doc, book, art))).clone()
    })
}

/// Zahl der Zeilen in dieser Liste.
pub(crate) fn anzahl(doc: &Doc, book: &Book, l: &Blattliste) -> usize {
    auswahl(&stand(doc, book, l.art), l.sicht, l.geschoss).len()
}
/// Zahl der Blätter, die diese Liste braucht.
pub(crate) fn teile(doc: &Doc, book: &Book, l: &Blattliste) -> usize {
    anzahl(doc, book, l).div_ceil(ZEILEN).max(1)
}

/// Zeichen, die eine PDF-Standardschrift nicht kennt.
pub(crate) fn druckbar(t: &str) -> String {
    t.chars()
        .map(|c| match c {
            '\u{2212}' => '–',
            '≥' => '>',
            '≤' => '<',
            c if (' '..='\u{ff}').contains(&c) || "€‚ƒ„…†‡ˆ‰Š‹ŒŽ‘’“”•–—˜™š›œžŸ".contains(c) => c,
            _ => '?',
        })
        .collect()
}

pub(crate) fn zeichnen(doc: &Doc, book: &Book, m: &Meta, zahlen: &Meta, l: &Blattliste) -> Result<Drawing, String> {
    if l.geschoss.is_some_and(|ix| ix >= super::grundlage::ebenen(book)) {
        return Err("Das Geschoss der Liste fehlt.".into());
    }
    let alle = stand(doc, book, l.art);
    let zeilen = auswahl(&alle, l.sicht, l.geschoss);
    let spalten = Spalte::blatt(l.art);
    let breite: f32 = spalten.iter().map(|s| s.1).sum();
    let mut d = Drawing::default();
    d.fill(Rect::from_min_size(pos2(0., 0.), vec2(breite, KOPF)), 0xe7f4f4);
    let zelle = |d: &mut Drawing, x: f32, y: f32, b: f32, t: &str, rechts: bool, fett: bool| -> bool {
        let (t, platz) = (druckbar(t), b - 2.);
        if rechts && width(&t, SCHRIFT, fett) <= platz {
            d.text(x + b - 1., y, t, SCHRIFT, TINTE, fett, 1);
            return false;
        }
        let gekuerzt = width(&t, KLEIN, fett) > platz;
        d.field(x + 1., y, &t, SCHRIFT, platz, fett);
        gekuerzt
    };
    let mut x = 0.;
    for (s, b) in spalten {
        zelle(&mut d, x, KOPF * 0.5, *b, s.titel(m), s.zahl(), true);
        x += b;
    }
    d.line(pos2(0., KOPF), pos2(breite, KOPF), 0.25, TINTE);
    let von = l.teil * ZEILEN;
    let hier = zeilen.iter().skip(von).take(ZEILEN);
    let mut gekuerzt = false;
    let mut y = KOPF;
    for z in hier {
        let mut x = 0.;
        for (s, b) in spalten {
            gekuerzt |= zelle(&mut d, x, y + HOCH * 0.5, *b, &z.text(*s, book, m, zahlen), s.zahl(), false);
            x += b;
        }
        y += HOCH;
        d.line(pos2(0., y), pos2(breite, y), 0.1, LINIE);
    }
    let fuss = if zeilen.is_empty() {
        m.t("Keine Einträge.", "Nessuna voce.", "No entries.", "Aucune entrée.").to_owned()
    } else if von >= zeilen.len() {
        m.t(
            "Die Liste ist kürzer geworden. Dieses Blatt wird nicht mehr gebraucht.",
            "L'elenco è più corto. Questa tavola non serve più.",
            "The list got shorter. This sheet is no longer needed.",
            "La liste est plus courte. Cette feuille n'est plus nécessaire.",
        )
        .to_owned()
    } else {
        let bis = (von + ZEILEN).min(zeilen.len());
        let mut t = format!(
            "{} {}–{bis} {} {}",
            m.t("Zeile", "Righe", "Rows", "Lignes"),
            von + 1,
            m.t("von", "di", "of", "sur"),
            zeilen.len()
        );
        if gekuerzt {
            t.push_str(m.t(
                ". Gekürzte Texte (…) stehen vollständig in der Datei.",
                ". I testi abbreviati (…) sono completi nel file.",
                ". Shortened texts (…) are complete in the file.",
                ". Les textes abrégés (…) figurent en entier dans le fichier.",
            ));
        }
        t
    };
    d.text(1., y + 3.5, fuss, KLEIN, GRAU, false, -1);
    Ok(d)
}
