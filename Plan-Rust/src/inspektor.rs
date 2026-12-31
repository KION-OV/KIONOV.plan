//! Eigenschaften und Prüfung im rechten Seitenbereich.
use crate::app::*;
use crate::einstieg::Action;
use crate::kern::*;
use eframe::egui::*;
use std::collections::HashMap;
use std::ops::RangeInclusive;
mod zeichnen;

fn number(n: f64) -> String {
    let s = format!("{:.3}", if n.abs() < 0.0005 { 0.0 } else { n });
    let s = if s.ends_with('0') {
        &s[..s.len() - 1]
    } else {
        &s
    };
    s.replace('.', ",")
}

fn header(ui: &mut Ui, title: &str, tag: &str) {
    ui.horizontal(|ui| {
        ui.label(bold(title, 17.));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(txt(tag));
        });
    });
    ui.add_space(3.);
}

pub(crate) fn field(
    ui: &mut Ui,
    label: &str,
    v: &mut f64,
    limits: RangeInclusive<f64>,
    angle: bool,
) -> bool {
    ui.spacing_mut().item_spacing.y = 3.;
    ui.label(txt(label));
    let control = DragValue::new(v)
        .speed(if angle { 0.5 } else { 0.01 })
        .range(limits)
        .clamp_existing_to_range(false)
        .suffix(if angle { "°" } else { " m" })
        .custom_formatter(move |v, _| {
            if angle {
                format!("{v:.1}").replace('.', ",")
            } else {
                number(v)
            }
        })
        .custom_parser(|s| {
            s.trim()
                .replace(',', ".")
                .parse::<f64>()
                .ok()
                .filter(|v| v.is_finite())
        });
    let r = ui.add_sized([ui.available_width(), 29.], control);
    #[cfg(test)]
    ui.ctx()
        .data_mut(|d| d.insert_temp(Id::new(("Eingabe", label)), r.rect));
    r.changed()
}

/// UX-06 · Was in der Eigenschaftstabelle in diesem Bild passiert ist.
#[derive(Default)]
struct Stand {
    /// Eine Eingabe ist abgeschlossen: Enter, Feld verlassen, Ziehen beendet
    /// oder ein Schalter gedrückt. Dann wirkt der Wert ohne weiteren Knopf.
    fertig: bool,
}

/// Gruppenüberschrift der Eigenschaftstabelle.
fn gruppe(ui: &mut Ui, titel: &str) {
    ui.add_space(4.);
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 20.), Sense::hover());
    ui.painter()
        .text(r.left_center(), Align2::LEFT_CENTER, titel, sem(10.5), SUB);
    ui.painter()
        .hline(r.x_range(), r.bottom(), Stroke::new(1f32, EDGE));
}

/// Breite der Namensspalte.
fn namensspalte(ui: &Ui) -> f32 {
    (ui.available_width() * 0.44).clamp(92., 150.)
}

fn name_zelle(ui: &mut Ui, label: &str) {
    let (r, antwort) = ui.allocate_exact_size(vec2(namensspalte(ui), 28.), Sense::hover());
    let label = if r.width() < 138. && label == "Mitte ab Wandanfang" {
        antwort.on_hover_text(label);
        "Mitte ab Start"
    } else {
        label
    };
    ui.painter_at(r).text(
        r.left_center() + vec2(2., 0.),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(13.),
        SUB,
    );
}

/// Während einer Texteingabe bleibt der Modellwert bis Enter oder Tab unverändert.
/// DragValue würde ungültige Zahlen sonst still auf die nächste Grenze setzen.
pub(crate) fn eingabewert(s: &str, grenzen: &RangeInclusive<f64>) -> Option<f64> {
    s.trim().replace(',', ".").replace('−', "-").parse::<f64>().ok()
        .filter(|v| v.is_finite() && grenzen.contains(v))
}

// egui löst den Tastaturfokus bei Esc schon vor dem ersten Werkzeug.
// Die erste Taste verwirft ausschließlich den Text im aktiven Maßfeld.
// Sonst beendet dasselbe Esc auch die Bauteilauswahl im Grundriss.
fn massfeld() -> Id {
    Id::new("PLAN · aktives Maßfeld")
}

pub(crate) fn eingabe_abbrechen(c: &Context) {
    if !c.input(|i| i.key_pressed(Key::Escape)) {
        return;
    }
    let Some(feld) = c.data(|d| d.get_temp::<Id>(massfeld())) else { return };
    if c.memory(|m| m.had_focus_last_frame(feld)) {
        // Ein gelöschter Entwurf kann beim Fokuswechsel nicht nachträglich
        // von DragValue übernommen werden.
        c.data_mut(|d| {
            d.remove::<String>(feld);
            d.remove::<Id>(massfeld());
        });
        c.memory_mut(|m| m.surrender_focus(feld));
        c.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
    }
}

pub(crate) fn feldhinweis(ui: &mut Ui, r: &Response, grenzen: &RangeInclusive<f64>, einheit: &str) {
    if !r.has_focus() { return; }
    ui.data_mut(|d| d.insert_temp(massfeld(), r.id));
    let text = ui.data(|d| d.get_temp::<String>(r.id));
    if text.is_some_and(|s| eingabewert(&s, grenzen).is_none()) {
        ui.painter().rect_stroke(r.rect, 4, Stroke::new(1.5f32, RED), StrokeKind::Inside);
        ui.label(txt(format!("{} bis {} {einheit} eingeben. Esc verwirft den Entwurf.",
            grenzen.start(), grenzen.end()).replace('.', ",")).color(RED));
    }
}

/// Tabellenzeile mit Name links und direkt änderbarem Wert rechts.
fn zeile(
    ui: &mut Ui,
    label: &str,
    v: &mut f64,
    limits: RangeInclusive<f64>,
    angle: bool,
    st: &mut Stand,
) -> bool {
    let vorher = *v;
    let antwort = ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.;
        name_zelle(ui, label);
        let format = move |v:f64| if angle { format!("{v:.1}").replace('.', ",") } else { number(v) };
        let control = DragValue::new(v)
            .speed(if angle { 0.5 } else { 0.01 })
            .range(limits.clone())
            .update_while_editing(false)
            .clamp_existing_to_range(false)
            .suffix(if angle { "°" } else { " m" })
            .custom_formatter(move |v, _| format(v))
            .custom_parser(|s| {
                if s == format(vorher) { Some(vorher) } else { eingabewert(s, &limits) }
            });
        let r = ui.add_sized([ui.available_width(), 28.], control);
        #[cfg(test)]
        ui.ctx()
            .data_mut(|d| d.insert_temp(Id::new(("Eingabe", label)), r.rect));
        st.fertig |= r.drag_stopped() || r.lost_focus();
        r
    }).inner;
    feldhinweis(ui, &antwort, &limits, if angle { "°" } else { "m" });
    // DragValue meldet auch Änderungen am noch unbestätigten Text.
    // Nur ein neues Maß darf Achsen und Öffnungsenden neu berechnen.
    *v != vorher
}

/// Tabellenzeile mit einem Wert, der sich aus anderen ergibt.
fn wert(ui: &mut Ui, label: &str, text: String) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.;
        name_zelle(ui, label);
        ui.add(Label::new(RichText::new(text).size(13.).color(INK)).truncate());
    });
}

fn properties(ui: &mut Ui, item: &mut Item, doc: &Doc, st: &mut Stand) {
    ui.spacing_mut().item_spacing.y = 2.;
    if matches!(item.kind, Kind::Light | Kind::Air) {
        gruppe(ui, "LAGE");
        zeile(ui, "Position X", &mut item.a.x, -100_000.0..=100_000.0, false, st);
        zeile(ui, "Position Y", &mut item.a.y, -100_000.0..=100_000.0, false, st);
        item.b = item.a;
        return;
    }
    let mut length = item.a.dist(item.b);
    if item.kind.is_opening() {
        gruppe(ui, "ABMESSUNGEN");
        let wand = find(doc, item.host);
        let size = wand.map_or(1000., |w| w.a.dist(w.b));
        let mut center = wand.map_or(0., |w| item.opening_center(w));
        let mut changed = zeile(ui, "Breite", &mut length, 0.001..=size, false, st);
        zeile(ui, "Höhe", &mut item.height, 0.001..=1000.0, false, st);
        zeile(
            ui,
            if item.kind == Kind::Door {
                "Schwelle"
            } else {
                "Brüstung"
            },
            &mut item.sill,
            0.0..=1000.0,
            false,
            st,
        );
        if let Some(wall) = wand {
            gruppe(ui, "LAGE");
            changed |= zeile(ui, "Mitte ab Wandanfang", &mut center, 0.0..=size, false, st);
            wert(ui, "In Wand", format!("Nr. {} · {} m lang", wall.id, number(size)));
            if changed {
                item.set_opening_span(wall, center, length);
            }
        }
        if item.kind == Kind::Door {
            gruppe(ui, "ANSCHLAG");
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.;
                name_zelle(ui, "Band");
                if ui
                    .button("Band wechseln")
                    .on_hover_text("Bandpunkt wechseln, Öffnungsseite beibehalten")
                    .clicked()
                {
                    item.reverse_hinge();
                    st.fertig = true;
                }
            });
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.;
                name_zelle(ui, "Öffnungsseite");
                if ui
                    .button("Seite wechseln")
                    .on_hover_text("Öffnungsseite wechseln, Bandpunkt beibehalten")
                    .clicked()
                {
                    item.back_swing = !item.back_swing;
                    st.fertig = true;
                }
            });
            wert(
                ui,
                "Band bei",
                format!("X {} · Y {} m", number(item.a.x), number(item.a.y)),
            );
        }
        return;
    }
    let circle = item.kind == Kind::Circle;
    let delta = item.b - item.a;
    let mut angle = delta.y.atan2(delta.x).to_degrees();
    gruppe(ui, "ABMESSUNGEN");
    let mut changed = zeile(
        ui,
        if circle { "Radius" } else { "Länge" },
        &mut length,
        0.001..=300_000.0,
        false,
        st,
    );
    changed |= zeile(ui, "Winkel", &mut angle, -180.0..=180.0, true, st);
    if changed {
        let (s, c) = angle.to_radians().sin_cos();
        let clean = |x: f64| if x.abs() < 1e-12 { 0.0 } else { x };
        item.b = item.a + Pt::new(clean(c), clean(s)) * length;
    }
    if item.kind == Kind::Wall {
        zeile(ui, "Stärke", &mut item.thick, 0.001..=20.0, false, st);
        zeile(ui, "Höhe", &mut item.height, 0.001..=1000.0, false, st);
    }
    gruppe(ui, "LAGE");
    let start = item.a;
    let grenzen = -100_000.0..=100_000.0;
    let anfang = if circle { "Mitte" } else { "Start" };
    zeile(ui, &format!("{anfang} X"), &mut item.a.x, grenzen.clone(), false, st);
    zeile(ui, &format!("{anfang} Y"), &mut item.a.y, grenzen.clone(), false, st);
    if circle {
        if start != item.a {
            item.b = item.b + (item.a - start);
        }
    } else {
        zeile(ui, "Ende X", &mut item.b.x, grenzen.clone(), false, st);
        zeile(ui, "Ende Y", &mut item.b.y, grenzen, false, st);
    }
}

/// Befehle aus dem Menü „…“ der Eigenschaften.
enum Befehl {
    Aktion(Action),
    Duplizieren,
    Loeschen,
    Versatz,
    Verbinden,
}

fn button(ui: &mut Ui, label: &str, primary: bool) -> bool {
    let text = bold(label, 13.).color(if primary {
        WHITE
    } else if label == "Löschen" {
        RED
    } else {
        INK
    });
    let b = Button::new(text)
        .fill(if primary { crate::app::HAUPT } else { WHITE })
        .stroke(Stroke::new(1.0_f32, if primary { crate::app::HAUPT } else { EDGE }))
        .corner_radius(9);
    ui.add_sized([ui.available_width(), 32.], b).clicked()
}

// Für Öffnungen wird die nächste ausreichend breite freie Stelle auf derselben
// Wand gesucht. Eine Kopie darf weder das Original noch ein Nachbarfenster treffen.
fn duplicate(doc: &Doc, item: &Item) -> Result<Item, String> {
    let mut copy = item.clone();
    copy.id = 0;
    if !item.kind.is_opening() {
        let d = Pt::new(0.5, 0.5);
        copy.a = copy.a + d;
        copy.b = if matches!(copy.kind, Kind::Air | Kind::Light) {
            copy.a
        } else {
            copy.b + d
        };
        return Ok(copy);
    }
    let wall = find(doc, item.host).ok_or("Die Bezugswand fehlt.")?;
    let len = wall.a.dist(wall.b);
    let width = item.a.dist(item.b);
    let mid = wall.a.dist((item.a + item.b) * 0.5);
    let mut taken: Vec<_> = doc
        .items
        .iter()
        .filter(|i| i.host == wall.id)
        .map(|i| {
            let a = i.a.dist(wall.a);
            let b = i.b.dist(wall.a);
            (a.min(b), a.max(b))
        })
        .collect();
    taken.sort_by(|x, y| x.0.total_cmp(&y.0));
    let mut start = 0.0;
    let mut best = None;
    let mut distance = f64::INFINITY;
    for (end, next) in taken.into_iter().chain([(len, len)]) {
        let free = end - start - width;
        if free >= -1e-8 {
            let margin = (0.5 * free).clamp(0.0, 0.2);
            let x = if end <= mid {
                end - width - margin
            } else {
                start + margin
            };
            let d = (x + width / 2. - mid).abs();
            if d < distance {
                distance = d;
                best = Some(x);
            }
        }
        start = next;
    }
    let start = best.ok_or("Auf dieser Wand ist kein Platz für eine weitere Öffnung.")?;
    let axis = (wall.b - wall.a) * (1.0 / len);
    copy.a = wall.a + axis * start;
    copy.b = copy.a + axis * width;
    if (item.b.x - item.a.x) * axis.x + (item.b.y - item.a.y) * axis.y < 0. {
        std::mem::swap(&mut copy.a, &mut copy.b)
    }
    Ok(copy)
}

fn description(i: &Item) -> String {
    let point = |p: Pt| format!("{} / {}", number(p.x), number(p.y));
    let mut text = point(i.a);
    if matches!(i.kind, Kind::Light | Kind::Air) {
        return format!("{text} m");
    }
    text.push_str(&format!(" bis {} m", point(i.b)));
    let size = number(i.a.dist(i.b));
    match i.kind {
        Kind::Wall => text.push_str(&format!(
            "\n{size} m lang · {} m stark · {} m hoch",
            number(i.thick),
            number(i.height)
        )),
        Kind::Window | Kind::Door => text.push_str(&format!(
            "\nWand {} · {size} × {} m\n{} {} m",
            i.host,
            number(i.height),
            if i.kind == Kind::Window {
                "Brüstung"
            } else {
                "Schwelle"
            },
            number(i.sill)
        )),
        Kind::Circle => text.push_str(&format!("\nRadius {size} m")),
        _ => text.push_str(&format!("\nLänge {size} m")),
    }
    if i.kind == Kind::Door {
        text.push_str(&format!(
            "\nBand bei A · geöffnet bis {} m",
            point(i.leaf())
        ))
    }
    text
}

fn differences(before: &Doc, after: &Doc) -> Vec<(Option<Item>, Option<Item>)> {
    let old: HashMap<_, _> = before.items.iter().map(|i| (i.id, i)).collect();
    let new: HashMap<_, _> = after.items.iter().map(|i| (i.id, i)).collect();
    let mut list = Vec::new();
    for i in &after.items {
        let earlier = old.get(&i.id).copied();
        if earlier != Some(i) {
            list.push((earlier.cloned(), Some(i.clone())));
        }
    }
    for i in &before.items {
        if !new.contains_key(&i.id) {
            list.push((Some(i.clone()), None));
        }
    }
    list
}

/// UX-06 · Eine geänderte Zeile für die Vorschlagskarte des Agenten.
pub(crate) struct Aenderung {
    pub(crate) titel: String,
    pub(crate) vorher: Option<String>,
    pub(crate) nachher: Option<String>,
}

/// Bauteile, die sich zwischen zwei Planständen unterscheiden, als Text.
pub(crate) fn aenderungen(before: &Doc, after: &Doc) -> Vec<Aenderung> {
    differences(before, after)
        .into_iter()
        .filter_map(|(alt, neu)| {
            let i = neu.as_ref().or(alt.as_ref())?;
            let art = match (&alt, &neu) {
                (None, _) => "neu",
                (_, None) => "entfällt",
                _ => "geändert",
            };
            Some(Aenderung {
                titel: format!("{} {} · {art}", name(i.kind), i.id),
                vorher: alt.as_ref().map(description),
                nachher: neu.as_ref().map(description),
            })
        })
        .collect()
}

fn change_value(ui: &mut Ui, title: &str, i: &Item, color: Color32) {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 2.;
        ui.label(bold(format!("{title} · {}", name(i.kind)), 12.).color(color));
        ui.label(txt(description(i)));
    });
}

impl Plan {
    pub fn inspector(&mut self, ui: &mut Ui) {
        ui.spacing_mut().item_spacing = vec2(8., 8.);
        // UX-06: „Trimmen und verbinden“ steht am Rechtsklick, im Menü „…“
        // der Linie und in der Befehlssuche (Z), nicht mehr als großer Knopf.
        if self.proposal.is_some() {
            self.review_panel(ui);
        } else if self.tool != Tool::Select || self.edit.is_none() {
            self.tool_panel(ui);
        } else {
            self.object_panel(ui, false);
        }
    }

    fn object_panel(&mut self, ui: &mut Ui, review: bool) {
        let Some(mut item) = self.edit.clone() else {
            return;
        };
        let id = item.id;
        let doc = if review {
            let Some(pr) = &self.proposal else { return };
            if self.swap || find(&self.doc, id) == find(&pr.next, id) {
                return;
            }
            &pr.next
        } else {
            &self.doc
        };
        let Some(base) = find(doc, id).cloned() else { return };
        if item.kind != base.kind {
            item = base.clone();
        }
        // Kopf: Bauteil, Nummer und rechts das Menü für seltene Befehle.
        let mut befehl = None;
        ui.horizontal(|ui| {
            ui.label(bold(name(item.kind), 17.));
            ui.label(txt(format!("Nr. {id}")));
            if !review {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    befehl = self.bauteilmenue(ui, &item);
                });
            }
        });
        if !review {
            if let Some(path) = self.book.object_path(&self.doc, id) {
                if ui
                    .add(
                        Button::new(RichText::new(&path).size(12.).color(TEAL))
                            .frame(false)
                            .truncate(),
                    )
                    .on_hover_text(&path)
                    .clicked()
                {
                    self.open_structure();
                    return;
                }
            }
        }
        if let Some(label) = self.book.types.label(id) {
            ui.label(bold(label, 13.).color(TEAL));
        }
        let rollen = !review && self.rahmen.cae.rollen && self.daten_sichtbar(ui.ctx()) && item.kind == Kind::Wall;
        if rollen {
            let key = crate::tragangaben::wand(&self.book, id);
            ui.label(bold(format!("W{id} · {}", self.book.level_name(self.book.index())), 14.));
            ui.label(txt(format!("Aufbau · {}", crate::tragangaben::wandkern(&self.book, id))));
            if let Some(material) = self.tragmaterial(&key) {
                ui.label(txt(format!("Tragwerk · {material}")).color(SUB));
            }
            ui.horizontal_wrapped(|ui| {
                if ui.button("Wandaufbau").clicked() {
                    self.open_detail(id);
                }
                if ui.button("Material im Tragwerk").clicked() {
                    self.tragmaterial_zeigen(&key);
                }
            });
            if let Some(a) = crate::tragangaben::eigenschaften(ui, &self.book, &key) {
                self.tragangabe_auftrag(&a);
                return;
            }
            ui.label(txt("Die Rolle allein bestätigt das Tragsystem nicht.").color(SUB));
            if self.hat_rueckweg() && ui.button("Zurück zum Modellort").on_hover_text("Alt + ←").clicked() {
                self.letzte_auswahl();
                return;
            }
            ui.separator();
        }
        let mut st = Stand::default();
        let doc = match &self.proposal {
            Some(pr) if review => &pr.next,
            _ => &self.doc,
        };
        ui.push_id(("parameter", id, review), |ui| {
            properties(ui, &mut item, doc, &mut st)
        });
        let changed = item != base;
        if item.kind.is_opening() {
            let a = item.a.dist(item.b) * item.height;
            wert(ui, "Rohbauöffnung", format!("{} m²", number(a)));
            if changed {
                let vorher = base.a.dist(base.b) * base.height;
                ui.label(txt(format!("Entwurf · bisher {} m² · Änderung {} m²",number(vorher),number(a-vorher))).color(TEAL));
            }
        }
        self.edit = Some(item.clone());
        // UX-06: Der Wert wirkt mit Enter, beim Verlassen des Feldes oder am
        // Ende des Ziehens. Ein eigener Knopf „Anwenden“ entfällt.
        if changed && st.fertig {
            if review {
                self.update_proposal_item();
            } else if !self.execute(&[Op::Set { item }]) {
                // Abgelehnte Werte nicht stehen lassen. Der Hinweis nennt den Grund.
                self.edit = Some(base);
            }
            return;
        }
        if review {
            ui.add_space(2.);
            ui.label(txt("Änderungen gelten zuerst nur für den Vorschlag."));
            return;
        }
        if item.kind==Kind::Wall || item.kind.is_opening(){
            ui.horizontal_wrapped(|ui|{
                for (titel,aktion) in [("Folgen",Action::Impact),("Preisbasis",Action::Costs),("Varianten",Action::Entscheidungen)]{
                    if ui.small_button(titel).clicked(){befehl=Some(Befehl::Aktion(aktion));}
                }
            });
        }
        match befehl {
            Some(Befehl::Aktion(action)) => {
                self.run_entry_action(action);
                return;
            }
            Some(Befehl::Verbinden) => {
                self.open_join();
                return;
            }
            Some(Befehl::Versatz) => {
                self.open_offset();
                return;
            }
            Some(Befehl::Loeschen) => {
                self.execute(&[Op::Delete { id }]);
                return;
            }
            Some(Befehl::Duplizieren) => {
                match duplicate(&self.doc, &item) {
                    Err(e) => self.note(e, true),
                    // BIM-14: Die Kopie übernimmt Bauart, Anschlag und Verschattung.
                    Ok(item) => {
                        if self.oeffnung_duplizieren(id, item) {
                            self.select(self.doc.items.last().map(|i| i.id));
                        }
                    }
                }
                return;
            }
            None => {}
        }
        // BIM-14: Bauart, Anschlag, Teilung, Rahmen und Verschattung.
        if !changed && item.kind.is_opening() {
            self.oeffnung_eigenschaften(ui, id);
        }
        // BIM-18: Befund, Nischen und Schäden der Bestandswand.
        if !changed && item.kind == Kind::Wall {
            self.bestand_eigenschaften(ui, id);
            // STR-01: Tragfunktion mit Quelle.
            let key = crate::tragangaben::wand(&self.book, id);
            if !rollen {
                if let Some(a) = crate::tragangaben::eigenschaften(ui, &self.book, &key) {
                    self.tragangabe_auftrag(&a);
                }
            }
            // STR-10: Werte aus dem Probelauf, solange sie zum Modell passen.
            self.tragwerkslauf_eigenschaften(ui, &key);
            // STR-12: Dasselbe Bauteil im Arbeitsbereich „Tragwerk“.
            if ui.button("Im Tragwerk zeigen").clicked() {
                self.tragwerk_zeigen();
            }
        }
        // KI-09: Abgleich mit Messungen und offene Lücken im Bestand.
        if !changed {
            self.bestandspruefung_eigenschaften(ui, id);
        }
        // Die fachlich nächsten Schritte am gespeicherten Bauteil.
        if !changed && matches!(item.kind, Kind::Wall | Kind::Door | Kind::Window) {
            gruppe(ui, "NÄCHSTE SCHRITTE");
            ui.add_space(4.);
            self.model_actions(ui);
        }
    }

    /// „…“ im Kopf der Eigenschaften: alles, was man selten braucht.
    fn bauteilmenue(&mut self, ui: &mut Ui, item: &Item) -> Option<Befehl> {
        let id = item.id;
        let folgen = self.impact_label(id);
        let anhang = self.doc.items.iter().filter(|i| i.host == id).count();
        let mut wahl = None;
        let mut linked = self.linked;
        let r = ui
            .menu_button(bold("…", 15.), |ui| {
                ui.set_min_width(236.);
                let mut punkt = |ui: &mut Ui, text: &str, b: Befehl| {
                    if ui.button(text).clicked() {
                        ui.close_menu();
                        wahl = Some(b);
                    }
                };
                punkt(ui, "Duplizieren", Befehl::Duplizieren);
                if item.kind.is_opening() {
                    punkt(ui, "Am Bauteil …", Befehl::Aktion(Action::EditGrips));
                }
                if item.kind == Kind::Window {
                    punkt(ui, "Fensterfamilie …", Befehl::Aktion(Action::WindowFamilies));
                }
                punkt(ui, "Umformen …", Befehl::Aktion(Action::Reshape));
                if item.kind == Kind::Line {
                    punkt(ui, "Versatz …     O", Befehl::Versatz);
                    punkt(ui, "Trimmen und verbinden …     Z", Befehl::Verbinden);
                }
                ui.separator();
                if crate::aufmass::belege::supports(item.kind) {
                    punkt(ui, "Quellen …", Befehl::Aktion(Action::Sources));
                }
                if item.kind == Kind::Wall || item.kind.is_opening() {
                    punkt(ui, folgen, Befehl::Aktion(Action::Impact));
                    punkt(ui,"Kosten und Preisabdeckung",Befehl::Aktion(Action::Costs));
                    punkt(ui,"Folgen und Varianten",Befehl::Aktion(Action::Entscheidungen));
                }
                if item.kind == Kind::Wall {
                    ui.checkbox(&mut linked, "Wandanschlüsse mitziehen")
                        .on_hover_text("Beim Ändern einer Wand bleiben direkt angeschlossene Wände verbunden. Gilt auch für Vorschläge des Agenten.");
                }
                let text = match anhang {
                    0 => "Löschen".to_owned(),
                    1 => "Löschen mit 1 Öffnung".to_owned(),
                    n => format!("Löschen mit {n} Öffnungen"),
                };
                punkt(ui, &text, Befehl::Loeschen);
            })
            .response
            .on_hover_text("Weitere Befehle zu diesem Bauteil");
        #[cfg(test)]
        ui.ctx()
            .data_mut(|d| d.insert_temp(Id::new("Bauteilmenü"), r.rect));
        let _ = r;
        self.linked = linked;
        wahl
    }

    pub(crate) fn update_proposal_item(&mut self) -> bool {
        if self.swap {
            return false;
        }
        let Some(pr) = self.proposal.as_mut() else {
            return false;
        };
        let Some(item) = self.edit.clone() else {
            return true;
        };
        let id = item.id;
        let current = find(&pr.next, id);
        if current.is_none() || current == Some(&item) || current == find(&self.doc, id) {
            return true;
        }
        match crate::anschluss::apply(&pr.next, &[Op::Set { item }], self.linked) {
            Ok(next) => {
                pr.next = next;
                pr.altered = true;
                self.select(Some(id));
                true
            }
            Err(error) => {
                self.note(error, true);
                false
            }
        }
    }

    fn review_panel(&mut self, ui: &mut Ui) {
        // Die beiden Entscheidungen bleiben auch beim Scrollen der Liste im Bild.
        let (space, _) = ui.allocate_exact_size(vec2(ui.available_width(), 36.), Sense::hover());
        let bar = space.translate(vec2(0., (ui.clip_rect().top() + 3. - space.top()).max(0.)));
        ui.painter().rect_filled(bar.expand(3.), 0, WHITE);
        let mut actions = ui.new_child(
            UiBuilder::new()
                .max_rect(bar)
                .layout(Layout::top_down(Align::Min)),
        );
        let mut accept = false;
        let mut discard = false;
        actions.columns(2, |cols| {
            discard = button(&mut cols[0], "Verwerfen", false);
            accept = cols[1]
                .add_enabled_ui(!self.swap, |ui| button(ui, "Übernehmen", true))
                .inner;
        });
        if discard {
            self.resolve(false);
            return;
        }
        if accept && self.update_proposal_item() {
            self.resolve(true);
            return;
        }

        ui.scope(|ui| {
            let mut clip = ui.clip_rect();
            clip.min.y = clip.min.y.max(bar.bottom() + 2.);
            ui.set_clip_rect(clip);
            let Some(pr) = &self.proposal else { return };
            let list = differences(&self.doc, &pr.next);
            header(
                ui,
                "Vorschlag",
                if pr.altered {
                    "Angepasst"
                } else {
                    "Zur Prüfung"
                },
            );
            ui.label(RichText::new(&pr.request).size(13.).color(SUB));
            if let Some(info) = &pr.scope_info {
                ui.label(RichText::new(info).size(12.).color(TEAL));
            }
            if self.swap {
                ui.label(bold("Vorher · schreibgeschützt", 13.).color(TEAL));
            }
            if list.is_empty() {
                ui.label(txt("Die beiden Planstände stimmen überein."));
            }
            for (old, new) in &list {
                let Some(i) = new.as_ref().or(old.as_ref()) else {
                    continue;
                };
                let (state, color) = match (old, new) {
                    (None, _) => ("Neu", TEAL),
                    (_, None) => ("Gelöscht", RED),
                    _ => ("Geändert", TEAL),
                };
                ui.separator();
                let active = self.sel == Some(i.id);
                let label = format!("{} {}   ·   {state}", name(i.kind), i.id);
                let editable = new.is_some() && !self.swap;
                let selected = if editable {
                    let mut b = Button::new(bold(label, 13.).color(color)).corner_radius(9);
                    if active {
                        b = b.fill(SOFT).stroke(Stroke::NONE);
                    }
                    ui.add_sized([ui.available_width(), 27.], b)
                        .on_hover_text("Im Vorschlag bearbeiten")
                        .clicked()
                } else {
                    ui.label(bold(label, 13.).color(color));
                    false
                };
                if selected && !active && self.update_proposal_item() {
                    self.select(Some(i.id));
                }
                if let Some(before) = old {
                    change_value(ui, "Vorher", before, SUB);
                }
                if let Some(after) = new {
                    change_value(ui, "Nachher", after, TEAL);
                }
                if editable && self.sel == Some(i.id) {
                    ui.add_space(1.);
                    self.object_panel(ui, true);
                }
            }
            if let Some(pr) = &self.proposal {
                ui.separator();
                ui.collapsing("Originalbefehle (JSON)", |ui| {
                    if pr.altered {
                        ui.label(txt(
                            "Die folgenden Befehle zeigen den Stand vor deinen Anpassungen.",
                        ));
                    }
                    ui.add(
                        Label::new(RichText::new(&pr.original).monospace().size(11.))
                            .wrap()
                            .selectable(true),
                    );
                });
            }
        });
    }
}
