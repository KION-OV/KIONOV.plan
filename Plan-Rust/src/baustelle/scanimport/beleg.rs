//! SURVEY erhält ausschließlich die Zuordnung der eigenen Messobjekte. Der
//! lokale Beleg für die Rücknahme enthält zusätzlich Nachbaröffnungen und alte
//! Geometrie. Beides bleibt in PLAN.
use super::{Book, Doc, Item, Receipt, Res, Value};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Stand {
    entwurf: String,
    ruecknahme: String,
    objekte: Vec<Zuordnung>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Zuordnung {
    id: String,
    token: String,
    geschoss: String,
    hoehe: f64,
}

struct Ort<'a> {
    teil: &'a Item,
    geschoss: String,
    hoehe: f64,
}

fn index<'a>(d: &'a Doc, b: &'a Book) -> Res<BTreeMap<String, Ort<'a>>> {
    let mut teile = BTreeMap::new();
    for ix in 0..b.house.as_ref().map_or(1, |h| h.levels.len()) {
        let doc = b.house.as_ref().map_or(d, |h| h.doc(d, ix));
        let hoehe = b.house.as_ref().map_or(0., |h| h.z(ix));
        let geschoss = b.identity.key(&format!("storey/{ix}"));
        for teil in &doc.items {
            if !teil.kind.is_opening() && teil.kind != super::Kind::Wall {
                continue;
            }
            let ort = Ort {
                teil,
                geschoss: geschoss.clone(),
                hoehe,
            };
            if teile
                .insert(b.identity.key(&format!("item/{}", teil.id)), ort)
                .is_some()
            {
                return Err("Mehrdeutige Objektkennung im Geschoss.".into());
            }
        }
    }
    Ok(teile)
}

/// Der Fachentwurf wird wie beim Wiederlesen in SURVEY als kompakter
/// JSON-Wert geprüft. Einrückung und Zeilenenden der Datei sind unerheblich.
fn pruefwert(v: &Value) -> Res<String> {
    let bytes = serde_json::to_vec(v).map_err(|e| e.to_string())?;
    Ok(format!("{:x}", Sha256::digest(bytes)))
}

pub(super) fn zuordnen(
    d: &Doc,
    b: &Book,
    wert: &Value,
    beleg: &str,
    links: Vec<(String, String)>,
) -> Res<String> {
    let teile = index(d, b)?;
    let mut objekte = Vec::with_capacity(links.len());
    for (id, token) in links {
        let ort = teile
            .get(&token)
            .ok_or("Das importierte Objekt ist nicht mehr vorhanden.")?;
        objekte.push(Zuordnung {
            id,
            token,
            geschoss: ort.geschoss.clone(),
            hoehe: ort.hoehe,
        });
    }
    serde_json::to_string(&Stand {
        entwurf: pruefwert(wert)?,
        ruecknahme: format!("{:x}", Sha256::digest(beleg.as_bytes())),
        objekte,
    })
    .map_err(|e| e.to_string())
}

#[derive(Serialize, PartialEq, Debug)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Status {
    Applied,
    Changed,
    Missing,
    Undone,
}
impl Status {
    pub fn titel(&self) -> &'static str {
        match self {
            Self::Applied => "Übernommen",
            Self::Changed => "Geändert",
            Self::Missing => "Fehlt",
            Self::Undone => "Zurückgenommen",
        }
    }
}

#[derive(Serialize, PartialEq, Debug)]
pub(crate) struct Objekt {
    pub id: String,
    pub token: String,
    pub state: Status,
}

/// Eine Rücknahme muss im Journal festgehalten und im gespeicherten
/// Modell nachvollziehbar sein. Eine gelöschte Wand allein belegt sie nicht.
pub(in crate::baustelle) fn vergleichen(
    d: &Doc,
    b: &Book,
    wert: &Value,
    beleg: &str,
    links: &str,
    ruecknahme: bool,
) -> Res<(String, Vec<Objekt>)> {
    let stand: Stand = serde_json::from_str(links).map_err(|e| e.to_string())?;
    if stand.entwurf != pruefwert(wert)?
        || stand.ruecknahme != format!("{:x}", Sha256::digest(beleg.as_bytes()))
    {
        return Err("Entwurf und Importbeleg passen nicht mehr zusammen.".into());
    }
    let eintraege: Vec<Receipt> = serde_json::from_str(beleg).map_err(|e| e.to_string())?;
    let mut vormals = BTreeMap::new();
    for e in &eintraege {
        let (token, vor, nach) = match e {
            Receipt::New(_, t, a) => (t, None, a),
            Receipt::Updated {
                token,
                before,
                after,
                ..
            } => (token, Some(before), after),
        };
        if vormals.insert(token.as_str(), (vor, nach)).is_some() {
            return Err("Ein Bauteil kommt im Importbeleg mehrfach vor.".into());
        }
    }
    let mut erwartet = BTreeMap::new();
    for wand in wert["result"]["payload"]["items"]
        .as_array()
        .ok_or("Wandauswahl fehlt.")?
    {
        let loecher = wand["holes"].as_array().ok_or("Öffnungsliste fehlt.")?;
        for teil in std::iter::once(wand).chain(loecher) {
            let id = teil["id"].as_str().ok_or("Messkennung fehlt.")?;
            let ziel = teil["target"].as_str().unwrap_or("");
            if id.trim().is_empty() || erwartet.insert(id, ziel).is_some() {
                return Err("Ungültige oder doppelte Messkennung im Entwurf.".into());
            }
        }
    }
    let jetzt = index(d, b)?;
    let mut objekte = Vec::with_capacity(stand.objekte.len());
    let mut belegt = BTreeSet::new();
    for z in stand.objekte {
        let ziel = erwartet
            .remove(z.id.as_str())
            .ok_or("Messobjekt fehlt im Entwurf.")?;
        let (vor, nach) = *vormals
            .get(z.token.as_str())
            .ok_or("Bauteil fehlt im Importbeleg.")?;
        if z.token.is_empty()
            || !belegt.insert(z.token.clone())
            || vor.is_some() != !ziel.is_empty()
            || (!ziel.is_empty() && ziel != z.token)
        {
            return Err("Die bestätigte Objektzuordnung stimmt nicht mehr.".into());
        }
        let state = match jetzt.get(&z.token) {
            None if ruecknahme && vor.is_none() => Status::Undone,
            None => Status::Missing,
            Some(p) if p.geschoss != z.geschoss || (p.hoehe - z.hoehe).abs() > 1e-8 => {
                Status::Changed
            }
            Some(p) if ruecknahme && vor == Some(p.teil) => Status::Undone,
            Some(p) if nach == p.teil => Status::Applied,
            Some(_) => Status::Changed,
        };
        objekte.push(Objekt {
            id: z.id,
            token: z.token,
            state,
        });
    }
    if !erwartet.is_empty() || objekte.is_empty() {
        return Err("Die Liste der übernommenen Messobjekte ist unvollständig.".into());
    }
    Ok((stand.entwurf, objekte))
}
