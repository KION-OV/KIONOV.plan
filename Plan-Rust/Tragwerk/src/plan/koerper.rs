//! STR-11 · Freie Baukörper, Dachflächen, Teilgeschosse und Lufträume aus dem
//! Projektkopf. Alle Flächen sind Rohbauteile mit Mittelfläche und Dicke. Ihre
//! Tragfunktion bleibt offen, bis ein Ansatz oder ein Beleg vorliegt.
use super::{
    flaechen::{self, Gerade, Oeffnungslage},
    uebergabe::Meldung,
    Bauteil, Lage, Pt,
};
use crate::{bilanz::Quelle, fem::Punkt};
use serde::Deserialize;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

pub(super) const PLATTE: &str = "Freie Platte";
pub(super) const DACH: &str = "Dachfläche";
pub(super) const KELLERWAND: &str = "Kellerwand";

#[derive(Deserialize)]
struct Schnitt {
    #[serde(default)]
    form: Vec<Pt>,
    lo: Pt,
    hi: Pt,
}
#[derive(Deserialize)]
struct Koerper {
    #[serde(default)]
    label: String,
    kind: String,
    #[serde(default)]
    level: Option<String>,
    z: f64,
    depth: f64,
    ring: Vec<Pt>,
    #[serde(default)]
    cuts: Vec<Schnitt>,
    #[serde(default)]
    pitch: f64,
    #[serde(default)]
    angle: f64,
    #[serde(default)]
    ridge: f64,
    #[serde(default)]
    clear: f64,
    #[serde(default)]
    wall: f64,
    #[serde(default)]
    gable: Option<f64>,
}
#[derive(Default, Deserialize)]
struct Teilebenen {
    #[serde(default)]
    teile: BTreeMap<u32, Teilgeschoss>,
    #[serde(default)]
    bereiche: BTreeMap<u32, Bereich>,
}
#[derive(Deserialize)]
struct Teilgeschoss {
    #[serde(default)]
    name: String,
    #[serde(default)]
    decke: Option<u32>,
}
#[derive(Deserialize)]
struct Bereich {
    #[serde(default)]
    art: String,
    ebene: usize,
    bis: usize,
    kontur: Vec<Pt>,
}
fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key].as_str().unwrap_or_default()
}
fn oder<'a>(s: &'a str, sonst: &'a str) -> &'a str {
    if s.trim().is_empty() {
        sonst
    } else {
        s.trim()
    }
}
fn hoch(r: &[Pt], z: impl Fn(Pt) -> f64) -> Vec<Punkt> {
    r.iter().map(|&p| [p.x, p.y, z(p)]).collect()
}
fn grundriss(r: &[Punkt]) -> Vec<Pt> {
    r.iter().map(|p| Pt { x: p[0], y: p[1] }).collect()
}
/// Öffnungen in eine Fläche übernehmen. Am Rand folgt die Kontur dem Ausschnitt.
/// Zerfällt die Fläche oder bleibt nichts übrig, steht das als offener Punkt am
/// Bauteil, denn eine Kennung trägt genau eine zusammenhängende Fläche.
fn oeffnen(
    fach: &mut Quelle,
    ring: &mut Vec<Pt>,
    vorhanden: &mut Vec<Vec<Pt>>,
    loch: Vec<Pt>,
    name: &str,
    z: impl Fn(Pt) -> f64,
) {
    match flaechen::lage(ring, vorhanden, &loch) {
        Oeffnungslage::Innen => {
            fach.aussparungen.push(hoch(&loch, z));
            vorhanden.push(loch);
        }
        Oeffnungslage::Ausserhalb => {}
        Oeffnungslage::Rand => {
            let grund = match flaechen::abziehen(ring, vorhanden, &loch) {
                Ok(mut v) if v.len() == 1 => {
                    (*ring, *vorhanden) = v.remove(0);
                    fach.kontur = hoch(ring, &z);
                    fach.aussparungen = vorhanden.iter().map(|l| hoch(l, &z)).collect();
                    return;
                }
                Ok(v) if v.is_empty() => "nimmt die ganze Fläche ein".to_owned(),
                Ok(v) => format!("teilt die Fläche in {} Stücke", v.len()),
                Err(e) => format!("lässt sich nicht abziehen. {e}"),
            };
            fach.annahmen.push(format!(
                "{name} {grund} · noch nicht abgezogen, Kontur einzeln festlegen"
            ));
        }
    }
}
struct Rahmen<'a> {
    kennung: &'a str,
    bezug: &'a str,
    titel: &'a str,
    geschoss: usize,
}
impl Rahmen<'_> {
    fn teil(&self, token: String, art: &str, ring: &[Pt], dicke: f64, fach: Quelle) -> Bauteil {
        Bauteil {
            token,
            art: art.into(),
            geschoss: self.geschoss,
            a: ring[0],
            b: ring[1],
            dicke,
            hoehe: 0.,
            bezug: None,
            fach: Quelle {
                kennung: Some(self.bezug.into()),
                titel: Some(self.titel.into()),
                ..fach
            },
        }
    }
}
impl Koerper {
    fn ableiten(&self, r: &Rahmen, bezug_z: f64, f: f64) -> Result<Vec<Bauteil>, String> {
        let ring: Vec<Pt> = self.ring.iter().map(|p| p.mal(f)).collect();
        let (z, dicke) = (bezug_z + self.z * f, self.depth * f);
        if !(3..=1500).contains(&ring.len())
            || !(0.01..=10.).contains(&dicke)
            || !(z.abs() <= 1e5)
            || ring.iter().any(|p| !(p.x.abs().max(p.y.abs()) <= 1e5))
        {
            return Err("Kontur, Dicke oder Höhenlage ungültig".into());
        }
        crate::polygon::pruefe_ring_xy(&hoch(&ring, |_| 0.))?;
        let schnitte: Vec<Vec<Pt>> = self
            .cuts
            .iter()
            .map(|c| {
                if !c.form.is_empty() {
                    return c.form.iter().map(|q| q.mal(f)).collect();
                }
                let (a, b) = (c.lo.mal(f), c.hi.mal(f));
                vec![a, Pt { x: b.x, y: a.y }, b, Pt { x: a.x, y: b.y }]
            })
            .collect();
        for loch in &schnitte {
            crate::polygon::pruefe_ring_xy(&hoch(loch, |_| 0.))?;
        }
        match self.kind.as_str() {
            "slab" => Ok(vec![self.platte(r, &ring, &schnitte, z, dicke)]),
            "roof" => self.dach(r, &ring, &schnitte, z, dicke),
            "basement" => self.keller(r, &ring, &schnitte, z, dicke, f),
            k => Err(format!("Baukörperart „{k}“ im Tragwerk nicht bekannt")),
        }
    }
    /// z ist die Oberseite der Platte.
    fn platte(&self, r: &Rahmen, ring: &[Pt], cuts: &[Vec<Pt>], z: f64, dicke: f64) -> Bauteil {
        let mitte = z - dicke / 2.;
        let mut fach = Quelle {
            bereich: Some([z - dicke, z]),
            kontur: hoch(ring, |_| mitte),
            ..Default::default()
        };
        let (mut rand, mut da) = (ring.to_vec(), vec![]);
        for c in cuts {
            oeffnen(&mut fach, &mut rand, &mut da, c.clone(), "Öffnung", |_| {
                mitte
            });
        }
        r.teil(r.kennung.into(), PLATTE, &rand, dicke, fach)
    }
    /// Wie PLAN `baukoerper::geometrie::Ridge`: z ist die untere Traufe an der
    /// Oberseite, die Dicke gilt senkrecht zur Dachfläche.
    fn dach(
        &self,
        r: &Rahmen,
        ring: &[Pt],
        cuts: &[Vec<Pt>],
        z: f64,
        dicke: f64,
    ) -> Result<Vec<Bauteil>, String> {
        if !(0.0..=80.).contains(&self.pitch)
            || !(0.0..=1.).contains(&self.ridge)
            || !self.angle.is_finite()
        {
            return Err("Dachneigung, Firstlage oder Richtung ungültig".into());
        }
        let (s, c) = self.angle.to_radians().sin_cos();
        let n = Pt { x: -s, y: c };
        let null = Gerade { n, c: 0. };
        let (lo, hi) = ring
            .iter()
            .map(|&p| null.abstand(p))
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), d| {
                (a.min(d), b.max(d))
            });
        let first = Gerade {
            n,
            c: lo + (hi - lo) * self.ridge,
        };
        let neigung = self.pitch.to_radians();
        let k = neigung.tan();
        let tiefe = dicke / neigung.cos();
        let oben = z + k * (first.c - lo).max(hi - first.c);
        let stuecke = first.teilen(ring)?;
        if stuecke.is_empty() {
            return Err("Dachkontur ohne Fläche".into());
        }
        let mehrere = stuecke.len() > 1;
        let mut aus = vec![];
        for (i, stueck) in stuecke.iter().enumerate() {
            let hoehe = |p: Pt| oben - tiefe / 2. - k * first.abstand(p).abs();
            let mut fach = Quelle {
                kontur: hoch(stueck, hoehe),
                ..Default::default()
            };
            let (mut rand, mut da) = (stueck.clone(), vec![]);
            for c in cuts {
                oeffnen(
                    &mut fach,
                    &mut rand,
                    &mut da,
                    c.clone(),
                    "Dachöffnung",
                    hoehe,
                );
            }
            let (u, o) = fach
                .kontur
                .iter()
                .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), p| {
                    (a.min(p[2]), b.max(p[2]))
                });
            fach.bereich = Some([u - tiefe / 2., o + tiefe / 2.]);
            let token = if mehrere {
                format!("{}/{}", r.kennung, i + 1)
            } else {
                r.kennung.into()
            };
            let mut t = r.teil(token, DACH, &rand, dicke, fach);
            if mehrere {
                t.fach.titel = Some(format!("{} · Fläche {}", r.titel, i + 1));
            }
            aus.push(t);
        }
        Ok(aus)
    }
    /// Kellerkasten: Sohle unter z, Wände von z bis z + lichte Höhe.
    fn keller(
        &self,
        r: &Rahmen,
        ring: &[Pt],
        cuts: &[Vec<Pt>],
        z: f64,
        dicke: f64,
        f: f64,
    ) -> Result<Vec<Bauteil>, String> {
        let (wand, licht) = (self.wall * f, self.clear * f);
        if !(0.01..=5.).contains(&wand) || !(0.1..=100.).contains(&licht) {
            return Err("Wanddicke oder lichte Höhe des Kellers ungültig".into());
        }
        let achse = flaechen::einwaerts(ring, wand / 2.)?;
        let mut sohle = self.platte(r, ring, cuts, z, dicke);
        sohle.fach.titel = Some(format!("{} · Sohle", r.titel));
        let mitte = z - dicke / 2.;
        let mut aus = vec![sohle];
        for (i, (a, b)) in flaechen::kanten(&achse).enumerate() {
            let fach = Quelle {
                bereich: Some([z, z + licht]),
                kontur: vec![
                    [a.x, a.y, mitte],
                    [b.x, b.y, mitte],
                    [b.x, b.y, z + licht],
                    [a.x, a.y, z + licht],
                ],
                ..Default::default()
            };
            let token = format!("{}/wand/{}", r.kennung, i + 1);
            let mut t = r.teil(token, KELLERWAND, &[a, b], wand, fach);
            t.hoehe = licht;
            t.fach.titel = Some(format!("{} · Wand {}", r.titel, i + 1));
            aus.push(t);
        }
        Ok(aus)
    }
}
/// Freie Baukörper samt BIM-13-Dächern.
pub(super) fn lesen(
    bodies: &[Value],
    fit: &Value,
    l: &Lage,
    teile: &mut Vec<Bauteil>,
    melden: &mut Vec<Meldung>,
) {
    let leer = vec![];
    let daecher = fit["daecher"].as_array().unwrap_or(&leer);
    let flaechen_von = |d: &Value| -> Vec<String> {
        d["flaechen"].as_array().map_or(vec![], |v| {
            v.iter()
                .filter_map(|x| x.as_str().map(String::from))
                .collect()
        })
    };
    let mut gelesen = BTreeSet::new();
    for (i, v) in bodies.iter().enumerate() {
        let id = text(v, "id");
        let kennung = if id.trim().is_empty() {
            format!("koerper/ohne-kennung-{}", i + 1)
        } else {
            format!("koerper/{id}")
        };
        let label = oder(text(v, "label"), &kennung).to_owned();
        let dach = daecher
            .iter()
            .find(|d| flaechen_von(d).iter().any(|x| x == id));
        let bezug = dach.map_or(kennung.clone(), |d| format!("dach/{}", text(d, "id")));
        if id.trim().is_empty() || !gelesen.insert(id.to_owned()) {
            melden.push(Meldung::neu(
                kennung,
                label,
                "Kennung fehlt oder ist doppelt vergeben",
            ));
            continue;
        }
        let ergebnis = Koerper::deserialize(v)
            .map_err(|e| format!("Angaben unlesbar. {e}"))
            .and_then(|k| {
                let (geschoss, z) = l.bezug(k.level.as_deref())?;
                let r = Rahmen {
                    kennung: &kennung,
                    bezug: &bezug,
                    titel: &label,
                    geschoss,
                };
                Ok((k.ableiten(&r, z, l.f)?, k))
            });
        match ergebnis {
            Ok((mut neu, k)) => {
                doppelt(&mut neu, teile);
                teile.extend(neu);
                if k.gable.is_some() {
                    melden.push(Meldung::neu(
                        &kennung,
                        format!("Giebelwand · {}", oder(&k.label, &label)),
                        "Dachabschluss zwischen Platte und Dachfläche wird nicht als Wand übernommen. Wand und Last einzeln anlegen.",
                    ));
                }
            }
            Err(grund) => melden.push(Meldung::neu(kennung, label, grund)),
        }
    }
    for d in daecher {
        let kennung = format!("dach/{}", text(d, "id"));
        let name = oder(text(d, "name"), &kennung).to_owned();
        let soll = flaechen_von(d);
        if soll.is_empty() || soll.iter().any(|x| !gelesen.contains(x)) {
            melden.push(Meldung::neu(
                &kennung,
                &name,
                "Dachflächen fehlen ganz oder teilweise im Modell",
            ));
        }
        for g in d["gauben"].as_array().unwrap_or(&leer) {
            melden.push(Meldung::neu(
                format!("{kennung}/gaube/{}", text(g, "id")),
                format!("Gaube · {name}"),
                "Gaubenwände und Gaubendach haben keine Entsprechung im Tragwerk. Die Öffnung in der Dachfläche ist berücksichtigt.",
            ));
        }
    }
    for (key, titel, grund) in [
        (
            "landing",
            "Podest zwischen Kellerlauf und Obergeschosslauf",
            "Podest hat keine Entsprechung im Tragwerk. Auflager und Last einzeln anlegen.",
        ),
        (
            "attic",
            "Ausbau im Dachraum",
            "Gaube und Dachausbau haben keine Entsprechung im Tragwerk.",
        ),
    ] {
        if !fit[key].is_null() {
            melden.push(Meldung::neu(format!("ausbau/{key}"), titel, grund));
        }
    }
}
/// Eine freie Platte, die mit einer vorhandenen Platte in Grundriss und Höhe
/// zusammenfällt, würde Steifigkeit und Gewicht doppelt ansetzen.
fn doppelt(neu: &mut [Bauteil], teile: &[Bauteil]) {
    for t in neu.iter_mut().filter(|t| t.art == PLATTE) {
        let Some([a, b]) = t.fach.bereich else {
            continue;
        };
        let ring = grundriss(&t.fach.kontur);
        let mut treffer = vec![];
        for v in teile
            .iter()
            .filter(|v| matches!(v.art.as_str(), "Gründung" | "Decke" | "Dach" | PLATTE))
        {
            let hoehe = v
                .fach
                .bereich
                .is_some_and(|[u, o]| u < b - 1e-6 && o > a + 1e-6);
            if hoehe
                && !v.fach.kontur.is_empty()
                && !flaechen::getrennt(&ring, &grundriss(&v.fach.kontur))
            {
                treffer.push(format!(
                    "Überschneidung mit {} · Doppelansatz ausschließen, ggf. als ersetzt zuordnen",
                    v.titel()
                ));
            }
        }
        t.fach.annahmen.extend(treffer);
    }
}
/// Lufträume und Rücksprünge öffnen die Geschossplatten darüber. Mehrschichtige
/// Decken führen ihre Ausschnitte in PLAN selbst.
pub(super) fn teilebenen(v: Value, l: &Lage, teile: &mut [Bauteil], melden: &mut Vec<Meldung>) {
    if v.is_null() {
        return;
    }
    let t = match serde_json::from_value::<Teilebenen>(v) {
        Ok(t) => t,
        Err(e) => {
            melden.push(Meldung::neu(
                "teilebenen",
                "Teilgeschosse und Lufträume",
                format!("Angaben unlesbar. {e}"),
            ));
            return;
        }
    };
    for (id, g) in &t.teile {
        let titel = if g.name.trim().is_empty() {
            format!("Teilgeschoss TG-{id:02}")
        } else {
            format!("Teilgeschoss TG-{id:02} · {}", g.name.trim())
        };
        let boden = g.decke.map(|d| format!("decke/{d}"));
        match teile
            .iter_mut()
            .find(|t| boden.as_deref().is_some_and(|b| t.kennung() == b))
        {
            Some(b) => {
                b.fach.titel = Some(format!("{} · {titel}", b.titel()));
            }
            None => melden.push(Meldung::neu(
                format!("teilgeschoss/{id}"),
                titel,
                "Keine Decke als Boden zugeordnet. Das Teilgeschoss hat dadurch kein Tragbauteil.",
            )),
        }
    }
    for (id, b) in &t.bereiche {
        let (name, kurz) = if b.art == "ruecksprung" {
            ("Rücksprung", 'R')
        } else {
            ("Luftraum", 'L')
        };
        let titel = format!("{name} {kurz}-{id:02}");
        if b.kontur.len() < 3 || b.bis >= l.geschosse.len() {
            melden.push(Meldung::neu(
                format!("bereich/{id}"),
                titel,
                "Kontur oder Geschossbereich ungültig. Keine Platte geöffnet.",
            ));
            continue;
        }
        let loch: Vec<Pt> = b.kontur.iter().map(|p| p.mal(l.f)).collect();
        for g in l.geschosse.iter().take(b.bis + 1).skip(b.ebene + 1) {
            let Some(t) = teile.iter_mut().find(|t| t.token == g.platte) else {
                continue;
            };
            let mut ring = grundriss(&t.fach.kontur);
            let mut da: Vec<_> = t.fach.aussparungen.iter().map(|r| grundriss(r)).collect();
            oeffnen(
                &mut t.fach,
                &mut ring,
                &mut da,
                loch.clone(),
                &titel,
                |_| g.mitte,
            );
        }
    }
}
/// Fundamente und Podesttreppen haben im Tragwerk eigene Fachmodelle ohne
/// Übernahme aus PLAN. Sie werden mit Kennung und Titel gemeldet.
pub(super) fn ohne_uebernahme(footings: &Value, turns: &[Value], melden: &mut Vec<Meldung>) {
    for (i, v) in footings["items"]
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
    {
        let art = match text(v, "form") {
            "strip" => "Streifenfundament",
            "pad" => "Einzelfundament",
            _ => "Fundament",
        };
        let nr = (i + 1).to_string();
        let id = oder(text(v, "id"), &nr);
        melden.push(Meldung::neu(
            format!("fundament/{id}"),
            format!("{art} {}", oder(text(v, "label"), id)),
            "Fundamente werden nicht übernommen. Auflager, Bettung und Gründungsnachweis im Fachmodell anlegen.",
        ));
    }
    for (i, v) in turns.iter().enumerate() {
        let nr = (i + 1).to_string();
        let id = oder(text(v, "id"), &nr);
        melden.push(Meldung::neu(
            format!("podesttreppe/{id}"),
            format!("Podesttreppe {}", oder(text(v, "label"), &nr)),
            "Läufe und Podest werden nicht übernommen. Treppenlasten und Auflager einzeln anlegen.",
        ));
    }
}
