//! LAND-11 · Oberflächenwasser und Starkregen.
//!
//! [`fluss`] rechnet Fließwege, Senken und Einzugsgebiete allein aus der Form
//! des geplanten Geländes. Dieses Modul stellt die Eingaben aus dem Projekt
//! zusammen: Gelände aus LAND-02, Anschlüsse aus LAND-05, Beläge und
//! Bordsteine aus LAND-08, Stützmauern und den Umriss des Hauses. Gespeichert
//! werden nur die Anlagen und die Abflussbeiwerte mit Quelle.
//!
//! Speicher und Versickerung bemessen REG-02 und REG-03. Sie erhalten von hier
//! die abflusswirksame Fläche je Anlage, siehe [`uebergabe`]. Eine hydraulische
//! Simulation findet nicht statt.
use super::*;
use crate::detail::Book;
use std::sync::Arc;
use verkehr::{belag, pruefung::Urteil};
pub(crate) mod fachauftrag;
pub(super) mod fluss;
#[cfg(test)]
mod tests;
pub(super) mod urteil;
pub(crate) mod verbund; // REG-04
pub(super) mod vorgang;
use fluss::{
    regen::{regenhoehe, Bilanz},
    Auffang, Eingabe, Lauf, Oeffnung, Sperre, Ziel,
};

pub(super) const ANLAGEN: usize = 32;
/// Kleinere Flächen entstehen aus Rundung und erscheinen in keiner Meldung.
pub(super) const KLEIN: f64 = 0.05;
/// So nah am Haus gehört ein Anschluss zur Außenwand.
const WANDNAH: f64 = 0.5;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Belag {
    Zufahrt,
    Weg,
    Stellplatz,
    Terrasse,
    Gruen,
}
impl Belag {
    pub const ALLE: [Self; 5] = [
        Self::Zufahrt,
        Self::Weg,
        Self::Stellplatz,
        Self::Terrasse,
        Self::Gruen,
    ];
    pub fn titel(self) -> &'static str {
        match self {
            Self::Zufahrt => "Zufahrt",
            Self::Weg => "Weg",
            Self::Stellplatz => "Stellplatz",
            Self::Terrasse => "Terrasse",
            Self::Gruen => "Grünfläche",
        }
    }
    pub fn von(self) -> &'static str {
        match self {
            Self::Zufahrt => "der Zufahrt",
            Self::Weg => "dem Weg",
            Self::Stellplatz => "dem Stellplatz",
            Self::Terrasse => "der Terrasse",
            Self::Gruen => "der Grünfläche",
        }
    }
    fn aus(nummer: u8) -> Self {
        Self::ALLE[usize::from(nummer).min(4)]
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Bauform {
    Ablauf,
    Rinne,
    Mulde,
    Rigole,
    Rueckhalt,
}
impl Bauform {
    pub const ALLE: [Self; 5] = [
        Self::Ablauf,
        Self::Rinne,
        Self::Mulde,
        Self::Rigole,
        Self::Rueckhalt,
    ];
    pub fn titel(self) -> &'static str {
        match self {
            Self::Ablauf => "Ablauf",
            Self::Rinne => "Rinne",
            Self::Mulde => "Mulde",
            Self::Rigole => "Rigole",
            Self::Rueckhalt => "Rückhalt",
        }
    }
    /// Zahl der Punkte von und bis.
    pub fn punkte(self) -> (usize, usize) {
        match self {
            Self::Ablauf => (1, 1),
            Self::Rinne => (2, 2),
            _ => (3, 32),
        }
    }
}
/// Wohin die Anlage ihr Wasser weitergibt.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "an", deny_unknown_fields)]
pub(super) enum Abgabe {
    /// REG-02 bemisst den Speicher.
    Rueckhaltung {},
    /// REG-03 bemisst Mulde oder Rigole.
    Versickerung {},
    /// Kanal, Schacht oder Gewässer. Die Leitung dorthin gehört zu LAND-10.
    Einleitung { name: String },
}
impl Abgabe {
    pub fn titel(&self) -> String {
        match self {
            Self::Rueckhaltung {} => "Rückhaltung".into(),
            Self::Versickerung {} => "Versickerung".into(),
            Self::Einleitung { name } => format!("Einleitung {name}"),
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Anlage {
    /// Vergibt das Programm. Sie bleibt beim Ändern gleich.
    pub kennung: String,
    pub name: String,
    pub art: Bauform,
    pub punkte: Vec<Pt>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub abgabe: Option<Abgabe>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Beiwert {
    pub wert: f64,
    pub quelle: String,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct Wasser {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub anlagen: Vec<Anlage>,
    /// Abflussbeiwert je Belag.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub beiwerte: BTreeMap<Belag, Beiwert>,
    /// Zuletzt vergebene Nummer. Eine Nummer gibt es nur einmal.
    pub nummer: u32,
}
fn text_pruefen(was: &str, text: &str, max: usize) -> R<()> {
    if text.trim().is_empty()
        || text.trim() != text
        || text.chars().count() > max
        || text.chars().any(char::is_control)
    {
        return Err(format!("{was} mit 1 bis {max} Zeichen angeben."));
    }
    Ok(())
}
impl Wasser {
    fn pruefen(&self, t: &Terrain) -> R<()> {
        if self.anlagen.len() > ANLAGEN {
            return Err(format!("Höchstens {ANLAGEN} Anlagen für Regenwasser."));
        }
        let plot = t.plot();
        let mut namen = HashSet::new();
        let mut kennungen = HashSet::new();
        for a in &self.anlagen {
            text_pruefen("Name der Anlage", &a.name, 40)?;
            text_pruefen("Kennung der Anlage", &a.kennung, 20)?;
            if !namen.insert(a.name.to_lowercase()) || !kennungen.insert(&a.kennung) {
                return Err(format!("Die Anlage „{}“ gibt es zweimal.", a.name));
            }
            if let Some(Abgabe::Einleitung { name }) = &a.abgabe {
                text_pruefen("Ziel der Einleitung", name, 60)?;
            }
            let (von, bis) = a.art.punkte();
            if !(von..=bis).contains(&a.punkte.len()) {
                let zahl = if von == bis {
                    format!("genau {von}")
                } else {
                    format!("{von} bis {bis}")
                };
                return Err(format!(
                    "{} · {} braucht {zahl} Punkte.",
                    a.name,
                    a.art.titel()
                ));
            }
            if a.punkte
                .iter()
                .any(|p| !p.x.is_finite() || !p.y.is_finite())
                || a.punkte.iter().any(|&p| !terrain::inside(p, &plot))
            {
                return Err(format!("{} liegt außerhalb des Grundstücks.", a.name));
            }
            if let [p, q] = a.punkte[..] {
                if p.dist(q) < 0.1 {
                    return Err(format!("{} · Mindestlänge 10 cm.", a.name));
                }
            }
            if a.punkte.len() > 2 {
                platte::pruefe(&a.punkte).map_err(|e| format!("{} · {e}", a.name))?;
                if !terrain::enclosed(&a.punkte, &plot) {
                    return Err(format!("{} liegt außerhalb des Grundstücks.", a.name));
                }
            }
        }
        for (b, w) in &self.beiwerte {
            let was = format!("Quelle des Abflussbeiwerts für {}", b.titel());
            text_pruefen(&was, &w.quelle, 120)?;
            if !(0. ..=1.).contains(&w.wert) {
                return Err(format!(
                    "{} · Den Abflussbeiwert zwischen 0 und 1 angeben.",
                    b.titel()
                ));
            }
        }
        Ok(())
    }
}
impl Forms {
    pub(super) fn wasser_pruefen(&self, t: &Terrain) -> R<()> {
        self.wasser.as_ref().map_or(Ok(()), |w| w.pruefen(t))
    }
}

/// Regen aus dem Regenwassermodell. Hier entsteht keiner.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Ereignis {
    pub name: String,
    /// l/(s·ha)
    pub spende: f64,
    /// Minuten
    pub dauer: f64,
    pub quelle: String,
}
/// Was außer dem Gelände in die Rechnung eingeht.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Umgebung {
    pub gebaeude: Vec<Vec<Pt>>,
    pub regen: Vec<Ereignis>,
}
impl Umgebung {
    pub fn aus(b: &Book) -> Self {
        let haus = b.house.as_ref();
        let umriss = haus.and_then(|h| h.levels.get(h.datum.ground));
        let e = &b.regenwasser;
        let mut regen = vec![];
        if let Some(r) = &e.regen {
            regen.push(Ereignis {
                name: "Regenspende der Dachentwässerung".into(),
                spende: r.spende,
                dauer: r.dauer,
                quelle: r.beleg.quelle.clone(),
            });
        }
        for (name, block) in [
            ("Rückhaltung", &e.rueckhaltung),
            ("Versickerung", &e.versickerung),
        ] {
            for p in &block.posten {
                if let (Some(&spende), Some(&dauer)) = (p.werte.get("spende"), p.werte.get("dauer"))
                {
                    regen.push(Ereignis {
                        name: format!("Regenreihe {name}"),
                        spende,
                        dauer,
                        quelle: p.quelle.titel.clone(),
                    });
                }
            }
        }
        Self {
            gebaeude: umriss
                .map(|l| l.plate.outline.clone())
                .filter(|r| r.len() > 2)
                .into_iter()
                .collect(),
            regen,
        }
    }
}
/// Öffnung am Haus mit Namen aus LAND-05.
#[derive(Clone, Debug)]
pub(super) struct Stelle {
    pub name: String,
    pub art: hang::Art,
    pub ort: Pt,
    pub oberkante: Option<f64>,
    /// Gelände in der Mitte der Öffnung.
    pub gelaende: Option<f64>,
}
/// Fließwege und Einzugsgebiete eines Projektstands.
pub(super) struct Stand {
    pub lauf: Lauf,
    pub oeffnungen: Vec<Stelle>,
    pub anlagen: Vec<Anlage>,
    pub beiwerte: BTreeMap<Belag, Beiwert>,
    /// Was das Gelände in einer Anlage mit Umriss bis zum Überlauf fasst.
    pub fasst: Vec<Option<f64>>,
    pub haus: bool,
    seiten: Vec<&'static str>,
}

fn himmelsrichtungen(ring: &[Pt]) -> Vec<&'static str> {
    let n = ring.len();
    let paare = || (0..n).map(|i| (ring[i], ring[(i + 1) % n]));
    let doppelt = paare().map(|(a, b)| a.x * b.y - a.y * b.x).sum::<f64>();
    paare()
        .map(|(a, b)| {
            let d = (b - a) * doppelt.signum();
            // Nach außen. Y zeigt nach Süden.
            let (x, y) = (d.y, -d.x);
            match (x.abs() > y.abs(), x > 0., y > 0.) {
                (true, true, _) => "Osten",
                (true, false, _) => "Westen",
                (_, _, true) => "Süden",
                _ => "Norden",
            }
        })
        .collect()
}
/// Kante eines Anschlusses auf die nahe Außenwand legen.
fn an_die_wand(kante: [Pt; 2], gebaeude: &[Vec<Pt>]) -> [Pt; 2] {
    let mut beste: Option<(f64, [Pt; 2])> = None;
    for ring in gebaeude {
        for i in 0..ring.len() {
            let (a, d) = (ring[i], ring[(i + 1) % ring.len()] - ring[i]);
            let l2 = (d.x * d.x + d.y * d.y).max(1e-12);
            let lot = kante.map(|p| {
                let q = p - a;
                a + d * ((q.x * d.x + q.y * d.y) / l2).clamp(0., 1.)
            });
            let weit = kante[0].dist(lot[0]).max(kante[1].dist(lot[1]));
            let lang = lot[0].dist(lot[1]) >= 0.5 * kante[0].dist(kante[1]);
            if weit <= WANDNAH && lang && beste.is_none_or(|(w, _)| weit < w) {
                beste = Some((weit, lot));
            }
        }
    }
    beste.map_or(kante, |b| b.1)
}
fn belag_aus_farbe(farbe: [u8; 3]) -> Belag {
    match farbe {
        belag::ASPHALT => Belag::Zufahrt,
        belag::PFLASTER => Belag::Weg,
        _ => Belag::Terrasse,
    }
}

impl Stand {
    pub fn neu(site: &Site, gebaeude: &[Vec<Pt>]) -> R<Self> {
        let forms = site.forms();
        let land = site.land.as_ref().ok_or("Bestand fehlt.")?;
        let t = match site.work.as_ref().map(|w| &w.design) {
            Some(Target::Points(t)) => t.clone(),
            Some(Target::Plane(g)) => g.surface(land)?,
            None => land.clone(),
        };
        let tin = t.triangulate()?;
        let wege = verkehr::Stand::neu(&forms, &t, &tin)?;
        let h1 = forms.h1_raster(land) || site.hill_cover();
        let mut grenze = vec![t.plot()];
        grenze.extend(t.hole_rings());
        let mut e = Eingabe {
            orte: t.points.iter().map(|n| v(n.p, n.z)).collect(),
            tin: tin.clone(),
            belag: tin
                .iter()
                .map(|&d| {
                    let farbe = cover(t.xyz(d)).filter(|_| h1);
                    farbe.map_or(Belag::Gruen, belag_aus_farbe) as u8
                })
                .collect(),
            grenze,
            gebaeude: gebaeude.to_vec(),
            sperren: forms
                .wall
                .iter()
                .map(|w| Sperre {
                    a: w.a,
                    b: w.b,
                    hoehe: w.height,
                })
                .collect(),
            ..Eingabe::default()
        };
        if let Some(w) = &forms.verkehr {
            let platz = w.stellplaetze.iter();
            e.flaechen
                .extend(platz.map(|s| (s.ecken().to_vec(), Belag::Stellplatz as u8)));
            for (s, a) in w.strecken.iter().zip(&wege.achsen).rev() {
                let b = match s.nutzung {
                    verkehr::Nutzung::Fahrt => Belag::Zufahrt,
                    verkehr::Nutzung::Gang => Belag::Weg,
                };
                e.flaechen.push((a.ring(), b as u8));
                for q in a.stationen.windows(2) {
                    for (hoehe, von, bis) in [
                        (s.borde.links, q[0].links, q[1].links),
                        (s.borde.rechts, q[0].rechts, q[1].rechts),
                    ] {
                        if hoehe > 0. {
                            e.sperren.push(Sperre {
                                a: Pt::new(von[0], von[1]),
                                b: Pt::new(bis[0], bis[1]),
                                hoehe,
                            });
                        }
                    }
                }
            }
        }
        let mut oeffnungen = vec![];
        for a in forms.hang.iter().flat_map(|h| &h.anschluesse) {
            let ring = a.ring(&t);
            match a.art {
                hang::Art::Terrasse | hang::Art::Hof if ring.len() > 2 => {
                    let b = if a.art == hang::Art::Hof {
                        Belag::Zufahrt
                    } else {
                        Belag::Terrasse
                    };
                    e.flaechen.push((ring, b as u8));
                }
                hang::Art::Terrasse | hang::Art::Hof | hang::Art::Strasse => {}
                hang::Art::Eingang | hang::Art::Keller | hang::Art::Lichtschacht => {
                    let punkte = if a.art == hang::Art::Lichtschacht && ring.len() > 2 {
                        ring
                    } else {
                        let k = a.kante().map(|k| t.points[k].p);
                        let k = an_die_wand(k, gebaeude);
                        if k[0].dist(k[1]) < 1e-3 {
                            vec![k[0]]
                        } else {
                            k.to_vec()
                        }
                    };
                    let ort = punkte.iter().fold(Pt::default(), |s, &p| s + p)
                        * (1. / punkte.len() as f64);
                    let oberkante = a.bauteil.map(|b| site.datum + b);
                    oeffnungen.push(Stelle {
                        name: a.name.clone(),
                        art: a.art,
                        ort,
                        oberkante,
                        gelaende: t.height(&tin, ort),
                    });
                    e.oeffnungen.push(Oeffnung { punkte, oberkante });
                }
            }
        }
        let w = forms.wasser.map(|w| *w).unwrap_or_default();
        // Zuerst ohne Anlagen: So viel fasst das Gelände selbst.
        let fasst = if w.anlagen.iter().any(|a| a.punkte.len() > 2) {
            let ohne = Lauf::neu(&e)?;
            w.anlagen
                .iter()
                .map(|a| {
                    (a.punkte.len() > 2).then(|| {
                        let drin = |o: &V| terrain::inside(Pt::new(o[0], o[1]), &a.punkte);
                        let s = ohne.senken.iter().filter(|s| drin(&s.ort));
                        s.map(|s| s.volumen).sum()
                    })
                })
                .collect()
        } else {
            vec![None; w.anlagen.len()]
        };
        e.auffang = w
            .anlagen
            .iter()
            .map(|a| Auffang {
                punkte: a.punkte.clone(),
            })
            .collect();
        Ok(Self {
            lauf: Lauf::neu(&e)?,
            oeffnungen,
            anlagen: w.anlagen,
            beiwerte: w.beiwerte,
            fasst,
            haus: !gebaeude.is_empty(),
            seiten: himmelsrichtungen(&e.grenze[0]),
        })
    }
    /// Wie [`Stand::neu`]. Die letzten Stände bleiben je Rechenfaden erhalten,
    /// denn Anzeige, Agent und Regenwasser fragen denselben Stand ab.
    pub fn von(site: &Site, gebaeude: &[Vec<Pt>]) -> R<Arc<Self>> {
        type Eintrag = (Site, Vec<Vec<Pt>>, Arc<Stand>);
        thread_local! {
            static ZULETZT: std::cell::RefCell<Vec<Eintrag>> =
                const { std::cell::RefCell::new(Vec::new()) };
        }
        let da = ZULETZT.with_borrow(|v| {
            v.iter()
                .find(|(s, g, _)| g == gebaeude && s == site)
                .map(|e| e.2.clone())
        });
        if let Some(s) = da {
            return Ok(s);
        }
        let neu = Arc::new(Self::neu(site, gebaeude)?);
        ZULETZT.with_borrow_mut(|v| {
            v.truncate(2);
            v.insert(0, (site.clone(), gebaeude.to_vec(), neu.clone()));
        });
        Ok(neu)
    }
    /// Fläche je Belag, deren Wasser ohne Umweg über eine volle Senke ankommt.
    pub fn einzug(&self, z: Ziel) -> BTreeMap<Belag, f64> {
        self.summe(|s| s.ziel == z)
    }
    pub fn summe(&self, passt: impl Fn(&fluss::Stueck) -> bool) -> BTreeMap<Belag, f64> {
        let mut v = BTreeMap::new();
        for s in self.lauf.stuecke.iter().filter(|s| passt(s)) {
            *v.entry(Belag::aus(s.belag)).or_insert(0.) += s.flaeche;
        }
        v
    }
    pub fn beiwert(&self, b: Belag) -> Option<f64> {
        self.beiwerte.get(&b).map(|w| w.wert)
    }
    /// Abflusswirksame Fläche oder die Beläge, deren Beiwert fehlt.
    pub fn wirksam(&self, flaechen: &BTreeMap<Belag, f64>) -> Result<f64, Vec<Belag>> {
        let offen = flaechen
            .iter()
            .filter(|(b, m2)| **m2 > 1e-6 && self.beiwert(**b).is_none())
            .map(|(b, _)| *b)
            .collect::<Vec<_>>();
        if !offen.is_empty() {
            return Err(offen);
        }
        Ok(flaechen
            .iter()
            .map(|(b, m2)| m2 * self.beiwert(*b).unwrap_or(0.))
            .sum())
    }
    pub fn mengen(&self, e: &Ereignis) -> Result<Bilanz, Vec<Belag>> {
        self.lauf
            .bilanz(regenhoehe(e.spende, e.dauer), |b| {
                self.beiwert(Belag::aus(b))
            })
            .map_err(|v| v.into_iter().map(Belag::aus).collect())
    }
    pub fn seite(&self, i: usize) -> &'static str {
        self.seiten.get(i).copied().unwrap_or("außen")
    }
    /// Nennt ein Ziel im Satz „läuft …“.
    pub fn wohin(&self, z: Ziel) -> String {
        match z {
            Ziel::Grenze(i) => format!("über die Grenze nach {}", self.seite(i)),
            Ziel::Loch => "in die Aussparung im Gelände".into(),
            Ziel::Oeffnung(i) => self
                .oeffnungen
                .get(i)
                .map_or(String::new(), |o| format!("zu „{}“", o.name)),
            Ziel::Anlage(k) => self
                .anlagen
                .get(k)
                .map_or(String::new(), |a| format!("in „{}“", a.name)),
            Ziel::Senke(i) => format!("in Senke {}", i + 1),
        }
    }
}

/// Was eine Anlage an die Bemessung und an die Leitungsplanung übergibt.
///
/// Für REG-02 und REG-03 zählt `wirksam`. REG-04 und LAND-10 finden hier Lage
/// und Ziel. Beläge mit Versiegelungsgrad aus LAND-09 kommen später als eigene
/// Flächen dazu, die Beiwerte bleiben je Belag erhalten.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct Uebergabe {
    pub kennung: String,
    pub name: String,
    pub art: &'static str,
    pub lage: Vec<[f64; 2]>,
    pub ziel: Option<String>,
    /// Zulaufende Fläche je Belag in m², ohne die Anlage selbst.
    pub flaechen: BTreeMap<&'static str, f64>,
    /// Fläche der Anlage in m².
    pub eigene: f64,
    /// Abflusswirksame Fläche in m² ohne und mit der Anlage selbst.
    pub wirksam: Option<[f64; 2]>,
    /// Beläge ohne Abflussbeiwert.
    pub offen: Vec<&'static str>,
    #[serde(skip)]
    abgabe: Option<Abgabe>,
}
impl Stand {
    fn uebergabe(&self) -> Vec<Uebergabe> {
        let zeile = |(k, a): (usize, &Anlage)| {
            let zu = self.summe(|s| s.ziel == Ziel::Anlage(k) && !s.eigen);
            let alle = self.einzug(Ziel::Anlage(k));
            let summe = |m: &BTreeMap<Belag, f64>| m.values().sum::<f64>();
            let (wirksam, offen) = match (self.wirksam(&zu), self.wirksam(&alle)) {
                (Ok(x), Ok(y)) => (Some([x, y]), vec![]),
                (_, Err(o)) | (Err(o), _) => (None, o),
            };
            Uebergabe {
                kennung: a.kennung.clone(),
                name: a.name.clone(),
                art: a.art.titel(),
                lage: a.punkte.iter().map(|p| [p.x, p.y]).collect(),
                ziel: a.abgabe.as_ref().map(Abgabe::titel),
                eigene: summe(&alle) - summe(&zu),
                flaechen: zu.into_iter().map(|(b, m2)| (b.titel(), m2)).collect(),
                wirksam,
                offen: offen.into_iter().map(Belag::titel).collect(),
                abgabe: a.abgabe.clone(),
            }
        };
        self.anlagen.iter().enumerate().map(zeile).collect()
    }
}
/// Übergabe aller Anlagen des Projekts. Ohne Anlagen wird nichts gerechnet.
pub(crate) fn uebergabe(b: &Book) -> R<Vec<Uebergabe>> {
    let forms = b.site.forms();
    if forms.wasser.is_none_or(|w| w.anlagen.is_empty()) {
        return Ok(vec![]);
    }
    let stand = Stand::von(&b.site, &Umgebung::aus(b).gebaeude)?;
    Ok(stand.uebergabe())
}
/// Anlagen, die in die Rückhaltung oder in die Versickerung einleiten. `dazu`
/// nennt Anlagen, die ihre Leitung dorthin führt (REG-04).
pub(crate) fn zufluss(b: &Book, versickerung: bool, dazu: &[String]) -> R<Vec<Uebergabe>> {
    let mut v = uebergabe(b)?;
    v.retain(|u| match u.abgabe {
        Some(Abgabe::Rueckhaltung {}) => !versickerung,
        Some(Abgabe::Versickerung {}) => versickerung,
        _ => dazu.contains(&u.kennung),
    });
    Ok(v)
}
