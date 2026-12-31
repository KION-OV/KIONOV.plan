//! Ursprüngliche Handzeichnung und ergänzter Entwurf im selben Fenster.
//! Nur beim ausdrücklichen Aufruf der örtlichen Bildprobe.
use super::*;
use crate::entwurf::skizze::zugang::{self, Verbindung};

fn zaehlen(d: &Doc) -> (usize, usize, usize) {
    let r = crate::raeume::erkennen(d);
    let n = zugang::verbindungen(d, &r)
        .iter()
        .filter(|w| **w != Verbindung::Zugang)
        .count();
    (
        r.len(),
        d.items.iter().filter(|w| w.kind == Kind::Door).count(),
        n,
    )
}

impl Plan {
    #[inline(never)]
    pub(super) fn bild_zugang(&mut self, n: usize, ziel: &std::path::Path) -> R<()> {
        if n == 0 {
            use sha2::{Digest, Sha256};
            self.replace(Doc::default(), "Handskizze");
            self.run_entry_action(crate::einstieg::Action::Handskizze);
            let ordner = PathBuf::from(
                std::env::var_os("PLAN_TEST_ROBIN").ok_or("Bitte Archivordner angeben.")?,
            );
            let bytes = quelle::read(
                &ordner.join("ROBIN++/5_rooms/Cat46_1_wf.jpg"),
                20 * 1024 * 1024,
            )?;
            if format!("{:x}", Sha256::digest(&bytes))
                != "8251b129cdc21706f8977dd2334a1bf08a2112a92d968a904c59d95b0702fcaf"
            {
                return Err("Zeichnung 46 aus dem Archiv prüfen.".into());
            }
            let bild = Arc::new(Photo::load(&bytes)?);
            let rand = bild.gray.width().max(bild.gray.height()) as f64;
            let pad = &mut self.concept.pad;
            pad.state.2 = Some(bild.clone());
            pad.source(Some(bild), 0);
            pad.initialized = true;
            pad.erkennen()?;
            pad.state.0.length = 12.;
            pad.state.0.reference = vec![[0., 0.], [rand, 0.]];
            pad.state.0.assumed = true;
            pad.state.0.locked = true;
        }
        let mut studio = std::mem::take(&mut self.concept);
        let pad = &mut studio.pad;
        match n {
            0 => {
                let v = pad.state.0.prepare(self, pad.state.1.as_deref(), None)?;
                assert_eq!(zaehlen(&v.doc), (5, 4, 3));
                pad.preview = Some(v);
            }
            1 => {
                pad.tuer_suchen(self, 0.9)?;
                let a = pad.tuerwahl.as_ref().ok_or("Vorschlag fehlt.")?;
                assert_eq!(a.orte.len(), 2);
                assert_eq!(
                    a.orte
                        .iter()
                        .map(|t| (t.zusaetzlich, t.laengster))
                        .collect::<Vec<_>>(),
                    [(3, 4), (3, 5)]
                );
                assert!(pad.uebernehmen(self).is_err() && self.doc.items.is_empty());
            }
            2 => {
                pad.tuerwahl.as_mut().ok_or("Alternativen fehlen.")?.aktiv = 1;
                assert_eq!(
                    zaehlen(&pad.preview.as_ref().ok_or("Vorschau fehlt.")?.doc),
                    (5, 4, 3)
                );
            }
            3 => {
                let vor = pad.state.clone();
                assert!(pad.abbrechen() && pad.tuerwahl.is_none() && pad.preview.is_some());
                pad.tuer_suchen(self, 0.9)?;
                pad.tuer_einsetzen(self, None)?;
                pad.record(vor.clone());
                let neu = pad.state.0.clone();
                assert!(
                    neu.locked
                        && neu.lines.ring == vor.0.lines.ring
                        && neu.lines.inside == vor.0.lines.inside
                );
                assert!(
                    neu.lines.cuts.starts_with(&vor.0.lines.cuts)
                        && neu.lines.cuts.len() == vor.0.lines.cuts.len() + 1
                );
                pad.history(false);
                assert_eq!(pad.state.0, vor.0);
                pad.history(true);
                assert_eq!(pad.state.0, neu);
                let v = neu.prepare(self, pad.state.1.as_deref(), None)?;
                assert_eq!(zaehlen(&v.doc), (5, 5, 0));
                pad.preview = Some(v);
            }
            4 => {
                pad.uebernehmen(self)?;
                let d = self.doc.clone();
                assert!(self.apply_step(false)? && self.doc.items.is_empty());
                assert!(self.apply_step(true)? && self.doc == d);
                let pfad = ziel.join("Innentuer.kplan");
                if pfad.exists() {
                    return Err("Vorhandene Datei bleibt unverändert.".into());
                }
                let rev = modellkern::save(&pfad, &d, &self.book, None)?.revision;
                let (doc, book, stand) = modellkern::load(&pfad)?;
                assert_eq!(stand, rev);
                assert_eq!(doc, d);
                assert_eq!(book.skizzen.len(), 1);
                assert!(book.skizzen[0].assumed && !book.skizzen[0].png.is_empty());
                let bauteile = modellkern::BuildingModel::new(&doc, &book)?;
                for i in &doc.items {
                    bauteile.reference(i.id)?;
                }
                assert_eq!(zaehlen(&doc), (5, 5, 0));
                self.load_project(doc, book, "Innentür");
                self.single_plan();
                self.fit = true;
                println!("Fünf Räume · vier Türen aus der Zeichnung · eine Innentür ergänzt · drei weitere Räume erreichbar · Skala angenommen · Projekt wieder geöffnet");
                return Ok(());
            }
            _ => return Err("Ansicht der Türvorschläge prüfen.".into()),
        }
        assert!(self.doc.items.is_empty());
        self.concept = studio;
        Ok(())
    }
}
