//! Planblätter als PDF. Die Blätter zeichnet `planblatt`. Titel und
//! Modellstand kommen als Dokumentangaben hinzu, die Blätter bleiben dabei
//! Byte für Byte gleich (Anhang nach ISO 32000-1, 7.5.6).
use super::angaben::{Achsen, Angaben};
use super::R;
use crate::{detail::Book, kern::Doc};

pub(super) fn schreiben(doc: &Doc, book: &Book, a: &Angaben) -> R<Vec<u8>> {
    anhang(crate::planblatt::pdf_all(doc, book, &book.meta)?, a)
}

/// PDF-Text als UTF-16 mit Kennung, damit jede Schrift erhalten bleibt.
fn text(t: &str) -> String {
    let mut s = String::from("<FEFF");
    for u in t.encode_utf16() {
        s.push_str(&format!("{u:04X}"));
    }
    s.push('>');
    s
}
/// Zahl hinter dem letzten Vorkommen von `wort`.
fn zahl(pdf: &[u8], wort: &[u8]) -> Option<usize> {
    let i = pdf.windows(wort.len()).rposition(|w| w == wort)? + wort.len();
    let ziffern: Vec<u8> = pdf[i..]
        .iter()
        .copied()
        .skip_while(u8::is_ascii_whitespace)
        .take_while(u8::is_ascii_digit)
        .collect();
    std::str::from_utf8(&ziffern).ok()?.parse().ok()
}

fn anhang(mut pdf: Vec<u8>, a: &Angaben) -> R<Vec<u8>> {
    let kaputt = "Das Planblatt hat kein lesbares Dateiende.";
    let vorher = zahl(&pdf, b"startxref").ok_or(kaputt)?;
    let nummer = zahl(&pdf, b"/Size").ok_or(kaputt)?;
    let m = &a.meta;
    let ort = pdf.len();
    let mut neu = format!(
        "{nummer} 0 obj\n<< /Title {} /Author {} /Subject {} /Keywords {} /Creator {} >>\nendobj\n",
        text(&format!("{} · {} · {}", m.project, m.code, m.revision)),
        text(&m.author),
        text(&a.kurz()),
        text(&a.kopf(Achsen::Keine).join("; ")),
        text("KIONOV.plan"),
    );
    let tabelle = ort + neu.len();
    neu.push_str(&format!(
        "xref\n{nummer} 1\n{ort:010} 00000 n \ntrailer\n<< /Size {} /Root 1 0 R /Info {nummer} 0 R /Prev {vorher} >>\nstartxref\n{tabelle}\n%%EOF\n",
        nummer + 1
    ));
    pdf.extend_from_slice(neu.as_bytes());
    Ok(pdf)
}
