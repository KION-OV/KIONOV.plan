//! Auswahl im tatsächlich angezeigten Modell. Der Prüfstand gibt der
//! Anwendung einen Zeigerort und erwartet die Antwort aus dem Gerätepass.
use super::*;
mod schrank;
use crate::{
    app::find,
    kern::{Kind, Pt},
    raum::{
        fenster::{auswahl::Report, schnitt::Limits},
        Target,
    },
};
type Locked = Arc<Mutex<Run>>;

#[derive(Clone, Copy)]
struct Sample {
    label: &'static str,
    expect: u32,
    before: u32,
    yaw: f32,
    pitch: f32,
    remove: u32,
    x: f64,
    top: f64,
}
fn samples(window: u32) -> Vec<Sample> {
    let mut steps = Vec::new();
    let mut case = |label, expect, before, yaw, remove, x, top| {
        steps.push(Sample {
            label,
            expect,
            before,
            yaw,
            pitch: 0.11,
            remove,
            x,
            top,
        });
    };
    if window != 0 {
        case("Einbau", window, 0, 0., 0, 0., 0.);
        case("Abgeblendet", 0, window, 0., 2, 0., 0.);
        // Der hintere Raum ist beim Ausblenden ebenfalls begrenzt.
        for k in 0..24 {
            case("", window, 0, 0.12 * ((k as f32) * 0.41).sin(), 0, 0., 0.);
        }
        return steps;
    }
    case("Aussen", 122, 0, 1.05, 0, 0., 0.);
    case("Transparent", 127, 122, 1.05, 2, 0., 0.);
    case("Frei", 127, 122, 1.05, 1, 0., 0.);
    case("Laengsschnitt", 122, 0, 1.05, 0, 16.01, 2.50);
    case("Laibung", 127, 122, 1.05, 0, 15.2, 2.50);
    case("Quer", 127, 0, 1.39, 0, 14.4, 1.45);
    case("Glas", 125, 0, std::f32::consts::FRAC_PI_2, 0, 0., 0.);
    case("Leer", 0, 125, 1.05, 0, 15.2, 0.70);
    for k in 0..24 {
        case(
            "",
            127,
            0,
            0.99 + 0.035 * k as f32,
            0,
            14.8 - 0.045 * k as f64,
            1.50,
        );
    }
    case("Tuer", 127, 0, 1.05, 0, 14.5, 2.5);
    steps
}
fn camera(p: &mut Plan, q: Sample, window: u32) {
    p.select((q.before != 0).then_some(q.before));
    p.view.yaw = q.yaw;
    p.view.pitch = q.pitch;
    let mut slice = std::mem::take(&mut p.view.renderer.slice);
    slice.off = None;
    slice.active = false;
    if q.remove != 0 {
        slice.shade(p, q.remove == 2)
    }
    if window != 0 {
        let o = find(&p.doc, window).unwrap();
        let height = p.book.house.as_ref().unwrap().z(p.book.index());
        if q.remove != 0 {
            slice.active = true;
            slice.bounds = Limits {
                lower: [o.a.x.min(o.b.x) - 0.25, o.a.y - 0.26, height + 0.7],
                upper: [o.a.x.max(o.b.x) + 0.25, o.a.y + 0.26, height + 2.7],
            };
        }
    } else if q.x > 0. {
        slice.active = true;
        slice.bounds = Limits {
            lower: [10., 1.4, -0.01],
            upper: [q.x, 8.35, q.top],
        };
    }
    p.view.renderer.slice = slice;
}
fn home(p: &mut Plan) -> Result<()> {
    let (d, b) = crate::wohnhaus::project()?;
    p.show_residence(d, b);
    p.view.target = Some(Target {
        point: Pt::new(12., 4.2),
        height: 1.04,
        span: 4.7,
        part: 1.,
    });
    p.ng.open = false;
    p.ng.auto = false;
    p.bau.cap = true;
    p.bau.gap = 0.;
    p.notice = None;
    Ok(())
}
pub(crate) fn screen(p: &mut Plan, step: usize) -> Result<()> {
    home(p)?;
    let sample = match step {
        95 => 1,
        96 => 4,
        97 => 3,
        _ => 0,
    };
    let q = samples(0)[sample];
    camera(p, q, 0);
    p.select(Some(q.expect));
    p.view.renderer.slice.open = step != 97;
    p.view.renderer.slice.display = step == 95;
    if step == 97 {
        // Schnitt durch alle Geschosse: Wandschichten, Rohdecken und Bodenaufbau.
        p.select(None);
        p.view.renderer.slice.bounds = Limits {
            lower: [6.458, -0.6, -3.5],
            upper: [16.5, 8.6, 10.],
        };
        p.view.yaw = 0.93 + std::f32::consts::PI;
        p.view.pitch = 0.3;
        p.view.target = None;
        p.view.zoom = 1.6
    }
    Ok(())
}
struct Run {
    start: Instant,
    at: Instant,
    meta: Value,
    rows: Vec<Value>,
    steps: Vec<Sample>,
    step: usize,
    hold: usize,
    uploads: u64,
    requested: bool,
    done: bool,
    expecting: bool,
    response: Option<Report>,
    window: u32,
    ref_id: Option<(usize, u32)>,
    ref_ms: f64,
    speech: bool,
    speech_hit: Option<(usize, u32)>,
    revision: u64,
    ground: bool,
}
pub(super) fn setup(p: &mut Plan, c: &Context, adapter: Value) -> Result<()> {
    if std::env::args_os().any(|a| a == "--schrank-3d") {
        return schrank::setup(p,c,adapter);
    }
    let window = if mode() == Some(TestMode::Pick) {
        home(p)?;
        0
    } else {
        let (d, b) = if complex() {
            crate::messung::campus::complex()?
        } else {
            crate::messung::campus::example_xxl()?
        };
        p.load_project(d, b, "Büropark");
        let k = p.book.house.as_ref().unwrap().levels.len() - 1;
        if !p.switch_floor(k) {
            return Err("Geschoss fehlt.".into());
        }
        let o = p
            .doc
            .items
            .iter()
            .rfind(|i| i.kind == Kind::Window)
            .ok_or("Kein Fenster.")?;
        p.view.target = Some(Target {
            point: Pt::new((o.a.x + o.b.x) * 0.5, o.a.y),
            height: 1.625,
            span: 4.7,
            part: 1.,
        });
        p.perspective = true;
        p.bau.cap = false;
        p.bau.gap = 0.;
        p.ng.open = false;
        p.ng.auto = false;
        p.notice = None;
        o.id
    };
    p.view.single = false;
    p.view.pan = [0.; 2];
    p.view.zoom = 1.;
    let steps = samples(window);
    camera(p, steps[0], window);
    let mut count = 0;
    let h = p.book.house.as_ref().ok_or("Kein Gebäude.")?;
    for i in 0..h.levels.len() {
        count += h.doc(&p.doc, i).items.len()
    }
    let target = p.view.target.unwrap();
    let called = if window == 0 {
        vec![4, 122, 125, 127]
    } else {
        vec![window]
    };
    let items = called
        .into_iter()
        .filter_map(|id| find(&p.doc, id).cloned())
        .collect::<Vec<_>>();
    let meta = json!({"adapter":adapter,"version":env!("CARGO_PKG_VERSION"),"objekte":count,"geschoss":h.active,"hoehe":h.z(h.active),"bauteile":items,"ziel":[target.point.x,target.point.y,target.height]});
    let data = Run {
        start: Instant::now(),
        at: Instant::now(),
        meta,
        rows: vec![],
        steps,
        step: 0,
        hold: 0,
        uploads: 0,
        requested: false,
        done: false,
        expecting: false,
        response: None,
        window,
        ref_id: None,
        ref_ms: 0.,
        speech: std::env::args_os().any(|a| a == "--sprachzeiger"),
        speech_hit: None,
        revision: p.revision.current(),
        ground: false,
    };
    c.data_mut(|d| d.insert_temp(id(), Arc::new(Mutex::new(data))));
    Ok(())
}
pub(super) fn tick(p: &mut Plan, c: &Context) -> Result<()> {
    if std::env::args_os().any(|a| a == "--schrank-3d") {
        return schrank::tick(p,c);
    }
    let state = c
        .data(|d| d.get_temp::<Locked>(id()))
        .ok_or("Prüfstand fehlt.")?;
    let mut run = state.lock().map_err(|_| "Prüfung unterbrochen.")?;
    if !run.done {
        run.tick(p, c)?;
        c.request_repaint()
    }
    Ok(())
}
fn capture(c: &Context, p: &Plan, name: &str, requested: &mut bool) -> Result<Option<Value>> {
    if name.is_empty() {
        return Ok(Some(Value::Null));
    }
    if !*requested {
        *requested = true;
        c.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
        return Ok(None);
    }
    let image = c.input(|i| {
        i.events.iter().find_map(|e| {
            if let Event::Screenshot { image, .. } = e {
                Some(image.clone())
            } else {
                None
            }
        })
    });
    let Some(img) = image else { return Ok(None) };
    *requested = false;
    Ok(Some(stufen::picture(
        &img,
        name,
        p.area,
        c.pixels_per_point(),
    )?))
}
impl Run {
    fn tick(&mut self, p: &mut Plan, c: &Context) -> Result<()> {
        if self.done {
            return Ok(());
        }
        if p.view.renderer.failed()
            || self.start.elapsed().as_secs() > 400
            || self.at.elapsed().as_secs() > 90
        {
            return Err(format!(
                "Zeitlimit in Schritt {}, Auswahl {:?}.",
                self.step, p.sel
            ));
        }
        if self.revision != p.revision.current() {
            return Err("Ansicht hat das Projekt geändert.".into());
        }
        let pp = c.pixels_per_point();
        let size = c.screen_rect().size() * pp;
        if (size.x.round(), size.y.round()) != (1920., 1200.) {
            c.send_viewport_cmd(ViewportCommand::InnerSize(
                eframe::egui::vec2(1920., 1200.) / pp,
            ));
            return Ok(());
        }
        if self.ground {
            self.hold += 1;
            if self.hold < 4 {
                return Ok(());
            }
            let Some(picture) = capture(c, p, "Grundriss", &mut self.requested)? else {
                return Ok(());
            };
            let door = p
                .sel
                .and_then(|id| find(&p.doc, id))
                .ok_or("Auswahl beim Wechsel verloren.")?;
            if p.perspective || door.id != 127 || door.host != 4 || door.kind != Kind::Door {
                return Err("Grundriss zeigt falsche Tür.".into());
            }
            self.meta["grundriss"] =
                json!({"bild":picture,"auswahl":door,"geschoss":p.book.index()});
            return self.finish(p, c);
        }
        if !p.view.renderer.settled() {
            return Ok(());
        }
        if !p.view.renderer.gpu_active() {
            return Err("Gerätepfad nicht aktiv.".into());
        }
        self.hold += 1;
        if self.hold < if self.uploads == 0 { 7 } else { 2 } {
            return Ok(());
        }
        let q = self.steps[self.step];
        let v = &mut p.view.renderer;
        if self.uploads == 0 {
            self.uploads = v.gpu_uploads();
            self.meta["bereit_ms"] = json!(ms(self.start.elapsed()));
            self.meta["uploads"] = json!(self.uploads)
        }
        if self.uploads != v.gpu_uploads() {
            return Err("Erneuter Geometrieupload durch Auswahl oder Schnitt.".into());
        }
        if !self.expecting {
            let area = p.area;
            let mut v = std::mem::take(&mut p.view.renderer);
            let point = area.center();
            if self.speech {
                let Some(item) = v.speech_at(c, p, area, Some(point)) else {
                    p.view.renderer = v;
                    return Ok(());
                };
                let item=item.and_then(crate::raum::Hit3d::element);
                if item.map_or(0, |i| i.1) != q.expect || p.sel.unwrap_or(0) != q.before {
                    return Err(format!("Sprachzeiger {} · erwartet {}, erhalten {:?}, Auswahl {:?}",self.step,q.expect,item,p.sel));
                }
                self.speech_hit = item;
            }
            let (error, _, _) = v.target_pixels(p, area.size(), pp).ok_or("Ziel fehlt.")?;
            if error > 0.1 {
                return Err(format!("Blickpunkt außerhalb der Mitte ({error})."));
            }
            let start = Instant::now();
            self.ref_id = v.pick(p, area, point);
            self.ref_ms = ms(start.elapsed());
            v.watch(q.expect);
            let direct = v.choose_at(c, p, area, point);
            p.view.renderer = v;
            if direct.is_some() {
                return Err("Kein asynchroner Geräteauftrag.".into());
            }
            self.expecting = true;
            return Ok(());
        }
        if self.response.is_none() {
            let Some(report) = v.read_report() else {
                return Ok(());
            };
            self.response = Some(report);
            self.hold = 0;
            return Ok(());
        }
        let Some(img) = capture(c, p, q.label, &mut self.requested)? else {
            return Ok(());
        };
        let report = self.response.take().unwrap();
        let actual = p.sel.unwrap_or(0);
        let key = if actual == 0 {
            String::new()
        } else {
            p.book.identity.key(&format!("item/{actual}"))
        };
        // Gemessen wird die erste Ausgabe mit der erwarteten Kennung im Uniformpuffer.
        let first = p
            .view
            .renderer
            .marked()
            .filter(|t| *t >= report.delivered)
            .ok_or("Erste Darstellung mit der neuen Auswahl fehlt.")?;
        let row = json!({"datei":q.label,"soll":q.expect,"vorher":q.before,"grafik":report.id,"auswahl":actual,"schluessel":report.stable,"geschoss":report.level,
 "geometrie":self.ref_id,"ausblenden":q.remove,"x":q.x,"oben":q.top,"yaw":q.yaw,"pitch":q.pitch,
 "vergleich_ms":self.ref_ms,"einreichen_ms":ms(report.submit-report.start),"rueckgabe_ms":ms(report.mapped-report.start),
 "anwenden_ms":ms(report.delivered-report.start),"zeichnung_ms":ms(first-report.start),"koerper":report.bodies,"uploads":self.uploads,"bild":img});
        let mut row = row;
        if self.speech {
            row["sprachzeiger"] = json!(self.speech_hit.map_or(0,|i| i.1));
            if self.speech_hit != self.ref_id {
                return Err(format!("Abweichender Sprachbezug in Schritt {}",self.step));
            }
        }
        self.rows.push(row.clone());
        if report.id != q.expect
            || actual != q.expect
            || p.book.index() != report.level
            || report.stable != key
            || self.ref_id.map_or(0, |v| v.1) != q.expect
        {
            fs::write(
                root().join("Abweichung.json"),
                serde_json::to_vec_pretty(&row).unwrap(),
            )
            .map_err(|e| e.to_string())?;
            return Err(format!("Auswahl weicht ab {row}"));
        }
        self.step += 1;
        self.at = Instant::now();
        self.hold = 0;
        self.expecting = false;
        if self.step < self.steps.len() {
            camera(p, self.steps[self.step], self.window);
            return Ok(());
        }
        if self.window == 0 {
            p.perspective = false;
            p.fit = true;
            self.ground = true;
            return Ok(());
        }
        self.finish(p, c)
    }
    fn finish(&mut self, p: &mut Plan, c: &Context) -> Result<()> {
        self.meta["messungen"] = json!(&self.rows);
        self.meta["unveraendert"] = json!(p.revision.current() == self.revision);
        fs::write(
            root().join("Messung.json"),
            serde_json::to_vec_pretty(&self.meta).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
        self.done = true;
        p.allow_exit = true;
        c.send_viewport_cmd(ViewportCommand::Close);
        Ok(())
    }
}
