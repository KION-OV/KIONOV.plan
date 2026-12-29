//! Schnitt durch ein bewehrtes Bauteil in größerem Maßstab als der Plan.
//!
//! Alle Punkte liegen in den Koordinaten des Betonkörpers in Millimetern.
//! Geschnittene Stäbe sind Punkte in ihrem Durchmesser, der nächste Stab in
//! der Schnittebene ist eine Linie.
use super::kette;
use super::stahl::{nummer, Zeile};
use crate::ausfuehrung::{
    mass::{benannt, Kette},
    stift::{schrift, strecke, Strichart, Stift, ANGABE, RAUMNAME, TINTE},
    Stil,
};
use crate::{kern::Pt, planblatt::Drawing, planbuch::blattangaben::Blattangaben};
use ::tragwerk::bewehrung::Koerper;
use eframe::egui::{pos2, vec2, Pos2, Rect};

/// Höchste Breite des Ausschnitts bei Platten und Wänden.
const AUSSCHNITT: f64 = 1000.;
/// So weit neben der Schnittebene darf ein gezeigter Längsstab liegen.
const NAHE: f64 = 200.;

/// Schnittebene quer zur Achse `n`, dargestellt über `q` und nach oben `h`.
pub(super) struct Ebene {
    pub n: usize,
    pub q: usize,
    pub h: usize,
    /// Papier nach oben ist die lokale Achse `h` oder ihr Gegenteil.
    pub aufrecht: bool,
    pub stelle: f64,
    /// Ausschnitt längs `q`.
    pub von: f64,
    pub bis: f64,
    /// Der Beton geht hinter `bis` weiter.
    pub weiter: bool,
}

/// Betonstrecken einer Fläche längs y an der Stelle `x`.
fn strecken(k: &Koerper, x: f64) -> Vec<(f64, f64)> {
    let mut y = Vec::new();
    for ring in &k.umriss_mm {
        for (i, a) in ring.iter().enumerate() {
            let b = ring[(i + 1) % ring.len()];
            if (a[0] <= x) != (b[0] <= x) {
                y.push(a[1] + (x - a[0]) / (b[0] - a[0]) * (b[1] - a[1]));
            }
        }
    }
    y.sort_by(f64::total_cmp);
    y.chunks_exact(2).map(|p| (p[0], p[1])).filter(|(a, b)| b - a > 1.).collect()
}
/// Schnitt quer zur ersten Achse einer Platte, Wand oder eines Fundaments. Er
/// liegt nahe der Mitte und an einer Stelle ohne Öffnung am Rand.
pub(super) fn quer_zur_flaeche(k: &Koerper) -> Option<Ebene> {
    let x = || k.umriss_mm.first().into_iter().flatten().map(|p| p[0]);
    let (lo, hi) = (x().fold(f64::INFINITY, f64::min), x().fold(f64::NEG_INFINITY, f64::max));
    if !(hi - lo > 1.) {
        return None;
    }
    // Krumme Anteile treffen seltener genau einen Stab oder eine Ecke.
    let orte = [0.503, 0.413, 0.597, 0.307, 0.703, 0.197, 0.803];
    let lang = |f: &f64| strecken(k, lo + (hi - lo) * f).first().map_or(0., |(a, b)| (b - a).min(AUSSCHNITT));
    let f = orte.into_iter().rev().max_by(|a, b| lang(a).total_cmp(&lang(b)))?;
    let stelle = lo + (hi - lo) * f;
    let (von, ende) = *strecken(k, stelle).first()?;
    let bis = ende.min(von + AUSSCHNITT);
    Some(Ebene { n: 0, q: 1, h: 2, aufrecht: true, stelle, von, bis, weiter: ende > bis + 1. })
}
/// Querschnitt in der Mitte eines Trägers oder einer Stütze.
pub(super) fn quer_zum_stab(k: &Koerper) -> Option<Ebene> {
    let x = || k.umriss_mm.first().into_iter().flatten().map(|p| p[0]);
    let (von, bis) = (x().fold(f64::INFINITY, f64::min), x().fold(f64::NEG_INFINITY, f64::max));
    (bis - von > 1.).then_some(Ebene {
        n: 2,
        q: 0,
        h: 1,
        aufrecht: k.achsen[1][2] >= -1e-9,
        stelle: (k.von_mm + k.bis_mm) * 0.5,
        von,
        bis,
        weiter: false,
    })
}

/// Zeichnet den Schnitt mit der linken unteren Ecke bei `ort`, der Titel steht
/// darunter. Liefert die Positionen, die darin vorkommen.
#[allow(clippy::too_many_arguments)]
pub(super) fn zeichnen(
    d: &mut Drawing,
    a: &mut Blattangaben,
    blatt: &Stil,
    ort: Pos2,
    k: &Koerper,
    e: &Ebene,
    zeilen: &[Zeile<'_>],
    marke: &str,
) -> Vec<String> {
    let hoehen = || k.umriss_mm.iter().flatten().map(|p| p[1]);
    let (lo, hi) = if e.n == 0 {
        (k.von_mm, k.bis_mm)
    } else {
        (hoehen().fold(f64::INFINITY, f64::min), hoehen().fold(f64::NEG_INFINITY, f64::max))
    };
    let stil = Stil { massstab: if (e.bis - e.von).max(hi - lo) > 1200. { 20 } else { 10 }, ..*blatt };
    let papier = |q: f64, h: f64| {
        let h = if e.aufrecht { h - lo } else { hi - h };
        pos2(ort.x + stil.mm((q - e.von) / 1000.), ort.y - stil.mm(h / 1000.))
    };
    let r = Rect::from_two_pos(papier(e.von, lo), papier(e.bis, hi));
    let kante = Stift::Tragend.mm(stil.massstab);
    d.line(r.left_top(), r.right_top(), kante, TINTE);
    d.line(r.left_bottom(), r.right_bottom(), kante, TINTE);
    d.line(r.left_top(), r.left_bottom(), kante, TINTE);
    if e.weiter {
        let fein = Stift::Mass.mm(stil.massstab);
        strecke(d, r.right_top() - vec2(0., 3.), r.right_bottom() + vec2(0., 3.), Strichart::Darueber, fein, TINTE);
    } else {
        d.line(r.right_top(), r.right_bottom(), kante, TINTE);
    }

    let mut gezeigt = Vec::new();
    let mut schilder: Vec<(Pos2, String)> = Vec::new();
    for z in zeilen {
        let mut schild = None;
        // Nächster Stab, der auf ganzer Länge neben der Ebene liegt.
        let mut linie: Option<(f64, Vec<Vec<Pos2>>)> = None;
        for s in &z.staebe {
            let radius = stil.mm(s.d_mm / 2000.).max(0.35);
            let zuege: Vec<Vec<[f64; 3]>> =
                s.achsen_m.iter().map(|zug| zug.iter().map(|p| k.lokal(*p)).collect()).collect();
            let abstand = zuege.iter().flatten().map(|p| (p[e.n] - e.stelle).abs()).fold(0., f64::max);
            if abstand <= NAHE {
                if linie.as_ref().is_none_or(|l| abstand < l.0) {
                    let bild = zuege.iter().map(|zug| ausschnitt(zug, e).map(|p| papier(p[0], p[1])).collect());
                    linie = Some((abstand, bild.collect()));
                }
                continue;
            }
            for w in zuege.iter().flat_map(|z| z.windows(2)) {
                let (a, b) = (w[0], w[1]);
                if (a[e.n] <= e.stelle) == (b[e.n] <= e.stelle) {
                    continue;
                }
                let t = (e.stelle - a[e.n]) / (b[e.n] - a[e.n]);
                let ort = |i: usize| a[i] + t * (b[i] - a[i]);
                if ort(e.q) < e.von - 1. || ort(e.q) > e.bis + 1. {
                    continue;
                }
                let p = papier(ort(e.q), ort(e.h));
                d.circle(p, radius, TINTE, 0.);
                schild.get_or_insert(p);
            }
        }
        if let Some((_, zuege)) = linie {
            let breite = stil.mm(z.position.d_mm / 1000.).max(Stift::Schnitt.mm(stil.massstab));
            for zug in zuege.into_iter().filter(|z| z.len() > 1) {
                let m = zug[zug.len() / 2];
                schild.get_or_insert(zug[0] + (m - zug[0]) * 0.5);
                d.path(zug, TINTE, breite);
            }
        }
        if let Some(p) = schild {
            let nr = nummer(&z.position, zeilen);
            schilder.push((p, nr.clone()));
            gezeigt.push(nr);
        }
    }
    // Nummern über und unter dem Schnitt, mit Strich zum Stab.
    for oben in [true, false] {
        let mut x = f32::NEG_INFINITY;
        let mut hier: Vec<_> = schilder.iter().filter(|(p, _)| (p.y < r.center().y) == oben).collect();
        hier.sort_by(|a, b| a.0.x.total_cmp(&b.0.x));
        for (p, nr) in hier {
            let halb = crate::planblatt::width(nr, ANGABE, true) * 0.5 + 0.8;
            let mitte = (p.x + 3.).max(x + halb);
            x = mitte + halb;
            let y = if oben { r.top() - 6. } else { r.bottom() + 6. };
            let von = d.marks.len();
            d.line(*p, pos2(mitte, if oben { y + 1.8 } else { y - 1.8 }), Stift::Fein.mm(stil.massstab), TINTE);
            schrift(d, pos2(mitte, y), nr, ANGABE, true, 0.);
            d.feststellen(von);
        }
    }
    let hoehe = [0., (hi - lo) / 1000.];
    let k = Kette::neu(pos2(r.left() - 9., r.bottom()), vec2(0., -1.), &hoehe, format!("schnitt:{marke}:h"))
        .hilfslinien(vec![vec2(9., 0.)]);
    kette(d, a, &stil, k, &format!("Schnitt {marke}, Höhe"), Pt::new(0., 1.), 0.);
    if e.n == 2 {
        let breite = [0., (e.bis - e.von) / 1000.];
        let k = Kette::neu(pos2(r.left(), r.bottom() + 15.), vec2(1., 0.), &breite, format!("schnitt:{marke}:b"))
            .hilfslinien(vec![vec2(0., -15.)]);
        kette(d, a, &stil, k, &format!("Schnitt {marke}, Breite"), Pt::new(1., 0.), 0.);
    }
    let von = d.marks.len();
    let titel = pos2(r.center().x, r.bottom() + 22.);
    schrift(d, titel, format!("Schnitt {marke}–{marke} · 1:{}", stil.massstab), RAUMNAME, true, 0.);
    benannt(d, von, format!("schnitt:{marke}:titel"), titel);
    gezeigt
}
/// Linienzug über `q` und `h`, an den Grenzen des Ausschnitts gekappt.
fn ausschnitt<'a>(zug: &'a [[f64; 3]], e: &'a Ebene) -> impl Iterator<Item = [f64; 2]> + 'a {
    let kappen = |a: [f64; 3], b: [f64; 3]| -> Option<[[f64; 2]; 2]> {
        let (qa, qb) = (a[e.q], b[e.q]);
        let (mut t0, mut t1) = (0f64, 1f64);
        let dq = qb - qa;
        if dq.abs() < 1e-9 {
            if qa < e.von || qa > e.bis {
                return None;
            }
        } else {
            let (x, y) = ((e.von - qa) / dq, (e.bis - qa) / dq);
            t0 = t0.max(x.min(y));
            t1 = t1.min(x.max(y));
        }
        let ort = |t: f64| [qa + t * dq, a[e.h] + t * (b[e.h] - a[e.h])];
        (t1 >= t0).then(|| [ort(t0), ort(t1)])
    };
    zug.windows(2).filter_map(move |w| kappen(w[0], w[1])).flatten()
}
