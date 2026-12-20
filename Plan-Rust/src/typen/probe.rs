//! Synthetisches Wohnhaus mit einheitlichem Typ, abweichendem Kern im
//! Anbau und individuell belegtem Fenster. Keine originalen Projektdaten.
use super::*;
use crate::{
    detail::{material::System, Basis, Cut, Draft},
    ifc, papier, wohnhaus,
};
use std::fs;
use std::path::Path;
type R<T> = Result<T, String>;
pub(super) fn named(d: &Doc, b: &Book) -> Edit {
    let mut e = Edit::start(d, b, Kind::Wall, None, Some(122));
    e.def.name = "Nordwand und Anbau".into();
    let mut s = Spec::for_wall(360.);
    s.recess = 115.;
    s.overlap = 27.;
    s.gap = 12.;
    e.bind_assembly(&s);
    for r in &mut e.rows {
        r.selected = (121..=123).contains(&r.item.id)
            || r.item.a == kern::Pt::new(0., 0.) && r.item.b == kern::Pt::new(8., 0.);
        if r.selected && (r.own[1] - e.def.mm[1]).abs() > EPS {
            r.local |= 2;
        }
    }
    e
}
fn alternative(d: &Doc, b: &Book, material: System) -> Edit {
    let mut e = Edit::start(d, b, Kind::Wall, Some(1), None);
    let mut s = b.walls[&122].clone();
    s.wood = true;
    s.core = 185.;
    s.insulation = 195.;
    s.outside = 15.;
    s.inside = 15.;
    s.recess = 150.;
    s.overlap = 38.;
    s.gap = 14.;
    s.assign_material(material);
    e.def.mm[0] = s.total() as f64;
    e.def.assembly = Some(Assembly::from_spec(&s));
    e
}
pub(super) fn local(d: &Doc, b: &Book) -> R<(Doc, Book)> {
    let mut w = Draft::new(b, Basis::read(d, 121).ok_or("Wand 121 fehlt.")?);
    w.spec.assign_material(System::Reinforced);
    let (d, b) = w.checked(d, b)?;
    let mut f = Draft::new(&b, Basis::read(&d, 125).ok_or("Fenster 125 fehlt.")?);
    f.spec.recess = 94.;
    f.spec.gap = 19.;
    f.spec.overlap = 26.;
    f.checked(&d, &b)
}
pub(crate) fn residence() -> R<(Doc, Book)> {
    let (d, b) = wohnhaus::project()?;
    let pre = named(&d, &b).trial(&d, &b)?;
    local(&pre.doc, &pre.book)
}
pub(crate) fn screen(p: &mut Plan, k: usize) -> R<()> {
    if k == 38 {
        p.photos = Default::default();
        let (d, b) = wohnhaus::project()?;
        let pre = named(&d, &b).trial(&d, &b)?;
        let (d, b) = local(&pre.doc, &pre.book)?;
        let edit = alternative(&d, &b, System::Clt);
        p.show_residence(d, b);
        p.select(Some(122));
        p.perspective = false;
        p.types.dialog(Some(edit))
    } else if k == 39 {
        let e = p.types.edit.as_mut().ok_or("Wandtyp fehlt.")?;
        e.list = true;
        e.rows.sort_by_key(|r| (!r.selected, r.item.id));
    }
    Ok(())
}
fn store(path: &Path, name: &str, data: impl AsRef<[u8]>) -> R<()> {
    fs::write(path.join(name), data).map_err(|e| format!("{name} · {e}"))
}
fn drawings(dir: &Path, d: &Doc, b: &Book) -> R<()> {
    for id in [121, 122, 124, 125] {
        let base = Basis::read(d, id).ok_or("Bauteil fehlt.")?;
        let s = b.spec(&base);
        let cuts: &[Cut] = if base.window() {
            &[Cut::Sill, Cut::Jamb]
        } else {
            &[Cut::Slab, Cut::Base]
        };
        let name = format!("Wohnhaus · {}", base.title());
        store(
            dir,
            &format!("Detail-{id}.svg"),
            papier::sheet(&name, &base, &s, "Entwurf · Testprojekt", cuts),
        )?;
    }
    let cut = crate::schnitt::berechne(d, kern::Pt::new(13.45, 0.), kern::Pt::new(13.45, 9.));
    let (art, _) = crate::schnittbild::zeichne(d, b, &cut, Some(121));
    store(
        dir,
        "Schnitt.svg",
        format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="1000" height="520" viewBox="0 0 1000 520" font-family="Inter,Segoe UI,sans-serif">{}</svg>"#,
            art.svg_body()
        ),
    )?;
    for (lang, code) in ["DE", "IT", "EN", "FR"].iter().enumerate() {
        let mut meta = b.meta.clone();
        meta.lang = lang;
        let (m, _) = crate::mengen::materialien(d, b, &meta);
        store(
            dir,
            &format!("Schichten-{code}.csv"),
            crate::mengen::csv(&m, &meta),
        )?;
    }
    Ok(())
}
pub(crate) fn run() -> R<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("Test/KER-05");
    let v = env!("CARGO_PKG_VERSION");
    let dir = (0..1000)
        .map(|k| {
            if k == 0 {
                root.join(v)
            } else {
                root.join(format!("{v}-{k:02}"))
            }
        })
        .find(|p| !p.exists())
        .ok_or("Kein freier Ordner.")?;
    fs::create_dir(&dir).map_err(|e| e.to_string())?;
    let file = dir.join("Wandtypen.kplan");
    let (d, b) = wohnhaus::project()?;
    let mut p = Plan::new(&Context::default());
    p.show_residence(d, b);
    let save = |p: &mut Plan| -> R<()> {
        p.save_to(&file, "kplan")?;
        let (d, b, _) = crate::modellkern::load(&file)?;
        if p.doc != d || p.book != b {
            return Err("Modell nach erneutem Öffnen verändert.".into());
        }
        Ok(())
    };
    save(&mut p)?;
    store(
        &dir,
        "Vorher.ifc",
        ifc::write(&p.doc, &p.book, &p.book.meta)?,
    )?;
    let first = named(&p.doc, &p.book).trial(&p.doc, &p.book)?;
    if first.changes.stacks != 6 {
        return Err("Sechs Außenwände erwartet.".into());
    }
    p.try_commit_all(first.doc, first.book, true)?;
    save(&mut p)?;
    let (d, b) = local(&p.doc, &p.book)?;
    p.try_commit_all(d, b, true)?;
    save(&mut p)?;
    let before = (p.doc.clone(), p.book.clone());
    store(
        &dir,
        "Ausnahmen.ifc",
        ifc::write(&p.doc, &p.book, &p.book.meta)?,
    )?;
    let mut report = vec![];
    for m in System::ALL {
        let e = alternative(&p.doc, &p.book, m);
        let next = e.trial(&p.doc, &p.book)?;
        let ch = next.changes;
        if ch.n != 6
            || ch.different != 5
            || ch.stacks != 5
            || ch.windows != 1
            || next.levels.len() != 3
        {
            return Err(format!(
                "Anzahl der Änderungen für {} abweichend.",
                m.name()
            ));
        }
        let (d, b) = (next.doc, next.book);
        crate::modellkern::BuildingModel::new(&d, &b)?;
        store(
            &dir,
            &format!("{}.ifc", m.code()),
            ifc::write(&d, &b, &b.meta)?,
        )?;
        let lines:Vec<_>=e.rows.iter().filter(|r|r.selected).map(|r|{
            let x=find(floor(&d,b.house.as_ref(),r.ix),r.item.id).unwrap();
            serde_json::json!({"ebene":r.ix,"id":x.id,"bitmaske":r.local,"material":b.walls[&x.id].material().code(),"vorher_mm":r.own,"jetzt_mm":mm(x),"achse":[x.a,x.b]})
        }).collect();
        report.push(serde_json::json!({"code":m.code(),"typ":m.name(),"geaendert":ch.different,"volumen_delta_m3":ch.volume,"flaeche_delta_m2":ch.area,"waende":lines}));
    }
    let revised = alternative(&p.doc, &p.book, System::Clt).trial(&p.doc, &p.book)?;
    p.try_commit_all(revised.doc, revised.book, true)?;
    let after = (p.doc.clone(), p.book.clone());
    p.history(false);
    if (&p.doc, &p.book) != (&before.0, &before.1) {
        return Err("Rücknahme unvollständig.".into());
    }
    p.history(true);
    if (&p.doc, &p.book) != (&after.0, &after.1) {
        return Err("Wiederholung unvollständig.".into());
    }
    save(&mut p)?;
    drawings(&dir, &p.doc, &p.book)?;
    store(
        &dir,
        "Vergleich.json",
        serde_json::to_vec_pretty(&report).map_err(|e| e.to_string())?,
    )?;
    Ok(())
}
