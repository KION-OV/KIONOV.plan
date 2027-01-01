use super::*;
use eframe::egui::Ui;
use serde::{Deserialize, Serialize};
use std::io::Read;
use std::path::PathBuf;
use url::{Host, Url};

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(super) enum Mode {
    #[default]
    Manual,
    Chat,
    Builtin,
    Local,
    Server,
}
#[derive(Default, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Provider {
    pub(super) mode: Mode,
    pub(super) base: String,
    pub(super) model: String,
}
impl Provider {
    fn path() -> Resultat<PathBuf> {
        #[cfg(windows)]
        let home = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
        #[cfg(not(windows))]
        let home = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|v| PathBuf::from(v).join(".config")));
        Ok(home
            .filter(|p| p.is_absolute())
            .ok_or("Benutzerordner fehlt.")?
            .join("KIONOV/Plan/ki.json"))
    }
    fn endpoint(&self) -> Resultat<Url> {
        let mut u = Url::parse(self.base.trim()).map_err(|_| "Basis-URL prüfen.")?;
        if !u.has_host()
            || !u.username().is_empty()
            || u.password().is_some()
            || u.query().is_some()
            || u.fragment().is_some()
            || self.base.len() > 512
        {
            return Err("Nur die Basis-URL ohne Anmeldedaten oder Parameter eingeben.".into());
        }
        let local = match u.host() {
            Some(Host::Ipv4(a)) => a.is_loopback(),
            Some(Host::Ipv6(a)) => a.is_loopback(),
            Some(Host::Domain("localhost")) => {
                u.set_host(Some("127.0.0.1"))
                    .map_err(|_| "Lokale Adresse prüfen.")?;
                true
            }
            _ => false,
        };
        if self.mode == Mode::Local && !local {
            return Err("Lokale Modelle brauchen eine Loopback-Adresse.".into());
        }
        if !(u.scheme() == "https" || local && u.scheme() == "http") {
            return Err("Für Modellserver außerhalb dieses Geräts HTTPS verwenden.".into());
        }
        if self.model.is_empty()
            || self.model.len() > 160
            || self
                .model
                .chars()
                .any(|c| c.is_control() || c.is_whitespace())
            || self.model.starts_with("sk-")
        {
            return Err("Modellkennung ohne Zugangsdaten eingeben.".into());
        }
        let path = u.path().trim_end_matches('/');
        let path = if path.is_empty() { "/v1" } else { path };
        if path.ends_with("/chat/completions") {
            return Err("Nur die Basis-URL bis einschließlich /v1 eingeben.".into());
        }
        u.set_path(&format!("{path}/chat/completions"));
        Ok(u)
    }
    pub(super) fn label(&self) -> &'static str {
        match self.mode {
            Mode::Manual => "Ohne KI",
            Mode::Chat => "ChatGPT",
            Mode::Builtin=>"Lokales CAD-Modell",
            Mode::Local => "Lokales Modell",
            Mode::Server => "Modellserver",
        }
    }
    pub(super) fn ask(&self, rules: &str, data: &str, stop: &Abbruch) -> Resultat<astra::Reply> {
        stop.check()?;
        if self.mode==Mode::Builtin{
            let service=crate::lokal::Backend::launch_while(||stop.check().is_ok())?;
            let(port,model)=service.connection();
            let local=Self{mode:Mode::Local,base:format!("http://127.0.0.1:{port}/v1"),model};
            let reply=local.ask(rules,data,stop);
            drop(service);
            return reply;
        }
        let url = self.endpoint()?;
        netz::tls_provider();
        let http: ureq::Agent = ureq::Agent::config_builder()
            .proxy(None)
            .max_redirects(0)
            .timeout_connect(Some(Duration::from_secs(8)))
            .timeout_global(Some(Duration::from_secs(120)))
            .build()
            .into();
        let response=http.post(url.as_str()).send_json(serde_json::json!({
            "model":self.model,"stream":false,"messages":[{"role":"system","content":rules},{"role":"user","content":data}]
        })).map_err(|_|"Modell nicht erreichbar oder Anfrage abgelehnt. Adresse und Modell prüfen.")?;
        if response.status().as_u16() != 200 {
            return Err("Modellserver hat den Auftrag abgelehnt.".into());
        }
        let mut buf = Vec::new();
        response
            .into_body()
            .into_reader()
            .take(1_048_577)
            .read_to_end(&mut buf)
            .map_err(|_| "Antwort unterbrochen.")?;
        stop.check()?;
        if buf.len() > 1_048_576 {
            return Err("Modellantwort zu groß.".into());
        }
        let v: serde_json::Value =
            serde_json::from_slice(&buf).map_err(|_| "Ungültige Modellantwort.")?;
        if v["model"].as_str() != Some(self.model.as_str()) {
            return Err("Gewähltes Modell nicht bestätigt.".into());
        }
        let choice = &v["choices"][0];
        if choice["finish_reason"] != "stop" {
            return Err("Unvollständige Modellantwort.".into());
        }
        let text = choice["message"]["content"]
            .as_str()
            .filter(|s| !s.trim().is_empty())
            .ok_or("Leere Modellantwort.")?;
        Ok(astra::Reply {
            text: text.to_owned(),
            tokens: v["usage"]["total_tokens"].as_u64().unwrap_or(0),
        })
    }
}
impl Konto {
    /// Anbieterwahl beim Programmstart. Die Fensterprobe läuft ohne KI und
    /// liest weder die Einstellung noch die Konten dieses Rechners.
    pub(crate) fn starten(&mut self, probe: bool) {
        if probe {
            self.ohne_ki()
        } else {
            self.init_provider()
        }
    }
    /// Nur die isolierte Sprachprobe. Weder Anbieterdatei noch Konten laden.
    pub(crate) fn lokale_sprachprobe(&mut self) {
        self.ohne_ki();
        self.provider.as_mut().unwrap().mode=Mode::Builtin;
    }
    pub(crate) fn ohne_ki(&mut self) {
        *self = Self::default();
        self.provider = Some(Provider::default());
        // Gilt als geladen. `show` liest dann keine Konten nach.
        self.loaded = true;
    }
    /// Dialog des ersten Starts ohne Zugriff auf gespeicherte Konten.
    pub(crate) fn erststart_ansicht(&mut self) {
        self.ohne_ki();
        self.erststart();
    }
    fn erststart(&mut self) {
        self.provider = Some(Provider::default());
        self.first = true;
        self.show();
    }
    fn init_provider(&mut self) {
        let loaded = Provider::path()
            .ok()
            .and_then(|path| std::fs::read(path).ok())
            .and_then(|v| serde_json::from_slice::<Provider>(&v).ok())
            .filter(|p| !matches!(p.mode, Mode::Local | Mode::Server) || p.endpoint().is_ok());
        if let Some(p) = loaded {
            self.draft = p.clone();
            self.provider = Some(p)
        } else {
            self.erststart()
        }
    }
    pub(crate) fn provider_label(&self) -> &'static str {
        self.provider
            .as_ref()
            .map(Provider::label)
            .unwrap_or(if self.remote { "ChatGPT" } else { "Lokal" })
    }
    pub(crate) fn builtin(&self)->bool{self.provider.as_ref().is_some_and(|p|p.mode==Mode::Builtin)}
    pub(crate) fn manual(&self) -> bool {
        self.provider
            .as_ref()
            .is_some_and(|p| p.mode == Mode::Manual)
    }
    pub(crate) fn configured(&self) -> bool {
        self.provider.is_some()
    }
    pub(super) fn endpoint_provider(&self) -> Option<&Provider> {
        self.provider
            .as_ref()
            .filter(|p| matches!(p.mode, Mode::Builtin | Mode::Local | Mode::Server))
    }
    fn save_choice(&mut self) -> Resultat<()> {
        let mut p = self.draft.clone();
        if matches!(p.mode, Mode::Local | Mode::Server) {
            p.model = p.model.trim().into();
            p.base = p.base.trim().into();
            p.endpoint()?;
        } else {
            p.base.clear();
            p.model.clear();
            if p.mode==Mode::Builtin{p.model="Lokales CAD-Modell".into();}
        }
        let path = Provider::path()?;
        let bytes = serde_json::to_vec(&p).map_err(|_| "Einstellung ungültig.")?;
        std::fs::create_dir_all(path.parent().unwrap())
            .and_then(|_| std::fs::write(path, bytes))
            .map_err(|_| "KI-Einstellung konnte nicht gespeichert werden.")?;
        if self.provider.as_ref() != Some(&p) {
            self.reset();
        }
        self.provider = Some(p.clone());
        self.draft = p;
        self.first = false;
        self.note = Some((format!("{} gewählt.", self.provider_label()), false));
        Ok(())
    }
    pub(super) fn settings(&mut self, ui: &mut Ui) {
        ui.heading(if self.first {
            "Wie möchtest du planen?"
        } else {
            "KI-Agent"
        });
        ui.horizontal_wrapped(|ui| {
            for (m, name) in [
                (Mode::Manual, "Ohne KI"),
                (Mode::Chat, "ChatGPT"),
                (Mode::Builtin, "Lokales CAD-Modell"),
                (Mode::Local, "Lokale Adresse"),
                (Mode::Server, "Modellserver"),
            ] {
                if ui.selectable_value(&mut self.draft.mode, m, name).changed() {
                    self.draft.base = if m == Mode::Local {
                        "http://127.0.0.1:11434/v1".into()
                    } else {
                        String::new()
                    };
                    self.draft.model.clear();
                }
            }
        });
        let chat = self.draft.mode == Mode::Chat;
        match self.draft.mode {
            Mode::Manual => {
                ui.label("Zeichnen und Maßbefehle bleiben verfügbar. Später unter „KI und Konto“ einrichten.");
            }
            Mode::Builtin=>{ui.small("Verwendet die lokale CAD-Laufzeit. Für einen eigenen Dienst „Lokale Adresse“ wählen.");}
            Mode::Chat => {
                ui.small("Vorhandene Anmeldungen bleiben erhalten. Für Planaufträge das Kontomodell prüfen.");
            }
            _ => {
                ui.label("Basis-URL");
                ui.text_edit_singleline(&mut self.draft.base);
                ui.label("Modellkennung");
                ui.text_edit_singleline(&mut self.draft.model);
                ui.small("Chat Completions · ohne Zugangsdaten. Im Zeichengespräch gehen Text, Verlauf und Bauteildaten direkt an diese Adresse.");
            }
        }
        let login = chat && self.loaded && !self.profiles.iter().any(|p| p.logged_in);
        let label = if login {
            "Mit ChatGPT anmelden"
        } else if self.draft.mode == Mode::Manual {
            "Ohne KI weiter"
        } else {
            "Auswahl speichern"
        };
        ui.horizontal_wrapped(|ui| {
            if ui.button(label).clicked() {
                match self.save_choice() {
                    Err(e) => self.note = Some((e, true)),
                    Ok(()) if login => self.login(None),
                    Ok(()) if !chat => self.open = false,
                    _ => {}
                }
            }
            if ui.button("Später").clicked() {
                self.open = false;
            }
        });
        if chat && !login && self.provider.as_ref().is_some_and(|p| p.mode == Mode::Chat) {
            self.details(ui)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wechsel_sperrt_alten_auftrag(){
        let(mut p,c)=super::super::tests::plan();
        p.konto.remote=false;
        p.konto.provider=Some(Provider{mode:Mode::Server,base:"https://example.invalid/v1".into(),model:"probe".into()});
        p.start_ai(&c);
        let pending=p.konto.pending.as_ref().unwrap();
        assert!(pending.key.is_none());
        assert!(p.check_consent(pending).is_ok());
        p.konto.provider.as_mut().unwrap().model="anderes".into();
        assert!(p.check_consent(pending).is_err());
    }
    #[test]
    fn lokaler_agent_ohne_konto_und_ohne_ausweichanbieter() {
        use std::{io::Write, net::TcpListener};
        let socket = TcpListener::bind("127.0.0.1:0").unwrap();
        let mut p = Provider {
            mode: Mode::Local,
            base: format!("http://{}/v1", socket.local_addr().unwrap()),
            model: "probe".into(),
        };
        let mut k = Konto::default();
        k.provider = Some(Provider::default());
        assert!(k.astra_account().is_err());
        k.provider = Some(p.clone());
        let a = k.astra_account().unwrap();
        let peer = std::thread::spawn(move || {
            let (mut client, _) = socket.accept().unwrap();
            client
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let mut data = Vec::new();
            while !String::from_utf8_lossy(&data).contains("Testwand") {
                let mut part = [0; 4096];
                let n = client.read(&mut part).unwrap();
                assert!(n > 0);
                data.extend_from_slice(&part[..n]);
            }
            let request = String::from_utf8_lossy(&data);
            assert!(request.starts_with("POST /v1/chat/completions "));
            assert!(!request.to_lowercase().contains("authorization:"));
            let body = r#"{"model":"probe","choices":[{"finish_reason":"stop","message":{"content":"OK"}}]}"#;
            write!(
                client,
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            )
            .unwrap();
        });
        a.ask(
            &astra::Cancel::default(),
            "Testwand".into(),
            false,
            astra::Subject::Wall,
            |_, r| assert_eq!(r.unwrap().text, "OK"),
        )
        .unwrap();
        peer.join().unwrap();
        p.base = "https://example.invalid/v1".into();
        assert!(p.endpoint().is_err());
        p.mode = Mode::Server;
        assert!(p.endpoint().is_ok());
        p.base = "https://user:pass@example.invalid/v1".into();
        assert!(p.endpoint().is_err());
        p.base = "https://example.invalid/v1?key=x".into();
        assert!(p.endpoint().is_err());
    }
}
