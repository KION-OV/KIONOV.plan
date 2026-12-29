//! Fenster „Brandabschnitte“: Räume zuordnen, Grenze prüfen, Belege erfassen.
//! Jede Eingabe wird ein [`Auftrag`]. Zuordnungen und Belege zeigen zuerst
//! eine Gegenüberstellung und ändern das Projekt erst beim Übernehmen.
use super::ansicht::zahl;
use super::auftrag::{kennzahlen, Vorschau};
use super::grenze::{ebenenname, paartitel, Bauteil};
use super::{auswerten, Auftrag, Auswertung, Belegart, Wert, R};
use crate::app::{bold, txt, Plan, INK, RED, SUB, TEAL, WARNUNG};
use crate::detail::Book;
use crate::kern::Doc;
use eframe::egui::*;
use std::cell::RefCell;
use std::sync::Arc;

/// Sitzungszustand. Nicht im Projekt gespeichert.
#[derive(Default)]
pub(crate) struct Werkzeug {
    pub(crate) fenster: bool,
    abschnitt: Option<u32>,
    name: String,
    /// Gewähltes Bauteil, im Grundriss hervorgehoben.
    pub(super) bauteil: Option<String>,
    eingabe: Belegeingabe,
    merkmal: super::eigenschaftsdialog::Eingabe,
    vorschau: Option<(Auftrag, R<Vorschau>)>,
    bereich: Bereich,
    pub(super) flucht: super::fluchtdialog::Eingabe,
    pub(super) schott: super::abschottungsdialog::Eingabe,
    cache: RefCell<Option<Cache>>,
}

/// Teile des Fensters.
#[derive(Clone, Copy, Default, PartialEq)]
enum Bereich {
    #[default]
    Abschnitte,
    Fluchtwege,
    Abschottungen,
}

/// Eingabefelder für einen belegten Wert in Minuten.
#[derive(Default)]
pub(super) struct Belegeingabe {
    art: Belegart,
    minuten: String,
    klasse: String,
    quelle: String,
    stand: String,
}
impl Belegeingabe {
    pub(super) fn felder(&mut self, ui: &mut Ui) {
        for (titel, feld, hinweis) in [
            ("Minuten", &mut self.minuten, "Zahl aus dem Beleg"),
            ("Klasse", &mut self.klasse, "wie im Beleg, freiwillig"),
            ("Quelle", &mut self.quelle, "Dokument oder Prüfzeugnis"),
            ("Stand", &mut self.stand, "Ausgabe, Revision oder Datum"),
        ] {
            feldzeile(ui, titel, feld, hinweis);
        }
    }
    pub(super) fn wert(&self) -> R<Wert> {
        let minuten = self
            .minuten
            .trim()
            .replace(',', ".")
            .parse::<f64>()
            .map_err(|_| "Dauer in Minuten als Zahl eingeben.".to_string())?;
        Ok(Wert {
            minuten,
            klasse: self.klasse.trim().into(),
            quelle: self.quelle.trim().into(),
            stand: self.stand.trim().into(),
        })
    }
}

/// Beschriftetes Textfeld.
pub(super) fn feldzeile(ui: &mut Ui, titel: &str, feld: &mut String, hinweis: &str) {
    ui.horizontal(|ui| {
        ui.add_sized([70., 20.], Label::new(txt(titel).color(SUB)));
        ui.add(
            TextEdit::singleline(feld)
                .hint_text(hinweis)
                .desired_width(230.),
        );
    });
}

/// Letzte Auswertung und die Modellteile, von denen sie abhängt.
struct Cache {
    doc: Doc,
    book: Box<Book>,
    ergebnis: R<Arc<Auswertung>>,
}
impl Cache {
    fn passt(&self, doc: &Doc, b: &Book) -> bool {
        let a = &self.book;
        a.brandschutz == b.brandschutz
            && self.doc == *doc
            && a.house == b.house
            && a.teilebenen == b.teilebenen
            && a.decken == b.decken
            && a.network == b.network
            && a.walls == b.walls
            && a.rooms == b.rooms
            && a.identity == b.identity
            && a.volumes == b.volumes
            && a.schornsteine == b.schornsteine // BIM-47
            && a.meta.revision == b.meta.revision
    }
}

impl Werkzeug {
    /// Ist das Fenster mit den Abschottungen offen?
    pub(super) fn abschottungen_offen(&self) -> bool {
        self.fenster && self.bereich == Bereich::Abschottungen
    }
}

impl Plan {
    /// Auswertung zum aktuellen Modell. Rechnet nur nach einer Änderung und
    /// dann nur die betroffenen Schritte.
    pub(crate) fn brandschutz_stand(&self) -> R<Arc<Auswertung>> {
        let mut cache = self.brandschutz.cache.borrow_mut();
        if let Some(c) = cache.as_ref().filter(|c| c.passt(&self.doc, &self.book)) {
            return c.ergebnis.clone();
        }
        let vorher = cache
            .take()
            .and_then(|c| c.ergebnis.ok())
            .map(|a| a.rechenstand.clone());
        let ergebnis = auswerten(&self.doc, &self.book, vorher).map(Arc::new);
        *cache = Some(Cache {
            doc: self.doc.clone(),
            book: Box::new(self.book.clone()),
            ergebnis: ergebnis.clone(),
        });
        ergebnis
    }

    /// Eintrag unter den Geschossen im Projektbrowser.
    pub(crate) fn brandschutz_browser(&mut self, ui: &mut Ui, frei: bool) {
        ui.horizontal_wrapped(|ui| {
            ui.add_space(6.);
            if ui
                .add_enabled(frei, Button::new(txt("Brandabschnitte …")).frame(false))
                .on_hover_text("Räume zu Abschnitten zusammenfassen, Grenzen und Lücken prüfen")
                .clicked()
            {
                self.brandschutz.fenster = true;
            }
        });
    }

    pub(crate) fn brandschutz_fenster(&mut self, c: &Context) {
        if !self.brandschutz.fenster {
            return;
        }
        // Gesucht wird nur, wenn der Bereich offen ist.
        let wege =
            (self.brandschutz.bereich == Bereich::Fluchtwege).then(|| self.fluchtwege_stand());
        let stand = self.brandschutz_stand();
        let raeume = super::raeume(&self.doc, &self.book);
        let frei = self.proposal.is_none() && self.job.is_none();
        let mut w = std::mem::take(&mut self.brandschutz);
        let mut offen = true;
        // Direkt ausführen oder zuerst gegenüberstellen.
        let mut sofort = None;
        let mut pruefen = None;
        Window::new("Brandabschnitte")
            .id(Id::new("brandschutz-fenster"))
            .open(&mut offen)
            .anchor(Align2::RIGHT_TOP, vec2(-12., 96.))
            .default_width(380.)
            .resizable(false)
            .collapsible(false)
            .show(c, |ui| {
                ui.horizontal(|ui| {
                    for (b, titel) in [
                        (Bereich::Abschnitte, "Abschnitte"),
                        (Bereich::Fluchtwege, "Fluchtwege"),
                        (Bereich::Abschottungen, "Abschottungen"),
                    ] {
                        ui.selectable_value(&mut w.bereich, b, txt(titel));
                    }
                });
                ScrollArea::vertical().max_height(560.).show(ui, |ui| {
                    ui.add_enabled_ui(frei, |ui| {
                        if w.bereich == Bereich::Fluchtwege {
                            if let Some(s) = &wege {
                                super::fluchtdialog::zeigen(
                                    ui,
                                    &self.book,
                                    s,
                                    &mut w.flucht,
                                    &mut sofort,
                                );
                            }
                            return;
                        }
                        if w.bereich == Bereich::Abschottungen {
                            match &stand {
                                Ok(a) => super::abschottungsdialog::zeigen(
                                    ui,
                                    &self.book,
                                    &a.stellen,
                                    &mut w.schott,
                                    &mut sofort,
                                ),
                                Err(e) => {
                                    ui.label(txt(e.as_str()).color(RED));
                                }
                            }
                            return;
                        }
                        kopf(ui, &self.book, &mut w, &mut sofort);
                        zuordnung(ui, &self.book, &raeume, &mut w, &mut sofort, &mut pruefen);
                        match &stand {
                            Ok(a) => grenzen(ui, &self.book, a, &mut w, &mut pruefen),
                            Err(e) => {
                                ui.label(txt(e.as_str()).color(RED));
                            }
                        }
                        vorschau(ui, &mut w, &mut sofort);
                    });
                });
            });
        w.fenster = offen;
        self.brandschutz = w;
        if let Some(a) = pruefen {
            let v = a.vorschau(&self.doc, &self.book);
            self.brandschutz.vorschau = Some((a, v));
        }
        if let Some(a) = sofort {
            match a.ausfuehren(self) {
                Ok(_) => {
                    self.brandschutz.vorschau = None;
                    self.brandschutz.schott.uebernommen(&a, &self.book);
                    if let Auftrag::Anlegen { .. } = a {
                        let ids = self.book.brandschutz.abschnitte.keys();
                        self.brandschutz.abschnitt = ids.last().copied();
                        self.brandschutz.name.clear();
                    }
                }
                Err(e) => self.note(e, true),
            }
        }
    }
}

fn kopf(ui: &mut Ui, book: &Book, w: &mut Werkzeug, sofort: &mut Option<Auftrag>) {
    let b = &book.brandschutz;
    let mut sichtbar = !b.verborgen;
    if ui
        .checkbox(&mut sichtbar, txt("In Grundriss und Schnitt zeigen"))
        .changed()
    {
        *sofort = Some(Auftrag::Anzeigen { sichtbar });
    }
    ui.horizontal(|ui| {
        ui.add(
            TextEdit::singleline(&mut w.name)
                .hint_text("Name, etwa Nutzung West")
                .desired_width(210.),
        );
        if ui.button(txt("Abschnitt anlegen")).clicked() {
            *sofort = Some(Auftrag::Anlegen {
                name: w.name.clone(),
                raeume: Vec::new(),
            });
        }
    });
    if b.abschnitte.is_empty() {
        ui.label(
            txt("Noch kein Abschnitt. Nach dem Anlegen Räume aus einem oder mehreren Geschossen wählen.")
                .color(SUB),
        );
        return;
    }
    ui.horizontal_wrapped(|ui| {
        for a in b.abschnitte.values() {
            if ui
                .selectable_label(w.abschnitt == Some(a.id), txt(a.titel()))
                .clicked()
            {
                w.abschnitt = Some(a.id);
                w.name = a.name.clone();
            }
        }
    });
}

fn zuordnung(
    ui: &mut Ui,
    book: &Book,
    raeume: &[super::Raumteil],
    w: &mut Werkzeug,
    sofort: &mut Option<Auftrag>,
    pruefen: &mut Option<Auftrag>,
) {
    let Some(a) = w
        .abschnitt
        .and_then(|id| book.brandschutz.abschnitte.get(&id))
    else {
        return;
    };
    ui.separator();
    ui.label(bold(format!("Räume in {}", a.titel()), 12.5).color(SUB));
    ui.horizontal(|ui| {
        if ui.button(txt("Namen übernehmen")).clicked() {
            *sofort = Some(Auftrag::Umbenennen {
                abschnitt: a.id,
                name: w.name.clone(),
            });
        }
        if ui.button(txt("Abschnitt entfernen")).clicked() {
            *pruefen = Some(Auftrag::Entfernen { abschnitt: a.id });
        }
    });
    let mut ebene = None;
    for r in raeume {
        if ebene != Some(r.ebene) {
            ebene = Some(r.ebene);
            ui.label(txt(ebenenname(book, r.ebene)).size(11.).color(SUB));
        }
        let mut drin = r.abschnitt == Some(a.id);
        let zusatz = match r.abschnitt {
            Some(id) if id != a.id => format!(" · jetzt BA {id}"),
            _ => String::new(),
        };
        let text = format!("{} · {} m²{zusatz}", r.label, zahl(r.flaeche - r.abzug, 2));
        if ui.checkbox(&mut drin, txt(text)).changed() {
            let raeume = vec![r.key.clone()];
            *pruefen = Some(if drin {
                Auftrag::Zuordnen {
                    abschnitt: a.id,
                    raeume,
                }
            } else {
                Auftrag::Loesen { raeume }
            });
        }
    }
    if raeume.is_empty() {
        ui.label(txt("Im Modell gibt es noch keinen geschlossenen Raum.").color(WARNUNG));
    }
}

fn grenzen(
    ui: &mut Ui,
    book: &Book,
    a: &Auswertung,
    w: &mut Werkzeug,
    pruefen: &mut Option<Auftrag>,
) {
    if book.brandschutz.abschnitte.is_empty() {
        return;
    }
    let g = &a.grenzen;
    ui.separator();
    ui.label(bold("Abschnitte und Grenzen", 12.5).color(SUB));
    for x in book.brandschutz.abschnitte.values() {
        let s = format!("abschnitt_{}", x.id);
        ui.label(txt(format!(
            "{} · {} m² · {} · {}",
            x.titel(),
            zahl(a.wert(&format!("{s}.grundflaeche")), 2),
            crate::text::anzahl(a.wert(&format!("{s}.raeume")) as usize, "Raum", "Räume"),
            crate::text::anzahl(a.wert(&format!("{s}.geschosse")) as usize, "Geschoss", "Geschosse")
        )));
    }
    for p in g.paare() {
        let s = format!("grenze_{}", super::rechenstand::paarschluessel(p));
        ui.label(txt(format!(
            "{} · Wand {} m² · Decke {} m² · offen {} m²",
            paartitel(p),
            zahl(a.wert(&format!("{s}.wand_netto")), 2),
            zahl(a.wert(&format!("{s}.decke_netto")), 2),
            zahl(
                a.wert(&format!("{s}.wand_luecke"))
                    + a.wert(&format!("{s}.decke_oeffnungen"))
                    + a.wert(&format!("{s}.decke_fehlend")),
                2
            )
        )));
    }
    if !g.luecken.is_empty() || g.durchdringungen.iter().any(|d| !d.is_empty()) {
        ui.add_space(4.);
        ui.label(bold("Offene Stellen und Durchdringungen", 12.5).color(SUB));
        for l in &g.luecken {
            ui.label(txt(l.anzeige()).color(WARNUNG));
        }
        for d in g.durchdringungen.iter().flatten() {
            ui.label(txt(d.anzeige()).color(WARNUNG));
        }
    }
    ui.add_space(4.);
    super::eigenschaftsdialog::abweichungen(ui, book, a, &mut w.bauteil);
    ui.label(bold("Bauteile und Belege", 12.5).color(SUB));
    for b in g.bauteile(book) {
        belegzeile(ui, book, a, &b, w, pruefen);
    }
    for h in &g.hinweise {
        ui.label(txt(format!("! {h}")).color(WARNUNG));
    }
    ui.add_space(4.);
    for k in kennzahlen(a) {
        let wert = zahl(k.wert, if k.einheit.is_empty() { 0 } else { 2 });
        ui.label(txt(format!("{}: {wert} {}", k.titel, k.einheit)).color(SUB));
    }
    ui.label(
        txt(format!(
            "Eingaberevision {}. Flächen und Zahlenvergleich, keine Aussage zur Zulässigkeit.",
            a.eingaberevision
        ))
        .size(11.)
        .color(SUB),
    );
}

fn belegzeile(
    ui: &mut Ui,
    book: &Book,
    a: &Auswertung,
    b: &Bauteil,
    w: &mut Werkzeug,
    pruefen: &mut Option<Auftrag>,
) {
    let angabe = book
        .brandschutz
        .angaben
        .get(&b.key)
        .cloned()
        .unwrap_or_default();
    let gewaehlt = w.bauteil.as_deref() == Some(b.key.as_str());
    let befund = a
        .befunde
        .iter()
        .find(|x| x.bauteil.key == b.key && x.bauteil.paar == b.paar);
    let (status, farbe) = match befund {
        Some(x) if x.abweichend() > 0 => (x.status(), RED),
        Some(x) if x.offen() > 0 => (x.status(), WARNUNG),
        Some(x) => (x.status(), INK),
        None if angabe.belegt() => ("belegt".into(), INK),
        None => ("ungeklärt".into(), WARNUNG),
    };
    let flaeche = b
        .flaeche
        .map_or(String::new(), |f| format!(" · {} m²", zahl(f, 2)));
    let zeile = format!("{} · {}{flaeche} · {status}", b.titel, paartitel(b.paar));
    if ui
        .selectable_label(gewaehlt, txt(zeile).color(farbe))
        .clicked()
    {
        w.bauteil = (!gewaehlt).then(|| b.key.clone());
    }
    if !gewaehlt {
        return;
    }
    for (art, wert) in [
        (Belegart::Anforderung, &angabe.anforderung),
        (Belegart::Vorhanden, &angabe.vorhanden),
    ] {
        ui.horizontal_wrapped(|ui| {
            let text = wert.as_ref().map_or_else(
                || "ungeklärt".to_string(),
                |x| format!("{} · {}", x.anzeige(), x.herkunft()),
            );
            ui.label(txt(format!("{}: {text}", art.titel())));
            if wert.is_some() && ui.button(txt("Beleg entfernen")).clicked() {
                *pruefen = Some(Auftrag::BelegEntfernen {
                    bauteil: b.key.clone(),
                    art,
                });
            }
        });
    }
    ui.horizontal(|ui| {
        for art in Belegart::ALLE {
            ui.selectable_value(&mut w.eingabe.art, art, txt(art.titel()));
        }
    });
    w.eingabe.felder(ui);
    match w.eingabe.wert() {
        Ok(wert) => {
            if ui.button(txt("Beleg prüfen")).clicked() {
                *pruefen = Some(Auftrag::Belegen {
                    bauteil: b.key.clone(),
                    art: w.eingabe.art,
                    wert,
                });
            }
        }
        Err(e) => {
            ui.label(txt(e).color(SUB));
        }
    }
    if let Some(x) = befund {
        super::eigenschaftsdialog::zeigen(ui, book, x, &mut w.merkmal, pruefen);
    }
}

fn vorschau(ui: &mut Ui, w: &mut Werkzeug, sofort: &mut Option<Auftrag>) {
    let Some((auftrag, ergebnis)) = &w.vorschau else {
        return;
    };
    ui.separator();
    ui.label(bold("Vorschau", 12.5).color(TEAL));
    let mut schliessen = false;
    match ergebnis {
        Ok(v) => {
            ui.label(txt(v.text.as_str()));
            for n in &v.nachher {
                let stellen = if n.einheit.is_empty() { 0 } else { 2 };
                let alt = v
                    .vorher
                    .iter()
                    .find(|k| k.titel == n.titel)
                    .map_or_else(|| "–".to_string(), |k| zahl(k.wert, stellen));
                ui.label(
                    txt(format!(
                        "{}: {alt} → {} {}",
                        n.titel,
                        zahl(n.wert, stellen),
                        n.einheit
                    ))
                    .color(SUB),
                );
            }
        }
        Err(e) => {
            ui.label(txt(e.as_str()).color(RED));
        }
    }
    ui.horizontal(|ui| {
        if ergebnis.is_ok() && ui.button(txt("Übernehmen")).clicked() {
            *sofort = Some(auftrag.clone());
        }
        schliessen = ui.button(txt("Verwerfen")).clicked();
    });
    if schliessen {
        w.vorschau = None;
    }
}

/// Für die Fensterprobe.
impl Werkzeug {
    pub(crate) fn zeigen(&mut self, abschottungen: bool) {
        self.fenster = true;
        self.bereich = if abschottungen { Bereich::Abschottungen } else { Bereich::Fluchtwege };
    }
}
