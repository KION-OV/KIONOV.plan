//! Opt-in für die ChatGPT-Plannutzung. Alle Kontodaten bleiben getrennt von
//! Projektdateien. Ein Fernauftrag braucht eine aktuelle Freigabe und durchläuft
//! denselben CAD-Prüfpfad wie der lokale Agent.
mod auftrag;
mod anbieter;
pub(crate) mod astra;
pub(crate) mod bild;
mod dialog;
pub(crate) mod massauftrag;
mod netz;
pub(crate) mod transkription;
#[cfg(any(windows, test))]
pub(crate) mod gpt_live;
mod oauth;
mod sitzung;
#[cfg(test)]
pub(crate) mod tests; // STR-17: Testkonto auch für den Zugang des Tragwerks
mod tresor;
use crate::app::Plan;
use eframe::egui::Context;
use sitzung::{Key, Profile};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc, Arc,
};
use std::time::Duration;
type Resultat<T> = Result<T, String>;
#[derive(Default, Clone)]
struct Abbruch(Arc<AtomicBool>);
impl Abbruch {
    fn stop(&self) {
        self.0.store(true, Ordering::Release)
    }
    fn check(&self) -> Resultat<()> {
        if self.0.load(Ordering::Acquire) {
            Err("Vorgang abgebrochen.".into())
        } else {
            Ok(())
        }
    }
}
enum Event {
    Accounts(Vec<Profile>, usize, String),
    AgentChoice(Vec<Profile>, usize, String),
    Models(Key, Vec<netz::Model>),
    Test(Key, String, netz::Receipt),
}
struct Work {
    rx: mpsc::Receiver<Resultat<Event>>,
    cancel: Abbruch,
    progress: &'static str,
    can_cancel: bool,
}
#[derive(Default)]
pub(crate) struct Konto {
    provider:Option<anbieter::Provider>,
    draft:anbieter::Provider,
    first:bool,
    open: bool,
    loaded: bool,
    profiles: Vec<Profile>,
    index: usize,
    models: Vec<netz::Model>,
    selected: usize,
    passed: Option<(Key, String)>,
    receipt: Option<netz::Receipt>,
    pub(crate) remote: bool,
    work: Option<Work>,
    note: Option<(String, bool)>,
    pending: Option<auftrag::Pending>,
    active: Option<Abbruch>,
}
impl Drop for Konto {
    fn drop(&mut self) {
        if let Some(task) = self.work.as_ref() {
            if task.can_cancel {
                task.cancel.stop()
            }
        }
        self.cancel_drawing();
    }
}
impl Konto {
    pub(crate) fn offline_screen(&mut self) {
        self.loaded = true;
        self.open = true;
    }
    /// Es läuft kein Auftrag und es liegen keine Kontodaten vor.
    #[cfg(test)]
    pub(crate) fn ohne_zugriff(&self) -> bool {
        self.work.is_none() && self.active.is_none() && self.profiles.is_empty()
    }
    pub(crate) fn showing(&self) -> bool {
        self.open || self.pending.is_some()
    }
    pub(crate) fn running(&self) -> bool {
        self.active.is_some()
    }
    pub(crate) fn cancel_drawing(&mut self) {
        self.pending = None;
        if let Some(cancel) = self.active.take() {
            cancel.stop()
        }
    }
    fn profile(&self) -> Option<&Profile> {
        self.profiles.get(self.index)
    }
    fn picked(&self) -> Option<(Key, netz::Model)> {
        let user = self.profile().filter(|p| p.allowed)?;
        Some((user.key.clone(), self.models.get(self.selected)?.clone()))
    }
    fn verified(&self) -> Option<(Key, netz::Model)> {
        self.picked().filter(|(k, m)| {
            self.passed
                .as_ref()
                .is_some_and(|(key, model)| key == k && model == &m.slug)
        })
    }
    fn reset(&mut self) {
        self.passed = None;
        self.receipt = None;
        self.remote = false;
        self.pending = None;
        self.models.clear();
        self.selected = 0;
        self.note = None;
    }
    fn start(
        &mut self,
        label: &'static str,
        can_cancel: bool,
        f: impl FnOnce(&Abbruch) -> Resultat<Event> + Send + 'static,
    ) {
        if self.work.is_some() || self.active.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        let cancel = Abbruch::default();
        self.work = Some(Work {
            rx,
            cancel: cancel.clone(),
            progress: label,
            can_cancel,
        });
        self.note = None;
        std::thread::spawn(move || {
            let r = f(&cancel);
            let _ = tx.send(r);
        });
    }
    fn reload(&mut self) {
        self.reset();
        self.start("Lokale Konten werden gelesen …", true, |_| {
            let accounts = sitzung::profiles()?;
            let idx = accounts.iter().position(|a| a.astra)
                .or_else(|| accounts.iter().position(|a| a.allowed)).unwrap_or_default();
            Ok(Event::Accounts(accounts, idx, "".into()))
        })
    }
    pub(crate) fn astra_notice(&mut self, message: String) {
        self.note = Some((message, true));
    }
    pub(crate) fn show(&mut self) {
        self.draft=self.provider.clone().unwrap_or_default();
        self.open = true;
        if !self.loaded && self.work.is_none() && self.active.is_none() {
            self.reload();
        }
    }
    fn login(&mut self, known: Option<Key>) {
        self.reset();
        self.start(
            "Anmeldung im Systembrowser abschließen …",
            true,
            move |cancel| {
                let (profiles, idx) = sitzung::sign_in(known, cancel)?;
                let info = if profiles[idx].allowed {
                    "Angemeldet. Jetzt die Kontomodelle abrufen."
                } else {
                    "Angemeldet. Die Freigabe der Plannutzung fehlt."
                };
                Ok(Event::Accounts(profiles, idx, info.into()))
            },
        );
    }
    fn choose_astra(&mut self, key: Key, remember: bool) {
        self.start("Kontowahl wird gespeichert …", false, move |_| {
            let (profiles, idx) = sitzung::choose_astra(key, remember)?;
            let info = if remember {
                format!("Der KI-Agent verwendet Konto {} auf diesem Gerät.", idx + 1)
            } else {
                "Kontowahl aufgehoben.".into()
            };
            Ok(Event::AgentChoice(profiles, idx, info))
        });
    }
    fn signout(&mut self, key: Key) {
        self.reset();
        self.start("Sitzung wird beendet …",false,move|_|{
            let (profiles,idx,confirmed)=sitzung::sign_out(key)?;
            let msg=if confirmed{"Abgemeldet. Die Registrierung bleibt für eine erneute Anmeldung erhalten."}
                else{"Lokal abgemeldet. Widerruf bei OpenAI nicht bestätigt. Bitte die Verbindung auch in ChatGPT prüfen."};
            Ok(Event::Accounts(profiles,idx,msg.into()))
        })
    }
    fn fetch(&mut self, key: Key) {
        self.reset();
        self.start("Freigegebene Modelle abrufen …", true, move |cancel| {
            let token = sitzung::access(&key, cancel)?;
            cancel.check()?;
            Ok(Event::Models(key, netz::models(&token)?))
        });
    }
    fn verify(&mut self, key: Key, slug: String) {
        self.remote = false;
        self.passed = None;
        self.receipt = None;
        self.start(
            "Verschiebung im Testplan berechnen …",
            true,
            move |cancel| {
                let (rules, text) = auftrag::test_input()?;
                let access = sitzung::access(&key, cancel)?;
                let (answer, receipt) = netz::measured(&access, &slug, &rules, &text, cancel)?;
                auftrag::check_test(&answer)?;
                Ok(Event::Test(key, slug, receipt))
            },
        )
    }
    fn apply_event(&mut self, e: Event) -> Resultat<()> {
        match e {
            Event::Accounts(accounts, idx, msg) => {
                // A direct-mode hint can arrive while the local profiles are loading.
                let notice = self.note.take();
                self.reset();
                self.note = notice;
                self.profiles = accounts;
                self.index = idx;
                self.loaded = true;
                if !msg.is_empty() {
                    self.note = Some((msg, false))
                }
            }
            Event::AgentChoice(accounts, idx, msg) => {
                if !self.profile().is_some_and(|old| {
                    accounts.get(idx).is_some_and(|p| p.key == old.key && p.allowed && p.logged_in)
                }) {
                    self.reset();
                }
                self.profiles = accounts;
                self.index = idx;
                self.loaded = true;
                self.note = Some((msg, false));
            }
            Event::Models(key, models) => {
                if !self.profile().is_some_and(|p| p.key == key && p.allowed) {
                    return Err("Konto gewechselt.".into());
                }
                self.selected = ["gpt-6.3-astra", "gpt-6.2-sol"]
                    .iter()
                    .find_map(|s| models.iter().position(|m| m.slug == *s))
                    .unwrap_or_default();
                self.models = models;
                self.note = Some((
                    "Prüfe das gewählte Modell jetzt mit dem Testauftrag.".into(),
                    false,
                ));
            }
            Event::Test(key, slug, receipt) => {
                if !self
                    .picked()
                    .is_some_and(|(k, m)| k == key && m.slug == slug)
                {
                    return Err("Modell zwischenzeitlich geändert.".into());
                }
                self.receipt = Some(receipt);
                self.passed = Some((key, slug));
                self.note=Some(("Geprüft. Fenster 21 um 125 mm nach rechts versetzt. Breite und übrige Bauteile sind unverändert.".into(),false))
            }
        }
        Ok(())
    }
    fn poll(&mut self, ctx: &Context) {
        let Some(task) = self.work.as_ref() else {
            return;
        };
        ctx.request_repaint_after(Duration::from_millis(100));
        let result = match task.rx.try_recv() {
            Ok(r) => r,
            Err(mpsc::TryRecvError::Empty) => return,
            Err(_) => Err("Kontoverbindung wurde unterbrochen.".into()),
        };
        let cancelled = task.cancel.check().is_err();
        self.work = None;
        if cancelled {
            self.note = Some((
                "Vorgang abgebrochen. Es wurde keine Zeichnung geändert.".into(),
                false,
            ));
            return;
        }
        if let Err(e) = result.and_then(|m| self.apply_event(m)) {
            self.note = Some((e, true))
        }
    }
}
impl Plan {
    pub(crate) fn konto_ui(&mut self, c: &Context) {
        self.konto.poll(c);
        if self.konto.open {
            self.konto.dialog(c)
        } else if self.konto.pending.is_some() {
            self.consent(c)
        }
    }
}
