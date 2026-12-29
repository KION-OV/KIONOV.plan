use crate::app::Plan;
use eframe::egui::*;
use std::path::PathBuf;
#[derive(Default)]
pub struct Capture {
    pub(crate) stage: u8,
    frames: u32,
    requested: bool,
    orbit: Option<(std::time::Instant, u64, Vec<f64>)>,
}
pub(crate) fn write(image: &ColorImage, path: PathBuf) {
    let f = std::fs::File::create(path).unwrap();
    let mut enc = png::Encoder::new(f, image.width() as u32, image.height() as u32);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header()
        .unwrap()
        .write_image_data(
            &image
                .pixels
                .iter()
                .flat_map(|p| p.to_array())
                .collect::<Vec<_>>(),
        )
        .unwrap();
}
impl Plan {
    fn capture_stair(&mut self, c: &Context, ai: bool) {
        use crate::{
            app::Tool,
            detail::{decode, encode},
            kern::{Kind, Pt},
        };
        let step = self.screenshot.stage;
        if step == 3 && self.st.job.is_some() {
            return;
        }
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("Test");
        self.notice = None;
        let image = c.input(|i| {
            i.events.iter().find_map(|e| {
                if let Event::Screenshot { image, .. } = e {
                    Some(image.clone())
                } else {
                    None
                }
            })
        });
        if let Some(img) = image {
            let filename = [
                "Lauf",
                "Grundriss",
                "Oeffnung",
                "Variante",
                "Korrektur",
                "Modell",
                "Schnitt",
                "Ergebnis",
            ];
            write(
                &img,
                root.join(format!("Treppe-{step}-{}.png", filename[step as usize])),
            );
            self.screenshot = Capture {
                stage: step + 1,
                ..Default::default()
            };
            match step {
                0 => {
                    std::fs::write(root.join("Treppe.json"), encode(&self.doc, &self.book))
                        .unwrap();
                    if ai {
                        if let Err(msg) = self.start_stair(c) {
                            self.st.error = msg
                        }
                    }
                    self.tool(Tool::Draw(Kind::Line));
                    self.place(Pt::new(9., 0.4));
                    self.place(Pt::new(10.5, 0.4));
                    self.stop();
                    self.tool(Tool::Select);
                }
                1 => {
                    self.switch_floor(1);
                }
                2 => {
                    self.open_stair(0);
                    if !ai {
                        let e = self.st.edit.as_mut().unwrap();
                        e.stair.rises = 19;
                        e.stair
                            .optimize(self.book.house.as_ref().unwrap(), 2.1)
                            .unwrap();
                    }
                }
                3 => {
                    let e = self.st.edit.as_mut().unwrap();
                    let valid = e.stair.rises == 19
                        && e.stair.covered == 5
                        && (!ai || e.suggested.is_some())
                        && self.st.error.is_empty();
                    let report=format!("Lokale KI = {ai}\n19 Steigungen, 5 überdeckte Auftritte = {valid}\n{} {}\n",e.question,self.st.error);
                    std::fs::write(root.join("Treppe.txt"), report).unwrap();
                    if valid {
                        e.stair.width = 1.08;
                    }
                }
                4 => {
                    let approved = self.approve_stair().is_ok();
                    let data = encode(&self.doc, &self.book);
                    let same =
                        decode(data.as_bytes()).is_ok_and(|(d, b)| d == self.doc && b == self.book);
                    let h = self.book.house.as_ref().unwrap();
                    let s = h.treppe(0).unwrap();
                    let preserved = h
                        .doc(&self.doc, 0)
                        .items
                        .last()
                        .is_some_and(|i| i.kind == Kind::Line && i.id > 72);
                    let log = h.stair_log.last().is_some_and(|l| {
                        l.original.as_ref().is_some_and(|s| s.rises == 18)
                            && l.applied.as_ref().is_some_and(|s| s.width == 1.08)
                            && (!ai || l.proposed.as_ref().is_some_and(|s| s.width == 1.04))
                    });
                    let mut report = std::fs::read_to_string(root.join("Treppe.txt")).unwrap();
                    report.push_str(&format!("Freigabe = {approved}\nHandkorrektur im Verlauf = {log}\nLinie erhalten = {preserved}\nJSON neu gelesen = {same}\nÖffnung {:.6} m², netto {:.6} m³, freies Maß {:.6} m\n",s.area(),h.net_m3(1),s.air(h)));
                    std::fs::write(root.join("Treppe.txt"), report).unwrap();
                    std::fs::write(root.join("Treppe-Ergebnis.json"), data).unwrap();
                    for ix in [0, 1] {
                        self.switch_floor(ix);
                        std::fs::write(
                            root.join(format!("Treppe-Plan-{ix}.svg")),
                            crate::export::svg_book(&self.doc, &self.book),
                        )
                        .unwrap();
                        std::fs::write(
                            root.join(format!("Treppe-Plan-{ix}.dxf")),
                            crate::export::dxf_book(&self.doc, &self.book),
                        )
                        .unwrap();
                    }
                    self.tool(Tool::Select);
                    self.perspective = true;
                    self.bau.gap = 0.;
                    self.bau.cap = false;
                    self.view.pitch = 0.98;
                    self.view.renderer.invalidate();
                }
                5 => {
                    self.switch_floor(0);
                    self.open_section();
                    std::fs::write(root.join("Treppe-Schnitt.svg"), self.section_svg().unwrap())
                        .unwrap();
                }
                6 => {
                    self.open_stair(0);
                }
                _ => {
                    self.allow_exit = true;
                    c.send_viewport_cmd(ViewportCommand::Close);
                    return;
                }
            }
        } else {
            self.screenshot.frames += 1;
            if self.screenshot.frames >= 5 && !self.screenshot.requested {
                self.screenshot.requested = true;
                c.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
            }
        }
        c.request_repaint_after(std::time::Duration::from_millis(70));
    }
    fn capture_house(&mut self, c: &Context, ai: bool) {
        use crate::{
            app::Tool,
            detail::{decode, encode, Basis, Cut},
            ebenen::{revise, Edit},
            kern::{Kind, Pt},
        };
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("Test");
        let step = self.screenshot.stage;
        if step == 5 && (self.ng.busy.is_some() || !self.ng.queue.is_empty()) {
            return;
        }
        self.notice = None;
        let image = c.input(|i| {
            i.events.iter().find_map(|e| {
                if let Event::Screenshot { image, .. } = e {
                    Some(image.clone())
                } else {
                    None
                }
            })
        });
        if let Some(image) = image {
            let names = [
                "Modell",
                "Hoehen",
                "Schnitt",
                "Grundriss",
                "Kompakt",
                "Deckenrand",
                "Verlauf",
                "Ergebnis",
            ];
            write(
                &image,
                root.join(format!("Haus-{step}-{}.png", names[step as usize])),
            );
            self.screenshot = Capture {
                stage: step + 1,
                ..Default::default()
            };
            match step {
                0 => {
                    std::fs::write(root.join("Haus.json"), encode(&self.doc, &self.book)).unwrap();
                    let mut e = Edit::from(self.book.house.as_ref().unwrap());
                    e.height = 3.15;
                    self.bau.inputs = Some(e);
                }
                1 => {
                    let d =
                        revise(&self.doc, &self.book, self.bau.inputs.as_ref().unwrap()).unwrap();
                    self.apply_revision(c, d, ai);
                    self.open_section();
                    std::fs::write(root.join("Haus-Schnitt.svg"), self.section_svg().unwrap())
                        .unwrap();
                }
                2 => {
                    self.tool(Tool::Draw(Kind::Line));
                    self.place(Pt::new(9., 0.4));
                    self.place(Pt::new(10.5, 0.4));
                    self.stop();
                    self.tool(Tool::Select);
                }
                3 => {
                    self.switch_floor(1);
                    self.perspective = true;
                    self.bau.gap = 0.;
                    self.bau.cap = false;
                    self.view.renderer.invalidate();
                }
                4 if ai => self.open_detail(42),
                5 => {
                    let h = self.book.house.as_ref().unwrap();
                    let original = (h.z(1) - 3.48).abs() < 0.00001
                        && self.book.history.is_empty()
                        && h.doc(&self.doc, 0)
                            .items
                            .iter()
                            .filter(|i| i.kind == Kind::Wall && i.height == 3.15)
                            .count()
                            == 12;
                    let proposal = self.ng.drafts.get(&42).is_some_and(|d| {
                        d.fresh(&self.doc, &self.book)
                            && d.error.is_empty()
                            && d.ai
                            && d.spec.impact == 40.
                            && d.spec.screed == 65.
                    });
                    let mut report=format!("Geschosshöhe und 12 Wände = {original}\nKI-Vorschlag an Wand 42 · 40 und 65 mm = {proposal}\n");
                    if let Some(mut draft) = self.ng.drafts.get(&42).cloned() {
                        report.push_str(&format!(
                            "{}  {}  {}\n",
                            draft.reason, draft.check, draft.error
                        ));
                        draft.spec.screed = 60.;
                        self.edit_spec(&draft.base, draft.spec);
                    }
                    let applied = self.approve_detail(42);
                    let data = encode(&self.doc, &self.book);
                    let same =
                        decode(data.as_bytes()).is_ok_and(|(d, b)| d == self.doc && b == self.book);
                    let h = self.book.house.as_ref().unwrap();
                    let linked = (h.z(1) - 3.485).abs() < 0.00001
                        && (h.top() - 6.435).abs() < 0.00001
                        && self.book.spec(&Basis::read(&self.doc, 40).unwrap()).impact == 40.
                        && h.doc(&self.doc, 0)
                            .items
                            .last()
                            .is_some_and(|i| i.kind == Kind::Line && i.id > 72);
                    report.push_str(&format!("Korrigiert und übernommen = {applied}\nFFB 3,485 m, Dach 6,435 m, andere Wand und EG-Linie erhalten = {linked}\nGespeichert und neu eingelesen = {same}\n"));
                    std::fs::write(root.join("Haus-KI.json"), data).unwrap();
                    std::fs::write(root.join("Haus-KI.txt"), report).unwrap();
                    if let Some((mut b, s, status)) = self.manual_detail() {
                        self.book.locate(&mut b);
                        std::fs::write(
                            root.join("Haus-Deckenrand.svg"),
                            crate::papier::sheet(
                                "Haus am Hof · 1. OG",
                                &b,
                                &s,
                                &status,
                                &[Cut::Slab],
                            ),
                        )
                        .unwrap();
                    }
                }
                6 => {
                    self.open_section();
                    std::fs::write(root.join("Haus-Ergebnis.svg"), self.section_svg().unwrap())
                        .unwrap();
                }
                _ => {
                    self.allow_exit = true;
                    c.send_viewport_cmd(ViewportCommand::Close);
                    return;
                }
            }
            c.request_repaint();
            return;
        }
        self.screenshot.frames += 1;
        if self.screenshot.frames >= 5 && !self.screenshot.requested {
            self.screenshot.requested = true;
            c.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
        }
        c.request_repaint_after(std::time::Duration::from_millis(70))
    }
    fn capture_section(&mut self, c: &Context, ai: bool) {
        use crate::{
            app::Tool,
            detail::{decode, encode},
            kern::{Kind, Op, Pt},
            querschnitt::{Axis, BRIEF},
        };
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("Test");
        let step = self.screenshot.stage;
        if step == 5 && (self.ng.busy.is_some() || !self.ng.queue.is_empty()) {
            return;
        }
        if step == 5 {
            self.notice = None;
        }
        let image = c.input(|i| {
            i.events.iter().find_map(|e| {
                if let Event::Screenshot { image, .. } = e {
                    Some(image.clone())
                } else {
                    None
                }
            })
        });
        if let Some(image) = image {
            let names = [
                "Schnitt",
                "Linie",
                "Diagonal",
                "Anschluss",
                "Hoehen",
                "Ergebnisse",
                "Pruefung",
                "Verlauf",
            ];
            write(
                &image,
                root.join(format!("EG-{step}-{}.png", names[step as usize])),
            );
            self.screenshot = Capture {
                stage: step + 1,
                ..Default::default()
            };
            match step {
                0 => {
                    std::fs::write(root.join("Schnitt.svg"), self.section_svg().unwrap()).unwrap();
                    self.section.large = true;
                }
                1 => self.set_axis(Axis {
                    a: Pt::new(-1., 0.8),
                    b: Pt::new(13., 6.1),
                }),
                2 => {
                    self.set_axis(Axis::middle(&self.doc, false));
                    self.select(Some(19));
                    self.section_detail()
                }
                3 => {
                    self.open_section();
                    let mut item = self.edit.clone().unwrap();
                    item.sill = 1.05;
                    self.execute(&[Op::Set { item }]);
                    self.section.request = BRIEF.into();
                    std::fs::write(
                        root.join("Schnitt-geaendert.svg"),
                        self.section_svg().unwrap(),
                    )
                    .unwrap();
                }
                4 if ai => {
                    let profile = self.profile();
                    let n = self.schedule_section(c, &profile);
                    self.tool(Tool::Draw(Kind::Line));
                    self.place(Pt::new(9., 0.4));
                    self.place(Pt::new(10.5, 0.4));
                    self.stop();
                    self.open_section();
                    std::fs::write(root.join("Schnitt-KI.txt"), format!("Aufträge = {n}\n"))
                        .unwrap();
                }
                5 => {
                    self.open_detail(19);
                    self.notice = None;
                }
                6 => {
                    let mut report = std::fs::read_to_string(root.join("Schnitt-KI.txt")).unwrap();
                    for id in [19, 24] {
                        let ok = self.ng.drafts.get(&id).is_some_and(|d| {
                            d.ai && d.error.is_empty()
                                && d.fresh(&self.doc, &self.book)
                                && d.spec.projection == 60.
                                && d.spec.slope == 6.
                        });
                        report.push_str(&format!("Fenster {id} Auftrag erfüllt = {ok}\n"));
                        if let Some(d) = self.ng.drafts.get(&id) {
                            report.push_str(&format!("{}  {}  {}\n", d.reason, d.check, d.error));
                        }
                    }
                    let untouched = self.book.history.is_empty() && self.doc.items.len() == 37;
                    if let Some(mut d) = self.ng.drafts.get(&19).cloned() {
                        d.spec.projection = 65.;
                        self.edit_spec(&d.base, d.spec)
                    }
                    let approved = self.approve_detail(19);
                    let other = self.ng.drafts.remove(&24);
                    let single = self.book.windows.contains_key(&19)
                        && !self.book.windows.contains_key(&24)
                        && other.is_some();
                    let data = encode(&self.doc, &self.book);
                    let saved = decode(data.as_bytes()).is_ok_and(|(d, b)| {
                        d == self.doc
                            && b == self.book
                            && b.section.is_some()
                            && d.items.last().is_some_and(|i| i.kind == Kind::Line)
                            && b.history.last().is_some_and(|n| {
                                n.id == 19
                                    && n.edited
                                    && n.after.projection == 65.
                                    && n.suggested.as_ref().is_some_and(|s| s.projection == 60.)
                            })
                    });
                    std::fs::write(root.join("Schnitt-KI.json"), data).unwrap();
                    report.push_str(&format!("Modell bis zur Prüfung unverändert = {untouched}\nKorrigiert und übernommen = {approved}\nZweites Fenster verworfen = {single}\nSchnitt, Linie, Korrektur neu eingelesen = {saved}"));
                    std::fs::write(root.join("Schnitt-KI.txt"), report).unwrap();
                    self.notice = None;
                }
                _ => {
                    self.allow_exit = true;
                    c.send_viewport_cmd(ViewportCommand::Close);
                    return;
                }
            }
            c.request_repaint();
            return;
        }
        self.screenshot.frames += 1;
        if self.screenshot.frames >= 5 && !self.screenshot.requested {
            self.screenshot.requested = true;
            c.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
        }
        c.request_repaint_after(std::time::Duration::from_millis(70))
    }
    fn capture_studio(&mut self, c: &Context) {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("Test");
        let ai = std::env::args().any(|a| a == "--parallel");
        let step = self.screenshot.stage;
        if step == 6 && self.ng.busy.is_some() {
            return;
        }
        if step == 6 {
            self.notice = None;
        }
        if step > 7 {
            return;
        }
        let got = c.input(|i| {
            i.events.iter().find_map(|e| {
                if let Event::Screenshot { image, .. } = e {
                    Some(image.clone())
                } else {
                    None
                }
            })
        });
        if let Some(image) = got {
            let labels = [
                "Fensterbank",
                "Laibung",
                "Sturz",
                "Sockel",
                "Deckenrand",
                "Grundriss",
                "Vorschlag",
                "Verlauf",
            ];
            write(
                &image,
                root.join(format!("NG-{step}-{}.png", labels[step as usize])),
            );
            self.screenshot = Capture {
                stage: step + 1,
                ..Default::default()
            };
            match step {
                0..=3 => {
                    self.ng.view(crate::detail::CUTS[step as usize + 1]);
                }
                4 => {
                    let b = crate::detail::Basis::read(&self.doc, 18).unwrap();
                    let state = self.book.spec(&b);
                    let _ = std::fs::write(
                        root.join("Anschluesse.svg"),
                        crate::papier::sheet(
                            &self.title,
                            &b,
                            &state,
                            "Vorlage",
                            &crate::detail::CUTS,
                        ),
                    );
                    self.ng.open = false;
                    if ai {
                        self.enqueue_now(c, 18, crate::assistenz::WINDOW.into());
                        self.tool(crate::app::Tool::Draw(crate::kern::Kind::Line));
                        self.place(crate::kern::Pt::new(9., 0.4));
                        self.place(crate::kern::Pt::new(10.5, 0.4));
                        self.stop();
                        self.tool(crate::app::Tool::Select);
                        self.select(Some(18));
                    }
                }
                5 if ai => {
                    self.open_detail(18);
                    self.notice = None;
                }
                6 => {
                    let before = self.doc.clone();
                    let verified = self.ng.drafts.get(&18).is_some_and(|d| {
                        d.ai && d.spec.slope == 6.
                            && d.spec.projection == 60.
                            && d.fresh(&self.doc, &self.book)
                    }) && self.book.history.is_empty()
                        && self.doc.items.len() == 37;
                    if let Some(mut d) = self.ng.drafts.get(&18).cloned() {
                        d.spec.projection = 65.;
                        self.edit_spec(&d.base, d.spec);
                    }
                    let approved = self.approve_detail(18);
                    let correct = self.doc == before
                        && self
                            .book
                            .history
                            .last()
                            .is_some_and(|n| n.ai && n.edited && n.after.projection == 65.)
                        && self
                            .doc
                            .items
                            .last()
                            .is_some_and(|i| i.kind == crate::kern::Kind::Line);
                    let data = crate::detail::encode(&self.doc, &self.book);
                    let loaded = crate::detail::decode(data.as_bytes())
                        .is_ok_and(|(d, b)| d == self.doc && b == self.book);
                    let _ = std::fs::write(root.join("Parallel.json"), data);
                    let _=std::fs::write(root.join("Parallel.txt"),format!("Vorschlag am unveränderten Wandstand = {verified}\nÜbernahme = {approved}\nKorrektur und parallele Linie erhalten = {correct}\nJSON-Rücklesen = {loaded}"));
                    self.notice = None;
                }
                _ => {
                    self.allow_exit = true;
                    c.send_viewport_cmd(ViewportCommand::Close);
                    return;
                }
            }
            c.request_repaint();
            return;
        }
        self.screenshot.frames += 1;
        if self.screenshot.frames >= 5 && !self.screenshot.requested {
            self.screenshot.requested = true;
            c.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
        }
        c.request_repaint_after(std::time::Duration::from_millis(70))
    }
    fn capture_output(&mut self, c: &Context) {
        use crate::{ausgabe, detail, ifc_check, mengen, planblatt, prueflauf};
        use std::fs;
        let step = self.screenshot.stage;
        if step == 6 && self.out.job.is_some() {
            return;
        }
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("Test");
        self.notice = None;
        let image = c.input(|i| {
            i.events.iter().find_map(|e| {
                if let Event::Screenshot { image, .. } = e {
                    Some(image.clone())
                } else {
                    None
                }
            })
        });
        if let Some(img) = image {
            let tag = [
                "Blatt",
                "Raeume",
                "Mengen",
                "Oeffnungen",
                "Pruefliste",
                "IFC",
                "Vorschlag",
                "OG",
                "Paket",
                "Korrektur",
            ][step as usize];
            write(&img, root.join(format!("Europa-{step}-{tag}.png")));
            self.screenshot = Capture {
                stage: step + 1,
                ..Default::default()
            };
            match step {
                0 => {
                    let m = &self.book.meta;
                    fs::write(
                        root.join("Europa-DE.pdf"),
                        planblatt::pdf_all(&self.doc, &self.book, m).unwrap(),
                    )
                    .unwrap();
                    for i in [2, 3] {
                        let mut lang = m.clone();
                        lang.lang = i;
                        fs::write(
                            root.join(format!("Europa-{}.pdf", ausgabe::LANG[i])),
                            planblatt::pdf_all(&self.doc, &self.book, &lang).unwrap(),
                        )
                        .unwrap();
                    }
                    let (s, inv) = ifc_check::checked(&self.doc, &self.book, m).unwrap();
                    let reference = root.join("Europa-DE.ifc");
                    fs::write(&reference, s).unwrap();
                    let read = ifc_check::read(&fs::read(&reference).unwrap()).unwrap();
                    assert_eq!(inv.objects, read.objects);
                    self.out.other = Some(("Europa-DE.ifc".into(), read));
                    self.out.tab = 1;
                }
                1..=4 => self.out.tab = step as usize + 1,
                5 => {
                    self.out.tab = 0;
                    if let Err(e) = self.start_output(c) {
                        self.out.error = e;
                    }
                }
                6 => {
                    let Some(mut proposed) = self.out.suggested.clone() else {
                        fs::write(
                            root.join("Europa.txt"),
                            format!("KI fehlgeschlagen   {}", self.out.error),
                        )
                        .unwrap();
                        self.allow_exit = true;
                        c.send_viewport_cmd(ViewportCommand::Close);
                        return;
                    };
                    let correct = proposed.lang == 1
                        && proposed.revision == "B"
                        && proposed.format == 1
                        && proposed.scale == 50
                        && self.book.meta.revision == "A";
                    let info = format!("{proposed:?}");
                    proposed.revision = "B1".into();
                    self.out.preview = Some(proposed);
                    self.approve_output().unwrap();
                    let data = detail::encode(&self.doc, &self.book);
                    let ok = detail::decode(data.as_bytes())
                        .is_ok_and(|(d, b)| d == self.doc && b == self.book);
                    fs::write(root.join("Europa.json"), data).unwrap();
                    let m = &self.book.meta;
                    let dest = ausgabe::save_folder(
                        &root,
                        "Europa",
                        ausgabe::package(&self.doc, &self.book).unwrap(),
                    )
                    .unwrap();
                    let inv =
                        ifc_check::read(&fs::read(dest.join(format!("{}.ifc", m.stem()))).unwrap())
                            .unwrap();
                    let compare = ifc_check::compare(&inv, &self.out.other.as_ref().unwrap().1);
                    let issues = prueflauf::issues(&self.doc, &self.book, m);
                    let counts = mengen::tables(&self.doc, &self.book, m)
                        .iter()
                        .map(|t| t.rows.len())
                        .collect::<Vec<_>>();
                    let report=format!("KI {info}\nKI korrekt vor Freigabe = {correct}\nKorrigiert = {}\nJSON identisch = {ok}\nIFC = {compare:?}\nSTEP = {}\nListen = {counts:?}\nHinweise = {}\nPaket = {}\n",m.revision,inv.n,issues.len(),dest.display());
                    fs::write(root.join("Europa.txt"), report).unwrap();
                    self.switch_floor(1);
                }
                7 => self.out.package_open = true,
                8 => {
                    self.out.package_open = false;
                    self.out.tab = 4;
                    let issues = prueflauf::issues(&self.doc, &self.book, &self.book.meta);
                    self.out.fix = Some((issues[3].clone(), self.book.meta.sill_mm));
                }
                _ => {
                    self.allow_exit = true;
                    c.send_viewport_cmd(ViewportCommand::Close);
                    return;
                }
            }
        } else {
            self.screenshot.frames += 1;
            if self.screenshot.frames >= 5 && !self.screenshot.requested {
                self.screenshot.requested = true;
                c.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
            }
        }
        c.request_repaint_after(std::time::Duration::from_millis(70));
    }
    fn capture_workshop(&mut self, c: &Context) {
        use crate::{app::Tool, detail, ifc_check};
        use std::{fs, time::Duration};
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("Test");
        let s = self.screenshot.stage;
        if s == 5 && !self.ifc_view.poll() {
            c.request_repaint_after(Duration::from_millis(100));
            return;
        }
        if s == 7 && (self.ng.busy.is_some() || !self.ng.queue.is_empty()) {
            c.request_repaint_after(Duration::from_millis(330));
            return;
        }
        self.notice = None;
        let img = c.input(|i| {
            i.events.iter().find_map(|e| {
                if let Event::Screenshot { image, .. } = e {
                    Some(image.clone())
                } else {
                    None
                }
            })
        });
        if let Some(img) = img {
            let tag = [
                "Grundriss",
                "Serie",
                "Versatz",
                "Elektro",
                "Luft",
                "IFC",
                "Auftrag",
                "Pruefung",
                "Detail",
            ][s as usize];
            write(&img, root.join(format!("Werkstatt-{s}-{tag}.png")));
            self.screenshot = Capture {
                stage: s + 1,
                ..Default::default()
            };
            match s {
                0 => {
                    fs::write(
                        root.join("Werkstatt.json"),
                        detail::encode(&self.doc, &self.book),
                    )
                    .unwrap();
                    fs::write(
                        root.join("Werkstatt-Technik.csv"),
                        self.book.tech.csv(&self.doc, &self.book),
                    )
                    .unwrap();
                    self.open_series(21);
                    self.series.all = true;
                    self.series.matching_width();
                    self.series.width = 2200.;
                    self.series.sill = 850.;
                }
                1 => {
                    self.series.open = false;
                    self.select(Some(11));
                    self.open_offset();
                    let o = self.offset.as_mut().unwrap();
                    o.only_line = true;
                    o.mm = 600;
                    o.copies = 4;
                    o.right = false;
                }
                2 => {
                    self.offset = None;
                    self.tool(Tool::Select);
                    self.tech.open = true;
                }
                3 => {
                    self.tech.air = true;
                }
                4 => {
                    self.open_output(5);
                    let (data, inv) =
                        ifc_check::checked(&self.doc, &self.book, &self.book.meta).unwrap();
                    let file = root.join("Werkstatt.ifc");
                    fs::write(&file, data).unwrap();
                    self.out.other = Some(("Werkstatt.ifc".into(), inv));
                    self.ifc_space = true;
                    self.ifc_view.load(fs::read(file).unwrap());
                }
                5 => {
                    self.tool(Tool::Select);
                    self.select(Some(21));
                    self.open_campaign();
                    self.campaign.chosen = [21, 57].into_iter().collect();
                }
                6 => {
                    if let Err(e) = self.stage_group(true) {
                        self.campaign.message = e;
                    }
                    self.campaign.open = false;
                }
                7 => {
                    let mut report = format!(
                        "IFC (Körper, Dreiecke, übersprungen) = {:?}\n",
                        self.ifc_view.stats()
                    );
                    for (id, v) in &self.ng.drafts {
                        report.push_str(&format!(
                            "{id} · KI {} · {:?} · {} · {} · Fehler {}\n",
                            v.ai,
                            v.changes(),
                            v.reason,
                            v.check,
                            v.error
                        ));
                    }
                    let ready = self.campaign.chosen.iter().all(|id| {
                        self.ng.drafts.get(id).is_some_and(|v| {
                            v.ai && v.error.is_empty() && v.fresh(&self.doc, &self.book)
                        })
                    });
                    let old = self.book.clone();
                    if let Some(v) = self.ng.drafts.get_mut(&21) {
                        v.spec.projection = 65.;
                        v.edited = true;
                    }
                    let approval = self.take_group();
                    let data = detail::encode(&self.doc, &self.book);
                    let loaded = detail::decode(data.as_bytes())
                        .is_ok_and(|(d, b)| d == self.doc && b == self.book);
                    let history = self.book.history.len();
                    if approval.is_ok() {
                        fs::write(root.join("Werkstatt-Ergebnis.json"), data).unwrap();
                        self.history(false);
                    }
                    let undo = approval.is_ok() && self.book == old;
                    report.push_str(&format!("Zwei gültige KI-Vorschläge = {ready}\nÜbernahme = {approval:?}\nÄnderungen = {history}\nJSON stimmt = {loaded}\nRücknahme = {undo}\n"));
                    fs::write(root.join("Werkstatt.txt"), report).unwrap();
                    if approval.is_ok() {
                        self.history(true)
                    }
                    self.campaign.open = false;
                    self.open_detail(21);
                }
                _ => {
                    self.allow_exit = true;
                    c.send_viewport_cmd(ViewportCommand::Close);
                    return;
                }
            }
        } else {
            if s == 7 {
                self.campaign.open = true;
            }
            self.screenshot.frames += 1;
            if self.screenshot.frames >= 17 && !self.screenshot.requested {
                self.screenshot.requested = true;
                c.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
            }
        }
        c.request_repaint_after(Duration::from_millis(48));
    }
    fn capture_design(&mut self, c: &Context) {
        use crate::{app::Tool, detail, ifc_check, kern::Pt};
        use std::{fs, time::Duration};
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("Test");
        let s = self.screenshot.stage;
        if s == 1 && self.job.is_some() {
            c.request_repaint_after(Duration::from_millis(100));
            return;
        }
        if s >= 5 && !self.ifc_view.poll() {
            c.request_repaint_after(Duration::from_millis(100));
            return;
        }
        let ai = std::env::args().any(|a| a == "--entwurf-ki");
        if s == 1 && ai && self.group.suggestion.is_none() {
            let msg = self
                .notice
                .as_ref()
                .map(|n| n.0.as_str())
                .unwrap_or("Keine Antwort");
            fs::write(root.join("Entwurf-KI.txt"), msg).unwrap();
            std::process::exit(2)
        }
        self.notice = None;
        let img = c.input(|i| {
            i.events.iter().find_map(|e| {
                if let Event::Screenshot { image, .. } = e {
                    Some(image.clone())
                } else {
                    None
                }
            })
        });
        if let Some(img) = img {
            let tag = [
                "Auswahl",
                "Vorschau",
                "Kopie",
                "Geschoss",
                "Kennungen",
                "Achsen",
                "Teilmodell",
                "Massstab",
            ][s as usize];
            write(&img, root.join(format!("Entwurf-{s}-{tag}.png")));
            self.screenshot = Capture {
                stage: s + 1,
                ..Default::default()
            };
            if s >= 5 {
                let mut report = fs::read_to_string(root.join("Entwurf.txt")).unwrap();
                report.push_str(&format!(
                    "{tag} · (Körper, Dreiecke, ausgelassen) {:?}\n",
                    self.ifc_view.stats()
                ));
                fs::write(root.join("Entwurf.txt"), report).unwrap();
            }
            match s {
                0 => {
                    assert!(self.group_active());
                    if ai {
                        self.prompt = crate::gruppenauftrag::EXAMPLE.into();
                        self.start_ai(c)
                    } else {
                        self.preview_group(true, Pt::new(0., -9.));
                    }
                    self.fit = true;
                }
                1 => {
                    if ai {
                        let (copy, delta, request) = self.group.suggestion.as_ref().unwrap();
                        let valid = *copy && delta.dist(Pt::new(0., -9.)) < 1e-8;
                        fs::write(root.join("Entwurf-KI.txt"),format!("Auftrag · {request}\nAuswahl · {:?}\nKopie · {copy}\nVersatz in m · X {} · Y {}\nSollwert und Aktion stimmen · {valid}\n",self.highlighted(),delta.x,delta.y)).unwrap();
                        if !valid {
                            std::process::exit(3)
                        }
                    }
                    let before = self.doc.items.len();
                    self.finish_group();
                    assert_eq!(self.doc.items.len(), before + 5);
                    let data = detail::encode(&self.doc, &self.book);
                    fs::write(root.join("Entwurf-Stand.json"), data).unwrap();
                    let (d, b) =
                        detail::decode(&fs::read(root.join("Entwurf-Stand.json")).unwrap())
                            .unwrap();
                    assert_eq!((&d, &b), (&self.doc, &self.book));
                    let (step, _) = ifc_check::checked(&d, &b, &b.meta).unwrap();
                    fs::write(root.join("Entwurf-Stand.ifc"), step).unwrap();
                }
                2 => {
                    self.history(false);
                    assert!(!self.dirty());
                    self.tool(Tool::Select);
                    self.perspective = true;
                    self.remove_floor = true;
                }
                3 => {
                    self.remove_floor = false;
                    self.open_output(5);
                    self.identity_open = true;
                }
                4..=6 => {
                    self.identity_open = false;
                    let file = [
                        "03-Raum-mm-gedreht.ifc",
                        "08-Teilmodell-mm.ifc",
                        "11-mm-als-m.ifc",
                    ][(s - 4) as usize];
                    if s == 4 {
                        fs::write(root.join("Entwurf.txt"),"Kopie +5 · JSON erneut geladen · IFC geprüft · Rücknahme vollständig\n").unwrap();
                    }
                    let bytes = fs::read(root.join("IFC-02").join(file)).unwrap();
                    self.out.other = Some((file.into(), ifc_check::read(&bytes).unwrap()));
                    self.ifc_space = true;
                    self.ifc_view.load(bytes);
                }
                _ => {
                    self.allow_exit = true;
                    c.send_viewport_cmd(ViewportCommand::Close);
                    return;
                }
            }
        } else {
            self.screenshot.frames += 1;
            if self.screenshot.frames >= 17 && !self.screenshot.requested {
                self.screenshot.requested = true;
                c.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
            }
        }
        c.request_repaint_after(Duration::from_millis(48));
    }
    fn capture_daily(&mut self, c: &Context, stop: bool) {
        use std::{fs, time::Duration};
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("Test");
        let log = root.join("Alltag.txt");
        let s = self.screenshot.stage;
        if stop {
            if s == 0 {
                self.campaign.chosen = [21].into_iter().collect();
                self.campaign.projection = 65.;
                self.stage_group(false).unwrap();
                self.campaign.chosen = [20, 24].into_iter().collect();
                self.stage_group(true).unwrap();
                self.ng.agenda = true;
                self.screenshot.stage = 1;
            } else if self.server.is_some() && self.ng.busy.is_some() {
                let id = self.ng.busy.as_ref().unwrap().id;
                self.checkpoint().unwrap();
                fs::write(log,format!("Lokales Modell bereit · F-{id} läuft · F-21 von Hand 65 mm · F-24 wartet\n")).unwrap();
                self.cancel_detail();
                self.allow_exit = true;
                self.screenshot.stage = 2;
                c.send_viewport_cmd(ViewportCommand::Close);
                return;
            } else if s == 1
                && (self.screenshot.frames > 3000
                    || (self.ng.busy.is_none() && self.ng.queue.is_empty()))
            {
                fs::write(log, format!("Start fehlgeschlagen · {:?}", self.notice)).unwrap();
                std::process::exit(2)
            }
            self.screenshot.frames += 1;
            c.request_repaint_after(Duration::from_millis(100));
            return;
        }
        let img = c.input(|i| {
            i.events.iter().find_map(|e| {
                if let Event::Screenshot { image, .. } = e {
                    Some(image.clone())
                } else {
                    None
                }
            })
        });
        if let Some(img) = img {
            let tag = [
                "Einstieg",
                "Auftraege",
                "Suche",
                "Anschluss",
                "Wechsel",
                "Leer",
            ][s as usize];
            write(&img, root.join(format!("Alltag-{s}-{tag}.png")));
            self.screenshot = Capture {
                stage: s + 1,
                ..Default::default()
            };
            match s {
                0 => {
                    assert!(self.files.recovery.is_some());
                    self.request_recovery();
                    self.notice = None;
                }
                1 => {
                    assert_eq!(self.job_label(20), "Unterbrochen");
                    assert_eq!(self.job_label(24), "Pausiert");
                    assert_eq!(self.ng.drafts[&21].spec.projection, 65.);
                    assert!(
                        self.server.is_none() && self.ng.busy.is_none() && self.ng.queue.len() == 1
                    );
                    let mut msg = fs::read_to_string(&log).unwrap();
                    msg.push_str(&format!("Neuer Prozess · F-20 {} · F-21 {} mm · F-24 {} · keine automatische Ausführung\n",self.job_label(20),self.ng.drafts[&21].spec.projection,self.job_label(24)));
                    self.save_to(&root.join("Alltag-Modell.json"), "json")
                        .unwrap();
                    let (d, b) =
                        crate::detail::decode(&fs::read(root.join("Alltag-Modell.json")).unwrap())
                            .unwrap();
                    assert_eq!((&d, &b), (&self.doc, &self.book));
                    msg.push_str(
                        "Projekt getrennt von Detailentwürfen gespeichert und erneut gelesen.\n",
                    );
                    fs::write(log, msg).unwrap();
                    self.open_commands();
                }
                2 => {
                    self.entry.open = false;
                    self.ng.agenda = false;
                    self.review_join(r#"{"first":9,"second":8,"shape":"corner","keep_first":"a","keep_second":"a","face":"axis","run_mm":1000}"#).unwrap();
                }
                3 => {
                    self.join = Default::default();
                    self.request_empty();
                    assert!(self.close_confirm);
                }
                4 => {
                    self.discard_for_demo();
                }
                _ => {
                    self.allow_exit = true;
                    c.send_viewport_cmd(ViewportCommand::Close);
                    return;
                }
            }
        } else {
            self.screenshot.frames += 1;
            if self.screenshot.frames >= 17 && !self.screenshot.requested {
                self.screenshot.requested = true;
                c.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
            }
        }
        c.request_repaint_after(Duration::from_millis(60));
    }
    fn capture_architecture(&mut self, c: &Context) {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("Test");
        let s = self.screenshot.stage;
        if let Some(img) = c.input(|i| {
            i.events.iter().find_map(|e| {
                if let Event::Screenshot { image, .. } = e {
                    Some(image.clone())
                } else {
                    None
                }
            })
        }) {
            let tag = [
                "Grundriss",
                "Raumbuch",
                "Massbindung",
                "Typen",
                "Umbau",
                "Dach",
                "Referenzen",
                "Treppe",
                "Anschluesse",
                "Netz",
                "Planbuch",
                "Kosten",
                "Gelaende",
                "Freiform",
                "Trassen",
                "Buero",
                "Zonen",
                "Waerme",
                "Sonne",
                "Stroemung",
                "Sprache",
                "Folgen",
                "Hilfe",
                "Baustelle",
            ][s as usize];
            write(&img, root.join(format!("Architektur-{s}-{tag}.png")));
            self.screenshot = Capture {
                stage: s + 1,
                ..Default::default()
            };
            match s {
                0 => {
                    assert!(!self.book.rooms.is_empty());
                    self.save_to(&root.join("Architektur-Modell.json"), "json")
                        .unwrap();
                    let (d, b) = crate::detail::decode(
                        &std::fs::read(root.join("Architektur-Modell.json")).unwrap(),
                    )
                    .unwrap();
                    assert_eq!((&d, &b), (&self.doc, &self.book));
                    let files = crate::ausgabe::package(&d, &b).unwrap();
                    crate::ausgabe::save_folder(&root, "Architektur", files).unwrap();
                    self.open_rooms();
                }
                1 => {
                    self.rooms = Default::default();
                    self.sample_constraints();
                }
                2 => {
                    self.constraints = Default::default();
                    self.sample_types();
                }
                3 => {
                    self.types = Default::default();
                    self.sample_phases();
                    crate::ausgabe::save_folder(&root, "Umbau", self.phase_output()).unwrap();
                    self.save_to(&root.join("Architektur-Umbau.json"), "json")
                        .unwrap();
                }
                4 => {
                    self.phases = Default::default();
                    self.sample_workshop();
                    self.sample_volumes();
                    self.save_to(&root.join("Architektur-Dach.json"), "json")
                        .unwrap();
                    self.open_volumes();
                }
                5 => {
                    self.volumes = Default::default();
                    self.sample_references();
                }
                6 => {
                    self.references = Default::default();
                    self.sample_house();
                    self.sample_turns();
                }
                7 => {
                    self.volumes = Default::default();
                    self.sample_connections();
                }
                8 => {
                    self.sample_network();
                    crate::ausgabe::save_folder(&root, "Netzentwurf", self.sample_network_output())
                        .unwrap();
                }
                9 => {
                    self.network = Default::default();
                    self.sample_sheets();
                    for (lang, code) in crate::ausgabe::LANG.iter().enumerate() {
                        let mut b = self.book.clone();
                        b.meta.lang = lang;
                        let pdf = crate::planbuch::pdf(&self.doc, &b).unwrap();
                        std::fs::write(root.join(format!("Architektur-Planbuch-{code}.pdf")), pdf)
                            .unwrap();
                    }
                    self.save_to(&root.join("Architektur-Planbuch.json"), "json")
                        .unwrap();
                }
                10 => {
                    self.sheets = Default::default();
                    self.sample_costs();
                }
                11 => {
                    self.costs = Default::default();
                    self.replace(crate::kern::Doc::default(), "Hofwiese");
                    self.sample_site();
                    self.open_site();
                }
                12 => {
                    self.site = Default::default();
                    self.sample_freeform();
                }
                13 => {
                    self.site = Default::default();
                    self.sample_coordination();
                }
                14 => {
                    self.network = Default::default();
                    self.sample_office();
                }
                15 => {
                    self.office = Default::default();
                    self.sample_house();
                    self.sample_rooms();
                    self.sample_analysis();
                    self.open_analysis();
                }
                16..=18 => {
                    self.analysis.tab = (s - 15) as _;
                }
                19 => {
                    self.analysis = Default::default();
                    self.sample_voice();
                }
                20 => {
                    self.voice = Default::default();
                    self.sample_house();
                    self.sample_rooms();
                    self.sample_analysis();
                    let mut d = self.doc.clone();
                    let item = d.items.iter_mut().find(|i| i.id == 21).unwrap();
                    let dir = (item.a - item.b) * (0.20 / item.a.dist(item.b));
                    item.a = item.a + dir;
                    crate::kern::validate(&d).unwrap();
                    self.commit(d);
                    self.open_analysis();
                    self.analysis.tab = 4;
                }
                21 => {
                    self.analysis = Default::default();
                    self.sample_workshop();
                    self.help_open = true;
                }
                22 => {
                    self.help_open = false;
                    self.sample_field();
                }
                _ => {
                    self.allow_exit = true;
                    c.send_viewport_cmd(ViewportCommand::Close);
                    return;
                }
            }
        } else {
            self.screenshot.frames += 1;
            if self.screenshot.frames >= 17 && !self.screenshot.requested {
                self.screenshot.requested = true;
                c.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
            }
        }
        c.request_repaint_after(std::time::Duration::from_millis(55));
    }
    fn capture_connections(&mut self, c: &Context) {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("Test");
        let log = root.join("Architektur-KI.txt");
        let done = match self.screenshot.stage {
            0 => {
                self.open_campaign();
                self.campaign.chosen = [21].into_iter().collect();
                self.campaign.text="Ändere Überstand auf 60 mm, Neigung auf 6 Grad, Montagefuge auf 15 mm. Alle übrigen Werte beibehalten.".into();
                self.stage_group(true).unwrap();
                self.campaign.open = false;
                self.screenshot.stage = 1;
                None
            }
            1 => {
                self.screenshot.frames += 1;
                if let Some(d) = self.ng.drafts.get(&21).cloned() {
                    if !d.ai || d.suggested.is_none() || !d.error.is_empty() {
                        Some(Err(format!(
                            "Kein gültiger Modellvorschlag · {} · {}",
                            d.error, d.reason
                        )))
                    } else {
                        let change = (|| -> Result<String, String> {
                            let before = self.book.clone();
                            let report = format!(
                                "F-21 · {}\nModellvorschlag · {:?}\nGrund · {}\nPrüfung · {}\n",
                                d.request,
                                d.changes(),
                                d.reason,
                                d.check
                            );
                            let mut spec = d.spec.clone();
                            spec.projection = if spec.projection == 65. { 68. } else { 65. };
                            self.edit_spec(&d.base, spec);
                            self.take_group()?;
                            let n = self.book.history.last().ok_or("Keine Historie")?;
                            assert!(n.ai && n.edited && !n.origin.is_empty());
                            let report=format!("{report}Automatisierte Handkorrektur im Test · Überstand {} mm\n{}\n",n.after.projection,n.origin.join("\n"));
                            self.save_to(&root.join("Architektur-KI.json"), "json")?;
                            let (_, b) = crate::detail::decode(
                                &std::fs::read(root.join("Architektur-KI.json"))
                                    .map_err(|e| e.to_string())?,
                            )?;
                            assert_eq!(b, self.book);
                            self.history(false);
                            assert_eq!(before, self.book);
                            Ok(format!("{report}Neu geöffnet und Rücknahme geprüft. Die Übernahme wurde nur im synthetischen Test automatisch bestätigt.\n"))
                        })();
                        Some(change)
                    }
                } else if self.screenshot.frames > 2500
                    || (self.ng.busy.is_none() && self.ng.queue.is_empty())
                {
                    Some(Err(format!(
                        "Auftrag nicht abgeschlossen. {:?}",
                        self.notice
                    )))
                } else {
                    None
                }
            }
            _ => return,
        };
        if let Some(r) = done {
            let fail = r.is_err();
            std::fs::write(log, r.unwrap_or_else(|e| e)).unwrap();
            if fail {
                std::process::exit(2)
            }
            self.screenshot.stage = 2;
            self.allow_exit = true;
            c.send_viewport_cmd(ViewportCommand::Close);
        } else {
            c.request_repaint_after(std::time::Duration::from_millis(150));
        }
    }
    // Test des echten Windows-Fensters. Gezählt werden im UI übernommene
    // Texturen. Das ist keine Messung der Bildwiederholrate des Monitors.
    fn capture_orbit(&mut self, c: &Context) {
        let out = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("Test/Campus/Drehen");
        let s = self.screenshot.stage;
        self.screenshot.frames += 1;
        if self.screenshot.frames > 3000 || self.view.renderer.failed() {
            let _ = std::fs::write(out.join("Fehler.txt"), "Zeitüberschreitung oder 3D-Fehler");
            std::process::exit(2)
        }
        if let Some(img) = c.input(|i| {
            i.events.iter().find_map(|e| {
                if let Event::Screenshot { image, .. } = e {
                    Some(image.clone())
                } else {
                    None
                }
            })
        }) {
            let name = ["Gesamt", "Orbit", "Detail", "Ohne-Dach"][s as usize];
            write(&img, out.join(format!("Fenster-{name}.png")));
            self.screenshot = Capture {
                stage: s + 1,
                ..Default::default()
            };
            match s {
                0 => {
                    self.screenshot.orbit = Some((
                        std::time::Instant::now(),
                        self.view.renderer.previews,
                        Vec::new(),
                    ));
                    self.view.yaw += 0.01;
                }
                1 => {
                    self.view.zoom = 3.;
                    self.view.pan = [0.1, -0.47];
                    self.view.pitch = 0.4;
                }
                2 => {
                    self.bau.cap = false;
                    self.bau.gap = 2.8;
                    self.view.pitch = 0.63;
                    self.view.zoom = 5.;
                    self.view.pan = [0.3, -1.05];
                }
                _ => {
                    self.allow_exit = true;
                    c.send_viewport_cmd(ViewportCommand::Close);
                    return;
                }
            }
        } else if !self.screenshot.requested {
            let ready = if s == 1 {
                let (start, prev, updates) = self.screenshot.orbit.as_mut().unwrap();
                let secs = start.elapsed().as_secs_f64();
                if self.view.renderer.previews > *prev {
                    updates.push(secs);
                    *prev = self.view.renderer.previews;
                }
                self.view.yaw = -0.65 + 0.235 * secs as f32;
                if secs >= 5. {
                    let result = serde_json::json!({"version":env!("CARGO_PKG_VERSION"),"modell":"XXL","objekte":107904,"dauer_s":secs,"ui_aufrufe":self.screenshot.frames,"vorschauen":updates.len(),"bilder_pro_s":updates.len() as f64/secs,"anzeige_s":updates});
                    std::fs::write(
                        out.join("Fenster.json"),
                        serde_json::to_string_pretty(&result).unwrap(),
                    )
                    .unwrap();
                    assert!(updates.len() > 1);
                    true
                } else {
                    false
                }
            } else {
                self.screenshot.frames >= 3 && self.view.renderer.settled()
            };
            if ready {
                self.screenshot.requested = true;
                c.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
            }
        }
        if self.screenshot.stage == 1 {
            c.request_repaint()
        } else {
            c.request_repaint_after(std::time::Duration::from_millis(32))
        }
    }
    fn capture_campus(&mut self, c: &Context) {
        let s = self.screenshot.stage;
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("Test/Campus");
        if let Some(img) = c.input(|i| {
            i.events.iter().find_map(|e| {
                if let Event::Screenshot { image, .. } = e {
                    Some(image.clone())
                } else {
                    None
                }
            })
        }) {
            let tag = ["Start", "Uebersicht", "Ausschnitt", "Raumbuch"][s as usize];
            std::fs::create_dir_all(&root).unwrap();
            write(&img, root.join(format!("{tag}.png")));
            self.screenshot = Capture {
                stage: s + 1,
                ..Default::default()
            };
            match s {
                0 => {
                    self.request_campus();
                    assert_eq!(self.doc.items.len(), 6768);
                }
                1 => {
                    self.center = crate::kern::Pt::new(12., 7.25);
                    self.fit = false;
                    self.scale = 34.;
                    self.select(Some(18));
                    self.focus_selection = false;
                    self.prompt = "Verschiebe nur dieses Fenster um 10 cm nach rechts.".into();
                }
                2 => self.open_rooms(),
                _ => {
                    self.allow_exit = true;
                    c.send_viewport_cmd(ViewportCommand::Close);
                    return;
                }
            }
        } else {
            self.screenshot.frames += 1;
            if self.screenshot.frames >= 8 && !self.screenshot.requested {
                self.screenshot.requested = true;
                c.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
            }
        }
        c.request_repaint_after(std::time::Duration::from_millis(55));
    }
    pub fn capture(&mut self, c: &Context) {
        if std::env::args().any(|a| a == "--drehbilder") {
            self.capture_orbit(c);
            return;
        }
        if std::env::args().any(|a| a == "--campus-bilder") {
            self.capture_campus(c);
            return;
        }
        if std::env::args().any(|a| a == "--anschluss-ki") {
            self.capture_connections(c);
            return;
        }
        if std::env::args().any(|a| a == "--architektur") {
            self.capture_architecture(c);
            return;
        }
        if std::env::args().any(|a| matches!(a.as_str(), "--alltag" | "--alltag-stopp")) {
            self.capture_daily(c, std::env::args().any(|a| a == "--alltag-stopp"));
            return;
        }
        if std::env::args().any(|a| crate::design_capture_arg(&a)) {
            self.capture_design(c);
            return;
        }
        if std::env::args().any(|a| a == "--werkstatt-ki") {
            self.capture_workshop(c);
            return;
        }
        if std::env::args().any(|a| a == "--europa-ki") {
            self.capture_output(c);
            return;
        }
        if std::env::args().any(|a| matches!(a.as_str(), "--treppe" | "--treppe-ki")) {
            self.capture_stair(c, std::env::args().any(|a| a == "--treppe-ki"));
            return;
        }
        if std::env::args().any(|a| matches!(a.as_str(), "--haus" | "--haus-ki")) {
            self.capture_house(c, std::env::args().any(|a| a == "--haus-ki"));
            return;
        }
        if std::env::args().any(|a| matches!(a.as_str(), "--schnitt" | "--schnitt-ki")) {
            self.capture_section(c, std::env::args().any(|a| a == "--schnitt-ki"));
            return;
        }
        if std::env::args().any(|a| a == "--studio" || a == "--parallel") {
            self.capture_studio(c);
            return;
        }
        if !std::env::args().any(|a| a == "--bilder" || a == "--ablauf") {
            return;
        }
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("Test");
        let ai = std::env::args().any(|a| a == "--ablauf");
        let step = self.screenshot.stage;
        let got = c.input(|i| {
            i.events.iter().find_map(|e| {
                if let Event::Screenshot { image, .. } = e {
                    Some(image.clone())
                } else {
                    None
                }
            })
        });
        if let Some(image) = got {
            let filename = [
                "01 Grundriss",
                "02 Modell",
                "03 Zeichnen",
                "04 KI-Pruefung",
                "05 Uebernommen",
            ][step as usize];
            write(&image, root.join(format!("{filename}.png")));
            self.screenshot = Capture {
                stage: step + 1,
                ..Default::default()
            };
            match step {
                0 => {
                    self.ng.open = false;
                    self.perspective = true
                }
                1 => {
                    self.perspective = false;
                    self.replace(Default::default(), "Unbenannt");
                    self.tool(crate::app::Tool::Box);
                    self.place(crate::kern::Pt::new(1., 1.));
                    self.place(crate::kern::Pt::new(9., 6.));
                    self.tool(crate::app::Tool::Draw(crate::kern::Kind::Wall));
                    self.place(crate::kern::Pt::new(6., 1.));
                    self.place(crate::kern::Pt::new(6., 6.));
                    self.stop();
                    self.fit = true
                }
                2 if ai => {
                    self.replace(crate::beispiel::haus(), "Haus am Hof");
                    self.tool(crate::app::Tool::Select);
                    self.select(Some(1));
                    self.prompt="Setze in die gewählte Wand mittig ein 2 Meter breites Fenster. Brüstung 0,90 m, Höhe 1,50 m. Sonst nichts ändern.".into();
                    self.start_ai(c);
                }
                3 => {
                    let untouched = self.doc == crate::beispiel::haus() && self.proposal.is_some();
                    self.resolve(true);
                    let doc = &self.doc;
                    let pass = untouched
                        && doc.items.len() == crate::beispiel::haus().items.len() + 1
                        && doc.items.starts_with(&crate::beispiel::haus().items)
                        && doc.items.iter().any(|i| {
                            i.kind == crate::kern::Kind::Window
                                && i.host == 1
                                && (i.a.x - 3.).abs() < 1e-5
                                && (i.b.x - 5.).abs() < 1e-5
                                && (i.height - 1.5).abs() < 1e-5
                                && (i.sill - 0.9).abs() < 1e-5
                        });
                    let _ = std::fs::write(
                        root.join("Lauf.txt"),
                        format!(
                            "Fensterprüfung {}\n{}",
                            if pass { "OK" } else { "FEHLER" },
                            serde_json::to_string_pretty(doc).unwrap()
                        ),
                    );
                }
                _ => {
                    self.allow_exit = true;
                    c.send_viewport_cmd(ViewportCommand::Close);
                    return;
                }
            }
            c.request_repaint();
            return;
        }
        if step == 3 && ai && self.job.is_some() {
            return;
        }
        if !ai && step > 2 || step > 4 {
            return;
        }
        self.screenshot.frames += 1;
        if self.screenshot.frames >= 5 && !self.screenshot.requested {
            self.screenshot.requested = true;
            c.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
        }
        c.request_repaint_after(std::time::Duration::from_millis(70))
    }
}
