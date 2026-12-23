//! Sachangaben einer IFC-Datei für die IDS-Prüfung, unabhängig von Geometrie.
//!
//! Was hier nicht eindeutig lesbar ist, bleibt als „nicht lesbar“ erhalten. Die
//! Prüfung kann es dann von einer fehlenden Angabe unterscheiden.
use super::{einheit::Einheiten, wert::Vorgabe};
use ifc_lite_core::{
    attribute_names_for_schema, declared_schema_bounded, decode_ifc_string, entity_info_for_schema,
    is_subtype_of_for_schema, parse_entity, EntityScanner, Token,
};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    sync::atomic::{AtomicBool, Ordering},
};

mod bezug;
pub(super) use bezug::Weg;

const MAX_ZUORDNUNGEN: usize = 2_000_000;

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Roh {
    Text(String),
    Zahl(f64),
    Ganz(i64),
    Wahr(bool),
}
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Angabe {
    /// IFC-Datentyp in Großbuchstaben. Bei Attributen ohne Typangabe leer.
    pub typ: String,
    pub wert: Roh,
    /// Eigene Einheit an der Eigenschaft oder Menge.
    pub einheit: Option<u32>,
}
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Inhalt {
    Leer,
    Einzeln(Angabe),
    /// Auswahl, Liste oder beide Spalten einer Tabelle.
    Mehrere(Vec<Angabe>),
    Grenzen {
        unten: Option<Angabe>,
        oben: Option<Angabe>,
    },
    NichtLesbar(&'static str),
}
#[derive(Debug)]
pub(super) struct Eigenschaft {
    pub name: String,
    pub inhalt: Inhalt,
    /// IfcPropertyEnumeration. Sie kann die Einheit der Auswahl festlegen.
    auswahl: Option<u32>,
}
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Feld {
    Leer,
    Wert(Angabe),
    Verweis,
    Liste { leer: bool },
    Abgeleitet,
    NichtLesbar,
}
struct Satz {
    name: String,
    eigenschaften: Vec<u32>,
    lesbar: bool,
}
pub(super) struct Objekt {
    pub guid: String,
    pub name: String,
    pub klasse: String,
    namen: &'static [&'static str],
    felder: Vec<Feld>,
    saetze: Vec<u32>,
    typ: Option<usize>,
    bezug: bezug::Bezug,
}
/// Ein zutreffender Eigenschaftssatz mit den Angaben, die für das Bauteil gelten.
pub(super) struct Fund<'a> {
    pub satz: &'a str,
    pub lesbar: bool,
    pub eigenschaften: Vec<&'a Eigenschaft>,
}
pub(crate) struct Modell {
    pub(super) schema: String,
    pub(super) objekte: Vec<Objekt>,
    /// Klassen der Datei, die keine Bauteile, Typen oder Räume beschreiben.
    pub(super) andere: BTreeSet<String>,
    pub(super) hinweise: Vec<String>,
    pub(super) einheiten: Einheiten,
    saetze: HashMap<u32, Satz>,
    eigenschaften: HashMap<u32, Eigenschaft>,
    bezuege: bezug::Bezuege,
}

#[derive(Clone, Copy)]
enum Rolle {
    Objekt(&'static [&'static str], bool),
    Satz,
    FremderSatz,
    Eigenschaft,
    Beziehung,
    /// Material, Klassifikation und Zugehörigkeit, siehe [`bezug`].
    Bezug,
    Einheit,
    Sonst,
}
fn rolle(schema: &str, klasse: &str) -> Rolle {
    let ist = |oben: &str| is_subtype_of_for_schema(schema, klasse, oben);
    match klasse {
        "IFCPROPERTYSET" | "IFCELEMENTQUANTITY" => Rolle::Satz,
        "IFCRELDEFINESBYPROPERTIES" | "IFCRELDEFINESBYTYPE" | "IFCRELOVERRIDESPROPERTIES" => {
            Rolle::Beziehung
        }
        "IFCPROPERTYENUMERATION"
        | "IFCUNITASSIGNMENT"
        | "IFCSIUNIT"
        | "IFCCONVERSIONBASEDUNIT"
        | "IFCCONVERSIONBASEDUNITWITHOFFSET"
        | "IFCCONTEXTDEPENDENTUNIT"
        | "IFCMEASUREWITHUNIT"
        | "IFCDERIVEDUNIT"
        | "IFCDERIVEDUNITELEMENT" => Rolle::Einheit,
        _ if bezug::gemeint(klasse) => Rolle::Bezug,
        _ if ist("IfcObjectDefinition") => attribute_names_for_schema(schema, klasse)
            .map_or(Rolle::Sonst, |n| Rolle::Objekt(n, ist("IfcTypeObject"))),
        _ if ist("IfcPropertySetDefinition") => Rolle::FremderSatz,
        _ if ist("IfcProperty") || ist("IfcPhysicalQuantity") => Rolle::Eigenschaft,
        _ => Rolle::Sonst,
    }
}

fn verweis(t: Option<&Token>) -> Option<u32> {
    match t {
        Some(Token::EntityRef(n)) => Some(*n),
        _ => None,
    }
}
/// Auch die Mengenschreibweise `IFCPROPERTYSETDEFINITIONSET((#1,#2))`.
fn verweise(t: Option<&Token>, ziel: &mut Vec<u32>) {
    match t {
        Some(Token::EntityRef(n)) => ziel.push(*n),
        Some(Token::List(l) | Token::TypedValue(_, l)) => {
            for t in l {
                verweise(Some(t), ziel);
            }
        }
        _ => {}
    }
}
fn text(t: Option<&Token>) -> String {
    match t {
        Some(Token::String(raw)) => {
            decode_ifc_string(&String::from_utf8_lossy(raw).replace("''", "'")).into_owned()
        }
        _ => String::new(),
    }
}
/// `Ok(None)` steht für einen unbekannten Wahrheitswert. IDS behandelt ihn wie
/// eine Angabe ohne Wert.
fn roh(t: &Token) -> Result<Option<Roh>, ()> {
    Ok(Some(match t {
        Token::String(_) => Roh::Text(text(Some(t))),
        Token::Integer(n) => Roh::Ganz(*n),
        Token::Float(v) if v.is_finite() => Roh::Zahl(*v),
        Token::Enum(raw) => match String::from_utf8_lossy(raw).to_ascii_uppercase().as_str() {
            "T" => Roh::Wahr(true),
            "F" => Roh::Wahr(false),
            "U" => return Ok(None),
            s => Roh::Text(s.to_owned()),
        },
        Token::Null => return Ok(None),
        _ => return Err(()),
    }))
}
fn feld(t: &Token) -> Feld {
    match t {
        Token::Null => Feld::Leer,
        Token::Derived => Feld::Abgeleitet,
        Token::EntityRef(_) => Feld::Verweis,
        Token::List(l) => Feld::Liste { leer: l.is_empty() },
        Token::TypedValue(..) => match typisiert(t, None) {
            Ok(Some(a)) => Feld::Wert(a),
            Ok(None) => Feld::Leer,
            Err(()) => Feld::NichtLesbar,
        },
        _ => match roh(t) {
            Ok(Some(wert)) => Feld::Wert(Angabe {
                typ: String::new(),
                wert,
                einheit: None,
            }),
            Ok(None) => Feld::Leer,
            Err(()) => Feld::NichtLesbar,
        },
    }
}
fn typisiert(t: &Token, einheit: Option<u32>) -> Result<Option<Angabe>, ()> {
    match t {
        Token::Null => Ok(None),
        Token::TypedValue(typ, innen) => match innen.as_slice() {
            [wert] => Ok(roh(wert)?.map(|wert| Angabe {
                typ: String::from_utf8_lossy(typ).to_ascii_uppercase(),
                wert,
                einheit,
            })),
            _ => Err(()),
        },
        // Ohne Typangabe ist der Datentyp der Eigenschaft nicht prüfbar.
        _ => Err(()),
    }
}
fn liste(t: Option<&Token>, einheit: Option<u32>, ziel: &mut Vec<Angabe>) -> Result<(), ()> {
    match t {
        None | Some(Token::Null) => Ok(()),
        Some(Token::List(l)) => {
            for t in l {
                ziel.extend(typisiert(t, einheit)?);
            }
            Ok(())
        }
        Some(_) => Err(()),
    }
}
/// Mengen tragen ihren Datentyp in der Klasse, nicht am Wert.
fn menge(klasse: &str) -> Option<&'static str> {
    Some(match klasse {
        "IFCQUANTITYLENGTH" => "IFCLENGTHMEASURE",
        "IFCQUANTITYAREA" => "IFCAREAMEASURE",
        "IFCQUANTITYVOLUME" => "IFCVOLUMEMEASURE",
        "IFCQUANTITYCOUNT" => "IFCCOUNTMEASURE",
        "IFCQUANTITYWEIGHT" => "IFCMASSMEASURE",
        "IFCQUANTITYTIME" => "IFCTIMEMEASURE",
        "IFCQUANTITYNUMBER" => "IFCNUMERICMEASURE",
        _ => return None,
    })
}
fn inhalt(klasse: &str, t: &[Token]) -> Inhalt {
    let unklar = Inhalt::NichtLesbar("Der Wert in der IFC-Datei ist nicht eindeutig lesbar.");
    if let Some(typ) = menge(klasse) {
        return match t.get(3).map(roh) {
            Some(Ok(Some(wert @ (Roh::Zahl(_) | Roh::Ganz(_))))) => Inhalt::Einzeln(Angabe {
                typ: typ.into(),
                wert,
                einheit: verweis(t.get(2)),
            }),
            _ => unklar,
        };
    }
    let eines =
        |i: usize, einheit: Option<u32>| t.get(i).map_or(Ok(None), |t| typisiert(t, einheit));
    let mut werte = Vec::new();
    let gelesen = match klasse {
        "IFCPROPERTYSINGLEVALUE" => {
            return match eines(2, verweis(t.get(3))) {
                Ok(Some(a)) => Inhalt::Einzeln(a),
                Ok(None) => Inhalt::Leer,
                Err(()) => unklar,
            }
        }
        "IFCPROPERTYBOUNDEDVALUE" => {
            let einheit = verweis(t.get(4));
            return match (eines(3, einheit), eines(2, einheit)) {
                (Ok(None), Ok(None)) => Inhalt::Leer,
                (Ok(unten), Ok(oben)) => Inhalt::Grenzen { unten, oben },
                _ => unklar,
            };
        }
        "IFCPROPERTYENUMERATEDVALUE" => liste(t.get(2), None, &mut werte),
        "IFCPROPERTYLISTVALUE" => liste(t.get(2), verweis(t.get(3)), &mut werte),
        "IFCPROPERTYTABLEVALUE" => liste(t.get(2), verweis(t.get(5)), &mut werte)
            .and_then(|()| liste(t.get(3), verweis(t.get(6)), &mut werte)),
        _ => {
            return Inhalt::NichtLesbar(
                "Zusammengesetzte Eigenschaften und Verweise werden hier nicht geprüft.",
            )
        }
    };
    match gelesen {
        Err(()) => unklar,
        Ok(()) if werte.is_empty() => Inhalt::Leer,
        Ok(()) => Inhalt::Mehrere(werte),
    }
}

impl Modell {
    /// Setzt voraus, dass `ifc_check::read` die Datei bereits angenommen hat.
    /// Dort sind Größe, Klammertiefe und Kennungen begrenzt.
    pub(crate) fn lesen(data: &[u8], stop: &AtomicBool) -> Result<Self, String> {
        let schema =
            declared_schema_bounded(data).ok_or("In der IFC-Datei fehlt die Angabe zum Schema.")?;
        let mut m = Self {
            schema,
            objekte: Vec::new(),
            andere: BTreeSet::new(),
            hinweise: Vec::new(),
            einheiten: Einheiten::default(),
            saetze: HashMap::new(),
            eigenschaften: HashMap::new(),
            bezuege: bezug::Bezuege::default(),
        };
        let mut rollen = HashMap::<&str, (Rolle, String)>::new();
        let mut schritte = HashMap::<u32, usize>::new();
        let mut auswahl_einheiten = HashMap::<u32, u32>::new();
        let mut angaben = Vec::<(Vec<u32>, Vec<u32>)>::new();
        let mut typen = Vec::<(Vec<u32>, Option<u32>)>::new();
        let mut scan = EntityScanner::new(data);
        while let Some((id, raw, a, b)) = scan.next_entity() {
            if stop.load(Ordering::Relaxed) {
                return Err("Abgebrochen.".into());
            }
            let (rolle, klasse) = rollen.entry(raw).or_insert_with(|| {
                let klasse = raw.to_ascii_uppercase();
                (rolle(&m.schema, &klasse), klasse)
            });
            let klasse = klasse.as_str();
            if !matches!(rolle, Rolle::Objekt(..)) && !m.andere.contains(klasse) {
                m.andere.insert(klasse.to_owned());
            }
            if matches!(rolle, Rolle::Sonst) {
                continue;
            }
            let (_, _, t) = parse_entity(&data[a..b])
                .map_err(|_| format!("Der IFC-Eintrag #{id} ist nicht lesbar."))?;
            match *rolle {
                Rolle::Objekt(namen, typ) => {
                    if klasse == "IFCPROJECT" {
                        m.einheiten.merken(&m.schema, id, klasse, &t);
                    }
                    let mut saetze = Vec::new();
                    if typ {
                        verweise(t.get(5), &mut saetze);
                    }
                    schritte.insert(id, m.objekte.len());
                    m.objekte.push(Objekt {
                        guid: text(t.first()),
                        name: text(t.get(2)),
                        klasse: klasse.to_owned(),
                        namen,
                        felder: t.iter().take(namen.len()).map(feld).collect(),
                        saetze,
                        typ: None,
                        bezug: bezug::Bezug::default(),
                    });
                }
                Rolle::Satz => {
                    let ix = if klasse == "IFCPROPERTYSET" { 4 } else { 5 };
                    let mut eigenschaften = Vec::new();
                    verweise(t.get(ix), &mut eigenschaften);
                    m.saetze.insert(
                        id,
                        Satz {
                            name: text(t.get(2)),
                            eigenschaften,
                            lesbar: true,
                        },
                    );
                }
                Rolle::FremderSatz => {
                    m.saetze.insert(
                        id,
                        Satz {
                            name: text(t.get(2)),
                            eigenschaften: Vec::new(),
                            lesbar: false,
                        },
                    );
                }
                Rolle::Eigenschaft => {
                    m.eigenschaften.insert(
                        id,
                        Eigenschaft {
                            name: text(t.first()),
                            inhalt: inhalt(klasse, &t),
                            auswahl: verweis(t.get(3))
                                .filter(|_| klasse == "IFCPROPERTYENUMERATEDVALUE"),
                        },
                    );
                }
                Rolle::Beziehung => {
                    let mut teile = Vec::new();
                    verweise(t.get(4), &mut teile);
                    if klasse == "IFCRELDEFINESBYTYPE" {
                        typen.push((teile, verweis(t.get(5))));
                    } else {
                        if klasse == "IFCRELOVERRIDESPROPERTIES" {
                            m.hinweis("Überschriebene Eigenschaften aus IFC2X3 zählen wie eigene Eigenschaftssätze.");
                        }
                        let mut saetze = Vec::new();
                        verweise(t.get(5), &mut saetze);
                        angaben.push((teile, saetze));
                    }
                }
                Rolle::Bezug => m.bezuege.merken(&m.schema, id, klasse, &t),
                Rolle::Einheit if klasse == "IFCPROPERTYENUMERATION" => {
                    if let Some(einheit) = verweis(t.get(2)) {
                        auswahl_einheiten.insert(id, einheit);
                    }
                }
                Rolle::Einheit => m.einheiten.merken(&m.schema, id, klasse, &t),
                Rolle::Sonst => {}
            }
        }
        m.einheiten.abschliessen();
        m.bezuege.abschliessen(&schritte, &mut m.objekte, stop)?;
        let mut zuordnungen = 0usize;
        for (teile, saetze) in angaben {
            zuordnungen = zuordnungen.saturating_add(teile.len().saturating_mul(saetze.len()));
            if zuordnungen > MAX_ZUORDNUNGEN || stop.load(Ordering::Relaxed) {
                return Err("Die IFC-Datei enthält zu viele Zuordnungen von Eigenschaften.".into());
            }
            for i in teile.iter().filter_map(|n| schritte.get(n)) {
                m.objekte[*i].saetze.extend(&saetze);
            }
        }
        for (teile, typ) in typen {
            let typ = typ.and_then(|n| schritte.get(&n)).copied();
            for i in teile.iter().filter_map(|n| schritte.get(n)) {
                let alt = m.objekte[*i].typ;
                if typ.is_none() || alt.is_some() && alt != typ {
                    m.hinweis("Mindestens ein Bauteil hat keinen eindeutigen Typ. Geprüft ist der zuerst zugeordnete.");
                }
                m.objekte[*i].typ = alt.or(typ);
            }
        }
        for satz in m.saetze.values_mut() {
            satz.lesbar &= satz
                .eigenschaften
                .iter()
                .all(|n| m.eigenschaften.contains_key(n));
        }
        for e in m.eigenschaften.values_mut() {
            let einheit = e.auswahl.and_then(|n| auswahl_einheiten.get(&n)).copied();
            if let (Some(_), Inhalt::Mehrere(werte)) = (einheit, &mut e.inhalt) {
                for w in werte {
                    w.einheit = einheit;
                }
            }
        }
        Ok(m)
    }
    fn hinweis(&mut self, s: &str) {
        if !self.hinweise.iter().any(|h| h == s) {
            self.hinweise.push(s.into());
        }
    }

    /// Klasse im Schema dieser Datei: `None` unbekannt, `Some(true)` abstrakt.
    pub(super) fn abstrakt(&self, klasse: &str) -> Option<bool> {
        entity_info_for_schema(&self.schema, klasse).map(|i| i.is_abstract)
    }
    /// Alle zutreffenden Sätze. Angaben am Bauteil gehen denen am Typ vor.
    pub(super) fn saetze<'a>(&'a self, o: &'a Objekt, filter: &Vorgabe) -> Vec<Fund<'a>> {
        let mut funde = BTreeMap::<&str, Fund>::new();
        let typ = o.typ.map(|i| &self.objekte[i]);
        for quelle in std::iter::once(o).chain(typ) {
            // Erst nach der ganzen Quelle übernehmen. Sonst würde ein zweiter
            // Satz gleichen Namens am selben Bauteil stillschweigend verdeckt.
            let mut neu = Vec::new();
            for satz in quelle.saetze.iter().filter_map(|n| self.saetze.get(n)) {
                if !filter.trifft(&satz.name) {
                    continue;
                }
                let fund = funde.entry(&satz.name).or_insert_with(|| Fund {
                    satz: &satz.name,
                    lesbar: true,
                    eigenschaften: Vec::new(),
                });
                fund.lesbar &= satz.lesbar;
                for e in satz
                    .eigenschaften
                    .iter()
                    .filter_map(|n| self.eigenschaften.get(n))
                {
                    if !fund.eigenschaften.iter().any(|alt| alt.name == e.name) {
                        neu.push((satz.name.as_str(), e));
                    }
                }
            }
            for (name, e) in neu {
                if let Some(f) = funde.get_mut(name) {
                    f.eigenschaften.push(e);
                }
            }
        }
        funde.into_values().collect()
    }
    /// Vordefinierter Typ, bei eigener Festlegung zusätzlich deren Name.
    pub(super) fn vordefiniert(&self, o: &Objekt) -> Vec<String> {
        let mut rest = Vec::new();
        let typ = o.typ.map(|i| &self.objekte[i]);
        for quelle in std::iter::once(o).chain(typ) {
            let Some(Feld::Wert(Angabe {
                wert: Roh::Text(art),
                ..
            })) = quelle.feld("PredefinedType")
            else {
                continue;
            };
            if art == "NOTDEFINED" {
                rest = vec![art.clone()];
                continue;
            }
            let mut arten = vec![art.clone()];
            if art == "USERDEFINED" {
                let eigene = ["ObjectType", "ElementType", "ProcessType", "ResourceType"];
                for name in eigene {
                    if let Some(Feld::Wert(Angabe {
                        wert: Roh::Text(s), ..
                    })) = quelle.feld(name)
                    {
                        arten.push(s.clone());
                    }
                }
            }
            return arten;
        }
        rest
    }
}
impl Objekt {
    pub(super) fn feld(&self, name: &str) -> Option<&Feld> {
        self.felder().find(|(n, _)| *n == name).map(|(_, f)| f)
    }
    pub(super) fn felder(&self) -> impl Iterator<Item = (&'static str, &Feld)> {
        self.namen.iter().copied().zip(&self.felder)
    }
}
