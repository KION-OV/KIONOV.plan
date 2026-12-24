//! Einzige Stelle mit Dateidialogen der Bewehrungsplanung (STR-15).
//! Dialoge gibt es für Ausgaben wie Stahlliste, Biegeliste und Plan. Den
//! Fachstand speichert das Projekt. Berichte aus Dateien liest nur noch das
//! Prüfwerkzeug, im offenen Projekt kommt der Gesamtlauf aus dem Speicher.
use eframe::egui::Ui;
use std::path::PathBuf;

/// Ohne Systemdialog bleibt die Eingabe des Pfads von Hand.
pub(crate) const MOEGLICH: bool = cfg!(windows);

/// Ziel einer neuen Ausgabe. `arten` sind Bezeichnung und Dateiendung.
#[cfg(windows)]
pub(crate) fn ausgabe(name: &str, arten: &[(&str, &str)]) -> Option<PathBuf> {
    arten
        .iter()
        .fold(
            rfd::FileDialog::new().set_file_name(name),
            |d, (titel, ext)| d.add_filter(*titel, &[*ext]),
        )
        .save_file()
}
#[cfg(windows)]
pub(crate) fn ordner() -> Option<PathBuf> {
    rfd::FileDialog::new().pick_folder()
}
#[cfg(windows)]
pub(crate) fn bericht() -> Option<PathBuf> {
    rfd::FileDialog::new()
        .add_filter("Bericht", &["json"])
        .pick_file()
}
#[cfg(not(windows))]
pub(crate) fn ausgabe(_: &str, _: &[(&str, &str)]) -> Option<PathBuf> {
    None
}
#[cfg(not(windows))]
pub(crate) fn ordner() -> Option<PathBuf> {
    None
}
#[cfg(not(windows))]
pub(crate) fn bericht() -> Option<PathBuf> {
    None
}
/// Hinweis anstelle der Dateiauswahl im offenen Projekt.
pub(crate) fn gesamtlauf(ui: &mut Ui) {
    ui.label("Die Schnittgrößen kommen aus der Gesamtberechnung dieses Projekts. Dort zuordnen, danach erscheint hier die Vorschau.");
}
