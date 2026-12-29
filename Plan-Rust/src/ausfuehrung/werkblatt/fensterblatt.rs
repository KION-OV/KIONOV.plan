//! PLN-16 · Werkblatt für einen Fenster- oder Türtyp: Ansicht von außen,
//! senkrechter und waagrechter Schnitt je Wandaufbau, Angaben zum Typ und
//! Tabelle der Einbauorte. Gleiche Öffnungen stehen auf einem Blatt.
use super::blatt::{ausschnitt, boden, feld, umbrechen, Blatt, ZEILE};
use super::schnitt::{dazu, Schnitt, Stelle};
use super::typen::{self, Art, Einbauort, Typ, OFFEN};
use crate::ausfuehrung::hoehe::{self, Angabe, Stand};
use crate::ausfuehrung::kennung::Verzeichnis;
use crate::ausfuehrung::mass::{self, mm, Kette, KETTENABSTAND};
use crate::ausfuehrung::schraffur::Baustoff;
use crate::ausfuehrung::stift::{Stift, Strichart, ANGABE, RAUMNAME};
use crate::detail::Book;
use crate::gebaeude::Plate;
use crate::kern::{Doc, Kind, Pt};
use crate::oeffnung::{anschlag, Fluegelart, Kastenlage, Richtung, Seite};
use crate::planbuch::abwicklung;
use crate::planbuch::blattangaben::Oeffnungsangabe;
use crate::planbuch::blattarten::{Vorlage, Zeichnung};
use crate::planblatt::width;
use eframe::egui::{pos2, vec2, Pos2, Vec2};
use std::collections::BTreeSet;

/// Mehr verschiedene Schnitte trägt ein Blatt nicht.
const SCHNITTE: usize = 4;
/// Wandstück neben der Öffnung und Decke vor der Wand, in Metern.
const NEBEN: f64 = 0.35;
const VOR: f64 = 0.40;
/// Angeschnittene Rohdecke unten. Oben endet der Schnitt an der Decke.
const RAND: f64 = 0.10;

pub(crate) fn fenster(v: &Vorlage<'_>) -> Result<Zeichnung, String> {
    zeichnung(v, Art::Fenster).map(Blatt::abschluss)
}
pub(crate) fn tuer(v: &Vorlage<'_>) -> Result<Zeichnung, String> {
    zeichnung(v, Art::Tuer).map(Blatt::abschluss)
}

/// Abbildung einer Öffnung auf das Papier. `x` ist die Mitte der Öffnung.
#[derive(Clone, Copy)]
struct Bild {
    x: f32,
    /// Lage von OK Fertigfußboden oder der Wandachse.
    y: f32,
    k: f32,
}
impl Bild {
    /// Ansicht: nach rechts und nach oben.
    fn auf(&self, u: f64, z: f64) -> Pos2 {
        pos2(self.x + self.k * u as f32, self.y - self.k * z as f32)
    }
    /// Grundriss: außen liegt unten, der Betrachter steht draußen.
    fn grund(&self, u: f64, t: f64) -> Pos2 {
        pos2(self.x + self.k * u as f32, self.y + self.k * t as f32)
    }
    /// Senkrechter Schnitt: außen liegt links.
    fn quer(&self, t: f64, z: f64) -> Pos2 {
        pos2(self.x - self.k * t as f32, self.y - self.k * z as f32)
    }
}

/// Decke unter dem Geschoss und lichte Höhe bis zur Decke darüber.
struct Geschoss<'a> {
    unten: Option<&'a Plate>,
    /// Eine Rohdecke schließt das Geschoss nach oben ab.
    oben: bool,
    licht: f64,
}
fn geschoss<'a>(book: &'a Book, ix: usize, wandhoehe: f64) -> Geschoss<'a> {
    match book.house.as_ref().and_then(|h| h.levels.get(ix)) {
        Some(f) => Geschoss { unten: Some(&f.plate), oben: true, licht: f.clear },
        None => Geschoss { unten: None, oben: false, licht: wandhoehe },
    }
}

/// Eine Öffnung mit allem, was ihre drei Bilder brauchen.
struct Muster<'a> {
    s: Stelle<'a>,
    g: Geschoss<'a>,
    /// Namen der Seiten: innen und außen, bei Innentüren die Räume.
    seiten: [String; 2],
    /// Liegt innen oder außen ein Boden an?
    boden: [bool; 2],
    richtung: Richtung,
}
impl<'a> Muster<'a> {
    fn lesen(doc: &'a Doc, book: &'a Book, raeume: &[abwicklung::Raumort], e: &Einbauort) -> Result<Self, String> {
        let s = Stelle::lesen(doc, book, e)?;
        let g = geschoss(book, e.ix, s.w.height);
        let name = |seite: f64| {
            let p = s.punkt(0., seite * (s.halb() + 0.2));
            let r = raeume.iter().find(|r| {
                r.ix == e.ix && r.raum.punkte.len() > 2 && crate::gelaende::contains_path(&r.raum.punkte, &[p])
            });
            r.map(|r| r.label.clone())
        };
        let (innen, aussen) = (name(-1.), name(1.));
        let boden = [-1., 1.].map(|seite: f64| match g.unten {
            Some(p) if p.outline.len() > 2 => {
                crate::gelaende::contains_path(&p.outline, &[s.punkt(0., seite * (s.halb() + 0.2))])
            }
            _ => false,
        });
        let richtung = s.a.map_or(Richtung::default(), |a| anschlag(s.o, s.w, a).1);
        Ok(Self {
            seiten: [innen.unwrap_or_else(|| "innen".into()), aussen.unwrap_or_else(|| "außen".into())],
            s,
            g,
            boden,
            richtung,
        })
    }
    /// Halbe Breite und Höhenlage der Rohbauöffnung.
    fn roh(&self) -> (f64, [f64; 2]) {
        let o = self.s.o;
        (o.a.dist(o.b) * 0.5, [o.sill, o.sill + o.height])
    }
    fn zone(&self) -> f64 {
        self.g.unten.map_or(0., |p| p.finish)
    }
    /// Unterkante und Oberkante des gezeichneten Ausschnitts.
    fn hoehe(&self) -> [f64; 2] {
        [-self.zone() - RAND, self.g.licht]
    }
    /// Flügelfelder von links nach rechts in der Ansicht von außen:
    /// Nummer in der Ausstattung und Kanten.
    fn felder(&self) -> Vec<(usize, [f64; 2])> {
        let Some(m) = &self.s.m else { return Vec::new() };
        let rechts = m.stock[0] * 0.5;
        let mut out: Vec<_> =
            m.fluegel.iter().enumerate().map(|(i, (x, b))| (i, [rechts - x - b, rechts - x])).collect();
        out.sort_by(|a, b| a.1[0].total_cmp(&b.1[0]));
        out
    }
    /// Lichte Höhe im Rahmen: Unter- und Oberkante.
    fn licht(&self) -> Option<[f64; 2]> {
        let (m, a) = (self.s.m.as_ref()?, self.s.a?);
        let unten = m.stock_z[0] + if self.s.o.kind == Kind::Door { 0. } else { a.rahmen.ansicht };
        Some([unten, unten + m.licht[1]])
    }
    /// Stationen der waagrechten Kette: Rohbau, Rahmen, lichte Felder.
    fn waagrecht(&self) -> Vec<f64> {
        let b = self.roh().0;
        let mut out = vec![-b, b];
        if let Some(m) = &self.s.m {
            out.extend([-m.stock[0] * 0.5, m.stock[0] * 0.5]);
            out.extend(self.felder().iter().flat_map(|f| f.1));
        }
        out
    }
    fn senkrecht(&self) -> Vec<f64> {
        let mut out = self.roh().1.to_vec();
        if let (Some(m), Some(l)) = (&self.s.m, self.licht()) {
            out.extend(m.stock_z);
            out.extend(l);
            // Ein Kasten in der Rohbauöffnung zählt zur Kette.
            if m.kasten.is_some() && m.kasten_z[1] <= self.roh().1[1] + 1e-6 && m.kasten_z[0] >= m.stock_z[1] - 1e-6 {
                out.extend(m.kasten_z);
            }
        }
        out
    }
    /// Wie weit Flügel im Grundriss vor die Wand schlagen: innen, außen.
    fn schwenk(&self) -> [f64; 2] {
        let boegen = self.boegen();
        let weit = boegen.iter().map(|b| (b.1 - b.0).abs()).fold(0., f64::max);
        if self.richtung == Richtung::Aussen { [0., weit] } else { [weit, 0.] }
    }
    /// Drehflügel mit gezeichnetem Bogen: Band und freie Kante. Fenster mit
    /// Brüstung zeigen ihre Öffnungsart nur in der Ansicht.
    fn boegen(&self) -> Vec<(f64, f64)> {
        let (Some(a), Some(_)) = (self.s.a, &self.s.m) else { return Vec::new() };
        if self.s.o.kind != Kind::Door && self.s.o.sill > 0.1 {
            return Vec::new();
        }
        let einzeln = a.fluegel.len() == 1 && self.s.o.kind == Kind::Door;
        self.felder()
            .into_iter()
            .filter(|(i, _)| a.fluegel[*i].art.dreht())
            .map(|(i, [l, r])| {
                // Links in der Ansicht von innen ist rechts in der von außen.
                let rechts = if einzeln { self.s.lage(self.s.o.a)[0] > 0. } else { a.fluegel[i].band == Seite::Links };
                if rechts { (r, l) } else { (l, r) }
            })
            .collect()
    }
}

pub(super) fn zeichnung(v: &Vorlage<'_>, art: Art) -> Result<Blatt, String> {
    let typ = typen::lesen(v.doc, v.book, art, v.objekt)?;
    let raeume = abwicklung::raeume(v.doc, v.book);
    let mut b = Blatt::neu(v);
    let k = b.mm(1.);
    let muster: Vec<Muster<'_>> = typ
        .varianten
        .iter()
        .take(SCHNITTE)
        .map(|x| Muster::lesen(v.doc, v.book, &raeume, &typ.orte[x.ort]))
        .collect::<Result<_, _>>()?;
    let erstes = muster.first().ok_or("Der Typ hat keinen Einbauort.")?;

    let ansicht = Bild { x: 0., y: 0., k };
    let kopf = muster.iter().map(|m| ansicht.auf(0., m.hoehe()[1]).y).fold(0., f32::min) - 6.;
    let nr = &typ.orte[0].nummer;
    let von = if erstes.seiten[1] == "außen" { "Ansicht von außen".into() } else { format!("Ansicht aus {}", erstes.seiten[1]) };
    let links = ansichtsbild(&mut b, erstes, ansicht, &typ);
    b.ueberschrift(pos2(links, kopf - 4.4), &von, &format!("Gezeichnet ist {nr}"));

    // Unter Ansicht und Schnitt liegt der Grundriss, bei allen Aufbauten auf
    // derselben Höhe.
    let tief = muster.iter().map(|m| ansicht.auf(0., m.hoehe()[0]).y).fold(0., f32::max) + 14.;
    let ketten = ansicht.auf(0., erstes.roh().1[0]).y + 9. + 2. * KETTENABSTAND + 14.;
    let innen = muster.iter().map(|m| m.s.halb() + m.schwenk()[0]).fold(0., f64::max);
    let achse = tief.max(ketten) + 6. + k * innen as f32;

    let laden = erstes.s.m.as_ref().and_then(|m| m.laden).map_or(0., |l| l.1[0]);
    let mut x = k * (erstes.roh().0 + laden) as f32 + 12.;
    let mut unten = achse;
    for (i, m) in muster.iter().enumerate() {
        let vorn = m.s.halb() + if m.boden[1] { VOR } else { 0.15 };
        let hinten = m.s.halb() + VOR;
        let breit = k * (m.roh().0 + NEBEN) as f32;
        let schnitt = Bild { x: x + k * vorn as f32, y: 0., k };
        // Der erste Grundriss steht genau unter der Ansicht.
        let grund = if i == 0 { Bild { x: 0., y: achse, k } } else { Bild { x: x + breit + 14., y: achse, k } };
        let titel = umbrechen(&typ.varianten[i].aufbau, 62.);
        let gilt = format!("gilt für {}", typen::nummern(&typ.varianten[i].nummern, 4));
        let oben = kopf - 4.4 - ZEILE * (titel.len() as f32 - 1.);
        b.text(pos2(x, oben - 5.), if muster.len() > 1 { format!("Schnitt {}", i + 1) } else { "Schnitt".into() }, RAUMNAME, true);
        for (j, t) in titel.iter().enumerate() {
            b.text(pos2(x, oben + ZEILE * j as f32), t.as_str(), ANGABE, false);
        }
        b.text(pos2(x, oben + ZEILE * titel.len() as f32), gilt, ANGABE, false);
        let rand = querschnitt(&mut b, m, schnitt, hinten, i);
        let tiefste = grundriss(&mut b, m, grund, i, muster.len() > 1);
        unten = unten.max(tiefste);
        let grundrand = grund.x + breit + 16.;
        x = if i == 0 { rand.max(grundrand) } else { rand.max(grundrand).max(x + 66.) } + 10.;
    }

    // Die Schichten stehen in der Aufbautenliste, hier nur ihre Kürzel.
    let verzeichnis = Verzeichnis::lesen(v.doc, v.book);
    for x in &typ.varianten {
        let kurz = x.aufbau.split(" · ").next().unwrap_or_default();
        if let Some(a) = verzeichnis.finden(kurz) {
            b.aufbau(a);
        }
    }
    let y = unten + 12.;
    let gleich = angaben(&b, &typ, erstes);
    let r = b.felder(pos2(links, y), "Angaben zum Typ", &gleich, 118.);
    let (kopfzeile, zeilen) = einbauorte(&b, &typ);
    let kopfzeile: Vec<&str> = kopfzeile.iter().map(String::as_str).collect();
    let unterschiede = if kopfzeile.len() > 4 { format!(" · Unterschiede: {}", kopfzeile[4..].join(", ")) } else { String::new() };
    let titel = format!("Einbauorte, {} Stück{unterschiede}", typ.stueck());
    b.tabelle(pos2(r.right() + 8., y), &titel, &kopfzeile, &zeilen, 46.);

    offene(&mut b, &typ, erstes);
    let weg = typen::abgespalten(v.doc, v.book, art, v.objekt);
    if !weg.is_empty() {
        b.fehlt(format!(
            "Beim Anlegen des Blatts gehörten auch {} zu diesem Typ. Sie sind jetzt ein eigener Typ und brauchen ein eigenes Blatt.",
            typen::nummern(&weg, 6)
        ));
    }
    if typ.varianten.len() > SCHNITTE {
        let rest: Vec<String> = typ.varianten[SCHNITTE..].iter().flat_map(|x| x.nummern.clone()).collect();
        b.fehlt(format!("Kein eigener Schnitt für {}. Der Typ steht in mehr als {SCHNITTE} Wandaufbauten.", typen::nummern(&rest, 6)));
    }
    Ok(b)
}

/// Ansicht von außen mit Maßketten. Liefert den linken Rand.
fn ansichtsbild(b: &mut Blatt, m: &Muster<'_>, bild: Bild, typ: &Typ) -> f32 {
    let (halb, [z0, z1]) = m.roh();
    let tuer = typ.art == Art::Tuer;
    let rahmen = |u: [f64; 2], z: [f64; 2]| [bild.auf(u[0], z[0]), bild.auf(u[1], z[0]), bild.auf(u[1], z[1]), bild.auf(u[0], z[1])];
    let laden = m.s.m.as_ref().and_then(|m| m.laden);
    // Der Fußboden liegt nur bei Türen in der Ansicht frei.
    let boden = if tuer { Strichart::Voll } else { Strichart::Verdeckt };
    b.linie(bild.auf(-halb - 0.25, 0.), bild.auf(halb + 0.25, 0.), boden, Stift::Mass);
    // Die Rohbaukante verdecken Putz und Rahmen.
    b.ring(&rahmen([-halb, halb], [z0, z1]), Strichart::Verdeckt, Stift::Mass);
    if let (Some(masse), Some(a), Some(licht)) = (&m.s.m, m.s.a, m.licht()) {
        let s = masse.stock[0] * 0.5;
        b.ring(&rahmen([-s, s], masse.stock_z), Strichart::Voll, Stift::Ansicht);
        let boegen = m.boegen();
        for (i, u) in m.felder() {
            let f = &a.fluegel[i];
            b.ring(&rahmen(u, licht), Strichart::Voll, Stift::Ansicht);
            // Von außen gesehen: durchgezogen geht auf den Betrachter zu.
            let art = if m.richtung == Richtung::Aussen { Strichart::Voll } else { Strichart::Verdeckt };
            let mitte = [(u[0] + u[1]) * 0.5, (licht[0] + licht[1]) * 0.5];
            if f.art.dreht() {
                let band = boegen.iter().find(|x| (x.0.min(x.1) - u[0]).abs() < 1e-6).map(|x| x.0);
                let band = band.unwrap_or(if f.band == Seite::Links { u[1] } else { u[0] });
                let griff = u[0] + u[1] - band;
                for z in licht {
                    b.linie(bild.auf(band, z), bild.auf(griff, mitte[1]), art, Stift::Mass);
                }
            }
            if matches!(f.art, Fluegelart::Kipp | Fluegelart::DrehKipp) {
                for x in u {
                    b.linie(bild.auf(x, licht[0]), bild.auf(mitte[0], licht[1]), art, Stift::Mass);
                }
            }
            if f.art.schiebt() {
                let weg = (u[1] - u[0]) * 0.28 * if f.band == Seite::Links { 1. } else { -1. };
                pfeil(b, bild.auf(mitte[0] - weg, mitte[1]), bild.auf(mitte[0] + weg, mitte[1]));
            }
            b.marke(bild.auf(mitte[0], licht[0]) - vec2(0., 3.), f.art.kurz(), &format!("fluegel:{i}"));
        }
        if let Some(k) = masse.kasten {
            // Ein Kasten in der Wand liegt hinter dem Putz.
            let innen = a.verschattung.and_then(|v| v.kasten).is_some_and(|k| k.lage != Kastenlage::Vorbau);
            let art = if innen { Strichart::Verdeckt } else { Strichart::Voll };
            b.ring(&rahmen([-k[0] * 0.5, k[0] * 0.5], masse.kasten_z), art, Stift::Ansicht);
        }
        if let Some((anzahl, l)) = laden {
            let seiten: &[f64] = if anzahl == 2 { &[-1., 1.] } else { &[1.] };
            for s in seiten {
                b.ring(&rahmen([s * halb, s * (halb + l[0])], [z0, z1]), Strichart::Voll, Stift::Ansicht);
            }
        }
    }
    // Die Prüfung vor der Ausgabe sucht alle vier Rohbaukanten.
    let id = m.s.o.id;
    for (was, x) in [("linke", -halb), ("rechte", halb)] {
        b.zu_messen(format!("{}, {was} Rohbaukante", typ.orte[0].nummer), Pt::new(1., 0.), x, id, bild.auf(x, z0));
    }
    for (was, z) in [("untere", z0), ("obere", z1)] {
        b.zu_messen(format!("{}, {was} Rohbaukante", typ.orte[0].nummer), Pt::new(0., 1.), z, id, bild.auf(0., z));
    }
    for o in &typ.orte {
        b.angaben.oeffnungen.push(Oeffnungsangabe {
            id: o.id,
            ort: bild.auf(0., (z0 + z1) * 0.5),
            breite: Some(typ.rohbau[0]),
            hoehe: Some(typ.rohbau[1]),
            bruestung: Some(o.bruestung),
        });
    }
    // Waagrechte Ketten unter der Öffnung.
    let y = bild.auf(0., z0).y + 9.;
    let reihe = |b: &mut Blatt, i: usize, stationen: &[f64], name: &str, key: &str, hoehe: Option<f64>| {
        let null = pos2(bild.x, y + KETTENABSTAND * i as f32);
        let hilfe = vec2(0., bild.auf(0., z0).y - null.y + 1.);
        let mut kette = Kette::neu(null, vec2(1., 0.), stationen, format!("ansicht:{key}")).hilfslinien(vec![hilfe]);
        let kanten = [(-halb, id), (halb, id)];
        if let (Some(h), [von, bis]) = (hoehe, stationen) {
            kette = kette.hoehe(*von, *bis, h);
        }
        b.kette_mit(&kette, &kanten);
        b.text(pos2(bild.auf(halb, 0.).x + 3., null.y), name, ANGABE, false);
    };
    reihe(b, 0, &m.waagrecht(), "Teilung", "breite:teilung", None);
    if let Some(masse) = &m.s.m {
        let s = masse.stock[0] * 0.5;
        reihe(b, 1, &[-s, s], "Rahmen", "breite:rahmen", Some(masse.stock[1]));
    }
    reihe(b, 2, &[-halb, halb], "Rohbau", "breite:rohbau", Some(z1 - z0));
    // Senkrechte Ketten links daneben, gezählt ab OK Fertigfußboden.
    let kante = bild.auf(-halb - laden.filter(|l| l.0 == 2).map_or(0., |l| l.1[0]), 0.).x;
    let spalte = |b: &mut Blatt, i: usize, stationen: &[f64], name: &str, key: &str| {
        let null = pos2(kante - 9. - KETTENABSTAND * i as f32, bild.y);
        let kette = Kette::neu(null, vec2(0., -1.), stationen, format!("ansicht:{key}"))
            .hilfslinien(vec![vec2(kante - null.x - 1., 0.)]);
        b.kette_mit(&kette, &[(z0, id), (z1, id)]);
        let oben = stationen.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let versatz = width(name, ANGABE, false) * 0.5;
        b.text(pos2(null.x - versatz, bild.auf(0., oben).y - 4.), name, ANGABE, false);
    };
    spalte(b, 0, &m.senkrecht(), "Teilung", "hoehe:teilung");
    if let Some(masse) = &m.s.m {
        spalte(b, 1, &masse.stock_z, "Rahmen", "hoehe:rahmen");
    }
    spalte(b, 2, &[0., z0, z1, m.g.licht], "Rohbau", "hoehe:rohbau");
    kante - 9. - 2. * KETTENABSTAND - 8.
}

fn pfeil(b: &mut Blatt, von: Pos2, nach: Pos2) {
    b.linie(von, nach, Strichart::Voll, Stift::Mass);
    let u = (nach - von).normalized();
    let q = vec2(-u.y, u.x);
    for s in [-1., 1.] {
        b.linie(nach, nach - u * 2.4 + q * (1.1 * s), Strichart::Voll, Stift::Mass);
    }
}

fn schraffieren(b: &mut Blatt, s: &Schnitt, laengs: Vec2, ort: &dyn Fn([f64; 2]) -> Pos2) {
    for (stoff, f) in s {
        b.flaeche(f, *stoff, laengs, ort);
    }
}

/// Senkrechter Schnitt über die Geschosshöhe. Liefert den rechten Rand.
fn querschnitt(b: &mut Blatt, m: &Muster<'_>, bild: Bild, hinten: f64, nr: usize) -> f32 {
    let (halb, [z0, z1]) = m.roh();
    let [unten, oben] = m.hoehe();
    // Geschnitten wird in der Mitte eines Flügels, nicht im Pfosten.
    let felder = m.felder();
    let u = felder.first().map_or(0., |f| (f.1[0] + f.1[1]) * 0.5).clamp(-halb, halb);
    let mut s = m.s.senkrecht(u, [unten, oben]);
    let aussen = m.s.halb() + VOR;
    // Boden und Decken laufen bis zur Wandachse, unter der Innenwand durch.
    let bereich = |ganz: bool| match m.boden {
        [true, true] if ganz => vec![[-aussen, aussen]],
        [true, false] if ganz => vec![[-aussen, 0.]],
        [false, true] if ganz => vec![[0., aussen]],
        [innen, draussen] if !ganz => {
            let mut out = Vec::new();
            if innen {
                out.push([-aussen, -m.s.halb()]);
            }
            if draussen {
                out.push([m.s.halb(), aussen]);
            }
            out
        }
        _ => Vec::new(),
    };
    let mut lage = |t: [f64; 2], z: [f64; 2], stoff: Baustoff| {
        let f = ausschnitt(&feld([t[0], z[0]], [t[1], z[1]]), [-aussen, unten], [aussen, oben]);
        dazu(&mut s, Some(stoff), &f);
    };
    if let Some(p) = m.g.unten {
        let (schichten, decke) = boden(p, 0.);
        for t in bereich(true) {
            lage(t, [-p.finish - p.slab, -p.finish], decke);
        }
        for t in bereich(false) {
            for (z, stoff) in &schichten {
                lage(t, *z, *stoff);
            }
        }
    }
    schraffieren(b, &s, vec2(0., 1.), &|[t, z]| bild.quer(t, z));
    if m.g.oben {
        for t in bereich(true) {
            b.linie(bild.quer(t[0], m.g.licht), bild.quer(t[1], m.g.licht), Strichart::Voll, Stift::Tragend);
        }
    }
    if let (Some(masse), Some(a), Some(licht)) = (&m.s.m, m.s.a, m.licht()) {
        let t = [m.s.rahmen - a.rahmen.tiefe * 0.5, m.s.rahmen + a.rahmen.tiefe * 0.5];
        let ecken = |t: [f64; 2], z: [f64; 2]| [bild.quer(t[0], z[0]), bild.quer(t[1], z[0]), bild.quer(t[1], z[1]), bild.quer(t[0], z[1])];
        for z in [[masse.stock_z[0], licht[0]], [licht[1], masse.stock_z[1]]] {
            if z[1] - z[0] > 1e-6 {
                b.ring(&ecken(t, z), Strichart::Voll, Stift::Schnitt);
            }
        }
        b.linie(bild.quer(m.s.rahmen, licht[0]), bild.quer(m.s.rahmen, licht[1]), Strichart::Voll, Stift::Schnitt);
        if let (Some(_), Some(k)) = (masse.kasten, a.verschattung.and_then(|v| v.kasten)) {
            let h = m.s.halb();
            let t = if k.lage == Kastenlage::Vorbau { [h - k.tiefe, h] } else { [(h - k.tiefe).max(-h), h] };
            b.ring(&ecken(t, masse.kasten_z), Strichart::Voll, Stift::Schnitt);
        }
        // Die Laibung steht hinter der Schnittebene.
        for t in [-m.s.halb(), m.s.halb()] {
            b.linie(bild.quer(t, z0), bild.quer(t, z1), Strichart::Voll, Stift::Fein);
        }
    }
    let key = format!("schnitt:{nr}");
    for (i, seite) in [(0usize, -1f64), (1, 1.)] {
        let ort = bild.quer(seite * (m.s.halb() + 0.2), (z0 + z1) * 0.5);
        if m.seiten[i] == "innen" || m.seiten[i] == "außen" {
            b.marke(ort, m.seiten[i].as_str(), &format!("{key}:seite:{i}"));
        }
    }
    // Höhen rechts. Sie gelten ab OK Fertigfußboden des Geschosses.
    let x = bild.quer(-hinten, 0.).x + 3.5;
    let mut hoehen: Vec<(f64, Angabe, Stand, bool)> = vec![(0., Angabe::Fertigboden, Stand::Fertig, true)];
    if m.zone() > 1e-6 {
        hoehen.push((-m.zone(), Angabe::Rohdecke, Stand::Roh, false));
    }
    if m.g.oben {
        hoehen.push((m.g.licht, Angabe::RohdeckeUnten, Stand::Roh, false));
    }
    hoehen.push((z1, Angabe::SturzUnten, Stand::Roh, false));
    let mut rand = x;
    for (z, a, stand, von_oben) in hoehen {
        let p = bild.quer(-hinten, z) + vec2(3.5, 0.);
        b.hoehenzeichen(stand);
        b.linie(bild.quer(-m.s.halb(), z), p + vec2(2., 0.), Strichart::Voll, Stift::Fein);
        hoehe::dreieck(&mut b.d, &b.stil, p, stand, von_oben);
        let wort = b.kuerzel(a);
        let w = width(wort, ANGABE, false) + 0.8 + mass::breite(&mass::schreiben(mm(z), &b.stil), ANGABE);
        let mitte = p + vec2(3. + w * 0.5, if von_oben { -1.7 } else { 1.7 });
        mass::angabe(&mut b.d, &b.stil, mitte, wort, mm(z), 0., &format!("{key}:{wort}"), p);
        rand = rand.max(p.x + 3. + w);
    }
    if z0 > 1e-6 {
        let null = bild.quer(-m.s.halb() - 0.22, 0.);
        let wort = b.kuerzel(Angabe::Bruestung);
        let kette = Kette::neu(null, vec2(0., -1.), &[0., z0], format!("{key}:bruestung"));
        b.kette(&kette);
        b.text(null + vec2(1.6, -b.mm(z0) + 3.), wort, ANGABE, false);
        b.linie(bild.quer(-m.s.halb(), z0), bild.quer(-m.s.halb() - 0.25, z0), Strichart::Voll, Stift::Fein);
    }
    rand
}

/// Waagrechter Schnitt durch die Öffnung. Liefert den unteren Rand.
fn grundriss(b: &mut Blatt, m: &Muster<'_>, bild: Bild, nr: usize, nummeriert: bool) -> f32 {
    let (halb, [z0, z1]) = m.roh();
    let ganz = halb + NEBEN;
    let hoehe = z0 + (z1 - z0) * 0.5;
    let s = m.s.waagrecht(hoehe, [-ganz, ganz]);
    schraffieren(b, &s, vec2(1., 0.), &|[u, t]| bild.grund(u, t));
    let dicke = m.s.halb();
    // Brüstung und Boden liegen unter der Schnittebene.
    for t in [-dicke, dicke] {
        b.linie(bild.grund(-halb, t), bild.grund(halb, t), Strichart::Voll, Stift::Mass);
    }
    let auf = if m.richtung == Richtung::Aussen { 1. } else { -1. };
    let key = format!("grund:{nr}");
    if let (Some(masse), Some(a)) = (&m.s.m, m.s.a) {
        let t = [m.s.rahmen - a.rahmen.tiefe * 0.5, m.s.rahmen + a.rahmen.tiefe * 0.5];
        let mut kanten = vec![-masse.stock[0] * 0.5];
        kanten.extend(m.felder().iter().flat_map(|f| f.1));
        kanten.push(masse.stock[0] * 0.5);
        for p in kanten.chunks_exact(2).filter(|p| p[1] - p[0] > 1e-6) {
            let ring = [bild.grund(p[0], t[0]), bild.grund(p[1], t[0]), bild.grund(p[1], t[1]), bild.grund(p[0], t[1])];
            b.ring(&ring, Strichart::Voll, Stift::Schnitt);
        }
        let boegen = m.boegen();
        for (_, u) in m.felder() {
            // Türblätter mit Bogen stehen offen, alle anderen Felder sind zu.
            if !boegen.iter().any(|x| (x.0.min(x.1) - u[0]).abs() < 1e-6) {
                b.linie(bild.grund(u[0], m.s.rahmen), bild.grund(u[1], m.s.rahmen), Strichart::Voll, Stift::Schnitt);
            }
        }
        for (band, frei) in boegen {
            let r = (frei - band).abs();
            let start = m.s.rahmen;
            b.linie(bild.grund(band, start), bild.grund(band, start + auf * r), Strichart::Voll, Stift::Schnitt);
            let bogen: Vec<Pos2> = (0..=18)
                .map(|i| {
                    let w = std::f64::consts::FRAC_PI_2 * f64::from(i) / 18.;
                    bild.grund(band + (frei - band) * w.cos(), start + auf * r * w.sin())
                })
                .collect();
            b.zug(&bogen, Strichart::Voll, Stift::Mass);
        }
        let null = bild.grund(ganz, 0.) + vec2(6., 0.);
        b.kette(&Kette::neu(null, vec2(0., 1.), &[-dicke, t[0], t[1], dicke], format!("{key}:rahmenlage")));
    }
    let null = bild.grund(-ganz, 0.) - vec2(6., 0.);
    let schichten = m.s.schichtgrenzen(hoehe, -halb - NEBEN * 0.8);
    b.kette(&Kette::neu(null, vec2(0., 1.), &schichten, format!("{key}:schichten")));

    let [innen, aussen] = m.schwenk();
    b.marke(bild.grund(-ganz * 0.5, -dicke) - vec2(0., 3.4), m.seiten[0].as_str(), &format!("{key}:innen"));
    b.marke(bild.grund(-ganz * 0.5, dicke) + vec2(0., 3.4), m.seiten[1].as_str(), &format!("{key}:aussen"));
    let titel = if nummeriert { format!("Grundriss zu Schnitt {}", nr + 1) } else { "Grundriss".into() };
    b.text(bild.grund(-ganz, -dicke - innen) - vec2(0., 8.), titel, RAUMNAME, true);
    let y = bild.grund(0., dicke + aussen).y + 12.;
    let mut stationen = vec![-halb, halb];
    if let Some(masse) = &m.s.m {
        stationen.extend([-masse.stock[0] * 0.5, masse.stock[0] * 0.5]);
    }
    let hilfe = vec2(0., bild.grund(0., dicke).y - y + 1.);
    b.kette(&Kette::neu(pos2(bild.x, y), vec2(1., 0.), &stationen, format!("{key}:breite")).hilfslinien(vec![hilfe]));
    y + 4.
}

type Merkmal = (&'static str, fn(&Blatt, &Einbauort) -> String);
/// Was sich von Ort zu Ort unterscheiden kann.
const MERKMALE: [Merkmal; 8] = [
    ("Wandaufbau", |_, o| o.aufbau.clone()),
    ("Brüstung über OKFF", |b, o| b.mass(o.bruestung)),
    ("Anschlag", |_, o| o.anschlag.clone()),
    ("Beschlag", |_, o| o.beschlag.clone()),
    ("Schließung", |_, o| o.schliessung.clone()),
    ("Glas", |_, o| o.glas.clone()),
    ("Schutz und Antrieb", |_, o| o.schutz.clone()),
    ("Zustand", |_, o| if o.bestand { "Bestand".into() } else { "neu".into() }),
];
fn einheitlich(b: &Blatt, typ: &Typ, wert: fn(&Blatt, &Einbauort) -> String) -> Option<String> {
    let alle: BTreeSet<String> = typ.orte.iter().map(|o| wert(b, o)).collect();
    if alle.len() == 1 { alle.into_iter().next() } else { None }
}
fn einbauorte(b: &Blatt, typ: &Typ) -> (Vec<String>, Vec<Vec<String>>) {
    let verschieden: Vec<Merkmal> = MERKMALE.into_iter().filter(|m| einheitlich(b, typ, m.1).is_none()).collect();
    let mut kopf: Vec<String> = ["Nr.", "Geschoss", "Raum", "Wand"].map(String::from).to_vec();
    kopf.extend(verschieden.iter().map(|m| m.0.to_owned()));
    let zeilen = typ
        .orte
        .iter()
        .map(|o| {
            let mut z = vec![o.nummer.clone(), o.geschoss.clone(), o.raumbezug.clone(), o.wand.clone()];
            z.extend(verschieden.iter().map(|m| (m.1)(b, o)));
            z
        })
        .collect();
    (kopf, zeilen)
}
/// Angaben, die für alle Einbauorte gelten.
fn angaben(b: &Blatt, typ: &Typ, m: &Muster<'_>) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    let mut zeile = |name: &str, wert: String| out.push((name.into(), wert));
    let (n, alt) = (typ.stueck(), typ.bestand());
    zeile("Bauart", typ.titel.clone());
    zeile("Stückzahl", match alt {
        0 => format!("{n}"),
        _ if alt == n => format!("{n}, alle Bestand, nichts zu bestellen"),
        _ => format!("{n}, davon {alt} Bestand, {} neu zu bestellen", n - alt),
    });
    zeile("Rohbaumaß", b.masse(typ.rohbau));
    let offen = || OFFEN.to_owned();
    zeile("Rahmenaußenmaß", typ.stock.map_or_else(offen, |s| b.masse(s)));
    zeile("Lichtes Maß", typ.licht.map_or_else(offen, |s| b.masse(s)));
    if let Some(a) = m.s.a {
        let r = &a.rahmen;
        let mut t = format!("Ansicht {}, Tiefe {}, Fuge {}", b.mass(r.ansicht), b.mass(r.tiefe), b.mass(r.fuge));
        if typ.art == Art::Fenster {
            t.push_str(&format!(", unten {}", b.mass(r.fuge_unten)));
        }
        if a.fluegel.len() > 1 {
            t.push_str(&format!(", Pfosten {}", b.mass(r.pfosten)));
        }
        zeile("Rahmen", t);
    }
    zeile("Öffnungsart", typ.teilung.clone());
    if einheitlich(b, typ, MERKMALE[1].1).is_some() {
        let sturz = m.roh().1[1];
        let hoehe = |b: &Blatt, z: f64| format!("{} über OKFF, {} über OKRD", b.mass(z), b.mass(z + m.zone()));
        if m.roh().1[0] > 1e-6 {
            zeile("Brüstung", hoehe(b, m.roh().1[0]));
        }
        zeile("Unterkante Sturz", hoehe(b, sturz));
    }
    for (name, wert) in MERKMALE {
        if name.starts_with("Brüstung") || name == "Zustand" {
            continue;
        }
        if let Some(w) = einheitlich(b, typ, wert) {
            zeile(name, w);
        }
    }
    zeile("Maße", "ohne Zusatz gelten sie roh, Höhen ab OKFF des Geschosses".into());
    if typ.art == Art::Fenster {
        zeile("Verschattung", typ.verschattung.clone().unwrap_or_else(|| "keine eingetragen".into()));
    }
    out
}

/// Fehlende Angaben als Sätze unter dem Blatt.
fn offene(b: &mut Blatt, typ: &Typ, m: &Muster<'_>) {
    if typ.stock.is_none() {
        b.fehlt("Keine Bauart gewählt. Gezeichnet ist nur die Rohbauöffnung.");
    }
    let mut fehlend: Vec<&str> = Vec::new();
    for (name, wert) in MERKMALE {
        if typ.orte.iter().any(|o| wert(b, o) == OFFEN) {
            fehlend.push(name);
        }
    }
    if !fehlend.is_empty() {
        b.fehlt(format!("Nicht eingegeben: {}.", fehlend.join(", ")));
    }
    if typ.stock.is_some() {
        let blatt = if typ.art == Art::Tuer { "Dicke des Türblatts" } else { "Dicke und Aufbau der Verglasung" };
        b.fehlt(format!("Werkstoff und Profil des Rahmens sowie {blatt} führt das Modell nicht. Rahmen und Flügel sind nur mit ihrem Umriss gezeichnet."));
    }
    let unbekannt: BTreeSet<&str> =
        typ.orte.iter().filter(|o| o.aufbau.starts_with("Aufbau offen")).map(|o| o.wand.as_str()).collect();
    if !unbekannt.is_empty() {
        b.fehlt(format!("Wandaufbau fehlt bei Wand {}.", unbekannt.into_iter().collect::<Vec<_>>().join(", ")));
    }
    if typ.art == Art::Fenster && m.s.a.is_some() {
        b.fehlt("Fensterbänke und Abdichtung stehen in den Details, nicht auf diesem Blatt.");
    }
    // Feste Felder und Schiebeflügel haben keine Öffnungslinie.
    if m.s.a.is_some_and(|a| a.fluegel.iter().any(|f| f.art.dreht() || matches!(f.art, Fluegelart::Kipp))) {
        let (art, text) = if m.richtung == Richtung::Aussen {
            (Strichart::Voll, "Öffnungslinie, Flügel geht zum Betrachter auf")
        } else {
            (Strichart::Verdeckt, "Öffnungslinie, Flügel geht vom Betrachter weg auf")
        };
        b.linienart(art, Stift::Mass, "oeffnungslinie", text);
    }
    b.linienart(Strichart::Verdeckt, Stift::Mass, "verdeckt", "Verdeckte Kante, etwa die Rohbauöffnung hinter Putz und Rahmen");
}
