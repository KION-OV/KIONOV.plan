//! Verknüpfte Blätter. Papiergrößen, Ausschnitte und Stifte in Millimetern.
//! Gespeichert sind die Quellen und die Platzierung. Zeichenbefehle entstehen
//! bei jedem Aufruf aus dem aktuellen Modell und dem zugehörigen Detailbuch.
use crate::{
    app::{bold, txt, Plan, RED, TEAL},
    ausgabe::{Meta, LANG},
    detail::{Basis, Book, CUTS},
    kern::{Doc, Kind, Pt},
    planblatt::{Drawing, Mark, Page, SIZES},
};
use eframe::egui::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

pub(crate) mod abwicklung; // PLN-05, PLN-16
pub(crate) mod auftrag; // PLN-05
mod ausfuehrungsblatt; // PLN-18
mod ausfuehrungsprobe; // PLN-18
mod ausfuehrungssatz; // PLN-18
pub(crate) mod blattangaben; // PLN-18
pub(crate) mod blattarten; // PLN-05
pub(crate) mod dachbild; // PLN-05
mod detailreihe; // DET-05
mod druck;
pub(crate) use druck::schriftbreiten;
mod editor;
mod fachauftrag; // PLN-05
mod fassung; // PLN-11
mod format; // PLN-18
pub(crate) mod hoehen; // PLN-05
mod lageplan; // PLN-05
mod layout;
pub(crate) mod folgen;
pub(crate) use layout::{ansichtsmarken, schnittmarken}; // PLN-13
mod listenblatt; // PLN-08
pub(crate) use listenblatt::Gelegt; // PLN-08
pub(crate) mod offenliste; // KI-16
mod planliste; // PLN-18
mod punkte; // PLN-18
mod revision;
mod revisionsprobe; // PLN-11
mod schnittlinie; // PLN-05
mod sprache;
mod stand; // PLN-05
pub(crate) mod uebergabe; // PLN-12, KOD-07
mod uebersicht; // PLN-18
mod vergleich; // PLN-11
mod vorpruefung; // PLN-18
pub(crate) use auftrag::Auftrag;
pub(crate) use fachauftrag::FACHAUFTRAG;
pub(crate) use sprache::Sprache; // DET-03
/// PLN-07: Gebäudeschnitt als Zeichnung in Papiermillimetern.
pub(crate) fn schnittblatt(doc: &Doc, book: &Book, ebene: usize, massstab: u32, lang: usize) -> Result<crate::planblatt::Drawing, String> {
    let achse = book.section.ok_or("Schnittlinie fehlt.")?;
    layout::schnitt(doc, book, achse, ebene, massstab, lang, lang, layout::Textlage::VonHand).map(|s| s.0)
}
/// DET-06: Anschlussdetail als Zeichnung in Papiermillimetern, `schnitt` ist
/// die Stelle in [`CUTS`].
pub(crate) fn detailblatt(doc: &Doc, book: &Book, id: u32, schnitt: usize, massstab: u32, lang: usize) -> Result<crate::planblatt::Drawing, String> {
    layout::detail(doc, book, id, schnitt, massstab, lang, lang, true)
}
pub(crate) fn pdf(doc: &Doc, book: &Book) -> Result<Vec<u8>, String> {
    layout::pdf(doc, book, &book.sheets)
}
#[cfg(test)]
mod ableitungstest; // PLN-05
#[cfg(test)]
mod ausfuehrungstest; // PLN-18
#[cfg(test)]
mod beschriftungstest; // PLN-13 bis PLN-19
#[cfg(test)]
mod grundrisstest; // PLN-13
#[cfg(test)]
mod revisionstest; // PLN-11
#[cfg(test)]
mod tests;
#[cfg(test)]
mod werkblatttest; // PLN-16
#[cfg(test)]
mod tragwerkstest; // PLN-06

/// So viele Blätter fasst ein Planbuch. Ein Satz Ausführungspläne braucht mehr
/// als die früheren 48.
pub(crate) const BLAETTER: usize = 160;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct Sheets {
    pages: Vec<Sheet>,
    secondary: Option<usize>,
    ui: usize,
    terms: Option<usize>,
    dates: Option<usize>,
    numbers: Option<usize>,
    last: Option<revision::Record>,
    log: Vec<revision::Entry>,
    /// PLN-05: Modellstände der abgeleiteten Blätter.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    staende: Vec<stand::Modellstand>,
    /// PLN-18: Angaben im Plankopf aller Ausführungspläne.
    #[serde(skip_serializing_if = "ausfuehrungsblatt::Kopfangaben::ist_leer")]
    kopf: ausfuehrungsblatt::Kopfangaben,
}
impl Sheets {
    /// Sprache der Bedienung, eingestellt unter „Sprachen und Druck“.
    pub(crate) fn bedienung(&self) -> Sprache {
        Sprache::neu(self.ui)
    }
    #[cfg(test)]
    pub(crate) fn bedienung_setzen(&mut self, lang: usize) {
        self.ui = lang;
    }
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Sheet {
    nr: String,
    name: String,
    index: String,
    format: usize,
    views: Vec<View>,
    /// PLN-05: Nummer des festgehaltenen Modellstands. Ohne Stand folgt das
    /// Blatt laufend dem Modell.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    stand: Option<u32>,
    /// PLN-11: Kurztext für den Plankopf der nächsten Ausgabe.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    aenderung: String,
    /// PLN-11: Revisionszeilen aller Ausgaben, die neueste zuletzt.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    revisionen: Vec<fassung::Revision>,
    /// PLN-18: Blattaufbau eines Ausführungsplans. Ohne ihn bleibt das Blatt
    /// ein Entwurf in `format`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    ausfuehrung: Option<ausfuehrungsblatt::Ausfuehrung>,
}
/// Was eine Ansicht auf dem Blatt zeigt. `Fach` nennt eine Zeichnungsart aus
/// [`blattarten`] und deren Gegenstand.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Source {
    Plan(usize),
    Section(usize),
    Elevation(u8),
    Detail(u32, usize),
    Fach(String, String),
    /// PLN-08: Raumbuch, Tür-, Fenster- oder Bauteilliste.
    Liste(crate::listen::Blattliste),
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct View {
    source: Source,
    token: String,
    x: f32,
    y: f32,
    scale: u32,
    pen: f32,
    #[serde(default)]
    marks: Vec<Addition>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Addition {
    a: [f32; 2],
    b: [f32; 2],
    text: String,
    author: String,
    basis: String,
}
impl Source {
    fn token(&self, b: &Book) -> String {
        match self {
            Self::Detail(id, _) => b.identity.part("item", id),
            Self::Plan(ix) | Self::Section(ix) => b.identity.part("storey", ix),
            Self::Liste(l) => l.geschoss.map_or_else(String::new, |ix| b.identity.part("storey", ix)), // PLN-08
            _ => String::new(),
        }
    }
    /// Maßstab beim ersten Platzieren.
    fn startmassstab(&self, doc: &Doc, b: &Book) -> u32 {
        match self {
            Self::Detail(..) => 5,
            Self::Fach(art, objekt) => blattarten::finden(art)
                .and_then(|a| (a.angebot)(doc, b).into_iter().find(|x| x.objekt == *objekt))
                .map_or(100, |x| x.massstab),
            _ => 100,
        }
    }
    fn scales(&self) -> &'static [u32] {
        match self {
            // DET-05: Fensteranschlüsse gibt es in sechs Detailstufen.
            Self::Detail(..) if self.fensteranschluss() => &crate::detailstufe::MASSSTAEBE,
            Self::Detail(..) => &[5, 10],
            Self::Fach(art, _) => blattarten::finden(art).map_or(&[][..], |a| a.massstaebe),
            Self::Liste(_) => &[1], // PLN-08: Papiermaß, kein Maßstab
            _ => &[20, 50, 100, 200],
        }
    }
    fn label(&self, m: &Meta, b: &Book) -> String {
        match *self {
            Self::Liste(ref l) => l.titel(m, b), // PLN-08
            Self::Plan(ix) => format!(
                "{}  ·  {}",
                m.t("Grundriss", "Pianta", "Floor plan", "Plan"),
                b.level_label(ix, m.lang, false)
            ),
            Self::Section(ix) => format!(
                "{} A–A  ·  {}",
                m.t("Schnitt", "Sezione", "Section", "Coupe"),
                b.level_label(ix, m.lang, false)
            ),
            Self::Elevation(dir) => format!(
                "{}  ·  {}",
                m.t("Ansicht", "Prospetto", "Elevation", "Façade"),
                [
                    m.t("Süd", "Sud", "South", "Sud"),
                    m.t("West", "Ovest", "West", "Ouest"),
                    m.t("Nord", "Nord", "North", "Nord"),
                    m.t("Ost", "Est", "East", "Est")
                ]
                .get(dir as usize)
                .unwrap_or(&"–")
            ),
            Self::Fach(ref art, ref objekt) => blattarten::finden(art)
                .map_or_else(|| format!("Unbekannte Blattart „{art}“"), |a| (a.titel)(m, b, objekt)),
            Self::Detail(id, ix) => {
                let title = [
                    m.t("Sohlbank", "Davanzale", "Sill", "Appui"),
                    m.t("Laibung", "Spalletta", "Jamb", "Tableau"),
                    m.t("Sturz", "Architrave", "Head", "Linteau"),
                    m.t("Sockel", "Zoccolo", "Base", "Soubassement"),
                    m.t("Deckenrand", "Bordo solaio", "Slab edge", "Rive de dalle"),
                ];
                format!(
                    "D{:02}  {}  ·  {}-{id:02}",
                    ix + 1,
                    title.get(ix).unwrap_or(&"–"),
                    if ix < 3 { "F" } else { "W" }
                )
            }
        }
    }
}
impl View {
    fn new(source: Source, b: &Book, x: f32, y: f32, scale: u32) -> Self {
        Self {
            token: source.token(b),
            source,
            x,
            y,
            scale,
            pen: 0.25,
            marks: Vec::new(),
        }
    }
}
fn valid_text(t: &str, n: usize) -> bool {
    t.chars().count() <= n && !t.chars().any(|c| c.is_control())
}
/// Prüft die Blätter des Planbuchs oder einer ausgegebenen Fassung.
fn blaetter_pruefen(pages: &[Sheet]) -> Result<(), String> {
    if pages.len() > BLAETTER {
        return Err(format!("Das Planbuch fasst höchstens {BLAETTER} Blätter."));
    }
    let mut ids = BTreeSet::new();
    for p in pages {
        if !valid_text(&p.nr, 16)
            || p.nr.trim().is_empty()
            || !ids.insert(p.nr.trim().to_lowercase())
            || !valid_text(&p.name, 64)
            || p.name.trim().is_empty()
            || !valid_text(&p.index, 12)
            || p.format >= SIZES.len()
            || p.views.len() > 24
            || !fassung::zeilen_gueltig(p)
            || !ausfuehrungsblatt::pruefen(p)
        {
            return Err(
                "Blattnummern müssen eindeutig sein. Blattname, Index und Format prüfen."
                    .into(),
            );
        }
        for v in &p.views {
            let ok = match &v.source {
                Source::Plan(i) | Source::Section(i) => *i < crate::gebaeude::MAX_LEVELS,
                Source::Elevation(i) => *i < 4,
                Source::Detail(id, c) => *id != 0 && *c < CUTS.len(),
                Source::Fach(art, objekt) => {
                    !art.is_empty() && valid_text(art, 40) && valid_text(objekt, 4096)
                }
                // PLN-08
                Source::Liste(l) => l.teil < 48 && l.geschoss.is_none_or(|i| i < crate::gebaeude::MAX_LEVELS),
            };
            // Eine unbekannte Blattart bleibt lesbar und meldet sich auf dem Blatt.
            let massstab = match &v.source {
                Source::Fach(art, _) if blattarten::finden(art).is_none() => {
                    (1..=10_000).contains(&v.scale)
                }
                s => s.scales().contains(&v.scale),
            };
            if !ok
                || !valid_text(&v.token, 140)
                || !massstab
                || !(0.1..=1.).contains(&v.pen)
                || ![v.x, v.y].iter().all(|t| t.abs() <= 2000.)
                || v.marks.len() > 128
            {
                return Err(format!("{} · Ungültiger Ausschnitt.", p.nr));
            }
            for n in &v.marks {
                if !n.a.iter().chain(n.b.iter()).all(|q| q.abs() < 100_000.)
                    || !valid_text(&n.text, 80)
                    || !valid_text(&n.author, 128)
                    || !valid_text(&n.basis, 128)
                {
                    return Err("Ergänzung am Ausschnitt prüfen.".into());
                }
            }
        }
    }
    Ok(())
}
impl Sheets {
    pub(crate) fn reorder_levels(
        &mut self,
        before: &Book,
        positions: &[Option<usize>],
    ) -> (usize, usize) {
        let (mut moved, mut missing) = (0, 0);
        for v in self.pages.iter_mut().flat_map(|p| &mut p.views) {
            if v.source.token(before) != v.token {
                continue;
            }
            if let Source::Plan(ix)
            | Source::Section(ix)
            | Source::Liste(crate::listen::Blattliste { geschoss: Some(ix), .. }) = &mut v.source
            {
                if let Some(next) = positions.get(*ix).copied().flatten() {
                    moved += usize::from(*ix != next);
                    *ix = next;
                } else {
                    missing += 1
                }
            }
        }
        (moved, missing)
    }
    pub fn is_empty(&self) -> bool {
        self == &Self::default()
    }
    pub fn validate(&self) -> Result<(), String> {
        revision::validate(self)?;
        stand::pruefen(self)?;
        self.kopf.pruefen()?; // PLN-18
        if self.pages.len() > BLAETTER
            || self.ui > 3
            || [self.secondary, self.dates, self.terms, self.numbers]
                .into_iter()
                .flatten()
                .any(|l| l > 3)
        {
            return Err("Planbuch hat zu viele Blätter oder eine unbekannte Sprache.".into());
        }
        fassung::pruefen(self)?; // PLN-11
        blaetter_pruefen(&self.pages)
    }
    fn first(b: &Book) -> Self {
        Self {
            pages: vec![Sheet {
                nr: "A-01".into(),
                name: "Übersicht".into(),
                index: b.meta.revision.clone(),
                format: b.meta.format.min(2),
                views: vec![View::new(Source::Plan(b.index()), b, 18., 29., 100)],
                ..Default::default()
            }],
            ..Default::default()
        }
    }
    fn demo(b: &Book) -> Self {
        let view = |s, x, y, scale| View::new(s, b, x, y, scale);
        let page = |nr: &str, name: &str, format, views| Sheet {
            nr: nr.into(),
            name: name.into(),
            format,
            index: "A".into(),
            views,
            ..Default::default()
        };
        Self {
            pages: vec![
                page(
                    "A-01",
                    "Grundriss und Schnitt",
                    1,
                    vec![
                        view(Source::Plan(0), 18., 29., 50),
                        view(Source::Section(0), 333., 29., 100),
                        view(Source::Elevation(0), 337., 186., 100),
                    ],
                ),
                page(
                    "A-02",
                    "Hof und Obergeschoss",
                    1,
                    vec![
                        view(Source::Plan(1), 18., 29., 50),
                        view(Source::Elevation(1), 340., 29., 100),
                        view(Source::Detail(18, 1), 334., 167., 5),
                    ],
                ),
                page(
                    "D-01",
                    "Fenster am Hof",
                    1,
                    vec![
                        view(Source::Detail(18, 0), 14., 30., 5),
                        view(Source::Detail(18, 1), 211., 30., 5),
                        view(Source::Detail(18, 2), 404., 30., 5),
                        view(Source::Section(0), 20., 195., 100),
                        view(Source::Elevation(1), 297., 195., 100),
                    ],
                ),
                page(
                    "D-02",
                    "Sockel und Deckenrand",
                    0,
                    vec![
                        view(Source::Detail(6, 3), 18., 31., 10),
                        view(Source::Detail(42, 4), 218., 31., 10),
                    ],
                ),
            ],
            ..Default::default()
        }
    }
}
#[derive(Default)]
pub struct Editor {
    pub open: bool,
    draft: Sheets,
    start: Sheets,
    /// Beim Öffnen gezeigter Stand. Ein vorbereitetes erstes Blatt ist noch
    /// keine eigene Eingabe und darf den Wechsel nicht aufhalten.
    vorlage: Sheets,
    page: usize,
    active: usize,
    message: String,
    discard: bool,
    anchor: Option<Pos2>,
    addition: bool,
    first_point: Option<Pos2>,
    caption: String,
    review: Option<revision::Release>,
    /// PLN-11: Vergleich mit der letzten Ausgabe, vor der Freigabe.
    abgleich: Option<Vec<revision::Blattabgleich>>,
    /// PLN-11: Name der prüfenden Person. Nie vorbelegt.
    person: String,
    /// PLN-18: Blätter, die diese Person mit der Ausgabe zur Ausführung freigibt.
    frei: BTreeSet<String>,
    /// PLN-18: gewählter offener Punkt auf dem gezeigten Blatt.
    punkt: Option<(usize, vorpruefung::Punkt)>,
    /// PLN-18: Stelle im Modell, zu der ein offener Punkt führt.
    zeigen: Option<blattangaben::Ziel>,
    /// PLN-11: eine frühere Ausgabe zum Lesen.
    fassung: Option<Box<fassung::Geoeffnet>>,
    /// PLN-05: in der Seitenleiste gewählter Auftrag, läuft nach dem Bild.
    wunsch: Option<Auftrag>,
    /// PLN-13: gewählte Schreibweise oder Kürzel, laufen nach dem Bild.
    vorgaben: Option<crate::ausfuehrung::auftrag::Auftrag>,
    lagen: auftrag::Lagen,
    /// PLN-13: vergrößerter Teil des Blatts für die Prüfbilder, in
    /// Papiermillimetern.
    ausschnitt: Option<Rect>,
}
// Verweise bleiben auch nach einer Umnummerierung an ihre Herkunft gebunden.
impl Sheets {
    /// BIM-13: ein Blatt mit der Südansicht für die Prüfbilder.
    pub(crate) fn suedansicht(b: &Book) -> Self {
        let mut a = Self::first(b);
        a.pages.truncate(1);
        a.pages[0].name = "Südansicht".into();
        a.pages[0].views = vec![View::new(Source::Elevation(0), b, 30., 40., 50)];
        a
    }
    pub(crate) fn impact_sample(b: &Book) -> Self {
        let mut a = Self::first(b);
        a.pages[0]
            .views
            .push(View::new(Source::Detail(125, 1), b, 330., 34., 5));
        a.pages[0].name = "Erdgeschoss und Laibung".into();
        a.pages[0].format = 1;
        a.pages.push(Sheet {
            nr: "A-02".into(),
            name: "Obergeschoss".into(),
            index: b.meta.revision.clone(),
            format: 1,
            views: vec![View::new(Source::Plan(2), b, 18., 29., 100)],
            ..Default::default()
        });
        a.pages.push(Sheet {
            nr: "A-03".into(),
            name: "Gebäudeschnitt".into(),
            index: b.meta.revision.clone(),
            format: 1,
            views: vec![View::new(Source::Section(b.index()), b, 18., 29., 100)],
            ..Default::default()
        });
        a
    }
    pub(crate) fn affected_views(
        &self,
        b: &Book,
        level: usize,
        wall: u32,
        openings: &[&crate::kern::Item],
    ) -> Vec<crate::folgen::Drawing> {
        let mut found = Vec::new();
        for (page, p) in self.pages.iter().enumerate() {
            for (slot, v) in p.views.iter().enumerate() {
                let (direct, id) = match v.source {
                    Source::Plan(ix) if ix == level => (true, None),
                    Source::Detail(id, _) if id == wall || openings.iter().any(|o| o.id == id) => {
                        (true, Some(id))
                    }
                    Source::Section(_) | Source::Elevation(_) | Source::Fach(..) => (false, None),
                    _ => continue,
                };
                if v.token != v.source.token(b) {
                    continue;
                }
                let axis = matches!(v.source, Source::Section(_)).then_some(b.section);
                let layout = crate::folgen::checksum(&(
                    &p.nr,
                    &p.index,
                    p.format,
                    &p.name,
                    v,
                    axis,
                    id.and_then(|i| b.windows.get(&i)),
                ))
                .unwrap_or_default();
                found.push(crate::folgen::Drawing {
                    page,
                    slot,
                    layout,
                    direct,
                    id,
                    nr: p.nr.clone(),
                    index: p.index.clone(),
                    label: v.source.label(&b.meta, b),
                });
            }
        }
        found
    }
}
impl Plan {
    pub(crate) fn inspect_view(&mut self, v: &crate::folgen::Drawing) {
        if self.sheets.pending() {
            self.note(
                "Bitte zuerst die Änderungen am Planblatt abschließen.",
                true,
            );
            return;
        }
        self.open_sheets();
        if self
            .sheets
            .draft
            .pages
            .get(v.page)
            .and_then(|p| p.views.get(v.slot))
            .is_some()
        {
            self.sheets.page = v.page;
            self.sheets.active = v.slot;
        }
    }
}
impl Editor {
    pub fn pending(&self) -> bool {
        self.open && self.draft != self.vorlage
    }
}
impl Plan {
    pub fn open_sheets(&mut self) {
        if self.sheets.open {
            return;
        }
        let start = self.book.sheets.clone();
        let draft = if start.pages.is_empty() {
            Sheets::first(&self.book)
        } else {
            start.clone()
        };
        self.sheets = Editor {
            open: true,
            vorlage: draft.clone(),
            draft,
            start,
            ..Default::default()
        };
    }
    pub fn sample_sheets(&mut self) {
        self.sample_workshop();
        self.book.section = Some(crate::querschnitt::Axis {
            a: Pt::new(-1., 1.4),
            b: Pt::new(13., 1.4),
        });
        self.book.sheets = Sheets::demo(&self.book);
        *self.saved_book = self.book.clone();
        self.open_sheets();
    }
}
