//! KOD-04 · Vergleich zweier Stände oder Fachmodelle.
//!
//! Jede Quelle wird zuerst zum vollständigen IFC-Modell, auch das offene
//! Projekt. Verglichen wird damit immer der ganze Stand mit allen Geschossen
//! und Fachbereichen. Was in Plan oder 3D gerade eingeblendet ist, kommt in
//! dieser Rechnung nicht vor. Geometrie, Typ und Eigenschaften stehen in jedem
//! Befund getrennt. Am Projekt ändert der Vergleich nichts.
use super::{
    modell::{self, Element, Model, Value},
    vergleich::{self, dims},
    Alignment, References, V,
};
use crate::{
    detail::Book,
    fachmodelle::{self, Fachmodell},
    kern::Doc,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};

mod fachauftrag;
mod fenster;
mod worte;
#[cfg(test)]
mod tests;

pub(crate) use fachauftrag::FACHAUFTRAG;
pub(crate) use fenster::Editor;
use worte::{bauteil, dezimal, fach, ist_mass, millimeter, oder_leer, wert, wertname, TYPWERTE};

type R<T> = Result<T, String>;

const ABGEBROCHEN: &str = "Abgebrochen.";
/// Übliche Toleranz in mm, wenn nichts anderes gewählt ist.
const TOLERANZ_MM: f64 = 1.;

/// Woher ein Stand kommt.
#[derive(Clone, Debug)]
pub(crate) enum Quelle {
    /// Projekt im Speicher, etwa der gerade bearbeitete Stand.
    Projekt { titel: String, inhalt: Box<(Doc, Book)> },
    /// Projektdatei (.kplan) oder IFC-Datei auf diesem Rechner.
    Datei { titel: String, pfad: PathBuf },
}
impl Quelle {
    pub fn titel(&self) -> &str {
        match self {
            Self::Projekt { titel, .. } | Self::Datei { titel, .. } => titel,
        }
    }
}

/// Art eines Befunds. Verschiebung, Löschung und Ersatz sind verschieden.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum Art {
    /// Beide Stände führen einen gleichnamigen, aber nicht denselben Gegenstand.
    Ersetzt,
    Entfallen,
    Neu,
    /// Derselbe Gegenstand mit anderer Lage, Form, anderem Typ oder Wert.
    Geaendert,
    /// Projektdaten außerhalb der einzelnen Bauteile.
    Projektdaten,
}
impl Art {
    pub const ALLE: [Self; 5] = [Self::Ersetzt, Self::Entfallen, Self::Neu, Self::Geaendert, Self::Projektdaten];
    pub const fn titel(self) -> &'static str {
        match self {
            Self::Ersetzt => "Ersetzt",
            Self::Entfallen => "Entfallen",
            Self::Neu => "Neu",
            Self::Geaendert => "Geändert",
            Self::Projektdaten => "Projektdaten",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Befund {
    pub art: Art,
    /// GlobalId im ersten und im zweiten Stand.
    pub guid: [Option<String>; 2],
    pub name: String,
    pub bauteil: String,
    pub geschoss: String,
    pub fach: Fachmodell,
    /// Verschiebung in m: Osten, Norden, Höhe.
    pub versatz: Option<V>,
    pub gedreht: bool,
    /// Die Form selbst ist anders, nicht nur ihre Lage.
    pub form: bool,
    pub geometrie: Vec<String>,
    pub typ: Vec<String>,
    pub eigenschaften: Vec<String>,
    pub hinweise: Vec<String>,
}
impl Befund {
    fn leer(&self) -> bool {
        self.geometrie.is_empty() && self.typ.is_empty() && self.eigenschaften.is_empty()
    }
    /// Kurzer Befund für Liste und Auskunft.
    pub fn kurz(&self) -> String {
        if self.art != Art::Geaendert {
            return self.art.titel().into();
        }
        let teile = [
            (self.versatz.is_some(), "Verschoben"),
            (self.gedreht, "Gedreht"),
            (self.form, "Form"),
            (!self.typ.is_empty(), "Typ"),
            (!self.eigenschaften.is_empty(), "Eigenschaften"),
        ];
        teile.iter().filter(|t| t.0).map(|t| t.1).collect::<Vec<_>>().join(" · ")
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Ergebnis {
    pub titel: [String; 2],
    pub befunde: Vec<Befund>,
    /// Bauteile, die in beiden Ständen dieselbe GlobalId tragen.
    pub gemeinsam: usize,
    pub gleich: usize,
    pub toleranz_mm: f64,
    pub hinweise: Vec<String>,
}
impl Ergebnis {
    pub fn zahl(&self, art: Art) -> usize {
        self.befunde.iter().filter(|b| b.art == art).count()
    }
    pub fn text(&self) -> String {
        if self.befunde.is_empty() {
            return format!("Kein Unterschied. {} Bauteile verglichen.", self.gemeinsam);
        }
        let teile = Art::ALLE.iter().filter(|a| self.zahl(**a) > 0);
        let teile: Vec<String> = teile.map(|a| format!("{}: {}", a.titel(), self.zahl(*a))).collect();
        format!("{} · unverändert: {}", teile.join(" · "), self.gleich)
    }
}

/// Ein gelesener Stand, bereit für den Vergleich.
struct Stand {
    titel: String,
    modell: Model,
    projekt: Option<Box<(Doc, Book)>>,
    lage: Alignment,
}

fn lokal(pfad: &Path) -> R<()> {
    let text = pfad.to_string_lossy();
    if !pfad.is_absolute() || text.starts_with("\\\\") || text.starts_with("//") {
        return Err("Eine Datei auf diesem Rechner wählen.".into());
    }
    Ok(())
}
fn ist_projekt(pfad: &Path) -> bool {
    pfad.extension().is_some_and(|e| e.eq_ignore_ascii_case("kplan"))
}
fn weiter(stop: &AtomicBool) -> R<()> {
    if stop.load(Ordering::Relaxed) {
        return Err(ABGEBROCHEN.into());
    }
    Ok(())
}

/// Modell ohne Bauteile. Ein leeres Projekt ist ein gültiger Stand.
fn ohne_bauteile() -> Model {
    Model {
        fingerprint: String::new(),
        unit: "m".into(),
        schema: String::new(),
        records: BTreeMap::new(),
        warnings: Vec::new(),
        raster: Vec::new(),
        fakten: Err("Der Stand enthält keine Bauteile.".into()),
        fach: Err("Der Stand enthält keine Bauteile.".into()),
    }
}
/// `uid` ist für beide Stände dieselbe. Ein Bauteil mit unveränderter
/// Kennung trägt damit in beiden dieselbe GlobalId.
fn aus_projekt(doc: &Doc, book: &Book, uid: &str, stop: &AtomicBool) -> R<Model> {
    let mut meta = book.meta.clone();
    meta.uid = uid.into();
    match crate::ifc::write(doc, book, &meta) {
        Ok(text) => modell::read(text.into_bytes(), stop),
        Err(e) if e.contains("fehlt ein Bauteil") => Ok(ohne_bauteile()),
        Err(e) => Err(e),
    }
}

/// Liest beide Quellen und vergleicht sie. Läuft im Hintergrund.
pub(crate) fn vergleichen(
    quellen: &[Quelle; 2],
    bezug: &References,
    toleranz_mm: f64,
    stop: &AtomicBool,
) -> R<Ergebnis> {
    let mut projekte: [Option<Box<(Doc, Book)>>; 2] = [None, None];
    for (p, q) in projekte.iter_mut().zip(quellen) {
        weiter(stop)?;
        *p = match q {
            Quelle::Projekt { inhalt, .. } => Some(inhalt.clone()),
            Quelle::Datei { pfad, .. } if ist_projekt(pfad) => {
                lokal(pfad)?;
                let (d, b, _) = crate::modellkern::load(pfad)?;
                Some(Box::new((d, b)))
            }
            Quelle::Datei { .. } => None,
        };
    }
    let mut hinweise = Vec::new();
    let uid = projekte.iter().flatten().next().map(|p| p.1.meta.uid.clone()).unwrap_or_default();
    if let [Some(a), Some(b)] = &projekte {
        if a.1.meta.uid != b.1.meta.uid {
            hinweise.push("Die Stände stammen aus verschiedenen Projekten. Zugeordnet wird über Kennung und Namen.".to_owned());
        }
    }
    let mut staende = Vec::new();
    for (projekt, q) in projekte.into_iter().zip(quellen) {
        weiter(stop)?;
        let (modell, lage) = match (&projekt, q) {
            (Some(p), _) => (aus_projekt(&p.0, &p.1, &uid, stop)?, Alignment::default()),
            (None, Quelle::Datei { pfad, .. }) => {
                let pfad = pfad.to_string_lossy().into_owned();
                let m = super::load_path(&pfad, stop)?;
                let bekannt = || bezug.sources.iter().flatten();
                let quelle = bekannt()
                    .find(|s| s.fingerprint == m.fingerprint)
                    .or_else(|| bekannt().find(|s| s.path == pfad));
                if quelle.is_none() {
                    hinweise.push(format!("{} · Unter „IFC überlagern“ ist für diese Datei keine Lage hinterlegt. Sie wird mit ihrem eigenen Nullpunkt verglichen.", q.titel()));
                }
                let lage = quelle.map_or_else(Alignment::default, |s| s.alignment.clone());
                (m, lage)
            }
            (None, Quelle::Projekt { .. }) => return Err("Das Projekt fehlt.".into()),
        };
        hinweise.extend(modell.warnings.iter().map(|w| format!("{} · {w}", q.titel())));
        staende.push(Stand { titel: q.titel().into(), modell, projekt, lage });
    }
    weiter(stop)?;
    let [a, b]: [Stand; 2] = staende.try_into().map_err(|_| "Zwei Stände wählen.")?;
    let mut e = befunde(&a, &b, toleranz_mm);
    hinweise.append(&mut e.hinweise);
    e.hinweise = hinweise;
    Ok(e)
}

/// Öffnung mit eingesetztem Fenster oder eingesetzter Tür. Den Befund trägt
/// das eingesetzte Bauteil, nicht zusätzlich die Aussparung.
fn gefuellt(e: &Element) -> bool {
    e.class == "IFCOPENINGELEMENT" && !e.related.is_empty()
}
fn gleichnamige(m: &Model, e: &Element) -> usize {
    m.records.values().filter(|o| o.class == e.class && o.name == e.name).count()
}
fn geschoss(m: &Model, e: &Element) -> String {
    let namen = e.storeys.iter().filter_map(|g| m.records.get(g)).map(|s| s.name.as_str());
    namen.collect::<Vec<_>>().join(", ")
}

fn befunde(a: &Stand, b: &Stand, toleranz_mm: f64) -> Ergebnis {
    let tol = toleranz_mm / 1000. + 1e-8;
    let mut e = Ergebnis {
        titel: [a.titel.clone(), b.titel.clone()],
        toleranz_mm,
        ..Default::default()
    };
    let (alt, neu) = (&a.modell.records, &b.modell.records);
    let mut weg: Vec<&String> = Vec::new();
    let mut dazu: Vec<&String> = Vec::new();
    // Aussparungen, an denen sich etwas geändert hat. Sie erklären die andere
    // Form der Wand, in der sie sitzen.
    let mut aussparungen: BTreeSet<&str> = BTreeSet::new();
    let mut formen: Vec<(usize, &Element, &Element)> = Vec::new();
    let mut ohne_form = 0;
    for guid in alt.keys().chain(neu.keys()).collect::<BTreeSet<_>>() {
        let (x, y) = (alt.get(guid), neu.get(guid));
        if let (Some(x), Some(y)) = (x, y) {
            let f = paar(a, b, [guid, guid], [x, y], tol, Art::Geaendert);
            if x.class == "IFCOPENINGELEMENT" && !f.leer() {
                aussparungen.insert(guid.as_str());
            }
            if gefuellt(x) && gefuellt(y) {
                continue;
            }
            e.gemeinsam += 1;
            ohne_form += usize::from(!f.hinweise.is_empty());
            if f.leer() {
                e.gleich += 1;
                continue;
            }
            if f.form {
                formen.push((e.befunde.len(), x, y));
            }
            e.befunde.push(f);
        } else if let Some(o) = x.or(y) {
            if o.class == "IFCOPENINGELEMENT" {
                aussparungen.insert(guid.as_str());
            }
            if gefuellt(o) {
                continue;
            }
            if x.is_some() {
                weg.push(guid);
            } else {
                dazu.push(guid);
            }
        }
    }
    for (i, x, y) in formen {
        if x.related.iter().chain(&y.related).any(|g| aussparungen.contains(g.as_str())) {
            e.befunde[i].hinweise.push("An diesem Bauteil haben sich Öffnungen geändert.".into());
        }
    }
    // Ein Ersatz trägt denselben Namen, aber eine neue Kennung. Eindeutig ist
    // das nur, wenn der Name in beiden Ständen genau einmal vorkommt.
    for guid in weg {
        let x = &alt[guid];
        let passt = |g: &&String| !x.name.is_empty() && neu[*g].class == x.class && neu[*g].name == x.name;
        let partner = dazu.iter().position(passt);
        let eindeutig = partner.is_some() && gleichnamige(&a.modell, x) == 1 && gleichnamige(&b.modell, x) == 1;
        if let Some(i) = partner.filter(|_| eindeutig) {
            let g = dazu.remove(i);
            let mut f = paar(a, b, [guid, g], [x, &neu[g]], tol, Art::Ersetzt);
            f.hinweise.push(if f.leer() {
                "Geometrie, Typ und Eigenschaften sind gleich. Es ist trotzdem ein anderes Bauteil: Bezüge auf das alte gelten nicht mehr.".into()
            } else {
                "Gleicher Name, aber ein anderes Bauteil. Bezüge auf das alte gelten nicht mehr.".into()
            });
            e.befunde.push(f);
            continue;
        }
        let mut f = einzeln(a, x, [Some(guid.clone()), None], Art::Entfallen);
        if partner.is_some() {
            f.hinweise.push("Den Namen tragen mehrere Bauteile. Ob eines davon der Ersatz ist, bleibt offen.".into());
        }
        e.befunde.push(f);
    }
    for guid in dazu {
        e.befunde.push(einzeln(b, &neu[guid], [None, Some(guid.clone())], Art::Neu));
    }
    if let (Some(p), Some(q)) = (&a.projekt, &b.projekt) {
        e.befunde.extend(projektdaten(&p.1, &q.1));
    }
    if ohne_form > 0 {
        e.hinweise.push(format!("Bei {ohne_form} Bauteilen fehlt mindestens ein Körper. Ihre Form ist nicht verglichen."));
    }
    e.befunde.sort_by(|x, y| {
        let rang = |f: &Befund| (f.art, f.versatz.is_none());
        rang(x)
            .cmp(&rang(y))
            .then_with(|| x.geschoss.cmp(&y.geschoss))
            .then_with(|| x.name.cmp(&y.name))
    });
    e
}

fn einzeln(s: &Stand, x: &Element, guid: [Option<String>; 2], art: Art) -> Befund {
    Befund {
        art,
        guid,
        name: if x.name.is_empty() { bauteil(&x.class) } else { x.name.clone() },
        bauteil: bauteil(&x.class),
        geschoss: geschoss(&s.modell, x),
        fach: fach(&x.class),
        versatz: None,
        gedreht: false,
        form: false,
        geometrie: Vec::new(),
        typ: Vec::new(),
        eigenschaften: Vec::new(),
        hinweise: Vec::new(),
    }
}

/// Unterschiede zweier Bauteile, getrennt nach Geometrie, Typ und Eigenschaft.
fn paar(a: &Stand, b: &Stand, guid: [&String; 2], [x, y]: [&Element; 2], tol: f64, art: Art) -> Befund {
    let mut f = einzeln(b, y, guid.map(|g| Some(g.clone())), art);
    let mut row = vergleich::Row {
        guid: String::new(),
        name: String::new(),
        flags: 0,
        delta: [0.; 3],
        info: vec![],
    };
    vergleich::paar(&mut row, x, y, [&a.lage, &b.lage], tol, &[]);
    let gemeldet = |flag: u8| row.flags & flag != 0;
    if gemeldet(vergleich::LOCATION) {
        f.gedreht = row.info.iter().any(|t| t.ends_with("gedreht"));
        if super::norm(row.delta) > tol {
            f.versatz = Some(row.delta);
            let [o, n, h] = row.delta.map(|v| millimeter(v, true));
            f.geometrie.push(format!("Lage: Osten {o} · Norden {n} · Höhe {h}"));
        }
        if f.gedreht {
            f.geometrie.push("Lage: gedreht".into());
        }
    }
    let gleich_gross = super::sub(x.span, y.span).iter().all(|v| v.abs() <= tol);
    // Verschieben sich im gleichen Umriss nur die Schichten, ist das ein
    // anderer Aufbau und keine andere Form.
    let schichten = ["Core", "Insulation", "InteriorFinish", "ExteriorFinish"].iter().any(|k| {
        let k = format!("KIONOV.{k}");
        x.attrs.get(&k) != y.attrs.get(&k)
    });
    let nur_aufbau = schichten && gleich_gross && (x.volume - y.volume).abs() < 1e-6;
    f.form = gemeldet(vergleich::FORM) && !nur_aufbau;
    if f.form {
        f.geometrie.push(if gleich_gross {
            "Form: gleiche Außenmaße, andere Kontur oder andere Öffnungen".into()
        } else {
            format!("Form: {} → {}", dims(x.span), dims(y.span))
        });
        if (x.volume - y.volume).abs() > 1e-6 {
            f.geometrie.push(format!("Körper: {} → {} m³", dezimal(x.volume, 3), dezimal(y.volume, 3)));
        }
    }
    if gemeldet(vergleich::PARTIAL) && (x.tri.is_empty() != y.tri.is_empty() || x.pose.is_some()) {
        f.hinweise.push("Mindestens ein Körper fehlt. Die Form ist nicht verglichen.".into());
    }
    if x.class != y.class {
        f.typ.push(format!("Bauteilart: {} → {}", bauteil(&x.class), bauteil(&y.class)));
    }
    let ausfuehrung = |e: &Element| e.ty.split(" · ").next().unwrap_or_default().to_owned();
    let (von, zu) = (ausfuehrung(x), ausfuehrung(y));
    if von != zu {
        f.typ.push(format!("Ausführung: {} → {}", oder_leer(&von), oder_leer(&zu)));
    }
    if x.typname != y.typname {
        f.typ.push(format!("Typ: {} → {}", oder_leer(&x.typname), oder_leer(&y.typname)));
    } else if gemeldet(vergleich::TYPE) && x.class == y.class && von == zu {
        f.typ.push(format!("Typ: {} ist durch einen gleichnamigen Typ ersetzt", oder_leer(&y.typname)));
    }
    if x.name != y.name {
        f.eigenschaften.push(format!("Name: {} → {}", oder_leer(&x.name), oder_leer(&y.name)));
    }
    let (von, zu) = (geschoss(&a.modell, x), geschoss(&b.modell, y));
    if von != zu {
        f.eigenschaften.push(format!("Geschoss: {} → {}", oder_leer(&von), oder_leer(&zu)));
    }
    let geometrie_anders = f.form || gemeldet(vergleich::LOCATION);
    for k in x.attrs.keys().chain(y.attrs.keys()).collect::<BTreeSet<_>>() {
        let (v, w): (Option<&Value>, Option<&Value>) = (x.attrs.get(k), y.attrs.get(k));
        if v.zip(w).is_some_and(|(v, w)| v.same(w, tol)) {
            continue;
        }
        let zeile = format!("{}: {} → {}", wertname(k), wert(k, v), wert(k, w));
        if TYPWERTE.contains(&k.as_str()) {
            f.typ.push(zeile);
        } else if geometrie_anders && ist_mass(k) {
            f.geometrie.push(zeile);
        } else {
            f.eigenschaften.push(zeile);
        }
    }
    f
}

/// Geänderte Projektdaten außerhalb der Bauteile, je Feld ein Befund mit dem
/// Fachmodell aus KOD-02.
fn projektdaten(a: &Book, b: &Book) -> Vec<Befund> {
    // Der Verlauf der Detailbearbeitung ist ein Protokoll, kein Planinhalt.
    let protokoll = |f: &str| fachmodelle::begleitend(f) || f == "history";
    let mut felder = crate::journal::geaenderte_felder(a, b);
    felder.retain(|f| !protokoll(f));
    let zeile = |f: &str| Befund {
        art: Art::Projektdaten,
        guid: [None, None],
        name: crate::modellkern::fachstand::feldtitel(f),
        bauteil: Art::Projektdaten.titel().into(),
        geschoss: String::new(),
        fach: fachmodelle::fuer_feld(f),
        versatz: None,
        gedreht: false,
        form: false,
        geometrie: Vec::new(),
        typ: Vec::new(),
        eigenschaften: Vec::new(),
        hinweise: vec!["Diese Angaben unterscheiden sich. Soweit sie Bauteile betreffen, stehen diese einzeln in der Liste.".into()],
    };
    felder.into_iter().map(zeile).collect()
}
