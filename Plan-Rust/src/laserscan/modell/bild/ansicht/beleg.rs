//! Der Scanvergleich kann die damalige Entscheidung auch nach dem
//! Wiederöffnen gegen eine separat ausgewählte lokale Aufnahme prüfen.
use super::*;
#[derive(Default)]
pub(in crate::laserscan::modell) struct ProofView {
    request: Option<(ImageProof, Job)>,
    image: Option<(ImageProof, TextureHandle)>,
    error: Option<(ImageProof, String)>,
}
impl ProofView {
    fn open(&mut self, ctx: &Context, proof: ImageProof) {
        self.image = None;
        self.error = None;
        let (tx, rx) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        let c = ctx.clone();
        let verify = proof.clone();
        std::thread::spawn(move || {
            let answer = (|| {
                let o = if verify.sample {
                    probe::sample()?
                } else {
                    let path = rfd::FileDialog::new()
                        .set_title("Original zum Bildbeleg prüfen")
                        .add_filter("Foto", &["jpg", "jpeg", "png", "heic"])
                        .pick_file()
                        .ok_or("Kein Original gewählt.")?;
                    Original::read(&path, &flag)?
                };
                if flag.load(Ordering::Acquire) {
                    return Err("Prüfung beendet.".into());
                }
                let clip = verify.verified_crop(&o)?;
                Ok(Asset::Crop(clip))
            })();
            let _ = tx.send(answer);
            c.request_repaint()
        });
        self.request = Some((
            proof,
            Job {
                rx,
                stop,
                name: "Original prüfen",
                started: Instant::now(),
            },
        ))
    }
    pub(in crate::laserscan::modell) fn poll(&mut self, ctx: &Context) {
        let Some((_, task)) = self.request.as_ref() else {
            return;
        };
        let r = match task.rx.try_recv() {
            Ok(v) => v,
            Err(mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(Duration::from_millis(220));
                return;
            }
            Err(_) => Err("Bildprüfung unterbrochen.".into()),
        };
        let (source, _) = self.request.take().unwrap();
        match r {
            Ok(Asset::Crop(c)) => {
                let im = ColorImage::from_rgb(
                    [c.data.width() as usize, c.data.height() as usize],
                    c.data.as_raw(),
                );
                self.image = Some((
                    source,
                    ctx.load_texture("Geprüftes Foto", im, TextureOptions::LINEAR),
                ))
            }
            Err(msg) => self.error = Some((source, msg)),
            _ => self.error = Some((source, "Kein Ausschnitt vorhanden.".into())),
        }
    }
    pub(in crate::laserscan::modell) fn show(&mut self, ui: &mut Ui, a: &Decision) {
        let bound = &a.proof;
        ui.label(txt(a.crop()).size(12.5).color(SUB))
            .on_hover_text(format!(
                "Original   {}\nAusschnitt   {}\nRGB-Werte   {}",
                bound.source, bound.clip, bound.rgb
            ));
        if self.request.as_ref().is_some_and(|(k, _)| k == bound) {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Original prüfen …");
                if ui.button("Stoppen").clicked() {
                    self.request = None
                }
            });
        } else if let Some((_, texture)) = self.image.as_ref().filter(|(k, _)| k == bound) {
            let ratio = ((ui.available_width() - 5.) / texture.size_vec2().x)
                .min(255. / texture.size_vec2().y)
                .min(1.);
            ui.image((texture.id(), texture.size_vec2() * ratio.max(0.01)));
            ui.label(bold("Original und Ausschnitt stimmen überein.", 13.).color(TEAL));
            ui.label(
                txt("Die Bildprüfung bestätigt die Quelle. Lage und Klasse separat prüfen.")
                    .size(12.5)
                    .color(SUB),
            );
            if ui.button("Ausschnitt schließen").clicked() {
                self.image = None
            }
        } else {
            if let Some((_, err)) = self.error.as_ref().filter(|(k, _)| k == bound) {
                ui.label(txt(err).size(12.5).color(RED));
            }
            let label = if bound.sample {
                "Beispielbild prüfen"
            } else {
                "Originalfoto prüfen …"
            };
            if ui
                .add_enabled(self.request.is_none(), Button::new(label))
                .clicked()
            {
                self.open(ui.ctx(), bound.clone())
            }
        }
    }
}
