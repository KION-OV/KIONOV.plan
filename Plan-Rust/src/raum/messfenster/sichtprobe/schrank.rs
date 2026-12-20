//! Synthetischer H1 im echten Gerätefenster. Kein Mikrofon, kein Netzwerk.
use super::*;
use crate::moebel::{
    schrank::{Pick, Task},
    Piece,
};
use crate::raum::Hit3d;

#[derive(Clone)]
struct Probe {
    start: Instant,
    before: Arc<Vec<Piece>>,
    meta: Value,
    step: u8,
    hold: u8,
    requested: bool,
    hit: Option<Pick>,
}

pub(super) fn setup(p: &mut Plan, c: &Context, adapter: Value) -> Result<()> {
    p.cabinet_perspective(false)?;
    p.select_cabinet_pick(None, false);
    let probe = Probe {
        start: Instant::now(),
        before: Arc::new(p.book.volumes.furniture.clone()),
        meta: json!({"adapter":adapter}),
        step: 0,
        hold: 0,
        requested: false,
        hit: None,
    };
    c.data_mut(|d| d.insert_temp(id(), probe));
    Ok(())
}
pub(super) fn tick(p: &mut Plan, c: &Context) -> Result<()> {
    let mut run = c
        .data(|d| d.get_temp::<Probe>(id()))
        .ok_or("Schrankprobe fehlt.")?;
    if run.step < 12 {
        run.advance(p, c)?;
        c.data_mut(|d| d.insert_temp(id(), run));
        c.request_repaint();
    }
    Ok(())
}
impl Probe {
    fn advance(&mut self, p: &mut Plan, c: &Context) -> Result<()> {
        if self.start.elapsed().as_secs() > 105 || p.view.renderer.failed() {
            return Err(format!(
                "Schrankprobe abgebrochen in Schritt {} bei {:?}.",
                self.step, p.area
            ));
        }
        let pp = c.pixels_per_point();
        let size = c.screen_rect().size() * pp;
        if (size.x.round(), size.y.round()) != (1920., 1200.) {
            c.send_viewport_cmd(ViewportCommand::InnerSize(
                eframe::egui::vec2(1920., 1200.) / pp,
            ));
            return Ok(());
        }
        if !p.view.renderer.settled() {
            return Ok(());
        }
        let cpu = self.meta["adapter"]["backend"] == "CPU";
        if p.view.renderer.gpu_active() == cpu {
            return Err("Falscher Darstellungspfad.".into());
        }
        self.hold = self.hold.saturating_add(1);
        if self.hold < 7 {
            return Ok(());
        }
        match self.step {
            0 => {
                if self.meta.get("start").is_none() {
                    let Some(pic) = capture(c, p, "Start", &mut self.requested)? else {
                        return Ok(());
                    };
                    self.meta["start"] = pic;
                }
                let area = p.area;
                let mut v = std::mem::take(&mut p.view.renderer);
                let result = v.speech_at(c, p, area, Some(area.center()));
                p.view.renderer = v;
                let Some(hit) = result else { return Ok(()) };
                let Some(Hit3d::Cabinet(pick)) = hit else {
                    return Err(format!(
                        "Sprachzeiger verfehlt Schrank {hit:?} bei {area:?}."
                    ));
                };
                if p.cabinet_focus_name().is_some() {
                    return Err("Vorzeitiger Fokus.".into());
                }
                self.hit = Some(pick);
                let mut v = std::mem::take(&mut p.view.renderer);
                let direct = v.choose_at(c, p, area, area.center());
                p.view.renderer = v;
                if cpu {
                    let Some(Ok(Some(Hit3d::Cabinet(click)))) = direct else {
                        return Err("Keine Spalte im CPU-Bild.".into());
                    };
                    if self.hit.as_ref() != Some(&click) {
                        return Err("Abweichender CPU-Treffer.".into());
                    }
                    p.pick_model_cabinet(Some(click));
                } else if direct.is_some() {
                    return Err("Kein asynchroner Geräteauftrag.".into());
                }
            }
            1 => {
                if !cpu {
                    let Some(report) = p.view.renderer.read_report() else {
                        return Ok(());
                    };
                    if report.id != 0 {
                        return Err("Keine freie Möbelfläche.".into());
                    }
                }
                let name = p.cabinet_focus_name().ok_or("Kein Klickziel.")?;
                if !name.contains("Schlafen 1") || !name.ends_with("Spalte 2") {
                    return Err(format!("Klickziel weicht ab {name}."));
                }
                self.meta["klick"] = json!(name);
                let Some(Task::Done(out)) =
                    p.cabinet_task_at("Dieser Schrank Aufteilung", false, self.hit.take())
                else {
                    return Err("Sprachziel fehlt.".into());
                };
                self.meta["zeiger"] = json!(out?);
                if p.cabinet_focus_name() != Some(name) || p.book.volumes.furniture != *self.before
                {
                    return Err("Sprachziel weicht ab.".into());
                }
            }
            2 => {
                let Some(pic) = capture(c, p, "Schrank", &mut self.requested)? else {
                    return Ok(());
                };
                self.meta["vorher"] = pic;
                let Some(Task::Done(r)) = p.cabinet_task(
                    "In dieser Spalte vier Regalböden und drei Schubladen unten und Griff waagrecht und Griffposition 25 Prozent von links",
                    false,
                ) else {
                    return Err("Auftrag fehlt.".into());
                };
                let msg = r?;
                let now = &p.book.volumes.furniture;
                if !msg.contains("4 Regalböden")
                    || !msg.contains("3 Schubladen")
                    || now.len() != self.before.len()
                    || now
                        .iter()
                        .zip(self.before.iter())
                        .filter(|(l, r)| l != r)
                        .count()
                        != 1
                {
                    return Err(format!("Änderung weicht ab {msg}."));
                }
                self.meta["auftrag"] = json!(msg);
            }
            3 => {
                let Some(pic) = capture(c, p, "Schubladen", &mut self.requested)? else {
                    return Ok(());
                };
                if self.meta["vorher"]["crc32"] == pic["crc32"] {
                    return Err("Bild unverändert.".into());
                }
                self.meta["nachher"] = pic;
                let Some(Task::Done(out)) = p.cabinet_task("Spiegle diese Spalte", false) else {
                    return Err("Spiegelauftrag fehlt.".into());
                };
                let report = out?;
                if !report.contains("Spalte gespiegelt") || !report.contains("75 %") {
                    return Err(report);
                }
                self.meta["spiegelung"] = json!(report);
            }
            4 => {
                let Some(pic) = capture(c, p, "Gespiegelt", &mut self.requested)? else {
                    return Ok(());
                };
                if self.meta["nachher"]["crc32"] == pic["crc32"] {
                    return Err("Spiegelung nicht sichtbar.".into());
                }
                self.meta["spiegelbild"] = pic;
                self.meta["spiegelundo"] = json!(p.undo_cabinet(false)?);
                p.view_drawer(2).ok_or("Schublade 2 fehlt.")?;
            }
            5 => {
                let area = p.area;
                let mut renderer = std::mem::take(&mut p.view.renderer);
                let hit = renderer.speech_at(c, p, area, Some(area.center()));
                p.view.renderer = renderer;
                let Some(hit) = hit else { return Ok(()) };
                let Some(Hit3d::Cabinet(pick)) = hit else {
                    return Err("Schublade in 3D verfehlt.".into());
                };
                p.pick_model_cabinet(Some(pick.clone()));
                let Some(Task::Done(out)) = p.cabinet_task_at(
                    "Diese Schublade Griff Knopf und Auszugsweg 45 Prozent",
                    false,
                    Some(pick),
                ) else {
                    return Err("Schubladenauftrag fehlt.".into());
                };
                let report = out?;
                if !report.contains("Schublade 2 Auszug 45 % Knopf") {
                    return Err(report);
                }
                self.meta["einzelteil"] = json!(report);
            }
            6 => {
                if self.meta.get("reihenkopie").is_some() {
                    let Some(pic) = capture(c, p, "Reihenkopie", &mut self.requested)? else {
                        return Ok(());
                    };
                    self.meta["reihenbild"] = pic;
                    self.meta["reihenundo"] = json!(p.undo_cabinet(false)?);
                } else {
                    let Some(pic) = capture(c, p, "Einzelteil", &mut self.requested)? else {
                        return Ok(());
                    };
                    self.meta["einzelbild"] = pic;
                    let area = p.area;
                    let mut renderer = std::mem::take(&mut p.view.renderer);
                    let hit = renderer.speech_at(c, p, area, Some(area.center()));
                    p.view.renderer = renderer;
                    let Some(hit) = hit else { return Ok(()) };
                    let Some(Hit3d::Cabinet(pick)) = hit else {
                        return Err("Schublade zum Kopieren verfehlt.".into());
                    };
                    let Some(Task::Done(out)) =
                        p.cabinet_task_at("Kopiere diese Schublade nach oben", false, Some(pick))
                    else {
                        return Err("Kopierauftrag fehlt.".into());
                    };
                    let report = out?;
                    if !report.contains("4 Schubladen")
                        || !report.contains("Schublade 2 · Darüber kopieren")
                    {
                        return Err(report);
                    }
                    self.meta["reihenkopie"] = json!(report);
                    self.hold = 0;
                    return Ok(());
                }
                let Some(Task::Done(out)) = p.cabinet_task(
                    "Plattenstärken Korpus 22 mm und Rückwand 8 mm und Front 20 mm und Regalböden 25 mm",false,
                ) else {return Err("Plattenauftrag fehlt.".into());};
                let report = out?;
                if !report.contains("Regalböden 25 mm") {
                    return Err(report);
                }
                self.meta["platten"] = json!(report);
            }
            7 => {
                let Some(pic) = capture(c, p, "Platten", &mut self.requested)? else {
                    return Ok(());
                };
                self.meta["plattenbild"] = pic;
                let Some(Task::Done(out)) = p.cabinet_task("Teile die Rückwand für Garnica", false)
                else {
                    return Err("Rückwandauftrag fehlt.".into());
                };
                self.meta["rueckwand"] = json!(out?);
            }
            8 => {
                let Some(pic) = capture(c, p, "Rueckwand", &mut self.requested)? else {
                    return Ok(());
                };
                self.meta["rueckwandbild"] = pic;
                let Some(Task::Done(out)) = p.cabinet_task(
                    "Werkstattkopie mit Korpus Garnica und offenen Trägern Garnica und Sichtkanten 1 mm vorbereiten",
                    false,
                ) else {
                    return Err("Werkstattauftrag fehlt.".into());
                };
                self.meta["vorbereitung"] = json!(out?);
                if p.furnishing.open || !p.has_preparation() {
                    return Err("Werkstatt hat die Zeichnung unterbrochen.".into());
                }
            }
            9 => {
                let Some(pic) = capture(c, p, "Zuschnittstatus", &mut self.requested)? else {
                    return Ok(());
                };
                self.meta["vorbereitungsbild"] = pic;
                let Some(Task::Done(out)) = p.cabinet_task("Vorbereitete Kopie öffnen", false)
                else {
                    return Err("Öffnen fehlt.".into());
                };
                let report = out?;
                if !p.furnishing.open
                    || !report.contains("37 Teile ·")
                    || !report.contains("0 ohne Träger · 0 zu groß")
                {
                    return Err(report);
                }
                self.meta["werkstatt"] = json!(report);
            }
            10 => {
                let Some(pic) = capture(c, p, "Werkstattkopie", &mut self.requested)? else {
                    return Ok(());
                };
                self.meta["werkstattbild"] = pic;
                p.furnishing.open = false;
                self.meta["rueckwandundo"] = json!(p.undo_cabinet(false)?);
                self.meta["plattenundo"] = json!(p.undo_cabinet(false)?);
                self.meta["einzelundo"] = json!(p.undo_cabinet(false)?);
                self.meta["undo"] = json!(p.undo_cabinet(false)?);
                if p.book.volumes.furniture != *self.before {
                    return Err("Rücknahme unvollständig.".into());
                }
                let Some(Task::Done(out)) =
                    p.cabinet_task("Sessel im EG Wohnen 20 cm nach links", false)
                else {
                    return Err("Sessel fehlt.".into());
                };
                self.meta["versatz"] = json!(out?);
                p.view_furniture_position().ok_or("Kein Stellplatz.")?;
            }
            _ => {
                let Some(pic) = capture(c, p, "Stellplatz", &mut self.requested)? else {
                    return Ok(());
                };
                self.meta["stellplatz"] = pic;
                let area = p.area;
                let mut renderer = std::mem::take(&mut p.view.renderer);
                let hit = renderer.speech_at(c, p, area, Some(area.center()));
                p.view.renderer = renderer;
                let Some(hit) = hit else { return Ok(()) };
                let Some(Hit3d::Cabinet(pick)) = hit else {
                    return Err("Sessel im 3D-Bild verfehlt.".into());
                };
                let Some(Task::Done(out)) =
                    p.cabinet_task_at("Dieser Sessel Position?", false, Some(pick))
                else {
                    return Err("Sessel nicht erkannt.".into());
                };
                self.meta["position"] = json!(out?);
                self.meta["zurueck"] = json!(p.undo_cabinet(false)?);
                if p.book.volumes.furniture != *self.before {
                    return Err("Stellplatz nicht wiederhergestellt.".into());
                }
                fs::write(
                    root().join("Messung.json"),
                    serde_json::to_vec_pretty(&self.meta).map_err(|e| e.to_string())?,
                )
                .map_err(|e| e.to_string())?;
                p.allow_exit = true;
                c.send_viewport_cmd(ViewportCommand::Close);
            }
        }
        self.step += 1;
        self.hold = 0;
        Ok(())
    }
}
