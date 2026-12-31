//! Standalone workbook comparison, never a project input or a certification.
use bp::{
    klimahaus::static137::{
        self as kh,
        exchange::imported::{self, Report, Status},
    },
    model::Lang,
};
use eframe::egui::{self, Ui};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
    thread::JoinHandle,
};
type R<T> = Result<T, String>;
type Auswahl = [Option<PathBuf>; 3];

#[cfg(test)]
mod tests;

#[derive(Default)]
pub(super) struct Vergleich {
    dateien: Auswahl,
    lauf: Option<JoinHandle<R<(Box<Report>, Option<PathBuf>)>>>,
    bericht: Option<Box<Report>>,
    meldung: String,
    filter: String,
    alle: bool,
    seite: usize,
}
fn lokal(l: Lang, file: &Path, ext: &str) -> R<String> {
    let s = file.to_string_lossy();
    if !file.is_absolute()
        || s.starts_with(r"\\")
        || s.starts_with("//")
        || s.contains("://")
        || file.is_symlink()
        || !file
            .extension()
            .is_some_and(|x| x.eq_ignore_ascii_case(ext))
        || !file.is_file()
    {
        return Err(fachtext!(
            l,
            "Lokale Datei mit Endung .{ext} wählen.",
            "Selezionare un file locale con estensione .{ext}."
        ));
    }
    let bytes = bp::store::read(file, 64).map_err(|e| e.to_string())?;
    Ok(bp::store::hash(&bytes))
}
fn pruefen(
    t: &kh::Template,
    vorlage: &Path,
    quellen: &Auswahl,
    l: Lang,
    ziel: Option<PathBuf>,
) -> R<(Box<Report>, Option<PathBuf>)> {
    let [original, Some(export), Some(rueck)] = quellen else {
        return Err(l
            .t(
                "XLSX und Rückimport fehlen.",
                "Selezionare XLSX e file reimportato.",
            )
            .into());
    };
    let kontrollieren = || -> R<(Option<String>, String, String)> {
        if super::fenster::vorlage_mit_sprache(l, Some(vorlage))?.1 != t.sha256 {
            return Err(l.t("Vorlage geändert.", "Modello modificato.").into());
        }
        let a = original
            .as_deref()
            .map(|p| lokal(l, p, "xlsm"))
            .transpose()?;
        let b = lokal(l, export, "xlsx")?;
        let c = lokal(l, rueck, "xlsm")?;
        if a.as_ref() == Some(&t.sha256) || c == t.sha256 {
            return Err(l
                .t(
                    "Vorlage, Ausgangsdatei und Rückimport müssen verschieden sein.",
                    "Modello, originale e file reimportato devono essere differenti.",
                )
                .into());
        }
        Ok((a, b, c))
    };
    let vorher = kontrollieren()?;
    let r = Box::new(
        imported::compare_with(t, original.as_deref(), export, rueck)
            .map_err(|e| format!("{e:#}"))?,
    );
    if vorher.0.as_ref() != r.roundtrip.as_ref().map(|a| &a.original_sha256)
        || vorher.1 != r.export_sha256
        || vorher.2 != r.import_sha256
        || t.sha256 != r.template_sha256
        || kontrollieren()? != vorher
    {
        return Err(l
            .t(
                "Dateien während der Prüfung geändert.",
                "File modificati durante il controllo.",
            )
            .into());
    }
    if let Some(dir) = &ziel {
        r.write_localized(dir, l).map_err(|e| format!("{e:#}"))?;
    }
    Ok((r, ziel))
}
impl Vergleich {
    pub fn zeigen(&mut self, ui: &mut Ui, l: Lang, t: Arc<kh::Template>, vorlage: &Path) {
        if self.lauf.as_ref().is_some_and(|j| j.is_finished()) {
            self.bericht = None;
            self.seite = 0;
            match self.lauf.take().unwrap().join() {
                Ok(Ok((b, dir))) if b.template_sha256 == t.sha256 => {
                    self.bericht = Some(b);
                    self.meldung = dir.map(|p| p.display().to_string()).unwrap_or_default();
                }
                Ok(Err(e)) => self.meldung = e,
                _ => {
                    self.meldung = l
                        .t("Dateiprüfung wiederholen.", "Ripetere la verifica.")
                        .into()
                }
            }
        }
        if self
            .bericht
            .as_ref()
            .is_some_and(|b| b.template_sha256 != t.sha256)
        {
            self.bericht = None;
        }
        ui.label(l.t("Eigenständiger Dateivergleich. Keine Übernahme ins Modell. Ohne Ausgangsdatei nur Zellvergleich.","Confronto separato dei file senza importazione nel progetto. Confronto delle sole celle senza originale."));
        let busy = self.lauf.is_some();
        let mut start = None;
        ui.add_enabled_ui(!busy, |ui| {
            for (i, titel) in [
                l.t("Ausgangsdatei (optional)", "Originale (opzionale)"),
                l.t("Export", "Esportazione"),
                l.t("Rückimport", "Reimportazione"),
            ]
            .iter()
            .enumerate()
            {
                let ext = if i == 1 { "xlsx" } else { "xlsm" };
                ui.push_id(i, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        if ui.button(format!("{titel} · {ext} …")).clicked() {
                            if let Some(file) =
                                rfd::FileDialog::new().add_filter(ext, &[ext]).pick_file()
                            {
                                self.dateien[i] = Some(file);
                                self.bericht = None;
                                self.meldung.clear();
                            }
                        }
                        if let Some(p) = &self.dateien[i] {
                            ui.label(p.file_name().unwrap_or_default().to_string_lossy().as_ref())
                                .on_hover_text(p.display().to_string());
                            if ui.small_button("×").clicked() {
                                self.dateien[i] = None;
                                self.bericht = None;
                                self.meldung.clear();
                            }
                        }
                    })
                });
            }
            ui.horizontal_wrapped(|ui| {
                if ui.button(l.t("Nur prüfen", "Verifica")).clicked() {
                    start = Some(None)
                }
                if ui
                    .button(l.t(
                        "Neu prüfen und Bericht speichern …",
                        "Verifica e salva rapporto …",
                    ))
                    .clicked()
                {
                    if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                        start = Some(Some(
                            dir.join(format!("Rückimport-{}", bp::store::unique())),
                        ))
                    }
                }
            });
        });
        if let Some(out) = start {
            self.meldung.clear();
            self.bericht = None;
            let file = self.dateien.clone();
            let pfad = vorlage.to_owned();
            let c = ui.ctx().clone();
            match std::thread::Builder::new()
                .stack_size(16 * 1024 * 1024)
                .spawn(move || {
                    let ergebnis = pruefen(&t, &pfad, &file, l, out);
                    c.request_repaint();
                    ergebnis
                }) {
                Ok(job) => self.lauf = Some(job),
                Err(e) => self.meldung = e.to_string(),
            }
        }
        if self.lauf.is_some() {
            ui.spinner();
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(450));
            return;
        }
        if !self.meldung.is_empty() {
            ui.colored_label(
                if self.bericht.is_none() {
                    crate::app::RED
                } else {
                    ui.visuals().text_color()
                },
                &self.meldung,
            );
        }
        let Some(r) = &self.bericht else { return };
        ui.strong(l.t(
            "Archivierter Prüfstand · keine Freigabe",
            "Verifica archiviata · nessuna approvazione",
        ));
        ui.label(format!(
            "{} · {} · {} {} · {} {} · {} {}",
            r.project,
            r.version,
            r.equal,
            l.t("gleich", "uguali"),
            r.differences,
            l.t("abweichend", "diversi"),
            r.unresolved(),
            l.t("offen", "aperti")
        ));
        ui.small(format!(
            "SHA-256 · XLSX {:.12} · XLSM {:.12}",
            r.export_sha256, r.import_sha256
        ));
        if let Some(a) = &r.roundtrip {
            ui.label(format!(
                "{} · {} {} · {} {} · {} {}",
                l.t("Ergebnisse", "Risultati"),
                a.different,
                l.t("abweichend", "diversi"),
                a.errors,
                l.t("Fehler", "errori"),
                a.empty,
                l.t("leer", "vuoti")
            ));
        }
        ui.horizontal_wrapped(|ui| {
            if ui
                .checkbox(&mut self.alle, l.t("Alle Zellen", "Tutte le celle"))
                .changed()
                || ui.text_edit_singleline(&mut self.filter).changed()
            {
                self.seite = 0;
            }
        });
        let filter = self.filter.to_lowercase();
        let rows = r
            .rows
            .iter()
            .filter(|q| {
                (self.alle || q.status != Status::Equal)
                    && (filter.is_empty()
                        || q.xlsm.to_lowercase().contains(&filter)
                        || q.xlsx
                            .as_ref()
                            .is_some_and(|a| a.to_lowercase().contains(&filter)))
            })
            .collect::<Vec<_>>();
        let pages = rows.len().div_ceil(40).max(1);
        self.seite = self.seite.min(pages - 1);
        ui.horizontal(|ui| {
            if ui.small_button("◀").clicked() {
                self.seite = self.seite.saturating_sub(1)
            }
            ui.label(format!("{} / {}", self.seite + 1, pages));
            if ui.small_button("▶").clicked() {
                self.seite = (self.seite + 1).min(pages - 1)
            }
        });
        let wert = |x: &Option<kh::Input>| match x {
            Some(kh::Input::Number(n)) => l.num(*n, 6),
            Some(v) => v.display(),
            None => "—".to_string(),
        };
        egui::ScrollArea::both()
            .id_salt("kh-return")
            .max_height(310.)
            .show(ui, |ui| {
                egui::Grid::new("return-cells")
                    .striped(true)
                    .show(ui, |ui| {
                        for t in ["XLSX", "XLSM", "Export", "Import", l.t("Befund", "Esito")] {
                            ui.strong(t);
                        }
                        ui.end_row();
                        for q in rows.iter().skip(40 * self.seite).take(40) {
                            ui.label(q.xlsx.as_deref().unwrap_or("—"));
                            ui.label(&q.xlsm);
                            ui.label(wert(&q.sent));
                            ui.label(wert(&q.received));
                            ui.label(q.error.clone().unwrap_or_else(|| q.finding(l)));
                            ui.end_row();
                        }
                    });
            });
    }
}

pub(super) fn probe(t: &kh::Template, vorlage: &Path) -> R<()> {
    let dir = bp::store::local().join(format!("Dateiprobe-{}", bp::store::unique()));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let x = dir.join("leer.xlsx");
    let r = dir.join("leer.xlsm");
    for f in [&x, &r] {
        std::fs::write(f, b"synthetisch").map_err(|e| e.to_string())?;
    }
    let ziel = dir.join("Test");
    let quelle = [None, Some(x.clone()), Some(r.clone())];
    if lokal(Lang::De, &x, "xlsm").is_ok()
        || pruefen(t, vorlage, &quelle, Lang::De, Some(ziel.clone())).is_ok()
        || ziel.exists()
    {
        return Err("Ungültige Rückgabe angenommen".into());
    }
    println!("Ungültiger XLSX-Rückimport verworfen · kein Bericht");
    Ok(())
}
