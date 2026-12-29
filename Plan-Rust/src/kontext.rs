//! Rechtsklickmenüs in Grundriss und 3D. Sie rufen dieselben Operationen auf
//! wie Werkzeugleiste, Tastatur und Eigenschaften.
use crate::{app::*, einstieg::Action, kern::*};
use eframe::egui::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Ziel {
    /// In 3D steht das Bauteil erst nach der Antwort der Trefferprüfung fest.
    Warten,
    Bauteil(u32),
    Auswahl,
    Treppe(crate::treppe::Kennung),
    /// Mehrschichtige Decke (BIM-12).
    Decke(u32),
    /// Text oder Beschriftung (CAD-14).
    Text(u32),
    /// Von Hand versetzte Maßzahl oder Beschriftung (PLN-07).
    Schild(u32),
    /// Stütze oder Träger (CAD-13).
    Tragwerk(crate::stuetze::Teil),
    /// Dach nach Index (BIM-13).
    Dach(usize),
    /// Dachfenster oder anderer Einbau, Nummer in der Liste (BIM-24).
    Dacheinbau(usize),
    /// BIM-38
    Vorbau(usize),
    /// Bewegungsfläche (BAA-01).
    Bewegung(u32),
    Leer,
}
#[derive(Clone, Copy, Debug)]
pub(crate) struct Menue {
    pub(crate) ziel: Ziel,
    pub(crate) punkt: Pt,
    /// Aus der 3D-Ansicht geöffnet. Sie kann neben dem Grundriss liegen.
    pub(crate) modell: bool,
    pass: u64,
}

pub(crate) fn punkt(ui: &mut Ui, label: &str, taste: &str) -> bool {
    aktiv(ui, true, label, taste)
}
pub(crate) fn aktiv(ui: &mut Ui, an: bool, label: &str, taste: &str) -> bool {
    let r = ui.add_enabled(
        an,
        Button::new(RichText::new(label).size(13.5))
            .shortcut_text(RichText::new(taste).size(12.).color(SUB))
            .frame(false)
            .min_size(vec2(ui.available_width(), 30.)),
    );
    if r.hovered() {
        ui.painter()
            .rect_filled(r.rect, 6, TEAL.gamma_multiply(0.10));
    }
    #[cfg(test)]
    ui.ctx()
        .data_mut(|d| d.insert_temp(Id::new(("Kontext", label)), r.rect));
    let click = r.clicked();
    if click {
        ui.close_menu();
    }
    click
}
fn kopf(ui: &mut Ui, text: String) {
    ui.add_space(2.);
    ui.label(bold(text, 12.5).color(SUB));
    ui.separator();
}

impl Plan {
    /// Das Menü gilt immer für das, was danach auch hervorgehoben ist.
    pub(crate) fn kontext_setzen(&mut self, ziel: Ziel, p: Pt, modell: bool) {
        self.masse.offen = None;
        match ziel {
            Ziel::Bauteil(id) if self.sel != Some(id) => self.select(Some(id)),
            Ziel::Leer | Ziel::Treppe(_) | Ziel::Dach(_) | Ziel::Dacheinbau(_) | Ziel::Vorbau(_) => self.select(None),
            Ziel::Decke(id) => {
                self.select(None);
                self.decke.gewaehlt = Some(id);
            }
            Ziel::Tragwerk(t) => {
                self.select(None);
                self.decke.gewaehlt = None;
                self.stuetze.gewaehlt = Some(t);
            }
            _ => {}
        }
        self.masse.menue = Some(Menue {
            ziel,
            punkt: p,
            modell,
            pass: 0,
        });
    }
    /// Ein Menü zählt nur so lange als offen, wie seine Ansicht es zeichnet.
    pub(crate) fn kontext_offen(&self, c: &Context) -> bool {
        self.masse
            .menue
            .is_some_and(|m| m.pass > 0 && m.pass + 1 >= c.cumulative_pass_nr())
    }
    pub(crate) fn kontext_zeigen(&mut self, r: &Response, modell: bool) {
        let Some(m) = self.masse.menue.filter(|m| m.modell == modell) else {
            return;
        };
        let esc = m.pass > 0 && r.ctx.input(|i| i.key_pressed(Key::Escape));
        let offen = !esc && self.tool == Tool::Select && self.proposal.is_none() && {
            r.context_menu(|ui| self.kontext_ui(ui));
            r.context_menu_opened()
        };
        if !offen {
            self.masse.menue = None;
        } else if let Some(m) = &mut self.masse.menue {
            m.pass = r.ctx.cumulative_pass_nr();
        }
    }
    fn kontext_ui(&mut self, ui: &mut Ui) {
        ui.set_min_width(252.);
        ui.set_max_width(252.);
        ui.spacing_mut().item_spacing.y = 1.;
        let Some(m) = self.masse.menue else {
            ui.close_menu();
            return;
        };
        match m.ziel {
            Ziel::Warten => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(txt("Bauteil wird bestimmt …"));
                });
            }
            Ziel::Bauteil(id) => match find(&self.doc, id).cloned() {
                Some(i) => self.kontext_bauteil(ui, i, m),
                None => ui.close_menu(),
            },
            Ziel::Auswahl => self.kontext_auswahl(ui),
            Ziel::Treppe(k) => {
                kopf(ui, format!("Treppe{}", k.zusatz()));
                if punkt(ui, "Treppe bearbeiten", "G") {
                    self.pick_model_stair(k)
                }
                // BIM-27: weiteres Treppenhaus im selben Geschosspaar.
                if punkt(ui, "Weitere Treppe zeichnen", "") {
                    self.treppe_starten()
                }
                if punkt(ui, "L- oder U-Treppe …", "") {
                    self.open_turns()
                }
                // BIM-16: Form, Breite, Laufrichtung, Geländer, Typ, Öffnung.
                ui.separator();
                self.treppe_kontext(ui, k);
            }
            Ziel::Decke(id) => {
                self.kontext_decke(ui, id, m.punkt);
                // BIM-11: Auch über einer Decke lässt sich der Raum als Luftraum wählen.
                self.kontext_teilgeschoss_bei(ui, m.punkt);
                self.kontext_erschliessung(ui, m.punkt); // BIM-16
                self.kontext_raumtyp(ui, m.punkt); // BIM-35
                self.kontext_halle(ui, m.punkt); // BIM-42
                self.kontext_balkon(ui, m.punkt); // BIM-32
                self.kontext_ausbau(ui, m.punkt); // BIM-17
                self.kontext_bewegung_raum(ui, m.punkt); // BAA-01
            }
            Ziel::Text(id) => self.kontext_text(ui, id),
            Ziel::Schild(id) => self.kontext_schild(ui, id), // PLN-07
            Ziel::Tragwerk(t) => self.kontext_tragwerk(ui, t),
            Ziel::Dach(ix) => {
                self.kontext_dach(ui, ix, m.punkt);
                self.kontext_entwaesserung(ui, m.punkt); // REG-01
                self.kontext_gruendach(ui, ix); // BIM-23
                self.kontext_flachdach(ui, ix); // BIM-25
                self.kontext_solar(ui, m.punkt); // BIM-22
                self.kontext_dacheinbauten(ui, m.punkt); // BIM-24
                self.kontext_dachsicherheit(ui, m.punkt); // BIM-26
            }
            Ziel::Dacheinbau(ix) => self.kontext_dacheinbau(ui, ix), // BIM-24
            Ziel::Vorbau(ix) => self.kontext_vorbau(ui, ix), // BIM-38
            Ziel::Bewegung(id) => self.kontext_bewegung(ui, id), // BAA-01
            Ziel::Leer => self.kontext_leer(ui, m),
        }
        self.kontext_achsen_fundament(ui, m); // BIM-33
    }
    fn kontext_bauteil(&mut self, ui: &mut Ui, i: Item, m: Menue) {
        let id = i.id;
        kopf(ui, format!("{} {id}", name(i.kind)));
        let plan = !m.modell;
        if plan && !matches!(i.kind, Kind::Light | Kind::Air) {
            let label = match i.kind {
                Kind::Door | Kind::Window => "Breite ändern",
                Kind::Circle => "Radius ändern",
                Kind::Dim => "Maß ändern",
                _ => "Länge ändern",
            };
            if punkt(ui, label, "") {
                self.masszahl_auswahl(id)
            }
        }
        match i.kind {
            Kind::Wall => {
                if plan {
                    for (kind, label, taste) in [
                        (Kind::Door, "Tür hier einsetzen", "T"),
                        (Kind::Window, "Fenster hier einsetzen", "F"),
                    ] {
                        if punkt(ui, label, taste) {
                            self.oeffnung_einsetzen(id, m.punkt, kind)
                        }
                    }
                }
                ui.columns(2, |cols| {
                    for (col, kind, label) in [
                        (0, Kind::Door, "Tür mittig"),
                        (1, Kind::Window, "Fenster mittig"),
                    ] {
                        if punkt(&mut cols[col], label, "") {
                            self.oeffnung_einsetzen(id, (i.a + i.b) * 0.5, kind)
                        }
                    }
                });
                ui.separator();
                if punkt(ui, "Wandaufbau", "D") {
                    self.detail_link()
                }
                let kopf = crate::schichten::target_height(&self.doc, &self.book, &i);
                if let Some(z) = kopf.ok().filter(|z| (z - i.height).abs() > 1e-6) {
                    let mm = (z - i.height) * 1000.;
                    if punkt(ui, &format!("Bis Unterkante Decke ({mm:+.0} mm)"), "") {
                        if let Err(e) = self.connect_top(id) {
                            self.note(e, true)
                        }
                    }
                }
                self.giebel_menue(ui, id, m.punkt); // BIM-13
                // BIM-15: Bekleidung oder Pfosten und Riegel vor dieser Wand.
                if punkt(ui, "Fassade …", "") {
                    self.fassade_oeffnen(id)
                }
                if punkt(ui, "Wandform …", "") {
                    self.wandform_oeffnen(id) // BIM-46
                }
                self.kontext_achsen(ui, crate::achsen::Glied::Wand(id)); // BIM-33
                self.kontext_vorbauten(ui, m.punkt); // BIM-38
                if punkt(ui, "Glastrennwand …", "") {
                    self.glaswand_oeffnen(id) // BIM-39
                }
                if punkt(ui, "Querschnitt hier", "") {
                    self.section_at(&i)
                }
                if plan {
                    if punkt(ui, "Versatz …", "O") {
                        self.open_offset()
                    }
                    if punkt(ui, "Trimmen und verbinden …", "Z") {
                        self.open_join()
                    }
                    if punkt(ui, "Umformen …", "") {
                        self.open_reshape("")
                    }
                }
            }
            Kind::Door | Kind::Window => {
                if let Some(wand) = find(&self.doc, i.host) {
                    let mitte = wand.a.dist(wand.b) * 0.5;
                    let versatz = mitte - i.opening_center(wand);
                    if aktiv(ui, versatz.abs() > 1e-6, "Mittig ausrichten", "") {
                        let mut neu = i.clone();
                        neu.set_opening_span(wand, mitte, i.a.dist(i.b));
                        self.execute(&[Op::Set { item: neu }]);
                    }
                }
                if i.kind == Kind::Door {
                    let mut neu = i.clone();
                    if punkt(ui, "Band wechseln", "") {
                        neu.reverse_hinge()
                    }
                    if punkt(ui, "Öffnungsseite wechseln", "") {
                        neu.back_swing = !neu.back_swing
                    }
                    if neu != i {
                        self.execute(&[Op::Set { item: neu }]);
                    }
                    self.kontext_bewegung_tuer(ui, &i, m.punkt); // BAA-01
                }
                ui.separator();
                if punkt(ui, "Maße in der Ansicht …", "") {
                    self.open_grips("")
                }
                if i.kind == Kind::Window {
                    if punkt(ui, "Fensterfamilie …", "") {
                        self.open_families("")
                    }
                    if punkt(ui, "Anschlussdetail", "D") {
                        self.detail_link()
                    }
                }
                if punkt(ui, "Anschluss ausarbeiten …", "") {
                    self.anschlussdetail_oeffnen(id) // DET-03
                }
                if punkt(ui, "Querschnitt hier", "") {
                    self.section_at(&i)
                }
                if plan && punkt(ui, "Als Serie anordnen …", "B") {
                    self.open_series(id)
                }
                // BIM-14: Anschlag, Bauart, Teilung und Verschattung.
                self.oeffnung_kontext(ui, &i);
            }
            Kind::Line => {
                ui.separator();
                if punkt(ui, "Versatz …", "O") {
                    self.open_offset()
                }
                if punkt(ui, "Trimmen und verbinden …", "Z") {
                    self.open_join()
                }
            }
            _ => {}
        }
        if i.kind == Kind::Wall || i.kind.is_opening() {
            ui.separator();
            if punkt(ui, "Typ ändern …", "") {
                self.typliste_oeffnen(crate::typwahl::Ziel::Bauteil(id), None)
            }
            if punkt(ui, "Quellen am Bauteil …", "") {
                self.open_sources(Some(id))
            }
            if punkt(ui, "Änderungsfolgen …", "") {
                self.open_impact()
            }
        }
        self.kontext_raumtypteil(ui, id); // BIM-35
        ui.separator();
        // UX-06: Das Bauteil ist gewählt und wird der Bezug des Auftrags.
        if punkt(ui, "Agent fragen …", "Strg+J") {
            self.agent_oeffnen()
        }
        if plan && punkt(ui, "Kopieren und platzieren", "Strg+D") {
            self.start_group(&[id]);
            self.choose_group_mode(true);
        }
        let n = self.doc.items.iter().filter(|v| v.host == id).count();
        let text = match n {
            0 => "Löschen".into(),
            1 => "Löschen mit 1 Öffnung".into(),
            n => format!("Löschen mit {n} Öffnungen"),
        };
        if punkt(ui, &text, "Entf") {
            self.execute(&[Op::Delete { id }]);
        }
    }
    fn kontext_auswahl(&mut self, ui: &mut Ui) {
        let ids = self.highlighted().to_vec();
        kopf(ui, format!("{} Bauteile", ids.len()));
        if punkt(ui, "Kopieren und platzieren", "Strg+D") {
            self.choose_group_mode(true)
        }
        if punkt(ui, "Verschieben", "Strg+M") {
            self.choose_group_mode(false)
        }
        if punkt(ui, "Umformen …", "") {
            self.open_reshape("")
        }
        if punkt(ui, "Agent fragen …", "Strg+J") {
            self.agent_oeffnen()
        }
        ui.separator();
        if punkt(ui, "Auswahl aufheben", "Esc") {
            self.clear_group()
        }
        if punkt(ui, "Löschen", "Entf") {
            // Öffnungen entfallen mit ihrer Wand. Doppelte Aufträge vermeiden.
            let ops: Vec<_> = ids
                .iter()
                .filter(|id| {
                    find(&self.doc, **id).is_some_and(|i| i.host == 0 || !ids.contains(&i.host))
                })
                .map(|id| Op::Delete { id: *id })
                .collect();
            if self.execute(&ops) {
                self.clear_group()
            }
        }
    }
    fn kontext_leer(&mut self, ui: &mut Ui, m: Menue) {
        let p = m.punkt;
        if m.modell {
            kopf(ui, "Modell".into());
            if punkt(ui, "Alles zeigen", "Pos1") {
                self.view.home()
            }
            if punkt(ui, "Zum Grundriss", "") {
                self.run_entry_action(Action::Plan)
            }
            if punkt(ui, "Möbel und Materialien …", "") {
                self.open_furniture()
            }
            return;
        }
        let rooms =
            crate::raeume::im_projekt(&self.doc, &self.book, self.book.index());
        let raum = rooms.iter().find(|r| innen(&r.punkte, p));
        kopf(
            ui,
            raum.map_or_else(
                || "Grundriss".into(),
                |r| format!("Raum · {:.2} m²", r.flaeche).replace('.', ","),
            ),
        );
        let hier = if self.snap {
            snap(&self.doc, p, 8. / self.scale as f64, self.grid, None).0
        } else {
            p
        };
        for (t, label, taste) in [
            (Tool::Draw(Kind::Wall), "Wand hier beginnen", "W"),
            (Tool::Box, "Raum hier beginnen", "R"),
            (Tool::Draw(Kind::Line), "Linie hier beginnen", "L"),
            (Tool::Draw(Kind::Dim), "Maß hier beginnen", "M"),
        ] {
            if punkt(ui, label, taste) {
                self.tool(t);
                self.anchor = Some(hier);
                self.first = Some(hier);
            }
        }
        if raum.is_some() {
            ui.separator();
            for (kind, label, taste) in [
                (Kind::Light, "Leuchte hier", "E"),
                (Kind::Air, "Luftauslass hier", "A"),
            ] {
                if punkt(ui, label, taste) {
                    let item = Item {
                        kind,
                        a: hier,
                        b: hier,
                        ..Item::default()
                    };
                    self.execute(&[Op::Add { item }]);
                }
            }
            if punkt(ui, "Raumbuch …", "") {
                self.open_rooms()
            }
            self.kontext_ausbau(ui, p); // BIM-17
            self.kontext_luft(ui, p); // LUE-03
            self.kontext_heizlast(ui, p); // HEI-01
            self.kontext_zonen(ui, p); // ENE-01, KUE-01
            self.kontext_bewegung_raum(ui, p); // BAA-01
        }
        // BIM-11: Raum als Luftraum oder Teilgeschoss, vorhandene Bereiche ändern.
        let kontur = raum.map(|r| r.punkte.clone());
        self.kontext_teilgeschoss(ui, kontur, p);
        self.kontext_erschliessung(ui, p); // BIM-16
        self.kontext_raumtyp(ui, p); // BIM-35
        self.kontext_halle(ui, p); // BIM-42
        self.kontext_balkon(ui, p); // BIM-32
        ui.separator();
        if aktiv(ui, !self.doc.items.is_empty(), "Alles auswählen", "Strg+A") {
            let ids: Vec<_> = self.doc.items.iter().map(|i| i.id).collect();
            self.start_group(&ids);
        }
        if punkt(ui, "Alles einpassen", "Pos1") {
            self.fit = true
        }
        if punkt(ui, "Agent fragen …", "Strg+J") {
            self.agent_oeffnen()
        }
        if aktiv(ui, !self.back.is_empty(), "Rückgängig", "Strg+Z") {
            self.history(false)
        }
    }
    fn oeffnung_einsetzen(&mut self, wand: u32, p: Pt, kind: Kind) {
        if self.zeichenvorgabe(kind).typ.is_some() {
            self.typmasse_uebernehmen(kind);
        }
        let breite = if kind == Kind::Door {
            self.door
        } else {
            self.window
        };
        match opening(&self.doc, wand, p, kind, breite) {
            Ok(mut item) => {
                // BIM-14: Höhe, Brüstung und Anschlag wie beim Werkzeug, samt Leertaste.
                self.oeffnung.vorgabe(&mut item);
                // Gleicher Weg wie das Werkzeug. Ein gewählter Türtyp gilt auch hier.
                if crate::typwahl::ausfuehren(self, &[Op::Add { item }]) {
                    self.select(self.doc.items.last().map(|i| i.id));
                }
            }
            Err(e) => self.note(e, true),
        }
    }
}
fn innen(ring: &[Pt], p: Pt) -> bool {
    let mut drin = false;
    for (n, a) in ring.iter().enumerate() {
        let b = ring[(n + 1) % ring.len()];
        if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
            drin = !drin
        }
    }
    drin
}
