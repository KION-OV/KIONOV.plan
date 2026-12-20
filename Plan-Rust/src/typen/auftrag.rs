//! Gemeinsamer Bedienweg für manuelle und lokale Entwürfe. Der Test
//! verwendet ausschließlich das synthetische Haus und speichert keine Prompts
//! fremder Projekte. Er startet nie eine Verbindung zum Kontodienst.
use super::*;
use crate::{
    assistenz,
    detail::{material::System, Basis, Draft},
};
type R<T> = Result<T, String>;
pub(crate) fn eligible(d: &Draft) -> bool {
    if d.base.window() || d.plate_order.is_some() || !d.error.is_empty() {
        return false;
    }
    let mut s = d.was.clone();
    Assembly::from_spec(&d.spec).write(&mut s);
    s == d.spec && s != d.was
}
const REQUEST:&str="Ändere ausschließlich die Wandlagen. Wähle Brettsperrholz als Tragschicht mit 185 mm und Holzfaser als Dämmung mit 195 mm. Der Putz beiderseits bleibt gleich. Die Gesamtstärke darf sich ändern. Alle anderen Parameter unverändert lassen.";
pub(crate) fn initial_plan() -> R<(Plan, Draft)> {
    let (d, b) = crate::wohnhaus::project()?;
    let pre = super::probe::named(&d, &b).trial(&d, &b)?;
    let (d, b) = super::probe::local(&pre.doc, &pre.book)?;
    let mut draft = Draft::new(&b, Basis::read(&d, 122).ok_or("Wand 122 fehlt.")?);
    draft.request = REQUEST.into();
    let mut p = Plan::new(&Context::default());
    p.show_residence(d, b);
    p.ng.auto = false;
    p.open_detail(122);
    Ok((p, draft))
}
fn manual(s: &Draft) -> Draft {
    let mut d = s.clone();
    d.spec.assign_material(System::Clt);
    d.spec.wood = true;
    d.spec.core = 185.;
    d.spec.insulation = 195.;
    d.request.clear();
    d.edited = true;
    d
}
fn validate(mut p: Plan, draft: Draft, answer: Draft) -> R<serde_json::Value> {
    let reference = manual(&draft);
    if answer.spec != reference.spec
        || !answer.ai
        || answer.suggested.as_ref() != Some(&answer.spec)
    {
        return Err(format!(
            "Der Vorschlag weicht vom Auftrag ab. {:?}",
            answer.changes()
        ));
    }
    let (doc, book) = (p.doc.clone(), p.book.clone());
    let manual = Edit::from_detail(&doc, &book, &reference)?.trial(&doc, &book)?;
    p.ng.drafts.insert(122, answer.clone());
    p.detail_as_type(122)?;
    let suggested = p.types.edit.as_ref().unwrap().trial(&doc, &book)?;
    let mut clean = suggested.book.clone();
    clean.history = manual.book.history.clone();
    if manual.doc != suggested.doc || manual.book != clean || suggested.changes.stacks != 5 {
        return Err("Ausführung weicht von der manuellen Änderung ab.".into());
    }
    p.leave_type();
    if p.doc != doc || p.book != book || !p.ng.open || !p.ng.drafts.contains_key(&122) {
        return Err("Entwurf nach Abbruch verändert.".into());
    }
    p.detail_as_type(122)?;
    let edit = p.types.edit.as_mut().unwrap();
    let mut revised = answer.spec.clone();
    revised.core = 175.;
    revised.insulation = 205.;
    edit.def.assembly = Some(Assembly::from_spec(&revised));
    let checked = edit.trial(&doc, &book)?;
    let corrected = checked.changes.volume;
    p.accept_kind(checked)?;
    let note = p
        .book
        .history
        .last()
        .ok_or("Änderungsnachweis fehlt.")?
        .clone();
    if !note.edited
        || !note.ai
        || note.after != revised
        || note.suggested != Some(answer.spec.clone())
        || p.book.windows[&125] != book.windows[&125]
        || p.book.walls[&121] != book.walls[&121]
        || p.book.walls[&122].insulation != 205.
        || p.book.walls[&73].core != 175.
        || p.ng.drafts.contains_key(&122)
    {
        return Err("Eigene Korrektur oder lokaler Anschluss ging verloren.".into());
    }
    let after = (p.doc.clone(), p.book.clone());
    p.history(false);
    if p.doc != doc || p.book != book {
        return Err("Gemeinsame Rücknahme unvollständig.".into());
    }
    p.history(true);
    if (&p.doc, &p.book) != (&after.0, &after.1) {
        return Err("Wiederholung unvollständig.".into());
    }
    let body = crate::detail::encode(&p.doc, &p.book);
    let (doc2, book2) = crate::detail::decode(body.as_bytes())?;
    if doc2 != p.doc || book2 != p.book {
        return Err("Gespeicherte Änderung unvollständig.".into());
    }
    Ok(
        serde_json::json!({"entwurf":note,"typ":1,"geschosse":suggested.levels.len(),"aufbauten":suggested.changes.stacks,"ausnahmen":{"wand":121,"fenster":125},"volumen_m3":corrected,"direkt_gleich":true,"abbrechen":true,"ruecknahme":true,"wiederholung":true,"erneut_gelesen":true}),
    )
}
pub(crate) fn live() -> R<()> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("Test/KER-05");
    let clock = std::time::Instant::now();
    let (p, draft) = initial_plan()?;
    let local = crate::lokal::Backend::launch()?;
    let (port, model) = local.connection();
    let answer = assistenz::request(port, &model, &draft)?;
    drop(local);
    let result = validate(p, draft, answer)?;
    let proof = serde_json::json!({"sekunden":clock.elapsed().as_secs_f64(),"modell":model,"versuch":result});
    let data = serde_json::to_vec_pretty(&proof).map_err(|e| e.to_string())?;
    let file = (1..100)
        .map(|k| path.join(format!("Lokaler-Auftrag-{k:02}.json")))
        .find(|p| !p.exists())
        .ok_or("Kein Dateiname frei.")?;
    std::fs::write(file, data).map_err(|e| e.to_string())
}
#[cfg(test)]
pub(crate) fn fixture(d: &Draft) -> Draft {
    assistenz::parse(d,r#"{"set":{"material":"CLT","wood":true,"core":185,"insulation":195},"reason":"Die Wand bekommt den gewünschten Holzaufbau.","check":"Fensterlage und Anschluss prüfen."}"#).unwrap()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn manuell_und_angebot_korrektur_und_ruecknahme() {
        let (p, d) = initial_plan().unwrap();
        let a = fixture(&d);
        validate(p, d, a).unwrap();
    }
    #[test]
    fn geaenderte_quelle_und_fremde_felder_sperren_die_uebernahme() {
        let (mut p, d) = initial_plan().unwrap();
        let mut t = manual(&d);
        t.spec.finish += 1.;
        assert!(!eligible(&t));
        assert!(Edit::from_detail(&p.doc, &p.book, &t).is_err());
        let a = fixture(&d);
        p.ng.drafts.insert(122, a);
        let b = p.book.clone();
        p.detail_as_type(122).unwrap();
        let e = p.types.edit.as_mut().unwrap();
        let pos = e.rows.iter().position(|v| v.item.id == 122).unwrap();
        e.rows[pos].selected = false;
        assert!(e.trial(&p.doc, &b).is_err());
        e.rows[pos].selected = true;
        let edited = e.trial(&p.doc, &b).unwrap();
        p.ng.drafts.get_mut(&122).unwrap().spec.core += 10.;
        assert!(p.accept_kind(edited).is_err());
        assert!(p.types.open);
        assert_eq!(p.book, b);
    }
    #[test]
    fn fremde_und_mehrdeutige_baustoffe_bleiben_draussen() {
        let (_, d) = initial_plan().unwrap();
        for answer in [
            r#"{"set":{"material":"FOAM"},"reason":"a","check":"b"}"#,
            r#"{"set":{"material":"CLT","concrete":true},"reason":"a","check":"b"}"#,
        ] {
            assert!(assistenz::parse(&d, answer).is_err());
        }
    }
}
