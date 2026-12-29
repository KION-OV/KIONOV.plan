//! Dachwerkzeug im Grundriss. Taste U oder Palette „Dach“.
//!
//! * Ein Klick ins Gebäude übernimmt den Umriss der Außenwände.
//! * Ein Klick außerhalb beginnt einen Umriss als Polygon. Klick auf den
//!   Anfangspunkt, Enter oder Rechtsklick schließt ihn.
//! * Getippte Zahlen gelten für das aktive Feld (Neigung, Traufhöhe,
//!   Überstand), Tab wechselt das Feld, Enter übernimmt. Nach dem Anlegen
//!   ändert die Eingabe das eben gezeichnete Dach über die Fachoperation.
//!
//! Das Werkzeug nutzt intern das Verschiebewerkzeug wie das Deckenwerkzeug
//! (BIM-12). Jeder Werkzeugwechsel beendet es dadurch von selbst.
use super::flaechen::{innen, linien, Art};
use super::vorgang::{Aenderung, Vorgabe};
use super::*;
use crate::app::{bold, txt, Plan, Tool, EDGE, INK, RED, SUB, TEAL, WHITE};
use eframe::egui::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Feld {
    #[default]
    Neigung,
    Traufe,
    Ueberstand,
}
impl Feld {
    fn titel(self) -> &'static str {
        match self {
            Self::Neigung => "Neigung",
            Self::Traufe => "Traufhöhe",
            Self::Ueberstand => "Überstand",
        }
    }
    fn einheit(self) -> &'static str {
        match self {
            Self::Neigung => "°",
            _ => " m",
        }
    }
    fn weiter(self) -> Self {
        match self {
            Self::Neigung => Self::Traufe,
            Self::Traufe => Self::Ueberstand,
            Self::Ueberstand => Self::Neigung,
        }
    }
}

#[derive(Default)]
pub(crate) struct Werkzeug {
    pub aktiv: bool,
    pub vorgabe: Vorgabe,
    pub punkte: Vec<Pt>,
    pub eingabe: String,
    pub feld: Feld,
    /// Mit diesem Werkzeuglauf angelegtes Dach. Getippte Werte ändern es.
    pub letztes: Option<String>,
    /// Fokus beim letzten Bild. Tab ohne Fokus gibt egui sonst dem ersten
    /// Bedienelement, statt das Feld am Zeiger zu wechseln.
    fokus: Option<Id>,
    tab: bool,
    /// Zuletzt vorgeschlagene Traufhöhe. Solange die Vorgabe ihr gleicht,
    /// folgt sie Neigung und Dachtyp.
    vorschlag: f64,
    /// Geöffnetes Fenster zu einer Giebelöffnung.
    pub giebel: Option<giebelfenster::Dialog>,
}

fn zahl(s: &str) -> Option<f64> {
    s.trim()
        .trim_end_matches(['°', 'm', ' '])
        .replace(',', ".")
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite())
}

impl Plan {
    pub(crate) fn dach_aktiv(&self) -> bool {
        self.rahmen.dach.aktiv && self.tool == Tool::Pan && !self.perspective
    }
    /// Palette „Dach“ oder Taste U.
    pub(crate) fn dach_starten(&mut self) {
        self.tool(Tool::Pan);
        let w = &mut self.rahmen.dach;
        w.aktiv = true;
        w.punkte.clear();
        w.eingabe.clear();
        w.letztes = None;
        w.vorschlag = w.vorgabe.traufe;
        self.dach_vorschlag();
        self.note(
            "Dach · Ins Gebäude klicken oder Umriss als Polygon zeichnen. Neigung eintippen, Tab wechselt das Feld.",
            false,
        );
    }
    /// Hält die Traufhöhe für das nächste Dach auf dem Auflager, bis eine
    /// eigene Höhe eingegeben ist.
    fn dach_vorschlag(&mut self) {
        let v = &self.rahmen.dach.vorgabe;
        let typ = Dachtyp::finden(&v.typ).unwrap_or(&TYPEN[0]);
        let z = self.dach_auflage(self.book.index(), typ, v.anfangsneigung());
        let w = &mut self.rahmen.dach;
        if (w.vorgabe.traufe - w.vorschlag).abs() < 1e-9 {
            w.vorgabe.traufe = z;
        }
        w.vorschlag = z;
    }
    /// Index des Dachs der aktiven Ebene an diesem Punkt. Trifft Dachlinien
    /// und den Dachüberstand außerhalb des Gebäudes.
    pub(crate) fn dach_bei(&self, p: Pt, tol: f64) -> Option<usize> {
        let gebaeude = super::umriss::hausflucht(&self.doc, &self.book).ok();
        daecher(&self.book).iter().enumerate().find_map(|(i, d)| {
            if self.dach_ebene(d) != Some(self.book.index()) {
                return None;
            }
            let f = d.flaechen().ok()?;
            let nah = linien(&f).iter().any(|l| abstand(p, l.a, l.b) < tol);
            let ueber = f.iter().any(|x| innen(&x.ring, p))
                && !gebaeude.as_ref().is_some_and(|g| innen(g, p));
            (nah || ueber).then_some(i)
        })
    }
    fn dach_ebene(&self, d: &Dach) -> Option<usize> {
        let n = self.book.house.as_ref().map_or(1, |h| h.levels.len());
        (0..n).find(|i| self.book.identity.part("storey", i) == d.level)
    }
    fn dach_wert(&mut self, wert: f64) {
        let feld = self.rahmen.dach.feld;
        let w = &mut self.rahmen.dach;
        let grenzen = match feld {
            Feld::Neigung => 1.0..=75.,
            Feld::Traufe => -50.0..=500.,
            Feld::Ueberstand => 0.0..=3.,
        };
        if !grenzen.contains(&wert) {
            self.note(format!("{} außerhalb von {:?}.", feld.titel(), grenzen), true);
            return;
        }
        match feld {
            Feld::Neigung => w.vorgabe.neigung = wert,
            Feld::Traufe => w.vorgabe.traufe = wert,
            Feld::Ueberstand => w.vorgabe.ueberstand = wert,
        }
        self.dach_vorschlag();
        let w = &self.rahmen.dach;
        let Some(dach) = w.letztes.clone().filter(|id| daecher(&self.book).iter().any(|d| &d.id == id)) else {
            self.note(format!("{} {wert} für das nächste Dach.", feld.titel()).replace('.', ","), false);
            return;
        };
        let a = match feld {
            Feld::Neigung => Aenderung::Neigung { dach, grad: wert },
            Feld::Traufe => Aenderung::Traufe { dach, hoehe: wert },
            Feld::Ueberstand => Aenderung::Ueberstand { dach, meter: wert },
        };
        let r = self.dach_setzen(a);
        self.dach_melden(r);
    }
    pub(crate) fn dach_melden(&mut self, r: R<String>) {
        match r {
            Ok(s) => self.note(format!("{s} · Strg+Z nimmt es zurück."), false),
            Err(e) => self.note(e, true),
        }
    }
    fn dach_anlegen(&mut self, r: R<String>) {
        if r.is_ok() {
            self.rahmen.dach.letztes = daecher(&self.book).last().map(|d| d.id.clone());
        }
        self.rahmen.dach.punkte.clear();
        self.dach_melden(r);
    }
    fn dach_polygon_schliessen(&mut self) -> bool {
        if self.rahmen.dach.punkte.len() < 3 {
            return false;
        }
        let pts = std::mem::take(&mut self.rahmen.dach.punkte);
        let v = self.rahmen.dach.vorgabe.clone();
        let r = self.dach_aus_umriss(pts, &v);
        self.dach_anlegen(r);
        true
    }
    /// Klicks und Tasten auf der Zeichenfläche. `true`, wenn das Werkzeug
    /// die Eingabe verwendet hat.
    pub(crate) fn dach_eingabe(&mut self, ui: &Ui, resp: &Response, raw: Pt, q: Pt) -> bool {
        if !self.dach_aktiv() {
            if self.rahmen.dach.aktiv && self.tool != Tool::Pan {
                self.rahmen.dach.aktiv = false;
                self.rahmen.dach.punkte.clear();
            }
            return false;
        }
        let tol = 10. / self.scale.max(1e-6) as f64;
        let jetzt = ui.ctx().memory(|m| m.focused());
        let gedrueckt = ui.input(|i| i.modifiers.is_none() && i.key_pressed(Key::Tab));
        if let Some(id) = jetzt.filter(|_| self.rahmen.dach.fokus.is_none()) {
            if gedrueckt || self.rahmen.dach.tab {
                ui.ctx().memory_mut(|m| m.surrender_focus(id));
            }
        }
        self.rahmen.dach.tab = false;
        if !ui.ctx().wants_keyboard_input() {
            let (texte, enter, zurueck, tab) = ui.input_mut(|i| {
                let t: Vec<String> = i
                    .events
                    .iter()
                    .filter_map(|e| match e {
                        Event::Text(s) if !i.modifiers.command => Some(s.clone()),
                        Event::Paste(s) => Some(s.trim().to_owned()),
                        _ => None,
                    })
                    .collect();
                let tab = i.consume_key(Modifiers::NONE, Key::Tab);
                (t, i.key_pressed(Key::Enter), i.key_pressed(Key::Backspace), tab)
            });
            for t in texte {
                if t.chars().all(|c| c.is_ascii_digit() || ",.-°".contains(c))
                    && (self.rahmen.dach.eingabe.len() + t.len() <= 16)
                {
                    self.rahmen.dach.eingabe.push_str(&t);
                }
            }
            if tab {
                let w = &mut self.rahmen.dach;
                w.feld = w.feld.weiter();
                w.eingabe.clear();
                w.tab = true;
            }
            if zurueck && self.rahmen.dach.eingabe.pop().is_none() {
                self.rahmen.dach.punkte.pop();
            }
            if enter {
                let e = std::mem::take(&mut self.rahmen.dach.eingabe);
                if !e.trim().is_empty() {
                    match zahl(&e) {
                        Some(v) => self.dach_wert(v),
                        None => self.note(format!("„{e}“ ist keine Zahl."), true),
                    }
                } else {
                    self.dach_polygon_schliessen();
                }
            }
        }
        if resp.clicked() {
            let punkte = &self.rahmen.dach.punkte;
            if punkte.len() >= 3 && punkte[0].dist(q) < tol {
                self.dach_polygon_schliessen();
            } else if punkte.is_empty()
                && super::umriss::hausflucht(&self.doc, &self.book).is_ok_and(|u| innen(&u, raw))
            {
                let v = self.rahmen.dach.vorgabe.clone();
                let r = self.dach_aus_gebaeude(raw, &v);
                self.dach_anlegen(r);
            } else {
                self.rahmen.dach.punkte.push(q);
            }
        }
        if resp.secondary_clicked() && !self.dach_polygon_schliessen() {
            if self.rahmen.dach.punkte.is_empty() {
                self.tool(Tool::Select);
            } else {
                self.rahmen.dach.punkte.clear();
            }
        }
        self.rahmen.dach.fokus = ui.ctx().memory(|m| m.focused());
        true
    }

    /// Schilder der Abläufe in der Dachaufsicht, damit Raumschilder ausweichen.
    pub(crate) fn dach_schilder(&self, p: &Painter, o: Pos2, scale: f32) -> Vec<Rect> {
        let mut out = Vec::new();
        for d in daecher(&self.book) {
            if d.ablaeufe.is_empty() || self.dach_ebene(d) != Some(self.book.index()) {
                continue;
            }
            out.extend(crate::flachdach::belegte(p, &self.book, d, |a| o + vec2(a.x as f32, a.y as f32) * scale)); // BIM-25
            let Ok(f) = d.flaechen() else { continue };
            for (a, e) in d.ablaeufe.iter().zip(&d.einzuege(&f)) {
                let at = o + vec2(a.ort.x as f32, a.ort.y as f32) * scale;
                out.push(ablaufschild(p, at, &a.name, e.grund).0);
            }
        }
        out
    }
    /// Dachaufsicht der aktiven Ebene, Abläufe und die Vorschau des Werkzeugs.
    pub(crate) fn dach_zeichnen(&self, p: &Painter, r: Rect, o: Pos2, scale: f32, zeiger: Option<Pt>) {
        let map = |a: Pt| o + vec2(a.x as f32, a.y as f32) * scale;
        for d in daecher(&self.book) {
            if self.dach_ebene(d) != Some(self.book.index()) {
                continue;
            }
            let Ok(f) = d.flaechen() else { continue };
            crate::gruendach::zeichnen(p, &self.book, d, map); // BIM-23
            crate::flachdach::zeichnen(p, &self.book, d, map); // BIM-25
            rand::zeichnen(p, &self.doc, &self.book, d, map);
            sparren::zeichnen(p, &self.book, d, &f, map); // BIM-36
            aufsicht(p, d, &f, map);
        }
        if !self.dach_aktiv() {
            return;
        }
        let Some(z) = zeiger else { return };
        let w = &self.rahmen.dach;
        if w.punkte.is_empty() {
            if let Ok(u) = super::umriss::hausflucht(&self.doc, &self.book) {
                if innen(&u, z) {
                    let pts: Vec<Pos2> = u.iter().map(|&a| map(a)).collect();
                    p.add(Shape::dashed_line(&[pts.clone(), vec![pts[0]]].concat(), Stroke::new(1.6f32, TEAL), 7., 4.));
                }
            }
        } else {
            let mut pts: Vec<Pos2> = w.punkte.iter().map(|&a| map(a)).collect();
            pts.push(map(z));
            p.add(Shape::line(pts.clone(), Stroke::new(1.8f32, TEAL)));
            for a in &pts[..pts.len() - 1] {
                p.circle_filled(*a, 3.5, TEAL);
            }
        }
        let at = map(z);
        let text = if w.eingabe.is_empty() {
            format!(
                "{} {}   ·   {} · {}   ·   Tab",
                w.feld.titel(),
                match w.feld {
                    Feld::Neigung => format!("{:.1}°", w.vorgabe.neigung),
                    Feld::Traufe => format!("{:.2} m", w.vorgabe.traufe),
                    Feld::Ueberstand => format!("{:.2} m", w.vorgabe.ueberstand),
                },
                w.vorgabe.form.kurz(),
                if w.punkte.is_empty() { "Klick ins Gebäude" } else { "Anfangspunkt schließt" }
            )
            .replace('.', ",")
        } else {
            format!("{} {}{}   ·   Enter", w.feld.titel(), w.eingabe, w.feld.einheit())
        };
        let galley = p.layout_no_wrap(text, FontId::proportional(12.), INK);
        let pos = at + vec2(14., 16.);
        let rect = Rect::from_min_size(pos, galley.size() + vec2(12., 6.));
        let rect = rect.translate(vec2((r.right() - rect.right()).min(0.), (r.bottom() - rect.bottom()).min(0.)));
        p.rect_filled(rect, 5, WHITE);
        p.rect_stroke(rect, 5, Stroke::new(1f32, TEAL), StrokeKind::Inside);
        p.galley(rect.min + vec2(6., 3.), galley, INK);
        p.circle_stroke(at, 5., Stroke::new(1.8f32, TEAL));
    }

    /// Werte des Dachwerkzeugs in der Infoleiste.
    pub(crate) fn dach_infoleiste(&mut self, ui: &mut Ui) {
        let mut v = self.rahmen.dach.vorgabe.clone();
        self.formwahl(ui, &mut v); // BIM-36
        trenner(ui);
        ui.label(txt("Neigung"));
        ui.add_sized([58., 26.], DragValue::new(&mut v.neigung).speed(0.5).range(1.0..=75.).suffix("°"));
        ui.label(txt("Traufe"));
        ui.add_sized([66., 26.], DragValue::new(&mut v.traufe).speed(0.01).range(-50.0..=500.).suffix(" m"));
        ui.label(txt("Überstand"));
        ui.add_sized([62., 26.], DragValue::new(&mut v.ueberstand).speed(0.01).range(0.0..=3.).suffix(" m"));
        trenner(ui);
        crate::typwahl::dachtyp(ui, &mut v.typ);
        if v != self.rahmen.dach.vorgabe {
            self.rahmen.dach.vorgabe = v;
        }
        self.dach_vorschlag();
        if let Some(id) = self.rahmen.dach.letztes.clone() {
            if daecher(&self.book).iter().any(|d| d.id == id) {
                trenner(ui);
                if ui.button("Wände bis zum Dach").on_hover_text("Außenwände und Innenwände bis zur Dachunterseite führen, auch unter First, Grat und Kehle").clicked() {
                    let r = self.dach_waende_fuehren(&id);
                    self.dach_melden(r);
                }
            }
        }
    }

    /// Rechtsklickmenü an einem Dach.
    pub(crate) fn kontext_dach(&mut self, ui: &mut Ui, ix: usize, p: Pt) {
        use crate::kontext::punkt;
        let Some(d) = daecher(&self.book).get(ix).cloned() else {
            ui.close_menu();
            return;
        };
        let f = d.flaechen().unwrap_or_default();
        ui.add_space(2.);
        ui.label(bold(format!("{} · {} · {:.1}°", d.name, d.form.kurz(), d.neigung()).replace('.', ","), 12.5).color(SUB));
        ui.separator();
        ui.menu_button("Neigung", |ui| {
            // Am Mansard- und Tonnendach gilt die Neigung an der Traufe.
            let steil = matches!(d.form, Form::Mansard | Form::Tonne);
            for g in if steil { [45., 50., 55., 60., 65., 70., 75.] } else { [15., 22., 30., 35., 40., 45., 50.] } {
                if ui.selectable_label((d.neigung() - g).abs() < 1e-9, format!("{g:.0}°")).clicked() {
                    let r = self.dach_setzen(Aenderung::Neigung { dach: d.id.clone(), grad: g });
                    self.dach_melden(r);
                    ui.close_menu();
                }
            }
            ui.label(txt("Andere Neigung: U, Zahl tippen, Enter"));
        });
        ui.menu_button("Dachform", |ui| {
            for form in Form::ALLE {
                if ui.selectable_label(d.form == form, form.titel()).clicked() {
                    let r = self.dach_setzen(Aenderung::Form { dach: d.id.clone(), form });
                    self.dach_melden(r);
                    ui.close_menu();
                }
            }
        });
        self.kontext_form(ui, &d); // BIM-36
        // Nächste Umrisskante zum Klickpunkt.
        let kante = d
            .teile
            .iter()
            .enumerate()
            .flat_map(|(t, x)| {
                let n = x.ring.len();
                (0..n).map(move |k| (t, k, abstand(p, x.ring[k], x.ring[(k + 1) % n])))
            })
            .filter(|(t, k, _)| d.teile[*t].kanten[*k] != Kante::Anschluss)
            .min_by(|a, b| a.2.total_cmp(&b.2));
        if let Some((t, k, _)) = kante {
            let jetzt = d.teile[t].kanten[k];
            ui.menu_button(format!("Kante {} · {}", k + 1, jetzt.titel()), |ui| {
                for rolle in Kante::ALLE {
                    if ui.selectable_label(jetzt == rolle, rolle.titel()).clicked() && jetzt != rolle {
                        let r = self.dach_setzen(Aenderung::Kante { dach: d.id.clone(), teil: t, kante: k, rolle });
                        self.dach_melden(r);
                        ui.close_menu();
                    }
                }
            });
        }
        // Gaube in der Fläche unter dem Klickpunkt.
        let flaeche = f.iter().find(|x| innen(&x.ring, p));
        if let Some(x) = flaeche {
            let (a, u, m) = d.teile[x.teil].innen_normale(x.kante);
            let s = (p.x - a.x) * u.x + (p.y - a.y) * u.y;
            let t = (p.x - a.x) * m.x + (p.y - a.y) * m.y;
            // Am Tonnendach und am Krüppelwalm gibt es keine Gaube.
            let teil = &d.teile[x.teil];
            let gaube = !teil.gebogen() && teil.kanten[teil.basis(x.kante)] == Kante::Traufe;
            for art in [Gaubenart::Schlepp, Gaubenart::Sattel].into_iter().filter(|_| gaube) {
                if punkt(ui, &format!("{} hier einfügen", art.titel()), "") {
                    // Die untere Mansardfläche ist im Grundriss nur schmal.
                    let steil = x.neigung > 55.;
                    let g = Gaube {
                        id: String::new(),
                        art,
                        teil: x.teil,
                        kante: x.kante,
                        mitte: s,
                        abstand: if steil { 0.1 } else { (t - 0.65).max(0.3) },
                        breite: 1.6,
                        hoehe: 1.3,
                        neigung: match art {
                            Gaubenart::Schlepp if steil => 5.,
                            Gaubenart::Schlepp => (x.neigung * 0.4).max(5.),
                            Gaubenart::Sattel => 30.,
                        },
                    };
                    let r = self.dach_setzen(Aenderung::Gaube { dach: d.id.clone(), gaube: g });
                    self.dach_melden(r);
                }
            }
        }
        if punkt(ui, "Ablauf hier setzen", "") {
            let a = Ablauf { id: String::new(), name: String::new(), ort: p, durchmesser: None };
            let r = self.dach_setzen(Aenderung::Ablauf { dach: d.id.clone(), ablauf: a });
            self.dach_melden(r);
        }
        if let Some(g) = d.gauben.iter().find(|g| g.oeffnung(&d).is_ok_and(|c| c.lo.x <= p.x && p.x <= c.hi.x && c.lo.y <= p.y && p.y <= c.hi.y)) {
            if punkt(ui, &format!("{} entfernen", g.art.titel()), "") {
                let r = self.dach_setzen(Aenderung::GaubeEntfernen { dach: d.id.clone(), id: g.id.clone() });
                self.dach_melden(r);
            }
        }
        if let Some(a) = d.ablaeufe.iter().find(|a| a.ort.dist(p) < 0.4) {
            if punkt(ui, &format!("{} entfernen", a.name), "") {
                let r = self.dach_setzen(Aenderung::AblaufEntfernen { dach: d.id.clone(), id: a.id.clone() });
                self.dach_melden(r);
            }
        }
        ui.menu_button("Dachtyp", |ui| {
            for t in TYPEN {
                if ui.selectable_label(t.key == d.typ, t.name).clicked() && t.key != d.typ {
                    let r = self.dach_setzen(Aenderung::Typ { dach: d.id.clone(), typ: t.key.into() });
                    self.dach_melden(r);
                    ui.close_menu();
                }
            }
        });
        if self.dach_luft(&d).is_some_and(|x| x.abs() > 5e-3) && punkt(ui, "Traufe auf Auflager setzen", "") {
            let r = self.dach_auflegen(&d.id);
            self.dach_melden(r);
        }
        if punkt(ui, "Wände bis zum Dach führen", "") {
            let r = self.dach_waende_fuehren(&d.id);
            self.dach_melden(r);
        }
        if d.waende && d.attika.is_none() && punkt(ui, "Außenwände an der Wandkrone enden", "") {
            let r = self.dach_setzen(Aenderung::Waende { dach: d.id.clone(), an: false });
            self.dach_melden(r);
        }
        if d.neigung() <= FLACH_BIS {
            ui.menu_button("Attika", |ui| {
                for h in [None, Some(0.15), Some(0.25), Some(0.4), Some(0.9)] {
                    let text = h.map_or("Keine".into(), |h: f64| format!("{:.0} cm über Dachhaut", h * 100.));
                    let jetzt = d.attika.map(|a| a.hoehe);
                    if ui.selectable_label(jetzt == h, text).clicked() && jetzt != h {
                        let r = self.dach_attika(&d.id, h);
                        self.dach_melden(r);
                        ui.close_menu();
                    }
                }
            });
        }
        self.kontext_rand(ui, &d, &f, p);
        if punkt(ui, "Mengen anzeigen", "") {
            match d.bericht(&self.book) {
                Ok(mut s) => {
                    for k in super::wand::koepfe(&self.doc, &self.book).iter().filter(|k| k.dach == d.id) {
                        s += &format!("Wand #{} bis Dach · {:.3} m³\n", k.wand, k.volumen()).replace('.', ",");
                    }
                    s += &rand::bericht(&self.doc, &self.book, &d);
                    self.note(s, false)
                }
                Err(e) => self.note(e, true),
            }
        }
        ui.separator();
        if punkt(ui, "Dach löschen", "") {
            let r = self.dach_setzen(Aenderung::Loeschen { dach: d.id.clone() });
            self.dach_melden(r);
        }
    }
}

fn trenner(ui: &mut Ui) {
    let (r, _) = ui.allocate_exact_size(vec2(11., 22.), Sense::hover());
    ui.painter().vline(r.center().x, r.y_range(), Stroke::new(1f32, EDGE));
}

pub(crate) fn abstand(p: Pt, a: Pt, b: Pt) -> f64 {
    let l = a.dist(b);
    if l < 1e-12 {
        return p.dist(a);
    }
    let u = (b - a) * (1. / l);
    let t = ((p.x - a.x) * u.x + (p.y - a.y) * u.y).clamp(0., l);
    p.dist(a + u * t)
}

/// Dachaufsicht: Linien nach Art, Gauben und Abläufe mit Teilfläche.
pub(super) fn aufsicht(p: &Painter, d: &Dach, f: &[Flaeche], map: impl Fn(Pt) -> Pos2) {
    let kehle = Color32::from_rgb(52, 104, 168);
    for l in linien(f) {
        let (a, b) = (map(l.a), map(l.b));
        match l.art {
            Art::Traufe => {
                p.line_segment([a, b], Stroke::new(1.6f32, INK));
            }
            Art::Ortgang => {
                p.line_segment([a, b], Stroke::new(1.3f32, INK));
            }
            Art::First => {
                p.line_segment([a, b], Stroke::new(2.4f32, TEAL));
            }
            Art::Grat => {
                p.add(Shape::dashed_line(&[a, b], Stroke::new(1.5f32, TEAL), 9., 3.));
            }
            Art::Kehle => {
                p.add(Shape::dashed_line(&[a, b], Stroke::new(1.6f32, kehle), 5., 3.));
            }
            Art::Versatz => {
                p.add(Shape::dashed_line(&[a, b], Stroke::new(1.3f32, RED), 3., 3.));
            }
            Art::Knick => {
                p.line_segment([a, b], Stroke::new(1.3f32, TEAL));
            }
        }
    }
    for g in &d.gauben {
        if let Ok(r) = g.rahmen(d) {
            let c: Vec<Pos2> = r.ecken().iter().map(|&x| map(x)).collect();
            p.add(Shape::closed_line(c, Stroke::new(1.4f32, INK)));
        }
    }
    let einzuege = d.einzuege(f);
    for (a, e) in d.ablaeufe.iter().zip(&einzuege) {
        let at = map(a.ort);
        p.circle_filled(at, 5., WHITE);
        p.circle_stroke(at, 5., Stroke::new(1.6f32, kehle));
        p.circle_filled(at, 1.8, kehle);
        // Heller Grund, damit keine Kante durch den Namen läuft.
        let (r, g) = ablaufschild(p, at, &a.name, e.grund);
        p.rect_filled(r, 2, WHITE.gamma_multiply(0.9));
        p.galley(r.min + vec2(3., 1.), g, kehle);
    }
}
/// Schild eines Ablaufs mit Name und Einzugsfläche rechts über dem Symbol.
fn ablaufschild(p: &Painter, at: Pos2, name: &str, grund: f64) -> (Rect, std::sync::Arc<eframe::egui::Galley>) {
    let text = format!("{name} · {}", format!("{grund:.1} m²").replace('.', ","));
    let g = p.layout_no_wrap(text, FontId::proportional(11.), Color32::from_rgb(52, 104, 168));
    let r = Align2::LEFT_BOTTOM.anchor_size(at + vec2(8., -8.), g.size());
    (r.expand2(vec2(3., 1.)), g)
}
