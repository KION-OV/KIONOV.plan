//! XML aus fremden IDS-Dateien. Der Baum entsteht nur im Speicher. Größe, Tiefe,
//! Elementzahl und Textlänge sind begrenzt. Dokumenttypen und eigene Entitäten
//! werden vor dem Zerlegen abgewiesen, Verweise nach außen nie geöffnet.
use xml::{
    common::Position,
    reader::{ParserConfig2, XmlEvent},
};

pub(super) const MAX_BYTES: usize = 2 * 1024 * 1024;
pub(super) const MAX_TIEFE: usize = 32;
const MAX_ELEMENTE: usize = 30_000;
const MAX_TEXT: usize = 8 * 1024;
const IDS: &str = "http://standards.buildingsmart.org/IDS";
const XS: &str = "http://www.w3.org/2001/XMLSchema";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Raum {
    Ids,
    Xs,
    Fremd,
}

#[derive(Debug)]
pub(super) struct Knoten {
    pub raum: Raum,
    pub name: String,
    /// Nur Attribute ohne Namensraum. `xsi:schemaLocation` wird nicht verfolgt.
    pub attribute: Vec<(String, String)>,
    pub text: String,
    pub kinder: Vec<Knoten>,
}
impl Knoten {
    pub fn attribut(&self, name: &str) -> Option<&str> {
        self.attribute
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.as_str())
    }
    pub fn ist(&self, raum: Raum, name: &str) -> bool {
        self.raum == raum && self.name == name
    }
    /// Genau ein Kind dieses Namens. Mehrere wären mehrdeutig.
    pub fn einziges(&self, name: &str) -> Result<Option<&Knoten>, String> {
        let mut treffer = self.kinder.iter().filter(|k| k.ist(Raum::Ids, name));
        let erstes = treffer.next();
        if treffer.next().is_some() {
            return Err(format!("Die Angabe {name} steht mehrfach."));
        }
        Ok(erstes)
    }
}

pub(super) fn lesen(bytes: &[u8]) -> Result<Knoten, String> {
    if bytes.len() > MAX_BYTES {
        return Err("Die IDS-Datei ist größer als 2 MiB.".into());
    }
    let raw =
        std::str::from_utf8(bytes).map_err(|_| "Die IDS-Datei ist nicht als UTF-8 gespeichert.")?;
    if raw.contains("<!DOCTYPE") || raw.contains("<!ENTITY") || raw.contains('\0') {
        return Err(
            "Die IDS-Datei enthält einen Dokumenttyp oder eigene Entitäten. Beides wird nicht ausgewertet."
                .into(),
        );
    }
    let mut config = ParserConfig2::new();
    config.max_name_length = 256;
    config.max_attributes = 32;
    config.max_attribute_length = MAX_TEXT;
    config.max_data_length = 64 * 1024;
    config.max_entity_expansion_length = MAX_TEXT;
    config.max_entity_expansion_depth = 1;
    config.allow_multiple_root_elements = false;
    let mut stapel = Vec::<Knoten>::new();
    let mut wurzel = None;
    let mut elemente = 0usize;
    for ereignis in config.create_reader(raw.as_bytes()) {
        let ereignis = ereignis.map_err(|e| {
            format!(
                "Die IDS-Datei ist kein gültiges XML. Fehler in Zeile {}.",
                e.position().row + 1
            )
        })?;
        match ereignis {
            XmlEvent::StartElement {
                name, attributes, ..
            } => {
                elemente += 1;
                if elemente > MAX_ELEMENTE {
                    return Err("Die IDS-Datei enthält mehr als 30.000 Elemente.".into());
                }
                if stapel.len() >= MAX_TIEFE {
                    return Err("Die IDS-Datei ist tiefer als 32 Ebenen verschachtelt.".into());
                }
                stapel.push(Knoten {
                    raum: match name.namespace.as_deref() {
                        Some(IDS) => Raum::Ids,
                        Some(XS) => Raum::Xs,
                        _ => Raum::Fremd,
                    },
                    name: name.local_name,
                    attribute: attributes
                        .into_iter()
                        .filter(|a| a.name.namespace.is_none())
                        .map(|a| (a.name.local_name, a.value))
                        .collect(),
                    text: String::new(),
                    kinder: Vec::new(),
                });
            }
            XmlEvent::EndElement { .. } => {
                let fertig = stapel
                    .pop()
                    .ok_or("Die IDS-Datei ist fehlerhaft verschachtelt.")?;
                match stapel.last_mut() {
                    Some(eltern) => eltern.kinder.push(fertig),
                    None => wurzel = Some(fertig),
                }
            }
            XmlEvent::Characters(s) | XmlEvent::CData(s) => {
                if let Some(k) = stapel.last_mut() {
                    if k.text.len() + s.len() > MAX_TEXT {
                        return Err("Ein Text in der IDS-Datei ist länger als 8 KiB.".into());
                    }
                    k.text.push_str(&s);
                }
            }
            _ => {}
        }
    }
    wurzel.ok_or_else(|| "Die IDS-Datei ist leer.".into())
}
