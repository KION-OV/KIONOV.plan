//! Zeichenwerkzeug „Treppe“ (Taste G). Die Lauflinie wird im Grundriss vom
//! Antritt zum Austritt gezogen oder geklickt, bei Wendungen über die
//! Knickpunkte. Steigung und Auftritt folgen aus Geschosshöhe und
//! Schrittmaßregel 2h + a. Das Ergebnis läuft über [`Auftrag::Setzen`].
use super::ausstattung::Wahl;
use super::auftrag::Auftrag;
use super::form::{achse, Bauart, Entwurf, Form, Gelaender, Nutzung};
use super::{oeffnung, Stair};
use crate::app::{bold, sem, Plan, Tool, EDGE, INK, PAPER, RED, SOFT, SUB, TEAL, WHITE};
use crate::gebaeude::House;
use crate::kern::Pt;
use eframe::egui::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Feld {
    #[default]
    Laenge,
    Breite,
    Steigungen,
}
impl Feld {
    fn naechstes(self) -> Self {
        match self {
            Self::Laenge => Self::Breite,
            Self::Breite => Self::Steigungen,
            Self::Steigungen => Self::Laenge,
        }
    }
    fn titel(self) -> &'static str {
        match self {
            Self::Laenge => "Länge",
            Self::Breite => "Breite",
            Self::Steigungen => "Steigungen",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Zustand {
    pub aktiv: bool,
    pub form: Form,
    /// Gesetzte Punkte: Antritt, dann Knickpunkte bzw. Seite.
    pub punkte: Vec<Pt>,
    pub feld: Feld,
    pub eingabe: String,
    /// Getippte Länge für den nächsten Punkt.
    pub laenge: Option<f64>,
    pub breite: f64,
    /// `None` wählt die Zahl aus Geschosshöhe und Zielsteigung.
    pub steigungen: Option<usize>,
    /// Schrittmaß 2h + a.
    pub schritt: f64,
    pub bauart: Bauart,
    pub gelaender: Wahl,
    pub gelaender_hoehe: f64,
    /// Gewendelte Stufen verziehen statt in der Innenecke zusammenlaufen.
    pub verziehen: bool,
    pub nutzung: Nutzung,
    /// Tab im letzten Bild: Fokus der Infoleiste erneut abgeben.
    pub tab: bool,
}
impl Default for Zustand {
    fn default() -> Self {
        Self {
            aktiv: false,
            form: Form::Gerade,
            punkte: vec![],
            feld: Feld::Laenge,
            eingabe: String::new(),
            laenge: None,
            breite: 1.0,
            steigungen: None,
            schritt: 0.63,
            bauart: Bauart::Massiv,
            gelaender: Wahl::Einseitig,
            gelaender_hoehe: 1.0,
            verziehen: false,
            nutzung: Nutzung::Wohnhaus,
            tab: false,
        }
    }
}

fn zahl(t: &str) -> Option<f64> {
    t.trim().replace(',', ".").parse::<f64>().ok().filter(|v| v.is_finite())
}
pub(crate) fn komma(v: f64, n: usize) -> String {
    format!("{v:.n$}").replace('.', ",")
}

impl Zustand {
    pub fn beenden(&mut self) {
        self.punkte.clear();
        self.eingabe.clear();
        self.laenge = None;
        self.feld = Feld::Laenge;
    }
    /// Steigungszahl aus Geschosshöhe und Vorgabe, Zielsteigung 17,5 cm.
    pub fn steigungen(&self, hoehe: f64) -> usize {
        self.steigungen
            .unwrap_or_else(|| (hoehe / 0.175).round() as usize)
            .clamp(3, 48)
    }
    /// Auftritt nach Schrittmaßregel a = 2h + a − 2h.
    pub fn auftritt(&self, hoehe: f64) -> f64 {
        let n = self.steigungen(hoehe) as f64;
        (self.schritt - 2. * hoehe / n).clamp(0.12, 0.45)
    }
    /// Eingabe am Zeiger. Liefert `true`, wenn ein Zeichen verarbeitet wurde.
    pub fn tippen(&mut self, t: &str) -> bool {
        let mut ok = false;
        for c in t.chars() {
            if c.is_ascii_digit() || ((c == ',' || c == '.') && self.feld != Feld::Steigungen) {
                if self.eingabe.chars().count() < 8 {
                    self.eingabe.push(c);
                }
                ok = true;
            }
        }
        ok
    }
    /// Tab wechselt das Feld und übernimmt Breite oder Steigungen.
    pub fn feld_wechseln(&mut self) -> Result<(), String> {
        self.uebernehmen()?;
        self.feld = self.feld.naechstes();
        Ok(())
    }
    /// Übernimmt die Eingabe des aktiven Felds. Liefert eine getippte Länge.
    pub fn uebernehmen(&mut self) -> Result<Option<f64>, String> {
        if self.eingabe.trim().is_empty() {
            return Ok(None);
        }
        let v = zahl(&self.eingabe).ok_or("Zahl eingeben.")?;
        self.eingabe.clear();
        match self.feld {
            Feld::Laenge => {
                if !(0.05..=24.).contains(&v) {
                    return Err("Länge zwischen 0,05 und 24 m eingeben.".into());
                }
                self.laenge = Some(v);
                Ok(Some(v))
            }
            Feld::Breite => {
                let v = if v > 10. { v / 100. } else { v };
                if !(0.4..=4.).contains(&v) {
                    return Err("Laufbreite zwischen 0,40 und 4,00 m eingeben.".into());
                }
                self.breite = v;
                Ok(None)
            }
            Feld::Steigungen => {
                let n = v.round() as usize;
                if !(3..=48).contains(&n) {
                    return Err("Zwischen 3 und 48 Steigungen eingeben.".into());
                }
                self.steigungen = Some(n);
                Ok(None)
            }
        }
    }
    fn gelaender(&self, s: &Stair, doc: &crate::kern::Doc) -> Gelaender {
        Gelaender {
            seiten: s.seiten_fuer(self.gelaender, doc),
            hoehe: self.gelaender_hoehe,
        }
    }
    /// Treppe aus den gesetzten Punkten und dem Zeiger.
    pub fn entwurf(
        &self,
        h: &House,
        doc: &crate::kern::Doc,
        decken: &crate::platte::decke::Decken,
        lower: usize,
        maus: Pt,
    ) -> Result<Stair, String> {
        if lower + 1 >= h.levels.len() {
            return Err("Im unteren Geschoss beginnen. Darüber fehlt eine Ebene.".into());
        }
        let start = *self.punkte.first().ok_or("Antritt setzen.")?;
        let hoehe = h.z(lower + 1) - h.z(lower);
        let n = self.steigungen(hoehe);
        let g = self.auftritt(hoehe);
        let typed = self.laenge.or_else(|| {
            (self.feld == Feld::Laenge).then(|| zahl(&self.eingabe)).flatten()
        });
        let ziel = self.punkte.get(1).copied().unwrap_or(maus);
        let u = achse(ziel - start);
        if (ziel - start).dist(Pt::default()) < 1e-6 && typed.is_none() {
            return Err("Richtung ziehen.".into());
        }
        let proj = |p: Pt, d: Pt| ((p.x - start.x) * d.x + (p.y - start.y) * d.y).abs();
        let mut s = Stair {
            lower,
            nr: h.freie_nr(lower),
            start,
            end: start,
            width: self.breite,
            rises: n,
            covered: 0,
            margin: 0.04,
            art: Default::default(),
        };
        s.art.form = self.form;
        s.art.bauart = self.bauart;
        if self.form.gerade() {
            let ideal = (n - 1) as f64 * g;
            let mut l = match (self.punkte.get(1), typed) {
                (None, Some(t)) => t,
                _ => proj(ziel, u),
            };
            // Magnet auf das Längenmaß der Schrittmaßregel.
            if typed.is_none() && (l - ideal).abs() < 0.15 {
                l = ideal
            }
            if l < 0.5 {
                return Err(format!("Lauf ziehen · Regelmaß {} m", komma(ideal, 2)));
            }
            s.end = start + u * l;
        } else {
            let l1 = match (self.punkte.get(1), typed) {
                (None, Some(t)) => t,
                _ => proj(ziel, u),
            };
            let mut e = Entwurf {
                start,
                richtung: u,
                breite: self.breite,
                treads: n - 1,
                auftritt: g,
                nach_links: true,
                erster: None,
                auge: 0.10,
            };
            e.erster = Some(e.erster_aus(self.form, start + u * l1));
            if let Some(&k1) = self.punkte.get(1) {
                let seite = self.punkte.get(2).copied().unwrap_or(maus) - k1;
                let quer = seite.x * -u.y + seite.y * u.x;
                if quer.abs() > 1e-6 {
                    e.nach_links = quer > 0.;
                }
                if matches!(self.form, Form::UPodest | Form::Halb) {
                    let abstand = match (self.punkte.get(2), typed) {
                        (None, Some(t)) => t,
                        _ => quer.abs(),
                    };
                    e.auge = (abstand - self.breite).clamp(0.0, 2.0);
                    if abstand < self.breite + 0.05 && typed.is_none() {
                        e.auge = 0.10;
                    }
                }
            }
            let (knicke, end) = e.anlegen(self.form)?;
            s.art.knicke = knicke;
            s.end = end;
        }
        s.art.nutzung = self.nutzung;
        s.art.verzogen = self.verziehen && s.verziehbar();
        oeffnung::einpassen(&mut s, h, decken, oeffnung::KOPFHOEHE)?;
        s.art.gelaender = self.gelaender(&s, doc);
        Ok(s)
    }
}

impl Plan {
    pub(crate) fn treppe_aktiv(&self) -> bool {
        self.st.zeichnen.aktiv && self.tool == Tool::Pan && !self.decke_aktiv()
    }
    /// Palette „Treppe“ oder Taste G.
    pub(crate) fn treppe_starten(&mut self) {
        let Some(h) = &self.book.house else {
            self.note("Zuerst zwei Geschosse anlegen.", false);
            return;
        };
        if h.active + 1 >= h.levels.len() {
            self.note("Im unteren Geschoss beginnen. Darüber fehlt eine Ebene.", false);
            return;
        }
        // Plan::tool beendet seit UX-05 Decke, Dach, Stütze, Text und einen
        // laufenden Treppenzug zentral.
        self.tool(Tool::Pan);
        // Gezeichnet wird im Grundriss, auch wenn gerade 3D offen ist.
        self.perspective = false;
        self.st.zeichnen.aktiv = true;
        self.note(
            format!(
                "Treppe · {} · Antritt setzen, Lauflinie ziehen. Tab wechselt Länge, Breite, Steigungen.",
                self.st.zeichnen.form.label()
            ),
            false,
        );
    }
    pub(crate) fn treppe_form(&mut self, f: Form) {
        let z = &mut self.st.zeichnen;
        if z.form != f {
            z.form = f;
            z.punkte.truncate(1);
            z.laenge = None;
        }
    }
    fn treppe_abschliessen(&mut self, maus: Pt) {
        let lower = self.book.index();
        let Some(h) = &self.book.house else { return };
        // BIM-27: Eine weitere Treppe erhält im Entwurf die nächste freie Nummer.
        let entwurf = self.st.zeichnen.entwurf(h, &self.doc, &self.book.decken, lower, maus);
        let ergebnis = entwurf.and_then(|s| {
            let k = s.kennung();
            Auftrag::Setzen { treppe: s }.ausfuehren(self).map(|_| k)
        });
        match ergebnis {
            Ok(k) => {
                self.st.zeichnen.beenden();
                self.tool(Tool::Select);
                self.pick_model_stair(k);
            }
            Err(e) => {
                self.st.zeichnen.punkte.pop();
                self.note(e, true);
            }
        }
    }
    fn treppe_punkt(&mut self, q: Pt) {
        let z = &mut self.st.zeichnen;
        let mut p = q;
        // Getippte Länge setzt den Punkt in Zeigerrichtung.
        if let (Some(&a), Some(l)) = (z.punkte.last(), z.laenge.take()) {
            let u = achse(q - a);
            p = a + u * l;
        }
        z.punkte.push(p);
        if z.punkte.len() >= z.form.klicks() {
            self.treppe_abschliessen(p);
        }
    }

    /// Klicks, Ziehen und Tasten auf der Zeichenfläche. `true`, wenn das
    /// Treppenwerkzeug die Eingabe übernommen hat.
    pub(crate) fn treppe_eingabe(&mut self, ui: &Ui, resp: &Response, q: Pt) -> bool {
        if !self.treppe_aktiv() {
            if self.st.zeichnen.aktiv && self.tool != Tool::Pan {
                self.st.zeichnen.aktiv = false;
                self.st.zeichnen.beenden();
            }
            return false;
        }
        // Tab wechselt das Maßfeld am Zeiger, nicht den Tastaturfokus der
        // Infoleiste. egui verschiebt den Fokus vorher, daher hier abgeben.
        let gedrueckt = ui.input(|i| i.modifiers.is_none() && i.key_pressed(Key::Tab));
        if let Some(id) = ui.ctx().memory(|m| m.focused()) {
            if gedrueckt || self.st.zeichnen.tab {
                ui.ctx().memory_mut(|m| m.surrender_focus(id));
            }
        }
        self.st.zeichnen.tab = gedrueckt;
        if !ui.ctx().wants_keyboard_input() {
            let (texte, tab, enter, zurueck, leer) = ui.input_mut(|i| {
                let t: Vec<String> = i
                    .events
                    .iter()
                    .filter_map(|e| match e {
                        Event::Text(s) if !i.modifiers.command => Some(s.clone()),
                        _ => None,
                    })
                    .collect();
                (
                    t,
                    i.consume_key(Modifiers::NONE, Key::Tab),
                    i.key_pressed(Key::Enter),
                    i.key_pressed(Key::Backspace),
                    i.consume_key(Modifiers::NONE, Key::Space),
                )
            });
            // Leertaste wechselt die Form, wie in der Infoleiste.
            if leer {
                let alle = Form::ALLE;
                let n = alle.iter().position(|f| *f == self.st.zeichnen.form).unwrap_or(0);
                let f = alle[(n + 1) % alle.len()];
                self.treppe_form(f);
                self.note(format!("Treppe · {}", f.label()), false);
            }
            for t in texte {
                self.st.zeichnen.tippen(&t);
            }
            if tab {
                if let Err(e) = self.st.zeichnen.feld_wechseln() {
                    self.note(e, true)
                }
            }
            if zurueck && self.st.zeichnen.eingabe.pop().is_none() {
                self.st.zeichnen.punkte.pop();
            }
            if enter {
                match self.st.zeichnen.uebernehmen() {
                    Ok(Some(_)) if !self.st.zeichnen.punkte.is_empty() => self.treppe_punkt(q),
                    Ok(_) => {}
                    Err(e) => self.note(e, true),
                }
            }
        }
        // Ziehen: Antritt beim Drücken, Austritt beim Loslassen.
        if resp.drag_started_by(PointerButton::Primary) && self.st.zeichnen.punkte.is_empty() {
            let pos = ui.input(|i| i.pointer.press_origin());
            let start = pos
                .and_then(|p| self.raster_punkt(p))
                .unwrap_or(q);
            self.st.zeichnen.punkte.push(start);
        }
        if resp.drag_stopped_by(PointerButton::Primary) && !self.st.zeichnen.punkte.is_empty() {
            self.treppe_punkt(q);
        } else if resp.clicked() {
            if self.st.zeichnen.punkte.is_empty() {
                self.st.zeichnen.punkte.push(q);
            } else {
                self.treppe_punkt(q);
            }
        }
        if resp.secondary_clicked() {
            if self.st.zeichnen.punkte.is_empty() {
                self.tool(Tool::Select);
            } else {
                self.st.zeichnen.beenden();
            }
        }
        true
    }
    /// Bildschirmpunkt im Grundriss mit Rasterfang.
    fn raster_punkt(&self, pos: Pos2) -> Option<Pt> {
        let r = self.area;
        if self.scale <= 0. || !r.contains(pos) {
            return None;
        }
        let v = (pos - r.center()) / self.scale;
        let p = Pt::new(self.center.x + v.x as f64, self.center.y + v.y as f64);
        if self.snap && self.grid > 0. {
            let g = self.grid;
            Some(Pt::new((p.x / g).round() * g, (p.y / g).round() * g))
        } else {
            Some(p)
        }
    }

    /// Vorschau mit Maßkarte am Zeiger.
    pub(crate) fn treppe_vorschau(&self, p: &Painter, r: Rect, o: Pos2, scale: f32, zeiger: Option<Pt>) {
        if !self.treppe_aktiv() {
            return;
        }
        let Some(m) = zeiger else { return };
        let map = |a: Pt| o + vec2(a.x as f32, a.y as f32) * scale;
        let lower = self.book.index();
        let Some(h) = &self.book.house else { return };
        let vorschau = if self.st.zeichnen.punkte.is_empty() {
            Err("Antritt setzen".to_string())
        } else {
            self.st.zeichnen.entwurf(h, &self.doc, &self.book.decken, lower, m)
        };
        for a in &self.st.zeichnen.punkte {
            p.circle_stroke(map(*a), 4.5, Stroke::new(1.6f32, TEAL));
        }
        if let Some(a) = self.st.zeichnen.punkte.last() {
            p.line_segment([map(*a), map(m)], Stroke::new(1f32, TEAL.gamma_multiply(0.5)));
        }
        if let Ok(s) = &vorschau {
            crate::treppen_ui::draw_stair(p, o, scale, s, false, true);
            let (a, b) = s.hole();
            p.rect_stroke(
                Rect::from_two_pos(map(a), map(b)),
                0,
                Stroke::new(1.2f32, TEAL.gamma_multiply(0.6)),
                StrokeKind::Middle,
            );
        }
        let fehler = vorschau.as_ref().err().cloned();
        let hoehe = h.z(lower + 1) - h.z(lower);
        let z = &self.st.zeichnen;
        let laenge = vorschau.as_ref().map_or(0., |s| match z.punkte.len() {
            0 | 1 => s.art.knicke.first().map_or(s.len(), |k| s.start.dist(*k)),
            _ => s.len(),
        });
        let werte = [
            format!("{} m", komma(laenge, 2)),
            format!("{} m", komma(z.breite, 2)),
            format!("{}", z.steigungen(hoehe)),
        ];
        let size = vec2(300., 72.);
        let at = map(m);
        let mut q = at + vec2(16., 18.);
        if q.x + size.x > r.right() - 6. {
            q.x = at.x - size.x - 16.
        }
        if q.y + size.y > r.bottom() - 6. {
            q.y = at.y - size.y - 14.
        }
        let karte = Rect::from_min_size(q, size);
        p.rect(
            karte,
            9,
            WHITE,
            Stroke::new(1f32, if fehler.is_some() && !z.punkte.is_empty() { RED } else { EDGE }),
            StrokeKind::Inside,
        );
        for (n, feld) in [Feld::Laenge, Feld::Breite, Feld::Steigungen].into_iter().enumerate() {
            let aktiv = z.feld == feld;
            let f = Rect::from_min_size(q + vec2(8. + n as f32 * 96., 20.), vec2(92., 28.));
            p.text(f.left_top() + vec2(2., -3.), Align2::LEFT_BOTTOM, feld.titel(), FontId::proportional(11.), SUB);
            p.rect(
                f,
                6,
                if aktiv { SOFT } else { PAPER },
                Stroke::new(if aktiv { 2f32 } else { 1. }, if aktiv { TEAL } else { EDGE }),
                StrokeKind::Inside,
            );
            let (t, c) = if aktiv && !z.eingabe.is_empty() {
                (format!("{}|", z.eingabe), TEAL)
            } else {
                (werte[n].clone(), if aktiv { INK } else { SUB })
            };
            p.text(f.left_center() + vec2(8., 0.), Align2::LEFT_CENTER, t, sem(13.), c);
        }
        let hinweis = match (&vorschau, z.punkte.len()) {
            (_, 0) => "Antritt klicken oder Lauflinie ziehen · Leertaste wechselt die Form".to_string(),
            (Err(e), _) => e.clone(),
            (Ok(_), 1) if !z.form.gerade() => "Knickpunkt setzen · Tab wechselt das Feld".into(),
            (Ok(_), 2) if !z.form.gerade() => "Seite der Wendung wählen".into(),
            (Ok(_), _) => "Austritt setzen · Enter übernimmt die Länge".into(),
        };
        p.text(
            karte.left_bottom() + vec2(10., -5.),
            Align2::LEFT_BOTTOM,
            hinweis,
            FontId::proportional(11.),
            if fehler.is_some() && !z.punkte.is_empty() { RED } else { SUB },
        );
    }

    /// Kennwerte für Infoleiste und Typliste.
    fn treppe_kennwerte(&self) -> Option<(f64, f64, usize)> {
        let h = self.book.house.as_ref()?;
        let lower = self.book.index();
        if lower + 1 >= h.levels.len() {
            return None;
        }
        let hoehe = h.z(lower + 1) - h.z(lower);
        let z = &self.st.zeichnen;
        let n = z.steigungen(hoehe);
        let a = if z.punkte.is_empty() {
            z.auftritt(hoehe)
        } else {
            z.entwurf(h, &self.doc, &self.book.decken, lower, self.cursor)
                .map_or_else(|_| z.auftritt(hoehe), |s| s.going())
        };
        Some((hoehe / n as f64, a, n))
    }
    /// Innenauftritt des Entwurfs am Zeiger als (ist, soll), nur gewendelt.
    fn treppe_innenauftritt(&self) -> Option<(f64, f64)> {
        let h = self.book.house.as_ref()?;
        let z = &self.st.zeichnen;
        if z.punkte.is_empty() || !matches!(z.form, Form::Viertel | Form::Halb) {
            return None;
        }
        let s = z.entwurf(h, &self.doc, &self.book.decken, self.book.index(), self.cursor).ok()?;
        Some((s.innenauftritt()?, s.art.nutzung.mindestauftritt()))
    }

    /// Treppenfall der Typleiste: Typ, Form, Laufmaße und Schrittmaß live.
    pub(crate) fn treppen_leiste(&mut self, ui: &mut Ui) {
        let z = &mut self.st.zeichnen;
        ComboBox::from_id_salt("Treppentyp")
            .selected_text(z.bauart.label())
            .width(170.)
            .show_ui(ui, |ui| {
                for b in Bauart::ALLE {
                    ui.selectable_value(&mut z.bauart, b, b.label())
                        .on_hover_text(b.aufbau());
                }
            })
            .response
            .on_hover_text("Treppentyp · Aufbau für Schnitt, 3D und Mengen");
        ui.separator();
        let mut form = z.form;
        for f in Form::ALLE {
            if ui
                .selectable_label(form == f, f.label())
                .on_hover_text(match f.klicks() {
                    2 => "Antritt und Austritt",
                    _ => "Antritt, Knickpunkt, dann Seite der Wendung",
                })
                .clicked()
            {
                form = f;
            }
        }
        if form != self.st.zeichnen.form {
            self.treppe_form(form);
        }
        let z = &mut self.st.zeichnen;
        ui.separator();
        ui.label("Breite");
        ui.add(DragValue::new(&mut z.breite).range(0.4..=4.).speed(0.01).fixed_decimals(2).suffix(" m"));
        ui.label("Steigungen");
        let mut auto = z.steigungen.is_none();
        if ui.checkbox(&mut auto, "auto").changed() {
            z.steigungen = if auto { None } else { Some(16) };
        }
        if let Some(n) = &mut z.steigungen {
            ui.add(DragValue::new(n).range(3..=48));
        }
        ui.label("2h + a");
        ui.add(DragValue::new(&mut z.schritt).range(0.55..=0.70).speed(0.005).fixed_decimals(3).suffix(" m"));
        ComboBox::from_id_salt("Treppengeländer")
            .selected_text(z.gelaender.label())
            .width(110.)
            .show_ui(ui, |ui| {
                for w in Wahl::ALLE {
                    ui.selectable_value(&mut z.gelaender, w, w.label());
                }
            });
        if let Some((h, a, _)) = self.treppe_kennwerte() {
            ui.separator();
            let s = 2. * h + a;
            let ziel = self.st.zeichnen.schritt;
            let gut = (s - ziel).abs() <= 0.03;
            ui.label(bold(
                format!(
                    "h {} cm · a {} cm · 2h+a {} cm",
                    komma(h * 100., 1),
                    komma(a * 100., 1),
                    komma(s * 100., 1)
                ),
                12.5,
            )
            .color(if gut { TEAL } else { RED }))
            .on_hover_text("Steigung h und Auftritt a aus Geschosshöhe und Lauflänge. Ziel 2h + a ≈ 63 cm.");
        }
        if matches!(self.st.zeichnen.form, Form::Viertel | Form::Halb) {
            ui.separator();
            let z = &mut self.st.zeichnen;
            ui.checkbox(&mut z.verziehen, "Stufen verziehen")
                .on_hover_text("Stufenkanten innen über die Wange verteilen, damit der Mindestauftritt nach DIN 18065 eingehalten ist");
            ComboBox::from_id_salt("Treppennutzung")
                .selected_text(z.nutzung.label())
                .width(190.)
                .show_ui(ui, |ui| {
                    for n in Nutzung::ALLE {
                        ui.selectable_value(&mut z.nutzung, n, n.label());
                    }
                })
                .response
                .on_hover_text("Gebäudeart für den Mindestauftritt: 5 cm bis 2 Wohnungen, sonst 10 cm");
            if let Some((ist, soll)) = self.treppe_innenauftritt() {
                let ok = ist >= soll - 1e-6;
                ui.label(bold(
                    format!(
                        "innen {} cm{}",
                        komma(ist * 100., 1),
                        if ok { String::new() } else { format!(" < {} cm", komma(soll * 100., 0)) }
                    ),
                    12.5,
                )
                .color(if ok { TEAL } else { RED }))
                .on_hover_text("Auftritt an der schmalsten Stelle der Innenseite nach DIN 18065");
            }
        }
    }
}

/// Typleiste für die Typwahl (UX-04). `true`, wenn der Treppenfall gezeichnet wurde.
pub(crate) fn typleiste(ui: &mut Ui, p: &mut Plan, werkzeug: Tool) -> bool {
    if werkzeug != Tool::Pan || !p.treppe_aktiv() {
        return false;
    }
    p.treppen_leiste(ui);
    true
}

/// Geländerwahl für das Rechtsklickmenü und den Agenten.
pub(crate) fn gelaender(s: &Stair, wahl: Wahl, doc: &crate::kern::Doc) -> Gelaender {
    Gelaender {
        seiten: s.seiten_fuer(wahl, doc),
        hoehe: s.art.gelaender.hoehe,
    }
}

impl Plan {
    /// Treppenbefehle im Rechtsklickmenü.
    pub(crate) fn treppe_kontext(&mut self, ui: &mut Ui, k: super::Kennung) {
        let Some(s) = self.book.house.as_ref().and_then(|h| h.treppe(k)).cloned() else {
            return;
        };
        let (ix, nr) = (k.lower, k.nr);
        let mut auftrag: Option<Auftrag> = None;
        ui.menu_button(format!("Form · {}", s.art.form.label()), |ui| {
            for f in Form::ALLE {
                if ui.selectable_label(s.art.form == f, f.label()).clicked() {
                    let links = if s.art.knicke.is_empty() { true } else { s.linie().linksdrehung(1) };
                    auftrag = Some(Auftrag::Form { geschoss: ix, nr, form: f, links });
                    ui.close_menu();
                }
            }
        });
        ui.menu_button(format!("Breite · {} m", komma(s.width, 2)), |ui| {
            for b in [0.80, 0.90, 1.00, 1.10, 1.20] {
                if ui.selectable_label((s.width - b).abs() < 1e-6, format!("{} m", komma(b, 2))).clicked() {
                    auftrag = Some(Auftrag::Breite { geschoss: ix, nr, breite: b });
                    ui.close_menu();
                }
            }
        });
        if ui.button("Lauf umkehren").clicked() {
            auftrag = Some(Auftrag::Umkehren { geschoss: ix, nr });
            ui.close_menu();
        }
        ui.menu_button(format!("Geländer · {}", s.art.gelaender.seiten.label()), |ui| {
            for w in Wahl::ALLE {
                let an = Wahl::von(s.art.gelaender.seiten) == w;
                if ui.selectable_label(an, w.label()).clicked() {
                    auftrag = Some(Auftrag::Gelaender {
                        geschoss: ix,
                        nr,
                        gelaender: gelaender(&s, w, &self.doc),
                    });
                    ui.close_menu();
                }
            }
        });
        ui.menu_button(format!("Typ · {}", s.art.bauart.label()), |ui| {
            for b in Bauart::ALLE {
                if ui.selectable_label(s.art.bauart == b, b.label()).on_hover_text(b.aufbau()).clicked() {
                    auftrag = Some(Auftrag::Bauart { geschoss: ix, nr, bauart: b });
                    ui.close_menu();
                }
            }
        });
        if s.verziehbar() {
            let warn = if s.auftritt_unterschritten().is_some() { " ⚠" } else { "" };
            let text = if s.art.verzogen { format!("Keilstufen{warn}") } else { format!("Stufen verziehen{warn}") };
            if ui
                .button(text)
                .on_hover_text(s.auftritt_hinweis().unwrap_or_default())
                .clicked()
            {
                auftrag = Some(Auftrag::Verziehen { geschoss: ix, nr, an: !s.art.verzogen });
                ui.close_menu();
            }
            ui.menu_button(format!("Mindestauftritt · {}", komma(s.art.nutzung.mindestauftritt() * 100., 0) + " cm"), |ui| {
                for n in Nutzung::ALLE {
                    let t = format!("{} · {} cm", n.label(), komma(n.mindestauftritt() * 100., 0));
                    if ui.selectable_label(s.art.nutzung == n, t).clicked() {
                        auftrag = Some(Auftrag::Nutzung { geschoss: ix, nr, nutzung: n });
                        ui.close_menu();
                    }
                }
            });
        }
        // BIM-11: Austritt auf einem Teilgeschoss des Geschosses darüber.
        let teile: Vec<(u32, String)> = self
            .book
            .teilebenen
            .teile
            .values()
            .filter(|t| t.ebene == ix + 1 && t.versatz < 0.)
            .map(|t| (t.id, t.titel()))
            .collect();
        let ziel_fehlt = self.st.befunde.iter().find(|b| b.kennung() == k).and_then(|b| b.ziel.clone());
        if !teile.is_empty() || s.art.ziel.is_some() {
            let name = self.book.house.as_ref().map(|h| h.name(ix + 1)).unwrap_or_default();
            let jetzt = s.art.ziel.as_ref().map_or(name.clone(), |z| format!("TG-{:02}", z.teil));
            ui.menu_button(format!("Endet auf · {jetzt}{}", if ziel_fehlt.is_some() { " ⚠" } else { "" }), |ui| {
                if ui.selectable_label(s.art.ziel.is_none(), name).clicked() {
                    auftrag = Some(Auftrag::Ziel { geschoss: ix, nr, teil: None });
                    ui.close_menu();
                }
                for (id, titel) in &teile {
                    let an = s.art.ziel.as_ref().is_some_and(|z| z.teil == *id);
                    if ui.selectable_label(an, titel).clicked() {
                        auftrag = Some(Auftrag::Ziel { geschoss: ix, nr, teil: Some(*id) });
                        ui.close_menu();
                    }
                }
            });
            if let (Some(grund), Some(z)) = (&ziel_fehlt, &s.art.ziel) {
                if ui.button("Ziel nachführen ⚠").on_hover_text(grund.as_str()).clicked() {
                    let teil = self.book.teilebenen.teile.contains_key(&z.teil).then_some(z.teil);
                    auftrag = Some(Auftrag::Ziel { geschoss: ix, nr, teil });
                    ui.close_menu();
                }
            }
        }
        let fehlt = self.st.befunde.iter().any(|b| b.kennung() == k && !b.ok());
        if ui
            .button(if fehlt { "Öffnung nachführen ⚠" } else { "Öffnung einpassen" })
            .on_hover_text("Kopfhöhe 2,10 m einhalten und Deckenöffnungen nachführen")
            .clicked()
        {
            auftrag = Some(Auftrag::Oeffnung { geschoss: ix, nr, kopfhoehe: oeffnung::KOPFHOEHE });
            ui.close_menu();
        }
        if let Some(a) = auftrag {
            if let Err(e) = a.ausfuehren(self) {
                self.note(e, true)
            }
        }
    }

    /// Prüft nach jeder Modelländerung Kopfhöhe und Deckenöffnungen erneut
    /// und meldet eine Änderung, die nicht von der Treppe selbst kam.
    pub(crate) fn treppen_nachpruefen(&mut self) {
        let jetzt = Stand::von(&self.book);
        if self.st.befund_stand.as_ref() == Some(&jetzt) {
            return;
        }
        let neu = oeffnung::befunde(&self.book);
        let treppen_gleich = self
            .st
            .befund_stand
            .as_ref()
            .is_some_and(|b| b.treppen == jetzt.treppen);
        if treppen_gleich && neu != self.st.befunde {
            if let Some(h) = &self.book.house {
                let meldungen: Vec<String> = neu
                    .iter()
                    .filter(|b| !self.st.befunde.contains(b))
                    .map(|b| {
                        let titel = oeffnung::name(h, b.kennung());
                        let k = komma(b.kopfhoehe_mm as f64 / 1000., 2);
                        if let Some(grund) = &b.ziel {
                            format!("{titel} · {grund}. Rechtsklick › Ziel nachführen")
                        } else if b.ok() {
                            format!("{titel} · Decke geändert, Kopfhöhe {k} m geprüft")
                        } else if !b.ohne_oeffnung.is_empty() {
                            format!(
                                "{titel} · Decke geändert, Öffnung fehlt in {}. Rechtsklick › Öffnung nachführen",
                                b.ohne_oeffnung.iter().map(|d| format!("D-{d:02}")).collect::<Vec<_>>().join(", ")
                            )
                        } else {
                            format!("{titel} · Decke geändert, Kopfhöhe {k} m unter 2,10 m")
                        }
                    })
                    .collect();
                if !meldungen.is_empty() {
                    let fehler = neu.iter().any(|b| !b.ok() || !b.ziel_ok());
                    self.note(meldungen.join(" · "), fehler);
                }
            }
        }
        self.st.befunde = neu;
        self.st.befund_stand = Some(jetzt);
    }
}

/// Was Kopfhöhe und Öffnungen beeinflusst: Treppen, Geschosshöhen,
/// Geschossplatten und Mehrschichtdecken.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Stand {
    treppen: Vec<Stair>,
    hoehen: Vec<(f64, f64)>,
    platten: Vec<crate::gebaeude::Plate>,
    decken: crate::platte::decke::Decken,
    /// BIM-11: Halbebenen, auf denen Treppen enden können.
    teilebenen: crate::teilgeschoss::Teilebenen,
}
impl Stand {
    fn von(book: &crate::detail::Book) -> Self {
        let h = book.house.as_ref();
        Self {
            treppen: h.map_or(vec![], |h| h.stairs.clone()),
            hoehen: h.map_or(vec![], |h| {
                (0..h.levels.len()).map(|i| (h.z(i), h.levels[i].clear)).collect()
            }),
            platten: h.map_or(vec![], |h| h.levels.iter().map(|l| l.plate.clone()).collect()),
            decken: book.decken.clone(),
            teilebenen: book.teilebenen.clone(),
        }
    }
}
