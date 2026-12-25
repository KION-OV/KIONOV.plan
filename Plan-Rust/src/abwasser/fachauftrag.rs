//! KI-10 · Schmutzwasser im Verzeichnis der Fachaufträge, SAN-04 und SAN-05.
//! Ausgeführt wird der unveränderte [`Vorgang`].
use super::*;
use crate::agent::fachauftraege::{liste, rund, variante, Fachauftrag, Ruecknahme, Vorschau};
use crate::app::Plan;
use crate::netze::trinkwasser::abwasser;
use crate::trinkwasser::block::auftrag::{
    auswahl, bestand, eintraege, felder, folgen, herkunft, schema as blockschema, vergleiche,
    Angaben, Eintrag, Namen,
};
use crate::trinkwasser::block::Stufe;
use crate::trinkwasser::{Netz, Punktart};
use serde_json::{json, Value};

pub(crate) static FACHAUFTRAG: Fachauftrag = Fachauftrag {
    name: "schmutzwasser",
    titel: "Schmutzwasser",
    beschreibung: "Anschlusswerte, Vorgaben, Höhen und Angaben einzelner Strecken mit Quelle eintragen. Die Vorschau nennt, was danach noch offen oder zu prüfen ist.",
    anleitung: "Fachauftrag Schmutzwasser. „vorgaben“ gilt für den ganzen Strang, „hoehen“ für Sohle, Rückstau, Gelände und Mindestwerte im ganzen Strang, „strecke“ für die Abweichung einer Strecke, „gegenstand“ für Anschlusswert und Dauerabfluss eines Entwässerungsgegenstands. „aufraeumen“ löscht Angaben zu entfernten Netzteilen. Schlüssel, Namen und Einheiten stehen in „felder“, mögliche Einträge in „auswahl“. Höhen sind Meter im Höhensystem des Leitungsnetzes.\nNenne in „angabe“ nur, was sich ändert. Alles andere bleibt stehen. „werte“ sind Kennwerte mit Quelle, „wahl“ sind Auswahlen, „entfernen“ nennt Schlüssel, die entfallen. Achshöhen und Leitungsverlauf änderst du hier nicht.\nJeder Wert braucht eine Quelle mit „titel“ und „stand“. Werte und Quellen müssen im Auftrag stehen, sonst frage nach. Trage nie übliche Werte aus dem Gedächtnis ein. Genau ein Vorgang je Antwort. Keine Aussage zu Nachweis oder Freigabe.",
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
    Vorgaben {
        strang: u16,
        angabe: Angaben,
    },
    Hoehen {
        strang: u16,
        angabe: Angaben,
    },
    Strecke {
        strang: u16,
        strecke: u32,
        angabe: Angaben,
    },
    Gegenstand {
        strang: u16,
        gegenstand: u32,
        angabe: Angaben,
    },
    Aufraeumen {
        strang: u16,
    },
}
impl Auftrag {
    fn aus_json(text: &str) -> R<Self> {
        serde_json::from_str(text).map_err(|e| format!("Auftrag zum Schmutzwasser unlesbar: {e}"))
    }
    /// Fachoperation mit dem vollständigen Block aus Bestand und Auftrag.
    fn vorgang(&self, b: &Book) -> R<Vorgang> {
        let leer = Strang::default();
        let frei = Block::default();
        let bestand = |nr: &u16| b.abwasser.straenge.get(nr).unwrap_or(&leer);
        let namen = namen();
        Ok(match self {
            Self::Vorgaben { strang, angabe } => {
                let alt = &bestand(strang).vorgaben;
                Vorgang::Vorgaben {
                    strang: *strang,
                    angabe: angabe.ergaenzen(alt, &VORGABEN, &namen, "Vorgaben")?,
                }
            }
            Self::Hoehen { strang, angabe } => {
                let alt = &bestand(strang).hoehen;
                Vorgang::Hoehen {
                    strang: *strang,
                    angabe: angabe.ergaenzen(alt, &HOEHEN, &namen, "Höhen")?,
                }
            }
            Self::Strecke {
                strang,
                strecke,
                angabe,
            } => {
                let alt = bestand(strang).strecken.get(strecke).unwrap_or(&frei);
                let was = format!("Strecke {strecke}");
                Vorgang::Strecke {
                    strang: *strang,
                    strecke: *strecke,
                    angabe: angabe.ergaenzen(alt, &STRECKE, &namen, &was)?,
                }
            }
            Self::Gegenstand {
                strang,
                gegenstand,
                angabe,
            } => {
                let alt = bestand(strang).gegenstaende.get(gegenstand);
                let was = format!("Gegenstand {gegenstand}");
                Vorgang::Gegenstand {
                    strang: *strang,
                    gegenstand: *gegenstand,
                    angabe: angabe.ergaenzen(alt.unwrap_or(&frei), &GEGENSTAND, &namen, &was)?,
                }
            }
            Self::Aufraeumen { strang } => Vorgang::Aufraeumen { strang: *strang },
        })
    }
}

/// Lüftungsarten einer Strecke. Für den ganzen Strang gilt die letzte nicht,
/// das prüft das Modul.
fn namen() -> Namen {
    let [a, b, c, d] = LUEFTUNG;
    Namen {
        wahl: vec![
            auswahl("lueftung", &[a, b, c, d, BELUEFTET]),
            auswahl("lage", &LAGE),
        ],
        ..Default::default()
    }
}
fn alles(s: &Strang) -> Vec<Eintrag> {
    let namen = namen();
    let mut out = eintraege(&s.vorgaben, &VORGABEN, &namen, "Vorgaben");
    out.extend(eintraege(&s.hoehen, &HOEHEN, &namen, "Höhen"));
    for (id, b) in &s.strecken {
        out.extend(eintraege(b, &STRECKE, &namen, &format!("Strecke {id}")));
    }
    for (id, b) in &s.gegenstaende {
        let was = format!("Gegenstand {id}");
        out.extend(eintraege(b, &GEGENSTAND, &namen, &was));
    }
    out
}

fn schema() -> Value {
    let nr = json!({"type": "integer"});
    let v = |wert: &str, noetig: &[&str], felder: Value| variante("vorgang", wert, noetig, felder);
    json!({"anyOf": [
        v("vorgaben", &["strang", "angabe"],
            json!({"strang": nr, "angabe": blockschema(&VORGABEN)})),
        v("hoehen", &["strang", "angabe"],
            json!({"strang": nr, "angabe": blockschema(&HOEHEN)})),
        v("strecke", &["strang", "strecke", "angabe"],
            json!({"strang": nr, "strecke": nr, "angabe": blockschema(&STRECKE)})),
        v("gegenstand", &["strang", "gegenstand", "angabe"],
            json!({"strang": nr, "gegenstand": nr, "angabe": blockschema(&GEGENSTAND)})),
        v("aufraeumen", &["strang"], json!({"strang": nr})),
    ]})
}

/// Gegenstände, Strecken, eingetragene Werte und offene Angaben. Quellen
/// bleiben auf dem Rechner.
fn auszug(p: &Plan) -> R<Value> {
    let netze = abwasser(&p.doc, &p.book);
    if netze.is_empty() {
        return Err("Im Leitungsnetz gibt es noch kein Abwasser.".into());
    }
    let gegenstaende = netze.iter().flat_map(|(nr, n)| {
        let g = n.punkte.iter().filter(|q| q.1.art == Punktart::Entnahme);
        g.map(move |(id, q)| {
            json!({"strang": nr, "gegenstand": id, "name": q.name, "achshoehe": rund(q.hoehe)})
        })
    });
    let strecken = netze.iter().flat_map(|(nr, n)| {
        let strecken = n.strecken.iter();
        strecken.map(move |(id, s)| json!([nr, id, s.von, s.nach]))
    });
    let eingetragen = p.book.abwasser.straenge.iter().flat_map(|(nr, s)| {
        let mut out = Vec::new();
        let mut fuege = |vorgang: &str, teil: Value, b: &Block| {
            if !b.is_empty() {
                let x = json!({"strang": nr, "vorgang": vorgang, "nummer": teil,
                    "angabe": bestand(b)});
                out.push(x);
            }
        };
        fuege("vorgaben", Value::Null, &s.vorgaben);
        fuege("hoehen", Value::Null, &s.hoehen);
        for (id, b) in &s.gegenstaende {
            fuege("gegenstand", json!(id), b);
        }
        for (id, b) in &s.strecken {
            fuege("strecke", json!(id), b);
        }
        out
    });
    let alle = auswerten(&p.doc, &p.book);
    let offen = alle.iter().flat_map(|a| &a.meldungen);
    let offen = offen.filter(|m| m.stufe == Stufe::Offen);
    let eintrag = |l: &[(&str, &str)]| -> Vec<String> {
        l.iter().map(|(k, n)| format!("{k}: {n}")).collect()
    };
    Ok(json!({
        "felder": {
            "vorgaben": felder(&VORGABEN),
            "hoehen": felder(&HOEHEN),
            "strecke": felder(&STRECKE),
            "gegenstand": felder(&GEGENSTAND),
        },
        "auswahl": {"lueftung": eintrag(&LUEFTUNG),
            "lueftung_nur_strecke": eintrag(&[BELUEFTET]), "lage": eintrag(&LAGE)},
        "gegenstaende": liste(gegenstaende, 600),
        "strecken_strang_nummer_von_nach": liste(strecken, 350),
        "eingetragen": liste(eingetragen, 600),
        "offene_angaben": liste(offen.map(|m| json!(m.text)), 350),
    }))
}

fn vorschau(p: &Plan, text: &str) -> R<Vorschau> {
    let a = Auftrag::aus_json(text)?;
    let vorgang = a.vorgang(&p.book)?;
    let (book, _) = vorgang.anwenden(&p.doc, &p.book)?;
    let mut v = Vorschau::default();
    let (nr, teil, quellen) = match &a {
        Auftrag::Vorgaben { strang, angabe } | Auftrag::Hoehen { strang, angabe } => {
            (*strang, None, angabe.quellen())
        }
        Auftrag::Strecke {
            strang,
            strecke,
            angabe,
        } => (
            *strang,
            Some(format!("Strecke {strecke}")),
            angabe.quellen(),
        ),
        Auftrag::Gegenstand {
            strang,
            gegenstand,
            angabe,
        } => (
            *strang,
            Some(gegenstandsname(p, *strang, *gegenstand)),
            angabe.quellen(),
        ),
        Auftrag::Aufraeumen { strang } => (*strang, None, Vec::new()),
    };
    v.betroffen.push(format!("Abwasser {nr:02}"));
    v.betroffen.extend(teil);
    let leer = Strang::default();
    let liste = |b: &Book| alles(b.abwasser.straenge.get(&nr).unwrap_or(&leer));
    vergleiche(&mut v, &liste(&p.book), &liste(&book));

    let befunde = |b: &Book| {
        let alle = auswerten(&p.doc, b);
        let a = alle.into_iter().find(|a| a.netz.strang == nr)?;
        Some((a.netz.name, a.meldungen))
    };
    let (alt, neu) = (befunde(&p.book), befunde(&book));
    if let Some((name, neu)) = &neu {
        let alt = alt.as_ref().map(|a| a.1.as_slice());
        folgen(&mut v, name, alt, Some(neu));
    }
    herkunft(&mut v, &quellen);
    Ok(v)
}
fn gegenstandsname(p: &Plan, strang: u16, id: u32) -> String {
    let netze: BTreeMap<u16, Netz> = abwasser(&p.doc, &p.book);
    let punkt = netze.get(&strang).and_then(|n| n.punkte.get(&id));
    punkt.map_or_else(
        || format!("Gegenstand {id}"),
        |q| format!("Gegenstand {id} {}", q.name),
    )
}

fn ausfuehren(p: &mut Plan, text: &str) -> R<String> {
    let vorgang = Auftrag::aus_json(text)?.vorgang(&p.book)?;
    p.abwasser_ausfuehren(std::slice::from_ref(&vorgang))
}
