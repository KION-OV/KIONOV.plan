//! KI-10 · Wände und Attika am Dach im Verzeichnis der Fachaufträge. Der Agent
//! nennt nur, was sich ändert. Ausgeführt wird dieselbe Fachoperation wie im
//! Rechtsklickmenü.
use super::giebel::{Giebelart, Giebeloeffnung, STURZ};
use super::vorgang::Dachwechsel;
use super::*;
use crate::agent::fachauftraege::{liste, rund, variante, zeile, Fachauftrag, Ruecknahme, Vorschau, LISTE_BYTES};
use crate::app::Plan;
use serde_json::{json, Value};

/// Kennung für eine neue Öffnung. Die dauerhafte vergibt das Programm.
const NEU: &str = "neu";

pub(crate) static FACHAUFTRAG: Fachauftrag = Fachauftrag {
    name: "dachwaende",
    titel: "Wände und Attika am Dach",
    beschreibung: "Außen- und Innenwände bis zur Dachunterseite führen, Fenster und Öffnungen im Giebel setzen, ändern oder entfernen, Attika mit Blech oder Platte abdecken, Fußpfette und Traufbrett an der Traufe. Die Vorschau nennt Maße und Wandvolumen.",
    anleitung: "Fachauftrag Wände und Attika am Dach. Längen in Metern, nur die Maße von Attikaabdeckung, Fußpfette und Traufbrett in Millimetern. „mitte“ zählt ab Wandanfang entlang der Wand, „unten“ ist die Unterkante über dem Fertigfußboden des Geschosses. Die Lage der Wände steht in „daten“ mit X nach rechts und Y nach unten.\n„giebelfenster“ setzt oder ändert eine Öffnung über der Wandkrone. Für eine neue ist „id“ gleich „neu“, dann sind „mitte“, „unten“, „breite“ und „hoehe“ nötig. Sonst nenne nur, was sich ändert. „art“ ist „fenster“ oder „oeffnung“. Die Öffnung muss samt „sturz“ zwischen „beginn“ und Dachunterseite liegen. „hoechste“ gilt nur an der höchsten Stelle der Wand, zu den Seiten fällt das Dach ab. „sturz“ ist ein Entwurfsmaß und keine Bemessung.\n„waende_fuehren“ führt alle Wände unter dem Dach bis zu dessen Unterseite.\n„attikaabdeckung“ setzt oder ändert die Abdeckung einer vorhandenen Attika. „art“ ist „blech“ oder „platte“, für eine neue Abdeckung nötig. „innen“ und „aussen“ sind Überstände, „gefaelle“ gilt in Prozent zum Dach hin. „fusspfette“ und „traufbrett“ gelten für alle Traufen eines Sparrendachs („sparren“ ist wahr). „kerve“ ist die Kerventiefe rechtwinklig zum Sparren, „abstand“ liegt zwischen Außenwandflucht und Außenseite der Pfette, positiv nach innen, „auskragung“ ist ihr Überstand am Giebel. Beim Traufbrett gibt es „dicke“ und „hoehe“. Nicht genannte Maße bleiben, fehlende bleiben offen. Schlage keine Maße vor. Genau ein Vorgang je Antwort. Fehlt ein Maß, frage nach. Keine Aussage zu Tragfähigkeit, Nachweis oder Freigabe.",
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
    Giebelfenster {
        dach: String,
        wand: u32,
        id: String,
        name: Option<String>,
        art: Option<Giebelart>,
        mitte: Option<f64>,
        unten: Option<f64>,
        breite: Option<f64>,
        hoehe: Option<f64>,
        sturz: Option<f64>,
    },
    GiebelEntfernen { dach: String, id: String },
    WaendeFuehren { dach: String },
    /// Maße in Millimetern, Gefälle in Prozent.
    Attikaabdeckung {
        dach: String,
        art: Option<Abdeckungsart>,
        dicke: Option<f64>,
        innen: Option<f64>,
        aussen: Option<f64>,
        tropfkante: Option<f64>,
        gefaelle: Option<f64>,
    },
    AttikaabdeckungEntfernen { dach: String },
    /// Maße in Millimetern.
    Fusspfette {
        dach: String,
        breite: Option<f64>,
        hoehe: Option<f64>,
        kerve: Option<f64>,
        abstand: Option<f64>,
        auskragung: Option<f64>,
    },
    FusspfetteEntfernen { dach: String },
    /// Maße in Millimetern.
    Traufbrett { dach: String, dicke: Option<f64>, hoehe: Option<f64> },
    TraufbrettEntfernen { dach: String },
}
impl Auftrag {
    fn aus_json(text: &str) -> R<Self> {
        serde_json::from_str(text).map_err(|e| format!("Auftrag zu den Wänden unter dem Dach unlesbar: {e}"))
    }
    fn dach(&self) -> &str {
        match self {
            Self::Giebelfenster { dach, .. }
            | Self::GiebelEntfernen { dach, .. }
            | Self::WaendeFuehren { dach }
            | Self::Attikaabdeckung { dach, .. }
            | Self::AttikaabdeckungEntfernen { dach }
            | Self::Fusspfette { dach, .. }
            | Self::FusspfetteEntfernen { dach }
            | Self::Traufbrett { dach, .. }
            | Self::TraufbrettEntfernen { dach } => dach,
        }
    }
    /// Geprüfter Wechsel, noch nicht übernommen.
    fn wechsel(self, p: &Plan) -> R<Dachwechsel> {
        let fehlt = |was: &str| format!("Im Auftrag fehlt: {was}. Bitte ergänzen.");
        match self {
            Self::Giebelfenster { dach, wand, id, name, art, mitte, unten, breite, hoehe, sturz } => {
                let alt = giebel::alle(&p.book).iter().find(|o| o.id == id && o.dach == dach);
                if id != NEU && alt.is_none() {
                    return Err("Diese Giebelöffnung gibt es nicht.".into());
                }
                let mass = |neu: Option<f64>, alt: Option<f64>, was: &str| neu.or(alt).ok_or_else(|| fehlt(was));
                let oeffnung = Giebeloeffnung {
                    id: alt.map(|o| o.id.clone()).unwrap_or_default(),
                    dach: dach.clone(),
                    wand,
                    name: name.or(alt.map(|o| o.name.clone())).unwrap_or_default(),
                    art: art.or(alt.map(|o| o.art)).unwrap_or_default(),
                    mitte: mass(mitte, alt.map(|o| o.mitte), "Mitte der Öffnung")?,
                    unten: mass(unten, alt.map(|o| o.unten), "Unterkante der Öffnung")?,
                    breite: mass(breite, alt.map(|o| o.breite), "Breite der Öffnung")?,
                    hoehe: mass(hoehe, alt.map(|o| o.hoehe), "Höhe der Öffnung")?,
                    sturz: sturz.or(alt.map(|o| o.sturz)).unwrap_or(STURZ),
                };
                p.dach_pruefen(Aenderung::Giebel { dach, oeffnung })
            }
            Self::GiebelEntfernen { dach, id } => p.dach_pruefen(Aenderung::GiebelEntfernen { dach, id }),
            Self::WaendeFuehren { dach } => {
                let w = p.dach_waende_pruefen(&dach)?;
                if w.book == p.book { Err("Alle Wände unter diesem Dach sind schon angeschlossen.".into()) } else { Ok(w) }
            }
            Self::Attikaabdeckung { dach, art, dicke, innen, aussen, tropfkante, gefaelle } => {
                let a = attika(p, &dach)?;
                let art = art.or(a.abdeckung.map(|x| x.art)).ok_or_else(|| fehlt("Art der Abdeckung, Blech oder Platte"))?;
                let alt = a.abdeckung.unwrap_or(Abdeckung::neu(art));
                let abdeckung = Some(Abdeckung {
                    art,
                    dicke: dicke.or(alt.dicke),
                    innen: innen.or(alt.innen),
                    aussen: aussen.or(alt.aussen),
                    tropfkante: tropfkante.or(alt.tropfkante),
                    gefaelle: gefaelle.or(alt.gefaelle),
                });
                p.dach_pruefen(Aenderung::Attika { dach, attika: Some(Attika { abdeckung, ..a }) })
            }
            Self::AttikaabdeckungEntfernen { dach } => {
                let a = attika(p, &dach)?;
                if a.abdeckung.is_none() {
                    return Err("Diese Attika hat keine Abdeckung.".into());
                }
                p.dach_pruefen(Aenderung::Attika { dach, attika: Some(Attika { abdeckung: None, ..a }) })
            }
            Self::Fusspfette { dach, breite, hoehe, kerve, abstand, auskragung } => {
                let alt = finden(p, &dach)?.traufholz.pfette.unwrap_or_default();
                let pfette = Fusspfette {
                    breite: breite.or(alt.breite),
                    hoehe: hoehe.or(alt.hoehe),
                    kerve: kerve.or(alt.kerve),
                    abstand: abstand.or(alt.abstand),
                    auskragung: auskragung.or(alt.auskragung),
                };
                if pfette == Fusspfette::default() {
                    return Err(fehlt("Breite und Höhe der Fußpfette"));
                }
                p.dach_pruefen(Aenderung::Fusspfette { dach, pfette: Some(pfette) })
            }
            Self::FusspfetteEntfernen { dach } => p.dach_pruefen(Aenderung::Fusspfette { dach, pfette: None }),
            Self::Traufbrett { dach, dicke, hoehe } => {
                let alt = finden(p, &dach)?.traufholz.brett.unwrap_or_default();
                let brett = Traufbrett { dicke: dicke.or(alt.dicke), hoehe: hoehe.or(alt.hoehe) };
                if brett == Traufbrett::default() {
                    return Err(fehlt("Dicke und Höhe des Traufbretts"));
                }
                p.dach_pruefen(Aenderung::Traufbrett { dach, brett: Some(brett) })
            }
            Self::TraufbrettEntfernen { dach } => p.dach_pruefen(Aenderung::Traufbrett { dach, brett: None }),
        }
    }
}

fn finden<'a>(p: &'a Plan, dach: &str) -> R<&'a Dach> {
    daecher(&p.book).iter().find(|d| d.id == dach).ok_or_else(|| "Das Dach fehlt.".into())
}
/// Attika eines Dachs. Ohne Attika gibt es nichts abzudecken.
fn attika(p: &Plan, dach: &str) -> R<Attika> {
    finden(p, dach)?.attika.ok_or_else(|| "Das Dach hat keine Attika.".into())
}

fn schema() -> Value {
    let (zahl, text) = (json!({"type": "number"}), json!({"type": "string"}));
    let v = |wert: &str, noetig: &[&str], felder: Value| variante("vorgang", wert, noetig, felder);
    json!({"anyOf": [
        v("giebelfenster", &["dach", "wand", "id"], json!({
            "dach": text, "wand": {"type": "integer"}, "id": text, "name": text,
            "art": {"type": "string", "enum": ["fenster", "oeffnung"]},
            "mitte": zahl, "unten": zahl, "breite": zahl, "hoehe": zahl, "sturz": zahl})),
        v("giebel_entfernen", &["dach", "id"], json!({"dach": text, "id": text})),
        v("waende_fuehren", &["dach"], json!({"dach": text})),
        v("attikaabdeckung", &["dach"], json!({
            "dach": text, "art": {"type": "string", "enum": ["blech", "platte"]},
            "dicke": zahl, "innen": zahl, "aussen": zahl, "tropfkante": zahl, "gefaelle": zahl})),
        v("attikaabdeckung_entfernen", &["dach"], json!({"dach": text})),
        v("fusspfette", &["dach"], json!({
            "dach": text, "breite": zahl, "hoehe": zahl, "kerve": zahl, "abstand": zahl, "auskragung": zahl})),
        v("fusspfette_entfernen", &["dach"], json!({"dach": text})),
        v("traufbrett", &["dach"], json!({"dach": text, "dicke": zahl, "hoehe": zahl})),
        v("traufbrett_entfernen", &["dach"], json!({"dach": text})),
    ]})
}

/// Dächer mit ihren geführten Wänden und den vorhandenen Öffnungen.
fn auszug(p: &Plan) -> R<Value> {
    let b = &p.book;
    if daecher(b).is_empty() {
        return Err("Im Projekt gibt es noch kein Dach.".into());
    }
    let punkt = |q: Pt| json!([rund(q.x), rund(q.y)]);
    let koepfe = wand::koepfe(&p.doc, b);
    let waende = koepfe.iter().map(|k| {
        let ende = b.plan(&p.doc, k.wand).items.iter().find(|w| w.id == k.wand).map_or(k.achse.0, |w| w.b);
        let beginn = k.ganz().iter().map(|t| t.unten).fold(f64::MIN, f64::max);
        json!({"wand": k.wand, "dach": k.dach, "innen": k.innen, "von": punkt(k.achse.0), "bis": punkt(ende),
            "beginn": rund(beginn), "hoechste": rund(k.hoechste())})
    });
    let oeffnungen = giebel::alle(b).iter().map(|o| {
        json!({"id": o.id, "dach": o.dach, "wand": o.wand, "name": o.name, "art": o.art, "mitte": rund(o.mitte),
            "unten": rund(o.unten), "breite": rund(o.breite), "hoehe": rund(o.hoehe), "sturz": rund(o.sturz)})
    });
    Ok(json!({
        "daecher": liste(daecher(b).iter().map(|d| json!({"dach": d.id, "name": d.name, "waende_gefuehrt": d.waende, "attika": d.attika,
            "sparren": rand::traufe::sparren(d.dachtyp()).is_some(), "fusspfette": d.traufholz.pfette, "traufbrett": d.traufholz.brett})), 1200),
        "waende": liste(waende, LISTE_BYTES),
        "oeffnungen": liste(oeffnungen, 1200),
    }))
}

/// Öffnungen und Wandanschlüsse eines Dachs als Zeilen (Schlüssel, Titel,
/// Wert).
fn eintraege(p: &Plan, b: &Book, d: &Dach) -> Vec<(String, String, String)> {
    let komma = |s: String| s.replace('.', ",");
    let mut out = Vec::new();
    for o in giebel::alle(b).iter().filter(|o| o.dach == d.id) {
        let masse = komma(format!("{:.2} × {:.2} m", o.breite, o.hoehe));
        let lage = komma(format!("Mitte bei {:.2} m, Unterkante {:.2} m, Sturz {:.2} m", o.mitte, o.unten, o.sturz));
        out.push((format!("oeffnung/{}", o.name), o.name.clone(), format!("{} · {masse} · {lage}", o.art.titel())));
    }
    if let Some(a) = d.attika.and_then(|a| a.abdeckung) {
        let masse = [
            ("Dicke", a.dicke, "mm"),
            ("Überstand innen", a.innen, "mm"),
            ("Überstand außen", a.aussen, "mm"),
            ("Tropfkante", a.tropfkante, "mm"),
            ("Gefälle", a.gefaelle, "%"),
        ];
        let mut wert = a.art.titel().to_string();
        for (was, zahl, einheit) in masse {
            wert += &zahl.map_or(format!(" · {was} offen"), |z| komma(format!(" · {was} {z} {einheit}")));
        }
        out.push(("abdeckung".into(), "Attikaabdeckung".into(), wert));
    }
    let gemessen = |werte: &[(&str, Option<f64>)]| {
        let teile: Vec<String> =
            werte.iter().map(|(was, zahl)| zahl.map_or(format!("{was} offen"), |z| komma(format!("{was} {z} mm")))).collect();
        teile.join(" · ")
    };
    if let Some(x) = d.traufholz.pfette {
        let wert = gemessen(&[
            ("Breite", x.breite),
            ("Höhe", x.hoehe),
            ("Kerventiefe", x.kerve),
            ("Abstand von der Außenwandflucht", x.abstand),
            ("Überstand am Giebel", x.auskragung),
        ]);
        out.push(("fusspfette".into(), "Fußpfette".into(), wert));
    }
    if let Some(x) = d.traufholz.brett {
        out.push(("traufbrett".into(), "Traufbrett".into(), gemessen(&[("Dicke", x.dicke), ("Höhe", x.hoehe)])));
    }
    for k in wand::koepfe(&p.doc, b).iter().filter(|k| k.dach == d.id) {
        let art = if k.innen { "Innenwand" } else { "Außenwand" };
        out.push((format!("wand/{}", k.wand), format!("{art} #{} bis zum Dach", k.wand), komma(format!("{:.3} m³", k.volumen()))));
    }
    for (id, f) in &b.volumes.forms.0 {
        if f.head.as_ref().is_some_and(|h| d.flaechen.contains(&h.roof)) {
            out.push((format!("form/{id}"), format!("Innenwand #{id} bis zum Dach"), "angeschlossen".into()));
        }
    }
    out
}

fn vorschau(p: &Plan, text: &str) -> R<Vorschau> {
    let auftrag = Auftrag::aus_json(text)?;
    let d = daecher(&p.book).iter().find(|d| d.id == auftrag.dach()).ok_or("Das Dach fehlt.")?;
    let mut v = Vorschau::default();
    v.betroffen.push(d.name.clone());
    match &auftrag {
        Auftrag::Giebelfenster { wand, id, sturz, .. } => {
            v.betroffen.push(format!("Wand #{wand}"));
            if id == NEU && sturz.is_none() {
                v.unsicher.push(format!("Sturzhöhe {STURZ:.2} m angenommen, nicht bemessen").replace('.', ","));
            }
        }
        Auftrag::GiebelEntfernen { .. }
        | Auftrag::Attikaabdeckung { .. }
        | Auftrag::AttikaabdeckungEntfernen { .. }
        | Auftrag::FusspfetteEntfernen { .. }
        | Auftrag::TraufbrettEntfernen { .. } => {}
        Auftrag::Fusspfette { .. } | Auftrag::Traufbrett { .. } => v.unsicher.push("Gilt für alle Traufen dieses Dachs".into()),
        Auftrag::WaendeFuehren { .. } => v.unsicher.push("Betrifft alle Wände unter diesem Dach".into()),
    }
    let w = auftrag.wechsel(p)?;
    let danach = daecher(&w.book).iter().find(|x| x.id == d.id).unwrap_or(d);
    let (alt, neu) = (eintraege(p, &p.book, d), eintraege(p, &w.book, danach));
    for (k, titel, wert) in &neu {
        let vorher = alt.iter().find(|x| x.0 == *k).map(|x| x.2.clone());
        if vorher.as_ref() != Some(wert) {
            v.aenderungen.push(zeile(titel.clone(), vorher, Some(wert.clone())));
        }
    }
    for (_, titel, wert) in alt.iter().filter(|x| !neu.iter().any(|y| y.0 == x.0)) {
        v.aenderungen.push(zeile(titel.clone(), Some(wert.clone()), None));
    }
    Ok(v)
}

fn ausfuehren(p: &mut Plan, text: &str) -> R<String> {
    let w = Auftrag::aus_json(text)?.wechsel(p)?;
    p.dach_uebernehmen(w)
}
