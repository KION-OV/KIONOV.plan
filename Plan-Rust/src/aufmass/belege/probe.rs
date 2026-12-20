//! Ausschließlich lokaler Prüfweg. Die vorbereitete Modellantwort ist als solche gekennzeichnet.
use super::*;
use super::{
    eingabe::{Edit, Mode},
    status::{Reading, State},
    verlauf::Evidence,
};
use crate::aufnahme::depot::io;
use eframe::egui::Context;
use std::{fs, path::Path};

pub(super) fn item(p: &Plan, id: u32, field: Property) -> R<Basis> {
    bericht::values(p, id)?
        .into_iter()
        .find(|q| q.field == field)
        .ok_or(BAD.to_string())
}
pub(super) fn enter(p: &mut Plan, property: Property, m: Mode, msg: &str) -> R<()> {
    let b = item(p, 122, property)?;
    let mut e = Edit::new(&b, &p.book, m);
    if !msg.is_empty() {
        e.note = msg.into()
    }
    let q = e.preview(p)?;
    e.commit(p, &q)
}
pub(super) fn prepared() -> R<Plan> {
    let (mut p, d) = crate::typen::auftrag::initial_plan()?;
    let mut answer = crate::assistenz::parse(
        &d,
        r#"{"set":{"material":"CLT","wood":true,"core":185,"insulation":195},"reason":"Synthetische Antwort im Test der Bauteilquellen.","check":"Fensterlage und Anschluss prüfen."}"#,
    )?;
    answer.spec.core = 175.;
    answer.spec.insulation = 205.;
    answer.edited = true;
    p.ng.drafts.insert(122, answer);
    if !p.approve_detail(122) {
        return Err("Detail des Testfalls wurde nicht übernommen.".into());
    }
    Ok(p)
}
fn report(p: &Plan, id: u32, dir: &Path, name: &str) -> R<()> {
    crate::ausgabe::save_folder(dir, name, bericht::files(p, id)?)?;
    Ok(())
}
pub(crate) fn run() -> R<()> {
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("Test/AUF-12");
    let v = env!("CARGO_PKG_VERSION");
    let dir = (0..1000)
        .map(|k| {
            if k == 0 {
                base.join(v)
            } else {
                base.join(format!("{v}-{k:02}"))
            }
        })
        .find(|d| !d.exists())
        .ok_or("Kein freier Prüfordner.")?;
    fs::create_dir(&dir).map_err(io)?;
    house(&dir)?;
    answer(&dir)?;
    fs::write(
        base.join("Letzter-Test.txt"),
        dir.file_name().unwrap().to_string_lossy().as_bytes(),
    )
    .map_err(io)
}

// Die beiden Testprojekte haben getrennte Lebenszeiten. Insbesondere im
// wenig optimierten Windows-Build nur einen Arbeitsplatz gleichzeitig halten.
#[inline(never)]
fn house(dir: &Path) -> R<()> {
    let mut p = Plan::new(&Context::default());
    let (d, b) = crate::wohnhaus::project()?;
    p.show_residence(d, b);
    p.linked = true;
    let path = dir.join("Quellen.kplan");
    let save = |p: &mut Plan, n: u64| -> R<()> {
        p.save_to(&path, "kplan")?;
        let (doc, book, rev) = crate::modellkern::load(&path)?;
        if p.doc != doc || p.book != book || rev.number as u64 != n {
            return Err(format!("Projektstand {n} abweichend."));
        }
        Ok(())
    };
    save(&mut p, 1)?;
    report(&p, 122, dir, "Ausgang")?;
    report(&p, 125, dir, "Fenster")?;
    let old = item(&p, 122, Property::Length)?;
    let revise = Edit::new(&old, &p.book, Mode::Change);
    let initial = revise.preview(&p)?;
    let identity = old.subject.clone();
    enter(
        &mut p,
        Property::Core,
        Mode::Assume,
        "Muster · Kern unter Putz, örtliche Klärung erforderlich.",
    )?;
    enter(
        &mut p,
        Property::Core,
        Mode::Confirm,
        "Muster · Sichtung an der geöffneten Laibung, Blatt 5, Bild 03.",
    )?;
    enter(
        &mut p,
        Property::Fibre,
        Mode::Assume,
        "Muster · Dämmstoff verdeckt, nur Annahme.",
    )?;
    enter(
        &mut p,
        Property::Core,
        Mode::Reject,
        "Muster · Bild 03 gehört zu einer Nachbarwand.",
    )?;
    save(&mut p, 2)?;
    if revise.commit(&mut p, &initial).is_ok() {
        return Err("Stand mit inzwischen erweitertem Verlauf akzeptiert.".into());
    }
    enter(
        &mut p,
        Property::Core,
        Mode::Confirm,
        "Muster · Blatt 6, Bild 01 direkt am Ostfenster. Mauerwerk sichtbar.",
    )?;
    report(&p, 122, dir, "Befund")?;
    save(&mut p, 3)?;
    let previous = (p.doc.clone(), p.book.clone());
    let approval = revise.preview(&p)?;
    revise.commit(&mut p, &approval)?;
    let checked = (p.doc.clone(), p.book.clone());
    let q = item(&p, 122, Property::Length)?;
    if q != approval.entry.basis
        || q.subject != identity
        || q.value.numeric() != Some(5973.)
        || q.observation != old.observation
        || p.book.survey != previous.1.survey
    {
        return Err("Länge oder ursprünglicher Beleg verändert.".into());
    }
    let material = item(&p, 122, Property::Core)?;
    let status = Reading::new(&material, p.book.sources.latest(&material));
    if status.state != State::Open || !status.stale {
        return Err("Veraltete Beurteilung übersehen.".into());
    }
    report(&p, 122, dir, "Angepasst")?;
    save(&mut p, 4)?;
    p.history(false);
    if (&p.doc, &p.book) != (&previous.0, &previous.1) {
        return Err("Rücknahme unvollständig.".into());
    }
    save(&mut p, 5)?;
    p.history(true);
    if (&p.doc, &p.book) != (&checked.0, &checked.1) {
        return Err("Wiederholung unvollständig.".into());
    }
    save(&mut p, 6)?;
    fs::write(
        dir.join("Feldbuch.csv"),
        p.book.survey.report_csv(&p.doc, &p.book),
    )
    .map_err(io)?;
    let mut corrupt = p.book.clone();
    corrupt.sources.0[0].note.push('X');
    if p.try_commit_all(p.doc.clone(), corrupt, false).is_ok() {
        return Err("Veränderter Nachweis akzeptiert.".into());
    }
    Ok(())
}
#[inline(never)]
fn answer(dir: &Path) -> R<()> {
    let mut ai = prepared()?;
    if !ai
        .book
        .sources
        .0
        .iter()
        .any(|e| matches!(&e.action,Evidence::Agent(s)if s.user_changed))
    {
        return Err("Eigene Korrektur des Musters fehlt.".into());
    }
    ai.save_to(&dir.join("Testantwort.kplan"), "kplan")?;
    report(&ai, 122, dir, "Testantwort")?;
    Ok(())
}
