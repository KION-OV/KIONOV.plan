//! KI-10 · Strangschema im Verzeichnis der Fachaufträge, SAN-06. Ausgeführt
//! wird der unveränderte [`Vorgang`].
use super::ableitung::{Medium, Zuordnung};
use super::*;
use crate::agent::fachauftraege::{
    liste, rund, variante, zeile, Fachauftrag, Ruecknahme, Vorschau,
};
use crate::app::Plan;
use crate::detail::Book;
use crate::trinkwasser::block::auftrag::{
    auswahl, eintraege, felder, folgen, herkunft, schema as blockschema, vergleiche, Angaben,
    Eintrag, Namen,
};
use crate::trinkwasser::block::Stufe;
use serde_json::{json, Value};

pub(crate) static FACHAUFTRAG: Fachauftrag = Fachauftrag {
    name: "strangschema",
    titel: "Strangschema",
    beschreibung: "Medium, Kennzeichen der Stränge und Nennweiten mit Quelle eintragen und den Stand des Schemas festhalten. Die Vorschau nennt, was danach noch offen ist.",
    anleitung: "Fachauftrag Strangschema. Das Schema entsteht aus dem Leitungsnetz. „medium“ wählt kalt oder warm für ein Trinkwassernetz. „kennzeichen“ benennt den Strang, zu dem die lotrechte Strecke gehört. Steht sie hinter einem Verzug, beginnt dort ein eigener Strang. „nennweite“ gilt für alle Nummern in „strecken“, „dn_rueck“ nur mit Zirkulation. „daemmung“ ist die Dämmdicke der Leitung in mm, 0 heißt ohne Dämmung. „festhalten“ speichert den heutigen Inhalt als Vergleichsstand. „aufraeumen“ löscht Angaben zu entfernten Netzteilen. Schlüssel und Namen stehen in „felder“, mögliche Einträge in „auswahl“.\nNenne in „angabe“ nur, was sich ändert. Alles andere bleibt stehen. „werte“ sind Kennwerte mit Quelle, „wahl“ sind Auswahlen und Texte, „entfernen“ nennt Schlüssel, die entfallen. Verlauf, Höhen und Entnahmestellen änderst du hier nicht.\nJede Nennweite und jede Dämmdicke braucht eine Quelle mit „titel“ und „stand“. Werte und Quellen müssen im Auftrag stehen, sonst frage nach. Schließe nie vom gezeichneten Maß oder vom Innendurchmesser auf die Nennweite. Genau ein Vorgang je Antwort. Keine Aussage zu Nachweis oder Freigabe.",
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
    Medium { netz: u16, angabe: Angaben },
    Kennzeichen { strecke: u32, angabe: Angaben },
    Nennweite { strecken: Vec<u32>, angabe: Angaben },
    Festhalten {},
    Aufraeumen {},
}
impl Auftrag {
    fn aus_json(text: &str) -> R<Self> {
        serde_json::from_str(text).map_err(|e| format!("Auftrag zum Strangschema unlesbar: {e}"))
    }
    /// Fachoperationen mit dem vollständigen Block aus Bestand und Auftrag.
    fn vorgaenge(&self, p: &Plan) -> R<Vec<Vorgang>> {
        let k = &p.book.strangschema;
        let leer = Block::default();
        let namen = namen();
        Ok(match self {
            Self::Medium { netz, angabe } => {
                let alt = k.netze.get(netz).unwrap_or(&leer);
                let was = format!("Trinkwasser {netz:02}");
                vec![Vorgang::Medium {
                    netz: *netz,
                    angabe: angabe.ergaenzen(alt, &NETZ, &namen, &was)?,
                }]
            }
            Self::Kennzeichen { strecke, angabe } => {
                let schema = Schema::neu(&p.doc, &p.book);
                let teil = schema.teil(*strecke);
                let teil = teil.map(|(s, t)| &schema.straenge[s].teile[t].strecken);
                let alt = teil.and_then(|t| t.iter().find_map(|id| k.straenge.get(id)));
                let was = format!("Strang an Strecke {strecke}");
                vec![Vorgang::Kennzeichen {
                    strecke: *strecke,
                    angabe: angabe.ergaenzen(alt.unwrap_or(&leer), &STRANG, &namen, &was)?,
                }]
            }
            Self::Nennweite { strecken, angabe } => {
                if strecken.is_empty() {
                    return Err("Nennweite: Nummern der Strecken fehlen im Auftrag.".into());
                }
                let strecken: BTreeSet<u32> = strecken.iter().copied().collect();
                let eine = |id: u32| {
                    let alt = k.strecken.get(&id).unwrap_or(&leer);
                    let was = format!("Strecke {id}");
                    let angabe = angabe.ergaenzen(alt, &STRECKE, &namen, &was)?;
                    Ok(Vorgang::Nennweite {
                        strecke: id,
                        angabe,
                    })
                };
                strecken.into_iter().map(eine).collect::<R<_>>()?
            }
            Self::Festhalten {} => vec![Vorgang::Festhalten],
            Self::Aufraeumen {} => vec![Vorgang::Aufraeumen],
        })
    }
}

fn namen() -> Namen {
    Namen {
        wahl: vec![auswahl("medium", &MEDIEN)],
        ..Default::default()
    }
}
fn alles(k: &Strangschema) -> Vec<Eintrag> {
    let namen = namen();
    let mut out = Vec::new();
    for (nr, b) in &k.netze {
        out.extend(eintraege(b, &NETZ, &namen, &format!("Trinkwasser {nr:02}")));
    }
    for (id, b) in &k.straenge {
        out.extend(eintraege(
            b,
            &STRANG,
            &namen,
            &format!("Strang an Strecke {id}"),
        ));
    }
    for (id, b) in &k.strecken {
        out.extend(eintraege(b, &STRECKE, &namen, &format!("Strecke {id}")));
    }
    out
}

fn schema() -> Value {
    let nr = json!({"type": "integer"});
    let v = |wert: &str, noetig: &[&str], felder: Value| variante("vorgang", wert, noetig, felder);
    json!({"anyOf": [
        v("medium", &["netz", "angabe"],
            json!({"netz": nr, "angabe": blockschema(&NETZ)})),
        v("kennzeichen", &["strecke", "angabe"],
            json!({"strecke": nr, "angabe": blockschema(&STRANG)})),
        v("nennweite", &["strecken", "angabe"],
            json!({"strecken": {"type": "array", "items": nr}, "angabe": blockschema(&STRECKE)})),
        v("festhalten", &[], json!({})),
        v("aufraeumen", &[], json!({})),
    ]})
}

/// Netze, Stränge, Entnahmestellen und offene Angaben. Quellen und
/// eingetragene Kennzeichen bleiben auf dem Rechner.
fn auszug(p: &Plan) -> R<Value> {
    let s = Schema::neu(&p.doc, &p.book);
    if s.netze.is_empty() {
        return Err("Im Leitungsnetz gibt es noch kein Trink- oder Schmutzwasser.".into());
    }
    let kanal = |netz: usize| s.netze[netz].medium == Medium::Schmutz;
    let name = |netz: usize| {
        let art = if kanal(netz) {
            "Abwasser"
        } else {
            "Trinkwasser"
        };
        format!("{art} {:02}", s.netze[netz].nr)
    };
    let netze = s.netze.iter().enumerate().map(|(i, n)| {
        json!({"netz": n.nr, "name": name(i), "medium": n.medium.name(),
            "medium_waehlbar": !kanal(i)})
    });
    let straenge = s.straenge.iter().map(|x| {
        let ab = x.teile.iter().map(|t| t.strecken.first());
        json!({"netz": name(x.netz), "kennzeichen_eingetragen": x.fest,
            "teile_ab_strecke": ab.collect::<Vec<_>>(), "strecken": x.strecken(),
            "von": rund(x.unten()), "bis": rund(x.oben())})
    });
    let stellen = s.stellen.iter().map(|x| {
        let (strang, offen) = match &x.zuordnung {
            Zuordnung::Strang(i, _) => (Some(s.straenge[*i].anker()), None),
            Zuordnung::Direkt => (None, None),
            Zuordnung::Offen(grund) => (None, Some(grund)),
        };
        json!({"nummer": x.id, "name": x.name, "strang_ab_strecke": strang, "offen": offen})
    });
    let strecken = s.leitungen.iter().map(|(id, l)| {
        let wert = |m: &super::ableitung::Mass| m.dn.as_ref().map(|a| a.wert);
        json!([
            id,
            l.von,
            l.nach,
            wert(&l.mass),
            l.ruecklauf.is_some(),
            l.ruecklauf.as_ref().and_then(wert)
        ])
    });
    let offen = s.meldungen.iter().filter(|m| m.stufe == Stufe::Offen);
    let v = Vergleich::neu(p.book.strangschema.stand.as_ref(), &s.zeilen());
    let eintrag = |l: &[(&str, &str)]| -> Vec<String> {
        l.iter().map(|(k, n)| format!("{k}: {n}")).collect()
    };
    Ok(json!({
        "felder": {
            "medium": felder(&NETZ),
            "kennzeichen": felder(&STRANG),
            "nennweite": felder(&STRECKE),
        },
        "auswahl": {"medium": eintrag(&MEDIEN)},
        "netze": liste(netze, 300),
        "straenge": liste(straenge, 800),
        "entnahmestellen": liste(stellen, 600),
        "strecken_nummer_von_nach_dn_zirkulation_dn_rueck": liste(strecken, 500),
        "stand": v.text(),
        "offene_angaben": liste(offen.map(|m| json!(m.text)), 350),
    }))
}

fn vorschau(p: &Plan, text: &str) -> R<Vorschau> {
    let a = Auftrag::aus_json(text)?;
    let (book, _) = Vorgang::alle(&a.vorgaenge(p)?, &p.doc, &p.book)?;
    let (alt, neu) = (Schema::neu(&p.doc, &p.book), Schema::neu(&p.doc, &book));
    let mut v = Vorschau::default();
    let mut quellen = Vec::new();
    match &a {
        Auftrag::Medium { netz, .. } => v.betroffen.push(format!("Trinkwasser {netz:02}")),
        Auftrag::Kennzeichen { strecke, .. } => {
            if let Some((s, _)) = alt.teil(*strecke) {
                let name = &alt.straenge[s].kennzeichen;
                v.betroffen.push(format!("Strang {name}"));
            }
        }
        Auftrag::Nennweite { strecken, angabe } => {
            let ids: BTreeSet<&u32> = strecken.iter().collect();
            v.betroffen
                .extend(ids.iter().map(|id| format!("Strecke {id}")));
            quellen = angabe.quellen();
        }
        Auftrag::Festhalten {} | Auftrag::Aufraeumen {} => v.betroffen.push("Strangschema".into()),
    }
    vergleiche(
        &mut v,
        &alles(&p.book.strangschema),
        &alles(&book.strangschema),
    );
    if matches!(a, Auftrag::Festhalten {}) {
        let stand = |b: &Book, s: &Schema| {
            let k = &b.strangschema.stand;
            let text = Vergleich::neu(k.as_ref(), &s.zeilen()).text();
            match k {
                Some(k) => format!("{text} · Planindex {} · r{}", k.planindex, k.revision),
                None => text,
            }
        };
        v.aenderungen.push(zeile(
            "Stand des Strangschemas",
            Some(stand(&p.book, &alt)),
            Some(stand(&book, &neu)),
        ));
    }
    folgen(
        &mut v,
        "Strangschema",
        Some(&alt.meldungen),
        Some(&neu.meldungen),
    );
    herkunft(&mut v, &quellen);
    Ok(v)
}

fn ausfuehren(p: &mut Plan, text: &str) -> R<String> {
    let liste = Auftrag::aus_json(text)?.vorgaenge(p)?;
    p.strangschema_ausfuehren(&liste)
}
