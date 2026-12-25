//! KI-10 · Blockangaben in einem Fachauftrag des Agenten, gemeinsam für
//! Warmwasser, Zirkulation, Schmutzwasser, Rückhaltung und Versickerung.
//!
//! Die Vorgänge ersetzen einen Block immer ganz. Der Agent nennt nur, was sich
//! ändert. [`Angaben::ergaenzen`] führt beides zusammen, danach läuft derselbe
//! Vorgang wie aus der Bedienung. Was der Auftrag nicht nennt, bleibt stehen
//! und erscheint in keiner Zeile der Vorschau.
use super::*;
use crate::agent::fachauftraege::{zeile, Vorschau};
use serde_json::{json, Map, Value};

/// Offene Angaben und Prüfpunkte, die einzeln in der Vorschau stehen.
const EINZELN: usize = 6;

/// Quelle, wie sie der Agent nennt. Was fehlt, bleibt leer und wird gemeldet.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Beleg {
    titel: String,
    stand: String,
    fundstelle: String,
}
impl Beleg {
    fn quelle(&self) -> Quelle {
        Quelle {
            titel: self.titel.clone(),
            stand: self.stand.clone(),
            fundstelle: self.fundstelle.clone(),
        }
    }
}
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Wert {
    feld: String,
    wert: Option<f64>,
    quelle: Option<Beleg>,
}
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Wahl {
    feld: String,
    wert: Option<String>,
}
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Listenzeile {
    name: String,
    werte: BTreeMap<String, Option<f64>>,
    quelle: Option<Beleg>,
}

/// Geänderte Angaben eines Blocks, wie sie der Agent nennt.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Angaben {
    werte: Vec<Wert>,
    wahl: Vec<Wahl>,
    /// Ersetzt die ganze Liste.
    zeilen: Option<Vec<Listenzeile>>,
    /// Ersetzt alle Bezüge.
    bezug: Option<Vec<String>>,
    /// Schlüssel von Werten und Auswahlen, die entfallen.
    entfernen: Vec<String>,
}

/// Mögliche Einträge einer Auswahl: Kennung und Name.
pub(crate) type Auswahl = (&'static str, Vec<(String, String)>);

/// Lesbare Namen zu den Kennungen eines Blocks.
#[derive(Clone, Debug, Default)]
pub(crate) struct Namen {
    pub wahl: Vec<Auswahl>,
    /// Alles, worauf sich der Block beziehen darf.
    pub bezug: Vec<(String, String)>,
}
/// Auswahl mit festen Einträgen.
pub(crate) fn auswahl(key: &'static str, eintraege: &[(&str, &str)]) -> Auswahl {
    let liste = eintraege.iter();
    let liste = liste.map(|(k, n)| (k.to_string(), n.to_string()));
    (key, liste.collect())
}

fn fehlt(was: &str, name: &str, teil: &str) -> String {
    format!("{was} · {name}: {teil} fehlt im Auftrag. Bitte ergänzen.")
}
fn beleg(q: &Option<Beleg>, was: &str, name: &str) -> R<Quelle> {
    q.as_ref()
        .map(Beleg::quelle)
        .filter(|q| !q.titel.trim().is_empty() && !q.stand.trim().is_empty())
        .ok_or_else(|| fehlt(was, name, "Die Quelle mit Titel und Stand"))
}

impl Angaben {
    /// Bestand mit den genannten Änderungen. Fehlt ein Wert oder seine Quelle,
    /// nennt der Fehler die Angabe. Ergänzt oder geschätzt wird nichts.
    pub fn ergaenzen(&self, alt: &Block, form: &Form, namen: &Namen, was: &str) -> R<Block> {
        let mut neu = alt.clone();
        let mut genannt = BTreeSet::new();
        let felder = self.werte.iter().map(|w| &w.feld);
        let felder = felder.chain(self.wahl.iter().map(|w| &w.feld));
        for k in felder.chain(&self.entfernen) {
            if !genannt.insert(k) {
                return Err(format!("{was} · {k} steht mehrfach im Auftrag."));
            }
        }
        for k in &self.entfernen {
            let wert = neu.angaben.remove(k).is_some();
            let wahl = neu.wahl.remove(k).is_some();
            if !wert && !wahl {
                return Err(format!("{was} · {k} ist nicht eingetragen."));
            }
        }
        for w in &self.werte {
            let f = form
                .feld(&w.feld)
                .ok_or_else(|| format!("{was} · Unbekannte Angabe {}.", w.feld))?;
            let name = beschriftung(f);
            let wert = w.wert.ok_or_else(|| fehlt(was, &name, "Der Wert"))?;
            let quelle = beleg(&w.quelle, was, &name)?;
            neu.angaben.insert(w.feld.clone(), Angabe { wert, quelle });
        }
        for w in &self.wahl {
            let (_, name) = form
                .wahl
                .iter()
                .find(|x| x.0 == w.feld)
                .ok_or_else(|| format!("{was} · Unbekannte Auswahl {}.", w.feld))?;
            let wert = w.wert.clone().filter(|t| !t.trim().is_empty());
            let wert = wert.ok_or_else(|| fehlt(was, name, "Die Angabe"))?;
            neu.wahl.insert(w.feld.clone(), wert);
        }
        if let Some(zeilen) = &self.zeilen {
            let mut posten = Vec::new();
            for z in zeilen {
                // Eine fehlende Spalte nennt danach die Prüfung des Blocks.
                let werte = z.werte.iter();
                let werte = werte.filter_map(|(k, v)| Some((k.clone(), (*v)?)));
                posten.push(Posten {
                    name: z.name.clone(),
                    werte: werte.collect(),
                    quelle: beleg(&z.quelle, was, &z.name)?,
                });
            }
            neu.posten = posten;
        }
        if let Some(bezug) = &self.bezug {
            for b in bezug {
                if !namen.bezug.iter().any(|n| n.0 == *b) {
                    return Err(format!("{was} · {}: {b} gibt es nicht.", form.bezug));
                }
            }
            neu.bezug = bezug.iter().cloned().collect();
        }
        neu.pruefe(form, was)?;
        if neu == *alt {
            return Err(format!("{was} · Der Auftrag ändert keine Angabe."));
        }
        Ok(neu)
    }
    /// Alle Quellen, die der Auftrag mitbringt.
    pub fn quellen(&self) -> Vec<String> {
        let werte = self.werte.iter().filter_map(|w| w.quelle.as_ref());
        let zeilen = self.zeilen.iter().flatten();
        let zeilen = zeilen.filter_map(|z| z.quelle.as_ref());
        let alle: BTreeSet<String> = werte.chain(zeilen).map(|q| q.quelle().kurz()).collect();
        alle.into_iter().collect()
    }
}

fn objekt(noetig: &[&str], felder: Value) -> Value {
    json!({"type": "object", "additionalProperties": false,
        "required": noetig, "properties": felder})
}
/// Schema von [`Angaben`] mit den Schlüsseln der Form.
pub(crate) fn schema(form: &Form) -> Value {
    let (zahl, text) = (json!({"type": "number"}), json!({"type": "string"}));
    let liste = |v: Value| json!({"type": "array", "items": v});
    let eine = |k: Vec<&str>| json!({"type": "string", "enum": k});
    let quelle = objekt(
        &["titel", "stand"],
        json!({"titel": text, "stand": text, "fundstelle": text}),
    );
    let feld = eine(form.felder.iter().map(|f| f.key).collect());
    let mut felder = Map::new();
    felder.insert(
        "werte".into(),
        liste(objekt(
            &["feld", "wert", "quelle"],
            json!({"feld": feld, "wert": zahl, "quelle": quelle}),
        )),
    );
    if !form.wahl.is_empty() {
        let feld = eine(form.wahl.iter().map(|w| w.0).collect());
        let wahl = objekt(&["feld", "wert"], json!({"feld": feld, "wert": text}));
        felder.insert("wahl".into(), liste(wahl));
    }
    if !form.spalten.is_empty() {
        let keys: Vec<&str> = form.spalten.iter().map(|f| f.key).collect();
        let mut spalten = Map::new();
        for k in &keys {
            spalten.insert(k.to_string(), zahl.clone());
        }
        let werte = objekt(&keys, Value::Object(spalten));
        let zeile = objekt(
            &["name", "werte", "quelle"],
            json!({"name": text, "werte": werte, "quelle": quelle}),
        );
        felder.insert("zeilen".into(), liste(zeile));
    }
    if !form.bezug.is_empty() {
        felder.insert("bezug".into(), liste(text.clone()));
    }
    felder.insert("entfernen".into(), liste(text));
    objekt(&[], Value::Object(felder))
}

/// Schlüssel mit Name und Einheit für das Sprachmodell. Sie stammen aus der
/// Form und stimmen deshalb immer mit der Bedienung überein.
pub(crate) fn felder(form: &Form) -> Value {
    let kennwerte = form.felder.iter().chain(form.spalten);
    let mut out: Vec<String> = kennwerte
        .map(|f| format!("{}: {}", f.key, beschriftung(f)))
        .collect();
    out.extend(form.wahl.iter().map(|(k, n)| format!("{k}: {n}")));
    json!(out)
}
/// Eingetragene Werte ohne Quellen und freie Texte. Beides bleibt auf dem
/// Rechner.
pub(crate) fn bestand(b: &Block) -> Value {
    let werte: BTreeMap<&String, f64> = b.angaben.iter().map(|(k, a)| (k, a.wert)).collect();
    let wahl: Vec<&String> = b.wahl.keys().collect();
    json!({"werte": werte, "wahl": wahl, "zeilen": b.posten.len(), "bezug": b.bezug})
}

/// Ein Eintrag im Projekt: Kennung zum Vergleichen, Titel und Inhalt.
pub(crate) type Eintrag = (String, String, String);

/// Zahl ohne Rundung, mit Dezimalkomma.
pub(crate) fn komma(v: f64) -> String {
    v.to_string().replace('.', ",")
}
fn mit_einheit(v: f64, f: &Kennfeld) -> String {
    match f.einheit {
        "1" => komma(v),
        e => format!("{} {e}", komma(v)),
    }
}
/// Alle Angaben eines Blocks einzeln, mit Einheit und Quelle.
pub(crate) fn eintraege(b: &Block, form: &Form, namen: &Namen, was: &str) -> Vec<Eintrag> {
    let eintrag = |key: String, titel: &str, text: String| {
        (format!("{was}/{key}"), format!("{was} · {titel}"), text)
    };
    let mut out = Vec::new();
    for f in form.felder {
        if let Some(a) = b.angaben.get(f.key) {
            let text = format!("{} · Quelle: {}", mit_einheit(a.wert, f), a.quelle.kurz());
            out.push(eintrag(format!("wert/{}", f.key), f.name, text));
        }
    }
    for &(key, name) in form.wahl {
        if let Some(t) = b.text(key) {
            let liste = namen.wahl.iter().find(|w| w.0 == key);
            let lesbar = liste.and_then(|w| w.1.iter().find(|e| e.0 == t));
            let text = lesbar.map_or(t, |e| e.1.as_str()).to_owned();
            out.push(eintrag(format!("wahl/{key}"), name, text));
        }
    }
    for (i, p) in b.posten.iter().enumerate() {
        let werte = form.spalten.iter().filter_map(|f| {
            let v = p.werte.get(f.key)?;
            Some(format!("{} {}", f.name, mit_einheit(*v, f)))
        });
        let werte: Vec<String> = werte.collect();
        let text = format!("{} · Quelle: {}", werte.join(", "), p.quelle.kurz());
        let titel = format!("{} {} · {}", form.liste, i + 1, p.name);
        out.push(eintrag(format!("zeile/{i:03}"), &titel, text));
    }
    if !b.bezug.is_empty() {
        let bezug = b.bezug.iter().map(|id| {
            let n = namen.bezug.iter().find(|n| n.0 == *id);
            n.map_or("nicht mehr vorhanden", |n| n.1.as_str())
        });
        let text = bezug.collect::<Vec<_>>().join(", ");
        out.push(eintrag("bezug".into(), form.bezug, text));
    }
    out
}

/// Eine Zeile je Eintrag, der sich ändert, dazukommt oder entfällt.
pub(crate) fn vergleiche(v: &mut Vorschau, alt: &[Eintrag], neu: &[Eintrag]) {
    let finde = |l: &[Eintrag], key: &str| l.iter().find(|e| e.0 == key).cloned();
    for (key, titel, text) in neu {
        let vorher = finde(alt, key);
        let gleich = vorher
            .as_ref()
            .is_some_and(|x| x.1 == *titel && x.2 == *text);
        if !gleich {
            v.aenderungen
                .push(zeile(titel, vorher.map(|x| x.2), Some(text.clone())));
        }
    }
    for (key, titel, text) in alt {
        if finde(neu, key).is_none() {
            v.aenderungen.push(zeile(titel, Some(text.clone()), None));
        }
    }
}

/// Wie viele Angaben fehlen und was zu prüfen ist, vorher und nachher. Offenes
/// steht mit Namen bei den Unsicherheiten.
pub(crate) fn folgen(
    v: &mut Vorschau,
    titel: &str,
    alt: Option<&[Meldung]>,
    neu: Option<&[Meldung]>,
) {
    if alt.is_none() && neu.is_none() {
        return;
    }
    let anzahl = |l: &[Meldung], s: Stufe| l.iter().filter(|m| m.stufe == s).count();
    let kurz = |l: Option<&[Meldung]>| match l {
        None => "nicht eingetragen".to_owned(),
        Some(l) => format!(
            "{} offen, {} zu prüfen",
            anzahl(l, Stufe::Offen),
            anzahl(l, Stufe::Warnung)
        ),
    };
    let folge = format!("Folge · {titel}");
    v.aenderungen
        .push(zeile(folge, Some(kurz(alt)), Some(kurz(neu))));
    let neu = neu.unwrap_or_default();
    for (stufe, was) in [(Stufe::Offen, "Noch offen"), (Stufe::Warnung, "Zu prüfen")] {
        for m in neu.iter().filter(|m| m.stufe == stufe).take(EINZELN) {
            v.unsicher.push(format!("{was}: {}", m.text));
        }
        let mehr = anzahl(neu, stufe).saturating_sub(EINZELN);
        if mehr > 0 {
            v.unsicher
                .push(format!("{titel} · {was}: {mehr} weitere Punkte."));
        }
    }
}
/// Zeile für ein Ergebnis, das sich durch den Auftrag ändert.
pub(crate) fn ergebnis(
    v: &mut Vorschau,
    titel: &str,
    (alt, neu): (Option<f64>, Option<f64>),
    einheit: &str,
) {
    let text = |x: Option<f64>| match x {
        Some(x) => crate::trinkwasser::nachweis::wert(x, einheit),
        None => "offen".to_owned(),
    };
    let (alt, neu) = (text(alt), text(neu));
    if alt != neu {
        let titel = format!("Folge · {titel}");
        v.aenderungen.push(zeile(titel, Some(alt), Some(neu)));
    }
}
/// Werte und Quellen stammen aus dem Auftrag. Ob sie stimmen, prüft ein Mensch.
pub(crate) fn herkunft(v: &mut Vorschau, quellen: &[String]) {
    let texte = quellen.iter();
    v.unsicher.extend(
        texte.map(|q| format!("Quelle „{q}“ stammt aus dem Auftrag. Bitte am Original prüfen.")),
    );
}
