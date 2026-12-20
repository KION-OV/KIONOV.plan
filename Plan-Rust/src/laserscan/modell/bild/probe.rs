//! Ein aus definierten Flächen aufgebauter Testkörper. Keine Projektaufnahme,
//! keine Netzverbindung. Der optionale Sprachtest spricht nur den lokalen Dienst an.
use super::super::probe::{proposal, study};
use super::*;
use eframe::egui::Context;
use image::{Rgb, RgbImage};
use std::fs;
use std::sync::atomic::AtomicBool;
use std::time::Instant;

pub(super) const AREA: Bounds = Bounds([142, 58, 620, 368]);
pub(super) fn raster(mark: u8) -> RgbImage {
    let mut image = RgbImage::new(900, 510);
    for (x, y, p) in image.enumerate_pixels_mut() {
        let stripe = ((x * 7 + y * 13) % 7) as u8;
        let mut v = if y >= 440 {
            [149, 139, 126]
        } else {
            [215 + stripe, 210 + stripe, 202 + stripe]
        };
        if (176..728).contains(&x) && (89..388).contains(&y) {
            v = [51, 64, 76];
            if (191..713).contains(&x) && (105..372).contains(&y) {
                v = if (445..460).contains(&x) {
                    [55, 67, 77]
                } else if y < 272 {
                    [160 + stripe, 204, 224]
                } else {
                    [83 + stripe, 134, 111]
                };
            }
        }
        if (157..748).contains(&x) && (388..400).contains(&y) {
            v = [245, 244, 238]
        }
        if x < 97 && y < 120 {
            v = [mark, 26, 34]
        }
        *p = Rgb(v)
    }
    image
}
pub(super) fn sample() -> Result<Original> {
    let mut src = Original::decode(pixel::encode(&raster(182))?, &AtomicBool::new(false))?;
    src.example = true;
    Ok(src)
}
pub(super) fn fake() -> Result<Reply> {
    Reply::parse(
        r#"{"klasse":"verdeckt","hinweis":"Die dunkle Fläche könnte eine Abdeckung vor der Wand sein.","pruefen":"Das Öffnungsmaß und die Brüstung vor Ort bestätigen."}"#,
    )
}
pub(in crate::laserscan::modell) fn location(e: &Edit) -> Result<[usize; 3]> {
    for (i, q) in e.recipe.rooms.iter().enumerate() {
        for (j, w) in q.walls.iter().enumerate() {
            for (k, c) in w.cuts.iter().enumerate() {
                if c.width > 1.8 && c.sill > 0.5 {
                    return Ok([i, j, k]);
                }
            }
        }
    }
    Err("Atelierfenster nicht gefunden.".into())
}
fn write(dir: &Path, name: &str, data: &[u8]) -> Result<()> {
    fs::write(dir.join(name), data).map_err(|e| e.to_string())
}
fn trial(dir: &Path, live: bool) -> Result<()> {
    let mut p = Plan::new(&Context::default());
    let (d, b) = crate::wohnhaus::project()?;
    p.show_residence(d, b);
    let pr = Progress::default();
    let scene = befund::apartment(&pr)?;
    let study = study(&scene, 0.008, &pr)?;
    let path = dir.join("Bildpruefung.kplan");
    p.save_to(&path, "kplan")?;
    let old = (p.doc.clone(), p.book.clone());
    let mut edit = proposal(&p, &scene, &study)?;
    let place = location(&edit)?;
    let [i, j, k] = place;
    let c = &mut edit.recipe.rooms[i].walls[j].cuts[k];
    c.label = Class::Open;
    let target = Target::new(place, c);
    let manual = {
        let mut draft = edit.recipe.clone();
        draft.rooms[i].walls[j].cuts[k].label = Class::Window;
        let prev = std::mem::replace(&mut edit.recipe, draft);
        let manual = edit.make(&p)?;
        edit.recipe = prev;
        manual.doc
    };
    let src = sample()?;
    let other_png = pixel::encode(&raster(16))?;
    let other = Original::decode(other_png.clone(), &AtomicBool::new(false))?;
    let clip = src.crop(AREA)?;
    clip.trace.verify(&src)?;
    if clip.trace.verify(&other).is_ok() || clip.png != other.crop(AREA)?.png {
        return Err("Trennung von Original und Ausschnitt fehlerhaft.".into());
    }
    write(dir, "Original.png", &pixel::encode(&src.rgb)?)?;
    write(dir, "Anderes-Umfeld.png", &other_png)?;
    write(dir, "Ausschnitt.png", &clip.png)?;
    let start = Instant::now();
    let (response, method) = if live {
        let (r, m, _) = lokal::run(None, &target, &clip.hints, &AtomicBool::new(false))?;
        (r, m)
    } else {
        (fake()?, Method::Example)
    };
    let duration = start.elapsed().as_millis();
    let proposal = Proposal {
        response,
        target: target.clone(),
        method,
        trace: clip.trace.clone(),
    };
    let c = target.current(&mut edit)?;
    let untouched = c.clone();
    c.start += 0.1;
    if proposal.apply(c, &clip, Class::Window).is_ok() {
        return Err("Geänderte Lage blieb unbemerkt.".into());
    }
    *c = untouched.clone();
    if proposal.apply(c, &other.crop(AREA)?, Class::Window).is_ok() || *c != untouched {
        return Err("Veraltete Bildquelle akzeptiert.".into());
    }
    proposal.apply(c, &clip, Class::Window)?;
    let decision = c.picture.clone().ok_or("Entscheidung fehlt.")?;
    let preview = edit.make(&p)?;
    if preview.doc != manual || p.doc != old.0 || p.book != old.1 {
        return Err("Manuelle Geometrie weicht ab.".into());
    }
    let item = preview
        .receipt
        .snapshot
        .items
        .iter()
        .find(|it| it.room == i && it.wall == j && it.cut == Some(k))
        .ok_or("Keine Öffnung.")?
        .item
        .clone();
    let stage = edit.materialize(&path, &scene.originals(), &pr)?;
    edit.apply(&mut p, preview, stage)?;
    p.save_to(&path, "kplan")?;
    let (d, b, rev) = crate::modellkern::load(&path)?;
    if d != p.doc || b != p.book || rev.number != 2 {
        return Err("Bildbeleg nach Wiederöffnung verändert.".into());
    }
    let proof = b.stock.entries().next().ok_or("Beleg fehlt.")?;
    let after = &proof.snapshot.recipe.rooms[i].walls[j].cuts[k];
    if after.picture.as_deref() != Some(decision.as_ref()) {
        return Err("Bildbezug nicht übernommen.".into());
    }
    p.history(false);
    if p.doc != old.0 || p.book != old.1 {
        return Err("Rücknahme unvollständig.".into());
    }
    p.history(true);
    if p.doc != d || p.book != b {
        return Err("Wiederholung unvollständig.".into());
    }
    let data = json!({"entscheidung":decision,"beleg":proof.sum,"kanten":Reply::local(&clip.hints,target.mm[2]),"zeit_ms":duration,
        "messwerte":target.coordinates(),"lokale_anfrage":lokal::message("kionov-local",&target,&clip.hints),
        "teil":item,"korrektur":decision.selected!=decision.answer.klasse.label(),"lokales_sprachmodell":live,
        "manuell_identisch":true,"ruecknahme":true,"wiederholung":true});
    write(
        dir,
        "Ergebnis.json",
        &serde_json::to_vec_pretty(&data).map_err(|e| e.to_string())?,
    )
}
pub(crate) fn run(live: bool) -> Result<()> {
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("Test/AUF-13");
    let v = env!("CARGO_PKG_VERSION");
    let name = if live { "Lokal" } else { "Bild" };
    let dir = (1..1000)
        .map(|k| base.join(format!("{v}-{name}-{k:02}")))
        .find(|d| !d.exists())
        .ok_or("Prüfordner vergeben.")?;
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    trial(&dir, live)?;
    write(
        &base,
        &format!("Letzter-{name}.txt"),
        dir.file_name().unwrap().to_string_lossy().as_bytes(),
    )
}
