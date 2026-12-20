//! Typleiste am Werkzeug und Typliste mit Suche und Schnittvorschau.
use super::{werkzeug_kind, Bezug, Hoehe, Ziel};
use crate::{
    app::{bold, find, name, txt, Plan, Tool, EDGE, INK, PAPER, RED, SOFT, SUB, TEAL, WHITE},
    kern::Kind,
    typen::zeichnen::Eintrag,
};
use eframe::egui::*;

fn mm(v: f64) -> String {
    format!("{v:.0}")
}
fn masse(e: &Eintrag) -> String {
    match e.kind {
        Kind::Wall => format!("{} mm", mm(e.gesamt())),
        Kind::Door => format!("{} × {} mm", mm(e.mm[0]), mm(e.mm[1])),
        _ => format!("{} × {} mm · Brüstung {}", mm(e.mm[0]), mm(e.mm[1]), mm(e.mm[2])),
    }
}
fn farbe(name: &str, ix: usize) -> Color32 {
    let n = name.to_lowercase();
    if n.contains("putz") {
        Color32::from_rgb(232, 230, 224)
    } else if n.contains("wolle") || n.contains("dämm") || n.contains("faser") {
        Color32::from_rgb(244, 222, 140)
    } else if n.contains("ziegel") || n.contains("mauer") {
        Color32::from_rgb(201, 120, 92)
    } else if n.contains("beton") {
        Color32::from_rgb(170, 176, 184)
    } else if n.contains("holz") || n.contains("clt") {
        Color32::from_rgb(196, 160, 112)
    } else {
        [SOFT, Color32::from_rgb(208, 218, 228)][ix % 2]
    }
}

/// Kleine Schnittvorschau: Schichten mit Dicke oder Öffnungsumriss.
pub(crate) fn schnitt(ui: &mut Ui, e: Option<&Eintrag>, size: Vec2) -> Response {
    let (r, resp) = ui.allocate_exact_size(size, Sense::hover());
    let p = ui.painter_at(r);
    p.rect_filled(r, 2, WHITE);
    let Some(e) = e else {
        p.text(r.center(), Align2::CENTER_CENTER, "frei", FontId::proportional(10.), SUB);
        p.rect_stroke(r, 2, Stroke::new(1f32, EDGE), StrokeKind::Inside);
        return resp;
    };
    if e.kind == Kind::Wall {
        let total: f64 = e.schichten.iter().map(|s| s.1).sum::<f64>().max(1.);
        let mut x = r.left();
        for (n, (titel, d)) in e.schichten.iter().enumerate() {
            let w = (*d / total) as f32 * r.width();
            let s = Rect::from_min_max(pos2(x, r.top()), pos2(x + w, r.bottom()));
            p.rect_filled(s, 0, farbe(titel, n));
            p.vline(x + w, r.y_range(), Stroke::new(1f32, INK.gamma_multiply(0.45)));
            x += w;
        }
    } else {
        let k = (r.height() - 4.) / (e.mm[1] + e.mm[2]).max(1.) as f32;
        let w = (e.mm[0] as f32 * k).min(r.width() - 4.);
        let h = e.mm[1] as f32 * k;
        let unten = r.bottom() - 2. - e.mm[2] as f32 * k;
        let o = Rect::from_min_max(pos2(r.center().x - w / 2., unten - h), pos2(r.center().x + w / 2., unten));
        p.rect_filled(o, 1, SOFT);
        p.rect_stroke(o, 1, Stroke::new(1.2f32, TEAL), StrokeKind::Inside);
        p.hline(r.x_range(), r.bottom() - 2., Stroke::new(1f32, SUB));
    }
    p.rect_stroke(r, 2, Stroke::new(1f32, EDGE), StrokeKind::Inside);
    let hinweis = e
        .schichten
        .iter()
        .map(|(n, d)| format!("{n} · {} mm", mm(*d)))
        .collect::<Vec<_>>()
        .join("\n");
    if hinweis.is_empty() {
        resp
    } else {
        resp.on_hover_text(format!("{}\n{hinweis}\nGesamt {}", e.name, masse(e)))
    }
}

fn geschoss_name(p: &Plan, ix: usize) -> String {
    p.book.level_name(ix)
}

/// Typ, Schnittvorschau und Bezug für ein Werkzeug. Bei der Auswahl zeigt
/// die Leiste den Typ des gewählten Bauteils mit „Typ ändern …“.
pub fn leiste(ui: &mut Ui, p: &mut Plan, werkzeug: Tool) {
    // BIM-12: Deckentypen für Deckenwerkzeug und gewählte Decke.
    // CAD-13: Stützen- und Trägertypen.
    if crate::stuetze::bedienung::leiste(ui, p, werkzeug) {
        return;
    }
    if crate::platte::decke::dialog::leiste(ui, p, werkzeug) {
        return;
    }
    // BIM-16: Treppentypen, Form und Laufmaße beim Treppenwerkzeug.
    if crate::treppe::werkzeug::typleiste(ui, p, werkzeug) {
        return;
    }
    let Some(kind) = werkzeug_kind(werkzeug) else {
        auswahl(ui, p, werkzeug);
        return;
    };
    let mut v = p.zeichenvorgabe(kind);
    let e = v.typ.and_then(|t| p.book.types.eintrag(t));
    ui.horizontal(|ui| {
        ui.label(txt("Typ"));
        let text = e
            .as_ref()
            .map_or("Ohne Typ · freie Maße".to_string(), |e| {
                format!("{} · {}", e.name, masse(e))
            });
        let r = ui
            .add(Button::new(bold(text, 12.5)).truncate().min_size(vec2(120., 26.)))
            .on_hover_text("Typliste öffnen · Leertaste, beim Wandzug auch T");
        #[cfg(test)]
        ui.ctx()
            .data_mut(|d| d.insert_temp(Id::new(("Typwahl", "Typ")), r.rect));
        if r.clicked() {
            p.typliste_oeffnen(Ziel::Werkzeug(kind), Some(r.rect.left_bottom()));
        }
        schnitt(ui, e.as_ref(), vec2(56., 18.));
    });
    if kind != Kind::Wall {
        return;
    }
    let vorher = v.clone();
    ui.horizontal_wrapped(|ui| {
        ui.label(txt("Linie"));
        ComboBox::from_id_salt("typwahl-bezug")
            .width(104.)
            .selected_text(v.bezug.titel())
            .show_ui(ui, |ui| {
                for b in Bezug::ALLE {
                    ui.selectable_value(&mut v.bezug, b, b.titel());
                }
            });
        ui.label(txt("OK"));
        let aktiv = p.book.index();
        ComboBox::from_id_salt("typwahl-hoehe")
            .width(132.)
            .selected_text(v.hoehe.titel())
            .show_ui(ui, |ui| {
                let fest = Hoehe::Fest {
                    mm: (p.height * 1000.).round(),
                };
                let bis = Hoehe::Bis {
                    geschoss: (aktiv + 1).min(p.book.house.as_ref().map_or(0, |h| h.levels.len() - 1)),
                    versatz_mm: 0.,
                };
                for h in [Hoehe::Geschoss, Hoehe::Typ, fest, bis] {
                    let an = std::mem::discriminant(&v.hoehe) == std::mem::discriminant(&h);
                    if ui.selectable_label(an, h.titel()).clicked() && !an {
                        v.hoehe = h;
                    }
                }
            });
        match &mut v.hoehe {
            Hoehe::Fest { mm } => {
                ui.add(DragValue::new(mm).speed(5.).range(10.0..=100_000.).suffix(" mm"));
            }
            Hoehe::Bis {
                geschoss,
                versatz_mm,
            } => {
                let n = p.book.house.as_ref().map_or(1, |h| h.levels.len());
                ComboBox::from_id_salt("typwahl-geschoss")
                    .width(96.)
                    .selected_text(geschoss_name(p, *geschoss))
                    .show_ui(ui, |ui| {
                        for ix in 0..n {
                            ui.selectable_value(geschoss, ix, geschoss_name(p, ix));
                        }
                    });
                ui.add(DragValue::new(versatz_mm).speed(5.).range(-100_000.0..=100_000.).suffix(" mm"))
                    .on_hover_text("Versatz der Oberkante zur Rohbauoberkante des Bezugsgeschosses");
            }
            _ => {}
        }
    });
    let unterkante = format!("UK · {} ± 0", geschoss_name(p, p.book.index()));
    let oberkante = match super::zeichnen::wandhoehe(p, &v) {
        Ok(h) => (format!("Höhe {}", mm(h * 1000.)), SUB),
        Err(e) => (e, RED),
    };
    ui.horizontal_wrapped(|ui| {
        ui.label(txt(unterkante).size(12.).color(SUB));
        ui.label(txt(oberkante.0).size(12.).color(oberkante.1));
    });
    if v != vorher {
        p.vorgabe_aendern(v);
    }
}

fn auswahl(ui: &mut Ui, p: &mut Plan, werkzeug: Tool) {
    if werkzeug != Tool::Select {
        return;
    }
    let Some(i) = p.sel.and_then(|id| find(&p.doc, id)).filter(|i| {
        matches!(i.kind, Kind::Wall | Kind::Door | Kind::Window)
    }) else {
        return;
    };
    let id = i.id;
    let e = p.book.types.quelle(id).and_then(|t| p.book.types.eintrag(t));
    ui.horizontal(|ui| {
        ui.label(txt("Typ"));
        ui.label(bold(e.as_ref().map_or("Ohne Typ", |e| e.name.as_str()), 12.5));
        schnitt(ui, e.as_ref(), vec2(56., 18.));
        let r = ui.button("Typ ändern …");
        if r.clicked() {
            p.typliste_oeffnen(Ziel::Bauteil(id), Some(r.rect.left_bottom()));
        }
    });
}

/// Je Bild vor den Kurzbefehlen. Leertaste öffnet die Typliste, beim
/// begonnenen Wandzug auch T. Sonst bleibt T das Türwerkzeug.
pub fn tasten(c: &Context, p: &mut Plan) {
    p.typwahl_abgleichen();
    // UX-05: Esc bei offener Typliste schließt nur die Liste. Ohne das
    // beendete dieselbe Taste danach auch das Werkzeug.
    if p.types.wahl.offen() && c.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
        p.types.wahl.liste = None;
        p.types.wahl.tragwerk = None;
        return;
    }
    // UX-05: Beim Stützenwerkzeug öffnet die Leertaste die Stützen- bzw. Trägertypen.
    if p.stuetze_aktiv() {
        if !p.types.wahl.offen()
            && p.proposal.is_none()
            && p.stuetze.eingabe.is_empty()
            && !c.wants_keyboard_input()
            && c.memory(|m| m.top_modal_layer().is_none())
            && c.input_mut(|i| {
                let an = i.consume_key(Modifiers::NONE, Key::Space);
                if an {
                    i.events.retain(|e| !matches!(e, Event::Text(s) if s == " "));
                }
                an
            })
        {
            let pos = c.pointer_hover_pos().map(|q| q + vec2(14., 14.));
            super::tragwerk::oeffnen(p, pos);
        }
        return;
    }
    let Some(kind) = werkzeug_kind(p.tool) else {
        return;
    };
    if p.types.wahl.vorgabe(kind).typ.is_some() {
        p.typmasse_uebernehmen(kind);
    }
    if p.types.wahl.offen()
        || p.proposal.is_some()
        || p.types.open
        || p.perspective
        || p.section.open
        || p.ng.open
        || p.st.open
        || p.out.open
        || p.tech.open
        || p.masse.offen.is_some()
        || p.eingabe_aktiv()
        || c.wants_keyboard_input()
        || c.memory(|m| m.top_modal_layer().is_some())
    {
        return;
    }
    let mut taste = None;
    c.input_mut(|i| {
        if i.consume_key(Modifiers::NONE, Key::Space) {
            taste = Some(" ");
        } else if kind == Kind::Wall
            && p.anchor.is_some()
            && i.consume_key(Modifiers::NONE, Key::T)
        {
            taste = Some("t");
        } else if kind == Kind::Door && i.consume_key(Modifiers::NONE, Key::T) {
            // UX-05: Bei Tür und Fenster gehört die Leertaste dem Anschlag
            // (BIM-14). Die Werkzeugtaste ein zweites Mal öffnet die Typliste.
            taste = Some("t");
        } else if kind == Kind::Window && i.consume_key(Modifiers::NONE, Key::F) {
            taste = Some("f");
        }
        if let Some(t) = taste {
            i.events
                .retain(|e| !matches!(e, Event::Text(s) if s.eq_ignore_ascii_case(t)));
        }
    });
    if taste.is_some() {
        let pos = c.pointer_hover_pos().map(|q| q + vec2(14., 14.));
        p.typliste_oeffnen(Ziel::Werkzeug(kind), pos);
    }
}

/// Zeichnet die geöffnete Typliste. Esc schließt, Pfeiltasten und Enter wählen.
pub fn fenster(c: &Context, p: &mut Plan) {
    // UX-05: Typliste des Stützenwerkzeugs.
    super::tragwerk::fenster(c, p);
    let Some(mut l) = p.types.wahl.liste.take() else {
        return;
    };
    let kind = match l.ziel {
        Ziel::Werkzeug(k) => Some(k),
        Ziel::Bauteil(id) => find(&p.doc, id).map(|i| i.kind),
    };
    let Some(kind) = kind else {
        return;
    };
    let titel = match l.ziel {
        Ziel::Werkzeug(k) => format!("{}typ beim Zeichnen", name(k)),
        Ziel::Bauteil(id) => format!("Typ ändern · {} {id}", name(kind)),
    };
    let jetzt = match l.ziel {
        Ziel::Werkzeug(k) => p.types.wahl.vorgabe(k).typ,
        Ziel::Bauteil(id) => p.book.types.quelle(id),
    };
    let mut liste: Vec<Eintrag> = p
        .book
        .types
        .eintraege(kind)
        .into_iter()
        .filter(|e| e.passt(&l.suche))
        .collect();
    // UX-05: Treffer im Namen vor Treffern in den Schichten. Sonst landet
    // bei „innen“ die Außenwand mit Innenputz oben und Enter wählt sie.
    let suche = l.suche.to_lowercase();
    liste.sort_by_key(|e| {
        let name = e.name.to_lowercase();
        !suche.split_whitespace().all(|w| name.contains(w))
    });
    // Zeile 0 ist „Ohne Typ“.
    let zeilen = liste.len() + 1;
    l.markiert = l.markiert.min(zeilen - 1);
    let mut wahl: Option<Option<u32>> = None;
    let mut schliessen = false;
    let mut bearbeiten = false;
    c.input(|i| {
        if i.key_pressed(Key::Escape) {
            schliessen = true;
        }
        if i.key_pressed(Key::ArrowDown) {
            l.markiert = (l.markiert + 1).min(zeilen - 1);
        }
        if i.key_pressed(Key::ArrowUp) {
            l.markiert = l.markiert.saturating_sub(1);
        }
        if i.key_pressed(Key::Enter) {
            wahl = Some(if l.markiert == 0 {
                None
            } else {
                Some(liste[l.markiert - 1].id)
            });
        }
    });
    let start = l.pos.unwrap_or_else(|| c.screen_rect().center() - vec2(170., 160.));
    let max = c.screen_rect().max - vec2(350., 380.);
    let pos = pos2(start.x.min(max.x).max(4.), start.y.min(max.y).max(4.));
    let antwort = Area::new(Id::new("Typwahl"))
        .order(Order::Foreground)
        .fixed_pos(pos)
        .show(c, |ui| {
            Frame::popup(ui.style()).fill(WHITE).show(ui, |ui| {
                ui.set_width(330.);
                ui.label(bold(&titel, 14.));
                let r = ui.add(
                    TextEdit::singleline(&mut l.suche)
                        .hint_text("Typ suchen · Name, Baustoff, Dicke")
                        .desired_width(f32::INFINITY),
                );
                if l.neu {
                    r.request_focus();
                    l.neu = false;
                }
                if r.changed() {
                    l.markiert = usize::from(!liste.is_empty() && !l.suche.trim().is_empty());
                }
                ui.add_space(2.);
                ScrollArea::vertical().max_height(280.).show(ui, |ui| {
                    let mut zeile = |ui: &mut Ui, n: usize, e: Option<&Eintrag>| {
                        let an = e.map(|e| e.id) == jetzt;
                        let (r, resp) =
                            ui.allocate_exact_size(vec2(ui.available_width(), 38.), Sense::click());
                        let fill = if n == l.markiert {
                            SOFT
                        } else if resp.hovered() {
                            PAPER
                        } else {
                            WHITE
                        };
                        ui.painter().rect_filled(r, 6, fill);
                        if an {
                            ui.painter().vline(r.left() + 2., r.shrink(6.).y_range(), Stroke::new(3f32, TEAL));
                        }
                        let titel = e.map_or("Ohne Typ · freie Maße", |e| e.name.as_str());
                        ui.painter().text(r.left_top() + vec2(10., 5.), Align2::LEFT_TOP, titel, crate::app::sem(12.5), INK);
                        let unter = e.map_or("Maße aus dem Werkzeug".to_string(), masse);
                        ui.painter().text(r.left_top() + vec2(10., 21.), Align2::LEFT_TOP, unter, FontId::proportional(11.5), SUB);
                        let vorschau = Rect::from_min_size(r.right_top() + vec2(-74., 9.), vec2(64., 20.));
                        let mut kind_ui = ui.new_child(UiBuilder::new().max_rect(vorschau));
                        schnitt(&mut kind_ui, e, vorschau.size());
                        #[cfg(test)]
                        ui.ctx().data_mut(|d| {
                            d.insert_temp(Id::new(("Typwahl", titel.to_string())), r)
                        });
                        if resp.clicked() {
                            wahl = Some(e.map(|e| e.id));
                        }
                    };
                    zeile(ui, 0, None);
                    for (n, e) in liste.iter().enumerate() {
                        zeile(ui, n + 1, Some(e));
                    }
                    if liste.is_empty() {
                        ui.label(txt(if l.suche.trim().is_empty() {
                            "Im Projekt gibt es noch keine Typen dieser Klasse."
                        } else {
                            "Kein Typ passt zur Suche."
                        }).size(12.).color(SUB));
                    }
                });
                ui.separator();
                ui.horizontal(|ui| {
                    if ui.button("Bauteiltypen bearbeiten …").clicked() {
                        bearbeiten = true;
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button("Schließen").clicked() {
                            schliessen = true;
                        }
                    });
                });
            });
        });
    let rect = antwort.response.rect;
    if c.input(|i| i.pointer.any_pressed())
        && c.pointer_interact_pos().is_some_and(|q| !rect.contains(q))
    {
        schliessen = true;
    }
    if let Some(typ) = wahl {
        match l.ziel {
            Ziel::Werkzeug(k) => {
                p.typ_waehlen(k, typ);
                let text = typ
                    .and_then(|t| p.book.types.eintrag(t))
                    .map_or(format!("{} ohne Typ zeichnen.", name(k)), |e| {
                        format!("{} · {} zeichnen.", e.name, masse(&e))
                    });
                p.note(text, false);
            }
            Ziel::Bauteil(id) => match p.typ_wechseln(id, typ) {
                Ok(()) => p.note("Typ geändert. Strg+Z nimmt den Wechsel zurück.", false),
                Err(e) => {
                    p.note(e, true);
                    p.types.wahl.liste = Some(l);
                    return;
                }
            },
        }
        return;
    }
    if bearbeiten {
        if kind == Kind::Wall {
            p.open_wall_types(jetzt);
        } else {
            p.open_types();
        }
        return;
    }
    if !schliessen {
        p.types.wahl.liste = Some(l);
    }
}
