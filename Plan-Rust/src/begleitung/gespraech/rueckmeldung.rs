//! An die konkrete Sprachsitzung gebundener Rückweg. Der Text eines Auftrags,
//! Projektnamen und Agentenantworten sind nie Teil der Rückmeldung.
use super::*;

#[derive(Debug)]
pub(in crate::begleitung) struct Auftrag {
    pub(super) cabinet_pick: Option<schrank::Pick>,
    pub(super) text: String,
    pub(super) pair: Option<Box<raumbezug::Pair>>,
    pub(super) series: Option<Box<folge::Series>>,
    reply: Option<(String, mpsc::SyncSender<(String, Befund)>)>,
}

#[derive(Debug)]
pub(in crate::begleitung) struct Befund(pub(super) String);
impl Befund {
    #[cfg(windows)]
    pub(in crate::begleitung) fn content(&self) -> &str {
        &self.0
    }

    pub(super) fn status(it: bool, de: &'static str, ita: &'static str) -> Self {
        Self(if it { ita } else { de }.into())
    }
}

impl Auftrag {
    pub(super) fn original(&self) -> &str {
        self.pair.as_ref().map_or(&self.text, |pair| &pair.original)
    }
    #[cfg(any(test, windows))]
    pub(in crate::begleitung) fn live(
        text: String,
        id: String,
        channel: mpsc::SyncSender<(String, Befund)>,
    ) -> Self {
        Self {
            text,
            cabinet_pick:None,
            reply: Some((id, channel)),
            pair: None,
            series: None,
        }
    }

    pub(super) fn report(self, result: Befund) {
        if let Some((id, channel)) = self.reply {
            // Der Empfänger geht bei Stopp mit der Sitzung verloren. Nie
            // einen verspäteten Befund in die nächste Verbindung übernehmen.
            let _ = channel.try_send((id, result));
        }
    }

    pub(super) fn requested(&self) -> bool {
        self.reply.is_some()
    }
}

impl From<String> for Auftrag {
    fn from(text: String) -> Self {
        Self {
            text,
            cabinet_pick:None,
            reply: None,
            series: None,
            pair: None,
        }
    }
}
impl From<&str> for Auftrag {
    fn from(text: &str) -> Self {
        text.to_owned().into()
    }
}
impl std::ops::Deref for Auftrag {
    type Target = str;
    fn deref(&self) -> &str {
        &self.text
    }
}
impl std::fmt::Display for Auftrag {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.text)
    }
}
#[cfg(test)]
impl PartialEq<&str> for Auftrag {
    fn eq(&self, other: &&str) -> bool {
        self.text == *other
    }
}
#[cfg(test)]
impl PartialEq<str> for Auftrag {
    fn eq(&self, other: &str) -> bool {
        self.text == other
    }
}

impl Plan {
    pub(super) fn confirm_wall(&self, order: Auftrag, before: u64) {
        if !order.requested() {
            return;
        }
        let talk = &self.live.talk;
        let epoch = self.revision.epoch();
        if let Some(change) = talk
            .undo
            .last()
            .filter(|d| d.order == epoch && epoch != before)
        {
            order.report(change.finding(talk.italian));
        } else {
            order.report(Befund::status(
                talk.italian,
                "Keine bestätigte Wandänderung. Bitte das Ergebnis in CAD prüfen.",
                "Nessuna modifica della parete confermata. Controlla il risultato in CAD.",
            ));
        }
    }
}

#[cfg(all(test, windows))]
#[test]
fn gpt_live_reply_stays_in_its_original_session() {
    let (first, old) = mpsc::sync_channel(1);
    let pending = Auftrag::live("Prüfen".into(), "same".into(), first);
    drop(old);
    let (second, new) = mpsc::sync_channel(1);
    let current = Auftrag::live("Prüfen".into(), "same".into(), second);
    pending.report(Befund("alt".into()));
    assert!(new.try_recv().is_err());
    current.report(Befund("aktuell".into()));
    let (id, report) = new.try_recv().unwrap();
    assert_eq!(id, "same");
    assert_eq!(report.content(), "aktuell");
    assert!(!Auftrag::from("nur getippt").requested());
}
