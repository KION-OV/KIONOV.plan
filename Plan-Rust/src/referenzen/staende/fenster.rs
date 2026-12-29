//! KOD-04 · Bereich „Stände vergleichen“. Links die Befunde, rechts die drei
//! getrennten Abschnitte Geometrie, Typ und Eigenschaften.
//!
//! Gerechnet wird auf einer Kopie im Hintergrund. Weiterzeichnen ist möglich,
//! das Ergebnis gehört dann sichtbar zu einem früheren Planstand.
use super::*;
use crate::app::{bold, txt, Plan, HAUPT, INK, PAPER, RED, SUB, WARNUNG, WHITE};
use eframe::egui::*;
use std::{
    sync::{mpsc, Arc},
    time::{Duration, Instant},
};

/// Auswahl einer Seite. Die Kopie des Projekts entsteht erst beim Start.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Wahl {
    Gespeichert,
    Aktuell,
    Datei(PathBuf),
}
impl Wahl {
    fn titel(&self) -> String {
        match self {
            Self::Gespeichert => "Letzter gespeicherter Stand".into(),
            Self::Aktuell => "Aktueller Planstand".into(),
            Self::Datei(p) => p.file_name().unwrap_or_default().to_string_lossy().into_owned(),
        }
    }
}

struct Lauf {
    rx: mpsc::Receiver<R<Ergebnis>>,
    stop: Arc<AtomicBool>,
}
impl Drop for Lauf {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

pub(crate) struct Editor {
    pub open: bool,
    pub(super) wahl: [Wahl; 2],
    toleranz_mm: f64,
    lauf: Option<Lauf>,
    pub(super) ergebnis: Option<Ergebnis>,
    /// Planstand, zu dem das Ergebnis gehört.
    pub(super) revision: Option<[u64; 2]>,
    pub(super) fehler: String,
    art: Option<Art>,
    fachmodell: Option<Fachmodell>,
    gewaehlt: usize,
}
impl Default for Editor {
    fn default() -> Self {
        Self {
            open: false,
            wahl: [Wahl::Gespeichert, Wahl::Aktuell],
            toleranz_mm: TOLERANZ_MM,
            lauf: None,
            ergebnis: None,
            revision: None,
            fehler: String::new(),
            art: None,
            fachmodell: None,
            gewaehlt: 0,
        }
    }
}
impl Editor {
    fn sichtbar(&self, b: &Befund) -> bool {
        self.art.is_none_or(|a| b.art == a) && self.fachmodell.is_none_or(|f| b.fach == f)
    }
    /// Holt ein fertiges Ergebnis ab.
    fn abholen(&mut self) {
        let Some(l) = &self.lauf else { return };
        let antwort = match l.rx.try_recv() {
            Ok(a) => a,
            Err(mpsc::TryRecvError::Empty) => return,
            Err(mpsc::TryRecvError::Disconnected) => Err("Der Vergleich endete ohne Ergebnis.".into()),
        };
        self.lauf = None;
        match antwort {
            Ok(e) => {
                self.ergebnis = Some(e);
                self.gewaehlt = 0;
            }
            Err(f) => self.fehler = f,
        }
    }
}

enum Tat {
    Waehlen(usize, Wahl),
    Datei(usize),
    Tauschen,
    Vergleichen,
    Abbrechen,
    Zeigen(String),
    Schliessen,
}

fn knopf(text: &str, haupt: bool) -> Button<'static> {
    Button::new(bold(text, 13.).color(if haupt { WHITE } else { INK }))
        .fill(if haupt { HAUPT } else { PAPER })
        .min_size(vec2(0., 36.))
        .corner_radius(9)
}

impl Plan {
    pub(crate) fn staende_oeffnen(&mut self) {
        if self.staende.open {
            return;
        }
        if self.proposal.is_some() || self.job.is_some() || self.group.previewing() {
            self.note("Zuerst die laufende Bearbeitung abschließen.", true);
            return;
        }
        self.staende.open = true;
    }

    fn staende_quelle(&self, w: &Wahl) -> R<Quelle> {
        let titel = w.titel();
        Ok(match w {
            Wahl::Aktuell => Quelle::Projekt {
                titel,
                inhalt: Box::new((self.doc.clone(), self.book.clone())),
            },
            Wahl::Gespeichert => {
                if self.files.project_path().is_none() {
                    return Err("Dieses Projekt ist noch nicht gespeichert. Einen anderen Stand wählen.".into());
                }
                Quelle::Projekt {
                    titel,
                    inhalt: Box::new((self.saved.clone(), self.saved_book.clone())),
                }
            }
            Wahl::Datei(pfad) => Quelle::Datei { titel, pfad: pfad.clone() },
        })
    }

    /// Startet den Vergleich im Hintergrund. Ein früherer Lauf bricht ab.
    pub(super) fn staende_starten(&mut self) -> R<()> {
        let [von, nach] = &self.staende.wahl;
        if von == nach {
            return Err("Zwei verschiedene Stände wählen.".into());
        }
        let quellen = [self.staende_quelle(von)?, self.staende_quelle(nach)?];
        let bezug = self.book.references.clone();
        let revision = self.modellrevision();
        let e = &mut self.staende;
        let toleranz = e.toleranz_mm;
        let stop = Arc::new(AtomicBool::new(false));
        let worker = stop.clone();
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let arbeit = std::panic::AssertUnwindSafe(|| vergleichen(&quellen, &bezug, toleranz, &worker));
            let antwort = std::panic::catch_unwind(arbeit)
                .unwrap_or_else(|_| Err("Der Vergleich ist abgebrochen.".into()));
            let _ = tx.send(antwort);
        });
        e.fehler.clear();
        e.ergebnis = None;
        e.revision = Some(revision);
        e.lauf = Some(Lauf { rx, stop });
        Ok(())
    }

    /// Wartet auf das Ergebnis. Nur für Prüfbilder und Tests.
    pub(crate) fn staende_abwarten(&mut self, geduld: Duration) {
        let ende = Instant::now() + geduld;
        while self.staende.lauf.is_some() && Instant::now() < ende {
            self.staende.abholen();
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn staende_tat(&mut self, tat: Tat) -> R<()> {
        match tat {
            Tat::Waehlen(i, w) => {
                self.staende.wahl[i] = w;
                self.staende.ergebnis = None;
            }
            Tat::Datei(i) => {
                let gewaehlt = rfd::FileDialog::new()
                    .add_filter("Projektstand oder IFC-Modell", &["kplan", "ifc"])
                    .pick_file();
                if let Some(pfad) = gewaehlt {
                    lokal(&pfad)?;
                    self.staende.wahl[i] = Wahl::Datei(pfad);
                    self.staende.ergebnis = None;
                }
            }
            Tat::Tauschen => {
                self.staende.wahl.swap(0, 1);
                self.staende.ergebnis = None;
            }
            Tat::Vergleichen => self.staende_starten()?,
            Tat::Abbrechen => self.staende.lauf = None,
            Tat::Zeigen(guid) => {
                self.zeige_ifc_bauteil(&guid)?;
                self.staende.open = false;
            }
            Tat::Schliessen => self.staende.open = false,
        }
        Ok(())
    }

    /// Einmal je Bild.
    pub(crate) fn staende_ui(&mut self, c: &Context) {
        self.staende.abholen();
        if self.staende.lauf.is_some() {
            c.request_repaint_after(Duration::from_millis(100));
        }
        if !self.staende.open {
            return;
        }
        let id = Id::new("staende");
        let flaeche = vec2(crate::bereich::breite(c, 600.), crate::bereich::hoehe(c, id, 190., 260.));
        let u = Umfeld {
            gespeichert: self.files.project_path().is_some(),
            veraltet: self.staende.wahl.contains(&Wahl::Aktuell)
                && self.staende.revision != Some(self.modellrevision()),
            bekannt: self.book.references.sources.iter().flatten().map(|s| PathBuf::from(&s.path)).collect(),
        };
        let mut e = std::mem::take(&mut self.staende);
        let antwort = crate::bereich::show(c, id, |ui| {
            ui.set_width(flaeche.x);
            inhalt(ui, c, flaeche, &mut e, &u)
        });
        let ende = antwort.should_close();
        self.staende = e;
        if let Some(tat) = antwort.inner {
            self.staende.fehler.clear();
            if let Err(f) = self.staende_tat(tat) {
                self.staende.fehler = f;
            }
        }
        if ende {
            self.staende.open = false;
        }
    }

    /// Verschiebt Wand 1 um 350 mm nach Süden, entfernt Wand 2 und ersetzt
    /// Wand 3 durch eine gleichnamige kürzere. Liefert den Stand davor.
    pub(super) fn staende_beispiel(&mut self) -> (Doc, Book) {
        use crate::kern::{Item, Kind, Pt};
        let wand = |id: u32, y: f64, laenge: f64| Item {
            id,
            kind: Kind::Wall,
            a: Pt::new(0., y),
            b: Pt::new(laenge, y),
            thick: 0.24,
            height: 2.8,
            ..Item::default()
        };
        let doc = Doc { items: (1..=4).map(|i| wand(i, f64::from(i) * 4., 6.)).collect() };
        self.load_project(doc, Book::default(), "Stände");
        self.entry.open = false;
        // Die Kennungen entstehen beim ersten Schritt.
        self.try_commit_all(self.doc.clone(), self.book.clone(), false).expect("Prüffall");
        let vorher = (self.doc.clone(), self.book.clone());
        // Löschen und Neuzeichnen sind zwei Schritte wie von Hand.
        let mut doc = self.doc.clone();
        doc.items.retain(|i| i.id != 2 && i.id != 3);
        for p in [&mut doc.items[0].a, &mut doc.items[0].b] {
            p.y += 0.35;
        }
        self.try_commit_all(doc.clone(), self.book.clone(), false).expect("Prüffall");
        doc.items.push(wand(3, 12., 5.));
        self.try_commit_all(doc, self.book.clone(), false).expect("Prüffall");
        vorher
    }

    /// Prüfbilder mit dem synthetischen Fall.
    pub(crate) fn staende_zeigen(&mut self, ix: usize) {
        let vorher = self.staende_beispiel();
        self.staende_oeffnen();
        let jetzt = (self.doc.clone(), self.book.clone());
        let quellen = [("Vorabzug", vorher), ("Aktueller Planstand", jetzt)]
            .map(|(t, i)| Quelle::Projekt { titel: t.into(), inhalt: Box::new(i) });
        let ergebnis = vergleichen(&quellen, &References::default(), TOLERANZ_MM, &AtomicBool::new(false));
        self.staende.ergebnis = Some(ergebnis.expect("Prüffall"));
        self.staende.revision = Some(self.modellrevision());
        self.staende.art = [None, Some(Art::Ersetzt), Some(Art::Geaendert)][ix.min(2)];
    }
}

struct Umfeld {
    gespeichert: bool,
    /// Der Plan ist seit dem Vergleich weitergezeichnet.
    veraltet: bool,
    /// Dateien, die unter „IFC überlagern“ hinterlegt sind.
    bekannt: Vec<PathBuf>,
}

fn inhalt(ui: &mut Ui, c: &Context, flaeche: Vec2, e: &mut Editor, u: &Umfeld) -> Option<Tat> {
    let mut tat = None;
    ui.horizontal(|ui| {
        ui.label(crate::bereich::titel(c, "Stände vergleichen"));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui.add(knopf("Schließen", false)).clicked() {
                tat = Some(Tat::Schliessen);
            }
        });
    });
    ui.horizontal_wrapped(|ui| {
        tat = auswahl(ui, e, u).or(tat.take());
    });
    if !e.fehler.is_empty() {
        ui.label(txt(&e.fehler).size(13.).color(RED));
    }
    ui.separator();
    let Some(r) = e.ergebnis.take() else {
        if e.lauf.is_none() {
            ui.label(txt("Projektstände (.kplan) und IFC-Modelle lassen sich beliebig kombinieren. Verglichen wird immer der ganze Stand, auch was gerade ausgeblendet ist.").size(14.));
        }
        return tat;
    };
    if u.veraltet {
        ui.horizontal_wrapped(|ui| {
            ui.label(txt("Der Plan hat sich seit diesem Vergleich geändert.").size(13.).color(WARNUNG));
            if ui.button("Neu vergleichen").clicked() {
                tat = Some(Tat::Vergleichen);
            }
        });
    }
    ui.label(bold(r.text(), 14.));
    filter(ui, e, &r);
    if !r.hinweise.is_empty() {
        CollapsingHeader::new(format!("Hinweise ({})", r.hinweise.len())).show(ui, |ui| {
            for h in &r.hinweise {
                ui.label(txt(h));
            }
        });
    }
    let zeilen: Vec<usize> = (0..r.befunde.len()).filter(|i| e.sichtbar(&r.befunde[*i])).collect();
    if !zeilen.contains(&e.gewaehlt) {
        e.gewaehlt = zeilen.first().copied().unwrap_or(0);
    }
    if flaeche.x < 860. {
        spalte(ui, "liste", vec2(flaeche.x, flaeche.y * 0.45), |ui| liste(ui, e, &r, &zeilen));
        ui.separator();
        let befund = zeilen.contains(&e.gewaehlt).then(|| &r.befunde[e.gewaehlt]);
        spalte(ui, "befund", vec2(flaeche.x, flaeche.y * 0.5), |ui| {
            tat = einzelheiten(ui, &r, befund).or(tat.take());
        });
    } else {
        ui.horizontal_top(|ui| {
            spalte(ui, "liste", vec2(flaeche.x * 0.46, flaeche.y), |ui| liste(ui, e, &r, &zeilen));
            ui.separator();
            let befund = zeilen.contains(&e.gewaehlt).then(|| &r.befunde[e.gewaehlt]);
            spalte(ui, "befund", vec2(flaeche.x * 0.5, flaeche.y), |ui| {
                tat = einzelheiten(ui, &r, befund).or(tat.take());
            });
        });
    }
    e.ergebnis = Some(r);
    tat
}

fn auswahl(ui: &mut Ui, e: &mut Editor, u: &Umfeld) -> Option<Tat> {
    let mut tat = None;
    for (i, wort) in ["Von", "Nach"].into_iter().enumerate() {
        ui.label(bold(wort, 13.));
        let liste = ComboBox::from_id_salt(("stand", i)).width(230.).selected_text(e.wahl[i].titel());
        liste.show_ui(ui, |ui| {
            let mut angebot = vec![Wahl::Aktuell];
            if u.gespeichert {
                angebot.insert(0, Wahl::Gespeichert);
            }
            angebot.extend(u.bekannt.iter().cloned().map(Wahl::Datei));
            for w in angebot {
                if ui.selectable_label(e.wahl[i] == w, w.titel()).clicked() {
                    tat = Some(Tat::Waehlen(i, w));
                }
            }
            if ui.selectable_label(false, "Datei wählen …").clicked() {
                tat = Some(Tat::Datei(i));
            }
        });
    }
    if ui.add(knopf("Tauschen", false)).clicked() {
        tat = Some(Tat::Tauschen);
    }
    ui.label("Toleranz");
    ui.add(DragValue::new(&mut e.toleranz_mm).range(0.1..=100.).speed(0.1).suffix(" mm"));
    if e.lauf.is_some() {
        if ui.add(knopf("Abbrechen", false)).clicked() {
            tat = Some(Tat::Abbrechen);
        }
        ui.spinner();
        ui.label(txt("Vergleicht im Hintergrund."));
    } else if ui.add(knopf("Vergleichen", true)).clicked() {
        tat = Some(Tat::Vergleichen);
    }
    tat
}

fn spalte(ui: &mut Ui, name: &str, groesse: Vec2, add: impl FnOnce(&mut Ui)) {
    ui.allocate_ui_with_layout(groesse, Layout::top_down(Align::Min), |ui| {
        ui.set_width(groesse.x);
        ScrollArea::vertical()
            .id_salt(("staende", name))
            .max_height(groesse.y)
            .auto_shrink([false, false])
            .show(ui, add);
    });
}

fn filter(ui: &mut Ui, e: &mut Editor, r: &Ergebnis) {
    ui.horizontal_wrapped(|ui| {
        ui.selectable_value(&mut e.art, None, "Alle");
        for a in Art::ALLE {
            let n = r.zahl(a);
            if n > 0 {
                ui.selectable_value(&mut e.art, Some(a), format!("{} {n}", a.titel()));
            }
        }
        let titel = e.fachmodell.map_or("Alle Fachmodelle", Fachmodell::titel);
        ComboBox::from_id_salt("staende-fach").selected_text(titel).show_ui(ui, |ui| {
            ui.selectable_value(&mut e.fachmodell, None, "Alle Fachmodelle");
            for f in Fachmodell::ALLE {
                ui.selectable_value(&mut e.fachmodell, Some(f), f.titel());
            }
        });
    });
}

fn liste(ui: &mut Ui, e: &mut Editor, r: &Ergebnis, zeilen: &[usize]) {
    if zeilen.is_empty() {
        let text = if r.befunde.is_empty() {
            "Beide Stände stimmen überein."
        } else {
            "Kein Befund in dieser Auswahl."
        };
        ui.label(txt(text).size(14.));
    }
    for &i in zeilen {
        let b = &r.befunde[i];
        let mut ort = b.bauteil.clone();
        if !b.geschoss.is_empty() {
            ort = format!("{ort} · {}", b.geschoss);
        }
        let text = txt(format!("{}\n{} · {ort}", b.name, b.kurz())).size(13.).color(INK);
        if ui.selectable_label(e.gewaehlt == i, text).clicked() {
            e.gewaehlt = i;
        }
    }
}

fn einzelheiten(ui: &mut Ui, r: &Ergebnis, b: Option<&Befund>) -> Option<Tat> {
    let b = b?;
    let mut tat = None;
    ui.label(bold(&b.name, 17.));
    ui.label(txt(format!("{} · {}", b.kurz(), b.fach.titel())).size(13.));
    if b.art != Art::Projektdaten {
        for (titel, zeilen) in [("Geometrie", &b.geometrie), ("Typ", &b.typ), ("Eigenschaften", &b.eigenschaften)] {
            ui.add_space(10.);
            ui.label(bold(titel, 14.));
            if zeilen.is_empty() {
                let text = match b.art {
                    Art::Neu => "Nur im zweiten Stand vorhanden.",
                    Art::Entfallen => "Nur im ersten Stand vorhanden.",
                    _ => "Unverändert",
                };
                ui.label(txt(text).size(13.));
            }
            for z in zeilen {
                ui.label(txt(z).size(14.).color(INK));
            }
        }
    }
    ui.add_space(10.);
    for h in &b.hinweise {
        ui.label(txt(h).size(13.));
    }
    for (guid, stand) in b.guid.iter().zip(&r.titel) {
        if let Some(g) = guid {
            ui.label(txt(format!("GlobalId {g} · {stand}")).color(SUB));
        }
    }
    if let Some(g) = b.guid[1].as_ref().or(b.guid[0].as_ref()) {
        if ui.add(knopf("Im Grundriss zeigen", false)).clicked() {
            tat = Some(Tat::Zeigen(g.clone()));
        }
    }
    tat
}
