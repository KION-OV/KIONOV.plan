//! Maßrückfrage für die gebundene Tür. Das Zielmaß wird erst nach
//! vorherigen Aufträgen aus der tatsächlich gebauten Öffnung berechnet.
use super::*;

#[cfg(test)]
mod tests;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Direction {
    Wider,
    Narrower,
    Any,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Size {
    To(u16),
    By(u16),
    Ask,
}

pub(super) struct Question {
    target: Target,
    coordinate: bool,
    direction: Direction,
    at: Instant,
    rooms: Option<Box<raumbezug::Pair>>,
}

fn mm(s: &str) -> Option<u16> {
    if let Some(v) = direkt::mm(s) {
        return Some(v);
    }
    let n = [" meter", " metro", " metri", "m"]
        .into_iter()
        .find_map(|suf| s.strip_suffix(suf))?
        .trim();
    if matches!(n, "einen" | "ein" | "un") {
        return Some(1000);
    }
    let (a, b) = match n.split_once([',', '.']) {
        Some((a, b)) if !b.is_empty() && b.len() <= 3 => (a, b),
        Some(_) => return None,
        None => (n, ""),
    };
    if a.is_empty() || !a.bytes().chain(b.bytes()).all(|c| c.is_ascii_digit()) {
        return None;
    }
    format!("{a}{b:0<3}").parse::<u16>().ok().filter(|v| *v > 0)
}

fn amount(text: &str) -> Option<Size> {
    if let Some(v) = text
        .strip_prefix("um ")
        .or_else(|| text.strip_prefix("di "))
    {
        return mm(v).map(Size::By);
    }
    let value = text
        .strip_prefix("auf ")
        .or_else(|| text.strip_prefix("a "))
        .unwrap_or(text);
    mm(value).map(Size::To)
}

fn command(line: &str) -> Option<(Direction, Option<Size>)> {
    use self::Direction::*;
    let text = line
        .strip_prefix("und ")
        .or_else(|| line.strip_prefix("e "))
        .unwrap_or(line);
    let text = text
        .strip_prefix("bitte ")
        .or_else(|| text.strip_prefix("per favore "))
        .unwrap_or(text);
    let text = text
        .strip_suffix(" bitte")
        .or_else(|| text.strip_suffix(" per favore"))
        .unwrap_or(text);
    for (prefix, dir) in [
        ("verbreitere die tür", Wider),
        ("verbreitere diese tür", Wider),
        ("verschmälere die tür", Narrower),
        ("verschmälere diese tür", Narrower),
        ("allarga la porta", Wider),
        ("allarga questa porta", Wider),
        ("restringi la porta", Narrower),
        ("restringi questa porta", Narrower),
        ("porta la larghezza della porta", Any),
        ("ändere die türbreite", Any),
    ] {
        if text == prefix {
            return Some((dir, Some(Size::Ask)));
        }
        if let Some(s) = text.strip_prefix(prefix).and_then(|s| s.strip_prefix(' ')) {
            return Some((dir, amount(s)));
        }
    }
    let s = [
        "mach die tür ",
        "mache die tür ",
        "mach diese tür ",
        "mache diese tür ",
        "mach die türöffnung ",
    ]
    .into_iter()
    .find_map(|prefix| text.strip_prefix(prefix))?;
    let s = s.strip_prefix("bitte ").unwrap_or(s);
    for (word, dir) in [("breiter", Wider), ("schmaler", Narrower), ("breit", Any)] {
        if s == word {
            return Some((dir, Some(Size::Ask)));
        }
        if let Some(n) = s.strip_suffix(word).and_then(|s| s.strip_suffix(' ')) {
            let size = if dir == Any {
                amount(n)
            } else {
                mm(n.strip_prefix("um ").unwrap_or(n)).map(Size::By)
            };
            return Some((dir, size));
        }
        if let Some(rest) = s.strip_prefix(word).and_then(|s| s.strip_prefix(' ')) {
            return Some((
                dir,
                ["auf ", "um "]
                    .iter()
                    .any(|p| rest.starts_with(p))
                    .then(|| amount(rest))
                    .flatten(),
            ));
        }
    }
    None
}

impl Plan {
    fn width_reply(&mut self, message: String) {
        let t = &mut self.live.talk;
        let order = t.queue.pop_front().unwrap();
        t.note(format!("{message} · {}", order.original()));
        t.reply_due = t.auto_speak;
        t.route_reply = Some(message.clone());
        order.report(Befund(message));
    }

    pub(super) fn door_width_turn(&mut self, c: &Context) -> R<bool> {
        use self::Direction::*;
        let t = &mut self.live.talk;
        if t.general || t.job.is_some() || t.slab.is_some() || t.route.is_some() {
            return Ok(false);
        }
        let Some(order) = t.queue.front() else {
            return Ok(false);
        };
        let line = order
            .text
            .trim_end_matches(['.', '!'])
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase();
        let it = t.italian;
        let pending = t.width_question.take();
        let follow = [" und ", " e "].into_iter().find_map(|sep| {
            let (width, route) = line.rsplit_once(sep)?;
            matches!(
                trasse::command(route, it),
                Ok(Some(trasse::Command::Beside(None)))
            )
            .then_some(width.trim_end_matches(','))
        });
        let mut coordinate = follow.is_some();
        let line = follow.unwrap_or(&line).to_owned();
        let fail = if it {
            "Indica una sola porta e ripeti la misura."
        } else {
            "Bitte genau eine Tür binden und das Maß erneut nennen."
        };
        let invalid = if it {
            "Misura non chiara. Porta invariata."
        } else {
            "Maß unklar. Tür unverändert."
        };
        let (direction, size) = if let Some(cmd) = command(&line) {
            cmd
        } else if let Some(q) = pending {
            coordinate |= q.coordinate;
            if matches!(
                line.as_str(),
                "abbrechen" | "nein" | "abbruch" | "doch nicht" | "annulla" | "lascia stare" | "no"
            ) {
                self.width_reply(
                    if it {
                        "Porta invariata."
                    } else {
                        "Tür unverändert."
                    }
                    .into(),
                );
                return Ok(true);
            }
            let answer = line
                .strip_suffix(" bitte")
                .or_else(|| line.strip_suffix(" per favore"))
                .unwrap_or(&line);
            let size = amount(answer);
            if size.is_none()
                && !["auf ", "um ", "di ", "a "]
                    .iter()
                    .any(|prefix| answer.starts_with(prefix))
                && !answer.chars().next().is_some_and(|c| c.is_ascii_digit())
            {
                return Ok(false);
            }
            if q.at.elapsed().as_secs() >= 60 || self.live.target.as_ref() != Some(&q.target) {
                return Err(fail.into());
            }
            self.check_wall_target(&q.target)?;
            if let Some(pair) = q.rooms {
                pair.validate(self)?;
            }
            (q.direction, size)
        } else {
            // Ein Maß ohne dazugehörige Rückfrage hat kein verlässliches Ziel.
            if amount(&line).is_some() {
                return Err(fail.into());
            }
            return Ok(false);
        };
        let size = size.ok_or(invalid)?;
        let base = self.live.target.as_ref().ok_or(fail)?.clone();
        self.check_wall_target(&base)?;
        let door = oeffnung::resolve(&base.base.members, base.base.wall, base.opening, Kind::Door)
            .ok_or(fail)?;
        oeffnung::check_binding(&self.book, door)?;
        let width = door.a.dist(door.b) * 1000.;
        let door_id = door.id;
        let old = width.round() as u16;
        let mm = match size {
            Size::Ask => {
                let rooms = self.live.talk.queue.front_mut().unwrap().pair.take();
                self.live.talk.width_question = Some(Box::new(Question {
                    target: base,
                    coordinate,
                    direction,
                    at: Instant::now(),
                    rooms,
                }));
                let reply = if it {
                    format!("L'apertura è larga {old} millimetri. Quale larghezza vuoi ottenere?")
                } else {
                    format!("Die Türöffnung ist {old} Millimeter breit. Wie breit soll sie werden?")
                };
                self.width_reply(reply);
                return Ok(true);
            }
            Size::By(n) if (width - f64::from(old)).abs() < 1e-6 => match direction {
                Wider => old.checked_add(n),
                Narrower => old.checked_sub(n),
                Any => None,
            }
            .ok_or(invalid)?,
            Size::By(_) => {
                return Err(if it {
                    "Indica la larghezza finale in millimetri."
                } else {
                    "Bitte die Zielbreite in Millimetern angeben."
                }
                .into())
            }
            Size::To(n) => n,
        };
        if !(500..=2400).contains(&mm)
            || (direction == Wider && f64::from(mm) <= width + 1e-6)
            || (direction == Narrower && f64::from(mm) >= width - 1e-6)
        {
            return Err(if it {
                "Controlla direzione e misura. Porta invariata."
            } else {
                "Richtung und Zielmaß prüfen. Tür unverändert."
            }
            .into());
        }
        let msg = Message {
            action: Action {
                tuer_aendern: Some(oeffnung::Edit::width(mm)),
                anschluss: true,
                ..Default::default()
            },
            antwort: if it {
                format!("Porta da {old} a {mm} mm")
            } else {
                format!("Tür von {old} auf {mm} mm")
            },
        };
        let text = self.live.talk.queue.front().unwrap().text.clone();
        let before = self.revision.epoch();
        self.apply_turn(msg, Some(&base), text, "CAD".into())?;
        let mut order = self.live.talk.queue.pop_front().unwrap();
        if coordinate && self.revision.epoch() != before {
            let step = self
                .live
                .talk
                .undo
                .last()
                .filter(|s| s.order == self.revision.epoch())
                .ok_or(invalid)?;
            let link = step.report.as_ref().and_then(|r| {
                let [hit] = r.header_hits.hits.as_slice() else {
                    return None;
                };
                (r.header_hits.count == 1
                    && r.header_hits.unresolved == 0
                    && r.network.unresolved == 0
                    && hit.at_opening(door_id)
                    && hit.electric())
                .then_some(hit.link)
            });
            if let Some(link) = link {
                // Die Breite ist bereits übernommen. Auch bei einer Pause darf nur
                // der zweite Schritt wiederholt werden, niemals der relative Maßauftrag.
                order.text = if it {
                    format!("{} #{link}", trasse::BESIDE_IT)
                } else {
                    format!("{} #{link}", trasse::BESIDE_DE)
                };
                order.pair = None;
                self.live.talk.queue.push_front(order);
                self.start_routing(c, Some(link), trasse::Mode::Beside)?;
                self.live.talk.route.as_mut().unwrap().width = Some(mm);
            } else {
                let mut reply = step.finding(it);
                reply.0.push_str(if it {
                    " Nessuna linea univoca da deviare. Rete invariata."
                } else {
                    " Keine eindeutige Leitung zum Umlegen. Netz unverändert."
                });
                self.live.talk.note(reply.0.clone());
                self.live.talk.route_reply = Some(reply.0.clone());
                order.report(reply);
            }
        } else {
            self.confirm_wall(order, before);
        }
        Ok(true)
    }
}
