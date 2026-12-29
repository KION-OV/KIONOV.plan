//! Fenster „Leistungsverzeichnis“. Ein Klick auf eine Position öffnet das
//! Geschoss, wählt die Wand aus und markiert die abgezogenen Öffnungen im
//! Grundriss und in der Wandansicht.
use super::angaben::Angabe;
use super::auftrag::{Auftrag, R};
use super::vergleich::{self, vergleichen, Unterschied};
use super::{lesen, loecher, Ansatz, Gewerk, Position, Verzeichnis};
use crate::app::{bold, txt, Plan, Tool, EDGE, INK, PAPER, RED, SOFT, SUB, TEAL, WARNUNG};
use crate::detail::Book;
use crate::kern::{Doc, Item, Kind, Pt};
use crate::listen::{plan, Bezug};
use crate::mitrechnung::{
    kosten::{self, geld, katalog},
    mengenliste::{zahl, Speicher},
    Abbruch,
};
use eframe::egui::*;
use std::sync::Arc;

const BREITE: f32 = 580.;
const HOCH: f32 = 24.;
/// Position, Kurztext, Menge, Einheit und Betrag.
const SPALTEN: [(f32, bool); 5] = [(58., false), (270., false), (92., true), (34., false), (114., true)];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Reiter {
    #[default]
    Positionen,
    Unterschiede,
}
#[derive(Default)]
struct Eingabe {
    /// Position und gespeicherte Angabe, zu denen der Entwurf gehört.
    fuer: Option<(String, Angabe)>,
    kurztext: String,
    langtext: String,
}

#[derive(Default)]
pub(crate) struct Werkzeug {
    pub fenster: bool,
    pub(super) reiter: Reiter,
    filter: String,
    /// Schlüssel der Position und Kennung des Bauteils darin.
    position: Option<String>,
    teil: Option<String>,
    /// Hervorgehobene Öffnung.
    loch: Option<u32>,
    rollen: bool,
    gesehen: Option<u32>,
    /// Name des Stands für den Vergleich.
    stand: Option<String>,
    neuer_stand: String,
    eingabe: Eingabe,
    speicher: Speicher,
    /// Modell und Preisverzeichnis, zu denen `lv` gehört.
    fuer: Option<([u64; 2], Option<String>)>,
    lv: Arc<Verzeichnis>,
    unterschiede: Option<(String, Arc<Vec<Unterschied>>)>,
}
impl Werkzeug {
    pub(crate) fn verzeichnis(&self) -> &Verzeichnis {
        &self.lv
    }
    pub(crate) fn gewaehlt(&self) -> Option<(&Position, Option<&Ansatz>)> {
        let p = self.lv.position(self.position.as_ref()?)?;
        let a = self.teil.as_ref().and_then(|t| p.ansaetze.iter().find(|a| a.teil == *t));
        Some((p, a))
    }
    /// Reiter und Stand für die Prüfbilder.
    pub(crate) fn zeigen(&mut self, reiter: Reiter, stand: Option<&str>) {
        (self.fenster, self.reiter) = (true, reiter);
        self.stand = stand.map(str::to_owned);
    }
    fn vergleich(&mut self, book: &Book) -> Option<Arc<Vec<Unterschied>>> {
        let s = book.costs.leistungen.stand(self.stand.as_ref()?)?;
        if self.unterschiede.as_ref().is_none_or(|u| u.0 != s.name) {
            self.unterschiede = Some((s.name.clone(), Arc::new(vergleichen(s, &self.lv, book))));
        }
        self.unterschiede.as_ref().map(|u| u.1.clone())
    }
}

enum Klick {
    /// Position, Bauteil und Öffnung.
    Zeigen(String, Option<String>, Option<u32>),
    Tun(Auftrag),
    Pdf,
    Csv,
    Baukosten,
}

impl Plan {
    pub(crate) fn leistungen_oeffnen(&mut self) {
        self.tool(Tool::Select);
        self.listen.fenster = false;
        self.fortschreibung.fenster = false; // PLN-10
        self.leistungen.fenster = true;
    }
    /// Eintrag unter den Geschossen im Projektbrowser.
    pub(crate) fn leistungen_browser(&mut self, ui: &mut Ui, frei: bool) {
        ui.horizontal_wrapped(|ui| {
            ui.add_space(6.);
            if ui
                .add_enabled(frei, Button::new(txt("Leistungsverzeichnis …")).frame(false))
                .on_hover_text("Positionen nach Gewerken mit Mengen, Abzügen und Beträgen")
                .clicked()
            {
                self.leistungen_oeffnen();
            }
        });
    }

    /// Rechnet nur nach einer Änderung neu. Beim Ziehen mit der Maus gilt der
    /// letzte Stand weiter.
    pub(crate) fn leistungen_rechnen(&mut self, halten: bool) -> Arc<Verzeichnis> {
        let k = katalog::fuer(&self.book);
        let fuer = Some((self.modellrevision(), k.as_ref().map(|k| k.kopf.inhalt.clone())));
        let w = &mut self.leistungen;
        if w.fuer != fuer && !(halten && w.fuer.is_some()) {
            let g = kosten::gebaeude(&mut w.speicher, &self.doc, &self.book, k.as_deref(), &Abbruch::default());
            w.lv = Arc::new(g.map(|g| lesen(&self.doc, &self.book, &g, k.as_deref())).unwrap_or_default());
            w.fuer = fuer;
            w.unterschiede = None;
        }
        self.leistungen.lv.clone()
    }

    /// Springt von einer Position zum Bauteil. Ohne `teil` zum ersten Bauteil,
    /// das im Grundriss steht. Die abgezogenen Öffnungen werden markiert.
    pub(crate) fn leistung_zeigen(&mut self, position: &str, teil: Option<&str>) -> R<()> {
        if self.proposal.is_some() || self.job.is_some() {
            return Err("Bitte zuerst den offenen Vorschlag abschließen.".into());
        }
        let lv = self.leistungen_rechnen(false);
        let p = lv.position(position).ok_or("Diese Position gibt es nicht mehr.")?;
        let a = match teil {
            Some(t) => p.ansaetze.iter().find(|a| a.teil == t).ok_or("Dieses Bauteil gibt es nicht mehr.")?,
            None => {
                let im_plan = p.ansaetze.iter().find(|a| a.objekt.is_some());
                im_plan.or(p.ansaetze.first()).ok_or("Die Position hat keine Bauteile.")?
            }
        };
        self.tool(Tool::Select);
        if self.book.house.is_some() && !self.switch_floor(a.geschoss) {
            return Err("Das Geschoss lässt sich gerade nicht öffnen.".into());
        }
        self.perspective = false;
        self.select(a.objekt);
        self.fit = true;
        let w = &mut self.leistungen;
        (w.position, w.teil, w.loch) = (Some(p.schluessel.clone()), Some(a.teil.clone()), None);
        (w.gesehen, w.rollen) = (a.objekt, true);
        if a.objekt.is_none() && a.bezug == Bezug::Keiner {
            self.note("Dieses Bauteil hat keinen eigenen Umriss im Grundriss. Sein Geschoss ist geöffnet.", false);
        }
        Ok(())
    }

    /// Bauteile der Position, das gewählte Bauteil und seine abgezogenen
    /// Öffnungen im Grundriss.
    pub(crate) fn leistungen_zeichnen(&self, p: &Painter, o: Pos2, scale: f32) {
        let w = &self.leistungen;
        if !w.fenster {
            return;
        }
        let Some((q, gewaehlt)) = w.gewaehlt() else { return };
        let ix = self.book.index();
        let map = |q: Pt| o + vec2(q.x as f32, q.y as f32) * scale;
        for a in q.ansaetze.iter().filter(|a| a.geschoss == ix) {
            let hier = gewaehlt.is_some_and(|g| g.teil == a.teil);
            let strich = Stroke::new(if hier { 4f32 } else { 1.5f32 }, TEAL);
            match &a.bezug {
                Bezug::Strecke(x, y) => {
                    p.line_segment([map(*x), map(*y)], strich);
                }
                Bezug::Flaeche(k) => {
                    p.add(Shape::closed_line(k.iter().map(|q| map(*q)).collect(), strich));
                }
                Bezug::Keiner => {}
            }
        }
        let Some(a) = gewaehlt.filter(|a| a.geschoss == ix) else { return };
        for id in a.menge.abzuege.iter().filter_map(|x| x.objekt) {
            let Some(i) = self.doc.items.iter().find(|i| i.id == id) else { continue };
            let Some(wand) = self.doc.items.iter().find(|v| v.id == i.host) else { continue };
            let l = i.a.dist(i.b);
            if l < 1e-9 {
                continue;
            }
            // Fläche der Öffnung über die ganze Wanddicke.
            let n = Pt::new(-(i.b.y - i.a.y) / l, (i.b.x - i.a.x) / l) * (wand.thick * 0.5);
            let m = n * -1.;
            let ecken = [i.a + n, i.b + n, i.b + m, i.a + m].map(map).to_vec();
            let stark = w.loch == Some(id);
            let farbe = WARNUNG.gamma_multiply(if stark { 0.75 } else { 0.4 });
            p.add(Shape::convex_polygon(ecken, farbe, Stroke::new(if stark { 2.5f32 } else { 1.5f32 }, WARNUNG)));
        }
    }

    pub(crate) fn leistungen_fenster(&mut self, c: &Context) {
        if !self.leistungen.fenster {
            return;
        }
        let lv = self.leistungen_rechnen(c.input(|i| i.pointer.any_down()));
        let frei = self.proposal.is_none() && self.job.is_none();
        let mut w = std::mem::take(&mut self.leistungen);
        // Eine Auswahl im Grundriss wechselt zum Bauteil derselben Position.
        if self.sel != w.gesehen {
            w.gesehen = self.sel;
            let ix = self.book.index();
            let teil = w.gewaehlt().and_then(|(p, _)| {
                p.ansaetze.iter().find(|a| a.objekt.is_some() && a.objekt == self.sel && a.geschoss == ix)
            });
            if let Some(t) = teil.map(|a| a.teil.clone()) {
                (w.teil, w.loch) = (Some(t), None);
            }
        }
        let (mut offen, mut klick) = (true, None);
        Window::new("Leistungsverzeichnis")
            .id(Id::new("leistungen-fenster"))
            .open(&mut offen)
            .anchor(Align2::RIGHT_TOP, vec2(-12., 96.))
            .default_width(BREITE)
            .resizable(false)
            .collapsible(false)
            .show(c, |ui| {
                ui.set_width(BREITE);
                inhalt(ui, &mut w, &lv, &self.doc, &self.book, frei, &mut klick);
            });
        w.fenster = offen;
        self.leistungen = w;
        let ergebnis = match klick {
            Some(Klick::Zeigen(p, teil, loch)) => {
                let r = self.leistung_zeigen(&p, teil.as_deref());
                self.leistungen.loch = loch;
                r
            }
            Some(Klick::Tun(a)) => a.ausfuehren(self).map(|text| {
                match &a {
                    Auftrag::StandFesthalten { name } => {
                        self.leistungen.stand = Some(name.trim().into());
                        self.leistungen.neuer_stand.clear();
                    }
                    Auftrag::StandLoeschen { .. } => self.leistungen.stand = None,
                    _ => {}
                }
                self.note(format!("{text}. Strg+Z nimmt es zurück."), false);
            }),
            Some(Klick::Pdf) => self.leistungen_pdf(&lv),
            Some(Klick::Csv) => self.leistungen_csv(&lv),
            Some(Klick::Baukosten) => {
                self.open_costs();
                Ok(())
            }
            None => Ok(()),
        };
        if let Err(e) = ergebnis {
            self.note(e, true);
        }
    }

    fn leistungen_pdf(&mut self, lv: &Verzeichnis) -> R<()> {
        self.export_ready()?;
        let daten = super::blatt::pdf(lv, &self.book)?;
        let name = format!("{}-Leistungsverzeichnis.pdf", self.book.meta.stem());
        let Some(p) = rfd::FileDialog::new().add_filter("PDF", &["pdf"]).set_file_name(name).save_file() else {
            return Ok(());
        };
        crate::dateien::publish(&p, &daten, |_| Ok(()))?;
        self.note(format!("Gespeichert   {}", p.display()), false);
        Ok(())
    }
    fn leistungen_csv(&mut self, lv: &Verzeichnis) -> R<()> {
        self.export_ready()?;
        let u = self.leistungen.vergleich(&self.book);
        let stand = self.leistungen.stand.as_ref().and_then(|n| self.book.costs.leistungen.stand(n));
        let stand = stand.zip(u.as_ref()).map(|(s, u)| (s.name.as_str(), s.datum.as_str(), u.as_slice()));
        let dateien = super::ausgabe::dateien(lv, &self.book, stand);
        let name = format!("{}-Leistungsverzeichnis", self.book.meta.stem());
        let Some(ordner) = rfd::FileDialog::new().pick_folder() else { return Ok(()) };
        let p = crate::ausgabe::save_folder(&ordner, &name, dateien)?;
        self.note(format!("Gespeichert   {}", p.display()), false);
        Ok(())
    }
}

fn inhalt(
    ui: &mut Ui,
    w: &mut Werkzeug,
    lv: &Verzeichnis,
    doc: &Doc,
    book: &Book,
    frei: bool,
    klick: &mut Option<Klick>,
) {
    kopf(ui, lv);
    ui.separator();
    ui.horizontal(|ui| {
        ui.selectable_value(&mut w.reiter, Reiter::Positionen, txt("Positionen"));
        ui.selectable_value(&mut w.reiter, Reiter::Unterschiede, txt("Unterschiede"));
        if w.reiter == Reiter::Positionen {
            ui.add(TextEdit::singleline(&mut w.filter).hint_text("Suchen …").desired_width(180.));
        }
    });
    match w.reiter {
        Reiter::Positionen => {
            positionen(ui, w, lv, klick);
            if let Some((p, a)) = w.position.as_ref().and_then(|k| lv.position(k)).map(|p| {
                (p, w.teil.as_ref().and_then(|t| p.ansaetze.iter().find(|a| a.teil == *t)))
            }) {
                ui.separator();
                let (loch, eingabe) = (&mut w.loch, &mut w.eingabe);
                ScrollArea::vertical().id_salt("leistungen-einzelheiten").max_height(300.).show(ui, |ui| {
                    ui.set_width(BREITE - 14.);
                    einzelheiten(ui, p, a, (doc, book), frei, loch, eingabe, klick);
                });
            }
        }
        Reiter::Unterschiede => unterschiede(ui, w, book, frei, klick),
    }
    ui.separator();
    ui.horizontal(|ui| {
        let leer = lv.positionen.is_empty();
        if ui.add_enabled(frei && !leer, Button::new("PDF speichern …")).clicked() {
            *klick = Some(Klick::Pdf);
        }
        if ui
            .add_enabled(frei && !leer, Button::new("CSV speichern …"))
            .on_hover_text("Ein Ordner mit Positionen und Mengenansätzen, bei gewähltem Stand auch mit den Unterschieden")
            .clicked()
        {
            *klick = Some(Klick::Csv);
        }
        if ui.add_enabled(frei, Button::new("Preise zuordnen …")).clicked() {
            *klick = Some(Klick::Baukosten);
        }
    });
}

fn kopf(ui: &mut Ui, lv: &Verzeichnis) {
    ui.horizontal_wrapped(|ui| {
        if lv.positionen.iter().any(|p| p.cent.is_some()) {
            ui.label(bold(geld(lv.netto), 18.));
            ui.label(txt("netto"));
        }
        ui.label(txt(format!("{} Positionen", lv.positionen.len())));
        if lv.offen() > 0 {
            ui.label(bold(format!("{} nicht vollständig", lv.offen()), 13.).color(RED))
                .on_hover_text("Bei diesen Positionen fehlt eine Menge oder ein Preis. Der fehlende Teil steht nicht in der Summe.");
        }
        if !lv.enthalten.is_empty() {
            let text: Vec<String> =
                lv.enthalten.iter().map(|e| format!("{} ({}): {}", e.titel, e.anzahl, e.grund)).collect();
            ui.label(txt("Ohne eigene Position").underline()).on_hover_text(text.join("\n"));
        }
    });
    if let Some(t) = &lv.haus {
        ui.label(txt(t));
    }
    if let Some(t) = &lv.quelle {
        ui.label(txt(t));
    }
}

fn mengentext(p: &Position) -> String {
    match p.menge {
        Some(m) if p.ohne_menge() > 0 => format!("{} *", zahl(m, 3)),
        Some(m) => zahl(m, 3),
        None => "offen".into(),
    }
}
fn betragstext(cent: Option<i64>, offen: usize) -> String {
    match cent {
        Some(c) if offen > 0 => format!("{} *", geld(c)),
        Some(c) => geld(c),
        None => "offen".into(),
    }
}

/// Eine Zeile der Liste.
enum Reihe<'a> {
    Gewerk(super::Gewerksumme),
    Position(&'a Position),
}

fn positionen(ui: &mut Ui, w: &mut Werkzeug, lv: &Verzeichnis, klick: &mut Option<Klick>) {
    let suche = w.filter.trim().to_lowercase();
    let passt = |p: &&Position| {
        let felder = [&p.nummer, &p.kurztext, &p.langtext, &p.schluessel];
        suche.is_empty()
            || p.gewerk.titel().to_lowercase().contains(&suche)
            || felder.iter().any(|t| t.to_lowercase().contains(&suche))
            || p.amtlich.as_ref().is_some_and(|t| t.to_lowercase().contains(&suche))
    };
    let mut reihen = Vec::new();
    for g in lv.summen() {
        let hier: Vec<_> = lv.positionen.iter().filter(|p| p.gewerk == g.gewerk).filter(passt).collect();
        if !hier.is_empty() {
            reihen.push(Reihe::Gewerk(g));
            reihen.extend(hier.into_iter().map(Reihe::Position));
        }
    }
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), HOCH), Sense::hover());
    zellen(ui, r, ["Position", "Kurztext", "Menge", "", "Betrag"].map(str::to_owned), 12., SUB);
    ui.painter().hline(r.x_range(), r.bottom(), Stroke::new(1f32, EDGE));
    let ziel = reihen
        .iter()
        .position(|r| matches!(r, Reihe::Position(p) if Some(&p.schluessel) == w.position.as_ref()));
    let mut flaeche = ScrollArea::vertical().id_salt("leistungen-zeilen").max_height(260.).auto_shrink([false, true]);
    if let Some(i) = ziel.filter(|_| std::mem::take(&mut w.rollen)) {
        flaeche = flaeche.vertical_scroll_offset((i as f32 * HOCH - 100.).max(0.));
    }
    ui.spacing_mut().item_spacing.y = 0.;
    flaeche.show_rows(ui, HOCH, reihen.len(), |ui, bereich| {
        for i in bereich {
            match &reihen[i] {
                Reihe::Gewerk(g) => {
                    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), HOCH), Sense::hover());
                    ui.painter().rect_filled(r, 0, PAPER);
                    let titel = format!("{:02}", g.gewerk.nummer());
                    let betrag = betragstext(g.cent, g.offen);
                    zellen(ui, r, [titel, g.gewerk.titel().into(), String::new(), String::new(), betrag], 12.5, INK);
                }
                Reihe::Position(p) => {
                    let texte = [
                        p.nummer.clone(),
                        p.kurztext.clone(),
                        mengentext(p),
                        p.einheit.kurz().into(),
                        betragstext(p.cent, p.offene()),
                    ];
                    if zeile(ui, texte, Some(i) == ziel, p.offene() > 0) {
                        *klick = Some(Klick::Zeigen(p.schluessel.clone(), None, None));
                    }
                }
            }
        }
    });
    ui.spacing_mut().item_spacing.y = 6.;
    if lv.positionen.is_empty() {
        ui.label(txt("Sobald die erste Wand steht, erscheinen hier ihre Positionen."));
    } else if reihen.is_empty() {
        ui.label(txt("Keine Treffer."));
    } else if lv.offen() > 0 {
        ui.label(txt("* Teilmenge oder Teilbetrag. Offene Bauteile sind nicht enthalten."));
    }
}

fn zellen(ui: &Ui, r: Rect, texte: [String; 5], groesse: f32, farbe: Color32) {
    let mut x = r.left() + 4.;
    for ((breite, rechts), text) in SPALTEN.into_iter().zip(texte) {
        let feld = Rect::from_min_max(pos2(x, r.top()), pos2(x + breite - 6., r.bottom()));
        let (ort, seite) = if rechts {
            (feld.right_center(), Align2::RIGHT_CENTER)
        } else {
            (feld.left_center(), Align2::LEFT_CENTER)
        };
        let maler = ui.painter().with_clip_rect(feld.intersect(ui.clip_rect()));
        maler.text(ort, seite, text, FontId::proportional(groesse), farbe);
        x += breite;
    }
}
fn zeile(ui: &mut Ui, texte: [String; 5], gewaehlt: bool, offen: bool) -> bool {
    let (r, antwort) = ui.allocate_exact_size(vec2(ui.available_width(), HOCH), Sense::click());
    let ganz = texte.join(" · ");
    antwort.widget_info(|| WidgetInfo::selected(WidgetType::SelectableLabel, true, gewaehlt, &ganz));
    if gewaehlt || antwort.hovered() || antwort.has_focus() {
        ui.painter().rect_filled(r, 4, SOFT);
    }
    let farbe = if gewaehlt {
        TEAL
    } else if offen {
        WARNUNG
    } else {
        INK
    };
    zellen(ui, r, texte, 12., farbe);
    antwort.on_hover_text(ganz).clicked()
}

#[allow(clippy::too_many_arguments)]
fn einzelheiten(
    ui: &mut Ui,
    p: &Position,
    gewaehlt: Option<&Ansatz>,
    (doc, book): (&Doc, &Book),
    frei: bool,
    loch: &mut Option<u32>,
    e: &mut Eingabe,
    klick: &mut Option<Klick>,
) {
    ui.label(bold(format!("{} · {}", p.nummer, p.kurztext), 14.));
    let mut preis = match (p.menge, p.preis) {
        (Some(m), Some(v)) => format!("{} {} × {} EUR", zahl(m, 3), p.einheit.kurz(), zahl(v, 2)),
        (Some(m), None) => format!("{} {}, Preis offen", zahl(m, 3), p.einheit.kurz()),
        (None, Some(v)) => format!("Menge offen, {} EUR je {}", zahl(v, 2), p.einheit.kurz()),
        (None, None) => "Menge und Preis offen".into(),
    };
    if let Some(b) = p.brutto() {
        preis.push_str(&format!(
            " · vor Abzug {} {}, Abzüge {} {}",
            zahl(b, 3),
            p.einheit.kurz(),
            zahl(p.abzuege(), 3),
            p.einheit.kurz()
        ));
    }
    ui.label(RichText::new(preis).size(12.5).color(INK));
    let quelle = [p.kodex.as_ref(), p.amtlich.as_ref(), Some(&p.quelle)];
    let quelle: Vec<&str> = quelle.into_iter().flatten().map(String::as_str).filter(|t| !t.is_empty()).collect();
    if !quelle.is_empty() {
        ui.label(txt(quelle.join(" · ")));
    }
    for t in &p.offen {
        ui.label(txt(t).color(RED));
    }
    for t in &p.hinweise {
        ui.label(txt(t).color(WARNUNG));
    }
    if let Some(a) = gewaehlt {
        ansatz(ui, p, a, (doc, book), loch);
    }
    ui.add_space(4.);
    ui.label(bold(format!("{} Bauteile", p.ansaetze.len()), 13.));
    for a in &p.ansaetze {
        let menge = a.menge.wert.map_or_else(|| "offen".into(), |m| format!("{} {}", zahl(m, 3), p.einheit.kurz()));
        let mut t = format!("{} · {} · {menge}", book.level_name(a.geschoss), a.bezeichnung);
        if !a.menge.abzuege.is_empty() {
            t.push_str(&format!(" · {} abgezogen", anzahl(a.menge.abzuege.len(), "Öffnung", "Öffnungen")));
        }
        let hier = gewaehlt.is_some_and(|g| g.teil == a.teil);
        if ui.add_enabled_ui(frei, |ui| ui.selectable_label(hier, txt(t))).inner.clicked() {
            *klick = Some(Klick::Zeigen(p.schluessel.clone(), Some(a.teil.clone()), None));
        }
    }
    ui.add_space(4.);
    texte(ui, p, book, frei, e, klick);
}
fn anzahl(n: usize, eins: &str, viele: &str) -> String {
    format!("{n} {}", if n == 1 { eins } else { viele })
}

/// Gewähltes Bauteil mit Rechenweg, Abzügen und Wandansicht.
fn ansatz(ui: &mut Ui, p: &Position, a: &Ansatz, (doc, book): (&Doc, &Book), loch: &mut Option<u32>) {
    ui.separator();
    ui.label(bold(format!("{} · {}", book.level_name(a.geschoss), a.bezeichnung), 13.));
    let einheit = p.einheit.kurz();
    match (&a.menge.offen, a.menge.brutto) {
        (Some(t), _) => {
            ui.label(txt(t).color(RED));
        }
        (None, brutto) => {
            if !a.menge.herleitung.is_empty() {
                ui.label(txt(&a.menge.herleitung));
            }
            if let Some(b) = brutto {
                ui.label(txt(format!("Vor Abzug {} {einheit}", zahl(b, 3))));
            }
        }
    }
    for x in &a.menge.abzuege {
        let hier = x.objekt.is_some() && x.objekt == *loch;
        let t = format!("– {} {einheit} · {}", zahl(x.wert, 3), x.text);
        if ui.selectable_label(hier, RichText::new(t).size(12.5).color(WARNUNG)).clicked() {
            *loch = if hier { None } else { x.objekt };
        }
    }
    if let Some(m) = a.menge.wert {
        ui.label(bold(format!("Ergibt {} {einheit}", zahl(m, 3)), 13.));
    }
    let d = plan(doc, book, a.geschoss);
    if let Some(wand) = d.items.iter().find(|i| Some(i.id) == a.objekt && i.kind == Kind::Wall) {
        wandansicht(ui, d, wand, a, loch);
    }
}

/// Ansicht der Wand mit den abgezogenen Flächen. Andere Öffnungen stehen
/// ohne Füllung da.
fn wandansicht(ui: &mut Ui, d: &Doc, wand: &Item, a: &Ansatz, loch: &mut Option<u32>) {
    let (l, h) = (wand.a.dist(wand.b) as f32, wand.height as f32);
    if l < 1e-3 || h < 1e-3 {
        return;
    }
    let platz = vec2(ui.available_width() - 8., 110.);
    let mass = (platz.x / l).min(platz.y / h);
    let (r, antwort) = ui.allocate_exact_size(vec2(l * mass + 2., h * mass + 2.), Sense::click());
    let r = r.shrink(1.);
    let p = ui.painter();
    p.rect_filled(r, 0, SOFT);
    let rahmen = |r: Rect| vec![r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()];
    p.add(Shape::closed_line(rahmen(r), Stroke::new(1.5f32, TEAL)));
    let klick = antwort.interact_pointer_pos().filter(|_| antwort.clicked());
    for o in loecher(d, wand.id) {
        let feld = Rect::from_min_max(
            pos2(r.left() + o.x[0] as f32 * mass, r.bottom() - o.z[1] as f32 * mass),
            pos2(r.left() + o.x[1] as f32 * mass, r.bottom() - o.z[0] as f32 * mass),
        );
        let abgezogen = a.menge.abzuege.iter().any(|x| x.objekt == Some(o.id));
        if abgezogen {
            let stark = *loch == Some(o.id);
            p.rect_filled(feld, 0, WARNUNG.gamma_multiply(if stark { 0.75 } else { 0.4 }));
            p.add(Shape::closed_line(rahmen(feld), Stroke::new(1.5f32, WARNUNG)));
            if klick.is_some_and(|q| feld.contains(q)) {
                *loch = Some(o.id);
            }
        } else {
            p.add(Shape::closed_line(rahmen(feld), Stroke::new(1f32, SUB)));
        }
        p.with_clip_rect(feld.intersect(ui.clip_rect())).text(
            feld.center(),
            Align2::CENTER_CENTER,
            &o.name,
            FontId::proportional(11.),
            INK,
        );
    }
    antwort.widget_info(|| WidgetInfo::labeled(WidgetType::Other, true, "Ansicht der Wand mit abgezogenen Öffnungen"));
}

fn texte(ui: &mut Ui, p: &Position, book: &Book, frei: bool, e: &mut Eingabe, klick: &mut Option<Klick>) {
    let gespeichert = book.costs.leistungen.zu(&p.schluessel).cloned().unwrap_or_default();
    let fuer = (p.schluessel.clone(), gespeichert);
    if e.fuer.as_ref() != Some(&fuer) {
        e.kurztext = p.kurztext.clone();
        e.langtext = p.langtext.clone();
        e.fuer = Some(fuer);
    }
    ui.horizontal(|ui| {
        ui.label(txt("Gewerk"));
        let mut wahl = p.gewerk;
        ui.add_enabled_ui(frei, |ui| {
            ComboBox::from_id_salt("leistungen-gewerk").width(210.).selected_text(p.gewerk.titel()).show_ui(ui, |ui| {
                for g in Gewerk::ALLE {
                    ui.selectable_value(&mut wahl, g, g.titel());
                }
            });
        });
        if wahl != p.gewerk {
            *klick = Some(Klick::Tun(Auftrag::Gewerk { position: p.schluessel.clone(), gewerk: Some(wahl) }));
        }
        if p.gewerk_eigen && ui.add_enabled(frei, Button::new("Vorschlag")).clicked() {
            *klick = Some(Klick::Tun(Auftrag::Gewerk { position: p.schluessel.clone(), gewerk: None }));
        }
    });
    ui.add(TextEdit::singleline(&mut e.kurztext).desired_width(BREITE - 30.).hint_text(&p.vorgabe));
    ui.add(TextEdit::multiline(&mut e.langtext).desired_rows(2).desired_width(BREITE - 30.).hint_text("Langtext"));
    ui.horizontal(|ui| {
        let anders = e.kurztext.trim() != p.kurztext || e.langtext.trim() != p.langtext;
        if ui.add_enabled(frei && anders, Button::new("Text übernehmen")).clicked() {
            *klick = Some(Klick::Tun(Auftrag::Text {
                position: p.schluessel.clone(),
                kurztext: Some(e.kurztext.clone()),
                langtext: Some(e.langtext.clone()),
            }));
        }
        let eigen = p.text_eigen() || !p.langtext.is_empty();
        if ui.add_enabled(frei && eigen, Button::new("Eigenen Text löschen")).clicked() {
            *klick = Some(Klick::Tun(Auftrag::Text {
                position: p.schluessel.clone(),
                kurztext: Some(String::new()),
                langtext: Some(String::new()),
            }));
        }
    });
}

fn unterschiede(ui: &mut Ui, w: &mut Werkzeug, book: &Book, frei: bool, klick: &mut Option<Klick>) {
    let staende = &book.costs.leistungen.staende;
    if w.stand.as_ref().is_none_or(|n| book.costs.leistungen.stand(n).is_none()) {
        w.stand = staende.last().map(|s| s.name.clone());
    }
    ui.horizontal(|ui| {
        ui.add(TextEdit::singleline(&mut w.neuer_stand).hint_text("Name, z. B. Vorentwurf").desired_width(190.));
        let gut = frei && !w.neuer_stand.trim().is_empty();
        if ui.add_enabled(gut, Button::new("Heutigen Stand festhalten")).clicked() {
            *klick = Some(Klick::Tun(Auftrag::StandFesthalten { name: w.neuer_stand.clone() }));
        }
    });
    let Some(gewaehlt) = w.stand.clone() else {
        ui.label(txt("Es ist noch kein Stand festgehalten. Danach stehen hier die Unterschiede zum heutigen Modell."));
        return;
    };
    ui.horizontal(|ui| {
        ui.label(txt("Vergleich mit"));
        ComboBox::from_id_salt("leistungen-stand").width(240.).selected_text(&gewaehlt).show_ui(ui, |ui| {
            for s in staende.iter().rev() {
                ui.selectable_value(&mut w.stand, Some(s.name.clone()), format!("{} · {}", s.name, s.datum));
            }
        });
        if ui.add_enabled(frei, Button::new("Stand löschen")).clicked() {
            *klick = Some(Klick::Tun(Auftrag::StandLoeschen { name: gewaehlt.clone() }));
        }
    });
    let Some(u) = w.vergleich(book) else { return };
    if u.is_empty() {
        ui.label(txt("Keine Unterschiede. Mengen, Texte und Gewerke sind gleich."));
        return;
    }
    let bekannt: i64 = u.iter().filter_map(|x| x.cent).sum();
    let offen = u.iter().filter(|x| x.cent.is_none()).count();
    let mut t = format!("{}, bewertbar zum heutigen Preis {}", anzahl(u.len(), "Unterschied", "Unterschiede"), geld(bekannt));
    if offen > 0 {
        t.push_str(&format!(", {offen} ohne Betrag"));
    }
    ui.label(bold(t, 13.));
    ScrollArea::vertical().id_salt("leistungen-unterschiede").max_height(420.).auto_shrink([false, true]).show(ui, |ui| {
        for x in u.iter() {
            unterschied(ui, x, frei, klick);
        }
    });
}

fn unterschied(ui: &mut Ui, x: &Unterschied, frei: bool, klick: &mut Option<Klick>) {
    let einheit = x.einheit.kurz();
    let menge = |m: Option<f64>| m.map_or_else(|| "offen".into(), |m| zahl(m, 3));
    let mehr = |m: Option<f64>| {
        m.map_or_else(|| "Unterschied offen".into(), |m| format!("{}{} {einheit}", if m < 0. { "−" } else { "+" }, zahl(m.abs(), 3)))
    };
    let nummer = x.nummer.as_deref().unwrap_or("ohne Nummer");
    let titel = format!("{nummer} · {} · {}", x.kurztext, x.art.titel());
    if ui.add_enabled_ui(frei && x.nummer.is_some(), |ui| ui.selectable_label(false, bold(titel, 13.))).inner.clicked() {
        *klick = Some(Klick::Zeigen(x.schluessel.clone(), None, None));
    }
    let mut t = match x.art {
        vergleich::Art::Geaendert => format!("{} → {} {einheit} · {}", menge(x.alt), menge(x.neu), mehr(x.mehr)),
        vergleich::Art::Neu | vergleich::Art::Entfallen => mehr(x.mehr),
    };
    if let Some(c) = x.cent {
        t.push_str(&format!(" · {}", geld(c)));
    }
    ui.label(RichText::new(t).size(12.5).color(INK));
    for h in &x.hinweise {
        ui.label(txt(h));
    }
    for y in &x.teile {
        let t = format!("    {} · {} · {} · {}", y.geschoss, y.name, y.art.titel(), mehr(y.mehr()));
        let da = frei && y.art != vergleich::Art::Entfallen;
        if ui.add_enabled_ui(da, |ui| ui.selectable_label(false, txt(t))).inner.clicked() {
            *klick = Some(Klick::Zeigen(x.schluessel.clone(), Some(y.teil.clone()), None));
        }
    }
    ui.separator();
}
