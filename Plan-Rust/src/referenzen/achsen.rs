//! BIM-33 · Achsraster aus einer geladenen IFC-Referenz ins Projekt
//! übernehmen. Lage und Drehung kommen aus der Verortung der Quelle. Ein
//! Schritt im Verlauf zusammen mit dem Verweis auf die Datei.
use super::*;
use crate::achsen::uebernahme::{aus_linien, Strecke};
use crate::achsen::Auftrag;
use crate::kern::Pt;

impl Editor {
    /// Vorgemerktes Raster als Auftrag, `None` ohne Vormerkung.
    pub(super) fn achsauftrag(&self) -> Result<Option<Auftrag>, String> {
        let Some((slot, i)) = self.achsraster else { return Ok(None) };
        self.achsen_aus(slot, i).map(Some)
    }

    fn achsen_aus(&self, slot: usize, i: usize) -> Result<Auftrag, String> {
        let model = self.models[slot].as_ref().ok_or("Eine lokale IFC-Datei laden.")?;
        let src = self.settings.sources[slot].as_ref().ok_or("Das eigene Modell ist keine externe Quelle.")?;
        if model.fingerprint != src.fingerprint || model.warnings.iter().any(|s| s.contains("Maßstab prüfen")) {
            return Err("Maßstab oder Dateistand prüfen. Die Übernahme ist gesperrt.".into());
        }
        let r = model.raster.get(i).ok_or("Das Achsraster fehlt in der Datei.")?;
        let plan = |p: V| {
            let q = src.alignment.map(p);
            Pt::new(q[0], -q[1])
        };
        let linien = r.scharen.clone()?.map(|v| {
            v.into_iter().map(|s| Strecke { name: s.name, a: plan(s.enden[0]), b: plan(s.enden[1]) }).collect()
        });
        aus_linien(&r.name, &linien)
    }

    /// Abschnitt unter der Verortung einer Quelle.
    pub(super) fn achsen_ui(&mut self, ui: &mut Ui) {
        let slot = self.slot;
        let namen: Vec<String> = match (&self.models[slot], &self.settings.sources[slot]) {
            (Some(m), Some(_)) => m.raster.iter().map(|r| r.name.clone()).collect(),
            _ => return,
        };
        if namen.is_empty() || self.demo {
            return;
        }
        ui.separator();
        ui.label(bold("Achsraster in der Datei", 13.));
        for (i, name) in namen.iter().enumerate() {
            // Die Vorprüfung nennt auch Namen, die es im Projekt schon gibt.
            let geprueft = self.achsen_aus(slot, i).and_then(|mut a| {
                let (d, b) = self.base.as_ref().ok_or("Das eigene Modell fehlt.")?;
                if let Auftrag::Uebernehmen { binden, .. } = &mut a {
                    *binden = false;
                }
                a.vorpruefen(d, b)
            });
            match geprueft {
                Ok(text) => {
                    let mut an = self.achsraster == Some((slot, i));
                    if ui.checkbox(&mut an, name).on_hover_text(text).changed() {
                        self.achsraster = an.then_some((slot, i));
                    }
                }
                Err(e) => {
                    ui.label(txt(format!("{name}: {e}")).color(RED));
                    if self.achsraster == Some((slot, i)) {
                        self.achsraster = None;
                    }
                }
            }
        }
        ui.label(txt("Angehakt kommt das Raster mit „Übernehmen“ ins Projekt. Bauteile, die genau auf den Achsen liegen, werden gebunden."));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::achsen::{Raster, Schar};
    use crate::app::Plan;
    use crate::fensterprobe::achsenbild as probe;

    fn editor(p: &Plan, ifc: &str, alignment: Alignment) -> Editor {
        let model = modell::read(ifc.as_bytes().to_vec(), &AtomicBool::new(false)).unwrap();
        let mut e = Editor { open: true, base: Some((p.doc.clone(), p.book.clone())), slot: 1, ..Default::default() };
        e.settings = p.book.references.clone();
        e.settings.sources[1] = Some(Source {
            path: "C:/Pruefung/Achsen.ifc".into(),
            fingerprint: model.fingerprint.clone(),
            unit: model.unit.clone(),
            alignment,
        });
        e.models[1] = Some(model);
        e
    }
    fn gleich(a: &Raster, b: &Raster) {
        assert!(a.ursprung.dist(b.ursprung) < 1e-5, "{:?} {:?}", a.ursprung, b.ursprung);
        assert!((a.drehung - b.drehung).abs() < 1e-4 && (a.ueberstand - b.ueberstand).abs() < 1e-5, "{a:?} {b:?}");
        for s in Schar::BEIDE {
            assert_eq!(a.schar(s).len(), b.schar(s).len());
            for (x, y) in a.schar(s).iter().zip(b.schar(s)) {
                assert_eq!((&x.name, x.zwischen), (&y.name, y.zwischen));
                assert!((x.lage - y.lage).abs() < 1e-5, "{x:?} {y:?}");
            }
        }
    }

    /// Eigener Export mit Zwischenachse und Teilraster unter 30°.
    #[test]
    fn eigener_export_liefert_dieselben_raster() {
        let mut p = Box::new(Plan::new(&Default::default()));
        probe::laden(&mut p);
        probe::teilraster().ausfuehren(&mut p).unwrap();
        Auftrag::Achse { raster: 1, schar: Schar::Zahlen, lage: 9., zwischen: None, name: None }.ausfuehren(&mut p).unwrap();
        let ifc = crate::ifc::write(&p.doc, &p.book, &p.book.meta).unwrap();
        let leer = Plan::new(&Default::default());
        let mut e = editor(&leer, &ifc, Alignment::default());
        assert_eq!(e.models[1].as_ref().unwrap().raster.len(), 2);
        for (i, soll) in p.book.achsen.raster.iter().enumerate() {
            e.achsraster = Some((1, i));
            let x = e.achsauftrag().unwrap().unwrap().anwenden(&leer.doc, &leer.book).unwrap();
            gleich(&x.book.achsen.raster[0], soll);
        }
    }

    /// Sollwerte aus Test/BIM-33/Achsraster.md, „Achsraster aus einer IFC-Datei“.
    #[test]
    fn fremde_datei_in_millimetern_wird_ein_raster() {
        let ifc = include_str!("../../Test/BIM-33/Achsraster-mm.ifc");
        let mut p = Box::new(Plan::new(&Default::default()));
        p.open_references();
        let mut e = editor(&p, ifc, Alignment::default());
        e.achsraster = Some((1, 0));
        assert!(e.pending());
        let schritte = p.back.len();
        p.finish_references(&e).unwrap();
        assert_eq!(p.back.len(), schritte + 1, "Verweis und Raster in einem Schritt");
        assert!(p.book.references.sources[1].is_some());
        let r = p.book.achsen.raster[0].clone();
        let lagen = |s| r.schar(s).iter().map(|x| (x.name.clone(), x.lage)).collect::<Vec<_>>();
        assert_eq!(lagen(Schar::Zahlen), [("1".into(), 0.), ("2".into(), 6.), ("3".into(), 10.5)]);
        assert_eq!(lagen(Schar::Buchstaben), [("B".into(), 0.), ("A".into(), 5.)]);
        let kreuz = |z: &str, b: &str| {
            let l = |n: &str| p.book.achsen.alle().find(|x| x.2.name == n).unwrap().3;
            l(z).schnitt(&l(b)).unwrap()
        };
        assert!(kreuz("1", "A").dist(Pt::new(2., -1.)) < 1e-6);
        assert!(kreuz("3", "B").dist(Pt::new(12.5, -6.)) < 1e-6);
        // Ein zweites Mal sind die Namen vergeben.
        let e2 = editor(&p, ifc, Alignment::default());
        let doppelt = e2.achsen_aus(1, 0).unwrap().anwenden(&p.doc, &p.book).unwrap_err();
        assert!(doppelt.contains("schon vergeben"), "{doppelt}");
        p.history(false);
        assert!(p.book.achsen.raster.is_empty() && p.book.references.sources[1].is_none());
    }

    #[test]
    fn schiefe_und_gebogene_achsen_nennen_den_grund() {
        let ifc = include_str!("../../Test/BIM-33/Achsraster-mm.ifc");
        let p = Plan::new(&Default::default());
        let schief = ifc.replace("IFCCARTESIANPOINT((-1000.,5000.))", "IFCCARTESIANPOINT((-1000.,5900.))");
        assert_ne!(schief, ifc);
        let e = editor(&p, &schief, Alignment::default()).achsen_aus(1, 0).unwrap_err();
        assert!(e.contains("Achse B steht nicht im rechten Winkel"), "{e}");
        let bogen = ifc.replace("IFCPOLYLINE((#101,#102))", "IFCCIRCLE(#101,5000.)");
        assert_ne!(bogen, ifc);
        let e = editor(&p, &bogen, Alignment::default()).achsen_aus(1, 0).unwrap_err();
        assert!(e.contains("Achse 1: Gebogene"), "{e}");
    }
}
