//! Arbeitsbereich „Raum- und Geschosstypen“: links der Grundriss mit den
//! Vorkommen, rechts Typen, Abweichungen oder das offene Formular.
//!
//! Jede Änderung ist ein [`Auftrag`]. Der Grundriss zeigt ihn zuerst als
//! Vorschau. „Übernehmen“ schreibt einen Schritt, Strg+Z nimmt ihn zurück.
use super::ansicht::{malen, treffer};
use super::auftrag::Ergebnis;
use super::*;
use crate::app::{bold, sem, txt, Plan, EDGE, HAUPT, INK, PAPER, RED, SUB, TEAL, WHITE};
use eframe::egui::*;
use std::sync::mpsc;

mod formular;
mod spalte;

pub(crate) use formular::Formular;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Blickfeld {
    zoom: f32,
    verschub: Vec2,
}
impl Default for Blickfeld {
    fn default() -> Self {
        Self { zoom: 1., verschub: Vec2::ZERO }
    }
}
/// Vorschau zu genau einem Planstand und einer Eingabe.
struct Vorschau {
    revision: [u64; 2],
    auftrag: R<Auftrag>,
    ergebnis: R<Box<Ergebnis>>,
}
/// Vorschau, die im Hintergrund entsteht. Das Fenster bleibt bedienbar.
struct Rechnung {
    revision: [u64; 2],
    auftrag: Auftrag,
    empfang: mpsc::Receiver<R<Box<Ergebnis>>>,
}
/// Bis zu so vielen Bauteilen rechnet die Vorschau sofort.
const SOFORT: usize = 400;

#[derive(Default)]
pub(crate) struct Editor {
    pub open: bool,
    pub(super) ebene: usize,
    pub(super) wahl: Option<u32>,
    pub(super) formular: Option<Formular>,
    blick: Blickfeld,
    vorschau: Option<Vorschau>,
    rechnung: Option<Rechnung>,
    verwerfen: bool,
    fehler: String,
    /// Planstand nach dem letzten Schritt aus diesem Bereich.
    letzter: Option<[u64; 2]>,
}
impl Editor {
    /// Eingaben, die noch nicht übernommen sind.
    pub fn pending(&self) -> bool {
        self.open && self.formular.is_some()
    }
    fn beenden(&mut self) {
        self.formular = None;
        self.vorschau = None;
        self.rechnung = None;
        self.verwerfen = false;
        self.fehler.clear();
    }
}

enum Tat {
    Formular(Formular),
    Waehlen(Option<u32>),
    Ebene(usize),
    Klick(Pt, f32),
    Uebernehmen,
    Verwerfen,
    Weiter,
    Zurueck,
    Schliessen,
}
struct Umfeld<'a> {
    doc: &'a Doc,
    book: &'a Book,
    w: f32,
    h: f32,
    zurueck: bool,
}

fn knopf(text: &str, haupt: bool) -> Button<'static> {
    Button::new(bold(text, 13.).color(if haupt { WHITE } else { INK }))
        .fill(if haupt { HAUPT } else { PAPER })
        .min_size(vec2(0., 36.))
        .corner_radius(9)
}

impl Plan {
    fn raumtypen_stand(&self) -> [u64; 2] {
        [self.revision.epoch(), self.revision.current()]
    }

    /// Öffnet den Bereich auf dem aktiven Geschoss, auf Wunsch mit Formular.
    pub(crate) fn raumtypen_oeffnen(&mut self, formular: Option<Formular>) {
        if self.raumtypen.open {
            return;
        }
        if self.tech.pending() || self.proposal.is_some() || self.job.is_some() {
            self.note("Zuerst die laufende Änderung abschließen.", true);
            return;
        }
        let wahl = formular.as_ref().and_then(Formular::vorkommen);
        *self.raumtypen = Editor { open: true, ebene: self.book.index(), wahl, formular, ..Default::default() };
    }

    /// Wählt ein Vorkommen und zeigt sein Geschoss.
    pub(crate) fn raumtypen_waehlen(&mut self, id: Option<u32>) {
        self.raumtypen.wahl = id;
        let v = id.and_then(|id| self.book.raumtypen.vorkommen.get(&id));
        if let Some(ix) = v.and_then(|v| ebene(&self.book, &v.geschoss)) {
            self.raumtypen.ebene = ix;
        }
    }

    /// Kontextmenü im Raum: Typ anlegen oder das Vorkommen öffnen.
    pub(crate) fn kontext_raumtyp(&mut self, ui: &mut Ui, punkt: Pt) {
        use crate::kontext::punkt as zeile;
        if let Some(id) = treffer(&self.book, self.book.index(), punkt) {
            let name = self.book.raumtypen.vorkommen[&id].name.clone();
            if zeile(ui, &format!("{name} · Typ und Abweichungen …"), "") {
                self.raumtypen_oeffnen(None);
                self.raumtypen_waehlen(Some(id));
            }
        } else if crate::raeume::im_modell(&self.doc, &self.book).iter().any(|r| r.innen && crate::gelaende::contains_path(&r.punkte, &[punkt]))
            && zeile(ui, "Raumtyp aus diesem Raum …", "")
        {
            self.raumtypen_oeffnen(Some(Formular::anlegen(Some(punkt))));
        }
    }

    /// Kontextmenü an einem Bauteil, das zu einem Vorkommen gehört.
    pub(crate) fn kontext_raumtypteil(&mut self, ui: &mut Ui, id: u32) {
        use crate::kontext::punkt as zeile;
        let Some((vorkommen, teil)) = self.book.raumtypen.besitzer(id) else { return };
        let v = &self.book.raumtypen.vorkommen[&vorkommen];
        let (name, eigen) = (v.name.clone(), !v.teile[&teil].eigen.is_empty());
        ui.separator();
        if zeile(ui, &format!("{name} · Typ und Abweichungen …"), "") {
            self.raumtypen_oeffnen(None);
            self.raumtypen_waehlen(Some(vorkommen));
        }
        if eigen {
            if zeile(ui, "Änderung in den Typ übernehmen …", "") {
                self.raumtypen_oeffnen(Some(Formular::Fest(Auftrag::Uebernehmen { vorkommen, dazu: None })));
            }
            if zeile(ui, "Auf den Typ zurücksetzen …", "") {
                self.raumtypen_oeffnen(Some(Formular::Fest(Auftrag::Zuruecksetzen { vorkommen, teil: Some(teil) })));
            }
        }
    }

    /// Rechnet nur bei geändertem Plan oder geänderter Eingabe. Mit `c` läuft
    /// ein großes Projekt im Hintergrund, die letzte Vorschau bleibt sichtbar.
    fn raumtypen_rechnen(&self, c: Option<&Context>, e: &mut Editor) {
        let Some(f) = &e.formular else {
            (e.vorschau, e.rechnung) = (None, None);
            return;
        };
        let revision = self.raumtypen_stand();
        let auftrag = f.auftrag(&self.book, e.ebene);
        if e.vorschau.as_ref().is_some_and(|v| v.revision == revision && v.auftrag == auftrag) {
            e.rechnung = None;
            return;
        }
        let umfang = || (0..ebenen(&self.book)).map(|ix| plan(&self.doc, &self.book, ix).items.len()).sum::<usize>();
        let (Some(c), Ok(neu)) = (c.filter(|_| umfang() > SOFORT), &auftrag) else {
            let ergebnis = auftrag.clone().and_then(|a| a.anwenden(&self.doc, &self.book)).map(Box::new);
            e.rechnung = None;
            e.vorschau = Some(Vorschau { revision, auftrag, ergebnis });
            return;
        };
        if let Some(r) = &e.rechnung {
            let ergebnis = match r.empfang.try_recv() {
                Ok(ergebnis) => ergebnis,
                // Eine Rechnung nach der anderen, auch bei schneller Eingabe.
                Err(mpsc::TryRecvError::Empty) => return,
                Err(mpsc::TryRecvError::Disconnected) => Err("Die Vorschau ließ sich nicht berechnen. Eine Angabe ändern und erneut prüfen.".into()),
            };
            let passt = r.revision == revision && r.auftrag == *neu;
            e.rechnung = None;
            if passt {
                e.vorschau = Some(Vorschau { revision, auftrag, ergebnis });
                return;
            }
        }
        let (tx, empfang) = mpsc::channel();
        let (a, d, b, c) = (neu.clone(), self.doc.clone(), self.book.clone(), c.clone());
        std::thread::spawn(move || {
            let _ = tx.send(a.anwenden(&d, &b).map(Box::new));
            c.request_repaint();
        });
        e.rechnung = Some(Rechnung { revision, auftrag: neu.clone(), empfang });
    }

    fn raumtypen_tat(&mut self, e: &mut Editor, tat: Tat) -> R<()> {
        e.fehler.clear();
        match tat {
            Tat::Formular(f) => {
                e.verwerfen = false;
                (e.vorschau, e.rechnung) = (None, None);
                e.wahl = f.vorkommen().or(e.wahl);
                e.formular = Some(f);
            }
            Tat::Waehlen(id) => {
                e.wahl = id;
                let ort = id.and_then(|id| self.book.raumtypen.vorkommen.get(&id));
                if let Some(ix) = ort.and_then(|v| ebene(&self.book, &v.geschoss)) {
                    e.ebene = ix;
                }
            }
            Tat::Ebene(i) => e.ebene = i,
            Tat::Klick(p, scale) => {
                let doc = plan(&self.doc, &self.book, e.ebene);
                match &mut e.formular {
                    Some(f) => f.klick(doc, p, scale),
                    None => e.wahl = treffer(&self.book, e.ebene, p),
                }
            }
            Tat::Uebernehmen => {
                // Die geprüfte Vorschau gilt, sie wird nicht noch einmal gerechnet.
                self.raumtypen_rechnen(None, e);
                let v = e.vorschau.take().ok_or("Die Angaben sind noch nicht vollständig.")?;
                let bisher = self.book.raumtypen.letztes_vorkommen;
                v.ergebnis?.eintragen(self)?;
                e.beenden();
                let rt = &self.book.raumtypen;
                if rt.letztes_vorkommen > bisher {
                    e.wahl = Some(bisher + 1);
                }
                e.wahl = e.wahl.filter(|id| rt.vorkommen.contains_key(id));
                e.letzter = Some(self.raumtypen_stand());
            }
            Tat::Verwerfen => e.beenden(),
            Tat::Weiter => e.verwerfen = false,
            Tat::Zurueck => {
                self.history(false);
                e.letzter = None;
                e.wahl = e.wahl.filter(|id| self.book.raumtypen.vorkommen.contains_key(id));
            }
            Tat::Schliessen => {}
        }
        Ok(())
    }

    /// Einmal je Bild.
    pub(crate) fn raumtypen_ui(&mut self, c: &Context) {
        if !self.raumtypen.open {
            return;
        }
        let mut e = std::mem::take(&mut self.raumtypen);
        e.ebene = e.ebene.min(ebenen(&self.book) - 1);
        self.raumtypen_rechnen(Some(c), &mut e);
        let id = Id::new("raumtypen");
        let zurueck = e.formular.is_none() && e.letzter == Some(self.raumtypen_stand());
        let u = Umfeld {
            doc: &self.doc,
            book: &self.book,
            w: crate::bereich::breite(c, 600.),
            h: crate::bereich::hoehe(c, id, 96., 320.),
            zurueck,
        };
        let antwort = crate::bereich::show(c, id, |ui| {
            ui.set_width(u.w);
            inhalt(ui, c, &u, &mut e)
        });
        let ende = antwort.should_close();
        let mut tat = antwort.inner;
        if zurueck
            && !self.entry.open
            && !c.wants_keyboard_input()
            && c.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Z))
        {
            tat = Some(Tat::Zurueck);
        }
        let zu = ende || matches!(tat, Some(Tat::Schliessen));
        if let Some(t) = tat {
            if let Err(f) = self.raumtypen_tat(&mut e, t) {
                e.fehler = f;
            }
        }
        if zu {
            if e.pending() {
                e.verwerfen = true;
            } else {
                *e = Editor::default();
            }
        }
        self.raumtypen = e;
    }
}

/// Kopf, darunter Grundriss und Spalte. Im schmalen Fenster untereinander.
fn inhalt(ui: &mut Ui, c: &Context, u: &Umfeld, e: &mut Editor) -> Option<Tat> {
    const SPALTE: f32 = 420.;
    let mut tat = None;
    ui.horizontal(|ui| {
        ui.label(crate::bereich::titel(c, "Raum- und Geschosstypen"));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui.add(knopf("Schließen", false)).clicked() {
                tat = Some(Tat::Schliessen);
            }
            if u.zurueck && ui.add(knopf("Rückgängig", false)).on_hover_text("Letzte Änderung zurücknehmen (Strg+Z)").clicked() {
                tat = Some(Tat::Zurueck);
            }
        });
    });
    ui.separator();
    let neu = if u.w < 860. {
        let oben = vec2(u.w, (u.h * if e.formular.is_some() { 0.34 } else { 0.42 }).max(130.));
        let unten = (u.h - oben.y - 12.).max(170.);
        let plan = teil(ui, oben, |ui| grundriss(ui, oben, u, e));
        teil(ui, vec2(u.w, unten), |ui| rechts(ui, unten, u, e)).or(plan)
    } else {
        ui.horizontal_top(|ui| {
            let links = vec2(u.w - SPALTE - 32., u.h);
            let plan = teil(ui, links, |ui| grundriss(ui, links, u, e));
            ui.add_space(12.);
            teil(ui, vec2(SPALTE, u.h), |ui| rechts(ui, u.h, u, e)).or(plan)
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
fn rechts(ui: &mut Ui, h: f32, u: &Umfeld, e: &mut Editor) -> Option<Tat> {
    ScrollArea::vertical()
        .id_salt("raumtypen-spalte")
        .max_height(h)
        .auto_shrink([false, false])
        .show(ui, |ui| if e.formular.is_some() { formular::zeigen(ui, u, e) } else { spalte::zeigen(ui, u, e) })
        .inner
}

fn grundriss(ui: &mut Ui, groesse: Vec2, u: &Umfeld, e: &mut Editor) -> Option<Tat> {
    let (r, p) = ui.allocate_painter(groesse, Sense::click_and_drag());
    let flaeche = r.rect;
    p.rect_filled(flaeche, 9, WHITE);
    let Editor { blick, wahl, formular, vorschau, rechnung, ebene: ix, .. } = e;
    let vorher = plan(u.doc, u.book, *ix);
    let neu = vorschau.as_ref().and_then(|v| v.ergebnis.as_ref().ok());
    // Entfällt das Geschoss der Vorschau, bleibt der Projektstand sichtbar.
    let neu = neu.filter(|n| *ix < ebenen(&n.book));
    let (doc, book) = neu.map_or((vorher, u.book), |n| (plan(&n.doc, &n.book, *ix), &n.book));
    let punkte = || vorher.items.iter().chain(&doc.items).flat_map(|i| [i.a, i.b]);
    let anfang = punkte().next();
    let (min, max) = anfang.map_or((Pt::new(0., 0.), Pt::new(10., 8.)), |a| {
        punkte().fold((a, a), |(lo, hi), q| {
            (Pt::new(lo.x.min(q.x), lo.y.min(q.y)), Pt::new(hi.x.max(q.x), hi.y.max(q.y)))
        })
    });
    let m = (min + max) * 0.5;
    let frei = flaeche.size() - vec2(70., 100.);
    let passend = (frei.x / ((max.x - min.x) as f32).max(1.)).min(frei.y / ((max.y - min.y) as f32).max(1.)).max(0.01);
    if r.dragged() {
        blick.verschub += r.drag_delta();
    }
    if let Some(zeiger) = r.hover_pos() {
        let alt = blick.zoom;
        blick.zoom = (alt * ui.input(|i| i.zoom_delta())).clamp(0.3, 24.);
        let ab = zeiger - flaeche.center() - blick.verschub;
        blick.verschub += ab * (1. - blick.zoom / alt);
    }
    let scale = passend * blick.zoom;
    let o = flaeche.center() + blick.verschub - vec2(m.x as f32, m.y as f32) * scale;
    let map = |q: Pt| o + vec2(q.x as f32, q.y as f32) * scale;
    // Neue und geänderte Bauteile der Vorschau hervorheben.
    let geaendert: Vec<u32> = if neu.is_some() {
        doc.items.iter().filter(|i| finde(vorher, i.id) != Some(*i)).map(|i| i.id).collect()
    } else {
        Vec::new()
    };
    let mut blass = p.clone();
    blass.multiply_opacity(0.6);
    crate::planbild::draw_layers(&blass, doc, book, o, scale, None, &geaendert, None);
    if let Some(f) = formular {
        f.malen(&p, vorher, map);
    }
    malen(&p, doc, book, *ix, scale, true, *wahl, map);
    p.rect_stroke(flaeche, 9, Stroke::new(1_f32, EDGE), StrokeKind::Inside);
    let hinweis = formular.as_ref().map_or("Klick wählt ein Vorkommen.", Formular::hinweis);
    p.text(flaeche.left_bottom() + vec2(10., -8.), Align2::LEFT_BOTTOM, hinweis, FontId::proportional(12.), SUB);
    if neu.is_some() || rechnung.is_some() {
        let text = if rechnung.is_some() { "Vorschau wird berechnet …" } else { "Vorschau" };
        p.text(flaeche.center_top() + vec2(0., 14.), Align2::CENTER_TOP, text, sem(13.), TEAL);
    }
    let klick = r.clicked().then(|| r.interact_pointer_pos()).flatten().map(|q| {
        let q = (q - o) / scale;
        Tat::Klick(Pt::new(q.x as f64, q.y as f64), scale)
    });
    let mut tat = None;
    let ort = Rect::from_min_size(flaeche.left_top() + vec2(8., 8.), vec2(220., 30.));
    ui.scope_builder(UiBuilder::new().max_rect(ort), |ui| {
        ComboBox::from_id_salt("raumtypen-ebene").selected_text(book.level_name(*ix)).width(200.).show_ui(ui, |ui| {
            for i in (0..ebenen(book)).rev() {
                if ui.selectable_label(i == *ix, book.level_name(i)).clicked() {
                    tat = Some(Tat::Ebene(i));
                }
            }
        });
    });
    if *blick != Blickfeld::default() {
        let ort = Rect::from_min_size(flaeche.right_top() + vec2(-106., 8.), vec2(98., 30.));
        if ui.put(ort, Button::new("Alles zeigen")).clicked() {
            *blick = Blickfeld::default();
            return None;
        }
    }
    tat.or(klick)
}
