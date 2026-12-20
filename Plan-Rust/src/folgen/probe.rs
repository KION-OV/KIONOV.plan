use super::berechnung::Analysis;
use super::*;
use crate::{
    app::Proposal,
    kern::{Op, Pt},
};
use eframe::egui::Context;
use std::{fs, path::Path};
pub(super) fn initial(p: &mut Plan, second: bool) -> R<()> {
    let (mut d, mut b) = crate::wohnhaus::project()?;
    if second {
        let start = d.clone();
        let base = b.clone();
        d.items.push(Item {
            id: 9111,
            kind: Kind::Wall,
            a: Pt::new(22., 4.),
            b: Pt::new(28., 4.),
            height: 2.6,
            thick: 0.32,
            ..Default::default()
        });
        d.items.push(Item {
            id: 9112,
            kind: Kind::Door,
            a: Pt::new(23., 4.),
            b: Pt::new(24., 4.),
            host: 9111,
            height: 2.1,
            thick: 0.32,
            ..Default::default()
        });
        crate::identitaet::reconcile(&start, &base, &d, &mut b);
        b.split_impact_example(&[9111, 9112])?;
    }
    b.sheets = crate::planbuch::Sheets::impact_sample(&b);
    p.show_residence(d, b);
    p.linked = true;
    p.select(Some(125));
    let a = all(p)?;
    let v = a
        .rows
        .iter()
        .find(|r| r.shown().id() == 122)
        .ok_or("Wand 122 fehlt.")?
        .shown();
    let mut b = p.book.clone();
    for x in &v.prices {
        crate::kosten::set_price(
            &mut b.costs,
            &x.key,
            if x.opening {
                750.
            } else if x.label == "Mauerwerk" {
                285.
            } else {
                125.
            },
        );
    }
    p.try_commit_all(p.doc.clone(), b, false)?;
    Ok(())
}
pub(super) fn all(p: &Plan) -> R<Analysis> {
    Analysis::scan(&p.doc, &p.book, Scope::Project)
}
pub(super) fn edit(p: &mut Plan, id: u32, change: impl FnOnce(&mut Item)) -> R<()> {
    let mut item = find(&p.doc, id)
        .cloned()
        .ok_or("Wand oder Fenster fehlt.")?;
    change(&mut item);
    p.execute(&[Op::Set { item }])
        .then_some(())
        .ok_or_else(|| "Maßänderung gescheitert.".to_owned())
}
pub(super) fn move_manual(p: &mut Plan) -> R<()> {
    p.execute(&[Op::Move {
        id: 125,
        dx: 0.,
        dy: 0.125,
    }])
    .then_some(())
    .ok_or_else(|| "Das Fenster konnte nicht verschoben werden.".to_owned())
}
pub(super) fn suggestion(p: &mut Plan, accept: bool) -> R<()> {
    let answer = r#"{"ops":[{"op":"move","id":125,"dx":0,"dy":0.125}]}"#;
    let ops = crate::agent::parse(answer)?;
    let next = crate::anschluss::apply(&p.doc, &ops, p.linked)?;
    p.proposal = Some(Proposal {
        request: "Fenster 125 um 125 mm in Richtung B verschieben.".into(),
        next,
        original: answer.into(),
        altered: false,
        source: Some(125),
        scope_info: None,
    });
    p.resolve(accept);
    if p.proposal.is_some() {
        return Err("Vorschlag abgewiesen.".into());
    }
    Ok(())
}
fn out(dir: &Path, name: &str, a: &Analysis) -> R<()> {
    crate::ausgabe::save_folder(dir, name, bericht::files(a)?)?;
    Ok(())
}
fn save(p: &mut Plan, file: &Path, revision: u64) -> R<()> {
    p.save_to(file, "kplan")?;
    let (doc, book, rev) = crate::modellkern::load(file)?;
    if rev.number as u64 != revision || (p.doc != doc || p.book != book) {
        return Err(format!("Stand {revision} weicht nach dem Öffnen ab."));
    }
    Ok(())
}
fn run_case(dir: &Path) -> R<()> {
    let mut p = Plan::new(&Context::default());
    initial(&mut p, true)?;
    let file = dir.join("Wandvergleich.kplan");
    let start = all(&p)?;
    out(dir, "Ausgang", &start)?;
    start.apply(&mut p, None)?;
    save(&mut p, &file, 1)?;
    let basis = crate::detail::Basis::read(&p.doc, 125).ok_or("Fenster fehlt.")?;
    let detail = crate::detail::Draft::new(&p.book, basis);
    let unchanged = all(&p)?;
    if unchanged.dirty() != 0 || unchanged.calculated() > 0 {
        return Err("Erster Vergleich verworfen.".into());
    }
    suggestion(&mut p, false)?;
    if all(&p)?.dirty() != 0 {
        return Err("Ablehnung veränderte das Projekt.".into());
    }
    suggestion(&mut p, true)?;
    let agent = all(&p)?;
    out(dir, "Vorschlag", &agent)?;
    p.history(false);
    if all(&p)?.dirty() != 0 {
        return Err("Rücknahme unvollständig.".into());
    }
    move_manual(&mut p)?;
    let shifted = all(&p)?;
    if checksum(&shifted)? != checksum(&agent)? || detail.fresh(&p.doc, &p.book) {
        return Err("Gleichwertigkeit oder Detailbezug prüfen.".into());
    }
    out(dir, "Verschoben", &shifted)?;
    save(&mut p, &file, 2)?;
    edit(&mut p, 125, |i| i.b.y += 0.2)?;
    if shifted.apply(&mut p, None).is_ok() {
        return Err("Veraltete Sicht übernommen.".into());
    }
    let wide = all(&p)?;
    out(dir, "Breiter", &wide)?;
    let current_key = key(&p.book, 122);
    wide.apply(&mut p, Some(&current_key))?;
    save(&mut p, &file, 3)?;
    edit(&mut p, 122, |i| i.thick = 0.36)?;
    let layer = all(&p)?;
    out(dir, "Dicker", &layer)?;
    layer.apply(&mut p, None)?;
    save(&mut p, &file, 4)?;
    let mut b = p.book.clone();
    let k = b
        .results
        .get(&key(&b, 122))
        .and_then(|r| r.prices.iter().find(|v| v.label == "Mauerwerk"))
        .ok_or("Mauerwerk fehlt.")?
        .key
        .clone();
    crate::kosten::set_price(&mut b.costs, &k, 302.50);
    p.try_commit_all(p.doc.clone(), b, false)?;
    let prices = all(&p)?;
    out(dir, "Preise", &prices)?;
    prices.apply(&mut p, None)?;
    save(&mut p, &file, 5)?;
    p.history(false);
    if all(&p)?.dirty() != 1 {
        return Err("Rücknahme der Preisprüfung fehlgeschlagen.".into());
    }
    p.history(true);
    let released = all(&p)?;
    if released.dirty() != 0 || released.calculated() != 0 {
        return Err("Restliche ungeprüfte Wandstände.".into());
    }
    out(dir, "Ergebnis", &released)?;
    Ok(())
}
pub(crate) fn run() -> R<()> {
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("Test/KER-06");
    let ver = env!("CARGO_PKG_VERSION");
    let dir = (1..1000)
        .map(|k| base.join(format!("{ver}-{k:02}")))
        .find(|d| !d.exists())
        .ok_or("Kein freier Prüfordner.")?;
    fs::create_dir(&dir).map_err(|e| e.to_string())?;
    run_case(&dir)?;
    fs::write(
        base.join("Letzter-Test.txt"),
        dir.file_name().unwrap().to_string_lossy().as_bytes(),
    )
    .map_err(|e| e.to_string())
}
