//! STR-17 · Prüfung der vorgeschlagenen Eingaben: Feld, Wert, Einheit,
//! Bereich, Bauteil und Quelle. Was hier nicht vorgesehen ist, gibt es nicht.
use super::R;
use crate::{
    detail::Book,
    kern::{Doc, Item, Kind},
    stuetze::Teil as Stab,
    tragangaben::Ziel,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use tragwerk::ki::grenze;

pub(super) const MAX_VORSCHLAEGE: usize = 24;
const MAX_TEILE: usize = 40;
const MAX_TEXT: usize = 240;
/// Zulässiger Bereich in kN/m². Eine Eingabegrenze gegen Tippfehler und
/// verwechselte Einheiten, kein Normwert.
const AUFLAST: std::ops::RangeInclusive<f64> = 0.05..=20.;
const FLAECHENLAST: &str = "kN/m²";

pub(super) const MATERIAL: &[&str] = &[
    "C12/15",
    "C16/20",
    "C20/25",
    "C25/30",
    "C30/37",
    "C35/45",
    "C40/50",
    "C45/55",
    "C50/60",
    "S235",
    "S275",
    "S355",
    "S460",
    "C16",
    "C24",
    "C30",
    "GL24h",
    "GL28h",
    "GL30h",
    "Brettsperrholz",
    "Mauerwerk",
];
/// Kategorien nach EN 1991-1-1 mit den gebräuchlichen Unterteilungen.
const KATEGORIEN: &[&str] = &[
    "A", "A1", "A2", "A3", "B", "B1", "B2", "B3", "C", "C1", "C2", "C3", "C4", "C5", "D", "D1",
    "D2", "D3", "E", "E1", "E2", "F", "G", "H", "T1", "T2", "T3", "Z",
];
pub(super) const ANGABEN: [&str; 6] = [
    "tragfunktion",
    "material",
    "nutzungskategorie",
    "auflast",
    "lagerung",
    "offene_frage",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Lagerung {
    Gelenkig,
    Eingespannt,
    /// Flächig auf dem Baugrund, nur für die unterste Platte.
    Flaechig,
}

/// Vorgeschlagene Eingabe. Es gibt bewusst keine Variante für Ergebnisse.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "angabe", content = "wert")]
pub(crate) enum Wert {
    /// `true` heißt tragend.
    Tragfunktion(bool),
    Material(String),
    Nutzungskategorie(String),
    /// kN/m², ständig, zusätzlich zum Eigengewicht des Bauteils.
    Auflast(f64),
    Lagerung(Lagerung),
    OffeneFrage(String),
}
impl Wert {
    pub fn name(&self) -> &'static str {
        match self {
            Self::Tragfunktion(_) => "Tragfunktion",
            Self::Material(_) => "Material",
            Self::Nutzungskategorie(_) => "Nutzungskategorie",
            Self::Auflast(_) => "Auflast",
            Self::Lagerung(_) => "Lagerung",
            Self::OffeneFrage(_) => "Offene Frage",
        }
    }
    /// Wert mit Einheit für Menschen.
    pub fn text(&self) -> String {
        match self {
            Self::Tragfunktion(true) => "tragend".into(),
            Self::Tragfunktion(false) => "nicht tragend".into(),
            Self::Material(t) | Self::Nutzungskategorie(t) | Self::OffeneFrage(t) => t.clone(),
            Self::Auflast(v) => format!("{v} {FLAECHENLAST}").replace('.', ","),
            Self::Lagerung(Lagerung::Gelenkig) => "gelenkig".into(),
            Self::Lagerung(Lagerung::Eingespannt) => "eingespannt".into(),
            Self::Lagerung(Lagerung::Flaechig) => "flächig auf dem Baugrund".into(),
        }
    }
    /// Ein Bauteil hat je Angabe einen Wert, aber beliebig viele Fragen.
    pub fn gleiche_stelle(&self, w: &Self) -> bool {
        match (self, w) {
            (Self::OffeneFrage(a), Self::OffeneFrage(b)) => a == b,
            _ => std::mem::discriminant(self) == std::mem::discriminant(w),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Quelle {
    pub titel: String,
    pub stand: String,
}
impl Quelle {
    pub fn text(&self) -> String {
        format!("{} · {}", self.titel, self.stand)
    }
}

/// Ein geprüfter Vorschlag des Agenten für ein oder mehrere Bauteile.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Vorschlag {
    pub teile: Vec<Teil>,
    pub wert: Wert,
    pub begruendung: String,
    /// Ohne Quelle ist der Vorschlag ausdrücklich eine Annahme.
    pub quelle: Option<Quelle>,
}

/// Bauteil des Modells, soweit es für die Prüfung zählt.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Teil {
    pub key: String,
    pub titel: String,
    pub geschoss: String,
    /// Decke, Platte, Dach oder Baukörper.
    pub flaeche: bool,
    /// Unterste Platte.
    pub boden: bool,
    pub geplant: bool,
    /// Länge, Dicke und Höhe einer Wand in Metern.
    pub wand: Option<[f64; 3]>,
    /// BIM-36: Stab der Sparrenlage mit Lage und Maßen.
    pub stab: Option<crate::baukoerper::dach::auswechslung::Stab>,
    /// Ändert sich mit dem Bauteil. Angaben zum alten Bauteil gelten dann
    /// nicht mehr, auch wenn eine Nummer neu vergeben wurde.
    pub abdruck: String,
}

fn json(v: Option<impl Serialize>) -> String {
    v.and_then(|v| serde_json::to_string(&v).ok())
        .unwrap_or_default()
}

/// Alle Bauteile mit Tragangabe, wie in der Liste vor der Übergabe.
pub(super) fn teile(doc: &Doc, book: &Book) -> Vec<Teil> {
    let boden = book.identity.key("slab/0");
    let wand = |id: u32| -> Option<&Item> {
        let suche = |d: &'_ Doc| {
            d.items
                .iter()
                .position(|i| i.id == id && i.kind == Kind::Wall)
        };
        match &book.house {
            Some(h) => (0..h.levels.len()).find_map(|i| {
                let d = h.doc(doc, i);
                suche(d).map(|n| &d.items[n])
            }),
            None => suche(doc).map(|n| &doc.items[n]),
        }
    };
    crate::tragangaben::bauteile(doc, book)
        .into_iter()
        .map(|t| {
            let mut masse = None;
            let inhalt = match t.ziel {
                Ziel::Wand(id) => {
                    let w = wand(id);
                    masse = w.map(|w| [w.a.dist(w.b), w.thick, w.height]);
                    json(w)
                }
                Ziel::Stab(Stab::Stuetze(id)) => json(book.tragwerk.stuetzen.get(&id)),
                Ziel::Stab(Stab::Traeger(id)) => json(book.tragwerk.traeger.get(&id)),
                Ziel::Decke(id) => json(book.decken.liste.get(&id)),
                Ziel::Ort if t.stab.is_some() => json(t.stab.as_ref()), // BIM-36
                Ziel::Ort => ort(book, &t.key),
            };
            let abdruck = Sha256::digest(format!("{}\n{inhalt}", t.key).as_bytes());
            Teil {
                flaeche: matches!(t.ziel, Ziel::Decke(_) | Ziel::Ort) && t.stab.is_none(),
                stab: t.stab,
                boden: t.key == boden,
                geschoss: book.level_name(t.ebene),
                geplant: t.geplant,
                wand: masse,
                abdruck: abdruck.iter().map(|b| format!("{b:02x}")).collect(),
                titel: t.titel,
                key: t.key,
            }
        })
        .collect()
}

/// Geschossplatte, Dachplatte, Dach oder freier Baukörper.
fn ort(book: &Book, key: &str) -> String {
    if let Some(h) = &book.house {
        for (i, l) in h.levels.iter().enumerate() {
            if book.identity.key(&format!("slab/{i}")) == key {
                return json(Some(&l.plate));
            }
        }
        if book.identity.key("roof-slab") == key {
            return json(Some(&h.roof));
        }
    }
    let daecher = crate::baukoerper::dach::daecher(book);
    if let Some(d) = daecher.iter().find(|d| key == format!("dach/{}", d.id)) {
        return json(Some(d));
    }
    let koerper = &book.volumes.bodies;
    json(koerper.iter().find(|k| key == format!("koerper/{}", k.id)))
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Vorgang {
    Vorschlagen,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Auftrag {
    #[serde(rename = "vorgang")]
    _vorgang: Vorgang,
    vorschlaege: Vec<Roh>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Roh {
    bauteile: Vec<String>,
    angabe: String,
    wert: Value,
    einheit: Option<String>,
    begruendung: String,
    quelle: Option<Quelle>,
}

fn satz(t: &str, max: usize, was: &str) -> R<String> {
    let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
    if t.is_empty() {
        return Err(format!("{was} fehlt."));
    }
    if t.chars().count() > max || t.chars().any(char::is_control) {
        return Err(format!("{was}: höchstens {max} Zeichen."));
    }
    Ok(t)
}

/// Weist Felder und Aussagen ab, die nur eine Rechnung oder eine Person
/// liefern darf. Gilt für die ganze Antwort des Agenten.
pub(super) fn antwort(v: &Value) -> R<()> {
    grenze::pruefen(v, &[])?;
    let saetze = v["unsicherheiten"].as_array().into_iter().flatten();
    for t in saetze.chain([&v["anlass"]]).filter_map(Value::as_str) {
        ohne_aussage(t)?;
    }
    Ok(())
}
fn ohne_aussage(t: &str) -> R<()> {
    grenze::aussage(t).map_or(Ok(()), |a| Err(grenze::meldung(a)))
}

/// Liest und prüft den Fachteil gegen das aktuelle Modell.
pub(super) fn lesen(da: &[Teil], text: &str) -> R<Vec<Vorschlag>> {
    let unlesbar = |e: serde_json::Error| format!("Vorschlag nicht lesbar: {e}");
    let v: Value = serde_json::from_str(text).map_err(unlesbar)?;
    grenze::pruefen(&v, &[])?;
    let a: Auftrag = serde_json::from_value(v).map_err(unlesbar)?;
    if a.vorschlaege.is_empty() || a.vorschlaege.len() > MAX_VORSCHLAEGE {
        return Err(format!(
            "Der Auftrag braucht 1 bis {MAX_VORSCHLAEGE} Vorschläge."
        ));
    }
    let mut aus: Vec<Vorschlag> = Vec::new();
    for (i, r) in a.vorschlaege.into_iter().enumerate() {
        let neu = einer(da, r).map_err(|e| format!("Vorschlag {} · {e}", i + 1))?;
        for alt in aus.iter().filter(|v| v.wert.gleiche_stelle(&neu.wert)) {
            if let Some(t) = neu.teile.iter().find(|t| alt.teile.contains(t)) {
                return Err(format!(
                    "Vorschlag {} · Für {} gibt es zwei Angaben zu {}.",
                    i + 1,
                    t.titel,
                    neu.wert.name()
                ));
            }
        }
        aus.push(neu);
    }
    Ok(aus)
}

fn einer(da: &[Teil], r: Roh) -> R<Vorschlag> {
    let wert = wert(&r.angabe, &r.wert, r.einheit.as_deref())?;
    let keys: BTreeSet<&str> = r.bauteile.iter().map(String::as_str).collect();
    if keys.is_empty() || keys.len() > MAX_TEILE {
        return Err(format!("1 bis {MAX_TEILE} Bauteile angeben."));
    }
    let teile = keys
        .into_iter()
        .map(|k| {
            da.iter().find(|t| t.key == k).cloned().ok_or_else(|| {
                let k: String = k.chars().filter(|c| !c.is_control()).take(60).collect();
                format!("Das Bauteil „{k}“ gibt es nicht.")
            })
        })
        .collect::<R<Vec<_>>>()?;
    for t in &teile {
        passt(&wert, t)?;
    }
    let begruendung = satz(&r.begruendung, MAX_TEXT, "Die Begründung")?;
    ohne_aussage(&begruendung)?;
    Ok(Vorschlag {
        teile,
        wert,
        begruendung,
        quelle: r.quelle.map(quelle).transpose()?,
    })
}

/// Längen wie bei den belegten Tragangaben.
fn quelle(q: Quelle) -> R<Quelle> {
    let q = Quelle {
        titel: satz(&q.titel, 96, "Der Titel der Quelle")?,
        stand: satz(&q.stand, 64, "Der Stand der Quelle")?,
    };
    let t = q.titel.to_lowercase();
    if ["annahme", "erfahrungswert", "ki-agent", "sprachmodell"]
        .iter()
        .any(|w| t.contains(w))
    {
        return Err(format!(
            "„{}“ ist keine Quelle. Ohne Quelle bleibt der Vorschlag eine Annahme.",
            q.titel
        ));
    }
    Ok(q)
}

fn wert(angabe: &str, v: &Value, einheit: Option<&str>) -> R<Wert> {
    let einheit = einheit.map(str::trim).filter(|e| !e.is_empty());
    if !ANGABEN.contains(&angabe) {
        if grenze::verboten(angabe) {
            return Err(grenze::meldung(angabe));
        }
        let angabe: String = angabe
            .chars()
            .filter(|c| !c.is_control())
            .take(40)
            .collect();
        return Err(format!(
            "Die Angabe „{angabe}“ ist nicht vorgesehen. Möglich sind {}.",
            ANGABEN.join(", ")
        ));
    }
    if angabe == "auflast" {
        if einheit.map(|e| e.replace("m2", "m²")).as_deref() != Some(FLAECHENLAST) {
            return Err(format!(
                "Die Auflast braucht die Einheit {FLAECHENLAST}. Angegeben ist „{}“.",
                einheit.unwrap_or("keine")
            ));
        }
        let zahl = v
            .as_f64()
            .ok_or("Die Auflast braucht eine Zahl als Wert.")?;
        if !AUFLAST.contains(&zahl) {
            return Err(format!(
                "Eine Auflast von {zahl} {FLAECHENLAST} liegt außerhalb des zulässigen Bereichs von {} bis {} {FLAECHENLAST}.",
                AUFLAST.start(),
                AUFLAST.end()
            ));
        }
        return Ok(Wert::Auflast(zahl));
    }
    if let Some(e) = einheit {
        return Err(format!(
            "Zu {angabe} gehört keine Einheit, auch nicht „{e}“."
        ));
    }
    let t = v
        .as_str()
        .map(str::trim)
        .ok_or_else(|| format!("Zu {angabe} gehört ein Text als Wert."))?;
    let aus = |liste: &[&str]| -> R<String> {
        liste
            .iter()
            .find(|k| k.eq_ignore_ascii_case(t))
            .map(|k| (*k).to_owned())
            .ok_or_else(|| {
                format!(
                    "Zu {angabe} ist dieser Wert nicht vorgesehen. Möglich sind {}.",
                    liste.join(", ")
                )
            })
    };
    Ok(match angabe {
        "tragfunktion" => Wert::Tragfunktion(aus(&["tragend", "nicht tragend"])? == "tragend"),
        "material" => Wert::Material(aus(MATERIAL)?),
        "nutzungskategorie" => Wert::Nutzungskategorie(aus(KATEGORIEN)?),
        "lagerung" => Wert::Lagerung(
            match aus(&["gelenkig", "eingespannt", "flaechig"])?.as_str() {
                "gelenkig" => Lagerung::Gelenkig,
                "eingespannt" => Lagerung::Eingespannt,
                _ => Lagerung::Flaechig,
            },
        ),
        _ => {
            let t = satz(t, MAX_TEXT, "Die Frage")?;
            if !t.ends_with('?') {
                return Err("Eine offene Frage endet mit einem Fragezeichen.".into());
            }
            Wert::OffeneFrage(t)
        }
    })
}

/// Passt die Angabe zur Bauteilart?
fn passt(w: &Wert, t: &Teil) -> R<()> {
    let grund = match w {
        Wert::Nutzungskategorie(_) | Wert::Auflast(_) if !t.flaeche => {
            "gehört zu einer Decke, einer Platte oder einem Dach"
        }
        Wert::Lagerung(Lagerung::Flaechig) if !t.boden => "gibt es nur für die unterste Platte",
        Wert::Lagerung(Lagerung::Gelenkig | Lagerung::Eingespannt) if t.flaeche => {
            "gibt es nur für Wände, Stützen und Träger"
        }
        _ => return Ok(()),
    };
    Err(format!("{}: {} {grund}.", t.titel, w.name()))
}
