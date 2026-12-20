use super::*;
use crate::aufnahme::depot::{self, io};
use eframe::egui::Context;
use serde_json::json;
use std::fs;
use std::path::Path;

pub(crate) fn run() -> Result<()> {
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("Test/AUF-09");
    let version = env!("CARGO_PKG_VERSION");
    let dir = (0..1000)
        .map(|i| {
            if i == 0 {
                base.join(version)
            } else {
                base.join(format!("{version}-{i:02}"))
            }
        })
        .find(|p| !p.exists())
        .ok_or("Kein freier Prüfordner.")?;
    fs::create_dir(&dir).map_err(io)?;
    let original = dir.join("Originale");
    fs::create_dir(&original).map_err(io)?;
    let pr = Progress::default();
    let data = wolke::example::room(false);
    let mut list = vec![];
    let mut scan = None;
    for kind in [
        Format::Xyz,
        Format::Ply,
        Format::Las,
        Format::Laz,
        Format::E57,
    ] {
        let name = format!("Erdgeschoss.{}", kind.ext());
        let path = original.join(&name);
        wolke::example::file(&path, kind, &data)?;
        let s = Loaded::get(Input::file(path)?, Unit::Metre, &pr)?;
        if s.points.len() != data.len() {
            return Err(format!("Anzahl {name}."));
        }
        let e = s
            .points
            .iter()
            .zip(&data)
            .map(|(p, &n)| passung::distance(p.xyz, n))
            .fold(0., f64::max);
        if e > 1e-7 {
            return Err(format!("Abweichung {name} · {e}"));
        }
        list.push(json!({"datei":name,"beleg":s.scan,"abweichung_m":e}));
        if kind == Format::Laz {
            scan = Some(s)
        }
    }
    let b = original.join("Eingang.e57");
    wolke::example::file(&b, Format::E57, &wolke::example::room(true))?;
    let mut ties = passung::example();
    for m in ties.iter_mut().filter(|m| m.role == Role::Anchor) {
        m.target[0] += 0.003;
        m.target[2] -= 0.002
    }
    let mut s = Scene {
        base: scan,
        other: Some(Loaded::get(Input::file(b)?, Unit::Metre, &pr)?),
        ties,
        refine: true,
        frame: Frame::Local {
            at: [3., 6., -2.88],
            angle: 0.,
        },
        ..Default::default()
    };
    s.fit(&pr)?;
    let r = s.record()?;
    let fit = &r.pair.as_ref().unwrap().fit;
    if r.issue().is_some()
        || fit.sweeps.len() < 2
        || fit.checks().max_mm > 1.
        || fit.coverage() < 0.5
    {
        return Err(format!(
            "Einpassung nicht belastbar · {:?} · {} · {}",
            r.issue(),
            fit.checks().max_mm,
            fit.coverage()
        ));
    }
    let mut bad = s.clone();
    bad.ties[6].target[1] += 0.027;
    bad.fit(&pr)?;
    let off = bad.fit.as_ref().unwrap();
    if off.checks().outside != 1 || off.sweeps != fit.sweeps || off.issue().is_none() {
        return Err("Kontrolle hat die Einpassung beeinflusst.".into());
    }
    let mut p = Plan::new(&Context::default());
    let (d, b) = crate::wohnhaus::project()?;
    p.show_residence(d, b);
    let start = (p.doc.clone(), p.book.clone());
    let path = dir.join("Aufmass.kplan");
    p.save_to(&path, "kplan")?;
    let prepare = lokal::prepare(
        &path,
        &p.book.media,
        &s.originals(),
        "Erdgeschoss · Stationen A und B",
        &pr,
    )?;
    p.commit_scans(&Register::default(), r.clone(), prepare)?;
    let stand = (p.doc.clone(), p.book.clone());
    p.history(false);
    if p.doc != start.0 || p.book != start.1 {
        return Err("Rücknahme unvollständig.".into());
    }
    p.history(true);
    if p.doc != start.0 || p.book != stand.1 {
        return Err("Wiederholung unvollständig.".into());
    }
    p.save_to(&path, "kplan")?;
    let (d, b, rev) = crate::modellkern::load(&path)?;
    if d != p.doc || b != p.book || rev.number != 2 {
        return Err("Projektstand konnte nicht bestätigt werden.".into());
    }
    let mut reopened = Scene::reopen(
        &path,
        &b.media,
        b.scans.0.last().ok_or("Scanvergleich fehlt.")?,
        &pr,
    )?;
    reopened.fit(&pr)?;
    let audit = depot::audit(&path, &b.media, &pr)?;
    if !audit.clear() || reopened.record()? != r {
        return Err("Rohdaten oder Neuberechnung abweichend.".into());
    }
    for (name, data) in punktliste::documents(&r)? {
        fs::write(dir.join(name), data).map_err(io)?
    }
    fs::write(dir.join("Nachmessung.csv"), punktliste::residuals(off)).map_err(io)?;
    let output = json!({"formate":list,"kontrolle_mm":off.checks().max_mm,
        "pruefpunkte":wolke::example::TARGETS,"originale":r.sources().map(|f|&f.hash).collect::<Vec<_>>(),
        "abdeckung":fit.coverage(),"drehung_grad":fit.pose().yaw(),"start_mm":fit.sweeps[0].rms_mm,
        "ende_mm":fit.sweeps.last().unwrap().rms_mm,
        "naht_m":r.frame.plan(r.pose().map(wolke::example::local([1.2,0.,2.2]))),
        "revision":rev.number,"projekt_sha256":depot::digest(&fs::read(path).map_err(io)?),
        "stationen_sha256":depot::digest(&fs::read(dir.join("Stationen.json")).map_err(io)?)});
    fs::write(
        dir.join("Probe.json"),
        serde_json::to_vec_pretty(&output).map_err(|e| e.to_string())?,
    )
    .map_err(io)?;
    Ok(())
}
