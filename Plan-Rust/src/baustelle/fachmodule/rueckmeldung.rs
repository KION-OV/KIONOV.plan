//! Rückkanal zum Aufmaß. Der persönliche Auftrag wird nicht neu aktiviert.
//! Die Ausgabe enthält keine alte Geometrie, Projektpfade oder Messmedien.
use super::{api, err, paket, Book, Connection, Res, ScrollArea, Source, Ui, Value};
use crate::baustelle::scanimport::{
    beleg::{vergleichen, Objekt, Status},
    Import,
};
use crate::kern::Doc;
use rusqlite::Transaction;
use serde::Serialize;
use std::io::Write;
use std::path::Path;

#[cfg(test)]
pub(super) mod pruefung;

pub(super) fn ablegen(tx: &Transaction<'_>, op: &str, schritt: &Import) -> Res<()> {
    tx.execute(
        "INSERT INTO imports(op,receipt) VALUES(?1,?2)",
        [op, &schritt.receipt],
    )
    .map_err(err)?;
    tx.execute(
        "INSERT INTO survey_links(op,links) VALUES(?1,?2)",
        [op, &schritt.links],
    )
    .map_err(err)?;
    Ok(())
}

#[derive(Serialize, PartialEq, Debug)]
#[serde(rename_all = "camelCase")]
pub(super) struct Beleg {
    schema_version: &'static str,
    source: &'static str,
    app_id: &'static str,
    pub project_id: String,
    model_id: String,
    revision_id: String,
    snapshot_hash: String,
    pub operation_id: String,
    candidate_hash: String,
    current_revision_id: String,
    current_snapshot_hash: String,
    objects: Vec<Objekt>,
}

pub(super) fn lesen(db: &Connection, op: &str, s: &Source, d: &Doc, b: &Book) -> Res<Beleg> {
    if op.is_empty() || b.meta.uid != s.project {
        return Err("Diese Rückmeldung gehört zu einem anderen Projekt.".into());
    }
    // Ein einziger Lesevorgang bindet Entwurf, Zuordnung und Rücknahme an
    // denselben Auftrag. Auch ein später geschlossener Auftrag bleibt lesbar.
    let (model, revision, digest, text, beleg, links, zurueck): (
        String,
        String,
        String,
        String,
        String,
        String,
        bool,
    ) = db
        .query_row(
            "SELECT model,revision,digest,result,receipt,links,restored
            FROM grants JOIN imports USING(op) JOIN survey_links USING(op)
            WHERE app='survey' AND op=?1 AND project=?2",
            [op, &s.project],
            |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                    r.get(6)?,
                ))
            },
        )
        .map_err(|_| "Kein zugeordneter SURVEY-Import für diesen Auftrag.")?;
    let wert: Value = serde_json::from_str(&text).map_err(err)?;
    let anfrage = &wert["request"];
    let basis = api::snapshot(&s.project, &model, &revision, &digest);
    if anfrage["schemaVersion"] != "kionov.plan-handoff/1"
        || anfrage["appId"] != "survey"
        || anfrage["source"] != "KIONOV.plan"
        || anfrage["operationId"] != op
        || anfrage["projectId"] != s.project
        || anfrage["modelId"] != model
        || anfrage["revisionId"] != revision
        || anfrage["snapshotHash"] != basis
        || wert["result"]["type"] != "survey.candidates"
        || wert["result"]["baseRevision"] != revision
        || wert["result"]["undoRef"] != op
        || wert["result"]["payload"]["project"] != s.project
    {
        return Err("Die Auftragsdaten passen nicht zum gespeicherten Import.".into());
    }
    let aktuell = api::snapshot(&s.project, &model, &s.revision, &s.digest);
    if aktuell == basis {
        return Err("Seit dem Auftrag ist noch kein übernommener Stand gespeichert. Bitte die Zeichnung prüfen.".into());
    }
    let (hash, objects) = vergleichen(d, b, &wert, &beleg, &links, zurueck)?;
    Ok(Beleg {
        schema_version: "kionov.survey-receipt/1",
        source: "KIONOV.plan",
        app_id: "survey",
        project_id: s.project.clone(),
        model_id: model,
        revision_id: revision,
        snapshot_hash: basis,
        operation_id: op.to_owned(),
        candidate_hash: hash,
        current_revision_id: s.revision.clone(),
        current_snapshot_hash: aktuell,
        objects,
    })
}

impl Beleg {
    pub fn anzeigen(&self, ui: &mut Ui) {
        ui.strong("Rückmeldung an SURVEY");
        ui.label(format!(
            "{} · Auftrag {} · geprüft an {}",
            self.model_id, self.revision_id, self.current_revision_id
        ));
        ui.small(&self.operation_id);
        let anzahl = |s: Status| self.objects.iter().filter(|o| o.state == s).count();
        ui.label(format!(
            "{} übernommen · {} geändert · {} fehlen · {} zurückgenommen",
            anzahl(Status::Applied),
            anzahl(Status::Changed),
            anzahl(Status::Missing),
            anzahl(Status::Undone)
        ));
        ui.small("Nur die gemessenen Bauteile. Die Datei enthält weder Aufnahmen noch Geometrie.");
        ScrollArea::both()
            .id_salt(("survey-rueckmeldung", &self.operation_id))
            .max_height(190.)
            .show_rows(ui, 22., self.objects.len(), |ui, range| {
                for o in &self.objects[range] {
                    ui.horizontal(|ui| {
                        ui.set_height(22.);
                        let farbe = match o.state {
                            Status::Missing | Status::Changed => crate::app::RED,
                            _ => ui.visuals().text_color(),
                        };
                        ui.colored_label(farbe, o.state.titel());
                        ui.monospace(format!("{}  →  {}", o.id, o.token));
                    });
                }
            });
    }

    pub fn speichern(&self, dir: &Path) -> Res<String> {
        paket::local(dir)?;
        if !dir.symlink_metadata().map_err(err)?.file_type().is_dir() {
            return Err("Bitte einen lokalen Ordner auswählen.".into());
        }
        let path = dir.join("survey.receipt.json");
        let bytes = serde_json::to_vec_pretty(self).map_err(err)?;
        const LIMIT: usize = 32 * 1024 * 1024;
        if bytes.len() > LIMIT {
            return Err("Die Rückmeldung überschreitet 32 MiB.".into());
        }
        let mut f = std::fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&path)
            .map_err(|e| match e.kind() {
                std::io::ErrorKind::AlreadyExists => {
                    "Hier liegt schon eine Rückmeldung. Bitte einen anderen Ordner wählen.".into()
                }
                _ => e.to_string(),
            })?;
        f.write_all(&bytes)
            .and_then(|_| f.sync_all())
            .map_err(err)?;
        drop(f);
        if paket::limited(&path, LIMIT)? != bytes {
            return Err("Die geschriebene Rückmeldung weicht vom geprüften Stand ab.".into());
        }
        Ok(format!(
            "{} Messobjekte gespeichert und erneut gelesen. In SURVEY die Datei {} öffnen.",
            self.objects.len(),
            path.display()
        ))
    }
}
