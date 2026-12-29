//! ENT-04 · Bereich „Papierplan“. Links liegt das Blatt mit dem farbigen
//! Vorschlag, rechts stehen Teile, Maße, Lage und das Lesen der Schrift. Jede
//! Änderung am Projekt ist ein [`Vorgang`]. Die Auswertung läuft im Hintergrund.
use super::{
    bild::Grau,
    entzerren::{bildecken, blattecken, Entzerrung, Format},
    erkennung::Wandbild,
    lage::ausgleich,
    lesung::{self, Angaben, Anfrage, Bildblatt, Vorlage},
    *,
};
use crate::app::{bold, txt, AQUA, EDGE, HAUPT, INK, PAPER, RED, SUB, WARNUNG, WHITE};
use crate::konto::bild::{Approval, Flight};
use eframe::egui::*;
use malen::{karte, Blick};
use std::sync::{
    mpsc::{channel, Receiver, TryRecvError},
    Arc,
};

mod malen;
mod probe;
mod teile;
use teile::Formular;

const ID: &str = "papierplan";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Reiter {
    #[default]
    Teile,
    Masse,
    Lage,
    Schrift,
}
const REITER: [(Reiter, &str); 4] =
    [(Reiter::Teile, "Teile"), (Reiter::Masse, "Maße"), (Reiter::Lage, "Lage"), (Reiter::Schrift, "Schrift")];

/// Ergebnis einer Hintergrundarbeit.
enum Fertig {
    Vorlage(Box<Einrichtung>),
    Gerade(Entzerrung, Arc<Grau>, f64),
    Akte(Box<Blatt>, Bildblatt),
    Bild(Herkunft, Bildblatt),
}

/// Ein Blatt zwischen Dateiwahl und Lesung. Noch nichts steht im Projekt.
struct Einrichtung {
    daten: Arc<Vec<u8>>,
    vorlage: Vorlage,
    ecken: [Pt; 4],
    /// Blattrand im Bild gefunden, sonst gilt das ganze Bild.
    rand: bool,
    format: usize,
    eigen: String,
    /// Gerades Blatt mit seiner Verkleinerung für die Anzeige.
    gerade: Option<(Entzerrung, Arc<Grau>, f64)>,
    /// Kontrollmaß in Bildpunkten des geraden Blatts.
    strecke: Vec<Pt>,
    laenge: String,
    name: String,
    geschoss: usize,
    hoehe: String,
    wandbild: Wandbild,
    ersetzt: Option<u32>,
    ecke: Option<usize>,
}
const FORMATE: [&str; 4] = ["DIN quer", "DIN hoch", "Wie im Bild", "Eigenes Verhältnis"];
impl Einrichtung {
    fn neu(datei: &str, daten: Arc<Vec<u8>>, seite: u32, geschoss: usize, ersetzt: Option<u32>) -> R<Self> {
        let vorlage = lesung::oeffnen(datei, &daten, seite)?;
        let gefunden = blattecken(&vorlage.bild);
        let ecken = gefunden.unwrap_or_else(|| bildecken(&vorlage.bild));
        let quer = ecken[0].dist(ecken[1]) >= ecken[0].dist(ecken[3]);
        let name = vorlage.datei.rsplit_once('.').map_or(vorlage.datei.as_str(), |t| t.0);
        Ok(Self {
            name: name.chars().take(80).collect(),
            daten,
            ecken,
            rand: gefunden.is_some(),
            // Ein Scan ohne Rand zeigt das ganze Blatt in seinem Verhältnis.
            format: if gefunden.is_none() { 2 } else { usize::from(!quer) },
            eigen: String::new(),
            gerade: None,
            strecke: Vec::new(),
            laenge: String::new(),
            geschoss,
            hoehe: String::new(),
            wandbild: Wandbild::Selbst,
            ersetzt,
            ecke: None,
            vorlage,
        })
    }
    fn format(&self) -> R<Format> {
        Ok(match self.format {
            0 => Format::DinQuer,
            1 => Format::DinHoch,
            2 => Format::WieImBild,
            _ => Format::Eigen(zahl(&self.eigen, "Verhältnis Breite zu Höhe")?),
        })
    }
    fn angaben(&self) -> R<Angaben> {
        let [a, b] = self.strecke[..] else {
            return Err("Anfang und Ende eines bekannten Maßes auf dem Blatt anklicken.".into());
        };
        if self.name.trim().is_empty() {
            return Err("Einen Namen für das Blatt eingeben.".into());
        }
        Ok(Angaben {
            name: self.name.clone(),
            strecke: (a, b),
            laenge: zahl(&self.laenge, "Länge laut Plan")?,
            geschoss: self.geschoss,
            hoehe: leer_oder_zahl(&self.hoehe, "Lichte Höhe")?,
            wandbild: self.wandbild,
        })
    }
}

/// Vorbereitete Übertragung an den KI-Agenten.
struct Lesung {
    blatt: u32,
    anfrage: Anfrage,
    freigabe: Option<Approval>,
    unterwegs: Option<Flight>,
}

/// Punkte, die als Nächstes auf dem Blatt gesetzt werden.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Setzen {
    #[default]
    Nichts,
    Kontrolle,
    Passpunkt,
}

#[derive(Default)]
pub(crate) struct Editor {
    pub open: bool,
    blatt: Option<u32>,
    teil: Option<u32>,
    reiter: Reiter,
    einrichtung: Option<Box<Einrichtung>>,
    arbeit: Option<(&'static str, Receiver<R<Fertig>>)>,
    /// Bilder dieser Sitzung zu ihren Blättern.
    bilder: Vec<(Herkunft, Bildblatt)>,
    tafel: Option<(Arc<Grau>, TextureHandle)>,
    blick: Blick,
    modellblick: Blick,
    formular: Option<(Formular, Formular)>,
    nur_offene: bool,
    setzen: Setzen,
    punkte: Vec<Pt>,
    mass: [String; 2],
    /// Noch nicht angewendete gemeinsame Punkte.
    passpunkte: Vec<Passpunkt>,
    modellpunkt: [String; 2],
    /// Geschoss und lichte Höhe, sobald jemand sie ändert.
    angaben: Option<(usize, String)>,
    vergleich: Option<u32>,
    person: String,
    lesung: Option<Lesung>,
    verwerfen: bool,
    fehler: String,
}
impl Editor {
    pub(super) fn blatt(&self) -> Option<u32> {
        self.blatt.filter(|_| self.open)
    }
    /// Eingaben, die noch nicht übernommen sind.
    pub fn pending(&self) -> bool {
        self.open
            && (self.einrichtung.is_some()
                || self.arbeit.is_some()
                || !self.passpunkte.is_empty()
                || self.angaben.is_some()
                || self.formular.as_ref().is_some_and(|(jetzt, anfang)| jetzt != anfang))
    }
    fn starten(&mut self, c: &Context, text: &'static str, f: impl FnOnce() -> R<Fertig> + Send + 'static) {
        let (tx, rx) = channel();
        let c = c.clone();
        std::thread::spawn(move || {
            let _ = tx.send(f());
            c.request_repaint();
        });
        self.arbeit = Some((text, rx));
        self.fehler.clear();
    }
    fn bild(&self, b: &Blatt) -> Option<&Bildblatt> {
        self.bilder.iter().find(|(h, _)| *h == b.herkunft).map(|(_, b)| b)
    }
    /// Verwirft alles, was nur zum bisherigen Blatt gehört.
    fn waehlen(&mut self, blatt: Option<u32>) {
        self.blatt = blatt;
        self.teil = None;
        self.formular = None;
        self.setzen = Setzen::Nichts;
        self.punkte.clear();
        self.mass = Default::default();
        self.passpunkte.clear();
        self.modellpunkt = Default::default();
        self.angaben = None;
        self.vergleich = None;
        self.lesung = None;
        self.verwerfen = false;
        self.blick = Blick::default();
    }
    fn textur(&mut self, c: &Context, bild: &Arc<Grau>) -> TextureHandle {
        if let Some((alt, t)) = &self.tafel {
            if Arc::ptr_eq(alt, bild) {
                return t.clone();
            }
        }
        let klein = bild.verkleinern(bild.b.max(bild.h).div_ceil(2048));
        let farbe = ColorImage::from_gray([klein.b, klein.h], &klein.px);
        let t = c.load_texture("Papierplan", farbe, TextureOptions::LINEAR);
        self.tafel = Some((bild.clone(), t.clone()));
        t
    }
}

/// Komma als Dezimalzeichen. „1.200“ wäre mehrdeutig und gilt nicht.
fn zahl(t: &str, name: &str) -> R<f64> {
    let t = t.trim().replace('−', "-");
    if t.is_empty() {
        return Err(format!("{name} eingeben."));
    }
    let v = if t.contains('.') { None } else { t.replace(',', ".").parse::<f64>().ok() };
    v.filter(|v| v.is_finite()).ok_or_else(|| format!("{name} als Zahl mit Komma eingeben."))
}
fn leer_oder_zahl(t: &str, name: &str) -> R<Option<f64>> {
    if t.trim().is_empty() {
        Ok(None)
    } else {
        zahl(t, name).map(Some)
    }
}
fn schreiben(v: f64) -> String {
    format!("{}", (v * 1e4).round() / 1e4 + 0.).replace('.', ",")
}
fn knopf(text: &str, haupt: bool) -> Button<'static> {
    Button::new(bold(text, 13.).color(if haupt { WHITE } else { INK }))
        .fill(if haupt { HAUPT } else { PAPER })
        .min_size(vec2(0., 36.))
        .corner_radius(9)
}
fn feld(ui: &mut Ui, name: &str, einheit: &str, wert: &mut String) {
    ui.horizontal(|ui| {
        let l = ui.add_sized([150., 24.], Label::new(txt(name).size(13.)).truncate());
        ui.add(TextEdit::singleline(wert).desired_width(120.)).labelled_by(l.id);
        ui.label(txt(einheit).size(13.));
    });
}

enum Tat {
    Datei(Option<u32>),
    Seite(u32),
    Gerade,
    Ecken,
    Lesen,
    Blatt(u32),
    BildWaehlen,
    Vorgang(Vorgang),
    Formular(Box<Formular>),
    FormularUebernehmen,
    Uebernehmen,
    Angaben,
    Ausrichten,
    KontrolleSetzen,
    LesungVorbereiten,
    Senden,
    LesungBeenden,
    Verwerfen,
    Weiter,
    Schliessen,
}

impl Plan {
    pub(crate) fn papierplan_oeffnen(&mut self) {
        if self.proposal.is_some() || self.job.is_some() || self.tech.pending() {
            self.note("Zuerst die laufende Änderung abschließen.", true);
            return;
        }
        self.papierplan.open = true;
        let r = &self.book.papierplaene;
        if self.papierplan.blatt.is_none_or(|nr| r.blatt(nr).is_err()) {
            let letztes = r.blaetter.last().map(|b| b.nr);
            self.papierplan.waehlen(letztes);
        }
    }

    fn papierplan_datei(&mut self, c: &Context, ersetzt: Option<u32>) -> R<()> {
        let Some((datei, daten)) = datei_waehlen()? else { return Ok(()) };
        // Ein zweites Blatt gehört meist zum Geschoss darüber.
        let ebenen = self.book.house.as_ref().map_or(1, |h| h.levels.len());
        let r = &self.book.papierplaene;
        let geschoss = match ersetzt {
            Some(nr) => r.blatt(nr)?.geschoss,
            None => (0..ebenen).find(|ix| !r.blaetter.iter().any(|b| b.geschoss == *ix)).unwrap_or(ebenen),
        };
        self.papierplan.starten(c, "Datei wird geöffnet", move || {
            Einrichtung::neu(&datei, Arc::new(daten), 1, geschoss.min(MAX_LEVELS - 1), ersetzt)
                .map(|e| Fertig::Vorlage(Box::new(e)))
        });
        Ok(())
    }

    fn papierplan_tat(&mut self, c: &Context, tat: Tat) -> R<()> {
        self.papierplan.fehler.clear();
        let blatt = self.papierplan.blatt;
        match tat {
            Tat::Datei(ersetzt) => self.papierplan_datei(c, ersetzt)?,
            Tat::Seite(seite) => {
                let e = self.papierplan.einrichtung.as_ref().ok_or("Es ist keine Datei geöffnet.")?;
                let (datei, daten) = (e.vorlage.datei.clone(), e.daten.clone());
                let (geschoss, ersetzt) = (e.geschoss, e.ersetzt);
                self.papierplan.starten(c, "Seite wird geöffnet", move || {
                    Einrichtung::neu(&datei, daten, seite, geschoss, ersetzt).map(|e| Fertig::Vorlage(Box::new(e)))
                });
            }
            Tat::Gerade => {
                let e = self.papierplan.einrichtung.as_ref().ok_or("Es ist keine Datei geöffnet.")?;
                let (ecken, format, bild) = (e.ecken, e.format()?, e.vorlage.bild.clone());
                self.papierplan.starten(c, "Blatt wird gerade gestellt", move || {
                    let e = Entzerrung::neu(ecken, format)?.ausrichten(&bild)?;
                    let schritt = (e.b.max(e.h) / 2048.).max(1.);
                    Ok(Fertig::Gerade(e, Arc::new(e.raster(&bild, schritt)?), schritt))
                });
            }
            Tat::Ecken => {
                if let Some(e) = &mut self.papierplan.einrichtung {
                    e.gerade = None;
                    e.strecke.clear();
                }
                self.papierplan.blick = Blick::default();
            }
            Tat::Lesen => {
                let e = self.papierplan.einrichtung.as_ref().ok_or("Es ist keine Datei geöffnet.")?;
                let angaben = e.angaben()?;
                let (gerade, _, _) = e.gerade.as_ref().ok_or("Zuerst das Blatt gerade stellen.")?;
                let (vorlage, gerade) = (e.vorlage.clone(), *gerade);
                self.papierplan.starten(c, "Plan wird auf diesem Gerät gelesen", move || {
                    lesung::blatt(&vorlage, &gerade, &angaben).map(|(b, bild)| Fertig::Akte(Box::new(b), bild))
                });
            }
            Tat::Blatt(nr) => {
                if self.papierplan.pending() {
                    self.papierplan.verwerfen = true;
                } else {
                    self.papierplan.waehlen(Some(nr));
                }
            }
            Tat::BildWaehlen => {
                let b = self.book.papierplaene.blatt(blatt.ok_or("Kein Blatt gewählt.")?)?.clone();
                if let Some((datei, daten)) = datei_waehlen()? {
                    self.papierplan.starten(c, "Bild wird vorbereitet", move || {
                        let bild = lesung::wiederherstellen(&b, &datei, &daten)?;
                        Ok(Fertig::Bild(b.herkunft, bild))
                    });
                }
            }
            Tat::Vorgang(v) => {
                v.ausfuehren(self)?;
                self.papierplan.formular = None;
            }
            Tat::Formular(f) => {
                self.papierplan.formular = Some((*f.clone(), *f));
                self.papierplan.verwerfen = false;
            }
            Tat::FormularUebernehmen => {
                let (f, _) = self.papierplan.formular.as_ref().ok_or("Es gibt keine Eingabe.")?;
                let nr = blatt.ok_or("Kein Blatt gewählt.")?;
                f.vorgang(self.book.papierplaene.blatt(nr)?)?.ausfuehren(self)?;
                self.papierplan.formular = None;
            }
            Tat::Uebernehmen => {
                Vorgang::Uebernehmen { blatt: blatt.ok_or("Kein Blatt gewählt.")? }.ausfuehren(self)?;
            }
            Tat::Angaben => {
                let (geschoss, hoehe) = self.papierplan.angaben.clone().ok_or("Es gibt keine Eingabe.")?;
                let hoehe = leer_oder_zahl(&hoehe, "Lichte Höhe")?;
                let blatt = blatt.ok_or("Kein Blatt gewählt.")?;
                Vorgang::Einstellen { blatt, geschoss: Some(geschoss), hoehe }.ausfuehren(self)?;
                self.papierplan.angaben = None;
            }
            Tat::Ausrichten => {
                let punkte = self.papierplan.passpunkte.clone();
                Vorgang::Ausrichten { blatt: blatt.ok_or("Kein Blatt gewählt.")?, punkte }.ausfuehren(self)?;
                self.papierplan.passpunkte.clear();
                self.papierplan.punkte.clear();
                self.papierplan.setzen = Setzen::Nichts;
            }
            Tat::KontrolleSetzen => {
                let [a, b] = self.papierplan.punkte[..] else {
                    return Err("Anfang und Ende auf dem Blatt anklicken.".into());
                };
                let [name, laenge] = &self.papierplan.mass;
                let mass = Kontrollmass { name: name.trim().into(), a, b, soll: zahl(laenge, "Länge laut Quelle")? };
                Vorgang::KontrolleSetzen { blatt: blatt.ok_or("Kein Blatt gewählt.")?, mass }.ausfuehren(self)?;
                self.papierplan.punkte.clear();
                self.papierplan.mass = Default::default();
                self.papierplan.setzen = Setzen::Nichts;
            }
            Tat::LesungVorbereiten => {
                let nr = blatt.ok_or("Kein Blatt gewählt.")?;
                let b = self.book.papierplaene.blatt(nr)?;
                let bild = self.papierplan.bild(b).ok_or("Zuerst das Bild zu diesem Blatt wählen.")?;
                let anfrage = lesung::anfrage(b, bild)?;
                let freigabe = self.konto.stage_image(lesung::REGELN, anfrage.auftrag.clone(), anfrage.bild.clone())?;
                // Zu sehen ist genau das Blatt, das gesendet würde.
                self.papierplan.blick = Blick::default();
                self.papierplan.lesung = Some(Lesung { blatt: nr, anfrage, freigabe: Some(freigabe), unterwegs: None });
            }
            Tat::Senden => {
                let l = self.papierplan.lesung.as_mut().ok_or("Es ist nichts vorbereitet.")?;
                let freigabe = l.freigabe.take().ok_or("Die Übertragung läuft schon.")?;
                match freigabe.send(&self.konto, &l.anfrage.auftrag, &l.anfrage.bild, c) {
                    Ok(f) => l.unterwegs = Some(f),
                    Err(e) => {
                        self.papierplan.lesung = None;
                        return Err(e);
                    }
                }
            }
            Tat::LesungBeenden => {
                let gesendet = self.papierplan.lesung.take().is_some_and(|l| l.unterwegs.is_some());
                if gesendet {
                    return Err("Antwort wird verworfen. Bereits gesendete Daten bleiben übertragen.".into());
                }
            }
            Tat::Verwerfen => {
                self.papierplan.einrichtung = None;
                self.papierplan.arbeit = None;
                self.papierplan.waehlen(blatt);
            }
            Tat::Weiter => self.papierplan.verwerfen = false,
            Tat::Schliessen => self.papierplan.open = false,
        }
        Ok(())
    }

    /// Nimmt fertige Hintergrundarbeit und die Antwort des Agenten an.
    fn papierplan_takt(&mut self) -> R<()> {
        if let Some((_, rx)) = &self.papierplan.arbeit {
            let antwort = match rx.try_recv() {
                Err(TryRecvError::Empty) => None,
                Err(TryRecvError::Disconnected) => Some(Err("Die Auswertung wurde unterbrochen.".to_owned())),
                Ok(v) => Some(v),
            };
            if let Some(v) = antwort {
                self.papierplan.arbeit = None;
                self.papierplan_fertig(v?)?;
            }
        }
        let antwort = self.papierplan.lesung.as_ref().and_then(|l| l.unterwegs.as_ref()).and_then(|f| f.poll(&self.konto));
        if let Some(text) = antwort {
            let l = self.papierplan.lesung.take().ok_or("Es ist nichts unterwegs.")?;
            let b = self.book.papierplaene.blatt(l.blatt)?;
            let (lesarten, weg) = lesung::antwort(&text?, b, &l.anfrage.teile)?;
            Vorgang::Texte { blatt: l.blatt, lesarten }.ausfuehren(self)?;
            if weg > 0 {
                return Err(format!("{} nicht übernommen.", anzahl(weg, "unpassende Lesart wurde", "unpassende Lesarten wurden")));
            }
        }
        Ok(())
    }
    fn papierplan_fertig(&mut self, f: Fertig) -> R<()> {
        match f {
            Fertig::Vorlage(e) => {
                let blatt = self.papierplan.blatt;
                self.papierplan.waehlen(blatt);
                self.papierplan.einrichtung = Some(e);
            }
            Fertig::Gerade(e, bild, schritt) => {
                self.papierplan.blick = Blick::default();
                if let Some(x) = &mut self.papierplan.einrichtung {
                    x.gerade = Some((e, bild, schritt));
                    x.strecke.clear();
                }
            }
            Fertig::Akte(b, bild) => {
                let ersetzt = self.papierplan.einrichtung.as_ref().and_then(|e| e.ersetzt);
                let herkunft = b.herkunft.clone();
                Vorgang::Einlesen { akte: b, ersetzt }.ausfuehren(self)?;
                let nr = ersetzt.unwrap_or(self.book.papierplaene.zaehler);
                self.papierplan.bilder.retain(|(h, _)| *h != herkunft);
                self.papierplan.bilder.push((herkunft, bild));
                self.papierplan.einrichtung = None;
                self.papierplan.waehlen(Some(nr));
                self.papierplan.reiter = Reiter::Teile;
            }
            Fertig::Bild(h, bild) => {
                self.papierplan.bilder.retain(|(alt, _)| *alt != h);
                self.papierplan.bilder.push((h, bild));
            }
        }
        Ok(())
    }

    /// Einmal je Bild.
    pub(crate) fn papierplan_ui(&mut self, c: &Context) {
        if !self.papierplan.open {
            return;
        }
        if let Err(f) = self.papierplan_takt() {
            self.papierplan.fehler = f;
        }
        let id = Id::new(ID);
        let flaeche = vec2(crate::bereich::breite(c, 600.), crate::bereich::hoehe(c, id, 170., 300.));
        let mut e = std::mem::take(&mut self.papierplan);
        let antwort = crate::bereich::show(c, id, |ui| {
            ui.set_width(flaeche.x);
            inhalt(ui, c, flaeche, &self.doc, &self.book, &mut e)
        });
        let ende = antwort.should_close() || matches!(antwort.inner, Some(Tat::Schliessen));
        self.papierplan = e;
        if ende {
            if self.papierplan.pending() {
                self.papierplan.verwerfen = true;
            } else {
                self.papierplan.lesung = None;
                self.papierplan.open = false;
            }
        } else if let Some(tat) = antwort.inner {
            if let Err(f) = self.papierplan_tat(c, tat) {
                self.papierplan.fehler = f;
            }
        }
    }
}

fn datei_waehlen() -> R<Option<(String, Vec<u8>)>> {
    let wahl = rfd::FileDialog::new().add_filter("Papierplan", &["pdf", "png", "jpg", "jpeg"]).pick_file();
    let Some(pfad) = wahl else { return Ok(None) };
    let fehler = |_| "Die Datei lässt sich nicht öffnen.".to_owned();
    if std::fs::metadata(&pfad).map_err(fehler)?.len() > lesung::DATEI {
        return Err("Die Datei ist größer als 80 MB. Bitte nur die Seite mit dem Grundriss speichern.".into());
    }
    let daten = std::fs::read(&pfad).map_err(fehler)?;
    // Ins Projekt kommt nur der Name, nie der Pfad.
    let name = pfad.file_name().map_or_else(|| "Papierplan".into(), |n| n.to_string_lossy().into_owned());
    Ok(Some((name, daten)))
}

fn spalte(ui: &mut Ui, name: &str, groesse: Vec2, add: impl FnOnce(&mut Ui)) {
    ui.allocate_ui_with_layout(groesse, Layout::top_down(Align::Min), |ui| {
        ui.set_width(groesse.x);
        ScrollArea::vertical()
            .id_salt((ID, name))
            .max_height(groesse.y)
            .auto_shrink([false, false])
            .show(ui, add);
    });
}

fn inhalt(ui: &mut Ui, c: &Context, flaeche: Vec2, doc: &Doc, book: &Book, e: &mut Editor) -> Option<Tat> {
    let mut tat = None;
    ui.horizontal(|ui| {
        ui.label(crate::bereich::titel(c, "Papierplan"));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui.add(knopf("Schließen", false)).clicked() {
                tat = Some(Tat::Schliessen);
            }
            if e.einrichtung.is_none() && ui.add_enabled(e.arbeit.is_none(), knopf("Papierplan wählen …", false)).clicked() {
                tat = Some(Tat::Datei(None));
            }
        });
    });
    if !e.fehler.is_empty() {
        ui.label(txt(&e.fehler).size(13.).color(RED));
    }
    if let Some((text, _)) = &e.arbeit {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label(txt(*text).size(13.));
        });
    }
    if e.verwerfen && e.pending() {
        ui.horizontal_wrapped(|ui| {
            ui.label(bold("Eingaben verwerfen?", 14.));
            if ui.add(knopf("Weiter bearbeiten", true)).clicked() {
                tat = Some(Tat::Weiter);
            }
            if ui.add(knopf("Verwerfen", false)).clicked() {
                tat = Some(Tat::Verwerfen);
            }
        });
    }
    ui.separator();
    let schmal = flaeche.x < 900.;
    let (links, rechts) = if schmal {
        (vec2(flaeche.x, flaeche.y * 0.5), vec2(flaeche.x, flaeche.y * 0.45))
    } else {
        (vec2(flaeche.x * 0.62, flaeche.y), vec2(flaeche.x * 0.35, flaeche.y))
    };
    if let Some(mut x) = e.einrichtung.take() {
        let frei = e.arbeit.is_none();
        let mut beide = |ui: &mut Ui| {
            einrichten_bild(ui, c, links, e, &mut x);
            if !schmal {
                ui.separator();
            }
            spalte(ui, "einrichten", rechts, |ui| {
                ui.add_enabled_ui(frei, |ui| tat = einrichten(ui, book, &mut x).or(tat.take()));
            });
        };
        if schmal {
            beide(ui);
        } else {
            ui.horizontal_top(beide);
        }
        e.einrichtung = Some(x);
        return tat;
    }
    let blatt = e.blatt.and_then(|nr| book.papierplaene.blatt(nr).ok());
    let Some(b) = blatt else {
        ui.add_space(24.);
        ui.label(bold("Aus einem Papierplan wird ein bearbeitbarer Bestand", 18.));
        ui.label(txt("Scan, PDF oder ein schräges Foto wählen. PLAN liest Wände, Öffnungen, Treppen, Räume und Maßketten auf diesem Gerät und zeigt sie als Vorschlag.").size(14.));
        ui.add_space(8.);
        if ui.add_enabled(e.arbeit.is_none(), knopf("Papierplan wählen …", true)).clicked() {
            tat = Some(Tat::Datei(None));
        }
        return tat;
    };
    let mut beide = |ui: &mut Ui| {
        ui.allocate_ui_with_layout(links, Layout::top_down(Align::Min), |ui| {
            tat = blattbild(ui, c, links, book, e, b).or(tat.take());
        });
        if !schmal {
            ui.separator();
        }
        spalte(ui, "blatt", rechts, |ui| {
            tat = seite(ui, doc, book, e, b).or(tat.take());
        });
    };
    if schmal {
        beide(ui);
    } else {
        ui.horizontal_top(beide);
    }
    tat
}

// ---- Einrichten ----

fn einrichten_bild(ui: &mut Ui, c: &Context, groesse: Vec2, e: &mut Editor, x: &mut Einrichtung) {
    if let Some((gerade, bild, _)) = &x.gerade {
        let mass = (gerade.b, gerade.h);
        let t = e.textur(c, &bild.clone());
        let (r, a, maler) = karte(ui, groesse, Some(&t), mass, &mut e.blick, true);
        if let (true, Some(p)) = (r.clicked(), r.interact_pointer_pos()) {
            if x.strecke.len() >= 2 {
                x.strecke.clear();
            }
            let p = a.her(p);
            // Ist die Strecke fast waagrecht oder senkrecht, gilt sie als gerade.
            let p = match x.strecke.first() {
                Some(q) if (p.x - q.x).abs() < 0.02 * (p.y - q.y).abs() => Pt::new(q.x, p.y),
                Some(q) if (p.y - q.y).abs() < 0.02 * (p.x - q.x).abs() => Pt::new(p.x, q.y),
                _ => p,
            };
            x.strecke.push(p);
        }
        malen::strecke(&maler, &a, &x.strecke, "Kontrollmaß");
        return;
    }
    let bild = x.vorlage.bild.clone();
    let mass = (bild.b as f64, bild.h as f64);
    let t = e.textur(c, &bild);
    let alt = e.blick;
    let (r, a, maler) = karte(ui, groesse, Some(&t), mass, &mut e.blick, x.ecke.is_none());
    if r.drag_started() {
        let start = ui.input(|i| i.pointer.press_origin());
        x.ecke = start.and_then(|p| (0..4).find(|i| a.hin(x.ecken[*i]).distance(p) < 16.));
    }
    if let (Some(i), Some(p)) = (x.ecke, r.interact_pointer_pos()) {
        // Die Ecke bewegt sich, das Bild bleibt liegen.
        e.blick = alt;
        let p = a.her(p);
        x.ecken[i] = Pt::new(p.x.clamp(0., mass.0), p.y.clamp(0., mass.1));
    }
    if r.drag_stopped() {
        x.ecke = None;
    }
    let ecken = x.ecken.map(|p| a.hin(p));
    for i in 0..4 {
        maler.line_segment([ecken[i], ecken[(i + 1) % 4]], Stroke::new(2.0_f32, AQUA));
    }
    for (p, name) in ecken.into_iter().zip(["1", "2", "3", "4"]) {
        maler.circle(p, 10., HAUPT, Stroke::new(2.0_f32, WHITE));
        maler.text(p, Align2::CENTER_CENTER, name, FontId::proportional(12.), WHITE);
    }
}

fn geschosswahl(ui: &mut Ui, book: &Book, salz: &str, ix: &mut usize) {
    let ebenen = book.house.as_ref().map_or(1, |h| h.levels.len());
    let name = |i: usize| {
        if i < ebenen {
            book.level_name(i)
        } else {
            format!("Neu über {}", book.level_name(ebenen - 1))
        }
    };
    ui.horizontal(|ui| {
        ui.add_sized([150., 24.], Label::new(txt("Geschoss").size(13.)));
        ComboBox::from_id_salt((ID, salz)).selected_text(name(*ix)).show_ui(ui, |ui| {
            for i in 0..=ebenen.min(MAX_LEVELS - 1) {
                ui.selectable_value(ix, i, name(i));
            }
        });
    });
}

fn einrichten(ui: &mut Ui, book: &Book, x: &mut Einrichtung) -> Option<Tat> {
    let mut tat = None;
    ui.label(bold(&x.vorlage.datei, 15.));
    if let Some(h) = &x.vorlage.hinweis {
        ui.label(txt(h).size(13.).color(WARNUNG));
    }
    if x.gerade.is_none() {
        ui.label(bold("1 · Blatt gerade stellen", 14.));
        if x.vorlage.seiten > 1 {
            ui.horizontal(|ui| {
                ui.label(txt(format!("Seite {} von {}", x.vorlage.seite, x.vorlage.seiten)).size(13.));
                if ui.add_enabled(x.vorlage.seite > 1, Button::new("Zurück")).clicked() {
                    tat = Some(Tat::Seite(x.vorlage.seite - 1));
                }
                if ui.add_enabled((x.vorlage.seite as usize) < x.vorlage.seiten, Button::new("Weiter")).clicked() {
                    tat = Some(Tat::Seite(x.vorlage.seite + 1));
                }
            });
        }
        let text = if x.rand {
            "Die Blattecken sind vorgeschlagen. Die vier Griffe bei Bedarf auf die Papierecken ziehen."
        } else {
            "Es gilt das ganze Bild. Bei einem schrägen Foto die vier Griffe auf die Papierecken ziehen."
        };
        ui.label(txt(text).size(13.));
        ui.label(txt("1 liegt oben links, dann weiter im Uhrzeigersinn.").size(13.));
        ui.add_space(6.);
        ui.label(txt("Papierformat").size(13.));
        ui.horizontal_wrapped(|ui| {
            for (i, f) in FORMATE.iter().enumerate() {
                ui.selectable_value(&mut x.format, i, *f);
            }
        });
        if x.format == 3 {
            feld(ui, "Breite : Höhe", "", &mut x.eigen);
        }
        ui.horizontal_wrapped(|ui| {
            if ui.button("Ecken suchen").clicked() {
                let gefunden = blattecken(&x.vorlage.bild);
                x.rand = gefunden.is_some();
                x.ecken = gefunden.unwrap_or_else(|| bildecken(&x.vorlage.bild));
            }
            if ui.button("Ganzes Bild").clicked() {
                (x.rand, x.ecken) = (false, bildecken(&x.vorlage.bild));
            }
        });
        ui.add_space(8.);
        ui.horizontal_wrapped(|ui| {
            if ui.add(knopf("Blatt gerade stellen", true)).clicked() {
                tat = Some(Tat::Gerade);
            }
            if ui.add(knopf("Abbrechen", false)).clicked() {
                tat = Some(Tat::Verwerfen);
            }
        });
        return tat;
    }
    ui.label(bold("2 · Maßstab und Geschoss", 14.));
    let text = match x.strecke.len() {
        0 => "Den Anfang eines bekannten Maßes auf dem Blatt anklicken. Ein langes Maß ist genauer.",
        1 => "Jetzt das Ende des Maßes anklicken.",
        _ => "Das Maß ist gesetzt. Ein weiterer Klick beginnt neu.",
    };
    ui.label(txt(text).size(13.));
    feld(ui, "Länge laut Plan", "m", &mut x.laenge);
    feld(ui, "Name des Blatts", "", &mut x.name);
    geschosswahl(ui, book, "geschoss neu", &mut x.geschoss);
    feld(ui, "Lichte Höhe", "m", &mut x.hoehe);
    ui.label(txt("Der Grundriss nennt die Höhe nicht. Sie kann auch später folgen.").size(12.).color(SUB));
    ui.horizontal_wrapped(|ui| {
        ui.label(txt("Wände").size(13.));
        for (w, name) in [
            (Wandbild::Selbst, "Selbst erkennen"),
            (Wandbild::Gefuellt, "Gefüllt"),
            (Wandbild::Umriss, "Nur Umriss oder Schraffur"),
        ] {
            ui.selectable_value(&mut x.wandbild, w, name);
        }
    });
    ui.add_space(8.);
    ui.horizontal_wrapped(|ui| {
        if ui.add(knopf("Plan lesen", true)).clicked() {
            tat = Some(Tat::Lesen);
        }
        if ui.add(knopf("Zurück zu den Ecken", false)).clicked() {
            tat = Some(Tat::Ecken);
        }
        if ui.add(knopf("Abbrechen", false)).clicked() {
            tat = Some(Tat::Verwerfen);
        }
    });
    ui.label(txt("Gelesen wird auf diesem Gerät. Der Plan wird nicht übertragen.").size(12.).color(SUB));
    tat
}

// ---- Blatt ----

/// Nächste Wandecke auf dem Blatt, sonst der Punkt selbst.
fn einrasten(b: &Blatt, p: Pt, nah: f64) -> Pt {
    b.teile
        .iter()
        .filter(|t| t.gilt())
        .filter_map(|t| match &t.was {
            Was::Wand { a, b, .. } => Some([*a, *b]),
            _ => None,
        })
        .flatten()
        .filter(|q| q.dist(p) <= nah)
        .min_by(|x, y| x.dist(p).total_cmp(&y.dist(p)))
        .unwrap_or(p)
}

fn blattbild(ui: &mut Ui, c: &Context, groesse: Vec2, book: &Book, e: &mut Editor, b: &Blatt) -> Option<Tat> {
    let mut tat = None;
    ui.horizontal_wrapped(|ui| {
        for x in &book.papierplaene.blaetter {
            if ui.selectable_label(x.nr == b.nr, txt(&x.name).size(13.)).clicked() && x.nr != b.nr {
                tat = Some(Tat::Blatt(x.nr));
            }
        }
    });
    let bild = e.bild(b).cloned();
    if bild.is_none() {
        ui.horizontal_wrapped(|ui| {
            ui.label(txt(format!("Das Bild „{}“ liegt nicht im Projekt.", b.herkunft.datei)).size(13.));
            if ui.button("Bild wählen …").clicked() {
                tat = Some(Tat::BildWaehlen);
            }
        });
    }
    let textur = bild.as_ref().map(|x| e.textur(c, &x.bild));
    let h = &b.herkunft;
    let groesse = vec2(groesse.x, (groesse.y - 64.).max(200.));
    let (r, a, maler) = karte(ui, groesse, textur.as_ref(), (h.b * h.meter, h.h * h.meter), &mut e.blick, true);
    // Vor der Freigabe ist nur das Bild zu sehen, das gesendet würde.
    if e.lesung.is_some() {
        return tat;
    }
    if let Some(anderes) = e.vergleich.and_then(|nr| book.papierplaene.blatt(nr).ok()) {
        malen::vergleich(&maler, &a, b, anderes);
    }
    malen::vorschlag(&maler, &a, b, e.teil);
    malen::hinweise(&maler, &a, &pruefung::hinweise(b));
    malen::strecke(&maler, &a, &e.punkte, "");
    let alle = b.passpunkte.iter().filter(|_| e.passpunkte.is_empty()).chain(&e.passpunkte);
    for (i, p) in alle.enumerate() {
        malen::marke(&maler, a.hin(p.blatt), &(i + 1).to_string());
    }
    if let (true, Some(p)) = (r.clicked(), r.interact_pointer_pos()) {
        let p = a.her(p);
        let nah = 10. / a.k as f64;
        match e.setzen {
            Setzen::Kontrolle => {
                if e.punkte.len() >= 2 {
                    e.punkte.clear();
                }
                e.punkte.push(p);
            }
            Setzen::Passpunkt => e.punkte = vec![einrasten(b, p, nah.max(0.15))],
            Setzen::Nichts if e.formular.as_ref().is_some_and(|(j, alt)| j != alt) => e.verwerfen = true,
            Setzen::Nichts => {
                e.teil = malen::treffer(b, p, nah);
                e.formular = None;
                if e.teil.is_some() {
                    e.reiter = Reiter::Teile;
                }
            }
        }
    }
    tat
}

fn seite(ui: &mut Ui, doc: &Doc, book: &Book, e: &mut Editor, b: &Blatt) -> Option<Tat> {
    let mut tat = None;
    let zahl = |f: fn(&Teil) -> bool| b.teile.iter().filter(|t| f(t)).count();
    let offen = zahl(|t| t.stand == Stand::Vorschlag && !matches!(t.was, Was::Mass { .. }));
    let bereit = zahl(|t| t.stand == Stand::Angenommen && !matches!(t.was, Was::Mass { .. }));
    ui.label(bold(format!("{} · {}", b.name, book.level_name(b.geschoss)), 16.));
    ui.label(txt(format!("{offen} offen · {bereit} angenommen · {} im Modell", zahl(|t| t.stand.uebernommen()))).size(13.));
    ui.horizontal_wrapped(|ui| {
        if ui.add_enabled(bereit > 0, knopf("Ins Modell übernehmen", true)).clicked() {
            tat = Some(Tat::Uebernehmen);
        }
        let sicher = b.teile.iter().any(|t| t.stand == Stand::Vorschlag && t.unsicher.is_none());
        if ui.add_enabled(sicher, knopf("Eindeutige annehmen", false)).clicked() {
            tat = Some(Tat::Vorgang(Vorgang::SichereAnnehmen { blatt: b.nr }));
        }
    });
    ui.horizontal_wrapped(|ui| {
        for (r, name) in REITER {
            ui.selectable_value(&mut e.reiter, r, name);
        }
    });
    ui.separator();
    match e.reiter {
        Reiter::Teile => teile::zeigen(ui, e, b),
        Reiter::Masse => masse_zeigen(ui, book, e, b),
        Reiter::Lage => lage_zeigen(ui, doc, book, e, b),
        Reiter::Schrift => schrift(ui, e, b),
    }
    .or(tat)
}

fn probe_zeigen(ui: &mut Ui, p: &pruefung::Probe) {
    let (farbe, wort) = if p.stimmt() { (INK, "Stimmt") } else { (RED, "Weicht ab") };
    ui.label(txt(format!("{wort} · {}", p.text())).size(13.).color(farbe));
}

fn masse_zeigen(ui: &mut Ui, book: &Book, e: &mut Editor, b: &Blatt) -> Option<Tat> {
    let mut tat = None;
    ui.label(bold("Unabhängige Kontrollmaße", 14.));
    ui.label(
        txt(format!("Den Maßstab setzt ein Maß von {} m. Es zählt nicht als Gegenprobe.", masse::meter(b.massstab.soll))).size(13.),
    );
    for p in pruefung::kontrollen(b) {
        ui.push_id(("kontrolle", &p.name), |ui| {
            probe_zeigen(ui, &p);
            if ui.button("Entfernen").clicked() {
                tat = Some(Tat::Vorgang(Vorgang::KontrolleEntfernen { blatt: b.nr, name: p.name.clone() }));
            }
        });
    }
    if e.setzen == Setzen::Kontrolle {
        ui.label(txt("Anfang und Ende auf dem Blatt anklicken.").size(13.));
        if let [p, q] = e.punkte[..] {
            ui.label(txt(format!("Gemessen {} m", masse::meter(p.dist(q)))).size(13.).color(INK));
        }
        feld(ui, "Bezeichnung", "", &mut e.mass[0]);
        feld(ui, "Länge laut Quelle", "m", &mut e.mass[1]);
        ui.horizontal_wrapped(|ui| {
            if ui.add(knopf("Kontrollmaß eintragen", true)).clicked() {
                tat = Some(Tat::KontrolleSetzen);
            }
            if ui.add(knopf("Abbrechen", false)).clicked() {
                e.setzen = Setzen::Nichts;
                e.punkte.clear();
            }
        });
    } else if ui.add(knopf("Kontrollmaß setzen …", false)).clicked() {
        e.setzen = Setzen::Kontrolle;
        e.punkte.clear();
    }
    ui.separator();
    ui.label(bold("Gelesene Maße gegen den Plan", 14.));
    let mut proben = pruefung::kettensummen(b);
    proben.extend(pruefung::masszahlen(b));
    proben.sort_by_key(pruefung::Probe::stimmt);
    if proben.is_empty() {
        ui.label(txt("Noch keine Maßzahl gelesen. Unter „Teile“ eintragen oder unter „Schrift“ lesen lassen.").size(13.));
    }
    for p in &proben {
        probe_zeigen(ui, p);
    }
    let andere: Vec<&Blatt> =
        book.papierplaene.blaetter.iter().filter(|x| x.nr != b.nr && x.geschoss == b.geschoss).collect();
    if !andere.is_empty() {
        ui.separator();
        ui.label(bold("Mit einem anderen Blatt überlagern", 14.));
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut e.vergleich, None, "Keins");
            for x in &andere {
                ui.selectable_value(&mut e.vergleich, Some(x.nr), &x.name);
            }
        });
        if let Some(x) = andere.iter().find(|x| Some(x.nr) == e.vergleich) {
            vergleich_zeigen(ui, b, x);
        }
    }
    tat
}
fn vergleich_zeigen(ui: &mut Ui, b: &Blatt, x: &Blatt) {
    let v = pruefung::vergleichen(b, x);
    ui.label(
        txt(format!(
            "{} und {} stimmen überein, größter Abstand {} m.",
            anzahl(v.waende.len(), "Wand", "Wände"),
            anzahl(v.oeffnungen.len(), "Öffnung", "Öffnungen"),
            masse::meter(v.groesster())
        ))
        .size(13.)
        .color(INK),
    );
    let namen = |b: &Blatt, l: &[u32]| {
        l.iter().filter_map(|nr| b.teil(*nr).ok()).map(Teil::name).collect::<Vec<_>>().join(", ")
    };
    for (blatt, liste) in [(b, &v.nur_erstes), (x, &v.nur_zweites)] {
        if !liste.is_empty() {
            ui.label(txt(format!("Nur auf „{}“: {}", blatt.name, namen(blatt, liste))).size(13.).color(WARNUNG));
        }
    }
    let anders: Vec<u32> = v.andere_art.iter().map(|p| p.0).collect();
    if !anders.is_empty() {
        ui.label(txt(format!("Verschieden gelesen: {}", namen(b, &anders))).size(13.).color(WARNUNG));
    }
}

/// Grundriss, an dem sich das Blatt ausrichten lässt: das eigene Geschoss,
/// sonst das nächste mit Wänden.
fn bezugsplan(doc: &Doc, book: &Book, ix: usize) -> Option<(usize, Doc)> {
    let ebenen = book.house.as_ref().map_or(1, |h| h.levels.len());
    let mut wahl: Vec<usize> = (0..ebenen).collect();
    wahl.sort_by_key(|i| i.abs_diff(ix));
    wahl.into_iter()
        .map(|i| (i, book.house.as_ref().map_or_else(|| doc.clone(), |h| h.doc(doc, i).clone())))
        .find(|(_, d)| d.items.iter().any(|i| i.kind == Kind::Wall))
}

fn lage_zeigen(ui: &mut Ui, doc: &Doc, book: &Book, e: &mut Editor, b: &Blatt) -> Option<Tat> {
    let mut tat = None;
    ui.label(bold("Geschoss", 14.));
    let vorher = (b.geschoss, b.hoehe.map_or(String::new(), schreiben));
    let mut jetzt = e.angaben.clone().unwrap_or_else(|| vorher.clone());
    ui.add_enabled_ui(!b.uebernommen(), |ui| geschosswahl(ui, book, "geschoss", &mut jetzt.0));
    feld(ui, "Lichte Höhe", "m", &mut jetzt.1);
    e.angaben = (jetzt != vorher).then_some(jetzt);
    if e.angaben.is_some() {
        ui.horizontal_wrapped(|ui| {
            if ui.add(knopf("Angaben übernehmen", true)).clicked() {
                tat = Some(Tat::Angaben);
            }
            if ui.add(knopf("Verwerfen", false)).clicked() {
                e.angaben = None;
            }
        });
    }
    ui.separator();
    ui.label(bold("Am Modell ausrichten", 14.));
    if b.uebernommen() {
        ui.label(txt("Aus diesem Blatt stehen schon Bauteile im Modell. Die Lage bleibt.").size(13.));
        return tat;
    }
    if b.passpunkte.is_empty() {
        ui.label(txt("Noch nicht ausgerichtet. Die linke obere Hausecke liegt vorläufig im Nullpunkt.").size(13.));
    } else if let Ok(a) = ausgleich(&b.passpunkte) {
        ui.label(txt(format!("Über {} Punkte ausgerichtet, {}.", b.passpunkte.len(), a.text())).size(13.).color(INK));
    }
    let Some((ix, plan)) = bezugsplan(doc, book, b.geschoss) else {
        ui.label(txt("Im Modell gibt es noch keine Wand. Das erste Blatt braucht keine gemeinsamen Punkte.").size(13.));
        return tat;
    };
    if e.setzen != Setzen::Passpunkt {
        if ui.add(knopf("Gemeinsame Punkte setzen …", false)).clicked() {
            e.setzen = Setzen::Passpunkt;
            e.punkte.clear();
        }
        return tat;
    }
    ui.label(txt(format!("Eine Ecke auf dem Blatt anklicken, danach dieselbe Ecke im Modell. Gezeigt ist {}.", book.level_name(ix))).size(13.));
    if let Some(p) = malen::modell(ui, &plan, &e.passpunkte, &mut e.modellblick) {
        e.modellpunkt = [schreiben(p.x), schreiben(p.y)];
    }
    if let [p] = e.punkte[..] {
        ui.label(txt(format!("Blatt X {} · Y {} m", masse::meter(p.x), masse::meter(p.y))).size(13.).color(INK));
    }
    feld(ui, "Modell X", "m", &mut e.modellpunkt[0]);
    feld(ui, "Modell Y", "m", &mut e.modellpunkt[1]);
    if ui.add_enabled(e.punkte.len() == 1, knopf("Punktpaar hinzufügen", false)).clicked() {
        let modell = zahl(&e.modellpunkt[0], "Modell X").and_then(|x| Ok(Pt::new(x, zahl(&e.modellpunkt[1], "Modell Y")?)));
        match modell {
            Ok(modell) => {
                e.passpunkte.push(Passpunkt { blatt: e.punkte[0], modell });
                e.punkte.clear();
                e.modellpunkt = Default::default();
                e.fehler.clear();
            }
            Err(f) => e.fehler = f,
        }
    }
    let rest = ausgleich(&e.passpunkte);
    let mut weg = None;
    for (i, p) in e.passpunkte.iter().enumerate() {
        ui.horizontal_wrapped(|ui| {
            let ab = rest.as_ref().map_or(String::new(), |a| format!(" · Rest {} m", masse::meter(a.rest[i])));
            let m = masse::meter;
            ui.label(txt(format!("{} · {} | {} auf {} | {}{ab}", i + 1, m(p.blatt.x), m(p.blatt.y), m(p.modell.x), m(p.modell.y))).size(13.));
            if ui.button("Entfernen").clicked() {
                weg = Some(i);
            }
        });
    }
    if let Some(i) = weg {
        e.passpunkte.remove(i);
    }
    match &rest {
        Ok(a) => {
            // Mehr als zwei Zentimeter Rest deuten auf ein falsches Punktpaar.
            let farbe = if a.groesster() > 0.02 { WARNUNG } else { INK };
            ui.label(txt(format!("Drehung {} Grad, {}.", schreiben(a.lage.grad), a.text())).size(13.).color(farbe));
        }
        Err(f) if e.passpunkte.len() >= 2 => {
            ui.label(txt(f).size(13.).color(RED));
        }
        Err(_) => {}
    }
    ui.horizontal_wrapped(|ui| {
        if ui.add_enabled(rest.is_ok(), knopf("Blatt ausrichten", true)).clicked() {
            tat = Some(Tat::Ausrichten);
        }
        if ui.add(knopf("Abbrechen", false)).clicked() {
            e.setzen = Setzen::Nichts;
            e.punkte.clear();
            e.passpunkte.clear();
        }
    });
    tat
}

fn schrift(ui: &mut Ui, e: &Editor, b: &Blatt) -> Option<Tat> {
    let mut tat = None;
    ui.label(bold("Maßzahlen und Raumnamen", 14.));
    let Some(l) = &e.lesung else {
        ui.label(txt("Ziffern und Namen lassen sich unter „Teile“ von Hand eintragen. Auf Wunsch liest sie der KI-Agent. Dafür verlässt das Bild dieses Blatts das Gerät, und zwar erst nach deiner Freigabe.").size(13.));
        if e.bild(b).is_none() {
            ui.label(txt("Dafür zuerst das Bild zu diesem Blatt wählen.").size(13.).color(WARNUNG));
        }
        if ui.add_enabled(e.bild(b).is_some(), knopf("Übertragung vorbereiten …", false)).clicked() {
            tat = Some(Tat::LesungVorbereiten);
        }
        return tat;
    };
    if l.unterwegs.is_some() {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label(txt("Der KI-Agent liest das freigegebene Blatt.").size(13.));
        });
        if ui.add(knopf("Auftrag abbrechen", false)).clicked() {
            tat = Some(Tat::LesungBeenden);
        }
        return tat;
    }
    let Some(f) = &l.freigabe else { return tat };
    ui.label(bold("Übertragung prüfen", 16.));
    let (wer, modell, kennung) = f.profile();
    ui.label(txt(format!("{wer} · {modell} ({kennung})")).size(13.).color(INK));
    ui.label(txt("Gesendet werden das gezeigte Blatt als Graustufenbild, der folgende Text und die Fachanweisung.").size(13.));
    ui.label(txt(f.details().1).size(12.));
    ui.collapsing("Fachanweisung", |ui| ui.label(f.details().0));
    if l.anfrage.rest > 0 {
        ui.label(txt(format!("{} weitere Stellen passen nicht in diesen Auftrag und folgen danach.", l.anfrage.rest)).size(13.).color(WARNUNG));
    }
    ui.horizontal_wrapped(|ui| {
        if ui.add(knopf("An den KI-Agenten senden", true)).clicked() {
            tat = Some(Tat::Senden);
        }
        if ui.add(knopf("Nicht senden", false)).clicked() {
            tat = Some(Tat::LesungBeenden);
        }
    });
    tat
}

/// Rahmen um eine Eingabe.
fn karton(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    Frame::new().fill(PAPER).stroke(Stroke::new(1.0_f32, EDGE)).corner_radius(9).inner_margin(10.).show(ui, add);
}
