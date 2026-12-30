//! Hüllflächen und Wärmebrücken im Verzeichnis der Fachaufträge. Der Fachteil
//! ist der [`Auftrag`] selbst, den auch das Fenster sendet.
use super::bilanz::Kennwert;
use super::stand::{auswerten, Huellstand};
use super::{Auftrag, Bezug, Waermebruecken, R};
use crate::agent::fachauftraege::{liste, rund, variante, zeile, Fachauftrag, Ruecknahme, Vorschau};
use crate::app::Plan;
use crate::zonen::stand::Stufe;
use crate::zonen::zahl;
use serde_json::{json, Value};

pub(crate) static FACHAUFTRAG: Fachauftrag = Fachauftrag {
    name: "waermebruecken",
    titel: "Hüllflächen und Wärmebrücken",
    beschreibung: "Hüllflächen der beheizten Räume und Anschlusslängen aus dem Modell lesen. Belegte Kennwerte ψ je Anschlusstyp oder einen eigenen pauschalen Zuschlag eintragen.",
    anleitung: "Fachauftrag Hüllflächen und Wärmebrücken. Flächen, Längen und Leitwerte rechnet das Programm. „kennwert“ setzt ψ in W/(m·K) für einen Anschlusstyp. „typ“ ist die Kennung aus „anschluesse“. „bezug“ nennt die Flächenmaße, für die der Wert gilt: „plan“ für Wände im Achsmaß mit lichter Höhe und lichte Decken, „innenmass“ oder „aussenmass“ wie in der Quelle. Rechne einen Wert nicht selbst um. „pauschale“ setzt einen eigenen Zuschlag in W/(m²K), „pauschale_zuruecksetzen“ gilt wieder die Startannahme. Jeder Wert braucht eine „quelle“ mit „titel“ und „stand“ aus dem Auftrag. Fehlen Wert, Bezug oder Quelle, frage nach und erfinde nichts. Kennwerte berechnen und Feuchte nachweisen gehört in KIONOV.buildingphysics.",
    schema,
    auszug,
    vorschau,
    ausfuehren,
    stand: None,
    ruecknahme: Ruecknahme::Verlauf,
};

fn schema() -> Value {
    let (zahl, text) = (json!({"type": "number"}), json!({"type": "string"}));
    let quelle = json!({"type": "object", "additionalProperties": false, "required": ["titel", "stand"],
        "properties": {"titel": text, "stand": text}});
    let bezug = json!({"type": "string", "enum": Bezug::ALLE});
    let v = |name: &str, noetig: &[&str], felder: Value| variante("auftrag", name, noetig, felder);
    json!({"anyOf": [
        v("kennwert", &["typ", "wert", "bezug", "quelle"],
            json!({"typ": text, "wert": zahl, "bezug": bezug, "quelle": quelle})),
        v("kennwert_entfernen", &["typ"], json!({"typ": text})),
        v("pauschale", &["wert", "quelle"], json!({"wert": zahl, "quelle": quelle})),
        v("pauschale_zuruecksetzen", &[], json!({})),
    ]})
}

fn auszug(p: &Plan) -> R<Value> {
    let s = auswerten(&p.doc, &p.book)?;
    if s.raeume.is_empty() && p.book.waermebruecken.is_empty() {
        return Err("Im Projekt gibt es noch keinen geschlossenen Raum.".into());
    }
    let w = &p.book.waermebruecken;
    let bereiche: Vec<Value> = (s.bereiche.iter())
        .map(|b| {
            json!({"an": b.art.titel(), "flaeche": rund(b.flaeche), "leitwert": rund(b.leitwert),
                "ohne_u_wert": rund(b.ohne_u)})
        })
        .collect();
    let anschluesse = s.typen.iter().map(|t| {
        json!({"typ": t.kennung, "name": t.titel(), "laenge": rund(t.laenge),
            "psi": Kennwert::von(t, w).psi()})
    });
    Ok(json!({
        "huelle": rund(s.huelle),
        "bereiche": bereiche,
        "zuschlag": {"wert": s.ansatz.zuschlag.wert, "annahme": s.ansatz.zuschlag.annahme, "gilt": !s.ansatz.einzeln},
        "waermebruecken": rund(s.waermebruecken()),
        "anschluesse": liste(anschluesse, 2200),
        "ungenutzt": liste(s.ungenutzt.iter().map(|(k, p)| json!({"typ": k, "name": p.titel})), 400),
        "offen": liste(s.befunde.iter().filter(|b| b.stufe == Stufe::Offen).map(|b| json!(b.text)), 600),
    }))
}

/// Kennwert eines Typs in Worten.
fn kennwert(w: &Waermebruecken, typ: &str) -> Option<String> {
    w.kennwerte.get(typ).map(|k| format!("{} W/(m·K), {}", zahl(k.wert, 3), k.stand()))
}
fn zuschlag(s: &Huellstand) -> String {
    let z = &s.ansatz.zuschlag;
    format!("{} W/(m²K), {}", zahl(z.wert, 3), z.quelle)
}
fn wirkung(s: &Huellstand) -> String {
    let art = if s.ansatz.einzeln { "aus Kennwerten" } else { "pauschal" };
    format!("{} W/K {art}", zahl(s.waermebruecken(), 2))
}

fn vorschau(p: &Plan, text: &str) -> R<Vorschau> {
    let auftrag = Auftrag::aus_json(text)?;
    let (neu, _) = auftrag.anwenden(&p.doc, &p.book)?;
    let (alt, ist) = (auswerten(&p.doc, &p.book)?, auswerten(&p.doc, &neu)?);
    let mut v = Vorschau::default();
    match &auftrag {
        Auftrag::Kennwert { typ, .. } | Auftrag::KennwertEntfernen { typ } => {
            let titel = [&neu, &p.book].iter().find_map(|b| b.waermebruecken.kennwerte.get(typ)).map_or("", |k| &k.titel);
            let titel = titel.to_owned();
            let laenge = ist.typen.iter().find(|t| t.kennung == *typ);
            v.aenderungen.push(zeile(
                format!("{titel} · Kennwert ψ"),
                kennwert(&p.book.waermebruecken, typ),
                kennwert(&neu.waermebruecken, typ),
            ));
            v.betroffen.push(match laenge {
                Some(t) => format!("{titel}, {} m", zahl(t.laenge, 2)),
                None => titel,
            });
        }
        Auftrag::Pauschale { .. } | Auftrag::PauschaleZuruecksetzen => {
            v.aenderungen.push(zeile("Pauschaler Zuschlag", Some(zuschlag(&alt)), Some(zuschlag(&ist))));
            v.betroffen.push("Ganze Gebäudehülle".into());
        }
    }
    let (a, b) = (wirkung(&alt), wirkung(&ist));
    if a != b {
        v.aenderungen.push(zeile("Leitwert der Wärmebrücken", Some(a), Some(b)));
    }
    if ist.ansatz.offen > 0 {
        let n = crate::text::anzahl(ist.ansatz.offen, "Anschlusstyp", "Anschlusstypen");
        v.unsicher.push(format!("{n} ohne nutzbaren Kennwert. Für die ganze Hülle gilt weiter der pauschale Ansatz."));
    }
    // Nur was der Auftrag neu offen lässt.
    let bekannt = |t: &str| alt.befunde.iter().any(|x| x.text == t);
    let neue = ist.befunde.iter().filter(|b| b.stufe == Stufe::Offen && !bekannt(&b.text));
    v.unsicher.extend(neue.take(6).map(|b| b.text.clone()));
    Ok(v)
}

fn ausfuehren(p: &mut Plan, text: &str) -> R<String> {
    Auftrag::aus_json(text)?.ausfuehren(p)
}
