//! Fenster „Nutzungseinheiten und Flächen“. Jede Eingabe wird ein
//! [`Auftrag`]. Die Flächen folgen jeder Zeichenänderung ohne Klick.
use super::ansicht::ton;
use super::profil::{Beleg, Profilart};
use super::rechnung::{Einheitwert, Ergebnis, Raumwert};
use super::{zahl, Auftrag, Flaechenart, Freiart, Nutzung, Raumbezug, Wohnart};
use crate::app::{bold, txt, Plan, INK, SUB, WARNUNG};
use crate::detail::Book;
use crate::kern::Doc;
use eframe::egui::*;
use std::cell::RefCell;
use std::sync::Arc;

/// Sitzungszustand. Nicht im Projekt gespeichert.
#[derive(Default)]
pub(crate) struct Werkzeug {
    pub(crate) fenster: bool,
    pub(super) bereich: Bereich,
    pub(super) einheit: Option<u32>,
    maske: Maske,
    /// Raum oder Freifläche unter dem Zeiger, im Plan hervorgehoben.
    pub(super) zeiger: Option<String>,
    /// Räume durch Klick im Grundriss zuordnen.
    pub(crate) wahl: bool,
    /// Fläche unter dem Zeiger beim Wählen im Grundriss.
    pub(super) im_plan: Option<String>,
    pub(super) regeln: super::regelansicht::Eingabe,
    cache: RefCell<Option<Cache>>,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) enum Bereich {
    #[default]
    Einheiten,
    Gebaeude,
    Regeln,
}
/// Eingabefelder der gewählten oder einer neuen Einheit.
struct Maske {
    /// Einheit, deren Angaben geladen sind.
    fuer: Option<u32>,
    nummer: String,
    name: String,
    lage: String,
    nutzung: Nutzung,
}
impl Default for Maske {
    fn default() -> Self {
        Self { fuer: None, nummer: String::new(), name: String::new(), lage: String::new(), nutzung: Nutzung::Wohnen }
    }
}

/// Letztes Ergebnis und die Modellteile, von denen es abhängt.
struct Cache {
    doc: Doc,
    book: Box<Book>,
    ergebnis: Arc<Ergebnis>,
    /// Letzter Stand mit anderen Flächen je Einheit.
    vorher: Option<Arc<Ergebnis>>,
    /// Von Hand gemerkter Vergleichsstand.
    gemerkt: Option<Arc<Ergebnis>>,
}
impl Cache {
    fn passt(&self, doc: &Doc, b: &Book) -> bool {
        gleich(&self.doc, &self.book, doc, b)
    }
}
/// Gleiche Modellteile, also gleiche Flächen.
pub(super) fn gleich(von: &Doc, a: &Book, doc: &Doc, b: &Book) -> bool {
    a.einheiten == b.einheiten
        && von == doc
        && a.house == b.house
        && a.teilebenen == b.teilebenen
        && a.rooms == b.rooms
        && a.identity == b.identity
        && a.volumes == b.volumes
        && a.tragwerk.stuetzen == b.tragwerk.stuetzen
        && a.schornsteine == b.schornsteine // BIM-47
}

impl Plan {
    /// Flächen zum aktuellen Modell. Rechnet nur nach einer Änderung.
    pub(crate) fn einheiten_stand(&self) -> Arc<Ergebnis> {
        let mut cache = self.einheiten.cache.borrow_mut();
        if let Some(c) = cache.as_ref().filter(|c| c.passt(&self.doc, &self.book)) {
            return c.ergebnis.clone();
        }
        let ergebnis = Arc::new(super::rechnen(&self.doc, &self.book));
        let (vorher, gemerkt) = match cache.take() {
            Some(c) if ergebnis.differenz(&c.ergebnis).is_empty() => (c.vorher, c.gemerkt),
            Some(c) => (Some(c.ergebnis), c.gemerkt),
            None => (None, None),
        };
        *cache = Some(Cache {
            doc: self.doc.clone(),
            book: Box::new(self.book.clone()),
            ergebnis: ergebnis.clone(),
            vorher,
            gemerkt,
        });
        ergebnis
    }
    /// Vergleichsstand: der gemerkte, sonst der vor der letzten Änderung.
    pub(super) fn einheiten_vergleich(&self) -> Option<(Arc<Ergebnis>, bool)> {
        self.einheiten_stand();
        let cache = self.einheiten.cache.borrow();
        let c = cache.as_ref()?;
        match &c.gemerkt {
            Some(g) => Some((g.clone(), true)),
            None => c.vorher.clone().map(|v| (v, false)),
        }
    }
    fn einheiten_merken(&self, an: bool) {
        let stand = self.einheiten_stand();
        if let Some(c) = self.einheiten.cache.borrow_mut().as_mut() {
            c.gemerkt = an.then_some(stand);
            c.vorher = None;
        }
    }

    /// Eintrag unter den Geschossen im Projektbrowser.
    pub(crate) fn einheiten_browser(&mut self, ui: &mut Ui, frei: bool) {
        ui.horizontal_wrapped(|ui| {
            ui.add_space(6.);
            if ui
                .add_enabled(frei, Button::new(txt("Nutzungseinheiten und Flächen …")).frame(false))
                .on_hover_text("Räume zu Wohnungen zusammenfassen, Wohn- und Grundflächen laufend sehen")
                .clicked()
            {
                self.einheiten.fenster = true;
            }
        });
    }

    pub(crate) fn einheiten_fenster(&mut self, c: &Context) {
        if !self.einheiten.fenster {
            self.einheiten.zeiger = None;
            self.einheiten.wahl_beenden();
            return;
        }
        let stand = self.einheiten_stand();
        let vergleich = self.einheiten_vergleich();
        let frei = self.proposal.is_none() && self.job.is_none();
        let mut w = std::mem::take(&mut self.einheiten);
        w.zeiger = None;
        let wahl_vorher = w.wahl;
        let (mut offen, mut sofort, mut merken) = (true, None, None);
        Window::new("Nutzungseinheiten und Flächen")
            .id(Id::new("einheiten-fenster"))
            .open(&mut offen)
            .anchor(Align2::RIGHT_TOP, vec2(-12., 96.))
            .default_width(460.)
            .resizable(false)
            .collapsible(false)
            .show(c, |ui| {
                ui.set_width(460.);
                ui.horizontal(|ui| {
                    for (b, titel) in [
                        (Bereich::Einheiten, "Einheiten"),
                        (Bereich::Gebaeude, "Geschosse und Gebäude"),
                        (Bereich::Regeln, "Rechenregeln"),
                    ] {
                        ui.selectable_value(&mut w.bereich, b, txt(titel));
                    }
                });
                ui.separator();
                ScrollArea::vertical().max_height(560.).show(ui, |ui| {
                    ui.add_enabled_ui(frei, |ui| match w.bereich {
                        Bereich::Einheiten => {
                            aenderung(ui, &stand, vergleich.as_ref().map(|(v, g)| (&**v, *g)), &mut merken);
                            liste(ui, &self.book, &stand, &mut w, &mut sofort);
                            maske(ui, &self.book, &mut w, &mut sofort);
                            raeume(ui, &stand, &mut w, &mut sofort);
                            freiflaechen(ui, &self.book, &stand, &mut w, &mut sofort);
                            hinweise(ui, &stand);
                        }
                        Bereich::Gebaeude => {
                            geschosse(ui, &stand);
                            hinweise(ui, &stand);
                        }
                        Bereich::Regeln => super::regelansicht::zeigen(ui, &self.book, &mut w.regeln, &mut sofort),
                    });
                });
            });
        w.fenster = offen;
        // Ohne gewählte Einheit gibt es im Plan nichts zuzuordnen.
        w.wahl &= offen && w.einheit.is_some() && w.bereich == Bereich::Einheiten;
        let beginnt = w.wahl && !wahl_vorher;
        self.einheiten = w;
        if beginnt {
            self.einheiten_wahl_beginnen();
        }
        if let Some(an) = merken {
            self.einheiten_merken(an);
        }
        if let Some(a) = sofort {
            match a.ausfuehren(self) {
                Ok(_) => {
                    if let Auftrag::Anlegen { .. } = a {
                        self.einheiten.einheit = self.book.einheiten.liste.keys().last().copied();
                    }
                    self.einheiten.regeln.uebernommen(&a);
                }
                Err(e) => self.note(e, true),
            }
        }
    }
}

fn vorzeichen(v: f64) -> String {
    let t = zahl(v, 2);
    if v > 0. && t != "0,00" {
        format!("+{t}")
    } else {
        t.replace('-', "−")
    }
}
/// Rechtsbündige Zahl mit Einheit.
fn wert(ui: &mut Ui, text: impl Into<String>, farbe: Color32) {
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| ui.label(txt(text).color(farbe)));
}

fn aenderung(ui: &mut Ui, s: &Ergebnis, vergleich: Option<(&Ergebnis, bool)>, merken: &mut Option<bool>) {
    if s.einheiten.is_empty() {
        return;
    }
    let gemerkt = vergleich.is_some_and(|v| v.1);
    ui.horizontal(|ui| {
        ui.label(bold(if gemerkt { "Gegenüber dem gemerkten Stand" } else { "Letzte Änderung" }, 12.5).color(SUB));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let text = if gemerkt { "Vergleich beenden" } else { "Stand merken" };
            if ui.button(txt(text)).on_hover_text("Vergleichsstand für diese Sitzung").clicked() {
                *merken = Some(!gemerkt);
            }
        });
    });
    let unterschiede = vergleich.map_or_else(Vec::new, |(v, _)| s.differenz(v));
    if unterschiede.is_empty() {
        ui.label(txt("Noch keine Flächenänderung. Eine versetzte Wand erscheint hier sofort je Einheit.").color(SUB));
    } else {
        Grid::new("einheiten.differenz").num_columns(3).striped(true).show(ui, |ui| {
            for d in &unterschiede {
                ui.add_sized([210., 18.], Label::new(txt(d.titel.as_str())).truncate());
                wert(ui, format!("Netto {} m²", vorzeichen(d.nrf)), INK);
                match d.ergebnis {
                    Some(v) => wert(ui, format!("{} {} m²", s.mass, vorzeichen(v)), INK),
                    None => wert(ui, "", INK),
                }
                ui.end_row();
            }
        });
    }
    ui.separator();
}

/// Ergebnis einer Einheit mit Kennzeichen, wenn etwas offen ist.
pub(super) fn ergebnis(e: &Einheitwert, mass: &str) -> (String, bool) {
    match e.ergebnis {
        None => (format!("Netto {} m²", zahl(e.nrf, 2)), false),
        Some(v) => {
            let offen = e.wohn.offen > 0.005;
            let pruefen = e.wohn.beleg.is_some_and(Beleg::zu_pruefen);
            let zusatz = if offen {
                " · unvollständig"
            } else if pruefen {
                " · vorläufig"
            } else {
                ""
            };
            (format!("{mass} {} m²{zusatz}", zahl(v, 2)), offen || pruefen)
        }
    }
}

fn liste(ui: &mut Ui, book: &Book, s: &Ergebnis, w: &mut Werkzeug, sofort: &mut Option<Auftrag>) {
    if s.einheiten.is_empty() {
        ui.label(
            txt("Noch keine Einheit. Unten anlegen und danach Räume aus einem oder mehreren Geschossen wählen.").color(SUB),
        );
        return;
    }
    for e in &s.einheiten {
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(12., 12.), Sense::hover());
            ui.painter().rect_filled(r, 2_f32, ton(e.id));
            if ui.selectable_label(w.einheit == Some(e.id), bold(e.titel.as_str(), 12.5)).clicked() {
                w.einheit = if w.einheit == Some(e.id) { None } else { Some(e.id) };
            }
            let (text, warnen) = ergebnis(e, &s.mass);
            wert(ui, text, if warnen { WARNUNG } else { INK });
        });
        let lage = if e.lage.is_empty() { "ohne Räume" } else { &e.lage };
        let mut zeile = format!("{} · {lage} · {} · Netto {} m²", e.nutzung.titel(), crate::text::anzahl(e.raeume, "Raum", "Räume"), zahl(e.nrf, 2));
        if e.frei > 0. {
            zeile += &format!(" · Freifläche {} m²", zahl(e.frei, 2));
        }
        ui.label(txt(zeile).size(11.).color(SUB));
        if e.wohn.offen > 0.005 {
            let gruende = e.wohn.gruende.iter().cloned().collect::<Vec<_>>().join(", ");
            ui.label(txt(format!("! {} m² ohne belegte Regel: {gruende}", zahl(e.wohn.offen, 2))).size(11.).color(WARNUNG));
        }
    }
    let frei = s.raeume.iter().filter(|r| r.einheit.is_none() && r.art != Flaechenart::Aussen);
    let (n, m2) = frei.fold((0, 0.), |(n, a), r| (n + 1, a + r.flaeche));
    if n > 0 {
        ui.label(txt(format!("Ohne Einheit: {} · {} m²", crate::text::anzahl(n, "Raum", "Räume"), zahl(m2, 2))).color(WARNUNG));
    }
    let p = book.einheiten.profil(Profilart::Wohnflaeche);
    ui.label(txt(format!("Entwurf · {} nach {} ({})", p.ergebnis, p.name, p.stand)).size(11.).color(SUB))
        .on_hover_text(p.quelle.as_str());
    let mut sichtbar = !book.einheiten.verborgen;
    if ui.checkbox(&mut sichtbar, txt("Farbiger Plan")).on_hover_text("Einheiten im Grundriss farbig und mit Namen zeigen").changed() {
        *sofort = Some(Auftrag::Anzeigen { sichtbar });
    }
    let mut auf_blatt = book.einheiten.auf_blatt;
    if ui
        .checkbox(&mut auf_blatt, txt("Auch auf Planblatt und PDF"))
        .on_hover_text("Farben, Namen und Flächen der Einheiten in jeder Grundrissausgabe")
        .changed()
    {
        *sofort = Some(Auftrag::Drucken { sichtbar: auf_blatt });
    }
}

fn auswahl<T: Copy + PartialEq>(
    ui: &mut Ui,
    id: impl std::hash::Hash,
    breite: f32,
    wahl: &mut T,
    alle: &[T],
    titel: fn(T) -> &'static str,
) -> bool {
    let vorher = *wahl;
    ComboBox::from_id_salt(id).width(breite).selected_text(txt(titel(vorher))).show_ui(ui, |ui| {
        for x in alle {
            ui.selectable_value(wahl, *x, txt(titel(*x)));
        }
    });
    vorher != *wahl
}

fn maske(ui: &mut Ui, book: &Book, w: &mut Werkzeug, sofort: &mut Option<Auftrag>) {
    let gewaehlt = w.einheit.and_then(|id| book.einheiten.liste.get(&id));
    w.einheit = gewaehlt.map(|e| e.id);
    let m = &mut w.maske;
    // Beim Wechsel die Angaben der Einheit laden, sonst die Eingabe behalten.
    if m.fuer != w.einheit {
        *m = gewaehlt.map_or_else(Maske::default, |e| Maske {
            fuer: Some(e.id),
            nummer: e.nummer.clone(),
            name: e.name.clone(),
            lage: e.lage.clone(),
            nutzung: e.nutzung,
        });
    }
    ui.separator();
    let titel = gewaehlt.map_or_else(|| "Neue Einheit".to_owned(), |e| format!("{} · {}", e.kennung(), e.titel()));
    ui.label(bold(titel, 12.5).color(SUB));
    ui.horizontal(|ui| {
        ui.add(TextEdit::singleline(&mut m.nummer).hint_text("Nummer").desired_width(70.));
        ui.add(TextEdit::singleline(&mut m.name).hint_text("Name, etwa Wohnung Ost").desired_width(190.));
        auswahl(ui, "einheiten.nutzung", 120., &mut m.nutzung, Nutzung::ALLE, Nutzung::titel);
    });
    ui.horizontal(|ui| {
        ui.add(TextEdit::singleline(&mut m.lage).hint_text("Lage, sonst Geschosse").desired_width(190.));
        match gewaehlt {
            None => {
                if ui.button(txt("Einheit anlegen")).clicked() {
                    *sofort = Some(Auftrag::Anlegen {
                        nummer: m.nummer.clone(),
                        name: m.name.clone(),
                        nutzung: m.nutzung,
                        lage: m.lage.clone(),
                        raeume: Vec::new(),
                    });
                }
            }
            Some(e) => {
                let neu = (m.nummer.trim(), m.name.trim(), m.lage.trim(), m.nutzung);
                let anders = neu != (e.nummer.as_str(), e.name.as_str(), e.lage.as_str(), e.nutzung);
                if ui.add_enabled(anders, Button::new(txt("Übernehmen"))).clicked() {
                    *sofort = Some(Auftrag::Aendern {
                        einheit: e.id,
                        nummer: Some(m.nummer.clone()),
                        name: Some(m.name.clone()),
                        nutzung: Some(m.nutzung),
                        lage: Some(m.lage.clone()),
                    });
                }
                if ui.button(txt("Einheit auflösen")).on_hover_text("Räume und Platten bleiben im Modell").clicked() {
                    *sofort = Some(Auftrag::Entfernen { einheit: e.id });
                }
            }
        }
    });
}

fn raeume(ui: &mut Ui, s: &Ergebnis, w: &mut Werkzeug, sofort: &mut Option<Auftrag>) {
    let Some(id) = w.einheit else { return };
    ui.separator();
    ui.horizontal(|ui| {
        ui.label(bold("Räume", 12.5).color(SUB));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let text = if w.wahl { "Wählen beenden" } else { "Im Plan wählen" };
            ui.toggle_value(&mut w.wahl, txt(text))
                .on_hover_text("Räume und Freiflächen im Grundriss anklicken, in jedem Geschoss");
        });
    });
    if w.wahl {
        ui.label(txt("Raum oder Balkon im Grundriss anklicken. Ein zweiter Klick löst ihn wieder. Esc beendet.").color(SUB));
    }
    if s.raeume.is_empty() {
        ui.label(txt("Im Modell gibt es noch keinen geschlossenen Raum.").color(WARNUNG));
    }
    for g in &s.geschosse {
        let mut kopf = false;
        for r in s.raeume.iter().filter(|r| r.ebene == g.ebene) {
            if !kopf {
                ui.label(txt(g.name.as_str()).size(11.).color(SUB));
                kopf = true;
            }
            let mut drin = r.einheit == Some(id);
            let zusatz = r.einheit.filter(|x| *x != id).and_then(|x| s.einheit(x));
            let zusatz = zusatz.map_or_else(String::new, |e| format!(" · jetzt {}", e.titel));
            let a = ui.checkbox(&mut drin, txt(format!("{} · {} m²{zusatz}", r.label, zahl(r.flaeche, 2))));
            if a.hovered() {
                w.zeiger = Some(r.key.clone());
            }
            if a.changed() {
                let raeume = vec![Raumbezug::schluessel(r.ebene, &r.key)];
                *sofort = Some(if drin { Auftrag::Zuordnen { einheit: id, raeume } } else { Auftrag::Loesen { raeume } });
            }
            if r.einheit == Some(id) {
                einstufung(ui, s, id, r, sofort);
            }
        }
    }
}

/// Flächenart und Wohnart eines Raums. „Vorschlag“ folgt dem Raumnamen.
fn einstufung(ui: &mut Ui, s: &Ergebnis, id: u32, r: &Raumwert, sofort: &mut Option<Auftrag>) {
    ui.horizontal(|ui| {
        ui.add_space(22.);
        let mut flaeche = r.art_gesetzt.then_some(r.art);
        let mut wohnen = r.wohnart_gesetzt.then_some(r.wohnart);
        let mut neu = false;
        ComboBox::from_id_salt(("einheiten.flaechenart", &r.key))
            .width(150.)
            .selected_text(txt(if r.art_gesetzt { r.art.titel().into() } else { format!("{} (Vorschlag)", r.art.titel()) }))
            .show_ui(ui, |ui| {
                neu |= ui.selectable_value(&mut flaeche, None, txt("Vorschlag aus dem Namen")).changed();
                for x in Flaechenart::ALLE {
                    neu |= ui.selectable_value(&mut flaeche, Some(*x), txt(x.titel())).changed();
                }
            });
        if s.einheit(id).is_some_and(|e| e.nutzung == Nutzung::Wohnen) {
            ComboBox::from_id_salt(("einheiten.wohnart", &r.key))
                .width(130.)
                .selected_text(txt(if r.wohnart_gesetzt {
                    r.wohnart.titel().into()
                } else {
                    format!("{} (Vorschlag)", r.wohnart.titel())
                }))
                .show_ui(ui, |ui| {
                    neu |= ui.selectable_value(&mut wohnen, None, txt("Vorschlag aus dem Namen")).changed();
                    for x in Wohnart::ALLE {
                        neu |= ui.selectable_value(&mut wohnen, Some(*x), txt(x.titel())).changed();
                    }
                });
            let z = r.zonen;
            if z.teil + z.niedrig + z.ohne_regel > 0.005 {
                ui.label(txt("Schräge").size(11.).color(SUB)).on_hover_text(if z.ohne_regel > 0.005 {
                    format!("Volle Geschosshöhe {} m² · niedriger {} m² ohne Regel", zahl(z.voll, 2), zahl(z.ohne_regel, 2))
                } else {
                    format!(
                        "Volle Höhe {} m² · teilweise {} m² · darunter {} m²",
                        zahl(z.voll, 2),
                        zahl(z.teil, 2),
                        zahl(z.niedrig, 2)
                    )
                });
            }
        }
        if neu {
            *sofort = Some(Auftrag::Einstufen {
                raeume: vec![Raumbezug::schluessel(r.ebene, &r.key)],
                flaechenart: flaeche,
                wohnart: wohnen,
            });
        }
    });
}

fn freiflaechen(ui: &mut Ui, book: &Book, s: &Ergebnis, w: &mut Werkzeug, sofort: &mut Option<Auftrag>) {
    let Some(id) = w.einheit else { return };
    if s.freie.is_empty() {
        return;
    }
    ui.separator();
    ui.label(bold("Balkone, Terrassen und andere Freiflächen", 12.5).color(SUB));
    for f in &s.freie {
        let mut drin = f.einheit == Some(id);
        let zusatz = f.einheit.filter(|x| *x != id).and_then(|x| s.einheit(x));
        let zusatz = zusatz.map_or_else(String::new, |e| format!(" · jetzt {}", e.titel));
        ui.horizontal(|ui| {
            let text = format!("{} · {} · {} m²{zusatz}", f.label, book.level_name(f.ebene), zahl(f.flaeche, 2));
            let a = ui.checkbox(&mut drin, txt(text));
            if a.hovered() {
                w.zeiger = Some(f.key.clone());
            }
            let mut art = f.art_oder_vorschlag();
            let andere_art = f.einheit == Some(id)
                && auswahl(ui, ("einheiten.freiart", &f.key), 120., &mut art, Freiart::ALLE, Freiart::titel);
            if (a.changed() && drin) || andere_art {
                *sofort = Some(Auftrag::Freiflaeche { einheit: id, flaeche: f.key.clone(), art, anteil: None });
            } else if a.changed() {
                *sofort = Some(Auftrag::FreiflaecheLoesen { flaeche: f.key.clone() });
            }
        });
        if f.einheit == Some(id) {
            anteil(ui, book, id, &f.key, sofort);
        }
    }
}

/// Eigener Anteil einer Freifläche, sonst gilt der des Profils.
fn anteil(ui: &mut Ui, book: &Book, id: u32, key: &str, sofort: &mut Option<Auftrag>) {
    let Some(f) = book.einheiten.liste.get(&id).and_then(|e| e.freiflaechen.get(key)) else { return };
    let posten = super::profil::Posten::from(f.art);
    let regel = book.einheiten.profil(Profilart::Wohnflaeche).regel(posten);
    let setzen = |anteil| Some(Auftrag::Freiflaeche { einheit: id, flaeche: key.to_owned(), art: f.art, anteil });
    ui.horizontal(|ui| {
        ui.add_space(22.);
        let mut eigen = f.anteil.is_some();
        if ui.checkbox(&mut eigen, txt("Eigener Anteil")).changed() {
            *sofort = setzen(eigen.then(|| regel.wert.unwrap_or(0.)));
        }
        match f.anteil {
            Some(a) => {
                let mut prozent = a * 100.;
                let hoechstens = regel.hoechstens.unwrap_or(1.) * 100.;
                let feld = DragValue::new(&mut prozent).range(0. ..=hoechstens).suffix(" %").speed(1.).update_while_editing(false);
                let r = ui.add(feld);
                if (r.drag_stopped() || r.lost_focus() || (r.changed() && !r.dragged())) && (prozent / 100. - a).abs() > 1e-9 {
                    *sofort = setzen(Some(prozent / 100.));
                }
            }
            None => {
                ui.label(txt(format!("Profil: {}", regel.anzeige(posten))).color(SUB))
                    .on_hover_text(format!("{} · {}", regel.beleg.titel(), regel.fundstelle));
            }
        }
    });
}

fn geschosse(ui: &mut Ui, s: &Ergebnis) {
    let zelle = |ui: &mut Ui, v: Option<f64>, fett: bool| {
        let t = v.map_or_else(|| "offen".to_owned(), |v| zahl(v, 2));
        let farbe = if v.is_some() { INK } else { WARNUNG };
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(if fett { bold(t, 11.5) } else { txt(t).size(11.5) }.color(farbe))
        });
    };
    Grid::new("einheiten.geschosse").num_columns(9).spacing([8., 5.]).striped(true).show(ui, |ui| {
        for (t, lang) in [
            ("", "Geschoss"),
            ("BGF", "Brutto-Grundfläche in m²"),
            ("KGF", "Konstruktions-Grundfläche in m²"),
            ("NRF", "Netto-Raumfläche in m²"),
            ("NUF", "Nutzungsfläche in m²"),
            ("TF", "Technikfläche in m²"),
            ("VF", "Verkehrsfläche in m²"),
            ("Frei", "Balkone und andere Freiflächen in m², getrennt gezählt"),
            ("BRI", "Brutto-Rauminhalt in m³"),
        ] {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| ui.label(bold(t, 11.5).color(SUB)).on_hover_text(lang));
        }
        ui.end_row();
        for (g, fett) in s.geschosse.iter().map(|g| (g.clone(), false)).chain([(s.gebaeude(), true)]) {
            ui.add_sized([88., 18.], Label::new(if fett { bold(g.name.as_str(), 11.5) } else { txt(g.name.as_str()).size(11.5) }).truncate());
            for v in [g.bgf, g.kgf(), Some(g.nrf), Some(g.nuf), Some(g.tf), Some(g.vf), Some(g.frei), g.bri] {
                zelle(ui, v, fett);
            }
            ui.end_row();
        }
    });
    ui.label(txt("Flächen in m², Rauminhalt in m³. Entwurf, laufend aus dem Modell berechnet.").size(11.).color(SUB));
    ui.label(txt(s.grundquelle.as_str()).size(11.).color(SUB));
    if s.geschosse.iter().any(|g| g.bgf.is_some()) {
        ui.label(
            txt("Treppenöffnungen, Lufträume und Grenzen des Rauminhalts beruhen auf Annahmen, siehe Rechenregeln.")
                .size(11.)
                .color(WARNUNG),
        );
    }
}

fn hinweise(ui: &mut Ui, s: &Ergebnis) {
    if s.hinweise.is_empty() {
        return;
    }
    ui.separator();
    for h in &s.hinweise {
        ui.label(txt(format!("! {h}")).color(WARNUNG));
    }
}

/// Für Fensterprobe und Bedientest.
impl Werkzeug {
    pub(crate) fn zeigen(&mut self, bereich: usize, einheit: Option<u32>) {
        self.fenster = true;
        self.bereich = [Bereich::Einheiten, Bereich::Gebaeude, Bereich::Regeln][bereich.min(2)];
        self.einheit = einheit;
    }
}
