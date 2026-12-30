//! Eine Bildfreigabe gilt genau für eine Kontositzung, ein Modell und einen
//! bereits gezeigten Ausschnitt. Keine Bildpfade oder Werkzeuge im Auftrag.
use super::*;

pub(crate) struct Approval {
    key: Key,
    model: netz::Model,
    account: String,
    rules: &'static str,
    task: String,
    crop: Arc<[u8]>,
}
impl Konto {
    pub(super) fn external_target(&self) -> Resultat<(Key, netz::Model)> {
        if self.work.is_some() || self.running() || self.showing() {
            return Err("Ein weiterer Kontoauftrag läuft. Später erneut prüfen.".into());
        }
        if !self.remote || !self.profile().is_some_and(|p| p.logged_in) {
            return Err("Unter „KI und Konto“ beim Planungsassistenten ChatGPT einschalten und den Testauftrag ausführen.".into());
        }
        self.verified()
            .ok_or_else(|| "Zuerst ein Kontomodell wählen und mit dem Testauftrag prüfen.".into())
    }
    /// STR-17 · Kennung des geprüften Kontomodells oder der Grund, warum gerade
    /// keine externe Anfrage möglich ist.
    pub(crate) fn externes_modell(&self) -> Resultat<String> {
        self.external_target().map(|(_, m)| m.slug)
    }
    /// Reine Textaufträge enthalten keinen Bildteil. Die leere Arc dient
    /// demselben Freigabeabgleich wie ein konkreter, angezeigter Ausschnitt.
    pub(crate) fn stage_concept(
        &self,
        rules: &'static str,
        task: String,
        crop: Arc<[u8]>,
    ) -> Resultat<Approval> {
        let (key, model) = self.external_target()?;
        if !model.slug.to_lowercase().contains("astra") {
            return Err("Für den Entwurf unter KI und Konto GPT-6.3 Astra wählen und testen.".into());
        }
        if task.trim().is_empty() || task.len() > 1600 {
            return Err(
                "Auftrag oder Grundstück zu umfangreich. Text kürzen oder Kontur vereinfachen."
                    .into(),
            );
        }
        if !crop.is_empty() {
            return self.stage_image(rules, task, crop);
        }
        Ok(Approval {
            account: self.profile().unwrap().name.clone(),
            key,
            model,
            rules,
            task,
            crop,
        })
    }
    pub(crate) fn stage_image(
        &self,
        rules: &'static str,
        task: String,
        crop: Arc<[u8]>,
    ) -> Resultat<Approval> {
        let (key, model) = self.external_target()?;
        if !crop.starts_with(b"\x89PNG\r\n\x1a\n")
            || crop.len() > 4 * 1024 * 1024
            || task.len() > 1600
            || task.trim().is_empty()
        {
            return Err("Ausschnitt oder Messwerte fehlen. Bild erneut eingrenzen.".into());
        }
        Ok(Approval {
            account: self.profile().unwrap().name.clone(),
            key,
            model,
            rules,
            task,
            crop,
        })
    }
}
impl Approval {
    pub(crate) fn profile(&self) -> (&str, &str, &str) {
        (&self.account, &self.model.name, &self.model.slug)
    }
    pub(crate) fn details(&self) -> (&str, &str) {
        (self.rules, &self.task)
    }
    pub(crate) fn recheck(&self, k: &Konto, task: &str, crop: &Arc<[u8]>) -> Resultat<()> {
        if k.external_target()? != (self.key.clone(), self.model.clone())
            || self.task != task
            || !Arc::ptr_eq(&self.crop, crop)
        {
            return Err("Ausschnitt, Maße oder Modell geändert. Freigabe erneut prüfen.".into());
        }
        Ok(())
    }
    pub(crate) fn send(
        self,
        k: &Konto,
        task: &str,
        crop: &Arc<[u8]>,
        c: &Context,
    ) -> Resultat<Flight> {
        self.recheck(k, task, crop)?;
        let cancel = Abbruch::default();
        let con = cancel.clone();
        let ctx = c.clone();
        let (tx, rx) = mpsc::channel();
        let key = self.key.clone();
        let model = self.model.clone();
        std::thread::spawn(move || {
            let result = (|| {
                let token = sitzung::access(&self.key, &con)?;
                let answer = if self.crop.is_empty() {
                    netz::stream(&token, &self.model.slug, self.rules, &self.task, &con)?
                } else {
                    netz::image(
                        &token,
                        &self.model.slug,
                        self.rules,
                        &self.task,
                        &self.crop,
                        &con,
                    )?
                };
                con.check()?;
                Ok(answer)
            })();
            let _ = tx.send(result);
            ctx.request_repaint()
        });
        Ok(Flight {
            key,
            model,
            cancel,
            rx,
        })
    }
}
pub(crate) struct Flight {
    key: Key,
    model: netz::Model,
    cancel: Abbruch,
    rx: mpsc::Receiver<Resultat<String>>,
}
impl Drop for Flight {
    fn drop(&mut self) {
        self.cancel.stop();
    }
}
impl Flight {
    pub(crate) fn poll(&self, k: &Konto) -> Option<Resultat<String>> {
        if k.external_target().ok() != Some((self.key.clone(), self.model.clone())) {
            self.cancel.stop();
            return Some(Err("Konto oder Modell geändert. Antwort verworfen.".into()));
        }
        match self.rx.try_recv() {
            Ok(v) => Some(v),
            Err(mpsc::TryRecvError::Empty) => None,
            Err(_) => Some(Err("Bildprüfung unterbrochen.".into())),
        }
    }
}
