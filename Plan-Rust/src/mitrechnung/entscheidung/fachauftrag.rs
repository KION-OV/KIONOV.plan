//! Eintrag ins Verzeichnis der Fachaufträge. Der KI-Agent sieht dieselben
//! Ergebnisse wie die Oberfläche und nutzt dieselben Vorgänge.
use super::{
    antwort::Auskunft,
    vergleich::{fachname, Gesamtstand, Lage, FAECHER},
    vorgang::{daemmdicke, Vorgang},
    R,
};
use crate::{
    agent::fachauftraege::{bauteile, liste, rund, variante, zeile, Fachauftrag, Ruecknahme, Vorschau},
    app::Plan,
    kern::Kind,
    phasen::varianten,
};
use serde_json::{json, Value};

pub(crate) static FACHAUFTRAG: Fachauftrag = Fachauftrag {
    name: "entscheidungen",
    titel: "Entscheidungen und Varianten",
    beschreibung: "Erklären, wie sich ein Schritt oder eine Variante auf Kosten, Statik, Energie und Raumluft auswirkt. Entwürfe merken und übernehmen, Fensterbreite oder Dämmung ändern.",
    anleitung: "Fachauftrag Entscheidungen. Fragen nach dem Grund oder der Wirkung einer Änderung beantwortest du hier und verweist nicht auf ein Fachmodul, denn die Ergebnisse liegen schon vor. Nutze dafür „erklaeren“: ohne Angaben für den letzten Schritt, mit „von“ und „nach“ für zwei Varianten. 0 ist der aktuelle Entwurf. Nenne im Anlass nur Zahlen aus „daten“, rechne nichts selbst und schätze nichts. Steht ein Fach auf „offen“ oder „rechnet“, sage das. Eine Summe mit Einträgen unter „fehlt“ ist unvollständig und kein Gesamtpreis. Vergib keine Gesamtnote. Wird ein Fach besser und ein anderes schlechter, nenne beides. „merken“ legt den aktuellen Entwurf als Variante ab. „uebernehmen“ ersetzt den Entwurf durch eine Variante, der bisherige bleibt als Sicherung. „fensterbreite“ in Metern als Rohbaumaß, die Mitte bleibt stehen. „daemmung“ in Millimetern von 40 bis 260.",
    schema,
    auszug,
    vorschau,
    ausfuehren,
    stand: None,
    ruecknahme: Ruecknahme::Verlauf,
};

fn schema() -> Value {
    let (zahl, ganz) = (json!({"type": "number"}), json!({"type": "integer"}));
    json!({"anyOf": [
        variante("vorgang", "erklaeren", &[], json!({"von": ganz, "nach": ganz})),
        variante("vorgang", "merken", &["name"], json!({"name": {"type": "string"}})),
        variante("vorgang", "uebernehmen", &["variante"], json!({"variante": ganz})),
        variante("vorgang", "fensterbreite", &["geschoss", "fenster", "breite"],
            json!({"geschoss": ganz, "fenster": ganz, "breite": zahl})),
        variante("vorgang", "daemmung", &["geschoss", "wand", "dicke"],
            json!({"geschoss": ganz, "wand": ganz, "dicke": zahl})),
    ]})
}

fn werte(g: &Gesamtstand) -> Value {
    let v = FAECHER.iter().map(|f| {
        let name = fachname(*f);
        match g.lage(*f) {
            Lage::Da(s) => {
                let w: Vec<_> = s
                    .werte
                    .iter()
                    .take(3)
                    .map(|w| json!({"name": w.name, "wert": rund(w.wert), "einheit": w.einheit}))
                    .collect();
                json!({"fach": name, "werte": w, "fehlt": s.offen.iter().take(3).collect::<Vec<_>>()})
            }
            Lage::Offen(s) => {
                json!({"fach": name, "stand": "offen", "fehlt": s.offen.iter().take(3).collect::<Vec<_>>()})
            }
            Lage::Fehler(_) => json!({"fach": name, "stand": "nicht gerechnet"}),
            Lage::Ausstehend | Lage::Veraltet(_) => json!({"fach": name, "stand": "rechnet"}),
        }
    });
    liste(v, 1000)
}

/// Nur Kennzahlen, Namen und Maße, die für die Entscheidung nötig sind.
fn auszug(p: &Plan) -> R<Value> {
    let (e, revision) = (&p.entscheidungen, p.modellrevision());
    let schritt = e.verfolger.schritt(revision).map(|(a, b)| {
        let s = Auskunft::schritt(a, b);
        let zeilen = s.angaben.iter().map(|(t, v, n)| json!({"was": t, "vorher": v, "jetzt": n}));
        json!({"was": s.was, "zahlen": liste(zeilen, 700), "offen": liste(s.offen.iter().map(|o| json!(o)), 400)})
    });
    let varianten = varianten::liste(&p.book).into_iter().map(|v| {
        let g = e.ergebnisse.get(&v.nummer).and_then(|g| g.as_ref().ok()).map(werte);
        json!({"nummer": v.nummer, "name": v.name, "ergebnis": g})
    });
    let geschoss = p.book.index();
    let fenster = bauteile(p, |i| i.kind == Kind::Window)
        .into_iter()
        .map(|i| json!({"nummer": i.id, "breite": rund(i.a.dist(i.b)), "wand": i.host}));
    let waende = bauteile(p, |i| i.kind == Kind::Wall).into_iter().filter_map(|i| {
        let mm = daemmdicke(&p.doc, &p.book, geschoss, i.id).ok()?;
        Some(json!({"nummer": i.id, "daemmung": rund(mm)}))
    });
    Ok(json!({
        "geschoss": geschoss,
        "entwurf": e.verfolger.heute(revision).map(|l| werte(&l.ergebnis)),
        "letzter_schritt": schritt,
        "varianten": liste(varianten, 1000),
        "fenster": liste(fenster, 400),
        "waende": liste(waende, 300),
    }))
}

fn lesen(text: &str) -> R<Vorgang> {
    serde_json::from_str(text).map_err(|e| format!("Der Auftrag ist nicht lesbar. {e}"))
}
/// Name und Ergebnis eines Stands, der schon gerechnet ist.
fn gerechnet(p: &Plan, nummer: u32) -> R<(String, &Gesamtstand)> {
    let e = &p.entscheidungen;
    if nummer == 0 {
        let l = e.verfolger.heute(p.modellrevision()).ok_or("Der aktuelle Entwurf wird noch gerechnet.")?;
        return Ok(("Aktueller Entwurf".into(), &l.ergebnis));
    }
    let v = varianten::variante(&p.book, nummer)?;
    match e.ergebnisse.get(&nummer) {
        Some(Ok(g)) => Ok((v.name, g)),
        Some(Err(f)) => Err(format!("Variante „{}“ lässt sich nicht rechnen. {f}", v.name)),
        None => Err(format!(
            "Variante „{}“ ist noch nicht gerechnet. Bitte den Bereich „Entscheidungen“ öffnen und dort auswählen.",
            v.name
        )),
    }
}
fn auskunft(p: &Plan, von: Option<u32>, nach: Option<u32>) -> R<Vorschau> {
    let a = if von.is_none() && nach.is_none() {
        let (a, b) = p
            .entscheidungen
            .verfolger
            .schritt(p.modellrevision())
            .ok_or("Zum letzten Schritt liegt noch kein vollständiges Ergebnis vor.")?;
        Auskunft::schritt(a, b)
    } else {
        let ((x, a), (y, b)) = (gerechnet(p, von.unwrap_or(0))?, gerechnet(p, nach.unwrap_or(0))?);
        Auskunft::neu(format!("{y} gegenüber {x}"), [&x, &y], a, b)
    };
    let mut aenderungen = vec![zeile("Vergleich", None, Some(a.was.clone()))];
    aenderungen.extend(a.angaben.into_iter().map(|(t, v, n)| zeile(t, v, n)));
    Ok(Vorschau { betroffen: vec![a.was], aenderungen, unsicher: a.offen, auskunft: true })
}

fn vorschau(p: &Plan, text: &str) -> R<Vorschau> {
    let v = lesen(text)?;
    if let Vorgang::Erklaeren { von, nach } = v {
        return auskunft(p, von, nach);
    }
    let f = v.folge(&p.doc, &p.book)?;
    v.erproben(&p.doc, &p.book, p.linked)?;
    let mut out = Vorschau {
        betroffen: vec![f.bauteil.clone()],
        aenderungen: vec![zeile(format!("{} · {}", f.bauteil, f.merkmal), Some(f.vorher), Some(f.nachher))],
        ..Default::default()
    };
    if matches!(v, Vorgang::Merken { .. }) {
        return Ok(out);
    }
    match p.entscheidungen.wirkung_von(&v, p.modellrevision()) {
        Some(w) => {
            for f in &w.faecher {
                for w in f.werte.iter().filter(|w| w.geaendert()) {
                    let t = |x: Option<f64>| x.map(|x| super::zahl::betrag(x, &w.einheit));
                    out.aenderungen.push(zeile(format!("{} · {}", fachname(f.fach), w.name), t(w.vorher), t(w.nachher)));
                }
                if let Some(g) = f.grundtext(["heute", "danach"]) {
                    out.unsicher.push(format!("{}: {g}", fachname(f.fach)));
                }
            }
            out.unsicher.extend(w.zielkonflikt());
        }
        None => out.unsicher.push(
            "Die Wirkung auf Kosten, Statik, Energie und Raumluft ist noch nicht gerechnet. Sie steht nach der Übernahme über den Kennzahlen."
                .into(),
        ),
    }
    Ok(out)
}
fn ausfuehren(p: &mut Plan, text: &str) -> R<String> {
    let v = lesen(text)?;
    p.entscheidung_ausfuehren(&v)
}
