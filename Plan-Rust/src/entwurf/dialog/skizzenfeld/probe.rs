//! ENT-03 · Nur die ausdrücklich gestartete lokale Fensterprobe verwendet
//! diese zwei externen, im Prüfblatt benannten Vorlagen. Kein Nutzerprojekt.
use super::*;
use crate::{entwurf::kontrollmass::Wahl, modellkern};
use std::path::PathBuf;

impl Plan {
    pub(crate) const SKIZZENBILDER: [&'static str; 5] = [
        "Studio-Ausschnitt",
        "Studio-Kontrollmass",
        "Studio-Vorschau",
        "Studio-Wiedereroeffnet",
        "Zimmer-Einzelraum",
    ];

    pub(crate) fn skizzenprobe(&mut self, n: usize) -> R<()> {
        let eingang =
            PathBuf::from(std::env::var_os("PLAN_TEST_SKIZZEN").ok_or("Skizzenordner fehlt.")?);
        let ziel = PathBuf::from(
            std::env::var_os("PLAN_TEST_SKIZZEN_AUSGABE").ok_or("Prüfordner fehlt.")?,
        );
        if n == 0 {
            std::fs::create_dir(&ziel).map_err(|e| e.to_string())?;
        }
        if n == 0 || n == 4 {
            self.replace(Doc::default(), "Handskizze");
            self.run_entry_action(crate::einstieg::Action::Handskizze);
            assert!(self.concept.open && self.concept.mode == Mode::Sketch);
            let name = if n == 0 {
                "02_hand_drawn_sketch_photo.png"
            } else {
                "BedroomHandDrawnPlan.jpg"
            };
            let img = Arc::new(Photo::load(&quelle::read(
                &eingang.join(name),
                20 * 1024 * 1024,
            )?)?);
            let pad = &mut self.concept.pad;
            pad.original = Some(img.clone());
            pad.source(Some(img), 0);
            pad.initialized = true;
        }
        let mut studio = std::mem::take(&mut self.concept);
        let pad = &mut studio.pad;
        match n {
            0 => {
                pad.reset_tool(Tool::Crop);
                for q in [[250., 180.], [1270., 180.], [1270., 940.], [250., 940.]] {
                    pad.click(q, 6.)?
                }
            }
            1 => {
                pad.cut()?;
                pad.erkennen()?;
                let e = pad.state.0.lines.edges().take(2).collect::<Vec<_>>();
                let l = &pad.state.0.lines;
                let anzahl = (
                    l.ring.len(),
                    l.inside.len(),
                    l.cuts.iter().filter(|v| v.3).count(),
                    l.cuts.iter().filter(|v| !v.3).count(),
                );
                println!("Studio · Außenachsen, Innenwände, Fenster und Türen {anzahl:?}");
                if anzahl != (4, 2, 2, 2) {
                    return Err("Vorschlag mit der Vorlage vergleichen.".into());
                }
                let (breite, tiefe) = if dist(e[0][0], e[0][1]) > dist(e[1][0], e[1][1]) {
                    (e[0], e[1])
                } else {
                    (e[1], e[0])
                };
                pad.reset_tool(Tool::Measure);
                for q in breite {
                    pad.click(q, 6.)?
                }
                pad.state.0.length = 4.8;
                pad.reset_tool(Tool::Kontrolle);
                for q in tiefe {
                    pad.click(q, 6.)?
                }
                pad.state.0.querlaenge = 3.6;
                let s = &pad.state.0;
                let k = s.vergleich(Wahl::NurBezug)?;
                let roh = k.skizze(s.scale()?);
                println!(
                    "Studio · Bezug {:.3} m · Bildtiefe {roh:.3} m · Kontrollmaß {:.3} m",
                    s.length, k.laenge
                );
                assert!((3.30..3.40).contains(&roh));
                assert!(s.prepare(self, pad.state.1.as_deref(), None).is_err());
                assert!(self.doc.items.is_empty());
            }
            2 => {
                let s = &mut pad.state.0;
                s.wahl = Some(Wahl::QuerAnpassen);
                let b = s.prepare(self, pad.state.1.as_deref(), None)?;
                let view = b.book.skizzen.last().ok_or("Bildbezug fehlt.")?;
                let messe = |z: &[XY]| view.world(z[0]).dist(view.world(z[1]));
                assert!((messe(&s.reference) - 4.8).abs() < 1e-8);
                assert!((messe(&s.kontrollpunkte) - 3.60).abs() < 1e-8);
                assert_eq!(b.doc.items.len(), 10);
                assert_eq!(crate::raeume::erkennen(&b.doc).len(), 2);
                for o in b.doc.items.iter().filter(|i| i.kind.is_opening()) {
                    println!(
                        "Öffnung {} · Wand {} · {:.3} m",
                        o.id,
                        o.host,
                        o.a.dist(o.b)
                    );
                }
                pad.preview = Some(b);
                pad.spatial = true;
            }
            3 => {
                pad.uebernehmen(self)?;
                let modell = self.doc.clone();
                let vorlagen = self.book.skizzen.clone();
                assert!(self.apply_step(false)?);
                assert!(self.doc.items.is_empty() && self.book.skizzen.is_empty());
                assert!(self.apply_step(true)?);
                assert_eq!(self.doc, modell);
                assert!(self.book.skizzen == vorlagen);
                let path = ziel.join("Studio.kplan");
                if path.exists() {
                    return Err("Vorhandene Datei bleibt unverändert.".into());
                }
                let rev = modellkern::save(&path, &self.doc, &self.book, None)?.revision;
                let (d, b, r) = modellkern::load(&path)?;
                assert_eq!(r, rev);
                assert_eq!(d, modell);
                assert!(b.skizzen == vorlagen);
                let pruefung = modellkern::BuildingModel::new(&d, &b)?;
                for i in &d.items {
                    pruefung.reference(i.id)?;
                }
                self.load_project(d, b, "Studio");
                self.single_plan();
                self.fit = true;
                println!("Studio · Rücknahme, Wiederholen und .kplan mit 10 editierbaren Objekten und Kontrollmaß geprüft.");
                return Ok(());
            }
            4 => {
                pad.state.0.room = true;
                pad.erkennen()?;
                assert_eq!(pad.state.0.lines.ring.len(), 8);
                pad.reset_tool(Tool::Measure);
                for q in [[1031., 1105.], [1338., 1106.]] {
                    pad.click(q, 6.)?
                }
                pad.state.0.length = 1.;
                let s = &pad.state.0;
                let b = s.prepare(self, pad.state.1.as_deref(), None)?;
                assert_eq!(b.doc.items.len(), 8);
                assert_eq!(crate::raeume::erkennen(&b.doc).len(), 1);
                println!("Einzelraum · 8 Ecken. Tür und hintere Wandflucht von Hand prüfen.");
            }
            _ => return Err("Unbekannte Skizzenansicht.".into()),
        }
        self.concept = studio;
        Ok(())
    }
}
