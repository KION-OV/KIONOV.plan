//! Der Rückkanal gehört zu genau einer Darstellung. Ein älterer GPU-Treffer
//! darf weder eine neue Auswahl noch eine Änderung im Entwurf überschreiben.
use super::super::gpu::kennung::{ResultPoint, Visual};
use super::*;
use crate::raum::Hit3d;
use eframe::egui::Pos2;
use std::time::Instant;

pub(super) struct Query {
    pos: Pos2,
    view: Frame,
    version: u64,
    request: u64,
    area: Rect,
    before: Option<u32>,
    all: bool,
    sent: Instant,
    zoom: f32,
    frame: u64,
    rx: Receiver<ResultPoint>,
}
#[derive(Clone, Debug)]
pub(in crate::raum) struct Report {
    pub id: u32,
    pub level: usize,
    pub stable: String,
    pub start: Instant,
    pub submit: Instant,
    pub mapped: Instant,
    pub delivered: Instant,
    pub bodies: u64,
}

pub(crate) type Answer = Result<Option<Hit3d>, &'static str>;

#[derive(Clone, Copy, PartialEq)]
struct PixelKey {
    view: Frame,
    version: u64,
    request: u64,
    area: Rect,
    pos: Pos2,
    scale: f32,
    gpu: bool,
    full: bool,
}

pub(super) struct SpeechPick {
    key: PixelKey,
    sent: Instant,
    rx: Option<Receiver<ResultPoint>>,
    result: Option<Hit3d>,
}

impl Viewport {
    // Freie Dreiecksflächen tragen in der GPU-Kennung die Null. Nur für
    // diese Pixel die genaue Fläche im selben Modell- und Kamerastand prüfen.
    fn cabinet_pixel(&self, p: &Plan, area: Rect, pos: Pos2) -> Option<Hit3d> {
        // BIM-46: Auch geneigte Wände liegen als freie Dreiecke in der Szene.
        use crate::raum::wandform::{geneigte, ohne_kennung};
        if self.scene.as_ref()?.scene.cabinets.is_empty() && !geneigte(p) {
            return None;
        }
        self.surface(p, area, pos)
            .filter(|h| matches!(h, Hit3d::Cabinet(_)) || ohne_kennung(p, h))
    }
    // Ein Zeigetreffer hat keine Nebenwirkungen auf die CAD-Auswahl. Ein
    // Mausklick behält Vorrang auf dem gemeinsamen GPU-Lesekanal.
    // Außen None bedeutet noch kein gültiges Bild. Some(None) ist ein
    // gelesener, leerer Bildpunkt.
    pub(crate) fn speech_at(
        &mut self,
        c: &Context,
        p: &Plan,
        area: Rect,
        pos: Option<Pos2>,
    ) -> Option<Option<Hit3d>> {
        let Some(pos) = pos.filter(|pt| {
            area.contains(*pt)
                && self.click.is_none()
                && !self.staged
                && self.settled()
                && self.desired.is_some_and(|v| v.big)
        }) else {
            self.speech = None;
            return None;
        };
        let key = PixelKey {
            view: self.desired?,
            version: p.revision.epoch(),
            request: self.request,
            area,
            pos,
            scale: c.pixels_per_point(),
            gpu: self.gpu_active(),
            full: self.full_detail(),
        };
        if let Some(q) = &mut self.speech {
            if q.key == key {
                let Some(rx) = &q.rx else {
                    return Some(q.result.clone());
                };
                match rx.try_recv() {
                    Ok(point) if point.id.is_some() => {
                        q.rx = None;
                        let hit = match point.id? {
                            0 => self.cabinet_pixel(p, area, pos),
                            id => element(p, id).map(|(ix, id)| Hit3d::Element(ix, id)),
                        };
                        self.speech.as_mut()?.result = hit.clone();
                        return Some(hit);
                    }
                    Err(TryRecvError::Empty) if q.sent.elapsed() < Duration::from_millis(200) => {
                        return None
                    }
                    _ => {}
                }
            }
            // Keine Serien von CPU-Strahltests oder GPU-Leseaufträgen pro
            // Zeichenbild. Für einen neuen Pixel gilt nie der vorige Treffer.
            if q.sent.elapsed() < Duration::from_millis(35) {
                c.request_repaint_after(Duration::from_millis(35));
                return None;
            }
        }
        let mut sample = SpeechPick {
            key,
            sent: Instant::now(),
            rx: None,
            result: None,
        };
        if key.gpu {
            let pt = (pos - area.min) / area.size();
            let pixels = area.size() * key.scale;
            sample.rx =
                Some(
                    self.stats
                        .read(c, self.request, [pt.x, pt.y], [pixels.x, pixels.y])?,
                );
        } else {
            sample.result = self.surface(p, area, pos);
        }
        let result = sample.rx.is_none().then_some(sample.result.clone());
        self.speech = Some(sample);
        result
    }
}

fn element(p: &Plan, id: u32) -> Option<(usize, u32)> {
    let house = p.book.house.as_ref();
    let accepts = |i: usize| {
        let doc = house.map_or(p.current(), |h| h.doc(p.current(), i));
        crate::app::find(doc, id).is_some()
    };
    let active = p.book.index();
    if accepts(active) {
        return Some((active, id));
    }
    if p.view.single {
        return None;
    }
    (0..house?.levels.len())
        .find(|&i| i != active && accepts(i))
        .map(|k| (k, id))
}
impl Viewport {
    pub(crate) fn cancel_click(&mut self) {
        if self.click.take().is_some() {
            self.stats.forget()
        }
    }
    pub(in crate::raum) fn read_report(&mut self) -> Option<Report> {
        self.hit.take()
    }
    pub(crate) fn choose_at(
        &mut self,
        c: &Context,
        p: &Plan,
        area: Rect,
        pos: Pos2,
    ) -> Option<Answer> {
        self.cancel_click();
        self.hit = None;
        if self.staged || !area.contains(pos) || !self.desired.is_some_and(|f| f.big) {
            return None;
        }
        if !self.gpu_active() || self.partial {
            if self.partial && self.slice.modified() {
                return Some(Err("Schnitt wird noch vorbereitet."));
            }
            return Some(Ok(if self.partial {
                self.pick(p, area, pos)
                    .map(|(ix, id)| Hit3d::Element(ix, id))
            } else {
                self.surface(p, area, pos)
            }));
        }
        if !self.settled() {
            return None;
        }
        let pix = c.pixels_per_point();
        let q = (pos - area.min) / area.size();
        let screen = area.size() * pix;
        let sent = Instant::now();
        let Some(rx) = self
            .stats
            .read(c, self.request, [q.x, q.y], [screen.x, screen.y])
        else {
            return Some(Err("Auswahlpunkt außerhalb der Ansicht."));
        };
        self.click = Some(Query {
            pos,
            view: self.desired?,
            version: p.revision.current(),
            request: self.request,
            area,
            before: p.sel,
            all: self.full_detail(),
            sent,
            zoom: pix,
            frame: c.cumulative_pass_nr(),
            rx,
        });
        c.request_repaint();
        None
    }
    pub(crate) fn response(&mut self, c: &Context, p: &Plan, area: Rect) -> Option<Answer> {
        let q = self.click.as_mut()?;
        if !q.valid(
            c,
            p,
            area,
            self.request,
            self.desired,
            self.stats
                .complete
                .load(std::sync::atomic::Ordering::Relaxed),
        ) || self.cpu
            || self.partial
        {
            self.cancel_click();
            return None;
        }
        q.frame = c.cumulative_pass_nr();
        let value = match q.rx.try_recv() {
            Ok(reply) => reply,
            Err(TryRecvError::Empty) if q.sent.elapsed() < Duration::from_secs(2) => {
                c.request_repaint();
                return None;
            }
            Err(_) => {
                self.cancel_click();
                return Some(Err(
                    "Die Grafikkarte hat nicht rechtzeitig geantwortet. Bitte erneut wählen.",
                ));
            }
        };
        let q = self.click.take()?;
        let Some(id) = value.id else {
            return Some(Err("Auswahlpuffer nicht lesbar. Bitte erneut wählen."));
        };
        let item = if id == 0 {
            None
        } else if let Some(key) = element(p, id) {
            Some(key)
        } else {
            return Some(Err(
                "Das Bauteil ist in diesem Modellstand nicht mehr sichtbar.",
            ));
        };
        self.hit = Some(Report {
            id,
            level: item.map_or(p.book.index(), |i| i.0),
            stable: if id == 0 {
                String::new()
            } else {
                p.book.identity.key(&format!("item/{id}"))
            },
            start: q.sent,
            submit: value.issued,
            mapped: value.received,
            delivered: Instant::now(),
            bodies: value.parts,
        });
        Some(Ok(if id == 0 {
            self.cabinet_pixel(p, area, q.pos)
        } else {
            item.map(|(ix, id)| Hit3d::Element(ix, id))
        }))
    }
    pub(crate) fn synchronize(&mut self, p: &Plan, big: bool) {
        let mut next = Visual::default();
        if self.gpu_active() {
            if self.source.as_ref().is_some_and(|s| s.shader_selection) && !self.staged {
                next.keys[0] = p.sel.unwrap_or(0)
            }
            if big && !self.partial {
                self.slice.apply(p, &mut next);
            }
        }
        if next != self.visual {
            self.request = self.request.wrapping_add(1).max(1);
            self.visual = next;
            self.cancel_click();
        }
    }
}
impl Query {
    fn valid(
        &self,
        c: &Context,
        p: &Plan,
        area: Rect,
        request: u64,
        view: Option<Frame>,
        full: bool,
    ) -> bool {
        self.version == p.revision.current()
            && self.before == p.sel
            && self.request == request
            && Some(self.view) == view
            && self.area == area
            && self.all == full
            && self.zoom == c.pixels_per_point()
            && c.cumulative_pass_nr().saturating_sub(self.frame) <= 1
    }
}
#[cfg(test)]
mod tests {
    use super::super::schnitt::Limits;
    use super::*;
    use eframe::egui::{pos2, vec2};
    #[test]
    fn schrank_3d_klick_sprache_und_spaete_antwort() -> Result<(), String> {
        use crate::moebel::schrank::Task;
        use crate::raum::fokus;
        let c = Context::default();
        let mut p = Box::new(Plan::new(&c));
        p.cabinet_case(false)?;
        p.view.single = true;
        let (slot, a, b) = p.twin_cabinets();
        let before = p.book.volumes.furniture.clone();
        let ix = p.book.index();
        let origin = fokus::origin(&p.doc, &p.book);
        let area = Rect::from_min_size(pos2(32., 50.), vec2(910., 630.));
        let mut v = Viewport::default();
        let mut f = Frame::new(&p, 3, area.size(), true);
        f.pitch = std::f32::consts::FRAC_PI_2;
        f.yaw = 0.37;
        f.zoom = 1.1;
        f.pan = [0.02, -0.05];
        v.desired = Some(f);
        v.shown = Some((f, false));
        v.source = Some(Arc::new(Source::new(&p)));
        v.scene = Some(Arc::new(v.source.as_ref().unwrap().build(None)));
        let point = |pt: crate::kern::Pt| {
            let q = pt - origin;
            v.point_for_test(area, [q.x as f32, q.y as f32, 0.])
        };
        let pos = point(a);
        let other = point(b);
        let picked = v.choose_at(&c, &p, area, pos).expect("3D-Klick")?;
        let Some(Hit3d::Cabinet(ref pick)) = picked else {
            panic!("{picked:?}")
        };
        assert_eq!(v.cabinet_pixel(&p, area, pos), picked);
        assert_ne!(v.cabinet_pixel(&p, area, other), picked);
        assert_eq!(v.speech_at(&c, &p, area, Some(pos)), Some(picked.clone()));
        p.pick_model_cabinet(Some(pick.clone()));
        assert_eq!(p.book.index(), ix);
        let Some(Task::Done(report)) = p.cabinet_task("In dieser Spalte vier Regalböden", false)
        else {
            panic!()
        };
        assert!(report?.contains("Spalte 2"));
        assert_ne!(before[slot], p.book.volumes.furniture[slot]);
        assert_eq!(before.last(), p.book.volumes.furniture.last());
        assert_eq!(v.cabinet_pixel(&p, area, pos), None);
        p.undo_cabinet(false)?;
        assert_eq!(before, p.book.volumes.furniture);
        // Geräteantwort mit der Kennung einer freien Dreiecksfläche.
        // Die Position stammt aus dem Klick, nie vom späteren Mauszeiger.
        for stale in [false, true] {
            let sent = Instant::now();
            let (tx, rx) = mpsc::channel();
            v.click = Some(Query {
                pos,
                view: f,
                version: p.revision.current(),
                request: v.request,
                area,
                before: p.sel,
                all: v.full_detail(),
                sent,
                zoom: c.pixels_per_point(),
                frame: c.cumulative_pass_nr(),
                rx,
            });
            tx.send(ResultPoint {
                id: Some(0),
                issued: sent,
                received: sent,
                parts: 12,
            })
            .unwrap();
            if stale {
                v.request += 1;
            }
            assert_eq!(
                v.response(&c, &p, area),
                if stale {
                    None
                } else {
                    Some(Ok(picked.clone()))
                }
            );
        }
        v.partial = true;
        assert!(v.speech_at(&c, &p, area, Some(pos)).is_none());
        Ok(())
    }
    fn scene() -> (Context, Plan) {
        let c = Context::default();
        let mut plan = Plan::new(&c);
        let (d, b) = crate::wohnhaus::project().unwrap();
        plan.show_residence(d, b);
        (c, plan)
    }
    #[test]
    fn projektwechsel_kamera_und_manuelle_auswahl_entwerten_spaete_nachricht() {
        let (c, mut p) = scene();
        let area = Rect::from_min_size(pos2(10., 10.), vec2(720., 510.));
        for mode in 0..10 {
            let mut v = Viewport::default();
            p.select(None);
            v.request = 2;
            let view = Frame::new(&p, 3, area.size(), true);
            v.desired = Some(view);
            let sent = Instant::now();
            let (tx, rx) = mpsc::channel();
            v.click = Some(Query {
                pos: area.center(),
                view,
                request: 2,
                version: p.revision.current(),
                area,
                before: None,
                all: false,
                sent,
                zoom: c.pixels_per_point(),
                frame: c.cumulative_pass_nr(),
                rx,
            });
            let mut id = 127;
            let mut r = area;
            match mode {
                1 => v.request += 1,
                2 => v.desired.as_mut().unwrap().yaw += 0.1,
                3 => p.select(Some(125)),
                4 => r.max.x += 50.,
                5 => v.set_detail(true),
                6 => v.set_cpu(true),
                7 => v.invalidate(),
                8 => id = 0,
                9 => id = 999999,
                _ => (),
            }
            let _ = tx.send(ResultPoint {
                id: Some(id),
                issued: sent,
                received: Instant::now(),
                parts: 121,
            });
            let result = v.response(&c, &p, r);
            match mode {
                0 => assert_eq!(result, Some(Ok(Some(Hit3d::Element(1, 127))))),
                8 => assert_eq!(result, Some(Ok(None))),
                9 => assert!(result.unwrap().is_err()),
                _ => assert!(result.is_none()),
            }
            assert!(v.click.is_none())
        }
    }
    #[test]
    fn ausschnitt_aendert_keine_geometrie_und_keinen_projektstand() {
        let (_, mut p) = scene();
        let before = crate::detail::encode(&p.doc, &p.book);
        let s = Source::for_view(&p, true);
        let serial = p.revision.current();
        p.select(Some(122));
        assert!(s.matches(&p));
        assert!(s.sel.is_none());
        let mut cut = super::super::schnitt::Slice::default();
        let mut v = Visual::default();
        cut.level(&p);
        cut.shade(&p, true);
        cut.apply(&p, &mut v);
        assert_eq!(v.keys[1], 122);
        assert_eq!(v.keys[2], 2);
        assert!((v.hi[2] - 1.35).abs() < 0.0001);
        p.select(Some(127));
        assert!(s.matches(&p));
        cut.bounds = Limits {
            lower: [10., 1., 0.],
            upper: [14., 8., 2.8],
        };
        let mut w = Visual::default();
        cut.apply(&p, &mut w);
        assert_eq!(w.keys[1], 122);
        assert_ne!(w.hi, v.hi);
        assert_eq!(serial, p.revision.current());
        assert_eq!(before, crate::detail::encode(&p.doc, &p.book));
    }
    #[test]
    fn wand_tuer_und_durchsicht_in_derselben_projektion() {
        use crate::raum::{treffer::clipped, V};
        let (_, p) = scene();
        let s = Source::for_view(&p, true).build(None);
        let f = &s.scene;
        let cam = Camera::new(f, 1.05, 0.11, 1300, 800);
        let point =
            crate::kern::Pt::new(12., 4.2) - super::super::super::fokus::origin(&p.doc, &p.book);
        let at = cam.project(V::from(point).z(1.04));
        let mut v = Visual::default();
        let key = |v| clipped(&p, f, &cam, at.0, at.1, v).map(|p| p.1);
        assert_eq!(key(v), Some(122));
        v.keys[1] = 122;
        assert_eq!(key(v), Some(127));
        v.keys[1] = 0;
        let mut cut = super::super::schnitt::Slice::default();
        cut.bounds = Limits {
            lower: [10., 1., -0.01],
            upper: [15., 8., 2.5],
        };
        cut.active = true;
        cut.apply(&p, &mut v);
        assert_eq!(key(v), Some(127));
        v.hi[2] = 0.7;
        assert_eq!(key(v), None)
    }
}
