//! Textwerkzeug auf der Zeichenfläche: setzen, inline bearbeiten, wählen,
//! verschieben. Die Zeichenfläche ruft [`Plan::text_eingabe`] vor der eigenen
//! Klickauswertung und [`Plan::texte_zeichnen`] nach den Bauteilen auf.
use super::{aufloesen, lage, text_bei, Auftrag, Bezug, Stil, Text};
use crate::app::{Plan, Tool, INK, TEAL, WHITE};
use crate::kern::Pt;
use eframe::egui::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Modus {
    /// Klick setzt einen freien Text.
    #[default]
    Text,
    /// Erst Zielpunkt, dann Textposition.
    Hinweis,
    /// Erst Bauteil oder Raum, dann Lage der Beschriftung.
    Etikett,
}
impl Modus {
    pub(crate) const ALLE: [Self; 3] = [Self::Text, Self::Hinweis, Self::Etikett];
    pub(crate) fn titel(self) -> &'static str {
        match self {
            Self::Text => "Text",
            Self::Hinweis => "Hinweis",
            Self::Etikett => "Beschriftung",
        }
    }
    pub(crate) fn hinweis(self) -> &'static str {
        match self {
            Self::Text => "Klick setzt den Text. Enter bestätigt, Umschalt+Enter neue Zeile, Esc verwirft.",
            Self::Hinweis => "Zielpunkt klicken, dann die Textposition.",
            Self::Etikett => "Wand, Tür, Fenster oder Raum klicken, dann die Lage der Beschriftung.",
        }
    }
}

/// Inline-Bearbeitung eines neuen oder bestehenden Texts.
#[derive(Clone, Debug)]
pub(crate) struct Editor {
    /// `None` für einen neuen Text.
    pub(crate) id: Option<u32>,
    pub(crate) text: Text,
    pub(crate) fokus: bool,
}

/// Verschieben eines Texts mit der Maus.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Zug {
    pub(crate) id: u32,
    start: Pt,
    pub(crate) um: Pt,
}

#[derive(Default)]
pub(crate) struct Werkzeug {
    pub(crate) aktiv: bool,
    pub(crate) modus: Modus,
    pub(crate) stil: Stil,
    /// Beschriftungen erhalten eine Hinweislinie zum Bauteil.
    pub(crate) linie: bool,
    /// Erster Klick beim Hinweistext.
    pub(crate) ziel: Option<Pt>,
    /// Gewähltes Bauteil mit Anker und Klickpunkt beim Beschriften.
    pub(crate) etikett: Option<(Bezug, Pt, Pt)>,
    pub(crate) editor: Option<Editor>,
    pub(crate) gewaehlt: Option<u32>,
    pub(crate) zug: Option<Zug>,
    /// Drehung während des Ziehens in der Infoleiste.
    pub(crate) drehen: Option<f64>,
    linie_gesetzt: bool,
    /// PLN-07: Beschriftungen des letzten Bilds je Ansicht.
    pub(crate) blicke: Vec<super::bildschirm::Blick>,
    pub(crate) schildzug: Option<super::versetzen::Schildzug>,
}
impl Werkzeug {
    fn offen_lassen(&mut self) {
        self.ziel = None;
        self.etikett = None;
    }
    pub(crate) fn mit_linie(&self) -> bool {
        self.linie || !self.linie_gesetzt
    }
    pub(crate) fn linie_setzen(&mut self, an: bool) {
        self.linie = an;
        self.linie_gesetzt = true;
    }
}

const EDITOR: &str = "cad14-textfeld";

impl Plan {
    /// Das Textwerkzeug nutzt wie Decke, Dach, Stütze und Treppe intern das
    /// Verschiebewerkzeug. `Plan::tool` beendet es bei jedem Wechsel.
    pub(crate) fn text_aktiv(&self) -> bool {
        self.text.aktiv && self.tool == Tool::Pan
    }

    /// Palette „Text“ oder Taste X.
    pub(crate) fn text_starten(&mut self) {
        self.text_bestaetigen();
        self.tool(Tool::Pan);
        self.text.aktiv = true;
        self.text.offen_lassen();
        self.text.gewaehlt = None;
        self.note(format!("{} · {}", self.text.modus.titel(), self.text.modus.hinweis()), false);
    }

    pub(crate) fn text_modus(&mut self, m: Modus) {
        self.text.modus = m;
        self.text.offen_lassen();
        if !self.text_aktiv() {
            self.text_starten();
        } else {
            self.note(format!("{} · {}", m.titel(), m.hinweis()), false);
        }
    }

    /// Öffnet den Inline-Editor für einen bestehenden Text.
    pub(crate) fn text_bearbeiten(&mut self, id: u32) {
        let Some(t) = self.book.texte.get(id).cloned() else {
            return;
        };
        if t.bezug.is_some() {
            self.note("Die Beschriftung folgt dem Bauteil. Größe, Lage und Rahmen lassen sich ändern.", false);
            return;
        }
        self.text_bestaetigen();
        self.select(None);
        self.text.gewaehlt = Some(id);
        self.text.editor = Some(Editor { id: Some(id), text: t, fokus: false });
    }

    fn text_neu(&mut self, pos: Pt, hinweis: Option<Pt>) {
        let mut t = Text::neu(self.book.index(), pos, "", self.text.stil);
        t.hinweis = hinweis;
        self.text.editor = Some(Editor { id: None, text: t, fokus: false });
    }

    /// Übernimmt den Inhalt des Editors als Fachoperation.
    pub(crate) fn text_bestaetigen(&mut self) {
        let Some(e) = self.text.editor.take() else {
            return;
        };
        let leer = e.text.inhalt.trim().is_empty();
        let auftrag = match e.id {
            None if leer => return,
            None => Auftrag::Setzen { text: e.text },
            Some(id) if leer => Auftrag::Loeschen { id },
            Some(id) if self.book.texte.get(id) == Some(&e.text) => return,
            Some(id) => Auftrag::Aendern { id, text: e.text },
        };
        let loeschen = matches!(auftrag, Auftrag::Loeschen { .. });
        match auftrag.ausfuehren(self) {
            Ok(id) if !loeschen && !self.text_aktiv() => self.text.gewaehlt = Some(id),
            Ok(_) => {
                if loeschen {
                    self.text.gewaehlt = None
                }
            }
            Err(e) => self.note(e, true),
        }
    }

    pub(crate) fn text_verwerfen(&mut self) {
        self.text.editor = None;
    }

    /// Klicks und Tasten für Texte. Liefert `true`, wenn die Eingabe
    /// übernommen wurde.
    pub(crate) fn text_eingabe(&mut self, ui: &Ui, resp: &Response, raw: Pt, q: Pt, hit: Option<u32>, o: Pos2) -> bool {
        let ix = self.book.index();
        if self.text.aktiv && !self.text_aktiv() {
            self.text.aktiv = false;
            self.text.offen_lassen();
        }
        if self
            .text
            .gewaehlt
            .is_some_and(|id| self.book.texte.get(id).is_none_or(|t| t.ebene != ix))
        {
            self.text.gewaehlt = None;
        }
        if self.text.editor.as_ref().is_some_and(|e| e.text.ebene != ix) {
            self.text.editor = None;
        }
        if self.text.editor.is_some() {
            self.text_editor(ui.ctx(), o);
            let bereit = self.text.editor.as_ref().is_some_and(|e| e.fokus);
            if bereit && (resp.clicked() || resp.secondary_clicked()) {
                // Ein Klick neben den Editor bestätigt, wie in CAD-Programmen.
                // Das Loslassen des öffnenden Doppelklicks zählt nicht.
                self.text_bestaetigen();
                return true;
            }
            if self.text.editor.is_some() {
                return true;
            }
        }
        let tol = 3. / self.scale.max(1e-6) as f64;
        let ueber = resp
            .hovered()
            .then(|| text_bei(self.current(), &self.book, ix, raw, tol))
            .flatten();
        let tastatur = !ui.ctx().wants_keyboard_input();
        if self.text_aktiv() {
            if tastatur && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
                if self.text.ziel.is_some() || self.text.etikett.is_some() {
                    self.text.offen_lassen();
                } else {
                    self.text.aktiv = false;
                    self.tool(Tool::Select);
                }
                return true;
            }
            if resp.clicked() {
                // Das Feld erscheint ab dem nächsten Bild. Im selben Bild
                // zählt das Loslassen der Maus sonst als Klick daneben.
                self.text_klick(raw, q, hit, ueber);
            }
            return true;
        }
        if self.tool != Tool::Select {
            return false;
        }
        if let Some(mut z) = self.text.zug {
            if resp.dragged_by(PointerButton::Primary) {
                z.um = q - z.start;
                self.text.zug = Some(z);
            }
            if resp.drag_stopped_by(PointerButton::Primary) || !ui.input(|i| i.pointer.primary_down()) {
                self.text.zug = None;
                if z.um.dist(Pt::default()) > 1e-6 {
                    if let Err(e) = (Auftrag::Verschieben { id: z.id, um: z.um }).ausfuehren(self) {
                        self.note(e, true);
                    }
                }
            }
            return true;
        }
        if resp.drag_started_by(PointerButton::Primary) {
            let start = ui
                .input(|i| i.pointer.press_origin())
                .map_or(raw, |s| Pt::new(((s.x - o.x) / self.scale) as f64, ((s.y - o.y) / self.scale) as f64));
            if let Some(id) = text_bei(self.current(), &self.book, ix, start, tol) {
                self.select(None);
                self.text.gewaehlt = Some(id);
                // Mit Fang am Raster: Versatz zwischen gefangenem Start und Ziel.
                let s = if q.dist(raw) < tol * 4. { start + (q - raw) } else { start };
                self.text.zug = Some(Zug { id, start: s, um: Pt::default() });
                return true;
            }
        }
        if resp.double_clicked() {
            if let Some(id) = ueber {
                self.text_bearbeiten(id);
                return true;
            }
        }
        if resp.clicked() && !ui.input(|i| i.modifiers.shift) {
            if let Some(id) = ueber {
                self.select(None);
                self.text.gewaehlt = Some(id);
                return true;
            }
            self.text.gewaehlt = None;
        }
        if resp.secondary_clicked() {
            if let Some(id) = ueber {
                self.select(None);
                self.text.gewaehlt = Some(id);
                self.kontext_setzen(crate::kontext::Ziel::Text(id), raw, false);
                return true;
            }
        }
        if let Some(id) = self.text.gewaehlt.filter(|_| self.sel.is_none() && tastatur) {
            if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Delete)) {
                if let Err(e) = (Auftrag::Loeschen { id }).ausfuehren(self) {
                    self.note(e, true);
                }
                self.text.gewaehlt = None;
                return true;
            }
            if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter)) {
                self.text_bearbeiten(id);
                return true;
            }
            if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
                self.text.gewaehlt = None;
                return true;
            }
        }
        false
    }

    /// Im Auswahlwerkzeug hat ein Text Vorrang vor der Rahmenauswahl,
    /// solange die Maustaste auf ihm gedrückt wurde oder er bearbeitet wird.
    pub(crate) fn text_vorrang(&self, ui: &Ui, o: Pos2) -> bool {
        if self.text.zug.is_some() || self.text.editor.is_some() {
            return true;
        }
        let (unten, start, shift) =
            ui.input(|i| (i.pointer.primary_down(), i.pointer.press_origin(), i.modifiers.shift));
        let (Some(s), true, false) = (start, unten, shift) else {
            return false;
        };
        let p = Pt::new(((s.x - o.x) / self.scale) as f64, ((s.y - o.y) / self.scale) as f64);
        let tol = 3. / self.scale.max(1e-6) as f64;
        text_bei(self.current(), &self.book, self.book.index(), p, tol).is_some()
    }

    fn text_klick(&mut self, raw: Pt, q: Pt, hit: Option<u32>, ueber: Option<u32>) {
        let ix = self.book.index();
        match self.text.modus {
            super::bedienung::Modus::Text => {
                // Klick auf einen bestehenden freien Text bearbeitet ihn.
                match ueber.filter(|id| self.book.texte.get(*id).is_some_and(|t| t.bezug.is_none())) {
                    Some(id) => self.text_bearbeiten(id),
                    None => self.text_neu(q, None),
                }
            }
            Modus::Hinweis => match self.text.ziel.take() {
                Some(z) => self.text_neu(q, Some(z)),
                None => {
                    self.text.ziel = Some(q);
                    self.note("Hinweis · Jetzt die Textposition klicken.", false);
                }
            },
            Modus::Etikett => match self.text.etikett.take() {
                Some((bezug, anker, klick)) => {
                    let mut t = Text::neu(ix, q - anker, "", self.text.stil);
                    t.bezug = Some(bezug);
                    t.hinweis = self.text.mit_linie().then_some(klick - anker);
                    t.inhalt = aufloesen(&self.doc, &self.book, ix, bezug).map(|v| v.1).unwrap_or_default();
                    if let Err(e) = (Auftrag::Setzen { text: t }).ausfuehren(self) {
                        self.note(e, true);
                    }
                }
                None => {
                    let bezug = match hit {
                        Some(id) => Bezug::Bauteil { id },
                        None => Bezug::Raum { punkt: raw },
                    };
                    match aufloesen(&self.doc, &self.book, ix, bezug) {
                        Some((anker, inhalt)) => {
                            self.text.etikett = Some((bezug, anker, raw));
                            self.note(
                                format!("Beschriftung „{}“ · Jetzt die Lage klicken.", inhalt.replace('\n', " · ")),
                                false,
                            );
                        }
                        None => self.note("Hier liegt kein Bauteil und kein Raum.", true),
                    }
                }
            },
        }
    }

    /// Inline-Editor an der Textposition. Enter oder Strg+Enter bestätigt,
    /// Umschalt+Enter beginnt eine neue Zeile, Esc verwirft.
    fn text_editor(&mut self, ctx: &Context, o: Pos2) {
        let feld = Id::new(EDITOR);
        let fremd = ctx.memory(|m| m.focused().is_some_and(|f| f != feld));
        let (ok, weg) = if fremd {
            (false, false)
        } else {
            ctx.input_mut(|i| {
                let (mut ok, mut weg) = (false, false);
                i.events.retain(|e| match e {
                    Event::Key { key: Key::Enter, pressed, modifiers, .. } if !modifiers.shift => {
                        ok |= *pressed;
                        false
                    }
                    Event::Key { key: Key::Escape, pressed, .. } => {
                        weg |= *pressed;
                        false
                    }
                    _ => true,
                });
                (ok, weg)
            })
        };
        if weg {
            self.text_verwerfen();
            return;
        }
        if ok {
            self.text_bestaetigen();
            return;
        }
        let m = self.book.meta.scale;
        let scale = self.scale;
        let Some(e) = self.text.editor.as_mut() else {
            return;
        };
        let l = lage(&self.doc, &self.book, &e.text);
        let px = ((e.text.groesse * super::mm_zu_m(m)) as f32 * scale).clamp(12., 48.);
        let an = pos2(o.x + (l.pos.x as f32) * scale, o.y + (l.pos.y as f32) * scale);
        let pivot = match e.text.ausrichtung {
            super::Ausrichtung::Links => Align2::LEFT_CENTER,
            super::Ausrichtung::Mitte => Align2::CENTER_CENTER,
            super::Ausrichtung::Rechts => Align2::RIGHT_CENTER,
        };
        let zeilen = e.text.inhalt.split('\n').count().max(1);
        let breit = e
            .text
            .inhalt
            .split('\n')
            .map(|z| z.chars().count())
            .max()
            .unwrap_or(0)
            .max(6) as f32
            * px
            * 0.62
            + 8.;
        let fokus = e.fokus;
        let mut hat_fokus = false;
        Area::new(Id::new("cad14-texteditor"))
            .order(Order::Foreground)
            .fixed_pos(an)
            .pivot(pivot)
            .show(ctx, |ui| {
                Frame::new()
                    .fill(WHITE)
                    .stroke(Stroke::new(1.5f32, TEAL))
                    .corner_radius(3)
                    .inner_margin(Margin::symmetric(4, 2))
                    .show(ui, |ui| {
                        let r = ui.add(
                            TextEdit::multiline(&mut e.text.inhalt)
                                .id(feld)
                                .font(FontId::proportional(px))
                                .text_color(INK)
                                .frame(false)
                                .desired_rows(zeilen)
                                .desired_width(breit.min(900.))
                                .hint_text("Text")
                                .return_key(KeyboardShortcut::new(Modifiers::SHIFT, Key::Enter)),
                        );
                        // Bis das Feld den Fokus hält, erneut anfordern.
                        if !fokus && !r.has_focus() {
                            r.request_focus();
                            // Schreibmarke ans Textende, wie beim Weiterschreiben.
                            if let Some(mut s) = text_edit::TextEditState::load(ui.ctx(), feld) {
                                let n = e.text.inhalt.chars().count();
                                s.cursor.set_char_range(Some(text::CCursorRange::one(text::CCursor::new(n))));
                                s.store(ui.ctx(), feld);
                            }
                        }
                        hat_fokus = r.has_focus();
                    });
            });
        if hat_fokus {
            e.fokus = true;
        }
    }
}
