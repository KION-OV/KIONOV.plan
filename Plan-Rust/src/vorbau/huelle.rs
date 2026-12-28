//! Raumform eines Wintergartens für das Zonenmodell der Analyse.
//!
//! Der Raum ist unter dem Glasdach niedriger als das Geschoss. Höhe, Volumen
//! und obere Hülle kommen deshalb von hier. Über dem Anschluss liegt die
//! Hauswand an der Außenluft.
use super::geometrie::Flucht;
use super::*;

/// Ein Wintergarten, dessen Dach auf den Raum passt.
#[derive(Clone, Debug)]
pub(crate) struct Raumform {
    pub ebene: usize,
    pub waende: [u32; 3],
    pub hauswand: u32,
    pub anschluss: f64,
    /// Fläche beider Giebeldreiecke.
    pub giebel: f64,
    pub produkt: Option<Produkt>,
    /// Höhe je Meter.
    gefaelle: f64,
    flucht: Flucht,
}
impl Raumform {
    /// Lichte Höhe unter dem Glasdach an dieser Stelle.
    pub fn hoehe(&self, p: Pt) -> f64 {
        self.anschluss - self.gefaelle * self.flucht.lage(p)[1]
    }
    /// Mittlere Höhe über einer Raumkontur.
    pub fn mittlere(&self, kontur: &[Pt]) -> f64 {
        let (mut inhalt, mut flaeche) = (0., 0.);
        for d in crate::platte::dreiecke(kontur) {
            let a = crate::platte::flaeche(&d);
            inhalt += a * d.iter().map(|p| self.hoehe(*p)).sum::<f64>() / 3.;
            flaeche += a;
        }
        if flaeche > 0. {
            inhalt / flaeche
        } else {
            self.anschluss
        }
    }
    /// Glasdach über einer Grundfläche.
    pub fn dach(&self, grund: f64) -> f64 {
        grund * 1f64.hypot(self.gefaelle)
    }
}

/// Raumformen aller gültigen Wintergärten.
pub(crate) fn raumformen(doc: &Doc, book: &Book) -> Vec<Raumform> {
    if book.vorbauten.wintergaerten.is_empty() {
        return Vec::new();
    }
    auswerten(doc, book)
        .into_iter()
        .filter(Stand::gueltig)
        .filter_map(|s| {
            let w = book.vorbauten.wintergarten(&s.id)?;
            let m = w.masse(doc, book).ok()?;
            Some(Raumform {
                ebene: m.flucht.ebene,
                waende: w.waende,
                hauswand: w.wand,
                anschluss: w.anschluss,
                giebel: 2. * s.werte?.raum?.giebel,
                produkt: w.produkt.clone(),
                gefaelle: m.gefaelle(w.anschluss),
                flucht: m.flucht,
            })
        })
        .collect()
}
