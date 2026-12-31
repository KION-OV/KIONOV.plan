//! Lokale Funktionsprobe über Eingabe, Fachkarte und Projektverlauf.
use super::*;
use crate::agent::fachauftraege::{pruefen, Anfrage, Antwort};

fn pruefkarte(p: &Plan, text: &str) -> R<Vorschau> {
    match pruefen(p, &AUFTRAG, text)? {
        Antwort::Vorschlag(v) => Ok(v.vorschau),
        _ => Err(format!("Keine Vorschau für {text}")),
    }
}
pub(crate) fn abgleich(p: &Plan, v: usize) -> R<()> {
    let mut obj = json!({"vorgang":"vergleich","verfahren":VERFAHREN[v]});
    let mut d = laden(p)?;
    if matches!(v, 2 | 3 | 4 | 12) {
        obj["raum"] = json!(d.studie.case().model.zones[d.studie.zone].id)
    }
    d.pruefung.solver = super::dateien::solver().ok();
    if v == 9 {
        d.pruefung.vorlage = Some(vorlagenschluessel(None)?)
    }
    let room = obj["raum"]
        .as_str()
        .map(|id| format!(" für Raum {id}"))
        .unwrap_or_default();
    let text = format!("Vergleiche {} für Variante A und B{room}", NAMEN[v]);
    let lokaltext = lokal(p, &text, false).ok_or("Sprachauftrag fehlt")?;
    let parsed: Value = serde_json::from_str(&lokaltext).map_err(|e| e.to_string())?;
    if parsed["auftrag"] != obj {
        return Err(format!(
            "{} · Zuordnung der Spracheingabe prüfen · {lokaltext}",
            NAMEN[v]
        ));
    }
    let karte = pruefkarte(p, &lokaltext)?;
    let werte = auswertung::zeilen(&d, v);
    if werte.is_empty()
        || !karte.auskunft
        || karte.aenderungen.len() != werte.len().min(55)
        || !werte
            .iter()
            .zip(&karte.aenderungen)
            .all(|([n, u, x, y, delta], z)| {
                z.titel == *n && z.nachher == Some(format!("A {x} · B {y} · A − B {delta} {u}"))
            })
    {
        return Err(format!("{} · Karte weicht vom Vergleich ab", NAMEN[v]));
    }
    println!(
        "KI-Agent · {} · A/B {} Zeilen, Auszug identisch",
        NAMEN[v],
        werte.len()
    );
    Ok(())
}
fn senden(p: &mut Plan, c: &egui::Context, t: &str) -> R<()> {
    let json = lokal(p, t, false).ok_or_else(|| format!("Kein lokaler Auftrag · {t}"))?;
    let k = pruefkarte(p, &json)?;
    p.prompt = t.into();
    p.agent_senden(c);
    let letzte = p.rahmen.agent.verlauf.last().ok_or("Gespräch fehlt")?;
    if k.auskunft == p.fach_aktuell()
        || letzte
            .karte
            .as_ref()
            .is_none_or(|v| v.zeilen != k.aenderungen)
    {
        return Err(format!("Fachkarte · {t} · {}", letzte.text));
    }
    Ok(())
}
fn f13(p: &Plan, b: f64, a: f64) -> R<()> {
    let d = laden(p)?;
    let (f, o) = d.studie.case().model.opening(13).ok_or("F13 fehlt")?;
    if f.wall != 3 || (o.width() - b).abs() > 1e-6 || (f.opaque - a).abs() > 1e-6 {
        return Err(format!("F13/W3 {} / {}", o.width(), f.opaque));
    }
    Ok(())
}
fn warten(p: &mut Plan) -> R<()> {
    for _ in 0..1200 {
        p.agent_beobachten();
        if p.bauphysik_job().0.is_none() {
            return Ok(());
        }
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
    Err("Zeitlimit für lokale Rechnung".into())
}
pub(crate) fn probe() -> R<()> {
    let mut p = crate::referenzgebaeude::bauen(&crate::referenzwohnhaus::GEBAEUDE)?;
    let c = egui::Context::default();
    let auftrag = "Mach das Fenster hier drei Meter breit";
    p.focus_selection = true;
    p.select(Some(13));
    let lokalfrage = |p: &Plan, t: &str| -> R<()> {
        if !matches!(
            pruefen(p, &AUFTRAG, &lokal(p, t, false).ok_or(t)?)?,
            Antwort::Frage(_)
        ) {
            return Err(format!("Rückfrage fehlt · {t}"));
        }
        Ok(())
    };
    for t in [
        "Mach das Fenster um 30 cm",
        "Mach das Fenster breiter und schmaler um 30 cm",
        "Ändere das Fenster um 49 Zentimeter auf drei Meter Breite",
        "Mach das Fenster drei breit",
        "Setze die Breite von F14 auf 3,00 m",
        "Mach das Fenster nicht drei Meter breit",
        "Berechne den Schall für Raum unbekannt",
        "Berechne den Wärmedurchgang für Variante A",
        "Bauphysik Variante A Quelle Bestand",
    ] {
        lokalfrage(&p, t)?;
    }
    for (i, name) in super::super::verfahren(Lang::It).iter().enumerate() {
        let t = format!(
            "Confronta {name} per le varianti A e B{}",
            if matches!(i, 2 | 3 | 4 | 12) {
                " qui"
            } else {
                ""
            }
        );
        let answer = lokal(&p, &t, false).ok_or(t.clone())?;
        let parsed: Value = serde_json::from_str(&answer).map_err(|e| e.to_string())?;
        if parsed["auftrag"]["verfahren"] != VERFAHREN[i]
            || parsed["auftrag"]["vorgang"] != "vergleich"
        {
            return Err(format!("{t} · {answer}"));
        }
    }
    for (t, expected) in [
        (
            "Attiva variante B",
            json!({"vorgang":"variante","variante":"B"}),
        ),
        (
            "Variante A fonte Piano 12 edizione 2 come ipotesi",
            json!({"vorgang":"quelle","variante":"A","quelle":"Piano 12","ausgabe":"2","annahme":true}),
        ),
    ] {
        let answer = lokal(&p, t, false).ok_or(t)?;
        let parsed: Value = serde_json::from_str(&answer).map_err(|e| e.to_string())?;
        if parsed["auftrag"] != expected {
            return Err(format!("{t} · {answer}"));
        }
    }
    let req = Anfrage::neu(&p, &AUFTRAG, auftrag)?;
    if req.paket().is_ok()
        || req.json("lokal")["messages"][1]["content"]
            .as_str()
            .is_none_or(|t| !t.contains("fenster") && !t.contains("Fenster"))
    {
        return Err("Lokaler Kontext oder Sendesperre".into());
    }
    let body = req.json("lokal");
    let payload: Value = serde_json::from_str(
        body["messages"][1]["content"]
            .as_str()
            .ok_or("Anfragetext fehlt")?,
    )
    .map_err(|e| e.to_string())?;
    let data = &payload["daten"];
    if data["fenster"]["id"] != 13
        || data["fenster"]["wand"] != 3
        || data["fenster"]["raum"] != data["raum"]
        || data["aktiv"] != "A"
        || data["fenster"]["breite_m"]
            .as_f64()
            .is_none_or(|x| (x - 2.51).abs() > 1e-6)
        || data["fenster"]["wand_opak_m2"]
            .as_f64()
            .is_none_or(|x| (x - 10.7074).abs() > 1e-6)
    {
        return Err("Kontext F13/W3 unvollständig".into());
    }
    let free="Könnte das markierte Element in der Fassade einen knappen halben Meter mehr Platz bekommen?";
    let raw = Anfrage::neu(&p, &AUFTRAG, free)?;
    if raw.paket().is_ok()
        || !raw.json("lokal")["messages"][1]["content"]
            .as_str()
            .is_some_and(|x| x.contains(free))
    {
        return Err("Lokale Anfrage".into());
    }
    let n = p.back.len();
    let rev = p.revision.current();
    senden(&mut p, &c, auftrag)?;
    f13(&p, 2.51, 10.7074)?;
    let karte = p
        .rahmen
        .agent
        .verlauf
        .last()
        .unwrap()
        .karte
        .clone()
        .unwrap();
    if !karte
        .zeilen
        .iter()
        .any(|q| q.titel == "Wand opak" && q.nachher.as_ref().is_some_and(|s| s.contains("9,6000")))
    {
        return Err("Flächenfolge fehlt".into());
    }
    let frage = "Was passiert dann im Sommer?";
    p.prompt = frage.into();
    p.agent_senden(&c);
    let antwort = &p.rahmen.agent.verlauf.last().ok_or("Sommerfrage")?.text;
    if !antwort.contains("F13")
        || !antwort.contains("W3")
        || !antwort.contains("6,7800")
        || !antwort.contains("Kühlbedarf")
        || !p.fach_aktuell()
        || rev != p.revision.current()
    {
        return Err(format!("Sommerfrage · {antwort}"));
    }
    println!("{antwort}");
    p.select(None);
    p.prompt = frage.into();
    p.agent_senden(&c);
    if p.rahmen
        .agent
        .verlauf
        .last()
        .is_none_or(|e| !e.text.contains("geändert"))
    {
        return Err("Sommerfrage überholter Stand".into());
    }
    if p.fach_uebernehmen().is_ok() || rev != p.revision.current() {
        return Err("Auswahlwechsel ignoriert".into());
    }
    p.fach_verwerfen();
    lokalfrage(&p, auftrag)?;
    p.select(Some(13));
    for t in [
        "Das hier soll drei Meter breit werden. Was heißt das für die Wand?",
        "Was bleibt von der Außenwand, wenn wir das Fenster um 49 Zentimeter verbreitern?",
        "Imposta la larghezza della finestra a tre metri",
        "Quanto resta della parete esterna se allarghiamo la finestra di 49 centimetri?",
        "Ändere die Breite von F13 auf 3,00 m",
        "Setze das markierte Fenster auf 300 cm Breite",
    ] {
        let k = pruefkarte(&p, &lokal(&p, t, false).ok_or(t)?)?;
        if k.aenderungen != karte.zeilen {
            return Err(format!("Maßabweichung · {t}"));
        }
    }
    let delta = "Was bleibt von der Außenwand, wenn wir das Fenster um 49 Zentimeter verbreitern?";
    senden(&mut p, &c, delta)?;
    f13(&p, 2.51, 10.7074)?;
    p.fach_uebernehmen()?;
    if p.back.len() != (n + 1).min(100)
        || p.back
            .last()
            .is_none_or(|s| s.agent.as_deref() != Some(delta))
        || p.fach_uebernehmen().is_ok()
    {
        return Err("Verlauf oder doppelte Bestätigung".into());
    }
    f13(&p, 3., 9.60)?;
    p.prompt = frage.into();
    p.agent_senden(&c);
    if p.rahmen
        .agent
        .verlauf
        .last()
        .is_none_or(|v| !v.text.contains("Kühlbedarf") || v.text.contains("Vorschau"))
    {
        return Err("Sommerfrage nach Übernahme".into());
    }
    p.fach_zuruecknehmen()?;
    p.agent_beobachten();
    f13(&p, 2.51, 10.7074)?;
    if p.revision.current() != rev || p.book.bauphysik.is_some() {
        return Err("Rücknahme F13 oder ergänzte Daten".into());
    }
    println!("KI-Agent · F13 2,51 → 3,00 m, W3 10,7074 → 9,6000 m², Rückfragen, Auswahlwechsel und Rücknahme geprüft");
    senden(
        &mut p,
        &c,
        "Bauphysik Variante A Quelle Handfall Ausgabe 1 als Annahme",
    )?;
    p.fach_uebernehmen()?;
    p.fach_waehlen(Some(&AUFTRAG));
    let b = sprache::antwort(
        Lang::De,
        json!({"vorgang":"quelle","variante":"B","quelle":"Bezugsfall","ausgabe":"2","annahme":false}),
    );
    senden(&mut p, &c, &b)?;
    p.fach_uebernehmen()?;
    p.fach_waehlen(None);
    senden(&mut p, &c, "Wechsle zu Variante B")?;
    p.fach_uebernehmen()?;
    let d = laden(&p)?;
    if d.studie.selected != 1
        || d.stand.quelle != ["Handfall", "Bezugsfall"]
        || d.stand.ausgabe != ["1", "2"]
        || d.stand.annahme != [true, false]
    {
        return Err("Quelle oder Variante".into());
    }
    senden(&mut p, &c, "Bauphysik zeige die Quellen")?;
    let a = "Berechne den Wärmedurchgang für Variante A";
    let rev = p.revision.current();
    p.select(Some(13));
    senden(&mut p, &c, a)?;
    p.fach_uebernehmen()?;
    if p.bauphysik_job().0.is_none() {
        return Err("Bestätigte Rechnung nicht gestartet".into());
    }
    p.select(None);
    warten(&mut p)?;
    if p.revision.current() != rev {
        return Err("Überholte Rechnung übernommen".into());
    }
    for t in [a, "Berechne den Wärmedurchgang für Variante B"] {
        senden(&mut p, &c, t)?;
        p.fach_uebernehmen()?;
        warten(&mut p)?;
        println!("{}", p.rahmen.agent.verlauf.last().unwrap().text);
    }
    abgleich(&p, 0)?;
    senden(
        &mut p,
        &c,
        "Vergleiche den Wärmedurchgang für Variante A und B",
    )?;
    senden(&mut p, &c, "Zeige das Ergebnis Wärmedurchgang Variante B")?;
    senden(
        &mut p,
        &c,
        "Bauphysik Variante A Quelle Änderung Ausgabe 3 als Eingabe",
    )?;
    p.fach_uebernehmen()?;
    let t = "Zeige das Ergebnis Wärmedurchgang Variante A";
    if pruefkarte(&p, &lokal(&p, t, false).ok_or(t)?).is_ok() || abgleich(&p, 0).is_ok() {
        return Err("Archiv als aktuell ausgegeben".into());
    }
    p.fach_zuruecknehmen()?;
    p.agent_beobachten();
    abgleich(&p, 0)?;
    println!("Lokales Antwortschema · Quellen · Variante · Laufabbruch · A/B · Archiv · Rücknahme geprüft");
    Ok(())
}
