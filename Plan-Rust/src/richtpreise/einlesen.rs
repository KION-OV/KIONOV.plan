//! Liest die amtlichen XML-Dateien ein, gepackt als ZIP oder entpackt. Beide
//! Sprachfassungen werden gegeneinander geprüft und zu einem Katalog vereint.
//!
//! In den XML-Dateien wiederholt jede Position den Text aller fünf Ebenen. Aus
//! gut 110 MB je Sprache bleiben so nur wenige Megabyte verschiedener Text.
//! Ein Preis von `0.00` steht dort für „noch nicht veröffentlicht“.
use super::{
    archiv::Archiv,
    katalog::{Katalog, Kopf, Position, Quelldatei, Stufe},
    kodex::{gruppen, zerlegen, Ausgabe},
    preis::{Betrag, Preis},
    R,
};
use sha2::{Digest, Sha256};
use std::{
    collections::{hash_map::Entry, HashMap},
    io::{BufReader, Read},
    sync::atomic::{AtomicBool, AtomicU64, Ordering},
};
use xml::reader::{ParserConfig2, XmlEvent};

const RAUM: &str = "https://prezzario.provincia.bz.it/prezzario.xsd";
/// Entpackte Größe je Sprache. Die Ausgabe 2026 hat 119 MB.
pub(super) const MAX_XML: u64 = 600 * 1024 * 1024;
const MAX_POSITIONEN: usize = 200_000;
const MAX_TEXT: usize = 256 * 1024;
const ABGEBROCHEN: &str = "Das Einlesen wurde abgebrochen.";

/// Fortschritt eines laufenden Imports in entpackten Bytes.
#[derive(Default)]
pub(crate) struct Fortschritt {
    pub gelesen: AtomicU64,
    pub gesamt: AtomicU64,
    pub abbruch: AtomicBool,
}
impl Fortschritt {
    pub fn anteil(&self) -> f32 {
        let gesamt = self.gesamt.load(Ordering::Relaxed).max(1);
        (self.gelesen.load(Ordering::Relaxed) as f32 / gesamt as f32).min(1.)
    }
}
/// Zählt mit und hält auf Wunsch an.
struct Zaehler<'a, L>(L, &'a Fortschritt);
impl<L: Read> Read for Zaehler<'_, L> {
    fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> {
        if self.1.abbruch.load(Ordering::Relaxed) {
            return Err(std::io::Error::other(ABGEBROCHEN));
        }
        let n = self.0.read(b)?;
        self.1.gelesen.fetch_add(n as u64, Ordering::Relaxed);
        Ok(n)
    }
}

/// Eine ausgewählte Datei mit ihrem Namen.
pub(crate) struct Datei {
    pub name: String,
    pub bytes: Vec<u8>,
}

struct RohStufe {
    kodex: Box<str>,
    kurz: Box<str>,
    lang: Box<str>,
}
struct RohPosition {
    kodex: Box<str>,
    ebenen: [u32; 5],
    einheit: u16,
    preis: Preis,
    umweltkriterien: bool,
}
/// Eine Sprachfassung vor dem Vereinen.
#[derive(Default)]
struct Roh {
    jahr: u16,
    fassung: u16,
    herausgeber: String,
    lizenz: String,
    stufen: Vec<RohStufe>,
    einheiten: Vec<Box<str>>,
    positionen: Vec<RohPosition>,
}
impl Roh {
    /// Die Dateien nennen ihre Sprache nicht. Die Einheiten verraten sie.
    fn italienisch(&self) -> R<bool> {
        let hat = |namen: &[&str]| self.einheiten.iter().any(|e| namen.contains(&&**e));
        match (hat(&["St", "Nr", "psch"]), hat(&["cad", "nr", "a c"])) {
            (true, false) => Ok(false),
            (false, true) => Ok(true),
            _ => Err("Die Sprache einer Datei ist nicht erkennbar.".into()),
        }
    }
}

/// Betrag oder Prozentsatz mit höchstens zwei Nachkommastellen in Hundertstel.
/// Leer heißt nicht angegeben.
fn hundertstel(text: &str) -> R<Option<i64>> {
    let t = text.trim();
    if t.is_empty() {
        return Ok(None);
    }
    let falsch = || format!("Der Wert „{t}“ ist keine Zahl mit zwei Nachkommastellen.");
    let (minus, z) = t.strip_prefix('-').map_or((false, t), |r| (true, r));
    let (ganz, rest) = z.split_once('.').unwrap_or((z, ""));
    let ziffern = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
    if ganz.is_empty() || ganz.len() > 12 || rest.len() > 2 || !ziffern(ganz) || !ziffern(rest) {
        return Err(falsch());
    }
    let wert = format!("{ganz}{rest:0<2}").parse::<i64>().map_err(|_| falsch())?;
    Ok(Some(if minus { -wert } else { wert }))
}

/// Felder der Position, die gerade gelesen wird.
#[derive(Default)]
struct Offen {
    kodex: String,
    umweltkriterien: bool,
    kurz: [Option<String>; 5],
    lang: [String; 5],
    einheit: String,
    preis: String,
    netto: String,
    spesen: String,
    gewinn: String,
    lohn: String,
    lohn_anteil: String,
    sicherheit: String,
}
impl Offen {
    fn preis(&self) -> R<Preis> {
        // Null steht im Verzeichnis für einen fehlenden Preis.
        let Some(cent) = hundertstel(&self.preis)?.filter(|c| *c != 0) else {
            return Ok(Preis::Fehlt);
        };
        if self.einheit.trim() == "%" {
            return Ok(Preis::Prozent(cent));
        }
        Ok(Preis::Betrag(Betrag {
            cent,
            netto: hundertstel(&self.netto)?,
            spesen: hundertstel(&self.spesen)?,
            gewinn: hundertstel(&self.gewinn)?,
            lohn: hundertstel(&self.lohn)?,
            lohn_anteil: hundertstel(&self.lohn_anteil)?,
            sicherheit: hundertstel(&self.sicherheit)?,
        }))
    }
}

#[derive(Default)]
struct Leser {
    roh: Roh,
    /// Stufen je Kodex. Mehrere gibt es nur, wenn sich Texte widersprechen.
    stufen: HashMap<Box<str>, Vec<u32>>,
    einheiten: HashMap<Box<str>, u16>,
}
impl Leser {
    fn stufe(&mut self, kodex: &str, kurz: &str, lang: &str) -> u32 {
        let kurz = kurz.trim();
        let lang = Some(lang.trim()).filter(|l| *l != kurz).unwrap_or_default();
        let liste = self.stufen.entry(kodex.into()).or_default();
        let alt = liste.iter().copied().find(|i| {
            let s = &self.roh.stufen[*i as usize];
            &*s.kurz == kurz && &*s.lang == lang
        });
        alt.unwrap_or_else(|| {
            let i = self.roh.stufen.len() as u32;
            self.roh.stufen.push(RohStufe {
                kodex: kodex.into(),
                kurz: kurz.into(),
                lang: lang.into(),
            });
            liste.push(i);
            i
        })
    }
    fn aufnehmen(&mut self, o: Offen) -> R<()> {
        let fehler = |t: &str| format!("Position {} · {t}", o.kodex);
        let stamm = zerlegen(&o.kodex)
            .ok_or_else(|| fehler("Der Kodex hat nicht die amtliche Form."))?
            .2;
        if self.roh.positionen.len() >= MAX_POSITIONEN {
            return Err("Die Datei enthält zu viele Positionen.".into());
        }
        let mut ebenen = [0; 5];
        for (i, ziel) in ebenen.iter_mut().enumerate() {
            let kurz = o.kurz[i]
                .as_deref()
                .ok_or_else(|| fehler("Eine Ebene des Textes fehlt."))?;
            *ziel = self.stufe(gruppen(stamm, i + 1), kurz, &o.lang[i]);
        }
        let name = o.einheit.trim();
        if name.is_empty() || name.chars().count() > 20 {
            return Err(fehler("Die Einheit fehlt oder ist unlesbar."));
        }
        let einheit = match self.einheiten.entry(name.into()) {
            Entry::Occupied(e) => *e.get(),
            Entry::Vacant(e) => {
                let i = u16::try_from(self.roh.einheiten.len())
                    .map_err(|_| "Die Datei enthält zu viele Einheiten.")?;
                self.roh.einheiten.push(name.into());
                *e.insert(i)
            }
        };
        let preis = o.preis().map_err(|e| fehler(&e))?;
        self.roh.positionen.push(RohPosition {
            kodex: o.kodex.as_str().into(),
            ebenen,
            einheit,
            preis,
            umweltkriterien: o.umweltkriterien,
        });
        Ok(())
    }
}

fn lesen(quelle: impl Read) -> R<Roh> {
    let mut config = ParserConfig2::new();
    config.max_name_length = 256;
    config.max_attributes = 32;
    config.max_attribute_length = MAX_TEXT;
    config.max_data_length = MAX_TEXT;
    config.max_entity_expansion_length = MAX_TEXT;
    config.max_entity_expansion_depth = 1;
    let mut l = Leser::default();
    let mut offen: Option<Offen> = None;
    let mut analyse = false;
    let mut wurzel = false;
    // Feld, dessen Inhalt gerade gelesen wird.
    let mut feld = String::new();
    for ereignis in config.create_reader(BufReader::with_capacity(1 << 16, quelle)) {
        let ereignis = ereignis.map_err(|e| {
            if e.to_string().contains(ABGEBROCHEN) {
                return ABGEBROCHEN.to_owned();
            }
            let zeile = xml::common::Position::position(&e).row + 1;
            format!("Die Datei ist beschädigt oder kein gültiges XML. Fehler in Zeile {zeile}.")
        })?;
        match ereignis {
            XmlEvent::StartElement { name, attributes, .. } => {
                if name.namespace.as_deref() != Some(RAUM) {
                    return Err("Die Datei ist kein Richtpreisverzeichnis des Landes Südtirol.".into());
                }
                let attribut = |n: &str| {
                    let a = attributes.iter().find(|a| a.name.local_name == n);
                    a.map(|a| a.value.clone())
                };
                let text = |n: &str| attribut(n).unwrap_or_default();
                feld.clear();
                match (name.local_name.as_str(), offen.as_mut()) {
                    ("Prezzario", None) => wurzel = true,
                    ("intestazione", None) => l.roh.herausgeber = text("autore"),
                    ("dettaglio", None) => {
                        let zahl = |n: &str| text(n).trim().parse::<u16>().ok();
                        l.roh.jahr = zahl("anno").ok_or("Das Jahr der Ausgabe fehlt.")?;
                        l.roh.fassung = zahl("versione").ok_or("Die Fassung der Ausgabe fehlt.")?;
                    }
                    ("copyright", None) => l.roh.lizenz = text("tipo"),
                    ("Articolo", None) => {
                        offen = Some(Offen {
                            kodex: text("codice"),
                            umweltkriterien: text("cam") == "1",
                            ..Default::default()
                        });
                    }
                    ("Analisi", Some(_)) => analyse = true,
                    ("incidenzamanodopera", Some(o)) if analyse => {
                        o.lohn = text("valore");
                        o.lohn_anteil = text("percentuale");
                    }
                    ("onerisicurezza", Some(o)) if analyse => o.sicherheit = text("valore"),
                    // Alles andere in der Analyse braucht der Katalog nicht.
                    (_, Some(_)) if analyse => {}
                    (n, Some(o)) => {
                        if let Some(i) = ebene(n) {
                            o.kurz[i] = Some(text("descrizionebreve"));
                        }
                        feld = name.local_name;
                    }
                    _ => {}
                }
            }
            XmlEvent::Characters(s) | XmlEvent::CData(s) if !analyse => {
                let Some(o) = offen.as_mut() else { continue };
                let ziel = match feld.as_str() {
                    "um" => &mut o.einheit,
                    "prezzo" => &mut o.preis,
                    "prezzosenzasgutil" => &mut o.netto,
                    "spesegenerali" => &mut o.spesen,
                    "utilidiimpresa" => &mut o.gewinn,
                    n => match ebene(n) {
                        Some(i) => &mut o.lang[i],
                        None => continue,
                    },
                };
                if ziel.len() + s.len() > MAX_TEXT {
                    return Err(format!("Position {} · Ein Text ist zu lang.", o.kodex));
                }
                ziel.push_str(&s);
            }
            XmlEvent::EndElement { name } => {
                feld.clear();
                match name.local_name.as_str() {
                    "Analisi" => analyse = false,
                    "Articolo" => {
                        if let Some(o) = offen.take() {
                            l.aufnehmen(o)?;
                        }
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }
    if !wurzel || l.roh.jahr == 0 || l.roh.positionen.is_empty() {
        return Err("Die Datei enthält kein vollständiges Richtpreisverzeichnis.".into());
    }
    Ok(l.roh)
}
/// `livello1` bis `livello5` als 0 bis 4.
fn ebene(name: &str) -> Option<usize> {
    let n = name.strip_prefix("livello")?.parse::<usize>().ok()?;
    (1..=5).contains(&n).then(|| n - 1)
}

fn sprachfassung(d: &Datei, f: &Fortschritt) -> R<(Roh, Quelldatei)> {
    let quelle = Quelldatei {
        name: d.name.clone(),
        sha256: format!("{:x}", Sha256::digest(&d.bytes)),
    };
    let roh = if d.bytes.starts_with(b"PK") {
        let a = Archiv::oeffnen(&d.bytes)?;
        f.gesamt.fetch_add(a.laenge, Ordering::Relaxed);
        a.lesen(|r| lesen(Zaehler(r, f)))?
    } else {
        f.gesamt.fetch_add(d.bytes.len() as u64, Ordering::Relaxed);
        lesen(Zaehler(d.bytes.as_slice().take(MAX_XML), f))?
    };
    Ok((roh, quelle))
}

/// Liest beide Sprachfassungen gleichzeitig. Die Reihenfolge ist egal.
pub(crate) fn katalog(dateien: &[Datei; 2], f: &Fortschritt) -> R<Katalog> {
    let [a, b] = dateien;
    let (a, b) = std::thread::scope(|s| {
        let a = s.spawn(|| sprachfassung(a, f));
        (a.join(), sprachfassung(b, f))
    });
    let a = a.map_err(|_| "Das Einlesen ist fehlgeschlagen.")??;
    let b = b?;
    let (de, it) = match (a.0.italienisch()?, b.0.italienisch()?) {
        (false, true) => (a, b),
        (true, false) => (b, a),
        _ => {
            return Err("Beide Dateien haben dieselbe Sprache. Gebraucht werden die deutsche und die italienische Fassung.".into())
        }
    };
    vereinen(de, it)
}

fn vereinen((de, q_de): (Roh, Quelldatei), (it, q_it): (Roh, Quelldatei)) -> R<Katalog> {
    if (de.jahr, de.fassung) != (it.jahr, it.fassung) {
        return Err("Die beiden Dateien gehören zu verschiedenen Ausgaben.".into());
    }
    if de.lizenz != it.lizenz {
        return Err("Die beiden Dateien nennen verschiedene Lizenzen.".into());
    }
    let land = zerlegen(&de.positionen[0].kodex).map_or("", |v| v.0).to_owned();
    let anders: HashMap<&str, &RohPosition> = it.positionen.iter().map(|p| (&*p.kodex, p)).collect();
    if anders.len() != de.positionen.len() || it.positionen.len() != de.positionen.len() {
        return Err("Die beiden Sprachfassungen enthalten nicht dieselben Positionen.".into());
    }
    let mut stufen = Vec::new();
    let mut paare = HashMap::<(u32, u32), u32>::new();
    let mut einheiten = Vec::new();
    let mut masse = HashMap::<(u16, u16), u16>::new();
    let mut positionen = Vec::with_capacity(de.positionen.len());
    for p in &de.positionen {
        let q = *anders.get(&*p.kodex).ok_or_else(|| {
            format!("Die Position {} fehlt in der italienischen Fassung.", p.kodex)
        })?;
        if p.preis != q.preis || p.umweltkriterien != q.umweltkriterien {
            return Err(format!("Die Preise zu {} weichen je nach Sprache ab.", p.kodex));
        }
        let mut ebenen = [0; 5];
        for (i, ziel) in ebenen.iter_mut().enumerate() {
            let paar = (p.ebenen[i], q.ebenen[i]);
            *ziel = *paare.entry(paar).or_insert_with(|| {
                let (a, b) = (&de.stufen[paar.0 as usize], &it.stufen[paar.1 as usize]);
                stufen.push(Stufe {
                    kodex: a.kodex.clone(),
                    kurz: [a.kurz.clone(), b.kurz.clone()],
                    lang: [a.lang.clone(), b.lang.clone()],
                });
                stufen.len() as u32 - 1
            });
        }
        let paar = (p.einheit, q.einheit);
        let einheit = *masse.entry(paar).or_insert_with(|| {
            einheiten.push([
                de.einheiten[paar.0 as usize].clone(),
                it.einheiten[paar.1 as usize].clone(),
            ]);
            einheiten.len() as u16 - 1
        });
        positionen.push(Position {
            kodex: p.kodex.clone(),
            ebenen,
            einheit,
            preis: p.preis.clone(),
            umweltkriterien: p.umweltkriterien,
        });
    }
    let inhalt = serde_json::to_vec(&(&stufen, &einheiten, &positionen)).map_err(|e| e.to_string())?;
    Katalog {
        kopf: Kopf {
            ausgabe: Ausgabe { land, jahr: de.jahr, fassung: de.fassung },
            herausgeber: de.herausgeber.trim().to_owned(),
            lizenz: de.lizenz.trim().to_owned(),
            quellen: [q_de, q_it],
            inhalt: format!("{:x}", Sha256::digest(inhalt)),
        },
        stufen,
        einheiten,
        positionen,
        ..Default::default()
    }
    .fertig()
}

#[cfg(test)]
mod pruefung {
    use super::*;

    #[test]
    fn betraege_werden_genau_gelesen() {
        for (text, soll) in [
            ("46.68", Some(4668)),
            ("0.6", Some(60)),
            ("1234567.8", Some(123_456_780)),
            ("15", Some(1500)),
            ("-3.05", Some(-305)),
            (" 0.00 ", Some(0)),
            ("", None),
        ] {
            assert_eq!(hundertstel(text).unwrap(), soll, "{text}");
        }
        for falsch in ["1,5", "1.234", ".5", "1e3", "NaN", "--1", "1.-5"] {
            assert!(hundertstel(falsch).is_err(), "{falsch}");
        }
    }
}
