//! Zeiten ab Satzende im Erkennungsthread. Kein Audiopuffer, kein Wortlaut.
use super::{Phase, Ui, TEAL};
use std::time::{Duration, Instant};

#[derive(Default)]
pub(super) struct Meter {
    current: Option<(Phase, Instant)>,
    steps: Vec<(Phase, Duration)>,
}

fn label(phase: Phase, it: bool) -> &'static str {
    match (phase, it) {
        (Phase::OpenAi, _) => "OpenAI",
        (Phase::Local, _) => "Whisper",
        (Phase::Verify, false) => "Wortlaut prüfen",
        (Phase::Verify, true) => "Verifica comando",
        (Phase::Align, false) => "Zeigezeit",
        (Phase::Align, true) => "Tempi del puntatore",
    }
}

fn seconds(d: Duration) -> String {
    format!("{:.1} s", d.as_secs_f64()).replace('.', ",")
}

impl Meter {
    pub(super) fn record(&mut self, next: Option<Phase>, at: Instant) {
        if let Some((phase, start)) = self.current.take() {
            self.steps.push((phase, at.saturating_duration_since(start)));
        } else if next.is_some() {
            self.steps.clear();
        }
        self.current = next.map(|phase| (phase, at));
    }

    pub(super) fn show(&self, ui: &mut Ui, it: bool, pending: usize) {
        let response = if let Some((phase, start)) = self.current {
            ui.ctx().request_repaint_after(Duration::from_millis(100));
            let mut s = format!("{} · {}", label(phase, it), seconds(start.elapsed()));
            if pending > 1 {
                s.push_str(&format!(" +{}", pending - 1));
            }
            ui.colored_label(TEAL, s)
        } else if !self.steps.is_empty() {
            let total = self.steps.iter().map(|(_, d)| *d).sum();
            ui.small(seconds(total))
        } else {
            return;
        };
        response.on_hover_ui(|ui| {
            ui.strong(if it { "Riconoscimento vocale" } else { "Spracherkennung" });
            for &(phase, d) in &self.steps {
                ui.label(format!("{} · {} ms", label(phase, it), d.as_millis()));
            }
            if let Some((phase, start)) = self.current {
                ui.label(format!("{} · {}", label(phase, it), seconds(start.elapsed())));
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::begleitung::{Duplex, Event, Live, Mic};
    use eframe::egui::Context;
    use std::sync::mpsc;

    #[test]
    fn speech_phase_follows_decoder_even_if_another_recording_is_lost() {
        let ctx = Context::default();
        let mut live = Live::default();
        let (tx, events) = mpsc::channel();
        live.mic = Some(Mic { gate: Duplex::default(), stop: Default::default(), events });
        let start = Instant::now() - Duration::from_secs(3);
        let stage = |phase, ms| {
            tx.send(Event::Stage(phase, start + Duration::from_millis(ms))).unwrap();
        };
        tx.send(Event::Hearing).unwrap();
        stage(Some(Phase::OpenAi), 0);
        stage(Some(Phase::Verify), 810);
        tx.send(Event::Hearing).unwrap();
        tx.send(Event::Retry(start, "Lücke".into())).unwrap();
        live.poll(&ctx);
        assert_eq!(live.pending, 1);
        assert_eq!(live.meter.current.unwrap().0, Phase::Verify);
        stage(Some(Phase::Align), 1750);
        stage(None, 1850);
        tx.send(Event::Speech(start, "Diese Wand".into(), vec![450])).unwrap();
        live.poll(&ctx);
        assert_eq!(live.pending, 0);
        assert_eq!(live.meter.steps, [
            (Phase::OpenAi, Duration::from_millis(810)),
            (Phase::Verify, Duration::from_millis(940)),
            (Phase::Align, Duration::from_millis(100)),
        ]);
        assert!(live.meter.current.is_none());
        stage(Some(Phase::Local), 2000);
        live.poll(&ctx);
        assert!(live.meter.steps.is_empty());
        live.stop();
        assert!(live.meter.current.is_none());
    }
}
