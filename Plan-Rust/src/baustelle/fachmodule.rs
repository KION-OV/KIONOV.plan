//! BAU-01. Lokale Aufträge beziehen sich auf den tatsächlich gespeicherten Stand.
//! Das Journal bewahrt Vorschläge getrennt von den freigegebenen CAD-Objekten.
use super::{paket, planauftrag as api, Book, Plan};
use eframe::egui::{ComboBox, ScrollArea, TextEdit, Ui};
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use serde_json::Value;
use std::fmt::Display;
mod rueckmeldung;
#[cfg(test)]
pub(super) use rueckmeldung::pruefung::pruefablauf;

type Res<T> = Result<T, String>;
fn err(e: impl Display) -> String {
    e.to_string()
}

fn open() -> Res<Connection> {
    let path = api::register()?;
    let dir = path.parent().ok_or("Ungültiger Registerpfad.")?;
    std::fs::create_dir_all(dir).map_err(err)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700)).map_err(err)?;
    }
    let db = Connection::open(path).map_err(err)?;
    tabellen(&db)?;
    Ok(db)
}

fn tabellen(db: &Connection) -> Res<()> {
    db.execute_batch("PRAGMA trusted_schema=OFF;
        CREATE TABLE IF NOT EXISTS grants (
            op TEXT PRIMARY KEY, app TEXT NOT NULL, project TEXT NOT NULL,
            model TEXT NOT NULL, revision TEXT NOT NULL, digest TEXT NOT NULL,
            focus TEXT NOT NULL, state TEXT NOT NULL CHECK(state IN ('active','revoked','withdrawn')),
            created TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
            result TEXT, received TEXT, closed TEXT
        ) STRICT;
        CREATE UNIQUE INDEX IF NOT EXISTS one_active ON grants(project,app) WHERE state='active';
        CREATE INDEX IF NOT EXISTS history ON grants(project,app,created);
        CREATE TABLE IF NOT EXISTS imports(op TEXT PRIMARY KEY, receipt TEXT NOT NULL) STRICT;
        CREATE TABLE IF NOT EXISTS survey_links(
            op TEXT PRIMARY KEY REFERENCES imports(op), links TEXT NOT NULL,
            restored INTEGER NOT NULL DEFAULT 0 CHECK(restored IN (0,1))
        ) STRICT;
        ").map_err(err)?;
    Ok(())
}

#[derive(Default)]
pub(super) struct Panel {
    pub(super) app: usize,
    model: String,
    focus: String,
    current_storey: bool,
    rows: Vec<Entry>,
    preview: Option<Value>,
    beleg: Option<rueckmeldung::Beleg>,
    lines: Vec<String>,
    confirm: Option<String>,
    pub(super) tragangaben: crate::tragangaben::Liste, // STR-01
}

struct Entry {
    id: String,
    model: String,
    revision: String,
    state: String,
    created: String,
    received: bool,
    imported: bool,
    zugeordnet: bool,
}

pub(super) enum Command {
    Import,
    Undo(String),
    Beleg(String),
    Speichern,
    Refresh,
    Grant,
    Read,
    Store,
    Show(String),
    Revoke(String),
    /// STR-01 · Behandelt der Dialog selbst.
    Tragangabe(crate::tragangaben::Wunsch),
}

struct Source {
    project: String,
    revision: String,
    digest: String,
}

impl Source {
    fn current(p: &Plan) -> Res<Self> {
        Self::gespeichert(p).map(|(s, _, _)| s)
    }
    fn gespeichert(p: &Plan) -> Res<(Self, crate::kern::Doc, Book)> {
        if p.dirty() {
            return Err("Bitte zuerst alle Änderungen in PLAN speichern.".into());
        }
        let path = p
            .files
            .project_path()
            .ok_or("Projekt zuerst im Format .kplan speichern.")?;
        let (d, b, revision) = crate::modellkern::load(path)?;
        if p.files.revision() != Some(&revision) || b.meta.uid != p.book.meta.uid {
            return Err("Der gespeicherte Stand hat sich geändert. Bitte neu öffnen.".into());
        }
        Ok((
            Self {
                project: b.meta.uid.clone(),
                revision: format!("{} · Stand {}", b.meta.revision, revision.number),
                digest: revision.digest,
            },
            d,
            b,
        ))
    }
    fn check(&self, app: &str, value: &Value) -> Res<String> {
        let request = api::auftrag(app, &self.project, &self.revision, &self.digest)?;
        let expected = api::rueckgabe(&request, &self.digest, value["result"]["payload"].clone())?;
        if expected != *value {
            return Err("Rückgabe passt nicht zum aktiven Auftrag, Modul oder Modellstand.".into());
        }
        request["operationId"]
            .as_str()
            .map(str::to_owned)
            .ok_or("Auftragskennung fehlt.".into())
    }
}

fn grant(
    db: &mut Connection,
    source: &Source,
    app: &str,
    model: &str,
    focus: &[String],
) -> Res<()> {
    if model.trim().is_empty() || model.len() > 160 || model.chars().any(char::is_control) {
        return Err("Eine stabile Modellkennung mit bis zu 160 Bytes eingeben.".into());
    }
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(err)?;
    let busy: bool = tx
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM grants WHERE app=?1 AND project=?2 AND state='active')",
            [app, &source.project],
            |r| r.get(0),
        )
        .map_err(err)?;
    if busy {
        return Err(
            "Es gibt noch einen aktiven Auftrag. Zuerst prüfen und bei Bedarf zurückziehen.".into(),
        );
    }
    tx.execute(
        "INSERT INTO grants(op,app,project,model,revision,digest,focus,state)
        VALUES('plan-'||lower(hex(randomblob(16))),?1,?2,?3,?4,?5,?6,'active')",
        params![
            app,
            source.project,
            model,
            source.revision,
            source.digest,
            serde_json::to_string(focus).map_err(err)?
        ],
    )
    .map_err(err)?;
    tx.commit().map_err(err)
}

fn store_result(db: &mut Connection, source: &Source, app: &str, value: &Value) -> Res<String> {
    let op = source.check(app, value)?;
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(err)?;
    let old: Option<String> = tx
        .query_row(
            "SELECT result FROM grants WHERE op=?1 AND state='active'",
            [&op],
            |r| r.get(0),
        )
        .map_err(|_| "Auftrag inzwischen zurückgezogen.")?;
    if let Some(old) = old {
        return if serde_json::from_str::<Value>(&old).map_err(err)? == *value {
            Ok("Dieser Entwurf liegt bereits im Journal.".into())
        } else {
            Err(
                "Abweichender Entwurf für dieselbe Kennung. Bitte einen neuen Auftrag erteilen."
                    .into(),
            )
        };
    }
    tx.execute(
        "UPDATE grants SET result=?1,received=CURRENT_TIMESTAMP WHERE op=?2 AND state='active'",
        params![value.to_string(), op],
    )
    .map_err(err)?;
    tx.commit().map_err(err)?;
    Ok("Entwurf im persönlichen Journal abgelegt. Das CAD-Modell bleibt unverändert.".into())
}

impl Panel {
    fn refresh(&mut self, db: &Connection, project: &str) -> Res<()> {
        let app = api::APPS[self.app].0;
        let mut stmt = db
            .prepare(
                "SELECT op,model,revision,state,created,result IS NOT NULL,
                EXISTS(SELECT 1 FROM imports WHERE imports.op=grants.op),
                EXISTS(SELECT 1 FROM survey_links WHERE survey_links.op=grants.op) FROM grants
            WHERE project=?1 AND app=?2 ORDER BY rowid DESC LIMIT 100",
            )
            .map_err(err)?;
        self.rows = stmt
            .query_map([project, app], |r| {
                Ok(Entry {
                    id: r.get(0)?,
                    model: r.get(1)?,
                    revision: r.get(2)?,
                    state: r.get(3)?,
                    created: r.get(4)?,
                    received: r.get(5)?,
                    imported: r.get(6)?,
                    zugeordnet: r.get(7)?,
                })
            })
            .map_err(err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(err)?;
        if self.model.is_empty() {
            self.model = db
                .query_row(
                    "SELECT model FROM grants WHERE project=?1 ORDER BY rowid DESC LIMIT 1",
                    [project],
                    |r| r.get(0),
                )
                .optional()
                .map_err(err)?
                .unwrap_or_default();
        }
        Ok(())
    }

    pub(super) fn process(&mut self, cmd: Command, p: &mut Plan) -> Res<String> {
        let mut db = open()?;
        let project_id = p.book.meta.uid.clone();
        let project = &project_id;
        let (app, scope, _, _) = api::APPS[self.app];
        if !matches!(&cmd, Command::Speichern) {
            self.beleg = None;
        }
        let msg = match cmd {
            Command::Import => {
                if app != "survey" {
                    return Err("Nur für SURVEY verfügbar.".into());
                }
                let value = self.preview.as_ref().ok_or("Bitte Fachentwurf einlesen.")?;
                let source = Source::current(p)?;
                let op = source.check(app, value)?;
                store_result(&mut db, &source, app, value)?;
                let tx = db
                    .transaction_with_behavior(TransactionBehavior::Immediate)
                    .map_err(err)?;
                let ok:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM grants WHERE op=?1 AND state='active' AND NOT EXISTS(SELECT 1 FROM imports WHERE op=?1))",
                    [&op],|r|r.get(0)).map_err(err)?;
                if !ok {
                    return Err("Auftrag zurückgezogen oder bereits übernommen.".into());
                }
                let schritt = super::scanimport::prepare(p, value)?;
                rueckmeldung::ablegen(&tx, &op, &schritt)?;
                tx.commit().map_err(err)?;
                p.install_ready(schritt.doc, schritt.book, false);
                self.preview = None;
                "Wände und Öffnungen übernommen. Zeichnung prüfen und speichern.".into()
            }
            Command::Undo(op) => {
                if app != "survey" {
                    return Err("Bitte SURVEY auswählen.".into());
                }
                let _source = Source::current(p)?;
                let tx = db
                    .transaction_with_behavior(TransactionBehavior::Immediate)
                    .map_err(err)?;
                let receipt:String=tx.query_row("SELECT receipt FROM imports JOIN grants USING(op) WHERE op=?1 AND project=?2 AND app='survey'",
                    [&op,project],|r|r.get(0)).map_err(|_|"Kein gespeicherter Import für diesen Auftrag.")?;
                let (d, b) = super::scanimport::restore(p, &receipt)?;
                // Ältere Importe haben nur einen internen Rücknahmebeleg.
                tx.execute("UPDATE survey_links SET restored=1 WHERE op=?1", [&op])
                    .map_err(err)?;
                tx.commit().map_err(err)?;
                p.install_ready(d, b, false);
                self.preview = None;
                "Import zurückgenommen. Korrigierte Objekte sind wiederhergestellt. Bitte speichern.".into()
            }
            Command::Beleg(op) if app == "survey" => {
                self.preview = None;
                let (s, d, b) = Source::gespeichert(p)?;
                self.beleg = Some(rueckmeldung::lesen(&db, &op, &s, &d, &b)?);
                "Gespeicherten Stand geprüft. Bitte die Objektliste vor der Ausgabe kontrollieren."
                    .into()
            }
            Command::Speichern if app == "survey" => {
                let v = self
                    .beleg
                    .as_ref()
                    .ok_or("Bitte die Rückmeldung zuerst prüfen.")?;
                let Some(dir) = rfd::FileDialog::new()
                    .set_title("Ordner für die SURVEY-Rückmeldung wählen")
                    .pick_folder()
                else {
                    return Ok(String::new());
                };
                let (s, d, b) = Source::gespeichert(p)?;
                let aktuell = rueckmeldung::lesen(&db, &v.operation_id, &s, &d, &b)?;
                if *v != aktuell {
                    self.beleg = Some(aktuell);
                    return Err(
                        "Der Stand hat sich geändert. Bitte die neue Rückmeldung prüfen.".into(),
                    );
                }
                v.speichern(&dir)?
            }
            Command::Beleg(_) | Command::Speichern => return Err("Bitte SURVEY auswählen.".into()),
            Command::Refresh => "Aufträge aktualisiert.".to_owned(),
            Command::Tragangabe(_) => return Ok(String::new()), // STR-01
            Command::Grant => {
                let source = Source::current(p)?;
                let mut focus = Vec::new();
                let ids = self.focus.trim();
                let mut selected = Vec::new();
                if app == "survey" && self.current_storey {
                    let ix = p.book.index();
                    focus.push(p.book.identity.key(&format!("storey/{ix}")));
                } else if !ids.is_empty() {
                    for part in ids.split(',') {
                        let id = part
                            .trim()
                            .parse::<u32>()
                            .map_err(|_| "Objektnummern mit Komma trennen.")?;
                        if !selected.contains(&id) {
                            selected.push(id)
                        }
                    }
                } else if scope == "selectionWithContext" {
                    selected.push(
                        p.sel
                            .ok_or("Bitte ein Objekt wählen oder die Objektnummer eintragen.")?,
                    );
                }
                if !selected.is_empty() {
                    let model = crate::modellkern::BuildingModel::new(&p.doc, &p.book)?;
                    for id in selected {
                        focus.push(model.reference(id)?.token)
                    }
                }
                // SURVEY liest die Kennung selbst wieder aus der .kplan.
                // Aktuelle PLAN-Dateien führen ein Modell je Projekt.
                let modell = if app == "survey" {
                    source.project.as_str()
                } else {
                    self.model.trim()
                };
                grant(&mut db, &source, app, modell, &focus)?;
                self.preview = None;
                format!("Auftrag erteilt. Dieselbe .kplan in KIONOV.{app} öffnen und verknüpfen.")
            }
            Command::Read => {
                self.preview = None;
                let Some(path) = rfd::FileDialog::new()
                    .set_title("Fachentwurf prüfen")
                    .add_filter("JSON", &["json"])
                    .pick_file()
                else {
                    return Ok(String::new());
                };
                let value: Value =
                    serde_json::from_slice(&paket::limited(&path, 64 * 1024 * 1024)?)
                        .map_err(err)?;
                Source::current(p)?.check(app, &value)?;
                self.preview = Some(value);
                "Auftragsbezug geprüft. Fachinhalt vor dem Ablegen kontrollieren.".into()
            }
            Command::Store => {
                let v = self.preview.as_ref().ok_or("Entwurf zuerst einlesen.")?;
                let msg = store_result(&mut db, &Source::current(p)?, app, v)?;
                self.preview = None;
                msg
            }
            Command::Show(op) => {
                let text: String = db
                    .query_row(
                        "SELECT result FROM grants WHERE project=?1 AND app=?2 AND op=?3",
                        [project, app, &op],
                        |r| r.get(0),
                    )
                    .map_err(err)?;
                self.preview = Some(serde_json::from_str(&text).map_err(err)?);
                "Gespeicherter Journalstand. Frühere Entwürfe können veraltet sein.".into()
            }
            Command::Revoke(op) => {
                let changed=db.execute("UPDATE grants SET state=CASE WHEN result IS NULL THEN 'revoked' ELSE 'withdrawn' END,
                    closed=CURRENT_TIMESTAMP WHERE project=?1 AND app=?2 AND op=?3 AND state='active'",
                    [project,app,&op]).map_err(err)?;
                if changed != 1 {
                    return Err("Kein aktiver Auftrag mehr. Liste aktualisieren.".into());
                }
                self.preview = None;
                "Auftrag zurückgezogen. Bisherige Einträge bleiben in der Historie.".into()
            }
        };
        self.lines.clear();
        self.confirm = None;
        self.refresh(&db, project)?;
        Ok(msg)
    }

    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        d: &crate::kern::Doc,
        b: &Book,
        h: f32,
    ) -> Option<Command> {
        let mut action = None;
        ScrollArea::vertical().id_salt("bau.fach").max_height(h).auto_shrink([false,false]).show(ui,|ui|{
            ui.heading("Lokale Fachaufträge");
            ui.label(format!("{}  ·  {}",b.meta.project,b.meta.uid));
            ui.label("Ein Auftrag erlaubt einen Entwurf im gleichen Benutzerkonto. Er gibt keine Ausführung frei. SITE erhält freigegebene Ausgaben über CDE.");
            let old=self.app;
            ui.horizontal_wrapped(|ui|{
                ComboBox::from_id_salt("fach.app").selected_text(format!("KIONOV.{}",api::APPS[self.app].0)).show_ui(ui,|ui|{
                    for (i,(app,_,_,_)) in api::APPS.iter().enumerate(){
                        ui.selectable_value(&mut self.app,i,format!("KIONOV.{app}"));
                    }
                });
                if old!=self.app || ui.button("Aufträge laden").clicked(){
                    self.rows.clear();
                    self.beleg=None;
                    self.preview=None;
                    self.confirm=None;
                    self.focus.clear();
                    self.current_storey=false;
                    action=Some(Command::Refresh);
                }
            });
            // STR-01: Offene Tragangaben vor dem Auftrag klären.
            if api::APPS[self.app].0=="struct" {
                if let Some(w)=self.tragangaben.zeigen(ui,d,b){action=Some(Command::Tragangabe(w))}
            }
            let survey=api::APPS[self.app].0=="survey";
            if survey {
                ui.label("SURVEY liest die Modellkennung aus der Projektdatei.");
                ui.checkbox(&mut self.current_storey,format!("Nur aktuelles Geschoss · {}",b.level_name(b.index())));
            } else {
                ui.horizontal_wrapped(|ui|{
                    ui.label("Modellkennung");
                    ui.add(TextEdit::singleline(&mut self.model).hint_text("Stabile Kennung des Modells"));
                });
            }
            if !survey || !self.current_storey {
                ui.horizontal_wrapped(|ui|{
                    ui.label("Objektnummern");
                    ui.add(TextEdit::singleline(&mut self.focus).hint_text("z. B. 12, 45"));
                });
            }
            ui.label(match api::APPS[self.app].1{
                "surveyArea" if self.current_storey=>"Neue und korrigierte Wände müssen zu diesem Geschoss gehören.",
                "surveyArea"=>"Für eine freie Aufnahme das Feld leer lassen. Für Korrekturen die Wandnummern eingeben.",
                "selectionWithContext"=>"Ohne Eingabe gilt das in PLAN ausgewählte Objekt.",
                "wholeBuilding"=>"Der Auftrag umfasst das gesamte Gebäude. Die Auswahl setzt nur den Fokus.",
                _=>"Die Auswahl grenzt den Fokus im Fachauftrag ein."
            });
            ui.horizontal_wrapped(|ui|{
                if ui.button("Entwurfsauftrag erteilen").clicked(){action=Some(Command::Grant)}
                if ui.button("Rückgabe prüfen …").clicked(){action=Some(Command::Read)}
            });
            if let Some(v) = &self.beleg {
                if !survey || v.project_id != b.meta.uid {
                    self.beleg = None;
                } else {
                    ui.separator();
                    v.anzeigen(ui);
                    ui.horizontal_wrapped(|ui| {
                        if ui.button("Rückmeldung für SURVEY speichern …").clicked() {
                            action = Some(Command::Speichern);
                        }
                        if ui.button("Vorschau schließen").clicked() {
                            self.beleg = None;
                        }
                    });
                }
            }
            if let Some(v)=&self.preview {
                ui.separator();
                ui.strong("Fachentwurf");
                ui.label(format!("{}  ·  {}  ·  {}",v["request"]["modelId"],v["request"]["revisionId"],v["result"]["type"]));
                if api::APPS[self.app].0=="survey" {
                    if let Some(items)=v["result"]["payload"]["items"].as_array() {
                        let linked=|item:&&Value|item["target"].as_str().is_some_and(|s|!s.is_empty());
                        let walls=items.iter().filter(linked).count();
                        let holes=items.iter().flat_map(|i|i["holes"].as_array().into_iter().flatten()).filter(linked).count();
                        ui.label(format!("Zur Korrektur verknüpft · {walls} Bauteile und {holes} Öffnungen"));
                        if walls>0 {
                            ui.label("Die Korrektur ersetzt die gemessenen Maße am Ziel. Übrige Öffnungen behalten ihren Abstand vom Wandanfang.");
                        }
                    }
                }
                if self.lines.is_empty() {
                    let pretty=serde_json::to_string_pretty(&v["result"]["payload"]).unwrap_or_default();
                    self.lines=pretty.lines().map(str::to_owned).collect();
                }
                let lines=&self.lines;
                ScrollArea::both().id_salt("fach.inhalt").max_height(240.).show_rows(ui,ui.text_style_height(&eframe::egui::TextStyle::Monospace),lines.len(),|ui,range|{
                    for l in &lines[range]{ui.monospace(l);}
                });
                ui.horizontal_wrapped(|ui|{
                    if ui.button("Im Journal ablegen").clicked(){action=Some(Command::Store)}
                    if api::APPS[self.app].0=="survey" && ui.button("Wände und Öffnungen in PLAN übernehmen").clicked(){action=Some(Command::Import)}
                    if ui.button("Vorschau schließen").clicked(){self.preview=None;self.lines.clear()}
                });
            }
            ui.separator();
            ui.strong("Letzte Aufträge");
            for row in &self.rows {
                let state=match row.state.as_str(){
                    "active" if row.received=>"Entwurf eingegangen",
                    "active"=>"Aktiv",
                    _=>"Zurückgezogen",
                };
                ui.label(format!("{}  ·  {}  ·  {state}",row.model,row.revision));
                ui.small(format!("{} UTC  ·  {}",row.created,row.id));
                ui.push_id(&row.id,|ui|ui.horizontal_wrapped(|ui|{
                    if row.received && ui.button("Anzeigen").clicked(){action=Some(Command::Show(row.id.clone()))}
                    if survey && row.imported {
                        let button = ui.add_enabled(row.zugeordnet, eframe::egui::Button::new("Übernahme prüfen"));
                        if button.on_disabled_hover_text("Für diesen früheren Import fehlen die Messkennungen. Die Rücknahme bleibt verfügbar.").clicked() {
                            action=Some(Command::Beleg(row.id.clone()))
                        }
                    }
                    if row.imported && api::APPS[self.app].0=="survey" && ui.button("CAD-Import zurücknehmen").clicked(){action=Some(Command::Undo(row.id.clone()))}
                    if row.state=="active"{
                        if self.confirm.as_ref()==Some(&row.id) {
                            if ui.button("Rücknahme bestätigen").clicked(){action=Some(Command::Revoke(row.id.clone()))}
                            if ui.button("Abbrechen").clicked(){self.confirm=None}
                        } else if ui.button("Zurückziehen").clicked(){self.confirm=Some(row.id.clone())}
                    }
                }));
                ui.separator();
            }
        });
        action
    }
}
