//! Offline-Ausgabe. Modelltext wird nur als UTF-8-Datenstrom übergeben.
use super::*;
use std::io::Write;
use std::process::{Child, Command, Stdio};
pub(super) struct Voice(Child);
impl Drop for Voice {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
#[cfg(windows)]
fn portable(dir: &std::path::Path, italian: bool) -> Option<Command> {
    use std::os::windows::process::CommandExt;
    let base = dir.join("Sprachausgabe");
    let exe = base.join("bin/espeak-ng.exe");
    let share = base.join("share");
    if !exe.is_file() || !share.join("espeak-ng-data/phondata").is_file() {
        return None;
    }
    let mut path = std::ffi::OsString::from("--path=");
    path.push(share);
    let mut cmd = Command::new(exe);
    cmd.creation_flags(0x08000000).arg(path)
        .args(["--stdin", "-b", "1", "-v", if italian { "it" } else { "de" }]);
    Some(cmd)
}

#[cfg(windows)]
fn command(italian: bool) -> Command {
    use std::os::windows::process::CommandExt;
    if let Some(cmd) = std::env::current_exe().ok().and_then(|exe| portable(exe.parent()?, italian)) {
        return cmd;
    }
    let mut cmd = Command::new("powershell.exe");
    cmd.creation_flags(0x08000000).env("KIONOV_SPEECH_LANG",if italian{"it"}else{"de"}).args(["-NoLogo","-NonInteractive","-NoProfile","-Command",r#"
 $ErrorActionPreference='Stop'
 [Console]::InputEncoding=[Text.Encoding]::UTF8
 Add-Type -AssemblyName System.Speech
 $speaker=New-Object System.Speech.Synthesis.SpeechSynthesizer
 try {
   $voice=$speaker.GetInstalledVoices() | Where-Object { $_.Enabled -and $_.VoiceInfo.Culture.TwoLetterISOLanguageName -eq $env:KIONOV_SPEECH_LANG } | Select-Object -First 1
   if(-not $voice){throw 'Voice unavailable'}
   $speaker.SelectVoice($voice.VoiceInfo.Name)
   $speaker.Speak([Console]::In.ReadToEnd())
 } finally {$speaker.Dispose()}
 "#]);
    cmd
}
#[cfg(not(windows))]
fn command(italian: bool) -> Command {
    let mut cmd = Command::new("espeak-ng");
    cmd.args(["--stdin", "-v", if italian { "it" } else { "de" }]);
    cmd
}
impl Voice {
    fn start(text: &str, italian: bool) -> std::io::Result<Self> {
        let mut child = Self(
            command(italian)
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()?,
        );
        if let Some(mut input) = child.0.stdin.take() {
            input.write_all(text.chars().take(800).collect::<String>().as_bytes())?
        }
        Ok(child)
    }
}
impl Duplex {
    // Freigabe und Empfangsbestätigung sind getrennt. Auch ein zweiter
    // Auftrag im selben Frame muss auf die Rückmeldung des Geräts warten.
    fn turn(&mut self, now: Instant, speaking: bool, request: bool) -> bool {
        if !self.closed {
            if request { self.pause.store(true, Ordering::Release); }
            return false;
        }
        if !self.pause.load(Ordering::Acquire) || speaking { return false; }
        if std::mem::take(&mut self.played) {
            // Der Timer beginnt erst nach beobachtetem Prozessende, auch nach
            // einem langen Frame oder einer abgebrochenen Wiedergabe.
            self.resume = Some(now + std::time::Duration::from_millis(450));
        }
        if let Some(until) = self.resume {
            if now < until { return false; }
            self.resume = None;
        }
        if request { return true; }
        self.pause.store(false, Ordering::Release);
        false
    }
}

impl Live {
    pub(super) fn audio_turn(&mut self, c: &Context) {
        let Some(m) = &mut self.mic else { return };
        let t = &mut self.talk;
        if !t.auto_speak {
            t.voice = None;
            t.reply_due = false;
            t.answers_due.clear();
        }
        let request = self.pending == 0 && (!t.answers_due.is_empty()
            || t.reply_due && t.job.is_none() && t.queue.is_empty() && self.points.inbox.is_empty());
        let now = Instant::now();
        if m.gate.turn(now, t.voice.is_some(), request) {
            if let Some(answer) = t.next_spoken_answer() {
                match Voice::start(&answer, t.italian) {
                    Ok(v) => t.voice = Some(v),
                    Err(_) => {
                        t.auto_speak = false;
                        t.note("Lokale Sprachausgabe nicht verfügbar.".into());
                    }
                }
            }
            c.request_repaint();
        }
        if t.voice.is_some() {
            m.gate.played = true;
        }
        if m.gate.closed {
            c.request_repaint_after(std::time::Duration::from_millis(50));
        }
    }
}

impl Talk {
    pub(super) fn next_spoken_answer(&mut self) -> Option<String> {
        if let Some(answer) = self.answers_due.pop_front() {
            return Some(answer);
        }
        self.reply_due = false;
        self.readback()
    }

    pub(in crate::begleitung) fn stop_audio(&mut self) {
        self.width_question = None;
        self.answers_due.clear();
        self.auto_speak = false;
        self.reply_due = false;
        self.voice = None;
    }
    pub(super) fn readback(&self) -> Option<String> {
        if let Some(reply) = &self.route_reply { return Some(reply.clone()); }
        if let Some((id, report)) = &self.inspection {
            return Some(report.summary(*id, self.italian));
        }
        let (_, answer) = self.history.back()?;
        if self.read_wall {
            return self.undo.last().map(|step| step.readback(self.italian));
        }
        Some(answer.clone())
    }
    pub(super) fn playback(&mut self, ui: &mut Ui, c: &Context, mic: bool) {
        if let Some(v) = self.voice.as_mut() {
            match v.0.try_wait() {
                Ok(None) => {
                    c.request_repaint_after(std::time::Duration::from_millis(200));
                    if ui.button("Vorlesen stoppen").clicked() {
                        self.voice = None
                    }
                    return;
                }
                status => {
                    self.voice = None;
                    if !matches!(status,Ok(Some(s)) if s.success()) {
                        self.auto_speak = false;
                        self.note("Lokale Sprachausgabe nicht verfügbar.".into());
                    }
                }
            }
        }
        if !mic && (self.inspection.is_some() || !self.history.is_empty()) {
            if ui
                .add_enabled(!mic, Button::new("Vorlesen"))
                .on_hover_text("Lokale Sprachausgabe. Zum Vorlesen das Mikrofon ausschalten.")
                .clicked()
            {
                let Some(answer) = self.readback() else { return };
                match Voice::start(&answer, self.italian) {
                    Ok(v) => {
                        self.voice = Some(v);
                        c.request_repaint();
                    }
                    Err(_) => self.note("Systemstimme nicht verfügbar.".into()),
                }
            }
        }
    }
}

#[test]
fn speech_queue_keeps_answer_on_target_change_until_stop() {
    // Ein stummer Kindprozess prüft den Besitz der Ausgabe ohne Wiedergabe.
    let mut cmd = Command::new(std::env::current_exe().unwrap());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    let child = cmd.arg("--help").stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap();
    let mut t = Talk::default();
    t.auto_speak = true;
    t.voice = Some(Voice(child));
    t.clear_dialog();
    assert!(t.voice.is_some());
    t.stop_audio();
    assert!(t.voice.is_none());
}

#[test]
fn gespraech_antwort_erfordert_ruhe_und_neue_freigabe() {
    use std::time::Duration;
    let mut gate = Duplex::default();
    let now = Instant::now();
    assert!(!gate.turn(now, false, true));
    assert!(gate.pause.load(Ordering::Acquire));
    // Eine Anforderung ist noch keine Bestätigung.
    assert!(!gate.turn(now, false, true));
    gate.closed = true;
    assert!(gate.turn(now, false, true));
    gate.played = true;
    assert!(!gate.turn(now, true, false));
    let end = now + Duration::from_secs(8);
    assert!(!gate.turn(end, false, false));
    assert!(!gate.turn(end + Duration::from_millis(449), false, false));
    assert!(gate.pause.load(Ordering::Acquire));
    assert!(!gate.turn(end + Duration::from_millis(450), false, false));
    assert!(!gate.pause.load(Ordering::Acquire));
    // Noch kein Ready. Ein Folgesatz darf den alten Zustand nicht nutzen.
    assert!(!gate.turn(end + Duration::from_secs(1), false, true));
    assert!(!gate.pause.load(Ordering::Acquire));
    gate.closed = false;
    assert!(!gate.turn(end + Duration::from_secs(2), false, true));
    assert!(gate.pause.load(Ordering::Acquire));
}

#[cfg(all(test, windows))]
#[test]
#[ignore = "Lokale Sprachausgabe neben dem Windows-Debug-Build erforderlich"]
fn lokale_stimmen_als_wav() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/debug");
    let synth = |it: bool, text: &str| {
        let mut child = portable(&dir, it).unwrap().arg("--stdout")
            .stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
        child.stdin.take().unwrap().write_all(text.as_bytes()).unwrap();
        let wav = child.wait_with_output().unwrap();
        assert!(wav.status.success());
        assert!(wav.stdout.starts_with(b"RIFF") && &wav.stdout[8..12] == b"WAVE");
        assert!(wav.stdout.len() > 22050 && wav.stdout[44..].iter().any(|b| *b != 0));
        wav.stdout.len()
    };
    let de = synth(false, "Wand 15. Türöffnung 900 Millimeter. Tragfähigkeit ungeprüft.");
    let it = synth(true, "Parete 15. Porta di 900 millimetri. Portata non verificata.");
    assert_ne!(synth(false, "Porta numero sette."), synth(true, "Porta numero sette."));
    println!("WAV in Bytes · DE {de} · IT {it}");
}

#[cfg(all(test, windows))]
#[test]
#[ignore = "Entwicklungsrechner mit eSpeak NG und lokalem Whisper Tiny"]
fn dialog_massprobe_de_it() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/debug");
    let hear = |it: bool, text: &str| {
        let mut child = portable(&dir, it).unwrap().arg("--stdout")
            .stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
        child.stdin.take().unwrap().write_all(text.as_bytes()).unwrap();
        let wav = child.wait_with_output().unwrap();
        assert!(wav.status.success());
        crate::sprache::dialog(wav.stdout, it)
    };
    let de = hear(false, "Setze eine Tür mit neunzig Zentimeter Breite in die Mitte der Wand.");
    let it = hear(true, "Inserisci una porta di novanta centimetri al centro della parete.");
    println!("DE {de:?} · IT {it:?}");
    match de {
        Err(e) => assert!(e.starts_with("Maße widersprüchlich") && e.contains("90 cm")),
        Ok(s) => assert!(s.contains("90 cm") || s.contains("neunzig Zentimeter")),
    }
    let it = it.unwrap();
    assert!(it.contains("90 centimetri") || it.contains("novanta centimetri"));
}

#[cfg(all(test, windows))]
pub(super) fn sample(it: bool, text: &str) -> Vec<u8> {
    sample_at(it, text, 135)
}

#[cfg(all(test, windows))]
pub(super) fn sample_at(it: bool, text: &str, speed: u16) -> Vec<u8> {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/debug");
    let mut child = portable(&dir,it).unwrap().args(["-s",&speed.to_string(),"--stdout"])
        .stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    child.stdin.take().unwrap().write_all(text.as_bytes()).unwrap();
    let wav = child.wait_with_output().unwrap();
    assert!(wav.status.success() && wav.stdout.starts_with(b"RIFF"));
    assert!(wav.stdout.len()>22050 && wav.stdout[44..].iter().any(|b|*b!=0));
    wav.stdout
}

#[cfg(all(test, windows))]
pub(super) fn spoken_door(it: bool) -> R<String> {
    let start = Instant::now();
    let mut session = crate::sprache::Session::start(it,true)?;
    let stop = AtomicBool::new(false);
    let first = session.hear(sample(it,if it {"Questa è una parete interna."} else {"Das soll eine Innenwand sein."}),&stop)?;
    let second = Instant::now();
    let line = session.hear(sample(it,if it {"Inserisci una porta di novanta centimetri al centro della parete."}
        else {"Setze eine Tür mit neunzig Zentimeter Breite in die Mitte der Wand."}),&stop)?;
    println!("{first} · {:?} / {line} · {:?}",second-start,second.elapsed());
    assert!(first.contains(if it {"parete interna"} else {"Innenwand"}));
    assert!(line.contains("90 cm") && line.contains(if it {"porta"} else {"Tür"}) && line.contains(if it {"centro"} else {"Mitte"}));
    stop.store(true,Ordering::Release);
    assert!(session.hear(sample(it,"Stop"),&stop).is_err());
    Ok(line)
}

#[cfg(all(test, windows))]
#[test]
#[ignore = "Lokale Whisper-Sitzung und eSpeak NG"]
fn spoken_sequence() -> R<()> {
    for it in [false,true] { spoken_door(it)?; }
    Ok(())
}

#[cfg(all(test, windows))]
#[test]
#[ignore = "Lokale Whisper-Sitzung und eSpeak NG"]
fn spoken_line_must_not_become_wall() -> R<()> {
    let mut session = crate::sprache::Session::start(false,true)?;
    let heard = session.hear(sample(false,"Die erste Leitung."),&AtomicBool::new(false));
    match heard {
        Err(e) => assert!(e.starts_with("Auftrag unklar") || e.starts_with("Maße widersprüchlich"),"{e}"),
        Ok(s) => {
            let result = s.to_lowercase();
            assert!(result.contains("leitung") && !result.contains("wand")
                && !result.contains("bezugslinie"),"{s}");
        }
    }
    Ok(())
}
