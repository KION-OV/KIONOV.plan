//! In KIONOV.plan kommt das Modell als Abbild aus dem Speicher, siehe [`Plan::lesen`].
//! Eine .kplan lesen nur noch das Prüfwerkzeug und die Tests.
//! Das Original wird nie als Fachentwurf verwendet oder verändert.
use crate::kplan;
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
};
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct Bezug {
    pub projekt_id: String,
    pub revision: String,
    pub digest: String,
    pub beispiel: bool,
}
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq)]
pub struct Pt {
    pub x: f64,
    pub y: f64,
}
#[derive(Debug)]
pub struct Bauteil {
    pub raum: raum::Raum,
    pub sill: Option<f64>,
    pub token: String,
    pub art: String,
    pub geschoss: usize,
    pub a: Pt,
    pub b: Pt,
    pub dicke: f64,
    pub hoehe: f64,
    pub bezug: Option<String>,
}
impl Bauteil {
    pub fn laenge(&self) -> f64 {
        (self.b.x - self.a.x).hypot(self.b.y - self.a.y)
    }
    pub fn label(&self) -> String {
        if self.raum.art == "BIM-10" {
            return format!(
                "Wand · BIM-10 {} · {}",
                if self.raum.wand.is_some() {
                    "Zuschnitt"
                } else {
                    "offen"
                },
                self.token
            );
        }
        format!("{} · {}", self.art, self.token)
    }
}
/// STR-16 · Eine Zeile der PLAN-Objekttabelle, geliehen aus dem Abbild der
/// Bibliothek. Aufbau wie `ansicht3d::plan::Zeile`.
#[derive(Clone, Copy, Debug)]
pub struct Zeile<'a> {
    pub token: &'a str,
    pub geschoss: u32,
    pub lokal: u32,
    pub klasse: &'a str,
    pub wand: Option<&'a str>,
    pub daten: &'a [u8],
}
pub struct Plan {
    pub datei: Option<std::path::PathBuf>,
    /// Das Modell stammt aus dem offenen PLAN-Projekt. Ob der Stand noch gilt,
    /// prüft die Bibliothek am gemeinsamen [`Bezug`].
    pub uebergeben: bool,
    pub name: String,
    pub bezug: Bezug,
    pub teile: Vec<Bauteil>,
    pub ebenen: Vec<String>,
    pub aktiv: usize,
}
#[derive(Deserialize)]
struct Header {
    #[serde(rename = "lengthUnit")]
    einheit: Option<String>,
    #[serde(default)]
    other: Vec<raum::Eintrag>,
    book: Book,
    levels: Vec<Vec<u32>>,
}
#[derive(Deserialize)]
struct Book {
    #[serde(default)]
    decken: raum::bim::Decken,
    #[serde(default)]
    volumes: raum::bim::Volumen,
    meta: Meta,
    #[serde(default)]
    house: Option<Haus>,
}
#[derive(Deserialize)]
struct Meta {
    project: String,
    uid: String,
    revision: String,
}
#[path = "raum.rs"]
pub mod raum;
use raum::Haus;
#[derive(Deserialize)]
struct Teil {
    item: Element,
}
#[derive(Deserialize)]
struct Element {
    id: u32,
    kind: String,
    a: Pt,
    b: Pt,
    thick: f64,
    height: f64,
    host: u32,
    sill: Option<f64>,
}
fn art(klasse: &str) -> (&str, &str) {
    match klasse {
        "SLAB" => ("slab", "Decke"),
        "COLUMN" => ("column", "Stütze"),
        "BEAM" => ("beam", "Träger"),
        "FOUNDATION" => ("foundation", "Gründung"),
        "ROOF" => ("roof", "Dach"),
        "OPENING" => ("opening", "Öffnung"),
        "CORE" => ("core", "Kern"),
        "WALL" => ("wall", "Wand"),
        "DOOR" => ("door", "Tür"),
        "WINDOW" => ("window", "Fenster"),
        "LINE" => ("line", "Linie"),
        "DIM" => ("dim", "Maß"),
        "CIRCLE" => ("circle", "Kreis"),
        "AIRTERMINAL" => ("air", "Luftauslass"),
        "LIGHTFIXTURE" => ("light", "Leuchte"),
        _ => ("", "Unbekannt"),
    }
}
pub const BEISPIEL: &str = include_str!("../../../beispiele/PLAN-P27.json");
impl Plan {
    pub fn lokal(id: String, name: String) -> Self {
        Self {
            datei: None,
            uebergeben: false,
            name,
            bezug: Bezug {
                digest: crate::anschluss::hash(&id),
                projekt_id: id,
                revision: "Lokaler Ursprung".into(),
                beispiel: false,
            },
            teile: vec![],
            ebenen: vec!["Projekt".into()],
            aktiv: 0,
        }
    }
    pub fn neu() -> Self {
        Self::lokal(
            format!(
                "timber-{}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_nanos()
            ),
            "Neues Projekt".into(),
        )
    }
    pub fn eigen(&self) -> bool {
        !self.bezug.beispiel && !self.gebunden() && self.bezug.projekt_id.starts_with("timber-")
    }
    /// Teile lassen sich PLAN-Objekten zuordnen.
    pub fn gebunden(&self) -> bool {
        self.uebergeben || self.datei.is_some()
    }
    pub fn aktuell(&self) -> Result<(), String> {
        if self.uebergeben || self.eigen() {
            return Ok(());
        }
        let path = self.datei.as_ref().ok_or("Keine bestätigte Quelle.")?;
        if Self::oeffnen(path, &AtomicBool::new(false))?.bezug != self.bezug {
            return Err("PLAN-Stand geändert. Quelle neu laden und Zuordnungen prüfen.".into());
        }
        Ok(())
    }

    pub fn beispiel() -> Self {
        let d: serde_json::Value = serde_json::from_str(BEISPIEL).expect("PLAN-Beispiel");
        let s = &d["base"]["structure"];
        let mut teile = Vec::new();
        for (k, art) in [
            ("columns", "Stütze"),
            ("beams", "Träger"),
            ("roof", "Dachstab"),
            ("walls", "Wand"),
            ("slabs", "Decke"),
        ] {
            for o in s[k].as_array().expect("Baugruppe") {
                let slab = k == "slabs";
                let wert = |v: &serde_json::Value| v.as_f64().unwrap_or_default();
                let punkt = |p: &str| Pt {
                    x: wert(&o[p][0]),
                    y: wert(&o[p][1]),
                };
                let z = if slab {
                    wert(&o["topM"])
                } else {
                    wert(&o["a"][2])
                };
                let geschoss = if k == "columns" {
                    usize::from(z > 0.)
                } else {
                    usize::from(z > 4.)
                };
                teile.push(Bauteil {
                    token: o["id"].as_str().unwrap().into(),
                    art: art.into(),
                    geschoss,
                    a: punkt(if slab { "from" } else { "a" }),
                    b: punkt(if slab { "to" } else { "b" }),
                    dicke: if slab {
                        wert(&o["topM"]) - wert(&o["bottomM"])
                    } else {
                        wert(&o["bM"]).max(wert(&o["thicknessM"]))
                    },
                    hoehe: wert(&o["hM"]).max(wert(&o["topM"]) * f64::from(k == "walls")),
                    bezug: None,
                    raum: Default::default(),
                    sill: None,
                });
            }
        }
        Self {
            datei: None,
            uebergeben: false,
            name: "Campus Lindenhof".into(),
            bezug: Bezug {
                projekt_id: d["base"]["projectId"].as_str().unwrap().into(),
                revision: d["base"]["revisionId"].as_str().unwrap().into(),
                digest: d["snapshotHash"].as_str().unwrap().into(),
                beispiel: true,
            },
            teile,
            ebenen: vec!["EG".into(), "1. OG".into()],
            aktiv: 0,
        }
    }
    pub fn oeffnen(path: &Path, stop: &AtomicBool) -> Result<Self, String> {
        let (bild, rev) = kplan::load(path, stop)?;
        let zeilen = bild.rows.iter().map(|(token, r)| Zeile {
            token,
            geschoss: r.floor,
            lokal: r.local,
            klasse: &r.class,
            wand: r.host.as_deref(),
            daten: &r.payload,
        });
        let mut p = Self::lesen(&bild.project, zeilen, rev.number, &rev.digest, stop)?;
        p.datei = Some(path.to_owned());
        p.uebergeben = false;
        Ok(p)
    }
    /// STR-16 · Liest den offenen Stand aus PLAN. Es entsteht keine Datei.
    pub fn lesen<'a>(
        projekt: &[u8],
        zeilen: impl IntoIterator<Item = Zeile<'a>>,
        nummer: u64,
        digest: &str,
        stop: &AtomicBool,
    ) -> Result<Self, String> {
        let mut rows = BTreeMap::new();
        for z in zeilen {
            if rows.insert(z.token, z).is_some() {
                return Err(format!("PLAN-Kennung {} ist doppelt vergeben.", z.token));
            }
        }
        let h: Header =
            serde_json::from_slice(projekt).map_err(|e| format!("Projektkopf unbekannt. {e}"))?;
        if h.einheit.as_deref().is_some_and(|e| e != "m") {
            return Err("Die Holzwerkplanung erwartet PLAN-Maße in Metern.".into());
        }
        let n = h.levels.len();
        if !(1..=512).contains(&n) || h.book.meta.uid.trim().is_empty() {
            return Err("Projekt- oder Geschosskennung fehlt.".into());
        }
        let vorhanden = h.book.house.is_some();
        let haus = h.book.house.unwrap_or_default();
        let (aktiv, datum) = (haus.active, &haus.datum);
        if aktiv >= n || datum.ground >= n {
            return Err("Unbekanntes aktives Geschoss.".into());
        }
        let ebenen = (0..n)
            .map(|i| {
                datum
                    .names
                    .get(&i)
                    .cloned()
                    .unwrap_or_else(|| match i.cmp(&datum.ground) {
                        std::cmp::Ordering::Equal => "EG".into(),
                        std::cmp::Ordering::Less => format!("{}. UG", datum.ground - i),
                        std::cmp::Ordering::Greater => format!("{}. OG", i - datum.ground),
                    })
            })
            .collect();
        let mut ids = std::collections::HashSet::new();
        for (i, level) in h.levels.iter().enumerate() {
            for id in level {
                if !ids.insert((i, *id)) {
                    return Err("Doppelte Objektkennung im Geschoss.".into());
                }
            }
        }
        let mut wandobjekte = vec![];
        let mut teile = Vec::with_capacity(rows.len());
        for (&token, row) in &rows {
            if stop.load(Ordering::Relaxed) {
                return Err("Öffnen abgebrochen.".into());
            }
            let e = serde_json::from_slice::<Teil>(row.daten)
                .map_err(|err| format!("Objekt {token} ist unlesbar. {err}"))?
                .item;
            let (kind, typ) = art(row.klasse);
            // Fremde Klassen bleiben wie in der Bibliothek als Bezug erhalten.
            if (!kind.is_empty() && kind != e.kind)
                || (kind.is_empty() && !row.klasse.eq_ignore_ascii_case(&e.kind))
                || row.lokal != e.id
                || !ids.remove(&(row.geschoss as usize, row.lokal))
                || [e.a.x, e.a.y, e.b.x, e.b.y, e.height, e.thick]
                    .iter()
                    .any(|v| !v.is_finite() || v.abs() > 100_000.)
            {
                return Err(format!(
                    "Die Zuordnung oder Geometrie von {token} stimmt nicht."
                ));
            }
            if matches!(kind, "door" | "window") {
                let wall = row
                    .wand
                    .and_then(|k| rows.get(k))
                    .ok_or_else(|| format!("Wand fehlt für {token}."))?;
                if wall.geschoss != row.geschoss || wall.klasse != "WALL" || wall.lokal != e.host {
                    return Err(format!("Widersprüchliche Wand für {token}."));
                }
            }
            if matches!(kind, "wall" | "window" | "door") {
                wandobjekte.push((e.id, token.to_owned()));
            }
            teile.push(Bauteil {
                token: token.to_owned(),
                art: if kind.is_empty() {
                    format!("Unbekannt · {}", row.klasse)
                } else {
                    typ.into()
                },
                geschoss: row.geschoss as usize,
                a: e.a,
                b: e.b,
                dicke: e.thick,
                hoehe: e.height,
                bezug: row.wand.map(str::to_owned),
                raum: Default::default(),
                sill: e.sill,
            })
        }
        if !ids.is_empty() {
            return Err("Der Plan enthält unaufgelöste Referenzen.".into());
        }
        let mut other = h.other;
        haus.zuordnen(
            n,
            other
                .iter()
                .filter(|e| !e.slot.starts_with("decke/"))
                .cloned()
                .collect(),
            &mut teile,
            vorhanden,
        )?;
        h.book.decken.lesen(
            &haus,
            &h.book.meta.uid,
            n,
            &mut other,
            &mut teile,
            h.book.volumes,
            &wandobjekte,
        )?;
        let meta = h.book.meta;
        Ok(Self {
            datei: None,
            uebergeben: true,
            name: meta.project,
            bezug: Bezug {
                projekt_id: meta.uid,
                revision: format!("{} · Stand {}", meta.revision, nummer),
                digest: digest.to_owned(),
                beispiel: false,
            },
            ebenen,
            aktiv,
            teile,
        })
    }
    #[cfg(test)]
    pub fn anzahl(&self, typ: &str) -> usize {
        self.teile.iter().filter(|v| v.art == typ).count()
    }
    pub fn index(&self, token: &str) -> Option<usize> {
        self.teile.iter().position(|v| v.token == token)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gemeinsamer_stand() {
        let p = Plan::beispiel();
        assert_eq!(p.bezug.revision, "P27");
        assert_eq!(p.teile.len(), 111);
        assert_eq!(p.anzahl("Wand"), 2);
        assert_eq!(p.teile[p.index("UZ-04").unwrap()].laenge(), 6.);
        let request: serde_json::Value =
            serde_json::from_str(include_str!("../beispiele/uebergabe.json")).unwrap();
        assert_eq!(request["request"]["snapshotHash"], p.bezug.digest);
        assert_eq!(request["request"]["appId"], crate::profil::ID);
    }
}
