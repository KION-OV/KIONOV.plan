//! Hindernisse aus dem Modell: Wände, Flügel der Türen, Möbel, Sanitärobjekte
//! und Stützen eines Geschosses. Dazu die Rechenfälle aller Bewegungsflächen.
use super::geometrie::{dot, einheit, normale, Art, Hindernis, Teil};
use super::lage::lage;
use super::rechnung::{Beleg, Fall};
use super::Bezug;
use crate::ausbau::geometrie::ebenen_doc;
use crate::baukoerper::wandform::Wall;
use crate::detail::Book;
use crate::kern::{Doc, Item, Kind, Pt};
use crate::oeffnung::{self, wandform, Richtung, Seite};
use crate::rechnung::pruefsumme;
use serde::Serialize;
use std::collections::BTreeMap;

/// Zulässiger Pfeilhöhenfehler einer Bogenwand in m.
const WANDPFEIL: f64 = 1e-4;

pub(super) fn ebenen(book: &Book) -> usize {
    book.house.as_ref().map_or(1, |h| h.levels.len())
}
pub(super) fn wand_zu<'a>(doc: &'a Doc, item: &Item) -> Option<&'a Item> {
    doc.items
        .iter()
        .find(|w| w.id == item.host && w.kind == Kind::Wall)
}
/// Text für eine Herkunft: einzeilig und kurz genug.
fn kurz(t: &str) -> String {
    t.chars()
        .filter(|c| !c.is_control())
        .take(150)
        .collect::<String>()
        .trim()
        .to_string()
}
fn stand(data: &impl Serialize) -> String {
    pruefsumme(data)[..16].to_string()
}

/// Alle Hindernisse eines Geschosses mit Objekt und Stand ihrer Geometrie.
pub(crate) fn hindernisse(doc: &Doc, book: &Book, ix: usize) -> Vec<(Hindernis, Beleg)> {
    let Some(ebene) = ebenen_doc(doc, book, ix) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut nimm = |art: Art, id: String, objekt: String, teile: Vec<Teil>| {
        if !teile.is_empty() {
            let beleg = (kurz(&objekt), stand(&teile));
            out.push((Hindernis { art, id, teile }, beleg));
        }
    };
    let mut ecken = ecken(ebene, book);
    for w in ebene.items.iter().filter(|i| i.kind == Kind::Wall) {
        let mut teile = wand(doc, ebene, book, w);
        teile.extend(ecken.remove(&w.id).unwrap_or_default());
        let objekt = book.identity.key(&format!("item/{}", w.id));
        nimm(Art::Wand, w.id.to_string(), objekt, teile);
    }
    for t in ebene.items.iter().filter(|i| i.kind == Kind::Door) {
        if let Some(w) = wand_zu(ebene, t) {
            let objekt = book.identity.key(&format!("item/{}", t.id));
            nimm(Art::Tuer, t.id.to_string(), objekt, fluegel(book, t, w));
        }
    }
    for p in &book.volumes.furniture {
        if p.ix(book) != Some(ix) {
            continue;
        }
        let mut ringe: Vec<Vec<Pt>> = p.outlines().iter().map(|r| r.to_vec()).collect();
        if ringe.is_empty() {
            ringe.push(p.stellflaeche().to_vec());
        }
        let art = if p.sanitaer() {
            Art::Sanitaer
        } else {
            Art::Moebel
        };
        let teile = ringe.into_iter().map(Teil::Polygon).collect();
        nimm(art, p.id.clone(), format!("{} · {}", p.id, p.name()), teile);
    }
    for s in book.tragwerk.stuetzen.values().filter(|s| s.ebene == ix) {
        let teile = vec![Teil::Polygon(s.kontur())];
        nimm(Art::Stuetze, s.id.to_string(), s.kennung(), teile);
    }
    out
}

/// Grundriss der Türöffnung zwischen beiden Wandflächen, passend zu den
/// Wandkörpern aus [`hindernisse`].
pub(crate) fn durchgang(doc: &Doc, ebene: &Doc, book: &Book, tuer: &Item) -> Option<Vec<Pt>> {
    let w = wand_zu(ebene, tuer)?;
    let profil = book.volumes.forms.0.get(&w.id);
    if let Some(form) = profil.and_then(|p| p.from_plan(doc, book, w.id).ok()) {
        let h = form.holes.iter().find(|h| h.id == tuer.id)?;
        let punkt = |s: f64, q: f64| {
            let (p, n) = form.axis.station(s);
            p + n * form.offset(s, q, 0.)
        };
        return Some(vec![
            punkt(h.left[0], 0.),
            punkt(h.right[0], 0.),
            punkt(h.right[1], 1.),
            punkt(h.left[1], 1.),
        ]);
    }
    let n = normale(einheit(w.b - w.a)?) * (w.thick / 2.);
    Some(vec![tuer.a - n, tuer.b - n, tuer.b + n, tuer.a + n])
}

/// Wandkörper am Fußboden ohne die Türöffnungen. Fenster unterbrechen die
/// Wand nicht.
fn wand(doc: &Doc, ebene: &Doc, book: &Book, w: &Item) -> Vec<Teil> {
    if let Some(profil) = book.volumes.forms.0.get(&w.id) {
        if let Ok(form) = profil.from_plan(doc, book, w.id) {
            return geformte_wand(&form);
        }
    }
    let Some(u) = einheit(w.b - w.a) else {
        return Vec::new();
    };
    let laenge = w.a.dist(w.b);
    let mut tueren: Vec<(f64, f64)> = ebene
        .items
        .iter()
        .filter(|t| t.kind == Kind::Door && t.host == w.id)
        .map(|t| {
            let (s, e) = (dot(t.a - w.a, u), dot(t.b - w.a, u));
            (s.min(e).clamp(0., laenge), s.max(e).clamp(0., laenge))
        })
        .collect();
    tueren.sort_by(|x, y| x.0.total_cmp(&y.0));
    tueren.push((laenge, laenge));
    let n = normale(u) * (w.thick / 2.);
    let mut out = Vec::new();
    let mut von = 0.;
    for (links, rechts) in tueren {
        if links - von > 1e-6 {
            let (p, q) = (w.a + u * von, w.a + u * links);
            out.push(Teil::Polygon(vec![p - n, q - n, q + n, p + n]));
        }
        von = rechts.max(von);
    }
    out
}

/// Bogen, Anlauf und veränderliche Dicke aus der Wandform, am Fußboden
/// geschnitten. Schräge Laibungen einer Tür zählen mit.
fn geformte_wand(form: &Wall) -> Vec<Teil> {
    let laenge = form.length();
    let punkt = |s: f64, q: f64| {
        let (p, n) = form.axis.station(s);
        p + n * form.offset(s, q, 0.)
    };
    let mut grenzen: Vec<([f64; 2], [f64; 2])> = form
        .holes
        .iter()
        .filter(|h| h.door)
        .map(|h| (h.left, h.right))
        .collect();
    grenzen.push(([laenge; 2], [laenge; 2]));
    let mut out = Vec::new();
    let mut von = [0.; 2];
    for (links, rechts) in grenzen {
        let strecke = (links[0] - von[0]).max(links[1] - von[1]);
        let n = match form.axis.radius() {
            Some(r) => (strecke / (8. * WANDPFEIL * r).sqrt()).ceil().clamp(1., 500.) as usize,
            None => 1,
        };
        let s = |q: usize, k: usize| von[q] + (links[q] - von[q]) * (k as f64 / n as f64);
        for k in 0..n {
            out.push(Teil::Polygon(vec![
                punkt(s(0, k), 0.),
                punkt(s(0, k + 1), 0.),
                punkt(s(1, k + 1), 1.),
                punkt(s(1, k), 1.),
            ]));
        }
        von = rechts;
    }
    out
}

/// Außenecke zweier gerader Wände, die sich mit ihren Achsen treffen. Ohne sie
/// fehlte dort ein Stück Wand. Geführt wird sie bei der Wand mit der kleineren
/// Kennung.
fn ecken(ebene: &Doc, book: &Book) -> BTreeMap<u32, Vec<Teil>> {
    let gerade: Vec<&Item> = ebene
        .items
        .iter()
        .filter(|w| w.kind == Kind::Wall && !book.volumes.forms.0.contains_key(&w.id))
        .collect();
    let mut enden: Vec<(Pt, Pt, &Item)> = gerade
        .iter()
        .flat_map(|w| [(w.a, w.b, *w), (w.b, w.a, *w)])
        .collect();
    enden.sort_by(|x, y| x.0.x.total_cmp(&y.0.x).then(x.2.id.cmp(&y.2.id)));
    let mut out: BTreeMap<u32, Vec<Teil>> = BTreeMap::new();
    for (i, &(e, fern, w)) in enden.iter().enumerate() {
        let gleich = |p: Pt| p.dist(e) <= 1e-6;
        let mut partner = enden[i + 1..]
            .iter()
            .take_while(|x| x.0.x <= e.x + 1e-6)
            .filter(|x| gleich(x.0));
        let (Some(&(_, fern2, w2)), None) = (partner.next(), partner.next()) else {
            continue;
        };
        // Am Knoten mit drei und mehr Wänden füllt die durchlaufende Wand die Ecke.
        let schon = enden[..i]
            .iter()
            .rev()
            .take_while(|x| x.0.x >= e.x - 1e-6)
            .any(|x| gleich(x.0));
        if schon || w.id == w2.id {
            continue;
        }
        let (Some(a), Some(b)) = (einheit(fern - e), einheit(fern2 - e)) else {
            continue;
        };
        if let Some(teil) = aussenecke(e, a, w.thick / 2., b, w2.thick / 2.) {
            out.entry(w.id.min(w2.id)).or_default().push(teil);
        }
    }
    out
}
/// `a` und `b` zeigen vom gemeinsamen Punkt `e` in die Wände hinein.
fn aussenecke(e: Pt, a: Pt, ha: f64, b: Pt, hb: f64) -> Option<Teil> {
    let weg = |r: Pt, andere: Pt| {
        let n = normale(r);
        if dot(n, andere) > 0. {
            n * -1.
        } else {
            n
        }
    };
    let (na, nb) = (weg(a, b), weg(b, a));
    let det = na.x * nb.y - na.y * nb.x;
    if det.abs() < 0.05 {
        return None;
    }
    let m = Pt::new(
        (ha * nb.y - hb * na.y) / det,
        (na.x * hb - nb.x * ha) / det,
    );
    // Bei sehr spitzen Ecken wächst die Spitze über jedes sinnvolle Maß.
    (m.x.hypot(m.y) <= 4. * ha.max(hb)).then(|| Teil::Polygon(vec![e, e + na * ha, e + m, e + nb * hb]))
}

/// Überstrichene Flächen der Drehflügel bis 90° Öffnung, wie im Grundriss
/// gezeichnet. Schiebeflügel überstreichen keine Fläche im Raum.
fn fluegel(book: &Book, tuer: &Item, wand: &Item) -> Vec<Teil> {
    let eigene = book
        .oeffnungen
        .zu(tuer.id)
        .filter(|_| book.oeffnungen.eigenes_symbol(tuer));
    let Some(a) = eigene else {
        return vec![Teil::Sektor {
            band: tuer.a,
            zu: tuer.b,
            auf: tuer.leaf(),
        }];
    };
    let m = wandform::masse_an(book, tuer, wand, a);
    let lage = wandform::lage(book, tuer, wand, a.aussen);
    let t = oeffnung::ansicht::rahmenlage(book, tuer, wand, a);
    let (_, richtung) = oeffnung::anschlag(tuer, wand, a);
    let auf = if richtung == Richtung::Aussen {
        1.
    } else {
        -1.
    };
    let links = -m.stock[0] / 2.;
    a.fluegel
        .iter()
        .zip(&m.fluegel)
        // BIM-39: Eine Pendeltür schlägt nach beiden Seiten, eine Falttür mit
        // halber Breite.
        .flat_map(|(f, m)| {
            use oeffnung::Fluegelart::{Falt, Pendel};
            let seiten: &[f64] = match f.art {
                a if a.dreht() => &[1.],
                Pendel => &[1., -1.],
                Falt => &[0.5],
                _ => &[],
            };
            seiten.iter().map(move |s| (f, m, *s))
        })
        .map(|(f, (x, w), anteil)| {
            let (xl, xr) = (links + x, links + x + w);
            let (band, frei) = if f.band == Seite::Links {
                (xl, xr)
            } else {
                (xr, xl)
            };
            Teil::Sektor {
                band: lage.punkt(band, t),
                zu: lage.punkt(band + (frei - band) * anteil.abs(), t),
                auf: lage.punkt(band, t + auf * *w * anteil),
            }
        })
        .collect()
}

/// Name eines Hindernisses für Anzeige und Meldung.
pub(super) fn name(book: &Book, art: Art, id: &str) -> String {
    let nr = id.parse::<u32>().ok();
    match art {
        Art::Wand | Art::Tuer => format!("{} {id}", art.titel()),
        Art::Moebel | Art::Sanitaer => book
            .volumes
            .furniture
            .iter()
            .find(|p| p.id == id)
            .map_or(art.titel(), |p| p.name())
            .to_string(),
        Art::Stuetze => nr
            .and_then(|n| book.tragwerk.stuetzen.get(&n))
            .map_or_else(|| format!("{} {id}", art.titel()), |s| s.kennung()),
    }
}
/// Bezug für die Anzeige.
pub(super) fn bezug_text(book: &Book, b: &Bezug) -> String {
    match b {
        Bezug::Frei { .. } => "frei im Raum".into(),
        Bezug::Tuer { tuer, .. } => format!("an Tür {tuer}"),
        Bezug::Objekt { objekt, .. } => {
            format!("an {}", name(book, Art::Moebel, objekt))
        }
    }
}

/// Rechenfälle aller Geschosse. Flächen ohne gültigen Bezug kommen mit dem
/// Grund in die zweite Liste und werden nicht gerechnet.
pub(super) fn faelle(doc: &Doc, book: &Book) -> (Vec<Fall>, BTreeMap<u32, String>) {
    let mut out = Vec::new();
    let mut offen = BTreeMap::new();
    let mut je_ebene: BTreeMap<usize, Vec<(Hindernis, Beleg)>> = BTreeMap::new();
    for f in book.barrierefrei.liste.values() {
        let (ix, k) = match lage(doc, book, f) {
            Ok(v) => v,
            Err(e) => {
                offen.insert(f.id, e);
                continue;
            }
        };
        let q = &f.angaben.quelle;
        let mass = if q.belegt() {
            (
                kurz(&q.beleg),
                format!("{} · R{}", kurz(&q.stand), f.revision),
            )
        } else {
            (
                format!("{} · Maß ohne Quelle", f.kennung()),
                format!("R{}", f.revision),
            )
        };
        let objekt = match &f.angaben.bezug {
            Bezug::Frei { .. } => format!("{} · frei im Raum", f.kennung()),
            Bezug::Tuer { tuer, .. } => book.identity.key(&format!("item/{tuer}")),
            Bezug::Objekt { objekt, .. } => objekt.clone(),
        };
        let nr = stand(&(k.mitte, k.winkel));
        out.push(Fall {
            id: f.id,
            koerper: k,
            belegt: q.belegt(),
            mass,
            lage: (kurz(&objekt), format!("R{} · {nr}", f.revision)),
            hindernisse: je_ebene
                .entry(ix)
                .or_insert_with(|| hindernisse(doc, book, ix))
                .clone(),
        });
    }
    (out, offen)
}

/// Plan und Planindex als Fachmodell des Rechenstands.
pub(super) fn plan_beleg(book: &Book) -> Beleg {
    let oder = |t: String, sonst: &str| {
        if t.is_empty() {
            sonst.to_string()
        } else {
            t
        }
    };
    (
        oder(kurz(&book.meta.uid), "Plan ohne Kennung"),
        oder(kurz(&book.meta.revision), "ohne Planindex"),
    )
}
