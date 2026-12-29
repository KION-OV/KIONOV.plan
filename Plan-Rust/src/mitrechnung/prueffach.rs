//! LIVE-01 · Künstliche Fächer für Prüfungen, Messung und Prüfbilder. Ihre
//! Zahlen haben keine fachliche Bedeutung. In der Anwendung kommen sie nie vor.
use super::{Abbruch, Fach, Guete, Kennwert, Meldung, Modellstand, Rechner, Stand, Stufe};
use crate::kern::Kind;
use std::{
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    },
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Art {
    /// 100 je Meter Wand und 500 je Quadratmeter Fenster im aktiven Geschoss.
    Zaehlen,
    /// Wie `Zaehlen`, aber mit fehlenden Angaben und einer Meldung je Fenster.
    Teilsumme,
    Absturz,
    Fehler,
    KeineZahl,
    /// Meldet sofort die Zahl der Wände und rechnet dann wie `Zaehlen`.
    Zweistufig,
}
#[derive(Default)]
pub(crate) struct Zaehler {
    pub begonnen: AtomicUsize,
    pub abgebrochen: AtomicUsize,
    /// Höchste Zahl gleichzeitiger Läufe dieses Fachs.
    pub hoechstens: AtomicUsize,
    laufend: AtomicUsize,
}
impl Zaehler {
    pub(crate) fn lesen(a: &AtomicUsize) -> usize {
        a.load(Ordering::SeqCst)
    }
}
#[derive(Clone)]
pub(crate) struct Prueffach {
    pub fach: Fach,
    pub art: Art,
    /// Künstliche Rechenzeit.
    pub dauer: Duration,
    pub zaehler: Arc<Zaehler>,
}
impl Prueffach {
    pub(crate) fn neu(fach: Fach, art: Art, dauer: Duration) -> Self {
        Self { fach, art, dauer, zaehler: Arc::default() }
    }
}
impl Rechner for Prueffach {
    fn fach(&self) -> Fach {
        self.fach
    }
    fn sofort(&self, m: &Modellstand, _: &Abbruch) -> Result<Option<Stand>, String> {
        let waende = m.doc.items.iter().filter(|i| i.kind == Kind::Wall).count();
        Ok((self.art == Art::Zweistufig).then(|| Stand {
            meldungen: vec![Meldung {
                stufe: Stufe::Info,
                text: format!("Wände: {waende}"),
                rat: None,
                ort: None,
            }],
            ..Default::default()
        }))
    }
    fn rechne(&self, m: &Modellstand, abbruch: &Abbruch) -> Result<Option<Stand>, String> {
        let z = &self.zaehler;
        z.begonnen.fetch_add(1, Ordering::SeqCst);
        z.hoechstens.fetch_max(z.laufend.fetch_add(1, Ordering::SeqCst) + 1, Ordering::SeqCst);
        let beginn = Instant::now();
        while beginn.elapsed() < self.dauer && !abbruch.gesetzt() {
            std::thread::sleep(Duration::from_millis(2));
        }
        z.laufend.fetch_sub(1, Ordering::SeqCst);
        if abbruch.gesetzt() {
            z.abgebrochen.fetch_add(1, Ordering::SeqCst);
            return Ok(None);
        }
        let fenster = || m.doc.items.iter().filter(|i| i.kind == Kind::Window);
        let waende: f64 = m.doc.items.iter().filter(|i| i.kind == Kind::Wall).map(|w| w.a.dist(w.b)).sum();
        let glas: f64 = fenster().map(|f| f.a.dist(f.b) * f.height).sum();
        let mut wert = 100. * waende + 500. * glas;
        match self.art {
            Art::Absturz => panic!("Künstlicher Absturz im Prüffach"),
            Art::Fehler => return Err("Künstlicher Fehler im Prüffach.".into()),
            Art::KeineZahl => wert = f64::NAN,
            Art::Zaehlen | Art::Teilsumme | Art::Zweistufig => {}
        }
        let teil = self.art == Art::Teilsumme;
        let geschoss = m.book.index();
        Ok(Some(Stand {
            guete: Guete::Ueberschlag,
            werte: vec![Kennwert { name: "Prüfwert".into(), wert, einheit: "EUR".into() }],
            annahmen: vec!["Künstlicher Preis: 100 € je Meter Wand, 500 € je Quadratmeter Fenster.".into()],
            offen: if teil { vec!["Preis für das Dach".into(), "Preis für die Treppe".into()] } else { vec![] },
            meldungen: fenster()
                .filter(|_| teil)
                .map(|f| Meldung {
                    stufe: Stufe::Warnung,
                    text: "Dieses Fenster ist nur zur Prüfung markiert.".into(),
                    rat: Some("Nichts zu tun.".into()),
                    ort: Some((geschoss, f.id)),
                })
                .collect(),
            ..Default::default()
        }))
    }
}
