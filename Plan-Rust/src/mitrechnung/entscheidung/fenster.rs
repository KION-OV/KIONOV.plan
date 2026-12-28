//! Arbeitsbereich „Entscheidungen“ und die Zeile zur Wirkung über den
//! Kennzahlen. Vor jeder Übernahme steht eine Vorschau, geändert wird erst mit
//! „Übernehmen“. Strg+Z nimmt den Schritt zurück.
use super::{
    begriffe,
    lauf::Lauf,
    rat::{self, Rat},
    schritt::{gesamt, Verfolger},
    tabelle::{self, Spalte, Zeile, Zelle},
    vergleich::{Gesamtstand, Lage, Urteil, Vergleich, FAECHER},
    vorgang::Vorgang,
    R,
};
use crate::{
    app::*,
    detail::Book,
    einstieg::Action,
    kern::Doc,
    mitrechnung::{dienst::Dienst, Guete, Rechner},
    phasen::varianten::{self, Variante},
};
use eframe::egui::*;
use std::{collections::BTreeMap, sync::Arc};

/// Neben dem aktuellen Entwurf. Mehr Spalten lassen sich nicht mehr überblicken.
const VARIANTEN: usize = 3;
/// Die einfache Darstellung zeigt nur die wirksamsten Vorschläge.
const RAETE_EINFACH: usize = 3;
const HINWEISE: usize = 8;
const ENTWURF: &str = "Aktueller Entwurf";
const KEIN_ERGEBNIS: &str = "Die Rechnung endete ohne Ergebnis.";

pub(crate) struct Entscheidungen {
    pub open: bool,
    /// Alle Werte mit Grundlage statt nur der Hauptwerte.
    pub fachlich: bool,
    pub(super) verfolger: Verfolger,
    pub(super) rechner: Vec<Arc<dyn Rechner>>,
    /// Gewählte Varianten. `None` heißt: die zuletzt gemerkten.
    gewaehlt: Option<Vec<u32>>,
    /// Bezugsspalte, 0 ist der aktuelle Entwurf.
    bezug: u32,
    name: String,
    /// Modellstand, zu dem Ergebnisse, Vorschläge und Vorschau gehören.
    stand: Option<[u64; 2]>,
    variantenlauf: Option<(Vec<u32>, Lauf)>,
    pub(super) ergebnisse: BTreeMap<u32, R<Gesamtstand>>,
    ratlauf: Option<Lauf>,
    pub(super) raete: Vec<Rat>,
    pub(super) raete_fertig: bool,
    pub(super) vorschau: Option<Vorgang>,
    fehler: String,
    /// Planstand nach dem letzten Schritt aus diesem Bereich.
    letzter: Option<[u64; 2]>,
}
impl Default for Entscheidungen {
    fn default() -> Self {
        Self::mit(crate::mitrechnung::rechner())
    }
}
impl Entscheidungen {
    pub(super) fn mit(rechner: Vec<Arc<dyn Rechner>>) -> Self {
        Self {
            open: false,
            fachlich: false,
            verfolger: Verfolger::default(),
            rechner,
            gewaehlt: None,
            bezug: 0,
            name: String::new(),
            stand: None,
            variantenlauf: None,
            ergebnisse: BTreeMap::new(),
            ratlauf: None,
            raete: Vec::new(),
            raete_fertig: false,
            vorschau: None,
            fehler: String::new(),
            letzter: None,
        }
    }
    /// Anderes Projekt: Nichts Früheres bleibt sichtbar. Darstellung und
    /// Rechner bleiben.
    pub(crate) fn zuruecksetzen(&mut self) {
        let rechner = std::mem::take(&mut self.rechner);
        *self = Self { fachlich: self.fachlich, ..Self::mit(rechner) };
    }
    /// Gezeigte Varianten. Sicherungen erscheinen nur auf Wunsch.
    pub(super) fn auswahl(&self, book: &Book) -> Vec<u32> {
        let alle = varianten::liste(book);
        match &self.gewaehlt {
            Some(v) => v.iter().copied().filter(|n| alle.iter().any(|a| a.nummer == *n)).collect(),
            None => {
                let v: Vec<u32> = alle.iter().filter(|a| !a.sicherung).map(|a| a.nummer).collect();
                v[v.len().saturating_sub(VARIANTEN)..].to_vec()
            }
        }
    }
    fn waehlen(&mut self, book: &Book, nummer: u32) {
        let mut v = self.auswahl(book);
        match v.iter().position(|n| *n == nummer) {
            Some(i) => {
                v.remove(i);
            }
            None if v.len() < VARIANTEN => v.push(nummer),
            None => return,
        }
        if self.bezug != 0 && !v.contains(&self.bezug) {
            self.bezug = 0;
        }
        self.gewaehlt = Some(v);
    }
    fn ruhen(&mut self) {
        (self.variantenlauf, self.ratlauf, self.stand) = (None, None, None);
    }
    /// Varianten und Vorschläge rechnen nacheinander und erst, wenn der
    /// aktuelle Entwurf fertig ist. So bleibt das Mitlaufen schnell.
    fn rechnen(&mut self, book: &Book, revision: [u64; 2], linked: bool, c: Option<&Context>) {
        if self.stand != Some(revision) {
            self.ruhen();
            self.stand = Some(revision);
            self.ergebnisse.clear();
            self.raete.clear();
            self.raete_fertig = false;
            self.vorschau = None;
        }
        let Some(heute) = self.verfolger.heute(revision).cloned() else { return };
        if let Some((angefragt, mut l)) = self.variantenlauf.take() {
            for (v, g) in l.abholen() {
                if let Vorgang::Uebernehmen { variante } = v {
                    self.ergebnisse.insert(variante, g);
                }
            }
            if l.fertig {
                for n in angefragt {
                    self.ergebnisse.entry(n).or_insert_with(|| Err(KEIN_ERGEBNIS.into()));
                }
            } else {
                self.variantenlauf = Some((angefragt, l));
            }
        }
        if let Some(mut l) = self.ratlauf.take() {
            for (v, g) in l.abholen() {
                // Was sich nicht bauen lässt, ist kein Vorschlag.
                if let Some(r) = g.ok().and_then(|g| rat::bewerten(v, &heute.ergebnis, &g)) {
                    self.raete.push(r);
                }
            }
            rat::ordnen(&mut self.raete);
            if l.fertig {
                self.raete_fertig = true;
            } else {
                self.ratlauf = Some(l);
            }
        }
        if self.variantenlauf.is_none() {
            let fehlt: Vec<u32> =
                self.auswahl(book).into_iter().filter(|n| !self.ergebnisse.contains_key(n)).collect();
            if !fehlt.is_empty() {
                let v = fehlt.iter().map(|n| Vorgang::Uebernehmen { variante: *n }).collect();
                match Lauf::starten(heute.modell.clone(), linked, v, self.rechner.clone(), c.cloned()) {
                    Ok(l) => self.variantenlauf = Some((fehlt, l)),
                    Err(e) => {
                        for n in fehlt {
                            self.ergebnisse.insert(n, Err(e.clone()));
                        }
                    }
                }
                return;
            }
            if self.ratlauf.is_none() && !self.raete_fertig {
                let v = rat::proben(&heute.modell.doc, &heute.modell.book, &heute.ergebnis);
                if v.is_empty() {
                    self.raete_fertig = true;
                    return;
                }
                match Lauf::starten(heute.modell, linked, v, self.rechner.clone(), c.cloned()) {
                    Ok(l) => self.ratlauf = Some(l),
                    Err(e) => (self.fehler, self.raete_fertig) = (e, true),
                }
            }
        }
    }
    /// Alles zum heutigen Stand ist gerechnet.
    pub(super) fn fertig(&self, book: &Book, revision: [u64; 2]) -> bool {
        self.stand == Some(revision)
            && self.raete_fertig
            && self.auswahl(book).iter().all(|n| self.ergebnisse.contains_key(n))
    }
    /// Schon gerechnete Wirkung eines Vorgangs auf den heutigen Entwurf.
    pub(super) fn wirkung_von(&self, v: &Vorgang, revision: [u64; 2]) -> Option<Vergleich> {
        let heute = self.verfolger.heute(revision).filter(|_| self.stand == Some(revision))?;
        match v {
            Vorgang::Uebernehmen { variante } => {
                let g = self.ergebnisse.get(variante)?.as_ref().ok()?;
                Some(Vergleich::neu(&heute.ergebnis, g))
            }
            v => self.raete.iter().find(|r| r.vorgang == *v).map(|r| r.vergleich.clone()),
        }
    }
}

/// Was ein Klick im Bereich auslöst.
enum Tat {
    Waehlen(u32),
    Bezug(u32),
    Vorschau(Vorgang),
    Uebernehmen,
    Verwerfen,
    Merken,
    Zeigen(usize, u32),
    Zurueck,
    Schliessen,
}

/// Was das Zeichnen aus dem Plan liest.
struct Umfeld<'a> {
    doc: &'a Doc,
    book: &'a Book,
    revision: [u64; 2],
    /// Aktueller Entwurf, auch während die Rechnung läuft.
    entwurf: R<Gesamtstand>,
    w: f32,
    zurueck: bool,
}

impl Plan {
    pub(crate) fn entscheidungen_oeffnen(&mut self) {
        if self.entscheidungen.open {
            return;
        }
        if self.tech.pending() || self.proposal.is_some() {
            self.note("Zuerst die Planvorschau abschließen.", true);
            return;
        }
        self.entscheidungen.open = true;
        self.entscheidungen.fehler.clear();
    }
    /// Einmal je Bild, nach dem Takt des Rechendienstes.
    pub(crate) fn entscheidungen_takt(&mut self, c: Option<&Context>) {
        let revision = self.modellrevision();
        let e = &mut *self.entscheidungen;
        e.verfolger.takt(&self.mitrechnung.dienst, revision, &self.doc, &self.book);
        if e.open {
            e.rechnen(&self.book, revision, self.linked, c);
        } else {
            e.ruhen();
        }
    }
    /// Rechnet ohne laufende Oberfläche, bis alles zum heutigen Stand vorliegt.
    /// Nur für Prüfungen und Prüfbilder. `false`, wenn die Zeit nicht reicht.
    pub(crate) fn entscheidungen_abwarten(&mut self, geduld: std::time::Duration) -> bool {
        let beginn = std::time::Instant::now();
        loop {
            self.kennzahlen_abwarten(geduld);
            self.entscheidungen_takt(None);
            let (e, revision) = (&self.entscheidungen, self.modellrevision());
            let da = e.verfolger.heute(revision).is_some();
            if da && (!e.open || e.fertig(&self.book, revision)) {
                return true;
            }
            if beginn.elapsed() > geduld {
                return false;
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    }

    /// Nur für Prüfbilder: alle Fächer mit erfundenen Werten.
    pub(crate) fn entscheidungen_mit_pruefwerten(&mut self) {
        let mut d = Dienst::mit(super::pruefrechner::alle());
        d.ruhe = std::time::Duration::ZERO;
        self.mitrechnung.dienst = d;
        *self.entscheidungen = Entscheidungen::mit(super::pruefrechner::alle());
    }
    /// Zeigt die Folgen eines Vorgangs, ohne etwas zu ändern.
    pub(crate) fn entscheidungen_vorschau(&mut self, v: Vorgang) {
        self.entscheidungen.vorschau = Some(v);
    }

    /// Eine Zeile über den Kennzahlen: was der letzte Schritt bewirkt.
    pub(crate) fn wirkungszeile(&mut self, c: &Context) {
        // Ohne sichtbare Kennzahlen gibt es auch keine Zeile.
        if self.mitrechnung.kanten.is_empty() {
            return;
        }
        let v = &self.entscheidungen.verfolger;
        let (satz, gilt) = match v.wirkung() {
            Some(w) => (w.satz(), v.passt(self.modellrevision())),
            None => ("Nach der nächsten Änderung steht hier, was sie bewirkt.".to_owned(), false),
        };
        let alt = v.wirkung().is_some() && !gilt;
        let mut oeffnen = false;
        TopBottomPanel::bottom("entscheidungen.wirkung")
            .frame(Frame::new().fill(PAPER).inner_margin(Margin::symmetric(16, 0)).stroke(Stroke::new(1f32, EDGE)))
            .exact_height(30.)
            .show(c, |ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    oeffnen = ui
                        .add(Button::new(txt("Entscheidungen").color(TEAL)).frame(false))
                        .on_hover_text("Varianten vergleichen und Vorschläge ansehen")
                        .clicked();
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        let vorne = if alt { "Voriger Schritt, rechnet neu · " } else { "" };
                        let t = txt(format!("{vorne}{satz}")).color(if gilt { INK } else { SUB });
                        ui.add(Label::new(t).truncate()).on_hover_text(&satz);
                    });
                });
            });
        if oeffnen {
            self.run_entry_action(Action::Entscheidungen);
        }
    }

    fn entscheidungen_tat(&mut self, e: &mut Entscheidungen, tat: Tat) -> R<()> {
        e.fehler.clear();
        let v = match tat {
            Tat::Waehlen(n) => {
                e.waehlen(&self.book, n);
                return Ok(());
            }
            Tat::Bezug(n) => {
                e.bezug = n;
                return Ok(());
            }
            Tat::Vorschau(v) => {
                e.vorschau = Some(v);
                return Ok(());
            }
            Tat::Verwerfen => {
                e.vorschau = None;
                return Ok(());
            }
            Tat::Zurueck => {
                self.history(false);
                e.letzter = None;
                return Ok(());
            }
            Tat::Zeigen(..) | Tat::Schliessen => return Ok(()),
            Tat::Uebernehmen => e.vorschau.clone().ok_or("Es gibt keine Vorschau.")?,
            Tat::Merken => Vorgang::Merken { name: e.name.clone() },
        };
        self.entscheidung_ausfuehren(&v)?;
        e.vorschau = None;
        if matches!(v, Vorgang::Merken { .. }) {
            e.name.clear();
            // Die neue Variante erscheint sofort im Vergleich.
            e.gewaehlt = None;
        }
        e.letzter = Some(self.modellrevision());
        Ok(())
    }

    /// Einmal je Bild.
    pub(crate) fn entscheidungen_ui(&mut self, c: &Context) {
        if !self.entscheidungen.open {
            return;
        }
        let mut e = std::mem::take(&mut self.entscheidungen);
        let revision = self.modellrevision();
        let u = Umfeld {
            doc: &self.doc,
            book: &self.book,
            revision,
            entwurf: Ok(gesamt(&self.mitrechnung.dienst, revision)),
            w: crate::bereich::breite(c, 560.),
            zurueck: e.vorschau.is_none() && e.letzter == Some(revision),
        };
        let antwort = crate::bereich::show(c, Id::new("entscheidungen"), |ui| {
            ui.set_width(u.w);
            ui.spacing_mut().interact_size.y = 36.;
            inhalt(ui, c, &u, &mut e)
        });
        let ende = antwort.should_close();
        let mut tat = antwort.inner;
        if u.zurueck
            && !self.entry.open
            && !c.wants_keyboard_input()
            && c.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Z))
        {
            tat = Some(Tat::Zurueck);
        }
        let ziel = match tat {
            Some(Tat::Zeigen(ix, id)) => Some((ix, id)),
            _ => None,
        };
        // Esc verwirft zuerst die Vorschau.
        let zu = matches!(tat, Some(Tat::Schliessen)) || ziel.is_some() || ende && e.vorschau.is_none();
        if ende && e.vorschau.is_some() {
            tat = Some(Tat::Verwerfen);
        }
        if let Some(t) = tat {
            if let Err(f) = self.entscheidungen_tat(&mut e, t) {
                e.fehler = f;
            }
        }
        if zu {
            e.open = false;
            e.vorschau = None;
            e.ruhen();
        }
        self.entscheidungen = e;
        if let Some((ix, id)) = ziel {
            self.meldung_zeigen(ix, id);
        }
    }
}

fn knopf(text: &str, haupt: bool) -> Button<'static> {
    Button::new(bold(text, 13.).color(if haupt { WHITE } else { INK }))
        .fill(if haupt { HAUPT } else { PAPER })
        .stroke(Stroke::new(1f32, if haupt { HAUPT } else { EDGE }))
        .min_size(vec2(0., 36.))
        .corner_radius(9)
}
fn wahl(ui: &mut Ui, text: &str, an: bool) -> bool {
    let k = Button::new(bold(text, 13.).color(if an { TEAL } else { SUB }))
        .fill(if an { SOFT } else { WHITE })
        .stroke(Stroke::new(1f32, if an { TEAL } else { EDGE }))
        .min_size(vec2(0., 36.))
        .corner_radius(9)
        .selected(an);
    ui.add(k).clicked()
}
fn umbrechen(ui: &mut Ui, t: impl Into<WidgetText>) {
    ui.add(Label::new(t).wrap());
}
fn abschnitt(ui: &mut Ui, titel: &str) {
    ui.add_space(18.);
    ui.label(bold(titel, 17.));
    ui.add_space(4.);
}
fn karte<T>(ui: &mut Ui, farbe: Color32, add: impl FnOnce(&mut Ui) -> T) -> T {
    Frame::new()
        .fill(farbe)
        .stroke(Stroke::new(1f32, EDGE))
        .corner_radius(9)
        .inner_margin(Margin::same(12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}

fn inhalt(ui: &mut Ui, c: &Context, u: &Umfeld, e: &mut Entscheidungen) -> Option<Tat> {
    let mut tat = None;
    ui.horizontal_wrapped(|ui| {
        ui.label(crate::bereich::titel(c, "Entscheidungen"));
        ui.add_space(12.);
        if wahl(ui, "Einfach", !e.fachlich) {
            e.fachlich = false;
        }
        if wahl(ui, "Fachlich", e.fachlich) {
            e.fachlich = true;
        }
        ui.add_space(12.);
        if u.zurueck && ui.add(knopf("Zurücknehmen", false)).on_hover_text("Strg+Z").clicked() {
            tat = Some(Tat::Zurueck);
        }
        if ui.add(knopf("Schließen", false)).on_hover_text("Esc").clicked() {
            tat = Some(Tat::Schliessen);
        }
    });
    if !e.fehler.is_empty() {
        umbrechen(ui, bold(e.fehler.as_str(), 14.).color(RED));
    }
    letzter_schritt(ui, u, e);
    tat = varianten_zeigen(ui, u, e).or(tat);
    tat = was_hilft(ui, u, e).or(tat);
    ui.add_space(16.);
    tat
}

fn letzter_schritt(ui: &mut Ui, u: &Umfeld, e: &Entscheidungen) {
    abschnitt(ui, "Letzter Schritt");
    let Some(w) = e.verfolger.wirkung() else {
        umbrechen(ui, txt("Nach der nächsten Änderung steht hier, was sie bewirkt."));
        return;
    };
    umbrechen(ui, bold(w.satz(), 15.));
    if !e.verfolger.passt(u.revision) {
        umbrechen(ui, txt("Das Modell hat sich seitdem geändert. Die neue Rechnung läuft.").color(WARNUNG));
    }
    folgen(ui, &w.vergleich, e.fachlich);
    if let Some((a, b)) = e.verfolger.schritt(u.revision).filter(|_| e.fachlich) {
        let (a, b): (R<_>, R<_>) = (Ok(a.ergebnis.clone()), Ok(b.ergebnis.clone()));
        let s = [Spalte { name: "Vorher", stand: Some(&a) }, Spalte { name: "Jetzt", stand: Some(&b) }];
        ui.add_space(6.);
        tabelle_zeigen(ui, u.w, "entscheidungen.schritt", &s, &tabelle::zeilen(&s, 0, true));
    }
}
/// Neue und erledigte Hinweise sowie ein Zielkonflikt.
fn folgen(ui: &mut Ui, v: &Vergleich, fachlich: bool) {
    for f in &v.faecher {
        for m in f.dazu() {
            umbrechen(ui, txt(format!("Neuer Hinweis: {}", m.text)).color(WARNUNG));
        }
        for m in f.erledigt() {
            umbrechen(ui, txt(format!("Erledigt: {}", m.text)).color(GUT));
        }
        if f.grundlage_verschieden {
            let name = super::vergleich::fachname(f.fach);
            umbrechen(ui, txt(format!("{name}: Eine Seite ist nur überschlagen. Der Unterschied ist unsicher.")));
        }
    }
    if let Some(z) = v.zielkonflikt() {
        umbrechen(ui, txt(z).color(WARNUNG));
        if !fachlich {
            umbrechen(ui, txt("Was wichtiger ist, entscheidest du."));
        }
    }
}

fn tabelle_zeigen(ui: &mut Ui, w: f32, id: &str, spalten: &[Spalte], zeilen: &[Zeile]) {
    let breite = (w / (spalten.len() + 1) as f32 - 14.).clamp(130., 260.);
    Grid::new(id)
        .num_columns(spalten.len() + 1)
        .min_col_width(breite)
        .max_col_width(breite)
        .spacing([14., 8.])
        .striped(true)
        .show(ui, |ui| {
            ui.label("");
            for s in spalten {
                umbrechen(ui, bold(s.name, 13.));
            }
            ui.end_row();
            for z in zeilen {
                ui.vertical(|ui| {
                    umbrechen(ui, bold(z.name.as_str(), 13.));
                    if let Some(t) = begriffe::erklaerung(&z.name) {
                        umbrechen(ui, txt(t));
                    }
                });
                for k in &z.zellen {
                    ui.vertical(|ui| zelle(ui, k));
                }
                ui.end_row();
            }
        });
}
fn zelle(ui: &mut Ui, z: &Zelle) {
    umbrechen(ui, bold(z.wert.as_str(), 14.));
    if let Some((d, u)) = &z.differenz {
        // Die Wertung steht auch als Wort da, nicht nur als Farbe.
        let (wort, farbe) = match u {
            Urteil::Besser => (" · besser", GUT),
            Urteil::Schlechter => (" · schlechter", RED),
            Urteil::Neutral => ("", SUB),
        };
        umbrechen(ui, txt(format!("{d}{wort}")).color(farbe));
    }
    if let Some(h) = &z.hinweis {
        umbrechen(ui, txt(h.as_str()).color(WARNUNG));
    }
}

fn varianten_zeigen(ui: &mut Ui, u: &Umfeld, e: &mut Entscheidungen) -> Option<Tat> {
    let mut tat = None;
    abschnitt(ui, "Varianten vergleichen");
    let alle = varianten::liste(u.book);
    let gewaehlt = e.auswahl(u.book);
    if alle.is_empty() {
        umbrechen(ui, txt("Merke den aktuellen Entwurf und zeichne weiter. Danach stehen beide Fassungen nebeneinander."));
    }
    ui.horizontal_wrapped(|ui| {
        for v in &alle {
            let mut an = gewaehlt.contains(&v.nummer);
            let frei = an || gewaehlt.len() < VARIANTEN;
            let r = ui
                .add_enabled(frei, Checkbox::new(&mut an, txt(v.name.as_str()).color(INK)))
                .on_disabled_hover_text("Höchstens drei Varianten neben dem aktuellen Entwurf");
            if r.changed() {
                tat = Some(Tat::Waehlen(v.nummer));
            }
        }
    });
    ui.horizontal_wrapped(|ui| {
        let feld = TextEdit::singleline(&mut e.name).hint_text("Name der Variante").desired_width(220.).min_size(vec2(0., 36.));
        let r = ui.add(feld);
        let eingabe = r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
        let klick = ui
            .add_enabled(!e.name.trim().is_empty(), knopf("Aktuellen Entwurf merken", e.vorschau.is_none()))
            .on_disabled_hover_text("Zuerst einen Namen eingeben")
            .clicked();
        if klick || eingabe && !e.name.trim().is_empty() {
            tat = Some(Tat::Merken);
        }
    });
    let gezeigt: Vec<&Variante> = gewaehlt.iter().filter_map(|n| alle.iter().find(|v| v.nummer == *n)).collect();
    if gezeigt.is_empty() {
        return tat;
    }
    let mut spalten = vec![Spalte { name: ENTWURF, stand: Some(&u.entwurf) }];
    spalten.extend(gezeigt.iter().map(|v| Spalte { name: &v.name, stand: e.ergebnisse.get(&v.nummer) }));
    let bezug = gezeigt.iter().position(|v| v.nummer == e.bezug).map_or(0, |i| i + 1);
    ui.add_space(6.);
    ui.horizontal_wrapped(|ui| {
        ui.label(txt("Unterschiede gegenüber"));
        for (i, s) in spalten.iter().enumerate() {
            if wahl(ui, s.name, i == bezug) && i != bezug {
                tat = Some(Tat::Bezug(if i == 0 { 0 } else { gezeigt[i - 1].nummer }));
            }
        }
    });
    ui.add_space(6.);
    tabelle_zeigen(ui, u.w, "entscheidungen.varianten", &spalten, &tabelle::zeilen(&spalten, bezug, e.fachlich));
    let ueberschlag = spalten.iter().filter_map(|s| s.stand?.as_ref().ok()).any(|g| {
        FAECHER.iter().any(|f| matches!(g.lage(*f), Lage::Da(s) if s.guete == Guete::Ueberschlag))
    });
    if ueberschlag {
        umbrechen(ui, txt(begriffe::UEBERSCHLAG));
    }
    if let Some(Ok(basis)) = spalten[bezug].stand {
        for (_, s) in spalten.iter().enumerate().filter(|(i, _)| *i != bezug) {
            let konflikt = s.stand.and_then(|g| Vergleich::neu(basis, g.as_ref().ok()?).zielkonflikt());
            if let Some(k) = konflikt {
                umbrechen(ui, txt(format!("{} gegenüber {}: {k}", s.name, spalten[bezug].name)).color(WARNUNG));
            }
        }
    }
    for v in gezeigt.iter().filter(|v| !v.vollstaendig) {
        umbrechen(
            ui,
            txt(format!(
                "„{}“ stammt aus einer älteren Fassung und enthält nur Wände, Öffnungen, Räume, Haus und Gelände. Alle übrigen Bauteile kommen aus dem aktuellen Entwurf.",
                v.name
            ))
            .color(WARNUNG),
        );
    }
    ui.add_space(4.);
    ui.horizontal_wrapped(|ui| {
        for v in &gezeigt {
            let bereit = matches!(e.ergebnisse.get(&v.nummer), Some(Ok(_)));
            let r = ui
                .add_enabled(bereit, knopf(&format!("„{}“ ansehen und übernehmen", v.name), false))
                .on_disabled_hover_text("Diese Variante ist noch nicht gerechnet.");
            if r.clicked() {
                tat = Some(Tat::Vorschau(Vorgang::Uebernehmen { variante: v.nummer }));
            }
        }
    });
    if matches!(e.vorschau, Some(Vorgang::Uebernehmen { .. })) {
        ui.add_space(6.);
        tat = vorschau_zeigen(ui, u, e).or(tat);
    }
    tat
}

/// Folge und Wirkung vor der Übernahme.
fn vorschau_zeigen(ui: &mut Ui, u: &Umfeld, e: &Entscheidungen) -> Option<Tat> {
    let v = e.vorschau.as_ref()?;
    let mut tat = None;
    karte(ui, SOFT, |ui| {
        ui.label(bold("Vorschau · Es ist noch nichts geändert", 13.).color(TEAL));
        match v.folge(u.doc, u.book) {
            Ok(f) => umbrechen(ui, bold(f.text(), 14.)),
            Err(f) => umbrechen(ui, bold(f, 14.).color(RED)),
        }
        match e.wirkung_von(v, u.revision) {
            Some(w) => {
                let teile = w.teile();
                let t = if teile.is_empty() { "Kennzahlen unverändert".into() } else { teile.join(", ") };
                umbrechen(ui, txt(t).color(INK));
                for f in &w.faecher {
                    if let Some(g) = f.grundtext(["heute", "danach"]) {
                        umbrechen(ui, txt(format!("{}: {g}", super::vergleich::fachname(f.fach))).color(WARNUNG));
                    }
                }
                folgen(ui, &w, e.fachlich);
            }
            None => umbrechen(ui, txt("Die Wirkung wird noch gerechnet.").color(WARNUNG)),
        }
        ui.horizontal(|ui| {
            if ui.add(knopf("Übernehmen", true)).clicked() {
                tat = Some(Tat::Uebernehmen);
            }
            if ui.add(knopf("Verwerfen", false)).clicked() {
                tat = Some(Tat::Verwerfen);
            }
        });
    });
    tat
}

fn was_hilft(ui: &mut Ui, u: &Umfeld, e: &Entscheidungen) -> Option<Tat> {
    let mut tat = None;
    abschnitt(ui, "Was hilft?");
    let Ok(g) = &u.entwurf else { return None };
    let meldungen: Vec<_> = g.meldungen().collect();
    let alles = FAECHER.iter().all(|f| matches!(g.lage(*f), Lage::Da(_)));
    if meldungen.is_empty() {
        umbrechen(
            ui,
            txt(if alles {
                "Zurzeit gibt es keinen Hinweis, zu dem ein Vorschlag nötig ist."
            } else {
                "Zurzeit gibt es keinen Hinweis. Es haben aber noch nicht alle Fächer ein Ergebnis."
            }),
        );
        return None;
    }
    umbrechen(ui, txt("Jeder Vorschlag wurde auf einer Kopie gerechnet. Oben steht, was das dringendste Problem am stärksten verbessert."));
    if !e.raete_fertig {
        umbrechen(ui, txt("Weitere Vorschläge werden noch gerechnet."));
    } else if e.raete.is_empty() {
        umbrechen(ui, txt("Kleine Änderungen an Fensterbreite oder Dämmung helfen hier nicht. Der Rat der Fächer steht darunter."));
    }
    let zahl = if e.fachlich { usize::MAX } else { RAETE_EINFACH };
    for (i, r) in e.raete.iter().take(zahl).enumerate() {
        ui.add_space(4.);
        if e.vorschau.as_ref() == Some(&r.vorgang) {
            tat = vorschau_zeigen(ui, u, e).or(tat);
            continue;
        }
        ui.push_id(("rat", i), |ui| {
            karte(ui, PAPER, |ui| {
                let titel = r.vorgang.folge(u.doc, u.book).map_or_else(|f| f, |f| f.text());
                umbrechen(ui, bold(titel, 14.));
                umbrechen(ui, txt(r.vergleich.teile().join(", ")).color(INK));
                folgen(ui, &r.vergleich, true);
                if ui.add(knopf("Vorschau", false)).clicked() {
                    tat = Some(Tat::Vorschau(r.vorgang.clone()));
                }
            })
        });
    }
    if e.raete.len() > zahl {
        umbrechen(ui, txt(format!("{} weitere Vorschläge in der fachlichen Darstellung", e.raete.len() - zahl)));
    }
    ui.add_space(8.);
    ui.label(bold("Hinweise der Fächer", 14.));
    let mut sortiert = meldungen;
    sortiert.sort_by(|a, b| b.1.stufe.cmp(&a.1.stufe));
    for (i, (f, m)) in sortiert.iter().take(HINWEISE).enumerate() {
        ui.push_id(("hinweis", i), |ui| {
            let rat = m.rat.as_ref().map(|r| format!(" {r}")).unwrap_or_default();
            ui.horizontal_wrapped(|ui| {
                ui.label(bold(super::vergleich::fachname(*f), 12.));
                ui.label(txt(format!("{}{rat}", m.text)).color(INK));
                if let Some((ix, id)) = m.ort {
                    if ui.button(txt("Bauteil zeigen").color(TEAL)).clicked() {
                        tat = Some(Tat::Zeigen(ix, id));
                    }
                }
            });
        });
    }
    if sortiert.len() > HINWEISE {
        umbrechen(ui, txt(format!("und {} weitere", sortiert.len() - HINWEISE)));
    }
    tat
}
