//! STR-09 · Abfangungen im Verzeichnis der Fachaufträge. Der Fachteil ist der
//! [`Auftrag`] selbst, das Fenster sendet denselben.
use super::{auswerten, kennung, Abfangungen, Auftrag, Auswertung, R};
use crate::{
    agent::fachauftraege::{liste, rund, variante, zeile, Fachauftrag, Ruecknahme, Vorschau},
    app::Plan,
    erschliessung::zahl,
    mitrechnung::Modellstand,
    werkbereich::ergaenzen::objekt,
};
use serde_json::{json, Value};
use std::sync::atomic::AtomicBool;

pub(crate) static FACHAUFTRAG: Fachauftrag = Fachauftrag {
    name: "abfangung",
    titel: "Abfangung im Umbau",
    beschreibung: "Standzeit und belegtes Eigengewicht einer Abfangung sowie den Abbruchtag einer Bestandswand bearbeiten. Die Vorschau nennt Stellen, an denen einer Decke während des Umbaus das Auflager fehlt.",
    anleitung: "Fachauftrag Abfangung. Alle Maße in Metern, „ebene“ ist die Geschossnummer ab 0 und nennt das Geschoss, in dem die Abfangung steht. „a“ und „b“ sind Anfang und Ende im Grundriss. „vorschlagen“ setzt an allen gemeldeten Lücken die fehlenden Abfangungen, nutze es, wenn keine Lage genannt ist. „aendern“ braucht die vollständige „angabe“, übernimm nicht genannte Werte unverändert aus dem Auszug. „abbruchtag“ setzt den ausdrücklich genannten Bautag „tag“ ab 1 für eine bekannte „wand“ aus „abbruchwaende“. „termin_loeschen“ entfernt nur diesen Termin. „eigengewicht“ ist die Linienlast einschließlich Stützen in kN/m mit „kn_m“ und „beleg“. „abstand“ der Stützen, „eigengewicht“, „tragkraft“ und „bautage“ nur eintragen, wenn sie im Auftrag stehen, nie schätzen. „tragkraft“ gilt je Stütze in kN und braucht einen „beleg“. Genau ein Vorgang je Antwort. Auflagerkräfte und Auslastung rechnet das Programm. Triff keine Aussage, dass der Umbau sicher ist.",
    schema,
    auszug,
    vorschau,
    ausfuehren,
    stand: None,
    ruecknahme: Ruecknahme::Verlauf,
};

fn schema() -> Value {
    let (zahl, text) = (json!({"type": "number"}), json!({"type": "string"}));
    let ganz = json!({"type": "integer"});
    let ort = objekt(&["x", "y"], json!({"x": zahl, "y": zahl}));
    let tragkraft = objekt(&["kn", "beleg"], json!({"kn": zahl, "beleg": text}));
    let eigengewicht = objekt(&["kn_m", "beleg"], json!({"kn_m": zahl, "beleg": text}));
    let angabe = objekt(
        &["ebene", "a", "b"],
        json!({"ebene": ganz, "a": ort, "b": ort, "abstand": zahl, "tragkraft": tragkraft, "eigengewicht": eigengewicht,
            "bautage": {"type": "array", "items": ganz}}),
    );
    let v = |wert: &str, noetig: &[&str], felder: Value| variante("vorgang", wert, noetig, felder);
    json!({"anyOf": [
        v("setzen", &["angabe"], json!({"angabe": angabe})),
        v("aendern", &["abfangung", "angabe"], json!({"abfangung": text, "angabe": angabe})),
        v("entfernen", &["abfangung"], json!({"abfangung": text})),
        v("abbruchtag", &["wand", "tag"], json!({"wand": text, "tag": ganz})),
        v("termin_loeschen", &["wand"], json!({"wand": text})),
        v("vorschlagen", &[], json!({})),
    ]})
}
fn lesen(text: &str) -> R<Auftrag> {
    serde_json::from_str(text).map_err(|e| format!("Der Auftrag ist unlesbar: {e}"))
}
/// Nur Auflager und Spannweiten, damit die Vorschau sofort da ist.
fn stand(m: &Modellstand) -> R<Option<Auswertung>> {
    auswerten(m, None, &AtomicBool::new(false))
}

fn auszug(p: &Plan) -> R<Value> {
    let b = &p.book;
    let geschosse = (0..b.house.as_ref().map_or(1, |h| h.levels.len()))
        .map(|i| json!({"ebene": i, "name": b.level_name(i)}));
    let da = b.abfangungen.liste.iter().map(|a| json!({"abfangung": kennung(a.id), "angabe": a.angabe}));
    let mut waende = vec![];
    let (mut luecken, mut hinweis) = (vec![], None);
    match stand(&p.umbaumodell()) {
        Ok(Some(a)) => {
            waende = a.waende;
            for l in &a.vergleich.luecken {
                let linie = l.linie.map(|q| q.map(rund));
                luecken.push(json!({"ebene": l.geschoss, "linie": linie, "laenge": rund(l.laenge),
                    "nur_eine_seite_abgefangen": l.einseitig}));
            }
        }
        Ok(None) => hinweis = Some("Kein Eingriff in tragende Bauteile oder kein Bestand festgehalten.".to_string()),
        Err(grund) => hinweis = Some(grund),
    }
    Ok(json!({
        "bestand_festgehalten": !b.phases.is_empty(),
        "geschosse": liste(geschosse, 700),
        "abfangungen": liste(da, 2500),
        "abbruchwaende": liste(waende.iter().map(|w|json!({"wand":w,"tag":b.abfangungen.abbruch.get(w).map(|t|t.tag)})),1500),
        "termine": liste(b.abfangungen.abbruch.iter().map(|(w,t)|json!({"wand":w,"tag":t.tag})),1000),
        "ohne_auflager_im_umbau": liste(luecken.into_iter(), 1500),
        "hinweis": hinweis,
    }))
}

fn eintraege(a: &Abfangungen) -> Vec<(u32, String)> {
    let text = |a: &super::Angabe| {
        let ort = |p: crate::kern::Pt| format!("{} | {}", zahl(p.x, 2), zahl(p.y, 2));
        let mut t = format!("Ebene {}, von {} nach {} m", a.ebene, ort(a.a), ort(a.b));
        if let Some(x) = a.abstand {
            t += &format!(", Stützen alle {} m", zahl(x, 2));
        }
        if let Some(k) = &a.tragkraft {
            t += &format!(", je {} kN ({})", zahl(k.kn, 1), k.beleg);
        }
        if let Some(g) = &a.eigengewicht {
            t += &format!(", Eigengewicht {} kN/m ({})", zahl(g.kn_m, 3), g.beleg);
        }
        if let Some([von, bis]) = a.bautage {
            t += &format!(", Bautag {von} bis {bis}");
        }
        t
    };
    a.liste.iter().map(|a| (a.id, text(&a.angabe))).collect()
}
fn vorschau(p: &Plan, text: &str) -> R<Vorschau> {
    let mut m = p.umbaumodell();
    let (neu, _) = lesen(text)?.anwenden(&m)?;
    if neu == m.book.abfangungen {
        return Err("Daran ändert sich nichts.".into());
    }
    let (alt, danach) = (eintraege(&m.book.abfangungen), eintraege(&neu));
    let zu = |l: &[(u32, String)], id: u32| l.iter().find(|x| x.0 == id).map(|x| x.1.clone());
    let ids: std::collections::BTreeSet<u32> = alt.iter().chain(&danach).map(|x| x.0).collect();
    let mut v = Vorschau::default();
    for id in ids {
        let (vorher, nachher) = (zu(&alt, id), zu(&danach, id));
        if vorher != nachher {
            let titel = format!("Abfangung {}", kennung(id));
            v.betroffen.push(titel.clone());
            v.aenderungen.push(zeile(titel, vorher, nachher));
        }
    }
    let vorher = &m.book.abfangungen.abbruch;
    let wände: std::collections::BTreeSet<_> = vorher.keys().chain(neu.abbruch.keys()).collect();
    for wand in wände {
        if vorher.get(wand) != neu.abbruch.get(wand) {
            let titel = format!("Wand {wand} · Abbruch");
            let tag = |v: &super::Termin| format!("ab Bautag {} · {} verbleibende Abschnitte", v.tag, v.reste.len());
            v.betroffen.push(titel.clone());
            v.aenderungen.push(zeile(titel, vorher.get(wand).map(tag), neu.abbruch.get(wand).map(tag)));
        }
    }
    m.book.abfangungen = neu;
    match stand(&m) {
        Ok(Some(a)) => {
            v.unsicher.extend(a.meldungen.iter().filter(|x| x.stufe > crate::mitrechnung::Stufe::Info).map(|x| x.text.clone()));
            v.unsicher.extend(a.offen);
        }
        Ok(None) => v.unsicher.push("Ohne festgehaltenen Bestand ist der Umbau nicht geprüft.".into()),
        Err(grund) => v.unsicher.push(grund),
    }
    Ok(v)
}
fn ausfuehren(p: &mut Plan, text: &str) -> R<String> {
    lesen(text)?.ausfuehren(p)
}
