//! Platzieren mit Typ, Referenzlinie und Oberkante. Ein Klick bleibt ein
//! einzelner Schritt im Verlauf. Er enthält neue Bauteile, Typzuordnung,
//! Wandaufbau, Eckanschluss und die gespeicherte Zeichenvorgabe.
use super::{Bezug, Hoehe, Kette, Vorgabe};
use crate::{
    app::{find, Plan},
    detail::Book,
    kern::{Doc, Item, Kind, Op, Pt},
    typen::zeichnen::Eintrag,
};
use std::collections::{BTreeMap, BTreeSet};

const EPS: f64 = 1e-6;

/// Ersetzt `Plan::execute` beim Platzieren. Ohne Vorgabe unverändert.
pub(crate) fn ausfuehren(p: &mut Plan, ops: &[Op]) -> bool {
    if p.proposal.is_some() {
        return false;
    }
    let kind = ops.iter().find_map(|o| match o {
        Op::Add { item } if matches!(item.kind, Kind::Wall | Kind::Door | Kind::Window) => {
            Some(item.kind)
        }
        _ => None,
    });
    let Some(kind) = kind else {
        return p.execute(ops);
    };
    let v = p.zeichenvorgabe(kind);
    let gespeichert = p.book.types.vorgaben().iter().any(|o| o.kind == kind);
    if v.neutral() && !gespeichert {
        p.types.wahl.kette = None;
        // BIM-14: Bauart, Höhe und Anschlag neuer Türen und Fenster.
        return crate::oeffnung::bedienung::setzen(p, ops);
    }
    // BIM-14: Ausstattung im selben Schritt wie die Öffnung mit Bauteiltyp.
    let vorbereitet = vorbereiten(p, ops, &v).and_then(|(mut d, mut book, kette)| {
        crate::oeffnung::bedienung::ausstatten_neu(p, &mut d, &mut book)?;
        Ok((d, book, kette))
    });
    match vorbereitet {
        Ok((d, book, kette)) => match p.commit_floor_drawing(d, book, p.book.index(), None) {
            Ok(_) => {
                p.types.wahl.kette = kette;
                true
            }
            Err(e) => {
                p.note(e, true);
                false
            }
        },
        Err(e) => {
            p.note(e, true);
            false
        }
    }
}

/// Wandhöhe in Metern aus der Vorgabe. Unterkante ist das aktive Geschoss.
pub(crate) fn wandhoehe(p: &Plan, v: &Vorgabe) -> Result<f64, String> {
    let typ = v.typ.and_then(|t| p.book.types.eintrag(t));
    let h = match v.hoehe {
        Hoehe::Geschoss => p.height,
        Hoehe::Typ => typ.map_or(p.height, |e| e.mm[1] / 1000.),
        Hoehe::Fest { mm } => mm / 1000.,
        Hoehe::Bis {
            geschoss,
            versatz_mm,
        } => match &p.book.house {
            Some(h) if geschoss < h.levels.len() => {
                h.z(geschoss) - h.z(h.active) + versatz_mm / 1000.
            }
            Some(_) => return Err("Das Bezugsgeschoss gibt es nicht mehr.".into()),
            None => versatz_mm / 1000.,
        },
    };
    if !(0.05..=1000.).contains(&h) {
        return Err("Die Oberkante liegt nicht über der Unterkante der Wand.".into());
    }
    Ok(h)
}

fn vorbereiten(p: &Plan, ops: &[Op], v: &Vorgabe) -> Result<(Doc, Book, Option<Kette>), String> {
    let typ: Option<Eintrag> = v
        .typ
        .and_then(|t| p.book.types.eintrag(t))
        .filter(|e| e.kind == v.kind);
    if v.typ.is_some() && typ.is_none() {
        return Err("Der gewählte Bauteiltyp fehlt. Bitte in der Typliste neu wählen.".into());
    }
    let hoehe = (v.kind == Kind::Wall).then(|| wandhoehe(p, v)).transpose()?;
    let mut ops = ops.to_vec();
    let mut segs = Vec::new();
    for (ix, op) in ops.iter_mut().enumerate() {
        let Op::Add { item } = op else { continue };
        if item.kind != v.kind {
            continue;
        }
        if let Some(e) = &typ {
            if v.kind == Kind::Wall {
                item.thick = e.mm[0] / 1000.;
            } else {
                item.height = e.mm[1] / 1000.;
                item.sill = e.mm[2] / 1000.;
            }
        }
        if let Some(h) = hoehe {
            item.height = h;
        }
        if v.kind == Kind::Wall && item.a.dist(item.b) > EPS {
            segs.push(ix);
        }
    }
    let roh: Vec<(Pt, Pt)> = segs
        .iter()
        .map(|&ix| match &ops[ix] {
            Op::Add { item } => (item.a, item.b),
            _ => unreachable!(),
        })
        .collect();
    if v.bezug != Bezug::Achse && !segs.is_empty() {
        versetzen(p, &mut ops, &segs, v.bezug);
    }
    let d = crate::anschluss::apply(&p.doc, &ops, p.linked)?;
    let d = p.checked_plan(d)?;
    let mut book = p.book.clone();
    book.sync(&d);
    let alt: BTreeSet<u32> = p.doc.items.iter().map(|i| i.id).collect();
    let neu: Vec<&Item> = d
        .items
        .iter()
        .filter(|i| i.kind == v.kind && !alt.contains(&i.id))
        .collect();
    if let Some(e) = &typ {
        for item in &neu {
            crate::typen::zeichnen::binden(&mut book, item, e.id)?;
        }
    }
    book.types.vorgabe_setzen(v.clone());
    let kette = kette(p, v, &neu, &roh);
    Ok((d, book, kette))
}

/// Merkt die letzte Wand eines Zugs. Nur das Wandwerkzeug zeichnet Züge.
fn kette(p: &Plan, v: &Vorgabe, neu: &[&Item], roh: &[(Pt, Pt)]) -> Option<Kette> {
    if v.kind != Kind::Wall
        || v.bezug == Bezug::Achse
        || p.tool != crate::app::Tool::Draw(Kind::Wall)
        || neu.len() != 1
        || roh.len() != 1
    {
        return None;
    }
    let w = neu[0];
    let start = p
        .types
        .wahl
        .kette
        .filter(|k| k.bezug == v.bezug && k.roh_b.dist(roh[0].0) < EPS)
        .map_or((w.id, roh[0].0, w.a), |k| k.start);
    Some(Kette {
        id: w.id,
        roh_b: roh[0].1,
        b: w.b,
        start,
        bezug: v.bezug,
    })
}

/// Rechte Normale in Zeichenrichtung. Der Plan zählt y nach unten.
fn rechts(a: Pt, b: Pt) -> Pt {
    let l = a.dist(b);
    Pt::new(-(b.y - a.y) / l, (b.x - a.x) / l)
}
fn schnitt(a: (Pt, Pt), b: (Pt, Pt)) -> Option<Pt> {
    let r = a.1 - a.0;
    let s = b.1 - b.0;
    let n = r.x * s.y - r.y * s.x;
    if n.abs() < 1e-9 {
        return None;
    }
    let q = b.0 - a.0;
    let t = (q.x * s.y - q.y * s.x) / n;
    Some(a.0 + r * t)
}

/// Verschiebt die Linien um die halbe Dicke und schließt Ecken über den
/// Schnittpunkt der versetzten Achsen.
fn versetzen(p: &Plan, ops: &mut Vec<Op>, segs: &[usize], bezug: Bezug) {
    let mut seite = if bezug == Bezug::Aussen { 1. } else { -1. };
    let item = |ops: &[Op], ix: usize| match &ops[ix] {
        Op::Add { item } => item.clone(),
        _ => unreachable!(),
    };
    let roh: Vec<Item> = segs.iter().map(|&ix| item(ops, ix)).collect();
    let n = roh.len();
    let geschlossen = n > 2 && roh[n - 1].b.dist(roh[0].a) < EPS;
    // Ein Raum über zwei Ecken liegt je nach Ziehrichtung anders herum.
    if geschlossen && p.tool == crate::app::Tool::Box {
        let flaeche: f64 = roh.iter().map(|w| w.a.x * w.b.y - w.b.x * w.a.y).sum();
        if flaeche < 0. {
            seite = -seite;
        }
    }
    let linie = |w: &Item| {
        let o = rechts(w.a, w.b) * (seite * w.thick * 0.5);
        (w.a + o, w.b + o)
    };
    let mut neu: Vec<(Pt, Pt)> = roh.iter().map(linie).collect();
    for i in 0..n {
        let j = i + 1;
        if j < n && roh[i].b.dist(roh[j].a) < EPS || j == n && geschlossen {
            let j = j % n;
            if let Some(x) = schnitt(neu[i], neu[j]) {
                neu[i].1 = x;
                neu[j].0 = x;
            }
        }
    }
    let mut setzen: BTreeMap<u32, Item> = BTreeMap::new();
    if let Some(k) = p.types.wahl.kette.filter(|k| k.bezug == bezug) {
        let vorher = find(&p.doc, k.id).filter(|w| w.kind == Kind::Wall && w.b.dist(k.b) < EPS);
        if let Some(w) = vorher.filter(|_| k.roh_b.dist(roh[0].a) < EPS) {
            if let Some(x) = schnitt((w.a, w.b), neu[0]) {
                let mut w = w.clone();
                w.b = x;
                neu[0].0 = x;
                setzen.insert(w.id, w);
            }
        }
        let (sid, roh_a, a) = k.start;
        let anfang = setzen
            .get(&sid)
            .cloned()
            .or_else(|| find(&p.doc, sid).cloned())
            .filter(|w| w.kind == Kind::Wall && w.a.dist(a) < EPS);
        if let Some(mut w) = anfang.filter(|_| n == 1 && roh[0].b.dist(roh_a) < EPS) {
            if let Some(x) = schnitt(neu[0], (w.a, w.b)) {
                w.a = x;
                neu[0].1 = x;
                setzen.insert(w.id, w);
            }
        }
    }
    for (k, &ix) in segs.iter().enumerate() {
        if let Op::Add { item } = &mut ops[ix] {
            item.a = neu[k].0;
            item.b = neu[k].1;
        }
    }
    ops.extend(setzen.into_values().map(|item| Op::Set { item }));
}
