//! Fachliche Lesart der IDS 1.0. Nur beschädigte oder zu große Dateien brechen
//! das Einlesen ab. Eine Regel außerhalb des Umfangs bleibt mit Begründung
//! stehen, damit niemand ihr Fehlen für eine bestandene Prüfung hält.
use super::{
    kurz,
    leser::{Knoten, Raum},
    modell::Weg,
    muster::Muster,
    wert::{beispiel, Einschraenkung, Grenze, Ist, Vorgabe},
};

mod bezuege;

const MAX_SPEZIFIKATIONEN: usize = 256;
const MAX_FORDERUNGEN: usize = 64;
const MAX_WERTE: usize = 2000;
const MAX_MUSTER: usize = 500;
const VERSIONEN: [&str; 3] = ["IFC2X3", "IFC4", "IFC4X3_ADD2"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Anzahl {
    Pflicht,
    Optional,
    Verboten,
}
impl Anzahl {
    pub fn text(self) -> &'static str {
        match self {
            Self::Pflicht => "Pflicht",
            Self::Optional => "Optional",
            Self::Verboten => "Verboten",
        }
    }
}
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Forderung {
    Klasse {
        name: Vorgabe,
        typ: Option<Vorgabe>,
    },
    Eigenschaft {
        satz: Vorgabe,
        name: Vorgabe,
        datentyp: Option<String>,
        wert: Option<Vorgabe>,
    },
    Attribut {
        name: Vorgabe,
        wert: Option<Vorgabe>,
    },
    /// Klassifikation. Der Wert ist der Code innerhalb des Systems.
    Einordnung {
        system: Vorgabe,
        wert: Option<Vorgabe>,
    },
    Material {
        wert: Option<Vorgabe>,
    },
    /// `partOf`. Ohne Weg zählen alle Beziehungen, die IDS dafür vorsieht.
    TeilVon {
        klasse: Vorgabe,
        typ: Option<Vorgabe>,
        weg: Option<Weg>,
    },
    NichtUnterstuetzt {
        art: String,
        grund: String,
    },
}
impl Forderung {
    fn offen(art: impl Into<String>, grund: impl Into<String>) -> Self {
        Self::NichtUnterstuetzt {
            art: art.into(),
            grund: grund.into(),
        }
    }
    pub fn text(&self) -> String {
        let soll = |v: &Option<Vorgabe>| {
            v.as_ref()
                .map_or_else(String::new, |v| format!(" = {}", v.anzeige()))
        };
        let klasse = |name: &Vorgabe, typ: &Option<Vorgabe>| match typ {
            Some(t) => format!("{} · Typ {}", name.anzeige(), t.anzeige()),
            None => name.anzeige(),
        };
        match self {
            Self::Klasse { name, typ } => klasse(name, typ),
            Self::Eigenschaft {
                satz, name, wert, ..
            } => format!("{}.{}{}", satz.anzeige(), name.anzeige(), soll(wert)),
            Self::Attribut { name, wert } => format!("Attribut {}{}", name.anzeige(), soll(wert)),
            Self::Einordnung { system, wert } => {
                format!("Klassifikation {}{}", system.anzeige(), soll(wert))
            }
            Self::Material { wert } => format!("Material{}", soll(wert)),
            Self::TeilVon {
                klasse: name,
                typ,
                weg,
            } => {
                let weg = weg.map_or_else(String::new, |w| format!(" ({})", w.text()));
                format!("Teil von {}{weg}", klasse(name, typ))
            }
            Self::NichtUnterstuetzt { art, .. } => art.clone(),
        }
    }
}
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Regel {
    pub anzahl: Anzahl,
    pub forderung: Forderung,
    /// Anweisung aus der IDS für die Person, die das Modell ergänzt.
    pub anweisung: String,
}
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Spezifikation {
    pub name: String,
    pub beschreibung: String,
    pub versionen: Vec<String>,
    pub anzahl: Anzahl,
    pub geltung: Vec<Forderung>,
    pub regeln: Vec<Regel>,
    pub hinweise: Vec<String>,
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Ids {
    pub(super) titel: String,
    pub(super) specs: Vec<Spezifikation>,
}
impl Ids {
    pub(super) fn lesen(bytes: &[u8]) -> Result<Self, String> {
        let wurzel = super::leser::lesen(bytes)?;
        if !wurzel.ist(Raum::Ids, "ids") {
            return Err("Die Datei ist keine IDS 1.0 von buildingSMART.".into());
        }
        if zaehle(&wurzel, "pattern") > MAX_MUSTER {
            return Err("Die IDS-Datei enthält mehr als 500 Textmuster.".into());
        }
        let titel = wurzel
            .einziges("info")?
            .map(|i| i.einziges("title"))
            .transpose()?
            .flatten()
            .map_or_else(String::new, |t| kurz(t.text.trim()));
        let liste = wurzel
            .einziges("specifications")?
            .ok_or("In der IDS-Datei fehlt die Liste der Spezifikationen.")?;
        if liste.kinder.is_empty() {
            return Err("Die IDS-Datei enthält keine Spezifikation.".into());
        }
        if liste.kinder.len() > MAX_SPEZIFIKATIONEN {
            return Err("Die IDS-Datei enthält mehr als 256 Spezifikationen.".into());
        }
        let specs = liste
            .kinder
            .iter()
            .map(spezifikation)
            .collect::<Result<Vec<_>, String>>()?;
        Ok(Self { titel, specs })
    }
}
fn zaehle(k: &Knoten, name: &str) -> usize {
    usize::from(k.ist(Raum::Xs, name)) + k.kinder.iter().map(|k| zaehle(k, name)).sum::<usize>()
}
fn fremde_angaben(k: &Knoten, bekannt: &[&str]) -> Result<(), String> {
    match k
        .attribute
        .iter()
        .find(|(n, _)| !bekannt.contains(&n.as_str()))
    {
        Some((n, _)) if n == "minOccurs" || n == "maxOccurs" => Err(format!(
            "Die Angabe {n} gehört an dieser Stelle zu einer Vorfassung der IDS 1.0."
        )),
        Some((n, _)) => Err(format!("Die Angabe {} ist nicht bekannt.", kurz(n))),
        None => Ok(()),
    }
}
fn fremde_teile(k: &Knoten, bekannt: &[&str]) -> Result<(), String> {
    match k
        .kinder
        .iter()
        .find(|k| k.raum != Raum::Ids || !bekannt.contains(&k.name.as_str()))
    {
        Some(k) => Err(format!("Der Teil {} ist nicht bekannt.", kurz(&k.name))),
        None => Ok(()),
    }
}

fn spezifikation(k: &Knoten) -> Result<Spezifikation, String> {
    let attribut = |n: &str| k.attribut(n).unwrap_or_default().trim().to_owned();
    let mut spec = Spezifikation {
        name: match attribut("name") {
            s if s.is_empty() => "Ohne Namen".into(),
            s => kurz(&s),
        },
        beschreibung: attribut("description"),
        versionen: attribut("ifcVersion")
            .split_whitespace()
            .map(str::to_owned)
            .collect(),
        anzahl: Anzahl::Pflicht,
        geltung: Vec::new(),
        regeln: Vec::new(),
        hinweise: Vec::new(),
    };
    let mut offen = Vec::<String>::new();
    if !k.ist(Raum::Ids, "specification") {
        offen.push(format!("Der Teil {} ist nicht bekannt.", kurz(&k.name)));
    }
    let bekannt = [
        "name",
        "ifcVersion",
        "identifier",
        "description",
        "instructions",
    ];
    offen.extend(fremde_angaben(k, &bekannt).err());
    offen.extend(fremde_teile(k, &["applicability", "requirements"]).err());
    if let Some(v) = spec
        .versionen
        .iter()
        .find(|v| !VERSIONEN.contains(&v.as_str()))
    {
        offen.push(format!("Die IFC-Version {} ist nicht bekannt.", kurz(v)));
    }
    match k.einziges("applicability")? {
        None => spec.geltung.push(Forderung::offen(
            "Geltungsbereich",
            "Der Geltungsbereich fehlt.",
        )),
        Some(a) => {
            offen.extend(fremde_angaben(a, &["minOccurs", "maxOccurs"]).err());
            // Ohne Angabe gilt nach der IDS-Anleitung: mindestens ein Bauteil.
            match (
                a.attribut("minOccurs").unwrap_or("1"),
                a.attribut("maxOccurs").unwrap_or("unbounded"),
            ) {
                ("1", "unbounded") => {}
                ("0", "unbounded") => spec.anzahl = Anzahl::Optional,
                ("0", "0") => spec.anzahl = Anzahl::Verboten,
                (min, max) => {
                    spec.anzahl = Anzahl::Optional;
                    offen.push(format!(
                        "Die Anzahl {} bis {} ist in IDS 1.0 nicht vorgesehen.",
                        kurz(min),
                        kurz(max)
                    ));
                }
            }
            begrenzt(a)?;
            spec.geltung = a.kinder.iter().map(|k| forderung(k, false)).collect();
            if spec.geltung.is_empty() {
                spec.geltung.push(Forderung::offen(
                    "Geltungsbereich",
                    "Der Geltungsbereich ist leer. Welche Bauteile gemeint sind, bleibt offen.",
                ));
            }
        }
    }
    if let Some(r) = k.einziges("requirements")? {
        offen.extend(fremde_angaben(r, &["description"]).err());
        begrenzt(r)?;
        if spec.anzahl == Anzahl::Verboten {
            if !r.kinder.is_empty() {
                spec.hinweise.push(
                    "Die Bauteile selbst sind verboten. Weitere Anforderungen der Spezifikation entfallen."
                        .into(),
                );
            }
        } else {
            spec.regeln = r.kinder.iter().map(regel).collect();
        }
    }
    spec.regeln.extend(offen.into_iter().map(|grund| Regel {
        anzahl: Anzahl::Pflicht,
        forderung: Forderung::offen("Aufbau der Spezifikation", grund),
        anweisung: String::new(),
    }));
    Ok(spec)
}
fn begrenzt(k: &Knoten) -> Result<(), String> {
    if k.kinder.len() > MAX_FORDERUNGEN {
        return Err("Eine Spezifikation enthält mehr als 64 Angaben.".into());
    }
    Ok(())
}
fn regel(k: &Knoten) -> Regel {
    let (anzahl, falsch) = match k.attribut("cardinality") {
        None | Some("required") => (Anzahl::Pflicht, None),
        Some("optional") => (Anzahl::Optional, None),
        Some("prohibited") => (Anzahl::Verboten, None),
        Some(s) => (
            Anzahl::Pflicht,
            Some(format!("Die Verbindlichkeit {} gibt es nicht.", kurz(s))),
        ),
    };
    let mut inhalt = forderung(k, true);
    // So legt es die IDS-Anleitung fest. Eine eigene Deutung wäre geraten.
    let grund: Option<String> = falsch.or_else(|| match (&inhalt, anzahl) {
        (Forderung::Eigenschaft { datentyp, wert, .. }, Anzahl::Verboten)
            if datentyp.is_some() || wert.is_some() =>
        {
            Some("IDS 1.0 verbietet Eigenschaften nur im Ganzen, ohne Datentyp und Wert.".into())
        }
        (Forderung::Eigenschaft { datentyp: None, .. }, Anzahl::Optional)
        | (Forderung::Attribut { wert: None, .. }, Anzahl::Optional)
        | (Forderung::Einordnung { wert: None, .. }, Anzahl::Optional)
        | (Forderung::Material { wert: None }, Anzahl::Optional) => Some(
            "Eine optionale Angabe ohne Datentyp oder Sollwert enthält nichts Prüfbares.".into(),
        ),
        (Forderung::TeilVon { .. }, Anzahl::Optional) => {
            Some("IDS 1.0 sieht für Beziehungen (partOf) keine optionale Vorgabe vor.".into())
        }
        _ => None,
    });
    if let Some(grund) = grund {
        if !matches!(inhalt, Forderung::NichtUnterstuetzt { .. }) {
            inhalt = Forderung::offen(inhalt.text(), grund);
        }
    }
    Regel {
        anzahl,
        forderung: inhalt,
        anweisung: k
            .attribut("instructions")
            .unwrap_or_default()
            .trim()
            .to_owned(),
    }
}
/// `regel` unterscheidet Anforderungen vom Geltungsbereich. Dort sind weniger
/// Angaben erlaubt.
fn forderung(k: &Knoten, regel: bool) -> Forderung {
    let fremd = || {
        Forderung::offen(
            format!("Teil {}", kurz(&k.name)),
            "Dieser Teil gehört nicht zu IDS 1.0.",
        )
    };
    if k.raum != Raum::Ids {
        return fremd();
    }
    let (art, ergebnis): (&str, Result<Forderung, String>) = match k.name.as_str() {
        "entity" => ("Klasse", klasse(k, regel)),
        "property" => ("Eigenschaft", eigenschaft(k, regel)),
        "attribute" => ("Attribut", attribut(k, regel)),
        "classification" => ("Klassifikation", bezuege::einordnung(k, regel)),
        "material" => ("Material", bezuege::material(k, regel)),
        "partOf" => ("Beziehung zu einem Ganzen", bezuege::teil_von(k, regel)),
        _ => return fremd(),
    };
    ergebnis.unwrap_or_else(|grund| {
        // Der Name hilft beim Wiederfinden, auch wenn die Regel offen bleibt.
        let name = ["baseName", "name"]
            .iter()
            .find_map(|n| k.kinder.iter().find(|k| k.ist(Raum::Ids, n)))
            .and_then(|n| n.kinder.first())
            .map(|w| kurz(w.text.trim()))
            .filter(|s| !s.is_empty());
        Forderung::offen(
            name.map_or_else(|| art.to_owned(), |n| format!("{art} {n}")),
            grund,
        )
    })
}
fn klasse(k: &Knoten, regel: bool) -> Result<Forderung, String> {
    let bekannt: &[&str] = if regel { &["instructions"] } else { &[] };
    fremde_angaben(k, bekannt)?;
    fremde_teile(k, &["name", "predefinedType"])?;
    let name = als_name(k, "name")?;
    if name
        .einzelwerte()
        .is_some_and(|w| w.iter().any(|s| s.bytes().any(|c| c.is_ascii_lowercase())))
    {
        return Err("Klassen stehen in IDS in Großbuchstaben, zum Beispiel IFCWALL.".into());
    }
    let typ = match k.einziges("predefinedType")? {
        Some(t) => Some(text_vorgabe(t)?),
        None => None,
    };
    Ok(Forderung::Klasse { name, typ })
}
fn eigenschaft(k: &Knoten, regel: bool) -> Result<Forderung, String> {
    let bekannt: &[&str] = if regel {
        &["dataType", "cardinality", "uri", "instructions"]
    } else {
        &["dataType"]
    };
    fremde_angaben(k, bekannt)?;
    fremde_teile(k, &["propertySet", "baseName", "value"])?;
    let datentyp = k.attribut("dataType").map(str::to_owned);
    if datentyp.as_ref().is_some_and(|t| {
        !t.starts_with("IFC")
            || !t
                .bytes()
                .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
    }) {
        return Err("Der Datentyp ist kein IFC-Datentyp in Großbuchstaben.".into());
    }
    let wert = k.einziges("value")?.map(vorgabe).transpose()?;
    match (&datentyp, &wert) {
        (None, Some(_)) => {
            return Err("Zum Sollwert fehlt der Datentyp. Ohne ihn ist die Einheit offen.".into())
        }
        (Some(t), Some(w)) => {
            w.passt(&beispiel(t))?;
        }
        _ => {}
    }
    Ok(Forderung::Eigenschaft {
        satz: als_name(k, "propertySet")?,
        name: als_name(k, "baseName")?,
        datentyp,
        wert,
    })
}
fn attribut(k: &Knoten, regel: bool) -> Result<Forderung, String> {
    let bekannt: &[&str] = if regel {
        &["cardinality", "instructions"]
    } else {
        &[]
    };
    fremde_angaben(k, bekannt)?;
    fremde_teile(k, &["name", "value"])?;
    Ok(Forderung::Attribut {
        name: als_name(k, "name")?,
        wert: k.einziges("value")?.map(vorgabe).transpose()?,
    })
}
fn als_name(k: &Knoten, teil: &str) -> Result<Vorgabe, String> {
    text_vorgabe(
        k.einziges(teil)?
            .ok_or_else(|| format!("Die Angabe {teil} fehlt."))?,
    )
}
fn text_vorgabe(k: &Knoten) -> Result<Vorgabe, String> {
    let v = vorgabe(k)?;
    v.passt(&Ist::Text(""))?;
    Ok(v)
}
fn vorgabe(k: &Knoten) -> Result<Vorgabe, String> {
    let [teil] = k.kinder.as_slice() else {
        return Err(format!(
            "Die Angabe {} hat keinen eindeutigen Wert.",
            k.name
        ));
    };
    if teil.ist(Raum::Ids, "simpleValue") {
        if !teil.kinder.is_empty() || teil.text.is_empty() {
            return Err(format!("Der Wert zu {} ist leer.", k.name));
        }
        return Ok(Vorgabe::Einfach(teil.text.clone()));
    }
    if !teil.ist(Raum::Xs, "restriction") {
        return Err(format!("Der Wert zu {} ist nicht lesbar.", k.name));
    }
    let mut b = Einschraenkung::default();
    for f in &teil.kinder {
        if f.ist(Raum::Xs, "annotation") {
            continue;
        }
        let wert = f
            .attribut("value")
            .filter(|_| f.raum == Raum::Xs)
            .ok_or_else(|| format!("Die Einschränkung {} ist nicht lesbar.", kurz(&f.name)))?;
        let doppelt = match f.name.as_str() {
            "enumeration" => {
                if b.werte.len() >= MAX_WERTE {
                    return Err("Die Auswahl enthält mehr als 2000 Werte.".into());
                }
                b.werte.push(wert.to_owned());
                false
            }
            "pattern" => {
                b.muster.push(Muster::neu(wert)?);
                false
            }
            "length" => b.laenge.replace(laenge(wert)?).is_some(),
            "minLength" => b.min_laenge.replace(laenge(wert)?).is_some(),
            "maxLength" => b.max_laenge.replace(laenge(wert)?).is_some(),
            "minInclusive" | "minExclusive" => b
                .min
                .replace(Grenze::neu(wert, f.name == "minInclusive")?)
                .is_some(),
            "maxInclusive" | "maxExclusive" => b
                .max
                .replace(Grenze::neu(wert, f.name == "maxInclusive")?)
                .is_some(),
            n => {
                return Err(format!(
                    "Die Einschränkung {} wird nicht unterstützt.",
                    kurz(n)
                ))
            }
        };
        if doppelt {
            return Err(format!("Die Einschränkung {} steht mehrfach.", f.name));
        }
    }
    if b == Einschraenkung::default() {
        return Err(format!("Die Einschränkung zu {} ist leer.", k.name));
    }
    Ok(Vorgabe::Bereich(b))
}
fn laenge(s: &str) -> Result<usize, String> {
    s.parse()
        .map_err(|_| "Eine Textlänge ist keine ganze Zahl.".into())
}
