//! Schmale Infoleiste für das aktive Werkzeug (Archicad-Prinzip): Typ,
//! Referenzlinie, Maße, Geometriemethode und Kettenzeichnen. Die Werte gelten
//! für das nächste Bauteil. Ausgewählte Bauteile ändert die rechte Spalte.
use super::*;
use crate::kern::Kind;

fn trenner(ui: &mut Ui) {
    let (r, _) = ui.allocate_exact_size(vec2(11., 22.), Sense::hover());
    ui.painter()
        .vline(r.center().x, r.y_range(), Stroke::new(1f32, EDGE));
}

/// Kompaktes Maßfeld in Metern mit Komma, wie in der Eigenschaftenspalte.
fn mass(ui: &mut Ui, titel: &str, wert: &mut f64, grenzen: std::ops::RangeInclusive<f64>) {
    ui.label(txt(titel));
    ui.add_sized(
        [70., 26.],
        DragValue::new(wert)
            .speed(0.01)
            .range(grenzen)
            .clamp_existing_to_range(false)
            .suffix(" m")
            .custom_formatter(|v, _| format!("{v:.3}").trim_end_matches('0').trim_end_matches('.').replace('.', ","))
            .custom_parser(|s| s.trim().replace(',', ".").parse::<f64>().ok().filter(|v| v.is_finite())),
    )
    .on_hover_text(format!("{titel} für das nächste Bauteil"));
}

fn segment(ui: &mut Ui, an: bool, text: &str, hinweis: &str) -> bool {
    ui.selectable_label(an, text).on_hover_text(hinweis).clicked()
}

impl Plan {
    /// Platz für die Bauteiltyp-Auswahl: Das Widget der Typwahl (UX-04,
    /// `crate::typwahl::leiste`) zeigt Typ, Schnittvorschau und bei Wänden
    /// Referenzlinie und Oberkante. Bei gewähltem Bauteil „Typ ändern …“.
    pub(crate) fn typwahl_platz(&mut self, ui: &mut Ui) {
        let werkzeug = self.tool;
        // Die Typwahl bricht im schmalen Bereich um. In der Leiste bleibt sie
        // einzeilig und scrollt waagerecht mit, statt die Leiste zu erhöhen.
        let h = ui.available_height();
        ui.allocate_ui_with_layout(vec2(1600., h), Layout::left_to_right(Align::Center), |ui| {
            crate::typwahl::leiste(ui, self, werkzeug)
        });
    }

    pub(crate) fn infoleiste(&mut self, c: &Context, niedrig: bool) {
        let hoehe = if niedrig { 38. } else { 42. };
        TopBottomPanel::top("tools")
            .frame(
                Frame::new()
                    .fill(WHITE)
                    .inner_margin(Margin::symmetric(12, 0))
                    .stroke(Stroke::new(1f32, EDGE)),
            )
            .exact_height(hoehe)
            .show(c, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing.x = 5.;
                    // Rechts bleiben Rückgängig, Wiederholen und Raumflächen
                    // stehen. Längere Werkzeugangaben scrollen in der Leiste.
                    let rechts = if ui.available_width() > 520. { 190. } else { 76. };
                    let breit = ui.available_width() - rechts;
                    ui.allocate_ui(vec2(breit, hoehe), |ui| {
                        // Die Leiste darf nie höher werden: ein Panel wächst
                        // sonst mit dem Inhalt und verschiebt die Zeichenfläche.
                        let aus = ScrollArea::horizontal()
                            .id_salt("infoleiste")
                            .scroll_bar_visibility(scroll_area::ScrollBarVisibility::AlwaysHidden)
                            .auto_shrink([false, true])
                            .show(ui, |ui| {
                                ui.horizontal_centered(|ui| self.infoleiste_werkzeug(ui, breit))
                            });
                        // UX-06: Läuft die Leiste über den Rand, zeigt ein Pfeil
                        // an der Kante, dass es weitergeht. Ein Klick blättert.
                        let sicht = aus.inner_rect;
                        let links = aus.state.offset.x;
                        let rechts = aus.content_size.x - sicht.width() - links;
                        #[cfg(test)]
                        ui.ctx().data_mut(|d| d.insert_temp(Id::new("Infoleiste Rest"), rechts));
                        for (weiter, rest) in [(true, rechts), (false, links)] {
                            if rest <= 6. {
                                continue;
                            }
                            let feld = if weiter {
                                Rect::from_min_max(pos2(sicht.right() - 26., sicht.top()), sicht.right_bottom())
                            } else {
                                Rect::from_min_max(sicht.left_top(), pos2(sicht.left() + 26., sicht.bottom()))
                            };
                            let r = ui
                                .interact(feld, ui.id().with(("infoleiste-blättern", weiter)), Sense::click())
                                .on_hover_text(if weiter {
                                    "Weitere Angaben zum Werkzeug zeigen"
                                } else {
                                    "Zurück zum Anfang der Leiste"
                                });
                            let p = ui.painter_at(sicht);
                            p.rect_filled(feld, 0, WHITE);
                            let kante = if weiter { feld.left() } else { feld.right() };
                            p.vline(kante, feld.y_range().shrink(5.), Stroke::new(1f32, EDGE));
                            let m = feld.center();
                            let d = if weiter { 1. } else { -1. };
                            p.add(Shape::line(
                                vec![m + vec2(-3. * d, -6.), m + vec2(3. * d, 0.), m + vec2(-3. * d, 6.)],
                                Stroke::new(2f32, if r.hovered() { TEAL } else { INK }),
                            ));
                            #[cfg(test)]
                            if weiter {
                                ui.ctx().data_mut(|d| d.insert_temp(Id::new("Infoleiste weiter"), feld));
                            }
                            if r.clicked() {
                                let mut st = aus.state;
                                let schritt = (sicht.width() * 0.7).max(80.) * d;
                                st.offset.x = (links + schritt).clamp(0., (aus.content_size.x - sicht.width()).max(0.));
                                st.store(ui.ctx(), aus.id);
                            }
                        }
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        self.infoleiste_rechts(ui)
                    });
                });
            });
    }

    fn infoleiste_werkzeug(&mut self, ui: &mut Ui, breit: f32) {
        let frei = self.proposal.is_none();
        let werkzeug = Werkzeug::von(self.tool)
            .or(self.decke_aktiv().then_some(Werkzeug::Decke))
            .or(self.text_aktiv().then_some(Werkzeug::Text))
            .or(self.stuetze_aktiv().then_some(Werkzeug::Stuetze))
            .or(self.achsen_aktiv().then_some(Werkzeug::Achsen)) // BIM-33
            .or(self.treppe_aktiv().then_some(Werkzeug::Treppe))
            .or(self.teilgeschoss_aktiv().then_some(Werkzeug::Luftraum)) // BIM-11
            .or(self.dach_aktiv().then_some(Werkzeug::Dach));
        let (symbol, titel) = match werkzeug {
            Some(w) => (w.eintrag().symbol, w.eintrag().name),
            None => match self.tool {
                Tool::Pan => ("pan", "Verschieben"),
                Tool::Draw(Kind::Light) => ("light", "Leuchte"),
                Tool::Draw(Kind::Air) => ("air", "Luftauslass"),
                _ => ("select", self.tool.title()),
            },
        };
        let (r, _) = ui.allocate_exact_size(vec2(24., 24.), Sense::hover());
        symbole::zeichnen(ui.painter(), r.center(), symbol, TEAL);
        let baum = self.cad_breite(ui.ctx()) >= BREIT && self.book.house.is_some();
        if self.cad_breite(ui.ctx()) > 0. && !baum {
            ui.label(bold(titel, 13.5));
        } else {
            // UX-06: Ohne Werkzeugspalte (kleines Fenster) öffnet der Name des
            // Werkzeugs die ganze Palette als Menü.
            let knopf = Button::new(bold(format!("{titel}      "), 13.5))
                .fill(WHITE)
                .stroke(Stroke::new(1f32, EDGE))
                .corner_radius(9)
                .min_size(vec2(0., 28.));
            let r = menu::menu_custom_button(ui, knopf, |ui| self.werkzeugmenue(ui))
                .response
                .on_hover_text("Alle Werkzeuge");
            let m = r.rect.right_center() - vec2(13., -1.);
            ui.painter().add(Shape::convex_polygon(
                vec![m + vec2(-4., -3.), m + vec2(4., -3.), m + vec2(0., 3.)],
                SUB,
                Stroke::NONE,
            ));
            #[cfg(test)]
            ui.ctx().data_mut(|d| d.insert_temp(Id::new("Werkzeugmenü"), r.rect));
        }
        trenner(ui);
        ui.add_enabled_ui(frei, |ui| match self.tool {
            Tool::Draw(Kind::Wall) | Tool::Box => {
                // Typ, Referenzlinie und Oberkante aus der Typwahl (UX-04).
                self.typwahl_platz(ui);
                trenner(ui);
                mass(ui, "Stärke", &mut self.thick, 0.001..=20.);
                trenner(ui);
                let wand = self.tool == Tool::Draw(Kind::Wall);
                let einzeln = wand && self.rahmen.methode == Methode::Einzeln;
                if segment(ui, einzeln, "Einzeln", "Jede Wand endet nach dem zweiten Punkt") {
                    self.rahmen.methode = Methode::Einzeln;
                    if !wand {
                        self.tool(Tool::Draw(Kind::Wall))
                    }
                }
                if segment(ui, wand && !einzeln, "Zug", "Kettenzeichnen: der Endpunkt beginnt die nächste Wand") {
                    self.rahmen.methode = Methode::Zug;
                    if !wand {
                        self.tool(Tool::Draw(Kind::Wall))
                    }
                }
                if segment(ui, !wand, "Rechteck", "Vier Wände über zwei Ecken · R") && wand {
                    self.tool(Tool::Box)
                }
            }
            Tool::Draw(k @ (Kind::Door | Kind::Window)) => {
                self.typwahl_platz(ui);
                trenner(ui);
                let wert = if k == Kind::Door { &mut self.door } else { &mut self.window };
                mass(ui, "Breite", wert, 0.001..=1000.);
                self.oeffnung_leiste(ui, k); // BIM-14
                if breit > 980. {
                    trenner(ui);
                    ui.label(txt("Mitte auf der Wand setzen · Tab wechselt zum Abstand"));
                }
            }
            Tool::Draw(Kind::Line) => {
                let einzeln = self.rahmen.methode == Methode::Einzeln;
                if segment(ui, einzeln, "Einzeln", "Jede Linie endet nach dem zweiten Punkt") {
                    self.rahmen.methode = Methode::Einzeln
                }
                if segment(ui, !einzeln, "Zug", "Kettenzeichnen: der Endpunkt beginnt die nächste Linie") {
                    self.rahmen.methode = Methode::Zug
                }
            }
            // CAD-14: Textmodus, Größe, Ausrichtung, Rahmen und Hinweislinie.
            Tool::Pan if self.text_aktiv() => self.text_leiste(ui),
            Tool::Select if self.sel.is_none() && self.text.gewaehlt.is_some() => self.text_leiste(ui),
            // BIM-12: Deckentyp, Konturart und Geschossplatte.
            // CAD-13: Stützentyp, Raster und Träger.
            Tool::Pan if self.stuetze_aktiv() => self.typwahl_platz(ui),
            Tool::Pan if self.achsen_aktiv() => self.achsen_leiste(ui), // BIM-33
            Tool::Select if self.sel.is_none() && self.stuetze.gewaehlt.is_some() => self.typwahl_platz(ui),
            Tool::Pan if self.decke_aktiv() => self.typwahl_platz(ui),
            // BIM-16: Treppentyp, Form, Laufmaße und Schrittmaß.
            Tool::Pan if self.treppe_aktiv() => self.typwahl_platz(ui),
            // BIM-13: Dachform, Neigung, Traufhöhe, Überstand und Dachtyp.
            Tool::Pan if self.dach_aktiv() => self.dach_infoleiste(ui),
            Tool::Select if self.sel.is_none() && self.decke.gewaehlt.is_some() => self.typwahl_platz(ui),
            Tool::Select => {
                if baum {
                    for (_,liste) in super::palette::GRUPPEN.iter().skip(1) {
                        for e in *liste {
                            let aktiv = self.werkzeug_aktiv(e.werkzeug);
                            let (r,a)=ui.allocate_exact_size(vec2(29.,30.),Sense::click());
                            if aktiv || a.hovered() {ui.painter().rect_filled(r,4,SOFT);}
                            symbole::zeichnen(ui.painter(),r.center(),e.symbol,if aktiv{TEAL}else{INK});
                            a.widget_info(||WidgetInfo::selected(WidgetType::SelectableLabel,frei,aktiv,e.name));
                            let taste=e.taste.map(super::palette::taste).unwrap_or("");
                            if a.on_hover_text(format!("{}    {taste}\n{}",e.name,e.hinweis)).clicked() && frei && e.werkzeug.verfuegbar(){
                                self.werkzeug(e.werkzeug);
                            }
                        }
                        trenner(ui);
                    }
                }
                let auswahl = self.sel.and_then(|id| find(self.current(), id));
                if let Some(i) = auswahl {
                    let (kind, id) = (i.kind, i.id);
                    ui.label(bold(format!("{} {id}", name(kind)), 13.).color(TEAL));
                    if matches!(kind, Kind::Wall | Kind::Door | Kind::Window) && self.proposal.is_none() {
                        // Typ ändern über dieselbe Liste wie beim Zeichnen.
                        trenner(ui);
                        self.typwahl_platz(ui);
                    }
                } else if breit > 760. && !baum {
                    ui.label(txt("Bauteil wählen oder Rahmen ziehen · Rechtsklick zeigt passende Befehle"));
                }
            }
            _ => {
                if breit > 760. {
                    ui.label(txt(if self.anchor.is_some() {
                        "Nächsten Punkt setzen oder Maß tippen · Esc beendet"
                    } else {
                        "Ersten Punkt setzen · Esc beendet"
                    }));
                }
            }
        });
    }

    fn infoleiste_rechts(&mut self, ui: &mut Ui) {
        let frei = self.proposal.is_none();
        for redo in [true, false] {
            let moeglich = frei && if redo { !self.future.is_empty() } else { !self.back.is_empty() };
            ui.add_enabled_ui(moeglich, |ui| {
                if crate::bedienung::key(ui, 30., 30., if redo { "redo" } else { "undo" }, "", false, false)
                    .on_hover_text(if redo { "Wiederholen   Strg+Y" } else { "Rückgängig   Strg+Z" })
                    .clicked()
                {
                    self.history(redo)
                }
            });
        }
        if ui.available_width() > 230. {
            trenner(ui);
            ui.toggle_value(&mut self.ng.stamps, "Raumflächen");
        }
    }
}
