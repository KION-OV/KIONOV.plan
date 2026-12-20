//! Schnelle numerische Gegenprobe mit den lokal erzeugten Eingangsmedien.
//! Die Rohbilder werden im Prüflauf über stdin übergeben.
use aufmasskern::bildfolge::{compare, Frame, Gray};
use std::io::Read;
fn main() {
    let mut last = None;
    let mut pairs = Vec::new();
    let mut frames = Vec::new();
    let mut input = std::io::stdin().lock();
    for i in 0..7 {
        let mut v = vec![0; 800 * 540];
        input.read_exact(&mut v).unwrap();
        let gray = Gray::new(800, 540, v).unwrap();
        let f = Frame::analyze(&gray, || Ok(())).unwrap();
        eprintln!(
            "{} · {} Ecken · Fokus {:.2} · Abdeckung {:.0} % · {:?}",
            i,
            f.quality.features,
            f.quality.focus,
            f.quality.coverage * 100.,
            f.quality.issue()
        );
        frames.push(f.quality);
        if i == 6 {
            assert!(f.quality.issue().is_some());
            break;
        }
        if let Some(a) = last.as_ref() {
            let p = compare(a, &f, || Ok(())).unwrap();
            eprintln!(
                "{} → {} · {} von {} · {:.2} px · Ebene {} · {:?}",
                i - 1,
                i,
                p.inliers.len(),
                p.candidates,
                p.motion,
                p.planar,
                p.issue()
            );
            assert!(p.inliers.len() >= 25);
            pairs.push(p);
        }
        last = Some(f)
    }
    println!("{}", serde_json::json!({"frames":frames,"pairs":pairs}));
}
