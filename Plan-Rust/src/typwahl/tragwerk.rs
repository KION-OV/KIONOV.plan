//! UX-05 · Typliste für Stützen und Träger. Beim Stützenwerkzeug öffnet die
//! Leertaste dieselbe Art Liste wie bei Wand, Tür und Fenster: Suche,
//! Pfeiltasten, Enter oder Klick. Gewählt wird der Typ der aktiven Art
//! (Stütze, im Modus Träger der Trägertyp). Die Wahl gilt für das Werkzeug,
//! gesetzte Bauteile behalten ihren Typ.
use crate::{
    app::{bold, sem, txt, Plan, INK, PAPER, SOFT, SUB, TEAL, WHITE},
    stuetze::{stoff, typen_fuer, werkzeug::Modus, Art, Tragtyp},
};
use eframe::egui::*;

pub(crate) struct Liste {
    suche: String,
    pos: Option<Pos2>,
    neu: bool,
    markiert: usize,
}

fn art(p: &Plan) -> Art {
    if p.stuetze.modus == Modus::Traeger {
        Art::Traeger
    } else {
        Art::Stuetze
    }
}
fn aktuell(p: &Plan) -> &str {
    match art(p) {
        Art::Traeger => &p.stuetze.typ_traeger,
        Art::Stuetze => &p.stuetze.typ_stuetze,
    }
}
fn baustoff(t: &Tragtyp) -> String {
    stoff(t.stoff).map_or_else(String::new, |s| s.name)
}
fn passt(t: &Tragtyp, suche: &str) -> bool {
    let keys = format!("{} {}", t.titel(), baustoff(t)).to_lowercase();
    suche.to_lowercase().split_whitespace().all(|w| keys.contains(w))
}

/// Öffnet die Liste am Zeiger. Die aktuelle Wahl ist markiert.
pub(crate) fn oeffnen(p: &mut Plan, pos: Option<Pos2>) {
    let jetzt = aktuell(p).to_string();
    let markiert = typen_fuer(art(p)).position(|t| t.id == jetzt).unwrap_or(0);
    p.types.wahl.tragwerk = Some(Liste {
        suche: String::new(),
        pos,
        neu: true,
        markiert,
    });
}

/// Zeichnet die geöffnete Liste. Esc schließt, Pfeiltasten und Enter wählen.
pub(crate) fn fenster(c: &Context, p: &mut Plan) {
    let Some(mut l) = p.types.wahl.tragwerk.take() else {
        return;
    };
    if !p.stuetze_aktiv() {
        return;
    }
    let art = art(p);
    let jetzt = aktuell(p).to_string();
    let liste: Vec<&'static Tragtyp> = typen_fuer(art).filter(|t| passt(t, &l.suche)).collect();
    l.markiert = l.markiert.min(liste.len().saturating_sub(1));
    let mut wahl: Option<&'static str> = None;
    let mut schliessen = false;
    c.input(|i| {
        if i.key_pressed(Key::Escape) {
            schliessen = true;
        }
        if i.key_pressed(Key::ArrowDown) {
            l.markiert = (l.markiert + 1).min(liste.len().saturating_sub(1));
        }
        if i.key_pressed(Key::ArrowUp) {
            l.markiert = l.markiert.saturating_sub(1);
        }
        if i.key_pressed(Key::Enter) {
            wahl = liste.get(l.markiert).map(|t| t.id);
        }
    });
    let titel = match art {
        Art::Stuetze => "Stützentyp beim Zeichnen",
        Art::Traeger => "Trägertyp beim Zeichnen",
    };
    let start = l.pos.unwrap_or_else(|| c.screen_rect().center() - vec2(170., 160.));
    let max = c.screen_rect().max - vec2(350., 380.);
    let pos = pos2(start.x.min(max.x).max(4.), start.y.min(max.y).max(4.));
    let antwort = Area::new(Id::new("Typwahl Tragwerk"))
        .order(Order::Foreground)
        .fixed_pos(pos)
        .show(c, |ui| {
            Frame::popup(ui.style()).fill(WHITE).show(ui, |ui| {
                ui.set_width(330.);
                ui.label(bold(titel, 14.));
                let r = ui.add(
                    TextEdit::singleline(&mut l.suche)
                        .hint_text("Typ suchen · Name, Baustoff, Maß")
                        .desired_width(f32::INFINITY),
                );
                if l.neu {
                    r.request_focus();
                    l.neu = false;
                }
                if r.changed() {
                    l.markiert = 0;
                }
                ui.add_space(2.);
                ScrollArea::vertical().max_height(280.).show(ui, |ui| {
                    for (n, t) in liste.iter().enumerate() {
                        let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 38.), Sense::click());
                        let fill = if n == l.markiert {
                            SOFT
                        } else if resp.hovered() {
                            PAPER
                        } else {
                            WHITE
                        };
                        ui.painter().rect_filled(r, 6, fill);
                        if t.id == jetzt {
                            ui.painter()
                                .vline(r.left() + 2., r.shrink(6.).y_range(), Stroke::new(3f32, TEAL));
                        }
                        ui.painter()
                            .text(r.left_top() + vec2(10., 5.), Align2::LEFT_TOP, t.name, sem(12.5), INK);
                        let unter = format!("{} · {}", t.querschnitt.text(), baustoff(t));
                        ui.painter().text(
                            r.left_top() + vec2(10., 21.),
                            Align2::LEFT_TOP,
                            unter,
                            FontId::proportional(11.5),
                            SUB,
                        );
                        #[cfg(test)]
                        ui.ctx()
                            .data_mut(|d| d.insert_temp(Id::new(("Typwahl", t.name.to_string())), r));
                        if resp.clicked() {
                            wahl = Some(t.id);
                        }
                    }
                    if liste.is_empty() {
                        ui.label(txt("Kein Typ passt zur Suche.").size(12.).color(SUB));
                    }
                });
            });
        });
    let rect = antwort.response.rect;
    if c.input(|i| i.pointer.any_pressed()) && c.pointer_interact_pos().is_some_and(|q| !rect.contains(q)) {
        schliessen = true;
    }
    if let Some(id) = wahl {
        let t = typen_fuer(art).find(|t| t.id == id).expect("Typ aus der Liste");
        match art {
            Art::Stuetze => p.stuetze.typ_stuetze = id.into(),
            Art::Traeger => p.stuetze.typ_traeger = id.into(),
        }
        p.note(format!("{} zeichnen.", t.titel()), false);
        return;
    }
    if !schliessen {
        p.types.wahl.tragwerk = Some(l);
    }
}
