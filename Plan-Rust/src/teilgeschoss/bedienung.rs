//! Bedienung von Teilgeschoss, Luftraum und Rücksprung: Zeichenwerkzeug im
//! Grundriss, Einträge im Projektbrowser, Rechtsklickmenü und das Fenster
//! mit Höhen, Kontrolle und Flächen. Jede Änderung geht als
//! [`Auftrag`](super::Auftrag) über die gemeinsame Fachoperation.
use super::{ansicht, kontrolle, podesthoehe, Art, Auftrag, Hoehen, Ziel, VERSATZ};
use crate::app::{bold, txt, Plan, Tool, GUT, INK, RED, SUB, TEAL, WARNUNG, WHITE};
use crate::kern::Pt;
use eframe::egui::*;

/// Was das Werkzeug gerade zeichnet.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Was {
    #[default]
    Luftraum,
    Ruecksprung,
    Teilgeschoss,
}
impl Was {
    pub(crate) fn titel(self) -> &'static str {
        match self {
            Self::Luftraum => "Luftraum",
            Self::Ruecksprung => "Rücksprung",
            Self::Teilgeschoss => "Teilgeschoss",
        }
    }
    fn hinweis(self) -> &'static str {
        match self {
            Self::Luftraum => "Zwei Ecken setzen oder Breite;Tiefe tippen. Die Decken darüber werden ausgeschnitten.",
            Self::Ruecksprung => "Zwei Ecken am Gebäuderand setzen. Die Geschosse darüber springen dort zurück.",
            Self::Teilgeschoss => "Zwei Ecken der Halbebene setzen oder Breite;Tiefe tippen. Die Höhe steht im Fenster.",
        }
    }
}

/// Sitzungszustand. Nicht im Projekt gespeichert.
#[derive(Clone, Debug)]
pub(crate) struct Werkzeug {
    pub(crate) aktiv: bool,
    pub(crate) was: Was,
    /// Erste Ecke des laufenden Rechtecks.
    pub(crate) start: Option<Pt>,
    /// Getipptes Maß am Zeiger.
    pub(crate) eingabe: String,
    /// Höhenversatz neuer Teilgeschosse.
    pub(crate) versatz: f64,
    pub(crate) name: String,
    /// Fenster „Teilgeschosse und Lufträume“ offen.
    pub(crate) fenster: bool,
    /// Im Grundriss gewählte Halbebene oder gewählter Bereich.
    pub(crate) wahl: Option<Ziel>,
    /// Gezogene Ecke der gewählten Kontur mit ihrer neuen Lage.
    pub(crate) griff: Option<(usize, Pt)>,
}
impl Default for Werkzeug {
    fn default() -> Self {
        Self {
            aktiv: false,
            was: Was::Luftraum,
            start: None,
            eingabe: String::new(),
            versatz: 1.4,
            name: String::new(),
            fenster: false,
            wahl: None,
            griff: None,
        }
    }
}
impl Werkzeug {
    /// Bricht das laufende Rechteck ab. Liefert, ob etwas lief.
    pub(crate) fn abbrechen(&mut self) -> bool {
        let lief = self.start.is_some() || !self.eingabe.is_empty();
        self.start = None;
        self.eingabe.clear();
        lief
    }
    pub(crate) fn beenden(&mut self) {
        self.abbrechen();
        self.aktiv = false;
        self.wahl = None;
        self.griff = None;
    }
    fn tippen(&mut self, s: &str) -> bool {
        if s.is_empty()
            || self.start.is_none()
            || !s.chars().all(|c| "0123456789.,-;+ cCmM".contains(c))
            || self.eingabe.len() + s.len() > 48
        {
            return false;
        }
        self.eingabe.push_str(s);
        true
    }
    /// Zweite Ecke aus der Eingabe oder dem Zeiger.
    fn ecke(&self, zeiger: Pt) -> Result<Pt, String> {
        if self.eingabe.trim().is_empty() {
            return Ok(zeiger);
        }
        if !self.eingabe.contains(';') {
            return Err("Breite;Tiefe tippen, etwa 4;3.".into());
        }
        crate::flaeche::measure(&self.eingabe, self.start, zeiger)
    }
}

fn rechteck(a: Pt, b: Pt) -> Vec<Pt> {
    let (lo, hi) = (Pt::new(a.x.min(b.x), a.y.min(b.y)), Pt::new(a.x.max(b.x), a.y.max(b.y)));
    vec![lo, Pt::new(hi.x, lo.y), hi, Pt::new(lo.x, hi.y)]
}

fn mitte(k: &[Pt]) -> Pt {
    let n = k.len().max(1) as f64;
    Pt::new(k.iter().map(|p| p.x).sum::<f64>() / n, k.iter().map(|p| p.y).sum::<f64>() / n)
}

/// Schaltfläche, deren Lage der Bedientest über ihren Text findet.
fn knopf(ui: &mut Ui, an: bool, label: &str, hilfe: &str) -> bool {
    let r = ui.add_enabled(an, Button::new(txt(label)));
    #[cfg(test)]
    ui.ctx().data_mut(|d| d.insert_temp(Id::new(("Teilgeschoss", label)), r.rect));
    r.on_hover_text(hilfe).clicked()
}

fn feld(ui: &mut Ui, wert: f64, bereich: std::ops::RangeInclusive<f64>) -> Option<f64> {
    let mut v = wert;
    let r = ui.add(
        DragValue::new(&mut v)
            .speed(0.0)
            .range(bereich)
            .suffix(" m")
            .custom_formatter(|v, _| format!("{v:+.2}").replace('.', ","))
            .custom_parser(|s| s.trim().replace(',', ".").parse::<f64>().ok().filter(|v| v.is_finite())),
    );
    (r.changed() && (v - wert).abs() > 1e-9).then_some(v)
}

impl Plan {
    /// Das Werkzeug nutzt wie Decke und Stütze intern das Verschiebewerkzeug.
    /// Jeder Werkzeugwechsel beendet es.
    pub(crate) fn teilgeschoss_aktiv(&self) -> bool {
        self.teilg.aktiv && self.tool == Tool::Pan && !self.perspective
    }

    /// Projektbrowser, Fenster oder Rechtsklickmenü starten das Zeichnen.
    pub(crate) fn teilgeschoss_starten(&mut self, was: Was) {
        if was != Was::Teilgeschoss && self.book.house.as_ref().is_none_or(|h| h.active + 1 >= h.levels.len()) {
            self.note(
                format!("Ein {} braucht ein Geschoss darüber. Im unteren Geschoss beginnen.", was.titel()),
                false,
            );
            return;
        }
        self.tool(Tool::Pan);
        self.stuetze.beenden();
        self.teilg.beenden();
        self.teilg.aktiv = true;
        self.teilg.was = was;
        self.note(format!("{} · {}", was.titel(), was.hinweis()), false);
    }

    /// Palette und Taste Q: Zeichnen starten, das Fenster mit Höhen dazu.
    pub(crate) fn teilgeschoss_palette(&mut self) {
        let oben = self.book.house.as_ref().is_none_or(|h| h.active + 1 >= h.levels.len());
        // Im obersten Geschoss gibt es keinen Luftraum, wohl aber Halbebenen.
        let was = if oben { Was::Teilgeschoss } else { self.teilg.was };
        self.teilg.fenster = true;
        self.teilgeschoss_starten(was);
    }
    /// Die Taste des aktiven Werkzeugs schaltet weiter: Luftraum,
    /// Rücksprung, Teilgeschoss.
    pub(crate) fn teilgeschoss_modus_weiter(&mut self) {
        let was = match self.teilg.was {
            Was::Luftraum => Was::Ruecksprung,
            Was::Ruecksprung => Was::Teilgeschoss,
            Was::Teilgeschoss => Was::Luftraum,
        };
        self.teilgeschoss_starten(was);
    }

    /// Führt einen Auftrag aus und meldet Fehler in der Statuszeile.
    pub(crate) fn teilgeschoss_auftrag(&mut self, a: Auftrag) -> bool {
        match a.ausfuehren(self) {
            Ok(_) => true,
            Err(e) => {
                self.note(e, true);
                false
            }
        }
    }

    /// Auftrag für eine fertige Kontur nach der gewählten Art.
    fn teilgeschoss_kontur(&mut self, was: Was, kontur: Vec<Pt>) -> bool {
        let ebene = self.book.index();
        let a = match was {
            Was::Teilgeschoss => Auftrag::Teilgeschoss {
                ebene,
                kontur,
                versatz: self.teilg.versatz,
                name: self.teilg.name.clone(),
                typ: crate::platte::decke::werkzeug::STANDARDTYP.into(),
            },
            Was::Luftraum => Auftrag::Bereich { art: Art::Luftraum, ebene, bis: None, kontur },
            Was::Ruecksprung => {
                // Ein Rücksprung bleibt nach oben offen.
                let oben = self.book.house.as_ref().map(|h| h.levels.len() - 1);
                Auftrag::Bereich { art: Art::Ruecksprung, ebene, bis: oben, kontur }
            }
        };
        self.teilgeschoss_auftrag(a)
    }

    /// Klicks und Tasten auf der Zeichenfläche. Liefert `true`, wenn das
    /// Werkzeug die Eingabe übernommen hat.
    pub(crate) fn teilgeschoss_eingabe(&mut self, ui: &Ui, resp: &Response, q: Pt) -> bool {
        if !self.teilgeschoss_aktiv() {
            if self.teilg.aktiv {
                self.teilg.beenden();
            }
            return false;
        }
        let mut fertig = None;
        if !ui.ctx().wants_keyboard_input() {
            let (texte, enter, zurueck) = ui.input(|i| {
                let t: Vec<String> = i
                    .events
                    .iter()
                    .filter_map(|e| match e {
                        Event::Text(s) if !i.modifiers.command => Some(s.clone()),
                        _ => None,
                    })
                    .collect();
                (t, i.key_pressed(Key::Enter), i.key_pressed(Key::Backspace))
            });
            for t in texte {
                self.teilg.tippen(&t);
            }
            if zurueck && self.teilg.eingabe.pop().is_none() {
                self.teilg.start = None;
            }
            if enter && !self.teilg.eingabe.trim().is_empty() {
                fertig = Some(self.teilg.ecke(q));
            }
        }
        if resp.clicked() {
            match self.teilg.start {
                None => self.teilg.start = Some(q),
                Some(_) => fertig = Some(self.teilg.ecke(q)),
            }
        }
        match (fertig, self.teilg.start) {
            (Some(Ok(b)), Some(a)) => {
                if (a.x - b.x).abs() < 0.05 || (a.y - b.y).abs() < 0.05 {
                    self.note("Die Fläche ist mindestens 5 cm breit und tief.", true);
                } else {
                    let was = self.teilg.was;
                    self.teilg.abbrechen();
                    if self.teilgeschoss_kontur(was, rechteck(a, b)) {
                        // Wie bei der Treppe: nach dem Setzen zurück zur Auswahl.
                        self.tool(Tool::Select);
                    }
                }
            }
            (Some(Err(e)), _) => self.note(e, true),
            _ => {}
        }
        if resp.secondary_clicked() && !self.teilg.abbrechen() {
            self.tool(Tool::Select);
        }
        true
    }

    /// Lufträume, Rücksprünge und Halbebenen der aktiven Ebene im Grundriss.
    /// Im offenen Geschoss steht das Kreuz des Luftraums, im Geschoss mit
    /// dem Boden die gestrichelte Kante der Öffnung darüber.
    pub(crate) fn teilgeschoss_zeichnen(&self, p: &Painter, r: Rect, o: Pos2, scale: f32, zeiger: Option<Pt>) {
        let map = |a: Pt| o + vec2(a.x as f32, a.y as f32) * scale;
        let ebene = self.book.index();
        let m = &self.book.teilebenen;
        let geschlossen = |k: &[Pt]| {
            let mut v: Vec<Pos2> = k.iter().map(|a| map(*a)).collect();
            v.push(v[0]);
            v
        };
        // Schacht und Rampe zeichnen ihre Öffnung selbst (BIM-16).
        for b in m.freie().filter(|b| b.ebene <= ebene && ebene <= b.bis) {
            let ring = geschlossen(&b.kontur);
            let farbe = INK.gamma_multiply(0.8);
            let offen = b.offen_auf(ebene);
            if offen && b.art == Art::Luftraum {
                // Deckenöffnung: Kante durchgezogen, dünnes Diagonalkreuz.
                p.add(Shape::line(ring.clone(), Stroke::new(1.2f32, farbe)));
                if b.kontur.len() == 4 {
                    p.line_segment([ring[0], ring[2]], Stroke::new(0.7f32, farbe));
                    p.line_segment([ring[1], ring[3]], Stroke::new(0.7f32, farbe));
                }
            } else {
                p.extend(Shape::dashed_line(&ring, Stroke::new(1.2f32, farbe), 8., 5.));
            }
            let text = format!("{}{} {}", b.art.label(), if offen { "" } else { " darüber" }, b.kennung());
            let at = map(mitte(&b.kontur));
            let g = p.layout_no_wrap(text, FontId::proportional(11.), farbe);
            let platz = Rect::from_center_size(at, g.size() + vec2(8., 4.));
            p.rect_filled(platz, 3, WHITE.gamma_multiply(0.9));
            p.galley(platz.min + vec2(4., 2.), g, farbe);
        }
        let h = Hoehen::aus(&self.book);
        for t in m.teile_auf(ebene) {
            let ring = geschlossen(&t.kontur);
            // Höhensprung: Strich-Punkt-Linie mit Höhenkote.
            p.extend(Shape::dashed_line_with_offset(&ring, Stroke::new(1.6f32, TEAL), &[10., 2.], &[3., 3.], 0.));
            let lo = t.kontur.iter().fold(Pt::new(f64::MAX, f64::MAX), |a, b| Pt::new(a.x.min(b.x), a.y.min(b.y)));
            let text = format!("{} · OKFF {}", t.titel(), crate::gebaeude::elevation(t.z(&h)));
            crate::flaeche::tag(p, r, map(lo) + vec2(6., 6.), &text, TEAL);
        }
        self.teilgeschoss_griffe_zeichnen(p, &map);
        if !self.teilgeschoss_aktiv() {
            return;
        }
        let Some(z) = zeiger else {
            return;
        };
        let ecke = self.teilg.ecke(z);
        let ziel = ecke.as_ref().copied().unwrap_or(z);
        if let Some(a) = self.teilg.start {
            let ring = geschlossen(&rechteck(a, ziel));
            p.add(Shape::line(ring, Stroke::new(1.8f32, TEAL)));
            p.circle_filled(map(a), 3.5, TEAL);
        }
        let at = map(ziel);
        p.circle_filled(at, 5., WHITE);
        p.circle_stroke(at, 5., Stroke::new(1.8f32, TEAL));
        let w = &self.teilg;
        let text = match (w.start, ecke.is_ok()) {
            (_, false) => format!("{}   ·   Maß prüfen", w.eingabe),
            (Some(_), _) if !w.eingabe.is_empty() => format!("{}   ·   Enter", w.eingabe),
            (Some(a), _) => format!(
                "{} · {:.2} × {:.2} m",
                w.was.titel(),
                (ziel.x - a.x).abs(),
                (ziel.y - a.y).abs()
            )
            .replace('.', ","),
            (None, _) => format!("{} · erste Ecke", w.was.titel()),
        };
        crate::flaeche::tag(p, r, at + vec2(14., 16.), &text, if ecke.is_ok() { TEAL } else { RED });
    }

    /// Einträge unter den Geschossen im Projektbrowser.
    pub(crate) fn teilgeschoss_browser(&mut self, ui: &mut Ui, frei: bool) {
        let ebene = self.book.index();
        let h = Hoehen::aus(&self.book);
        let teile: Vec<(String, String)> = self
            .book
            .teilebenen
            .teile_auf(ebene)
            .map(|t| (t.titel(), crate::gebaeude::elevation(t.z(&h))))
            .collect();
        for (titel, hoehe) in teile {
            ui.horizontal(|ui| {
                ui.add_space(22.);
                ui.label(txt(format!("↳ {titel}")).size(12.).color(SUB));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.add_space(8.);
                    ui.label(txt(hoehe).size(11.).color(SUB));
                });
            });
        }
        ui.horizontal_wrapped(|ui| {
            ui.add_space(6.);
            let r = ui.add_enabled(frei, Button::new(txt("Teilgeschoss, Luftraum …")).frame(false));
            #[cfg(test)]
            ui.ctx()
                .data_mut(|d| d.insert_temp(Id::new(("Teilgeschoss", "Browser")), r.rect));
            if r
                .on_hover_text("Halbebene mit Höhenversatz anlegen, Luftraum oder Rücksprung zeichnen")
                .clicked()
            {
                self.teilg.fenster = true;
            }
        });
    }

    /// Rechtsklick in den Grundriss: Raum als Luftraum oder Teilgeschoss,
    /// vorhandene Bereiche ändern. `raum` ist die Kontur des Raums am Punkt.
    pub(crate) fn kontext_teilgeschoss(&mut self, ui: &mut Ui, raum: Option<Vec<Pt>>, p: Pt) {
        use crate::kontext::{aktiv, punkt};
        let ebene = self.book.index();
        let m = &self.book.teilebenen;
        let teil = m.teil_bei(ebene, p).map(|t| (t.id, t.kennung()));
        let bereich = m.bereich_bei(ebene, p).map(|b| (b.id, b.kennung(), b.art));
        let oben = self.book.house.as_ref().is_some_and(|h| h.active + 1 < h.levels.len());
        if raum.is_none() && teil.is_none() && bereich.is_none() {
            return;
        }
        ui.separator();
        let im_bereich = bereich.is_some();
        // Öffnungen von Schacht und Rampe ändert nur ihr Bauteil (BIM-16).
        let gefuehrt = bereich.as_ref().is_some_and(|b| b.2.gefuehrt());
        if let Some((id, kennung, art)) = bereich.filter(|_| !gefuehrt) {
            if punkt(ui, &format!("{} {kennung} schließen", art.label()), "") {
                self.teilgeschoss_auftrag(Auftrag::Entfernen { ziel: Ziel::Bereich(id) });
            }
        } else if let Some(k) = raum.clone().filter(|_| teil.is_none() && !gefuehrt) {
            if aktiv(ui, oben, "Als Luftraum", "") {
                self.teilgeschoss_kontur(Was::Luftraum, k);
            }
        }
        if let Some((id, kennung)) = teil {
            if punkt(ui, &format!("Teilgeschoss {kennung} entfernen"), "") {
                self.teilgeschoss_auftrag(Auftrag::Entfernen { ziel: Ziel::Teil(id) });
            }
        } else if let Some(k) = raum.filter(|_| !im_bereich) {
            let text = format!("Als Teilgeschoss {}", super::meter(self.teilg.versatz));
            if punkt(ui, &text, "") {
                self.teilgeschoss_kontur(Was::Teilgeschoss, k);
            }
        }
        if punkt(ui, "Teilgeschosse und Lufträume …", "") {
            self.teilg.fenster = true;
        }
    }

    /// Wie [`Self::kontext_teilgeschoss`], sucht den Raum am Punkt selbst.
    pub(crate) fn kontext_teilgeschoss_bei(&mut self, ui: &mut Ui, p: Pt) {
        let raum = crate::raeume::erkennen(&self.doc)
            .into_iter()
            .find(|r| super::innen(&r.punkte, p))
            .map(|r| r.punkte);
        self.kontext_teilgeschoss(ui, raum, p);
    }

    /// Fenster „Teilgeschosse und Lufträume“ am rechten Rand.
    pub(crate) fn teilgeschoss_fenster(&mut self, c: &Context) {
        if !self.teilg.fenster {
            return;
        }
        let h = Hoehen::aus(&self.book);
        let ebene = self.book.index();
        let modell = self.book.teilebenen.clone();
        let geschosse = h.anzahl();
        let halb = (h.z(ebene + 1) - h.z(ebene)) / 2.;
        let mehrere = self.book.house.as_ref().is_some_and(|x| x.levels.len() > 1);
        let treppen = self.book.house.iter().flat_map(|x| x.stairs.iter().map(|s| s.kennung()));
        let podeste: Vec<(crate::treppe::Kennung, f64)> = treppen
            .filter(|k| k.lower < geschosse)
            .filter_map(|k| podesthoehe(&self.book, k).map(|p| (k, h.z(k.lower) + p)))
            .collect();
        let befunde = kontrolle(&self.book);
        let zeilen = ansicht::flaechen(&self.doc, &self.book);
        let frei = self.proposal.is_none() && self.job.is_none();
        let mut offen = true;
        let mut auftraege = Vec::new();
        let mut starten = None;
        Window::new("Teilgeschosse und Lufträume")
            .id(Id::new("teilgeschoss-fenster"))
            .open(&mut offen)
            .anchor(Align2::RIGHT_TOP, vec2(-12., 96.))
            .default_width(340.)
            .resizable(false)
            .collapsible(false)
            .show(c, |ui| {
                ui.add_enabled_ui(frei, |ui| {
                    ui.label(bold(format!("Neu in {}", crate::gebaeude::name(ebene)), 12.5).color(SUB));
                    ui.horizontal(|ui| {
                        ui.add_sized([110., 20.], Label::new(txt("Höhenversatz").color(SUB)));
                        if let Some(v) = feld(ui, self.teilg.versatz, -VERSATZ.1..=VERSATZ.1) {
                            self.teilg.versatz = v;
                        }
                    });
                    if mehrere && halb > VERSATZ.0 {
                        ui.horizontal(|ui| {
                            ui.add_sized([110., 20.], Label::new(txt("").color(SUB)));
                            if knopf(ui, true, "½ Geschoss hoch", "Halbe Geschosshöhe über dem Fertigfußboden") {
                                self.teilg.versatz = halb;
                            }
                            if knopf(ui, true, "½ tief", "Halbe Geschosshöhe unter dem Fertigfußboden") {
                                self.teilg.versatz = -halb;
                            }
                        });
                    }
                    ui.horizontal(|ui| {
                        ui.add_sized([110., 20.], Label::new(txt("Name").color(SUB)));
                        ui.add(TextEdit::singleline(&mut self.teilg.name).hint_text("etwa Galerie").desired_width(170.));
                    });
                    ui.horizontal_wrapped(|ui| {
                        if knopf(ui, true, "Teilgeschoss zeichnen", "Halbebene über zwei Ecken im Grundriss") {
                            starten = Some(Was::Teilgeschoss);
                        }
                        if knopf(ui, mehrere, "Luftraum zeichnen", "Offener Bereich, die Decken darüber werden ausgeschnitten") {
                            starten = Some(Was::Luftraum);
                        }
                        if knopf(ui, mehrere, "Rücksprung zeichnen", "Zurückgesetzter Bereich am Gebäuderand") {
                            starten = Some(Was::Ruecksprung);
                        }
                    });
                    if !modell.is_empty() {
                        ui.separator();
                    }
                    for t in modell.teile.values() {
                        ui.label(bold(format!("{} · {}", t.titel(), crate::gebaeude::name(t.ebene)), 12.5));
                        ui.horizontal(|ui| {
                            ui.add_sized([110., 20.], Label::new(txt("Höhenversatz").color(SUB)));
                            if let Some(v) = feld(ui, t.versatz, -VERSATZ.1..=VERSATZ.1) {
                                auftraege.push(Auftrag::Versatz { teil: t.id, versatz: v });
                            }
                            ui.label(txt(format!("OKFF {}", crate::gebaeude::elevation(t.z(&h)))).color(SUB));
                        });
                        ui.horizontal_wrapped(|ui| {
                            for (k, z) in &podeste {
                                let text = format!("Auf Podest {}{}", crate::gebaeude::elevation(*z), k.zusatz());
                                if knopf(ui, t.podesttreppe() != Some(*k), &text, "Höhe vom Zwischenpodest der Treppe übernehmen und binden") {
                                    auftraege.push(Auftrag::Podest { teil: t.id, treppe: Some(k.lower), nr: k.nr });
                                }
                            }
                            if knopf(ui, true, &format!("{} entfernen", t.kennung()), "Halbebene und ihren Boden entfernen") {
                                auftraege.push(Auftrag::Entfernen { ziel: Ziel::Teil(t.id) });
                            }
                        });
                    }
                    for b in modell.freie() {
                        ui.horizontal(|ui| {
                            ui.label(bold(format!("{} {}", b.art.label(), b.kennung()), 12.5));
                            ui.label(txt(format!("{:.2} m² · ab {}", b.flaeche(), crate::gebaeude::name(b.ebene))).color(SUB));
                        });
                        ui.horizontal(|ui| {
                            ui.add_sized([110., 20.], Label::new(txt("Offen bis").color(SUB)));
                            ComboBox::from_id_salt(("teilgeschoss-bis", b.id))
                                .selected_text(crate::gebaeude::name(b.bis))
                                .show_ui(ui, |ui| {
                                    for e in b.ebene + 1..geschosse {
                                        if ui.selectable_label(e == b.bis, crate::gebaeude::name(e)).clicked() && e != b.bis {
                                            auftraege.push(Auftrag::Bis { bereich: b.id, bis: e });
                                        }
                                    }
                                });
                            if knopf(ui, true, &format!("{} schließen", b.kennung()), "Bereich entfernen, die Decken werden wieder geschlossen") {
                                auftraege.push(Auftrag::Entfernen { ziel: Ziel::Bereich(b.id) });
                            }
                        });
                    }
                });
                if !befunde.is_empty() {
                    ui.separator();
                    ui.label(bold("Kontrolle", 12.5).color(SUB));
                    for b in &befunde {
                        let (zeichen, farbe) = if b.offen { ("!", WARNUNG) } else { ("✓", GUT) };
                        ui.horizontal_wrapped(|ui| {
                            ui.label(bold(zeichen, 12.5).color(farbe));
                            ui.label(txt(&b.text).color(if b.offen { WARNUNG } else { INK }));
                        });
                    }
                }
                if !modell.is_empty() {
                    ui.separator();
                    ui.label(bold("Flächen je Ebene", 12.5).color(SUB));
                    Grid::new("teilgeschoss-flaechen").num_columns(4).spacing([14., 3.]).show(ui, |ui| {
                        for t in ["Ebene", "OKFF", "Luftraum", "zählt"] {
                            ui.label(txt(t).size(11.).color(SUB));
                        }
                        ui.end_row();
                        let m2 = |v: f64| format!("{v:.2} m²").replace('.', ",");
                        for z in &zeilen {
                            let name = match z.teil.and_then(|id| modell.teile.get(&id)) {
                                Some(t) => format!("↳ {}", t.titel()),
                                None => crate::gebaeude::name(z.ebene),
                            };
                            ui.label(txt(name));
                            ui.label(txt(crate::gebaeude::elevation(z.okff)));
                            ui.label(txt(if z.abzug > 0.005 { format!("− {}", m2(z.abzug)) } else { "–".into() }));
                            ui.label(txt(m2(z.zaehlt())));
                            ui.end_row();
                        }
                    });
                }
            });
        if !offen {
            self.teilg.fenster = false;
        }
        if let Some(was) = starten {
            self.teilgeschoss_starten(was);
        }
        for a in auftraege {
            self.teilgeschoss_auftrag(a);
        }
    }
}
