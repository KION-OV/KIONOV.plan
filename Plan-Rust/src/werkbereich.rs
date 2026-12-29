//! BIM-37 · Gemeinsamer Arbeitsbereich für Bauteile mit Grundriss, offenen
//! Punkten und Eingabemasken. Ein Fachmodul liefert seinen [`Bericht`], liest
//! eine [`Maske`] und führt genau einen Auftrag aus. Jede Änderung steht
//! zuerst als Vorschau im Grundriss. „Übernehmen“ schreibt einen Schritt,
//! Strg+Z nimmt ihn zurück. Gerechnet wird nur bei neuem Planstand.
use crate::app::{bold, txt, Plan, EDGE, GUT, HAUPT, INK, PAPER, RED, SUB, TEAL, WARNUNG, WHITE};
use crate::detail::Book;
use crate::erschliessung::ansicht::{formen_malen, Form};
use crate::kern::{Doc, Pt};
use eframe::egui::*;
use std::cell::RefCell;
use std::rc::Rc;

pub(crate) mod ergaenzen;
pub(crate) mod maske;
pub(crate) use maske::Maske;

type R<T> = Result<T, String>;

/// Gewicht eines Befunds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Stufe {
    /// Das Bauteil passt nicht oder ist unterbrochen.
    Fehler,
    /// Passt, sollte aber geprüft werden.
    Hinweis,
    /// Eine Angabe fehlt.
    Offen,
}
/// Was nicht stimmt und was dagegen hilft.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Befund {
    pub stufe: Stufe,
    /// Kennung des Bauteils.
    pub bauteil: String,
    pub text: String,
    pub hilfe: String,
    /// Stelle im Grundriss.
    pub ort: Option<Pt>,
}
impl Befund {
    pub fn neu(stufe: Stufe, bauteil: impl Into<String>, text: impl Into<String>, hilfe: impl Into<String>) -> Self {
        Self { stufe, bauteil: bauteil.into(), text: text.into(), hilfe: hilfe.into(), ort: None }
    }
    pub fn bei(mut self, ort: Pt) -> Self {
        self.ort = Some(ort);
        self
    }
    /// „Bauteil · Problem“, ohne Abhilfe.
    pub fn satz(&self) -> String {
        format!("{} · {}", self.bauteil, self.text)
    }
}

/// Offene Punkte für die Vorschau eines Fachauftrags, Mängel zuerst.
pub(crate) fn offene_punkte(b: &[Befund]) -> Vec<String> {
    const EINZELN: usize = 6;
    let zeile = |b: &Befund| match b.stufe {
        Stufe::Fehler => format!("Mangel: {}", b.satz()),
        _ => format!("Noch offen: {}", b.satz()),
    };
    let mut out: Vec<String> = b.iter().take(EINZELN).map(zeile).collect();
    if b.len() > EINZELN {
        out.push(format!("Noch offen: {} weitere Punkte.", b.len() - EINZELN));
    }
    out
}

/// Bauteil in der Spalte.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Eintrag<A> {
    pub kennung: String,
    pub titel: String,
    pub werte: Vec<String>,
    pub aendern: Option<Maske>,
    pub entfernen: Option<A>,
}
/// Alles, was der Bereich zu einem Planstand zeigt.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Bericht<A> {
    /// Kennzahlen der Kopfzeile.
    pub kopf: Vec<String>,
    pub befunde: Vec<Befund>,
    pub bauteile: Vec<Eintrag<A>>,
    /// Knöpfe für neue Bauteile mit ihrer Maske.
    pub neu: Vec<(&'static str, Maske)>,
}
impl<A> Default for Bericht<A> {
    fn default() -> Self {
        Self { kopf: Vec::new(), befunde: Vec::new(), bauteile: Vec::new(), neu: Vec::new() }
    }
}

/// Fachmodul im Arbeitsbereich.
pub(crate) trait Fach: Sized + 'static {
    type Auftrag: Clone + PartialEq + std::fmt::Debug;
    const ID: &'static str;
    const TITEL: &'static str;
    const HINWEIS: &'static str;
    fn leer(b: &Book) -> bool;
    fn bericht(d: &Doc, b: &Book) -> Bericht<Self::Auftrag>;
    fn lesen(m: &Maske, d: &Doc, b: &Book) -> R<Self::Auftrag>;
    /// Reine Fachoperation, dieselbe wie für den KI-Agenten.
    fn anwenden(a: &Self::Auftrag, d: &Doc, b: &Book) -> R<(Book, String)>;
    fn formen(d: &Doc, b: &Book, ebene: usize) -> Vec<Form>;
    /// Klick im Grundriss bei offener Maske.
    fn klick(m: &mut Maske, d: &Doc, b: &Book, ebene: usize, p: Pt);
    fn editor(p: &mut Plan) -> &mut Editor<Self>;
    fn editor_ref(p: &Plan) -> &Editor<Self>;
}

struct Offen {
    maske: Maske,
    start: Maske,
    /// Nur bestätigen, keine Eingabe.
    entfernen: bool,
}
type Vorschau<A> = R<(Book, String, Bericht<A>)>;
struct Bild<F: Fach> {
    revision: [u64; 2],
    ebene: usize,
    maske: Option<Maske>,
    bericht: Bericht<F::Auftrag>,
    vorschau: Option<Vorschau<F::Auftrag>>,
    formen: Vec<Form>,
}
/// Zeichnung eines Geschosses zu einem Planstand.
type Merker = RefCell<Option<([u64; 2], usize, Rc<Vec<Form>>)>>;

pub(crate) struct Editor<F: Fach> {
    pub open: bool,
    ebene: usize,
    form: Option<Offen>,
    entfernen: Option<F::Auftrag>,
    bild: Option<Bild<F>>,
    fehler: String,
    verwerfen: bool,
    zoom: f32,
    verschub: Vec2,
    letzter: Option<[u64; 2]>,
    merker: Merker,
    geprueft: Option<([u64; 2], Vec<Befund>)>,
}
impl<F: Fach> Default for Editor<F> {
    fn default() -> Self {
        Self {
            open: false,
            ebene: 0,
            form: None,
            entfernen: None,
            bild: None,
            fehler: String::new(),
            verwerfen: false,
            zoom: 1.,
            verschub: Vec2::ZERO,
            letzter: None,
            merker: RefCell::new(None),
            geprueft: None,
        }
    }
}
impl<F: Fach> Editor<F> {
    /// Eingaben, die noch nicht übernommen sind.
    pub fn pending(&self) -> bool {
        self.open && self.form.as_ref().is_some_and(|f| !f.entfernen && f.maske != f.start)
    }
    fn beenden(&mut self) {
        self.form = None;
        self.entfernen = None;
        self.verwerfen = false;
        self.fehler.clear();
    }
    fn beginnen(&mut self, maske: Maske, entfernen: Option<F::Auftrag>) {
        self.beenden();
        self.form = Some(Offen { start: maske.clone(), maske, entfernen: entfernen.is_some() });
        self.entfernen = entfernen;
    }
}

enum Tat<A> {
    Maske(Box<Maske>, Option<A>),
    Ebene(usize),
    Klick(Pt),
    Uebernehmen,
    Verwerfen,
    Weiter,
    Zurueck,
    Schliessen,
}

fn stand(p: &Plan) -> [u64; 2] {
    [p.revision.epoch(), p.revision.current()]
}
fn geschoss(b: &Book, i: usize) -> String {
    b.level_label(i, 0, false)
}
fn knopf(text: &str, haupt: bool) -> Button<'static> {
    Button::new(bold(text, 13.).color(if haupt { WHITE } else { INK }))
        .fill(if haupt { HAUPT } else { PAPER })
        .min_size(vec2(0., 36.))
        .corner_radius(9)
}

/// Öffnet den Bereich auf dem aktiven Geschoss.
pub(crate) fn oeffnen<F: Fach>(p: &mut Plan) {
    if F::editor_ref(p).open {
        return;
    }
    if p.tech.pending() || p.proposal.is_some() || p.job.is_some() {
        p.note("Zuerst die laufende Änderung abschließen.", true);
        return;
    }
    let ebene = p.book.index();
    let e = F::editor(p);
    let geprueft = e.geprueft.take();
    *e = Editor { open: true, ebene, geprueft, ..Default::default() };
}
/// Öffnet den Bereich mit der Maske eines Bauteils oder eines neuen Teils.
pub(crate) fn bearbeiten<F: Fach>(p: &mut Plan, was: &str) {
    oeffnen::<F>(p);
    let b = F::bericht(&p.doc, &p.book);
    let maske = b.bauteile.into_iter().find(|e| e.kennung == was).and_then(|e| e.aendern);
    let maske = maske.or_else(|| b.neu.into_iter().find(|n| n.1.art == was).map(|n| n.1));
    if let (true, Some(m)) = (F::editor_ref(p).open, maske) {
        F::editor(p).beginnen(m, None);
    }
}

/// Prüft und übernimmt einen Auftrag als einen Schritt, von Hand und durch
/// den KI-Agenten.
pub(crate) fn ausfuehren<F: Fach>(p: &mut Plan, a: &F::Auftrag) -> R<String> {
    let (book, text) = F::anwenden(a, &p.doc, &p.book)?;
    uebernehmen(p, book, text)
}
/// Ein Auftrag ohne Wirkung ist weder Vorschlag noch Schritt.
pub(crate) fn geaendert(p: &Plan, book: &Book) -> R<()> {
    if *book == p.book {
        return Err("Die Angaben sind unverändert.".into());
    }
    Ok(())
}
fn uebernehmen(p: &mut Plan, book: Book, text: String) -> R<String> {
    geaendert(p, &book)?;
    p.try_commit_all(p.doc.clone(), book, false)?;
    p.note(format!("{text}. Strg+Z nimmt es zurück."), false);
    Ok(text)
}

/// Zeichnung des aktiven Geschosses, einmal je Planstand gerechnet.
fn aktuelle_formen<F: Fach>(p: &Plan) -> Rc<Vec<Form>> {
    if F::leer(&p.book) {
        return Rc::default();
    }
    let (revision, ebene) = (stand(p), p.book.index());
    let mut m = F::editor_ref(p).merker.borrow_mut();
    let formen = match &*m {
        Some((r, e, f)) if *r == revision && *e == ebene => f.clone(),
        _ => Rc::new(F::formen(&p.doc, &p.book, ebene)),
    };
    *m = Some((revision, ebene, formen.clone()));
    formen
}
/// Bauteile im Grundriss des aktiven Geschosses.
pub(crate) fn zeichnen<F: Fach>(p: &Plan, painter: &Painter, o: Pos2, scale: f32) {
    let map = |a: Pt| o + vec2(a.x as f32, a.y as f32) * scale;
    formen_malen(painter, aktuelle_formen::<F>(p).to_vec(), scale, false, &map);
}
/// Umschließende Rechtecke der Bauteile, für freie Textplätze.
pub(crate) fn rechtecke<F: Fach>(p: &Plan) -> Vec<(Pt, Pt)> {
    flaechenrechtecke(&aktuelle_formen::<F>(p))
}
pub(crate) fn flaechenrechtecke(formen: &[Form]) -> Vec<(Pt, Pt)> {
    let ring = |f: &Form| match f {
        Form::Flaeche(k, _) => Some(k.iter().fold((k[0], k[0]), |(a, b), p| {
            (Pt::new(a.x.min(p.x), a.y.min(p.y)), Pt::new(b.x.max(p.x), b.y.max(p.y)))
        })),
        _ => None,
    };
    formen.iter().filter_map(ring).collect()
}

/// Prüft nach jeder Modelländerung erneut und nennt, was eine Änderung an
/// Geschoss, Wand, Fenster, Gelände oder Dach neu offen lässt.
pub(crate) fn nachpruefen<F: Fach>(p: &mut Plan) {
    // Ohne Bauteile gibt es keinen Vergleichsstand, das erste Bauteil bleibt
    // ohne Meldung.
    if F::leer(&p.book) {
        F::editor(p).geprueft = None;
        return;
    }
    let revision = stand(p);
    if F::editor_ref(p).geprueft.as_ref().is_some_and(|g| g.0 == revision) {
        return;
    }
    let neu = F::bericht(&p.doc, &p.book).befunde;
    let alt = F::editor(p).geprueft.replace((revision, neu.clone()));
    // Ein anderes Projekt oder Haus beginnt mit leerem `geprueft` und damit ohne
    // Meldung. War vorher alles in Ordnung, ist jeder Mangel neu.
    let Some((_, alt)) = alt else { return };
    let dazu: Vec<&Befund> =
        neu.iter().filter(|b| b.stufe == Stufe::Fehler && !alt.iter().any(|a| a.satz() == b.satz())).collect();
    if let [erster, rest @ ..] = dazu.as_slice() {
        let mehr = match rest.len() {
            0 => String::new(),
            1 => " und ein weiterer Punkt".into(),
            n => format!(" und {n} weitere Punkte"),
        };
        p.note(format!("{}{mehr}. {}", erster.satz(), erster.hilfe), true);
    }
}

/// Rechnet nur bei geändertem Plan oder geänderter Eingabe.
fn rechnen<F: Fach>(p: &Plan, e: &mut Editor<F>) {
    let (revision, ebene) = (stand(p), e.ebene);
    let maske = e.form.as_ref().map(|f| f.maske.clone());
    let alt = e.bild.take().filter(|b| b.revision == revision);
    if alt.as_ref().is_some_and(|b| b.maske == maske && b.ebene == ebene) {
        e.bild = alt;
        return;
    }
    let bericht = alt.map_or_else(|| F::bericht(&p.doc, &p.book), |b| b.bericht);
    let vorschau = maske.as_ref().map(|m| {
        let a = match &e.entfernen {
            Some(a) => a.clone(),
            None => F::lesen(m, &p.doc, &p.book)?,
        };
        let (book, text) = F::anwenden(&a, &p.doc, &p.book)?;
        let b = F::bericht(&p.doc, &book);
        Ok((book, text, b))
    });
    let book = match &vorschau {
        Some(Ok(v)) => &v.0,
        _ => &p.book,
    };
    let formen = F::formen(&p.doc, book, ebene);
    e.bild = Some(Bild { revision, ebene, maske, bericht, vorschau, formen });
}

fn ausgefuehrt<F: Fach>(p: &mut Plan, e: &mut Editor<F>, tat: Tat<F::Auftrag>) -> R<()> {
    e.fehler.clear();
    match tat {
        Tat::Maske(m, a) => e.beginnen(*m, a),
        Tat::Ebene(i) => e.ebene = i,
        Tat::Klick(q) => {
            let ebene = e.ebene;
            if let Some(f) = e.form.as_mut().filter(|f| !f.entfernen) {
                F::klick(&mut f.maske, &p.doc, &p.book, ebene, q);
            }
        }
        Tat::Uebernehmen => {
            rechnen(p, e);
            let Some(v) = e.bild.take().and_then(|b| b.vorschau) else {
                return Err("Die Angaben sind noch nicht vollständig.".into());
            };
            let (book, text, _) = v?;
            uebernehmen(p, book, text)?;
            e.beenden();
            e.letzter = Some(stand(p));
        }
        Tat::Verwerfen => e.beenden(),
        Tat::Weiter => e.verwerfen = false,
        Tat::Zurueck => {
            p.history(false);
            e.letzter = None;
        }
        Tat::Schliessen => {}
    }
    Ok(())
}

/// Einmal je Bild.
pub(crate) fn ui<F: Fach>(p: &mut Plan, c: &Context) {
    if !F::editor_ref(p).open {
        return;
    }
    let mut e = std::mem::take(F::editor(p));
    let ebenen = p.book.house.as_ref().map_or(1, |h| h.levels.len());
    e.ebene = e.ebene.min(ebenen - 1);
    rechnen(p, &mut e);
    let id = Id::new(F::ID);
    let zurueck = e.form.is_none() && e.letzter == Some(stand(p));
    let w = crate::bereich::breite(c, 600.);
    let h = crate::bereich::hoehe(c, id, 128., 320.);
    let antwort = crate::bereich::show(c, id, |ui| {
        ui.set_width(w);
        inhalt(ui, c, p, &mut e, vec2(w, h), zurueck)
    });
    let ende = antwort.should_close();
    let mut tat = antwort.inner;
    if zurueck
        && !p.entry.open
        && !c.wants_keyboard_input()
        && c.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Z))
    {
        tat = Some(Tat::Zurueck);
    }
    let zu = ende || matches!(tat, Some(Tat::Schliessen));
    if let Some(t) = tat {
        if let Err(f) = ausgefuehrt(p, &mut e, t) {
            e.fehler = f;
        }
    }
    if zu {
        if e.pending() {
            e.verwerfen = true;
        } else {
            let geprueft = e.geprueft.take();
            e = Editor { geprueft, ..Default::default() };
        }
    }
    *F::editor(p) = e;
}

fn inhalt<F: Fach>(ui: &mut Ui, c: &Context, p: &Plan, e: &mut Editor<F>, g: Vec2, zurueck: bool) -> Option<Tat<F::Auftrag>> {
    const SPALTE: f32 = 420.;
    let tat = kopf(ui, c, e, zurueck);
    ui.separator();
    let neu = if g.x < 860. {
        // Eine Maske braucht im schmalen Fenster mehr Platz.
        let anteil = if e.form.is_some() { 0.34 } else { 0.42 };
        let oben = vec2(g.x, (g.y * anteil).max(130.));
        let unten = (g.y - oben.y - 12.).max(170.);
        let plan = teil(ui, oben, |ui| grundriss(ui, oben, p, e));
        teil(ui, vec2(g.x, unten), |ui| rechts(ui, unten, e)).or(plan)
    } else {
        ui.horizontal_top(|ui| {
            let links = vec2(g.x - SPALTE - 32., g.y);
            let plan = teil(ui, links, |ui| grundriss(ui, links, p, e));
            ui.add_space(12.);
            teil(ui, vec2(SPALTE, g.y), |ui| rechts(ui, g.y, e)).or(plan)
        })
        .inner
    };
    if !e.fehler.is_empty() {
        ui.label(RichText::new(e.fehler.as_str()).size(14.).color(RED));
    }
    tat.or(neu)
}
fn teil<T>(ui: &mut Ui, groesse: Vec2, add: impl FnOnce(&mut Ui) -> T) -> T {
    ui.allocate_ui_with_layout(groesse, Layout::top_down(Align::Min), |ui| {
        ui.set_width(groesse.x);
        add(ui)
    })
    .inner
}

fn kopf<F: Fach>(ui: &mut Ui, c: &Context, e: &Editor<F>, zurueck: bool) -> Option<Tat<F::Auftrag>> {
    let mut tat = None;
    ui.horizontal(|ui| {
        ui.label(crate::bereich::titel(c, F::TITEL));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui.add(knopf("Schließen", false)).clicked() {
                tat = Some(Tat::Schliessen);
            }
            let hinweis = "Letzte Änderung aus diesem Bereich zurücknehmen (Strg+Z)";
            if zurueck && ui.add(knopf("Rückgängig", false)).on_hover_text(hinweis).clicked() {
                tat = Some(Tat::Zurueck);
            }
        });
    });
    let Some(b) = &e.bild else { return tat };
    ui.horizontal_wrapped(|ui| {
        for t in &b.bericht.kopf {
            ui.label(bold(t.as_str(), 13.));
            ui.separator();
        }
        let zahl = |s: Stufe| b.bericht.befunde.iter().filter(|x| x.stufe == s).count();
        let (fehler, rest) = (zahl(Stufe::Fehler), zahl(Stufe::Hinweis) + zahl(Stufe::Offen));
        ui.label(match (fehler, rest) {
            (0, 0) => bold("Keine offenen Punkte", 13.).color(GUT),
            (0, 1) => bold("1 offener Punkt", 13.).color(WARNUNG),
            (0, n) => bold(format!("{n} offene Punkte"), 13.).color(WARNUNG),
            (1, _) => bold("1 Mangel", 13.).color(RED),
            (n, _) => bold(format!("{n} Mängel"), 13.).color(RED),
        });
        ui.separator();
        ui.label(txt(F::HINWEIS));
    });
    tat
}

fn befundzeile(ui: &mut Ui, b: &Befund) {
    let farbe = if b.stufe == Stufe::Fehler { RED } else { WARNUNG };
    ui.label(txt(format!("{}.", b.satz())).size(13.).color(farbe));
    if !b.hilfe.is_empty() {
        ui.label(txt(b.hilfe.as_str()).color(SUB));
    }
}

fn rechts<F: Fach>(ui: &mut Ui, h: f32, e: &mut Editor<F>) -> Option<Tat<F::Auftrag>> {
    let Editor { form, bild, verwerfen, .. } = e;
    let bild = bild.as_ref()?;
    let Some(f) = form else {
        let liste = ScrollArea::vertical().id_salt((F::ID, "spalte")).max_height(h).auto_shrink([false, false]);
        return liste.show(ui, |ui| spalte::<F>(ui, &bild.bericht)).inner;
    };
    ScrollArea::vertical()
        .id_salt((F::ID, "maske"))
        .max_height((h - 50.).max(110.))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            f.maske.zeigen(ui);
            ui.add_space(8.);
            match &bild.vorschau {
                Some(Ok((_, text, neu))) => {
                    ui.label(txt(format!("Vorschau: {text}")).size(13.).color(TEAL));
                    let kennung = f.maske.bauteil.as_deref();
                    let eintrag = neu.bauteile.iter().find(|b| match kennung {
                        Some(k) => b.kennung == k,
                        None => !bild.bericht.bauteile.iter().any(|a| a.kennung == b.kennung),
                    });
                    for w in eintrag.iter().flat_map(|b| &b.werte) {
                        ui.label(txt(w.as_str()).color(SUB));
                    }
                    let name = eintrag.map(|b| b.kennung.as_str());
                    for b in neu.befunde.iter().filter(|b| Some(b.bauteil.as_str()) == name) {
                        befundzeile(ui, b);
                    }
                }
                Some(Err(g)) => {
                    // Eine eben geöffnete Maske ist noch kein Fehler.
                    let farbe = if f.maske != f.start { WARNUNG } else { SUB };
                    ui.label(txt(g.as_str()).size(13.).color(farbe));
                }
                None => {}
            }
        });
    let mut tat = None;
    ui.horizontal_wrapped(|ui| {
        if *verwerfen {
            ui.label(bold("Eingaben verwerfen?", 14.).color(RED));
            if ui.add(knopf("Verwerfen", false)).clicked() {
                tat = Some(Tat::Verwerfen);
            }
            if ui.add(knopf("Weiter bearbeiten", true)).clicked() {
                tat = Some(Tat::Weiter);
            }
            return;
        }
        if ui.add(knopf("Abbrechen", false)).clicked() {
            tat = Some(Tat::Verwerfen);
        }
        let aktion = if f.entfernen { "Entfernen" } else { "Übernehmen" };
        if ui.add_enabled(matches!(bild.vorschau, Some(Ok(_))), knopf(aktion, true)).clicked() {
            tat = Some(Tat::Uebernehmen);
        }
    });
    tat
}

fn spalte<F: Fach>(ui: &mut Ui, b: &Bericht<F::Auftrag>) -> Option<Tat<F::Auftrag>> {
    let mut tat = None;
    ui.horizontal_wrapped(|ui| {
        for (name, m) in &b.neu {
            if ui.add(knopf(name, b.bauteile.is_empty())).clicked() {
                tat = Some(Tat::Maske(Box::new(m.clone()), None));
            }
        }
    });
    let abschnitt = |ui: &mut Ui, text: &str| {
        ui.add_space(12.);
        ui.label(bold(text, 16.));
    };
    if !b.befunde.is_empty() {
        abschnitt(ui, "Offene Punkte");
        b.befunde.iter().for_each(|x| befundzeile(ui, x));
    }
    if !b.bauteile.is_empty() {
        abschnitt(ui, "Bauteile");
    }
    for x in &b.bauteile {
        ui.push_id((F::ID, x.kennung.as_str()), |ui| {
            ui.label(bold(x.titel.as_str(), 14.));
            for w in &x.werte {
                ui.label(txt(w.as_str()).color(SUB));
            }
            ui.horizontal_wrapped(|ui| {
                if let Some(m) = &x.aendern {
                    if ui.button("Ändern …").clicked() {
                        tat = Some(Tat::Maske(Box::new(m.clone()), None));
                    }
                }
                if let Some(a) = &x.entfernen {
                    if ui.button("Entfernen …").clicked() {
                        let hinweis = "Die Vorschau zeigt den Plan ohne dieses Bauteil.";
                        let m = Maske::neu("entfernen", format!("{} entfernen", x.titel), hinweis);
                        tat = Some(Tat::Maske(Box::new(m.fuer(x.kennung.clone())), Some(a.clone())));
                    }
                }
            });
        });
        ui.add_space(6.);
    }
    tat
}

/// Umschließendes Rechteck von Plan, Platte und Bauteilen.
fn rahmen(doc: &Doc, book: &Book, ebene: usize, formen: &[Form]) -> (Pt, Pt) {
    let mut p: Vec<Pt> = doc.items.iter().flat_map(|i| [i.a, i.b]).collect();
    if let Some(h) = &book.house {
        p.extend(h.levels.get(ebene).iter().flat_map(|l| l.plate.outline.iter().copied()));
    }
    for f in formen {
        if let Form::Flaeche(k, _) | Form::Linie { punkte: k, .. } = f {
            p.extend(k);
        }
    }
    let Some(&erster) = p.first() else { return (Pt::new(0., 0.), Pt::new(10., 8.)) };
    p.iter().fold((erster, erster), |(a, b), q| {
        (Pt::new(a.x.min(q.x), a.y.min(q.y)), Pt::new(b.x.max(q.x), b.y.max(q.y)))
    })
}

fn grundriss<F: Fach>(ui: &mut Ui, groesse: Vec2, plan: &Plan, e: &mut Editor<F>) -> Option<Tat<F::Auftrag>> {
    let (r, p) = ui.allocate_painter(groesse, Sense::click_and_drag());
    let flaeche = r.rect;
    p.rect_filled(flaeche, 9, WHITE);
    let Editor { bild, zoom, verschub, form, ebene, .. } = e;
    let (ebene, bild) = (*ebene, bild.as_ref()?);
    let book = &plan.book;
    let doc = book.house.as_ref().map_or(&plan.doc, |h| h.doc(&plan.doc, ebene));
    let (min, max) = rahmen(doc, book, ebene, &bild.formen);
    let mitte = (min + max) * 0.5;
    let frei = flaeche.size() - vec2(70., 90.);
    let passend =
        (frei.x / ((max.x - min.x) as f32).max(1.)).min(frei.y / ((max.y - min.y) as f32).max(1.)).max(0.01);
    if r.dragged() {
        *verschub += r.drag_delta();
    }
    if let Some(zeiger) = r.hover_pos() {
        let alt = *zoom;
        *zoom = (alt * ui.input(|i| i.zoom_delta())).clamp(0.3, 24.);
        // Die Stelle unter dem Zeiger bleibt stehen.
        let ab = zeiger - flaeche.center() - *verschub;
        *verschub += ab * (1. - *zoom / alt);
    }
    let scale = passend * *zoom;
    let o = flaeche.center() + *verschub - vec2(mitte.x as f32, mitte.y as f32) * scale;
    let map = |q: Pt| o + vec2(q.x as f32, q.y as f32) * scale;
    let mut blass = p.clone();
    blass.multiply_opacity(0.45);
    crate::planbild::draw_layers(&blass, doc, book, o, scale, None, &[], None);
    formen_malen(&p, bild.formen.to_vec(), scale, false, &map);
    // Befunde mit Lage, bei einer Vorschau schon die neuen.
    let befunde = match &bild.vorschau {
        Some(Ok(v)) => &v.2.befunde,
        _ => &bild.bericht.befunde,
    };
    for q in befunde.iter().filter(|b| b.stufe == Stufe::Fehler).filter_map(|b| b.ort) {
        p.circle_stroke(map(q), 9., Stroke::new(2.2_f32, RED));
    }
    p.rect_stroke(flaeche, 9, Stroke::new(1_f32, EDGE), StrokeKind::Inside);
    let klein = FontId::proportional(11.);
    let hinweis = if form.as_ref().is_some_and(|f| f.maske.hat("x") || f.maske.hat("fenster")) {
        "Klick setzt die Lage."
    } else {
        "Rote Kreise zeigen, wo etwas nicht passt."
    };
    p.text(flaeche.left_bottom() + vec2(10., -8.), Align2::LEFT_BOTTOM, hinweis, klein.clone(), SUB);
    if flaeche.width() > 620. {
        let t = "Ziehen verschiebt, Strg+Mausrad zoomt";
        p.text(flaeche.right_bottom() + vec2(-10., -8.), Align2::RIGHT_BOTTOM, t, klein, SUB);
    }
    let klick = r.clicked().then(|| r.interact_pointer_pos()).flatten().map(|q| {
        let q = (q - o) / scale;
        Tat::Klick(Pt::new(q.x as f64, q.y as f64))
    });
    // Ebene wählen, ohne die Maske zu verlassen.
    let anzahl = book.house.as_ref().map_or(1, |h| h.levels.len());
    let mut tat = None;
    let ort = Rect::from_min_size(flaeche.left_top() + vec2(8., 8.), vec2(220., 30.));
    ui.scope_builder(UiBuilder::new().max_rect(ort), |ui| {
        ComboBox::from_id_salt((F::ID, "ebene")).selected_text(geschoss(book, ebene)).width(200.).show_ui(ui, |ui| {
            for i in (0..anzahl).rev() {
                if ui.selectable_label(i == ebene, geschoss(book, i)).clicked() {
                    tat = Some(Tat::Ebene(i));
                }
            }
        });
    });
    if *zoom != 1. || *verschub != Vec2::ZERO {
        let ort = Rect::from_min_size(flaeche.right_top() + vec2(-106., 8.), vec2(98., 30.));
        if ui.put(ort, Button::new("Alles zeigen")).clicked() {
            (*zoom, *verschub) = (1., Vec2::ZERO);
            return None;
        }
    }
    tat.or(klick)
}
