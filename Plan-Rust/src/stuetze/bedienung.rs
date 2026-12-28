//! Anbindung des Stützenwerkzeugs an Zeichenfläche, Infoleiste,
//! Eigenschaften und Rechtsklickmenü. Jede Änderung geht als
//! [`Auftrag`](super::Auftrag) über die gemeinsame Fachoperation.
use super::werkzeug::{fang, schraffur, treffer, Modus};
use super::{
    stoff, tragstoffe, typ, typen_fuer, Art, Auftrag, Bezug, Hoehen, Kante, Profilreihe, Querschnitt, Schraffur,
    Teil, PROFILGROESSEN,
};
use crate::app::{bold, txt, Plan, Tool, EDGE, INK, RED, SUB, TEAL, WHITE};
use crate::kern::Pt;
use eframe::egui::*;

impl Plan {
    /// Das Stützenwerkzeug ist gewählt. Wie das Deckenwerkzeug nutzt es intern
    /// das Verschiebewerkzeug, damit die übrigen Zeichenwerkzeuge keine Klicks
    /// auswerten. Jeder Werkzeugwechsel beendet es dadurch von selbst.
    pub(crate) fn stuetze_aktiv(&self) -> bool {
        self.stuetze.aktiv && self.tool == Tool::Pan && !self.decke.aktiv
    }

    /// Palette „Stütze“ oder Taste C.
    pub(crate) fn stuetze_starten(&mut self) {
        // UX-05: `tool` beendet die übrigen Werkzeuge zentral.
        self.tool(Tool::Pan);
        self.stuetze.aktiv = true;
        self.note(format!("{} · {}", self.stuetze.modus.titel(), self.stuetze.modus.hinweis()), false);
    }

    /// Stütze oder Träger der aktiven Ebene unter dem Punkt.
    pub(crate) fn tragwerk_bei(&self, p: Pt) -> Option<Teil> {
        treffer(&self.book.tragwerk, self.book.index(), p, 6. / self.scale.max(1e-6) as f64)
    }

    /// Führt einen Auftrag aus und meldet Fehler in der Statuszeile.
    pub(crate) fn tragwerk_auftrag(&mut self, a: Auftrag) -> bool {
        match a.ausfuehren(self) {
            Ok(_) => true,
            Err(e) => {
                self.note(e, true);
                false
            }
        }
    }

    /// Klicks und Tasten auf der Zeichenfläche. Liefert `true`, wenn das
    /// Stützenwerkzeug die Eingabe übernommen hat.
    pub(crate) fn stuetze_eingabe(&mut self, ui: &Ui, resp: &Response, raw: Pt, q: Pt, hit: Option<u32>) -> bool {
        let ebene = self.book.index();
        if !self.stuetze_aktiv() {
            if self.stuetze.aktiv {
                self.stuetze.beenden();
            }
            if self.tool == Tool::Select && resp.clicked() && !ui.input(|i| i.modifiers.shift) {
                self.stuetze.gewaehlt = hit.is_none().then(|| self.tragwerk_bei(raw)).flatten();
                if self.stuetze.gewaehlt.is_some() {
                    // Eine Stütze steht oft auf einer Decke. Gewählt ist das
                    // oberste Bauteil.
                    self.decke.gewaehlt = None;
                    self.decke.fenster = false;
                } else {
                    self.stuetze.fenster = false;
                }
            }
            if self.tool == Tool::Select && resp.double_clicked() && hit.is_none() && self.stuetze.gewaehlt.is_some() {
                self.stuetze.fenster = true;
            }
            if let Some(t) = self.stuetze.gewaehlt.filter(|_| self.sel.is_none()) {
                if !ui.ctx().wants_keyboard_input() && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Delete)) {
                    self.tragwerk_auftrag(Auftrag::Entfernen { teil: t });
                    self.stuetze.gewaehlt = None;
                    self.stuetze.fenster = false;
                }
            }
            if !self.teil_da(self.stuetze.gewaehlt) {
                self.stuetze.gewaehlt = None;
                self.stuetze.fenster = false;
            }
            return false;
        }
        let tol = 10. / self.scale.max(1e-6) as f64;
        let (q, _) = fang(&self.book.tragwerk, ebene, raw, (q, ""), tol);
        if !ui.ctx().wants_keyboard_input() {
            let (texte, enter, zurueck) = ui.input(|i| {
                let t: Vec<String> = i
                    .events
                    .iter()
                    .filter_map(|e| match e {
                        Event::Text(s) if !i.modifiers.command => Some(s.clone()),
                        Event::Paste(s) => Some(s.trim().to_owned()),
                        _ => None,
                    })
                    .collect();
                (t, i.key_pressed(Key::Enter), i.key_pressed(Key::Backspace))
            });
            for t in texte {
                self.stuetze.tippen(&t);
            }
            if zurueck && self.stuetze.eingabe.pop().is_none() {
                self.stuetze.start = None;
            }
            if enter && !self.stuetze.eingabe.trim().is_empty() {
                match self.stuetze.punkt(q) {
                    Ok(p) => self.stuetze_setzen(p, ebene),
                    Err(e) => self.note(e, true),
                }
            }
        }
        if resp.clicked() {
            match self.stuetze.punkt(q) {
                Ok(p) => self.stuetze_setzen(p, ebene),
                Err(e) => self.note(e, true),
            }
        }
        if resp.secondary_clicked() && !self.stuetze.abbrechen() {
            self.tool(Tool::Select);
        }
        true
    }

    fn stuetze_setzen(&mut self, p: Pt, ebene: usize) {
        let vorher = (self.book.tragwerk.naechste_stuetze(), self.book.tragwerk.naechster_traeger());
        if let Some(a) = self.stuetze.setzen(p, ebene) {
            let traeger = matches!(a, Auftrag::Traeger { .. });
            if self.tragwerk_auftrag(a) {
                self.stuetze.gewaehlt = Some(if traeger { Teil::Traeger(vorher.1) } else { Teil::Stuetze(vorher.0) });
            } else if traeger {
                // Fehlgeschlagener Träger: neu ansetzen.
                self.stuetze.start = None;
            }
        }
    }

    fn teil_da(&self, t: Option<Teil>) -> bool {
        match t {
            Some(Teil::Stuetze(id)) => self.book.tragwerk.stuetzen.contains_key(&id),
            Some(Teil::Traeger(id)) => self.book.tragwerk.traeger.contains_key(&id),
            None => true,
        }
    }

    /// Stützen und Träger der aktiven Ebene und die Vorschau des Werkzeugs.
    pub(crate) fn tragwerk_zeichnen(&self, p: &Painter, r: Rect, o: Pos2, scale: f32, zeiger: Option<Pt>) {
        let map = |a: Pt| o + vec2(a.x as f32, a.y as f32) * scale;
        let ebene = self.book.index();
        let t = &self.book.tragwerk;
        // Träger liegen über der Schnittebene: gestrichelt mit Achse.
        for tr in t.traeger.values().filter(|x| x.ebene == ebene) {
            let an = self.stuetze.gewaehlt == Some(Teil::Traeger(tr.id));
            let farbe = if an { TEAL } else { INK.gamma_multiply(0.75) };
            let mut ring: Vec<Pos2> = tr.kontur().into_iter().map(map).collect();
            ring.push(ring[0]);
            p.extend(Shape::dashed_line(&ring, Stroke::new(if an { 2.2f32 } else { 1.2 }, farbe), 7., 4.));
            p.extend(Shape::dashed_line(&[map(tr.a), map(tr.b)], Stroke::new(0.8f32, farbe), 12., 3.));
            let mitte = map(Pt::new((tr.a.x + tr.b.x) / 2., (tr.a.y + tr.b.y) / 2.));
            p.text(
                mitte + vec2(0., -10.),
                Align2::CENTER_BOTTOM,
                format!("{} · {}", tr.kennung(), tr.querschnitt.text()),
                FontId::proportional(10.5),
                farbe,
            );
        }
        for s in t.stuetzen.values().filter(|x| x.ebene == ebene) {
            let an = self.stuetze.gewaehlt == Some(Teil::Stuetze(s.id));
            stuetze_grundriss(p, s, &map, scale, an);
        }
        if !self.stuetze_aktiv() {
            return;
        }
        let Some(z) = zeiger else {
            return;
        };
        let tol = 10. / scale.max(1e-6) as f64;
        let (z, art) = fang(t, ebene, z, (z, ""), tol);
        let m = self.stuetze.punkt(z);
        let ziel = m.as_ref().copied().unwrap_or(z);
        let w = &self.stuetze;
        if let Some(tt) = typ(&w.typ_stuetze).filter(|_| w.modus != Modus::Traeger) {
            for f in w.vorschau(ziel) {
                let k: Vec<Pos2> = tt
                    .querschnitt
                    .kontur_lokal()
                    .into_iter()
                    .map(|a| map(f + super::drehe(a, w.drehung)))
                    .collect();
                p.add(Shape::closed_line(k, Stroke::new(1.6f32, TEAL)));
            }
        }
        if let (Modus::Traeger, Some(a)) = (w.modus, w.start) {
            p.line_segment([map(a), map(ziel)], Stroke::new(2f32, TEAL));
            p.circle_filled(map(a), 3.5, TEAL);
        }
        let at = map(ziel);
        p.circle_filled(at, 5., WHITE);
        p.circle_stroke(at, 5., Stroke::new(1.8f32, TEAL));
        let text = if m.is_err() {
            format!("{}   ·   Maß prüfen", w.eingabe)
        } else if !w.eingabe.is_empty() {
            format!("{}   ·   Enter", w.eingabe)
        } else {
            let fang = if art.is_empty() { String::new() } else { format!(" · {art}") };
            match (w.modus, w.start) {
                (Modus::Traeger, Some(a)) => {
                    format!("{:.3} m   ·   Ende setzen{fang}", a.dist(ziel)).replace('.', ",")
                }
                (Modus::Traeger, None) => format!("Trägeranfang{fang}"),
                (Modus::Raster, _) => format!("Raster {} × {}{fang}", w.nx, w.ny),
                (Modus::Stuetze, _) => match w.letzte {
                    Some(l) => format!("dx {:.3} · dy {:.3}{fang}", ziel.x - l.x, ziel.y - l.y).replace('.', ","),
                    None => format!("Stütze setzen{fang}"),
                },
            }
        };
        crate::flaeche::tag(p, r, at + vec2(14., 16.), &text, if m.is_ok() { TEAL } else { RED });
    }

    /// Eigenschaften der gewählten Stütze oder des gewählten Trägers am
    /// rechten Rand.
    pub(crate) fn stuetze_fenster(&mut self, c: &Context) {
        let Some(teil) = self.stuetze.gewaehlt.filter(|_| self.stuetze.fenster) else {
            return;
        };
        let h = Hoehen::aus(&self.book);
        let mut offen = true;
        let mut auftraege = Vec::new();
        let mut tragangabe = None; // STR-01
        let tw = self.book.tragwerk.clone();
        Window::new(format!("Eigenschaften {}", teil.kennung()))
            .id(Id::new("stuetze-eigenschaften"))
            .open(&mut offen)
            .anchor(Align2::RIGHT_TOP, vec2(-12., 96.))
            .default_width(300.)
            .resizable(false)
            .collapsible(false)
            .show(c, |ui| {
                // Mit der Tragfunktion bleibt das Fenster auch im niedrigen Feld erreichbar.
                let hoch = (c.screen_rect().height() - 170.).max(240.);
                ScrollArea::vertical().max_height(hoch).show(ui, |ui| {
                    match teil {
                        Teil::Stuetze(id) => {
                            if let Some(s) = tw.stuetzen.get(&id) {
                                stuetze_inhalt(ui, s, &h, &mut auftraege)
                            }
                        }
                        Teil::Traeger(id) => {
                            if let Some(t) = tw.traeger.get(&id) {
                                traeger_inhalt(ui, t, &h, &mut auftraege)
                            }
                        }
                    }
                    let key = crate::tragangaben::stab(teil);
                    tragangabe = crate::tragangaben::eigenschaften(ui, &self.book, &key);
                });
            });
        if !offen {
            self.stuetze.fenster = false;
        }
        for a in auftraege {
            self.tragwerk_auftrag(a);
        }
        if let Some(a) = tragangabe {
            self.tragangabe_auftrag(&a);
        }
    }

    /// Rechtsklickmenü für Stütze oder Träger.
    pub(crate) fn kontext_tragwerk(&mut self, ui: &mut Ui, teil: Teil) {
        use crate::kontext::punkt;
        let tw = self.book.tragwerk.clone();
        let (titel, art, aktuell) = match teil {
            Teil::Stuetze(id) => match tw.stuetzen.get(&id) {
                Some(s) => (format!("Stütze {} · {}", s.kennung(), s.querschnitt.text()), Art::Stuetze, s.typ.clone()),
                None => return ui.close_menu(),
            },
            Teil::Traeger(id) => match tw.traeger.get(&id) {
                Some(t) => (format!("Träger {} · {}", t.kennung(), t.querschnitt.text()), Art::Traeger, t.typ.clone()),
                None => return ui.close_menu(),
            },
        };
        ui.add_space(2.);
        ui.label(bold(titel, 12.5).color(SUB));
        ui.separator();
        if punkt(ui, "Eigenschaften …", "Doppelklick") {
            self.stuetze.gewaehlt = Some(teil);
            self.stuetze.fenster = true;
        }
        let mut auftrag = None;
        ui.menu_button("Querschnitt", |ui| {
            for t in typen_fuer(art) {
                if ui.selectable_label(t.id == aktuell, t.titel()).clicked() {
                    auftrag = Some(Auftrag::Typ { teil, typ: t.id.into() });
                    ui.close_menu();
                }
            }
        });
        if let Teil::Stuetze(id) = teil {
            let s = &tw.stuetzen[&id];
            ui.menu_button("Drehen", |ui| {
                for (label, w) in [("+90°", s.drehung + 90.), ("−90°", s.drehung - 90.), ("45°", 45.), ("Zurück auf 0°", 0.)] {
                    if punkt(ui, label, "") {
                        auftrag = Some(Auftrag::Drehen { stuetze: id, drehung: w });
                    }
                }
            });
            ui.menu_button("Kopieren in Reihe", |ui| {
                let (n, dx, dy) = &mut self.stuetze.reihe;
                ui.horizontal(|ui| {
                    ui.label("Anzahl");
                    ui.add(DragValue::new(n).range(1..=100));
                });
                ui.horizontal(|ui| {
                    ui.label("Abstand x");
                    ui.add(DragValue::new(dx).speed(0.05).range(-100.0..=100.0).suffix(" m"));
                    ui.label("y");
                    ui.add(DragValue::new(dy).speed(0.05).range(-100.0..=100.0).suffix(" m"));
                });
                if ui.button("Kopieren").clicked() {
                    auftrag = Some(Auftrag::Reihe { stuetze: id, anzahl: *n, dx: *dx, dy: *dy });
                    ui.close_menu();
                }
            });
            if punkt(ui, "Träger von hier", "") {
                self.stuetze_starten();
                self.stuetze.modus = Modus::Traeger;
                self.stuetze.start = Some(s.fuss);
            }
        }
        // BIM-33
        self.kontext_achsen(ui, match teil {
            Teil::Stuetze(id) => crate::achsen::Glied::Stuetze(id),
            Teil::Traeger(id) => crate::achsen::Glied::Traeger(id),
        });
        ui.separator();
        if punkt(ui, if art == Art::Stuetze { "Stütze löschen" } else { "Träger löschen" }, "Entf") {
            auftrag = Some(Auftrag::Entfernen { teil });
            self.stuetze.gewaehlt = None;
            self.stuetze.fenster = false;
        }
        if let Some(a) = auftrag {
            self.tragwerk_auftrag(a);
        }
    }
}

/// Geschnittener Querschnitt im Grundriss mit Schraffur nach Baustoff.
fn stuetze_grundriss(p: &Painter, s: &super::Stuetze, map: &impl Fn(Pt) -> Pos2, scale: f32, gewaehlt: bool) {
    let rand = if gewaehlt { TEAL } else { INK };
    let schraffur_art = stoff(&s.stoff).map_or(Schraffur::Diagonal, |x| x.schraffur);
    let welt = |a: Pt| s.fuss + super::drehe(a, s.drehung);
    for teil in super::ansicht::teile(&s.querschnitt) {
        let k: Vec<Pt> = teil.into_iter().map(welt).collect();
        let pts: Vec<Pos2> = k.iter().map(|a| map(*a)).collect();
        let fuell = match schraffur_art {
            Schraffur::Stahl => INK,
            Schraffur::Beton => Color32::from_gray(214),
            _ => WHITE,
        };
        p.add(Shape::convex_polygon(pts, fuell, Stroke::NONE));
        // Linienabstand etwa 4 px, im Modell mindestens 1 cm.
        let abstand = (4. / scale.max(1e-6) as f64).max(0.01);
        let linie = Stroke::new(0.7f32, EDGE.gamma_multiply(1.6));
        let zeichne = |w: f64| {
            for (a, b) in schraffur(&k, w + s.drehung, abstand) {
                p.line_segment([map(a), map(b)], linie);
            }
        };
        match schraffur_art {
            Schraffur::Stahl => {}
            Schraffur::Holz => {
                zeichne(45.);
                zeichne(-45.);
            }
            _ => zeichne(45.),
        }
    }
    let mut ring: Vec<Pos2> = s.kontur().into_iter().map(|a| map(a)).collect();
    ring.push(ring[0]);
    p.add(Shape::line(ring, Stroke::new(if gewaehlt { 2.4f32 } else { 1.6 }, rand)));
    if gewaehlt {
        let c = map(s.fuss);
        p.line_segment([c - vec2(6., 0.), c + vec2(6., 0.)], Stroke::new(1f32, TEAL));
        p.line_segment([c - vec2(0., 6.), c + vec2(0., 6.)], Stroke::new(1f32, TEAL));
    }
    let oben = s.kontur().iter().map(|a| map(*a).y).fold(f32::MAX, f32::min);
    p.text(
        pos2(map(s.fuss).x, oben - 3.),
        Align2::CENTER_BOTTOM,
        s.kennung(),
        FontId::proportional(10.5),
        if gewaehlt { TEAL } else { INK.gamma_multiply(0.7) },
    );
}

/// Zahlenfeld, das erst beim Bestätigen übernimmt. Liefert den neuen Wert.
fn feld(ui: &mut Ui, wert: f64, einheit: &str, bereich: std::ops::RangeInclusive<f64>, faktor: f64) -> Option<f64> {
    let mut v = wert * faktor;
    let r = ui.add(
        DragValue::new(&mut v)
            .speed(0.0)
            .range(bereich)
            .suffix(einheit)
            .custom_formatter(|v, _| format!("{v:.3}").trim_end_matches('0').trim_end_matches('.').replace('.', ","))
            .custom_parser(|s| s.trim().replace(',', ".").parse::<f64>().ok().filter(|v| v.is_finite())),
    );
    (r.changed() && (v / faktor - wert).abs() > 1e-9).then_some(v / faktor)
}

fn zeile(ui: &mut Ui, titel: &str, inhalt: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        ui.add_sized([110., 20.], Label::new(txt(titel).color(SUB)));
        inhalt(ui);
    });
}

fn querschnitt_ui(ui: &mut Ui, teil: Teil, q: &Querschnitt, traeger: bool, out: &mut Vec<Auftrag>) {
    let mut neu = None;
    zeile(ui, "Form", |ui| {
        for (titel, an, vorgabe) in [
            ("Rechteck", matches!(q, Querschnitt::Rechteck { .. }), Querschnitt::Rechteck { breite: q.breite().max(0.05), tiefe: q.tiefe().max(0.05) }),
            ("Rund", matches!(q, Querschnitt::Rund { .. }), Querschnitt::Rund { durchmesser: q.breite().max(0.05) }),
            ("Profil", matches!(q, Querschnitt::Profil { .. }), Querschnitt::Profil { reihe: Profilreihe::Heb, nenn: 200 }),
        ] {
            if ui.selectable_label(an, titel).clicked() && !an {
                neu = Some(vorgabe);
            }
        }
    });
    match q {
        Querschnitt::Rechteck { breite, tiefe } => {
            zeile(ui, "Breite", |ui| {
                if let Some(v) = feld(ui, *breite, " cm", 5.0..=200.0, 100.) {
                    neu = Some(Querschnitt::Rechteck { breite: v, tiefe: *tiefe });
                }
            });
            zeile(ui, if traeger { "Höhe" } else { "Tiefe" }, |ui| {
                if let Some(v) = feld(ui, *tiefe, " cm", 5.0..=200.0, 100.) {
                    neu = Some(Querschnitt::Rechteck { breite: *breite, tiefe: v });
                }
            });
        }
        Querschnitt::Rund { durchmesser } => zeile(ui, "Durchmesser", |ui| {
            if let Some(v) = feld(ui, *durchmesser, " cm", 5.0..=200.0, 100.) {
                neu = Some(Querschnitt::Rund { durchmesser: v });
            }
        }),
        Querschnitt::Profil { reihe, nenn } => zeile(ui, "Profil", |ui| {
            for r in [Profilreihe::Hea, Profilreihe::Heb] {
                if ui.selectable_label(*reihe == r, r.label()).clicked() {
                    neu = Some(Querschnitt::Profil { reihe: r, nenn: *nenn });
                }
            }
            ComboBox::from_id_salt(("profil", teil)).selected_text(nenn.to_string()).width(60.).show_ui(ui, |ui| {
                for g in PROFILGROESSEN {
                    if ui.selectable_label(g == *nenn, g.to_string()).clicked() {
                        neu = Some(Querschnitt::Profil { reihe: *reihe, nenn: g });
                    }
                }
            });
        }),
    }
    if let Some(q) = neu {
        out.push(Auftrag::Querschnitt { teil, querschnitt: q });
    }
}

fn typ_ui(ui: &mut Ui, teil: Teil, art: Art, aktuell: &str, angepasst: bool, out: &mut Vec<Auftrag>) {
    zeile(ui, "Typ", |ui| {
        let titel = typ(aktuell).map_or(aktuell.to_owned(), |t| t.titel());
        ComboBox::from_id_salt(("tragtyp", teil))
            .width(170.)
            .selected_text(if angepasst { format!("{titel} (angepasst)") } else { titel })
            .show_ui(ui, |ui| {
                for t in typen_fuer(art) {
                    if ui.selectable_label(t.id == aktuell && !angepasst, t.titel()).clicked() {
                        out.push(Auftrag::Typ { teil, typ: t.id.into() });
                    }
                }
            });
    });
}

fn stoff_ui(ui: &mut Ui, teil: Teil, aktuell: &str, out: &mut Vec<Auftrag>) {
    zeile(ui, "Baustoff", |ui| {
        let name = stoff(aktuell).map_or(aktuell.to_owned(), |s| s.name);
        ComboBox::from_id_salt(("tragstoff", teil)).width(170.).selected_text(name).show_ui(ui, |ui| {
            for s in tragstoffe() {
                let label = if s.bibliothek { s.name.clone() } else { format!("{} · lokal", s.name) };
                if ui.selectable_label(s.schluessel == aktuell, label).clicked() && s.schluessel != aktuell {
                    out.push(Auftrag::Stoff { teil, stoff: s.schluessel.clone() });
                }
            }
        });
    });
}

fn kante_ui(ui: &mut Ui, titel: &str, k: Kante, mut setze: impl FnMut(Kante)) {
    zeile(ui, titel, |ui| {
        for b in [Bezug::Geschoss, Bezug::DeckeDarueber] {
            if ui.selectable_label(k.bezug == b, b.label()).clicked() && k.bezug != b {
                setze(Kante { bezug: b, ..k });
            }
        }
        if let Some(v) = feld(ui, k.versatz, " m", -20.0..=20.0, 1.) {
            setze(Kante { versatz: v, ..k });
        }
    });
}

fn mengen_ui(ui: &mut Ui, flaeche: f64, laenge: f64, stoff_schluessel: &str) {
    let rho = stoff(stoff_schluessel).map_or(0., |s| s.rho);
    let v = flaeche * laenge;
    ui.label(
        txt(format!(
            "Länge {:.2} m · Volumen {:.3} m³ · Masse {:.0} kg",
            laenge,
            v,
            v * rho
        )
        .replace('.', ","))
        .color(SUB),
    );
}

fn stuetze_inhalt(ui: &mut Ui, s: &super::Stuetze, h: &Hoehen, out: &mut Vec<Auftrag>) {
    let teil = Teil::Stuetze(s.id);
    typ_ui(ui, teil, Art::Stuetze, &s.typ, s.angepasst(), out);
    querschnitt_ui(ui, teil, &s.querschnitt, false, out);
    stoff_ui(ui, teil, &s.stoff, out);
    zeile(ui, "Drehung", |ui| {
        if let Some(v) = feld(ui, s.drehung, "°", -360.0..=360.0, 1.) {
            out.push(Auftrag::Drehen { stuetze: s.id, drehung: v });
        }
    });
    zeile(ui, "Fußpunkt x", |ui| {
        if let Some(v) = feld(ui, s.fuss.x, " m", -1e5..=1e5, 1.) {
            out.push(Auftrag::Verschieben { teil, dx: v - s.fuss.x, dy: 0. });
        }
        ui.label("y");
        if let Some(v) = feld(ui, s.fuss.y, " m", -1e5..=1e5, 1.) {
            out.push(Auftrag::Verschieben { teil, dx: 0., dy: v - s.fuss.y });
        }
    });
    ui.separator();
    kante_ui(ui, "Unterkante", s.unten, |k| out.push(Auftrag::Hoehe { stuetze: s.id, unten: k, oben: s.oben }));
    kante_ui(ui, "Oberkante", s.oben, |k| out.push(Auftrag::Hoehe { stuetze: s.id, unten: s.unten, oben: k }));
    ui.separator();
    mengen_ui(ui, s.querschnitt.flaeche(), s.laenge(h), &s.stoff);
}

fn traeger_inhalt(ui: &mut Ui, t: &super::Traeger, h: &Hoehen, out: &mut Vec<Auftrag>) {
    let teil = Teil::Traeger(t.id);
    typ_ui(ui, teil, Art::Traeger, &t.typ, t.angepasst(), out);
    querschnitt_ui(ui, teil, &t.querschnitt, true, out);
    stoff_ui(ui, teil, &t.stoff, out);
    zeile(ui, "Unter Decke", |ui| {
        if let Some(v) = feld(ui, t.unter_decke, " m", 0.0..=3.0, 1.) {
            out.push(Auftrag::TraegerHoehe { traeger: t.id, unter_decke: v });
        }
    });
    let (u, o) = t.z(h);
    let auf = |s: Option<u32>| s.map_or("frei".to_owned(), |id| format!("S-{id:02}"));
    ui.label(txt(format!("Auflager {} · {}", auf(t.von), auf(t.bis))).color(SUB));
    ui.label(txt(format!("UK {u:+.3} m · OK {o:+.3} m").replace('.', ",")).color(SUB));
    ui.separator();
    mengen_ui(ui, t.querschnitt.flaeche(), t.laenge(), &t.stoff);
}

/// Typ, Art und Raster in der Infoleiste. Liefert `true`, wenn das
/// Stützenwerkzeug oder eine gewählte Stütze die Leiste belegt.
pub(crate) fn leiste(ui: &mut Ui, p: &mut Plan, werkzeug: Tool) -> bool {
    let zeichnen = p.stuetze_aktiv();
    let gewaehlt = (werkzeug == Tool::Select && p.sel.is_none()).then_some(p.stuetze.gewaehlt).flatten();
    if !zeichnen && gewaehlt.is_none() {
        return false;
    }
    if let (false, Some(teil)) = (zeichnen, gewaehlt) {
        let tw = p.book.tragwerk.clone();
        let mut out = Vec::new();
        ui.label(bold(teil.kennung(), 13.).color(TEAL));
        match teil {
            Teil::Stuetze(id) => {
                if let Some(s) = tw.stuetzen.get(&id) {
                    typ_ui(ui, teil, Art::Stuetze, &s.typ, s.angepasst(), &mut out);
                }
            }
            Teil::Traeger(id) => {
                if let Some(t) = tw.traeger.get(&id) {
                    typ_ui(ui, teil, Art::Traeger, &t.typ, t.angepasst(), &mut out);
                }
            }
        }
        if ui.small_button("Eigenschaften …").clicked() {
            p.stuetze.fenster = true;
        }
        for a in out {
            p.tragwerk_auftrag(a);
        }
        return true;
    }
    let w = &mut p.stuetze;
    for m in Modus::ALLE {
        if ui.selectable_label(w.modus == m, m.titel()).on_hover_text(m.hinweis()).clicked() {
            w.modus = m;
            w.abbrechen();
        }
    }
    ui.separator();
    let traeger = w.modus == Modus::Traeger;
    let (art, aktuell) = if traeger { (Art::Traeger, &mut w.typ_traeger) } else { (Art::Stuetze, &mut w.typ_stuetze) };
    ui.label(txt("Typ"));
    ComboBox::from_id_salt("stuetze-typwahl")
        .width(210.)
        .selected_text(bold(typ(aktuell).map_or(aktuell.clone(), |t| t.titel()), 12.5))
        .show_ui(ui, |ui| {
            for t in typen_fuer(art) {
                let st = stoff(t.stoff).map_or(String::new(), |s| s.name);
                if ui.selectable_label(t.id == aktuell.as_str(), t.titel()).on_hover_text(st).clicked() {
                    *aktuell = t.id.into();
                }
            }
        })
        .response
        .on_hover_text(if traeger { "Trägertyp" } else { "Stützentyp" });
    ui.separator();
    let zahl = |ui: &mut Ui, titel: &str, v: &mut f64, bereich: std::ops::RangeInclusive<f64>, einheit: &str| {
        ui.label(txt(titel));
        ui.add_sized(
            [62., 24.],
            DragValue::new(v)
                .speed(0.05)
                .range(bereich)
                .suffix(einheit)
                .custom_formatter(|v, _| format!("{v:.2}").trim_end_matches('0').trim_end_matches('.').replace('.', ","))
                .custom_parser(|s| s.trim().replace(',', ".").parse::<f64>().ok().filter(|v| v.is_finite())),
        );
    };
    match w.modus {
        Modus::Traeger => zahl(ui, "Unter Decke", &mut w.unter_decke, 0.0..=3.0, " m"),
        Modus::Raster => {
            ui.label(txt("Anzahl"));
            ui.add_sized([40., 24.], DragValue::new(&mut w.nx).range(1..=50));
            ui.label("×");
            ui.add_sized([40., 24.], DragValue::new(&mut w.ny).range(1..=50));
            zahl(ui, "Abstand x", &mut w.dx, -100.0..=100.0, " m");
            zahl(ui, "y", &mut w.dy, -100.0..=100.0, " m");
            zahl(ui, "Drehung", &mut w.drehung, -360.0..=360.0, "°");
        }
        Modus::Stuetze => zahl(ui, "Drehung", &mut w.drehung, -360.0..=360.0, "°"),
    }
    true
}
