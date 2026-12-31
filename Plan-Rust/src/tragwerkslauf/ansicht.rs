//! Rechenwerte am Bauteil: Abschnitt in den Eigenschaften und Farben im
//! Grundriss. Ein veraltetes Ergebnis liefert keine Werte.
use super::{falltitel, fenster::HINWEIS};
use crate::app::{bold, txt, Plan, SUB, TEAL, WARNUNG};
use crate::ausbau::ansicht::komma;
use crate::kern::{Kind, Pt};
use eframe::egui::*;

impl Plan {
    /// Abschnitt „Rechenwert“ für ein Bauteil. Ohne Lauf erscheint nichts.
    pub(crate) fn tragwerkslauf_eigenschaften(&self, ui: &mut Ui, key: &str) {
        let f = &self.tragwerkslauf;
        if !f.gerechnet() {
            return;
        }
        ui.add_space(4.);
        ui.separator();
        let ergebnis = f.gueltig(self.tragwerkslauf_revision());
        let veraltet = ergebnis.is_none();
        let kopf = if veraltet {
            ui.label(bold("Rechenwert · Veraltet", 13.).color(WARNUNG))
        } else {
            ui.label(bold("Rechenwert", 13.))
        };
        // Beim Sprung zum gewählten Bauteil und beim Wechsel der Gültigkeit
        // einmal zum Ergebnis führen. Danach bleibt der Inspektor frei scrollbar.
        if f.auswahl == key {
            let id = ui.make_persistent_id("tragwerkslauf.ziel");
            let ziel = (key.to_owned(), veraltet);
            let wechsel = ui.data_mut(|d| {
                if d.get_temp::<(String, bool)>(id).as_ref() == Some(&ziel) {
                    return false;
                }
                d.insert_temp(id, ziel);
                true
            });
            if wechsel {
                kopf.scroll_to_me(Some(Align::Center));
            }
        }
        let Some(e) = ergebnis else {
            ui.label(txt("Im Fenster „Tragwerk · Probelauf“ neu rechnen.").color(WARNUNG));
            return;
        };
        let Some(fall) = e.faelle.get(f.fall) else {
            return;
        };
        ui.label(txt(falltitel(&fall.name)).color(SUB));
        match fall.werte.get(key) {
            Some(w) if fall.staebe.contains_key(key) => {
                let max = fall.staebe[key]
                    .iter()
                    .flatten()
                    .map(|s| s.wert[4].hypot(s.wert[5]))
                    .fold(0., f64::max);
                ui.label(format!(
                    "Weg {} mm · Biegemoment am Stabschnitt bis {} kNm",
                    komma(w.weg_mm, 2),
                    komma(max, 2)
                ));
            }
            Some(w) => {
                ui.label(txt(format!(
                    "Weg {} mm · Moment {} kNm/m",
                    komma(w.weg_mm, 2),
                    komma(w.moment_knm_m, 1)
                )));
            }
            None => {
                for (id, b) in e.bilanz.iter().filter(|(_, b)| b.objekt == key) {
                    if let Some(w) = fall.werte.get(id) {
                        ui.label(format!(
                            "{id} · Weg {} mm · Moment {} kNm/m",
                            komma(w.weg_mm, 2),
                            komma(w.moment_knm_m, 1)
                        ));
                    }
                    ui.label(format!("{} · {:?} · {}", b.titel, b.funktion, b.quelle));
                }
            }
        }
        if e.ungeklaert.iter().any(|k| k == key) {
            ui.label(txt("Rolle nur nach Wanddicke angenommen.").color(WARNUNG));
        }
        ui.label(txt(HINWEIS).color(SUB));
    }

    /// KOD-06: Rechenwert dieses Bauteils. `None` ohne gültigen Lauf oder
    /// wenn der Lauf dafür keinen Wert liefert.
    pub(crate) fn tragwerkslauf_wert(&self, key: &str) -> Option<String> {
        if !self.tragwerkslauf.gerechnet() {
            return None;
        }
        let e = self.tragwerkslauf.gueltig(self.tragwerkslauf_revision())?;
        let fall = e.faelle.get(self.tragwerkslauf.fall)?;
        let w = fall.werte.get(key).or_else(|| {
            e.bilanz
                .iter()
                .filter(|(_, b)| b.objekt == key)
                .filter_map(|(k, _)| fall.werte.get(k))
                .max_by(|a, b| a.weg_mm.total_cmp(&b.weg_mm))
        })?;
        if fall.staebe.contains_key(key) {
            return Some(format!(
                "{} · Stab · Weg {} mm",
                falltitel(&fall.name),
                komma(w.weg_mm, 2)
            ));
        }
        let (weg, moment) = (komma(w.weg_mm, 2), komma(w.moment_knm_m, 1));
        Some(format!(
            "{} · Weg {weg} mm · Moment {moment} kNm/m",
            falltitel(&fall.name)
        ))
    }

    /// Tragende Wände des Geschosses nach ihrer größten Verschiebung färben.
    pub(crate) fn tragwerkslauf_zeichnen(&self, p: &Painter, o: Pos2, scale: f32) {
        let f = &self.tragwerkslauf;
        if !f.offen {
            return;
        }
        if !f.auswahl.is_empty() {
            if let Ok((modell, _)) = self.tragbild() {
                let map = |a: [f64; 3]| o + vec2(a[0] as f32, a[1] as f32) * scale;
                for t in modell.teile_zu(&f.auswahl) {
                    if t.frei() {
                        let ring = &t.fach.kontur;
                        for (&a, &b) in ring.iter().zip(ring.iter().cycle().skip(1)) {
                            p.line_segment([map(a), map(b)], Stroke::new(4.0_f32, TEAL));
                        }
                    } else if let Some([a, b]) = t.fach.linie {
                        p.line_segment([map(a), map(b)], Stroke::new(5.0_f32, TEAL));
                        p.circle_stroke(map(a), 7., Stroke::new(3.0_f32, TEAL));
                    }
                }
            }
        }
        let Some(fall) = f
            .gueltig(self.tragwerkslauf_revision())
            .and_then(|e| e.faelle.get(f.fall))
        else {
            return;
        };
        let groesst = fall.werte.values().fold(0., |m: f64, w| m.max(w.weg_mm));
        if groesst <= 0. {
            return;
        }
        let map = |q: Pt| o + vec2(q.x as f32, q.y as f32) * scale;
        for w in self.doc.items.iter().filter(|i| i.kind == Kind::Wall) {
            let key = crate::tragangaben::wand(&self.book, w.id);
            let Some(v) = fall.werte.get(&key) else {
                continue;
            };
            let (a, b) = (map(w.a), map(w.b));
            let anteil = (v.weg_mm / groesst) as f32;
            let farbe = TEAL.lerp_to_gamma(WARNUNG, anteil);
            p.line_segment([a, b], Stroke::new(5_f32, farbe));
            if a.distance(b) > 70. {
                let galley = p.layout_no_wrap(
                    format!("{} mm", komma(v.weg_mm, 2)),
                    FontId::proportional(12.),
                    farbe,
                );
                let r = Rect::from_center_size(a + (b - a) * 0.5, galley.size() + vec2(8., 4.));
                p.rect_filled(r, 4., Color32::WHITE);
                p.galley(r.min + vec2(4., 2.), galley, farbe);
            }
        }
    }
}
