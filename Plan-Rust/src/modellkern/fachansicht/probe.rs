//! Native Sichtprüfung mit demselben Leser, Fenster und Renderweg wie im
//! interaktiven Betrieb. Die Projektdatei bleibt unverändert.
use super::{egui, Plan, Result};
use std::path::PathBuf;

pub(crate) fn groesse() -> Result<[f32; 2]> {
    let mut args = std::env::args_os();
    if !args.any(|a| a == "--size") {
        return Ok([1440., 900.]);
    }
    let fehler = "Bitte die Fenstergröße als Breite x Höhe angeben, z. B. 1280x720.";
    let wert = args.next().ok_or(fehler)?;
    let (w, h) = wert
        .to_str()
        .and_then(|v| v.split_once('x'))
        .ok_or(fehler)?;
    let w = w.parse::<u32>().map_err(|_| fehler)?;
    let h = h.parse::<u32>().map_err(|_| fehler)?;
    if !(720..=4096).contains(&w) || !(620..=4096).contains(&h) {
        return Err(fehler.into());
    }
    Ok([w as f32, h as f32])
}

pub(crate) struct Probe {
    plan: Box<Plan>,
    datei: PathBuf,
    frame: usize,
    angefordert: bool,
    fertig: bool,
}

impl Probe {
    pub(crate) fn starten(mut plan: Box<Plan>, projekt: PathBuf, datei: PathBuf) -> Result<Self> {
        if datei.exists()
            || !datei
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("png"))
        {
            return Err("Für die Sichtprüfung eine neue PNG-Datei angeben.".into());
        }
        plan.open_entry();
        plan.start_fachansicht = true;
        plan.request_path(projekt);
        Ok(Self {
            plan,
            datei,
            frame: 0,
            angefordert: false,
            fertig: false,
        })
    }

    fn speichern(
        &self,
        bild: &egui::ColorImage,
    ) -> std::result::Result<(), Box<dyn std::error::Error>> {
        let datei = std::fs::File::create_new(&self.datei)?;
        let mut png = png::Encoder::new(
            std::io::BufWriter::new(datei),
            bild.width() as u32,
            bild.height() as u32,
        );
        png.set_color(png::ColorType::Rgba);
        png.set_depth(png::BitDepth::Eight);
        png.set_compression(png::Compression::Fast);
        let mut ausgabe = png.write_header()?;
        let farben: Vec<u8> = bild.pixels.iter().flat_map(|x| x.to_array()).collect();
        ausgabe.write_image_data(&farben)?;
        ausgabe.finish()?;
        Ok(())
    }
}

impl eframe::App for Probe {
    fn update(&mut self, c: &egui::Context, _: &mut eframe::Frame) {
        // WGPU kann nach der ersten Aufnahme noch ein Fensterereignis liefern.
        // Ein zweiter Schreibversuch auf denselben Pfad muss ausgeschlossen sein.
        if self.fertig {
            c.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        self.plan.ui(c);
        self.frame += 1;
        if let Some(bild) = c.input(|i| {
            i.events.iter().find_map(|e| match e {
                egui::Event::Screenshot { image, .. } => Some(image.clone()),
                _ => None,
            })
        }) {
            if let Err(e) = self.speichern(&bild) {
                eprintln!("Sichtprüfung fehlgeschlagen · {e}");
                std::process::exit(2)
            }
            self.fertig = true;
            self.plan.fachansicht = None;
            c.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        if self.frame > 1200 {
            eprintln!("Das Fachmodell konnte für die Sichtprüfung nicht angezeigt werden.");
            std::process::exit(2)
        }
        if !self.angefordert
            && self.frame > 3
            && self
                .plan
                .fachansicht
                .as_ref()
                .and_then(|f| f.fenster.ansicht())
                .is_some()
        {
            self.angefordert = true;
            c.send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));
        }
        c.request_repaint_after(std::time::Duration::from_millis(32));
    }
}
