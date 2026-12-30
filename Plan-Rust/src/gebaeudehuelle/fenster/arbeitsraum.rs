//! Gemeinsame Auswahl in Baum, räumlicher Linienansicht und Anschlussliste.
//! Die Linien und ihr Maßbezug kommen ausschließlich aus dem Hüllstand.
use super::*;
use crate::{
    app::{AQUA, NAVY, TEAL, WHITE},
    rahmen::arbeitsraum::leiste,
};

impl Eingabe {
    pub(super) fn offen(&self) -> bool {
        !self.psi.wert.is_empty() || !self.zuschlag.wert.is_empty()
    }
    pub(super) fn waehlen(&mut self, typ: Option<String>, stelle: Option<usize>) {
        if self.typ != typ {
            if !self.psi.wert.is_empty() {
                self.fehler = "Kennwert zuerst setzen oder verwerfen.".into();
                return;
            }
            self.psi = Default::default();
            self.bezug = None;
            self.typ = typ;
        }
        self.fehler.clear();
        self.stelle = stelle;
        self.bereich = Bereich::Anschluesse;
    }
}

fn objekte(ids: &[String]) -> String {
    ids.iter()
        .map(|id| {
            if let Some((art, n)) = id.split_once('-') {
                if matches!(art, "W" | "F" | "T") && n.parse::<u32>().is_ok() {
                    return format!("{art}{n}");
                }
                if n.starts_with("room/") {
                    return match art {
                        "B" => "Boden",
                        "D" => "Decke",
                        "R" => "Dach",
                        _ => "Raumgrenze",
                    }
                    .into();
                }
            }
            id.to_owned()
        })
        .collect::<Vec<_>>()
        .join(", ")
}

impl Werkzeug {
    pub(crate) fn anschluss_zeigen(&mut self, ix: usize, id: u32) {
        self.eingabe.ziel = Some((ix, id));
    }
    pub(crate) fn baum(&mut self, ui: &mut Ui, revision: [u64; 2]) {
        ui.label(bold("Gebäudehülle", 14.).color(WHITE));
        if self.hintergrund.zustand(revision) != Zustand::Aktuell {
            return;
        }
        let Some(s) = self.stand() else { return };
        let e = &mut self.eingabe;
        ui.selectable_value(
            &mut e.bereich,
            Bereich::Flaechen,
            format!("Hüllflächen ({})", s.flaechen.len()),
        );
        ui.selectable_value(
            &mut e.bereich,
            Bereich::Offen,
            format!("Offene Punkte ({})", s.offen()),
        );
        ui.separator();
        ui.label(bold("Anschlusstypen", 13.).color(WHITE));
        for (ix, t) in s.typen.iter().enumerate() {
            let aktiv = e.typ.as_ref() == Some(&t.kennung) && e.bereich == Bereich::Anschluesse;
            let name = format!(
                "{:02}  {} · {} m",
                ix + 1,
                t.art.titel(),
                zahl(s.laenge(t), 2)
            );
            if ui
                .selectable_label(aktiv, name)
                .on_hover_text(t.titel())
                .clicked()
            {
                e.waehlen(Some(t.kennung.clone()), None);
            }
        }
    }
}

fn linien(ui: &mut Ui, s: &Huellstand, e: &mut Eingabe, h: f32) {
    let (r, klick) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::click());
    let p = ui.painter_at(r);
    p.rect_filled(r, 2, NAVY);
    let proj = |q: [f64; 3]| {
        pos2(
            (q[0] * 0.866 - q[1] * 0.5) as f32,
            ((q[0] * 0.5 + q[1] * 0.866) * 0.46 - q[2] * 0.888) as f32,
        )
    };
    let mut rahmen = Rect::NOTHING;
    for a in &s.anschluesse {
        rahmen.extend_with(proj(a.a));
        rahmen.extend_with(proj(a.b));
    }
    let feld = r.shrink2(vec2(32., 44.));
    let faktor =
        (feld.width() / rahmen.width().max(0.01)).min(feld.height() / rahmen.height().max(0.01));
    let bild = |q| feld.center() + (proj(q) - rahmen.center()) * faktor;
    let mut nah = None;
    let mut d = 9.;
    for rang in 0..3 {
        for (j, a) in s.anschluesse.iter().enumerate() {
            let gruppe = e.typ.as_ref() == Some(&a.typ);
            if rang
                != if !gruppe {
                    0
                } else if e.stelle == Some(j) {
                    2
                } else {
                    1
                }
            {
                continue;
            }
            let x = bild(a.a);
            let y = bild(a.b);
            let farbe = [
                Color32::from_rgb(122, 148, 171),
                AQUA,
                Color32::from_rgb(255, 201, 101),
            ][rang];
            p.line_segment([x, y], Stroke::new([1.2f32, 2.7, 4.][rang], farbe));
            if rang == 2 {
                for q in [x, y] {
                    p.circle(q, 4., NAVY, Stroke::new(2f32, farbe));
                }
            }
            if let Some(q) = klick.hover_pos() {
                let v = y - x;
                let ort = x + v * ((q - x).dot(v) / v.length_sq().max(0.001)).clamp(0., 1.);
                if q.distance(ort) <= d {
                    d = q.distance(ort);
                    nah = Some(j);
                }
            }
        }
    }
    p.text(
        r.left_top() + vec2(12., 10.),
        Align2::LEFT_TOP,
        "Anschlusslinien · Planmodell",
        FontId::proportional(14.),
        WHITE,
    );
    if let Some(j) = nah {
        let a = &s.anschluesse[j];
        if klick.clicked() {
            e.waehlen(Some(a.typ.clone()), Some(j));
        }
        klick.on_hover_text(format!("{} · {} m", a.art.titel(), zahl(a.laenge, 3)));
    }
    let text = e.stelle.and_then(|i| s.anschluesse.get(i)).map_or_else(
        || "Linie im Modell wählen".into(),
        |a| {
            format!(
                "{} · {} m · {}",
                a.art.titel(),
                zahl(a.laenge, 3),
                objekte(&a.bauteile)
            )
        },
    );
    p.text(
        r.left_bottom() + vec2(12., -10.),
        Align2::LEFT_BOTTOM,
        text,
        FontId::proportional(13.),
        WHITE,
    );
}

pub(super) fn zeigen(
    ui: &mut Ui,
    book: &Book,
    s: &Huellstand,
    e: &mut Eingabe,
    folge: &mut Folge,
    h: f32,
) {
    if e.typ.is_none() {
        if let Some(t) = s.typen.first() {
            e.waehlen(Some(t.kennung.clone()), None);
        }
    }
    if let Some(t) = s.typen.iter().find(|t| Some(&t.kennung) == e.typ.as_ref()) {
        if !e.stelle.is_some_and(|j| t.stellen.contains(&j)) {
            e.stelle = t.stellen.first().copied();
        }
    } else {
        e.stelle = None;
    }
    let breit = ui.available_width() > 990.;
    if !breit {
        if e.bereich == Bereich::Anschluesse && !s.anschluesse.is_empty() {
            linien(ui, s, e, (h * 0.5).clamp(180., 340.));
        }
        formular(ui, book, s, e, folge);
        return;
    }
    SidePanel::right("Hülleneingabe")
        .resizable(true)
        .default_width(548.)
        .width_range(490. ..=(ui.available_width() * 0.55).min(770.))
        .show_inside(ui, |ui| {
            ScrollArea::vertical()
                .id_salt("Hüllendaten")
                .max_height(h)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    formular(ui, book, s, e, folge);
                });
        });
    let hoehe = (h * 0.61).max(190.);
    if s.anschluesse.is_empty() {
        ui.label("Keine Anschlusslinien an beheizten Räumen.");
        return;
    }
    linien(ui, s, e, hoehe);
    leiste(ui, "Anschlüsse", "Längen aus dem Planmodell", |ui| {
        if let Some(a) = e.stelle.and_then(|j| s.anschluesse.get(j)) {
            if ui.button("Im Plan zeigen").clicked() {
                folge.sprung = Some(s.stelle(a));
            }
        }
    });
    let breite = ui.available_width();
    let hoch = (h - hoehe - 48.).max(96.);
    let mut scroll = ScrollArea::vertical()
        .id_salt("Anschlussstellen")
        .max_height(hoch)
        .auto_shrink([false, false]);
    if e.sichtbar != e.stelle {
        e.sichtbar = e.stelle;
        scroll = scroll.vertical_scroll_offset(crate::rahmen::zeilensprung(
            e.stelle.unwrap_or(0),
            s.anschluesse.len(),
            hoch,
            25.,
        ));
    }
    ui.spacing_mut().item_spacing.y = 0.;
    scroll.show_rows(ui, 25., s.anschluesse.len(), |ui, bereich| {
        for j in bereich {
            let a = &s.anschluesse[j];
            let raeume = a
                .raeume
                .iter()
                .map(|r| s.raeume[*r].name.as_str())
                .collect::<Vec<_>>()
                .join(", ");
            let text = format!(
                "{} · {} · {}",
                book.level_name(a.ix),
                a.art.titel(),
                objekte(&a.bauteile)
            );
            ui.horizontal(|ui| {
                if ui
                    .add_sized(
                        [breite * 0.47, 25.],
                        Button::new(txt(&text).color(if e.typ.as_ref() == Some(&a.typ) {
                            TEAL
                        } else {
                            INK
                        }))
                        .selected(e.stelle == Some(j))
                        .truncate(),
                    )
                    .on_hover_text(&text)
                    .clicked()
                {
                    e.waehlen(Some(a.typ.clone()), Some(j));
                }
                ui.add_sized(
                    [(breite * 0.53 - 120.).max(55.), 25.],
                    Label::new(&raeume).truncate(),
                )
                .on_hover_text(&raeume);
                rechts(ui, format!("{} m", zahl(a.laenge, 3)), INK);
            });
        }
    });
}

fn formular(ui: &mut Ui, book: &Book, s: &Huellstand, e: &mut Eingabe, folge: &mut Folge) {
    if s.raeume.is_empty() {
        ui.label("Noch kein geschlossener Raum.");
    }
    match e.bereich {
        Bereich::Flaechen => flaechen(ui, book, s, folge),
        Bereich::Offen => befunde(ui, book, s, folge),
        Bereich::Anschluesse => {
            if let Some(t) = s.typen.iter().find(|t| Some(&t.kennung) == e.typ.as_ref()) {
                ui.label(bold(t.art.titel(), 16.).color(TEAL));
                ui.label(txt(&t.aufbau));
                ui.label(bold(
                    format!(
                        "{} Stellen · {} m · Planmodell",
                        t.stellen.len(),
                        zahl(s.laenge(t), 3)
                    ),
                    13.,
                ));
                if let Some(a) = e.stelle.and_then(|j| s.anschluesse.get(j)) {
                    let nr = objekte(&a.bauteile);
                    let orte = a
                        .raeume
                        .iter()
                        .map(|r| s.raeume[*r].name.as_str())
                        .collect::<Vec<_>>()
                        .join(", ");
                    ui.separator();
                    ui.label(
                        bold(
                            format!(
                                "{} · {} · {} m",
                                book.level_name(a.ix),
                                nr,
                                zahl(a.laenge, 3)
                            ),
                            14.,
                        )
                        .color(TEAL),
                    )
                    .on_hover_text(a.bauteile.join(", "));
                    ui.label(txt(orte));
                    Grid::new("Endpunkte")
                        .striped(true)
                        .spacing([20., 5.])
                        .show(ui, |ui| {
                            for titel in ["Planmodell", "X [m]", "Y [m]", "Z [m]"] {
                                ui.label(bold(titel, 12.));
                            }
                            ui.end_row();
                            for (name, q) in [("Anfang", a.a), ("Ende", a.b)] {
                                ui.label(name);
                                for x in q {
                                    ui.label(zahl(x, 3));
                                }
                                ui.end_row();
                            }
                        });
                    ui.separator();
                }
                let status = match Kennwert::von(t, &book.waermebruecken) {
                    Kennwert::Nutzbar(p) => format!("ψ {} W/(mK) · {}", zahl(p.wert, 3), p.stand()),
                    Kennwert::AndererBezug(p) => format!("ψ nicht anwendbar · {}", p.bezug.titel()),
                    Kennwert::Offen => "ψ offen · Wert und Quelle ergänzen".into(),
                };
                ui.label(bold(status, 13.));
                ui.label(txt("Der Kennwert gilt für alle Stellen desselben Typs.").color(SUB));
                maske(
                    ui,
                    book,
                    s,
                    t,
                    Kennwert::von(t, &book.waermebruecken),
                    e,
                    folge,
                );
                ui.separator();
            }
            ansatz(ui, s, &book.waermebruecken, e, folge);
            ui.separator();
            ui.collapsing("Alle Typen und ungenutzte Kennwerte", |ui| {
                anschluesse(ui, book, s, e, folge)
            });
            ui.label(txt(NICHT_ERFASST).size(11.).color(SUB));
        }
    }
}
