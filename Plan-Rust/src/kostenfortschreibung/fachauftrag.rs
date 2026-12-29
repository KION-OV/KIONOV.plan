//! Kostenfortschreibung im Verzeichnis der Fachaufträge. Der Fachteil ist der
//! [`Auftrag`] selbst.
use super::angaben::{tag, Budget, Kurs};
use super::auftrag::{vergleich, Auftrag, R};
use super::vergleich::{Posten, Vergleich};
use crate::{
    agent::fachauftraege::{liste, rund, variante, zeile, Fachauftrag, Ruecknahme, Vorschau},
    app::Plan,
    bestand::ansicht::heute,
    mitrechnung::kosten::{euro, geld, katalog},
    phasen::varianten,
};
use serde_json::{json, Value};
use std::collections::BTreeSet;

pub(crate) static FACHAUFTRAG: Fachauftrag = Fachauftrag {
    name: "kostenfortschreibung",
    titel: "Kostenfortschreibung",
    beschreibung: "Kostenstände festhalten und vergleichen, Budget und Wechselkurse eintragen. Erklärt, was durch andere Mengen, andere Preise oder neue Positionen teurer oder günstiger geworden ist.",
    anleitung: "Fachauftrag Kostenfortschreibung. „vergleichen“ ist nur eine Auskunft: „von“ und „bis“ sind Namen aus „staende“ oder „Heute“, ohne Angabe gilt der letzte Stand gegen heute. Nenne im Anlass nur Beträge aus „daten“ und rechne nichts selbst. Die Mehrmenge zählt zum früheren Preis, die Preisänderung auf die ganze neue Menge. „preis_fehlte_eur“ ist keine Kostenänderung, denn eine Seite war offen. Offene Preise nennst du offen, nie null. „stand_festhalten“ merkt sich Mengen, Preise und Aufschläge unter einem neuen Namen, mit „variante“ die gemerkte Variante mit dieser Nummer, sonst den Entwurf. „stand_loeschen“ entfernt einen Stand. „budget“ trägt „betrag“ in Euro ein, „mit_aufschlaegen“ heißt einschließlich Nebenkosten und Mehrwertsteuer. Ohne „betrag“ entfällt das Budget. „kurs“ trägt Euro je Einheit einer fremden Währung ein, immer mit Quelle und Datum (JJJJ-MM-TT) aus dem Auftrag des Nutzers. Kennst du Kurs, Quelle oder Datum nicht, frage nach und schätze nie. Einzelne Preise ändert der Fachauftrag Baukosten. Genau ein Vorgang je Antwort.",
    schema,
    auszug,
    vorschau,
    ausfuehren,
    stand: Some(stand),
    ruecknahme: Ruecknahme::Verlauf,
};

fn schema() -> Value {
    let (text, zahl) = (json!({"type": "string"}), json!({"type": "number"}));
    let v = |wert: &str, noetig: &[&str], felder: Value| variante("vorgang", wert, noetig, felder);
    json!({"anyOf": [
        v("vergleichen", &[], json!({"von": text, "bis": text})),
        v("stand_festhalten", &["name"], json!({"name": text, "variante": {"type": "integer"}})),
        v("stand_loeschen", &["name"], json!({"name": text})),
        v("budget", &[], json!({"betrag": zahl, "mit_aufschlaegen": {"type": "boolean"}})),
        v("kurs", &["waehrung"], json!({"waehrung": text, "euro": zahl, "quelle": text, "datum": text})),
    ]})
}

/// Das Preisverzeichnis gehört nicht zum Projekt, bestimmt aber die Beträge.
fn stand(p: &Plan) -> R<String> {
    Ok(katalog::fuer(&p.book).map_or(String::new(), |k| k.kopf.inhalt.clone()))
}

fn anteile(v: &Vergleich) -> Value {
    let a = v.anteile;
    json!({"mengen_eur": euro(a.menge), "preise_eur": euro(a.preis), "kurse_eur": euro(a.kurs), "neu_eur": euro(a.neu),
        "entfallen_eur": euro(a.entfallen), "preis_fehlte_eur": euro(a.luecke), "zusammen_eur": euro(a.summe())})
}
fn groesste(v: &Vergleich) -> Vec<&Posten> {
    let mut out: Vec<_> = v.posten.iter().collect();
    out.sort_by_key(|p| std::cmp::Reverse(p.anteile.summe().abs()));
    out
}

fn auszug(p: &Plan) -> R<Value> {
    let lv = p.leistungsverzeichnis();
    if lv.positionen.is_empty() {
        return Err("Im Projekt gibt es noch keine Bauteile, die Kosten verursachen.".into());
    }
    let c = &p.book.costs;
    let staende = c.leistungen.staende.iter().rev().map(|s| {
        json!({"name": s.name, "datum": s.datum, "netto_eur": s.kosten.as_ref().map(|k| euro(k.netto)),
            "variante": s.kosten.as_ref().and_then(|k| k.variante.clone())})
    });
    let v = vergleich(&p.doc, &p.book, None, None).ok();
    let posten = v.iter().flat_map(|v| groesste(v)).map(|q| {
        json!({"position": q.kurztext, "gewerk": q.gewerk, "art": q.art.titel(), "menge_eur": euro(q.anteile.menge),
            "preis_eur": euro(q.anteile.preis), "zusammen_eur": euro(q.anteile.summe()), "ohne_betrag": q.offen_neu})
    });
    let offen: BTreeSet<&str> = lv
        .positionen
        .iter()
        .filter_map(|q| q.fremd.as_ref())
        .filter(|f| f.kurs.is_none())
        .map(|f| f.waehrung.as_str())
        .collect();
    Ok(json!({
        "heute": {"netto_eur": euro(lv.netto), "positionen_ohne_betrag": lv.offen(), "umfang": lv.haus},
        "budget": c.fortschreibung.budget.map(|b| json!({"eur": euro(b.cent), "mit_aufschlaegen": b.mit_aufschlaegen})),
        "kurse": liste(c.fortschreibung.kurse.iter().map(|(w, k)| json!({"waehrung": w, "euro": rund(k.euro), "datum": k.datum})), 300),
        "waehrungen_ohne_kurs": offen,
        "staende": liste(staende, 700),
        "varianten": liste(varianten::liste(&p.book).into_iter().map(|v| json!({"nummer": v.nummer, "name": v.name})), 400),
        "seit_letztem_stand": v.as_ref().map(|v| json!({"stand": v.von.name, "anteile": anteile(v)})),
        "groesste_unterschiede": liste(posten, 1500),
    }))
}

fn budgettext(b: Option<Budget>) -> Option<String> {
    b.map(|b| {
        let art = if b.mit_aufschlaegen { "mit Nebenkosten und Mehrwertsteuer" } else { "netto" };
        format!("{} {art}", geld(b.cent))
    })
}
fn kurstext(k: Option<&Kurs>) -> Option<String> {
    k.map(|k| format!("{} EUR · {} · {}", k.euro.to_string().replace('.', ","), k.quelle, tag(&k.datum)))
}

fn auskunft(p: &Plan, von: Option<&str>, bis: Option<&str>) -> R<Vorschau> {
    let v = vergleich(&p.doc, &p.book, von, bis)?;
    let was = format!("{} gegenüber {}", v.bis.name, v.von.name);
    let mut out = Vorschau { betroffen: vec![was], auskunft: true, ..Default::default() };
    out.aenderungen.push(zeile("Baukosten netto", Some(geld(v.von.kosten.netto)), Some(geld(v.bis.kosten.netto))));
    for (was, c) in super::ausgabe::anteile(&v.anteile).into_iter().filter(|a| a.1 != 0) {
        out.aenderungen.push(zeile(was, None, Some(geld(c))));
    }
    for q in groesste(&v).into_iter().filter(|q| q.anteile.summe() != 0).take(8) {
        out.aenderungen.push(zeile(q.kurztext.clone(), None, Some(geld(q.anteile.summe()))));
    }
    if v.offen_neu() > 0 {
        out.unsicher.push(format!("{} Positionen haben in „{}“ keinen vollständigen Betrag.", v.offen_neu(), v.bis.name));
    }
    Ok(out)
}

fn vorschau(p: &Plan, text: &str) -> R<Vorschau> {
    let a = Auftrag::aus_json(text)?;
    if let Auftrag::Vergleichen { von, bis } = &a {
        return auskunft(p, von.as_deref(), bis.as_deref());
    }
    let neu = a.anwenden(&p.doc, &p.book, &heute())?;
    let mut out = Vorschau::default();
    match &a {
        Auftrag::StandFesthalten { name, .. } => {
            let s = neu.costs.leistungen.stand(name.trim()).ok_or("Der Stand fehlt.")?;
            let k = s.kosten.as_ref().ok_or("Die Kosten fehlen.")?;
            out.betroffen.push(match &k.variante {
                Some(v) => format!("Variante „{v}“, {} Positionen", s.positionen.len()),
                None => format!("Aktueller Entwurf, {} Positionen", s.positionen.len()),
            });
            out.aenderungen.push(zeile("Stand", None, Some(format!("{}, {}", s.name, tag(&s.datum)))));
            out.aenderungen.push(zeile("Baukosten netto", None, Some(geld(k.netto))));
            let offen = s.positionen.iter().filter(|q| q.teile.values().any(|t| t.cent.is_none())).count();
            if offen > 0 {
                out.unsicher.push(format!("{offen} Positionen haben noch keinen vollständigen Betrag. Sie bleiben im Stand offen."));
            }
        }
        Auftrag::StandLoeschen { name } => {
            out.betroffen.push(format!("Stand „{}“", name.trim()));
            let alt = p.book.costs.leistungen.stand(name.trim()).map(|s| format!("{}, {}", s.name, tag(&s.datum)));
            out.aenderungen.push(zeile("Stand", alt, None));
        }
        Auftrag::Budget { .. } => {
            out.betroffen.push("Baukosten des Projekts".into());
            let b = |c: &crate::detail::Book| budgettext(c.costs.fortschreibung.budget);
            out.aenderungen.push(zeile("Budget", b(&p.book), b(&neu)));
        }
        Auftrag::Kurs { waehrung, .. } => {
            let w = waehrung.trim().to_uppercase();
            out.betroffen.push(format!("Alle Preise in {w}"));
            let k = |c: &crate::detail::Book| kurstext(c.costs.fortschreibung.kurse.get(&w));
            out.aenderungen.push(zeile(format!("Kurs für 1 {w}"), k(&p.book), k(&neu)));
            let netto = |b: &crate::detail::Book| {
                geld(crate::leistungsverzeichnis::auftrag::aus_modell(&p.doc, b).netto)
            };
            out.aenderungen.push(zeile("Baukosten netto", Some(netto(&p.book)), Some(netto(&neu))));
        }
        // Oben schon beantwortet.
        Auftrag::Vergleichen { .. } => {}
    }
    Ok(out)
}

fn ausfuehren(p: &mut Plan, text: &str) -> R<String> {
    Auftrag::aus_json(text)?.ausfuehren(p)
}
