//! Öffnet ein leeres Blatt oder eine lokal abgelegte Zeichnung. Der
//! Bildleser läuft danach wie bei "Foto oder Zeichnung laden" im Fenster.
use super::{Mode, Plan, R};
use std::ffi::OsString;
use std::path::{Path, PathBuf};

pub(crate) struct Skizzenstart {
    einzelraum: bool,
    bild: R<Option<PathBuf>>,
}

/// Dieselben Eingabeformate beim Ablegen im Fenster und beim Direktstart.
pub(super) fn bildtyp(pfad: &Path) -> R<()> {
    if pfad
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| matches!(e.to_ascii_lowercase().as_str(), "png" | "jpg" | "jpeg"))
    {
        Ok(())
    } else {
        Err("Für die Handskizze eine PNG- oder JPEG-Datei ablegen.".into())
    }
}

fn vorlage(pfad: PathBuf) -> R<Option<PathBuf>> {
    bildtyp(&pfad)?;
    #[cfg(windows)]
    {
        use std::path::{Component, Prefix};
        if let Some(Component::Prefix(p)) = pfad.components().next() {
            if !matches!(p.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_)) {
                return Err("Bitte für den Direktstart ein Bild auf diesem Gerät wählen.".into());
            }
        }
    }
    Ok(Some(pfad))
}

impl Skizzenstart {
    pub(crate) fn aus(args: impl IntoIterator<Item = OsString>) -> Option<Self> {
        let mut skizze = false;
        let mut einzelraum = false;
        let mut bild = Ok(None);
        for arg in args {
            match arg.to_str() {
                Some("--handskizze") => skizze = true,
                Some("--einzelraum") => einzelraum = true,
                Some("--cpu" | "--geteilt") => {}
                // Andere Aufrufe, etwa die Fensterprobe, unverändert behandeln.
                Some(sonst) if sonst.starts_with("--") => return None,
                _ => {
                    bild = match bild {
                        Ok(None) => vorlage(arg.into()),
                        _ => Err("Eine Zeichnung auf einmal ablegen.".into()),
                    }
                }
            }
        }
        skizze.then_some(Self { einzelraum, bild })
    }

    pub(crate) fn oeffnen(self, p: &mut Plan) {
        p.request_sketch();
        if !p.concept.open || p.concept.mode != Mode::Sketch {
            return;
        }
        p.concept.pad.state.0.room = self.einzelraum;
        match self.bild {
            Ok(pfad) => p.concept.pad.startbild = pfad,
            Err(e) => p.concept.error = e,
        }
    }
}

#[test]
fn startbild_nur_einmal_und_nur_in_der_skizze() {
    use super::{egui, Doc};
    use std::time::{Duration, Instant, SystemTime};
    let aufruf = |werte: &[&str]| Skizzenstart::aus(werte.iter().copied().map(OsString::from));
    assert!(aufruf(&["Projekt.kplan"]).is_none());
    assert!(aufruf(&["--einzelraum", "Foto.jpg"]).is_none());
    assert!(aufruf(&["--handskizze", "Blatt.pdf"])
        .unwrap()
        .bild
        .is_err());
    assert!(aufruf(&["--handskizze", "1.png", "2.png"])
        .unwrap()
        .bild
        .is_err());
    #[cfg(windows)]
    assert!(aufruf(&["--handskizze", r"\\Server\Freigabe\Blatt.jpg"])
        .unwrap()
        .bild
        .is_err());
    let leer = aufruf(&["--cpu", "--handskizze"]).unwrap();
    assert!(!leer.einzelraum && leer.bild.unwrap().is_none());

    let nummer = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let pfad =
        std::env::temp_dir().join(format!("Skizze Küche {} {nummer}.PNG", std::process::id()));
    let striche = image::GrayImage::from_fn(600, 500, |x, y| {
        let rahmen = (22..=578).contains(&x) && (22..=478).contains(&y);
        let frei = (38..=562).contains(&x) && (38..=462).contains(&y);
        image::Luma([if rahmen && !frei { 0 } else { 255 }])
    });
    let mut datei = std::fs::File::create_new(&pfad).unwrap();
    striche
        .write_to(&mut datei, image::ImageFormat::Png)
        .unwrap();
    drop(datei);
    for raum in [true, false] {
        let ctx = egui::Context::default();
        let mut p = Box::new(Plan::new(&ctx));
        p.replace(Doc::default(), "Leer");
        p.open_entry();
        let mut args = vec![OsString::from("--handskizze")];
        if raum {
            args.push("--einzelraum".into())
        }
        args.push(pfad.as_os_str().to_owned());
        Skizzenstart::aus(args).unwrap().oeffnen(&mut p);
        assert!(p.concept.open && p.concept.mode == Mode::Sketch);
        let mut pad = std::mem::take(&mut p.concept.pad);
        assert_eq!(pad.startbild.as_ref(), Some(&pfad));
        let ende = Instant::now() + Duration::from_secs(30);
        let mut plot = None;
        let mut schritt = || {
            let _ = ctx.run(Default::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    assert!(!pad.controls(ui, &mut p, &mut plot).expect("Bild öffnen"));
                });
            });
            assert!(pad.startbild.is_none());
            pad.arbeit.is_some()
        };
        while schritt() {
            assert!(Instant::now() < ende, "Bildarbeit nicht beendet");
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(!schritt(), "Bild erneut eingelesen");
        assert_eq!(pad.state.0.room, raum);
        assert_eq!(pad.state.0.lines.ring.len(), 4);
        assert!(pad.state.1.is_some() && p.doc.items.is_empty() && p.book.skizzen.is_empty());
    }
    std::fs::remove_file(pfad).unwrap();
}
