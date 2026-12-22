//! Bedienung im Grundriss: Rechtsklick in einen Raum, „Innenausbau …“.
//! Das Fenster zeigt Fußbodenaufbau, Wand- und Deckenbekleidung des Raums.
//! Jede Wahl geht als [`Auftrag`] über die gemeinsame Fachoperation und ist
//! mit Strg+Z zurücknehmbar.
use super::ansicht::{komma, raumname};
use super::geometrie::{self, Raum};
use super::*;
use crate::app::{bold, txt, Plan, RED, SUB};
use eframe::egui::*;

const WARN: Color32 = Color32::from_rgb(176, 104, 20);

/// Bauteil dieser Art, das zum Raum am Punkt gehört.
pub(crate) fn im_raum<'a>(doc: &crate::kern::Doc, alle: &'a Innenausbau, ix: usize, art: Art, punkt: Pt) -> Option<&'a Ausbau> {
    use crate::platte::decke::werkzeug::innen;
    let k = geometrie::raum(doc, punkt).map(|r| r.kontur);
    alle.auf_ebene(ix).filter(|a| a.art() == art).find(|a| match &a.ort {
        Ort::Raum { punkt: q } => k.as_ref().is_some_and(|k| innen(k, *q)),
        Ort::Bereich { kontur } => innen(kontur, punkt),
    })
}

impl Plan {
    pub(crate) fn ausbau_oeffnen(&mut self, punkt: Pt) {
        self.ausbau.punkt = Some(punkt);
        self.ausbau.fenster = true;
    }

    pub(crate) fn ausbau_auftraege(&mut self, liste: Vec<Auftrag>) {
        if liste.is_empty() {
            return;
        }
        if let Err(e) = Auftrag::ausfuehren_alle(&liste, self) {
            self.note(e, true);
        }
    }

    /// Eintrag im Rechtsklickmenü eines Raums.
    pub(crate) fn kontext_ausbau(&mut self, ui: &mut Ui, punkt: Pt) {
        if crate::kontext::punkt(ui, "Innenausbau …", "") {
            self.ausbau_oeffnen(punkt);
        }
    }

    /// Nach den Bauteilen im Grundriss.
    pub(crate) fn ausbau_zeichnen(&self, p: &Painter, o: Pos2, scale: f32) {
        let map = |a: Pt| o + vec2(a.x as f32, a.y as f32) * scale;
        let gewaehlt = self.ausbau.punkt.filter(|_| self.ausbau.fenster);
        ansicht::grundriss(p, &self.doc, &self.book, self.book.index(), gewaehlt, &map);
        self.ausbau_bereich_vorschau(p, map);
    }

    /// Fenster „Innenausbau“. Einmal je Bild.
    pub(crate) fn ausbau_fenster(&mut self, c: &Context) {
        let Some(punkt) = self.ausbau.punkt.filter(|_| self.ausbau.fenster) else {
            return;
        };
        let ix = self.book.index();
        let raum = geometrie::raum(&self.doc, punkt);
        let mut offen = true;
        let mut auftraege = Vec::new();
        let mut zeichnen: Option<String> = None;
        let titel = format!("Innenausbau · {}", raumname(&self.doc, &self.book, ix, punkt));
        let lagen = ansicht::ebene(&self.doc, &self.book, ix);
        let hoehe = geometrie::raumhoehe(&lagen, geometrie::hoehen(&self.doc, &self.book, ix), punkt);
        Window::new(titel)
            .id(Id::new("innenausbau"))
            .open(&mut offen)
            .default_width(470.)
            .resizable(true)
            .collapsible(false)
            .show(c, |ui| {
                ScrollArea::vertical().max_height(600.).show(ui, |ui| {
                    let Some(raum) = &raum else {
                        ui.label(txt("Am gewählten Punkt liegt kein geschlossener Raum. Wände prüfen oder einen freien Bereich zeichnen.").color(RED));
                        for art in [Art::Boden, Art::Decke] {
                            bereich_wahl(ui, art, &mut zeichnen);
                        }
                        return;
                    };
                    ui.label(
                        txt(format!(
                            "{} · {} m² Innenfläche · lichte Höhe {} m",
                            self.book.level_name(ix),
                            komma(crate::platte::flaeche(&raum.kontur), 2),
                            komma(hoehe.frei(), 3)
                        ))
                        .color(SUB),
                    );
                    if hoehe.versatz.abs() > 5e-4 {
                        ui.label(
                            txt(format!(
                                "Fußbodenaufbau {:+.0} mm gegenüber der Fußbodenzone der Geschossplatte. OK FF und Türhöhen prüfen.",
                                hoehe.versatz * 1000.
                            ))
                            .color(WARN),
                        );
                    }
                    for art in Art::ALLE {
                        ui.add_space(8.);
                        abschnitt(ui, &self.doc, &self.book, ix, art, punkt, raum, &lagen, &mut auftraege);
                        if art != Art::Wand {
                            bereich_wahl(ui, art, &mut zeichnen);
                        }
                    }
                    ui.add_space(8.);
                    ui.label(txt("Jede Änderung ist ein Schritt im Verlauf. Strg+Z nimmt sie zurück.").color(SUB));
                });
            });
        if !offen {
            self.ausbau.fenster = false;
        }
        self.ausbau_auftraege(auftraege);
        if let Some(t) = zeichnen {
            self.ausbau_bereich_starten(&t);
        }
    }
}

/// Menü „… als freien Bereich zeichnen“ mit den Typen der Art.
fn bereich_wahl(ui: &mut Ui, art: Art, zeichnen: &mut Option<String>) {
    ui.menu_button(format!("{} als freien Bereich zeichnen …", art.label()), |ui| {
        for t in typen_fuer(art) {
            if ui.button(t.titel()).on_hover_text(t.aufbau()).clicked() {
                *zeichnen = Some(t.id.clone());
                ui.close_menu();
            }
        }
    })
    .response
    .on_hover_text("Ecken im Grundriss setzen. Der Bereich endet an Wänden und Wandbekleidungen.");
}

#[allow(clippy::too_many_arguments)]
fn abschnitt(
    ui: &mut Ui,
    doc: &crate::kern::Doc,
    book: &crate::detail::Book,
    ix: usize,
    art: Art,
    punkt: Pt,
    raum: &Raum,
    lagen: &[(u32, R<geometrie::Lage>)],
    auftraege: &mut Vec<Auftrag>,
) {
    let jetzt = im_raum(doc, &book.ausbau, ix, art, punkt);
    ui.label(bold(art.label(), 13.5));
    ui.horizontal(|ui| {
        ui.label(txt("Typ"));
        ComboBox::from_id_salt(("ausbau-typ", art))
            .width(320.)
            .selected_text(jetzt.map_or("ohne".to_string(), |a| a.typ.titel()))
            .show_ui(ui, |ui| {
                if ui.selectable_label(jetzt.is_none(), "ohne").clicked() {
                    if let Some(a) = jetzt {
                        auftraege.push(Auftrag::Entfernen { ausbau: a.id });
                    }
                }
                for t in typen_fuer(art) {
                    let an = jetzt.is_some_and(|a| a.typ.id == t.id);
                    if ui.selectable_label(an, t.titel()).on_hover_text(t.aufbau()).clicked() && !an {
                        auftraege.push(match jetzt {
                            Some(a) => Auftrag::Typ { ausbau: a.id, typ: t.id.clone() },
                            None => Auftrag::Anlegen { ebene: ix, typ: t.id.clone(), ort: Ort::Raum { punkt }, waende: vec![] },
                        });
                    }
                }
            });
    });
    let Some(a) = jetzt else {
        ui.label(txt(format!("Kein {} in diesem Raum.", art.label())).color(SUB));
        return;
    };
    ui.label(txt(format!("Schichten {}", art.richtung())).color(SUB));
    Grid::new(("ausbau-schichten", art)).striped(true).num_columns(3).show(ui, |ui| {
        for s in &a.typ.schichten {
            let (r, _) = ui.allocate_exact_size(vec2(12., 12.), Sense::hover());
            let [cr, cg, cb] = s.stoff.rgb();
            ui.painter().rect_filled(r, 2, Color32::from_rgb(cr, cg, cb));
            ui.painter().rect_stroke(r, 2, Stroke::new(0.6_f32, SUB), StrokeKind::Inside);
            ui.label(format!("{} · {}", s.stoff.label(), s.name));
            ui.label(format!("{} mm", komma(s.dicke * 1000., if (s.dicke * 1000.).fract().abs() > 1e-6 { 1 } else { 0 })));
            ui.end_row();
        }
    });
    match lagen.iter().find(|(id, _)| *id == a.id) {
        Some((_, Err(e))) => {
            ui.label(txt(e).color(RED));
        }
        Some((_, Ok(l))) => {
            if !l.hinweis.is_empty() {
                ui.label(txt(&l.hinweis).color(WARN));
            }
            if !l.laibungen.is_empty() {
                let b = &l.laibungen[0];
                ui.label(
                    txt(format!(
                        "{} Fensterlaibungen mit {} {} mm · {} m²",
                        l.laibungen.len(),
                        b.name,
                        komma(b.dicke * 1000., 0),
                        komma(l.laibungen.iter().map(|b| b.flaeche).sum(), 2)
                    ))
                    .color(SUB),
                );
            }
        }
        None => {}
    }
    if art == Art::Wand {
        let mut waende: Vec<u32> = raum.kanten.iter().filter_map(|k| k.wand).collect();
        waende.sort_unstable();
        waende.dedup();
        ui.horizontal_wrapped(|ui| {
            ui.label(txt("An Wand"));
            for w in &waende {
                let mut an = a.waende.is_empty() || a.waende.contains(w);
                if ui.checkbox(&mut an, w.to_string()).changed() {
                    let mut neu: Vec<u32> = if a.waende.is_empty() { waende.clone() } else { a.waende.clone() };
                    if an {
                        neu.push(*w);
                    } else {
                        neu.retain(|x| x != w);
                    }
                    neu.sort_unstable();
                    neu.dedup();
                    if neu == waende {
                        neu.clear();
                    }
                    if !neu.is_empty() || an {
                        auftraege.push(Auftrag::Waende { ausbau: a.id, waende: neu });
                    } else {
                        auftraege.push(Auftrag::Entfernen { ausbau: a.id });
                    }
                }
            }
        });
    } else if let Ort::Raum { .. } = a.ort {
        if ui
            .button("Als Bereich festhalten")
            .on_hover_text("Die Grenze bleibt, auch wenn sich die Wände des Raums ändern.")
            .clicked()
        {
            auftraege.push(Auftrag::Ort { ausbau: a.id, ort: Ort::Bereich { kontur: raum.kontur.clone() } });
        }
    } else if ui
        .button("Dem Raum folgen")
        .on_hover_text("Die Grenze folgt wieder den Wänden des Raums.")
        .clicked()
    {
        auftraege.push(Auftrag::Ort { ausbau: a.id, ort: Ort::Raum { punkt } });
    }
}
