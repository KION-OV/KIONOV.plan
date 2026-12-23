//! KI-10 · Eintrag der BCF-Aufgaben ins Verzeichnis der Fachaufträge.
//! Ausgeführt wird die unveränderte [`Aenderung`] über `Paket::anwenden`.
//! Das Paket liegt außerhalb des Projekts, deshalb führt der Bereich eigene
//! Schritte und nimmt sie selbst zurück.
use super::*;
use crate::agent::fachauftraege::{liste, variante, zeile, Fachauftrag, Ruecknahme, Vorschau};
use crate::bcf::paket::{anzeige, NeuesThema};
use serde::Deserialize;
use serde_json::{json, Value};

type R<T> = Result<T, String>;

const OHNE_PAKET: &str = "Zuerst unter „BCF-Aufgaben“ ein Paket öffnen.";
/// Längste Beschreibung des gewählten Themas im Auszug, in Zeichen.
const BESCHREIBUNG: usize = 600;

pub(crate) static FACHAUFTRAG: Fachauftrag = Fachauftrag {
    name: "bcf_aufgaben",
    titel: "BCF-Aufgaben",
    beschreibung: "Im geöffneten BCF-Paket den Status eines Themas ändern, einen Kommentar ergänzen oder ein neues Thema anlegen.",
    anleitung: "Fachauftrag BCF-Aufgaben. „thema“ ist die Kennung aus „daten“. „status“ muss einer der „statuswerte“ sein. Setze ein Thema nur auf erledigt, wenn der Auftrag das ausdrücklich sagt. „kommentar“ enthält nur, was der Auftrag hergibt. „thema“ legt eine neue Aufgabe an, mit „mit_auswahl“ true gehört das im Plan gewählte Bauteil dazu.",
    schema,
    auszug,
    vorschau,
    ausfuehren,
    stand: Some(paketstand),
    ruecknahme: Ruecknahme::Eigen(zurueck),
};

/// Auftrag des Agenten. Kennungen von Projekt, Modell und Bauteil sowie Name
/// und Zeit setzt das Programm.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(tag = "aenderung", rename_all = "snake_case", deny_unknown_fields)]
enum Eingabe {
    Status {
        thema: String,
        status: String,
    },
    Kommentar {
        thema: String,
        text: String,
    },
    Thema {
        titel: String,
        beschreibung: String,
        #[serde(default)]
        mit_auswahl: bool,
    },
}

fn schema() -> Value {
    let text = json!({"type": "string"});
    let v =
        |wert: &str, noetig: &[&str], felder: Value| variante("aenderung", wert, noetig, felder);
    json!({"anyOf": [
        v("status", &["thema", "status"], json!({"thema": text, "status": text})),
        v("kommentar", &["thema", "text"], json!({"thema": text, "text": text})),
        v("thema", &["titel", "beschreibung"], json!({"titel": text, "beschreibung": text,
            "mit_auswahl": {"type": "boolean"}})),
    ]})
}

fn paket(p: &Plan) -> R<&Paket> {
    p.bcf.paket.as_ref().ok_or_else(|| OHNE_PAKET.to_owned())
}

/// Themen mit Titel und Status, vom gewählten auch die Beschreibung. Namen,
/// Kommentare, Bilder und Dateinamen bleiben auf dem Rechner.
fn auszug(p: &Plan) -> R<Value> {
    let paket = paket(p)?;
    let themen = paket
        .themen()
        .iter()
        .map(|t| json!({"thema": t.guid(), "titel": t.titel(), "status": t.status()}));
    let gewaehlt = paket.themen().iter().find(|t| t.guid() == p.bcf.thema);
    let gewaehlt = gewaehlt.map(|t| {
        let text: String = t.beschreibung().chars().take(BESCHREIBUNG).collect();
        json!({"thema": t.guid(), "beschreibung": text})
    });
    Ok(json!({
        "themen": liste(themen, 2000),
        "gewaehlt": gewaehlt,
        "statuswerte": liste(paket.statuswerte().into_iter().map(Value::from), 600),
        "bauteil_gewaehlt": p.bcf_auswahl().is_some(),
    }))
}

/// Inhalt des geöffneten Pakets und seine offenen Schritte.
fn paketstand(p: &Plan) -> R<String> {
    let Some(paket) = &p.bcf.paket else {
        return Ok(String::new());
    };
    let mut teile = vec![p.bcf.datei.clone()];
    for t in paket.themen() {
        teile.push(format!("{} {} {}", t.guid(), t.status(), t.titel()));
        teile.push(t.beschreibung());
        for k in t.kommentare(paket.version) {
            teile.push(format!("{} {}", k.zeit, k.text));
        }
    }
    teile.extend(p.bcf.schritte.iter().map(|(_, zeile)| zeile.clone()));
    crate::folgen::checksum(&teile)
}

fn lesen(p: &Plan, text: &str) -> R<Aenderung> {
    let e: Eingabe =
        serde_json::from_str(text).map_err(|e| format!("BCF-Auftrag unlesbar: {e}"))?;
    Ok(match e {
        Eingabe::Status { thema, status } => Aenderung::Status { thema, status },
        Eingabe::Kommentar { thema, text } => Aenderung::Kommentar {
            thema,
            text,
            blickpunkt: None,
        },
        Eingabe::Thema {
            titel,
            beschreibung,
            mit_auswahl,
        } => {
            let u = p.bcf_umfeld();
            if mit_auswahl && (u.auswahl.is_none() || u.kamera.is_none()) {
                return Err("Für den Bauteilbezug zuerst ein Bauteil im Plan wählen.".into());
            }
            let objekte = u.auswahl.iter().map(|(guid, _)| guid.clone());
            Aenderung::Thema(NeuesThema {
                titel,
                beschreibung,
                objekte: objekte.filter(|_| mit_auswahl).collect(),
                kamera: u.kamera.filter(|_| mit_auswahl),
                modell: u.modell,
                projekt: u.projekt,
            })
        }
    })
}

/// Der Vermerk im Paket zeigt, dass der Agent beteiligt war.
fn wer(p: &Plan) -> String {
    format!("{} · KI-Agent", p.bcf_umfeld().wer)
}

fn vorschau(p: &Plan, text: &str) -> R<Vorschau> {
    let a = lesen(p, text)?;
    let vorher = paket(p)?;
    let mut probe = vorher.clone();
    let urheber = Urheber {
        name: wer(p),
        zeit: bcf_utc(),
    };
    probe.anwenden(&a, &urheber)?;
    let finde = |paket: &Paket, guid: &str| {
        paket
            .themen()
            .iter()
            .find(|t| t.guid().eq_ignore_ascii_case(guid))
            .cloned()
    };
    let mut v = Vorschau::default();
    if let Aenderung::Status { thema, status } = &a {
        let alt = finde(vorher, thema).ok_or("Das Thema fehlt im Paket.")?;
        v.betroffen.push(alt.titel());
        let teile: BTreeSet<&String> = alt.blicke().iter().flat_map(|b| &b.objekte).collect();
        if !teile.is_empty() {
            v.betroffen
                .push(format!("{} Bauteile im Thema", teile.len()));
        }
        v.aenderungen.push(zeile(
            format!("Status {}", alt.titel()),
            Some(anzeige(alt.status()).to_owned()),
            Some(anzeige(status.trim()).to_owned()),
        ));
    }
    if let Aenderung::Kommentar { thema, text, .. } = &a {
        let alt = finde(vorher, thema).ok_or("Das Thema fehlt im Paket.")?;
        v.betroffen.push(alt.titel());
        v.aenderungen.push(zeile(
            format!("Kommentar zu {}", alt.titel()),
            None,
            Some(text.trim().to_owned()),
        ));
    }
    if let Aenderung::Thema(n) = &a {
        v.betroffen.push(n.titel.trim().to_owned());
        v.betroffen.extend(
            p.bcf_auswahl()
                .filter(|_| !n.objekte.is_empty())
                .map(|(_, name)| name),
        );
        v.aenderungen.push(zeile(
            format!("Neues Thema {}", n.titel.trim()),
            None,
            Some(n.beschreibung.trim().to_owned()),
        ));
        if n.objekte.is_empty() {
            v.unsicher
                .push("Das neue Thema hat keinen Bauteilbezug.".into());
        }
    }
    v.unsicher
        .push("Die Änderung steht nur im geöffneten Paket, bis du es speicherst.".into());
    Ok(v)
}

fn ausfuehren(p: &mut Plan, text: &str) -> R<String> {
    let a = lesen(p, text)?;
    paket(p)?;
    let wer = wer(p);
    if !p.bcf.aendern(&a, &wer) {
        return Err(std::mem::take(&mut p.bcf.fehler));
    }
    // Wie im Bereich selbst: Bezüge und Bild des Themas neu bestimmen.
    p.bcf.orte = None;
    let zeile = p.bcf.schritte.last().map(|(_, zeile)| zeile.clone());
    Ok(zeile.unwrap_or_default())
}

fn zurueck(p: &mut Plan) -> R<()> {
    if p.bcf.schritte.is_empty() {
        return Err("Im BCF-Paket gibt es keinen Schritt zum Zurücknehmen.".into());
    }
    p.bcf.zuruecknehmen();
    Ok(())
}

#[cfg(test)]
mod pruefung {
    use super::*;
    use crate::agent::fachauftraege::probe::{self, Fall};
    use crate::bcf::tests::fremd;

    const A: &str = "11111111-1111-4111-8111-111111111111";

    fn plan() -> Box<Plan> {
        let mut p = Box::new(Plan::new(&Context::default()));
        p.sample_house();
        p.bcf
            .laden("Probe.bcfzip".into(), fremd(Version::V21))
            .unwrap();
        p
    }
    fn status(thema: &str) -> Value {
        json!({"aenderung": "status", "thema": thema, "status": "Closed"})
    }

    #[test]
    fn agentenauftrag_von_der_antwort_bis_zur_ruecknahme() {
        let mut p = plan();
        let v = probe::ablauf(
            &mut p,
            &Fall {
                fach: &FACHAUFTRAG,
                gut: status(A),
                unbekannt: status("99999999-9999-4999-8999-999999999999"),
                stand: |p| p.bcf.paket.as_ref().unwrap().schreiben().unwrap(),
            },
        );
        assert_eq!(v.betroffen[0], "Türlaibung & Wand abstimmen");
        assert_eq!(v.aenderungen[0].vorher.as_deref(), Some("Offen"));
        assert_eq!(v.aenderungen[0].nachher.as_deref(), Some("Erledigt"));
        assert!(!p.bcf.pending(), "Nach der Rücknahme ist nichts offen");
    }

    #[test]
    fn geaendertes_paket_ist_ein_neuer_stand_und_der_auszug_nennt_niemanden() {
        let mut p = plan();
        let vorher = paketstand(&p).unwrap();
        let k =
            |text: &str| json!({"aenderung": "kommentar", "thema": A, "text": text}).to_string();
        ausfuehren(&mut p, &k("Laibung geprüft")).unwrap();
        assert_ne!(paketstand(&p).unwrap(), vorher);
        zurueck(&mut p).unwrap();
        assert_eq!(paketstand(&p).unwrap(), vorher);

        let text = auszug(&p).unwrap().to_string();
        for t in p.bcf.paket.as_ref().unwrap().themen() {
            assert!(t.autor().is_empty() || !text.contains(&t.autor()));
        }
        assert!(!text.contains("Probe.bcfzip"));
        p.bcf = Default::default();
        assert_eq!(auszug(&p).unwrap_err(), OHNE_PAKET);
        assert_eq!(vorschau(&p, &status(A).to_string()).unwrap_err(), OHNE_PAKET);
    }
}
