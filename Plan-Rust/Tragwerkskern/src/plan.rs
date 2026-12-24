//! Eingaben kommen entweder aus dem mitgelieferten Teststand oder aus genau einer .kplan.
//! Das Original wird nie als Fachentwurf verwendet oder verändert.
pub mod bim;
mod haus;
pub use haus::Geschoss;
use crate::Abbild;
use serde::{Deserialize, Serialize};
use std::{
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
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Bauteil {
    pub token: String,
    pub fach: crate::bilanz::Quelle,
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
        format!("{} · {}", self.art, self.token)
    }
}
#[derive(Clone)]
pub struct Plan {
    pub name: String,
    pub modell: Option<String>,
    pub bezug: Bezug,
    pub teile: Vec<Bauteil>,
    pub ebenen: Vec<String>,
    pub geschosse: Vec<haus::Geschoss>,
    pub aktiv: usize,
}
#[derive(Deserialize)]
struct Header {
    #[serde(rename = "lengthUnit")]
    einheit: Option<String>,
    #[serde(rename = "modelId")]
    modell: Option<String>,
    book: Book,
    levels: Vec<Vec<u32>>,
    #[serde(default)]
    other: Vec<haus::Eintrag>,
}
#[derive(Deserialize)]
struct Book {
    meta: Meta,
    #[serde(default)]
    decken: bim::Decken,
    #[serde(default)]
    volumes: bim::Volumen,
    #[serde(default)]
    house: Option<haus::Haus>,
}
#[derive(Deserialize)]
struct Meta {
    project: String,
    uid: String,
    revision: String,
}
#[derive(Deserialize, Default)]
struct Datum {
    #[serde(default)]
    ground: usize,
    offset: f64,
    #[serde(default)]
    names: std::collections::BTreeMap<usize, String>,
}
#[derive(Deserialize)]
struct Teil {
    #[serde(default)]
    structure: crate::bilanz::Quelle,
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
impl Plan {

    /// Liest das Abbild eines PLAN-Projekts. Es wird nichts geschrieben.
    pub fn lesen(bild: &Abbild, stop: &AtomicBool) -> Result<Self, String> {
        let h: Header = serde_json::from_slice(&bild.project)
            .map_err(|e| format!("Projektkopf unbekannt. {e}"))?;
        let faktor = match h.einheit.as_deref().unwrap_or("m") {
            "m" => 1.,
            "mm" => 0.001,
            _ => return Err("Unbekannte PLAN-Längeneinheit.".into()),
        };
        let n = h.levels.len();
        if !(1..=512).contains(&n) || h.book.meta.uid.trim().is_empty() {
            return Err("Projekt- oder Geschosskennung fehlt.".into());
        }
        let leer = Datum::default();
        let (aktiv, datum) = h
            .book
            .house
            .as_ref()
            .map(|b| (b.active, &b.datum))
            .unwrap_or((0, &leer));
        if aktiv >= n || datum.ground >= n {
            return Err("Unbekanntes aktives Geschoss.".into());
        }
        let ebenen: Vec<String> = (0..n)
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
        let mut formen = h.book.volumes.forms;
        let mut teile = Vec::with_capacity(bild.rows.len());
        for (token, row) in &bild.rows {
            if stop.load(Ordering::Relaxed) {
                return Err("Öffnen abgebrochen.".into());
            }
            let teil = serde_json::from_slice::<Teil>(&row.payload)
                .map_err(|err| format!("Objekt {token} ist unlesbar. {err}"))?;
            let mut e = teil.item;
            for v in [
                &mut e.a.x,
                &mut e.a.y,
                &mut e.b.x,
                &mut e.b.y,
                &mut e.height,
                &mut e.thick,
            ] {
                *v *= faktor;
            }
            let (kind, typ) = art(&row.class);
            if (!kind.is_empty() && kind != e.kind)
                || (kind.is_empty() && !row.class.eq_ignore_ascii_case(&e.kind))
                || row.local != e.id
                || !ids.remove(&(row.floor as usize, row.local))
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
                    .host
                    .as_ref()
                    .and_then(|k| bild.rows.get(k))
                    .ok_or_else(|| format!("Wand fehlt für {token}."))?;
                if wall.floor != row.floor || wall.class != "WALL" || wall.local != e.host {
                    return Err(format!("Widersprüchliche Wand für {token}."));
                }
            }
            let mut fach = teil.structure.meter(faktor);
            if kind == "wall" {
                if let Some(profil) = formen.remove(&e.id) {
                    if bild
                        .rows
                        .values()
                        .filter(|r| r.class == "WALL" && r.local == e.id)
                        .count()
                        != 1
                    {
                        return Err(format!("BIM-10 · Wand-ID {} mehrdeutig", e.id));
                    }
                    fach.bim = Some(profil);
                    fach.annahmen.push("BIM-10 · Wandprofil samt Öffnungen, Dicken, Neigung und Kopfanschluss manuell idealisieren".into());
                    fach.rolle = crate::bilanz::Rolle::Offen;
                    fach.kontur.clear();
                    fach.linie = None;
                    fach.bereich = None;
                    fach.bogen = None;
                    fach.bim_faktor = Some(faktor);
                }
            }
            if matches!(kind, "door" | "window") {
                fach.oeffnungs_id = Some(e.id);
            }
            if let Some(h) = e.sill {
                fach.bruestung_m = Some(h * faktor);
            }
            teile.push(Bauteil {
                token: token.clone(),
                fach,
                art: if kind.is_empty() {
                    format!("Unbekannt · {}", row.class)
                } else {
                    typ.into()
                },
                geschoss: row.floor as usize,
                a: e.a,
                b: e.b,
                dicke: e.thick,
                hoehe: e.height,
                bezug: row.host.clone(),
            })
        }
        if !ids.is_empty() {
            return Err("Der Plan enthält unaufgelöste Referenzen.".into());
        }
        let geschosse = if let Some(haus) = h.book.house {
            haus.lesen(&h.other, &ebenen, faktor, &mut teile)?
        } else {
            if h.other.iter().any(|e| e.gebaeudeteil()) {
                return Err(
                    "PLAN-Gebäudedaten für registrierte Platten oder Treppen fehlen".into(),
                );
            }
            Vec::new()
        };
        for t in &mut teile {
            let Some(v) = t.fach.bim.as_ref() else {
                continue;
            };
            if v["head"].is_null() {
                continue;
            }
            let key = &v["head"]["roof"];
            let mut treffer = h.book.volumes.bodies.iter().filter(|b| &b["id"] == key);
            let dach = match (treffer.next(), treffer.next()) {
                (Some(b), None)
                    if key.as_str().is_some_and(|s| !s.trim().is_empty())
                        && b["kind"] == "roof" =>
                {
                    b.clone()
                }
                _ => serde_json::json!({"error":"Bezugsdach fehlt oder ist nicht eindeutig"}),
            };
            t.fach.bezugsdach = Some(dach);
        }
        if let Some(id) = formen.keys().next() {
            return Err(format!("BIM-10 · Wand {id} fehlt im PLAN-Stand"));
        }
        let meta = h.book.meta;
        h.book
            .decken
            .lesen(&meta.uid, &h.other, &geschosse, faktor, &mut teile)?;
        Ok(Self {
            modell: h.modell,
            name: meta.project,
            bezug: Bezug {
                projekt_id: meta.uid,
                revision: format!("{} · Stand {}", meta.revision, bild.nummer),
                digest: bild.digest.clone(),
                beispiel: false,
            },
            ebenen,
            geschosse,
            aktiv,
            teile,
        })
    }
    pub fn anzahl(&self, typ: &str) -> usize {
        self.teile.iter().filter(|v| v.art == typ).count()
    }
    pub fn index(&self, token: &str) -> Option<usize> {
        self.teile.iter().position(|v| v.token == token)
    }
}
