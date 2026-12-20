//! Der offene Konturentwurf erzeugt dieselbe gekoppelte Terrasse wie die
//! direkte Eingabe. Das Testdokument enthält Profil und erzeugten Körper.
use super::{
    dialog::{
        ausformung::{Edit, ToolKind},
        Pad,
    },
    *,
};
use crate::profilbau::{dimensioned_example, terrace_for_edit};
use eframe::egui::Context;
use serde_json::{json, Value};
use std::path::Path as File;

fn corner(plan: &Plan, key: &str, lang: &str) -> R<Pad> {
    let mut pad = Pad::new(plan, Some(key))?;
    pad.state.sketch.select(Some(Index::new(0, 0)));
    pad.refresh();
    if lang == "direkt" {
        pad.trim = Edit {
            active: true,
            kind: ToolKind::Round,
            value: "420".to_owned(),
            y: "0".into(),
        };
    } else {
        pad.text = if lang == "it" {
            "Raccorda raggio 42 cm"
        } else {
            "Ecke runden Radius 350 mm"
        }
        .into();
        if !pad.trim_order() {
            return Err("Eckauftrag nicht erkannt.".into());
        }
        if lang == "de" {
            pad.preview_trim()?;
            pad.trim.value = "420".into()
        }
    }
    pad.preview_trim()?;
    if pad.prepare(plan, false).is_ok() {
        return Err("Unfertiger Entwurf übernommen.".into());
    }
    pad.apply_trim()?;
    pad.prepare(plan, false)?;
    Ok(pad)
}
fn split(plan: &Plan, key: &str) -> R<Pad> {
    let mut pad = Pad::new(plan, Some(key))?;
    pad.state.sketch.select(Some(Index::new(0, 6)));
    pad.refresh();
    pad.text = "Kante teilen bei 82 cm".into();
    if !pad.trim_order() {
        return Err("Teilauftrag fehlt.".into());
    }
    pad.preview_trim()?;
    Ok(pad)
}
pub(crate) fn screen(plan: &mut Plan, k: usize) -> R<()> {
    let (d, b) = crate::wohnhaus::project()?;
    plan.show_residence(d, b);
    plan.perspective = false;
    let (body, key) = terrace_for_edit(plan)?;
    plan.open_profile_by_key(Some(&key));
    let mut pad = corner(plan, &key, "de")?;
    if k == 106 {
        pad = Pad::new(plan, Some(&key))?;
        pad.state.sketch.select(Some(Index::new(0, 0)));
        pad.refresh();
        pad.text = "Ecke runden Radius 420 mm".into();
        pad.trim_order();
        pad.view.fit = false;
        pad.view.center = p(6.48, 8.75);
        pad.view.scale = 240.;
    } else if k == 108 {
        pad.check.as_ref().ok_or("Kontur fehlt.")?.apply(plan)?;
        pad = split(plan, &key)?;
        pad.view.fit = false;
        pad.view.center = p(3.84, 14.);
        pad.view.scale = 146.;
    }
    if !plan.book.solids.0.contains_key(&body) {
        return Err("Bezugskörper fehlt.".into());
    }
    pad.view.background = false;
    pad.side = k != 108;
    plan.profiler.pad = Some(Box::new(pad));
    Ok(())
}
fn save(plan: &mut Plan, dir: &File, rev: u64) -> R<()> {
    let path = dir.join("Terrasse.kplan");
    plan.save_to(&path, "kplan")?;
    let (d, b, r) = crate::modellkern::load(&path)?;
    if d != plan.doc || b != plan.book || r.number != rev {
        return Err("Falscher Anschlussstand.".into());
    }
    Ok(())
}
pub(crate) fn verify(dir: &File) -> R<Value> {
    let mut plan = Plan::new(&Context::default());
    let (d, b) = crate::wohnhaus::project()?;
    plan.show_residence(d, b);
    let (body, key) = terrace_for_edit(&mut plan)?;
    save(&mut plan, dir, 1)?;
    let before = dimensioned_example(dir, &plan.book, &body, "Terrasse")?;
    let original = plan.book.clone();
    let review = corner(&plan, &key, "de")?.check.ok_or("Vorschau fehlt.")?;
    if review.effects.len() != 1 || plan.book != original {
        return Err("Folgen der Rundung fehlen oder wurden vorab übernommen.".into());
    }
    for cmd in ["direkt", "it"] {
        if corner(&plan, &key, cmd)?
            .check
            .ok_or("Prüfung fehlt.")?
            .after
            != review.after
        {
            return Err("Die Eingabewege ergeben verschiedene Konturen.".into());
        }
    }
    review.apply(&mut plan)?;
    save(&mut plan, dir, 2)?;
    let a = plan.book.clone();
    let curved = dimensioned_example(dir, &a, &body, "Rundung")?;
    if review.apply(&mut plan).is_ok() {
        return Err("Veraltete Rundung angenommen.".into());
    }
    let mut cut = split(&plan, &key)?;
    cut.apply_trim()?;
    cut.prepare(&plan, false)?;
    let r = cut.check.ok_or("Teilung fehlt.")?;
    r.apply(&mut plan)?;
    save(&mut plan, dir, 3)?;
    let divided = dimensioned_example(dir, &plan.book, &body, "Teilung")?;
    let drawing = &plan.book.sketches.0[&key];
    for (ext, as_svg) in [("svg", true), ("dxf", false)] {
        std::fs::write(
            dir.join(format!("Kontur.{ext}")),
            crate::export::profile_file(drawing, as_svg),
        )
        .map_err(|e| e.to_string())?;
    }
    let final_book = plan.book.clone();
    plan.history(false);
    if plan.book != a {
        return Err("Die Teilung wurde nicht gemeinsam mit dem Körper zurückgenommen.".into());
    }
    plan.history(false);
    if plan.book != original {
        return Err("Die ursprüngliche Ecke fehlt.".into());
    }
    for _ in 0..2 {
        plan.history(true)
    }
    if final_book != plan.book {
        return Err("Die abgerundete Terrasse ist nicht wiederherstellbar.".into());
    }
    Ok(
        json!({"vorher":before,"gerundet":curved,"geteilt":divided,"rundung":&review.effects,"teilung":&r.effects,"vergleich":["de","it","direkt"],"kontur":drawing_for_report(&plan.book,&key)}),
    )
}
fn drawing_for_report<'a>(book: &'a Book, key: &str) -> &'a Drawing {
    &book.sketches.0[key]
}
