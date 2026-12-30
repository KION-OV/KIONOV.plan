//! Arbeitsbereich „Übergabepakete“: Zweck wählen, Blätter und Kostenstand
//! festlegen, prüfen und ausgeben. Ein erhaltenes Paket lässt sich hier ohne
//! das Ursprungsprojekt prüfen.
//!
//! Die Zusammenstellung ist ein [`Vorgang`] und ein Schritt im Verlauf. Prüfen
//! rechnet nur auf Klick, das Ergebnis gilt für den gezeigten Planstand.
use super::empfang::Befund;
use super::entfall::{self, Fach};
use super::pruefung::{Ergebnis, Ort};
use super::*;
use crate::app::{bold, sem, txt, EDGE, HAUPT, INK, PAPER, RED, TEAL, WARNUNG, WHITE};
use crate::einstieg::Action;
use crate::kostenfortschreibung::angaben::tag;
use crate::tragwerksstand::Bestaetigung;
use eframe::egui::*;

type Stand = ([u64; 2], Zweck);

/// Angefangene Begründung, warum ein Fach entfällt.
#[derive(Default)]
struct Begruendung {
    fach: Option<Fach>,
    grund: String,
    person: String,
}

#[derive(Default)]
pub(crate) struct Editor {
    pub open: bool,
    zweck: Zweck,
    /// Zusammenstellung, wie sie aus dem Projekt kam, und ihr Planstand.
    geladen: Option<(Stand, Zusammenstellung)>,
    entwurf: Zusammenstellung,
    ergebnis: Option<(Stand, R<Ergebnis>)>,
    person: String,
    begruendung: Begruendung,
    empfangen: Option<R<Befund>>,
    fehler: String,
    meldung: String,
    /// Planstand nach dem letzten Schritt aus diesem Bereich.
    letzter: Option<[u64; 2]>,
}
impl Editor {
    /// Eingaben, die noch nicht übernommen sind.
    pub fn pending(&self) -> bool {
        self.offen().is_err()
    }
    fn geaendert(&self) -> bool {
        self.open && self.geladen.as_ref().is_some_and(|g| g.1 != self.entwurf)
    }
    /// Meldung, solange eine Eingabe noch offen ist.
    fn offen(&self) -> R<()> {
        let b = &self.begruendung;
        if self.geaendert() {
            Err("Zuerst die Zusammenstellung übernehmen oder verwerfen.".into())
        } else if self.open && b.fach.is_some() && !b.grund.trim().is_empty() {
            Err("Zuerst die Begründung eintragen oder abbrechen.".into())
        } else {
            Ok(())
        }
    }
}

enum Tat {
    Zweck(Zweck),
    Uebernehmen,
    Verwerfen,
    Pruefen,
    Entfallen(Bestaetigung),
    Verlangen(Fach, Bestaetigung),
    Ausgeben(Bestaetigung),
    Hin(Ort),
    Empfangen,
    EmpfangZu,
    Oeffnen(std::path::PathBuf),
    Zurueck,
    Schliessen,
}

fn knopf(text: &str, haupt: bool) -> Button<'static> {
    Button::new(bold(text, 13.).color(if haupt { WHITE } else { INK }))
        .fill(if haupt { HAUPT } else { PAPER })
        .min_size(vec2(0., 36.))
        .corner_radius(9)
}

impl Plan {
    fn uebergabe_revision(&self) -> [u64; 2] {
        [self.revision.epoch(), self.revision.current()]
    }
    pub(crate) fn uebergabe_oeffnen(&mut self) {
        if self.uebergabe.open {
            return;
        }
        if self.tech.pending() || self.proposal.is_some() {
            self.note("Zuerst die Planvorschau abschließen.", true);
            return;
        }
        self.uebergabe.open = true;
    }
    /// Übernimmt einen geänderten Planstand, solange nichts eingegeben ist.
    fn uebergabe_laden(&self, e: &mut Editor) {
        let stand = (self.uebergabe_revision(), e.zweck);
        if e.geaendert() || e.geladen.as_ref().is_some_and(|g| g.0 == stand) {
            return;
        }
        let z = self.book.uebergaben.pakete.get(&e.zweck).cloned().unwrap_or_else(|| Zusammenstellung {
            blaetter: vorschlag(e.zweck, &self.book.sheets.blattwahl()),
            kostenstand: kostenstaende(&self.book).first().map(|s| s.name.clone()).unwrap_or_default(),
            entfallen: BTreeMap::new(),
        });
        e.entwurf = z.clone();
        e.geladen = Some((stand, z));
    }
    fn uebergabe_tat(&mut self, e: &mut Editor, tat: Tat) -> R<()> {
        e.fehler.clear();
        e.meldung.clear();
        match tat {
            Tat::Zweck(z) => {
                e.offen()?;
                e.zweck = z;
                e.begruendung = Begruendung::default();
            }
            Tat::Uebernehmen => {
                let Zusammenstellung { blaetter, kostenstand, .. } = e.entwurf.clone();
                if blaetter.is_empty() {
                    return Err("Bitte mindestens ein Blatt wählen.".into());
                }
                Vorgang::Zusammenstellen { zweck: e.zweck, blaetter, kostenstand }.ausfuehren(self)?;
                e.geladen = None;
                e.letzter = Some(self.uebergabe_revision());
                if e.begruendung.fach.is_some() {
                    self.uebergabe_pruefen(e); // Die angefangene Begründung bleibt sichtbar.
                }
            }
            Tat::Verwerfen => e.geladen = None,
            Tat::Pruefen => self.uebergabe_pruefen(e),
            Tat::Entfallen(klick) => {
                let b = &e.begruendung;
                let fach = b.fach.ok_or("Kein Fach gewählt.")?;
                entfall::eintragen(self, e.zweck, fach, &b.grund, &b.person, klick)?;
                e.letzter = Some(self.uebergabe_revision());
                self.uebergabe_pruefen(e);
            }
            Tat::Verlangen(fach, klick) => {
                e.offen()?;
                entfall::zuruecknehmen(self, e.zweck, fach, klick)?;
                e.letzter = Some(self.uebergabe_revision());
                self.uebergabe_pruefen(e);
            }
            Tat::Ausgeben(klick) => {
                crate::planbuch::uebergabe::person(&e.person)?;
                let a = self.book.sheets.letzte_ausgabe()?;
                let titel = format!("Ordner von Ausgabe {:02} des Planbuchs wählen", a.nummer);
                let Some(quelle) = rfd::FileDialog::new().set_title(titel).pick_folder() else { return Ok(()) };
                let Some(ziel) = rfd::FileDialog::new().set_title("Zielordner für das Übergabepaket wählen").pick_folder() else { return Ok(()) };
                let pfad = paket::ausgeben(self, e.zweck, &e.person, &quelle, &ziel, klick)?;
                e.letzter = Some(self.uebergabe_revision());
                e.meldung = format!("Ausgegeben und geprüft · {}", pfad.display());
            }
            Tat::Hin(_) | Tat::Oeffnen(_) if e.pending() => return e.offen(),
            Tat::Hin(ort) => {
                *e = Editor { zweck: e.zweck, ..Editor::default() };
                self.uebergabe_ort(ort);
            }
            Tat::Oeffnen(pfad) => {
                *e = Editor::default();
                self.request_path(pfad);
            }
            Tat::Empfangen => {
                if let Some(d) = rfd::FileDialog::new().set_title("Ordner des Übergabepakets wählen").pick_folder() {
                    e.empfangen = Some(empfang::pruefen(&d));
                }
            }
            Tat::EmpfangZu => e.empfangen = None,
            Tat::Zurueck => {
                self.history(false);
                e.letzter = None;
            }
            Tat::Schliessen => {}
        }
        Ok(())
    }
    /// Eine angefangene Begründung bleibt nur, solange das Fach noch fehlt.
    fn uebergabe_pruefen(&self, e: &mut Editor) {
        let r = pruefung::pruefen(&self.doc, &self.book, e.zweck);
        let fach = e.begruendung.fach;
        if !r.as_ref().is_ok_and(|r| r.punkte.iter().any(|p| p.entfaellt.is_some() && p.entfaellt == fach)) {
            e.begruendung = Begruendung::default();
        }
        e.ergebnis = Some(((self.uebergabe_revision(), e.zweck), r));
    }
    fn uebergabe_ort(&mut self, ort: Ort) {
        match ort {
            Ort::Hier => {}
            Ort::Planbuch => self.run_entry_action(Action::Sheets),
            Ort::Kosten => self.run_entry_action(Action::Fortschreibung),
            Ort::Tragwerk => self.run_entry_action(Action::Tragwerk),
            Ort::Grundstueck => {
                let ansicht = crate::grundstueck::dialog::Ansicht::neu(self);
                self.grundstueck_zeigen(ansicht)
            }
            Ort::Durchbrueche => {
                self.kollision_oeffnen(None);
                self.kollision.durchbruch.offen = self.kollision.open;
            }
            Ort::Detail(id) => self.anschlussdetail_oeffnen(id),
        }
    }

    /// Einmal je Bild.
    pub(crate) fn uebergabe_ui(&mut self, c: &Context) {
        if !self.uebergabe.open {
            return;
        }
        let mut e = std::mem::take(&mut self.uebergabe);
        self.uebergabe_laden(&mut e);
        let id = Id::new("uebergabepakete");
        let revision = self.uebergabe_revision();
        let zurueck = !e.pending() && e.letzter == Some(revision);
        let (w, h) = (crate::bereich::breite(c, 600.), crate::bereich::hoehe(c, id, 110., 320.));
        let book = &self.book;
        let antwort = crate::bereich::show(c, id, |ui| {
            ui.set_width(w);
            inhalt(ui, c, book, vec2(w, h), revision, zurueck, &mut e)
        });
        let ende = antwort.should_close();
        let mut tat = antwort.inner;
        if zurueck && !self.entry.open && !c.wants_keyboard_input() && c.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Z)) {
            tat = Some(Tat::Zurueck);
        }
        let zu = ende || matches!(tat, Some(Tat::Schliessen));
        if let Some(t) = tat {
            if let Err(f) = self.uebergabe_tat(&mut e, t) {
                e.fehler = f;
            }
        }
        if zu {
            if let Err(t) = e.offen() {
                e.fehler = t;
            } else {
                *e = Editor::default();
            }
        }
        self.uebergabe = e;
    }
}

fn inhalt(ui: &mut Ui, c: &Context, book: &Book, g: Vec2, revision: [u64; 2], zurueck: bool, e: &mut Editor) -> Option<Tat> {
    const SPALTE: f32 = 400.;
    let mut tat = None;
    ui.horizontal(|ui| {
        ui.label(crate::bereich::titel(c, "Übergabepakete"));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui.add(knopf("Schließen", false)).clicked() {
                tat = Some(Tat::Schliessen);
            }
            if zurueck && ui.add(knopf("Rückgängig", false)).on_hover_text("Letzten Schritt aus diesem Bereich zurücknehmen (Strg+Z)").clicked() {
                tat = Some(Tat::Zurueck);
            }
            let hilfe = "Ein erhaltenes Paket gegen sein Verzeichnis prüfen. Das eigene Projekt bleibt unverändert.";
            if e.empfangen.is_none() && ui.add(knopf("Paket öffnen und prüfen …", false)).on_hover_text(hilfe).clicked() {
                tat = Some(Tat::Empfangen);
            }
        });
    });
    ui.separator();
    let rollen = |ui: &mut Ui, name: &str, groesse: Vec2, add: &mut dyn FnMut(&mut Ui) -> Option<Tat>| {
        ui.allocate_ui_with_layout(groesse, Layout::top_down(Align::Min), |ui| {
            ui.set_width(groesse.x);
            let r = ScrollArea::vertical().id_salt(("uebergabe", name)).max_height(groesse.y).auto_shrink([false, false]);
            r.show(ui, |ui| add(ui)).inner
        })
        .inner
    };
    let neu = if let Some(b) = &e.empfangen {
        rollen(ui, "empfang", g, &mut |ui| empfangen(ui, b))
    } else if g.x < 860. {
        // Schmal steht alles untereinander und rollt gemeinsam.
        rollen(ui, "alles", g, &mut |ui| {
            let a = auswahl(ui, book, e);
            ui.add_space(16.);
            pruefen(ui, book, revision, e).or(a)
        })
    } else {
        ui.horizontal_top(|ui| {
            let links = vec2(g.x - SPALTE - 32., g.y);
            let a = rollen(ui, "auswahl", links, &mut |ui| auswahl(ui, book, e));
            ui.add_space(12.);
            rollen(ui, "pruefung", vec2(SPALTE, g.y), &mut |ui| pruefen(ui, book, revision, e)).or(a)
        })
        .inner
    };
    if !e.fehler.is_empty() {
        ui.label(RichText::new(e.fehler.as_str()).size(14.).color(RED));
    } else if !e.meldung.is_empty() {
        ui.label(RichText::new(e.meldung.as_str()).size(14.).color(TEAL));
    }
    tat.or(neu)
}

/// Zweck, Blätter und Kostenstand.
fn auswahl(ui: &mut Ui, book: &Book, e: &mut Editor) -> Option<Tat> {
    let mut tat = None;
    ui.horizontal_wrapped(|ui| {
        for z in Zweck::ALLE {
            if ui.add_sized(vec2(130., 36.), SelectableLabel::new(e.zweck == z, bold(z.titel(), 14.))).clicked() && e.zweck != z {
                tat = Some(Tat::Zweck(z));
            }
        }
    });
    ui.add_space(8.);
    let blaetter = book.sheets.blattwahl();
    ui.horizontal(|ui| {
        ui.label(bold("Blätter", 16.));
        ui.label(txt(format!("{} von {} gewählt", e.entwurf.blaetter.len(), blaetter.len())));
    });
    if blaetter.is_empty() {
        ui.label(txt("Das Planbuch hat noch keine Blätter."));
    }
    for b in &blaetter {
        let mut an = e.entwurf.blaetter.contains(&b.nr);
        let art = if b.ausfuehrung { "Ausführungsplan" } else { "Entwurf" };
        let text = format!("{} · {} · Index {} · {art}", b.nr, b.name, b.index);
        if ui.checkbox(&mut an, RichText::new(text).size(13.).color(INK)).changed() {
            e.entwurf.blaetter.retain(|nr| *nr != b.nr);
            if an {
                e.entwurf.blaetter.push(b.nr.clone());
                let ort = |nr: &String| blaetter.iter().position(|x| x.nr == *nr);
                e.entwurf.blaetter.sort_by_key(ort);
            }
        }
    }
    // Ein gewähltes Blatt, das es nicht mehr gibt, muss sich abwählen lassen.
    let weg: Vec<String> = e.entwurf.blaetter.iter().filter(|nr| !blaetter.iter().any(|b| b.nr == **nr)).cloned().collect();
    for nr in weg {
        ui.horizontal(|ui| {
            ui.label(txt(format!("{nr} · nicht mehr im Planbuch")).color(WARNUNG));
            if ui.button("Entfernen").clicked() {
                e.entwurf.blaetter.retain(|x| *x != nr);
            }
        });
    }
    ui.add_space(12.);
    ui.label(bold("Kostenstand", 16.));
    let staende = kostenstaende(book);
    if staende.is_empty() {
        ui.label(txt("Noch kein Stand festgehalten. Ein Stand hält Mengen und Beträge eines Tages fest."));
        if ui.button("Kostenfortschreibung öffnen").clicked() {
            tat = Some(Tat::Hin(Ort::Kosten));
        }
    } else {
        let jetzt = if e.entwurf.kostenstand.is_empty() { "Stand wählen".to_owned() } else { e.entwurf.kostenstand.clone() };
        ComboBox::from_id_salt("uebergabe-kosten").width(300.).selected_text(jetzt).show_ui(ui, |ui| {
            for s in staende {
                ui.selectable_value(&mut e.entwurf.kostenstand, s.name.clone(), format!("{} · {}", s.name, tag(&s.datum)));
            }
        });
    }
    tat
}

/// Prüfung, Ausgabe und Register. Es gibt immer nur einen nächsten Schritt.
fn pruefen(ui: &mut Ui, book: &Book, revision: [u64; 2], e: &mut Editor) -> Option<Tat> {
    let mut tat = None;
    ui.label(bold(format!("Paket {}", e.zweck.titel()), 16.));
    let gespeichert = book.uebergaben.pakete.get(&e.zweck);
    let ergebnis = e.ergebnis.as_ref().filter(|r| r.0 == (revision, e.zweck));
    if gespeichert != Some(&e.entwurf) {
        ui.label(txt("Blätter und Kostenstand wählen und übernehmen. Danach prüft PLAN, ob alles zum selben Stand gehört."));
        ui.add_space(8.);
        ui.horizontal(|ui| {
            if ui.add(knopf("Zusammenstellung übernehmen", true)).clicked() {
                tat = Some(Tat::Uebernehmen);
            }
            if e.geaendert() && ui.add(knopf("Verwerfen", false)).clicked() {
                tat = Some(Tat::Verwerfen);
            }
        });
    } else if let Some((_, r)) = ergebnis {
        tat = entfallene(ui, &e.entwurf);
        match r {
            Err(t) => {
                ui.label(RichText::new(t.as_str()).size(14.).color(RED));
            }
            Ok(r) if !r.punkte.is_empty() => {
                let n = r.punkte.len();
                let t = if n == 1 { "Ein Punkt verhindert die Ausgabe".to_owned() } else { format!("{n} Punkte verhindern die Ausgabe") };
                ui.label(bold(t, 14.).color(WARNUNG));
                tat = punkte(ui, r, &mut e.begruendung).or(tat);
            }
            Ok(r) => {
                ui.label(bold("Alles gehört zum selben Stand", 14.).color(TEAL));
                ui.label(txt("Die Prüfung vergleicht Stände und Freigaben. Sie ersetzt keine fachliche Abnahme."));
                for f in &r.freigaben {
                    ui.label(txt(format!("{} · {} · {}, {}", f.bereich, f.gegenstand, f.person, tag(&f.datum))));
                }
                for h in &r.hinweise {
                    ui.label(txt(h).color(WARNUNG));
                }
                ui.add_space(8.);
                ui.label(txt("Geprüft und ausgegeben von"));
                let feld = TextEdit::singleline(&mut e.person).hint_text("Vor- und Nachname").font(sem(13.)).text_color(INK).margin(Margin::symmetric(8, 6));
                let antwort = ui.add_sized(vec2(ui.available_width().min(300.), 32.), feld);
                antwort.widget_info(|| WidgetInfo::labeled(WidgetType::TextEdit, true, "Geprüft und ausgegeben von"));
                ui.add_space(6.);
                let b = ui.add_enabled(!e.person.trim().is_empty(), knopf("Paket ausgeben …", true));
                let b = b.on_hover_text("Zuerst den Ordner der Planbuch-Ausgabe wählen, danach den Zielordner").on_disabled_hover_text("Zuerst den Namen eingeben");
                if let Some(k) = Bestaetigung::klick(&b) {
                    tat = Some(Tat::Ausgeben(k));
                }
            }
        }
    } else {
        tat = entfallene(ui, &e.entwurf);
        ui.label(txt("PLAN vergleicht Blätter, Bauteile, Mengen und Kosten mit der letzten Ausgabe des Planbuchs und prüft die Freigaben der Fächer."));
        ui.add_space(8.);
        if ui.add(knopf("Paket prüfen", true)).clicked() {
            tat = Some(Tat::Pruefen);
        }
    }
    let register: Vec<&Eintrag> = book.uebergaben.register.iter().rev().filter(|x| x.zweck == e.zweck).collect();
    if !register.is_empty() {
        ui.add_space(16.);
        ui.label(bold("Ausgegeben", 16.));
        for x in register {
            let t = format!("Paket {:02} · {} · Ausgabe {:02} des Planbuchs · {}", x.nummer, tag(&x.datum), x.ausgabe, x.person);
            ui.label(txt(t));
            summe(ui, &x.manifest);
        }
    }
    tat
}
/// Entfallene Fächer mit Begründung. Jedes lässt sich wieder verlangen.
fn entfallene(ui: &mut Ui, z: &Zusammenstellung) -> Option<Tat> {
    let mut tat = None;
    for x in entfall::angaben(z) {
        ui.push_id(("entfallen", x.fach.titel()), |ui| {
            ui.label(bold(format!("{} entfällt", x.fach.titel()), 14.));
            ui.label(RichText::new(x.grund.as_str()).size(13.).color(INK));
            ui.label(txt(format!("{}, {}", x.person, tag(&x.datum))));
            let b = ui.button("Wieder verlangen").on_hover_text("Das Paket braucht dann wieder eine Freigabe dieses Fachs");
            if let Some(k) = Bestaetigung::klick(&b) {
                tat = Some(Tat::Verlangen(x.fach, k));
            }
            ui.add_space(10.);
        });
    }
    tat
}
/// Begründung und Name. Erst der Klick auf „… entfällt“ trägt beides ein.
fn begruenden(ui: &mut Ui, fach: Fach, b: &mut Begruendung) -> Option<Tat> {
    if b.fach != Some(fach) {
        let hilfe = "Nur wenn dieses Fach im Projekt nicht vorkommt. Die Begründung steht mit Namen und Datum im Paket.";
        if ui.button("Entfällt mit Begründung …").on_hover_text(hilfe).clicked() {
            *b = Begruendung { fach: Some(fach), ..Begruendung::default() };
        }
        return None;
    }
    let mut tat = None;
    let breite = ui.available_width().min(380.);
    let feld = |ui: &mut Ui, name: &str, hinweis: &str, text: &mut String, zeilen: usize| {
        ui.label(txt(name));
        let t = if zeilen > 1 { TextEdit::multiline(text).desired_rows(zeilen).char_limit(entfall::GRUND) } else { TextEdit::singleline(text) };
        let r = ui.add(t.hint_text(hinweis).font(sem(13.)).text_color(INK).margin(Margin::symmetric(8, 6)).desired_width(breite));
        r.widget_info(|| WidgetInfo::labeled(WidgetType::TextEdit, true, name));
    };
    ui.add_space(6.);
    let frage = format!("Warum entfällt das Fach {}?", fach.titel());
    let beispiel = match fach {
        Fach::Tragwerk => "Zum Beispiel: Umbau ohne Eingriff in tragende Bauteile",
        Fach::Hauslage => "Zum Beispiel: Umbau im Bestand, die Lage bleibt gleich",
    };
    feld(ui, &frage, beispiel, &mut b.grund, 3);
    feld(ui, "Entschieden von", "Vor- und Nachname", &mut b.person, 1);
    ui.add_space(6.);
    let mut zu = false;
    ui.horizontal(|ui| {
        let gut = !b.grund.trim().is_empty() && !b.person.trim().is_empty();
        let r = ui.add_enabled(gut, knopf(&format!("{} entfällt", fach.titel()), true));
        if let Some(k) = Bestaetigung::klick(&r.on_disabled_hover_text("Zuerst Begründung und Namen eingeben")) {
            tat = Some(Tat::Entfallen(k));
        }
        zu = ui.add(knopf("Abbrechen", false)).clicked();
    });
    if zu {
        *b = Begruendung::default();
    }
    tat
}
fn punkte(ui: &mut Ui, r: &Ergebnis, b: &mut Begruendung) -> Option<Tat> {
    let mut tat = None;
    for (i, p) in r.punkte.iter().enumerate() {
        ui.push_id(i, |ui| {
            ui.add_space(6.);
            ui.label(txt(p.art.titel()).color(WARNUNG));
            ui.label(RichText::new(p.text.as_str()).size(13.).color(INK));
            ui.label(txt(p.ort.weg()));
            if p.ort != Ort::Hier && ui.button("Dort öffnen").clicked() {
                tat = Some(Tat::Hin(p.ort));
            }
            if let Some(fach) = p.entfaellt {
                tat = begruenden(ui, fach, b).or(tat.take());
            }
        });
    }
    tat
}
/// Prüfsumme in voller Länge zum Vergleichen und Kopieren.
fn summe(ui: &mut Ui, t: &str) {
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new(t).monospace().size(11.).color(INK));
        if ui.small_button("Kopieren").on_hover_text("Prüfsumme von Manifest.json kopieren").clicked() {
            ui.ctx().copy_text(t.to_owned());
        }
    });
}

/// Ergebnis der Prüfung eines erhaltenen Pakets.
fn empfangen(ui: &mut Ui, b: &R<Befund>) -> Option<Tat> {
    let mut tat = None;
    match b {
        Err(t) => {
            ui.label(bold("Das Paket lässt sich nicht prüfen", 16.));
            ui.label(RichText::new(t.as_str()).size(14.).color(RED));
        }
        Ok(b) => {
            let m = &b.manifest;
            ui.label(bold(format!("Paket {} · {}", m.zweck.titel(), m.projekt.name), 16.));
            ui.label(txt(b.ordner.display().to_string()));
            ui.add_space(6.);
            if b.fehler.is_empty() {
                ui.label(bold(format!("Vollständig und unverändert, {} Dateien geprüft", m.dateien.len()), 14.).color(TEAL));
            } else {
                ui.label(bold("Das Paket ist nicht verwendbar. Bitte neu anfordern.", 14.).color(RED));
                for t in &b.fehler {
                    ui.label(RichText::new(t.as_str()).size(13.).color(RED));
                }
            }
            for t in &b.hinweise {
                ui.label(txt(t).color(WARNUNG));
            }
            ui.add_space(8.);
            ui.label(txt("Prüfsumme des Verzeichnisses. Bitte mit der Angabe des Absenders vergleichen."));
            summe(ui, &b.summe);
            ui.add_space(8.);
            ui.label(txt(format!("Ausgegeben von {} am {}, Ausgabe {:02} des Planbuchs", m.geprueft, tag(&m.datum), m.ausgabe.nummer)));
            ui.separator();
            for x in &m.blaetter {
                ui.label(RichText::new(format!("{} · {} · Index {}", x.nr, x.name, x.index)).size(13.).color(INK));
                ui.label(txt(format!("Geprüft von {} am {}", x.geprueft, tag(&x.datum))));
            }
            ui.painter().hline(ui.max_rect().x_range(), ui.cursor().top() + 4., Stroke::new(1f32, EDGE));
            ui.add_space(10.);
            ui.label(txt(format!("Kostenstand „{}“ vom {}", m.kosten.stand, tag(&m.kosten.datum))));
            for f in &m.freigaben {
                ui.label(txt(format!("{} · {} · {}, {}", f.bereich, f.gegenstand, f.person, tag(&f.datum))));
            }
            for x in &m.entfallen {
                ui.label(txt(format!("Entfällt: {}", x.text())).color(WARNUNG));
            }
        }
    }
    ui.add_space(10.);
    ui.horizontal(|ui| {
        let projekt = b.as_ref().ok().and_then(Befund::projekt);
        if let Some(pfad) = projekt {
            let hilfe = "Öffnet die Projektkopie als Import. Das Paket bleibt unverändert.";
            if ui.add(knopf("Projektkopie öffnen", true)).on_hover_text(hilfe).clicked() {
                tat = Some(Tat::Oeffnen(pfad));
            }
        }
        if ui.add(knopf("Anderes Paket …", false)).clicked() {
            tat = Some(Tat::Empfangen);
        }
        if ui.add(knopf("Zurück", false)).clicked() {
            tat = Some(Tat::EmpfangZu);
        }
    });
    tat
}

#[cfg(test)]
impl Plan {
    /// Ein Bild des Bereichs ohne echten Bildschirm.
    pub(super) fn uebergabe_bild(&mut self, c: &Context, breite: f32) -> FullOutput {
        let raw = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(breite, 800.))), ..Default::default() };
        c.run(raw, |c| self.uebergabe_ui(c))
    }
    pub(super) fn uebergabe_schritt(&mut self, was: &str) -> R<()> {
        let mut e = std::mem::take(&mut self.uebergabe);
        self.uebergabe_laden(&mut e);
        let tat = match was {
            "uebernehmen" => Tat::Uebernehmen,
            "pruefen" => Tat::Pruefen,
            "ausfuehrung" => Tat::Zweck(Zweck::Ausfuehrung),
            _ => Tat::Verwerfen,
        };
        let r = self.uebergabe_tat(&mut e, tat);
        self.uebergabe = e;
        r
    }
    pub(super) fn uebergabe_zeigen(&mut self, b: R<Befund>) {
        self.uebergabe.empfangen = Some(b);
    }
}
