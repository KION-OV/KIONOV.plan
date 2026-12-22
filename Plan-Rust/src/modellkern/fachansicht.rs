//! Dasselbe Übergabemodell wie in den KIONOV-Fachanwendungen. Die Ansicht
//! arbeitet auf einem separaten, schreibgeschützten Abbild des Entwurfs.
pub(crate) mod probe;
use super::{abbild::Image, BuildingModel, Result};
use crate::app::Plan;
use ansicht3d::plan::{Fenster, Grundlage, Wahl, Zeile};
use eframe::egui;
use std::{collections::BTreeMap, ffi::OsString, path::PathBuf};

fn uebernehmen(image: &Image, nummer: u64, digest: &str) -> Grundlage {
    Grundlage::kplan(
        &image.project,
        image.rows.iter().map(|(token, row)| Zeile {
            token,
            geschoss: row.floor,
            lokal: row.local,
            klasse: &row.class,
            wand: row.host.as_deref(),
            daten: &row.payload,
        }),
        nummer,
        digest,
    )
}

pub(crate) fn start(args: impl Iterator<Item = OsString>) -> Result<()> {
    let dateien = args
        .filter(|a| a != "--check" && a != "--plan-3d")
        .map(PathBuf::from)
        .collect::<Vec<_>>();
    let [path] = dateien.as_slice() else {
        return Err("Bitte gib genau eine PLAN-Datei für den 3D-Abgleich an.".into());
    };
    let (_, book, revision, session) = super::load_active(path)?;
    let stand = session.ok_or("Datei während der Prüfung geändert. Bitte erneut öffnen.")?;
    let daten = uebernehmen(&stand.image, revision.number, &revision.digest);
    let version = format!("{} · Stand {}", book.meta.revision, revision.number);
    let modell = daten.abgleichen(&book.meta.uid, &book.meta.uid, &version, &revision.digest)?;
    println!("{}", modell.pruefbericht()?);
    Ok(())
}

pub(crate) struct Fachansicht {
    daten: Grundlage,
    fenster: Fenster,
    ziele: BTreeMap<String, (usize, u32)>,
    wahl: Option<String>,
    ebene: usize,
    nummer: u64,
    digest: String,
}

impl Plan {
    fn fachmodell(&self) -> Result<Fachansicht> {
        self.floor_change_ready()?;
        let modell = BuildingModel::index(self.doc.clone(), self.book.clone())?;
        let image = Image::from_model(&modell)?;
        image.verify(&modell)?;
        // Der Inhaltswert beschreibt die Zeilen, die Revisionskennung zusätzlich die Historie.
        // Ein geänderter Entwurf erhält keinen Bezug auf einen früher gespeicherten Stand.
        let inhalt = image.content();
        let (nummer, digest) = match self.files.revision_fuer_inhalt(&inhalt) {
            Some(r) => (r.number, r.digest.clone()),
            None => (0, inhalt),
        };
        let daten = uebernehmen(&image, nummer, &digest);
        daten.gebaeude()?;
        let ziele = image
            .rows
            .iter()
            .map(|(k, row)| (k.clone(), (row.floor as usize, row.local)))
            .collect();
        Ok(Fachansicht {
            daten,
            fenster: Fenster::default(),
            ziele,
            wahl: self.sel.map(|id| modell.token(id)),
            ebene: self.book.index(),
            nummer,
            digest,
        })
    }

    pub(crate) fn fachansicht_oeffnen(&mut self) {
        match self.fachmodell() {
            Ok(f) => {
                self.end_talk();
                self.live.stop();
                self.fachansicht = Some(f)
            }
            Err(e) => self.note(e, true),
        }
    }

    pub(crate) fn fachansicht_ui(&mut self, c: &egui::Context) {
        let Some(mut f) = self.fachansicht.take() else {
            return;
        };
        let schliessen = c.input(|i| i.viewport().close_requested());
        if schliessen {
            c.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        }
        let mut zurueck =
            schliessen || c.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
        let mut zeigen = None;
        let version = format!("{} · Stand {}", self.book.meta.revision, f.nummer);
        let stand = (
            self.book.meta.uid.as_str(),
            self.book.meta.uid.as_str(),
            version.as_str(),
            f.digest.as_str(),
        );
        egui::CentralPanel::default().show(c, |ui| {
            ui.horizontal_wrapped(|ui| {
                zurueck |= ui.button("Zurück zu PLAN").clicked();
                ui.heading("Fachmodell in 3D");
                ui.label(if f.nummer == 0 {
                    "Aktueller Entwurf".into()
                } else {
                    format!("Dateistand {}", f.nummer)
                });
                if let Some(haus) = self.book.house.as_ref().filter(|h| h.levels.len() > 1) {
                    let titel = |ix| self.book.level_label(ix, self.book.meta.lang, false);
                    egui::ComboBox::from_id_salt("fachmodell-geschoss")
                        .width(100.)
                        .selected_text(titel(f.ebene))
                        .show_ui(ui, |ui| {
                            for ix in 0..haus.levels.len() {
                                if ui.selectable_value(&mut f.ebene, ix, titel(ix)).changed() {
                                    f.wahl = None;
                                }
                            }
                        });
                }
                if let Some(token) = &f.wahl {
                    if let Some(&(ix, id)) = f.ziele.get(token) {
                        if ui.button("Im Grundriss zeigen").clicked() {
                            zeigen = Some((ix, id, token.clone()))
                        }
                    } else {
                        ui.small("Dieses Objekt gehört zum Gebäudemodell.");
                    }
                }
            });
            ui.separator();
            let hoehe = ui.available_height();
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    match f.fenster.zeigen(
                        ui,
                        &f.daten,
                        stand,
                        f.ebene,
                        f.wahl.as_deref(),
                        hoehe - 8.,
                    ) {
                        Ok(Wahl::Objekt { token, ebene }) => {
                            f.wahl = Some(token);
                            f.ebene = ebene;
                        }
                        Ok(Wahl::Leer) => f.wahl = None,
                        Ok(Wahl::Unveraendert) => {}
                        Err(e) => {
                            ui.colored_label(crate::app::RED, e);
                        }
                    }
                });
        });
        if let Some((ix, id, token)) = zeigen {
            if self.book.identity.key(&format!("item/{id}")) != token
                || f.daten
                    .abgleichen(stand.0, stand.1, stand.2, stand.3)
                    .is_err()
            {
                self.note(
                    "Die Auswahl gehört zu einem anderen Stand. Bitte öffne die Ansicht erneut.",
                    true,
                );
                return;
            }
            if self.book.index() == ix || self.switch_floor(ix) {
                self.run_entry_action(crate::einstieg::Action::Plan);
                self.select(Some(id));
                if self.sel.is_none() {
                    self.note(
                        "Dieses Bauteil ist im Grundriss nicht mehr vorhanden.",
                        true,
                    );
                }
            }
        } else if !zurueck {
            self.fachansicht = Some(f)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fachmodell_haelt_geschoss_und_token_ohne_den_entwurf_zu_aendern() {
        let c = egui::Context::default();
        let mut p = Plan::new(&c);
        p.sample_house();
        let vorher = (p.doc.clone(), p.book.clone());
        let f = p.fachmodell().unwrap();
        assert_eq!(f.nummer, 0);
        let g = f.daten.gebaeude().unwrap();
        assert!(g.geschosse.values().any(|&ix| ix == 1));
        for (ix, d) in [
            (0, &p.doc),
            (1, &p.book.house.as_ref().unwrap().levels[1].plan),
        ] {
            for i in d.items.iter().filter(|i| i.kind == crate::kern::Kind::Wall) {
                let k = p.book.identity.key(&format!("item/{}", i.id));
                assert_eq!(g.geschosse.get(&k), Some(&ix));
                assert_eq!(f.ziele.get(&k), Some(&(ix, i.id)));
            }
        }
        p.fachansicht = Some(f);
        let _ = c.run(Default::default(), |ctx| p.fachansicht_ui(ctx));
        assert!(p.fachansicht.as_ref().unwrap().fenster.ansicht().is_some());
        assert_eq!(vorher, (p.doc, p.book));
    }

    #[test]
    fn klick_im_obergeschoss_springt_zum_selben_bauteil_im_grundriss() {
        use egui::{vec2, Context, Event, Pos2, RawInput, Rect, Shape};
        fn bild(c: &Context, p: &mut Plan, events: Vec<Event>) -> egui::FullOutput {
            c.run(
                RawInput {
                    events,
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280., 720.))),
                    ..Default::default()
                },
                |ctx| p.fachansicht_ui(ctx),
            )
        }
        fn klick(c: &Context, p: &mut Plan, pos: Pos2) {
            for pressed in [true, false] {
                bild(
                    c,
                    p,
                    vec![
                        Event::PointerMoved(pos),
                        Event::PointerButton {
                            pos,
                            button: egui::PointerButton::Primary,
                            pressed,
                            modifiers: Default::default(),
                        },
                    ],
                );
            }
        }
        let c = Context::default();
        let mut p = Plan::new(&c);
        p.sample_house();
        assert_eq!(p.book.index(), 0);
        p.fachansicht_oeffnen();
        for _ in 0..2 {
            bild(&c, &mut p, Vec::new());
        }
        let f = p.fachansicht.as_ref().unwrap();
        let a = f.fenster.ansicht().unwrap();
        let m = a.sichtbar();
        let (b, r) = a.viewer.bildstand(m).unwrap();
        let szene = m.szene();
        let index = ansicht3d::treffer::Index::neu(&szene);
        let (pos, token, id) = (1..48)
            .flat_map(|i| (1..48).map(move |j| (i, j)))
            .find_map(|(i, j)| {
                let pos = r.lerp_inside(vec2(i as f32 / 48., j as f32 / 48.));
                let (nr, _, punkt) =
                    index.punkt(&szene, b, (pos - r.min) * b.ss as f32, None, true);
                let k = m.kennung(nr)?;
                let &(geschoss, lokal) = f.ziele.get(&k.id)?;
                (geschoss == 1 && punkt.is_some() && b.hit(pos - r.min) == nr)
                    .then(|| (pos, k.id.clone(), lokal))
            })
            .expect("Sichtbares Bauteil im Obergeschoss");
        klick(&c, &mut p, pos);
        assert_eq!(
            p.fachansicht.as_ref().unwrap().wahl.as_deref(),
            Some(token.as_str())
        );
        let ausgabe = bild(&c, &mut p, Vec::new());
        let knopf = ausgabe
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                Shape::Text(t) if t.galley.text() == "Im Grundriss zeigen" => {
                    Some(t.pos + t.galley.size() * 0.5)
                }
                _ => None,
            })
            .expect("Rückweg zum Grundriss");
        klick(&c, &mut p, knopf);
        assert!(p.fachansicht.is_none());
        assert_eq!(p.book.index(), 1);
        assert!(!p.perspective);
        assert_eq!(p.sel, Some(id));
        assert_eq!(p.book.identity.key(&format!("item/{id}")), token);
    }
}
