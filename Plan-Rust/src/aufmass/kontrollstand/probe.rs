use super::*;
use eframe::egui::Context;
use std::{fs, path::Path};
pub(super) fn trial(p: &mut Plan) -> R<()> {
    let (d, b) = crate::wohnhaus::project()?;
    p.show_residence(d, b);
    p.perspective = false;
    p.select(Some(122));
    Ok(())
}
pub(super) fn sample(role: Role, outside: usize) -> Survey {
    let mut list = Vec::new();
    let limit = role.limit().expect("Test mit Zielwert");
    for i in 0..20 {
        let error = if i < outside {
            limit + 0.1
        } else if i == 19 {
            limit
        } else {
            0.25 * (i % 9) as f64
        };
        list.push(SurveyObservation {
            id: format!("CTRL-{i:02}"),
            role,
            source: Source::Synthetic,
            evidence: format!("Übung · B-{i:02}"),
            location: format!("Fassade · Feld {:02}", i + 1),
            frame: "Ansicht Ost".into(),
            segment: Segment::Points {
                a: [0., 0., i as f64 * 0.1],
                b: [3., 0., i as f64 * 0.1],
                metric: true,
            },
            measured_mm: 3000. - error,
            sigma_mm: 1.,
            verification: None,
            mobile: None,
            sight: None,
        });
    }
    Survey { observations: list }
}
pub(super) fn request(p: &Plan, role: Role) -> R<Request> {
    let set = Study::new(p, None)?;
    Request::new(
        &set,
        role,
        "Interne Übungsprüfung",
        "2026-12-13",
        "Nur synthetische Strecken. Maße im Original einzeln nachprüfen.",
        None,
    )
}
fn write(p: &Plan, role: Role, dir: &Path, name: &str) -> R<()> {
    let q = &Study::new(p, None)?.tests[index(role)];
    ausgabe::save_folder(dir, name, bericht::files(q)?)?;
    Ok(())
}
fn save(p: &mut Plan, file: &Path, no: u64) -> R<()> {
    p.save_to(file, "kplan")?;
    let (d, b, rev) = crate::modellkern::load(file)?;
    if d != p.doc || p.book != b || rev.number as u64 != no {
        return Err(format!("Prüfstand {no} verändert."));
    }
    Ok(())
}
fn test(dir: &Path) -> R<()> {
    let mut p = Plan::new(&Context::default());
    trial(&mut p)?;
    let file = dir.join("Kontrollen.kplan");
    save(&mut p, &file, 1)?;
    write(&p, Building, dir, "Gebaeude")?;
    write(&p, Fabrication, dir, "Tuer")?;
    if request(&p, Building).is_ok() || request(&p, Fabrication).is_ok() {
        return Err("Kontrolle fehlt.".into());
    }
    request(&p, Detail)?.run(&mut p)?;
    write(&p, Detail, dir, "Detail")?;
    save(&mut p, &file, 2)?;
    let mut b = p.book.clone();
    b.survey.observations[3].verification =
        Some("Musterbeleg. Separates Vor-Ort-Protokoll T-01 vom 13.12.2026.".into());
    p.try_commit_all(p.doc.clone(), b, false)?;
    request(&p, Fabrication)?.run(&mut p)?;
    write(&p, Fabrication, dir, "VorOrt")?;
    save(&mut p, &file, 3)?;
    if !p.execute(&[crate::kern::Op::Move {
        id: 127,
        dx: 0.,
        dy: 0.125,
    }]) {
        return Err("Testtür konnte nicht verschoben werden.".into());
    }
    let today = Study::new(&p, None)?;
    if !today.tests[1].approved() || today.tests[2].approved() || request(&p, Fabrication).is_ok() {
        return Err("Die neue Lage der Tür wurde nicht berücksichtigt.".into());
    }
    write(&p, Fabrication, dir, "Versetzt")?;
    save(&mut p, &file, 4)?;
    p.history(false);
    if !Study::new(&p, None)?.tests[2].approved() {
        return Err("Vor-Ort-Vermerk nach Rücknahme fehlt.".into());
    }
    write(&p, Fabrication, dir, "Ruecknahme")?;
    save(&mut p, &file, 5)?;
    for (role, label) in [(Building, "Haus"), (Detail, "Anschluss")] {
        for bad in [1, 2] {
            let mut b = p.book.clone();
            b.survey = sample(role, bad);
            p.try_commit_all(p.doc.clone(), b, false)?;
            if bad == 1 {
                request(&p, role)?.run(&mut p)?;
            } else if request(&p, role).is_ok() {
                return Err("Unter 95 Prozent freigegeben.".into());
            }
            write(&p, role, dir, &format!("{label}-{}", 20 - bad))?;
        }
    }
    Ok(())
}
pub(crate) fn run() -> R<()> {
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("Test/AUF-16");
    let ver = env!("CARGO_PKG_VERSION");
    let dir = (1..1000)
        .map(|k| base.join(format!("{ver}-{k:02}")))
        .find(|d| !d.exists())
        .ok_or("Kein freier Prüfordner.")?;
    fs::create_dir(&dir).map_err(|e| e.to_string())?;
    test(&dir)?;
    fs::write(
        base.join("Letzter-Test.txt"),
        dir.file_name().unwrap().to_string_lossy().as_bytes(),
    )
    .map_err(|e| e.to_string())
}
#[cfg(test)]
pub(crate) fn example_detail(p: &Plan) -> R<Request> {
    request(p, Detail)
}
