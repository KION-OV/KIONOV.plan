//! KI-10 · Eintrag der Blender-Rückgabe ins Verzeichnis der Fachaufträge.
//! Ausgeführt wird der unveränderte [`Vorgang`]. Für eine Übernahme gilt die
//! Prüfung, die im Fenster „Blender“ geladen ist.
use super::rueckgabe::Stand;
use super::vorgang::Vorgang;
use super::*;
use crate::agent::fachauftraege::{liste, variante, zeile, Fachauftrag, Ruecknahme, Vorschau};
use crate::app::Plan;
use serde_json::{json, Value};

pub(crate) static FACHAUFTRAG: Fachauftrag = Fachauftrag {
    name: "blender_rueckgabe",
    titel: "Blender-Rückgabe",
    beschreibung: "Geänderte Teile einer geprüften Rückgabe als Varianten übernehmen, Varianten zeigen, umbenennen oder entfernen. Originale bleiben unverändert.",
    anleitung: "Fachauftrag Blender-Rückgabe. „uebernehmen“ legt aus geänderten Teilen der geprüften Rückgabe neue Varianten an, „teile“ sind die Nummern aus „daten“ mit „uebernehmbar“ true. Ohne geprüfte Rückgabe ist das nicht möglich, bitte dann um das Laden der Datei. „zeigen“ blendet eine Variante ein oder aus. „entfernen“ und „abgabe_entfernen“ nur bei ausdrücklichem Auftrag. Nenne Hinweise der Prüfung unter „unsicherheiten“.",
    schema,
    auszug,
    vorschau,
    ausfuehren,
    stand: Some(pruefstand),
    ruecknahme: Ruecknahme::Verlauf,
};

fn schema() -> Value {
    let text = json!({"type": "string"});
    let v = |wert: &str, noetig: &[&str], felder: Value| variante("vorgang", wert, noetig, felder);
    json!({"anyOf": [
        v("uebernehmen", &["teile"],
            json!({"teile": {"type": "array", "items": {"type": "integer"}}})),
        v("zeigen", &["variante", "sichtbar"],
            json!({"variante": text, "sichtbar": {"type": "boolean"}})),
        v("umbenennen", &["variante", "name"], json!({"variante": text, "name": text})),
        v("entfernen", &["variante"], json!({"variante": text})),
        v("abgabe_entfernen", &["abgabe"], json!({"abgabe": text})),
    ]})
}

/// Welche Rückgabe gerade geprüft vorliegt. Eine neu geladene Datei ist ein
/// neuer Stand, auch mit gleichem Namen und gleicher Abgabe.
fn pruefstand(p: &Plan) -> R<String> {
    Ok(p.blender.pruefung().map_or_else(String::new, |q| {
        format!(
            "{:p} · {} · {} · {}",
            std::sync::Arc::as_ptr(&q),
            q.projekt,
            q.abgabe,
            q.stand
        )
    }))
}

/// Namen, Nummern und Prüfergebnis. Netze, Punkte und Dateinamen bleiben auf
/// dem Rechner.
fn auszug(p: &Plan) -> R<Value> {
    let b = &p.book.blender;
    if b.is_empty() {
        return Err("Es gibt noch keine Abgabe an Blender und keine Variante.".into());
    }
    let pruefung = p.blender.pruefung();
    let teile = pruefung.iter().flat_map(|q| {
        q.zeilen.iter().map(move |z| {
            json!({"teil": z.nr, "name": z.name, "stand": z.stand.titel(),
                "uebernehmbar": q.uebernehmbar(z.nr),
                "hinweise": z.fehler.iter().chain(&z.hinweise).collect::<Vec<_>>()})
        })
    });
    let varianten = b
        .varianten
        .iter()
        .map(|v| json!({"variante": v.id, "name": v.name, "sichtbar": v.sichtbar}));
    let abgaben = b
        .abgaben
        .iter()
        .map(|a| json!({"abgabe": a.id, "teile": a.teile.len()}));
    let sperren = pruefung.as_ref().map(|q| q.sperren.clone());
    Ok(json!({
        "rueckgabe_geprueft": pruefung.is_some(),
        "sperren": sperren.unwrap_or_default(),
        "teile": liste(teile, 1300),
        "varianten": liste(varianten, 1300),
        "abgaben": liste(abgaben, 500),
    }))
}

fn sichtbar(v: &Variante) -> String {
    let was = if v.sichtbar {
        "eingeblendet"
    } else {
        "ausgeblendet"
    };
    format!("{} · {was}", v.name)
}

fn vorschau(p: &Plan, text: &str) -> R<Vorschau> {
    let vorgang = Vorgang::aus_json(text)?;
    let pruefung = p.blender.pruefung();
    let uebernahme = matches!(vorgang, Vorgang::Uebernehmen { .. });
    if uebernahme
        && pruefung
            .as_ref()
            .is_some_and(|q| q.stand != p.revision.current())
    {
        return Err("Das Projekt hat sich seit der Prüfung geändert. Datei erneut prüfen.".into());
    }
    let heute = crate::ausgabe::calendar();
    let (neu, _) = vorgang.anwenden(&p.book, pruefung.as_deref(), &heute)?;
    let (alt, neu) = (&p.book.blender, &neu.blender);
    let mut v = Vorschau::default();
    for x in &alt.varianten {
        let y = neu.varianten.iter().find(|y| y.id == x.id);
        if y != Some(x) {
            v.betroffen.push(x.name.clone());
            v.aenderungen.push(zeile(
                format!("Variante {}", x.name),
                Some(sichtbar(x)),
                y.map(sichtbar),
            ));
        }
    }
    let frisch = neu
        .varianten
        .iter()
        .filter(|y| !alt.varianten.iter().any(|x| x.id == y.id));
    for y in frisch {
        v.betroffen.push(y.name.clone());
        let z = pruefung.as_ref().and_then(|q| q.zeile(y.teil));
        let vergleich = z
            .and_then(|z| z.vergleich.as_ref())
            .map_or_else(|| Stand::Geaendert.titel().to_owned(), |v| v.text());
        v.aenderungen
            .push(zeile(format!("Neu: {}", y.name), None, Some(vergleich)));
        let Some(z) = z else { continue };
        v.unsicher.extend(z.hinweise.iter().cloned());
        if z.nachher.as_ref().is_some_and(|n| !n.geschlossen()) {
            v.unsicher.push(format!(
                "{} ist kein geschlossener Körper. Das Volumen ist nicht belastbar.",
                z.name
            ));
        }
    }
    for a in &alt.abgaben {
        if neu.abgabe(&a.id).is_none() {
            let titel = format!("Abgabe {}", a.id);
            v.betroffen.push(titel.clone());
            v.aenderungen
                .push(zeile(titel, Some(format!("{} Teile", a.teile.len())), None));
            v.unsicher
                .push("Die abgegebene Datei lässt sich danach nicht mehr zurückgeben.".into());
        }
    }
    if uebernahme {
        let hinweise = pruefung.iter().flat_map(|q| q.hinweise.iter().cloned());
        v.unsicher.extend(hinweise);
    }
    Ok(v)
}

fn ausfuehren(p: &mut Plan, text: &str) -> R<String> {
    p.blender_json(text)
}

#[cfg(test)]
mod pruefung {
    use super::super::tests::{bezug_bank_sockel, heben, projekt, zurueck};
    use super::*;
    use crate::agent::fachauftraege::{
        probe::{self, Fall},
        Stand as Modellstand,
    };

    /// Geprüfte Rückgabe, in der nur die Bank geändert ist.
    fn plan() -> Box<Plan> {
        let mut p = projekt();
        let mut d = bezug_bank_sockel(&mut p);
        heben(&mut d[1], 0.5);
        let q = zurueck(&p, &d);
        p.blender.laden(q);
        p
    }
    fn uebernehmen(nr: u32) -> Value {
        json!({"vorgang": "uebernehmen", "teile": [nr]})
    }

    #[test]
    fn agentenauftrag_von_der_antwort_bis_zur_ruecknahme() {
        let mut p = plan();
        let koerper = p.book.solids.clone();
        let v = probe::ablauf(
            &mut p,
            &Fall {
                fach: &FACHAUFTRAG,
                gut: uebernehmen(1),
                unbekannt: uebernehmen(77),
                stand: |p| p.book.blender.varianten.len(),
            },
        );
        assert_eq!(v.betroffen, ["Bank süd · Variante 1"]);
        assert!(v.aenderungen[0]
            .nachher
            .as_ref()
            .unwrap()
            .contains("verschoben"));
        assert!(p.book.solids == koerper, "Das Original bleibt unverändert");
    }

    #[test]
    fn neu_geladene_rueckgabe_ist_ein_neuer_stand() {
        let mut p = plan();
        let vorher = Modellstand::neu(&p, &FACHAUFTRAG).unwrap();
        // Der alte Stand lebt weiter, die Adresse kann nicht neu vergeben sein.
        let alt = p.blender.pruefung();
        let q = alt.as_deref().unwrap().clone();
        p.blender.laden(Ok(q));
        assert_ne!(Modellstand::neu(&p, &FACHAUFTRAG).unwrap(), vorher);
        assert!(!auszug(&p).unwrap().to_string().contains(".obj"));
    }
}
