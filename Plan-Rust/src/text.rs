//! CAD-14 · Freitext, Hinweistext und Bauteilbeschriftung im Grundriss.
//!
//! Texte sind Planobjekte je Geschoss. Die Schriftgröße steht in
//! Papier-Millimetern. Im Modell wächst ein Text daher mit dem Planmaßstab,
//! auf dem gedruckten Blatt bleibt er gleich groß. Alle Änderungen laufen
//! über [`Auftrag`] und damit über dieselbe zurücknehmbare Fachoperation,
//! egal ob von Hand oder durch einen Agenten.
use crate::{
    detail::Book,
    kern::{Doc, Kind, Pt},
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

mod agent;
pub(crate) mod anordnung;
mod bedienung;
pub(crate) mod bildschirm;
mod leiste;
pub(crate) mod papierbild;
pub(crate) mod schild;
mod versetzen;
pub(crate) mod zeichnen;
#[cfg(test)]
mod plantests;
#[cfg(test)]
mod tests;

pub(crate) use agent::FACHAUFTRAG;
pub(crate) use bedienung::Werkzeug;
pub(crate) use schild::anzahl;
use schild::Handlage;

type R<T> = Result<T, String>;

/// Zeilenabstand als Vielfaches der Schriftgröße.
pub const ZEILE: f64 = 1.25;
/// Abstand zwischen Text und Rahmen als Vielfaches der Schriftgröße.
pub const RAND: f64 = 0.35;
/// Erlaubte Schriftgrößen in Papier-mm.
pub const GROESSEN: [f64; 6] = [1.8, 2.5, 3.5, 5.0, 7.0, 10.0];
const MAX_ZEICHEN: usize = 2000;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Ausrichtung {
    #[default]
    Links,
    Mitte,
    Rechts,
}
impl Ausrichtung {
    pub const ALLE: [Self; 3] = [Self::Links, Self::Mitte, Self::Rechts];
    pub fn titel(self) -> &'static str {
        match self {
            Self::Links => "Links",
            Self::Mitte => "Mitte",
            Self::Rechts => "Rechts",
        }
    }
    /// Lage der Zeile relativ zum Bezugspunkt: -1 links, 0 Mitte, 1 rechts.
    fn faktor(self) -> f64 {
        match self {
            Self::Links => 0.5,
            Self::Mitte => 0.,
            Self::Rechts => -0.5,
        }
    }
}

/// Verknüpfung einer Beschriftung mit dem Modell.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Bezug {
    /// Wand, Tür, Fenster oder anderes Bauteil des Geschosses.
    Bauteil { id: u32 },
    /// Raum, der diesen Punkt enthält.
    Raum { punkt: Pt },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Text {
    pub ebene: usize,
    /// Bezugspunkt in Metern. Bei einer Bauteilbeschriftung der Versatz
    /// zum Anker des Bauteils.
    pub pos: Pt,
    /// Drehung in Grad gegen den Uhrzeigersinn.
    #[serde(default, skip_serializing_if = "null")]
    pub drehung: f64,
    /// Mehrzeiliger Text. Bei einer Beschriftung der zuletzt ermittelte Inhalt.
    pub inhalt: String,
    /// Schriftgröße in Papier-mm.
    pub groesse: f64,
    #[serde(default, skip_serializing_if = "links")]
    pub ausrichtung: Ausrichtung,
    #[serde(default, skip_serializing_if = "nein")]
    pub rahmen: bool,
    /// Zielpunkt der Hinweislinie. Bei einer Beschriftung relativ zum Anker.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hinweis: Option<Pt>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bezug: Option<Bezug>,
}
fn null(v: &f64) -> bool {
    *v == 0.
}
fn links(a: &Ausrichtung) -> bool {
    *a == Ausrichtung::Links
}
fn nein(b: &bool) -> bool {
    !*b
}

impl Text {
    pub fn neu(ebene: usize, pos: Pt, inhalt: impl Into<String>, stil: Stil) -> Self {
        Self {
            ebene,
            pos,
            drehung: 0.,
            inhalt: inhalt.into(),
            groesse: stil.groesse,
            ausrichtung: stil.ausrichtung,
            rahmen: stil.rahmen,
            hinweis: None,
            bezug: None,
        }
    }
    pub fn pruefen(&self) -> R<()> {
        if !(0.5..=50.).contains(&self.groesse) {
            return Err("Schriftgröße zwischen 0,5 und 50 mm wählen.".into());
        }
        let ok = |p: Pt| p.x.is_finite() && p.y.is_finite() && p.x.abs() < 1e5 && p.y.abs() < 1e5;
        if !ok(self.pos) || self.hinweis.is_some_and(|h| !ok(h)) || !self.drehung.is_finite() {
            return Err("Die Textposition liegt außerhalb des Plans.".into());
        }
        if self.bezug.is_none() && self.inhalt.trim().is_empty() {
            return Err("Der Text ist leer.".into());
        }
        if self.inhalt.chars().count() > MAX_ZEICHEN {
            return Err(format!("Höchstens {MAX_ZEICHEN} Zeichen je Text."));
        }
        Ok(())
    }
}

/// Vorgabe für neue Texte und gemeinsame Änderung in der Infoleiste.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stil {
    pub groesse: f64,
    pub ausrichtung: Ausrichtung,
    pub rahmen: bool,
}
impl Default for Stil {
    fn default() -> Self {
        Self {
            groesse: 3.5,
            ausrichtung: Ausrichtung::Links,
            rahmen: false,
        }
    }
}

/// Alle Texte des Projekts.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Texte {
    pub liste: BTreeMap<u32, Text>,
    /// PLN-07: von Hand versetzte Maßzahlen, Koten und Beschriftungen.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub lagen: BTreeMap<u32, Handlage>,
}
impl Texte {
    pub fn is_empty(&self) -> bool {
        self.liste.is_empty() && self.lagen.is_empty()
    }
    /// Hat eine Beschriftung mit dieser Kennung eine Handlage?
    pub(crate) fn versetzt(&self, ansicht: schild::Ansicht, schluessel: &str) -> bool {
        self.lagen.values().any(|l| l.ansicht == ansicht && l.schild == schluessel)
    }
    pub fn get(&self, id: u32) -> Option<&Text> {
        self.liste.get(&id)
    }
    pub fn naechste_id(&self) -> u32 {
        self.liste.keys().next_back().map_or(1, |k| k + 1)
    }
    pub fn auf_ebene(&self, ebene: usize) -> impl Iterator<Item = (u32, &Text)> {
        self.liste
            .iter()
            .filter(move |(_, t)| t.ebene == ebene)
            .map(|(&id, t)| (id, t))
    }
}

/// Fachoperation für Texte. Dieselben Aufträge stehen Bedienung und Agenten
/// zur Verfügung.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum Auftrag {
    Setzen { text: Text },
    Aendern { id: u32, text: Text },
    Verschieben { id: u32, um: Pt },
    Drehen { id: u32, grad: f64 },
    Kopieren { id: u32, um: Pt },
    Loeschen { id: u32 },
    /// PLN-07: Automatische Beschriftung an einen festen Platz setzen. `id`
    /// nennt eine vorhandene Handlage.
    SchildVersetzen {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        id: Option<u32>,
        lage: Handlage,
    },
    /// Handlage aufheben, das Programm ordnet wieder selbst an.
    SchildLoesen { id: u32 },
}
impl Auftrag {
    /// Wendet den Auftrag auf eine Kopie an und beschreibt das Ergebnis.
    pub fn anwenden(&self, t: &Texte) -> R<(Texte, String, u32)> {
        let mut n = t.clone();
        let alt = |id: u32| t.get(id).cloned().ok_or_else(|| format!("Text {id} fehlt."));
        let (text, id) = match self {
            Self::Setzen { text } => {
                text.pruefen()?;
                let id = n.naechste_id();
                n.liste.insert(id, text.clone());
                (format!("Text {id} gesetzt"), id)
            }
            Self::Aendern { id, text } => {
                alt(*id)?;
                text.pruefen()?;
                n.liste.insert(*id, text.clone());
                (format!("Text {id} geändert"), *id)
            }
            Self::Verschieben { id, um } => {
                let mut x = alt(*id)?;
                x.pos = x.pos + *um;
                // Ein freier Hinweis zeigt weiter auf denselben Punkt.
                x.pruefen()?;
                n.liste.insert(*id, x);
                (format!("Text {id} verschoben"), *id)
            }
            Self::Drehen { id, grad } => {
                let mut x = alt(*id)?;
                x.drehung = grad.rem_euclid(360.);
                x.pruefen()?;
                n.liste.insert(*id, x);
                (format!("Text {id} gedreht"), *id)
            }
            Self::Kopieren { id, um } => {
                let mut x = alt(*id)?;
                x.pos = x.pos + *um;
                if x.bezug.is_none() {
                    x.hinweis = x.hinweis.map(|h| h + *um);
                }
                x.pruefen()?;
                let neu = n.naechste_id();
                n.liste.insert(neu, x);
                (format!("Text {id} als Text {neu} kopiert"), neu)
            }
            Self::Loeschen { id } => {
                alt(*id)?;
                n.liste.remove(id);
                (format!("Text {id} gelöscht"), *id)
            }
            Self::SchildVersetzen { id, lage } => {
                lage.pruefen()?;
                if let Some(id) = id.filter(|id| !t.lagen.contains_key(id)) {
                    return Err(format!("Handlage {id} fehlt."));
                }
                // Dieselbe Beschriftung bekommt keine zweite Handlage.
                let gleich = t.lagen.iter().find(|(_, l)| {
                    l.ansicht == lage.ansicht && l.schild == lage.schild && l.anker.dist(lage.anker) < 0.5
                });
                let id = id
                    .or(gleich.map(|(&id, _)| id))
                    .unwrap_or_else(|| t.lagen.keys().next_back().map_or(1, |k| k + 1));
                n.lagen.insert(id, lage.clone());
                ("Beschriftung versetzt".into(), id)
            }
            Self::SchildLoesen { id } => {
                n.lagen.remove(id).ok_or_else(|| format!("Handlage {id} fehlt."))?;
                ("Beschriftung wieder automatisch angeordnet".into(), *id)
            }
        };
        Ok((n, text, id))
    }

    /// Führt den Auftrag als ein Schritt im Verlauf aus. Strg+Z nimmt ihn zurück.
    pub fn ausfuehren(&self, p: &mut crate::app::Plan) -> R<u32> {
        let (texte, text, id) = self.anwenden(&p.book.texte)?;
        let mut book = p.book.clone();
        book.texte = texte;
        p.install_ready(p.doc.clone(), book, false);
        p.note(format!("{text}. Strg+Z nimmt es zurück."), false);
        Ok(id)
    }
}

/// Grundriss eines Geschosses wie in der Planausgabe.
pub(crate) fn modell<'a>(doc: &'a Doc, book: &'a Book, ix: usize) -> Option<&'a Doc> {
    match &book.house {
        Some(h) if ix < h.levels.len() => Some(h.doc(doc, ix)),
        None if ix == 0 => Some(doc),
        _ => None,
    }
}

fn zahl(v: f64, stellen: usize) -> String {
    let s = format!("{v:.stellen$}");
    let s = if s.contains('.') {
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    } else {
        s
    };
    s.replace('.', ",")
}

fn innen(poly: &[Pt], p: Pt) -> bool {
    let mut odd = false;
    for (a, b) in poly.iter().zip(poly.iter().cycle().skip(1)) {
        if (a.y > p.y) != (b.y > p.y) && a.x + (b.x - a.x) * (p.y - a.y) / (b.y - a.y) > p.x {
            odd = !odd;
        }
    }
    odd
}

/// Ankerpunkt und aktueller Inhalt einer verknüpften Beschriftung.
/// `None`, wenn das Bauteil oder der Raum nicht mehr existiert.
pub(crate) fn aufloesen(doc: &Doc, book: &Book, ix: usize, bezug: Bezug) -> Option<(Pt, String)> {
    let m = modell(doc, book, ix)?;
    match bezug {
        Bezug::Bauteil { id } => {
            let i = m.items.iter().find(|i| i.id == id)?;
            let mitte = (i.a + i.b) * 0.5;
            let typ = book
                .types
                .label(id)
                .map(|l| l.trim_start_matches("Typ · ").to_string());
            let breite = i.a.dist(i.b) * 100.;
            let text = match i.kind {
                Kind::Wall => format!(
                    "{}\nd = {} cm",
                    typ.unwrap_or_else(|| "Wand".into()),
                    zahl(i.thick * 100., 1)
                ),
                Kind::Door | Kind::Window => {
                    let name = if i.kind == Kind::Door { "Tür" } else { "Fenster" };
                    let mass = format!("{} × {} cm", zahl(breite, 1), zahl(i.height * 100., 1));
                    match typ {
                        Some(t) => format!("{t}\n{mass}"),
                        None => format!("{name}\n{mass}"),
                    }
                }
                Kind::Line | Kind::Dim => format!("L = {} m", zahl(breite / 100., 2)),
                Kind::Circle => format!("r = {} m", zahl(breite / 100., 2)),
                Kind::Light => "Leuchte".into(),
                Kind::Air => "Luftauslass".into(),
            };
            let anker = if i.kind == Kind::Circle || i.kind == Kind::Light || i.kind == Kind::Air {
                i.a
            } else {
                mitte
            };
            Some((anker, text))
        }
        Bezug::Raum { punkt } => {
            let rooms = crate::raeume::mit_oeffnung(m, book.house.as_ref(), ix);
            let k = rooms.iter().position(|r| innen(&r.punkte, punkt))?;
            let stamps = crate::raumdaten::stamps(book, ix, &rooms);
            let r = &rooms[k];
            let s = stamps.get(k)?;
            let mut text = s.info.number.clone();
            if !s.info.name.is_empty() {
                text.push(' ');
                text.push_str(&s.info.name);
            }
            text.push_str(&format!("\n{} m²", zahl(r.flaeche, 2)));
            Some((r.mitte, text))
        }
    }
}

/// Text in Modellkoordinaten mit aktuellem Inhalt.
#[derive(Clone, Debug, PartialEq)]
pub struct Lage {
    pub pos: Pt,
    pub hinweis: Option<Pt>,
    pub inhalt: String,
    /// Die verknüpfte Beschriftung findet ihr Bauteil nicht mehr.
    pub verwaist: bool,
}

pub(crate) fn lage(doc: &Doc, book: &Book, t: &Text) -> Lage {
    match t.bezug {
        None => Lage {
            pos: t.pos,
            hinweis: t.hinweis,
            inhalt: t.inhalt.clone(),
            verwaist: false,
        },
        Some(b) => match aufloesen(doc, book, t.ebene, b) {
            Some((anker, inhalt)) => Lage {
                pos: anker + t.pos,
                hinweis: t.hinweis.map(|h| anker + h),
                inhalt,
                verwaist: false,
            },
            None => Lage {
                pos: t.pos,
                hinweis: None,
                inhalt: format!("{} (?)", t.inhalt),
                verwaist: true,
            },
        },
    }
}

/// Zeilen eines Texts in Papier-mm relativ zum Bezugspunkt, ungedreht.
/// Liefert je Zeile Mitte und Breite sowie den Rahmen als (Mitte, halbe Größe).
pub struct Satz {
    pub zeilen: Vec<(String, [f64; 2], f64)>,
    pub mitte: [f64; 2],
    pub halb: [f64; 2],
}
pub fn satz(inhalt: &str, groesse: f64, a: Ausrichtung) -> Satz {
    let zeilen: Vec<&str> = inhalt.split('\n').map(|z| z.trim_end_matches('\r')).collect();
    let n = zeilen.len().max(1) as f64;
    let mut breit: f64 = 0.;
    let mut out = Vec::new();
    for (k, z) in zeilen.iter().enumerate() {
        let w = crate::planblatt::width(z, groesse as f32, false) as f64;
        breit = breit.max(w);
        let y = (k as f64 - (n - 1.) * 0.5) * groesse * ZEILE;
        out.push((z.to_string(), [a.faktor() * w, y], w));
    }
    let rand = RAND * groesse;
    Satz {
        zeilen: out,
        mitte: [a.faktor() * breit, 0.],
        halb: [breit * 0.5 + rand, n * groesse * ZEILE * 0.5 + rand * 0.5],
    }
}

/// Dreht einen Papierpunkt in die Planlage. Y wächst nach unten, daher
/// dreht ein positiver Winkel auf dem Bildschirm gegen den Uhrzeigersinn.
pub fn drehen(v: [f64; 2], grad: f64) -> [f64; 2] {
    let (s, c) = (-grad.to_radians()).sin_cos();
    [c * v[0] - s * v[1], s * v[0] + c * v[1]]
}

/// Maßstabsfaktor von Papier-mm zu Modellmetern.
pub fn mm_zu_m(massstab: u32) -> f64 {
    massstab.max(1) as f64 / 1000.
}

/// Liegt der Modellpunkt im Textrahmen?
pub fn trifft(t: &Text, l: &Lage, massstab: u32, p: Pt, toleranz: f64) -> bool {
    let s = satz(&l.inhalt, t.groesse, t.ausrichtung);
    let f = mm_zu_m(massstab);
    let d = p - l.pos;
    let lokal = drehen([d.x / f, d.y / f], -t.drehung);
    let tol = toleranz / f;
    (lokal[0] - s.mitte[0]).abs() <= s.halb[0] + tol && (lokal[1] - s.mitte[1]).abs() <= s.halb[1] + tol
}

/// Text der aktiven Ebene unter dem Punkt, oben liegende zuerst.
pub(crate) fn text_bei(doc: &Doc, book: &Book, ix: usize, p: Pt, toleranz: f64) -> Option<u32> {
    let m = book.meta.scale;
    book.texte
        .auf_ebene(ix)
        .filter(|(_, t)| trifft(t, &lage(doc, book, t), m, p, toleranz))
        .map(|(id, _)| id)
        .last()
}
