//! Bindung von Wänden, Stützen, Trägern und Fundamenten an Achsen. Jeder
//! Bezugspunkt eines Bauteils hängt an höchstens zwei Achsen, die sich
//! schneiden, und behält seinen Abstand zu ihnen.
use super::{loesen, punktprodukt, zahl, Achsraster, Linie, GENAU, R};
use crate::baukoerper::gruendung::Form;
use crate::detail::Book;
use crate::kern::{Doc, Kind, Pt};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Von Hand verschobene Bauteile bleiben bis zu diesem Abstand gebunden.
pub(crate) const HALTEWEITE: f64 = 1.;

/// Ein Bauteil, das an Achsen hängen kann.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(into = "String", try_from = "String")]
pub(crate) enum Glied {
    Wand(u32),
    Stuetze(u32),
    Traeger(u32),
    /// Streifen- oder Einzelfundament ohne Wandbindung.
    Fundament(String),
}
impl Glied {
    pub(crate) fn kennung(&self) -> String {
        match self {
            Self::Wand(id) => format!("W-{id:02}"),
            Self::Stuetze(id) => format!("S-{id:02}"),
            Self::Traeger(id) => format!("T-{id:02}"),
            Self::Fundament(id) => format!("F-{id}"),
        }
    }
    /// Lesbarer Name. Fundamente heißen nach ihrer Bezeichnung im Projekt.
    pub(crate) fn titel(&self, book: &Book) -> String {
        match self {
            Self::Wand(_) => format!("Wand {}", self.kennung()),
            Self::Stuetze(_) => format!("Stütze {}", self.kennung()),
            Self::Traeger(_) => format!("Träger {}", self.kennung()),
            Self::Fundament(id) => {
                let f = book.volumes.footings.items.iter().find(|f| f.id == *id);
                format!("Fundament {}", f.map_or(id.as_str(), |f| f.label.as_str()))
            }
        }
    }
}
impl From<Glied> for String {
    fn from(g: Glied) -> Self {
        g.kennung()
    }
}
impl TryFrom<String> for Glied {
    type Error = String;
    fn try_from(t: String) -> R<Self> {
        let fehler = || format!("„{t}“ ist keine Bauteilkennung. Beispiele: W-03, S-12, T-01.");
        let (art, rest) = t.split_once('-').ok_or_else(fehler)?;
        let nr = || rest.parse::<u32>().ok().filter(|n| *n > 0).ok_or_else(fehler);
        Ok(match art {
            "W" => Self::Wand(nr()?),
            "S" => Self::Stuetze(nr()?),
            "T" => Self::Traeger(nr()?),
            "F" if !rest.is_empty() => Self::Fundament(rest.into()),
            _ => return Err(fehler()),
        })
    }
}

/// Ein Punkt steht im Abstand `abstand` von der Achse, positiv zu höheren
/// Achsen hin.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Halt {
    pub achse: u32,
    #[serde(default, skip_serializing_if = "null")]
    pub abstand: f64,
}
fn null(v: &f64) -> bool {
    *v == 0.
}

/// Halte je Bezugspunkt. Wand, Träger und Streifenfundament haben Anfang und
/// Ende, Stütze und Einzelfundament ihre Mitte.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Bindung {
    pub punkte: Vec<Vec<Halt>>,
}
impl Bindung {
    pub(crate) fn achsen(&self) -> impl Iterator<Item = u32> + '_ {
        self.punkte.iter().flatten().map(|h| h.achse)
    }
    pub(crate) fn leer(&self) -> bool {
        self.punkte.iter().all(Vec::is_empty)
    }
    pub(super) fn pruefe(&self, g: &Glied, achsen: &BTreeSet<u32>) -> R<()> {
        let soll = match g {
            Glied::Stuetze(_) => 1..=1,
            Glied::Fundament(_) => 1..=2,
            _ => 2..=2,
        };
        if !soll.contains(&self.punkte.len()) || self.leer() {
            return Err(format!("{}: Die Bindung an die Achsen ist unvollständig.", g.kennung()));
        }
        for p in &self.punkte {
            if p.len() > 2 || (p.len() == 2 && p[0].achse == p[1].achse) {
                return Err(format!("{}: Ein Punkt hängt an höchstens zwei verschiedenen Achsen.", g.kennung()));
            }
            for h in p {
                if !achsen.contains(&h.achse) {
                    return Err(format!("{}: Die gebundene Achse fehlt.", g.kennung()));
                }
                if !h.abstand.is_finite() || h.abstand.abs() > 100. {
                    return Err(format!("{}: Der Abstand zur Achse ist keine gültige Länge.", g.kennung()));
                }
            }
        }
        Ok(())
    }
    /// Achsen der Bindung mit Abstand, etwa „5 · A bis 5 · D“.
    pub(crate) fn text(&self, a: &Achsraster) -> String {
        let namen: BTreeMap<u32, &str> = a.alle().map(|(_, _, x, _)| (x.id, x.name.as_str())).collect();
        let punkt = |p: &Vec<Halt>| {
            let t: Vec<String> = p
                .iter()
                .map(|h| {
                    let n = namen.get(&h.achse).copied().unwrap_or("?");
                    if h.abstand.abs() < GENAU {
                        n.to_owned()
                    } else {
                        format!("{n} {} {} m", if h.abstand < 0. { "−" } else { "+" }, zahl(h.abstand.abs(), 3))
                    }
                })
                .collect();
            if t.is_empty() {
                "frei".into()
            } else {
                t.join(" · ")
            }
        };
        self.punkte.iter().map(punkt).collect::<Vec<_>>().join(" bis ")
    }
}

/// Geschoss und Bezugspunkte eines Bauteils.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Ort {
    pub ebene: usize,
    pub punkte: Vec<Pt>,
}

/// Alle Bauteile, die an Achsen hängen können. Fundamente mit Wandbindung
/// folgen ihrer Wand und fehlen hier.
pub(crate) fn orte(doc: &Doc, book: &Book) -> BTreeMap<Glied, Ort> {
    let mut out = BTreeMap::new();
    let n = book.house.as_ref().map_or(1, |h| h.levels.len());
    for i in 0..n {
        let d = book.house.as_ref().map_or(doc, |h| h.doc(doc, i));
        for w in d.items.iter().filter(|w| w.kind == Kind::Wall) {
            out.insert(Glied::Wand(w.id), Ort { ebene: i, punkte: vec![w.a, w.b] });
        }
    }
    for s in book.tragwerk.stuetzen.values() {
        out.insert(Glied::Stuetze(s.id), Ort { ebene: s.ebene, punkte: vec![s.fuss] });
    }
    for t in book.tragwerk.traeger.values() {
        out.insert(Glied::Traeger(t.id), Ort { ebene: t.ebene, punkte: vec![t.a, t.b] });
    }
    for f in book.volumes.footings.items.iter().filter(|f| f.tie.is_none()) {
        let punkte = match f.form {
            Form::Pad => vec![(f.a + f.b) * 0.5],
            Form::Strip => vec![f.a, f.b],
        };
        let ebene = f.base.resolve(book).map_or(0, |r| r.level);
        out.insert(Glied::Fundament(f.id.clone()), Ort { ebene, punkte });
    }
    out
}

/// Die nächsten Achsen an einem Punkt, höchstens zwei, die sich schneiden.
/// Verlängerungen über die gezeichnete Linie hinaus zählen nicht.
pub(crate) fn halte(a: &BTreeMap<u32, Linie>, p: Pt, bis: f64) -> Vec<Halt> {
    let mut nahe: Vec<(f64, u32)> = a
        .iter()
        .filter(|(_, l)| l.daneben(p))
        .map(|(id, l)| (l.abstand(p), *id))
        .filter(|(d, _)| d.abs() <= bis.max(GENAU))
        .collect();
    nahe.sort_by(|x, y| x.0.abs().total_cmp(&y.0.abs()).then(x.1.cmp(&y.1)));
    let mut out: Vec<Halt> = Vec::new();
    for (d, id) in nahe {
        if out.iter().all(|h| !a[&h.achse].parallel(&a[&id])) {
            out.push(Halt { achse: id, abstand: if d.abs() <= GENAU { 0. } else { d } });
        }
        if out.len() == 2 {
            break;
        }
    }
    out.sort_by_key(|h| h.achse);
    out
}
/// Bindung aller Punkte, falls mindestens einer eine Achse findet.
pub(crate) fn binden(a: &BTreeMap<u32, Linie>, o: &Ort, bis: f64) -> Option<Bindung> {
    let b = Bindung { punkte: o.punkte.iter().map(|p| halte(a, *p, bis)).collect() };
    (!b.leer()).then_some(b)
}

/// Neue Lage eines gebundenen Punkts. Ohne geänderte Achse bleibt er stehen.
pub(crate) fn ziel(p: Pt, h: &[Halt], alt: &BTreeMap<u32, Linie>, neu: &BTreeMap<u32, Linie>) -> Pt {
    let gerade = |h: &Halt| neu.get(&h.achse).map(|l| (l.n, l.c + h.abstand));
    let bewegt = h.iter().any(|h| match (alt.get(&h.achse), neu.get(&h.achse)) {
        (Some(a), Some(n)) => a.n != n.n || a.c != n.c,
        _ => false,
    });
    if !bewegt {
        return p;
    }
    let g: Vec<(Pt, f64)> = h.iter().filter_map(gerade).collect();
    match g[..] {
        [a, b] => loesen(a, b).unwrap_or(p),
        // An nur einer Achse: quer dazu mitrücken, entlang der Achse bleiben.
        [(n, c)] => p + n * (c - punktprodukt(n, p)),
        _ => p,
    }
}

/// Hält die Bindungen nach jeder Änderung aktuell. Gelöschte Bauteile
/// verlieren sie. Von Hand verschobene behalten ihre Achse mit dem neuen
/// Abstand oder wechseln auf die Achse, auf der sie jetzt genau liegen. Neue
/// Bauteile auf Achsen und Kopien gebundener Bauteile werden gebunden.
pub(crate) fn abgleichen(alt_doc: &Doc, alt_book: &Book, doc: &Doc, book: &mut Book) {
    if book.achsen.raster.is_empty() {
        book.achsen.bindungen.clear();
        return;
    }
    let gleich = alt_book.achsen == book.achsen
        && alt_doc == doc
        && alt_book.house == book.house
        && alt_book.tragwerk == book.tragwerk
        && alt_book.volumes.footings == book.volumes.footings;
    if gleich {
        return;
    }
    let linien = book.achsen.linien();
    let (vor, nach) = (orte(alt_doc, alt_book), orte(doc, book));
    let mut b = std::mem::take(&mut book.achsen.bindungen);
    b.retain(|g, _| nach.contains_key(g));
    for (g, bindung) in &mut b {
        let o = &nach[g];
        bindung.punkte.resize(o.punkte.len(), Vec::new());
        for (h, p) in bindung.punkte.iter_mut().zip(&o.punkte) {
            let passt = h.iter().all(|h| linien.get(&h.achse).is_some_and(|l| (l.abstand(*p) - h.abstand).abs() <= GENAU));
            if passt && !(h.is_empty() && vor.get(g) != Some(o)) {
                continue;
            }
            let genau = halte(&linien, *p, 0.);
            let mut neu = genau;
            for x in h.iter() {
                let Some(l) = linien.get(&x.achse) else { continue };
                let d = l.abstand(*p);
                if neu.len() < 2 && d.abs() <= HALTEWEITE && neu.iter().all(|n| !linien[&n.achse].parallel(l)) {
                    neu.push(Halt { achse: x.achse, abstand: d });
                }
            }
            neu.sort_by_key(|h| h.achse);
            *h = neu;
        }
    }
    b.retain(|_, x| !x.leer());
    // Kopien übernehmen auch den Abstand zur Achse, etwa bei einem neuen Geschoss.
    let mut muster: Vec<(&Ort, &Bindung)> = Vec::new();
    let neue: Vec<&Glied> = nach.keys().filter(|g| !b.contains_key(*g) && vor.get(*g) != nach.get(*g)).collect();
    if neue.iter().any(|g| !vor.contains_key(*g)) {
        muster.extend(b.iter().map(|(g, x)| (&nach[g], x)));
    }
    let mut dazu = Vec::new();
    for g in neue {
        let o = &nach[g];
        let kopie = || {
            let gleich = |q: &Ort| q.punkte.len() == o.punkte.len() && q.punkte.iter().zip(&o.punkte).all(|(a, b)| a.dist(*b) < GENAU);
            muster.iter().find(|(q, _)| !vor.contains_key(g) && gleich(q)).map(|(_, x)| (*x).clone())
        };
        let selbst = || book.achsen.automatisch.then(|| binden(&linien, o, 0.)).flatten();
        if let Some(x) = kopie().or_else(selbst) {
            dazu.push((g.clone(), x));
        }
    }
    b.extend(dazu);
    book.achsen.bindungen = b;
}

/// Freie Fundamente eines Geschosses mit ihrem Umriss im Grundriss.
pub(crate) fn fundamente(book: &Book, ebene: usize) -> Vec<(Glied, [Pt; 4])> {
    let frei = book.volumes.footings.items.iter().filter(|f| f.tie.is_none());
    frei.filter(|f| f.base.resolve(book).map_or(0, |r| r.level) == ebene)
        .map(|f| {
            let u = (f.b - f.a) * (1. / f.a.dist(f.b).max(1e-9));
            let q = Pt::new(-u.y, u.x) * (f.width * 0.5);
            (Glied::Fundament(f.id.clone()), [f.a + q, f.b + q, f.b - q, f.a - q])
        })
        .collect()
}
/// Freies Fundament unter einem Punkt.
pub(crate) fn fundament_bei(book: &Book, ebene: usize, p: Pt) -> Option<Glied> {
    fundamente(book, ebene).into_iter().find(|(_, u)| crate::baukoerper::dach::innen(u, p)).map(|x| x.0)
}
