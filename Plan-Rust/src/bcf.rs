//! IFC-11 · BCF 2.1 und 3.0 als Austauschdatei lesen, ändern und schreiben.
//!
//! - `baum` hält XML ohne inhaltlichen Verlust, auch unbekannte Elemente.
//! - `paket` kennt den Aufbau beider Schemaversionen. Unveränderte Dateien
//!   gehen bytegleich zurück ins Paket, geänderte Themen als bearbeiteter Baum.
//! - `blick` übersetzt Blickpunkte in die Kamera der 3D-Ansicht und zurück.
//! - `bezug` ordnet IFC-GlobalIds den Bauteilen des Projekts zu.
//! - `fenster` ist der Bereich in der Oberfläche.
//!
//! ZIP-Leser und -Schreiber stammen aus `referenzen::austausch`. Dort liegen
//! auch die Grenzen für Pfade, Anzahl und Größe. Nichts wird auf die Platte
//! entpackt. Das ältere Profil in `referenzen::bcf` bleibt davon unberührt.
mod baum;
mod bezug;
mod blick;
pub(crate) mod fenster;
mod paket;
#[cfg(test)]
mod tests;

type V3 = [f64; 3];

/// Kennung nach IFC, 22 Zeichen aus dem IFC-Alphabet.
fn ifc_kennung(s: &str) -> bool {
    s.len() == 22
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'$')
}
/// Themen, Kommentare und Blickpunkte tragen eine UUID in Textform.
fn uuid(s: &str) -> bool {
    s.len() == 36
        && s.bytes().enumerate().all(|(i, c)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                c == b'-'
            } else {
                c.is_ascii_hexdigit()
            }
        })
}
