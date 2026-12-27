//! KI-10 · Stromlaufplan und Einspeisung im Verzeichnis der Fachaufträge, ELT-09. Ausgeführt
//! wird der unveränderte [`Vorgang`] der Elektroverteilung.
use super::klemmen::aussenleiter;
use super::netz::Schaltung;
use super::stromlauf::*;
use super::*;
use crate::agent::fachauftraege::{liste, variante, zeile, Fachauftrag, Ruecknahme, Vorschau};
use crate::app::Plan;
use serde_json::{json, Value};

pub(crate) static FACHAUFTRAG: Fachauftrag = Fachauftrag {
    name: "stromlaufplan",
    titel: "Stromlaufplan",
    beschreibung: "Stromkreise an einen anderen Verteiler legen, Schutzorgane und Fehlerstrom-Schutzgeräte mit Quelle eintragen, Klemmen vergeben und den Planstand festhalten. Die Vorschau nennt geänderte Kennzeichen, Klemmen und neue offene Punkte.",
    anleitung: "Fachauftrag Stromlaufplan. Schema, Kennzeichen und Klemmenliste leitet PLAN aus dem Modell ab, du änderst nur die Angaben dahinter. „verteiler_wechseln“ legt einen Stromkreis an einen anderen Verteiler, seine Klemmen werden dort neu vergeben und die Zuordnung zum bisherigen Fehlerstrom-Schutzgerät entfällt. „organ_setzen“ trägt Schutzorgane ein, „stelle“ ist {\"kreis\":Nummer} oder {\"verteiler\":Nummer}. „fehlerstromschutz_setzen“ legt ein Gerät im Verteiler an, „fehlerstromschutz_zuordnen“ legt Stromkreise daran, ohne „geraet“ werden sie gelöst. „klemmen_vergeben“ gibt Leitern ohne Klemme die nächste freie Nummer. Ob N und PE geklemmt werden, muss im Auftrag stehen. „klemmen_setzen“ ersetzt alle Klemmen eines Stromkreises. „plan_festhalten“ merkt den heutigen Stand und ist keine Freigabe.\nNummern der Verteiler, Stromkreise und Geräte stehen im Auszug. Geräte brauchen Quelle und Stand aus dem Auftrag. Fehlt etwas davon, frage nach. Nenne nie übliche Geräte oder Werte aus dem Gedächtnis. Genau ein Vorgang je Antwort. Keine Aussage zu Normen, Nachweis oder Freigabe.",
    schema,
    auszug: |p| auszug(p, false),
    vorschau: |p, text| vorschau(p, auftrag(text, false)?),
    ausfuehren: |p, text| ausfuehren(p, auftrag(text, false)?),
    stand: None,
    ruecknahme: Ruecknahme::Verlauf,
};

/// Netzform, Zähler, Überspannungsschutz und Zuleitungen. Ein eigener Auftrag,
/// damit Anleitung und Schema in den Grenzen der Einzelfreigabe bleiben.
pub(crate) static EINSPEISUNGSAUFTRAG: Fachauftrag = Fachauftrag {
    name: "einspeisung",
    titel: "Einspeisung der Verteiler",
    beschreibung: "Netzform, Zähler, Überspannungsschutz und Zuleitung eines Verteilers mit Quelle eintragen und die Zuleitung an beiden Enden klemmen. Der Stromlaufplan folgt daraus. Die Vorschau nennt geänderte Angaben und neue offene Punkte.",
    anleitung: "Fachauftrag Einspeisung der Verteiler. Den Stromlaufplan leitet PLAN aus dem Modell ab, du änderst nur die Angaben dahinter. „netzform_setzen“, „zaehler_setzen“ und „ueberspannungsschutz_setzen“ gelten je Verteiler. TN-C führt einen PEN bis in den Verteiler, bei TN-C-S wird er dort aufgeteilt, bei TN-S kommen N und PE getrennt an. Ohne genanntes Gerät für den Überspannungsschutz trägst du „ohne“ nur mit der Begründung aus dem Auftrag ein. „zuleitung_setzen“ ersetzt Typ, Querschnitt in mm² und Verlegeart zusammen, übernimm vorhandene Angaben nur aus dem Auftrag. „zuleitung_klemmen“ legt alle Leiter an „abgang“ oder „eingang“ auf freie Klemmen, „zuleitung_anschliessen“ trägt „geraet“ oder feste Klemmen ein. „abgang“ liegt im vorgelagerten Verteiler, „eingang“ im gespeisten. „verteiler“ ist immer der gespeiste.\nNummern der Verteiler stehen im Auszug. Netzform, Geräte und Leitungen brauchen Quelle und Stand aus dem Auftrag. Fehlt etwas davon, frage nach. Nenne nie übliche Geräte, Querschnitte oder Netzformen aus dem Gedächtnis. Genau ein Vorgang je Antwort. Keine Aussage zu Normen, Nachweis oder Freigabe.",
    schema: einspeisungsschema,
    auszug: |p| auszug(p, true),
    vorschau: |p, text| vorschau(p, auftrag(text, true)?),
    ausfuehren: |p, text| ausfuehren(p, auftrag(text, true)?),
    stand: None,
    ruecknahme: Ruecknahme::Verlauf,
};

/// Genau ein Vorgang, der zum gewählten Fachauftrag gehört.
fn auftrag(text: &str, einspeisung: bool) -> R<Vorgang> {
    let v: Vorgang = serde_json::from_str(text)
        .map_err(|e| format!("Auftrag zum Stromlaufplan unlesbar: {e}"))?;
    let passt = match v {
        Vorgang::VerteilerWechseln { .. }
        | Vorgang::OrganSetzen { .. }
        | Vorgang::FehlerstromschutzSetzen { .. }
        | Vorgang::FehlerstromschutzZuordnen { .. }
        | Vorgang::KlemmenVergeben { .. }
        | Vorgang::KlemmenSetzen { .. }
        | Vorgang::PlanFesthalten {} => !einspeisung,
        Vorgang::NetzformSetzen { .. }
        | Vorgang::ZaehlerSetzen { .. }
        | Vorgang::UeberspannungsschutzSetzen { .. }
        | Vorgang::ZuleitungSetzen { .. }
        | Vorgang::ZuleitungKlemmen { .. }
        | Vorgang::ZuleitungAnschliessen { .. } => einspeisung,
        _ => false,
    };
    if passt {
        Ok(v)
    } else if einspeisung {
        Err("Dieser Vorgang gehört nicht zur Einspeisung.".into())
    } else {
        Err("Dieser Vorgang gehört nicht zum Stromlaufplan.".into())
    }
}

fn nummer() -> Value {
    json!({"type": "integer"})
}
fn textfeld() -> Value {
    json!({"type": "string"})
}
fn objekt(noetig: &[&str], felder: Value) -> Value {
    json!({"type": "object", "additionalProperties": false,
        "required": noetig, "properties": felder})
}
/// Text mit Quelle und Stand.
fn belegt() -> Value {
    let text = textfeld();
    objekt(
        &["text", "quelle", "stand"],
        json!({"text": text, "quelle": text, "stand": text}),
    )
}
fn vorgang(wert: &str, noetig: &[&str], felder: Value) -> Value {
    variante("vorgang", wert, noetig, felder)
}

fn schema() -> Value {
    let (nr, angabe) = (nummer(), belegt());
    let ja = json!({"type": "boolean"});
    let kreise = json!({"type": "array", "items": nr});
    let ort = |k: &str| objekt(&[k], json!({k: nr}));
    let nummern = objekt(
        &[],
        json!({"l1": nr, "l2": nr, "l3": nr, "n": nr, "pe": nr}),
    );
    json!({"anyOf": [
        vorgang("verteiler_wechseln", &["kreis", "verteiler"],
            json!({"kreis": nr, "verteiler": nr})),
        vorgang("organ_setzen", &["stelle", "angabe"],
            json!({"stelle": {"anyOf": [ort("kreis"), ort("verteiler")]}, "angabe": angabe})),
        vorgang("fehlerstromschutz_setzen", &["verteiler", "geraet", "angabe"],
            json!({"verteiler": nr, "geraet": nr, "angabe": angabe})),
        vorgang("fehlerstromschutz_zuordnen", &["kreise"],
            json!({"kreise": kreise, "geraet": nr})),
        vorgang("klemmen_vergeben", &["kreise", "leiste", "neutralleiter", "schutzleiter"],
            json!({"kreise": kreise, "leiste": nr, "neutralleiter": ja, "schutzleiter": ja})),
        vorgang("klemmen_setzen", &["kreis", "leiste", "nummern"],
            json!({"kreis": nr, "leiste": nr, "nummern": nummern})),
        vorgang("plan_festhalten", &[], json!({})),
    ]})
}

fn einspeisungsschema() -> Value {
    let (nr, text, angabe) = (nummer(), textfeld(), belegt());
    let wahl = |werte: &[&str]| json!({"type": "string", "enum": werte});
    let form = wahl(&["tn_c", "tn_c_s", "tn_s", "tt", "it"]);
    let netzform = objekt(
        &["form", "quelle", "stand"],
        json!({"form": form, "quelle": text, "stand": text}),
    );
    let schaltung = wahl(&["drei_null", "vier_null", "drei_eins"]);
    let geraet = objekt(
        &["angabe"],
        json!({"angabe": angabe, "schaltung": schaltung}),
    );
    let ohne = objekt(&["angabe"], json!({"angabe": angabe}));
    let schutz = json!({"anyOf": [
        objekt(&["geraet"], json!({"geraet": geraet})),
        objekt(&["ohne"], json!({"ohne": ohne})),
    ]});
    let zahl = objekt(
        &["wert", "quelle", "stand"],
        json!({"wert": {"type": "number"}, "quelle": text, "stand": text}),
    );
    let leitung = objekt(
        &[],
        json!({"typ": angabe, "querschnitt": zahl, "verlegeart": angabe}),
    );
    let ende = wahl(&["abgang", "eingang"]);
    let nummern = objekt(
        &[],
        json!({"l1": nr, "l2": nr, "l3": nr, "n": nr, "pe": nr, "pen": nr}),
    );
    let klemmen = objekt(
        &["leiste", "nummern"],
        json!({"leiste": nr, "nummern": nummern}),
    );
    let anschluss = json!({"anyOf": [
        wahl(&["geraet"]),
        objekt(&["klemmen"], json!({"klemmen": klemmen})),
    ]});
    json!({"anyOf": [
        vorgang("netzform_setzen", &["verteiler", "netzform"],
            json!({"verteiler": nr, "netzform": netzform})),
        vorgang("zaehler_setzen", &["verteiler", "angabe"],
            json!({"verteiler": nr, "angabe": angabe})),
        vorgang("ueberspannungsschutz_setzen", &["verteiler", "schutz"],
            json!({"verteiler": nr, "schutz": schutz})),
        vorgang("zuleitung_setzen", &["verteiler", "leitung"],
            json!({"verteiler": nr, "leitung": leitung})),
        vorgang("zuleitung_klemmen", &["verteiler", "ende", "leiste"],
            json!({"verteiler": nr, "ende": ende, "leiste": nr})),
        vorgang("zuleitung_anschliessen", &["verteiler", "ende", "anschluss"],
            json!({"verteiler": nr, "ende": ende, "anschluss": anschluss})),
    ]})
}

fn plan(p: &Plan, e: &Elektro) -> R<(Modellstand, Stromlaufplan)> {
    let m = Modellstand::lies(&p.doc, &p.book);
    let plan = Stromlaufplan::neu(e, &m)?;
    Ok((m, plan))
}

/// Verteiler, Stromkreise, Klemmen und offene Punkte, jeweils nur der Teil,
/// den der Auftrag braucht. Quellen und Verbraucher bleiben auf dem Rechner.
fn auszug(p: &Plan, einspeisung: bool) -> R<Value> {
    let e = &p.book.elektro;
    if einspeisung && e.verteiler.is_empty() {
        return Err("Es gibt noch keinen Verteiler.".into());
    }
    if !einspeisung && e.kreise.is_empty() {
        return Err("Es gibt noch keine Stromkreise.".into());
    }
    let (m, plan) = plan(p, e)?;
    if einspeisung {
        return Ok(einspeisungsauszug(e, &plan));
    }
    let verteiler = plan.felder.iter().map(|f| {
        let geraete: Vec<Value> = f
            .gruppen
            .iter()
            .map(|g| json!({"geraet": g.nr, "typ": g.geraet.typ.text}))
            .collect();
        json!({
            "verteiler": f.id,
            "name": f.name,
            "vorgelagert": e.verteiler[&f.id].einspeisung,
            "fehlerstromschutz": geraete,
        })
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

fn einspeisungsauszug(e: &Elektro, plan: &Stromlaufplan) -> Value {
    let verteiler = plan.felder.iter().map(|f| {
        let zuleitung = &e.verteiler[&f.id].netz.zuleitung;
        json!({
            "verteiler": f.id,
            "name": f.name,
            "vorgelagert": e.verteiler[&f.id].einspeisung,
            "netzform": f.netzform,
            "zaehler": f.zaehler.as_ref().and_then(|z| z.1.text.as_ref()),
            "ueberspannungsschutz": ableitertext(&f.ableiter),
            "zuleitung": {
                "leiter": f.kabel.leiter,
                "typ": f.kabel.typ.text,
                "querschnitt": f.kabel.querschnitt.text,
                "verlegeart": zuleitung.verlegeart.as_ref().map(|a| &a.text),
                "abgang": endetext(&f.kabel.abgang),
                "eingang": endetext(&f.kabel.eingang),
            },
        })
    });
    let offen = plan.befunde.iter().filter(|b| b.kreis.is_none());
    json!({
        "verteiler": liste(verteiler, 2400),
        "offene_punkte": liste(offen.map(|b| json!(b.text)), 1000),
    })
}

fn ableitertext(a: &Ableiter) -> Option<String> {
    match a {
        Ableiter::Geraet(w, s) => Some(format!(
            "{}, Schaltung {}",
            w.anzeige(),
            s.map_or("offen", Schaltung::titel)
        )),
        Ableiter::Ohne(w) => Some(format!("entfällt: {}", w.anzeige())),
        Ableiter::Offen | Ableiter::Keiner => None,
    }
}
fn endetext(a: &Anschlussstelle) -> Option<String> {
    match a {
        Anschlussstelle::Geraet => Some("am Gerät".into()),
        Anschlussstelle::Klemmen(k) => {
            let texte = k.iter().map(|k| match k.ort {
                Some((l, n)) => format!("{} XD{l}:{n}", k.leiter.titel()),
                None => format!("{} offen", k.leiter.titel()),
            });
            Some(texte.collect::<Vec<_>>().join(", "))
        }
        Anschlussstelle::Offen | Anschlussstelle::Netz => None,
    }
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
        let netzform = f.netzform.map(|n| n.titel());
        neu(
            format!("{ort} · Netzform"),
            netzform.map(|n| format!("{n} · Quelle: {}", f.netzquelle)),
        );
        let zaehler = f.zaehler.as_ref().and_then(|z| mit_quelle(&z.1));
        neu(format!("{ort} · Zähler"), zaehler);
        let quelle = match &f.ableiter {
            Ableiter::Geraet(w, _) | Ableiter::Ohne(w) => w.quelle.as_str(),
            Ableiter::Offen | Ableiter::Keiner => "",
        };
        neu(
            format!("{ort} · Überspannungsschutz"),
            ableitertext(&f.ableiter).map(|t| format!("{t} · Quelle: {quelle}")),
        );
        let k = &f.kabel;
        let art = e.verteiler[&f.id].netz.zuleitung.verlegeart.as_ref();
        neu(
            format!("{ort} · Verlegeart der Zuleitung"),
            art.map(|a| format!("{} · Quelle: {}", a.text.trim(), a.herkunft())),
        );
        neu(
            format!("{ort} · Leitungstyp der Zuleitung"),
            mit_quelle(&k.typ),
        );
        let flaeche = mit_quelle(&k.querschnitt);
        neu(format!("{ort} · Querschnitt der Zuleitung"), flaeche);
        neu(format!("{ort} · Abgang der Zuleitung"), endetext(&k.abgang));
        neu(
            format!("{ort} · Eingang der Zuleitung"),
            endetext(&k.eingang),
        );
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

fn vorschau(p: &Plan, vorgang: Vorgang) -> R<Vorschau> {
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
        Vorgang::FehlerstromschutzSetzen { verteiler: id, .. }
        | Vorgang::NetzformSetzen { verteiler: id, .. }
        | Vorgang::ZaehlerSetzen { verteiler: id, .. }
        | Vorgang::UeberspannungsschutzSetzen { verteiler: id, .. }
        | Vorgang::ZuleitungSetzen { verteiler: id, .. } => vec![verteiler(*id)],
        Vorgang::ZuleitungKlemmen {
            verteiler: id,
            ende,
            ..
        }
        | Vorgang::ZuleitungAnschliessen {
            verteiler: id,
            ende,
            ..
        } => {
            let mut out = vec![verteiler(*id)];
            let vor = alt.verteiler.get(id).and_then(|v| v.einspeisung);
            out.extend(vor.filter(|_| *ende == Ende::Abgang).map(verteiler));
            out
        }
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

fn ausfuehren(p: &mut Plan, vorgang: Vorgang) -> R<String> {
    p.elektro_ausfuehren(std::slice::from_ref(&vorgang))
}
