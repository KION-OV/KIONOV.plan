//! Wandauftrag, Elektrokoordination und optionale Küchenplanung. Nur die
//! Wandaufgabe geht an den KI-Agenten. Die Folgeschritte verwenden lokale Modelldaten.
use super::*;

#[cfg(test)]
mod tests;

pub(super) const EXAMPLE: &str = "Tragende Innenwand mit 25 cm Ziegel und Tür mittig 90 cm und Wandanschluss prüfen, dann lege die Leitungen um und versetze die Leuchte";
pub(super) const EXAMPLE_IT: &str = "Trasforma questa parete in una parete interna portante in laterizio da 25 cm e porta centrale da 90 cm e verifica il raccordo della parete, poi devia le linee e sposta la lampada.";

pub(super) fn example(it: bool) -> &'static str {
    if it {
        EXAMPLE_IT
    } else {
        EXAMPLE
    }
}

pub(super) fn clarification(it: bool) -> &'static str {
    if it {
        "Nessuna modifica. Indica di nuovo la parete e ripeti prima la richiesta per la parete, poi quella per le linee."
    } else {
        "Nichts geändert. Bitte nochmals auf die Wand zeigen und zuerst den Wandauftrag, dann den Leitungsauftrag einzeln sagen."
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Follow {
    CoordinateLight,
    BesideLintel(Option<u32>),
    AllBeside,
}

pub(super) struct Assembly {
    pub wall: String,
    pub follow: Follow,
}

pub(super) fn assembly(line: &str, it: bool) -> R<Option<Assembly>> {
    let line = line.trim().trim_end_matches(['.', '!']).to_lowercase();
    let line = line.split_whitespace().collect::<Vec<_>>().join(" ");
    for sep in [
        " und dann ",
        " danach ",
        " dann ",
        " e poi ",
        " poi ",
        " quindi ",
        " und ",
        " e ",
        "; ",
        ". ",
    ] {
        for (i, _) in line.match_indices(sep) {
            let suffix = &line[i + sep.len()..];
            let prefix = line[..i].trim_end_matches([',', ';', '.']).trim();
            let follow = match trasse::command(suffix, it) {
                Ok(Some(trasse::Command::Coordinate)) => Follow::CoordinateLight,
                Ok(Some(trasse::Command::Beside(id))) => Follow::BesideLintel(id),
                Ok(Some(trasse::Command::BesideAll)) => Follow::AllBeside,
                _ => continue,
            };
            let command = direkt::parse(prefix, it).map_err(|_| clarification(it))?;
            let a = command.action;
            if !a.innenwand
                || !a.ziegel
                || a.kern_mm.is_none()
                || a.tuer_mm.is_none()
                || !a.anschluss
            {
                return Err(clarification(it).into());
            }
            return Ok(Some(Assembly {
                wall: prefix.into(),
                follow,
            }));
        }
    }
    // Bei unvollständiger oder negierter zweiter Anweisung den Wandteil
    // nicht eigenständig an das Sprachmodell weiterreichen.
    if (line.contains("innenwand") || line.contains("parete interna"))
        && line.split(|c: char| !c.is_alphabetic()).any(|w| {
            matches!(
                w,
                "leitung"
                    | "leitungen"
                    | "leuchte"
                    | "lampada"
                    | "linea"
                    | "linee"
                    | "elektroleitung"
                    | "cavi"
            )
        })
    {
        return Err(clarification(it).into());
    }
    Ok(None)
}

pub(super) fn validate(command: &str, actual: &Action, it: bool) -> R<()> {
    let mut expected = direkt::parse(command, it)?.action;
    // Bei explizitem Ziegelkern ist das allgemeine Materialflag redundant.
    if expected.ziegel && expected.kern_mm.is_some() {
        expected.material = actual.material;
    }
    // Die neue Tür wird ohne explizite Lage mittig gesetzt. Bei einer
    // Achsumkehr gelten die strengeren Regeln aus execute_package.
    if expected.tuer_mm.is_some()
        && !expected.spiegeln
        && matches!(actual.tuer_lage, Some(oeffnung::Position::Mittig {}))
    {
        expected.tuer_lage = Some(oeffnung::Position::Mittig {});
    }
    if &expected != actual {
        let diff = konflikt::difference(&expected, actual, it);
        let fields = diff.split_once(" · ").map_or("", |(_, fields)| fields);
        return Err(format!("{} {fields}", clarification(it)));
    }
    Ok(())
}

pub(super) struct Series {
    target: Target,
    network: crate::netze::Network,
    pair: Option<Box<raumbezug::Pair>>,
    wall_step: Option<u64>,
    routes: VecDeque<u32>,
    last: (u32, trasse::Mode),
    done: usize,
    total: usize,
}

impl std::fmt::Debug for Series {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Elektro")
            .field("done", &self.done)
            .field("total", &self.total)
            .finish()
    }
}

impl Series {
    fn next(&self) -> (u32, trasse::Mode) {
        if let Some(&link) = self.routes.front() {
            (
                link,
                if self.last.1 == trasse::Mode::Beside {
                    trasse::Mode::Beside
                } else {
                    trasse::Mode::Free
                },
            )
        } else {
            self.last
        }
    }

    pub(super) fn label(&self, it: bool) -> String {
        let (id, mode) = self.next();
        let kind = match (it, mode) {
            (true, trasse::Mode::Light) => "Punto luce",
            (true, trasse::Mode::Beside) => "Linea accanto all’architrave",
            (true, _) => "Linea",
            (false, trasse::Mode::Light) => "Leuchte",
            (false, trasse::Mode::Beside) => "Leitung neben Sturz",
            (false, _) => "Leitung",
        };
        let wall = match (self.wall_step, it) {
            (None, _) => "",
            (Some(_), true) => "✓ Parete · ",
            (Some(_), false) => "✓ Wand · ",
        };
        let next = self
            .pair
            .as_ref()
            .and_then(|p| p.kitchen.as_ref())
            .map_or_else(String::new, |k| format!(" → {}", k.name()));
        format!(
            "{wall}{kind} #{id} · {}/{}{next}",
            self.done + 1,
            self.total
        )
    }
}

impl Plan {
    pub(super) fn has_series(&self) -> bool {
        // Ein während einer Pause vorgezogener Auftrag verlässt die
        // Warteschlange bereits beim Start. Sein Ergebnis zuerst abwarten.
        self.live.talk.job.is_none()
            && self
                .live
                .talk
                .queue
                .front()
                .is_some_and(|o| o.series.is_some())
    }

    fn result_series(&mut self, order: Auftrag, result: String) {
        let t = &mut self.live.talk;
        t.note(result.clone());
        t.reply_due = t.auto_speak;
        t.route_reply = Some(result.clone());
        order.report(Befund(result));
    }

    pub(super) fn route_all_beside(&mut self, c: &Context) -> R<()> {
        self.route_available()?;
        self.inspect_bound_wall()?;
        let target = self.live.target.clone().ok_or("Wand fehlt.")?;
        let t = &mut self.live.talk;
        let (_, r) = t.inspection.as_ref().ok_or("Wandprüfung fehlt.")?;
        let (routes, id) = trasse::all_beside(r, t.italian)?;
        let order = t.queue.pop_front().unwrap();
        self.begin_series(order, target, None, routes, (id, trasse::Mode::Beside));
        self.advance_series(c)
    }

    pub(super) fn after_wall(&mut self, mut order: Auftrag, before: u64, chain: Option<Follow>) {
        let epoch = self.revision.epoch();
        let Some(follow) = chain.filter(|_| epoch != before) else {
            return self.confirm_wall(order, before);
        };
        let t = &mut self.live.talk;
        let it = t.italian;
        let Some(step) = t.undo.last().filter(|d| d.order == epoch) else {
            return self.confirm_wall(order, before);
        };
        if let Some(k) = order.pair.as_mut().and_then(|p| p.kitchen.as_mut()) {
            k.follow_wall(&step.furniture);
        }
        let links = step.report.as_ref().and_then(|r| match follow {
            Follow::CoordinateLight => trasse::links(r, it)
                .ok()
                .map(|(routes, id)| (routes, (id, trasse::Mode::Light))),
            Follow::BesideLintel(id) => trasse::beside_link(r, id, it)
                .ok()
                .map(|link| (Vec::new(), (link, trasse::Mode::Beside))),
            Follow::AllBeside => trasse::all_beside(r, it)
                .ok()
                .map(|(routes, id)| (routes, (id, trasse::Mode::Beside))),
        });
        let Some(((routes, last), target)) = links.zip(self.live.target.clone()) else {
            let mut answer = step.finding(it).0;
            answer.push_str(match (follow,it) {
                (Follow::AllBeside,true)=>" Nessuna deviazione. Verifica tutte le linee sull’architrave.",
                (Follow::AllBeside,false)=>" Keine Umleitung. Leitungen am Sturz einzeln prüfen.",
                (Follow::BesideLintel(_),true)=>" Nessuna deviazione. Manca una linea elettrica identificabile con certezza sull’architrave.",
                (Follow::BesideLintel(_),false)=>" Keine Umleitung. Keine eindeutig zugeordnete Elektroleitung am Sturz.",
                (_,true)=>" Nessuna deviazione. Verifica le linee e il punto luce sull’architrave.",
                (_,false)=>" Keine Umleitung. Leitungen und Leuchte am Sturz prüfen.",
            });
            if order.pair.as_ref().is_some_and(|p| p.kitchen.is_some()) {
                answer.push_str(if it {
                    " Cucina invariata."
                } else {
                    " Küche unverändert."
                });
            }
            return self.result_series(order, answer);
        };
        self.begin_series(order, target, Some(epoch), routes, last)
    }

    fn begin_series(
        &mut self,
        mut order: Auftrag,
        target: Target,
        wall_step: Option<u64>,
        routes: Vec<u32>,
        last: (u32, trasse::Mode),
    ) {
        let t = &mut self.live.talk;
        let seq = Box::new(Series {
            target,
            network: self.book.network.clone(),
            pair: order.pair.take(),
            wall_step,
            total: routes.len() + 1,
            routes: routes.into(),
            last,
            done: 0,
        });
        order.text = seq.label(t.italian);
        order.series = Some(seq);
        t.reply_due = false;
        t.queue.push_front(order);
    }

    // Auch nach Pause oder Umreihen nie die Wand wiederholen oder eine
    // andere Leuchte wählen. Unabhängige Arbeit im OG bleibt möglich.
    pub(super) fn advance_series(&mut self, c: &Context) -> R<()> {
        let mut run = || -> R<()> {
            let t = &self.live.talk;
            let it = t.italian;
            let seq = t.queue.front().unwrap().series.as_ref().unwrap();
            if let Some(pair) = &seq.pair {
                pair.validate(self)?;
            }
            if self.book.network != seq.network || self.live.target.as_ref() != Some(&seq.target) {
                return Err(if it {
                    "Rete o riferimento cambiato."
                } else {
                    "Netz oder Wandbezug geändert."
                }
                .into());
            }
            let (id, mode) = seq.next();
            if t.route.is_some() {
                return self.poll_route(c);
            }
            self.check_wall_target(&seq.target)?;
            self.start_routing(c, Some(id), mode)
        };
        if let Err(reason) = run() {
            let t = &mut self.live.talk;
            t.route = None;
            let order = t.queue.pop_front().unwrap();
            let seq = order.series.as_ref().unwrap();
            let (done, total) = (seq.done, seq.total);
            let wall = match (seq.wall_step, t.italian) {
                (None, _) => "",
                (Some(_), true) => "Parete già elaborata. ",
                (Some(_), false) => "Wand bereits bearbeitet. ",
            };
            let mut result = if t.italian {
                format!("{wall}Eseguiti {done} di {total} interventi elettrici. Verifica le modifiche in CAD. Portata non verificata.")
            } else {
                format!("{wall}{done} von {total} Elektroschritten ausgeführt. Änderungen in CAD prüfen. Tragfähigkeit ungeprüft.")
            };
            if done > 0 && seq.last.1 == trasse::Mode::Beside {
                result.push_str(if t.italian {
                    " Ricontrolla le richieste di foro. Nessun taglio autorizzato."
                } else {
                    " Durchbruchsanfragen erneut prüfen. Kein Ausschnitt freigegeben."
                });
            }
            if seq.pair.as_ref().is_some_and(|p| p.kitchen.is_some()) {
                result.push_str(if t.italian {
                    " Cucina invariata."
                } else {
                    " Küche unverändert."
                });
            }
            self.result_series(order, result);
            self.live.error = reason;
            if !self.live.talk.queue.is_empty() {
                self.live.talk.hold();
            }
            c.request_repaint();
        }
        Ok(())
    }

    pub(super) fn series_progress(&mut self, c: &Context) {
        let t = &mut self.live.talk;
        let it = t.italian;
        let mut order = t.queue.pop_front().unwrap();
        let seq = order.series.as_mut().unwrap();
        seq.done += 1;
        c.request_repaint();
        if seq.routes.pop_front().is_some() {
            seq.network = self.book.network.clone();
            order.text = seq.label(it);
            t.reply_due = false;
            t.queue.push_front(order);
            return;
        }
        let current = t.inspection.as_ref().is_some_and(|(wall, _)| {
            *wall == seq.target.base.wall && t.inspection_epoch == self.revision.epoch()
        });
        let mut answer = t
            .undo
            .iter()
            .find(|step| Some(step.order) == seq.wall_step && current)
            .map(|d| {
                let mut answer = d.finding(it).0;
                if let Some(report) = &d.report {
                    answer.push_str(&report.lintel_voice(it));
                }
                answer
            })
            .or_else(|| {
                if current && seq.wall_step.is_none() {
                    t.inspection.as_ref().map(|(_, report)| report.finding(it))
                } else {
                    None
                }
            })
            .unwrap_or_else(|| {
                if it {
                    "Ricontrolla i raccordi. Portata non verificata."
                } else {
                    "Anschlüsse erneut prüfen. Tragfähigkeit ungeprüft."
                }
                .into()
            });
        let n = seq.done;
        // Eine neue Durchbruchsanfrage kann auch eine andere Wand betreffen.
        // Sie fehlt dann im Kollisionsbericht der gerade bearbeiteten Wand.
        if t.routes
            .iter()
            .rev()
            .take(n)
            .any(|route| route.has_request())
            && t.inspection
                .as_ref()
                .is_none_or(|(_, r)| !current || r.requests.note(it).is_empty())
        {
            answer.push_str(fach::Requests::open_note(it));
        }
        if seq.last.1 == trasse::Mode::Beside {
            answer.push_str(&match (n, it) {
                (1, true) => " Linea deviata accanto all’architrave.".into(),
                (1, false) => " Leitung neben den Sturz verlegt.".into(),
                (_, true) => format!(" Linee deviate accanto all’architrave: {n}."),
                (_, false) => format!(" {n} Leitungen neben den Sturz verlegt."),
            });
        } else {
            answer.push_str(&if it {
                format!(" Linee deviate {n}, punto luce spostato.")
            } else {
                format!(" {n} Leitungen umgelegt, Leuchte versetzt.")
            });
        }
        if let Some(k) = seq.pair.as_ref().and_then(|p| p.kitchen.as_ref()) {
            // Nur nach erfolgreicher Elektrokoordination übernehmen.
            // Die Werkstatt prüft auch den Auszugsraum am neuen Stellplatz.
            let result = if current {
                k.finish(self)
            } else {
                Err(if it {
                    "Verifica mancante."
                } else {
                    "Aktuelle Prüfung fehlt."
                }
                .into())
            };
            match result {
                Ok(text) => {
                    self.live.talk.note(format!("CAD · {text}"));
                    answer.push(' ');
                    answer.push_str(&kueche::readback(&text));
                }
                Err(e) => {
                    answer.push_str(if it {
                        " Cucina invariata. "
                    } else {
                        " Küche unverändert. "
                    });
                    answer.push_str(&e);
                    if !self.live.talk.queue.is_empty() {
                        self.live.talk.hold();
                    }
                }
            }
        }
        self.result_series(order, answer);
    }
}
