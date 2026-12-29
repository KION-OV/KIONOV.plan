//! BIM-40 · Mehrere Häuser in einem Projekt.
//!
//! Alle Fachmodule lesen genau ein Haus: die Zeichnung und das Projektbuch.
//! Das bleibt so. Das bearbeitete Haus liegt dort, die übrigen ruhen mit ihrem
//! ganzen Inhalt hier, so wie inaktive Geschosse in `House::levels`. Ein
//! Wechsel tauscht den Inhalt aus ([`wechseln`]). Projekte mit einem Haus
//! haben keine Gruppe und bleiben unverändert lesbar.
//!
//! Das erste Haus ist das Bezugshaus. Sein Nullpunkt ist der Projektnullpunkt,
//! Grundstück, Gelände und Vermessung gehören zu ihm. Die anderen Häuser haben
//! eine Lage, eine Drehung und eine Höhe über diesem Nullpunkt.
//!
//! Eine Gebäudefuge verbindet zwei Häuser. Ihre Maße werden bei jedem Lesen
//! aus den Außenwänden beider Häuser gemessen ([`fuge`]). Gespeichert sind nur
//! die gewollte Breite, die Art der Trennwand und die Füllung.
use crate::detail::{self, Book};
use crate::identitaet::Entry;
use crate::kern::{Doc, Item, Pt};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::collections::BTreeSet;
use std::sync::Arc;

pub(crate) mod ansicht;
pub(crate) mod beispiel;
mod fachauftrag;
mod fenster;
pub(crate) mod fuge;
pub(crate) mod kopie;
pub(crate) mod mengen;
#[cfg(test)]
pub(crate) mod tests;
pub(crate) mod vorgang;

pub(crate) use fachauftrag::FACHAUFTRAG;
pub(crate) use fenster::Editor;
pub(crate) use vorgang::Vorgang;

type R<T> = Result<T, String>;

/// Mehr Häuser braucht keine Reihe, und die Datei bleibt handhabbar.
pub(crate) const MAX_HAEUSER: usize = 24;

/// Aus welchem Haus dieses entstanden ist. Nur zur Auskunft, spätere
/// Änderungen am Vorbild wirken nicht nach.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Vorbild {
    pub haus: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub gespiegelt: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Haus {
    /// Dauerhafte Kennung, etwa `haus-2`. Sie wird nie neu vergeben.
    pub kennung: String,
    pub name: String,
    /// Nullpunkt des Hauses im Projekt, in Metern. Y zeigt im Plan nach unten.
    pub lage: Pt,
    /// Drehung um den Nullpunkt in Grad, im Plan gegen den Uhrzeigersinn.
    #[serde(default, skip_serializing_if = "null")]
    pub drehung: f64,
    /// Höhe des Nullpunkts über dem Projektnullpunkt in Metern.
    #[serde(default, skip_serializing_if = "null")]
    pub hoehe: f64,
    /// Unbeheizte Häuser zählen für den Nachbarn wie Außenluft.
    #[serde(default = "ja", skip_serializing_if = "Clone::clone")]
    pub beheizt: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vorbild: Option<Vorbild>,
    /// Fehlt genau bei dem Haus, das gerade in der Zeichnung liegt.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inhalt: Option<Ruhend>,
}
fn null(v: &f64) -> bool {
    *v == 0.
}
fn ja() -> bool {
    true
}
impl Haus {
    fn richtung(&self) -> (f64, f64) {
        // Ganze Viertel ohne Rundungsrest, damit Fugen genau schließen.
        let w = self.drehung.rem_euclid(360.);
        if w == 0. {
            (0., 1.)
        } else if w == 90. {
            (1., 0.)
        } else if w == 180. {
            (0., -1.)
        } else if w == 270. {
            (-1., 0.)
        } else {
            w.to_radians().sin_cos()
        }
    }
    /// Richtung aus dem Haus in das Projekt.
    pub fn drehen(&self, p: Pt) -> Pt {
        let (s, c) = self.richtung();
        Pt::new(p.x * c + p.y * s, p.y * c - p.x * s)
    }
    /// Punkt des Hauses im Projekt.
    pub fn projekt(&self, p: Pt) -> Pt {
        self.lage + self.drehen(p)
    }
    /// Richtung aus dem Projekt in das Haus.
    pub fn zurueckdrehen(&self, p: Pt) -> Pt {
        let (s, c) = self.richtung();
        Pt::new(p.x * c - p.y * s, p.x * s + p.y * c)
    }
    /// Punkt des Projekts im Haus.
    pub fn lokal(&self, p: Pt) -> Pt {
        self.zurueckdrehen(p - self.lage)
    }
    pub(crate) fn pruefe(&self) -> R<()> {
        let nr = self.kennung.strip_prefix("haus-").and_then(|n| n.parse::<u32>().ok());
        if nr.is_none_or(|n| n == 0 || self.kennung != format!("haus-{n}")) {
            return Err("Die Kennung eines Hauses ist ungültig.".into());
        }
        name_pruefen(&self.name)?;
        if !(self.lage.x.abs() <= 10_000. && self.lage.y.abs() <= 10_000.) {
            return Err(format!("{} liegt mehr als 10 km vom Projektnullpunkt entfernt.", self.name));
        }
        if !(-500.0..=500.).contains(&self.hoehe) {
            return Err(format!("{} · Die Höhe muss zwischen −500 und 500 m liegen.", self.name));
        }
        if !(-360.0..=360.).contains(&self.drehung) {
            return Err(format!("{} · Die Drehung muss zwischen −360 und 360 Grad liegen.", self.name));
        }
        Ok(())
    }
}
pub(crate) fn name_pruefen(name: &str) -> R<()> {
    let n = name.trim();
    if n.is_empty() || n != name || n.chars().count() > 48 || n.chars().any(char::is_control) {
        return Err("Für das Haus einen Namen mit höchstens 48 Zeichen eingeben.".into());
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Art {
    /// Jedes Haus hat seine eigene Schale, dazwischen liegt die Fuge.
    #[default]
    Zweischalig,
    /// Eine gemeinsame Wand. Sie gehört dem ersten Haus der Fuge.
    Einschalig,
}
impl Art {
    pub fn titel(self) -> &'static str {
        match self {
            Self::Zweischalig => "zweischalig",
            Self::Einschalig => "einschalig",
        }
    }
}

/// Trennung zwischen zwei Häusern.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fuge {
    /// Dauerhafte Kennung, etwa `fuge-1`.
    pub kennung: String,
    pub a: String,
    pub b: String,
    pub art: Art,
    /// Gewollter Abstand der beiden Schalen in Metern. Einschalig null.
    #[serde(default, skip_serializing_if = "null")]
    pub breite: f64,
    /// Füllung der Fuge. Ohne Angabe bleibt sie offen.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub stoff: String,
}
impl Fuge {
    pub fn verbindet(&self, haus: &str) -> bool {
        self.a == haus || self.b == haus
    }
    fn pruefe(&self) -> R<()> {
        let nr = self.kennung.strip_prefix("fuge-").and_then(|n| n.parse::<u32>().ok());
        if nr.is_none_or(|n| n == 0 || self.kennung != format!("fuge-{n}")) {
            return Err("Die Kennung einer Gebäudefuge ist ungültig.".into());
        }
        if self.a == self.b {
            return Err("Eine Gebäudefuge braucht zwei verschiedene Häuser.".into());
        }
        breite_pruefen(self.art, self.breite)?;
        stoff_pruefen(&self.stoff)
    }
}
pub(crate) fn breite_pruefen(art: Art, breite: f64) -> R<()> {
    match art {
        Art::Einschalig if breite != 0. => {
            Err("Eine einschalige Haustrennwand hat keine Fuge. Die Breite 0 eingeben.".into())
        }
        Art::Zweischalig if !(0.005..=0.25).contains(&breite) => {
            Err("Die Gebäudefuge muss zwischen 5 und 250 mm breit sein.".into())
        }
        _ => Ok(()),
    }
}
pub(crate) fn stoff_pruefen(stoff: &str) -> R<()> {
    if stoff.chars().count() > 80 || stoff.trim() != stoff || stoff.chars().any(char::is_control) {
        return Err("Die Füllung der Fuge mit höchstens 80 Zeichen angeben.".into());
    }
    Ok(())
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Hausgruppe {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub haeuser: Vec<Haus>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub fugen: Vec<Fuge>,
    /// Zuletzt vergebene Nummer. Gelöschte Kennungen kommen nicht wieder.
    zuletzt: u32,
}
impl Hausgruppe {
    /// Das Projekt hat nur ein Haus.
    pub fn is_empty(&self) -> bool {
        self.haeuser.is_empty()
    }
    /// Es gab auch nie ein zweites. Dann steht nichts in der Datei.
    pub(crate) fn unbenutzt(&self) -> bool {
        self == &Self::default()
    }
    pub fn haus(&self, kennung: &str) -> Option<&Haus> {
        self.haeuser.iter().find(|h| h.kennung == kennung)
    }
    pub(crate) fn haus_mut(&mut self, kennung: &str) -> R<&mut Haus> {
        self.haeuser.iter_mut().find(|h| h.kennung == kennung).ok_or_else(|| fehlt(kennung))
    }
    pub fn fuge(&self, kennung: &str) -> Option<&Fuge> {
        self.fugen.iter().find(|f| f.kennung == kennung)
    }
    /// Das Haus in der Zeichnung.
    pub fn aktiv(&self) -> Option<&Haus> {
        self.haeuser.iter().find(|h| h.inhalt.is_none())
    }
    pub fn bezug(&self) -> Option<&Haus> {
        self.haeuser.first()
    }
    pub(crate) fn nummer(&mut self) -> u32 {
        self.zuletzt += 1;
        self.zuletzt
    }
    pub fn pruefe(&self) -> R<()> {
        if self.is_empty() {
            return if self.fugen.is_empty() { Ok(()) } else { Err("Gebäudefuge ohne Häuser.".into()) };
        }
        if self.haeuser.len() > MAX_HAEUSER {
            return Err(format!("Ein Projekt fasst bis zu {MAX_HAEUSER} Häuser."));
        }
        if self.haeuser.iter().filter(|h| h.inhalt.is_none()).count() != 1 {
            return Err("Genau ein Haus muss in der Zeichnung liegen.".into());
        }
        let b = &self.haeuser[0];
        if b.lage != Pt::default() || b.drehung != 0. || b.hoehe != 0. {
            return Err("Das erste Haus ist der Bezug des Projekts und liegt im Nullpunkt.".into());
        }
        let (mut kennungen, mut namen) = (BTreeSet::new(), BTreeSet::new());
        for h in &self.haeuser {
            h.pruefe()?;
            if !kennungen.insert(h.kennung.as_str()) {
                return Err(format!("Die Kennung {} ist doppelt vergeben.", h.kennung));
            }
            if !namen.insert(h.name.to_lowercase()) {
                return Err(format!("Zwei Häuser heißen „{}“. Bitte einen anderen Namen wählen.", h.name));
            }
        }
        let mut paare = BTreeSet::new();
        for f in &self.fugen {
            f.pruefe()?;
            if !kennungen.insert(f.kennung.as_str()) {
                return Err(format!("Die Kennung {} ist doppelt vergeben.", f.kennung));
            }
            if self.haus(&f.a).is_none() || self.haus(&f.b).is_none() {
                return Err("Eine Gebäudefuge verweist auf ein fehlendes Haus.".into());
            }
            if !paare.insert((f.a.as_str().min(&f.b), f.a.as_str().max(&f.b))) {
                return Err("Zwischen zwei Häusern gibt es höchstens eine Gebäudefuge.".into());
            }
        }
        let hoechste = kennungen.iter().filter_map(|k| k.rsplit('-').next()?.parse::<u32>().ok()).max();
        if hoechste.is_some_and(|n| n > self.zuletzt) {
            return Err("Der Stand der Hauskennungen ist ungültig.".into());
        }
        Ok(())
    }
}
pub(crate) fn fehlt(kennung: &str) -> String {
    format!("Das Haus „{kennung}“ gibt es nicht.")
}

/// Vollständiger Inhalt eines Hauses, das gerade nicht bearbeitet wird. Er
/// wird nie an Ort und Stelle geändert, deshalb kostet eine Kopie nichts.
#[derive(Clone, Debug)]
pub struct Ruhend(Arc<(Doc, Book)>);
impl Ruhend {
    /// Bringt den Inhalt in die Ruheform: ohne projektweite Angaben und mit
    /// dem Erdgeschoss in der Zeichnung. So ist gleicher Inhalt auch gleich.
    pub fn neu(mut doc: Doc, mut book: Book) -> Self {
        book.hausgruppe = Default::default();
        let _ = Projektweit::nehmen(&mut book);
        if let Some(h) = &mut book.house {
            let eg = h.datum.ground;
            h.switch(&mut doc, eg);
        }
        Self(Arc::new((doc, book)))
    }
    pub fn doc(&self) -> &Doc {
        &self.0 .0
    }
    pub fn book(&self) -> &Book {
        &self.0 .1
    }
}
impl PartialEq for Ruhend {
    fn eq(&self, o: &Self) -> bool {
        Arc::ptr_eq(&self.0, &o.0) || *self.0 == *o.0
    }
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Datei {
    identities: Vec<Entry>,
    items: Vec<Item>,
    cad_ng: Box<Book>,
}
impl Serialize for Ruhend {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let (doc, book) = &*self.0;
        Datei {
            identities: book.identity.entries(doc, book),
            items: doc.items.clone(),
            cad_ng: Box::new(book.clone()),
        }
        .serialize(s)
    }
}
impl<'de> Deserialize<'de> for Ruhend {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let f = Datei::deserialize(d)?;
        if !f.cad_ng.hausgruppe.unbenutzt() {
            return Err(serde::de::Error::custom("Ein Haus kann keine weiteren Häuser enthalten."));
        }
        let (doc, book) = detail::from_registered(Doc { items: f.items }, *f.cad_ng, f.identities)
            .map_err(serde::de::Error::custom)?;
        Ok(Self(Arc::new((doc, book))))
    }
}

/// Angaben, die für das ganze Projekt gelten und beim Wechsel mitgehen.
struct Projektweit {
    meta: crate::ausgabe::Meta,
    releases: Vec<crate::ausgabe::Change>,
    agent: crate::rahmen::agent::Protokoll,
    office: crate::buero::Office,
    regelwerk: crate::regelwerk::Regelwerk,
    richtpreise: crate::richtpreise::Projektpreise, // KOS-01
    ausfuehrung: crate::ausfuehrung::Vorgaben, // PLN-13
    standortlasten: crate::mitrechnung::tragwerk::standort::Standortlasten, // LIVE-06
}
impl Projektweit {
    fn nehmen(b: &mut Book) -> Self {
        Self {
            meta: std::mem::take(&mut b.meta),
            releases: std::mem::take(&mut b.releases),
            agent: std::mem::take(&mut b.agent),
            office: std::mem::take(&mut b.office),
            regelwerk: std::mem::take(&mut b.regelwerk),
            richtpreise: std::mem::take(&mut b.richtpreise),
            ausfuehrung: std::mem::take(&mut b.ausfuehrung),
            standortlasten: std::mem::take(&mut b.standortlasten),
        }
    }
    fn setzen(self, b: &mut Book) {
        b.meta = self.meta;
        b.releases = self.releases;
        b.agent = self.agent;
        b.office = self.office;
        b.regelwerk = self.regelwerk;
        b.richtpreise = self.richtpreise;
        b.ausfuehrung = self.ausfuehrung;
        b.standortlasten = self.standortlasten;
    }
}

/// Holt ein ruhendes Haus in die Zeichnung und legt das bisherige ab. Am
/// Projekt ändert das nichts, deshalb entsteht kein Schritt im Verlauf.
/// `Ok(false)`, wenn das Haus schon bearbeitet wird.
pub(crate) fn wechseln(doc: &mut Doc, book: &mut Book, kennung: &str) -> R<bool> {
    let g = &book.hausgruppe;
    let ziel = g.haeuser.iter().position(|h| h.kennung == kennung).ok_or_else(|| fehlt(kennung))?;
    if g.haeuser[ziel].inhalt.is_none() {
        return Ok(false);
    }
    let mut gruppe = std::mem::take(&mut book.hausgruppe);
    let aktiv = gruppe.haeuser.iter().position(|h| h.inhalt.is_none());
    if let Some(neu) = gruppe.haeuser[ziel].inhalt.take() {
        let (d, b) = Arc::try_unwrap(neu.0).unwrap_or_else(|a| (*a).clone());
        let projekt = Projektweit::nehmen(book);
        let alt = (std::mem::replace(doc, d), std::mem::replace(book, b));
        if let Some(i) = aktiv {
            gruppe.haeuser[i].inhalt = Some(Ruhend::neu(alt.0, alt.1));
        }
        projekt.setzen(book);
    }
    book.hausgruppe = gruppe;
    Ok(true)
}

/// Kennung des Hauses in der Zeichnung, ohne Gruppe `None`.
pub(crate) fn aktives(book: &Book) -> Option<&str> {
    book.hausgruppe.aktiv().map(|h| h.kennung.as_str())
}

/// Dasselbe Projekt aus der Sicht eines Hauses: Es liegt in der Zeichnung, die
/// anderen ruhen. Damit gelten alle Auswertungen für dieses Haus.
pub(crate) fn sicht(doc: &Doc, book: &Book, kennung: &str) -> R<(Doc, Book)> {
    let (mut d, mut b) = (doc.clone(), book.clone());
    wechseln(&mut d, &mut b, kennung)?;
    Ok((d, b))
}

/// Jedes Haus mit seiner Sicht, in der Reihenfolge der Gruppe.
pub(crate) fn sichten(doc: &Doc, book: &Book) -> Vec<(Haus, Doc, Book)> {
    let haeuser = book.hausgruppe.haeuser.iter();
    haeuser
        .filter_map(|h| {
            let (d, b) = sicht(doc, book, &h.kennung).ok()?;
            let haus = b.hausgruppe.haus(&h.kennung)?.clone();
            Some((haus, d, b))
        })
        .collect()
}

/// Inhalt eines Hauses, ohne etwas zu kopieren.
pub(crate) fn inhalt<'a>(doc: &'a Doc, book: &'a Book, h: &'a Haus) -> (&'a Doc, &'a Book) {
    h.inhalt.as_ref().map_or((doc, book), |r| (r.doc(), r.book()))
}

/// Namensraum der IFC-Kennungen. Das Bezugshaus behält den des Projekts,
/// damit die Kennungen aus früheren Exporten gültig bleiben.
pub(crate) fn namensraum(book: &Book, uid: &str) -> String {
    match (book.hausgruppe.aktiv(), book.hausgruppe.bezug()) {
        (Some(a), Some(b)) if a.kennung != b.kennung => format!("{uid}/{}", a.kennung),
        _ => uid.to_owned(),
    }
}

/// Wände in der Zeichnung, die zu einem anderen Haus zählen. Das sind
/// einschalige Haustrennwände, deren erstes Haus das andere ist.
pub(crate) fn fremde_waende(doc: &Doc, book: &Book) -> BTreeSet<u32> {
    let g = &book.hausgruppe;
    let Some(ich) = g.aktiv() else { return BTreeSet::new() };
    let mut out = BTreeSet::new();
    for f in g.fugen.iter().filter(|f| f.art == Art::Einschalig && f.b == ich.kennung) {
        let Some(a) = g.haus(&f.a) else { continue };
        let (da, ba) = inhalt(doc, book, a);
        let eigene = fuge::im_projekt(ich, fuge::aussenwaende(doc, book));
        let andere = fuge::im_projekt(a, fuge::aussenwaende(da, ba));
        out.extend(fuge::gemeinsame(&andere, &eigene));
    }
    out
}

/// BIM-47: Fachaufträge, die nur im Bezugshaus etwas eintragen.
const AUSSENBEREICH: [&str; 11] = [
    "gelaende",
    "gelaendeanschluesse",
    "aussenwege",
    "baugrund",
    "baugrube",
    "freianlagen",
    "baeume",
    "oberflaechenwasser",
    "flurstuecke",
    "auflagen",
    "aussenleitungen",
];
/// Gelände mit Grundstück, Leitungen im Außenbereich und Vermessung.
fn aussenbereich(book: &Book) -> [(&'static str, bool); 3] {
    [
        ("Gelände und Grundstück", !book.site.is_empty()),
        ("Leitungen im Außenbereich", !book.aussenleitungen.is_empty()),
        ("Angaben zur Vermessung", book.coordinates.is_some()),
    ]
}
/// Name des Bezugshauses, wenn gerade ein anderes Haus in der Zeichnung liegt.
fn anderes_als_bezug(book: &Book) -> Option<&str> {
    let (a, b) = (book.hausgruppe.aktiv()?, book.hausgruppe.bezug()?);
    (a.kennung != b.kennung).then_some(b.name.as_str())
}
fn gehoert_zum_bezug(was: &str, bezug: &str) -> String {
    format!("{was} gehören zu {bezug} und gelten für alle Häuser. Zuerst zu {bezug} wechseln.")
}
/// Lässt sich der Außenbereich in diesem Haus bearbeiten? Angaben aus älteren
/// Projekten, die schon bei einem anderen Haus stehen, bleiben erreichbar.
pub(crate) fn aussenbereich_frei(book: &Book) -> R<()> {
    match anderes_als_bezug(book) {
        Some(bezug) if !aussenbereich(book).iter().any(|x| x.1) => {
            Err(gehoert_zum_bezug("Gelände, Grundstück, Vermessung und Leitungen im Außenbereich", bezug))
        }
        _ => Ok(()),
    }
}
pub(crate) fn fachauftrag_frei(book: &Book, name: &str) -> R<()> {
    if AUSSENBEREICH.contains(&name) { aussenbereich_frei(book) } else { Ok(()) }
}
/// Läuft bei jeder Übernahme: Neue Angaben zum Außenbereich entstehen nur im
/// Bezugshaus. An einem anderen Haus wären sie nach dem Wechsel nicht zu sehen.
pub(crate) fn aussenbereich_pruefen(vorher: &Book, neu: &Book) -> R<()> {
    let Some(bezug) = anderes_als_bezug(neu).filter(|_| aktives(vorher) == aktives(neu)) else { return Ok(()) };
    let paare = aussenbereich(vorher).into_iter().zip(aussenbereich(neu));
    match paare.into_iter().find(|(v, n)| !v.1 && n.1) {
        Some((_, (was, _))) => Err(gehoert_zum_bezug(was, bezug)),
        None => Ok(()),
    }
}
/// Umrisse aller Häuser im Achsenkreuz des bearbeiteten Hauses. `lesen`
/// liefert die Umrisse eines Hauses in dessen eigenem Achsenkreuz.
pub(crate) fn umrisse(book: &Book, lesen: impl Fn(&Book) -> Vec<Vec<Pt>>) -> Vec<Vec<Pt>> {
    let mut out = lesen(book);
    let Some(ich) = book.hausgruppe.aktiv() else { return out };
    for h in &book.hausgruppe.haeuser {
        let Some(r) = &h.inhalt else { continue };
        let ringe = lesen(r.book()).into_iter();
        out.extend(ringe.map(|r| r.into_iter().map(|p| ich.lokal(h.projekt(p))).collect()));
    }
    out
}

/// Der Stand `book` mit demselben Haus in der Zeichnung wie `ziel`. `None`,
/// wenn dort schon dasselbe liegt oder es dieses Haus nicht gibt.
pub(crate) fn angeglichen(doc: &Doc, book: &Book, ziel: &Book) -> Option<(Doc, Book)> {
    let (a, z) = (aktives(book)?, aktives(ziel)?);
    if a == z {
        return None;
    }
    sicht(doc, book, z).ok()
}
