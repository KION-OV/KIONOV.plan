//! Lokale Bauphysikaktionen. Nur die bestätigte Fachkarte verändert das Projekt.
use super::super::{auswertung, dateien};
use super::*;
use crate::agent::fachauftraege::{variante, zeile, Fachauftrag, Ruecknahme, Vorschau};
use serde::Deserialize;
use serde_json::{json, Value};

pub(crate) static AUFTRAG: Fachauftrag = Fachauftrag {
    name: "bauphysik",
    titel: "Bauphysik",
    beschreibung:"Fensterbreite, Quellen, Varianten, Rechenwege und aktuelle Ergebnisse des offenen Modells.",
    anleitung:"Nur explizit verlangte Änderungen. Wähle das einzelne ausgewählte Fenster. Breite in Metern als Zielmaß, kein Versatz. Rechnen verwendet die vorhandenen Facheingaben. Räume mit ihrer stabilen Kennung, Varianten A oder B. Keine Quellen, Ergebnisse oder Freigaben erfinden. Bei Unklarheit nachfragen.",
    auszug,
    schema,
    vorschau,
    ausfuehren,
    stand: Some(stand),
    ruecknahme: Ruecknahme::Verlauf,
};
const VERFAHREN: [&str; 14] = [
    "waerme",
    "bruecke",
    "raumklima",
    "licht",
    "schall",
    "hygro",
    "glaser",
    "anschlussfeuchte",
    "monatsbilanz",
    "rechenblatt",
    "fem",
    "anschluss",
    "tageslichtquotient",
    "gutachten",
];
#[derive(Clone, Copy, Deserialize)]
enum Fall {
    A,
    B,
}
impl Fall {
    fn i(self) -> usize {
        match self {
            Self::A => 0,
            Self::B => 1,
        }
    }
}
#[derive(Deserialize)]
#[serde(tag = "vorgang", rename_all = "snake_case", deny_unknown_fields)]
enum Befehl {
    Fensterbreite {
        fenster: u32,
        breite_m: f64,
    },
    Quelle {
        variante: Fall,
        quelle: String,
        ausgabe: String,
        annahme: bool,
    },
    Variante {
        variante: Fall,
    },
    Stand,
    Rechnen {
        variante: Fall,
        verfahren: String,
        raum: Option<String>,
    },
    Ergebnis {
        variante: Fall,
        verfahren: String,
        raum: Option<String>,
    },
    Vergleich {
        verfahren: String,
        raum: Option<String>,
    },
}
fn schema() -> Value {
    let v = json!({"type":"string","enum":["A","B"]});
    let m = json!({"type":"string","enum":VERFAHREN});
    let t = json!({"type":"string","minLength":1,"maxLength":160});
    let mut list = vec![
        variante(
            "vorgang",
            "fensterbreite",
            &["fenster", "breite_m"],
            json!({"fenster":{"type":"integer","minimum":1},"breite_m":{"type":"number","exclusiveMinimum":0}}),
        ),
        variante(
            "vorgang",
            "quelle",
            &["variante", "quelle", "ausgabe", "annahme"],
            json!({"variante":v,"quelle":t,"ausgabe":t,"annahme":{"type":"boolean"}}),
        ),
        variante("vorgang", "variante", &["variante"], json!({"variante":v})),
        variante("vorgang", "stand", &[], json!({})),
        variante(
            "vorgang",
            "vergleich",
            &["verfahren"],
            json!({"verfahren":m,"raum":t}),
        ),
    ];
    for q in ["rechnen", "ergebnis"] {
        list.push(variante(
            "vorgang",
            q,
            &["verfahren", "variante"],
            json!({"variante":v,"verfahren":m,"raum":t}),
        ));
    }
    json!({"anyOf":list})
}
fn stand(p: &Plan) -> R<String> {
    Ok(format!(
        "{:?}/{:?}/{}/{}/{}",
        p.sel,
        p.highlighted(),
        p.focus_selection,
        p.analysis.pending(),
        p.linked
    ))
}
fn laden(p: &Plan) -> R<Daten> {
    if p.analysis.pending() {
        return Err(
            "Im Analysebereich ist ein Entwurf offen. Bitte zuerst übernehmen oder verwerfen."
                .into(),
        );
    }
    let d = Daten::laden(p)?;
    if d.zuordnung_offen() {
        return Err("Frühere Räume zuerst unter Analyse → Bauphysik neu zuordnen.".into());
    }
    if !d.konflikte.is_empty() {
        return Err("Geänderte Quellen in der Bauphysik einzeln klären.".into());
    }
    Ok(d)
}
fn auszug(p: &Plan) -> R<Value> {
    let d = laden(p)?;
    let s = &d.studie;
    Ok(json!({
        "auswahl":p.sel,"mehrfach":p.group_active(),"aktiv":(["A","B"][s.selected]),
        "verfahren":VERFAHREN.iter().zip(NAMEN).collect::<Vec<_>>(),
        "varianten":s.project.cases.iter().enumerate().map(|(i,c)|json!({
            "name":c.name,"quelle":d.stand.quelle[i],"ausgabe":d.stand.ausgabe[i],"annahme":d.stand.annahme[i]
        })).collect::<Vec<_>>(),
        "raum":s.case().model.zones[s.zone].id,
        "raeume":crate::agent::fachauftraege::liste(s.case().model.zones.iter().map(|z|json!([z.id,z.name])),1800)
    }))
}
fn fenster(p: &Plan, id: u32) -> R<()> {
    if p.sel != Some(id)
        || p.group_active()
        || !p.focus_selection
        || !p
            .doc
            .items
            .iter()
            .any(|q| q.id == id && q.kind == crate::kern::Kind::Window)
    {
        return Err(
            "Welches Fenster meinst du? Bitte genau ein Fenster im aktiven Geschoss auswählen."
                .into(),
        );
    }
    Ok(())
}
fn lesen(text: &str) -> R<Befehl> {
    serde_json::from_str(text).map_err(|_| {
        "Bauphysikauftrag prüfen. Verfahren, Variante und Einheiten müssen eindeutig sein.".into()
    })
}
fn waehlen(d: &mut Daten, i: usize, verfahren: &str, raum: &Option<String>) -> R<usize> {
    let v = VERFAHREN
        .iter()
        .position(|k| *k == verfahren)
        .ok_or("Welches Fachverfahren soll ich verwenden?")?;
    let s = &mut d.studie;
    s.selected = i;
    if let Some(id) = raum {
        if !matches!(v, 3 | 4 | 12 | 2) {
            return Err("Dieses Verfahren verwendet keinen einzelnen Raum.".into());
        }
        let z = s
            .case()
            .model
            .zones
            .iter()
            .position(|z| z.id == *id)
            .ok_or("Der Raum gehört nicht zum aktuellen Modell.")?;
        s.zone = z;
        s.opening = None;
    } else if matches!(v, 3 | 4 | 12) && s.case().model.zones.len() > 1 {
        return Err(
            "Für welchen Raum soll ich Licht oder Schall auswerten? Bitte die Raumkennung angeben."
                .into(),
        );
    }
    d.pruefen(i)?;
    if v == 2 && !d.energie_offen.is_empty() {
        return Err(d.energie_offen.join(" · "));
    }
    if matches!(v, 2 | 3 | 5 | 7 | 8 | 12) && !d.studie.project.site.oriented {
        return Err("Standort und Nordrichtung zuerst bestätigen.".into());
    }
    if matches!(v, 5 | 7 | 13) {
        d.pruefung.solver = Some(dateien::solver()?);
    }
    if v == 9 {
        d.pruefung.vorlage = Some(vorlagenschluessel(d.vorlage.as_deref())?);
    }
    Ok(v)
}
fn quelle(d: &Daten, i: usize) -> String {
    let (a, b, c) = d.stand.herkunft(i);
    if a.trim().is_empty() || b.trim().is_empty() {
        return "Quelle oder Ausgabe fehlt".into();
    }
    format!("{a} · {b} · {}", if c { "Annahme" } else { "Eingabe" })
}
fn vorschau(p: &Plan, text: &str) -> R<Vorschau> {
    let mut d = laden(p)?;
    let mut a = Vorschau {
        betroffen: vec![d.studie.project.name.clone()],
        aenderungen: vec![],
        unsicher: vec![],
        auskunft: false,
    };
    let cmd = lesen(text)?;
    match &cmd {
        Befehl::Fensterbreite {
            fenster: id,
            breite_m,
        } => {
            fenster(p, *id)?;
            let (f, o) = d.studie.case().model.opening(*id).ok_or("Fenster fehlt.")?;
            if (o.width() - breite_m).abs() < 0.00001 {
                return Err("Das Fenster hat bereits diese Breite.".into());
            }
            a.betroffen
                .push(format!("F{id} · W{} · {}", f.wall, o.token));
            d.fenster(p, *id, *breite_m)?;
            for line in d.vorher.iter().skip(1) {
                if let Some((name, rest)) = line.split_once("   ") {
                    if let Some((vor, nach)) = rest.split_once(" → ") {
                        a.aenderungen.push(zeile(
                            name,
                            Some(vor.replace('.', ",")),
                            Some(nach.replace('.', ",")),
                        ));
                    }
                }
            }
            if a.aenderungen.is_empty() {
                return Err("Fensteränderung nicht eindeutig.".into());
            }
            a.unsicher.push("Beide Varianten verwenden die neue Geometrie. Abhängige Ergebnisse neu berechnen. Sturz, Schwelle und Tragfähigkeit prüfen.".into());
        }
        Befehl::Stand => {
            a.auskunft = true;
            for i in 0..2 {
                let c = &d.studie.project.cases[i];
                let label = if i == d.studie.selected {
                    " · aktiv"
                } else {
                    ""
                };
                a.aenderungen.push(zeile(
                    format!("Variante {}{label}", c.name),
                    None,
                    Some(quelle(&d, i)),
                ));
            }
            a.aenderungen.push(zeile(
                "Raum",
                None,
                Some(d.studie.case().model.zones[d.studie.zone].name.clone()),
            ));
            a.unsicher.extend(d.energie_offen.iter().take(3).cloned());
        }
        Befehl::Quelle {
            variante,
            quelle: q,
            ausgabe,
            annahme,
        } => {
            let i = variante.i();
            if [q, ausgabe].iter().any(|s| {
                s.trim().is_empty() || s.chars().count() > 160 || s.chars().any(char::is_control)
            }) {
                return Err("Welche Quelle und welche Ausgabe gelten für diese Variante?".into());
            }
            a.aenderungen.push(zeile(
                format!("Quelle · Variante {}", d.studie.project.cases[i].name),
                Some(quelle(&d, i)),
                Some(format!(
                    "{q} · {ausgabe} · {}",
                    if *annahme { "Annahme" } else { "Eingabe" }
                )),
            ));
            a.unsicher.push(
                "Bisherige Befunde der Variante werden archiviert. Eingaben bleiben erhalten."
                    .into(),
            );
        }
        Befehl::Variante { variante } => {
            let i = variante.i();
            d.pruefen(i)?;
            a.aenderungen.push(zeile(
                "Aktive Variante",
                Some(d.studie.case().name.clone()),
                Some(d.studie.project.cases[i].name.clone()),
            ));
        }
        Befehl::Rechnen {
            verfahren, raum, ..
        }
        | Befehl::Ergebnis {
            verfahren, raum, ..
        }
        | Befehl::Vergleich { verfahren, raum } => {
            let vergleich = matches!(cmd, Befehl::Vergleich { .. });
            let rechnen = matches!(cmd, Befehl::Rechnen { .. });
            let i = match &cmd {
                Befehl::Rechnen { variante, .. } | Befehl::Ergebnis { variante, .. } => {
                    variante.i()
                }
                _ => 0,
            };
            let v = waehlen(&mut d, i, verfahren, raum)?;
            let z = d.studie.zone;
            if matches!(v, 2 | 3 | 4 | 12) {
                let zone = &d.studie.case().model.zones[z];
                a.betroffen.push(format!("{} · {}", zone.name, zone.id));
            }
            for j in i..=if vergleich { 1 } else { i } {
                d.pruefen(j)?;
                let stamp = sichtkennung(&d, v, j, z);
                let name = &d.studie.project.cases[j].name;
                a.betroffen
                    .push(format!("{name} · {} · {stamp}", quelle(&d, j)));
                if !rechnen {
                    let ok = if let Some(&m) = Method::ALL.get(v) {
                        d.studie.active(m,j,z).is_some_and(|q|!matches!(&q.result,study::Output::Hygro(h) if !d.pruefung.passend(&h.solver)))
                    } else {
                        auswertung::aktuell(&d, j, v).is_some()
                    };
                    if !ok {
                        return Err(format!("{} · {name} fehlt oder ist archiviert. Bitte mit den aktuellen Eingaben neu berechnen.",NAMEN[v]));
                    }
                }
            }
            if rechnen {
                a.aenderungen.push(zeile(
                    NAMEN[v],
                    None,
                    Some(format!(
                        "Variante {} berechnen und Ergebnis speichern",
                        d.studie.case().name
                    )),
                ));
            } else {
                a.auskunft = true;
                let rows = auswertung::zeilen(&d, v);
                if rows.is_empty() {
                    return Err("Kein aktuelles Ergebnis.".into());
                }
                for [name, unit, x, y, delta] in rows.into_iter().take(55) {
                    let wert = if vergleich {
                        format!("A {x} · B {y} · A − B {delta} {unit}")
                    } else {
                        format!("{} {unit}", if i == 0 { x } else { y })
                    };
                    a.aenderungen.push(zeile(name, None, Some(wert)));
                }
                a.unsicher.push("Auszug der ersten 55 Zeilen. Alle Einzelwerte stehen unter Analyse → Bauphysik.".into());
            }
            a.unsicher
                .push("Entwurfsrechnung. Keine fachliche Freigabe.".into());
        }
    }
    Ok(a)
}
pub(crate) struct Rechnung {
    lauf: Lauf,
    ergebnis: Option<R<Ausgang>>,
    befehl: String,
    stand: u64,
}
impl Rechnung {
    pub(crate) fn fertig(&mut self) -> bool {
        if self.ergebnis.is_none() {
            self.ergebnis = match self.lauf.post.try_recv() {
                Ok(q) => Some(q),
                Err(TryRecvError::Empty) => None,
                Err(TryRecvError::Disconnected) => {
                    Some(Err("Berechnung wurde unterbrochen.".into()))
                }
            }
        }
        self.ergebnis.is_some()
    }
}
fn ausfuehren(p: &mut Plan, text: &str) -> R<String> {
    let mut d = laden(p)?;
    match lesen(text)? {
        Befehl::Fensterbreite {
            fenster: id,
            breite_m,
        } => {
            fenster(p, id)?;
            let (doc, book) = d.fenster(p, id, breite_m)?;
            if p.book.bauphysik.is_none() {
                p.try_commit_all(doc, book, false)?;
            } else {
                d.speichern(p, Some((doc, book)))?;
            }
            Ok(format!(
                "F{id} · Breite {} m übernommen. Abhängige Rechenstände prüfen.",
                d.studie.lang.num(breite_m, 3)
            ))
        }
        Befehl::Quelle {
            variante,
            quelle,
            ausgabe,
            annahme,
        } => {
            let i = variante.i();
            let alt = d.stand.herkunft(i);
            d.stand.quelle[i] = quelle;
            d.stand.ausgabe[i] = ausgabe;
            d.stand.annahme[i] = annahme;
            d.quellwechsel(i, alt);
            if d.stand.quelle[d.studie.selected].is_empty() {
                d.studie.selected = i;
            }
            d.speichern(p, None)?;
            Ok("Quelle und Ausgabestand übernommen.".into())
        }
        Befehl::Variante { variante } => {
            d.studie.selected = variante.i();
            d.speichern(p, None)?;
            Ok(format!("Variante {} ist aktiv.", d.studie.case().name))
        }
        Befehl::Rechnen {
            variante,
            verfahren,
            raum,
        } => {
            let v = waehlen(&mut d, variante.i(), &verfahren, &raum)?;
            let (job, ctx) = p.bauphysik_job();
            if let Some(q) = job.as_mut() {
                if !q.fertig() {
                    return Err("Diese Berechnung läuft bereits.".into());
                }
                let mut q = job.take().unwrap();
                if q.befehl != text || q.stand != d.revision || signatur(&d, v) != q.lauf.signatur {
                    return Err("Rechenstand geändert. Ergebnis verworfen.".into());
                }
                aufnehmen(
                    &mut d,
                    v,
                    &q.lauf.signatur,
                    q.ergebnis.take().unwrap()?,
                    None,
                )?;
                let msg = format!(
                    "{} · Variante {} · Ergebnis gespeichert.",
                    NAMEN[v],
                    d.studie.case().name
                );
                d.speichern(p, None)?;
                Ok(msg)
            } else {
                let lauf = starten(&d, v, ctx)?;
                *job = Some(Box::new(Rechnung {
                    lauf,
                    ergebnis: None,
                    befehl: text.to_string(),
                    stand: d.revision,
                }));
                Ok(format!("{} wird lokal berechnet. Die Eingaben werden vor dem Speichern erneut geprüft.",NAMEN[v]))
            }
        }
        _ => Err("Diese Auskunft ändert nichts am Projekt.".into()),
    }
}
#[path = "sprache.rs"]
mod sprache;
pub(crate) use sprache::lokal;
#[path = "agentprobe.rs"]
mod agentprobe;
pub(crate) use agentprobe::{abgleich, probe};
