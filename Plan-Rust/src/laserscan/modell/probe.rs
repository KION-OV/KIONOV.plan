//! Vom unveränderten PLY über die normale Vorschau in ein wieder geöffnetes,
//! manuell geändertes und erneut an der Aufnahme geprüftes Wohnhaus.
use super::*;
use eframe::egui::Context;
use std::fs;
pub(super) fn study(scene: &Scene, tol: f64, pr: &Progress) -> Result<Study> {
    let s = scene.base.as_ref().ok_or("Kein Basisscan.")?;
    let mut pts = vec![];
    let info = wolke::read(
        s.original.input.reader()?,
        s.scan.info.format,
        s.scan.info.unit,
        |_, _| pr.check(),
        |p| {
            pts.push(p);
            Ok(())
        },
    )?;
    if info != s.scan.info {
        return Err("Widersprüchliche Punktfolge.".into());
    }
    let source = Source::from_scan(&s.scan.hash, &info);
    Study::make(source, pts, info.points, false, tol, None, pr)
}
pub(super) fn proposal(p: &Plan, s: &Scene, st: &Study) -> Result<Edit> {
    let rec = s.record()?;
    let (a, b) = Bundle::new(st, &BTreeSet::new(), &rec)?;
    let mut e = Edit::from(p, rec, a, b)?;
    if e.recipe.rooms.len() != 2
        || e.recipe.rooms[0].walls.len() != 8
        || e.recipe.rooms[1].walls.len() != 4
    {
        return Err("Kontur der Wohnung fehlt.".into());
    }
    e.recipe.transform.angle = 13.0;
    for (no, room) in e.recipe.rooms.iter_mut().enumerate() {
        room.name = if no == 0 {
            "Atelier".into()
        } else {
            "Flur".into()
        };
        for (k, w) in room.walls.iter_mut().enumerate() {
            w.thick = if k % 2 == 0 { 0.20 } else { 0.31 };
            for c in &mut w.cuts {
                c.label = if c.sill < 0.01 {
                    Class::Door
                } else if c.sill < 0.5 {
                    Class::Blocked
                } else {
                    Class::Window
                };
                if c.width > 1.8 {
                    c.width = 2.10;
                    c.sill = 0.85;
                    c.height = 1.25;
                }
            }
        }
    }
    Ok(e)
}
fn save(p: &mut Plan, path: &Path, k: u64) -> Result<()> {
    p.save_to(path, "kplan")?;
    let (d, b, r) = crate::modellkern::load(path)?;
    if r.number as u64 != k || p.doc != d || p.book != b {
        return Err(format!("Abweichung nach erneutem Öffnen von Stand {k}."));
    }
    Ok(())
}
fn check(
    p: &Plan,
    r: &Receipt,
    path: &Path,
    pr: &Progress,
    dir: &Path,
    name: &str,
) -> Result<Comparison> {
    let data = r.snapshot.basis.reopen(path, &p.book.media, pr)?;
    let q = Comparison::calculate(r, p, &data, true)?;
    crate::ausgabe::save_folder(dir, name, q.files(r)?)?;
    Ok(q)
}
fn insert(p: &mut Plan, path: &Path, s: &Scene, st: &Study, pr: &Progress) -> Result<(u32, u32)> {
    let e = proposal(p, s, st)?;
    let view = e.make(p)?;
    if view.receipt.snapshot.items.len() != 15
        || view.receipt.snapshot.plates.len() != 4
        || view.blocked != 1
        || view.held != 0
    {
        return Err(format!("Falsche Übernahme · {}.", view.counts()));
    }
    let ids = &view.receipt.snapshot.items;
    let a = ids
        .iter()
        .find(|v| v.item.kind == Kind::Window && v.item.a.dist(v.item.b) > 2.)
        .ok_or("Atelierfenster fehlt.")?;
    let keys = (a.item.id, a.item.host);
    let assets = e.materialize(path, &s.originals(), pr)?;
    e.apply(p, view, assets)?;
    if e.make(p).is_ok() {
        return Err("Veraltete Bearbeitung blieb aktiv.".into());
    }
    Ok(keys)
}
/// KI-09: Projekt mit der echten Übernahme der künstlichen Wohnung. Liefert
/// zusätzlich das Atelierfenster und seine Wand.
#[cfg(test)]
pub(crate) fn uebernommen(path: &Path) -> Result<(Plan, u32, u32)> {
    let pr = Progress::default();
    let s = befund::apartment(&pr)?;
    let st = study(&s, 0.008, &pr)?;
    let mut p = Plan::new(&Context::default());
    let (d, b) = crate::wohnhaus::project()?;
    p.show_residence(d, b);
    p.save_to(path, "kplan")?;
    let (fenster, wand) = insert(&mut p, path, &s, &st, &pr)?;
    Ok((p, fenster, wand))
}
/// KI-09: Den künstlichen Technikraum aus AUF-15 als Scan ins gespeicherte
/// Projekt aufnehmen. Liefert die Prüfsumme des Scans.
#[cfg(test)]
pub(crate) fn technikraum(p: &mut Plan, path: &Path, bezug: Frame) -> Result<String> {
    let pr = Progress::default();
    let mut scene = befund::tragwerk(&pr)?;
    scene.frame = bezug;
    let bereit = lokal::prepare(path, &p.book.media, &scene.originals(), "Technik", &pr)?;
    let record = scene.record()?;
    let scan = record.reference.hash.clone();
    p.commit_scans(&Register::default(), record, bereit)?;
    Ok(scan)
}
fn trial(dir: &Path) -> Result<()> {
    let pr = Progress::default();
    let s = befund::apartment(&pr)?;
    let st = study(&s, 0.008, &pr)?;
    let (_, bytes) = s
        .base
        .as_ref()
        .unwrap()
        .original
        .input
        .clone()
        .bytes(&pr, 4000000)?;
    fs::write(dir.join("Wohnung.ply"), &bytes).map_err(|e| e.to_string())?;
    let mut p = Plan::new(&Context::default());
    let (d, b) = crate::wohnhaus::project()?;
    p.show_residence(d, b);
    let path = dir.join("Bestand.kplan");
    save(&mut p, &path, 1)?;
    let old = (p.doc.clone(), p.book.clone());
    let (id, host) = insert(&mut p, &path, &s, &st, &pr)?;
    let all = (p.doc.clone(), p.book.clone());
    if !p.book.stock.contains(&p.book, id) {
        return Err("Kennung des Fensters fehlt.".into());
    }
    p.history(false);
    if p.doc != old.0 || p.book != old.1 {
        return Err("Rücknahme des Raums unvollständig.".into());
    }
    p.history(true);
    if p.doc != all.0 || p.book != all.1 {
        return Err("Wiederholung des Raums unvollständig.".into());
    }
    save(&mut p, &path, 2)?;
    let (d, b, _) = crate::modellkern::load(&path)?;
    if !b.stock.contains(&b, id) {
        return Err("Der Scanbezug hat die Identität verloren.".into());
    }
    let r = b.stock.entries().next().unwrap();
    let a = check(&p, &r, &path, &pr, dir, "Eingepasst")?;
    if a.lines.iter().any(|q| q.modified) || !a.frame_current || a.plates.iter().any(|q| q.modified)
    {
        return Err("Übernahme stimmt nicht mit der Vorschau überein.".into());
    }
    let q = proposal(&p, &s, &st)?;
    if q.make(&p).is_ok() {
        return Err("Doppelte Übernahme wurde zugelassen.".into());
    }
    let original = find(&d, id).ok_or("Fenster fehlt.")?.clone();
    let mut wide = original.clone();
    wide.b = wide.b + (wide.b - wide.a) * (0.160 / wide.a.dist(wide.b));
    if !p.execute(&[kern::Op::Set { item: wide }]) {
        return Err("Die Breite ließ sich nicht manuell ändern.".into());
    }
    save(&mut p, &path, 3)?;
    let wider = check(&p, &r, &path, &pr, dir, "Breiter")?;
    let pos = |x: &Comparison| x.lines.iter().position(|v| v.item == id).unwrap();
    let line = &wider.lines[pos(&wider)];
    if !line.modified
        || line.blocking == 0
        || (line.delta_mm.unwrap()[1] - a.lines[pos(&a)].delta_mm.unwrap()[1] - 160.).abs()
            > 0.00001
    {
        return Err("Die geänderte Öffnung wurde nicht an den Punkten erkannt.".into());
    }
    let mut wall = find(&p.doc, host).ok_or("Bezugswand fehlt.")?.clone();
    wall.thick += 0.060;
    if !p.execute(&[kern::Op::Set { item: wall }]) {
        return Err("Die Wanddicke ließ sich nicht ändern.".into());
    }
    save(&mut p, &path, 4)?;
    let thicker = check(&p, &r, &path, &pr, dir, "Dicker")?;
    let err = thicker
        .lines
        .iter()
        .find(|q| q.item == host)
        .and_then(|v| v.p95_mm)
        .unwrap_or_default();
    if !(29.0..=32.0).contains(&err) {
        return Err(format!(
            "Wandversatz {err:.3} mm außerhalb des Prüfbereichs."
        ));
    }
    p.history(false);
    p.history(false);
    save(&mut p, &path, 5)?;
    let replay = check(&p, &r, &path, &pr, dir, "Ruecknahme")?;
    if checksum(&a)? != checksum(&replay)? || p.doc != all.0 || p.book != all.1 {
        return Err("Messvergleich nach Rücknahme verändert.".into());
    }
    // Defekte Kopie im Speicher, das Original bleibt unangetastet.
    let mut bad = bytes;
    let at = bad.len() - 27;
    bad[at] ^= 1;
    let corrupt = Input::example("Wohnung.ply", bad).inspect(&pr, 4_000_000)?;
    if r.snapshot.basis.read(&corrupt, &pr).is_ok() {
        return Err("Geänderte Aufnahme akzeptiert.".into());
    }
    let mut altered = st.clone();
    if let Some(q) = altered
        .sample
        .iter_mut()
        .find(|q| q.row == r.snapshot.basis.rooms[0].walls[0].top.row)
    {
        q.xyz[2] += 0.003;
    }
    let changed = Bundle::new(&altered, &BTreeSet::new(), &s.record()?);
    if changed
        .as_ref()
        .is_ok_and(|(bad, _)| bad.read(&s.base.as_ref().unwrap().original, &pr).is_ok())
    {
        return Err("Nicht übereinstimmende Kacheldaten übernommen.".into());
    }
    let out = serde_json::json!({"gegenproben":["Geänderte Aufnahme","Geänderte Kachel","Doppelte Übernahme","Veraltete Vorschau","Rücknahme und Wiederholung"],"id":id,"host":host,"punkte":st.sample.len(),"flaechen":st.found.len(),"rezept":r.sum});
    fs::write(
        dir.join("Ablauf.json"),
        serde_json::to_vec_pretty(&out).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}
pub(crate) fn run() -> Result<()> {
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("Test/AUF-14");
    let ver = env!("CARGO_PKG_VERSION");
    let dir = (1..1000)
        .map(|k| base.join(format!("{ver}-{k:02}")))
        .find(|d| !d.exists())
        .ok_or("Kein freier Prüfordner.")?;
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    trial(&dir)?;
    fs::write(
        base.join("Letzter-Test.txt"),
        dir.file_name().unwrap().to_string_lossy().as_bytes(),
    )
    .map_err(|e| e.to_string())
}
