//! LAND-03, LAND-15 · Flurstücke als Datei weitergeben und wieder einlesen.
//! Was ein Format nicht überträgt, steht vor dem Schreiben da.
use super::*;
use crate::grundstueck::flurstuecke::Parzelle;

const FORMATE: [(Format, &str); 3] = [(Format::GeoJson, "geojson"), (Format::Dxf, "dxf"), (Format::Gml, "gml")];

impl Ansicht {
    pub(super) fn einlesen_zeile(&mut self, ui: &mut Ui) {
        if ui.button("Austausch einlesen …").on_hover_text("Eine von PLAN geschriebene Datei in GeoJSON, DXF oder GML. Entwürfe bleiben Entwürfe.").clicked() {
            self.austausch_lesen();
        }
        ui.separator();
    }
    pub(super) fn ausgabe_zeile(&mut self, ui: &mut Ui, g: &Grundstueck, stand: &[Parzelle]) {
        ui.label(bold("Weitergeben", 14.));
        let mut format = self.ausgabe.unwrap_or(Format::GeoJson);
        ui.horizontal(|ui| {
            for (f, _) in FORMATE {
                ui.selectable_value(&mut format, f, f.name());
            }
        });
        self.ausgabe = Some(format);
        let u = g.umfang(format, stand);
        ui.label(txt(&u.enthalten));
        for (titel, liste, farbe) in [("Nicht enthalten", &u.fehlt, WARNUNG), ("Nicht bekannt", &u.offen, WARNUNG)] {
            if !liste.is_empty() {
                ui.label(txt(format!("{titel}: {}.", liste.join(", "))).color(farbe));
            }
        }
        for t in &u.eingeschraenkt {
            ui.label(txt(t));
        }
        if ui.button("Datei schreiben …").clicked() {
            self.austausch_schreiben(format);
        }
        ui.separator();
    }
    fn austausch_schreiben(&mut self, format: Format) {
        let Some(g) = &self.entwurf else { return };
        let text = match g.ausgeben(format) {
            Ok(t) => t,
            Err(e) => {
                self.fehler = e;
                return;
            }
        };
        let endung = FORMATE.iter().find(|f| f.0 == format).map_or("geojson", |f| f.1);
        let Some(mut path) = rfd::FileDialog::new().add_filter(format.name(), &[endung]).set_file_name(format!("Grundstueck.{endung}")).save_file() else { return };
        if path.extension().is_none() {
            path.set_extension(endung);
        }
        match std::fs::write(&path, text) {
            Ok(()) => {
                self.fehler.clear();
                self.protokoll.push(format!("Austauschdatei als {} geschrieben.", format.name()));
            }
            Err(e) => self.fehler = format!("Datei nicht geschrieben: {e}"),
        }
    }
    fn austausch_lesen(&mut self) {
        let Some(path) = rfd::FileDialog::new().add_filter("GeoJSON, DXF oder GML", &["geojson", "json", "dxf", "gml", "xml"]).pick_file() else { return };
        match lesen_lokal(&path).and_then(|b| crate::grundstueck::austausch::lesen(&b)) {
            Ok(neu) => self.mit_bezug(neu.bezug, Schritt::Einlesen(Box::new(neu))),
            Err(e) => self.fehler = e,
        }
    }
}
