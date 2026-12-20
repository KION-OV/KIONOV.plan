//! Vom vollständigen Büropark immer zum selben oberen Fenster.
//! Der native GPU-Pfad zeichnet die automatische und die erzwungene volle
//! Darstellung in identischer Kamera. Die Geometrie bleibt im Speicher.
use super::*;
use crate::{
    app::find,
    kern::{Item, Kind, Pt},
    raum::Target,
};
type Locked = Arc<Mutex<Run>>;
#[derive(Clone, Copy)]
struct Sample {
    rate: f32,
    full: bool,
    file: &'static str,
    phase: &'static str,
}
fn path() -> Vec<Sample> {
    let mut steps = vec![];
    let mut add = |rate: f32, full: bool, file: &'static str, phase: &'static str| {
        steps.push(Sample {
            rate,
            full,
            file,
            phase,
        })
    };
    add(1., false, "Campus", "Übersicht");
    add(1., true, "CampusVoll", "Vergleich");
    // Streng monoton in beide Richtungen mit zehn Einzelschritten je Verdopplung.
    let vals = (0..=60)
        .map(|i| 2f32.powf(i as f32 / 10.))
        .collect::<Vec<_>>();
    for &v in &vals {
        add(
            v,
            false,
            if v == 8. {
                "Fassade"
            } else if v == 16. {
                "Fenster"
            } else {
                ""
            },
            "Näher",
        )
    }
    add(180., false, "Anschluss", "Detail");
    add(180., true, "AnschlussVoll", "Vergleich");
    add(180., false, "WiederAuto", "Detail");
    for &v in vals.iter().rev() {
        add(v, false, if v == 8. { "Zurueck" } else { "" }, "Zurück")
    }
    add(1., false, "CampusZurueck", "Übersicht");
    steps
}
struct Run {
    start: Instant,
    at: Instant,
    meta: Value,
    steps: Vec<Sample>,
    rows: Vec<Value>,
    object: Item,
    step: usize,
    base: f32,
    stable: u32,
    uploads: u64,
    last: u64,
    requested: bool,
    done: bool,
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
    let n = p.doc.items.len() * (level + 1);
    if n != if big { 500_000 } else { 107_904 } {
        return Err("Projektgröße stimmt nicht.".into());
    }
    let point = Pt::new((window.a.x + window.b.x) / 2., window.a.y);
    p.perspective = true;
    p.bau.cap = false;
    p.bau.gap = 0.;
    p.ng.open = false;
    p.ng.auto = false;
    p.notice = None;
    p.select(None);
    p.view.yaw = 0.;
    p.view.pitch = 0.12;
    p.view.zoom = 1.;
    p.view.pan = [0., 0.];
    p.view.target = Some(Target {
        point,
        height: 1.625,
        span: 4.7,
        part: 1.,
    });
    let now = Instant::now();
    let data = Run {
        start: now,
        at: now,
        meta: json!({"version":env!("CARGO_PKG_VERSION"),"adapter":adapter,"objekte":n,"geschosse":level+1,"fenster":window,"blick_m":point}),
        steps: path(),
        rows: vec![],
        object: window,
        step: 0,
        base: 0.,
        stable: 0,
        uploads: 0,
        last: 0,
        requested: false,
        done: false,
    };
    c.data_mut(|d| d.insert_temp(id(), Arc::new(Mutex::new(data))));
    Ok(())
}
pub(super) fn tick(p: &mut Plan, c: &Context) -> Result<()> {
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
pub(super) fn picture(
    img: &ColorImage,
    name: &str,
    r: eframe::egui::Rect,
    pp: f32,
) -> Result<Value> {
    if img.size != [1920, 1200] {
        return Err(format!("Bildgröße stimmt nicht. {:?}", img.size));
    }
    let file = fs::File::create(root().join(format!("{name}.png"))).map_err(|e| e.to_string())?;
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), 1920, 1200);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.set_compression(png::Compression::Fast);
    let mut writer = enc.write_header().map_err(|e| e.to_string())?;
    let bytes = img
        .pixels
        .iter()
        .flat_map(|x| x.to_array())
        .collect::<Vec<_>>();
    writer.write_image_data(&bytes).map_err(|e| e.to_string())?;
    writer.finish().map_err(|e| e.to_string())?;
    let m = r.center() * pp;
    let [x, y] = [m.x.round() as usize, m.y.round() as usize];
    let a = [x - 310, y - 224, x + 310, y + 224];
    let mut hash = crc32fast::Hasher::new();
    for j in a[1]..a[3] {
        let k = j * img.width();
        hash.update(&bytes[(k + a[0]) * 4..(k + a[2]) * 4])
    }
    Ok(
        json!({"datei":format!("{name}.png"),"ausschnitt_px":a,"crc32":hash.finalize(),"ziel":[m.x,m.y]}),
    )
}
impl Run {
    fn next(&mut self, p: &mut Plan) {
        let q = self.steps[self.step];
        p.view.zoom = q.rate / self.base;
        let v = &p.view.renderer;
        v.set_detail(q.full);
        self.last = v.gpu_frames();
        self.requested = false;
        self.stable = 0;
        self.at = Instant::now()
    }
    fn tick(&mut self, p: &mut Plan, c: &Context) -> Result<()> {
        let v = &p.view.renderer;
        if v.failed() || self.start.elapsed().as_secs() > 360 {
            return Err("Zeitlimit oder Darstellungsfehler.".into());
        }
        let pp = c.pixels_per_point();
        let size = c.screen_rect().size() * pp;
        if (size.x.round(), size.y.round()) != (1920., 1200.) {
            c.send_viewport_cmd(ViewportCommand::InnerSize(
                eframe::egui::vec2(1920., 1200.) / pp,
            ));
            return Ok(());
        }
        if !v.settled() || v.gpu_frames() <= self.last {
            return Ok(());
        }
        self.stable += 1;
        if self.stable < 2 {
            return Ok(());
        }
        let (error, rate, zoom) = v
            .target_pixels(p, p.area.size(), pp)
            .ok_or("Auswahlpunkt fehlt.")?;
        if self.base == 0. {
            if self.stable < 5 {
                return Ok(());
            }
            self.base = rate;
            self.uploads = v.gpu_uploads();
            self.meta["modell_bytes"] = json!(v.amounts()[1]);
            self.meta["bereit_ms"] = json!(ms(self.start.elapsed()));
            self.next(p);
            return Ok(());
        }
        let row = self.steps[self.step];
        let info = v.detail_log();
        if info[11] != row.full as u64 || (rate - row.rate).abs() > 0.005 {
            return Ok(());
        }
        if !v.gpu_active() || self.uploads != v.gpu_uploads() {
            return Err("Vollständiger Modellaufbau während des Zooms.".into());
        }
        if error > 1. || !v.variable_detail() {
            return Err(format!(
                "Öffnung nicht stabil oder keine Detailstufen. {error} px"
            ));
        }
        let item = find(&p.doc, self.object.id).ok_or("Fenster nicht mehr im Modell.")?;
        if item != &self.object {
            return Err("Geometrie beim Zoom geändert.".into());
        }
        let elapsed = ms(self.at.elapsed());
        let img = if row.file.is_empty() {
            Value::Null
        } else if self.requested {
            let image = c.input(|i| {
                i.events.iter().find_map(|e| {
                    if let Event::Screenshot { image, .. } = e {
                        Some(image.clone())
                    } else {
                        None
                    }
                })
            });
            let Some(img) = image else { return Ok(()) };
            picture(&img, row.file, p.area, pp)?
        } else {
            self.requested = true;
            c.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
            return Ok(());
        };
        let start = Instant::now();
        let hit = v.pick(p, p.area, p.area.center());
        let took = ms(start.elapsed());
        let result = json!({"phase":row.phase,"abstand_m_px":1./rate,"pixel_pro_meter":rate,"sensor_px_m":info[0]as f64*0.001,"versatz_px":error,"zoom":zoom,"alle":row.full,
 "gesamt":info[1],"gewaehlt":info[2],"sichtbar":info[3],"glas":info[4],"koerperstufe":info[5],"linien":info[6],"einbauten":&info[7..11],"uploads":v.gpu_uploads(),
 "breite_m":item.a.dist(item.b),"a":item.a,"b":item.b,"treffer":hit,"treffer_ms":took,"bereit_ms":elapsed,"bild":img});
        self.rows.push(result);
        self.step += 1;
        if self.step < self.steps.len() {
            self.next(p)
        } else {
            self.meta["stufen"] = json!(&self.rows);
            self.meta["ergebnis"] = json!("abgeschlossen");
            fs::write(
                root().join("Messung.json"),
                serde_json::to_vec_pretty(&self.meta).map_err(|e| e.to_string())?,
            )
            .map_err(|e| e.to_string())?;
            self.done = true;
            p.allow_exit = true;
            c.send_viewport_cmd(ViewportCommand::Close)
        }
        Ok(())
    }
}
