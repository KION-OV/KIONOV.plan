//! Voll-Duplex. Nur die Nutzerspur einer Client-Delegation erreicht CAD.
//! Kurze, geprüfte Befunde sind pro Sitzung separat freizugeben.
use super::*;
use crate::konto::gpt_live::{Frame, Wire};
use std::{
    collections::{HashSet, VecDeque},
    time::{Duration, Instant},
};
mod ausgabe;
type R<T> = Result<T, String>;

#[derive(Default)]
pub(super) struct Captions {
    pub connected: bool,
    pub findings: bool,
    pub user: String,
    pub model: String,
}
impl Captions {
    pub fn push(&mut self, input: bool, s: String) {
        let dst = if input {
            &mut self.user
        } else {
            &mut self.model
        };
        dst.push_str(&s);
        if let Some((i, _)) = dst.char_indices().rev().nth(140) {
            dst.drain(..i);
        }
    }
}

#[derive(Default)]
struct Turn {
    text: String,
    first: u64,
    last: u64,
    task: Option<String>,
    changed: Option<Instant>,
    conflict: bool,
}
impl Turn {
    fn fragment(&mut self, s: &str, a: u64, b: u64, now: Instant) {
        if a > self.last + 1700 && self.task.is_some() && !self.text.is_empty() {
            self.conflict = true;
        }
        if self.text.is_empty() || a > self.last + 1700 && self.task.is_none() {
            self.first = a;
            self.text.clear();
        }
        if self.text.len() + s.len() > 2000 || b > self.first + 24000 || a + 250 < self.last {
            self.conflict = true;
        } else {
            self.text.push_str(s);
        }
        self.last = b;
        self.changed = Some(now);
    }
    fn request(&mut self, id: String, now: Instant) {
        if self.task.is_some() {
            self.conflict = true;
        } else {
            self.task = Some(id);
        }
        self.changed = Some(now);
    }
    fn ready(&self, now: Instant, speaking: bool) -> bool {
        !speaking
            && self.task.is_some()
            && self.changed.is_some_and(|at| {
                now.saturating_duration_since(at)
                    >= Duration::from_millis(if self.text.trim().is_empty() {
                        2500
                    } else {
                        650
                    })
            })
    }
}
#[derive(Default)]
struct History {
    frames: VecDeque<(Instant, Vec<i16>)>,
    end: u64,
}
impl History {
    fn push(&mut self, start: Instant, pcm: Vec<i16>) {
        self.frames.push_back((start, pcm));
        self.end += 100;
        if self.frames.len() > 280 {
            self.frames.pop_front();
        }
    }
    fn extract(&self, t: &Turn) -> Option<(Instant, String, Vec<u8>)> {
        // Die Live-Zeitstempel dienen nur zum Ausschneiden. Die tatsächlichen
        // Zeigezeiten werden unabhängig aus diesem PCM-Ausschnitt bestimmt.
        let text = t.text.trim();
        let base = self.end - self.frames.len() as u64 * 100;
        if t.conflict
            || text.is_empty()
            || t.first < base
            || t.last > self.end + 500
            || t.last + 10000 < self.end
        {
            return None;
        }
        // Der erste Text kann erst über zwei Sekunden nach dem Anlaut
        // gestempelt sein. Das lokale Alignment braucht auch diesen Anlaut.
        let from = (t.first.saturating_sub(3000).max(base) - base) / 100;
        let to = ((t.last + 450).min(self.end) - base).div_ceil(100);
        let start = self.frames.get(from as usize)?.0;
        let samples = self
            .frames
            .range(from as usize..to as usize)
            .flat_map(|(_, pcm)| pcm.iter().copied())
            .collect::<Vec<_>>();
        Some((start, text.to_owned(), crate::mikro::wav(&samples)))
    }
}
type Work = (Instant, String, Vec<u8>);
pub(super) fn listen(
    c: &Context,
    it: bool,
    prepared: crate::sprache::Preparation,
    findings: bool,
) -> Mic {
    let (tx, events) = mpsc::channel();
    let (queue, rx) = mpsc::sync_channel::<(Work, String)>(3);
    let (reply, results) = mpsc::sync_channel::<(String, gespraech::Befund)>(16);
    let stop = Arc::new(AtomicBool::new(false));
    let flag = stop.clone();
    let out = tx.clone();
    let ctx = c.clone();
    std::thread::spawn(move || {
        let mut align = match crate::sprache::Dialog::start(prepared, it, true) {
            Ok(v) => v,
            Err(e) => {
                flag.store(true, Ordering::Release);
                let _ = out.send(Event::Error(e));
                ctx.request_repaint();
                return;
            }
        };
        while let Ok(((at, text, wav), id)) = rx.recv() {
            if flag.load(Ordering::Acquire) {
                break;
            }
            let command = align.align_external(wav, text, &flag, |stage| {
                let _ = out.send(Event::Stage(Some(stage), Instant::now()));
                ctx.request_repaint();
            });
            if flag.load(Ordering::Acquire) {
                break;
            }
            let _ = out.send(Event::Stage(None, Instant::now()));
            let event = match command {
                Ok((s, marks)) => Event::Speech(
                    at,
                    if findings {
                        gespraech::Auftrag::live(s, id, reply.clone())
                    } else {
                        s.into()
                    },
                    marks,
                ),
                Err(e) => {
                    let _ = out.send(Event::LostTarget(at));
                    Event::Retry(at, e)
                }
            };
            if out.send(event).is_err() {
                break;
            }
            ctx.request_repaint();
        }
    });
    let flag = stop.clone();
    let ctx = c.clone();
    std::thread::spawn(move || {
        let publish = |event| {
            let _ = tx.send(event);
            ctx.request_repaint();
        };
        let run = || -> R<()> {
            let mut wire = Wire::connect(it, &flag)?;
            if flag.load(Ordering::Acquire) {
                return wire.finish();
            }
            let mut speaker = ausgabe::Speaker::new()?;
            let mut stream = crate::mikro::Stream::default();
            let mut history = History::default();
            let mut turn = Turn::default();
            let mut seen = HashSet::new();
            let mut last_packet = Instant::now();
            let mut ready = false;
            while !flag.load(Ordering::Acquire) {
                if let Some((at, chunk)) = stream.live_block()? {
                    if flag.load(Ordering::Acquire) {
                        break;
                    }
                    let bytes = chunk
                        .iter()
                        .flat_map(|s| s.to_le_bytes())
                        .collect::<Vec<_>>();
                    history.push(at, chunk);
                    wire.pcm(&bytes)?;
                    if !ready {
                        publish(Event::Connected);
                        ready = true;
                    }
                }
                let frame = wire.read()?;
                if flag.load(Ordering::Acquire) {
                    break;
                }
                let now = Instant::now();
                match frame {
                    Frame::Caption(input, s, a, b) => {
                        if input {
                            turn.fragment(&s, a, b, now);
                        }
                        publish(Event::Caption(input, s));
                        last_packet = now;
                    }
                    Frame::Audio(a) => speaker.play(a)?,
                    Frame::Delegate(id) => {
                        if seen.insert(id.clone()) {
                            turn.request(id, now);
                        }
                        last_packet = now;
                    }
                    Frame::Closed => return Err("GPT-Live · Sitzung beendet.".into()),
                    Frame::Other => {}
                }
                if turn.ready(now, stream.speech_active()) {
                    let done = std::mem::take(&mut turn);
                    let mut queued = false;
                    if let Some(work) = history.extract(&done) {
                        publish(Event::Hearing);
                        queued = queue.try_send((work, done.task.clone().unwrap())).is_ok();
                        if !queued {
                            return Err("GPT-Live · Zu viele offene Sprachaufträge.".into());
                        }
                    } else {
                        publish(Event::Hearing);
                        publish(Event::LostTarget(now));
                        publish(Event::Retry(
                            now,
                            "GPT-Live · Bitte den Auftrag einzeln wiederholen.".into(),
                        ));
                    }
                    wire.accept(done.task.as_deref().unwrap(), queued, findings)?;
                }
                if findings && !flag.load(Ordering::Acquire) {
                    if let Ok((id, result)) = results.try_recv() {
                        if seen.contains(&id) && !flag.load(Ordering::Acquire) {
                            wire.finding(&id, result.content())?;
                        }
                    }
                }
                if now.duration_since(last_packet) > Duration::from_secs(120) {
                    drop(stream);
                    drop(speaker);
                    wire.finish()?;
                    return Err(
                        "GPT-Live · Nach zwei Minuten ohne Antwort oder Sprache getrennt.".into(),
                    );
                }
            }
            drop(stream);
            drop(speaker);
            wire.finish()
        };
        if let Err(e) = run() {
            if !flag.swap(true, Ordering::AcqRel) {
                publish(Event::Error(e));
            }
        }
    });
    Mic {
        gate: Duplex::default(),
        stop,
        events,
    }
}
#[cfg(test)]
pub(super) fn synthetic_turn(
    wav: Vec<u8>,
    it: bool,
    started: Option<mpsc::Sender<Instant>>,
) -> R<Work> {
    synthetic_session(wav, it, started, None)
}
#[cfg(test)]
pub(super) fn synthetic_session(
    wav: Vec<u8>,
    it: bool,
    started: Option<mpsc::Sender<Instant>>,
    cad: Option<&mut dyn FnMut(&Work, &str) -> R<gespraech::Befund>>,
) -> R<Work> {
    synthetic_dialog(wav, it, started, cad, None)
}

#[cfg(test)]
fn sample_pcm(wav: Vec<u8>) -> Vec<u8> {
    let rate = u32::from_le_bytes(wav[24..28].try_into().unwrap()) as usize;
    let source = &wav[44..];
    let mut pcm = vec![0; 9600];
    for i in 0..source.len() / 2 * 16000 / rate {
        let k = i * rate / 16000 * 2;
        pcm.extend_from_slice(&source[k..k + 2]);
    }
    pcm
}

#[cfg(test)]
pub(super) fn synthetic_dialog(
    wav: Vec<u8>,
    it: bool,
    started: Option<mpsc::Sender<Instant>>,
    cad: Option<&mut dyn FnMut(&Work, &str) -> R<gespraech::Befund>>,
    dimension: Option<Vec<u8>>,
) -> R<Work> {
    synthetic_probe(wav,it,started,cad,dimension,None)
}

#[cfg(test)]
pub(super) fn synthetic_probe(
    wav: Vec<u8>,
    it: bool,
    started: Option<mpsc::Sender<Instant>>,
    cad: Option<&mut dyn FnMut(&Work, &str) -> R<gespraech::Befund>>,
    dimension: Option<Vec<u8>>,
    verified: Option<&dyn Fn(&str)->bool>,
) -> R<Work> {
    run_probe(wav,it,started,cad,dimension,verified,None)
}

#[cfg(test)]
pub(super) fn run_probe(
    wav: Vec<u8>,
    it: bool,
    started: Option<mpsc::Sender<Instant>>,
    mut cad: Option<&mut dyn FnMut(&Work, &str) -> R<gespraech::Befund>>,
    mut dimension: Option<Vec<u8>>,
    verified: Option<&dyn Fn(&str)->bool>,
    channels: Option<(mpsc::Sender<(Work,String)>,Receiver<(String,gespraech::Befund)>)>,
) -> R<Work> {
    let mut pending=None;
    let findings=cad.is_some() || channels.is_some();
    let mut pcm=sample_pcm(wav);
    let dialogue=dimension.is_some();
    let mut wire = Wire::connect(it, &AtomicBool::new(false))?;
    let mut speech = crate::mikro::Segments::default();
    let mut history = History::default();
    let mut turn = Turn::default();
    let mut result = None;
    let mut answer = String::new();
    let mut audio = 0;
    let mut last_voice = Instant::now();
    let mut audible = false;
    let mut tasks = 0;
    let start = Instant::now();
    if let Some(tx) = started {
        tx.send(start).map_err(|_| "Probe beendet")?;
    }
    let mut pos = 0;
    // Ein Befund dauert deutlich länger als eine Empfangsbestätigung.
    // Die Warnung am Satzende muss tatsächlich im Rückkanal ankommen.
    let deadline = if dialogue || verified.is_some() { 48 } else if cad.is_some() { 30 } else { 14 };
    let limit=Duration::from_secs(deadline + pcm.len() as u64 / 32000);
    while start.elapsed() < limit {
        if start.elapsed().as_millis() >= pos as u128 * 100 {
            let mut chunk = [0; 3200];
            if let Some(data) = pcm.get(pos * 3200..) {
                let len = data.len().min(chunk.len());
                chunk[..len].copy_from_slice(&data[..len]);
            }
            let samples: Vec<_> = chunk
                .chunks_exact(2)
                .map(|p| i16::from_le_bytes([p[0], p[1]]))
                .collect();
            speech.push(&samples);
            history.push(start + Duration::from_millis(pos as u64 * 100), samples);
            wire.pcm(&chunk)?;
            pos += 1;
        }
        match wire.read()? {
            Frame::Caption(true, s, a, b) => {
                println!("{a}–{b} ms · {s}");
                turn.fragment(&s, a, b, Instant::now());
            }
            Frame::Caption(false, s, _, _) => {
                last_voice = Instant::now();
                answer += &s;
            }
            Frame::Audio(a) => {
                audio += a.len();
                if a.chunks_exact(2)
                    .any(|p| i16::from_le_bytes([p[0], p[1]]).unsigned_abs() > 300)
                {
                    audible = true;
                    last_voice = Instant::now();
                }
            }
            Frame::Delegate(id) => {
                tasks += 1;
                turn.request(id, Instant::now());
            }
            Frame::Closed => return Err("Sitzung vorzeitig geschlossen".into()),
            Frame::Other => {}
        }
        if turn.ready(Instant::now(), speech.speech_active()) {
            println!(
                "Sprache {}–{} ms · PCM bis {} ms · Konflikt {} · {} Aufträge",
                turn.first, turn.last, history.end, turn.conflict, tasks
            );
            let work = history
                .extract(&turn)
                .ok_or("Keine eindeutige Delegation")?;
            let id = turn.task.as_ref().unwrap();
            wire.accept(id, true, findings)?;
            if let Some((tx,_))=&channels {
                if tasks!=1 {wire.finish()?;return Err("Mehrere Aufträge in der Einzelprobe".into());}
                tx.send((work.clone(),id.clone())).map_err(|_|"Probe beendet")?;
                pending=Some(id.clone());
            }
            if let Some(run) = cad.as_mut() {
                let result = run(&work, id)?;
                println!("Befund · {}", result.content());
                answer.clear();
                audio = 0;
                audible = false;
                last_voice = Instant::now();
                wire.finding(id, result.content())?;
            }
            turn = Turn::default();
            result = Some(work);
        }
        // Wie in der Mikrofonverbindung weiter Audio in Echtzeit senden,
        // während KI-Agent, Kontrolle und Trassensuche an der Wand arbeiten.
        if let (Some((_,rx)),Some(expected))=(&channels,&pending) {
            match rx.try_recv(){
                Ok((id,report)) if &id==expected=>{
                    println!("Befund · {}",report.content());
                    answer.clear();
                    audio=0;
                    audible=false;
                    last_voice=Instant::now();
                    wire.finding(&id,report.content())?;
                    pending=None;
                }
                Err(mpsc::TryRecvError::Empty)=>{}
                _=>{wire.finish()?;return Err("CAD-Befund fehlt oder falsch zugeordnet".into());}
            }
        }
        if dialogue && result.is_none() && tasks == usize::from(dimension.is_none())
            && pos * 3200 > pcm.len() + 32000 * 12
        {
            println!("Keine Übergabe an CAD · Live-Antwort {answer}");
            break;
        }
        if result.is_some()
            && wire.acknowledged()
            && pos * 3200 >= pcm.len()
            && audio > 32000
            && audible
            && !answer.is_empty()
            && pending.is_none()
            && (!findings || dimension.is_some() && answer.contains('?')
                || verified.map_or_else(||warning_received(&answer, it), |check|check(&answer)))
            && last_voice.elapsed() >= Duration::from_millis(1000)
            && start.elapsed().as_secs() >= 7
        {
            if let Some(reply)=dimension.take() {
                println!("Live-Rückfrage · {answer}");
                assert!(answer.contains('?') && tasks==1);
                pcm.resize(pos*3200,0);
                pcm.extend(sample_pcm(reply));
                result=None;
                answer.clear();
                audio=0;
                audible=false;
                continue;
            }
            break;
        }
    }
    let acknowledged = wire.acknowledged();
    wire.finish()?;
    if pending.is_some(){return Err("Kein CAD-Befund vor Sitzungsende".into());}
    assert!(acknowledged, "Rückmeldung an GPT-Live nicht bestätigt");
    let (at, transcript, wav) = result.ok_or("Kein Auftrag eingetroffen")?;
    println!("GPT-Live · {transcript} · {tasks} Aufgaben · {audio} B Audio · {answer}");
    assert!(!transcript.trim().is_empty() && tasks == 1+usize::from(dialogue) && audible && !answer.is_empty());
    if let Some(check)=verified {
        assert!(check(&answer), "CAD-Messung in der Sprachantwort unvollständig");
    } else if cad.is_some() {
        assert!(warning_received(&answer, it), "Warnung zur Tragfähigkeit fehlt");
        if dialogue {
            return Ok((at,transcript,wav));
        }
        let spoken = answer.to_lowercase();
        assert!(if it {
            spoken.contains("interferenz")
                || spoken.contains("collision")
                || spoken.contains("conflitt")
        } else {
            spoken.contains("kollision") || spoken.contains("konflikt")
        });
    }
    Ok((at, transcript, wav))
}

#[cfg(test)]
pub(super) fn warning_received(answer: &str, it: bool) -> bool {
    let s = answer.to_lowercase();
    if it {
        (s.contains("portata") || s.contains("portante"))
            && (s.contains("non") || s.contains("da verific"))
            && s.contains("verific")
    } else {
        s.contains("tragfähig")
            && (s.contains("ungeprüft") || s.contains("nicht geprüft")
                || s.contains("nicht nachgewiesen") || s.contains("noch zu prüfen"))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gpt_live_waits_for_the_speaker_before_dispatch() {
        let mut gate = crate::mikro::Segments::default();
        let mut turn = Turn::default();
        let start = Instant::now();
        turn.fragment("Mach aus dieser Wand", 0, 200, start);
        turn.request("req".into(), start);
        for n in 0..12 {
            let level = match n {
                0 | 2 | 10 => 800,
                1 | 3 | 11 => 500,
                _ => 0,
            };
            gate.push(&[level; 1600]);
            assert!(!turn.ready(start + Duration::from_millis(n * 100), gate.speech_active()));
        }
        turn.fragment(
            " eine Innenwand.",
            1000,
            1200,
            start + Duration::from_millis(1200),
        );
        for _ in 0..7 {
            gate.push(&[0; 1600]);
        }
        assert!(turn.ready(start + Duration::from_millis(1900), gate.speech_active()));
        assert_eq!(turn.text, "Mach aus dieser Wand eine Innenwand.");
    }

    #[test]
    fn gpt_live_no_partial_or_repeated_action() {
        let now = Instant::now();
        let mut t = Turn::default();
        t.fragment("Diese ", 200, 400, now);
        assert!(!t.ready(now + Duration::from_secs(4), false));
        t.request("first".into(), now);
        t.fragment("Wand.", 400, 800, now + Duration::from_millis(300));
        assert!(!t.ready(now + Duration::from_millis(770), false));
        assert!(!t.ready(now + Duration::from_secs(1), true));
        assert!(t.ready(now + Duration::from_secs(1), false));
        let mut h = History::default();
        for n in 0..15 {
            h.push(now + Duration::from_millis(n * 100), vec![0; 1600]);
        }
        let (start, text, audio) = h.extract(&t).unwrap();
        assert_eq!(text, "Diese Wand.");
        assert_eq!(start, now);
        assert_eq!(audio.len(), 44 + 13 * 3200);
        for _ in 0..55 {
            h.push(now, vec![0; 1600]);
        }
        assert!(h.extract(&t).is_some());
        t.request("other".into(), now);
        assert!(h.extract(&t).is_none());
        t.conflict = false;
        for _ in 0..290 {
            h.push(now, vec![0; 1600]);
        }
        assert!(h.extract(&t).is_none());
    }
}
