//! Arbeitsbereich „Grundstück · Kataster und Kontext“ im Standort.
//! Amtliche Grenzen, nicht amtlicher Kontext und Gebäude erscheinen in
//! getrennten Farben. Jede Änderung läuft über [`Schritt`]. Übernommen
//! wird als ein zurücknehmbarer Projektschritt.
use super::*;
use crate::app::{bold, sem, txt, Plan, INK, NAVY, PAPER, RED, SOFT, SUB, TEAL, WHITE, WARNUNG, GUT, EDGE};
use crate::gelaende::erdarbeit::hanghaus::formen::garten::karte::Kartenzug;
use eframe::egui::*;
use std::io::Read;
use std::path::Path;

mod auflagen; // LAND-04
mod aufnahmen; // LAND-01
mod austausch; // LAND-15
mod flurstuecke; // LAND-03
mod lageplan; // LAND-12
mod grundlagen; // EUR-08
mod luftbild; // LAND-13
mod umgebung; // LAND-03

/// Rasen, Pflanzflächen und Bäume, wie im Lageplan des Geländes.
const GARTEN: Color32 = Color32::from_rgb(52, 98, 48);

#[derive(Clone, Copy, PartialEq, Default)]
enum Werkzeug {
    #[default]
    Waehlen,
    Kontrolle,
    /// Punkte für Teilungslinie, Objekt oder Verlauf einer Auflage.
    Zeichnen,
}
#[derive(Clone, Copy, PartialEq, Default)]
enum Reiter {
    #[default]
    Kataster,
    Aufnahmen, // LAND-01
    Flurstuecke,
    Umgebung,
    Grundlagen, // EUR-08
    Baufenster,
    /// LAND-12
    Lageplan,
}

#[derive(Default)]
struct KarteEingabe {
    datei: String,
    pfad: std::path::PathBuf,
    bytes: Vec<u8>,
    breite: u32,
    hoehe: u32,
    massstab: u32,
    dpi: f64,
    e: f64,
    n: f64,
    nord: f64,
}

/// Zustand des Arbeitsbereichs. `basis` ist der Projektstand beim Öffnen.
#[derive(Default)]
pub(crate) struct Ansicht {
    basis: Option<Box<Grundstueck>>,
    entwurf: Option<Grundstueck>,
    /// Bezugssystem für Dateien ohne Angabe, etwa DXF.
    datei_bezug: Option<Bezug>,
    hinweis: String,
    karte: Option<KarteEingabe>,
    werkzeug: Werkzeug,
    punkte: Vec<XY>,
    gemessen: f64,
    toleranz: f64,
    zoom: f32,
    versatz: Vec2,
    protokoll: Vec<String>,
    fehler: String,
    reiter: Reiter,
    flur: flurstuecke::Eingabe,
    umfeld: umgebung::Eingabe,
    bau: auflagen::Eingabe,
    /// LAND-12
    plan: lageplan::Eingabe,
    grund: grundlagen::Eingabe, // EUR-08
    aufn: aufnahmen::Eingabe,   // LAND-01
    /// LAND-15 · Format der Austauschdatei.
    ausgabe: Option<Format>,
    /// LAND-13 · Ordner der Projektdatei, dort liegen Luftbilder.
    ordner: Option<std::path::PathBuf>,
}

pub(crate) enum Ende {
    Offen,
    Schliessen,
    Uebernommen,
}

fn lesen_lokal(path: &Path) -> R<Vec<u8>> {
    let f = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut bytes = Vec::new();
    f.take(einlesen::MAX_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() > einlesen::MAX_BYTES {
        return Err("Bis zu 8 MiB je Datei.".into());
    }
    Ok(bytes)
}
fn name(path: &Path) -> R<String> {
    path.file_name().and_then(|x| x.to_str()).map(str::to_owned).ok_or_else(|| "Dateinamen prüfen.".into())
}
fn zahl(ui: &mut Ui, v: &mut f64, lo: f64, hi: f64, speed: f64, suffix: &str) -> Response {
    ui.add(
        DragValue::new(v)
            .speed(speed)
            .range(lo..=hi)
            .max_decimals(4)
            .suffix(suffix)
            .custom_formatter(|n, _| format!("{n:.4}").trim_end_matches('0').trim_end_matches('.').replace('.', ","))
            .custom_parser(|s| s.trim().replace(',', ".").parse::<f64>().ok().filter(|x| x.is_finite())),
    )
}

impl Ansicht {
    pub(crate) fn neu(p: &Plan) -> Self {
        let basis = p.book.site.grundstueck.clone();
        Self {
            entwurf: basis.as_deref().cloned(),
            basis,
            gemessen: 0.,
            toleranz: 0.03,
            zoom: 1.,
            ordner: p.files.project_path().and_then(Path::parent).map(Path::to_owned),
            ..Self::default()
        }
    }
    /// LAND-03, LAND-04 · Zustände für die Fensterprobe auf dem erfundenen
    /// Prüffall.
    pub(crate) fn probe(p: &Plan, ix: usize) -> Self {
        let mut a = Self::neu(p);
        match ix {
            0 => a.reiter = Reiter::Flurstuecke,
            1 | 2 => {
                a.reiter = Reiter::Flurstuecke;
                a.schritt(beispiel::verbinden());
                if ix == 2 {
                    a.schritt(beispiel::teilen());
                }
            }
            3 => a.reiter = Reiter::Umgebung,
            4 => a.hauslage_zeigen(beispiel::LAGE_B, false),
            // LAND-13
            8 => {
                a.reiter = Reiter::Umgebung;
                if let Err(e) = luftbild::probe(&mut a) {
                    a.fehler = e;
                }
            }
            9 | 10 => a.hauslage_zeigen(super::auflagen::haus::BESTAND, ix == 10), // LAND-14
            5 => a.hauslage_zeigen(beispiel::LAGE_B, true),
            11..=14 => a.lageplan_probe(ix - 11), // LAND-12
            // EUR-08
            15 => a.grundlagen_zeigen(),
            16 => a.hauslage_zeigen(super::auflagen::gemeinde::HAUS_WEST, false),
            17 | 18 => a.aufnahmen_probe(), // LAND-01
            // LAND-15
            _ => {
                a.reiter = Reiter::Flurstuecke;
                a.ausgabe = Some(Format::Dxf);
                a.schritt(beispiel::teilen_innenring());
            }
        }
        a
    }
    #[cfg(test)]
    pub(crate) fn meldung(&self) -> &str {
        &self.fehler
    }
    fn zeichnen_zeile(&mut self, ui: &mut Ui, was: &str) {
        ui.horizontal(|ui| {
            if ui.selectable_label(self.werkzeug == Werkzeug::Zeichnen, format!("{was} zeichnen")).on_hover_text("Punkte in der Karte anklicken. Grenzpunkte werden gefangen.").clicked() {
                self.werkzeug = if self.werkzeug == Werkzeug::Zeichnen { Werkzeug::Waehlen } else { Werkzeug::Zeichnen };
                self.punkte.clear();
            }
            ui.label(txt(format!("{} Punkte", self.punkte.len())));
            if ui.add_enabled(!self.punkte.is_empty(), Button::new("Letzten entfernen").small()).clicked() {
                self.punkte.pop();
            }
        });
    }
    fn zeichnen_beenden(&mut self) {
        self.punkte.clear();
        self.werkzeug = Werkzeug::Waehlen;
    }
    pub(crate) fn offen_geaendert(&self) -> bool {
        self.entwurf.as_ref() != self.basis.as_deref()
    }
    fn ziel(&self, p: &Plan) -> Option<Bezug> {
        self.entwurf.as_ref().map(|g| g.bezug).or_else(|| {
            p.book.coordinates.as_ref().and_then(|s| Bezug::erkennen(&s.crs).ok()).map(|e| e.bezug).filter(|b| b.metrisch())
        })
    }
    fn schritt(&mut self, s: Schritt) {
        let Some(g) = self.entwurf.as_mut() else {
            self.fehler = "Zuerst ein Kataster oder einen Kontext einlesen.".into();
            return;
        };
        match g.anwenden(s) {
            Ok(t) => {
                self.protokoll.push(t);
                self.fehler.clear();
            }
            Err(e) => self.fehler = e,
        }
    }
    fn mit_bezug(&mut self, bezug: Bezug, s: Schritt) {
        if self.entwurf.is_none() {
            match Grundstueck::neu(bezug) {
                Ok(g) => self.entwurf = Some(g),
                Err(e) => {
                    self.fehler = e;
                    return;
                }
            }
        }
        self.schritt(s);
    }
    fn kataster_waehlen(&mut self, p: &Plan) {
        let Some(path) = rfd::FileDialog::new().add_filter("Kataster", &["geojson", "json", "dxf", "gml", "xml"]).pick_file() else { return };
        let r = (|| {
            let n = name(&path)?;
            kataster_lesen(&n, &lesen_lokal(&path)?, self.datei_bezug, self.ziel(p))
        })();
        match r {
            Ok(k) => self.mit_bezug(k.bezug, Schritt::Kataster(k)),
            Err(e) => self.fehler = e,
        }
    }
    fn kontext_waehlen(&mut self, p: &Plan) {
        let Some(path) = rfd::FileDialog::new().add_filter("OSM oder Plan", &["osm", "geojson", "json", "dxf", "gml"]).pick_file() else { return };
        let r = (|| {
            let n = name(&path)?;
            kontext_lesen(&n, &lesen_lokal(&path)?, self.datei_bezug, self.ziel(p), &self.hinweis)
        })();
        match r {
            Ok(k) => self.mit_bezug(k.bezug, Schritt::Kontext(k)),
            Err(e) => self.fehler = e,
        }
    }
    fn karte_waehlen(&mut self) {
        let Some(path) = rfd::FileDialog::new().add_filter("Karte", &["png", "jpg", "jpeg"]).pick_file() else { return };
        let r = (|| -> R<KarteEingabe> {
            let bytes = lesen_lokal(&path)?;
            let (breite, hoehe) = image::ImageReader::new(std::io::Cursor::new(&bytes))
                .with_guessed_format()
                .map_err(|e| e.to_string())?
                .into_dimensions()
                .map_err(|_| "Bildgröße nicht lesbar.".to_owned())?;
            let mitte = self.entwurf.as_ref().and_then(|g| g.lage).map_or([0.; 2], |l| l.ursprung);
            Ok(KarteEingabe { datei: name(&path)?, pfad: path.clone(), bytes, breite, hoehe, massstab: 1000, dpi: 96., e: mitte[0], n: mitte[1], nord: 0. })
        })();
        match r {
            Ok(k) => self.karte = Some(k),
            Err(e) => self.fehler = e,
        }
    }

    fn werkzeugleiste(&mut self, ui: &mut Ui, p: &Plan) {
        ui.horizontal_wrapped(|ui| {
            if ui.button("Kataster einlesen …").on_hover_text("GeoJSON, DXF oder GML aus einer lokalen Datei").clicked() {
                self.kataster_waehlen(p);
            }
            if ui.button("OSM-Auszug oder Plan …").on_hover_text("Lokale .osm- oder GeoJSON-Datei. Kein Abruf aus dem Netz.").clicked() {
                self.kontext_waehlen(p);
            }
            if ui.button("Kartenausschnitt …").on_hover_text("PNG oder JPEG mit Maßstab, Nordrichtung und Quelle").clicked() {
                self.karte_waehlen();
            }
            ui.separator();
            ui.label(txt("Bezug ohne Angabe"));
            ComboBox::from_id_salt("grundstueck.bezug")
                .selected_text(self.datei_bezug.map_or("aus Datei".into(), |b| format!("EPSG:{}", b.epsg())))
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.datei_bezug, None, "aus Datei");
                    for b in bezug::ALLE {
                        ui.selectable_value(&mut self.datei_bezug, Some(b), b.text());
                    }
                });
            ui.label(txt("Quelle"));
            ui.add(TextEdit::singleline(&mut self.hinweis).hint_text("Herausgeber, Lizenz, Stand").desired_width(190.).char_limit(240));
        });
    }

    fn seitenleiste(&mut self, ui: &mut Ui, p: &Plan) {
        if let Some(k) = self.karte.as_mut() {
            ui.label(bold(format!("Kartenausschnitt · {}", k.datei), 14.));
            ui.label(txt(format!("{} × {} Pixel", k.breite, k.hoehe)));
            let mut m = k.massstab as f64;
            ui.horizontal(|ui| {
                ui.label(txt("Maßstab 1:"));
                zahl(ui, &mut m, 100., 100_000., 10., "");
                ui.label(txt("dpi"));
                zahl(ui, &mut k.dpi, 50., 1200., 1., "");
            });
            k.massstab = m.round() as u32;
            ui.horizontal(|ui| {
                ui.label(txt("Ecke oben links  O"));
                zahl(ui, &mut k.e, -1e8, 1e8, 0.1, " m");
                ui.label(txt("N"));
                zahl(ui, &mut k.n, -1e8, 1e8, 0.1, " m");
            });
            ui.horizontal(|ui| {
                ui.label(txt("Bild oben zu Gitternord"));
                zahl(ui, &mut k.nord, -180., 180., 0.1, " °");
            });
            let ziel = self.entwurf.as_ref().map(|g| g.bezug).or(self.ziel(p));
            ui.horizontal(|ui| {
                let ok = ui.add_enabled(ziel.is_some(), Button::new("Zuordnen")).on_disabled_hover_text("Zuerst Kataster oder OSM-Auszug einlesen.").clicked();
                if ui.button("Abbrechen").clicked() {
                    self.karte = None;
                    return;
                }
                if ok {
                    let k = self.karte.take().unwrap();
                    let ziel = ziel.unwrap();
                    let a = KartenAngabe {
                        breite_px: k.breite,
                        hoehe_px: k.hoehe,
                        massstab: k.massstab,
                        dpi: k.dpi,
                        ursprung: [k.e, k.n],
                        nord: k.nord,
                        bezug: self.datei_bezug.unwrap_or(ziel),
                        hinweis: self.hinweis.clone(),
                    };
                    match karte_zuordnen(&k.datei, &k.bytes, &a, ziel) {
                        Ok(c) => {
                            luftbild::merken(&c.quelle.pruefsumme, k.pfad);
                            self.mit_bezug(ziel, Schritt::Kontext(c))
                        }
                        Err(e) => {
                            self.fehler = e;
                            self.karte = Some(k);
                        }
                    }
                }
            });
            ui.separator();
        }
        let Some(g) = self.entwurf.clone() else {
            ui.label(bold("Kataster und Kontext", 16.));
            ui.label(txt("Amtliche Flurstücke als GeoJSON, DXF oder GML einlesen. Ein OSM-Auszug oder ein Kartenausschnitt dient nur als Kontext und bleibt von den amtlichen Grenzen getrennt."));
            ui.label(txt("Unterstützt: ETRS89/UTM 32N und 33N, WGS84 mit Projektion. Gauß-Boaga wird erkannt und gemeldet."));
            return;
        };
        ui.label(bold(format!("Bezug · {}", g.bezug.text()), 13.));
        if let Some(k) = &g.kataster {
            ui.label(bold(format!("Kataster · {}", k.quelle.datei), 14.));
            ui.label(txt(format!("{} · {} · {}", k.quelle.format.name(), k.quelle.bezug.text(), k.quelle.hinweis)));
            let mut auswahl = g.auswahl.clone();
            let mut neu = false;
            for f in k.flurstuecke.iter().take(400) {
                let mut an = auswahl.contains(&f.kennung);
                let label = format!(
                    "{}   ·   {:.2} m²{}",
                    f.kennung,
                    f.flaeche(),
                    if f.innen.is_empty() { String::new() } else { format!("   ·   {} Innenring", f.innen.len()) }
                );
                if ui.checkbox(&mut an, label).changed() {
                    neu = true;
                    if an {
                        auswahl.push(f.kennung.clone());
                    } else {
                        auswahl.retain(|a| a != &f.kennung);
                    }
                }
            }
            if k.flurstuecke.len() > 400 {
                ui.label(txt("Weitere Flurstücke in der Karte anklicken."));
            }
            if neu {
                self.schritt(Schritt::Waehlen(auswahl));
            }
            if ui.small_button("Kataster entfernen").clicked() {
                self.schritt(Schritt::KatasterEntfernen);
            }
            ui.separator();
        }
        if let Some(mut l) = g.lage {
            ui.label(bold("Lage im Projekt", 14.));
            ui.label(txt("Lokaler Ursprung 0/0 im Gitter. Die amtlichen Koordinaten bleiben unverändert."));
            let mut geaendert = false;
            ui.horizontal(|ui| {
                ui.label(txt("O"));
                geaendert |= zahl(ui, &mut l.ursprung[0], -1e8, 1e8, 0.01, " m").changed();
                ui.label(txt("N"));
                geaendert |= zahl(ui, &mut l.ursprung[1], -1e8, 1e8, 0.01, " m").changed();
            });
            ui.horizontal(|ui| {
                ui.label(txt("Drehung"));
                geaendert |= zahl(ui, &mut l.drehung, -360., 360., 0.05, " °").changed();
                if let Some(s) = &p.book.coordinates {
                    if ui.small_button("Aus Vermessung").clicked() {
                        match Lage::aus_vermessung(s, g.bezug) {
                            Ok(v) => {
                                l = v;
                                geaendert = true;
                            }
                            Err(e) => self.fehler = e,
                        }
                    }
                }
            });
            if geaendert {
                self.schritt(Schritt::Lage(l));
            }
            ui.separator();
        }
        if g.kataster.is_some() {
            ui.label(bold("Kontrollstrecke", 14.));
            ui.horizontal(|ui| {
                if ui.selectable_label(self.werkzeug == Werkzeug::Kontrolle, "Zwei Grenzpunkte wählen").clicked() {
                    self.werkzeug = if self.werkzeug == Werkzeug::Kontrolle { Werkzeug::Waehlen } else { Werkzeug::Kontrolle };
                    self.punkte.clear();
                }
                ui.label(txt(format!("{}/2", self.punkte.len())));
            });
            ui.horizontal(|ui| {
                ui.label(txt("gemessen"));
                zahl(ui, &mut self.gemessen, 0., 10_000., 0.001, " m");
                ui.label(txt("±"));
                zahl(ui, &mut self.toleranz, 0.001, 1., 0.001, " m");
            });
            if ui.add_enabled(self.punkte.len() == 2 && self.gemessen >= 0.1, Button::new("Eintragen")).clicked() {
                let c = Kontrollstrecke { name: format!("K{}", g.kontrollen.len() + 1), von: self.punkte[0], bis: self.punkte[1], gemessen: self.gemessen, toleranz: self.toleranz };
                self.schritt(Schritt::Kontrolle(c));
                self.punkte.clear();
                self.werkzeug = Werkzeug::Waehlen;
            }
            for (i, c) in g.kontrollen.iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(txt(format!("{} · {:.3} m ± {:.1} cm", c.name, c.gemessen, c.toleranz * 100.)));
                    if ui.small_button("Entfernen").clicked() {
                        self.schritt(Schritt::KontrolleEntfernen(i));
                    }
                });
            }
            ui.separator();
        }
        if !g.kontext.is_empty() {
            ui.label(bold("Kontext · nicht amtlich", 14.));
            for (i, c) in g.kontext.iter().enumerate() {
                ui.horizontal_wrapped(|ui| {
                    ui.label(txt(format!("{} · {}", c.quelle.datei, c.quelle.hinweis)));
                    if ui.small_button("Entfernen").clicked() {
                        self.schritt(Schritt::KontextEntfernen(i));
                    }
                });
            }
        }
    }

    /// Ein Agent kann dieselben Schritte über [`Plan::grundstueck_anwenden`] ausführen.
    pub(crate) fn zeigen(&mut self, c: &Context, p: &mut Plan) -> Ende {
        let id = Id::new("grundstueck_kataster");
        let w = crate::bereich::breite(c, 620.);
        let h = crate::bereich::hoehe(c, id, 300., 320.);
        let umrisse = p.gebaeude_umrisse();
        let garten = p.book.site.freianlagen(); // LAND-09
        if self.reiter == Reiter::Baufenster {
            self.auflagen_rechnen(p);
        }
        let meldungen = self.entwurf.as_ref().map(|g| g.pruefen(&umrisse, p.book.coordinates.as_ref())).unwrap_or_default();
        let mut schliessen = false;
        let mut uebernehmen = false;
        let mut verwerfen = false;
        let plan: &Plan = p;
        let antwort = crate::bereich::show(c, id, |ui| {
            ui.set_width(w);
            ui.horizontal(|ui| {
                ui.label(crate::bereich::titel(c, "Grundstück").color(NAVY));
                let vorher = self.reiter;
                for (r, t) in [
                    (Reiter::Kataster, "Kataster und Kontext"),
                    (Reiter::Aufnahmen, "Aufnahmen"),
                    (Reiter::Flurstuecke, "Flurstücke"),
                    (Reiter::Umgebung, "Umgebung"),
                    (Reiter::Grundlagen, "Was gilt hier"),
                    (Reiter::Baufenster, "Baufenster"),
                    (Reiter::Lageplan, "Lageplan und Absteckung"),
                ] {
                    ui.selectable_value(&mut self.reiter, r, t);
                }
                if vorher != self.reiter {
                    self.zeichnen_beenden();
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    schliessen = crate::bedienung::key(ui, 30., 29., "close", "", false, false).clicked();
                });
            });
            ui.separator();
            if self.reiter == Reiter::Lageplan {
                self.lageplan_leiste(ui, plan);
            } else if self.reiter == Reiter::Aufnahmen {
                self.aufnahmen_leiste(ui, plan);
            } else {
                self.werkzeugleiste(ui, plan);
            }
            ui.horizontal_top(|ui| {
                ui.allocate_ui_with_layout(vec2(w - 366., h), Layout::top_down(Align::Min), |ui| {
                    if self.reiter == Reiter::Baufenster && self.bau.im_schnitt {
                        self.schnitt_zeichnen(ui, h);
                    } else if self.reiter == Reiter::Lageplan {
                        self.lageplan_zeichnen(ui, h);
                    } else if self.reiter == Reiter::Aufnahmen {
                        self.aufnahmen_zeichnen(ui, h);
                    } else {
                        self.karte_zeichnen(ui, h, &umrisse, &garten, &meldungen);
                    }
                });
                ui.allocate_ui_with_layout(vec2(354., h), Layout::top_down(Align::Min), |ui| {
                    ScrollArea::vertical().id_salt("grundstueck.seite").max_height(h).auto_shrink([false, false]).show(ui, |ui| {
                        ui.set_width(333.);
                        match self.reiter {
                            Reiter::Kataster => self.seitenleiste(ui, plan),
                            Reiter::Flurstuecke => self.flurstuecke_seite(ui),
                            Reiter::Umgebung => self.umgebung_seite(ui),
                            Reiter::Grundlagen => self.grundlagen_seite(ui, plan),
                            Reiter::Baufenster => self.auflagen_seite(ui, plan),
                            Reiter::Lageplan => self.lageplan_seite(ui, plan),
                            Reiter::Aufnahmen => self.aufnahmen_seite(ui, plan),
                        }
                    });
                });
            });
            ui.separator();
            // LAND-12 und LAND-01 zeigen ihre offenen Angaben selbst.
            let meldungen = if matches!(self.reiter, Reiter::Lageplan | Reiter::Aufnahmen) { &[][..] } else { &meldungen[..] };
            for meldung in meldungen.iter().take(8) {
                let farbe = match meldung.stufe {
                    Stufe::Fehler => RED,
                    Stufe::Hinweis => WARNUNG,
                    Stufe::Ok => GUT,
                };
                ui.label(RichText::new(&meldung.text).size(12.).color(farbe));
            }
            if meldungen.len() > 8 {
                ui.label(txt(format!("… {} weitere Meldungen", meldungen.len() - 8)));
            }
            if !self.fehler.is_empty() {
                ui.label(bold(&self.fehler, 12.).color(RED));
            } else if let Some(t) = self.protokoll.last() {
                ui.label(txt(t));
            }
            ui.horizontal(|ui| {
                ui.label(txt("Nur lokale Dateien. Amtliche Grenzen bleiben unverändert. Strg+Z nimmt die Übernahme zurück."));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    uebernehmen = ui.add_enabled_ui(self.offen_geaendert(), |ui| crate::detail_ui::button(ui, 148., "Übernehmen", true)).inner.clicked();
                    verwerfen = crate::detail_ui::button(ui, 134., if self.offen_geaendert() { "Verwerfen" } else { "Zurück" }, false).clicked();
                });
            });
        });
        if let Some([lage, person, rolle]) = self.bau.freigeben.take() {
            match p.auflagen_freigeben(&lage, &person, &rolle, &crate::ausgabe::calendar()) {
                Ok(t) => {
                    // Der gespeicherte Stand ist jetzt die neue Grundlage.
                    self.basis = p.book.site.grundstueck.clone();
                    self.entwurf = self.basis.as_deref().cloned();
                    self.protokoll.push(t);
                    self.fehler.clear();
                }
                Err(e) => self.fehler = e,
            }
        }
        self.lageplan_ausfuehren(p); // LAND-12
        self.aufnahmen_ausfuehren(p); // LAND-01
        // Nach einem gespeicherten Schritt beginnt der Standort mit dem neuen Stand.
        let zurueck = if self.plan.gespeichert || self.aufn.gespeichert { Ende::Uebernommen } else { Ende::Schliessen };
        self.grundlagen_ausfuehren(p);
        if verwerfen {
            return zurueck;
        }
        if uebernehmen {
            return match p.grundstueck_uebernehmen(self.basis.as_deref(), self.entwurf.clone()) {
                Ok(()) => Ende::Uebernommen,
                Err(e) => {
                    self.fehler = e;
                    Ende::Offen
                }
            };
        }
        if schliessen || antwort.should_close() {
            if !self.offen_geaendert() {
                return zurueck;
            }
            self.fehler = "Bitte die Änderungen übernehmen oder verwerfen.".into();
        }
        Ende::Offen
    }

    fn karte_zeichnen(&mut self, ui: &mut Ui, h: f32, umrisse: &[(String, Vec<Pt>)], garten: &[Kartenzug], meldungen: &[Meldung]) {
        let (r, res) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::click_and_drag());
        let painter = ui.painter_at(r);
        painter.rect_filled(r, 6, PAPER);
        let Some(g) = self.entwurf.clone() else {
            painter.text(r.center(), Align2::CENTER_CENTER, "Kataster einlesen oder einen OSM-Auszug zuordnen.", sem(13.), SUB);
            return;
        };
        let alle: Vec<XY> = g
            .kataster
            .iter()
            .flat_map(|k| k.flurstuecke.iter().flat_map(|f| f.aussen.iter().copied()))
            .chain(g.kontext.iter().flat_map(|c| c.linien.iter().flat_map(|l| l.punkte.iter().copied())))
            .chain(g.ebenen.iter().flat_map(|e| e.objekte.iter().flat_map(|o| o.punkte.iter().copied())))
            .collect();
        let Some(mut rahmen) = alle.first().map(|&p| [p, p]) else { return };
        // Bei Kataster zählt der amtliche Bestand. Kontext darf größer sein.
        let basis: Vec<XY> = g.kataster.as_ref().map_or(alle.clone(), |k| k.flurstuecke.iter().flat_map(|f| f.aussen.iter().copied()).collect());
        for p in &basis {
            rahmen = [[rahmen[0][0].min(p[0]), rahmen[0][1].min(p[1])], [rahmen[1][0].max(p[0]), rahmen[1][1].max(p[1])]];
        }
        let mitte = [(rahmen[0][0] + rahmen[1][0]) * 0.5, (rahmen[0][1] + rahmen[1][1]) * 0.5];
        let ausdehnung = (rahmen[1][0] - rahmen[0][0]).max(rahmen[1][1] - rahmen[0][1]).max(1.) as f32;
        if res.hovered() {
            let s = ui.input(|i| i.smooth_scroll_delta.y);
            if s != 0. {
                self.zoom = (self.zoom * (1. + s * 0.002)).clamp(0.05, 200.);
            }
        }
        if res.dragged() && self.werkzeug != Werkzeug::Kontrolle {
            self.versatz += res.drag_delta();
        }
        let massstab = (r.width().min(r.height()) - 60.) / ausdehnung * self.zoom;
        let zentrum = r.center() + self.versatz;
        let bild = |p: XY| zentrum + vec2(((p[0] - mitte[0]) as f32) * massstab, -((p[1] - mitte[1]) as f32) * massstab);
        let welt = |q: Pos2| [mitte[0] + ((q.x - zentrum.x) / massstab) as f64, mitte[1] - ((q.y - zentrum.y) / massstab) as f64];
        // LAND-13 · Das Luftbild liegt unter allem anderen.
        let luftbild = self.luftbilder_zeichnen(&painter, &g, &bild);
        let lauf = crate::text::bildschirm::beginnen(&painter); // PLN-07
        // Kontext zuerst, gestrichelt und gedämpft.
        let kontext_farbe = Color32::from_rgb(196, 120, 40);
        for c in &g.kontext {
            for l in &c.linien {
                let mut pts: Vec<Pos2> = l.punkte.iter().map(|&p| bild(p)).collect();
                if let [p] = pts[..] {
                    painter.circle_stroke(p, 4., Stroke::new(1.2_f32, kontext_farbe)); // Baum aus OSM
                    continue;
                }
                if l.geschlossen {
                    pts.push(pts[0]);
                }
                painter.extend(Shape::dashed_line(&pts, Stroke::new(1.2_f32, kontext_farbe.gamma_multiply(0.8)), 6., 4.));
            }
        }
        umgebung::ebenen_zeichnen(&painter, &g, &bild);
        // Aktueller Stand mit Entwürfen. Ohne Entwurf ist es das Kataster.
        let stand = g.parzellen().unwrap_or_default();
        // Amtliche Flurstücke
        if let Some(k) = &g.kataster {
            for f in &k.flurstuecke {
                let an = g.auswahl.contains(&f.kennung);
                // Über einem Luftbild bleibt nur ein Hauch der Auswahl.
                if !luftbild {
                    flaeche(&painter, f, &bild, if an { SOFT } else { WHITE });
                } else if an {
                    flaeche(&painter, f, &bild, SOFT.gamma_multiply(0.3));
                }
                for ring in std::iter::once(&f.aussen).chain(f.innen.iter()) {
                    painter.add(Shape::closed_line(ring.iter().map(|&p| bild(p)).collect(), Stroke::new(if an { 2.0_f32 } else { 1.2 }, if an { TEAL } else { INK })));
                }
            }
        }
        self.entwurf_zeichnen(&painter, &g, &stand, &bild);
        for p in &stand {
            let f = &p.flurstueck;
            let m = pruefung::mitte(f.aussen.iter());
            let m = if innen_punkt(m, &f.aussen) && !f.innen.iter().any(|h| innen_punkt(m, h)) { m } else { f.aussen[0] };
            let farbe = if p.entwurf { WARNUNG } else if g.auswahl.contains(&f.kennung) { TEAL } else { SUB };
            painter.text(bild(m), Align2::CENTER_CENTER, if p.entwurf { format!("{}\nEntwurf", f.kennung) } else { f.kennung.clone() }, sem(11.), farbe);
        }
        if self.reiter == Reiter::Baufenster {
            self.auflagen_zeichnen(&painter, &g, &bild);
        }
        // Gebäude
        let ueber = meldungen.iter().any(|m| m.stufe == Stufe::Fehler && m.thema == Thema::Grenze);
        if let Some(lage) = g.lage {
            // REG-04: Freianlagen unter den Gebäuden, Bestand und Entfall gestrichelt.
            for z in garten {
                let pts: Vec<Pos2> = z.punkte.iter().map(|&p| bild(lage.gitter(p))).collect();
                let s = Stroke::new(z.breite, if z.gruen { GARTEN } else { SUB });
                if z.gestrichelt {
                    painter.extend(Shape::dashed_line(&pts, s, 7., 4.));
                } else {
                    painter.add(Shape::line(pts, s));
                }
            }
            for (_, ring) in umrisse {
                let pts: Vec<Pos2> = ring.iter().map(|&p| bild(lage.gitter(p))).collect();
                if pts.len() >= 3 {
                    painter.add(Shape::closed_line(pts, Stroke::new(2_f32, if ueber { RED } else { NAVY })));
                }
            }
            let o = bild(lage.ursprung);
            painter.circle_stroke(o, 5., Stroke::new(1.5_f32, NAVY));
            painter.text(o + vec2(7., 7.), Align2::LEFT_TOP, "0/0", sem(10.), NAVY);
        }
        // Kontrollstrecken
        for c in &g.kontrollen {
            let ok = !meldungen.iter().any(|m| m.stufe == Stufe::Fehler && m.text.starts_with(&format!("{}:", c.name)));
            painter.line_segment([bild(c.von), bild(c.bis)], Stroke::new(2_f32, if ok { GUT } else { RED }));
            painter.text(bild([(c.von[0] + c.bis[0]) * 0.5, (c.von[1] + c.bis[1]) * 0.5]), Align2::CENTER_BOTTOM, &c.name, sem(11.), if ok { GUT } else { RED });
        }
        for &p in &self.punkte {
            painter.circle_filled(bild(p), 5., TEAL);
        }
        if self.werkzeug == Werkzeug::Zeichnen {
            painter.add(Shape::line(self.punkte.iter().map(|&p| bild(p)).collect(), Stroke::new(2_f32, TEAL)));
        }
        // Nordpfeil (Gitternord) und Maßstabsbalken
        let n = r.right_top() + vec2(-26., 18.);
        painter.arrow(n + vec2(0., 26.), vec2(0., -24.), Stroke::new(2_f32, INK));
        painter.text(n + vec2(0., 30.), Align2::CENTER_TOP, "N", sem(11.), INK);
        let laenge = [1., 2., 5., 10., 20., 50., 100., 200., 500., 1000.].into_iter().find(|&m| m * massstab >= 60.).unwrap_or(1000.);
        let a = r.left_bottom() + vec2(14., -16.);
        painter.line_segment([a, a + vec2(laenge * massstab, 0.)], Stroke::new(3_f32, INK));
        crate::text::bildschirm::fest(&painter, || {
            painter.text(a + vec2(0., -6.), Align2::LEFT_BOTTOM, format!("{laenge} m · Gitternord oben"), sem(10.5), INK)
        });
        lauf.ordnen(&painter, None);
        painter.rect_stroke(r, 6, Stroke::new(1_f32, EDGE), StrokeKind::Inside);
        // Klick: Grenzpunkt fangen oder Flurstück wählen
        if res.clicked() {
            if let Some(q) = res.interact_pointer_pos() {
                let w = welt(q);
                match self.werkzeug {
                    Werkzeug::Kontrolle => match g.grenzpunkt(w).or_else(|| {
                        // Bei kleinem Maßstab großzügiger fangen: 10 Pixel.
                        let k = g.kataster.as_ref()?;
                        k.flurstuecke.iter().flat_map(|f| f.punkte()).copied().min_by(|a, b| {
                            (a[0] - w[0]).hypot(a[1] - w[1]).total_cmp(&(b[0] - w[0]).hypot(b[1] - w[1]))
                        }).filter(|p| bild(*p).distance(q) < 10.)
                    }) {
                        Some(p) if self.punkte.len() < 2 => self.punkte.push(p),
                        Some(_) => self.punkte = vec![],
                        None => self.fehler = "Dort liegt kein amtlicher Grenzpunkt.".into(),
                    },
                    Werkzeug::Zeichnen => {
                        // Grenzpunkte innerhalb von 10 Pixeln fangen.
                        let fang = stand
                            .iter()
                            .flat_map(|p| p.flurstueck.punkte())
                            .copied()
                            .filter(|&p| bild(p).distance(q) < 10.)
                            .min_by(|&a, &b| bild(a).distance(q).total_cmp(&bild(b).distance(q)));
                        self.punkte.push(fang.unwrap_or(w));
                    }
                    Werkzeug::Waehlen => {
                        let treffer = stand
                            .iter()
                            .map(|p| &p.flurstueck)
                            .filter(|f| innen_punkt(w, &f.aussen) && !f.innen.iter().any(|h| innen_punkt(w, h)))
                            .min_by(|a, b| a.flaeche().total_cmp(&b.flaeche()));
                        if let Some(f) = treffer {
                            let mut a = g.auswahl.clone();
                            if a.contains(&f.kennung) {
                                a.retain(|x| x != &f.kennung);
                            } else {
                                a.push(f.kennung.clone());
                            }
                            self.schritt(Schritt::Waehlen(a));
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
pub(crate) fn ebenen_probe(painter: &Painter, g: &Grundstueck, bild: &impl Fn(XY) -> Pos2) {
    umgebung::ebenen_zeichnen(painter, g, bild);
}

fn flaeche(painter: &Painter, f: &Flurstueck, bild: &impl Fn(XY) -> Pos2, farbe: Color32) {
    let mut xy = Vec::new();
    let mut loecher = Vec::new();
    let mut pts = Vec::new();
    for (i, ring) in std::iter::once(&f.aussen).chain(f.innen.iter()).enumerate() {
        if i > 0 {
            loecher.push(pts.len());
        }
        for &p in ring {
            let q = bild(p);
            xy.extend([q.x as f64, q.y as f64]);
            pts.push(q);
        }
    }
    let Ok(tris) = earcutr::earcut(&xy, &loecher, 2) else { return };
    let mut mesh = epaint::Mesh::default();
    for p in &pts {
        mesh.colored_vertex(*p, farbe);
    }
    for t in tris.chunks_exact(3) {
        mesh.add_triangle(t[0] as u32, t[1] as u32, t[2] as u32);
    }
    painter.add(Shape::mesh(mesh));
}

impl Plan {
    /// Gebäudeumrisse in lokalen Metern für die Grenzprüfung.
    pub(crate) fn gebaeude_umrisse(&self) -> Vec<(String, Vec<Pt>)> {
        let mut out = Vec::new();
        if let Some(h) = &self.book.house {
            if let Some(f) = h.levels.first() {
                out.push(("Erdgeschoss".to_owned(), f.plate.outline.clone()));
            }
        }
        for b in &self.book.volumes.bodies {
            out.push((b.label.clone(), b.ring.clone()));
        }
        out
    }

    /// Gemeinsamer Weg für Oberfläche und Agenten. Mehrere Schritte werden
    /// zusammen geprüft und als ein Projektschritt gespeichert.
    pub(crate) fn grundstueck_anwenden(&mut self, bezug: Option<Bezug>, schritte: Vec<Schritt>) -> R<Vec<String>> {
        let basis = self.book.site.grundstueck.clone();
        let mut g = match &basis {
            Some(g) => (**g).clone(),
            None => Grundstueck::neu(bezug.ok_or("Für ein neues Grundstück das Bezugssystem angeben.")?)?,
        };
        let mut log = Vec::new();
        for s in schritte {
            log.push(g.anwenden(s)?);
        }
        self.grundstueck_uebernehmen(basis.as_deref(), Some(g))?;
        Ok(log)
    }

    /// Übernimmt einen Entwurf, wenn der Projektstand seit dem Öffnen gleich
    /// geblieben ist. Ein leeres Grundstück wird entfernt.
    pub(crate) fn grundstueck_uebernehmen(&mut self, basis: Option<&Grundstueck>, neu: Option<Grundstueck>) -> R<()> {
        if self.book.site.grundstueck.as_deref() != basis {
            return Err("Das Grundstück wurde inzwischen geändert. Bitte neu öffnen.".into());
        }
        let neu = neu.filter(|g| !g.ist_leer());
        if let Some(g) = &neu {
            g.validate()?;
        }
        let mut b = self.book.clone();
        b.site.grundstueck = neu.map(Box::new);
        b.site.validate()?;
        self.try_commit_all(self.doc.clone(), b, false)
    }
}
