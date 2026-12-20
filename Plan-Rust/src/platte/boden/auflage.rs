//! Projektion der tatsächlich modellierten Kernflächen. Kein Lastnachweis.
use super::*;
mod innen;
pub(super) use innen::compare_partition;
use crate::{
    kern::Item,
    schichten::{Lage, Wand},
};

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Schnitt {
    pub gesamt: f64,
    pub gedeckt: f64,
    /// Stationen in Metern ab A. Schon ein Teilverlust quer zur Achse zählt.
    pub offen: Vec<(f64, f64)>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Auflage {
    pub kopf: Schnitt,
    pub fuss: Schnitt,
    /// Positiv bei Luft zwischen Wandkopf und Unterkante der oberen Platte.
    pub abstand: f64,
    pub estrich: bool,
}

fn schnitt(
    wand: &Wand,
    w: &Item,
    oben: bool,
    platte: &Plate,
    loch: Option<(Pt, Pt)>,
) -> Option<Schnitt> {
    layer_cut(wand, w, oben, platte, loch, Lage::Kern)
}

fn layer_cut(
    wand: &Wand,
    w: &Item,
    oben: bool,
    platte: &Plate,
    loch: Option<(Pt, Pt)>,
    layer: Lage,
) -> Option<Schnitt> {
    let len = w.a.dist(w.b);
    if len <= EPS || platte.outline.len() < 3 {
        return None;
    }
    let achse = (w.b - w.a) * (1. / len);
    let mut deckung = vec![ring(&platte.outline, false)];
    if let Some((lo, hi)) = loch {
        loch_ok(&platte.outline, lo, hi).ok()?;
        deckung.push(ring(&rechteck(lo, hi), true));
    }
    // Der Sturz ersetzt den Kern in seinem Bereich. Er darf an der
    // Unterseite der Decke weder fehlen noch doppelt gezählt werden.
    let mut gesamt = 0.;
    let mut masken = Vec::new();
    for s in &wand.teile {
        if !(s.lage == layer || (layer == Lage::Kern && s.lage == Lage::Sturz))
            || s.laibung
            || s.oben - s.unten <= EPS
            || (if oben { s.oben - w.height } else { s.unten }).abs() > 1e-7
        {
            continue;
        }
        let area = flaeche(&s.polygon);
        if area > EPS * EPS {
            gesamt += area;
            masken.push(ring(&s.polygon, false));
        }
    }
    if masken.is_empty() {
        return None;
    }
    let rest = masken.overlay_as::<i64>(&vec![deckung], OverlayRule::Difference, FillRule::NonZero);
    let fehlt = Field::build(rest)?;
    let verlust = fehlt.area();
    if !verlust.is_finite() || verlust > gesamt + 1e-6 {
        return None;
    }
    let mut abschnitte = fehlt
        .faces
        .iter()
        .map(|tri| {
            let mut x = tri.map(|p| dot(p - w.a, achse));
            x.sort_by(f64::total_cmp);
            (x[0], x[2])
        })
        .collect::<Vec<_>>();
    abschnitte.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut offen: Vec<(f64, f64)> = Vec::new();
    for (a, b) in abschnitte {
        if let Some(last) = offen.last_mut() {
            if a <= last.1 + EPS {
                last.1 = last.1.max(b);
                continue;
            }
        }
        offen.push((a, b));
    }
    Some(Schnitt {
        gesamt,
        gedeckt: (gesamt - verlust).max(0.),
        offen,
    })
}

impl Auflage {
    pub fn messen(book: &Book, w: &Item, wand: &Wand, fuss: Option<Foot>) -> Option<Self> {
        // Keine Materialaussage über einen nur angenommenen Standardaufbau.
        if !book.walls.contains_key(&w.id) {
            return None;
        }
        let h = book.house.as_ref()?;
        let ix = h.position(w.id);
        let f = h.levels.get(ix)?;
        let oben = h.levels.get(ix + 1).map_or(&h.roof, |next| &next.plate);
        let unten = ix.checked_sub(1).and_then(|i| h.stair(i));
        Some(Self {
            kopf: schnitt(wand, w, true, oben, h.stair(ix).map(|s| s.hole()))?,
            fuss: schnitt(wand, w, false, &f.plate, unten.map(|s| s.hole()))?,
            abstand: f.clear - w.height,
            estrich: fuss == Some(Foot::Estrich),
        })
    }

    pub fn lesen(doc: &Doc, book: &Book, w: &Item) -> Option<Self> {
        let plan = book.plan(doc, w.id);
        let openings = plan
            .items
            .iter()
            .filter(|o| o.host == w.id && o.kind.is_opening())
            .collect::<Vec<_>>();
        let wand = crate::schichten::einzelwand(plan, book, w, &openings)?;
        Self::messen(book, w, &wand, book.feet.get(&w.id).copied())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stair_halfway_across_core_reports_uncovered_range() {
        let w = Item {
            id: 1,
            kind: crate::kern::Kind::Wall,
            a: Pt::new(1., 3.),
            b: Pt::new(7., 3.),
            height: 3.,
            thick: 0.28,
            ..Default::default()
        };
        let mut wand = Wand::default();
        wand.teile.push(crate::schichten::Stueck {
            polygon: [
                Pt::new(1., 2.875),
                Pt::new(7., 2.875),
                Pt::new(7., 3.125),
                Pt::new(1., 3.125),
            ],
            unten: 0.,
            oben: 3.,
            lage: Lage::Kern,
            tuer: None,
            im_plan: true,
            laibung: false,
        });
        let plate = Plate::from_outline(
            vec![
                Pt::new(0., 0.),
                Pt::new(8., 0.),
                Pt::new(8., 6.),
                Pt::new(0., 6.),
            ],
            false,
        );
        let r = schnitt(
            &wand,
            &w,
            true,
            &plate,
            Some((Pt::new(3., 3.), Pt::new(5., 4.))),
        )
        .unwrap();
        assert!(
            (r.gesamt - 1.5).abs() < 1e-6 && (r.gedeckt - 1.25).abs() < 1e-6,
            "{r:?}"
        );
        assert_eq!(r.offen.len(), 1);
        assert!((r.offen[0].0 - 2.).abs() < 1e-6 && (r.offen[0].1 - 4.).abs() < 1e-6);
    }
}
