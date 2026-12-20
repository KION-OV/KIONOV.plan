//! Reproduzierbare isolierte Messung der CPU-Zeichenzeit. Ohne GUI und Texturtransfer.
use super::*;
use serde_json::{json, Value};
use std::time::Instant;

fn elapsed(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1000.
}
fn summary(mut times: Vec<f64>) -> Value {
    times.sort_by(f64::total_cmp);
    let mid = times.len() / 2;
    json!({"median_ms":(times[mid]+times[mid-1])*0.5,"p95_ms":times[(times.len()*95).div_ceil(100)-1],"ms":times})
}
pub(crate) fn run(
    out: &std::path::Path,
    name: &str,
    d: &Doc,
    b: &crate::detail::Book,
    total: usize,
) -> Result<(), String> {
    let baseline: Vec<Value> = serde_json::from_slice(
        &std::fs::read(out.join("referenz.json")).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    let old = baseline
        .iter()
        .find(|row| row["modell"] == name)
        .ok_or("Referenz fehlt")?;
    let start = Instant::now();
    let scene = prepare(d, b, None, 0., true);
    let build = elapsed(start);
    let start = Instant::now();
    let preview = navigation::Preview::new(&scene);
    let prep = elapsed(start);
    let mut quick = vec![];
    for (w, h) in [(720, 450), (960, 600)] {
        let mut times = vec![];
        for i in 0..=60 {
            let t = Instant::now();
            let img = preview.render(-0.65 + i as f32 * 0.027, 0.69, w, h, 1., [0.; 2]);
            let ms = elapsed(t);
            std::hint::black_box(&img);
            if i > 0 {
                times.push(ms)
            } else if w == 960 {
                crate::kontrolle::write(&img, out.join(format!("{name}-bewegung.png")))
            }
        }
        quick.push(json!({"px":[w,h],"zeit":summary(times)}));
    }
    let mut samples = vec![];
    let mut hashes = vec![];
    let mut previous = vec![];
    let mut delta = vec![];
    for i in 0..=10 {
        let t = Instant::now();
        let img = detail_image(
            &scene,
            -0.65 + i as f32 * 0.055,
            0.69,
            960,
            600,
            1.,
            [0.; 2],
        );
        let ms = elapsed(t);
        let mut hasher = crc32fast::Hasher::new();
        for px in &img.pixels {
            hasher.update(&px.to_array())
        }
        hashes.push(format!("{:08X}", hasher.finalize()));
        let legacy = render_layers::<false>(
            &scene,
            -0.65 + i as f32 * 0.055,
            0.69,
            960,
            600,
            1.,
            [0.; 2],
        );
        let mut h = crc32fast::Hasher::new();
        for px in &legacy.pixels {
            h.update(&px.to_array())
        }
        previous.push(format!("{:08X}", h.finalize()));
        delta.push(
            img.pixels
                .iter()
                .zip(&legacy.pixels)
                .filter(|(a, b)| a != b)
                .count(),
        );
        if i > 0 {
            samples.push(ms)
        } else {
            crate::kontrolle::write(&img, out.join(format!("{name}-detail.png")))
        }
    }
    let ok = old["crc32"] == json!(previous);
    let result = json!({"version":env!("CARGO_PKG_VERSION"),"modell":name,"gesamt":total,"aufbau_ms":build,"vorschau_aufbau_ms":prep,"bewegung":quick,"detail":summary(samples),"crc32":hashes,"crc32_mit_alten_symbolen":previous,"vergleich_ohne_dachkorrektur":ok,"korrigierte_pixel":delta});
    std::fs::write(
        out.join(format!("{name}.json")),
        serde_json::to_string_pretty(&result).unwrap(),
    )
    .map_err(|e| e.to_string())?;
    if !ok {
        return Err(format!("Detailvergleich {name} fehlgeschlagen"));
    }
    Ok(())
}
