//! PLN-18 · Kleine Übersicht in der rechten Spalte: Umriss des Hauses mit dem
//! gezeigten Bereich, daneben die Geschosse.
use super::blattangaben::{Bereich, Blattangaben};
use super::*;

const TINTE: u32 = 0x172b3b;
const HAUS: u32 = 0x6b7d88;
const GEZEIGT: u32 = 0xc9d5db;
/// Breite für die Liste der Geschosse.
const GESCHOSSE: f32 = 52.;

enum Zeige {
    Geschoss(usize),
    Teil(Bereich),
}
fn gezeigt(b: &Book, q: &Source, a: Option<&Blattangaben>) -> Option<Zeige> {
    if let Some(x) = a.and_then(|a| a.bereich.clone()) {
        return Some(Zeige::Teil(x));
    }
    if let Some(g) = a.and_then(|a| a.grundriss.as_ref()) {
        return Some(Zeige::Geschoss(g.ebene));
    }
    match q {
        Source::Plan(ix) => Some(Zeige::Geschoss(*ix)),
        Source::Section(_) => b.section.map(|s| Zeige::Teil(Bereich::Schnitt(s.a, s.b))),
        Source::Elevation(dir) => Some(Zeige::Teil(Bereich::Ansicht(*dir))),
        _ => None,
    }
}

pub(super) fn zeichnen(d: &mut Drawing, feld: Rect, doc: &Doc, b: &Book, m: &Meta, quellen: &[&Source], angaben: &[Blattangaben]) {
    let titel = m.t("Übersicht", "Quadro d'insieme", "Key plan", "Plan de repérage");
    d.text(feld.left() + 4., feld.top() + 4.5, titel, 3.5, TINTE, true, -1);
    let zeigen: Vec<Zeige> = quellen.iter().enumerate().filter_map(|(i, q)| gezeigt(b, q, angaben.get(i))).collect();
    let ebenen: BTreeSet<usize> = zeigen
        .iter()
        .filter_map(|z| match z {
            Zeige::Geschoss(ix) | Zeige::Teil(Bereich::Flaeche { ebene: ix, .. }) => Some(*ix),
            Zeige::Teil(_) => None,
        })
        .collect();
    let anzahl = b.house.as_ref().map_or(1, |h| h.levels.len());
    let ix = ebenen.first().copied().unwrap_or_else(|| b.house.as_ref().map_or(0, |h| h.datum.ground)).min(anzahl.max(1) - 1);

    let plan = Rect::from_min_max(pos2(feld.left() + 6., feld.top() + 10.), pos2(feld.right() - GESCHOSSE - 6., feld.bottom() - 4.));
    haus(d, plan, doc, b, ix, &zeigen);
    geschosse(d, Rect::from_min_max(pos2(feld.right() - GESCHOSSE, feld.top() + 10.), pos2(feld.right() - 4., feld.bottom() - 4.)), b, m, anzahl, &ebenen);
}
fn haus(d: &mut Drawing, r: Rect, doc: &Doc, b: &Book, ix: usize, zeigen: &[Zeige]) {
    let model = b.house.as_ref().map_or(doc, |h| h.doc(doc, ix));
    let waende: Vec<_> = model.items.iter().filter(|w| w.kind == Kind::Wall).collect();
    let rand: &[Pt] = b.house.as_ref().and_then(|h| h.levels.get(ix)).map_or(&[], |l| &l.plate.outline);
    let (mut lo, mut hi) = (Pt::new(f64::INFINITY, f64::INFINITY), Pt::new(f64::NEG_INFINITY, f64::NEG_INFINITY));
    for p in waende.iter().flat_map(|w| [w.a, w.b]).chain(rand.iter().copied()) {
        lo = Pt::new(lo.x.min(p.x), lo.y.min(p.y));
        hi = Pt::new(hi.x.max(p.x), hi.y.max(p.y));
    }
    let (w, h) = (hi.x - lo.x, hi.y - lo.y);
    if !w.is_finite() || !h.is_finite() || w.max(h) < 1e-6 {
        return;
    }
    // Rundum bleibt Platz für Pfeile und Buchstaben.
    let innen = r.shrink(4.);
    let k = (f64::from(innen.width()) / w.max(1e-6)).min(f64::from(innen.height()) / h.max(1e-6));
    let mitte = Pt::new((lo.x + hi.x) * 0.5, (lo.y + hi.y) * 0.5);
    let at = |p: Pt| innen.center() + vec2(((p.x - mitte.x) * k) as f32, ((p.y - mitte.y) * k) as f32);
    let haus = Rect::from_two_pos(at(lo), at(hi));

    for z in zeigen {
        match z {
            Zeige::Geschoss(e) if *e == ix => {
                if rand.len() > 2 {
                    d.path(rand.iter().map(|&p| at(p)).collect::<Vec<_>>(), GEZEIGT, 0.);
                } else {
                    d.fill(haus, GEZEIGT);
                }
            }
            Zeige::Teil(Bereich::Flaeche { ebene, ring }) if *ebene == ix && ring.len() > 2 => {
                d.path(ring.iter().map(|&p| at(p)).collect::<Vec<_>>(), GEZEIGT, 0.);
            }
            _ => {}
        }
    }
    if rand.len() > 2 {
        let mut ring: Vec<Pos2> = rand.iter().map(|&p| at(p)).collect();
        ring.push(ring[0]);
        d.path(ring, HAUS, 0.13);
    }
    for w in &waende {
        d.line(at(w.a), at(w.b), ((w.thick * k) as f32).clamp(0.25, 1.2), HAUS);
    }
    for z in zeigen {
        match z {
            // Ein Teil bleibt auch ohne Farbe am kräftigen Rand erkennbar.
            Zeige::Teil(Bereich::Flaeche { ebene, ring }) if *ebene == ix && ring.len() > 2 => {
                let mut ring: Vec<Pos2> = ring.iter().map(|&p| at(p)).collect();
                ring.push(ring[0]);
                d.path(ring, TINTE, 0.5);
            }
            Zeige::Teil(Bereich::Schnitt(a, c)) => schnitt(d, r, at(*a), at(*c)),
            Zeige::Teil(Bereich::Ansicht(dir)) => ansicht(d, haus, *dir),
            _ => {}
        }
    }
}
/// Schnittlinie, auf das Feld der Übersicht begrenzt.
fn schnitt(d: &mut Drawing, r: Rect, a: Pos2, b: Pos2) {
    let v = b - a;
    let (mut t0, mut t1) = (0f32, 1f32);
    for (p, u, lo, hi) in [(a.x, v.x, r.left(), r.right()), (a.y, v.y, r.top(), r.bottom())] {
        if u.abs() < 1e-6 {
            if p < lo || p > hi {
                return;
            }
            continue;
        }
        let (s, t) = ((lo - p) / u, (hi - p) / u);
        (t0, t1) = (t0.max(s.min(t)), t1.min(s.max(t)));
    }
    if t1 > t0 {
        crate::ausfuehrung::stift::strecke(d, a + v * t0, a + v * t1, crate::ausfuehrung::stift::Strichart::Achse, 0.5, TINTE);
    }
}
/// Blickpfeil an der gezeigten Seite: 0 Süd, 1 West, 2 Nord, 3 Ost.
fn ansicht(d: &mut Drawing, haus: Rect, dir: u8) {
    let (ort, blick) = match dir {
        0 => (haus.center_bottom(), vec2(0., -1.)),
        1 => (haus.left_center(), vec2(1., 0.)),
        2 => (haus.center_top(), vec2(0., 1.)),
        _ => (haus.right_center(), vec2(-1., 0.)),
    };
    let (spitze, quer) = (ort - blick * 1.2, vec2(-blick.y, blick.x));
    d.path([spitze, spitze - blick * 3.2 + quer * 2., spitze - blick * 3.2 - quer * 2.], TINTE, 0.);
}
/// Geschosse von oben nach unten, die gezeigten kräftig.
fn geschosse(d: &mut Drawing, r: Rect, b: &Book, m: &Meta, anzahl: usize, ebenen: &BTreeSet<usize>) {
    let zeile = (r.height() / anzahl.max(1) as f32).min(5.);
    let oben = r.center().y - zeile * anzahl as f32 * 0.5;
    for (platz, ix) in (0..anzahl).rev().enumerate() {
        let y = oben + zeile * (platz as f32 + 0.5);
        let da = ebenen.contains(&ix);
        let feld = Rect::from_center_size(pos2(r.left() + 4., y), vec2(8., (zeile - 0.8).max(0.4)));
        if da {
            d.fill(feld, TINTE);
        }
        d.border(feld, HAUS, 0.13);
        // Bei vielen Geschossen stehen nur die Namen der gezeigten.
        if zeile >= 3.2 || da {
            d.text(r.left() + 10., y, b.level_label(ix, m.lang, false), 2.5, TINTE, da, -1);
        }
    }
}
