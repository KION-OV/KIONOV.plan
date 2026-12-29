//! PLN-16 · Gleiche Fenster und Türen als ein Typ. Zu einem Typ gehört, was sich
//! gleich bestellen lässt: Bauart, Rohbaumaß, Rahmenmaße, Teilung und
//! Verschattung. Alles Übrige steht je Einbauort in der Tabelle des Blatts.
//!
//! Nummern, Raumbezug, Anschlag und Angaben kommen aus Tür- und Fensterliste
//! (PLN-08), die Maße aus [`crate::oeffnung`].
use crate::ausbau::geometrie::ebenen_doc;
use crate::ausfuehrung::kennung::Verzeichnis;
use crate::ausfuehrung::mass::mm;
use crate::detail::Book;
use crate::kern::{Doc, Item, Kind};
use crate::listen::{self, Spalte};
use crate::mitrechnung::mengenliste::Zustand;
use crate::oeffnung::{ansicht::rahmenlage, vorlage, wandform::masse_an, Richtung, Wandseite};
use crate::tuer::{liste, Angabenart};
use std::collections::BTreeMap;

/// Ohne Eintrag im Modell.
pub(crate) const OFFEN: &str = "offen";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Art {
    Fenster,
    Tuer,
}
impl Art {
    pub fn kind(self) -> Kind {
        match self {
            Self::Fenster => Kind::Window,
            Self::Tuer => Kind::Door,
        }
    }
    fn liste(self) -> listen::Art {
        match self {
            Self::Fenster => listen::Art::Fenster,
            Self::Tuer => listen::Art::Tuer,
        }
    }
    pub fn wort(self) -> &'static str {
        match self {
            Self::Fenster => "Fenster",
            Self::Tuer => "Tür",
        }
    }
}

/// Gleiche Öffnungen ohne ihre Angaben. Schnell genug für die Auswahl.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Gruppe {
    /// Dauerhafte Kennung der ersten Öffnung.
    pub anker: String,
    /// Prüfzahl über alle Merkmale des Typs.
    pub merkmal: String,
    /// Geschoss und Nummer, von unten nach oben.
    pub ids: Vec<(usize, u32)>,
}
impl Gruppe {
    /// Kennung für das Planbuch.
    pub fn objekt(&self) -> String {
        format!("{};{}", self.anker, self.merkmal)
    }
}

pub(crate) fn schluessel(book: &Book, id: u32) -> String {
    book.identity.key(&format!("item/{id}"))
}
pub(crate) fn wand_zu<'a>(d: &'a Doc, o: &Item) -> Option<&'a Item> {
    d.items.iter().find(|w| w.id == o.host && w.kind == Kind::Wall)
}
pub(crate) fn geschosse(book: &Book) -> usize {
    book.house.as_ref().map_or(1, |h| h.levels.len())
}

/// Prüfzahl nach FNV-1a. Sie hängt nur vom Text ab und bleibt damit auf jedem
/// Rechner gleich.
fn pruefzahl(text: &str) -> String {
    let h = text.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3));
    format!("{h:016x}")
}
fn merkmal(book: &Book, o: &Item, w: &Item) -> String {
    let roh = format!("{};{};{}", o.kind == Kind::Door, mm(o.a.dist(o.b)), mm(o.height));
    let Some(a) = book.oeffnungen.zu(o.id) else { return pruefzahl(&roh) };
    let m = masse_an(book, o, w, a);
    let mut a = a.clone();
    // Lage in der Wand und Angaben gehören zum Einbauort, nicht zum Typ.
    a.aussen = Wandseite::default();
    a.tuer = Default::default();
    if o.kind == Kind::Door {
        // Den Anschlag einer Tür trägt ihr Bauteil in der Zeichnung.
        a.richtung = Richtung::default();
    }
    let masse: Vec<i64> = m.stock.iter().chain(&m.licht).chain(&m.laibung).map(|v| mm(*v)).collect();
    pruefzahl(&format!("{roh};{masse:?};{}", serde_json::to_string(&a).unwrap_or_default()))
}

/// Alle Typen einer Art, geordnet nach ihrem ersten Einbauort.
pub(crate) fn gruppen(doc: &Doc, book: &Book, art: Art) -> Vec<Gruppe> {
    let mut out: Vec<Gruppe> = Vec::new();
    for ix in 0..geschosse(book) {
        let Some(d) = ebenen_doc(doc, book, ix) else { continue };
        let mut hier: Vec<&Item> = d.items.iter().filter(|i| i.kind == art.kind()).collect();
        hier.sort_by_key(|i| i.id);
        for o in hier {
            let Some(w) = wand_zu(d, o) else { continue };
            let merkmal = merkmal(book, o, w);
            match out.iter_mut().find(|g| g.merkmal == merkmal) {
                Some(g) => g.ids.push((ix, o.id)),
                None => out.push(Gruppe { anker: schluessel(book, o.id), merkmal, ids: vec![(ix, o.id)] }),
            }
        }
    }
    out
}

/// Typ zu einer Kennung aus dem Planbuch. Zuerst gilt die genannte Öffnung mit
/// ihrem heutigen Typ. Gibt es sie nicht mehr, gilt der Typ mit denselben
/// Merkmalen.
pub(crate) fn aufloesen(doc: &Doc, book: &Book, art: Art, objekt: &str) -> Result<Gruppe, String> {
    let (anker, merkmal) = objekt.rsplit_once(';').ok_or("Die Kennung dieses Blatts ist unvollständig.")?;
    let mut alle = gruppen(doc, book, art);
    let i = alle
        .iter()
        .position(|g| g.ids.iter().any(|(_, id)| schluessel(book, *id) == anker))
        .or_else(|| alle.iter().position(|g| g.merkmal == merkmal))
        .ok_or(match art {
            Art::Fenster => "Diesen Fenstertyp gibt es im Modell nicht mehr.",
            Art::Tuer => "Diesen Türtyp gibt es im Modell nicht mehr.",
        })?;
    Ok(alle.swap_remove(i))
}

/// Nummern wie `F-01` in der Reihenfolge der Gruppe.
pub(crate) fn kennungen(doc: &Doc, book: &Book, g: &Gruppe) -> Vec<String> {
    let nummer = |&(ix, id): &(usize, u32)| {
        let d = ebenen_doc(doc, book, ix)?;
        d.items.iter().find(|i| i.id == id).map(crate::oeffnung::kennung)
    };
    g.ids.iter().filter_map(nummer).collect()
}
/// Öffnungen, die beim Anlegen des Blatts zu seinem Typ gehörten und heute
/// einen eigenen bilden.
pub(crate) fn abgespalten(doc: &Doc, book: &Book, art: Art, objekt: &str) -> Vec<String> {
    let (Some((_, merkmal)), Ok(heute)) = (objekt.rsplit_once(';'), aufloesen(doc, book, art, objekt)) else {
        return Vec::new();
    };
    if heute.merkmal == merkmal {
        return Vec::new();
    }
    let frueher = gruppen(doc, book, art).into_iter().find(|g| g.merkmal == merkmal);
    frueher.map_or_else(Vec::new, |g| kennungen(doc, book, &g))
}

/// Eine Öffnung des Typs mit allem, was sich von Ort zu Ort unterscheiden kann.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Einbauort {
    pub ix: usize,
    pub id: u32,
    pub nummer: String,
    pub geschoss: String,
    pub raumbezug: String,
    pub wand: String,
    /// Kürzel und Titel des Wandaufbaus.
    pub aufbau: String,
    /// Über OK Fertigfußboden.
    pub bruestung: f64,
    pub anschlag: String,
    pub beschlag: String,
    pub schliessung: String,
    pub glas: String,
    pub schutz: String,
    /// Steht schon und wird nicht bestellt.
    pub bestand: bool,
}
/// Einbauorte mit demselben Schnitt.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Variante {
    pub aufbau: String,
    /// Stelle des gezeichneten Einbauorts in [`Typ::orte`].
    pub ort: usize,
    pub nummern: Vec<String>,
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Typ {
    pub art: Art,
    pub titel: String,
    /// Breite und Höhe in Metern.
    pub rohbau: [f64; 2],
    /// Rahmenaußenmaß. Fehlt ohne Bauart.
    pub stock: Option<[f64; 2]>,
    pub licht: Option<[f64; 2]>,
    pub teilung: String,
    pub verschattung: Option<String>,
    pub orte: Vec<Einbauort>,
    pub varianten: Vec<Variante>,
}
impl Typ {
    pub fn stueck(&self) -> usize {
        self.orte.len()
    }
    pub fn bestand(&self) -> usize {
        self.orte.iter().filter(|o| o.bestand).count()
    }
}

pub(crate) fn lesen(doc: &Doc, book: &Book, art: Art, objekt: &str) -> Result<Typ, String> {
    let gruppe = aufloesen(doc, book, art, objekt)?;
    let zeilen = listen::zeilen(doc, book, art.liste());
    let zeilen: BTreeMap<u32, &listen::Zeile> =
        zeilen.iter().filter(|z| z.zustand != Zustand::Rueckbau).filter_map(|z| Some((z.objekt?, z))).collect();
    let angaben: BTreeMap<u32, liste::Zeile> = liste::zeilen(doc, book).into_iter().map(|z| (z.id, z)).collect();
    let verzeichnis = Verzeichnis::lesen(doc, book);
    let mut typ: Option<Typ> = None;
    let mut schnitte: Vec<(String, i64, i64)> = Vec::new();
    for &(ix, id) in &gruppe.ids {
        let d = ebenen_doc(doc, book, ix).ok_or("Ein Geschoss fehlt.")?;
        let o = d.items.iter().find(|i| i.id == id).ok_or("Eine Öffnung fehlt.")?;
        let w = wand_zu(d, o).ok_or("Eine Wand fehlt.")?;
        let a = book.oeffnungen.zu(id);
        let (Some(z), Some(t)) = (zeilen.get(&id), angaben.get(&id)) else {
            return Err(format!("{} fehlt in der Liste.", crate::oeffnung::kennung(o)));
        };
        let typ = typ.get_or_insert_with(|| Typ {
            art,
            titel: match a {
                Some(a) => vorlage(&a.vorlage).map_or_else(|| a.vorlage.clone(), |v| v.titel.to_owned()),
                None => format!("{} ohne Bauart", art.wort()),
            },
            rohbau: t.rohbau,
            stock: a.map(|a| masse_an(book, o, w, a).stock),
            licht: t.licht,
            teilung: a.map_or_else(|| OFFEN.into(), |a| a.teilung()),
            verschattung: a.and_then(|a| a.verschattung).map(|v| v.text()),
            orte: Vec::new(),
            varianten: Vec::new(),
        });
        let spalte = |s: Spalte| z.angaben.get(&s).filter(|t| !t.is_empty()).cloned().unwrap_or_else(|| OFFEN.into());
        let schutz: Vec<String> =
            [Angabenart::Feuerschutz, Angabenart::Rauchschutz, Angabenart::Schallschutz, Angabenart::Antrieb]
                .into_iter()
                .filter(|x| t.angabe(*x) != liste::OFFEN)
                .map(|x| format!("{} {}", x.titel(), t.angabe(x)))
                .collect();
        let aufbau = verzeichnis
            .wand(w.id)
            .map_or_else(|| format!("Aufbau offen, {} mm", mm(w.thick)), |a| format!("{} · {}", a.kuerzel, a.titel));
        // Ein eigener Schnitt lohnt nur, wo die Wand oder die Höhenlage anders ist.
        let lage = a.map_or(0, |a| mm(rahmenlage(book, o, w, a)));
        let schnitt = (aufbau.clone(), lage, mm(o.sill));
        let nr = typ.orte.len();
        match schnitte.iter().position(|s| *s == schnitt) {
            Some(i) => typ.varianten[i].nummern.push(z.nummer.clone()),
            None => {
                schnitte.push(schnitt);
                typ.varianten.push(Variante { aufbau: aufbau.clone(), ort: nr, nummern: vec![z.nummer.clone()] });
            }
        }
        typ.orte.push(Einbauort {
            ix,
            id,
            nummer: z.nummer.clone(),
            geschoss: book.level_name(ix),
            raumbezug: spalte(Spalte::Raumbezug),
            wand: spalte(Spalte::WandNr),
            aufbau,
            bruestung: o.sill,
            anschlag: spalte(Spalte::Anschlag),
            beschlag: spalte(Spalte::Beschlag),
            schliessung: spalte(Spalte::Schliessung),
            glas: t.angabe(Angabenart::Verglasung).to_owned(),
            schutz: if schutz.is_empty() { OFFEN.into() } else { schutz.join(" · ") },
            bestand: z.zustand == Zustand::Bestand,
        });
    }
    typ.ok_or_else(|| "Der Typ hat keine Öffnungen.".into())
}

/// Nummern in Kurzform, bei vielen etwa `F-01, F-02 und 6 weitere`.
pub(crate) fn nummern(n: &[String], hoechstens: usize) -> String {
    if n.len() <= hoechstens {
        return n.join(", ");
    }
    let k = hoechstens.saturating_sub(1).max(1);
    format!("{} und {} weitere", n[..k].join(", "), n.len() - k)
}
