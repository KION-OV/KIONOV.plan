//! Auskunft zum Ausgabeumfang im Verzeichnis der Fachaufträge. Der KI-Agent
//! nennt denselben Umfang wie das Fenster. Dateien schreibt immer eine Person.
use super::umfang::Zahlen;
use super::{Format, R};
use crate::agent::fachauftraege::{variante, zeile, Fachauftrag, Ruecknahme, Vorschau};
use crate::app::Plan;
use serde_json::{json, Value};

pub(crate) static FACHAUFTRAG: Fachauftrag = Fachauftrag {
    name: "ausgabeumfang",
    titel: "Ausgabeformate",
    beschreibung: "Auskunft, wofür PDF, DXF, SVG, XLSX, CSV, glTF und OBJ taugen, was sie aus diesem Projekt enthalten und was fehlt.",
    anleitung: "Fachauftrag Ausgabeformate. „auskunft“ nennt zu einem Format den Umfang für dieses Projekt und ändert nichts. „format“ ist pdf, dxf, svg, xlsx, csv, gltf, obj oder dwg. DWG ist gesperrt, weil eine lizenzierte Schnittstelle fehlt. Nenne dann DXF als Weg. Dateien schreibt eine Person im Fenster „Ausgeben“. Für den Austausch mit Bauteildaten verweise auf IFC.",
    schema,
    auszug: |p| {
        let z = Zahlen::aus(&p.doc, &p.book);
        Ok(json!({"geschosse": z.geschosse, "waende": z.waende, "raeume": z.raeume, "achsen": z.achsen,
            "im_grundriss_nicht_enthalten": z.plan_fehlt, "im_modell_vereinfacht": z.modell_fehlt}))
    },
    vorschau,
    ausfuehren: |_, t| lesen(t).and(Err("Die Auskunft ändert nichts. Dateien schreibt eine Person im Fenster „Ausgeben“.".into())),
    stand: None,
    ruecknahme: Ruecknahme::Verlauf,
};

fn schluessel(f: Format) -> String {
    f.name().to_lowercase()
}
fn schema() -> Value {
    let formate = json!({"type": "string", "enum": Format::ALLE.map(schluessel)});
    json!({"anyOf": [variante("auftrag", "auskunft", &["format"], json!({"format": formate}))]})
}
fn lesen(text: &str) -> R<Format> {
    let v: Value = serde_json::from_str(text).map_err(|e| format!("Auftrag zur Ausgabe unlesbar: {e}"))?;
    let o = v.as_object().filter(|o| o.len() == 2 && o.get("auftrag") == Some(&json!("auskunft")));
    let name = o.and_then(|o| o.get("format")).and_then(Value::as_str).ok_or("Auftrag zur Ausgabe unlesbar.")?;
    Format::ALLE.into_iter().find(|f| schluessel(*f) == name).ok_or_else(|| format!("Das Format „{name}“ gibt es nicht."))
}
fn vorschau(p: &Plan, text: &str) -> R<Vorschau> {
    let f = lesen(text)?;
    let u = f.umfang(&Zahlen::aus(&p.doc, &p.book));
    let mut v = Vorschau { betroffen: vec![f.name().into()], auskunft: true, ..Default::default() };
    v.aenderungen.push(zeile("Wofür", None, Some(u.wofuer.into())));
    if let Some(g) = u.gesperrt {
        v.unsicher.push(g.into());
        return Ok(v);
    }
    v.aenderungen.push(zeile("Enthalten", None, Some(u.enthalten)));
    v.aenderungen.push(zeile("Fehlt", None, Some(u.fehlt.join(", "))));
    v.aenderungen.extend(u.hinweise.into_iter().map(|h| zeile("Hinweis", None, Some(h.into()))));
    Ok(v)
}
