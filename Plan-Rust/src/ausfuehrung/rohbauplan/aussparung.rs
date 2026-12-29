//! Durchbrüche aus KOD-06 und Rohrdurchführungen des Kellers als Aussparungen
//! mit Lage, Größe und Stand. Grundriss, Schalplan, Aussparungsplan und Liste
//! lesen alle nur [`aussparungen`]. Dadurch steht überall dasselbe Maß.
//!
//! Hergestellt heißt hier: Die Öffnung ist im Modell. Angefragte und
//! zugestimmte Durchbrüche erscheinen gestrichelt mit ihrem Stand. Abgelehnte
//! werden nicht gezeichnet, ein Hinweis nennt sie.
use super::rohwand::{dot, quer, waende, Rohwand};
use crate::{
    detail::Book,
    durchbruch::{self, Bauteil, Lage, Stand},
    kern::{Doc, Pt},
    netze::gesamt,
    stuetze::Hoehen,
};
use std::collections::BTreeMap;

/// Bauteil mit der Aussparung.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Traeger {
    Wand(u32),
    /// Geschossplatte mit ihrem Geschoss. Null ist die Bodenplatte.
    Platte(usize),
    Unterzug(u32),
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Zustimmung {
    Durchbruch(Stand),
    /// Rohrdurchführung im Keller ohne Anfrage an das Tragwerk.
    Ohne,
}
impl Zustimmung {
    pub fn titel(&self) -> String {
        match self {
            Self::Durchbruch(s) => s.titel(),
            Self::Ohne => "Zustimmung offen".into(),
        }
    }
    /// Die Öffnung ist im Modell und die Zustimmung gilt.
    pub fn fest(&self) -> bool {
        matches!(self, Self::Durchbruch(Stand::Hergestellt))
    }
}

/// Lage in einer Richtung: Abstand, Größe, Rest bis zur Gegenseite.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Bezug {
    /// Woran gemessen wird, etwa `W-01`.
    pub von: String,
    pub bis: String,
    /// Punkt auf der ersten Kante, in der Flucht der Öffnungsmitte.
    pub null: Pt,
    pub richtung: Pt,
    /// Vor der Öffnung, Öffnung, danach. In Metern.
    pub mass: [f64; 3],
}
impl Bezug {
    /// Stationen für eine Maßkette ab `null`.
    pub fn stationen(&self) -> [f64; 4] {
        let [a, b, c] = self.mass;
        [0., a, a + b, a + b + c]
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Aussparung {
    /// Dauerhafte Nummer, etwa `DB-01` oder `DD-01`.
    pub nr: String,
    /// Geschoss, in dem die Aussparung gebaut wird. Eine Decke gehört zum
    /// Geschoss darunter, die Bodenplatte zu ihrem eigenen.
    pub geschoss: usize,
    pub bauteil: Traeger,
    pub bauteil_name: String,
    pub mitte: Pt,
    /// Umriss im Grundriss, bei Wänden über die Dicke des Rohbaus.
    pub umriss: Vec<Pt>,
    /// Durchmesser einer runden Aussparung.
    pub rund: Option<f64>,
    /// Entlang der Wand, bei Platten in X.
    pub breite: f64,
    /// Senkrecht, bei Platten in Y.
    pub hoehe: f64,
    /// Dicke des Rohbaus an dieser Stelle.
    pub tiefe: Option<f64>,
    pub bezuege: Vec<Bezug>,
    /// Unterkante über Oberkante Rohdecke des Geschosses, nur bei Wänden und
    /// Unterzügen.
    pub ueber_rohdecke: Option<f64>,
    /// Unterkante über ±0,00.
    pub unterkante: Option<f64>,
    pub gewerk: Option<&'static str>,
    pub leitung: String,
    pub stand: Zustimmung,
}
impl Aussparung {
    pub fn art(&self) -> &'static str {
        match self.bauteil {
            Traeger::Wand(_) => "Wanddurchbruch",
            Traeger::Platte(0) => "Durchbruch Bodenplatte",
            Traeger::Platte(_) => "Deckendurchbruch",
            Traeger::Unterzug(_) => "Durchbruch Unterzug",
        }
    }
    /// Zahl aus der dauerhaften Nummer.
    pub fn nummer(&self) -> u32 {
        self.nr.chars().filter(char::is_ascii_digit).collect::<String>().parse().unwrap_or(0)
    }
}

/// Alle Aussparungen und was sich nicht darstellen lässt.
#[derive(Clone, Debug, Default)]
pub(crate) struct Liste {
    pub teile: Vec<Aussparung>,
    pub offen: Vec<String>,
}
impl Liste {
    pub fn im_geschoss(&self, ix: usize) -> impl Iterator<Item = &Aussparung> {
        self.teile.iter().filter(move |a| a.geschoss == ix)
    }
    pub fn in_platte(&self, ix: usize) -> impl Iterator<Item = &Aussparung> {
        self.teile.iter().filter(move |a| a.bauteil == Traeger::Platte(ix))
    }
}

/// Gewerk zu einem Leitungsnetz.
fn gewerk(netz: &str) -> Option<&'static str> {
    Some(match netz {
        "power" => "Elektro",
        "supply" | "extract" | "transfer" => "Lüftung",
        "heat" | "return" => "Heizung",
        "cold" | "cooling_return" => "Kälte",
        "water" | "drain" => "Sanitär",
        _ => return None,
    })
}

struct Umfeld<'a> {
    doc: &'a Doc,
    book: &'a Book,
    hoehen: Hoehen,
    /// Rohbauwände je Geschoss, erst bei Bedarf gerechnet.
    waende: BTreeMap<usize, Vec<Rohwand>>,
}
impl<'a> Umfeld<'a> {
    fn waende(&mut self, ix: usize) -> &[Rohwand] {
        let (doc, book, hoehen) = (self.doc, self.book, &self.hoehen);
        self.waende.entry(ix).or_insert_with(|| {
            let plan = book.house.as_ref().map_or(doc, |h| h.doc(doc, ix));
            waende(plan, book, hoehen.decke_unten(ix) - hoehen.z(ix))
        })
    }
    /// Fußbodenaufbau des Geschosses.
    fn aufbau(&self, ix: usize) -> Option<f64> {
        Some(self.book.house.as_ref()?.levels.get(ix)?.plate.finish)
    }
}

pub(crate) fn aussparungen(doc: &Doc, book: &Book) -> Liste {
    let mut u = Umfeld { doc, book, hoehen: Hoehen::aus(book), waende: BTreeMap::new() };
    let mut out = Liste::default();
    let anfragen = &book.durchbruchsanfragen.liste;
    let mut ids: Vec<u32> = anfragen.keys().chain(book.durchbrueche.0.keys()).copied().collect();
    ids.sort_unstable();
    ids.dedup();
    let strecken = if ids.is_empty() { Vec::new() } else { gesamt::strecken(book).0 };
    for id in ids {
        let nr = durchbruch::kennung(id);
        let anfrage = anfragen.get(&id);
        let im_modell = book.durchbrueche.0.get(&id);
        let stand = durchbruch::stand(id, doc, book);
        if stand == Some(Stand::Abgelehnt) && im_modell.is_none() {
            out.offen.push(format!("{nr} ist abgelehnt und nicht gezeichnet."));
            continue;
        }
        // Was im Modell offen ist, zählt vor dem, was angefragt ist.
        let lage = match (im_modell, anfrage) {
            (Some(x), _) => Ok((x.bauteil.clone(), x.lage)),
            (None, Some(a)) => a.lage(id, &a.gilt(), doc, book).map(|l| (a.bauteil.clone(), l)),
            (None, None) => continue,
        };
        match lage.and_then(|(b, l)| durchbruch_teil(&mut u, &nr, &b, &l)) {
            Ok(mut a) => {
                let strecke = anfrage.and_then(|x| strecken.iter().find(|s| s.id == x.leitung));
                a.gewerk = strecke.and_then(|s| gewerk(&s.netz));
                a.leitung = match (strecke, anfrage) {
                    (Some(s), _) => s.titel.clone(),
                    (None, Some(x)) => x.namen[0].clone(),
                    _ => String::new(),
                };
                a.stand = stand.map_or(Zustimmung::Ohne, Zustimmung::Durchbruch);
                out.teile.push(a);
            }
            Err(e) => out.offen.push(format!("{nr}: Lage offen. {}.", e.trim_end_matches('.'))),
        }
    }
    keller(&mut u, &mut out);
    out
}

fn durchbruch_teil(u: &mut Umfeld<'_>, nr: &str, teil: &Bauteil, l: &Lage) -> Result<Aussparung, String> {
    let book = u.book;
    let heute = durchbruch::Teil::neu(teil, u.doc, book)?;
    let ix = heute.ix;
    let roh = Aussparung {
        nr: nr.into(),
        geschoss: ix,
        bauteil: Traeger::Platte(ix),
        bauteil_name: String::new(),
        mitte: l.p,
        umriss: heute.umriss(l),
        rund: None,
        breite: l.breite,
        hoehe: l.hoehe,
        tiefe: None,
        bezuege: Vec::new(),
        ueber_rohdecke: None,
        unterkante: None,
        gewerk: None,
        leitung: String::new(),
        stand: Zustimmung::Ohne,
    };
    let unten = l.z - l.hoehe * 0.5;
    let boden = u.hoehen.z(ix);
    let ueber_rohdecke = u.aufbau(ix).map(|a| unten + a);
    Ok(match teil {
        Bauteil::Wand(id) => {
            let waende = u.waende(ix);
            let w = waende.iter().find(|w| w.id == *id).ok_or("Die Rohbauwand fehlt")?;
            let x = dot(l.p - w.a, w.u);
            let (von, bis) = (x - l.breite * 0.5, x + l.breite * 0.5);
            Aussparung {
                bauteil: Traeger::Wand(*id),
                bauteil_name: w.name(),
                umriss: w.feld(von, bis),
                tiefe: Some(w.kerndicke()),
                bezuege: vec![in_der_wand(w, waende, von, bis)],
                ueber_rohdecke,
                unterkante: Some(boden + unten),
                ..roh
            }
        }
        Bauteil::Decke(_) => {
            let plate = &book.house.as_ref().ok_or("Die Geschossplatte fehlt")?.levels[ix].plate;
            Aussparung {
                geschoss: ix.saturating_sub(1),
                bauteil_name: platte_name(book, ix),
                tiefe: Some(plate.slab),
                bezuege: in_der_platte(&plate.outline, l.p, [l.breite, l.hoehe]),
                unterkante: Some(boden - plate.depth()),
                ..roh
            }
        }
        Bauteil::Traeger(id) => {
            let t = book.tragwerk.traeger.get(id).ok_or("Der Unterzug fehlt")?;
            let richtung = (t.b - t.a) * t.laenge().max(1e-9).recip();
            let vor = dot(l.p - t.a, richtung) - l.breite * 0.5;
            let name = t.kennung();
            Aussparung {
                bauteil: Traeger::Unterzug(*id),
                tiefe: Some(t.querschnitt.breite()),
                bezuege: vec![Bezug {
                    von: format!("Anfang {name}"),
                    bis: format!("Ende {name}"),
                    null: t.a,
                    richtung,
                    mass: [vor, l.breite, t.laenge() - vor - l.breite],
                }],
                bauteil_name: name,
                ueber_rohdecke,
                unterkante: Some(boden + unten),
                ..roh
            }
        }
    })
}

pub(crate) fn platte_name(book: &Book, ix: usize) -> String {
    if ix == 0 {
        "Bodenplatte".into()
    } else {
        format!("Decke über {}", book.level_name(ix - 1))
    }
}

/// Nächste Rohbaukanten links und rechts der Öffnung. Ohne Querwand zählt
/// das Ende der Wand.
fn in_der_wand(w: &Rohwand, alle: &[Rohwand], von: f64, bis: f64) -> Bezug {
    const T: f64 = 1e-4;
    let mut links = (f64::MIN, String::new());
    let mut rechts = (f64::MAX, String::new());
    for o in alle.iter().filter(|o| o.id != w.id) {
        let Some([a, b]) = w.kreuzung(o) else { continue };
        if b <= von + T && b > links.0 {
            links = (b, o.name());
        }
        if a >= bis - T && a < rechts.0 {
            rechts = (a, o.name());
        }
    }
    let ende = || format!("Ende {}", w.name());
    if links.0 == f64::MIN {
        links = ((w.laengs[0][0] + w.laengs[1][0]) * 0.5, ende());
    }
    if rechts.0 == f64::MAX {
        rechts = ((w.laengs[0][1] + w.laengs[1][1]) * 0.5, ende());
    }
    let mitte = (w.quer[0] + w.quer[1]) * 0.5;
    Bezug {
        null: w.ort(links.0, mitte),
        mass: [von - links.0, bis - von, rechts.0 - bis],
        von: links.1,
        bis: rechts.1,
        richtung: w.u,
    }
}

/// Abstand zum Plattenrand in X und Y, gemessen durch die Mitte der Öffnung.
pub(crate) fn in_der_platte(umriss: &[Pt], p: Pt, groesse: [f64; 2]) -> Vec<Bezug> {
    let mut out = Vec::new();
    for (i, richtung) in [Pt::new(1., 0.), Pt::new(0., 1.)].into_iter().enumerate() {
        let v = quer(richtung);
        let halb = groesse[i] * 0.5;
        let (mut vor, mut nach) = (f64::MIN, f64::MAX);
        for (j, &a) in umriss.iter().enumerate() {
            let b = umriss[(j + 1) % umriss.len()];
            let (h, k) = (dot(a - p, v), dot(b - p, v));
            if (h > 0.) != (k > 0.) {
                let s = dot(a + (b - a) * (h / (h - k)) - p, richtung);
                if s <= 0. {
                    vor = vor.max(s);
                } else {
                    nach = nach.min(s);
                }
            }
        }
        if vor > f64::MIN && nach < f64::MAX {
            out.push(Bezug {
                von: "Plattenrand".into(),
                bis: "Plattenrand".into(),
                null: p + richtung * vor,
                richtung,
                mass: [-vor - halb, groesse[i], nach - halb],
            });
        }
    }
    out
}

/// Rohrdurchführungen des Kellers. Sie haben ein Rohrmaß, aber keine Anfrage
/// an das Tragwerk. Die Größe der Aussparung bleibt deshalb offen.
fn keller(u: &mut Umfeld<'_>, out: &mut Liste) {
    let book = u.book;
    for (id, r) in &book.keller.durchdringungen {
        let nr = crate::keller::rohrkennung(*id);
        let halb = r.durchmesser * 0.5;
        let ecke = |x: f64, y: f64| Pt::new(r.ort.x + x * halb, r.ort.y + y * halb);
        let roh = Aussparung {
            nr: nr.clone(),
            geschoss: 0,
            bauteil: Traeger::Platte(0),
            bauteil_name: platte_name(book, 0),
            mitte: r.ort,
            umriss: vec![ecke(-1., -1.), ecke(1., -1.), ecke(1., 1.), ecke(-1., 1.)],
            rund: Some(r.durchmesser),
            breite: r.durchmesser,
            hoehe: r.durchmesser,
            tiefe: None,
            bezuege: Vec::new(),
            ueber_rohdecke: None,
            unterkante: None,
            gewerk: None,
            leitung: r.name.clone(),
            stand: Zustimmung::Ohne,
        };
        out.offen.push(format!(
            "{nr} {}: Rohr Ø {:.0} mm. Größe der Aussparung, Gewerk und Zustimmung offen.",
            r.name,
            r.durchmesser * 1000.
        ));
        let Some(z) = r.hoehe else {
            let platte = book.house.as_ref().and_then(|h| Some((h.z(0), &h.levels.first()?.plate)));
            out.teile.push(match platte {
                Some((boden, p)) => Aussparung {
                    tiefe: Some(p.slab),
                    bezuege: in_der_platte(&p.outline, r.ort, [r.durchmesser; 2]),
                    unterkante: Some(boden - p.depth()),
                    ..roh
                },
                None => roh,
            });
            continue;
        };
        let ix = (0..u.hoehen.anzahl()).rev().find(|ix| u.hoehen.z(*ix) <= z).unwrap_or(0);
        let (boden, aufbau) = (u.hoehen.z(ix), u.aufbau(ix));
        let waende = u.waende(ix);
        // Wie im Keller zählt die nächste Wand zum angegebenen Ort.
        let abstand = |w: &Rohwand| {
            let x = dot(r.ort - w.a, w.u).clamp(0., w.laenge());
            r.ort.dist(w.a + w.u * x)
        };
        let Some(w) = waende.iter().min_by(|a, b| abstand(a).total_cmp(&abstand(b))) else {
            out.offen.push(format!("{nr}: Im Geschoss steht keine Rohbauwand."));
            continue;
        };
        let x = dot(r.ort - w.a, w.u).clamp(halb, (w.laenge() - halb).max(halb));
        out.teile.push(Aussparung {
            geschoss: ix,
            bauteil: Traeger::Wand(w.id),
            bauteil_name: w.name(),
            mitte: w.a + w.u * x,
            umriss: w.feld(x - halb, x + halb),
            tiefe: Some(w.kerndicke()),
            bezuege: vec![in_der_wand(w, waende, x - halb, x + halb)],
            ueber_rohdecke: aufbau.map(|a| z - halb - boden + a),
            unterkante: Some(z - halb),
            ..roh
        });
    }
}
