//! DET-01 · Detailauftrag nach Änderung.
//!
//! Ändert sich eine Wand, ein Fenster, ein Wandaufbau oder die Geschossplatte,
//! vergleicht das Register die Merkmale jedes Anschlusses vor und nach der
//! Änderung. Nur Anschlüsse mit geänderten Merkmalen erhalten einen offenen
//! Auftrag. Das Register ändert nie selbst ein Detail. Es meldet, was zu
//! überarbeiten ist, und bindet jeden Vorschlag an den Stand, aus dem er
//! entstanden ist.
//!
//! Hand und Agent verwenden dieselbe Fachoperation [`Befehl`].
use crate::{
    app::{find, Plan},
    detail::{Basis, Book, Cut, Spec},
    kern::{Doc, Item, Kind},
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

mod anzeige;
mod hintergrund;
pub(crate) mod probe;
#[cfg(test)]
mod tests;

/// Innenwände unter dieser Dicke haben keinen eigenen Wandanschluss.
/// Dieselbe Grenze gilt für die automatische Detailausarbeitung.
const MASSIV: f64 = 0.165;
/// Erledigte Aufträge bleiben zur Nachvollziehbarkeit im Projekt.
const ABGESCHLOSSEN: usize = 64;

/// Anschluss eines Bauteils, wie ihn die Detailansicht zeigt.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Anschluss {
    Fensterbank,
    Laibung,
    Sturz,
    Sockel,
    Deckenrand,
}
impl Anschluss {
    pub(crate) fn cut(self) -> Cut {
        match self {
            Self::Fensterbank => Cut::Sill,
            Self::Laibung => Cut::Jamb,
            Self::Sturz => Cut::Head,
            Self::Sockel => Cut::Base,
            Self::Deckenrand => Cut::Slab,
        }
    }
    pub(crate) fn name(self) -> &'static str {
        self.cut().name()
    }
    /// Schlüssel der JSON-Form, den auch [`Anschluss::aus_text`] liest.
    pub(crate) fn schluessel(self) -> &'static str {
        match self {
            Self::Fensterbank => "fensterbank",
            Self::Laibung => "laibung",
            Self::Sturz => "sturz",
            Self::Sockel => "sockel",
            Self::Deckenrand => "deckenrand",
        }
    }
    fn aus_text(s: &str) -> Option<Self> {
        Some(match s.trim().to_lowercase().as_str() {
            "fensterbank" | "sohlbank" | "01" => Self::Fensterbank,
            "laibung" | "leibung" | "02" => Self::Laibung,
            "sturz" | "03" => Self::Sturz,
            "sockel" | "wandfuss" | "wandfuß" | "04" => Self::Sockel,
            "deckenrand" | "05" => Self::Deckenrand,
            _ => return None,
        })
    }
}

/// Wer eine Fachoperation ausgelöst hat.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Durch {
    #[default]
    Hand,
    Agent,
}
impl Durch {
    fn name(self) -> &'static str {
        match self {
            Self::Hand => "von Hand",
            Self::Agent => "durch den Agenten",
        }
    }
}

/// Ein lesbares Merkmal eines Anschlusses, gerundet auf die Zeichengenauigkeit.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Merkmal {
    pub name: String,
    pub wert: String,
}
type Merkmale = Vec<Merkmal>;

fn stand(m: &[Merkmal]) -> String {
    let text = m
        .iter()
        .map(|v| format!("{}={}", v.name, v.wert))
        .collect::<Vec<_>>()
        .join("\n");
    crate::aufnahme::depot::digest(text.as_bytes())[..16].to_string()
}

/// Stand eines Anschlusses für einen gegebenen Wandausschnitt und Aufbau,
/// zum Beispiel den Ausgangszustand eines Hintergrundauftrags.
pub(crate) fn stand_fuer(a: Anschluss, b: &Basis, s: &Spec, book: &Book) -> String {
    stand(&merkmale(a, b, s, book))
}

/// Ein an den Auftragsstand gebundener Vorschlag.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Vorschlag {
    pub stand: String,
    pub text: String,
    pub durch: Durch,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Auftrag {
    pub teil: u32,
    pub anschluss: Anschluss,
    pub ebene: usize,
    /// Merkmale vor der ersten Änderung. Leer bei neu gezeichneten Bauteilen.
    pub ausgang: Merkmale,
    pub ausgang_revision: u64,
    pub jetzt: Merkmale,
    pub revision: u64,
    /// Anzahl der Änderungen seit dem Ausgangsstand.
    pub aenderungen: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vorschlag: Option<Vorschlag>,
    /// Durch spätere Änderungen ungültig gewordene Vorschläge.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub veraltet: u32,
}
fn is_zero(v: &u32) -> bool {
    *v == 0
}
impl Auftrag {
    pub(crate) fn kennung(&self) -> String {
        format!(
            "{}-{:02} · {}",
            if self.anschluss.cut().opening() { "F" } else { "W" },
            self.teil,
            self.anschluss.name()
        )
    }
    pub(crate) fn stand(&self) -> String {
        stand(&self.jetzt)
    }
    pub(crate) fn neu(&self) -> bool {
        self.ausgang.is_empty()
    }
    /// Lesbare Gründe: jedes Merkmal, das sich gegenüber dem Ausgang geändert hat.
    pub(crate) fn gruende(&self) -> Vec<String> {
        if self.neu() {
            return vec!["Neu gezeichnet".into()];
        }
        let alt: BTreeMap<_, _> = self.ausgang.iter().map(|m| (&m.name, &m.wert)).collect();
        // DET-02: Auch ein entfallenes Merkmal, etwa ein zurückgesetzter Freiraum.
        let entfallen = self
            .ausgang
            .iter()
            .filter(|m| !self.jetzt.iter().any(|j| j.name == m.name))
            .map(|m| format!("{} {} → entfällt", m.name, m.wert));
        self.jetzt
            .iter()
            .filter(|m| alt.get(&m.name) != Some(&&m.wert))
            .map(|m| match alt.get(&m.name) {
                Some(a) => format!("{} {} → {}", m.name, a, m.wert),
                None => format!("{} {}", m.name, m.wert),
            })
            .chain(entfallen)
            .collect()
    }
    /// Ein Vorschlag gilt nur für genau den Stand, an den er gebunden ist.
    pub(crate) fn aktueller_vorschlag(&self) -> Option<&Vorschlag> {
        self.vorschlag.as_ref().filter(|v| v.stand == self.stand())
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Abschluss {
    pub teil: u32,
    pub anschluss: Anschluss,
    pub stand: String,
    pub revision: u64,
    pub durch: Durch,
    pub mit_vorschlag: bool,
}

/// Offene und zuletzt erledigte Detailaufträge eines Projekts.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Register {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub offen: Vec<Auftrag>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub erledigt: Vec<Abschluss>,
}

/// Fachoperation für Hand und Agent. JSON-Form zum Beispiel
/// `{"befehl":"erledigt","teil":7,"anschluss":"sturz"}`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "befehl", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Befehl {
    /// Anschluss geprüft. Der aktuelle Stand wird zum neuen Ausgang.
    Erledigt {
        teil: u32,
        anschluss: String,
        #[serde(default)]
        durch: Durch,
    },
    /// Alle offenen Anschlüsse eines Bauteils als geprüft markieren.
    BauteilErledigt {
        teil: u32,
        #[serde(default)]
        durch: Durch,
    },
    /// Vorschlag für genau einen Auftragsstand hinterlegen.
    Vorschlag {
        teil: u32,
        anschluss: String,
        stand: String,
        text: String,
        #[serde(default)]
        durch: Durch,
    },
}
impl Befehl {
    pub(crate) fn aus_json(text: &str) -> Result<Self, String> {
        serde_json::from_str(text).map_err(|e| format!("Detailauftrag nicht lesbar: {e}"))
    }
}

/// Alle Anschlüsse eines Bauteils mit ihren Merkmalen.
fn anschluesse(book: &Book, doc: &Doc, ebene: usize, item: &Item) -> Vec<(Anschluss, Merkmale)> {
    let Some(b) = Basis::read(doc, item.id) else {
        return vec![];
    };
    let s = book.spec(&b);
    match item.kind {
        Kind::Window => [Anschluss::Fensterbank, Anschluss::Laibung, Anschluss::Sturz]
            .into_iter()
            .map(|a| (a, merkmale(a, &b, &s, book)))
            .collect(),
        Kind::Wall if item.thick >= MASSIV => {
            let a = if ebene > 0 { Anschluss::Deckenrand } else { Anschluss::Sockel };
            vec![(a, merkmale(a, &b, &s, book))]
        }
        _ => vec![],
    }
}

fn mm(v: f32) -> String {
    format!("{:.0} mm", v)
}
fn m(v: f32) -> String {
    format!("{:.3} m", v / 1000.).replace('.', ",")
}

/// Einbaulage des Fensters quer zur Wand: Versatz der Fenstermitte zur
/// Wandachse in mm. Ein Versatz ändert den Schnitt aller Fensteranschlüsse,
/// ein Verschieben entlang der Wand nicht.
fn einbaulage(b: &Basis) -> Option<f32> {
    let f = b.members.iter().find(|i| i.id == b.id && i.id != b.wall)?;
    let w = b.members.iter().find(|i| i.id == b.wall)?;
    let (ax, ay) = (w.b.x - w.a.x, w.b.y - w.a.y);
    let l = ax.hypot(ay);
    if l < 1e-9 {
        return None;
    }
    let (ux, uy) = (ax / l, ay / l);
    let (mx, my) = ((f.a.x + f.b.x) / 2. - w.a.x, (f.a.y + f.b.y) / 2. - w.a.y);
    let versatz = my * ux - mx * uy;
    // Auf ganze mm gerundet, damit Rechenrauschen und −0 keinen Auftrag auslösen.
    Some((versatz * 1000.).round() as f32 + 0.)
}

/// Nur was den Schnitt des jeweiligen Anschlusses bestimmt. Die Lage eines
/// Fensters entlang der Wand gehört nicht dazu, ein Versatz quer zur Wand
/// und ein Wechsel der Wand schon.
fn merkmale(a: Anschluss, b: &Basis, s: &Spec, book: &Book) -> Merkmale {
    let mut out = Vec::new();
    let mut add = |name: &str, wert: String| {
        out.push(Merkmal { name: name.into(), wert })
    };
    let aufbau = |add: &mut dyn FnMut(&str, String)| {
        add("Wanddicke", mm(b.thickness));
        add("Tragschicht", format!("{} {}", s.core_name(), mm(s.core)));
        add("Dämmung", format!("{} {}", s.insulation_name(), mm(s.insulation)));
        add("Innenputz", mm(s.inside));
        add("Außenputz", mm(s.outside));
    };
    let fenster = |add: &mut dyn FnMut(&str, String)| {
        add("Rahmentiefe", mm(s.frame));
        add("Einbautiefe", mm(s.recess));
        add("Montagefuge", mm(s.gap));
        add("Überdämmung", mm(s.overlap));
        add("Wand", format!("W-{:02}", b.wall));
        if let Some(versatz) = einbaulage(b) {
            add("Versatz zur Wandachse", mm(versatz));
        }
    };
    match a {
        Anschluss::Fensterbank => {
            aufbau(&mut add);
            fenster(&mut add);
            add("Fensterbreite", m(b.width));
            add("Brüstungshöhe", m(b.sill));
            add("Fensterbankauskragung", mm(s.projection));
            add("Fensterbankneigung", format!("{:.1} °", s.slope).replace('.', ","));
        }
        Anschluss::Laibung => {
            aufbau(&mut add);
            fenster(&mut add);
            add("Fensterhöhe", m(b.height));
        }
        Anschluss::Sturz => {
            aufbau(&mut add);
            fenster(&mut add);
            add("Fensterbreite", m(b.width));
            add("Sturzhöhe", m(b.sill + b.height));
            add("Wandhöhe", m(b.wall_height));
            if let Some([h, t]) = s.lintel_mm {
                add("Sturz", format!("{h} × {t} mm"));
            }
        }
        Anschluss::Sockel | Anschluss::Deckenrand => {
            aufbau(&mut add);
            add("Wandhöhe", m(b.wall_height));
            add("Rohdecke", mm(s.slab));
            add("Estrich", mm(s.screed));
            add("Trittschall", mm(s.impact));
            add("Belag", mm(s.finish));
            if a == Anschluss::Sockel {
                add("Perimeterdämmung", mm(s.perimeter));
                add("Bodenplatte", mm(s.ground));
                if let Some(f) = book.feet.get(&b.wall) {
                    add("Wandfuß", format!("{f:?}"));
                }
            }
        }
    }
    // DET-02: Fenstertyp, Freiräume, Wandform und Fenstersturz.
    if a.cut().opening() {
        for (name, wert) in crate::anschlusskante::merkmale(a, b, s, book) {
            add(name, wert);
        }
    }
    out
}

/// Alle Wände und Fenster je Geschoss, nur aus den Geschossen mit Änderungen.
fn ebenen<'a>(d: &'a Doc, b: &'a Book) -> Vec<&'a Doc> {
    match &b.house {
        Some(h) => (0..h.levels.len()).map(|ix| h.doc(d, ix)).collect(),
        None => vec![d],
    }
}

/// Bauteile, deren Anschlüsse sich geändert haben könnten. Teile aus
/// unveränderten Geschossen werden nicht gelesen.
fn kandidaten(ad: &Doc, ab: &Book, nd: &Doc, nb: &Book) -> BTreeSet<u32> {
    let mut out = BTreeSet::new();
    let (alt, neu) = (ebenen(ad, ab), ebenen(nd, nb));
    fn platten(b: &Book, ix: usize) -> Option<&crate::gebaeude::Plate> {
        b.house.as_ref().and_then(|h| h.levels.get(ix)).map(|f| &f.plate)
    }
    let specs_gleich = ab.walls == nb.walls
        && ab.windows == nb.windows
        && ab.feet == nb.feet
        && ab.oeffnungen == nb.oeffnungen // DET-02
        && ab.freiraeume == nb.freiraeume
        && ab.volumes.forms == nb.volumes.forms;
    for ix in 0..alt.len().max(neu.len()) {
        let (a, n) = (alt.get(ix).copied(), neu.get(ix).copied());
        let platte = platten(ab, ix) != platten(nb, ix);
        if a == n && !platte && specs_gleich {
            continue;
        }
        let index = |d: Option<&Doc>| -> BTreeMap<u32, Item> {
            d.into_iter()
                .flat_map(|d| d.items.iter())
                .filter(|i| matches!(i.kind, Kind::Wall | Kind::Window))
                .map(|i| (i.id, i.clone()))
                .collect()
        };
        let (ai, ni) = (index(a), index(n));
        let mut waende = BTreeSet::new();
        for id in ai.keys().chain(ni.keys()) {
            let (x, y) = (ai.get(id), ni.get(id));
            let geaendert = platte
                || x != y
                || ab.walls.get(id) != nb.walls.get(id)
                || ab.windows.get(id) != nb.windows.get(id)
                || ab.feet.get(id) != nb.feet.get(id)
                || ab.oeffnungen.zu(*id) != nb.oeffnungen.zu(*id) // DET-02
                || ab.freiraeume.zu(*id) != nb.freiraeume.zu(*id)
                || ab.volumes.forms.0.get(id) != nb.volumes.forms.0.get(id);
            if geaendert {
                out.insert(*id);
                if y.or(x).is_some_and(|i| i.kind == Kind::Wall) {
                    waende.insert(*id);
                }
            }
        }
        // Ein geänderter Wandaufbau verändert die Fensteranschlüsse in dieser Wand.
        for i in ai.values().chain(ni.values()) {
            if i.kind == Kind::Window && waende.contains(&i.host) {
                out.insert(i.id);
            }
        }
    }
    out
}

fn lesen(d: &Doc, b: &Book, id: u32) -> (usize, Vec<(Anschluss, Merkmale)>) {
    let ebene = b.level(id);
    let plan = b.plan(d, id);
    match find(plan, id) {
        Some(i) => (ebene, anschluesse(b, plan, ebene, i)),
        None => (ebene, vec![]),
    }
}

impl Register {
    pub(crate) fn is_empty(&self) -> bool {
        self.offen.is_empty() && self.erledigt.is_empty()
    }
    pub(crate) fn finde(&self, teil: u32, a: Anschluss) -> Option<&Auftrag> {
        self.offen.iter().find(|o| o.teil == teil && o.anschluss == a)
    }
    pub(crate) fn fuer(&self, teil: u32) -> impl Iterator<Item = &Auftrag> + '_ {
        self.offen.iter().filter(move |o| o.teil == teil)
    }

    /// Was der Agent über die vorgemerkten Anschlüsse eines Bauteils erfährt:
    /// Anschluss, Stand und die geänderten Merkmale. `None` ohne offenen Auftrag.
    pub(crate) fn fuer_agent(&self, teil: u32) -> Option<String> {
        let zeilen: Vec<_> = self
            .fuer(teil)
            .map(|o| {
                let gruende = o.gruende();
                let mut g = gruende.iter().take(4).cloned().collect::<Vec<_>>().join(", ");
                if gruende.len() > 4 {
                    g.push_str(", …");
                }
                format!("{} (Stand {}): {}", o.anschluss.name(), &o.stand()[..8], g)
            })
            .collect();
        (!zeilen.is_empty()).then(|| {
            format!(
                "Nach der letzten Modelländerung vorgemerkte Anschlüsse. Den Vorschlag auf diese Anschlüsse ausrichten. {}.",
                zeilen.join("; ")
            )
        })
    }

    /// Gleicht das Register nach einer Modelländerung ab.
    /// `revision` ist der Journalstand nach der Änderung.
    pub(crate) fn nachfuehren(&mut self, ad: &Doc, ab: &Book, nd: &Doc, nb: &Book, revision: u64) {
        let ausgang = revision.saturating_sub(1);
        // Ein in der Detailansicht übernommenes Detail erledigt die Aufträge
        // dieses Bauteils für den übernommenen Stand.
        let neu_notiert = nb.history.len() > ab.history.len()
            && nb.history.get(..ab.history.len()).is_some_and(|h| h == ab.history.as_slice());
        for id in kandidaten(ad, ab, nd, nb) {
            let (_, vorher) = lesen(ad, ab, id);
            let (ebene, nachher) = lesen(nd, nb, id);
            let vorher: BTreeMap<_, _> = vorher.into_iter().collect();
            let nachher: BTreeMap<_, _> = nachher.into_iter().collect();
            // Entfallene Anschlüsse brauchen kein Detail mehr.
            self.offen.retain(|o| o.teil != id || nachher.contains_key(&o.anschluss));
            for (a, jetzt) in nachher {
                let alt = vorher.get(&a);
                if alt == Some(&jetzt) {
                    continue;
                }
                if let Some(o) = self.offen.iter_mut().find(|o| o.teil == id && o.anschluss == a) {
                    if o.vorschlag.as_ref().is_some_and(|v| v.stand != stand(&jetzt)) {
                        o.vorschlag = None;
                        o.veraltet += 1;
                    }
                    o.jetzt = jetzt;
                    o.revision = revision;
                    o.ebene = ebene;
                    o.aenderungen += 1;
                } else {
                    self.offen.push(Auftrag {
                        teil: id,
                        anschluss: a,
                        ebene,
                        ausgang: alt.cloned().unwrap_or_default(),
                        ausgang_revision: ausgang,
                        jetzt,
                        revision,
                        aenderungen: 1,
                        vorschlag: None,
                        veraltet: 0,
                    });
                }
            }
        }
        // Rücknahme: zurück auf dem Ausgangsstand gibt es nichts zu überarbeiten.
        self.offen.retain(|o| o.ausgang != o.jetzt);
        if neu_notiert {
            for n in &nb.history[ab.history.len()..] {
                let durch = if n.ai && !n.edited { Durch::Agent } else { Durch::Hand };
                let teile: Vec<_> = self.fuer(n.id).map(|o| o.anschluss).collect();
                for a in teile {
                    self.abschliessen(n.id, a, revision, durch);
                }
            }
        }
        self.offen.sort_by_key(|o| (o.ebene, o.teil, o.anschluss));
    }

    fn abschliessen(&mut self, teil: u32, a: Anschluss, revision: u64, durch: Durch) -> bool {
        let Some(ix) = self.offen.iter().position(|o| o.teil == teil && o.anschluss == a) else {
            return false;
        };
        let o = self.offen.remove(ix);
        self.erledigt.push(Abschluss {
            teil,
            anschluss: a,
            stand: o.stand(),
            revision,
            durch,
            mit_vorschlag: o.aktueller_vorschlag().is_some(),
        });
        if self.erledigt.len() > ABGESCHLOSSEN {
            self.erledigt.remove(0);
        }
        true
    }

    /// Führt die Fachoperation aus. Ändert nur das Register, nie ein Detail.
    pub(crate) fn ausfuehren(&mut self, befehl: &Befehl, revision: u64) -> Result<String, String> {
        let anschluss = |s: &str| {
            Anschluss::aus_text(s).ok_or_else(|| format!("Unbekannter Anschluss „{s}“."))
        };
        match befehl {
            Befehl::Erledigt { teil, anschluss: a, durch } => {
                let a = anschluss(a)?;
                if self.abschliessen(*teil, a, revision, *durch) {
                    Ok(format!("{} {} geprüft.", a.name(), durch.name()))
                } else {
                    Err("Für diesen Anschluss gibt es keinen offenen Detailauftrag.".into())
                }
            }
            Befehl::BauteilErledigt { teil, durch } => {
                let liste: Vec<_> = self.fuer(*teil).map(|o| o.anschluss).collect();
                if liste.is_empty() {
                    return Err("Für dieses Bauteil gibt es keinen offenen Detailauftrag.".into());
                }
                for a in &liste {
                    self.abschliessen(*teil, *a, revision, *durch);
                }
                Ok(format!("{} Anschlüsse {} geprüft.", liste.len(), durch.name()))
            }
            Befehl::Vorschlag { teil, anschluss: a, stand, text, durch } => {
                let a = anschluss(a)?;
                let text = text.trim();
                if text.is_empty() || text.chars().count() > 1700 {
                    return Err("Der Vorschlag braucht einen kurzen Text.".into());
                }
                let o = self
                    .offen
                    .iter_mut()
                    .find(|o| o.teil == *teil && o.anschluss == a)
                    .ok_or("Für diesen Anschluss gibt es keinen offenen Detailauftrag.")?;
                if *stand != o.stand() {
                    return Err("Der Vorschlag gehört zu einem älteren Modellstand. Keine Änderung.".into());
                }
                o.vorschlag = Some(Vorschlag { stand: stand.clone(), text: text.into(), durch: *durch });
                Ok(format!("Vorschlag für {} hinterlegt.", o.kennung()))
            }
        }
    }

    pub(crate) fn pruefe(&self) -> Result<(), String> {
        let mut seen = BTreeSet::new();
        for o in &self.offen {
            if !seen.insert((o.teil, o.anschluss)) {
                return Err(format!("Detailauftrag {} doppelt.", o.kennung()));
            }
            if o.jetzt.is_empty() || o.jetzt.len() > 64 || o.ausgang.len() > 64 {
                return Err(format!("Detailauftrag {} unvollständig.", o.kennung()));
            }
        }
        if self.erledigt.len() > ABGESCHLOSSEN {
            return Err("Zu viele erledigte Detailaufträge gespeichert.".into());
        }
        Ok(())
    }
}

impl Plan {
    /// Gemeinsamer Weg für Hand und Agent. Die Änderung am Register geht
    /// über das Journal und lässt sich zurücknehmen.
    pub(crate) fn detailauftrag(&mut self, befehl: &Befehl) -> Result<String, String> {
        let mut book = self.book.clone();
        let text = book
            .detailauftraege
            .ausfuehren(befehl, self.revision.next())?;
        self.commit_identified(self.doc.clone(), book, false)?;
        self.auftraege_abgleichen();
        Ok(text)
    }
}
