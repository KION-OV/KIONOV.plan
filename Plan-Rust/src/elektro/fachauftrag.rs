//! KI-10 · Stromlaufplan im Verzeichnis der Fachaufträge, ELT-09. Ausgeführt
//! wird der unveränderte [`Vorgang`] der Elektroverteilung.
use super::klemmen::aussenleiter;
use super::stromlauf::*;
use super::*;
use crate::agent::fachauftraege::{liste, variante, zeile, Fachauftrag, Ruecknahme, Vorschau};
use crate::app::Plan;
use serde_json::{json, Value};

pub(crate) static FACHAUFTRAG: Fachauftrag = Fachauftrag {
    name: "stromlaufplan",
    titel: "Stromlaufplan",
    beschreibung: "Stromkreise an einen anderen Verteiler legen, Schutzorgane und Fehlerstrom-Schutzgeräte mit Quelle eintragen, Klemmen vergeben und den Planstand festhalten. Die Vorschau nennt geänderte Kennzeichen, Klemmen und neue offene Punkte.",
    anleitung: "Fachauftrag Stromlaufplan. Schema, Kennzeichen und Klemmenliste leitet PLAN aus dem Modell ab, du änderst nur die Angaben dahinter. „verteiler_wechseln“ legt einen Stromkreis an einen anderen Verteiler, seine Klemmen werden dort neu vergeben und die Zuordnung zum bisherigen Fehlerstrom-Schutzgerät entfällt. „organ_setzen“ trägt Schutzorgane ein, „stelle“ ist {\"kreis\":Nummer} oder {\"verteiler\":Nummer}. „fehlerstromschutz_setzen“ legt ein Gerät im Verteiler an, „fehlerstromschutz_zuordnen“ legt Stromkreise daran, ohne „geraet“ werden sie gelöst. „klemmen_vergeben“ gibt Leitern ohne Klemme die nächste freie Nummer. Ob N und PE geklemmt werden, muss im Auftrag stehen. „klemmen_setzen“ ersetzt alle Klemmen eines Stromkreises. „plan_festhalten“ merkt den heutigen Stand und ist keine Freigabe.\nNummern der Verteiler, Stromkreise und Geräte stehen im Auszug. Geräte brauchen Bezeichnung, Quelle und Stand aus dem Auftrag. Fehlt etwas davon, frage nach. Nenne nie übliche Geräte oder Werte aus dem Gedächtnis. Genau ein Vorgang je Antwort. Keine Aussage zu Normen, Nachweis oder Freigabe.",
    schema,
    auszug,
    vorschau,
    ausfuehren,
    stand: None,
    ruecknahme: Ruecknahme::Verlauf,
};

/// Genau ein Vorgang, der zum Stromlaufplan gehört.
fn auftrag(text: &str) -> R<Vorgang> {
    let v: Vorgang = serde_json::from_str(text)
        .map_err(|e| format!("Auftrag zum Stromlaufplan unlesbar: {e}"))?;
    match v {
        Vorgang::VerteilerWechseln { .. }
        | Vorgang::OrganSetzen { .. }
        | Vorgang::FehlerstromschutzSetzen { .. }
        | Vorgang::FehlerstromschutzZuordnen { .. }
        | Vorgang::KlemmenVergeben { .. }
        | Vorgang::KlemmenSetzen { .. }
        | Vorgang::PlanFesthalten {} => Ok(v),
        _ => Err("Dieser Vorgang gehört nicht zum Stromlaufplan.".into()),
    }
}

fn schema() -> Value {
    let nr = json!({"type": "integer"});
    let text = json!({"type": "string"});
    let ja = json!({"type": "boolean"});
    let kreise = json!({"type": "array", "items": nr});
    let angabe = json!({"type": "object", "additionalProperties": false,
        "required": ["text", "quelle", "stand"],
        "properties": {"text": text, "quelle": text, "stand": text}});
    let ort = |k: &str| {
        json!({"type": "object", "additionalProperties": false,
            "required": [k], "properties": {k: nr}})
    };
    let nummern = json!({"type": "object", "additionalProperties": false,
        "properties": {"l1": nr, "l2": nr, "l3": nr, "n": nr, "pe": nr}});
    let v = |wert: &str, noetig: &[&str], felder: Value| variante("vorgang", wert, noetig, felder);
    json!({"anyOf": [
        v("verteiler_wechseln", &["kreis", "verteiler"], json!({"kreis": nr, "verteiler": nr})),
        v("organ_setzen", &["stelle", "angabe"],
            json!({"stelle": {"anyOf": [ort("kreis"), ort("verteiler")]}, "angabe": angabe})),
        v("fehlerstromschutz_setzen", &["verteiler", "geraet", "angabe"],
            json!({"verteiler": nr, "geraet": nr, "angabe": angabe})),
        v("fehlerstromschutz_zuordnen", &["kreise"], json!({"kreise": kreise, "geraet": nr})),
        v("klemmen_vergeben", &["kreise", "leiste", "neutralleiter", "schutzleiter"],
            json!({"kreise": kreise, "leiste": nr, "neutralleiter": ja, "schutzleiter": ja})),
        v("klemmen_setzen", &["kreis", "leiste", "nummern"],
            json!({"kreis": nr, "leiste": nr, "nummern": nummern})),
        v("plan_festhalten", &[], json!({})),
    ]})
}

fn plan(p: &Plan, e: &Elektro) -> R<(Modellstand, Stromlaufplan)> {
    let m = Modellstand::lies(&p.doc, &p.book);
    let plan = Stromlaufplan::neu(e, &m)?;
    Ok((m, plan))
}

/// Verteiler, Stromkreise, Klemmen und offene Punkte. Quellen und Verbraucher
/// bleiben auf dem Rechner.
fn auszug(p: &Plan) -> R<Value> {
    let e = &p.book.elektro;
    if e.kreise.is_empty() {
        return Err("Es gibt noch keine Stromkreise.".into());
    }
    let (m, plan) = plan(p, e)?;
    let verteiler = plan.felder.iter().map(|f| {
        let geraete: Vec<Value> = f
            .gruppen
            .iter()
            .map(|g| json!({"geraet": g.nr, "typ": g.geraet.typ.text}))
            .collect();
        json!({"verteiler": f.id, "name": f.name, "fehlerstromschutz": geraete})
    });
    let kreise = e.kreise.iter().map(|(nr, k)| {
        json!({
            "kreis": nr,
            "name": k.name,
            "verteiler": k.verteiler,
            "phase": k.phase,
            "leiter": aussenleiter(k.phase),
            "geraet": k.fehlerstromgeraet,
            "leiste": (!k.klemmen.is_empty()).then_some(k.klemmen.leiste),
            "klemmen": k.klemmen.nummern,
            "schutzorgan": k.bemessung.organ.as_ref().map(|a| &a.text),
        })
    });
    Ok(json!({
        "verteiler": liste(verteiler, 700),
        "stromkreise": liste(kreise, 1500),
        "planstand": plan.aktualitaet(e, &m).text(),
        "offene_punkte": liste(plan.befunde.iter().map(|b| json!(b.text)), 700),
    }))
}

fn mit_quelle(w: &Wert) -> Option<String> {
    let text = w.text.as_ref()?;
    Some(format!("{text} · Quelle: {}", w.quelle))
}
/// Alle Angaben des Plans, die ein Auftrag ändern kann, je Bezeichnung.
fn angaben(e: &Elektro, m: &Modellstand, plan: &Stromlaufplan) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let mut neu = |titel: String, wert: Option<String>| {
        if let Some(w) = wert {
            out.insert(titel, w);
        }
    };
    for f in &plan.felder {
        let ort = &f.kennzeichen;
        let organ = format!("{ort} · Schutzorgan der Zuleitung");
        neu(organ, mit_quelle(&f.einspeisung.typ));
        for g in &f.gruppen {
            let kreise: Vec<String> = g.kreise.iter().map(|&nr| kreisname(nr)).collect();
            let name = &g.geraet.kennzeichen;
            neu(format!("{name} · Gerät"), mit_quelle(&g.geraet.typ));
            let daran = (!kreise.is_empty()).then(|| kreise.join(", "));
            neu(format!("{name} · Stromkreise"), daran);
        }
        for a in &f.abgaenge {
            let kreis = kreisname(a.nr);
            neu(
                format!("{kreis} · Verteiler"),
                Some(format!("{ort} {}", f.name)),
            );
            let kennzeichen = format!("{}, {}", a.schutz.kennzeichen, a.leitung);
            neu(format!("{kreis} · Kennzeichen"), Some(kennzeichen));
            neu(format!("{kreis} · Schutzorgan"), mit_quelle(&a.schutz.typ));
            neu(format!("{kreis} · Nennstrom"), mit_quelle(&a.schutz.strom));
            let b = e.bemessung(Stelle::Kreis(a.nr));
            let b = b.and_then(|b| b.kennwerte.get(&Kennwert::Fehlerstrom));
            let b = b.map(|b| format!("{} · Quelle: {}", mit_einheit(b.wert, "mA"), b.text()));
            neu(format!("{kreis} · Bemessungsfehlerstrom"), b);
            let klemmen: Vec<String> = a
                .klemmen
                .iter()
                .filter(|k| k.ort.is_some())
                .map(|k| format!("{} {}", k.leiter.titel(), kurz(&k.kennzeichen(ort))))
                .collect();
            let klemmen = (!klemmen.is_empty()).then(|| klemmen.join(", "));
            neu(format!("{kreis} · Klemmen"), klemmen);
        }
    }
    if let Some(s) = &e.planstand {
        let text = format!("{} · {}", s.stand, plan.aktualitaet(e, m).text());
        neu("Planstand".into(), Some(text));
    }
    out
}

fn vorschau(p: &Plan, text: &str) -> R<Vorschau> {
    let vorgang = auftrag(text)?;
    let alt = &p.book.elektro;
    let (m, vorher) = plan(p, alt)?;
    let (neu, _) = vorgang.anwenden(alt, &m)?;
    let nachher = Stromlaufplan::neu(&neu, &m)?;
    let mut v = Vorschau::default();
    let kreis = |nr: u16| match alt.kreise.get(&nr) {
        Some(k) => format!("{} {}", kreisname(nr), k.name.trim()),
        None => kreisname(nr),
    };
    let verteiler = |id: u32| match alt.verteiler.get(&id) {
        Some(v) => format!("{} {}", ortskennzeichen(id), v.name.trim()),
        None => ortskennzeichen(id),
    };
    v.betroffen = match &vorgang {
        Vorgang::VerteilerWechseln {
            kreis: nr,
            verteiler: id,
        } => {
            let mut out = vec![kreis(*nr)];
            out.extend(alt.kreise.get(nr).map(|k| verteiler(k.verteiler)));
            out.push(verteiler(*id));
            out
        }
        Vorgang::KlemmenSetzen { kreis: nr, .. } => vec![kreis(*nr)],
        Vorgang::OrganSetzen {
            stelle: Stelle::Kreis(nr),
            ..
        } => vec![kreis(*nr)],
        Vorgang::OrganSetzen {
            stelle: Stelle::Verteiler(id),
            ..
        } => vec![verteiler(*id)],
        Vorgang::FehlerstromschutzSetzen { verteiler: id, .. } => vec![verteiler(*id)],
        Vorgang::FehlerstromschutzZuordnen { kreise, .. }
        | Vorgang::KlemmenVergeben { kreise, .. } => kreise.iter().map(|&nr| kreis(nr)).collect(),
        _ => alt.verteiler.keys().map(|&id| verteiler(id)).collect(),
    };
    let (a, b) = (angaben(alt, &m, &vorher), angaben(&neu, &m, &nachher));
    let titel: BTreeSet<&String> = a.keys().chain(b.keys()).collect();
    for t in titel {
        let (x, y) = (a.get(t), b.get(t));
        if x != y {
            v.aenderungen.push(zeile(t, x.cloned(), y.cloned()));
        }
    }
    // Widersprüche stehen vorn, weil die Befunde danach sortiert sind.
    let frisch: Vec<&Planbefund> = nachher
        .befunde
        .iter()
        .filter(|b| !vorher.befunde.contains(b))
        .collect();
    let zeigen = frisch.iter().take(6);
    v.unsicher
        .extend(zeigen.map(|b| format!("{} · {}", b.art.titel(), b.text)));
    if frisch.len() > 6 {
        v.unsicher
            .push(format!("{} weitere offene Punkte", frisch.len() - 6));
    }
    if matches!(vorgang, Vorgang::PlanFesthalten {}) {
        let n = nachher.befunde.len();
        v.unsicher.push(format!(
            "{n} offene Punkte bleiben. Der Planstand ist keine fachliche Freigabe."
        ));
    }
    Ok(v)
}

fn ausfuehren(p: &mut Plan, text: &str) -> R<String> {
    let vorgang = auftrag(text)?;
    p.elektro_ausfuehren(std::slice::from_ref(&vorgang))
}
