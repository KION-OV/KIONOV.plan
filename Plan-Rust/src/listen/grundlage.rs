//! Räume im Entwurf und im festgehaltenen Bestand mit den Öffnungen in ihren
//! Wänden. Raumbuch, Tür- und Fensterliste lesen denselben Stand.
use crate::brandschutz::formen::{self, Formen};
use crate::detail::Book;
use crate::kern::{Doc, Item, Kind, Pt};
use crate::phasen::vergleich::{self, Vergleich, Wechsel};
use crate::raeume::Raum;
use crate::raumdaten::{stamps, Info};

/// Kleinere Abweichungen zweier Raumumrisse gelten als gleich, in m².
const GLEICH: f64 = 1e-4;

/// Öffnung in einer Wand des Raums.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Anschluss {
    pub kennung: String,
    pub item: Item,
    /// Wie viele Wandseiten des Raums die Öffnung unterbricht. Zwei bei einem
    /// Wandstück, das frei im Raum endet.
    pub seiten: usize,
}
/// Raum mit seinem Bezug.
pub(super) struct Raumbild {
    pub ix: Option<usize>,
    pub schluessel: String,
    /// Fehlt bei Räumen, die es nur im Bestand gab.
    pub info: Option<Info>,
    pub raum: Raum,
    pub form: Formen,
    pub oeffnungen: Vec<Anschluss>,
}
/// Verhältnis eines Raums zu seinem Gegenüber im anderen Stand.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Paar {
    Gleich(usize),
    Anders(usize),
    Keins,
}

pub(super) struct Stand<'a> {
    pub doc: &'a Doc,
    pub book: &'a Book,
    pub vergleich: Option<Vergleich>,
    pub raeume: Vec<Raumbild>,
    pub alte: Vec<Raumbild>,
    /// Zu jedem Raum im Entwurf der alte Raum und umgekehrt.
    pub paare: Vec<Paar>,
    pub paare_alt: Vec<Paar>,
}

/// Grundriss eines Geschosses im Entwurf.
pub(crate) fn plan<'a>(doc: &'a Doc, book: &'a Book, ix: usize) -> &'a Doc {
    match &book.house {
        Some(h) if !h.levels.is_empty() => h.doc(doc, ix),
        _ => doc,
    }
}
pub(super) fn ebenen(book: &Book) -> usize {
    book.house.as_ref().map_or(1, |h| h.levels.len().max(1))
}
/// Punkte knapp vor beiden Wandseiten der Öffnung.
pub(super) fn seiten(o: &Item, wand: &Item) -> [Pt; 2] {
    let mitte = (o.a + o.b) * 0.5;
    let u = (wand.b - wand.a) * (1. / wand.a.dist(wand.b).max(1e-9));
    let quer = Pt::new(-u.y, u.x) * (wand.thick * 0.5 + 0.05);
    [mitte + quer, mitte - quer]
}

fn anschluesse(d: &Doc, book: Option<&Book>, form: &Formen, kennung: &dyn Fn(u32) -> String) -> Vec<Anschluss> {
    let mut out: Vec<Anschluss> = Vec::new();
    for o in d.items.iter().filter(|i| i.kind.is_opening()) {
        let Some(wand) = d.items.iter().find(|w| w.id == o.host && w.kind == Kind::Wall) else { continue };
        // BIM-48: Auf einem Bogen liegt die Öffnung neben der Zeichenachse.
        let bogen = book.and_then(|b| crate::raeume::vor_oeffnung(b, wand, o));
        let n = bogen.unwrap_or_else(|| seiten(o, wand)).into_iter().filter(|p| formen::enthaelt(form, *p)).count();
        if n > 0 {
            out.push(Anschluss { kennung: kennung(o.id), item: o.clone(), seiten: n });
        }
    }
    out.sort_by_key(|a| (a.item.kind != Kind::Door, a.item.id));
    out
}

impl<'a> Stand<'a> {
    pub fn lesen(doc: &'a Doc, book: &'a Book) -> Self {
        let vergleich = vergleich::lesen(doc, book);
        let mut raeume = Vec::new();
        for ix in 0..ebenen(book) {
            let d = plan(doc, book, ix);
            let kennung = |id: u32| book.identity.key(&format!("item/{id}"));
            // Die Stempel brauchen alle Räume, auch die ohne Innenkante.
            let alle = crate::raeume::im_modell(d, book); // BIM-48
            let stempel = stamps(book, ix, &alle);
            for (raum, s) in alle.into_iter().zip(stempel) {
                let form = formen::aus(&raum.punkte);
                let oeffnungen = anschluesse(d, Some(book), &form, &kennung);
                raeume.push(Raumbild { ix: Some(ix), schluessel: s.key, info: Some(s.info), raum, form, oeffnungen });
            }
        }
        let mut alte = Vec::new();
        for g in vergleich.iter().flat_map(|v| &v.geschosse) {
            let v = vergleich.as_ref().expect("Bestand");
            let kennung = |id: u32| {
                let hier = |o: &&vergleich::Oeffnung| o.item.id == id && o.ix == g.ix;
                v.alt.iter().find(hier).map_or_else(|| format!("item/{id}"), |o| o.kennung.clone())
            };
            for (i, raum) in crate::raeume::erkennen(&g.doc).into_iter().enumerate() {
                let form = formen::aus(&raum.punkte);
                let oeffnungen = anschluesse(&g.doc, None, &form, &kennung);
                let schluessel = format!("{}/raum-{:02}", g.kennung, i + 1);
                alte.push(Raumbild { ix: g.ix, schluessel, info: None, raum, form, oeffnungen });
            }
        }
        let (paare, paare_alt) = zuordnen(vergleich.as_ref(), &raeume, &mut alte);
        Self { doc, book, vergleich, raeume, alte, paare, paare_alt }
    }
    /// Name des Raums auf jeder Seite einer Öffnung.
    pub fn raumbezug(&self, neu: bool, kennung: &str) -> String {
        let von = if neu { &self.raeume } else { &self.alte };
        let mut namen = Vec::new();
        for r in von {
            if let Some(o) = r.oeffnungen.iter().find(|o| o.kennung == kennung) {
                let name = r.info.as_ref().map_or_else(|| "Raum im Bestand".to_owned(), Info::label);
                namen.extend(std::iter::repeat_n(name, o.seiten));
            }
        }
        if namen.is_empty() {
            return String::new();
        }
        if namen.len() == 1 {
            namen.push("ohne Raum".into());
        }
        namen.join(" / ")
    }
}

/// Alte und neue Räume nach der größten gemeinsamen Fläche. Ein Paar teilt
/// mindestens die Hälfte des kleineren Raums.
fn zuordnen(v: Option<&Vergleich>, neu: &[Raumbild], alt: &mut [Raumbild]) -> (Vec<Paar>, Vec<Paar>) {
    let (mut pn, mut pa) = (vec![Paar::Keins; neu.len()], vec![Paar::Keins; alt.len()]);
    let Some(v) = v else { return (pn, pa) };
    let mut paare = Vec::new();
    for (i, a) in alt.iter().enumerate() {
        for (j, n) in neu.iter().enumerate().filter(|(_, n)| a.ix.is_some() && n.ix == a.ix) {
            let gemeinsam = formen::flaeche(&formen::schnitt(&a.form, &n.form));
            let (fa, fn_) = (formen::flaeche(&a.form), formen::flaeche(&n.form));
            if gemeinsam > 0.01 && gemeinsam >= 0.5 * fa.min(fn_) - 1e-9 {
                paare.push((gemeinsam, i, j, fa + fn_ - 2. * gemeinsam < GLEICH));
            }
        }
    }
    paare.sort_by(|x, y| y.0.total_cmp(&x.0).then((x.1, x.2).cmp(&(y.1, y.2))));
    for (_, i, j, umriss) in paare {
        if pa[i] != Paar::Keins || pn[j] != Paar::Keins {
            continue;
        }
        let kennungen = |r: &Raumbild| r.oeffnungen.iter().map(|o| o.kennung.clone()).collect::<Vec<_>>();
        let bleiben = neu[j].oeffnungen.iter().all(|o| v.neue(&o.kennung).is_some_and(|x| x.wechsel == Wechsel::Bleibt));
        let mut gleich = umriss && bleiben;
        if gleich {
            let (mut a, mut b) = (kennungen(&alt[i]), kennungen(&neu[j]));
            a.sort();
            b.sort();
            gleich = a == b;
        }
        (pa[i], pn[j]) = if gleich { (Paar::Gleich(j), Paar::Gleich(i)) } else { (Paar::Anders(j), Paar::Anders(i)) };
        // Der alte Raum behält Nummer und Namen des heutigen.
        alt[i].schluessel = neu[j].schluessel.clone();
        alt[i].info = neu[j].info.clone();
    }
    (pn, pa)
}
