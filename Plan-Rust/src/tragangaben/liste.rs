//! Liste vor der Übergabe unter „Baustelle → Fachmodule → KIONOV.struct“:
//! ungeklärte Bauteile mit Sprung und gemeinsamer Angabe für mehrere Teile.
use super::ansicht::Eingabe;
use super::auftrag::Zahlen;
use super::bauteile::{bauteile, Bauteil, Ziel};
use super::{titel, Auftrag};
use crate::app::{txt, GUT, RED, SUB, WARNUNG};
use crate::detail::Book;
use crate::kern::Doc;
use eframe::egui::*;
use std::collections::BTreeSet;

/// Direkt am Wandaufbau gespeicherte Werte. Kein Ersatz durch Standardbaustoffe.
pub(crate) fn wandkern(book: &Book, id: u32) -> String {
    let Some(s) = book.walls.get(&id) else {
        return "Kern offen · kein Wandaufbau".into();
    };
    let (stoff, quelle) = match s.layer_material(2) {
        Some(m) => (m.name.as_str(), m.source.trim()),
        None => (s.core_name(), ""),
    };
    let quelle = if quelle.is_empty() { "Stoffquelle offen" } else { quelle };
    format!("{stoff} · {} mm · {quelle}", s.core)
}

#[derive(Default, Clone, PartialEq)]
struct Filter {
    geschoss: Option<usize>,
    nur_waende: bool,
    typ: String,
    rolle: Option<bool>,
    gleicher_typ: Option<u32>,
    gruppe: bool,
}

const ZEILE: f32 = 26.;

/// Sitzungszustand der Liste.
#[derive(Default)]
pub(crate) struct Liste {
    /// Auch geklärte Bauteile zeigen, um eine Angabe zu ändern.
    pub(super) alle: bool,
    pub(super) wahl: BTreeSet<String>,
    pub(super) eingabe: Eingabe,
    fokus: Option<String>,
    fokus_gewechselt: bool,
    projekt: Option<(String, Option<String>)>,
    revision: Option<[u64; 2]>,
    filter: Filter,
    ursache: Option<(String, BTreeSet<String>)>,
    hinweis: Option<&'static str>,
    bestaetigung: Option<(Auftrag, Vec<super::Angabe>)>,
}

/// Was nach dem Zeichnen zu tun ist.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Wunsch {
    Zeigen(String),
    Uebernehmen(Auftrag),
}

impl Liste {
    /// Nach dem Übernehmen beginnt die nächste Auswahl leer. Quelle und Stand
    /// bleiben stehen.
    pub(crate) fn uebernommen(&mut self) {
        self.wahl.clear();
        self.bestaetigung = None;
    }

    fn zuruecksetzen(&mut self, text: &'static str) {
        if !self.wahl.is_empty() {
            self.hinweis = Some(text);
        }
        self.uebernommen();
    }

    fn projekt(&mut self, book: &Book) {
        let ort = (book.meta.uid.clone(), crate::hausgruppe::aktives(book).map(str::to_owned));
        if self.projekt.as_ref().is_some_and(|id| id != &ort) {
            *self = Self::default();
        }
        self.projekt = Some(ort);
    }

    pub(crate) fn befund(&mut self, book: &Book, stand: [u64; 2], grund: String, keys: Vec<String>) {
        self.projekt(book);
        self.zuruecksetzen("Neuer Befund · Gruppe erneut wählen.");
        self.revision = Some(stand);
        self.ursache = Some((grund, keys.into_iter().collect()));
        self.filter = Filter { gruppe: true, nur_waende: true, ..Default::default() };
        self.alle = true;
        self.fokus_gewechselt = true;
    }

    // Die Markierung im Plan ist kein Auftrag zur Sammeländerung.
    pub(crate) fn fokus(&mut self, key: Option<String>, book: &Book, stand: [u64; 2]) {
        self.projekt(book);
        // Die Folge wechselt auch bei Rücknahme und Wiederholung. Der Filter
        // bleibt im selben Haus bestehen, die Freigabe und das Netz verfallen.
        if self.revision.is_some_and(|r| r != stand) {
            self.zuruecksetzen("Modell geändert · Gruppe erneut wählen.");
            if self.ursache.take().is_some() {
                self.hinweis = Some("Modell geändert · Netzprüfung neu einlesen. Gruppe aufgehoben.");
                self.filter.gruppe = false;
            }
        }
        self.revision = Some(stand);
        self.fokus_gewechselt |= self.fokus != key;
        self.fokus = key;
    }

    pub(crate) fn markiert(&self, key: &str, stand: [u64; 2]) -> bool {
        self.revision == Some(stand) && self.wahl.contains(key)
    }

    fn treffer<'a>(&self, teile: &'a [Bauteil], book: &Book) -> Vec<&'a Bauteil> {
        let f = &self.filter;
        let typ = f.typ.trim().to_lowercase();
        teile
            .iter()
            .filter(|t| {
                if f.gruppe && !self.ursache.as_ref().is_some_and(|(_, keys)| keys.contains(&t.key)) {
                    return false;
                }
                if f.geschoss.is_some_and(|ix| ix != t.ebene) {
                    return false;
                }
                if f.nur_waende {
                    let Ziel::Wand(id) = t.ziel else { return false };
                    if let Some(w) = f.gleicher_typ {
                        if book.types.quelle(w).is_none() || book.types.quelle(w) != book.types.quelle(id) {
                            return false;
                        }
                    }
                    if !typ.is_empty() && !book.types.label(id).is_some_and(|s| s.to_lowercase().contains(&typ)) {
                        return false;
                    }
                }
                let rolle = book.tragangaben.zu(&t.key).map(|a| a.tragend);
                if self.alle {
                    f.rolle.is_none() || rolle == f.rolle
                } else {
                    rolle.is_none()
                }
            })
            .collect()
    }

    fn offene_waehlen(&mut self, zeilen: &[&Bauteil], book: &Book) {
        self.wahl = zeilen.iter().filter(|t| book.tragangaben.zu(&t.key).is_none()).map(|t| t.key.clone()).collect();
        self.hinweis = self.wahl.is_empty().then_some("Alle Treffer sind belegt. Zum Ersetzen einzeln markieren.");
        self.bestaetigung = None;
    }

    /// Die Fensterprobe verwendet denselben Filter und dieselbe Schnellauswahl.
    pub(crate) fn geschossprobe(&mut self, doc: &Doc, book: &Book) {
        self.filter.geschoss = Some(book.index());
        let teile = bauteile(doc, book);
        let zeilen = self.treffer(&teile, book);
        self.offene_waehlen(&zeilen, book);
        assert!(self.wahl.len() > 1);
    }

    pub(crate) fn zeigen(&mut self, ui: &mut Ui, doc: &Doc, book: &Book) -> Option<Wunsch> {
        self.projekt(book);
        let teile = bauteile(doc, book);
        // Filter vor dem Formular auswerten. Sonst wäre im selben Bild
        // noch eine Übernahme mit der alten Gruppe möglich.
        let gruppe = self.revision.is_some() && ui.available_width() >= 880. && !self.wahl.is_empty();
        let breite = ui.available_width();
        let hoehe = ui.available_height().clamp(110., 900.);
        let mut auftrag = None;
        let sprung = if gruppe {
            ui.horizontal_top(|ui| {
                let sprung = ui
                    .allocate_ui_with_layout(vec2(breite - 402., hoehe), Layout::top_down(Align::Min), |ui| {
                        self.auswahl(ui, &teile, book)
                    })
                    .inner;
                ui.separator();
                ui.vertical(|ui| {
                    ui.set_width(374.);
                    ScrollArea::vertical().id_salt("Gruppeneingabe").max_height(hoehe).show(ui, |ui| {
                        auftrag = self.angabe(ui, &teile, book);
                    });
                });
                sprung
            })
            .inner
        } else {
            let sprung = self.auswahl(ui, &teile, book);
            if !self.wahl.is_empty() && (self.revision.is_none() || breite < 880.) {
                auftrag = self.angabe(ui, &teile, book);
            }
            sprung
        };
        sprung.or_else(|| auftrag.map(Wunsch::Uebernehmen))
    }

    fn auswahl(&mut self, ui: &mut Ui, teile: &[Bauteil], book: &Book) -> Option<Wunsch> {
        let angaben = &book.tragangaben;
        let zahlen = Zahlen::aus(teile, angaben);
        if self.revision.is_none() {
            ui.separator();
            ui.strong("Tragangaben vor der Übergabe");
        }
        ui.horizontal_wrapped(|ui| {
            ui.label(txt(zahlen.text()).color(if zahlen.offen == 0 { GUT } else { WARNUNG }));
            ui.separator();
            if let Some((grund, keys)) = &self.ursache {
                ui.label(txt(format!("Netzprüfung offen · {grund} · {} Wände", keys.len())).color(WARNUNG));
            } else {
                ui.label(txt("Rollen im Plan · Tragmodell separat prüfen").color(SUB));
            }
        });
        // BIM-22: Belegte Eigenlast der Solaranlage, nur zum Ablesen.
        for t in crate::solar::eigenlasten(book).into_iter().chain(crate::gruendach::eigenlasten(book)) {
            ui.label(txt(t).color(SUB));
        }
        // BIM-25: Anstau auf Flachdächern, nur zum Ablesen.
        for t in crate::flachdach::anstautexte(book) {
            ui.label(txt(t).color(SUB));
        }
        // BIM-32: Lage und Lasten der Balkone, nur zum Ablesen.
        for t in crate::balkon::lastzeilen(book) {
            ui.label(txt(t).color(SUB));
        }
        let vorher = (self.alle, self.filter.clone());
        let fokus = teile.iter().find(|t| self.fokus.as_ref() == Some(&t.key));
        let f = &mut self.filter;
        ui.horizontal_wrapped(|ui| {
            if self.ursache.is_some() {
                ui.checkbox(&mut f.gruppe, "Gleicher Befund");
            }
            ComboBox::from_id_salt("Traggeschoss")
                .selected_text(f.geschoss.map_or_else(|| "Alle Geschosse".to_owned(), |ix| book.level_name(ix)))
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut f.geschoss, None, "Alle Geschosse");
                    for ix in 0..book.house.as_ref().map_or(1, |h| h.levels.len()) {
                        ui.selectable_value(&mut f.geschoss, Some(ix), book.level_name(ix));
                    }
                });
            ui.checkbox(&mut f.nur_waende, "Nur Wände");
            if f.nur_waende {
                if let Some(id) = f.gleicher_typ {
                    if ui.button(format!("Typ von W{id} ×")).clicked() {
                        f.gleicher_typ = None;
                    }
                } else {
                    ui.add(TextEdit::singleline(&mut f.typ).hint_text("Wandtyp").desired_width(108.));
                }
            } else {
                f.gleicher_typ = None;
            }
            ui.checkbox(&mut self.alle, "Auch geklärte Bauteile zeigen");
            if self.alle {
                ComboBox::from_id_salt("Tragrolle")
                    .selected_text(match f.rolle {
                        None => "Alle Rollen",
                        Some(true) => "tragend",
                        Some(false) => "nicht tragend",
                    })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut f.rolle, None, "Alle Rollen");
                        ui.selectable_value(&mut f.rolle, Some(true), "tragend");
                        ui.selectable_value(&mut f.rolle, Some(false), "nicht tragend");
                    });
            }
            if let Some(t) = fokus {
                if let Ziel::Wand(id) = t.ziel {
                    ui.label(format!("Wie W{id}"));
                    if ui.button("Geschoss").clicked() {
                        f.geschoss = Some(t.ebene);
                    }
                    if ui
                        .add_enabled(book.types.quelle(id).is_some(), Button::new("Typ"))
                        .on_disabled_hover_text("Keine Typbindung")
                        .clicked()
                    {
                        f.nur_waende = true;
                        f.typ.clear();
                        f.gleicher_typ = Some(id);
                    }
                    if ui.button("Rolle").clicked() {
                        f.rolle = angaben.zu(&t.key).map(|a| a.tragend);
                        self.alle = f.rolle.is_some();
                    }
                }
            }
            if ui.button("Filter löschen").clicked() {
                *f = Filter::default();
                self.alle = true;
            }
        });
        if vorher != (self.alle, self.filter.clone()) {
            self.zuruecksetzen("Filter geändert · Auswahl und Freigabe aufgehoben. Gruppe erneut wählen.");
            self.fokus_gewechselt = true;
        }
        let zeilen = self.treffer(teile, book);
        if !self.wahl.is_empty() && zeilen.iter().filter(|t| self.wahl.contains(&t.key)).count() != self.wahl.len() {
            self.zuruecksetzen("Treffer geändert · Gruppe erneut wählen.");
        }
        let position = zeilen.iter().position(|t| self.fokus.as_ref() == Some(&t.key));
        if let Some(t) = fokus.filter(|_| position.is_none()) {
            if ui.button(format!("{} einblenden · Filter lösen", t.titel)).clicked() {
                self.zuruecksetzen("Filter gelöst · Gruppe erneut wählen.");
                self.filter = Filter::default();
                self.alle = true;
                self.fokus_gewechselt = true;
                return None;
            }
        }
        if let Some(text) = self.hinweis {
            ui.label(txt(text).color(WARNUNG));
        }
        if zeilen.is_empty() {
            ui.label(txt("Keine Bauteile für diesen Filter."));
            return None;
        }
        ui.horizontal_wrapped(|ui| {
            ui.strong(format!("{} Treffer · {} gewählt", zeilen.len(), self.wahl.len()));
            if !self.wahl.is_empty() {
                ui.separator();
                let mut typen = BTreeSet::new();
                let mut rollen = BTreeSet::new();
                for t in zeilen.iter().filter(|t| self.wahl.contains(&t.key)) {
                    if let Ziel::Wand(id) = t.ziel {
                        if let Some(typ) = book.types.quelle(id) {
                            typen.insert(typ);
                        }
                    }
                    rollen.insert(angaben.zu(&t.key).map(|a| a.tragend));
                }
                let typzahl = crate::text::anzahl(typen.len(), "Wandtyp", "Wandtypen");
                let rollenstand = if rollen.len() > 1 { "unterschiedliche Rollen" } else { "gleiche Rolle" };
                ui.label(format!("{} ausgenommen · {typzahl} · {rollenstand}", zeilen.len() - self.wahl.len()));
            }
            let label = if self.alle { "Alle ungeklärten Treffer wählen" } else { "Alle gezeigten wählen" };
            if ui.button(label).clicked() {
                self.offene_waehlen(&zeilen, book);
            }
            if ui.add_enabled(!self.wahl.is_empty(), Button::new("Auswahl aufheben")).clicked() {
                self.uebernommen();
            }
            ui.label(txt("Haken markieren die Gruppe · Belegte Werte einzeln wählen").color(SUB));
        });
        let hoehe = if self.revision.is_some() { ui.available_height().clamp(85., 900.) } else { 190. };
        let mut sprung = None;
        let mut rollen =
            ScrollArea::vertical().id_salt("tragangaben.liste").max_height(hoehe).auto_shrink([false, true]);
        if let Some(ix) = position.filter(|_| self.fokus_gewechselt) {
            rollen = rollen.vertical_scroll_offset(crate::rahmen::zeilensprung(
                ix,
                zeilen.len(),
                hoehe,
                ZEILE + ui.spacing().item_spacing.y,
            ));
            self.fokus_gewechselt = false;
        }
        rollen.show_rows(ui, ZEILE, zeilen.len(), |ui, sichtbar| {
            ui.set_max_width((ui.available_width() - 14.).max(60.));
            for t in &zeilen[sichtbar] {
                ui.push_id(&t.key, |ui| {
                    if self.zeile(ui, book, t) {
                        sprung = Some(Wunsch::Zeigen(t.key.clone()));
                    }
                });
            }
        });
        sprung
    }

    /// Eingabe für die gewählten Bauteile mit Vorher und Nachher.
    fn angabe(&mut self, ui: &mut Ui, teile: &[Bauteil], book: &Book) -> Option<Auftrag> {
        if self.wahl.is_empty() {
            return None;
        }
        ui.label(txt(match self.wahl.len() {
            1 => "Angabe für 1 Bauteil".to_owned(),
            n => format!("Angabe für {n} Bauteile"),
        }));
        let (enter, esc) = self.eingabe.felder(ui);
        if esc {
            self.eingabe = Eingabe::default();
            self.bestaetigung = None;
            return None;
        }
        let auftrag = self.eingabe.auftrag(self.wahl.iter().cloned().collect());
        let vorschau = auftrag.vorschau(teile, &book.tragangaben);
        match &vorschau {
            Ok(v) => {
                ui.label(txt(format!("Vorher: {}", v.vorher.text())));
                ui.label(txt(format!("Nachher: {}", v.nachher.text())));
            }
            Err(_)
                if self.eingabe.wahl == super::ansicht::Wahl::Ungeklaert
                    && self.wahl.iter().all(|k| book.tragangaben.zu(k).is_none()) =>
            {
                ui.label(txt("Rolle wählen, dann Quelle und Stand ergänzen.").color(SUB));
            }
            Err(e) => {
                ui.label(txt(e.as_str()).color(RED));
            }
        }
        // Eine Bestätigung gilt ausschließlich für die sichtbaren bisherigen Angaben.
        let vorher: Vec<_> = self.wahl.iter().filter_map(|key| book.tragangaben.zu(key).cloned()).collect();
        let belegt = vorher.len();
        if !self.bestaetigung.as_ref().is_some_and(|(a, alt)| a == &auftrag && alt == &vorher) {
            self.bestaetigung = None;
        }
        if belegt > 0 {
            let mut ok = self.bestaetigung.is_some();
            if ui.checkbox(&mut ok, format!("{belegt} vorhandene Angaben ersetzen oder lösen")).changed() {
                self.bestaetigung = ok.then(|| (auftrag.clone(), vorher));
            }
        }
        let frei = vorschau.is_ok() && (belegt == 0 || self.bestaetigung.is_some());
        (ui.add_enabled(frei, Button::new("Tragangaben übernehmen")).clicked() || (enter && frei)).then_some(auftrag)
    }

    /// Eine Zeile. `true`, wenn der Sprung gewünscht ist.
    fn zeile(&mut self, ui: &mut Ui, book: &Book, t: &Bauteil) -> bool {
        let angabe = book.tragangaben.zu(&t.key);
        let geplant = if t.geplant && angabe.is_none() { " · tragend geplant, ohne Beleg" } else { "" };
        let mut text = format!("{} · {} · {}{geplant}", book.level_name(t.ebene), t.titel, titel(angabe));
        if let Ziel::Wand(id) = t.ziel {
            let typ = book.types.label(id).unwrap_or_else(|| "ohne Typbindung".into());
            text += &format!(" · {typ} · {}", wandkern(book, id));
        }
        if let Some(a) = angabe {
            text += &format!(" · {}", a.herkunft());
        }
        ui.horizontal(|ui| {
            ui.set_height(ZEILE);
            // Schmale Fenster kürzen den Text, der Hinweis zeigt ihn ganz.
            ui.style_mut().wrap_mode = Some(TextWrapMode::Truncate);
            let aktiv = self.fokus.as_ref() == Some(&t.key);
            let zeigen = ui.selectable_label(aktiv, if aktiv { "Im Plan" } else { "Zeigen" }).clicked();
            let mut an = self.wahl.contains(&t.key);
            let r = ui.checkbox(&mut an, text.as_str());
            if r.changed() {
                self.hinweis = None;
                self.bestaetigung = None;
                if an {
                    self.wahl.insert(t.key.clone());
                } else {
                    self.wahl.remove(&t.key);
                }
            }
            let mut hinweis = text.clone();
            if let Some(s) = &t.stab {
                hinweis += &format!("\n{}", s.text()); // BIM-36
            }
            r.on_hover_text(hinweis);
            zeigen
        })
        .inner
    }
}

#[test]
fn cae_w42_projektwechsel_verwirft_sammelauftrag() {
    let p = crate::tragangaben::tests::rohbau();
    let mut liste = Liste::default();
    let key = super::wand(&p.book, 1);
    liste.befund(&p.book, [3, 3], "Tragfunktion".into(), vec![key.clone()]);
    liste.wahl.insert(key.clone());
    liste.eingabe.quelle = "Prüfplan".into();
    liste.bestaetigung = Some((liste.eingabe.auftrag(vec![key.clone()]), vec![]));
    let mut anderes = p.book.clone();
    anderes.meta.uid.push_str("-anderes-projekt");
    liste.fokus(Some(key), &anderes, [3, 3]);
    assert!(liste.wahl.is_empty() && liste.bestaetigung.is_none());
    assert!(liste.ursache.is_none() && liste.eingabe.quelle.is_empty());
}
