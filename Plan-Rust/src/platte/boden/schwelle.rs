//! Bündiger Belagswechsel an der Tür. Modellwahl nur lokal, Zuschnitt in Rust.
use super::*;
use crate::{app::Plan, kern::Item, lokal::Backend};
use eframe::egui::{self, Context, Ui};
use serde::{Deserialize, Serialize};
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc,
    },
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub(crate) enum Profile {
    Cork,
    Steel,
    Brass,
}
impl Profile {
    pub fn title(self) -> &'static str {
        match self {
            Self::Cork => "Korkstreifen 10 mm",
            Self::Steel => "Edelstahlprofil 20 mm",
            Self::Brass => "Messingprofil 20 mm",
        }
    }
    fn width(self) -> f64 {
        if self == Self::Cork {
            0.01
        } else {
            0.02
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub(crate) struct Record {
    pub kind: Profile,
    host: u32,
    ai: bool,
    check: String,
}
impl Record {
    pub fn strip(&self, o: &Item) -> [Pt; 4] {
        let u = (o.b - o.a) * (self.kind.width() * 0.5 / o.a.dist(o.b));
        let n = Pt::new(-u.y, u.x);
        [o.a + n, o.b + n, o.b - n, o.a - n]
    }
}
pub(crate) fn installed<'a>(
    d: &'a Doc,
    b: &'a Book,
) -> impl Iterator<Item = (&'a Item, &'a Record)> {
    d.items
        .iter()
        .filter(|o| o.kind == Kind::Door && o.sill.abs() < EPS && o.a.dist(o.b) > EPS)
        .filter_map(|o| {
            b.thresholds
                .get(&o.id)
                .filter(|r| r.host == o.host)
                .map(|r| (o, r))
        })
}

#[derive(Clone, PartialEq)]
struct Scope {
    project: String,
    key: String,
    level: usize,
    door: Item,
    wall: Item,
    finishes: [String; 2],
    top: f64,
    prior: Option<Record>,
}
impl Scope {
    fn read(p: &Plan, wall: u32) -> Result<Self, String> {
        let b = &p.book;
        let d = b.plan(&p.doc, wall);
        let w = d
            .items
            .iter()
            .find(|i| i.id == wall && i.kind == Kind::Wall)
            .ok_or("Wand fehlt.")?;
        let doors = d
            .items
            .iter()
            .filter(|i| i.host == wall && i.kind == Kind::Door)
            .collect::<Vec<_>>();
        let &[o] = doors.as_slice() else {
            return Err("Wand mit genau einer Tür wählen.".into());
        };
        if o.sill.abs() > EPS
            || w.thick < 0.03
            || !b.walls.get(&wall).is_some_and(|s| s.partition())
        {
            return Err("Raumhohe Trennwand mit bodengleichem Durchgang wählen.".into());
        }
        let level = b.level(wall);
        let plate = &b
            .house
            .as_ref()
            .and_then(|h| h.levels.get(level))
            .ok_or("Geschoss fehlt.")?
            .plate;
        if plate.finish <= EPS {
            return Err("Belagstärke im Geschoss fehlt.".into());
        }
        let rooms = crate::raeume::erkennen(d);
        let stamps = crate::raumdaten::stamps(b, level, &rooms);
        let mut sides = Vec::new();
        let delta = o.b - o.a;
        let n = Pt::new(-delta.y, delta.x) * ((w.thick * 0.5 + 0.005) / o.a.dist(o.b));
        let mid = (o.a + o.b) * 0.5;
        for pos in [mid + n, mid - n] {
            let (_, s) = rooms
                .iter()
                .zip(&stamps)
                .find(|(r, _)| {
                    r.innen
                        && r.waende.contains(&wall)
                        && crate::platte::contains_point(&r.achsen, pos)
                })
                .ok_or("Angrenzenden Raum prüfen.")?;
            if !s.custom || s.info.finish.is_empty() || s.info.offset.abs() > EPS {
                return Err("Beide Raumbeläge auf gemeinsamer Fertighöhe angeben.".into());
            }
            sides.push(s.info.finish.clone());
        }
        if sides[0] == sides[1] {
            return Err("Beide Räume haben denselben Belag.".into());
        }
        Ok(Self {
            project: b.meta.uid.clone(),
            key: b.identity.key(&format!("item/{}", o.id)),
            level,
            door: o.clone(),
            wall: w.clone(),
            finishes: [sides.remove(0), sides.remove(0)],
            top: plate.finish,
            prior: b.thresholds.get(&o.id).cloned(),
        })
    }
    fn length(&self) -> f64 {
        self.door.a.dist(self.door.b)
    }
    fn message(&self, r: &Record) -> String {
        format!(
            "Tür #{} · {} ↔ {} · {} · {:.0} mm lang · {:.4} m² · {}",
            self.door.id,
            self.finishes[0],
            self.finishes[1],
            r.kind.title(),
            self.length() * 1000.,
            self.length() * r.kind.width(),
            r.check
        )
    }
}

struct Pending {
    scope: Scope,
    stop: Arc<AtomicBool>,
    started: Instant,
    rx: mpsc::Receiver<Result<(Arc<Backend>, Record), String>>,
}
impl Drop for Pending {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release)
    }
}
#[derive(Default)]
pub(crate) struct Agent {
    pending: Option<Pending>,
    follow: Option<Scope>,
}
impl Agent {
    pub fn cancel(&mut self) {
        self.pending = None;
        self.follow = None;
    }
}

fn ask(local: &Backend, s: &Scope, stop: &AtomicBool) -> Result<Record, String> {
    use serde_json::json;
    let (port, mut model) = local.connection();
    let deadline = Instant::now() + Duration::from_secs(150);
    let send = |data| crate::agent::http_abortable(port, data, deadline, Some(stop));
    if model.is_empty() {
        model = send(None)?["data"][0]["id"]
            .as_str()
            .ok_or("Lokales Modell fehlt.")?
            .into()
    }
    let category = |v: &str| match v.to_lowercase().as_str() {
        "parkett" | "eichenparkett" => "Parkett",
        "feinsteinzeug" | "fliesen" => "Keramik",
        "naturstein" => "Naturstein",
        "beton" => "Beton",
        _ => "unbekannt",
    };
    let floors = s.finishes.each_ref().map(|name| category(name));
    if floors.contains(&"unbekannt") {
        return Err("Unbekannter Belag. Übergang manuell wählen.".into());
    }
    let input = json!({"belaege":floors,"laenge_mm":(s.length()*1000.).round(),"belag_mm":(s.top*1000.).round()});
    let schema = json!({"type":"object","properties":{"profil":{"type":"string","enum":["Cork","Steel","Brass","Offen"]},"pruefung":{"type":"string","enum":["Bewegung","Kanten","Feuchte"]}},"required":["profil","pruefung"],"additionalProperties":false});
    let body = json!({"model":model,"temperature":0.0,"max_tokens":90,"stream":false,"response_format":{"type":"json_schema","json_schema":{"name":"Uebergang","strict":true,"schema":schema}},
        "messages":[{"role":"system","content":"Wähle für eine bodengleiche Innentür im Wohnhaus ein Übergangsdetail nach den beiden Belägen. Cork = Korkstreifen 10 mm für sichtbare elastische Trennung, Steel = Edelstahlprofil 20 mm für neutralen Kantenschutz, Brass = Messingprofil 20 mm als warmer Akzent. Bei unzureichender Grundlage Offen. Nenne den wichtigsten Prüfpunkt. Entwurf ohne Ausführungsfreigabe."},{"role":"user","content":input.to_string()}]});
    let response = send(Some(&body))?;
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Choice {
        profil: String,
        pruefung: String,
    }
    let choice: Choice = serde_json::from_str(
        response["choices"][0]["message"]["content"]
            .as_str()
            .ok_or("Keine Profilwahl.")?,
    )
    .map_err(|_| "Ungültige lokale Profilwahl.")?;
    let kind = match choice.profil.as_str() {
        "Cork" => Profile::Cork,
        "Steel" => Profile::Steel,
        "Brass" => Profile::Brass,
        _ => return Err("Profilwahl offen. Beläge und Untergrund prüfen.".into()),
    };
    let check = match choice.pruefung.as_str() {
        "Bewegung" => "Bewegungsfuge prüfen",
        "Kanten" => "Kantenschutz prüfen",
        "Feuchte" => "Feuchtebeanspruchung prüfen",
        _ => return Err("Unbekannter Prüfpunkt.".into()),
    };
    Ok(Record {
        kind,
        host: s.wall.id,
        ai: true,
        check: check.into(),
    })
}

impl Plan {
    fn apply_strip(&mut self, s: &Scope, value: Option<Record>) -> Result<String, String> {
        if Scope::read(self, s.wall.id)? != *s {
            return Err("Tür oder Belag geändert. Späte Antwort verworfen.".into());
        }
        if self.proposal.is_some()
            || self.drag.is_some()
            || self.group_active()
            || self.anchor.is_some()
        {
            return Err("Zeichenschritt aktiv.".into());
        }
        let mut b = self.book.clone();
        let msg = if let Some(r) = value {
            let msg = s.message(&r);
            b.thresholds.insert(s.door.id, r);
            msg
        } else {
            b.thresholds.remove(&s.door.id);
            format!("Tür #{} · Profil entfernt", s.door.id)
        };
        if b.thresholds != self.book.thresholds {
            self.try_commit_all(self.doc.clone(), b, false)?;
        }
        Ok(msg)
    }
    pub(crate) fn threshold_manual(&mut self, kind: Option<Profile>) -> Result<String, String> {
        let s = Scope::read(self, self.section_wall().ok_or("Türwand wählen.")?.id)?;
        self.threshold.cancel();
        self.apply_strip(
            &s,
            kind.map(|kind| Record {
                kind,
                host: s.wall.id,
                ai: false,
                check: "Handentwurf · Anschluss prüfen".into(),
            }),
        )
    }
    pub(crate) fn threshold_request(&mut self) -> Result<String, String> {
        let wall = self.section_wall().ok_or("Türwand wählen.")?.id;
        self.start_threshold(Scope::read(self, wall)?)
    }
    fn start_threshold(&mut self, s: Scope) -> Result<String, String> {
        if !crate::lokal::available() {
            return Err("Lokales Sprachmodell fehlt. Profil manuell wählen.".into());
        }
        let stop = Arc::new(AtomicBool::new(false));
        let abort = stop.clone();
        let local = self.server.clone();
        let work = s.clone();
        let (tx, rx) = mpsc::channel();
        std::thread::Builder::new()
            .name("Türübergang lokal".into())
            .spawn(move || {
                let run = || {
                    let backend = match local {
                        Some(b) => b,
                        None => Arc::new(Backend::launch_while(|| !abort.load(Ordering::Acquire))?),
                    };
                    let r = ask(&backend, &work, &abort)?;
                    Ok((backend, r))
                };
                let _ = tx.send(run());
            })
            .map_err(|e| e.to_string())?;
        let msg = format!("Lokale KI · Tür #{} · Belagswechsel in Arbeit", s.door.id);
        self.threshold.follow = Some(s.clone());
        self.threshold.pending = Some(Pending {
            scope: s,
            stop,
            started: Instant::now(),
            rx,
        });
        Ok(msg)
    }
    pub(crate) fn follow_threshold(&mut self, ix: usize) {
        let Some(old) = self.threshold.follow.as_ref() else {
            return;
        };
        if self.book.level(old.wall.id) != ix {
            return;
        }
        let Ok(next) = Scope::read(self, old.wall.id) else {
            self.threshold.cancel();
            return;
        };
        if old.key != next.key || old.project != next.project || old.prior != next.prior {
            self.threshold.cancel();
            return;
        }
        if old == &next {
            return;
        }
        if let Err(e) = self.start_threshold(next) {
            self.threshold.cancel();
            self.note(e, true)
        }
    }
    pub(crate) fn watch_threshold(&mut self, c: &Context) {
        let Some(job) = self.threshold.pending.as_ref() else {
            return;
        };
        if self.book.meta.uid!=job.scope.project{
            self.threshold.cancel();
            return
        }
        c.request_repaint_after(Duration::from_millis(180));
        let mut cancel = false;
        egui::TopBottomPanel::bottom("Belagswechsel").show(c, |ui| {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(format!(
                    "Lokale KI · Tür #{} · Belagswechsel · {} s",
                    job.scope.door.id,
                    job.started.elapsed().as_secs()
                ));
                cancel = ui.small_button("Stoppen").clicked();
            });
        });
        if cancel {
            self.threshold.cancel();
            return;
        }
        if self.drag.is_some()
            || self.anchor.is_some()
            || self.group_active()
            || self.proposal.is_some()
            || self.section.panes.placing()
        {
            return;
        }
        let result = match job.rx.try_recv() {
            Err(mpsc::TryRecvError::Empty) => return,
            Err(_) => Err("Lokale Detailarbeit abgebrochen.".into()),
            Ok(r) => r,
        };
        let job = self.threshold.pending.take().unwrap();
        let result = result.and_then(|(server, record)| {
            if self.server.is_none() {
                self.server = Some(server)
            }
            let msg = self.apply_strip(&job.scope, Some(record.clone()))?;
            if let Some(s) = self.threshold.follow.as_mut() {
                s.prior = Some(record)
            }
            Ok(msg)
        });
        match result {
            Ok(msg) => self.note(format!("Lokale KI · {msg} · Strg+Z"), false),
            Err(e) => {
                self.threshold.cancel();
                self.note(e, true)
            }
        }
    }
    pub(crate) fn threshold_menu(&mut self, ui: &mut Ui, w: &Item) {
        let Some(o) = self
            .doc
            .items
            .iter()
            .find(|i| i.kind == Kind::Door && i.host == w.id)
        else {
            return;
        };
        let id = o.id;
        ui.menu_button("Bodenübergang",|ui|{
            let current=self.book.thresholds.get(&id).cloned();
            if let Some(r)=&current{ui.small(format!("{} · {}",if r.ai{"Lokale KI"}else{"Manuell"},r.check));}
            let mut action=None;
            for k in [Profile::Cork,Profile::Steel,Profile::Brass]{
                if ui.selectable_label(current.as_ref().is_some_and(|r|r.kind==k),k.title()).clicked(){action=Some(self.threshold_manual(Some(k)))}
            }
            if current.is_some()&&ui.button("Profil entfernen").clicked(){action=Some(self.threshold_manual(None))}
            ui.separator();
            if self.threshold.follow.as_ref().is_some_and(|s|s.wall.id==w.id){
                if ui.button("Automatik stoppen").clicked(){self.threshold.cancel();ui.close_menu()}
            }else if ui.button("Lokale KI mitführen").on_hover_text("Profil jetzt und bei Änderungen dieser Tür automatisch einarbeiten. Rückgängig mit Strg+Z.").clicked(){action=Some(self.threshold_request())}
            if let Some(result)=action{match result{Ok(msg)=>self.note(msg,false),Err(e)=>self.note(e,true)}ui.close_menu()}
        });
    }
}

#[test]
fn hanghaus_bodenprofil_durchgehend() -> Result<(), String> {
    let c = Context::default();
    let mut p = Plan::new(&c);
    p.kitchen_wall_case()?;
    p.kitchen_door(900)?;
    let initial = Scope::read(&p, 9)?;
    let verify = |d: &Doc, b: &Book, k: Profile| -> Result<(), String> {
        let h = b.house.as_ref().unwrap();
        let plan = h.doc(d, 1);
        let l = layout(plan, b, &h.levels[1].plate, h.stair(0).map(|s| s.hole()))
            .ok_or("Zuschnitt fehlt.")?;
        let parts = belag::split(plan, b, 1, &l.floor).ok_or("Flächenaufteilung fehlt.")?;
        let field = parts
            .iter()
            .find(|f| f.name == k.title())
            .ok_or("Profil fehlt.")?;
        assert!((field.field.area() - 0.90 * k.width()).abs() < 1e-6);
        assert!((parts.iter().map(|p| p.field.area()).sum::<f64>() - l.floor.area()).abs() < 1e-6);
        Ok(())
    };
    for k in [Profile::Cork, Profile::Brass, Profile::Steel] {
        p.threshold_manual(Some(k))?;
        verify(&p.doc, &p.book, k)?;
    }
    let stale = Scope::read(&p, 9)?;
    assert!(
        p.execute(&[crate::kern::Op::Move {
            id: 9,
            dx: 0.4,
            dy: 0.
        }]),
        "{:?}",
        p.notice
    );
    assert!(p.apply_strip(&stale, None).is_err());
    verify(&p.doc, &p.book, Profile::Steel)?;
    let path = std::env::temp_dir().join(format!("{}.kplan", crate::ausgabe::uid()));
    crate::modellkern::save(&path, &p.doc, &p.book, None)?;
    let loaded = crate::modellkern::load(&path);
    std::fs::remove_file(path).map_err(|e| e.to_string())?;
    let (doc, book, _) = loaded?;
    verify(&doc, &book, Profile::Steel)?;
    p.history(false);
    p.history(false);
    verify(&p.doc, &p.book, Profile::Brass)?;
    if std::env::var_os("KIONOV_TEST_BODEN_KI").is_some() {
        p.threshold_request()?;
        let t = Instant::now();
        while p.threshold.pending.is_some() && t.elapsed() < Duration::from_secs(280) {
            let _ = c.run(Default::default(), |c| p.watch_threshold(c));
            std::thread::sleep(Duration::from_millis(100));
        }
        let r = p.book.thresholds.get(&initial.door.id).unwrap();
        assert!(r.ai, "{:?}", p.notice);
        println!("Lokales Modell {:?} nach {:?}", r, t.elapsed());
        verify(&p.doc, &p.book, r.kind)?;
        p.history(false);
        verify(&p.doc, &p.book, Profile::Brass)?;
    }
    Ok(())
}
