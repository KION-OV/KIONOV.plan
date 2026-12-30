//! KOS-02 · Baukosten im Verzeichnis der Fachaufträge. Der Fachteil ist der
//! [`Auftrag`] selbst.
use super::{
    auftrag::{typen, Auftrag},
    berechnen, geld, katalog, Bauteil, Gebaeudekosten, Preis, Zuordnung,
};
use crate::{
    agent::fachauftraege::{liste, rund, variante, zeile, Fachauftrag, Ruecknahme, Vorschau},
    app::Plan,
    kosten::Costs,
    mitrechnung::{mengenliste, Abbruch},
};
use serde_json::{json, Value};

type R<T> = Result<T, String>;

pub(crate) static FACHAUFTRAG: Fachauftrag = Fachauftrag {
    name: "baukosten",
    titel: "Baukosten",
    beschreibung: "Bauteilen eine Preisposition oder einen eigenen Preis zuordnen, Aufschläge wählen und Bestand von Neubau trennen. Die Vorschau zeigt die Baukosten vorher und nachher.",
    anleitung: "Fachauftrag Baukosten. Eine Zuordnung gilt für alle Bauteile mit demselben „bauteiltyp“ aus „daten“, den du unverändert übernimmst. „zuordnen“ ersetzt alle bisherigen Positionen dieses Typs. Menge des Bauteils in „aus“ mal „faktor“ ergibt die Abrechnungsmenge in „einheit“. Beispiele: Fläche nach Fläche hat den Faktor 1, eine Schalung auf beiden Seiten einer Wand den Faktor 2, Betonstahl aus Kubikmetern den Gehalt in kg je m³.\nEin Preis ist entweder „kodex“ aus dem Preisverzeichnis ohne Jahr oder „eigen“ mit „unit“ in EUR je Einheit, „currency“, „source“ und „date“ (JJJJ-MM-TT). Kodex, Preis, Quelle, Datum, Prozentsatz und Stahlgehalt müssen im Auftrag oder in „daten“ stehen, sonst frage nach. Trage nie übliche Preise aus dem Gedächtnis ein. „ohne_preis“ braucht einen Grund. „aufschlaege“ setzt beide Werte neu, ein fehlender Wert entfernt den Aufschlag. Genau ein Vorgang je Antwort. Keine Aussage zu Angeboten, Vergabe oder Preisentwicklung.",
    schema,
    auszug,
    vorschau,
    ausfuehren,
    stand: Some(stand),
    ruecknahme: Ruecknahme::Verlauf,
};

fn schema() -> Value {
    let (zahl, text) = (json!({"type": "number"}), json!({"type": "string"}));
    let einheit = json!({"type": "string",
        "enum": ["stueck", "meter", "quadratmeter", "kubikmeter", "kilogramm"]});
    let eigen = json!({"type": "object", "additionalProperties": false,
        "required": ["unit", "currency", "source", "date"],
        "properties": {"unit": zahl, "currency": {"type": "string", "enum": ["EUR"]}, "source": text, "date": text}});
    let objekt = |feld: &str, inhalt: &Value| {
        json!({"type": "object", "additionalProperties": false, "required": [feld], "properties": {feld: inhalt}})
    };
    let position = json!({"type": "object", "additionalProperties": false,
        "required": ["leistung", "preis", "einheit", "aus"],
        "properties": {"leistung": text, "einheit": einheit, "aus": einheit, "faktor": zahl,
            "preis": {"anyOf": [objekt("kodex", &text), objekt("eigen", &eigen)]}}});
    let v = |wert: &str, noetig: &[&str], felder: Value| variante("vorgang", wert, noetig, felder);
    json!({"anyOf": [
        v("zuordnen", &["bauteiltyp", "positionen"],
            json!({"bauteiltyp": text, "positionen": {"type": "array", "items": position}})),
        v("ohne_preis", &["bauteiltyp", "grund"], json!({"bauteiltyp": text, "grund": text})),
        v("zuruecksetzen", &["bauteiltyp"], json!({"bauteiltyp": text})),
        v("aufschlaege", &[], json!({"nebenkosten": zahl, "mehrwertsteuer": zahl})),
        v("ohne_stufe", &[], json!({"wahl": {"type": "string", "enum": ["bestand", "neubau"]}})),
    ]})
}

/// Das Preisverzeichnis gehört nicht zum Projekt, bestimmt aber die Vorschau.
fn stand(p: &Plan) -> R<String> {
    Ok(katalog::fuer(&p.book).map_or(String::new(), |k| k.kopf.inhalt.clone()))
}

fn rechnen(p: &Plan, c: &Costs) -> Gebaeudekosten {
    let posten = mengenliste::Speicher::default().liste(&p.doc, &p.book, &Abbruch::default()).unwrap_or_default();
    let bgf = mengenliste::bruttogrundflaeche(&p.doc, &p.book);
    berechnen(posten, c, katalog::fuer(&p.book).as_deref(), bgf)
}

/// Bauteiltypen mit Menge, Positionen und Betrag. Quellen eigener Preise
/// bleiben auf dem Rechner.
fn auszug(p: &Plan) -> R<Value> {
    let g = rechnen(p, &p.book.costs);
    if g.gezaehlt == 0 {
        return Err("Im Projekt gibt es noch keine Bauteile, die Kosten verursachen.".into());
    }
    let positionen = |b: &Bauteil| {
        b.zeilen
            .iter()
            .map(|z| {
                json!({"leistung": z.leistung, "kodex": z.kodex, "einheit": z.einheit,
                    "eur_je_einheit": z.preis.map(rund), "offen": z.offen})
            })
            .collect::<Vec<_>>()
    };
    let eintraege = g.typen().into_iter().filter_map(|t| {
        let b = &g.bauteile[*t.bauteile.first()?];
        let menge: f64 = t.bauteile.iter().map(|i| g.bauteile[*i].posten.menge).sum();
        Some(json!({"bauteiltyp": t.typ, "name": t.titel, "anzahl": t.bauteile.len(),
            "menge": rund(menge), "einheit": b.posten.einheit, "herkunft": b.herkunft.titel(),
            "positionen": positionen(b), "ohne": b.ohne, "netto_eur": super::euro(t.cent), "offen": t.offen}))
    });
    Ok(json!({
        "netto_eur": super::euro(g.netto),
        "nebenkosten_prozent": p.book.costs.gebaeude.nebenkosten,
        "mehrwertsteuer_prozent": p.book.costs.gebaeude.mwst,
        "bestand_oder_neubau_offen": g.ungeklaert,
        "preisverzeichnis": g.quelle,
        "umfang": super::nur_dieses_haus(&p.book),
        "bauteile": liste(eintraege, 3300),
    }))
}

fn lesen(text: &str) -> R<Auftrag> {
    serde_json::from_str(text).map_err(|e| format!("Der Auftrag zu den Baukosten ist unlesbar: {e}"))
}

/// Positionen einer Zuordnung in einer Zeile.
fn positionstext(z: &Zuordnung) -> String {
    match z {
        Zuordnung::Ohne { grund } => format!("kein eigener Preis · {grund}"),
        Zuordnung::Positionen { liste } => liste
            .iter()
            .map(|a| match &a.preis {
                Preis::Kodex(k) => format!("{} ({k})", a.leistung),
                Preis::Position(b) => format!("{} ({})", a.leistung, b.stamm),
                Preis::Eigen(r) => format!(
                    "{} ({} EUR/{}, Quelle: {}, {})",
                    a.leistung,
                    mengenliste::zahl(r.unit.unwrap_or_default(), 2),
                    a.einheit.kurz(),
                    r.source,
                    r.date
                ),
            })
            .collect::<Vec<_>>()
            .join(" + "),
    }
}

fn vorschau(p: &Plan, text: &str) -> R<Vorschau> {
    let a = lesen(text)?;
    let mut neu = p.book.costs.clone();
    a.anwenden(&mut neu, &typen(p), katalog::fuer(&p.book).as_deref())?;
    if neu == p.book.costs {
        return Err("An den Kostenansätzen ändert sich nichts.".into());
    }
    let (alt, g) = (rechnen(p, &p.book.costs), rechnen(p, &neu));
    let mut v = Vorschau::default();
    match &a {
        Auftrag::Zuordnen { bauteiltyp, .. }
        | Auftrag::OhnePreis { bauteiltyp, .. }
        | Auftrag::Zuruecksetzen { bauteiltyp } => {
            let titel = super::typtitel(bauteiltyp);
            let anzahl = g.bauteile.iter().filter(|b| b.typ == *bauteiltyp && b.zaehlt()).count();
            v.betroffen.push(format!("{titel}, {anzahl} Bauteile"));
            let wahl = |c: &Costs, g: &Gebaeudekosten| match c.gebaeude.typen.get(bauteiltyp) {
                Some(z) => Some(positionstext(z)),
                None => g.vorschlag(bauteiltyp).map(|z| format!("Vorschlag: {}", positionstext(&z))),
            };
            v.aenderungen.push(zeile(titel, wahl(&p.book.costs, &alt), wahl(&neu, &g)));
        }
        Auftrag::Aufschlaege { .. } => {
            v.betroffen.push("Aufschläge".into());
            let prozent = |x: Option<f64>| x.map(|x| format!("{} %", mengenliste::zahl(x, 1)));
            let (x, y) = (&p.book.costs.gebaeude, &neu.gebaeude);
            for (name, von, bis) in
                [("Nebenkosten", x.nebenkosten, y.nebenkosten), ("Mehrwertsteuer", x.mwst, y.mwst)]
            {
                if von != bis {
                    v.aenderungen.push(zeile(name, prozent(von), prozent(bis)));
                }
            }
        }
        Auftrag::OhneStufe { .. } => {
            v.betroffen.push(format!("{} Bauteile ohne eigene Stufe", alt.ungeklaert.max(g.ungeklaert)));
            let wahl = |c: &Costs| c.gebaeude.ohne_stufe.map(|w| w.zustand().titel().to_owned());
            v.aenderungen.push(zeile("Bestand oder Neubau", wahl(&p.book.costs), wahl(&neu)));
        }
        // Nur der Preis-Agent im Bereich „Baukosten“ füllt Lücken so.
        Auftrag::Fuellen { .. } => return Err("Lücken im Bereich „Baukosten“ füllen.".into()),
    }
    v.aenderungen.push(zeile("Baukosten netto", Some(geld(alt.netto)), Some(geld(g.netto))));
    if alt.gesamt() != alt.netto || g.gesamt() != g.netto {
        v.aenderungen.push(zeile("Baukosten mit Aufschlägen", Some(geld(alt.gesamt())), Some(geld(g.gesamt()))));
    }
    if g.offen > 0 {
        v.unsicher.push(format!("{} von {} Bauteilen haben noch keinen vollständigen Preis.", g.offen, g.gezaehlt));
    }
    if g.agent > 0 {
        v.unsicher.push(format!("{} Bauteile rechnen mit einem unbestätigten Preis des KI-Agenten.", g.agent));
    }
    if g.vorschlaege > 0 {
        v.unsicher.push(format!("{} Bauteile rechnen mit einem unbestätigten Vorschlag der App.", g.vorschlaege));
    }
    Ok(v)
}

fn ausfuehren(p: &mut Plan, text: &str) -> R<String> {
    p.baukosten_aendern(&lesen(text)?)
}
