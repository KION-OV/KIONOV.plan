//! Eine Sitzung bindet eine Geschoss- oder Dachplatte unabhängig vom aktiven Grundriss.
use super::*;
use crate::{
    ebenen::{revise_layers, Edit},
    gebaeude::Plate,
};

#[derive(PartialEq, Debug, Clone, Copy)]
pub(super) struct Change(pub(super) [Option<u16>; 4]);

pub(super) enum Above {
    Set(u16),
    Undo,
}

pub(super) fn above_command(action: &str) -> R<Option<Above>> {
    if matches!(action, "platte darüber zurück" | "annulla soletta superiore") {
        return Ok(Some(Above::Undo));
    }
    let normalized = action.replace(',', " ");
    let words = normalized.split_whitespace().collect::<Vec<_>>().join(" ");
    for (prefix, suffix) in [
        ("rohplatte darüber ", " bodenhöhe fest"),
        ("soletta sopra ", " quota fissa"),
    ] {
        if let Some(value) = words.strip_prefix(prefix) {
            let mm = value.strip_suffix(suffix).and_then(direkt::mm)
                .ok_or("Rohplatte darüber 24 cm Bodenhöhe fest · Soletta sopra 24 cm quota fissa")?;
            return Ok(Some(Above::Set(mm)));
        }
    }
    Ok(None)
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Answer {
    antwort: String,
    rohplatte_mm: Option<u16>,
    estrich_mm: Option<u16>,
    belag_mm: Option<u16>,
    trittschall_mm: Option<u16>,
}
pub(super) fn decode_plate(text: &str) -> R<Message> {
    let a: Answer = serde_json::from_str(text.trim()).map_err(|_| "Ungültiger Plattenauftrag.")?;
    if a.antwort.trim().is_empty() || a.antwort.chars().count() > 2400 {
        return Err("Ungültige Antwort.".into());
    }
    let values = [a.rohplatte_mm, a.estrich_mm, a.belag_mm, a.trittschall_mm];
    Ok(Message {
        antwort: a.antwort,
        action: Action {
            slab: values.iter().any(Option::is_some).then_some(Change(values)),
            ..Default::default()
        },
    })
}

#[derive(Clone, PartialEq)]
struct Binding {
    ix: usize,
    roof: bool,
    key: String,
    plate: Plate,
    levels: Vec<(String, f64, f64)>,
    stairs: Vec<crate::treppe::Stair>,
    cap: f64,
    lower_walls: Option<Vec<crate::kern::Item>>,
    height_links: Vec<(u32, u32, bool)>,
}
impl Binding {
    fn read(p: &Plan, ix: usize, roof: bool, fixed: bool) -> R<Self> {
        let h = p.book.house.as_ref().ok_or("Gebäude fehlt.")?;
        let f = h.levels.get(ix).ok_or("Geschoss fehlt.")?;
        let key = if roof {
            "roof-slab".to_string()
        } else {
            format!("slab/{ix}")
        };
        let lower_walls = if fixed {
            if roof || ix == 0 { return Err("Geschossdecke wählen.".into()); }
            Some(h.doc(&p.doc, ix - 1).items.iter()
                .filter(|w| w.kind == Kind::Wall).cloned().collect::<Vec<_>>())
        } else { None };
        Ok(Self {
            ix,
            roof,
            key: p.book.identity.key(&key),
            plate: if roof {
                h.roof.clone()
            } else {
                f.plate.clone()
            },
            levels: (0..h.levels.len())
                .map(|i| {
                    (
                        p.book.identity.key(&format!("storey/{i}")),
                        h.z(i),
                        h.levels[i].clear,
                    )
                })
                .collect(),
            stairs: h.stairs.clone(),
            cap: h.top(),
            height_links: p.book.types.height_links(lower_walls.as_deref().unwrap_or_default()),
            lower_walls,
        })
    }
    fn changed(&self, Change([slab, screed, top, impact]): Change) -> R<Plate> {
        if self.roof && (screed.is_some() || top.is_some() || impact.is_some()) {
            return Err("Dachplatte ohne Bodenaufbau.".into());
        }
        let mut next = self.plate.clone();
        let m = |v: u16| f64::from(v) / 1000.;
        if let Some(v) = slab {
            next.slab = m(v);
        }
        if screed.is_some() || top.is_some() || impact.is_some() {
            let rest = next.finish - next.screed - next.top;
            next.screed = screed.map_or(next.screed, m);
            next.top = top.map_or(next.top, m);
            next.finish = next.top + next.screed + impact.map_or(rest, m);
        }
        Ok(next)
    }
}
pub(super) struct Session {
    bound: Binding,
    undo: Vec<Binding>,
    name: String,
}
impl Session {
    fn new(p: &Plan, roof: bool, fixed: bool) -> R<Self> {
        let ix = p.book.index();
        let name = if roof {
            "Dachplatte".to_string()
        } else {
            format!("Platte · {}", p.book.level_name(ix))
        };
        Ok(Self {
            bound: Binding::read(p, ix, roof, fixed)?,
            undo: vec![],
            name,
        })
    }
    pub(super) fn label(&self) -> String {
        format!("{} fixiert{}", self.name, if self.bound.lower_walls.is_some() { " · OK FFB fest" } else { "" })
    }
    pub(super) fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    pub(super) fn context(&self) -> serde_json::Value {
        let d = &self.bound.plate;
        let mm = |v: f64| (v * 1e6).round() / 1000.;
        json!({"dachplatte":self.bound.roof,"rohplatte_mm":mm(d.slab),"estrich_mm":mm(d.screed),"belag_mm":mm(d.top),"trittschall_mm":mm(d.finish-d.screed-d.top)})
    }
    pub(super) fn check(&self, p: &Plan) -> R<()> {
        if p.proposal.is_some()
            || p.job.is_some()
            || p.bau.inputs.is_some()
            || p.plate_draft_dirty()
            || Binding::read(p, self.bound.ix, self.bound.roof, self.bound.lower_walls.is_some())? != self.bound
        {
            return Err(
                "Konflikt bei Platte, Höhen oder Treppe. Aufbau prüfen und neu binden.".into(),
            );
        }
        Ok(())
    }
}
impl Plan {
    /// Die Wand bleibt das Gesprächsthema. Die Platte ergibt sich aus
    /// ihrem Geschoss, auch wenn gerade ein anderer Grundriss aktiv ist.
    pub(super) fn edit_above(&mut self, command: Above) -> R<()> {
        let target = self.live.target.as_ref().ok_or("Bitte zuerst eine Wand binden.")?;
        self.check_wall_target(target)?;
        let selected = target.selection();
        let ix = self.book.level(target.base.wall) + 1;
        let undo = matches!(command, Above::Undo);
        let (session, plate) = match command {
            Above::Set(mm) => {
                let bound = Binding::read(self, ix, false, true)?;
                let plate = bound.changed(Change([Some(mm), None, None, None]))?;
                let session = Session {
                    bound, undo: vec![], name: format!("Platte · {} · OK FFB fest", self.book.level_name(ix)),
                };
                (session, plate)
            }
            Above::Undo => {
                let (_, saved) = self.live.talk.above.last().ok_or("Keine Plattenänderung.")?;
                if saved.bound.ix != ix { return Err("Für die Rücknahme eine Wand unter der zuletzt geänderten Platte binden.".into()); }
                let old = saved.undo.last().ok_or("Keine Plattenänderung.")?.clone();
                let session = Session {bound:saved.bound.clone(), undo:vec![old.clone()], name:saved.name.clone()};
                (session, old.plate)
            }
        };
        let prev = session.bound.plate.slab;
        self.live.talk.slab = Some(session);
        let result = self.install_slab(&plate, undo);
        let session = self.live.talk.slab.take().unwrap();
        let report = result?;
        let talk = &mut self.live.talk;
        if undo {
            talk.above.pop();
        } else if session.can_undo() {
            if talk.above.len() >= 32 { talk.above.remove(0); }
            talk.above.push((self.revision.epoch(),Box::new(session)));
        }
        talk.clear_dialog();
        let reply = if talk.italian {
            format!("Soletta da {:.0} a {:.0} millimetri. Quota del pavimento invariata.",prev*1000.,plate.slab*1000.)
        } else {
            format!("Rohplatte von {:.0} auf {:.0} Millimeter. Fertigfußboden unverändert.",prev*1000.,plate.slab*1000.)
        };
        // Nach erfolgreichem Commit nie einen zweiten Auftrag auslösen,
        // falls die nachgelagerte Wandprüfung nicht verfügbar ist.
        self.live.target = Target::read(self,selected).ok();
        if let Err(e) = self.inspect_bound_wall() { self.live.talk.note(e); }
        let t = &mut self.live.talk;
        t.note(format!("{reply}{report}"));
        t.route_reply = Some(reply);
        t.reply_due = t.auto_speak && self.live.mic.is_some();
        Ok(())
    }

    pub(crate) fn slab_talk(&self) -> bool {
        self.live.talk.slab.is_some()
    }
    pub(crate) fn start_slab_talk(&mut self, roof: bool, fixed: bool) -> R<()> {
        if self.talking()
            || self.live.mic.is_some()
            || self.live.rx.is_some()
            || self.live.preview.is_some()
            || !self.live.steps.is_empty()
            || !self.live.input.trim().is_empty()
        {
            return Err("Zuerst laufende Begleitung abschließen.".into());
        }
        let s = Session::new(self, roof, fixed)?;
        s.check(self)?;
        self.begin_talk(false);
        if !self.talking() {
            return Err(self.live.error.clone());
        }
        self.live.target = None;
        self.live.open = true;
        self.live.talk.slab = Some(s);
        Ok(())
    }
    fn install_slab(&mut self, plate: &Plate, undo: bool) -> R<String> {
        let s = self
            .live
            .talk
            .slab
            .as_ref()
            .ok_or("Keine Platte gebunden.")?;
        s.check(self)?;
        let b = s.bound.clone();
        let context = s.context();
        if *plate == b.plate {
            return Ok(" · Aufbau unverändert".into());
        }
        let mut doc = self.doc.clone();
        let mut book = self.book.clone();
        let h = book.house.as_mut().unwrap();
        let active = h.active;
        h.switch(&mut doc, b.ix);
        let mut edit = Edit::from(h);
        let layers = if b.roof {
            edit.roof = plate.slab;
            None
        } else {
            edit.thick = plate.slab;
            Some([
                plate.top,
                plate.screed,
                plate.finish - plate.top - plate.screed,
            ])
        };
        let fixed = b.lower_walls.is_some();
        let mut r = revise_layers(&doc, &book, &edit, layers, fixed)?;
        let next = r.book.house.as_mut().unwrap();
        if !b.roof {
            next.levels[b.ix].plate.finish = plate.finish;
        }
        next.switch(&mut r.doc, active);
        next.check(&r.doc)?;
        if fixed && undo {
            let saved = s.undo.last().ok_or("Keine Plattenänderung.")?;
            r.book.types.restore_height_links(&saved.height_links)?;
            r.book.types.validate(&r.doc, Some(next))?;
        }
        if r.doc != self.doc && !(fixed && active + 1 == b.ix) {
            return Err("Aktiver Grundriss hat sich geändert.".into());
        }
        let visible = self.plate_highlight(
            b.ix,
            if b.roof {
                crate::schnittbild::Pick::Roof
            } else {
                crate::schnittbild::Pick::Plate
            },
        );
        self.try_commit_all(r.doc, r.book, true)?;
        if visible {
            self.reselect_plate(b.roof, fixed);
        }
        let current = Binding::read(self, b.ix, b.roof, fixed)?;
        let s = self.live.talk.slab.as_mut().unwrap();
        if undo {
            s.undo.pop();
        } else {
            if s.undo.len() >= 32 {
                s.undo.remove(0);
            }
            s.undo.push(b);
        }
        s.bound = current;
        let after = s.context();
        let mut lines = vec![s.name.clone()];
        for (field, label) in [
            ("rohplatte_mm", "Rohplatte"),
            ("belag_mm", "Belag"),
            ("estrich_mm", "Estrich"),
            ("trittschall_mm", "Trittschall"),
        ] {
            if context[field] != after[field] {
                lines.push(format!("{label} {} → {} mm", context[field], after[field]));
            }
        }
        lines.extend(r.follows);
        Ok(format!(" · {}", lines.join(" · ")))
    }
    pub(super) fn change_slab(&mut self, c: Change) -> R<String> {
        let plate = self
            .live
            .talk
            .slab
            .as_ref()
            .ok_or("Keine Platte gebunden.")?
            .bound
            .changed(c)?;
        self.install_slab(&plate, false)
    }
    pub(super) fn undo_slab(&mut self) -> R<()> {
        if self.live.talk.job.is_some() {
            return Err("Auftrag läuft.".into());
        }
        let old = self
            .live
            .talk
            .slab
            .as_ref()
            .and_then(|s| s.undo.last())
            .ok_or("Keine Plattenänderung.")?
            .plate
            .clone();
        let report = self.install_slab(&old, true)?;
        self.live.talk.note(format!("Zurückgenommen{report}"));
        self.live.talk.clear_dialog();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lintel_serial_wall_slab_follow_up() -> R<()> {
        let c = Context::default();
        let mut p = Plan::new(&c);
        p.service_sample(&c)?;
        let id=p.live.target.as_ref().unwrap().base.wall;
        let old=p.book.house.clone();
        assert!(p.switch_floor(2));
        p.tool(Tool::Draw(Kind::Line));
        p.place(Pt::new(1.,2.));
        p.place(Pt::new(2.,3.));
        let manual=p.doc.clone();
        p.live.talk.submit("Rohplatte darüber 24 cm, Bodenhöhe fest.".into());
        p.live.talk.submit("Sturz 250 mm Auflager 160 mm".into());
        p.tick_talk(&c)?;
        assert_eq!(p.live.talk.above.len(),1);
        assert_eq!(p.live.target.as_ref().unwrap().base.wall,id);
        assert_eq!(p.book.house.as_ref().unwrap().levels[2].plate.slab,0.24);
        assert!(p.live.talk.readback().unwrap().contains("240 Millimeter"));
        p.tick_talk(&c)?;
        assert!(p.live.talk.queue.is_empty());
        p.undo_package()?;
        assert_eq!(p.book.house.as_ref().unwrap().levels[2].plate.slab,0.24);
        p.undo_package()?;
        assert_eq!(p.book.house.as_ref().unwrap().levels[2].plate,old.as_ref().unwrap().levels[2].plate);
        assert_eq!(p.doc,manual);
        p.live.talk.italian=true;
        p.live.talk.submit("Soletta sopra 25 cm quota fissa".into());
        p.tick_talk(&c)?;
        assert!(p.live.talk.readback().unwrap().contains("250 millimetri"));
        p.live.talk.submit("Annulla soletta superiore".into());
        p.tick_talk(&c)?;
        assert_eq!(p.doc,manual);
        assert!(p.live.talk.above.is_empty());
        assert!(above_command("rohplatte darüber 240 mm").is_err());
        assert!(above_command("soletta sopra 22,5 cm quota fissa").is_err());
        assert!(above_command("nicht rohplatte darüber 26 cm bodenhöhe fest")?.is_none());
        Ok(())
    }

    #[test]
    fn lintel_slab_preview_change_and_undo() -> R<()> {
        let c = Context::default();
        let mut p = Plan::new(&c);
        p.service_sample(&c)?;
        let wall = p.live.target.as_ref().unwrap().base.wall;
        let door = p.doc.items.iter().find(|i|i.host==wall && i.kind==Kind::Door).unwrap().id;
        p.set_lintel(door, Some([870,150]))?;
        assert!(p.switch_floor(2));
        p.live.talk.slab = Some(Session::new(&p, false, true)?);
        let upper = p.doc.clone();
        let before = p.book.clone();
        let house = before.house.as_ref().unwrap();
        let plate = &house.levels[2].plate;
        let layers = Some([plate.top, plate.screed, plate.finish - plate.top - plate.screed]);
        let mut edit = Edit::from(house);
        edit.thick += 0.04;
        let err = revise_layers(&p.doc,&p.book,&edit,layers,true).err().unwrap();
        assert!(err.contains(&format!("Tür #{door}")) && err.contains("10.0 mm"),"{err}");
        let bad = Change([Some(260),None,None,None]);
        assert!(p.change_slab(bad).unwrap_err().contains("10.0 mm"));
        assert_eq!(p.book,before);
        assert_eq!(p.doc,upper);
        assert!(!p.live.talk.slab.as_ref().unwrap().can_undo());
        let report=p.change_slab(Change([Some(240),None,None,None]))?;
        assert!(report.contains("30.0 → 10.0 mm"),"{report}");
        assert_eq!(p.doc,upper);
        assert_eq!(p.book.walls[&wall].lintel_for(door),Some([870,150]));
        assert!((house.z(2)-p.book.house.as_ref().unwrap().z(2)).abs()<1e-8);
        p.undo_slab()?;
        assert_eq!(p.doc,upper);
        assert_eq!(p.book.house,before.house);
        Ok(())
    }

    #[test]
    fn moving_bearing_wall_cannot_lose_unchanged_ceiling() -> R<()> {
        let c = Context::default();
        let mut p = Plan::new(&c);
        p.service_sample(&c)?;
        let wall=p.live.target.as_ref().unwrap().base.wall;
        let mut d=p.doc.clone();
        let original=d.clone();
        let book=p.book.clone();
        for item in d.items.iter_mut().filter(|i|i.id==wall || i.host==wall) {
            item.a.y-=3.;
            item.b.y-=3.;
        }
        let err=p.try_commit_all(d,book.clone(),true).unwrap_err();
        assert!(err.contains(&format!("Wand #{wall} verliert")),"{err}");
        assert_eq!(p.book,book);
        assert_eq!(p.doc,original);
        Ok(())
    }

    #[test]
    fn lintel_head_rejects_lost_cover_and_manual_cut() -> R<()> {
        let c = Context::default();
        let mut p = Plan::new(&c);
        p.service_sample(&c)?;
        let wall = p.live.target.as_ref().unwrap().base.wall;
        let before = p.book.clone();
        let old = p.doc.clone();
        let mut d = old.clone();
        d.items.iter_mut().find(|i|i.id==wall).unwrap().height=2.25;
        let err=p.try_commit_all(d,before.clone(),true).unwrap_err();
        assert!(err.contains("50.0 mm"),"{err}");
        let mut b=before.clone();
        let ring=&mut b.house.as_mut().unwrap().levels[2].plate.outline;
        for pt in ring { pt.y += 2.; }
        let err=p.try_commit_all(old.clone(),b,true).unwrap_err();
        assert!(err.contains(&format!("Wand #{wall} verliert")),"{err}");
        assert_eq!(p.book,before);
        assert_eq!(p.doc,old);
        Ok(())
    }

    #[test]
    fn feste_hoehe_mit_eg_weiterarbeit() -> R<()> {
        let mut p = Plan::new(&Context::default());
        p.request_hill();
        p.split_section();
        assert!(p.switch_floor(2));
        p.live.talk.active = true;
        p.live.talk.slab = Some(Session::new(&p, false, true)?);
        assert!(p.switch_floor(1));
        p.tool(Tool::Draw(Kind::Line));
        p.place(Pt::new(1., 1.));
        p.place(Pt::new(3., 1.));
        let manual = p.doc.clone();
        let z = p.book.house.as_ref().unwrap().z(2);
        let types = p.book.types.clone();
        let change = Change([Some(240), Some(65), None, None]);
        p.change_slab(change)?;
        assert!((p.book.house.as_ref().unwrap().z(2) - z).abs() < 1e-8);
        assert_ne!(p.doc, manual);
        p.undo_slab()?;
        assert_eq!(p.doc, manual);
        assert_eq!(p.book.types, types);
        let wall = p.doc.items.iter_mut().find(|w| w.kind == Kind::Wall).unwrap();
        wall.height -= 0.1;
        assert!(p.change_slab(change).is_err());
        Ok(())
    }
    fn flow(live: bool) -> R<()> {
        let c = Context::default();
        let mut p = Plan::new(&c);
        p.request_hill();
        p.split_section();
        assert!(p.switch_floor(2));
        p.pick_plate(false);
        let before = p.book.house.as_ref().unwrap().levels[2].plate.clone();
        p.live.open = true;
        p.live.talk.active = true;
        p.live.talk.slab = Some(Session::new(&p, false, false)?);
        if live {
            p.live.talk.parallel = true;
            p.live.talk.account = Some(crate::konto::astra::test_account(&p.konto)?);
            p.live.talk.submit("Stelle die Rohplatte auf 24 cm und den Estrich auf 65 mm. Alles andere bleibt gleich.".into());
            p.tick_talk(&c)?;
        }
        assert!(p.switch_floor(1));
        p.tool(Tool::Draw(Kind::Line));
        p.place(Pt::new(1., 1.));
        p.place(Pt::new(3., 1.));
        let manual = p.doc.clone();
        let anchor = p.anchor;
        if live {
            let start = Instant::now();
            while p.live.talk.job.is_some() {
                p.tick_talk(&c)?;
                if start.elapsed().as_secs() > 180 {
                    return Err("Zeitlimit".into());
                }
                std::thread::sleep(std::time::Duration::from_millis(40));
            }
            println!("{:?}", p.live.talk.log);
        } else {
            assert!(p
                .change_slab(Change([Some(95), Some(70), None, None]))
                .is_err());
            assert_eq!(p.book.house.as_ref().unwrap().levels[2].plate, before);
            use super::super::tests::{pending, response};
            let reply = r#"{"antwort":"OK","rohplatte_mm":240,"estrich_mm":65}"#;
            for agree in [false, true] {
                if agree {
                    assert!(p.live.talk.paused);
                    assert_eq!(p.live.talk.queue.front().unwrap(),"Rohplatte 24 cm und Estrich 65 mm");
                    p.live.talk.resume();
                } else {
                    p.live.talk.submit("Rohplatte 24 cm und Estrich 65 mm".into());
                }
                let tx = pending(&mut p);
                tx.send((1, response(reply))).unwrap();
                p.tick_talk(&c)?;
                assert_eq!(p.book.house.as_ref().unwrap().levels[2].plate, before);
                tx.send((
                    0,
                    response(if agree {
                        reply
                    } else {
                        r#"{"antwort":"OK","rohplatte_mm":245,"estrich_mm":65}"#
                    }),
                ))
                .unwrap();
                if agree {
                    p.tick_talk(&c)?;
                    assert!(p
                        .live
                        .talk
                        .log
                        .back()
                        .unwrap()
                        .contains("Planung + Kontrolle"));
                } else {
                    let err = p.tick_talk(&c).unwrap_err();
                    assert!(err.contains("widersprechen") && err.contains("Rohplatte 245 mm / 240 mm"), "{err}");
                    p.live.talk.fail(err);
                    assert_eq!(p.book.house.as_ref().unwrap().levels[2].plate, before);
                }
            }
        }
        let after = &p.book.house.as_ref().unwrap().levels[2].plate;
        assert_eq!(after.slab, 0.24);
        assert_eq!(after.screed, 0.065);
        assert_eq!(after.top, before.top);
        assert_eq!(p.doc, manual);
        assert_eq!(p.anchor, anchor);
        assert_eq!(p.book.index(), 1);
        p.place(Pt::new(4., 2.));
        let newer = p.doc.clone();
        assert_ne!(newer, manual);
        p.live.talk.submit("Annulla l’ultima modifica IA".into());
        p.tick_talk(&c)?;
        assert_eq!(p.doc, newer);
        assert_eq!(p.book.house.as_ref().unwrap().levels[2].plate, before);
        p.change_slab(Change([Some(250), None, None, None]))?;
        p.book.house.as_mut().unwrap().levels[2].plate.slab = 0.23;
        assert!(p.undo_package().is_err());
        assert!(p
            .change_slab(Change([Some(260), None, None, None]))
            .is_err());
        assert_eq!(p.book.house.as_ref().unwrap().levels[2].plate.slab, 0.23);
        Ok(())
    }
    #[test]
    fn platte_weiterzeichnen_und_gezielt_zurueck() -> R<()> {
        flow(false)
    }
    #[test]
    #[ignore = "Echter paralleler Astra-Auftrag mit synthetischen Plattenmaßen"]
    fn live_platte_hang() -> R<()> {
        flow(true)
    }
}
