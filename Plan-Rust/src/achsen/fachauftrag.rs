//! KI-10 · Achsraster im Verzeichnis der Fachaufträge. Der Fachteil ist der
//! [`Auftrag`] selbst. Die Vorschau rechnet ihn vollständig durch, samt aller
//! Bauteile, die mitrücken.
use super::bindung::orte;
use super::folgen::ziele;
use super::*;
use crate::agent::fachauftraege::{liste, rund, variante, zeile, Fachauftrag, Ruecknahme, Vorschau};
use crate::app::Plan;
use crate::detail::Book;
use crate::trinkwasser::block::auftrag::{vergleiche, Eintrag};
use serde_json::{json, Value};

/// Betroffene Bauteile, die einzeln in der Vorschau stehen.
const EINZELN: usize = 12;

pub(crate) static FACHAUFTRAG: Fachauftrag = Fachauftrag {
    name: "achsraster",
    titel: "Achsraster",
    beschreibung: "Gebäudeachsen anlegen, einfügen, umbenennen oder verschieben und Wände, Stützen, Träger und Fundamente an Achsen binden. Die Vorschau nennt neue Feldweiten und alle Bauteile, die in allen Geschossen mitrücken.",
    anleitung: "Fachauftrag Achsraster. Alle Maße in Metern, Winkel in Grad im Uhrzeigersinn. Koordinaten wie im Plan: x nach rechts, y nach unten. Die Schar „zahlen“ sind die Achsen 1, 2, 3 von links nach rechts, „buchstaben“ die Achsen A, B, C von oben nach unten. „lage“ ist der Abstand vom Ursprung des Rasters.\n„anlegen“ nimmt die Feldweiten der Reihe nach, fünf Achsen haben vier Felder. Ein weiteres Raster ist ein Teilraster. „uebernehmen“ legt ein Raster mit vorgegebenen Bezeichnungen und Lagen an, etwa nach einem fremden Plan. „achse“ fügt eine Achse ein, zwischen zwei Achsen wird sie zur Zwischenachse, etwa 2.1. „verschieben“ bewegt eine Achse um „um“ Meter, positiv zu höheren Achsen hin. Gebundene Bauteile rücken in allen Geschossen mit, freie bleiben stehen. Mit „folgende“ rücken auch alle höheren Achsen um dasselbe Maß. Das ist richtig, wenn ein Feld breiter werden soll und die übrigen Felder gleich bleiben. Ist das unklar, frage nach. „binden“ nimmt Bauteilkennungen aus „daten“ und den größten Abstand „bis“, höchstens 1. Ohne „bauteile“ bindet es alles, was genau auf Achsen liegt. „loesen“ macht Bauteile frei. Achsen immer mit ihrer Bezeichnung nennen. Genau ein Auftrag je Antwort. Fehlende Feldweiten erfragen, nicht schätzen. Keine Aussage zu Spannweiten oder Tragfähigkeit.",
    schema,
    auszug,
    vorschau,
    ausfuehren,
    stand: None,
    ruecknahme: Ruecknahme::Verlauf,
};

fn schema() -> Value {
    let art = |t: &str| json!({ "type": t });
    let (z, nr, text, ja) = (art("number"), art("integer"), art("string"), art("boolean"));
    let punkt = json!({"type": "object", "additionalProperties": false, "required": ["x", "y"],
        "properties": {"x": z, "y": z}});
    let schar = json!({"type": "string", "enum": ["zahlen", "buchstaben"]});
    let zahlen = json!({"type": "array", "items": z});
    let namen = json!({"type": "array", "items": text});
    let achsen = json!({"type": "array", "items": {"type": "object", "additionalProperties": false, "required": ["name", "lage"],
        "properties": {"name": text, "lage": z, "zwischen": ja}}});
    let v = |wert: &str, noetig: &[&str], felder: Value| variante("auftrag", wert, noetig, felder);
    json!({"anyOf": [
        v("anlegen", &["ursprung", "felder_zahlen", "felder_buchstaben"], json!({"ursprung": punkt, "drehung": z,
            "felder_zahlen": zahlen, "felder_buchstaben": zahlen, "binden": ja})),
        v("uebernehmen", &["name", "ursprung", "zahlen", "buchstaben"], json!({"name": text, "ursprung": punkt, "drehung": z,
            "zahlen": achsen, "buchstaben": achsen, "ueberstand": z, "binden": ja})),
        v("achse", &["raster", "schar", "lage"], json!({"raster": nr, "schar": schar, "lage": z, "zwischen": ja, "name": text})),
        v("verschieben", &["achse", "um"], json!({"achse": text, "um": z, "folgende": ja})),
        v("umbenennen", &["achse", "name"], json!({"achse": text, "name": text})),
        v("nummerieren", &["raster", "schar", "ab"], json!({"raster": nr, "schar": schar, "ab": text})),
        v("achse_entfernen", &["achse"], json!({"achse": text})),
        v("raster", &["raster"], json!({"raster": nr, "name": text, "ursprung": punkt, "drehung": z, "ueberstand": z})),
        v("raster_entfernen", &["raster"], json!({"raster": nr})),
        v("binden", &[], json!({"bauteile": namen, "bis": z})),
        v("loesen", &["bauteile"], json!({"bauteile": namen})),
        v("automatik", &["an"], json!({"an": ja})),
    ]})
}

/// Raster mit Lagen und die Bauteile mit ihrer Bindung.
fn auszug(p: &Plan) -> R<Value> {
    let a = &p.book.achsen;
    let schar = |r: &Raster, s: Schar| -> Value { r.schar(s).iter().map(|x| json!([x.name, rund(x.lage)])).collect() };
    let raster = a.raster.iter().map(|r| {
        json!({"nr": r.id, "name": r.name, "ursprung": [rund(r.ursprung.x), rund(r.ursprung.y)], "drehung": rund(r.drehung),
            "zahlen": schar(r, Schar::Zahlen), "buchstaben": schar(r, Schar::Buchstaben)})
    });
    let aktiv = p.book.index();
    let mut teile: Vec<_> = orte(&p.doc, &p.book).into_iter().collect();
    // Das sichtbare Geschoss zuerst, falls die Liste gekürzt wird.
    teile.sort_by_key(|(_, o)| (o.ebene != aktiv, o.ebene));
    let teile = teile.iter().map(|(g, o)| {
        let ort: Vec<_> = o.punkte.iter().map(|p| json!([rund(p.x), rund(p.y)])).collect();
        let achsen = a.bindungen.get(g).map(|b| b.text(a));
        json!({"bauteil": g.kennung(), "geschoss": o.ebene, "ort": ort, "achsen": achsen})
    });
    Ok(json!({
        "raster": liste(raster, 1800),
        "bauteile": liste(teile, 1900),
        "neue_bauteile_binden": a.automatisch,
    }))
}

/// Alles, was am Raster ablesbar ist.
fn eintraege(b: &Book) -> Vec<Eintrag> {
    let a = &b.achsen;
    let mut out: Vec<Eintrag> = Vec::new();
    for r in &a.raster {
        let k = r.id;
        out.push((
            format!("raster/{k}"),
            r.name.clone(),
            format!("Ursprung {} | {} m · Drehung {}°", zahl(r.ursprung.x, 2), zahl(r.ursprung.y, 2), zahl(r.drehung, 1)),
        ));
        for s in Schar::BEIDE {
            let (lo, hi) = r.spanne(s);
            let felder: Vec<_> = r.felder(s, false).iter().map(|(_, _, w)| zahl(*w, 2)).collect();
            let felder = if felder.is_empty() { "–".to_owned() } else { felder.join(" · ") };
            let namen: Vec<_> = r.schar(s).iter().map(|x| x.name.as_str()).collect();
            let titel = |t: &str| format!("{} · {} · {t}", r.name, s.titel());
            out.push((format!("namen/{k}/{s:?}"), titel("Bezeichnungen"), namen.join(" · ")));
            out.push((
                format!("felder/{k}/{s:?}"),
                titel("Feldweiten"),
                format!("{felder} m, zusammen {} m", zahl(hi - lo, 2)),
            ));
        }
    }
    out.push(("bindungen".into(), "Gebundene Bauteile".into(), a.bindungen.len().to_string()));
    let an = if a.automatisch { "ja" } else { "nein" };
    out.push(("automatik".into(), "Neue Bauteile auf Achsen binden".into(), an.into()));
    out
}

fn vorschau(p: &Plan, text: &str) -> R<Vorschau> {
    let auftrag = Auftrag::aus_json(text)?;
    let neu = auftrag.anwenden(&p.doc, &p.book)?;
    let mut v = Vorschau::default();
    vergleiche(&mut v, &eintraege(&p.book), &eintraege(&neu.book));
    if let Auftrag::Binden { bauteile, .. } | Auftrag::Loesen { bauteile } = &auftrag {
        for g in bauteile.iter().take(EINZELN) {
            let t = |b: &Book| b.achsen.bindungen.get(g).map(|x| x.text(&b.achsen));
            v.aenderungen.push(zeile(g.titel(&p.book), t(&p.book), t(&neu.book)));
        }
    }
    let bewegt = ziele(&p.book.achsen, &neu.book.achsen, &orte(&p.doc, &p.book));
    if neu.folgen.bauteile() > 0 {
        v.aenderungen.push(zeile("Folge · Bauteile", None, Some(neu.folgen.text())));
    }
    if neu.folgen.platten > 0 {
        v.aenderungen.push(zeile("Folge · Plattenränder", None, Some(format!("{} angepasst", neu.folgen.platten))));
    }
    v.betroffen = bewegt.keys().take(EINZELN).map(|g| g.titel(&p.book)).collect();
    if bewegt.len() > EINZELN {
        v.betroffen.push(format!("{} weitere Bauteile", bewegt.len() - EINZELN));
    }
    if v.betroffen.is_empty() {
        v.betroffen = vec![neu.text.clone()];
    }
    v.unsicher = neu.folgen.hinweise;
    Ok(v)
}

fn ausfuehren(p: &mut Plan, text: &str) -> R<String> {
    Auftrag::aus_json(text)?.ausfuehren(p)
}
