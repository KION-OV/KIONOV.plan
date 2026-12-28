//! LAND-03 · Reiter „Flurstücke“: verbinden, trennen, teilen, Grenzpunkte und
//! Flächen, dazu der Austausch als Datei.
use super::*;
use crate::grundstueck::flurstuecke::{finden, grenzpunkte, Eingriff, Flaechenangabe, Parzelle, Vorgang};
use crate::wegsuche::grenzwert::{feldzeile, meter};

#[derive(Default)]
pub(super) struct Eingabe {
    kennung: String,
    teile: [String; 2],
    ziel: Option<XY>,
    m2: String,
    quelle: String,
    stand: String,
    toleranz: String,
}

impl Ansicht {
    fn flur(&mut self, v: Vorgang) -> bool {
        self.schritt(Schritt::Flurstuecke(v));
        self.fehler.is_empty()
    }
    pub(super) fn flurstuecke_seite(&mut self, ui: &mut Ui) {
        self.austausch_zeile(ui);
        let Some(g) = self.entwurf.clone().filter(|g| g.kataster.is_some()) else {
            ui.label(txt("Zuerst ein Kataster einlesen oder eine Austauschdatei öffnen."));
            return;
        };
        let stand = match g.parzellen() {
            Ok(s) => s,
            Err(e) => {
                ui.label(txt(e).color(RED));
                return;
            }
        };
        ui.label(bold("Flurstücke", 14.));
        self.auswahl_liste(ui, &g, &stand);
        ui.separator();

        ui.label(bold("Verbinden", 14.));
        feldzeile(ui, "Kennung", &mut self.flur.kennung, "Name des Entwurfs, etwa V1");
        let bereit = g.auswahl.len() >= 2 && !self.flur.kennung.trim().is_empty();
        if ui
            .add_enabled(bereit, Button::new("Gewählte Flurstücke verbinden"))
            .on_disabled_hover_text("Mindestens zwei Flurstücke wählen und eine Kennung eingeben.")
            .clicked()
        {
            let kennung = self.flur.kennung.trim().to_owned();
            if self.flur(Vorgang::Eingriff(Eingriff::Verbinden { parzellen: g.auswahl.clone(), kennung })) {
                self.flur.kennung.clear();
            }
        }
        ui.separator();

        ui.label(bold("Teilen", 14.));
        self.zeichnen_zeile(ui, "Teilungslinie");
        feldzeile(ui, "West", &mut self.flur.teile[0], "Kennung des westlichen Teils");
        feldzeile(ui, "Ost", &mut self.flur.teile[1], "Kennung des östlichen Teils");
        let bereit = g.auswahl.len() == 1 && self.punkte.len() >= 2 && self.flur.teile.iter().all(|t| !t.trim().is_empty());
        if ui
            .add_enabled(bereit, Button::new("Gewähltes Flurstück teilen"))
            .on_disabled_hover_text("Ein Flurstück wählen, die Linie zeichnen und beide Teile benennen.")
            .clicked()
        {
            let kennungen = [0, 1].map(|i: usize| self.flur.teile[i].trim().to_owned());
            let e = Eingriff::Teilen { parzelle: g.auswahl[0].clone(), linie: self.punkte.clone(), kennungen };
            if self.flur(Vorgang::Eingriff(e)) {
                self.flur.teile = Default::default();
                self.zeichnen_beenden();
            }
        }
        ui.separator();

        ui.label(bold("Grenzpunkt versetzen", 14.));
        if let [von] = self.punkte[..] {
            let mut nach = self.flur.ziel.unwrap_or(von);
            ui.horizontal(|ui| {
                ui.label(txt("O"));
                zahl(ui, &mut nach[0], -1e8, 1e8, 0.01, " m");
                ui.label(txt("N"));
                zahl(ui, &mut nach[1], -1e8, 1e8, 0.01, " m");
            });
            self.flur.ziel = Some(nach);
            if ui.add_enabled(nach != von, Button::new("Versetzen")).clicked() && self.flur(Vorgang::Eingriff(Eingriff::Grenzpunkt { von, nach })) {
                self.zeichnen_beenden();
            }
        } else {
            self.flur.ziel = None;
            ui.label(txt("„Teilungslinie zeichnen“ einschalten und genau einen Grenzpunkt anklicken."));
        }
        ui.separator();
        self.schritte_liste(ui, &g);
        self.flaechen_zeile(ui, &g, &stand);
    }

    fn austausch_zeile(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            let da = self.entwurf.as_ref().is_some_and(|g| g.kataster.is_some());
            if ui
                .add_enabled(da, Button::new("Datei schreiben …"))
                .on_hover_text("GeoJSON mit Grenzen, Entwürfen, Flächen, Quellen und Umgebung. Auflagen und Freigaben sind nicht enthalten.")
                .clicked()
            {
                self.austausch_schreiben();
            }
            if ui.button("Austausch einlesen …").on_hover_text("Eine von PLAN geschriebene GeoJSON-Datei").clicked() {
                self.austausch_lesen();
            }
        });
        ui.separator();
    }
    fn austausch_schreiben(&mut self) {
        let Some(g) = &self.entwurf else { return };
        let text = match g.schreiben() {
            Ok(t) => t,
            Err(e) => {
                self.fehler = e;
                return;
            }
        };
        let Some(path) = rfd::FileDialog::new().add_filter("GeoJSON", &["geojson"]).set_file_name("Grundstueck.geojson").save_file() else { return };
        match std::fs::write(&path, text) {
            Ok(()) => {
                self.fehler.clear();
                self.protokoll.push("Austauschdatei geschrieben.".into());
            }
            Err(e) => self.fehler = format!("Datei nicht geschrieben: {e}"),
        }
    }
    fn austausch_lesen(&mut self) {
        let Some(path) = rfd::FileDialog::new().add_filter("GeoJSON", &["geojson", "json"]).pick_file() else { return };
        match lesen_lokal(&path).and_then(|b| crate::grundstueck::austausch::lesen(&b)) {
            Ok(neu) => self.mit_bezug(neu.bezug, Schritt::Einlesen(Box::new(neu))),
            Err(e) => self.fehler = e,
        }
    }

    fn auswahl_liste(&mut self, ui: &mut Ui, g: &Grundstueck, stand: &[Parzelle]) {
        let mut auswahl = g.auswahl.clone();
        for p in stand.iter().take(400) {
            let f = &p.flurstueck;
            let mut an = auswahl.contains(&f.kennung);
            let text = format!("{} · {} m²{}", f.kennung, de(f.flaeche(), 2), if p.entwurf { format!(" · Entwurf aus {}", p.herkunft.join(", ")) } else { String::new() });
            let farbe = if p.entwurf { WARNUNG } else { INK };
            if ui.checkbox(&mut an, RichText::new(text).color(farbe)).changed() {
                if an {
                    auswahl.push(f.kennung.clone());
                } else {
                    auswahl.retain(|a| a != &f.kennung);
                }
            }
        }
        if stand.len() > 400 {
            ui.label(txt("Weitere Flurstücke in der Karte anklicken."));
        }
        if auswahl != g.auswahl {
            self.schritt(Schritt::Waehlen(auswahl));
        }
    }

    fn schritte_liste(&mut self, ui: &mut Ui, g: &Grundstueck) {
        if g.entwurf.is_empty() {
            return;
        }
        ui.label(bold("Entwurfsschritte", 14.));
        ui.label(txt("Das Kataster bleibt unverändert. Ein Entwurf wird erst mit Vermessung und Eintrag wirksam."));
        let mut wahl = None;
        for (i, e) in g.entwurf.iter().enumerate() {
            ui.horizontal_wrapped(|ui| {
                ui.label(txt(format!("{}. {}", i + 1, e.titel())));
                match e {
                    Eingriff::Verbinden { kennung, .. } => {
                        if ui.small_button("Trennen").clicked() {
                            wahl = Some(Vorgang::Trennen { kennung: kennung.clone() });
                        }
                    }
                    _ => {
                        if ui.small_button("Aufheben").clicked() {
                            wahl = Some(Vorgang::Aufheben { nummer: i + 1 });
                        }
                    }
                }
            });
        }
        if let Some(v) = wahl {
            self.flur(v);
        }
        ui.separator();
    }

    fn flaechen_zeile(&mut self, ui: &mut Ui, g: &Grundstueck, stand: &[Parzelle]) {
        ui.label(bold("Fläche vergleichen", 14.));
        for a in &g.flaechen {
            ui.horizontal_wrapped(|ui| {
                ui.label(txt(format!("{} · {} m² · {}", a.flurstueck, de(a.m2, 2), a.quelle)));
                if ui.small_button("Entfernen").clicked() {
                    self.flur(Vorgang::FlaecheEntfernen { flurstueck: a.flurstueck.clone() });
                }
            });
        }
        let Some(f) = g.auswahl.first().filter(|_| g.auswahl.len() == 1).and_then(|k| finden(stand, k)) else {
            ui.label(txt("Ein Flurstück wählen, um seine Fläche laut Grundbuch einzutragen."));
            return;
        };
        feldzeile(ui, "Fläche in m²", &mut self.flur.m2, "Laut Grundbuch oder Vermessung");
        feldzeile(ui, "Quelle", &mut self.flur.quelle, "Dokument oder Stelle");
        feldzeile(ui, "Stand", &mut self.flur.stand, "JJJJ-MM-TT, sonst leer");
        feldzeile(ui, "Toleranz", &mut self.flur.toleranz, "In m² laut Quelle, sonst leer");
        if ui.button(format!("Für {} eintragen", f.flurstueck.kennung)).clicked() {
            let toleranz = Some(self.flur.toleranz.trim()).filter(|t| !t.is_empty()).map(meter).transpose();
            match (meter(&self.flur.m2), toleranz) {
                (Ok(m2), Ok(toleranz_m2)) => {
                    let a = Flaechenangabe {
                        flurstueck: f.flurstueck.kennung.clone(),
                        m2,
                        quelle: self.flur.quelle.trim().into(),
                        stand: self.flur.stand.trim().into(),
                        toleranz_m2,
                    };
                    if self.flur(Vorgang::Flaeche(a)) {
                        self.flur.m2.clear();
                    }
                }
                _ => self.fehler = "Fläche und Toleranz als Zahl in m² eingeben.".into(),
            }
        }
    }

    /// Entwürfe und auffällige Grenzpunkte über den amtlichen Grenzen.
    pub(super) fn entwurf_zeichnen(&self, painter: &Painter, g: &Grundstueck, stand: &[Parzelle], bild: &impl Fn(XY) -> Pos2) {
        for p in stand.iter().filter(|p| p.entwurf) {
            for r in p.flurstueck.ringe() {
                let mut pts: Vec<Pos2> = r.iter().map(|&q| bild(q)).collect();
                pts.extend(pts.first().copied());
                painter.extend(Shape::dashed_line(&pts, Stroke::new(2.4_f32, WARNUNG), 9., 5.));
            }
        }
        if self.reiter == Reiter::Flurstuecke {
            let ix: Vec<usize> = (0..stand.len()).filter(|&i| stand[i].entwurf || g.auswahl.contains(&stand[i].flurstueck.kennung)).collect();
            for a in grenzpunkte(stand, &ix) {
                painter.circle_stroke(bild(a.ort), 7., Stroke::new(2_f32, if a.klafft > 0. { RED } else { WARNUNG }));
            }
        }
    }
}
