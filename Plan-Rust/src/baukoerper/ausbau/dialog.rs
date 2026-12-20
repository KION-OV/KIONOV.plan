use super::*;
use super::{dach::Roof, schichten::Layers};
use crate::app::TEAL;
use eframe::egui::{self, Color32, DragValue, Ui};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc, Arc,
};
struct Job {
    rx: mpsc::Receiver<R<(Layers, Layers)>>,
    stop: Arc<AtomicBool>,
}
impl Drop for Job {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release)
    }
}
struct Preview {
    book: Book,
    doc: Doc,
    notes: Vec<String>,
}
#[derive(Default)]
pub(crate) struct Editor {
    open: bool,
    tab: usize,
    enabled: [bool; 4],
    stairs: [f64; 5],
    pit: [f64; 2],
    roof: Roof,
    layers: Layers,
    brief: String,
    job: Option<Job>,
    agent: Option<(Layers, Layers)>,
    preview: Option<Box<Preview>>,
    msg: String,
    stamp: (u64, String, usize),
}
fn stamp(p: &Plan) -> (u64, String, usize) {
    (
        p.revision.epoch(),
        p.book.identity.part("storey", 0),
        p.book.index(),
    )
}
impl Editor {
    fn start(p: &Plan) -> Self {
        let b = &p.book;
        let h = b.house.as_ref().unwrap();
        let f = b.volumes.fit.as_ref();
        let mut roof = Roof::default();
        if let [v] = b.volumes.bodies.as_slice() {
            if let Some(a) = f.and_then(|f| f.attic.as_ref()) {
                roof = a.settings(h, v)
            }
        }
        Self {
            open: true,
            enabled: [
                h.stairs.is_empty(),
                b.site.can_pit(),
                f.and_then(|f| f.attic.as_ref()).is_none(),
                true,
            ],
            stairs: [1., 1.10, 2.1, 0., 0.],
            pit: [0.8, 2.],
            roof,
            layers: f.and_then(|f| f.layers).unwrap_or_default(),
            stamp: stamp(p),
            brief: "Wanddämmung 12 cm, Trittschall 4 cm und Dachdämmung 18 cm.".into(),
            ..Default::default()
        }
    }
    fn prepare(&self, p: &Plan) -> R<Preview> {
        p.floor_change_ready()?;
        if stamp(p) != self.stamp {
            return Err("Modell geändert. Ausbau erneut öffnen.".into());
        }
        let mut d = p.doc.clone();
        let mut b = p.book.clone();
        let mut notes = vec![];
        if self.enabled[0] {
            let [w, l, t, x, y] = self.stairs;
            notes.extend(flights(&d, &mut b, w, l, t, x, y)?);
        }
        if self.enabled[1] {
            let wall = b
                .volumes
                .bodies
                .first()
                .and_then(|v| v.gable)
                .ok_or("Wandstärke am Dachabschluss fehlt.")?;
            let (z, a, c) = b.site.pit(
                b.house.as_ref().ok_or("Keller fehlt.")?,
                self.pit[0],
                self.pit[1],
                wall,
            )?;
            notes.push(format!("Neue Baugrube · Sohle {z:.2} m · {a:.2} m² · Aushub {c:.2} m³ · Arbeitsraum {:.2} m · Böschungsbreite {:.2} m",self.pit[0],self.pit[1]));
        }
        if self.enabled[2] {
            notes.push(self.roof.build(&mut b)?);
        }
        if self.enabled[3] {
            notes.extend(self.layers.build(&d, &mut b)?);
        }
        if notes.is_empty() {
            return Err("Mindestens einen Bereich aktivieren.".into());
        }
        crate::bindungen::follow(&p.doc, &p.book, &mut d, &mut b)?;
        crate::identitaet::reconcile(&p.doc, &p.book, &d, &mut b);
        b.sync(&d);
        b = Plan::checked_identified(&p.doc, &p.book, &d, b)?;
        crate::detail::validate_geometry_edit(&d, &b)?;
        b.volumes.validate()?;
        crate::modellkern::BuildingModel::new(&d, &b)?;
        Ok(Preview {
            book: b,
            doc: d,
            notes,
        })
    }
    fn apply(&mut self, p: &mut Plan) -> R<()> {
        p.floor_change_ready()?;
        if self.stamp != stamp(p) {
            return Err("Stand geändert. Ausbau neu prüfen.".into());
        }
        let q = self.preview.take().ok_or("Vorschau fehlt.")?;
        p.commit_identified(q.doc, q.book, false)?;
        p.bau.cap = true;
        p.bau.inputs = None;
        p.perspective = true;
        p.fit = true;
        self.open = false;
        Ok(())
    }
    fn ai(&mut self, ui: &mut Ui, p: &Plan) {
        if let Some(j) = &self.job {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(160));
            match j.rx.try_recv() {
                Err(mpsc::TryRecvError::Empty) => {
                    if ui.button("Lokale Berechnung abbrechen").clicked() {
                        self.job = None
                    }
                    return;
                }
                r => {
                    self.job = None;
                    match r.unwrap_or_else(|_| Err("Lokaler Auftrag beendet.".into())) {
                        Ok(l) => self.agent = Some(l),
                        Err(e) => self.msg = e,
                    }
                }
            }
        }
        if let Some((raw, l)) = self.agent {
            ui.label(&self.brief);
            if raw != l {
                ui.colored_label(
                    TEAL,
                    format!(
                        "Modellantwort {}/{}/{} mm. Direkte Maßangaben hatten Vorrang.",
                        raw.wand, raw.tritt, raw.dach
                    ),
                );
            }
            ui.label(format!(
                "KI-Vorschlag in mm · Wand {} → {} · Trittschall {} → {} · Dach {} → {}",
                self.layers.wand, l.wand, self.layers.tritt, l.tritt, self.layers.dach, l.dach
            ));
            ui.horizontal(|ui| {
                if ui.button("In Eingaben übernehmen").clicked() {
                    self.layers = l;
                    self.agent = None;
                    self.preview = None;
                    self.enabled[3] = true;
                }
                if ui.button("Ablehnen").clicked() {
                    self.agent = None;
                }
            });
            return;
        }
        ui.label("Lokale KI · Nur Auftrag und Dickenbereiche, keine Bilder");
        ui.add(
            egui::TextEdit::multiline(&mut self.brief)
                .desired_rows(2)
                .desired_width(435.),
        );
        if ui.button("Schichtdicken vorschlagen").clicked() {
            let Some(v) = p.book.volumes.bodies.first() else {
                return;
            };
            let Some(h) = &p.book.house else { return };
            let a = &h.levels[0].plate;
            let brief = format!(
                "Zulässige Bereiche in mm: wand 40 bis {:.0}, tritt 10 bis {:.0}, dach 40 bis {:.0}. Auftrag: {}",
                v.gable.unwrap_or_default() * 1000.-125.,
                (a.finish - a.top) * 1000.-35.,
                v.depth * 1000.-35.,
                self.brief
            );
            let server = p.server.clone();
            let (tx, rx) = mpsc::channel();
            let stop = Arc::new(AtomicBool::new(false));
            self.job = Some(Job {
                rx,
                stop: stop.clone(),
            });
            self.msg.clear();
            std::thread::spawn(move || {
                let _ = tx.send(schichten::infer(server, &brief, &stop));
            });
        }
    }
}
fn field(ui: &mut Ui, label: &str, v: &mut f64) -> bool {
    ui.horizontal(|ui| {
        ui.add_sized([170., 20.], egui::Label::new(label));
        ui.add(DragValue::new(v).speed(0.01).fixed_decimals(2))
            .changed()
    })
    .inner
}
impl Editor {
    fn show(&mut self, ui: &mut Ui, p: &mut Plan) {
        ui.set_width(444.);
        if let Some(q) = &self.preview {
            ui.strong("Vorschau · gemeinsam rückgängig");
            ui.separator();
            for n in &q.notes {
                ui.label(n);
            }
            ui.separator();
            ui.label("Entwurf · Statik, Baugrubensicherung und Bauphysik offen.");
            ui.horizontal(|ui| {
                if ui.button("Korrigieren").clicked() {
                    self.preview = None;
                }
                if ui
                    .add(
                        egui::Button::new(
                            egui::RichText::new("Ausbau übernehmen").color(Color32::WHITE),
                        )
                        .fill(crate::app::HAUPT),
                    )
                    .clicked()
                {
                    if let Err(e) = self.apply(p) {
                        self.msg = e;
                        self.preview = None;
                    }
                }
                if ui.button("Verwerfen").clicked() {
                    self.open = false;
                }
            });
            return;
        }
        ui.horizontal(|ui| {
            for (i, label) in ["Treppe", "Baugrube", "Dach", "Schichten"]
                .iter()
                .enumerate()
            {
                ui.selectable_value(&mut self.tab, i, *label);
            }
        });
        ui.separator();
        let mut dirty = false;
        ui.horizontal(|ui| {
            for (i, name) in ["Läufe", "Grube", "Dach", "Anschlüsse"].iter().enumerate() {
                dirty |= ui.checkbox(&mut self.enabled[i], *name).changed();
            }
        });
        ui.separator();
        ui.add_enabled_ui(self.enabled[self.tab],|ui|{
 match self.tab{
 0=>{ui.strong("UG → EG → OG · zwei gegenläufige Treppen");
 for (n,v) in ["Laufbreite · m","Podesttiefe · m","Kopfhöhe min. · m","Versatz X · m","Versatz Y · m"].iter().zip(&mut self.stairs){dirty|=field(ui,n,v);}
 ui.label("Die Deckenöffnungen folgen den Stufen und der Kopfhöhe.");}
 1=>{dirty|=field(ui,"Arbeitsraum · m",&mut self.pit[0]);dirty|=field(ui,"Böschungsbreite · m",&mut self.pit[1]);ui.label("Ab Unterkante Kellerplatte bis zum vermessenen Gelände. Bestehende Erdarbeiten bleiben geschützt.");}
 2=>{let v=&mut self.roof;
 ui.horizontal(|ui|{
 for (name,k) in [("Sattel",0.5),("Asymmetrisch",0.4),("Pult",0.)]{dirty|=ui.selectable_value(&mut v.ridge,k,name).changed();}
 });
 dirty|=field(ui,"Neigung · °",&mut v.pitch);
 dirty|=ui.checkbox(&mut v.dormer,"Schleppgaube · 2,40 m tief").changed();
 if v.dormer{dirty|=field(ui,"Breite · m",&mut v.width);dirty|=field(ui,"Ab linker Wandachse · m",&mut v.offset);}
 dirty|=ui.checkbox(&mut v.light,"Dachfenster · 1,50 m tief").changed();
 if v.light{dirty|=field(ui,"Fensterbreite · m",&mut v.span);dirty|=field(ui,"Ab linker Wandachse · m",&mut v.window);}}
 _=>{ui.strong("Außenwand · Geschossdecke · Traufe");
 ui.horizontal(|ui|{for (name,v) in [("Wand",&mut self.layers.wand),("Trittschall",&mut self.layers.tritt),("Dach",&mut self.layers.dach)]{ui.label(name);dirty|=ui.add(DragValue::new(v).suffix(" mm")).changed();}});
 anschluss::diagram(ui,p,self.layers,self.enabled[2].then_some(self.roof.pitch));
 ui.label("Gesamtdicken bleiben gleich. Kern und Estrich vor Freigabe prüfen.");
 self.ai(ui,p);}
 }});
        if dirty {
            self.preview = None;
            self.msg.clear();
        }
        ui.separator();
        ui.horizontal(|ui| {
            if ui.button("Änderungen prüfen").clicked() {
                self.msg.clear();
                self.preview = None;
                match self.prepare(p) {
                    Ok(v) => self.preview = Some(Box::new(v)),
                    Err(e) => self.msg = e,
                }
            }
            if ui.button("Verwerfen").clicked() {
                self.open = false;
            }
        });
        if !self.msg.is_empty() {
            ui.colored_label(Color32::from_rgb(170, 59, 25), &self.msg);
        }
    }
}
impl Plan {
    pub(crate) fn ausbau_ui(&mut self, ui: &mut Ui, c: &egui::Context) {
        if !self
            .book
            .house
            .as_ref()
            .is_some_and(|h| h.levels.len() == 3 && h.datum.ground == 1)
            || !matches!(self.book.volumes.bodies.as_slice(), [v] if v.kind==Kind::Roof && v.gable.is_some() && v.angle==0. && v.ix(&self.book)==Some(2))
        {
            self.bau.ausbau = None;
            return;
        }
        let mut current = self.bau.ausbau.take();
        if ui
            .button(egui::RichText::new("Haus ausbauen").color(TEAL).strong())
            .clicked()
        {
            current = Some(Box::new(Editor::start(self)));
        }
        if let Some(mut e) = current.filter(|e| e.open && e.stamp == stamp(self)) {
            let mut open = true;
            egui::Window::new("Haus ausbauen · H1")
                .open(&mut open)
                .default_width(470.)
                .default_height(590.)
                .max_height((c.screen_rect().height() - 110.).max(250.))
                .vscroll(true)
                .show(c, |ui| e.show(ui, self));
            if open && e.open {
                self.bau.ausbau = Some(e);
            }
        }
    }
}
#[cfg(test)]
pub(crate) fn package(d: &Doc, b: &mut Book) -> R<()> {
    let mut p = Plan::new(&Default::default());
    p.doc = d.clone();
    p.book = b.clone();
    let mut e = Editor::start(&p);
    e.enabled = [false, false, true, true];
    e.roof.window = e.roof.offset;
    assert!(e.prepare(&p).is_err());
    e.roof = Roof::default();
    e.layers.dach = 230;
    assert!(e.prepare(&p).is_err());
    e.layers = Layers::default();
    for k in [0., 0.4, 0.5] {
        e.roof.ridge = k;
        let q = e.prepare(&p)?;
        let v = &q.book.volumes.bodies[0];
        assert!(v.gable(&q.book)?.unwrap().closed());
        assert_eq!(v.cuts.len(), 2);
        assert!((v.deduction() / v.area_factor() - 6.45).abs() < 1e-6);
        let f = q.book.volumes.fit.as_ref().unwrap();
        assert!(f.mesh(&q.book, 0., true).len() > 15);
        assert_eq!(q.book.walls.len(), 12);
        let mut broken = q.book.clone();
        broken.volumes.bodies[0].cuts.clear();
        assert!(broken.volumes.validate_levels(&broken).is_err());
        e.preview = Some(Box::new(q));
    }
    e.apply(&mut p)?;
    anschluss::verify(&p)?;
    let after = p.book.clone();
    let encoded = crate::detail::encode(&p.doc, &p.book);
    let (_, r) = crate::detail::decode(encoded.as_bytes())?;
    assert_eq!(after.volumes, r.volumes);
    assert_eq!(after.house, r.house);
    assert_eq!(after.site, r.site);
    assert_eq!(after.walls, r.walls);
    assert!(p.apply_step(false)?);
    assert_eq!(p.book.volumes, b.volumes);
    assert!(p.apply_step(true)?);
    assert_eq!(p.book.volumes, after.volumes);
    *b = p.book;
    Ok(())
}
#[test]
fn h1_ausbau_dateiprobe() -> R<()> {
    use crate::modellkern::{load, save};
    let Some(dir) = std::env::var_os("KIONOV_H1_ORDNER") else {
        return Ok(());
    };
    let dir = std::path::PathBuf::from(dir);
    let source = dir.join("KIONOV-Hanghaus-UG-EG-OG-H1.kplan");
    let target = dir.join("KIONOV-Hanghaus-Ausbau-H1.kplan");
    let (d, b, _) = load(&source)?;
    combined(&d, &b)?;
    let mut p = Plan::new(&Default::default());
    p.load_project(d, b, "H1");
    let mut e = Editor::start(&p);
    let q = e.prepare(&p)?;
    for line in &q.notes {
        println!("{line}");
    }
    e.preview = Some(Box::new(q));
    e.apply(&mut p)?;
    if target.try_exists().map_err(|e| e.to_string())? {
        return Err("Zieldatei existiert bereits.".into());
    }
    save(&target, &p.doc, &p.book, None)?;
    let (d, b, _) = load(&target)?;
    assert_eq!(d, p.doc);
    assert_eq!(b.site, p.book.site);
    assert_eq!(b.volumes, p.book.volumes);
    assert_eq!(b.walls, p.book.walls);
    assert_eq!(b.house, p.book.house);
    crate::detail::validate_geometry_edit(&d, &b)?;
    println!("Gespeichert und geprüft · {}", target.display());
    Ok(())
}
#[cfg(test)]
pub(crate) fn combined(d: &Doc, b: &Book) -> R<()> {
    let mut p = Plan::new(&Default::default());
    p.doc = d.clone();
    p.book = b.clone();
    let mut e = Editor::start(&p);
    e.preview = Some(Box::new(e.prepare(&p)?));
    e.apply(&mut p)?;
    let mut stale = Editor::start(&p);
    stale.preview = Some(Box::new(stale.prepare(&p)?));
    assert!(p.apply_step(false)?);
    assert!(stale.apply(&mut p).is_err());
    assert_eq!(p.book.volumes, b.volumes);
    assert_eq!(p.book.house, b.house);
    assert_eq!(p.book.site, b.site);
    assert_eq!(p.book.walls, b.walls);
    assert!(p.apply_step(true)?);
    assert_eq!(p.book.house.as_ref().unwrap().stairs.len(), 2);
    assert!(!p.book.site.can_pit());
    Ok(())
}
