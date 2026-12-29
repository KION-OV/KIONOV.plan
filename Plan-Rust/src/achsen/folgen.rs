//! Gebundene Bauteile rücken mit ihrer Achse, in allen Geschossen zugleich.
//! Danach folgen Maße, Raumkonturen, Plattenränder und Dächer. Lässt sich ein Bauteil
//! nicht mitführen, bleibt der bisherige Stand vollständig erhalten.
use super::bindung::{orte, ziel, Glied, Ort};
use super::{GENAU, R};
use crate::baukoerper::gruendung::Form;
use crate::detail::Book;
use crate::kern::{self, Doc, Item, Kind, Op, Pt};
use crate::platte::decke;
use std::collections::{BTreeMap, BTreeSet};

/// Was sich mit den Achsen bewegt hat.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Folgen {
    pub waende: usize,
    pub stuetzen: usize,
    pub traeger: usize,
    pub fundamente: usize,
    pub platten: usize,
    pub daecher: usize,
    pub geschosse: BTreeSet<usize>,
    /// Was stehen bleibt und einen Blick braucht.
    pub hinweise: Vec<String>,
}
impl Folgen {
    /// Zählt für die Vorschau, ohne das Modell zu ändern.
    pub(crate) fn zaehlen(ziele: &BTreeMap<Glied, Vec<Pt>>, orte: &BTreeMap<Glied, Ort>) -> Self {
        let mut f = Self::default();
        for g in ziele.keys() {
            *match g {
                Glied::Wand(_) => &mut f.waende,
                Glied::Stuetze(_) => &mut f.stuetzen,
                Glied::Traeger(_) => &mut f.traeger,
                Glied::Fundament(_) => &mut f.fundamente,
            } += 1;
            f.geschosse.extend(orte.get(g).map(|o| o.ebene));
        }
        f
    }
    pub(crate) fn bauteile(&self) -> usize {
        self.waende + self.stuetzen + self.traeger + self.fundamente
    }
    /// „12 Stützen und 9 Wände in 3 Geschossen“.
    pub(crate) fn text(&self) -> String {
        let n = |n: usize, eins: &str, viele: &str| match n {
            0 => None,
            1 => Some(format!("1 {eins}")),
            n => Some(format!("{n} {viele}")),
        };
        let teile: Vec<String> = [
            n(self.stuetzen, "Stütze", "Stützen"),
            n(self.waende, "Wand", "Wände"),
            n(self.traeger, "Träger", "Träger"),
            n(self.fundamente, "Fundament", "Fundamente"),
            n(self.daecher, "Dach", "Dächer"),
        ]
        .into_iter()
        .flatten()
        .collect();
        let liste = match teile.split_last() {
            None => return "kein Bauteil rückt mit".into(),
            Some((letztes, [])) => letztes.clone(),
            Some((letztes, rest)) => format!("{} und {letztes}", rest.join(", ")),
        };
        let verb = if self.bauteile() + self.daecher == 1 { "rückt" } else { "rücken" };
        match self.geschosse.len() {
            0 | 1 => format!("{liste} {verb} mit"),
            g => format!("{liste} {verb} in {g} Geschossen mit"),
        }
    }
}

/// Neue Punkte aller Bauteile, die sich mit den Achsen in `book` gegenüber
/// `alt` bewegen. Reine Rechnung, auch für die Vorschau beim Ziehen.
pub(crate) fn ziele(alt: &super::Achsraster, neu: &super::Achsraster, orte: &BTreeMap<Glied, Ort>) -> BTreeMap<Glied, Vec<Pt>> {
    let (vor, nach) = (alt.linien(), neu.linien());
    let bewegt = |p: &[Pt], q: &[Pt]| p.iter().zip(q).any(|(a, b)| a.dist(*b) > 1e-9);
    neu.bindungen
        .iter()
        .filter_map(|(g, b)| {
            let o = orte.get(g)?;
            let q: Vec<Pt> = o.punkte.iter().zip(&b.punkte).map(|(p, h)| ziel(*p, h, &vor, &nach)).collect();
            bewegt(&o.punkte, &q).then(|| (g.clone(), q))
        })
        .collect()
}

fn plan<'a>(doc: &'a mut Doc, book: &'a mut Book, i: usize) -> &'a mut Doc {
    match &mut book.house {
        Some(h) if h.active != i => &mut h.levels[i].plan,
        _ => doc,
    }
}
fn ebenen(book: &Book) -> usize {
    book.house.as_ref().map_or(1, |h| h.levels.len())
}
/// Dieselben Ecken, gleich in welcher Reihenfolge.
fn gleich(a: &[Pt], b: &[Pt]) -> bool {
    a.len() == b.len() && a.iter().all(|p| b.iter().any(|q| p.dist(*q) < GENAU))
}

/// Zieht `doc` und `book` auf die Achsen in `book.achsen` nach. `alt_doc` und
/// `alt_book` sind der Stand davor.
pub(crate) fn nachziehen(alt_doc: &Doc, alt_book: &Book, doc: &mut Doc, book: &mut Book) -> R<Folgen> {
    let vorher = orte(alt_doc, alt_book);
    let neu = ziele(&alt_book.achsen, &book.achsen, &vorher);
    let mut f = Folgen::default();
    if neu.is_empty() {
        return Ok(f);
    }
    // Wände je Geschoss. Öffnungen behalten den Abstand vom Wandanfang.
    let mut waende: BTreeMap<usize, Vec<(u32, &Vec<Pt>)>> = BTreeMap::new();
    let mut stuetzen: BTreeMap<u32, Pt> = BTreeMap::new();
    for (g, p) in &neu {
        let ebene = vorher[g].ebene;
        f.geschosse.insert(ebene);
        match g {
            Glied::Wand(id) => waende.entry(ebene).or_default().push((*id, p)),
            Glied::Stuetze(id) => {
                if let Some(s) = book.tragwerk.stuetzen.get_mut(id) {
                    stuetzen.insert(*id, p[0] - s.fuss);
                    s.fuss = p[0];
                    f.stuetzen += 1;
                }
            }
            Glied::Traeger(_) => {}
            Glied::Fundament(id) => {
                if let Some(x) = book.volumes.footings.items.iter_mut().find(|x| x.id == *id) {
                    match x.form {
                        Form::Pad => {
                            let d = p[0] - (x.a + x.b) * 0.5;
                            (x.a, x.b) = (x.a + d, x.b + d);
                        }
                        Form::Strip => (x.a, x.b) = (p[0], p[1]),
                    }
                    f.fundamente += 1;
                }
            }
        }
    }
    // Ein Trägerende auf einer Stütze geht mit ihr, sonst mit seiner Achse.
    for t in book.tragwerk.traeger.values_mut() {
        let eigen = neu.get(&Glied::Traeger(t.id));
        let ende = |i: usize, p: Pt, stuetze: Option<u32>| {
            let mit = stuetze.and_then(|s| stuetzen.get(&s)).map(|d| p + *d);
            mit.or_else(|| eigen.map(|e| e[i])).unwrap_or(p)
        };
        let (a, b) = (ende(0, t.a, t.von), ende(1, t.b, t.bis));
        if a.dist(t.a) > 1e-9 || b.dist(t.b) > 1e-9 {
            (t.a, t.b) = (a, b);
            f.traeger += 1;
            f.geschosse.insert(t.ebene);
        }
    }
    let h = crate::stuetze::Hoehen::aus(book);
    book.tragwerk.pruefe(&h).map_err(|e| format!("Die Achse lässt sich nicht verschieben. {e}"))?;
    let geaendert: BTreeSet<usize> = waende.keys().copied().collect();
    for (i, liste) in waende {
        let d = plan(doc, book, i);
        f.waende += liste.len();
        *d = waende_setzen(d, &liste)?;
        let stehen = anschluesse(d, &liste, &vorher);
        if stehen > 0 {
            let was = if stehen == 1 { "1 freie Wand endet" } else { "freie Wände enden" };
            let zahl = if stehen == 1 { String::new() } else { format!("{stehen} ") };
            f.hinweise.push(format!(
                "{}: {zahl}{was} an einer verschobenen Wand und bleibt stehen. Zum Mitführen an die Achse binden.",
                book.level_name(i)
            ));
        }
    }
    if let Some(h) = &book.house {
        h.check(doc)?;
    }
    crate::bindungen::follow(alt_doc, alt_book, doc, book)
        .map_err(|e| format!("Ein festgelegtes Maß passt nicht mehr. {e} Das Maß zuerst lösen."))?;
    gehalten(doc, book, &neu)?;
    for &i in &geaendert {
        let vor = alt_book.house.as_ref().map_or(alt_doc, |h| h.doc(alt_doc, i)).clone();
        let nach = book.house.as_ref().map_or(&*doc, |h| h.doc(doc, i)).clone();
        crate::teilgeschoss::folgen::nachfuehren(&vor, &nach, book, i);
    }
    platten(alt_doc, alt_book, doc, book, &geaendert, &mut f)?;
    if !geaendert.is_empty() {
        let (n, hinweise) = crate::baukoerper::dach::nachzug::nachfuehren(alt_doc, alt_book, doc, book);
        f.daecher = n;
        f.hinweise.extend(hinweise);
    }
    Ok(f)
}

fn waende_setzen(d: &Doc, liste: &[(u32, &Vec<Pt>)]) -> R<Doc> {
    let mut ops = Vec::new();
    // Gezeichnete Maße an den Wandenden gehen mit.
    let mut punkte: Vec<(Pt, Pt)> = Vec::new();
    for (id, p) in liste {
        let Some(w) = d.items.iter().find(|w| w.id == *id) else { continue };
        punkte.extend([(w.a, p[0]), (w.b, p[1])]);
        ops.push(Op::Set { item: Item { a: p[0], b: p[1], ..w.clone() } });
    }
    let folgt = |p: Pt| punkte.iter().find(|(q, _)| q.dist(p) < GENAU).map_or(p, |(_, n)| *n);
    for m in d.items.iter().filter(|m| m.kind == Kind::Dim) {
        let (a, b) = (folgt(m.a), folgt(m.b));
        if a != m.a || b != m.b {
            ops.push(Op::Set { item: Item { a, b, ..m.clone() } });
        }
    }
    kern::apply(d, &ops).map_err(|e| format!("Die Achse lässt sich nicht verschieben. {e}"))
}

/// Freie Wände, die vorher an einer verschobenen Wand endeten.
fn anschluesse(d: &Doc, liste: &[(u32, &Vec<Pt>)], vorher: &BTreeMap<Glied, Ort>) -> usize {
    let bewegt: BTreeSet<u32> = liste.iter().map(|x| x.0).collect();
    let alt: Vec<(&[Pt], &Vec<Pt>)> =
        liste.iter().filter_map(|(id, p)| Some((vorher.get(&Glied::Wand(*id))?.punkte.as_slice(), *p))).collect();
    let auf = |p: Pt, s: &[Pt]| {
        let (a, b) = (s[0], s[1]);
        (a.dist(p) + p.dist(b) - a.dist(b)).abs() < GENAU
    };
    d.items
        .iter()
        .filter(|w| w.kind == Kind::Wall && !bewegt.contains(&w.id))
        .filter(|w| [w.a, w.b].iter().any(|p| alt.iter().any(|(v, n)| auf(*p, v) && !auf(*p, n))))
        .count()
}

/// Ein festes Maß darf eine gebundene Wand nicht unbemerkt zurückhalten.
fn gehalten(doc: &Doc, book: &Book, neu: &BTreeMap<Glied, Vec<Pt>>) -> R<()> {
    if book.constraints.is_empty() {
        return Ok(());
    }
    let jetzt = orte(doc, book);
    for (g, soll) in neu.iter().filter(|(g, _)| matches!(g, Glied::Wand(_))) {
        if jetzt.get(g).is_some_and(|o| o.punkte.iter().zip(soll).any(|(a, b)| a.dist(*b) > GENAU)) {
            return Err(format!("Ein festgelegtes Maß hält {} zurück. Zuerst das Maß oder die Achsbindung lösen.", g.titel(book)));
        }
    }
    Ok(())
}

/// Plattenränder folgen, wenn sie vorher genau auf den Außenwänden lagen.
fn platten(alt_doc: &Doc, alt_book: &Book, doc: &Doc, book: &mut Book, geaendert: &BTreeSet<usize>, f: &mut Folgen) -> R<()> {
    let n = ebenen(book);
    let kontur = |d: &Doc, b: &Book, i: usize| crate::baukoerper::wandform::rand::umriss(b.house.as_ref().map_or(d, |h| h.doc(d, i)), b).ok();
    let mut paare: Vec<Option<(Vec<Pt>, Vec<Pt>)>> = Vec::new();
    for i in 0..n {
        paare.push(geaendert.contains(&i).then(|| Some((kontur(alt_doc, alt_book, i)?, kontur(doc, book, i)?))).flatten());
    }
    // Die Platte liegt unter ihrem Geschoss und über dem darunter.
    let folgt = |i: usize, k: &[Pt]| -> Option<Vec<Pt>> {
        [Some(i), i.checked_sub(1)]
            .into_iter()
            .flatten()
            .find_map(|j| paare.get(j)?.as_ref().filter(|(alt, neu)| gleich(alt, k) && !gleich(neu, k)).map(|x| x.1.clone()))
    };
    // Nur ein geänderter oder unklarer Umriss betrifft den Plattenrand.
    let anders = |i: usize| geaendert.contains(&i) && paare[i].as_ref().is_none_or(|(a, b)| !gleich(a, b));
    let mut offen = Vec::new();
    if let Some(h) = &mut book.house {
        for i in 0..n {
            if let Some(k) = folgt(i, &h.levels[i].plate.outline) {
                h.levels[i].plate.outline = k;
                f.platten += 1;
            } else if anders(i) {
                offen.push(i);
            }
        }
        if let Some(k) = folgt(n, &h.roof.outline).or_else(|| folgt(n - 1, &h.roof.outline)) {
            h.roof.outline = k;
            f.platten += 1;
        }
        h.check(doc)?;
    }
    if !offen.is_empty() {
        let namen: Vec<String> = offen.into_iter().map(|i| book.level_name(i)).collect();
        f.hinweise.push(format!(
            "{}: Der Plattenrand lag nicht genau auf den Außenwänden und bleibt stehen. Den Rand unter „Geschosse anordnen“ prüfen.",
            namen.join(", ")
        ));
    }
    let ziele: Vec<(u32, Vec<Pt>)> = book
        .decken
        .liste
        .values()
        .filter_map(|d| Some((d.id, folgt(d.ebene, &d.kontur).or_else(|| folgt(d.ebene + 1, &d.kontur))?)))
        .collect();
    for (id, k) in ziele {
        let a = decke::Auftrag::Kontur { decke: id, kontur: decke::werkzeug::ausrichten(k) };
        match a.anwenden(&book.decken) {
            Ok((neu, _)) => {
                book.decken = neu;
                f.platten += 1;
            }
            Err(e) => f.hinweise.push(format!("Decke D-{id:02} folgt nicht. {e}")),
        }
    }
    Ok(())
}
