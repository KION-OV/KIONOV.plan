//! Fenster „Kostenfortschreibung“. Jede Änderung führt mit einem Klick zu ihrem
//! Bauteil. Ein entferntes Bauteil zeigt der Grundriss dort, wo es stand.
use super::angaben::{tag, Kostenkopf, Lage};
use super::auftrag::{Auftrag, HEUTE, R};
use super::bezug;
use super::vergleich::{vergleichen, Betrag, Posten, Seite, Teil, Vergleich};
use crate::app::{bold, txt, Plan, Tool, EDGE, INK, PAPER, RED, SOFT, SUB, TEAL, WARNUNG};
use crate::bestand::ansicht::heute;
use crate::detail::Book;
use crate::kern::Pt;
use crate::leistungsverzeichnis::{
    angaben::{grundschluessel, Stand},
    Verzeichnis,
};
use crate::listen::Bezug;
use crate::mitrechnung::{kosten::geld, mengenliste::zahl};
use crate::phasen::varianten;
use eframe::egui::*;
use std::collections::BTreeSet;
use std::sync::Arc;

const BREITE: f32 = 580.;
const HOCH: f32 = 24.;
/// Position, Menge, Preis, Übriges und Unterschied.
const SPALTEN: [(f32, bool); 5] = [(218., false), (84., true), (84., true), (88., true), (92., true)];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Reiter {
    #[default]
    Vergleich,
    Staende,
    Budget,
}
/// Ort eines Bauteils, das es im heutigen Entwurf nicht mehr gibt.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Frueher {
    pub geschoss: usize,
    pub lage: Lage,
    pub text: String,
}
#[derive(Default)]
struct Kurseingabe {
    waehrung: String,
    euro: String,
    quelle: String,
    datum: String,
}

#[derive(Default)]
pub(crate) struct Werkzeug {
    pub fenster: bool,
    pub(crate) reiter: Reiter,
    /// Name des früheren Stands, sonst der letzte des Entwurfs.
    pub(crate) von: Option<String>,
    /// Name des späteren Stands, sonst der heutige Entwurf.
    pub(crate) bis: Option<String>,
    /// Gewählte Position und Kennung des Bauteils darin.
    posten: Option<String>,
    teil: Option<String>,
    pub(crate) frueher: Option<Frueher>,
    /// Auch Positionen zeigen, denen in beiden Ständen der Preis fehlt.
    offene: bool,
    neuer_stand: String,
    variante: Option<u32>,
    budget: String,
    mit_aufschlaegen: bool,
    /// Budget, zu dem die Eingabe gehört.
    budget_fuer: Option<Option<super::angaben::Budget>>,
    kurs: Kurseingabe,
    /// Leistungsverzeichnis und Namen, zu denen `vergleich` gehört.
    fuer: Option<(Arc<Verzeichnis>, Option<String>, Option<String>)>,
    vergleich: Option<Arc<Result<Vergleich, String>>>,
}
impl Werkzeug {
    /// Rechnet nur neu, wenn sich Modell, Preise oder Auswahl geändert haben.
    pub(crate) fn vergleichen(&mut self, lv: &Arc<Verzeichnis>, book: &Book) -> Option<Arc<Result<Vergleich, String>>> {
        let staende = &book.costs.leistungen;
        for n in [&mut self.von, &mut self.bis] {
            if n.as_ref().is_some_and(|n| staende.stand(n).is_none()) {
                *n = None;
            }
        }
        let von = match &self.von {
            Some(n) => staende.stand(n),
            None => bezug::letzter(book),
        }?;
        let gleich = self
            .fuer
            .as_ref()
            .is_some_and(|f| Arc::ptr_eq(&f.0, lv) && f.1.as_ref() == Some(&von.name) && f.2 == self.bis);
        if !gleich {
            let heute = || Stand::mit_kosten(HEUTE, &heute(), lv, book, None);
            let bis = self.bis.as_ref().and_then(|n| staende.stand(n)).cloned().unwrap_or_else(heute);
            self.vergleich = Some(Arc::new(vergleichen(von, &bis)));
            self.fuer = Some((lv.clone(), Some(von.name.clone()), self.bis.clone()));
        }
        self.vergleich.clone()
    }
    #[cfg(test)]
    pub(crate) fn gewaehlt(&self) -> (Option<&str>, Option<&str>) {
        (self.posten.as_deref(), self.teil.as_deref())
    }
}

enum Klick {
    /// Position und Kennung des Bauteils.
    Zeigen(String, String),
    Tun(Auftrag),
    Csv,
    Leistungen,
    Baukosten,
}

impl Plan {
    pub(crate) fn fortschreibung_oeffnen(&mut self) {
        self.tool(Tool::Select);
        self.listen.fenster = false;
        self.leistungen.fenster = false;
        self.fortschreibung.fenster = true;
    }
    /// Eintrag unter den Geschossen im Projektbrowser.
    pub(crate) fn fortschreibung_browser(&mut self, ui: &mut Ui, frei: bool) {
        ui.horizontal_wrapped(|ui| {
            ui.add_space(6.);
            if ui
                .add_enabled(frei, Button::new(txt("Kosten vergleichen …")).frame(false))
                .on_hover_text("Stände festhalten, Budget eintragen und sehen, was teurer geworden ist")
                .clicked()
            {
                self.fortschreibung_oeffnen();
            }
        });
    }

    /// Springt zum Bauteil einer Änderung. Steht es noch im Entwurf, wird es
    /// ausgewählt. Sonst zeigt der Grundriss seine frühere Lage.
    pub(crate) fn kostenaenderung_zeigen(&mut self, p: &Posten, t: &Teil) -> R<()> {
        let lv = self.leistungen_rechnen(false);
        let grund = |k: &str| grundschluessel(k.trim_end_matches('#')).to_owned();
        let stamm = |k: &str| k.split('~').next().unwrap_or(k).to_owned();
        let (g, s) = (grund(&p.schluessel), stamm(&t.teil));
        let alle = || lv.positionen.iter().flat_map(|q| q.ansaetze.iter().map(move |a| (q, a)));
        let ziel = alle()
            .find(|(q, a)| grund(&q.schluessel) == g && a.teil == t.teil)
            .or_else(|| alle().find(|(_, a)| stamm(&a.teil) == s))
            .map(|(q, a)| (q.schluessel.clone(), a.teil.clone()));
        match ziel {
            Some((position, teil)) => {
                self.leistung_zeigen(&position, Some(&teil))?;
                self.fortschreibung.frueher = None;
            }
            None => self.frueher_zeigen(t)?,
        }
        let w = &mut self.fortschreibung;
        (w.posten, w.teil) = (Some(p.schluessel.clone()), Some(t.teil.clone()));
        Ok(())
    }
    fn frueher_zeigen(&mut self, t: &Teil) -> R<()> {
        if self.proposal.is_some() || self.job.is_some() {
            return Err("Bitte zuerst den offenen Vorschlag abschließen.".into());
        }
        let n = self.book.house.as_ref().map_or(1, |h| h.levels.len().max(1));
        let Some(ix) = (0..n).find(|ix| self.book.level_name(*ix) == t.geschoss) else {
            return Err(format!("„{}“ gibt es nicht mehr und auch das Geschoss „{}“ nicht.", t.name, t.geschoss));
        };
        self.tool(Tool::Select);
        if self.book.house.is_some() && !self.switch_floor(ix) {
            return Err("Das Geschoss lässt sich gerade nicht öffnen.".into());
        }
        self.perspective = false;
        self.select(None);
        self.fit = true;
        let text = format!("Früher: {}", t.name);
        self.fortschreibung.frueher = t.lage.map(|lage| Frueher { geschoss: ix, lage, text });
        self.note(
            match t.lage {
                Some(_) => format!("„{}“ gibt es nicht mehr. Der Grundriss zeigt gestrichelt, wo es stand.", t.name),
                None => format!("„{}“ gibt es nicht mehr und es hatte keinen eigenen Umriss. Sein Geschoss ist geöffnet.", t.name),
            },
            false,
        );
        Ok(())
    }

    /// Das gewählte Bauteil oder die frühere Lage im Grundriss.
    pub(crate) fn fortschreibung_zeichnen(&self, p: &Painter, o: Pos2, scale: f32) {
        let w = &self.fortschreibung;
        if !w.fenster || w.teil.is_none() {
            return;
        }
        let ix = self.book.index();
        let map = |q: Pt| o + vec2(q.x as f32, q.y as f32) * scale;
        if let Some(f) = &w.frueher {
            if f.geschoss != ix {
                return;
            }
            let ([x0, y0, x1, y1], feld) = match f.lage {
                Lage::Strecke(k) => (k, false),
                Lage::Feld(k) => (k, true),
            };
            let ecken = if feld {
                vec![(x0, y0), (x1, y0), (x1, y1), (x0, y1), (x0, y0)]
            } else {
                vec![(x0, y0), (x1, y1)]
            };
            let ecken: Vec<Pos2> = ecken.into_iter().map(|(x, y)| map(Pt::new(x, y))).collect();
            p.extend(Shape::dashed_line(&ecken, Stroke::new(3f32, WARNUNG), 9., 6.));
            let mitte = map(Pt::new((x0 + x1) * 0.5, (y0 + y1) * 0.5));
            let schrift = p.layout_no_wrap(f.text.clone(), FontId::proportional(12.), INK);
            let r = Align2::CENTER_BOTTOM.anchor_size(mitte - vec2(0., 8.), schrift.size());
            p.rect_filled(r.expand2(vec2(5., 2.)), 4, PAPER);
            p.galley(r.min, schrift, INK);
            return;
        }
        let Some((_, Some(a))) = self.leistungen.gewaehlt() else { return };
        if a.geschoss != ix {
            return;
        }
        let strich = Stroke::new(4f32, TEAL);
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

    pub(crate) fn fortschreibung_fenster(&mut self, c: &Context) {
        if !self.fortschreibung.fenster {
            return;
        }
        let lv = self.leistungen_rechnen(c.input(|i| i.pointer.any_down()));
        let frei = self.proposal.is_none() && self.job.is_none();
        let mut w = std::mem::take(&mut self.fortschreibung);
        let v = w.vergleichen(&lv, &self.book);
        let (mut offen, mut klick) = (true, None);
        Window::new("Kostenfortschreibung")
            .id(Id::new("fortschreibung-fenster"))
            .open(&mut offen)
            .anchor(Align2::RIGHT_TOP, vec2(-12., 96.))
            .default_width(BREITE)
            .resizable(false)
            .collapsible(false)
            .show(c, |ui| {
                ui.set_width(BREITE);
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut w.reiter, Reiter::Vergleich, txt("Vergleich"));
                    ui.selectable_value(&mut w.reiter, Reiter::Staende, txt("Stände"));
                    ui.selectable_value(&mut w.reiter, Reiter::Budget, txt("Budget und Kurse"));
                });
                ui.separator();
                match w.reiter {
                    Reiter::Vergleich => vergleich(ui, &mut w, v.as_deref(), &self.book, frei, &mut klick),
                    Reiter::Staende => staende(ui, &mut w, &lv, &self.book, frei, &mut klick),
                    Reiter::Budget => budget(ui, &mut w, &lv, &self.book, frei, &mut klick),
                }
                ui.separator();
                ui.horizontal(|ui| {
                    let da = v.as_deref().is_some_and(|v| v.is_ok());
                    if ui
                        .add_enabled(frei && da, Button::new("CSV speichern …"))
                        .on_hover_text("Ein Ordner mit der Übersicht und einer Zeile je Bauteil und Anteil")
                        .clicked()
                    {
                        klick = Some(Klick::Csv);
                    }
                    if ui.add_enabled(frei, Button::new("Leistungsverzeichnis …")).clicked() {
                        klick = Some(Klick::Leistungen);
                    }
                    if ui.add_enabled(frei, Button::new("Preise zuordnen …")).clicked() {
                        klick = Some(Klick::Baukosten);
                    }
                });
            });
        w.fenster = offen;
        self.fortschreibung = w;
        let ergebnis = match klick {
            Some(Klick::Zeigen(p, t)) => {
                let ziel = v.as_deref().and_then(|v| v.as_ref().ok()).and_then(|v| {
                    let p = v.posten.iter().find(|q| q.schluessel == p)?;
                    Some((p, p.teile.iter().find(|x| x.teil == t)?))
                });
                match ziel {
                    Some((p, t)) => self.kostenaenderung_zeigen(p, t),
                    None => Ok(()),
                }
            }
            Some(Klick::Tun(a)) => a.ausfuehren(self).map(|text| {
                let w = &mut self.fortschreibung;
                match &a {
                    Auftrag::StandFesthalten { .. } => w.neuer_stand.clear(),
                    Auftrag::Kurs { euro: Some(_), .. } => w.kurs = Kurseingabe::default(),
                    _ => {}
                }
                self.note(format!("{text}. Strg+Z nimmt es zurück."), false);
            }),
            Some(Klick::Csv) => v.as_deref().and_then(|v| v.as_ref().ok()).map_or(Ok(()), |v| self.fortschreibung_csv(v)),
            Some(Klick::Leistungen) => {
                self.leistungen_oeffnen();
                Ok(())
            }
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
    fn fortschreibung_csv(&mut self, v: &Vergleich) -> R<()> {
        self.export_ready()?;
        let dateien = super::ausgabe::dateien(v, &self.book);
        let name = format!("{}-Kostenvergleich", self.book.meta.stem());
        let Some(ordner) = rfd::FileDialog::new().pick_folder() else { return Ok(()) };
        let p = crate::ausgabe::save_folder(&ordner, &name, dateien)?;
        self.note(format!("Gespeichert   {}", p.display()), false);
        Ok(())
    }
}

/// Betrag mit Vorzeichen, ohne Währung. Null bleibt leer.
fn mehr(c: i64) -> String {
    match c {
        0 => String::new(),
        c => format!("{}{}", if c > 0 { "+" } else { "" }, geld(c).trim_end_matches(" EUR")),
    }
}
fn farbe(c: i64) -> Color32 {
    if c > 0 {
        WARNUNG
    } else {
        INK
    }
}
fn wahl(ui: &mut Ui, id: &str, name: &mut Option<String>, leer: &str, book: &Book) {
    let text = |s: &Stand| format!("{} · {}", s.name, tag(&s.datum));
    let gewaehlt = name.as_ref().and_then(|n| book.costs.leistungen.stand(n)).map_or_else(|| leer.to_owned(), text);
    ComboBox::from_id_salt(id).width(225.).selected_text(gewaehlt).show_ui(ui, |ui| {
        ui.selectable_value(name, None, leer);
        for s in book.costs.leistungen.staende.iter().rev().filter(|s| s.kosten.is_some()) {
            ui.selectable_value(name, Some(s.name.clone()), text(s));
        }
    });
}

fn vergleich(
    ui: &mut Ui,
    w: &mut Werkzeug,
    v: Option<&Result<Vergleich, String>>,
    book: &Book,
    frei: bool,
    klick: &mut Option<Klick>,
) {
    ui.horizontal(|ui| {
        let letzter = bezug::letzter(book).map_or("Kein Stand".to_owned(), |s| format!("{} · {}", s.name, tag(&s.datum)));
        wahl(ui, "fortschreibung-von", &mut w.von, &letzter, book);
        ui.label(txt("gegen"));
        wahl(ui, "fortschreibung-bis", &mut w.bis, HEUTE, book);
    });
    let v = match v {
        None => {
            ui.label(txt("Es ist noch kein Kostenstand festgehalten. Halte den heutigen Stand fest. Danach siehst du hier, was durch deine Änderungen teurer oder günstiger wird."));
            if ui.add_enabled(frei, Button::new("Stand festhalten …")).clicked() {
                w.reiter = Reiter::Staende;
            }
            return;
        }
        Some(Err(e)) => {
            ui.label(txt(e).color(RED));
            return;
        }
        Some(Ok(v)) => v,
    };
    uebersicht(ui, v);
    if v.posten.is_empty() {
        ui.label(txt("Keine Unterschiede. Mengen und Preise sind gleich."));
        return;
    }
    ui.separator();
    liste(ui, w, v, frei, klick);
    if let Some(p) = w.posten.as_ref().and_then(|k| v.posten.iter().find(|p| p.schluessel == *k)) {
        ui.separator();
        ScrollArea::vertical().id_salt("fortschreibung-einzelheiten").max_height(210.).show(ui, |ui| {
            ui.set_width(BREITE - 14.);
            einzelheiten(ui, p, w.teil.as_deref(), frei, klick);
        });
    }
}

/// Unterschied, Anteile und alles, was getrennt vom Einheitspreis zählt.
fn uebersicht(ui: &mut Ui, v: &Vergleich) {
    let (x, y) = (&v.von.kosten, &v.bis.kosten);
    let d = v.anteile.summe();
    ui.horizontal_wrapped(|ui| {
        let text = match d {
            0 => "Gleich viel".to_owned(),
            d => format!("{} {}", geld(d.abs()), if d > 0 { "mehr" } else { "weniger" }),
        };
        ui.label(bold(text, 18.).color(farbe(d)));
        ui.label(txt(format!("{} → {} netto", geld(x.netto), geld(y.netto))));
    });
    let zeile = |ui: &mut Ui, was: &str, c: i64, hilfe: &str| {
        let (r, a) = ui.allocate_exact_size(vec2(ui.available_width(), 19.), Sense::hover());
        let p = ui.painter();
        let ganz = format!("{was}: {}", geld(c));
        p.text(r.left_center() + vec2(4., 0.), Align2::LEFT_CENTER, was, FontId::proportional(12.5), INK);
        let betrag = if c == 0 { "0,00".into() } else { mehr(c) };
        p.text(pos2(r.left() + 330., r.center().y), Align2::RIGHT_CENTER, betrag, FontId::proportional(12.5), farbe(c));
        a.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, &ganz));
        a.on_hover_text(hilfe);
    };
    ui.spacing_mut().item_spacing.y = 0.;
    let a = v.anteile;
    zeile(ui, "Andere Mengen", a.menge, "Mehr oder weniger Menge zum früheren Preis");
    zeile(ui, "Andere Preise", a.preis, "Neuer Preis minus früherer Preis, mal der ganzen neuen Menge");
    if a.kurs != 0 {
        zeile(ui, "Andere Wechselkurse", a.kurs, "Neue Menge zum neuen Preis, nur der Kurs ist anders");
    }
    zeile(ui, "Neue Positionen", a.neu, "Leistungen, die es im früheren Stand nicht gab, zum neuen Preis");
    zeile(ui, "Entfallene Positionen", a.entfallen, "Leistungen, die es nicht mehr gibt, zum früheren Preis");
    if a.luecke != 0 {
        zeile(ui, "Preis fehlte auf einer Seite", a.luecke, "Keine echte Kostenänderung. Der Preis war früher offen oder ist es jetzt.");
    }
    if v.mit_zuschlaegen() {
        let z = v.zuschlaege;
        ui.add_space(4.);
        zeile(ui, "Aufschläge durch andere Baukosten", z.folge, "Nebenkosten und Mehrwertsteuer zu den früheren Prozentsätzen");
        zeile(ui, "Aufschläge durch andere Prozentsätze", z.satz, &aufschlaege(x, y));
        zeile(ui, "Zusammen mit Aufschlägen", v.gesamt(), "Baukosten, Nebenkosten und Mehrwertsteuer");
    }
    ui.spacing_mut().item_spacing.y = 6.;
    if v.offen_neu() > 0 {
        let wo = match v.offen_neu() {
            1 => "einer Position".to_owned(),
            n => format!("{n} Positionen"),
        };
        ui.label(txt(format!("Bei {wo} fehlt ein Preis. Dieser Teil ist offen und steht nicht in der Summe.")).color(RED));
    }
    let preisstand = |k: &Kostenkopf| k.preisstand.as_ref().map_or_else(|| "nur eigene Preise".into(), |p| p.text());
    if x.preisstand != y.preisstand {
        ui.label(txt(format!("{} → {}", preisstand(x), preisstand(y))));
    } else if x.preisstand.is_some() {
        ui.label(txt(preisstand(x)));
    }
    let entwurf = |k: &Kostenkopf| k.variante.as_ref().map_or_else(|| "Entwurf".into(), |v| format!("Variante „{v}“"));
    if x.variante != y.variante {
        ui.label(txt(format!("{} → {}", entwurf(x), entwurf(y))));
    }
    if let Some(h) = &y.haus {
        ui.label(txt(format!("Verglichen ist nur {}.", h.name)));
    }
}
fn aufschlaege(x: &Kostenkopf, y: &Kostenkopf) -> String {
    let p = |v: Option<f64>| v.map_or_else(|| "nicht angesetzt".into(), |v| format!("{} %", zahl(v, 1)));
    format!(
        "Nebenkosten {} → {}\nMehrwertsteuer {} → {}",
        p(x.nebenkosten),
        p(y.nebenkosten),
        p(x.mwst),
        p(y.mwst)
    )
}

fn liste(ui: &mut Ui, w: &mut Werkzeug, v: &Vergleich, frei: bool, klick: &mut Option<Klick>) {
    let kopf = ["Gewerk und Position", "Menge", "Preis", "Übriges", "Unterschied"].map(str::to_owned);
    let (r, a) = ui.allocate_exact_size(vec2(ui.available_width(), HOCH), Sense::hover());
    zellen(ui, r, kopf, 12., SUB);
    a.on_hover_text("Beträge in Euro. „Preis“ enthält auch den Wechselkurs. „Übriges“ sind neue und entfallene Positionen und Bauteile, deren Preis auf einer Seite fehlt.");
    ui.painter().hline(r.x_range(), r.bottom(), Stroke::new(1f32, EDGE));
    enum Reihe<'a> {
        Gewerk(&'static str, super::vergleich::Anteile),
        Posten(&'a Posten),
    }
    let nur_offen = v.posten.iter().filter(|p| p.nur_offen()).count();
    if nur_offen > 0 {
        ui.checkbox(&mut w.offene, format!("Auch Positionen ohne Preis in beiden Ständen ({nur_offen})"));
    }
    let offene = w.offene;
    let mut reihen = Vec::new();
    for (g, a) in v.gewerke() {
        let mut hier = v.posten.iter().filter(|p| p.gewerk == g && (offene || !p.nur_offen())).peekable();
        if hier.peek().is_some() {
            reihen.push(Reihe::Gewerk(g.titel(), a));
            reihen.extend(hier.map(Reihe::Posten));
        }
    }
    let spalten = |a: &super::vergleich::Anteile| {
        [a.menge, a.preis + a.kurs, a.neu + a.entfallen + a.luecke, a.summe()].map(mehr)
    };
    ui.spacing_mut().item_spacing.y = 0.;
    ScrollArea::vertical().id_salt("fortschreibung-zeilen").max_height(210.).auto_shrink([false, true]).show_rows(
        ui,
        HOCH,
        reihen.len(),
        |ui, bereich| {
            for i in bereich {
                match &reihen[i] {
                    Reihe::Gewerk(titel, a) => {
                        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), HOCH), Sense::hover());
                        ui.painter().rect_filled(r, 0, PAPER);
                        let [m, p, u, s] = spalten(a);
                        zellen(ui, r, [(*titel).to_owned(), m, p, u, s], 12.5, INK);
                    }
                    Reihe::Posten(p) => {
                        let [m, x, u, mut s] = spalten(&p.anteile);
                        if p.offen_neu > 0 || p.offen_alt > 0 {
                            s = if s.is_empty() { "offen".into() } else { format!("{s} *") };
                        }
                        let texte = [p.kurztext.clone(), m, x, u, s];
                        let hier = w.posten.as_ref() == Some(&p.schluessel);
                        if zeile(ui, texte, p.art.titel(), hier, p.offen_neu > 0) && frei {
                            if let Some(t) = p.teile.first() {
                                *klick = Some(Klick::Zeigen(p.schluessel.clone(), t.teil.clone()));
                            }
                            (w.posten, w.teil) = (Some(p.schluessel.clone()), None);
                        }
                    }
                }
            }
        },
    );
    ui.spacing_mut().item_spacing.y = 6.;
    if v.offen_neu() + v.offen_alt() > 0 {
        ui.label(txt("* Teilbetrag. Bei einem Teil der Bauteile fehlt der Preis."));
    }
}
fn zellen(ui: &Ui, r: Rect, texte: [String; 5], groesse: f32, farbe: Color32) {
    let mut x = r.left() + 4.;
    for ((breite, rechts), text) in SPALTEN.into_iter().zip(texte) {
        let feld = Rect::from_min_max(pos2(x, r.top()), pos2(x + breite - 6., r.bottom()));
        let (ort, seite) =
            if rechts { (feld.right_center(), Align2::RIGHT_CENTER) } else { (feld.left_center(), Align2::LEFT_CENTER) };
        let maler = ui.painter().with_clip_rect(feld.intersect(ui.clip_rect()));
        maler.text(ort, seite, text, FontId::proportional(groesse), farbe);
        x += breite;
    }
}
fn zeile(ui: &mut Ui, texte: [String; 5], art: &str, gewaehlt: bool, offen: bool) -> bool {
    let (r, antwort) = ui.allocate_exact_size(vec2(ui.available_width(), HOCH), Sense::click());
    let [name, menge, preis, uebrig, summe] = &texte;
    let mut ganz = format!("{name} · {art}");
    for (was, t) in [("Menge", menge), ("Preis", preis), ("Übriges", uebrig), ("Unterschied", summe)] {
        if !t.is_empty() {
            ganz.push_str(&format!("\n{was} {t}"));
        }
    }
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

fn seitentext(p: &Posten, s: &Option<Seite>) -> String {
    let Some(s) = s else { return "nicht enthalten".into() };
    let einheit = p.einheit.kurz();
    let menge = s.menge.map_or_else(|| "Menge offen".into(), |m| format!("{} {einheit}", zahl(m, 3)));
    let preis = match (&s.fremd, s.preis) {
        (Some(f), _) => {
            let kurs = f.kurs.map_or_else(|| "ohne Kurs".into(), |k| format!("Kurs {}", zahl(k, 4)));
            format!("{} {} je {einheit}, {kurs}", zahl(f.preis, 2), f.waehrung)
        }
        (None, Some(v)) => format!("{} EUR je {einheit}", zahl(v, 2)),
        (None, None) if s.cent.is_some() => "verschiedene Preise".into(),
        (None, None) => "Preis offen".into(),
    };
    let betrag = s.cent.map_or_else(|| "Betrag offen".into(), geld);
    let mut t = format!("{menge} × {preis} · {betrag}");
    if !s.quelle.is_empty() {
        t.push_str(&format!(" · {}", s.quelle));
    }
    t
}
fn einzelheiten(ui: &mut Ui, p: &Posten, gewaehlt: Option<&str>, frei: bool, klick: &mut Option<Klick>) {
    ui.label(bold(format!("{} · {}", p.kurztext, p.art.titel()), 14.));
    ui.label(txt(format!("Früher: {}", seitentext(p, &p.alt))));
    ui.label(txt(format!("Später: {}", seitentext(p, &p.neu))));
    for h in &p.hinweise {
        ui.label(txt(h));
    }
    let einheit = p.einheit.kurz();
    let menge = |b: Option<Betrag>| match b {
        None => "–".to_owned(),
        Some(b) => b.menge.map_or_else(|| "offen".into(), |m| zahl(m, 3)),
    };
    for t in &p.teile {
        let mut text = format!("{} · {} · {} → {} {einheit}", t.geschoss, t.name, menge(t.alt), menge(t.neu));
        for (was, c) in super::ausgabe::anteile(&t.anteile).into_iter().filter(|a| a.1 != 0) {
            text.push_str(&format!(" · {was} {}", mehr(c)));
        }
        if let Some(h) = t.hinweis {
            text.push_str(&format!(" · {h}"));
        }
        let hier = gewaehlt == Some(t.teil.as_str());
        if ui.add_enabled_ui(frei, |ui| ui.selectable_label(hier, txt(text))).inner.clicked() {
            *klick = Some(Klick::Zeigen(p.schluessel.clone(), t.teil.clone()));
        }
    }
}

fn staende(ui: &mut Ui, w: &mut Werkzeug, lv: &Verzeichnis, book: &Book, frei: bool, klick: &mut Option<Klick>) {
    ui.label(txt("Ein Stand hält Mengen, Preise, Kurse und Aufschläge fest. Er bleibt gleich, auch wenn du später weiterzeichnest oder ein neues Preisverzeichnis einliest."));
    let varianten = varianten::liste(book);
    if w.variante.is_some_and(|n| varianten.iter().all(|v| v.nummer != n)) {
        w.variante = None;
    }
    ui.horizontal(|ui| {
        ui.add(TextEdit::singleline(&mut w.neuer_stand).hint_text("Name, z. B. Vorentwurf").desired_width(190.));
        if !varianten.is_empty() {
            let text = varianten.iter().find(|v| Some(v.nummer) == w.variante).map_or("Aktueller Entwurf", |v| v.name.as_str());
            ComboBox::from_id_salt("fortschreibung-variante").width(170.).selected_text(text).show_ui(ui, |ui| {
                ui.selectable_value(&mut w.variante, None, "Aktueller Entwurf");
                for v in &varianten {
                    ui.selectable_value(&mut w.variante, Some(v.nummer), &v.name);
                }
            });
        }
        let gut = frei && !w.neuer_stand.trim().is_empty() && (w.variante.is_some() || !lv.positionen.is_empty());
        if ui.add_enabled(gut, Button::new("Festhalten")).clicked() {
            *klick = Some(Klick::Tun(Auftrag::StandFesthalten { name: w.neuer_stand.clone(), variante: w.variante }));
        }
    });
    let alle = &book.costs.leistungen.staende;
    if alle.is_empty() {
        ui.label(txt("Noch kein Stand festgehalten."));
        return;
    }
    ScrollArea::vertical().id_salt("fortschreibung-staende").max_height(420.).auto_shrink([false, true]).show(ui, |ui| {
        for s in alle.iter().rev() {
            ui.separator();
            ui.horizontal(|ui| {
                ui.label(bold(&s.name, 13.5));
                ui.label(txt(tag(&s.datum)));
                if let Some(k) = &s.kosten {
                    ui.label(bold(geld(k.netto), 13.));
                }
                if s.kosten.is_some() && ui.button("Vergleichen").clicked() {
                    (w.von, w.bis, w.reiter) = (Some(s.name.clone()), None, Reiter::Vergleich);
                }
                if ui.add_enabled(frei, Button::new("Löschen")).clicked() {
                    *klick = Some(Klick::Tun(Auftrag::StandLoeschen { name: s.name.clone() }));
                }
            });
            let Some(k) = &s.kosten else {
                ui.label(txt("Nur Mengen, keine Kosten. Der Stand stammt aus einer früheren Fassung."));
                continue;
            };
            let mut t = vec![k.variante.as_ref().map_or_else(|| "Entwurf".into(), |v| format!("Variante „{v}“"))];
            t.extend(k.haus.as_ref().map(|h| h.name.clone()));
            t.push(k.preisstand.as_ref().map_or_else(|| "nur eigene Preise".into(), |p| p.text()));
            for (was, p) in [("Nebenkosten", k.nebenkosten), ("Mehrwertsteuer", k.mwst)] {
                t.extend(p.map(|p| format!("{was} {} %", zahl(p, 1))));
            }
            ui.label(txt(t.join(" · ")));
            let offen = s.positionen.iter().filter(|p| p.teile.values().any(|t| t.cent.is_none())).count();
            if offen > 0 {
                ui.label(txt(format!("Ohne vollständigen Betrag: {offen} von {} Positionen", s.positionen.len())).color(WARNUNG));
            }
        }
    });
}

/// „400.000“, „400.000,50“ und „400000.5“ als Zahl.
pub(super) fn betrag_lesen(t: &str) -> Option<f64> {
    let t: String = t.chars().filter(|c| !c.is_whitespace() && *c != '€').collect();
    let mut gruppen = t.split('.');
    let kopf = gruppen.next()?;
    let tausender = !kopf.is_empty() && kopf.len() <= 3 && t.contains('.') && gruppen.all(|g| g.len() == 3);
    let t = if t.contains(',') || tausender { t.replace('.', "").replace(',', ".") } else { t };
    t.parse::<f64>().ok().filter(|v| v.is_finite())
}
/// Ein Kurs hat keine Tausenderpunkte. „1.052“ und „1,052“ sind gleich.
pub(super) fn kurs_lesen(t: &str) -> Option<f64> {
    t.trim().replace(',', ".").parse::<f64>().ok().filter(|v| v.is_finite())
}

fn budget(ui: &mut Ui, w: &mut Werkzeug, lv: &Verzeichnis, book: &Book, frei: bool, klick: &mut Option<Klick>) {
    let c = &book.costs.fortschreibung;
    if w.budget_fuer != Some(c.budget) {
        w.budget = c.budget.map_or_else(String::new, |b| geld(b.cent).trim_end_matches(" EUR").to_owned());
        w.mit_aufschlaegen = c.budget.is_some_and(|b| b.mit_aufschlaegen);
        w.budget_fuer = Some(c.budget);
    }
    ui.label(bold("Budget", 14.));
    ui.label(txt("Beim Zeichnen steht neben dem Baupreis, wie viel noch frei ist."));
    ui.horizontal(|ui| {
        ui.add(TextEdit::singleline(&mut w.budget).hint_text("z. B. 400.000").desired_width(130.));
        ui.label(txt("EUR"));
        ui.checkbox(&mut w.mit_aufschlaegen, "mit Nebenkosten und Mehrwertsteuer");
    });
    ui.horizontal(|ui| {
        let v = betrag_lesen(&w.budget).filter(|v| *v > 0.);
        if ui.add_enabled(frei && v.is_some(), Button::new("Budget eintragen")).clicked() {
            *klick = Some(Klick::Tun(Auftrag::Budget { betrag: v, mit_aufschlaegen: w.mit_aufschlaegen }));
        }
        if ui.add_enabled(frei && c.budget.is_some(), Button::new("Entfernen")).clicked() {
            *klick = Some(Klick::Tun(Auftrag::Budget { betrag: None, mit_aufschlaegen: false }));
        }
        if v.is_none() && !w.budget.trim().is_empty() {
            ui.label(txt("Bitte eine Zahl größer als null eingeben.").color(RED));
        }
    });
    ui.separator();
    ui.label(bold("Wechselkurse", 14.));
    ui.label(txt("Preise in anderer Währung zählen erst mit, wenn hier ein Kurs steht. Summen sind immer in Euro."));
    let genutzt: BTreeSet<&str> =
        lv.positionen.iter().filter_map(|p| p.fremd.as_ref()).map(|f| f.waehrung.as_str()).collect();
    for f in genutzt.iter().filter(|f| !c.kurse.contains_key(**f)) {
        ui.horizontal(|ui| {
            ui.label(txt(format!("Für {f} fehlt der Kurs. Diese Preise bleiben offen.")).color(RED));
            if ui.add_enabled(frei, Button::new("Eintragen")).clicked() {
                w.kurs.waehrung = (*f).to_owned();
            }
        });
    }
    for (name, k) in &c.kurse {
        ui.horizontal(|ui| {
            ui.label(bold(format!("1 {name} = {} EUR", zahl(k.euro, 4)), 13.));
            ui.label(txt(format!("{} · {}", k.quelle, tag(&k.datum))));
            if ui.add_enabled(frei, Button::new("Entfernen")).clicked() {
                *klick = Some(Klick::Tun(Auftrag::Kurs {
                    waehrung: name.clone(),
                    euro: None,
                    quelle: String::new(),
                    datum: String::new(),
                }));
            }
        });
    }
    ui.horizontal(|ui| {
        let k = &mut w.kurs;
        ui.label(txt("1"));
        ui.add(TextEdit::singleline(&mut k.waehrung).hint_text("CHF").desired_width(44.));
        ui.label(txt("="));
        ui.add(TextEdit::singleline(&mut k.euro).hint_text("1,05").desired_width(60.));
        ui.label(txt("EUR"));
        ui.add(TextEdit::singleline(&mut k.quelle).hint_text("Quelle").desired_width(150.));
        ui.add(TextEdit::singleline(&mut k.datum).hint_text("JJJJ-MM-TT").desired_width(86.));
        let euro = kurs_lesen(&k.euro);
        let voll = euro.is_some() && [&k.waehrung, &k.quelle, &k.datum].iter().all(|t| !t.trim().is_empty());
        if ui.add_enabled(frei && voll, Button::new("Eintragen")).clicked() {
            *klick = Some(Klick::Tun(Auftrag::Kurs {
                waehrung: k.waehrung.clone(),
                euro,
                quelle: k.quelle.clone(),
                datum: k.datum.clone(),
            }));
        }
    });
}
