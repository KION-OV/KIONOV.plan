//! Anbindung des Achsenwerkzeugs an Zeichenfläche, Infoleiste und
//! Rechtsklickmenü. Jede Änderung geht als [`Auftrag`] über die gemeinsame
//! Fachoperation.
use super::ansicht::{malen, mass, zeichnung, Zeichen, BILDSCHIRM};
use super::bindung::{orte, Glied};
use super::folgen::{ziele, Folgen};
use super::werkzeug::{fang, treffer, Modus, Zug};
use super::*;
use crate::app::{Plan, Tool, INK, RED, SUB, TEAL, WHITE};
use crate::kern::Kind;
use eframe::egui::*;

fn vec(p: Pt) -> Vec2 {
    vec2(p.x as f32, p.y as f32)
}

impl Plan {
    /// Das Achsenwerkzeug ist gewählt. Intern nutzt es wie das
    /// Stützenwerkzeug das Verschiebewerkzeug.
    pub(crate) fn achsen_aktiv(&self) -> bool {
        self.achsen.aktiv && self.tool == Tool::Pan
    }

    /// Palette „Achsen“ oder Taste I.
    pub(crate) fn achsen_starten(&mut self) {
        self.tool(Tool::Pan);
        let leer = self.book.achsen.raster.is_empty();
        self.achsen.aktiv = true;
        self.achsen.verborgen = false;
        self.achsen.modus = if leer { Modus::Raster } else { Modus::Verschieben };
        self.note(format!("Achsen · {}", self.achsen.modus.hinweis()), false);
    }

    /// Nach Strg+Z und Strg+Y bleibt das Achsenwerkzeug in der Hand, damit
    /// die nächste Achse ohne Umweg folgt.
    pub(crate) fn achsen_fortsetzen(&mut self) {
        self.tool = Tool::Pan;
        self.achsen.aktiv = true;
    }

    /// I bei aktivem Werkzeug: nächste Art.
    pub(crate) fn achsen_modus_weiter(&mut self) {
        let i = Modus::ALLE.iter().position(|m| *m == self.achsen.modus).unwrap_or(0);
        self.achsen_modus(Modus::ALLE[(i + 1) % Modus::ALLE.len()]);
    }
    pub(super) fn achsen_modus(&mut self, m: Modus) {
        self.achsen.abbrechen();
        self.achsen.modus = if self.book.achsen.raster.is_empty() { Modus::Raster } else { m };
        self.note(format!("{} · {} · I wechselt", self.achsen.modus.titel(), self.achsen.modus.hinweis()), false);
    }

    /// Führt einen Auftrag aus und meldet Fehler in der Statuszeile.
    pub(crate) fn achsen_auftrag(&mut self, a: Auftrag) -> bool {
        match a.ausfuehren(self) {
            Ok(_) => true,
            Err(e) => {
                self.note(e, true);
                false
            }
        }
    }

    /// Raster, das neue Achsen erhält: das der gewählten Achse, sonst das
    /// zuletzt benutzte, sonst das erste.
    pub(super) fn achsen_raster(&self) -> Option<&Raster> {
        let v = &self.book.achsen.raster;
        v.iter().find(|r| r.id == self.achsen.raster).or(v.first())
    }

    /// Fang auf Achskreuze und Achsen für alle Zeichenwerkzeuge.
    pub(crate) fn achsen_fang(&self, roh: Pt, q: (Pt, &'static str), tol: f64) -> (Pt, &'static str) {
        if self.achsen.verborgen || (self.achsen_aktiv() && self.achsen.modus != Modus::Raster) {
            return q;
        }
        fang(&self.book.achsen, roh, q, tol)
    }

    /// Eckpunkte des Rasters, damit „Alles zeigen“ auch die Blasen erfasst.
    pub(crate) fn achsen_umfang(&self) -> Vec<Pt> {
        if self.achsen.verborgen {
            return Vec::new();
        }
        self.book.achsen.alle().flat_map(|(_, _, _, l)| [l.a, l.b]).collect()
    }

    /// Umriss der Wände im Bild. Die Blasen stehen davor.
    fn achsen_rahmen(&self, o: Pos2, scale: f32) -> Option<Rect> {
        let mut r = Rect::NOTHING;
        for w in self.doc.items.iter().filter(|w| w.kind == Kind::Wall) {
            for p in [w.a, w.b] {
                r.extend_with(o + vec(p) * scale);
            }
        }
        r.is_finite().then_some(r)
    }
    fn achsen_bild(&self, a: &Achsraster, o: Pos2, scale: f32) -> Vec<Zeichen> {
        zeichnung(a, BILDSCHIRM, self.achsen_rahmen(o, scale), |p| o + vec(p) * scale)
    }

    /// Ein Zug, der auf einer Achse beginnt, verschiebt die Achse und nicht
    /// das Blatt.
    pub(crate) fn achsen_haelt(&self, ui: &Ui) -> bool {
        if !self.achsen_aktiv() || self.achsen.modus != Modus::Verschieben {
            return false;
        }
        if self.achsen.zug.is_some() {
            return true;
        }
        let o = self.area.center() - vec(self.center) * self.scale;
        let beginn = ui.input(|i| i.pointer.press_origin());
        beginn.is_some_and(|p| treffer(&self.achsen_bild(&self.book.achsen, o, self.scale), p).is_some())
    }

    /// Klicks, Züge und Tasten auf der Zeichenfläche. Liefert `true`, wenn
    /// das Achsenwerkzeug die Eingabe übernommen hat.
    pub(crate) fn achsen_eingabe(&mut self, ui: &Ui, resp: &Response, raw: Pt, q: Pt, o: Pos2) -> bool {
        if !self.achsen_aktiv() {
            if self.achsen.aktiv {
                self.achsen.beenden();
            }
            return false;
        }
        if self.book.achsen.raster.is_empty() {
            self.achsen.modus = Modus::Raster;
        }
        let da = |p: &Self, id: u32| p.book.achsen.alle().any(|x| x.2.id == id);
        if self.achsen.gewaehlt.is_some_and(|id| !da(self, id)) {
            self.achsen.abbrechen();
        }
        if self.achsen.modus == Modus::Verschieben {
            self.achsen_ziehen(ui, resp, raw, o);
        }
        if !ui.ctx().wants_keyboard_input() {
            let (texte, enter, zurueck, weg) = ui.input(|i| {
                let t: Vec<String> = i
                    .events
                    .iter()
                    .filter_map(|e| match e {
                        Event::Text(s) if !i.modifiers.command => Some(s.clone()),
                        Event::Paste(s) => Some(s.trim().to_owned()),
                        _ => None,
                    })
                    .collect();
                (t, i.key_pressed(Key::Enter), i.key_pressed(Key::Backspace), i.key_pressed(Key::Delete))
            });
            for t in texte {
                self.achsen.tippen(&t);
            }
            if zurueck {
                self.achsen.eingabe.pop();
            }
            if enter && !self.achsen.eingabe.trim().is_empty() {
                self.achsen_abschluss(q);
            }
            if weg {
                if let Some(name) = self.achsen_name(self.achsen.gewaehlt) {
                    self.achsen_auftrag(Auftrag::AchseEntfernen { achse: name });
                }
            }
        }
        if resp.clicked() {
            if self.achsen.modus == Modus::Verschieben {
                let z = self.achsen_bild(&self.book.achsen, o, self.scale);
                self.achsen.gewaehlt = resp.interact_pointer_pos().and_then(|p| treffer(&z, p));
                self.achsen.eingabe.clear();
                let raster = self.book.achsen.alle().find(|x| Some(x.2.id) == self.achsen.gewaehlt).map(|x| x.0.id);
                self.achsen.raster = raster.unwrap_or(self.achsen.raster);
            } else {
                self.achsen_abschluss(q);
            }
        }
        if resp.secondary_clicked() && !self.achsen.abbrechen() {
            self.tool(Tool::Select);
        }
        true
    }

    fn achsen_name(&self, id: Option<u32>) -> Option<String> {
        self.book.achsen.alle().find(|x| Some(x.2.id) == id).map(|x| x.2.name.clone())
    }

    fn achsen_ziehen(&mut self, ui: &Ui, resp: &Response, raw: Pt, o: Pos2) {
        if resp.drag_started_by(PointerButton::Primary) {
            let beginn = ui.input(|i| i.pointer.press_origin());
            let z = self.achsen_bild(&self.book.achsen, o, self.scale);
            if let Some((p, id)) = beginn.and_then(|p| Some((p, treffer(&z, p)?))) {
                let start = (p - o) / self.scale;
                let start = Pt::new(start.x as f64, start.y as f64);
                let gefunden = self.book.achsen.alle().find(|x| x.2.id == id).map(|(r, _, _, l)| (r.id, l.abstand(start)));
                if let Some((raster, griff)) = gefunden {
                    self.achsen.zug = Some(Zug { achse: id, griff, um: 0. });
                    self.achsen.gewaehlt = Some(id);
                    self.achsen.raster = raster;
                    self.achsen.eingabe.clear();
                }
            }
        }
        let Some(mut zug) = self.achsen.zug.clone() else { return };
        let frei = !self.snap || ui.input(|i| i.modifiers.alt);
        if let Some(l) = self.book.achsen.linien().get(&zug.achse) {
            let um = l.abstand(raw) - zug.griff;
            let schritt = if frei { 0.001 } else { self.grid.max(0.001) };
            zug.um = (um / schritt).round() * schritt;
        }
        self.achsen.zug = Some(zug);
        if resp.drag_stopped_by(PointerButton::Primary) {
            self.achsen_verschieben();
        }
    }

    /// Verschiebt die gewählte Achse um das getippte oder gezogene Maß.
    fn achsen_verschieben(&mut self) {
        let um = match self.achsen.getippt() {
            Ok(v) => v.or(self.achsen.zug.as_ref().map(|z| z.um)),
            Err(e) => return self.note(e, true),
        };
        let name = self.achsen_name(self.achsen.gewaehlt);
        self.achsen.zug = None;
        self.achsen.eingabe.clear();
        match (name, um) {
            (Some(achse), Some(um)) if um.abs() >= 5e-4 => {
                self.achsen_auftrag(Auftrag::Verschieben { achse, um, folgende: self.achsen.folgende });
            }
            (None, _) => self.note("Zuerst eine Achse anklicken, dann das Maß tippen.", false),
            _ => {}
        }
    }

    /// Klick oder Enter mit dem Punkt `q` in der Zeichenebene.
    fn achsen_abschluss(&mut self, q: Pt) {
        match self.achsen.modus {
            Modus::Verschieben => self.achsen_verschieben(),
            Modus::Einfuegen(_) => match self.achsen_neue(q) {
                Ok(a) => {
                    self.achsen.eingabe.clear();
                    self.achsen_auftrag(a);
                }
                Err(e) => self.note(e, true),
            },
            Modus::Raster => match self.achsen_ecke(q).and_then(|p| self.achsen.anlegen(p)) {
                Ok(a) => {
                    if self.achsen_auftrag(a) {
                        self.achsen.eingabe.clear();
                        self.achsen.raster = self.book.achsen.raster.last().map_or(0, |r| r.id);
                        self.achsen.modus = Modus::Verschieben;
                        self.fit = true;
                    }
                }
                Err(e) => self.note(e, true),
            },
        }
    }
    fn achsen_ecke(&self, q: Pt) -> R<Pt> {
        if self.achsen.eingabe.trim().is_empty() {
            Ok(q)
        } else {
            crate::flaeche::measure(&self.achsen.eingabe, None, q)
        }
    }
    /// Auftrag für eine neue Achse unter dem Zeiger. Ein getipptes Maß zählt
    /// ab der Achse davor, vor der ersten Achse rückwärts.
    fn achsen_neue(&self, q: Pt) -> R<Auftrag> {
        let Modus::Einfuegen(schar) = self.achsen.modus else {
            return Err("Keine Achse zum Einfügen gewählt.".into());
        };
        let r = self.achsen_raster().ok_or("Zuerst ein Raster setzen.")?;
        let p = r.lokal(q);
        let zeiger = if schar == Schar::Zahlen { p.x } else { p.y };
        let lage = match self.achsen.getippt()? {
            None => (zeiger * 1000.).round() / 1000.,
            Some(d) => {
                let davor = r.schar(schar).iter().rev().find(|x| x.lage < zeiger);
                davor.map_or_else(|| r.spanne(schar).0 - d.abs(), |x| x.lage + d)
            }
        };
        Ok(Auftrag::Achse { raster: r.id, schar, lage, zwischen: None, name: None })
    }

    /// Achsen im Grundriss, dazu die Vorschau des laufenden Schritts mit den
    /// Bauteilen, die mitrücken.
    pub(crate) fn achsen_zeichnen(&self, p: &Painter, r: Rect, o: Pos2, scale: f32, zeiger: Option<Pt>) {
        let aktiv = self.achsen_aktiv();
        if self.achsen.verborgen && !aktiv {
            return;
        }
        let a = &self.book.achsen;
        malen(p, &self.achsen_bild(a, o, scale), self.achsen.gewaehlt.filter(|_| aktiv), !aktiv);
        if !aktiv {
            return;
        }
        // Fundamente liegen unter dem Grundriss. Beim Arbeiten an Achsen
        // zeigt ein gestrichelter Umriss, wo sie stehen.
        for (_, u) in super::bindung::fundamente(&self.book, self.book.index()) {
            let mut u: Vec<Pos2> = u.iter().map(|q| o + vec(*q) * scale).collect();
            u.push(u[0]);
            p.extend(Shape::dashed_line(&u, Stroke::new(1.2f32, SUB), 6., 4.));
        }
        // Ohne Zeiger steht die Angabe an der gewählten Achse.
        let gewaehlt = || a.alle().find(|x| Some(x.2.id) == self.achsen.gewaehlt).map(|x| (x.3.a + x.3.b) * 0.5);
        let am_zeiger = zeiger.or_else(gewaehlt).map(|z| o + vec(z) * scale);
        let schild = |t: &str, ok: bool| {
            if let Some(at) = am_zeiger {
                crate::flaeche::tag(p, r, at + vec2(14., 16.), t, if ok { TEAL } else { RED });
            }
        };
        let auftrag = match self.achsen.modus {
            Modus::Raster => zeiger.map(|z| self.achsen_ecke(z).and_then(|z| self.achsen.anlegen(z))),
            Modus::Einfuegen(_) => zeiger.map(|z| self.achsen_neue(z)),
            Modus::Verschieben => {
                let um = match self.achsen.getippt() {
                    Ok(v) => v.or(self.achsen.zug.as_ref().map(|z| z.um)),
                    Err(e) => return schild(&e, false),
                };
                let name = self.achsen_name(self.achsen.gewaehlt);
                let folgende = self.achsen.folgende;
                name.zip(um).filter(|x| x.1.abs() >= 5e-4).map(|(achse, um)| Ok(Auftrag::Verschieben { achse, um, folgende }))
            }
        };
        let auftrag = match auftrag {
            None => return,
            Some(Err(e)) => return schild(&e, false),
            Some(Ok(a)) => a,
        };
        // Das neue Raster zeigt sich ohne die Suche nach Bauteilen.
        let auftrag = match auftrag {
            Auftrag::Anlegen { ursprung, drehung, felder_zahlen, felder_buchstaben, .. } => {
                Auftrag::Anlegen { ursprung, drehung, felder_zahlen, felder_buchstaben, binden: false }
            }
            a => a,
        };
        let mut neu = a.clone();
        let text = match auftrag.achsen(&mut neu, &self.doc, &self.book) {
            Ok(t) => t,
            Err(e) => return schild(&e, false),
        };
        let vorher = a.linien();
        let geaendert: Vec<u32> =
            neu.linien().into_iter().filter(|(id, l)| vorher.get(id).is_none_or(|v| v.n != l.n || v.c != l.c)).map(|x| x.0).collect();
        let vorschau: Vec<Zeichen> = self
            .achsen_bild(&neu, o, scale)
            .into_iter()
            .filter(|z| match z {
                Zeichen::Linie { achse, .. } | Zeichen::Blase { achse, .. } => geaendert.contains(achse),
                Zeichen::Mass { .. } => false,
            })
            .collect();
        malen(p, &vorschau, geaendert.first().copied(), false);
        let enter = if self.achsen.eingabe.is_empty() { "" } else { " · Enter" };
        if !matches!(auftrag, Auftrag::Verschieben { .. }) {
            return schild(&format!("{text}{enter}"), true);
        }
        let orte = orte(&self.doc, &self.book);
        let ziele = ziele(a, &neu, &orte);
        let ebene = self.book.index();
        let stift = Stroke::new(2f32, TEAL);
        for (_, q) in ziele.iter().filter(|(g, _)| orte.get(*g).is_some_and(|x| x.ebene == ebene)) {
            let q: Vec<Pos2> = q.iter().map(|x| o + vec(*x) * scale).collect();
            match q[..] {
                [a, b] => {
                    p.line_segment([a, b], stift);
                }
                [c] => {
                    p.rect_stroke(Rect::from_center_size(c, Vec2::splat((0.3 * scale).max(7.))), 0, stift, StrokeKind::Middle);
                }
                _ => {}
            }
        }
        let folgen = Folgen::zaehlen(&ziele, &orte);
        schild(&format!("{text} · {}{enter}", folgen.text()), true);
    }

    /// Achsblasen und Achsmaße über dem 3D-Bild.
    pub(crate) fn achsen_raum(&self, p: &Painter, bild: impl Fn(Pt, f64) -> Option<Pos2>) {
        if self.achsen.verborgen || self.book.achsen.raster.is_empty() {
            return;
        }
        let einzeln = (self.view.single && self.book.house.is_some()).then(|| self.book.index());
        let gap = self.bau.gap.max(0.) as f64;
        if bild(Pt::default(), 0.).is_some() {
            super::ansicht::blasen_3d(p, &self.book, gap, einzeln, |q, z| bild(q, z).unwrap_or_default());
        }
    }

    /// Angaben des Werkzeugs in der oberen Leiste.
    pub(crate) fn achsen_leiste(&mut self, ui: &mut Ui) {
        let leer = self.book.achsen.raster.is_empty();
        for m in Modus::ALLE {
            let an = self.achsen.modus == m;
            let frei = !leer || m == Modus::Raster;
            let k = ui.add_enabled(frei, SelectableLabel::new(an, m.titel()));
            if k.on_hover_text(m.hinweis()).on_disabled_hover_text("Zuerst ein Raster setzen.").clicked() {
                self.achsen_modus(m);
            }
        }
        if self.achsen.modus == Modus::Verschieben {
            ui.separator();
            ui.checkbox(&mut self.achsen.folgende, "Folgende Achsen mitnehmen")
                .on_hover_text("Alle Achsen dahinter rücken um dasselbe Maß. Nur das Feld davor wird breiter oder schmaler.");
            if let Some(f) = self.achsen_name(self.achsen.gewaehlt) {
                ui.separator();
                ui.label(crate::app::bold(format!("Achse {f}"), 13.).color(TEAL));
                ui.label(crate::app::txt("Maß tippen und Enter drücken"));
            }
        }
    }

    /// Einträge im Rechtsklickmenü eines Bauteils.
    /// Freies Fundament unter dem Zeiger. Im Grundriss ist es verdeckt, darum
    /// ergänzt es das Menü des Bauteils darüber.
    pub(crate) fn kontext_achsen_fundament(&mut self, ui: &mut Ui, m: crate::kontext::Menue) {
        if m.modell || self.book.achsen.raster.is_empty() {
            return;
        }
        if let Some(g) = super::bindung::fundament_bei(&self.book, self.book.index(), m.punkt) {
            ui.separator();
            ui.label(crate::app::bold(g.titel(&self.book), 12.5).color(SUB));
            self.kontext_achsen(ui, g);
        }
    }
    pub(crate) fn kontext_achsen(&mut self, ui: &mut Ui, g: Glied) {
        use crate::kontext::punkt;
        let a = &self.book.achsen;
        if a.raster.is_empty() {
            return;
        }
        ui.separator();
        match a.bindungen.get(&g).map(|b| b.text(a)) {
            Some(t) => {
                ui.label(crate::app::bold(format!("Achsen {t}"), 12.).color(SUB));
                if punkt(ui, "Von den Achsen lösen", "") {
                    self.achsen_auftrag(Auftrag::Loesen { bauteile: vec![g] });
                }
            }
            None => {
                if punkt(ui, "An die nächsten Achsen binden", "") {
                    self.achsen_auftrag(Auftrag::Binden { bauteile: vec![g], bis: super::bindung::HALTEWEITE });
                }
            }
        }
    }
}

/// Kurzer Text zu einem Raster, etwa „5 × 4 Achsen · 22,50 × 15,00 m“.
pub(super) fn groesse(r: &Raster) -> String {
    let w = |s| {
        let (lo, hi) = r.spanne(s);
        mass(hi - lo)
    };
    let n = |s| r.schar(s).len();
    let (z, b) = (Schar::Zahlen, Schar::Buchstaben);
    format!("{} × {} Achsen · {} × {} m", n(z), n(b), w(z), w(b))
}

/// Knopf im Stil der übrigen Fachfenster.
pub(super) fn knopf(text: &str, haupt: bool) -> Button<'static> {
    let (schrift, grund) = if haupt { (WHITE, crate::app::HAUPT) } else { (INK, crate::app::PAPER) };
    Button::new(crate::app::bold(text, 13.).color(schrift)).fill(grund).min_size(vec2(0., 30.)).corner_radius(8)
}
