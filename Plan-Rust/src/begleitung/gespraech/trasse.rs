//! Die laufende Umleitung bleibt bis zum Commit vorne in der Warteschlange.
use super::*;
use crate::netze::Diversion;

#[cfg(test)]
mod tests;

#[derive(Debug, PartialEq)]
pub(super) enum Command {
    Header,
    Beside(Option<u32>),
    BesideAll,
    Coordinate,
    Light(Option<u32>),
    Move(Option<u32>),
    Restore(Option<u32>),
    Preview(Option<u32>),
}
pub(super) const BESIDE_DE:&str="Verlege die Leitung neben den Sturz";
pub(super) const BESIDE_IT:&str="Sposta la linea accanto all'architrave";

#[derive(Clone,Copy,PartialEq)]
pub(super) enum Mode { Free, Light, Beside }

// Eine fehlerhafte Nummer darf weder die einzige andere Leitung auswählen
// noch als freier Wandauftrag an das Sprachmodell gehen.
pub(super) fn command(action: &str, it: bool) -> R<Option<Command>> {
    use self::Command::*;
    let words: Vec<_> = action
        .split_whitespace()
        .map(|word| match word {
            "linea." | "linea," => "linea",
            "leitung." | "leitung," => "leitung",
            _ => word,
        })
        .collect();
    let (kind, raw): (fn(Option<u32>) -> Command, _) = match words.as_slice() {
        ["leitungen", "umlegen", "und", "leuchte", "versetzen"]
        | ["lege", "die", "leitungen", "um", "und", "versetze", "die", "leuchte"]
        | ["devia", "le", "linee", "e", "sposta", "la", "lampada"]
        | ["sposta", "la", "lampada", "e", "le", "linee", "elettriche"]
        | ["sposta", "la", "lampada", "e", "modifica", "il", "percorso", "dei", "cavi"]
        | ["devia", "le", "linee", "e", "sposta", "il", "punto", "luce"] => {
            return Ok(Some(Coordinate))
        }
        ["leuchte", "und", "leitung", "versetzen"]
        | ["versetze", "die", "leuchte", "und", "die", "leitung"]
        | ["versetze", "die", "leuchte", "am", "sturz"]
        | ["leuchte", "am", "sturz", "versetzen"]
        | ["sposta", "il", "punto", "luce", "e", "la", "linea"]
        | ["sposta", "la", "lampada", "e", "la", "linea"] => return Ok(Some(Light(None))),
        ["leitung", id @ .., "mit", "leuchte", "versetzen"]
        | ["sposta", "la", "linea", id @ .., "con", "la", "lampada"] => (Light, id),
        ["verlege"|"leg"|"lege","alle","leitungen"|"elektroleitungen","neben","den","sturz"]
        | ["alle","leitungen"|"elektroleitungen","neben","den","sturz","verlegen"]
        | ["sposta"|"devia","tutte","le","linee","accanto","all'architrave"|"all’architrave"] => return Ok(Some(BesideAll)),
        ["verlege"|"leg"|"lege", "die", "leitung"|"leitungen"|"elektroleitung"|"elektroleitungen", "neben", "den", "sturz"]
        | ["leitung","neben","den","sturz","verlegen"]
        | ["sposta"|"devia","le","linee","accanto","all'architrave"|"all’architrave"]
        | ["sposta"|"devia","la","linea","accanto","all'architrave"|"all’architrave"] => return Ok(Some(Beside(None))),
        ["verlege","die","leitung","neben","den","sturz",id @ ..]
        | ["sposta","la","linea","accanto","all'architrave",id @ ..] => (Beside,id),
        ["sturzleitung", "umlegen"] | ["devia", "linea", "architrave"] => return Ok(Some(Header)),
        ["leitung", "umlegen"]
        | ["lege", "die", "leitung", "um"]
        | ["leitung", "automatisch", "umlegen"]
        | ["sposta" | "devia", "la", "linea"] => return Ok(Some(Move(None))),
        ["umleitung", "zurück"]
        | ["umleitung", "rückgängig", "machen"]
        | ["annulla", "deviazione"]
        | ["annulla", "la", "deviazione"] => return Ok(Some(Restore(None))),
        ["umleitung", "suchen"]
        | ["suche", "eine", "umleitung"]
        | ["cerca", "un", "percorso", "alternativo"] => return Ok(Some(Preview(None))),
        ["leitung" | "trasse", id @ .., "umlegen"]
        | ["lege" | "leg", "die", "leitung", id @ .., "um"]
        | ["lege", "leitung", id @ .., "um"]
        | ["sposta" | "devia", "la", "linea", id @ ..] => (Move, id),
        ["umleitung", id @ .., "zurück"]
        | ["annulla", "la", "deviazione", id @ ..]
        | ["annulla", "deviazione" | "percorso", id @ ..] => (Restore, id),
        ["trasse" | "leitung", id @ .., "prüfen"] | ["verifica", "percorso", id @ ..] => {
            (Preview, id)
        }
        _ => return Ok(None),
    };
    let value = match raw {
        [id] | ["nummer" | "numero" | "nr." | "n." | "#", id] => {
            let value = id.strip_prefix('#').unwrap_or(id);
            value.strip_suffix(',').unwrap_or(value)
        }
        _ => "",
    };
    let id = value
        .parse::<u32>()
        .ok()
        .filter(|n| *n > 0 && value.bytes().all(|b| b.is_ascii_digit()))
        .ok_or(if it {
            "Indica un solo numero di linea."
        } else {
            "Genau eine Leitungsnummer angeben."
        })?;
    Ok(Some(kind(Some(id))))
}

pub(super) fn select(report: &fach::Report, requested: Option<u32>, it: bool) -> R<u32> {
    let network = &report.network;
    if let Some(id) = requested {
        if network
            .hits
            .iter()
            .chain(&report.header_hits.hits)
            .any(|h| h.link == id)
        {
            return Ok(id);
        }
        return Err(if it {
            format!("Linea #{id} assente dal rapporto corrente.")
        } else {
            format!("Leitung #{id} fehlt im aktuellen Kollisionsbericht.")
        });
    }
    if let [hit] = network.hits.as_slice() {
        return Ok(hit.link);
    }
    Err(match (it, network.count) {
        (true, 0) => "Nessuna interferenza nelle aperture.",
        (false, 0) => "Keine Leitungskollision in den Öffnungen.",
        (true, _) => "Seleziona il tratto nel rapporto o indica il numero.",
        _ => "Betroffene Trasse im Bericht wählen oder Nummer nennen.",
    }
    .into())
}

pub(super) fn move_button(ui: &mut Ui, idle: bool, r: &fach::Report, it: bool) -> Option<String> {
    let mut line = None;
    let title = if it {
        "Devia la linea"
    } else {
        "Leitung umlegen"
    };
    let text = |id| {
        if it {
            format!("Devia la linea #{id}")
        } else {
            format!("Leitung #{id} umlegen")
        }
    };
    let hits = if r.network.hits.is_empty() {
        &r.header_hits.hits
    } else {
        &r.network.hits
    };
    if let [hit] = hits.as_slice() {
        let title = if r.network.hits.is_empty() {
            if it {
                "Devia linea architrave"
            } else {
                "Sturzleitung umlegen"
            }
        } else {
            title
        };
        if ui
            .add_enabled(idle, Button::new(title))
            .on_hover_text(hit.label(it))
            .clicked()
        {
            line = Some(text(hit.link));
        }
    } else {
        ui.add_enabled_ui(idle, |ui| {
            ui.menu_button(title, |ui| {
                let mut seen = std::collections::BTreeSet::new();
                for h in hits {
                    if seen.insert(h.link)
                        && ui.button(text(h.link)).on_hover_text(h.label(it)).clicked()
                    {
                        line = Some(text(h.link));
                        ui.close_menu();
                    }
                }
            });
        });
    }
    if matches!(r.header_hits.hits.as_slice(),[h] if h.electric() && h.light.is_none())
        && ui.add_enabled(idle,Button::new(if it {"Devia e richiedi il foro"}else{"Umlegen + Durchbruch anfragen"}))
            .on_hover_text(if it {"Sposta la linea accanto all’architrave e registra un foro da verificare. Nessun taglio."}
                else {"Leitung neben den Sturz verlegen und Wandquerung zur Prüfung eintragen. Kein Ausschnitt."}).clicked() {
        line=Some(if it {BESIDE_IT}else{BESIDE_DE}.into());
    }
    let mut lights = r
        .header_hits
        .hits
        .iter()
        .filter_map(|h| h.light.map(|id| (h, id)));
    if let Some((hit, id)) = lights.next() {
        if lights.all(|(other, _)| other.link == hit.link) {
            let title = if it {
                format!("Sposta luce #{id}")
            } else {
                format!("Leuchte #{id} versetzen")
            };
            let hint = if it {
                "Sposta il punto luce e la linea. Eventuale richiesta di foro da verificare."
            } else {
                "Versetzt die Leuchte samt Leitung. Bestehende Wandquerung gegebenenfalls als offene Durchbruchsanfrage übernehmen."
            };
            if ui
                .add_enabled(idle, Button::new(title))
                .on_hover_text(hint)
                .clicked()
            {
                line = Some(if it {
                    format!("Sposta la linea #{} con la lampada", hit.link)
                } else {
                    format!("Leitung #{} mit Leuchte versetzen", hit.link)
                });
            }
        }
    }
    line
}

pub(super) fn restore_button(ui: &mut Ui, idle: bool, t: &Talk) -> Option<String> {
    let it = t.italian;
    let text = |id| {
        if it {
            format!("Annulla percorso #{id}")
        } else {
            format!("Umleitung #{id} zurück")
        }
    };
    let mut line = None;
    if let [step] = t.routes.as_slice() {
        if ui.add_enabled(idle, Button::new(text(step.link))).clicked() {
            line = Some(text(step.link));
        }
    } else if !t.routes.is_empty() {
        ui.add_enabled_ui(idle, |ui| {
            ui.menu_button(
                if it {
                    "Annulla deviazione"
                } else {
                    "Umleitung zurück"
                },
                |ui| {
                    for step in t.routes.iter().rev() {
                        if ui
                            .button(text(step.link))
                            .on_hover_text(format!("{:.2} m → {:.2} m", step.after, step.before))
                            .clicked()
                        {
                            line = Some(text(step.link));
                            ui.close_menu();
                        }
                    }
                },
            );
        });
    }
    line
}

pub(super) struct Running {
    pub(super) link: u32,
    pub(super) start: Instant,
    target: Target,
    pub(super) mode: Mode,
    pub(super) width: Option<u16>,
    rx: Receiver<R<Diversion>>,
}

// Bei beiden Einstiegspunkten zuerst alle betroffenen elektrischen Strecken
// sammeln. Die Strecke mit Leuchte wird als letzte neu positioniert.
pub(super) fn beside_link(report:&fach::Report,requested:Option<u32>,it:bool) -> R<u32> {
    let reason=if it {"Indica una sola linea elettrica in conflitto con l’architrave."}
        else {"Eine eindeutige Elektroleitung am Sturz erforderlich."};
    let hits=&report.header_hits;
    let mut matching=hits.hits.iter().filter(|h|requested.is_none_or(|id|id==h.link));
    let hit=matching.next().ok_or(reason)?;
    if !hit.electric() || report.network.unresolved>0 || hits.unresolved>0
        || hits.count!=hits.hits.len() || matching.next().is_some() {
        return Err(reason.into());
    }
    Ok(hit.link)
}

pub(super) fn all_beside(r:&fach::Report,it:bool) -> R<(Vec<u32>,u32)> {
    let mut links=Vec::new();
    for hit in &r.header_hits.hits {
        links.push(beside_link(r,Some(hit.link),it)?);
    }
    if links.is_empty() || links.len()>32 {
        return Err(if it {"Verifica il numero di linee sull’architrave."}else{"Anzahl der Leitungen am Sturz prüfen."}.into());
    }
    let last=links.pop().unwrap();
    Ok((links,last))
}

pub(super) fn links(r:&fach::Report,it:bool) -> R<(Vec<u32>,u32)> {
        let mut lights = r
            .header_hits
            .hits
            .iter()
            .filter(|h| h.light.is_some())
            .map(|h| h.link);
        let msg = if it {
            "Serve una sola linea con punto luce sull’architrave."
        } else {
            "Genau eine Leuchtenleitung am Sturz erforderlich."
        };
        let light = lights.next().ok_or(msg)?;
        if lights.any(|id| id != light)
            || [&r.network, &r.header_hits]
                .iter()
                .any(|list| list.unresolved != 0 || list.count != list.hits.len())
        {
            return Err(msg.into());
        }
        let mut series = Vec::new();
        let mut seen = std::collections::BTreeSet::new();
        for hit in r.network.hits.iter().chain(&r.header_hits.hits) {
            let id = hit.link;
            if hit.electric() && id != light && seen.insert(id) {
                series.push(id);
            }
        }
        Ok((series,light))
}

impl Plan {
    // Nach jedem Schritt aktualisiert CAD die Kollisionen. Die nächsten
    // Befehle behalten die ursprünglichen IDs, auch nach einer Pause.
    pub(super) fn coordinate_light(&mut self, c: &Context) -> R<()> {
        self.route_available()?;
        self.inspect_bound_wall()?;
        let t = &mut self.live.talk;
        let (_, r) = t.inspection.as_ref().ok_or("Wandprüfung fehlt.")?;
        let it = t.italian;
        let (routes,light)=links(r,it)?;
        let mut series=routes.into_iter().map(|id|if it {format!("Devia la linea #{id}")}
            else {format!("Leitung #{id} umlegen")}).collect::<Vec<_>>();
        if t.queue.len() + series.len() > 6 {
            return Err(if it {
                "Troppi tratti. Scegli una linea."
            } else {
                "Zu viele Schritte. Einzelne Leitung wählen."
            }
            .into());
        }
        series.push(if it {
            format!("Sposta la linea #{light} con la lampada")
        } else {
            format!("Leitung #{light} mit Leuchte versetzen")
        });
        t.note(series.join(" → "));
        // Erst die letzte abgeschlossene Umleitung darf den gesamten
        // Sprachauftrag beantworten. Dazwischen können Maßfragen eintreffen.
        let mut final_step=t.queue.pop_front().unwrap();
        final_step.text=series.pop().unwrap();
        t.queue.push_front(final_step);
        for line in series.into_iter().rev() {
            t.queue.push_front(line.into());
        }
        c.request_repaint();
        Ok(())
    }

    pub(super) fn start_route(&mut self, c: &Context, requested: Option<u32>) -> R<()> {
        self.start_routing(c, requested, Mode::Free)
    }

    pub(super) fn start_routing(
        &mut self,
        c: &Context,
        requested: Option<u32>,
        mode: Mode,
    ) -> R<()> {
        self.route_available()?;
        self.inspect_bound_wall()?;
        let t = &self.live.talk;
        let (_, report) = t.inspection.as_ref().ok_or("Wandprüfung fehlt.")?;
        if report.network.unresolved > 0 {
            return Err("Ungeklärte Netzstrecken zuerst prüfen.".into());
        }
        let link = if mode==Mode::Beside {
            beside_link(report,requested,t.italian)?
        } else if mode==Mode::Light {
            let mut ids = report
                .header_hits
                .hits
                .iter()
                .filter(|h| h.light.is_some())
                .map(|h| h.link)
                .filter(|id| requested.is_none_or(|r| r == *id));
            let reason = if t.italian {
                "Indica una sola linea in conflitto con l’architrave."
            } else {
                "Genau eine Leitung am Sturz angeben."
            };
            let id = ids.next().ok_or(reason)?;
            if ids.any(|other| other != id)
                || report.header_hits.count != report.header_hits.hits.len()
            {
                return Err(reason.into());
            }
            id
        } else {
            select(report, requested, t.italian)?
        };
        let italian = t.italian;
        let target = self.live.target.clone().ok_or("Wand fehlt.")?;
        let wall = target.base.wall;
        let (tx, rx) = mpsc::channel();
        let doc = self.doc.clone();
        let book = self.book.clone();
        let ctx = c.clone();
        std::thread::Builder::new()
            .name("Trassensuche".into())
            .spawn(move || {
                let result = match mode {
                    Mode::Light=>Diversion::move_light(wall,link,doc,book,italian),
                    Mode::Free=>Diversion::find(link,doc,book,italian),
                    Mode::Beside=>Diversion::beside_lintel(wall,link,doc,book,italian),
                };
                let _ = tx.send(result);
                ctx.request_repaint();
            })
            .map_err(|_| "Trassensuche konnte nicht starten.")?;
        self.live.talk.route = Some(Box::new(Running {
            mode,
            width:None,
            link,
            start: Instant::now(),
            target,
            rx,
        }));
        c.request_repaint();
        Ok(())
    }

    pub(super) fn poll_route(&mut self, c: &Context) -> R<()> {
        let job = self.live.talk.route.as_ref().ok_or("Umleitung fehlt.")?;
        let way = match job.rx.try_recv() {
            Ok(Err(reason))
                if !self.has_series() && self.live.listening()
                    && self.live.talk.queue.len() == 1
                    && self.live.points.inbox.is_empty()
                    && self.live.pending == 0 =>
            {
                self.check_wall_target(&job.target)?;
                let t = &mut self.live.talk;
                t.route = None;
                t.queue.pop_front().unwrap().report(Befund::status(t.italian,
                    "Keine Umleitung übernommen. Netz unverändert.","Nessuna deviazione applicata. Rete invariata."));
                t.note(reason.clone());
                t.route_reply = Some(reason);
                t.reply_due = t.auto_speak;
                c.request_repaint();
                return Ok(());
            }
            Ok(result) => result?,
            Err(mpsc::TryRecvError::Empty) => {
                c.request_repaint_after(std::time::Duration::from_millis(150));
                return Ok(());
            }
            Err(_) => return Err("Trassensuche abgebrochen.".into()),
        };
        self.check_wall_target(&job.target)?;
        if let Some(pair)=self.live.talk.queue.front().and_then(|line|line.pair.as_ref()){
            pair.validate(self)?;
        }
        let wall = job.target.base.wall;
        let width=job.width;
        let delta = way.apply(self, wall)?;
        let pending=delta.has_request();
        let t = &mut self.live.talk;
        let text = if t.italian {
            format!(
                "Percorso #{} deviato. Da {:.2} a {:.2} metri.",
                delta.link, delta.before, delta.after
            )
        } else {
            format!(
                "Trasse #{} umgelegt. Von {:.2} auf {:.2} Meter.",
                delta.link, delta.before, delta.after
            )
        };
        let text = text + &delta.light_note(t.italian, false);
        if t.routes.len() >= 32 {
            t.routes.remove(0);
        }
        t.routes.push(delta);
        t.route = None;
        if self.has_series() {
            self.route_result(wall,text);
            self.series_progress(c);
            return Ok(());
        }
        let t=&mut self.live.talk;
        let order=t.queue.pop_front().unwrap();
        self.route_result(wall, text);
        let t=&self.live.talk;
        if order.requested() {
            let mut answer=Befund::status(t.italian,"Trasse geändert.","Percorso modificato.");
            if let Some(mm)=width {
                answer.0.push_str(&if t.italian {format!(" Porta da {mm} millimetri.")}else{format!(" Türöffnung {mm} Millimeter.")});
            }
            if pending && t.inspection.as_ref().is_none_or(|(id,r)|*id!=wall ||
                t.inspection_epoch!=self.revision.epoch() || r.requests.note(t.italian).is_empty()) {
                answer.0.push_str(fach::Requests::open_note(t.italian));
            }
            if let Some((id,r))=&t.inspection {
                if *id==wall && t.inspection_epoch==self.revision.epoch() {
                    answer.0.push(' ');
                    answer.0.push_str(&r.finding(t.italian));
                }
            }
            order.report(answer);
        }
        c.request_repaint();
        Ok(())
    }

    pub(super) fn undo_route(&mut self, requested: Option<u32>) -> R<()> {
        let t = &self.live.talk;
        let index = t
            .routes
            .iter()
            .rposition(|r| requested.is_none_or(|id| id == r.link))
            .ok_or(if t.italian {
                "Nessuna deviazione corrispondente."
            } else {
                "Keine passende Umleitung zum Zurücknehmen."
            })?;
        let delta = &t.routes[index];
        let wall = delta.wall;
        let text = if t.italian {
            format!("Percorso #{} ripristinato.", delta.link)
        } else {
            format!("Trasse #{} wiederhergestellt.", delta.link)
        };
        let text = text + &delta.light_note(t.italian, true);
        let (doc, book) = delta.revert(self)?;
        self.try_commit_all(doc, book, false)?;
        self.live.talk.routes.remove(index);
        self.route_result(wall, text);
        Ok(())
    }

    fn route_result(&mut self, wall: u32, mut text: String) {
        if self
            .live
            .target
            .as_ref()
            .is_some_and(|t| t.base.wall == wall)
        {
            if let Err(e) = self.inspect_bound_wall() {
                self.live.error = e;
            }
        }
        let t = &mut self.live.talk;
        if let Some((id, r)) = &t.inspection {
            if *id == wall {
                if r.network.count == 0 && r.network.unresolved == 0 {
                    text.push_str(if t.italian {
                        " Aperture senza interferenze."
                    } else {
                        " Keine Leitungskollision in den Öffnungen."
                    });
                } else {
                    text.push_str(&r.network_voice(t.italian));
                }
                text.push_str(&r.header_voice(t.italian));
                if r.header_hits.count == 0
                    && !r.lintels.is_empty()
                    && r.header_hits.unresolved == 0
                {
                    text.push_str(if t.italian {
                        " Architravi senza interferenze con le linee."
                    } else {
                        " Keine Leitungskollision am Sturz."
                    });
                }
                if let Some(step) = t.undo.iter_mut().rev().find(|s| s.wall() == wall) {
                    if let Some(report) = &mut step.report {
                        report.network = r.network.clone();
                        report.header_hits = r.header_hits.clone();
                        report.requests = r.requests.clone();
                    }
                }
            }
        }
        t.route_reply = Some(text.clone());
        t.note(text);
        t.reply_due = t.auto_speak && self.live.mic.is_some();
    }
}
