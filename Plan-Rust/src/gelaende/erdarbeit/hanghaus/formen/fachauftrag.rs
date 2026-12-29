//! LAND-02 · Gelände im Verzeichnis der Fachaufträge.
//!
//! Der Agent führt denselben [`Eingriff`] aus wie die Werkzeuge im 3D-Editor.
//! Höhen und Profile gibt er als Auskunft zurück, ohne etwas zu ändern.
use super::{
    netz::{meter, Eingriff},
    *,
};
use crate::agent::fachauftraege::{
    liste, rund, variante, zeile, Fachauftrag, Ruecknahme, Vorschau, LISTE_BYTES,
};
use serde_json::{json, Value};

pub(crate) static FACHAUFTRAG: Fachauftrag = Fachauftrag {
    name: "gelaende",
    titel: "Gelände bearbeiten",
    beschreibung: "Punkte setzen und versetzen, Bruchkanten und Höhenlinien erzwingen, Aussparungen und eine Bearbeitungsgrenze setzen. Höhe, Gefälle und Profile abfragen.",
    anleitung: "Fachauftrag Gelände. Alle Koordinaten und Höhen in lokalen Metern, X nach rechts, Y nach unten, Z nach oben. Norden ist −Y. Punkte und Kanten nennst du mit ihren Kennungen aus „daten“.\n„punkte_versetzen“ verschiebt um dx, dy und dz. „kante_versetzen“ verschiebt die Bruchkante von → bis um „quer“ Meter, positiv nach rechts in Laufrichtung, und um dz in der Höhe. „zug“ nimmt die geradeaus anschließenden Kanten mit. „kante_erzwingen“ mit „verbinden“ setzt an Kreuzungen einen gemeinsamen Punkt auf der vorhandenen Kante, sonst wird die Kreuzung abgewiesen. „diagonale_drehen“ ersetzt eine freie Netzkante durch die andere Diagonale ihres Vierecks, „kante_erzwingen“ hält sie fest. Freie Diagonalen mit Einfluss auf die Menge stehen in „daten“. „aussparung_setzen“ nimmt eine Fläche aus dem Gelände, der Ring darf den Rand nicht berühren. „grenze_setzen“ begrenzt die Bearbeitung, außerhalb bleibt alles unverändert, auch Stützmauern und Baugruben. Den ersten Ringpunkt nicht wiederholen.\n„hoehe_abfragen“ und „profil_abfragen“ geben nur Auskunft.\nMaße und Höhen müssen im Auftrag stehen, sonst frage nach. Punkte auf der Grundstücksgrenze und die Vermessung bleiben unverändert. Genau ein Vorgang je Antwort. Standsicherheit, Baugrund und Entwässerung beurteilst du nicht.",
    schema,
    auszug,
    vorschau,
    ausfuehren,
    stand: None,
    ruecknahme: Ruecknahme::Verlauf,
};

#[derive(Deserialize)]
#[serde(rename_all = "snake_case", tag = "vorgang", deny_unknown_fields)]
enum Abfrage {
    HoeheAbfragen { x: f64, y: f64 },
    ProfilAbfragen { linie: Vec<[f64; 2]> },
}
enum Auftrag {
    Eingriff(Eingriff),
    Abfrage(Abfrage),
}
fn lesen(text: &str) -> R<Auftrag> {
    let v: Value =
        serde_json::from_str(text).map_err(|e| format!("Geländeauftrag unlesbar: {e}"))?;
    let fragt = v["vorgang"]
        .as_str()
        .is_some_and(|s| s.ends_with("_abfragen"));
    if fragt {
        serde_json::from_value(v).map(Auftrag::Abfrage)
    } else {
        serde_json::from_value(v).map(Auftrag::Eingriff)
    }
    .map_err(|e| format!("Geländeauftrag unlesbar: {e}"))
}

fn schema() -> Value {
    let (zahl, text) = (json!({"type": "number"}), json!({"type": "string"}));
    let ja = json!({"type": "boolean"});
    let orte = json!({"type": "array", "items": {"type": "array", "items": {"type": "number"}, "minItems": 2, "maxItems": 2}});
    let v = |wert: &str, noetig: &[&str], felder: Value| variante("vorgang", wert, noetig, felder);
    json!({"anyOf": [
        v("punkt_setzen", &["x", "y"], json!({"x": zahl, "y": zahl, "hoehe": zahl})),
        v("punkte_versetzen", &["punkte"], json!({"punkte": {"type": "array", "items": text}, "dx": zahl, "dy": zahl, "dz": zahl})),
        v("punkt_loeschen", &["punkt"], json!({"punkt": text})),
        v("kante_erzwingen", &["von", "bis"], json!({"von": text, "bis": text, "verbinden": ja})),
        v("kante_loesen", &["von", "bis"], json!({"von": text, "bis": text})),
        v("diagonale_drehen", &["von", "bis"], json!({"von": text, "bis": text})),
        v("kante_versetzen", &["von", "bis"], json!({"von": text, "bis": text, "quer": zahl, "dz": zahl, "zug": ja})),
        v("hoehenlinie", &["hoehe", "linie"], json!({"hoehe": zahl, "linie": orte, "geschlossen": ja})),
        v("aussparung_setzen", &["ring"], json!({"ring": orte})),
        v("aussparung_entfernen", &["nummer"], json!({"nummer": {"type": "integer"}})),
        v("grenze_setzen", &["ring"], json!({"ring": orte})),
        v("grenze_aufheben", &[], json!({})),
        v("hoehe_abfragen", &["x", "y"], json!({"x": zahl, "y": zahl})),
        v("profil_abfragen", &["linie"], json!({"linie": orte})),
    ]})
}

pub(super) fn studie(p: &Plan) -> R<(Forms, Study)> {
    let mut forms = p.book.site.forms();
    forms.reference = None;
    let s = Study::prepare(&p.book.site, &forms)?;
    Ok((forms, s))
}
/// Eine offene Vorschau im Editor gehört zu einem anderen Stand.
pub(super) fn frei(p: &Plan) -> R<()> {
    if p.land_tools.is_some() {
        return Err("Zuerst „Gelände in 3D“ schließen.".into());
    }
    Ok(())
}

fn auszug(p: &Plan) -> R<Value> {
    let (forms, s) = studie(p)?;
    let t = &s.surface;
    let code = |k: usize| t.points[k].code.as_str();
    let hilf = forms.hilfspunkte();
    let punkte = (0..s.ansprechbar).filter(|k| !hilf.contains(k)).map(|k| {
        let n = &t.points[k];
        let mut v = json!([n.code, rund(n.p.x), rund(n.p.y), rund(n.z)]);
        if forms.gesperrt(&s, k).is_some() {
            v.as_array_mut().unwrap().push(json!("fest"));
        }
        v
    });
    let bruchkanten = forms.bruchkanten(t);
    let kanten = bruchkanten.iter().map(|&[a, b]| json!([code(a), code(b)]));
    let frei = netz::diagonale::freie(t, &s.tin);
    let frei = frei
        .iter()
        .filter(|d| {
            d.offen && d.volumen.abs() >= 0.005 && d.kante.iter().all(|&k| k < s.ansprechbar)
        })
        .take(8)
        .map(|d| json!([code(d.kante[0]), code(d.kante[1]), rund(d.volumen)]))
        .collect::<Vec<_>>();
    let ring = |r: Vec<Pt>| json!(r.iter().map(|q| [rund(q.x), rund(q.y)]).collect::<Vec<_>>());
    let loecher = t.hole_rings().into_iter().map(&ring);
    let mut v = json!({
        "felder_je_punkt": "Kennung, X, Y, Höhe",
        "punkte": liste(punkte, LISTE_BYTES),
        "bruchkanten": liste(kanten, 900),
        "aussparungen": liste(loecher, 600),
    });
    if !frei.is_empty() {
        v["freie_diagonalen_mit_m3_beim_drehen"] = json!(frei);
    }
    if let Some(r) = forms.zonenring(t) {
        v["bearbeitungsgrenze"] = ring(r);
    }
    Ok(v)
}

fn kubik(v: f64) -> String {
    format!("{} m³", meter(v))
}
fn vorschau(p: &Plan, text: &str) -> R<Vorschau> {
    frei(p)?;
    let (forms, s) = studie(p)?;
    let auftrag = match lesen(text)? {
        Auftrag::Abfrage(a) => return auskunft(p, &s, &a),
        Auftrag::Eingriff(e) => e,
    };
    let (_, neu, titel, w) = s.mit(&p.book.site, &forms, &auftrag)?;
    let mut v = Vorschau {
        betroffen: vec!["Geplantes Gelände".into()],
        aenderungen: vec![zeile("Eingriff", None, Some(titel))],
        ..Default::default()
    };
    let (a, b) = (s.site.masses()?, neu.site.masses()?);
    for (name, x, y) in [
        ("Abtrag gegen Bestand", a.cut, b.cut),
        ("Auftrag gegen Bestand", a.fill, b.fill),
    ] {
        if (x - y).abs() >= 0.005 {
            v.aenderungen
                .push(zeile(name, Some(kubik(x)), Some(kubik(y))));
        }
    }
    let (x, y) = (s.surface.net_area(), neu.surface.net_area());
    if (x - y).abs() >= 0.005 {
        let qm = |a: f64| Some(format!("{} m²", meter(a)));
        v.aenderungen
            .push(zeile("Geländefläche im Grundriss", qm(x), qm(y)));
    }
    if w.hoeher - w.tiefer >= 0.0005 {
        v.aenderungen.push(zeile(
            "Höhenänderung",
            None,
            Some(format!("{} bis +{} m", meter(w.tiefer), meter(w.hoeher))),
        ));
    }
    v.unsicher
        .push("Vorentwurf. Standsicherheit, Baugrund und Entwässerung sind nicht geprüft.".into());
    v.unsicher.extend(w.offen(&neu));
    let flach = neu.waagrechte();
    if flach > 0 {
        v.unsicher.push(format!("{flach} Dreiecke liegen waagrecht zwischen Punkten derselben Höhenlinie. Kuppen, Mulden und Rinnen brauchen eigene Höhenpunkte."));
    }
    Ok(v)
}
fn auskunft(p: &Plan, s: &Study, a: &Abfrage) -> R<Vorschau> {
    let stock = p.book.site.land.as_ref().ok_or("Bestand fehlt.")?;
    let stock_tin = stock.triangulate()?;
    let hoehe = |z: f64| format!("{} m", meter(z));
    let mut v = Vorschau {
        auskunft: true,
        ..Default::default()
    };
    match a {
        Abfrage::HoeheAbfragen { x, y } => {
            let q = Pt::new(*x, *y);
            v.betroffen
                .push(format!("X {} · Y {}", meter(*x), meter(*y)));
            let neu = abfrage::stelle(&s.surface, &s.tin, q).ok_or(
                "Hier liegt kein Gelände. Der Ort ist ausgespart oder außerhalb des Grundstücks.",
            )?;
            let alt = abfrage::stelle(stock, &stock_tin, q);
            v.aenderungen.push(zeile(
                "Höhe",
                alt.map(|a| hoehe(a.hoehe)),
                Some(hoehe(neu.hoehe)),
            ));
            for g in &neu.gefaelle {
                v.aenderungen.push(zeile("Gefälle", None, Some(g.text())));
            }
            // In großen Aufnahmen stehen nicht alle Punkte im Auszug.
            let mut nah = s.surface.points[..s.ansprechbar].iter().collect::<Vec<_>>();
            nah.sort_by(|a, b| a.p.dist(q).total_cmp(&b.p.dist(q)));
            for n in nah.into_iter().take(3) {
                v.aenderungen.push(zeile(
                    format!("Punkt {} in {} m", n.code, meter(n.p.dist(q))),
                    None,
                    Some(hoehe(n.z)),
                ));
            }
        }
        Abfrage::ProfilAbfragen { linie } => {
            let q = linie
                .iter()
                .map(|&[x, y]| Pt::new(x, y))
                .collect::<Vec<_>>();
            let neu = abfrage::profil(&s.surface, &s.tin, &q)?;
            let alt = abfrage::profil(stock, &stock_tin, &q)?;
            v.betroffen
                .push(format!("Profil über {} m", meter(neu.laenge)));
            // Alle Knicke der Planung, damit sich das Profil nachzeichnen lässt.
            for [s, z] in neu.zuege.iter().flatten().take(40) {
                v.aenderungen.push(zeile(
                    format!("Station {} m", meter(*s)),
                    alt.hoehe(*s).map(hoehe),
                    Some(hoehe(*z)),
                ));
            }
            for [a, b] in neu.luecken() {
                v.unsicher.push(format!(
                    "Kein Gelände von Station {} bis {} m.",
                    meter(a),
                    meter(b)
                ));
            }
            if v.aenderungen.is_empty() {
                return Err("Entlang dieser Linie liegt kein Gelände.".into());
            }
        }
    }
    Ok(v)
}

fn ausfuehren(p: &mut Plan, text: &str) -> R<String> {
    frei(p)?;
    let Auftrag::Eingriff(e) = lesen(text)? else {
        return Err("Die Abfrage ändert nichts. Es gibt nichts zu übernehmen.".into());
    };
    let (forms, s) = studie(p)?;
    let (_, neu, titel, _) = s.mit(&p.book.site, &forms, &e)?;
    panel::Trial {
        uid: p.book.meta.uid.clone(),
        epoch: p.revision.epoch(),
        site: neu.site,
    }
    .apply(p)?;
    Ok(titel)
}
