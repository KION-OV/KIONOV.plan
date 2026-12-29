//! Stahlbetondecke mit allem, was die Schalung braucht: Ränder, Höhen,
//! Unterzüge, Stützen, Wände darunter, Öffnungen und Mengen.
//!
//! Beton, Nettofläche und Rand folgen der Mengenliste. Die Schalfläche gibt es
//! dort nicht. Sie entsteht hier: Untersicht ohne Auflager, dazu Deckenrand und
//! Ränder der Öffnungen.
use super::aussparung::platte_name;
use super::rohwand::{waende, Rohwand, Tragend};
use crate::{
    ausbau::geometrie::{self as flaechen, Flaeche},
    baukoerper::{gruendung::Base, Kind as Koerper},
    detail::Book,
    durchbruch,
    kern::{Doc, Pt},
    mitrechnung::mengenliste::zahl,
    platte::{self, decke::Rolle},
    stuetze::{stoff, Hoehen, Schraffur, Stoff},
};

/// Höhen gelten unter diesem Unterschied als gleich.
pub(super) const GLEICH: f64 = 0.002;

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Oeffnung {
    /// Etwa `Luftraum LR-01`, `Treppe` oder `DB-01`.
    pub name: String,
    pub ring: Vec<Pt>,
    /// Durchbruch aus KOD-06. Lage und Größe liefert dann die Aussparung.
    pub durchbruch: bool,
}
#[derive(Clone, Debug)]
pub(crate) struct Unterzug {
    pub id: u32,
    pub name: String,
    pub kontur: Vec<Pt>,
    pub achse: [Pt; 2],
    /// Breite und Höhe unter der Decke.
    pub breite: f64,
    pub hoehe: f64,
    pub querschnitt: String,
    /// Unter- und Oberkante über ±0,00.
    pub z: [f64; 2],
    pub stoff: Option<Stoff>,
    /// Die Decke liegt darauf.
    pub traegt_decke: bool,
}
impl Unterzug {
    pub fn laenge(&self) -> f64 {
        self.achse[0].dist(self.achse[1])
    }
    pub fn beton(&self) -> bool {
        self.stoff.as_ref().is_some_and(|s| s.schraffur == Schraffur::Beton)
    }
    pub fn volumen(&self) -> f64 {
        self.breite * self.hoehe * self.laenge()
    }
    /// Beide Seiten und der Boden, ohne Abzug von Stützen und Wänden.
    pub fn schalung(&self) -> f64 {
        (2. * self.hoehe + self.breite) * self.laenge()
    }
}
#[derive(Clone, Debug)]
pub(crate) struct Stuetze {
    pub id: u32,
    pub name: String,
    pub kontur: Vec<Pt>,
    pub fuss: Pt,
    pub querschnitt: String,
    pub z: [f64; 2],
    pub stoff: Option<Stoff>,
}
/// Deckenfeld mit eigener Höhe oder Dicke, etwa ein Absatz oder Podest.
#[derive(Clone, Debug)]
pub(crate) struct Feld {
    pub name: String,
    pub ring: Vec<Pt>,
    pub loecher: Vec<Vec<Pt>>,
    /// Unter- und Oberkante der Tragschicht über ±0,00.
    pub z: [f64; 2],
    pub geneigt: bool,
}
impl Feld {
    pub fn dicke(&self) -> f64 {
        self.z[1] - self.z[0]
    }
}
/// Mengen der Decke ohne Unterzüge und weitere Felder.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Mengen {
    pub brutto: f64,
    pub netto: f64,
    pub beton: f64,
    /// Länge des Deckenrands und aller Öffnungsränder.
    pub rand: f64,
    pub oeffnungsrand: f64,
    /// Untersicht ohne tragende Wände, Unterzüge und Stützen.
    pub untersicht: f64,
    pub dicke: f64,
}
impl Mengen {
    pub fn deckenrand(&self) -> f64 {
        self.rand * self.dicke
    }
    pub fn oeffnungen(&self) -> f64 {
        self.oeffnungsrand * self.dicke
    }
    pub fn schalung(&self) -> f64 {
        self.untersicht + self.deckenrand() + self.oeffnungen()
    }
}
#[derive(Clone, Debug)]
pub(crate) struct Decke {
    /// Dauerhafte Kennung der Platte.
    pub schluessel: String,
    /// Geschoss, dessen Boden sie trägt. Die Dachplatte steht hinter dem
    /// letzten Geschoss.
    pub ix: usize,
    pub name: String,
    /// Unter- und Oberkante des Betons über ±0,00.
    pub z: [f64; 2],
    /// Fertigfußboden darüber, bei der Dachplatte `None`.
    pub fertig: Option<f64>,
    pub umriss: Vec<Pt>,
    pub netto: Flaeche,
    pub oeffnungen: Vec<Oeffnung>,
    pub waende: Vec<Rohwand>,
    pub unterzuege: Vec<Unterzug>,
    pub stuetzen: Vec<Stuetze>,
    pub felder: Vec<Feld>,
    /// Belegte Betonangabe mit Quelle.
    pub beton: Option<String>,
    pub mengen: Mengen,
    pub offen: Vec<String>,
}
impl Decke {
    pub fn dicke(&self) -> f64 {
        self.z[1] - self.z[0]
    }
}

/// Kennung und Nummer jeder Decke, die auf dieser Baustelle geschalt wird.
/// Bodenplatten stehen im Fundamentplan, Holzbalkendecken haben keine Schalung.
pub(crate) fn decken(book: &Book) -> Vec<(String, usize)> {
    let Some(h) = &book.house else { return Vec::new() };
    let gruendung = &book.volumes.footings;
    let mut out: Vec<(String, usize)> = (1..h.levels.len())
        .filter(|ix| h.levels[*ix].plate.holz.is_none() && !gruendung.is_base(&Base::floor(book, *ix)))
        .map(|ix| (book.identity.key(&format!("slab/{ix}")), ix))
        .collect();
    if h.roof.slab > 0. {
        out.push((book.identity.key("roof-slab"), h.levels.len()));
    }
    out
}
pub(crate) fn name(book: &Book, schluessel: &str) -> Option<String> {
    decken(book).into_iter().find(|d| d.0 == schluessel).map(|d| platte_name(book, d.1))
}

/// Unter- und Oberkante des Betons der Decke `ix`.
fn hoehe(book: &Book, ix: usize) -> Option<[f64; 2]> {
    let h = book.house.as_ref()?;
    Some(match h.levels.get(ix) {
        Some(f) => [h.z(ix) - f.plate.depth(), h.z(ix) - f.plate.finish],
        None => {
            let oben = h.levels.len() - 1;
            let unten = h.z(oben) + h.levels[oben].clear;
            [unten, unten + h.roof.slab]
        }
    })
}

/// Alle Öffnungen, die auch die Mengenliste abzieht, mit ihrem Namen.
fn oeffnungen(book: &Book, ix: usize) -> Vec<Oeffnung> {
    let Some(h) = &book.house else { return Vec::new() };
    let neu = |name: String, ring: Vec<Pt>| Oeffnung { name, ring, durchbruch: false };
    let schornsteine = || crate::schornstein::oeffnungen(book, ix).into_iter().map(|r| neu("Schornstein".into(), r));
    let mut out: Vec<Oeffnung> = Vec::new();
    let Some(f) = h.levels.get(ix) else {
        out.extend(crate::dacheinbau::platte::loecher(book).into_iter().map(|l| neu(l.name, l.ring)));
        out.extend(schornsteine());
        return out;
    };
    let treppen = h.loecher(ix).into_iter().filter(|(lo, hi)| platte::loch_ok(&f.plate.outline, *lo, *hi).is_ok());
    out.extend(treppen.map(|(lo, hi)| {
        neu("Treppe".into(), vec![lo, Pt::new(hi.x, lo.y), hi, Pt::new(lo.x, hi.y)])
    }));
    let bereiche = book.teilebenen.bereiche.values().filter(|b| b.offen_auf(ix));
    out.extend(bereiche.map(|b| neu(b.oeffnung(), b.kontur.clone())));
    out.extend(crate::erschliessung::grube::loecher(book, ix).into_iter().map(|r| neu("Schachtgrube".into(), r)));
    out.extend(schornsteine());
    let teil = durchbruch::Bauteil::Decke(book.identity.key(&format!("slab/{ix}")));
    for (id, x) in book.durchbrueche.0.iter().filter(|(_, x)| x.bauteil == teil) {
        let (p, b, t) = (x.lage.p, x.lage.breite * 0.5, x.lage.hoehe * 0.5);
        let e = |x: f64, y: f64| Pt::new(p.x + x * b, p.y + y * t);
        out.push(Oeffnung {
            name: durchbruch::kennung(*id),
            ring: vec![e(-1., -1.), e(1., -1.), e(1., 1.), e(-1., 1.)],
            durchbruch: true,
        });
    }
    out
}

/// Freie Platten und mehrschichtige Decken mit Betontragschicht. Jedes Feld
/// gehört zu der Decke mit der nächsten Unterkante.
fn felder(book: &Book, ix: usize, offen: &mut Vec<String>) -> Vec<Feld> {
    let lagen: Vec<(usize, f64)> =
        decken(book).into_iter().filter_map(|(_, i)| Some((i, hoehe(book, i)?[0]))).collect();
    let hier = |z: f64| lagen.iter().min_by(|a, b| (a.1 - z).abs().total_cmp(&(b.1 - z).abs())).is_some_and(|l| l.0 == ix);
    let hoehen = Hoehen::aus(book);
    let mut out = Vec::new();
    for d in book.decken.liste.values() {
        let beton = |i: &usize| {
            let s = &d.typ.schichten[*i];
            s.rolle == Rolle::Tragschicht
                && platte::decke::baustoff(&s.stoff).is_some_and(|m| m.role == "REINFORCED_CONCRETE")
        };
        let (Some(i), Some(&p)) = ((0..d.schichten()).find(beton), d.kontur.first()) else { continue };
        let null = hoehen.z(d.ebene);
        let z = [null + d.z_unten(i, p), null + d.z_oben(i, p)];
        if !hier(z[0]) {
            continue;
        }
        let name = format!("Deckenfeld D-{:02}", d.id);
        if !d.gefaelle.is_empty() {
            offen.push(format!("{name}: Gefälle, Höhen gelten an der ersten Ecke."));
        }
        let loecher = d.oeffnungen.iter().filter(|o| o.wirkt(i)).map(|o| o.kontur.clone()).collect();
        out.push(Feld { name, ring: d.kontur.clone(), loecher, z, geneigt: !d.gefaelle.is_empty() });
    }
    for v in &book.volumes.bodies {
        let oben = v.z(book);
        if v.kind != Koerper::Slab || book.volumes.footings.is_base(&Base::body(&v.id)) || !hier(oben - v.depth) {
            continue;
        }
        out.push(Feld {
            name: v.label.clone(),
            ring: v.ring.clone(),
            loecher: v.cuts.iter().map(ausschnitt).collect(),
            z: [oben - v.depth, oben],
            geneigt: false,
        });
    }
    out
}

/// Umriss einer Öffnung in einer freien Platte.
pub(super) fn ausschnitt(c: &crate::baukoerper::Cut) -> Vec<Pt> {
    if c.form.is_empty() {
        vec![c.lo, Pt::new(c.hi.x, c.lo.y), c.hi, Pt::new(c.lo.x, c.hi.y)]
    } else {
        c.form.clone()
    }
}

/// Fläche ohne die Ringe in `ab`.
pub(super) fn ohne(ring: &[Pt], ab: impl IntoIterator<Item = Vec<Pt>>) -> Flaeche {
    let ab = ab.into_iter().fold(Flaeche::new(), |f, r| flaechen::vereinigen(&f, &flaechen::aus_kontur(&r)));
    flaechen::abziehen(&flaechen::vereinigen(&Flaeche::new(), &flaechen::aus_kontur(ring)), &ab)
}
fn umfang(r: &[[f64; 2]]) -> f64 {
    (0..r.len()).map(|i| r[i]).zip((0..r.len()).map(|i| r[(i + 1) % r.len()])).map(|(a, b)| (a[0] - b[0]).hypot(a[1] - b[1])).sum()
}

/// Belegte Betonangabe eines Bauteils aus den übernommenen Tragwerksvorgaben.
pub(super) fn beton(vorgaben: &[tragwerk::Vorgabe], schluessel: &str) -> Option<String> {
    vorgaben.iter().filter(|v| v.bauteil == schluessel && v.gilt).find_map(|v| match &v.angabe {
        tragwerk::Angabe::Material(m) => Some(format!("{m} ({})", v.quelle.as_ref()?)),
        _ => None,
    })
}

pub(crate) fn decke(doc: &Doc, book: &Book, schluessel: &str) -> Result<Decke, String> {
    let ix = decken(book).into_iter().find(|d| d.0 == schluessel).map(|d| d.1);
    let ix = ix.ok_or("Diese Decke gibt es nicht mehr oder sie hat keine Schalung.")?;
    let h = book.house.as_ref().ok_or("Das Gebäude hat noch keine Geschosse.")?;
    let z = hoehe(book, ix).ok_or("Die Höhe der Decke fehlt.")?;
    let geschoss = h.levels.get(ix);
    let umriss = geschoss.map_or(&h.roof.outline, |f| &f.plate.outline).clone();
    let unter = ix - 1;
    let hoehen = Hoehen::aus(book);
    let mut offen = Vec::new();

    let oeffnungen = oeffnungen(book, ix);
    let netto = ohne(&umriss, oeffnungen.iter().map(|o| o.ring.clone()));
    let waende = waende(h.doc(doc, unter), book, h.levels[unter].clear);
    let unterzuege: Vec<Unterzug> = book
        .tragwerk
        .traeger
        .values()
        .filter(|t| t.ebene == unter)
        .map(|t| {
            let (unten, oben) = t.z(&hoehen);
            Unterzug {
                id: t.id,
                name: t.kennung(),
                kontur: t.kontur(),
                achse: [t.a, t.b],
                breite: t.querschnitt.breite(),
                hoehe: t.querschnitt.tiefe(),
                querschnitt: t.querschnitt.text(),
                z: [unten, oben],
                stoff: stoff(&t.stoff),
                traegt_decke: (oben - z[0]).abs() < GLEICH,
            }
        })
        .collect();
    let stuetzen: Vec<Stuetze> = book
        .tragwerk
        .stuetzen
        .values()
        .filter(|s| s.ebene == unter)
        .map(|s| {
            let (unten, oben) = s.z(&hoehen);
            Stuetze {
                id: s.id,
                name: s.kennung(),
                kontur: s.kontur(),
                fuss: s.fuss,
                querschnitt: s.querschnitt.text(),
                z: [unten, oben],
                stoff: stoff(&s.stoff),
            }
        })
        .collect();

    let mut auflager = Flaeche::new();
    for w in waende.iter().filter(|w| w.tragend == Tragend::Ja && !w.form) {
        auflager = flaechen::vereinigen(&auflager, &w.kopf);
    }
    let ringe = unterzuege.iter().filter(|t| t.traegt_decke).map(|t| &t.kontur);
    for r in ringe.chain(stuetzen.iter().filter(|s| (s.z[1] - z[0]).abs() < GLEICH).map(|s| &s.kontur)) {
        auflager = flaechen::vereinigen(&auflager, &flaechen::aus_kontur(r));
    }
    let brutto = platte::flaeche(&umriss);
    let abzug = if geschoss.is_some() {
        crate::mengen::plattenabzug(h, book, ix)
    } else {
        crate::dacheinbau::platte::abzug(book)
    };
    let dicke = z[1] - z[0];
    let mengen = Mengen {
        brutto,
        netto: (brutto - abzug).max(0.),
        beton: (brutto - abzug).max(0.) * dicke,
        rand: netto.iter().filter_map(|t| t.first()).map(|r| umfang(r)).sum(),
        oeffnungsrand: netto.iter().flat_map(|t| t.iter().skip(1)).map(|r| umfang(r)).sum(),
        untersicht: flaechen::inhalt(&flaechen::abziehen(&netto, &auflager)),
        dicke,
    };
    let gezeichnet = flaechen::inhalt(&netto);
    if (gezeichnet - mengen.netto).abs() > 0.001 {
        offen.push(format!(
            "Fläche der Zeichnung {} m² und der Mengenliste {} m² weichen ab. Öffnungen prüfen.",
            zahl(gezeichnet, 3),
            zahl(mengen.netto, 3)
        ));
    }

    let nennen = |f: &dyn Fn(&Rohwand) -> bool| {
        waende.iter().filter(|w| !w.kopf.is_empty() && f(w)).map(Rohwand::name).collect::<Vec<_>>().join(", ")
    };
    let ungeklaert = nennen(&|w| w.tragend == Tragend::Offen);
    if !ungeklaert.is_empty() {
        offen.push(format!("Tragfunktion ungeklärt: {ungeklaert}. Die Schalfläche enthält ihre Auflager."));
    }
    let angenommen = nennen(&|w| w.stoff.is_none());
    if !angenommen.is_empty() {
        offen.push(format!("Wandaufbau nicht bestätigt: {angenommen}. Als Rohbau gilt die ganze Wanddicke."));
    }
    let formen = nennen(&|w| w.form);
    if !formen.is_empty() {
        offen.push(format!("Wände mit besonderer Form: {formen}. Ihr Auflager ist nicht abgezogen."));
    }
    let vorgaben = crate::agent::tragwerk::vorgaben(doc, book);
    let beton = beton(&vorgaben, schluessel);
    if beton.is_none() {
        offen.push("Betonfestigkeitsklasse der Decke nicht belegt.".into());
    }
    offen.push("Expositionsklasse, Betondeckung und Sichtbetonanforderung: keine Angabe im Modell.".into());
    if unterzuege.iter().any(|t| !t.beton()) {
        offen.push("Träger aus Stahl oder Holz sind keine Schalung. Ihre Auflager stehen in der Tragwerksplanung.".into());
    }
    let felder = felder(book, ix, &mut offen);
    Ok(Decke {
        schluessel: schluessel.into(),
        ix,
        name: platte_name(book, ix),
        z,
        fertig: geschoss.map(|_| h.z(ix)),
        umriss,
        netto,
        oeffnungen,
        waende,
        unterzuege,
        stuetzen,
        felder,
        beton,
        mengen,
        offen,
    })
}
