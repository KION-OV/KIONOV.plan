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
    if bilder.is_empty() {
        return;
    }
    let id = ui.id().with("blattwahl");
    let (mut index, mut vorher) = ui.data(|d| d.get_temp::<(usize, bool)>(id)).unwrap_or_default();
    index = index.min(bilder.len() - 1);
    ui.horizontal_wrapped(|ui| {
        if bilder.len() > 1 {
            ComboBox::from_id_salt(id)
                .selected_text(&bilder[index].titel)
                .width((ui.available_width() - 140.).max(140.))
                .show_ui(ui, |ui| {
                    for (i, p) in bilder.iter().enumerate() {
                        ui.selectable_value(&mut index, i, p.titel.as_str());
                    }
                });
        } else {
            ui.strong(&bilder[0].titel);
        }
        if bilder[index].vor.is_some() {
            ui.selectable_value(&mut vorher, true, "Vorher");
            ui.selectable_value(&mut vorher, false, "Nachher");
        } else {
            vorher = false;
            ui.small("Neu");
        }
    });
    ui.data_mut(|d| d.insert_temp(id, (index, vorher)));
    let bild = &bilder[index];
    let seite = if vorher {
        bild.vor.as_ref().unwrap_or(&bild.nach)
    } else {
        &bild.nach
    };
    let w = ui.available_width();
    let (r, _) = ui.allocate_exact_size(vec2(w, (w * seite.h / seite.w).clamp(128., 320.)), Sense::hover());
    if ui.is_rect_visible(r) {
        let seite = Page {
            d: seite.d.clone(),
            w: seite.w,
            h: seite.h,
        };
        let _ = paint_page(&ui.painter_at(r), r, seite);
    }
}
