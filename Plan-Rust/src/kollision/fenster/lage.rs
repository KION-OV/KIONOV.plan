//! Lage des Befunds in der geprüften Modellfassung. Die Vorschau verändert
//! weder das aktive Geschoss noch die Kamera der Werkplanung.
use super::*;
use crate::{
    app::{EDGE, TEAL},
    kern::Kind,
};
use std::collections::BTreeSet;

#[derive(Default)]
pub(super) struct Karte {
    strecken: Vec<gesamt::Strecke>,
    revision: Option<[u64; 2]>,
    fokus: Option<String>,
    ebene: Option<usize>,
    mitte: Option<Pt>,
    zoom: f32,
}

struct Massstab {
    rahmen: Rect,
    mitte: Pt,
    skala: f32,
}

impl Massstab {
    fn bild(&self, p: Pt) -> Pos2 {
        self.rahmen.center()
            + vec2((p.x - self.mitte.x) as f32, (p.y - self.mitte.y) as f32) * self.skala
    }
    fn modell(&self, q: Pos2) -> Pt {
        let v = (q - self.rahmen.center()) / self.skala;
        self.mitte + Pt::new(v.x as f64, v.y as f64)
    }
    fn einpassen(r: Rect, punkte: impl Iterator<Item = Pt>) -> Self {
        let mut b = Rect::NOTHING;
        for q in punkte {
            if q.x.is_finite() && q.y.is_finite() {
                b.extend_with(pos2(q.x as f32, q.y as f32));
            }
        }
        if !b.is_finite() {
            b = Rect::from_center_size(Pos2::ZERO, vec2(4., 4.));
        }
        let mitte = Pt::new(b.center().x as f64, b.center().y as f64);
        let skala = ((r.width() - 64.) / b.width().max(2.))
            .min((r.height() - 94.) / b.height().max(2.))
            .max(0.00001);
        Self {
            rahmen: r,
            mitte,
            skala,
        }
    }
    fn neu(&self, mitte: Option<Pt>, zoom: f32) -> Self {
        Self {
            rahmen: self.rahmen,
            mitte: mitte.unwrap_or(self.mitte),
            skala: self.skala * zoom.clamp(1., 500.),
        }
    }
}

fn schrift(p: &Painter, ort: Pos2, anker: Align2, text: impl Into<String>, farbe: Color32) {
    let galley = p.layout_no_wrap(text.into(), FontId::proportional(13.), farbe);
    let r = anker.anchor_size(ort, galley.size());
    if !p.clip_rect().contains_rect(r.expand(4.)) {
        return;
    }
    p.rect_filled(r.expand2(vec2(5., 3.)), 3., WHITE);
    p.galley(r.min, galley, farbe);
}

fn massleiste(p: &Painter, v: &Massstab) {
    let grenze = (v.rahmen.width() * 0.22).min(130.) / v.skala;
    let stufe = 10f32.powf(grenze.log10().floor());
    let mass = stufe
        * if grenze >= 5. * stufe {
            5.
        } else if grenze >= 2. * stufe {
            2.
        } else {
            1.
        };
    let text = if mass >= 1. {
        format!("{mass:.0} m")
    } else {
        format!("{:.0} cm", mass * 100.)
    };
    let a = v.rahmen.left_bottom() + vec2(23., -21.);
    let b = a + vec2(mass * v.skala, 0.);
    p.rect_filled(Rect::from_two_pos(a, b).expand2(vec2(6., 10.)), 3., WHITE);
    let linie = Stroke::new(1.5_f32, INK);
    p.line_segment([a, b], linie);
    for e in [a, b] {
        p.line_segment([e - vec2(0., 4.), e + vec2(0., 4.)], linie);
    }
    schrift(p, b + vec2(8., 0.), Align2::LEFT_CENTER, text, INK);
}

fn geschoss<'a>(plan: &'a Plan, ix: usize) -> &'a Doc {
    plan.book
        .house
        .as_ref()
        .map_or(&plan.doc, |h| h.doc(&plan.doc, ix))
}

fn huelle(p: &Painter, v: &Massstab, d: &Doc, b: &Book, ix: usize, teile: &BTreeSet<&str>) {
    let pos = |a: Pt| v.bild(a);
    let mut dicke_nach_id = std::collections::BTreeMap::new();
    for w in d.items.iter().filter(|w| w.kind == Kind::Wall) {
        dicke_nach_id.insert(w.id, w.thick);
        let color = if !teile.is_empty()
            && teile.contains(b.identity.key(&format!("item/{}", w.id)).as_str())
        {
            INK
        } else {
            Color32::from_rgb(146, 159, 175)
        };
        let dicke = (w.thick as f32 * v.skala).max(1.6);
        p.line_segment([pos(w.a), pos(w.b)], Stroke::new(dicke, color));
    }
    for o in d.items.iter().filter(|w| w.kind.is_opening()) {
        let linie = [pos(o.a), pos(o.b)];
        let breit = dicke_nach_id.get(&o.host).copied().unwrap_or(o.thick);
        p.line_segment(linie, Stroke::new((breit as f32 * v.skala).max(2.), PAPER));
        p.line_segment(linie, Stroke::new(1_f32, SUB));
    }
    for (nr, s) in &b.erschliessung.schaechte {
        let a = &s.angabe;
        if ix < a.von || ix > a.bis {
            continue;
        }
        let aktiv = teile.contains(format!("schacht/{nr}").as_str());
        let farbe = if aktiv { INK } else { SUB };
        for r in [Some(a.kontur.clone()), a.aussen().ok()]
            .into_iter()
            .flatten()
        {
            if r.len() >= 3 {
                p.add(Shape::closed_line(
                    r.into_iter().map(pos).collect(),
                    Stroke::new(1.8_f32, farbe),
                ));
            }
        }
        if let Some(x) = a.aufzug.as_ref().filter(|x| x.halte.contains(&ix)) {
            if let Some(ecken) = a.vorplatz_im_plan(d) {
                let t = ecken.map(pos);
                let ton = if x.vorplatzhoehe.is_some() {
                    TEAL
                } else {
                    WARNUNG
                };
                for i in 0..4 {
                    p.extend(Shape::dashed_line(
                        &[t[i], t[(i + 1) % 4]],
                        Stroke::new(1.5_f32, ton),
                        6.,
                        3.,
                    ));
                }
                let text = x.vorplatzhoehe.as_ref().map_or_else(
                    || "Höhe offen".to_owned(),
                    |h| format!("Frei bis {:.2} m", h.hoehe).replace('.', ","),
                );
                if t[0].distance(t[1]) >= 108. && t[1].distance(t[2]) >= 36. {
                    schrift(
                        p,
                        pos((ecken[0] + ecken[2]) * 0.5),
                        Align2::CENTER_CENTER,
                        text,
                        ton,
                    );
                }
            }
        }
        if a.aufzug.is_some() && ix == a.von {
            if let Ok(Some(r)) = a.kabine() {
                p.add(Shape::closed_line(
                    r.into_iter().map(pos).collect(),
                    Stroke::new(1.1_f32, SUB),
                ));
            }
        }
        if let Some(q) = a.kontur.first().copied() {
            schrift(
                p,
                pos(q) + vec2(0., -13.),
                Align2::LEFT_BOTTOM,
                s.titel(),
                farbe,
            );
        }
    }
    for (id, r) in &b.erschliessung.rampen {
        if !teile.contains(format!("rampe/{id}").as_str()) {
            continue;
        }
        let h = crate::stuetze::Hoehen::aus(b);
        if r.angabe.nach() >= h.anzahl() {
            continue;
        }
        if let Ok(weg) = r.angabe.verlauf(&h) {
            for s in &weg.stuecke {
                for k in s.koerper(r.angabe.dicke) {
                    p.add(Shape::closed_line(
                        k.ecken.map(pos).to_vec(),
                        Stroke::new(1.3_f32, INK),
                    ));
                }
            }
        }
    }
    for (id, z) in &b.schornsteine.zuege {
        if teile.contains(format!("schornstein/{id}").as_str()) {
            let ring = z.umriss(z.wandung());
            p.add(Shape::closed_line(
                ring.into_iter().map(pos).collect(),
                Stroke::new(2_f32, INK),
            ));
        }
    }
    for (id, w) in &b.kollisionen.bereiche {
        let Ok((i, k)) = raum(w, b) else { continue };
        if i != ix {
            continue;
        }
        let t = k.ecken().map(pos);
        p.add(Shape::convex_polygon(
            t.to_vec(),
            TEAL.gamma_multiply(0.12),
            Stroke::NONE,
        ));
        for j in 0..4 {
            p.extend(Shape::dashed_line(
                &[t[j], t[(j + 1) % 4]],
                Stroke::new(1.5_f32, TEAL),
                6.,
                4.,
            ));
        }
        schrift(
            p,
            pos((k.a + k.b) * 0.5),
            Align2::CENTER_CENTER,
            kennung(*id),
            TEAL,
        )
    }
}

fn im_bild(s: &gesamt::Strecke, ix: usize, teile: &BTreeSet<&str>) -> bool {
    s.ix == ix || (!teile.is_empty() && teile.contains(format!("route/{}", s.id).as_str()))
}

fn bildpunkte<'a>(
    befunde: &'a [&'a Befund],
    strecken: &'a [gesamt::Strecke],
    ix: usize,
    teile: &'a BTreeSet<&'a str>,
    plan: &'a Plan,
) -> impl Iterator<Item = Pt> + 'a {
    let b = &plan.book;
    geschoss(plan, ix)
        .items
        .iter()
        .filter(|w| w.kind == Kind::Wall)
        .flat_map(|w| [w.a, w.b])
        .chain(
            strecken
                .iter()
                .filter(move |s| im_bild(s, ix, teile))
                .flat_map(|s| [s.rohr().a, s.rohr().b]),
        )
        .chain(befunde.iter().map(|f| f.p))
        .chain(
            b.kollisionen
                .bereiche
                .values()
                .filter_map(move |w| raum(w, b).ok().filter(|(i, _)| *i == ix))
                .flat_map(|(_, q)| q.ecken()),
        )
        .chain(
            b.erschliessung
                .schaechte
                .values()
                .filter(move |s| s.angabe.von <= ix && ix <= s.angabe.bis)
                .flat_map(|s| s.angabe.kontur.iter().copied()),
        )
}

fn zeichne_rohr(p: &Painter, v: &Massstab, s: &gesamt::Strecke, aktiv: bool) {
    let a = s.rohr();
    let r = (a.halb[0] as f32 * v.skala).max(if aktiv { 2.3 } else { 1.3 });
    let farbe = if aktiv {
        TEAL
    } else {
        Color32::from_rgb(27, 139, 168)
    };
    let start = v.bild(a.a);
    let ende = v.bild(a.b);
    if start.distance(ende) < 1. {
        p.circle(start, r.max(3.), WHITE, Stroke::new(1.75_f32, farbe));
    } else {
        p.line_segment([start, ende], Stroke::new(2. * r + 2., WHITE));
        p.line_segment([start, ende], Stroke::new(2. * r, farbe));
        for q in [start, ende] {
            p.circle_filled(q, r.max(2.5), farbe);
        }
    }
}

fn kennung_am_punkt(p: &Painter, v: &Massstab, b: &Befund, wahl: bool) {
    let q = v.bild(b.p);
    let farbe = farbe(&b.zustand);
    if wahl {
        p.circle_filled(q, 22., farbe.gamma_multiply(0.17));
        p.circle_stroke(q, 16., Stroke::new(1.25_f32, farbe));
    }
    let symbol = match b.art {
        Art::Ueberschneidung => "×",
        Art::Wartung => "W",
        Art::Abstand => "A",
    };
    p.circle(q, 10., WHITE, Stroke::new(2_f32, farbe));
    p.text(
        q,
        Align2::CENTER_CENTER,
        symbol,
        FontId::proportional(14.),
        farbe,
    );
    if wahl {
        let text = format!("Z = {:.3} m", b.z).replace('.', ",");
        schrift(p, q + vec2(23., -19.), Align2::LEFT_CENTER, text, farbe);
    }
}

impl Karte {
    fn bewegen(&mut self, ui: &mut Ui, antwort: &Response, basis: &Massstab) {
        if !antwort.hovered() && !antwort.dragged() {
            return;
        }
        let alt = basis.neu(self.mitte, self.zoom);
        if antwort.dragged() {
            let d = ui.input(|s| s.pointer.delta());
            self.mitte = Some(alt.modell(alt.rahmen.center() - d));
            ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
        }
        let Some(p) = antwort.hover_pos() else { return };
        let rad = ui.input_mut(|i| std::mem::take(&mut i.smooth_scroll_delta.y));
        if rad.abs() < 0.001 {
            return;
        }
        self.zoom = (self.zoom * (rad * 0.003).exp()).clamp(1., 500.);
        let neu = basis.neu(self.mitte, self.zoom);
        self.mitte = if self.zoom == 1. {
            None
        } else {
            Some(neu.mitte + (alt.modell(p) - neu.modell(p)))
        };
    }
}

pub(super) fn zeichnen(
    ui: &mut Ui,
    plan: &Plan,
    e: &mut Editor,
    ergebnis: &Ergebnis,
    h: f32,
) -> Option<Tat> {
    let b = &plan.book;
    let rev = plan.modellrevision();
    let art = e.art;
    let offen = e.nur_offene;
    let alle = ergebnis
        .befunde
        .iter()
        .filter(|b| art.is_none_or(|a| a == b.art) && (!offen || b.zustand.offen()));
    let aktiv = alle
        .clone()
        .find(|f| Some(&f.schluessel) == e.wahl.as_ref());
    let k = &mut e.lage;
    let fokus = aktiv.map(|a| a.schluessel.as_str());
    let neu = k.revision != Some(rev);
    if neu {
        k.strecken = gesamt::strecken(b).0;
        k.revision = Some(rev);
    }
    let mut hin = neu || k.fokus.as_deref() != fokus;
    if hin {
        k.ebene = Some(aktiv.map_or(b.index(), |f| f.ix));
        k.fokus = fokus.map(str::to_owned);
        k.mitte = None;
        k.zoom = 1.;
    }
    let anzahl = b.house.as_ref().map_or(1, |g| g.levels.len());
    let mut ix = k.ebene.unwrap_or(b.index());
    if ix >= anzahl {
        ui.colored_label(WARNUNG, "Geschossbezug prüfen.");
        return None;
    }
    ui.horizontal_wrapped(|ui| {
        ui.strong("Lage im Modell");
        if aktiv.is_some() || anzahl <= 1 {
            ui.label(b.level_name(ix));
        } else {
            ComboBox::from_id_salt("kollision_ort")
                .selected_text(b.level_name(ix))
                .show_ui(ui, |ui| {
                    for n in 0..anzahl {
                        if ui.selectable_label(n == ix, b.level_name(n)).clicked() {
                            ix = n;
                            k.ebene = Some(n);
                            k.mitte = None;
                            k.zoom = 1.;
                        }
                    }
                });
        }
        if ui.button("Gesamt").clicked() {
            k.mitte = None;
            k.zoom = 1.;
            hin = false;
        }
        if ui
            .add_enabled(aktiv.is_some(), Button::new("Fundstelle"))
            .clicked()
        {
            hin = true;
        }
        if ui.button("−").on_hover_text("Verkleinern").clicked() {
            k.zoom = (k.zoom / 1.5).max(1.);
            if k.zoom == 1. {
                k.mitte = None;
            }
        }
        if ui.button("+").on_hover_text("Vergrößern").clicked() {
            k.zoom = (k.zoom * 1.5).min(500.);
        }
    });
    let zeilen: Vec<_> = alle.filter(|f| f.ix == ix).collect();
    let teile: BTreeSet<_> = aktiv
        .into_iter()
        .flat_map(|f| f.teile.iter().map(|t| t.0.as_str()))
        .collect();
    let (r, antwort) = ui.allocate_exact_size(
        vec2(ui.available_width(), (h - 135.).max(195.)),
        Sense::click_and_drag(),
    );
    let basis = Massstab::einpassen(r, bildpunkte(&zeilen, &k.strecken, ix, &teile, plan));
    if hin {
        if let Some(f) = aktiv {
            k.mitte = Some(f.p);
            k.zoom = (r.width().min(r.height()) / (7. * basis.skala)).clamp(1., 500.);
        }
    }
    if antwort.double_clicked() {
        k.mitte = None;
        k.zoom = 1.;
    }
    k.bewegen(ui, &antwort, &basis);
    let v = basis.neu(k.mitte, k.zoom);
    let p = ui.painter_at(r);
    p.rect_filled(r, 4., PAPER);
    p.rect_stroke(r, 4., Stroke::new(1_f32, EDGE), StrokeKind::Inside);
    huelle(&p, &v, geschoss(plan, ix), b, ix, &teile);
    let mut titel = None;
    let mut anzahl_s = 0usize;
    for s in k.strecken.iter().filter(|s| im_bild(s, ix, &teile)) {
        let betont = teile.contains(format!("route/{}", s.id).as_str());
        zeichne_rohr(&p, &v, s, betont);
        if betont || (aktiv.is_none() && k.strecken.len() == 1) {
            titel = Some(s);
        }
        anzahl_s += 1;
    }
    for f in &zeilen {
        if Some(f.schluessel.as_str()) != fokus {
            kennung_am_punkt(&p, &v, f, false);
        }
    }
    if let Some(f) = aktiv {
        kennung_am_punkt(&p, &v, f, true);
    }
    massleiste(&p, &v);
    let nah = antwort.hover_pos().and_then(|q| {
        zeilen
            .iter()
            .map(|f| (*f, v.bild(f.p).distance(q)))
            .filter(|(_, l)| *l <= 14.)
            .min_by(|a, b| a.1.total_cmp(&b.1))
    });
    let mut tat = None;
    if let Some((f, _)) = nah {
        if antwort.clicked() {
            tat = Some(Tat::Waehlen(f.schluessel.clone()));
        }
        antwort
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text(format!("{}\n{}", f.titel, f.lage(b)));
    }
    if let Some(s) = titel {
        let q = s.rohr();
        ui.label(bold(&s.titel, 14.).color(TEAL));
        ui.label(
            format!(
                "{:.0} × {:.0} mm · Achshöhen {:.3} und {:.3} m über Projekt-Null",
                2000. * q.halb[0],
                2000. * q.halb[1],
                q.z[0],
                q.z[1]
            )
            .replace('.', ","),
        );
    } else {
        ui.label(format!(
            "Strecken im Plan {anzahl_s} · Markierungen {}",
            zeilen.len()
        ));
    }
    ui.small("Marke auswählen · Mausrad zum Zoomen · Ziehen zum Verschieben");
    tat
}
