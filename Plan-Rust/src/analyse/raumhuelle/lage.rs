//! ENE-02, ENE-03 · Lage der Hüllflächen und ihrer Anschlüsse.
//!
//! Alles stammt aus demselben Analysemodell wie die Flächen der Raumhülle. Die
//! Anschlusslinien liefert der gemeinsame Geometriekern der Bibliothek, den
//! auch BUILDINGPHYSICS verwendet. Hier kommt nur dazu, was zum Einordnen einer
//! Linie nötig ist: Richtung, Aufbau, Dachkörper und auskragende Balkone.
use super::super::huelle::Model;
use super::*;
use crate::balkon::{strecken, Lagerung};
use crate::library::joints::{Body, Line};

/// Aufbau eines Bauteils, so weit ihn ein Anschluss kennen muss.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Bauart {
    /// Für die Anzeige, etwa „AW01“ oder „360 mm“.
    pub name: String,
    /// Ändert sich mit jedem anderen Aufbau.
    pub marke: String,
}
/// Raum mit Höhenlage über Projekt-Null und Kontur auf den Wandachsen.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Raumlage {
    pub ix: usize,
    pub unten: f64,
    pub achsen: Vec<Pt>,
}
/// Anschluss einer auskragenden Balkonplatte an der Außenseite einer Wand.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Kragplatte {
    /// Geschoss, von dem man hinaustritt.
    pub ebene: usize,
    pub wand: u32,
    pub a: Pt,
    pub b: Pt,
    pub bauart: Bauart,
}
/// Stelle, an der der Geometriekern keinen eindeutigen Anschluss findet.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Unklar {
    Ecke { ix: usize, punkt: Pt },
    Bauteil(String),
    /// Das Modell überschreitet die Grenze des Geometriekerns.
    Umfang,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Lage {
    /// Anschlusslinien. Räume stehen als Position in [`Raumhuelle::zonen`].
    pub linien: Vec<Line>,
    pub unklar: Vec<Unklar>,
    /// Außennormale je Bauteil in Grad, ab Planoben rechtsherum.
    pub richtung: BTreeMap<String, f64>,
    /// Außennormale je Raum und Außenwand.
    pub normalen: BTreeMap<(usize, String), Pt>,
    /// Neigung und Richtung geneigter Verglasungen je Bauteil in Grad.
    pub geneigt: BTreeMap<String, (f64, Option<f64>)>,
    pub bauart: BTreeMap<String, Bauart>,
    pub raeume: Vec<Raumlage>,
    pub daecher: Vec<Body>,
    /// Dach, das in der Analyse als gedämmte Hülle gewählt ist und passt.
    pub huelldach: Option<Body>,
    pub kragplatten: Vec<Kragplatte>,
    /// Balkone, deren Lagerung noch offen ist.
    pub lagerung_offen: Vec<String>,
    pub erdgeschoss: usize,
}

/// Richtung in Grad, ab Planoben rechtsherum.
pub(crate) fn planwinkel(v: Pt) -> f64 {
    v.x.atan2(-v.y).to_degrees().rem_euclid(360.)
}

impl Lage {
    pub(super) fn lesen(m: &Model, doc: &Doc, book: &Book) -> Self {
        let mut out = Self {
            linien: m.joints.lines.clone(),
            unklar: m.joints.issues.iter().map(|t| unklar(t)).collect(),
            raeume: (m.zones.iter())
                .map(|z| {
                    let achsen = if z.axes.len() >= 3 { &z.axes } else { &z.contour };
                    Raumlage { ix: z.floor, unten: z.z, achsen: achsen.clone() }
                })
                .collect(),
            daecher: m.shell.bodies.iter().filter(|b| b.kind == "roof").cloned().collect(),
            erdgeschoss: m.shell.ground,
            ..Default::default()
        };
        // Passt das gewählte Dach nicht, meldet das Zonenmodell eine Lücke und
        // die Decke bleibt waagerecht.
        let passt = !m.gaps.iter().any(|g| g.reason.starts_with("Dach muss am obersten Geschoss"));
        out.huelldach = m.shell.roof(m.shell.levels.len().saturating_sub(1)).filter(|_| passt).cloned();
        for f in m.faces.iter().filter(|f| f.to.is_none()) {
            let key = wall(f.wall, true);
            out.richtung.insert(key.clone(), f.plan_angle_deg);
            out.normalen.insert((f.from, key), f.outward);
            for o in &f.openings {
                let glas = o.kind == crate::kern::Kind::Window;
                out.richtung.insert(if glas { window(o.id) } else { door(o.id) }, f.plan_angle_deg);
            }
        }
        for (key, slot) in &m.inventory().0 {
            out.bauart.insert(key.clone(), bauart(m, book, key, slot.mm));
        }
        // BIM-38: Glasdach eines Wintergartens, geneigt von der Hauswand weg.
        for (i, form) in &m.vorbau {
            let weg = m.faces.iter().find(|f| f.wall == form.hauswand && f.to == Some(*i));
            let neigung = (1. / form.dach(1.)).clamp(-1., 1.).acos().to_degrees();
            out.geneigt.insert(deck(&m.zones[*i].id, None, true), (neigung, weg.map(|f| f.plan_angle_deg)));
        }
        for s in crate::dacheinbau::auswerten(book) {
            let g = s.lage.as_ref().map_or_else(Pt::default, |l| l.ebene.steigung());
            let weg = (g.dist(Pt::default()) > 1e-9).then(|| planwinkel(g * -1.));
            out.geneigt.insert(format!("R-{}", s.einbau.id), (s.neigung, weg));
        }
        for b in book.balkone.liste.values() {
            let a = &b.angabe;
            match a.lagerung {
                Some(Lagerung::Auskragend) => {}
                Some(_) => continue,
                None => {
                    out.lagerung_offen.push(b.titel());
                    continue;
                }
            }
            let mm = |v: f64| format!("{:.0} mm", v * 1000.);
            let name = match a.trennung.filter(|t| *t > 0.) {
                Some(t) => format!("{}, Trennung {}", mm(a.dicke), mm(t)),
                None => format!("{} ohne Trennung", mm(a.dicke)),
            };
            let bauart = Bauart { name, marke: kurzhash(&(a.dicke, a.trennung)) };
            out.kragplatten.extend(strecken(doc, book, a).into_iter().map(|s| Kragplatte {
                ebene: a.ebene,
                wand: s.wand,
                a: s.a,
                b: s.b,
                bauart: bauart.clone(),
            }));
        }
        out
    }
    /// Aufbau eines Bauteils. Ohne Eintrag im Bestand bleibt er offen.
    pub fn bauart(&self, key: &str) -> Bauart {
        let offen = || Bauart { name: "ohne Aufbau".into(), marke: String::new() };
        self.bauart.get(key).cloned().unwrap_or_else(offen)
    }
}

/// Meldungen des Geometriekerns: „Geschoss · x / y“ oder ein Schlüssel.
fn unklar(text: &str) -> Unklar {
    let ecke = || {
        let (ix, rest) = text.split_once(" · ")?;
        let (x, y) = rest.split_once(" / ")?;
        Some(Unklar::Ecke { ix: ix.parse().ok()?, punkt: Pt::new(x.parse().ok()?, y.parse().ok()?) })
    };
    match ecke() {
        Some(e) => e,
        None if text.contains(" · ") => Unklar::Umfang,
        None => Unklar::Bauteil(text.to_owned()),
    }
}

fn bauart(m: &Model, book: &Book, key: &str, mm: Option<f64>) -> Bauart {
    if let Some(s) = m.parts.get(key) {
        return Bauart { name: kuerzen(&s.part.id), marke: kurzhash(s) };
    }
    let (sorte, nummer) = key.split_once('-').unwrap_or((key, ""));
    let id = nummer.parse::<u32>().ok();
    match sorte {
        "W" | "I" => {
            let dicke = mm.map(|v| (v * 10.).round() / 10.);
            let name = dicke.map_or_else(|| "Dicke wechselt".into(), |v| format!("{v} mm").replace('.', ","));
            let schichten = id.and_then(|n| book.walls.get(&n)).map(|s| {
                (s.core_name(), s.insulation_name(), [s.inside, s.core, s.insulation, s.outside])
            });
            Bauart { name, marke: kurzhash(&(dicke, schichten)) }
        }
        // Der Einbau in der Wand gehört zum Anschluss des Fensters.
        "F" => match id.and_then(|n| book.windows.get(&n)) {
            Some(s) => Bauart {
                name: "eigener Einbau".into(),
                marke: kurzhash(&[s.frame, s.recess, s.gap, s.overlap]),
            },
            None => Bauart { name: "ohne Aufbau".into(), marke: String::new() },
        },
        _ => Bauart { name: "ohne Aufbau".into(), marke: String::new() },
    }
}
