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
        let hoehen = geometrie::hoehen(&self.doc, &self.book, ix);
        let hoehe = geometrie::raumhoehe(&lagen, hoehen, punkt);
        // BIM-41
        let schwellen = geometrie::schwellen(&self.doc, &self.book, &lagen, hoehen, punkt);
        let mut eingabe = self.ausbau.hoehe;
        let mut entwurf = self.ausbau.verlegung.take(); // PLN-17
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
                    for s in schwellen.iter().filter(|s| s.stufe.abs() > 5e-4) {
                        ui.label(
                            txt(format!(
                                "Tür {}: Der Fußboden liegt {} mm {} als auf der anderen Seite. Lichte Durchgangshöhe {} m. Aufbauhöhen angleichen oder eine Rampe vorsehen.",
                                s.tuer,
                                komma(s.stufe.abs() * 1000., 0),
                                if s.stufe > 0. { "höher" } else { "tiefer" },
                                komma(s.durchgang, 3)
                            ))
                            .color(WARN),
                        );
                    }
                    for art in Art::ALLE {
                        ui.add_space(8.);
                        abschnitt(ui, &self.doc, &self.book, ix, art, punkt, raum, &lagen, &mut eingabe, &mut auftraege);
                        // PLN-17
                        if let Some(a) = im_raum(&self.doc, &self.book.ausbau, ix, art, punkt).filter(|a| a.art() == Art::Boden) {
                            let l = lagen.iter().find(|(id, _)| *id == a.id).and_then(|(_, l)| l.as_ref().ok());
                            verlegung::abschnitt(ui, a, punkt, l.map(|l| &l.umriss), &mut entwurf, &mut auftraege);
                        }
                        if !art.an_wand() {
                            bereich_wahl(ui, art, &mut zeichnen);
                        }
                    }
                    ui.add_space(8.);
                    ui.label(txt("Jede Änderung ist ein Schritt im Verlauf. Strg+Z nimmt sie zurück.").color(SUB));
                });
            });
        self.ausbau.hoehe = eingabe.filter(|_| offen);
        self.ausbau.verlegung = entwurf.filter(|_| offen && auftraege.is_empty());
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

/// BIM-41: Höhe, Felder und Revisionsöffnungen eines Bauteils. Eine Höhe gilt,
/// sobald die Eingabe endet.
fn masse(
    ui: &mut Ui,
    a: &Ausbau,
    punkt: Pt,
    h: geometrie::Hoehen,
    lage: Option<&geometrie::Lage>,
    eingabe: &mut Option<(u32, f64)>,
    auftraege: &mut Vec<Auftrag>,
) {
    let art = a.art();
    if art == Art::Wand {
        let mut voll = a.hoehe.is_none();
        if ui.checkbox(&mut voll, "Von Rohdecke bis Rohdecke").changed() {
            auftraege.push(Auftrag::Hoehe { ausbau: a.id, hoehe: (!voll).then_some(2.) });
        }
    }
    let ist = match art {
        Art::Boden | Art::Decke if !a.typ.einstellbar() => None,
        Art::Boden => Some(a.hoehe.unwrap_or(a.typ.dicke())),
        Art::Decke => Some(a.hoehe.unwrap_or(h.decke - h.ffb - a.typ.dicke())),
        Art::Wand | Art::Sockel => a.hoehe,
    };
    if let Some(ist) = ist {
        ui.horizontal(|ui| {
            ui.label(txt(match art {
                Art::Boden => "Aufbauhöhe",
                Art::Decke => "Unterkante über Fußboden des Geschosses",
                Art::Wand => "Höhe über dem Fußboden",
                Art::Sockel => "Höhe der Leiste",
            }));
            let mut mm = eingabe.filter(|e| e.0 == a.id).map_or(ist, |e| e.1) * 1000.;
            let r = ui.add(DragValue::new(&mut mm).speed(1.).range(10.0..=20_000.).max_decimals(1).suffix(" mm"));
            if r.changed() {
                *eingabe = Some((a.id, mm / 1000.));
            }
            if r.drag_stopped() || r.lost_focus() {
                if let Some((_, neu)) = eingabe.take_if(|e| e.0 == a.id).filter(|e| (e.1 - ist).abs() > 5e-5) {
                    auftraege.push(Auftrag::Hoehe { ausbau: a.id, hoehe: Some(neu) });
                }
            }
        });
    }
    if art.an_wand() {
        return;
    }
    let name = |f: Option<[f64; 2]>| f.map_or("ohne".to_owned(), |f| format!("{:.0} × {:.0} mm", f[0] * 1000., f[1] * 1000.));
    ui.horizontal(|ui| {
        ui.label(txt("Felder"));
        ComboBox::from_id_salt(("ausbau-feld", art)).selected_text(name(a.feld)).show_ui(ui, |ui| {
            for f in [None, Some([0.6, 0.6]), Some([0.625, 0.625]), Some([1.2, 0.6]), Some([1.25, 0.625])] {
                if ui.selectable_label(a.feld == f, name(f)).clicked() && a.feld != f {
                    auftraege.push(Auftrag::Feld { ausbau: a.id, feld: f });
                }
            }
        });
        if let Some(f) = lage.and_then(|l| l.felder.as_ref()) {
            ui.label(txt(format!("{} ganze · {} am Rand", f.ganz, f.rand)).color(SUB));
        }
    });
    if !a.typ.einstellbar() {
        return;
    }
    for (i, r) in a.revision.iter().enumerate() {
        ui.horizontal(|ui| {
            let mass = lage.and_then(|l| l.luken.get(i)).map_or(r.mass, |k| k.mass);
            ui.label(txt(format!("Revisionsöffnung {} · {}", i + 1, name(Some(mass)))));
            if ui.small_button("×").on_hover_text("Revisionsöffnung entfernen").clicked() {
                let mut rest = a.revision.clone();
                rest.remove(i);
                auftraege.push(Auftrag::Revision { ausbau: a.id, oeffnungen: rest });
            }
        });
    }
    if ui
        .button("Revisionsöffnung am gewählten Punkt")
        .on_hover_text("Der Punkt ist die Stelle, an der Sie im Raum rechts geklickt haben. Mit Feldern wird das ganze Feld herausnehmbar.")
        .clicked()
    {
        let mut alle = a.revision.clone();
        alle.push(Revision { punkt, mass: a.feld.unwrap_or([0.4, 0.4]) });
        auftraege.push(Auftrag::Revision { ausbau: a.id, oeffnungen: alle });
    }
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
    eingabe: &mut Option<(u32, f64)>,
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
        ui.label(txt(format!("{}: in diesem Raum nicht angelegt.", art.label())).color(SUB));
        return;
    };
    ui.label(txt(format!("Schichten {}", art.richtung())).color(SUB));
    Grid::new(("ausbau-schichten", art)).striped(true).num_columns(3).show(ui, |ui| {
        let teile = lagen.iter().find(|(id, _)| *id == a.id).and_then(|(_, l)| l.as_ref().ok()).map(|l| &l.teile);
        for (i, s) in a.typ.schichten.iter().enumerate() {
            // BIM-41: Der Hohlraum folgt der eingestellten Höhe.
            let dicke = teile.and_then(|t| t.get(i)).map_or(s.dicke, |t| t.dicke) * 1000.;
            let (r, _) = ui.allocate_exact_size(vec2(12., 12.), Sense::hover());
            let [cr, cg, cb] = s.stoff.rgb();
            ui.painter().rect_filled(r, 2, Color32::from_rgb(cr, cg, cb));
            ui.painter().rect_stroke(r, 2, Stroke::new(0.6_f32, SUB), StrokeKind::Inside);
            ui.label(format!("{} · {}", s.stoff.label(), s.name));
            ui.label(format!("{} mm", komma(dicke, usize::from((dicke - dicke.round()).abs() > 1e-6))));
            ui.end_row();
        }
    });
    let lage = lagen.iter().find(|(id, _)| *id == a.id).and_then(|(_, l)| l.as_ref().ok());
    masse(ui, a, punkt, geometrie::hoehen(doc, book, ix), lage, eingabe, auftraege);
    if let Some(l) = lage.filter(|l| l.art == Art::Sockel) {
        ui.label(txt(format!("{} m Leiste · {} m Öffnungen abgezogen", komma(l.laenge, 2), komma(l.umfang - l.laenge, 2))).color(SUB));
    }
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
    if art.an_wand() {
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
