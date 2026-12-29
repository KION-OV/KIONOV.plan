//! Zwei Kostenstände nebeneinander. „Heute“ ist hier auch nur ein Stand.
//!
//! Regel für den gemeinsamen Anteil: Die Mehrmenge zählt zum alten Preis. Die
//! Preisänderung zählt auf die ganze neue Menge, der gemeinsame Anteil gehört
//! also zum Preis. Gerechnet wird je Bauteil in ganzen Cent. Der letzte Anteil
//! ist immer der Rest, deshalb ergibt die Summe genau die Differenz.
use super::angaben::{Kostenkopf, Lage};
use crate::{
    leistungsverzeichnis::{
        angaben::{grundschluessel, Stand, Standposition, Standteil},
        Gewerk,
    },
    mitrechnung::{
        kosten::{aufschlaege, cent, Fremd},
        mengenliste::Einheit,
    },
};
use std::collections::{BTreeMap, BTreeSet};

/// Kleinere Unterschiede stammen vom Runden im Stand.
const GLEICHE_MENGE: f64 = 5e-6;
const GLEICHER_PREIS: f64 = 1.5e-6;

/// Woraus sich ein Unterschied zusammensetzt, in Cent.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Anteile {
    pub menge: i64,
    pub preis: i64,
    pub kurs: i64,
    pub neu: i64,
    pub entfallen: i64,
    /// Nur eine Seite hat einen Betrag, die andere war oder ist offen. Das ist
    /// keine Kostenänderung, gehört aber zum Unterschied der Summen.
    pub luecke: i64,
}
impl Anteile {
    /// Genau die Summe heute minus die Summe damals.
    pub fn summe(&self) -> i64 {
        self.vergleichbar() + self.luecke
    }
    /// Unterschied der Bauteile, die auf beiden Seiten einen Betrag haben.
    pub fn vergleichbar(&self) -> i64 {
        self.menge + self.preis + self.kurs + self.neu + self.entfallen
    }
    fn dazu(&mut self, a: &Self) {
        self.menge += a.menge;
        self.preis += a.preis;
        self.kurs += a.kurs;
        self.neu += a.neu;
        self.entfallen += a.entfallen;
        self.luecke += a.luecke;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Art {
    Geaendert,
    Neu,
    Entfallen,
}
impl Art {
    pub fn titel(self) -> &'static str {
        match self {
            Self::Geaendert => "geändert",
            Self::Neu => "neu",
            Self::Entfallen => "entfallen",
        }
    }
}

/// Menge und Betrag eines Bauteils auf einer Seite. `None` heißt offen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Betrag {
    pub menge: Option<f64>,
    pub cent: Option<i64>,
}
/// Ein Bauteil mit einem Unterschied oder ohne Preis.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Teil {
    pub teil: String,
    pub name: String,
    pub geschoss: String,
    pub art: Art,
    /// Fehlt, wenn das Bauteil auf dieser Seite nicht in der Position steht.
    pub alt: Option<Betrag>,
    pub neu: Option<Betrag>,
    pub anteile: Anteile,
    /// Lage im Stand, damit auch ein entferntes Bauteil zu sehen ist.
    pub lage: Option<Lage>,
    pub hinweis: Option<&'static str>,
}
/// Eine Position auf einer Seite.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Seite {
    pub menge: Option<f64>,
    pub cent: Option<i64>,
    /// Euro je Einheit. Fehlt bei mehreren verschiedenen Preisen.
    pub preis: Option<f64>,
    pub fremd: Option<Fremd>,
    pub quelle: String,
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Posten {
    /// Schlüssel im neueren Stand, sonst im früheren.
    pub schluessel: String,
    pub gewerk: Gewerk,
    pub kurztext: String,
    pub einheit: Einheit,
    pub art: Art,
    pub alt: Option<Seite>,
    pub neu: Option<Seite>,
    pub anteile: Anteile,
    /// Bauteile ohne Betrag.
    pub offen_alt: usize,
    pub offen_neu: usize,
    pub hinweise: Vec<String>,
    /// Größter Unterschied zuerst.
    pub teile: Vec<Teil>,
}
impl Posten {
    /// Der Preis fehlt in beiden Ständen. Der Unterschied ist unbekannt.
    pub fn nur_offen(&self) -> bool {
        self.teile.iter().all(|t| t.hinweis == Some(BEIDE_OFFEN))
    }
}
/// Nebenkosten und Mehrwertsteuer zusammen, in Cent.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Zuschlaege {
    pub alt: i64,
    pub neu: i64,
    /// Weil sich die Baukosten geändert haben, zu den alten Prozentsätzen.
    pub folge: i64,
    /// Weil sich die Prozentsätze geändert haben.
    pub satz: i64,
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Kopf {
    pub name: String,
    pub datum: String,
    pub kosten: Kostenkopf,
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Vergleich {
    pub von: Kopf,
    pub bis: Kopf,
    /// Nach Gewerken. Gleich gebliebene Positionen fehlen.
    pub posten: Vec<Posten>,
    pub anteile: Anteile,
    pub zuschlaege: Zuschlaege,
}
impl Vergleich {
    /// Positionen, denen im neueren Stand ein Betrag fehlt.
    pub fn offen_neu(&self) -> usize {
        self.posten.iter().filter(|p| p.offen_neu > 0).count()
    }
    pub fn offen_alt(&self) -> usize {
        self.posten.iter().filter(|p| p.offen_alt > 0).count()
    }
    pub fn gewerke(&self) -> Vec<(Gewerk, Anteile)> {
        let mut out: Vec<(Gewerk, Anteile)> = Vec::new();
        for p in &self.posten {
            if out.last().is_none_or(|g| g.0 != p.gewerk) {
                out.push((p.gewerk, Anteile::default()));
            }
            if let Some(g) = out.last_mut() {
                g.1.dazu(&p.anteile);
            }
        }
        out
    }
    /// Unterschied mit Nebenkosten und Mehrwertsteuer.
    pub fn gesamt(&self) -> i64 {
        self.anteile.summe() + self.zuschlaege.folge + self.zuschlaege.satz
    }
    pub fn mit_zuschlaegen(&self) -> bool {
        [&self.von.kosten, &self.bis.kosten].iter().any(|k| k.nebenkosten.is_some() || k.mwst.is_some())
    }
}

/// Positionen mit derselben Leistung. Ein anderer Einzelpreis bleibt dieselbe
/// Gruppe, sonst wäre jede Preisänderung eine neue Position.
type Schluessel<'a> = (&'a str, Einheit);
#[derive(Default)]
struct Gruppe<'a> {
    positionen: Vec<&'a Standposition>,
    /// Ein Bauteil kann mit zwei Preisen in derselben Gruppe stehen.
    teile: BTreeMap<(&'a str, usize), (&'a Standposition, &'a Standteil)>,
}
impl Gruppe<'_> {
    /// Der eine Preis der Gruppe.
    fn preis(&self) -> Option<(f64, Option<&Fremd>)> {
        let mut alle = self.positionen.iter().filter_map(|p| p.preis.map(|v| (v, p.fremd.as_ref())));
        let erster = alle.next()?;
        alle.all(|p| p == erster).then_some(erster)
    }
    fn seite(&self) -> Seite {
        let mengen: Vec<f64> = self.teile.values().filter_map(|t| t.1.menge).collect();
        let cent: Vec<i64> = self.teile.values().filter_map(|t| t.1.cent).collect();
        let preis = self.preis();
        // Ein Preis ohne Kurs hat keinen Eurobetrag, steht aber da.
        let fremd = match self.positionen[..] {
            [p] => p.fremd.clone(),
            _ => preis.and_then(|p| p.1.cloned()),
        };
        Seite {
            menge: (!mengen.is_empty()).then(|| mengen.iter().sum()),
            cent: (!cent.is_empty()).then(|| cent.iter().sum()),
            preis: preis.map(|p| p.0),
            fremd,
            quelle: self.positionen.first().map(|p| p.quelle.clone()).unwrap_or_default(),
        }
    }
}
/// Bauteil ohne den Zusatz für mehrere Ansätze in einer Position.
fn stamm(teil: &str) -> &str {
    teil.split('~').next().unwrap_or(teil)
}

/// Ein Stand nach Gruppen geordnet.
#[derive(Default)]
struct Ordnung<'a> {
    folge: Vec<Schluessel<'a>>,
    gruppen: BTreeMap<Schluessel<'a>, Gruppe<'a>>,
    alle: BTreeSet<&'a str>,
    /// Bauteile mit mindestens einem Betrag.
    mit_preis: BTreeSet<&'a str>,
}
impl<'a> Ordnung<'a> {
    fn neu(s: &'a Stand) -> Self {
        let mut o = Self::default();
        for p in &s.positionen {
            let k = (grundschluessel(p.schluessel.trim_end_matches('#')), p.einheit);
            if !o.gruppen.contains_key(&k) {
                o.folge.push(k);
            }
            let g = o.gruppen.entry(k).or_default();
            g.positionen.push(p);
            for (name, t) in &p.teile {
                let nr = (0..).find(|n| !g.teile.contains_key(&(name.as_str(), *n))).unwrap_or(0);
                g.teile.insert((name, nr), (p, t));
                o.alle.insert(stamm(name));
                if t.cent.is_some() {
                    o.mit_preis.insert(stamm(name));
                }
            }
        }
        o
    }
    /// Das Bauteil steht im Stand, hat dort aber nirgends einen Betrag.
    fn nur_offen(&self, teil: &str) -> bool {
        self.alle.contains(teil) && !self.mit_preis.contains(teil)
    }
}

/// Menge, Betrag und Preis eines Bauteils auf einer Seite.
#[derive(Clone, Copy)]
struct Wert<'a> {
    menge: Option<f64>,
    cent: i64,
    preis: Option<f64>,
    fremd: Option<&'a Fremd>,
}
/// Zerlegt den Unterschied zweier bekannter Beträge.
fn zerlegen(a: Wert, n: Wert) -> Anteile {
    let ganz = n.cent - a.cent;
    let gleicher_preis =
        a.fremd == n.fremd && a.preis.zip(n.preis).is_some_and(|(x, y)| (x - y).abs() < GLEICHER_PREIS);
    let gleiche_menge = a.menge.zip(n.menge).is_some_and(|(x, y)| (x - y).abs() <= GLEICHE_MENGE);
    let menge = match n.menge.zip(a.preis) {
        _ if gleicher_preis => ganz,
        _ if gleiche_menge => 0,
        Some((q, p)) => cent(q * p) - a.cent,
        // Ohne alten Preis gibt es keine Preisänderung.
        None => ganz,
    };
    let rest = ganz - menge;
    let preis = match (a.fremd, n.fremd, n.menge) {
        (Some(x), Some(y), Some(q)) if x.waehrung == y.waehrung && x.kurs != y.kurs => {
            if (x.preis - y.preis).abs() < GLEICHER_PREIS {
                0
            } else {
                // Neuer Preis zum alten Kurs. Was bleibt, macht der Kurs.
                x.kurs.map_or(rest, |k| cent(q * y.preis * k) - a.cent - menge)
            }
        }
        _ => rest,
    };
    Anteile { menge, preis, kurs: rest - preis, ..Default::default() }
}

fn kopf(s: &Stand) -> Result<Kopf, String> {
    let kosten = s.kosten.clone().ok_or_else(|| {
        format!("Der Stand „{}“ hält nur Mengen fest, keine Kosten. Er stammt aus einer früheren Fassung.", s.name)
    })?;
    Ok(Kopf { name: s.name.clone(), datum: s.datum.clone(), kosten })
}

/// Vom früheren zum späteren Stand. Fehler, wenn sich die Summen nicht
/// vergleichen lassen.
pub(crate) fn vergleichen(alt: &Stand, neu: &Stand) -> Result<Vergleich, String> {
    let (von, bis) = (kopf(alt)?, kopf(neu)?);
    if von.kosten.waehrung != bis.kosten.waehrung {
        return Err(format!(
            "„{}“ steht in {}, „{}“ in {}. PLAN zählt verschiedene Währungen nicht zusammen.",
            von.name, von.kosten.waehrung, bis.name, bis.kosten.waehrung
        ));
    }
    let haus = |k: &Kopf| k.kosten.haus.as_ref().map(|h| h.kennung.clone());
    if haus(&von) != haus(&bis) {
        let name = |k: &Kopf| k.kosten.haus.as_ref().map_or("das ganze Projekt".to_owned(), |h| h.name.clone());
        return Err(format!(
            "„{}“ gilt für {}, „{}“ für {}. Diese Summen lassen sich nicht vergleichen.",
            von.name,
            name(&von),
            bis.name,
            name(&bis)
        ));
    }
    let (a, n) = (Ordnung::neu(alt), Ordnung::neu(neu));
    let mut posten: Vec<Posten> = Vec::new();
    for k in n.folge.iter().chain(a.folge.iter().filter(|k| !n.gruppen.contains_key(*k))) {
        posten.extend(vergleiche_gruppe(*k, &a, &n));
    }
    ersetzte_nennen(&mut posten);
    posten.sort_by_key(|p| p.gewerk); // hält die Reihenfolge innerhalb des Gewerks
    let mut anteile = Anteile::default();
    posten.iter().for_each(|p| anteile.dazu(&p.anteile));
    let (x, y) = (&von.kosten, &bis.kosten);
    let auf = |netto, k: &Kostenkopf| {
        let (n, m) = aufschlaege(netto, k.nebenkosten, k.mwst);
        n.unwrap_or(0) + m.unwrap_or(0)
    };
    let (z0, z1, zwischen) = (auf(x.netto, x), auf(y.netto, y), auf(y.netto, x));
    let zuschlaege = Zuschlaege { alt: z0, neu: z1, folge: zwischen - z0, satz: z1 - zwischen };
    Ok(Vergleich { von, bis, posten, anteile, zuschlaege })
}

fn vergleiche_gruppe<'a>(k: Schluessel<'a>, a: &Ordnung<'a>, n: &Ordnung<'a>) -> Option<Posten> {
    let (g0, g1) = (a.gruppen.get(&k), n.gruppen.get(&k));
    let leer = Gruppe::default();
    let (t0, t1) = (&g0.unwrap_or(&leer).teile, &g1.unwrap_or(&leer).teile);
    let mut teile = Vec::new();
    let (mut offen_alt, mut offen_neu, mut gesehen) = (0, 0, false);
    let namen: BTreeSet<_> = t0.keys().chain(t1.keys()).copied().collect();
    for name in namen {
        let (x, y) = (t0.get(&name), t1.get(&name));
        let s = stamm(name.0);
        // Ohne Preis steht ein Bauteil oft in einer anderen Position als mit
        // Preis. Es wird dann nur einmal verglichen, dort wo der Betrag steht.
        let schon = match (x, y) {
            (Some(x), None) => x.1.cent.is_none() && a.nur_offen(s) && n.alle.contains(s),
            (None, Some(y)) => y.1.cent.is_none() && n.nur_offen(s) && a.mit_preis.contains(s),
            _ => false,
        };
        if schon {
            continue;
        }
        gesehen = true;
        let wert = |(p, t): &(&'a Standposition, &'a Standteil)| {
            t.cent.map(|cent| Wert { menge: t.menge, cent, preis: p.preis, fremd: p.fremd.as_ref() })
        };
        let mut hinweis = None;
        let mut anteile = Anteile::default();
        let mut art = Art::Geaendert;
        match (x, y) {
            (Some(x), Some(y)) => match (wert(x), wert(y)) {
                (Some(x), Some(y)) => anteile = zerlegen(x, y),
                (Some(x), None) => (anteile.luecke, hinweis) = (-x.cent, Some(HEUTE_OFFEN)),
                (None, Some(y)) => (anteile.luecke, hinweis) = (y.cent, Some(DAMALS_OFFEN)),
                (None, None) => hinweis = Some(BEIDE_OFFEN),
            },
            (None, Some(y)) => {
                let war_offen = a.nur_offen(s);
                offen_alt += usize::from(war_offen);
                match (wert(y), g0) {
                    (Some(w), _) if war_offen => (anteile.luecke, hinweis) = (w.cent, Some(DAMALS_OFFEN)),
                    // Ein weiteres Bauteil in einer bestehenden Position ist
                    // eine Mehrmenge zum alten Preis.
                    (Some(w), Some(g)) => {
                        let preis = g.preis();
                        let leer = Wert { menge: Some(0.), cent: 0, preis: preis.map(|p| p.0), fremd: preis.and_then(|p| p.1) };
                        (art, anteile) = (Art::Neu, zerlegen(leer, w));
                    }
                    (Some(w), None) => (art, anteile.neu) = (Art::Neu, w.cent),
                    (None, _) if war_offen => hinweis = Some(BEIDE_OFFEN),
                    (None, _) => (art, hinweis) = (Art::Neu, Some(HEUTE_OFFEN)),
                }
            }
            (Some(x), None) => {
                let ist_offen = n.nur_offen(s);
                offen_neu += usize::from(ist_offen);
                match (wert(x), g1) {
                    (Some(w), _) if ist_offen => (anteile.luecke, hinweis) = (-w.cent, Some(HEUTE_OFFEN)),
                    (Some(w), Some(_)) => (art, anteile.menge) = (Art::Entfallen, -w.cent),
                    (Some(w), None) => (art, anteile.entfallen) = (Art::Entfallen, -w.cent),
                    (None, _) => (art, hinweis) = (Art::Entfallen, Some(DAMALS_OFFEN)),
                }
            }
            (None, None) => continue,
        }
        let betrag = |t: &(&Standposition, &Standteil)| Betrag { menge: t.1.menge, cent: t.1.cent };
        let (alt, neu) = (x.map(betrag), y.map(betrag));
        offen_alt += usize::from(alt.is_some_and(|b| b.cent.is_none()));
        offen_neu += usize::from(neu.is_some_and(|b| b.cent.is_none()));
        let andere_menge = match (alt.and_then(|b| b.menge), neu.and_then(|b| b.menge)) {
            (Some(x), Some(y)) => (x - y).abs() > GLEICHE_MENGE,
            (x, y) => x.is_some() != y.is_some(),
        };
        if anteile == Anteile::default() && hinweis.is_none() && !andere_menge {
            continue;
        }
        let Some(t) = y.or(x).map(|t| t.1) else { continue };
        teile.push(Teil {
            teil: name.0.to_owned(),
            name: t.name.clone(),
            geschoss: t.geschoss.clone(),
            art,
            alt,
            neu,
            anteile,
            lage: x.or(y).and_then(|t| t.1.lage),
            hinweis,
        });
    }
    if !gesehen || teile.is_empty() {
        return None;
    }
    teile.sort_by_key(|t| std::cmp::Reverse(t.anteile.summe().abs()));
    let mut anteile = Anteile::default();
    teile.iter().for_each(|t| anteile.dazu(&t.anteile));
    let p0 = g0.and_then(|g| g.positionen.first());
    let p = g1.and_then(|g| g.positionen.first()).or(p0)?;
    let mut hinweise = Vec::new();
    if let Some((x, y)) = p0.zip(g1.and_then(|g| g.positionen.first())) {
        if x.gewerk != y.gewerk {
            hinweise.push(format!("Gewerk im früheren Stand: {}", x.gewerk.titel()));
        }
        let waehrung = |p: &Standposition| p.fremd.as_ref().map(|f| f.waehrung.clone());
        if waehrung(x) != waehrung(y) && x.preis.is_some() && y.preis.is_some() {
            hinweise.push("Der Preis steht jetzt in einer anderen Währung. Der Unterschied zählt zum Preis.".into());
        }
    }
    let art = match (g0, g1) {
        (None, _) => Art::Neu,
        (_, None) => Art::Entfallen,
        _ => Art::Geaendert,
    };
    // Wer nur wegen eines fehlenden Preises umzieht, ist nicht neu.
    let art = if teile.iter().all(|t| t.art == Art::Geaendert) { Art::Geaendert } else { art };
    Some(Posten {
        schluessel: p.schluessel.clone(),
        gewerk: p.gewerk,
        kurztext: p.kurztext.clone(),
        einheit: p.einheit,
        art,
        alt: g0.map(Gruppe::seite),
        neu: g1.map(Gruppe::seite),
        anteile,
        offen_alt,
        offen_neu,
        hinweise,
        teile,
    })
}
const HEUTE_OFFEN: &str = "Im neueren Stand fehlt der Preis.";
const DAMALS_OFFEN: &str = "Im früheren Stand fehlte der Preis.";
const BEIDE_OFFEN: &str = "Der Preis fehlt in beiden Ständen.";

/// Eine entfallene Position nennt die neue, in der ihre Bauteile jetzt stehen.
fn ersetzte_nennen(posten: &mut [Posten]) {
    let neu: Vec<(String, BTreeSet<String>)> = posten
        .iter()
        .filter(|p| p.art == Art::Neu)
        .map(|p| (p.kurztext.clone(), p.teile.iter().map(|t| stamm(&t.teil).to_owned()).collect()))
        .collect();
    for p in posten.iter_mut().filter(|p| p.art == Art::Entfallen) {
        let ersatz = neu.iter().find(|(_, teile)| p.teile.iter().any(|t| teile.contains(stamm(&t.teil))));
        if let Some((name, _)) = ersatz {
            p.hinweise.push(format!("Dieselben Bauteile haben jetzt eine neue Position: {name}"));
        }
    }
}
