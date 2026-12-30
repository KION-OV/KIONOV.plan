//! Arbeitsbereiche in der Fläche zwischen Navigation, Kopf- und Statuszeile.
//! Umfangreiche Aufgaben liegen hier statt in einem Dialog über dem Plan.
//! Navigation und Suche bleiben dabei erreichbar.
use crate::{app::*, einstieg::Action};
use eframe::egui::*;

const RAND: Vec2 = vec2(22., 14.);

#[derive(Clone, Copy, PartialEq)]
struct Anzeige {
    id: Id,
    pass: u64,
}
fn feld_id() -> Id {
    Id::new("arbeitsbereich.feld")
}
fn anzeige_id() -> Id {
    Id::new("arbeitsbereich.anzeige")
}
fn ende_id() -> Id {
    Id::new("arbeitsbereich.ende")
}

/// Die Navigation legt die freie Fläche in jedem Bild neu fest.
pub(crate) fn festlegen(c: &Context, r: Rect) {
    c.data_mut(|d| d.insert_temp(feld_id(), r));
}
pub(crate) fn feld(c: &Context) -> Rect {
    c.data(|d| d.get_temp(feld_id()))
        .unwrap_or_else(|| c.screen_rect())
}
/// Nutzbare Breite. Unterhalb von `min` scrollt der Bereich lokal.
pub(crate) fn breite(c: &Context, min: f32) -> f32 {
    (feld(c).width() - 2. * RAND.x).min(1560.).max(min)
}
/// Für parallele Ansichten ohne die Breitenbegrenzung eines Formulars.
pub(crate) fn arbeitsbreite(c:&Context, min:f32)->f32 {
    (feld(c).width()-2.*RAND.x).max(min)
}
/// Gesamte Innenfläche für Bereiche, die Kopf und Fuß selbst einteilen.
pub(crate) fn innen(c: &Context, id: Id, min: Vec2) -> Vec2 {
    vec2(breite(c, min.x), hoehe(c, id, 0., min.y))
}
/// Nutzbare Höhe abzüglich Kopf- und Fußzeilen des Bereichs. Deren Höhe
/// misst `show` im vorherigen Bild. `rest` gilt nur für das erste Bild.
pub(crate) fn hoehe(c: &Context, id: Id, rest: f32, min: f32) -> f32 {
    c.data_mut(|d| d.insert_temp(id.with("grund"), rest));
    let rest = c
        .data(|d| d.get_temp::<f32>(id.with("rest")))
        .unwrap_or(rest);
    let h = (feld(c).height() - 2. * RAND.y - rest).max(min);
    c.data_mut(|d| d.insert_temp(id.with("hoehe"), h));
    h
}
/// Titelschrift nach KIONOV-Standard, im schmalen Feld eine Stufe kleiner.
pub(crate) fn titel(c: &Context, text: impl Into<String>) -> RichText {
    let size = if feld(c).width() < 1000. { 20. } else { 28. };
    RichText::new(text)
        .font(FontId::new(size, FontFamily::Name("Brand".into())))
        .color(INK)
}

pub(crate) struct Antwort<T> {
    pub inner: T,
    ende: bool,
}
impl<T> Antwort<T> {
    pub(crate) fn should_close(&self) -> bool {
        self.ende
    }
}

pub(crate) fn show<T>(c: &Context, id: Id, add: impl FnOnce(&mut Ui) -> T) -> Antwort<T> {
    let r = feld(c);
    let pass = c.cumulative_pass_nr();
    // Esc gilt dem obersten vorübergehenden Element. Auswahllisten,
    // kurze Dialoge und ein darüberliegender Bereich haben Vorrang.
    let oben = c
        .data(|d| d.get_temp::<Anzeige>(anzeige_id()))
        .is_none_or(|a| a.id == id || a.pass + 1 < pass);
    let verdeckt = c.memory(|m| m.any_popup_open() || m.top_modal_layer().is_some());
    let mut groesse = Vec2::ZERO;
    let inner = Area::new(id)
        .order(Order::Middle)
        .fixed_pos(r.min)
        .default_size(r.size())
        .constrain(false)
        .movable(false)
        .fade_in(false)
        .show(c, |ui| {
            ui.set_clip_rect(r);
            ui.painter().rect_filled(r, 0, WHITE);
            let mut child = ui.new_child(UiBuilder::new().max_rect(r.shrink2(RAND)));
            child.set_clip_rect(r);
            let out = ScrollArea::both()
                .id_salt(("bereich", id))
                .auto_shrink([false, false])
                .show(&mut child, add);
            groesse = out.content_size;
            ui.advance_cursor_after_rect(r);
            out.inner
        })
        .inner;
    // Manche Bereiche bestimmen ihre Höhe erst beim Zeichnen. Deshalb gilt
    // der Wert aus diesem Bild, sonst schwankt die Aufteilung.
    if let Some(h) = c.data(|d| d.get_temp::<f32>(id.with("hoehe"))) {
        // Ein überlanger Seitenteil scrollt. Er darf die Hauptfläche nicht
        // Bild für Bild weiter verkleinern.
        let grund: f32 = c.data(|d| d.get_temp(id.with("grund"))).unwrap_or(240.);
        // In niedrigen Fenstern zählt zuerst, dass die Fußzeile sichtbar bleibt.
        let faktor = if r.height() < 640. { 1.9 } else { 1.3 };
        let neu = (groesse.y - h).clamp(0., grund * faktor + 40.);
        let alt = c.data(|d| d.get_temp::<f32>(id.with("rest")));
        if alt.is_none_or(|v| (v - neu).abs() > 0.5) {
            c.data_mut(|d| d.insert_temp(id.with("rest"), neu));
            c.request_repaint();
        }
    }
    c.data_mut(|d| d.insert_temp(anzeige_id(), Anzeige { id, pass }));
    let wechsel = c.data(|d| d.get_temp::<u64>(ende_id())) == Some(pass);
    let esc = oben && !verdeckt && c.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
    Antwort {
        inner,
        ende: wechsel || esc,
    }
}
/// Der im aktuellen Bild gezeichnete Bereich.
fn gezeigt(c: &Context) -> Option<Id> {
    let pass = c.cumulative_pass_nr();
    c.data(|d| d.get_temp::<Anzeige>(anzeige_id()))
        .filter(|a| a.pass == pass)
        .map(|a| a.id)
}
/// Im aktuellen oder im vorherigen Bild sichtbar.
pub(crate) fn offen(c: &Context) -> bool {
    let pass = c.cumulative_pass_nr();
    c.data(|d| d.get_temp::<Anzeige>(anzeige_id()))
        .is_some_and(|a| a.pass + 1 >= pass)
}

/// Ein Zielwechsel schließt zuerst den offenen Bereich über dessen eigenen
/// Rückweg. Ungesicherte Eingaben halten den Bereich offen.
pub(crate) struct Wechsel {
    action: Action,
    stufe: u8,
    zuletzt: Option<Id>,
    runden: u8,
}
impl Plan {
    pub(crate) fn gehe_zu(&mut self, c: &Context, action: Action) {
        // Beide Ansichten teilen denselben Editor. Bei einem internen Wechsel
        // würde ein Schließen die im Projektbaum gewählte Zone verlieren.
        if action == Action::Bauphysik
            && self.analysis.open
            && self.workspace.wechsel.is_none()
            && c.data(|d| d.get_temp::<Anzeige>(anzeige_id()))
                .is_some_and(|a| a.id == Id::new("lokale_studien") && a.pass + 1 >= c.cumulative_pass_nr())
        {
            self.open_bauphysik();
            return;
        }
        if !offen(c) {
            self.run_entry_action(action);
            return;
        }
        self.workspace.wechsel = Some(Wechsel {
            action,
            stufe: 0,
            zuletzt: None,
            runden: 0,
        });
        c.request_repaint();
    }
    pub(crate) fn wechsel_beginnen(&mut self, c: &Context) {
        let Some(w) = self.workspace.wechsel.as_mut() else {
            return;
        };
        if w.stufe == 0 {
            w.stufe = 1;
            let pass = c.cumulative_pass_nr();
            c.data_mut(|d| d.insert_temp(ende_id(), pass));
        }
    }
    pub(crate) fn wechsel_beenden(&mut self, c: &Context) {
        let Some(mut w) = self.workspace.wechsel.take() else {
            return;
        };
        c.request_repaint();
        match w.stufe {
            0 => {}
            1 => {
                w.zuletzt = gezeigt(c);
                w.stufe = 2;
            }
            _ => match gezeigt(c) {
                None => {
                    self.run_entry_action(w.action);
                    return;
                }
                // Ein Unterbereich kehrt zu seinem Ausgangspunkt zurück.
                // Auch dieser wird auf demselben Weg verlassen.
                id if id != w.zuletzt && w.runden < 4 => {
                    w.runden += 1;
                    w.stufe = 0;
                }
                _ => {
                    self.note(
                        "Zuerst die offenen Eingaben übernehmen oder verwerfen.",
                        false,
                    );
                    return;
                }
            },
        }
        self.workspace.wechsel = Some(w);
    }
}
