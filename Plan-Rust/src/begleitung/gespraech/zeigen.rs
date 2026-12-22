//! Pointer und Auswahl bleiben im RAM. Die Audiouhr bestimmt den Bezug,
//! nicht die Position beim Eintreffen der Transkription.
use super::*;
use crate::sprache::verbindung::{Join, Reference};
use std::time::Duration;

#[cfg(test)]
mod versuch;
#[cfg(all(test,windows))]
pub(crate) fn test_speech_sample(spoken:&str)->Vec<u8> {
    versuch::api_sample(false,spoken)
}
#[cfg(all(test,windows))]
pub(super) fn test_speech_it(spoken:&str)->Vec<u8> {
    versuch::api_sample(true,spoken)
}

struct Sample {
    at: Instant,
    hover: Option<Item>,
    selected: Option<Item>,
    pos: Pt,
    floor: usize,
}

impl Sample {
    fn target(&self, source: Reference) -> Option<&Item> {
        match source {
            Reference::Selected => self.selected.as_ref(),
            Reference::Pointed => self.hover.as_ref(),
            Reference::PointOrSelection => self.hover.as_ref().or(self.selected.as_ref()),
        }
    }
}

#[derive(Default)]
pub(in crate::begleitung) struct Trace {
    pub(super) cabinets: schrank::Trail,
    frames: VecDeque<Sample>,
    sampled: bool,
    first: Option<(Instant, Item, usize)>,
    interrupted: Option<Instant>,
    // Nach einem fehlgeschlagenen Zielwechsel darf ein Folgesatz nie
    // versehentlich das bisherige Bauteil ändern.
    lost: Vec<Instant>,
    pub(in crate::begleitung) inbox: VecDeque<(Instant, Auftrag, Vec<u32>)>,
}

impl Trace {
    fn record(&mut self, frame: Sample) {
        self.sampled = true;
        if self.frames.back().is_some_and(|s| {
            frame.at.saturating_duration_since(s.at) < Duration::from_millis(25)
                && s.floor == frame.floor && s.hover == frame.hover
                && s.selected == frame.selected && s.pos.dist(frame.pos) < 0.02
        }) {
            return;
        }
        self.frames.push_back(frame);
        while self.frames.len() > 3600
            || self.frames.front().is_some_and(|s| s.at.elapsed() > Duration::from_secs(90))
        {
            self.frames.pop_front();
        }
    }

    // Aufnahme und Decoder melden Fehler aus verschiedenen Threads. Auch
    // bei verzögerter Verarbeitung darf keine zweite Hälfte über eine
    // fehlende Aufnahme hinweg an eine ältere Wand angeschlossen werden.
    pub(in crate::begleitung) fn interrupt_pair(&mut self, start: Instant) {
        self.interrupted = Some(self.interrupted.map_or(start, |old| old.max(start)));
    }

    pub(in crate::begleitung) fn lost_target(&mut self, start: Instant) {
        // Die Aufnahme meldet Fehler auch für spätere Sätze, während ein
        // früherer Zielwechsel auf den KI-Agenten wartet. Pro Lücke zwischen zwei
        // gepufferten Sätzen genügt der erste Fehler (höchstens 7 Zeiten).
        self.lost.push(start);
        self.lost.sort_unstable();
        self.lost.dedup_by(|later, earlier| {
            !self.inbox.iter().any(|(at,_,_)| *earlier <= *at && *at < *later)
        });
    }

    fn bound(&mut self, start: Instant) {
        self.lost.retain(|lost| *lost > start);
    }

    pub(super) fn waiting(&self, ui: &mut Ui, it: bool) {
        if let Some((start,line,marks)) = self.inbox.front() {
            let join = Join::parse(line);
            let source = join.map_or_else(|| Reference::for_wall(&line.to_lowercase()), |j| j.first.unwrap_or(j.last));
            let id = marks.first().and_then(|ms| {
                self.resolve(*start + Duration::from_millis(*ms as u64), source, it, true).ok()
            }).map_or_else(String::new, |(item,_)| format!(" #{}", item.id));
            let title = if it { "In attesa" } else { "Wartet" };
            ui.small(format!("{title}{id} · {}", self.inbox.len()))
                .on_hover_text(self.inbox.iter().enumerate()
                    .map(|(i,(_,text,_))| format!("{}. {text}",i+1)).collect::<Vec<_>>().join("\n"));
        } else if !self.lost.is_empty() {
            ui.colored_label(RED, if it { "Indica di nuovo" } else { "Erneut zeigen" });
        }
    }

    pub(super) fn label(&self) -> String {
        let Some(s) = self
            .frames
            .back()
            .filter(|s| s.at.elapsed() < Duration::from_millis(220))
        else {
            return String::new();
        };
        let mut label = String::new();
        if let Some(i) = &s.hover {
            label.push_str(&format!("↖ #{} ", i.id));
        }
        if let Some(i) = &s.selected {
            label.push_str(&format!("✓ #{}", i.id));
        }
        label
    }
    fn at(&self, time: Instant) -> R<(Item, usize)> {
        self.resolve(time,Reference::PointOrSelection,false,false)
    }

    fn resolve(&self, time: Instant, source: Reference, it: bool, joining: bool) -> R<(Item, usize)> {
        let distance = |at: Instant| at.max(time).duration_since(at.min(time));
        let frame = self
            .frames
            .iter()
            .min_by_key(|s| distance(s.at))
            .filter(|s| distance(s.at) < Duration::from_millis(220))
            .ok_or(if it {"Posizione del mouse non disponibile. Indica di nuovo la parete."}
                else {"Kein Zeigerbezug zur Sprechzeit. Bitte nochmals zeigen."})?;
        let item = frame.target(source).ok_or(match source {
            Reference::Selected => if it { "Seleziona prima una parete." } else { "Bitte zuerst eine Wand auswählen." },
            Reference::Pointed => if it { "Indica l'altra parete con il mouse." } else { "Bitte mit der Maus auf die andere Wand zeigen." },
            Reference::PointOrSelection => if it { "Indica o seleziona l'elemento mentre parli." }
                else { "Beim Sprechen auf das Bauteil zeigen oder es auswählen." },
        })?;
        // Bei ±30 ms kann sich der Abstand zweier Kandidaten um 60 ms
        // verschieben. Auch bei langsamen Bildern beide Treffer prüfen.
        let limit = distance(frame.at) + Duration::from_millis(60);
        if joining && self.frames.iter().any(|s| {
            distance(s.at) <= limit && s.target(source).is_some_and(|other| {
                other.id != item.id || s.floor != frame.floor
            })
        }) {
            return Err(if it { "Due elementi nello stesso istante. Indica di nuovo le pareti." }
                else { "Zwei Bauteile zur Sprechzeit. Bitte beide Wände nochmals zeigen." }.into());
        }
        Ok((item.clone(), frame.floor))
    }
}

pub(super) struct Joint {
    pub(super) order: u64,
    floor: usize,
    before: [Item; 2],
    after: [Item; 2],
}

impl Talk {
    pub(super) fn joint_last(&self) -> bool {
        self.joints.last().is_some_and(|j| {
            self.undo.last().is_none_or(|s| s.order < j.order)
                && self.routes.last().is_none_or(|r| r.order < j.order)
                && self.above.last().is_none_or(|(o, _)| *o < j.order)
        })
    }
}

fn cross(a: Pt, b: Pt) -> f64 {
    a.x * b.y - a.y * b.x
}

/// Nur verlängern. Bei einem T bleibt die durchgehende Wand unverändert.
fn connect(mut pair: [Item; 2]) -> R<[Item; 2]> {
    let [a, b] = &pair;
    if a.id == b.id || a.kind != Kind::Wall || b.kind != Kind::Wall {
        return Err("Zwei verschiedene Wände zeigen.".into());
    }
    let (u, v) = (a.b - a.a, b.b - b.a);
    let det = cross(u, v);
    if det.abs() < 1e-8 * a.a.dist(a.b) * b.a.dist(b.b) {
        if cross(b.a - a.a, u).abs() > 1e-7 * a.a.dist(a.b) {
            return Err("Parallel versetzte Wände. Anschlussrichtung fehlt.".into());
        }
        let station = |p: Pt| ((p.x - a.a.x) * u.x + (p.y - a.a.y) * u.y) / a.a.dist(a.b).powi(2);
        let (x, y) = (station(b.a), station(b.b));
        if x.min(y) > 1. + 1e-7 {
            pair[0].b = if x < y { b.a } else { b.b };
        } else if x.max(y) < -1e-7 {
            pair[0].a = if x > y { b.a } else { b.b };
        } else {
            return Err("Wände berühren oder überdecken sich bereits.".into());
        }
    } else {
        let t = cross(b.a - a.a, v) / det;
        let s = cross(b.a - a.a, u) / det;
        let point = a.a + u * t;
        if (0.0..=1.).contains(&t) && (0.0..=1.).contains(&s) {
            return Err("Wandachsen schneiden sich bereits.".into());
        }
        for (wall, f) in pair.iter_mut().zip([t, s]) {
            if f < 0. {
                wall.a = point;
            } else if f > 1. {
                wall.b = point;
            }
        }
    }
    Ok(pair)
}

impl Plan {
    pub(crate) fn clear_cabinet_example(&mut self) {
        self.live.input.clear();
    }
    pub(crate) fn cabinet_editor_ready(&self) -> bool {
        let t=&self.live.talk;
        !t.active || (!t.paused && t.slab.is_none() && t.job.is_none() && t.queue.is_empty() && self.live.pending==0)
    }
    pub(crate) fn pick_model_cabinet(&mut self,pick:Option<schrank::Pick>){
        if !self.cabinet_editor_ready() {return;}
        let it=self.live.talk.italian;
        let on_panel=pick.is_some();
        if let Some(name)=self.select_cabinet_pick(pick,it){
            self.select(None);
            if self.talking(){ self.live.talk.note(name); }
        }else if on_panel{
            self.note(if it{"Indica la parte centrale della colonna."}else{"Bitte in die Mitte der Schrankspalte klicken."},false);
        }
    }
    pub(crate) fn pick_dialog_cabinet(&mut self,pos:Pt){
        let t=&self.live.talk;
        if !t.active || t.paused || t.slab.is_some() || t.job.is_some() || !t.queue.is_empty() || self.live.pending>0 {return;}
        if let Some(name)=self.select_cabinet_column(pos,t.italian){self.live.talk.note(name);}
    }
    pub(crate) fn sample_pointer(&mut self, hit: Option<u32>, pos: Pt, inside: bool) {
        let now = Instant::now();
        let lookup = |id: Option<u32>| {
            id.and_then(|id| self.doc.items.iter().find(|i| i.id == id))
                .cloned()
        };
        let frame = Sample {
            at: now,
            hover: if inside { lookup(hit) } else { None },
            selected: lookup(self.sel),
            pos,
            floor: self.book.index(),
        };
        self.live.points.cabinets.sample(now,inside.then_some((&self.book,frame.floor,pos)));
        self.live.points.record(frame);
    }

    // Die Hauptfläche wird vor den übrigen Fenstern gezeichnet. Erst wenn
    // keine Ansicht unter der Maus liegt, zählt die aktive Planauswahl.
    pub(crate) fn begin_pointer_frame(&mut self) {
        self.live.points.sampled = false;
    }

    pub(crate) fn finish_pointer_frame(&mut self) {
        if self.live.listening() && !self.live.points.sampled {
            self.sample_pointer(None, Pt::default(), false);
        }
    }

    pub(crate) fn sample_model_cabinet(&mut self,pick:schrank::Pick,pos:Pos2){
        let at=Instant::now();
        self.live.points.cabinets.record(at,Some(pick));
        self.live.points.record(Sample{at,hover:None,selected:None,pos:Pt::new(pos.x as f64,pos.y as f64),floor:self.book.index()});
    }
    pub(crate) fn sample_model(&mut self, hit: Option<(usize, u32)>, pos: Pos2) {
        let floor = hit.map_or(self.book.index(), |(ix, _)| ix);
        let doc = self.book.house.as_ref().map_or(&self.doc, |h| h.doc(&self.doc, floor));
        self.live.sample_reference(doc, floor, hit.map(|(_, id)| id), self.sel, Pt::new(pos.x as f64, pos.y as f64));
    }

    fn install_joint(&mut self, floor: usize, old: &[Item; 2], new: &[Item; 2]) -> R<()> {
        if self.job.is_some() || self.proposal.is_some() || self.drag.is_some() {
            return Err("Bearbeitung läuft. Wände unverändert.".into());
        }
        let mut next = self.book.plan(&self.doc, old[0].id).clone();
        for (a, b) in old.iter().zip(new) {
            if self.book.level(a.id) != floor
                || self.book.types.typed_wall(a.id).is_some()
                || !next.items.contains(a)
            {
                return Err("Wand geändert oder typgebunden. Erneut zeigen.".into());
            }
            for (p, q) in [(a.a, b.a), (a.b, b.b)] {
                if p.dist(q) < 1e-7 {
                    continue;
                }
                if p.dist(q) > a.a.dist(a.b).max(5.) {
                    return Err(
                        "Schnittpunkt zu weit entfernt. Wand zuerst manuell verlängern.".into(),
                    );
                }
                if next.items.iter().any(|w| {
                    w.kind == Kind::Wall
                        && !old.iter().any(|i| w.id == i.id)
                        && (w.a.dist(p) < 1e-7 || w.b.dist(p) < 1e-7)
                }) {
                    return Err(
                        "An diesem Ende ist bereits eine weitere Wand angeschlossen.".into(),
                    );
                }
            }
            // Öffnungen behalten ihre absoluten Positionen, auch bei Verlängerung an A.
            *next.items.iter_mut().find(|i| i.id == a.id).unwrap() = b.clone();
        }
        crate::kern::validate(&next)?;
        let (mut d, mut book) = (self.doc.clone(), self.book.clone());
        ausbau::write_floor(&mut d, &mut book, floor, next)?;
        self.try_commit_all(d, book, true)?;
        self.live.target = Target::read(self, new[0].id).ok();
        self.live.talk.clear_dialog();
        Ok(())
    }

    pub(super) fn undo_joint(&mut self) -> R<()> {
        let j = self
            .live
            .talk
            .joints
            .last()
            .ok_or("Keine Wandverbindung.")?;
        let (floor, a, b) = (j.floor, j.before.clone(), j.after.clone());
        self.install_joint(floor, &b, &a)?;
        self.live.talk.joints.pop();
        self.live.talk.note(format!(
            "Verbindung #{} und #{} zurückgenommen",
            a[0].id, a[1].id
        ));
        Ok(())
    }

    fn point_sentence(&mut self, start: Instant, line: &str, marks: &[u32]) -> R<bool> {
        let words = line
            .to_lowercase()
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| !w.is_empty())
            .collect::<Vec<_>>()
            .join(" ");
        let single = matches!(
            words.as_str(),
            "diese wand" | "dieser wand" | "diese mauer" | "questa parete" | "questo muro"
            | "die ausgewählte wand" | "die markierte wand" | "la parete selezionata"
        );
        let join = Join::parse(line);
        let second = join.is_some_and(|j|j.first.is_none());
        let together = join.is_some_and(|j|j.first.is_some());
        let t = &self.live.talk;
        if t.active && matches!(words.as_str(),
            "diese wand nicht mit dieser wand verbinden"
            | "diese wand mit dieser wand nicht verbinden"
            | "mit dieser wand nicht verbinden"
            | "diese wand mit dieser wand verhindern"
            | "mit dieser wand verhindern"
            | "non collegare questa parete con questa parete"
            | "non unire questa parete a questa parete"
        ) {
            self.live.points.first = None;
            return Err(if t.italian {
                "Collegamento annullato. Pareti invariate."
            } else {
                "Verbindung abgebrochen. Wände unverändert."
            }.into());
        }
        if !t.active || t.general || t.slab.is_some() {
            return Ok(false);
        }
        if !line.contains('?') && (words.starts_with("mach aus dieser wand ")
            || words.starts_with("mach aus der ausgewählten wand ")
            || words.starts_with("trasforma la parete selezionata ")
            || words.starts_with("trasforma questa parete "))
            && (words.split_whitespace().any(|w|w.starts_with("teiltragend") || w=="semiportante")
                || words.contains("teil tragend") || words.contains("parzialmente portante"))
        {
            self.live.points.first=None;
            self.live.points.lost_target(start);
            let t=&mut self.live.talk;
            let reply=if t.italian {
                "Ho sentito «parzialmente portante». Intendi portante? Indica di nuovo la parete e ripeti la richiesta. Nessuna modifica."
            } else {
                "Ich habe „teiltragend“ verstanden. Soll die Wand tragend sein? Bitte erneut zeigen und den Auftrag wiederholen. Die Wand ist unverändert."
            };
            t.note(format!("{line} → {reply}"));
            t.route_reply=Some(reply.into());
            t.reply_due=t.auto_speak;
            return Ok(true);
        }
        let reference = Reference::for_wall(&words);
        let pointing = reference == Reference::Selected || words.contains("diese wand")
            || words.contains("dieser wand")
            || words.contains("mit der hier")
            || words.contains("mit dieser hier")
            || words.contains("questa qui")
            || words.contains("questo qui")
            || words.contains("questa parete")
            || words.contains("diese tür")
            || words.contains("dieses fenster")
            || words.contains("questa porta")
            || words.contains("questa finestra");
        if !single && !second && !together && !pointing {
            if words.starts_with("mach aus dieser ") || words.starts_with("trasforma questa ") {
                self.live.points.lost_target(start);
                return Err(if t.italian { "Oggetto non riconosciuto. Indicalo di nuovo." }
                    else { "Gezeigtes Bauteil nicht erkannt. Bitte erneut zeigen." }.into());
            }
            if self.live.points.lost.first().is_some_and(|at| start >= *at)
                && !spoken_undo(line) && wall_undo(line).is_none() {
                return Err(if t.italian { "Oggetto incerto. Indicalo di nuovo e ripeti il comando." }
                    else { "Ziel unklar. Bitte Bauteil erneut zeigen und Auftrag wiederholen." }.into());
            }
            return Ok(false);
        }
        if line.contains('?') {
            return Err("Frage erkannt. Keine Wandverbindung geändert.".into());
        }
        if !t.queue.is_empty() || t.job.is_some() || t.route.is_some() || t.paused {
            return Err("Auftrag läuft. Bitte nach Abschluss erneut zeigen.".into());
        }
        // Nur ein vollständig verstandener Aufbauauftrag kann nach der
        // gezeigten Wand weitere Fachwörter ohne zweiten Zeigebezug enthalten.
        let undo = matches!(words.as_str(),
            "mach den letzten ki schritt an dieser wand rückgängig"
            | "mach den letzten ki schritt an der ausgewählten wand rückgängig"
            | "mach die letzte änderung an dieser wand rückgängig"
            | "mach die letzte änderung an der ausgewählten wand rückgängig"
            | "nimm die letzte änderung an dieser wand zurück"
            | "nimm die letzte änderung an der ausgewählten wand zurück"
            | "letzter ki schritt an dieser wand zurück"
            | "nimm den letzten ki schritt an dieser wand zurück"
            | "nimm den letzten ki schritt an der ausgewählten wand zurück"
            | "annulla l ultima modifica ia a questa parete"
            | "annulla l ultima modifica a questa parete"
            | "annulla l ultima modifica alla parete selezionata"
            | "annulla l ultima modifica ia alla parete selezionata");
        if !undo && words.split_whitespace().any(|w| matches!(w,"rückgängig"|"zurück"|"annulla"|"annullare")) {
            return Err(if t.italian { "Annullamento non chiaro. Parete invariata." }
                else { "Rücknahme unklar. Wand unverändert." }.into());
        }
        let wall_request = words.starts_with("mach aus dieser wand eine ")
            || words.starts_with("mach aus der ausgewählten wand eine ")
            || words.starts_with("trasforma la parete selezionata in una ")
            || words.starts_with("trasforma questa parete in una ");
        let prefix = if wall_request { folge::assembly(line,t.italian)? } else { None };
        let assembly = wall_request && direkt::parse(prefix.as_ref().map_or(line,|s|&s.wall), t.italian).is_ok_and(|msg| msg.action.innenwand);
        if wall_request && !assembly && marks.len() > 1 {
            return Err(if t.italian {
                "Richiesta ambigua. Ripeti misure e posizione della porta. Parete invariata."
            } else {
                "Auftrag unklar. Maße und Türposition erneut angeben. Wand unverändert."
            }.into());
        }
        if !single
            && !second
            && !together
            && ((marks.len() > 1 && !assembly)
                || words.contains("verbind")
                || words.contains("colleg")
                || words.contains("unisc")
                || words.contains("unire"))
        {
            return Err("Bitte eindeutig sagen „Diese Wand mit dieser Wand verbinden“.".into());
        }
        let expected = if assembly {
            line.to_lowercase()
                .split_whitespace()
                .filter(|w| {
                    matches!(
                        w.trim_matches(['.', ',', '!', '?', ';', ':']),
                        "wand" | "parete" | "tür" | "porta"
                    )
                })
                .count()
        } else if let Some(join) = join {
            join.count()
        } else {
            1
        };
        if marks.is_empty() || marks.len() != expected || marks.windows(2).any(|w| w[0] >= w[1]) {
            return Err("Zeigezeit unklar. Bitte nochmals zeigen.".into());
        }
        let when = |i: usize| start + Duration::from_millis(marks[i] as u64);
        let source = join.map_or(reference,|j|j.first.unwrap_or(j.last));
        let (item, ix) = self.live.points.resolve(when(0),source,t.italian,true)?;
        if self.book.level(item.id) != ix
            || !self.book.plan(&self.doc, item.id).items.contains(&item)
        {
            return Err("Gezeigtes Bauteil geändert. Bitte nochmals zeigen.".into());
        }
        if !together && !second {
            let wall = assembly || words.contains("wand") || words.contains("parete") || single;
            let kind = if wall {
                Kind::Wall
            } else if words.contains("tür") || words.contains("porta") {
                Kind::Door
            } else {
                Kind::Window
            };
            if item.kind != kind {
                return Err("Gezeigtes Bauteil passt nicht zum Auftrag.".into());
            }
            if undo {
                let it = t.italian;
                self.undo_wall_step(item.id)?;
                self.live.points.first = None;
                let t = &mut self.live.talk;
                let answer = if it { format!("Parete {}. Ultima modifica annullata.", item.id) }
                    else { format!("Wand {}. Letzter Schritt zurückgenommen.", item.id) };
                t.route_reply = Some(answer);
                t.reply_due = t.auto_speak;
                return Ok(true);
            }
            let target = Target::read(self, item.id)?;
            self.live.talk.clear_dialog();
            self.live.talk.note(format!("{line} → {}", target.label()));
            self.live.target = Some(target);
            self.live.points.bound(start);
            self.live.points.first = single.then_some((when(0), item, ix));
            return Ok(single);
        }
        let (first, last, other) = if together {
            let (last, floor) = self.live.points.resolve(when(1),join.unwrap().last,t.italian,true)?;
            (item, last, floor)
        } else {
            let (at, first, floor) = self
                .live
                .points
                .first
                .take()
                .ok_or("Zuerst die erste Wand zeigen.")?;
            if when(0) <= at || when(0).duration_since(at) > Duration::from_secs(12)
                || self.live.points.interrupted.is_some_and(|gap| gap >= at)
            {
                return Err("Erste Wand bitte erneut zeigen.".into());
            }
            (first, item, floor)
        };
        self.live.points.first = None;
        if ix != other {
            return Err("Beide Wände müssen im selben Geschoss liegen.".into());
        }
        let before = [first, last];
        let after = connect(before.clone())?;
        let first_wall = before[0].id;
        let center_door = join.is_some_and(|j|j.center_door);
        if center_door {
            let members=&self.book.plan(&self.doc,before[0].id).items;
            let door=oeffnung::resolve(members,before[0].id,None,Kind::Door)
                .ok_or(if t.italian {"Serve una sola porta nella prima parete."}
                    else {"In der ersten Wand muss genau eine Tür vorhanden sein."})?;
            oeffnung::check_binding(&self.book,door)?;
        }
        self.install_joint(ix, &before, &after)?;
        self.live.points.bound(start);
        let t = &mut self.live.talk;
        let reply = if t.italian {
            format!("Pareti {} e {} collegate.", before[0].id, before[1].id)
        } else {
            format!("Wände {} und {} verbunden.", before[0].id, before[1].id)
        };
        if t.joints.len() >= 32 {
            t.joints.remove(0);
        }
        t.joints.push(Joint {
            order: self.revision.epoch(),
            floor: ix,
            before,
            after,
        });
        t.note(format!("{line} → {reply}"));
        t.route_reply = Some(reply);
        t.reply_due = t.auto_speak;
        if center_door {
            if self.live.target.as_ref().is_none_or(|target| target.selection()!=first_wall) {
                return Err(if t.italian {"Pareti collegate. Porta invariata, verifica la prima parete."}
                    else {"Wände verbunden. Tür unverändert, bitte erste Wand prüfen."}.into());
            }
            t.submit(if t.italian {"Centra la porta"} else {"Setze die Tür wieder mittig"}.into());
        }
        Ok(true)
    }

    pub(in crate::begleitung) fn handle_pointer_speech(&mut self, c: &Context) {
        while let Some((_, _, first_marks)) = self.live.points.inbox.front() {
            let t = &self.live.talk;
            let can_ask = t.active && !t.paused && t.slab.is_none();
            // Nur lokale, rein lesende Fragen dürfen einen wartenden
            // Zielwechsel überholen. Änderungen behalten ihre Reihenfolge.
            let index = if can_ask && !t.general && !first_marks.is_empty()
                && (t.job.is_some() || t.route.is_some()
                    || (self.live.target.is_some() && !t.queue.is_empty()))
            {
                let Some(i) = self.live.points.inbox.iter()
                    .position(|(_,line,_)| auskunft::Question::spoken(line).is_some())
                else { break };
                i
            } else { 0 };
            let (start, mut line, marks) = self.live.points.inbox.remove(index).unwrap();
            if t.active && schrank::pointed(&line) {
                line.cabinet_pick=self.live.points.cabinets.resolve(start,&marks);
                self.live.talk.enqueue(line);
                c.request_repaint();
                continue;
            }
            if can_ask {
                if let Some(q) = auskunft::Question::spoken(&line) {
                    let sample = match marks.as_slice() {
                        [ms] => self.live.points.at(start + Duration::from_millis(*ms as u64)),
                        _ => Err(if t.italian { "Indica un solo oggetto." } else { "Bitte genau ein Bauteil zeigen." }.into()),
                    };
                    q.respond(self, line, sample);
                    c.request_repaint();
                    continue;
                }
            }
            if can_ask && !t.general && raumbezug::mentions_pair(&line) {
                // Ein eindeutiger Raumbezug braucht keine Zeigegeste. Erst
                // am Kopf der Warteschlange auflösen, nach früheren Änderungen.
                self.live.talk.enqueue(line);
                c.request_repaint();
                continue;
            }
            let before=self.revision.epoch();
            match self.point_sentence(start, &line, &marks) {
                Ok(false) => {
                    self.live.spoken_command(c, line);
                }
                Ok(true) => {
                    let it=self.live.talk.italian;
                    if self.live.talk.joints.last().is_some_and(|j|j.order==self.revision.epoch()) && self.revision.epoch()!=before {
                        line.report(Befund::status(it,"Wände verbunden.","Pareti collegate."));
                    } else if self.revision.epoch()!=before {
                        line.report(Befund::status(it,"Wandschritt zurückgenommen.","Modifica alla parete annullata."));
                    } else if self.live.points.first.is_some() {
                        line.report(Befund::status(it,"Wand erkannt. Was soll ich damit machen?",
                            "Parete individuata. Cosa vuoi fare?"));
                    } else {
                        line.report(Befund::status(it,
                            "Soll die Wand tragend sein? Bitte erneut zeigen und den Auftrag wiederholen. Keine Änderung.",
                            "Intendi una parete portante? Indica di nuovo la parete e ripeti la richiesta. Nessuna modifica."));
                    }
                }
                Err(e) => {
                    self.live.points.first = None;
                    if !line.contains('?') {
                        self.live.points.lost_target(start);
                    }
                    let t = &mut self.live.talk;
                    t.note(format!("{line} → {e}"));
                    // Fehler können Projektdaten enthalten. Nur feste Hinweise weitergeben.
                    let reply=if e==folge::clarification(t.italian) {
                        Befund(folge::clarification(t.italian).into())
                    } else {
                        Befund::status(t.italian,"Auftrag nicht vollständig bestätigt. Ziel in CAD prüfen.",
                            "Operazione non confermata per intero. Controlla la selezione in CAD.")
                    };
                    line.report(reply);
                    if t.auto_speak && self.live.mic.is_some() {
                        if t.answers_due.len() >= 4 {t.answers_due.pop_front();}
                        t.answers_due.push_back(e);
                    }
                }
            }
            c.request_repaint();
        }
    }
}

impl Live {
    pub(crate) fn sample_plan_reference(&mut self,book:&crate::detail::Book,doc:&Doc,ix:usize,hit:Option<u32>,selection:Option<u32>,pos:Pt){
        self.record_reference(doc,ix,hit,selection,pos,Some(book));
    }
    pub(crate) fn sample_reference(&mut self, doc: &Doc, ix: usize, hit: Option<u32>, selection: Option<u32>, pos: Pt) {
        self.record_reference(doc,ix,hit,selection,pos,None);
    }
    fn record_reference(&mut self,doc:&Doc,ix:usize,hit:Option<u32>,selection:Option<u32>,pos:Pt,book:Option<&crate::detail::Book>){
        let now=Instant::now();
        self.points.cabinets.sample(now,book.map(|b|(b,ix,pos)));
        let hover = hit
            .and_then(|id| doc.items.iter().find(|i| i.id == id))
            .cloned();
        self.points.record(Sample {
            at: now,
            hover,
            // Leere Stellen in einer Nebenansicht sind kein Verweis auf die Auswahl.
            selected: hit.and(selection).and_then(|id|doc.items.iter().find(|i|i.id==id)).cloned(),
            pos,
            floor: ix,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup(c: &Context) -> (Plan, Instant) {
        let mut p = Plan::new(c);
        p.tool(Tool::Draw(Kind::Wall));
        p.live.open = true;
        p.place(Pt::new(50., 50.));
        p.place(Pt::new(53., 50.));
        p.tool(Tool::Select);
        p.tool(Tool::Draw(Kind::Wall));
        p.place(Pt::new(54., 49.));
        p.place(Pt::new(54., 52.));
        p.tool(Tool::Select);
        p.live.talk.use_local();
        let n = p.doc.items.len();
        let at = Instant::now() - Duration::from_secs(8);
        for (i, ms) in [(n - 2, 400), (n - 1, 1400), (n - 2, 3100)] {
            let item = p.doc.items[i].clone();
            p.live.points.frames.push_back(Sample {
                at: at + Duration::from_millis(ms),
                pos: item.a,
                hover: (ms != 400).then_some(item.clone()),
                selected: Some(item),
                floor: p.book.index(),
            });
        }
        (p, at)
    }

    #[test]
    fn pointer_hanghaus_assembly_while_drawing_upstairs() -> R<()> {
        for (italian, line, marks) in [
            (false, "Mach aus dieser Wand eine tragende Innenwand mit 25 cm Ziegel und Tür mittig 90 cm. Prüfe den Anschluss an die Decke und arbeite die Details aus.", vec![400, 3100]),
            (true, "Trasforma questa parete in una parete interna portante in laterizio da 25 cm e porta centrale da 90 cm. Verifica i raccordi della parete.", vec![400, 1200, 3100, 5100]),
        ] {
            hanghaus_assembly(italian, line, marks)?;
        }
        Ok(())
    }

    #[cfg(windows)]
    #[test]
    #[ignore = "Lokales Whisper und synthetischer Zeigebefehl"]
    fn prepared_first_sentence() -> Result<(), String> {
        let text = "Diese Wand mit dieser Wand verbinden.";
        let wav = voice::sample_at(false, text, 175);
        let mut reserve = crate::sprache::Preparation::default();
        let timer = Instant::now();
        reserve.prepare(false);
        let mut s = reserve.claim(false).activate(false)?;
        s.ready
            .recv_timeout(Duration::from_secs(60))
            .map_err(|_| "Sprachstart fehlt")?;
        let ready = timer.elapsed();
        let first = Instant::now();
        let transcript = s.hear(wav, &AtomicBool::new(false))?;
        println!(
            "Bereit {ready:?}, erster Satz {:?}, {transcript} {:?}",
            first.elapsed(),
            s.marks
        );
        assert_eq!(
            transcript.replace([',', '.'], ""),
            text.trim_end_matches('.')
        );
        assert_eq!(s.marks.len(), 2);
        assert!(s.marks[0] < 1000 && s.marks[1] > 1000);
        Ok(())
    }

    #[cfg(windows)]
    const ASSEMBLY: [(bool, &str); 2] = [
            (false, "Mach aus dieser Wand eine tragende Innenwand mit fünfundzwanzig Zentimeter Ziegel und Tür mittig neunzig Zentimeter. Prüfe den Anschluss an die Decke und arbeite die Details aus."),
            (true, "Trasforma questa parete in una parete interna portante in laterizio da venticinque centimetri e porta centrale da novanta centimetri. Verifica i raccordi della parete."),
    ];

    #[test]
    fn uncertain_load_bearing_intent_does_not_change_wall() {
        let c=Context::default();
        let (mut p,start)=setup(&c);
        let before=(p.doc.clone(),p.book.clone(),p.revision.epoch());
        p.live.talk.auto_speak=true;
        for (it,text) in [(false,"Mach aus dieser Wand teiltragende Innenwand mit 25 cm Ziegel und setze mittig eine 90 cm Tür ein."),
            (true,"Trasforma questa parete in una parete interna parzialmente portante.")]{
            p.live.talk.italian=it;
            assert_eq!(p.point_sentence(start,text,&[990,7720]),Ok(true));
            let answer=p.live.talk.next_spoken_answer().unwrap();
            assert!(answer.contains(if it {"Intendi portante?"}else{"Soll die Wand tragend sein?"}));
            assert!(p.live.talk.queue.is_empty() && p.live.talk.job.is_none());
            assert_eq!((p.doc.clone(),p.book.clone(),p.revision.epoch()),before);
        }
    }

    #[test]
    fn missing_door_position_never_implies_centred() {
        let c = Context::default();
        let (mut p, start) = setup(&c);
        let old = p.doc.clone();
        let line = "Mach aus dieser Wand eine tragende Innenwand mit 25 Zentimeter Ziegel und Tür mit 90 Zentimeter. Prüfe den Anschluss an die Decke und arbeite die Details aus.";
        let err = p.point_sentence(start, line, &[990, 5590]).unwrap_err();
        assert!(err.contains("Türposition"), "{err}");
        assert_eq!(p.doc, old);
        assert!(p.live.talk.queue.is_empty());
        assert!(direkt::parse(&line.replace("Tür mit 90 Zentimeter","setze mittig eine 90 Zentimeter-Tür ein"),false).is_ok());
    }

    #[cfg(windows)]
    #[test]
    #[ignore = "Kostenpflichtige OpenAI API, nur synthetisches Hanghaus"]
    fn live_api_assembly_de_it() -> R<()> {
        for (it, sentence) in ASSEMBLY {
            let mut input = crate::sprache::Dialog::start(Default::default(), it, true)?;
            let explicit = sentence.replace("Tür mittig neunzig Zentimeter", "setze mittig eine neunzig Zentimeter Tür ein");
            let wav = versuch::api_sample(it, &explicit);
            let timer = Instant::now();
            let (line, marks) = input.hear(wav, &AtomicBool::new(false))?;
            println!("{line} {marks:?} {:?}", timer.elapsed());
            hanghaus_assembly(it, &line, marks)?;
        }
        Ok(())
    }

    #[cfg(windows)]
    #[test]
    #[ignore = "Lokales Whisper Turbo und synthetische Sprache"]
    fn pointer_audio_assembly_de_it() -> R<()> {
        for (italian, sentence) in ASSEMBLY {
            let mut session = crate::sprache::Session::start(italian, true)?;
            let hear = |s: &mut crate::sprache::Session, line: &str| {
                s.hear(voice::sample(italian,line), &AtomicBool::new(false))
            };
            let line = hear(&mut session,sentence)?;
            println!("{line} {:?}",session.marks);
            hanghaus_assembly(italian,&line,session.marks.clone())?;
            if italian {
                let other = hear(&mut session,&sentence.replace("laterizio","legno"))?;
                assert!(other.contains("legno") && !other.contains("laterizio"),"{other}");
            }
        }
        Ok(())
    }

    fn hanghaus_assembly(italian: bool, line: &str, marks: Vec<u32>) -> R<()> {
        let c = Context::default();
        let mut p = Plan::new(&c);
        let (d, b) = crate::gelaende::erdarbeit::hanghaus::project()?;
        p.load_project(d, b, "Wohnhaus am Hang");
        assert!(p.switch_floor(1));
        p.tool(Tool::Draw(Kind::Wall));
        p.live.open = true;
        p.place(Pt::new(1., 1.5));
        p.place(Pt::new(5., 1.5));
        let wall = p.doc.items.last().unwrap().clone();
        let original = p.doc.clone();
        p.live.talk.use_local();
        p.live.talk.italian = italian;
        p.tool(Tool::Select);
        let start = Instant::now() - Duration::from_secs(14);
        for ms in (0..1600).step_by(50) {
            p.live.points.frames.push_back(Sample {
                at: start + Duration::from_millis(ms),
                pos: wall.a,
                hover: Some(wall.clone()),
                selected: None,
                floor: 1,
            });
        }
        p.live.target = None;
        assert!(p.switch_floor(2));
        p.tool(Tool::Draw(Kind::Wall));
        p.place(Pt::new(2., 2.));
        p.place(Pt::new(3., 3.));
        let upper = p.doc.clone();
        let anchor = p.anchor;
        let other = p.live.target.as_ref().unwrap().selection();
        assert_ne!(other, wall.id);
        p.live.talk.submit("Wandanschluss prüfen".into());
        p.live.points.inbox.push_back((start, line.into(), marks));
        p.handle_pointer_speech(&c);
        assert_eq!(p.live.points.inbox.len(), 1);
        assert_eq!(p.live.target.as_ref().unwrap().selection(), other);
        p.tick_talk(&c)?;
        p.handle_pointer_speech(&c);
        assert_eq!(
            p.live.target.as_ref().unwrap().selection(),
            wall.id,
            "{:?}",
            p.live.talk.log
        );
        p.tick_talk(&c)?;
        assert_eq!(p.doc, upper);
        assert_eq!(p.anchor, anchor);
        assert_eq!(p.book.walls[&wall.id].total(), 280.);
        assert_eq!(
            p.book.feet[&wall.id],
            crate::platte::boden::Foot::Tragabsicht
        );
        let door = p
            .book
            .plan(&p.doc, wall.id)
            .items
            .iter()
            .find(|i| i.host == wall.id && i.kind == Kind::Door)
            .unwrap();
        assert!((door.a.dist(door.b) - 0.9).abs() < 1e-8);
        assert!(((door.a + door.b) * 0.5).dist(Pt::new(3., 1.5)) < 1e-8);
        assert!(p.live.talk.log.back().unwrap().contains("4.000/4.000"));
        p.inspect_bound_wall()?;
        let report = &p.live.talk.inspection.as_ref().unwrap().1;
        assert_eq!(report.header_hits.hits[0].link, 30);
        // Der feste Anschluss 7 liegt in der EG-Wand. Ein anderer Verlauf
        // darf diesen Endpunkt weder verschieben noch als frei melden.
        let network = p.book.network.clone();
        let (_sender, events) = mpsc::channel();
        p.live.mic = Some(Mic {
            gate: Duplex::default(),
            stop: Arc::new(AtomicBool::new(false)),
            events,
        });
        p.live.talk.auto_speak = true;
        p.live.talk.submit(
            if italian {
                "Devia linea architrave"
            } else {
                "Sturzleitung umlegen"
            }
            .into(),
        );
        p.tick_talk(&c)?;
        let timer = Instant::now();
        while p.live.talk.route.is_some() {
            p.tick_talk(&c)?;
            assert!(timer.elapsed().as_secs() < 30);
            std::thread::sleep(Duration::from_millis(5));
        }
        let r = &p.live.talk.inspection.as_ref().unwrap().1;
        assert_eq!((r.header_hits.count, r.network.count), (1, 0));
        let reply = p.live.talk.readback().unwrap();
        let what = if italian {
            "Attacco #7 · Interferenza"
        } else {
            "Anschluss #7 · Kollision"
        };
        assert!(
            reply.contains(what) && reply.contains(&format!("W-{}", wall.id)),
            "{reply}"
        );
        assert!(p.live.listening() && p.live.talk.reply_due && !p.live.talk.paused);
        assert!(p.live.talk.routes.is_empty() && p.live.talk.queue.is_empty());
        assert_eq!(p.book.network, network);
        assert_eq!(p.doc, upper);
        p.undo_package()?;
        assert_eq!(p.book.plan(&p.doc, wall.id), &original);
        assert_eq!(p.doc, upper);
        Ok(())
    }

    #[test]
    fn pointer_join_uses_audio_time_and_selective_undo() -> R<()> {
        let c = Context::default();
        for split in [false, true] {
            let (mut p, start) = setup(&c);
            let old = p.doc.clone();
            if split {
                p.point_sentence(start, "Diese Wand.", &[400])?;
                p.point_sentence(
                    start + Duration::from_secs(1),
                    "Mit dieser Wand verbinden.",
                    &[400],
                )?;
            } else {
                p.point_sentence(start, "Diese Wand mit dieser Wand verbinden.", &[400, 1400])?;
            }
            assert_eq!(p.doc.items[old.items.len() - 2].b, Pt::new(54., 50.));
            assert_eq!(p.doc.items.last(), old.items.last());
            p.tool(Tool::Draw(Kind::Line));
            p.place(Pt::new(60., 60.));
            p.place(Pt::new(61., 61.));
            let line = p.doc.items.last().cloned();
            p.undo_package()?;
            assert_eq!(&p.doc.items[..old.items.len()], old.items.as_slice());
            assert_eq!(p.doc.items.last(), line.as_ref());
        }
        Ok(())
    }

    #[test]
    fn pointer_join_rejects_competing_targets_but_respects_explicit_selection() -> R<()> {
        let c = Context::default();
        for ms in [370, 430, 1380, 1440] {
            let (mut p, start) = setup(&c);
            let old = p.doc.clone();
            let f = &p.live.points.frames;
            let a = f[0].selected.clone().unwrap();
            let b = f[1].selected.clone().unwrap();
            p.live.points.frames.push_back(Sample {
                at: start + Duration::from_millis(ms),
                hover: Some(if ms < 500 { b } else { a.clone() }),
                selected: Some(a.clone()),
                pos: a.a,
                floor: p.book.index(),
            });
            let err = p.point_sentence(start, "Diese Wand mit dieser Wand verbinden.", &[400, 1400]).unwrap_err();
            assert!(err.contains("Zwei Bauteile"));
            assert_eq!(p.doc, old);
            assert!(p.live.talk.joints.is_empty());
            if ms < 500 {
                assert!(p.point_sentence(start, "Verbinde die ausgewählte Wand mit dieser Wand.", &[400, 1400])?);
                p.undo_package()?;
                assert_eq!(p.doc, old);
            }
        }
        Ok(())
    }

    #[test]
    fn spoken_join_uses_selected_and_hovered_wall_at_their_own_word_times() -> R<()> {
        let c = Context::default();
        for (line, reverse) in [
            ("Verbinde die ausgewählte Wand mit dieser Wand.", false),
            ("Die markierte Wand bitte mit der hier verbinden.", false),
            ("Bitte verbinde diese Wand mit der ausgewählten Wand.", true),
            ("Collega la parete selezionata a questa parete.", false),
            ("Unisci questa parete alla parete selezionata.", true),
        ] {
            let (mut p, start) = setup(&c);
            let old = p.doc.clone();
            let a = p.live.points.frames[0].selected.clone().unwrap();
            let b = p.live.points.frames[1].selected.clone().unwrap();
            // Die Maus war schon bei B, während A noch ausgewählt war.
            for f in p.live.points.frames.iter_mut().take(2) {
                f.hover=Some(b.clone());
                f.selected=Some(a.clone());
            }
            p.sel=Some(b.id);
            assert!(p.point_sentence(start,line,&[400,1400])?);
            let pair=if reverse {[b,a]} else {[a,b]};
            assert_eq!(p.live.talk.joints[0].before,pair,"{line}");
            p.undo_package()?;
            assert_eq!(p.doc,old);
        }
        Ok(())
    }

    #[test]
    fn spoken_join_cannot_fall_back_to_the_wrong_wall() -> R<()> {
        let (mut p, start)=setup(&Context::default());
        let line="Verbinde die ausgewählte Wand mit dieser Wand.";
        let old=p.doc.clone();
        let a=p.live.points.frames[0].selected.take();
        p.live.points.frames[0].hover=a.clone();
        assert!(p.point_sentence(start,line,&[400,1400]).is_err());
        p.live.points.frames[0].selected=a;
        p.live.points.frames[1].hover=None;
        assert!(p.point_sentence(start,line,&[400,1400]).is_err());
        assert!(p.point_sentence(start,line,&[1400,400]).is_err());
        assert!(p.point_sentence(start,line,&[400,400]).is_err());
        assert!(p.point_sentence(start,line,&[400]).is_err());
        assert_eq!(p.doc,old);
        assert!(p.live.talk.joints.is_empty());
        Ok(())
    }

    #[test]
    fn spoken_join_here_handles_a_pause() -> R<()> {
        let (mut p,start)=setup(&Context::default());
        let old=p.doc.clone();
        for (first,second) in [
            ("Diese Wand.", "Mit der hier verbinden."),
            ("Questa parete.", "Collegala con questa qui."),
        ] {
            p.point_sentence(start,first,&[400])?;
            p.point_sentence(start+Duration::from_secs(1),second,&[400])?;
            assert_eq!(p.live.talk.joints.len(),1);
            p.undo_package()?;
            assert_eq!(p.doc,old);
        }
        Ok(())
    }

    #[test]
    fn pointer_join_rejects_stale_and_negative_input() {
        let (mut p, start) = setup(&Context::default());
        let before = p.doc.clone();
        for line in [
            "Diese Wand nicht mit dieser Wand verbinden.",
            "Diese Wand mit dieser Wand verbinden?",
            "Erinnere die ausgewählte Wand mit dieser Wand.",
            "Erneuere die ausgewählte Wand mit dieser Wand und setze die Tür wieder mittig.",
            "Verbinde die ausgewählte Wand nicht mit dieser Wand.",
            "Non collegare la parete selezionata a questa parete.",
        ] {
            assert!(p.point_sentence(start, line, &[400, 1400]).is_err());
        }
        assert_eq!(p.doc, before);
        p.doc.items.last_mut().unwrap().b.y += 0.1;
        assert!(p
            .point_sentence(start, "Diese Wand mit dieser Wand verbinden", &[400, 1400])
            .is_err());
        assert!(p.live.talk.joints.is_empty());
    }

    #[test]
    fn pointer_join_full_ui_with_moving_cursor() {
        for size in [vec2(1440., 900.), vec2(1280., 720.)] {
            let c = Context::default();
            let (mut p, _) = setup(&c);
            p.live.points = Default::default();
            let (send, events) = mpsc::channel();
            p.live.mic = Some(Mic {
                gate: Duplex::default(),
                stop: Arc::new(AtomicBool::new(false)),
                events,
            });
            let frame = |p: &mut Plan, pos: Option<Pos2>| {
                let input = RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                    focused: true,
                    events: pos
                        .into_iter()
                        .map(eframe::egui::Event::PointerMoved)
                        .collect(),
                    ..Default::default()
                };
                let _ = c.run(input, |ctx| p.ui(ctx));
            };
            p.fit = false;
            p.center = Pt::new(52., 50.);
            p.scale = 55.;
            for _ in 0..4 {
                frame(&mut p, None);
            }
            for (x, y) in [(52., 50.), (54., 51.)] {
                let pos = p.area.center()
                    + vec2((x - p.center.x) as f32, (y - p.center.y) as f32) * p.scale;
                assert!(p.area.contains(pos), "{pos:?} {:?}", p.area);
                frame(&mut p, Some(pos));
                let sample = p.live.points.frames.back().unwrap();
                assert_eq!(sample.hover.as_ref().unwrap().kind, Kind::Wall);
            }
            let n = p.live.points.frames.len();
            let at = Instant::now() - Duration::from_secs(5);
            p.live.points.frames[n - 2].at = at + Duration::from_millis(400);
            p.live.points.frames[n - 1].at = at + Duration::from_millis(1400);
            send.send(Event::Hearing).unwrap();
            send.send(Event::Speech(
                at,
                "Diese Wand mit dieser Wand verbinden.".into(),
                vec![400, 1400],
            ))
            .unwrap();
            frame(&mut p, Some(pos2(40., 40.)));
            assert_eq!(p.live.talk.joints.len(), 1, "{:?}", p.live.talk.log);
            assert!(p.live.listening());
        }
    }

    #[test]
    fn interrupted_pair_cannot_resume_with_an_old_wall() -> R<()> {
        let c = Context::default();
        let (mut p, start) = setup(&c);
        let original = p.doc.clone();
        let (send, events) = mpsc::channel();
        p.live.mic = Some(Mic {
            gate: Duplex::default(),
            stop: Arc::new(AtomicBool::new(false)),
            events,
        });
        let gap = start + Duration::from_millis(700);
        for event in [
            Event::Speech(start, "Diese Wand.".into(), vec![400]),
            Event::Retry(gap, "Wiederholen".into()),
            Event::Speech(start + Duration::from_secs(1), "Mit dieser Wand verbinden.".into(), vec![400]),
        ] {
            send.send(Event::Hearing).unwrap();
            send.send(event).unwrap();
        }
        p.live.poll(&c);
        p.handle_pointer_speech(&c);
        assert_eq!(p.doc, original);
        assert!(p.live.points.first.is_none() && p.live.talk.joints.is_empty());
        for veto in ["Mit dieser Wand nicht verbinden.", "Mit dieser Wand verhindern.",
                     "Non collegare questa parete con questa parete."] {
            p.point_sentence(start, "Diese Wand.", &[1400])?;
            assert!(p.point_sentence(start, veto, &[3100]).is_err());
            assert!(p.live.points.first.is_none());
            assert!(p.point_sentence(start, "Mit dieser Wand verbinden.", &[3100]).is_err());
        }
        p.point_sentence(start, "Diese Wand.", &[3100])?;
        assert!(p.point_sentence(start, "Mit dieser Wand verbinden.", &[1400]).is_err());
        assert_eq!(p.doc, original);
        p.point_sentence(start, "Diese Wand.", &[1400])?;
        p.point_sentence(start, "Mit dieser Wand verbinden.", &[3100])?;
        assert_eq!(p.live.talk.joints.len(), 1);
        p.undo_package()?;
        assert_eq!(p.doc, original);
        Ok(())
    }

    #[test]
    fn pointer_speech_continues_after_uncertain_audio() {
        let c = Context::default();
        let (mut p, start) = setup(&c);
        let (send, events) = mpsc::channel();
        p.live.mic = Some(Mic {
            gate: Duplex::default(),
            stop: Arc::new(AtomicBool::new(false)),
            events,
        });
        send.send(Event::Hearing).unwrap();
        send.send(Event::Retry(start, "Wiederholen".into())).unwrap();
        send.send(Event::Hearing).unwrap();
        send.send(Event::Speech(
            start,
            "Diese Wand mit dieser Wand verbinden.".into(),
            vec![400, 1400],
        ))
        .unwrap();
        p.live.poll(&c);
        p.handle_pointer_speech(&c);
        assert!(p.live.listening() && !p.live.talk.paused);
        assert_eq!(p.live.pending, 0);
        assert_eq!(p.live.talk.joints.len(), 1);
    }

    #[cfg(windows)]
    #[test]
    #[ignore = "Kostenpflichtige OpenAI API, nur synthetische Sprachbeispiele"]
    fn live_api_spoken_selection_and_pointer() -> R<()> {
        let c = Context::default();
        let mut missed = vec![];
        for (it,examples) in [
            (false,["Verbinde die ausgewählte Wand mit dieser Wand.","Diese Wand mit der hier verbinden."]),
            (true,["Collega la parete selezionata a questa parete.","Collega questa parete con questa qui."]),
        ] {
            let mut session=crate::sprache::Dialog::start(Default::default(),it,true)?;
            for (index,example) in examples.into_iter().enumerate() {
                let (mut p,start)=setup(&c);
                let old=p.doc.clone();
                let a=p.live.points.frames[0].selected.clone().unwrap();
                let b=p.live.points.frames[1].selected.clone().unwrap();
                p.live.talk.italian=it;
                p.live.points.frames.clear();
                // Vorab festgelegte Spur, keine Ableitung aus der Transkription.
                for ms in (0..5000).step_by(40) {
                    let hover=if index==0 || ms>=if it {1350} else {900} {&b} else {&a};
                    p.live.points.frames.push_back(Sample {
                        at:start+Duration::from_millis(ms),pos:hover.a,
                        hover:Some(hover.clone()),selected:(index==0).then(||a.clone()),
                        floor:p.book.index(),
                    });
                }
                p.sel=Some(b.id);
                let audio=versuch::api_sample(it,example);
                let timer=Instant::now();
                let (line,marks)=session.hear(audio,&AtomicBool::new(false))?;
                println!("{line} {marks:?} {:?}",timer.elapsed());
                if matches!(p.point_sentence(start,&line,&marks),Ok(true)) && !p.live.talk.joints.is_empty() {
                    assert_eq!(p.live.talk.joints[0].before,[a,b]);
                    p.undo_package()?;
                } else {
                    missed.push(example);
                }
                assert_eq!(p.doc,old);
            }
        }
        assert!(missed.is_empty(),"Nicht ausgeführt: {missed:?}");
        Ok(())
    }

    #[cfg(windows)]
    #[test]
    #[ignore = "Kostenpflichtige OpenAI API, nur synthetische Sprachbeispiele"]
    fn live_api_spoken_join() -> R<()> {
        let c = Context::default();
        let (mut p, start) = setup(&c);
        let before = p.doc.clone();
        let mut prepared = crate::sprache::Preparation::default();
        prepared.prepare(false);
        let mut input = crate::sprache::Dialog::start(prepared.claim(false),false,true)?;
        let a = p.live.points.frames[0].selected.clone();
        let b = p.live.points.frames[1].selected.clone();
        p.live.points.frames.clear();
        for ms in (0..4000).step_by(40) {
            p.live.points.frames.push_back(Sample {
                at:start + Duration::from_millis(ms), pos:Pt::default(),
                hover:if ms<1000 {a.clone()} else {b.clone()},selected:None,floor:p.book.index(),
            });
        }
        for (text,apply) in [
            ("Diese Wand mit dieser Wand verbinden.",true),
            ("Diese Wand nicht mit dieser Wand verbinden.",false),
            ("Diese Wand mit dieser Wand verhindern.",false),
        ] {
            let wav=versuch::api_sample(false,text);
            let timer=Instant::now();
            let (line,marks)=match input.hear(wav,&AtomicBool::new(false)) {
                Err(e) if !apply && e.starts_with("Wandverbindung akustisch") => {
                    println!("{e}");
                    assert_eq!(p.doc,before);
                    continue;
                }
                result=>result?,
            };
            println!("{line} {marks:?} {:?}",timer.elapsed());
            if apply {
                assert!(p.point_sentence(start,&line,&marks)?);
                assert_eq!(p.live.talk.joints[0].before,[a.clone().unwrap(),b.clone().unwrap()]);
                p.undo_package()?;
            } else {
                assert!(p.point_sentence(start,&line,&marks).is_err());
            }
            assert!(p.live.talk.joints.is_empty());
            assert_eq!(p.doc,before);
        }
        Ok(())
    }

    #[cfg(windows)]
    #[test]
    #[ignore = "Lokale Whisper-Modelle und synthetische Sprache"]
    fn spoken_pair_with_pause_and_italian_join() -> R<()> {
        let c = Context::default();
        for it in [false, true] {
            let mut session = crate::sprache::Session::start(it, true)?;
            let (mut p, start) = setup(&c);
            p.live.talk.italian = it;
            let old = p.doc.clone();
            let a = p.live.points.frames[0].selected.clone();
            let b = p.live.points.frames[1].selected.clone();
            p.live.points.frames.clear();
            let split_ms = if it { 1800 } else { 1900 };
            for ms in (0..5500).step_by(40) {
                p.live.points.frames.push_back(Sample {
                    at: start + Duration::from_millis(ms),
                    pos: Pt::default(),
                    hover: if ms < split_ms { a.clone() } else { b.clone() },
                    selected: None,
                    floor: p.book.index(),
                });
            }
            let sequence: &[(u64, &str)] = if it {
                &[(0, "Collega questa parete con questa parete.")]
            } else {
                &[(0, "Diese Wand."), (2600, "Mit dieser Wand verbinden.")]
            };
            for &(offset, sentence) in sequence {
                let wav = voice::sample(it, sentence);
                let timer = Instant::now();
                let line = session.hear(wav, &AtomicBool::new(false))?;
                println!("{line} {:?} {:?}", session.marks, timer.elapsed());
                assert!(p.point_sentence(start + Duration::from_millis(offset), &line, &session.marks)?);
            }
            assert_eq!(p.live.talk.joints.len(), 1);
            assert_eq!(p.live.talk.joints[0].before, [a.unwrap(), b.unwrap()]);
            p.undo_package()?;
            assert_eq!(p.doc, old);
            if it {
                let wav = voice::sample(true, "Quanto è lunga questa parete?");
                let timer = Instant::now();
                let line = session.hear(wav, &AtomicBool::new(false))?;
                println!("{line} {:?} {:?}", session.marks, timer.elapsed());
                p.live.points.inbox.push_back((start, line.into(), session.marks.clone()));
                p.handle_pointer_speech(&c);
                assert!(p.live.talk.log.back().is_some_and(|s| s.contains("3000 millimetri")));
                assert_eq!(p.doc, old);
            }
        }
        Ok(())
    }

    #[cfg(windows)]
    #[test]
    #[ignore = "Lokales Sprachmodell und synthetisches Audiosignal"]
    fn pointer_audio_real_decoder() -> R<()> {
        let c = Context::default();
        let mut session = crate::sprache::Session::start(false, true)?;
        for _ in 0..2 {
            let (mut p, start) = setup(&c);
            let wav = voice::sample(false, "Diese Wand mit dieser Wand verbinden.");
            let timer = Instant::now();
            let line = session.hear(wav, &AtomicBool::new(false))?;
            println!("{line} {:?} {:?}", session.marks, timer.elapsed());
            assert_eq!(session.marks.len(), 2);
            // Fester Zeigerwechsel nach einer Sekunde, unabhängig vom Decoder.
            let split = 1000;
            let first = p.live.points.frames[0].selected.clone();
            let last = p.live.points.frames[1].selected.clone();
            p.live.points.frames.clear();
            for ms in (0..4000).step_by(50) {
                p.live.points.frames.push_back(Sample {
                    at: start + Duration::from_millis(ms as u64),
                    pos: Pt::default(),
                    hover: if ms < split {
                        first.clone()
                    } else {
                        last.clone()
                    },
                    selected: None,
                    floor: p.book.index(),
                });
            }
            p.point_sentence(start, &line, &session.marks)?;
            assert_eq!(p.live.talk.joints.len(), 1);
            assert_eq!(p.live.talk.joints[0].before[0], first.clone().unwrap());
        }
        for veto in [
            "Diese Wand nicht mit dieser Wand verbinden.",
            "Diese Wand mit dieser Wand verhindern.",
        ] {
            let (mut p, start) = setup(&c);
            let before = p.doc.clone();
            let wav = voice::sample(false, veto);
            if let Ok(line) = session.hear(wav, &AtomicBool::new(false)) {
                println!("Gegenprobe {line}");
                // Auch bei perfekter Zeigegeste darf keine Änderung entstehen.
                for (frame, time) in p.live.points.frames.iter_mut().zip(&session.marks) {
                    frame.at = start + Duration::from_millis(*time as u64);
                }
                let _ = p.point_sentence(start, &line, &session.marks);
                assert!(p.live.talk.joints.is_empty(), "{line}");
            }
            assert!(!session.failed);
            assert!(p.live.talk.joints.is_empty());
            assert_eq!(p.doc, before);
        }
        Ok(())
    }
}
