//! Echte Modellaufträge ausschließlich am synthetischen Beispiel.
//! Dieselben Wege für Start, Vorschau, Handkorrektur, Ablehnung und Undo wie im Editor.
use super::*;
use std::time::Duration;
fn check(ok: bool, reason: &str) -> Result<(), String> {
    if ok {
        Ok(())
    } else {
        Err(reason.to_owned())
    }
}
fn trial(
    p: &mut Plan,
    c: &Context,
    no: usize,
    report: &mut serde_json::Value,
) -> Result<(), String> {
    let d = p.doc.clone();
    let b = p.book.clone();
    let window = d
        .items
        .iter()
        .rev()
        .find(|i| i.kind == Window)
        .ok_or("Fenster fehlt")?
        .clone();
    let id = window.id;
    let task = match no {
        0 => "Verschiebe nur das ausgewählte Fenster um 10 cm nach rechts. Nutze move.",
        1 => "Sposta soltanto la finestra selezionata di 15 cm verso destra. Usa move.",
        2 => "Verschiebe das ausgewählte Fenster um 20 cm nach rechts. Nutze move.",
        3 => "Kannst du das markierte Fenster bitte 125 mm nach rechts schieben?",
        _ => "Puoi spostare la finestra selezionata di 12 cm a destra?",
    };
    let expected = [0.1, 0.15, 0.2, 0.125, 0.12][no];
    p.select(Some(id));
    p.prompt = task.into();
    p.focus_selection = matches!(no, 1 | 2);
    let family = crate::ausschnitt::scope(&p.doc, id);
    let (shown, bytes, _) = crate::agent::context_stats(
        if p.focus_selection { &family } else { &p.doc },
        Some(id),
        task,
    )?;
    *report = json!({"auftrag":task,"fenster":id,"wand":window.host,"objekte_im_kontext":shown,"nutzdaten_bytes":bytes,
        "ausgang":window,"modus":if p.focus_selection{"Auswahl"}else{"Umgebung"},"erwartet_dx_m":expected});
    let start = Instant::now();
    p.start_ai(c);
    if p.job.is_none() {
        return Err(format!("Auftrag nicht gestartet. {:?}", p.notice));
    }
    let manual = if no == 2 { id } else { 4 };
    let mut before = d.clone();
    let mut book = b.clone();
    if matches!(no, 1 | 2) {
        let now = Instant::now();
        let op = Op::Move {
            id: manual,
            dx: -0.125,
            dy: 0.,
        };
        check(p.execute(&[op.clone()]), "Handänderung abgewiesen")?;
        report["handarbeit_ms"] = json!(now.elapsed().as_secs_f64() * 1000.);
        check(
            p.doc == kern::apply(&d, &[op])?,
            "Handänderung ungleich Soll",
        )?;
        before = p.doc.clone();
        book = p.book.clone();
        report["parallel"] = json!({"fenster":manual,"dx_m":-0.125});
    }
    let mut times = vec![];
    while p.job.is_some() && start.elapsed() < Duration::from_secs(440) {
        p.poll(c);
        if p.job.is_some() && times.len() < 40 {
            let now = Instant::now();
            let at = Pt::new(4.5, 6.);
            black_box(kern::hit(&p.doc, at, 0.10));
            black_box(frame(
                c,
                &p.doc,
                &p.book,
                Size::new("xxl")?,
                times.len(),
                true,
            ));
            times.push(now.elapsed().as_secs_f64() * 1000.);
        }
        if p.job.is_some() {
            std::thread::sleep(Duration::from_millis(80));
        }
    }
    report["dauer_s"] = json!(start.elapsed().as_secs_f64());
    times.sort_by(f64::total_cmp);
    report["bilder"] = json!(times.len());
    report["treffer_und_ausschnitt_p95_ms"] =
        json!(times.get((95 * times.len()).div_ceil(100).saturating_sub(1)));
    check(p.job.is_none(), "Zeitüberschreitung")?;
    check(
        p.doc == before && p.book == book,
        "Projekt vor Freigabe verändert",
    )?;
    if no == 2 {
        let note = p.notice.as_ref().map(|n| n.0.clone()).unwrap_or_default();
        report["konflikt"] = json!(note);
        check(
            p.proposal.is_none() && note.contains("inzwischen"),
            "Konflikt wurde nicht gekennzeichnet",
        )?;
    } else {
        let proposal = p
            .proposal
            .as_ref()
            .ok_or_else(|| format!("Keine Vorschau. {:?}", p.notice))?;
        let proposed = proposal
            .next
            .items
            .iter()
            .find(|i| i.id == id)
            .ok_or("Öffnung fehlt")?;
        report["vorschlag"] = json!(proposed);
        report["kontext"] = json!(proposal.scope_info);
        let shifted = |dx| kern::apply(&before, &[Op::Move { id, dx, dy: 0. }]);
        check(
            proposal.next == shifted(expected)?,
            "Vorschlag weicht von Sollbewegung ab",
        )?;
        if no == 0 || no >= 3 {
            p.resolve(false);
            check(
                p.doc == d && p.book == b && p.proposal.is_none(),
                "Verwerfen fehlerhaft",
            )?;
            report["entscheidung"] = json!("Verworfen, keine Änderung");
        } else {
            check(
                proposal
                    .scope_info
                    .as_ref()
                    .is_some_and(|s| s.contains("Parallel")),
                "Kennzeichnung fehlt",
            )?;
            let corrected = shifted(0.175)?;
            p.edit = corrected.items.iter().find(|i| i.id == id).cloned();
            check(
                p.update_proposal_item()
                    && p.proposal
                        .as_ref()
                        .is_some_and(|v| v.altered && v.next == corrected),
                "Handkorrektur fehlerhaft",
            )?;
            p.resolve(true);
            check(
                p.doc == corrected && p.proposal.is_none(),
                "Freigabe fehlerhaft",
            )?;
            let encoded = detail::encode(&p.doc, &p.book);
            let restored = detail::decode(encoded.as_bytes())?;
            check(
                restored.0 == p.doc && restored.1 == p.book,
                "Stand nach Freigabe verändert",
            )?;
            p.history(false);
            check(
                p.doc == before && p.book == book,
                "Undo hat die parallele Arbeit überschrieben",
            )?;
            report["entscheidung"] = json!(
                "Auf 175 mm korrigiert, übernommen, neu dekodiert, getrennt rückgängig gemacht"
            );
        }
    }
    if matches!(no, 1 | 2) {
        p.history(false)
    }
    check(
        p.doc == d && p.book == b,
        "Ausgangsstand nicht wiederhergestellt",
    )
}
pub(super) fn run() -> Result<(), String> {
    let dest = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("Test/KI-07");
    std::fs::create_dir_all(&dest).map_err(|e| e.to_string())?;
    let size = Size::new("xxl")?;
    let (d, b) = size.build()?;
    let c = Context::default();
    let mut p = Plan::new(&c);
    p.load_project(d, b, "KI-Probe");
    let mut out = json!({"version":env!("CARGO_PKG_VERSION"),"gesamt":size.per_level()*size.floors,"aktiv":p.doc.items.len(),"faelle":[],"ok":false});
    for no in 0..5 {
        let mut report = json!({});
        let result = trial(&mut p, &c, no, &mut report);
        report["fehler"] = json!(result.as_ref().err());
        out["faelle"].as_array_mut().unwrap().push(report);
        out["ok"] = json!(no == 4 && result.is_ok());
        std::fs::write(
            dest.join("lokal.json"),
            serde_json::to_vec_pretty(&out).unwrap(),
        )
        .map_err(|e| e.to_string())?;
        result?;
    }
    Ok(())
}
