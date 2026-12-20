//! Diktat und fortlaufende Aufnahme im RAM. Nur nach Aktivierung durch den Benutzer.
#[cfg(any(windows, test))]
use std::time::Duration;
use std::time::Instant;
#[cfg(any(windows, test))]
const RATE: u32 = 16_000;

#[cfg(any(windows, test))]
pub(crate) fn wav(samples: &[i16]) -> Vec<u8> {
    // Mono-PCM mit 16 kHz.
    let bytes = (samples.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + bytes as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + bytes).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16_u32.to_le_bytes());
    out.extend_from_slice(&1_u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1_u16.to_le_bytes()); // Mono
    out.extend_from_slice(&RATE.to_le_bytes());
    out.extend_from_slice(&(RATE * 2).to_le_bytes());
    out.extend_from_slice(&2_u16.to_le_bytes());
    out.extend_from_slice(&16_u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&bytes.to_le_bytes());
    for sample in samples {
        out.extend_from_slice(&sample.to_le_bytes());
    }
    out
}

#[cfg(not(windows))]
pub fn aufnehmen() -> Result<Vec<u8>, String> {
    Err("Die Mikrofonaufnahme ist derzeit nur unter Windows verfügbar.".into())
}

#[cfg(windows)]
pub fn aufnehmen() -> Result<Vec<u8>, String> {
    let samples = eingang::record(None, None)?;
    Ok(wav(&samples))
}

/// Ein offener Eingang für die gesamte Gesprächsphase. Beim Vorlesen
/// wird das Gerät freigegeben. Keine Lücke zwischen erkannten Sätzen.
#[derive(Default)]
pub(crate) struct Stream {
    #[cfg(windows)]
    input: Option<eingang::Input>,
    #[cfg(windows)]
    capture: Option<Capture>,
}

pub(crate) enum Recording {
    Sentence(Instant, Vec<u8>),
    Gap(Instant),
}

#[cfg(any(windows, test))]
const BLOCK: usize = RATE as usize / 10;
#[cfg(any(windows, test))]
const BUFFER_COUNT: usize = 8;

/// Zu jeder PCM-Probe gehört ein Zeitpunkt ab Gerätestart. Beim verspäteten
/// Auslesen mehrerer Blöcke darf die Maus nicht mit nach hinten rutschen.
#[cfg(any(windows, test))]
struct Capture {
    end: Instant,
    gate: Segments,
    min_lag: Duration,
    blocks: u32,
}

#[cfg(any(windows, test))]
impl Capture {
    fn new(start: Instant) -> Self {
        Self {
            end: start,
            gate: Segments::default(),
            min_lag: Duration::MAX,
            blocks: 0,
        }
    }

    fn feed(&mut self, pcm: &[i16], read: Instant) -> Option<Recording> {
        let next = self.end + Duration::from_millis(100);
        let lag = read.saturating_duration_since(next);
        // Wenn alle acht Blöcke voll sind, kann die Aufnahme bereits eine
        // Lücke enthalten. Auch einen halben Satz davor nicht weiterreichen.
        if pcm.len() != BLOCK || lag >= Duration::from_millis(100 * (BUFFER_COUNT as u64 - 1)) {
            return Some(Recording::Gap(self.end));
        }
        self.end = next.min(read);
        self.min_lag = self.min_lag.min(lag);
        self.blocks += 1;
        // Langsame Abweichungen zwischen Gerätesamplerate und Systemuhr
        // ausgleichen. Einzelne verspätete Lesevorgänge zählen dafür nicht.
        if self.blocks == 100 {
            self.end += self.min_lag.min(Duration::from_millis(5));
            self.blocks = 0;
            self.min_lag = Duration::MAX;
        }
        let samples = self.gate.push(pcm)?;
        let duration = Duration::from_micros(samples.len() as u64 * 1_000_000 / RATE as u64);
        Some(Recording::Sentence(self.end - duration, wav(&samples)))
    }
}

#[derive(Default)]
#[cfg(any(windows, test))]
pub(crate) struct Segments {
    recent: std::collections::VecDeque<f64>,
    samples: Vec<i16>,
    loud: usize,
    quiet: usize,
    floor: f64,
}

#[cfg(any(windows, test))]
impl Segments {
    // Bei Live-Audio kann eine Delegation schon während des Sprechens eintreffen.
    // Der vorhandene Pegeldetektor gibt den Satz erst nach der Sprechpause frei.
    #[cfg(windows)]
    pub(crate) fn speech_active(&self) -> bool {
        self.loud >= 2
    }
    pub(crate) fn push(&mut self, pcm: &[i16]) -> Option<Vec<i16>> {
        // 100-ms-Blöcke. Kurze Impulse wie Mausklicks nicht als Satz werten.
        let level = pcm.iter().map(|v| f64::from(*v).abs()).sum::<f64>() / pcm.len().max(1) as f64;
        self.recent.push_back(level);
        if self.recent.len() > 35 {
            self.recent.pop_front();
        }
        // Ruhiges Dauergeräusch auch dann erkennen, wenn es bereits beim
        // Öffnen lauter als die anfängliche Sprachschwelle ist.
        if self.recent.len() >= 8 {
            let mut window = self
                .recent
                .iter()
                .rev()
                .take(8)
                .copied()
                .collect::<Vec<_>>();
            window.sort_by(f64::total_cmp);
            if window[6] < window[1] * 1.45 + 5. {
                self.floor = window[3];
            }
        }
        let threshold = (self.floor * 2.8).clamp(72., 1800.);
        if level >= threshold {
            self.loud += 1;
            self.quiet = 0;
        } else {
            if self.loud < 2 {
                self.floor = self.floor * 0.9 + level * 0.1;
                self.loud = 0;
            }
            if level < threshold * 0.65 || self.loud == 0 {
                self.quiet += 1;
            } else {
                self.quiet = 0;
            }
        }
        self.samples.extend_from_slice(pcm);
        if self.loud == 0 {
            let discard = self.samples.len().saturating_sub(4800);
            self.samples.drain(..discard);
        }
        if self.loud >= 2 && (self.quiet >= 7 || self.samples.len() >= 24 * 16000) {
            self.loud = 0;
            self.quiet = 0;
            return Some(std::mem::take(&mut self.samples));
        }
        None
    }
}

impl Stream {
    #[cfg(windows)]
    pub(crate) fn speech_active(&self) -> bool {
        self.capture.as_ref().is_some_and(|c|c.gate.speech_active())
    }

    #[cfg(windows)]
    pub(crate) fn live_block(&mut self) -> Result<Option<(Instant,Vec<i16>)>, String> {
        if self.input.is_none() {
            let (input,start)=eingang::Input::continuous()?;
            self.capture=Some(Capture::new(start));
            self.input=Some(input);
        }
        let mut pcm=Vec::with_capacity(BLOCK);
        if !self.input.as_mut().unwrap().read(&mut pcm)? { return Ok(None); }
        let capture=self.capture.as_mut().unwrap();
        let start=capture.end;
        if matches!(capture.feed(&pcm,Instant::now()),Some(Recording::Gap(_))) {
            return Err("GPT-Live · Aufnahmelücke. Erneut verbinden und zeigen.".into());
        }
        Ok(Some((start,pcm)))
    }

    pub fn sentence(
        &mut self,
        stop: &std::sync::atomic::AtomicBool,
        pause: &std::sync::atomic::AtomicBool,
    ) -> Result<Option<Recording>, String> {
        #[cfg(windows)]
        {
            use std::sync::atomic::Ordering::Acquire;
            if self.input.is_none() {
                let (input, start) = eingang::Input::continuous()?;
                self.capture = Some(Capture::new(start));
                self.input = Some(input);
            }
            let mut chunk = Vec::with_capacity(1600);
            while !stop.load(Acquire) {
                let capture = self.capture.as_mut().unwrap();
                if pause.load(Acquire) && capture.gate.loud == 0 && capture.gate.quiet >= 2 {
                    self.input = None;
                    self.capture = None;
                    break;
                }
                chunk.clear();
                if !self.input.as_mut().unwrap().read(&mut chunk)? {
                    std::thread::sleep(std::time::Duration::from_millis(10));
                    continue;
                }
                if let Some(recording) = capture.feed(&chunk, Instant::now()) {
                    if matches!(recording, Recording::Gap(_)) {
                        self.input = None;
                        self.capture = None;
                    }
                    return Ok(Some(recording));
                }
            }
            Ok(None)
        }
        #[cfg(not(windows))]
        {
            let _ = (stop, pause);
            Err("Die Mikrofonaufnahme ist derzeit nur unter Windows verfügbar.".into())
        }
    }
}

#[cfg(windows)]
mod eingang {
    use super::RATE;
    use std::{
        collections::VecDeque,
        ffi::c_void,
        mem::size_of,
        ptr, thread,
        time::{Duration, Instant},
    };

    // 80 getrennte, einmalig verwendete Puffer zu je 100 ms. Selbst bei
    // verzögertem Aufwachen des Threads gibt es nur Platz für acht Sekunden.
    const SAMPLES: usize = super::BLOCK;
    const BLOCKS: usize = 80;
    const MAPPER: u32 = u32::MAX;
    const STILL_PLAYING: u32 = 33; // WAVERR_STILLPLAYING
    const HDR_SIZE: u32 = size_of::<Header>() as u32;
    type Handle = *mut c_void;

    // WAVEFORMATEX, WAVEHDR und die drei zeigerbreiten DWORD_PTR-Felder.
    #[repr(C, packed)]
    struct Format {
        tag: u16,
        channels: u16,
        rate: u32,
        byte_rate: u32,
        align: u16,
        bits: u16,
        extra: u16,
    }
    #[repr(C)]
    struct Header {
        data: *mut i8,
        capacity: u32,
        recorded: u32,
        user: usize,
        flags: u32,
        loops: u32,
        next: *mut Header,
        reserved: usize,
    }
    #[repr(C)]
    struct Block {
        header: Header,
        pcm: [i16; SAMPLES],
    }

    #[link(name = "winmm")]
    unsafe extern "system" {
        fn waveInOpen(
            device: *mut Handle,
            id: u32,
            format: *const Format,
            callback: usize,
            instance: usize,
            flags: u32,
        ) -> u32;
        fn waveInPrepareHeader(device: Handle, header: *mut Header, size: u32) -> u32;
        fn waveInAddBuffer(device: Handle, header: *mut Header, size: u32) -> u32;
        fn waveInStart(device: Handle) -> u32;
        fn waveInReset(device: Handle) -> u32;
        fn waveInUnprepareHeader(device: Handle, header: *mut Header, size: u32) -> u32;
        fn waveInClose(device: Handle) -> u32;
    }

    fn check(code: u32, step: &str) -> Result<(), String> {
        if code == 0 {
            return Ok(());
        }
        let hint = match code {
            2 | 6 => {
                "Prüfe, ob in Windows ein Mikrofon angeschlossen und als Eingabe ausgewählt ist."
            }
            4 => "Das Gerät ist bereits belegt. Schließe andere Aufnahmeprogramme.",
            32 => "Das Mikrofon unterstützt die angeforderte Aufnahme mit 16 kHz und 16 Bit nicht.",
            _ => "Prüfe das Standardmikrofon und den Mikrofonzugriff für Desktop-Apps in Windows.",
        };
        Err(format!(
            "Diktat konnte nicht aufgenommen werden ({step}, WinMM {code}). {hint}"
        ))
    }

    pub(super) struct Input {
        device: Handle,
        // Bis zur erfolgreichen Freigabe durch WinMM gibt es keine Rust-
        // Referenzen auf den Header oder das zugehörige Sample-Array.
        queue: VecDeque<*mut Block>,
    }

    impl Input {
        pub(super) fn continuous() -> Result<(Self, Instant), String> {
            let mut device = Self::open()?;
            for _ in 0..super::BUFFER_COUNT {
                device.enqueue()?;
            }
            let start = Instant::now();
            // SAFETY: Alle acht Puffer sind vorbereitet und im Besitz von device.
            check(unsafe { waveInStart(device.device) }, "Aufnahme starten")?;
            Ok((device, start))
        }
        pub(super) fn read(&mut self, pcm: &mut Vec<i16>) -> Result<bool, String> {
            if !self.take_ready(pcm)? {
                return Ok(false);
            }
            self.enqueue()?;
            Ok(true)
        }

        fn open() -> Result<Self, String> {
            let format = Format {
                tag: 1,
                channels: 1,
                rate: RATE,
                byte_rate: RATE * 2,
                align: 2,
                bits: 16,
                extra: 0,
            };
            let mut device = ptr::null_mut();
            let queue = VecDeque::with_capacity(BLOCKS);
            // SAFETY: gültiger Ausgabezeiger, PCM-Format und CALLBACK_NULL.
            check(
                unsafe { waveInOpen(&mut device, MAPPER, &format, 0, 0, 0) },
                "Mikrofon öffnen",
            )?;
            Ok(Self { device, queue })
        }

        fn enqueue(&mut self) -> Result<(), String> {
            let raw = Box::into_raw(Box::new(Block {
                header: Header {
                    data: ptr::null_mut(),
                    capacity: (SAMPLES * 2) as u32,
                    recorded: 0,
                    user: 0,
                    flags: 0,
                    loops: 0,
                    next: ptr::null_mut(),
                    reserved: 0,
                },
                pcm: [0; SAMPLES],
            }));
            // SAFETY: Block ist repr(C), beginnt mit dem Header und bleibt
            // an seiner Adresse. Die PCM-Länge ist in Bytes angegeben.
            unsafe {
                (*raw).header.data = ptr::addr_of_mut!((*raw).pcm).cast::<i8>();
                let code = waveInPrepareHeader(self.device, raw.cast(), HDR_SIZE);
                if code != 0 {
                    drop(Box::from_raw(raw));
                    return check(code, "Aufnahmepuffer vorbereiten");
                }
                // Auch wenn AddBuffer scheitert, gehört der vorbereitete
                // Header zur Bereinigung im Drop-Pfad.
                self.queue.push_back(raw);
                check(
                    waveInAddBuffer(self.device, raw.cast(), HDR_SIZE),
                    "Aufnahmepuffer anmelden",
                )
            }
        }

        fn take_ready(&mut self, dst: &mut Vec<i16>) -> Result<bool, String> {
            let Some(&raw) = self.queue.front() else {
                return Ok(false);
            };
            // SAFETY: solange WinMM den Block beschreibt, liefert dieser
            // Aufruf WAVERR_STILLPLAYING. Es werden keine Flags parallel gelesen.
            let code = unsafe { waveInUnprepareHeader(self.device, raw.cast(), HDR_SIZE) };
            if code == STILL_PLAYING {
                return Ok(false);
            }
            check(code, "Aufnahmepuffer auslesen")?;
            self.queue.pop_front();
            // SAFETY: Erst nach erfolgreichem Unprepare besitzt Rust den
            // Block wieder exklusiv. Der Zeiger wurde aus der Queue entfernt.
            let block = unsafe { Box::from_raw(raw) };
            let n = (block.header.recorded as usize / 2).min(block.pcm.len());
            dst.extend_from_slice(&block.pcm[..n]);
            Ok(true)
        }
    }

    impl Drop for Input {
        fn drop(&mut self) {
            // SAFETY: Ein einziger Eigentümer des geöffneten Geräts. Reset
            // stoppt die Eingabe und gibt alle noch wartenden Blöcke zurück.
            unsafe {
                let _ = waveInReset(self.device);
                for raw in self.queue.drain(..) {
                    // Hält ein defekter Treiber einen Block trotz Reset fest,
                    // nicht unter dem Treiber freigeben.
                    if waveInUnprepareHeader(self.device, raw.cast(), HDR_SIZE) == 0 {
                        drop(Box::from_raw(raw));
                    }
                }
                let _ = waveInClose(self.device);
            }
        }
    }

    pub(super) fn record(
        stop: Option<&std::sync::atomic::AtomicBool>,
        pause: Option<&std::sync::atomic::AtomicBool>,
    ) -> Result<Vec<i16>, String> {
        let mut input = Input::open()?;
        let mut samples = Vec::with_capacity(SAMPLES * BLOCKS);
        for _ in 0..BLOCKS {
            input.enqueue()?;
        }
        // SAFETY: Das Gerät ist geöffnet und alle Puffer sind vorbereitet.
        check(unsafe { waveInStart(input.device) }, "Aufnahme starten")?;
        let until = Instant::now() + Duration::from_secs(8);
        let mut voiced = 0;
        let mut quiet = 0;
        while !input.queue.is_empty() {
            if stop.is_some_and(|s| s.load(std::sync::atomic::Ordering::Acquire)) {
                return Ok(Vec::new());
            }
            if Instant::now() >= until {
                // SAFETY: Das Gerät ist noch gültig. Teilweise gefüllte
                // Blöcke werden erst nach dem Stopp zurückgelesen.
                check(unsafe { waveInReset(input.device) }, "Aufnahme beenden")?;
                while input.take_ready(&mut samples)? {}
                break;
            }
            let start = samples.len();
            if !input.take_ready(&mut samples)? {
                thread::sleep(
                    until
                        .saturating_duration_since(Instant::now())
                        .min(Duration::from_millis(25)),
                );
                continue;
            }
            // Erst nach drei hörbaren Blöcken und anschließend 1,4 Sekunden
            // Ruhe vorzeitig abschließen. Keine Trennung bei kurzen Sprechpausen.
            let block = &samples[start..];
            let level =
                block.iter().map(|&s| i32::from(s).abs()).sum::<i32>() / block.len().max(1) as i32;
            if level >= 140 {
                voiced += 1;
            }
            if level >= 65 {
                quiet = 0;
            } else {
                quiet += 1;
            }
            // Eine Antwort darf einen begonnenen Satz nicht abschneiden.
            // Bei Stille erst nach zwei vollständig gelesenen Blöcken schließen.
            if voiced == 0
                && quiet >= 2
                && pause.is_some_and(|p| p.load(std::sync::atomic::Ordering::Acquire))
            {
                return Ok(Vec::new());
            }
            if voiced >= 3 && quiet >= 14 {
                break;
            }
        }
        drop(input);
        if stop.is_some() && voiced < 3 {
            return Ok(Vec::new());
        }
        if samples.is_empty() || samples.iter().all(|&s| i32::from(s).abs() < 12) {
            return Err(
                "Kein Mikrofonsignal. Prüfe das Eingabegerät und die Stummschaltung.".into(),
            );
        }
        Ok(samples)
    }
}

#[cfg(test)]
mod tests {
    use super::{Capture, Duration, Instant, Recording, BLOCK};

    #[test]
    fn speech_clock_uses_capture_time_across_backlog_and_pause() {
        let start = Instant::now();
        let mut clock = Capture::new(start);
        let mut complete = vec![];
        for i in 1..=54 {
            let level = match i {
                11 | 41 => 650,
                12 | 42 => 980,
                13 | 43 => 410,
                _ => 15,
            };
            // Endet die erste Äußerung in der Warteschlange, werden die
            // letzten fünf Blöcke erst 400 ms später zusammen gelesen.
            let read = if (20..=24).contains(&i) { 24 } else { i };
            if let Some(recording) =
                clock.feed(&[level; BLOCK], start + Duration::from_millis(read * 100))
            {
                let Recording::Sentence(at, bytes) = recording else {
                    panic!("unerwartete Lücke")
                };
                complete.push((at.duration_since(start).as_millis(), bytes.len()));
            }
        }
        assert_eq!(
            complete,
            [(700, 44 + 13 * BLOCK * 2), (3700, 44 + 13 * BLOCK * 2)]
        );
    }

    #[test]
    fn speech_clock_rejects_missing_or_incomplete_blocks() {
        let start = Instant::now();
        let mut clock = Capture::new(start);
        for i in 1..=4 {
            assert!(clock
                .feed(&[500; BLOCK], start + Duration::from_millis(i * 100))
                .is_none());
        }
        assert!(
            matches!(clock.feed(&[500;BLOCK],start+Duration::from_millis(1200)),
            Some(Recording::Gap(at)) if at==start+Duration::from_millis(400))
        );
        assert!(matches!(
            Capture::new(start).feed(&[500; 73], start + Duration::from_millis(100)),
            Some(Recording::Gap(_))
        ));
    }

    #[test]
    fn rolling_speech_survives_idle_clicks_and_short_pauses() {
        let mut gate = super::Segments::default();
        for _ in 0..120 {
            assert!(gate.push(&[15; 1600]).is_none());
        }
        assert!(gate.push(&[3200; 1600]).is_none());
        for _ in 0..12 {
            assert!(gate.push(&[15; 1600]).is_none());
        }
        for volume in [
            105, 115, 130, 10, 10, 10, 10, 320, 220, 10, 10, 10, 10, 10, 10,
        ] {
            assert!(gate.push(&[volume; 1600]).is_none());
        }
        assert_eq!(gate.push(&[10; 1600]).unwrap().len(), 19 * 1600);
        let mut gate = super::Segments::default();
        for _ in 0..50 {
            let _ = gate.push(&[180; 1600]);
        }
        assert!(gate.samples.len() <= 4800);
        for v in [640, 1100, 850, 590, 180, 180, 180, 180, 180, 180] {
            assert!(gate.push(&[v; 1600]).is_none());
        }
        assert!(gate.push(&[180; 1600]).is_some());
    }
    #[test]
    fn mono_pcm_wav_ohne_mikrofon() {
        let bytes = super::wav(&[i16::MIN, 0, i16::MAX]);
        assert_eq!(bytes.len(), 50);
        assert_eq!(&bytes[..4], b"RIFF");
        assert_eq!(&bytes[4..8], &42_u32.to_le_bytes());
        assert_eq!(&bytes[8..16], b"WAVEfmt ");
        assert_eq!(&bytes[20..24], &[1, 0, 1, 0]);
        assert_eq!(&bytes[24..28], &16_000_u32.to_le_bytes());
        assert_eq!(&bytes[28..32], &32_000_u32.to_le_bytes());
        assert_eq!(&bytes[32..36], &[2, 0, 16, 0]);
        assert_eq!(&bytes[36..40], b"data");
        assert_eq!(&bytes[40..44], &6_u32.to_le_bytes());
        assert_eq!(&bytes[44..], &[0, 128, 0, 0, 255, 127]);
    }
}
