//! Zwei getrennte Projekte und ein lokaler, unveränderlicher Versionsverlauf.
use super::*;
use super::{
    bibliothek::Shelf,
    dialog::{Pad, Page},
};
use eframe::egui::Context;
use serde_json::{json, Value};
use std::{fs, sync::atomic::AtomicBool, time::Instant};
fn check(v: bool, msg: &str) -> R<()> {
    if v {
        Ok(())
    } else {
        Err(msg.into())
    }
}
pub(super) fn home(p: &mut Plan) -> R<()> {
    let (doc, mut b) = crate::baukoerper::giebelprobe::demo()?;
    b.meta.scale = 100;
    b.meta.format = 1;
    p.show_residence(doc, b);
    p.perspective = false;
    p.ng.open = false;
    p.ng.auto = false;
    p.select(Some(125));
    p.notice = None;
    Ok(())
}
fn select(p: &Plan) -> R<Pad> {
    let mut pad = Pad::new(p, "")?;
    pad.draft.selected.insert(124, Mode::Adopt);
    pad.draft.selected.insert(125, Mode::Keep);
    pad.shown = Some(125);
    Ok(pad)
}
pub(crate) fn screen(p: &mut Plan, k: usize) -> R<()> {
    if k == 160 {
        p.studio = Default::default();
    }
    home(p)?;
    let mut pad = select(p)?;
    if k >= 161 {
        pad.page = Page::Agent;
        pad.task = auftrag::EXAMPLE.into();
        if k != 165 {
            pad.receive(auftrag::Order::direct(&pad.task, pad.draft.config.clone())?)?;
            if k != 166 {
                pad.accept()?;
                pad.side = false;
            }
        }
    }
    match k {
        160 => (),
        161 => pad.draft.config.share = 587,
        162 => pad.shown = Some(124),
        163 => {
            pad.page = Page::Bounds;
            pad.side = true
        }
        164 => {
            pad.page = Page::List;
            pad.side = true;
            pad.search = "12".into()
        }
        165 | 166 => pad.side = true,
        167 | 168 => {
            pad.draft.config.post = 106;
            pad.draft.config.size[0] = 1680;
            pad.examine(p)?;
            pad.previous = k == 168;
            pad.side = k == 167
        }
        169 => {
            let first = pad.draft.release()?;
            pad.examine(p)?;
            pad.apply(p)?;
            pad = Pad::new(p, "")?;
            let mut c = first.entry.config.clone();
            c.post = 115;
            pad.versions = Some(vec![first.successor(c)?, first]);
            pad.page = Page::Library;
            pad.side = true
        }
        170 => {
            pad.draft.config.high[0] = 2620;
            pad.examine(p).expect_err("Ungültige Breite");
            pad.error = pad.draft.prepare(p).unwrap_err();
            pad.side = true
        }
        171 => {
            pad.draft.config.share = 590;
            pad.examine(p)?;
            pad.apply(p)?;
            p.families = Editor::default();
            p.select(None);
            p.view.overview();
            p.view.yaw = 0.56;
            p.view.pitch = 0.27;
            p.perspective = true;
            p.bau.gap = 0.;
            p.bau.cap = true;
            p.notice = None;
            return Ok(());
        }
        _ => return Err("Unbekannte Familienprobe.".into()),
    }
    p.families = Editor {
        open: true,
        voice: false,
        pad: Some(Box::new(pad)),
    };
    Ok(())
}
fn save(p: &mut Plan, path: &Path, revision: u64) -> R<()> {
    p.save_to(path, "kplan")?;
    let (d, b, r) = crate::modellkern::load(path)?;
    check(
        d == p.doc && b == p.book && r.number == revision,
        "Dateirevision weicht ab.",
    )
}
fn store(dir: &Path, file: &str, data: impl AsRef<[u8]>) -> R<()> {
    fs::write(dir.join(file), data).map_err(|e| e.to_string())
}
fn output(p: &Plan, dir: &Path, name: &str) -> R<()> {
    let (d, b) = (&p.doc, &p.book);
    store(dir, &format!("{name}.svg"), crate::export::svg_book(d, b))?;
    store(dir, &format!("{name}.dxf"), crate::export::dxf_book(d, b))?;
    store(
        dir,
        &format!("{name}.ifc"),
        crate::ifc::write(d, b, &b.meta)?,
    )?;
    store(
        dir,
        &format!("{name}.pdf"),
        crate::planblatt::pdf(d, b, &b.meta)?,
    )?;
    let t = crate::mengen::tables(d, b, &b.meta);
    store(
        dir,
        &format!("{name}-Fenster.csv"),
        crate::mengen::csv(&t[2], &b.meta),
    )?;
    store(
        dir,
        &format!("{name}-Mengen.csv"),
        crate::mengen::csv(&t[1], &b.meta),
    )?;
    let layers = crate::mengen::materialien(d, b, &b.meta);
    store(
        dir,
        &format!("{name}-Schichten.csv"),
        crate::mengen::csv(&layers.0, &b.meta),
    )?;
    store(dir, &format!("{name}.json"), crate::detail::encode(d, b))
}

fn scene(d: &Doc, b: &Book, dir: &Path, name: &str) -> R<Value> {
    use crate::raum::studio::{Scope, Source};
    use bildkern::{Quality, Recipe, Role, Shot, Tree, V};
    let stop = AtomicBool::new(false);
    let src = Source {
        doc: d.clone(),
        book: b.clone(),
    };
    let m = src.geometry(Scope::House, &stop)?;
    let mut panes = vec![];
    for id in [124, 125] {
        let mut glass = vec![];
        for f in m
            .faces
            .iter()
            .filter(|q| q.object == id && q.material == Role::Glass)
        {
            glass.push(f.p.map(V::xyz))
        }
        panes.push(json!({"id":id,"triangles":glass}));
    }
    let tree = Tree::build(&m, &stop)?;
    let mut recipe = Recipe::default();
    recipe.camera.yaw = 41.;
    recipe.camera.mm = 53.;
    let shot = Shot::new(&m, recipe, 960, Quality::Still)?;
    let img = shot
        .render(&tree, 3, &stop, &std::sync::atomic::AtomicU32::new(0))?
        .png()?;
    store(dir, &format!("{name}.png"), &img)?;
    Ok(
        json!({"hash":m.hash(),"dwg_origin":src.origin(),"facets":m.faces.len(),"windows":panes,"png":hash(&img)}),
    )
}
fn bytes(p: &Path) -> R<Vec<u8>> {
    fs::read(p).map_err(|e| e.to_string())
}
fn try_plan(dir: &Path, ai: bool) -> R<Value> {
    let shelf = Shelf {
        root: dir.join("Buero"),
    };
    let mut a = Plan::new(&Context::default());
    home(&mut a)?;
    let mut b = Plan::new(&Context::default());
    home(&mut b)?;
    check(
        a.book.meta.uid != b.book.meta.uid,
        "Die beiden Projekte brauchen unabhängige Kennungen.",
    )?;
    let path_a = dir.join("Haus-A.kplan");
    let path_b = dir.join("Haus-B.kplan");
    save(&mut a, &path_a, 1)?;
    save(&mut b, &path_b, 1)?;
    let initial = scene(&a.doc, &a.book, dir, "Ausgang")?;
    output(&a, dir, "Ausgang")?;
    let mut pad = select(&a)?;
    pad.shelf = Some(shelf.clone());
    let mut manual = pad.draft.clone();
    manual.config.frame = 75;
    manual.config.post = 100;
    manual.config.share = 550;
    manual.config.primary = profil::Leaf::Left;
    let before = (&a.doc.clone(), &a.book.clone());
    pad.page = Page::Agent;
    let now = Instant::now();
    if ai {
        pad.task = auftrag::LIVE.into();
        let (_srv, o) = auftrag::local(
            None,
            pad.task.clone(),
            pad.draft.config.clone(),
            &AtomicBool::new(false),
        )?;
        pad.receive(o)?
    } else {
        pad.task = auftrag::EXAMPLE.into();
        pad.receive(auftrag::Order::direct(&pad.task, pad.draft.config.clone())?)?
    }
    let seconds = now.elapsed().as_secs_f64();
    let offer = pad.offer.clone().ok_or("Vorschlag fehlt.")?;
    pad.previous = true;
    check(pad.accept().is_err(), "Freigabe aus der Vorheransicht.")?;
    pad.previous = false;
    pad.accept()?;
    let hand = manual.prepare(&a)?;
    let proposed = pad.draft.prepare(&a)?;
    check(
        proposed.release == hand.release && proposed.rows == hand.rows,
        "Manuelle und vorgeschlagene Teilung weichen ab.",
    )?;
    // Korrigierter Stulp. Vor der Bestätigung hat sich noch keine Datei geändert.
    pad.draft.config.post = 106;
    pad.request_save()?;
    pad.approve()?;
    let first = pad.draft.release()?;
    let file1 = shelf.review(&first)?.path;
    check(before == (&a.doc, &a.book), "Die Ablage änderte den Plan.")?;
    pad.examine(&a)?;
    let revised = pad.receipt.clone().ok_or("Vorschau fehlt.")?;
    check(
        revised.removed.is_empty(),
        "Erhaltene Fenster fälschlich als gelöst gemeldet.",
    )?;
    let mut invalid = pad.draft.clone();
    invalid.config.high[0] = 2650;
    let range = invalid
        .prepare(&a)
        .expect_err("Eigene Breite überschreitet die Grenze.");
    let mut after = pad.draft.clone();
    after.config.post = 112;
    let conflict = revised
        .apply(&mut a, &after)
        .expect_err("Geänderte Teilung übernommen.");
    pad.apply(&mut a)?;
    save(&mut a, &path_a, 2)?;
    output(&a, dir, "Haus-A")?;
    let image_a = scene(&a.doc, &a.book, dir, "Haus-A")?;
    let digest = hash(&bytes(&path_a)?);
    let repeated = revised
        .apply(&mut a, &pad.draft)
        .expect_err("Freigabe zweimal angewendet.");
    check(
        first == shelf.import_copy(&file1)?,
        "Bürovorlage nicht wiederverwendbar.",
    )?;
    let mut pad = select(&b)?;
    pad.shelf = Some(shelf.clone());
    pad.draft = Draft::use_release(&b, &first, Some(125))?;
    pad.draft.selected.insert(124, Mode::Adopt);
    pad.examine(&b)?;
    pad.apply(&mut b)?;
    save(&mut b, &path_b, 2)?;
    let image_b1 = scene(&b.doc, &b.book, dir, "Haus-B1")?;
    check(
        image_a == image_b1,
        "Die Darstellung der gleichen Bürovorlage stimmt nicht.",
    )?;
    let old = (b.doc.clone(), b.book.clone());
    let mut pad = select(&b)?;
    pad.shelf = Some(shelf.clone());
    pad.draft = Draft::reopen(&b, Some(125))?;
    pad.draft.config.post = 118;
    pad.draft.config.frame = 72;
    pad.draft.config.share = 575;
    pad.draft.config.primary = profil::Leaf::Right;
    pad.draft.config.size[0] = 1680;
    let second = pad.draft.release()?;
    let promise = shelf.review(&first.successor(Config {
        post: 104,
        ..first.entry.config.clone()
    })?)?;
    pad.request_save()?;
    pad.approve()?;
    let collision = shelf
        .publish(&promise)
        .expect_err("Zweiter Stand derselben Versionsnummer.");
    let rollback = shelf
        .import_copy(&file1)
        .expect_err("Rückstufung aus der Datei.");
    let file2 = shelf.review(&second)?.path;
    check(
        shelf.latest(second.series())? == Some(second.clone()),
        "Falscher Stand in der Bibliothek.",
    )?;
    let still = (b.doc.clone(), b.book.clone());
    check(still == old, "Projekt ohne Zustimmung geändert.")?;
    pad.examine(&b)?;
    let next = pad.receipt.clone().ok_or("Zweite Prüfung fehlt.")?;
    pad.apply(&mut b)?;
    save(&mut b, &path_b, 3)?;
    output(&b, dir, "Haus-B2")?;
    let image_b2 = scene(&b.doc, &b.book, dir, "Haus-B2")?;
    check(image_b2 != image_b1, "Aktualisierung nicht sichtbar.")?;
    let new = (b.doc.clone(), b.book.clone());
    let size = |n| find(&b.doc, n).map(mm).unwrap();
    check(
        (size(124)[0] - 1680.).abs() < 1e-5 && (size(125)[0] - 2800.).abs() < 1e-5,
        "Größenbindung falsch.",
    )?;
    b.history(false);
    check(
        old == (b.doc.clone(), b.book.clone()),
        "Rücknahme im Projekt B scheitert.",
    )?;
    save(&mut b, &path_b, 4)?;
    b.history(true);
    check(
        new == (b.doc.clone(), b.book.clone()),
        "Wiederholung im Projekt B scheitert.",
    )?;
    save(&mut b, &path_b, 5)?;
    let pristine = bytes(&file2)?;
    let inspect = |mode: &str| -> R<Value> {
        let (doc, book, rev) = crate::modellkern::load(&path_a)?;
        let img = scene(&doc, &book, dir, mode)?;
        check(
            rev.number == 2 && a.doc == doc && a.book == book && img == image_a,
            "Freigegebenes Haus A verändert.",
        )?;
        check(
            hash(&bytes(&path_a)?) == digest,
            "Die Projektdatei A wurde geschrieben.",
        )?;
        Ok(img)
    };
    let latest = inspect("A-neu")?;
    let parking = dir.join("Getrennt.kfenster");
    let parking1 = dir.join("Getrennt-V1.kfenster");
    fs::rename(&file1, &parking1).map_err(|e| e.to_string())?;
    fs::rename(&file2, &parking).map_err(|e| e.to_string())?;
    let detached = shelf.all(None)?;
    let disconnected = inspect("A-ohne");
    fs::rename(&parking, &file2).map_err(|e| e.to_string())?;
    fs::rename(&parking1, &file1).map_err(|e| e.to_string())?;
    check(detached.is_empty(), "Ablage nicht getrennt.")?;
    let disconnected = disconnected?;
    let mut bad = second.clone();
    bad.entry.config.post += 1;
    let bad_data = serde_json::to_vec_pretty(&bad).map_err(|e| e.to_string())?;
    let damaged_dir = dir.join("Beschaedigte-Kopie");
    fs::create_dir(&damaged_dir).map_err(|e| e.to_string())?;
    let copy = damaged_dir.join(file2.file_name().unwrap());
    fs::write(&copy, bad_data).map_err(|e| e.to_string())?;
    let corrupt = shelf
        .import_copy(&copy)
        .expect_err("Manipulierte Maße übersehen.");
    let damaged_shelf = Shelf { root: damaged_dir };
    let _ = damaged_shelf
        .latest(first.series())
        .expect_err("Beschädigter Ordner nicht erkannt.");
    let damaged = inspect("A-beschaedigt")?;
    check(
        pristine == bytes(&file2)?,
        "Zweiter Bibliotheksstand überschrieben.",
    )?;
    Ok(
        json!({"version":env!("CARGO_PKG_VERSION"),"seconds":seconds,"order":offer,
        "a":revised,"a_hash":digest,"b":next,"proposed":proposed,"hand":hand,
        "images":[initial,image_a,image_b1,image_b2,latest,disconnected,damaged],
        "blocked":[range,conflict,repeated,collision,rollback,corrupt]}),
    )
}
pub(crate) fn run() -> R<()> {
    let ai = std::env::args_os().any(|a| a == "--familie-ki-test");
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("Test/CAD-11");
    let version = env!("CARGO_PKG_VERSION");
    let label = if ai { "Lokal" } else { "Familie" };
    let dir = (1..1000)
        .map(|k| root.join(format!("{version}-{label}-{k:02}")))
        .find(|d| !d.exists())
        .ok_or("Kein Messordner.")?;
    fs::create_dir(&dir).map_err(|e| e.to_string())?;
    match try_plan(&dir, ai) {
        Ok(report) => store(
            &dir,
            "Schritte.json",
            serde_json::to_vec_pretty(&report).map_err(|e| e.to_string())?,
        ),
        Err(e) => {
            store(&dir, "Fehler.txt", &e)?;
            Err(e)
        }
    }
}
