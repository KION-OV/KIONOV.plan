//! Eingabe, Modellprüfung und nächster gezeichneter GPU-Stand. Vergleich
//! des ersten Teiluploads mit einem separaten vollständigen Neuaufbau.
use super::*;
use crate::{
    app::find,
    kern::{Kind, Op, Pt},
    raum::Target,
};
type Locked = Arc<Mutex<Run>>;
const N: usize = 33;
#[derive(Clone, Copy)]
enum Phase {
    Wait,
    Image(&'static str),
    Apply,
    Check(Instant, f64, [u64; 3], u64),
    Rebuild,
    Done,
}
struct Run {
    stage: Phase,
    at: Instant,
    meta: Value,
    times: Vec<Value>,
    window: u32,
    start: f64,
    full: u64,
    stable: u32,
    reload: Option<Instant>,
}
pub(super) fn setup(p: &mut Plan, c: &Context, adapter: Value) -> Result<()> {
    let big = complex();
    let (d, b) = if big {
        crate::messung::campus::complex()?
    } else {
        crate::messung::campus::example_xxl()?
    };
    p.load_project(d, b, "Büropark");
    let level = p.book.house.as_ref().unwrap().levels.len() - 1;
    if !p.switch_floor(level) {
        return Err("Oberstes Geschoss fehlt.".into());
    }
    let window = p
        .doc
        .items
        .iter()
        .rfind(|o| o.kind == Kind::Window)
        .ok_or("Fenster fehlt.")?
        .clone();
    let marked = std::env::args_os().any(|a| a == "--gpu-markiert");
    let n = p.doc.items.len() * (level + 1);
    let point = Pt::new((window.a.x + window.b.x) / 2., window.a.y);
    p.perspective = true;
    p.bau.cap = false;
    p.bau.gap = 0.;
    p.ng.open = false;
    p.ng.auto = false;
    p.notice = None;
    p.view.yaw = 0.;
    p.view.pitch = 0.12;
    p.view.target = Some(Target {
        point,
        height: 1.625,
        span: 4.7,
        part: 1.,
    });
    p.select(marked.then_some(window.id));
    if n != if big { 500_000 } else { 107_904 } {
        return Err("Prüfmodell hat eine andere Objektzahl.".into());
    }
    let data = Run {
        stage: Phase::Wait,
        at: Instant::now(),
        window: window.id,
        start: window.a.x,
        full: 0,
        stable: 0,
        reload: None,
        times: vec![],
        meta: json!({"version":env!("CARGO_PKG_VERSION"),"adapter":adapter,"objekte":n,"auswahl":marked,
        "geschosse":level+1,"fenster":window,"schritt_mm":125,"wiederholungen":N,"blick_m":point}),
    };
    c.data_mut(|d| d.insert_temp(id(), Arc::new(Mutex::new(data))));
    Ok(())
}
pub(super) fn tick(p: &mut Plan, c: &Context) -> Result<()> {
    let shared = c
        .data(|d| d.get_temp::<Locked>(id()))
        .ok_or("Kein Messfenster eingerichtet.")?;
    let mut run = shared.lock().map_err(|_| "Messung unterbrochen.")?;
    run.step(p, c)?;
    if !matches!(run.stage, Phase::Done) {
        c.request_repaint()
    }
    Ok(())
}
impl Run {
    fn ask(&mut self, c: &Context, name: &'static str) {
        self.stage = Phase::Image(name);
        c.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
    }
    fn photo(&mut self, p: &Plan, c: &Context, image: &ColorImage, name: &str) -> Result<()> {
        if image.size != [1920, 1200] {
            return Err(format!("Bildgröße stimmt nicht. {:?}", image.size));
        }
        let filename = format!("{name}.png");
        let file = fs::File::create(root().join(&filename)).map_err(|e| e.to_string())?;
        let mut png = png::Encoder::new(std::io::BufWriter::new(file), 1920, 1200);
        png.set_color(png::ColorType::Rgba);
        png.set_depth(png::BitDepth::Eight);
        png.set_compression(png::Compression::Fast);
        let mut writer = png.write_header().map_err(|e| e.to_string())?;
        let bytes = image
            .pixels
            .iter()
            .flat_map(|x| x.to_array())
            .collect::<Vec<_>>();
        writer.write_image_data(&bytes).map_err(|e| e.to_string())?;
        writer.finish().map_err(|e| e.to_string())?;
        let r = p.area;
        let pp = c.pixels_per_point();
        let (error, rate, zoom) = p
            .view
            .renderer
            .target_pixels(p, r.size(), pp)
            .ok_or("Ausschnitt fehlt.")?;
        let mid = r.center() * pp;
        let roi = [
            (mid.x - 1.6 * rate).round() as usize,
            (mid.y - 1.03 * rate).round() as usize,
            (mid.x + 1.6 * rate).round() as usize,
            (mid.y + 1.03 * rate).round() as usize,
        ];
        if error > 1. || rate < 75. || roi[2] > image.width() || roi[3] > image.height() {
            return Err(format!(
                "Ausschnitt liegt nicht auf der Öffnung. {error} px, {rate} px/m."
            ));
        }
        let mut hash = crc32fast::Hasher::new();
        for y in roi[1]..roi[3] {
            let at = y * image.width();
            hash.update(&bytes[(at + roi[0]) * 4..(at + roi[2]) * 4])
        }
        let target = p.view.renderer.pick(p, r, r.center());
        let current = find(&p.doc, self.window).ok_or("Geändertes Fenster fehlt.")?;
        self.meta[name] = json!({"datei":filename,"fenster":current,"zoom":zoom,"fenstermitte_px":[mid.x,mid.y],"fehler_px":error,"pixel_pro_meter":rate,"ausschnitt_px":roi,"crc32":hash.finalize(),"treffer":target,"uploads":p.view.renderer.gpu_uploads()});
        Ok(())
    }
    fn finish(&mut self, p: &mut Plan, c: &Context) -> Result<()> {
        let mut values = self
            .times
            .iter()
            .filter_map(|v| v["zeichnung_ms"].as_f64())
            .collect::<Vec<_>>();
        values.sort_by(f64::total_cmp);
        let on_time = values.iter().filter(|v| **v <= 50.).count();
        self.meta["p50_ms"] = json!(percentile(&values, 0.5));
        self.meta["p95_ms"] = json!(percentile(&values, 0.95));
        self.meta["bis_50_ms"] = json!(on_time);
        self.meta["messungen"] = json!(&self.times);
        self.meta["ergebnis"] = json!("abgeschlossen");
        let report = serde_json::to_vec_pretty(&self.meta).map_err(|e| e.to_string())?;
        fs::write(root().join("Messung.json"), report).map_err(|e| e.to_string())?;
        self.stage = Phase::Done;
        p.allow_exit = true;
        c.send_viewport_cmd(ViewportCommand::Close);
        Ok(())
    }
    fn step(&mut self, p: &mut Plan, c: &Context) -> Result<()> {
        if matches!(self.stage, Phase::Done) {
            return Ok(());
        }
        let v = &p.view.renderer;
        if v.failed() || self.at.elapsed().as_secs() > 280 {
            return Err("Zeitlimit oder Darstellungsfehler.".into());
        }
        match self.stage {
            Phase::Wait => {
                let size = c.screen_rect().size() * c.pixels_per_point();
                if (size.x.round(), size.y.round()) != (1920., 1200.) {
                    c.send_viewport_cmd(ViewportCommand::InnerSize(
                        eframe::egui::vec2(1920., 1200.) / c.pixels_per_point(),
                    ));
                    self.stable = 0;
                    return Ok(());
                }
                if !v.settled() {
                    return Ok(());
                }
                self.stable += 1;
                if self.stable < 4 {
                    return Ok(());
                }
                if !v.gpu_active() {
                    return Err("GPU nicht aktiv.".into());
                }
                self.full = v.gpu_uploads();
                self.meta["modell_bytes"] = json!(v.amounts()[1]);
                self.meta["bereit_ms"] = json!(ms(self.at.elapsed()));
                self.ask(c, "Ausgang");
            }
            Phase::Image(name) => {
                let Some(image) = c.input(|i| {
                    i.events.iter().find_map(|e| {
                        if let Event::Screenshot { image, .. } = e {
                            Some(image.clone())
                        } else {
                            None
                        }
                    })
                }) else {
                    return Ok(());
                };
                self.photo(p, c, &image, name)?;
                if name == "Neuaufbau" {
                    return self.finish(p, c);
                }
                if self.times.len() == N {
                    self.reload = Some(Instant::now());
                    p.view.renderer.invalidate();
                    self.stage = Phase::Rebuild;
                } else {
                    self.stage = Phase::Apply
                }
            }
            Phase::Apply => {
                if !v.settled() {
                    return Ok(());
                }
                let before = v.patches();
                let frames = v.gpu_frames();
                let i = self.times.len();
                let dx = if i % 2 == 0 { 0.125 } else { -0.125 };
                v.begin_trace();
                let since = Instant::now();
                match i {
                    1 => p.history(false),
                    2 => p.history(true),
                    _ => {
                        if !p.execute(&[Op::Move {
                            id: self.window,
                            dx,
                            dy: 0.,
                        }]) {
                            return Err(format!("Fensteränderung gesperrt. {:?}", p.notice));
                        }
                    }
                }
                let model = ms(since.elapsed());
                let current = find(&p.doc, self.window).ok_or("Öffnung fehlt.")?;
                let expected = self.start + if i % 2 == 0 { 0.125 } else { 0. };
                if (current.a.x - expected).abs() > 1e-8 {
                    return Err("Die Achslage ist nicht übernommen worden.".into());
                }
                self.stage = Phase::Check(since, model, before, frames);
            }
            Phase::Check(since, model, before, frames) => {
                if !v.settled() || v.gpu_frames() <= frames {
                    return Ok(());
                }
                let end = Instant::now();
                let times = v.end_trace();
                let time = times.first().ok_or("Zeichnungszeit fehlt.")?;
                let after = v.patches();
                if v.gpu_uploads() != self.full || after[0] != before[0] + 1 || !v.gpu_active() {
                    return Err(format!("Keine Einzeländerung im Schritt {}. Uploads {} → {}, Ausschnitte {before:?} → {after:?}",self.times.len()+1,self.full,v.gpu_uploads()));
                }
                let ix = self.times.len();
                let kind = match ix {
                    1 => "Rücknahme",
                    2 => "Wiederholung",
                    _ => "Verschieben",
                };
                self.times.push(json!({"schritt":ix+1,"aktion":kind,"modell_ms":model,"zeichnung_ms":ms(time.duration_since(since)),"naechster_ui_aufruf_ms":ms(end.duration_since(since)),"felder":after[1]-before[1],"bytes":after[2]-before[2],"neuaufbauten":v.gpu_uploads()-self.full}));
                match self.times.len() {
                    1 => self.ask(c, "Versetzt"),
                    2 => self.ask(c, "Ruecknahme"),
                    3 => self.ask(c, "Wiederholt"),
                    N => self.ask(c, "LetzterStand"),
                    _ => self.stage = Phase::Apply,
                }
            }
            Phase::Rebuild => {
                if !v.settled() || v.gpu_uploads() <= self.full {
                    return Ok(());
                }
                self.meta["neuaufbau_ms"] = json!(ms(self.reload.unwrap().elapsed()));
                self.ask(c, "Neuaufbau");
            }
            Phase::Done => {}
        }
        Ok(())
    }
}
