//! IFC-13 · Fachformate und DWG-Grenze.
//!
//! PDF, SVG, DXF, CSV, XLSX, OBJ und glTF geben denselben Modellstand aus.
//! Einheit, Achsen, Nullpunkt und Kennung des Stands stehen nur in
//! [`angaben`], der Umfang je Format nur in [`umfang`]. Fenster, KI-Agent und
//! Dateien lesen beides von dort. IFC schreibt weiterhin `ifc`.
use crate::{
    ausgabe::{Files, Meta},
    detail::Book,
    kern::Doc,
};
use std::sync::atomic::{AtomicBool, Ordering};

pub(crate) mod angaben;
mod fachauftrag;
pub(crate) mod fenster;
mod gltf;
mod modell;
mod obj;
mod pdf;
mod tabellen;
#[cfg(test)]
mod tests;
pub(crate) mod umfang;
pub(crate) mod xlsx;
pub(crate) mod zeichnung;

pub(crate) use fachauftrag::FACHAUFTRAG;
pub(crate) use fenster::Werkzeug;
pub(crate) use tabellen::Liste;

type R<T> = Result<T, String>;

/// Die Reihenfolge ist die des Fensters.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Format {
    #[default]
    Pdf,
    Dxf,
    Svg,
    Xlsx,
    Csv,
    Gltf,
    Obj,
    Dwg,
}
impl Format {
    pub(crate) const ALLE: [Self; 8] =
        [Self::Pdf, Self::Dxf, Self::Svg, Self::Xlsx, Self::Csv, Self::Gltf, Self::Obj, Self::Dwg];
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Pdf => "PDF",
            Self::Dxf => "DXF",
            Self::Svg => "SVG",
            Self::Xlsx => "XLSX",
            Self::Csv => "CSV",
            Self::Gltf => "glTF",
            Self::Obj => "OBJ",
            Self::Dwg => "DWG",
        }
    }
    /// glTF entsteht als eine Datei mit eingebetteten Daten.
    pub(crate) fn endung(self) -> &'static str {
        match self {
            Self::Pdf => "pdf",
            Self::Dxf => "dxf",
            Self::Svg => "svg",
            Self::Xlsx => "xlsx",
            Self::Csv => "csv",
            Self::Gltf => "glb",
            Self::Obj => "obj",
            Self::Dwg => "dwg",
        }
    }
    /// Gilt die Datei für ein einzelnes Geschoss?
    pub(crate) fn je_geschoss(self) -> bool {
        matches!(self, Self::Dxf | Self::Svg)
    }
}

/// Was eine einzelne Datei betrifft.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Auswahl {
    pub format: Format,
    /// Nur für DXF und SVG, von unten ab 0.
    pub geschoss: usize,
    /// Nur für CSV.
    pub liste: Liste,
}
impl Auswahl {
    /// Vorgeschlagener Dateiname mit Plannummer, Index und Sprache.
    pub(crate) fn dateiname(self, m: &Meta) -> String {
        let zusatz = match self.format {
            Format::Dxf | Format::Svg => format!("-{}-{}", m.t("Geschoss", "Piano", "Level", "Niveau"), self.geschoss),
            Format::Csv => format!("-{}", self.liste.datei()),
            Format::Xlsx => format!("-{}", m.t("Listen", "Elenchi", "Schedules", "Listes")),
            Format::Gltf | Format::Obj => format!("-{}", m.t("Modell", "Modello", "Model", "Modele")),
            Format::Pdf | Format::Dwg => String::new(),
        };
        format!("{}{zusatz}.{}", m.stem(), self.format.endung())
    }
}

fn abgebrochen(stop: &AtomicBool) -> R<()> {
    if stop.load(Ordering::Relaxed) {
        return Err("Abgebrochen.".into());
    }
    Ok(())
}
pub(crate) fn geschosse(book: &Book) -> usize {
    book.house.as_ref().map_or(1, |h| h.levels.len())
}
/// Steuerzeichen gehören in keine der Dateien.
fn klar(t: &str) -> String {
    t.chars().map(|c| if c.is_control() { ' ' } else { c }).collect()
}

/// Eine Datei aus dem übernommenen Modellstand.
pub(crate) fn erzeugen(doc: &Doc, book: &Book, w: Auswahl, stop: &AtomicBool) -> R<Vec<u8>> {
    let m = &book.meta;
    m.validate()?;
    abgebrochen(stop)?;
    let a = angaben::Angaben::aus(doc, book);
    match w.format {
        Format::Pdf => pdf::schreiben(doc, book, &a),
        Format::Svg => zeichnung::svg(doc, book, w.geschoss, &a).map(String::into_bytes),
        Format::Dxf => zeichnung::dxf(doc, book, w.geschoss, &a).map(String::into_bytes),
        Format::Csv => Ok(tabellen::csv(doc, book, w.liste, &a).into_bytes()),
        Format::Xlsx => tabellen::xlsx(doc, book, &a, stop),
        Format::Gltf => gltf::schreiben(&modell::bauen(doc, book, stop)?, &a),
        Format::Obj => Ok(obj::schreiben(&modell::bauen(doc, book, stop)?, &a).into_bytes()),
        Format::Dwg => Err(umfang::DWG_SPERRE.into()),
    }
}

/// Alle Formate zu einem Stand, dazu der Umfang als Text. DWG fehlt.
pub(crate) fn paket(doc: &Doc, book: &Book, stop: &AtomicBool) -> R<Files> {
    let m = &book.meta;
    m.validate()?;
    let a = angaben::Angaben::aus(doc, book);
    let z = umfang::Zahlen::aus(doc, book);
    let mut out: Files = Vec::new();
    let mut neu = |format, geschoss, liste, bytes| {
        out.push((Auswahl { format, geschoss, liste }.dateiname(m), bytes));
    };
    neu(Format::Pdf, 0, Liste::default(), pdf::schreiben(doc, book, &a)?);
    for ix in 0..geschosse(book) {
        abgebrochen(stop)?;
        neu(Format::Dxf, ix, Liste::default(), zeichnung::dxf(doc, book, ix, &a)?.into_bytes());
        neu(Format::Svg, ix, Liste::default(), zeichnung::svg(doc, book, ix, &a)?.into_bytes());
    }
    for liste in Liste::ALLE {
        abgebrochen(stop)?;
        neu(Format::Csv, 0, liste, tabellen::csv(doc, book, liste, &a).into_bytes());
    }
    neu(Format::Xlsx, 0, Liste::default(), tabellen::xlsx(doc, book, &a, stop)?);
    let netz = modell::bauen(doc, book, stop)?;
    neu(Format::Gltf, 0, Liste::default(), gltf::schreiben(&netz, &a)?);
    neu(Format::Obj, 0, Liste::default(), obj::schreiben(&netz, &a).into_bytes());
    out.push((format!("{}-Umfang.txt", m.stem()), umfang::text(&a, &z).into_bytes()));
    Ok(out)
}
