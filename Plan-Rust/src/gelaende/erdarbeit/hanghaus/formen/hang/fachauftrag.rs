//! LAND-05 · Anschlüsse und Höhenvarianten im Verzeichnis der Fachaufträge.
//!
//! Der Agent führt dieselben [`Vorgang`]-Schritte aus wie das Werkzeug
//! „Anschlüsse“. Mehrere Schritte ergeben einen Eintrag im Verlauf. Ein
//! Vergleich allein ist eine Auskunft.
use super::{
    super::fachauftrag::{frei, studie},
    vergleich::Vergleich,
    vorgang::Vorgang,
    *,
};
use crate::agent::fachauftraege::{
    liste, rund, variante, zeile, Fachauftrag, Ruecknahme, Vorschau,
};
use netz::meter;
use serde_json::{json, Value};

pub(crate) static FACHAUFTRAG: Fachauftrag = Fachauftrag {
    name: "gelaendeanschluesse",
    titel: "Gebäude und Freiflächen am Hang",
    beschreibung: "Eingang, Keller, Lichtschacht, Terrasse, Hof und Straße mit der Höhe des Hauses koppeln, das EG heben, Übergänge und Gefälle ändern, Varianten anlegen und vergleichen.",
    anleitung: "Fachauftrag Gelände am Haus. Höhen und Längen in Metern, X nach rechts, Y nach unten, Norden ist −Y. Gefälle in Prozent, positiv vom Haus weg bergab. „vorgaenge“ enthält die Schritte in der nötigen Reihenfolge, „vergleich“ zwei Variantennamen. Nur „vergleich“ gibt Auskunft, ohne etwas zu ändern.\nEin Anschluss besteht aus Punktkennungen aus „daten“ oder Orten [x, y]: ein Punkt, zwei für eine Kante, ab drei eine Fläche. Die ersten beiden Punkte liegen am Haus. „bauteil“ ist die Höhe von Schwelle, Belag, Kellerboden oder Oberkante Lichtschacht zum EG. Ohne „kopplung“ behält das Gelände seine Höhe und folgt ab jetzt dem EG.\nKopplung: „haus“ mit Versatz zum EG, „fest“ mit absoluter Höhe, „unveraendert“ für Straße und Bestand. „uebergang_setzen“ legt zwischen zwei Anschlüssen ein gleichmäßiges Gefälle an. „hoechstens“ nur, wenn der Auftrag einen Wert nennt.\n„eg_heben“ hebt das Haus um „dz“. „folgen“ nennt die Anschlüsse, deren Gelände mitgeht, die übrigen bleiben stehen. Ohne „folgen“ gehen alle mit, die an das Haus gekoppelt sind. Für einen Vergleich je Variante zuerst „variante_anlegen“ mit „vorlage“, dann „eg_heben“. Ohne „variante“ gilt die gewählte, eine neue ist gewählt.\nPunkte mit „fest“ liegen auf der Grundstücksgrenze, gesperrte Punkte behalten ihre Höhe. Gib sie nur auf ausdrücklichen Wunsch frei. Fehlen Höhe oder betroffene Punkte, frage nach. Standsicherheit, Entwässerung und Normen beurteilst du nicht.",
    schema,
    auszug,
    vorschau,
    ausfuehren,
    stand: None,
    ruecknahme: Ruecknahme::Verlauf,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Auftrag {
    #[serde(default)]
    vorgaenge: Vec<Vorgang>,
    #[serde(default)]
    vergleich: Option<[String; 2]>,
}
fn lesen(text: &str) -> R<Auftrag> {
    let a: Auftrag =
        serde_json::from_str(text).map_err(|e| format!("Auftrag am Hang unlesbar: {e}"))?;
    if a.vorgaenge.is_empty() && a.vergleich.is_none() {
        return Err("Mindestens einen Vorgang oder einen Vergleich angeben.".into());
    }
    if a.vorgaenge.len() > 40 {
        return Err("Höchstens 40 Schritte je Auftrag.".into());
    }
    Ok(a)
}

fn schema() -> Value {
    let (zahl, text) = (json!({"type": "number"}), json!({"type": "string"}));
    let texte = json!({"type": "array", "items": text});
    let punkte = json!({"type": "array", "items": {"anyOf": [text,
        {"type": "array", "items": zahl, "minItems": 2, "maxItems": 2}]}});
    let arten = json!({"type": "string",
        "enum": ["eingang", "keller", "lichtschacht", "terrasse", "hof", "strasse"]});
    let kopplung = json!({"anyOf": [
        variante("art", "haus", &["versatz"], json!({"versatz": zahl})),
        variante("art", "fest", &["hoehe"], json!({"hoehe": zahl})),
        variante("art", "unveraendert", &[], json!({})),
    ]});
    let v = |wert: &str, noetig: &[&str], felder: Value| variante("vorgang", wert, noetig, felder);
    let vorgaenge = json!({"type": "array", "items": {"anyOf": [
        v("anschluss_setzen", &["name", "anschluss", "punkte"], json!({"name": text, "anschluss": arten, "punkte": punkte, "bauteil": zahl, "kopplung": kopplung, "gefaelle": zahl})),
        v("anschluss_entfernen", &["name"], json!({"name": text})),
        v("lage_aendern", &["anschluss"], json!({"variante": text, "anschluss": text, "kopplung": kopplung, "gefaelle": zahl, "dz": zahl})),
        v("uebergang_setzen", &["von", "nach"], json!({"von": text, "nach": text, "hoechstens": zahl})),
        v("uebergang_entfernen", &["von", "nach"], json!({"von": text, "nach": text})),
        v("punkte_sperren", &["punkte"], json!({"punkte": texte})),
        v("punkte_freigeben", &["punkte"], json!({"punkte": texte})),
        v("variante_anlegen", &["name"], json!({"name": text, "vorlage": text})),
        v("variante_waehlen", &["name"], json!({"name": text})),
        v("variante_umbenennen", &["name", "neu"], json!({"name": text, "neu": text})),
        v("variante_entfernen", &["name"], json!({"name": text})),
        v("eg_heben", &["dz"], json!({"variante": text, "dz": zahl, "folgen": texte})),
        v("anschluesse_aufheben", &[], json!({})),
    ]}});
    let vergleich = json!({"type": "array", "items": text, "minItems": 2, "maxItems": 2});
    json!({"anyOf": [
        {"type": "object", "additionalProperties": false, "required": ["vorgaenge"],
         "properties": {"vorgaenge": vorgaenge, "vergleich": vergleich}},
        {"type": "object", "additionalProperties": false, "required": ["vergleich"],
         "properties": {"vergleich": vergleich}},
    ]})
}

fn auszug(p: &Plan) -> R<Value> {
    let (forms, s) = studie(p)?;
    let t = &s.surface;
    let code = |k: usize| t.points[k].code.as_str();
    let hilf = forms.hilfspunkte();
    let punkte = (0..s.ansprechbar).filter(|k| !hilf.contains(k)).map(|k| {
        let n = &t.points[k];
        let mut v = json!([n.code, rund(n.p.x), rund(n.p.y), rund(n.z)]);
        if !movable(t, k) {
            v.as_array_mut().unwrap().push(json!("fest"));
        }
        v
    });
    let mut v = json!({
        "eg_hoehe": rund(s.site.datum),
        "felder_je_punkt": "Kennung, X, Y, Höhe",
        "punkte": liste(punkte, 2200),
    });
    let Some(h) = s.hang() else {
        return Ok(v);
    };
    v["varianten"] = h
        .varianten
        .iter()
        .map(|v| json!([v.name, rund(v.eg)]))
        .collect();
    v["gewaehlte_variante"] = json!(h.variante().name);
    let befunde = s.befunde()?;
    let zeilen = h.anschluesse.iter().zip(&h.variante().lagen).zip(&befunde);
    let zeilen = zeilen.map(|((a, l), b)| {
        let ids = a.punkte.iter().map(|&k| code(k)).collect::<Vec<_>>();
        json!([a.name, ids.join(" "), l.kopplung.text(), rund(l.gefaelle), rund(b.hoehe), a.bauteil.map(rund)])
    });
    v["felder_je_anschluss"] =
        json!("Name, Punkte, Kopplung, Gefälle in %, Höhe, Bauteil zum EG");
    v["anschluesse"] = liste(zeilen, 1100);
    let wege = s.neigungen()?;
    v["uebergaenge"] = liste(wege.iter().map(|n| json!([n.name, n.text()])), 500);
    if !h.gesperrt.is_empty() {
        v["gesperrt"] = liste(h.gesperrt.keys().map(|&k| json!(code(k))), 200);
    }
    Ok(v)
}

fn vorschau(p: &Plan, text: &str) -> R<Vorschau> {
    frei(p)?;
    let a = lesen(text)?;
    let base = &p.book.site;
    let (forms, s) = studie(p)?;
    let mut v = Vorschau::default();
    let mut stand = forms.clone();
    let m3 = |x: f64| Some(format!("{} m³", meter(x)));
    if a.vorgaenge.is_empty() {
        v.auskunft = true;
    } else {
        let (f, neu, texte) = s.koppeln_alle(base, &forms, &a.vorgaenge)?;
        v.betroffen.push("Geplantes Gelände".into());
        for (i, t) in texte.into_iter().enumerate() {
            v.aenderungen
                .push(zeile(format!("Schritt {}", i + 1), None, Some(t)));
        }
        if (s.site.datum - neu.site.datum).abs() > GLEICH {
            v.betroffen.push("Höhenlage des Hauses".into());
            let eg = |s: &Study| Some(format!("{} m", meter(s.site.datum)));
            v.aenderungen.push(zeile("EG ±0,00", eg(&s), eg(&neu)));
        }
        let (x, y) = (s.site.masses()?, neu.site.masses()?);
        for (name, x, y) in [
            ("Abtrag gegen Bestand", x.cut, y.cut),
            ("Auftrag gegen Bestand", x.fill, y.fill),
        ] {
            if (x - y).abs() >= 0.005 {
                v.aenderungen.push(zeile(name, m3(x), m3(y)));
            }
        }
        for b in neu.befunde()? {
            let Some((text, achtung)) = b.urteil() else {
                continue;
            };
            let zeile_neu = format!("{} m · {text}", meter(b.hoehe));
            v.aenderungen
                .push(zeile(b.name.clone(), None, Some(zeile_neu)));
            if achtung {
                v.unsicher.push(format!("{}: {text}.", b.name));
            }
        }
        for n in neu.neigungen()? {
            v.aenderungen
                .push(zeile(n.name.clone(), None, Some(n.text())));
            if let Some(h) = n.hoechstens.filter(|_| n.ueberschritten()) {
                v.unsicher
                    .push(format!("{}: steiler als {} %.", n.name, meter(h)));
            }
        }
        v.unsicher.push(
            "Vorentwurf. Standsicherheit, Baugrund und Entwässerung sind nicht geprüft.".into(),
        );
        stand = f;
    }
    if let Some([x, y]) = &a.vergleich {
        let h = stand.hang.as_ref().ok_or("Es gibt noch keine Varianten.")?;
        let paar = [h.variante_mit(x)?, h.variante_mit(y)?];
        let q = Vergleich::neu(base, &stand, paar)?;
        if v.auskunft {
            v.betroffen.push(format!("„{x}“ und „{y}“"));
        }
        let [a, b] = &q.staende;
        let eg = |z: f64| Some(format!("{} m", meter(z)));
        v.aenderungen
            .push(zeile("Vergleich", Some(x.clone()), Some(y.clone())));
        v.aenderungen.push(zeile("EG ±0,00", eg(a.eg), eg(b.eg)));
        v.aenderungen
            .push(zeile("Abtrag", m3(a.mengen.cut), m3(b.mengen.cut)));
        v.aenderungen
            .push(zeile("Auftrag", m3(a.mengen.fill), m3(b.mengen.fill)));
        for z in q.anschluesse().into_iter().chain(q.uebergaenge()) {
            if z.geaendert {
                let [vor, nach] = z.werte;
                v.aenderungen.push(zeile(z.name, Some(vor), Some(nach)));
            }
        }
        for (i, f) in q.flaechen.iter().enumerate().take(6) {
            let ort = format!(
                "Differenzfläche {} bei X {} · Y {}",
                i + 1,
                meter(f.mitte.x),
                meter(f.mitte.y)
            );
            v.aenderungen.push(zeile(ort, None, Some(f.text())));
        }
    }
    Ok(v)
}

fn ausfuehren(p: &mut Plan, text: &str) -> R<String> {
    frei(p)?;
    let a = lesen(text)?;
    if a.vorgaenge.is_empty() {
        return Err("Der Vergleich ändert nichts. Es gibt nichts zu übernehmen.".into());
    }
    let (forms, s) = studie(p)?;
    let (_, neu, texte) = s.koppeln_alle(&p.book.site, &forms, &a.vorgaenge)?;
    panel::Trial {
        uid: p.book.meta.uid.clone(),
        epoch: p.revision.epoch(),
        site: neu.site,
    }
    .apply(p)?;
    Ok(texte.join(" · "))
}
