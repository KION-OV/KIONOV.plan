//! Maße, Brüstung und Nummer jeder Öffnung. Rohbaumaß ist die Wandaussparung.
//! Die Nummer ist dieselbe wie in Tür- und Fensterliste.
use super::hoehe::Angabe;
use super::mass;
use super::rohbau::{dot, Rohbau, Rohwand};
use super::Stil;
use crate::baukoerper::wandform::schichtung::Planlage;
use crate::detail::Book;
use crate::kern::{Doc, Item, Kind, Pt};
use crate::planblatt::Drawing;
use eframe::egui::Pos2;

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Oeffnung {
    pub id: u32,
    /// `F-01` oder `T-01`.
    pub nummer: String,
    pub fenster: bool,
    /// Kennung der Wand.
    pub wand: u32,
    /// Kanten der Rohbauöffnung auf der Wandachse, bei einem Bogen auf ihm.
    pub a: Pt,
    pub b: Pt,
    /// Rohbaumaße in Metern.
    pub breite: f64,
    pub hoehe: f64,
    /// Brüstung über OK Fertigfußboden des Geschosses.
    pub bruestung: f64,
    /// Brüstung über OK Rohdecke. `None`, solange der Fußbodenaufbau des
    /// Geschosses nicht festgelegt ist.
    pub bruestung_roh: Option<f64>,
    /// Lichte Breite und Höhe im Rahmen, mit Ausstattung der Öffnung.
    pub licht: Option<[f64; 2]>,
}
impl Oeffnung {
    pub fn mitte(&self) -> Pt {
        (self.a + self.b) * 0.5
    }
    /// Unterkante Sturz über OK Fertigfußboden.
    pub fn sturz(&self) -> f64 {
        self.bruestung + self.hoehe
    }
    /// Lage entlang der Achse einer geraden Wand, von klein nach groß.
    pub fn stationen(&self, w: &Rohwand) -> [f64; 2] {
        let (x, y) = (dot(self.a - w.a, w.u), dot(self.b - w.a, w.u));
        [x.min(y), x.max(y)]
    }
    /// Steht die Öffnung auf dem Fußboden?
    pub fn bodentief(&self) -> bool {
        self.bruestung.abs() < 0.0005
    }
}

/// Alle Öffnungen des Geschosses `ix`, nach Kennung geordnet. `doc` ist der
/// Grundriss dieses Geschosses.
pub(crate) fn alle(doc: &Doc, book: &Book, ix: usize) -> Vec<Oeffnung> {
    let form = Planlage::neu(book, doc);
    let zone = book.house.as_ref().and_then(|h| h.levels.get(ix)).map(|f| f.plate.finish);
    let mut out: Vec<_> = doc
        .items
        .iter()
        .filter(|o| o.kind.is_opening())
        .filter_map(|o| {
            let wand = doc.items.iter().find(|w| w.id == o.host && w.kind == Kind::Wall)?;
            Some(lesen(book, o, wand, &form, zone))
        })
        .collect();
    out.sort_by_key(|o| o.id);
    out
}
fn lesen(book: &Book, o: &Item, wand: &Item, form: &Planlage, zone: Option<f64>) -> Oeffnung {
    let lage = form.oeffnung(o);
    let (a, b) = lage.as_ref().map_or((o.a, o.b), |l| (l.a, l.b));
    Oeffnung {
        id: o.id,
        nummer: crate::oeffnung::kennung(o),
        fenster: o.kind == Kind::Window,
        wand: o.host,
        a,
        b,
        breite: o.a.dist(o.b),
        hoehe: o.height,
        bruestung: o.sill,
        bruestung_roh: zone.map(|z| o.sill + z),
        licht: book.oeffnungen.zu(o.id).map(|a| crate::oeffnung::wandform::masse_an(book, o, wand, a).licht),
    }
}
/// Öffnungen einer Wand in der Reihenfolge entlang ihrer Achse.
pub(crate) fn an_wand<'a>(alle: &'a [Oeffnung], w: &Rohwand) -> Vec<&'a Oeffnung> {
    let mut out: Vec<_> = alle.iter().filter(|o| o.wand == w.id).collect();
    out.sort_by(|x, y| x.stationen(w)[0].total_cmp(&y.stationen(w)[0]));
    out
}
/// Öffnungen ohne lesbare Wand. Sie lassen sich nicht bemaßen.
pub(crate) fn ohne_wand(alle: &[Oeffnung], r: &Rohbau) -> Vec<String> {
    alle.iter().filter(|o| r.wand(o.wand).is_none()).map(|o| o.nummer.clone()).collect()
}

/// Schreibt die Brüstung mit Kürzel, etwa `BRH 90`. `roh` wählt den Bezug.
/// Liefert die Breite oder `None`, wenn die Rohhöhe offen ist.
#[allow(clippy::too_many_arguments)]
pub(crate) fn bruestung(d: &mut Drawing, stil: &Stil, o: &Oeffnung, roh: bool, mitte: Pos2, winkel: f32, anker: Pos2) -> Option<f32> {
    let wert = if roh { o.bruestung_roh? } else { o.bruestung };
    let kuerzel = Angabe::Bruestung.kuerzel(stil.sprachraum);
    let vorsatz = if roh { format!("{kuerzel} roh") } else { kuerzel.to_owned() };
    let schluessel = format!("oeffnung:{}:bruestung{}", o.id, if roh { ":roh" } else { "" });
    Some(mass::angabe(d, stil, mitte, &vorsatz, mass::mm(wert), winkel, &schluessel, anker))
}
