//! KI-10 · Warmwasser und Zirkulation im Verzeichnis der Fachaufträge, SAN-02
//! und SAN-03. Ausgeführt wird der unveränderte [`Vorgang`] des Trinkwassers.
use super::super::block::auftrag::{
    auswahl, bestand, eintraege, ergebnis, felder, folgen, herkunft, schema as blockschema,
    vergleiche, Angaben, Eintrag, Namen,
};
use super::super::{kreis, netz::Strecke, Vorgang};
use super::*;
use crate::agent::fachauftraege::{liste, variante, Fachauftrag, Ruecknahme, Vorschau};
use crate::app::Plan;
use crate::netze::trinkwasser::straenge;
use serde_json::{json, Value};

pub(crate) static FACHAUFTRAG: Fachauftrag = Fachauftrag {
    name: "warmwasser",
    titel: "Warmwasser und Zirkulation",
    beschreibung: "Temperaturen, Erwärmer, Zapfungen je Nutzungseinheit und die Zirkulation mit Quelle eintragen. Die Vorschau nennt, was danach noch offen ist.",
    anleitung: "Fachauftrag Warmwasser und Zirkulation. „warmwasser“ gilt für den ganzen Strang, „nutzungseinheit“ für eine Wohnung oder Einheit mit ihren Zapfungen eines Tages, „zirkulation“ für den Kreis, „zirkulationsstrecke“ für die Abweichung einer Strecke. Schlüssel, Namen und Einheiten stehen in „felder“, mögliche Einträge in „auswahl“.\nNenne in „angabe“ nur, was sich ändert. Alles andere bleibt stehen. „werte“ sind Kennwerte mit Quelle, „wahl“ sind Auswahlen, „entfernen“ nennt Schlüssel, die entfallen. „zeilen“ ersetzt alle Zapfungen, „beginn“ ist die Uhrzeit in Stunden, 7,5 heißt 7:30 Uhr. „bezug“ ersetzt alle Zuordnungen: bei der Nutzungseinheit Entnahmestellen, bei der Zirkulation Strecken mit Rücklauf, jeweils als Text.\nJeder Wert braucht eine Quelle mit „titel“ und „stand“. Werte und Quellen müssen im Auftrag stehen, sonst frage nach. Trage nie übliche Werte aus dem Gedächtnis ein. Genau ein Vorgang je Antwort. Keine Aussage zu Hygiene, Bemessung oder Freigabe.",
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
    Warmwasser {
        strang: u16,
        angabe: Angaben,
    },
    Nutzungseinheit {
        strang: u16,
        name: String,
        angabe: Angaben,
    },
    NutzungseinheitEntfernen {
        strang: u16,
        name: String,
    },
    Zirkulation {
        strang: u16,
        angabe: Angaben,
    },
    Zirkulationsstrecke {
        strang: u16,
        strecke: u32,
        angabe: Angaben,
    },
}
impl Auftrag {
    fn aus_json(text: &str) -> R<Self> {
        serde_json::from_str(text).map_err(|e| format!("Auftrag zum Warmwasser unlesbar: {e}"))
    }
    fn strang(&self) -> u16 {
        match self {
            Self::Warmwasser { strang, .. }
            | Self::Nutzungseinheit { strang, .. }
            | Self::NutzungseinheitEntfernen { strang, .. }
            | Self::Zirkulation { strang, .. }
            | Self::Zirkulationsstrecke { strang, .. } => *strang,
        }
    }
    fn quellen(&self) -> Vec<String> {
        match self {
            Self::Warmwasser { angabe, .. }
            | Self::Nutzungseinheit { angabe, .. }
            | Self::Zirkulation { angabe, .. }
            | Self::Zirkulationsstrecke { angabe, .. } => angabe.quellen(),
            Self::NutzungseinheitEntfernen { .. } => Vec::new(),
        }
    }
    /// Fachoperation mit dem vollständigen Block aus Bestand und Auftrag.
    fn vorgang(&self, p: &Plan, n: &Netz) -> R<Vorgang> {
        let k = &p.book.trinkwasser;
        let leer = Warm::default();
        let w = k.warm.get(&n.strang).unwrap_or(&leer);
        let frei = Block::default();
        let strang = n.strang;
        Ok(match self {
            Self::Warmwasser { angabe, .. } => {
                let was = "Warmwasser";
                let angabe = angabe.ergaenzen(&w.wasser, &WASSER, &wassernamen(), was)?;
                Vorgang::Warmwasser { strang, angabe }
            }
            Self::Nutzungseinheit { name, angabe, .. } => {
                let alt = w.einheiten.get(name).unwrap_or(&frei);
                let angabe = angabe.ergaenzen(alt, &EINHEIT, &einheitnamen(n), name)?;
                Vorgang::Nutzungseinheit {
                    strang,
                    name: name.clone(),
                    angabe: Some(angabe),
                }
            }
            Self::NutzungseinheitEntfernen { name, .. } => Vorgang::Nutzungseinheit {
                strang,
                name: name.clone(),
                angabe: None,
            },
            Self::Zirkulation { angabe, .. } => {
                let namen = kreisnamen(k, n);
                let angabe = angabe.ergaenzen(&w.kreis, &kreis::KREIS, &namen, "Zirkulation")?;
                Vorgang::Zirkulation { strang, angabe }
            }
            Self::Zirkulationsstrecke {
                strecke, angabe, ..
            } => {
                let alt = w.strecken.get(strecke).unwrap_or(&frei);
                let was = format!("Strecke {strecke}");
                let angabe = angabe.ergaenzen(alt, &kreis::STRECKE, &kreisnamen(k, n), &was)?;
                Vorgang::Zirkulationsstrecke {
                    strang,
                    strecke: *strecke,
                    angabe,
                }
            }
        })
    }
}

fn wassernamen() -> Namen {
    Namen {
        wahl: vec![auswahl("art", &ARTEN)],
        ..Default::default()
    }
}
fn einheitnamen(n: &Netz) -> Namen {
    let stellen = n.punkte.iter().filter(|p| p.1.art == Punktart::Entnahme);
    Namen {
        bezug: stellen
            .map(|(id, p)| (id.to_string(), format!("{id} {}", p.name)))
            .collect(),
        ..wassernamen()
    }
}
fn kreisnamen(k: &Kennwerte, n: &Netz) -> Namen {
    let rohre = k.rohre.iter();
    let rohre = rohre.map(|(id, r)| (id.clone(), format!("{id} ({})", r.bezeichnung)));
    let name = |id: &u32, s: &Strecke| (id.to_string(), format!("{id} ({}–{})", s.von, s.nach));
    Namen {
        wahl: vec![("rohr", rohre.collect())],
        bezug: n.strecken.iter().map(|(id, s)| name(id, s)).collect(),
    }
}
fn alles(w: &Warm, k: &Kennwerte, n: &Netz) -> Vec<Eintrag> {
    let mut out = eintraege(&w.wasser, &WASSER, &wassernamen(), "Warmwasser");
    for (name, b) in &w.einheiten {
        out.extend(eintraege(b, &EINHEIT, &einheitnamen(n), name));
    }
    let namen = kreisnamen(k, n);
    out.extend(eintraege(&w.kreis, &kreis::KREIS, &namen, "Zirkulation"));
    for (id, b) in &w.strecken {
        let was = format!("Strecke {id}");
        out.extend(eintraege(b, &kreis::STRECKE, &namen, &was));
    }
    out
}

fn schema() -> Value {
    let (nr, text) = (json!({"type": "integer"}), json!({"type": "string"}));
    let v = |wert: &str, noetig: &[&str], felder: Value| variante("vorgang", wert, noetig, felder);
    json!({"anyOf": [
        v("warmwasser", &["strang", "angabe"],
            json!({"strang": nr, "angabe": blockschema(&WASSER)})),
        v("nutzungseinheit", &["strang", "name", "angabe"],
            json!({"strang": nr, "name": text, "angabe": blockschema(&EINHEIT)})),
        v("nutzungseinheit_entfernen", &["strang", "name"],
            json!({"strang": nr, "name": text})),
        v("zirkulation", &["strang", "angabe"],
            json!({"strang": nr, "angabe": blockschema(&kreis::KREIS)})),
        v("zirkulationsstrecke", &["strang", "strecke", "angabe"],
            json!({"strang": nr, "strecke": nr, "angabe": blockschema(&kreis::STRECKE)})),
    ]})
}

/// Entnahmestellen, Strecken, eingetragene Werte und offene Angaben. Quellen
/// bleiben auf dem Rechner.
fn auszug(p: &Plan) -> R<Value> {
    let netze = straenge(&p.doc, &p.book);
    if netze.is_empty() {
        return Err("Im Leitungsnetz gibt es noch kein Trinkwasser.".into());
    }
    let k = &p.book.trinkwasser;
    let stellen = netze.iter().flat_map(|(nr, n)| {
        let stellen = n.punkte.iter().filter(|q| q.1.art == Punktart::Entnahme);
        stellen.map(move |(id, q)| json!({"strang": nr, "entnahme": id, "name": q.name}))
    });
    let strecken = netze.iter().flat_map(|(nr, n)| {
        let strecken = n.strecken.iter();
        strecken.map(move |(id, s)| json!([nr, id, s.von, s.nach]))
    });
    let eingetragen = k.warm.iter().flat_map(|(nr, w)| {
        let mut out = Vec::new();
        let mut fuege = |vorgang: &str, name: Value, b: &Block| {
            if !b.is_empty() {
                out.push(json!({"strang": nr, "vorgang": vorgang, "name": name,
                    "angabe": bestand(b)}));
            }
        };
        fuege("warmwasser", Value::Null, &w.wasser);
        for (name, b) in &w.einheiten {
            fuege("nutzungseinheit", json!(name), b);
        }
        fuege("zirkulation", Value::Null, &w.kreis);
        for (id, b) in &w.strecken {
            fuege("zirkulationsstrecke", json!(id), b);
        }
        out
    });
    let mut offen: Vec<String> = Vec::new();
    for n in netze.values() {
        let (warm, kreis) = lage(p, n, &p.book.trinkwasser);
        let texte = warm.iter().chain(&kreis).flatten();
        let texte = texte.filter(|m| m.stufe == Stufe::Offen);
        offen.extend(texte.map(|m| m.text.clone()));
    }
    Ok(json!({
        "felder": {
            "warmwasser": felder(&WASSER),
            "nutzungseinheit": felder(&EINHEIT),
            "zirkulation": felder(&kreis::KREIS),
            "zirkulationsstrecke": felder(&kreis::STRECKE),
        },
        "auswahl": {"art": ARTEN.map(|a| a.0),
            "rohr": liste(k.rohre.keys().map(|r| json!(r)), 200)},
        "entnahmestellen": liste(stellen, 550),
        "strecken_strang_nummer_von_nach": liste(strecken, 350),
        "eingetragen": liste(eingetragen, 600),
        "offene_angaben": liste(offen.iter().map(|t| json!(t)), 350),
    }))
}

type Befunde = Option<Vec<Meldung>>;
/// Befunde zu Warmwasser und Zirkulation mit diesen Kennwerten.
fn lage(p: &Plan, n: &Netz, k: &Kennwerte) -> (Befunde, Befunde) {
    let (o, index) = (n.ordne(), &p.book.meta.revision);
    let warm = auswerten(n, &o, k, index).map(|e| e.meldungen);
    let kreis = kreis::auswerten(n, &o, k, index).map(|e| e.meldungen);
    (warm, kreis)
}

/// Netz des Strangs und die Fachoperation dazu.
fn lesen(p: &Plan, text: &str) -> R<(Auftrag, Netz, Vorgang)> {
    let a = Auftrag::aus_json(text)?;
    let nr = a.strang();
    let n = straenge(&p.doc, &p.book)
        .remove(&nr)
        .ok_or_else(|| format!("Trinkwasser {nr:02} fehlt im Leitungsnetz."))?;
    let v = a.vorgang(p, &n)?;
    Ok((a, n, v))
}

fn vorschau(p: &Plan, text: &str) -> R<Vorschau> {
    let (a, n, vorgang) = lesen(p, text)?;
    let (book, _) = vorgang.anwenden(&p.doc, &p.book)?;
    let (alt, neu) = (&p.book.trinkwasser, &book.trinkwasser);
    let mut v = Vorschau::default();
    v.betroffen.push(n.name.clone());
    match &a {
        Auftrag::Nutzungseinheit { name, .. } | Auftrag::NutzungseinheitEntfernen { name, .. } => {
            v.betroffen.push(format!("Nutzungseinheit {name}"));
        }
        Auftrag::Zirkulationsstrecke { strecke, .. } => {
            v.betroffen.push(format!("Strecke {strecke}"));
        }
        Auftrag::Zirkulation { .. } => v.betroffen.push("Zirkulation".into()),
        Auftrag::Warmwasser { .. } => {}
    }
    let leer = Warm::default();
    let liste = |k: &Kennwerte| alles(k.warm.get(&n.strang).unwrap_or(&leer), k, &n);
    vergleiche(&mut v, &liste(alt), &liste(neu));

    let (o, index) = (n.ordne(), &p.book.meta.revision);
    let warm = |k: &Kennwerte| auswerten(&n, &o, k, index);
    let umlauf = |k: &Kennwerte| kreis::auswerten(&n, &o, k, index);
    let (w0, w1) = (warm(alt), warm(neu));
    let (k0, k1) = (umlauf(alt), umlauf(neu));
    let strom = |e: &Option<kreis::Ergebnis>| e.as_ref()?.wert("umlauf.volumenstrom");
    let werte = (strom(&k0), strom(&k1));
    ergebnis(&mut v, "Volumenstrom der Zirkulation", werte, "m³/h");
    folgen(
        &mut v,
        "Warmwasser",
        w0.as_ref().map(|e| e.meldungen.as_slice()),
        w1.as_ref().map(|e| e.meldungen.as_slice()),
    );
    folgen(
        &mut v,
        "Zirkulation",
        k0.as_ref().map(|e| e.meldungen.as_slice()),
        k1.as_ref().map(|e| e.meldungen.as_slice()),
    );
    herkunft(&mut v, &a.quellen());
    Ok(v)
}

fn ausfuehren(p: &mut Plan, text: &str) -> R<String> {
    let (_, _, vorgang) = lesen(p, text)?;
    p.trinkwasser_ausfuehren(std::slice::from_ref(&vorgang))
}
