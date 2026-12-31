//! BIM-16 · Rampen, Schächte und Aufzüge als Bauteile.
//!
//! - Eine **Rampe** folgt einer achsparallelen Lauflinie. Podeste entstehen an
//!   jedem Richtungswechsel und nach der größten Lauflänge. Die Steigung folgt
//!   aus Höhe und geneigter Länge. Die Rampe führt ins Geschoss darüber oder
//!   überwindet eine eingegebene Höhe im selben Geschoss.
//! - Ein **Schacht** ist eine lichte Kontur von Geschoss bis Geschoss, für
//!   Installationen oder einen Aufzug mit Kabine, Tür und Haltestellen.
//!
//! Beide führen ihre Deckenöffnung als [`Bereich`] der Teilgeschosse (BIM-11).
//! Geschossplatten, mehrschichtige Decken, 3D, Schnitt, Mengen und Raumflächen
//! folgen damit ohne eigene Sonderwege. Ändern sich Decke oder Geschosshöhe,
//! nennen die [`befund`]e die Abweichung, „Nachführen“ leitet die Öffnung neu
//! ab. Maße in Metern. Das Modul enthält keine Normwerte.
use crate::detail::Book;
use crate::kern::Pt;
use crate::teilgeschoss::{Art, Bereich, Hoehen, Teilebenen};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

mod anschluss;
pub(crate) mod ansicht; // Form: BIM-37
mod auftrag;
mod befund;
mod fachauftrag;
pub(crate) mod fenster;
mod flaechen;
pub(crate) mod grube;
mod rampe;
mod schacht;
#[cfg(test)]
pub(crate) mod tests;
mod tuerwand;

pub(crate) use anschluss::{anlagen, bauteil, hindernisse, laufweg};
pub(crate) use ansicht::{
    dreiecke, drucken, flaechen, formen_drucken, formen_malen, gelaender, rechtecke, schnitt,
    spanne, tabelle, Form,
};
pub(crate) use auftrag::Auftrag;
pub(crate) use befund::{befunde, geschoss, uebersicht};
pub(crate) use fachauftrag::FACHAUFTRAG;
pub(crate) use fenster::{Editor, Einstieg};
pub(crate) use rampe::{Koerper, Verlauf};

type R<T> = Result<T, String>;

/// Kleinste Fläche in m², die als Überschneidung zählt.
const EPS_FLAECHE: f64 = 1e-4;
/// Rechengenauigkeit für Längen.
const EPS: f64 = 1e-9;

/// Zahl mit Komma.
pub(crate) fn zahl(v: f64, stellen: usize) -> String {
    format!("{v:.stellen$}").replace('.', ",")
}

/// Rampe oder Schacht. In Aufträgen steht die Kennung, etwa „RA-01“.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub enum Bauteil {
    Rampe(u32),
    Schacht(u32),
}
impl Bauteil {
    pub fn kennung(self) -> String {
        match self {
            Self::Rampe(id) => format!("RA-{id:02}"),
            Self::Schacht(id) => format!("SC-{id:02}"),
        }
    }
}
impl From<Bauteil> for String {
    fn from(b: Bauteil) -> Self {
        b.kennung()
    }
}
impl TryFrom<String> for Bauteil {
    type Error = String;
    fn try_from(t: String) -> R<Self> {
        let nummer = |x: &str| x.parse::<u32>().ok().filter(|n| *n > 0);
        t.strip_prefix("RA-")
            .and_then(nummer)
            .map(Self::Rampe)
            .or_else(|| t.strip_prefix("SC-").and_then(nummer).map(Self::Schacht))
            .ok_or_else(|| format!("„{t}“ ist keine Kennung einer Rampe (RA-01) oder eines Schachts (SC-01)."))
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "art", deny_unknown_fields)]
pub enum Gelaender {
    #[default]
    Keins,
    /// Handlauf auf beiden Seiten in dieser Höhe über der Rampe.
    Handlauf { hoehe: f64 },
    /// Geländer mit Pfosten auf beiden Seiten.
    Gelaender { hoehe: f64 },
}
impl Gelaender {
    pub fn hoehe(self) -> Option<f64> {
        match self {
            Self::Keins => None,
            Self::Handlauf { hoehe } | Self::Gelaender { hoehe } => Some(hoehe),
        }
    }
}

/// Größte Steigung als Eingabe mit Quelle.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Grenze {
    /// In Prozent.
    pub steigung: f64,
    pub quelle: String,
    pub stand: String,
}

/// Alles, was Hand oder Agent zu einer Rampe eingibt.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rampenangabe {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// Geschoss, auf dessen Fußboden die Rampe beginnt.
    pub von: usize,
    /// Höhe im selben Geschoss. Ohne Angabe führt die Rampe ins Geschoss
    /// darüber.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hoehe: Option<f64>,
    /// Achsparallele Lauflinie vom unteren zum oberen Ende.
    pub punkte: Vec<Pt>,
    pub breite: f64,
    /// Größte Lauflänge zwischen zwei Podesten, im Grundriss.
    pub lauf: f64,
    /// Länge der Podeste.
    pub podest: f64,
    /// Lotrecht gemessene Dicke der Rampenplatte.
    pub dicke: f64,
    #[serde(default, skip_serializing_if = "ist_ohne")]
    pub gelaender: Gelaender,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grenze: Option<Grenze>,
}
fn ist_ohne(g: &Gelaender) -> bool {
    *g == Gelaender::Keins
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rampe {
    pub id: u32,
    pub angabe: Rampenangabe,
    /// Geführte Öffnung in der Decke darüber.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bereich: Option<u32>,
    /// Steigung beim letzten Ableiten. Weicht sie ab, hat sich die
    /// Geschosshöhe geändert.
    pub steigung: f64,
}

/// Lichte Höhe des Schutzbereichs am Halt. Die Angabe bezieht sich auf den
/// jeweiligen Fußboden und kommt aus der Projektplanung.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Vorplatzhoehe {
    pub hoehe: f64,
    pub quelle: String,
    pub stand: String,
}

impl Vorplatzhoehe {
    pub(crate) fn pruefen(&self) -> R<()> {
        mass(self.hoehe, 0.05, 20., "Die freie Höhe am Aufzugsvorplatz")?;
        for (t, feld) in [(&self.quelle, "Quelle"), (&self.stand, "Stand der Quelle")] {
            if t.trim().is_empty() || t.chars().count()>192 || t.chars().any(char::is_control) {
                return Err(format!("Für die freie Höhe am Aufzugsvorplatz {feld} mit höchstens 192 Zeichen eingeben."));
            }
        }
        Ok(())
    }
}

/// Kabine, Tür und Halte eines Aufzugs.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Aufzug {
    /// Innenmaß der Kabine quer zur Tür.
    pub kabine_breite: f64,
    /// Innenmaß der Kabine in Richtung der Tür.
    pub kabine_tiefe: f64,
    /// Kante der lichten Kontur mit der Tür, ab 0 gezählt.
    pub tuerseite: usize,
    /// Lichte Türbreite.
    pub tuer_breite: f64,
    pub tuer_hoehe: f64,
    /// Geschosse mit Tür, von unten nach oben.
    pub halte: Vec<usize>,
    /// Tiefe der Schachtgrube unter dem untersten Halt.
    pub grube: f64,
    /// Dicke der Grubensohle. Ohne Angabe offen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sohle: Option<f64>,
    /// Dicke der Grubenwände. Ohne Angabe wie die Schachtwände.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grubenwand: Option<f64>,
    /// Höhe des Schachtkopfs über dem Fußboden des obersten Halts.
    pub kopf: f64,
    /// Seitenlänge der freien Fläche vor jeder Tür.
    pub vorplatz: f64,
    /// Leer bei bisherigen Projekten und solange die Vorgabe fehlt.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vorplatzhoehe: Option<Vorplatzhoehe>,
}

/// Alles, was Hand oder Agent zu einem Schacht eingibt.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Schachtangabe {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    pub von: usize,
    pub bis: usize,
    /// Lichte Kontur.
    pub kontur: Vec<Pt>,
    /// Dicke der Schachtwände. 0, wenn Wände des Grundrisses den Schacht
    /// umschließen.
    pub wand: f64,
    /// Ohne Angabe ist es ein Installationsschacht.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aufzug: Option<Aufzug>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Schacht {
    pub id: u32,
    pub angabe: Schachtangabe,
    /// Geführte Öffnung in den Decken über `von` bis einschließlich `bis`.
    pub bereich: u32,
}

fn betitelt(kennung: String, name: &str) -> String {
    match name.trim() {
        "" => kennung,
        n => format!("{kennung} · {n}"),
    }
}
fn name_pruefen(n: &str) -> R<()> {
    if n.chars().count() > 60 || n.chars().any(char::is_control) {
        return Err("Der Name hat höchstens 60 Zeichen.".into());
    }
    Ok(())
}
/// Eingabe im zulässigen Zahlenbereich. Die Schranken fangen Tippfehler ab
/// und sind keine Anforderung.
fn mass(v: f64, von: f64, bis: f64, was: &str) -> R<()> {
    if v.is_finite() && (von..=bis).contains(&v) {
        return Ok(());
    }
    let kurz = |v: f64| format!("{v}").replace('.', ",");
    Err(format!("{was} liegt zwischen {} und {} m.", kurz(von), kurz(bis)))
}

impl Rampe {
    pub fn bauteil(&self) -> Bauteil {
        Bauteil::Rampe(self.id)
    }
    pub fn titel(&self) -> String {
        betitelt(self.bauteil().kennung(), &self.angabe.name)
    }
}
impl Rampenangabe {
    /// Geschoss am oberen Ende.
    pub fn nach(&self) -> usize {
        self.von + usize::from(self.hoehe.is_none())
    }
    /// Zu überwindende Höhe am aktuellen Modell.
    pub fn steighoehe(&self, h: &Hoehen) -> f64 {
        self.hoehe.unwrap_or_else(|| h.z(self.von + 1) - h.z(self.von))
    }
    pub fn verlauf(&self, h: &Hoehen) -> R<Verlauf> {
        Verlauf::neu(&self.punkte, self.breite, self.lauf, self.podest, self.steighoehe(h))
    }
    /// Alles, was nicht von Höhen abhängt.
    fn pruefe_form(&self, geschosse: usize) -> R<()> {
        name_pruefen(&self.name)?;
        if self.von >= geschosse {
            return Err(format!("Geschoss {} gibt es nicht.", self.von + 1));
        }
        if self.nach() >= geschosse {
            return Err("Über diesem Geschoss liegt keines, in das die Rampe führen kann. Im unteren Geschoss beginnen oder eine Höhe eingeben.".into());
        }
        if let Some(h) = self.hoehe {
            mass(h, 0.01, 10., "Die Höhe")?;
        }
        mass(self.breite, 0.3, 20., "Die Breite")?;
        mass(self.lauf, rampe::MIN_LAUF, 200., "Die größte Lauflänge")?;
        mass(self.podest, 0.3, 20., "Die Podestlänge")?;
        mass(self.dicke, 0.02, 2., "Die Dicke")?;
        if let Some(h) = self.gelaender.hoehe() {
            mass(h, 0.3, 2., "Die Höhe von Handlauf oder Geländer")?;
        }
        if let Some(g) = &self.grenze {
            if !g.steigung.is_finite() || !(0.1..=100.).contains(&g.steigung) {
                return Err("Die größte Steigung liegt zwischen 0,1 und 100 %.".into());
            }
            for (t, was) in [(&g.quelle, "Quelle"), (&g.stand, "Stand der Quelle")] {
                if t.trim().is_empty() || t.chars().count() > 192 || t.chars().any(char::is_control) {
                    return Err(format!("Größte Steigung: {was} mit höchstens 192 Zeichen eingeben."));
                }
            }
        }
        Verlauf::neu(&self.punkte, self.breite, self.lauf, self.podest, 1.).map(|_| ())
    }
    /// Was mit den aktuellen Geschosshöhen nicht geht.
    fn pruefe_hoehe(&self, h: &Hoehen) -> R<()> {
        let v = self.verlauf(h)?;
        if v.steigung > 1. {
            return Err(format!(
                "Mit {} m Lauflänge wäre die Rampe {} % steil. Die Lauflinie verlängern.",
                zahl(v.lauflaenge, 2),
                zahl(v.steigung * 100., 0)
            ));
        }
        let licht = h.decke_unten(self.von) - h.z(self.von);
        if self.hoehe.is_some_and(|x| x >= licht) {
            return Err(format!("Die Höhe erreicht die Decke in {} m.", zahl(licht, 2)));
        }
        Ok(())
    }
}

impl Schacht {
    pub fn bauteil(&self) -> Bauteil {
        Bauteil::Schacht(self.id)
    }
    pub fn titel(&self) -> String {
        betitelt(self.bauteil().kennung(), &self.angabe.name)
    }
}
impl Schachtangabe {
    /// „Aufzug“ oder „Installationsschacht“.
    pub fn art(&self) -> &'static str {
        if self.aufzug.is_some() {
            "Aufzug"
        } else {
            "Installationsschacht"
        }
    }
    fn pruefe_form(&self, geschosse: usize) -> R<()> {
        name_pruefen(&self.name)?;
        if self.von >= self.bis || self.bis >= geschosse {
            return Err("Ein Schacht verbindet mindestens zwei vorhandene Geschosse.".into());
        }
        crate::platte::pruefe(&self.kontur)?;
        if crate::platte::flaeche(&self.kontur) < 0.01 {
            return Err("Die lichte Kontur ist kleiner als 0,01 m².".into());
        }
        mass(self.wand, 0., 1., "Die Wanddicke")?;
        self.aussen()?;
        let Some(a) = &self.aufzug else { return Ok(()) };
        mass(a.kabine_breite, 0.3, 10., "Die Kabinenbreite")?;
        mass(a.kabine_tiefe, 0.3, 10., "Die Kabinentiefe")?;
        mass(a.tuer_breite, 0.3, 10., "Die lichte Türbreite")?;
        mass(a.tuer_hoehe, 0.5, 6., "Die Türhöhe")?;
        mass(a.grube, 0., 10., "Die Schachtgrube")?;
        if let Some(d) = a.sohle {
            mass(d, 0.05, 3., "Die Dicke der Grubensohle")?;
        }
        if let Some(d) = a.grubenwand {
            mass(d, 0.05, 2., "Die Dicke der Grubenwände")?;
            self.aussen_mit(d)?;
        }
        mass(a.kopf, 0., 20., "Der Schachtkopf")?;
        mass(a.vorplatz, 0.3, 10., "Die freie Fläche vor der Tür")?;
        if let Some(h) = &a.vorplatzhoehe { h.pruefen()?; }
        let halte = &a.halte;
        if halte.len() < 2 || halte.windows(2).any(|w| w[0] >= w[1]) {
            return Err("Ein Aufzug hält in mindestens zwei Geschossen, von unten nach oben genannt.".into());
        }
        if halte[0] != self.von || halte[halte.len() - 1] != self.bis {
            return Err("Der Schacht beginnt am untersten und endet am obersten Halt.".into());
        }
        let n = self.kontur.len();
        if a.tuerseite >= n {
            return Err("Diese Türseite gibt es an der Kontur nicht.".into());
        }
        let seite = self.kontur[a.tuerseite].dist(self.kontur[(a.tuerseite + 1) % n]);
        if a.tuer_breite > seite + EPS {
            return Err(format!(
                "Die Tür mit {} m passt nicht in die Schachtseite mit {} m.",
                zahl(a.tuer_breite, 2),
                zahl(seite, 2)
            ));
        }
        self.kabine().map(|_| ())
    }
    fn pruefe_hoehe(&self, book: &Book, h: &Hoehen) -> R<()> {
        let Some(a) = &self.aufzug else { return Ok(()) };
        for &i in &a.halte {
            let licht = h.decke_unten(i) - h.z(i);
            if a.tuer_hoehe > licht + EPS {
                return Err(format!(
                    "{}: Die Türhöhe {} m überschreitet die lichte Höhe {} m.",
                    befund::geschoss(book, i),
                    zahl(a.tuer_hoehe, 2),
                    zahl(licht, 2)
                ));
            }
        }
        Ok(())
    }
}

/// Alle Rampen und Schächte des Projekts.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Erschliessung {
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub rampen: BTreeMap<u32, Rampe>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub schaechte: BTreeMap<u32, Schacht>,
}
impl Erschliessung {
    pub fn is_empty(&self) -> bool {
        self.rampen.is_empty() && self.schaechte.is_empty()
    }
    /// Alle Bauteile mit Kennung und Name.
    pub fn liste(&self) -> Vec<(Bauteil, String)> {
        let r = self.rampen.values().map(|r| (r.bauteil(), r.titel()));
        let s = self.schaechte.values().map(|s| (s.bauteil(), s.titel()));
        r.chain(s).collect()
    }
    pub fn gibt_es(&self, b: Bauteil) -> bool {
        match b {
            Bauteil::Rampe(id) => self.rampen.contains_key(&id),
            Bauteil::Schacht(id) => self.schaechte.contains_key(&id),
        }
    }
    /// Kennung des geführten Bereichs.
    fn bereich(&self, b: Bauteil) -> Option<u32> {
        match b {
            Bauteil::Rampe(id) => self.rampen.get(&id)?.bereich,
            Bauteil::Schacht(id) => self.schaechte.get(&id).map(|s| s.bereich),
        }
    }

    /// Prüfung beim Öffnen und nach jeder Projektänderung. Ob Höhen und Decken
    /// noch passen, sagen die Befunde. Hier steht nur, was die Datei selbst
    /// unbrauchbar macht.
    pub fn pruefe(&self, teilebenen: &Teilebenen, geschosse: usize) -> R<()> {
        if self.rampen.len() + self.schaechte.len() > 256 {
            return Err("Mehr als 256 Rampen und Schächte im Projekt.".into());
        }
        let mut gefuehrt = BTreeMap::new();
        let mut merken = |id: u32, art: Art, titel: &str| {
            let da = teilebenen.bereiche.get(&id).is_some_and(|b| b.art == art);
            if !da || gefuehrt.insert(id, art).is_some() {
                return Err(format!("{titel}: Die zugehörige Deckenöffnung fehlt."));
            }
            Ok(())
        };
        for (id, r) in &self.rampen {
            if *id != r.id || !r.steigung.is_finite() {
                return Err("Kennung einer Rampe passt nicht.".into());
            }
            let t = r.titel();
            r.angabe.pruefe_form(geschosse).map_err(|e| format!("{t}: {e}"))?;
            if r.bereich.is_some() == r.angabe.hoehe.is_some() {
                return Err(format!("{t}: Die zugehörige Deckenöffnung fehlt."));
            }
            if let Some(b) = r.bereich {
                merken(b, Art::Rampe, &t)?;
            }
        }
        for (id, s) in &self.schaechte {
            if *id != s.id {
                return Err("Kennung eines Schachts passt nicht.".into());
            }
            let t = s.titel();
            s.angabe.pruefe_form(geschosse).map_err(|e| format!("{t}: {e}"))?;
            merken(s.bereich, Art::Schacht, &t)?;
        }
        let verwaist = teilebenen.bereiche.values().find(|b| b.art.gefuehrt() && !gefuehrt.contains_key(&b.id));
        match verwaist {
            Some(b) => Err(format!("{} gehört zu keiner Rampe und keinem Schacht.", b.oeffnung())),
            None => Ok(()),
        }
    }

    /// Öffnung, die das Bauteil am aktuellen Modell braucht.
    pub(crate) fn soll(&self, b: Bauteil, book: &Book, h: &Hoehen) -> R<Option<Bereich>> {
        let id = self.bereich(b).unwrap_or(0);
        match b {
            Bauteil::Rampe(r) => {
                let r = &self.rampen.get(&r).ok_or("Diese Rampe gibt es nicht.")?.angabe;
                r.pruefe_hoehe(h)?;
                if r.hoehe.is_some() {
                    return Ok(None);
                }
                let frei = befund::decke_darueber(book, h, r)? - h.z(r.von);
                let kontur = r.verlauf(h)?.oeffnung(frei)?;
                Ok(Some(Bereich { id, art: Art::Rampe, ebene: r.von, bis: r.von + 1, kontur }))
            }
            Bauteil::Schacht(s) => {
                let s = &self.schaechte.get(&s).ok_or("Diesen Schacht gibt es nicht.")?.angabe;
                s.pruefe_hoehe(book, h)?;
                Ok(Some(Bereich { id, art: Art::Schacht, ebene: s.von, bis: s.bis, kontur: s.kontur.clone() }))
            }
        }
    }

    /// Leitet Öffnung und Steigung des Bauteils neu ab.
    fn ableiten(&mut self, b: Bauteil, book: &Book, teilebenen: &mut Teilebenen, h: &Hoehen) -> R<()> {
        let alt = self.bereich(b);
        let neu = self.soll(b, book, h)?.map(|mut s| {
            s.id = alt.unwrap_or_else(|| teilebenen.naechster_bereich());
            s
        });
        if let Some(a) = alt {
            teilebenen.bereiche.remove(&a);
        }
        let id = neu.as_ref().map(|n| n.id);
        if let Some(n) = neu {
            teilebenen.bereiche.insert(n.id, n);
        }
        match (b, id) {
            (Bauteil::Rampe(r), id) => {
                let r = self.rampen.get_mut(&r).ok_or("Diese Rampe gibt es nicht.")?;
                r.bereich = id;
                r.steigung = r.angabe.verlauf(h)?.steigung;
            }
            (Bauteil::Schacht(s), Some(id)) => {
                self.schaechte.get_mut(&s).ok_or("Diesen Schacht gibt es nicht.")?.bereich = id;
            }
            (Bauteil::Schacht(_), None) => return Err("Die Schachtöffnung fehlt.".into()),
        }
        Ok(())
    }

    /// Folgt einer neuen Geschossordnung. `positionen` nennt je bisherigem
    /// Geschoss das neue, `None` für ein gelöschtes.
    pub(crate) fn umordnen(book: &mut Book, positionen: &[Option<usize>]) -> R<Vec<String>> {
        if book.erschliessung.is_empty() {
            return Ok(Vec::new());
        }
        let h = Hoehen::aus(book);
        let mut neu = book.erschliessung.clone();
        let ort = |i: usize, titel: &str| {
            positionen.get(i).copied().flatten().ok_or_else(|| {
                format!("{titel} beginnt, endet oder hält im gelöschten Geschoss. Zuerst das Bauteil ändern oder entfernen.")
            })
        };
        for r in neu.rampen.values_mut() {
            let t = r.titel();
            let (von, nach) = (ort(r.angabe.von, &t)?, ort(r.angabe.nach(), &t)?);
            r.angabe.von = von;
            if r.angabe.nach() != nach {
                return Err(format!("{t} verbindet danach keine benachbarten Geschosse mehr. Zuerst die Rampe ändern oder entfernen."));
            }
        }
        for s in neu.schaechte.values_mut() {
            let t = s.titel();
            let a = &mut s.angabe;
            (a.von, a.bis) = (ort(a.von, &t)?, ort(a.bis, &t)?);
            if a.von >= a.bis {
                return Err(format!("{t} steht danach auf dem Kopf. Zuerst den Schacht ändern oder entfernen."));
            }
            if let Some(x) = &mut a.aufzug {
                // Ein gelöschtes Zwischengeschoss verliert nur seinen Halt.
                x.halte = x.halte.iter().filter_map(|i| positionen.get(*i).copied().flatten()).collect();
                x.halte.sort_unstable();
            }
        }
        let mut teilebenen = book.teilebenen.clone();
        let mut hinweise = Vec::new();
        for (b, titel) in neu.liste() {
            neu.ableiten(b, book, &mut teilebenen, &h).map_err(|e| format!("{titel}: {e}"))?;
            hinweise.push(format!("{titel} · Öffnungen in der neuen Geschossordnung abgeleitet"));
        }
        let mut decken = book.decken.clone();
        teilebenen.abgleichen(&mut decken)?;
        (book.erschliessung, book.teilebenen, book.decken) = (neu, teilebenen, decken);
        Ok(hinweise)
    }
}
