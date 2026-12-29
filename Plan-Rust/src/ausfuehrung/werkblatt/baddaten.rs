//! PLN-16 · Alles, was ein Badplan zeigt: Wandseiten mit Öffnungen, Vorwand und
//! Belag, Sanitärobjekte mit Achsen, Anschlüsse mit Höhen und Bewegungsflächen.
//! Raum und Wandseiten kommen aus der Wandabwicklung (PLN-05). Was im Modell
//! fehlt, steht in [`Bad::offen`].
use crate::ausbau::{geometrie, Art as Ausbauart, Stoff};
use crate::barrierefrei;
use crate::detail::Book;
use crate::kern::{Doc, Kind, Pt};
use crate::moebel::{sanitaerobjekte, Sanitaerobjekt};
use crate::netze::trinkwasser;
use crate::planbuch::abwicklung::{self, Raumort};
use crate::trinkwasser::Punktart;

/// So nah an der Wandfläche oder ihrer Bekleidung gilt ein Objekt als angestellt.
const ANLIEGEND: f64 = 0.06;
/// So weit darf ein Anschluss hinter der Wandfläche oder davor liegen.
const ANSCHLUSS: f64 = 0.35;

pub(super) fn dot(a: Pt, b: Pt) -> f64 {
    a.x * b.x + a.y * b.y
}

/// Bekleidung einer Wandseite, etwa Vorwand oder Fliesen.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Bekleidung {
    pub id: u32,
    pub name: String,
    pub aufbau: String,
    pub dicke: f64,
    /// Unter- und Oberkante über OK Fertigfußboden des Geschosses.
    pub z: [f64; 2],
    /// Mit Hohlraum für Leitungen.
    pub vorwand: bool,
    /// Sichtbare Schicht ist ein Belag oder Putz.
    pub belag: bool,
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Loch {
    pub nummer: String,
    pub tuer: bool,
    /// Abstand der Kanten ab der linken Ecke.
    pub von: f64,
    pub bis: f64,
    pub unten: f64,
    pub oben: f64,
}
/// Sanitärobjekt in der Ansicht einer Wandseite.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Stelle {
    /// Stelle in [`Bad::objekte`].
    pub objekt: usize,
    pub von: f64,
    pub bis: f64,
    /// Achse, wenn das Objekt mit dem Rücken an dieser Wand steht.
    pub achse: Option<f64>,
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Wandseite {
    pub a: Pt,
    pub b: Pt,
    pub laenge: f64,
    pub bekleidung: Vec<Bekleidung>,
    pub oeffnungen: Vec<Loch>,
    pub stellen: Vec<Stelle>,
    /// Stellen in [`Bad::anschluesse`] mit Abstand ab der linken Ecke.
    pub anschluesse: Vec<(usize, f64)>,
}
impl Wandseite {
    /// Dicke aller Bekleidungen.
    pub fn tiefe(&self) -> f64 {
        self.bekleidung.iter().map(|b| b.dicke).sum()
    }
    pub fn vorwand(&self) -> Option<&Bekleidung> {
        self.bekleidung.iter().find(|b| b.vorwand)
    }
    /// Entlang der Wand nach rechts und von der Wand in den Raum.
    pub fn richtung(&self) -> (Pt, Pt) {
        let u = (self.b - self.a) * self.laenge.recip();
        (u, Pt::new(-u.y, u.x))
    }
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Objekt {
    pub id: String,
    pub art: &'static str,
    pub umriss: [Pt; 4],
    pub linien: Vec<[Pt; 4]>,
    /// Breite, Tiefe, Höhe.
    pub mass: [f64; 3],
    pub unten: f64,
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Anschluss {
    pub abwasser: bool,
    pub name: String,
    pub ort: Pt,
    /// Über OK Fertigfußboden des Geschosses.
    pub hoehe: f64,
    /// Zugehöriges Objekt in [`Bad::objekte`].
    pub objekt: Option<usize>,
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Flaeche {
    pub name: String,
    pub mass: String,
    pub kontur: Vec<Pt>,
}

pub(crate) struct Bad {
    pub ort: Raumort,
    /// OK Fertigfußboden des Geschosses über ±0,00.
    pub z: f64,
    /// Dicke des Bodenaufbaus nach Geschossplatte.
    pub zone: f64,
    /// Fertiger Boden und fertige Decke im Raum über `z`.
    pub boden: f64,
    pub decke: f64,
    /// Nummern im Innenausbau.
    pub boden_id: Option<u32>,
    pub decke_id: Option<u32>,
    pub bodenbelag: Option<String>,
    pub deckenbekleidung: Option<String>,
    pub seiten: Vec<Wandseite>,
    pub objekte: Vec<Objekt>,
    pub anschluesse: Vec<Anschluss>,
    pub flaechen: Vec<Flaeche>,
    pub offen: Vec<String>,
}

/// Heißt der Raum wie ein Sanitärraum?
fn sanitaername(name: &str) -> bool {
    name.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .any(|w| ["bad", "wc", "dusch", "sanit", "toilette", "waschraum"].iter().any(|a| w.starts_with(a)))
}
fn im_raum(r: &Raumort, p: Pt) -> bool {
    r.raum.punkte.len() > 2 && crate::gelaende::contains_path(&r.raum.punkte, &[p])
}
/// Mitte der Stellfläche.
fn mitte(r: &[Pt; 4]) -> Pt {
    (r[0] + r[2]) * 0.5
}
fn sanitaer(book: &Book) -> Vec<(Sanitaerobjekt, [Pt; 4])> {
    sanitaerobjekte(book)
        .into_iter()
        .filter_map(|o| {
            let p = book.volumes.furniture.iter().find(|p| p.id == o.id)?;
            Some((o, p.umriss()))
        })
        .collect()
}
/// Räume mit Sanitärobjekten außer der Küche und Räume, die wie ein Bad heißen.
pub(crate) fn raeume(doc: &Doc, book: &Book) -> Vec<Raumort> {
    let objekte = sanitaer(book);
    abwicklung::raeume(doc, book)
        .into_iter()
        .filter(|r| {
            let belegt = |(o, u): &(Sanitaerobjekt, [Pt; 4])| {
                o.ix == r.ix && !matches!(o.art, "Spüle" | "Waschmaschine") && im_raum(r, mitte(u))
            };
            sanitaername(&r.name) || objekte.iter().any(belegt)
        })
        .collect()
}

/// Bekleidungen je Wandseite, von der Wand in den Raum.
fn bekleidungen(lagen: &[(u32, Result<geometrie::Lage, String>)], book: &Book, a: Pt, b: Pt) -> Vec<Bekleidung> {
    let l = a.dist(b);
    let u = (b - a) * l.recip();
    let n = Pt::new(-u.y, u.x);
    let mut out = Vec::new();
    for (id, lage) in lagen {
        let (Ok(lage), Some(typ)) = (lage, book.ausbau.get(*id).map(|x| &x.typ)) else { continue };
        if lage.art != Ausbauart::Wand {
            continue;
        }
        let hier = lage.tiefen.iter().find(|(p, q, t)| {
            let m = (*p + *q) * 0.5 - a;
            *t > 1e-6 && dot(m, n).abs() < 0.005 && (-0.005..=l + 0.005).contains(&dot(m, u))
        });
        let Some((_, _, dicke)) = hier else { continue };
        let unten = lage.teile.iter().map(|t| t.unten).fold(f64::INFINITY, f64::min);
        let oben = lage.teile.iter().map(|t| t.oben).fold(f64::NEG_INFINITY, f64::max);
        out.push(Bekleidung {
            id: *id,
            name: typ.name.clone(),
            aufbau: typ.aufbau(),
            dicke: *dicke,
            z: [unten, oben].map(|z| z - lage.hoehen.ffb),
            vorwand: typ.schichten.iter().any(|s| s.stoff.hohl()),
            belag: typ.schichten.last().is_some_and(|s| matches!(s.stoff, Stoff::Belag | Stoff::Putz)),
        });
    }
    // Die Vorwand steht an der Wand, Fliesen liegen davor.
    out.sort_by_key(|b| (!b.vorwand, b.id));
    out
}

fn anschluesse(doc: &Doc, book: &Book, r: &Raumort, z: f64, objekte: &[(Sanitaerobjekt, [Pt; 4])]) -> Vec<Anschluss> {
    let mut out = Vec::new();
    let netze = [(false, trinkwasser::straenge(doc, book)), (true, trinkwasser::abwasser(doc, book))];
    for (abwasser, netze) in netze {
        for p in netze.values().flat_map(|n| n.punkte.values()) {
            let nah = im_raum(r, p.ort) || am_rand(r, p.ort);
            if p.art != Punktart::Entnahme || p.geschoss != r.ix || !nah {
                continue;
            }
            let fest = p.objekt.as_ref().and_then(|id| objekte.iter().position(|(o, _)| o.id == *id));
            let nahe = || {
                let (i, d) = objekte
                    .iter()
                    .enumerate()
                    .map(|(i, (o, _))| (i, o.abstand(p.ort)))
                    .min_by(|a, b| a.1.total_cmp(&b.1))?;
                (d <= ANSCHLUSS).then_some(i)
            };
            out.push(Anschluss { abwasser, name: p.name.clone(), ort: p.ort, hoehe: p.hoehe - z, objekt: fest.or_else(nahe) });
        }
    }
    out.sort_by(|a, b| {
        (a.abwasser, &a.name).cmp(&(b.abwasser, &b.name)).then(a.ort.x.total_cmp(&b.ort.x)).then(a.ort.y.total_cmp(&b.ort.y))
    });
    out
}
fn am_rand(r: &Raumort, p: Pt) -> bool {
    abwicklung::seiten(&r.raum.punkte).iter().any(|&(a, b)| lot(a, b, p).is_some_and(|(_, q)| q.abs() <= ANSCHLUSS))
}
/// Abstand entlang der Seite und davor. `None` neben der Seite.
fn lot(a: Pt, b: Pt, p: Pt) -> Option<(f64, f64)> {
    let l = a.dist(b);
    let u = (b - a) * l.recip();
    let x = dot(p - a, u);
    (-1e-6..=l + 1e-6).contains(&x).then(|| (x, dot(p - a, Pt::new(-u.y, u.x))))
}

/// Seite, an der ein Objekt oder ein Anschluss steht.
fn stelle(o: &Objekt, nr: usize, s: &Wandseite) -> Option<Stelle> {
    let (u, n) = s.richtung();
    let lage = o.umriss.map(|p| (dot(p - s.a, u), dot(p - s.a, n)));
    let spanne = |f: fn(&(f64, f64)) -> f64| {
        lage.iter().map(f).fold([f64::INFINITY, f64::NEG_INFINITY], |[a, b], v| [a.min(v), b.max(v)])
    };
    let (laengs, vor) = (spanne(|p| p.0), spanne(|p| p.1));
    let (von, bis) = (laengs[0].max(0.), laengs[1].min(s.laenge));
    if vor[0] < -0.05 || vor[0] > s.tiefe() + ANLIEGEND || bis - von < 0.02 {
        return None;
    }
    // Die Punkte 0 und 1 des Umrisses liegen an der Rückseite.
    let ruecken = (lage[0].1 - vor[0]).abs() < 0.005 && (lage[1].1 - vor[0]).abs() < 0.005;
    Some(Stelle { objekt: nr, von, bis, achse: ruecken.then(|| (lage[0].0 + lage[1].0) * 0.5) })
}

pub(crate) fn lesen(doc: &Doc, book: &Book, key: &str) -> Result<Bad, String> {
    let ort = abwicklung::raeume(doc, book)
        .into_iter()
        .find(|r| r.key == key)
        .ok_or("Diesen Raum gibt es im Modell nicht mehr.")?;
    if ort.raum.punkte.len() < 3 {
        return Err("Die Kontur dieses Raums ist nicht geschlossen.".into());
    }
    let d = geometrie::ebenen_doc(doc, book, ort.ix).ok_or("Das Geschoss fehlt.")?;
    let h = geometrie::hoehen(doc, book, ort.ix);
    let lagen: Vec<_> = geometrie::ebene(doc, book, ort.ix)
        .into_iter()
        .filter(|(id, _)| match book.ausbau.get(*id).map(|a| &a.ort) {
            Some(crate::ausbau::Ort::Raum { punkt }) => im_raum(&ort, *punkt),
            Some(crate::ausbau::Ort::Bereich { kontur }) => kontur.iter().any(|p| im_raum(&ort, *p)) || im_kontur(kontur, ort.raum.mitte),
            None => false,
        })
        .collect();
    let mut offen = Vec::new();
    for (id, l) in &lagen {
        if let Err(e) = l {
            offen.push(format!("Innenausbau A-{id:02}: {e}"));
        }
    }
    let hoehe = geometrie::raumhoehe(&lagen, h, ort.raum.mitte);
    let teil = |art: Ausbauart| {
        let hier = |id: &u32| book.ausbau.get(*id).filter(|a| a.art() == art).map(|a| (*id, a.typ.name.clone()));
        lagen.iter().find_map(|(id, _)| hier(id)).unzip()
    };

    let gefunden: Vec<_> =
        sanitaer(book).into_iter().filter(|(o, u)| o.ix == ort.ix && im_raum(&ort, mitte(u))).collect();
    let objekte: Vec<Objekt> = gefunden
        .iter()
        .filter_map(|(o, u)| {
            let p = book.volumes.furniture.iter().find(|p| p.id == o.id)?;
            Some(Objekt { id: o.id.clone(), art: o.art, umriss: *u, linien: p.outlines(), mass: p.size, unten: p.offset })
        })
        .collect();
    let anschluesse = anschluesse(doc, book, &ort, h.ffb, &gefunden);

    let mut seiten: Vec<Wandseite> = Vec::new();
    for (a, b) in abwicklung::seiten(&ort.raum.punkte) {
        let oeffnungen = abwicklung::oeffnungen(d, &ort.raum, a, b)
            .into_iter()
            .map(|([von, bis], o)| Loch {
                nummer: crate::oeffnung::kennung(o),
                tuer: o.kind == Kind::Door,
                von,
                bis,
                unten: o.sill,
                oben: o.sill + o.height,
            })
            .collect();
        let mut s = Wandseite {
            a,
            b,
            laenge: a.dist(b),
            bekleidung: bekleidungen(&lagen, book, a, b),
            oeffnungen,
            stellen: Vec::new(),
            anschluesse: Vec::new(),
        };
        s.stellen = objekte.iter().enumerate().filter_map(|(i, o)| stelle(o, i, &s)).collect();
        s.stellen.sort_by(|a, b| a.von.total_cmp(&b.von));
        seiten.push(s);
    }
    // Jeder Anschluss gehört zur Rückwand seines Objekts, sonst zur nächsten Wand.
    let mut frei = Vec::new();
    for (i, x) in anschluesse.iter().enumerate() {
        let rueckwand = |s: &Wandseite| {
            x.objekt.is_some() && s.stellen.iter().any(|t| Some(t.objekt) == x.objekt && t.achse.is_some())
        };
        let beste = seiten
            .iter()
            .enumerate()
            .filter_map(|(k, s)| {
                let (l, q) = lot(s.a, s.b, x.ort)?;
                let vor = if q > 0. { (q - s.tiefe()).max(0.) } else { -q };
                (vor <= ANSCHLUSS).then_some((!rueckwand(s), vor, k, l))
            })
            .min_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
        match beste {
            Some((_, _, k, l)) => seiten[k].anschluesse.push((i, l)),
            None => frei.push(if x.name.is_empty() { "ohne Namen".to_owned() } else { x.name.clone() }),
        }
    }

    let mut flaechen = Vec::new();
    for f in book.barrierefrei.liste.values() {
        match barrierefrei::lage_von(doc, book, f) {
            Ok((ix, k)) if ix == ort.ix && im_raum(&ort, k.mitte) => {
                flaechen.push(Flaeche { name: f.angaben.name.clone(), mass: f.angaben.form.text(), kontur: k.kontur() });
            }
            _ => {}
        }
    }

    offene_angaben(&mut offen, &objekte, &anschluesse, &seiten);
    if !frei.is_empty() {
        offen.push(format!("Anschluss ohne Wand in der Nähe, nur im Grundriss gezeichnet: {}.", frei.join(", ")));
    }
    let ((boden_id, bodenbelag), (decke_id, deckenbekleidung)) = (teil(Ausbauart::Boden), teil(Ausbauart::Decke));
    if bodenbelag.is_none() {
        offen.push("Bodenbelag und Bodenaufbau des Raums sind nicht eingegeben.".into());
    }
    if flaechen.is_empty() {
        offen.push("Bewegungsflächen sind nicht eingegeben.".into());
    }
    if !ort.raum.innen {
        offen.push("Die Innenkanten sind nicht bestimmt. Gezeichnet sind die Wandachsen.".into());
    }
    Ok(Bad {
        z: h.ffb,
        zone: h.zone,
        boden: hoehe.okff - h.ffb,
        decke: hoehe.ukfd - h.ffb,
        boden_id,
        decke_id,
        bodenbelag,
        deckenbekleidung,
        seiten,
        objekte,
        anschluesse,
        flaechen,
        offen,
        ort,
    })
}
fn im_kontur(kontur: &[Pt], p: Pt) -> bool {
    kontur.len() > 2 && crate::gelaende::contains_path(kontur, &[p])
}

fn offene_angaben(offen: &mut Vec<String>, objekte: &[Objekt], anschluesse: &[Anschluss], seiten: &[Wandseite]) {
    if objekte.is_empty() {
        offen.push("Sanitärobjekte sind nicht eingesetzt.".into());
    }
    for abwasser in [false, true] {
        let ohne: Vec<&str> = (0..objekte.len())
            .filter(|i| !anschluesse.iter().any(|a| a.abwasser == abwasser && a.objekt == Some(*i)))
            .map(|i| objekte[i].art)
            .collect();
        if !ohne.is_empty() {
            let was = if abwasser { "Abwasseranschluss" } else { "Trinkwasseranschluss" };
            offen.push(format!("{was} mit Höhe fehlt für {}.", ohne.join(", ")));
        }
    }
    let ohne_rueckwand: Vec<&str> = (0..objekte.len())
        .filter(|i| !seiten.iter().flat_map(|s| &s.stellen).any(|t| t.objekt == *i && t.achse.is_some()))
        .map(|i| objekte[i].art)
        .collect();
    if !ohne_rueckwand.is_empty() {
        offen.push(format!("Kein Wandbezug, weil das Objekt frei steht: {}.", ohne_rueckwand.join(", ")));
    }
    let buchstaben = |f: &dyn Fn(&Wandseite) -> bool| -> Vec<String> {
        seiten.iter().enumerate().filter(|(_, s)| f(s)).map(|(i, _)| abwicklung::buchstabe(i)).collect()
    };
    let ohne_belag = buchstaben(&|s| !s.bekleidung.iter().any(|b| b.belag));
    if !ohne_belag.is_empty() {
        offen.push(format!("Wandbelag ist nicht eingegeben an Wand {}.", ohne_belag.join(", ")));
    }
    if !objekte.is_empty() && seiten.iter().all(|s| s.vorwand().is_none()) {
        offen.push("Eine Vorwand für die Leitungen ist nicht eingegeben.".into());
    }
}
