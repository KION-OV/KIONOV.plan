//! PLN-05 · Schnittstelle für weitere Zeichnungsarten im Planbuch.
//!
//! Ein Fachmodul legt eine `static BLATTART: Blattart` an und trägt sie mit
//! einer Zeile in [`BLATTARTEN`] ein. Alles Übrige leistet das Planbuch:
//! Platzieren, Maßstab, Schriftfeld, PDF, Festhalten des Modellstands, die
//! Meldung „veraltet“, das Nachführen, Verweise auf andere Blätter und die
//! Wolken bei einer neuen Ausgabe.
//!
//! Regeln für `zeichnen`:
//!
//! - Gelesen wird nur aus [`Vorlage`]. `doc` und `book` können ein früherer
//!   Stand sein. Keine Dateien, keine Uhrzeit, kein Zufall: Gleicher Stand
//!   ergibt dieselbe Zeichnung, daran erkennt das Planbuch ein altes Blatt.
//! - Alle Längen in Papiermillimetern, y nach unten. Der Nullpunkt ist frei,
//!   das Planbuch schiebt die Zeichnung an ihren Platz.
//! - Fehlt eine Angabe, steht sie in `offen` und nie als null in der Zeichnung.
//! - Fehlt der Gegenstand ganz, einen Satz als `Err` liefern.
//! - Texte über `namen` benennen und nicht selbst anordnen. Der Vergleich für
//!   die Wolken (PLN-11) übergeht Marken mit Kennung und liest ihren Text.
use super::Source;
use crate::{ausgabe::Meta, detail::Book, kern::Doc, planblatt::Drawing};
use eframe::egui::Pos2;

/// Alle weiteren Zeichnungsarten in der Reihenfolge des Plansatzes.
pub(crate) static BLATTARTEN: &[&Blattart] = &[
    &super::lageplan::BLATTART,
    &super::schnittlinie::BLATTART,
    &super::abwicklung::BLATTART,
    &crate::grundstueck::lageplan::blatt::AUSSENANLAGEN,   // LAND-12
    &crate::grundstueck::lageplan::blatt::ABSTECKPLAN,     // LAND-12
    &crate::grundstueck::lageplan::blatt::GELAENDESCHNITT, // LAND-12
    // Ausführungspläne in der Reihenfolge des Plansatzes.
    &crate::ausfuehrung::grundriss::BLATTART,           // PLN-13
    &crate::ausfuehrung::schnitt::BLATTART,             // PLN-14
    &crate::ausfuehrung::ansicht::BLATTART,             // PLN-14
    &crate::ausfuehrung::rohbauplan::FUNDAMENTPLAN,     // PLN-15
    &crate::ausfuehrung::rohbauplan::SCHALPLAN,         // PLN-15
    &crate::ausfuehrung::rohbauplan::AUSSPARUNGSPLAN,   // PLN-15
    &crate::ausfuehrung::tragwerk::bewehrung::BLATTART, // PLN-06
    &crate::ausfuehrung::tragwerk::biegeliste::BLATTART, // PLN-06
    &crate::ausfuehrung::tragwerk::montage::HOLZ,       // PLN-06
    &crate::ausfuehrung::tragwerk::montage::STAHL,      // PLN-06
    &crate::ausfuehrung::tragwerk::montage::LISTE,      // PLN-06
    &crate::ausfuehrung::bodenplan::BLATTART,           // PLN-17
    &crate::ausfuehrung::deckenplan::BLATTART,          // PLN-17
    &crate::ausfuehrung::dachaufsicht::BLATTART,        // PLN-17
    &crate::ausfuehrung::aufbauten::BLATTART,           // PLN-17
    &crate::ausfuehrung::werkblatt::FENSTER,            // PLN-16
    &crate::ausfuehrung::werkblatt::TUEREN,             // PLN-16
    &crate::ausfuehrung::werkblatt::TREPPEN,            // PLN-16
    &crate::ausfuehrung::werkblatt::BAEDER,             // PLN-16
    &crate::ausfuehrung::installation::ELEKTRO,         // PLN-19
    &crate::ausfuehrung::installation::SANITAER,        // PLN-19
    &crate::ausfuehrung::installation::HEIZUNG,         // PLN-19
    &crate::ausfuehrung::installation::LUEFTUNG,        // PLN-19
    &super::planliste::BLATTART,                        // PLN-18
    #[cfg(test)]
    &super::ausfuehrungstest::PROBE, // PLN-18
];

/// Eine Zeichnungsart eines Fachmoduls.
pub(crate) struct Blattart {
    /// Dauerhafter Name in der Projektdatei, zum Beispiel `lageplan`. Nach der
    /// ersten Veröffentlichung nicht mehr ändern. Höchstens 40 Zeichen.
    pub name: &'static str,
    /// Anfang der Blattnummer im Plansatz, zum Beispiel `L` für `L-01`.
    pub kuerzel: &'static str,
    /// Wählbare Maßstäbe, `[200, 500]` für 1:200 und 1:500.
    pub massstaebe: &'static [u32],
    /// Name der Zeichnung in der Sprache von `Meta::lang`, mit Gegenstand.
    pub titel: fn(&Meta, &Book, &str) -> String,
    /// Was sich aus diesem Modell zeichnen lässt.
    pub angebot: fn(&Doc, &Book) -> Vec<Angebot>,
    pub zeichnen: fn(&Vorlage<'_>) -> Result<Zeichnung, String>,
    /// PLN-18: Ausführungsplan. Er bekommt den Blattaufbau mit Legende und die
    /// Prüfung vor der Ausgabe.
    pub ausfuehrung: bool,
}

/// Ein Gegenstand, den eine Blattart zeichnen kann.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Angebot {
    /// Dauerhafte Kennung des Gegenstands, zum Beispiel einer Schnittlinie.
    /// Leer, wenn es nur einen gibt. Höchstens 4096 Zeichen, damit auch der
    /// Schlüssel eines Raums mit vielen Wänden Platz hat.
    pub objekt: String,
    /// Maßstab beim ersten Platzieren.
    pub massstab: u32,
    /// Gehört ohne weitere Auswahl zum abgeleiteten Plansatz.
    pub im_satz: bool,
}

/// Alles, was eine Zeichnung lesen darf.
pub(crate) struct Vorlage<'a> {
    pub doc: &'a Doc,
    pub book: &'a Book,
    /// Kennung aus [`Angebot::objekt`].
    pub objekt: &'a str,
    pub massstab: u32,
    /// Projektdaten mit der Sprache des Blatts.
    pub meta: &'a Meta,
    /// Zahlendarstellung, 2 mit Dezimalpunkt, sonst mit Dezimalkomma.
    pub zahlen: usize,
}
impl Vorlage<'_> {
    /// Meter im Modell in Millimeter auf dem Papier.
    pub fn mm(&self, meter: f64) -> f32 {
        (meter * 1000. / f64::from(self.massstab)) as f32
    }
    /// Zahl in der Darstellung des Blatts, ohne negative Null.
    pub fn zahl(&self, wert: f64, stellen: usize) -> String {
        zahl(wert, stellen, self.zahlen)
    }
    /// Höhenkote über ±0,00 mit Vorzeichen.
    pub fn kote(&self, z: f64) -> String {
        kote(z, self.zahlen)
    }
}

/// Fertige Zeichnung in Papiermillimetern.
#[derive(Default)]
pub(crate) struct Zeichnung {
    pub bild: Drawing,
    pub verweise: Vec<Verweis>,
    /// Fehlende Angaben, je ein kurzer Satz. Sie stehen unter der Zeichnung.
    pub offen: Vec<String>,
    /// PLN-18: Legende, Aufbauten und geschriebene Maße eines Ausführungsplans.
    pub angaben: super::blattangaben::Blattangaben,
}

/// Verweis auf eine andere Zeichnung. Das Ziel steht fest, die Blattnummer
/// setzt das Planbuch ein. Sie folgt deshalb jeder Umnummerierung.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Verweis {
    /// Mitte des Zeichens, in den Koordinaten der Zeichnung.
    pub ort: Pos2,
    pub ziel: Source,
    /// Buchstabe im Verweiszeichen, etwa `A` für den Schnitt A–A. Ohne Marke
    /// umkreist das Planbuch nur die Stelle, sobald es das Zielblatt gibt.
    pub marke: Option<String>,
}

pub(crate) fn finden(name: &str) -> Option<&'static Blattart> {
    BLATTARTEN.iter().copied().find(|a| a.name == name)
}

pub(crate) fn zahl(wert: f64, stellen: usize, zahlen: usize) -> String {
    let t = format!("{wert:.stellen$}");
    let null = !t.bytes().any(|c| (b'1'..=b'9').contains(&c));
    let t = t.strip_prefix('-').filter(|_| null).unwrap_or(&t);
    if zahlen == 2 { t.to_owned() } else { t.replace('.', ",") }
}
/// Schreibweise wie im Gebäudeschnitt: `±0,000`, `+3,060`, `-0,330`.
pub(crate) fn kote(z: f64, zahlen: usize) -> String {
    let t = zahl(z, 3, zahlen);
    if z.abs() < 0.0005 {
        format!("±{t}")
    } else if z > 0. {
        format!("+{t}")
    } else {
        t
    }
}
