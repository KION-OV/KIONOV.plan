//! Ausgangswerte und aktueller Stand eines ausgewählten Elements.
//! Keine Ausführungsfreigabe. Andere Bauteile werden nicht mitexportiert.
use super::status::Reading;
use super::*;
use crate::{ausgabe::Files, kosten::quote};
pub(super) fn values(p: &Plan, id: u32) -> R<Vec<Basis>> {
    let doc = p.book.plan(&p.doc, id);
    let i = find(doc, id).ok_or("Bitte eine Wand, eine Öffnung oder eine Strecke wählen.")?;
    let item = Instance::from_item(i, doc, &p.book);
    let fields = Property::properties(i.kind);
    if fields.is_empty() {
        return Err("Für diesen Bauteiltyp gibt es hier noch keine Quellen.".into());
    }
    fields
        .iter()
        .map(|&field| item.basis(field).ok_or(BAD.into()))
        .collect()
}
fn row(result: &mut String, columns: &[&str]) {
    result.push_str(
        &columns
            .iter()
            .map(|s| quote(s))
            .collect::<Vec<_>>()
            .join(";"),
    );
    result.push_str("\r\n")
}
pub(super) fn files(p: &Plan, id: u32) -> R<Files> {
    let b = &p.book;
    b.sources.validate()?;
    let data = values(p, id)?;
    let key = &data[0].subject;
    let label = b.level_name(b.level(id));
    let mut list=String::from("\u{feff}Nr;Kennung;Geschoss;Bauteil;Eigenschaft;Plan;Herkunft;Angabe;Veraltet;Prüfhinweis;Beleg;Feldbuch;Messwert_mm;Unsicherheit_mm;Quelle;Details\r\n");
    let mut history=String::from("\u{feff}Beleg;Vorgänger;Kennung;Eigenschaft;Plan_zur_Aufnahme;Aussage;Grund;Details;Stand_noch_gleich;Prüfsumme\r\n");
    for q in &data {
        let r = Reading::new(q, b.sources.latest(q));
        let o = q.observation.as_deref();
        row(
            &mut list,
            &[
                &id.to_string(),
                &key.key,
                &label,
                crate::app::name(key.kind),
                q.name(),
                &q.value.show(),
                r.state.label(),
                &r.source,
                if r.stale { "Ja" } else { "Nein" },
                &r.warning,
                &r.last.map_or_else(String::new, |e| e.seq.to_string()),
                o.map_or("", |x| x.id.as_str()),
                &o.map_or_else(String::new, |x| decimal(x.measured_mm, 3)),
                &o.map_or_else(String::new, |x| decimal(x.sigma_mm, 3)),
                o.map_or("", |x| x.evidence.as_str()),
                &r.info(),
            ],
        );
    }
    let entries: Vec<_> = b
        .sources
        .0
        .iter()
        .filter(|e| &e.basis.subject == key)
        .collect();
    for x in &entries {
        let equal = data.iter().any(|b| b == &x.basis);
        row(
            &mut history,
            &[
                &x.seq.to_string(),
                &x.prior.map_or_else(String::new, |n| n.to_string()),
                &key.key,
                x.basis.name(),
                &x.basis.value.show(),
                x.action.label(),
                &x.note,
                &x.action.description(&x.basis),
                if equal { "Ja" } else { "Nein" },
                &x.digest,
            ],
        )
    }
    let report = serde_json::json!({"version":1,"zweck":"Bauteilquellen, kein Freigabenachweis","ort_um":"Ax, Ay, Bx, By, Unterkante über dem Projektnullpunkt","bauteil":key,"geschoss":label,"werte":data,"verlauf":entries});
    let raw = serde_json::to_vec_pretty(&report).map_err(|e| e.to_string())?;
    Ok(vec![
        ("Eigenschaften.csv".into(), list.into_bytes()),
        ("Verlauf.csv".into(), history.into_bytes()),
        ("Belege.json".into(), raw),
    ])
}
