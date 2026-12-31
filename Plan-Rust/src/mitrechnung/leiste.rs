//! LIVE-01 · Kennzahlenleiste über der Statuszeile.
use super::{
    anzeige::{self, Feldtext, FAECHER},
    dienst::{Dienst, Lage},
    einzelheiten, Fach,
};
use crate::{app::*, einstieg::Action};
use eframe::egui::{text::LayoutJob, *};
use std::path::PathBuf;

/// Tastaturfokus auf hellen Flächen nach dem App-Standard.
const FOKUS: Color32 = Color32::from_rgb(0, 127, 150);
/// Unterhalb dieser Breite nennt jedes Feld nur seinen wichtigsten Zusatz.
const AB_BREIT: f32 = 1080.;
/// Schmaler wird kein Feld, sonst wäre ein Betrag nicht mehr ganz lesbar.
/// Was dann keinen Platz hat, steht im Menü „+2“.
const MINDEST: f32 = 108.;
/// Breite des Knopfs zum Ausblenden und des Menüs.
const KNOPF: f32 = 28.;
const MEHR: f32 = 40.;
/// Unter dieser Fensterhöhe geht während der Sprachbegleitung die Zeichnung vor.
const AB_HOCH: f32 = 1000.;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Feld {
    Fach(Fach),
    Hinweise,
}
const FELDER: [Feld; 5] = [
    Feld::Fach(FAECHER[0]),
    Feld::Fach(FAECHER[1]),
    Feld::Fach(FAECHER[2]),
    Feld::Fach(FAECHER[3]),
    Feld::Hinweise,
];
impl Feld {
    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Fach(f) => anzeige::fachname(f),
            Self::Hinweise => "Hinweise",
        }
    }
}

/// Rechendienst und Zustand der Leiste.
pub(crate) struct Mitrechnung {
    pub dienst: Dienst,
    pub sichtbar: bool,
    /// Feld, dessen Einzelheiten offen sind.
    pub offen: Option<Feld>,
    /// Lage der Felder im letzten Bild, leer ohne sichtbare Leiste.
    pub(super) kanten: Vec<(Feld, Rect)>,
    /// Von Hand eingeblendet, obwohl die Sprachbegleitung den Platz braucht.
    trotzdem: bool,
    pfad: Option<PathBuf>,
    /// LIVE-06 · Geöffneter Dialog für Schnee und Wind.
    pub(super) standort: Option<super::tragwerk::standort::dialog::Entwurf>,
}
impl Default for Mitrechnung {
    fn default() -> Self {
        Self { dienst: Dienst::default(), sichtbar: true, offen: None, kanten: vec![], trotzdem: false, pfad: None, standort: None }
    }
}
impl Mitrechnung {
    /// Beim Laden eines Projekts. Die Leiste bleibt ein- oder ausgeblendet.
    pub(crate) fn zuruecksetzen(&mut self) {
        self.dienst.zuruecksetzen();
        self.offen = None;
        self.standort = None;
    }
    /// Die Wahl gilt je Person und Gerät, nicht je Projekt.
    pub(crate) fn wiederherstellen(&mut self, ordner: PathBuf) {
        let pfad = ordner.join("Kennzahlen.json");
        if let Some(v) = std::fs::read(&pfad).ok().and_then(|b| serde_json::from_slice(&b).ok()) {
            self.sichtbar = v;
        }
        self.pfad = Some(pfad);
    }
    pub(crate) fn umschalten(&mut self) -> std::io::Result<()> {
        self.sichtbar = !self.sichtbar;
        self.offen = None;
        if let Some(p) = &self.pfad {
            if let Some(ordner) = p.parent() {
                std::fs::create_dir_all(ordner)?;
            }
            std::fs::write(p, serde_json::to_vec(&self.sichtbar)?)?;
        }
        Ok(())
    }
}

impl Plan {
    pub(crate) fn modellrevision(&self) -> [u64; 2] {
        [self.revision.epoch(), self.revision.current()]
    }
    /// Einmal je Bild, vor den Tasten und vor dem Zeichnen.
    pub(crate) fn mitrechnung_takt(&mut self, c: &Context) {
        // Jede Ansicht setzt die Leiste neu. Ohne sie gibt es auch keine Lage.
        self.mitrechnung.kanten.clear();
        self.mitrechnung.trotzdem &= self.live.open;
        // LIVE-04: Der Vergleich der Varianten braucht die Ergebnisse ebenfalls.
        if !self.mitrechnung.sichtbar && !self.entscheidungen.open {
            self.mitrechnung.dienst.ruhen();
            return;
        }
        let revision = self.modellrevision();
        self.mitrechnung.dienst.preisstand(crate::richtpreise::bestand::fassung()); // KOS-02
        self.mitrechnung.dienst.takt(revision, &self.doc, &self.book, Some(c));
        // Esc schließt die Einzelheiten. Beim Zeichnen beendet es zuerst das
        // Werkzeug, bei Eingaben, Menüs und Dialogen gilt es diesen.
        if self.mitrechnung.offen.is_some()
            && self.kennzahlen_moeglich(c)
            && self.tool == Tool::Select
            && self.anchor.is_none()
            && !self.kontext_offen(c)
            && !c.wants_keyboard_input()
            && c.memory(|m| !m.any_popup_open() && m.top_modal_layer().is_none())
            && c.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
        {
            self.mitrechnung.offen = None;
        }
    }
    /// Rechnet ohne laufende Oberfläche bis zum heutigen Stand. Nur für
    /// Prüfbilder. Nach `geduld` bleibt der erreichte Zustand stehen.
    pub(crate) fn kennzahlen_abwarten(&mut self, geduld: std::time::Duration) {
        let (beginn, revision) = (std::time::Instant::now(), self.modellrevision());
        while !self.mitrechnung.dienst.fertig(revision) && beginn.elapsed() < geduld {
            self.mitrechnung.dienst.takt(revision, &self.doc, &self.book, None);
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }
    pub(crate) fn kennzahlen_umschalten(&mut self) {
        if let Err(e) = self.mitrechnung.umschalten() {
            self.note(format!("Die Einstellung für die Kennzahlen lässt sich nicht speichern. {e}"), true);
        }
    }
    /// Die Leiste gehört zu Grundriss, Schnitt, 3D und den Fachansichten.
    /// Arbeitsbereiche, Planausgabe und eigene Editoren behalten ihre Fläche.
    fn kennzahlen_moeglich(&self, c: &Context) -> bool {
        !self.entry.open
            && !self.out.open
            && !self.st.open
            && !self.ng.open
            && !self.furnishing.open
            && !crate::bereich::offen(c)
    }
    /// Mit der Sprachbegleitung bliebe in niedrigen Fenstern zu wenig Zeichnung
    /// übrig. Die Leiste weicht dann, bis sie jemand über die Statuszeile holt.
    fn kennzahlen_weichen(&self, c: &Context) -> bool {
        self.live.open
            && !self.mitrechnung.trotzdem
            && c.screen_rect().height() < AB_HOCH
            && !self.tech.open
            && !self.tragwerk.open
    }
    /// Knopf in der Statuszeile, solange die Leiste nicht zu sehen ist.
    pub(crate) fn kennzahlen_schalter(&mut self, ui: &mut Ui) {
        let aus = !self.mitrechnung.sichtbar;
        if !aus && !(self.kennzahlen_moeglich(ui.ctx()) && self.kennzahlen_weichen(ui.ctx())) {
            return;
        }
        let hilfe = "Baukosten, Tragwerk, Energie und Raumluft beim Zeichnen anzeigen";
        if ui.button(txt("Kennzahlen")).on_hover_text(hilfe).clicked() {
            self.mitrechnung.trotzdem = true;
            if aus {
                self.kennzahlen_umschalten();
            }
        }
    }

    /// Kennzahlen und Wirkung des letzten Schritts, unter der Zeichnung. Jede
    /// Ansicht ruft sie nach ihren Seitenspalten und vor der Mitte auf. So
    /// behalten Palette, Eigenschaften und Agent ihre volle Höhe.
    pub(crate) fn kennzahlenzeilen(&mut self, c: &Context) {
        self.kennzahlenleiste(c);
        self.wirkungszeile(c); // LIVE-04
    }
    fn kennzahlenleiste(&mut self, c: &Context) {
        self.mitrechnung.kanten.clear();
        if !self.mitrechnung.sichtbar || !self.kennzahlen_moeglich(c) || self.kennzahlen_weichen(c) {
            return;
        }
        let revision = self.modellrevision();
        let fenster = c.screen_rect();
        let flach = fenster.height() < 860. || fenster.width() < 1000.;
        let hoehe = if flach { 34. } else { 44. };
        let m = &mut self.mitrechnung;
        let mut aus = false;
        TopBottomPanel::bottom("kennzahlen")
            .frame(
                Frame::new()
                    .fill(WHITE)
                    .inner_margin(Margin::symmetric(8, 0))
                    .stroke(Stroke::new(1f32, EDGE)),
            )
            .exact_height(hoehe)
            .show(c, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.;
                    let platz = ui.available_width();
                    let schmal = platz < AB_BREIT;
                    let (gezeigt, breite) = aufteilen(platz);
                    let (vorne, im_menue) = FELDER[..FELDER.len() - 1].split_at(gezeigt - 1);
                    let mut felder = vorne.to_vec();
                    // Die Hinweise bleiben immer sichtbar.
                    felder.push(Feld::Hinweise);
                    for feld in felder {
                        if feld == Feld::Hinweise && !im_menue.is_empty() {
                            let r = weitere(ui, vec2(MEHR, hoehe), im_menue, &mut m.offen);
                            m.kanten.extend(im_menue.iter().map(|f| (*f, r)));
                        }
                        let t = match feld {
                            Feld::Fach(f) => anzeige::feldtext(&m.dienst, f, revision, schmal),
                            Feld::Hinweise => anzeige::hinweisfeld(&m.dienst, revision),
                        };
                        let r = zeichnen(ui, vec2(breite, hoehe), feld, &t, m.offen == Some(feld), flach);
                        m.kanten.push((feld, r.rect));
                        if r.clicked() {
                            m.offen = (m.offen != Some(feld)).then_some(feld);
                        }
                        r.on_hover_ui(|ui| hilfe(ui, &m.dienst, feld, revision));
                    }
                    aus = crate::bedienung::key(ui, 26., 26., "close", "", false, false)
                        .on_hover_text("Kennzahlen ausblenden. Der Knopf „Kennzahlen“ in der Statuszeile holt sie zurück.")
                        .clicked();
                });
            });
        // Ein Schritt aus diesem Bild ist erst im nächsten Takt bekannt.
        if !m.dienst.fertig(revision) && m.dienst.laeufe() == 0 {
            c.request_repaint_after(m.dienst.ruhe);
        }
        if aus {
            self.kennzahlen_umschalten();
        }
    }

    /// Einzelheiten zum gewählten Feld, direkt über der Leiste.
    pub(crate) fn kennzahlen_fenster(&mut self, c: &Context) {
        self.standortlasten_dialog(c); // LIVE-06
        let Some(feld) = self.mitrechnung.offen else { return };
        // Ohne sichtbare Leiste ruht das Fenster und kommt mit ihr zurück.
        let Some(kante) = self.mitrechnung.kanten.iter().find(|(f, _)| *f == feld).map(|(_, r)| *r) else {
            return;
        };
        let revision = self.modellrevision();
        let raum = crate::bereich::feld(c);
        let breite = (raum.width() - 24.).clamp(240., 420.);
        let x = kante.left().min(raum.right() - breite - 24.).max(raum.left() + 4.);
        // Titel und Ränder brauchen rund 60 px über der Leiste.
        let hoehe = (kante.top() - raum.top() - 66.).clamp(100., 460.);
        let mut offen = true;
        let mut ziel = None;
        let mut fortschreibung = false; // PLN-10
        let mut standort = false;
        let dienst = &self.mitrechnung.dienst;
        Window::new(feld.name())
            .id(Id::new("kennzahlen.einzelheiten"))
            .open(&mut offen)
            .pivot(Align2::LEFT_BOTTOM)
            .fixed_pos(pos2(x, kante.top() - 6.))
            .constrain_to(raum)
            .collapsible(false)
            .resizable(false)
            .show(c, |ui| {
                ui.set_width(breite);
                // LIVE-06
                if feld == Feld::Fach(Fach::Tragwerk) {
                    standort = ui
                        .button(txt("Schnee und Wind festlegen …").color(TEAL))
                        .on_hover_text("Zonen für den Standort oder eigene Werte mit Quelle")
                        .clicked();
                }
                ScrollArea::vertical()
                    .id_salt(feld.name())
                    .max_height(hoehe)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        ziel = einzelheiten::zeigen(ui, dienst, feld, revision);
                        if feld == Feld::Fach(Fach::Kosten) {
                            ui.add_space(4.);
                            fortschreibung = ui
                                .button(txt("Kosten vergleichen …").color(TEAL))
                                .on_hover_text("Stände festhalten, Budget eintragen und sehen, was teurer geworden ist")
                                .clicked();
                        }
                    });
            });
        if fortschreibung {
            self.fortschreibung_oeffnen();
        }
        if !offen {
            self.mitrechnung.offen = None;
        }
        if standort {
            self.standortlasten_oeffnen();
        }
        if let Some((geschoss, id)) = ziel {
            if feld == Feld::Fach(Fach::Tragwerk) && self.book.level(id) == geschoss {
                let key = crate::tragangaben::wand(&self.book, id);
                if crate::tragangaben::bauteile(&self.doc, &self.book).iter().any(|t| t.key == key) {
                    if let Err(e) = self.tragangabe_zeigen(&key) {
                        self.note(e, true);
                    } else {
                        self.mitrechnung.offen = None;
                        self.fit = true;
                        self.rahmen.cae.rollen = true;
                        self.rahmen.cae.daten = Some(true);
                    }
                    return;
                }
            }
            self.meldung_zeigen(geschoss, id);
        }
    }
    /// Führt von einer Meldung zum Bauteil im Grundriss.
    pub(crate) fn meldung_zeigen(&mut self, geschoss: usize, id: u32) {
        // Zuerst prüfen: Der Wechsel in den Grundriss beendet sonst die Arbeit.
        if self.group_active() || self.bau.inputs.is_some() || self.proposal.is_some() || self.job.is_some() {
            self.note("Vor dem Sprung zum Bauteil die aktuelle Bearbeitung abschließen.", false);
            return;
        }
        self.run_entry_action(Action::Plan);
        self.run_entry_action(Action::Focus(geschoss, id));
    }
}

/// Zahl der sichtbaren Felder samt Hinweisen und ihre Breite.
fn aufteilen(platz: f32) -> (usize, f32) {
    let alle = FELDER.len();
    let frei = platz - KNOPF;
    if frei >= MINDEST * alle as f32 {
        return (alle, frei / alle as f32);
    }
    let frei = frei - MEHR;
    let n = ((frei / MINDEST) as usize).clamp(1, alle - 1);
    (n, (frei / n as f32).max(60.))
}
/// Menü mit den Feldern, für die der Platz nicht reicht.
fn weitere(ui: &mut Ui, groesse: Vec2, felder: &[Feld], offen: &mut Option<Feld>) -> Rect {
    let feld = ui.allocate_exact_size(groesse, Sense::hover()).0;
    let mut u = ui.new_child(
        UiBuilder::new().max_rect(feld).layout(Layout::left_to_right(Align::Center)),
    );
    u.menu_button(txt(format!("+{}", felder.len())), |ui| {
        for f in felder {
            if ui.selectable_label(*offen == Some(*f), f.name()).clicked() {
                *offen = Some(*f);
                ui.close_menu();
            }
        }
    })
    .response
    .on_hover_text("Weitere Kennzahlen");
    feld
}
/// Eine Zeile, die am Feldrand mit „…“ endet.
fn zeile(ui: &Ui, breite: f32, teile: &[(&str, FontId, Color32)]) -> std::sync::Arc<Galley> {
    let mut job = LayoutJob::default();
    for (t, font, farbe) in teile {
        job.append(t, 0., TextFormat::simple(font.clone(), *farbe));
    }
    job.wrap = text::TextWrapping::truncate_at_width(breite);
    ui.fonts(|f| f.layout_job(job))
}
fn zeichnen(ui: &mut Ui, groesse: Vec2, feld: Feld, t: &Feldtext, aktiv: bool, flach: bool) -> Response {
    let (r, antwort) = ui.allocate_exact_size(groesse, Sense::click());
    let (klein, gross) = if flach { (10.5, 12.5) } else { (11.5, 14.) };
    let flaeche = r.shrink2(vec2(2., 2.));
    let p = ui.painter();
    if aktiv || antwort.hovered() {
        p.rect_filled(flaeche, 9, if aktiv { SOFT } else { PAPER });
    }
    if antwort.has_focus() {
        p.rect_stroke(flaeche, 9, Stroke::new(2f32, FOKUS), StrokeKind::Inside);
    }
    let gilt = t.lage == Lage::Aktuell;
    let zusatz = if t.zusatz.is_empty() { String::new() } else { format!(" · {}", t.zusatz) };
    let farbe = match (feld, t.warnt) {
        (_, false) => SUB,
        (Feld::Hinweise, true) => RED,
        (_, true) => WARNUNG,
    };
    let breite = groesse.x - 16.;
    let oben = zeile(ui, breite, &[(feld.name(), sem(klein), SUB), (&zusatz, FontId::proportional(klein), farbe)]);
    let wertfarbe = match t.lage {
        Lage::Aktuell if feld == Feld::Hinweise && t.warnt => RED,
        Lage::Aktuell => INK,
        Lage::Fehler => RED,
        Lage::Veraltet | Lage::Wartet => SUB,
    };
    let delta = t.aenderung.as_ref().map(|a| format!(" · {a}")).unwrap_or_default();
    // Ein überholter Wert ist nicht nur grau, er steht auch in leichter Schrift.
    let schrift = if gilt { sem(gross) } else { FontId::proportional(gross) };
    let unten = zeile(ui, breite, &[(&t.wert, schrift, wertfarbe), (&delta, FontId::proportional(klein + 1.), TEAL)]);
    let y = r.center().y - (oben.size().y + unten.size().y) * 0.5;
    let p = ui.painter();
    let hoehe = oben.size().y;
    p.galley(pos2(r.left() + 8., y), oben, SUB);
    p.galley(pos2(r.left() + 8., y + hoehe), unten, INK);
    antwort.widget_info(|| {
        WidgetInfo::labeled(WidgetType::Button, true, format!("{}{zusatz}: {}{delta}", feld.name(), t.wert))
    });
    antwort.on_hover_cursor(CursorIcon::PointingHand)
}
/// Volle Angabe zum Feld. In schmalen Fenstern steht hier, was dort fehlt.
fn hilfe(ui: &mut Ui, d: &Dienst, feld: Feld, revision: [u64; 2]) {
    ui.set_max_width(320.);
    let t = match feld {
        Feld::Fach(f) => {
            ui.label(bold(anzeige::frage(f), 13.));
            anzeige::feldtext(d, f, revision, false)
        }
        Feld::Hinweise => {
            ui.label(bold("Was sollte ich mir ansehen?", 13.));
            anzeige::hinweisfeld(d, revision)
        }
    };
    let zusatz = if t.zusatz.is_empty() { String::new() } else { format!(" · {}", t.zusatz) };
    ui.label(txt(format!("{}{zusatz}", t.wert)));
    if let (Feld::Fach(f), Some(a)) = (feld, &t.aenderung) {
        if let Some(v) = d.vorher(f) {
            ui.label(txt(format!("{a} {}", anzeige::bezug(v))));
        }
    }
    ui.label(txt("Ein Klick zeigt die Einzelheiten."));
}
