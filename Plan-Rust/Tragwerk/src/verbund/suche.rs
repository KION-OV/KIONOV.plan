//! STR-07 · Kleinste ausreichende Dübelzahl eines Verbundträgers. Profil,
//! Platte und Lastanteile bleiben, weil sie den Gebäudelauf bestimmen.
use super::{Eingabe, System, R};
use crate::{
    bemessung::stahl::{kleinster, Auswahl, Befund},
    fem::{Lauf, Netz},
};
use serde_json::{json, Value};

/// Anfang der Hinweise, die der Nachweis bei fehlender Bestätigung gibt.
const BESTAETIGUNG: [&str; 4] = [
    "Nationale Werte und Geltung",
    "Seitliche Halterung, Auflager",
    "Schweißung, Abheben",
    "Lastabgrenzung, Baufolge",
];

pub(crate) struct Suche {
    pub jetzt: u32,
    pub auswahl: Auswahl<u32>,
}
pub(crate) fn hat(e: &Eingabe, id: &str) -> bool {
    e.traeger.iter().any(|x| x.id == id)
}
pub(crate) fn suchen(
    e: &Eingabe,
    s: &System,
    id: &str,
    run: &str,
    m: &Netz,
    l: &Lauf,
) -> R<Suche> {
    let mut kopf = e.clone();
    kopf.traeger.retain(|x| x.id == id);
    let v = kopf.traeger.first().ok_or("Verbundträger fehlt.")?.clone();
    let rechnen = |n: u32| -> R<(Eingabe, Value)> {
        let mut e = kopf.clone();
        let mut v = v.clone();
        v.je_haelfte = n;
        v.stand = v.key(&e, run);
        e.traeger = vec![v.clone()];
        let r = v.rechnen(&e, s, run, Some((m, l)))?;
        Ok((e, r))
    };
    // Über die volle Verdübelung hinaus wächst die Tragfähigkeit nicht.
    let voll = rechnen(v.je_haelfte)?.1["studs"]["fullRequired"]
        .as_f64()
        .filter(|x| x.is_finite() && (1. ..=1000.).contains(x))
        .ok_or("Die volle Verdübelung liegt außerhalb des Rechenbereichs.")? as u32;
    // Der Nachweis nennt alle Dübel einer Trägerhälfte, gesucht wird je Reihe.
    let voll = voll.div_ceil(v.reihen.max(1));
    let mut zahlen: Vec<u32> = (2..=voll.max(2)).collect();
    if v.je_haelfte > voll {
        zahlen.push(v.je_haelfte);
    }
    let auswahl = kleinster(
        zahlen,
        |n| format!("{n} Dübel je Trägerhälfte"),
        |&n| {
            let (e, r) = rechnen(n)?;
            let mut b = Befund::default();
            for c in r["cases"].as_array().into_iter().flatten() {
                b.merke(
                    c["ratio"].as_f64().unwrap_or(f64::NAN),
                    c["case"].as_str().unwrap_or("–"),
                    if c["kind"] == "ULS_STR" {
                        "Verbundquerschnitt · Biegung und Querkraft"
                    } else {
                        "Gebrauchstauglichkeit · Verformung, Spannung und Risse"
                    },
                );
            }
            // Dazu zählen auch Dübelabstände, Schubfugen und der Bauzustand,
            // die der Nachweis nur als erfüllt oder nicht erfüllt ausweist.
            // Eine fehlende Bestätigung ist dagegen eine offene Angabe.
            for x in r["issues"].as_array().into_iter().flatten() {
                let x = x.as_str().unwrap_or("Bedingung nicht erfüllt.").to_owned();
                if BESTAETIGUNG.iter().any(|a| x.starts_with(a)) {
                    b.offen.insert(x);
                } else {
                    b.verletzt.insert(x);
                }
            }
            Ok((json!(e), b))
        },
    );
    Ok(Suche {
        jetzt: v.je_haelfte,
        auswahl,
    })
}
