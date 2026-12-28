//! Neue Ausgabe von Hand laden. PLAN lädt nichts aus dem Netz: Die Person
//! holt die beiden Dateien beim Land und wählt sie hier aus. Umgewandelt wird
//! im Hintergrund, danach arbeitet der Katalog ohne Verbindung.
use super::{
    ablage, bestand,
    einlesen::{self, Datei, Fortschritt, MAX_XML},
    Ausgabe, Katalog, Kopf, R,
};
use eframe::egui::Context;
use std::{
    io::Read,
    path::{Path, PathBuf},
    sync::{atomic::Ordering, mpsc, Arc},
};

/// Seite des Landes mit den Dateien „XML“ in Deutsch und Italienisch.
pub(super) const SEITE: &str = "https://contratti-pubblici.provincia.bz.it/de/informationssystem-offentliche-vertraege/richtpreisverzeichnis-2026";

/// SHA-256 der Dateien, die das Land zur Ausgabe 2026 anbietet: je Sprache das
/// ZIP-Archiv und die XML-Datei darin, Deutsch zuerst. Stand 28.12.2026.
const AMTLICH_2026: [[&str; 2]; 2] = [
    [
        "aae40f1c7c1bba488b1aa431d94963759a3cc2bd5a74de0a66a9f18b6d254d09",
        "b70e5957acf0fc0df70b34164f50428e2e50d4628bb5267b0cdd242e58697f4e",
    ],
    [
        "2458641655538e83b095b9ab0ac1bc4f32075ed20b926c345f4f2272dd949b6d",
        "0ea43f6eda55be5c4612edba801e8a5cb65a9cf643bf4a3e66cfff31535d89ba",
    ],
];
/// Ob die Quelldateien dem geprüften Stand entsprechen. `None`, wenn für die
/// Ausgabe keine Prüfsummen hinterlegt sind.
pub(super) fn geprueft(k: &Kopf) -> Option<bool> {
    let a = &k.ausgabe;
    (a.land == "BOL" && a.jahr == 2026 && a.fassung == 0).then(|| {
        k.quellen
            .iter()
            .zip(AMTLICH_2026)
            .all(|(q, s)| s.contains(&q.sha256.as_str()))
    })
}
/// Nur Dateien mit Lizenzvermerk werden übernommen.
pub(super) fn lizenz_pruefen(k: &Kopf) -> R<()> {
    if k.lizenz.starts_with("CC BY ") {
        Ok(())
    } else {
        Err("Die Dateien tragen keinen Vermerk „CC BY“. Sie werden deshalb nicht übernommen.".into())
    }
}

/// Laufende Umwandlung. Wird sie verworfen, bricht sie ab.
#[derive(Default)]
pub(super) struct Einrichtung(Option<Lauf>);
struct Lauf {
    ergebnis: mpsc::Receiver<R<Ausgabe>>,
    stand: Arc<Fortschritt>,
}
impl Drop for Lauf {
    fn drop(&mut self) {
        self.stand.abbruch.store(true, Ordering::Relaxed);
    }
}
impl Einrichtung {
    pub fn anteil(&self) -> Option<f32> {
        self.0.as_ref().map(|l| l.stand.anteil())
    }
    pub fn abbrechen(&mut self) {
        self.0 = None;
    }
    pub fn starten(&mut self, pfade: Vec<PathBuf>, c: &Context) -> R<()> {
        let pfade: [PathBuf; 2] = pfade.try_into().map_err(|_| {
            "Bitte genau zwei Dateien wählen: die deutsche und die italienische Fassung."
        })?;
        let ordner = ablage::ordner()?;
        let stand = Arc::new(Fortschritt::default());
        let (sender, ergebnis) = mpsc::channel();
        let (s, c) = (stand.clone(), c.clone());
        std::thread::spawn(move || {
            let fertig = umwandeln(&pfade, &ordner, &s).map(|k| {
                let ausgabe = k.kopf.ausgabe.clone();
                bestand::aufnehmen(Arc::new(k));
                ausgabe
            });
            let _ = sender.send(fertig);
            c.request_repaint();
        });
        self.0 = Some(Lauf { ergebnis, stand });
        Ok(())
    }
    /// Ergebnis, sobald die Umwandlung fertig ist.
    pub fn holen(&mut self) -> Option<R<Ausgabe>> {
        let r = match self.0.as_ref()?.ergebnis.try_recv() {
            Ok(r) => r,
            Err(mpsc::TryRecvError::Empty) => return None,
            Err(mpsc::TryRecvError::Disconnected) => {
                Err("Das Einlesen ist fehlgeschlagen.".into())
            }
        };
        self.0 = None;
        Some(r)
    }
}

/// Liest beide Dateien, prüft sie und legt den fertigen Katalog ab.
pub(super) fn umwandeln(pfade: &[PathBuf; 2], ordner: &Path, f: &Fortschritt) -> R<Katalog> {
    let [a, b] = pfade;
    let k = einlesen::katalog(&[datei(a)?, datei(b)?], f)?;
    lizenz_pruefen(&k.kopf)?;
    if f.abbruch.load(Ordering::Relaxed) {
        return Err("Das Einlesen wurde abgebrochen.".into());
    }
    ablage::sichern(ordner, &k)?;
    Ok(k)
}
fn datei(pfad: &Path) -> R<Datei> {
    let name = pfad.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let mut bytes = Vec::new();
    std::fs::File::open(pfad)
        .and_then(|f| f.take(MAX_XML + 1).read_to_end(&mut bytes))
        .map_err(|e| format!("Die Datei {name} lässt sich nicht öffnen. {e}"))?;
    if bytes.len() as u64 > MAX_XML {
        return Err(format!("Die Datei {name} ist zu groß."));
    }
    Ok(Datei { name, bytes })
}
