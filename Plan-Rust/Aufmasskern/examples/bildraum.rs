//! Kurze, unabhängige Ausführung mit bereits exportierten Punktpaaren.
//! Die Kamera ist die des synthetischen Testfelds. Keine Sollpositionen.
use aufmasskern::{bildfolge, raumlage as solve, Result};
use solve::*;
use std::path::Path;
fn run() -> Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let dir = root.join("Test/AUF-06/0.9.7");
    for name in ["fotos", "mp4", "mov"] {
        let src =
            std::fs::read(dir.join(name).join("Bildfolge.json")).map_err(|e| e.to_string())?;
        let data: serde_json::Value = serde_json::from_slice(&src).map_err(|e| e.to_string())?;
        let mut pairs = vec![];
        for item in data["links"].as_array().unwrap() {
            let frame = |k: &str| Frame {
                number: item[k].as_u64().unwrap() as u32 + 1,
                focal: [700.; 2],
            };
            let left = frame("left");
            let right = frame("right");
            let pair: bildfolge::Pair = serde_json::from_value(item["pair"].clone()).unwrap();
            let obs = |p: Ray, feature: u32| Observation {
                feature,
                ray: [(p[0] - 400.) / 700., (p[1] - 270.) / 700.],
                pixel: p,
            };
            let ties = pair
                .inliers
                .iter()
                .enumerate()
                .map(|(i, m)| Tie {
                    id: i as u32 + 1,
                    a: obs(m.a, m.ia),
                    b: obs(m.b, m.ib),
                })
                .collect();
            pairs.push(InputPair {
                ties,
                left,
                right,
                planar: pair.planar,
            })
        }
        let s0 = solve::solve(&pairs, || Ok(()))?;
        let (s, stat) = solve::adjust(&s0, &pairs, || Ok(()))?;
        stat.original(&s, &pairs)?;
        println!(
            "{} Schritte, davor {:.5} px, danach {:.5} px",
            stat.rms.len() - 1,
            s0.rms(),
            s.rms()
        );
        println!(
            "{} · {} Punkte · {} bestätigt · RMS {:.3} px",
            name,
            s.points.len(),
            s.confirmed(),
            s.rms()
        );
        println!("{:?}", s.poses.iter().map(|p| p.center).collect::<Vec<_>>());
        let target = root.join("target").join(format!("Ausgleich-{name}.json"));
        std::fs::write(target, serde_json::to_vec(&s).unwrap()).map_err(|e| e.to_string())?;
    }
    Ok(())
}
fn main() {
    if let Err(e) = run() {
        eprintln!("{e}");
        std::process::exit(1)
    }
}
