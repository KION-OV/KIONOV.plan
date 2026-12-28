//! BIM-27 · Mehrere gleichartige Türen oder Fenster in einem Auftrag. Alle
//! Öffnungen werden gemeinsam geprüft und stehen als ein Schritt im Verlauf.
//! Eigenschaften, Rechtsklickmenü, KI-Agent und die Referenzgebäude senden
//! denselben Auftrag.
//!
//! Die Reihe ist nur die Eingabe. Danach ist jede Öffnung ein eigenes Bauteil
//! und lässt sich einzeln ändern. Sollmaße vorhandener Öffnungen bearbeitet
//! weiterhin die Öffnungsserie.
use super::auftrag::{ausstattung, endlich, oeffnung};
use super::{
    anschlag, anschlag_setzen, aussenseite_aus, bauarten, kennung, komma, pruefe, vorlage, Ausstattung, Oeffnungen,
    Richtung, Seite, Verschattung, R,
};
use crate::agent::fachauftraege::{liste, rund, variante, zeile, Fachauftrag, Ruecknahme, Vorschau};
use crate::app::Plan;
use crate::detail::Book;
use crate::kern::{Doc, Item, Kind, Op, Pt};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;

/// Größte Zahl der Öffnungen in einem Auftrag.
pub(crate) const HOECHSTENS: usize = 1000;

fn eins() -> usize {
    1
}

/// Gleichmäßig verteilte Öffnungen in einer Wand des aktiven Geschosses.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Abschnitt {
    pub wand: u32,
    /// Mitte der ersten Öffnung ab Wandanfang in m.
    pub erste: f64,
    /// Achsabstand in m, negativ in Richtung Wandanfang.
    #[serde(default)]
    pub abstand: f64,
    #[serde(default = "eins")]
    pub anzahl: usize,
}

/// Entweder nennt `bauart` eine hinterlegte Bauart oder `wie` eine vorhandene
/// Öffnung als Vorbild. Fehlende Maße kommen von dort.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Reihe {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bauart: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wie: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub breite: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hoehe: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bruestung: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub band: Option<Seite>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub richtung: Option<Richtung>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verschattung: Option<Verschattung>,
    pub abschnitte: Vec<Abschnitt>,
}

/// Was alle Öffnungen der Reihe gemeinsam haben.
struct Muster {
    kind: Kind,
    /// Breite, Höhe, Brüstung.
    masse: [f64; 3],
    a: Ausstattung,
    /// Ohne eigene Ausstattung bleibt auch die Kopie einfach.
    eigene: bool,
    band: Option<Seite>,
    richtung: Option<Richtung>,
    /// Wand des Vorbilds. Dort gilt dessen Außenseite weiter.
    wand: Option<u32>,
    titel: String,
}

/// Ergebnis der Prüfung, bevor sich im Projekt etwas ändert.
pub(crate) struct Ergebnis {
    pub doc: Doc,
    pub oeffnungen: Oeffnungen,
    pub neu: Vec<u32>,
    pub text: String,
}

/// Art in Einzahl oder Mehrzahl, etwa „30 Fenster“.
fn anzahl(n: usize, kind: Kind) -> String {
    let art = match (kind, n) {
        (Kind::Door, 1) => "Tür",
        (Kind::Door, _) => "Türen",
        _ => "Fenster",
    };
    format!("{n} {art}")
}

impl Reihe {
    /// Wiederholt eine vorhandene Öffnung in ihrer Wand.
    pub fn fortsetzen(doc: &Doc, id: u32, abstand: f64, anzahl: usize, zum_anfang: bool) -> R<Self> {
        let (item, wand) = oeffnung(doc, id)?;
        let mitte = ((item.a + item.b) * 0.5).dist(wand.a);
        let abstand = if zum_anfang { -abstand } else { abstand };
        Ok(Self {
            wie: Some(id),
            abschnitte: vec![Abschnitt { wand: wand.id, erste: mitte + abstand, abstand, anzahl }],
            ..Self::default()
        })
    }
    /// Wie viele weitere Öffnungen bis zum Wandende oder Wandanfang passen.
    pub fn platz(item: &Item, wand: &Item, abstand: f64, zum_anfang: bool) -> usize {
        if !abstand.is_finite() || abstand < 0.01 {
            return 0;
        }
        let mitte = ((item.a + item.b) * 0.5).dist(wand.a);
        let bis = if zum_anfang { mitte } else { wand.a.dist(wand.b) - mitte };
        let frei = bis - item.a.dist(item.b) * 0.5;
        ((frei / abstand + 1e-6).floor().max(0.) as usize).min(HOECHSTENS)
    }

    fn muster(&self, doc: &Doc, alt: &Oeffnungen) -> R<Muster> {
        match (&self.bauart, self.wie) {
            (Some(b), None) => {
                let v = vorlage(b).ok_or_else(|| format!("Bauart „{b}“ unbekannt."))?;
                Ok(Muster {
                    kind: v.kind,
                    masse: v.masse,
                    a: v.ausstattung(),
                    eigene: true,
                    band: None,
                    richtung: None,
                    wand: None,
                    titel: v.titel.to_owned(),
                })
            }
            (None, Some(id)) => {
                let (item, wand) = oeffnung(doc, id)?;
                let a = ausstattung(doc, alt, item, wand);
                let (band, richtung) = anschlag(item, wand, &a);
                Ok(Muster {
                    kind: item.kind,
                    masse: [item.a.dist(item.b), item.height, item.sill],
                    a,
                    eigene: alt.zu(id).is_some(),
                    band: Some(band),
                    richtung: Some(richtung),
                    wand: Some(wand.id),
                    titel: format!("wie {}", kennung(item)),
                })
            }
            _ => Err("Entweder eine Bauart oder eine vorhandene Öffnung als Vorbild nennen.".into()),
        }
    }

    /// Reine Fachoperation ohne Seiteneffekt für das aktive Geschoss.
    pub fn anwenden(&self, doc: &Doc, book: &Book, linked: bool) -> R<Ergebnis> {
        let mut m = self.muster(doc, &book.oeffnungen)?;
        for (wert, name, ziel) in [
            (self.breite, "Die Breite", 0),
            (self.hoehe, "Die Höhe", 1),
            (self.bruestung, "Die Brüstung", 2),
        ] {
            endlich(wert, name)?;
            m.masse[ziel] = wert.unwrap_or(m.masse[ziel]);
        }
        if self.verschattung.is_some() {
            m.a.verschattung = self.verschattung;
            m.eigene = true;
        }
        let gesamt = self.abschnitte.iter().fold(0usize, |n, x| n.saturating_add(x.anzahl));
        if gesamt == 0 {
            return Err("Die Reihe enthält keine Öffnung.".into());
        }
        if gesamt > HOECHSTENS {
            return Err(format!("Höchstens {HOECHSTENS} Öffnungen in einem Auftrag setzen."));
        }
        let [breite, hoehe, bruestung] = m.masse;
        let band = self.band.or(m.band);
        let richtung = self.richtung.or(m.richtung);
        // Freie Nummern über alle Geschosse, damit die Ausstattung ihrer
        // Öffnung sicher zugeordnet bleibt.
        let ebenen = book.house.iter().flat_map(|h| h.levels.iter().flat_map(|l| l.plan.items.iter()));
        let mut id = doc.items.iter().chain(ebenen).map(|i| i.id).max().unwrap_or(0);
        let raeume = crate::raeume::mit_oeffnung(doc, None, 0);
        let mut ops = Vec::with_capacity(gesamt);
        let mut neue: Vec<(u32, Ausstattung)> = Vec::with_capacity(gesamt);
        for x in &self.abschnitte {
            let w = doc
                .items
                .iter()
                .find(|w| w.id == x.wand && w.kind == Kind::Wall)
                .ok_or_else(|| format!("Im aktiven Geschoss gibt es keine Wand {}.", x.wand))?;
            if x.anzahl > 1 && (!x.abstand.is_finite() || x.abstand.abs() < breite) {
                return Err(format!(
                    "Wand {}: Der Achsabstand muss mindestens der Breite von {} m entsprechen.",
                    w.id,
                    komma(breite, 3)
                ));
            }
            let l = w.a.dist(w.b);
            let u = Pt::new((w.b.x - w.a.x) / l, (w.b.y - w.a.y) / l);
            for n in 0..x.anzahl {
                let wo = |e: String| format!("Wand {}, {}. Öffnung: {e} Keine Änderung.", w.id, n + 1);
                let mitte = x.erste + x.abstand * n as f64;
                if !mitte.is_finite() || !(0. ..=l).contains(&mitte) {
                    return Err(wo(format!("Die Mitte liegt nicht zwischen 0 und {} m ab Wandanfang.", komma(l, 3))));
                }
                let ort = w.a + u * mitte;
                let mut item = crate::kern::opening(doc, w.id, ort, m.kind, breite).map_err(wo)?;
                item.height = hoehe;
                item.sill = bruestung;
                let mut a = m.a.clone();
                if m.wand != Some(w.id) {
                    a.aussen = aussenseite_aus(&raeume, w, ort);
                }
                anschlag_setzen(&mut item, w, &mut a, band, richtung);
                id = id.checked_add(1).ok_or("Keine freie Kennung verfügbar.")?;
                item.id = id;
                ops.push(Op::Add { item });
                neue.push((id, a));
            }
        }
        let d = crate::anschluss::apply(doc, &ops, linked).map_err(|e| format!("{e} Keine Änderung."))?;
        let bauteile: HashMap<u32, &Item> = d.items.iter().map(|i| (i.id, i)).collect();
        let mut oeffnungen = book.oeffnungen.clone();
        let mut neu = Vec::with_capacity(gesamt);
        for (id, a) in neue {
            let item = bauteile.get(&id).ok_or("Eine Öffnung ließ sich nicht anlegen.")?;
            let wand = bauteile.get(&item.host).ok_or("Eine Bezugswand fehlt.")?;
            if m.eigene {
                pruefe(item, wand, &a).map_err(|e| format!("{e} Keine Änderung."))?;
                oeffnungen.0.insert(id, a);
            }
            neu.push(id);
        }
        let text = format!("{} gesetzt · {}", anzahl(gesamt, m.kind), m.titel);
        Ok(Ergebnis { doc: d, oeffnungen, neu, text })
    }

    /// Übernimmt die ganze Reihe als einen zurücknehmbaren Schritt.
    pub fn ausfuehren(&self, p: &mut Plan) -> R<String> {
        if p.proposal.is_some() {
            return Err("Bitte zuerst den offenen Vorschlag abschließen.".into());
        }
        let e = self.anwenden(&p.doc, &p.book, p.linked)?;
        let d = p.checked_plan(e.doc)?;
        let mut book = p.book.clone();
        book.oeffnungen = e.oeffnungen;
        book.sync(&d);
        // Wandform (BIM-10): Wandkopf und schräge Laibung an jeder neuen Öffnung.
        {
            let bauteile: HashMap<u32, &Item> = d.items.iter().map(|i| (i.id, i)).collect();
            for id in &e.neu {
                let Some(item) = bauteile.get(id) else { continue };
                if let (Some(a), Some(wand)) = (book.oeffnungen.zu(*id), bauteile.get(&item.host)) {
                    super::wandform::pruefe(&d, &book, item, wand, a)?;
                }
            }
        }
        p.commit_floor_drawing(d, book, p.book.index(), None)?;
        p.note(format!("{}. Strg+Z nimmt sie gemeinsam zurück.", e.text), false);
        Ok(e.text)
    }
}

// --- KI-Agent --------------------------------------------------------------

/// Fachteil der Antwort. Die Reihe trägt zusätzlich nur den Namen des Vorgangs.
#[derive(Deserialize)]
#[serde(rename_all = "snake_case", tag = "auftrag")]
enum Fachteil {
    Reihe(Reihe),
}
fn lesen(text: &str) -> R<Reihe> {
    let Fachteil::Reihe(r) =
        serde_json::from_str(text).map_err(|e| format!("Auftrag für eine Öffnungsreihe unlesbar: {e}"))?;
    Ok(r)
}

pub(crate) static REIHENAUFTRAG: Fachauftrag = Fachauftrag {
    name: "oeffnungsreihe",
    titel: "Fenster- und Türreihen",
    beschreibung: "Viele gleichartige Fenster oder Türen gleichmäßig in eine oder mehrere Wände des aktiven Geschosses setzen. Die ganze Reihe ist ein Schritt.",
    anleitung: "Fachauftrag Öffnungsreihe für das aktive Geschoss. Alle Maße in Metern. „abschnitte“ verteilt die Öffnungen: „wand“ ist die Nummer aus „waende“, „erste“ die Mitte der ersten Öffnung ab Wandanfang „von“, „abstand“ der Achsabstand zur nächsten und „anzahl“ die Zahl der Öffnungen. Alle Öffnungen liegen vollständig in der Wand und überlappen sich nicht, auch nicht mit vorhandenen aus „oeffnungen“ mit Nummer, Mitte und Breite. Nenne entweder „bauart“ aus „bauarten“ oder mit „wie“ die Nummer einer vorhandenen Öffnung als Vorbild, nie beides. „breite“, „hoehe“ und „bruestung“ sind Rohbaumaße. Ohne Angabe gelten die Maße der Bauart oder des Vorbilds, nenne das unter „unsicherheiten“. „band“ ist links oder rechts, „richtung“ innen oder aussen. Fehlt die Lage oder die Anzahl, frage nach. Einzelne vorhandene Öffnungen ändert dieser Auftrag nicht. Keine Aussage zu Belichtung, Brandschutz oder Freigaben.",
    schema,
    auszug,
    vorschau,
    ausfuehren: |p, text| lesen(text)?.ausfuehren(p),
    stand: None,
    ruecknahme: Ruecknahme::Verlauf,
};

fn schema() -> Value {
    let (zahl, nr) = (json!({"type": "number"}), json!({"type": "integer"}));
    let abschnitt = json!({"type": "object", "additionalProperties": false,
        "required": ["wand", "erste", "abstand", "anzahl"],
        "properties": {"wand": nr, "erste": zahl, "abstand": zahl, "anzahl": nr}});
    json!({"anyOf": [variante("auftrag", "reihe", &["abschnitte"], json!({
        "bauart": {"type": "string"}, "wie": nr, "breite": zahl, "hoehe": zahl, "bruestung": zahl,
        "band": {"type": "string", "enum": ["links", "rechts"]},
        "richtung": {"type": "string", "enum": ["innen", "aussen"]},
        "abschnitte": {"type": "array", "items": abschnitt},
    }))]})
}

/// Wände des aktiven Geschosses mit ihren Öffnungen und die Bauarten.
fn auszug(p: &Plan) -> R<Value> {
    let d = &p.doc;
    let waende = d.items.iter().filter(|w| w.kind == Kind::Wall).map(|w| {
        let oeffnungen: Vec<Value> = d
            .items
            .iter()
            .filter(|i| i.host == w.id && i.kind.is_opening())
            .map(|i| json!([i.id, rund(((i.a + i.b) * 0.5).dist(w.a)), rund(i.a.dist(i.b))]))
            .collect();
        json!({"nr": w.id, "von": [rund(w.a.x), rund(w.a.y)], "bis": [rund(w.b.x), rund(w.b.y)],
            "laenge": rund(w.a.dist(w.b)), "hoehe": rund(w.height), "oeffnungen": oeffnungen})
    });
    let waende: Vec<Value> = waende.collect();
    if waende.is_empty() {
        return Err("Im aktiven Geschoss gibt es noch keine Wand.".into());
    }
    let arten = bauarten(Kind::Window).into_iter().chain(bauarten(Kind::Door));
    let arten = arten.map(|v| json!({"bauart": v.id, "name": v.titel, "masse": v.masse}));
    Ok(json!({
        "geschoss": p.book.level_name(p.book.index()),
        "waende": liste(waende, 2300),
        "bauarten": liste(arten, 1400),
    }))
}

fn vorschau(p: &Plan, text: &str) -> R<Vorschau> {
    let r = lesen(text)?;
    let e = r.anwenden(&p.doc, &p.book, p.linked)?;
    let mut v = Vorschau::default();
    // Die Kennungen sind in der Reihenfolge der Abschnitte vergeben.
    let mut neu = e.neu.iter();
    for x in r.abschnitte.iter().filter(|x| x.anzahl > 0) {
        let erste = neu.next().and_then(|id| e.doc.items.iter().find(|i| i.id == *id));
        if x.anzahl > 1 {
            neu.nth(x.anzahl - 2);
        }
        let item = erste.ok_or("Eine Öffnung ließ sich nicht anlegen.")?;
        let titel = format!("Wand {}", x.wand);
        let lage = if x.anzahl == 1 {
            format!("Mitte bei {} m", komma(x.erste, 2))
        } else {
            let letzte = x.erste + x.abstand * (x.anzahl - 1) as f64;
            let (von, bis) = (x.erste.min(letzte), x.erste.max(letzte));
            format!("Mitten von {} bis {} m, Achsabstand {} m", komma(von, 2), komma(bis, 2), komma(x.abstand.abs(), 2))
        };
        let inhalt = format!(
            "{} {} × {} m, Brüstung {} m · {lage}",
            anzahl(x.anzahl, item.kind),
            komma(item.a.dist(item.b), 2),
            komma(item.height, 2),
            komma(item.sill, 2)
        );
        if !v.betroffen.contains(&titel) {
            v.betroffen.push(titel.clone());
        }
        v.aenderungen.push(zeile(titel, None, Some(inhalt)));
    }
    if r.breite.is_none() || r.hoehe.is_none() || r.bruestung.is_none() {
        let woher = if r.wie.is_some() { "dem Vorbild" } else { "der Bauart" };
        v.unsicher.push(format!("Nicht genannte Maße kommen aus {woher}."));
    }
    Ok(v)
}
