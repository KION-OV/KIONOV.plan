//! Fenster zum Achsraster am rechten Rand, solange das Werkzeug aktiv ist.
//! Feldweiten, Bezeichnungen und Lage stehen als Zahlen neben der Zeichnung.
use super::ansicht::mass;
use super::bedienung::{groesse, knopf};
use super::bindung::{Glied, HALTEWEITE};
use super::werkzeug::{felder_lesen, felder_text, Modus};
use super::*;
use crate::app::{bold, txt, Plan, RED, SUB, TEAL};
use eframe::egui::*;

/// Einzeiliges Feld. Übernimmt mit Enter oder beim Verlassen, Esc verwirft.
fn textfeld(ui: &mut Ui, id: Id, breite: f32, wert: &str) -> Option<String> {
    let mut t = ui.data(|d| d.get_temp::<String>(id)).unwrap_or_else(|| wert.to_owned());
    let r = ui.add(TextEdit::singleline(&mut t).id(id).desired_width(breite));
    if r.has_focus() {
        ui.data_mut(|d| d.insert_temp(id, t));
        return None;
    }
    ui.data_mut(|d| d.remove::<String>(id));
    let verworfen = ui.input(|i| i.key_pressed(Key::Escape));
    (r.lost_focus() && !verworfen && t.trim() != wert).then(|| t.trim().to_owned())
}
fn zeile(ui: &mut Ui, titel: &str, inhalt: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        ui.add_sized([96., 20.], Label::new(txt(titel).color(SUB)));
        inhalt(ui);
    });
}
fn meter(t: &str) -> R<f64> {
    crate::einstieg::length(t)
}

impl Plan {
    /// Einmal je Bild.
    pub(crate) fn achsen_fenster(&mut self, c: &Context) {
        if !self.achsen_aktiv() || self.perspective {
            return;
        }
        let mut offen = true;
        let mut taten: Vec<R<Auftrag>> = Vec::new();
        Window::new("Achsen")
            .id(Id::new("achsen-fenster"))
            .open(&mut offen)
            .anchor(Align2::RIGHT_TOP, vec2(-12., 96.))
            .default_width(330.)
            .resizable(false)
            .collapsible(false)
            .show(c, |ui| {
                let hoch = (c.screen_rect().height() - 170.).max(240.);
                ScrollArea::vertical().max_height(hoch).show(ui, |ui| {
                    ui.set_width(330.);
                    if self.achsen.modus == Modus::Raster {
                        self.achsen_neu(ui, &mut taten);
                    } else if let Some(r) = self.achsen_raster().cloned() {
                        self.achsen_liste(ui, &r, &mut taten);
                        ui.separator();
                        self.achsen_bauteile(ui, &mut taten);
                    }
                });
            });
        for a in taten {
            match a {
                Ok(a) => {
                    self.achsen_auftrag(a);
                }
                Err(e) => self.note(e, true),
            }
        }
        if !offen {
            self.tool(crate::app::Tool::Select);
        }
    }

    /// Eingaben für ein neues Raster.
    fn achsen_neu(&mut self, ui: &mut Ui, taten: &mut Vec<R<Auftrag>>) {
        let erstes = self.book.achsen.raster.is_empty();
        ui.label(bold(if erstes { "Neues Achsraster" } else { "Neues Teilraster" }, 14.));
        ui.label(txt("Wie breit sind die Felder zwischen den Achsen? Gleiche Felder kurz als 4 x 6,00, sonst der Reihe nach: 6; 6; 4,5; 6."));
        for (i, titel) in ["Achsen 1, 2, 3", "Achsen A, B, C"].into_iter().enumerate() {
            zeile(ui, titel, |ui| {
                ui.add(TextEdit::singleline(&mut self.achsen.felder[i]).desired_width(200.).id_salt(("achsen-felder", i)));
            });
            match felder_lesen(&self.achsen.felder[i]) {
                Ok(v) => ui.label(txt(format!("{} Achsen · zusammen {} m", v.len() + 1, mass(v.iter().sum()))).color(SUB)),
                Err(e) => ui.label(txt(e).color(RED)),
            };
        }
        zeile(ui, "Drehung", |ui| {
            ui.add(DragValue::new(&mut self.achsen.drehung).speed(0.5).range(-360.0..=360.0).suffix("°"))
                .on_hover_text("Im Uhrzeigersinn, etwa für einen schräg angesetzten Gebäudeteil.");
        });
        ui.add_space(4.);
        ui.label(txt("Jetzt im Grundriss klicken. Der Klick setzt die Ecke mit den ersten Achsen. Bauteile, die genau darauf liegen, werden gebunden."));
        ui.horizontal(|ui| {
            if erstes && ui.add(knopf("Bei 0 | 0 setzen", true)).clicked() {
                let a = self.achsen.anlegen(Pt::default());
                if a.is_ok() {
                    self.achsen.modus = Modus::Verschieben;
                    self.fit = true;
                }
                taten.push(a);
            }
            if !erstes && ui.add(knopf("Abbrechen", false)).clicked() {
                self.achsen_modus(Modus::Verschieben);
            }
        });
    }

    /// Alle Achsen des Rasters mit Namen und Feldweiten.
    fn achsen_liste(&mut self, ui: &mut Ui, r: &Raster, taten: &mut Vec<R<Auftrag>>) {
        ui.horizontal(|ui| {
            if self.book.achsen.raster.len() > 1 {
                ComboBox::from_id_salt("achsen-raster").selected_text(bold(&r.name, 13.)).show_ui(ui, |ui| {
                    for x in &self.book.achsen.raster {
                        if ui.selectable_label(x.id == r.id, &x.name).clicked() {
                            self.achsen.raster = x.id;
                            self.achsen.gewaehlt = None;
                        }
                    }
                });
            } else {
                ui.label(bold(&r.name, 14.));
            }
            ui.label(txt(groesse(r)).color(SUB));
        });
        for s in Schar::BEIDE {
            ui.add_space(6.);
            ui.label(bold(s.titel(), 13.));
            let v = r.schar(s);
            for (i, x) in v.iter().enumerate() {
                ui.horizontal(|ui| {
                    if let Some(name) = textfeld(ui, Id::new(("achsen-name", x.id)), 40., &x.name) {
                        taten.push(Ok(Auftrag::Umbenennen { achse: x.name.clone(), name }));
                    }
                    let gebunden = self.book.achsen.gebunden(x.id);
                    let an = self.achsen.gewaehlt == Some(x.id);
                    let t = match gebunden {
                        0 => "frei".to_owned(),
                        1 => "1 Bauteil".into(),
                        n => format!("{n} Bauteile"),
                    };
                    if ui.selectable_label(an, t).on_hover_text("Achse wählen. Danach lässt sie sich mit getipptem Maß verschieben.").clicked() {
                        self.achsen.gewaehlt = (!an).then_some(x.id);
                        self.achsen.modus = Modus::Verschieben;
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if v.len() > 1 && ui.small_button("×").on_hover_text("Achse entfernen. Ihre Bauteile bleiben stehen.").clicked() {
                            taten.push(Ok(Auftrag::AchseEntfernen { achse: x.name.clone() }));
                        }
                    });
                });
                let Some(nach) = v.get(i + 1) else { continue };
                let weite = nach.lage - x.lage;
                ui.horizontal(|ui| {
                    ui.add_space(20.);
                    ui.label(txt("↕").color(SUB));
                    if let Some(t) = textfeld(ui, Id::new(("achsen-feld", x.id, nach.id)), 60., &mass(weite)) {
                        // Ein neues Feldmaß lässt die übrigen Felder unverändert.
                        taten.push(meter(&t).map(|w| Auftrag::Verschieben { achse: nach.name.clone(), um: w - weite, folgende: true }));
                    }
                    ui.label(txt("m"));
                    if ui.small_button("+ Zwischenachse").on_hover_text("In der Mitte des Feldes, danach verschiebbar.").clicked() {
                        let lage = x.lage + weite * 0.5;
                        taten.push(Ok(Auftrag::Achse { raster: r.id, schar: s, lage, zwischen: Some(true), name: None }));
                    }
                });
            }
            ui.horizontal(|ui| {
                if ui.button("+ Achse am Ende").clicked() {
                    let feld = r.felder(s, true).last().map_or(5., |f| f.2);
                    let lage = r.spanne(s).1 + feld;
                    taten.push(Ok(Auftrag::Achse { raster: r.id, schar: s, lage, zwischen: Some(false), name: None }));
                }
                if ui.button("Neu zählen").on_hover_text("Bezeichnungen ab der ersten Achse fortlaufend vergeben.").clicked() {
                    taten.push(Ok(Auftrag::Nummerieren { raster: r.id, schar: s, ab: r.schar(s)[0].name.clone() }));
                }
            });
        }
        ui.add_space(6.);
        CollapsingHeader::new("Lage und Drehung").id_salt("achsen-lage").show(ui, |ui| {
            let aendern = |ursprung, drehung, ueberstand, name| Auftrag::Raster { raster: r.id, name, ursprung, drehung, ueberstand };
            zeile(ui, "Name", |ui| {
                if let Some(t) = textfeld(ui, Id::new(("achsen-rastername", r.id)), 180., &r.name) {
                    taten.push(Ok(aendern(None, None, None, Some(t))));
                }
            });
            zeile(ui, "Ursprung x | y", |ui| {
                for (k, w) in [r.ursprung.x, r.ursprung.y].into_iter().enumerate() {
                    if let Some(t) = textfeld(ui, Id::new(("achsen-ursprung", r.id, k)), 70., &mass(w)) {
                        let p = |w| if k == 0 { Pt::new(w, r.ursprung.y) } else { Pt::new(r.ursprung.x, w) };
                        taten.push(meter(&t).map(|w| aendern(Some(p(w)), None, None, None)));
                    }
                }
            });
            zeile(ui, "Drehung °", |ui| {
                if let Some(t) = textfeld(ui, Id::new(("achsen-drehung", r.id)), 70., &zahl(r.drehung, 2)) {
                    let w = t.replace(',', ".").trim_end_matches('°').trim().parse::<f64>();
                    taten.push(w.map(|w| aendern(None, Some(w), None, None)).map_err(|_| "Bitte einen Winkel in Grad eingeben.".into()));
                }
            });
            zeile(ui, "Überstand", |ui| {
                if let Some(t) = textfeld(ui, Id::new(("achsen-ueberstand", r.id)), 70., &mass(r.ueberstand)) {
                    taten.push(meter(&t).map(|w| aendern(None, None, Some(w), None)));
                }
                ui.label(txt("m über das Raster hinaus"));
            });
            ui.label(txt("Gebundene Bauteile gehen beim Verschieben und Drehen mit.").color(SUB));
        });
        ui.horizontal(|ui| {
            if ui.button("Teilraster …").on_hover_text("Weiteres Raster, auf Wunsch gedreht.").clicked() {
                self.achsen_modus(Modus::Raster);
                self.achsen.felder = Schar::BEIDE.map(|s| felder_text(&r.felder(s, true).iter().map(|f| f.2).collect::<Vec<_>>()));
            }
            if ui.button("Raster entfernen").on_hover_text("Die Bauteile bleiben stehen. Strg+Z holt das Raster zurück.").clicked() {
                taten.push(Ok(Auftrag::RasterEntfernen { raster: r.id }));
            }
            let mut zeigen = !self.achsen.verborgen;
            if ui.checkbox(&mut zeigen, "Anzeigen").on_hover_text("Achsen auch bei anderen Werkzeugen zeigen und fangen.").changed() {
                self.achsen.verborgen = !zeigen;
            }
        });
    }

    /// Bindung der Bauteile.
    fn achsen_bauteile(&mut self, ui: &mut Ui, taten: &mut Vec<R<Auftrag>>) {
        let a = &self.book.achsen;
        ui.label(bold("Bauteile an Achsen", 13.));
        ui.label(txt(match a.bindungen.len() {
            0 => "Noch hängt kein Bauteil an einer Achse.".into(),
            1 => "1 Bauteil hängt an Achsen und geht mit ihnen mit.".into(),
            n => format!("{n} Bauteile hängen an Achsen und gehen mit ihnen mit."),
        }));
        let mut an = a.automatisch;
        let hinweis = "Wände, Stützen, Träger und Fundamente, die genau auf einer Achse gezeichnet werden, hängen danach an ihr.";
        if ui.checkbox(&mut an, "Neue Bauteile auf Achsen binden").on_hover_text(hinweis).changed() {
            taten.push(Ok(Auftrag::Automatik { an }));
        }
        let gewaehlt = self.sel.and_then(|id| crate::app::find(&self.doc, id)).filter(|w| w.kind == crate::kern::Kind::Wall).map(|w| Glied::Wand(w.id));
        if let Some(g) = gewaehlt {
            let gebunden = a.bindungen.get(&g).map(|b| b.text(a));
            ui.label(bold(format!("{} · {}", g.titel(&self.book), gebunden.as_deref().unwrap_or("frei")), 12.5).color(TEAL));
            if gebunden.is_some() {
                if ui.button("Lösen").clicked() {
                    taten.push(Ok(Auftrag::Loesen { bauteile: vec![g] }));
                }
            } else if ui.button("Binden").clicked() {
                taten.push(Ok(Auftrag::Binden { bauteile: vec![g], bis: HALTEWEITE }));
            }
        }
        ui.horizontal(|ui| {
            if ui.add(knopf("Alles auf Achsen binden", false)).on_hover_text("Alle Geschosse. Nur Bauteile, die genau auf Achsen liegen.").clicked() {
                taten.push(Ok(Auftrag::Binden { bauteile: Vec::new(), bis: 0. }));
            }
            let stuetzen = knopf("Stützen auf Achskreuze", false);
            if ui.add(stuetzen).on_hover_text("Setzt im gezeigten Geschoss an jedes freie Achskreuz dieses Rasters eine Stütze.").clicked() {
                self.achsen_stuetzen();
            }
        });
        ui.label(txt("Einzelne Bauteile bindet oder löst der Rechtsklick im Grundriss, auch Fundamente unter Stützen und Decken.").color(SUB));
    }

    /// Eine Stütze an jedes freie Kreuz der Hauptachsen.
    pub(crate) fn achsen_stuetzen(&mut self) {
        let Some(r) = self.achsen_raster() else { return };
        let ebene = self.book.index();
        let haupt = |s: Schar| r.schar(s).iter().filter(|x| !x.zwischen).map(|x| x.lage).collect::<Vec<_>>();
        let (x, y) = (haupt(Schar::Zahlen), haupt(Schar::Buchstaben));
        let punkte: Vec<Pt> = y
            .iter()
            .flat_map(|y| x.iter().map(|x| r.welt(Pt::new(*x, *y))))
            .filter(|p| self.book.tragwerk.stuetze_an(ebene, *p, 0.05).is_none())
            .collect();
        if punkte.is_empty() {
            return self.note("An jedem Achskreuz steht schon eine Stütze.", false);
        }
        let (typ, drehung) = (self.stuetze.typ_stuetze.clone(), r.drehung);
        self.tragwerk_auftrag(crate::stuetze::Auftrag::Stuetzen { ebene, typ, punkte, drehung });
    }
}
