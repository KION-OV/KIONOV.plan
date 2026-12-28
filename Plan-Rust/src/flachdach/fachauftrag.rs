//! KI-10 · Flachdachgefälle im Verzeichnis der Fachaufträge. Der Agent nennt
//! nur, was sich ändert. Daraus entsteht derselbe [`Vorgang`] wie in der
//! Bedienung.
use super::*;
use crate::agent::fachauftraege::{liste, rund, variante, Fachauftrag, Ruecknahme, Vorschau};
use crate::app::Plan;
use crate::trinkwasser::block::auftrag::{
    eintraege as blockzeilen, ergebnis, felder, folgen, herkunft, komma, schema as blockschema, vergleiche, Angaben, Eintrag, Namen,
};
use serde_json::{json, Value};

/// Kennung für einen neuen Eintrag. Die dauerhafte vergibt das Programm.
const NEU: &str = "neu";

pub(crate) static FACHAUFTRAG: Fachauftrag = Fachauftrag {
    name: "flachdachgefaelle",
    titel: "Flachdachgefälle",
    beschreibung: "Gefälledämmung zu den Dachabläufen und Notentwässerung mit Notabläufen oder Notüberläufen setzen. Die Vorschau nennt Dicken, Volumen, Anschlusshöhe und Anstau.",
    anleitung: "Fachauftrag Flachdachgefälle. Lagen in Metern, X nach rechts, Y nach unten, Bauteilmaße in Millimetern, Gefälle in Prozent. „gefaelle“ legt die Gefälledämmung an oder ändert sie, für ein Dach ohne Eintrag sind „gefaelle“ und „mindestdicke“ nötig. „notweg“ setzt einen Notablauf („ablauf“) auf der Dachfläche oder einen Notüberlauf („ueberlauf“) durch die Attika. Für einen neuen ist „id“ gleich „neu“. „ueber“ ist die Unterkante des Einlaufs über der Abdichtung an dieser Stelle, „breite“ beim Notablauf der Durchmesser. Nenne sonst nur, was sich ändert, alles andere bleibt stehen.\n„angaben“ sind Kennwerte mit Quelle, die Schlüssel stehen in „felder“. Bei „gefaelle“ gelten die Schlüssel des Dachs, bei „notweg“ die des Notwegs. Jeder Wert braucht eine Quelle mit „titel“ und „stand“. Werte und Quellen müssen im Auftrag stehen, sonst frage nach. Trage nie übliche Gefälle, Dicken, Anschlusshöhen, Regenspenden oder Abflussleistungen aus dem Gedächtnis ein.\nAbläufe, Attika und Umriss gehören zum Dachmodell und ändern sich hier nicht. Genau ein Vorgang je Antwort. Keine Aussage zu Tragfähigkeit, Nachweis oder Freigabe.",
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
    Gefaelle { dach: String, gefaelle: Option<f64>, mindestdicke: Option<f64>, angaben: Option<Angaben> },
    Notweg {
        dach: String,
        id: String,
        name: Option<String>,
        art: Option<Wegart>,
        ort: Option<Pt>,
        breite: Option<f64>,
        hoehe: Option<f64>,
        ueber: Option<f64>,
        angaben: Option<Angaben>,
    },
    NotwegEntfernen { dach: String, id: String },
    Entfernen { dach: String },
}

fn fehlt(was: &str) -> String {
    format!("Im Auftrag fehlt: {was}. Bitte ergänzen.")
}

impl Auftrag {
    fn aus_json(text: &str) -> R<Self> {
        serde_json::from_str(text).map_err(|e| format!("Auftrag zum Flachdachgefälle unlesbar: {e}"))
    }
    fn quellen(&self) -> Vec<String> {
        match self {
            Self::Gefaelle { angaben: Some(a), .. } | Self::Notweg { angaben: Some(a), .. } => a.quellen(),
            _ => Vec::new(),
        }
    }
    /// Fachoperation mit den vollständigen Angaben aus Bestand und Auftrag.
    fn vorgang(self, b: &Book) -> R<Vorgang> {
        Ok(match self {
            Self::Gefaelle { dach, gefaelle, mindestdicke, angaben } => {
                super::dach(b, &dach)?;
                let alt = finden(b, &dach);
                if gefaelle.is_none() && mindestdicke.is_none() && angaben.is_none() {
                    return Err(fehlt("Gefälle, Mindestdicke oder eine Angabe mit Quelle"));
                }
                let leer = Block::default();
                let block = alt.map_or(&leer, |g| &g.angaben);
                let angaben = match angaben {
                    Some(a) => a.ergaenzen(block, &DACH, &Namen::default(), "Flachdach")?,
                    None => block.clone(),
                };
                Vorgang::Gefaelle {
                    gefaelle: gefaelle.or(alt.map(|g| g.gefaelle)).ok_or_else(|| fehlt("Gefälle"))?,
                    mindestdicke: mindestdicke.or(alt.map(|g| g.mindestdicke)).ok_or_else(|| fehlt("Mindestdicke am Ablauf"))?,
                    dach,
                    angaben,
                }
            }
            Self::Notweg { dach, id, name, art, ort, breite, hoehe, ueber, angaben } => {
                let d = super::dach(b, &dach)?;
                let alt = finden(b, &dach).and_then(|g| g.notwege.iter().find(|w| w.id == id));
                if id != NEU && alt.is_none() {
                    return Err("Diesen Notweg gibt es nicht.".into());
                }
                let art = art.or(alt.map(|w| w.art)).ok_or_else(|| fehlt("Art des Notwegs"))?;
                let hoehe = match art {
                    Wegart::Ablauf => 0.,
                    Wegart::Ueberlauf => hoehe.or(alt.map(|w| w.hoehe).filter(|h| *h > 0.)).ok_or_else(|| fehlt("Höhe der Öffnung"))?,
                };
                let leer = Block::default();
                let block = alt.map_or(&leer, |w| &w.angaben);
                let angaben = match angaben {
                    Some(a) => a.ergaenzen(block, &WEG, &Namen::default(), name.as_deref().unwrap_or("Notweg"))?,
                    None => block.clone(),
                };
                let notweg = Notweg {
                    id: alt.map(|w| w.id.clone()).unwrap_or_default(),
                    name: name.or(alt.map(|w| w.name.clone())).unwrap_or_default(),
                    art,
                    ort: ort.or(alt.map(|w| w.ort)).ok_or_else(|| fehlt("Lage des Notwegs"))?,
                    breite: breite.or(alt.map(|w| w.breite)).ok_or_else(|| fehlt("Breite oder Durchmesser"))?,
                    hoehe,
                    ueber: ueber.or(alt.map(|w| w.ueber)).ok_or_else(|| fehlt("Höhe über der Abdichtung"))?,
                    angaben,
                };
                Vorgang::Notweg { dach: d.id.clone(), notweg }
            }
            Self::NotwegEntfernen { dach, id } => Vorgang::NotwegEntfernen { dach, id },
            Self::Entfernen { dach } => Vorgang::Entfernen { dach },
        })
    }
}

fn schema() -> Value {
    let (zahl, text) = (json!({"type": "number"}), json!({"type": "string"}));
    let ort = json!({"type": "object", "additionalProperties": false, "required": ["x", "y"], "properties": {"x": zahl, "y": zahl}});
    let v = |wert: &str, noetig: &[&str], felder: Value| variante("vorgang", wert, noetig, felder);
    json!({"anyOf": [
        v("gefaelle", &["dach"], json!({"dach": text, "gefaelle": zahl, "mindestdicke": zahl, "angaben": blockschema(&DACH)})),
        v("notweg", &["dach", "id"], json!({
            "dach": text, "id": text, "name": text,
            "art": {"type": "string", "enum": ["ablauf", "ueberlauf"]},
            "ort": ort, "breite": zahl, "hoehe": zahl, "ueber": zahl,
            "angaben": blockschema(&WEG)})),
        v("notweg_entfernen", &["dach", "id"], json!({"dach": text, "id": text})),
        v("entfernen", &["dach"], json!({"dach": text})),
    ]})
}

/// Flache Dächer mit Umriss, Abläufen, Gefälle und Notwegen. Quellen bleiben
/// auf dem Rechner.
fn auszug(p: &Plan) -> R<Value> {
    let b = &p.book;
    if daecher(b).is_empty() {
        return Err("Im Projekt gibt es noch kein Dach.".into());
    }
    let werte = |b: &Block| -> Value { b.angaben.iter().map(|(k, a)| (k.clone(), json!(a.wert))).collect::<serde_json::Map<_, _>>().into() };
    let punkt = |q: Pt| json!([rund(q.x), rund(q.y)]);
    let mut offen: Vec<Value> = Vec::new();
    let mut dachliste = Vec::new();
    for d in daecher(b).iter().filter(|d| d.dachtyp().flach) {
        let ablaeufe = d.ablaeufe.iter().map(|a| json!({"name": a.name, "ort": punkt(a.ort)}));
        let mut v = json!({
            "dach": d.id, "name": d.name, "umriss": d.umriss.iter().map(|q| punkt(*q)).collect::<Vec<_>>(),
            "attika": d.attika.is_some(), "ablaeufe": liste(ablaeufe, 500),
        });
        if let Some(g) = finden(b, &d.id) {
            let wege = g.notwege.iter().map(|w| {
                json!({"id": w.id, "name": w.name, "art": w.art, "ort": punkt(w.ort), "breite": w.breite,
                    "hoehe": w.hoehe, "ueber": w.ueber, "werte": werte(&w.angaben)})
            });
            v["gefaelle"] = json!(g.gefaelle);
            v["mindestdicke"] = json!(g.mindestdicke);
            v["werte"] = werte(&g.angaben);
            v["notwege"] = liste(wege, 1100);
            match auswerten(b, g) {
                Ok(e) => {
                    let texte = e.meldungen.iter().filter(|m| m.stufe != crate::trinkwasser::block::Stufe::Hinweis);
                    offen.extend(texte.map(|m| json!(m.text)));
                }
                Err(e) => offen.push(json!(e)),
            }
        }
        dachliste.push(v);
    }
    Ok(json!({
        "felder": {"gefaelle": felder(&DACH), "notweg": felder(&WEG)},
        "daecher": liste(dachliste, 2800),
        "offen": liste(offen, 500),
    }))
}

/// Alle Angaben eines Dachs einzeln, zum Vergleich vorher und nachher.
fn eintraege(b: &Book, id: &str) -> Vec<Eintrag> {
    let mut out = Vec::new();
    let Some(g) = finden(b, id) else { return out };
    out.push(("gefaelle".into(), "Gefälle je Dachfläche".into(), format!("{} %", komma(g.gefaelle))));
    out.push(("dicke".into(), "Mindestdicke am Ablauf".into(), format!("{} mm", komma(g.mindestdicke))));
    out.extend(blockzeilen(&g.angaben, &DACH, &Namen::default(), "Flachdach"));
    for w in &g.notwege {
        out.push((format!("notweg/{}", w.id), w.name.clone(), format!("{} · {}", w.art.name(), ansicht::wegtext(w))));
        for (k, t, wert) in blockzeilen(&w.angaben, &WEG, &Namen::default(), &w.name) {
            out.push((format!("{}/{k}", w.id), t, wert));
        }
    }
    out
}

fn vorschau(p: &Plan, text: &str) -> R<Vorschau> {
    let auftrag = Auftrag::aus_json(text)?;
    let quellen = auftrag.quellen();
    let vorgang = auftrag.vorgang(&p.book)?;
    let w = p.flachdach_pruefen(&vorgang)?;
    let id = vorgang.dach();
    let mut v = Vorschau::default();
    v.betroffen.push(super::dach(&p.book, id)?.name.clone());
    vergleiche(&mut v, &eintraege(&p.book, id), &eintraege(&w.book, id));
    let alt = finden(&p.book, id).and_then(|g| auswerten(&p.book, g).ok());
    let neu = w.ergebnis.as_ref();
    let mut zeige = |name: &str, f: &dyn Fn(&Ergebnis) -> Option<f64>, einheit: &str| {
        ergebnis(&mut v, name, (alt.as_ref().and_then(f), neu.and_then(f)), einheit);
    };
    zeige("Größte Dämmdicke", &|e| Some(e.stand.keil.groesste * 1000.), "mm");
    zeige("Dämmung", &|e| Some(e.stand.keil.volumen), "m³");
    zeige("Anschlusshöhe über Belag", &|e| e.anschluss.map(|a| a * 1000.), "mm");
    zeige("Anstau am Ablauf", &|e| e.anstau().map(|a| a.0 * 1000.), "mm");
    zeige("Wasser bis zum Überlauf", &|e| e.anstau().map(|a| a.1), "m³");
    folgen(&mut v, "Flachdachgefälle", alt.as_ref().map(|e| e.meldungen.as_slice()), neu.map(|e| e.meldungen.as_slice()));
    herkunft(&mut v, &quellen);
    Ok(v)
}

fn ausfuehren(p: &mut Plan, text: &str) -> R<String> {
    let vorgang = Auftrag::aus_json(text)?.vorgang(&p.book)?;
    p.flachdach_setzen(&vorgang)
}
