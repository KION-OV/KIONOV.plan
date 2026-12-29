//! LAND-03, LAND-04, LAND-14 · Flurstücke und Auflagen im Verzeichnis der Fachaufträge.
//!
//! Der Agent führt dieselben Schritte aus wie die Oberfläche. Er sieht nur
//! lokale Meter, keine Gitterkoordinaten. Belege für Ausnahmen und Freigaben
//! trägt immer eine Person ein.
use super::auflagen::ansatz::{Ansatz, Giebelform, Posten}; // LAND-14
use super::auflagen::{self, Art, Auflage, Ausnahme, Gelaendebezug, Herkunft};
use super::flurstuecke::{weg, Eingriff, Parzelle};
use super::umgebung::{Ebene, Ebenenart, Form, Hoehen, Objekt};
use super::*;
use crate::agent::fachauftraege::{liste, rund, variante, zeile, Fachauftrag, Ruecknahme, Vorschau, LISTE_BYTES};
use crate::app::Plan;
use crate::detail::Book;
use crate::regelwerk::grundlage::Bindung; // EUR-08
use crate::wegsuche::grenzwert::{Angabe, Urteil};
use serde_json::{json, Value};
use std::collections::BTreeMap;

mod grundlagen; // EUR-08
pub(crate) use grundlagen::GRUNDLAGEN;

pub(crate) static FLURSTUECKE: Fachauftrag = Fachauftrag {
    name: "flurstuecke",
    titel: "Flurstücke und Umgebung",
    beschreibung: "Flurstücke als Entwurf verbinden, trennen und teilen, Grenzpunkte versetzen und die Umgebung in Ebenen eintragen.",
    anleitung: "Fachauftrag Flurstücke. Koordinaten in lokalen Metern, X nach Osten bei ungedrehter Lage, Y nach unten. Norden ist −Y. Absolute Höhen in Metern.\nDas Kataster bleibt unverändert, jeder Eingriff ist ein Entwurf. „verbinden“ braucht eine gemeinsame Grenze und eine neue Kennung. „trennen“ nimmt eine Verbindung zurück. „teilen“ schneidet mit einer Linie, die an beiden Enden über das Flurstück hinausreicht. Die erste Kennung bekommt der westliche Teil. „grenzpunkt_versetzen“ gilt für alle Flurstücke an diesem Punkt, „von“ steht in „daten“. „schritt_aufheben“ nennt die Nummer aus „entwurfsschritte“.\n„ebene_anlegen“ braucht eine Quelle. Ist ihr Datum unbekannt, lass „stand“ leer. „objekt_eintragen“ trägt Straße, Nachbargebäude, Baum, Gewässer oder Messpunkt ein. Höhen nur, wenn sie im Auftrag stehen. „ebene_zeigen“ blendet eine Ebene im Lageplan und in 3D ein oder aus.\n„pruefen“ gibt nur Auskunft. Genau ein Vorgang je Antwort. Fehlt eine Kennung, ein Maß oder die Quelle, frage nach.",
    schema: flurstuecke_schema,
    auszug: flurstuecke_auszug,
    vorschau: flurstuecke_vorschau,
    ausfuehren: |p, t| ausfuehren(p, flurstuecke_lesen(p, t)?),
    stand: None,
    ruecknahme: Ruecknahme::Verlauf,
};
pub(crate) static AUFLAGEN: Fachauftrag = Fachauftrag {
    name: "auflagen",
    titel: "Baufenster und Auflagen",
    beschreibung: "Baulinien, Abstände, Höhen, Rechte und Ausnutzung aus belegten Vorgaben eintragen und Hauslagen dagegen prüfen.",
    anleitung: "Fachauftrag Auflagen. Koordinaten in lokalen Metern, Y nach unten, Norden ist −Y.\nWerte, Fundstellen und Dokumente stehen im Auftrag. Du kennst keine Bauvorschriften und ergänzt keine Zahl. Zu „wert“ gehören immer „fundstelle“, „stand“ und „profil“, ein gewähltes Regelprofil aus „daten“. Fehlt etwas, trage die Auflage ohne Wert ein und nenne unter „unsicher“, was offen ist, oder frage nach.\nBedeutung von „wert“: Baulinie größte Abweichung in m, Grenzabstand Mindestabstand in m, Abstandsfläche Faktor zur Wandhöhe mit „mindest“ in m, Höhe in m, Wegerecht ganze Breite in m, Schutzstreifen Breite je Seite in m, Grundflächen- und Geschossflächenzahl als Zahl. Die Baugrenze hat keinen Wert, sondern einen geschlossenen Verlauf. Baulinie, Baugrenze, Wegerecht und Schutzstreifen brauchen „verlauf“ und „dokument“. Abstandsfläche und Höhe brauchen „bezug“.\n„ansaetze“ sagt, wie weit etwas zählt, 0 heißt gar nicht. Abstandsfläche: „traufe“ und „giebel“ als Anteil der Dach- und Giebelhöhe, „neigung“ in °, bis zu der sie gelten, „ecken“ als Anteil der Tiefe für den Bogen, dazu „giebelform“. Sonst: „ueberstand“ in m, bis zu dem der Dachüberstand nicht zählt, und „unten“ für Untergeschosse, je nach Art als Abstand, Breite oder Anteil. Nenne nur Ansätze aus dem Auftrag. Fehlende bleiben offen.\n„auflage_setzen“ ersetzt eine gleichnamige Auflage vollständig, auch ihre Ansätze. „ausnahme_vormerken“ trägt nur den Wunsch ein. Sie gilt nur für das heutige Baugrundstück. Wert, Beleg und Entscheidung ergänzt eine Person, bis dahin wirkt sie nicht. Eine Hauslage gibt nur eine Person frei.\n„pruefen“ gibt nur Auskunft. Genau ein Vorgang je Antwort.",
    schema: auflagen_schema,
    auszug: auflagen_auszug,
    vorschau: auflagen_vorschau,
    ausfuehren: |p, t| ausfuehren(p, auflagen_lesen(p, t)?),
    stand: None,
    ruecknahme: Ruecknahme::Verlauf,
};

type Ort = [f64; 2];

#[derive(Deserialize)]
#[serde(rename_all = "snake_case", tag = "vorgang", deny_unknown_fields)]
enum Flurauftrag {
    Verbinden { parzellen: Vec<String>, kennung: String },
    Trennen { kennung: String },
    Teilen { parzelle: String, linie: Vec<Ort>, kennungen: [String; 2] },
    GrenzpunktVersetzen { von: Ort, nach: Ort },
    SchrittAufheben { nummer: usize },
    EbeneAnlegen {
        name: String,
        art: Ebenenart,
        quelle: String,
        #[serde(default)]
        stand: String,
        #[serde(default)]
        hoehensystem: String,
    },
    ObjektEintragen {
        ebene: String,
        name: String,
        form: Form,
        punkte: Vec<Ort>,
        gelaende: Option<f64>,
        traufe: Option<f64>,
        oben: Option<f64>,
    },
    /// LAND-13
    EbeneZeigen { ebene: String, an: bool },
    Pruefen {},
}
#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Bezugsart {
    TiefsterPunkt,
    Eckenmittel,
    Fest,
}
#[derive(Deserialize)]
#[serde(rename_all = "snake_case", tag = "vorgang", deny_unknown_fields)]
enum Auflagenauftrag {
    AuflageSetzen {
        name: String,
        art: Art,
        #[serde(default)]
        verlauf: Vec<Ort>,
        #[serde(default)]
        geschlossen: bool,
        dokument: Option<String>,
        #[serde(default)]
        dokument_stand: String,
        wert: Option<f64>,
        mindest: Option<f64>,
        fundstelle: Option<String>,
        stand: Option<String>,
        profil: Option<String>,
        bezug: Option<Bezugsart>,
        bezugshoehe: Option<f64>,
        #[serde(default)]
        ansaetze: BTreeMap<Posten, f64>, // LAND-14
        giebelform: Option<Giebelform>, // LAND-14
        #[serde(default)]
        unsicher: String,
    },
    AuflageEntfernen { name: String },
    Baugrundstueck { flurstuecke: Vec<String> },
    AusnahmeVormerken {
        auflage: String,
        hauslage: String,
        #[serde(default)]
        untergeschoss: bool, // LAND-14
        gegenstand: String,
        begruendung: String,
    },
    Pruefen { hauslage: String },
}
/// Ein Schritt oder eine reine Auskunft.
enum Auftrag {
    Schritt(Schritt),
    Auskunft(String),
}

fn grundstueck(p: &Plan) -> R<(&Grundstueck, Lage)> {
    let g = p.book.site.grundstueck.as_deref().ok_or("Zuerst unter „Standort“ ein Kataster einlesen.")?;
    Ok((g, g.lage.ok_or("Zuerst Flurstücke wählen, damit die Lage im Projekt feststeht.")?))
}
fn gitter(l: Lage, p: Ort) -> R<XY> {
    if !endlich(p) {
        return Err("Koordinaten in Metern angeben.".into());
    }
    Ok(l.gitter(Pt::new(p[0], p[1])))
}
fn ort(l: Lage, p: XY) -> Value {
    let q = l.lokal(p);
    json!([rund(q.x), rund(q.y)])
}
/// Der Auszug rundet auf Millimeter. Gemeint ist der genaue Grenzpunkt.
fn fangen(stand: &[Parzelle], p: XY) -> XY {
    stand
        .iter()
        .flat_map(|x| x.flurstueck.punkte())
        .copied()
        .filter(|&q| weg(p, q) <= 0.005)
        .min_by(|&a, &b| weg(p, a).total_cmp(&weg(p, b)))
        .unwrap_or(p)
}

fn flurstuecke_lesen(p: &Plan, text: &str) -> R<Auftrag> {
    let a: Flurauftrag = serde_json::from_str(text).map_err(|e| format!("Auftrag zu Flurstücken unlesbar: {e}"))?;
    let (g, l) = grundstueck(p)?;
    let stand = g.parzellen()?;
    let punkte = |v: &[Ort]| v.iter().map(|&q| gitter(l, q).map(|q| fangen(&stand, q))).collect::<R<Vec<_>>>();
    let flur = |v| Auftrag::Schritt(Schritt::Flurstuecke(v));
    use flurstuecke::Vorgang as F;
    use umgebung::Vorgang as U;
    Ok(match a {
        Flurauftrag::Verbinden { parzellen, kennung } => flur(F::Eingriff(Eingriff::Verbinden { parzellen, kennung })),
        Flurauftrag::Trennen { kennung } => flur(F::Trennen { kennung }),
        Flurauftrag::Teilen { parzelle, linie, kennungen } => flur(F::Eingriff(Eingriff::Teilen { parzelle, linie: punkte(&linie)?, kennungen })),
        Flurauftrag::GrenzpunktVersetzen { von, nach } => flur(F::Eingriff(Eingriff::Grenzpunkt { von: fangen(&stand, gitter(l, von)?), nach: gitter(l, nach)? })),
        Flurauftrag::SchrittAufheben { nummer } => flur(F::Aufheben { nummer }),
        Flurauftrag::EbeneAnlegen { name, art, quelle, stand, hoehensystem } => Auftrag::Schritt(Schritt::Umgebung(U::Ebene(Ebene { name, art, quelle, stand, hoehensystem, datei: None, objekte: vec![], bild: None, sichtbar: true }))),
        Flurauftrag::ObjektEintragen { ebene, name, form, punkte, gelaende, traufe, oben } => {
            let punkte = punkte.iter().map(|&q| gitter(l, q)).collect::<R<Vec<_>>>()?;
            Auftrag::Schritt(Schritt::Umgebung(U::Objekt { ebene, objekt: Objekt { name, form, punkte, hoehen: Hoehen { gelaende, traufe, oben } } }))
        }
        Flurauftrag::EbeneZeigen { ebene, an } => Auftrag::Schritt(Schritt::Umgebung(U::Sichtbar { ebene, an })),
        Flurauftrag::Pruefen {} => Auftrag::Auskunft(String::new()),
    })
}
fn auflagen_lesen(p: &Plan, text: &str) -> R<Auftrag> {
    let a: Auflagenauftrag = serde_json::from_str(text).map_err(|e| format!("Auftrag zu Auflagen unlesbar: {e}"))?;
    let (g, l) = grundstueck(p)?;
    use auflagen::Vorgang as V;
    let v = match a {
        Auflagenauftrag::AuflageSetzen { name, art, verlauf, geschlossen, dokument, dokument_stand, wert, mindest, fundstelle, stand, profil, bezug, bezugshoehe, ansaetze, giebelform, unsicher } => {
            let angabe = |wert: f64| -> R<Angabe> {
                let fehlt = |was: &str| format!("Zum Wert fehlt {was}.");
                Ok(Angabe {
                    wert,
                    fundstelle: fundstelle.clone().ok_or_else(|| fehlt("die Fundstelle"))?,
                    stand: stand.clone().ok_or_else(|| fehlt("der Stand der Quelle"))?,
                    profil: profil.clone().ok_or_else(|| fehlt("das Regelprofil"))?,
                })
            };
            let regeln = &p.book.regelwerk;
            let binden = |w: Option<f64>| w.map(|w| angabe(w)?.binden(regeln)).transpose();
            let bezug = match (bezug, bezugshoehe) {
                (Some(Bezugsart::Fest), Some(h)) => Some(Gelaendebezug::Fest(h)),
                (Some(Bezugsart::Fest), None) => return Err("Zum festen Bezug fehlt „bezugshoehe“.".into()),
                (_, Some(_)) => return Err("„bezugshoehe“ gehört nur zum festen Bezug.".into()),
                (Some(Bezugsart::TiefsterPunkt), None) => Some(Gelaendebezug::TiefsterPunkt),
                (Some(Bezugsart::Eckenmittel), None) => Some(Gelaendebezug::Eckenmittel),
                (None, None) => None,
            };
            // EUR-08: Verlauf und Dokument gehören zur selben Grundlage.
            let grundlage = match (&dokument, &profil) {
                (Some(_), Some(k)) => Some(Bindung::an(regeln, k)?),
                _ => None,
            };
            V::Auflage(Auflage {
                name,
                grundlage,
                art,
                verlauf: verlauf.iter().map(|&q| gitter(l, q)).collect::<R<Vec<_>>>()?,
                geschlossen,
                herkunft: dokument.map(|dokument| Herkunft { dokument, stand: dokument_stand }),
                wert: binden(wert)?,
                mindest: binden(mindest)?,
                bezug,
                ansaetze: ansaetze.into_iter().map(|(k, w)| Ok((k, Ansatz::binden(&angabe(w)?, regeln)?))).collect::<R<_>>()?,
                giebelform,
                unsicher,
            })
        }
        Auflagenauftrag::AuflageEntfernen { name } => V::Entfernen { name },
        Auflagenauftrag::Baugrundstueck { flurstuecke } => V::Baugrundstueck(flurstuecke),
        Auflagenauftrag::AusnahmeVormerken { auflage, hauslage, untergeschoss: unten, gegenstand, begruendung } => {
            auflagen::haus::finden(&p.doc, &p.book, &hauslage)?;
            if g.auflagen.ausnahmen.iter().any(|x| x.gleiche(&auflage, &hauslage, unten) && (x.flurstuecke.is_empty() || x.umfasst(g.baugrundstueck()))) {
                return Err("Diese Ausnahme ist bereits eingetragen. Ändern kann sie eine Person.".into());
            }
            V::Ausnahme(Ausnahme { auflage, hauslage, unten, wert: None, angaben: crate::regelwerk::Ausnahme { gegenstand, begruendung, beleg: String::new() }, flurstuecke: vec![], entscheidung: None })
        }
        Auflagenauftrag::Pruefen { hauslage } => return Ok(Auftrag::Auskunft(hauslage)),
    };
    Ok(Auftrag::Schritt(Schritt::Auflagen(v)))
}

fn ausfuehren(p: &mut Plan, a: Auftrag) -> R<String> {
    let Auftrag::Schritt(s) = a else {
        return Err("Die Prüfung ändert nichts. Es gibt nichts zu übernehmen.".into());
    };
    Ok(p.grundstueck_anwenden(None, vec![s])?.join(" "))
}
/// Stand nach dem Schritt, ohne das Projekt zu ändern.
fn danach(g: &Grundstueck, s: Schritt) -> R<(Grundstueck, String)> {
    let mut n = g.clone();
    let t = n.anwenden(s)?;
    if n == *g {
        return Err("Der Auftrag ändert nichts.".into());
    }
    Ok((n, t))
}

fn texte() -> (Value, Value, Value, Value, Value) {
    let ort = json!({"type": "array", "items": {"type": "number"}, "minItems": 2, "maxItems": 2});
    (json!({"type": "number"}), json!({"type": "string"}), json!({"type": "array", "items": {"type": "string"}}), ort.clone(), json!({"type": "array", "items": ort}))
}
fn flurstuecke_schema() -> Value {
    let (zahl, text, worte, ort, orte) = texte();
    let v = |wert: &str, noetig: &[&str], felder: Value| variante("vorgang", wert, noetig, felder);
    let arten = Ebenenart::ALLE.map(|a| json!(a));
    json!({"anyOf": [
        v("verbinden", &["parzellen", "kennung"], json!({"parzellen": worte, "kennung": text})),
        v("trennen", &["kennung"], json!({"kennung": text})),
        v("teilen", &["parzelle", "linie", "kennungen"], json!({"parzelle": text, "linie": orte, "kennungen": worte})),
        v("grenzpunkt_versetzen", &["von", "nach"], json!({"von": ort, "nach": ort})),
        v("schritt_aufheben", &["nummer"], json!({"nummer": {"type": "integer"}})),
        v("ebene_anlegen", &["name", "art", "quelle"], json!({"name": text, "art": {"type": "string", "enum": arten}, "quelle": text, "stand": text, "hoehensystem": text})),
        v("objekt_eintragen", &["ebene", "name", "form", "punkte"], json!({"ebene": text, "name": text, "form": {"type": "string", "enum": ["punkt", "linie", "flaeche"]}, "punkte": orte, "gelaende": zahl, "traufe": zahl, "oben": zahl})),
        v("ebene_zeigen", &["ebene", "an"], json!({"ebene": text, "an": {"type": "boolean"}})),
        v("pruefen", &[], json!({})),
    ]})
}
fn auflagen_schema() -> Value {
    let (zahl, text, worte, _, orte) = texte();
    let v = |wert: &str, noetig: &[&str], felder: Value| variante("vorgang", wert, noetig, felder);
    let arten = Art::ALLE.map(|a| json!(a));
    let ansaetze: Value = Posten::ALLE.iter().map(|p| (p.kennung().to_owned(), zahl.clone())).collect::<serde_json::Map<_, _>>().into();
    json!({"anyOf": [
        v("auflage_setzen", &["name", "art"], json!({
            "name": text, "art": {"type": "string", "enum": arten}, "verlauf": orte, "geschlossen": {"type": "boolean"},
            "dokument": text, "dokument_stand": text, "wert": zahl, "mindest": zahl, "fundstelle": text, "stand": text, "profil": text,
            "bezug": {"type": "string", "enum": ["tiefster_punkt", "eckenmittel", "fest"]}, "bezugshoehe": zahl, "unsicher": text,
            "ansaetze": {"type": "object", "additionalProperties": false, "properties": ansaetze},
            "giebelform": {"type": "string", "enum": Giebelform::ALLE},
        })),
        v("auflage_entfernen", &["name"], json!({"name": text})),
        v("baugrundstueck", &["flurstuecke"], json!({"flurstuecke": worte})),
        v("ausnahme_vormerken", &["auflage", "hauslage", "gegenstand", "begruendung"], json!({"auflage": text, "hauslage": text, "untergeschoss": {"type": "boolean"}, "gegenstand": text, "begruendung": text})),
        v("pruefen", &["hauslage"], json!({"hauslage": text})),
    ]})
}

/// Flurstücke mit Rand, die gewählten und die Entwürfe zuerst.
fn flurliste(g: &Grundstueck, l: Lage, stand: &[Parzelle], bytes: usize) -> Value {
    let vorn = |p: &Parzelle| p.entwurf || g.auswahl.contains(&p.flurstueck.kennung) || g.baugrundstueck().contains(&p.flurstueck.kennung);
    let mut alle: Vec<&Parzelle> = stand.iter().collect();
    alle.sort_by_key(|p| !vorn(p));
    liste(
        alle.into_iter().map(|p| {
            let f = &p.flurstueck;
            let mut v = json!({"kennung": f.kennung, "m2": rund(f.flaeche()), "rand": f.aussen.iter().map(|&q| ort(l, q)).collect::<Vec<_>>()});
            if !f.innen.is_empty() {
                v["innenringe"] = json!(f.innen.iter().map(|r| r.iter().map(|&q| ort(l, q)).collect::<Vec<_>>()).collect::<Vec<_>>());
            }
            if p.entwurf {
                v["entwurf_aus"] = json!(p.herkunft);
            }
            v
        }),
        bytes,
    )
}
fn flurstuecke_auszug(p: &Plan) -> R<Value> {
    let (g, l) = grundstueck(p)?;
    let stand = g.parzellen()?;
    Ok(json!({
        "flurstuecke": flurliste(g, l, &stand, LISTE_BYTES),
        "gewaehlt": g.auswahl,
        "entwurfsschritte": liste(g.entwurf.iter().enumerate().map(|(i, e)| json!([i + 1, e.titel()])), 500),
        "ebenen": liste(g.ebenen.iter().map(|e| json!({"name": e.name, "art": e.art, "stand": e.stand, "objekte": e.objekte.len(), "sichtbar": e.sichtbar})), 700),
    }))
}
fn auflagen_auszug(p: &Plan) -> R<Value> {
    let (g, l) = grundstueck(p)?;
    let stand = g.parzellen()?;
    let eigene: Vec<Parzelle> = stand.into_iter().filter(|p| g.baugrundstueck().contains(&p.flurstueck.kennung)).collect();
    Ok(json!({
        "baugrundstueck": flurliste(g, l, &eigene, 1000),
        "hauslagen": liste(auflagen::haus::hauslagen(&p.doc, &p.book).iter().map(|h| json!(h.name)), 400),
        "auflagen": liste(g.auflagen.liste.iter().map(|a| {
            let mut v = json!({"name": a.name, "art": a.art, "wert": a.wert.as_ref().map(|w| w.wert)});
            if !a.unsicher.is_empty() {
                v["unsicher"] = json!(a.unsicher);
            }
            if !a.ansaetze.is_empty() {
                v["ansaetze"] = json!(a.ansaetze.iter().map(|(k, x)| (*k, x.wert())).collect::<BTreeMap<_, _>>());
            }
            v
        }), 1200),
        "ausnahmen": liste(g.auflagen.ausnahmen.iter().map(|x| json!([x.auflage, x.hauslage, if x.unten { "Untergeschosse" } else { "Haus" }, if x.belegt() { "belegt" } else { "unbelegt" }])), 500),
        "regelprofile": liste(p.book.regelwerk.auswahl_profile().iter().map(|r| json!(r.kennung)), 300),
    }))
}

const OHNE_AMT: &str = "Entwurf. Wirksam wird eine Grenzänderung erst mit Vermessung und Eintrag im Kataster.";

fn flurstuecke_vorschau(p: &Plan, text: &str) -> R<Vorschau> {
    let (g, _) = grundstueck(p)?;
    let s = match flurstuecke_lesen(p, text)? {
        Auftrag::Schritt(s) => s,
        Auftrag::Auskunft(_) => {
            let mut v = Vorschau { betroffen: vec!["Flurstücke und Umgebung".into()], auskunft: true, ..Default::default() };
            for m in g.pruefen(&p.gebaeude_umrisse(), p.book.coordinates.as_ref()).into_iter().take(30) {
                let stufe = match m.stufe {
                    Stufe::Fehler => "Fehler",
                    Stufe::Hinweis => "Hinweis",
                    Stufe::Ok => "In Ordnung",
                };
                v.aenderungen.push(zeile(stufe, None, Some(m.text)));
            }
            return Ok(v);
        }
    };
    let grenze = matches!(s, Schritt::Flurstuecke(_));
    let ansicht = matches!(s, Schritt::Umgebung(umgebung::Vorgang::Sichtbar { .. }));
    let (n, titel) = danach(g, s)?;
    let mut v = Vorschau { aenderungen: vec![zeile("Schritt", None, Some(titel))], ..Default::default() };
    if !grenze {
        v.betroffen.push("Umgebung".into());
        if !ansicht {
            v.unsicher.push("Lage und Höhen der Umgebung mit der Quelle vergleichen.".into());
        }
        return Ok(v);
    }
    let (alt, neu) = (g.parzellen()?, n.parzellen()?);
    let m2 = |q: Option<&Parzelle>| q.map(|q| format!("{} m²", de(q.flurstueck.flaeche(), 2)));
    let namen: BTreeSet<&str> = alt.iter().chain(&neu).map(|q| q.flurstueck.kennung.as_str()).collect();
    for k in namen {
        let (a, b) = (flurstuecke::finden(&alt, k), flurstuecke::finden(&neu, k));
        if a != b {
            v.betroffen.push(format!("Flurstück {k}"));
            v.aenderungen.push(zeile(format!("Fläche {k}"), m2(a), m2(b)));
        }
    }
    v.unsicher.push(OHNE_AMT.into());
    Ok(v)
}

/// Ergebnis je Hauslage in einer Zeile.
fn ergebnis(book: &Book, h: &auflagen::haus::Hauslage) -> String {
    match auflagen::pruefung::pruefen(book, h) {
        Ok(q) => {
            let (ab, offen) = q.zahlen();
            format!("{ab} Abweichungen, {offen} offen")
        }
        Err(e) => e,
    }
}
fn auflagen_vorschau(p: &Plan, text: &str) -> R<Vorschau> {
    let (g, _) = grundstueck(p)?;
    let s = match auflagen_lesen(p, text)? {
        Auftrag::Schritt(s) => s,
        Auftrag::Auskunft(name) => {
            let h = auflagen::haus::finden(&p.doc, &p.book, &name)?;
            let q = auflagen::pruefung::pruefen(&p.book, &h)?;
            let mut v = Vorschau { betroffen: vec![name], auskunft: true, unsicher: q.hinweise.clone(), ..Default::default() };
            for b in &q.befunde {
                v.aenderungen.push(zeile(b.titel(), Some(b.soll.clone()), Some(format!("{}. {}", b.ist, b.urteil.text()))));
                if !b.veraltet.is_empty() {
                    v.unsicher.push(format!("{} ist veraltet: {}.", b.titel(), b.veraltet.join(". "))); // EUR-08
                }
            }
            v.aenderungen.extend(q.ueberbau.iter().map(|t| zeile("Außerhalb des Baugrundstücks", None, Some(t.clone()))));
            let sperren = auflagen::freigabe::sperren(&p.book, &q);
            v.aenderungen.push(zeile("Freigabe", None, Some(if sperren.is_empty() { "möglich, nur durch eine Person".into() } else { format!("gesperrt, {} Gründe", sperren.len()) })));
            return Ok(v);
        }
    };
    let (n, titel) = danach(g, s.clone())?;
    let betroffen = match &s {
        Schritt::Auflagen(auflagen::Vorgang::Auflage(a)) => format!("Auflage {}", a.name),
        Schritt::Auflagen(auflagen::Vorgang::Entfernen { name }) => format!("Auflage {name}"),
        Schritt::Auflagen(auflagen::Vorgang::Ausnahme(a)) => format!("Auflage {}", a.auflage),
        _ => "Baugrundstück".into(),
    };
    let mut v = Vorschau { betroffen: vec![betroffen], aenderungen: vec![zeile("Schritt", None, Some(titel))], ..Default::default() };
    if let Schritt::Auflagen(auflagen::Vorgang::Auflage(a)) = &s {
        for (was, w) in a.angaben() {
            v.aenderungen.push(zeile("Vorgabe", None, Some(format!("{was} {} · {} · {}", de(w.wert, 4), w.herkunft(), w.profilname()))));
        }
    }
    let mut book = p.book.clone();
    book.site.grundstueck = Some(Box::new(n));
    for h in auflagen::haus::hauslagen(&p.doc, &p.book) {
        let (a, b) = (ergebnis(&p.book, &h), ergebnis(&book, &h));
        if a != b {
            v.aenderungen.push(zeile(h.name.clone(), Some(a), Some(b)));
        }
        if let Schritt::Auflagen(auflagen::Vorgang::Auflage(x)) = &s {
            if let Some(Urteil::Offen(t)) = auflagen::pruefung::pruefen(&book, &h).ok().and_then(|q| q.finden(&x.name).map(|b| b.urteil.clone())) {
                let t = format!("{} bleibt offen: {t}.", x.name);
                if !v.unsicher.contains(&t) {
                    v.unsicher.push(t);
                }
            }
        }
    }
    v.unsicher.push("Werte und Verlauf mit dem genannten Dokument vergleichen. PLAN kennt keine Rechtswerte.".into());
    Ok(v)
}
