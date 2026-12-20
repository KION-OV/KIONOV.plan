//! Interner Prüfstand. Messbelege bleiben lokal.
use super::*;
use crate::kosten::quote;
use std::fmt::Write as _;
fn num(x: Option<f64>) -> String {
    x.map_or_else(String::new, |q| format!("{q:.8}").replace('.', ","))
}
// Nutzereingaben bleiben auch in einer Markdown-Vorschau reiner Text.
fn plain(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '\\' | '[' | ']' | '(' | ')' | '*' | '_' | '`' | '!' | '#' | '|' | '~' => {
                out.push('\\');
                out.push(c)
            }
            c if c.is_control() => out.push(' '),
            _ => out.push(c),
        }
    }
    out
}
pub(super) fn files(q: &RecordSet) -> R<ausgabe::Files> {
    let mut list=String::from("\u{feff}Beobachtung;Rolle;Ort;Messgruppe;Quelle;Beleg;Bauteil;A_X;A_Y;A_Z;B_X;B_Y;B_Z;Bezug;Messwert_mm;Sigma_mm;Modell_mm;Differenz_mm;Ziel_mm;Faktor;Status;Nächster_Schritt;Vor_Ort\r\n");
    for r in q.rows.iter().chain(&q.scales) {
        let o = &r.obs;
        let item = match &o.segment {
            Segment::Element { id, .. } => id.to_string(),
            _ => String::new(),
        };
        let raw = r
            .current
            .map(|loc| {
                loc.into_iter()
                    .flatten()
                    .map(|x| num(Some(x)))
                    .collect::<Vec<_>>()
                    .join(";")
            })
            .unwrap_or_else(|| ";;;;;".into());
        let reference = match &o.segment {
            Segment::Element { .. } => "Projekt m",
            Segment::Points { metric: true, .. } => "Messgruppe m",
            _ => "Bildraum vor Skalierung",
        };
        let _ = writeln!(
            list,
            "{};{};{};{};{};{};{};{};{};{};{};{};{};{};{};{};{};{}\r",
            quote(&o.id),
            o.role.title(),
            quote(&o.location),
            quote(&o.frame),
            o.source.label(),
            quote(&o.evidence),
            item,
            raw,
            reference,
            num(Some(o.measured_mm)),
            num(Some(o.sigma_mm)),
            num(r.predicted_mm),
            num(r.error_mm),
            num(o.role.limit()),
            num(r.factor),
            r.status(),
            quote(r.next()),
            quote(o.verification.as_deref().unwrap_or(""))
        );
    }
    let report=serde_json::to_vec_pretty(&serde_json::json!({"stand":q,"status":q.status(),"bestaetigt":q.approved(),"uebung":q.synthetic,"verfahren":1,"ziel_mm":q.part.role.limit(),"grund":q.count.reason(q.part.role),"hinweis":"Interne Maßkontrolle. Keine baurechtliche oder Fertigungsfreigabe."})).map_err(|e|e.to_string())?;
    let mut md = format!(
        "# Maßkontrolle\n\n{}\n\n**{}**\n\n{}\n\n",
        plain(&q.part.title()),
        q.status(),
        q.count.reason(q.part.role)
    );
    if q.synthetic {
        md.push_str(
            "Die Stichprobe enthält Übungsdaten. Keine Bestätigung eines realen Aufmaßes.\n\n",
        );
    }
    let _=writeln!(md,"{} im Zielbereich. Strecken zur Skalierung – {}. Verwendete oder verworfene Messungen – {}. 95. Perzentil der absoluten Abweichung {}. Größte Abweichung {}.\n",q.count.text(),q.scales.len(),q.count.retired,mm(q.count.p95),mm(q.count.largest));
    if q.approved() {
        let a = q.last.as_ref().unwrap();
        let _ = writeln!(
            md,
            "Interner Vermerk {} vom {} · {}\n\n{}\n\nPrüfsumme `{}`\n",
            a.seq,
            a.date,
            plain(&a.name),
            plain(&a.note),
            a.proof
        );
    }
    md.push_str("## Nachmessungen\n\n");
    let mut todo = 0;
    for r in q.rows.iter().filter(|v| v.unresolved()) {
        let _ = writeln!(
            md,
            "- {} · {} · {} · {}\n  {}",
            plain(&r.obs.id),
            plain(&r.obs.location),
            r.status(),
            mm(r.error_mm),
            r.next()
        );
        todo += 1;
    }
    if todo == 0 {
        md.push_str("Keine offenen Einzelmaße in der ausgewählten Stichprobe.\n");
    }
    let _=writeln!(md,"\nDatenstand `{}`\n\nNur interner Prüfumfang. Die Freigabe zur Fertigung erfolgt je Bauteil durch das zuständige Fachbüro.",q.fingerprint);
    Ok(vec![
        ("Messpunkte.csv".into(), list.into_bytes()),
        ("Pruefstand.json".into(), report),
        ("Kontrolle.md".into(), md.into_bytes()),
    ])
}
