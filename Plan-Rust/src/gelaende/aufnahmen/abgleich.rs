//! LAND-01 · Vergleich zweier Aufnahmen vor der Übernahme.
//!
//! Tragen beide dieselben Punktnummern am selben Ort, werden die Punkte direkt
//! verglichen. Sonst liegt die eine Aufnahme als Dreiecksfläche unter den
//! Punkten der anderen. Passt es nicht, wird geprüft, ob vertauschte Achsen
//! oder eine andere Einheit den Unterschied erklären. Geändert wird nichts,
//! jeder Befund ist nur ein Vorschlag.
use super::*;
use crate::grundstueck::bezug::umrechnen;
use einlesen::{huelle, Punkte, Sucher};
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Stufe {
    Gut,
    Hinweis,
    /// Übernahme nur mit Begründung.
    Klaeren,
    /// Keine Übernahme, bis die Zuordnung stimmt.
    Sperre,
}
/// Eine Berichtigung, die eine Person oder der Agent anwenden kann.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Vorschlag {
    pub name: String,
    pub zuordnung: Zuordnung,
    pub text: String,
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Befund {
    pub stufe: Stufe,
    pub text: String,
    pub hilfe: String,
    pub vorschlag: Option<Vorschlag>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Weg {
    Nummern,
    Flaeche,
}
/// Unterschied der geprüften Aufnahme gegen eine andere, in Metern.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Mass {
    pub weg: Weg,
    /// Verglichene Punkte und Punkte insgesamt.
    pub anzahl: usize,
    pub von: usize,
    /// Median der Höhenunterschiede, positiv heißt höher als die andere.
    pub versatz: f64,
    /// Median der Abstände vom Versatz.
    pub streuung: f64,
    /// Median der Lageunterschiede bei gleichen Nummern.
    pub lage: Option<f64>,
    /// Ort in Metern, Nummer und Höhenunterschied je Punkt.
    pub punkte: Vec<(XY, String, f64)>,
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Vergleich {
    pub mit: String,
    pub mass: Option<Mass>,
    pub grenze: f64,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Pruefung {
    pub befunde: Vec<Befund>,
    pub vergleiche: Vec<Vergleich>,
}
impl Pruefung {
    pub(crate) fn stufe(&self) -> Stufe {
        self.befunde.iter().map(|b| b.stufe).max().unwrap_or(Stufe::Gut)
    }
}

/// Zwischen Messpunkten wird gerade verbunden, deshalb mindestens so viel.
const FLAECHE_MIN: f64 = 0.100;
const NUMMERN_MIN: f64 = 0.010;
const LAGE_MIN: f64 = 0.020;
/// Gleiche Nummern gelten bis zu diesem Abstand als derselbe Punkt.
const GLEICHER_PUNKT: f64 = 1.;
/// Punkte je Vergleich.
const PROBEN: usize = 3000;
/// Größte Ausdehnung einer Aufnahme für ein Grundstück.
const AUSDEHNUNG: f64 = 5000.;
/// Größter Höhenunterschied, bei dem eine andere Lesart noch glaubhaft ist.
const HOEHENRAHMEN: f64 = 100.;

pub(crate) fn median(mut v: Vec<f64>) -> Option<f64> {
    if v.is_empty() {
        return None;
    }
    v.sort_by(f64::total_cmp);
    let m = v.len() / 2;
    Some(if v.len() % 2 == 1 { v[m] } else { (v[m - 1] + v[m]) / 2. })
}
fn mm(v: f64) -> String {
    let t = de(v * 1000., 0);
    if v > 0. && t != "0" {
        format!("+{t} mm")
    } else {
        format!("{t} mm")
    }
}

/// Aufnahme als Fläche in den Koordinaten ihrer Datei.
struct Flaeche<'a> {
    q: &'a Quelle,
    /// Verschiebung und Maßstab halten die Zahlen klein.
    null: XY,
    k: f64,
    p: Vec<(Pt, f64)>,
    tri: Vec<[usize; 3]>,
}
impl<'a> Flaeche<'a> {
    fn neu(a: &'a Aufnahme) -> Self {
        let q = &*a.quelle;
        let [null, ende] = q.rahmen().unwrap_or_default();
        let mut k = a.zuordnung.einheit.faktor();
        // Das Netz nimmt nur kleine Zahlen an. Als Meter gelesene Millimeter
        // sollen trotzdem eine Fläche ergeben, sonst fiele der Fehler nicht auf.
        while (ende[0] - null[0]).max(ende[1] - null[1]) * k > 5e4 {
            k *= 0.1;
        }
        let mut f = Self { q, null, k, p: vec![], tri: vec![] };
        if q.raster.is_some() {
            return f;
        }
        if !q.dreiecke.is_empty() {
            f.p = q.punkte.iter().map(|p| (f.pt(p.ort), p.hoehe.unwrap_or(f64::NAN))).collect();
            f.tri = q.dreiecke.clone();
        } else {
            let mut v = Punkte::default();
            for p in proben(q) {
                v.setze(f.pt(p.0), p.2, String::new());
            }
            f.p = v.v.iter().map(|q| (q.0, q.1)).collect();
            if f.p.len() > 2 {
                let t = Terrain {
                    // Das Netz verlangt eine eindeutige Kennung je Punkt. Die
                    // Höhen braucht es nicht, sie stehen in der Einheit der Datei.
                    points: f.p.iter().enumerate().map(|(i, &(p, _))| terrain::Node { code: format!("P{}", i + 1), p, z: 0. }).collect(),
                    limits: huelle(&f.p),
                    ..Terrain::default()
                };
                f.tri = t.triangulate().unwrap_or_default();
            }
        }
        let p = &f.p;
        f.tri.retain(|t| {
            let [a, b, c] = t.map(|i| p[i]);
            einlesen::kreuz(a.0, b.0, c.0).abs() > 2e-6 && (a.1 + b.1 + c.1).is_finite()
        });
        f
    }
    fn pt(&self, p: XY) -> Pt {
        Pt::new((p[0] - self.null[0]) * self.k, (p[1] - self.null[1]) * self.k)
    }
    /// Höhen an Orten der Datei.
    fn hoehen(&self, orte: impl Iterator<Item = Option<XY>>) -> Vec<Option<f64>> {
        if let Some(r) = &self.q.raster {
            let r = Raster { ecke: r.ecke, weite: r.weite, spalten: r.spalten, zeilen: r.zeilen, z: r.z.clone() };
            return orte.map(|p| r.hoehe(p?)).collect();
        }
        if self.tri.is_empty() {
            return orte.map(|_| None).collect();
        }
        let s = Sucher::neu(&self.p, &self.tri);
        orte.map(|p| s.hoehe(self.pt(p?))).collect()
    }
}
/// Ort, Nummer und Höhe, gleichmäßig ausgedünnt.
fn proben(q: &Quelle) -> Vec<(XY, &str, f64)> {
    let mut v: Vec<(XY, &str, f64)> = q.punkte.iter().filter_map(|p| Some((p.ort, p.nummer.as_str(), p.hoehe?))).collect();
    if let Some(r) = &q.raster {
        v.extend(r.z.iter().enumerate().filter_map(|(k, z)| {
            let (i, j) = (k % r.spalten, k / r.spalten);
            Some(([r.ecke[0] + i as f64 * r.weite, r.ecke[1] + j as f64 * r.weite], "", (*z)?))
        }));
    }
    let schritt = v.len().div_ceil(PROBEN).max(1);
    v.into_iter().step_by(schritt).collect()
}

/// Punkte für die Karte, in Metern des Bezugssystems `ziel`.
pub(crate) fn orte(a: &Aufnahme, ziel: Option<Bezug>) -> Vec<XY> {
    let z = &a.zuordnung;
    proben(&a.quelle).into_iter().filter_map(|p| wechseln(z.bezug, ziel, z.ort(p.0))).collect()
}

/// Eine Seite des Vergleichs mit einer angenommenen Zuordnung.
struct Seite<'a> {
    a: &'a Aufnahme,
    f: Flaeche<'a>,
    proben: Vec<(XY, &'a str, f64)>,
}
impl<'a> Seite<'a> {
    fn neu(a: &'a Aufnahme) -> Self {
        Self { a, f: Flaeche::neu(a), proben: proben(&a.quelle) }
    }
}
/// Ort aus einem Bezugssystem in das andere, wenn beide bekannt sind.
fn wechseln(von: Option<Bezug>, nach: Option<Bezug>, p: XY) -> Option<XY> {
    match (von, nach) {
        (Some(a), Some(b)) if a != b => umrechnen(a, b, p).ok(),
        _ => Some(p),
    }
}
fn mass(weg: Weg, von: usize, punkte: Vec<(XY, String, f64)>, lage: Option<f64>) -> Option<Mass> {
    let d: Vec<f64> = punkte.iter().map(|p| p.2).collect();
    let versatz = median(d.clone())?;
    let streuung = median(d.iter().map(|x| (x - versatz).abs()).collect())?;
    Some(Mass { weg, anzahl: d.len(), von, versatz, streuung, lage, punkte })
}
/// Höhenunterschied der Punkte von `oben` über der Fläche von `unten`.
fn ueber_flaeche(unten: &Seite, zu: &Zuordnung, oben: &Seite, zo: &Zuordnung, umgekehrt: bool) -> Option<Mass> {
    let orte: Vec<XY> = oben.proben.iter().map(|p| zo.ort(p.0)).collect();
    let z = unten.f.hoehen(orte.iter().map(|&p| Some(zu.datei(wechseln(zo.bezug, zu.bezug, p)?))));
    let v = z
        .into_iter()
        .zip(&oben.proben)
        .zip(orte)
        .filter_map(|((z, p), o)| {
            let d = zo.hoehe(p.2) - zu.hoehe(z?);
            Some((o, p.1.to_owned(), if umgekehrt { -d } else { d }))
        })
        .collect();
    mass(Weg::Flaeche, oben.proben.len(), v, None)
}
/// Gleiche Nummern am selben Ort.
fn ueber_nummern(b: &Seite, zb: &Zuordnung, a: &Seite, za: &Zuordnung) -> Option<Mass> {
    fn tafel(q: &Quelle) -> HashMap<String, Option<&Messpunkt>> {
        let mut t: HashMap<String, Option<&Messpunkt>> = HashMap::new();
        for p in q.punkte.iter().filter(|p| !p.nummer.is_empty()) {
            t.entry(p.nummer.to_lowercase()).and_modify(|e| *e = None).or_insert(Some(p));
        }
        t
    }
    let ta = tafel(&a.a.quelle);
    let mut gemeinsam = 0;
    let (mut v, mut lage) = (vec![], vec![]);
    for (n, p) in tafel(&b.a.quelle) {
        let (Some(p), Some(Some(q))) = (p, ta.get(&n)) else { continue };
        let (Some(hp), Some(hq)) = (p.hoehe, q.hoehe) else { continue };
        gemeinsam += 1;
        let o = zb.ort(p.ort);
        let Some(o2) = wechseln(zb.bezug, za.bezug, o) else { continue };
        let r = za.ort(q.ort);
        let d = (o2[0] - r[0]).hypot(o2[1] - r[1]);
        if d <= GLEICHER_PUNKT {
            v.push((o, p.nummer.clone(), zb.hoehe(hp) - za.hoehe(hq)));
            lage.push(d);
        }
    }
    v.sort_by(|a, b| a.1.cmp(&b.1));
    // Zwei Listen können beide bei 1 beginnen, ohne dieselben Punkte zu meinen.
    if v.len() < 2 || 2 * v.len() < gemeinsam {
        return None;
    }
    mass(Weg::Nummern, gemeinsam, v, median(lage))
}
fn messen(b: &Seite, zb: &Zuordnung, a: &Seite, za: &Zuordnung) -> Option<Mass> {
    ueber_nummern(b, zb, a, za).or_else(|| {
        let hin = ueber_flaeche(a, za, b, zb, false);
        // Liegen genug Punkte über der Fläche, erübrigt sich die Gegenrichtung.
        if hin.as_ref().is_some_and(|m| m.anzahl >= 3 && 2 * m.anzahl >= m.von) {
            return hin;
        }
        let her = ueber_flaeche(b, zb, a, za, true);
        let n = |m: &Option<Mass>| m.as_ref().map_or(0, |m| m.anzahl);
        if n(&her) > n(&hin) { her } else { hin }
    })
    .filter(|m| m.weg == Weg::Nummern || m.anzahl >= 3)
}
/// Ausdehnung in Metern.
fn weite(q: &Quelle, z: &Zuordnung) -> f64 {
    q.rahmen().map_or(0., |[a, b]| (b[0] - a[0]).max(b[1] - a[1]) * z.einheit.faktor())
}

fn grenze(a: &Aufnahme, b: &Aufnahme, k: usize, min: f64) -> f64 {
    let (sa, sb) = (a.genauigkeit().0[k], b.genauigkeit().0[k]);
    (3. * sa.hypot(sb) / 1000.).max(min)
}
fn hoehengrenze(a: &Aufnahme, b: &Aufnahme, weg: Weg) -> f64 {
    grenze(a, b, 1, if weg == Weg::Nummern { NUMMERN_MIN } else { FLAECHE_MIN })
}
/// Was an der Lesart anders ist, für den Satz im Befund.
fn unterschied(alt: &Zuordnung, neu: &Zuordnung) -> String {
    let mut v = vec![];
    if alt.tauschen != neu.tauschen {
        v.push("Ost und Nord sind vertauscht".to_owned());
    }
    if alt.einheit != neu.einheit {
        v.push(format!("die Werte sind {} statt {}", neu.einheit.name(), alt.einheit.name()));
    }
    let t = v.join(" und ");
    let mut c = t.chars();
    c.next().map(|e| e.to_uppercase().chain(c).collect()).unwrap_or_default()
}
fn vorschlag(a: &Aufnahme, z: Zuordnung) -> Vorschlag {
    let mut v = vec![];
    if z.tauschen != a.zuordnung.tauschen {
        v.push("Ost und Nord tauschen".to_owned());
    }
    if z.einheit != a.zuordnung.einheit {
        v.push(format!("als {} lesen", z.einheit.name()));
    }
    Vorschlag { name: a.name.clone(), text: format!("„{}“: {}", a.name, v.join(", ")), zuordnung: z }
}
fn lesarten(z: &Zuordnung) -> Vec<Zuordnung> {
    let mut v = vec![];
    // Zuerst einzelne Fehler, dann beide zugleich.
    for tauschen in [true, false] {
        for einheit in Einheit::ALLE {
            let neu = Zuordnung { tauschen: z.tauschen != tauschen, einheit, ..z.clone() };
            if neu != *z {
                v.push(neu);
            }
        }
    }
    v.sort_by_key(|n| usize::from(n.tauschen != z.tauschen) + usize::from(n.einheit != z.einheit));
    v
}

fn vergleichen(b: &Seite, a: &Seite, befunde: &mut Vec<Befund>) -> Vergleich {
    let (zb, za) = (&b.a.zuordnung, &a.a.zuordnung);
    let (nb, na) = (&b.a.name, &a.a.name);
    let mut neu = |stufe, text: String, hilfe: &str, vorschlag| befunde.push(Befund { stufe, text, hilfe: hilfe.into(), vorschlag });
    let jetzt = messen(b, zb, a, za);
    let passt = |m: &Mass| m.streuung <= hoehengrenze(a.a, b.a, m.weg);
    // Andere Lesarten, erst der geprüften, dann der anderen Aufnahme.
    let glaubhaft = |m: &Mass, xb: &Zuordnung, xa: &Zuordnung| {
        let v = weite(&b.a.quelle, xb) / weite(&a.a.quelle, xa).max(1e-9);
        passt(m) && m.versatz.abs() <= HOEHENRAHMEN && (m.weg == Weg::Nummern || 10 * m.anzahl >= 6 * m.von) && (0.02..=50.).contains(&v)
    };
    let mut beste: Option<(Mass, Vorschlag, String)> = None;
    for (wer, z) in lesarten(zb).into_iter().map(|z| (true, z)).chain(lesarten(za).into_iter().map(|z| (false, z))) {
        // Bei der anderen Aufnahme zählt nur die Einheit. Welche der beiden
        // vertauscht ist, zeigt der Vergleich allein nicht.
        if !wer && z.tauschen != za.tauschen {
            continue;
        }
        let (xb, xa, wen, alt) = if wer { (&z, za, b.a, zb) } else { (zb, &z, a.a, za) };
        let Some(m) = messen(b, xb, a, xa).filter(|m| glaubhaft(m, xb, xa)) else { continue };
        if beste.as_ref().is_none_or(|(n, ..)| m.streuung + 0.001 < n.streuung && m.anzahl >= n.anzahl) {
            beste = Some((m, vorschlag(wen, z.clone()), unterschied(alt, &z)));
        }
    }
    let grenze = |m: &Mass| hoehengrenze(a.a, b.a, m.weg);
    // Eine Ebene behält in Millimetern ihr Gefälle. Dann verrät nur der Abstand
    // der Höhen die falsche Einheit, nicht die Streuung.
    let zu_weit = |m: &Mass| m.versatz.abs() > HOEHENRAHMEN;
    let schlecht = jetzt.as_ref().is_none_or(|m| !passt(m) || zu_weit(m));
    // Eine andere Lesart zählt nur, wenn sie deutlich besser passt.
    let besser = beste.as_ref().is_some_and(|(n, ..)| {
        jetzt.as_ref().is_none_or(|m| zu_weit(m) || (3. * n.streuung + 0.010 < m.streuung && n.anzahl >= m.anzahl))
    });
    let mut gilt = jetzt.clone();
    match beste {
        Some((n, v, was)) if besser => {
            let vorher = jetzt.as_ref().map_or("So überdecken sich die Aufnahmen nicht".into(), |m| {
                if zu_weit(m) {
                    format!("So liegen die Höhen {} m auseinander", de(m.versatz.abs(), 0))
                } else {
                    format!("So streuen die Höhenunterschiede um {}", mm(m.streuung).trim_start_matches('+'))
                }
            });
            neu(
                if schlecht { Stufe::Sperre } else { Stufe::Klaeren },
                format!(
                    "„{}“ passt nicht zu „{}“: {was}. {vorher}, berichtigt passen {} von {} Punkten mit einer Streuung von {}.",
                    v.name,
                    if v.name == *nb { na } else { nb },
                    n.anzahl,
                    n.von,
                    mm(n.streuung).trim_start_matches('+')
                ),
                "Die Reihenfolge der Spalten und die Einheit in der Datei nachsehen. Dann die Zuordnung berichtigen, die Datei selbst bleibt unverändert.",
                Some(v),
            );
            gilt = Some(n);
        }
        Some((n, v, _)) if !schlecht && v.name == *nb && v.zuordnung.tauschen != zb.tauschen && v.zuordnung.einheit == zb.einheit => {
            let m = jetzt.as_ref().unwrap();
            if n.streuung <= 2. * m.streuung + 0.010 && 10 * n.anzahl >= 8 * m.anzahl {
                neu(
                    Stufe::Hinweis,
                    format!("Ost und Nord lassen sich mit „{na}“ nicht sicher unterscheiden. Vertauscht passen die Höhen fast genauso gut."),
                    "Die Achsen an einem bekannten Punkt prüfen, etwa an einer Grundstücksecke.",
                    None,
                );
            }
        }
        _ => {}
    }
    // Der Höhenversatz wird auch dann genannt, wenn die Lesart nicht stimmt.
    match &gilt {
        None => neu(
            Stufe::Hinweis,
            format!("„{nb}“ und „{na}“ überdecken sich an weniger als drei Punkten. Ein Vergleich ist nicht möglich."),
            "Lage und Bezugssystem prüfen oder einige Punkte im selben Bereich messen.",
            None,
        ),
        Some(m) if !passt(m) => neu(
            Stufe::Klaeren,
            format!(
                "„{nb}“ und „{na}“ passen nicht zusammen. Die Höhenunterschiede streuen um {}, möglich wären bei dieser Genauigkeit {}.",
                mm(m.streuung).trim_start_matches('+'),
                mm(grenze(m)).trim_start_matches('+')
            ),
            "Mögliche Gründe sind verändertes Gelände, eine verschobene Lage oder Punkte auf Bewuchs und Gebäuden.",
            None,
        ),
        Some(m) if m.versatz.abs() > grenze(m) => {
            let richtung = if m.versatz > 0. { "höher" } else { "tiefer" };
            let grundlage = match m.weg {
                Weg::Nummern => "gemeinsamen Punkten",
                Weg::Flaeche => "unabhängigen Punkten",
            };
            let ellipsoid = (30. ..=60.).contains(&m.versatz.abs());
            neu(
                Stufe::Klaeren,
                format!(
                    "„{nb}“ liegt {} m {richtung} als „{na}“. Das gilt an {} {grundlage} fast gleich, die Streuung beträgt nur {}.",
                    de(m.versatz.abs(), 3),
                    m.anzahl,
                    mm(m.streuung).trim_start_matches('+')
                ),
                if ellipsoid {
                    "Ein solcher Unterschied entsteht, wenn GNSS-Höhen über dem Ellipsoid statt über dem Meeresspiegel stehen. Die Ausgabe mit Geoidmodell verlangen."
                } else {
                    "Ein gleichmäßiger Unterschied spricht für einen anderen Höhenbezug, einen falschen Festpunkt oder eine falsche Stab- oder Instrumentenhöhe. An einem Festpunkt klären, welche Aufnahme stimmt."
                },
                None,
            );
        }
        Some(m) if !besser => neu(
            Stufe::Gut,
            format!("„{nb}“ passt zu „{na}“: {} Punkte, Versatz {}, Streuung {}.", m.anzahl, mm(m.versatz), mm(m.streuung).trim_start_matches('+')),
            "",
            None,
        ),
        _ => {}
    }
    if let Some(m) = &gilt {
        let weit = grenze_lage(a.a, b.a);
        if m.lage.is_some_and(|l| l > weit) {
            neu(
                Stufe::Klaeren,
                format!("Gleiche Punktnummern in „{nb}“ und „{na}“ liegen im Mittel {} m auseinander.", de(m.lage.unwrap(), 3)),
                "Bezugssystem, Maßstab und Stationierung prüfen.",
                None,
            );
        }
        let mut aus: Vec<_> = m.punkte.iter().filter(|p| (p.2 - m.versatz).abs() > grenze(m)).collect();
        if passt(m) && !aus.is_empty() {
            let n = aus.len();
            aus.sort_by(|p, q| (q.2 - m.versatz).abs().total_cmp(&(p.2 - m.versatz).abs()));
            let namen: Vec<String> = aus
                .iter()
                .take(3)
                .map(|p| format!("{} {}", if p.1.is_empty() { "ohne Nummer" } else { &p.1 }, mm(p.2 - m.versatz)))
                .collect();
            neu(
                Stufe::Hinweis,
                format!("{n} von {} Punkten weichen gegenüber „{na}“ stärker ab, zuerst {}.", m.anzahl, namen.join(", ")),
                "Diese Punkte einzeln prüfen.",
                None,
            );
        }
    }
    if let (Some(x), Some(y)) = (bekannt(zb), bekannt(za)) {
        if x != y {
            neu(
                Stufe::Sperre,
                format!("„{nb}“ nennt {}, „{na}“ nennt {}. Die Höhen sind so nicht vergleichbar.", x.name(), y.name()),
                "Beide im selben Höhensystem ausgeben lassen oder den an einem Festpunkt gemessenen Versatz mit Beleg eintragen.",
                None,
            );
        }
    }
    let weg = gilt.as_ref().map_or(Weg::Flaeche, |m| m.weg);
    Vergleich { mit: na.clone(), grenze: hoehengrenze(a.a, b.a, weg), mass: gilt }
}
fn grenze_lage(a: &Aufnahme, b: &Aufnahme) -> f64 {
    grenze(a, b, 0, LAGE_MIN)
}
fn bekannt(z: &Zuordnung) -> Option<Hoehensystem> {
    Some(z.hoehensystem).filter(|h| *h != Hoehensystem::Unbekannt)
}

/// Was sich ohne eine zweite Aufnahme sagen lässt.
fn allein(a: &Aufnahme, ziel: Option<Bezug>, befunde: &mut Vec<Befund>) {
    let (q, z) = (&*a.quelle, &a.zuordnung);
    let mut neu = |stufe, text: String, hilfe: &str, vorschlag| befunde.push(Befund { stufe, text, hilfe: hilfe.into(), vorschlag });
    let Some([lo, hi]) = q.rahmen() else { return };
    let metrisch = |b: Option<Bezug>, p: XY| match b {
        Some(b) => b.plausibel(p),
        None => Bezug::vermutet(p).into_iter().any(Bezug::metrisch),
    };
    let ecken = |z: &Zuordnung, b| metrisch(b, z.ort(lo)) && metrisch(b, z.ort(hi));
    let bezug = z.bezug.or(ziel.filter(|_| landes(z.ort(lo)) || landes(z.ort(hi))));
    let weit = weite(q, z);
    // Landeskoordinaten verraten vertauschte Achsen und falsche Einheiten.
    let anders: Vec<Zuordnung> = if ecken(z, bezug) || !(landes(z.ort(lo)) || landes(z.ort(hi))) {
        vec![]
    } else {
        lesarten(z).into_iter().filter(|n| ecken(n, bezug)).collect()
    };
    if let Some(n) = anders.first() {
        let system = bezug.map_or("Landeskoordinaten".into(), |b| b.text());
        neu(
            Stufe::Sperre,
            format!("Die Koordinaten von „{}“ passen so nicht zu {system}: {}.", a.name, unterschied(z, n)),
            "In UTM hat der Ostwert sechs und der Nordwert sieben Stellen vor dem Komma. Die Zuordnung berichtigen, die Datei selbst bleibt unverändert.",
            Some(vorschlag(a, n.clone())),
        );
    } else if z.bezug.is_some_and(|b| !b.plausibel(z.ort(lo)) || !b.plausibel(z.ort(hi))) {
        neu(
            Stufe::Sperre,
            format!("Die Koordinaten von „{}“ liegen außerhalb von {}.", a.name, z.bezug.unwrap().text()),
            "Das Bezugssystem prüfen. Örtliche Koordinaten auch als örtlich zuordnen.",
            None,
        );
    } else if weit > AUSDEHNUNG {
        neu(
            Stufe::Klaeren,
            format!("„{}“ wäre {} km groß. Für ein Grundstück spricht das für eine andere Einheit.", a.name, de(weit / 1000., 1)),
            "Die Einheit in der Datei nachsehen und zuordnen.",
            None,
        );
    }
    if q.hoehen().map(|h| z.hoehe(h).abs()).fold(0., f64::max) > 9000. {
        neu(Stufe::Sperre, format!("„{}“ enthält Höhen über 9000 m.", a.name), "Einheit und Spalten prüfen.", None);
    }
    if z.versatz != 0. {
        neu(Stufe::Hinweis, format!("Auf alle Höhen von „{}“ kommen {} m. Beleg: {}", a.name, de(z.versatz, 3), z.beleg), "", None);
    }
    if z.hoehensystem == Hoehensystem::Unbekannt {
        neu(Stufe::Hinweis, format!("Das Höhensystem von „{}“ ist nicht angegeben.", a.name), "Beim Vermessungsbüro erfragen und zuordnen.", None);
    }
    if q.einheit.is_none() && z.einheit == Einheit::Meter && z.art != Art::Festpunkte {
        neu(Stufe::Hinweis, format!("„{}“ nennt keine Einheit und ist in Metern gelesen.", a.name), "", None);
    }
    let unsicher = q.punkte.iter().filter(|p| p.loesung.is_some_and(|l| l != Loesung::Fix)).count();
    if unsicher > 0 {
        neu(
            Stufe::Klaeren,
            format!("{unsicher} GNSS-Punkte in „{}“ haben keine Fix-Lösung und können Dezimeter abweichen.", a.name),
            "Diese Punkte nachmessen lassen oder aus der Datei nehmen.",
            None,
        );
    }
    if a.genauigkeit().1 {
        let [_, h] = a.genauigkeit().0;
        neu(
            Stufe::Hinweis,
            format!("Die Messgenauigkeit von „{}“ ist nicht angegeben. Für den Vergleich gelten {} mm in der Höhe als Annahme.", a.name, de(h, 0)),
            "",
            None,
        );
    }
}
fn landes(p: XY) -> bool {
    p.iter().any(|x| x.abs() > einlesen::GROSS)
}

pub(crate) fn pruefen(a: &Aufnahme, andere: &[Aufnahme], ziel: Option<Bezug>) -> Pruefung {
    let mut p = Pruefung::default();
    allein(a, ziel, &mut p.befunde);
    if andere.is_empty() {
        p.befunde.push(Befund {
            stufe: Stufe::Hinweis,
            text: format!("Für „{}“ gibt es keine zweite Aufnahme. Ein Höhenversatz fällt so nicht auf.", a.name),
            hilfe: "Festpunkte oder eine unabhängige Messung einlesen.".into(),
            vorschlag: None,
        });
    }
    let b = Seite::neu(a);
    for x in andere {
        let v = vergleichen(&b, &Seite::neu(x), &mut p.befunde);
        p.vergleiche.push(v);
    }
    // Derselbe Vorschlag aus mehreren Vergleichen genügt einmal.
    let mut da: Vec<Vorschlag> = vec![];
    p.befunde.retain(|b| match &b.vorschlag {
        Some(v) if da.contains(v) => false,
        Some(v) => {
            da.push(v.clone());
            true
        }
        None => true,
    });
    p.befunde.sort_by_key(|b| std::cmp::Reverse(b.stufe));
    p
}
