//! Raum- und Geschosstypen im Verzeichnis der Fachaufträge. Der Fachteil ist
//! der [`Auftrag`] selbst, den auch das Fenster sendet.
use super::*;
use crate::agent::fachauftraege::{liste, rund, variante, zeile, Fachauftrag, Ruecknahme, Vorschau};
use crate::app::Plan;
use serde_json::{json, Value};

pub(crate) static FACHAUFTRAG: Fachauftrag = Fachauftrag {
    name: "raumtypen",
    titel: "Raum- und Geschosstypen",
    beschreibung: "Wiederkehrende Räume und ganze Geschosse als Typ führen: aus vorhandenen Räumen anlegen, mehrfach einsetzen, spiegeln, drehen und am Typ ändern. Bewusste Abweichungen einzelner Vorkommen bleiben erhalten.",
    anleitung: "Fachauftrag Raum- und Geschosstypen. Genau ein Auftrag je Antwort. Maße in Metern, Winkel in Grad, Geschosse von unten ab 0, y zeigt nach unten.\n„anlegen“ macht vorhandene Bauteile zum Typ, sie werden das erste Vorkommen. „quelle“ nennt entweder „raeume“ mit einem Punkt je Raum aus „raeume“, bei einem Hotelzimmer also Zimmer und Bad, oder „bauteile“ mit Nummern, oder „geschoss“ für ein Regelgeschoss.\n„einsetzen“ setzt einen Raumtyp in ein Geschoss. Je Lage ist „ursprung“ der Punkt, auf den die Ecke mit den kleinsten Koordinaten des ungedrehten Typs kommt. „gespiegelt“ spiegelt links und rechts an diesem Punkt, danach dreht „winkel“ um ihn. Ein gespiegeltes Zimmer liegt ohne Drehung also links vom Ursprung. Gemeinsame Wände entstehen einmal, wenn die Achsen aufeinander liegen.\n„geschoss_einsetzen“ setzt einen Geschosstyp in vorhandene „geschosse“ oder legt „neue“ obenauf an.\n„teil_aendern“ ändert ein Teil am Typ, alle Vorkommen folgen. Bei Öffnungen gelten „breite“, „hoehe“, „bruestung“ und „mitte“, bei Wänden „von“, „bis“, „hoehe“ und entweder „dicke“ oder „wandtyp“ aus „wandtypen“, bei Möbeln und Stützen „ort“ und „winkel“. Punkte stehen in den Koordinaten des Typs, wie unter „teile“. Anschließende Wände und Öffnungen folgen.\n„uebernehmen“ macht den Stand eines geänderten Vorkommens zum Typ, „dazu“ nimmt weitere Bauteile auf, mit „weitere“ auch Stützen, Träger, Treppen, Schächte, Leitungen und Maße in den Räumen. „zuruecksetzen“ nimmt Abweichungen zurück, ohne „teil“ alle. „loesen“ trennt ein Vorkommen vom Typ, „entfernen“ löscht es mit seinen Bauteilen.\nMaße und Lagen nur aus dem Auftrag oder aus „daten“ nehmen. Unter „abweichend“ stehen bewusste Abweichungen, sie nur auf ausdrücklichen Wunsch zurücksetzen oder übernehmen.",
    schema,
    auszug,
    vorschau,
    ausfuehren,
    stand: None,
    ruecknahme: Ruecknahme::Verlauf,
};

fn schema() -> Value {
    let (zahl, nr, text) = (json!({"type": "number"}), json!({"type": "integer"}), json!({"type": "string"}));
    let objekt = |noetig: &[&str], felder: Value| {
        json!({"type": "object", "additionalProperties": false, "required": noetig, "properties": felder})
    };
    let feld = |i: &Value| json!({"type": "array", "items": i});
    let punkt = objekt(&["x", "y"], json!({"x": zahl, "y": zahl}));
    let lage = objekt(&["ursprung"], json!({"ursprung": punkt, "winkel": zahl, "gespiegelt": {"type": "boolean"}}));
    let dazu = objekt(&[], json!({"ids": feld(&nr), "moebel": feld(&text), "ausbau": feld(&nr), "weitere": {"type": "boolean"}}));
    let quelle = json!({"anyOf": [
        objekt(&["raeume"], json!({"raeume": objekt(&["punkte"], json!({"punkte": feld(&punkt)}))})),
        objekt(&["bauteile"], json!({"bauteile": dazu})),
        objekt(&["geschoss"], json!({"geschoss": objekt(&[], json!({}))})),
    ]});
    let werte = objekt(&[], json!({"breite": zahl, "hoehe": zahl, "bruestung": zahl, "mitte": zahl,
        "von": punkt, "bis": punkt, "dicke": zahl, "wandtyp": nr, "ort": punkt, "winkel": zahl}));
    let v = |wert: &str, noetig: &[&str], felder: Value| variante("auftrag", wert, noetig, felder);
    json!({"anyOf": [
        v("anlegen", &["name", "quelle"], json!({"name": text, "geschoss": nr, "quelle": quelle})),
        v("einsetzen", &["typ", "lagen"], json!({"typ": nr, "geschoss": nr, "lagen": feld(&lage)})),
        v("geschoss_einsetzen", &["typ"], json!({"typ": nr, "geschosse": feld(&nr), "neue": nr})),
        v("teil_aendern", &["typ", "teil", "werte"], json!({"typ": nr, "teil": nr, "werte": werte})),
        v("uebernehmen", &["vorkommen"], json!({"vorkommen": nr, "dazu": dazu})),
        v("zuruecksetzen", &["vorkommen"], json!({"vorkommen": nr, "teil": nr})),
        v("versetzen", &["vorkommen", "lage"], json!({"vorkommen": nr, "lage": lage})),
        v("loesen", &["vorkommen"], json!({"vorkommen": nr})),
        v("entfernen", &["vorkommen"], json!({"vorkommen": nr})),
        v("umbenennen", &["typ", "name"], json!({"typ": nr, "name": text})),
        v("typ_entfernen", &["typ"], json!({"typ": nr})),
    ]})
}

fn auszug(p: &Plan) -> R<Value> {
    let b = &p.book;
    let rt = &b.raumtypen;
    let aktiv = b.index();
    let raeume = crate::raeume::im_modell(plan(&p.doc, b, aktiv), b);
    let raeume = raeume.iter().filter(|r| r.innen).map(|r| {
        json!({"punkt": {"x": rund(r.mitte.x), "y": rund(r.mitte.y)}, "flaeche": rund(r.flaeche)})
    });
    let typen = rt.typen.iter().map(|(k, t)| {
        let (lo, hi) = t.rahmen();
        let teile = t.teile.iter().filter_map(|(nr, teil)| {
            let xy = |p: Pt| json!([rund(p.x), rund(p.y)]);
            match teil {
                Teil::Moebel(m) => {
                    let winkel = rund(m.winkel().to_degrees().rem_euclid(360.));
                    return Some(json!({"teil": nr, "art": teil.titel(*nr), "ort": xy(m.mitte()), "winkel": winkel}));
                }
                Teil::Stuetze(s) => return Some(json!({"teil": nr, "art": teil.titel(*nr), "ort": xy(s.fuss), "winkel": rund(s.drehung)})),
                t if !t.wand() && !t.oeffnung() => return None,
                _ => {}
            }
            let i = teil.item();
            let l = i.map_or(0., |i| i.a.dist(i.b));
            let mut z = json!({"teil": nr, "art": teil.titel(*nr), "breite": rund(l), "hoehe": rund(i.map_or(0., |i| i.height))});
            if let (true, Some(i)) = (teil.oeffnung(), i) {
                z["bruestung"] = json!(rund(i.sill));
            }
            if let (true, Some(i)) = (teil.wand(), i) {
                (z["von"], z["bis"], z["dicke"]) = (xy(i.a), xy(i.b), json!(rund(i.thick)));
            }
            Some(z)
        });
        json!({"typ": k, "name": t.name, "art": t.art, "groesse": [rund(hi.x - lo.x), rund(hi.y - lo.y)], "teile": liste(teile, 700)})
    });
    let vorkommen = rt.vorkommen.iter().map(|(k, v)| {
        let ab: Vec<_> = rt.abweichungen(*k).into_iter().map(|(nr, t)| json!({"teil": nr, "was": t})).collect();
        let mut z = json!({"vorkommen": k, "typ": v.typ, "name": v.name, "geschoss": ebene(b, &v.geschoss),
            "ursprung": [rund(v.lage.ursprung.x), rund(v.lage.ursprung.y)], "winkel": v.lage.winkel, "gespiegelt": v.lage.gespiegelt});
        if !ab.is_empty() {
            z["abweichend"] = json!(ab);
        }
        z
    });
    let ebenen = (0..ebenen(b)).map(|i| json!({"nr": i, "name": b.level_name(i)}));
    let wandtypen = b.types.wandtypen().into_iter().map(|(nr, name, d)| json!({"nr": nr, "name": name, "dicke": rund(d)}));
    Ok(json!({
        "aktives_geschoss": aktiv,
        "ebenen": liste(ebenen, 400),
        "typen": liste(typen, 1600),
        "vorkommen": liste(vorkommen, 1200),
        "raeume": liste(raeume, 600),
        "wandtypen": liste(wandtypen, 250),
    }))
}

fn vorschau(p: &Plan, text: &str) -> R<Vorschau> {
    let e = Auftrag::aus_json(text)?.anwenden(&p.doc, &p.book)?;
    if e.doc == p.doc && e.book == p.book {
        return Err("Das Projekt ist schon auf diesem Stand.".into());
    }
    let mut v = Vorschau::default();
    v.aenderungen.push(zeile(e.text.clone(), None, Some(e.folge())));
    for (titel, a, b) in &e.masse {
        v.aenderungen.push(zeile(titel.clone(), Some(a.clone()), Some(b.clone())));
    }
    let zaehlen = |d: &Doc, b: &Book| (0..ebenen(b)).map(|ix| plan(d, b, ix).items.len()).sum::<usize>();
    let (vor, nach) = (zaehlen(&p.doc, &p.book), zaehlen(&e.doc, &e.book));
    if vor != nach {
        v.aenderungen.push(zeile("Bauteile im Projekt", Some(vor.to_string()), Some(nach.to_string())));
    }
    v.betroffen = if e.folgen.is_empty() { vec![e.text.clone()] } else { e.folgen };
    v.unsicher = e.abweichend.iter().map(|a| format!("Abweichung bleibt: {a}")).chain(e.hinweise).collect();
    Ok(v)
}

fn ausfuehren(p: &mut Plan, text: &str) -> R<String> {
    Auftrag::aus_json(text)?.ausfuehren(p)
}
