//! LAND-12 · Übergebene Planstände und ihr Vergleich mit dem Projekt.
//!
//! Ein Stand hält Gelände, Punkte und Mengen fest und je Teil eine Prüfsumme.
//! Weicht eine Prüfsumme ab, ist der alte Plan veraltet. Die Differenzmengen
//! kommen aus beiden Geländenetzen, nicht aus der Differenz zweier Bilanzen.
use super::lagebild::Lagebild;
use super::*;
use crate::gelaende::erdarbeit::hanghaus::formen::lageplan::{Element, Unterschied};
use crate::rechnung::pruefsumme;
use serde_json::{json, Value};

pub(crate) const LAGE: &str = "Lage und Höhenbezug";
pub(crate) const GELAENDE: &str = "Gelände";
pub(crate) const GEBAEUDE: &str = "Gebäude";
pub(crate) const WEGE: &str = "Wege";
pub(crate) const LEITUNGEN: &str = "Leitungen";
pub(crate) const GARTEN: &str = "Außenanlagen";
pub(crate) const EIGENE: &str = "Eigene Schnitte und Punkte";
const TEILE: usize = 7;

/// Unterschiede unter einem halben Millimeter oder Liter sind Rundung.
const GLEICH: f64 = 0.0005;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Festpunkt {
    pub nummer: String,
    /// Ost und Nord im Lagebezug des Plans.
    pub ort: [f64; 2],
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hoehe: Option<f64>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Festmenge {
    pub schluessel: String,
    pub name: String,
    pub einheit: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub menge: Option<f64>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Stand {
    pub name: String,
    /// Tag, an dem der Stand festgehalten wurde.
    pub datum: String,
    pub lagebezug: String,
    /// Prüfsumme je Teil.
    pub teile: BTreeMap<String, String>,
    /// Geplantes Gelände, ohne Planung der Bestand.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gelaende: Option<Netz>,
    pub punkte: Vec<Festpunkt>,
    pub mengen: Vec<Festmenge>,
}

fn mm(v: f64) -> i64 {
    (v * 1000.).round() as i64
}
fn mm3(p: &[f64; 3]) -> [i64; 3] {
    p.map(mm)
}
fn ort(p: Pt) -> [i64; 2] {
    [mm(p.x), mm(p.y)]
}
/// Prüfsummen aller Teile, gerundet auf Millimeter.
fn teile(l: &Lagebild) -> BTreeMap<String, String> {
    let r = &l.rahmen;
    let netz = |n: &Netz| json!([n.punkte.iter().map(mm3).collect::<Vec<_>>(), n.dreiecke]);
    let anker = [Pt::default(), Pt::new(100., 0.)].map(|p| r.gitter(p).map(mm));
    let element = |e: &Element| match *e {
        Element::Gerade { a, b } => json!([ort(a), ort(b)]),
        Element::Bogen { a, m, b, rechts } => json!([ort(a), ort(m), ort(b), rechts]),
    };
    let wege: Vec<Value> = l
        .wege
        .iter()
        .map(|w| {
            let q: Vec<_> = w.querschnitte.iter().map(|q| [mm3(&q.achse), mm3(&q.links), mm3(&q.rechts)]).collect();
            json!([w.name, w.elemente.iter().map(element).collect::<Vec<_>>(), w.gradiente.iter().map(|g| g.map(mm)).collect::<Vec<_>>(), q])
        })
        .collect();
    let plaetze: Vec<Value> = l.stellflaechen.iter().map(|s| json!([s.name, s.ecken.iter().map(mm3).collect::<Vec<_>>()])).collect();
    let zuege: Vec<Value> = l
        .leitungen
        .iter()
        .map(|z| {
            let p: Vec<Value> = z.punkte.iter().map(|(p, k)| json!([ort(*p), k.map(|k| (mm(k.z), k.bezug))])).collect();
            json!([z.kennung, z.zustand, p])
        })
        .collect();
    let schaechte: Vec<Value> =
        l.schaechte.iter().map(|s| json!([s.kennung, s.zustand, ort(s.ort), s.deckel.map(mm), s.sohle.map(mm)])).collect();
    let garten: Vec<Value> =
        l.mengen.iter().filter(|m| m.teil == GARTEN).map(|m| json!([m.schluessel, m.name, m.menge.map(mm)])).collect();
    let schnitte: Vec<Value> = l
        .schnitte
        .iter()
        .filter(|s| !schnitt::AUTOMATISCH.contains(&s.name.as_str()))
        .map(|s| json!([s.name, ort(s.von), ort(s.bis)]))
        .collect();
    let eigene: Vec<Value> = l
        .punkte
        .iter()
        .filter(|p| p.art == absteckung::Art::Eigen)
        .map(|p| json!([p.nummer, ort(p.ort), p.hoehe.map(mm)]))
        .collect();
    [
        (LAGE, json!([r.lage, r.hoehenbezug, r.hoehen, anker, mm(l.null)])),
        (GELAENDE, json!([l.bestand.as_ref().map(netz), l.planung.as_ref().map(netz)])),
        (GEBAEUDE, json!(l.gebaeude.iter().map(|g| json!([g.ring.iter().map(|p| ort(*p)).collect::<Vec<_>>(), g.fussboden.map(mm)])).collect::<Vec<_>>())),
        (WEGE, json!([wege, plaetze])),
        (LEITUNGEN, json!([zuege, schaechte])),
        (GARTEN, json!(garten)),
        (EIGENE, json!([schnitte, eigene])),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_owned(), pruefsumme(&v)))
    .collect()
}
/// Kurze Kennung des Stands für Plan und Dateien.
pub(crate) fn kurz(l: &Lagebild) -> String {
    pruefsumme(&teile(l))[..12].to_owned()
}

impl Stand {
    pub(super) fn aus(l: &Lagebild, name: &str, datum: &str) -> R<Self> {
        l.ausgabe_pruefen()?;
        if l.punkte.is_empty() && l.bestand.is_none() {
            return Err("Es gibt weder Gelände noch Absteckpunkte zum Festhalten.".into());
        }
        Ok(Self {
            name: name.into(),
            datum: datum.into(),
            lagebezug: l.rahmen.lage.clone(),
            teile: teile(l),
            gelaende: l.gelaende().cloned(),
            punkte: l.punkte.iter().map(|p| Festpunkt { nummer: p.nummer.clone(), ort: l.rahmen.gitter(p.ort), hoehe: p.hoehe }).collect(),
            mengen: l
                .mengen
                .iter()
                .map(|m| Festmenge { schluessel: m.schluessel.clone(), name: m.name.clone(), einheit: m.einheit.clone(), menge: m.menge })
                .collect(),
        })
    }
    pub(super) fn validate(&self) -> R<()> {
        let zahl = |v: f64| v.is_finite() && v.abs() <= 1e9;
        let gut = crate::ausgabe::date_ok(&self.datum)
            && self.teile.len() <= TEILE
            && self.punkte.len() <= 5000
            && self.mengen.len() <= 5000
            && self.punkte.iter().all(|p| p.ort.iter().all(|v| zahl(*v)) && p.hoehe.is_none_or(zahl))
            && self.mengen.iter().all(|m| m.menge.is_none_or(zahl));
        if !gut {
            return Err(format!("Der Planstand „{}“ ist beschädigt.", self.name));
        }
        self.gelaende.as_ref().map_or(Ok(()), Netz::validate)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Punktaenderung {
    Neu,
    Entfallen,
    /// Verschiebung in Metern. Die Höhe fehlt, wenn sie in einem Stand offen ist.
    Bewegt { lage: f64, hoehe: Option<f64> },
}
impl Punktaenderung {
    pub(crate) fn text(&self) -> String {
        match self {
            Self::Neu => "neu".into(),
            Self::Entfallen => "entfallen".into(),
            Self::Bewegt { lage, hoehe } => {
                let z = hoehe.map_or("offen".into(), |h| format!("{}{} mm", if h > 0. { "+" } else { "" }, de(h * 1000., 1)));
                format!("Lage {} mm, Höhe {z}", de(lage * 1000., 1))
            }
        }
    }
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Mengenaenderung {
    pub name: String,
    pub einheit: String,
    pub alt: Option<f64>,
    pub neu: Option<f64>,
}
impl Mengenaenderung {
    /// Nur wenn beide Mengen bekannt sind.
    pub(crate) fn differenz(&self) -> Option<f64> {
        self.neu.zip(self.alt).map(|(n, a)| n - a)
    }
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Abgleich {
    /// Teile, die seit dem Festhalten anders sind.
    pub geaendert: Vec<&'static str>,
    pub punkte: Vec<(String, Punktaenderung)>,
    pub mengen: Vec<Mengenaenderung>,
    /// Vom alten zum neuen geplanten Gelände.
    pub gelaende: Option<Unterschied>,
    pub hinweise: Vec<String>,
}
impl Abgleich {
    /// Der festgehaltene Plan gilt noch.
    pub(crate) fn gilt(&self) -> bool {
        self.geaendert.is_empty()
    }
    pub(crate) fn text(&self) -> String {
        if self.gilt() {
            "Aktuell".into()
        } else {
            format!("Veraltet: {}", self.geaendert.join(", "))
        }
    }
}

/// Was sich seit dem Festhalten geändert hat.
pub(crate) fn vergleichen(alt: &Stand, l: &Lagebild) -> R<Abgleich> {
    let jetzt = teile(l);
    let geaendert: Vec<&'static str> =
        [LAGE, GELAENDE, GEBAEUDE, WEGE, LEITUNGEN, GARTEN, EIGENE].into_iter().filter(|k| alt.teile.get(*k) != jetzt.get(*k)).collect();
    let mut hinweise = vec![];
    let mut punkte = vec![];
    // Koordinaten zweier Bezugssysteme lassen sich nicht voneinander abziehen.
    let gleich = alt.lagebezug == l.rahmen.lage;
    if !gleich {
        hinweise.push(format!("Der alte Plan gilt für {}, der neue für {}. Punkte sind nicht verglichen.", alt.lagebezug, l.rahmen.lage));
    } else {
        let vorher: BTreeMap<&str, &Festpunkt> = alt.punkte.iter().map(|p| (p.nummer.as_str(), p)).collect();
        for p in &l.punkte {
            let Some(a) = vorher.get(p.nummer.as_str()) else {
                punkte.push((p.nummer.clone(), Punktaenderung::Neu));
                continue;
            };
            let q = l.rahmen.gitter(p.ort);
            let lage = (q[0] - a.ort[0]).hypot(q[1] - a.ort[1]);
            let hoehe = p.hoehe.zip(a.hoehe).map(|(n, a)| n - a);
            let offen = p.hoehe.is_some() != a.hoehe.is_some();
            if lage > GLEICH || offen || hoehe.is_some_and(|h| h.abs() > GLEICH) {
                punkte.push((p.nummer.clone(), Punktaenderung::Bewegt { lage, hoehe }));
            }
        }
        let da: BTreeSet<&str> = l.punkte.iter().map(|p| p.nummer.as_str()).collect();
        punkte.extend(alt.punkte.iter().filter(|p| !da.contains(p.nummer.as_str())).map(|p| (p.nummer.clone(), Punktaenderung::Entfallen)));
    }
    let mut mengen: Vec<Mengenaenderung> = vec![];
    for m in &l.mengen {
        let a = alt.mengen.iter().find(|a| a.schluessel == m.schluessel && a.einheit == m.einheit);
        // Ein neuer Posten beginnt bei 0, ein bisher offener bleibt offen.
        let vorher = a.map_or(Some(0.), |a| a.menge);
        mengen.push(Mengenaenderung { name: m.name.clone(), einheit: m.einheit.clone(), alt: vorher, neu: m.menge });
    }
    for a in &alt.mengen {
        if !l.mengen.iter().any(|m| m.schluessel == a.schluessel && a.einheit == m.einheit) {
            mengen.push(Mengenaenderung { name: format!("{} (entfallen)", a.name), einheit: a.einheit.clone(), alt: a.menge, neu: Some(0.) });
        }
    }
    mengen.retain(|m| match m.differenz() {
        Some(d) => d.abs() > GLEICH,
        None => m.alt != m.neu,
    });
    // Bei gleichem Gelände ist die Differenz bekannt, ohne neu zu rechnen.
    let gelaende = match (&alt.gelaende, l.gelaende()) {
        (Some(a), Some(n)) if a == n => Some(Unterschied { abtrag: 0., auftrag: 0., teilweise: false }),
        (Some(a), Some(n)) => Some(a.unterschied(n)?),
        _ => None,
    };
    if gelaende.is_some_and(|g| g.teilweise) {
        hinweise.push("Altes und neues Gelände decken verschiedene Flächen ab. Die Differenz gilt nur für den gemeinsamen Teil.".into());
    }
    Ok(Abgleich { geaendert, punkte, mengen, gelaende, hinweise })
}
