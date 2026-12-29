//! Aufbauten mit Kürzeln wie `AW 01`. Das Verzeichnis entsteht immer aus dem
//! ganzen Projekt. Deshalb trägt derselbe Aufbau auf jedem Blatt dasselbe Kürzel.
//!
//! Gezählt wird je Art in der Reihenfolge der kleinsten Bauteilnummer. Kommt ein
//! neuer Aufbau dazu, bleiben die Kürzel der älteren in der Regel gleich. Fällt
//! ein Aufbau weg, rücken die folgenden auf.
use super::rohbau;
use super::schraffur::Baustoff;
use crate::ausbau;
use crate::detail::{Book, Spec};
use crate::kern::{Doc, Item, Kind, Pt};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Art {
    Aussenwand,
    Innenwand,
    Glaswand,
    Decke,
    Boden,
    Wandbekleidung,
    Deckenbekleidung,
    Sockel,
    Dach,
}
impl Art {
    pub fn kuerzel(self) -> &'static str {
        match self {
            Self::Aussenwand => "AW",
            Self::Innenwand => "IW",
            Self::Glaswand => "GW",
            Self::Decke => "DE",
            Self::Boden => "BO",
            Self::Wandbekleidung => "WB",
            Self::Deckenbekleidung => "DB",
            Self::Sockel => "SO",
            Self::Dach => "DA",
        }
    }
    pub fn titel(self) -> &'static str {
        match self {
            Self::Aussenwand => "Außenwand",
            Self::Innenwand => "Innenwand",
            Self::Glaswand => "Glastrennwand",
            Self::Decke => "Rohdecke",
            Self::Boden => "Fußbodenaufbau",
            Self::Wandbekleidung => "Wandbekleidung",
            Self::Deckenbekleidung => "Deckenbekleidung",
            Self::Sockel => "Sockelleiste",
            Self::Dach => "Dach",
        }
    }
    /// Reihenfolge der Schichten in [`Aufbau::schichten`].
    pub fn richtung(self) -> &'static str {
        match self {
            Self::Aussenwand | Self::Dach => "von außen nach innen",
            Self::Innenwand | Self::Glaswand => "von Seite zu Seite",
            Self::Decke | Self::Boden | Self::Deckenbekleidung => "von oben nach unten",
            Self::Wandbekleidung | Self::Sockel => "von der Wand in den Raum",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Schicht {
    pub name: String,
    /// Dicke in Millimetern.
    pub mm: f64,
    /// `None` bei einem Hohlraum und bei unbekanntem Baustoff.
    pub stoff: Option<Baustoff>,
    pub hohl: bool,
}

/// Bauteil, dem ein Aufbau zugeordnet ist.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Bauteil {
    Wand(u32),
    /// Rohdecke unter dem Geschoss.
    Decke(usize),
    /// Decke über dem obersten Geschoss.
    Dachdecke,
    /// Mehrschichtige Decke aus dem Deckenwerkzeug.
    Deckenbauteil(u32),
    /// Fußboden des Geschosses, soweit ein Raum keinen eigenen hat.
    Boden(usize),
    /// Fußboden, Bekleidung oder Sockel aus dem Innenausbau.
    Ausbau(u32),
    Dach(String),
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Aufbau {
    /// Etwa `AW 01`.
    pub kuerzel: String,
    pub art: Art,
    pub titel: String,
    pub schichten: Vec<Schicht>,
    pub bauteile: Vec<Bauteil>,
}
impl Aufbau {
    /// Gesamtdicke in Millimetern.
    pub fn dicke(&self) -> f64 {
        self.schichten.iter().map(|s| s.mm).sum()
    }
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Verzeichnis {
    pub aufbauten: Vec<Aufbau>,
    zu: BTreeMap<Bauteil, usize>,
}
impl Verzeichnis {
    /// Liest alle Aufbauten des Projekts. `doc` ist die Zeichnung des aktiven
    /// Geschosses, die übrigen Geschosse kommen aus dem Gebäude.
    pub fn lesen(doc: &Doc, book: &Book) -> Self {
        let mut v = Self::default();
        let geschosse = book.house.as_ref().map_or(1, |h| h.levels.len());
        let mut waende: Vec<(u32, Art, String, Vec<Schicht>)> = Vec::new();
        for ix in 0..geschosse {
            let plan = book.house.as_ref().map_or(doc, |h| h.doc(doc, ix));
            let rand = book.house.as_ref().map(|h| h.levels[ix].plate.outline.as_slice()).unwrap_or(&[]);
            waende.extend(plan.items.iter().filter(|w| w.kind == Kind::Wall).filter_map(|w| wandaufbau(book, w, rand)));
        }
        waende.sort_by_key(|w| w.0);
        for (id, art, titel, schichten) in waende {
            v.eintragen(art, titel, schichten, Bauteil::Wand(id));
        }
        if let Some(h) = &book.house {
            for (ix, f) in h.levels.iter().enumerate() {
                let (titel, s) = rohdecke(&f.plate);
                v.eintragen(Art::Decke, titel, s, Bauteil::Decke(ix));
            }
            let (titel, s) = rohdecke(&h.roof);
            v.eintragen(Art::Decke, titel, s, Bauteil::Dachdecke);
        }
        for (id, d) in &book.decken.liste {
            let s = d.typ.schichten.iter().rev().map(|s| {
                let name = crate::platte::decke::baustoff(&s.stoff).map_or_else(|| s.rolle.label().to_owned(), |m| m.name.clone());
                Schicht { stoff: Baustoff::aus_name(&name), name, mm: s.dicke * 1000., hohl: false }
            });
            v.eintragen(Art::Decke, d.typ.name.clone(), s.collect(), Bauteil::Deckenbauteil(*id));
        }
        if let Some(h) = &book.house {
            for (ix, f) in h.levels.iter().enumerate() {
                v.eintragen(Art::Boden, "Fußboden des Geschosses".into(), fussboden(&f.plate), Bauteil::Boden(ix));
            }
        }
        for (id, a) in &book.ausbau.liste {
            let art = match a.art() {
                ausbau::Art::Boden => Art::Boden,
                ausbau::Art::Wand => Art::Wandbekleidung,
                ausbau::Art::Decke => Art::Deckenbekleidung,
                ausbau::Art::Sockel => Art::Sockel,
            };
            let mut s: Vec<_> = a.typ.schichten.iter().map(|s| ausbauschicht(s, a.hoehe, &a.typ)).collect();
            if art == Art::Boden {
                s.reverse();
            }
            v.eintragen(art, a.typ.name.clone(), s, Bauteil::Ausbau(*id));
        }
        for d in crate::baukoerper::dach::daecher(book) {
            let Some(t) = crate::baukoerper::dach::Dachtyp::finden(&d.typ) else { continue };
            let s = t.schichten.iter().map(|(name, mm)| Schicht {
                name: (*name).to_owned(),
                mm: *mm,
                stoff: Baustoff::aus_name(name),
                hohl: *name == "Hinterlüftung",
            });
            v.eintragen(Art::Dach, t.name.to_owned(), s.collect(), Bauteil::Dach(d.id.clone()));
        }
        v
    }
    fn eintragen(&mut self, art: Art, titel: String, schichten: Vec<Schicht>, teil: Bauteil) {
        if schichten.is_empty() {
            return;
        }
        let gleich = |a: &Aufbau| {
            a.art == art
                && a.schichten.len() == schichten.len()
                && a.schichten.iter().zip(&schichten).all(|(x, y)| x.name == y.name && x.stoff == y.stoff && (x.mm - y.mm).abs() < 0.05)
        };
        let i = self.aufbauten.iter().position(gleich).unwrap_or_else(|| {
            let nr = self.aufbauten.iter().filter(|a| a.art == art).count() + 1;
            let kuerzel = format!("{} {nr:02}", art.kuerzel());
            self.aufbauten.push(Aufbau { kuerzel, art, titel, schichten, bauteile: Vec::new() });
            self.aufbauten.len() - 1
        });
        self.aufbauten[i].bauteile.push(teil.clone());
        self.zu.insert(teil, i);
    }
    /// Aufbau eines Bauteils. `None` heißt: Der Aufbau ist nicht festgelegt.
    pub fn zu(&self, teil: &Bauteil) -> Option<&Aufbau> {
        self.zu.get(teil).map(|&i| &self.aufbauten[i])
    }
    pub fn wand(&self, id: u32) -> Option<&Aufbau> {
        self.zu(&Bauteil::Wand(id))
    }
    /// Rohdecke unter dem Geschoss.
    pub fn decke(&self, ix: usize) -> Option<&Aufbau> {
        self.zu(&Bauteil::Decke(ix))
    }
    /// Fußboden des Geschosses ohne eigenen Fußboden im Raum.
    pub fn boden(&self, ix: usize) -> Option<&Aufbau> {
        self.zu(&Bauteil::Boden(ix))
    }
    pub fn ausbau(&self, id: u32) -> Option<&Aufbau> {
        self.zu(&Bauteil::Ausbau(id))
    }
    pub fn finden(&self, kuerzel: &str) -> Option<&Aufbau> {
        self.aufbauten.iter().find(|a| a.kuerzel == kuerzel)
    }
}

/// Liegt die Wandachse auf dem Rand der Geschossplatte?
fn am_rand(w: &Item, rand: &[Pt]) -> bool {
    let m = (w.a + w.b) * 0.5;
    (0..rand.len()).any(|i| {
        let (a, b) = (rand[i], rand[(i + 1) % rand.len()]);
        let len = a.dist(b);
        if len < 1e-6 {
            return false;
        }
        let u = (b - a) * len.recip();
        let x = rohbau::dot(m - a, u);
        (-0.01..=len + 0.01).contains(&x) && rohbau::cross(m - a, u).abs() < 0.01
    })
}
fn wandaufbau(book: &Book, w: &Item, rand: &[Pt]) -> Option<(u32, Art, String, Vec<Schicht>)> {
    if let Some(g) = book.glaswaende.zu(w.id) {
        let s = Schicht { name: "Trennwandglas".into(), mm: g.glas * 1000., stoff: Some(Baustoff::Glas), hohl: false };
        return Some((w.id, Art::Glaswand, "Glastrennwand mit Profilen".into(), vec![s]));
    }
    let s = rohbau::aufbau(book, w)?;
    let art = if s.partition() && !am_rand(w, rand) { Art::Innenwand } else { Art::Aussenwand };
    let titel = format!("{} {}", s.core_name(), zahl(f64::from(s.core)));
    Some((w.id, art, titel, wandschichten(s, art)))
}
fn wandschichten(s: &Spec, art: Art) -> Vec<Schicht> {
    let lagen = s.layers();
    (0..4)
        .filter(|&i| lagen[i].2 > 0.)
        .map(|i| {
            let name = s.layer_material(i).map_or_else(
                || if i == 0 && art == Art::Innenwand { "Innenputz".to_owned() } else { lagen[i].1.to_owned() },
                |m| m.name.clone(),
            );
            Schicht { name, mm: f64::from(lagen[i].2), stoff: rohbau::schichtstoff(s, i), hohl: false }
        })
        .collect()
}
fn rohdecke(p: &crate::gebaeude::Plate) -> (String, Vec<Schicht>) {
    let schicht = |name: &str, dicke: f64, stoff| Schicht { name: name.into(), mm: runden(dicke * 1000.), stoff: Some(stoff), hohl: false };
    let Some(b) = &p.holz else {
        let mm = runden(p.slab * 1000.);
        return (format!("Stahlbetondecke {}", zahl(mm)), vec![schicht("Stahlbeton", p.slab, Baustoff::Stahlbeton)]);
    };
    let mut s = vec![
        schicht("Beplankung", b.beplankung, Baustoff::HolzLaengs),
        schicht(
            &format!("Holzbalken {} × {} mm, Abstand {} mm", zahl(b.breite * 1000.), zahl(b.hoehe * 1000.), zahl(b.abstand * 1000.)),
            b.hoehe,
            Baustoff::HolzQuer,
        ),
        schicht("Untersicht", b.untersicht, Baustoff::Platte),
    ];
    s.retain(|s| s.mm > 0.);
    ("Holzbalkendecke".into(), s)
}
/// Fußbodenzone der Geschossplatte, von oben nach unten.
fn fussboden(p: &crate::gebaeude::Plate) -> Vec<Schicht> {
    [
        ("Belag", p.top, Baustoff::Belag),
        ("Estrich", p.screed, Baustoff::Estrich),
        ("Trittschalldämmung", p.finish - p.top - p.screed, Baustoff::DaemmungWeich),
    ]
    .into_iter()
    .map(|(name, d, stoff)| Schicht { name: name.into(), mm: runden(d * 1000.), stoff: Some(stoff), hohl: false })
    .filter(|s| s.mm > 0.)
    .collect()
}
fn ausbauschicht(s: &ausbau::Schicht, hoehe: Option<f64>, typ: &ausbau::Typ) -> Schicht {
    let hohl = s.stoff.hohl();
    // Beim Hohl- und Doppelboden nimmt der Hohlraum die eingestellte Höhe auf.
    // Die Decke hängt vom Geschoss ab, dort steht die Höhe als Kote am Raum.
    let mehr = hoehe.filter(|_| hohl && typ.art == ausbau::Art::Boden).map_or(0., |h| h - typ.dicke());
    let hohlraeume = typ.schichten.iter().filter(|s| s.stoff.hohl()).count().max(1) as f64;
    Schicht {
        name: s.name.clone(),
        mm: runden((s.dicke + mehr / hohlraeume) * 1000.),
        stoff: Baustoff::ausbau(s.stoff, &s.name),
        hohl,
    }
}
/// Zehntelmillimeter ohne Rechenrest.
fn runden(mm: f64) -> f64 {
    (mm * 10.).round() / 10.
}
fn zahl(mm: f64) -> String {
    let t = format!("{:.1}", runden(mm));
    t.strip_suffix(".0").unwrap_or(&t).replace('.', ",")
}
