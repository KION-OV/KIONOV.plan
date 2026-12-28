//! Koordination mit Gelände, Baugrube, Stützmauer, Haus und anderen
//! Leitungen. Alles folgt aus dem aktuellen Plan, gespeichert wird nichts.
//!
//! Gerechnet wird entlang der Achse. Zwischen zwei bekannten Höhen verläuft die
//! Leitung gerade. Fehlt eine Höhe an einer Stelle, auf die es ankommt, steht
//! dort eine Ortung und kein Schätzwert.
use super::lauf::{hausumriss, kreuzung, Guete, SCHEITEL, SOHLE, UNTEN};
use super::*;
use crate::gelaende::erdarbeit::hanghaus::formen::koordination::{Koordination, Oberflaeche, Zuege};
use crate::kern::Doc;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Urteil {
    Gut,
    Offen,
    Abweichung,
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Befund {
    pub teil: Teil,
    /// Zweite beteiligte Leitung.
    pub mit: Option<u32>,
    pub urteil: Urteil,
    pub station: Option<f64>,
    pub text: String,
    /// Was hilft. Leer bei einem guten Ergebnis.
    pub hilfe: String,
}
/// Stelle, an der eine Ortung gebraucht wird.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Bedarf {
    pub leitung: u32,
    pub station: f64,
    pub ort: Pt,
    pub grund: String,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Mauerschnitt {
    pub nr: usize,
    pub station: f64,
    pub fuss: f64,
    pub hoehe: f64,
    pub breite: f64,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Querung {
    pub andere: u32,
    pub station: f64,
    pub station_andere: f64,
}
/// Was der Längsschnitt neben der Leitung zeigt.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Profil {
    pub bestand: Zuege,
    pub planung: Zuege,
    pub aushub: Zuege,
    pub mauern: Vec<Mauerschnitt>,
    pub querungen: Vec<Querung>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Ergebnis {
    pub laeufe: Vec<Lauf>,
    pub profile: BTreeMap<u32, Profil>,
    pub befunde: Vec<Befund>,
    pub bedarf: Vec<Bedarf>,
    /// Warum es kein Gelände gibt.
    pub ohne_gelaende: Option<String>,
}
impl Ergebnis {
    pub fn lauf(&self, id: u32) -> Option<&Lauf> {
        self.laeufe.iter().find(|l| l.id == id)
    }
    /// Befunde zu einem Teil, auch als zweite Leitung.
    pub fn zu(&self, t: Teil) -> impl Iterator<Item = &Befund> {
        self.befunde.iter().filter(move |b| b.teil == t || b.mit.is_some_and(|i| Teil::Leitung(i) == t))
    }
    pub fn offen(&self) -> usize {
        self.befunde.iter().filter(|b| b.urteil != Urteil::Gut).count()
    }
}

fn anreihen(out: &mut Zuege, neu: Zuege, ab: f64) {
    for zug in neu {
        let zug: Vec<_> = zug.into_iter().map(|[s, z]| [s + ab, z]).collect();
        match out.last_mut().filter(|v| v.last().is_some_and(|p| (p[0] - zug[0][0]).abs() < EPS)) {
            Some(v) => {
                let gleich = v.last().is_some_and(|p| (p[1] - zug[0][1]).abs() < EPS);
                v.extend(zug.into_iter().skip(usize::from(gleich)));
            }
            None => out.push(zug),
        }
    }
}
pub(crate) fn hoehe(z: &Zuege, s: f64) -> Option<f64> {
    z.iter().flat_map(|z| z.windows(2)).find_map(|w| {
        let ([a, za], [b, zb]) = (w[0], w[1]);
        let drin = b - a > EPS && (a - EPS..=b + EPS).contains(&s);
        drin.then(|| za + (zb - za) * ((s - a) / (b - a)).clamp(0., 1.))
    })
}
fn profil(l: &Lauf, k: &Koordination) -> Profil {
    let mut p = Profil::default();
    for [a, b] in l.strecken() {
        anreihen(&mut p.bestand, k.profil(Oberflaeche::Bestand, a.ort, b.ort), a.station);
        anreihen(&mut p.planung, k.profil(Oberflaeche::Planung, a.ort, b.ort), a.station);
        anreihen(&mut p.aushub, k.aushub(a.ort, b.ort), a.station);
        for (i, m) in k.mauern.iter().enumerate() {
            let Some([t, _]) = kreuzung([a.ort, b.ort], [m.a, m.b]) else { continue };
            let station = a.station + (b.station - a.station) * t;
            // Am gemeinsamen Punkt zweier Strecken zählt die Mauer einmal.
            if p.mauern.iter().any(|x| x.nr == i + 1 && (x.station - station).abs() < EPS) {
                continue;
            }
            if let Some(fuss) = k.hoehe(Oberflaeche::Planung, a.ort + (b.ort - a.ort) * t) {
                p.mauern.push(Mauerschnitt { nr: i + 1, station, fuss, hoehe: m.hoehe, breite: m.breite });
            }
        }
    }
    p
}

/// Kleinste Überdeckung mit Station. Zwischen den Knicken von Gelände und
/// Leitung verläuft sie gerade.
pub(crate) fn deckung(l: &Lauf, gelaende: &Zuege) -> Option<[f64; 2]> {
    let [von, bis] = l.aussen;
    let mut s: Vec<f64> = gelaende.iter().flatten().map(|p| p[0]).collect();
    s.extend(l.stellen.iter().map(|p| p.station).chain([von, bis]));
    s.retain(|s| (von - EPS..=bis + EPS).contains(s));
    s.sort_by(f64::total_cmp);
    let wert = |s: f64| Some([s, hoehe(gelaende, s)? - l.kote(SCHEITEL, s)?]);
    s.into_iter().filter_map(wert).fold(None, |alt: Option<[f64; 2]>, n| match alt {
        Some(a) if a[1] <= n[1] + EPS => Some(a),
        _ => Some(n),
    })
}
/// Gefälle je Strecke in Prozent, bergab positiv: Stationen und Wert.
pub(crate) fn gefaelle(l: &Lauf) -> Vec<([f64; 2], Option<f64>)> {
    l.strecken()
        .map(|[a, b]| {
            let von_bis = [a.station, b.station];
            let g = |k: usize| Some((a.kote[k]? - b.kote[k]?) / (b.station - a.station) * 100.);
            (von_bis, (0..4).find_map(g))
        })
        .collect()
}
/// Abschnitte, in denen eine stückweise gerade Größe negativ ist.
fn negativ(teile: &[[[f64; 2]; 2]]) -> f64 {
    let lang = |[[s, f], [t, g]]: [[f64; 2]; 2]| match (f < 0., g < 0.) {
        (true, true) => t - s,
        (true, false) => (t - s) * f / (f - g),
        (false, true) => (t - s) * g / (g - f),
        _ => 0.,
    };
    teile.iter().map(|t| lang(*t)).sum()
}
/// Erste und letzte Station mit negativem Wert.
fn bereich(teile: &[[[f64; 2]; 2]]) -> Option<[f64; 2]> {
    let mut out: Option<[f64; 2]> = None;
    for [[s, f], [t, g]] in teile {
        if *f >= 0. && *g >= 0. {
            continue;
        }
        let null = s + (t - s) * f / (f - g);
        let (a, b) = (if *f < 0. { *s } else { null }, if *g < 0. { *t } else { null });
        out = Some([out.map_or(a, |o| o[0]), b]);
    }
    out
}

/// Kleiner als verlangt ist eine Abweichung. Reicht die Genauigkeit für ein
/// Urteil nicht aus, bleibt es offen.
fn urteilen(ist: f64, soll: f64, g: Guete) -> Urteil {
    match () {
        _ if g.herkunft == Herkunft::Vermutet => Urteil::Offen,
        _ if ist < soll - EPS => Urteil::Abweichung,
        _ if ist - g.genau.unwrap_or(0.) < soll - EPS => Urteil::Offen,
        _ => Urteil::Gut,
    }
}
fn soll_text(a: &Angabe, einheit: &str) -> String {
    format!("verlangt sind {} {einheit}{}", zahl(a.wert, 2), quelle_text(&a.quelle))
}
/// Quelle hinter einem verlangten Wert.
pub(super) fn quelle_text(q: &Quelle) -> String {
    format!(" ({})", q.kurz())
}
fn station(s: f64) -> String {
    format!("Station {} m", zahl(s, 2))
}

struct Pruefer<'a> {
    e: &'a Aussenleitungen,
    laeufe: &'a [Lauf],
    k: Option<&'a Koordination>,
    haus: Option<Vec<Pt>>,
    befunde: Vec<Befund>,
    bedarf: Vec<Bedarf>,
}

const ORTEN: &str = "Lage und Tiefe an den genannten Stellen orten lassen und das Ergebnis eintragen.";
const PLANSTAND: &str = "Die Angabe stammt aus einem Plan. Vor dem Aushub vor Ort bestätigen.";

impl Pruefer<'_> {
    fn melden(&mut self, teil: Teil, urteil: Urteil, s: Option<f64>, text: String, hilfe: &str) {
        let hilfe = if urteil == Urteil::Gut { String::new() } else { hilfe.to_owned() };
        self.befunde.push(Befund { teil, mit: None, urteil, station: s, text, hilfe });
    }
    fn orten(&mut self, l: &Lauf, s: f64, grund: &str) {
        let da = self.bedarf.iter_mut().find(|b| b.leitung == l.id && (b.station - s).abs() < 0.5);
        match da {
            Some(b) if b.grund.contains(grund) => {}
            Some(b) => b.grund = format!("{} und {grund}", b.grund),
            None => self.bedarf.push(Bedarf { leitung: l.id, station: s, ort: l.ort(s), grund: grund.into() }),
        }
    }
    /// Höhe bekannt und nicht nur vermutet.
    fn verlaesslich(l: &Lauf, s: f64) -> bool {
        l.hoehe_bekannt(s) && l.hoehenguete(s).is_some_and(|g| g.herkunft != Herkunft::Vermutet)
    }
    /// Die wenigen Stellen, deren Messung den Abschnitt bestimmt. Schließt eine
    /// bekannte Höhe an, genügt die andere Seite.
    fn messstellen(l: &Lauf, von: f64, bis: f64) -> Vec<f64> {
        let punkte: Vec<f64> = l.stellen.iter().map(|p| p.station).collect();
        let sicher = |s: f64| Self::verlaesslich(l, s);
        let rand = |s: f64, davor: bool| {
            if punkte.iter().any(|p| (p - s).abs() < EPS) || sicher(s) {
                return sicher(s);
            }
            let nachbar = if davor {
                punkte.iter().rev().find(|p| **p < s)
            } else {
                punkte.iter().find(|p| **p > s)
            };
            nachbar.is_some_and(|p| sicher(*p))
        };
        let mut out = Vec::new();
        if !rand(von, true) {
            out.push(von);
        }
        out.extend(punkte.iter().copied().filter(|p| *p > von + EPS && *p < bis - EPS && !sicher(*p)));
        if !rand(bis, false) {
            out.push(bis);
        }
        out
    }

    fn angaben(&mut self, l: &Lauf) {
        let d = &self.e.leitungen[&l.id];
        let t = Teil::Leitung(l.id);
        for (i, s) in l.stellen.iter().enumerate().filter(|(_, s)| s.lose) {
            let text = format!("Punkt {} · Der Übergabepunkt im Haus fehlt.", i + 1);
            self.melden(t, Urteil::Offen, Some(s.station), text, "Den Punkt neu anschließen oder frei setzen.");
        }
        let ohne: Vec<String> =
            l.stellen.iter().enumerate().filter(|(_, s)| s.hoehe.is_none()).map(|(i, _)| (i + 1).to_string()).collect();
        if !ohne.is_empty() {
            let punkte = if ohne.len() == 1 { "Punkt" } else { "den Punkten" };
            let text = format!("Tiefe an {punkte} {} unbekannt.", ohne.join(", "));
            let hilfe = if d.vorhanden() {
                "Aus Bestandsunterlagen eintragen oder orten lassen. Bis dahin rechnet hier nichts."
            } else {
                "Geplante Höhe eintragen."
            };
            self.melden(t, Urteil::Offen, None, text, hilfe);
        }
        let halb = |s: &lauf::Stelle| s.hoehe.is_some() && (s.kote[SCHEITEL].is_none() || s.kote[UNTEN].is_none());
        if l.stellen.iter().any(halb) {
            let text = "Durchmesser fehlt. Scheitel und Unterkante folgen erst daraus.".into();
            self.melden(t, Urteil::Offen, None, text, "Innen- und Außendurchmesser eintragen.");
        }
        if d.zustand == Zustand::Geplant {
            let mut fehlt: Vec<&str> = Vec::new();
            if d.vorgaben.ueberdeckung.is_none() {
                fehlt.push("Mindestüberdeckung");
            }
            if d.vorgaben.gefaelle.is_none() && d.sparte.freispiegel() {
                fehlt.push("Mindestgefälle");
            }
            if !fehlt.is_empty() {
                let text = format!("{} nicht eingetragen.", fehlt.join(" und "));
                self.melden(t, Urteil::Offen, None, text, "Wert mit Quelle eintragen, etwa aus der Vorgabe des Betreibers.");
            }
        }
    }

    fn gefaelle(&mut self, l: &Lauf) {
        let d = &self.e.leitungen[&l.id];
        if !d.sparte.freispiegel() {
            return;
        }
        let soll = d.vorgaben.gefaelle.as_ref();
        let mut gut: Option<f64> = None;
        for ([a, b], g) in gefaelle(l) {
            let Some(g) = g else { continue };
            let wo = format!("{} bis {}", station(a), zahl(b, 2));
            let t = Teil::Leitung(l.id);
            if g < -1e-6 {
                let text = format!("{wo} · Die Leitung steigt in Fließrichtung um {} %.", zahl(-g, 2));
                self.melden(t, Urteil::Abweichung, Some(a), text, "Höhen oder Fließrichtung prüfen.");
            } else if let Some(s) = soll.filter(|s| g < s.wert - 1e-6) {
                let text = format!("{wo} · Gefälle {} %, {}.", zahl(g, 2), soll_text(s, "%"));
                let vermutet = l.hoehenguete((a + b) / 2.).is_none_or(|g| g.herkunft == Herkunft::Vermutet);
                let u = if vermutet { Urteil::Offen } else { Urteil::Abweichung };
                self.melden(t, u, Some(a), text, "Tiefer anschließen oder höher beginnen.");
            } else {
                gut = Some(gut.map_or(g, |v: f64| v.min(g)));
            }
        }
        if let (Some(g), Some(s)) = (gut, soll) {
            let text = format!("Kleinstes Gefälle der übrigen Abschnitte {} %, {}.", zahl(g, 2), soll_text(s, "%"));
            self.melden(Teil::Leitung(l.id), Urteil::Gut, None, text, "");
        }
    }

    fn ueberdeckung(&mut self, l: &Lauf, p: &Profil) {
        let d = &self.e.leitungen[&l.id];
        let t = Teil::Leitung(l.id);
        let soll = d.vorgaben.ueberdeckung.as_ref();
        let mut flaechen = vec![("im geplanten Gelände", &p.planung)];
        if d.vorhanden() && p.bestand != p.planung {
            flaechen.insert(0, ("im Bestand", &p.bestand));
        }
        for (wo, g) in flaechen {
            let Some([s, wert]) = deckung(l, g) else { continue };
            let guete = l.hoehenguete(s).unwrap_or(Guete { herkunft: Herkunft::Vermutet, genau: None });
            if wert < -EPS {
                let text = format!("{} · Die Leitung liegt {wo} {} m über dem Boden.", station(s), zahl(-wert, 2));
                self.melden(t, urteilen(wert, 0., guete), Some(s), text, "Höhen der Leitung und des Geländes vergleichen.");
            } else if let Some(v) = soll {
                let text = format!("{} · Überdeckung {wo} {} m, {}.", station(s), zahl(wert, 2), soll_text(v, "m"));
                let hilfe = "Tiefer verlegen, das Gelände anheben oder den Schutz mit dem Betreiber festlegen.";
                self.melden(t, urteilen(wert, v.wert, guete), Some(s), text, hilfe);
            }
        }
        let [von, bis] = l.aussen;
        let bekannt: f64 = p
            .bestand
            .iter()
            .filter_map(|z| Some(z.last()?[0].min(bis) - z.first()?[0].max(von)))
            .filter(|v| *v > 0.)
            .sum();
        let ohne = bis - von - bekannt;
        if soll.is_some() && ohne > 0.01 {
            let text = format!("Auf {} m gibt es kein aufgenommenes Gelände. Die Überdeckung ist dort nicht geprüft.", zahl(ohne, 2));
            self.melden(t, Urteil::Offen, None, text, "Geländeaufnahme erweitern, etwa bis zur Straße.");
        }
    }

    fn baugruben(&mut self, l: &Lauf, p: &Profil) {
        let Some(k) = self.k else { return };
        let d = &self.e.leitungen[&l.id];
        let t = Teil::Leitung(l.id);
        for zug in &p.aushub {
            let (von, bis) = (zug[0][0].max(l.aussen[0]), zug[zug.len() - 1][0].min(l.aussen[1]));
            if bis - von < EPS {
                continue;
            }
            let mitte = l.ort((von + bis) / 2.);
            let fern = |r: &[Pt]| {
                if crate::teilgeschoss::innen(r, mitte) {
                    return 0.;
                }
                (0..r.len()).map(|i| streckenabstand([mitte, mitte], [r[i], r[(i + 1) % r.len()]])).fold(f64::MAX, f64::min)
            };
            let grube = k.gruben.iter().min_by(|a, b| fern(&a.ring).total_cmp(&fern(&b.ring)));
            let name = grube.map_or("Baugrube", |g| g.name.as_str());
            let wo = format!("{name} · {} bis {}", station(von), zahl(bis, 2));
            if !d.vorhanden() {
                let text = format!("{wo} · Die neue Leitung liegt im Bereich des Aushubs.");
                self.melden(t, Urteil::Gut, Some(von), format!("{text} Erst nach dem Hinterfüllen verlegen."), "");
                continue;
            }
            for s in Self::messstellen(l, von, bis) {
                self.orten(l, s, &format!("Rand {name}"));
            }
            // Stationen, zwischen denen Aushub und Leitung gerade verlaufen.
            let mut teile: Vec<[[f64; 2]; 2]> = Vec::new();
            for w in zug.windows(2).filter(|w| w[1][0] - w[0][0] > EPS) {
                let [a, b] = [w[0][0].max(von), w[1][0].min(bis)];
                let mut s = vec![a];
                s.extend(l.stellen.iter().map(|p| p.station).filter(|s| *s > a + EPS && *s < b - EPS));
                s.push(b);
                let z = |s: f64| w[0][1] + (w[1][1] - w[0][1]) * (s - w[0][0]) / (w[1][0] - w[0][0]);
                teile.extend(s.windows(2).filter(|v| v[1] - v[0] > EPS).map(|v| [[v[0], z(v[0])], [v[1], z(v[1])]]));
            }
            let ueber = |was: usize| -> Option<Vec<[[f64; 2]; 2]>> {
                let ab = |[s, z]: [f64; 2]| Some([s, z - l.kote(was, s)?]);
                teile.iter().map(|[a, b]| Some([ab(*a)?, ab(*b)?])).collect()
            };
            let (Some(scheitel), Some(unten)) = (ueber(SCHEITEL), ueber(UNTEN)) else {
                if Self::messstellen(l, von, bis).is_empty() {
                    continue; // Es fehlt nur der Durchmesser, das steht schon da.
                }
                let text = format!("{wo} · Die Leitung quert den Aushub, ihre Tiefe ist unbekannt.");
                self.melden(t, Urteil::Offen, Some(von), text, ORTEN);
                continue;
            };
            let vermutet = [von, bis].iter().any(|s| !Self::verlaesslich(l, *s));
            let aus_plan = [von, bis].iter().any(|s| l.hoehenguete(*s).is_some_and(|g| g.herkunft == Herkunft::Plan));
            let rest = scheitel.iter().flatten().map(|p| p[1]).fold(f64::MAX, f64::min);
            let Some([a, b]) = bereich(&scheitel) else {
                let text = format!("{wo} · Über dem Rohr bleiben mindestens {} m Boden.", zahl(rest, 2));
                let u = if vermutet || aus_plan { Urteil::Offen } else { Urteil::Gut };
                self.melden(t, u, Some(von), text, if vermutet { ORTEN } else { PLANSTAND });
                continue;
            };
            let haengt = negativ(&unten);
            let mut text = format!(
                "{wo} · Der Aushub legt die Leitung von {} bis {} auf {} m frei",
                station(a),
                zahl(b, 2),
                zahl(negativ(&scheitel), 2)
            );
            if haengt > EPS {
                text += &format!(", auf {} m verliert sie ihr Auflager", zahl(haengt, 2));
            }
            text.push('.');
            let (u, hilfe) = match d.zustand {
                _ if vermutet => (Urteil::Offen, ORTEN),
                Zustand::Stillgelegt => (Urteil::Offen, "Vor dem Aushub bestätigen lassen, dass die Leitung außer Betrieb ist."),
                _ => (Urteil::Abweichung, "Umlegen, sichern oder den Aushub begrenzen. Mit dem Betreiber abstimmen."),
            };
            self.melden(t, u, Some(a), text, hilfe);
        }
        if !d.vorhanden() {
            return;
        }
        for g in &k.gruben {
            for v in &g.verbau {
                for [a, b] in l.strecken() {
                    let Some([u, _]) = kreuzung([a.ort, b.ort], *v) else { continue };
                    let s = a.station + (b.station - a.station) * u;
                    let text = format!("{} · {} · Der Verbau quert die Leitung. Wie tief er einbindet, ist nicht eingetragen.", g.name, station(s));
                    self.melden(t, Urteil::Offen, Some(s), text, "Einbindetiefe und Aussparung mit der Tragwerksplanung klären.");
                    if !Self::verlaesslich(l, s) {
                        self.orten(l, s, &format!("Verbau {}", g.name));
                    }
                }
            }
        }
    }

    fn mauern(&mut self, l: &Lauf, p: &Profil) {
        let d = &self.e.leitungen[&l.id];
        let t = Teil::Leitung(l.id);
        for m in &p.mauern {
            let wo = format!("Stützmauer {} · {}", m.nr, station(m.station));
            if d.vorhanden() && !Self::verlaesslich(l, m.station) {
                self.orten(l, m.station, &format!("Stützmauer {}", m.nr));
            }
            let Some(z) = l.kote(SCHEITEL, m.station) else {
                if !l.hoehe_bekannt(m.station) {
                    let hilfe = if d.vorhanden() { ORTEN } else { "Geplante Höhe eintragen." };
                    let text = format!("{wo} · Die Leitung quert die Mauer, ihre Tiefe ist unbekannt.");
                    self.melden(t, Urteil::Offen, Some(m.station), text, hilfe);
                }
                continue;
            };
            let frei = m.fuss - z;
            let (u, text) = if frei < 0. {
                (Urteil::Abweichung, format!("{wo} · Der Scheitel liegt {} m über dem Mauerfuß.", zahl(-frei, 2)))
            } else {
                let text = format!("{wo} · Der Scheitel liegt {} m unter dem Mauerfuß. Die Gründungstiefe ist nicht eingetragen.", zahl(frei, 2));
                (Urteil::Offen, text)
            };
            self.melden(t, u, Some(m.station), text, "Gründung und Durchführung mit der Tragwerksplanung festlegen.");
        }
    }

    fn haus(&mut self, l: &Lauf) {
        let d = &self.e.leitungen[&l.id];
        let Some(ring) = self.haus.clone() else { return };
        let am_haus = l.stellen.iter().any(|s| matches!(s.an, Some(Anschluss::Haus(_))));
        if !d.vorhanden() || am_haus {
            return;
        }
        let schnitte = l.schnitte(&ring);
        let drin = l.stellen.iter().any(|s| crate::teilgeschoss::innen(&ring, s.ort));
        if schnitte.len() < 2 && !drin {
            return;
        }
        let s = schnitte.first().copied().unwrap_or(0.);
        let text = format!("{} · Das Gebäude überbaut die Leitung.", station(s));
        self.melden(Teil::Leitung(l.id), Urteil::Abweichung, Some(s), text, "Umlegen oder die Überbauung mit dem Betreiber klären.");
        for s in schnitte {
            if !Self::verlaesslich(l, s) {
                self.orten(l, s, "Gebäudekante");
            }
        }
    }

    fn schutzraum(&mut self, l: &Lauf, p: &Profil) {
        let d = &self.e.leitungen[&l.id];
        let Some(v) = &d.vorgaben.schutzraum else { return };
        let am_haus = l.stellen.iter().any(|s| matches!(s.an, Some(Anschluss::Haus(_))));
        let mut nah: Vec<(String, f64, f64)> = Vec::new();
        let mut kleinster = |name: String, abstand: &dyn Fn([Pt; 2]) -> Option<f64>| {
            let teile = l.abschnitte(l.aussen);
            let bester = teile
                .iter()
                .filter_map(|[a, b]| Some((abstand([l.ort(*a), l.ort(*b)])?, *a)))
                .min_by(|x, y| x.0.total_cmp(&y.0));
            if let Some((w, s)) = bester {
                nah.push((name, w, s));
            }
        };
        if let Some(k) = self.k {
            // Eine Querung mit dem Aushub ist schon genauer beschrieben.
            if p.aushub.is_empty() {
                kleinster("Aushub".into(), &|[a, b]| k.aushub_abstand(a, b, v.wert));
            }
            for (i, m) in k.mauern.iter().enumerate() {
                // Eine Querung ist schon genauer beschrieben.
                if p.mauern.iter().any(|x| x.nr == i + 1) {
                    continue;
                }
                let bis_mauer = |s: [Pt; 2]| Some((streckenabstand(s, [m.a, m.b]) - m.breite / 2.).max(0.));
                kleinster(format!("Stützmauer {}", i + 1), &bis_mauer);
            }
        }
        if let Some(r) = self.haus.as_ref().filter(|_| !am_haus) {
            let bis_haus = |s: [Pt; 2]| {
                (0..r.len()).map(|i| streckenabstand(s, [r[i], r[(i + 1) % r.len()]])).min_by(f64::total_cmp)
            };
            kleinster("Gebäude".into(), &bis_haus);
        }
        for (name, w, s) in nah {
            let guete = l.lageguete(s);
            let u = urteilen(w, v.wert, guete);
            if u == Urteil::Gut || w >= v.wert + guete.genau.unwrap_or(0.) {
                continue;
            }
            let text = format!("Schutzraum · {name} {} m neben der Achse, {}.", zahl(w, 2), soll_text(v, "m"));
            self.melden(Teil::Leitung(l.id), u, Some(s), text, "Abrücken oder den Schutz mit dem Betreiber festlegen.");
            if d.vorhanden() && guete.herkunft == Herkunft::Vermutet {
                self.orten(l, s, &format!("Schutzraum neben {name}"));
            }
        }
    }

    /// Kreuzungen und Näherungen zweier Leitungen. `a` hat die höhere Nummer.
    fn paar(&mut self, a: &Lauf, b: &Lauf) -> Vec<Querung> {
        let (da, db) = (&self.e.leitungen[&a.id], &self.e.leitungen[&b.id]);
        let soll = [&da.vorgaben.abstand, &db.vorgaben.abstand].into_iter().flatten().max_by(|x, y| x.wert.total_cmp(&y.wert));
        let teil = Teil::Leitung(a.id);
        let andere = Teil::Leitung(b.id).kennung();
        let ende = |l: &Lauf, s: f64| s < 0.01 || s > l.laenge() - 0.01;
        let licht = |s: f64, t: f64| -> Option<f64> {
            let (sa, ua) = (a.kote(SCHEITEL, s)?, a.kote(UNTEN, s)?);
            let (sb, ub) = (b.kote(SCHEITEL, t)?, b.kote(UNTEN, t)?);
            Some((ua - sb).max(ub - sa))
        };
        let mut out: Vec<Querung> = Vec::new();
        let mut verbunden = false;
        let mut naechste: Option<(f64, f64, f64)> = None;
        for [p, q] in a.strecken() {
            for [r, u] in b.strecken() {
                if let Some([x, y]) = kreuzung([p.ort, q.ort], [r.ort, u.ort]) {
                    let s = p.station + (q.station - p.station) * x;
                    let t = r.station + (u.station - r.station) * y;
                    // Am Ende einer Leitung ist es ein Anschluss.
                    if ende(a, s) || ende(b, t) {
                        verbunden = true;
                    } else if !out.iter().any(|k| (k.station - s).abs() < EPS) {
                        out.push(Querung { andere: b.id, station: s, station_andere: t });
                    }
                    continue;
                }
                for o in [p.ort, q.ort] {
                    let (t, w) = b.naechste(o);
                    let s = a.naechste(o).0;
                    if naechste.is_none_or(|n| w < n.0) {
                        naechste = Some((w, s, t));
                    }
                }
                for o in [r.ort, u.ort] {
                    let (s, w) = a.naechste(o);
                    let t = b.naechste(o).0;
                    if naechste.is_none_or(|n| w < n.0) {
                        naechste = Some((w, s, t));
                    }
                }
            }
        }
        let mut neu: Vec<Befund> = Vec::new();
        let mut sagen = |urteil: Urteil, s: f64, text: String, hilfe: &str| {
            let hilfe = if urteil == Urteil::Gut { String::new() } else { hilfe.to_owned() };
            neu.push(Befund { teil, mit: Some(b.id), urteil, station: Some(s), text, hilfe });
        };
        let guete = |s: f64, t: f64| {
            let g = a.hoehenguete(s).zip(b.hoehenguete(t));
            let Some((x, y)) = g else { return Guete { herkunft: Herkunft::Vermutet, genau: None } };
            Guete { herkunft: x.herkunft.max(y.herkunft), genau: x.genau.zip(y.genau).map(|(x, y)| x + y) }
        };
        let mut orte: Vec<(bool, f64)> = Vec::new();
        for k in &out {
            let (s, t) = (k.station, k.station_andere);
            let wo = format!("Querung mit {andere} · {}", station(s));
            for (erste, l, d, st) in [(true, a, da, s), (false, b, db, t)] {
                if d.vorhanden() && !Self::verlaesslich(l, st) {
                    orte.push((erste, st));
                }
            }
            match licht(s, t) {
                None => {
                    let bekannt = a.hoehe_bekannt(s) && b.hoehe_bekannt(t);
                    let (was, hilfe) = if bekannt {
                        ("ein Durchmesser fehlt", "Außendurchmesser beider Leitungen eintragen.")
                    } else {
                        ("eine Tiefe ist unbekannt", ORTEN)
                    };
                    sagen(Urteil::Offen, s, format!("{wo} · Lichter Abstand offen, {was}."), hilfe);
                }
                Some(w) if w < -EPS => {
                    let u = urteilen(w, 0., guete(s, t));
                    let text = format!("{wo} · Die Leitungen überschneiden sich in der Höhe um {} m.", zahl(-w, 2));
                    sagen(u, s, text, "Höhen prüfen und eine Leitung tiefer oder höher führen.");
                }
                Some(w) => match soll {
                    Some(v) => {
                        let text = format!("{wo} · Lichter Abstand {} m, {}.", zahl(w, 3), soll_text(v, "m"));
                        sagen(urteilen(w, v.wert, guete(s, t)), s, text, "Höher oder tiefer queren oder die Trennung mit den Betreibern festlegen.");
                    }
                    None => {
                        let text = format!("{wo} · Lichter Abstand {} m. Ein Mindestabstand ist nicht eingetragen.", zahl(w, 3));
                        sagen(Urteil::Offen, s, text, "Mindestabstand mit Quelle eintragen.");
                    }
                },
            }
        }
        if let (true, false, Some(v), Some((w, s, t))) = (out.is_empty(), verbunden, soll, naechste) {
            let radien = (da.aussen.unwrap_or(0.) + db.aussen.unwrap_or(0.)) / 2.;
            let quer = (w - radien).max(0.);
            // Bei bekannter Tiefe zählt der Abstand im Querschnitt.
            let ist = licht(s, t).map_or(quer, |h| quer.hypot(h.max(0.)));
            let (x, y) = (a.lageguete(s), b.lageguete(t));
            let g = Guete { herkunft: x.herkunft.max(y.herkunft), genau: x.genau.zip(y.genau).map(|(x, y)| x + y) };
            let u = urteilen(ist, v.wert, g);
            if u != Urteil::Gut && ist < v.wert + g.genau.unwrap_or(0.) {
                let text = format!("Neben {andere} · {} · Lichter Abstand {} m, {}.", station(s), zahl(ist, 2), soll_text(v, "m"));
                sagen(u, s, text, "Trasse verschieben oder die Trennung mit den Betreibern festlegen.");
            }
        }
        self.befunde.extend(neu);
        for (erste, s) in orte {
            let (l, o) = if erste { (a, b.id) } else { (b, a.id) };
            self.orten(l, s, &format!("Querung mit {}", Teil::Leitung(o).kennung()));
        }
        out
    }

    fn schaechte(&mut self) {
        let (e, laeufe) = (self.e, self.laeufe);
        for (&id, s) in &e.schaechte {
            let t = Teil::Schacht(id);
            let fehlt: Vec<&str> =
                [("Deckelhöhe", s.deckel.is_none()), ("Sohlhöhe", s.sohle.is_none())].into_iter().filter(|x| x.1).map(|x| x.0).collect();
            if !fehlt.is_empty() {
                let hilfe = if s.zustand == Zustand::Geplant { "Geplante Höhe eintragen." } else { "Schacht öffnen lassen und aufmessen." };
                self.melden(t, Urteil::Offen, None, format!("{} unbekannt.", fehlt.join(" und ")), hilfe);
            }
            if let (Some(d), Some(z)) = (&s.deckel, self.k.and_then(|k| k.hoehe(Oberflaeche::Planung, s.ort))) {
                let ueber = d.z - z;
                if ueber.abs() >= 0.01 {
                    let lage = if ueber > 0. { "über" } else { "unter" };
                    let text = format!("Der Deckel liegt {} m {lage} dem geplanten Gelände.", zahl(ueber.abs(), 2));
                    self.melden(t, Urteil::Offen, None, text, "Deckel oder Gelände anpassen.");
                }
            }
            let Some(sohle) = &s.sohle else { continue };
            for l in laeufe {
                for p in l.stellen.iter().filter(|p| p.an == Some(Anschluss::Schacht(id))) {
                    if let Some(tiefer) = p.kote[SOHLE].map(|z| sohle.z - z).filter(|d| *d > EPS) {
                        let name = Teil::Leitung(l.id).kennung();
                        let text = format!("{name} schließt {} m unter der Schachtsohle an.", zahl(tiefer, 2));
                        self.melden(t, Urteil::Abweichung, None, text, "Anschlusshöhe oder Schachtsohle prüfen.");
                    }
                }
            }
        }
    }
}

/// Prüft alle Leitungen und Schächte am aktuellen Plan.
pub(crate) fn pruefen(d: &Doc, b: &Book) -> Ergebnis {
    let e = &b.aussenleitungen;
    if e.leer() {
        return Ergebnis::default();
    }
    let laeufe = laeufe(d, b);
    let gelaende = b.site.koordination();
    let k = gelaende.as_ref().ok().map(|k| &**k);
    let mut profile: BTreeMap<u32, Profil> =
        laeufe.iter().map(|l| (l.id, k.map(|k| profil(l, k)).unwrap_or_default())).collect();
    let mut p = Pruefer { e, laeufe: &laeufe, k, haus: hausumriss(b), befunde: Vec::new(), bedarf: Vec::new() };
    for (i, l) in laeufe.iter().enumerate() {
        let q = profile[&l.id].clone();
        p.angaben(l);
        p.gefaelle(l);
        p.ueberdeckung(l, &q);
        p.baugruben(l, &q);
        p.mauern(l, &q);
        p.haus(l);
        p.schutzraum(l, &q);
        for o in &laeufe[..i] {
            for x in p.paar(l, o) {
                let zurueck = Querung { andere: l.id, station: x.station_andere, station_andere: x.station };
                profile.entry(o.id).or_default().querungen.push(zurueck);
                profile.entry(l.id).or_default().querungen.push(x);
            }
        }
    }
    p.schaechte();
    let (mut befunde, mut bedarf) = (p.befunde, p.bedarf);
    // Abweichungen zuerst, innerhalb davon in der Reihenfolge der Leitungen.
    befunde.sort_by_key(|b| std::cmp::Reverse(b.urteil));
    bedarf.sort_by(|a, b| a.leitung.cmp(&b.leitung).then(a.station.total_cmp(&b.station)));
    Ergebnis { laeufe, profile, befunde, bedarf, ohne_gelaende: gelaende.as_ref().err().cloned() }
}
