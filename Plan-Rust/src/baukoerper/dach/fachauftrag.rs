//! KI-10 · Wände unter dem Dach im Verzeichnis der Fachaufträge. Der Agent
//! nennt nur, was sich ändert. Ausgeführt wird dieselbe Fachoperation wie im
//! Rechtsklickmenü.
use super::giebel::{Giebelart, Giebeloeffnung, STURZ};
use super::vorgang::Dachwechsel;
use super::*;
use crate::agent::fachauftraege::{liste, rund, variante, zeile, Fachauftrag, Ruecknahme, Vorschau, LISTE_BYTES};
use crate::app::Plan;
use serde_json::{json, Value};

/// Kennung für eine neue Öffnung. Die dauerhafte vergibt das Programm.
const NEU: &str = "neu";

pub(crate) static FACHAUFTRAG: Fachauftrag = Fachauftrag {
    name: "dachwaende",
    titel: "Wände unter dem Dach",
    beschreibung: "Außen- und Innenwände bis zur Dachunterseite führen, Fenster und Öffnungen im Giebel setzen, ändern oder entfernen. Die Vorschau nennt Maße und Wandvolumen.",
    anleitung: "Fachauftrag Wände unter dem Dach. Längen in Metern. „mitte“ zählt ab Wandanfang entlang der Wand, „unten“ ist die Unterkante über dem Fertigfußboden des Geschosses. Die Lage der Wände steht in „daten“ mit X nach rechts und Y nach unten.\n„giebelfenster“ setzt oder ändert eine Öffnung über der Wandkrone. Für eine neue ist „id“ gleich „neu“, dann sind „mitte“, „unten“, „breite“ und „hoehe“ nötig. Sonst nenne nur, was sich ändert. „art“ ist „fenster“ oder „oeffnung“. Die Öffnung muss samt „sturz“ zwischen „beginn“ und Dachunterseite liegen. „hoechste“ gilt nur an der höchsten Stelle der Wand, zu den Seiten fällt das Dach ab. „sturz“ ist ein Entwurfsmaß und keine Bemessung.\n„waende_fuehren“ führt alle Wände unter dem Dach bis zu dessen Unterseite. Genau ein Vorgang je Antwort. Fehlt ein Maß, frage nach. Keine Aussage zu Tragfähigkeit, Nachweis oder Freigabe.",
    schema,
    auszug,
    vorschau,
    ausfuehren,
    stand: None,
    ruecknahme: Ruecknahme::Verlauf,
};

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "snake_case", tag = "vorgang", deny_unknown_fields)]
enum Auftrag {
    Giebelfenster {
        dach: String,
        wand: u32,
        id: String,
        name: Option<String>,
        art: Option<Giebelart>,
        mitte: Option<f64>,
        unten: Option<f64>,
        breite: Option<f64>,
        hoehe: Option<f64>,
        sturz: Option<f64>,
    },
    GiebelEntfernen { dach: String, id: String },
    WaendeFuehren { dach: String },
}
impl Auftrag {
    fn aus_json(text: &str) -> R<Self> {
        serde_json::from_str(text).map_err(|e| format!("Auftrag zu den Wänden unter dem Dach unlesbar: {e}"))
    }
    fn dach(&self) -> &str {
        match self {
            Self::Giebelfenster { dach, .. } | Self::GiebelEntfernen { dach, .. } | Self::WaendeFuehren { dach } => dach,
        }
    }
    /// Geprüfter Wechsel, noch nicht übernommen.
    fn wechsel(self, p: &Plan) -> R<Dachwechsel> {
        let fehlt = |was: &str| format!("Im Auftrag fehlt: {was}. Bitte ergänzen.");
        match self {
            Self::Giebelfenster { dach, wand, id, name, art, mitte, unten, breite, hoehe, sturz } => {
                let alt = giebel::alle(&p.book).iter().find(|o| o.id == id && o.dach == dach);
                if id != NEU && alt.is_none() {
                    return Err("Diese Giebelöffnung gibt es nicht.".into());
                }
                let mass = |neu: Option<f64>, alt: Option<f64>, was: &str| neu.or(alt).ok_or_else(|| fehlt(was));
                let oeffnung = Giebeloeffnung {
                    id: alt.map(|o| o.id.clone()).unwrap_or_default(),
                    dach: dach.clone(),
                    wand,
                    name: name.or(alt.map(|o| o.name.clone())).unwrap_or_default(),
                    art: art.or(alt.map(|o| o.art)).unwrap_or_default(),
                    mitte: mass(mitte, alt.map(|o| o.mitte), "Mitte der Öffnung")?,
                    unten: mass(unten, alt.map(|o| o.unten), "Unterkante der Öffnung")?,
                    breite: mass(breite, alt.map(|o| o.breite), "Breite der Öffnung")?,
                    hoehe: mass(hoehe, alt.map(|o| o.hoehe), "Höhe der Öffnung")?,
                    sturz: sturz.or(alt.map(|o| o.sturz)).unwrap_or(STURZ),
                };
                p.dach_pruefen(Aenderung::Giebel { dach, oeffnung })
            }
            Self::GiebelEntfernen { dach, id } => p.dach_pruefen(Aenderung::GiebelEntfernen { dach, id }),
            Self::WaendeFuehren { dach } => {
                let w = p.dach_waende_pruefen(&dach)?;
                if w.book == p.book { Err("Alle Wände unter diesem Dach sind schon angeschlossen.".into()) } else { Ok(w) }
            }
        }
    }
}

fn schema() -> Value {
    let (zahl, text) = (json!({"type": "number"}), json!({"type": "string"}));
    let v = |wert: &str, noetig: &[&str], felder: Value| variante("vorgang", wert, noetig, felder);
    json!({"anyOf": [
        v("giebelfenster", &["dach", "wand", "id"], json!({
            "dach": text, "wand": {"type": "integer"}, "id": text, "name": text,
            "art": {"type": "string", "enum": ["fenster", "oeffnung"]},
            "mitte": zahl, "unten": zahl, "breite": zahl, "hoehe": zahl, "sturz": zahl})),
        v("giebel_entfernen", &["dach", "id"], json!({"dach": text, "id": text})),
        v("waende_fuehren", &["dach"], json!({"dach": text})),
    ]})
}

/// Dächer mit ihren geführten Wänden und den vorhandenen Öffnungen.
fn auszug(p: &Plan) -> R<Value> {
    let b = &p.book;
    if daecher(b).is_empty() {
        return Err("Im Projekt gibt es noch kein Dach.".into());
    }
    let punkt = |q: Pt| json!([rund(q.x), rund(q.y)]);
    let koepfe = wand::koepfe(&p.doc, b);
    let waende = koepfe.iter().map(|k| {
        let ende = b.plan(&p.doc, k.wand).items.iter().find(|w| w.id == k.wand).map_or(k.achse.0, |w| w.b);
        let beginn = k.ganz().iter().map(|t| t.unten).fold(f64::MIN, f64::max);
        json!({"wand": k.wand, "dach": k.dach, "innen": k.innen, "von": punkt(k.achse.0), "bis": punkt(ende),
            "beginn": rund(beginn), "hoechste": rund(k.hoechste())})
    });
    let oeffnungen = giebel::alle(b).iter().map(|o| {
        json!({"id": o.id, "dach": o.dach, "wand": o.wand, "name": o.name, "art": o.art, "mitte": rund(o.mitte),
            "unten": rund(o.unten), "breite": rund(o.breite), "hoehe": rund(o.hoehe), "sturz": rund(o.sturz)})
    });
    Ok(json!({
        "daecher": liste(daecher(b).iter().map(|d| json!({"dach": d.id, "name": d.name, "waende_gefuehrt": d.waende})), 500),
        "waende": liste(waende, LISTE_BYTES),
        "oeffnungen": liste(oeffnungen, 1200),
    }))
}

/// Öffnungen und Wandanschlüsse eines Dachs als Zeilen (Schlüssel, Titel,
/// Wert).
fn eintraege(p: &Plan, b: &Book, d: &Dach) -> Vec<(String, String, String)> {
    let komma = |s: String| s.replace('.', ",");
    let mut out = Vec::new();
    for o in giebel::alle(b).iter().filter(|o| o.dach == d.id) {
        let masse = komma(format!("{:.2} × {:.2} m", o.breite, o.hoehe));
        let lage = komma(format!("Mitte bei {:.2} m, Unterkante {:.2} m, Sturz {:.2} m", o.mitte, o.unten, o.sturz));
        out.push((format!("oeffnung/{}", o.name), o.name.clone(), format!("{} · {masse} · {lage}", o.art.titel())));
    }
    for k in wand::koepfe(&p.doc, b).iter().filter(|k| k.dach == d.id) {
        let art = if k.innen { "Innenwand" } else { "Außenwand" };
        out.push((format!("wand/{}", k.wand), format!("{art} #{} bis zum Dach", k.wand), komma(format!("{:.3} m³", k.volumen()))));
    }
    for (id, f) in &b.volumes.forms.0 {
        if f.head.as_ref().is_some_and(|h| d.flaechen.contains(&h.roof)) {
            out.push((format!("form/{id}"), format!("Innenwand #{id} bis zum Dach"), "angeschlossen".into()));
        }
    }
    out
}

fn vorschau(p: &Plan, text: &str) -> R<Vorschau> {
    let auftrag = Auftrag::aus_json(text)?;
    let d = daecher(&p.book).iter().find(|d| d.id == auftrag.dach()).ok_or("Das Dach fehlt.")?;
    let mut v = Vorschau::default();
    v.betroffen.push(d.name.clone());
    match &auftrag {
        Auftrag::Giebelfenster { wand, id, sturz, .. } => {
            v.betroffen.push(format!("Wand #{wand}"));
            if id == NEU && sturz.is_none() {
                v.unsicher.push(format!("Sturzhöhe {STURZ:.2} m angenommen, nicht bemessen").replace('.', ","));
            }
        }
        Auftrag::GiebelEntfernen { .. } => {}
        Auftrag::WaendeFuehren { .. } => v.unsicher.push("Betrifft alle Wände unter diesem Dach".into()),
    }
    let w = auftrag.wechsel(p)?;
    let (alt, neu) = (eintraege(p, &p.book, d), eintraege(p, &w.book, d));
    for (k, titel, wert) in &neu {
        let vorher = alt.iter().find(|x| x.0 == *k).map(|x| x.2.clone());
        if vorher.as_ref() != Some(wert) {
            v.aenderungen.push(zeile(titel.clone(), vorher, Some(wert.clone())));
        }
    }
    for (_, titel, wert) in alt.iter().filter(|x| !neu.iter().any(|y| y.0 == x.0)) {
        v.aenderungen.push(zeile(titel.clone(), Some(wert.clone()), None));
    }
    Ok(v)
}

fn ausfuehren(p: &mut Plan, text: &str) -> R<String> {
    let w = Auftrag::aus_json(text)?.wechsel(p)?;
    p.dach_uebernehmen(w)
}
