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
    anleitung:"Ordne frei formulierte Fragen dem fachlichen Ziel zu. Antworte in der Sprache der Fachansicht. ‚Hier‘ bezieht sich auf die eindeutige Auswahl im aktiven Geschoss. Bei ‚um‘ mit Richtung gib bei fensterdelta den vorzeichenbehafteten Unterschied in Metern an. Bei ‚auf‘ oder Zielmaß gib die absolute Breite in Metern an. Keine Wand als Fenster behandeln. Die Vorschau ermittelt Wand- und Öffnungsflächen selbst. Nur die angefragte Aktion, bei mehreren Zielen nachfragen. Bei fehlender Einheit, unklarer Zuordnung oder unbekannter Variante nachfragen. Raumkennung statt Name. Nutze die aktive Variante, sofern keine andere genannt ist. Keine Quelle, Werte, Ergebnisse oder Freigaben erfinden. Sommer kann Raumtemperatur, Kühlbedarf oder Besonnung meinen. Verfahren und Zeitraum klären. Der Stundenlauf braucht bestätigte Zonen, Standort und Wetter. Keine Ergebniszahlen im Anlass.",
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
    Fensterdelta {
        fenster: u32,
        delta_m: f64,
    },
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
    let raum = json!({"type":"string","minLength":1});
    let mut list = vec![
        variante(
            "vorgang",
            "fensterdelta",
            &["fenster", "delta_m"],
            json!({"fenster":{"type":"integer","minimum":1},"delta_m":{"type":"number"}}),
        ),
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
            json!({"verfahren":m,"raum":raum}),
        ),
    ];
    for q in ["rechnen", "ergebnis"] {
        list.push(variante(
            "vorgang",
            q,
            &["verfahren", "variante"],
            json!({"variante":v,"verfahren":m,"raum":raum}),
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
pub(crate) fn sprache(p: &Plan) -> Lang {
    if p.book.bauphysik.as_deref().is_some_and(|s| s.italienisch) {
        Lang::It
    } else {
        Lang::De
    }
}
fn laden(p: &Plan) -> R<Daten> {
    let sp = sprache(p);
    if p.analysis.pending() {
        return Err(sp
            .t(
                "Im Analysebereich ist ein Entwurf offen. Bitte zuerst übernehmen oder verwerfen.",
                "Applicare o scartare prima la bozza aperta in Analisi.",
            )
            .into());
    }
    let d = Daten::laden(p)?;
    if d.zuordnung_offen() {
        return Err(sp
            .t(
                "Frühere Räume zuerst unter Analyse → Bauphysik neu zuordnen.",
                "Riassegnare prima i locali precedenti in Analisi → Fisica tecnica.",
            )
            .into());
    }
    if !d.konflikte.is_empty() {
        return Err(sp
            .t(
                "Geänderte Quellen in der Bauphysik einzeln klären.",
                "Risolvere singolarmente le modifiche alle fonti.",
            )
            .into());
    }
    Ok(d)
}
fn auszug(p: &Plan) -> R<Value> {
    let d = laden(p)?;
    let s = &d.studie;
    let m = &s.case().model;
    let selected = p.sel.filter(|_| p.focus_selection && !p.group_active());
    let fen=selected.filter(|id|fenster(p,*id).is_ok()).and_then(|id| {
        let (f,o)=m.opening(id)?;
        Some(json!({"id":o.id,"token":o.token,"breite_m":o.width(),"hoehe_m":o.height,"wand":f.wall,"wand_token":f.token,"wand_brutto_m2":f.gross,"wand_opak_m2":f.opaque,"raum":m.zones[f.from].id,"aussen":f.to.is_none(),"geteilt":m.openings().filter(|(_,a)|a.id==id).count()!=1}))
    });
    let wand=selected.and_then(|id|m.faces.iter().find(|f| f.wall==id)).map(|f|json!({"wand":f.wall,"token":f.token,"raum":m.zones[f.from].id,"aussen":f.to.is_none()}));
    let z = &m.zones[s.zone];
    Ok(json!({
        "auswahl":selected,"mehrfach":p.group_active(),"aktiv":(["A","B"][s.selected]),
        "sprache":s.lang.t("de","it"),"eingabe":d.revision,"fenster":fen,"bauteil":wand,"aufbau":s.case().section,
        "verfahren":VERFAHREN.iter().zip(super::verfahren(s.lang)).collect::<Vec<_>>(),
        "varianten":s.project.cases.iter().enumerate().map(|(i,c)|json!({
            "name":c.name,"quelle":d.stand.quelle[i],"ausgabe":d.stand.ausgabe[i],"annahme":d.stand.annahme[i]
        })).collect::<Vec<_>>(),
        "raum":z.id,"raumname":z.name,"flaeche_m2":z.area,"luft_m3":z.volume,
        "orientiert":s.project.site.oriented,"stundenlauf_offene_punkte":d.energie_offen.len(),
        "raeume":crate::agent::fachauftraege::liste(m.zones.iter().map(|z|json!([z.id,z.name])),1300)
    }))
}
fn fenster(p: &Plan, id: u32) -> R<()> {
    let sp = sprache(p);
    if p.sel != Some(id)
        || p.group_active()
        || !p.focus_selection
        || !p
            .doc
            .items
            .iter()
            .any(|q| q.id == id && q.kind == crate::kern::Kind::Window)
    {
        return Err(sp
            .t(
                "Welches Fenster meinst du? Bitte genau ein Fenster im aktiven Geschoss auswählen.",
                "A quale finestra ti riferisci? Seleziona una sola finestra nel piano attivo.",
            )
            .into());
    }
    Ok(())
}
// Resolve differences against this exact revision, in both preview and execution.
fn lesen(p: &Plan, d: &Daten, text: &str) -> R<Befehl> {
    let cmd: Befehl = serde_json::from_str(text).map_err(|_| {
        d.studie.lang.t(
            "Bauphysikauftrag prüfen. Verfahren, Variante und Einheiten müssen eindeutig sein.",
            "Verificare il comando. Specificare metodo, variante e unità.",
        )
    })?;
    let (id, delta) = match &cmd {
        Befehl::Fensterdelta { fenster, delta_m } => (*fenster, Some(*delta_m)),
        Befehl::Fensterbreite { fenster, .. } => (*fenster, None),
        _ => return Ok(cmd),
    };
    fenster(p, id)?;
    let mut q = d
        .studie
        .case()
        .model
        .openings()
        .filter(|(_, o)| o.id == id && o.window());
    let Some((_, o)) = q.next().filter(|_| q.next().is_none()) else {
        return Err(d
            .studie
            .lang
            .t(
                "Bitte ein einzelnes, ungeteiltes Fenster im aktiven Geschoss auswählen.",
                "Selezionare una sola finestra non suddivisa nel piano attivo.",
            )
            .into());
    };
    if let Some(change) = delta {
        let breite_m = o.width() + change;
        if !breite_m.is_finite() || breite_m <= 0. {
            return Err(d
                .studie
                .lang
                .t(
                    "Die neue Fensterbreite muss positiv sein.",
                    "La nuova larghezza della finestra deve essere positiva.",
                )
                .into());
        }
        return Ok(Befehl::Fensterbreite {
            fenster: id,
            breite_m,
        });
    }
    Ok(cmd)
}
pub(crate) fn sommer(p: &Plan, offen: Option<&str>) -> R<String> {
    let mut d = laden(p)?;
    let l = d.studie.lang;
    let (id, breite) = if let Some(cmd) = offen {
        let Befehl::Fensterbreite { fenster, breite_m } = lesen(p, &d, cmd)? else {
            return Err(l
                .t(
                    "Welches Fenster und welchen Raum meinst du?",
                    "A quale finestra e a quale locale ti riferisci?",
                )
                .into());
        };
        (fenster, Some(breite_m))
    } else {
        (
            p.sel.ok_or(l.t(
                "Für welches Fenster und welchen Raum?",
                "Per quale finestra e quale locale?",
            ))?,
            None,
        )
    };
    fenster(p, id)?;
    let i = d.studie.selected;
    let c = d.studie.case();
    let (f, o) = c
        .model
        .opening(id)
        .ok_or(l.t("Fenster fehlt.", "Finestra mancante."))?;
    let ort = format!(
        "F{id} · W{} · {} · {} · {}",
        f.wall,
        c.model.zones[f.from].name,
        c.name,
        quelle(&d, i)
    );
    let before = o.area;
    let outside = f.to.is_none();
    let mut out = ort;
    if let Some(b) = breite {
        d.fenster(p, id, b)?;
        let after = d
            .studie
            .case()
            .model
            .opening(id)
            .ok_or(l.t("Fenster fehlt.", "Finestra mancante."))?
            .1
            .area;
        out.push_str(&fachtext!(
            l,
            ". Vorschau der Öffnung von {} auf {} m². Noch nicht übernommen.",
            ". Anteprima dell’apertura da {} a {} m². Modifica non applicata.",
            l.num(before, 4),
            l.num(after, 4)
        ));
    }
    out.push_str(l.t(
        " Eine Sommerwirkung wurde dafür nicht berechnet.",
        " Per questo caso non è stato calcolato l’effetto estivo.",
    ));
    if outside {
        out.push_str(l.t(
            " Solare Gewinne hängen auch von Orientierung, Glas, Verschattung und Wetter ab.",
            " Gli apporti solari dipendono anche da orientamento, vetro, schermature e meteo.",
        ));
    }
    if let Some(t) = d.energie_offen.first() {
        out.push_str(&format!(
            " {} · {}.",
            l.t("Stundenlauf gesperrt", "Calcolo orario bloccato"),
            eingabe::zonenmeldung(l, t).trim_end_matches('.')
        ));
    }
    out.push_str(l.t(" Geht es um Raumtemperatur, Kühlbedarf oder direkte Sonne? Für welchen Zeitraum?"," Vuoi valutare temperatura del locale, fabbisogno di raffrescamento o sole diretto? Per quale periodo?"));
    Ok(out)
}
fn waehlen(d: &mut Daten, i: usize, verfahren: &str, raum: &Option<String>) -> R<usize> {
    let sp = d.studie.lang;
    let v = VERFAHREN.iter().position(|k| *k == verfahren).ok_or(sp.t(
        "Welches Fachverfahren soll ich verwenden?",
        "Quale metodo devo usare?",
    ))?;
    let s = &mut d.studie;
    s.selected = i;
    if let Some(id) = raum {
        if !matches!(v, 3 | 4 | 12 | 2) {
            return Err(sp
                .t(
                    "Dieses Verfahren verwendet keinen einzelnen Raum.",
                    "Questo metodo non riguarda un singolo locale.",
                )
                .into());
        }
        let z = s
            .case()
            .model
            .zones
            .iter()
            .position(|z| z.id == *id)
            .ok_or(sp.t(
                "Der Raum gehört nicht zum aktuellen Modell.",
                "Il locale non appartiene al modello attuale.",
            ))?;
        s.zone = z;
        s.opening = None;
    } else if matches!(v, 3 | 4 | 12) && s.case().model.zones.len() > 1 {
        return Err(
            sp.t("Für welchen Raum soll ich Licht oder Schall auswerten? Bitte die Raumkennung angeben.","Per quale locale devo valutare luce o acustica? Indica il codice del locale.")
                .into(),
        );
    }
    d.pruefen(i)?;
    if v == 2 && !d.energie_offen.is_empty() {
        return Err(d
            .energie_offen
            .iter()
            .map(|t| eingabe::zonenmeldung(sp, t))
            .collect::<Vec<_>>()
            .join(" · "));
    }
    if matches!(v, 2 | 3 | 5 | 7 | 8 | 12) && !d.studie.project.site.oriented {
        return Err(sp
            .t(
                "Standort und Nordrichtung zuerst bestätigen.",
                "Confermare prima località e orientamento a nord.",
            )
            .into());
    }
    if matches!(v, 5 | 7 | 13) {
        d.pruefung.solver = Some(dateien::solver_mit_sprache(d.studie.lang)?);
    }
    if v == 9 {
        d.pruefung.vorlage = Some(super::vorlage_mit_sprache(
            d.studie.lang,
            d.vorlage.as_deref(),
        )?);
    }
    Ok(v)
}
fn quelle(d: &Daten, i: usize) -> String {
    let sp = d.studie.lang;
    let (a, b, c) = d.stand.herkunft(i);
    if a.trim().is_empty() || b.trim().is_empty() {
        return sp
            .t("Quelle oder Ausgabe fehlt", "Manca la fonte o l’edizione")
            .into();
    }
    format!(
        "{a} · {b} · {}",
        if c {
            sp.t("Annahme", "Ipotesi")
        } else {
            sp.t("Eingabe", "Dato")
        }
    )
}
fn vorschau(p: &Plan, text: &str) -> R<Vorschau> {
    let sp = sprache(p);
    let mut d = laden(p)?;
    let mut a = Vorschau {
        betroffen: vec![d.studie.project.name.clone()],
        aenderungen: vec![],
        unsicher: vec![],
        auskunft: false,
    };
    let cmd = lesen(p, &d, text)?;
    match &cmd {
        Befehl::Fensterdelta { .. } => unreachable!(),
        Befehl::Fensterbreite {
            fenster: id,
            breite_m,
        } => {
            fenster(p, *id)?;
            let (_, o) = d
                .studie
                .case()
                .model
                .opening(*id)
                .ok_or(sp.t("Fenster fehlt.", "Finestra mancante."))?;
            if (o.width() - breite_m).abs() < 0.00001 {
                return Err(sp
                    .t(
                        "Das Fenster hat bereits diese Breite.",
                        "La finestra ha già questa larghezza.",
                    )
                    .into());
            }
            d.fenster(p, *id, *breite_m)?;
            a.betroffen.push(d.vorher.bezug.clone());
            for f in &d.vorher.folgen {
                let (vor, nach) = f.werte(d.studie.lang);
                a.aenderungen.push(zeile(&f.titel, Some(vor), Some(nach)));
            }
            if a.aenderungen.is_empty() {
                return Err(sp
                    .t(
                        "Fensteränderung nicht eindeutig.",
                        "Modifica della finestra ambigua.",
                    )
                    .into());
            }
            a.unsicher.push(sp.t("Beide Varianten verwenden die neue Geometrie. Abhängige Ergebnisse neu berechnen. Sturz, Schwelle und Tragfähigkeit prüfen.","Le due varianti usano la nuova geometria. Ricalcolare i risultati interessati. Verificare architrave, soglia e portata.").into());
        }
        Befehl::Stand => {
            a.auskunft = true;
            for i in 0..2 {
                let c = &d.studie.project.cases[i];
                let label = if i == d.studie.selected {
                    sp.t(" · aktiv", " · attiva")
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
                sp.t("Raum", "Locale"),
                None,
                Some(d.studie.case().model.zones[d.studie.zone].name.clone()),
            ));
            a.unsicher.extend(
                d.energie_offen
                    .iter()
                    .take(3)
                    .map(|t| eingabe::zonenmeldung(sp, t)),
            );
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
                return Err(sp
                    .t(
                        "Welche Quelle und welche Ausgabe gelten für diese Variante?",
                        "Quale fonte e quale edizione valgono per questa variante?",
                    )
                    .into());
            }
            a.aenderungen.push(zeile(
                fachtext!(
                    sp,
                    "Quelle · Variante {}",
                    "Fonte · Variante {}",
                    d.studie.project.cases[i].name
                ),
                Some(quelle(&d, i)),
                Some(format!(
                    "{q} · {ausgabe} · {}",
                    if *annahme {
                        sp.t("Annahme", "Ipotesi")
                    } else {
                        sp.t("Eingabe", "Dato")
                    }
                )),
            ));
            a.unsicher.push(
                sp.t("Bisherige Befunde der Variante werden archiviert. Eingaben bleiben erhalten.","I risultati precedenti della variante saranno archiviati. I dati rimangono invariati.")
                    .into(),
            );
        }
        Befehl::Variante { variante } => {
            let i = variante.i();
            d.pruefen(i)?;
            a.aenderungen.push(zeile(
                sp.t("Aktive Variante", "Variante attiva"),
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
                        return Err(fachtext!(sp,"{} · {name} fehlt oder ist archiviert. Bitte mit den aktuellen Eingaben neu berechnen.","{} · {name} mancante o archiviato. Ricalcolare con i dati attuali.",super::verfahren(sp)[v]));
                    }
                }
            }
            if rechnen {
                a.aenderungen.push(zeile(
                    super::verfahren(sp)[v],
                    None,
                    Some(fachtext!(
                        sp,
                        "Variante {} berechnen und Ergebnis speichern",
                        "Calcola la variante {} e salva il risultato",
                        d.studie.case().name
                    )),
                ));
            } else {
                a.auskunft = true;
                let rows = auswertung::zeilen(&d, v);
                if rows.is_empty() {
                    return Err(sp
                        .t("Kein aktuelles Ergebnis.", "Nessun risultato aggiornato.")
                        .into());
                }
                for [name, unit, x, y, delta] in rows.into_iter().take(55) {
                    let wert = if vergleich {
                        format!("A {x} · B {y} · A − B {delta} {unit}")
                    } else {
                        format!("{} {unit}", if i == 0 { x } else { y })
                    };
                    a.aenderungen.push(zeile(name, None, Some(wert)));
                }
                a.unsicher.push(sp.t("Auszug der ersten 55 Zeilen. Alle Einzelwerte stehen unter Analyse → Bauphysik.","Prime 55 righe. Tutti i valori sono disponibili in Analisi → Fisica tecnica.").into());
            }
            a.unsicher.push(
                sp.t(
                    "Entwurfsrechnung. Keine fachliche Freigabe.",
                    "Calcolo preliminare. Manca l’approvazione tecnica.",
                )
                .into(),
            );
        }
    }
    Ok(a)
}
pub(crate) struct Rechnung {
    lang: Lang,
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
                Err(TryRecvError::Disconnected) => Some(Err(self
                    .lang
                    .t("Berechnung wurde unterbrochen.", "Calcolo interrotto.")
                    .into())),
            }
        }
        self.ergebnis.is_some()
    }
}
fn ausfuehren(p: &mut Plan, text: &str) -> R<String> {
    let sp = sprache(p);
    let mut d = laden(p)?;
    match lesen(p, &d, text)? {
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
            Ok(fachtext!(
                sp,
                "F{id} · Breite {} m übernommen. Abhängige Rechenstände prüfen.",
                "F{id} · Larghezza {} m applicata. Controllare i calcoli interessati.",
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
            Ok(sp
                .t(
                    "Quelle und Ausgabestand übernommen.",
                    "Fonte ed edizione applicate.",
                )
                .into())
        }
        Befehl::Variante { variante } => {
            d.studie.selected = variante.i();
            d.speichern(p, None)?;
            Ok(fachtext!(
                sp,
                "Variante {} ist aktiv.",
                "Variante {} attiva.",
                d.studie.case().name
            ))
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
                    return Err(sp
                        .t(
                            "Diese Berechnung läuft bereits.",
                            "Il calcolo è già in corso.",
                        )
                        .into());
                }
                let mut q = job.take().unwrap();
                if q.befehl != text || q.stand != d.revision || signatur(&d, v) != q.lauf.signatur {
                    return Err(sp
                        .t(
                            "Rechenstand geändert. Ergebnis verworfen.",
                            "Dati cambiati. Risultato scartato.",
                        )
                        .into());
                }
                aufnehmen(
                    &mut d,
                    v,
                    &q.lauf.signatur,
                    q.ergebnis.take().unwrap()?,
                    None,
                )?;
                let msg = fachtext!(
                    sp,
                    "{} · Variante {} · Ergebnis gespeichert.",
                    "{} · Variante {} · Risultato salvato.",
                    super::verfahren(sp)[v],
                    d.studie.case().name
                );
                d.speichern(p, None)?;
                Ok(msg)
            } else {
                let lauf = starten(&d, v, ctx)?;
                *job = Some(Box::new(Rechnung {
                    lang: sp,
                    lauf,
                    ergebnis: None,
                    befehl: text.to_string(),
                    stand: d.revision,
                }));
                Ok(fachtext!(sp,"{} wird lokal berechnet. Die Eingaben werden vor dem Speichern erneut geprüft.","Calcolo locale in corso per {}. I dati saranno ricontrollati prima del salvataggio.",super::verfahren(sp)[v]))
            }
        }
        _ => Err(sp
            .t(
                "Diese Auskunft ändert nichts am Projekt.",
                "Questa informazione non modifica il progetto.",
            )
            .into()),
    }
}
#[path = "sprache.rs"]
mod sprache;
pub(crate) use sprache::lokal;
#[path = "agentprobe.rs"]
mod agentprobe;
pub(crate) use agentprobe::{abgleich, probe};
