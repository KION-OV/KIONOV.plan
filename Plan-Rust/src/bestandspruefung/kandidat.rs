//! Kandidaten aus den Bestandsbelegen des Laserscans.
//!
//! Gelesen wird die gespeicherte JSON-Form der Belege, nicht deren innere
//! Typen. Neue Felder und Klassen stören deshalb nicht: Was hier unbekannt
//! ist, bleibt als nicht eingeordnete Lücke sichtbar.
use super::*;
use crate::kern::Pt;
use serde_json::Value;

/// Was ein Scan über ein übernommenes Bauteil aussagt.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Scan {
    pub quelle: String,
    /// Am Scan abgelesene Maße in Millimetern, gerundet wie bei der Übernahme.
    pub werte: BTreeMap<Merkmal, f64>,
    /// Achslänge der Wand bei der Übernahme.
    pub laenge: Option<f64>,
    /// Angesetzte Wandstärke. Eine einzelne Messfläche gibt keine her.
    pub dicke: Option<f64>,
    pub offen: Vec<Offen>,
}

/// Lücke in der Messfläche, aus der kein Bauteil geworden ist.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Offen {
    pub nummer: String,
    pub klasse: Klasse,
    pub start: f64,
    pub breite: f64,
    pub hoehe: f64,
    pub bruestung: f64,
    /// Mitte der Lücke im Grundriss, falls der Beleg die Lage hergibt.
    pub mitte: Option<Pt>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Klasse {
    Ungeklaert,
    Verdeckt,
    /// Fenster oder Tür laut Beleg, aber ohne zugehöriges Bauteil.
    OhneBauteil(&'static str),
    Unbekannt(String),
}
impl Klasse {
    fn lesen(v: &Value) -> Self {
        match v.as_str() {
            Some("Open") => Self::Ungeklaert,
            Some("Blocked") => Self::Verdeckt,
            Some("Window") => Self::OhneBauteil("Fenster"),
            Some("Door") => Self::OhneBauteil("Tür"),
            Some(s) => Self::Unbekannt(s.chars().take(40).collect()),
            None => Self::Unbekannt("ohne lesbare Angabe".into()),
        }
    }
    pub fn text(&self) -> String {
        match self {
            Self::Ungeklaert => "noch keiner Klasse zugeordnet".into(),
            Self::Verdeckt => "bei der Aufnahme verdeckt".into(),
            Self::OhneBauteil(s) => format!("als {s} markiert, aber ohne Bauteil im Modell"),
            Self::Unbekannt(s) => format!("Klasse „{s}“ ist hier nicht bekannt"),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Scans {
    pub teile: BTreeMap<u32, Scan>,
    pub hinweise: Vec<String>,
}

pub(super) fn aus_projekt(d: &Doc, b: &Book) -> Scans {
    if b.stock.is_empty() {
        return Scans::default();
    }
    match serde_json::to_value(&b.stock) {
        Ok(v) => aus_json(d, b, &v),
        Err(_) => Scans {
            hinweise: vec!["Die Bestandsbelege des Laserscans sind nicht lesbar.".into()],
            ..Default::default()
        },
    }
}

fn wert(v: &Value) -> Option<f64> {
    v.as_f64().filter(|x| x.is_finite())
}
fn nummer(v: &Value) -> Option<usize> {
    v.as_u64().and_then(|n| usize::try_from(n).ok())
}
/// Auf ganze Millimeter, wie es die Übernahme aus dem Scan macht.
fn mm(m: f64) -> f64 {
    (m * 1000.).round()
}
/// Punkt als `[x, y]` oder `{"x":…,"y":…}`.
fn punkt(v: &Value) -> Option<Pt> {
    let [x, y] = if v.is_array() {
        [&v[0], &v[1]]
    } else {
        [&v["x"], &v["y"]]
    };
    Some(Pt::new(wert(x)?, wert(y)?))
}

/// Liest eine Liste von Bestandsbelegen. Ein Bauteil zählt nur, wenn seine
/// dauerhafte Kennung im Projekt noch gilt.
pub(super) fn aus_json(d: &Doc, b: &Book, belege: &Value) -> Scans {
    let mut out = Scans::default();
    for s in belege
        .as_array()
        .into_iter()
        .flatten()
        .map(|v| &v["snapshot"])
    {
        let scan = &s["basis"]["scan"]["hash"];
        let quelle = scan.as_str().map_or_else(
            || "Laserscan".to_owned(),
            |h| format!("Laserscan {}", h.chars().take(8).collect::<String>()),
        );
        let massstab = wert(&s["recipe"]["transform"]["scale"]).unwrap_or(1.);
        let teile: &[Value] = s["items"].as_array().map_or(&[], Vec::as_slice);
        for r in teile {
            let (Some(raum), Some(wand)) = (nummer(&r["room"]), nummer(&r["wall"])) else {
                continue;
            };
            let Some(item) = lebend(d, b, r) else {
                continue;
            };
            let flaeche = &s["basis"]["rooms"][raum]["walls"][wand];
            let rezept = &s["recipe"]["rooms"][raum]["walls"][wand];
            let mut neu = Scan {
                quelle: quelle.clone(),
                ..Default::default()
            };
            if item.kind == Kind::Wall {
                if let Some(h) = wert(&s["basis"]["rooms"][raum]["height"]) {
                    neu.werte.insert(Merkmal::Hoehe, mm(h));
                }
                let achse = punkt(&r["item"]["a"]).zip(punkt(&r["item"]["b"]));
                neu.laenge = achse.map(|(a, z)| a.dist(z) * 1000.);
                neu.dicke = wert(&r["item"]["thick"]).map(|t| t * 1000.);
                for (k, c) in rezept["cuts"].as_array().into_iter().flatten().enumerate() {
                    let uebernommen = teile.iter().any(|t| {
                        nummer(&t["room"]) == Some(raum)
                            && nummer(&t["wall"]) == Some(wand)
                            && nummer(&t["cut"]) == Some(k)
                    });
                    if !uebernommen {
                        neu.offen.push(offen(s, raum, wand, k, c, achse));
                    }
                }
            } else if let Some(c) = nummer(&r["cut"]).map(|k| &rezept["cuts"][k]) {
                if let Klasse::Unbekannt(_) = Klasse::lesen(&c["label"]) {
                    out.hinweise.push(format!(
                        "{} · {}. Das Bauteil wird nach seiner Art im Modell geprüft.",
                        bauteil(item),
                        Klasse::lesen(&c["label"]).text()
                    ));
                }
                if let Some(g) = nummer(&c["source"]).map(|q| &flaeche["gaps"][q]) {
                    oeffnung(&mut neu, item.kind, g, massstab);
                }
            }
            out.teile.insert(item.id, neu);
        }
    }
    out
}

fn lebend<'a>(d: &'a Doc, b: &'a Book, r: &Value) -> Option<&'a Item> {
    let id = u32::try_from(r["item"]["id"].as_u64()?).ok()?;
    let kennung = r["key"].as_str()?;
    if b.identity.key(&format!("item/{id}")) != kennung {
        return None;
    }
    find(b.plan(d, id), id)
}

fn oeffnung(s: &mut Scan, kind: Kind, g: &Value, massstab: f64) {
    if let (Some(a), Some(z)) = (wert(&g["start"]), wert(&g["end"])) {
        s.werte.insert(Merkmal::Breite, mm((z - a) * massstab));
    }
    if let (Some(unten), Some(oben)) = (wert(&g["sill"]), wert(&g["head"])) {
        if kind == Kind::Door {
            // Eine Tür reicht in der Übernahme immer bis zum Boden.
            s.werte.insert(Merkmal::Hoehe, mm(oben - unten) + mm(unten));
        } else {
            s.werte.insert(Merkmal::Hoehe, mm(oben - unten));
            s.werte.insert(Merkmal::Bruestung, mm(unten));
        }
    }
}

fn offen(
    s: &Value,
    raum: usize,
    wand: usize,
    k: usize,
    c: &Value,
    achse: Option<(Pt, Pt)>,
) -> Offen {
    let m = |f: &str| wert(&c[f]).unwrap_or(0.);
    Offen {
        nummer: format!("{}.{}.{}", raum + 1, wand + 1, k + 1),
        klasse: Klasse::lesen(&c["label"]),
        start: m("start") * 1000.,
        breite: m("width") * 1000.,
        hoehe: m("height") * 1000.,
        bruestung: m("sill") * 1000.,
        mitte: achse.and_then(|(a, z)| {
            let l = a.dist(z);
            let t = &s["recipe"]["transform"];
            let scan = punkt(&s["basis"]["rooms"][raum]["walls"][wand]["a"])?;
            let versatz = punkt(&s["recipe"]["rooms"][raum]["walls"][wand]["offset"])?;
            let v = scan - punkt(&t["origin"])?;
            let (sin, cos) = wert(&t["angle"])?.to_radians().sin_cos();
            let ecke = punkt(&t["at"])?
                + Pt::new(v.x * cos - v.y * sin, -v.x * sin - v.y * cos) * wert(&t["scale"])?
                + versatz;
            (l > 1e-6)
                .then(|| ecke + (z - a) * ((m("start") + m("width") * 0.5) / l))
                .filter(|p| p.x.is_finite() && p.y.is_finite())
        }),
    }
}
