//! Geladene Kataloge für alle Fächer. Ein Katalog wird einmal gelesen und
//! danach geteilt. Rechnungen im Hintergrund greifen ohne Oberfläche zu.
use super::{ablage, beilage, Ausgabe, Katalog};
use eframe::egui::Context;
use std::sync::{
    atomic::{AtomicBool, AtomicU64, Ordering},
    Arc, Once, RwLock,
};

static GELADEN: RwLock<Vec<Arc<Katalog>>> = RwLock::new(Vec::new());
static MELDUNGEN: RwLock<Vec<String>> = RwLock::new(Vec::new());
static FASSUNG: AtomicU64 = AtomicU64::new(0);
static LIEST_BEILAGE: AtomicBool = AtomicBool::new(false);

/// Ob gerade die Dateien neben dem Programm eingelesen werden.
pub(super) fn liest_beilage() -> bool {
    LIEST_BEILAGE.load(Ordering::Acquire)
}

/// Katalog genau dieser Ausgabe. `None`, solange er nicht geladen ist.
pub(crate) fn fuer(ausgabe: &Ausgabe) -> Option<Arc<Katalog>> {
    alle().into_iter().find(|k| k.kopf.ausgabe == *ausgabe)
}
/// Neueste geladene Ausgabe, für Projekte ohne eigene Festlegung.
pub(crate) fn neueste() -> Option<Arc<Katalog>> {
    alle().pop()
}
/// Alle geladenen Ausgaben, die neueste zuletzt.
pub(crate) fn alle() -> Vec<Arc<Katalog>> {
    GELADEN.read().unwrap_or_else(|e| e.into_inner()).clone()
}
/// Steigt mit jedem geladenen Katalog. Wer Preise zwischenspeichert, rechnet
/// bei einem neuen Wert noch einmal.
pub(crate) fn fassung() -> u64 {
    FASSUNG.load(Ordering::Acquire)
}
/// Was beim Laden der abgelegten Kataloge nicht geklappt hat.
pub(super) fn meldungen() -> Vec<String> {
    MELDUNGEN.read().unwrap_or_else(|e| e.into_inner()).clone()
}
/// Nimmt einen Katalog auf und ersetzt dieselbe Ausgabe.
pub(super) fn aufnehmen(k: Arc<Katalog>) {
    let mut liste = GELADEN.write().unwrap_or_else(|e| e.into_inner());
    liste.retain(|a| a.kopf.ausgabe != k.kopf.ausgabe);
    liste.push(k);
    liste.sort_by_key(|k| (k.kopf.ausgabe.jahr, k.kopf.ausgabe.fassung));
    FASSUNG.fetch_add(1, Ordering::Release);
}

/// Lädt die abgelegten Kataloge einmal je Programmstart im Hintergrund. Es
/// wird nur vom eigenen Rechner gelesen, nie aus dem Netz.
pub(crate) fn anfordern(c: &Context) {
    static EINMAL: Once = Once::new();
    // Tests und Prüfbilder hängen nie von Dateien im Benutzerkonto ab.
    if cfg!(test) || crate::fensterprobe::size().is_some() {
        return;
    }
    EINMAL.call_once(|| {
        let c = c.clone();
        std::thread::spawn(move || {
            let Ok(ordner) = ablage::ordner() else { return };
            let melden = |text: String| MELDUNGEN.write().unwrap_or_else(|e| e.into_inner()).push(text);
            for pfad in ablage::liste(&ordner) {
                match ablage::laden(&pfad) {
                    Ok(k) => aufnehmen(Arc::new(k)),
                    Err(e) => melden(format!("{} · {e}", pfad.display())),
                }
                c.request_repaint();
            }
            // KOS-04 · Amtliche Dateien neben dem Programm einmal einlesen.
            let Some(beilage) = beilage::ordner() else { return };
            LIEST_BEILAGE.store(true, Ordering::Release);
            for k in beilage::einlesen(&beilage, &ordner, &alle()) {
                match k {
                    Ok(k) => aufnehmen(Arc::new(k)),
                    Err(e) => melden(format!("{} · {e}", beilage.display())),
                }
            }
            LIEST_BEILAGE.store(false, Ordering::Release);
            c.request_repaint();
        });
    });
}
