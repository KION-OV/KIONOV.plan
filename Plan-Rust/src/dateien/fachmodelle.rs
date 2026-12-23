//! KOD-02 · Schreibrechte und Veröffentlichung in der Anwendung.
//! Speichern sichert den eigenen Arbeitsstand. Erst „Veröffentlichen“ macht
//! ihn für die anderen Fachmodelle sichtbar.
use super::*;
use crate::{
    app::{SUB, WARNUNG},
    detail_ui::button,
    fachmodelle::Fachmodell,
    modellkern::fachstand::{self, Lage, Uebersicht, Zugriff},
};

mod referenz; // KOD-03

#[derive(Default)]
pub(crate) struct Buehne {
    offen: bool,
    zugriff: Option<Zugriff>,
    lage: Option<Res<Option<Uebersicht>>>,
    /// Rückmeldung des letzten Speicherns für die Statusmeldung.
    pub(super) meldung: Option<String>,
    fehler: String,
    /// Bis zu diesem Bearbeitungsschritt sind die Schritte geprüft.
    geprueft: u64,
    /// Zweite Bestätigung für das Verwerfen.
    sicher: bool,
    referenz: referenz::Referenzen,
}
impl Buehne {
    /// Gibt ein Schreibrecht frei. Gespeicherte Arbeitsstände bleiben liegen.
    pub(super) fn loesen(&mut self) {
        self.zugriff = None;
        self.lage = None;
        self.meldung = None;
        self.sicher = false;
        self.referenz = Default::default();
    }
    pub(super) fn unveroeffentlicht(&self) -> bool {
        self.zugriff.as_ref().is_some_and(Zugriff::offen)
    }
}
/// Steht vor dem Einrichten direkt über der Schaltfläche.
const FORMAT_TITEL: &str = "Die Datei wechselt auf Projektformat 3";
const FORMAT_HINWEIS: &str = "Ältere Programmversionen können sie danach nicht mehr öffnen. Der Wechsel lässt sich in dieser Datei nicht rückgängig machen. Über „Speichern unter“ entsteht jederzeit eine Kopie im bisherigen Format 2.";
enum Wunsch {
    Schliessen,
    Neu,
    Einrichten,
    Uebernehmen(Fachmodell),
    Abgleichen(Fachmodell),
    Veroeffentlichen,
    Abgeben,
    Verwerfen,
    Uebergeben(String),
    Referenz(referenz::Wunsch),
}
fn arbeitsplatz() -> String {
    let name = ["COMPUTERNAME", "HOSTNAME"]
        .into_iter()
        .find_map(|k| std::env::var(k).ok())
        .filter(|n| !n.trim().is_empty())
        .unwrap_or_else(|| "Arbeitsplatz".into());
    format!("{} (Fenster {})", name.trim(), std::process::id())
}
fn zeile(l: &Lage) -> (String, bool) {
    let stand = if l.offen {
        format!(
            "Arbeitsstand {}  ·  freigegeben ist Stand {} in Dateirevision {}",
            l.nummer, l.freigabe, l.projektstand
        )
    } else {
        format!(
            "Stand {} freigegeben in Dateirevision {}",
            l.freigabe, l.projektstand
        )
    };
    match (&l.inhaber, l.aktiv) {
        (Some(name), true) => (format!("{stand}\nIn Bearbeitung: {name}"), false),
        (Some(name), false) => (
            format!("{stand}\n{name} wurde nicht ordentlich beendet. Das Schreibrecht ist frei."),
            true,
        ),
        (None, _) => (stand, true),
    }
}
impl Files {
    pub(crate) fn fachmodelle_offen(&self) -> bool {
        self.fach.offen
    }
    /// Kurzangabe für die Statuszeile.
    pub(crate) fn fachmodell_text(&self) -> Option<String> {
        self.fach.zugriff.as_ref().map(|z| {
            format!(
                "{}  ·  {}",
                z.fach().titel(),
                if z.offen() {
                    "unveröffentlicht"
                } else {
                    "freigegeben"
                }
            )
        })
    }
}
impl Plan {
    pub(crate) fn open_fachmodelle(&mut self) {
        if self.proposal.is_some() {
            self.note("Bitte zuerst den offenen Vorschlag abschließen.", false);
            return;
        }
        self.files.fach.offen = true;
        self.files.fach.fehler.clear();
        self.files.fach.sicher = false;
        self.fachmodelle_lesen();
    }
    fn fachmodelle_lesen(&mut self) {
        self.files.fach.lage = self.files.project_path().map(fachstand::uebersicht);
        self.quellen_vergleichen(false);
    }
    /// Hinweis nach dem Öffnen eines Projekts mit getrennten Fachmodellen.
    pub(super) fn fachmodelle_hinweis(&mut self) {
        if self
            .files
            .project_path()
            .is_some_and(fachstand::eingerichtet)
        {
            self.note("Freigegebener Stand geöffnet. Zum Bearbeiten unter Datei → Fachmodelle ein Schreibrecht übernehmen.", false);
        }
    }
    fn projektpfad(&self) -> Res<PathBuf> {
        self.files
            .project_path()
            .map(Path::to_path_buf)
            .ok_or_else(|| "Das Projekt zuerst im Format .kplan speichern.".into())
    }
    fn ohne_offene_arbeit(&self) -> Res<()> {
        if self.needs_decision() {
            return Err(
                "Es gibt ungespeicherte Änderungen oder offene Vorschläge. Bitte zuerst abschließen."
                    .into(),
            );
        }
        Ok(())
    }
    /// `None`, wenn für diese Datei kein Schreibrecht gehalten wird. Dann gilt
    /// der bisherige Speicherweg.
    pub(super) fn fachmodell_speichern(&mut self, path: &Path) -> Option<Res<()>> {
        if self.files.project_path() != Some(path) {
            return None;
        }
        let z = self.files.fach.zugriff.as_mut()?;
        let s = match z.speichern(&self.doc, &self.book) {
            Ok(s) => s,
            Err(e) => return Some(Err(e)),
        };
        let mut text = format!(
            "{} · Stand {} gespeichert. Für andere erst nach der Veröffentlichung sichtbar.",
            z.fach().titel(),
            s.nummer
        );
        if !s.folgen.is_empty() {
            text.push_str(&format!(" Mitgeändert: {}.", s.folgen.join(", ")));
        }
        self.files.fach.meldung = Some(text);
        self.files.session = None;
        self.files.location = None;
        self.saved_project(path);
        Some(Ok(()))
    }
    fn fachansicht_setzen(&mut self, path: &Path, doc: Doc, book: Book) {
        if doc != self.doc || book != self.book {
            let titel = self.title.clone();
            self.load_project(doc, book, &titel);
        }
        self.back.clear();
        self.future.clear();
        self.files.fach.geprueft = self.revision.next() - 1;
        self.files.imported = None;
        self.files.location = None;
        self.files.session = None;
        self.title = name(path);
    }
    fn freigegebenes_zeigen(&mut self, path: &Path) -> Res<()> {
        let (doc, book, revision, session) = modellkern::load_active(path)?;
        self.files.fach.loesen();
        self.fachansicht_setzen(path, doc, book);
        self.files.native = Some((path.into(), revision));
        self.files.session = session;
        Ok(())
    }
    pub(crate) fn fachmodell_uebernehmen(&mut self, fach: Fachmodell, abgleich: bool) -> Res<()> {
        self.ohne_offene_arbeit()?;
        let path = self.projektpfad()?;
        // Das eigene Recht muss frei sein, bevor es neu vergeben werden kann.
        // Beim Wechsel bleibt das bisherige bis zum Erfolg bestehen.
        let dasselbe = self
            .files
            .fach
            .zugriff
            .as_ref()
            .is_some_and(|z| z.fach() == fach);
        if dasselbe {
            self.files.fach.zugriff = None;
        }
        let geladen = if abgleich {
            fachstand::abgleichen(&path, fach, &arbeitsplatz())
        } else {
            fachstand::uebernehmen(&path, fach, &arbeitsplatz())
        };
        let (zugriff, doc, book, info) = match geladen {
            Ok(v) => v,
            Err(e) => {
                if dasselbe {
                    self.freigegebenes_zeigen(&path)?;
                }
                return Err(e);
            }
        };
        self.files.fach.loesen();
        self.fachansicht_setzen(&path, doc, book);
        self.files.native = Some((path, zugriff.projekt().clone()));
        self.files.fach.zugriff = Some(zugriff);
        let mut text = format!("Schreibrecht für {} übernommen.", fach.titel());
        if let Some(name) = &info.vorgaenger {
            text.push_str(&format!(
                " {name} wurde nicht ordentlich beendet. Der zuletzt gespeicherte Stand ist geöffnet."
            ));
        } else if info.fortgesetzt {
            text.push_str(" Der gespeicherte Arbeitsstand ist geöffnet.");
        }
        if !info.konflikte.is_empty() {
            text.push_str(&format!(
                " Inzwischen neu freigegeben: {}. Vor der Veröffentlichung abgleichen.",
                info.konflikte.join(", ")
            ));
        }
        self.note(text, !info.konflikte.is_empty());
        Ok(())
    }
    pub(crate) fn fachmodell_veroeffentlichen(&mut self) -> Res<()> {
        if self.unsaved_tools() {
            return Err("Bitte zuerst die offenen Vorschauen abschließen.".into());
        }
        let path = self.projektpfad()?;
        self.fachmodell_speichern(&path)
            .ok_or("Für dieses Projekt wird kein Schreibrecht gehalten.")??;
        self.files.fach.meldung = None;
        let z = self
            .files
            .fach
            .zugriff
            .as_mut()
            .ok_or("Für dieses Projekt wird kein Schreibrecht gehalten.")?;
        let fach = z.fach();
        let v = z.veroeffentlichen()?;
        self.files.native = Some((path, v.projekt.clone()));
        let mut text = format!(
            "{} · Stand {} veröffentlicht in Dateirevision {}.",
            fach.titel(),
            v.nummer,
            v.projekt.number
        );
        if !v.betroffen.is_empty() {
            let namen: Vec<_> = v.betroffen.iter().map(|f| f.titel()).collect();
            text.push_str(&format!(" Mitgeführt: {}.", namen.join(", ")));
        }
        for w in &v.warnungen {
            text.push_str(&format!(" {w}"));
        }
        if !v.zurueckgestellt.is_empty() {
            // Der veröffentlichte Stand enthält das Protokoll der anderen.
            self.fachmodell_uebernehmen(fach, false)?;
            text.push_str(&format!(
                " Nicht übernommen, weil inzwischen anderswo fortgeführt: {}.",
                v.zurueckgestellt.join(", ")
            ));
        }
        self.note(text, !v.warnungen.is_empty());
        Ok(())
    }
    pub(crate) fn fachmodell_abgeben(&mut self) -> Res<()> {
        self.ohne_offene_arbeit()?;
        let path = self.projektpfad()?;
        self.freigegebenes_zeigen(&path)?;
        self.note(
            "Schreibrecht abgegeben. Zu sehen ist der freigegebene Stand.",
            false,
        );
        Ok(())
    }
    fn fachmodell_verwerfen(&mut self) -> Res<()> {
        if self.proposal.is_some() {
            return Err("Bitte zuerst den offenen Vorschlag abschließen.".into());
        }
        let path = self.projektpfad()?;
        self.files
            .fach
            .zugriff
            .as_mut()
            .ok_or("Für dieses Projekt wird kein Schreibrecht gehalten.")?
            .verwerfen()?;
        self.freigegebenes_zeigen(&path)?;
        self.note(
            "Arbeitsstand verworfen. Zu sehen ist der freigegebene Stand.",
            false,
        );
        Ok(())
    }
    pub(crate) fn fachmodelle_einrichten(&mut self) -> Res<()> {
        self.ohne_offene_arbeit()?;
        let (path, revision) = self
            .files
            .native
            .clone()
            .ok_or("Das Projekt zuerst im Format .kplan speichern.")?;
        fachstand::einrichten(&path, &revision)?;
        self.files.session = None;
        self.note(
            "Getrennte Fachmodelle eingerichtet. Der bisherige Stand ist freigegeben. Die Datei hat jetzt Projektformat 3.",
            false,
        );
        Ok(())
    }
    /// Nimmt einen Schritt zurück, der nur ein fremdes Fachmodell ändert. Die
    /// Prüfung sitzt hinter allen Eingabewegen und gilt auch für den Agenten.
    pub(super) fn fachmodell_waechter(&mut self) {
        let bis = self.revision.next() - 1;
        let von = self.files.fach.geprueft;
        let Some(z) = &self.files.fach.zugriff else {
            return;
        };
        if bis <= von {
            return;
        }
        let eigen = z.fach();
        let fremd = self
            .back
            .last()
            .filter(|s| s.revisions[1] > von)
            .and_then(|s| z.fremder_schritt(&s.felder(), s.row_count() > 0));
        let Some(fremd) = fremd else {
            self.files.fach.geprueft = bis;
            return;
        };
        if self.proposal.is_some() {
            return;
        }
        let schritte = self.back.len();
        self.history(false);
        self.files.fach.geprueft = bis;
        if self.back.len() < schritte {
            self.future.pop();
            self.note(
                format!(
                    "Änderung zurückgenommen. Sie gehört zu {}, dein Schreibrecht gilt für {}.",
                    fremd.titel(),
                    eigen.titel()
                ),
                true,
            );
        }
    }
    pub(super) fn fachmodelle_ui(&mut self, c: &Context) {
        if !self.files.fach.offen || self.close_confirm {
            return;
        }
        self.quellen_abholen(c);
        let mut formular = self.files.fach.referenz.formular.take();
        let mut wunsch = None;
        let breite = (c.screen_rect().width() - 80.).clamp(280., 620.);
        let hoehe = (c.screen_rect().height() - 250.).max(150.);
        let modal = Modal::new(Id::new("fachmodelle"))
            .frame(Frame::window(&c.style()).inner_margin(22))
            .show(c, |ui| {
                ui.set_width(breite);
                ui.horizontal(|ui| {
                    ui.label(bold("Fachmodelle", 20.));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button("Schließen").clicked() {
                            wunsch = Some(Wunsch::Schliessen)
                        }
                        if ui.button("Neu lesen").clicked() {
                            wunsch = Some(Wunsch::Neu)
                        }
                    });
                });
                ui.add_space(6.);
                ScrollArea::vertical().max_height(hoehe).show(ui, |ui| {
                    match &self.files.fach.lage {
                        None => {
                            ui.label("Das Projekt zuerst im Format .kplan speichern.");
                        }
                        Some(Err(e)) => {
                            ui.label(bold(e, 13.).color(RED));
                        }
                        Some(Ok(None)) => einrichten_ui(ui, &mut wunsch),
                        Some(Ok(Some(u))) => self.fachliste_ui(ui, u, &mut formular, &mut wunsch),
                    }
                });
                if !self.files.fach.fehler.is_empty() {
                    ui.add_space(6.);
                    ui.label(bold(&self.files.fach.fehler, 13.).color(RED));
                }
            });
        self.files.fach.referenz.formular = formular;
        if modal.should_close() {
            wunsch = Some(Wunsch::Schliessen)
        }
        if let Some(w) = wunsch {
            self.fachmodelle_ausfuehren(w)
        }
    }
    fn fachmodelle_ausfuehren(&mut self, w: Wunsch) {
        if !matches!(w, Wunsch::Verwerfen) {
            self.files.fach.sicher = false;
        }
        let ergebnis = match w {
            Wunsch::Schliessen => {
                self.files.fach.offen = false;
                return;
            }
            Wunsch::Neu => Ok(()),
            Wunsch::Einrichten => self.fachmodelle_einrichten(),
            Wunsch::Uebernehmen(f) => self.fachmodell_uebernehmen(f, false),
            Wunsch::Abgleichen(f) => self.fachmodell_uebernehmen(f, true),
            Wunsch::Veroeffentlichen => self.fachmodell_veroeffentlichen(),
            Wunsch::Abgeben => self.fachmodell_abgeben(),
            Wunsch::Verwerfen if !self.files.fach.sicher => {
                self.files.fach.sicher = true;
                return;
            }
            Wunsch::Verwerfen => self.fachmodell_verwerfen(),
            Wunsch::Referenz(r) => return self.referenz_ausfuehren(r),
            Wunsch::Uebergeben(feld) => self
                .projektpfad()
                .and_then(|p| fachstand::uebergeben(&p, &feld))
                .map(|f| self.note(format!("Fachdaten an {} übergeben.", f.titel()), false)),
        };
        self.files.fach.fehler = ergebnis.err().unwrap_or_default();
        self.fachmodelle_lesen();
    }
    fn fachliste_ui(
        &self,
        ui: &mut Ui,
        u: &Uebersicht,
        formular: &mut Option<referenz::Formular>,
        wunsch: &mut Option<Wunsch>,
    ) {
        let z = self.files.fach.zugriff.as_ref();
        ui.label(txt(format!(
            "Andere sehen Dateirevision {} mit allen freigegebenen Ständen.",
            u.projekt.number
        )));
        if z.is_some_and(|z| z.projekt() != &u.projekt) {
            ui.label(txt("Ein anderes Fachmodell wurde inzwischen veröffentlicht. Nach erneuter Übernahme ist der neue Stand zu sehen.").color(WARNUNG));
        }
        for l in &u.faecher {
            let eigen = z.is_some_and(|z| z.fach() == l.fach);
            let (text, frei) = zeile(l);
            ui.separator();
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.set_width((ui.available_width() - 190.).max(90.));
                    ui.label(bold(l.fach.titel(), 15.));
                    ui.label(txt(text).color(if l.offen { WARNUNG } else { SUB }));
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if eigen {
                        ui.label(bold("Dein Schreibrecht", 13.).color(TEAL));
                    } else {
                        ui.add_enabled_ui(frei, |ui| {
                            if button(ui, 170., "Schreibrecht holen", false).clicked() {
                                *wunsch = Some(Wunsch::Uebernehmen(l.fach))
                            }
                        });
                    }
                });
            });
            self.referenz_ui(ui, u, l, eigen, formular, wunsch);
        }
        ui.separator();
        if let Some(z) = z {
            ui.horizontal_wrapped(|ui| {
                ui.add_enabled_ui(z.offen() || self.dirty(), |ui| {
                    if button(ui, 150., "Veröffentlichen", true).clicked() {
                        *wunsch = Some(Wunsch::Veroeffentlichen)
                    }
                });
                if button(ui, 170., "Schreibrecht abgeben", false).clicked() {
                    *wunsch = Some(Wunsch::Abgeben)
                }
                if ui
                    .button("Neu laden und abgleichen")
                    .on_hover_text("Holt neu freigegebene Stände. Bei Widersprüchen gilt der freigegebene Stand des anderen Fachmodells.")
                    .clicked()
                {
                    *wunsch = Some(Wunsch::Abgleichen(z.fach()))
                }
                let sicher = self.files.fach.sicher;
                if z.offen()
                    && ui
                        .button(
                            RichText::new(if sicher {
                                "Endgültig verwerfen"
                            } else {
                                "Arbeitsstand verwerfen"
                            })
                            .color(RED),
                        )
                        .clicked()
                {
                    *wunsch = Some(Wunsch::Verwerfen)
                }
            });
        } else if !u.altbestand.is_empty() {
            ui.label(txt(
                "Diese vorhandenen Fachdaten liegen noch bei der Architektur.",
            ));
            for feld in &u.altbestand {
                let ziel = crate::fachmodelle::fuer_feld(feld);
                if ui
                    .button(format!(
                        "{} an {} übergeben",
                        fachstand::feldtitel(feld),
                        ziel.titel()
                    ))
                    .clicked()
                {
                    *wunsch = Some(Wunsch::Uebergeben(feld.clone()))
                }
            }
        }
    }
}
fn einrichten_ui(ui: &mut Ui, wunsch: &mut Option<Wunsch>) {
    ui.label("Architektur, Tragwerk, Elektro und Gebäudetechnik erhalten je einen eigenen Stand und ein eigenes Schreibrecht. Andere sehen Änderungen erst nach der Veröffentlichung.");
    ui.add_space(4.);
    ui.label("Der bisherige Inhalt gehört zunächst zur Architektur und gilt als freigegeben.");
    ui.add_space(4.);
    ui.label(bold(FORMAT_TITEL, 14.).color(WARNUNG));
    ui.label(txt(FORMAT_HINWEIS).color(WARNUNG));
    ui.add_space(10.);
    if button(ui, 220., "Fachmodelle einrichten", true).clicked() {
        *wunsch = Some(Wunsch::Einrichten)
    }
}
#[cfg(test)]
mod tests;
