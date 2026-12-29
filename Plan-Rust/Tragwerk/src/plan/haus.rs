//! PLAN Format 2. Die Geschossplatten gehören zum Projektkopf. Die
//! Objekttabelle enthält nur Zeichnungselemente und bestimmt die Revisionskette.
use super::{Bauteil, Datum, Pt};
use crate::bilanz::{Quelle, Rolle};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Deserialize)]
pub(super) struct Eintrag {
    pub(super) slot: String,
    pub(super) kind: String,
    pub(super) token: String,
}
impl Eintrag {
    pub fn gebaeudeteil(&self) -> bool {
        // Registrierte Schichtdecken werden separat in bim::Decken::lesen
        // geprüft. Sie sind keine fehlenden Geschossplatten des Hauses.
        matches!(self.kind.as_str(), "SLAB" | "STAIR" | "ROOF" | "COVERING")
            && !(self.kind == "SLAB" && self.slot.starts_with("decke/"))
    }
}
#[derive(Deserialize)]
pub(super) struct Haus {
    pub active: usize,
    #[serde(default)]
    pub datum: Datum,
    levels: Vec<Ebene>,
    roof: Platte,
    #[serde(default)]
    stairs: Vec<Treppe>,
}
#[derive(Deserialize)]
struct Ebene {
    clear: f64,
    plate: Platte,
}
#[derive(Deserialize)]
struct Platte {
    outline: Vec<Pt>,
    slab: f64,
    finish: f64,
    #[serde(default)]
    top: Option<f64>,
    #[serde(default)]
    screed: Option<f64>,
    /// STR-11 · Holzbalkendecke. `slab` ist dann die Summe der Balkenlage.
    #[serde(default)]
    holz: Option<serde_json::Value>,
}
#[derive(Deserialize)]
struct Treppe {
    lower: usize,
    /// BIM-27 · Nummer im Geschosspaar. Die erste Treppe hat keine.
    #[serde(default)]
    nr: u32,
    start: Pt,
    end: Pt,
    width: f64,
    rises: usize,
    covered: usize,
    margin: f64,
    /// STR-11 · Fehlt bei geraden Treppen.
    #[serde(default)]
    art: Option<Treppenart>,
}
#[derive(Deserialize, Default)]
#[serde(default)]
struct Treppenart {
    form: Option<String>,
    ziel: Option<serde_json::Value>,
}
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)] // STR-13: Deserialize
pub struct Geschoss {
    pub kennung: String,
    pub ffb: f64,
    pub licht: f64,
    pub aufbau: f64,
    #[serde(skip)]
    pub bodenlagen: Option<[f64; 3]>,
    pub platte: String,
    pub mitte: f64,
    pub oben: f64,
    pub dachgruppe: Option<String>,
}
type R<T> = Result<T, String>;
impl Treppe {
    /// Schlüssel wie `treppe::Kennung::schluessel` in PLAN.
    fn slot(&self) -> String {
        match self.nr {
            0 => format!("stair/{}", self.lower),
            n => format!("stair/{}/{n}", self.lower),
        }
    }
    /// Gewendelte Treppen, Podesttreppen und Treppen auf ein Teilgeschoss
    /// öffnen die Decke anders als der gerade Lauf.
    fn sonderform(&self) -> bool {
        self.art.as_ref().is_some_and(|a| {
            a.ziel.is_some() || a.form.as_deref().is_some_and(|form| form != "Gerade")
        })
    }
    // PLAN treppe::Stair::hole. Der abgedeckte Teil liegt vor der Öffnung.
    fn loch(&self, z: f64, f: f64) -> R<Vec<[f64; 3]>> {
        let (dx, dy) = (self.end.x - self.start.x, self.end.y - self.start.y);
        let l = dx.hypot(dy);
        if !(3..=48).contains(&self.rises)
            || self.covered > self.rises - 2
            || !(0.4..=4.).contains(&(self.width * f))
            || !(0.0..=0.4).contains(&(self.margin * f))
            || !(0.5..=24.).contains(&(l * f))
            || dx.abs().min(dy.abs()) * f > 1e-8
        {
            return Err("Ungültige PLAN-Treppenöffnung".into());
        }
        let t = self.covered as f64 / (self.rises - 1) as f64;
        let s = (self.width / 2. + self.margin) / l;
        let (ax, ay) = (
            (self.start.x + dx * t + dy * s) * f,
            (self.start.y + dy * t - dx * s) * f,
        );
        let (bx, by) = ((self.end.x - dy * s) * f, (self.end.y + dx * s) * f);
        Ok(vec![
            [ax.min(bx), ay.min(by), z],
            [ax.max(bx), ay.min(by), z],
            [ax.max(bx), ay.max(by), z],
            [ax.min(bx), ay.max(by), z],
        ])
    }
}
impl Haus {
    pub fn lesen(
        &self,
        other: &[Eintrag],
        namen: &[String],
        f: f64,
        teile: &mut Vec<Bauteil>,
    ) -> R<Vec<Geschoss>> {
        let n = namen.len();
        if self.levels.len() != n
            || namen
                .iter()
                .map(|s| s.to_lowercase())
                .collect::<BTreeSet<_>>()
                .len()
                != n
            || namen.iter().any(|s| s.trim().is_empty())
        {
            return Err(
                "PLAN-Geschosse und Zeichnungsebenen stimmen nicht eindeutig überein".into(),
            );
        }
        if teile
            .iter()
            .any(|t| matches!(t.art.as_str(), "Decke" | "Dach"))
        {
            return Err("Platten sowohl im PLAN-Projektkopf als auch in den Zeichnungszeilen. Zuordnung vor Import bereinigen.".into());
        }
        let mut slots = BTreeMap::new();
        let mut ids: BTreeSet<_> = teile.iter().map(|t| t.token.clone()).collect();
        for e in other {
            if e.token.trim().is_empty()
                || !ids.insert(e.token.clone())
                || slots.insert(e.slot.as_str(), e).is_some()
            {
                return Err(format!(
                    "Doppelte oder fehlende PLAN-Kennung bei {}",
                    e.slot
                ));
            }
        }
        let id = |slot: &str, typ: &str| -> R<String> {
            slots
                .get(slot)
                .filter(|e| e.kind == typ)
                .map(|e| e.token.clone())
                .ok_or_else(|| {
                    format!("PLAN-Objektbezug {slot} ({typ}) fehlt oder ist widersprüchlich")
                })
        };
        if self.stairs.iter().any(|t| t.lower >= n - 1)
            || self
                .stairs
                .iter()
                .map(|t| (t.lower, t.nr))
                .collect::<BTreeSet<_>>()
                .len()
                != self.stairs.len()
        {
            return Err("Ungültige Treppenzuordnung".into());
        }
        if self
            .levels
            .iter()
            .any(|e| !(0.5..=100.).contains(&(e.clear * f)))
            || self.datum.offset.abs() * f > 10000.
        {
            return Err("Lichte Höhe oder Höhenbezug ungültig".into());
        }
        let g = self.datum.ground;
        let z = |i: usize| {
            let dz: f64 = (i.min(g)..i.max(g))
                .map(|j| {
                    let p = &self.levels[j + 1].plate;
                    self.levels[j].clear + (p.slab + p.finish)
                })
                .sum();
            (self.datum.offset + if i >= g { dz } else { -dz }) * f
        };
        let pt = |p: Pt| Pt {
            x: p.x * f,
            y: p.y * f,
        };
        let mut geschosse: Vec<Geschoss> = Vec::new();
        for i in 0..=n {
            let dach = i == n;
            let ix = i.min(n - 1);
            let stufe = &self.levels[ix];
            let (platte, slot, art) = if dach {
                (&self.roof, "roof-slab".to_string(), "Dach")
            } else {
                (
                    &stufe.plate,
                    format!("slab/{i}"),
                    if i == 0 { "Gründung" } else { "Decke" },
                )
            };
            let token = id(&slot, "SLAB")?;
            let dicke = platte.slab * f;
            // PLAN begrenzt Holzbalkendecken über die Balkenlage.
            let grenze = if platte.holz.is_some() { 1.5 } else { 0.35 };
            if !(0.12..=grenze).contains(&dicke)
                || platte.finish < 0.
                || dach && platte.finish != 0.
                || platte.outline.len() < 3
                || platte
                    .outline
                    .iter()
                    .any(|p| p.x.abs().max(p.y.abs()) * f > 100000.)
            {
                return Err(format!(
                    "{token} · PLAN-Plattendicke, Aufbau oder Kontur ungültig"
                ));
            }
            let unten = if dach {
                z(ix) + stufe.clear * f
            } else {
                z(ix) - (platte.slab + platte.finish) * f
            };
            let mitte = unten + dicke / 2.;
            let mut fach = Quelle {
                bereich: Some([unten, unten + dicke]),
                kontur: platte
                    .outline
                    .iter()
                    .map(|p| [p.x * f, p.y * f, mitte])
                    .collect(),
                ..Default::default()
            };
            if platte.holz.is_some() {
                fach.annahmen.push("Holzbalkendecke · Dicke umfasst Balken, Beplankung und Untersicht, Balkenlage im Tragwerk einzeln anlegen".into());
            }
            if let Some(letztes) = geschosse.last_mut() {
                letztes.oben = mitte;
            }
            if !dach {
                geschosse.push(Geschoss {
                    kennung: id(&format!("storey/{i}"), "BUILDINGSTOREY")?,
                    ffb: z(i),
                    licht: stufe.clear * f,
                    aufbau: platte.finish * f,
                    // Wie PLAN Plate::spec, aber ohne Rundung und ohne Ergänzung
                    // fehlender Angaben alter Quelldateien.
                    bodenlagen: platte.top.zip(platte.screed).and_then(|(oben, estrich)| {
                        let rest = platte.finish - oben - estrich;
                        (oben >= 0. && estrich >= 0. && rest * f >= -1e-8).then_some([
                            oben * f,
                            estrich * f,
                            rest.max(0.) * f,
                        ])
                    }),
                    platte: token.clone(),
                    mitte,
                    oben: mitte,
                    dachgruppe: if i == n - 1 {
                        Some(id("roof", "ROOF")?)
                    } else {
                        None
                    },
                });
                for t in self.stairs.iter().filter(|t| t.lower + 1 == i) {
                    let mut lauf = Quelle::default();
                    if t.sonderform() {
                        fach.annahmen.push("Treppenöffnung der gewendelten, abgewinkelten oder am Teilgeschoss endenden Treppe noch nicht abgezogen · Kontur einzeln festlegen".into());
                        lauf.annahmen.push(
                            "Treppenform abweichend vom geraden Einfeldlauf · Lasten und Auflager einzeln festlegen".into(),
                        );
                    } else {
                        fach.aussparungen.push(t.loch(mitte, f)?);
                    }
                    teile.push(Bauteil {
                        token: id(&t.slot(), "STAIR")?,
                        art: "Treppe".into(),
                        geschoss: t.lower,
                        a: pt(t.start),
                        b: pt(t.end),
                        dicke: t.width * f,
                        hoehe: z(i) - z(t.lower),
                        bezug: Some(token.clone()),
                        fach: lauf,
                    });
                }
                if platte.finish > 0. {
                    teile.push(Bauteil {
                        token: id(&format!("floor/{i}"), "COVERING")?,
                        art: "Bodenaufbau".into(),
                        geschoss: i,
                        a: pt(platte.outline[0]),
                        b: pt(platte.outline[1]),
                        dicke: platte.finish * f,
                        hoehe: 0.,
                        bezug: Some(token.clone()),
                        fach: Quelle {
                            rolle: Rolle::Nichttragend,
                            ..Default::default()
                        },
                    });
                }
            }
            teile.push(Bauteil {
                token,
                art: art.into(),
                geschoss: ix,
                a: pt(platte.outline[0]),
                b: pt(platte.outline[1]),
                dicke,
                hoehe: 0.,
                bezug: None,
                fach,
            });
        }
        let uebernommen: BTreeSet<_> = teile.iter().map(|t| t.token.as_str()).collect();
        if let Some(e) = other.iter().find(|e| {
            e.gebaeudeteil() && e.slot != "roof" && !uebernommen.contains(e.token.as_str())
        }) {
            return Err(format!("{} · keine Zuordnung im Gebäude", e.token));
        }
        Ok(geschosse)
    }
}
