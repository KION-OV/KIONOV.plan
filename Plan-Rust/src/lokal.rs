use crate::{
    agent,
    kern::{Doc, Op},
};
use std::{
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    path::PathBuf,
    process::{Child, Command, Stdio},
    thread,
    time::{Duration, Instant},
};

#[cfg(windows)]
mod job {
    use std::ffi::c_void;
    use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle, RawHandle};
    use std::process::Child;
    use std::ptr::null;

    // Win32 JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE ist nur für die erweiterte
    // Limit-Struktur zulässig. SIZE_T und ULONG_PTR folgen der Zeigerbreite.
    const EXTENDED_LIMIT_INFORMATION: i32 = 9;
    const KILL_ON_JOB_CLOSE: u32 = 0x2000;

    #[repr(C)]
    #[derive(Default)]
    struct BasicLimits {
        process_time: i64,
        job_time: i64,
        flags: u32,
        min_working_set: usize,
        max_working_set: usize,
        process_limit: u32,
        affinity: usize,
        priority_class: u32,
        scheduling_class: u32,
    }

    #[repr(C)]
    #[derive(Default)]
    struct ExtendedLimits {
        basic: BasicLimits,
        io_counters: [u64; 6],
        process_memory: usize,
        job_memory: usize,
        peak_process_memory: usize,
        peak_job_memory: usize,
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn CreateJobObjectW(attributes: *const c_void, name: *const u16) -> RawHandle;
        fn SetInformationJobObject(
            job: RawHandle,
            class: i32,
            info: *const ExtendedLimits,
            size: u32,
        ) -> i32;
        fn AssignProcessToJobObject(job: RawHandle, process: RawHandle) -> i32;
    }

    pub(super) fn prepare() -> Option<OwnedHandle> {
        // SAFETY: Nullzeiger für beide optionalen Parameter erzeugen einen
        // unbenannten Job mit nicht vererbbarem Handle. Nur die GUI hält es.
        let raw = unsafe { CreateJobObjectW(null(), null()) };
        if raw.is_null() {
            return None;
        }
        // SAFETY: Der erfolgreiche Aufruf liefert uns ein neu angelegtes Handle.
        let handle = unsafe { OwnedHandle::from_raw_handle(raw) };
        let mut info = ExtendedLimits::default();
        info.basic.flags = KILL_ON_JOB_CLOSE;
        // SAFETY: Das Handle bleibt offen. Der Puffer hat das zu Klasse 9
        // gehörende C-Layout und ist für die Dauer des Aufrufs gültig.
        let ok = unsafe {
            SetInformationJobObject(
                handle.as_raw_handle(),
                EXTENDED_LIMIT_INFORMATION,
                &info,
                std::mem::size_of::<ExtendedLimits>() as u32,
            )
        };
        (ok != 0).then_some(handle)
    }

    pub(super) fn attach(handle: &OwnedHandle, child: &Child) -> bool {
        // SAFETY: Beide Handles sind ausgeliehen und gültig. Kein Zugriff
        // über eine PID, die inzwischen einem anderen Prozess gehören könnte.
        unsafe { AssignProcessToJobObject(handle.as_raw_handle(), child.as_raw_handle()) != 0 }
    }
}

pub struct Backend {
    port: u16,
    child: Option<Child>,
    #[cfg(windows)]
    _job: Option<std::os::windows::io::OwnedHandle>,
}
impl Drop for Backend {
    fn drop(&mut self) {
        if let Some(mut c) = self.child.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}
fn runtime() -> (PathBuf, PathBuf) {
    let server = std::env::var_os("KIONOV_LLAMA_SERVER").map(PathBuf::from);
    let weights = std::env::var_os("KIONOV_GGUF").map(PathBuf::from);
    let paths = |base: PathBuf| {
        let bin = server
            .clone()
            .unwrap_or_else(|| base.join("b13171/llama-server.exe"));
        let model = weights
            .clone()
            .unwrap_or_else(|| base.join("Qwen3.5-9B-Q4_K_M.gguf"));
        (bin, model)
    };
    // Auch nach dem Verschieben des Gesamtordners: relativ zur laufenden EXE
    // suchen, unabhängig vom Startverzeichnis oder einem geöffneten Projekt.
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let roots = dir.ancestors().take(7).filter_map(|root| {
                if root.ends_with("Bau-Fachapps/Plan-Rust") {
                    root.parent()?.parent().map(PathBuf::from)
                } else if root.file_name()?.to_str()?.eq_ignore_ascii_case("AI OS") {
                    Some(root.to_path_buf())
                } else {
                    None
                }
            });
            let adjacent = dir.ancestors().take(2).map(|p| p.join("AI OS"));
            for root in roots.chain(adjacent) {
                let pair = paths(root.join("Grat/engine/runtime"));
                if pair.0.is_file() && pair.1.is_file() {
                    return pair;
                }
            }
        }
    }
    paths(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../Grat/engine/runtime"))
}
pub fn available() -> bool {
    let (bin, m) = runtime();
    std::env::var_os("KIONOV_LLM_PORT").is_some() || (bin.is_file() && m.is_file())
}
impl Backend {
    pub fn launch() -> Result<Self, String> {
        Self::launch_while(|| true)
    }
    pub fn launch_while(active: impl Fn() -> bool) -> Result<Self, String> {
        let check = || {
            if active() {
                Ok(())
            } else {
                Err("Start der lokalen KI abgebrochen.")
            }
        };
        check()?;
        if let Ok(p) = std::env::var("KIONOV_LLM_PORT") {
            let port = p
                .parse::<u16>()
                .ok()
                .filter(|n| *n > 0)
                .ok_or("Ungültiger lokaler KI-Port")?;
            return Ok(Self {
                port,
                child: None,
                #[cfg(windows)]
                _job: None,
            });
        }
        let (bin, weights) = runtime();
        if !bin.is_file() || !weights.is_file() {
            return Err("Lokales Modell fehlt. KIONOV_LLAMA_SERVER und KIONOV_GGUF setzen oder KIONOV_LLM_PORT für einen lokalen Dienst wählen.".into());
        }
        let port = TcpListener::bind("127.0.0.1:0")
            .and_then(|l| l.local_addr())
            .map_err(|e| e.to_string())?
            .port();
        let mut process = Command::new(bin);
        process
            .args([
                "--offline",
                "--host",
                "127.0.0.1",
                "--port",
                &port.to_string(),
                "-t",
                "4",
                "-np",
                "1",
                "-c",
                "8192",
                "--reasoning",
                "off",
                "--no-warmup",
                "--alias",
                "kionov-local",
                "-m",
            ])
            .arg(weights)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            process.creation_flags(0x08000000);
        }
        #[cfg(windows)]
        let prepared = job::prepare();
        check()?;
        let child = process
            .spawn()
            .map_err(|e| format!("Lokales Sprachmodell nicht gestartet. {e}"))?;
        // Ein äußerer Job kann die Zuordnung verweigern. Dann greift weiterhin
        // der reguläre Drop-Pfad mit Child::kill und Child::wait.
        #[cfg(windows)]
        let guard = prepared.filter(|j| job::attach(j, &child));
        let mut backend = Self {
            port,
            child: Some(child),
            #[cfg(windows)]
            _job: guard,
        };
        let until = Instant::now() + Duration::from_secs(110);
        while Instant::now() < until {
            check()?;
            if let Some(status) = backend
                .child
                .as_mut()
                .unwrap()
                .try_wait()
                .map_err(|e| e.to_string())?
            {
                return Err(format!(
                    "Der lokale Modelldienst wurde vorzeitig beendet ({status})."
                ));
            }
            if let Ok(mut c) = TcpStream::connect_timeout(
                &([127, 0, 0, 1], port).into(),
                Duration::from_millis(450),
            ) {
                let _ = c.set_read_timeout(Some(Duration::from_millis(450)));
                let _ = c.write_all(
                    b"GET /health HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n",
                );
                let mut buf = [0; 160];
                if let Ok(n) = c.read(&mut buf) {
                    if String::from_utf8_lossy(&buf[..n]).starts_with("HTTP/1.1 200") {
                        return Ok(backend);
                    }
                }
            }
            thread::sleep(Duration::from_millis(200));
        }
        Err("Der lokale Modelldienst antwortet nicht rechtzeitig.".into())
    }
    /// STR-17 · Platzhalter für Tests, ohne Prozess und ohne Verbindung.
    #[cfg(test)]
    pub(crate) fn probe() -> std::sync::Arc<Self> {
        std::sync::Arc::new(Self {
            port: 0,
            child: None,
            #[cfg(windows)]
            _job: None,
        })
    }
    pub fn connection(&self) -> (u16, String) {
        let model = if self.child.is_some() {
            "kionov-local".to_owned()
        } else {
            std::env::var("KIONOV_LLM_MODEL").unwrap_or_default()
        };
        (self.port, model)
    }
    pub fn ask(&self, doc: &Doc, id: Option<u32>, text: &str) -> Result<Vec<Op>, String> {
        let (port, model) = self.connection();
        agent::ask(port, &model, text, doc, id)
    }
}
