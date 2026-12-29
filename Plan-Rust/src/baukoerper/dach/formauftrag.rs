//! BIM-36 · Dachform, ihre Maße und die Sparrenlage im Verzeichnis der
//! Fachaufträge. Ausgeführt wird dieselbe Fachoperation wie im Dachwerkzeug
//! und im Rechtsklickmenü.
use super::vorgang::Dachwechsel;
use super::*;
use crate::agent::fachauftraege::{liste, rund, variante, zeile, Fachauftrag, Ruecknahme, Vorschau, LISTE_BYTES};
use crate::app::Plan;
use serde_json::{json, Value};

pub(crate) static FACHAUFTRAG: Fachauftrag = Fachauftrag {
    name: "dachform",
    titel: "Dachform und Sparrenlage",
    beschreibung: "Ein Dach über dem Gebäude anlegen, Dachform, Neigung und eigene Maße der Form ändern, Sparrenlage mit größtem Achsabstand festlegen, belegte Angaben zur Shedverglasung hinterlegen. Die Vorschau nennt Fläche, First, Grate und Rauminhalt.",
    anleitung: "Fachauftrag Dachform und Sparrenlage. Längen in Metern, Neigungen in Grad.\n„neues_dach“ legt ein Dach über den Außenwänden des aktiven Geschosses an. Die Traufe setzt PLAN auf das Auflager.\n„dachform“ ändert die Form eines vorhandenen Dachs, ihre Maße beginnen mit Vorschlägen.\n„neigung“ gilt am Mansarddach für die untere Fläche, am Tonnendach an der Traufe (20 bis 75), am Zeltdach für die steilste Seite.\n„formmasse“ ändert nur die genannten Maße. „hoehe“ ist beim Krüppelwalmdach der Beginn des Walms und beim Mansarddach der Knick, jeweils über der Traufe. „oben“ ist die obere Neigung am Mansarddach, „giebel“ falsch walmt es ringsum ab. „sheds“ ist die Zahl der Streifen am Sheddach (2 bis 8), „richtung“ sagt, wohin das Glas im Plan zeigt.\n„sparrenlage“ setzt den größten Achsabstand (0,30 bis 1,50). „sparrenlage_entfernen“ nimmt sie weg.\n„shedverglasung“ hinterlegt am Sheddach Aufbau, U-Wert in W/(m²K) und g-Wert (0 bis 1) aller Glasflächen mit einer gemeinsamen Quelle und ihrem Stand. Der Vorgang ersetzt alle bisherigen Angaben, deshalb jeden weiter geltenden Wert nennen. „shedverglasung_entfernen“ nimmt sie weg. Schlage dafür weder Werte noch eine Quelle vor, frage danach.\nZeltdach und Tonnendach brauchen einen Grundriss ohne einspringende Ecken, das Sheddach ein Rechteck. Schlage keinen Sparrenabstand vor, frage danach. Genau ein Vorgang je Antwort. Keine Aussage zu Tragfähigkeit, Nachweis oder Freigabe.",
    schema,
    auszug,
    vorschau,
    ausfuehren,
    stand: None,
    ruecknahme: Ruecknahme::Verlauf,
};

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "snake_case", tag = "vorgang", deny_unknown_fields)]
enum Auftrag {
    NeuesDach { form: Form, neigung: Option<f64>, ueberstand: Option<f64> },
    Dachform { dach: String, form: Form },
    Neigung { dach: String, grad: f64 },
    Formmasse {
        dach: String,
        hoehe: Option<f64>,
        oben: Option<f64>,
        giebel: Option<bool>,
        sheds: Option<usize>,
        richtung: Option<Richtung>,
    },
    Sparrenlage { dach: String, abstand: Option<f64> },
    SparrenlageEntfernen { dach: String },
    Shedverglasung { dach: String, aufbau: Option<String>, u_wert: Option<f64>, g_wert: Option<f64>, beleg: Option<shedglas::Beleg> },
    ShedverglasungEntfernen { dach: String },
}
impl Auftrag {
    fn aus_json(text: &str) -> R<Self> {
        serde_json::from_str(text).map_err(|e| format!("Auftrag zur Dachform unlesbar: {e}"))
    }
    fn dach(&self) -> Option<&str> {
        match self {
            Self::NeuesDach { .. } => None,
            Self::Dachform { dach, .. }
            | Self::Neigung { dach, .. }
            | Self::Formmasse { dach, .. }
            | Self::Sparrenlage { dach, .. }
            | Self::Shedverglasung { dach, .. }
            | Self::ShedverglasungEntfernen { dach }
            | Self::SparrenlageEntfernen { dach } => Some(dach),
        }
    }
    /// Geprüfter Wechsel, noch nicht übernommen.
    fn wechsel(self, p: &Plan) -> R<Dachwechsel> {
        let a = match self {
            Self::NeuesDach { form, neigung, ueberstand } => {
                let ix = p.book.index();
                let mut v = vorgabe(p, form);
                v.neigung = neigung.unwrap_or(v.neigung);
                v.ueberstand = ueberstand.unwrap_or(v.ueberstand);
                if !(1.0..=75.).contains(&v.neigung) {
                    return Err("Die Neigung muss zwischen 1° und 75° liegen.".into());
                }
                v.traufe = p.dach_auflage(ix, Dachtyp::finden(&v.typ).unwrap_or(&TYPEN[0]), v.anfangsneigung());
                Aenderung::Neu(Dach::neu(&p.book, ix, umriss::hausflucht(&p.doc, &p.book)?, &v)?)
            }
            Self::Dachform { dach, form } => Aenderung::Form { dach, form },
            Self::Neigung { dach, grad } => Aenderung::Neigung { dach, grad },
            Self::Formmasse { dach, hoehe, oben, giebel, sheds, richtung } => {
                let masse = formen::Formmasse { hoehe, oben, giebel, sheds, richtung };
                if masse == formen::Formmasse::default() {
                    return Err("Im Auftrag fehlt: ein Maß der Dachform. Bitte ergänzen.".into());
                }
                Aenderung::Formmasse { dach, masse }
            }
            Self::Sparrenlage { dach, abstand } => {
                let abstand = abstand.ok_or("Im Auftrag fehlt: größter Achsabstand der Sparren. Bitte ergänzen.")?;
                Aenderung::Sparren { dach, abstand: Some(abstand) }
            }
            Self::SparrenlageEntfernen { dach } => Aenderung::Sparren { dach, abstand: None },
            Self::Shedverglasung { dach, aufbau, u_wert, g_wert, beleg } => {
                let beleg = beleg.ok_or("Im Auftrag fehlt: Quelle und Stand der Shedverglasung. Bitte ergänzen.")?;
                Aenderung::Shedglas { dach, angaben: Some(shedglas::Angaben { aufbau, u_wert, g_wert, beleg }) }
            }
            Self::ShedverglasungEntfernen { dach } => Aenderung::Shedglas { dach, angaben: None },
        };
        p.dach_pruefen(a)
    }
}

fn schema() -> Value {
    let (zahl, text) = (json!({"type": "number"}), json!({"type": "string"}));
    let form = json!({"type": "string", "enum": Form::ALLE});
    let v = |wert: &str, noetig: &[&str], felder: Value| variante("vorgang", wert, noetig, felder);
    json!({"anyOf": [
        v("neues_dach", &["form"], json!({"form": form, "neigung": zahl, "ueberstand": zahl})),
        v("dachform", &["dach", "form"], json!({"dach": text, "form": form})),
        v("neigung", &["dach", "grad"], json!({"dach": text, "grad": zahl})),
        v("formmasse", &["dach"], json!({
            "dach": text, "hoehe": zahl, "oben": zahl, "giebel": {"type": "boolean"}, "sheds": {"type": "integer"},
            "richtung": {"type": "string", "enum": Richtung::ALLE}})),
        v("sparrenlage", &["dach", "abstand"], json!({"dach": text, "abstand": zahl})),
        v("sparrenlage_entfernen", &["dach"], json!({"dach": text})),
        v("shedverglasung", &["dach", "beleg"], json!({
            "dach": text, "aufbau": text, "u_wert": zahl, "g_wert": zahl,
            "beleg": {"type": "object", "additionalProperties": false, "required": ["quelle", "stand"],
                "properties": {"quelle": text, "stand": text}}})),
        v("shedverglasung_entfernen", &["dach"], json!({"dach": text})),
    ]})
}

/// Dächer mit Form, Maßen und Ergebnis. Ohne Dach bleibt „neues_dach“.
fn auszug(p: &Plan) -> R<Value> {
    let b = &p.book;
    let eins = |d: &Dach| {
        let m = d.mengen_im(b).ok();
        json!({
            "dach": d.id, "name": d.name, "form": d.form, "neigung": rund(d.neigung()), "masse": d.formmasse(),
            "traufe": rund(d.traufe), "ueberstand": rund(d.ueberstand), "dachtyp": d.dachtyp().name,
            "sparrenabstand": sparren::lage(b, &d.id).map(|s| s.abstand),
            "shedverglasung": shedglas::auszug(b, d),
            "first_ueber_traufe": m.as_ref().map(|m| rund(m.first)),
            "dachflaeche": m.as_ref().map(|m| rund(m.dach)),
        })
    };
    Ok(json!({"daecher": liste(daecher(b).iter().map(eins), LISTE_BYTES)}))
}

/// Angaben und Ergebnis eines Dachs als Zeilen (Titel, Wert).
fn eintraege(b: &Book, d: &Dach) -> Vec<(String, String)> {
    let komma = |s: String| s.replace('.', ",");
    let mut out = vec![
        ("Dachform".to_string(), d.form.titel().to_string()),
        ("Neigung".into(), komma(format!("{:.1}°", d.neigung()))),
        ("Traufe".into(), komma(format!("{:.2} m", d.traufe))),
    ];
    if let Some(z) = d.masszeile() {
        out.push(("Maße der Form".into(), z));
    }
    if let Ok(m) = d.mengen_im(b) {
        out.push(("First über der Traufe".into(), komma(format!("{:.2} m", m.first))));
        out.push(("Dachfläche".into(), komma(format!("{:.2} m²", m.dach))));
        out.push(("Rauminhalt unter dem Dach".into(), komma(format!("{:.2} m³", m.inhalt))));
        for (art, l) in m.linien.iter().filter(|l| matches!(l.0, Linienart::Grat | Linienart::Kehle | Linienart::Knick)) {
            out.push((format!("{} Länge", art.titel()), komma(format!("{l:.2} m"))));
        }
    }
    out.extend(shedglas::eintraege(b, d));
    let l = d.flaechen().ok().and_then(|f| auswechslung::verlegen(b, d, &f));
    if let (Some(s), Some(l)) = (sparren::lage(b, &d.id), l) {
        let lang: f64 = l.sparren.iter().map(|s| s.laenge).sum();
        let mut t = format!("höchstens {:.3} m · {} Stück · {lang:.2} m", s.abstand, l.sparren.len());
        if !l.wechsel.is_empty() {
            let lang: f64 = l.wechsel.iter().map(|w| w.laenge).sum();
            t += &format!(" · {} Wechsel · {lang:.2} m", l.wechsel.len());
        }
        out.push(("Sparrenlage".into(), komma(t)));
    }
    out
}

fn vorschau(p: &Plan, text: &str) -> R<Vorschau> {
    let auftrag = Auftrag::aus_json(text)?;
    let id = auftrag.dach().map(str::to_owned);
    let alt = match &id {
        Some(id) => Some(daecher(&p.book).iter().find(|d| &d.id == id).ok_or("Das Dach fehlt.")?),
        None => None,
    };
    let mut v = Vorschau::default();
    if matches!(auftrag, Auftrag::NeuesDach { .. } | Auftrag::Dachform { .. }) {
        v.unsicher.push("Nicht genannte Maße sind Vorschläge von PLAN".into());
    }
    if matches!(auftrag, Auftrag::Sparrenlage { .. }) {
        v.unsicher.push("Nur die Lage. Querschnitt und Nachweis fehlen".into());
    }
    let w = auftrag.wechsel(p)?;
    let danach = match &id {
        Some(id) => daecher(&w.book).iter().find(|d| &d.id == id),
        None => daecher(&w.book).last(),
    }
    .ok_or("Das Dach fehlt.")?;
    v.betroffen.push(danach.name.clone());
    if let Some(h) = danach.formhinweis() {
        v.unsicher.push(h.into());
    }
    let alt = alt.map_or_else(Vec::new, |d| eintraege(&p.book, d));
    let neu = eintraege(&w.book, danach);
    for (titel, wert) in &neu {
        let vorher = alt.iter().find(|x| x.0 == *titel).map(|x| x.1.clone());
        if vorher.as_ref() != Some(wert) {
            v.aenderungen.push(zeile(titel.clone(), vorher, Some(wert.clone())));
        }
    }
    for (titel, wert) in alt.iter().filter(|x| !neu.iter().any(|y| y.0 == x.0)) {
        v.aenderungen.push(zeile(titel.clone(), Some(wert.clone()), None));
    }
    Ok(v)
}

fn ausfuehren(p: &mut Plan, text: &str) -> R<String> {
    let w = Auftrag::aus_json(text)?.wechsel(p)?;
    p.dach_uebernehmen(w)
}
