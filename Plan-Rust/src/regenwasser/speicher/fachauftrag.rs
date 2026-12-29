//! KI-10 · Rückhaltung und Versickerung im Verzeichnis der Fachaufträge,
//! REG-02 und REG-03. Ausgeführt wird der unveränderte [`Vorgang`].
use super::*;
use crate::agent::fachauftraege::{liste, variante, Fachauftrag, Ruecknahme, Vorschau};
use crate::app::Plan;
use crate::regenwasser::versickerung::{ART, VERSICKERUNG};
use crate::trinkwasser::block::auftrag::{
    auswahl, bestand, eintraege, ergebnis, felder, folgen, herkunft, schema as blockschema,
    vergleiche, Angaben, Namen,
};
use serde_json::{json, Value};

pub(crate) static FACHAUFTRAG: Fachauftrag = Fachauftrag {
    name: "regenwasseranlagen",
    titel: "Rückhaltung und Versickerung",
    beschreibung: "Regenreihe, Drosselabfluss, Speicher, Boden, Grundwasser, Mulde oder Rigole mit Quelle eintragen und Fallrohre zuordnen. Die Vorschau nennt Volumen und offene Angaben.",
    anleitung: "Fachauftrag Rückhaltung und Versickerung. „rueckhaltung“ ist ein Speicher mit Drosselabfluss, „versickerung“ eine Mulde oder Rigole. Schlüssel, Namen und Einheiten stehen in „felder“, mögliche Einträge in „auswahl“. Mit „reihe“ gleich „rueckhaltung“ nutzt die Versickerung die Regenreihe der Rückhaltung, dann keine eigenen „zeilen“ nennen. „ort“ und „haeufigkeit“ beschreiben die Regenreihe in Worten.\nNenne in „angabe“ nur, was sich ändert. Alles andere bleibt stehen. „werte“ sind Kennwerte mit Quelle, „wahl“ sind Auswahlen, „entfernen“ nennt Schlüssel, die entfallen. „zeilen“ ersetzt die ganze Regenreihe, je Zeile eine Regendauer mit Regenspende und Quelle. „bezug“ ersetzt alle angeschlossenen Fallrohre und nennt deren Kennung.\nJeder Wert braucht eine Quelle mit „titel“ und „stand“. Werte und Quellen müssen im Auftrag stehen, sonst frage nach. Trage nie übliche Werte, Bodenkennwerte oder Regenspenden aus dem Gedächtnis ein. Genau ein Vorgang je Antwort. Keine Aussage zu Nachweis, Genehmigung oder Freigabe.",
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
    Rueckhaltung { angabe: Angaben },
    Versickerung { angabe: Angaben },
}
impl Auftrag {
    fn aus_json(text: &str) -> R<Self> {
        serde_json::from_str(text)
            .map_err(|e| format!("Auftrag zu Rückhaltung oder Versickerung unlesbar: {e}"))
    }
    fn teile(&self) -> (Anlage, &Angaben) {
        match self {
            Self::Rueckhaltung { angabe } => (Anlage::Rueckhaltung, angabe),
            Self::Versickerung { angabe } => (Anlage::Versickerung, angabe),
        }
    }
    /// Fachoperation mit dem vollständigen Block aus Bestand und Auftrag.
    fn vorgang(&self, b: &Book) -> R<Vorgang> {
        let (a, angabe) = self.teile();
        let alt = a.angaben(&b.regenwasser);
        let neu = angabe.ergaenzen(alt, a.form(), &namen(b), a.name())?;
        Ok(a.vorgang(neu))
    }
}

fn namen(b: &Book) -> Namen {
    let rohre = b.regenwasser.fallrohre.iter();
    Namen {
        wahl: vec![auswahl("art", &ART), auswahl(REIHENWAHL.0, &HERKUNFT)],
        bezug: rohre.map(|f| (f.id.clone(), f.name.clone())).collect(),
    }
}

fn schema() -> Value {
    let v = |wert: &str, form: &Form| {
        let felder = json!({"angabe": blockschema(form)});
        variante("vorgang", wert, &["angabe"], felder)
    };
    json!({"anyOf": [v("rueckhaltung", &RUECKHALTUNG), v("versickerung", &VERSICKERUNG)]})
}

/// Fallrohre, eingetragene Werte und offene Angaben. Quellen und der Ort der
/// Regenreihe bleiben auf dem Rechner.
fn auszug(p: &Plan) -> R<Value> {
    let e = &p.book.regenwasser;
    let rohre = e.fallrohre.iter();
    let rohre = rohre.map(|f| json!({"fallrohr": f.id, "name": f.name}));
    let mut offen: Vec<Value> = Vec::new();
    for &a in Anlage::ALLE {
        if a.angaben(e).is_empty() {
            continue;
        }
        match auswerten_mit(&p.doc, &p.book, a) {
            Ok(x) => {
                let texte = x.meldungen.iter().filter(|m| m.stufe == Stufe::Offen);
                offen.extend(texte.map(|m| json!(format!("{}: {}", a.name(), m.text))));
            }
            Err(e) => offen.push(json!(format!("{}: {e}", a.name()))),
        }
    }
    let eintrag = |l: &[(&str, &str)]| -> Vec<String> {
        l.iter().map(|(k, n)| format!("{k}: {n}")).collect()
    };
    Ok(json!({
        "felder": {
            "rueckhaltung": felder(&RUECKHALTUNG),
            "versickerung": felder(&VERSICKERUNG),
        },
        "auswahl": {"art": eintrag(&ART), "reihe": eintrag(&HERKUNFT)},
        "fallrohre": liste(rohre, 700),
        "eingetragen": {
            "rueckhaltung": anlage(&e.rueckhaltung),
            "versickerung": anlage(&e.versickerung),
        },
        "offene_angaben": liste(offen, 400),
    }))
}
/// Bestand ohne Kennungen. Welche Fallrohre möglich sind, steht in der Liste.
fn anlage(b: &Block) -> Value {
    let mut v = bestand(b);
    v["bezug"] = json!(b.bezug.len());
    v
}

/// Ergebnisse, die in der Vorschau stehen: Bezug, Name und Einheit.
fn ergebnisse(a: Anlage) -> &'static [(&'static str, &'static str, &'static str)] {
    match a {
        Anlage::Rueckhaltung => &[
            ("rueck-volumen.volumen", "Erforderliches Volumen", "m³"),
            ("rueck-entleerung.dauer", "Entleerungszeit", "h"),
        ],
        Anlage::Versickerung => &[
            (
                "sicker-volumen.volumen",
                "Erforderliches Muldenvolumen",
                "m³",
            ),
            ("sicker-laenge.laenge", "Erforderliche Rigolenlänge", "m"),
            ("sicker-entleerung.dauer", "Entleerungszeit", "h"),
        ],
    }
}

fn vorschau(p: &Plan, text: &str) -> R<Vorschau> {
    let auftrag = Auftrag::aus_json(text)?;
    let w = p.regenwasser_pruefen(&[auftrag.vorgang(&p.book)?])?;
    let (a, angabe) = auftrag.teile();
    let mut v = Vorschau::default();
    v.betroffen.push(a.name().into());
    let namen = namen(&w.book);
    let block = |b: &Book| eintraege(a.angaben(&b.regenwasser), a.form(), &namen, a.name());
    vergleiche(&mut v, &block(&p.book), &block(&w.book));

    // Eine geänderte Regenreihe wirkt auch auf eine Versickerung, die sie
    // mitbenutzt.
    let mut betroffen = vec![a];
    if a == Anlage::Rueckhaltung && Anlage::Versickerung.geteilt(&w.book.regenwasser) {
        betroffen.push(Anlage::Versickerung);
        v.betroffen.push(Anlage::Versickerung.name().into());
    }
    for a in betroffen {
        let rechne = |b: &Book| {
            let leer = a.angaben(&b.regenwasser).is_empty();
            (!leer).then(|| auswerten_mit(&p.doc, b, a)).transpose()
        };
        let alt = rechne(&p.book).ok().flatten();
        let neu = match rechne(&w.book) {
            Ok(neu) => neu,
            Err(e) => {
                v.unsicher
                    .push(format!("{} · Noch kein Ergebnis: {e}", a.name()));
                continue;
            }
        };
        let wert = |x: &Option<Bilanz>, bezug: &str| x.as_ref()?.wert(bezug);
        for &(bezug, name, einheit) in ergebnisse(a) {
            let titel = format!("{} · {name}", a.name());
            let werte = (wert(&alt, bezug), wert(&neu, bezug));
            ergebnis(&mut v, &titel, werte, einheit);
        }
        folgen(
            &mut v,
            a.name(),
            alt.as_ref().map(|x| x.meldungen.as_slice()),
            neu.as_ref().map(|x| x.meldungen.as_slice()),
        );
    }
    herkunft(&mut v, &angabe.quellen());
    Ok(v)
}

fn ausfuehren(p: &mut Plan, text: &str) -> R<String> {
    let vorgang = Auftrag::aus_json(text)?.vorgang(&p.book)?;
    p.regenwasser_setzen(&[vorgang])
}
