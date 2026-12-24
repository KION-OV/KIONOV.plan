//! ELT-06 bis ELT-08 · Stromkreisverzeichnis im Projektpaket. Es enthält alle
//! Ergebnisse der Bemessung und nennt offene Prüfungen im Klartext.
use super::nachweis::{Groesse, Nachweis, Nachweise};
use super::rechnung::{kreis_schritt, Bilanz};
use super::spannungsfall::massgebend;
use super::*;
use crate::{ausgabe::Files, detail::Book, kern::Doc, kosten::quote, rechnung::Rechenstand};

const OFFEN: &str = "offen";

fn ist_pruefung(g: &Groesse) -> bool {
    g.name.starts_with("pruef_")
}
fn spalte(g: &Groesse) -> String {
    if ist_pruefung(g) {
        format!("Prüfung {}", g.titel)
    } else if g.einheit == "1" {
        g.titel.into()
    } else {
        format!("{} in {}", g.titel, g.einheit)
    }
}
fn zelle(n: Option<&Nachweis>, g: &Groesse) -> String {
    let Some(v) = n.and_then(|n| n.wert(g.name)) else {
        return OFFEN.into();
    };
    if ist_pruefung(g) {
        n.map_or(OFFEN, |n| n.pruefung(g.name).titel()).into()
    } else if g.name == "massgebend" {
        massgebend(v).into()
    } else {
        komma(v, 3)
    }
}

/// `Stromkreisverzeichnis.csv` für das Projektpaket. Ohne Stromkreise entsteht
/// keine Datei.
pub(crate) fn verzeichnis(d: &Doc, b: &Book) -> R<Files> {
    let e = &b.elektro;
    if e.kreise.is_empty() {
        return Ok(Vec::new());
    }
    let m = Modellstand::lies(d, b);
    let (mut leistung, mut wege) = (Rechenstand::default(), Rechenstand::default());
    let mut nachweise = Nachweise::default();
    super::rechnung::aktualisiere(&mut leistung, e, &m)?;
    let verlegung = super::wege::verlege(e, &m);
    super::laengen::aktualisiere(&mut wege, e, &m, &verlegung)?;
    nachweise.rechne(e, &m, &leistung, &wege)?;

    let mut kopf: Vec<String> = [
        "Stromkreis",
        "Bezeichnung",
        "Verteiler",
        "Phase",
        "Leistung mit Gleichzeitigkeit in W",
        "Leitungstyp",
        "Verlegeart",
        "Querschnitt in mm²",
        "Schutzorgan",
    ]
    .map(String::from)
    .to_vec();
    kopf.extend(Nachweise::KREIS.iter().flat_map(|g| g.iter().map(spalte)));
    kopf.extend(["Offene Punkte", "Fachfreigabe", "Status"].map(String::from));
    let mut csv = format!(
        "\u{feff}{}\r\n",
        kopf.iter().map(|t| quote(t)).collect::<Vec<_>>().join(";")
    );
    for (&nr, k) in &e.kreise {
        let text = |a: &Option<Angabe>| a.as_ref().map_or(OFFEN, |a| a.text.trim()).to_string();
        let mut zeile = vec![
            kreisname(nr),
            k.name.clone(),
            e.verteiler
                .get(&k.verteiler)
                .map_or_else(String::new, |v| v.name.clone()),
            k.phase.map_or(OFFEN, Phase::titel).to_string(),
            Bilanz::lies(&leistung, &kreis_schritt(nr))
                .map_or_else(|| OFFEN.into(), |b| komma(b.summe, 1)),
            text(&k.leitung.typ),
            text(&k.leitung.verlegeart),
            k.leitung
                .querschnitt
                .as_ref()
                .map_or_else(|| OFFEN.into(), |q| unveraendert(q.wert)),
            text(&k.bemessung.organ),
        ];
        let mut punkte = Vec::new();
        for (n, groessen) in nachweise.kreis(nr).iter().zip(Nachweise::KREIS) {
            zeile.extend(groessen.iter().map(|g| zelle(n.as_ref(), g)));
            match n {
                Some(n) => punkte.extend(n.lauf.warnungen.iter().cloned()),
                None => punkte.push("Ein Rechenschritt hat kein gültiges Ergebnis.".into()),
            }
        }
        punkte.extend(nachweise.zuleitungspunkte(e, nr));
        zeile.push(punkte.join(" "));
        let gesperrt = !nachweise.sperren(e, nr).is_empty();
        zeile.push(
            if gesperrt {
                "gesperrt"
            } else {
                "bereit zur Prüfung"
            }
            .into(),
        );
        zeile.push("Vorbemessung, nicht freigegeben".into());
        csv.push_str(&zeile.iter().map(|t| quote(t)).collect::<Vec<_>>().join(";"));
        csv.push_str("\r\n");
    }
    Ok(vec![("Stromkreisverzeichnis.csv".into(), csv.into_bytes())])
}
