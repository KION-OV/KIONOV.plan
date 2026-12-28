//! Rechnet Varianten und Vorschläge nacheinander in einem Hintergrundfaden.
//! Das Projekt bleibt dabei unverändert. Der aktuelle Entwurf kommt immer aus
//! dem gemeinsamen Rechendienst und wird hier nicht noch einmal gerechnet.
use super::{vergleich::Gesamtstand, vorgang::Vorgang, R};
use crate::mitrechnung::{dienst::ABSTURZ, Abbruch, Modellstand, Rechner};
use eframe::egui::Context;
use std::{
    panic::{catch_unwind, AssertUnwindSafe},
    sync::{
        mpsc::{channel, Receiver, TryRecvError},
        Arc,
    },
};

/// Wie im Rechendienst, für tief verschachtelte Geometrie.
const STAPEL: usize = 8 << 20;
const VORZEITIG: &str = "Die Rechnung endete ohne Ergebnis.";

/// Alle Fächer zu einem Modell. `None` heißt abgebrochen.
pub(crate) fn rechnen(m: &Modellstand, rechner: &[Arc<dyn Rechner>], halt: &Abbruch) -> Option<Gesamtstand> {
    let mut g = Gesamtstand::neu(m.revision);
    for r in rechner {
        let e = catch_unwind(AssertUnwindSafe(|| r.rechne(m, halt))).unwrap_or_else(|_| Err(ABSTURZ.into()));
        if halt.gesetzt() {
            return None;
        }
        let e = e.and_then(|s| s.ok_or_else(|| VORZEITIG.to_owned()));
        g.eintragen(r.fach(), m.revision, e);
    }
    Some(g)
}

type Post = (Vorgang, R<Gesamtstand>);

pub(crate) struct Lauf {
    post: Receiver<Post>,
    halt: Abbruch,
    pub fertig: bool,
}
impl Drop for Lauf {
    fn drop(&mut self) {
        self.halt.setzen();
    }
}
impl Lauf {
    /// Erprobt jeden Vorgang auf einer eigenen Kopie und rechnet alle Fächer.
    pub fn starten(
        modell: Arc<Modellstand>,
        linked: bool,
        vorgaenge: Vec<Vorgang>,
        rechner: Vec<Arc<dyn Rechner>>,
        wecken: Option<Context>,
    ) -> R<Self> {
        let (tx, post) = channel();
        let halt = Abbruch::default();
        let zeichen = halt.clone();
        std::thread::Builder::new()
            .name("entscheidungen".into())
            .stack_size(STAPEL)
            .spawn(move || {
                for v in vorgaenge {
                    if zeichen.gesetzt() {
                        return;
                    }
                    let probe = catch_unwind(AssertUnwindSafe(|| v.erproben(&modell.doc, &modell.book, linked)))
                        .unwrap_or_else(|_| Err("Dieser Stand ließ sich nicht herstellen.".into()));
                    let ergebnis = match probe {
                        Ok((doc, book)) => {
                            let m = Modellstand { doc, book, revision: modell.revision };
                            match rechnen(&m, &rechner, &zeichen) {
                                Some(g) => Ok(g),
                                None => return,
                            }
                        }
                        Err(e) => Err(e),
                    };
                    if tx.send((v, ergebnis)).is_err() {
                        return;
                    }
                    if let Some(c) = &wecken {
                        c.request_repaint();
                    }
                }
                // Das Ende der Leitung meldet: Alles ist gerechnet.
                drop(tx);
                if let Some(c) = &wecken {
                    c.request_repaint();
                }
            })
            .map_err(|e| format!("Die Rechnung startet nicht. {e}"))?;
        Ok(Self { post, halt, fertig: false })
    }
    /// Holt alle inzwischen fertigen Ergebnisse ab.
    pub fn abholen(&mut self) -> Vec<Post> {
        let mut v = Vec::new();
        loop {
            match self.post.try_recv() {
                Ok(p) => v.push(p),
                Err(TryRecvError::Empty) => return v,
                Err(TryRecvError::Disconnected) => {
                    self.fertig = true;
                    return v;
                }
            }
        }
    }
}
