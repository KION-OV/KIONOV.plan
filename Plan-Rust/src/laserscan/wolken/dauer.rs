//! QA-05: Punktwolke im Dauerbetrieb. Dieselbe Ansicht, dieselben Gesten und
//! GPU-Puffer wie im Aufmaß. Die synthetische Kacheldatei liegt außerhalb des
//! Quellprojekts, damit keine großen Messdaten im Repository landen.
use super::*;
use aufmasskern::kacheln::haus;
pub(crate) struct Wolke {
    viewer: Viewer,
}
fn vorbereiten(pr: &Progress, datei: &std::path::Path) -> Result<PreparedCloud> {
    let s = haus::source();
    let cached = datei.exists();
    if !cached {
        pr.start(haus::COUNT);
        let mut last = 0;
        cache::write_to(datei, &s, pr, |w| {
            haus::generate(w, |n| {
                pr.add((n - last) as usize);
                last = n;
                pr.check()
            })
        })?;
    }
    cache::open(datei, &s, cached)
}
impl Wolke {
    pub(crate) fn oeffnen(c: &Context, datei: PathBuf) -> Self {
        let mut viewer = Viewer::default();
        viewer.launch(c, move |pr| vorbereiten(pr, &datei));
        Self { viewer }
    }
    pub(crate) fn zeigen(&mut self, c: &Context, p: &Plan) {
        egui::CentralPanel::default().show(c, |ui| {
            let w = ui.available_width();
            let h = ui.available_height() - 170.;
            self.viewer.show(ui, w, h, &Scene::default(), p);
        });
    }
    pub(crate) fn fehler(&self) -> Option<String> {
        self.viewer.bad.then(|| self.viewer.note.clone())
    }
    /// Punktdatei geöffnet und Übersicht auf der GPU.
    pub(crate) fn bereit(&self) -> bool {
        self.viewer
            .stream
            .as_ref()
            .is_some_and(|s| s.stats.frames.load(Ordering::Acquire) > 0)
    }
    pub(crate) fn flaeche(&self) -> Option<Rect> {
        self.viewer.last_rect
    }
    pub(crate) fn drehung(&self) -> f64 {
        self.viewer.view.yaw
    }
    /// Wie die Schaltflächen „Übersicht“ und „Vorne“ mit anschließender
    /// Annäherung an die Fassade.
    pub(crate) fn ansicht(&mut self, detail: bool) {
        self.viewer.view = if detail {
            View {
                pitch: 0.,
                yaw: 0.,
                zoom: 67.,
                pan: Vec2::ZERO,
            }
        } else {
            View::default()
        };
    }
    /// Für die aktuelle Kamera sind alle gewünschten Kacheln geladen.
    pub(crate) fn vollstaendig(&self) -> bool {
        self.viewer.stream.as_ref().is_some_and(|s| {
            s.error.is_none()
                && s.scheduled.is_some()
                && s.scheduled == s.last
                && s.blocks.len() == s.desired.len()
        })
    }
}
