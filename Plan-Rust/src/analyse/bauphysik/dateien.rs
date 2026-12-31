//! The displayed status is a snapshot. A calculation and an export always
//! verify the actual input bytes again, independently of this display cache.
use bp::{engine::hygro::Solver, klimahaus::static137 as kh};
use eframe::egui;
use std::{
    path::{Path, PathBuf},
    sync::Arc,
    thread::JoinHandle,
    time::{Duration, Instant, SystemTime},
};

#[derive(Clone, Default)]
pub(super) struct Stand {
    pub vorlage: Option<(PathBuf, String)>,
    pub solver: Option<String>,
    pub fehler: String,
    pub programm: String,
}
impl Stand {
    pub fn passend(&self, hash: &str) -> bool {
        self.solver.as_deref() == Some(hash)
    }
}
pub(super) fn solver() -> Result<String, String> {
    solver_mit_sprache(bp::model::Lang::De)
}
pub(super) fn solver_mit_sprache(l: bp::model::Lang) -> Result<String, String> {
    let s = Solver::local();
    // Only the bundled worker can be absent on first use. checked() installs
    // it atomically, then validates the bytes before its digest is published.
    if !s.integrated() && !s.path.is_file() {
        return Err(l.t("Solver fehlt", "Solutore mancante").into());
    }
    s.checked().map_err(|e| e.to_string())?;
    Ok(s.digest)
}
#[derive(Clone, PartialEq, Default)]
struct Datei {
    path: PathBuf,
    status: Option<(u64, SystemTime)>,
}
impl Datei {
    fn neu(p: PathBuf) -> Self {
        let status = p
            .metadata()
            .ok()
            .and_then(|m| Some((m.len(), m.modified().ok()?)));
        Self { path: p, status }
    }
}
#[derive(Default)]
pub(super) struct Kontrolle {
    zeit: Option<Instant>,
    voll: Option<Instant>,
    zuletzt: Option<(Datei, Datei, String)>,
    job: Option<JoinHandle<Stand>>,
    laden: Option<JoinHandle<Result<Arc<kh::Template>, String>>>,
    pub buch: Option<Arc<kh::Template>>,
    pub meldung: String,
    pub wechsel: bool,
    pfad: Option<PathBuf>,
}
impl Kontrolle {
    pub fn tick(
        &mut self,
        ctx: &egui::Context,
        p: Option<&Path>,
        stand: &mut Stand,
        blatt: bool,
        kh_aktiv: bool,
        l: bp::model::Lang,
    ) {
        ctx.request_repaint_after(Duration::from_secs(2));
        if self.pfad.as_deref() != p {
            self.pfad = p.map(Path::to_owned);
            self.buch = None;
            self.zuletzt = None;
            self.zeit = None;
            self.wechsel = true;
            self.meldung.clear();
            stand.vorlage = None;
        }
        if self.job.as_ref().is_some_and(|j| j.is_finished()) {
            let next = self.job.take().unwrap().join().unwrap_or_default();
            if self.zuletzt.is_some() {
                if stand.vorlage != next.vorlage {
                    self.wechsel = true;
                    self.buch = None;
                    self.meldung.clear();
                }
                *stand = next;
            }
        }
        if self.laden.as_ref().is_some_and(|j| j.is_finished()) {
            match self.laden.take().unwrap().join() {
                Ok(Ok(book))
                    if stand
                        .vorlage
                        .as_ref()
                        .is_some_and(|(_, h)| *h == book.sha256) =>
                {
                    self.buch = Some(book);
                    self.meldung.clear();
                }
                Ok(Err(e)) => self.meldung = e,
                _ => {
                    self.meldung = l
                        .t(
                            "Vorlage während des Ladens geändert. Erneut öffnen.",
                            "Modello modificato durante il caricamento. Riaprire.",
                        )
                        .into()
                }
            }
        }
        if blatt && self.buch.is_none() && self.laden.is_none() && self.meldung.is_empty() {
            if let Some((pfad, _)) = &stand.vorlage {
                let pfad = pfad.clone();
                let ctx = ctx.clone();
                self.laden = std::thread::Builder::new()
                    .name("Rechenblatt lesen".into())
                    .stack_size(96 * 1024 * 1024)
                    .spawn(move || {
                        let out = kh::Template::load(Some(&pfad)).map_err(|e| format!("{e:#}"));
                        ctx.request_repaint();
                        out
                    })
                    .map_err(|e| self.meldung = e.to_string())
                    .ok();
            }
        }
        if self.job.is_some()
            || self
                .zeit
                .is_some_and(|t| t.elapsed() < Duration::from_secs(2))
        {
            return;
        }
        self.zeit = Some(Instant::now());
        let s = Solver::local();
        let vorlage = if kh_aktiv {
            p.map(Path::to_owned).or_else(kh::find_template)
        } else {
            None
        };
        let id = (
            Datei::neu(vorlage.clone().unwrap_or_default()),
            Datei::neu(s.path),
            s.digest,
        );
        if self.zuletzt.as_ref() == Some(&id)
            && self
                .voll
                .is_some_and(|t| t.elapsed() < Duration::from_secs(45))
        {
            return;
        }
        if self.zuletzt.as_ref().is_none_or(|v| v.0 != id.0) {
            self.buch = None;
            stand.vorlage = None;
            self.wechsel = true;
        }
        if self
            .zuletzt
            .as_ref()
            .is_none_or(|v| v.1 != id.1 || v.2 != id.2)
        {
            stand.solver = None;
        }
        self.zuletzt = Some(id);
        self.voll = Some(Instant::now());
        let ctx = ctx.clone();
        self.job = std::thread::Builder::new()
            .name("Fachdateien prüfen".into())
            .spawn(move || {
                let mut out = Stand::default();
                match solver_mit_sprache(l) {
                    Ok(hash) => out.solver = Some(hash),
                    Err(e) => out.programm = e,
                }
                if kh_aktiv {
                    match super::fenster::vorlage_mit_sprache(l, vorlage.as_deref()) {
                        Ok(q) => out.vorlage = Some(q),
                        Err(e) => out.fehler = e,
                    }
                }
                ctx.request_repaint();
                out
            })
            .ok();
    }
}
