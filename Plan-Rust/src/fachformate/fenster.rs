//! Fenster „Ausgeben“: je Format wofür es taugt, was enthalten ist und was
//! fehlt. Gezählt und geschrieben wird im Hintergrund am Stand des Klicks.
use super::umfang::Zahlen;
use super::{erzeugen, geschosse, paket, Auswahl, Format, Liste, R};
use crate::app::{bold, txt, Plan, Tool, EDGE, HAUPT, SOFT, TEAL, WARNUNG, WHITE};
use crate::ausgabe::Files;
use eframe::egui::*;
use std::{
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{channel, Receiver, TryRecvError},
        Arc,
    },
};

const BREITE: f32 = 620.;
const SPALTE: f32 = 148.;
const HOEHE: f32 = 372.;
/// Die Auswertung der Körper braucht mehr Stapel als ein Faden sonst hat.
const STAPEL: usize = 16 * 1024 * 1024;

enum Ziel {
    Datei(PathBuf),
    Ordner(PathBuf, String),
}
struct Auftrag {
    ziel: Ziel,
    post: Receiver<R<Files>>,
    stop: Arc<AtomicBool>,
}
impl Drop for Auftrag {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

#[derive(Default)]
pub(crate) struct Werkzeug {
    pub fenster: bool,
    wahl: Auswahl,
    /// Zahlen zum genannten Modellstand.
    zahlen: Option<([u64; 2], Zahlen)>,
    zaehlt: Option<([u64; 2], Receiver<Zahlen>)>,
    auftrag: Option<Auftrag>,
}
impl Werkzeug {
    /// Für die Prüfbilder: Format mit fertigen Zahlen zeigen.
    pub(crate) fn zeigen(&mut self, format: Format, revision: [u64; 2], zahlen: Zahlen) {
        (self.fenster, self.wahl.format, self.zahlen) = (true, format, Some((revision, zahlen)));
    }
    #[cfg(test)]
    pub(super) fn bereit(&self) -> bool {
        self.zahlen.is_some() && self.zaehlt.is_none()
    }
}

fn faden<T: Send + 'static>(c: &Context, arbeit: impl FnOnce() -> T + Send + 'static) -> R<Receiver<T>> {
    let (tx, post) = channel();
    let c = c.clone();
    std::thread::Builder::new()
        .name("fachformate".into())
        .stack_size(STAPEL)
        .spawn(move || {
            let _ = tx.send(arbeit());
            c.request_repaint();
        })
        .map_err(|e| format!("Die Ausgabe konnte nicht starten. {e}"))?;
    Ok(post)
}

enum Klick {
    Datei,
    Ordner,
    Abbrechen,
}

impl Plan {
    pub(crate) fn ausgeben_oeffnen(&mut self) {
        self.tool(Tool::Select);
        self.fachformate.wahl.geschoss = self.book.index();
        self.fachformate.fenster = true;
    }

    pub(crate) fn ausgeben_fenster(&mut self, c: &Context) {
        self.ausgabe_abholen();
        if !self.fachformate.fenster {
            return;
        }
        self.umfang_zaehlen(c);
        let mut w = std::mem::take(&mut self.fachformate);
        w.wahl.geschoss = w.wahl.geschoss.min(geschosse(&self.book) - 1);
        let sperre = self.export_ready().err();
        let (mut offen, mut klick) = (true, None);
        Window::new("Ausgeben")
            .id(Id::new("ausgeben-fenster"))
            .open(&mut offen)
            .anchor(Align2::RIGHT_TOP, vec2(-12., 96.))
            .default_width(BREITE)
            .resizable(false)
            .collapsible(false)
            .show(c, |ui| {
                ui.set_width(BREITE);
                ui.horizontal_top(|ui| {
                    ui.allocate_ui_with_layout(vec2(SPALTE, HOEHE), Layout::top_down(Align::Min), |ui| {
                        ui.set_width(SPALTE);
                        for f in Format::ALLE {
                            if eintrag(ui, f, w.wahl.format == f).clicked() {
                                w.wahl.format = f;
                            }
                        }
                    });
                    ui.add_space(8.);
                    ui.allocate_ui_with_layout(vec2(BREITE - SPALTE - 24., HOEHE), Layout::top_down(Align::Min), |ui| {
                        ui.set_width(BREITE - SPALTE - 24.);
                        ScrollArea::vertical()
                            .id_salt(("ausgeben-umfang", w.wahl.format.endung()))
                            .auto_shrink([false, false])
                            .max_height(HOEHE)
                            .show(ui, |ui| self.umfang_zeigen(ui, &mut w));
                    });
                });
                ui.separator();
                fuss(ui, &w, sperre.as_deref(), &mut klick);
            });
        w.fenster = offen;
        self.fachformate = w;
        let ergebnis = match klick {
            Some(Klick::Datei) => self.ausgeben_datei(c),
            Some(Klick::Ordner) => self.ausgeben_ordner(c),
            Some(Klick::Abbrechen) => {
                self.fachformate.auftrag = None;
                self.note("Ausgabe abgebrochen.", false);
                Ok(())
            }
            None => Ok(()),
        };
        if let Err(e) = ergebnis {
            self.note(e, true);
        }
    }

    /// Zählt nach einer Änderung neu, beim Ziehen mit der Maus noch nicht.
    fn umfang_zaehlen(&mut self, c: &Context) {
        let revision = self.modellrevision();
        let w = &mut self.fachformate;
        if let Some((r, post)) = &w.zaehlt {
            match post.try_recv() {
                Ok(z) => {
                    w.zahlen = Some((*r, z));
                    w.zaehlt = None;
                }
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => w.zaehlt = None,
            }
        }
        let neu = w.zahlen.as_ref().is_none_or(|(r, _)| *r != revision);
        if !neu || (w.zahlen.is_some() && c.input(|i| i.pointer.any_down())) {
            return;
        }
        let (d, b) = (self.doc.clone(), self.book.clone());
        match faden(c, move || Zahlen::aus(&d, &b)) {
            Ok(post) => w.zaehlt = Some((revision, post)),
            Err(e) => self.note(e, true),
        }
    }

    fn umfang_zeigen(&self, ui: &mut Ui, w: &mut Werkzeug) {
        let f = w.wahl.format;
        let Some((_, z)) = &w.zahlen else {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(txt("Umfang wird ermittelt …"));
            });
            return;
        };
        let u = f.umfang(z);
        ui.label(bold(f.name(), 18.));
        ui.label(txt(u.wofuer).size(13.));
        ui.add_space(8.);
        if let Some(g) = u.gesperrt {
            ui.label(txt(g).size(13.).color(WARNUNG));
            ui.add_space(8.);
            if ui.button("DXF zeigen").clicked() {
                w.wahl.format = Format::Dxf;
            }
            return;
        }
        if f.je_geschoss() && z.geschosse > 1 {
            ui.horizontal(|ui| {
                ui.label(txt("Geschoss"));
                ComboBox::from_id_salt("ausgeben-geschoss")
                    .width(180.)
                    .selected_text(self.book.level_name(w.wahl.geschoss))
                    .show_ui(ui, |ui| {
                        for ix in 0..geschosse(&self.book) {
                            ui.selectable_value(&mut w.wahl.geschoss, ix, self.book.level_name(ix));
                        }
                    });
            });
            ui.add_space(8.);
        }
        if f == Format::Csv {
            ui.horizontal(|ui| {
                ui.label(txt("Liste"));
                ComboBox::from_id_salt("ausgeben-liste")
                    .width(180.)
                    .selected_text(w.wahl.liste.titel())
                    .show_ui(ui, |ui| {
                        for l in Liste::ALLE {
                            ui.selectable_value(&mut w.wahl.liste, l, l.titel());
                        }
                    });
            });
            ui.add_space(8.);
        }
        ui.label(bold("Enthalten", 13.));
        ui.label(txt(u.enthalten));
        ui.add_space(8.);
        ui.label(bold("Fehlt", 13.));
        for t in &u.fehlt {
            ui.label(txt(format!("·  {t}")));
        }
        ui.add_space(8.);
        ui.label(bold("Gut zu wissen", 13.));
        for t in &u.hinweise {
            ui.label(txt(*t));
        }
    }

    fn ausgeben_datei(&mut self, c: &Context) -> R<()> {
        self.export_ready()?;
        let w = self.fachformate.wahl;
        let endung = w.format.endung();
        let Some(ziel) = rfd::FileDialog::new()
            .add_filter(w.format.name(), &[endung])
            .set_file_name(w.dateiname(&self.book.meta))
            .save_file()
        else {
            return Ok(());
        };
        self.ausgabe_starten(c, w, Some(ziel), None)
    }
    fn ausgeben_ordner(&mut self, c: &Context) -> R<()> {
        self.export_ready()?;
        let Some(ordner) = rfd::FileDialog::new().pick_folder() else { return Ok(()) };
        self.ausgabe_starten(c, self.fachformate.wahl, None, Some(ordner))
    }
    /// Schreibt den Stand dieses Augenblicks. Spätere Änderungen am Modell
    /// kommen nicht mehr in die Datei.
    pub(super) fn ausgabe_starten(&mut self, c: &Context, w: Auswahl, datei: Option<PathBuf>, ordner: Option<PathBuf>) -> R<()> {
        if self.fachformate.auftrag.is_some() {
            return Err("Es läuft bereits eine Ausgabe.".into());
        }
        if let Some(p) = &datei {
            self.ausgabeziel_pruefen(p)?;
        }
        let stop = Arc::new(AtomicBool::new(false));
        let (d, b, halt) = (self.doc.clone(), self.book.clone(), stop.clone());
        let (ziel, post) = match (datei, ordner) {
            (Some(p), _) => {
                let post = faden(c, move || erzeugen(&d, &b, w, &halt).map(|bytes| vec![(String::new(), bytes)]))?;
                (Ziel::Datei(p), post)
            }
            (None, Some(o)) => {
                let name = format!("{}-Fachformate", self.book.meta.stem());
                (Ziel::Ordner(o, name), faden(c, move || paket(&d, &b, &halt))?)
            }
            (None, None) => return Err("Das Ziel fehlt.".into()),
        };
        self.fachformate.auftrag = Some(Auftrag { ziel, post, stop });
        Ok(())
    }
    #[cfg(test)]
    pub(super) fn ausgabe_laeuft(&self) -> bool {
        self.fachformate.auftrag.is_some()
    }
    pub(super) fn ausgabe_abholen(&mut self) {
        let Some(a) = &self.fachformate.auftrag else { return };
        let ergebnis = match a.post.try_recv() {
            Ok(e) => e,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Err("Die Ausgabe ist unerwartet abgebrochen. Es wurde nichts geschrieben.".into()),
        };
        let gespeichert = ergebnis.and_then(|dateien| match &a.ziel {
            Ziel::Datei(p) => {
                let bytes = dateien.first().map(|(_, b)| b.as_slice()).unwrap_or_default();
                crate::dateien::publish(p, bytes, |_| Ok(())).map(|()| p.clone())
            }
            Ziel::Ordner(o, name) => crate::ausgabe::save_folder(o, name, dateien),
        });
        self.fachformate.auftrag = None;
        match gespeichert {
            Ok(p) => self.note(format!("Gespeichert   {}", p.display()), false),
            Err(e) => self.note(e, true),
        }
    }
}

fn eintrag(ui: &mut Ui, f: Format, gewaehlt: bool) -> Response {
    let (r, a) = ui.allocate_exact_size(vec2(SPALTE, 36.), Sense::click());
    if gewaehlt || a.hovered() {
        ui.painter().rect_filled(r, 8, if gewaehlt { SOFT } else { EDGE.gamma_multiply(0.5) });
    }
    if a.has_focus() {
        ui.painter().rect_stroke(r, 8, Stroke::new(2f32, TEAL), StrokeKind::Inside);
    }
    let zeile = |t: RichText, x: f32, seite: Align2| {
        let g = WidgetText::from(t).into_galley(ui, Some(TextWrapMode::Extend), f32::INFINITY, TextStyle::Body);
        let ort = seite.anchor_size(pos2(x, r.center().y), g.size());
        ui.painter().galley(ort.min, g, TEAL);
    };
    zeile(bold(f.name(), 13.), r.left() + 10., Align2::LEFT_CENTER);
    if f == Format::Dwg {
        zeile(txt("gesperrt").color(WARNUNG), r.right() - 10., Align2::RIGHT_CENTER);
    }
    a.widget_info(|| WidgetInfo::selected(WidgetType::SelectableLabel, true, gewaehlt, f.name()));
    a
}

fn fuss(ui: &mut Ui, w: &Werkzeug, sperre: Option<&str>, klick: &mut Option<Klick>) {
    if let Some(g) = sperre {
        ui.label(txt(g).color(WARNUNG));
    }
    ui.horizontal(|ui| {
        if w.auftrag.is_some() {
            ui.spinner();
            ui.label(txt("Datei wird geschrieben …"));
            if ui.button("Abbrechen").clicked() {
                *klick = Some(Klick::Abbrechen);
            }
            return;
        }
        let gesperrt = w.wahl.format == Format::Dwg;
        let text = format!("{} speichern …", w.wahl.format.name());
        let knopf = Button::new(RichText::new(text).size(13.).color(WHITE)).fill(HAUPT).min_size(vec2(0., 36.));
        if ui
            .add_enabled(sperre.is_none() && !gesperrt, knopf)
            .on_disabled_hover_text(if gesperrt { super::umfang::DWG_SPERRE } else { "Zuerst die Angaben zur Ausgabe klären." })
            .clicked()
        {
            *klick = Some(Klick::Datei);
        }
        if ui
            .add_enabled(sperre.is_none(), Button::new("Alle in einen Ordner …").min_size(vec2(0., 36.)))
            .on_hover_text("Alle Formate zum selben Stand, dazu der Umfang als Textdatei")
            .clicked()
        {
            *klick = Some(Klick::Ordner);
        }
    });
}
