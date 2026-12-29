//! STR-02 · Stabmodell im Verzeichnis der Fachaufträge. Der Fachteil ist der
//! [`Auftrag`] selbst, das Fenster sendet denselben.
use super::{auswerten, kennung, Angaben, Auftrag, Modell, Zustand, R};
use crate::{
    agent::fachauftraege::{liste, rund, variante, zeile, Fachauftrag, Ruecknahme, Vorschau},
    app::Plan,
    erschliessung::zahl,
    werkbereich::ergaenzen::objekt,
};
use ::tragwerk::stabmodell::{GEBRAUCH, TRAGFAEHIGKEIT};
use serde_json::{json, Value};
use std::{collections::BTreeMap, sync::atomic::AtomicBool};

pub(crate) static FACHAUFTRAG: Fachauftrag = Fachauftrag {
    name: "stabmodell",
    titel: "Stabmodell aus Stützen und Trägern",
    beschreibung: "Anschlüsse von Stützen und Trägern gelenkig oder biegesteif setzen, die waagrechte Halterung durch die Decke angeben und einzelne Zusatzlasten eintragen. Die Vorschau zeigt, ob das System steht, und die wichtigsten Schnittgrößen.",
    anleitung: "Fachauftrag Stabmodell. Bauteile heißen S-01 (Stütze) oder T-01 (Träger), nimm nur Kennungen aus dem Auszug. „anschluss“ setzt beide Enden zugleich, beim Träger Anfang und Ende, bei der Stütze Fuß und Kopf. Übernimm das nicht genannte Ende unverändert aus dem Auszug. „halterung“ sagt, ob die Decke über dem Geschoss „ebene“ (ab 0 gezählt) die Stützenköpfe in X und in Y hält. „last“ setzt eine Einzellast in kN, „stelle“ zählt in m vom Anfang des Trägers oder vom Fuß der Stütze, „kraft_unten“ wirkt nach unten. Größe, Stelle und Quelle der Last nur eintragen, wenn sie im Auftrag stehen, nie schätzen. Genau ein Vorgang je Antwort. Schnittgrößen, Verformung und Auflagerkräfte rechnet das Programm. Triff keine Aussage, dass das Tragwerk sicher ist.",
    schema,
    auszug,
    vorschau,
    ausfuehren,
    stand: None,
    ruecknahme: Ruecknahme::Verlauf,
};

fn schema() -> Value {
    let (zahl, text) = (json!({"type": "number"}), json!({"type": "string"}));
    let (ganz, ja) = (json!({"type": "integer"}), json!({"type": "boolean"}));
    // Dieselben geschlossenen Objekte wie bei allen Fachaufträgen.
    let v = |wert: &str, noetig: &[&str], felder: Value| variante("vorgang", wert, noetig, felder);
    let last = ["name", "bauteil", "stelle", "kraft_x", "kraft_y", "kraft_unten", "veraenderlich", "quelle"];
    json!({"anyOf": [
        v("anschluss", &["bauteil", "anfang_biegesteif", "ende_biegesteif"],
            json!({"bauteil": text, "anfang_biegesteif": ja, "ende_biegesteif": ja})),
        v("halterung", &["ebene", "x", "y"], json!({"ebene": ganz, "x": ja, "y": ja})),
        v("last", &last, json!({"name": text, "bauteil": text, "stelle": zahl, "kraft_x": zahl, "kraft_y": zahl,
            "kraft_unten": zahl, "veraenderlich": ja, "quelle": text})),
        v("last_entfernen", &["name"], json!({"name": text})),
    ]})
}
fn lesen(text: &str) -> R<Auftrag> {
    serde_json::from_str(text).map_err(|e| format!("Der Auftrag ist unlesbar: {e}"))
}

fn auszug(p: &Plan) -> R<Value> {
    let b = &p.book;
    let a = &b.stabmodell;
    let enden = |k: String| a.enden.get(&k).copied().unwrap_or_default();
    let stuetzen = b.tragwerk.stuetzen.iter().map(|(id, s)| {
        let [fuss, kopf] = enden(format!("stuetze/{id}"));
        json!({"bauteil": s.kennung(), "ebene": s.ebene, "x": rund(s.fuss.x), "y": rund(s.fuss.y),
            "anfang_biegesteif": fuss, "ende_biegesteif": kopf})
    });
    let traeger = b.tragwerk.traeger.iter().map(|(id, t)| {
        let [anfang, ende] = enden(format!("traeger/{id}"));
        json!({"bauteil": t.kennung(), "ebene": t.ebene, "laenge": rund(t.laenge()),
            "a": [rund(t.a.x), rund(t.a.y)], "b": [rund(t.b.x), rund(t.b.y)],
            "anfang_biegesteif": anfang, "ende_biegesteif": ende})
    });
    let geschosse = (0..b.house.as_ref().map_or(1, |h| h.levels.len())).map(|i| {
        let frei = a.frei.get(&i).copied().unwrap_or_default();
        json!({"ebene": i, "name": b.level_name(i), "decke_haelt_x": !frei[0], "decke_haelt_y": !frei[1]})
    });
    let lasten = a.lasten.iter().map(|l| {
        json!({"name": l.name, "bauteil": kennung(&l.bauteil), "stelle": rund(l.stelle),
            "kraft": objekt_kraft(l.kraft), "veraenderlich": l.veraenderlich, "quelle": l.quelle})
    });
    Ok(json!({
        "stuetzen": liste(stuetzen, 2500),
        "traeger": liste(traeger, 2500),
        "geschosse": liste(geschosse, 700),
        "zusatzlasten": liste(lasten, 1500),
    }))
}
fn objekt_kraft([x, y, unten]: [f64; 3]) -> Value {
    json!({"x": rund(x), "y": rund(y), "unten": rund(unten)})
}

/// Angaben als Text je Gegenstand, für den Vergleich vorher und nachher.
fn eintraege(b: &crate::detail::Book, a: &Angaben) -> BTreeMap<String, String> {
    let mut aus = BTreeMap::new();
    let art = |s: bool| if s { "biegesteif" } else { "gelenkig" };
    for (k, [x, y]) in &a.enden {
        aus.insert(format!("Anschluss {}", kennung(k)), format!("{} und {}", art(*x), art(*y)));
    }
    for (e, [x, y]) in &a.frei {
        let ja = |frei: bool| if frei { "frei" } else { "gehalten" };
        aus.insert(format!("Halterung {}", b.level_name(*e)), format!("X {}, Y {}", ja(*x), ja(*y)));
    }
    for l in &a.lasten {
        let [x, y, unten] = l.kraft;
        let art = if l.veraenderlich { "veränderlich" } else { "ständig" };
        aus.insert(
            format!("Zusatzlast {}", l.name),
            format!(
                "{} bei {} m, X {} kN, Y {} kN, nach unten {} kN, {art} ({})",
                kennung(&l.bauteil),
                zahl(l.stelle, 2),
                zahl(x, 1),
                zahl(y, 1),
                zahl(unten, 1),
                l.quelle
            ),
        );
    }
    aus
}
/// Ein Satz je Stabmodell, das die Änderung betrifft.
fn befund(m: &Modell) -> Option<String> {
    let w = match &m.zustand {
        Zustand::Beweglich(b) => return Some(format!("{} {}", b.text, b.rat)),
        Zustand::Offen(grund) => return Some(grund.clone()),
        Zustand::Gerechnet(w) => w,
    };
    let teile: Vec<String> = m
        .auflagerstellen
        .keys()
        .filter_map(|k| {
            let v = w.verlaeufe.get(k)?;
            let moment = v.groesster(TRAGFAEHIGKEIT, |s| s.m[0])[1];
            let weg = v.groesster(GEBRAUCH, |s| s.w)[1];
            Some(format!("{}: größtes Moment {} kNm, Durchbiegung {} mm", kennung(k), zahl(moment, 1), zahl(weg, 1)))
        })
        .collect();
    (!teile.is_empty()).then(|| teile.join(". "))
}

fn vorschau(p: &Plan, text: &str) -> R<Vorschau> {
    let auftrag = lesen(text)?;
    let mut m = p.stabstand();
    let (neu, _) = auftrag.anwenden(&m.book)?;
    if neu == m.book.stabmodell {
        return Err("Daran ändert sich nichts.".into());
    }
    let (alt, danach) = (eintraege(&m.book, &m.book.stabmodell), eintraege(&m.book, &neu));
    let mut v = Vorschau::default();
    let namen: std::collections::BTreeSet<&String> = alt.keys().chain(danach.keys()).collect();
    for n in namen {
        let (vorher, nachher) = (alt.get(n).cloned(), danach.get(n).cloned());
        if vorher != nachher {
            v.betroffen.push(n.clone());
            v.aenderungen.push(zeile(n.clone(), vorher, nachher));
        }
    }
    let ziel = match &auftrag {
        Auftrag::Anschluss { bauteil, .. } | Auftrag::Last { bauteil, .. } => Some(super::schluessel(&m.book, bauteil)?),
        _ => None,
    };
    let ebene = match &auftrag {
        Auftrag::Halterung { ebene, .. } => Some(*ebene),
        _ => None,
    };
    m.book.stabmodell = neu;
    match auswerten(&m, &AtomicBool::new(false)) {
        Ok(modelle) => {
            for s in modelle.iter().flatten() {
                let betrifft = ziel.as_ref().is_some_and(|z| s.staebe.iter().any(|t| &t.bauteil == z)) || ebene == Some(s.geschoss);
                if betrifft {
                    v.unsicher.extend(befund(s));
                    v.unsicher.extend(s.offen.iter().cloned());
                }
            }
        }
        Err(grund) => v.unsicher.push(grund),
    }
    Ok(v)
}
fn ausfuehren(p: &mut Plan, text: &str) -> R<String> {
    lesen(text)?.ausfuehren(p)
}
