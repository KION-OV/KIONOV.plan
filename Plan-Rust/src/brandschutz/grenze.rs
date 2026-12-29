//! Ableitung der Abschnittsgrenzen aus Räumen, Wänden, Decken und Öffnungen.
//!
//! Nachbarschaft in der Ebene entsteht aus den gemeinsamen Achskanten der
//! Raumerkennung, Nachbarschaft über Geschosse aus dem Verschnitt der
//! Achsflächen. Alle Grenzflächen sind Achsmaße, die Raumflächen lichte Maße.
use super::formen::{self, Formen};
use super::luecken;
pub(crate) use super::teile::*;
use crate::detail::Book;
use crate::kern::{Doc, Item, Kind, Pt};
use std::collections::BTreeMap;

/// Kleinere Höhenabweichungen zwischen Wand und Geschoss gelten als bündig.
const HOEHENTOLERANZ: f64 = 0.005;

/// Geschoss mit allem, was die Ableitung daraus braucht.
pub(super) struct Ebene<'a> {
    pub doc: &'a Doc,
    pub z: f64,
    pub licht: f64,
    token: String,
    /// Umriss der Bodenplatte auf den Wandachsen.
    platte: Formen,
}
pub(super) fn ebenen<'a>(doc: &'a Doc, book: &'a Book) -> Vec<Ebene<'a>> {
    let token = |i: usize| book.identity.part("storey", i);
    match &book.house {
        Some(h) if !h.levels.is_empty() => h
            .levels
            .iter()
            .enumerate()
            .map(|(i, f)| Ebene {
                doc: h.doc(doc, i),
                z: h.z(i),
                licht: f.clear,
                token: token(i),
                platte: formen::aus(&f.plate.outline),
            })
            .collect(),
        _ => {
            let licht = doc
                .items
                .iter()
                .filter(|i| i.kind == Kind::Wall)
                .map(|i| i.height)
                .fold(0., f64::max);
            let platte = crate::baukoerper::wandform::rand::umriss(doc, book)
                .map(|k| formen::aus(&k))
                .unwrap_or_default();
            vec![Ebene {
                doc,
                z: 0.,
                licht,
                token: token(0),
                platte,
            }]
        }
    }
}

/// Alle erkannten Räume mit ihrem Abschnitt, vom untersten Geschoss an.
pub(crate) fn raeume(doc: &Doc, book: &Book) -> Vec<Raumteil> {
    ebenen(doc, book)
        .iter()
        .enumerate()
        .flat_map(|(i, e)| raeume_auf(book, i, e))
        .collect()
}
fn raeume_auf(book: &Book, i: usize, e: &Ebene) -> Vec<Raumteil> {
    let raeume = crate::raeume::im_modell(e.doc, book);
    let stempel = crate::raumdaten::stamps(book, i, &raeume);
    let loecher = treppenloecher(book, i);
    raeume
        .into_iter()
        .zip(stempel)
        .map(|(r, s)| {
            let treppe: f64 = loecher.iter().map(|l| crate::mengen::room_cut(&r.punkte, *l)).sum();
            let zug = crate::schornstein::oeffnung::raumabzug(book, i, &r.punkte); // BIM-47
            let abzug = (treppe + book.teilebenen.abzug(i, &r.punkte) + zug).min(r.flaeche);
            Raumteil {
                ebene: i,
                abschnitt: book.brandschutz.abschnitt_von(&s.key),
                label: s.info.label(),
                key: s.key,
                achsen: r.achsen,
                punkte: r.punkte,
                mitte: r.mitte,
                flaeche: r.flaeche,
                abzug,
            }
        })
        .collect()
}
/// Löcher der Treppen, die aus dem Geschoss darunter kommen.
fn treppenloecher(book: &Book, ebene: usize) -> Vec<(Pt, Pt)> {
    book.house.as_ref().map_or(vec![], |h| h.loecher(ebene))
}

/// Leitet alle Grenzen ab. Ohne Abschnitte ist das Ergebnis leer.
pub(crate) fn ableiten(doc: &Doc, book: &Book) -> Grenzen {
    let mut g = Grenzen::default();
    if book.brandschutz.abschnitte.is_empty() {
        return g;
    }
    let ebenen = ebenen(doc, book);
    let je_ebene: Vec<Vec<Raumteil>> = ebenen
        .iter()
        .enumerate()
        .map(|(i, e)| raeume_auf(book, i, e))
        .collect();
    let felder: Vec<Felder> = ebenen
        .iter()
        .enumerate()
        .map(|(i, e)| Felder::neu(book, i, e, &je_ebene[i]))
        .collect();
    for (i, e) in ebenen.iter().enumerate() {
        waende(book, i, e, &je_ebene[i], &felder[i], &mut g);
    }
    for i in 0..=ebenen.len() {
        decken(book, i, &ebenen, &felder, &mut g);
    }
    g.raeume = je_ebene.into_iter().flatten().collect();
    luecken::finde(book, &ebenen, &mut g);
    luecken::hinweise(book, &mut g);
    g
}

/// Achsflächen eines Geschosses nach Seite.
struct Felder {
    je_seite: BTreeMap<Seite, Formen>,
    alle: Formen,
}
impl Felder {
    fn neu(book: &Book, i: usize, e: &Ebene, raeume: &[Raumteil]) -> Self {
        let mut je_seite: BTreeMap<Seite, Formen> = BTreeMap::new();
        let mut belegt = Formen::new();
        for r in raeume {
            let f = formen::aus(&r.achsen);
            belegt = formen::vereint(&belegt, &f);
            let feld = je_seite.entry(r.seite()).or_default();
            *feld = formen::vereint(feld, &f);
        }
        // Die Fläche eines Rücksprungs liegt im Freien, auch wenn der Umriss
        // der Platte sie noch umfasst.
        let mut innen = e.platte.clone();
        for b in book.teilebenen.bereiche.values() {
            if b.art == crate::teilgeschoss::Art::Ruecksprung && b.ebene <= i && i <= b.bis {
                innen = formen::ohne(&innen, &formen::aus(&b.kontur));
            }
        }
        let rest = formen::ohne(&innen, &belegt);
        let alle = formen::vereint(&innen, &belegt);
        if !rest.is_empty() {
            je_seite.insert(Seite::Unerkannt, rest);
        }
        Self { je_seite, alle }
    }
    fn seite_bei(&self, p: Pt) -> Seite {
        self.je_seite
            .iter()
            .find(|(_, f)| formen::enthaelt(f, p))
            .map_or(Seite::Aussen, |(s, _)| *s)
    }
}

fn abstand(p: Pt, w: &Item) -> f64 {
    let d = w.b - w.a;
    let q = d.x * d.x + d.y * d.y;
    if q < 1e-12 {
        return f64::INFINITY;
    }
    let t = (((p.x - w.a.x) * d.x + (p.y - w.a.y) * d.y) / q).clamp(0., 1.);
    p.dist(w.a + d * t)
}

type Knoten = (i64, i64);
fn knoten(p: Pt) -> Knoten {
    ((p.x * 1e6).round() as i64, (p.y * 1e6).round() as i64)
}

fn waende(
    book: &Book,
    ebene: usize,
    e: &Ebene,
    raeume: &[Raumteil],
    felder: &Felder,
    g: &mut Grenzen,
) {
    // Achskante → Endpunkte und angrenzende Räume.
    let mut kanten: BTreeMap<(Knoten, Knoten), (Pt, Pt, Vec<usize>)> = BTreeMap::new();
    for (k, r) in raeume.iter().enumerate() {
        for (j, a) in r.achsen.iter().enumerate() {
            let b = r.achsen[(j + 1) % r.achsen.len()];
            let (ka, kb) = (knoten(*a), knoten(b));
            if ka == kb {
                continue;
            }
            let (key, von, nach) = if ka < kb {
                ((ka, kb), *a, b)
            } else {
                ((kb, ka), b, *a)
            };
            kanten
                .entry(key)
                .or_insert_with(|| (von, nach, Vec::new()))
                .2
                .push(k);
        }
    }
    for (a, b, anlieger) in kanten.into_values() {
        // Mehrere Wände auf derselben Achse zählen einmal, die dickste führt.
        let traeger: Vec<&Item> = e
            .doc
            .items
            .iter()
            .filter(|w| w.kind == Kind::Wall && abstand(a, w) < 1e-3 && abstand(b, w) < 1e-3)
            .collect();
        let Some(w) = traeger
            .iter()
            .copied()
            .max_by(|x, y| x.thick.total_cmp(&y.thick).then(y.id.cmp(&x.id)))
        else {
            continue;
        };
        let laenge = a.dist(b);
        let u = (b - a) * (1. / laenge);
        let eine = &raeume[anlieger[0]];
        let gegenueber = match anlieger.get(1) {
            Some(k) => raeume[*k].seite(),
            None => {
                let weit = w.thick * 0.5 + 0.05;
                let quer = Pt::new(-u.y, u.x) * weit;
                let m = (a + b) * 0.5;
                let p = if crate::teilgeschoss::innen(&eine.achsen, m + quer) {
                    m - quer
                } else {
                    m + quer
                };
                felder.seite_bei(p)
            }
        };
        let Some(paar) = paar(eine.seite(), gegenueber) else {
            continue;
        };
        if let Some(form) = book.volumes.forms.0.get(&w.id) {
            if form.bow != 0. || form.head.is_some() || form.end_height.is_some() {
                g.hinweise.push(format!(
                    "Wand #{} · {}: Die abweichende Wandform ist nicht berücksichtigt. Gerechnet wird mit gerader Achse und einer Höhe.",
                    w.id,
                    ebenenname(book, ebene)
                ));
            }
        }
        let hoehe = if w.height > e.licht - HOEHENTOLERANZ {
            e.licht
        } else {
            w.height.max(0.)
        };
        let station = |p: Pt| (p.x - a.x) * u.x + (p.y - a.y) * u.y;
        let mut oeffnungen = Vec::new();
        for o in &e.doc.items {
            if !o.kind.is_opening() || !traeger.iter().any(|t| t.id == o.host) {
                continue;
            }
            let (s, t) = (station(o.a), station(o.b));
            let (von, bis) = (s.min(t).max(0.), s.max(t).min(laenge));
            let unten = o.sill.clamp(0., hoehe);
            let oben = (o.sill + o.height).clamp(0., hoehe);
            if bis - von < 1e-3 || oben - unten < 1e-3 {
                continue;
            }
            oeffnungen.push(Wandoeffnung {
                key: format!("oeffnung/{}", book.identity.part("item", o.id)),
                id: o.id,
                kind: o.kind,
                von,
                bis,
                unten,
                oben,
            });
        }
        oeffnungen.sort_by(|x, y| x.von.total_cmp(&y.von).then(x.id.cmp(&y.id)));
        g.waende.push(Wandteil {
            key: format!("wand/{}", book.identity.part("item", w.id)),
            id: w.id,
            ebene,
            a,
            b,
            paar,
            z: e.z,
            hoehe,
            licht: e.licht,
            oeffnungen,
        });
    }
}

/// Öffnungen, die alle Schichten der Decke unter `ebene` durchdringen.
fn deckenoeffnungen(book: &Book, ebene: usize, g: &mut Grenzen) -> Vec<Deckenoeffnung> {
    let mut out = Vec::new();
    for (n, l) in treppenloecher(book, ebene).into_iter().enumerate() {
        out.push(Deckenoeffnung {
            name: if n == 0 { "Treppenöffnung".into() } else { format!("Treppenöffnung {}", n + 1) },
            durchbruch: false,
            formen: formen::rechteck(l),
        });
    }
    // BIM-37: Der Schornstein durchdringt die Decke.
    let zuege: Vec<_> = crate::schornstein::oeffnung::je_zug(book, ebene).collect();
    let zugname = crate::schornstein::oeffnung::deckenname;
    out.extend(zuege.iter().map(|(id, k)| Deckenoeffnung { name: zugname(*id), durchbruch: true, formen: formen::aus(k) }));
    let verwaltet: Vec<String> = book
        .teilebenen
        .bereiche
        .values()
        .filter(|b| b.offen_auf(ebene))
        .map(|b| b.oeffnung())
        .chain(zuege.iter().map(|z| zugname(z.0)))
        .collect();
    for b in book
        .teilebenen
        .bereiche
        .values()
        .filter(|b| b.offen_auf(ebene))
    {
        out.push(Deckenoeffnung {
            name: b.oeffnung(),
            durchbruch: false,
            formen: formen::aus(&b.kontur),
        });
        let geschnitten = book
            .decken
            .auf_ebene(ebene)
            .any(|d| d.oeffnungen.iter().any(|o| o.name == b.oeffnung()));
        if !geschnitten {
            g.hinweise.push(format!(
                "{}: Die schematische Geschossplatte ist dort noch geschlossen gezeichnet. Die Grenze zählt den Bereich als offen.",
                b.oeffnung()
            ));
        }
    }
    let teilboden = |id: u32| book.teilebenen.teile.values().any(|t| t.decke == Some(id));
    for d in book.decken.auf_ebene(ebene).filter(|d| !teilboden(d.id)) {
        for o in &d.oeffnungen {
            // Der Boden einer Halbebene schließt den Ausschnitt.
            if verwaltet.contains(&o.name) || o.name.starts_with("Teilgeschoss TG-") {
                continue;
            }
            if (0..d.schichten()).all(|s| o.wirkt(s)) {
                out.push(Deckenoeffnung {
                    name: format!("{} in D-{:02}", o.name, d.id),
                    durchbruch: true,
                    formen: formen::aus(&o.kontur),
                });
            } else {
                g.hinweise.push(format!(
                    "{}: „{}“ schneidet nur einen Teil der Schichten aus und zählt nicht als Durchgang.",
                    deckentitel(book, ebene),
                    o.name
                ));
            }
        }
    }
    out
}

fn decken(book: &Book, i: usize, ebenen: &[Ebene], felder: &[Felder], g: &mut Grenzen) {
    let n = ebenen.len();
    let unten = i.checked_sub(1);
    let oben = (i < n).then_some(i);
    let mut gebiete: BTreeMap<Paar, Formen> = BTreeMap::new();
    let mut dazu = |a: Seite, b: Seite, f: Formen| {
        if let Some(p) = paar(a, b).filter(|_| !f.is_empty()) {
            let feld = gebiete.entry(p).or_default();
            *feld = formen::vereint(feld, &f);
        }
    };
    let leer = Formen::new();
    let alle = |e: Option<usize>| e.map_or(&leer, |k| &felder[k].alle);
    if let Some(u) = unten {
        for (s, f) in &felder[u].je_seite {
            if let Some(o) = oben {
                for (t, h) in &felder[o].je_seite {
                    dazu(*s, *t, formen::schnitt(f, h));
                }
            }
            dazu(*s, Seite::Aussen, formen::ohne(f, alle(oben)));
        }
    }
    if let Some(o) = oben {
        for (s, f) in &felder[o].je_seite {
            dazu(Seite::Aussen, *s, formen::ohne(f, alle(unten)));
        }
    }
    if gebiete.is_empty() {
        return;
    }
    let haus = book.house.as_ref();
    let (key, z_oben, z_unten, mut deckung) = if i < n {
        let e = &ebenen[i];
        let z_unten = match unten {
            Some(u) => ebenen[u].z + ebenen[u].licht,
            None => e.z - haus.map_or(0., |h| h.levels[0].plate.depth()),
        };
        (format!("decke/{}", e.token), e.z, z_unten, e.platte.clone())
    } else {
        let e = &ebenen[n - 1];
        let uk = e.z + e.licht;
        let platte = haus.map_or_else(|| e.platte.clone(), |h| formen::aus(&h.roof.outline));
        (
            "dach".into(),
            uk + haus.map_or(0., |h| h.roof.depth()),
            uk,
            platte,
        )
    };
    for d in book.decken.auf_ebene(i) {
        deckung = formen::vereint(&deckung, &formen::aus(&d.kontur));
    }
    let oeffnungen = deckenoeffnungen(book, i, g);
    let dach = if i < n { Vec::new() } else { super::dach::einbauten(book) }; // BIM-47
    for (paar, flaeche) in gebiete {
        let mut offen = Formen::new();
        let mut teile = Vec::new();
        for o in &oeffnungen {
            let f = formen::schnitt(&flaeche, &o.formen);
            if f.is_empty() {
                continue;
            }
            offen = formen::vereint(&offen, &f);
            teile.push(Deckenoeffnung {
                name: o.name.clone(),
                durchbruch: o.durchbruch,
                formen: f,
            });
        }
        let mut fehlt = formen::ohne(&formen::ohne(&flaeche, &deckung), &offen);
        let mut einbauten = Vec::new();
        for e in &dach {
            let f = formen::ohne(&formen::schnitt(&flaeche, &e.formen), &offen);
            if !f.is_empty() {
                fehlt = formen::ohne(&fehlt, &f);
                einbauten.push(super::dach::Dacheinbau { formen: f, ..e.clone() });
            }
        }
        g.decken.push(Deckenteil {
            key: key.clone(),
            ebene: i,
            paar,
            unten: z_unten,
            oben: z_oben,
            flaeche,
            offen,
            fehlt,
            oeffnungen: teile,
            einbauten,
        });
    }
}
