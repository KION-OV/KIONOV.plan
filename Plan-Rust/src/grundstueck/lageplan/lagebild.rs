//! LAND-12 · Alles, was Plan, Absteckung, Schnitt, Mengen und Ausgabe zeigen.
//! Jeder Teil liest hier, damit keine Datei einen anderen Stand trägt.
use super::absteckung::{self, Absteckpunkt};
use super::rahmen::Rahmen;
use super::schnitt::{self, Schnitt};
use super::*;
use crate::aussenleitungen::{self, streckenabstand, Zustand};
use crate::gelaende::erdarbeit::hanghaus::formen::koordination::{Oberflaeche, Zuege};
use crate::gelaende::erdarbeit::hanghaus::formen::lageplan::{gartenmengen, Netz, Stellflaeche, Weg};
use crate::kern::Kind;
use std::cell::RefCell;
use std::rc::Rc;

/// Außenflucht eines geschlossenen Wandzugs im Erdgeschoss.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Gebaeude {
    pub kennung: String,
    /// Ab der nordwestlichen Ecke im Uhrzeigersinn der Zeichnung.
    pub ring: Vec<Pt>,
    /// Fußboden im EG, absolut.
    pub fussboden: Option<f64>,
}
/// Leitung im Außenbereich mit den Höhen, die belegt sind.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Leitungszug {
    pub kennung: String,
    pub name: String,
    pub zustand: Zustand,
    pub farbe: u32,
    pub punkte: Vec<(Pt, Option<Kote>)>,
}
/// Höhe mit dem Wort, worauf sie sich bezieht.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Kote {
    pub z: f64,
    pub bezug: &'static str,
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Schachtlage {
    pub kennung: String,
    pub name: String,
    pub zustand: Zustand,
    pub ort: Pt,
    pub deckel: Option<f64>,
    pub sohle: Option<f64>,
}
/// Eine Menge aus dem Modell. Preise stehen hier nicht.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Menge {
    /// Teil des Lageplans, zu dem sie gehört.
    pub teil: &'static str,
    /// Bleibt über Änderungen gleich.
    pub schluessel: String,
    pub name: String,
    pub einheit: String,
    /// Leer, solange eine Angabe fehlt.
    pub menge: Option<f64>,
    pub hinweis: String,
}
#[derive(Clone, Debug)]
pub(crate) struct Lagebild {
    pub projekt: String,
    pub rahmen: Rahmen,
    /// Lage und Höhe stammen aus der Projektvermessung.
    pub vermessen: bool,
    pub null: f64,
    pub bestand: Option<Netz>,
    pub planung: Option<Netz>,
    pub grenze: Vec<Pt>,
    pub gebaeude: Vec<Gebaeude>,
    pub wege: Vec<Weg>,
    /// Bestandsgelände unter jeder Wegachse, Station und Höhe.
    pub wegbestand: Vec<Zuege>,
    pub stellflaechen: Vec<Stellflaeche>,
    pub leitungen: Vec<Leitungszug>,
    pub schaechte: Vec<Schachtlage>,
    pub punkte: Vec<Absteckpunkt>,
    pub schnitte: Vec<Schnitt>,
    pub mengen: Vec<Menge>,
    pub offen: Vec<String>,
}

fn kreuz(a: Pt, b: Pt) -> f64 {
    a.x * b.y - a.y * b.x
}
fn signiert(r: &[Pt]) -> f64 {
    (0..r.len()).map(|i| kreuz(r[i], r[(i + 1) % r.len()])).sum::<f64>() / 2.
}
pub(crate) fn flaeche(r: &[Pt]) -> f64 {
    signiert(r).abs()
}

/// Außenseite eines Wandzugs. Wo die Wanddicke auf einer Achse wechselt,
/// entstehen zwei Ecken. Eine gemittelte Flucht wäre für die Absteckung falsch.
pub(crate) fn aussenseite(d: &Doc) -> R<Vec<Pt>> {
    let mut achse = crate::platte::umriss(d)?;
    if signiert(&achse) < 0. {
        achse.reverse();
    }
    let n = achse.len();
    // Je Kante die Teilstrecken mit ihrer halben Wanddicke.
    let mut kanten: Vec<Vec<[f64; 3]>> = vec![];
    for i in 0..n {
        let (a, b) = (achse[i], achse[(i + 1) % n]);
        let lang = a.dist(b);
        let u = (b - a) * lang.recip();
        let mut teile: Vec<[f64; 3]> = vec![];
        for w in d.items.iter().filter(|w| w.kind == Kind::Wall) {
            let quer = |p: Pt| kreuz(u, p - a).abs();
            if quer(w.a) > 1e-3 || quer(w.b) > 1e-3 {
                continue;
            }
            let laengs = |p: Pt| ((p - a).x * u.x + (p - a).y * u.y).clamp(0., lang);
            let (s, t) = (laengs(w.a), laengs(w.b));
            if (s - t).abs() > 1e-3 {
                teile.push([s.min(t), s.max(t), w.thick / 2.]);
            }
        }
        // Überdeckungen zählen mit der dickeren Wand.
        let mut marken: Vec<f64> = teile.iter().flat_map(|t| [t[0], t[1]]).chain([0., lang]).collect();
        marken.sort_by(f64::total_cmp);
        marken.dedup_by(|x, y| (*x - *y).abs() < 1e-3);
        let mut out: Vec<[f64; 3]> = vec![];
        for m in marken.windows(2) {
            let mitte = (m[0] + m[1]) / 2.;
            let dick = teile.iter().filter(|t| t[0] <= mitte && mitte <= t[1]).map(|t| t[2]).fold(f64::NAN, f64::max);
            if dick.is_nan() {
                return Err("Zu einer Außenkante fehlt die Wand.".into());
            }
            match out.last_mut() {
                Some(l) if (l[2] - dick).abs() < 1e-6 => l[1] = m[1],
                _ => out.push([m[0], m[1], dick]),
            }
        }
        kanten.push(out);
    }
    let mut ring = vec![];
    for i in 0..n {
        let vor = (i + n - 1) % n;
        let (a, b, z) = (achse[i], achse[(i + 1) % n], achse[vor]);
        let (u, v) = ((b - a) * a.dist(b).recip(), (a - z) * z.dist(a).recip());
        let aussen = |d: Pt| Pt::new(d.y, -d.x);
        let (k, l) = (&kanten[i], kanten[vor].last().ok_or("Außenkante fehlt.")?);
        // Schnitt der versetzten Kanten an der Ecke.
        let (p, q) = (a + aussen(v) * l[2], a + aussen(u) * k[0][2]);
        let nenner = kreuz(v, u);
        if nenner.abs() < 1e-9 {
            return Err("Zwei Außenkanten verlaufen parallel.".into());
        }
        ring.push(p + v * (kreuz(q - p, u) / nenner));
        for w in k.windows(2) {
            let s = a + u * w[0][1];
            ring.push(s + aussen(u) * w[0][2]);
            ring.push(s + aussen(u) * w[1][2]);
        }
    }
    let start = (0..ring.len()).min_by(|&i, &j| (ring[i].x + ring[i].y).total_cmp(&(ring[j].x + ring[j].y))).unwrap_or(0);
    ring.rotate_left(start);
    Ok(ring)
}

/// Getrennte Wandzüge im Erdgeschoss, etwa Haus und Garage.
fn wandzuege(d: &Doc) -> Vec<Doc> {
    let waende: Vec<_> = d.items.iter().filter(|w| w.kind == Kind::Wall && w.a.dist(w.b) > 1e-6).collect();
    let mut offen: Vec<usize> = (0..waende.len()).collect();
    let mut out = vec![];
    while !offen.is_empty() {
        let mut zug = vec![offen.remove(0)];
        let mut k = 0;
        while k < zug.len() {
            let w = waende[zug[k]];
            let nah = |i: &usize| streckenabstand([w.a, w.b], [waende[*i].a, waende[*i].b]) < 0.01;
            let (dazu, rest): (Vec<usize>, Vec<usize>) = offen.iter().partition(|&i| nah(i));
            zug.extend(dazu);
            offen = rest;
            k += 1;
        }
        zug.sort_unstable();
        out.push(Doc { items: zug.into_iter().map(|i| waende[i].clone()).collect() });
    }
    out
}

fn gebaeude(doc: &Doc, book: &Book, hoehen: bool, offen: &mut Vec<String>) -> Vec<Gebaeude> {
    let (d, z) = match &book.house {
        Some(h) => (h.doc(doc, h.datum.ground), h.z(h.datum.ground)),
        None => (doc, 0.),
    };
    let fussboden = hoehen.then(|| book.site.projektnull() + z);
    let mut out = vec![];
    for zug in wandzuege(d) {
        // Eine einzelne Wand im Garten ist kein Gebäude.
        if zug.items.len() < 3 {
            continue;
        }
        match aussenseite(&zug) {
            Ok(ring) => out.push(Gebaeude { kennung: format!("G{}", out.len() + 1), ring, fussboden }),
            Err(e) => offen.push(format!("Ein Wandzug mit {} Wänden hat keine Absteckpunkte. {e}", zug.items.len())),
        }
    }
    let weitere = book.hausgruppe.haeuser.iter().filter(|h| h.inhalt.is_some()).count();
    if weitere > 0 {
        offen.push(format!("{weitere} weitere Häuser der Gruppe sind nicht enthalten. Sie einzeln öffnen und abstecken."));
    }
    out
}

fn leitungen(doc: &Doc, book: &Book) -> (Vec<Leitungszug>, Vec<Schachtlage>) {
    let e = &book.aussenleitungen;
    let mut zuege = vec![];
    for l in aussenleitungen::laeufe(doc, book) {
        let Some(d) = e.leitungen.get(&l.id) else { continue };
        let teil = aussenleitungen::Teil::Leitung(l.id);
        // Die erste belegte Höhe zählt, mit ihrem eigenen Namen.
        let kote = |k: [Option<f64>; 4]| {
            let namen = ["Rohrsohle", "Rohrachse", "Rohrscheitel", "Unterkante Rohr"];
            k.into_iter().zip(namen).find_map(|(z, bezug)| z.map(|z| Kote { z, bezug }))
        };
        // Innerhalb der Außenwand gehört die Leitung zum Haus.
        let [von, bis] = l.aussen;
        if bis - von < 0.001 {
            continue;
        }
        let innen = l.stellen.iter().map(|s| s.station).filter(|s| *s > von + 0.001 && *s < bis - 0.001);
        let stationen: Vec<f64> = std::iter::once(von).chain(innen).chain([bis]).collect();
        zuege.push(Leitungszug {
            kennung: teil.kennung(),
            name: e.titel(teil),
            zustand: d.zustand,
            farbe: d.sparte.farbe(),
            punkte: stationen.into_iter().map(|s| (l.ort(s), kote([0, 1, 2, 3].map(|k| l.kote(k, s))))).collect(),
        });
    }
    let schaechte = e
        .schaechte
        .iter()
        .map(|(&i, s)| {
            let teil = aussenleitungen::Teil::Schacht(i);
            Schachtlage {
                kennung: teil.kennung(),
                name: e.titel(teil),
                zustand: s.zustand,
                ort: s.ort,
                deckel: s.deckel.as_ref().map(|k| k.z),
                sohle: s.sohle.as_ref().map(|k| k.z),
            }
        })
        .collect();
    (zuege, schaechte)
}

/// Bestand unter einer Wegachse. In Kurven zählen die Sehnen zwischen den
/// Querschnitten.
fn wegbestand(book: &Book, w: &Weg) -> R<Zuege> {
    let k = book.site.koordination()?;
    let mut out: Zuege = vec![];
    for q in w.querschnitte.windows(2) {
        let [a, b] = [&q[0], &q[1]].map(|q| Pt::new(q.achse[0], q.achse[1]));
        let sehne = a.dist(b);
        if sehne < 0.001 {
            continue;
        }
        let f = (q[1].station - q[0].station) / sehne;
        for z in k.profil(Oberflaeche::Bestand, a, b) {
            let z: Vec<[f64; 2]> = z.into_iter().map(|[s, h]| [q[0].station + s * f, h]).collect();
            match out.last_mut() {
                Some(l) if l.last().zip(z.first()).is_some_and(|(p, q)| (p[0] - q[0]).abs() < 1e-4) => l.extend_from_slice(&z[1..]),
                _ => out.push(z),
            }
        }
    }
    Ok(out)
}

fn mengen(doc: &Doc, book: &Book, l: &Lagebild) -> Vec<Menge> {
    let mut out = vec![];
    let mut neu = |teil, schluessel: String, name: String, einheit: &str, menge: Option<f64>, hinweis: &str| {
        let (einheit, hinweis) = (einheit.to_owned(), hinweis.to_owned());
        out.push(Menge { teil, schluessel, name, einheit, menge, hinweis })
    };
    match (&l.bestand, &l.planung, book.site.erdmassen()) {
        (Some(_), Some(p), Some((abtrag, auftrag, teilweise))) => {
            let h = if teilweise { "Nur die gemeinsame Fläche von Bestand und Planung" } else { "Bestand gegen Planung, gewachsener Boden" };
            neu(stand::GELAENDE, "gelaende/abtrag".into(), "Geländeabtrag".into(), "m³", Some(abtrag), h);
            neu(stand::GELAENDE, "gelaende/auftrag".into(), "Geländeauftrag".into(), "m³", Some(auftrag), h);
            neu(stand::GELAENDE, "gelaende/flaeche".into(), "Beplante Geländefläche".into(), "m²", Some(p.grundflaeche()), "Im Grundriss");
        }
        (Some(_), ..) => {
            for (k, n) in [("abtrag", "Geländeabtrag"), ("auftrag", "Geländeauftrag")] {
                neu(stand::GELAENDE, format!("gelaende/{k}"), n.into(), "m³", None, "Eine Geländeplanung fehlt");
            }
        }
        _ => {}
    }
    for g in &l.gebaeude {
        let k = &g.kennung;
        neu(stand::GEBAEUDE, format!("{k}/flaeche"), format!("Grundfläche {k}"), "m²", Some(flaeche(&g.ring)), "Außenflucht im EG");
    }
    for (i, w) in l.wege.iter().enumerate() {
        let k = format!("W{}", i + 1);
        neu(stand::WEGE, format!("weg/{}/laenge", w.name), format!("{k} · {}, Länge", w.name), "m", Some(w.laenge), "In der Achse");
        neu(stand::WEGE, format!("weg/{}/flaeche", w.name), format!("{k} · {}, Fläche", w.name), "m²", Some(flaeche(&w.ring)), "Im Grundriss");
    }
    for s in &l.stellflaechen {
        let r = s.ecken.map(|p| Pt::new(p[0], p[1]));
        neu(stand::WEGE, format!("stellplatz/{}", s.name), format!("Stellplatz {}", s.name), "m²", Some(flaeche(&r)), "Im Grundriss");
    }
    for q in gartenmengen(book) {
        neu(stand::GARTEN, q.schluessel, q.name, q.einheit, q.menge, "");
    }
    if !book.aussenleitungen.leer() {
        for q in aussenleitungen::mengen(book, &aussenleitungen::pruefen(doc, book)) {
            let was = match q.schluessel.rsplit('/').next() {
                Some("rohr") => "Rohrlänge",
                Some("graben") => "Grabenaushub",
                Some("tiefe") => "Schachttiefe",
                _ => "Schacht",
            };
            let name = format!("{} · {was}, {}", book.aussenleitungen.titel(q.teil), q.zustand.titel());
            neu(stand::LEITUNGEN, q.schluessel, name, q.einheit, q.menge, &q.hinweis);
        }
    }
    out
}

fn neu(doc: &Doc, book: &Book) -> R<Lagebild> {
    let rahmen = Rahmen::aus(book);
    let mut offen = rahmen.offen.clone();
    let (bestand, planung) = match book.site.lagenetze()? {
        Some((b, p)) => (Some(b), p),
        None => (None, None),
    };
    if bestand.is_none() {
        offen.push("Gelände fehlt. Höhenkoten, Schnitte und Erdmengen entstehen mit der Geländeaufnahme.".into());
    } else if planung.is_none() {
        offen.push("Eine Geländeplanung fehlt. Schnitte und Koten zeigen den Bestand.".into());
    }
    let gebaeude = gebaeude(doc, book, rahmen.hoehen, &mut offen);
    let (wege, stellflaechen) = book.site.wege()?;
    let wegbestand = wege.iter().map(|w| wegbestand(book, w)).collect::<R<Vec<_>>>()?;
    let (leitungen, schaechte) = leitungen(doc, book);
    let mut l = Lagebild {
        projekt: book.meta.project.clone(),
        null: book.site.projektnull(),
        rahmen,
        vermessen: book.coordinates.is_some(),
        bestand,
        planung,
        grenze: book.site.gelaendegrenze(),
        gebaeude,
        wege,
        wegbestand,
        stellflaechen,
        leitungen,
        schaechte,
        punkte: vec![],
        schnitte: vec![],
        mengen: vec![],
        offen,
    };
    l.punkte = absteckung::punkte(&l, &book.site.lageplan.punkte);
    l.schnitte = schnitt::schnitte(&l, book)?;
    l.mengen = mengen(doc, book, &l);
    let ohne = l.punkte.iter().filter(|p| p.hoehe.is_none()).count();
    if ohne > 0 && l.rahmen.hoehen {
        l.offen.push(format!("{ohne} Absteckpunkte haben keine Höhe."));
    }
    Ok(l)
}

impl Lagebild {
    /// Geplantes Gelände, ohne Planung der Bestand.
    pub(crate) fn gelaende(&self) -> Option<&Netz> {
        self.planung.as_ref().or(self.bestand.as_ref())
    }
    pub(crate) fn nummern_pruefen(&self) -> R<()> {
        let mut da = BTreeSet::new();
        match self.punkte.iter().find(|p| !da.insert(p.nummer.to_lowercase())) {
            Some(p) => Err(format!("Die Punktnummer {} ist doppelt vergeben.", p.nummer)),
            None => Ok(()),
        }
    }
    /// Bereit für Absteckung und Übergabe.
    pub(crate) fn ausgabe_pruefen(&self) -> R<()> {
        if let Some(e) = &self.rahmen.sperre {
            return Err(e.clone());
        }
        self.nummern_pruefen()
    }
}

type Merker = Option<(Doc, Book, R<Rc<Lagebild>>)>;
thread_local! {
    /// Aktueller Stand und der letzte davor. Fenster und Planbuch fragen
    /// dadurch ohne neue Rechnung.
    static ZULETZT: RefCell<[Merker; 2]> = const { RefCell::new([None, None]) };
}
/// Lagebild des Projekts.
pub(crate) fn lagebild(doc: &Doc, book: &Book) -> R<Rc<Lagebild>> {
    let da = ZULETZT.with_borrow(|m| {
        m.iter().flatten().find(|(d, b, _)| d == doc && b == book).map(|m| m.2.clone())
    });
    if let Some(l) = da {
        return l;
    }
    let l = neu(doc, book).map(Rc::new);
    ZULETZT.with_borrow_mut(|m| {
        m.swap(0, 1);
        m[0] = Some((doc.clone(), book.clone(), l.clone()));
    });
    l
}
