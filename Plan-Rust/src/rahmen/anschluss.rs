//! Horizontalschnitt am linken Stock. Der Wandaufbau und die Einbauebene
//! sind aus den Öffnungsmaßen allein nicht ableitbar.
use super::*;
use crate::{
    detail::Book,
    kern::Item,
    oeffnung::{wandform, Ausstattung},
};

fn mm(m: f64) -> String {
    format!("{:.1}", 1000. * m)
        .trim_end_matches(".0")
        .replace('.', ",")
}

pub(super) fn schnitt(ui: &mut Ui, book: &Book, i: &Item, w: &Item, a: &Ausstattung) {
    let m = wandform::masse_an(book, i, w, a);
    let d = wandform::lage(book, i, w, a.aussen).dicke;
    let f = (m.rohbau[0] - m.stock[0]) * 0.5;
    let b = a.rahmen.ansicht;
    let t = a.rahmen.tiefe;
    let l = m.laibung[0];
    ui.label(bold("Laibung links · Horizontalschnitt [mm]", 13.));
    ui.label(txt("Einbaulage offen · Stock schematisch mittig. Schichten und Abdichtung nicht dargestellt.").color(SUB));
    let h = (ui.available_height() - 138.).clamp(166., (ui.available_width() * 1.25).max(200.));
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::hover());
    let p = ui.painter_at(r);
    let s = ((r.width() - 84.).max(50.) / (d as f32 + (l.abs() + f + b) as f32))
        .min((r.height() - 94.) / d.max(t) as f32);
    let ort = |x: f64, y: f64| r.center() + vec2((x - (f + b - l) * 0.5) as f32 * s, y as f32 * s);
    let strich = Stroke::new(1f32, INK);
    let mass = Stroke::new(1f32, TEAL);
    let links = -d * 0.5 - l.abs();
    let aussen = ort(-l, -d / 2.);
    let innen = ort(0., d / 2.);
    let wand = vec![ort(links, -d / 2.), aussen, innen, ort(links, d / 2.)];
    p.add(Shape::convex_polygon(
        wand,
        Color32::from_rgb(225, 231, 237),
        strich,
    ));
    // Schraffur parallel zur schrägen Laibung am Rand abschneiden.
    let mut y = aussen.y + 5.;
    while y < innen.y {
        let x = lerp(aussen.x..=innen.x, (y - aussen.y) / (innen.y - aussen.y));
        let end = (y + 6.).min(innen.y);
        let x2 = lerp(aussen.x..=innen.x, (end - aussen.y) / (innen.y - aussen.y));
        let mut x0 = ort(links, 0.).x + 2.;
        while x0 + 6. < x.min(x2) {
            p.line_segment(
                [pos2(x0, end), pos2(x0 + 6., y)],
                Stroke::new(1f32, Color32::from_gray(181)),
            );
            x0 += 12.;
        }
        y += 12.;
    }
    let stock = Rect::from_two_pos(ort(f, -t / 2.), ort(f + b, t / 2.));
    p.rect_filled(stock, 0, SOFT);
    p.rect_stroke(stock, 0, Stroke::new(2f32, TEAL), StrokeKind::Inside);
    let label = |pos, align, v: String| {
        p.text(pos, align, v, FontId::proportional(12.), TEAL);
    };
    let senkrecht = |x: f32, y: emath::Rangef, v: f64, rechts: bool| {
        p.vline(x, y, mass);
        for yy in [y.min, y.max] {
            p.hline(x - 4. ..=x + 4., yy, mass);
        }
        label(
            pos2(x + if rechts { 6. } else { -6. }, y.center()),
            if rechts {
                Align2::LEFT_CENTER
            } else {
                Align2::RIGHT_CENTER
            },
            mm(v),
        );
    };
    senkrecht(
        ort(links, 0.).x - 7.,
        emath::Rangef::new(aussen.y, innen.y),
        d,
        false,
    );
    senkrecht(stock.right() + 8., stock.y_range(), t, true);
    let y = stock.bottom().max(innen.y) + 15.;
    for x in [innen.x, stock.left(), stock.right()] {
        p.vline(x, y - 6. ..=y + 6., mass);
    }
    p.hline(innen.x..=stock.right(), y, mass);
    label(
        pos2(innen.x - 5., y),
        Align2::RIGHT_CENTER,
        format!("Fuge {}", mm(f)),
    );
    label(pos2(stock.right() + 5., y), Align2::LEFT_CENTER, mm(b));
    label(r.center_top(), Align2::CENTER_TOP, "Außen".into());
    label(r.center_bottom(), Align2::CENTER_BOTTOM, "Innen".into());
    ui.separator();
    Grid::new("Öffnungsmaße").spacing([14., 4.]).show(ui, |ui| {
        for (titel, paar) in [("Rohbau", m.rohbau), ("Stock", m.stock), ("Licht", m.licht)] {
            ui.label(titel);
            ui.label(format!("{} × {} mm", mm(paar[0]), mm(paar[1])));
            ui.end_row();
        }
    });
    ui.label(txt(format!(
        "Wand {} · Rahmen {} × {} · Fuge {} mm",
        mm(d),
        mm(b),
        mm(t),
        mm(f)
    )));
    ui.label(txt(format!("Quelle · Wandform und Öffnung {}", a.vorlage)).color(SUB));
}

/// Dieselbe wirksame Zeichnung wie im Detailstudio. Ein nicht zugewiesener
/// Aufbau darf im Dock nicht versehentlich als bestätigter Schnitt erscheinen.
pub(super) fn detail(
    ui: &mut Ui,
    doc: &crate::kern::Doc,
    book: &Book,
    i: &Item,
    wahl: &mut Option<crate::detail::Cut>,
) -> Option<crate::detail::Cut> {
    use crate::detail::{Basis, Cut};
    let mut basis = Basis::read(doc, i.id)?;
    book.locate(&mut basis);
    let menue = book.menus(&basis);
    let mut cut = (*wahl)
        .filter(|c| menue.contains(c) && c.opening() == basis.window())
        .unwrap_or(if basis.window() {
            Cut::Jamb
        } else {
            *menue.first()?
        });
    let mut bearbeiten = false;
    ui.horizontal_wrapped(|ui| {
        for &c in &menue {
            if c.opening() == basis.window() && ui.selectable_value(&mut cut, c, c.name()).clicked()
            {
                *wahl = Some(c);
            }
        }
        bearbeiten = ui
            .button("Detail bearbeiten")
            .on_hover_text("Ausgewählten Schnitt im Detailstudio öffnen")
            .clicked();
    });
    let stand = book.spec(&basis);
    let (wirksam, _) = crate::anschlusskante::gezeichnet(cut, &stand, &basis, book);
    let aufgebaut = book.walls.contains_key(&basis.wall);
    // Der editierbare Aufbau und das Profil aus dem Fenstertyp haben
    // verschiedene Eingabebereiche. Sperrmaße wie im Detailstudio zeichnen.
    let daten = basis
        .window()
        .then(|| crate::anschlusskante::ableiten(doc, book, i.id));
    let gueltig = aufgebaut
        && (wirksam.total() - basis.thickness).abs() < 0.05
        && stand.validate(&basis).is_ok()
        && !matches!(&daten, Some(Err(_)));
    if gueltig {
        let quelle = if !basis.window() {
            "Wandaufbau"
        } else if book.windows.contains_key(&basis.id) {
            "Wand- und Fensteraufbau"
        } else {
            "Wandaufbau · Fensterdetail nicht separat bestätigt"
        };
        ui.label(txt(format!(
            "D{} · {} · {}",
            cut.code(),
            book.level_name(book.index()),
            quelle
        )));
        let bild = crate::anschlusskante::bild(cut, &stand, &basis, book);
        // Vollständiger Maßtext auch in einem verkleinerten Dock.
        let breite = ui.available_width();
        let key = ui.id().with("Detailzoom");
        let faktor = ui.data(|d| d.get_temp::<f32>(key)).unwrap_or(1.);
        let w = breite * faktor;
        let h = (w * 0.66).min((ui.ctx().screen_rect().height() * 0.57).max(228.));
        ScrollArea::both()
            .id_salt(("Anschlussbild", i.id, cut.code()))
            .max_height(h)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                let (r, _) = ui.allocate_exact_size(vec2(w, w * 0.66), Sense::hover());
                bild.paint(&ui.painter_at(r), r, false);
            });
        let mut zoom = faktor;
        ui.horizontal_wrapped(|ui| {
            ui.label(bold("Maße [mm]", 13.));
            if ui.small_button("−").clicked() {
                zoom = (zoom - 0.25).max(0.75);
            }
            if ui.small_button("Einpassen").clicked() {
                zoom = 1.;
            }
            if ui.small_button("+").clicked() {
                zoom = (zoom + 0.25).min(3.);
            }
        });
        if zoom != faktor {
            ui.data_mut(|d| d.insert_temp(key, zoom));
        }
        if let (Some(Ok(d)), Some(art)) = (&daten, crate::anschlusskante::fensteranschluss(cut)) {
            if let Some(t) = d.schnitt(art) {
                for f in &t.befunde {
                    ui.label(txt(&f.text).color(WARNUNG));
                }
            }
            ui.label(txt(format!(
                "Rohbau {} × {} · Stock {} × {} mm",
                crate::anschlusskante::zahl(d.rohbau[0]),
                crate::anschlusskante::zahl(d.rohbau[1]),
                crate::anschlusskante::zahl(d.stock[0]),
                crate::anschlusskante::zahl(d.stock[1])
            )));
            Grid::new("Einbau")
                .striped(true)
                .spacing([14., 4.])
                .show(ui, |ui| {
                    if let Some((fuge, anschlag)) = d.einbau.am(art) {
                        for (n, v) in [
                            ("Einrückung", Some(d.einbau.einbautiefe)),
                            ("Rahmentiefe", Some(d.einbau.rahmentiefe)),
                            ("Fuge", Some(fuge)),
                            ("Anschlag", anschlag),
                        ] {
                            if let Some(v) = v {
                                ui.label(n);
                                ui.label(crate::anschlusskante::zahl(v.mm));
                                ui.label(txt(v.herkunft.titel()));
                                ui.end_row();
                            }
                        }
                    }
                });
        }
        ui.separator();
        ui.label(bold("Wandaufbau · außen nach innen [mm]", 13.));
        Grid::new("Detailschichten")
            .striped(true)
            .spacing([18., 4.])
            .show(ui, |ui| {
                for (name, d) in [
                    (
                        if wirksam.partition() {
                            "Innenputz"
                        } else {
                            "Außenputz"
                        },
                        wirksam.outside,
                    ),
                    (wirksam.insulation_name(), wirksam.insulation),
                    (wirksam.core_name(), wirksam.core),
                    ("Innenputz", wirksam.inside),
                ] {
                    if d > 0. {
                        ui.label(name);
                        ui.label(mm(d as f64 / 1000.));
                        ui.end_row();
                    }
                }
            });
    } else {
        let text = if !aufgebaut {
            "Wandaufbau offen.".to_owned()
        } else if let Some(Err(t)) = daten {
            t
        } else {
            stand
                .validate(&basis)
                .err()
                .unwrap_or_else(|| "Wanddicke und Aufbau stimmen nicht überein.".into())
        };
        ui.label(txt(text).color(WARNUNG));
        if let (Some(w), Some(a)) = (find(doc, i.host), book.oeffnungen.zu(i.id)) {
            schnitt(ui, book, i, w, a);
        }
    }
    bearbeiten.then_some(cut)
}
