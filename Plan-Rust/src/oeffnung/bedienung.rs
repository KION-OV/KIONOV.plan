//! Anbindung an Zeichenfläche, Infoleiste, Rechtsklickmenü und
//! Eigenschaften. Jede Änderung an einer bestehenden Öffnung geht als
//! [`Auftrag`] über die gemeinsame Fachoperation. Beim Setzen mit den
//! Werkzeugen T und F entsteht die Ausstattung im selben Schritt wie die
//! Öffnung.
use super::{
    anschlag, ansicht, aussenseite, bauarten, pruefe, reihe::Reihe, vorlage, Auftrag, Bezug, Fluegel, Fluegelart, Kastenlage,
    Richtung, Seite, Verschattung, Verschattungsart, R,
};
use crate::app::{bold, find, txt, Plan, Tool, EDGE, RED, TEAL, WHITE};
use crate::detail::Book;
use crate::kern::{Doc, Item, Kind, Op, Pt};
use eframe::egui::*;

const EINFACH: &str = "Einfach, ohne Ausstattung";

fn gesperrt(c: &Context, p: &Plan) -> bool {
    p.types.wahl.offen()
        || p.proposal.is_some()
        || p.types.open
        || p.perspective
        || p.section.open
        || p.ng.open
        || p.st.open
        || p.out.open
        || p.tech.open
        || p.masse.offen.is_some()
        || c.wants_keyboard_input()
        || c.memory(|m| m.top_modal_layer().is_some())
}

/// Je Bild vor der Typwahl und den Kurzbefehlen. Bei aktivem Tür- oder
/// Fensterwerkzeug spiegelt die Leertaste den Anschlag, Umschalt+Leertaste
/// wechselt die Öffnungsseite. Ein „x“ nach der Breite beginnt die Höhe am
/// Zeiger, etwa `1,2x1,4`.
pub(crate) fn tasten(c: &Context, p: &mut Plan) {
    let Tool::Draw(kind @ (Kind::Door | Kind::Window)) = p.tool else {
        p.oeffnung.hoehe_text = None;
        return;
    };
    // Ein gewählter Bauteiltyp (UX-04) bringt Höhe und Brüstung mit.
    let typ = p.zeichenvorgabe(kind).typ;
    let ix = (kind == Kind::Window) as usize;
    if p.oeffnung.typ[ix] != typ {
        p.oeffnung.typ[ix] = typ;
        if typ.is_some() {
            *p.oeffnung.hoehe_mut(kind) = None;
            if kind == Kind::Window {
                p.oeffnung.bruestung = None;
            }
        }
    }
    if gesperrt(c, p) {
        return;
    }
    let frei = !p.eingabe_aktiv();
    let w = &mut p.oeffnung;
    let mut fehler = false;
    c.input_mut(|i| {
        let befehl = i.modifiers.command;
        for e in std::mem::take(&mut i.events) {
            match e {
                Event::Text(s) if !befehl => {
                    let mut rest = String::new();
                    for ch in s.chars() {
                        match &mut w.hoehe_text {
                            Some(h) if "0123456789.,cmCM ".contains(ch) && h.len() < 24 => h.push(ch),
                            None if matches!(ch, 'x' | 'X' | '*' | '×') => w.hoehe_text = Some(String::new()),
                            _ => rest.push(ch),
                        }
                    }
                    if !rest.is_empty() {
                        i.events.push(Event::Text(rest));
                    }
                }
                e => i.events.push(e),
            }
        }
        if w.hoehe_text.is_some() {
            if i.consume_key(Modifiers::NONE, Key::Backspace) && w.hoehe_text.as_mut().is_some_and(|h| h.pop().is_none()) {
                w.hoehe_text = None;
            }
            if i.consume_key(Modifiers::NONE, Key::Escape) {
                w.hoehe_text = None;
            }
            if i.key_pressed(Key::Enter) && w.hoehe_text.as_deref().is_some_and(|h| !h.trim().is_empty()) {
                if w.hoehe_fehler() {
                    fehler = true;
                    i.consume_key(Modifiers::NONE, Key::Enter);
                } else {
                    w.hoehe_merken(kind);
                    if frei {
                        // Nur die Höhe getippt: Enter übernimmt sie und setzt nichts.
                        i.consume_key(Modifiers::NONE, Key::Enter);
                    }
                }
            }
        } else if frei {
            let taste = if i.consume_key(Modifiers::SHIFT, Key::Space) {
                w.gewendet = !w.gewendet;
                true
            } else if i.consume_key(Modifiers::NONE, Key::Space) {
                w.gespiegelt = !w.gespiegelt;
                true
            } else {
                false
            };
            if taste {
                i.events.retain(|e| !matches!(e, Event::Text(s) if s == " "));
            }
        }
    });
    if fehler {
        p.note("Die Höhe ist kein gültiges Maß. Beispiel 1,2x1,4.", true);
    }
}

/// Ergänzt neue Öffnungen in `d` um Höhe, Brüstung und Ausstattung des
/// Werkzeugs, bevor der Schritt übernommen wird.
pub(crate) fn ausstatten_neu(p: &mut Plan, d: &mut Doc, book: &mut Book) -> R<()> {
    let neu: Vec<u32> = d
        .items
        .iter()
        .filter(|i| i.kind.is_opening() && find(&p.doc, i.id).is_none())
        .map(|i| i.id)
        .collect();
    let mut kind = None;
    let mut geaendert = false;
    for id in &neu {
        let Some(item) = d.items.iter_mut().find(|i| i.id == *id) else { continue };
        kind = Some(item.kind);
        let vorher = (item.height, item.sill);
        if let Some(h) = p.oeffnung.hoehe(item.kind) {
            item.height = h;
        }
        if let (Kind::Window, Some(s)) = (item.kind, p.oeffnung.bruestung) {
            item.sill = s;
        }
        geaendert |= vorher != (item.height, item.sill);
    }
    if geaendert {
        crate::kern::validate(d)?;
    }
    for id in &neu {
        let Some(item) = d.items.iter().find(|i| i.id == *id) else { continue };
        let bauart = p.oeffnung.bauart(item.kind);
        if bauart.is_empty() {
            continue;
        }
        let v = vorlage(bauart).filter(|v| v.kind == item.kind).ok_or("Die gewählte Bauart passt nicht zum Werkzeug.")?;
        let wand = d
            .items
            .iter()
            .find(|w| w.id == item.host && w.kind == Kind::Wall)
            .ok_or("Die Bezugswand der Öffnung fehlt.")?;
        let mut a = v.ausstattung();
        a.aussen = aussenseite(d, wand, (item.a + item.b) * 0.5);
        if item.kind != Kind::Door {
            if p.oeffnung.gespiegelt {
                a.spiegeln();
            }
            if p.oeffnung.gewendet {
                a.richtung = Richtung::Aussen;
            }
        }
        a.verschattung = p.oeffnung.verschattung.map(Verschattung::vorgabe);
        pruefe(item, wand, &a)?;
        book.oeffnungen.0.insert(*id, a);
    }
    if let Some(k) = kind {
        p.oeffnung.hoehe_merken(k);
    }
    Ok(())
}

/// Setzen ohne Bauteiltyp. Ohne gewählte Bauart unverändert `Plan::execute`.
pub(crate) fn setzen(p: &mut Plan, ops: &[Op]) -> bool {
    let kind = ops.iter().find_map(|o| match o {
        Op::Add { item } if item.kind.is_opening() => Some(item.kind),
        _ => None,
    });
    let Some(kind) = kind else {
        return p.execute(ops);
    };
    if p.oeffnung.bauart(kind).is_empty() {
        let ok = p.execute(ops);
        if ok {
            p.oeffnung.hoehe_merken(kind);
        }
        return ok;
    }
    let ergebnis = crate::anschluss::apply(&p.doc, ops, p.linked).and_then(|d| p.checked_plan(d)).and_then(|mut d| {
        let mut book = p.book.clone();
        book.sync(&d);
        ausstatten_neu(p, &mut d, &mut book)?;
        p.commit_floor_drawing(d, book, p.book.index(), None).map(|_| ())
    });
    match ergebnis {
        Ok(()) => true,
        Err(e) => {
            p.note(e, true);
            false
        }
    }
}

/// Duplizieren aus den Eigenschaften: Zeichnung und Ausstattung in einem
/// Schritt. Ohne Ausstattung und Freiräume unverändert `Plan::execute`.
fn duplizieren(p: &mut Plan, quelle: u32, item: Item) -> bool {
    let ops = [Op::Add { item }];
    let ohne = p.book.oeffnungen.zu(quelle).is_none() && p.book.freiraeume.zu(quelle).is_none();
    if ohne || p.proposal.is_some() {
        return p.execute(&ops);
    }
    let ergebnis = crate::anschluss::apply(&p.doc, &ops, p.linked).and_then(|d| p.checked_plan(d)).and_then(|d| {
        let mut book = p.book.clone();
        book.sync(&d);
        for neu in d.items.iter().filter(|i| i.kind.is_opening() && find(&p.doc, i.id).is_none()) {
            book.oeffnungen.kopieren(quelle, neu.id);
            book.freiraeume.kopieren(quelle, neu.id); // DET-05
        }
        p.commit_floor_drawing(d, book, p.book.index(), None).map(|_| ())
    });
    match ergebnis {
        Ok(()) => true,
        Err(e) => {
            p.note(e, true);
            false
        }
    }
}

/// Maßfeld in Millimetern. Liefert den neuen Wert in Metern, sobald die
/// Eingabe abgeschlossen ist, damit ein Maß ein Schritt im Verlauf bleibt.
fn zahl(ui: &mut Ui, name: &str, wert: f64, kennung: (u32, &str)) -> Option<f64> {
    let key = Id::new(("oeffnung-zahl", kennung));
    let start = (wert * 10_000.).round() / 10.;
    let mut v = ui.data(|d| d.get_temp::<f64>(key)).unwrap_or(start);
    ui.label(txt(name));
    let r = ui.add_sized(
        [74., 24.],
        DragValue::new(&mut v).speed(1.).range(0.0..=100_000.).max_decimals(1).suffix(" mm"),
    );
    #[cfg(test)]
    ui.ctx().data_mut(|d| d.insert_temp(Id::new(("Öffnung", name.to_owned())), r.rect));
    if r.dragged() || r.has_focus() {
        ui.data_mut(|d| d.insert_temp(key, v));
        return None;
    }
    let offen = ui.data_mut(|d| d.remove_temp::<f64>(key));
    let ende = if r.lost_focus() || r.drag_stopped() { Some(v) } else { offen };
    ende.filter(|n| (n - start).abs() > 1e-6).map(|n| n / 1000.)
}

fn wahl(ui: &mut Ui, an: bool, text: &str) -> bool {
    let r = ui.selectable_label(an, text);
    #[cfg(test)]
    ui.ctx().data_mut(|d| d.insert_temp(Id::new(("Öffnung", text.to_owned())), r.rect));
    r.clicked() && !an
}

fn teilungen(kind: Kind) -> Vec<(&'static str, Vec<Fluegel>)> {
    use Fluegelart::*;
    use Seite::*;
    let f = Fluegel::neu;
    if kind == Kind::Door {
        vec![
            ("Ein Drehflügel", vec![f(Dreh, Links)]),
            ("Zwei Drehflügel", vec![f(Dreh, Links), f(Dreh, Rechts)]),
            ("Schiebeflügel", vec![f(Schiebe, Links)]),
        ]
    } else {
        vec![
            ("Ein Flügel Dreh-Kipp", vec![f(DrehKipp, Links)]),
            ("Zwei Flügel", vec![f(Dreh, Links), f(DrehKipp, Rechts)]),
            ("Drei Felder, Mitte fest", vec![f(DrehKipp, Links), f(Fest, Links), f(DrehKipp, Rechts)]),
            ("Festverglasung", vec![f(Fest, Links)]),
            ("Schiebeflügel mit Festfeld", vec![f(Hebeschiebe, Rechts), f(Fest, Links)]),
        ]
    }
}

fn untermenue(ui: &mut Ui, titel: &str, inhalt: impl FnOnce(&mut Ui)) {
    let r = ui.menu_button(RichText::new(format!("{titel}  ▸")).size(13.5), |ui| {
        ui.set_min_width(230.);
        inhalt(ui)
    });
    #[cfg(test)]
    ui.ctx().data_mut(|d| d.insert_temp(Id::new(("Kontext", titel)), r.response.rect));
    let _ = r;
}

impl Plan {
    /// Führt einen Auftrag aus und meldet Fehler in der Statuszeile.
    pub(crate) fn oeffnung_auftrag(&mut self, a: Auftrag) -> bool {
        match a.ausfuehren(self) {
            Ok(_) => true,
            Err(e) => {
                self.note(e, true);
                false
            }
        }
    }

    pub(crate) fn oeffnung_duplizieren(&mut self, quelle: u32, item: Item) -> bool {
        duplizieren(self, quelle, item)
    }

    /// Wählt die Bauart des Werkzeugs und übernimmt ihre üblichen Maße.
    pub(crate) fn bauart_waehlen(&mut self, kind: Kind, id: &str) {
        *self.oeffnung.bauart_mut(kind) = id.to_owned();
        if let Some(v) = vorlage(id) {
            if kind == Kind::Door {
                self.door = v.masse[0];
            } else {
                self.window = v.masse[0];
                self.oeffnung.bruestung = Some(v.masse[2]);
            }
            *self.oeffnung.hoehe_mut(kind) = Some(v.masse[1]);
        }
    }

    /// Infoleiste der Werkzeuge T und F: Bauart, Höhe, Brüstung, Anschlag
    /// und Verschattung der nächsten Öffnung.
    pub(crate) fn oeffnung_leiste(&mut self, ui: &mut Ui, kind: Kind) {
        let tuer = kind == Kind::Door;
        let feld = |ui: &mut Ui, name: &str, wert: &mut f64| {
            ui.label(txt(name));
            ui.add_sized(
                [66., 26.],
                DragValue::new(wert).speed(0.01).range(0.0..=1000.).fixed_decimals(3).suffix(" m"),
            )
            .changed()
        };
        let typ = self.oeffnung.typ[!tuer as usize].is_some();
        let mut h = self.oeffnung.hoehe(kind).unwrap_or(if tuer { 2.1 } else { 1.5 });
        // Mit Bauteiltyp kommt die Höhe aus dem Typ, bis sie hier überschrieben wird.
        if (!typ || self.oeffnung.hoehe(kind).is_some()) && feld(ui, "Höhe", &mut h) {
            *self.oeffnung.hoehe_mut(kind) = Some(h);
        }
        if !tuer && (!typ || self.oeffnung.bruestung.is_some()) {
            let mut s = self.oeffnung.bruestung.unwrap_or(0.9);
            if feld(ui, "Brüstung", &mut s) {
                self.oeffnung.bruestung = Some(s);
            }
        }
        ui.separator();
        let aktuell = self.oeffnung.bauart(kind).to_owned();
        let titel = vorlage(&aktuell).map_or("Einfach", |v| v.titel);
        ui.label(txt("Bauart"));
        let liste = ComboBox::from_id_salt(("oeffnung-bauart", tuer))
            .selected_text(titel)
            .width(200.)
            .show_ui(ui, |ui| {
                if wahl(ui, aktuell.is_empty(), EINFACH) {
                    self.bauart_waehlen(kind, "");
                }
                for v in bauarten(kind) {
                    if wahl(ui, aktuell == v.id, v.titel) {
                        self.bauart_waehlen(kind, v.id);
                    }
                }
            });
        #[cfg(test)]
        ui.ctx().data_mut(|d| d.insert_temp(Id::new(("Öffnung", "Bauart wählen".to_owned())), liste.response.rect));
        let _ = liste;
        ui.toggle_value(&mut self.oeffnung.gespiegelt, "Anschlag gespiegelt")
            .on_hover_text("Bandseite wechseln   Leertaste");
        ui.toggle_value(&mut self.oeffnung.gewendet, "Andere Seite")
            .on_hover_text("Zur anderen Wandseite öffnen   Umschalt+Leertaste");
        if !aktuell.is_empty() {
            ui.label(txt("Verschattung"));
            let v = self.oeffnung.verschattung;
            ComboBox::from_id_salt(("oeffnung-verschattung", tuer))
                .selected_text(v.map_or("Keine", |v| v.titel()))
                .width(110.)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.oeffnung.verschattung, None, "Keine");
                    for art in Verschattungsart::ALLE {
                        ui.selectable_value(&mut self.oeffnung.verschattung, Some(art), art.titel());
                    }
                });
        }
    }

    /// Rechtsklickmenü einer Tür oder eines Fensters: Anschlag, Bauart,
    /// Teilung und Verschattung.
    pub(crate) fn oeffnung_kontext(&mut self, ui: &mut Ui, i: &Item) {
        use crate::kontext::punkt;
        let id = i.id;
        let a = self.book.oeffnungen.zu(id).cloned();
        let mut auftrag = None;
        ui.separator();
        if punkt(ui, "Anschlag drehen", "") {
            auftrag = Some(Auftrag::Spiegeln { id });
        }
        if let (Kind::Window, Some(a)) = (i.kind, &a) {
            if punkt(ui, "Öffnungsrichtung wechseln", "") {
                auftrag = Some(Auftrag::Anschlag { id, band: None, richtung: Some(a.richtung.andere()) });
            }
        }
        untermenue(ui, "Bauart", |ui| {
            for v in bauarten(i.kind) {
                if punkt(ui, v.titel, "") {
                    auftrag = Some(Auftrag::Bauart { id, bauart: v.id.into() });
                }
            }
            if a.is_some() && punkt(ui, EINFACH, "") {
                auftrag = Some(Auftrag::Zuruecksetzen { id });
            }
        });
        untermenue(ui, "Teilung", |ui| {
            for (titel, fluegel) in teilungen(i.kind) {
                if punkt(ui, titel, "") {
                    auftrag = Some(Auftrag::Teilung { id, fluegel });
                }
            }
        });
        untermenue(ui, "Verschattung", |ui| {
            for art in Verschattungsart::ALLE {
                if punkt(ui, art.titel(), "") {
                    auftrag = Some(Auftrag::Verschattung { id, verschattung: Some(Verschattung::vorgabe(art)) });
                }
            }
            if a.as_ref().is_some_and(|a| a.verschattung.is_some()) && punkt(ui, "Keine Verschattung", "") {
                auftrag = Some(Auftrag::Verschattung { id, verschattung: None });
            }
        });
        // BIM-27: Gleiche Öffnungen bis zum Wandende oder Wandanfang.
        let mut reihe = None;
        if let Some(wand) = find(&self.doc, i.host).cloned() {
            let abstand = self.reihenabstand(i);
            untermenue(ui, "Als Reihe wiederholen", |ui| {
                for (titel, zum_anfang) in [("Bis zum Wandanfang", true), ("Bis zum Wandende", false)] {
                    let n = Reihe::platz(i, &wand, abstand, zum_anfang);
                    let text = format!("{titel} · {n}, Abstand {} m", super::komma(abstand, 2));
                    if n > 0 && punkt(ui, &text, "") {
                        reihe = Some((n, zum_anfang));
                    }
                }
                ui.label(txt("Abstand und Anzahl stehen in den Eigenschaften unter „Reihe …“."));
            });
            if let Some((n, zum_anfang)) = reihe {
                self.oeffnung_reihe(id, abstand, n, zum_anfang);
            }
        }
        if let Some(a) = auftrag {
            self.oeffnung_auftrag(a);
        }
    }

    /// BIM-27 · Wiederholt die Öffnung in ihrer Wand als einen Schritt.
    fn oeffnung_reihe(&mut self, id: u32, abstand: f64, anzahl: usize, zum_anfang: bool) {
        let r = Reihe::fortsetzen(&self.doc, id, abstand, anzahl, zum_anfang);
        if let Err(e) = r.and_then(|r| r.ausfuehren(self)) {
            self.note(e, true);
        }
    }
    /// Achsabstand der Reihe: der zuletzt eingestellte, sonst die doppelte Breite.
    fn reihenabstand(&self, item: &Item) -> f64 {
        let vorschlag = ((item.a.dist(item.b) * 2.) * 10.).round() / 10.;
        self.oeffnung.reihe_abstand.unwrap_or(vorschlag.max(0.1))
    }
    /// Eingaben „Reihe“ in den Eigenschaften, für Fenster und Türen gleich.
    fn reihe_eigenschaften(&mut self, ui: &mut Ui, item: &Item, wand: &Item) {
        ui.set_min_width(230.);
        ui.label(bold("Reihe in dieser Wand", 12.));
        let abstand = self.reihenabstand(item);
        let [anfang, ende] = [true, false].map(|z| Reihe::platz(item, wand, abstand, z));
        let mut setzen = None;
        ui.horizontal_wrapped(|ui| {
            if let Some(v) = zahl(ui, "Achsabstand", abstand, (item.id, "reihe")) {
                self.oeffnung.reihe_abstand = Some(v);
                self.oeffnung.reihe_anzahl = None;
            }
            let hoechstens = anfang.max(ende).max(1);
            let mut n = self.oeffnung.reihe_anzahl.unwrap_or(hoechstens).clamp(1, hoechstens);
            ui.label(txt("Anzahl"));
            let r = ui.add_sized([52., 24.], DragValue::new(&mut n).range(1..=hoechstens));
            if r.changed() {
                self.oeffnung.reihe_anzahl = Some(n);
            }
            for (titel, platz, zum_anfang) in [("Zum Wandanfang", anfang, true), ("Zum Wandende", ende, false)] {
                let k = ui
                    .add_enabled(platz > 0, Button::new(titel))
                    .on_hover_text("Setzt gleiche Öffnungen mit diesem Achsabstand. Strg+Z nimmt sie gemeinsam zurück.")
                    .on_disabled_hover_text("Bis dorthin ist mit diesem Achsabstand kein Platz");
                #[cfg(test)]
                ui.ctx().data_mut(|d| d.insert_temp(Id::new(("Öffnung", titel.to_owned())), k.rect));
                if k.clicked() {
                    setzen = Some((n.min(platz), zum_anfang));
                }
            }
        });
        if let Some((n, zum_anfang)) = setzen {
            ui.close_menu();
            self.oeffnung_reihe(item.id, abstand, n, zum_anfang);
        }
    }

    /// Eigenschaften rechts für die gewählte Tür oder das gewählte Fenster.
    pub(crate) fn oeffnung_eigenschaften(&mut self, ui: &mut Ui, id: u32) {
        let Some(item) = find(&self.doc, id).cloned() else { return };
        let Some(wand) = find(&self.doc, item.host).cloned() else { return };
        let a = self.book.oeffnungen.zu(id).cloned();
        let mut auftraege: Vec<Auftrag> = Vec::new();
        ui.add_space(4.);
        ui.separator();
        ui.label(bold("Öffnung und Verschattung", 13.));
        let titel = a.as_ref().map_or(EINFACH.to_owned(), |a| {
            vorlage(&a.vorlage).map_or_else(|| a.vorlage.clone(), |v| v.titel.to_owned())
        });
        ui.horizontal(|ui| {
            let schmal = ui.available_width() < 292.;
            let kurz = if schmal && titel.chars().count() > 15 {
                format!("{}…", titel.chars().take(14).collect::<String>())
            } else {
                titel.clone()
            };
            ComboBox::from_id_salt(("oeffnung-eigenschaft-bauart", id))
                .selected_text(kurz)
                .width((ui.available_width() - 82.).max(90.))
                .truncate()
                .show_ui(ui, |ui| {
                    if ui.selectable_label(a.is_none(), EINFACH).clicked() && a.is_some() {
                        auftraege.push(Auftrag::Zuruecksetzen { id });
                    }
                    for v in bauarten(item.kind) {
                        let an = a.as_ref().is_some_and(|a| a.vorlage == v.id);
                        if ui.selectable_label(an, v.titel).clicked() && !an {
                            auftraege.push(Auftrag::Bauart { id, bauart: v.id.into() });
                        }
                    }
                }).response.on_hover_text(titel);
            // BIM-27: Das Menü hält die Eigenschaften so hoch wie bisher.
            let r = ui.menu_button("Reihe …", |ui| self.reihe_eigenschaften(ui, &item, &wand)).response;
            #[cfg(test)]
            ui.ctx().data_mut(|d| d.insert_temp(Id::new(("Öffnung", "Reihe …".to_owned())), r.rect));
            r.on_hover_text("Gleiche Öffnungen mit festem Achsabstand in dieser Wand setzen");
        });
        let Some(a) = a else {
            ui.label(txt("Eine Bauart ergänzt Anschlag, Teilung, Rahmen und Verschattung."));
            for auftrag in auftraege {
                self.oeffnung_auftrag(auftrag);
            }
            return;
        };
        let m = super::wandform::masse_an(&self.book, &item, &wand, &a);
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 156.), Sense::hover());
        ui.painter().rect(r, 6, WHITE, Stroke::new(1f32, EDGE), StrokeKind::Inside);
        ansicht::ansicht(&ui.painter_at(r), r, &item, &wand, &a);

        let (band, richtung) = anschlag(&item, &wand, &a);
        ui.horizontal_wrapped(|ui| {
            ui.label(txt("Anschlag"));
            for s in [Seite::Links, Seite::Rechts] {
                if wahl(ui, band == s, &format!("Band {}", s.titel())) {
                    auftraege.push(Auftrag::Anschlag { id, band: Some(s), richtung: None });
                }
            }
            for s in [Richtung::Innen, Richtung::Aussen] {
                if wahl(ui, richtung == s, s.titel()) {
                    auftraege.push(Auftrag::Anschlag { id, band: None, richtung: Some(s) });
                }
            }
            if ui
                .small_button("Außenseite tauschen")
                .on_hover_text("Legt fest, welche Wandseite an dieser Öffnung außen ist")
                .clicked()
            {
                auftraege.push(Auftrag::Aussenseite { id, seite: a.aussen.andere() });
            }
        });

        ui.add_space(2.);
        ui.horizontal_wrapped(|ui| {
            ui.label(txt("Maß bezogen auf"));
            for b in Bezug::ALLE {
                if wahl(ui, self.oeffnung.bezug == b, b.titel()) {
                    self.oeffnung.bezug = b;
                }
            }
        });
        let bezug = self.oeffnung.bezug;
        let werte = match bezug {
            Bezug::Rohbau => m.rohbau,
            Bezug::Stock => m.stock,
            Bezug::Licht => m.licht,
        };
        ui.horizontal_wrapped(|ui| {
            if let Some(b) = zahl(ui, "Breite", werte[0], (id, "breite")) {
                auftraege.push(Auftrag::Masse { id, bezug, breite: Some(b), hoehe: None, bruestung: None });
            }
            if let Some(h) = zahl(ui, "Höhe", werte[1], (id, "hoehe")) {
                auftraege.push(Auftrag::Masse { id, bezug, breite: None, hoehe: Some(h), bruestung: None });
            }
        });
        let paar = |v: [f64; 2]| format!("{} × {} mm", super::mm(v[0]), super::mm(v[1]));
        Grid::new(("oeffnung-masse", id)).num_columns(2).spacing([10., 2.]).show(ui, |ui| {
            for (name, wert) in [
                ("Rohbauöffnung", paar(m.rohbau)),
                ("Stock, Bestellmaß", paar(m.stock)),
                ("Lichtes Maß", paar(m.licht)),
                ("Brüstung · UK Sturz", format!("{} · {} mm", super::mm(m.bruestung), super::mm(m.sturz))),
            ] {
                ui.label(txt(name));
                ui.label(RichText::new(wert).size(12.));
                ui.end_row();
            }
        });

        ui.add_space(4.);
        ui.label(bold("Teilung von innen gesehen", 12.));
        let arten: &[Fluegelart] = if crate::tuer::tor(&a).is_some() {
            &Fluegelart::TOR // BIM-39
        } else if item.kind == Kind::Door {
            &Fluegelart::TUER
        } else {
            &Fluegelart::ALLE
        };
        let mut teilung = a.fluegel.clone();
        let mut neu = false;
        let mut weg = None;
        for (n, f) in teilung.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                ui.label(txt(format!("{}", n + 1)));
                ComboBox::from_id_salt(("oeffnung-fluegel", id, n)).selected_text(f.art.titel()).width(96.).show_ui(
                    ui,
                    |ui| {
                        for art in arten {
                            neu |= ui.selectable_value(&mut f.art, *art, art.titel()).changed();
                        }
                    },
                );
                if !matches!(f.art, Fluegelart::Fest | Fluegelart::Kipp)
                    && !f.art.tor()
                    && ui.small_button(f.band.titel()).on_hover_text("Bandseite, bei Schiebeflügeln die Schieberichtung").clicked()
                {
                    f.band = f.band.andere();
                    neu = true;
                }
                if a.fluegel.len() > 1 && ui.small_button("−").on_hover_text("Feld entfernen").clicked() {
                    weg = Some(n);
                }
            });
        }
        if let Some(n) = weg {
            teilung.remove(n);
            neu = true;
        }
        if teilung.len() < 6 && crate::tuer::tor(&a).is_none() && ui.small_button("+ Feld").clicked() {
            let art = if item.kind == Kind::Door { Fluegelart::Dreh } else { Fluegelart::Fest };
            teilung.push(Fluegel::neu(art, Seite::Rechts));
            neu = true;
        }
        if neu {
            auftraege.push(Auftrag::Teilung { id, fluegel: teilung });
        }

        ui.add_space(4.);
        ui.label(bold("Rahmen", 12.));
        let mut rahmen = a.rahmen;
        let mut rahmen_neu = false;
        ui.horizontal_wrapped(|ui| {
            for (name, wert, k) in [
                ("Ansicht", &mut rahmen.ansicht, "ansicht"),
                ("Tiefe", &mut rahmen.tiefe, "tiefe"),
                ("Fuge", &mut rahmen.fuge, "fuge"),
                ("Fuge unten", &mut rahmen.fuge_unten, "fuge_unten"),
                ("Pfosten", &mut rahmen.pfosten, "pfosten"),
            ] {
                if let Some(v) = zahl(ui, name, *wert, (id, k)) {
                    *wert = v;
                    rahmen_neu = true;
                }
            }
        });
        if rahmen_neu {
            auftraege.push(Auftrag::Rahmen { id, rahmen });
        }

        self.tuer_eigenschaften(ui, &item, &a, &mut auftraege); // BIM-39
        ui.add_space(4.);
        ui.label(bold("Verschattung", 12.));
        let art = a.verschattung.map(|v| v.art);
        ui.horizontal_wrapped(|ui| {
            if wahl(ui, art.is_none(), "Keine") {
                auftraege.push(Auftrag::Verschattung { id, verschattung: None });
            }
            for v in Verschattungsart::ALLE {
                if wahl(ui, art == Some(v), v.titel()) {
                    auftraege.push(Auftrag::Verschattung { id, verschattung: Some(Verschattung::vorgabe(v)) });
                }
            }
        });
        if let Some(mut v) = a.verschattung {
            let mut v_neu = false;
            if let Some(k) = &mut v.kasten {
                ui.horizontal_wrapped(|ui| {
                    for lage in Kastenlage::ALLE {
                        if wahl(ui, k.lage == lage, lage.titel()) {
                            k.lage = lage;
                            v_neu = true;
                        }
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    for (name, wert, schluessel) in [
                        ("Kastenhöhe", &mut k.hoehe, "kasten_h"),
                        ("Kastentiefe", &mut k.tiefe, "kasten_t"),
                        ("Führung", &mut v.fuehrung, "fuehrung"),
                    ] {
                        if let Some(n) = zahl(ui, name, *wert, (id, schluessel)) {
                            *wert = n;
                            v_neu = true;
                        }
                    }
                });
            }
            if v_neu {
                auftraege.push(Auftrag::Verschattung { id, verschattung: Some(v) });
            }
            if let Some(k) = m.kasten {
                ui.label(txt(format!(
                    "Kasten {} × {} × {} mm",
                    super::mm(k[0]),
                    super::mm(k[1]),
                    super::mm(k[2])
                )));
            }
            if let Some(b) = m.behang {
                ui.label(txt(format!("Behang {}", paar(b))));
            }
            if let Some((n, l)) = m.laden {
                ui.label(txt(format!("{n} Läden je {}", paar(l))));
            }
        }
        for auftrag in auftraege {
            self.oeffnung_auftrag(auftrag);
        }
    }

    /// Symbole der ausgestatteten Öffnungen des aktiven Geschosses und die
    /// laufende Höheneingabe am Zeiger.
    pub(crate) fn oeffnungen_zeichnen(&self, p: &Painter, o: Pos2, scale: f32, zeiger: Option<Pt>) {
        let map = |a: Pt| o + vec2(a.x as f32, a.y as f32) * scale;
        if !self.book.oeffnungen.is_empty() {
            let doc = self.current();
            for item in doc.items.iter().filter(|i| i.kind.is_opening()) {
                let Some(a) = self.book.oeffnungen.zu(item.id) else { continue };
                let Some(wand) = find(doc, item.host) else { continue };
                ansicht::grundriss(p, &map, scale, &self.book, item, wand, a, self.sel == Some(item.id));
            }
        }
        let (Tool::Draw(Kind::Door | Kind::Window), Some(z), Some(t)) = (self.tool, zeiger, &self.oeffnung.hoehe_text) else {
            return;
        };
        let farbe = if self.oeffnung.hoehe_fehler() { RED } else { TEAL };
        let text = format!("Höhe {t}   ·   Enter oder Klick");
        let at = map(z) + vec2(14., 44.);
        let g = p.layout_no_wrap(text, FontId::proportional(12.), WHITE);
        let feld = Rect::from_min_size(at, g.size() + vec2(14., 8.));
        p.rect_filled(feld, 5, farbe);
        p.galley(at + vec2(7., 4.), g, WHITE);
    }
}
