//! Fenster „Listen und Raumbuch“. Ein Klick auf eine Zeile zeigt das Bauteil
//! im Grundriss, eine Auswahl im Grundriss markiert ihre Zeile.
use super::auftrag::Auftrag;
use super::tabelle::{tabelle, zustand};
use super::{auswahl, bilanz, fachauftrag, Art, Bezug, Blattliste, Sicht, Spalte, Zeile};
use crate::app::{bold, txt, Plan, Tool, EDGE, INK, SOFT, SUB, TEAL, WARNUNG};
use crate::ausgabe::Meta;
use crate::detail::Book;
use crate::kern::{Doc, Pt};
use crate::mitrechnung::{mengenliste, Abbruch};
use eframe::egui::*;
use std::collections::BTreeMap;
use std::sync::Arc;

const BREITE: f32 = 560.;
const HOCH: f32 = 24.;

type Marke = (String, String, bool);

#[derive(Default)]
pub(crate) struct Werkzeug {
    pub fenster: bool,
    art: Art,
    sicht: Sicht,
    geschoss: Option<usize>,
    filter: String,
    wahl: Option<Marke>,
    /// Zuletzt im Grundriss gewähltes Objekt.
    gesehen: Option<u32>,
    /// Zur gewählten Zeile rollen.
    rollen: bool,
    revision: Option<[u64; 2]>,
    stand: BTreeMap<Art, Arc<Vec<Zeile>>>,
    speicher: mengenliste::Speicher,
}
impl Werkzeug {
    /// Zeilen zum aktuellen Modell. Gerechnet wird nur nach einer Änderung und
    /// nur für den offenen Reiter.
    fn zeilen(&mut self, doc: &Doc, book: &Book, revision: [u64; 2], halten: bool) -> Arc<Vec<Zeile>> {
        // Beim Ziehen mit der Maus gilt der letzte Stand weiter.
        if self.revision != Some(revision) && !(halten && self.stand.contains_key(&self.art)) {
            self.revision = Some(revision);
            self.stand.clear();
        }
        if let Some(z) = self.stand.get(&self.art) {
            return z.clone();
        }
        let neu = if self.art == Art::Bauteil {
            let posten = self.speicher.liste(doc, book, &Abbruch::default()).unwrap_or_default();
            let mut z = super::bauteil::aus(doc, book, posten);
            super::ordnen(&mut z, Art::Bauteil);
            z
        } else {
            super::zeilen(doc, book, self.art)
        };
        let neu = Arc::new(neu);
        self.stand.insert(self.art, neu.clone());
        neu
    }
    pub(crate) fn gewaehlt(&self) -> Option<&Zeile> {
        let marke = self.wahl.as_ref()?;
        self.stand.get(&self.art)?.iter().find(|z| z.marke() == *marke)
    }
    /// Reiter, Sicht und Zeile für die Prüfbilder.
    pub(crate) fn zeigen(&mut self, art: Art, sicht: Sicht) {
        (self.fenster, self.art, self.sicht, self.wahl) = (true, art, sicht, None);
    }
    pub(crate) fn markieren(&mut self, z: &Zeile) {
        (self.wahl, self.rollen) = (Some(z.marke()), true);
    }
}

enum Klick {
    Zeigen(Zeile),
    Auflegen(Auftrag, Blattliste),
    Datei,
    Raumbuch,
}

impl Plan {
    pub(crate) fn listen_oeffnen(&mut self) {
        self.tool(Tool::Select);
        self.leistungen.fenster = false; // PLN-09: gleicher Platz
        self.fortschreibung.fenster = false; // PLN-10
        self.listen.fenster = true;
    }
    /// Eintrag unter den Geschossen im Projektbrowser.
    pub(crate) fn listen_browser(&mut self, ui: &mut Ui, frei: bool) {
        ui.horizontal_wrapped(|ui| {
            ui.add_space(6.);
            if ui
                .add_enabled(frei, Button::new(txt("Listen und Raumbuch …")).frame(false))
                .on_hover_text("Räume, Türen, Fenster und Bauteile je Bauzustand")
                .clicked()
            {
                self.listen_oeffnen();
            }
        });
    }

    /// Zeigt das Bauteil einer Zeile im Grundriss seines Geschosses.
    pub(crate) fn listen_zeigen(&mut self, z: &Zeile) {
        if self.proposal.is_some() || self.job.is_some() {
            self.note("Bitte zuerst den offenen Vorschlag abschließen.", true);
            return;
        }
        let Some(ix) = z.geschoss else {
            self.note("Dieses Geschoss gibt es nur noch im festgehaltenen Bestand.", false);
            return;
        };
        self.tool(Tool::Select);
        if self.book.house.is_some() && !self.switch_floor(ix) {
            return;
        }
        self.perspective = false;
        self.select(z.objekt);
        self.listen.gesehen = z.objekt;
        self.fit = true;
        if z.objekt.is_none() && z.bezug == Bezug::Keiner {
            self.note("Dieses Bauteil hat keinen eigenen Umriss im Grundriss. Sein Geschoss ist geöffnet.", false);
        }
    }

    /// Umriss der gewählten Zeile, auch wenn das Bauteil nur im Bestand stand.
    pub(crate) fn listen_zeichnen(&self, p: &Painter, o: Pos2, scale: f32) {
        if !self.listen.fenster {
            return;
        }
        let Some(z) = self.listen.gewaehlt().filter(|z| z.geschoss == Some(self.book.index())) else { return };
        let map = |q: Pt| o + vec2(q.x as f32, q.y as f32) * scale;
        match &z.bezug {
            Bezug::Strecke(a, b) => {
                p.line_segment([map(*a), map(*b)], Stroke::new(5f32, TEAL));
            }
            Bezug::Flaeche(k) => {
                p.add(Shape::closed_line(k.iter().map(|q| map(*q)).collect(), Stroke::new(3f32, TEAL)));
            }
            Bezug::Keiner => {}
        }
    }

    pub(crate) fn listen_fenster(&mut self, c: &Context) {
        if !self.listen.fenster {
            return;
        }
        let revision = self.modellrevision();
        let halten = c.input(|i| i.pointer.any_down());
        let mut w = std::mem::take(&mut self.listen);
        let frei = self.proposal.is_none() && self.job.is_none();
        let bestand = !self.book.phases.is_empty();
        if !bestand {
            w.sicht = Sicht::Endstand;
        }
        if w.geschoss.is_some_and(|ix| ix >= super::grundlage::ebenen(&self.book)) {
            w.geschoss = None;
        }
        let zeilen = w.zeilen(&self.doc, &self.book, revision, halten);
        if self.sel != w.gesehen {
            w.gesehen = self.sel;
            let hier = Some(self.book.index());
            let zu = |z: &&Zeile| z.objekt.is_some() && z.objekt == self.sel && z.geschoss == hier;
            if let Some(z) = zeilen.iter().find(zu) {
                w.wahl = Some(z.marke());
                w.rollen = true;
            }
        }
        let mut m = self.book.meta.clone();
        m.lang = 0;
        let (mut offen, mut klick) = (true, None);
        Window::new("Listen und Raumbuch")
            .id(Id::new("listen-fenster"))
            .open(&mut offen)
            .anchor(Align2::RIGHT_TOP, vec2(-12., 96.))
            .default_width(BREITE)
            .resizable(false)
            .collapsible(false)
            .show(c, |ui| {
                ui.set_width(BREITE);
                inhalt(ui, &mut w, &zeilen, &self.book, &m, (bestand, frei, self.sheets.open), &mut klick);
            });
        w.fenster = offen;
        self.listen = w;
        match klick {
            Some(Klick::Zeigen(z)) => self.listen_zeigen(&z),
            Some(Klick::Auflegen(auftrag, l)) => match auftrag.ausfuehren(self) {
                Ok(_) => self.listenblatt_zeigen(l),
                Err(e) => self.note(e, true),
            },
            Some(Klick::Datei) => {
                if let Err(e) = self.listen_speichern(&zeilen) {
                    self.note(e, true);
                }
            }
            Some(Klick::Raumbuch) => self.open_rooms(),
            None => {}
        }
    }

    /// Gezeigte Liste mit allen Spalten als CSV in der Sprache des Projekts.
    fn listen_speichern(&mut self, zeilen: &[Zeile]) -> Result<(), String> {
        self.export_ready()?;
        let (m, w) = (&self.book.meta, &self.listen);
        let hier = auswahl(zeilen, w.sicht, w.geschoss);
        let daten = crate::mengen::csv(&tabelle(&hier, &self.book, m, w.art, w.sicht), m);
        let name = match w.art {
            Art::Raum => "Raumbuch",
            Art::Tuer => "Tueren",
            Art::Fenster => "Fenster",
            Art::Bauteil => "Bauteile",
        };
        let Some(p) = rfd::FileDialog::new()
            .add_filter("CSV", &["csv"])
            .set_file_name(format!("{}-{name}.csv", m.stem()))
            .save_file()
        else {
            return Ok(());
        };
        crate::dateien::publish(&p, daten.as_bytes(), |_| Ok(()))?;
        self.note(format!("Gespeichert   {}", p.display()), false);
        Ok(())
    }
}

fn inhalt(
    ui: &mut Ui,
    w: &mut Werkzeug,
    zeilen: &[Zeile],
    book: &Book,
    m: &Meta,
    (bestand, frei, planbuch): (bool, bool, bool),
    klick: &mut Option<Klick>,
) {
    ui.horizontal(|ui| {
        for art in Art::ALLE {
            if ui.selectable_label(w.art == art, txt(art.titel(m))).clicked() && w.art != art {
                (w.art, w.wahl) = (art, None);
            }
        }
    });
    ui.separator();
    ui.horizontal(|ui| {
        if bestand {
            for s in Sicht::ALLE {
                ui.selectable_value(&mut w.sicht, s, txt(s.titel(m)));
            }
        }
        ComboBox::from_id_salt("listen-geschoss")
            .width(110.)
            .selected_text(w.geschoss.map_or_else(|| "Alle Geschosse".into(), |ix| book.level_name(ix)))
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut w.geschoss, None, "Alle Geschosse");
                for ix in 0..super::grundlage::ebenen(book) {
                    ui.selectable_value(&mut w.geschoss, Some(ix), book.level_name(ix));
                }
            });
        ui.add(TextEdit::singleline(&mut w.filter).hint_text("Suchen …").desired_width(120.));
    });
    // Der gewählte Reiter ist erst im nächsten Bild gelesen.
    let zeilen: &[Zeile] = if zeilen.first().is_some_and(|z| z.art != w.art) { &[] } else { zeilen };
    if bestand && matches!(w.art, Art::Raum | Art::Tuer | Art::Fenster) {
        let b = fachauftrag::werte(&bilanz(zeilen, w.geschoss), false);
        let text: Vec<String> = b.iter().map(|(name, n)| format!("{name} {n}")).collect();
        ui.label(txt(text.join(" · ")));
    } else if !bestand {
        ui.label(txt("Rückbau und Neubau erscheinen, sobald unter „Bestand und Umbau“ ein Bestand festgehalten ist."));
    }
    let suche = w.filter.trim().to_lowercase();
    let spalten = Spalte::kurz(w.art);
    let passt = |z: &&Zeile| {
        suche.is_empty()
            || Spalte::alle(w.art).iter().any(|s| z.text(*s, book, m, m).to_lowercase().contains(&suche))
    };
    let hier: Vec<&Zeile> = auswahl(zeilen, w.sicht, w.geschoss).into_iter().filter(passt).collect();
    kopf(ui, spalten, m);
    let ziel = w.wahl.as_ref().and_then(|k| hier.iter().position(|z| z.marke() == *k));
    let mut flaeche = ScrollArea::vertical().id_salt("listen-zeilen").max_height(300.).auto_shrink([false, true]);
    if let Some(i) = ziel.filter(|_| std::mem::take(&mut w.rollen)) {
        flaeche = flaeche.vertical_scroll_offset((i as f32 * HOCH - 120.).max(0.));
    }
    ui.spacing_mut().item_spacing.y = 0.;
    flaeche.show_rows(ui, HOCH, hier.len(), |ui, bereich| {
        for i in bereich {
            if zeile(ui, hier[i], spalten, Some(i) == ziel, book, m) {
                w.wahl = Some(hier[i].marke());
                *klick = Some(Klick::Zeigen(hier[i].clone()));
            }
        }
    });
    ui.spacing_mut().item_spacing.y = 6.;
    if hier.is_empty() {
        ui.label(txt("Keine Einträge."));
    }
    ui.add_space(6.);
    ui.separator();
    if let Some(z) = ziel.map(|i| hier[i]) {
        einzelheiten(ui, z, zeilen, book, m);
        ui.separator();
    }
    ui.horizontal(|ui| {
        let l = Blattliste { art: w.art, sicht: w.sicht, geschoss: w.geschoss, teil: 0 };
        let grund = if planbuch { "Zuerst das Planbuch schließen." } else { "Es gibt noch keine Zeilen." };
        let auftrag = Auftrag::AufBlaetter { liste: w.art, sicht: w.sicht, geschoss: w.geschoss };
        let leer = auswahl(zeilen, w.sicht, w.geschoss).is_empty();
        if ui
            .add_enabled(frei && !planbuch && !leer, Button::new("Auf Planblätter legen"))
            .on_hover_text("Legt die Liste ohne Suchfilter auf A3. Sie folgt dort dem Modell.")
            .on_disabled_hover_text(grund)
            .clicked()
        {
            *klick = Some(Klick::Auflegen(auftrag, l));
        }
        if ui.add_enabled(frei && !leer, Button::new("CSV speichern …")).clicked() {
            *klick = Some(Klick::Datei);
        }
        if w.art == Art::Raum && ui.add_enabled(frei, Button::new("Angaben bearbeiten …")).clicked() {
            *klick = Some(Klick::Raumbuch);
        }
    });
}

fn kopf(ui: &mut Ui, spalten: &[(Spalte, f32)], m: &Meta) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), HOCH), Sense::hover());
    zellen(ui, r, spalten, |s| s.titel(m).to_owned(), SUB);
    ui.painter().hline(r.x_range(), r.bottom(), Stroke::new(1f32, EDGE));
}
fn zellen(ui: &Ui, r: Rect, spalten: &[(Spalte, f32)], text: impl Fn(Spalte) -> String, farbe: Color32) {
    let mut x = r.left() + 6.;
    for (s, b) in spalten {
        let feld = Rect::from_min_max(pos2(x, r.top()), pos2(x + b - 8., r.bottom()));
        let (ort, seite) = if s.zahl() {
            (feld.right_center(), Align2::RIGHT_CENTER)
        } else {
            (feld.left_center(), Align2::LEFT_CENTER)
        };
        ui.painter().with_clip_rect(feld.intersect(ui.clip_rect())).text(ort, seite, text(*s), FontId::proportional(12.), farbe);
        x += b;
    }
}
fn zeile(ui: &mut Ui, z: &Zeile, spalten: &[(Spalte, f32)], gewaehlt: bool, book: &Book, m: &Meta) -> bool {
    let (r, antwort) = ui.allocate_exact_size(vec2(ui.available_width(), HOCH), Sense::click());
    let text = |s: Spalte| z.text(s, book, m, m);
    let ganz: Vec<String> = spalten.iter().map(|(s, _)| text(*s)).collect();
    let ganz = ganz.join(" · ");
    antwort.widget_info(|| WidgetInfo::selected(WidgetType::SelectableLabel, true, gewaehlt, &ganz));
    if gewaehlt || antwort.hovered() || antwort.has_focus() {
        ui.painter().rect_filled(r, 4, SOFT);
    }
    zellen(ui, r, spalten, text, if gewaehlt { TEAL } else { INK });
    antwort.on_hover_text(ganz).clicked()
}

/// Alle Angaben der gewählten Zeile mit Rechenweg.
fn einzelheiten(ui: &mut Ui, z: &Zeile, zeilen: &[Zeile], book: &Book, m: &Meta) {
    let titel = [z.nummer.as_str(), z.titel.as_str()].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>();
    ui.label(bold(titel.join(" · "), 14.));
    ScrollArea::vertical().id_salt("listen-einzelheiten").max_height(210.).show(ui, |ui| {
        Grid::new("listen-angaben").num_columns(2).spacing([14., 4.]).show(ui, |ui| {
            for s in Spalte::alle(z.art) {
                if matches!(s, Spalte::Nummer | Spalte::Herleitung | Spalte::Hinweis | Spalte::Zustand | Spalte::Gegenstueck) {
                    continue;
                }
                let t = z.text(*s, book, m, m);
                if t.is_empty() {
                    continue;
                }
                ui.label(txt(s.titel(m)));
                ui.vertical(|ui| {
                    ui.set_max_width(BREITE - 150.);
                    ui.label(RichText::new(t).size(12.5).color(INK));
                    if let Some(w) = z.rechenweg(*s, m) {
                        ui.label(txt(w));
                    }
                });
                ui.end_row();
            }
            if !book.phases.is_empty() {
                ui.label(txt(Spalte::Zustand.titel(m)));
                let mut t = zustand(z.zustand, m).to_owned();
                // Das Gegenstück steht mit seiner Nummer statt der Kennung da.
                let anders = z.gegenstueck.as_ref().filter(|k| **k != z.schluessel);
                if let Some(k) = anders {
                    let n = zeilen.iter().find(|x| x.schluessel == *k && x.zustand != z.zustand).map(|x| x.nummer.clone());
                    t.push_str(&format!(", {} {}", z.vorgang.titel(m), n.unwrap_or_else(|| "mit anderer Öffnungsart".into())));
                }
                ui.label(RichText::new(t).size(12.5).color(INK));
                ui.end_row();
            }
        });
        for h in &z.hinweise {
            ui.label(RichText::new(h).size(12.).color(WARNUNG));
        }
    });
}
