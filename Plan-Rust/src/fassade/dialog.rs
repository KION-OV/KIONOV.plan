//! Bedienung im Grundriss: Rechtsklick auf eine Wand, „Fassade …“. Das Fenster
//! bearbeitet einen Entwurf. Grundriss und Kennwerte zeigen ihn sofort, erst
//! „Übernehmen“ schreibt ihn über [`Auftrag`] als einen Schritt in das Projekt.
use super::ansicht::{self, komma, Band};
use super::*;
use crate::app::{bold, txt, Plan, RED, SUB, TEAL};
use eframe::egui::*;

/// Schmalere Zuschnitte meldet das Fenster. Das ist eine Lesehilfe für den
/// Entwurf und kein Grenzwert aus einer Regel.
const SCHMAL: f64 = 0.1;

/// Zustand des Fensters.
#[derive(Default)]
pub(crate) struct Werkzeug {
    pub fenster: bool,
    /// Gespeicherter Stand, auf dem der Entwurf beruht. Leer bei einer neuen
    /// Fassade.
    pub basis: Option<Fassade>,
    pub entwurf: Option<Fassade>,
}

enum Wahl {
    Uebernehmen,
    Verwerfen,
    Entfernen,
    Laden(u32),
}

/// Aufträge, die den Entwurf in das Projekt übernehmen.
pub(crate) fn auftraege(basis: Option<&Fassade>, entwurf: &Fassade) -> Vec<Auftrag> {
    if let Some(b) = basis {
        return Auftrag::unterschied(b, entwurf);
    }
    let Some(t) = typ(&entwurf.typ.id) else { return vec![] };
    let neu = Fassade::neu(entwurf.id, t, entwurf.wand, entwurf.seite);
    let mut out = vec![Auftrag::Anlegen { wand: entwurf.wand, typ: t.id.clone(), seite: Some(entwurf.seite) }];
    out.extend(Auftrag::unterschied(&neu, entwurf));
    out
}

impl Plan {
    /// Öffnet die Fassade vor dieser Wand oder einen neuen Entwurf.
    pub(crate) fn fassade_oeffnen(&mut self, wand: u32) {
        let da = self
            .book
            .fassaden
            .liste
            .values()
            .find(|f| {
                f.wand == wand
                    || matches!(&*ansicht::lage(&self.doc, &self.book, f), Ok(l)
                        if l.lauf.felder.iter().flat_map(|q| &q.strecken).any(|s| s.wand == wand))
            })
            .cloned();
        let entwurf = match &da {
            Some(f) => f.clone(),
            None => match auftrag::aussenseite(&self.doc, &self.book, wand) {
                Ok(seite) => Fassade::neu(self.book.fassaden.naechste_id(), &typen()[0], wand, seite),
                Err(e) => return self.note(e, true),
            },
        };
        self.fassade = Werkzeug { fenster: true, basis: da, entwurf: Some(entwurf) };
    }

    /// Fassaden im Grundriss, der Entwurf des Fensters farbig.
    pub(crate) fn fassaden_zeichnen(&self, p: &Painter, o: Pos2, scale: f32) {
        let entwurf = self.fassade.entwurf.as_ref().filter(|_| self.fassade.fenster);
        if self.book.fassaden.is_empty() && entwurf.is_none() {
            return;
        }
        let map = |a: crate::kern::Pt| o + vec2(a.x as f32, a.y as f32) * scale;
        let ix = self.book.index();
        let z = self.book.house.as_ref().map_or(0., |h| h.z(ix)) + ansicht::SCHNITTHOEHE;
        let zeichnen = |b: &Band, an: bool| {
            let [r, g, bl] = b.farbe;
            let strich = Stroke::new(if an { 1.4_f32 } else { 0.7 }, if an { TEAL } else { SUB });
            p.add(Shape::convex_polygon(b.ecken.map(map).to_vec(), Color32::from_rgb(r, g, bl), strich));
        };
        let alle = self.book.fassaden.liste.values().filter(|f| entwurf.is_none_or(|e| e.id != f.id)).map(|f| (f, false));
        for (f, an) in alle.chain(entwurf.map(|f| (f, true))) {
            let start = self.book.level(f.wand);
            match &*ansicht::lage(&self.doc, &self.book, f) {
                Ok(l) => {
                    let baender = ansicht::baender(f, l, z);
                    for b in &baender {
                        zeichnen(b, an);
                    }
                    if baender.is_empty() || start != ix {
                        continue;
                    }
                    if let Some(q) = ansicht::anker(&self.doc, &self.book, f) {
                        p.text(map(q), Align2::CENTER_CENTER, f.name(), FontId::proportional(10.5), if an { TEAL } else { SUB });
                    }
                }
                Err(e) if start == ix => {
                    if let Some(q) = ansicht::anker(&self.doc, &self.book, f) {
                        p.text(map(q), Align2::CENTER_CENTER, format!("{} · {e}", f.name()), FontId::proportional(10.5), RED);
                    }
                }
                Err(_) => {}
            }
        }
    }

    /// Fenster „Fassade“. Einmal je Bild.
    pub(crate) fn fassade_fenster(&mut self, c: &Context) {
        if !self.fassade.fenster {
            return;
        }
        let Some(mut f) = self.fassade.entwurf.clone() else {
            self.fassade.fenster = false;
            return;
        };
        // Rücknahme oder Agent haben den gespeicherten Stand geändert.
        let jetzt = self.book.fassaden.get(f.id).cloned();
        if jetzt != self.fassade.basis {
            let Some(g) = jetzt.clone() else {
                self.fassade = Werkzeug::default();
                return;
            };
            f = g;
            self.fassade.basis = jetzt;
        }
        let neu = self.fassade.basis.is_none();
        let mut offen = true;
        let mut wahl = None;
        Window::new(format!("Fassade · {}{}", f.name(), if neu { " (Entwurf)" } else { "" }))
            .id(Id::new("fassade"))
            .open(&mut offen)
            .default_width(480.)
            .resizable(true)
            .collapsible(false)
            .show(c, |ui| {
                ScrollArea::vertical().max_height(640.).show(ui, |ui| {
                    auswahl(ui, &self.book.fassaden, &f, neu, &mut wahl);
                    eingaben(ui, &mut f);
                    ui.add_space(8.);
                    let geaendert = neu || self.fassade.basis.as_ref() != Some(&f);
                    let gut = ergebnis(ui, &ansicht::lage(&self.doc, &self.book, &f));
                    ui.add_space(8.);
                    ui.horizontal(|ui| {
                        if ui.add_enabled(gut && geaendert, Button::new("Übernehmen")).clicked() {
                            wahl = Some(Wahl::Uebernehmen);
                        }
                        if !neu {
                            if ui.add_enabled(geaendert, Button::new("Verwerfen")).clicked() {
                                wahl = Some(Wahl::Verwerfen);
                            }
                            if ui.button("Entfernen").clicked() {
                                wahl = Some(Wahl::Entfernen);
                            }
                        }
                    });
                    ui.label(
                        txt("Der Entwurf ist im Grundriss farbig. Nach dem Übernehmen nimmt Strg+Z den Schritt zurück.")
                            .color(SUB),
                    );
                });
            });
        let liste = match wahl {
            Some(Wahl::Uebernehmen) => auftraege(self.fassade.basis.as_ref(), &f),
            Some(Wahl::Entfernen) => vec![Auftrag::Entfernen { fassade: f.id }],
            Some(Wahl::Verwerfen) => {
                f = self.fassade.basis.clone().unwrap_or(f);
                vec![]
            }
            Some(Wahl::Laden(id)) => {
                if let Some(g) = self.book.fassaden.get(id).cloned() {
                    self.fassade.basis = Some(g.clone());
                    f = g;
                }
                vec![]
            }
            None => vec![],
        };
        self.fassade.entwurf = Some(f);
        if !offen {
            self.fassade = Werkzeug::default();
        }
        if !liste.is_empty() {
            if let Err(e) = Auftrag::ausfuehren_alle(&liste, self) {
                self.note(e, true);
            }
        }
    }
}

/// Alle Fassaden des Projekts, damit auch verwaiste erreichbar bleiben.
fn auswahl(ui: &mut Ui, alle: &Fassaden, f: &Fassade, neu: bool, wahl: &mut Option<Wahl>) {
    if alle.liste.len() + usize::from(neu) < 2 {
        return;
    }
    ComboBox::from_id_salt("fassade-auswahl")
        .width(320.)
        .selected_text(if neu { format!("Neue Fassade vor Wand {}", f.wand) } else { format!("{} · {}", f.name(), f.typ.name) })
        .show_ui(ui, |ui| {
            for g in alle.liste.values() {
                let an = !neu && g.id == f.id;
                if ui.selectable_label(an, format!("{} · {} · Wand {}", g.name(), g.typ.name, g.wand)).clicked() && !an {
                    *wahl = Some(Wahl::Laden(g.id));
                }
            }
        });
}

/// Eingabe in Millimetern für einen Wert in Metern.
fn mm(ui: &mut Ui, wert: &mut f64, von: f64, bis: f64) {
    let mut v = *wert * 1000.;
    let feld = DragValue::new(&mut v).speed(1.).range(von * 1000.0..=bis * 1000.).max_decimals(1).suffix(" mm");
    if ui.add(feld).changed() {
        *wert = v / 1000.;
    }
}

fn paar(ui: &mut Ui, werte: &mut [f64; 2], von: f64, bis: f64) {
    ui.horizontal(|ui| {
        mm(ui, &mut werte[0], von, bis);
        ui.label("×");
        mm(ui, &mut werte[1], von, bis);
    });
}

fn eingaben(ui: &mut Ui, f: &mut Fassade) {
    ui.label(bold("Aufbau", 13.5));
    ComboBox::from_id_salt("fassade-typ").width(320.).selected_text(f.typ.titel()).show_ui(ui, |ui| {
        for t in typen() {
            let an = f.typ.id == t.id;
            if ui.selectable_label(an, t.titel()).on_hover_text(t.text()).clicked() && !an {
                f.typ = t.clone();
                f.raster = t.raster;
            }
        }
    });
    ui.label(txt(f.typ.text()).color(SUB));
    ui.label(txt("Beispieltyp ohne Hersteller- und Nachweisbezug. Maße für das Projekt festlegen.").color(SUB));
    Grid::new("fassade-aufbau").num_columns(2).show(ui, |ui| {
        ui.label("Wandabstand");
        mm(ui, &mut f.typ.wandabstand, 0., 1.);
        ui.end_row();
        ui.label("Dicke der Füllung oder Platte");
        mm(ui, &mut f.typ.dicke, 0.001, 0.2);
        ui.end_row();
        match &mut f.typ.aufbau {
            Aufbau::Bekleidung { fuge, uk } => {
                ui.label("Fuge senkrecht × waagerecht");
                paar(ui, fuge, 0., 0.1);
                ui.end_row();
                if let Some(k) = uk {
                    ui.label("Tragprofil Breite × Tiefe");
                    ui.horizontal(|ui| {
                        mm(ui, &mut k.profil.breite, 0.01, 0.3);
                        ui.label("×");
                        mm(ui, &mut k.profil.tiefe, 0.002, 0.5);
                    });
                    ui.end_row();
                    ui.label("Größter Achsabstand");
                    mm(ui, &mut k.abstand, 0.1, 5.);
                    ui.end_row();
                }
            }
            Aufbau::PfostenRiegel { pfosten, riegel } => {
                for (name, p) in [("Pfosten Breite × Tiefe", pfosten), ("Riegel Breite × Tiefe", riegel)] {
                    ui.label(name);
                    ui.horizontal(|ui| {
                        mm(ui, &mut p.breite, 0.02, 0.3);
                        ui.label("×");
                        mm(ui, &mut p.tiefe, 0.02, 0.6);
                    });
                    ui.end_row();
                }
            }
        }
    });
    ui.add_space(8.);
    ui.label(bold("Raster und Geschosse", 13.5));
    Grid::new("fassade-raster").num_columns(2).show(ui, |ui| {
        ui.label("Rastermaß Breite × Höhe");
        paar(ui, &mut f.raster, 0.1, 10.);
        ui.end_row();
        ui.label("Spalten");
        ComboBox::from_id_salt("fassade-ausrichtung").selected_text(f.ausrichtung.label()).show_ui(ui, |ui| {
            for a in Ausrichtung::ALLE {
                ui.selectable_value(&mut f.ausrichtung, a, a.label());
            }
        });
        ui.end_row();
        ui.label("Reihen");
        ComboBox::from_id_salt("fassade-hoehenbezug").selected_text(f.hoehenbezug.label()).show_ui(ui, |ui| {
            for h in Hoehenbezug::ALLE {
                ui.selectable_value(&mut f.hoehenbezug, h, h.label());
            }
        });
        ui.end_row();
        ui.label("Geschosse ab Bezugswand");
        ui.add(DragValue::new(&mut f.geschosse).speed(0.05).range(1..=crate::gebaeude::MAX_LEVELS));
        ui.end_row();
        ui.label(format!("Seite der Wand {}", f.wand));
        if ui.button("Andere Wandseite").clicked() {
            f.seite = f.seite.andere();
        }
        ui.end_row();
    });
    ui.add_space(8.);
    ui.label(bold("Ränder und Öffnungen", 13.5));
    Grid::new("fassade-raender").num_columns(2).show(ui, |ui| {
        ui.label("Unterkante über OK FFB");
        mm(ui, &mut f.sockel, -5., 20.);
        ui.end_row();
        ui.label("Zugabe oben");
        mm(ui, &mut f.oben, -5., 5.);
        ui.end_row();
        ui.label("Zugabe Wandanfang | Wandende");
        ui.horizontal(|ui| {
            mm(ui, &mut f.ueberstand[0], -500., 5.);
            ui.label("|");
            mm(ui, &mut f.ueberstand[1], -500., 5.);
        });
        ui.end_row();
        ui.label("Fuge an Öffnungen");
        mm(ui, &mut f.anschluss, 0., 0.5);
        ui.end_row();
    });
}

/// Kennwerte des Entwurfs. Liefert, ob er sich übernehmen lässt.
fn ergebnis(ui: &mut Ui, l: &R<raster::Lage>) -> bool {
    ui.label(bold("Ergebnis", 13.5));
    let l = match l {
        Ok(l) => l,
        Err(e) => {
            ui.label(txt(e).color(RED));
            return false;
        }
    };
    for t in mengen::kurz(l) {
        ui.label(txt(t));
    }
    if let Some((s, k)) = mengen::schmalstes(l).filter(|(_, k)| *k < SCHMAL) {
        let text = format!(
            "Schmalster Zuschnitt {} mm in Spalte {}, Reihe {}. Ausrichtung oder Rastermaß prüfen.",
            komma(k * 1000., 1),
            s.spalte + 1,
            s.zeile + 1
        );
        ui.label(txt(text).color(crate::app::WARNUNG));
    }
    for h in &l.lauf.hinweise {
        ui.label(txt(h).color(crate::app::WARNUNG));
    }
    true
}
