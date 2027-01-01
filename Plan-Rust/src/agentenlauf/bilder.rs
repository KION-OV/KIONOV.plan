//! Blätter und Details auf dem geprüften Stand. Keine Zeichnung im UI-Takt.
use super::*;
use crate::{
    detail::CUTS,
    planblatt::{paint_page, Drawing, Page},
};
use eframe::egui::*;

pub(crate) struct Paar {
    pub(super) titel: String,
    pub(super) vor: Option<Page>,
    pub(super) nach: Page,
}
pub(crate) type Bilder = Vec<Arc<Paar>>;

pub(super) fn paar(titel: String, mut a: Drawing, mut b: Drawing) -> Option<Arc<Paar>> {
    let r = a.bounds().union(b.bounds()).expand(4.);
    if !r.is_finite() || !r.is_positive() {
        return None;
    }
    a.translate(-r.min.to_vec2());
    b.translate(-r.min.to_vec2());
    let seite = |d| Page {
        d,
        w: r.width(),
        h: r.height(),
    };
    Some(Arc::new(Paar {
        titel,
        vor: Some(seite(a)),
        nach: seite(b),
    }))
}

pub(super) fn zeichnungen(v: &mut crate::planbuch::folgen::Vergleich) -> Bilder {
    let mut bilder = Bilder::new();
    for (titel, a, y) in v.bilder.drain(..) {
        let neu = a.is_none();
        if let Some(mut paar) = paar(titel, a.unwrap_or_else(|| y.clone()), y) {
            if neu {
                Arc::get_mut(&mut paar).unwrap().vor = None;
            }
            bilder.push(paar);
        }
    }
    bilder
}

pub(super) fn vorbereiten(l: &Lage, p: &Plan, rolle: &Rolle, h: &Halt) -> R<Bilder> {
    let s = &l.stand;
    let mut aus = Bilder::new();
    if matches!(rolle.name, "ausbau" | "technik" | "koordination") {
        let mut v = crate::planbuch::folgen::vergleichen(&s.doc, &s.book, p, h)?;
        aus.extend(zeichnungen(&mut v));
    }
    if rolle.name == "plaene" {
        for (titel, vor, nach) in crate::planbuch::offenliste::blattpaare(s, p) {
            h.atempause()?;
            aus.push(Arc::new(Paar { titel, vor, nach }));
        }
    }
    if rolle.name == "konstruktion" {
        for a in &s.book.detailauftraege.offen {
            if p.book.detailauftraege.fuer(a.teil).any(|x| x.anschluss == a.anschluss) {
                continue;
            }
            h.atempause()?;
            let Some(ix) = CUTS.iter().position(|c| *c == a.anschluss.cut()) else {
                continue;
            };
            let bild = |d, b| crate::planbuch::detailblatt(d, b, a.teil, ix, 5, 0);
            if let (Ok(x), Ok(y)) = (bild(&s.doc, &s.book), bild(&p.doc, &p.book)) {
                aus.extend(paar(
                    format!("{} · Bauteil {:02} · 1:5", a.anschluss.name(), a.teil),
                    x,
                    y,
                ));
            }
        }
    }
    Ok(aus)
}
pub(super) fn zeigen(ui: &mut Ui, bilder: &Bilder) {
    vergleich(ui, bilder, None);
}
pub(super) fn vergleich(ui: &mut Ui, bilder: &Bilder, hoehe: Option<f32>) {
    if bilder.is_empty() {
        return;
    }
    let id = ui.id().with("blattwahl");
    let breit = hoehe.is_some() && ui.available_width() >= 1160.;
    let (mut index, mut vorher, mut beide, mut zoom) = ui
        .data(|d| d.get_temp::<(usize, bool, bool, bool)>(id))
        .unwrap_or((0, false, true, false));
    index = index.min(bilder.len() - 1);
    ui.horizontal_wrapped(|ui| {
        if bilder.len() > 1 {
            ComboBox::from_id_salt(id)
                .selected_text(&bilder[index].titel)
                .width((ui.available_width() - if hoehe.is_some() { 340. } else { 170. }).clamp(140., 620.))
                .show_ui(ui, |ui| {
                    for (i, p) in bilder.iter().enumerate() {
                        ui.selectable_value(&mut index, i, p.titel.as_str());
                    }
                });
        } else {
            ui.strong(&bilder[0].titel);
        }
        if bilder[index].vor.is_some() {
            if breit && ui.selectable_label(beide, "Nebeneinander").clicked() {
                beide = true;
            }
            if ui.selectable_label(vorher && !(breit && beide), "Vorher").clicked() {
                vorher = true;
                beide = false;
            }
            if ui.selectable_label(!vorher && !(breit && beide), "Nachher").clicked() {
                vorher = false;
                beide = false;
            }
        } else {
            vorher = false;
            ui.small("Neu");
        }
        if hoehe.is_some() && ui.selectable_label(zoom, "2×").clicked() {
            zoom = !zoom;
        }
    });
    ui.data_mut(|d| d.insert_temp(id, (index, vorher, beide, zoom)));
    let bild = &bilder[index];
    let alt = bild.vor.as_ref().unwrap_or(&bild.nach);
    let Some(h) = hoehe else {
        zeichnen(ui, if vorher { alt } else { &bild.nach }, ui.available_width(), 320.);
        return;
    };
    let paar = breit && beide && bild.vor.is_some();
    let faktor = if zoom { 2. } else { 1. };
    let w = (ui.available_width() - 22.) * faktor;
    let h = (h - 66.).max(180.);
    ScrollArea::both()
        .id_salt(id.with("blatt"))
        .max_height(h)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            if paar {
                let breite = (w - 32.) * 0.5;
                ui.horizontal_top(|ui| {
                    for (titel, seite) in [("Vorher", alt), ("Nachher", &bild.nach)] {
                        ui.vertical(|ui| {
                            ui.set_width(breite);
                            ui.strong(titel);
                            ui.separator();
                            zeichnen(ui, seite, breite, (h - 62.) * faktor);
                        });
                    }
                });
            } else {
                zeichnen(ui, if vorher { alt } else { &bild.nach }, w, (h - 22.) * faktor);
            }
        });
}

fn zeichnen(ui: &mut Ui, seite: &Page, w: f32, h: f32) {
    let (r, _) = ui.allocate_exact_size(
        vec2(w, (w * seite.h / seite.w).clamp(100., h.max(100.))),
        Sense::hover(),
    );
    if ui.is_rect_visible(r) {
        let seite = Page {
            d: seite.d.clone(),
            w: seite.w,
            h: seite.h,
        };
        let _ = paint_page(&ui.painter_at(r), r, seite);
    }
}
