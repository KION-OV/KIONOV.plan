//! Arbeitsbereich „Richtpreise“: suchen, den amtlichen Text lesen, die Ausgabe
//! für das Projekt festlegen und neue Ausgaben laden. Andere Fächer öffnen ihn
//! mit [`Fenster::waehlen`], um eine Position aussuchen zu lassen.
use super::{
    bestand,
    einrichten::{geprueft, Einrichtung, SEITE},
    projekt::datum,
    Auftrag, Ausgabe, Bezug, Frage, Geltung, Katalog, Projektstand, Sprache,
};
use crate::app::{bold, txt, Plan, GUT, HAUPT, INK, PAPER, RED, WARNUNG, WHITE};
use eframe::egui::*;
use std::sync::Arc;

mod liste;

/// Bitte eines anderen Fachs, eine Position auszusuchen.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Auswahl {
    /// Schlüssel des Aufrufers. Er kommt mit der Antwort zurück.
    pub zweck: String,
    /// Wofür gesucht wird, etwa „Außenwand 12 · Dämmung“.
    pub titel: String,
    /// Vorbelegte Suche.
    pub frage: Frage,
}

#[derive(Default)]
pub(crate) struct Fenster {
    pub open: bool,
    frage: Frage,
    sprache: Sprache,
    /// Angezeigte Ausgabe. Ohne Angabe gilt die des Projekts.
    ausgabe: Option<Ausgabe>,
    /// Katalog und Frage, zu denen die Treffer gehören.
    stand: Option<(String, Frage)>,
    treffer: Vec<u32>,
    /// Stamm der gewählten Position.
    wahl: Option<String>,
    auswahl: Option<Auswahl>,
    /// Eigene Suche, solange für ein anderes Fach ausgewählt wird.
    vorher: Option<Frage>,
    antwort: Option<(String, Bezug)>,
    einrichtung: Einrichtung,
    fehler: String,
}
impl Fenster {
    /// Öffnet die Suche für ein anderes Fach.
    pub fn waehlen(&mut self, a: Auswahl) {
        if self.auswahl.is_none() {
            self.vorher = Some(std::mem::replace(&mut self.frage, a.frage.clone()));
        } else {
            self.frage = a.frage.clone();
        }
        self.auswahl = Some(a);
        self.antwort = None;
        self.wahl = None;
        self.fehler.clear();
        self.open = true;
    }
    /// Gewählte Position für diesen Zweck. Sie wird nur einmal ausgegeben.
    pub fn antwort(&mut self, zweck: &str) -> Option<Bezug> {
        self.antwort.take_if(|a| a.0 == zweck).map(|a| a.1)
    }
    /// Neues Projekt. Eine laufende Umwandlung und die Sprache bleiben.
    pub fn zuruecksetzen(&mut self) {
        *self = Self {
            einrichtung: std::mem::take(&mut self.einrichtung),
            sprache: self.sprache,
            ..Default::default()
        };
    }
    fn schliessen(&mut self) {
        self.open = false;
        self.auswahl = None;
        if let Some(f) = self.vorher.take() {
            self.frage = f;
        }
    }
    /// Katalog für die Anzeige: eigene Wahl, sonst Projekt, sonst neueste.
    fn katalog(&self, projekt: &Projektstand) -> Option<Arc<Katalog>> {
        self.ausgabe
            .as_ref()
            .and_then(bestand::fuer)
            .or_else(|| projekt.katalog().cloned())
            .or_else(bestand::neueste)
    }
    fn suchen(&mut self, k: &Katalog) {
        let neu = (k.kopf.inhalt.clone(), self.frage.clone());
        if self.stand.as_ref() == Some(&neu) {
            return;
        }
        self.treffer = k.suche_nummern(&self.frage);
        self.stand = Some(neu);
        let da = |s: &String| {
            self.treffer.iter().any(|i| k.positionen()[*i as usize].stamm() == s.as_str())
        };
        if !self.wahl.as_ref().is_some_and(da) {
            let erster = self.treffer.first();
            self.wahl = erster.map(|i| k.positionen()[*i as usize].stamm().to_owned());
        }
    }
}

/// Was ein Klick auslöst.
enum Tat {
    Schliessen,
    Festlegen(Ausgabe),
    Uebernehmen(Bezug),
    Laden,
    Seite,
}

pub(super) fn knopf(text: &str, haupt: bool) -> Button<'static> {
    Button::new(bold(text, 13.).color(if haupt { WHITE } else { INK }))
        .fill(if haupt { HAUPT } else { PAPER })
        .min_size(vec2(0., 36.))
        .corner_radius(9)
}

/// Titel, Ausgabe, Sprache und Schließen.
fn kopf(ui: &mut Ui, c: &Context, k: Option<&Katalog>, e: &mut Fenster) -> Option<Tat> {
    let mut tat = None;
    ui.horizontal_wrapped(|ui| {
        ui.label(crate::bereich::titel(c, "Richtpreise"));
        if let Some(k) = k {
            ComboBox::from_id_salt("rpv-ausgabe")
                .selected_text(format!("Ausgabe {}", k.kopf.ausgabe.text()))
                .show_ui(ui, |ui| {
                    for a in bestand::alle().iter().rev() {
                        let a = &a.kopf.ausgabe;
                        let text = format!("Ausgabe {}", a.text());
                        if ui.selectable_label(*a == k.kopf.ausgabe, text).clicked() {
                            e.ausgabe = Some(a.clone());
                        }
                    }
                });
            for s in Sprache::ALLE {
                ui.selectable_value(&mut e.sprache, s, s.titel());
            }
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui.add(knopf("Schließen", false)).clicked() {
                tat = Some(Tat::Schliessen);
            }
        });
    });
    if let Some(a) = &e.auswahl {
        ui.label(bold(format!("Position wählen für {}", a.titel), 15.));
    }
    tat
}

/// Suchfeld und Filter.
fn filter(ui: &mut Ui, k: &Katalog, e: &mut Fenster) {
    ui.horizontal_wrapped(|ui| {
        ui.add(
            TextEdit::singleline(&mut e.frage.text)
                .id_salt("rpv-suche")
                .desired_width(280.)
                .hint_text("Begriffe oder Kodex"),
        );
        let s = e.sprache;
        let kapitel = k.kapitel(s);
        let titel = kapitel
            .iter()
            .find(|(n, ..)| *n == e.frage.kapitel)
            .map(|(n, t, _)| format!("{n} · {t}"));
        // Ein vorgegebenes Unterkapitel steht nicht in der Liste der Kapitel.
        let titel = titel.unwrap_or_else(|| {
            if e.frage.kapitel.is_empty() {
                "Alle Kapitel".into()
            } else {
                format!("Gruppe {}", e.frage.kapitel)
            }
        });
        ComboBox::from_id_salt("rpv-kapitel")
            .width(230.)
            .truncate()
            .selected_text(titel)
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut e.frage.kapitel, String::new(), "Alle Kapitel");
                for (n, t, zahl) in &kapitel {
                    let text = format!("{n} · {t} ({zahl})");
                    ui.selectable_value(&mut e.frage.kapitel, (*n).to_owned(), text);
                }
            });
        if let Some((einheit, _)) = e.frage.fuer {
            let mut an = true;
            ui.checkbox(&mut an, format!("Passend zu {}", liste::einheit(einheit)));
            if !an {
                e.frage.fuer = None;
            }
        } else {
            let leer = e.frage.einheit.is_empty();
            ComboBox::from_id_salt("rpv-einheit")
                .width(120.)
                .selected_text(if leer { "Alle Einheiten" } else { e.frage.einheit.as_str() })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut e.frage.einheit, String::new(), "Alle Einheiten");
                    for u in k.einheiten(s) {
                        ui.selectable_value(&mut e.frage.einheit, u.to_owned(), u);
                    }
                });
        }
        ui.checkbox(&mut e.frage.nur_mit_preis, "Nur mit Preis");
        ui.checkbox(&mut e.frage.umweltkriterien, "Umweltkriterien")
            .on_hover_text("Positionen nach Mindestumweltkriterien (MUK, italienisch CAM)");
        if e.frage != Frage::default() && ui.add(knopf("Zurücksetzen", false)).clicked() {
            e.frage = Frage::default();
        }
    });
}

/// Gültigkeit, Herkunft und Bindung an das Projekt.
fn fuss(ui: &mut Ui, k: &Katalog, projekt: &Projektstand, laeuft: bool) -> Option<Tat> {
    let mut tat = None;
    let g = k.kopf.gueltigkeit();
    ui.horizontal_wrapped(|ui| {
        let (text, farbe) = match g.am(&crate::ausgabe::calendar()) {
            Geltung::Gueltig => (format!("Gültig bis {}", datum(&g.bis)), GUT),
            Geltung::NochNicht => ("Noch nicht gültig".into(), WARNUNG),
            Geltung::Uebergang => (
                format!(
                    "Abgelaufen am {}. Für bereits genehmigte Projekte noch bis {} verwendbar.",
                    datum(&g.bis),
                    datum(&g.uebergang_bis)
                ),
                WARNUNG,
            ),
            Geltung::Abgelaufen => (format!("Abgelaufen am {}", datum(&g.bis)), RED),
        };
        ui.label(bold(text, 13.).color(farbe));
        if matches!(projekt, Projektstand::Bereit(p) if p.kopf.ausgabe == k.kopf.ausgabe) {
            ui.label(bold("Für dieses Projekt festgelegt", 13.).color(GUT));
        } else if ui.add(knopf("Für das Projekt festlegen", false)).clicked() {
            tat = Some(Tat::Festlegen(k.kopf.ausgabe.clone()));
        }
        if !laeuft && ui.add(knopf("Neue Ausgabe laden …", false)).clicked() {
            tat = Some(Tat::Laden);
        }
    });
    ui.add(Label::new(txt("Preise mit 15 % allgemeinen Spesen und 10 % Gewinn, ohne Mehrwertsteuer.")).wrap());
    let mut quelle = k.kopf.quellenangabe();
    match geprueft(&k.kopf) {
        Some(true) => quelle.push_str(" · Prüfsummen stimmen"),
        Some(false) => quelle.push_str(" · Dateien weichen vom geprüften Stand ab"),
        None => {}
    }
    ui.add(Label::new(txt(quelle)).wrap());
    tat
}

/// Erster Start ohne Katalog.
fn leer(ui: &mut Ui, laeuft: bool) -> Option<Tat> {
    let mut tat = None;
    ui.add_space(12.);
    if bestand::liest_beilage() {
        ui.label(bold("Das Richtpreisverzeichnis wird eingerichtet", 18.));
        ui.label("PLAN liest die mitgelieferten amtlichen Dateien ein. Das geschieht nur einmal und dauert etwa zehn Sekunden.");
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(500));
        return None;
    }
    ui.label(bold("Noch kein Preisverzeichnis geladen", 18.));
    ui.label("Das Land Südtirol veröffentlicht sein Richtpreisverzeichnis kostenlos. PLAN lädt es nicht von selbst herunter.");
    ui.add_space(8.);
    ui.label("1. Auf der Seite des Landes die beiden XML-Dateien in Deutsch und Italienisch herunterladen, zusammen etwa 6 MB.");
    ui.label("2. Hier beide Dateien zusammen auswählen. Entpacken ist nicht nötig.");
    ui.label("Danach stehen die Preise ohne Internet bereit.");
    ui.add_space(12.);
    ui.horizontal_wrapped(|ui| {
        if ui.add_enabled(!laeuft, knopf("Dateien wählen …", true)).clicked() {
            tat = Some(Tat::Laden);
        }
        if ui.add(knopf("Seite des Landes öffnen", false)).on_hover_text(SEITE).clicked() {
            tat = Some(Tat::Seite);
        }
    });
    for m in bestand::meldungen() {
        ui.label(txt(m).color(RED));
    }
    tat
}

impl Plan {
    pub(crate) fn open_richtpreise(&mut self) {
        self.richtpreise.open = true;
    }
    pub(crate) fn richtpreise_ui(&mut self, c: &Context) {
        bestand::anfordern(c);
        let mut e = std::mem::take(&mut *self.richtpreise);
        if let Some(r) = e.einrichtung.holen() {
            match r {
                Ok(a) => {
                    self.note(format!("Richtpreise {} geladen.", a.text()), false);
                    e.ausgabe = Some(a);
                    e.fehler.clear();
                }
                Err(f) => e.fehler = f,
            }
        }
        if e.open {
            self.richtpreise_bereich(c, &mut e);
        }
        *self.richtpreise = e;
    }
    fn richtpreise_bereich(&mut self, c: &Context, e: &mut Fenster) {
        let id = Id::new("richtpreise");
        let w = crate::bereich::breite(c, 600.);
        let h = crate::bereich::hoehe(c, id, 210., 260.);
        let projekt = self.book.richtpreise.stand();
        let k = e.katalog(&projekt);
        let mut tat = None;
        let antwort = crate::bereich::show(c, id, |ui| {
            ui.set_width(w);
            tat = kopf(ui, c, k.as_deref(), e);
            ui.separator();
            let anteil = e.einrichtung.anteil();
            if let Some(a) = anteil {
                ui.horizontal(|ui| {
                    ui.add(ProgressBar::new(a).desired_width(260.).show_percentage());
                    ui.label("Die amtlichen Dateien werden eingelesen und geprüft.");
                    if ui.add(knopf("Abbrechen", false)).clicked() {
                        e.einrichtung.abbrechen();
                    }
                });
                c.request_repaint_after(std::time::Duration::from_millis(150));
            }
            let neu = match &k {
                None => leer(ui, anteil.is_some()),
                Some(k) => {
                    filter(ui, k, e);
                    e.suchen(k);
                    let gewaehlt = liste::zeigen(ui, w, h, k, e).map(Tat::Uebernehmen);
                    ui.separator();
                    gewaehlt.or(fuss(ui, k, &projekt, anteil.is_some()))
                }
            };
            tat = tat.take().or(neu);
            if !e.fehler.is_empty() {
                ui.label(RichText::new(e.fehler.as_str()).size(14.).color(RED));
            }
        });
        match tat {
            Some(Tat::Schliessen) => e.schliessen(),
            Some(Tat::Festlegen(ausgabe)) => {
                match self.richtpreise_ausfuehren(&Auftrag::Festlegen { ausgabe }) {
                    Ok(_) => e.fehler.clear(),
                    Err(f) => e.fehler = f,
                }
            }
            Some(Tat::Uebernehmen(b)) => {
                if let Some(a) = &e.auswahl {
                    e.antwort = Some((a.zweck.clone(), b));
                }
                e.schliessen();
            }
            Some(Tat::Laden) => {
                let dateien = rfd::FileDialog::new()
                    .set_title("Deutsche und italienische Datei wählen")
                    .add_filter("Richtpreisverzeichnis", &["zip", "xml"])
                    .pick_files();
                if let Some(d) = dateien {
                    e.fehler = e.einrichtung.starten(d, c).err().unwrap_or_default();
                }
            }
            Some(Tat::Seite) => {
                if webbrowser::open(SEITE).is_err() {
                    e.fehler = format!("Der Browser lässt sich nicht öffnen. Die Seite: {SEITE}");
                }
            }
            None if antwort.should_close() => e.schliessen(),
            None => {}
        }
    }
}
