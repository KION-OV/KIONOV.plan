//! Synthetische Rundgangprobe und gesonderte Lesetests an den bereits
//! erzeugten lokalen Testaufnahmen. Nur die Dummydaten im Testordner lesen.
use super::*;
use crate::aufnahme::depot::io;
use eframe::egui::Context;
use std::fs;

fn save(dir: &Path, files: crate::ausgabe::Files) -> Result<()> {
    fs::create_dir(dir).map_err(io)?;
    for (name, data) in files {
        fs::write(dir.join(name), data).map_err(io)?;
    }
    Ok(())
}
fn select(points: &BTreeMap<u32, Xyz>) -> Result<[u32; 6]> {
    if points.len() < 6 {
        return Err("Zu wenige Punkte.".into());
    }
    let mut ids = vec![*points.keys().next().unwrap()];
    while ids.len() < 6 {
        let min = |p: Xyz| {
            ids.iter()
                .map(|k| distance(points[k], p))
                .fold(f64::INFINITY, f64::min)
        };
        let next = points
            .iter()
            .max_by(|a, b| min(*a.1).total_cmp(&min(*b.1)))
            .unwrap()
            .0;
        ids.push(*next)
    }
    ids.try_into().map_err(|_| "Keine sechs Punkte.".into())
}
fn fixture(sensor: &InputSet, values: &BTreeMap<u32, Xyz>) -> Result<Atlas> {
    let mut a = Atlas::project();
    let node = a.add(
        "Gebundene Probe".into(),
        sensor.binding.clone(),
        sensor.relative,
    )?;
    // Eine bekannte starre Testlage anlegen. Diese Prüfung prüft die Zeilen-,
    // Medien- und Koordinatenzuordnung. Kein Genauigkeitsnachweis für das Aufmaß.
    let pose = kernel::beispiel::locations()[3];
    for (i, n) in select(values)?.into_iter().enumerate() {
        let p = Tie {
            code: format!("P{}", i + 1),
            role: if i < 4 { Role::Anchor } else { Role::Check },
            point: Some(n),
            at: values[&n],
        };
        let v = Tie {
            at: pose.map(p.at),
            point: None,
            ..p.clone()
        };
        a.put(node, None, p)?;
        a.put(0, None, v)?;
    }
    Ok(a)
}
fn exercise(file: &Path, dir: &Path, is_scan: bool, pr: &Progress) -> Result<()> {
    let (_, b, _) = crate::modellkern::load(file)?;
    let choices = choices(&b)?;
    let src = choices.first().ok_or("Keine Punktquelle vorhanden.")?;
    let map = match &src.points {
        Points::Photo(m) if !is_scan => (**m).clone(),
        Points::Scan(v) if is_scan => {
            crate::laserscan::anschluss::points_for_join(file, &b.media, v, &BTreeSet::new(), pr)?
                .1
                .into_iter()
                .map(|p| (p.row as u32, p.xyz))
                .collect()
        }
        _ => return Err("Falscher Belegtyp.".into()),
    };
    let a = fixture(src, &map)?;
    if !a.solve(&choices)?.complete() || a.solve(&[])?.open != vec![1] {
        return Err("Belegbindung fehlt.".into());
    }
    let files = a.files(&b, Some(file), pr)?;
    if !files.iter().any(|(n, _)| n == "Arbeitsstand.ply") {
        return Err("Gemeinsame Punktwolke fehlt.".into());
    }
    save(dir, files)?;
    let mut forged = a;
    forged.nodes[1].ties[0].at[2] += 0.003;
    if forged.check_inputs(&b, Some(file), pr).is_ok() {
        return Err("Erfundene Quellzeile akzeptiert.".into());
    }
    Ok(())
}
pub(crate) fn run() -> Result<()> {
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("Test/AUF-10");
    let version = env!("CARGO_PKG_VERSION");
    let dir = (0..1000)
        .map(|k| {
            if k == 0 {
                base.join(format!("Rundgang-{version}"))
            } else {
                base.join(format!("Rundgang-{version}-{k:02}"))
            }
        })
        .find(|d| !d.exists())
        .ok_or("Kein freier Prüfordner.")?;
    fs::create_dir(&dir).map_err(io)?;
    let pr = Progress::default();
    let mut p = Plan::new(&Context::default());
    let (d, b) = crate::wohnhaus::project()?;
    p.show_residence(d, b);
    let path = dir.join("Rundgang.kplan");
    p.save_to(&path, "kplan")?;
    let before = p.book.clone();
    let a = Atlas::example();
    let n = a.solve(&[])?;
    if !n.complete() || n.controls != 6 || n.within != 6 {
        return Err("Rundgang misslungen.".into());
    }
    let manual = liste::manual(&a).ok_or("Punktliste fehlt.")?;
    if liste::parse(&manual)? != a {
        return Err("Punktliste weicht ab.".into());
    }
    save(&dir.join("Vollstaendig"), a.files(&before, None, &pr)?)?;
    p.commit_atlas(&before, &a)?;
    let second = p.book.clone();
    p.history(false);
    if p.book != before {
        return Err("Rücknahme unvollständig.".into());
    }
    p.history(true);
    if p.book != second {
        return Err("Wiederholung unvollständig.".into());
    }
    p.save_to(&path, "kplan")?;
    let mut wrong = a.clone();
    wrong.nodes[2].ties[4].at[2] += 0.2;
    let q = wrong.solve(&[])?;
    if q.locations != n.locations || q.complete() || q.within != 5 {
        return Err("Kontrolle beeinflusst die Lösung.".into());
    }
    save(&dir.join("Warnung"), wrong.files(&second, None, &pr)?)?;
    let mut gap = a.clone();
    gap.nodes[2]
        .ties
        .retain(|p| p.code != "T03" && p.code != "T04");
    let g = gap.solve(&[])?;
    if g.open != vec![2, 3] || g.map(3, [0.; 3]).is_some() {
        return Err("Keller trotz Lücke platziert.".into());
    }
    save(&dir.join("Luecke"), gap.files(&second, None, &pr)?)?;
    if p.commit_atlas(&before, &gap).is_ok() {
        return Err("Alter Planstand akzeptiert.".into());
    }
    p.commit_atlas(&second, &gap)?;
    p.save_to(&path, "kplan")?;
    let (_, open, _) = crate::modellkern::load(&path)?;
    if open.bridges != gap || open.bridges.solve(&[])?.open != vec![2, 3] {
        return Err("Lücke nicht gespeichert.".into());
    }
    p.history(false);
    p.save_to(&path, "kplan")?;
    let (doc, book, rev) = crate::modellkern::load(&path)?;
    if rev.number != 4
        || doc != p.doc
        || book != second
        || book.bridges.solve(&[])?.locations != n.locations
    {
        return Err("Gespeicherte Aufnahme weicht ab.".into());
    }
    exercise(
        &base.join("0.9.7/Tiefen.kplan"),
        &dir.join("Bild"),
        false,
        &pr,
    )?;
    exercise(
        &base.parent().unwrap().join("AUF-09/0.9.7-01/Aufmass.kplan"),
        &dir.join("Scan"),
        true,
        &pr,
    )?;
    fs::write(
        base.join("Letzter-Rundgang.txt"),
        dir.file_name().unwrap().to_string_lossy().as_bytes(),
    )
    .map_err(io)
}
