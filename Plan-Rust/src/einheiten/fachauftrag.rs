//! Nutzungseinheiten im Verzeichnis der Fachaufträge. Der Fachteil ist der
//! [`Auftrag`] selbst, den auch das Fenster sendet.
use super::profil::{eingebaut, Posten, Profilart};
use super::rechnung::{Einheitwert, Ergebnis, Freiwert, Raumwert};
use super::{zahl, Auftrag, Flaechenart, Freiart, Nutzung, Wohnart, R};
use crate::agent::fachauftraege::{liste, rund, variante, zeile, Fachauftrag, Ruecknahme, Vorschau};
use crate::app::Plan;
use crate::detail::Book;
use serde_json::{json, Value};

pub(crate) static FACHAUFTRAG: Fachauftrag = Fachauftrag {
    name: "nutzungseinheiten",
    titel: "Nutzungseinheiten und Flächen",
    beschreibung: "Räume zu Wohnungen und anderen Nutzungseinheiten zusammenfassen, auch über mehrere Geschosse, mit Nummer, Name, Nutzung und Lage. Balkone und Terrassen zuordnen, Räume einstufen und die Rechenregel für die Wohnfläche wählen.",
    anleitung: "Fachauftrag Nutzungseinheiten. „anlegen“ erzeugt eine Einheit und ordnet gleich Räume zu, „zuordnen“ und „loesen“ ändern die Räume, „aendern“ setzt nur die genannten Angaben, „entfernen“ löst die Einheit auf. „einheit“ ist die Zahl „id“ aus „daten“. Ein Raum steht als „geschoss“, von unten ab 0, und „raum“ mit „nummer“ aus „daten“ oder „punkt“ mit x und y in Metern, y zeigt nach unten. Jeder Raum gehört höchstens zu einer Einheit. Die Nummer hat höchstens 16 Zeichen, der Name 40, die Lage 60. „einstufen“ setzt Flächenart und Wohnart, was fehlt, folgt wieder dem Raumnamen. „freiflaeche“ ordnet eine Platte oder einen Rücksprung aus „freiflaechen“ zu. Einen eigenen „anteil“ von 0 bis 1 nur nennen, wenn er im Auftrag steht. „profil_waehlen“ nimmt einen Schlüssel aus „profile“. „anzeigen“ schaltet den farbigen Plan am Bildschirm, „drucken“ auf Planblatt und PDF. Flächen rechnet das Programm. Nenne keine eigenen Flächen, Anteile oder Rechtsaussagen. Offene Regeln bleiben offen.",
    schema,
    auszug,
    vorschau,
    ausfuehren,
    stand: None,
    ruecknahme: Ruecknahme::Verlauf,
};

fn worte<T: Copy + serde::Serialize>(alle: &[T]) -> Value {
    json!({"type": "string", "enum": alle})
}

fn schema() -> Value {
    let (zahl, text, ganz) = (json!({"type": "number"}), json!({"type": "string"}), json!({"type": "integer"}));
    let objekt = |noetig: &[&str], felder: Value| {
        json!({"type": "object", "additionalProperties": false, "required": noetig, "properties": felder})
    };
    let punkt = objekt(&["x", "y"], json!({"x": zahl, "y": zahl}));
    // Das Schema hat eine feste Größengrenze. Der innere Raumschlüssel steht
    // nicht in den Daten für den Agenten und fehlt deshalb auch hier.
    let raum = json!({"anyOf": [
        objekt(&["nummer"], json!({"nummer": text})),
        objekt(&["punkt"], json!({"punkt": punkt})),
    ]});
    let raeume = json!({"type": "array", "items": objekt(&["geschoss", "raum"], json!({"geschoss": ganz, "raum": raum}))});
    let nutzung = worte(Nutzung::ALLE);
    let v = |name: &str, noetig: &[&str], felder: Value| variante("auftrag", name, noetig, felder);
    json!({"anyOf": [
        v("anlegen", &["nutzung"], json!({"nummer": text, "name": text, "nutzung": nutzung, "lage": text, "raeume": raeume})),
        v("aendern", &["einheit"], json!({"einheit": ganz, "nummer": text, "name": text, "nutzung": nutzung, "lage": text})),
        v("entfernen", &["einheit"], json!({"einheit": ganz})),
        v("zuordnen", &["einheit", "raeume"], json!({"einheit": ganz, "raeume": raeume})),
        v("loesen", &["raeume"], json!({"raeume": raeume})),
        v("einstufen", &["raeume"], json!({"raeume": raeume, "flaechenart": worte(Flaechenart::ALLE), "wohnart": worte(Wohnart::ALLE)})),
        v("freiflaeche", &["einheit", "flaeche", "art"], json!({"einheit": ganz, "flaeche": text, "art": worte(Freiart::ALLE), "anteil": zahl})),
        v("freiflaeche_loesen", &["flaeche"], json!({"flaeche": text})),
        objekt(&["auftrag", "profil"], json!({"auftrag": worte(&["profil_waehlen", "profil_entfernen"]), "profil": text})),
        v("profil_anlegen", &["vorlage", "schluessel", "name", "quelle", "stand"],
            json!({"vorlage": text, "schluessel": text, "name": text, "quelle": text, "stand": text})),
        v("profil_regel", &["profil", "posten"], json!({"profil": text, "posten": worte(Posten::ALLE), "wert": zahl, "fundstelle": text})),
        objekt(&["auftrag", "sichtbar"], json!({"auftrag": worte(&["anzeigen", "drucken"]), "sichtbar": {"type": "boolean"}})),
    ]})
}

fn auszug(p: &Plan) -> R<Value> {
    let b = &p.book;
    let s = p.einheiten_stand();
    if s.raeume.is_empty() && b.einheiten.liste.is_empty() {
        return Err("Im Projekt gibt es noch keinen geschlossenen Raum.".into());
    }
    let ebenen = s.geschosse.iter().map(|g| json!({"nr": g.ebene, "name": g.name}));
    let raum = |r: &Raumwert| {
        let info = &r.label;
        json!({"geschoss": r.ebene, "raum": info, "nummer": r.nummer, "einheit": r.einheit, "flaeche": rund(r.flaeche),
            "flaechenart": r.art, "wohnart": r.wohnart, "mitte": [rund(r.mitte.x), rund(r.mitte.y)]})
    };
    let einheit = |e: &Einheitwert| {
        json!({"id": e.id, "titel": e.titel, "nutzung": e.nutzung, "lage": e.lage, "raeume": e.raeume,
            "nettoraumflaeche": rund(e.nrf), "ergebnis": e.ergebnis.map(rund), "ohne_regel": rund(e.wohn.offen)})
    };
    let frei = |f: &Freiwert| {
        json!({"flaeche": f.key, "name": f.label, "geschoss": f.ebene, "m2": rund(f.flaeche), "einheit": f.einheit, "art": f.art})
    };
    let mut raeume: Vec<&Raumwert> = s.raeume.iter().collect();
    raeume.sort_by_key(|r| (r.ebene != b.index(), r.ebene));
    let profile = eingebaut().iter().chain(b.einheiten.profile.values());
    let profile = profile.map(|p| json!({"schluessel": p.schluessel, "name": p.name, "art": p.art, "stand": p.stand}));
    Ok(json!({
        "ebenen": liste(ebenen, 300),
        "einheiten": liste(s.einheiten.iter().map(einheit), 900),
        "raeume": liste(raeume.into_iter().map(raum), 1300),
        "freiflaechen": liste(s.freie.iter().map(frei), 400),
        "profile": liste(profile, 500),
        "wohnprofil": b.einheiten.profil(Profilart::Wohnflaeche).schluessel,
    }))
}

fn m2(v: f64) -> String {
    format!("{} m²", zahl(v, 2))
}

/// Unterschiede zweier Stände als Zeilen der Vorschau.
fn vergleich(alt: &Book, neu: &Book, a: &Ergebnis, n: &Ergebnis) -> Vorschau {
    let mut v = Vorschau::default();
    let werte = |e: Option<&Einheitwert>, b: &Book, mass: &str| -> Vec<(String, String)> {
        let Some(e) = e else { return Vec::new() };
        let raeume: Vec<&str> = b.einheiten.liste.get(&e.id).into_iter().flat_map(|x| x.raeume.values()).map(String::as_str).collect();
        let mut out = vec![
            ("Bezeichnung".to_owned(), e.titel.clone()),
            ("Nutzung".to_owned(), e.nutzung.titel().to_owned()),
            ("Lage".to_owned(), e.lage.clone()),
            ("Räume".to_owned(), raeume.join(", ")),
            ("Netto-Raumfläche".to_owned(), m2(e.nrf)),
            ("Freiflächen".to_owned(), m2(e.frei)),
        ];
        if let Some(w) = e.ergebnis {
            out.push((mass.to_owned(), m2(w)));
            out.push(("Ohne Regel".to_owned(), m2(e.wohn.offen)));
        }
        out
    };
    let mut ids: Vec<u32> = alt.einheiten.liste.keys().chain(neu.einheiten.liste.keys()).copied().collect();
    ids.sort_unstable();
    ids.dedup();
    for id in ids {
        let (war, ist) = (a.einheit(id), n.einheit(id));
        let titel = ist.or(war).map_or_else(String::new, |e| e.titel.clone());
        let (vor, nach) = (werte(war, alt, &a.mass), werte(ist, neu, &n.mass));
        let mut felder: Vec<&String> = vor.iter().chain(&nach).map(|(f, _)| f).collect();
        let mut gesehen = std::collections::BTreeSet::new();
        felder.retain(|f| gesehen.insert(f.as_str()));
        let finde = |w: &[(String, String)], f: &str| {
            w.iter().find(|(k, _)| k == f).map(|(_, t)| t.clone()).filter(|t| !t.is_empty())
        };
        let anfang = v.aenderungen.len();
        for f in felder {
            let (x, y) = (finde(&vor, f), finde(&nach, f));
            if x != y {
                v.aenderungen.push(zeile(format!("{titel} · {f}"), x, y));
            }
        }
        if v.aenderungen.len() > anfang {
            v.betroffen.push(titel);
        }
    }
    for r in &n.raeume {
        let war = a.raeume.iter().find(|x| x.key == r.key);
        for (feld, x, y) in [
            ("Flächenart", war.map(|w| w.art.titel()), r.art.titel()),
            ("Wohnart", war.map(|w| w.wohnart.titel()), r.wohnart.titel()),
        ] {
            if x.is_some_and(|x| x != y) {
                v.aenderungen.push(zeile(format!("Raum {} · {feld}", r.label), x.map(str::to_owned), Some(y.to_owned())));
                v.betroffen.push(format!("Raum {}", r.label));
            }
        }
    }
    v
}

fn vorschau(p: &Plan, text: &str) -> R<Vorschau> {
    let auftrag = Auftrag::aus_json(text)?;
    let (neu, meldung) = auftrag.anwenden(&p.doc, &p.book)?;
    let (a, n) = (p.einheiten_stand(), super::rechnen(&p.doc, &neu));
    let mut v = vergleich(&p.book, &neu, &a, &n);
    if let Auftrag::ProfilRegel { profil, posten, .. } = &auftrag {
        let wert = |b: &Book| b.einheiten.finde_profil(profil).map(|p| p.regel(*posten).anzeige(*posten));
        v.aenderungen.push(zeile(posten.titel(), wert(&p.book), wert(&neu)));
    }
    if v.aenderungen.is_empty() {
        v.aenderungen.push(zeile("Nutzungseinheiten", None, Some(meldung)));
    }
    if v.betroffen.is_empty() {
        v.betroffen.push("Nutzungseinheiten".into());
    }
    v.betroffen.dedup();
    for e in n.einheiten.iter().filter(|e| e.wohn.offen > 0.005) {
        let gruende = e.wohn.gruende.iter().cloned().collect::<Vec<_>>().join(", ");
        v.unsicher.push(format!("{}: {} ohne belegte Regel ({gruende}).", e.titel, m2(e.wohn.offen)));
    }
    if let Some(b) = n.einheiten.iter().filter_map(|e| e.wohn.beleg).max().filter(|b| b.zu_pruefen()) {
        v.unsicher.push(format!("{}: {}.", n.mass, b.titel()));
    }
    Ok(v)
}

fn ausfuehren(p: &mut Plan, text: &str) -> R<String> {
    Auftrag::aus_json(text)?.ausfuehren(p)
}
