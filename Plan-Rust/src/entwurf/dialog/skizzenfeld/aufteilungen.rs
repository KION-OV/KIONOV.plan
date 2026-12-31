//! Verschiedene Grundrisse für dieselbe Fassade vergleichen. Der Wechsel
//! ändert nur die Skizze und steht im selben Verlauf wie jede Handkorrektur.
use super::*;

struct Muster {
    vorschlag: Sketch,
    info: String,
    hinweise: Vec<String>,
    bild: Doc,
    bilanz: raumplan::Bilanz,
}

pub(super) struct Vergleich {
    epoch: u64,
    auftrag: String,
    form: raumplan::Form,
    tuer: Option<f64>,
    muster: Vec<Muster>,
}

impl Vergleich {
    pub(super) fn neu(
        epoch: u64,
        e: &raumplan::Eingabe,
        entwuerfe: Vec<Sketch>,
        p: &Plan,
        plot: Option<&Plot>,
    ) -> R<Self> {
        let mut muster = Vec::new();
        let mut fehler = None;
        for s in entwuerfe {
            match s.prepare(p, None, plot) {
                Ok(q) => {
                    let ix = if s.hausaufbau.is_some() {
                        q.book.index()
                    } else {
                        s.level
                    };
                    let d = q.book.house.as_ref().map_or(&q.doc, |h| h.doc(&q.doc, ix));
                    let bilanz = raumplan::Bilanz::neu(&s, d, &q.book, ix);
                    let (info, hinweise) = bilanz.unterschiede();
                    muster.push(Muster {
                        vorschlag: s,
                        info,
                        hinweise,
                        bild: d.clone(),
                        bilanz,
                    });
                }
                Err(e) => {
                    if fehler.is_none() {
                        fehler = Some(e)
                    }
                }
            }
        }
        if muster.is_empty() {
            return Err(fehler.unwrap_or_else(|| "Keine passende Anordnung.".into()));
        }
        Ok(Self {
            epoch,
            auftrag: e.auftrag.clone(),
            form: e.form,
            tuer: e.innentuer,
            muster,
        })
    }
    /// Zeichnung und Flächen stammen aus demselben bereits geprüften Modell.
    /// Bei einer Änderung bleibt nur die aktuelle Handskizze sichtbar.
    pub(super) fn bild(
        &self,
        p: &Plan,
        s: &Sketch,
        e: &raumplan::Eingabe,
    ) -> Option<(&Doc, &raumplan::Bilanz)> {
        let q = self.muster.get(self.aktuell(p, s, e)?)?;
        Some((&q.bild, &q.bilanz))
    }
    pub(super) fn erste(&self) -> Sketch {
        self.muster[0].vorschlag.clone()
    }
    fn aktuell(&self, p: &Plan, s: &Sketch, e: &raumplan::Eingabe) -> Option<usize> {
        if self.epoch != p.revision.epoch()
            || e.form != self.form
            || e.auftrag != self.auftrag
            || e.innentuer != self.tuer
        {
            return None;
        }
        self.muster.iter().position(|m| &m.vorschlag == s)
    }
}

impl Pad {
    pub(super) fn varianten_zeigen(
        &mut self,
        ui: &mut Ui,
        p: &Plan,
        plot: Option<&Plot>,
    ) -> R<bool> {
        let Some(v) = &self.varianten else {
            return Ok(false);
        };
        let Some(aktiv) = v.aktuell(p, &self.state.0, &self.teilung) else {
            self.varianten = None;
            return Ok(false);
        };
        if v.muster.len() < 2 {
            return Ok(false);
        }
        ui.separator();
        ui.label(bold("Aufteilungen vergleichen", 15.));
        let mut wahl = aktiv;
        let breite = ((ui.available_width() - 2. * ui.spacing().item_spacing.x)
            / v.muster.len() as f32)
            .clamp(62., 135.);
        ui.horizontal_wrapped(|ui| {
            for (i, m) in v.muster.iter().enumerate() {
                let name = format!("Entwurf {}", i + 1);
                let (r, antwort) = ui.allocate_exact_size(vec2(breite, 83.), Sense::click());
                antwort.widget_info(|| {
                    egui::WidgetInfo::selected(
                        egui::WidgetType::SelectableLabel,
                        true,
                        i == aktiv,
                        name.as_str(),
                    )
                });
                let stift = ui.painter_at(r);
                let farbe = if aktiv == i { TEAL } else { INK };
                let hell = if aktiv == i || antwort.hovered() {
                    Color32::from_rgb(224, 243, 243)
                } else {
                    WHITE
                };
                stift.rect_filled(r, 3., hell);
                stift.rect_stroke(
                    r,
                    3.,
                    Stroke::new(
                        if aktiv == i || antwort.has_focus() {
                            2.
                        } else {
                            0.7_f32
                        },
                        farbe,
                    ),
                    egui::StrokeKind::Inside,
                );
                miniatur(
                    &stift,
                    r.shrink(7.).translate(vec2(0., -7.)),
                    &m.vorschlag,
                    farbe,
                );
                stift.text(
                    r.center_bottom() - vec2(0., 5.),
                    Align2::CENTER_BOTTOM,
                    format!("{}", i + 1),
                    FontId::proportional(14.),
                    farbe,
                );
                if antwort.on_hover_text(&m.info).clicked() {
                    wahl = i
                }
            }
        });
        if wahl != aktiv {
            let neu = v.muster[wahl].vorschlag.clone();
            // Der Bezug zum Grundstück kann sich ohne Modellwechsel ändern.
            neu.prepare(p, None, plot)?;
            self.state.0 = neu;
            self.selected = None;
            self.reset_tool(Tool::Move);
            return Ok(true);
        }
        let m = &v.muster[aktiv];
        ui.label(&m.info);
        for h in &m.hinweise {
            ui.colored_label(RED, h);
        }
        ui.small(
            "Manuelle Änderungen beenden den Vergleich. Die aktuelle Aufteilung bleibt erhalten.",
        );
        Ok(false)
    }
}

fn miniatur(p: &egui::Painter, r: Rect, s: &Sketch, farbe: Color32) {
    let Ok(v) = s.placement() else { return };
    let ort = |q| {
        let a = v.world(q);
        egui::pos2(a.x as f32, a.y as f32)
    };
    let mut begr = Rect::NOTHING;
    for &q in &s.lines.ring {
        begr.extend_with(ort(q));
    }
    let faktor =
        (r.width() / begr.width().max(0.001)).min((r.height() - 17.) / begr.height().max(0.001));
    let punkt = |q| r.center() + (ort(q) - begr.center()) * faktor;
    for (i, [a, b]) in s.lines.edges().enumerate() {
        let dick: f32 = if i < s.lines.ring.len() { 1.7 } else { 0.9 };
        p.line_segment([punkt(a), punkt(b)], Stroke::new(dick, farbe));
    }
    for &(wand, t, _, fenster) in &s.lines.cuts {
        if let Some([a, b]) = s.lines.edges().nth(wand) {
            let m = punkt(lerp(a, b, t));
            if fenster {
                p.circle_filled(m, 1.9, Color32::from_rgb(0, 123, 185));
            } else if wand < s.lines.ring.len() {
                p.circle_filled(m, 3.8, WHITE);
                p.circle_filled(m, 2.8, TEAL);
            } else {
                p.circle_filled(m, 2.4, WHITE);
                p.circle_stroke(m, 1.8, Stroke::new(1.0_f32, TEAL));
            }
        }
    }
}
