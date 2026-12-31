//! Vom ausgewählten Konflikt zur betreffenden Stelle im Geschoss.
//! Das Ziel gehört ausschließlich zur geprüften Modellfassung.
use super::*;

#[derive(Clone, Copy)]
pub(in crate::kollision) struct Fokus {
    stand: [u64; 2],
    ix: usize,
    mitte: Pt,
    einpassen: bool,
    automassstab: Option<f32>,
}

impl Plan {
    /// Listenbefehl und Fensterprobe verwenden dieselbe Auswahl.
    pub(crate) fn kollision_zur_fundstelle(&mut self) -> R<()> {
        if self.kollision.pending() || self.anchor.is_some() || self.first.is_some() {
            return Err("Zuerst die laufende Eingabe übernehmen oder abbrechen.".into());
        }
        self.floor_change_ready()?;
        let stand = self.modellrevision();
        let k = self
            .kollision
            .wahl
            .as_ref()
            .ok_or("Zuerst einen Befund auswählen.")?;
        let b = self
            .kollision
            .befunde(stand)
            .and_then(|e| e.befunde.iter().find(|b| &b.schluessel == k))
            .ok_or("Der Befund gehört zu einem früheren Stand. Aktuelle Prüfung abwarten.")?;
        let f = Fokus {
            stand,
            ix: b.ix,
            mitte: b.p,
            einpassen: true,
            automassstab: None,
        };
        if !f.mitte.x.is_finite() || !f.mitte.y.is_finite() {
            return Err("Lage des Befunds prüfen.".into());
        }
        if f.ix != self.book.index() && !self.switch_floor(f.ix) {
            return Err("Das Geschoss lässt sich gerade nicht wechseln.".into());
        }
        self.tool(crate::app::Tool::Select);
        self.single_plan();
        self.kollision.open = false;
        self.kollision.fokus = Some(f);
        Ok(())
    }

    /// Während die Modelltabelle und die Seitenleisten eingeblendet werden,
    /// gehört die Fundstelle weiter in die Mitte der freien Zeichenfläche.
    /// Bei einer Handbewegung oder einem geänderten Zoom endet die Bindung.
    pub(crate) fn kollision_zentriert(&self) -> bool {
        self.kollision.fokus.is_some_and(|f| {
            f.automassstab == Some(self.scale)
                && self.center == f.mitte
                && f.ix == self.book.index()
                && f.stand == self.modellrevision()
        })
    }

    /// Die verfügbare Fläche steht erst nach dem Schließen des
    /// Prüfbereichs fest. Danach hat die Handsteuerung wieder Vorrang.
    pub(crate) fn kollision_einpassen(&mut self, r: Rect) {
        let Some(f) = self.kollision.fokus else {
            return;
        };
        if self.modellrevision() != f.stand || self.book.index() != f.ix {
            self.kollision.fokus = None;
            self.kollision.wahl = None;
            return;
        }
        if (f.einpassen || self.kollision_zentriert()) && r.is_positive() && r.is_finite() {
            self.center = f.mitte;
            self.scale = (r.width() / 10.).min(r.height() / 5.5).clamp(16., 190.);
            self.fit = false;
            self.section.panes.fitted = None;
            self.kollision.fokus = Some(Fokus {
                einpassen: false,
                automassstab: Some(self.scale),
                ..f
            });
        }
    }

    pub(crate) fn kollision_rueckweg(&mut self, ui: &mut Ui, p: &Painter, o: Pos2, scale: f32) {
        let Some(f) = self.kollision.fokus else {
            return;
        };
        let revision = self.modellrevision();
        if f.einpassen || self.kollision.open || f.stand != revision || self.book.index() != f.ix {
            return;
        }
        let Some(key) = self.kollision.wahl.as_ref() else {
            return;
        };
        let Some(b) = self.kollision.befunde(revision).and_then(|e| {
            e.befunde
                .iter()
                .find(|b| &b.schluessel == key && b.ix == f.ix)
        }) else {
            return;
        };
        let ort = o + vec2(f.mitte.x as f32, f.mitte.y as f32) * scale;
        let feld = p.clip_rect().shrink(8.);
        let Some(r) = rahmen(feld, ort) else { return };
        let innen = feld.contains(ort);
        let farbe = farbe(&b.zustand);
        let zu = Rect::from_min_size(r.right_top() + vec2(-27., 1.), vec2(26., 26.));
        let klein = r.height() < 80.;
        let mut zum = r;
        zum.max.x = zu.left();
        let zeigen = ui
            .interact(
                zum,
                ui.id().with("kollision-befund-zurueck"),
                Sense::click(),
            )
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text(format!(
                "{}\n{}\n{}",
                b.titel,
                b.lage(&self.book),
                if innen {
                    "Zurück zur Kollisionsprüfung"
                } else {
                    "Fundstelle erneut zentrieren"
                }
            ));
        let aus = ui
            .interact(
                zu,
                ui.id().with("kollision-hinweis-schliessen"),
                Sense::click(),
            )
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text("Markierung der Fundstelle schließen");
        if innen && !r.expand(12.).contains(ort) {
            let e = r.clamp(ort);
            let start = ort + (e - ort).normalized() * 12.;
            p.line_segment([start, e], Stroke::new(4.0_f32, WHITE));
            p.line_segment([start, e], Stroke::new(1.3_f32, farbe));
        }
        let rand = if zeigen.hovered() {
            TEAL
        } else {
            Color32::from_rgb(185, 200, 209)
        };
        p.rect_filled(r, 5, WHITE);
        p.rect_stroke(r, 5, Stroke::new(1_f32, rand), StrokeKind::Inside);
        p.rect_filled(
            Rect::from_min_size(r.min + vec2(2., 3.), vec2(3., r.height() - 6.)),
            2,
            farbe,
        );
        let x = r.left() + 12.;
        let zeile = |y: f32, inhalt: String, f: Color32| {
            let mut j = eframe::egui::text::LayoutJob::simple_singleline(
                inhalt,
                FontId::proportional(13.),
                f,
            );
            j.wrap.max_width = (zu.left() - x - 3.).max(20.);
            j.wrap.max_rows = 1;
            j.wrap.break_anywhere = true;
            let g = p.layout_job(j);
            p.galley(pos2(x, r.top() + y), g, f);
        };
        zeile(
            6.,
            format!("{} · {}", b.art.titel(), b.zustand.titel()),
            farbe,
        );
        if !klein {
            zeile(25., b.teile[0].1.clone(), INK);
            zeile(43., b.teile[1].1.clone(), INK);
        }
        let zurueck = if innen { "Zum Befund" } else { "Zentrieren" };
        zeile(
            r.height() - 22.,
            format!("{zurueck}  ·  Z {:.3} m", b.z).replace('.', ","),
            TEAL,
        );
        p.text(
            zu.center(),
            Align2::CENTER_CENTER,
            "×",
            FontId::proportional(18.),
            if aus.hovered() { INK } else { SUB },
        );
        if aus.clicked() {
            self.kollision.fokus = None;
            self.kollision.wahl = None;
        } else if zeigen.clicked() {
            if innen {
                self.kollision_oeffnen(None);
            } else {
                self.kollision.fokus = Some(Fokus {
                    einpassen: true,
                    ..f
                });
            }
            ui.ctx().request_repaint();
        }
    }
}

/// Eine kurze Fahne links oder rechts der Stelle. Bei wenig Platz
/// oberhalb bzw. unterhalb platzieren und die zweite Zeile einklappen.
fn rahmen(feld: Rect, ort: Pos2) -> Option<Rect> {
    if feld.width() < 170. || feld.height() < 100. {
        return None;
    }
    let breit = feld.width().min(288.);
    let hoch = if feld.width() < 385. || feld.height() < 245. {
        52.
    } else {
        86.
    };
    let links = ort.x > feld.center().x;
    let x = if links {
        ort.x - breit - 48.
    } else {
        ort.x + 48.
    };
    let y = if ort.y > feld.center().y {
        ort.y - hoch - 28.
    } else {
        ort.y + 28.
    };
    let dx = x.clamp(feld.left(), (feld.right() - breit).max(feld.left()));
    let dy = y.clamp(feld.top(), (feld.bottom() - hoch).max(feld.top()));
    let r = Rect::from_min_size(pos2(dx, dy), vec2(breit, hoch));
    if !feld.contains(ort) {
        return Some(Rect::from_min_size(feld.min, r.size()));
    }
    if !r.expand(12.).contains(ort) {
        return Some(r);
    }
    // In sehr flachen Ansichten auf die gegenüberliegende Kante gehen.
    let y = if ort.y >= feld.center().y {
        feld.top()
    } else {
        feld.bottom() - 52.
    };
    let kleiner = Rect::from_min_size(pos2(dx, y), vec2(breit, 52.));
    (!kleiner.expand(12.).contains(ort)).then_some(kleiner)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fundstelle_und_rueckweg_folgen_dem_geprueften_stand() {
        let c = Context::default();
        let mut p = Box::new(Plan::new(&c));
        p.konto.ohne_ki();
        p.kollision_zeigen(0);
        let k = p.kollision.wahl.clone().unwrap();
        let ort = p
            .kollision
            .befunde(p.modellrevision())
            .unwrap()
            .befunde
            .iter()
            .find(|b| b.schluessel == k)
            .unwrap()
            .p;
        p.perspective = true;
        p.kollision_zur_fundstelle().unwrap();
        assert!(!p.perspective && !p.kollision.open);
        let r = Rect::from_min_size(Pos2::ZERO, vec2(920., 680.));
        p.kollision_einpassen(r);
        assert!(p.center.dist(ort) < 1e-6 && (p.scale - 92.).abs() < 1e-3);
        let klein = Rect::from_min_size(egui::pos2(84., 30.), vec2(920., 330.));
        assert!(p.kollision_zentriert());
        p.kollision_einpassen(klein);
        assert!(p.center.dist(ort) < 1e-6 && (p.scale - 60.).abs() < 1e-3);
        p.kollision_einpassen(r);
        assert!(p.center.dist(ort) < 1e-6 && (p.scale - 92.).abs() < 1e-3);
        p.scale = 100.;
        assert!(!p.kollision_zentriert());
        p.kollision_einpassen(klein);
        assert_eq!(p.scale, 100.);
        p.center.x += 1.;
        p.kollision_einpassen(r);
        assert!(
            (p.center.x - ort.x - 1.).abs() < 1e-6,
            "Handbewegung beibehalten"
        );
        let o = r.center() - vec2(p.center.x as f32, p.center.y as f32) * p.scale;
        let z = o + vec2(ort.x as f32, ort.y as f32) * p.scale;
        let schild = rahmen(r.shrink(8.), z).unwrap();
        assert!(r.contains_rect(schild) && !schild.expand(8.).contains(z));
        let pos = schild.center();
        for status in [None, Some(true), Some(false)] {
            let mut input = RawInput {
                screen_rect: Some(r),
                ..Default::default()
            };
            input.events.push(Event::PointerMoved(pos));
            if let Some(pressed) = status {
                input.events.push(Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Default::default(),
                });
            }
            let _ = c.run(input, |ctx| {
                CentralPanel::default().frame(Frame::NONE).show(ctx, |ui| {
                    let maler = ui.painter_at(r);
                    p.kollision_rueckweg(ui, &maler, o, p.scale);
                });
            });
        }
        assert!(p.kollision.open && p.kollision.wahl.as_ref() == Some(&k));
        p.kollision_zur_fundstelle().unwrap();
        let mut d = p.doc.clone();
        d.items[0].b.x = 7.;
        p.try_commit_all(d, p.book.clone(), false).unwrap();
        p.kollision_einpassen(r);
        assert!(p.kollision.fokus.is_none() && p.kollision.wahl.is_none());
        assert!(p.kollision_zur_fundstelle().is_err());
    }
    #[test]
    fn zurueck_auch_nach_dem_verschieben() {
        let r = Rect::from_min_size(pos2(80., 160.), vec2(290., 180.));
        for z in [
            r.center(),
            r.right_bottom(),
            r.left_top(),
            pos2(-1024., 255.),
        ] {
            let s = rahmen(r, z).unwrap();
            assert!(r.contains_rect(s) && !s.expand(8.).contains(z));
        }
        assert!(rahmen(Rect::NOTHING, r.center()).is_none());
    }
}
