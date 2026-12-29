//! EUR-08 · Grundlagen für Gemeinde und Grundstück im Verzeichnis der
//! Fachaufträge. Der Agent trägt Quellen ein und verbindet die Grenzen. Er
//! entscheidet keine Ausnahme und bestätigt keine Werte einer neuen Ausgabe.
use super::*;
use crate::grundstueck::auflagen::grundlagen::{grenzen_binden, kurzfassung, uebersicht, Zustand};
use crate::regelwerk::grundlage::{Geltung, Grundlage, Grundlagenart};
use crate::regelwerk::Regelwerk;

pub(crate) static GRUNDLAGEN: Fachauftrag = Fachauftrag {
    name: "grundlagen",
    titel: "Was auf dem Grundstück gilt",
    beschreibung: "Bauordnung, Bebauungsplan, Grenzen, Auflagen und Bescheide mit Fundstelle, Ausgabe und Gültigkeit eintragen.",
    anleitung: "Fachauftrag Grundlagen. Trage nur ein, was im Auftrag steht. Du kennst keine Bauvorschriften und ergänzt keine Fundstelle, keine Ausgabe und kein Datum. Fehlt etwas, lass das Feld weg, die Prüfung bleibt dann offen.\n„grundlage_eintragen“ legt eine Grundlage an und wählt sie. Für eine neue Ausgabe nennst du die „kennung“ aus „daten“ und wiederholst alle übrigen Angaben. „geltung“ ist land, region, gemeinde oder flurstueck, bei flurstueck gehört „flurstueck“ dazu. Bescheid und Auflage gelten meist für ein Flurstück. Datum als JJJJ-MM-TT.\nNach einer neuen Ausgabe sind Werte der früheren veraltet. Sie vergleicht eine Person. „grenzen_verknuepfen“ verbindet eine Grundlage der Art grenzen mit dem eingelesenen Kataster. Über Ausnahmen entscheidet die Behörde, das Ergebnis trägt eine Person ein.\n„pruefen“ gibt nur Auskunft. Genau ein Vorgang je Antwort.",
    schema,
    auszug,
    vorschau,
    ausfuehren: |p, t| match lesen(p, t)? {
        Auftrag::Eintragen(g) => p.grundlage_eintragen(&g),
        Auftrag::Schritt(s) => super::ausfuehren(p, super::Auftrag::Schritt(s)),
        Auftrag::Auskunft => super::ausfuehren(p, super::Auftrag::Auskunft(String::new())),
    },
    stand: None,
    ruecknahme: Ruecknahme::Verlauf,
};

#[derive(Deserialize)]
#[serde(rename_all = "snake_case", tag = "vorgang", deny_unknown_fields)]
enum Eingabe {
    GrundlageEintragen(Box<Grundlage>),
    GrenzenVerknuepfen { kennung: String },
    Pruefen {},
}
enum Auftrag {
    Eintragen(Box<Grundlage>),
    Schritt(Schritt),
    Auskunft,
}

fn lesen(p: &Plan, text: &str) -> R<Auftrag> {
    let a: Eingabe = serde_json::from_str(text).map_err(|e| format!("Auftrag zu Grundlagen unlesbar: {e}"))?;
    Ok(match a {
        Eingabe::GrundlageEintragen(g) => {
            if g.verantwortlich != Default::default() {
                return Err("Verantwortlich ist eine Person. Das trägt sie selbst ein.".into());
            }
            p.grundlage_pruefen(&g)?;
            Auftrag::Eintragen(g)
        }
        Eingabe::GrenzenVerknuepfen { kennung } => {
            grundstueck(p)?;
            let b = grenzen_binden(&p.book.regelwerk, &kennung)?;
            Auftrag::Schritt(Schritt::Auflagen(auflagen::Vorgang::Grenzen(Some(b))))
        }
        Eingabe::Pruefen {} => Auftrag::Auskunft,
    })
}

fn schema() -> Value {
    let text = json!({"type": "string"});
    let v = |wert: &str, noetig: &[&str], felder: Value| variante("vorgang", wert, noetig, felder);
    json!({"anyOf": [
        v("grundlage_eintragen", &["art", "titel", "ausgabe", "geltung"], json!({
            "art": {"type": "string", "enum": Grundlagenart::ALLE}, "kennung": text, "titel": text, "stelle": text, "fundstelle": text,
            "ausgabe": text, "gueltig_ab": text, "gueltig_bis": text, "geltung": {"type": "string", "enum": Geltung::ALLE}, "flurstueck": text,
        })),
        v("grenzen_verknuepfen", &["kennung"], json!({"kennung": text})),
        v("pruefen", &[], json!({})),
    ]})
}

fn auszug(p: &Plan) -> R<Value> {
    let r = &p.book.regelwerk;
    let (g, _) = grundstueck(p)?;
    let ort = &r.bezug.gebiet;
    Ok(json!({
        "ort": {"land": ort.land, "region": ort.region, "gemeinde": ort.gemeinde, "stichtag": r.bezug.stichtag},
        "baugrundstueck": g.baugrundstueck(),
        "grundlagen": liste(r.auswahl_profile().iter().filter_map(|q| {
            let g = Grundlage::aus(q);
            Some(json!({"art": q.art?, "kennung": g.kennung, "titel": g.titel, "stelle": g.stelle, "fundstelle": g.fundstelle,
                "ausgabe": g.ausgabe, "gueltig_ab": g.gueltig_ab, "gueltig_bis": g.gueltig_bis, "geltung": g.geltung, "flurstueck": g.flurstueck}))
        }), LISTE_BYTES),
    }))
}

/// Auflagen mit einem Verweis auf eine frühere Ausgabe.
fn veraltet(r: &Regelwerk, g: &Grundstueck) -> String {
    g.auflagen.liste.iter().filter(|a| a.veraltet(r)).map(|a| a.name.as_str()).collect::<Vec<_>>().join(", ")
}

fn vorschau(p: &Plan, text: &str) -> R<Vorschau> {
    let r = &p.book.regelwerk;
    match lesen(p, text)? {
        Auftrag::Auskunft => {
            let (g, _) = grundstueck(p)?;
            let z = uebersicht(r, g);
            let mut v = Vorschau { betroffen: vec!["Grundlagen des Grundstücks".into()], auskunft: true, ..Default::default() };
            v.aenderungen.push(zeile("Zusammen", None, Some(kurzfassung(&z))));
            for x in &z {
                let mut t = vec![x.zustand.titel().to_owned()];
                t.extend(x.herkunft.iter().cloned());
                t.extend(x.offen.iter().cloned());
                v.aenderungen.push(zeile(x.titel.clone(), None, Some(t.join(". "))));
                if x.zustand == Zustand::Veraltet {
                    v.unsicher.push(format!("{}: Werte mit der gewählten Ausgabe vergleichen.", x.titel));
                }
            }
            Ok(v)
        }
        Auftrag::Schritt(s) => {
            let (g, _) = grundstueck(p)?;
            let (_, titel) = danach(g, s)?;
            Ok(Vorschau {
                betroffen: vec!["Grundstücksgrenzen".into()],
                aenderungen: vec![zeile("Schritt", None, Some(titel))],
                unsicher: vec!["Prüfen, ob der Auszug zur eingelesenen Datei gehört.".into()],
                ..Default::default()
            })
        }
        Auftrag::Eintragen(e) => {
            let mut neu = r.clone();
            for v in e.vorgaenge(r)? {
                neu = v.anwenden(&neu)?.0;
            }
            let q = e.profil(r)?;
            let alt = r.auswahl.get(&q.kennung).cloned();
            let offen = |t: &str| if t.trim().is_empty() { "offen".to_owned() } else { t.trim().to_owned() };
            let mut v = Vorschau { betroffen: vec![format!("{} {}", e.art.titel(), q.titel)], ..Default::default() };
            v.aenderungen.push(zeile("Ausgabe", alt, Some(q.fassung.clone())));
            for (was, t) in [("Herausgeber", &q.quelle.stelle), ("Fundstelle", &q.quelle.fundstelle), ("Gültig ab", &q.gueltig_ab), ("Gültig bis", &q.gueltig_bis)] {
                v.aenderungen.push(zeile(was, None, Some(offen(t))));
            }
            v.aenderungen.push(zeile("Gilt in", None, Some(q.gebiet.text())));
            let mut namen = vec![];
            if let Ok((g, _)) = grundstueck(p) {
                namen = g.baugrundstueck().to_vec();
                let (a, b) = (veraltet(r, g), veraltet(&neu, g));
                if a != b {
                    v.aenderungen.push(zeile("Veraltet", (!a.is_empty()).then_some(a), Some(if b.is_empty() { "nichts".into() } else { b })));
                    v.unsicher.push("Eine Person vergleicht die Werte mit der neuen Ausgabe.".into());
                }
            }
            v.unsicher.extend(q.luecken(&neu.bezug, &namen).into_iter().map(|t| format!("{t}.")));
            v.unsicher.push("Angaben mit dem Original vergleichen. PLAN kennt keine Bauvorschriften.".into());
            Ok(v)
        }
    }
}
