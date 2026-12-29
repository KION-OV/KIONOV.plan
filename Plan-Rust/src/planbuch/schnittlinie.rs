//! PLN-05 · Schnitte durch benannte Schnittlinien. Die Linie A–A bleibt die
//! eigene Quelle „Schnitt“ des Planbuchs.
use super::blattarten::{Angebot, Blattart, Vorlage, Zeichnung};
use super::layout::Textlage;
use crate::{ausgabe::Meta, detail::Book, kern::Doc};

pub(super) const NAME: &str = "schnittlinie";

pub(crate) static BLATTART: Blattart = Blattart {
    name: NAME,
    kuerzel: "S",
    massstaebe: &[20, 50, 100, 200],
    titel,
    angebot,
    zeichnen,
    ausfuehrung: false,
};

fn titel(m: &Meta, _: &Book, linie: &str) -> String {
    format!("{}  ·  {linie}", m.t("Schnitt", "Sezione", "Section", "Coupe"))
}
fn angebot(_: &Doc, b: &Book) -> Vec<Angebot> {
    b.section_lines.keys().map(|k| Angebot { objekt: k.clone(), massstab: 100, im_satz: true }).collect()
}
/// Kurzzeichen am Linienende im Grundriss.
pub(super) fn marke(linie: &str) -> String {
    match crate::ausfuehrung::schnittlinien::zeichen(linie) {
        Some(z) => z.to_owned(),
        None => linie.chars().take(2).collect::<String>().trim().to_owned(),
    }
}
fn zeichnen(v: &Vorlage<'_>) -> Result<Zeichnung, String> {
    zeichnen_mit(v, Textlage::Automatisch)
}
/// PLN-11: Mit `Textlage::Offen` für den Vergleich zweier Fassungen.
pub(super) fn zeichnen_mit(v: &Vorlage<'_>, texte: Textlage) -> Result<Zeichnung, String> {
    let linie = v.book.section_lines.get(v.objekt).ok_or("Diese Schnittlinie gibt es im Modell nicht mehr.")?;
    let ix = v.book.house.as_ref().map_or(0, |h| h.datum.ground);
    let (bild, verweise) = super::layout::schnitt(v.doc, v.book, *linie, ix, v.massstab, v.meta.lang, v.zahlen, texte)?;
    Ok(Zeichnung { bild, verweise, ..Default::default() })
}
