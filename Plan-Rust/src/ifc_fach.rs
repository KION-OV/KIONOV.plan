//! IFC-10 · Bearbeitbare Fachbauteile aus IFC-Dateien. Wände, Stützen,
//! Träger, Leitungen und Geräte werden zu eigenen Bauteilen. Was PLAN nicht
//! führt, bleibt als externe Angabe am Bauteil und geht beim Austausch wieder
//! hinaus. Unklares wird nicht geraten, sondern als offenes Bauteil geführt.
//!
//! Bauteile sind über ihren Exportschlüssel angesprochen, etwa `item/5`,
//! `cut/6` für die Öffnung zu Fenster 6, `column/3`, `beam/2` oder `net/7`.
use crate::{
    detail::Book,
    kern::{Doc, Item, Kind, Pt},
    stuetze::Hoehen,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub(crate) mod auftrag;
pub(crate) mod einsetzen;
pub(crate) mod fachauftrag;
pub(crate) mod leser;
pub(crate) mod step;
#[cfg(test)]
mod tests;
pub(crate) mod uebersicht;

pub(crate) use auftrag::{Auftrag, Zuordnung};
pub(crate) use leser::{Ausrichtung, Quelle};
pub(crate) use step::Ausschnitt;

type R<T> = Result<T, String>;
type V = [f64; 3];

/// Höchstzahl der Bauteile in einem Auftrag.
pub(crate) const HOECHSTENS: usize = 500;
/// Höchstzahl geführter Bauteile im Projekt.
const GEFUEHRT: usize = 20_000;

/// Lage im Projekt, Meter, Z nach oben, Y nach oben wie in IFC.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Lage {
    pub o: V,
    pub x: V,
    pub z: V,
}
impl Default for Lage {
    fn default() -> Self {
        Self { o: [0.; 3], x: [1., 0., 0.], z: [0., 0., 1.] }
    }
}
pub(crate) fn skalar(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub(crate) fn kreuz(a: V, b: V) -> V {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
/// `a + t · u`
pub(crate) fn weiter(a: V, u: V, t: f64) -> V {
    std::array::from_fn(|i| a[i] + u[i] * t)
}
pub(crate) fn abstand(a: V, b: V) -> f64 {
    let d = weiter(a, b, -1.);
    skalar(d, d).sqrt()
}
/// IFC-Punkt im Plan, Y zeigt dort nach unten.
pub(crate) fn plan(p: V) -> Pt {
    Pt::new(p[0], 0. - p[1])
}
impl Lage {
    pub fn y(&self) -> V {
        kreuz(self.z, self.x)
    }
    pub fn vektor(&self, v: V) -> V {
        let y = self.y();
        std::array::from_fn(|i| self.x[i] * v[0] + y[i] * v[1] + self.z[i] * v[2])
    }
    pub fn punkt(&self, p: V) -> V {
        weiter(self.o, self.vektor(p), 1.)
    }
    /// Lage `b` innerhalb dieser Lage.
    pub fn darin(&self, b: &Lage) -> Lage {
        Lage { o: self.punkt(b.o), x: self.vektor(b.x), z: self.vektor(b.z) }
    }
}

/// Erkanntes Profil, Maße in Metern.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "form", deny_unknown_fields)]
pub(crate) enum Profil {
    Rechteck { x: f64, y: f64 },
    Kreis { d: f64 },
    Rohr { d: f64, wand: f64 },
    /// Doppel-T mit den Flanschen in lokaler y-Richtung.
    DoppelT { breite: f64, hoehe: f64, steg: f64, flansch: f64, #[serde(default)] radius: Option<f64> },
}
impl Profil {
    pub fn text(&self) -> String {
        let mm = |v: f64| zahl(v * 1000., 2);
        match self {
            Self::Rechteck { x, y } => format!("{} × {} mm", mm(*x), mm(*y)),
            Self::Kreis { d } => format!("Ø {} mm", mm(*d)),
            Self::Rohr { d, wand } => format!("Ø {} × {} mm", mm(*d), mm(*wand)),
            Self::DoppelT { breite, hoehe, steg, flansch, .. } => format!(
                "I-Profil {} × {} mm, Steg {}, Flansch {} mm",
                mm(*hoehe),
                mm(*breite),
                mm(*steg),
                mm(*flansch)
            ),
        }
    }
}
/// Zahl mit höchstens `stellen` Nachkommastellen und Dezimalkomma.
pub(crate) fn zahl(v: f64, stellen: usize) -> String {
    let t = format!("{v:.stellen$}");
    let t = if t.contains('.') { t.trim_end_matches('0').trim_end_matches('.') } else { &t };
    if t == "-0" { "0".into() } else { t.replace('.', ",") }
}

/// Gerade gezogener Körper. `lage` ist der Profilmittelpunkt am Anfang, Z
/// zeigt in Ziehrichtung.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Koerper {
    pub profil: Profil,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    pub lage: Lage,
    pub laenge: f64,
}
impl Koerper {
    pub fn ende(&self) -> V {
        weiter(self.lage.o, self.lage.z, self.laenge)
    }
}

/// Baustoff oder Schicht, wie die Datei sie nennt.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Lagenstoff {
    pub name: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub kategorie: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub beschreibung: String,
    /// Dicke in Metern, nur bei Schichten.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dicke: Option<f64>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub schicht: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub schichtkategorie: String,
    /// Schlüssel der PLAN-Schicht, zu der diese Lage geworden ist.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub code: String,
}

/// Lage des Schichtaufbaus zur Wand.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Schichtlage {
    /// `AXIS2`, also über die Wanddicke.
    pub quer: bool,
    /// Die Schichten folgen der lokalen Y-Achse.
    pub positiv: bool,
    pub versatz: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Satz {
    pub name: String,
    /// `IFCELEMENTQUANTITY`, gilt nur bei unveränderten Maßen.
    #[serde(default)]
    pub mengen: bool,
    pub werte: Vec<(String, String)>,
    pub inhalt: Ausschnitt,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Fremdtyp {
    pub guid: String,
    pub name: String,
    pub inhalt: Ausschnitt,
}
/// Klassifikation, Dokument oder Bibliotheksverweis.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Bezug {
    /// Beziehungsklasse ohne `IFC`.
    pub art: String,
    pub text: String,
    pub inhalt: Ausschnitt,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Anlage {
    pub guid: String,
    pub klasse: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub beschreibung: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub objekttyp: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lang: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub predefined: Option<String>,
}
impl Anlage {
    pub fn titel(&self) -> String {
        match &self.predefined {
            Some(p) if p != "NOTDEFINED" => format!("{} ({p})", self.name),
            _ => self.name.clone(),
        }
    }
}

/// Alles, was die Quelle über ein Bauteil sagt, in Metern und Projektlage.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Rohteil {
    pub guid: String,
    /// Klasse in Großbuchstaben, `IFCWALL`.
    pub klasse: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub beschreibung: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub objekttyp: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tag: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub predefined: Option<String>,
    /// Weitere einfache Attribute der Klasse als STEP-Text.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub weitere: Vec<(String, String)>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub geschoss: String,
    pub geschoss_z: Option<f64>,
    pub lage: Lage,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub form: Option<Koerper>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub formgrund: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub stoffe: Vec<Lagenstoff>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub schichtlage: Option<Schichtlage>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub aufbau: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub material: Option<Ausschnitt>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub anlagen: Vec<Anlage>,
    /// Originalkörper in der Einheit der Quelle, `masstab` führt nach Metern.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub koerper: Option<Ausschnitt>,
    pub masstab: f64,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub saetze: Vec<Satz>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub typ: Option<Fremdtyp>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub bezuege: Vec<Bezug>,
    /// Eigenschaft und Grund.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub verluste: Vec<(String, String)>,
    /// Nur während der Übernahme, wird nicht gespeichert.
    #[serde(skip)]
    pub oeffnungen: Vec<Oeffnung>,
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Oeffnung {
    pub teil: Rohteil,
    pub fuellungen: Vec<Rohteil>,
}
impl Rohteil {
    pub fn titel(&self) -> String {
        let name = self.name.as_deref().filter(|n| !n.trim().is_empty()).unwrap_or("ohne Namen");
        format!("{} „{name}“", klassentitel(&self.klasse))
    }
    fn ausschnitte(&self) -> impl Iterator<Item = &Ausschnitt> {
        let einzeln = self.material.iter().chain(&self.koerper).chain(self.typ.iter().map(|t| &t.inhalt));
        einzeln.chain(self.saetze.iter().map(|s| &s.inhalt)).chain(self.bezuege.iter().map(|b| &b.inhalt))
    }
    fn pruefe(&self) -> R<()> {
        if !guid_ok(&self.guid) {
            return Err(format!("Ungültige IFC-Kennung „{}“.", self.guid));
        }
        if !klasse_ok(&self.klasse) || !(self.masstab > 0. && self.masstab.is_finite()) {
            return Err(format!("Klasse oder Maßstab von {} prüfen.", self.guid));
        }
        if self.predefined.as_ref().is_some_and(|p| !aufzaehlung_ok(p)) {
            return Err(format!("Typangabe von {} prüfen.", self.guid));
        }
        for (name, wert) in &self.weitere {
            if !name.bytes().all(|b| b.is_ascii_alphanumeric()) || !step::einfach(wert) {
                return Err(format!("Attribut {name} von {} prüfen.", self.guid));
            }
        }
        for a in &self.anlagen {
            a.pruefe()?;
        }
        if self.typ.as_ref().is_some_and(|t| !guid_ok(&t.guid)) {
            return Err(format!("Typkennung von {} prüfen.", self.guid));
        }
        if self.bezuege.iter().any(|b| !BEZUEGE.contains(&b.art.as_str())) {
            return Err(format!("Verweise von {} prüfen.", self.guid));
        }
        let endlich = |l: &Lage| l.o.iter().chain(&l.x).chain(&l.z).all(|v| v.is_finite());
        if !endlich(&self.lage) || self.form.as_ref().is_some_and(|f| !endlich(&f.lage) || !f.laenge.is_finite()) {
            return Err(format!("Lage von {} prüfen.", self.guid));
        }
        self.ausschnitte().try_for_each(Ausschnitt::pruefe).map_err(|e| format!("{}: {e}", self.guid))
    }
}
impl Anlage {
    fn pruefe(&self) -> R<()> {
        let art = self.predefined.as_ref().is_none_or(|p| aufzaehlung_ok(p));
        if guid_ok(&self.guid) && ANLAGEN.contains(&self.klasse.as_str()) && art {
            Ok(())
        } else {
            Err(format!("Anlage „{}“ prüfen.", self.name))
        }
    }
}
/// Klassen, die PLAN als Anlage weiterführt.
pub(crate) const ANLAGEN: [&str; 3] = ["IFCDISTRIBUTIONSYSTEM", "IFCDISTRIBUTIONCIRCUIT", "IFCSYSTEM"];
pub(crate) const BEZUEGE: [&str; 3] = ["RELASSOCIATESCLASSIFICATION", "RELASSOCIATESDOCUMENT", "RELASSOCIATESLIBRARY"];

pub(crate) fn guid_ok(g: &str) -> bool {
    g.len() == 22
        && g.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'$'))
        && matches!(g.as_bytes()[0], b'0'..=b'3')
}
pub(crate) fn klasse_ok(k: &str) -> bool {
    k.len() > 3 && k.len() < 80 && k.starts_with("IFC") && k.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
}
fn aufzaehlung_ok(p: &str) -> bool {
    !p.is_empty() && p.len() < 80 && p.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
}

/// Ein übernommenes Bauteil mit dem Stand bei der Übernahme.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Herkunft {
    pub teil: Rohteil,
    /// Maße bei der Übernahme, siehe [`masse`].
    pub masse: Vec<f64>,
    /// Zugeordneter Baustoff, Schlüssel der Bauteilbibliothek.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stoff: Option<String>,
    /// Bauteiltyp des Stabs bei der Übernahme.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub typ: Option<String>,
    /// GlobalId der Anlage, die als Strang geführt wird.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub anlage: Option<String>,
    /// SHA-256 der Quelldatei.
    pub quelle: String,
}
/// Ein Bauteil, das PLAN nicht eindeutig zuordnen kann.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Offen {
    pub teil: Rohteil,
    /// Dauerhafter Schlüssel des Geschosses.
    pub ebene: String,
    pub gruende: Vec<String>,
    pub quelle: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Fachbauteile {
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub herkunft: BTreeMap<String, Herkunft>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub offen: BTreeMap<String, Offen>,
    /// Leitungsenden ohne eigenes Bauteil in der Quelle.
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    pub hilfspunkte: BTreeSet<u32>,
    /// Strangname in PLAN und die Anlage der Quelle.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub anlagen: BTreeMap<String, Anlage>,
}
impl Fachbauteile {
    pub fn is_empty(&self) -> bool {
        self.herkunft.is_empty() && self.offen.is_empty() && self.hilfspunkte.is_empty() && self.anlagen.is_empty()
    }
    /// Alle geführten GlobalIds.
    pub fn kennungen(&self) -> impl Iterator<Item = &String> {
        self.herkunft.values().map(|h| &h.teil.guid).chain(self.offen.keys())
    }
    pub fn pruefe(&self) -> R<()> {
        if self.herkunft.len() + self.offen.len() > GEFUEHRT {
            return Err("Zu viele Bauteile aus IFC-Dateien.".into());
        }
        let sha = |s: &str| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit());
        for (k, h) in &self.herkunft {
            if schluessel(k).is_none() || !sha(&h.quelle) || h.masse.iter().any(|v| !v.is_finite()) {
                return Err(format!("IFC-Zuordnung {k} prüfen."));
            }
            h.teil.pruefe()?;
        }
        for (g, o) in &self.offen {
            if *g != o.teil.guid || !sha(&o.quelle) || o.ebene.is_empty() || o.ebene.len() > 128 {
                return Err(format!("Offenes IFC-Bauteil {g} prüfen."));
            }
            o.teil.pruefe()?;
        }
        self.anlagen.values().try_for_each(Anlage::pruefe)?;
        let alle: Vec<&String> = self.kennungen().collect();
        if alle.iter().collect::<BTreeSet<_>>().len() != alle.len() {
            return Err("Eine IFC-Kennung ist zwei Bauteilen zugeordnet.".into());
        }
        Ok(())
    }
}

/// Zerlegt einen Exportschlüssel in Art und Nummer.
fn schluessel(k: &str) -> Option<(&str, u32)> {
    let (art, nr) = k.split_once('/')?;
    ["item", "cut", "column", "beam", "net"].contains(&art).then_some((art, nr.parse().ok()?))
}

/// Alle Pläne des Projekts mit ihrem Geschoss.
pub(crate) fn plaene<'a>(d: &'a Doc, b: &'a Book) -> Vec<&'a Doc> {
    match &b.house {
        Some(h) => (0..h.levels.len()).map(|i| h.doc(d, i)).collect(),
        None => vec![d],
    }
}
pub(crate) fn bauteil<'a>(d: &'a Doc, b: &'a Book, id: u32) -> Option<&'a Item> {
    plaene(d, b).into_iter().find_map(|p| p.items.iter().find(|i| i.id == id))
}

/// Maße eines Bauteils in Metern. An ihnen hängt, ob Mengen und Profilangaben
/// der Quelle noch gelten. `None`, wenn es das Bauteil nicht mehr gibt.
pub(crate) fn masse(d: &Doc, b: &Book, k: &str) -> Option<Vec<f64>> {
    let (art, nr) = schluessel(k)?;
    match art {
        "item" | "cut" => {
            let i = bauteil(d, b, nr)?;
            let breite = i.a.dist(i.b);
            Some(match i.kind {
                Kind::Wall if art == "item" => {
                    let alle = plaene(d, b);
                    let plan = alle.iter().find(|p| p.items.iter().any(|x| x.id == nr))?;
                    let offen: f64 = plan
                        .items
                        .iter()
                        .filter(|o| o.kind.is_opening() && o.host == nr)
                        .map(|o| o.a.dist(o.b) * o.height)
                        .sum();
                    vec![breite, i.thick, i.height, offen]
                }
                k if k.is_opening() => vec![breite, i.height, i.sill],
                _ => return None,
            })
        }
        "column" => {
            let s = b.tragwerk.stuetzen.get(&nr)?;
            Some(vec![s.querschnitt.breite(), s.querschnitt.tiefe(), s.querschnitt.flaeche(), s.laenge(&Hoehen::aus(b))])
        }
        "beam" => {
            let t = b.tragwerk.traeger.get(&nr)?;
            Some(vec![t.querschnitt.breite(), t.querschnitt.tiefe(), t.querschnitt.flaeche(), t.laenge()])
        }
        _ => b.network.fremd_masse(b, nr),
    }
}
fn gleich(a: &[f64], b: &[f64]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-6)
}

/// Was sich seit der Übernahme geändert hat, einmal je Ausgabe gerechnet.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Jetzt {
    /// Alle Maße wie bei der Übernahme.
    pub masse: bool,
    /// Nur der Querschnitt, ohne Länge.
    pub querschnitt: bool,
    /// Baustoff wie bei der Übernahme.
    pub stoff: bool,
    pub stoffname: Option<String>,
    /// Die Wand hat einen eigenen Schichtaufbau, der zur Dicke passt.
    pub geschichtet: bool,
    /// PLAN vergibt selbst einen Bauteiltyp.
    pub eigener_typ: bool,
    /// Der Name des Geräts wurde in PLAN geändert.
    pub umbenannt: bool,
}
pub(crate) fn jetzt(d: &Doc, b: &Book, k: &str, h: &Herkunft) -> Option<Jetzt> {
    let m = masse(d, b, k)?;
    let (art, nr) = schluessel(k)?;
    // Bei Stab und Leitung steht die Länge am Schluss, die Wanddicke an Stelle 1.
    let quer = |v: &[f64]| -> Vec<f64> {
        match art {
            "item" => v.get(1).copied().into_iter().collect(),
            _ => v[..v.len().saturating_sub(1)].to_vec(),
        }
    };
    let mut j = Jetzt { masse: gleich(&m, &h.masse), querschnitt: gleich(&quer(&m), &quer(&h.masse)), ..Default::default() };
    let stab = match art {
        "column" => b.tragwerk.stuetzen.get(&nr).map(|s| &s.stoff),
        "beam" => b.tragwerk.traeger.get(&nr).map(|t| &t.stoff),
        _ => None,
    };
    j.umbenannt = art == "net" && b.network.fremd_umbenannt(nr, h.teil.name.as_deref().unwrap_or_default());
    j.stoff = stab.is_none_or(|s| h.stoff.as_ref() == Some(s));
    j.eigener_typ = match art {
        "column" => b.tragwerk.stuetzen.get(&nr).map(|s| &s.typ),
        "beam" => b.tragwerk.traeger.get(&nr).map(|t| &t.typ),
        _ => None,
    }
    .is_some_and(|t| h.typ.as_ref() != Some(t));
    j.stoffname = stab.and_then(|s| crate::stuetze::stoff(s)).map(|s| s.name);
    if art == "item" {
        let dick = bauteil(d, b, nr)?.thick;
        j.geschichtet = b.walls.get(&nr).is_some_and(|s| (s.total() as f64 / 1000. - dick).abs() < 0.00001);
        j.eigener_typ = b.types.typed_wall(nr).is_some_and(|(_, _, lokal)| !lokal) || b.types.opening_family(nr).is_some();
    }
    Some(j)
}

/// Entfernt Angaben zu Bauteilen, die es nicht mehr gibt.
pub(crate) fn nachfuehren(d: &Doc, b: &mut Book) {
    if b.fachbauteile.is_empty() {
        return;
    }
    let mut f = std::mem::take(&mut b.fachbauteile);
    let arten: BTreeMap<u32, Kind> = plaene(d, b).into_iter().flat_map(|p| p.items.iter().map(|i| (i.id, i.kind))).collect();
    f.herkunft.retain(|k, h| match schluessel(k) {
        Some(("item", nr)) => match arten.get(&nr) {
            Some(Kind::Wall) => h.teil.klasse.starts_with("IFCWALL"),
            Some(Kind::Window) => h.teil.klasse.starts_with("IFCWINDOW"),
            Some(Kind::Door) => h.teil.klasse.starts_with("IFCDOOR"),
            _ => false,
        },
        Some(("cut", nr)) => arten.get(&nr).is_some_and(|k| k.is_opening()),
        Some(("column", nr)) => b.tragwerk.stuetzen.contains_key(&nr),
        Some(("beam", nr)) => b.tragwerk.traeger.contains_key(&nr),
        Some((_, nr)) => b.network.fremd_masse(b, nr).is_some(),
        None => false,
    });
    f.hilfspunkte.retain(|nr| b.network.fremd_hilfspunkt(*nr));
    f.anlagen.retain(|name, _| b.network.fremd_gruppe_belegt(name));
    b.fachbauteile = f;
}

impl Herkunft {
    /// Gehört diese Klasse unter diesem Schlüssel zum übernommenen Bauteil?
    /// Beziehungen, Typen und Eigenschaftssätze haben eigene Kennungen.
    pub fn gilt(&self, kind: &str, k: &str) -> bool {
        let klasse = self.teil.klasse.trim_start_matches("IFC");
        if k.starts_with("net/") {
            return !kind.starts_with("REL") && !kind.ends_with("TYPE") && !matches!(kind, "PROPERTYSET" | "ELEMENTQUANTITY");
        }
        klasse.strip_suffix("STANDARDCASE").unwrap_or(klasse) == kind || (kind == "OPENINGELEMENT" && klasse.starts_with("OPENING"))
    }
}
/// GlobalId eines Bauteils wie im Export. Übernommene Bauteile behalten ihre.
pub(crate) fn kennung(b: &Book, kind: &str, k: &str) -> String {
    match b.fachbauteile.herkunft.get(k) {
        Some(h) if h.gilt(kind, k) => h.teil.guid.clone(),
        _ => crate::ifc::global_id(&b.meta.uid, kind, &b.identity.key(k)),
    }
}

/// Deutsche Bezeichnung der Klasse, sonst die Klasse selbst.
pub(crate) fn klassentitel(k: &str) -> String {
    match k {
        "IFCWALL" | "IFCWALLSTANDARDCASE" | "IFCWALLELEMENTEDCASE" => "Wand",
        "IFCWINDOW" | "IFCWINDOWSTANDARDCASE" => "Fenster",
        "IFCDOOR" | "IFCDOORSTANDARDCASE" => "Tür",
        "IFCOPENINGELEMENT" | "IFCOPENINGSTANDARDCASE" => "Öffnung",
        "IFCCOLUMN" | "IFCCOLUMNSTANDARDCASE" => "Stütze",
        "IFCBEAM" | "IFCBEAMSTANDARDCASE" => "Träger",
        "IFCPIPESEGMENT" => "Rohr",
        "IFCDUCTSEGMENT" => "Kanal",
        "IFCCABLECARRIERSEGMENT" => "Kabeltrasse",
        "IFCCABLESEGMENT" => "Kabel",
        "IFCPIPEFITTING" => "Rohrformstück",
        "IFCDUCTFITTING" => "Kanalformstück",
        "IFCCABLECARRIERFITTING" => "Trassenformstück",
        "IFCAIRTERMINAL" => "Luftauslass",
        "IFCSANITARYTERMINAL" => "Sanitärobjekt",
        "IFCLIGHTFIXTURE" => "Leuchte",
        "IFCOUTLET" => "Steckdose",
        "IFCSWITCHINGDEVICE" => "Schalter",
        "IFCELECTRICDISTRIBUTIONBOARD" => "Verteiler",
        "IFCSPACEHEATER" => "Heizkörper",
        "IFCPUMP" => "Pumpe",
        "IFCVALVE" => "Armatur",
        "IFCFAN" => "Ventilator",
        "IFCTANK" => "Behälter",
        "IFCBOILER" => "Kessel",
        _ => return k.trim_start_matches("IFC").to_owned(),
    }
    .into()
}
