//! Synthetischer Laubengang. Vergleich von CPU, Cycles und Open Image Denoise
//! ohne fremde Modelle oder Bedarf an einem zweiten CAD-Programm.
use bildkern::{
    cycles,
    licht::{Site, Trim},
    *,
};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
fn block(m: &mut Model, a: V, b: V, k: Role, id: u32) -> R<()> {
    let l = [a, V(b.0, a.1, a.2), V(b.0, b.1, a.2), V(a.0, b.1, a.2)];
    let h = l.map(|p| V(p.0, p.1, b.2));
    m.quad(h, k, id)?;
    m.quad([l[3], l[2], l[1], l[0]], k, id)?;
    for i in 0..4 {
        let j = (i + 1) % 4;
        m.quad([l[i], l[j], h[j], h[i]], k, id)?
    }
    Ok(())
}
pub fn scene() -> R<Model> {
    let mut m = Model::default();
    for (j, a, b) in [(1, 0., 0.9), (2, 3.8, 4.4), (3, 7.3, 8.2)] {
        block(&mut m, V(a, 0., 0.), V(b, 0.36, 3.2), Role::Wall, j)?;
    }
    block(&mut m, V(0., 0.36, 0.), V(0.36, 4., 3.2), Role::Wall, 4)?;
    block(&mut m, V(7.84, 0.36, 0.), V(8.20, 4., 3.2), Role::Wall, 5)?;
    block(&mut m, V(0.36, 3.64, 0.), V(7.84, 4., 3.2), Role::Wall, 6)?;
    block(&mut m, V(0., 0., 3.2), V(8.2, 4., 3.9), Role::Wall, 7)?;
    block(&mut m, V(0., 0., 3.9), V(8.2, 4., 4.), Role::Roof, 8)?;
    for (i, x) in [0.9, 4.4].into_iter().enumerate() {
        let id = i as u32 + 10;
        block(&mut m, V(x, 0., 2.8), V(x + 2.9, 0.36, 3.2), Role::Wall, id)?;
        m.quad(
            [
                V(x, 0.19, 0.),
                V(x + 2.9, 0.19, 0.),
                V(x + 2.9, 0.19, 2.8),
                V(x, 0.19, 2.8),
            ],
            Role::Glass,
            id + 3,
        )?;
        for v in [0., 1.41, 2.82] {
            block(
                &mut m,
                V(x + v, 0.13, 0.),
                V(x + v + 0.08, 0.24, 2.8),
                Role::Frame,
                id + 3,
            )?
        }
        for z in [0., 2.72] {
            block(
                &mut m,
                V(x, 0.135, z),
                V(x + 2.9, 0.23, z + 0.08),
                Role::Frame,
                id + 3,
            )?
        }
    }
    block(
        &mut m,
        V(-0.02, -1.3, -0.23),
        V(8.22, 4., 0.),
        Role::Slab,
        30,
    )?;
    block(
        &mut m,
        V(-0.02, -1.3, 2.93),
        V(8.22, -0.001, 3.05),
        Role::Metal,
        31,
    )?;
    for k in 0..15 {
        let x = 6.7 + 0.1 * k as f32;
        block(
            &mut m,
            V(x, -1.18, 0.),
            V(x + 0.052, -1.03, 2.93),
            Role::Timber,
            40 + k,
        )?
    }
    Ok(m)
}
fn run() -> R<()> {
    let parent = std::env::args_os()
        .nth(1)
        .ok_or("Bitte einen leeren Zielordner angeben.")?;
    let dir = Path::new(&parent);
    std::fs::create_dir(dir).map_err(|e| e.to_string())?;
    let m = scene()?;
    let mut r = Recipe::default();
    r.camera.yaw = 26.;
    r.paint.trim = Trim::Dark;
    let stop = AtomicBool::new(false);
    let progress = AtomicU32::new(0);
    let quality = Quality::Still;
    let tree = Tree::build(&m, &stop)?;
    for i in 0..5 {
        match i {
            0 | 1 | 2 => {}
            3 => {
                r.camera.lens = Lens::Aerial;
                r.mood(Light::Sunset);
                r.paint.site = Site::Gravel;
                r.camera.pitch = 26.;
                r.camera.yaw = -8.;
                r.ratio = [4, 5];
            }
            _ => {
                r.camera.lens = Lens::Parallel;
                r.camera.pitch = 19.;
                r.camera.yaw = -32.;
                r.camera.zoom_at(1.17, 0.31, 0.22);
                r.paint.site = Site::Studio;
                r.ratio = [5, 3];
            }
        }
        let size = if i < 3 { 480 } else { 344 };
        let s = Shot::new(&m, r, size, quality)?;
        let instant = std::time::Instant::now();
        let image = match i {
            0 => Image::from_raster(
                &m,
                &s,
                Route::Cpu,
                quality,
                s.render(&tree, 3, &stop, &progress)?,
            )?,
            _ => cycles::render(
                dir,
                &m,
                &s,
                quality,
                cycles::Options {
                    samples: 4,
                    clean: i != 1,
                    threads: 3,
                },
                &stop,
                &progress,
            )?,
        };
        let saved = image.save(dir, &stop)?;
        println!(
            "{} {:?} nach {:.2}s · {:?}",
            saved.display(),
            image.card.engine,
            instant.elapsed().as_secs_f32(),
            image.card.cycles
        )
    }
    let s = Shot::new(&m, r, 640, quality)?;
    let blend = cycles::studio(dir, &m, &s, cycles::Options::default(), &stop, &progress)?;
    println!("Blender-Szene {}", blend.display());
    std::thread::scope(|scope| {
        scope.spawn(|| {
            std::thread::sleep(std::time::Duration::from_millis(650));
            stop.store(true, Ordering::Relaxed);
        });
        let err = cycles::render(
            dir,
            &m,
            &s,
            quality,
            cycles::Options {
                samples: 128,
                ..Default::default()
            },
            &stop,
            &progress,
        )
        .err()
        .ok_or("Abbruch war wirkungslos.")?;
        if !err.contains("abgebrochen") {
            return Err(err);
        }
        println!("Abbruch während des laufenden Auftrags erkannt.");
        Ok(())
    })
}
fn main() {
    if let Err(e) = run() {
        eprintln!("{e}");
        std::process::exit(1)
    }
}
