//! Fenster „Umbau · Lastabtrag“ und die Abfangungen im Grundriss.
use super::{auswertung::Deckenbild, kennung, Angabe, Auftrag, Auswertung, Tragkraft, R};
use crate::{
    app::*,
    detail_ui::button,
    erschliessung::zahl,
    kern::Pt,
    mitrechnung::{Abbruch, Stufe},
};
use eframe::egui::*;
use std::sync::mpsc::{channel, Receiver, TryRecvError};

type Ergebnis = R<Option<Auswertung>>;

#[derive(Default)]
pub(crate) struct Editor {
    pub open: bool,
    /// Nummer der Abfangung oder `None` für eine neue, dazu die Eingaben.
    formular: Option<(Option<u32>, Angabe)>,
    stand: Option<([u64; 2], Ergebnis)>,
    lauf: Option<([u64; 2], Receiver<Ergebnis>, Abbruch)>,
    fehler: String,
    tage: std::collections::BTreeMap<String, u32>,
}
impl Drop for Editor {
    fn drop(&mut self) {
        if let Some((_, _, abbruch)) = &self.lauf {
            abbruch.setzen();
        }
    }
}
impl Editor {
    pub fn pending(&self) -> bool {
        self.formular.is_some()
    }
    #[cfg(test)]
    pub fn fertig(&self) -> bool {
        self.stand.is_some() && self.lauf.is_none()
    }
}
enum Tat {
    Schliessen,
    Umbau,
    Auftrag(Auftrag),
    Bearbeiten(Option<u32>, Angabe),
    Verwerfen,
}

impl Plan {
    /// Rechnet neben der Oberfläche. Eine Änderung am Modell bricht den Lauf ab.
    fn lastabtrag_takt(&self, c: &Context, e: &mut Editor) {
        let revision = self.modellrevision();
        if let Some((r, empfang, abbruch)) = &e.lauf {
            let antwort = if *r != revision {
                abbruch.setzen();
                None
            } else {
                match empfang.try_recv() {
                    Ok(x) => Some(x),
                    Err(TryRecvError::Disconnected) => Some(Err("Die Rechnung ist unerwartet beendet.".into())),
                    Err(TryRecvError::Empty) => {
                        c.request_repaint_after(std::time::Duration::from_millis(80));
                        return;
                    }
                }
            };
            e.stand = antwort.map(|a| (revision, a));
            e.lauf = None;
        }
        if e.stand.as_ref().is_some_and(|s| s.0 == revision) {
            return;
        }
        let (sender, empfang) = channel();
        let (m, abbruch, c) = (self.umbaumodell(), Abbruch::default(), c.clone());
        let stop = abbruch.clone();
        std::thread::spawn(move || {
            let speicher = crate::mitrechnung::tragwerk::speicher();
            let _ = sender.send(super::auswerten(&m, Some(speicher), stop.zeichen()));
            c.request_repaint();
        });
        e.lauf = Some((revision, empfang, abbruch));
    }
    pub(crate) fn lastabtrag_ui(&mut self, c: &Context) {
        if !self.tragwerksumbau.open {
            return;
        }
        let mut e = std::mem::take(&mut self.tragwerksumbau);
        self.lastabtrag_takt(c, &mut e);
        let id = Id::new("umbau-lastabtrag");
        let (w, h) = (crate::bereich::breite(c, 600.), crate::bereich::hoehe(c, id, 128., 260.));
        let antwort = crate::bereich::show(c, id, |ui| {
            ui.set_width(w);
            let mut tat = None;
            ui.horizontal(|ui| {
                ui.label(crate::bereich::titel(c, "Umbau · Lastabtrag"));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if button(ui, 104., "Schließen", false).clicked() {
                        tat = Some(Tat::Schliessen);
                    }
                });
            });
            ui.separator();
            let rollen = ScrollArea::vertical().id_salt("lastabtrag").max_height(h).auto_shrink([false, false]);
            rollen.show(ui, |ui| self.lastabtrag_inhalt(ui, &mut e)).inner.or(tat)
        });
        let ende = antwort.should_close();
        let tat = antwort.inner.or(ende.then_some(Tat::Schliessen));
        match tat {
            Some(Tat::Schliessen) if e.pending() => e.fehler = "Zuerst die Abfangung übernehmen oder verwerfen.".into(),
            Some(Tat::Schliessen) => *e = Editor::default(),
            Some(Tat::Umbau) => {
                *e = Editor::default();
                self.phases.open = true;
            }
            Some(Tat::Bearbeiten(id, a)) => (e.formular, e.fehler) = (Some((id, a)), String::new()),
            Some(Tat::Verwerfen) => (e.formular, e.fehler) = (None, String::new()),
            Some(Tat::Auftrag(a)) => match a.ausfuehren(self) {
                Ok(_) => (e.formular, e.fehler) = (None, String::new()),
                Err(grund) => e.fehler = grund,
            },
            None => {}
        }
        self.tragwerksumbau = e;
    }
    fn lastabtrag_inhalt(&self, ui: &mut Ui, e: &mut Editor) -> Option<Tat> {
        let mut tat = None;
        if self.book.phases.is_empty() {
            ui.label(bold("Es ist noch kein Bestand festgehalten.", 16.));
            ui.label(txt("Der Vergleich beginnt mit dem Haus, wie es vor dem Umbau steht."));
            ui.add_space(8.);
            return button(ui, 160., "Bestand festhalten", true).clicked().then_some(Tat::Umbau);
        }
        if !e.fehler.is_empty() {
            ui.label(txt(e.fehler.as_str()).color(ROT));
            ui.add_space(6.);
        }
        if let Some((id, a)) = &mut e.formular {
            return formular(ui, *id, a, &self.book);
        }
        let luecken = match &e.stand {
            None => {
                ui.label(txt("Der Lastabtrag wird gerechnet …"));
                false
            }
            Some((_, Err(grund))) => {
                ui.label(bold("Der Vergleich ist nicht möglich.", 16.));
                ui.label(txt(grund.as_str()));
                false
            }
            Some((_, Ok(None))) => {
                ui.label(bold("Der Umbau ändert keine tragenden Bauteile.", 16.));
                false
            }
            Some((_, Ok(Some(a)))) => {
                hinweise(ui, a);
                !a.vergleich.luecken.is_empty()
            }
        };
        ui.add_space(8.);
        ui.horizontal(|ui| {
            if luecken && button(ui, 190., "Abfangung vorschlagen", true).clicked() {
                tat = Some(Tat::Auftrag(Auftrag::Vorschlagen {}));
            }
            if button(ui, 150., "Neue Abfangung", false).clicked() {
                tat = Some(Tat::Bearbeiten(None, leer(self.book.index())));
            }
        });
        let termine = &self.book.abfangungen.abbruch;
        if let Some((_, Ok(Some(a)))) = &e.stand {
            for wand in &a.waende {
                ui.push_id(("abbruchtag", wand), |ui| {
                    ui.horizontal(|ui| {
                        ui.label(format!("{wand} · Abbruch ab Bautag"));
                        let tag = e.tage.entry(wand.clone()).or_insert_with(|| termine.get(wand).map_or(1, |t| t.tag));
                        ui.add(DragValue::new(tag).range(1..=10_000));
                        if ui.button("Tag zuordnen").clicked() {
                            tat = Some(Tat::Auftrag(Auftrag::Abbruchtag { wand: wand.clone(), tag: *tag }));
                        }
                    })
                });
            }
        }
        for (wand, t) in termine {
            ui.horizontal(|ui| {
                ui.label(format!("{wand} · zugeordnet ab Bautag {}", t.tag));
                if ui.button("Termin entfernen").clicked() {
                    tat = Some(Tat::Auftrag(Auftrag::TerminLoeschen { wand: wand.clone() }));
                }
            });
        }
        for x in &self.book.abfangungen.liste {
            ui.horizontal(|ui| {
                ui.label(bold(kennung(x.id), 13.));
                ui.label(txt(beschreibung(&x.angabe, &self.book)));
                if ui.button("Ändern").clicked() {
                    tat = Some(Tat::Bearbeiten(Some(x.id), x.angabe.clone()));
                }
                if ui.button("Entfernen").clicked() {
                    tat = Some(Tat::Auftrag(Auftrag::Entfernen { abfangung: kennung(x.id) }));
                }
            });
        }
        if let Some((_, Ok(Some(a)))) = &e.stand {
            for d in &a.decken {
                ui.add_space(12.);
                tabelle(ui, d);
            }
            ui.add_space(12.);
            ui.label(bold("Noch offen", 14.));
            for o in &a.offen {
                ui.label(txt(format!("· {o}")));
            }
            ui.add_space(4.);
            ui.label(txt("Überschlag mit Startannahmen. Er ersetzt keinen Nachweis und keine Freigabe der Abfangung."));
        }
        tat
    }
    /// Abfangungen des aktiven Geschosses, gestrichelt wie ein Hilfsbau.
    pub(crate) fn abfangungen_zeichnen(&self, p: &Painter, o: Pos2, scale: f32) {
        let map = |a: Pt| o + vec2(a.x as f32, a.y as f32) * scale;
        let hier = self.book.abfangungen.liste.iter().filter(|a| a.angabe.ebene == self.book.index());
        for x in hier {
            let linie = [map(x.angabe.a), map(x.angabe.b)];
            p.extend(Shape::dashed_line(&linie, Stroke::new(3_f32, ORANGE), 9., 5.));
            for q in linie {
                p.circle_filled(q, 3.5, ORANGE);
            }
            p.text(
                linie[0] + (linie[1] - linie[0]) * 0.5 + vec2(0., -5.),
                Align2::CENTER_BOTTOM,
                kennung(x.id),
                FontId::proportional(11.),
                ORANGE,
            );
        }
    }
}

const ROT: Color32 = Color32::from_rgb(176, 32, 37);
const ORANGE: Color32 = Color32::from_rgb(178, 84, 0);

fn leer(ebene: usize) -> Angabe {
    Angabe {
        ebene,
        a: Pt::new(0., 0.),
        b: Pt::new(1., 0.),
        abstand: None,
        tragkraft: None,
        eigengewicht: None,
        bautage: None,
    }
}
fn beschreibung(a: &Angabe, b: &crate::detail::Book) -> String {
    let mut t = format!("{} · {} m lang", b.level_name(a.ebene), zahl(a.laenge(), 2));
    if let Some(x) = a.abstand {
        t += &format!(" · Stützen alle {} m", zahl(x, 2));
    }
    if let Some(k) = &a.tragkraft {
        t += &format!(" · je {} kN", zahl(k.kn, 0));
    }
    if let Some(g) = &a.eigengewicht {
        t += &format!(" · {} kN/m aus {}", zahl(g.kn_m, 3), g.beleg);
    }
    if let Some([von, bis]) = a.bautage {
        t += &format!(" · Bautag {von} bis {bis}");
    }
    t
}
fn hinweise(ui: &mut Ui, a: &Auswertung) {
    for m in &a.meldungen {
        let (wort, farbe) = match m.stufe {
            Stufe::Problem => ("Problem", ROT),
            Stufe::Warnung => ("Warnung", ORANGE),
            Stufe::Info => ("Hinweis", SUB),
        };
        ui.horizontal_wrapped(|ui| {
            ui.label(bold(wort, 13.).color(farbe));
            ui.label(txt(m.text.as_str()).color(INK));
        });
        if let Some(rat) = &m.rat {
            ui.label(txt(rat.as_str()));
        }
        ui.add_space(4.);
    }
}
/// Kräfte je Auflager in kN, ständig und veränderlich getrennt.
fn tabelle(ui: &mut Ui, d: &Deckenbild) {
    ui.label(bold(d.name.as_str(), 14.));
    let kraft = |k: &Option<[f64; 2]>| k.map_or("–".into(), |[g, q]| format!("{} / {}", zahl(g, 1), zahl(q, 1)));
    Grid::new(("lastabtrag", d.name.as_str())).striped(true).num_columns(4).spacing([24., 4.]).show(ui, |ui| {
        for t in ["Auflagerkraft G / Q in kN", "Vorher", "Während", "Nachher"] {
            ui.label(bold(t, 12.));
        }
        ui.end_row();
        for z in &d.zeilen {
            ui.label(txt(z.name.as_str()));
            for k in &z.kraft {
                ui.label(txt(kraft(k)));
            }
            ui.end_row();
        }
        ui.label(bold("Summe der Lasten", 12.));
        for k in &d.last {
            ui.label(bold(kraft(k), 12.));
        }
        ui.end_row();
        ui.label(txt("Größte Spannweite"));
        for s in &d.spannweite {
            ui.label(txt(s.map_or("–".into(), |s| format!("{} m", zahl(s, 2)))));
        }
        ui.end_row();
    });
}
fn formular(ui: &mut Ui, id: Option<u32>, a: &mut Angabe, b: &crate::detail::Book) -> Option<Tat> {
    let titel = id.map_or("Neue Abfangung".to_string(), |id| format!("Abfangung {}", kennung(id)));
    ui.label(bold(titel, 16.));
    let meter = |v| DragValue::new(v).speed(0.01).max_decimals(3).suffix(" m");
    Grid::new("abfangung").num_columns(3).spacing([16., 6.]).show(ui, |ui| {
        ui.label(txt("Geschoss"));
        ComboBox::from_id_salt("abfangung.ebene").selected_text(b.level_name(a.ebene)).show_ui(ui, |ui| {
            for ix in 0..b.house.as_ref().map_or(1, |h| h.levels.len()) {
                ui.selectable_value(&mut a.ebene, ix, b.level_name(ix));
            }
        });
        ui.end_row();
        for (t, p) in [("Anfang x, y", &mut a.a), ("Ende x, y", &mut a.b)] {
            ui.label(txt(t));
            ui.add(meter(&mut p.x));
            ui.add(meter(&mut p.y));
            ui.end_row();
        }
        let mut an = a.abstand.is_some();
        if ui.checkbox(&mut an, "Abstand der Stützen").changed() {
            a.abstand = an.then_some(1.);
        }
        if let Some(x) = &mut a.abstand {
            ui.add(meter(x));
        }
        ui.end_row();
        let mut an = a.tragkraft.is_some();
        if ui.checkbox(&mut an, "Tragkraft je Stütze").changed() {
            // Ohne Zahl und Quelle lehnt die Prüfung die Angabe ab.
            a.tragkraft = an.then(|| Tragkraft { kn: 0., beleg: String::new() });
        }
        if let Some(t) = &mut a.tragkraft {
            ui.add(DragValue::new(&mut t.kn).speed(0.5).suffix(" kN"));
            ui.add(TextEdit::singleline(&mut t.beleg).hint_text("Quelle, etwa Datenblatt").desired_width(240.));
        }
        ui.end_row();
        let mut an = a.eigengewicht.is_some();
        if ui.checkbox(&mut an, "Eigengewicht einschließlich Stützen").changed() {
            a.eigengewicht = an.then(|| super::Eigengewicht { kn_m: 0., beleg: String::new() });
        }
        if let Some(g) = &mut a.eigengewicht {
            ui.add(DragValue::new(&mut g.kn_m).speed(0.01).suffix(" kN/m"));
            ui.add(TextEdit::singleline(&mut g.beleg).hint_text("Quelle der Linienlast").desired_width(240.));
        }
        ui.end_row();
        let mut an = a.bautage.is_some();
        if ui.checkbox(&mut an, "Steht von Bautag bis Bautag").changed() {
            a.bautage = an.then_some([1, 1]);
        }
        if let Some([von, bis]) = &mut a.bautage {
            ui.add(DragValue::new(von));
            ui.add(DragValue::new(bis));
        }
        ui.end_row();
    });
    ui.add_space(8.);
    let mut tat = None;
    ui.horizontal(|ui| {
        if button(ui, 120., "Übernehmen", true).clicked() {
            let angabe = a.clone();
            tat = Some(Tat::Auftrag(match id {
                Some(id) => Auftrag::Aendern { abfangung: kennung(id), angabe },
                None => Auftrag::Setzen { angabe },
            }));
        }
        if button(ui, 110., "Verwerfen", false).clicked() {
            tat = Some(Tat::Verwerfen);
        }
    });
    tat
}
