//! STR-14, STR-13 und RECH-01. Derselbe Rechenansatz für den Gebäudelauf
//! und den Facharbeitsplatz. Nur gespeicherte, aktuelle Läufe können eine
//! neue Grundlage im Tragwerk liefern. Kein Ergebnis wird freigegeben.
use super::*;
use tragwerk::{
    sicherung::{self, Import, Planlauf},
    Gelesen,
};

/// Eigenlast der Begrünung und Lasten am Vorbau genau einmal berücksichtigen.
pub(super) fn system(
    doc: &Doc,
    book: &Book,
    p: &Gebaeude,
    a: &Annahmen,
) -> R<(annahmen::Tragwerk, Vec<String>)> {
    let gruen = crate::gruendach::dachlast(book);
    let mut mit = a.clone();
    mit.ergebnis = None;
    let mut begruenung = Vec::new();
    let mut offen = gruen.fehlt;
    offen.extend(crate::vorbau::lasten(doc, book));
    if !a.dach_mit_gruen {
        offen.extend(gruen.offen);
        if a.dach > 0. {
            mit.dach += gruen.flaechenlast;
            begruenung = gruen.enthalten;
        }
    }
    if !offen.is_empty() {
        return Err(format!(
            "Lastzuordnung am Bauteil klären · {}",
            offen.join(" · ")
        ));
    }
    Ok((annahmen::ableiten(p, &mit, &book.tragangaben)?, begruenung))
}

/// Beim Wiederöffnen dieselben Stäbe, Streifen und Dachseiten wie beim
/// Gebäudelauf verwenden. Unabhängige STR-13-Entwürfe lesen ihr altes Modell.
pub(crate) fn arbeitsmodell(
    doc: &Doc,
    book: &Book,
    quelle: &Planlauf,
    nummer: u64,
    stop: &AtomicBool,
) -> R<(Gelesen, String, Option<String>)> {
    let mut a = book.tragannahmen.clone().unwrap_or_default();
    a.ergebnis = None;
    let p = modell::mit_nummer(doc, book, &a, nummer, stop)?;
    let wert = beleg::eingabestand(&p, &a, book, doc);
    let digest = crate::rechnung::pruefsumme(&(&p.bezug.digest, &wert));
    let belegt = crate::rechnung::Rechenstand::aus_projekt(book, beleg::FACH).is_ok_and(|stand| {
        stand
            .archiv
            .iter()
            .any(|l| l.id == quelle.id && l.eingabe_hash == quelle.eingaben)
    });
    let hinweis = if !belegt {
        Some("Der Ausgangslauf fehlt im Archiv oder sein Beleg ist ungültig. Bitte den Rechenstand prüfen.".into())
    } else if book.tragannahmen.is_none() || wert != quelle.eingaben {
        Some("Die Eingaben des übernommenen Gebäudelaufs haben sich geändert. Gesamtmodell neu rechnen, im Projekt speichern und im Tragwerk prüfen.".into())
    } else {
        None
    };
    Ok((Gelesen::gesamtmodell(p)?, digest, hinweis))
}

pub(crate) fn entwurf(doc: &Doc, book: &Book) -> R<Import> {
    let mut a = book
        .tragannahmen
        .clone()
        .ok_or("Bitte zuerst das Gesamtmodell rechnen und den Lauf im Projekt speichern.")?;
    let e = a.ergebnis.take().ok_or(
        "Zum gespeicherten Ansatz fehlt der Gebäudelauf. Bitte neu rechnen und speichern.",
    )?;
    let mut p = modell::lesen(doc, book, &a, &AtomicBool::new(false))?;
    e.pruefen(&p, &a, &beleg::quellen(&p, book, doc))?;
    let lauf = &e.protokoll;
    let stand = crate::rechnung::Rechenstand::aus_projekt(book, beleg::FACH)?;
    if !stand.archiv.iter().any(|alt| alt.gleiche_rechnung(lauf)) {
        return Err("Für diesen Lauf fehlt der passende Beleg im Projektarchiv. Bitte erneut rechnen und speichern.".into());
    }
    // Nach einer nicht fachlichen Änderung unterscheiden sich die globalen
    // Revisionen. Erst nach obigem Abgleich aller Eingaben den ursprünglichen
    // Bezug für die unabhängige Kontrolle der Systemkennung verwenden.
    let h = lauf
        .fachmodell
        .as_ref()
        .ok_or("Modellbezug des Gebäudelaufs fehlt.")?;
    let (revision, digest) = h
        .stand
        .rsplit_once(" · ")
        .filter(|(r, d)| !r.is_empty() && !d.is_empty())
        .ok_or("Die Modellrevision des Gebäudelaufs ist unvollständig.")?;
    p.bezug.revision = revision.to_owned();
    p.bezug.digest = digest.to_owned();
    let (t, begruenung) = system(doc, book, &p, &a)?;
    if begruenung != e.begruenung || t.ungeklaert != e.ungeklaert || t.ecklager != e.ecklager {
        return Err("Lastzuordnung oder Auflager haben sich geändert. Bitte neu rechnen.".into());
    }
    let quelle = Planlauf {
        id: lauf.id.clone(),
        eingaben: lauf.eingabe_hash.clone(),
    };
    let fall = e
        .faelle
        .first()
        .ok_or("Im Gebäudelauf fehlen die Lastfälle.")?;
    let mut hinweise = vec![
        format!("{} Stabteile · {} Flächen · {} Streifenfundamente · {} Lastfälle und Kombinationen",
            fall.staebe.len(), fall.schalen.len(), fall.boden.values().filter(|b|!b.streifen.is_empty()).count(), e.faelle.len()),
        "Du übernimmst Geometrie, Material, Lasten, Verbindungen und Auflager. Im Tragwerk das System prüfen, bestätigen und neu rechnen. Ergebnisse und Freigaben bleiben beim bisherigen Lauf.".into()
    ];
    if let Some(n) = t.system.norm.as_ref().filter(|n| n.probe) {
        hinweise.push(format!(
            "{} · {} · Synthetischer Prüfstand. Vor der Bemessung die Einwirkungen, Kombinationen und ihre Geltung im Projekt prüfen.",
            n.country, n.region
        ));
    }
    if !e.ungeklaert.is_empty() {
        hinweise.push(format!(
            "Bei {} Wänden ist die Tragfunktion aus der Dicke abgeleitet. Bitte einzeln prüfen.",
            e.ungeklaert.len()
        ));
    }
    if !e.ecklager.is_empty() {
        hinweise.push(format!(
            "{} angenommene Ecklager im System prüfen.",
            e.ecklager.len()
        ));
    }
    if !e.nicht_enthalten.is_empty() {
        hinweise.push(format!(
            "Nicht enthalten · {}",
            e.nicht_enthalten.join(", ")
        ));
    }
    if !e.konvergenz.as_ref().is_some_and(|k| k.erreicht) {
        hinweise.push(
            "Die Netzkonvergenz ist noch offen. Den Stabilitätsnachweis separat prüfen.".into(),
        );
    }
    sicherung::aus_gesamtmodell(
        &p,
        t.system,
        &e.stand,
        quelle,
        book.tragwerksstand.stand.as_ref().map(|s| s.daten()),
        hinweise,
    )
}
