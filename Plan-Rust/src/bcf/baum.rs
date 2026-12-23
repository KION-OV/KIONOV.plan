//! XML-Baum für den Rückweg. Reihenfolge, Attribute, Namensräume, Kommentare
//! und Verarbeitungsanweisungen bleiben erhalten. Nicht erhalten bleiben die
//! Schreibweise von Zeichenverweisen, die Art der Anführungszeichen und der
//! Unterschied zwischen `<a/>` und `<a></a>`. Inhaltlich ist das gleichwertig.
use std::collections::BTreeMap;

const MAX_BYTES: usize = 2 * 1024 * 1024;
const MAX_ELEMENTE: usize = 30_000;
const MAX_TIEFE: usize = 48;
const MAX_ATTRIBUTE: usize = 80;

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Knoten {
    Element(Element),
    Text(String),
    Cdata(String),
    Kommentar(String),
    Anweisung(String, Option<String>),
}
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Element {
    /// Name wie in der Datei, gegebenenfalls mit Präfix.
    pub name: String,
    /// Namensraumangaben stehen vor den übrigen Attributen.
    pub attribute: Vec<(String, String)>,
    pub inhalt: Vec<Knoten>,
}
/// Ein Dokument mit genau einem Wurzelelement.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Dokument {
    knoten: Vec<Knoten>,
}

fn leerraum(k: &Knoten) -> bool {
    matches!(k, Knoten::Text(t) if t.chars().all(char::is_whitespace))
}

impl Element {
    pub fn neu(name: &str) -> Self {
        Self {
            name: name.into(),
            ..Default::default()
        }
    }
    pub fn mit_text(name: &str, text: &str) -> Self {
        let mut e = Self::neu(name);
        e.setze_text(text);
        e
    }
    pub fn mit(mut self, name: &str, wert: &str) -> Self {
        self.setze_attribut(name, wert);
        self
    }
    pub fn mit_kind(mut self, kind: Element) -> Self {
        self.inhalt.push(Knoten::Element(kind));
        self
    }
    pub fn attribut(&self, name: &str) -> &str {
        self.attribute
            .iter()
            .find(|(n, _)| n == name)
            .map_or("", |(_, w)| w.as_str())
    }
    pub fn setze_attribut(&mut self, name: &str, wert: &str) {
        match self.attribute.iter_mut().find(|(n, _)| n == name) {
            Some((_, alt)) => *alt = wert.into(),
            None => self.attribute.push((name.into(), wert.into())),
        }
    }
    pub fn elemente(&self) -> impl Iterator<Item = &Element> {
        self.inhalt.iter().filter_map(|k| match k {
            Knoten::Element(e) => Some(e),
            _ => None,
        })
    }
    pub fn kind(&self, name: &str) -> Option<&Element> {
        self.elemente().find(|e| e.name == name)
    }
    pub fn kind_mut(&mut self, name: &str) -> Option<&mut Element> {
        self.inhalt.iter_mut().find_map(|k| match k {
            Knoten::Element(e) if e.name == name => Some(e),
            _ => None,
        })
    }
    pub fn text(&self) -> String {
        let mut aus = String::new();
        for k in &self.inhalt {
            if let Knoten::Text(t) | Knoten::Cdata(t) = k {
                aus.push_str(t);
            }
        }
        aus.trim().into()
    }
    pub fn feld(&self, name: &str) -> String {
        self.kind(name).map_or_else(String::new, Element::text)
    }
    fn setze_text(&mut self, text: &str) {
        self.inhalt.clear();
        if !text.is_empty() {
            self.inhalt.push(Knoten::Text(text.into()));
        }
    }
    /// Fügt ein Element an der Stelle ein, die das Schema mit `folge` vorgibt.
    /// Unbekannte Nachbarn bleiben stehen, der Einzug wird übernommen.
    pub fn einsetzen(&mut self, neu: Element, folge: &[&str]) {
        let rang = |name: &str| folge.iter().position(|f| *f == name);
        let eigen = rang(&neu.name).unwrap_or(folge.len());
        let nach = self.inhalt.iter().rposition(
            |k| matches!(k, Knoten::Element(e) if rang(&e.name).is_some_and(|r| r <= eigen)),
        );
        let stelle = nach.map_or(0, |i| i + 1);
        let vorlage = match nach {
            Some(i) => i.checked_sub(1),
            None => Some(0),
        };
        let einzug = vorlage
            .and_then(|i| self.inhalt.get(i))
            .filter(|k| leerraum(k))
            .cloned();
        self.inhalt.insert(stelle, Knoten::Element(neu));
        if let Some(e) = einzug {
            self.inhalt.insert(stelle, e);
        }
    }
    pub fn setze_feld(&mut self, name: &str, text: &str, folge: &[&str]) {
        if let Some(e) = self.kind_mut(name) {
            e.setze_text(text);
        } else {
            self.einsetzen(Element::mit_text(name, text), folge);
        }
    }
    /// Alle Elemente in Dokumentreihenfolge, dieses eingeschlossen.
    pub fn besuchen<'a, F: FnMut(&'a Element)>(&'a self, f: &mut F) {
        f(self);
        for e in self.elemente() {
            e.besuchen(f);
        }
    }
    fn schreiben(&self, aus: &mut String) {
        aus.push('<');
        aus.push_str(&self.name);
        for (n, w) in &self.attribute {
            aus.push(' ');
            aus.push_str(n);
            aus.push_str("=\"");
            maskieren(w, true, aus);
            aus.push('"');
        }
        if self.inhalt.is_empty() {
            aus.push_str("/>");
            return;
        }
        aus.push('>');
        for k in &self.inhalt {
            k.schreiben(aus);
        }
        aus.push_str("</");
        aus.push_str(&self.name);
        aus.push('>');
    }
}
impl Knoten {
    fn schreiben(&self, aus: &mut String) {
        match self {
            Self::Element(e) => e.schreiben(aus),
            Self::Text(t) => maskieren(t, false, aus),
            Self::Cdata(t) => {
                aus.push_str("<![CDATA[");
                aus.push_str(t);
                aus.push_str("]]>");
            }
            Self::Kommentar(t) => {
                aus.push_str("<!--");
                aus.push_str(t);
                aus.push_str("-->");
            }
            Self::Anweisung(n, daten) => {
                aus.push_str("<?");
                aus.push_str(n);
                if let Some(d) = daten {
                    aus.push(' ');
                    aus.push_str(d);
                }
                aus.push_str("?>");
            }
        }
    }
}
fn maskieren(s: &str, attribut: bool, aus: &mut String) {
    for c in s.chars() {
        match c {
            '&' => aus.push_str("&amp;"),
            '<' => aus.push_str("&lt;"),
            '>' => aus.push_str("&gt;"),
            '"' if attribut => aus.push_str("&quot;"),
            '\n' if attribut => aus.push_str("&#10;"),
            '\t' if attribut => aus.push_str("&#9;"),
            '\r' => aus.push_str("&#13;"),
            c => aus.push(c),
        }
    }
}

impl Dokument {
    pub fn neu(wurzel: Element) -> Self {
        Self {
            knoten: vec![Knoten::Element(wurzel)],
        }
    }
    pub fn wurzel(&self) -> &Element {
        self.knoten
            .iter()
            .find_map(|k| match k {
                Knoten::Element(e) => Some(e),
                _ => None,
            })
            .expect("Beim Lesen geprüftes Wurzelelement")
    }
    pub fn wurzel_mut(&mut self) -> &mut Element {
        self.knoten
            .iter_mut()
            .find_map(|k| match k {
                Knoten::Element(e) => Some(e),
                _ => None,
            })
            .expect("Beim Lesen geprüftes Wurzelelement")
    }
    pub fn schreiben(&self) -> Vec<u8> {
        let mut aus = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
        for k in &self.knoten {
            k.schreiben(&mut aus);
        }
        aus.push('\n');
        aus.into_bytes()
    }
    pub fn lesen(bytes: &[u8]) -> Result<Self, String> {
        use xml::name::OwnedName;
        use xml::reader::{ParserConfig2, XmlEvent};
        if bytes.len() > MAX_BYTES {
            return Err("XML-Datei größer als 2 MiB.".into());
        }
        let roh = std::str::from_utf8(bytes).map_err(|_| "Die XML-Datei ist kein UTF-8.")?;
        let roh = roh.strip_prefix('\u{feff}').unwrap_or(roh);
        // Ohne Dokumenttyp gibt es weder eigene noch externe Entitäten.
        if roh.contains("<!DOCTYPE") || roh.contains("<!ENTITY") || roh.contains('\0') {
            return Err("XML mit Dokumenttyp oder eigenen Entitäten wird nicht gelesen.".into());
        }
        // Zeilenenden wie im XML-Standard vereinheitlichen. Ein `&#13;` bleibt.
        let text = roh.replace("\r\n", "\n").replace('\r', "\n");
        let voll = |n: &OwnedName| match &n.prefix {
            Some(p) if !p.is_empty() => format!("{p}:{}", n.local_name),
            _ => n.local_name.clone(),
        };
        let mut config = ParserConfig2::new().ignore_comments(false);
        config.max_name_length = 512;
        config.max_attributes = MAX_ATTRIBUTE;
        config.max_attribute_length = 8192;
        config.max_data_length = 128 * 1024;
        config.max_entity_expansion_depth = 1;
        let mut stapel = vec![Element::default()];
        let mut raeume: Vec<BTreeMap<String, String>> = vec![BTreeMap::new()];
        let mut anzahl = 0;
        for ereignis in config.create_reader(text.as_bytes()) {
            let knoten = match ereignis.map_err(|_| "Das XML ist ungültig.")? {
                XmlEvent::StartDocument { encoding, .. } => {
                    if !encoding.eq_ignore_ascii_case("utf-8") {
                        return Err("BCF-Dateien müssen in UTF-8 vorliegen.".into());
                    }
                    continue;
                }
                XmlEvent::StartElement {
                    name,
                    attributes,
                    namespace,
                } => {
                    anzahl += 1;
                    if anzahl > MAX_ELEMENTE
                        || stapel.len() > MAX_TIEFE
                        || namespace.0.len() > MAX_ATTRIBUTE
                    {
                        return Err("Die XML-Struktur ist zu umfangreich.".into());
                    }
                    let aussen = raeume.last().ok_or("Fehlerhafte Verschachtelung.")?;
                    let mut e = Element::neu(&voll(&name));
                    // xml-rs meldet alle geltenden Namensräume. Nur die hier
                    // neuen Angaben gehören zu diesem Element.
                    for (kurz, uri) in &namespace.0 {
                        if kurz == "xml" || kurz == "xmlns" {
                            continue;
                        }
                        if aussen.get(kurz).map_or("", String::as_str) != uri.as_str() {
                            let n = if kurz.is_empty() {
                                "xmlns".to_string()
                            } else {
                                format!("xmlns:{kurz}")
                            };
                            e.attribute.push((n, uri.clone()));
                        }
                    }
                    for a in attributes {
                        e.attribute.push((voll(&a.name), a.value));
                    }
                    raeume.push(namespace.0);
                    stapel.push(e);
                    continue;
                }
                XmlEvent::EndElement { .. } => {
                    raeume.pop();
                    Knoten::Element(stapel.pop().ok_or("Fehlerhafte Verschachtelung.")?)
                }
                XmlEvent::Characters(t) | XmlEvent::Whitespace(t) => Knoten::Text(t),
                XmlEvent::CData(t) => Knoten::Cdata(t),
                XmlEvent::Comment(t) => Knoten::Kommentar(t),
                XmlEvent::ProcessingInstruction { name, data } => Knoten::Anweisung(name, data),
                XmlEvent::EndDocument => continue,
            };
            stapel
                .last_mut()
                .ok_or("Fehlerhafte Verschachtelung.")?
                .inhalt
                .push(knoten);
        }
        let wurzel = stapel.pop().ok_or("Fehlerhafte Verschachtelung.")?;
        if !stapel.is_empty() || wurzel.elemente().count() != 1 {
            return Err("Ein XML-Dokument braucht genau ein Wurzelelement.".into());
        }
        Ok(Self {
            knoten: wurzel.inhalt,
        })
    }
}
